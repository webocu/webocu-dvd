#!/bin/sh
# WebOCU DVD: everything the app does as root. The app calls it through the Homebrew Channel's exec;
# the Homebrew Channel runs its init.d link at boot.
#
#   sh dvd.sh status         state.json brought up to date (the drive is asked now when no watcher
#                            runs); last line "ok watch=on|off boot=on|off"
#   sh dvd.sh watch on|off   the watcher now: started, or stopped (the disc is unmounted)
#   sh dvd.sh boot on|off    the watcher at every TV start: an init.d link (on also starts it now)
#   sh dvd.sh eject          unmount the disc and open the tray
#   sh dvd.sh close          close the tray
#   <link> (no argument)     at boot (run-parts): starts the watcher in the background and returns
#   sh dvd.sh daemon [boot]  the watcher itself
#
# Every command prints its answer on the last line, "ok ..." or "error <why>", and exits 0: the
# Homebrew Channel answers a non-zero exit with an error of its own, which the app would read as
# "no root".
#
# The watcher looks at the drive every STEP seconds (discfs probe, from the package's helpers/bin)
# and keeps the disc mounted, read only, at /tmp/usb/sr0/sr0, through the kernel's FUSE:
#   udf    data DVD/CD in UDF, DVD-Video, UDF bridge   helpers/bin/discfs udf
#   iso    ISO 9660 CD/DVD, Joliet, Rock Ridge         helpers/bin/fuseiso
#   audio  audio CD, one WAV a track                   helpers/bin/discfs cdda
# /tmp/usb/<disk>/<partition> is where the TV mounts USB drives, so Pylon's usb-mount.sh shares the
# disc into Pylon as it does a USB partition. Pylon can mount discs there itself: the first mount
# stays, whoever made it. Ours are named "<app id>:<disc id>" in /proc/mounts; another program's
# mount of the disc is used as it is, and of two mounts made at the same moment the later one is
# taken away (settle). A disc that goes away is unmounted, whoever mounted it, with the copies the
# apps' jails have of it; Auto-mount off unmounts only ours. What the watcher sees goes to
# state.json in the app's data folder (written only when it changes), which the app reads without
# root. A disc it finds mounted is announced with a TV toast unless the settings say
# "notify":false; the texts come from notify.txt, which the app writes in its language. At boot a
# disc already in the drive is not announced.
#
# The init.d link follows the other webocu apps (webocu-shades' autostart.sh): run-parts skips names
# with a dot and files without the x bit, so the link is 00_<id with _ for every other character>_
# autostart and points at a 755 copy of this script in the data folder, never into the app's folder;
# the copy starts the app's own script. When the app is gone (appinfo.json missing twice, GONE_WAIT
# seconds apart: an update makes it vanish for a moment) the link and the copy are removed.
#
# Everything outside the TV's own paths can be set from the environment (tools/test-dvd.sh):
# APP_ID APPS DATA_ROOT INITD HELPERS DVD_DEV FUSE_DEV SYS_BLOCK DVD_MNT JAILS MOUNTS PROC PIDF EJECTF OUTF LUNA_SEND
# UMOUNT FUSERMOUNT STEP GONE_WAIT TRIES ROUNDS (the watcher's rounds; 0: for ever) DVD_START

SELF=$(readlink -f "$0" 2>/dev/null || echo "$0")
HERE=$(cd "$(dirname "$SELF")" && pwd)
# The app: the folder above scripts/ in the package, or the data folder the copy lives in.
if [ -z "${APP_ID:-}" ]; then
    case $(basename "$HERE") in
    scripts) APP_ID=$(basename "$(dirname "$HERE")") ;;
    *) APP_ID=$(basename "$HERE") ;;
    esac
fi
case $APP_ID in
"" | .* | -* | *[!A-Za-z0-9._-]*)
    echo "error bad id"
    exit 0
    ;;
