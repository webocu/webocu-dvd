#!/bin/sh
# make helpers: the disc helpers for the TV, with the webOS NDK -> build/helpers/bin, which
# tools/package.sh puts into the package as helpers/bin.
#
#   bin/cdprobe  what is in the drive; unlock, eject                    helpers/src/cdprobe.c
#   bin/udffs    a UDF disc as a FUSE file system (libudfread, static)   helpers/src/udffs.c
#   bin/cddafs   an audio CD as WAV files (libcdio, static)              helpers/src/cddafs.c
#   bin/fuseiso  an ISO 9660 disc as a FUSE file system                  built in the image
#   bin/lsdvd    a DVD-Video's titles (libdvdread, static)               built in the image
#   licenses/            the licences of the libraries and tools above, from their sources
#
# libfuse, glib, zlib and glibc are the TV's own: the check at the end fails the build when a
# helper needs any other library.
set -eu

NDK=${WEBOS_NDK:-/opt/arm-webos-linux-gnueabi_sdk-buildroot}
HOST=arm-webos-linux-gnueabi
DEPS=${DVD_DEPS:-/opt/dvd-deps}
OUT=build/helpers
CC="$NDK/bin/$HOST-gcc --sysroot=$NDK/$HOST/sysroot"
CFLAGS="-O2 -Wall -Wextra -Werror -D_FILE_OFFSET_BITS=64"
FUSE="-I$DEPS/include/fuse -L$DEPS/lib -lfuse -lpthread"

rm -rf "$OUT"
mkdir -p "$OUT/bin" "$OUT/licenses"

echo "cc cdprobe"
$CC $CFLAGS -o "$OUT/bin/cdprobe" helpers/src/cdprobe.c
echo "cc udffs"
$CC $CFLAGS -I"$DEPS/include" -o "$OUT/bin/udffs" helpers/src/udffs.c "$DEPS/lib/libudfread.a" $FUSE
echo "cc cddafs"
$CC $CFLAGS -I"$DEPS/include" -o "$OUT/bin/cddafs" helpers/src/cddafs.c "$DEPS/lib/libcdio.a" $FUSE -lm
"$NDK/bin/$HOST-strip" "$OUT/bin/cdprobe" "$OUT/bin/udffs" "$OUT/bin/cddafs"

cp "$DEPS/bin/fuseiso" "$DEPS/bin/lsdvd" "$OUT/bin/"
chmod 755 "$OUT"/bin/*
install -m 644 "$DEPS"/share/licenses/*.txt "$OUT/licenses/"

# Only what the TV has.
bad=0
for f in "$OUT"/bin/*; do
    for lib in $("$NDK/bin/$HOST-readelf" -d "$f" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p'); do
        case $lib in
        libc.so.6 | libpthread.so.0 | libdl.so.2 | libm.so.6 | libfuse.so.2 | libglib-2.0.so.0 | libz.so.1) ;;
        *)
            echo "$f needs $lib, which the TV does not have" >&2
            bad=1
            ;;
        esac
    done
done
[ "$bad" = 0 ]
echo "helpers in $OUT:"
for f in "$OUT"/bin/*; do
    printf '  %-28s %7s  %s\n' "$f" "$(stat -c %s "$f")" \
        "$("$NDK/bin/$HOST-readelf" -d "$f" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p' | tr '\n' ' ')"
done
