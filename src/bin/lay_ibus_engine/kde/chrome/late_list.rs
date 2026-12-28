//! A collapsed search combobox may expand after publication. A filtered
//! event wakes a fresh, read-only snapshot. No event payload is an edit.
use super::super::{bounded, bus, observer, AdmissionToken, LayIbusEngine, NativeFieldIdentity};
use crate::output::EngineOutput;
use crate::window_interaction::desktop::kde;
use std::sync::Arc;
use std::time::{Duration, Instant};

const BUDGET: Duration = Duration::from_millis(32);

fn trace(stage: &'static str, outcome: &'static str) {
    if crate::trace::enabled() {
        crate::trace::record(
            serde_json::json!({
                "kind": "ibus_kde_search_list", "stage": stage, "outcome": outcome
            })
            .to_string(),
        );
    }
}

pub(crate) struct CollapsedList {
    bus: zbus::Connection,
    field: NativeFieldIdentity,
    token: AdmissionToken,
    lease: u64,
    focus: u64,
    layout: u64,
    epoch: u64,
}

impl CollapsedList {
    pub(super) fn new(
        engine: &LayIbusEngine,
        token: AdmissionToken,
        bus: zbus::Connection,
        field: NativeFieldIdentity,
    ) -> Self {
        Self {
            bus,
            field,
            token,
            lease: engine.client_context.runtime_owner_lease_identity,
            focus: engine.client_context.focus_serial,
            layout: engine.layout_gesture.layout_generation,
            epoch: engine.committed_tail.epoch,
        }
    }

    fn current(&self, engine: &LayIbusEngine) -> bool {
        engine.config.active_layout_backend() == lay::desktop::LayoutBackend::Kde
            && !engine.config.kde_allow_competing_hints
            && !engine.atomic.active
            && !engine.content_is_sensitive()
            && !engine.has_proven_terminal_input()
            && engine.client_context.content_purpose != crate::engine::IBUS_INPUT_PURPOSE_TERMINAL
            && engine.composition.auxiliary_visible
            && engine.live_context_token().as_ref() == Some(&self.token)
            && engine.client_context.runtime_owner_lease_identity == self.lease
            && engine.client_context.focus_serial == self.focus
            && engine.layout_gesture.layout_generation == self.layout
            && engine.committed_tail.epoch == self.epoch
            && engine
                .client_context
                .native_document_binding
                .as_ref()
                .is_none_or(|b| b.is_current(engine) && self.field.continues_from(b.identity()))
    }

    async fn expanded(&self) -> bool {
        let until = Instant::now() + BUDGET;
        let observed = bounded(until, async {
            let window = kde::observe_focused_window_until(until)?;
            if !kde::native_window_continues(&self.field.desktop, &window)
                || !crate::kde::chrome::supports_native_prefix(window.pid)
                || !matches!(
                    bus::chrome_search_list(window.clone(), Some(&self.field)).await?,
                    Some((true, _, _))
                )
            {
                return Ok(false);
            }
            let current = kde::observe_focused_window_until(until)?;
            Ok(kde::native_window_continues(&window, &current))
        })
        .await;
        match observed {
            Ok(visible) => visible,
            Err(reason) => {
                trace("observe", reason);
                false
            }
        }
    }

