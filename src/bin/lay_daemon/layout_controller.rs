use lay::desktop::{is_ru_layout_id, LayoutBackend};
use lay::text_backend::ImeReplaceRequest;
use lay::text_edit::{AuthorizedEdit, BackendDispatchReceipt, TextEditBackend, VisibleTailSource};
use std::time::Duration;

use super::{active_layout_backend, active_text_backend, layout_kde, layout_niri, layout_x11, log};

#[path = "layout_controller/backend_hint.rs"]
mod backend_hint;
#[path = "layout_controller/fragment_word_mode.rs"]
mod fragment_word_mode;
#[path = "layout_controller/gnome_dbus.rs"]
mod gnome_dbus;
#[path = "layout_controller/ibus_bridge.rs"]
mod ibus_bridge;
#[path = "layout_controller/ime_bridge.rs"]
mod ime_bridge;
#[path = "layout_controller/ime_manual_toggle.rs"]
mod ime_manual_toggle;
#[path = "kde/layout_handoff.rs"]
mod kde_exact;
#[path = "layout_controller/reconcile.rs"]
mod reconcile;
#[path = "layout_controller/verify.rs"]
mod verify;

const LAYOUT_SWITCH_SETTLE_MS: u64 = 12;
const MANUAL_REPLAY_READY_SETTLE_MS: u64 = 8;
const TRIGGER_RELEASE_SETTLE_MS: u64 = 80;

pub(super) use ime_bridge::{
    await_same_gesture_exact_receipt, call_voice_gesture, voice_gesture_connection,
    ImeCommittedTailReplay, ImeDelegatedTailLease,
};
pub(super) use verify::verify_current_layout;

pub(super) enum ExactReplayLayoutHandoff {
    Gnome { initial_layout_is_ru: bool },
    Kde(kde_exact::Handoff),
    FragmentWordMode(fragment_word_mode::Handoff),
}

pub(super) fn prepare_kde_layout_once_for_manual_replay(
    target_is_ru: bool,
    window: &str,
) -> Result<ExactReplayLayoutHandoff, String> {
    kde_exact::prepare(target_is_ru, window).map(ExactReplayLayoutHandoff::Kde)
}

impl ExactReplayLayoutHandoff {
    pub(super) fn restore_initial_best_effort(&self, label: &str) {
        let result = match self {
            Self::Gnome {
                initial_layout_is_ru,
            } => activate_gnome_layout_once(*initial_layout_is_ru),
            Self::Kde(handoff) => handoff.restore_once(),
            Self::FragmentWordMode(handoff) => handoff.restore_once(),
        };
        if let Err(error) = result {
            log(&format!(
                "warning: {label} one-shot layout restore failed: {error}"
            ));
        }
    }
}

pub(super) fn capture_ime_delegated_tail_lease(
    expected_suffix: &str,
    backspaces: u32,
) -> Result<ImeDelegatedTailLease, String> {
    ime_bridge::capture_delegated_tail_lease(expected_suffix, backspaces)
}

pub(super) fn capture_ime_committed_tail_replay() -> Result<ImeCommittedTailReplay, String> {
    ime_bridge::capture_committed_tail_replay()
}

pub(super) fn activate_fragment_word_mode_for_exact_replay(
    lease: &ImeDelegatedTailLease,
    target_is_ru: bool,
    window: &str,
) -> Result<ExactReplayLayoutHandoff, String> {
    fragment_word_mode::activate(lease, target_is_ru, window)
        .map(ExactReplayLayoutHandoff::FragmentWordMode)
}

