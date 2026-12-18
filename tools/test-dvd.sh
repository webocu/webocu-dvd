#!/bin/sh
# Tests pkg/scripts/dvd.sh without a TV, under the shell given as $1 (busybox sh, as on the TV, and
# dash; make test runs both). A made-up tree stands in for the app's folder, its data folder, init.d,
# /proc/mounts and sysfs; stand-ins for the helpers play the drive:
#   discfs probe   answers $T/disc, or the next line of $T/seq (a line "@eject <id>" first writes an
#             eject request, as dvd.sh eject does while the watcher runs); eject fails while $T/busy
#             is there, close while $T/nomotor is
#             a line "@mount <name>" first puts another program's mount of the disc on top
#   discfs udf|cdda, fuseiso   add the mount to $T/mounts under the fsname of -o (a VIDEO_TS folder
#             with $T/video), fail while $T/fail is there (discfs udf also while $T/udffail is); with
#             $T/race another program's mount goes in first, under it
#   fusermount, umount   take the top mount of that path out of $T/mounts, as the kernel does
#   lsdvd     $T/titles titles
#   luna-send writes down every call
# FUSE_DEV is /dev/null (a character device, as /dev/fuse), or $FUSE when set: a TV without FUSE.
# The watcher runs ROUNDS rounds in the foreground, and once in the background (watch on|off).
# Runs in the build container.
#
#   sh tools/test-dvd.sh "busybox sh"
set -eu
SHELL_UNDER_TEST=${1:-sh}
ROOT=$(cd "$(dirname "$0")/.." && pwd)
T=$(mktemp -d)
trap 'pkill -f "$T/" 2>/dev/null || true; rm -rf "$T"' EXIT
ID=webocu.dvd
APPS=$T/apps
APP=$APPS/$ID
DATA=$T/data/$ID
MNT=$T/usb/sr0/sr0
mkdir -p "$APP/scripts" "$APP/helpers/bin" "$T/data" "$T/initd" "$T/bin" "$T/sys/device" "$T/jail"
cp "$ROOT/pkg/scripts/dvd.sh" "$APP/scripts/"
printf '{\n  "id": "%s",\n  "type": "native",\n  "main": "webocu-dvd"\n}\n' "$ID" >"$APP/appinfo.json"
printf 'HL-DT-ST\n' >"$T/sys/device/vendor"
printf 'DVDRAM GP57EB40  \n' >"$T/sys/device/model"
: >"$T/mounts"
printf 'none - 0 0 \n' >"$T/disc"

H=$APP/helpers/bin
cat >"$H/discfs" <<EOF
#!/bin/sh
cmd=\$1
shift
case \$cmd in
udf | cdda)
    if [ \$cmd = udf ] && [ -f "$T/udffail" ]; then echo "discfs udf: \$1: no UDF file system" >&2; exit 1; fi
    FAKE_NAME="discfs \$cmd" FAKE_TYPE=\$cmd exec "$T/bin/fakefs" "\$@" ;;
unlock) echo unlock >>"$T/helpers.log"; exit 0 ;;
close)
    if [ -f "$T/nomotor" ]; then echo "discfs close: \$1: Input/output error" >&2; exit 1; fi
    echo close >>"$T/helpers.log"
    printf 'busy - 0 0 \n' >"$T/disc"
    exit 0 ;;
eject)
    if [ -f "$T/busy" ]; then echo "discfs eject: \$1: busy" >&2; exit 3; fi
    echo eject >>"$T/helpers.log"
    printf 'open - 0 0 \n' >"$T/disc"
    exit 0 ;;
esac
while [ -s "$T/seq" ]; do
    l=\$(head -n 1 "$T/seq")
    tail -n +2 "$T/seq" >"$T/seq.new" && mv "$T/seq.new" "$T/seq"
    case \$l in
    "@eject "*)
        n=\$(( \$(cat "$T/ejectn" 2>/dev/null || echo 0) + 1 ))
        echo \$n >"$T/ejectn"
        echo "\${l#@eject } 17000000\$n" >"$T/eject" ;;
    "@mount "*) echo "\${l#@mount } $MNT fuse.udf ro,nosuid,nodev 0 0" >>"$T/mounts" ;;
    *) printf '%s\n' "\$l" >"$T/disc"; break ;;
    esac
