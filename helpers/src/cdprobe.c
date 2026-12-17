/* cdprobe: what is in the optical drive, for pkg/scripts/dvd.sh.
 *
 *   cdprobe [DEV]           one line: "<kind> <id> <size> <tracks> <label>"
 *                             kind:   nodrive | none | open | busy | audio | udf | iso | data
 *                             id:     a fingerprint of the disc (size + volume descriptors, or the
 *                                     TOC of an audio CD), "-" when there is no disc
 *                             size:   bytes on a data disc, 0 otherwise
 *                             tracks: audio tracks, 0 on a data disc
 *                             label:  the volume name (UDF or ISO 9660), may be empty or hold spaces;
 *                                     printable, without " and \ (it goes into JSON as it is)
 *   cdprobe unlock [DEV]    unlocks the tray, so the eject button works while a disc is mounted
 *   cdprobe eject [DEV]     unlocks and opens the tray (fails with "busy" while another program
 *                           has the drive open: unmount first)
 *   cdprobe close [DEV]     closes the tray (a drive without a tray motor says no)
 *
 * DEV is /dev/sr0 by default. The drive is opened with O_NONBLOCK: an open like that does not lock
 * the tray and works for audio CDs too (a plain open of an audio-only CD fails, EMEDIUMTYPE).
 * Nothing on the disc changes.
 */
#define _GNU_SOURCE
#define _FILE_OFFSET_BITS 64
#include <errno.h>
#include <fcntl.h>
#include <limits.h> /* INT_MAX, for CDSL_CURRENT */
#include <linux/cdrom.h>
#include <linux/fs.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/ioctl.h>
#include <unistd.h>

#define SECTOR 2048
#define LABEL_MAX 128

static uint64_t fnv(uint64_t h, const void *p, size_t n)
{
    const unsigned char *c = p;
    while (n--) {
        h ^= *c++;
        h *= 1099511628211ULL;
    }
    return h;
}

static uint32_t le32(const unsigned char *p)
{
    return (uint32_t)p[0] | (uint32_t)p[1] << 8 | (uint32_t)p[2] << 16 | (uint32_t)p[3] << 24;
}

static unsigned le16(const unsigned char *p)
{
    return (unsigned)p[0] | (unsigned)p[1] << 8;
}

/* One code point as UTF-8 into out (room for 4 bytes checked by the caller). */
static size_t put_utf8(char *out, unsigned c)
{
    if (c < 0x80) {
        out[0] = (char)c;
        return 1;
    }
    if (c < 0x800) {
        out[0] = (char)(0xc0 | c >> 6);
        out[1] = (char)(0x80 | (c & 0x3f));
        return 2;
    }
    out[0] = (char)(0xe0 | c >> 12);
    out[1] = (char)(0x80 | (c >> 6 & 0x3f));
    out[2] = (char)(0x80 | (c & 0x3f));
    return 3;
}

/* A character that may go into the label: no controls, no " or \ (the label goes into JSON as it
 * is), no newline. */
static int fit(unsigned c)
{
    return c >= 0x20 && c != 0x7f && c != '"' && c != '\\' && !(c >= 0x80 && c < 0xa0);
}

/* The label from code points, spaces at both ends trimmed. */
static void finish_label(char *label, size_t n)
{
    label[n] = 0;
    while (n && label[n - 1] == ' ')
        label[--n] = 0;
    size_t lead = strspn(label, " ");
    if (lead)
        memmove(label, label + lead, n - lead + 1);
}

/* ECMA-167 dstring: byte 0 the compression id (8: one byte a character, 16: UCS-2 big endian), the
 * last byte the length used. */
static void dstring(const unsigned char *d, size_t field, char *label)
{
    size_t used = d[field - 1], n = 0;
    if (used > field - 1)
        used = field - 1;
    if (d[0] == 8) {
        for (size_t i = 1; i < used && n + 4 < LABEL_MAX; i++)
            if (fit(d[i]))
                n += put_utf8(label + n, d[i]);
    } else if (d[0] == 16) {
        for (size_t i = 1; i + 1 < used && n + 4 < LABEL_MAX; i += 2) {
            unsigned c = (unsigned)d[i] << 8 | d[i + 1];
            if (fit(c))
                n += put_utf8(label + n, c);
        }
    }
    finish_label(label, n);
}

static int read_sector(int fd, uint32_t lba, unsigned char *buf)
{
    return pread(fd, buf, SECTOR, (off_t)lba * SECTOR) == SECTOR ? 0 : -1;
}

/* UDF: the anchor (sector 256) points at the main volume descriptor sequence; its primary volume
 * descriptor (tag 1) holds the volume identifier, a dstring of 32 bytes at offset 24. */
static void udf_label(int fd, char *label)
{
    unsigned char b[SECTOR];
    if (read_sector(fd, 256, b) || le16(b) != 2)
        return;
    uint32_t len = le32(b + 16), loc = le32(b + 20);
    for (uint32_t i = 0; i < len / SECTOR && i < 64; i++) {
        if (read_sector(fd, loc + i, b))
            return;
        unsigned tag = le16(b);
        if (tag == 1) {
            dstring(b + 24, 32, label);
            return;
        }
        if (tag == 8) /* terminating descriptor */
            return;
    }
}

/* ISO 9660: the primary volume descriptor (sector 16) holds the volume identifier, 32 characters
 * padded with spaces, at offset 40. */
static void iso_label(const unsigned char *pvd, char *label)
{
    size_t n = 0;
    for (size_t i = 0; i < 32; i++)
        if (fit(pvd[40 + i]) && pvd[40 + i] < 0x80)
            label[n++] = (char)pvd[40 + i];
    finish_label(label, n);
}