esac
SAFE=$(printf '%s' "$APP_ID" | tr -c 'A-Za-z0-9_' '_')
APPS=${APPS:-/media/developer/apps/usr/palm/applications}
APP_DIR=$APPS/$APP_ID
DATA=${DATA_ROOT:-/media/developer/apps/var/lib/webocu}/$APP_ID
INITD=${INITD:-/var/lib/webosbrew/init.d}
LINK=$INITD/00_${SAFE}_autostart
COPY=$DATA/dvd.sh
STATE=$DATA/state.json
SETTINGS=$DATA/settings.json
NOTIFY=$DATA/notify.txt
LOGF=$DATA/dvd.log
HELPERS=${HELPERS:-$APP_DIR/helpers/bin}
DEV=${DVD_DEV:-/dev/sr0}
FUSE_DEV=${FUSE_DEV:-/dev/fuse}
SYS_BLOCK=${SYS_BLOCK:-/sys/block/$(basename "$DEV")}
MNT=${DVD_MNT:-/tmp/usb/sr0/sr0}
JAILS=${JAILS:-/var/palm/jail}
MOUNTS=${MOUNTS:-/proc/mounts}
PROC=${PROC:-/proc}
PIDF=${PIDF:-/tmp/${SAFE}_watch.pid}
EJECTF=${EJECTF:-/tmp/${SAFE}_eject}
# What a mount said: a file, not a pipe (a FUSE helper going to the background with the pipe still
# open would keep $(...) waiting).
OUTF=${OUTF:-/tmp/${SAFE}_mount.out}
LUNA_SEND=${LUNA_SEND:-luna-send}
UMOUNT=${UMOUNT:-umount}
FUSERMOUNT=${FUSERMOUNT:-fusermount}
STEP=${STEP:-2}
GONE_WAIT=${GONE_WAIT:-15}
TRIES=${TRIES:-10}

# The data folder. The app makes it at its start; when root makes it first (the folder was removed),
# the app (its own user) must still write its settings there: open to all, with the sticky bit, so
# that nobody else can replace root's files in it (the boot copy of this script among them).
data_dir() {
    [ -d "$DATA" ] && return 0
    mkdir -p "$DATA" && chmod 1777 "$DATA"
}

log() {
    [ -d "$DATA" ] || return 0
    echo "$(date '+%Y-%m-%d %H:%M:%S') $*" >>"$LOGF" 2>/dev/null
    if [ "$(wc -c <"$LOGF" 2>/dev/null || echo 0)" -gt 65536 ]; then
        tail -n 300 "$LOGF" >"$LOGF.new" 2>/dev/null && mv -f "$LOGF.new" "$LOGF"
    fi
}

# A luna call as root, as the app (-a: a toast then carries the app's icon). The reply on one line:
# luna-send writes nothing into a pipe on some firmwares, a variable takes it.
luna() {
    r=$($LUNA_SEND -n 1 -a "$APP_ID" "$1" "$2" </dev/null 2>&1)
    printf '%s' "$r" | tr -d '\n'
}

# ---- the link and the copy (as webocu-shades' autostart.sh) ------------------------------------

link_ours() {
    [ -L "$LINK" ] && [ "$(readlink -f "$LINK" 2>/dev/null)" = "$(readlink -f "$COPY" 2>/dev/null)" ]
}

gone() {
    [ -d "$APPS" ] || return 1
    [ -f "$APP_DIR/appinfo.json" ] && return 1
    sleep "$GONE_WAIT"
    [ -d "$APPS" ] && [ ! -f "$APP_DIR/appinfo.json" ]
}

cleanup() {
    log "the app is not installed: removing the link and the copy"
    link_ours && rm -f "$LINK"
    rm -f "$COPY" "$COPY.new"
}

put_copy() {
    data_dir && cp "$SELF" "$COPY.new" && chmod 755 "$COPY.new" && mv -f "$COPY.new" "$COPY"
}

# ---- the drive ---------------------------------------------------------------------------------

