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
    --check|--interactive|--automatic|--source-only) ;;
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
installed="$("$HOME/.local/bin/lay" --version)"
[[ "$installed" == "lay "* ]] || {
    echo "Не удалось подтвердить версию установленного Lay." >&2; exit 1;
}
installed="${installed#lay }"
api="${LAY_UPDATE_RELEASE_API:-https://api.github.com/repos/radislabus-star/lay-public/releases/latest}"
repository="${LAY_UPDATE_REPOSITORY_URL:-https://github.com/radislabus-star/lay-public.git}"
source_dir="${XDG_DATA_HOME:-$HOME/.local/share}/lay/update-source"
release="$(python3 - "$api" "$installed" <<'PY'
import json, re, socket, sys, time, urllib.error, urllib.request


def open_release(request):
    deadline = time.monotonic() + 20
    for attempt in (1, 2, 3):
        try:
            return urllib.request.urlopen(request, timeout=max(.1, deadline - time.monotonic()))
        except urllib.error.URLError as error:
            if isinstance(error.reason, socket.gaierror) and error.reason.errno == socket.EAI_AGAIN:
                cause = "Временная ошибка DNS"
            elif isinstance(error.reason, ConnectionRefusedError):
                cause = "Соединение отклонено"
            else:
                raise
            if attempt == 3 or time.monotonic() + attempt >= deadline:
                raise
            print(f"{cause}. Повторяю проверку релиза через {attempt} с.", file=sys.stderr)
            time.sleep(attempt)


try:
    source = sys.argv[1]
    request = urllib.request.Request(source, headers={
        "Accept": "application/vnd.github+json", "User-Agent": "Lay-updater"})
    try:
        with open_release(request) as response:
            data = json.load(response)
    except urllib.error.HTTPError as error:
        if (source != "https://api.github.com/repos/radislabus-star/lay-public/releases/latest"
                or error.code not in (403, 429, 502, 503, 504)):
            raise
        source = "https://github.com/radislabus-star/lay-public/releases/latest"
        print(f"GitHub API недоступен (HTTP {error.code}); проверка по официальной странице релизов.",
              file=sys.stderr)
        request = urllib.request.Request(source, method="HEAD", headers={
            "User-Agent": "Lay-updater", "Cache-Control": "no-cache"})
        with open_release(request) as response:
            match = re.fullmatch(
                r"https://github\.com/radislabus-star/lay-public/releases/tag/(v[0-9]+\.[0-9]+\.[0-9]+)",
                response.geturl())
        if match is None:
            raise ValueError("не удалось подтвердить официальный тег стабильного релиза")
        tag = match.group(1)
    else:
        tag = data.get("tag_name", "")
        if data.get("draft") is not False or data.get("prerelease") is not False:
            raise ValueError("ответ не является стабильным опубликованным релизом")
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
)"
read -r tag version relation source <<<"$release"
printf '=== проверка обновлений ===\nустановлено: %s\nстабильный релиз: %s\nисточник: %s\n' "$installed" "$version" "$source"
receipt="$state_dir/installed-release"
pending="$state_dir/pending-release"
resume=""
pending_tag=""
pending_commit=""
part='(0|[1-9][0-9]*)'
identity="v$part[.]$part[.]$part [a-f0-9]{40}"
if [[ "$relation" != newer ]]; then
    regular_or_absent "$pending"
    regular_or_absent "$receipt"
fi
if [[ "$relation" != newer && -e "$pending" ]]; then
    # A failed installer may have replaced the CLI, or left the old one.
    record="$(cat "$pending")"
    install_pattern="^install $identity$"
    session_pattern="^(refresh|desktop) $identity [a-f0-9]{64}$"
    if [[ ! "$record" =~ $install_pattern && ! "$record" =~ $session_pattern ]]; then
        echo "Повреждена запись незавершённого обновления Lay. Проверьте $pending." >&2
        exit 1
    fi
    read -r _ pending_tag pending_commit _ <<<"$record"
