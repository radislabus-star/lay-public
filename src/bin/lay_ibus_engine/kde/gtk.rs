//! XRDP cannot grab an exclusive local keyboard. A stock GTK field that
//! confirms the whole owned tail can use the existing native range executor
//! after an independent field read. An IBus echo alone never grants a range.
use crate::engine::LayIbusEngine;

impl LayIbusEngine {
    pub(crate) fn kde_gtk_manual_client(&self) -> bool {
        self.stock_pair_client()
            && std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("x11")
            && std::env::var_os("XRDP_SESSION").is_some_and(|id| !id.is_empty())
    }
}
