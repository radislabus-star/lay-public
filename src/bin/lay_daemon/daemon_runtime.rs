use crate::native_input::{Device, VirtualDevice};
use evdev::{EventType, InputEvent, KeyCode};
use lay::config::LayConfig;
use lay::keyboard::is_typing_key;
use std::os::fd::AsRawFd;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use super::boundary_runtime::{
    cancel_backspace_pending_assist_before_deferred_poll, handle_hard_boundary_if_needed,
    handle_space_press, try_handle_deferred_typing_assist, try_handle_enter_autocorrect,
    try_handle_space_release, DeferredTypingAssistContext, EnterAutocorrectContext,
    HardBoundaryContext, SpacePressContext, SpaceReleaseContext,
};
use super::buffer_filter_runtime::BufferFilterContext;
use super::daemon_state::DaemonLoopState;
use super::manual_trigger_runtime::{
    fire_expired_pending_multi_tap, handle_manual_trigger_event, ManualTriggerEventContext,
    PendingMultiTapTimeoutContext,
};
use super::text_context_runtime::should_advance_text_context;
use super::trigger_dispatch::{is_single_trigger_id, trigger_key_from_config};
use super::typing_key_runtime::{handle_typing_key_press, TypingKeyContext};
use super::voice_gesture::{VoiceGestureDispatch, VoiceGestureInput, VoicePeer};
use super::{
    active_enter_autocorrect_from_env, active_layout_backend, idle_wait_timeout, log,
    should_skip_buffer_input, switch_to_target_layout, wait_for_keyboard_event_or_timeout,
    AltShiftChord, DShiftState, DaemonTextContextObserver, DaemonTextObservation,
    ForceLayoutHotkeyContext, ShiftState, ENTER_AUTOCORRECT_EXPERIMENT_ENV, SHUTDOWN_REQUESTED,
};

#[path = "daemon_runtime/focus.rs"]
mod focus;
pub(super) use focus::listen_pointer;
use focus::{sync_field_context_epoch, update_focus_state, update_focus_state_for_key_batch};

