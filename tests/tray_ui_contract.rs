use std::path::Path;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");
const EXTENSION: &str = "extension/lay@radislabus-star.github.io";

#[test]
fn fragment_layout_toggle_uses_existing_config_and_restart_owners_in_both_desktops() {
    let key = "fragment_layout_autoflip";
    let gnome = read_extension("lay-impl.js");
    let kde = read("scripts/lay-kde-tray.py");
    assert!(gnome.contains(
        "_quickSwitchItem('Автопереворот по фрагментам', 'fragment_layout_autoflip', true)"
    ));
    assert!(kde.contains(
        "_add_switch(\"Автопереворот по фрагментам\", \"fragment_layout_autoflip\", cfg)"
    ));
    assert!(read_extension("tray_support.js").contains("fragment_layout_autoflip: false"));
    assert!(read_extension("settings_view.js").contains(key));
    assert!(kde.contains("\"fragment_layout_autoflip\": False"));
}

#[test]
fn gnome_tray_is_a_compact_daily_surface() {
    let tray = read_extension("lay-impl.js");
    for label in [
        "Раскладка: --",
        "Lay включён",
        "Режим ввода:",
        "Помощь при наборе",
        "Автозамена",
        "Настройки голосового ввода…",
        "Настройки",
        "Проверить обновления",
        "Диагностика",
        "Открыть журнал",
    ] {
        assert!(tray.contains(label), "missing daily tray action: {label}");
    }
    assert!(read_extension("recent_actions_menu.js").contains("Последние действия"));

    for stale in [
        "Перезапустить службы",
        "Журнал отладки действий",
        "NANDA ячейки",
        "Автокоррекция NANDA",
        "О Lay",
    ] {
        assert!(!tray.contains(stale), "stale tray action remains: {stale}");
    }
}

#[test]
fn tray_actions_have_real_runtime_owners() {
    let tray = read_extension("lay-impl.js");
    for owner in [
        "activateLayoutId(target)",
        "startDaemon();",
        "stopDaemon();",
        "saveSettingsChanges({text_backend: id, nanda_precognition: id !== 'uinput'});",
        "applyInputChannel(id);",
        "saveSettingsChanges({[key]: state});",
        "restartDaemon();",
        "openDictationSettings(",
        "openPreferences()",
        "openUpdateCheck(",
        "openDiagnosticsLog()",
        "createRecentActionsMenu(this)",
    ] {
        assert!(tray.contains(owner), "tray action has no owner: {owner}");
    }
}

#[test]
fn the_standalone_dictation_editor_has_a_cli_entrypoint_only() {
    for tray in [
        read_extension("lay-impl.js"),
        read("scripts/lay-kde-tray.py"),
        read_extension("tray_support.js"),
    ] {
        assert!(!tray.contains("Диктовка…"));
        assert!(!tray.contains("--dictate"));
    }
    let cli = read("src/voice.rs");
    assert!(cli.contains("if self.dictate {"));
    assert!(cli.contains("dictation.js"));
    let gnome = read_extension("lay-impl.js");
    assert!(gnome.contains("new voiceModule.VoiceIndicator("));
    assert!(read_extension("voice_indicator.js").contains("ControlVoiceV1"));
}