/// An issued edit keeps its engine path throughout settlement. A queued
/// gesture has no issued path yet and must use the ordinary limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum IssuedTail<'a> {
    Direct(&'a str),
    RemoteBatch(&'a str),
}

pub(super) fn wait_for_ime_committed_tail_settlement(
    expected_tail: &str,
    expected_layout_is_ru: bool,
    lease: &ImeDelegatedTailLease,
    target: Option<IssuedTail<'_>>,
    input_processed: impl FnMut() -> Result<bool, String>,
    verify_focus: impl FnMut() -> Result<(), String>,
    readback_matches: impl Fn(&str, &str) -> bool,
) -> Result<(), String> {
    ime_bridge::wait_for_committed_tail_settlement(
        expected_tail,
        expected_layout_is_ru,
        lease,
        target,
        input_processed,
        verify_focus,
        readback_matches,
    )
}

pub(super) fn read_current_layout_is_ru() -> Result<bool, String> {
    match active_layout_backend() {
        LayoutBackend::Gnome => read_current_layout_gnome_is_ru(),
        LayoutBackend::Kde => layout_kde::read_current_layout_is_ru(),
        LayoutBackend::Niri => layout_niri::read_current_layout_is_ru(),
        LayoutBackend::X11 => layout_x11::read_current_layout_is_ru(),
    }
}

pub(super) use gnome_dbus::call_alt_shift_context as gnome_alt_shift_context;

fn read_current_layout_gnome_is_ru() -> Result<bool, String> {
    gnome_dbus::call_current_input_mode()
        .map(|id| is_ru_layout_id(&id))
        .or_else(|_| read_current_ibus_layout_is_ru())
}

fn read_current_gnome_shell_layout_is_ru() -> Result<bool, String> {
    gnome_dbus::call_current_layout().map(|id| is_ru_layout_id(&id))
}

fn read_current_ibus_layout_is_ru() -> Result<bool, String> {
    ibus_bridge::read_current_layout_is_ru()
}

pub(super) fn activate_target_layout_once_for_exact_replay(
    initial_layout_is_ru: bool,
    target_layout_is_ru: bool,
    focused_window: &str,
) -> Result<ExactReplayLayoutHandoff, String> {
    if !active_text_backend().should_try_ime() {
        return Err("exact IME tail replay requires the IBus text backend".to_string());
    }
    if initial_layout_is_ru == target_layout_is_ru {
        return Err("exact IME tail replay target must invert the observed layout".to_string());
    }
    match active_layout_backend() {
        LayoutBackend::Kde => {
            return kde_exact::activate(initial_layout_is_ru, target_layout_is_ru, focused_window)
                .map(ExactReplayLayoutHandoff::Kde);
        }
        LayoutBackend::Gnome => {}
        _ => return Err("exact IME tail replay requires a supported layout backend".to_string()),
    }
    let (initial_layout_id, initial_ibus_engine) = target_layout(initial_layout_is_ru);
    verify_gnome_layout_stack_once(initial_layout_id, initial_ibus_engine)
        .map_err(|error| format!("initial exact replay layout mismatch: {error}"))?;
    if let Err(error) = activate_gnome_layout_once(target_layout_is_ru) {
        let restore = activate_gnome_layout_once(initial_layout_is_ru)
            .err()
            .map(|restore_error| format!("; initial layout restore failed: {restore_error}"))
            .unwrap_or_default();
        return Err(format!("{error}{restore}"));
    }
    Ok(ExactReplayLayoutHandoff::Gnome {
        initial_layout_is_ru,
    })
}

pub(super) fn activate_gnome_layout_once(target_layout_is_ru: bool) -> Result<(), String> {
    let (layout_id, ibus_engine) = target_layout(target_layout_is_ru);
    match gnome_dbus::call_activate_layout_once(layout_id) {
        Ok(true) => {}
        Ok(false) => return Err("ActivateLayout returned false".to_string()),
        Err(error) => return Err(format!("ActivateLayout failed: {error}")),
    }
    verify_gnome_layout_stack_once(layout_id, ibus_engine)
}

fn verify_gnome_layout_stack_once(layout_id: &str, ibus_engine: &str) -> Result<(), String> {
    let observed_layout = gnome_dbus::call_current_layout_once()
        .map_err(|error| format!("GNOME layout readback failed: {error}"))?;
    if !exact_gnome_layout_id_matches(&observed_layout, layout_id, ibus_engine) {
        return Err(format!(
            "GNOME layout readback mismatch: expected={layout_id}|{ibus_engine} actual={observed_layout}"
        ));
    }
    ibus_bridge::verify_engine_once(ibus_engine)
}

fn exact_gnome_layout_id_matches(observed: &str, layout_id: &str, ibus_engine: &str) -> bool {
    observed == layout_id || observed == ibus_engine
}

pub(super) fn call_ping() -> Result<String, String> {
    gnome_dbus::call_ping()
}

pub(super) fn call_focused_window_info() -> Result<String, String> {
    if active_layout_backend() != LayoutBackend::Gnome {
        return Err("FocusedWindowInfo is available only through the GNOME backend".to_string());
    }
    gnome_dbus::call_focused_window_info()
}

pub(super) fn call_focused_window_info_once() -> Result<String, String> {
    if active_layout_backend() != LayoutBackend::Gnome {
        return Err("exact focused-window identity requires GNOME".to_string());
    }
    gnome_dbus::call_focused_window_info_once()
}

fn switch_to_layout(layout_id: &str, ibus_engine: &str, target_is_ru: bool) -> Result<(), String> {
    match active_layout_backend() {
        LayoutBackend::Gnome => switch_to_gnome_layout(layout_id, ibus_engine, target_is_ru),
        LayoutBackend::Kde => layout_kde::switch_to_layout(layout_id, target_is_ru),
        LayoutBackend::Niri => layout_niri::switch_to_layout(layout_id, target_is_ru),
        LayoutBackend::X11 => layout_x11::switch_to_layout(layout_id, target_is_ru),
    }
}

fn switch_to_gnome_layout(
    layout_id: &str,
    ibus_engine: &str,
    target_is_ru: bool,
) -> Result<(), String> {
    let activate_error = match gnome_dbus::call_activate_layout(layout_id) {
        Ok(true) => None,
        Ok(false) => Some("ActivateLayout returned false".to_string()),
        Err(error) => Some(error),
    };

    if activate_error.is_none() {
        reconcile_ime_engine_after_gnome_switch(target_is_ru, ibus_engine);
        return Ok(());
    }

    let ibus_error = ibus_bridge::ensure_engine(ibus_engine, target_is_ru).err();
    if verify::verify_gnome_shell_layout(target_is_ru) {
        if let Some(error) = ibus_error {
            log(&format!(
                "⚠ SetGlobalEngine refresh failed, GNOME Shell layout verified: {error}"
            ));
        }
        return Ok(());
    }

    if verify::verify_gnome_layout_stack(target_is_ru) {
        if let Some(error) = activate_error {
            log(&format!(
                "⚠ ActivateLayout failed, ibus layout verified: {error}"
            ));
        }
        return Ok(());
    }

    Err(match (activate_error, ibus_error) {
        (Some(activate), Some(ibus)) => {
            format!("ActivateLayout failed: {activate}; SetGlobalEngine failed: {ibus}; layout verify failed")
        }
        (Some(activate), None) => {
            format!("ActivateLayout failed: {activate}; layout verify failed")
        }
        (None, Some(ibus)) => format!("SetGlobalEngine failed: {ibus}; layout verify failed"),
        (None, None) => "layout verify failed".to_string(),
    })
}

fn reconcile_ime_engine_after_gnome_switch(target_is_ru: bool, ibus_engine: &str) {
    reconcile::submit(target_is_ru, ibus_engine);
}

pub(super) fn switch_to_target_layout(target_is_ru: bool) -> Result<&'static str, String> {
    let (layout_id, ibus_engine) = target_layout(target_is_ru);
    if active_layout_backend() != LayoutBackend::Gnome
        && read_current_layout_is_ru().is_ok_and(|current| current == target_is_ru)
    {
        return Ok(layout_id);
    }
    switch_to_layout(layout_id, ibus_engine, target_is_ru).map(|()| {
        settle_after_layout_switch();
        layout_id
    })
}