done
cat "$T/disc"
EOF
cat >"$T/bin/fakefs" <<EOF
#!/bin/sh
# fuseiso as itself; discfs udf|cdda through FAKE_NAME and FAKE_TYPE
name=\${FAKE_NAME:-\$(basename "\$0")}
type=\${FAKE_TYPE:-\$name}
[ "\$1" = -n ] && shift
echo "\$name \$*" >>"$T/helpers.log"
if [ -f "$T/fail" ]; then echo "\$name: bad volume descriptor" >&2; exit 1; fi
src=\$1
for a; do case \$a in *fsname=*) src=\${a#*fsname=}; src=\${src%%,*} ;; esac; done
[ -f "$T/race" ] && echo "/dev/sr0:race \$2 fuse.udf ro,nosuid,nodev 0 0" >>"$T/mounts"
echo "\$src \$2 fuse.\$type ro,nosuid,nodev 0 0" >>"$T/mounts"
[ -f "$T/video" ] && mkdir -p "\$2/VIDEO_TS"
exit 0
EOF
cp "$T/bin/fakefs" "$H/fuseiso"
cat >"$H/lsdvd" <<EOF
#!/bin/sh
echo "Disc Title: \$(basename "\$1")"
n=\$(cat "$T/titles" 2>/dev/null || echo 0)
i=0
while [ \$i -lt \$n ]; do i=\$((i + 1)); echo "Title: \$i, Length: 01:00:00.000 Chapters: 10"; done
EOF
cat >"$T/bin/unmount" <<EOF
#!/bin/sh
for m; do :; done
echo "\$(basename "\$0") \$*" >>"$T/helpers.log"
awk -v m="\$m" '{ l[NR] = \$0; if (\$2 == m) top = NR } END { for (i = 1; i <= NR; i++) if (i != top) print l[i] }' "$T/mounts" >"$T/mounts.new"
mv "$T/mounts.new" "$T/mounts"
grep -q " \$m " "$T/mounts" || rm -rf "\$m/VIDEO_TS"
EOF
cp "$T/bin/unmount" "$T/bin/fusermount"
cp "$T/bin/unmount" "$T/bin/umount"
cat >"$T/bin/luna-send" <<EOF
#!/bin/sh
while [ \$# -gt 2 ]; do shift; done
echo "\$1 \$2" >>"$T/calls.log"
echo '{"returnValue":true}'
EOF
chmod 755 "$H"/* "$T"/bin/*

# Under busybox, the tools the script calls are busybox's applets too, as on the TV.
TOOLS_PATH=$PATH
case $SHELL_UNDER_TEST in
busybox*)
    mkdir -p "$T/applets"
    for a in awk basename cat cp cut date dirname grep head kill ln mkdir mv readlink rm sed sleep tail tr wc; do
        ln -s "$(command -v busybox)" "$T/applets/$a"
    done
    TOOLS_PATH=$T/applets:$PATH
    ;;
esac

run() { # script, args...
    s=$1
    shift
    env PATH="$TOOLS_PATH" APP_ID= APPS="$APPS" DATA_ROOT="$T/data" INITD="$T/initd" DVD_DEV=/dev/sr0 \
        FUSE_DEV="${FUSE:-/dev/null}" \
        SYS_BLOCK="$T/sys" DVD_MNT="$MNT" JAILS="$T/jail" MOUNTS="$T/mounts" PIDF="$T/watch.pid" \
        EJECTF="$T/eject" OUTF="$T/mount.out" LUNA_SEND="$T/bin/luna-send" UMOUNT="$T/bin/umount" \
        FUSERMOUNT="$T/bin/fusermount" STEP=${STEP:-0} GONE_WAIT=0 TRIES=2 ROUNDS=${ROUNDS:-1} DVD_START=${DVD_START:-0} \
        $SHELL_UNDER_TEST "$s" "$@" | tail -n 1
}
rounds() { # how many, then the drive's answers for them
    r=$1
    shift
    printf '%s\n' "$@" >"$T/seq"
    ROUNDS=$r run "$APP/scripts/dvd.sh" daemon "${BOOT:-}" >/dev/null
}
field() { # key: its value in state.json, as written
    sed -n "s/.*\"$1\":\\(\"[^\"]*\"\\|[a-z0-9]*\\).*/\\1/p" "$DATA/state.json"
}
srcs() { # the names of the mounts at MNT, the first one first
    awk -v m="$MNT" '$2 == m { print $1 }' "$T/mounts" | tr '\n' ' ' | sed 's/ $//'
}
count() { # pattern file
    grep -c "$1" "$2" 2>/dev/null || true
}
fails=0
check() { # what, got, want
    if [ "$2" = "$3" ]; then
        echo "ok    $1"
    else
        echo "FAIL  $1: got '$2', want '$3'"
        fails=$((fails + 1))
    fi
}

DVD=$APP/scripts/dvd.sh
UDF="udf 00000000000000a1 4700000000 0 MY DISC"
ISO="iso 00000000000000b2 650000000 0 BACKUP"
CDA="audio 00000000000000c3 0 12 "

# ---- status (no watcher) ----
printf 'nodrive - 0 0 \n' >"$T/disc"
check "status, no drive" "$(run "$DVD" status)" "ok watch=off boot=off"
check "the data folder root makes: the app writes, root's files stay root's" "$(stat -c %a "$DATA")" "1777"
check "state: no drive" "$(field drive) $(field kind) $(field watch)" 'false "nodrive" false'
check "state: the drive's name from sysfs" "$(field model)" '"HL-DT-ST DVDRAM GP57EB40"'
printf '%s\n' "$UDF" >"$T/disc"
run "$DVD" status >/dev/null
check "state: a disc, not mounted" "$(field kind) $(field label) $(field mounted) $(field size)" '"udf" "MY DISC" false 4700000000'
before=$(cat "$DATA/state.json")
touch -d '2000-01-01' "$DATA/state.json"
run "$DVD" status >/dev/null
check "state unchanged: not written" "$(find "$DATA/state.json" -newer "$T/disc" | wc -l | tr -d ' ')" "0"
check "state unchanged: the same" "$(cat "$DATA/state.json")" "$before"

# ---- the watcher ----
rounds 1 "$UDF"
check "UDF: mounted with discfs udf" "$(count "^discfs udf /dev/sr0 $MNT -o allow_other" "$T/helpers.log")" "1"
check "UDF: in the mounts, under our name" "$(srcs) $(count " $MNT fuse.udf " "$T/mounts")" "webocu.dvd:00000000000000a1 1"
check "UDF: state" "$(field mounted) $(field watch) $(field path) $(field video)" "true true \"$MNT\" false"
check "UDF: announced" "$(grep -c 'createToast.*"message":"Disc: MY DISC"' "$T/calls.log")" "1"
check "UDF: the toast as the app" "$(grep -c '"sourceId":"webocu.dvd"' "$T/calls.log")" "1"
check "no pid file left" "$([ -f "$T/watch.pid" ] && echo there || echo gone)" "gone"
rounds 3 "$UDF" "$UDF" "$UDF"
check "a watcher's leftover mount is replaced" "$(count " $MNT " "$T/mounts")" "1"
check "the same disc: mounted once" "$(count '^discfs udf' "$T/helpers.log")" "2"
check "the same disc: announced once" "$(count createToast "$T/calls.log")" "2"
: >"$T/helpers.log"
rounds 1 "open - 0 0 "
check "tray open: unmounted" "$(count " $MNT " "$T/mounts")" "0"
check "tray open: with fusermount" "$(count "^fusermount -u $MNT" "$T/helpers.log")" "1"
check "tray open: state" "$(field kind) $(field mounted) $(field label)" '"open" false ""'

# ISO: fuseiso, then the tray unlocked; a jail's copy unmounted with it.
: >"$T/helpers.log"
rounds 1 "$ISO"
check "ISO: fuseiso" "$(count "^fuseiso /dev/sr0 $MNT -o allow_other,ro" "$T/helpers.log")" "1"
check "ISO: the tray unlocked" "$(count '^unlock' "$T/helpers.log")" "1"
echo "/dev/sr0 $T/jail/com.example.pylon$MNT fuse.fuseiso ro 0 0" >>"$T/mounts"
rounds 1 "none - 0 0 "
check "gone: the jail's copy unmounted" "$(count "^umount -l $T/jail/com.example.pylon$MNT" "$T/helpers.log")" "1"
check "gone: nothing mounted" "$(wc -l <"$T/mounts" | tr -d ' ')" "0"

# A bridge disc discfs udf cannot read: fuseiso; a disc nothing reads: tried once, the error kept.
: >"$T/helpers.log"
touch "$T/udffail"
rounds 1 "$UDF"
check "UDF fails: fuseiso instead" "$(count '^fuseiso' "$T/helpers.log") $(field mounted)" "1 true"
rm "$T/udffail"
rounds 1 "none - 0 0 "
: >"$T/helpers.log"
touch "$T/fail"
rounds 3 "$ISO" "$ISO" "$ISO"
check "a disc that will not mount: tried once" "$(count '^fuseiso' "$T/helpers.log")" "1"
check "its error in the state" "$(field error) $(field mounted)" '"fuseiso: bad volume descriptor" false'
rm "$T/fail"
rounds 2 "none - 0 0 " "$ISO"
check "the same disc again after the tray: tried again" "$(count '^fuseiso' "$T/helpers.log") $(field error)" '2 ""'
rounds 1 "none - 0 0 "

# A TV whose kernel has no FUSE: no helper runs, the reason goes to the state, tried once.
: >"$T/helpers.log"
FUSE=$T/nofuse
rounds 3 "$UDF" "$UDF" "$UDF"
FUSE=
check "no FUSE: no helper run" "$(wc -l <"$T/helpers.log" | tr -d ' ') $(field mounted)" "0 false"
check "no FUSE: the reason in the state" "$(field error)" "\"this TV's kernel has no FUSE ($T/nofuse)\""
check "no FUSE: tried once" "$(count 'could not mount the udf disc.*no FUSE' "$DATA/dvd.log")" "1"
rounds 1 "none - 0 0 "

# Another program's mount of the disc (Pylon's usb-mount.sh names its own /dev/sr0:<id>): the first
# mount stays, whoever made it.
: >"$T/helpers.log"
echo "/dev/sr0:p1 $MNT fuse.udf ro 0 0" >>"$T/mounts"
toasts=$(count createToast "$T/calls.log")
rounds 2 "$UDF" "$UDF"
check "another program's mount: no helper run" "$(wc -l <"$T/helpers.log" | tr -d ' ')" "0"
check "another program's mount: used as it is" "$(srcs) $(field mounted)" "/dev/sr0:p1 true"
check "another program's mount: announced once" "$(count createToast "$T/calls.log")" "$((toasts + 1))"
check "another program's mount: in the log" "$(count 'mounted by another program (/dev/sr0:p1)' "$DATA/dvd.log")" "1"
rounds 1 "open - 0 0 "
check "the tray open: another program's mount unmounted too" "$(count " $MNT " "$T/mounts")" "0"
touch "$T/race"
rounds 2 "$UDF" "$UDF"
rm "$T/race"
check "mounted at the same moment, the other first: ours taken away" "$(srcs) $(field mounted)" "/dev/sr0:race true"
check "the race in the log" "$(count 'the later one (webocu.dvd:00000000000000a1) taken away' "$DATA/dvd.log")" "1"
rounds 1 "none - 0 0 "
: >"$T/helpers.log"
rounds 3 "$UDF" "@mount /dev/sr0:late" "$UDF" "$UDF"
check "mounted at the same moment, ours first: the other taken away" "$(srcs) $(count '^discfs udf' "$T/helpers.log")" "webocu.dvd:00000000000000a1 1"
rounds 1 "none - 0 0 "

# Audio CD, DVD-Video: their own toasts, from notify.txt in the app's language.
printf 'audio=Аудио-CD: {n} треков\nvideo=DVD-Video «{label}», титров: {n}\nunnamed=без названия\nudf=Диск: {label}\n' >"$DATA/notify.txt"
rounds 1 "$CDA"
check "audio: discfs cdda" "$(count "^discfs cdda /dev/sr0 $MNT" "$T/helpers.log")" "1"
check "audio: state" "$(field kind) $(field tracks) $(field mounted)" '"audio" 12 true'
check "audio: the toast in the app's language" "$(grep -c '"message":"Аудио-CD: 12 треков"' "$T/calls.log")" "1"
rounds 1 "none - 0 0 "
touch "$T/video"
echo 3 >"$T/titles"
rounds 1 "udf 00000000000000d4 7900000000 0 MOVIE"
check "DVD-Video: found" "$(field video) $(field titles)" "true 3"
check "DVD-Video: the toast" "$(grep -c '"message":"DVD-Video «MOVIE», титров: 3"' "$T/calls.log")" "1"
rounds 1 "none - 0 0 "
check "DVD-Video gone: state" "$(field video) $(field titles)" "false 0"
rm "$T/video" "$T/titles"
rounds 1 "udf 00000000000000e5 4000000000 0 "
check "no name: the toast says so" "$(grep -c '"message":"Диск: без названия"' "$T/calls.log")" "1"
rounds 1 "none - 0 0 "

# No toast when the settings say so; none for the disc already there at boot.
printf '{"notify": false}' >"$DATA/settings.json"
toasts=$(count createToast "$T/calls.log")
rounds 1 "$UDF"
check "notify off: no toast" "$(count createToast "$T/calls.log")" "$toasts"
rm "$DATA/settings.json"
rounds 1 "none - 0 0 "
BOOT=boot rounds 3 "busy - 0 0 " "busy - 0 0 " "$UDF"
check "at boot: the disc is mounted" "$(field mounted)" "true"
check "at boot: not announced" "$(count createToast "$T/calls.log")" "$toasts"
rounds 2 "none - 0 0 " "$UDF"
check "a disc put in later: announced" "$(count createToast "$T/calls.log")" "$((toasts + 1))"

# ---- eject ----
: >"$T/helpers.log"
printf '%s\n' "$UDF" >"$T/disc"
check "eject" "$(run "$DVD" eject)" "ok ejected"
check "eject: unmounted first" "$(count " $MNT " "$T/mounts")" "0"
check "eject: the tray" "$(count '^eject' "$T/helpers.log")" "1"
check "eject: the request" "$(cut -d' ' -f1 "$T/eject")" "00000000000000a1"
echo "/dev/sr0:p3 $MNT fuse.udf ro 0 0" >>"$T/mounts"
printf '%s\n' "$UDF" >"$T/disc"
check "eject: another program's mount as well" "$(run "$DVD" eject) $(count " $MNT " "$T/mounts")" "ok ejected 0"
rounds 1 "$UDF"
touch "$T/busy"
printf '%s\n' "$UDF" >"$T/disc"
check "eject while busy" "$(run "$DVD" eject)" "error busy"
check "eject while busy: the request withdrawn" "$(cut -d' ' -f1 "$T/eject")" "-"
rm "$T/busy"
check "close" "$(run "$DVD" close)" "ok closed"
touch "$T/nomotor"
check "close without a tray motor" "$(run "$DVD" close)" "error discfs close: /dev/sr0: Input/output error"
rm "$T/nomotor"
: >"$T/helpers.log"
# The watcher holds a disc back while it is on its way out, until the tray has been open.
rounds 4 "$UDF" "@eject 00000000000000a1" "$UDF" "$UDF" "open - 0 0 "
check "held back: unmounted" "$(count "^fusermount" "$T/helpers.log") $(count '^discfs udf' "$T/helpers.log")" "1 1"
rounds 1 "$UDF"
check "a new watcher takes an old request as used" "$(count '^discfs udf' "$T/helpers.log")" "2"
: >"$T/helpers.log"
rounds 4 "$UDF" "@eject 00000000000000a1" "$UDF" "open - 0 0 " "$UDF"
check "the same disc back after the tray: mounted" "$(count '^discfs udf' "$T/helpers.log") $(field mounted)" "2 true"
rounds 1 "none - 0 0 "

# ---- boot on|off, the copy, the app gone ----
LINK=$T/initd/00_webocu_dvd_autostart
check "boot on" "$(run "$DVD" boot on)" "ok watch=off boot=on"
check "the link's name has no dot" "$(ls "$T/initd")" "00_webocu_dvd_autostart"
check "the link points at the copy" "$(readlink "$LINK")" "$DATA/dvd.sh"
check "the copy is executable" "$([ -x "$DATA/dvd.sh" ] && echo yes)" "yes"
check "status through the link" "$(run "$LINK" status)" "ok watch=off boot=on"
echo "# an older copy" >>"$DATA/dvd.sh"
run "$DVD" status >/dev/null
check "status puts the package's script in place of an older copy" "$(cmp "$DATA/dvd.sh" "$DVD" && echo same)" "same"
check "the boot link returns at once" "$(run "$LINK")" ""
check "boot off" "$(run "$DVD" boot off)" "ok watch=off boot=off"
check "no link, no copy" "$(ls "$T/initd" | wc -l | tr -d ' ') $([ -f "$DATA/dvd.sh" ] && echo there || echo gone)" "0 gone"
run "$DVD" boot on >/dev/null
rounds 1 "$UDF"
rm "$APP/appinfo.json"
rounds 1 "$UDF"
check "uninstalled: the link removed" "$(ls "$T/initd" | wc -l | tr -d ' ')" "0"
check "uninstalled: the copy removed" "$([ -f "$DATA/dvd.sh" ] && echo there || echo gone)" "gone"
check "uninstalled: unmounted" "$(count " $MNT " "$T/mounts")" "0"
check "not installed: no boot on" "$(run "$DVD" boot on)" "error webocu.dvd is not installed"
printf '{"id":"%s"}\n' "$ID" >"$APP/appinfo.json"
for bad in 'a;b' '.x' '-x' 'a b' "\$(id)"; do
    check "refuses '$bad'" "$(env APP_ID="$bad" $SHELL_UNDER_TEST "$DVD" status)" "error bad id"
done
check "an unknown command" "$(run "$DVD" frobnicate)" "error usage: dvd.sh status | watch on|off | boot on|off | eject | close"

# ---- watch on|off: the watcher in the background ----
: >"$T/seq"
printf '%s\n' "$UDF" >"$T/disc"
check "watch on" "$(STEP=0.2 ROUNDS=0 DVD_START=1 run "$DVD" watch on)" "ok watch=on boot=off"
pid=$(cat "$T/watch.pid")
i=0
while [ "$(field mounted)" != true ] && [ $i -lt 50 ]; do sleep 0.1; i=$((i + 1)); done
check "watching: mounted" "$(field mounted) $(field watch)" "true true"
check "watch on again: the same watcher" "$(ROUNDS=0 DVD_START=1 run "$DVD" watch on) $(cat "$T/watch.pid")" "ok watch=on boot=off $pid"
check "status while watching" "$(run "$DVD" status)" "ok watch=on boot=off"
check "watch off" "$(run "$DVD" watch off)" "ok watch=off boot=off"
check "watch off: unmounted" "$(count " $MNT " "$T/mounts") $(field watch) $(field mounted)" "0 false false"
check "watch off: no pid file" "$([ -f "$T/watch.pid" ] && echo there || echo gone)" "gone"
check "a log" "$(count 'watcher .* stopped' "$DATA/dvd.log")" "1"
echo "/dev/sr0:p2 $MNT fuse.udf ro 0 0" >>"$T/mounts"
check "watch on, another program's mount" "$(STEP=0.2 ROUNDS=0 DVD_START=1 run "$DVD" watch on)" "ok watch=on boot=off"
i=0
while [ "$(field mounted)" != true ] && [ $i -lt 50 ]; do sleep 0.1; i=$((i + 1)); done
check "watch off: another program's mount stays" "$(run "$DVD" watch off) $(srcs)" "ok watch=off boot=off /dev/sr0:p2"

[ "$fails" -eq 0 ] || {
    echo "$fails failed ($SHELL_UNDER_TEST)"
    exit 1
}
echo "all passed ($SHELL_UNDER_TEST)"
