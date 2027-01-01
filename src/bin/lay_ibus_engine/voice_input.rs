//! Only the engine holding the original IBus admission may deliver a phrase.
//! Neither the keyboard observer, the shell nor the recognizer supplies text
//! addresses. No document, transcript or error payload goes on the session bus.
#[path = "voice_input/field.rs"]
mod field;
#[path = "voice_input/worker.rs"]
mod worker;

use crate::bridge::LayImeBridge;
use crate::context_admission::AdmissionToken;
use crate::engine::LayIbusEngine;
use crate::protocol::{is_key_press, BUS_NAME, BUS_PATH, KEY_LEFT_ALT};
use crate::window_interaction::SurroundingTextSnapshot;
use field::{GestureRecipient, Target};
use lay::config::LayConfig;
use lay::desktop::LayoutBackend;
use std::io::Write;
use std::os::unix::fs::MetadataExt;
use std::process::ChildStdin;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use zbus::Connection;

type Result<T> = std::result::Result<T, &'static str>;
const SHELL: &str = "org.gnome.Shell";
const PATH: &str = "/io/github/radislabus_star/LayDaemon";
const API: &str = "io.github.radislabus_star.LayDaemon";
const LOST: &str = "target-changed";
const SURFACE: &str = "panel-unavailable";
const NO_FIELD: &str = "unsupported-target";
const CANCEL: &str = "cancelled";

fn local_session() -> Option<(String, String)> {
    let session = std::env::var("XDG_SESSION_ID").unwrap_or_default();
    let display = std::env::var("WAYLAND_DISPLAY").ok()?;
    (!display.is_empty()
        && std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("wayland")
        && std::env::var_os("XRDP_SESSION").is_none_or(|value| value.is_empty()))
    .then_some((session, display))
}

fn same_desktop((session, display): &(String, String), (other, screen): &(String, String)) -> bool {
    !display.is_empty()
        && display == screen
        && (session.is_empty() || other.is_empty() || session == other)
}

// A systemd user service may have no XDG_SESSION_ID. The actual Wayland
// socket must belong to this session bus's authenticated Shell process.
fn compositor(display: &str) -> Option<u32> {
    use std::os::fd::AsRawFd;
    use std::os::unix::net::UnixStream;
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")?;
    let socket = UnixStream::connect(std::path::Path::new(&runtime).join(display)).ok()?;
    let mut peer = libc::ucred {
        pid: 0,
        uid: 0,
        gid: 0,
    };
    let expected_len = std::mem::size_of_val(&peer) as libc::socklen_t;
    let mut len = expected_len;
    // SAFETY: socket owns the fd and SO_PEERCRED writes into a ucred-sized buffer.
    let result = unsafe {
        libc::getsockopt(
            socket.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&mut peer as *mut libc::ucred).cast(),
            &mut len,
        )
    };
    (result == 0 && len == expected_len && peer.pid > 0 && peer.uid == unsafe { libc::geteuid() })
        .then_some(peer.pid as u32)
}

fn now_us() -> u64 {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: clock_gettime initializes this writable timespec on success.
    if unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut time) } != 0 {
        return u64::MAX;
    }
    time.tv_sec as u64 * 1_000_000 + time.tv_nsec as u64 / 1000
}