pub(super) fn listen_keyboard(
    device_path: std::path::PathBuf,
    mut device: Device,
    virtual_kbd: Arc<Mutex<Option<VirtualDevice>>>,
    field_context_epoch: Arc<AtomicU64>,
    verbose: bool,
    cfg: LayConfig,
    voice_gestures: Option<(VoiceGestureDispatch, Arc<VoicePeer>)>,
) -> std::io::Result<()> {
    device.set_nonblocking(true)?;
    let device_fd = device.as_raw_fd();
    log(&format!(
        "► слушаю: {device_path:?} имя={:?}",
        device.name().unwrap_or("?")
    ));
    let enter_autocorrect_active = active_enter_autocorrect_from_env(
        cfg.enter_autocorrect,
        std::env::var(ENTER_AUTOCORRECT_EXPERIMENT_ENV)
            .ok()
            .as_deref(),
    );
    log(&format!(
        "► config: mode={} backend={} replace_words={} auto_replace={} typing_assist={} enter_autocorrect={} auto_switch_layout={} trigger={} force_layout={} ru_key={} en_key={} multi_tap={} max_taps={} tap={}ms window={}ms debounce={}ms",
        cfg.mode,
        active_layout_backend().label(),
        cfg.replace_words,
        cfg.auto_replace,
        cfg.typing_assist,
        enter_autocorrect_active,
        cfg.auto_switch_layout,
        cfg.trigger,
        cfg.force_layout_hotkeys,
        cfg.force_ru_key,
        cfg.force_en_key,
        cfg.multi_tap_scope,
        cfg.active_multi_tap_max_taps(),
        cfg.tap_max_ms,
        cfg.shift_window_ms,
        cfg.debounce_ms
    ));

    let trigger_key = trigger_key_from_config(&cfg.trigger);
    let is_caps_trigger = cfg.trigger == "caps-lock";
    let is_single_trigger = is_single_trigger_id(&cfg.trigger);
    let mut state = DaemonLoopState::new(&cfg, is_caps_trigger, is_single_trigger);
    let voice_dispatch = voice_gestures.as_ref().map(|(dispatch, _)| dispatch);
    let mut voice_gesture = voice_gestures.as_ref().and_then(|(dispatch, peer)| {
        VoiceGestureInput::new(
            dispatch.clone(),
            Arc::clone(peer),
            &device,
            trigger_key,
            &state.force_layout_hotkeys,
        )
    });

    while !SHUTDOWN_REQUESTED.load(Ordering::Acquire) {
        sync_field_context_epoch(&field_context_epoch, &mut state);
        if let Some(voice) = &mut voice_gesture {
            voice.begin_read();
            voice.sync_scope();
        }
        let fetched_events = {
            device
                .fetch_events()
                .map(|events| events.collect::<Vec<_>>())
        };
        let events: Vec<InputEvent> = match fetched_events {
            Ok(events) => {
                if let Some(voice) = &mut voice_gesture {
                    // A successful evdev read can also contain a dropped or
                    // incomplete report hidden by the synchronized iterator.
                    voice.note_activity();
                }
                events
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                if let Some(voice) = &mut voice_gesture {
                    // The queue is drained. A focus query does not read it.
                    voice.settle_peer(&device);
                }
                update_focus_state(&mut state, field_context_epoch.as_ref(), voice_dispatch);
                if state.focus_ignored {
                    if let Some(voice) = &mut voice_gesture {
                        voice.reset(&device);
                    }
                    wait_for_keyboard_event_or_timeout(
                        device_fd,
                        idle_wait_timeout(
                            state.pending_multi_tap.as_ref(),
                            state.last_focus_ignore_poll,
                            state.shift_window,
                        ),
                    )?;
                    continue;
                }
                let pending_assist = state.pending_typing_assist_after_space.is_some();
                if pending_assist {
                    if let Some(voice) = &voice_gesture {
                        voice.begin_read();
                    }
                }
                if poll_deferred_typing_assist(
                    &mut state,
                    &mut device,
                    &virtual_kbd,
                    field_context_epoch.as_ref(),
                ) {
                    if let Some(voice) = &mut voice_gesture {
                        voice.note_activity();
                    }
                    continue;
                }
                if state.multi_tap_scope
                    && state
                        .pending_multi_tap
                        .is_some_and(|pending| pending.last_release.elapsed() >= state.shift_window)
                {
                    if let Some(voice) = &mut voice_gesture {
                        voice.begin_read();
                        voice.note_activity();
                    }
                    let text_context = state.daemon_text_context();
                    let text_observer = DaemonTextContextObserver::new(
                        state.focused_window_identity.as_deref(),
                        field_context_epoch.as_ref(),
                    );
                    fire_expired_pending_multi_tap(PendingMultiTapTimeoutContext {
                        trigger_key,
                        buffer: &mut state.buffer,
                        device: &mut device,
                        virtual_kbd: &virtual_kbd,
                        executing: &mut state.executing,
                        current_layout_is_ru: &mut state.current_layout_is_ru,
                        last_layout_poll: &mut state.last_layout_poll,
                        suppress_next_typing_assist_after_manual_replay: &mut state
                            .suppress_next_typing_assist_after_manual_replay,
                        pending_typing_assist_after_space: &mut state
                            .pending_typing_assist_after_space,
                        shift_state: &mut state.shift_state,
                        dshift_state: &mut state.dshift_state,
                        pending_multi_tap: &mut state.pending_multi_tap,
                        last_double_at: &mut state.last_double_at,
                        clear_on_next_typing: &mut state.clear_on_next_typing,
                        shift_window: state.shift_window,
                        events_since_word_start: state.events_since_word_start,
                        text_observation: DaemonTextObservation::new(text_context, text_observer),
                    });
                } else if pending_assist {
                    if let Some(voice) = &mut voice_gesture {
                        voice.settle_peer(&device);
                    }
                }
                wait_for_keyboard_event_or_timeout(
                    device_fd,
                    idle_wait_timeout(
                        state.pending_multi_tap.as_ref(),
                        state.last_focus_ignore_poll,
                        state.shift_window,
                    )
                    .min(
                        if state.pending_typing_assist_after_space.is_some() {
                            std::time::Duration::from_millis(2)
                        } else {
                            std::time::Duration::MAX
                        },
                    ),
                )?;
                continue;
            }
            Err(e) => return Err(e),
        };

        update_focus_state_for_key_batch(
            &events,
            &mut state,
            field_context_epoch.as_ref(),
            voice_dispatch,
        );
        sync_field_context_epoch(&field_context_epoch, &mut state);
        if state.focus_ignored {
            if let Some(voice) = &mut voice_gesture {
                voice.reset(&device);
            }
            state.shift_state = ShiftState::default();
            state.alt_shift_layout_before = None;
            state.dshift_state = DShiftState::Idle;
            state.pending_multi_tap = None;
            state.pending_typing_assist_after_space.take();
            continue;
        }

        let poll_from = first_safe_boundary_poll(&events, matches!(&device, Device::Evdev(_)));
        for (event_idx, event) in events.iter().enumerate() {
            device.set_batch_pending(event_idx + 1 < events.len());
            if event.event_type() != EventType::KEY {
                if let Some(voice) = &mut voice_gesture {
                    voice.observe(event, &device, &state.shift_state);
                }
                continue;
            }

            let code = event.code();
            let value = event.value();
            let key = KeyCode::new(code);

            // Modifier state must be current before a queued Backspace can
            // cancel deferred typing assist ahead of the pre-event poll.
            state.shift_state.update(key, value);

            // ─── флаг выполнения: пока идёт замена — все события в игнор ───
            // Clutter virtual device (TypeText fallback) создаёт evdev-устройство
            // которое мы тоже слушаем → feedback loop: TypeText-события попадают
            // обратно в буфер. Блокируем ВСЕ ключи пока state.executing=true.
            // modifier state обновляем всё равно — чтобы не рассинхронизироваться.
            if state.executing {
                if let Some(voice) = &mut voice_gesture {
                    voice.reset(&device);
                }
                continue;
            }

            if let Some(voice) = &mut voice_gesture {
                voice.observe(event, &device, &state.shift_state);
            }

            if key != trigger_key {
                cancel_backspace_pending_assist_before_deferred_poll(
                    key,
                    value,
                    &mut state.pending_typing_assist_after_space,
                );
            }

            // On a busy queue the first safe release can apply a ready
            // decision. The next idle iteration also polls as before.
            if event_idx >= poll_from {
                poll_deferred_typing_assist(
                    &mut state,
                    &mut device,
                    &virtual_kbd,
                    field_context_epoch.as_ref(),
                );
            }

            // ─── modifier tracking ────────────────────────────
            if handle_alt_shift_layout_switch(key, value, &mut state) {
                continue;
            }
            if should_advance_text_context(key, value, &state.shift_state) {
                if let Some(voice) = voice_dispatch {
                    voice.invalidate_field();
                }
                let epoch = field_context_epoch.fetch_add(1, Ordering::AcqRel) + 1;
                if state.switch_field_context_epoch(epoch) && verbose {
                    log("► text context changed: switched field buffer");
                }
            }
            if state.force_layout_hotkeys.handle_event(
                key,
                value,
                ForceLayoutHotkeyContext {
                    buffer: &mut state.buffer,
                    virtual_kbd: &virtual_kbd,
                    executing: &mut state.executing,
                    current_layout_is_ru: &mut state.current_layout_is_ru,
                    last_layout_poll: &mut state.last_layout_poll,
                    shift_state: &mut state.shift_state,
                    dshift_state: &mut state.dshift_state,
                    pending_multi_tap: &mut state.pending_multi_tap,
                    single_pressed_at: &mut state.single_pressed_at,
                    last_double_at: &mut state.last_double_at,
                    clear_on_next_typing: &mut state.clear_on_next_typing,
                    shift_tap_max: state.shift_tap_max,
                    debounce_window: state.debounce_window,
                },
            ) {
                continue;
            }

            let text_context = state.daemon_text_context();
            let text_observer = DaemonTextContextObserver::new(
                state.focused_window_identity.as_deref(),
                field_context_epoch.as_ref(),
            );
            if handle_manual_trigger_event(ManualTriggerEventContext {
                key,
                code,
                value,
                verbose,
                trigger_key,
                is_caps_trigger,
                is_single_trigger,
                shift_tap_max: state.shift_tap_max,
                shift_window: state.shift_window,
                debounce_window: state.debounce_window,
                multi_tap_scope: state.multi_tap_scope,
                multi_tap_max_taps: state.multi_tap_max_taps,
                events_since_word_start: state.events_since_word_start,
                buffer: &mut state.buffer,
                device: &mut device,
                virtual_kbd: &virtual_kbd,
                executing: &mut state.executing,
                current_layout_is_ru: &mut state.current_layout_is_ru,
                last_layout_poll: &mut state.last_layout_poll,
                suppress_next_typing_assist_after_manual_replay: &mut state
                    .suppress_next_typing_assist_after_manual_replay,
                pending_typing_assist_after_space: &mut state.pending_typing_assist_after_space,
                shift_state: &mut state.shift_state,
                dshift_state: &mut state.dshift_state,
                pending_multi_tap: &mut state.pending_multi_tap,
                last_double_at: &mut state.last_double_at,
                clear_on_next_typing: &mut state.clear_on_next_typing,
                single_pressed_at: &mut state.single_pressed_at,
                single_other_key: &mut state.single_other_key,
                text_observation: DaemonTextObservation::new(text_context, text_observer),
            }) {
                continue;
            }

            if try_handle_space_release(
                key,
                value,
                SpaceReleaseContext {
                    events: &events,
                    event_idx,
                    buffer: &mut state.buffer,
                    pending_typing_assist_after_space: &mut state.pending_typing_assist_after_space,
                    shift_state: &state.shift_state,
                    verbose,
                },
            ) {
                continue;
            }

            // release не интересен — пропускаем
            if value == 0 {
                continue;
            }

            if should_skip_buffer_input(BufferFilterContext {
                key,
                code,
                shift_state: &state.shift_state,
                buffer: &mut state.buffer,
                pending_typing_assist_after_space: &mut state.pending_typing_assist_after_space,
                events_since_word_start: &mut state.events_since_word_start,
                clear_on_next_typing: &mut state.clear_on_next_typing,
                verbose,
            }) {
                continue;
            }

            // ─── пробел: переносим current → prev (только на press) ──
            if key == KeyCode::KEY_SPACE {
                if value == 1 {
                    let text_context = state.daemon_text_context();
                    handle_space_press(SpacePressContext {
                        buffer: &mut state.buffer,
                        pending_typing_assist_after_space: &mut state
                            .pending_typing_assist_after_space,
                        typing_assist_worker: &mut state.typing_assist_worker,
                        events_since_word_start: &mut state.events_since_word_start,
                        suppress_next_typing_assist_after_manual_replay: &mut state
                            .suppress_next_typing_assist_after_manual_replay,
                        verbose,
                        text_context,
                    });
                } else if value == 2 {
                    super::boundary_runtime::handle_space_repeat(
                        &mut state.buffer,
                        &mut state.pending_typing_assist_after_space,
                        &mut state.events_since_word_start,
                    );
                }
                continue;
            }

            // ─── граница (Enter/Tab/Esc/стрелки/BS/Del) — сброс на press ──
            let text_context = state.daemon_text_context();
            let text_observer = DaemonTextContextObserver::new(
                state.focused_window_identity.as_deref(),
                field_context_epoch.as_ref(),
            );
            if try_handle_enter_autocorrect(
                key,
                value,
                EnterAutocorrectContext {
                    buffer: &mut state.buffer,
                    device: &mut device,
                    virtual_kbd: &virtual_kbd,
                    executing: &mut state.executing,
                    current_layout_is_ru: &mut state.current_layout_is_ru,
                    last_layout_poll: &mut state.last_layout_poll,
                    pending_typing_assist_after_space: &mut state.pending_typing_assist_after_space,
                    events_since_word_start: &mut state.events_since_word_start,
                    clear_on_next_typing: &mut state.clear_on_next_typing,
                    text_observation: DaemonTextObservation::new(text_context, text_observer),
                },
            ) {
                continue;
            }
            if handle_hard_boundary_if_needed(
                key,
                value,
                HardBoundaryContext {
                    buffer: &mut state.buffer,
                    pending_typing_assist_after_space: &mut state.pending_typing_assist_after_space,
                    events_since_word_start: &mut state.events_since_word_start,
                    shift_state: &state.shift_state,
                    clear_on_next_typing: &mut state.clear_on_next_typing,
                    verbose,
                },
            ) {
                continue;
            }

            // ─── обычный символ ─────
            if is_typing_key(key) {
                handle_typing_key_press(
                    code,
                    value,
                    TypingKeyContext {
                        buffer: &mut state.buffer,
                        shift_state: &state.shift_state,
                        current_layout_is_ru: &mut state.current_layout_is_ru,
                        last_layout_poll: &mut state.last_layout_poll,
                        events_since_word_start: &mut state.events_since_word_start,
                        clear_on_next_typing: &mut state.clear_on_next_typing,
                        suppress_next_typing_assist_after_manual_replay: &mut state
                            .suppress_next_typing_assist_after_manual_replay,
                        pending_typing_assist_after_space: &mut state
                            .pending_typing_assist_after_space,
                        verbose,
                    },
                );
            }
        }
    }
    Ok(())
}

