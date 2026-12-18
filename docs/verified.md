# Verified

**In the desktop simulator** (`make shot`, unit tests): the panel with every drive state, without
root, in the dark and light themes and in Russian; the Settings window (General, About);
`dvd.sh` against a made-up tree under busybox sh and dash: mounting each kind, the jails' copies,
a disc that will not mount, ⏏ while the disc is in use, the toast in the app's language and not at
boot, one watcher, Start with TV and its clean-up after an uninstall, a TV without FUSE, a disc
another program (Pylon) mounted, two mounts made at the same moment. The static helpers under
qemu-arm without any library of the TV's (`discfs probe` on ISO, UDF and UDF bridge images).

**On a webOS Hub (webOS TV Lite 7.4, 32-bit soft-float userland) with a USB DVD writer:** the
panel in Russian; Auto-mount switched on from it, the drive plugged in while the watcher ran, an
audio CD mounted (nine WAV tracks, seen in Pylon's jail too) with its toast; Auto-mount off and on
again; Start with TV on and off; ⏏. Before this app, the approach itself was checked with a UDF
data DVD: mounted through the TV's FUSE, read in full, and mounted again after an eject.

**Not yet on a TV:** the static helpers of 0.2.0, CSS decryption (no scrambled DVD-Video has been
at hand, for Pylon's copy of the code either), and the app next to Pylon's own disc mounting.