# One line from discfs probe into kind, id, size, tracks, label.
probe() {
    line=$("$HELPERS/discfs" probe "$DEV" 2>/dev/null) || line="none - 0 0 "
    kind=${line%% *}
    rest=${line#* }
    id=${rest%% *}
    rest=${rest#* }
    size=${rest%% *}
    rest=${rest#* }
    tracks=${rest%% *}
    label=${rest#* }
    [ "$label" = "$rest" ] && label=
    case $size in '' | *[!0-9]*) size=0 ;; esac
    case $tracks in '' | *[!0-9]*) tracks=0 ;; esac
}

# The drive's name from sysfs, fit for JSON.
model() {
    v=$(cat "$SYS_BLOCK/device/vendor" 2>/dev/null)
    m=$(cat "$SYS_BLOCK/device/model" 2>/dev/null)
    printf '%s %s' "$v" "$m" | tr -d '"\\' | tr -s '\t\r\n ' ' ' | sed 's/^ //; s/ $//'
}

# The mounts at MNT, one name a line, the first (lowest) first: ours are "<app id>:<disc id>",
# Pylon's "/dev/sr0:<its id>".
sources() { awk -v m="$MNT" '$2 == m { print $1 }' "$MOUNTS"; }
mounts_at() { awk -v m="$MNT" '$2 == m { n++ } END { print n + 0 }' "$MOUNTS"; }
is_mounted() { [ "$(mounts_at)" -gt 0 ]; }

# The jails' bind copies of the disc (/var/palm/jail/<app>/tmp/usb/sr0/sr0, made by Pylon's
# usb-mount.sh), unmounted: they go before the mount they show.
unmount_jails() {
    for m in $(awk -v j="$JAILS/" -v m="$MNT" 'index($2, j) == 1 && substr($2, length($2) - length(m) + 1) == m { print $2 }' "$MOUNTS"); do
        $UMOUNT -l "$m" && log "unmounted $m"
    done
}

# The top mount at MNT (the last one made).
unmount_top() {
    $FUSERMOUNT -u "$MNT" 2>/dev/null || $FUSERMOUNT -u -z "$MNT" 2>/dev/null || $UMOUNT -l "$MNT"
}

# Every mount at MNT, ours or another program's, with the jails' copies: the disc left, or ⏏.
unmount_disc() {
    unmount_jails
    n=0
    while is_mounted && [ "$n" -lt 4 ]; do
        s=$(sources | tail -n 1)
        unmount_top
        log "unmounted $MNT ($s)"
        n=$((n + 1))
    done
}

# Only when the disc is mounted by us (Auto-mount off, the app gone): another program's stays.
unmount_ours() {
    case $(sources | head -n 1) in "$APP_ID":*) unmount_disc ;; esac
}

# Two programs that mounted the disc at the same moment: the first mount stays, the later ones go,
# the top one first (the jails' copies before them; Pylon binds the one left again).
settle() {
    n=0
    while [ "$(mounts_at)" -gt 1 ] && [ "$n" -lt 4 ]; do
        [ "$n" = 0 ] && unmount_jails
        s=$(sources | tail -n 1)
        unmount_top
        log "two mounts at $MNT: the later one ($s) taken away"
        n=$((n + 1))
    done
}

mount_iso() {
    # fuseiso opens the drive the usual way, which locks the tray: unlocked after
    "$HELPERS/fuseiso" -n "$DEV" "$MNT" -o "allow_other,ro,fsname=$APP_ID:$id" || return 1
    "$HELPERS/discfs" unlock "$DEV" || log "could not unlock the tray"
}

mount_disc() { # kind; the mount is named "<app id>:<disc id>"
    # every helper mounts through the kernel's FUSE: say so when this TV has none
    [ -c "$FUSE_DEV" ] || { echo "this TV's kernel has no FUSE ($FUSE_DEV)"; return 1; }
    mkdir -p "$MNT" || return 1
    case $1 in
    udf)
        # a bridge disc whose UDF side libudfread cannot read may still have a good ISO side
        "$HELPERS/discfs" udf "$DEV" "$MNT" -o "allow_other,fsname=$APP_ID:$id" ||
            { log "discfs udf failed, trying the disc as ISO 9660"; mount_iso; }
        ;;
    iso) mount_iso ;;
    audio) "$HELPERS/discfs" cdda "$DEV" "$MNT" -o "allow_other,fsname=$APP_ID:$id" ;;
    *) return 1 ;;
    esac
}