fn first_safe_boundary_poll(events: &[InputEvent], evdev: bool) -> usize {
    // evdev may already have delivered this whole batch to the client.
    // The fd can now be empty while this vector still contains text or
    // cursor changes. Let the usual consumers advance the pending offset
    // or cancel the edit before applying it. X11 retains its own isolation.
    if !evdev {
        return 0;
    }
    events
        .iter()
        .rposition(|e| e.event_type() == EventType::KEY && e.value() != 0)
        .map_or(0, |index| index + 1)
}

fn poll_deferred_typing_assist(
    state: &mut DaemonLoopState,
    device: &mut Device,
    virtual_kbd: &Arc<Mutex<Option<VirtualDevice>>>,
    field_context_epoch: &AtomicU64,
) -> bool {
    let text_observer = DaemonTextContextObserver::new(
        state.focused_window_identity.as_deref(),
        field_context_epoch,
    );
    try_handle_deferred_typing_assist(DeferredTypingAssistContext {
        buffer: &mut state.buffer,
        device,
        virtual_kbd,
        executing: &mut state.executing,
        pending_typing_assist_after_space: &mut state.pending_typing_assist_after_space,
        typing_assist_worker: &state.typing_assist_worker,
        current_layout_is_ru: &mut state.current_layout_is_ru,
        last_layout_poll: &mut state.last_layout_poll,
        shift_state: &state.shift_state,
        text_observer,
    })
}