#[test]
fn both_trays_use_the_installed_updater_and_daily_group_order() {
    let tray = read_extension("lay-impl.js");
    let kde = read("scripts/lay-kde-tray.py");
    for source in [&tray, &kde] {
        assert!(source.contains("Проверить обновления"));
        let labels = [
            "Lay включён",
            "Режим ввода:",
            "Помощь при наборе",
            "Автозамена",
            "Настройки",
            "Проверить обновления",
            "Диагностика",
        ];
        // The GNOME build method delegates row construction; check its calls below.
        if std::ptr::eq(source, &kde) {
            let mut offset = source.find("def _build_menu").unwrap();
            for label in labels {
                offset += source[offset..].find(label).unwrap();
            }
        }
    }
    let build = nearby(&tray, "    _buildMenu() {", 1800);
    let mut offset = 0;
    for call in [
        "this._enabledSwitchItem()",
        "this._layoutSwitchItem()",
        "this._inputModeMenu()",
        "Помощь при наборе",
        "Автозамена",
        "this._dictationSettingsItem()",
        "this._preferencesItem()",
        "this._updateItem()",
        "this._diagnosticsMenu()",
        "this.menu.addMenuItem(this._recentActionsMenu())",
    ] {
        offset += build[offset..].find(call).unwrap();
    }
    assert_eq!(tray.matches("this._recentActionsMenu()").count(), 1);
    assert!(read_extension("tray_support.js").contains("/.local/bin/lay-update"));
    assert!(kde.contains(".local/bin/lay-update"));
    assert!(read("install.sh")
        .contains("ln -sfn \"$HOME/.local/lib/lay/update.sh\" \"$HOME/.local/bin/lay-update\""));
    assert!(tray.contains("Автообновление"));
    assert!(tray.contains("autoUpdateControl(action,"));
    assert!(kde.contains("Автообновление"));
    assert!(
        kde.contains("auto_update_control(\"--auto-enable\" if enabled else \"--auto-disable\")")
    );
    assert!(read("uninstall.sh").contains("/.local/bin/lay-update"));
}

#[test]
fn one_shared_settings_view_owns_both_entrypoints() {
    let standalone = read_extension("settings.js");
    let preferences = read_extension("prefs.js");
    let shared = read_extension("settings_view.js");

    for entrypoint in [&standalone, &preferences] {
        assert!(entrypoint.contains("from './settings_view.js'"));
        assert!(entrypoint.contains("createSettingsPage()"));
        assert!(!entrypoint.contains("saveConfig("));
        assert!(!entrypoint.contains("Adw.SwitchRow"));
    }
    assert!(shared.contains("export function createSettingsPage()"));
    assert!(shared.contains("export class LaySettingsView"));
}

#[test]
fn retired_prediction_share_has_no_settings_binding() {
    for file in ["settings_view.js", "tray_support.js"] {
        let source = read_extension(file);
        for retired in [
            "Прогноз L2.2",
            "ime_l22_share_percent",
            "PREDICTION_SHARE_OPTIONS",
            "_predictionShareRow",
        ] {
            assert!(!source.contains(retired), "{file} still exposes {retired}");
        }
    }
}