# A mounted DVD-Video: its title count (lsdvd reads the IFO files through the mount, so it neither
# opens nor locks the drive).
titles_of() {
    [ -d "$MNT/VIDEO_TS" ] || [ -d "$MNT/video_ts" ] || { echo 0; return; }
    n=$("$HELPERS/lsdvd" "$MNT" 2>/dev/null | grep -c '^Title:')
    echo "${n:-0}"
}

# state.json, written (atomically) only when it changes: the data folder is flash.
last_state=
write_state() { # watch mounted video titles error
    s="{\"drive\":$([ "$kind" = nodrive ] && echo false || echo true),\"model\":\"$(model)\""
    s="$s,\"kind\":\"$kind\",\"label\":\"$label\",\"size\":$size,\"tracks\":$tracks"
    s="$s,\"video\":$3,\"titles\":$4,\"mounted\":$2,\"path\":\"$MNT\",\"error\":\"$5\",\"watch\":$1}"
    [ "$s" = "$last_state" ] && return 0
    data_dir || return 0
    [ "$s" = "$(cat "$STATE" 2>/dev/null)" ] || { printf '%s\n' "$s" >"$STATE.new" && mv -f "$STATE.new" "$STATE"; }
    last_state=$s
}

# A TV toast for a disc just mounted, in the app's language (notify.txt: "<kind>=<text>" lines with
# {label} and {n}, and "unnamed=" for a disc without a name), unless the settings say "notify":false.
announce() { # kind label n
    grep -qs '"notify" *: *false' "$SETTINGS" && return 0
    t=$(sed -n "s/^$1=//p" "$NOTIFY" 2>/dev/null | head -n 1)
    [ -n "$t" ] || case $1 in
    video) t="DVD-Video: {label}" ;;
    audio) t="Audio CD: {n} tracks" ;;
    *) t="Disc: {label}" ;;
    esac
    l=$2
    [ -n "$l" ] || l=$(sed -n 's/^unnamed=//p' "$NOTIFY" 2>/dev/null | head -n 1)
    [ -n "$l" ] || l="no name"
    case $t in *"{label}"*) t=${t%%"{label}"*}$l${t#*"{label}"} ;; esac
    case $t in *"{n}"*) t=${t%%"{n}"*}$3${t#*"{n}"} ;; esac
    t=$(printf '%s' "$t" | tr -d '"\\' | tr '\t\r\n' '   ')
    r=$(luna luna://com.webos.notification/createToast "{\"sourceId\":\"$APP_ID\",\"message\":\"$t\"}")
    log "toast \"$t\": $(printf '%s' "$r" | cut -c1-120)"
}

# A disc now mounted, by us ("ours") or by the program named: its titles, the log, the toast.
found() {
    titles=$(titles_of)
    video=false
    [ "$titles" -gt 0 ] && video=true
    by=
    [ "$1" = ours ] || by=", mounted by another program ($1)"
    log "mounted the $kind disc \"$label\" ($id) at $MNT$([ "$video" = true ] && echo ", DVD-Video, $titles titles")$by"
    if [ -z "$quiet" ]; then
        if [ "$video" = true ]; then announce video "$label" "$titles"; else announce "$kind" "$label" "$tracks"; fi
    fi
}

# ---- the watcher -------------------------------------------------------------------------------

# The pid of a watcher that runs now (its pid file, and that pid still runs this script).
other_daemon() {
    p=$(cat "$PIDF" 2>/dev/null)
    [ -n "$p" ] && [ "$p" != "$$" ] && kill -0 "$p" 2>/dev/null && grep -qs dvd.sh "$PROC/$p/cmdline" && echo "$p"
}

stop_daemon() {
    unmount_ours
    probe
    write_state false false false 0 ""
    [ "$(cat "$PIDF" 2>/dev/null)" = $$ ] && rm -f "$PIDF"
    log "watcher $$ stopped"
    exit 0
}

daemon() {
    other=$(other_daemon)
    if [ -n "$other" ]; then
        log "a watcher runs already ($other)"
        return 0
    fi
    echo $$ >"$PIDF"
    log "watcher $$ for $APP_ID, $DEV at $MNT, every ${STEP}s${1:+, $1}"
    trap stop_daemon INT TERM
    quiet=$1       # at boot the disc already in the drive is not announced
    current=       # "<kind> <id>" of the disc mounted now
    failed=        # "<kind> <id>" of a disc that would not mount: not tried again until it changes
    video=false
    titles=0
    err=
    # An eject request ("<id> <time>", dvd.sh eject) holds that disc back until the tray has been
    # open; the request seen with an empty drive is used up.
    used=$(cat "$EJECTF" 2>/dev/null)
    round=0
    while :; do
        if gone; then
            cleanup
            unmount_ours
            break
        fi
        probe
        req=$(cat "$EJECTF" 2>/dev/null)
        case $kind in
        udf | iso | audio)
            if [ -n "$req" ] && [ "$req" != "$used" ] && [ "${req%% *}" = "$id" ]; then
                is_mounted && unmount_disc
                current=
            else
                settle
                b=$(sources | head -n 1)
                case $b in
                "$APP_ID:$id") [ "$kind $id" = "$current" ] || { unmount_disc; b=; } ;; # a watcher before this one left it
                "$APP_ID":*) unmount_disc; b= ;; # ours, of a disc that left
                esac
                # the mount this disc had went away: mounted again
                [ -z "$b" ] && [ "$kind $id" = "$current" ] && current=
                if [ "$kind $id" = "$current" ]; then
                    :
                elif [ -n "$b" ]; then
                    # another program mounted it (Pylon's usb-mount.sh): used as it is
                    current="$kind $id"
                    failed=
                    err=
                    found "$b"
                elif [ "$kind $id" != "$failed" ]; then
                    video=false
                    titles=0
                    if mount_disc "$kind" >"$OUTF" 2>&1 </dev/null; then
                        current="$kind $id"
                        failed=
                        err=
                        [ -s "$OUTF" ] && log "$(tr '\n' ' ' <"$OUTF" | cut -c1-200)"
                        found ours
                    else
                        failed="$kind $id"
                        err=$(tail -n 1 "$OUTF" 2>/dev/null | tr -d '"\\' | tr '\t\r' '  ' | cut -c1-120)
                        log "could not mount the $kind disc ($id): $err"
                    fi
                fi
            fi
            ;;
        busy) ;; # the drive is reading the disc in
        *)
            if [ -n "$current" ] || is_mounted; then
                unmount_disc
                current=
                log "disc gone ($kind)"
            fi
            failed=
            err=
            video=false
            titles=0
            used=$req
            ;;
        esac
        write_state true "$([ -n "$current" ] && echo true || echo false)" "$video" "$titles" "$err"
        # quiet lasts while the drive reads in the disc it had at boot
        [ "$kind" = busy ] || quiet=
        round=$((round + 1))
        [ "${ROUNDS:-0}" -gt 0 ] && [ "$round" -ge "${ROUNDS:-0}" ] && break
        sleep "$STEP"
    done
    [ "$(cat "$PIDF" 2>/dev/null)" = $$ ] && rm -f "$PIDF"
    return 0
}

