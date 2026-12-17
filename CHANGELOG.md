# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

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