fi
if [[ "$relation" == current ]]; then
    # Only the matching installed CLI may resume directly at desktop refresh.
    if [[ -n "$pending_tag" ]]; then
        resume="$record"
    elif [[ -e "$receipt" && ! "$(cat "$receipt")" =~ ^$identity$ ]]; then
        # A partial receipt cannot prove a complete installation. Offer the
        # ordinary repair instead of resuming directly at the desktop step.
        echo "Не удалось подтвердить запись об установке Lay." >&2
        resume="legacy"
    elif [[ -s "$receipt" && -f "$source_dir/.lay-updater-owner" &&
            -L "$HOME/.local/bin/lay-runtime-control" &&
            "$(readlink -f "$HOME/.local/bin/lay-runtime-control")" == "$source_dir/scripts/lay-runtime-control.sh" &&
            "$(cat "$receipt")" != "$tag "* ]]; then
        resume="legacy"
    fi
    if [[ -z "$resume" ]]; then
        echo "✓ обновлений нет, установлена актуальная стабильная версия"; exit 0
    fi
    echo "Обновление Lay $version не завершено. Повторный запуск продолжит установку." >&2
    [[ "$MODE" != --check ]] || exit 1
elif [[ "$relation" == newer ]]; then
    echo "Установленная версия новее стабильной; понижение не выполняется."; exit 0
else
    echo "Доступно обновление: $installed → $version"
    [[ "$MODE" != --check ]] || exit 0
fi
if [[ "$MODE" == --interactive ]]; then
    read -r -p "Собрать и установить стабильный релиз? [y/N] " answer || answer=""
    case "$answer" in y|Y|yes|YES|д|Д|да|Да) ;; *) echo "Обновление отменено."; exit 0 ;; esac
fi
if is_plasma && [[ "$MODE" != --automatic || -z "${INVOCATION_ID:-}" ]]; then
    regular_or_absent "$state_dir/kde-tray.log"
fi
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
if [[ -e "$source_dir" || -L "$source_dir" ]]; then
    [[ ! -L "$source_dir" && -d "$source_dir" &&
       ! -L "$source_dir/.lay-updater-owner" && -f "$source_dir/.lay-updater-owner" ]] &&
    [[ "$(cat "$source_dir/.lay-updater-owner")" == lay-stable-updater-v1 ]] || {
        echo "Отказ: каталог не принадлежит updater: $source_dir" >&2; exit 1;
    }
    verify_source_root "$source_dir"
    [[ "$(git -C "$source_dir" remote get-url origin)" == "$repository" ]] || {
        echo "Отказ: изменён источник стабильных обновлений." >&2; exit 1;
    }
    # Cargo reads local configuration even when ignored by Git.
    git -C "$source_dir" diff --quiet && git -C "$source_dir" diff --cached --quiet &&
        extra="$(git -C "$source_dir" ls-files --others --exclude-standard -- . ':(exclude).lay-updater-owner')" &&
        config="$(git -C "$source_dir" ls-files --others -- .cargo/config .cargo/config.toml)" &&
        [[ -z "$extra" && -z "$config" ]] || {
        echo "Отказ: исходники updater изменены; изменения сохранены." >&2; exit 1;
    }