pub(super) fn verify_target_layout_ready_for_replay(target_is_ru: bool) -> Result<(), String> {
    if active_layout_backend() == LayoutBackend::Gnome {
        let (_, ibus_engine) = target_layout(target_is_ru);
        if active_text_backend().should_try_ime() {
            ibus_bridge::ensure_engine(ibus_engine, target_is_ru)
                .map_err(|error| format!("target IBus engine is not ready: {error}"))?;
        }
        if !verify::verify_gnome_layout_stack(target_is_ru) {
            return Err("target GNOME and IBus layout stack is not ready".to_string());
        }
    } else if !verify::verify_current_layout(target_is_ru) {
        return Err("target layout is not ready".to_string());
    }

    // Engine identity can be visible before the focused context consumes it.
    std::thread::sleep(Duration::from_millis(MANUAL_REPLAY_READY_SETTLE_MS));
    Ok(())
}

pub(super) fn sync_ime_engine_to_current_layout(current_is_ru: bool) {
    if !active_text_backend().should_try_ime() || active_layout_backend() != LayoutBackend::Gnome {
        return;
    }
    // A Lay source may publish a different internal RU/EN mode via InputMode.
    // Reconcile the selected IBus engine with the selected GNOME source ID,
    // never with the internal mode; switching engines would erase its preedit.
    let source_is_ru = read_current_gnome_shell_layout_is_ru().unwrap_or(current_is_ru);
    let (_, ibus_engine) = target_layout(source_is_ru);
    if let Err(error) = ibus_bridge::ensure_engine(ibus_engine, source_is_ru) {
        log(&format!(
            "⚠ IME engine sync failed for {ibus_engine}: {error}"
        ));
    }
}

