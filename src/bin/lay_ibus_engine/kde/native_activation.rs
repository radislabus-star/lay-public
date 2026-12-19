//! A bridge read can take the slot between FocusInId and its activation marker.
use super::{
    before_deadline, AdapterError, ContextAdmissionAdapter, ContextAdmissionObserver, FenceKind,
    HeaderKey, IngressDisposition, PendingFenceState, TicketId,
};
use crate::protocol::IBUS_FACTORY_PATH;
use lay::desktop::LayoutBackend;
use std::sync::atomic::Ordering;
use std::time::Instant;

impl ContextAdmissionAdapter {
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
