#!/usr/bin/env bash
set -euo pipefail

# Match config_path() and lay_session.same_profile, including an explicit empty path.
CONFIG_PATH="${LAY_CONFIG_PATH-$HOME/.config/lay/config.json}"
LAY_DBUS_DEST="org.gnome.Shell"
LAY_DBUS_PATH="/io/github/radislabus_star/LayDaemon"
LAY_DBUS_IFACE="io.github.radislabus_star.LayDaemon"

user_systemctl() {
    # A remote desktop can have its own session bus. Only service-manager
    # commands use the user's systemd bus; IBus/KDE keep the desktop bus.
    local manager_bus="unix:path=${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/bus"
    DBUS_SESSION_BUS_ADDRESS="$manager_bus" systemctl --user "$@"
}

hydrate_desktop_env() {
    if [ -z "${XDG_RUNTIME_DIR:-}" ]; then
        export XDG_RUNTIME_DIR="/run/user/$(id -u)"
    fi
    if [ -z "${DBUS_SESSION_BUS_ADDRESS:-}" ]; then
        export DBUS_SESSION_BUS_ADDRESS="unix:path=$XDG_RUNTIME_DIR/bus"
    fi

    local manager_env key value
    manager_env="$(user_systemctl show-environment 2>/dev/null || true)"
    if [ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]; then
        for key in DISPLAY WAYLAND_DISPLAY XDG_SESSION_TYPE; do
            if [ -n "${!key:-}" ] && ! grep -Fxq "$key=${!key}" <<< "$manager_env"; then
                return 0
            fi
        done
    fi
    for key in DISPLAY WAYLAND_DISPLAY XAUTHORITY; do
        if [ -n "${!key:-}" ]; then
            continue
        fi
        value="$(printf '%s\n' "$manager_env" | sed -n "s/^${key}=//p" | head -n1)"
        if [ -n "$value" ]; then
            export "$key=$value"
        fi
    done
}

hydrate_desktop_env

require_channel_profile() {
    if [[ -z "$CONFIG_PATH" ]]; then
        echo "Пустой LAY_CONFIG_PATH. Канал ввода сохранён." >&2
        return 75
    fi
}

text_backend() {
    python3 - "$CONFIG_PATH" <<'PY'
import json
import sys
try:
    with open(sys.argv[1], "r", encoding="utf-8") as f:
        # Mirror TextBackendPreference::parse for every profile reader,
        # including the full-restart worker sourcing this function.
        # Rust str::trim uses Unicode White_Space. Python also strips U+001C through U+001F.
        white_space = "\t\n\v\f\r \x85\xa0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200a\u2028\u2029\u202f\u205f\u3000"
        value = json.load(f).get("text_backend", "uinput").strip(white_space)
        backend = value.lower() if value.isascii() else ""
        if backend in ("ime", "ibus", "input-method"):
            print("ime")
        else:
            print("auto" if backend == "auto" else "uinput")
except Exception:
    print("uinput")
PY
}

select_xkb() {
    local current target observed engines
    if ! current="$(timeout 1s ibus engine 2>/dev/null)" || [[ -z "$current" ]]; then
        # A plain replay installation may have no IBus at all. Never
        # terminate an existing engine if its selection is unknown.
        engines="$(session_lay_ibus_engines list)" || return 1
        [[ -z "$engines" ]]
        return
    fi
    case "$current" in
        lay-ime-us|lay-ime-ru) target="$(xkb_fallback_for_lay_ime "$current")" || return 1 ;;
        *) return 0 ;;
    esac
    # A failed setter can still change IBus. Verify once without issuing
    # a competing selection if the user has chosen another input method.
    timeout 2s ibus engine "$target" >/dev/null 2>&1 || true
    observed="$(timeout 1s ibus engine 2>/dev/null)" || return 1
    [[ "$observed" == "$target" ]]
}

