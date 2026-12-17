#!/bin/sh
# Builds, once, in the image (tools/Dockerfile), what the disc helpers need, with the webOS NDK
# (GCC 12, glibc 2.12): the libraries udffs, cddafs and lsdvd link, and the two ready-made tools
# shipped as they are, fuseiso and lsdvd. Everything goes to /opt/dvd-deps. Every source tarball
# is pinned by its sha256.
#
#   libfuse 2.9.9     headers and libfuse.so to link against only: the TV has the same library
#                     (/usr/lib/libfuse.so.2), which the helpers use; it is never packaged
#   libudfread 1.1.2  static, into udffs
#   libcdio 2.1.0     static, into cddafs
#   libdvdread 6.1.3  static, into lsdvd
#   lsdvd 0.17        a DVD-Video's titles, read from the mounted disc's IFO files
#
# No libdvdcss: lsdvd reads the IFO files of the mounted folder, which are never encrypted, so
# libdvdread has no use for CSS keys there (it would only try to dlopen libdvdcss.so.2).
#   fuseiso 20070708  ISO 9660 as a FUSE file system, with Debian's patches (20070708-3.2)
set -eu

NDK=${WEBOS_NDK:-/opt/arm-webos-linux-gnueabi_sdk-buildroot}
HOST=arm-webos-linux-gnueabi
SYSROOT=$NDK/$HOST/sysroot
PREFIX=${DVD_DEPS:-/opt/dvd-deps}
WORK=$(mktemp -d)
export PATH="$NDK/bin:$PATH"
export CC="$HOST-gcc --sysroot=$SYSROOT"
export AR="$HOST-ar" RANLIB="$HOST-ranlib" STRIP="$HOST-strip"
export CFLAGS="-O2 -fPIC"
# configure's pkg-config sees our prefix only, through the image's own pkg-config: the NDK's wrapper
# always prefixes paths with the sysroot. glib for fuseiso is asked of the NDK's, below.
export PKG_CONFIG=/usr/bin/pkg-config PKG_CONFIG_PATH="$PREFIX/lib/pkgconfig" PKG_CONFIG_LIBDIR="$PREFIX/lib/pkgconfig"
CONF="--host=$HOST --prefix=$PREFIX"
pkg_config_ndk() { env -u PKG_CONFIG_PATH -u PKG_CONFIG_LIBDIR "$NDK/bin/pkg-config" "$@"; }
JOBS=$(nproc)

fetch() {   # url sha256 -> $WORK/<file>
    f=$WORK/$(basename "$1")
    curl -fsSL -o "$f" "$1"
    echo "$2  $f" | sha256sum -c - >/dev/null || { echo "sha256 mismatch: $1" >&2; exit 1; }
    echo "$f"
}

unpack() {  # url sha256 -> cd into the unpacked folder
    f=$(fetch "$1" "$2")
    tar -xf "$f" -C "$WORK"
    cd "$WORK/$3"
}

# The licence of what is packaged, from its own source: share/licenses/<name>-COPYING.txt (make
# helpers ships them in the package's licenses/).
licence() { # name [file]
    install -D -m 644 "${2:-COPYING}" "$PREFIX/share/licenses/$1-COPYING.txt"
}

mkdir -p "$PREFIX"

echo "== libfuse 2.9.9"
unpack https://github.com/libfuse/libfuse/releases/download/fuse-2.9.9/fuse-2.9.9.tar.gz \
    d0e69d5d608cc22ff4843791ad097f554dd32540ddc9bed7638cc6fea7c1b4b5 fuse-2.9.9
./configure $CONF --disable-static --enable-shared --disable-util --disable-example --disable-mtab
make -j"$JOBS" && make install

echo "== libudfread 1.1.2"
unpack https://download.videolan.org/pub/videolan/libudfread/libudfread-1.1.2.tar.bz2 \
    d5946f19b27288ce0911eb11fe583c136767421220ece3bafc96245efd208915 libudfread-1.1.2
licence libudfread
./configure $CONF --disable-shared --enable-static
make -j"$JOBS" && make install