/* An audio CD: the TOC (first and last track, every track's start, the lead-out) is its id. */
static int audio_id(int fd, uint64_t *h, int *tracks)
{
    struct cdrom_tochdr hdr;
    if (ioctl(fd, CDROMREADTOCHDR, &hdr) < 0)
        return -1;
    *h = fnv(*h, &hdr, sizeof hdr);
    int audio = 0;
    for (int t = hdr.cdth_trk0; t <= hdr.cdth_trk1 + 1; t++) {
        struct cdrom_tocentry e = {0};
        e.cdte_track = t > hdr.cdth_trk1 ? CDROM_LEADOUT : t;
        e.cdte_format = CDROM_LBA;
        if (ioctl(fd, CDROMREADTOCENTRY, &e) < 0)
            return -1;
        *h = fnv(*h, &e.cdte_addr.lba, sizeof e.cdte_addr.lba);
        if (t <= hdr.cdth_trk1 && !(e.cdte_ctrl & CDROM_DATA_TRACK))
            audio++;
    }
    *tracks = audio;
    return 0;
}

/* A data disc: sectors 16..31 hold the volume descriptors. ISO 9660 has "CD001" there, UDF has the
 * volume recognition sequence BEA01 NSR02|NSR03 TEA01 (after the ISO ones on a bridge disc, as on
 * DVD-Video). UDF wins on a bridge disc: it has the full names. */
static const char *data_kind(int fd, uint64_t *h, uint64_t *size, char *label)
{
    static unsigned char buf[16 * SECTOR];
    ioctl(fd, BLKGETSIZE64, size);
    *h = fnv(*h, size, sizeof *size);
    ssize_t n = pread(fd, buf, sizeof buf, 16 * SECTOR);
    if (n < SECTOR)
        return NULL;
    *h = fnv(*h, buf, (size_t)n);
    const unsigned char *pvd = NULL;
    int udf = 0;
    for (ssize_t s = 0; s + SECTOR <= n; s += SECTOR) {
        const unsigned char *d = buf + s;
        if (!memcmp(d + 1, "NSR02", 5) || !memcmp(d + 1, "NSR03", 5))
            udf = 1;
        else if (!memcmp(d + 1, "CD001", 5) && d[0] == 1 && !pvd)
            pvd = d;
    }
    if (udf)
        udf_label(fd, label);
    if (!label[0] && pvd)
        iso_label(pvd, label);
    return udf ? "udf" : pvd ? "iso" : "data";
}

int main(int argc, char **argv)
{
    const char *cmd =
        argc > 1 && (!strcmp(argv[1], "unlock") || !strcmp(argv[1], "eject") || !strcmp(argv[1], "close")) ? argv[1]
                                                                                                             : NULL;
    const char *dev = argc > 1 + !!cmd ? argv[1 + !!cmd] : "/dev/sr0";

    int fd = open(dev, O_RDONLY | O_NONBLOCK | O_CLOEXEC);
    if (fd < 0) {
        if (!cmd && (errno == ENOENT || errno == ENXIO || errno == ENODEV)) {
            puts("nodrive - 0 0 ");
            return 0;
        }
        fprintf(stderr, "cdprobe: %s: %s\n", dev, strerror(errno));
        return 1;
    }
    if (cmd && !strcmp(cmd, "close")) {
        if (ioctl(fd, CDROMCLOSETRAY, 0) < 0) {
            fprintf(stderr, "cdprobe: close %s: %s\n", dev, strerror(errno));
            return 1;
        }
        return 0;
    }
    if (cmd) {
        if (ioctl(fd, CDROM_LOCKDOOR, 0) < 0 && !strcmp(cmd, "unlock")) {
            fprintf(stderr, "cdprobe: unlock %s: %s\n", dev, strerror(errno));
            return 1;
        }
        if (!strcmp(cmd, "eject") && ioctl(fd, CDROMEJECT, 0) < 0) {
            fprintf(stderr, "cdprobe: eject %s: %s\n", dev, errno == EBUSY ? "busy" : strerror(errno));
            return errno == EBUSY ? 3 : 1;
        }
        return 0;
    }

    int st = ioctl(fd, CDROM_DRIVE_STATUS, CDSL_CURRENT);
    if (st == CDS_NO_DISC || st == CDS_TRAY_OPEN || st == CDS_DRIVE_NOT_READY) {
        printf("%s - 0 0 \n", st == CDS_NO_DISC ? "none" : st == CDS_TRAY_OPEN ? "open" : "busy");
        return 0;
    }

    uint64_t h = 14695981039346656037ULL, size = 0;
    char label[LABEL_MAX] = "";
    int tracks = 0;
    int disc = ioctl(fd, CDROM_DISC_STATUS, 0);
    const char *kind = NULL;
    if (disc != CDS_AUDIO)
        kind = data_kind(fd, &h, &size, label);
    /* An audio CD, or a CD-Extra whose sector 16 lies in an audio track: the tracks then. */
    if (!kind && (disc == CDS_AUDIO || disc == CDS_MIXED) && audio_id(fd, &h, &tracks) == 0) {
        kind = "audio";
        size = 0;
    }
    if (!kind) {
        /* A disc the drive cannot read yet, or no disc at all (some drives say CDS_NO_INFO). */
        printf("%s - 0 0 \n", st == CDS_DISC_OK ? "data" : "none");
        return 0;
    }
    printf("%s %016llx %llu %d %s\n", kind, (unsigned long long)h, (unsigned long long)size, tracks, label);
    return 0;
}
