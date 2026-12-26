use lay::word_buffer::WordBuffer;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DaemonTextContext {
    pub(crate) field_identity: Option<String>,
    pub(crate) field_epoch: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DaemonBufferedSuffix {
    pub(crate) context: DaemonTextContext,
    pub(crate) suffix: String,
    pub(crate) fingerprint: u64,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct DaemonTextContextObserver<'a> {
    field_identity: Option<&'a str>,
    field_epoch: &'a AtomicU64,
    grab_focus: Option<&'a crate::focus_guard::GrabFocus>,
}

#[derive(Debug, Clone)]
pub(crate) struct DaemonTextObservation<'a> {
    expected_context: DaemonTextContext,
    observer: DaemonTextContextObserver<'a>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DaemonInputObservation {
    ExclusiveInputObserved,
    Unobservable { reason: &'static str },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DaemonMutationPolicy {
    AutomaticDestructive,
    ExplicitManualUserIntent,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct DaemonMutationLease {
    expected: DaemonBufferedSuffix,
    policy: DaemonMutationPolicy,
    consumed: bool,
}

pub(crate) struct DaemonMutationPreflight<'obs, 'buf> {
    lease: DaemonMutationLease,
    observer: DaemonTextContextObserver<'obs>,
    buffer: &'buf WordBuffer,
    input_observation: DaemonInputObservation,
}

impl DaemonTextContext {
    pub(crate) fn new(field_identity: Option<String>, field_epoch: u64) -> Self {
        Self {
            field_identity,
            field_epoch,
        }
    }
}

impl DaemonBufferedSuffix {
    pub(crate) fn new(context: DaemonTextContext, suffix: String) -> Self {
        let fingerprint = buffered_suffix_fingerprint(
            context.field_identity.as_deref(),
            context.field_epoch,
            &suffix,
        );
        Self {
            context,
            suffix,
            fingerprint,
        }
    }
}

impl<'a> DaemonTextContextObserver<'a> {
    pub(crate) fn new(field_identity: Option<&'a str>, field_epoch: &'a AtomicU64) -> Self {
        Self {
            field_identity,
            field_epoch,
            grab_focus: None,
        }
    }

    fn field_epoch(&self) -> u64 {
        self.field_epoch.load(Ordering::Acquire)
    }

    // A later poll can already see the original window again. Invalidate
    // this observation now, but never revoke a newer owner's epoch.
    fn revoke_if_current(&self, expected: u64) {
        let _ = self.field_epoch.compare_exchange(
            expected,
            expected.wrapping_add(1),
            Ordering::AcqRel,
            Ordering::Acquire,
        );
    }
}

impl<'a> DaemonTextObservation<'a> {
    pub(crate) fn new(
        expected_context: DaemonTextContext,
        observer: DaemonTextContextObserver<'a>,
    ) -> Self {
        Self {
            expected_context,
            observer,
        }
    }

    pub(crate) fn before_automatic_grab<'guard>(
        self,
        keyboard: Option<std::os::fd::RawFd>,
        watch: &'guard mut Option<crate::focus_guard::GrabFocus>,
    ) -> Option<DaemonTextObservation<'guard>>
    where
        'a: 'guard,
    {
        let expected = self.expected_context.field_epoch;
        *watch = match crate::focus_guard::GrabFocus::before_grab(
            self.observer.field_identity,
            keyboard,
        ) {
            Ok(guard) => guard,
            Err(()) => {
                self.observer.revoke_if_current(expected);
                return None;
            }
        };
        if watch.is_some()
            && (self.observer.field_epoch() != expected
                || self.expected_context.field_identity.as_deref() != self.observer.field_identity)
        {
            return None;
        }
        Some(DaemonTextObservation {
            observer: DaemonTextContextObserver {
                grab_focus: watch.as_ref(),
                ..self.observer
            },
            expected_context: self.expected_context,
        })
    }

    pub(crate) fn explicit_manual_preflight<'buf>(
        &self,
        buffer: &'buf WordBuffer,
        suffix: impl Into<String>,
        input_isolated: bool,
    ) -> DaemonMutationPreflight<'a, 'buf> {
        self.preflight(
            buffer,
            suffix,
            DaemonMutationPolicy::ExplicitManualUserIntent,
            DaemonInputObservation::for_input_isolation(input_isolated),
        )
    }

    pub(crate) fn automatic_destructive_preflight<'buf>(
        &self,
        buffer: &'buf WordBuffer,
        suffix: impl Into<String>,
        input_isolated: bool,
    ) -> DaemonMutationPreflight<'a, 'buf> {
        self.preflight(
            buffer,
            suffix,
            DaemonMutationPolicy::AutomaticDestructive,
            DaemonInputObservation::for_input_isolation(input_isolated),
        )
    }

    pub(crate) fn automatic_destructive_preflight_behind_cursor<'buf>(
        &self,
        buffer: &'buf WordBuffer,
        original: &str,
        cursor_offset: u32,
        input_isolated: bool,
    ) -> Result<DaemonMutationPreflight<'a, 'buf>, String> {
        let visible_tail = buffer
            .visible_tail_text(lay::word_buffer::MAX_REPLACE_WORDS)
            .ok_or_else(|| {
                "no daemon buffered suffix available for mutation preflight".to_string()
            })?;
        let cursor_offset = cursor_offset as usize;
        let following_tail = tail_chars(&visible_tail, cursor_offset);
        if following_tail.chars().count() != cursor_offset {
            return Err("cursor offset exceeds daemon buffered suffix".to_string());
        }

        let mut expected_suffix = String::with_capacity(original.len() + following_tail.len());
        expected_suffix.push_str(original);
        expected_suffix.push_str(&following_tail);
        Ok(self.preflight(
            buffer,
            expected_suffix,
            DaemonMutationPolicy::AutomaticDestructive,
            DaemonInputObservation::for_input_isolation(input_isolated),
        ))
    }

    fn preflight<'buf>(
        &self,
        buffer: &'buf WordBuffer,
        suffix: impl Into<String>,
        policy: DaemonMutationPolicy,
        input_observation: DaemonInputObservation,
    ) -> DaemonMutationPreflight<'a, 'buf> {
        let expected = expected_buffered_suffix(self.expected_context.clone(), suffix);
        let lease = DaemonMutationLease::new(expected, policy);
        DaemonMutationPreflight::new(lease, self.observer, buffer, input_observation)
    }
}

