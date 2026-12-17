/* udffs: a UDF disc (data DVD/CD, DVD-Video, UDF bridge) or image as a read-only FUSE file system.
 * Glue only: the file system is libudfread's, the FUSE side is the TV's own libfuse 2.9
 * (/usr/lib/libfuse.so.2). Built against libfuse 2.9.9 like the TV's.
 *
 *   udffs <device|image> <mountpoint> [FUSE options: -f, -d, -o allow_other,...]
 *
 * The device is opened with O_NONBLOCK: such an open does not lock the tray, so the eject button
 * works while the disc is mounted (reads then fail and dvd-watch.sh unmounts). Reads go through our
 * own block input (pread with 64-bit offsets), so files past 2 GiB on a DVD read on this 32-bit
 * userland too. libudfread is not thread-safe: one lock around every call into it.
 */
#define FUSE_USE_VERSION 26
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <fuse.h>
#include <limits.h>
#include <linux/fs.h>
#include <pthread.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/stat.h>
#include <time.h>
#include <udfread/blockinput.h>
#include <udfread/udfread.h>
#include <unistd.h>

static udfread *udf;
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static time_t mount_time;
static uint32_t disc_blocks;
static const char *device;

/* ---- block input: the disc, read with pread ---------------------------------------------- */

struct dev_input {
    udfread_block_input in;
    int fd;
};

static int dev_close(udfread_block_input *p)
{
    struct dev_input *d = (struct dev_input *)p;
    int r = close(d->fd);
    free(d);
    return r;
}

static uint32_t dev_size(udfread_block_input *p)
{
    (void)p;
    return disc_blocks;
}

static int dev_read(udfread_block_input *p, uint32_t lba, void *buf, uint32_t nblocks, int flags)
{
    struct dev_input *d = (struct dev_input *)p;
    (void)flags;
    size_t want = (size_t)nblocks * UDF_BLOCK_SIZE, got = 0;
    off_t at = (off_t)lba * UDF_BLOCK_SIZE;
    while (got < want) {
        ssize_t r = pread(d->fd, (char *)buf + got, want - got, at + (off_t)got);
        if (r < 0 && errno == EINTR)
            continue;
        if (r <= 0)
            break;
        got += (size_t)r;
    }
    return (int)(got / UDF_BLOCK_SIZE);
}

static udfread_block_input *dev_open(const char *path)
{
    int fd = open(path, O_RDONLY | O_NONBLOCK | O_CLOEXEC);
    if (fd < 0)
        return NULL;
    struct stat st;
    uint64_t bytes = 0;
    if (fstat(fd, &st) == 0 && S_ISBLK(st.st_mode))
        ioctl(fd, BLKGETSIZE64, &bytes);
    else if (fstat(fd, &st) == 0)
        bytes = (uint64_t)st.st_size;
    disc_blocks = (uint32_t)(bytes / UDF_BLOCK_SIZE);
    struct dev_input *d = calloc(1, sizeof *d);
    if (!d) {
        close(fd);
        return NULL;
    }
    d->in.close = dev_close;
    d->in.read = dev_read;
    d->in.size = dev_size;
    d->fd = fd;
    return &d->in;
}

/* ---- file system ------------------------------------------------------------------------- */

static void fill_dir(struct stat *st)
{
    st->st_mode = S_IFDIR | 0555;
    st->st_nlink = 2;
}

static void fill_file(struct stat *st, int64_t size)
{
    st->st_mode = S_IFREG | 0444;
    st->st_nlink = 1;
    st->st_size = size < 0 ? 0 : size;
    st->st_blksize = UDF_BLOCK_SIZE;
    st->st_blocks = (st->st_size + 511) / 512;
}

static int skip(const struct udfread_dirent *e)
{
    return e->d_type == UDF_DT_UNKNOWN || !strcmp(e->d_name, ".") || !strcmp(e->d_name, "..");
}

/* A path's type comes from its parent's listing: opening it as a directory first would make
 * libudfread log an error for every file. */
static int u_getattr(const char *path, struct stat *st)
{
    memset(st, 0, sizeof *st);
    st->st_atime = st->st_mtime = st->st_ctime = mount_time;
    if (!strcmp(path, "/")) {
        fill_dir(st);
        return 0;
    }
    const char *slash = strrchr(path, '/');
    const char *name = slash + 1;
    char parent[PATH_MAX];
    size_t plen = (size_t)(slash - path);
    if (plen >= sizeof parent)
        return -ENAMETOOLONG;
    if (plen == 0)
        strcpy(parent, "/");
    else {
        memcpy(parent, path, plen);
        parent[plen] = 0;
    }

    int ret = -ENOENT;
    pthread_mutex_lock(&lock);
    UDFDIR *dir = udfread_opendir(udf, parent);
    if (dir) {
        struct udfread_dirent e;
        while (udfread_readdir(dir, &e)) {
            if (skip(&e) || strcmp(e.d_name, name))
                continue;
            if (e.d_type == UDF_DT_DIR) {
                fill_dir(st);
                ret = 0;
            } else {
                UDFFILE *f = udfread_file_openat(dir, name);
                if (f) {
                    fill_file(st, udfread_file_size(f));
                    udfread_file_close(f);
                    ret = 0;
                } else {
                    ret = -EIO;
                }
            }
            break;
        }
        udfread_closedir(dir);
    }
    pthread_mutex_unlock(&lock);
    return ret;
}

