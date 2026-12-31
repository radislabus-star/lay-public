#!/usr/bin/env bash
# Stable release discovery, apply and scheduling controls have one owner.
set -euo pipefail
SCRIPT="$(readlink -f -- "${BASH_SOURCE[0]}")"
MODE="${1:---interactive}"
(( $# <= 1 )) || { echo "Ожидается один режим lay-update." >&2; exit 2; }

desktop="${XDG_CURRENT_DESKTOP:-${XDG_SESSION_DESKTOP:-${DESKTOP_SESSION:-}}}"
is_plasma() {
    [[ "${desktop,,}" =~ (^|:)(kde|plasma(x11|wayland)?)(:|-|$) ]]
}

xrdp_session() {
    local session="${XDG_SESSION_ID:-}" transient
    is_plasma || return 1
    [[ -n "${XRDP_SESSION:-}" ]] && return 0
    [[ "$session" =~ ^[a-zA-Z0-9_]{1,48}$ ]] || return 1
    # The layout follower may outlive either member of a dedicated pair.
    # A missing daemon never transfers ownership to a different login.
    for transient in "/run/user/$(id -u)" "${XDG_RUNTIME_DIR:-}"; do
        [[ "$transient" == /* ]] || continue
        transient="$transient/systemd/transient"
        if [[ -f "$transient/lay-xrdp-$session-daemon.service" ||
              -f "$transient/lay-xrdp-$session-layout.service" ||
              -f "$transient/lay-xrdp-$session-ime.service" ]]; then
            return 0
        fi
    done
    return 1
}

valid_xrdp_endpoint() {
    [[ -z "${WAYLAND_DISPLAY:-}" && "${XDG_SESSION_TYPE:-x11}" == x11 &&
       "${DISPLAY:-}" =~ ^:[0-9]+([.]0)?$ && "${XDG_SESSION_ID:-}" =~ ^[a-zA-Z0-9_]{1,48}$ ]]
}

timer_status() {
    local state active
    state="$(systemctl --user show lay-auto-update.timer --property=UnitFileState --value)"
    active="$(systemctl --user show lay-auto-update.timer --property=ActiveState --value)"
    case "$state" in
        enabled|enabled-runtime) ;;
        disabled|masked|masked-runtime) state=disabled ;;
        *) echo "Не удалось определить состояние таймера Lay ($state)." >&2; return 1 ;;
    esac
    case "$active" in
        active) active=enabled ;;
        inactive) active=disabled ;;
        *) echo "Состояние таймера Lay не подтверждено ($active)." >&2; return 1 ;;
    esac
    # Show whether it runs now. After a write both the live and login state matter.
    if [[ -n "${1:-}" && ( "$state" != "$1" || "$active" != "$1" ) ]]; then
        echo "Не удалось применить выбранный режим автообновления." >&2
        return 1
    fi
    echo "$active"
}

case "$MODE" in
    --install-session)
        # Also used by install.sh when launched by a previous release.
        if xrdp_session; then echo xrdp; else echo standard; fi
        exit 0 ;;
    --menu)
        terminal_command='bash "$1" --interactive; result=$?; printf "\nНажми Enter, чтобы закрыть окно..."; read -r; exit "$result"'
        terminals=(gnome-terminal kgx konsole wezterm kitty xterm)
        if is_plasma; then
            terminals=(konsole gnome-terminal kgx wezterm kitty xterm)
        fi
        for terminal in "${terminals[@]}"; do
            command -v "$terminal" >/dev/null || continue
            case "$terminal" in
                gnome-terminal) exec "$terminal" --wait -- bash -c "$terminal_command" lay-update-menu "$SCRIPT" ;;
                konsole) exec "$terminal" --separate -e bash -c "$terminal_command" lay-update-menu "$SCRIPT" ;;
                kgx) exec "$terminal" -- bash -c "$terminal_command" lay-update-menu "$SCRIPT" ;;
                wezterm) exec "$terminal" start -- bash -c "$terminal_command" lay-update-menu "$SCRIPT" ;;
                *) exec "$terminal" -e bash -c "$terminal_command" lay-update-menu "$SCRIPT" ;;
            esac
        done
        echo "Не найден терминал для обновления Lay. Запусти lay-update в своём терминале." >&2
        exit 1 ;;
    --auto-status)
        timer_status
        exit 0 ;;
    --auto-enable)
        systemctl --user enable --now lay-auto-update.timer
        timer_status enabled
        exit 0 ;;
    --auto-disable)
        # Do not cancel an installation already replacing files.
        systemctl --user disable --now lay-auto-update.timer
        timer_status disabled
        exit 0 ;;
    --check|--interactive|--automatic|--resume|--source-only|--install-xrdp-tray) ;;
    *) echo "Неизвестный режим: $MODE" >&2; exit 2 ;;
esac
state_dir="${XDG_STATE_HOME:-$HOME/.local/state}/lay"
mkdir -p "$state_dir"
# The lock belongs to the current process only after flock succeeds.
regular_or_absent() {
    if [[ -L "$1" || ( -e "$1" && ( ! -f "$1" || "$(stat -c %h -- "$1")" != 1 ) ) ]]; then
        echo "Ожидался обычный файл состояния Lay ($1)." >&2
        exit 1
    fi
}
regular_or_absent "$state_dir/update.lock"
exec 9>>"$state_dir/update.lock"
flock -n 9 || { echo "Другое обновление Lay уже выполняется." >&2; exit 75; }

restart_kde_tray() {
    ready_dir="$(mktemp -d "$state_dir/.tray-XXXXXXXX")"
    trap 'rm -f -- "$ready_dir/ready"; rmdir -- "$ready_dir"' EXIT
    tray_pid=""
    candidates=()
    if running="$(pgrep -u "$(id -u)" -f '(^|/)lay-kde-tray(\.py)?$')"; then
        mapfile -t candidates <<<"$running"
    elif [[ "$?" != 1 ]]; then
        echo "Не удалось проверить запущенные процессы трея Lay." >&2
        exit 1
    fi
    if (( ${#candidates[@]} )); then
        /usr/bin/python3 "$source_dir/scripts/lay_session.py" stop-tray "${candidates[@]}"
    fi
    if [[ "$MODE" == --automatic && -n "${INVOCATION_ID:-}" ]]; then
        # A child of the oneshot service is killed at exit, even with nohup.
        # Use the same user's manager and pin the updater's graphical session.
        display_env=()
        for key in DISPLAY WAYLAND_DISPLAY XAUTHORITY DBUS_SESSION_BUS_ADDRESS XDG_CURRENT_DESKTOP XDG_SESSION_TYPE XDG_SESSION_ID XRDP_SESSION LAY_CONFIG_PATH; do
            if [[ -v "$key" ]]; then
                display_env+=("--setenv=$key")
            else
                display_env+=("--property=UnsetEnvironment=$key")
            fi
        done
        unit="lay-kde-tray-$INVOCATION_ID.service"
        systemd-run --user --quiet --collect --service-type=exec --unit="$unit" "${display_env[@]}" \
            --setenv="LAY_UPDATE_TRAY_READY_DIR=$ready_dir" \
            -- "$HOME/.local/bin/lay-kde-tray" 9>&-
    else
        regular_or_absent "$state_dir/kde-tray.log"
        LAY_UPDATE_TRAY_READY_DIR="$ready_dir" nohup "$HOME/.local/bin/lay-kde-tray" \
            9>&- >"$state_dir/kde-tray.log" 2>&1 &
        tray_pid=$!
    fi
    # exec success cannot confirm that Qt constructed the tray and started its event loop.
    for ((attempt=0; attempt<80; attempt++)); do
        [[ ! -f "$ready_dir/ready" ]] || break
        if [[ -n "$tray_pid" ]]; then
            if ! kill -0 "$tray_pid" 2>/dev/null; then wait "$tray_pid"; break; fi
        elif (( attempt % 10 == 0 )); then
            systemctl --user is-active --quiet "$unit" || break
        fi
        sleep 0.1
    done
    [[ -f "$ready_dir/ready" ]] || { echo "Трей Lay не подтвердил запуск." >&2; exit 1; }
}

if [[ "$MODE" == --install-xrdp-tray ]]; then
    # Called by install.sh after switching the dedicated daemon and IME.
    # A previous tray may still hold this display's singleton lock.
    source_dir="$(dirname "$SCRIPT")"
    if ! xrdp_session || ! valid_xrdp_endpoint ||
       [[ ! -f "$source_dir/scripts/lay_session.py" || ! -x "$HOME/.local/bin/lay-kde-tray" ]]; then
        echo "Не подтверждён запуск трея Lay из установщика XRDP." >&2
        exit 75
    fi
    regular_or_absent "$state_dir/kde-tray.log"
    restart_kde_tray
    exit 0
fi

# Git hooks can export paths that override even an explicit git -C.
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_COMMON_DIR GIT_OBJECT_DIRECTORY GIT_ALTERNATE_OBJECT_DIRECTORIES
if [[ "$MODE" == --source-only ]]; then
    # Explicit developer operation, never called by menus or the timer.
    cd "$(dirname "$SCRIPT")"
    [[ "$(git rev-parse --show-toplevel)" == "$(pwd -P)" ]] &&
        git ls-files --error-unmatch -- update.sh >/dev/null || {
        echo "Режим --source-only доступен в исходном репозитории Lay." >&2
        exit 1
    }
    upstream="$(git rev-parse --abbrev-ref --symbolic-full-name '@{u}')"
    git fetch --quiet "${upstream%%/*}"
    git merge --ff-only "$upstream"
    exit 0
fi
verifier="$HOME/.local/lib/lay/verify/lay_update_runtime.py"
reported_files=""
if [[ -f "$verifier" && ( -f "$HOME/.local/lib/lay/bin/.release-sha256" ||
                          -f "$HOME/.local/lib/lay/bin/.next-release-sha256" ) ]]; then
    # A missing or misdirected launcher is itself repairable. Never use its
    # version as authority for upgrades or downgrades.
    # Keep identify's argv and stdout usable during mixed-version recovery.
    if [[ "$MODE" == --interactive ]] && xrdp_session; then
        # Both descriptors go into this private capture. The version is first,
        # followed by an optional marker written separately from stdout.
        installed="$(
            LAY_UPDATE_DISCOVERY_MODE="$MODE" LAY_UPDATE_DISCOVERY_FD=3 \
                /usr/bin/python3 -B "$verifier" identify 3>&1
        )"
        if [[ "$installed" =~ $'\n'LAY_UPDATE_REPORTED_FILES=((-|[0-9a-f]{64}):(-|[0-9a-f]{64}))$ ]]; then
            reported_files="${BASH_REMATCH[1]}"
            installed="${installed%$'\n'*}"
        fi
    else
        installed="$(LAY_UPDATE_DISCOVERY_MODE="$MODE" LAY_UPDATE_DISCOVERY_FD= \
            /usr/bin/python3 -B "$verifier" identify)"
    fi
else
    installed="$("$HOME/.local/bin/lay" --version)"
fi
[[ "$installed" == "lay "* ]] || {
    echo "Не удалось подтвердить версию установленного Lay." >&2; exit 1;
}
installed="${installed#lay }"
api="${LAY_UPDATE_RELEASE_API:-https://api.github.com/repos/radislabus-star/lay-public/releases/latest}"
repository="${LAY_UPDATE_REPOSITORY_URL:-https://github.com/radislabus-star/lay-public.git}"
source_dir="${XDG_DATA_HOME:-$HOME/.local/share}/lay/update-source"
receipt="$state_dir/installed-release"
pending="$state_dir/pending-release"
part='(0|[1-9][0-9]*)'
identity="v${part}[.]${part}[.]$part [a-f0-9]{40}"
install_pattern="^install $identity$"
session_pattern="^(refresh|desktop) $identity [a-f0-9]{64}$"
local_tag=""
if [[ "$MODE" == --resume ]]; then
    # Explicit recovery only. No fallback to a stale version for a normal
    # lookup, scheduled upgrade, invalid release response or failed TLS check.
    regular_or_absent "$pending"
    record=""
    if [[ -s "$pending" ]]; then record="$(cat "$pending")"; fi
    if [[ ! "$record" =~ $install_pattern && ! "$record" =~ $session_pattern ]]; then
        echo "Нет прерванной установки с сохранённым коммитом Lay." >&2
        exit 1
    fi
    read -r _ local_tag local_commit _ <<<"$record"
    if [[ "$record" =~ $session_pattern && "$local_tag" != "v$installed" ]]; then
        echo "Версия Lay изменилась после прерывания обновления. Проверьте обновления заново." >&2
        exit 1
    fi
fi
if ! release="$(python3 - "$api" "$installed" "$local_tag" <<'PY'
import http.client, json, re, socket, sys, time, urllib.error, urllib.request


def transport_error(error):
    reason = getattr(error, "reason", error)
    if isinstance(reason, socket.gaierror) and reason.errno == socket.EAI_AGAIN:
        return "Временная ошибка DNS"
    if isinstance(reason, ConnectionRefusedError):
        return "Соединение отклонено"
    if isinstance(reason, (TimeoutError, ConnectionError, http.client.IncompleteRead)):
        return "Соединение прервано"
    return None


def read_release(request, read):
    deadline = time.monotonic() + 20
    for attempt in (1, 2, 3):
        try:
            with urllib.request.urlopen(request, timeout=max(.1, deadline - time.monotonic())) as response:
                return read(response)
        except (OSError, http.client.IncompleteRead) as error:
            cause = transport_error(error)
            if not cause or attempt == 3 or time.monotonic() + attempt >= deadline:
                raise
            print(f"{cause}. Повторяю проверку релиза через {attempt} с.", file=sys.stderr)
            time.sleep(attempt)


def discover(source):
    request = urllib.request.Request(source, headers={
        "Accept": "application/vnd.github+json", "User-Agent": "Lay-updater"})
    try:
        data = read_release(request, json.load)
    except (OSError, http.client.IncompleteRead) as error:
        cause = transport_error(error)
        if isinstance(error, urllib.error.HTTPError) and error.code in (403, 429, 502, 503, 504):
            cause = f"HTTP {error.code}"
        if source != "https://api.github.com/repos/radislabus-star/lay-public/releases/latest" or not cause:
            raise
        source = "https://github.com/radislabus-star/lay-public/releases/latest"
        print(f"GitHub API недоступен ({cause}). Проверяю официальную страницу релизов.",
              file=sys.stderr)
        request = urllib.request.Request(source, method="HEAD", headers={
            "User-Agent": "Lay-updater", "Cache-Control": "no-cache"})
        match = re.fullmatch(
            r"https://github\.com/radislabus-star/lay-public/releases/tag/(v[0-9]+\.[0-9]+\.[0-9]+)",
            read_release(request, lambda response: response.geturl()))
        if match is None:
            raise ValueError("не удалось подтвердить официальный тег стабильного релиза")
        return match.group(1), source
    if data.get("draft") is not False or data.get("prerelease") is not False:
        raise ValueError("ответ не является стабильным опубликованным релизом")
    return data.get("tag_name", ""), source


try:
    if sys.argv[3]:
        tag, source = sys.argv[3], "локальная-копия"
    else:
        tag, source = discover(sys.argv[1])
    version = r"(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){2}"
    if not re.fullmatch("v" + version, tag):
        raise ValueError("некорректный тег стабильного релиза")
    if not re.fullmatch(version, sys.argv[2]):
        raise ValueError("не удалось определить установленную версию")
    latest = tuple(map(int, tag[1:].split(".")))
    current = tuple(map(int, sys.argv[2].split(".")))
    print(tag, tag[1:], "new" if latest > current else "current" if latest == current else "newer", source)
except Exception as error:
    print(f"Ошибка проверки стабильного релиза: {error}", file=sys.stderr)
    sys.exit(1)
PY
)"; then
    if [[ "$MODE" == --interactive && -s "$pending" ]]; then
        echo "Если установка была прервана, её можно продолжить командой lay-update --resume." >&2
    fi
    exit 1
fi
read -r tag version relation source <<<"$release"
if [[ "$MODE" == --resume ]]; then
    printf '=== продолжение установки ===\nустановлено: %s\nлокальная копия: %s\n' "$installed" "$version"
else
    printf '=== проверка обновлений ===\nустановлено: %s\nстабильный релиз: %s\nисточник: %s\n' "$installed" "$version" "$source"
fi
refresh_xrdp() {
    if [[ -n "$session_pin" ]]; then
        # Run the verified helper shipped with this updater. Only its
        # installer dependencies come from the pinned release directory.
        PYTHONPATH="$source_dir/scripts/compat" /usr/bin/python3 -sB \
            "${verifier%/*}/compat/lay_xrdp_refresh.py" --existing
    else
        /usr/bin/python3 -B "$source_dir/scripts/compat/lay_xrdp_refresh.py"
    fi
}
verify_release() {
    local xrdp_completion="" earlier_files=""
    if [[ "${3:-}" == complete && ( "$MODE" == --interactive || "$MODE" == --resume ) ]]; then
        xrdp_completion=1
        earlier_files="$reported_files"
    fi
    # Pass the advisory request to the verifier that is on disk at this point.
    # Older verifiers still receive their original action and version.
    LAY_UPDATE_XRDP_COMPLETION="$xrdp_completion" LAY_UPDATE_REPORTED_FILES="$earlier_files" \
        /usr/bin/python3 -B "$verifier" "$1" "${2:-$version}"
}
# Neither a missing .git nor core.worktree may redirect the updater into
# another checkout. Check both the reported directory and the command status.
verify_source_root() {
    local reported physical
    [[ -d "$1/.git" && ! -L "$1/.git" ]] &&
        reported="$(git -C "$1" rev-parse --show-toplevel)" &&
        physical="$(cd "$1" && pwd -P)" &&
        [[ "$reported" == "$physical" ]] || {
        echo "Каталог обновления не является отдельным репозиторием Lay." >&2; exit 1;
    }
}
verify_managed_checkout() {
    local extra config
    [[ ! -L "$source_dir" && -d "$source_dir" &&
       ! -L "$source_dir/.lay-updater-owner" && -f "$source_dir/.lay-updater-owner" ]] &&
    [[ "$(cat "$source_dir/.lay-updater-owner")" == lay-stable-updater-v1 ]] || {
        echo "Отказ: каталог не принадлежит updater: $source_dir" >&2; exit 1;
    }
    verify_source_root "$source_dir"
    # Cargo reads local configuration even when ignored by Git.
    # Do not let assume-unchanged or sparse index bits hide local changes.
    git -C "$source_dir" ls-files -v | awk '$1 != "H" { bad=1 } END { exit bad+0 }' &&
        git -C "$source_dir" -c core.filemode=true diff --quiet &&
        git -C "$source_dir" diff --cached --quiet &&
        extra="$(git -C "$source_dir" ls-files --others --exclude-standard -- . ':(exclude).lay-updater-owner')" &&
        config="$(git -C "$source_dir" ls-files --others -- .cargo/config .cargo/config.toml)" &&
        [[ -z "$extra" && -z "$config" ]] || {
        echo "Отказ: исходники updater изменены; изменения сохранены." >&2; exit 1;
    }
}
# There is no global completion receipt yet. Only the exact installed
# release, its active checkout and its unchanged desktop retry may be used.
# Recheck after the prompt before allowing any operation on the session.
verify_session_pin() {
    local recorded="" launcher="$HOME/.local/bin/lay-runtime-control" pin="$pending_tag $pending_commit"
    regular_or_absent "$pending"
    regular_or_absent "$receipt"
    if [[ -e "$receipt" ]]; then recorded="$(cat "$receipt")"; fi
    verify_managed_checkout
    if [[ ! -s "$pending" || "$(cat "$pending")" != "$record" ||
          ( -e "$receipt" && ! "$recorded" =~ ^$identity$ ) ||
          ( "$recorded" == "$pending_tag "* && "$recorded" != "$pin" ) ||
          ! -L "$launcher" || "$(readlink -f "$launcher")" != "$source_dir/scripts/lay-runtime-control.sh" ||
          "$(git -C "$source_dir" remote get-url origin)" != "$repository" ||
          "$(git -C "$source_dir" rev-parse --verify HEAD)" != "$pending_commit" ]]; then
        echo "Не подтверждены файлы текущего выпуска для восстановления XRDP." >&2
        exit 75
    fi
}

dedicated=0
if xrdp_session; then
    dedicated=1
    if [[ "$MODE" != --check && "$MODE" != --source-only ]] && ! valid_xrdp_endpoint; then
        echo "Не удалось подтвердить графический сеанс XRDP. Обновление отложено." >&2
        exit 75
    fi
fi
# A desktop retry belongs to the original graphical endpoint, even if a
# different display for this user happens to run the next timer job.
kind=other
if is_plasma; then kind=kde
elif [[ "${desktop,,}" =~ (^|:)gnome(:|-|$) ]]; then kind=gnome
fi
x_display="${DISPLAY:-}"
bus="${DBUS_SESSION_BUS_ADDRESS:-}"
profile=()
if [[ -v LAY_CONFIG_PATH && "$LAY_CONFIG_PATH" != "$HOME/.config/lay/config.json" ]]; then
    profile=("$LAY_CONFIG_PATH")
fi
endpoint="$(printf '%s\0' "$kind" "${WAYLAND_DISPLAY:-${x_display%.0}}" "${bus%%,guid=*}" "${profile[@]}" | sha256sum)"
legacy_endpoint=""
if (( dedicated )); then
    legacy_endpoint="${endpoint%% *}"
    endpoint="$(printf '%s\0' "$kind-xrdp-${XDG_SESSION_ID:-}" "${x_display%.0}" "${bus%%,guid=*}" "${profile[@]}" | sha256sum)"
fi
resume=""
session_only=0
session_pin=""
runtime_only=0
pending_tag=""
pending_commit=""
previous_endpoint=""
deferred="$state_dir/xrdp-deferred-desktop"
deferred_endpoint=""
if [[ "$relation" != newer ]]; then
    regular_or_absent "$pending"
    regular_or_absent "$receipt"
    regular_or_absent "$deferred"
fi
if [[ "$relation" != newer && -e "$pending" ]]; then
    # A failed installer may have replaced the CLI, or left the old one.
    record="$(cat "$pending")"
    if [[ ! "$record" =~ $install_pattern && ! "$record" =~ $session_pattern ]]; then
        echo "Повреждена запись незавершённого обновления Lay. Проверьте $pending." >&2
        exit 1
    fi
    read -r _ pending_tag pending_commit previous_endpoint <<<"$record"
    if [[ "$pending_tag" != "$tag" ]] &&
       [[ "$(printf '%s\n' "$pending_tag" "$tag" | LC_ALL=C sort -V | tail -1)" == "$pending_tag" ]]; then
        echo "Ожидает завершения более новая установка $pending_tag. Используйте lay-update --resume." >&2
        exit 75
    fi
fi
# During a cross-login upgrade pending-release tracks the installing desktop.
# Keep the other desktop's activation through interrupted installs and retries.
# A crash on either side of the swap can leave the original owner in both files.
if [[ "$relation" != newer && -e "$deferred" ]]; then
    saved="$(cat "$deferred")"
    held="${saved% | *}"
    transfer="${saved##* | }"
    claimant="${transfer##* }"
    owner="${held##* }"
    if [[ "$held" != desktop\ * || ! "$held" =~ $session_pattern ||
          "$transfer" != refresh\ * || ! "$transfer" =~ $session_pattern ||
          "$owner" == "$claimant" || -z "$pending_tag" ]]; then
        echo "Не подтверждена отложенная активация Lay в другом сеансе." >&2
        exit 75
    fi
    if [[ "${record:-}" != "desktop $pending_tag $pending_commit $owner" ]]; then
        if (( ! dedicated )) || ! valid_xrdp_endpoint ||
           [[ "$claimant" != "${endpoint%% *}" ||
              "$transfer" != "refresh $pending_tag $pending_commit $claimant" ||
              ( -n "$previous_endpoint" && "$previous_endpoint" != "$claimant" ) ]]; then
            echo "Продолжите установку Lay в начавшем её сеансе XRDP." >&2
            exit 75
        fi
        if [[ "$pending_tag" != "$tag" ]]; then
            echo "Сначала завершите установку $pending_tag в XRDP через lay-update --resume." >&2
            exit 75
        fi
        deferred_endpoint="$owner"
    fi
fi
if [[ "$relation" == current ]]; then
    # Only the matching installed CLI may resume directly at desktop refresh.
    if (( dedicated )) && valid_xrdp_endpoint &&
       [[ ( "$MODE" == --interactive || "$MODE" == --check ) &&
          "${record:-}" == "desktop $tag $pending_commit $previous_endpoint" &&
          "$previous_endpoint" != "${endpoint%% *}" && "$previous_endpoint" != "$legacy_endpoint" ]]; then
        # A separate desktop already verified the shared files. It still owns
        # its pending activation. Only inspect or repair this login's pair.
        echo "Проверяю установленные файлы и службы текущего сеанса XRDP."
        session_pin="$tag $pending_commit"
        verify_session_pin
    elif [[ -n "$pending_tag" ]]; then
        resume="$record"
    elif [[ -e "$receipt" && ! "$(cat "$receipt")" =~ ^$identity$ ]]; then
        # A partial receipt cannot prove a complete installation. Offer the
        # ordinary repair instead of resuming directly at the desktop step.
        echo "Не удалось подтвердить запись об установке Lay." >&2
        resume="legacy"
    elif [[ -s "$receipt" && -f "$source_dir/.lay-updater-owner" &&
            -L "$HOME/.local/bin/lay-runtime-control" ]]; then
        launcher="$(readlink -f "$HOME/.local/bin/lay-runtime-control" || true)"
        recorded="$(cat "$receipt")"
        if [[ "$launcher" == "$source_dir/scripts/lay-runtime-control.sh" ]]; then
            verify_managed_checkout
            if ! active_commit="$(git -C "$source_dir" rev-parse --verify HEAD)" ||
               [[ "$recorded" != "$tag $active_commit" ]]; then
                resume=legacy
            fi
        elif [[ "$launcher" == "$source_dir-archive-"*/scripts/lay-runtime-control.sh &&
                ( "$recorded" != "$tag "* ||
                  "$launcher" != "$source_dir-archive-${recorded#* }/scripts/lay-runtime-control.sh" ) ]]; then
            resume=legacy
        fi
    fi
    if [[ -z "$resume" && ( -n "$session_pin" || -e "$verifier" ||
          -e "$HOME/.local/lib/lay/bin/.release-sha256" || "$SCRIPT" == "$HOME/.local/lib/lay/update.sh" ) ]]; then
        if ! verify_release files; then
            echo "Установленные файлы Lay требуют восстановления." >&2
            [[ -z "$session_pin" ]] || exit 75
            resume=legacy
        elif (( dedicated )) && [[ "$MODE" != --automatic || ! -s "$receipt" || ! -d "$source_dir" ]] &&
                ! verify_release xrdp-check; then
            echo "Сеанс XRDP требует восстановления." >&2
            [[ "$MODE" != --check ]] || exit 1
            if [[ "$MODE" == --automatic ]]; then
                echo "Не подтверждены исходники для автоматического восстановления XRDP." >&2
                exit 75
            fi
            session_only=1
        elif (( ! dedicated )) && ! verify_release check; then
            echo "Сеанс Lay требует восстановления." >&2
            [[ "$MODE" != --check ]] || exit 1
            runtime_only=1
        fi
    fi
    if (( runtime_only || session_only )); then
        echo "Повторная сборка не требуется."
    elif [[ -n "$session_pin" ]]; then
        echo "✓ В сеансе XRDP работают демон и IME Lay $version."
        echo "✓ Для этого сеанса XRDP обновлений нет. Повторять установку здесь не нужно."
        echo "В другом сеансе ещё нужно активировать эту же версию Lay."
        exit 0
    elif [[ -z "$resume" ]]; then
        # The same files may already be current in the other desktop.
        if [[ "$MODE" == --automatic && -s "$receipt" && -d "$source_dir" &&
              "$(cat "$receipt")" == "$tag "* ]] && (( dedicated )); then
            session_only=1
        else
            echo "✓ обновлений нет, установлена актуальная стабильная версия"; exit 0
        fi
    else
        if [[ "$MODE" == --automatic && "$kind" == gnome && "$resume" == desktop\ * ]]; then
            echo "Проверяю отложенную активацию Lay $version в GNOME."
        else
            echo "Обновление Lay $version не завершено. Повторный запуск продолжит установку." >&2
        fi
        [[ "$MODE" != --check ]] || exit 1
    fi
elif [[ "$relation" == newer ]]; then
    echo "Установленная версия новее стабильной; понижение не выполняется."; exit 0
else
    echo "Доступно обновление: $installed → $version"
    [[ "$MODE" != --check ]] || exit 0
fi
if [[ "$MODE" == --interactive || "$MODE" == --resume ]]; then
    prompt="Собрать и установить стабильный релиз?"
    if (( runtime_only || session_only )); then prompt="Восстановить процессы Lay в этом сеансе?"; fi
    if [[ "$MODE" == --resume ]]; then
        prompt="Завершить установку $tag из локальной копии без проверки последней версии?"
    fi
    read -r -p "$prompt [y/N] " answer || answer=""
    # Cyrillic character classes and case conversion depend on the terminal locale.
    case "$answer" in
        [yY]|[yY][eE][sS]|д|Д|да|дА|Да|ДА) ;;
        *) echo "Обновление отменено."; exit 0 ;;
    esac
fi
if (( runtime_only )); then
    verify_release repair
    verify_release check
    echo "✓ процессы Lay соответствуют установленной версии $version"
    exit 0
fi
if is_plasma && [[ "$MODE" != --automatic || -z "${INVOCATION_ID:-}" ]]; then
    regular_or_absent "$state_dir/kde-tray.log"
fi
if [[ -n "$session_pin" ]]; then
    verify_session_pin
    verify_release files
elif [[ -e "$source_dir" || -L "$source_dir" ]]; then
    verify_managed_checkout
else
    [[ "$MODE" != --resume ]] || { echo "Локальная копия Lay не найдена." >&2; exit 1; }
    # Never leave an unmarked directory at the permanent path on interruption.
    mkdir -p "${source_dir%/*}"
    staging="$(mktemp -d "${source_dir%/*}/.init-XXXXXXXX")"
    trap 'rm -rf -- "$staging"' EXIT
    # Published tag and archive receipts both identify SHA-1 Git objects.
    git -C "$staging" init --quiet --object-format=sha1
    verify_source_root "$staging"
    git -C "$staging" remote add origin "$repository"
    printf 'lay-stable-updater-v1\n' > "$staging/.lay-updater-owner"
    mv -nT -- "$staging" "$source_dir"
    [[ ! -e "$staging" ]] || { echo "Каталог обновления уже занят." >&2; exit 1; }
    trap - EXIT
    verify_source_root "$source_dir"
fi
# Check the actual fetch URL even on the first run. Git may rewrite an
# otherwise official URL via url.*.insteadOf in the user's configuration.
effective_origin="$(git -C "$source_dir" remote get-url origin)" &&
    [[ "$effective_origin" == "$repository" ]] || {
    echo "Отказ: изменён источник стабильных обновлений." >&2; exit 1;
}
# The installed updater is a standalone file. Keep the transport here so
# no file from an unverified archive is ever imported or executed.
release_archive() {
    python3 -I - "$source_dir" "$tag" "$1" "$2" <<'PY'
import json
import os
from pathlib import Path
import re
import shutil
import signal
import stat
import subprocess
import sys
import tarfile
import tempfile
import urllib.request

checkout = Path(sys.argv[1])
tag, action, pin = sys.argv[2:]
repository = "radislabus-star/lay-public"
mib = 1024 * 1024


def oid(value):
    if not isinstance(value, str) or not re.fullmatch("[0-9a-f]{40}", value):
        raise ValueError("неверный идентификатор Git")
    return value


class Direct(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args):
        raise ValueError("перенаправление при получении исходников")


def download(url):
    request = urllib.request.Request(url, headers={"User-Agent": "Lay-updater"})
    return urllib.request.build_opener(Direct()).open(request, timeout=30)


def unpack(commit, dest):
    prefix = "lay-public-" + commit
    total = 0
    with download(f"https://codeload.github.com/{repository}/tar.gz/{commit}") as response:
        with tarfile.open(fileobj=response, mode="r|gz") as archive:
            for n, member in enumerate(archive):
                parts = member.name.split("/")
                total += member.size
                if (n >= 10000 or member.size < 0 or total > 512 * mib or member.issparse()
                        or parts[0] != prefix or parts[1:2] == ["target"]
                        or any(p in ("", ".", "..", ".git") for p in parts)
                        or not (member.isdir() or member.isreg())):
                    raise ValueError("недопустимая запись в архиве")
                path = dest.joinpath(*parts[1:])
                if member.isdir():
                    path.mkdir(parents=True, exist_ok=True)
                else:
                    path.parent.mkdir(parents=True, exist_ok=True)
                    with archive.extractfile(member) as src, path.open("xb") as out:
                        shutil.copyfileobj(src, out)
                    path.chmod(0o755 if member.mode & 0o111 else 0o644)


def verify_tree(root, expected, scratch):
    # Rebuild an independent index from the bytes and executable bits on
    # disk. Never run a hook or a filter inherited from a user's Git config.
    if not stat.S_ISDIR(root.lstat().st_mode) or os.path.lexists(root / ".git") or (root / "target").is_symlink():
        raise ValueError("неверный каталог архива")
    db = scratch / "index.git"
    def git(*args):
        return subprocess.check_output(
            ["git", "--git-dir", str(db), "--work-tree", str(root), *args],
            cwd=root, env={"PATH": os.environ["PATH"], "GIT_CONFIG_GLOBAL": os.devnull,
                           "GIT_CONFIG_NOSYSTEM": "1"}, text=True).strip()
    git("init", "--quiet", "--template=", "--object-format=sha1")
    git("-c", "core.filemode=true", "add", "--force", "--all", "--", ".", ":(exclude,top)target")
    if git("write-tree") != expected:
        raise ValueError("содержимое исходников не совпадает с деревом Git")


def resolve():
    if action == "offline":
        return oid(pin), oid((checkout / ".git" / ("lay-tree-" + pin)).read_text().strip())
    url = f"https://api.github.com/repos/{repository}/commits/refs/tags/{tag}"
    with download(url) as response:
        data = json.loads(response.read(4 * mib))
    commit = oid(data["sha"])
    if pin and commit != pin:
        raise ValueError("для незавершённого выпуска изменился коммит")
    return commit, oid(data["commit"]["tree"]["sha"])


def prepare():
    commit, tree = resolve()
    target = checkout.with_name(checkout.name + "-archive-" + commit)
    record = checkout / ".git" / ("lay-tree-" + commit)
    with tempfile.TemporaryDirectory(dir=checkout.parent, prefix=".lay-download-") as tmp:
        scratch = Path(tmp)
        if target.is_symlink() or target.exists() or action == "offline":
            if record.is_symlink() or record.read_text().strip() != tree:
                raise ValueError("каталог не принадлежит обновлению Lay")
            verify_tree(target, tree, scratch)
        else:
            fresh = scratch / "sources"
            fresh.mkdir(mode=0o700)
            unpack(commit, fresh)
            verify_tree(fresh, tree, scratch)
            stamp = scratch / "tree"
            stamp.write_text(tree + "\n")
            stamp.replace(record)
            fresh.rename(target)
    print(commit)


try:
    def expired(*_):
        raise TimeoutError("истекло время проверки резервных исходников")
    signal.signal(signal.SIGALRM, expired)
    signal.alarm(180)
    prepare()
except Exception as error:
    print(f"Не удалось подтвердить резервные исходники Lay. {error}", file=sys.stderr)
    sys.exit(1)
PY
}

if (( session_only )) && [[ -z "$session_pin" ]]; then
    [[ -s "$receipt" && "$(cat "$receipt")" == "$tag "* ]] || {
        echo "Не подтверждена установленная версия для восстановления сеанса." >&2
        exit 75
    }
    read -r _ installed_commit < "$receipt"
    archive="$source_dir-archive-$installed_commit"
    if [[ -L "$HOME/.local/bin/lay-runtime-control" &&
          "$(readlink -f "$HOME/.local/bin/lay-runtime-control")" == "$archive/scripts/lay-runtime-control.sh" ]]; then
        commit="$(release_archive offline "$installed_commit")"
        source_dir="$archive"
    else
        commit="$(git -C "$source_dir" rev-parse --verify HEAD)"
    fi
    [[ "$(cat "$receipt")" == "$tag $commit" ]] || {
        echo "Установленная версия не совпадает с исходниками обновления." >&2; exit 1;
    }
fi
if (( session_only )); then
    refresh_xrdp
    verify_release xrdp-check "$version" complete
    echo "✓ службы Lay в сеансе XRDP соответствуют установленным файлам"
    exit 0
fi
export GIT_TERMINAL_PROMPT=0
# Release discovery and Git use different hosts. A temporary connection failure
# can happen between them. Pin the exact tag on both transports.
use_archive=0
fetch_sources() {
    local fetch_deadline remaining attempt fetch_error fetch_status reason pin
    fetch_deadline=$((SECONDS + 180))
    for attempt in 1 2 3; do
        remaining=$((fetch_deadline - SECONDS))
        (( remaining > 0 )) || { echo "Время загрузки релиза истекло." >&2; exit 124; }
        if fetch_error="$(LC_ALL=C timeout "$remaining" git -C "$source_dir" fetch --quiet --depth=1 origin "refs/tags/$tag" 2>&1)"; then
            break
        else
            fetch_status=$?
        fi
        # A reset during a pack transfer needs both transport and truncation
        # evidence. An index, TLS, tag or authentication failure alone is final.
        case "$fetch_status:$fetch_error" in
            128:*"RPC failed; curl 56 Recv failure: Connection reset by peer"*"fetch-pack: unexpected disconnect"*"fatal: early EOF"*)
                reason="Соединение с Git прервано во время загрузки" ;;
            128:*"Could not resolve host:"*)
                reason="DNS не смог определить адрес сервера Git" ;;
            128:*"Failed to connect to github.com port 443 after "*" ms: Could not connect to server"|\
            128:*"Failed to connect to github.com port 443"*"Connection refused"|\
            128:*"Failed to connect to github.com port 443"*"Connection timed out"|\
            128:*"Failed to connect to github.com port 443"*"Network is unreachable"|\
            128:*"Failed to connect to github.com port 443"*"No route to host")
                reason="Не удалось подключиться к github.com:443" ;;
            *)
                printf '%s\n' "$fetch_error" >&2
                exit "$fetch_status" ;;
        esac
        if [[ "$repository" == https://github.com/radislabus-star/lay-public.git &&
              "$api" == https://api.github.com/repos/radislabus-star/lay-public/releases/latest ]]; then
            echo "$reason. Запрашиваю резервную копию $tag через GitHub API и codeload.github.com." >&2
            pin=""
            if [[ "$tag" == "$pending_tag" ]]; then
                pin="$pending_commit"
            elif [[ -s "$receipt" ]]; then
                saved="$(cat "$receipt")"
                if [[ "$saved" =~ ^$identity$ && "$saved" == "$tag "* ]]; then pin="${saved#* }"; fi
            fi
            commit="$(release_archive fetch "$pin")"
            use_archive=1
            break
        fi
        if (( attempt == 3 )); then
            printf '%s\n' "$fetch_error" >&2
            echo "$reason. Загрузка прервана до установки. Повторите обновление после восстановления сети." >&2
            exit "$fetch_status"
        fi
        echo "$reason. Повторяю загрузку $tag через $attempt с." >&2
        sleep "$attempt"
    done
    if (( ! use_archive )); then
        commit="$(git -C "$source_dir" rev-parse --verify 'FETCH_HEAD^{commit}')"
    fi
}
if [[ "$MODE" == --resume ]]; then
    [[ "$pending_tag $pending_commit" == "$local_tag $local_commit" ]] || {
        echo "Изменилась запись незавершённой установки." >&2
        exit 1
    }
    if cached="$(git -C "$source_dir" rev-parse --verify -q HEAD)" && [[ "$cached" == "$pending_commit" ]]; then
        commit="$pending_commit"
    elif [[ -d "$source_dir-archive-$pending_commit" ]]; then
        commit="$(release_archive offline "$pending_commit")"
        use_archive=1
    else
        echo "Проверенная локальная копия $tag не найдена." >&2
        exit 1
    fi
else
    fetch_sources
fi
if [[ "$pending_tag" == "$tag" && "$pending_commit" != "$commit" ]]; then
    echo "Для незавершённого выпуска $tag на сервере изменился коммит. Обновление остановлено." >&2
    exit 1
fi
if [[ -s "$receipt" ]]; then
    recorded="$(cat "$receipt")"
    if [[ "$recorded" =~ ^$identity$ && "$recorded" == "$tag "* && "$recorded" != "$tag $commit" ]]; then
        echo "Коммит уже установленного выпуска $tag изменился. Восстановление остановлено." >&2
        exit 1
    fi
fi
if (( use_archive )); then
    # Installed launchers refer to this immutable tree after the updater exits.
    source_dir="$source_dir-archive-$commit"
    export PYTHONDONTWRITEBYTECODE=1
    echo "✓ резервные исходники проверены по дереву Git ($commit)"
fi
# Only the version of the top-level Lay package can authorize installation.
candidate_manifest() {
    if (( use_archive )); then
        cat "$source_dir/Cargo.toml"
    else
        git -C "$source_dir" show "$commit:Cargo.toml"
    fi
}
package="$(candidate_manifest | awk -F '"' '
    /^[[:space:]]*\[/ { pkg = ($0 ~ /^[[:space:]]*\[package\][[:space:]]*(#.*)?$/) }
    pkg && /^[[:space:]]*name[[:space:]]*=[[:space:]]*"/ { name=$2 }
    pkg && /^[[:space:]]*version[[:space:]]*=[[:space:]]*"/ { version=$2 }
    END { print name, version }
')"
[[ "$package" == "lay $version" ]] || {
    echo "Версия исходников не совпадает со стабильным релизом." >&2; exit 1;
}
record_progress() {
    local tmp
    tmp="$(mktemp "$state_dir/.release-XXXXXXXX")"
    printf '%s\n' "$2" > "$tmp"
    mv -fT -- "$tmp" "$1"
}
target="$tag $commit ${endpoint%% *}"
if (( dedicated )); then
    # Migrate an older matching receipt only to the scoped refresh.
    legacy="$tag $commit $legacy_endpoint"
    if [[ "$resume" == "desktop $legacy" || "$resume" == "refresh $legacy" ]]; then
        resume="refresh $target"
    fi
fi
# Only a confirmed newer install may share files with a pending desktop.
# Never take over another profile's refresh, or infer readiness from the CLI.
if [[ -n "$previous_endpoint" && "$previous_endpoint" != "${endpoint%% *}" &&
      "$previous_endpoint" != "$legacy_endpoint" ]]; then
    if (( dedicated && ! use_archive )) && valid_xrdp_endpoint &&
       [[ "$MODE" == --interactive && "$relation" == new &&
          "$record" == "desktop v$installed $pending_commit $previous_endpoint" ]]; then
        verify_session_pin
        verify_release xrdp-check "$installed" || {
            rc=$?
            (( rc == 75 )) || exit "$rc"
            # Another login may have replaced the files beneath our pair.
            # Repair only already-owned units, using the still-pinned helper.
            verify_session_pin
            verify_release files "$installed"
            echo "Проверяю, можно ли восстановить службы Lay в текущем сеансе XRDP."
            session_pin="$pending_tag $pending_commit" refresh_xrdp
            verify_session_pin
            verify_release xrdp-check "$installed"
        }
        verify_session_pin
        deferred_endpoint="$previous_endpoint"
        echo "В другом сеансе ожидает активация Lay. Обновляю файлы и только этот сеанс XRDP."
    else
        echo "Завершите обновление в исходном графическом сеансе Lay." >&2
        exit 75
    fi
fi
if [[ "$resume" == "desktop $target" || "$resume" == "refresh $target" ]]; then
    if ! verify_release files; then
        echo "Повторная установка повреждённых файлов Lay." >&2
        resume=""
    fi
fi
if (( ! use_archive )); then
    # Installed commands may still point into this checkout. Reject the
    # prospective package and any foreign desktop retry before moving it.
    git -C "$source_dir" checkout --quiet --no-overwrite-ignore --detach "$commit"
fi
if [[ "$resume" != "desktop $target" && "$resume" != "refresh $target" ]]; then
    if [[ -n "$deferred_endpoint" && "$previous_endpoint" == "$deferred_endpoint" ]]; then
        record_progress "$deferred" "$record | refresh $target"
    fi
    record_progress "$pending" "install $tag $commit"
    (
        cd "$source_dir"
        LAY_UPDATER_REFRESH=verified-v1 bash ./install.sh --update
    )
fi
actual="$("$HOME/.local/bin/lay" --version)"
[[ "$actual" == "lay $version" ]] || {
    echo "Установленная версия не совпадает с релизом: $actual" >&2; exit 1;
}
# Only an exact, previously installed desktop retry can wait quietly. A
# locked desktop is not an installation receipt. Leave both records intact.
if (( ! dedicated )) && [[ "$MODE" == --automatic && "$kind" == gnome &&
        "$relation" == current && "$resume" == "desktop $target" &&
        ! -e "$deferred" && ! -L "$deferred" && ! -L "$receipt" &&
        ( ! -e "$receipt" || "${recorded:-}" =~ ^$identity$ ) ]] &&
   lock_state="$(bash "$source_dir/scripts/check-gnome-extension-runtime.sh" --check-locked)" &&
   [[ "$lock_state" == locked ]] && verify_release check; then
    echo "GNOME заблокирован. Активация Lay $version отложена до следующей проверки после разблокировки."
    exit 0
fi
if [[ "$resume" != "desktop $target" ]]; then
    record_progress "$pending" "refresh $target"
fi
# A separate XRDP instance can share a user manager with the local GNOME
# desktop. Never direct its refresh at the other login's global unit.
if (( dedicated )); then
    verify_release files
    refresh_xrdp
else
    verify_release repair
fi
record_progress "$pending" "desktop $target"
if [[ "$kind" == kde ]]; then
    restart_kde_tray
elif [[ "$kind" == gnome ]]; then
    bash "$source_dir/scripts/check-gnome-extension-runtime.sh" --reload
fi
if (( dedicated )); then
    verify_release xrdp-check "$version" complete
else
    verify_release check
fi
if [[ -n "$deferred_endpoint" ]]; then
    # The original login will repair and check its own processes and activate
    # its desktop on the installed bytes. Do not issue its completion receipt.
    record_progress "$pending" "desktop $tag $commit $deferred_endpoint"
    rm -f -- "$deferred"
    echo "✓ В сеансе XRDP проверены демон, IME и трей Lay $version."
    echo "В другом сеансе осталось активировать обновление Lay."
    exit 0
fi
record_progress "$receipt" "$tag $commit"
rm -f -- "$deferred"
rm -f -- "$pending"
echo "✓ установлен стабильный Lay $version"
if (( dedicated )); then
    echo "Демон, IME и трей Lay проверены в текущем сеансе XRDP. Глобальный IBus не перезапускался."
else
    echo "Файлы и работающие процессы Lay проверены. Глобальный IBus не перезапускался."
fi
