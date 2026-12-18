/* discfs: WebOCU DVD's disc helper, one program for pkg/scripts/dvd.sh.
 *
 *   discfs probe [DEV]                          what is in the drive              cdprobe.c
 *   discfs unlock|eject|close [DEV]             the tray                          cdprobe.c
 *   discfs udf <dev> <mountpoint> [FUSE opts]   a UDF disc, DVD-Video (CSS)       udffs.c
 *   discfs cdda <dev> <mountpoint> [FUSE opts]  an audio CD, a WAV per track      cddafs.c
 *
 * Linked fully statically (tools/build-helpers.sh): libudfread, libdvdcss, libcdio, libfuse and the
 * NDK's glibc 2.12 are inside, so it runs on any webOS whose kernel has FUSE (/dev/fuse) and the
 * CD/DVD driver (kernel 3.10 or newer), whatever libraries the firmware has. The linker warns about
 * two glibc calls in a static program: libfuse's dlopen (FUSE modules, not used) and libdvdcss's
 * getpwuid (its key cache in the home folder, turned off with DVDCSS_CACHE=off before libdvdcss
 * starts): neither is called. Two more paths would reach into the TV and are not taken either:
 * libcdio's iconv, which loads the TV's gconv modules, serves only CD-Text (cddafs opens the drive
 * with DRIVER_DEVICE and never asks for CD-Text); libfuse runs fusermount and /bin/mount only when
 * not root (mtab is built out). So discfs opens only the drive, /dev/fuse, /dev/null and the mount
 * point; keep it so: no cdio_get_cdtext, setlocale, getpw* or dlopen here.
 */
#include <stdio.h>
#include <string.h>

#include "discfs.h"

int main(int argc, char **argv)
{
    const char *cmd = argc > 1 ? argv[1] : "";
    if (!strcmp(cmd, "probe") || !strcmp(cmd, "unlock") || !strcmp(cmd, "eject") || !strcmp(cmd, "close"))
        return cdprobe_main(argc - 1, argv + 1);
    if (!strcmp(cmd, "udf"))
        return udffs_main(argc - 1, argv + 1);
    if (!strcmp(cmd, "cdda"))
        return cddafs_main(argc - 1, argv + 1);
    fprintf(stderr, "usage: discfs probe|unlock|eject|close [device]\n"
                    "       discfs udf|cdda <device> <mountpoint> [-f] [-o allow_other,...]\n");
    return 1;
}
