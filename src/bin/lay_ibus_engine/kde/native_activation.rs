//! A bridge read can take the slot between FocusInId and its activation marker.
use super::{
    before_deadline, AdapterError, ContextAdmissionAdapter, ContextAdmissionObserver,
    ContextAdmissionReducer, ContextKey, EnginePath, FenceKind, HeaderKey, IngressDisposition,
    PendingFenceState, Sequence, TicketId, TicketKind, TicketStatus,
};
use crate::protocol::IBUS_FACTORY_PATH;
use lay::desktop::LayoutBackend;
use std::sync::atomic::Ordering;
use std::time::Instant;

impl ContextAdmissionAdapter {
    // Called with pending and reducer locked. Only register the same handoff.
    // The bridge keeps its slot. Its token cannot be issued while a transfer
    // is pending, and arm_kde_native_fence waits for release before arming.
    pub(super) fn kde_transfer_behind_bridge(
        &self,
        pending: &PendingFenceState,
        reducer: &ContextAdmissionReducer<Sequence>,
        target: &EnginePath,
        context: Option<&ContextKey>,
        focus: Sequence,
    ) -> bool {
        matches!(pending.kind, FenceKind::Bridge { .. })
            && pending.ready_token.is_none()
            && !self.shared.cancelled.load(Ordering::Acquire)
            && reducer.request.is_none()
            && reducer.ticket.as_ref().is_some_and(|ticket| {
                ticket.kind == TicketKind::Factory
                    && ticket.status == TicketStatus::Pending
                    && ticket.target_path.as_ref() == Some(target)
                    && ticket.target_focus_position.is_none()
                    && ticket.focus_out_position.is_some_and(|blur| blur < focus)
                    && ticket.revocation_at_open == reducer.revocation_generation()
                    && context == Some(&ticket.source_activation.context)
            })
            && self.shared.stamps.is_current_focus(target.as_str(), &focus)
    }

    // A marker can arrive after another FocusInId was observed but before
    // its callback can confirm the context. A marker alone is not a grant.
    pub(super) fn kde_bridge_focus_unconfirmed(
        &self,
        reducer: &ContextAdmissionReducer<Sequence>,
        pending: &PendingFenceState,
    ) -> bool {
        let Some(ticket) = reducer.ticket.as_ref() else {
            return false;
        };
        let Some(position) = ticket.confirmed_bridge_focus else {
            return false;
        };
        let FenceKind::Acquisition {
            ref target_path,
            request,
        } = pending.kind
        else {
            return false;
        };
        reducer.request.as_ref().is_some_and(|current| {
            current.generation == request
                && current.nonce == pending.nonce
                && current.target == super::RequestTarget::Transfer(ticket.id)
        }) && (Instant::now() >= pending.deadline
            || !self
                .shared
                .stamps
                .is_current_focus(target_path.as_str(), &position))
    }

    pub(super) async fn arm_kde_native_fence(
        &self,
        pending: PendingFenceState,
    ) -> Result<(), AdapterError> {
        loop {
            // Subscribe first. Taking or expiring a bridge may race this check.
            let changed = self.shared.changed.listen();
            if self.shared.cancelled.load(Ordering::Acquire) {
                return Err(AdapterError::Cancelled);
            }
            if Instant::now() >= pending.deadline {
                return Err(AdapterError::Timeout);
            }
            // Only the normal arm operation can install the original request.
            // It revalidates the nonce, target and revocation on every wakeup.
            match self.arm_fence(pending.clone()) {
                Err(AdapterError::Busy) => {}
                result => return result,
            }
            {
                let slot = self
                    .shared
                    .pending
                    .lock()
                    .map_err(|_| AdapterError::Denied)?;
                match slot.as_ref().map(|holder| &holder.kind) {
                    None => continue,
                    Some(FenceKind::Acquisition { .. }) => return Err(AdapterError::Busy),
                    Some(FenceKind::Bridge { .. }) => {}
                }
            }
            before_deadline(
                async {
                    changed.await;
                    Ok(())
                },
                pending.deadline,
            )
            .await?;
        }
    }
}

// Plasma XRDP can send two consecutive CreateEngine requests for one
// switch. Only remember the preceding authenticated reservation, never a
// grant or text. The ordered observer consumes this on *every* message.
#[derive(Default)]
pub(super) struct AdjacentFactories {
    last: Option<(u32, TicketId, Instant)>,
}

impl ContextAdmissionObserver {
    pub(crate) fn configure_factory_observation(&mut self, backend: LayoutBackend) {
        self.adjacent_factories = (backend == LayoutBackend::Kde
            && std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("x11")
            && std::env::var_os("XRDP_SESSION").is_some_and(|id| !id.is_empty()))
        .then(AdjacentFactories::default);
    }
}

impl AdjacentFactories {
    pub(super) fn take_previous(&mut self, header: &HeaderKey) -> Option<TicketId> {
        let (serial, id, deadline) = self.last.take()?;
        (header.path == IBUS_FACTORY_PATH
            && serial.checked_add(1) == Some(header.serial)
            && Instant::now() < deadline)
            .then_some(id)
    }

    pub(super) fn remember(
        &mut self,
        header: &HeaderKey,
        disposition: &IngressDisposition,
        deadline: Instant,
    ) {
        if let IngressDisposition::Factory { ticket, .. } = disposition {
            if header.path == IBUS_FACTORY_PATH {
                self.last = Some((header.serial, *ticket, deadline));
            }
        }
    }
}
