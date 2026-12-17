# Build (docker and make only)

```sh
make            # the targets
make build      # desktop binary + TV binary + helpers + ipk
make check      # lint (rustfmt, clippy for desktop and ARM, sh -n under sh and busybox) + tests + ARM build + helpers + ipk
make test       # unit tests and tools/test-dvd.sh under busybox sh and dash
make helpers    # the disc helpers -> build/helpers
make shot DISC=video KEYS="U R"   # a simulator frame -> build/shot.png (PREFS=file.json, NOROOT=1)
make sim        # the app in a desktop window (WSLg/X11): arrows, Enter, Esc = Back, R = relaunch, 1-9 0 = the drive
make ipk        # -> dist/webocu.dvd_<version>_arm.ipk
make glyphs     # assets/icon-*.png from assets/svg
make icons      # pkg/icon.png and pkg/largeIcon.png
make clean | distclean | purge
```

The image (`tools/Dockerfile`) builds the helpers' libraries once with the NDK
(`tools/build-deps.sh`): every source tarball is pinned by its sha256.

The simulator draws the panel over a made-up picture and plays a TV with root (`NOROOT=1`: without)
and a drive holding `DISC`: `nodrive`, `none`, `open`, `busy`, `udf` (the default), `iso`, `video`,
`audio`, `data`, `error`. `make shot` opens the panel, then presses `KEYS`: `U D L R` arrows, `O` OK,
`B` Back, `W` wait for the TV's answers, `D<disc>` change the disc, `M<x>,<y>` the pointer, `C` a
click, `T<ms>` the capture time after the last key. `make tv-fixtures` pulls the TV's LG Smart UI
fonts into `fixtures/` (read only), so the simulator draws with them.
