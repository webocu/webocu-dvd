# WebOCU DVD

Reads discs from a USB CD/DVD drive on a webOS TV. The TV sees the drive but cannot read discs; the
app mounts them at `/tmp/usb/sr0/sr0`, where players and file managers find them, and a small panel
shows what is in the drive. Root is required.

![The main panel](docs/images/panel.png)

- [Install](docs/install.md)
- [The panel](docs/panel.md)
- [Settings](docs/settings.md)
- [How it works](docs/how-it-works.md)
- [Build](docs/build.md)
- [On the TV](docs/tv.md)
- [Verified](docs/verified.md)

MIT licence; the bundled parts, the GPL and LGPL disc helpers among them, are listed in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
