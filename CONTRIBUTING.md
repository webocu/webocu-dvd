# Contributing to WebOCU DVD

Thanks for your interest. Bug reports (with the drive and the kind of disc), fixes and translations are
welcome. This page explains how the project is built and checked, and what a change has to respect.

By contributing you agree that your contribution is licensed under the [MIT License](LICENSE) of this
project.

## Ground rules

- Open an issue before a large change, so the direction can be agreed first.
- Keep a pull request to one topic. Describe *why* in the pull request, not only what.
- `make check` has to pass; CI runs it.
- Do not edit generated directories: `build/`, `target/` and `dist/` are made by `make` and not tracked.
- Never commit a TV address, a password or a key.

## Development environment

Docker and make are the only host requirements. Everything else (the webOS NDK, Rust, the SDL-webOS
build, the helpers' libraries, busybox for the script tests) lives in the image `tools/Dockerfile`
builds.

```sh
make                 # the targets
make check           # rustfmt, clippy (desktop + ARM), sh -n, unit tests, script tests, ARM build, helpers, ipk
make test            # unit tests, and tools/test-*.sh under busybox sh and dash
make shot DISC=audio # a simulator frame -> build/shot.png
make sim             # the app in a desktop window (WSLg/X11)
```

### Checking a change without a TV

`make shot` draws one frame of the simulator over a made-up picture: the panel opens, then `KEYS`
are pressed: `U D L R` arrows, `O` OK, `B` Back, `W` wait for the workers, `D<disc>` change what the
drive holds, `M<x>,<y>` the pointer, `C` a click, `T<ms>` the capture time after the last key.
`DISC=` picks the drive's state (`nodrive none open busy udf iso video audio data error`),
`PREFS=file.json` starts from those settings (the file is not written), `NOROOT=1` plays a TV
without root.

`tools/test-dvd.sh` runs `dvd.sh` against a made-up tree, with stand-ins for the helpers, luna-send,
the mount table and sysfs.

## Architecture in one page

| File | Role |
|---|---|
| `src/main.rs` | the loop: window, events, the panel, the Settings window, dvd.sh calls, state.json |
| `src/panel.rs` | the panel: layout, drawing, the remote's focus, the pointer |
| `src/menu.rs` | the Settings window (WebOCU Dock's): the rail, the rows, lists and sliders, About |
| `src/disc.rs` | state.json and the words for it; the simulator's discs |
| `src/tv.rs`, `src/luna.rs` | dvd.sh as root through the Homebrew Channel; the simulator's TV |
| `src/prefs.rs` | every option (kind, range, default), the settings file, the palette |
| `src/ui.rs`, `paint.rs`, `text.rs` | textures, rounded shapes, text, the toast, the dialog |
| `pkg/scripts/dvd.sh` | the watcher, Start with TV, eject (root, busybox sh) |
| `helpers/src/*.c` | discfs: the dispatcher (`discfs.c`), probe and the tray (`cdprobe.c`), udf (`udffs.c`), cdda (`cddafs.c`) |
| `tools/build-deps.sh` | the helpers' libraries and tools, built once in the image |
| `tools/build-helpers.sh` | the helpers for the package, and the check of what they link |
| `tools/sdl-webos-dvd.patch` | what SDL-webOS needed (WebOCU Shades' patch) |

Window, input, drawing and the bus are WebOCU Shades' kit, copied rather than shared.

## Code conventions

- **Comments explain why**: firmware behaviour, the drive's and the kernel's rules, why a check
  exists. Match the density and the register of the code around them.
- **Code and comments are in English.** Strings for the screen live in `assets/strings.tsv`: a header
  `key en ru de es fr pl sr uk`, one row per key, tab-separated. An empty cell reads as English. The
  tests check that every row has a cell per language.
- **Scripts that run on the TV** are POSIX sh for BusyBox: `make lint` runs `sh -n` under both, and
  their tests (`tools/test-*.sh`) run under busybox sh and dash. A root script always exits 0 and
  says `ok …` or `error …` on its last line.
- **Helpers** need no library of the TV's: `discfs` and `lsdvd` are static; `fuseiso` may use only
  glibc, glib and zlib, which every webOS has. `make helpers` checks it. The static ones must not
  load anything at run time either: a static glibc follows `dlopen`, iconv (gconv modules),
  `getpw*` (NSS) and `setlocale` into the TV's files, so don't call them, or libcdio's
  `cdio_get_cdtext`, which uses iconv (`helpers/src/discfs.c`).
- Keep line endings as the repository sets them (`.gitattributes`, `.editorconfig`).

## Releasing

1. Set the version in `Cargo.toml` and update [CHANGELOG.md](CHANGELOG.md).
2. `make check` writes `dist/webocu.dvd_<version>_arm.ipk`.
3. Tag `v<version>` and attach the `.ipk` to a GitHub release.
4. Update the catalog ([webocu/webocu.github.io](https://github.com/webocu/webocu.github.io)) with
   that same file.
