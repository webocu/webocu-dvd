# Third-party notices

WebOCU DVD is MIT-licensed (see LICENSE). The package and the binaries also carry the components
below. The licence texts are in the package's `licenses/` folder, each taken from the component's
own source.

## The app

| Component | Licence | Where |
|---|---|---|
| [SDL-webOS](https://github.com/webosbrew/SDL-webOS) 2.30.12 (`release-2.30.12-webos.6`), SDL 2 with webOS support, plus `tools/sdl-webos-dvd.patch` (WebOCU Dock's patch with WebOCU Shades' additions) | zlib | `lib/libSDL2-2.0.so.0` |
| [png](https://crates.io/crates/png) and its dependencies (fdeflate, flate2, miniz_oxide, crc32fast, adler2, bitflags, simd-adler32) | MIT or Apache-2.0 | linked into the binary |
| [ab_glyph](https://crates.io/crates/ab_glyph) (with ab_glyph_rasterizer, owned_ttf_parser, ttf-parser) | Apache-2.0 / MIT or Apache-2.0 | linked into the binary |
| [serde_json](https://crates.io/crates/serde_json), [libc](https://crates.io/crates/libc) | MIT or Apache-2.0 | linked into the binary |
| The glyph `assets/svg/icon-x.svg` ([Lucide](https://lucide.dev)), rendered into `assets/icon-x.png` | ISC | linked into the binary; `licenses/lucide-LICENSE.txt` |
| The glyphs `assets/svg/icon-{app,common,look,about}.svg`: WebOCU Dock's own; `icon-{disc,eject}.svg`: this app's own | MIT | linked into the binary |
| The app icons `pkg/icon.png` and `pkg/largeIcon.png` (drawn by `tools/icons.py`) | MIT (WebOCU DVD's own) | the package |

## The disc helpers (`helpers/`)

Built with the webOS NDK by `tools/build-deps.sh` and `tools/build-helpers.sh` from these sources,
unchanged except where noted. Each tarball is checked against its sha256 before it is built.

| Component | Licence | Shipped as | Source (sha256) |
|---|---|---|---|
| [libudfread](https://code.videolan.org/videolan/libudfread) 1.1.2 | LGPL-2.1-or-later | linked statically into `helpers/bin/discfs` | https://download.videolan.org/pub/videolan/libudfread/libudfread-1.1.2.tar.bz2 (`d5946f19b27288ce0911eb11fe583c136767421220ece3bafc96245efd208915`) |
| [libcdio](https://www.gnu.org/software/libcdio/) 2.1.0 | GPL-3.0-or-later | linked statically into `helpers/bin/discfs` | https://ftp.gnu.org/gnu/libcdio/libcdio-2.1.0.tar.bz2 (`8550e9589dbd594bfac93b81ecf129b1dc9d0d51e90f9696f1b2f9b2af32712b`) |
| [libdvdread](https://code.videolan.org/videolan/libdvdread) 6.1.3 | GPL-2.0-or-later | linked statically into `helpers/bin/lsdvd` | https://download.videolan.org/pub/videolan/libdvdread/6.1.3/libdvdread-6.1.3.tar.bz2 (`ce35454997a208cbe50e91232f0e73fb1ac3471965813a13b8730a8f18a15369`) |
| [libdvdcss](https://code.videolan.org/videolan/libdvdcss) 1.4.3 | GPL-2.0-or-later | linked statically into `helpers/bin/discfs` | https://download.videolan.org/pub/videolan/libdvdcss/1.4.3/libdvdcss-1.4.3.tar.bz2 (`233cc92f5dc01c5d3a96f5b3582be7d5cee5a35a52d3a08158745d3d86070079`) |
| [lsdvd](https://sourceforge.net/projects/lsdvd/) 0.17 | GPL-2.0 | `helpers/bin/lsdvd` | https://deb.debian.org/debian/pool/main/l/lsdvd/lsdvd_0.17.orig.tar.gz (`7d2c5bd964acd266b99a61d9054ea64e01204e8e3e1a107abe41b1274969e488`) |
| fuseiso 20070708, with Debian's patches 20070708-3.2 | GPL-2.0 | `helpers/bin/fuseiso` | https://deb.debian.org/debian/pool/main/f/fuseiso/fuseiso_20070708.orig.tar.gz (`9bc183a99f0025d01f30ac3f3622b2602b0ad58dfb5d3acce9063d144bf77193`), https://deb.debian.org/debian/pool/main/f/fuseiso/fuseiso_20070708-3.2.debian.tar.xz (`8f26cf5994d59a9c388b758c6793551fb6008165c8169971c1ff6a60c7b93e96`) |
| [libfuse](https://github.com/libfuse/libfuse) 2.9.9 | LGPL-2.1 | linked statically into `helpers/bin/discfs` and `helpers/bin/fuseiso` | https://github.com/libfuse/libfuse/releases/download/fuse-2.9.9/fuse-2.9.9.tar.gz (`d0e69d5d608cc22ff4843791ad097f554dd32540ddc9bed7638cc6fea7c1b4b5`) |
| The GNU C Library 2.12.2, [openlgtv/glibc](https://github.com/openlgtv/glibc) as the webOS NDK [`webos-b17b4cc`](https://github.com/openlgtv/buildroot-nc4/releases/tag/webos-b17b4cc) builds it (`package/glibc/glibc.mk`) | LGPL-2.1-or-later | linked statically into `helpers/bin/discfs` and `helpers/bin/lsdvd` | https://github.com/openlgtv/glibc/tree/cc0e3d68d499414502400a589007225f03b22437 (commit `cc0e3d68d499414502400a589007225f03b22437`) |

`helpers/src/discfs.c`, `cdprobe.c`, `udffs.c` and `cddafs.c` are this project's own (MIT); they
make one program, `helpers/bin/discfs`. Because it includes libcdio, that binary as a whole is
distributed under the GPL-3.0-or-later. The LGPL libraries in `discfs`, `fuseiso` and `lsdvd`
(libudfread, libfuse, glibc) can be swapped for changed ones: every source is in this repository or
listed above, and `make helpers` links them again. The complete sources of every helper are the
tarballs above, the glibc commit, and this repository; `make helpers` builds them.

Not shipped: the TV's own libraries (libhelpers, glib, zlib, Wayland, EGL/GLES, glibc: for the app
and `fuseiso`) and fonts (LG Smart UI) are used from the TV at run time.

SDL's licence (zlib):

> This software is provided 'as-is', without any express or implied warranty. In no event will the
> authors be held liable for any damages arising from the use of this software.
>
> Permission is granted to anyone to use this software for any purpose, including commercial
> applications, and to alter it and redistribute it freely, subject to the following restrictions:
>
> 1. The origin of this software must not be misrepresented; you must not claim that you wrote the
>    original software. If you use this software in a product, an acknowledgment in the product
>    documentation would be appreciated but is not required.
> 2. Altered source versions must be plainly marked as such, and must not be misrepresented as being
>    the original software.
> 3. This notice may not be removed or altered from any source distribution.

The altered SDL source is marked: the patch's changes carry "WebOCU Dock" and "WebOCU Shades"
comments.
