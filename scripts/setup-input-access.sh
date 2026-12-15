#!/usr/bin/env bash
# Provision logind-managed access; never change user groups or device modes.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# Filesystem override for isolated installer tests, like uninstall.sh's root.
SYSTEM_ROOT="${LAY_INPUT_ACCESS_SYSTEM_ROOT:-}"
if [ -n "$SYSTEM_ROOT" ]; then
    if [[ "$SYSTEM_ROOT" != /* || "$SYSTEM_ROOT" == / || ! -d "$SYSTEM_ROOT" ]]; then
        echo "Некорректный LAY_INPUT_ACCESS_SYSTEM_ROOT" >&2
        exit 2
    fi
    SYSTEM_ROOT="$(realpath -e -- "$SYSTEM_ROOT")"
    if [[ "$SYSTEM_ROOT" -ef / ]]; then
        echo "Некорректный LAY_INPUT_ACCESS_SYSTEM_ROOT" >&2
        exit 2
    fi
    for subdir in etc/udev/rules.d etc/modules-load.d; do
        if [[ "$(realpath -m -- "$SYSTEM_ROOT/$subdir")" != "$SYSTEM_ROOT/"* ]]; then
            echo "Каталог правил вне тестового корня" >&2
            exit 2
        fi
    done
fi

valid_resource() {
    [[ -f "$1" && -s "$1" && -r "$1" && ! -L "$1" ]]
}

check_owned_file() {
    if ! valid_resource "$1"; then
        echo "Недоступен ресурс установки $1" >&2
        exit 1
    fi
    if [[ ! -L "$2" && ! -e "$2" ]]; then return 0; fi
    if ! valid_resource "$2" || ! cmp -s "$1" "$2"; then
        echo "⚠ сохраняю изменённый файл $2; установка прав остановлена" >&2
        exit 1
    fi
}
# Check both before changing either, including repeated installations.
check_owned_file "$ROOT/udev/70-lay-input.rules" \
    "$SYSTEM_ROOT/etc/udev/rules.d/70-lay-input.rules"
check_owned_file "$ROOT/systemd/lay-uinput.conf" \
    "$SYSTEM_ROOT/etc/modules-load.d/lay-uinput.conf"

rule="$SYSTEM_ROOT/etc/udev/rules.d/70-lay-input.rules"
created=0
if [[ ! -e "$rule" ]]; then created=1; fi
sudo install -D -m 0644 "$ROOT/udev/70-lay-input.rules" "$rule"
sudo install -D -m 0644 "$ROOT/systemd/lay-uinput.conf" \
    "$SYSTEM_ROOT/etc/modules-load.d/lay-uinput.conf" || {
    status=$?
    if [[ "$created" == 1 && -f "$rule" && ! -L "$rule" ]] && cmp -s "$ROOT/udev/70-lay-input.rules" "$rule"; then
        sudo rm -- "$rule" || echo "⚠ не удалось отменить установку $rule" >&2
    fi
    exit "$status"
}

legacy="$SYSTEM_ROOT/etc/udev/rules.d/99-lay-uinput.rules"
sample="$ROOT/udev/99-lay-uinput.legacy.rules"
if [ -e "$legacy" ]; then
    if valid_resource "$legacy" && valid_resource "$sample" && [[ ! "$sample" -ef "$legacy" ]] && cmp -s "$sample" "$legacy"; then
        sudo rm -- "$legacy"
    else
        echo "⚠ сохраняю изменённое правило $legacy" >&2
    fi
fi

echo "✓ правила uaccess установлены; состав групп пользователя не изменён"
# Apply both rules even if this kernel cannot load uinput; retain a nonzero
# activation result rather than aborting before evdev provisioning.
module_status=0
sudo modprobe uinput || module_status=$?
sudo udevadm control --reload-rules
sudo udevadm trigger --action=change --subsystem-match=input '--sysname-match=event*'
sudo udevadm trigger --action=change --subsystem-match=misc --sysname-match=uinput
sudo udevadm settle --timeout=10
if [ "$module_status" -ne 0 ]; then
    echo "⚠ правила сохранены, но загрузка uinput не удалась; активация не подтверждена" >&2
    exit "$module_status"
fi

device_node() {
    # Only disposable test roots use regular files in place of character devices.
    [[ -c "$1" || ( -n "$SYSTEM_ROOT" && -f "$1" ) ]]
}

readable_input=0
for node in "$SYSTEM_ROOT"/dev/input/event*; do
    if [[ "${node##*/}" =~ ^event[0-9]+$ && -r "$node" ]] && device_node "$node"; then
        readable_input=1
        break
    fi
done
if [ -w "$SYSTEM_ROOT/dev/uinput" ] && [ "$readable_input" = 1 ] && device_node "$SYSTEM_ROOT/dev/uinput"; then
    echo "✓ узел ввода и uinput доступны текущему процессу. Доступ Lay к клавиатуре проверяется отдельно."
else
    echo "⚠ правила применены; доступ зависит от активной локальной logind-сессии" >&2
fi
