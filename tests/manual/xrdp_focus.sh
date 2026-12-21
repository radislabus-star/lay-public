#!/bin/bash
# Existing Mini fixture only. Do not aim this driver at a desktop display.
set -euo pipefail
umask 077
cd "$(dirname "$0")/../.."
repo=$PWD
if [[ ( $# != 5 && $# != 6 ) || "$1" != firefox && "$1" != chrome ]]; then
    echo "Usage: bash tests/manual/xrdp_focus.sh firefox|chrome BIN_DIR PROFILE_HOME DBUS_FIXTURE NEW_OUTPUT [DS04:textarea|rich:првиет|привт:1|2 or firefox-email-space]" >&2
    exit 64
fi
test "$(id -u):$(id -g)" = 1000:1000
test "${LAY_RESOURCE_PROFILE:-}" = dedicated-20cpu
tick() { python3 -c 'import time; print(time.monotonic())'; }
if [[ "${LAY_RESOURCE_GUARD_ACTIVE:-0}" != 1 ]]; then
    export LAY_QA_GUARD_START="$(tick)"
    exec scripts/lay-resource-guard.sh -- bash tests/manual/xrdp_focus.sh "$@"
fi
test "${LAY_RESOURCE_LEASE_HELD:-0}" = 1
admitted=$(tick)
client=$1
expected=2
if (( $# == 6 )); then
    [[ $6 =~ ^DS04:(textarea|rich):(првиет|привт):(1|2)$ ||
        ( $client == firefox && $6 == firefox-email-space ) ]] || exit 64
    expected=1
fi
stage=$(realpath -e "$2")
profile=$(realpath -e "$3")
dbus=$(realpath -e "$4")
out=$(realpath -m "$5")
mkdir -m 700 -- "$out"
f=$out/actor.log
(cd "$stage"; sha256sum --strict --quiet -c ../built.sha256)
audit="$out/fixture"
mkdir -m 700 "$audit"
# Freeze the selected profile before launching either desktop or browser.
# No private files are copied to the repository or to another machine.
cp "$profile"/.config/lay/{xrdp-ibus.dconf,xrdp.json,xrdp-layout.sh} "$audit/"
cp "$profile"/.config/{kxkbrc,dconf/layxrdp} "$profile/startwm.sh" "$audit/"
cp -r --reflink=auto "$profile/.local/share/lay/nanda_wave" "$audit/models"
test -z "$(find "$audit" -type l -print -quit)"
sha256sum "$stage"/{lay,lay-ibus-engine,lay-daemon} \
    "$audit"/{xrdp-ibus.dconf,xrdp.json,xrdp-layout.sh,startwm.sh,kxkbrc,layxrdp} \
    /home/e/.local/opt/agent-desktop/1.4.1/agent-desktop \
    tests/manual/{xrdp_*,browser_ime_kde_layout.py,browser_ime_cases.js,firefox_double_shift.*} \
    scripts/{lay-kde-tray.py,lay-runtime-control.sh,lay_kde_firefox_hint.py} update.sh > "$out/inputs.sha256"
find "$audit/models" "$dbus" scripts/compat -type f ! -name '*.pyc' -print0 |
    sort -z | xargs -0r sha256sum >> "$out/inputs.sha256"
setup_script=$(cat <<'SETUP_END'
set -euo pipefail
umask 022
trap 'echo preflight-failed-at "$LINENO"' ERR
echo "ns $BASHPID $1 $2 $3 $(cat /proc/self/cgroup) $(readlink /proc/self/ns/mnt) $(readlink /proc/self/ns/net) $(findmnt -no PROPAGATION /)"
test "$BASHPID" = 1
test "$1" != "$(readlink /proc/self/ns/mnt)"
test "$2" != "$(readlink /proc/self/ns/net)"
test "$3" = "$(cat /proc/self/cgroup)"
test "$(findmnt -no PROPAGATION /)" = private
/usr/sbin/ip link set lo up
stage=$4 audit=$5 repo=$6 client=$7 dbus=$8
cd /
mount -t tmpfs -o nosuid,nodev,mode=1777 tmpfs /tmp
mount -t tmpfs -o nosuid,nodev,mode=755 tmpfs /run
mkdir /tmp/lay-private /tmp/lay-private/bin
mkdir -p /run/xrdp/sockdir/1000;chown 1000:1000 /run/xrdp/sockdir/1000
cd /tmp/lay-private
bind_read() {
  test "$(realpath -e "$1")" = "$1" && test -e "$1" || exit 74
  if test ! -e "$2";then
    case "$2" in /*)exit 75;;esac
    if test -d "$1";then mkdir "$2";else touch "$2";fi
  fi
  mount --bind "$1" "$2"
  mount -o remount,bind,ro,nosuid,nodev "$2"
}
bind_read "$stage" compiled
bind_read "$repo/tests/manual" fields
bind_read "$dbus" /etc/dbus-1
bind_read "$stage/lay" bin/lay
bind_read "$stage/lay-ibus-engine" bin/lay-ibus-engine
bind_read "$stage/lay-daemon" bin/lay-daemon
for file in models kxkbrc layxrdp xrdp-layout.sh xrdp-ibus.dconf xrdp.json; do
    bind_read "$audit/$file" "$file"
done
bind_read "$audit/startwm.sh" startwm.candidate
bind_read "$repo/tests/manual/xrdp_session.sh" sandbox.sh
bind_read "$repo/tests/manual/xrdp_desktop.sh" /usr/bin/startplasma-x11
bind_read /home/e/.local/opt/agent-desktop/1.4.1 desktoptool
bind_read "$repo/scripts/lay-kde-tray.py" tray.py
bind_read "$repo/scripts/compat" compat
bind_read "$repo/scripts/lay_kde_firefox_hint.py" lay_kde_firefox_hint.py
bind_read "$repo/scripts/lay-runtime-control.sh" runtime.sh
bind_read "$repo/update.sh" update.sh
mount -t tmpfs -o nosuid,nodev,mode=755 tmpfs /home
mkdir -p dev/shm
for device in null zero random urandom full; do touch dev/$device; mount --bind /dev/$device dev/$device; done
mount -t tmpfs -o mode=1777,nosuid,nodev tmpfs dev/shm
test "$PWD" = /tmp/lay-private
mkdir -p dev/pts
mount -t devpts -o newinstance,nosuid,noexec,ptmxmode=0666,mode=0620,gid=5 devpts dev/pts
ln -s pts/ptmx dev/ptmx
ln -s /proc/self/fd dev/fd
mount --rbind dev /dev
test -c /dev/ptmx
cd /tmp
exec /usr/bin/setpriv --reuid=1000 --regid=1000 --clear-groups --no-new-privs --bounding-set=-all --inh-caps=-all --ambient-caps=-all -- /usr/bin/env -i PATH=/usr/bin:/bin USER=e LOGNAME=e LANG=C.UTF-8 QA_TERM="$client" QA_CASE="$9" LAY_DEBUG_LOG=1 LP_NUM_THREADS=2 QT_QUICK_BACKEND=software RAYON_NUM_THREADS=2 /bin/bash -ec '
test "$(id -u)" = 1000 && test "$(id -g)" = 1000
test ! -e /home/e
test ! -e /run/user/1000/bus
grep -q "^CapEff:[[:space:]]*0000000000000000$" /proc/self/status
echo "LAY private X11 identity $(id -u) $(cat /proc/self/cgroup)"
exec /usr/bin/taskset -c 0-19 /bin/bash /tmp/lay-private/sandbox.sh'
SETUP_END
)
rc=0
prepared=$(tick)
timeout -k 6 260 /bin/bash -euc '
exec /usr/bin/sudo -n /usr/bin/env -i PATH=/usr/bin:/bin LC_ALL=C /usr/bin/unshare --mount --pid --fork --kill-child --net --mount-proc --propagation private /bin/bash --noprofile --norc -euc "$1" isolated-ns "$(readlink /proc/self/ns/mnt)" "$(readlink /proc/self/ns/net)" "$(cat /proc/self/cgroup)" "${@:2}"
' setup "$setup_script" "$stage" "$audit" "$repo" "$client" "$dbus" "${6-}" > "$f" 2>&1 || rc=$?
if [[ ${LAY_QA_GUARD_START:-} =~ ^[0-9]+[.][0-9]+$ ]]; then
    echo "LAY-SPAN guard $LAY_QA_GUARD_START $admitted" >> "$f"
fi
echo "LAY-SPAN profile $admitted $prepared" >> "$f"
sha256sum --strict --quiet -c "$out/inputs.sha256"
if ! python3 -B scripts/lay-diagnose.py report --xrdp "$f" --output "$out/analysis" > "$out/summary.json"; then
    echo "Incomplete XRDP capture: $f" >&2
    exit 2
fi
jq -c '{counts, warnings, stages_ms, stage_coverage, measured_union_ms, failure_groups, report}' "$out/summary.json"
if ((rc)); then exit "$rc"; fi
jq -e --argjson n "$expected" '.counts.PASS == $n and .coverage.expected == $n and (.warnings | length) == 1' "$out/summary.json" >/dev/null
