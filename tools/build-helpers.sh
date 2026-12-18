#!/bin/sh
# make helpers: the disc helpers for the TV, with the webOS NDK -> build/helpers/bin, which
# tools/package.sh puts into the package as helpers/bin.
#
#   bin/discfs   probe, unlock, eject, close: the drive          helpers/src/discfs.c + cdprobe.c
#                udf: a UDF disc as a FUSE file system, CSS        + udffs.c, libudfread, libdvdcss
#                cdda: an audio CD as WAV files                   + cddafs.c, libcdio
#                fully static: libfuse and glibc inside too
#   bin/fuseiso  an ISO 9660 disc as a FUSE file system           built in the image, libfuse inside
#   bin/lsdvd    a DVD-Video's titles (libdvdread)                built in the image, fully static
#   licenses/    the licences of the libraries and tools above, from their sources
#
# discfs and lsdvd need no library of the TV's, only its kernel (FUSE, the CD/DVD driver); fuseiso
# uses the TV's glib, zlib and glibc. The check at the end fails the build otherwise.
set -eu

NDK=${WEBOS_NDK:-/opt/arm-webos-linux-gnueabi_sdk-buildroot}
HOST=arm-webos-linux-gnueabi
DEPS=${DVD_DEPS:-/opt/dvd-deps}
OUT=build/helpers
CC="$NDK/bin/$HOST-gcc --sysroot=$NDK/$HOST/sysroot"
READELF=$NDK/bin/$HOST-readelf
CFLAGS="-O2 -Wall -Wextra -Werror -D_FILE_OFFSET_BITS=64"

rm -rf "$OUT"
mkdir -p "$OUT/bin" "$OUT/licenses"

# The linker warns about libfuse's dlopen and libdvdcss's getpwuid in a static program: neither is
# called (helpers/src/discfs.c).
echo "cc discfs"
$CC $CFLAGS -I"$DEPS/include" -I"$DEPS/include/fuse" -static -s -o "$OUT/bin/discfs" \
    helpers/src/discfs.c helpers/src/cdprobe.c helpers/src/udffs.c helpers/src/cddafs.c \
    "$DEPS/lib/libudfread.a" "$DEPS/lib/libdvdcss.a" "$DEPS/lib/libcdio.a" "$DEPS/lib/libfuse.a" \
    -lpthread -ldl -lrt -lm

cp "$DEPS/bin/fuseiso" "$DEPS/bin/lsdvd" "$OUT/bin/"
chmod 755 "$OUT"/bin/*
install -m 644 "$DEPS"/share/licenses/*.txt "$OUT/licenses/"

needs() { "$READELF" -d "$1" 2>/dev/null | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p' | tr '\n' ' '; }

# discfs and lsdvd: no dynamic section at all; fuseiso: only what the TV has.
bad=0
for f in "$OUT"/bin/*; do
    case ${f##*/} in
    discfs | lsdvd)
        if "$READELF" -d "$f" | grep -q 'Dynamic section'; then
            echo "$f is not static: $(needs "$f")" >&2
            bad=1
        fi
        ;;
    *)
        for lib in $(needs "$f"); do
            case $lib in
            libc.so.6 | libpthread.so.0 | libdl.so.2 | librt.so.1 | libglib-2.0.so.0 | libz.so.1) ;;
            *)
                echo "$f needs $lib, which the TV may not have" >&2
                bad=1
                ;;
            esac
        done
        ;;
    esac
done
[ "$bad" = 0 ]
echo "helpers in $OUT:"
for f in "$OUT"/bin/*; do
    n=$(needs "$f")
    printf '  %-28s %7s  %s\n' "$f" "$(stat -c %s "$f")" "${n:-static}"
done