#[test]
fn settings_expose_only_user_owned_controls() {
    let settings = read_extension("settings_view.js");
    for label in [
        "Режим ввода",
        "Помощь при наборе",
        "Автозамена",
        "Осторожность",
        "Следовать языку исправления",
        "Запоминать ручные правки",
        "Вид подсказки",
        "Исправить последнее слово",
        "Отдельные клавиши RU / EN",
        "Среда переключения раскладки",
        "Подробный журнал действий",
        "Состояние служб",
        "Журнал Lay",
    ] {
        assert!(
            settings.contains(label),
            "missing accepted setting: {label}"
        );
    }

    let (_, style) = settings.split_once("    _buildHintStyleGroup() {").unwrap();
    let (style, _) = style.split_once("    _buildShortcutsGroup() {").unwrap();
    for mode in [
        "['brackets', 'В скобках'",
        "['contrast', 'Выделение'",
        "['custom', 'Свой стиль'",
    ] {
        assert!(style.contains(mode), "missing hint style: {mode}");
    }
    let (preview, actions) = style.split_once("    const confirmLoad = async").unwrap();
    assert!(preview.contains("word.set_markup(hintPreviewMarkup(style))"));
    assert!(
        !preview.contains("saveHintAppearance(") && !preview.contains("refreshHintAppearance(")
    );
    assert!(!style.contains("saveSettingsChanges(") && !style.contains("restartDaemon("));
    let save = "saveHintAppearance(style)";
    let load_saved = "confirmLoad(saved.digest)";
    assert_eq!(actions.matches(save).count(), 1);
    assert_eq!(actions.matches(load_saved).count(), 1);
    assert_eq!(
        actions.matches("refreshHintAppearance(requested)").count(),
        1
    );
    assert!(actions.find(save).unwrap() < actions.find(load_saved).unwrap());

    let support = read_extension("tray_support.js");
    let (_, support) = support
        .split_once("export function saveHintAppearance(style) {")
        .unwrap();
    let (save, support) = support
        .split_once("export function refreshHintAppearance(digest) {")
        .unwrap();
    assert_eq!(save.matches("writeConfig(merged, etag)").count(), 1);
    let (load, _) = support
        .split_once("export function loadRecentActions")
        .unwrap();
    assert_eq!(load.matches("Gio.DBus.session.call(").count(), 1);
    assert!(
        load.contains("RefreshHintAppearanceV1")
            && load.contains("Gio.DBusCallFlags.NO_AUTO_START")
    );
    assert!(load.contains("new GLib.Variant('(s)', [digest])"));

    for stale in [
        "Показывать хвост в скобках",
        "Вес L2 кандидатов",
        "Вес L3 фразы",
        "NANDA ячейки",
        "Тап",
        "Окно Shift",
        "Multi-tap максимум",
        "Несколько нажатий триггера",
        "Исправлять перед Enter",
        "Раскладка по окну",
        "Автокоррекция NANDA",
    ] {
        assert!(
            !settings.contains(stale),
            "internal setting remains visible: {stale}"
        );
    }
}

#[test]
fn model_authority_knobs_stay_out_of_user_ui() {
    let settings = read_extension("settings_view.js");
    let tray = read_extension("lay-impl.js");
    let kde = read("scripts/lay-kde-tray.py");
    for source in [&settings, &tray, &kde] {
        for key in [
            "nanda_l2_weight_percent",
            "nanda_l3_weight_percent",
            "nanda_autocorrect",
            "llmwave_shadow",
            "llmwave_apply",
            "nanda_l2_phase_shadow",
            "nanda_l2_phase_apply",
            "nanda_l3_phase_shadow",
        ] {
            assert!(
                !source.contains(key),
                "model authority leaked into UI: {key}"
            );
        }
    }
}

#[test]
fn config_writer_preserves_unexposed_runtime_keys() {
    let support = read_extension("tray_support.js");
    let save = nearby(&support, "export function saveConfig(cfg) {", 600);
    assert!(save.contains("{...readConfigObject(), ...cfg}"));
    assert!(save.contains("JSON.stringify(merged"));
    assert!(!save.contains("Object.keys(DEFAULTS)"));
}

#[test]
fn input_mode_has_one_channel_contract_everywhere() {
    let tray = read_extension("lay-impl.js");
    let settings = read_extension("settings_view.js");
    let kde = read("scripts/lay-kde-tray.py");

    let mode = nearby(&tray, "_setInputMode(id) {", 470);
    let save = mode
        .find("saveSettingsChanges({text_backend: id, nanda_precognition: id !== 'uinput'});")
        .expect("persist both channel keys in one settings update");
    let apply = mode
        .find("applyInputChannel(id);")
        .expect("apply saved channel");
    assert!(save < apply);
    assert!(mode[save..apply].contains("this._restoreAfterSaveError(e);\n            return;"));
    assert!(mode[save..apply].contains("this._cfg = loadConfig();"));
    assert!(!mode.contains("saveConfig(this._cfg)"));
    assert!(settings.contains("this.cfg.nanda_precognition = id === 'ime';"));
    assert!(settings.contains("applyInputChannel(channel);"));
    assert!(kde.contains("cfg[\"nanda_precognition\"] = value == \"ime\""));
    assert!(kde.contains("runtime_control(\"channel\", value)"));

    for source in [&tray, &settings, &kde] {
        assert!(!source.contains("IME, эксперимент"));
        assert!(!source.contains("(\"auto\", \"Авто\")"));
    }
}

