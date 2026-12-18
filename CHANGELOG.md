# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.0] - 2026-12-18

### Added

- DVD-Video with CSS: `discfs udf` decrypts the VOB files with libdvdcss 1.4.3, so players read the
  disc as a copy of its `VIDEO_TS` folder. The drive's region must match the disc's.
- Pylon's own disc mounting (its "Share USB drives with root"): the first mount at
  `/tmp/usb/sr0/sr0` stays, whoever made it. A disc Pylon mounted is used as it is (titles, the
  toast); of two mounts made at the same moment the later one is taken away; Auto-mount off
  unmounts only ours. Our mounts are named `webocu.dvd:<disc id>` in `/proc/mounts`.
- A TV whose kernel has no FUSE: the panel shows "this TV's kernel has no FUSE (/dev/fuse)" instead
  of trying to mount.

### Changed

- The disc helpers no longer use the TV's libraries, so they work on webOS versions without
  `libfuse.so.2`: `cdprobe`, `udffs` and `cddafs` are now one program, `discfs` (`probe`, `unlock`,
  `eject`, `close`, `udf`, `cdda`), linked fully statically with libfuse, libdvdcss and glibc;
  `lsdvd` is static too and no longer looks for libdvdcss on the TV; `fuseiso` has libfuse inside
  and still uses the TV's glib, zlib and glibc. Only the kernel's FUSE and CD/DVD driver are needed.

## [0.1.0] - 2026-12-17

### Added

- The first version: a USB CD/DVD drive on a webOS TV, the disc mounted read only through the TV's
  own FUSE at `/tmp/usb/sr0/sr0`.
- Disc helpers built with the webOS NDK: `cdprobe`, `udffs` (libudfread), `cddafs` (libcdio),
  `fuseiso` (with Debian's patches) and `lsdvd` (libdvdread); data CD/DVD in UDF or ISO 9660, UDF
  bridge, DVD-Video, audio CD.
- `pkg/scripts/dvd.sh`, as root: the watcher (auto-mount), Start with TV (an init.d link that cleans
  itself up after an uninstall), eject and close the tray, the state for the app in `state.json`, a
  TV toast when a disc is mounted.
- The panel, after WebOCU Shades': the disc, Auto-mount, Start with TV, Disc notification, the drive,
  ⏏; the Settings window with General, Appearance and About; eight languages.
