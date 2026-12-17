# WebOCU DVD

A USB CD/DVD drive on a webOS TV. The TV's kernel sees the drive (`/dev/sr0`) but has no file system
for discs, so nothing mounts it. WebOCU DVD mounts the disc through the TV's own FUSE, read only, at
`/tmp/usb/sr0/sr0`: the place the TV gives a USB stick, where file managers and players find it. A
small panel in the top-left corner, after LG's Quick Settings, shows the disc and switches auto-mount.
A native webOS app in Rust and SDL2, on the kit of [WebOCU Shades](https://github.com/webocu/webocu-shades).

| | |
|---|---|
| App id | `webocu.dvd` |
| Package | ipk, `type: native`; the app runs in the Developer Mode jail |
| Root | required for mounting: `pkg/scripts/dvd.sh` runs as root through the Homebrew Channel (`luna://org.webosbrew.hbchannel.service/exec`) |
| Discs | data CD/DVD in UDF or ISO 9660 (Joliet, Rock Ridge), UDF bridge, DVD-Video, audio CD |
| Licence | MIT; the bundled SDL-webOS (zlib) and the disc helpers (GPL, LGPL) are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) |

## Install

### From the Homebrew Channel (rooted TV)

1. Open the Homebrew Channel, then **Settings → Add repository**.
2. Enter `https://webocu.github.io/`
3. Open **WebOCU DVD** in the list and press **Install**.

### With the webOS CLI