pub(super) fn target_layout(target_is_ru: bool) -> (&'static str, &'static str) {
    if target_is_ru {
        (
            "ru",
            if active_text_backend().should_try_ime() {
                ime_target_engine(true)
            } else {
                "xkb:ru::rus"
            },
        )
    } else {
        (
            "us",
            if active_text_backend().should_try_ime() {
                ime_target_engine(false)
            } else {
                "xkb:us::eng"
            },
        )
    }
}

fn ime_target_engine(is_ru: bool) -> &'static str {
    if is_ru {
        "lay-ime-ru"
    } else {
        "lay-ime-us"
    }
}

fn settle_after_layout_switch() {
    std::thread::sleep(Duration::from_millis(LAYOUT_SWITCH_SETTLE_MS));
}

pub(super) fn settle_after_physical_trigger_release() {
    std::thread::sleep(Duration::from_millis(TRIGGER_RELEASE_SETTLE_MS));
}

pub(super) fn call_replace_text(
    authorized: AuthorizedEdit,
    layout_id: &str,
) -> Result<bool, String> {
    if authorized.backend() != TextEditBackend::Daemon {
        return Err(format!(
            "GNOME ReplaceText requires a daemon AuthorizedEdit, got {}",
            authorized.backend().as_str()
        ));
    }
    if active_layout_backend() != LayoutBackend::Gnome {
        return Err("ReplaceText is available only through the GNOME backend".to_string());
    }
    let action = authorized.action();
    let plan = action
        .plan()
        .ok_or_else(|| "authorized edit has no replacement plan".to_string())?;
    gnome_dbus::call_replace_text(
        plan.move_left,
        plan.backspaces,
        &plan.insert,
        plan.move_right,
        layout_id,
    )
}

pub(super) fn should_try_ime_text_backend() -> bool {
    ime_bridge::should_try_text_backend()
}

pub(super) fn try_ime_replace_tail(
    authorized: AuthorizedEdit,
    kind: &str,
) -> BackendDispatchReceipt {
    let backend = TextEditBackend::Ime;
    if authorized.backend() != TextEditBackend::Ime {
        return BackendDispatchReceipt::rejected(backend, "authorized_backend_mismatch");
    }
    match ime_bridge::input_state() {
        Ok(state) if VisibleTailSource::from_bridge_state(&state).is_some() => {}
        Ok(_) => {
            return BackendDispatchReceipt::not_dispatched(backend, "no_focused_ime");
        }
        Err(error) => {
            log(&format!(
                "⚠ IME preflight unavailable before dispatch: {error}; daemon backend may be selected"
            ));
            return BackendDispatchReceipt::not_dispatched(backend, "ime_preflight_unavailable");
        }
    }
    let action = authorized.action();
    let request = ImeReplaceRequest::committed_tail(action.from_text(), action.to_text());
    match ime_bridge::can_replace_committed_tail(request.backspaces) {
        Ok(true) => {}
        Ok(false) => {
            log("  IME committed-tail capability unavailable; edit was not dispatched");
            return BackendDispatchReceipt::not_dispatched(
                backend,
                "ime_replace_capability_unavailable",
            );
        }
        Err(error) => {
            log(&format!(
                "⚠ IME capability preflight unavailable before dispatch: {error}; daemon backend may be selected"
            ));
            return BackendDispatchReceipt::not_dispatched(
                backend,
                "ime_capability_preflight_unavailable",
            );
        }
    }
    match ime_bridge::try_replace_tail(action.from_text(), action.to_text(), kind) {
        Ok(true) => BackendDispatchReceipt::dispatched(backend),
        Ok(false) => BackendDispatchReceipt::rejected(backend, "ime_visible_state_rejected"),
        Err(error) => BackendDispatchReceipt::indeterminate(backend, error),
    }
}

