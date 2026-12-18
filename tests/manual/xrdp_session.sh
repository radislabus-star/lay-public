#!/bin/bash
set -euo pipefail
test "$PWD" = /tmp && test ! -e /run/user/1000/bus && test -d /tmp/lay-private/fields || exit 74
unset DBUS_SESSION_BUS_ADDRESS WAYLAND_DISPLAY DISPLAY IBUS_ADDRESS XAUTHORITY XDG_CONFIG_HOME XDG_DATA_HOME XDG_RUNTIME_DIR XDG_STATE_HOME XDG_CACHE_HOME LAY_CONFIG_PATH DCONF_PROFILE
export PATH=/usr/bin:/bin
export HOME=/tmp/private XDG_RUNTIME_DIR=/tmp/lay-runtime GIO_USE_VFS=local LANG=C.UTF-8
unset NO_AT_BRIDGE
umask 077
mkdir -p "$HOME" "$XDG_RUNTIME_DIR" "$HOME/.local/bin" "$HOME/.local/share/ibus" "$HOME/.config/lay" "$HOME/.config/dconf" "$HOME/.local/share/lay"
cd "$HOME"
export XDG_SESSION_ID=c98 XRDP_SESSION=9000
mkdir -p .local/lib/lay/bin
cp /tmp/lay-private/bin/lay* .local/lib/lay/bin/
ln -s $HOME/.local/lib/lay/bin/lay* .local/bin/

ln -s /tmp/lay-private/runtime.sh .local/bin/lay-runtime-control
cp /tmp/lay-private/xrdp-layout.sh .config/lay/
ln -s /tmp/lay-private/models .local/share/lay/nanda_wave
cp /tmp/lay-private/kxkbrc .config/
cp /tmp/lay-private/xrdp-ibus.dconf /tmp/lay-private/xrdp.json .config/lay/
cp /tmp/lay-private/layxrdp .config/dconf/
export LAY_IBUS_TRACE_PATH="$HOME/private-trace.jsonl"
jq '.debug_action_log=true' "$HOME/.config/lay/xrdp.json" > "$HOME/tmp-profile"
mv "$HOME/tmp-profile" "$HOME/.config/lay/xrdp.json"
mkdir .local/share/ibus/component
"$HOME/.local/bin/lay-ibus-engine" --xml > .local/share/ibus/component/lay.xml
cp /tmp/lay-private/startwm.candidate ./startwm.sh
export DISPLAY=:98 XAUTHORITY="$HOME/.Xauthority"
test ! -e /run/user/1000/bus;test ! -e /home/e;test -d /tmp/lay-private
mkdir -p /run/xrdp/sockdir/1000
touch "$XAUTHORITY";xauth -f "$XAUTHORITY" add "$DISPLAY" . "$(mcookie)"
/usr/lib/xorg/Xorg :98 -auth "$XAUTHORITY" -config xrdp/xorg.conf -noreset -nolisten tcp -logfile "$HOME/test.log" >"$HOME/xlog" 2>&1 &
xpid=$!
trap 'kill "$xpid" 2>/dev/null||:;wait "$xpid" 2>/dev/null||:; grep -E "xrdpKeyboard|^\(EE\)|fatal|no screens|failed to|socket.*fail" "$HOME/xlog" "$HOME/test.log" 2>/dev/null|tail -12' EXIT
for _ in {1..100}; do if xdpyinfo >/dev/null 2>&1;then break;fi;sleep .05;done
xdpyinfo >/dev/null
xinput list --short
xrandr --output rdp0 --mode 1280x720 || xrandr|head -14
timeout -k 2 232 /bin/sh ./startwm.sh