fn preferences() -> LayConfig {
    // A read-only view, without republishing unrelated live typing flags.
    std::fs::read(lay::config::config_path())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn gesture_for(c: &LayConfig) -> Option<&str> {
    let key = match c.voice_trigger.as_str() {
        "double-ctrl" => "single-lctrl",
        "double-alt" => "single-lalt",
        _ => return None,
    };
    (c.voice_enabled
        && c.trigger != c.voice_trigger
        && !(c.force_layout_hotkeys && (c.force_ru_key == key || c.force_en_key == key)))
        .then_some(&c.voice_trigger)
}

#[derive(Default, Copy, Clone, PartialEq, Eq)]
struct History {
    revoked: u64,
    document: u64,
    caret: u64,
    changed_us: u64,
}

pub(crate) struct VoiceResetSource {
    token: AdmissionToken,
    revocation: u64,
}

struct ResetRefill {
    token: AdmissionToken,
    controls: u64,
    surrounding_revision: u64,
}

struct Attempt {
    when: u64,
    peer: String,
    gesture: String,
    pointer: u64,
    stop: bool,
    recipient: Option<Result<GestureRecipient>>,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Phase {
    #[default]
    Idle,
    Preparing,
    Recording,
    Finishing,
    Error,
}

impl Phase {
    fn active(self) -> bool {
        matches!(self, Self::Preparing | Self::Recording | Self::Finishing)
    }
}

#[derive(Default)]
pub(crate) struct Control {
    history: History,
    controls: u64,
    reset_refill: Option<ResetRefill>,
    pending: Option<Attempt>,
    registry: Arc<super::native_document::VoiceRegistry>,
    preview: Option<field::Preview>,
    last_attempt: u64,
    serial: u64,
    revision: u64,
    running: bool,
    phase: Phase,
    reason: &'static str,
    started: Option<Instant>,
    rect: [i32; 4],
    clearance: [i32; 3],
    pipe: Option<ChildStdin>,
}

impl std::fmt::Debug for Control {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Voice")
            .field("running", &self.running)
            .finish_non_exhaustive()
    }
}

impl Control {
    fn state(&mut self, cfg: &LayConfig) -> String {
        if !cfg.voice_enabled {
            // A concurrent stale prepare can only retain its own old Arc.
            self.registry = Arc::default();
        }
        self.revision += 1;
        let phase = match self.phase {
            Phase::Idle => "idle",
            Phase::Preparing => "preparing",
            Phase::Recording => "recording",
            Phase::Finishing => "finishing",
            Phase::Error => "error",
        };
        serde_json::json!({
            "revision":self.revision, "phase":phase, "reason":self.reason, "enabled":cfg.voice_enabled,
            "gesture_enabled":gesture_for(cfg).is_some(),
            "rect": if self.phase.active() {self.rect} else {[0;4]},
            "clearance": if self.phase.active() {self.clearance} else {[0;3]},
            "elapsed_ms":self.started.map_or(0, |time| time.elapsed().as_millis() as u64)
        })
        .to_string()
    }
    fn live(&self, serial: u64) -> bool {
        self.running && self.serial == serial && self.phase.active()
    }
    fn revoke(&mut self, reason: &'static str) {
        self.pending = None;
        self.reset_refill = None;
        self.history.revoked = self.history.revoked.wrapping_add(1);
        self.history.changed_us = now_us();
        if self.phase.active() {
            if let Some(mut pipe) = self.pipe.take() {
                let _ = pipe.write_all(b"cancel\n");
            }
            self.reject(reason);
        }
    }
    fn arm_reset_refill(&mut self, token: AdmissionToken, surrounding_revision: u64) {
        if !self.running {
            self.reset_refill = Some(ResetRefill {
                token,
                controls: self.controls,
                surrounding_revision,
            });
        }
    }
    fn take_reset_refill(
        &mut self,
        current: Option<&AdmissionToken>,
        surrounding_revision: u64,
    ) -> bool {
        self.reset_refill.take().is_some_and(|reset| {
            !self.running
                && surrounding_revision == reset.surrounding_revision
                && current.is_some_and(|token| {
                    token.follows_voice_controls(
                        &reset.token,
                        self.controls.wrapping_sub(reset.controls),
                    )
                })
        })
    }
    fn motion(&mut self, document: bool) {
        self.history.changed_us = now_us();
        if document {
            self.history.document += 1;
        } else {
            self.history.caret += 1;
        }
    }
    fn reject(&mut self, reason: &'static str) {
        self.phase = if reason == CANCEL {
            Phase::Idle
        } else {
            Phase::Error
        };
        self.reason = reason;
        self.started = None;
    }
    // The panel sends a timestamped start and a separate explicit stop.
    // A delayed start must never toggle a later recording or consume a gesture.
    fn reserve_panel_start(&mut self, history: History, when: u64, now: u64) -> bool {
        if self.running
            || self.history != history
            || when <= history.changed_us
            || when <= self.last_attempt
            || now.checked_sub(when).is_none_or(|age| age > 500_000)
        {
            return false;
        }
        self.pending = None;
        self.last_attempt = when;
        true
    }

    fn claim_attempt(&mut self, sender: &str, when: u64) -> Result<Attempt> {
        self.pending
            .take_if(|p| p.when == when && p.peer == sender)
            .ok_or(LOST)
    }

    fn panel_control(&mut self, serial: u64, attempt: u64, action: &str) {
        // Authentication awaits the shell. Never apply the earlier command
        // to a successor. An explicit stop of this recording still takes
        // precedence over an unconfirmed keyboard gesture.
        if self.serial != serial {
            return;
        }
        match action {
            "stop" if self.running => self.stop(),
            "cancel" if self.running => self.revoke(CANCEL),
            "invalidate-gesture" if self.last_attempt == attempt => self.pending = None,
            _ => {}
        }
    }

    fn stop(&mut self) {
        self.pending = None;
        if self.phase == Phase::Preparing {
            self.revoke(CANCEL);
        } else if self.phase == Phase::Recording {
            if self
                .pipe
                .as_mut()
                .is_some_and(|p| p.write_all(b"stop\n").is_ok())
            {
                self.phase = Phase::Finishing;
            } else {
                self.revoke("capture-failed");
            }
        }
    }
}

fn voice_document_moved(
    cached: Option<&SurroundingTextSnapshot>,
    incoming: Option<&SurroundingTextSnapshot>,
    observed_before: bool,
    has_current_public_owner: impl FnOnce() -> bool,
) -> bool {
    let Some(incoming) = incoming else {
        return true;
    };
    if let Some(cached) = cached {
        return cached != incoming;
    }
    // The first authorized IBus receipt fills an empty cache. Voice capture
    // still requires an exact match against the independent, watched AT-SPI field.
    observed_before
        || incoming.has_selection()
        || incoming.text.chars().count() < incoming.cursor_pos as usize
        || !has_current_public_owner()
}

impl LayIbusEngine {
    fn voice_history(&self, change: impl FnOnce(&mut Control)) {
        let state = self.shared.lock().expect("ime state").voice.clone();
        let mut ctl = state.lock().expect("voice state");
        change(&mut ctl);
    }
    pub(crate) fn voice_revoke(&self) {
        self.voice_history(|ctl| ctl.revoke(LOST));
    }
    pub(crate) fn voice_key(&self, key: u32, state: u32) -> bool {
        // Keep ordinary key processing, including Esc and Double Shift.
        let revoked = is_key_press(state) && !matches!(key, 0xffe3 | KEY_LEFT_ALT);
        if revoked {
            self.voice_revoke();
        }
        revoked
    }
    pub(crate) fn voice_control_settled(&self, before: Option<&AdmissionToken>) {
        let Some((before, after)) = before.zip(self.live_context_token()) else {
            self.voice_revoke();
            return;
        };
        if after.follows_voice_controls(before, 1) {
            self.voice_history(|ctl| ctl.controls = ctl.controls.wrapping_add(1));
        } else if &after != before {
            self.voice_revoke();
        }
    }
    fn public_voice_context_token(&self) -> Option<AdmissionToken> {
        if !self.config.voice_enabled
            || self.config.active_layout_backend() != LayoutBackend::Gnome
            || self.atomic.active
            || self.atomic.speculation
            || !self.content_allows_text_assistance()
        {
            return None;
        }
        self.live_context_token().filter(|token| {
            self.shared
                .lock()
                .is_ok_and(|state| state.active_path.as_deref() == Some(token.owner_path()))
        })
    }

    pub(crate) fn voice_begin_reset(&self) -> Option<VoiceResetSource> {
        let mut source = None;
        self.voice_history(|ctl| {
            ctl.revoke(LOST);
            if !ctl.running {
                source = self.context_token.clone().map(|token| VoiceResetSource {
                    token,
                    revocation: ctl.history.revoked,
                });
            }
        });
        source
    }

    pub(crate) fn voice_reset_observed(&self, source: Option<VoiceResetSource>) {
        let client = &self.client_context;
        if !self.context_admission_required || client.surrounding_text_snapshot.is_some() {
            return;
        }
        let Some((source, token)) = source.zip(self.public_voice_context_token()) else {
            return;
        };
        // The ingress observer may have retired source before Reset enters
        // the engine. Require proof that only Reset retired that activation.
        if token.shares_input_activation(&source.token)
            && self.context_admission.as_ref().is_some_and(|admission| {
                admission.exact_replay_reset_provenance_is_current(&source.token)
            })
        {
            self.voice_history(|ctl| {
                if ctl.history.revoked == source.revocation {
                    ctl.arm_reset_refill(token, client.surrounding_observation_revision);
                }
            });
        }
    }

    pub(crate) fn voice_surrounding_text(&self, snapshot: Option<&SurroundingTextSnapshot>) {
        let client = &self.client_context;
        let cached = client.surrounding_text_snapshot.as_ref();
        let current = if cached.is_none() {
            self.public_voice_context_token()
        } else {
            None
        };
        self.voice_history(|ctl| {
            // Consume even a malformed or changed callback. A later loss of
            // this cache cannot borrow the same Reset a second time.
            let refilled =
                ctl.take_reset_refill(current.as_ref(), client.surrounding_observation_revision);
            if voice_document_moved(
                cached,
                snapshot,
                client.surrounding_text_callback_observed && !refilled,
                || current.is_some(),
            ) {
                ctl.motion(true);
            }
        });
    }

    pub(crate) fn voice_motion(&self, document: bool) {
        self.voice_history(|ctl| ctl.motion(document));
    }
}

#[derive(Clone)]
struct Host {
    bridge: LayImeBridge,
    session: Connection,
    state: Arc<Mutex<Control>>,
}

async fn bounded<T>(ms: u64, f: impl std::future::Future<Output = Result<T>>) -> Result<T> {
    futures_lite::future::or(f, async {
        async_io::Timer::after(Duration::from_millis(ms)).await;
        Err("unavailable")
    })
    .await
}

fn trace_failure(reason: &'static str) -> &'static str {
    if crate::trace::enabled() {
        crate::trace::record(
            serde_json::json!({"kind":"voice_refused","stage":reason}).to_string(),
        );
    }
    reason
}

impl Host {
    fn new(bridge: &LayImeBridge, session: &Connection) -> Self {
        let state = bridge.shared.lock().expect("ime state").voice.clone();
        Self {
            bridge: bridge.clone(),
            session: session.clone(),
            state,
        }
    }
    fn lock(&self) -> std::sync::MutexGuard<'_, Control> {
        self.state.lock().expect("voice state")
    }
    async fn publish(&self) -> String {
        let cfg = preferences();
        let data = self.lock().state(&cfg);
        let _ = self
            .session
            .emit_signal(None::<&str>, BUS_PATH, BUS_NAME, "VoiceStateV1", &(&data,))
            .await;
        data
    }
    async fn owner(&self, method: &str, name: &str) -> Option<zbus::Message> {
        self.session
            .call_method(
                Some("org.freedesktop.DBus"),
                "/org/freedesktop/DBus",
                Some("org.freedesktop.DBus"),
                method,
                &(name,),
            )
            .await
            .ok()
    }
    async fn shell(&self) -> Option<String> {
        self.owner("GetNameOwner", SHELL)
            .await?
            .body()
            .deserialize()
            .ok()
    }
    async fn daemon(&self, sender: &str) -> Option<bool> {
        let pid: u32 = self
            .owner("GetConnectionUnixProcessID", sender)
            .await?
            .body()
            .deserialize()
            .ok()?;
        let actual = std::fs::metadata(format!("/proc/{pid}/exe")).ok()?;
        let expected = std::env::current_exe()
            .ok()?
            .with_file_name("lay-daemon")
            .metadata()
            .ok()?;
        Some(actual.dev() == expected.dev() && actual.ino() == expected.ino())
    }
    async fn confirm_session(&self, first: bool) -> Result<()> {
        let local = local_session().ok_or("unsupported-session")?;
        let shell: (String, String) = self
            .session
            .call_method(Some(SHELL), PATH, Some(API), "VoiceSessionV1", &())
            .await
            .map_err(|_| SURFACE)?
            .body()
            .deserialize()
            .map_err(|_| SURFACE)?;
        if !same_desktop(&local, &shell) {
            return Err("unsupported-session");
        }
        if first {
            let name = self.shell().await.ok_or(SURFACE)?;
            let pid: u32 = self
                .owner("GetConnectionUnixProcessID", &name)
                .await
                .ok_or(SURFACE)?
                .body()
                .deserialize()
                .map_err(|_| SURFACE)?;
            if compositor(&local.1) != Some(pid) {
                return Err("unsupported-session");
            }
        }
        Ok(())
    }
    async fn caret(&self, [x, y, w, h]: [i32; 4]) -> Result<[i32; 4]> {
        let (valid, a, b, c, d): (bool, i32, i32, i32, i32) = self
            .session
            .call_method(Some(SHELL), PATH, Some(API), "VoiceCaretV1", &(x, y, w, h))
            .await
            .map_err(|_| SURFACE)?
            .body()
            .deserialize()
            .map_err(|_| SURFACE)?;
        valid.then_some([a, b, c, d]).ok_or("no-caret")
    }
    async fn pointer(&self) -> Result<(u64, u64)> {
        let (valid, epoch, when): (bool, u64, u64) = self
            .session
            .call_method(Some(SHELL), PATH, Some(API), "VoicePointerV1", &())
            .await
            .map_err(|_| SURFACE)?
            .body()
            .deserialize()
            .map_err(|_| SURFACE)?;
        valid.then_some((epoch, when)).ok_or(LOST)
    }
    async fn surface(&self, [x, y, w, h]: [i32; 4]) -> Result<()> {
        let ok: bool = self
            .session
            .call_method(
                Some(SHELL),
                PATH,
                Some(API),
                "VoiceSurfaceReadyV1",
                &(x, y, w, h),
            )
            .await
            .map_err(|_| SURFACE)?
            .body()
            .deserialize()
            .map_err(|_| SURFACE)?;
        ok.then_some(()).ok_or(SURFACE)
    }
    fn launch(&self, target: Target, cfg: &LayConfig, when: u64) -> Result<()> {
        let language = cfg.voice_language.clone();
        if !cfg.voice_enabled || !matches!(language.as_str(), "ru" | "en" | "uk") {
            return Err("disabled");
        }
        let mut ctl = self.lock();
        if ctl.running || ctl.last_attempt != when || ctl.history != target.history {
            return Err(LOST);
        }
        ctl.serial += 1;
        let serial = ctl.serial;
        ctl.reset_refill = None;
        ctl.running = true;
        ctl.rect = target.rect;
        ctl.clearance = target.clearance;
        ctl.phase = Phase::Preparing;
        ctl.reason = "";
        ctl.pending = None;
        let host = self.clone();
        if std::thread::Builder::new()
            .name("lay-voice".into())
            .spawn(move || {
                futures_lite::future::block_on(host.run(serial, target, language));
            })
            .is_err()
        {
            ctl.running = false;
            return Err("unavailable");
        }
        Ok(())
    }
    async fn start_from_panel(&self, cfg: &LayConfig, history: History, when: u64) -> Result<()> {
        if !self.lock().reserve_panel_start(history, when, now_us()) {
            return Ok(());
        }
        if !cfg.voice_enabled {
            return Err("disabled");
        }
        let target = bounded(400, self.capture(history, None)).await?;
        self.launch(target, cfg, when)
    }
    async fn gesture(&self, sender: &str, action: &str, when: u64) -> Result<()> {
        let cfg = preferences();
        if action == "cancel" {
            let mut ctl = self.lock();
            if ctl
                .pending
                .as_ref()
                .is_some_and(|p| p.when == when && p.peer == sender)
            {
                ctl.pending = None;
            }
            return Ok(());
        }
        if when == 0 || now_us().checked_sub(when).is_none_or(|d| d > 900_000) {
            return Err(LOST);
        }
        if let Some(trigger) = action.strip_prefix("begin-") {
            if gesture_for(&cfg) != Some(trigger) {
                return Err("gesture-conflict");
            }
            let (history, stop) = {
                let mut ctl = self.lock();
                if when <= ctl.last_attempt {
                    return Err(LOST);
                }
                ctl.pending = None;
                ctl.last_attempt = when;
                (ctl.history, ctl.running)
            };
            let (pointer, changed) = self.pointer().await?;
            if changed >= when || (!stop && history.changed_us >= when) {
                return Err(LOST);
            }
            let recipient = if stop {
                None
            } else {
                Some(self.gesture_recipient(history).await)
            };
            let mut ctl = self.lock();
            if ctl.last_attempt != when || (!stop && ctl.history != history) {
                return Err(LOST);
            }
            let weak = Arc::downgrade(&self.state);
            crate::transport_task::detach(
                &self.session,
                async move {
                    async_io::Timer::after(Duration::from_millis(940)).await;
                    if let Some(state) = weak.upgrade() {
                        let mut ctl = state.lock().expect("voice state");
                        if ctl.pending.as_ref().is_some_and(|p| p.when == when) {
                            ctl.pending = None;
                        }
                    }
                },
                "lay-expire-voice-gesture",
            );
            ctl.pending = Some(Attempt {
                when,
                peer: sender.to_owned(),
                gesture: trigger.to_owned(),
                pointer,
                stop,
                recipient,
            });
            return Ok(());
        }
        if action != "confirm" {
            return Err(LOST);
        }
        let attempt = self.lock().claim_attempt(sender, when)?;
        if gesture_for(&cfg) != Some(&attempt.gesture) || self.pointer().await?.0 != attempt.pointer
        {
            return Err(LOST);
        }
        if attempt.stop {
            let mut ctl = self.lock();
            if ctl.last_attempt != when || !ctl.running {
                return Err(LOST);
            }
            ctl.stop();
        } else {
            {
                let ctl = self.lock();
                if ctl.last_attempt != when || ctl.running {
                    return Err(LOST);
                }
            }
            let captured = match attempt.recipient.ok_or(LOST)? {
                Ok(recipient) => self.capture(recipient.history, Some(recipient)).await,
                Err(reason) => Err(reason),
            };
            let target = match captured {
                Ok(target) => target,
                Err(reason) => {
                    {
                        let mut ctl = self.lock();
                        if !ctl.running && ctl.last_attempt == when {
                            ctl.reject(reason);
                        }
                    }
                    self.publish().await;
                    return Err(reason);
                }
            };
            if self.pointer().await?.0 != attempt.pointer {
                return Err(LOST);
            }
            self.launch(target, &cfg, when)?;
        }
        self.publish().await;
        Ok(())
    }
}

impl LayImeBridge {
    pub(crate) async fn voice_panel(
        &self,
        connection: &Connection,
        sender: Option<&str>,
        action: &str,
    ) -> String {
        let host = Host::new(self, connection);
        let (history, serial, attempt) = {
            let ctl = host.lock();
            (ctl.history, ctl.serial, ctl.last_attempt)
        };
        let cfg = preferences();
        if action == "status" || sender.is_none() || host.shell().await.as_deref() != sender {
            return host.lock().state(&cfg);
        }
        match action {
            command if command.starts_with("toggle@") => {
                let when = command[7..].parse().unwrap_or_default();
                if let Err(reason) = host.start_from_panel(&cfg, history, when).await {
                    trace_failure(reason);
                    let mut ctl = host.lock();
                    if !ctl.running && ctl.last_attempt == when {
                        ctl.reject(reason);
                    }
                }
            }
            "stop" | "cancel" => host.lock().panel_control(serial, attempt, action),
            "revoke" => {
                let mut ctl = host.lock();
                if !ctl.running && ctl.phase == Phase::Error {
                    ctl.phase = Phase::Idle;
                    ctl.reason = "";
                }
                ctl.revoke(LOST);
            }
            "invalidate-gesture" => {
                let mut ctl = host.lock();
                ctl.panel_control(serial, attempt, action);
                return ctl.state(&cfg);
            }
            _ => return host.lock().state(&cfg),
        }
        host.publish().await
    }
    pub(crate) async fn voice_gesture(
        &self,
        connection: &Connection,
        sender: Option<&str>,
        action: &str,
        attempt: u64,
        desktop: (String, String),
    ) -> bool {
        if !local_session().is_some_and(|local| same_desktop(&local, &desktop)) {
            return false;
        }
        let Some(sender) = sender else {
            return false;
        };
        let host = Host::new(self, connection);
        bounded(210, async {
            if host.daemon(sender).await != Some(true) {
                return Err("unavailable");
            }
            host.gesture(sender, action, attempt).await
        })
        .await
        .map_err(trace_failure)
        .is_ok()
    }
}

#[cfg(test)]
#[path = "voice_input/tests.rs"]
mod tests;

#[cfg(test)]
mod surrounding_tests {
    use super::*;
    use crate::context_admission::{
        ConnectionGeneration, ContextAdmissionReducer, ContextKey, EngineOwner, EnginePath,
        EngineProfile, GlobalEngineMode, GlobalProfile, HeaderKey, KeyWordEffect, SettledWordState,
        WordCompleteness,
    };

    const CONNECTION: ConnectionGeneration = ConnectionGeneration(1);

    fn reset_context() -> (ContextAdmissionReducer<u64>, EngineOwner, AdmissionToken) {
        let mut reducer = ContextAdmissionReducer::new(
            CONNECTION,
            GlobalEngineMode::Verified,
            GlobalProfile::Lay(EngineProfile::new("lay-us").unwrap()),
        );
        let owner = reducer
            .establish_source(
                EnginePath::new("/engine/voice").unwrap(),
                ContextKey::new(CONNECTION, "/context/voice").unwrap(),
                WordCompleteness::KnownStart,
                0,
            )
            .unwrap();
        reducer.observed_word_reset();
        let token = reducer.admission_token().unwrap();
        (reducer, owner, token)
    }

    #[test]
    fn voice_reset_refill_accepts_one_callback_after_exact_control_retirement() {
        let (mut reducer, owner, reset) = reset_context();
        let ctrl =
            HeaderKey::new(CONNECTION, ":1.42", 224, "/engine/voice", "ProcessKeyEvent").unwrap();
        assert!(reducer.observe_key_start(&owner, ctrl.clone(), KeyWordEffect::PossibleMutation));
        let mut retired = reset.word_scope();
        retired.revoke_for_input_gap();
        assert!(reducer.settle_key(&owner, &ctrl, SettledWordState::from_scope(0, &retired)));
        let current = reducer.admission_token().unwrap();
        let empty = SurroundingTextSnapshot::new(String::new(), 0, 0);
        let mut ctl = Control::default();

        ctl.arm_reset_refill(reset.clone(), 10);
        assert!(!ctl.take_reset_refill(Some(&current), 10));

        ctl.arm_reset_refill(reset, 10);
        ctl.controls += 1;
        let first = ctl.take_reset_refill(Some(&current), 10);
        assert!(first);
        assert!(!voice_document_moved(None, Some(&empty), !first, || true));
        let later = ctl.take_reset_refill(Some(&current), 10);
        assert!(!later);
        assert!(voice_document_moved(None, Some(&empty), !later, || true));
    }

    #[test]
    fn voice_reset_refill_is_lost_on_capture_revision_change_or_returned_focus() {
        let (mut reducer, _, reset) = reset_context();
        let mut ctl = Control::default();
        ctl.arm_reset_refill(reset.clone(), 10);
        ctl.running = true;
        assert!(!ctl.take_reset_refill(Some(&reset), 10));
        ctl.arm_reset_refill(reset.clone(), 10);
        ctl.running = false;
        assert!(!ctl.take_reset_refill(Some(&reset), 10));

        ctl.arm_reset_refill(reset.clone(), 10);
        assert!(!ctl.take_reset_refill(Some(&reset), 11));
        assert!(!ctl.take_reset_refill(Some(&reset), 10));

        ctl.arm_reset_refill(reset.clone(), 10);
        ctl.revoke(LOST);
        assert!(!ctl.take_reset_refill(Some(&reset), 10));

        for context in ["/context/other", "/context/voice"] {
            reducer
                .establish_source(
                    EnginePath::new("/engine/voice").unwrap(),
                    ContextKey::new(CONNECTION, context).unwrap(),
                    WordCompleteness::KnownStart,
                    0,
                )
                .unwrap();
            ctl.arm_reset_refill(reset.clone(), 10);
            assert!(!ctl.take_reset_refill(reducer.admission_token().as_ref(), 10));
        }
    }

    #[test]
    fn voice_initial_surrounding_receipt_requires_a_current_public_owner() {
        let snapshot = SurroundingTextSnapshot::new("abc".into(), 1, 1);
        let selection = SurroundingTextSnapshot::new("abc".into(), 1, 2);
        let invalid = SurroundingTextSnapshot::new("abc".into(), 4, 4);
        assert!(!voice_document_moved(None, Some(&snapshot), false, || true));
        assert!(voice_document_moved(None, Some(&snapshot), false, || false));
        assert!(voice_document_moved(None, Some(&snapshot), true, || true));
        assert!(voice_document_moved(None, Some(&selection), false, || true));
        assert!(voice_document_moved(None, Some(&invalid), false, || true));
        assert!(voice_document_moved(None, None, false, || true));
    }

    #[test]
    fn voice_surrounding_changes_count_even_when_the_document_returns_to_its_old_value() {
        let before = SurroundingTextSnapshot::new("abc".into(), 1, 1);
        let changed = SurroundingTextSnapshot::new("adc".into(), 1, 1);
        let moved = SurroundingTextSnapshot::new("abc".into(), 2, 2);
        assert!(!voice_document_moved(
            Some(&before),
            Some(&before),
            true,
            || true
        ));
        assert!(voice_document_moved(
            Some(&before),
            Some(&changed),
            true,
            || true
        ));
        assert!(voice_document_moved(
            Some(&changed),
            Some(&before),
            true,
            || true
        ));
        assert!(voice_document_moved(
            Some(&before),
            Some(&moved),
            true,
            || true
        ));
        assert!(voice_document_moved(Some(&before), None, true, || true));
    }
}