#[test]
fn diagnostics_are_observational_and_enablement_has_one_explicit_owner() {
    let tray = read_extension("lay-impl.js");
    let settings = read_extension("settings_view.js");
    let kde = read("scripts/lay-kde-tray.py");
    for source in [&tray, &settings, &kde] {
        assert!(source.contains("Открыть журнал") || source.contains("Журнал Lay"));
        assert!(!source.contains("Перезапустить службы"));
        assert!(!source.contains("Демон включён"));
    }
    for source in [&tray, &settings] {
        assert!(!source.contains("Перезапустить демон"));
    }
    // Explicit KDE daemon controls live outside observational diagnostics.
    // Decision: 2026-10-20-kde-explicit-daemon-controls.json.
    let diagnostic_start = kde.find("diagnostics = self.menu.addMenu").unwrap();
    let diagnostic_end = kde[diagnostic_start..]
        .find("self._refresh_status()")
        .unwrap();
    let diagnostics = &kde[diagnostic_start..diagnostic_start + diagnostic_end];
    for mutation in ["Перезапустить демон", "runtime_control(", "_control_daemon"]
    {
        assert!(!diagnostics.contains(mutation));
    }
    assert!(kde.find("self.menu.addMenu(\"Демон Lay\")").unwrap() < diagnostic_start);
    assert!(kde.contains("runtime_control(f\"daemon-{operation}\")"));
    assert_eq!(
        tray.lines()
            .filter(|line| line.trim() == "startDaemon();")
            .count(),
        1
    );
    assert_eq!(
        tray.lines()
            .filter(|line| line.trim() == "stopDaemon();")
            .count(),
        1
    );
    assert!(kde.contains("runtime_control(\"start\" if enabled else \"stop\")"));
}

#[test]
fn input_source_observation_cannot_reactivate_disabled_lay() {
    let tray = read_extension("lay-impl.js");
    let source_change = nearby(&tray, "current-source-changed", 320);
    assert!(source_change.contains("this._refreshLayout()"));
    assert!(!source_change.contains("syncIbusEngineForCurrentLayout()"));
    assert!(!source_change.contains("startDaemon()"));

    let enabled = nearby(&tray, "_enabledSwitchItem() {", 750);
    assert!(enabled.contains("startDaemon();"));
    assert!(enabled.contains("stopDaemon();"));
    assert!(enabled.contains("this._scheduleStatusRefreshes();"));
    assert!(!enabled.contains("this._daemonActive ="));
    assert!(!enabled.contains("syncIbusEngineForCurrentLayout();"));

    let observed = nearby(&tray, "_applyDaemonStatus(active) {", 1600);
    let known = observed
        .split_once("return;")
        .expect("unknown exits first")
        .1;
    assert!(known.contains("this._setDaemonStatus(active);"));
    assert!(known.contains("this._daemonActive = active;"));
    assert!(known.contains("this._showEnabledSwitch(active);"));
    let status_handler = observed.split_once("\n    _showEnabledSwitch(").unwrap().0;
    for command in [
        "syncIbusEngine",
        "applyInputChannel",
        "startDaemon",
        "stopDaemon",
        "Subprocess",
    ] {
        assert!(
            !status_handler.contains(command),
            "{command} in status handler"
        );
    }
}

#[test]
fn stale_service_status_cannot_override_a_new_enablement_choice() {
    let tray = read_extension("lay-impl.js");
    let enabled = nearby(&tray, "_enabledSwitchItem() {", 800);
    assert!(enabled.contains("this._statusGeneration ="));

    let refresh = nearby(&tray, "_refreshStatus() {", 850);
    assert!(refresh.contains("const generation ="));
    assert!(refresh.contains("generation !== this._statusGeneration"));
    assert!(refresh.contains("return;"));
}