start_daemon() { # script [boot]
    s=$1
    shift
    [ "${DVD_START:-1}" = 1 ] || return 0
    (nohup sh "$s" daemon "$@" >/dev/null 2>&1 </dev/null &)
}

# ---- the commands ------------------------------------------------------------------------------

boot_state() { link_ours && echo on || echo off; }
watch_state() { [ -n "$(other_daemon)" ] && echo on || echo off; }

do_status() {
    # an older copy (the app was updated) is replaced by this script
    if link_ours && [ "$(readlink -f "$SELF")" != "$(readlink -f "$COPY")" ] &&
        [ "$(cat "$SELF")" != "$(cat "$COPY" 2>/dev/null)" ]; then
        put_copy && log "status: the copy updated"
    fi
    w=$(watch_state)
    if [ "$w" = off ]; then
        probe
        last_state=$(cat "$STATE" 2>/dev/null)
        write_state false "$(is_mounted && echo true || echo false)" false 0 ""
    fi
    echo "ok watch=$w boot=$(boot_state)"
}

do_watch() { # on|off
    case $1 in
    on)
        [ -n "$(other_daemon)" ] || start_daemon "$SELF"
        n=0
        while [ -z "$(other_daemon)" ] && [ "$n" -lt "$TRIES" ] && [ "${DVD_START:-1}" = 1 ]; do
            sleep 1
            n=$((n + 1))
        done
        ;;
    off)
        p=$(other_daemon)
        [ -n "$p" ] && kill "$p" 2>/dev/null
        n=0
        while [ -n "$(other_daemon)" ] && [ "$n" -lt "$TRIES" ]; do
            sleep 1
            n=$((n + 1))
        done
        ;;
    *)
        echo "error usage: dvd.sh watch on|off"
        return 0
        ;;
    esac
    w=$(watch_state)
    if [ "$1" = on ] && [ "$w" = off ] && [ "${DVD_START:-1}" = 1 ]; then echo "error the watcher did not start"; else echo "ok watch=$w boot=$(boot_state)"; fi
}

