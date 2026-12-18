#!/bin/bash
set -euo pipefail
test "${DISPLAY%%.*}" != ':10'
test "${DISPLAY%%.*}" != ':0'
test ! -e /run/user/1000/bus
test "$HOME" = /tmp/private
test "$DISPLAY" = :98 && test -d /tmp/lay-private/fields || exit 74
export LIBGL_ALWAYS_SOFTWARE=1 KWIN_COMPOSE=N KDE_SESSION_VERSION=6 KDE_FULL_SESSION=true
kwin_x11 &
kw=$!
kded6 &
kd=$!
trap 'kill "$kw" "$kd" 2>/dev/null || true' EXIT
for _ in $(seq 1 32); do
    if test "$(timeout 2 ibus engine 2>/dev/null || true)" = lay-ime-ru &&
       test "$(timeout 2 qdbus6 org.kde.keyboard /Layouts getLayout 2>/dev/null || true)" = 1; then break; fi
    sleep .25
done
get_state() {
    echo 'XRDP probe'
    echo "map: $(setxkbmap -query | awk '/^layout:/{print $2}')"
    echo "index: $(timeout 2 qdbus6 org.kde.keyboard /Layouts getLayout || true)"
    echo "engine: $(timeout 2 ibus engine || true)"
    echo "daemon: $(pgrep -xc lay-daemon || true)"
    echo "controller: $(pgrep -xc lay-ibus-engine || true)"
}
get_state
timeout 2 ibus list-engine | grep 'lay-ime-' || true
grep '<exec>' "$HOME/.local/share/ibus/component/lay.xml"
DCONF_PROFILE="$HOME/.config/lay/xrdp-ibus.dconf" gsettings get org.freedesktop.ibus.general preload-engines
test "$(timeout 2 ibus engine)" = lay-ime-ru
test "$(setxkbmap -query | awk '/^layout:/{print $2}')" = us,ru
test "$(timeout 2 qdbus6 org.kde.keyboard /Layouts getLayout)" = 1
test "$(pgrep -xc lay-daemon)" = 1
test "$(pgrep -xc lay-ibus-engine)" = 1
for pid in $(pgrep -x 'lay-ibus-engine|lay-daemon'); do
    tr '\0' '\n' < "/proc/$pid/environ" | grep -Fx "LAY_CONFIG_PATH=$HOME/.config/lay/xrdp.json" >/dev/null
done
echo "XRDP startup private PASS"
ln -sf /tmp/lay-private/tray.py "$HOME/.local/bin/lay-kde-tray"
ln -sf /tmp/lay-private/runtime.sh "$HOME/.local/bin/lay-runtime-control"
ln -sf /tmp/lay-private/update.sh "$HOME/.local/bin/lay-update"
"$HOME/.local/bin/lay-kde-tray" &
tray=$!
sleep .4
kill -0 "$tray"
echo "XRDP tray started"
sleep .25
pgrep -f -x "/bin/bash $HOME/.config/lay/xrdp-layout.sh" >/dev/null
python3 -B /tmp/lay-private/fields/xrdp_focus.py
kill -0 "$tray"
kill "$tray"