activate_gnome_layout() {
    local layout="${1:?layout required}"
    timeout 2s gdbus call \
        --session \
        --dest "$LAY_DBUS_DEST" \
        --object-path "$LAY_DBUS_PATH" \
        --method "$LAY_DBUS_IFACE.ActivateLayout" \
        "$layout" >/dev/null
}

current_gnome_layout() {
    timeout 2s gdbus call \
        --session \
        --dest "$LAY_DBUS_DEST" \
        --object-path "$LAY_DBUS_PATH" \
        --method "$LAY_DBUS_IFACE.CurrentLayout" \
        2>/dev/null \
        | sed -n "s/^('\\(.*\\)',)$/\\1/p"
}

sync_ibus_engine() {
    local layout="${1:?layout required}"
    local attempt engine
    for attempt in 1 2 3 4 5; do
        # ibus(1) may return non-zero after the global engine has already
        # changed (for example when an XKB helper fails). Trust the observable
        # global-engine readback, not only the setter's exit status.
        timeout 2s ibus engine "$layout" >/dev/null 2>&1 || true
        engine="$(timeout 1s ibus engine 2>/dev/null || true)"
        if [ "$engine" = "$layout" ]; then
            return 0
        fi
        sleep 0.15
    done
    return 1
}

kde_session() {
    case "${XDG_CURRENT_DESKTOP:-}:${XDG_SESSION_DESKTOP:-}:${DESKTOP_SESSION:-}" in
        *KDE*|*kde*|*Plasma*|*plasma*) return 0 ;;
        *) return 1 ;;
    esac
}

# Resolve the dedicated desktop before launching a terminal. Its own
# process may have inherited the user manager's display or login ID.
session_daemon_unit() {
    local session="${XDG_SESSION_ID:-}" transient="$XDG_RUNTIME_DIR/systemd/transient"
    local valid=0
    [[ $session =~ ^[a-zA-Z0-9_]{1,48}$ ]] && valid=1
    if kde_session && { [[ -n ${XRDP_SESSION:-} ]] ||
        [[ $valid == 1 && ( -f "$transient/lay-xrdp-$session-daemon.service" ||
                            -f "$transient/lay-xrdp-$session-layout.service" ||
                            -f "$transient/lay-xrdp-$session-ime.service" ) ]]; }; then
        if [[ $valid != 1 || ${XDG_SESSION_TYPE:-x11} != x11 || -n ${WAYLAND_DISPLAY:-} ||
              ! ${DISPLAY:-} =~ ^:[0-9]+([.]0)?$ ]]; then
            echo "Не удалось подтвердить сеанс Plasma XRDP." >&2
            return 75
        fi
        printf 'lay-xrdp-%s-daemon.service\n' "$session"
    else
        printf '%s\n' lay-daemon.service
    fi
}

xrdp_daemon_missing() {
    local load
    load="$(user_systemctl show --property=LoadState --value "$1")" && [[ $load == not-found ]]
}

control_xrdp_daemon() {
    local unit="$1" action="$2" mode="$3" rc helper
    if user_systemctl is-active --quiet "$unit"; then
        if [[ $mode == --missing-only ]]; then
            echo "Демон XRDP уже работает." >&2
            return 75
        fi
        action=--restart-daemon
    else
        rc=$?
        if [[ $action != daemon-restart || $rc != 4 ]]; then
            return "$rc"
        fi
        if [[ $mode == --active-only ]]; then
            echo "Демон XRDP больше не работает. Обновите состояние служб." >&2
            return 75
        fi
        if ! xrdp_daemon_missing "$unit"; then
            echo "Не удалось подтвердить, что служба демона XRDP отсутствует." >&2
            return 75
        fi
        action=--recover-daemon
    fi
    helper="$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")/compat/lay_xrdp_install.py"
    exec /usr/bin/python3 -B "$helper" "$action" "$unit"
}

