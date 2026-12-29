#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
UUID="lay@radislabus-star.github.io"
SRC="$ROOT/extension/$UUID"
DST="$HOME/.local/share/gnome-shell/extensions/$UUID"
CACHE="$HOME/.cache/lay"
FIX=0
RELOAD=0
CHECK_LOCKED=0

for arg in "$@"; do
  case "$arg" in
    --fix) FIX=1 ;;
    --reload) RELOAD=1 ;;
    --check-locked) [[ $# == 1 ]] || exit 2; CHECK_LOCKED=1 ;;
    *)
      echo "usage: $0 [--fix] [--reload] | --check-locked" >&2
      exit 2
      ;;
  esac
done

source_version() {
  python3 - "$SRC/metadata.json" <<'PY'
import json, sys
print(json.load(open(sys.argv[1], encoding="utf-8")).get("version-name", ""))
PY
}

loaded_version() {
  gdbus call --session \
    --dest org.gnome.Shell \
    --object-path /io/github/radislabus_star/LayDaemon \
    --method io.github.radislabus_star.LayDaemon.Version 2>/dev/null \
    | sed -n "s/.*'\([^']*\)'.*/\1/p" || true
}

sync_files() {
  mkdir -p "$DST/icons" "$CACHE"
  cp -f "$SRC"/icons/*.svg "$DST/icons/"
  cp -f "$SRC/stylesheet.css" "$DST/stylesheet.css"
  cp -f "$SRC/metadata.json" "$DST/metadata.json"
  for js in "$SRC"/*.js; do
    name="$(basename "$js")"
    cp -f "$js" "$DST/$name"
    if [[ "$name" != "extension.js" && "$name" != "lay-impl.js" ]]; then
      cp -f "$js" "$CACHE/$name" 2>/dev/null || true
    fi
  done
}

reload_extension() {
  if gnome-extensions help reload >/dev/null 2>&1; then
    gnome-extensions reload "$UUID"
  elif [[ "$FIX" == 0 ]]; then
    # Remember our own disable across an interrupted disable/enable pair.
    mkdir -p "$(dirname "$reload_marker")"
    touch "$reload_marker"
    gnome-extensions disable "$UUID"
    sleep 0.2
    gnome-extensions enable "$UUID"
  else
    gnome-extensions disable "$UUID" 2>/dev/null || true
    sleep 0.2
    gnome-extensions enable "$UUID" 2>/dev/null || true
  fi
}

if [[ "$FIX" == "1" ]]; then
  sync_files
fi

missing=0
if [[ ! -d "$DST" ]]; then
  echo "runtime extension missing: $DST" >&2
  missing=1
fi

drift=0
if [[ "$missing" == "0" ]]; then
  for file in "$SRC"/metadata.json "$SRC"/*.js "$SRC"/stylesheet.css "$SRC"/icons/*.svg; do
    name="${file#"$SRC"/}"
    if ! cmp -s "$file" "$DST/$name"; then
      echo "runtime drift: $name" >&2
      drift=1
    fi
  done
fi

reload_marker="${XDG_STATE_HOME:-$HOME/.local/state}/lay/gnome-reload-pending"
if (( CHECK_LOCKED || (RELOAD && ! FIX) )); then
  # A release refresh is not permission to change the user's extension choice.
  if (( missing || drift )); then exit 1; fi
  # Some headless GNOME sessions have no ScreenShield. In that case only
  # an already responding Lay extension can confirm a live reload target.
  locked="$(gdbus call --session --timeout 3 --dest org.gnome.ScreenSaver \
    --object-path /org/gnome/ScreenSaver --method org.gnome.ScreenSaver.GetActive 2>/dev/null)" || locked=unknown
  if (( CHECK_LOCKED )); then
    # An interrupted disable/enable pair is a repair, not an idle wait.
    [[ "$locked" == "(true,)" && ! -e "$reload_marker" && ! -L "$reload_marker" ]] || exit 1
    echo locked
    exit 0
  fi
  if [[ "$locked" != "(false,)" && "$locked" != unknown ]]; then
    echo "Обновление расширения Lay отложено. Разблокируйте GNOME и повторите обновление." >&2
    exit 75
  fi
  global_off="$(gsettings get org.gnome.shell disable-user-extensions)"
  disabled="$(gnome-extensions list --disabled)"
  if [[ "$global_off" == true ]] || grep -Fxq "$UUID" <<< "$disabled"; then
    if [[ -e "$reload_marker" ]]; then
      echo "Включение Lay прервано. Проверьте расширение в GNOME и повторите обновление." >&2
      exit 1
    fi
    echo "GNOME extension disabled. Файлы обновлены, расширение оставлено выключенным."
    exit 0
  fi
  enabled="$(gnome-extensions list --enabled)"
  if ! grep -Fxq "$UUID" <<< "$enabled"; then
    echo "Не удалось подтвердить, что расширение Lay включено." >&2
    exit 1
  fi
  if [[ "$locked" == unknown && -z "$(loaded_version)" ]]; then
    echo "GNOME не подтвердил доступность расширения Lay. Обновление отложено." >&2
    exit 75
  fi
fi

if [[ "$RELOAD" == "1" ]]; then
  reload_extension
fi

src_ver="$(source_version)"
loaded_ver="$(loaded_version)"
if [[ "$RELOAD" == "1" ]]; then
  # Extension imports finish asynchronously after gnome-extensions returns.
  for ((attempt=0; attempt<25; attempt++)); do
    [[ "$loaded_ver" == "$src_ver" ]] && break
    sleep 0.2
    loaded_ver="$(loaded_version)"
  done
fi
if [[ -z "$loaded_ver" ]]; then
  echo "loaded extension unavailable: Lay DBus endpoint did not respond" >&2
  drift=1
elif [[ "$loaded_ver" != "$src_ver" ]]; then
  echo "loaded extension version drift: loaded=$loaded_ver source=$src_ver" >&2
  drift=1
fi

if [[ "$missing" == "1" || "$drift" == "1" ]]; then
  echo "GNOME extension runtime: DRIFT"
  exit 1
fi

if [[ "$RELOAD" == 1 ]]; then rm -f -- "$reload_marker"; fi
echo "GNOME extension runtime: OK version=$src_ver"