echo "== libcdio 2.1.0"
unpack https://ftp.gnu.org/gnu/libcdio/libcdio-2.1.0.tar.bz2 \
    8550e9589dbd594bfac93b81ecf129b1dc9d0d51e90f9696f1b2f9b2af32712b libcdio-2.1.0
licence libcdio
./configure $CONF --disable-shared --enable-static --disable-cxx --disable-cddb --disable-vcd-info \
    --disable-example-progs --without-cd-drive --without-cd-info --without-cdda-player --without-cd-read \
    --without-iso-info --without-iso-read
make -j"$JOBS" -C lib && make -C lib install && make -C include install && make install-pkgconfigDATA

echo "== libdvdread 6.1.3"
unpack https://download.videolan.org/pub/videolan/libdvdread/6.1.3/libdvdread-6.1.3.tar.bz2 \
    ce35454997a208cbe50e91232f0e73fb1ac3471965813a13b8730a8f18a15369 libdvdread-6.1.3
licence libdvdread
./configure $CONF --disable-shared --enable-static --disable-apidoc
make -j"$JOBS" && make install

# libtool's .la files would write /opt/dvd-deps/lib into the tools' RPATH.
rm -f "$PREFIX"/lib/*.la

echo "== lsdvd 0.17"
unpack https://deb.debian.org/debian/pool/main/l/lsdvd/lsdvd_0.17.orig.tar.gz \
    7d2c5bd964acd266b99a61d9054ea64e01204e8e3e1a107abe41b1274969e488 lsdvd-0.17
licence lsdvd
# -ldl: libdvdread's dlopen of libdvdcss, which fails quietly on the TV (lsdvd's stderr is dropped).
./configure $CONF CPPFLAGS="-I$PREFIX/include" LDFLAGS="-L$PREFIX/lib" LIBS="-ldl"
make -j"$JOBS" && make install

echo "== fuseiso 20070708 (+ Debian 20070708-3.2 patches)"
orig=$(fetch https://deb.debian.org/debian/pool/main/f/fuseiso/fuseiso_20070708.orig.tar.gz \
    9bc183a99f0025d01f30ac3f3622b2602b0ad58dfb5d3acce9063d144bf77193)
deb=$(fetch https://deb.debian.org/debian/pool/main/f/fuseiso/fuseiso_20070708-3.2.debian.tar.xz \
    8f26cf5994d59a9c388b758c6793551fb6008165c8169971c1ff6a60c7b93e96)
tar -xf "$orig" -C "$WORK"
cd "$WORK/fuseiso-20070708"
tar -xf "$deb"
for p in $(grep -v '^#' debian/patches/series); do patch -p1 <"debian/patches/$p"; done
licence fuseiso
# 2007's config.sub/guess do not know every triplet: today's (autotools-dev).
cp /usr/share/misc/config.sub /usr/share/misc/config.guess .
# Its Makefile asks pkg-config for fuse and glib at make time: the flags are handed to make instead.
# glib comes from the NDK's sysroot (2.72) while the TV has 2.62: the version macros turn anything
# newer than 2.62 into a build error.
FUSE_FLAGS="-I$PREFIX/include/fuse -D_FILE_OFFSET_BITS=64"
GLIB_FLAGS="$(pkg_config_ndk --cflags glib-2.0) -DGLIB_VERSION_MIN_REQUIRED=GLIB_VERSION_2_62 -DGLIB_VERSION_MAX_ALLOWED=GLIB_VERSION_2_62"
./configure $CONF CPPFLAGS="$FUSE_FLAGS" LDFLAGS="-L$PREFIX/lib"
make -j"$JOBS" AM_CFLAGS="$FUSE_FLAGS $GLIB_FLAGS -Wall" \
    AM_LDFLAGS="-L$PREFIX/lib -lfuse -pthread $(pkg_config_ndk --libs glib-2.0) -lz"
make install

"$STRIP" "$PREFIX/bin/lsdvd" "$PREFIX/bin/fuseiso"
cd /
rm -rf "$WORK"
echo "dvd-deps ready in $PREFIX:"
ls -l "$PREFIX/bin" "$PREFIX/lib" "$PREFIX/share/licenses"