#[test]
fn debug_journal_switch_keeps_trace_flags_together() {
    let settings = read_extension("settings_view.js");
    let debug = nearby(&settings, "_debugLogRow() {", 650);
    assert!(debug.contains("debug_action_log"));
    assert!(debug.contains("nanda_trace"));
    assert!(debug.contains("nanda_trace_text"));
    assert!(!debug.contains("nanda_precognition"));
}

#[test]
fn duplicate_force_layout_hotkeys_are_normalized_before_save() {
    let support = read_extension("tray_support.js");
    assert!(support.contains("cfg.force_en_key === cfg.force_ru_key"));
    assert!(support.contains("cfg.force_en_key ="));
}

#[test]
fn opening_tray_refreshes_config_and_visible_state() {
    let tray = read_extension("lay-impl.js");
    let open = nearby(&tray, "open-state-changed", 430);
    assert!(open.contains("loadConfig()"));
    assert!(open.contains("_refreshSelections()"));
    assert!(open.contains("_refreshStatus()"));

    let refresh = nearby(&tray, "_refreshSelections() {", 760);
    assert!(refresh.contains("_inputModeItem.label.text"));
    assert!(refresh.contains("setOrnament"));
    assert!(refresh.contains("setToggleState"));
}

#[test]
fn runtime_restart_preserves_visible_layout_and_global_ibus() {
    let runtime = read("scripts/lay-runtime-control.sh");
    assert!(runtime.contains("hydrate_desktop_env"));

    let sync = nearby(&runtime, "sync_ibus_engine() {", 900);
    assert!(sync.contains("ibus engine \"$layout\" >/dev/null 2>&1 || true"));
    assert!(sync.contains("if [ \"$engine\" = \"$layout\" ]"));

    let select_ime = nearby(&runtime, "select_lay_ime() {", 1200);
    let activate = select_ime
        .find("activate_gnome_layout \"$layout\"")
        .expect("GNOME layout activation");
    let settle = select_ime
        .find("for attempt in 1 2 3 4 5")
        .expect("GNOME/IBus settle loop");
    let fallback_sync = select_ime
        .rfind("sync_ibus_engine \"$layout\"")
        .expect("direct IBus fallback");
    assert!(
        activate < settle,
        "GNOME must own the initial engine transition"
    );
    assert!(
        settle < fallback_sync,
        "direct IBus setter may run only after GNOME settle attempts"
    );

    let start = nearby(&runtime, "start_ime() {", 1900);
    assert!(start.contains("preferred_lay_ime"));
    assert!(start.contains("source_already_lay"));
    assert!(start.contains("xkb_fallback_for_lay_ime"));
    assert!(start.contains("sync_ibus_engine \"$safe_xkb\" || return 1"));
    assert!(start.contains("wait_lay_ibus_engine_stopped || return 1"));
    assert!(start.contains("select_lay_ime \"$preferred\""));
    assert!(start.contains("select_lay_ime \"$fallback\""));

    let xkb = start
        .find("sync_ibus_engine \"$safe_xkb\" || return 1")
        .expect("same-language XKB fallback");
    let stop = start
        .find("stop_lay_ibus_engine || return 1")
        .expect("session-scoped engine stop");
    let shutdown = nearby(&runtime, "stop_lay_ibus_engine() {", 600);
    let session = shutdown
        .find("session_lay_ibus_engines list")
        .expect("identify the requesting session's engines");
    let main_pid = shutdown
        .find("user_systemctl show --property=MainPID")
        .expect("identify the service process");
    let matched = shutdown
        .find("grep -Fxq \"$service_pid\" <<< \"$engines\"; then")
        .expect("check service membership in this session");
    let service_stop = shutdown
        .find("user_systemctl stop lay-ibus-engine.service || return 1")
        .expect("engine service stop");
    let process_stop = shutdown
        .find("session_lay_ibus_engines stop")
        .expect("stop remaining engines in this session");
    assert!(session < main_pid && main_pid < matched);
    assert!(matched < service_stop && service_stop < process_stop);
    let wait = start
        .find("wait_lay_ibus_engine_stopped || return 1")
        .expect("managed engine exit wait");
    let hot_restart = start
        .find("sync_ibus_engine \"$preferred\" || return 1")
        .expect("hot restart IBus reselection");
    let select = start
        .find("select_lay_ime \"$preferred\"")
        .expect("Lay IME source activation");
    assert!(
        xkb < stop,
        "XKB fallback must settle before stopping Lay IME"
    );
    assert!(stop < wait, "old Lay IME must be stopped before waiting");
    assert!(
        wait < hot_restart && hot_restart < select,
        "hot restart must restore IBus directly before any GNOME source activation"
    );

    assert!(!runtime.contains("ibus restart"));
}