else
    # Never leave an unmarked directory at the permanent path on interruption.
    mkdir -p "${source_dir%/*}"
    staging="$(mktemp -d "${source_dir%/*}/.init-XXXXXXXX")"
    trap 'rm -rf -- "$staging"' EXIT
    git -C "$staging" init --quiet
    verify_source_root "$staging"
    git -C "$staging" remote add origin "$repository"
    printf 'lay-stable-updater-v1\n' > "$staging/.lay-updater-owner"
    mv -nT -- "$staging" "$source_dir"
    [[ ! -e "$staging" ]] || { echo "Каталог обновления уже занят." >&2; exit 1; }
    trap - EXIT
    verify_source_root "$source_dir"
fi
export GIT_TERMINAL_PROMPT=0
# Release discovery and Git use different hosts. A transient lookup failure
# can happen between them. Keep one time budget, one origin and the exact tag.
fetch_deadline=$((SECONDS + 180))
for attempt in 1 2 3; do
    remaining=$((fetch_deadline - SECONDS))
    (( remaining > 0 )) || { echo "Время загрузки релиза истекло." >&2; exit 124; }
    if fetch_error="$(LC_ALL=C timeout "$remaining" git -C "$source_dir" fetch --quiet --depth=1 origin "refs/tags/$tag" 2>&1)"; then
        break
    else
        fetch_status=$?
    fi
    if [[ "$fetch_status" != 128 || "$fetch_error" != *"Could not resolve host:"* ]]; then
        printf '%s\n' "$fetch_error" >&2
        exit "$fetch_status"
    fi
    if (( attempt == 3 )); then
        printf '%s\n' "$fetch_error" >&2
        echo "DNS не смог определить адрес сервера Git. Загрузка прервана до установки. Повторите обновление после восстановления сети." >&2
        exit "$fetch_status"
    fi
    echo "Временная ошибка DNS. Повторяю загрузку $tag через $attempt с." >&2
    sleep "$attempt"
done
commit="$(git -C "$source_dir" rev-parse --verify 'FETCH_HEAD^{commit}')"
if [[ "$pending_tag" == "$tag" && "$pending_commit" != "$commit" ]]; then
    echo "Для незавершённого выпуска $tag на сервере изменился коммит. Обновление остановлено." >&2
    exit 1
fi
# Keep ignored local files when the release starts tracking their names.
git -C "$source_dir" checkout --quiet --no-overwrite-ignore --detach "$commit"
# Only the version of the top-level Lay package can authorize installation.
package="$(awk -F '"' '
    /^[[:space:]]*\[/ { pkg = ($0 ~ /^[[:space:]]*\[package\][[:space:]]*(#.*)?$/) }
    pkg && /^[[:space:]]*name[[:space:]]*=[[:space:]]*"/ { name=$2 }
    pkg && /^[[:space:]]*version[[:space:]]*=[[:space:]]*"/ { version=$2 }
    END { print name, version }
' "$source_dir/Cargo.toml")"
[[ "$package" == "lay $version" ]] || {
    echo "Версия исходников не совпадает со стабильным релизом." >&2; exit 1;
}
record_progress() {
    local tmp
    tmp="$(mktemp "$state_dir/.release-XXXXXXXX")"
    printf '%s\n' "$2" > "$tmp"
    mv -fT -- "$tmp" "$1"
}
# A desktop retry belongs to the original graphical endpoint, even if a
# different display for this user happens to run the next timer job.
kind=other
if is_plasma; then kind=kde
elif [[ "${desktop,,}" =~ (^|:)gnome(:|-|$) ]]; then kind=gnome
fi
x_display="${DISPLAY:-}"
bus="${DBUS_SESSION_BUS_ADDRESS:-}"
endpoint="$(printf '%s\0' "$kind" "${WAYLAND_DISPLAY:-${x_display%.0}}" "${bus%%,guid=*}" | sha256sum)"
target="$tag $commit ${endpoint%% *}"
if [[ "$resume" == "desktop $tag $commit "* || "$resume" == "refresh $tag $commit "* ]]; then
    if [[ "$resume" != "desktop $target" && "$resume" != "refresh $target" ]]; then
        echo "Завершите обновление в исходном графическом сеансе Lay." >&2
        exit 75
    fi
else
    record_progress "$pending" "install $tag $commit"
    (
        cd "$source_dir"
        bash ./install.sh --update
    )
fi
actual="$("$HOME/.local/bin/lay" --version)"
[[ "$actual" == "lay $version" ]] || {
    echo "Установленная версия не совпадает с релизом: $actual" >&2; exit 1;
}
if [[ "$resume" != "desktop $target" ]]; then
    record_progress "$pending" "refresh $target"
    # Respect a stop performed while a long build was running.
    systemctl --user try-restart lay-daemon
    record_progress "$pending" "desktop $target"
fi
if [[ "$kind" == kde ]]; then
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
        for key in DISPLAY WAYLAND_DISPLAY XAUTHORITY DBUS_SESSION_BUS_ADDRESS XDG_CURRENT_DESKTOP XDG_SESSION_TYPE LAY_CONFIG_PATH; do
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
elif [[ "$kind" == gnome ]]; then
    bash "$source_dir/scripts/check-gnome-extension-runtime.sh" --reload
fi
record_progress "$receipt" "$tag $commit"
rm -f -- "$pending"
echo "✓ установлен стабильный Lay $version"
echo "Активный IME продолжит текущую сессию ввода; глобальный IBus не перезапускался."