fn handle_alt_shift_layout_switch(key: KeyCode, value: i32, state: &mut DaemonLoopState) -> bool {
    alt_shift_edge(key, value, state, |before, chord| {
        if active_layout_backend() == lay::desktop::LayoutBackend::Gnome {
            // Even on an ambiguous chord or a failed command the old word
            // may no longer be valid. The next word polls the actual layout.
            Ok(finish_gnome_alt_shift(
                before,
                chord,
                super::gnome_alt_shift_context,
                // A failed reply can follow an actual change in Shell. Do
                // not issue another activation or a deferred engine write.
                |target| {
                    super::activate_gnome_layout_once(target)?;
                    let (layout_id, _) = super::target_layout(target);
                    log(&format!("✓ alt-shift layout → {layout_id}"));
                    Ok(target)
                },
            ))
        } else {
            let current = super::read_current_layout_is_ru().unwrap_or(before);
            apply_alt_shift(alt_shift_target_layout(before, current)).map(Some)
        }
    })
}

fn apply_alt_shift(target: bool) -> Result<bool, String> {
    let layout_id = switch_to_target_layout(target)?;
    log(&format!("✓ alt-shift layout → {layout_id}"));
    Ok(target)
}

fn finish_gnome_alt_shift(
    before: bool,
    chord: Option<AltShiftChord>,
    read: impl FnOnce(AltShiftChord) -> Result<Option<(String, bool)>, String>,
    switch: impl FnOnce(bool) -> Result<bool, String>,
) -> Option<bool> {
    // When both sides overlap, more than one XKB action may have run.
    // A repeat has no new press edge. Never infer one switch from three.
    let live = read(chord?)
        .map_err(|error| {
            log(&format!("⚠ alt-shift ownership unavailable: {error}"));
        })
        .ok()?;
    match gnome_alt_shift_action(before, live) {
        AltShiftAction::System(actual) => actual,
        AltShiftAction::Switch(target) => switch(target)
            .map_err(|error| log(&format!("⚠ alt-shift layout switch failed: {error}")))
            .ok(),
    }
}