#[test]
fn changing_input_mode_cannot_reenable_a_disabled_runtime() {
    let runtime = read("scripts/lay-runtime-control.sh");
    let manager = nearby(&runtime, "user_systemctl() {", 450);
    assert!(manager.contains("DBUS_SESSION_BUS_ADDRESS=\"$manager_bus\" systemctl --user \"$@\""));
    let probe = nearby(&runtime, "daemon_active_for_channel() {", 450);
    assert!(probe.contains("user_systemctl is-active --quiet lay-daemon.service"));
    assert!(probe.contains("(( rc == 3 )) && confirmed_inactive lay-daemon.service"));
    assert!(probe.contains("return 75"));
    let inactive = nearby(&runtime, "confirmed_inactive() {", 200);
    assert!(inactive.contains("user_systemctl show --property=ActiveState --value \"$1\""));
    assert!(inactive.contains("[[ $state == inactive ]]"));

    for (marker, action) in [
        ("channel)", "apply_channel"),
        ("restart)", "user_systemctl restart lay-daemon.service"),
    ] {
        let clause = nearby(&runtime, marker, 330);
        let branch = clause.split_once(";;").expect("complete case").0;
        let (yes, no) = branch.split_once("else").expect("inactive branch");
        assert!(yes.contains("if daemon_active_for_channel; then"));
        assert!(yes.contains(action));
        assert!(no.contains("[[ $? == 1 ]] || exit 75\n            stop_ime"));
        assert!(!no.contains("apply_channel"));
        assert!(!no.contains("user_systemctl restart"));
    }
}

#[test]
fn kde_tray_has_a_real_ru_en_layout_action() {
    let kde = read("scripts/lay-kde-tray.py");
    assert!(kde.contains("Переключить раскладку RU / EN"));
    assert!(kde.contains("def switch_kde_layout()"));
    assert!(kde.contains("/Layouts\", \"getLayout"));
    assert!(kde.contains("/Layouts\", \"setLayout"));
}

#[test]
fn settings_desktop_entry_and_tray_use_the_same_standalone_entrypoint() {
    let desktop = read("extension/lay-settings.desktop");
    let support = read_extension("tray_support.js");
    assert!(desktop.contains("settings.js"));
    assert!(support.contains("settings.js"));
    assert!(Path::new(ROOT)
        .join("extension/lay@radislabus-star.github.io/settings_view.js")
        .is_file());
}

fn read_extension(file: &str) -> String {
    read(&format!("{EXTENSION}/{file}"))
}

fn read(file: &str) -> String {
    std::fs::read_to_string(Path::new(ROOT).join(file)).expect("project source")
}

fn nearby(source: &str, marker: &str, chars: usize) -> String {
    let start = source
        .find(marker)
        .unwrap_or_else(|| panic!("missing marker {marker}"));
    source[start..].chars().take(chars).collect()
}
