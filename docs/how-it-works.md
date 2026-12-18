# How it works

A USB CD/DVD drive on a webOS TV. The TV's kernel sees the drive (`/dev/sr0`) but has no file system
for discs, so nothing mounts it. WebOCU DVD mounts the disc through the TV's own FUSE, read only, at
`/tmp/usb/sr0/sr0`: the place the TV gives a USB stick, where file managers and players find it. A
small panel in the top-left corner, after LG's Quick Settings, shows the disc and switches auto-mount.
A native webOS app in Rust and SDL2, on the kit of [WebOCU Shades](https://github.com/webocu/webocu-shades).

- **The helpers** (`helpers/`, built with the webOS NDK by `make helpers`) need from the TV only
  its kernel: FUSE (`/dev/fuse`) and the CD/DVD driver. `discfs` and `lsdvd` are linked fully
  statically (glibc 2.12 too, so the kernel must be 3.10 or newer); `fuseiso` has libfuse inside and
  uses the TV's glib, zlib and glibc, as the app does. `make helpers` fails when a helper needs
  anything else. On a TV without FUSE the panel says so instead of mounting.

  | Helper | Disc | Made of |
  |---|---|---|
  | `discfs probe` | what is in the drive: the kind, a fingerprint, the size, the tracks, the volume label | `helpers/src/cdprobe.c` |
  | `discfs unlock`, `eject`, `close` | the tray | `helpers/src/cdprobe.c` |
  | `discfs udf` | UDF: data DVD/CD, DVD-Video (CSS decrypted), UDF bridge | `helpers/src/udffs.c` + libudfread, libdvdcss, libfuse |
  | `discfs cdda` | audio CD, one WAV a track | `helpers/src/cddafs.c` + libcdio, libfuse |
  | `fuseiso` | ISO 9660, Joliet, Rock Ridge | fuseiso 20070708 with Debian's patches, libfuse |
  | `lsdvd` | a DVD-Video's titles | lsdvd 0.17 + libdvdread |

  The drive is opened with `O_NONBLOCK`, which neither locks the tray nor fails on an audio CD, so
  the drive's own eject button keeps working while a disc is mounted. fuseiso opens it the usual
  way; the tray is unlocked after it. A UDF bridge disc that libudfread cannot read is mounted as ISO
  9660. Nothing on a disc is written.

  A scrambled DVD-Video (CSS): `discfs udf` has libdvdcss authenticate with the drive and decrypts
  the VOB files as they are read, so players see the disc as a copy of its `VIDEO_TS` folder. The
  drive's region must match the disc's (a drive set to another region reads nothing); libdvdcss
  keeps no key files (`DVDCSS_CACHE=off`).
- **The watcher** (`pkg/scripts/dvd.sh daemon`, as root, busybox sh) asks `discfs probe` every 2 s. A new
  disc is mounted with the helper for its kind; a disc that goes away is unmounted, with the copies
  the apps' jails made of the mount (`/var/palm/jail/<app>/tmp/usb/sr0/sr0`). A disc that will not
  mount is tried once until the tray opens. ⏏ unmounts first, then ejects; the watcher leaves that
  disc alone until the tray has been open. One watcher at a time (a pid file, checked against
  `/proc/<pid>/cmdline`).
- **Pylon and other programs** may mount the disc at `/tmp/usb/sr0/sr0` too (Pylon does, with its
  "Share USB drives with root" on). The first mount stays, whoever made it. The watcher names its
  own `webocu.dvd:<disc id>` in `/proc/mounts` (Pylon names its `/dev/sr0:<disc id>` and leaves
  others' alone); a disc another program mounted is used as it is (its titles, the toast). If two
  programs mounted it at the same moment, the watcher takes the later mount away within a round.
  A disc that leaves the drive, or ⏏, unmounts whatever is there; Auto-mount off only our mount.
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