fn alt_shift_edge(
    key: KeyCode,
    value: i32,
    state: &mut DaemonLoopState,
    finish: impl FnOnce(bool, Option<AltShiftChord>) -> Result<Option<bool>, String>,
) -> bool {
    if !matches!(
        key,
        KeyCode::KEY_LEFTSHIFT
            | KeyCode::KEY_RIGHTSHIFT
            | KeyCode::KEY_LEFTALT
            | KeyCode::KEY_RIGHTALT
    ) {
        // A shortcut may start with Alt+Shift. Its actual command key
        // belongs to the ordinary event pipeline, including on repeat.
        state.alt_shift_layout_before = None;
        return false;
    }

    if state.shift_state.any() && state.shift_state.alt_active() {
        // The second modifier is consumed here, before the manual trigger
        // sees it. The first cannot also count as a manual or direct tap.
        state.force_layout_hotkeys.cancel_pending();
        state.dshift_state.cancel();
        state.pending_multi_tap = None;
        state.single_pressed_at = None;
        if !state.shift_state.plain_alt_shift() {
            state.alt_shift_layout_before = None;
        } else if value == 1 && state.alt_shift_layout_before.is_some() {
            state.alt_shift_chord = None;
        } else if value == 1 {
            let before = state.current_layout_is_ru;
            state.alt_shift_layout_before = Some(before);
            state.alt_shift_chord = state.shift_state.alt_shift_chord(key);
            log(&format!(
                "· alt-shift layout switch pending from {}",
                if before { "ru" } else { "us" }
            ));
        }
        return true;
    }

    if value == 0 {
        let Some(before) = state.alt_shift_layout_before.take() else {
            return false;
        };
        let applied = match finish(before, state.alt_shift_chord.take()) {
            Ok(actual) => actual,
            Err(error) => {
                log(&format!("⚠ alt-shift layout switch failed: {error}"));
                return true;
            }
        };
        if let Some(actual) = applied {
            state.current_layout_is_ru = actual;
            state.last_layout_poll = std::time::Instant::now();
        }
        state.buffer.reset_all();
        state.pending_typing_assist_after_space.take();
        state.clear_on_next_typing = true;
        return true;
    }

    false
}

#[derive(Debug, PartialEq, Eq)]
enum AltShiftAction {
    Switch(bool),
    System(Option<bool>),
}

fn gnome_alt_shift_action(before: bool, live: Option<(String, bool)>) -> AltShiftAction {
    let Some((observed, desktop_owns)) = live else {
        // Old Shell extensions expose only the original command contract.
        return AltShiftAction::Switch(!before);
    };
    let current = match observed.as_str() {
        "ru" => Some(true),
        "us" => Some(false),
        _ => None,
    };
    match (desktop_owns, current) {
        (false, Some(ru)) => AltShiftAction::Switch(!ru),
        _ => AltShiftAction::System(current),
    }
}

fn alt_shift_target_layout(before: bool, current: bool) -> bool {
    if current == before {
        !before
    } else {
        current
    }
}

#[cfg(test)]
#[path = "daemon_runtime/force_hotkey_tests.rs"]
mod force_hotkey_tests;

#[cfg(test)]
mod route_contract {
    use super::*;
    use std::time::Instant;

    fn edge(state: &mut DaemonLoopState, key: KeyCode, value: i32) -> bool {
        state.shift_state.update(key, value);
        handle_alt_shift_layout_switch(key, value, state)
    }

