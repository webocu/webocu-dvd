# Install

| | |
|---|---|
| App id | `webocu.dvd` |
| Package | ipk, `type: native`; the app runs in the Developer Mode jail |
| Root | required for mounting: `pkg/scripts/dvd.sh` runs as root through the Homebrew Channel (`luna://org.webosbrew.hbchannel.service/exec`) |
| Discs | data CD/DVD in UDF or ISO 9660 (Joliet, Rock Ridge), UDF bridge, DVD-Video, audio CD |
| Licence | MIT; the bundled SDL-webOS (zlib) and the disc helpers (GPL, LGPL) are listed in [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md) |

## From the Homebrew Channel (rooted TV)

1. Open the Homebrew Channel, then **Settings → Add repository**.
2. Enter `https://webocu.github.io/`
3. Open **WebOCU DVD** in the list and press **Install**.

## With the webOS CLI

Download `webocu.dvd_<version>_arm.ipk` from
[Releases](https://github.com/webocu/webocu-dvd/releases), then:

```sh
ares-install --device tv webocu.dvd_<version>_arm.ipk
ares-launch  --device tv webocu.dvd
```

On a rooted TV `make tv-install` installs it over ssh, once `make tv-add TV=<ip>` has bound the TV
(see [On the TV](tv.md)).
