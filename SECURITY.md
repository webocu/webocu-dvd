# Security Policy

## Supported versions

Only the latest release receives fixes.

## Reporting a vulnerability

Please do **not** open a public issue for a security problem.

Use GitHub's private vulnerability reporting instead: open the **Security** tab of this repository and choose **Report a vulnerability**. Describe the problem, the version, the TV model and firmware if relevant, and the steps to reproduce it. You will get an answer as soon as the maintainer can read the report.

## What matters here

- The app asks the Homebrew Channel to run `pkg/scripts/dvd.sh` as root: `status`, `watch on|off`,
  `boot on|off`, `eject`, `close`. The watcher it starts runs as root and mounts discs with the
  package's helpers (`helpers/bin`), which parse what is on the disc: a disc is untrusted input.
- `boot on` links a copy of `dvd.sh` into `/var/lib/webosbrew/init.d`, so it runs as root at every
  boot. The copy lives in the app's data folder under `/media/developer`, which other Developer Mode
  apps can write to as well.
- The watcher reads the app's `settings.json` and `notify.txt` and writes `state.json`, `dvd.log`
  and files in `/tmp`. A flaw that lets another app, a crafted disc or another device on the network
  run code as root through any of these is in scope.
- The Makefile reaches a rooted TV over ssh as root, with your keys or `TV_PASS` (handed to sshpass
  through the environment). The default password of the webosbrew root image (`alpine`) is a public
  default of that image, not a secret of this project. Change it on your TV if it is reachable from a
  network you do not trust.