open_logs() {
    local daemon="$1" terminal mode
    local -a units=(-u "$daemon")
    if [[ $daemon == lay-daemon.service ]]; then
        units+=(-u lay-l3-online.service -u lay-l2-online.service)
    else
        units+=(-u "${daemon%-daemon.service}-ime.service" -u "${daemon%-daemon.service}-layout.service")
    fi
    for terminal in konsole gnome-terminal kgx xterm; do
        command -v "$terminal" >/dev/null || continue
        case "$terminal" in konsole|xterm) mode=-e ;; *) mode=-- ;; esac
        exec "$terminal" "$mode" bash -c '
            journalctl --user "$@" -n 250 --no-pager
            printf "\nНажми Enter, чтобы закрыть окно..."
            read -r
        ' lay-logs "${units[@]}"
    done
    return 1
}

current_kde_ime() {
    local layouts index confirmed profile attempt status
    # Device creation can briefly expose an old list with a new group index.
    # Read a coherent snapshot before choosing any input source.
    for attempt in 1 2 3 4 5 6 7 8; do
        layouts="$(timeout 1s gdbus call --session --dest org.kde.keyboard \
        --object-path /Layouts --method org.kde.KeyboardLayouts.getLayoutsList)" || return 1
        index="$(timeout 1s gdbus call --session --dest org.kde.keyboard \
        --object-path /Layouts --method org.kde.KeyboardLayouts.getLayout)" || return 1
        confirmed="$(timeout 1s gdbus call --session --dest org.kde.keyboard \
        --object-path /Layouts --method org.kde.KeyboardLayouts.getLayoutsList)" || return 1
        if profile="$(python3 - "$layouts" "$index" "$confirmed" <<'PY'
import ast
import re
import sys
try:
    layouts, = ast.literal_eval(sys.argv[1])
    match = re.fullmatch(r"\((?:uint32 )?(\d+),\)", sys.argv[2])
    if not match or not isinstance(layouts, list) or not 1 <= len(layouts) <= 32:
        raise ValueError("invalid KDE layout snapshot")
    if any(not isinstance(row, tuple) or len(row) != 3
           or any(not isinstance(value, str) for value in row) for row in layouts):
        raise ValueError("invalid KDE layout description")
    if sum(len(value) for row in layouts for value in row) > 8192:
        raise ValueError("KDE layout description exceeds bound")
    if ast.literal_eval(sys.argv[3]) != (layouts,) or int(match[1]) >= len(layouts):
        sys.exit(75)
    name = layouts[int(match[1])][0]
    if name not in ("us", "ru") or sum(row[0] == name for row in layouts) != 1:
        raise ValueError("current KDE layout is unsupported or ambiguous")
    print("lay-ime-" + name)
except (ValueError, SyntaxError, TypeError, IndexError) as error:
    print(str(error), file=sys.stderr)
    sys.exit(1)
PY
        )"; then
            printf '%s\n' "$profile"
            return 0
        else
            status=$?
        fi
        [ "$status" -eq 75 ] || return "$status"
        if [ "$attempt" -lt 8 ]; then sleep 0.15; fi
    done
    echo "KDE keyboard layout snapshot did not settle" >&2
    return 1
}

prepare_kde_ime() {
    # KDE owns its map. IBus must not replace it when selecting an engine.
    timeout 1s gsettings set org.freedesktop.ibus.general use-system-keyboard-layout true \
        || return 1
    [ "$(timeout 1s gsettings get org.freedesktop.ibus.general use-system-keyboard-layout)" = true ]
}

session_lay_ibus_engines() {
    local helper
    local -a candidates
    helper="$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")/lay_session.py"
    local matches result=0
    matches="$(pgrep -u "$(id -u)" -f '(^|/)lay-ibus-engine --ibus( --managed)?$')" || result=$?
    # Only pgrep 1 confirms no candidates, including on control paths.
    if (( result > 1 )); then
        return "$result"
    fi
    if [[ -n "$matches" ]]; then
        mapfile -t candidates <<< "$matches"
        /usr/bin/python3 "$helper" "$1" "${candidates[@]}"
    fi
}