    pub(crate) fn arm(self, engine: &LayIbusEngine, output: &EngineOutput<'_, '_>) {
        let Some(connection) = output.connection().cloned() else {
            return;
        };
        let Ok(mut state) = engine.shared.lock() else {
            return;
        };
        if state.active_path.as_deref() != Some(engine.path.as_str()) {
            return;
        }
        let Some(view) = state.hint_view.as_mut() else {
            return;
        };
        if view.offer_revision(&engine.path).is_none() {
            return;
        }
        let path = engine.path.clone();
        let id = Arc::new(());
        let subscribed = Arc::clone(&id);
        let transport = connection.clone();
        let task = crate::transport_task::retain(
            &transport,
            async move {
                let events = match bounded(
                    Instant::now() + BUDGET,
                    bus::observe_expansion(&self.bus, &self.field),
                )
                .await
                {
                    Ok(events) => events,
                    Err(reason) => {
                        trace("subscribe", reason);
                        return;
                    }
                };
                trace("subscribe", "ready");
                let refresh = || async {
                    // Check once after subscribing to close the publication race.
                    // Further reads happen only on this field's expanded signal.
                    if !self.expanded().await {
                        trace("refresh", "not_expanded");
                        return true;
                    }
                    let Ok(iface) = connection
                        .object_server()
                        .interface::<_, LayIbusEngine>(path.as_str())
                        .await
                    else {
                        trace("refresh", "interface_lost");
                        return false;
                    };
                    let mut engine = iface.get_mut().await;
                    if !self.current(&engine) {
                        trace("refresh", "offer_changed");
                        return false;
                    }
                    let expanded = self.expanded().await;
                    if !self.current(&engine) {
                        trace("confirm", "offer_changed");
                        return false;
                    }
                    if !expanded {
                        // The list closed while waiting for the engine. A
                        // later expansion of this offer still needs the listener.
                        trace("confirm", "not_expanded");
                        return true;
                    }
                    let Some(_task) = engine.shared.lock().ok().and_then(|mut state| {
                        if state.active_path.as_deref() != Some(path.as_str()) {
                            return None;
                        }
                        state.hint_view.as_mut()?.take_popup(&path, &subscribed)
                    }) else {
                        trace("confirm", "revision_changed");
                        return false;
                    };
                    engine.withdraw_competing_hint();
                    if let Some(Ok(())) = engine.publish_inline_hint(String::new(), false).await {
                        engine.composition.auxiliary_visible = false;
                        trace("withdraw", "hidden");
                    } else {
                        trace("withdraw", "publication_failed");
                    }
                    false
                };
                if refresh().await {
                    observer::watch_changes(events, refresh).await;
                }
            },
            "lay-kde-search-popup",
        );
        view.track_popup(id, task);
        trace("arm", "tracked");
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::tests::observed_native_engine_with_completeness;
    use super::*;
    use crate::context_admission::WordCompleteness;

    #[test]
    fn late_list_may_withdraw_only_the_live_offer_on_its_own_field() {
        let (mut engine, binding) =
            observed_native_engine_with_completeness(WordCompleteness::UnknownStart);
        engine.composition.auxiliary_visible = true;
        let watch = CollapsedList::new(
            &engine,
            engine.live_context_token().unwrap(),
            binding.connection.clone(),
            binding.identity.clone(),
        );
        assert!(watch.current(&engine));
        engine.config.kde_allow_competing_hints = true;
        assert!(!watch.current(&engine));
        engine.config.kde_allow_competing_hints = false;
        engine.config.layout_backend = "gnome".into();
        assert!(!watch.current(&engine));
        engine.config.layout_backend = "kde".into();
        engine.composition.auxiliary_visible = false;
        assert!(!watch.current(&engine));
        engine.composition.auxiliary_visible = true;
        engine.client_context.focus_serial += 1;
        assert!(!watch.current(&engine));
        engine.client_context.focus_serial -= 1;
        engine.layout_gesture.layout_generation += 1;
        assert!(!watch.current(&engine));
        engine.layout_gesture.layout_generation -= 1;
        engine.committed_tail.epoch += 1;
        assert!(!watch.current(&engine));
        engine.committed_tail.epoch -= 1;
        assert!(watch.current(&engine));
        let mut other = binding;
        other.identity.field = "/other".try_into().unwrap();
        engine.client_context.native_document_binding = Some(other);
        assert!(!watch.current(&engine));
        engine.client_context.native_document_binding = None;
        engine.context_token = None;
        assert!(!watch.current(&engine));
    }
}
