//! KDE terminal qualification; actual input/edit authority stays common.
use crate::trace;
#[path = "terminal/geometry.rs"]
mod geometry;
use geometry::Cursor;
pub(in crate::window_interaction) use geometry::TerminalDisplay;

impl crate::engine::LayIbusEngine {
    /// Some native terminals advertise SurroundingText but never supply it.
    /// A real callback or an exact refresh contract always takes precedence.
    /// The caller still has to prove every character in the current word.
    pub(crate) fn kde_terminal_can_use_observed_keys(&self) -> bool {
        let context = &self.client_context;
        context.surrounding_text_supported
            && !context.surrounding_text_callback_observed
            && context.surrounding_text_snapshot.is_none()
            && !context.exact_surrounding_refresh_available
            && context.native_document_binding.is_none()
            && self.config.active_layout_backend() == lay::desktop::LayoutBackend::Kde
            && (self.config.auto_replace
                || (self.config.auto_switch_layout && self.config.fragment_layout_autoflip))
            && self.uses_native_terminal_input()
            && self.terminal_committed_tail_executor_available()
    }

    /// Observe the existing native literal path; never emit or admit text here.
    pub(crate) fn observe_kde_native_terminal_input_mode(&mut self, ch: char) {
        if self.config.active_layout_backend() != lay::desktop::LayoutBackend::Kde
            || !self.uses_native_terminal_input()
            || !self.composition.buffer.is_empty()
        {
            return;
        }
        self.note_kde_terminal_key_cell(ch);
        // Native keys enter the terminal literally, even if KDE's group and
        // the selected IBus factory differ. Keep the existing decoder in step
        // with that observed script, without switching factories mid-word.
        let mut literal = [0; 4];
        let mode = lay::keyboard::preferred_layout_for_text(
            ch.encode_utf8(&mut literal),
            self.layout_gesture.layout_is_ru,
        );
        self.set_layout_is_ru(mode);
    }
}

pub(in crate::window_interaction) fn native_terminal_focus_purpose_supported(purpose: u32) -> bool {
    // GTK/VTE reports TERMINAL even when it advertises surrounding text.
    // This only permits the existing exact current-field focus probe.
    purpose == 0 || purpose == crate::window_interaction::IBUS_INPUT_PURPOSE_TERMINAL
}

fn terminal_cursor(observation: &crate::kde_focus::Observation) -> Option<Cursor> {
    // The canonical provider already authenticates KWin's owner, nonce,
    // lifetime and UUID. Its identity is not a title or a client hint.
    if observation.identity.is_empty() {
        return None;
    }
    let window = serde_json::from_str::<serde_json::Value>(&observation.info).ok()?;
    match (
        window.get("appId").and_then(|v| v.as_str()),
        window.get("wmClass").and_then(|v| v.as_str()),
    ) {
        // KWin can leave desktopFileName empty. A conflicting ID fails closed.
        (Some("" | "kitty" | "kitty.desktop"), Some("kitty")) => Some(Cursor::Kitty),
        (Some("" | "konsole" | "org.kde.konsole" | "org.kde.konsole.desktop"), Some("konsole"))
        | (
            Some("" | "org.gnome.Terminal" | "org.gnome.Terminal.desktop"),
            Some("gnome-terminal"),
        ) => Some(Cursor::Insertion),
        _ => None,
    }
}

#[cfg(test)]
pub(in crate::window_interaction) fn exact_kde_terminal_window(
    observation: &crate::kde_focus::Observation,
) -> bool {
    terminal_cursor(observation).is_some()
}

pub(in crate::window_interaction::desktop) fn editor_window_until(
    deadline: std::time::Instant,
) -> Option<(super::super::FocusedWindow, bool)> {
    let observed = crate::kde_focus::read_with_deadline(deadline, false).ok()?;
    if terminal_cursor(&observed)? != Cursor::Kitty {
        return None;
    }
    let host = super::super::FocusedWindow::from_info(observed.identity, &observed.info)?;
    Some((
        host,
        super::super::terminal_editor::line_title(&observed.info)?,
    ))
}

pub(in crate::window_interaction::desktop) fn focused_window_is_native_terminal(
    context: &mut crate::window_interaction::ClientContextState,
) -> bool {
    context.kde_terminal_display = None;
    match crate::kde_focus::read() {
        Ok(observation) => {
            let cursor = terminal_cursor(&observation);
            if cursor == Some(Cursor::Kitty) {
                context.terminal_editor_host =
                    Some(super::super::terminal_editor::EditorHost::kitty(
                        super::super::FocusedWindow::from_info(
                            observation.identity,
                            &observation.info,
                        ),
                    ));
            }
            context.kde_terminal_display =
                cursor.map(|cursor| TerminalDisplay::new(context.focus_serial, cursor));
            let matches = context.kde_terminal_display.is_some();
            trace::record(format!(
                r#"{{"kind":"ibus_terminal_focus_probe","source":"kwin","matches":{matches}}}"#,
            ));
            matches
        }
        Err(error) => {
            trace::record(
                serde_json::json!({
                    "kind": "ibus_terminal_focus_probe",
                    "source": "kwin",
                    "error": error.to_string(),
                })
                .to_string(),
            );
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::exact_kde_terminal_window;

    fn observed(app: &str, class: &str) -> crate::kde_focus::Observation {
        crate::kde_focus::Observation {
            identity: "current-kwin-window".into(),
            info: serde_json::json!({"appId": app, "wmClass": class, "pid": 42}).to_string(),
        }
    }

    #[test]
    fn gtk_vte_qualification_accepts_coherent_terminal_metadata() {
        for app in ["", "org.gnome.Terminal", "org.gnome.Terminal.desktop"] {
            assert!(exact_kde_terminal_window(&observed(app, "gnome-terminal")));
        }
    }

    #[test]
    fn gtk_vte_qualification_keeps_other_clients_and_empty_receipts_closed() {
        for app in [
            "kitty",
            "org.kde.konsole",
            "firefox",
            "google-chrome.desktop",
        ] {
            assert!(!exact_kde_terminal_window(&observed(app, "gnome-terminal")));
        }
        for class in [
            "",
            "gnome-terminal-server",
            "Gnome-terminal",
            "terminal",
            "firefox",
            "kitty",
        ] {
            assert!(!exact_kde_terminal_window(&observed(
                "org.gnome.Terminal",
                class
            )));
        }
        let mut missing = observed("", "gnome-terminal");
        missing.identity.clear();
        assert!(!exact_kde_terminal_window(&missing));
        for info in [
            "{}",
            "{",
            r#"{"wmClass":"gnome-terminal"}"#,
            r#"{"appId":"","wmClass":null}"#,
        ] {
            assert!(!exact_kde_terminal_window(&crate::kde_focus::Observation {
                identity: "current-kwin-window".into(),
                info: info.into(),
            }));
        }
    }
}