stop_lay_ibus_engine() {
    local service_pid engines
    engines="$(session_lay_ibus_engines list)" || return 1
    [ -n "$engines" ] || return 0
    service_pid="$(user_systemctl show --property=MainPID --value lay-ibus-engine.service 2>/dev/null || true)"
    if [[ "$service_pid" =~ ^[1-9][0-9]*$ ]] && grep -Fxq "$service_pid" <<< "$engines"; then
        user_systemctl stop lay-ibus-engine.service || return 1
    fi
    session_lay_ibus_engines stop
}

wait_lay_ibus_engine_stopped() {
    local attempt engines
    for attempt in $(seq 1 40); do
        engines="$(session_lay_ibus_engines list)" || return 1
        if [ -z "$engines" ]; then
            return 0
        fi
        sleep 0.05
    done
    return 1
}

xkb_fallback_for_lay_ime() {
    case "${1:?Lay IME required}" in
        lay-ime-us) printf '%s\n' xkb:us::eng ;;
        lay-ime-ru) printf '%s\n' xkb:ru::rus ;;
        *) return 1 ;;
    esac
}

select_lay_ime() {
    local layout="${1:?layout required}"
    local attempt current engine
    if kde_session; then
        [ "$(current_kde_ime)" = "$layout" ] || return 1
        sync_ibus_engine "$layout" || return 1
        [ "$(current_kde_ime)" = "$layout" ]
        return
    fi
    if activate_gnome_layout "$layout"; then
        # ActivateLayout already owns the global-engine transition. Do not race
        # it with a second setter; wait for GNOME and IBus to converge first.
        for attempt in 1 2 3 4 5; do
            current="$(current_gnome_layout || true)"
            engine="$(timeout 1s ibus engine 2>/dev/null || true)"
            if [ "$current" = "$layout" ] && [ "$engine" = "$layout" ]; then
                return 0
            fi
            sleep 0.10
        done
    fi
    sync_ibus_engine "$layout"
}

preferred_lay_ime() {
    local current engine
    if kde_session; then
        current_kde_ime
        return
    fi
    current="$(current_gnome_layout || true)"
    case "$current" in
        lay-ime-us|xkb:us*)
            printf '%s\n' lay-ime-us
            return
            ;;
        lay-ime-ru|xkb:ru*)
            printf '%s\n' lay-ime-ru
            return
            ;;
    esac

    engine="$(timeout 1s ibus engine 2>/dev/null || true)"
    case "$engine" in
        lay-ime-us|xkb:us*) printf '%s\n' lay-ime-us ;;
        *) printf '%s\n' lay-ime-ru ;;
    esac
}

start_ime() {
    local preferred fallback safe_xkb current_source source_already_lay
    current_source="$(current_gnome_layout || true)"
    session_lay_ibus_engines list >/dev/null || return 1
    preferred="$(preferred_lay_ime)" || return 1
    if kde_session; then
        prepare_kde_ime || {
            echo "Не удалось сохранить карту клавиатуры KDE в IBus" >&2
            return 1
        }
    fi
    if [ "$preferred" = lay-ime-us ]; then
        fallback=lay-ime-ru
    else
        fallback=lay-ime-us
    fi
    case "$current_source" in
        lay-ime-us|lay-ime-ru) source_already_lay=true ;;
        *) source_already_lay=false ;;
    esac
    safe_xkb="$(xkb_fallback_for_lay_ime "$preferred")"

    # Never terminate the process that currently owns the global IBus engine.
    # Move clients onto the same-language XKB engine first and verify that the
    # switch settled; otherwise killing Lay can strand existing input contexts.
    sync_ibus_engine "$safe_xkb" || return 1
    sleep 0.10

    stop_lay_ibus_engine || return 1
    wait_lay_ibus_engine_stopped || return 1

    if [ "$source_already_lay" = true ]; then
        # During a hot restart GNOME already owns the correct input source.
        # Re-select only the global IBus engine; calling ActivateLayout again
        # races GNOME's own setter and produces a cancelled engine transition.
        sync_ibus_engine "$preferred" || return 1
        return 0
    fi

    select_lay_ime "$preferred" \
        || select_lay_ime "$fallback" \
        || return 1
}