impl DaemonInputObservation {
    pub(crate) fn for_input_isolation(input_isolated: bool) -> Self {
        if input_isolated {
            Self::ExclusiveInputObserved
        } else {
            Self::Unobservable {
                reason: "input_stream_not_exclusive",
            }
        }
    }

    fn is_exclusive_input(self) -> bool {
        matches!(self, Self::ExclusiveInputObserved)
    }

    fn name(self) -> &'static str {
        match self {
            Self::ExclusiveInputObserved => "exclusive_input_observed",
            Self::Unobservable { .. } => "unobservable",
        }
    }
}

impl DaemonMutationLease {
    pub(crate) fn new(expected: DaemonBufferedSuffix, policy: DaemonMutationPolicy) -> Self {
        Self {
            expected,
            policy,
            consumed: false,
        }
    }

    fn validate(
        &self,
        observer: DaemonTextContextObserver<'_>,
        current_suffix: &str,
        input_observation: DaemonInputObservation,
    ) -> Result<(), String> {
        if self.policy == DaemonMutationPolicy::AutomaticDestructive
            && !input_observation.is_exclusive_input()
        {
            let reason = match input_observation {
                DaemonInputObservation::Unobservable { reason } => reason,
                DaemonInputObservation::ExclusiveInputObserved => "exclusive_input_observed",
            };
            return Err(format!(
                "automatic destructive edit requires exclusive input observation, got {} ({reason})",
                input_observation.name()
            ));
        }
        if observer.field_identity != self.expected.context.field_identity.as_deref() {
            return Err("stale field identity".to_string());
        }
        if current_suffix != self.expected.suffix {
            return Err(format!(
                "stale daemon buffered suffix: expected {:?}, current {:?}",
                self.expected.suffix, current_suffix
            ));
        }

        let current_fingerprint = buffered_suffix_fingerprint(
            observer.field_identity,
            self.expected.context.field_epoch,
            current_suffix,
        );
        if current_fingerprint != self.expected.fingerprint {
            return Err(format!(
                "stale daemon buffered suffix fingerprint: expected {}, current {}",
                self.expected.fingerprint, current_fingerprint
            ));
        }

        let focused = match observer.grab_focus {
            Some(watch) => observer.field_identity.is_some_and(|id| watch.current(id)),
            None => crate::focus_guard::observed_window_still_focused(observer.field_identity),
        };
        if !focused {
            observer.revoke_if_current(self.expected.context.field_epoch);
            return Err("stale field identity".to_string());
        }
        // This load is deliberately last: input exclusivity does not prove pointer/focus stability.
        let current_epoch = observer.field_epoch();
        if current_epoch != self.expected.context.field_epoch {
            return Err(format!(
                "stale field epoch: expected {}, current {}",
                self.expected.context.field_epoch, current_epoch
            ));
        }
        Ok(())
    }
}