    #[test]
    fn alt_shift_never_arms_inside_a_control_or_desktop_shortcut() {
        for extra in [
            KeyCode::KEY_LEFTCTRL,
            KeyCode::KEY_RIGHTCTRL,
            KeyCode::KEY_LEFTMETA,
            KeyCode::KEY_RIGHTMETA,
        ] {
            for (a, b) in [
                (KeyCode::KEY_LEFTSHIFT, KeyCode::KEY_LEFTALT),
                (KeyCode::KEY_RIGHTALT, KeyCode::KEY_RIGHTSHIFT),
            ] {
                let mut state = DaemonLoopState::new(&LayConfig::default(), false, false);
                assert!(!edge(&mut state, extra, 1));
                edge(&mut state, a, 1);
                edge(&mut state, b, 1);
                assert!(state.alt_shift_layout_before.is_none(), "extra={extra:?}");
                assert!(!edge(&mut state, KeyCode::KEY_T, 1));
                assert!(!edge(&mut state, extra, 0));
                assert!(state.alt_shift_layout_before.is_none());
            }
        }
    }

    #[test]
    fn alt_shift_other_press_cancels_the_pending_change_before_either_release() {
        for key in [
            KeyCode::KEY_T,
            KeyCode::KEY_TAB,
            KeyCode::KEY_LEFTCTRL,
            KeyCode::KEY_LEFTMETA,
            KeyCode::KEY_F2,
        ] {
            let mut state = DaemonLoopState::new(&LayConfig::default(), false, false);
            edge(&mut state, KeyCode::KEY_LEFTALT, 1);
            assert!(edge(&mut state, KeyCode::KEY_LEFTSHIFT, 1));
            assert!(state.alt_shift_layout_before.is_some());
            assert!(!edge(&mut state, key, 1));
            assert!(state.alt_shift_layout_before.is_none(), "added {key:?}");
            edge(&mut state, key, 0);
            edge(&mut state, KeyCode::KEY_LEFTSHIFT, 2);
            assert!(state.alt_shift_layout_before.is_none(), "repeat rearmed");
        }
    }

    #[test]
    fn alt_shift_rejects_an_extra_key_before_or_between_modifiers() {
        for (a, b) in [
            (KeyCode::KEY_LEFTALT, KeyCode::KEY_LEFTSHIFT),
            (KeyCode::KEY_RIGHTSHIFT, KeyCode::KEY_RIGHTALT),
        ] {
            for other in [KeyCode::KEY_T, KeyCode::KEY_F3, KeyCode::KEY_LEFTCTRL] {
                for events in [
                    [(a, 1), (other, 1), (b, 1), (other, 0)],
                    [(other, 1), (a, 1), (b, 1), (other, 0)],
                    [(a, 1), (other, 1), (other, 0), (b, 1)],
                    [(a, 1), (other, 1), (b, 1), (other, 2)],
                ] {
                    let mut state = DaemonLoopState::new(&LayConfig::default(), false, false);
                    for (key, value) in events {
                        edge(&mut state, key, value);
                        assert_eq!(
                            state.alt_shift_layout_before, None,
                            "{events:?} after {key:?}"
                        );
                    }
                    // Release all keys. No layout call is armed.
                    edge(&mut state, other, 0);
                    edge(&mut state, a, 0);
                    edge(&mut state, b, 0);
                    assert!(!edge(&mut state, b, 1));
                    assert!(edge(&mut state, a, 1));
                    assert!(state.alt_shift_layout_before.is_some());
                }
            }
        }
    }

    #[test]
    fn alt_shift_consumed_modifier_cannot_supply_a_manual_tap() {
        let mut state = DaemonLoopState::new(&LayConfig::default(), false, false);
        edge(&mut state, KeyCode::KEY_LEFTSHIFT, 1);
        state.dshift_state = DShiftState::FirstPress;
        state.single_pressed_at = Some(Instant::now());
        state.pending_multi_tap = Some(crate::MultiTapPending {
            tap_count: 2,
            last_release: Instant::now(),
        });
        assert!(edge(&mut state, KeyCode::KEY_LEFTALT, 1));
        assert!(state.dshift_state.is_idle());
        assert!(state.single_pressed_at.is_none());
        assert!(state.pending_multi_tap.is_none());
    }

    #[test]
    fn alt_shift_alone_keeps_the_original_source_and_target() {
        for (a, b) in [
            (KeyCode::KEY_LEFTSHIFT, KeyCode::KEY_LEFTALT),
            (KeyCode::KEY_RIGHTALT, KeyCode::KEY_RIGHTSHIFT),
        ] {
            let mut state = DaemonLoopState::new(&LayConfig::default(), false, false);
            state.current_layout_is_ru = false;
            assert!(!edge(&mut state, a, 1));
            assert!(edge(&mut state, b, 1));
            assert_eq!(state.alt_shift_layout_before, Some(false));
            state.current_layout_is_ru = true;
            edge(&mut state, b, 2);
            assert_eq!(state.alt_shift_layout_before, Some(false));
            // The desktop may already have applied this chord.
            for before in [true, false] {
                assert_eq!(alt_shift_target_layout(before, before), !before);
                assert_eq!(alt_shift_target_layout(before, !before), !before);
            }
        }
    }

