//! A bridge read can take the slot between FocusInId and its activation marker.
use super::{before_deadline, AdapterError, ContextAdmissionAdapter, FenceKind, PendingFenceState};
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