impl<'obs, 'buf> DaemonMutationPreflight<'obs, 'buf> {
    pub(crate) fn new(
        lease: DaemonMutationLease,
        observer: DaemonTextContextObserver<'obs>,
        buffer: &'buf WordBuffer,
        input_observation: DaemonInputObservation,
    ) -> Self {
        Self {
            lease,
            observer,
            buffer,
            input_observation,
        }
    }

    pub(crate) fn validate_current(&self) -> Result<(), String> {
        if self.lease.consumed {
            return Err("mutation lease already consumed".to_string());
        }
        self.validate_observed_state()
    }

    pub(crate) fn consume(&mut self) -> Result<(), String> {
        if self.lease.consumed {
            return Err("mutation lease already consumed".to_string());
        }
        self.lease.consumed = true;
        self.validate_observed_state()
    }

    fn validate_observed_state(&self) -> Result<(), String> {
        let Some(visible_tail) = self
            .buffer
            .visible_tail_text(lay::word_buffer::MAX_REPLACE_WORDS)
        else {
            return Err("no daemon buffered suffix available for mutation preflight".to_string());
        };
        let current_suffix = tail_chars(&visible_tail, self.lease.expected.suffix.chars().count());
        self.lease
            .validate(self.observer, &current_suffix, self.input_observation)
    }
}

pub(crate) fn expected_buffered_suffix(
    context: DaemonTextContext,
    suffix: impl Into<String>,
) -> DaemonBufferedSuffix {
    DaemonBufferedSuffix::new(context, suffix.into())
}

fn buffered_suffix_fingerprint(
    field_identity: Option<&str>,
    field_epoch: u64,
    suffix: &str,
) -> u64 {
    let mut hasher = DefaultHasher::new();
    field_identity.hash(&mut hasher);
    field_epoch.hash(&mut hasher);
    suffix.hash(&mut hasher);
    hasher.finish()
}

fn tail_chars(text: &str, char_count: usize) -> String {
    let mut chars = text.chars().rev().take(char_count).collect::<Vec<_>>();
    chars.reverse();
    chars.into_iter().collect()
}

#[cfg(test)]
#[test]
fn cached_niri_identity_is_not_enough_to_consume_an_edit() {
    // No compositor or application can have this identity. The old snapshot
    // and epoch still agree, as they do between Space and a delayed result.
    let id = "niri-window:0:0:0:0";
    let epoch = AtomicU64::new(4);
    let observer = DaemonTextContextObserver::new(Some(id), &epoch);
    let lease = DaemonMutationLease::new(
        DaemonBufferedSuffix::new(DaemonTextContext::new(Some(id.into()), 4), "abc ".into()),
        DaemonMutationPolicy::AutomaticDestructive,
    );
    let error = lease
        .validate(
            observer,
            "abc ",
            DaemonInputObservation::ExclusiveInputObserved,
        )
        .expect_err("a matching buffer cannot certify the receiving window");
    assert_eq!(error, "stale field identity");
}

// The next daemon batch can see A again even when a pending correction
// already encountered another receiver. It must start with an empty tail.
#[cfg(test)]
#[test]
fn niri_failed_focus_check_revokes_only_the_pending_field_before_return() {
    use crate::daemon_state::DaemonLoopState;
    let id = "niri-window:0:0:0:0";
    let mut state = DaemonLoopState::new(&lay::config::LayConfig::default(), false, false);
    state.switch_window_input_state(Some(id.into()));
    state.switch_field_context_epoch(4);
    state.buffer.push(lay::keyboard::KeyEvent {
        keycode: evdev::KeyCode::KEY_A.code(),
        shift: false,
        layout_is_ru: false,
    });
    let epoch = AtomicU64::new(4);
    let observer = DaemonTextContextObserver::new(Some(id), &epoch);
    let observed = DaemonTextObservation::new(DaemonTextContext::new(Some(id.into()), 4), observer);
    {
        let mut pending = observed.automatic_destructive_preflight(&state.buffer, "a", true);
        assert!(pending.consume().is_err());
    }
    assert_eq!(epoch.load(Ordering::Acquire), 5);
    assert!(state.switch_field_context_epoch(epoch.load(Ordering::Acquire)));
    assert!(state.buffer.what_to_replay(1).is_none());
    // An old callback cannot invalidate a newer receiver.
    epoch.store(11, Ordering::Release);
    let lease = DaemonMutationLease::new(
        DaemonBufferedSuffix::new(observed.expected_context.clone(), "a".into()),
        DaemonMutationPolicy::AutomaticDestructive,
    );
    assert!(lease
        .validate(
            observer,
            "a",
            DaemonInputObservation::ExclusiveInputObserved
        )
        .is_err());
    assert_eq!(epoch.load(Ordering::Acquire), 11);
}