do_boot() { # on|off
    case $1 in
    on)
        if [ ! -f "$APP_DIR/appinfo.json" ]; then
            echo "error $APP_ID is not installed"
            return 0
        fi
        if ! data_dir || ! mkdir -p "$INITD"; then
            echo "error no $INITD"
            return 0
        fi
        if ! put_copy; then
            echo "error no copy in $DATA"
            return 0
        fi
        if ! ln -sf "$COPY" "$LINK"; then
            echo "error no link in $INITD"
            return 0
        fi
        log "boot on: $LINK -> $COPY"
        # wanted at every start, so wanted now as well
        [ -n "$(other_daemon)" ] || start_daemon "$APP_DIR/scripts/dvd.sh"
        ;;
    off)
        if [ -L "$LINK" ] && ! link_ours; then
            log "boot off: $LINK points elsewhere, left alone"
        else
            rm -f "$LINK"
        fi
        rm -f "$COPY" "$COPY.new"
        log "boot off"
        ;;
    *)
        echo "error usage: dvd.sh boot on|off"
        return 0
        ;;
    esac
    if [ "$1" = off ] && link_ours; then echo "error the link stays"; else echo "ok watch=$(watch_state) boot=$(boot_state)"; fi
}

do_eject() {
    probe
    # The watcher must not mount this disc again while it is on its way out.
    [ "$id" != - ] && echo "$id $(date +%s)" >"$EJECTF"
    unmount_disc
    n=0
    while :; do
        out=$("$HELPERS/discfs" eject "$DEV" 2>&1) && break
        n=$((n + 1))
        if [ "$n" -ge "$TRIES" ]; then
            # no luck: the watcher may mount the disc again
            echo "- $(date +%s)" >"$EJECTF"
            log "eject: $out"
            case $out in *busy*) echo "error busy" ;; *) echo "error $(printf '%s' "$out" | tr -d '\n' | cut -c1-120)" ;; esac
            return 0
        fi
        # the FUSE helper lets go of the drive a moment after the unmount
        sleep 1
    done
    log "ejected"
    echo "ok ejected"
}

do_close() {
    if out=$("$HELPERS/discfs" close "$DEV" 2>&1); then
        log "tray closed"
        echo "ok closed"
    else
        log "close: $out"
        echo "error $(printf '%s' "$out" | tr -d '\n' | cut -c1-120)"
    fi
}

case ${1:-boot} in
status) do_status ;;
watch) do_watch "$2" ;;
boot)
    if [ $# -eq 0 ] || [ -z "${2:-}" ]; then
        # init.d at boot (run-parts calls the link with no argument): the app's own script runs the
        # watcher, so an updated app is what starts
        if gone; then
            cleanup
        else
            start_daemon "$APP_DIR/scripts/dvd.sh" boot
        fi
    else
        do_boot "$2"
    fi
    ;;
start) start_daemon "$APP_DIR/scripts/dvd.sh" boot ;;
eject) do_eject ;;
close) do_close ;;
daemon) daemon "${2:-}" ;;
*) echo "error usage: dvd.sh status | watch on|off | boot on|off | eject | close" ;;
esac
exit 0
