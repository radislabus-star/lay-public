#!/bin/bash
# install.sh — собрать и установить lay + lay-daemon + GNOME extension
set -euo pipefail

DIR="$(cd "$(dirname "$0")" && pwd)"
cd "$DIR"
UPDATE_EXISTING=0

is_kde_session() {
    local desktop_hint="${XDG_CURRENT_DESKTOP:-${XDG_SESSION_DESKTOP:-${DESKTOP_SESSION:-}}}"
    if [[ -n "$desktop_hint" ]]; then
        [[ "${desktop_hint,,}" =~ (^|:)(kde|plasma(x11|wayland)?)(:|-|$) ]]
    else
        pgrep -u "$(id -u)" -x plasmashell >/dev/null 2>&1
    fi
}

is_kde_available() {
    is_kde_session || command -v plasmashell >/dev/null 2>&1 || [ -d /usr/share/plasma ]
}

# Desktop entries decode backslashes twice, first as key-file strings,
# then as quoted Exec arguments. Keep user paths out of shell and sed syntax.
render_desktop_entry() {
    python3 -c '
import os, stat, sys, tempfile
from pathlib import Path
dest = Path(sys.argv[1])
mode = 0o644
try:
    info = dest.lstat()
except FileNotFoundError:
    pass
else:
    if (not stat.S_ISREG(info.st_mode) or info.st_nlink != 1 or info.st_uid != os.getuid()):
        sys.exit(f"Небезопасный файл запуска, оставлен без изменений: {dest}")
    mode = stat.S_IMODE(info.st_mode) & 0o777
home = os.environ["HOME"]
if not home.startswith("/") or "\n" in home or "\r" in home:
    sys.exit("Invalid HOME for a desktop entry")
escaped = "".join("\\" + c if c in "\\\"`$" else c for c in home)
escaped = escaped.replace("\\", "\\\\").replace("%", "%%")
content = sys.stdin.read().replace("@HOME@", escaped)
with tempfile.NamedTemporaryFile(mode="w", dir=dest.parent, delete=False) as out:
    try:
        out.write(content)
        out.close()
        os.chmod(out.name, mode)
        os.replace(out.name, dest)
    finally:
        Path(out.name).unlink(missing_ok=True)
' "$1"
}

install_kde_autostart() {
    mkdir -p "$HOME/.config/autostart"
    # GIO checks the executable before expanding %% field codes, so keep
    # a path containing a literal percent in the argument position.
    render_desktop_entry "$HOME/.config/autostart/lay-kde-tray.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=Lay
Comment=RU/EN layout helper tray
Exec=/usr/bin/env "@HOME@/.local/bin/lay-kde-tray"
Icon=io.github.radislabus_star.LaySettings
Terminal=false
X-KDE-autostart-after=panel
X-KDE-autostart-phase=2
OnlyShowIn=KDE;
EOF
}

detect_package_manager() {
    if [ -n "${LAY_PACKAGE_MANAGER_OVERRIDE:-}" ]; then
        echo "$LAY_PACKAGE_MANAGER_OVERRIDE"
    elif command -v rpm-ostree >/dev/null 2>&1 && [ -d "${LAY_OSTREE_BOOTED_DIR:-/run/ostree-booted}" ]; then
        echo rpm-ostree
    elif command -v apt-get >/dev/null 2>&1; then
        echo apt
    elif command -v pacman >/dev/null 2>&1; then
        echo pacman
    elif command -v dnf >/dev/null 2>&1; then
        echo dnf
    elif command -v yum >/dev/null 2>&1; then
        echo yum
    else
        echo none
    fi
}

package_installed() {
    pm="$1"
    pkg="$2"
    case "$pm" in
        apt) dpkg -l "$pkg" 2>/dev/null | grep -q '^ii' ;;
        pacman) pacman -Qi "$pkg" >/dev/null 2>&1 ;;
        rpm-ostree|dnf|yum) rpm -q "$pkg" >/dev/null 2>&1 ;;
        *) return 1 ;;
    esac
}