static int u_readdir(const char *path, void *buf, fuse_fill_dir_t fill, off_t off,
                     struct fuse_file_info *fi)
{
    (void)off;
    (void)fi;
    pthread_mutex_lock(&lock);
    UDFDIR *dir = udfread_opendir(udf, path);
    if (!dir) {
        pthread_mutex_unlock(&lock);
        return -ENOENT;
    }
    fill(buf, ".", NULL, 0);
    fill(buf, "..", NULL, 0);
    struct udfread_dirent e;
    while (udfread_readdir(dir, &e)) {
        if (skip(&e))
            continue;
        struct stat st = {0};
        st.st_mode = e.d_type == UDF_DT_DIR ? S_IFDIR : S_IFREG;
        if (fill(buf, e.d_name, &st, 0))
            break;
    }
    udfread_closedir(dir);
    pthread_mutex_unlock(&lock);
    return 0;
}

static int u_open(const char *path, struct fuse_file_info *fi)
{
    if ((fi->flags & O_ACCMODE) != O_RDONLY)
        return -EROFS;
    pthread_mutex_lock(&lock);
    UDFFILE *f = udfread_file_open(udf, path);
    pthread_mutex_unlock(&lock);
    if (!f)
        return -ENOENT;
    fi->fh = (uint64_t)(uintptr_t)f;
    fi->keep_cache = 1;
    return 0;
}

static int u_read(const char *path, char *buf, size_t size, off_t off, struct fuse_file_info *fi)
{
    (void)path;
    UDFFILE *f = (UDFFILE *)(uintptr_t)fi->fh;
    size_t got = 0;
    int ret = 0;
    pthread_mutex_lock(&lock);
    if (udfread_file_seek(f, off, UDF_SEEK_SET) < 0) {
        ret = -EIO;
    } else {
        while (got < size) {
            ssize_t r = udfread_file_read(f, buf + got, size - got);
            if (r < 0) {
                ret = -EIO;
                break;
            }
            if (r == 0)
                break;
            got += (size_t)r;
        }
    }
    pthread_mutex_unlock(&lock);
    /* Short read with data: return what came. Nothing and an error: the disc is gone or bad. */
    return got ? (int)got : ret;
}

static int u_release(const char *path, struct fuse_file_info *fi)
{
    (void)path;
    pthread_mutex_lock(&lock);
    udfread_file_close((UDFFILE *)(uintptr_t)fi->fh);
    pthread_mutex_unlock(&lock);
    return 0;
}

static int u_statfs(const char *path, struct statvfs *sv)
{
    (void)path;
    memset(sv, 0, sizeof *sv);
    sv->f_bsize = sv->f_frsize = UDF_BLOCK_SIZE;
    sv->f_blocks = disc_blocks;
    sv->f_namemax = 255;
    sv->f_flag = ST_RDONLY;
    return 0;
}

static const struct fuse_operations ops = {
    .getattr = u_getattr,
    .readdir = u_readdir,
    .open = u_open,
    .read = u_read,
    .release = u_release,
    .statfs = u_statfs,
};

/* ---- main -------------------------------------------------------------------------------- */

static int take_device(void *data, const char *arg, int key, struct fuse_args *out)
{
    (void)data;
    (void)out;
    if (key == FUSE_OPT_KEY_NONOPT && !device) {
        device = arg;
        return 0; /* ours: not passed on to FUSE */
    }
    return 1;
}

int main(int argc, char **argv)
{
    struct fuse_args args = FUSE_ARGS_INIT(argc, argv);
    if (fuse_opt_parse(&args, NULL, NULL, take_device) < 0)
        return 1;
    if (!device) {
        fprintf(stderr, "usage: %s <device|image> <mountpoint> [-f] [-o allow_other,...]\n", argv[0]);
        return 1;
    }

    udfread_block_input *in = dev_open(device);
    if (!in) {
        fprintf(stderr, "udffs: %s: %s\n", device, strerror(errno));
        return 1;
    }
    udf = udfread_init();
    if (!udf || udfread_open_input(udf, in) < 0) {
        fprintf(stderr, "udffs: %s: no UDF file system\n", device);
        return 2;
    }
    const char *vol = udfread_get_volume_id(udf);
    fprintf(stderr, "udffs: %s: volume \"%s\"\n", device, vol ? vol : "");
    mount_time = time(NULL);

    char opts[PATH_MAX + 128];
    snprintf(opts, sizeof opts,
             "-oro,fsname=%s,subtype=udf,attr_timeout=60,entry_timeout=60,negative_timeout=60",
             device);
    fuse_opt_add_arg(&args, opts);
    int ret = fuse_main(args.argc, args.argv, &ops, NULL);
    fuse_opt_free_args(&args);
    udfread_close(udf);
    return ret;
}
