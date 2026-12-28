//! Presentation entrypoint used only by the selected KDE backend.
mod common;
mod gtk;

pub(crate) use gtk::GtkHintStyle;

pub(crate) use common::{COMPLETION_PRESENTATION, HINT_STYLE};

/// Read-only outcome of the existing bounded Plasma presentation sample.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum InlineOffer {
    #[default]
    Ordinary,
    FixedEditor,
    DeferToList,
}

pub(crate) fn stock_fixed_editor(exe: &std::path::Path) -> bool {
    matches!(exe.to_str(), Some("/usr/bin/kate" | "/usr/bin/kwrite"))
}

/// Plasma's inline view cannot place a native Wayland offer without a
/// desktop rectangle. A pending XIM projection has its own lifecycle.
pub(crate) fn requires_direct_placement(backend: lay::desktop::LayoutBackend) -> bool {
    backend == lay::desktop::LayoutBackend::Kde
        && std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("wayland")
}