install_packages() {
    pm="$1"
    shift
    case "$pm" in
        apt)
            sudo apt-get update
            sudo apt-get install -y "$@"
            ;;
        pacman)
            sudo pacman -Sy --needed --noconfirm "$@"
            ;;
        rpm-ostree)
            sudo rpm-ostree install --idempotent -y "$@"
            LAY_REBOOT_REQUIRED=1
            ;;
        dnf|yum)
            sudo "$pm" install -y "$@"
            ;;
        *)
            echo "Не найден поддерживаемый менеджер пакетов: apt, pacman, rpm-ostree, dnf или yum" >&2
            return 1
            ;;
    esac
}

base_packages_for_pm() {
    pm="$1"
    case "$pm" in
        apt) echo "curl ca-certificates jq libxcb1 libxcb-shape0 libxcb-xfixes0 wl-clipboard xclip ibus gir1.2-ibus-1.0 python3-gi gir1.2-gtk-3.0 pkexec polkitd x11-xkb-utils" ;;
        pacman) echo "curl ca-certificates jq libxcb wl-clipboard xclip ibus python-gobject gtk3 polkit xorg-xkbcomp" ;;
        rpm-ostree|dnf|yum) echo "curl ca-certificates jq libxcb wl-clipboard xclip ibus python3-gobject gtk3 polkit xkbcomp" ;;
        *) echo "" ;;
    esac
}

kde_layout_data_for_pm() {
    case "$1" in
        apt) echo "xkb-data" ;;
        pacman|rpm-ostree|dnf|yum) echo "xkeyboard-config" ;;
        *) echo "" ;;
    esac
}

kde_packages_for_pm() {
    pm="$1"
    case "$pm" in
        apt)
            kde_python_qt_package=python3-pyqt5
            if apt-cache show python3-pyqt6 >/dev/null 2>&1; then
                kde_python_qt_package=python3-pyqt6
            fi
            if apt-cache show qdbus-qt6 >/dev/null 2>&1; then
                echo "qdbus-qt6 $kde_python_qt_package libxcb-cursor0"
            elif apt-cache show qdbus6 >/dev/null 2>&1; then
                echo "qdbus6 $kde_python_qt_package libxcb-cursor0"
            else
                echo "qdbus $kde_python_qt_package libxcb-cursor0"
            fi
            ;;
        pacman) echo "qt6-tools python-pyqt6 xcb-util-cursor" ;;
        rpm-ostree|dnf|yum) echo "qt6-qttools python3-qt6 xcb-util-cursor" ;;
        *) echo "" ;;
    esac
}

if [ "${1:-}" = "--check-platform" ]; then
    pm="$(detect_package_manager)"
    echo "package_manager=$pm"
    echo "base_packages=$(base_packages_for_pm "$pm")"
    echo "kde_packages=$(kde_packages_for_pm "$pm")"
    echo "kde_layout_data=$(kde_layout_data_for_pm "$pm")"
    exit 0
elif [ "$#" = 1 ] && [ "$1" = "--update" ]; then
    UPDATE_EXISTING=1
elif [ "$#" -gt 0 ]; then
    echo "Использование: bash install.sh [--check-platform|--update]" >&2
    exit 2
fi

echo "=== проверка cargo ==="
if [ -f "$HOME/.cargo/env" ]; then
    . "$HOME/.cargo/env"
fi
if ! command -v cargo >/dev/null; then
    echo "rust не установлен. Поставь:" >&2
    echo "  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y" >&2
    exit 1