    #[test]
    fn gnome_alt_shift_respects_current_source_and_system_action() {
        for cached in [false, true] {
            for (mode, actual) in [("us", false), ("ru", true)] {
                assert_eq!(
                    gnome_alt_shift_action(cached, Some((mode.into(), false))),
                    AltShiftAction::Switch(!actual),
                );
                assert_eq!(
                    gnome_alt_shift_action(cached, Some((mode.into(), true))),
                    AltShiftAction::System(Some(actual)),
                );
            }
            assert_eq!(
                gnome_alt_shift_action(cached, None),
                AltShiftAction::Switch(!cached)
            );
            for owns in [false, true] {
                assert_eq!(
                    gnome_alt_shift_action(cached, Some(("fr".into(), owns))),
                    AltShiftAction::System(None),
                );
            }
        }
    }

    #[test]
    fn alt_shift_owner_follows_second_modifier_even_across_sides() {
        use evdev::KeyCode as K;
        for (first, second, alt_right, shift_second) in [
            (K::KEY_LEFTALT, K::KEY_RIGHTSHIFT, false, true),
            (K::KEY_LEFTSHIFT, K::KEY_RIGHTALT, true, false),
            (K::KEY_RIGHTSHIFT, K::KEY_LEFTALT, false, false),
            (K::KEY_RIGHTALT, K::KEY_LEFTSHIFT, true, true),
        ] {
            let mut state = DaemonLoopState::new(&LayConfig::default(), false, false);
            let chord = AltShiftChord {
                alt_right,
                shift_right: !alt_right,
                shift_second,
            };
            assert!(!edge(&mut state, first, 1));
            assert!(edge(&mut state, second, 1));
            assert_eq!(state.alt_shift_chord, Some(chord));
            edge(&mut state, first, 2);
            assert_eq!(state.alt_shift_chord, Some(chord));
            edge(&mut state, K::KEY_T, 1);
            assert!(state.alt_shift_layout_before.is_none());
        }
    }

    #[test]
    fn gnome_alt_shift_release_uses_one_owner_and_drops_stale_input() {
        use evdev::KeyCode as K;
        for (first, second, extra, expected_chord) in [
            (
                K::KEY_LEFTALT,
                K::KEY_LEFTSHIFT,
                K::KEY_RIGHTSHIFT,
                (false, false, true),
            ),
            (
                K::KEY_LEFTALT,
                K::KEY_RIGHTSHIFT,
                K::KEY_LEFTSHIFT,
                (false, true, true),
            ),
            (
                K::KEY_RIGHTALT,
                K::KEY_LEFTSHIFT,
                K::KEY_RIGHTSHIFT,
                (true, false, true),
            ),
            (
                K::KEY_RIGHTALT,
                K::KEY_RIGHTSHIFT,
                K::KEY_LEFTSHIFT,
                (true, true, true),
            ),
            (
                K::KEY_LEFTSHIFT,
                K::KEY_LEFTALT,
                K::KEY_RIGHTALT,
                (false, false, false),
            ),
            (
                K::KEY_LEFTSHIFT,
                K::KEY_RIGHTALT,
                K::KEY_LEFTALT,
                (true, false, false),
            ),
            (
                K::KEY_RIGHTSHIFT,
                K::KEY_LEFTALT,
                K::KEY_RIGHTALT,
                (false, true, false),
            ),
            (
                K::KEY_RIGHTSHIFT,
                K::KEY_RIGHTALT,
                K::KEY_LEFTALT,
                (true, true, false),
            ),
        ] {
            for (overlap, system, denied) in [
                (true, false, false),
                (false, true, false),
                (false, false, false),
                (false, false, true),
            ] {
                let mut state = DaemonLoopState::new(&LayConfig::default(), true, false);
                state.current_layout_is_ru = true;
                state.buffer.push(lay::keyboard::KeyEvent {
                    keycode: 30,
                    shift: false,
                    layout_is_ru: true,
                });
                assert!(!state.buffer.current_is_empty());
                let (mut reads, mut writes) = (0, 0);
                let mut events = vec![(first, 1), (second, 1), (second, 2)];
                if overlap {
                    events.extend([(extra, 1), (second, 0)]);
                }
                events.extend([(first, 0), (if overlap { extra } else { second }, 0)]);
                for (key, value) in events {
                    state.shift_state.update(key, value);
                    alt_shift_edge(key, value, &mut state, |before, chord| {
                        assert!(before);
                        assert_eq!((key, value), (first, 0));
                        Ok(finish_gnome_alt_shift(
                            before,
                            chord,
                            |chord| {
                                reads += 1;
                                assert_eq!(
                                    (chord.alt_right, chord.shift_right, chord.shift_second),
                                    expected_chord,
                                );
                                Ok(Some(("us".into(), system)))
                            },
                            |target| {
                                writes += 1;
                                assert!(target);
                                if denied {
                                    Err("refused".into())
                                } else {
                                    Ok(target)
                                }
                            },
                        ))
                    });
                }
                assert_eq!(reads, i32::from(!overlap));
                assert_eq!(writes, i32::from(!overlap && !system));
                assert!(state.buffer.current_is_empty());
                assert!(state.clear_on_next_typing);
                assert!(state.alt_shift_layout_before.is_none());
                if !overlap && !denied {
                    assert_eq!(state.current_layout_is_ru, !system);
                }
            }
        }
    }

