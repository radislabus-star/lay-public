//! XRDP cannot grab an exclusive local keyboard. A stock entry that
//! confirms the whole owned tail can use the existing native range executor
//! after an independent field read. An IBus echo alone never grants a range.
use crate::engine::LayIbusEngine;
use crate::managed::ManualEntry;

fn entry_label(label: &str) -> Option<ManualEntry> {
    if label.starts_with("gtk3-im:") {
        return Some(ManualEntry::Gtk3);
    }
    if label == "QIBusInputContext" {
        return Some(ManualEntry::Qt6);
    }
    let program = label.strip_prefix("gtk4-im:")?;
    (!program.trim().is_empty() && !program.contains(char::is_control)).then_some(ManualEntry::Gtk4)
}

impl LayIbusEngine {
    pub(crate) fn kde_manual_entry(&self) -> Option<ManualEntry> {
        let receipt = self.client_context.focus_receipt.as_deref()?;
        let (_, client) = receipt.split_once('\u{1f}')?;
        let kind = entry_label(client)?;
        self.kde_gtk_manual_client().then_some(kind)
    }

    pub(crate) fn kde_gtk_manual_client(&self) -> bool {
        self.stock_pair_client()
            && std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("x11")
            && std::env::var_os("XRDP_SESSION").is_some_and(|id| !id.is_empty())
    }
}

#[test]
fn xrdp_entry_module_is_a_single_label_not_a_substring() {
    for (client, kind) in [
        ("gtk3-im:gedit", Some(ManualEntry::Gtk3)),
        ("gtk4-im:gnome-text-editor", Some(ManualEntry::Gtk4)),
        ("QIBusInputContext", Some(ManualEntry::Qt6)),
        ("QIBusInputContext:gedit", None),
        ("gtk4-im:", None),
        ("gtk4-im: ", None),
        ("gtk4-im:app\u{1f}gtk3-im:gedit", None),
        ("embedded:gtk4-im:app", None),
        ("qt", None),
    ] {
        assert_eq!(entry_label(client), kind, "{client:?}");
    }
}