fi
minimum_rust="$(awk -F '"' '
    /^[[:space:]]*\[/ { pkg = ($0 ~ /^[[:space:]]*\[package\]/) }
    pkg && /^[[:space:]]*rust-version[[:space:]]*=/ { print $2 }
' Cargo.toml)"
if [[ ! "$minimum_rust" =~ ^[0-9]+\.[0-9]+(\.[0-9]+)?$ ]]; then
    echo "Не найдена минимальная версия Rust в Cargo.toml." >&2
    exit 1
fi
if ! rust="$(scripts/cargo-guard.sh --rustc-version)" ||
   [[ ! "$rust" =~ ^rustc[[:space:]]+([0-9]+\.[0-9]+\.[0-9]+)([-+[:space:]]|$) ]]; then
    echo "Не удалось проверить выбранный компилятор. Нужен Rust $minimum_rust или новее." >&2
    exit 1
fi
if ! printf '%s\n' "$minimum_rust" "${BASH_REMATCH[1]}" | LC_ALL=C sort -VC; then
    echo "Выбран $rust. Нужен Rust $minimum_rust или новее." >&2
    exit 1
fi
echo "✓ $rust"

if [ "$UPDATE_EXISTING" = 0 ]; then
echo ""
echo "=== доступ к устройствам ввода (udev/logind) ==="
bash "$DIR/scripts/setup-input-access.sh"

echo ""
echo "=== системные зависимости ==="
pm="$(detect_package_manager)"
if [ "$pm" = none ]; then
    echo "⚠ менеджер пакетов не найден; пропускаю автоустановку зависимостей"
    echo "  поддерживаются apt, pacman, rpm-ostree, dnf и yum"
else
    echo "✓ package manager: $pm"
fi
need_install=()
for pkg in $(base_packages_for_pm "$pm"); do
    if ! package_installed "$pm" "$pkg"; then
        need_install+=("$pkg")
    fi
done
if is_kde_available; then
    for pkg in $(kde_packages_for_pm "$pm"); do
        if ! package_installed "$pm" "$pkg"; then
            need_install+=("$pkg")
        fi
    done
fi
if is_kde_session; then
    layout_data="$(kde_layout_data_for_pm "$pm")"
    if [[ -n "$layout_data" ]] && ! package_installed "$pm" "$layout_data"; then
        need_install+=("$layout_data")
    fi
fi
if [ ${#need_install[@]} -gt 0 ]; then
    echo "ставим: ${need_install[*]}"
    LAY_REBOOT_REQUIRED=0
    install_packages "$pm" "${need_install[@]}"
    if [ "$LAY_REBOOT_REQUIRED" = "1" ]; then
        echo ""
        echo "✓ rpm-ostree зависимости добавлены в следующий deployment."
        echo "Перезагрузите Bazzite/Fedora Atomic и повторите установку lay."
        exit 0
    fi
else
    echo "✓ все пакеты уже стоят"
fi
fi

echo ""
echo "=== canonical L2 model ==="
resolution=()
repair_v90=false
if [[ "$UPDATE_EXISTING" == 1 ]]; then
    resolution+=(--plan-installed-v90)
fi
LAY_L2_PACKAGE_SOURCE="$(scripts/resolve-l2-package.sh "${resolution[@]}")" || {
    status=$?
    # 76 is the resolver's verified V13 with a repairable optional pair.
    [[ $status == 76 && $UPDATE_EXISTING == 1 && -f "$LAY_L2_PACKAGE_SOURCE" ]] || exit "$status"
    repair_v90=true
}
export LAY_L2_PACKAGE_SOURCE

mkdir -p "$HOME/.config/systemd/user"
cp "$DIR/systemd/lay-auto-update.service" "$HOME/.config/systemd/user/"
cp "$DIR/systemd/lay-auto-update.timer" "$HOME/.config/systemd/user/"
systemctl --user daemon-reload
# Preserve the user's choice. Only the menu's explicit action enables the timer.

echo ""
scripts/build-release-binaries.sh
echo "✓ lay:        $(ls -lh target/release/lay | awk '{print $5}')"
echo "✓ lay-daemon: $(ls -lh target/release/lay-daemon | awk '{print $5}')"

echo ""
echo "=== L2 transition phase package ==="
scripts/install-l2-transition-phase.sh
scripts/install-l2-lexical-phase.sh
scripts/install-l3-context-phase.sh

LAY_STATE_DIR="$HOME/.local/state/lay"
mkdir -p "$LAY_STATE_DIR"
LAY_NGRAM_INSTALL_LOG="$LAY_STATE_DIR/ngram-cache-install.log"
LAY_KDE_TRAY_LOG="$LAY_STATE_DIR/kde-tray.log"
if [ "$UPDATE_EXISTING" = 0 ]; then
echo ""
echo "=== legacy phrase memory (diagnostics only) ==="
target/release/lay-nanda-wave-eval --llmwave-pack-live
echo ""
echo "=== n-gram cache ==="
target/release/lay-ngram-corpus cache >"$LAY_NGRAM_INSTALL_LOG" 2>&1 || {
    cat "$LAY_NGRAM_INSTALL_LOG"
    echo "⚠ n-gram cache не собран; daemon соберёт fallback при первом вызове"
}
if [ -f "$HOME/.cache/lay/ngram_ru_v1.json" ]; then
    echo "✓ $(ls -lh "$HOME/.cache/lay/ngram_ru_v1.json" | awk '{print $9 ": " $5}')"
fi
fi

echo ""
echo "=== установка release в ~/.local/lib/lay/bin/ ==="
# Detect the login here too: an older updater may have launched this file.
install_session="$(bash "$DIR/update.sh" --install-session)"
if [[ -d "$HOME/.local/bin/lay-update" ]]; then
    echo "Не удалось обновить Lay. На месте команды lay-update находится каталог." >&2
    exit 1
fi
if [[ "$install_session" == xrdp ]]; then
    install_command=(/usr/bin/python3 -B "$DIR/scripts/compat/lay_xrdp_refresh.py" --install)
else
    install_command=(scripts/install-release-binaries.sh)
fi
if "$repair_v90"; then
    # XRDP must restore the model before restarting the old services.
    repair_args=(--repair-installed-v90)
    if [[ "$install_session" == xrdp ]]; then
        repair_args+=(--installer-rollback)
    fi
    scripts/resolve-l2-package.sh "${repair_args[@]}" "${install_command[@]}" >/dev/null
else
    "${install_command[@]}"
fi
ln -sf "$DIR/scripts/lay-runtime-control.sh" ~/.local/bin/lay-runtime-control
ln -sf "$DIR/scripts/lay-ime-client-setup.py" ~/.local/bin/lay-ime-setup
mkdir -p "$HOME/.local/lib/lay"
verify_dir="$HOME/.local/lib/lay/verify"
mkdir -p "$verify_dir/compat"
helpers=(lay_session.py lay-runtime-control.sh compat/lay_xrdp_refresh.py lay_update_runtime.py)
for helper in "${helpers[@]}"; do
    install -m 0644 "$DIR/scripts/$helper" "$verify_dir/$helper.tmp.$$"
    mv -fT "$verify_dir/$helper.tmp.$$" "$verify_dir/$helper"
    cmp -s "$DIR/scripts/$helper" "$verify_dir/$helper"
done
install -m 0755 "$DIR/update.sh" "$HOME/.local/lib/lay/.update.sh.tmp.$$"
mv -fT "$HOME/.local/lib/lay/.update.sh.tmp.$$" "$HOME/.local/lib/lay/update.sh"
ln -sfn "$HOME/.local/lib/lay/update.sh" "$HOME/.local/bin/lay-update"
[[ -L "$HOME/.local/bin/lay-update" && "$HOME/.local/bin/lay-update" -ef "$HOME/.local/lib/lay/update.sh" ]]
cmp -s "$DIR/update.sh" "$HOME/.local/bin/lay-update"
(
    cd "$HOME/.local/lib/lay"
    manifest="$(mktemp .helpers-XXXXXXXX)"
    trap 'rm -f -- "$manifest"' EXIT
    sha256sum -- "${helpers[@]/#/verify/}" update.sh > "$manifest"
    mv -fT -- "$manifest" .release-helpers-sha256
)
ln -sf "$DIR/scripts/lay-kde-tray.py" ~/.local/bin/lay-kde-tray
ln -sf "$DIR/scripts/lay-host-vm-guard.sh" ~/.local/bin/lay-host-vm-guard
rm -f ~/.local/bin/lay-nanda-train ~/.local/bin/lay-nanda-eval ~/.local/bin/lay-nanda-loop
echo "✓ lay        → ~/.local/bin/lay"
echo "✓ lay-daemon → ~/.local/bin/lay-daemon"
echo "✓ lay-nanda-wave-eval → ~/.local/bin/lay-nanda-wave-eval"
echo "✓ lay-test-input → ~/.local/bin/lay-test-input"
echo "✓ lay-ngram-corpus → ~/.local/bin/lay-ngram-corpus"
echo "✓ lay-memory-report → ~/.local/bin/lay-memory-report"
echo "✓ lay-kde-tray → ~/.local/bin/lay-kde-tray"
echo "✓ lay-ibus-engine → ~/.local/bin/lay-ibus-engine"
echo "✓ lay-runtime-control → ~/.local/bin/lay-runtime-control"
echo "✓ lay-host-vm-guard → ~/.local/bin/lay-host-vm-guard"

echo ""
echo "=== desktop entry для окна настроек ==="
mkdir -p "$HOME/.local/share/applications"
# Refresh existing user-owned metadata without enabling autostart, replacing
# a custom icon, or running the fresh-install IBus and system service steps.
python3 - "$DIR/extension/lay@radislabus-star.github.io/icons/lay.svg" "$UPDATE_EXISTING" <<'LAY_ARTWORK'
import os, re, stat, sys, tempfile
from pathlib import Path

home = Path.home()
icon = "io.github.radislabus_star.LaySettings"

def update(path, transform, create=False):
    mode = 0o644
    try:
        info = path.lstat()
    except FileNotFoundError:
        if not create:
            return
        path.parent.mkdir(parents=True, exist_ok=True)
        old = None
    else:
        if (not stat.S_ISREG(info.st_mode) or info.st_nlink != 1
                or info.st_uid != os.getuid() or info.st_size > 1024 * 1024):
            if create:
                sys.exit(f"Проверьте файл значка Lay: {path}")
            return
        mode = info.st_mode & 0o777
        old = path.read_bytes()
    new = transform(old)
    if new == old:
        return
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as out:
        try:
            out.write(new)
            out.close()
            os.chmod(out.name, mode)
            os.replace(out.name, path)
        finally:
            Path(out.name).unlink(missing_ok=True)

def tray(data):
    section = None
    lines = data.splitlines(keepends=True)
    for i, line in enumerate(lines):
        if line.startswith(b"["):
            section = line.rstrip()
        if section == b"[Desktop Entry]" and line.rstrip(b"\r\n") == b"Icon=input-keyboard":
            lines[i] = line.replace(b"input-keyboard", icon.encode())
    return b"".join(lines)

def component(data):
    if b"<name>org.freedesktop.IBus.Lay</name>" not in data:
        return data
    def engine(match):
        if re.search(rb"<name>lay-ime-(?:us|ru)</name>", match[0]):
            return match[0].replace(b"<icon>input-keyboard</icon>", f"<icon>{icon}</icon>".encode())
        return match[0]
    return re.sub(rb"<engine>.*?</engine>", engine, data, flags=re.S)

update(home / ".local/share/icons/hicolor/scalable/apps" / (icon + ".svg"),
       lambda _: Path(sys.argv[1]).read_bytes(), create=True)
if sys.argv[2] == "1":
    update(home / ".config/autostart/lay-kde-tray.desktop", tray)
    update(home / ".local/share/ibus/component/lay-ime.xml", component)
LAY_ARTWORK
render_desktop_entry "$HOME/.local/share/applications/io.github.radislabus_star.LaySettings.desktop" \
    < "$DIR/extension/lay-settings.desktop"
update-desktop-database "$HOME/.local/share/applications" >/dev/null 2>&1 || true
echo "✓ settings launcher: ~/.local/share/applications/io.github.radislabus_star.LaySettings.desktop"


echo "=== службы графической сессии Lay ==="
if [ "$UPDATE_EXISTING" = 1 ]; then
    bash "$DIR/scripts/install-session-services.sh" --update
else
    bash "$DIR/scripts/install-session-services.sh" --fresh
fi

if [ "$UPDATE_EXISTING" = 0 ]; then
echo ""
echo "=== подсказки Lay через IBus ==="
mkdir -p "$HOME/.local/share/ibus/component"
IBUS_COMPONENT_XML="$HOME/.local/share/ibus/component/lay-ime.xml"
"$HOME/.local/bin/lay-ibus-engine" --xml > "$IBUS_COMPONENT_XML"
rm -f "$HOME/.local/share/ibus/component/lay.xml"
if [ -d /usr/share/ibus/component ] && command -v sudo >/dev/null 2>&1; then
    sudo cp "$IBUS_COMPONENT_XML" /usr/share/ibus/component/lay-ime.xml 2>/dev/null || true
    sudo rm -f /usr/share/ibus/component/lay.xml 2>/dev/null || true
    sudo ibus write-cache --system 2>/dev/null || true
fi
ibus write-cache 2>/dev/null || true
echo "✓ IBus component установлен: ~/.local/share/ibus/component/lay-ime.xml"
echo "✓ старый IBus component lay.xml удалён"
echo "  Для подсказок и Tab используется IBus. Другие методы ввода Lay не заменяет."

echo ""
echo "=== systemd unit для lay-daemon ==="
mkdir -p ~/.config/systemd/user
cp "$DIR/systemd/lay-kde-tray.service" ~/.config/systemd/user/lay-kde-tray.service
cp "$DIR/systemd/lay-host-vm-guard.service" ~/.config/systemd/user/lay-host-vm-guard.service
systemctl --user daemon-reload
if [[ "$install_session" != xrdp ]]; then
    systemctl --user disable --now lay-ibus-engine.service >/dev/null 2>&1 || true
    echo "✓ старый lay-ibus-engine.service отключён; IME запускает IBus"
fi
echo "✓ lay-daemon.service установлен и включён"
echo "✓ lay-l3-online.service установлен и включён"
if is_kde_available; then
    if python3 "$DIR/scripts/compat/lay-kde-panel-focus.py"; then
        if is_kde_session; then
            dbus-send --session --type=method_call --dest=org.kde.KWin \
                /KWin org.kde.KWin.reconfigure >/dev/null 2>&1 || true
        fi
    else
        echo "Не удалось установить правило фокуса панели IBus для KDE" >&2
    fi
    install_kde_autostart
    systemctl --user disable lay-kde-tray.service >/dev/null 2>&1 || true
    if [[ "$install_session" == xrdp ]]; then
        bash "$DIR/update.sh" --install-xrdp-tray
    elif is_kde_session; then
        nohup "$HOME/.local/bin/lay-kde-tray" >>"$LAY_KDE_TRAY_LOG" 2>&1 &
    fi
    echo "✓ KDE tray autostart установлен: ~/.config/autostart/lay-kde-tray.desktop"
else
    systemctl --user disable lay-kde-tray.service >/dev/null 2>&1 || true
    rm -f "$HOME/.config/autostart/lay-kde-tray.desktop"
    echo "ℹ KDE tray установлен, но autostart отключён вне KDE"
fi
if systemctl --user is-enabled --quiet lay-host-vm-guard.service 2>/dev/null; then
    systemctl --user restart lay-host-vm-guard.service || true
    echo "✓ lay-host-vm-guard.service обновлён и перезапущен"
else
    echo "ℹ VM guard установлен, но не включён автоматически"
    echo "  для тестов VM: systemctl --user enable --now lay-host-vm-guard.service"
fi

fi
echo ""
echo "=== GNOME Shell extension ==="
UUID="lay@radislabus-star.github.io"
DST="$HOME/.local/share/gnome-shell/extensions/$UUID"
LAY_GJS_CACHE="$HOME/.cache/lay"
mkdir -p "$DST"
mkdir -p "$LAY_GJS_CACHE"
mkdir -p "$DST/icons"
cp "$DIR/extension/$UUID/icons/"*.svg "$DST/icons/"
cp "$DIR/extension/$UUID/stylesheet.css" "$DST/"
cp "$DIR/extension/$UUID/metadata.json" "$DST/"
cp "$DIR/extension/$UUID/"*.js "$DST/"
for js in "$DIR/extension/$UUID/"*.js; do
    name="$(basename "$js")"
    if [ "$name" != "extension.js" ] && [ "$name" != "lay-impl.js" ]; then
        cp "$js" "$LAY_GJS_CACHE/$name"
    fi
done
if [ "$UPDATE_EXISTING" = 0 ]; then
    gnome-extensions enable "$UUID" 2>/dev/null || true
fi
echo "✓ extension установлен: $DST"

echo ""
if is_kde_session; then
    echo "=== проверка раскладок KDE ==="
    if ! /usr/bin/python3 "$DIR/scripts/compat/lay_kde_layouts.py"; then
        echo "Не удалось подтвердить обе раскладки RU/EN. Трей Lay повторит проверку в сеансе Plasma." >&2
    fi
fi
echo "=== подключение терминала к IME ==="
if ! python3 "$DIR/scripts/lay-ime-client-setup.py"; then
    echo "Подключение приложений требует настройки: Lay → Диагностика → Настроить подсказки…"
fi
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "${XDG_DATA_HOME:-$HOME/.local/share}/applications" >/dev/null 2>&1 || true
fi
if command -v kbuildsycoca5 >/dev/null 2>&1; then
    kbuildsycoca5 --noincremental >/dev/null 2>&1 || true
fi

if [ "$UPDATE_EXISTING" = 1 ]; then
    # Older launchers only restart the daemon. Enforce the runtime contract
    # here too when the caller does not own the new refresh phase.
    release_version="$(awk -F '"' '/^version = "/ {print $2; exit}' "$DIR/Cargo.toml")"
    action=files
    if [[ "$install_session" != xrdp && "${LAY_UPDATER_REFRESH:-}" != verified-v1 ]]; then
        action=repair
    fi
    /usr/bin/python3 -B "$verify_dir/lay_update_runtime.py" "$action" "$release_version"
    echo "✓ файлы Lay обновлены; настройка устройств и IBus сохранена"
    exit 0
fi
echo ""
echo "=== быстрый тест CLI ==="
~/.local/bin/lay "Ye djn ghbvth"
~/.local/bin/lay "руддщ цщкдв"

echo ""
echo "╔══════════════════════════════════════════╗"
echo "║  Установка завершена!                    ║"
echo "║                                          ║"
echo "║  Перелогинься в desktop-сессию чтобы:    ║"
echo "║  • GNOME/KDE tray загрузился             ║"
echo "║  • lay-daemon запустился автоматически   ║"
echo "║                                          ║"
echo "║  Двойной Shift = конвертировать слово    ║"
echo "║                                          ║"
echo "║  Обновление:                             ║"
echo "║  cd ~/projects/lay && bash update.sh     ║"
echo "║  Удаление: bash uninstall.sh --purge     ║"
echo "╚══════════════════════════════════════════╝"