Download `webocu.dvd_<version>_arm.ipk` from
[Releases](https://github.com/webocu/webocu-dvd/releases), then:

```sh
ares-install --device tv webocu.dvd_<version>_arm.ipk
ares-launch  --device tv webocu.dvd
```

On a rooted TV `make tv-install` installs it over ssh, once `make tv-add TV=<ip>` has bound the TV
(see [On the TV](#on-the-tv)).

## The panel

Launching the app opens the panel over whatever the TV shows. Back, ✕, a click beside the panel or a
minute without a key close the app (Settings → Appearance → Close after); the mount stays.

| Tile | What it does |
|---|---|
| ⚙ | the Settings window: language, theme, transparency, the panel's entrance and how long it stays |
| ⏏ | unmounts the disc and opens the tray; with the tray open, closes it (a drive without a tray motor cannot) |
| ✕ | closes the app |
| The disc | its name (the volume label), what it is (CD or DVD, DVD-Video and its titles, audio CD and its tracks, size, UDF or ISO 9660), and where its files are; or no drive, no disc, tray open, reading, a disc that cannot be read, why a disc did not mount |
| Auto-mount | the watcher: while it runs, whatever disc is in the drive is mounted, and unmounted when it goes |
| Start with TV | the watcher starts at every boot (an init.d link); switching it on starts the watcher now too |
| Disc notification | a TV toast when the watcher mounts a disc, in the app's language. Not for the disc already in the drive at boot |
| Drive | the drive's vendor and model |

Remote: arrows move, OK presses a button or switches a toggle, Back closes the app. Pointer: hover
moves the focus, a click is OK. Without root the tiles are faint and a toast says "Root privileges
required".

## Settings

| Section | Rows |
|---|---|
| General | Language: the TV's (the default) or English, Русский, Deutsch, Español, Français, Polski, Српски, Українська. Reset app settings, after a confirmation; Auto-mount and Start with TV stay as they are |
| Appearance | Dark mode, Contrast theme, Accent colour, Transparency (0–70 %), Entrance effect, Close after (10, 20, 30, 60 (the default), 120 or 300 s without a key) |
| About | the version, the author, the licences, what the app uses |

## How it works

- **The helpers** (`helpers/`, built with the webOS NDK by `make helpers`) run on the TV's own
  libraries: libfuse 2.9, glib, zlib, glibc. `make helpers` fails when a helper needs anything else.

  | Helper | Disc | Made of |
  |---|---|---|
  | `cdprobe` | what is in the drive: the kind, a fingerprint, the size, the tracks, the volume label; unlock, eject, close the tray | `helpers/src/cdprobe.c` |
  | `udffs` | UDF: data DVD/CD, DVD-Video, UDF bridge | `helpers/src/udffs.c` + libudfread |
  | `fuseiso` | ISO 9660, Joliet, Rock Ridge | fuseiso 20070708 with Debian's patches |
  | `cddafs` | audio CD, one WAV a track | `helpers/src/cddafs.c` + libcdio |
  | `lsdvd` | a DVD-Video's titles | lsdvd 0.17 + libdvdread |

  The drive is opened with `O_NONBLOCK`, which neither locks the tray nor fails on an audio CD, so
  the drive's own eject button keeps working while a disc is mounted. fuseiso opens it the usual
  way; the tray is unlocked after it. A UDF bridge disc that libudfread cannot read is mounted as ISO
  9660. Nothing on a disc is written.
- **The watcher** (`pkg/scripts/dvd.sh daemon`, as root, busybox sh) asks `cdprobe` every 2 s. A new
  disc is mounted with the helper for its kind; a disc that goes away is unmounted, with the copies
  the apps' jails made of the mount (`/var/palm/jail/<app>/tmp/usb/sr0/sr0`). A disc that will not
  mount is tried once until the tray opens. ⏏ unmounts first, then ejects; the watcher leaves that
  disc alone until the tray has been open. One watcher at a time (a pid file, checked against
  `/proc/<pid>/cmdline`).
- **What the app sees**: the watcher writes `state.json` in the app's data folder
  (`/media/developer/apps/var/lib/webocu/webocu.dvd/`) when something changes, and the app reads it
  every second without root. The app writes `settings.json` (with `notify`) and `notify.txt` (the
  toasts' texts in its language) there, which the watcher reads. The watcher's log is `dvd.log` next
  to them; the app's is `/tmp/webocu-dvd.log` in its jail.
- **Start with TV** links a copy of `dvd.sh` in the data folder as
  `/var/lib/webosbrew/init.d/00_webocu_dvd_autostart` (no dot: BusyBox run-parts skips such names). At
  boot it starts the installed app's own `dvd.sh` in the background and returns. When the app is
  uninstalled, the copy removes the link and itself. After an update the app's `status` call puts the
  new script in place of the old copy.
- **The window** is a full-screen transparent `_WEBOS_WINDOW_TYPE_OVERLAY` with the focus, drawn
  only when something changes. `tools/sdl-webos-dvd.patch` is WebOCU Shades' patch of SDL-webOS
  (the shell surface's properties, the input region, the power state, the remote's pointer).
- **Strings** are `assets/strings.tsv` (en ru de es fr pl sr uk); the language is the one chosen in
  Settings, or the TV's, read once.

## Build (docker and make only)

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

## On the TV

Bind the TV once; root's password is asked for and kept with it:

```sh
make tv-add TV=<ip>              # [TV_NAME=tv] [TV_USER=root] [TV_PORT=22]; it ends with a test login
make tv-info                     # every TV target uses the bound TV from now on
```

The binding is an ares-setup-device profile in this project's own Docker volume, `webocu-dvd-home`,
which only the TV targets mount. `make tv-list` shows the bound TVs without their passwords;
`make tv-remove [TV_NAME=…]` forgets one, and `make purge` removes the volume. `TV=<ip>` with
`TV_PASS=…` works without a binding; the password goes to sshpass through the environment.

`tv-fixtures`, `tv-info`, `tv-log` and `tv-state` only read. The other targets change the TV.

| Target | What it does |
|---|---|
| `make tv-add TV=<ip>`, `make tv-list`, `make tv-remove` | the bound TV (see above) |
| `make tv-info` | read only: firmware, fonts, libraries, jail, the app manager's config |
| `make tv-state` | read only: the foreground app, the power state, the app's memory |
| `make tv-log` | read only: the app's log, the watcher's and its `state.json` |
| `make deploy` | builds, installs and launches the ipk |
| `make tv-launch`, `make tv-close`, `make tv-install`, `make tv-uninstall` | the app on the TV |
| `make tv-shot`, `make tv-key K=DOWN` | a screenshot into `build/tv.jpg` (it writes a file in the TV's `/tmp`), or a remote key press |

By hand, as root on the TV (`APP=/media/developer/apps/usr/palm/applications/webocu.dvd`):

```sh
sh $APP/scripts/dvd.sh status          # ok watch=on|off boot=on|off
sh $APP/scripts/dvd.sh watch on|off
sh $APP/scripts/dvd.sh boot on|off
sh $APP/scripts/dvd.sh eject | close
```

## Verified

**In the desktop simulator** (`make shot`, unit tests): the panel with every drive state, without
root, in the dark and light themes and in Russian; the Settings window (General, About);
`dvd.sh` against a made-up tree under busybox sh and dash: mounting each kind, the jails' copies,
a disc that will not mount, ⏏ while the disc is in use, the toast in the app's language and not at
boot, one watcher, Start with TV and its clean-up after an uninstall.

**On a webOS Hub (webOS TV Lite 7.4, 32-bit soft-float userland) with a USB DVD writer:** the
panel in Russian; Auto-mount switched on from it, the drive plugged in while the watcher ran, an
audio CD mounted (nine WAV tracks, seen in Pylon's jail too) with its toast; Auto-mount off and on
again; Start with TV on and off; ⏏. Before this app, the approach itself was checked with a UDF
data DVD: mounted through the TV's FUSE, read in full, and mounted again after an eject.