stop_ime() {
    session_lay_ibus_engines list >/dev/null || return 1
    select_xkb || return 1
    stop_lay_ibus_engine || return 1
    select_xkb
}

apply_channel() {
    case "${1:-$(text_backend)}" in
        ime|auto)
            local start_status=0
            start_ime || start_status=$?
            if [ -x "$HOME/.local/bin/lay-ime-setup" ]; then
                "$HOME/.local/bin/lay-ime-setup" --show-if-needed >/dev/null 2>&1 &
            fi
            return "$start_status"
            ;;
        uinput)
            stop_ime
            ;;
        *)
            stop_ime
            ;;
    esac
}

launch_full_restart() {
    local worker manager_bus key
    local -a environment=() absent=()
    worker="$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")/lay-full-restart.sh"
    [ -f "$worker" ] || { echo "Не найден контроллер полного перезапуска: $worker" >&2; return 1; }
    manager_bus="unix:path=${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/bus"
    for key in DISPLAY WAYLAND_DISPLAY XAUTHORITY XDG_RUNTIME_DIR \
        DBUS_SESSION_BUS_ADDRESS XDG_CURRENT_DESKTOP XDG_SESSION_DESKTOP \
        DESKTOP_SESSION XDG_CONFIG_HOME XDG_DATA_HOME GTK_IM_MODULE QT_IM_MODULE XMODIFIERS \
        IBUS_ADDRESS; do
        if [ "${!key+x}" ]; then
            environment+=("--setenv=$key=${!key}")
        else
            absent+=("$key")
        fi
    done
    # The detached worker runs with its own working directory and may inherit
    # a different login's profile and IBus endpoint from the user manager.
    if [ -n "${LAY_CONFIG_PATH:-}" ]; then
        local profile="$LAY_CONFIG_PATH"
        [[ "$profile" = /* ]] || profile="$PWD/$profile"
        environment+=("--setenv=LAY_CONFIG_PATH=$profile")
    else
        absent+=(LAY_CONFIG_PATH)
    fi
    case "${XDG_SESSION_TYPE:-}" in
        x11|wayland) environment+=("--setenv=XDG_SESSION_TYPE=$XDG_SESSION_TYPE") ;;
        *) absent+=(XDG_SESSION_TYPE) ;;
    esac
    if (( ${#absent[@]} )); then
        environment+=("--property=UnsetEnvironment=${absent[*]}")
    fi
    # This worker must survive the calling tray and the IBus service it resets.
    DBUS_SESSION_BUS_ADDRESS="$manager_bus" systemd-run --user --collect --no-block \
        --unit=lay-full-restart.service --description="Lay: полный перезапуск" \
        --property=Type=exec "${environment[@]}" /bin/bash "$worker"
}

# is-active also returns 3 for states such as activating and failed.
# The menu and the channel transition require the same confirmation.
confirmed_inactive() {
    local state
    state="$(user_systemctl show --property=ActiveState --value "$1")" &&
        [[ $state == inactive ]]
}

# The explicit full-restart worker imports the same desktop/layout helpers.
if [[ "${BASH_SOURCE[0]}" != "$0" ]]; then
    return 0
fi

daemon_active_for_channel() {
    local rc
    if user_systemctl is-active --quiet lay-daemon.service; then
        return 0
    else
        rc=$?
    fi
    if (( rc == 3 )) && confirmed_inactive lay-daemon.service; then
        return 1
    fi
    echo "Не удалось подтвердить состояние демона Lay. Канал ввода сохранён." >&2
    return 75
}

case "${1:-status}" in
    channel|start|restart|full-restart|stop) require_channel_profile ;;
esac

daemon_unit="$(session_daemon_unit)"
if [[ ${1:-} == daemon-restart && ( ${2:-} == --active-only || ${2:-} == --missing-only ) ]]; then
    if [[ $# != 2 ]]; then
        echo "Для daemon-restart укажите только --active-only или --missing-only." >&2
        exit 75
    fi
    if [[ $daemon_unit == lay-daemon.service ]]; then
        echo "Этот режим перезапуска доступен в сеансе Plasma XRDP." >&2
        exit 75
    fi
fi
if [[ $daemon_unit != lay-daemon.service ]]; then
    # The login owns these transient units. Stopping one destroys its
    # definition. Never substitute the other desktop's persistent service.
    if [[ ${1:-} == daemon-restart || ${1:-} == restart ]]; then
        control_xrdp_daemon "$daemon_unit" "$1" "${2:-}"
    fi
    case "${1:-status}" in
        start|stop|channel|full-restart|daemon-start|daemon-stop)
            echo "Службы временного сеанса XRDP управляются при входе. Используйте «Перезапустить демон»." >&2
            exit 75
            ;;
    esac
fi

case "${1:-status}" in
    start)
        user_systemctl start lay-daemon.service
        apply_channel "$(text_backend)"
        ;;
    stop)
        user_systemctl stop lay-daemon.service
        stop_ime
        ;;
    restart)
        if daemon_active_for_channel; then
            user_systemctl restart lay-daemon.service
            apply_channel "$(text_backend)"
        else
            [[ $? == 1 ]] || exit 75
            stop_ime
        fi
        ;;
    full-restart)
        launch_full_restart
        ;;
    daemon-start|daemon-stop|daemon-restart)
        # Explicit daemon controls must not cycle IBus or change input sources.
        user_systemctl "${1#daemon-}" lay-daemon.service
        ;;
    session-kind)
        if [[ $daemon_unit == lay-daemon.service ]]; then
            echo standard
        else
            echo xrdp
        fi
        ;;
    open-logs)
        open_logs "$daemon_unit"
        ;;
    daemon-is-active)
        if user_systemctl is-active --quiet "$daemon_unit"; then
            exit 0
        else
            status=$?
        fi
        if (( status == 3 )) && ! confirmed_inactive "$daemon_unit"; then
            exit 75
        fi
        if [[ $daemon_unit != lay-daemon.service && $status == 4 ]]; then
            if xrdp_daemon_missing "$daemon_unit"; then
                printf '%s\n' xrdp-missing
            else
                exit 75
            fi
        fi
        exit "$status"
        ;;
    channel)
        if daemon_active_for_channel; then
            apply_channel "${2:-$(text_backend)}"
        else
            [[ $? == 1 ]] || exit 75
            stop_ime
        fi
        ;;
    status)
        daemon="$(user_systemctl is-active "$daemon_unit" || true)"
        printf 'daemon=%s\n' "${daemon:-unknown}"
        report_status=0
        if ! count="$(session_lay_ibus_engines list report | wc -l)"; then
            report_status=1
            count=unknown
        fi
        printf 'ime_processes=%s\n' "$count"
        if kde_session; then
            map="$(current_kde_ime)" || map=
            printf 'kde_layout=%s\n' "${map:-unknown}"
        else
            map="$(current_gnome_layout)" || map=
            printf 'gnome_layout=%s\n' "${map:-unknown}"
        fi
        engine="$(timeout 1s ibus engine)" || engine=
        printf 'ibus_engine=%s\n' "${engine:-unknown}"
        exit "$report_status"
        ;;
    *)
        echo "usage: lay-runtime-control {daemon-start|daemon-stop|daemon-restart [--active-only|--missing-only]|daemon-is-active|session-kind|open-logs|start|stop|restart|full-restart|channel [ime|uinput|auto]|status}" >&2
        exit 2
        ;;
esac