    #[test]
    fn td369_gnome_alt_shift_discards_overlap_before_arming_and_recovers() {
        use evdev::KeyCode as K;
        for (first, extra, second, shift_second) in [
            (K::KEY_LEFTALT, K::KEY_RIGHTALT, K::KEY_LEFTSHIFT, true),
            (K::KEY_LEFTSHIFT, K::KEY_RIGHTSHIFT, K::KEY_LEFTALT, false),
        ] {
            let expected_chord = AltShiftChord {
                alt_right: false,
                shift_right: false,
                shift_second,
            };
            let mut state = DaemonLoopState::new(&LayConfig::default(), true, false);
            state.current_layout_is_ru = true;
            state.buffer.push(lay::keyboard::KeyEvent {
                keycode: 30,
                shift: false,
                layout_is_ru: true,
            });
            let mut reads = Vec::new();
            let mut switches = Vec::new();
            for overlap in [true, false] {
                let mut events = vec![(first, 1)];
                if overlap {
                    events.push((extra, 1));
                }
                events.extend([(second, 1), (second, 0)]);
                if overlap {
                    events.push((extra, 0));
                }
                events.push((first, 0));

                for (key, value) in events {
                    state.shift_state.update(key, value);
                    alt_shift_edge(key, value, &mut state, |before, chord| {
                        assert!(before);
                        assert_eq!((key, value), (second, 0));
                        Ok(finish_gnome_alt_shift(
                            before,
                            chord,
                            |chord| {
                                reads.push(chord);
                                Ok(Some(("ru".into(), false)))
                            },
                            |target| {
                                switches.push(target);
                                Ok(target)
                            },
                        ))
                    });
                    if (key, value) == (second, 1) {
                        assert_eq!(state.alt_shift_layout_before, Some(true));
                        assert_eq!(
                            state.alt_shift_chord,
                            (!overlap).then_some(expected_chord),
                            "{first:?}, {extra:?}, {second:?}, overlap={overlap}",
                        );
                    }
                }

                assert!(state.alt_shift_layout_before.is_none());
                assert!(state.alt_shift_chord.is_none());
                if overlap {
                    assert!(reads.is_empty());
                    assert!(switches.is_empty());
                    assert!(state.buffer.current_is_empty());
                    assert!(state.clear_on_next_typing);
                    assert!(state.current_layout_is_ru);
                } else {
                    assert_eq!(reads, [expected_chord]);
                    assert_eq!(switches, [false]);
                    assert!(!state.current_layout_is_ru);
                }
            }
        }
    }

    #[test]
    fn td400_visible_keyboard_batch_must_reach_the_cursor_before_a_pending_edit() {
        let key = |k: KeyCode, value| InputEvent::new(EventType::KEY.0, k.code(), value);
        let release = key(KeyCode::KEY_SPACE, 0);
        let z = key(KeyCode::KEY_Z, 1);
        let up = key(KeyCode::KEY_Z, 0);
        let x = key(KeyCode::KEY_X, 1);
        let sync = InputEvent::new(EventType::SYNCHRONIZATION.0, 0, 0);
        for (batch, first) in [
            (vec![release, z, up], 2),
            (
                vec![release, sync, z, up, x, sync, key(KeyCode::KEY_X, 0)],
                5,
            ),
            (vec![key(KeyCode::KEY_Z, 2), up], 1),
            (vec![release, key(KeyCode::KEY_BACKSPACE, 1)], 2),
            (vec![release, key(KeyCode::KEY_LEFT, 1)], 2),
            (vec![release], 0),
            (vec![z], 1),
        ] {
            assert_eq!(first_safe_boundary_poll(&batch, true), first);
            assert_eq!(first_safe_boundary_poll(&batch, false), 0);
        }
    }

    #[test]
    fn busy_key_queue_polls_completed_boundary_decisions_between_events() {
        let source = include_str!("daemon_runtime.rs");
        let event_loop = source
            .split_once("for (event_idx, event) in events.iter().enumerate()")
            .expect("physical event loop")
            .1
            .split_once("#[cfg(test)]")
            .expect("test module delimiter")
            .0;
        let per_event_prefix = event_loop
            .split_once("if handle_alt_shift_layout_switch(key, value, &mut state)")
            .expect("first visible consumer")
            .0;

        let executing_guard = per_event_prefix
            .find("if state.executing")
            .expect("executing guard");
        let backspace_cancel = per_event_prefix
            .find("cancel_backspace_pending_assist_before_deferred_poll(")
            .expect("queued Backspace cancellation");
        let deferred_poll = per_event_prefix
            .find("poll_deferred_typing_assist(")
            .expect("deferred assist poll");

        assert!(executing_guard < backspace_cancel);
        assert!(backspace_cancel < deferred_poll);
    }
}