pub(super) fn call_ime_ping() -> Result<String, String> {
    ime_bridge::call_ping()
}

pub(super) fn focused_ime_engine_handles_typing() -> bool {
    if !active_text_backend().should_try_ime() {
        return false;
    }
    match ime_bridge::input_state() {
        Ok(state) => state.starts_with("active:"),
        Err(_) => ime_bridge::owns_active_text().unwrap_or(false),
    }
}

pub(super) fn suppress_next_ime_autocorrect() {
    let _ = suppress_next_ime_autocorrect_checked();
}

pub(super) fn suppress_next_ime_autocorrect_checked() -> Result<(), String> {
    dispatch_ime_autocorrect_suppression_with(
        active_text_backend().should_try_ime(),
        ImeAutocorrectSuppressionRequest::LegacyV1,
        |request| match request {
            ImeAutocorrectSuppressionRequest::LegacyV1 => ime_bridge::suppress_next_autocorrect(),
            ImeAutocorrectSuppressionRequest::ExactV2 { .. } => {
                unreachable!("legacy suppression selected an exact request")
            }
        },
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ImeAutocorrectSuppressionRequest<'a> {
    LegacyV1,
    ExactV2 {
        expected_suffix: &'a str,
        expected_epoch: u64,
        expected_path: &'a str,
        expected_layout_is_ru: bool,
    },
}

fn dispatch_ime_autocorrect_suppression_with(
    ime_backend_enabled: bool,
    request: ImeAutocorrectSuppressionRequest<'_>,
    rpc: impl FnOnce(ImeAutocorrectSuppressionRequest<'_>) -> Result<bool, String>,
) -> Result<(), String> {
    let exact = matches!(&request, ImeAutocorrectSuppressionRequest::ExactV2 { .. });
    if !ime_backend_enabled {
        return Err(if exact {
            "exact IME replay suppression requires the IBus text backend".to_string()
        } else {
            "IME autocorrect suppression requires the IBus text backend".to_string()
        });
    }
    match rpc(request)? {
        true => Ok(()),
        false => Err(if exact {
            "focused IME rejected exact autocorrect suppression".to_string()
        } else {
            "focused IME rejected autocorrect suppression".to_string()
        }),
    }
}

pub(super) fn suppress_next_ime_autocorrect_for_exact_replay(
    expected_suffix: &str,
    expected_epoch: u64,
    expected_path: &str,
    expected_layout_is_ru: bool,
) -> Result<(), String> {
    dispatch_ime_autocorrect_suppression_with(
        active_text_backend().should_try_ime(),
        ImeAutocorrectSuppressionRequest::ExactV2 {
            expected_suffix,
            expected_epoch,
            expected_path,
            expected_layout_is_ru,
        },
        |request| match request {
            ImeAutocorrectSuppressionRequest::ExactV2 {
                expected_suffix,
                expected_epoch,
                expected_path,
                expected_layout_is_ru,
            } => ime_bridge::suppress_next_autocorrect_v2(
                expected_suffix,
                expected_epoch,
                expected_path,
                expected_layout_is_ru,
            ),
            ImeAutocorrectSuppressionRequest::LegacyV1 => {
                unreachable!("exact suppression selected a legacy request")
            }
        },
    )
}

pub(super) fn cancel_exact_ime_manual_toggle_handoff_v2(
    expected_epoch: u64,
    expected_path: &str,
) -> Result<(), String> {
    match ime_bridge::cancel_exact_manual_toggle_handoff_v2(expected_epoch, expected_path)? {
        true => Ok(()),
        false => Err("focused IME rejected exact handoff cancellation".to_string()),
    }
}

pub(super) fn native_ime_replay_processed(
    expected_epoch: u64,
    expected_path: &str,
    expected_layout_is_ru: bool,
) -> Result<bool, String> {
    ime_bridge::native_replay_processed(expected_epoch, expected_path, expected_layout_is_ru)
}

pub(super) fn cancel_exact_ime_autocorrect_suppression(
    expected_epoch: u64,
    expected_path: &str,
) -> Result<(), String> {
    match ime_bridge::cancel_exact_manual_toggle_suppression_v2(expected_epoch, expected_path)? {
        true => Ok(()),
        false => Err("focused IME rejected exact suppression cancellation".to_string()),
    }
}

pub(super) fn try_ime_manual_toggle() -> Result<lay::manual_toggle::ImeManualToggleOutcome, String>
{
    ime_manual_toggle::try_manual_toggle(active_text_backend().should_try_ime())
}

#[cfg(test)]
mod td120_suppression_backend_tests {
    use super::{dispatch_ime_autocorrect_suppression_with, ImeAutocorrectSuppressionRequest};
    use std::cell::Cell;

    #[test]
    fn td120_v1_suppression_backend_gate_counts_only_actual_rpc_selection() {
        let calls = Cell::new(0usize);
        let disabled = dispatch_ime_autocorrect_suppression_with(
            false,
            ImeAutocorrectSuppressionRequest::LegacyV1,
            |_| {
                calls.set(calls.get() + 1);
                Ok(true)
            },
        );
        assert!(disabled.is_err());
        assert_eq!(calls.get(), 0, "non-IBus path must issue zero V1 RPCs");

        let enabled = dispatch_ime_autocorrect_suppression_with(
            true,
            ImeAutocorrectSuppressionRequest::LegacyV1,
            |request| {
                assert_eq!(request, ImeAutocorrectSuppressionRequest::LegacyV1);
                calls.set(calls.get() + 1);
                Ok(true)
            },
        );
        assert!(enabled.is_ok());
        assert_eq!(calls.get(), 1, "IBus path must issue exactly one V1 RPC");
    }

    #[test]
    fn td120_exact_delegation_selects_one_v2_rpc_and_zero_v1_rpcs() {
        let v1_calls = Cell::new(0usize);
        let v2_calls = Cell::new(0usize);
        let exact = ImeAutocorrectSuppressionRequest::ExactV2 {
            expected_suffix: "ghbdtn",
            expected_epoch: 17,
            expected_path: "/td120/exact",
            expected_layout_is_ru: true,
        };
        let selected = dispatch_ime_autocorrect_suppression_with(true, exact, |request| {
            match request {
                ImeAutocorrectSuppressionRequest::LegacyV1 => v1_calls.set(v1_calls.get() + 1),
                ImeAutocorrectSuppressionRequest::ExactV2 {
                    expected_suffix,
                    expected_epoch,
                    expected_path,
                    expected_layout_is_ru,
                } => {
                    v2_calls.set(v2_calls.get() + 1);
                    assert_eq!(expected_suffix, "ghbdtn");
                    assert_eq!(expected_epoch, 17);
                    assert_eq!(expected_path, "/td120/exact");
                    assert!(expected_layout_is_ru);
                }
            }
            Ok(true)
        });
        assert!(selected.is_ok());
        assert_eq!(v2_calls.get(), 1);
        assert_eq!(v1_calls.get(), 0);

        let disabled = dispatch_ime_autocorrect_suppression_with(false, exact, |request| {
            match request {
                ImeAutocorrectSuppressionRequest::LegacyV1 => v1_calls.set(v1_calls.get() + 1),
                ImeAutocorrectSuppressionRequest::ExactV2 { .. } => {
                    v2_calls.set(v2_calls.get() + 1)
                }
            }
            Ok(true)
        });
        assert!(disabled.is_err());
        assert_eq!(v2_calls.get(), 1, "disabled exact route must issue no RPC");
    }
}

pub(super) fn detect_auto_layout_backend_hint() -> Option<LayoutBackend> {
    backend_hint::detect_auto_layout_backend_hint()
}

#[cfg(test)]
#[path = "layout_controller/tests.rs"]
mod tests;
