//! Select presentation from the same resolved desktop as layout/focus adapters.
//! This module formats proposals; it never grants text-edit authority.
use lay::desktop::LayoutBackend;
use zbus::Variant as Value;

use crate::text::HintStyle;

#[path = "display/refresh.rs"]
mod refresh;
pub(crate) use refresh::SessionAppearance;

/// Present with a confirmed style, including an explicit return to the
/// desktop default even when the input frame still carries legacy brackets.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct SavedAppearance(pub(crate) Option<lay::config::ImeHintStyle>);

/// Registration, late registration and update describe the same InputMode.
/// The label advertises a decoder. It never grants a layout or text operation.
#[derive(Clone, Copy)]
pub(crate) struct InputModeLabel {
    pub(crate) is_ru: bool,
    pub(crate) indicator: bool,
}

impl InputModeLabel {
    pub(crate) fn for_backend(is_ru: bool, backend: LayoutBackend) -> Self {
        Self {
            is_ru,
            indicator: backend == LayoutBackend::Gnome,
        }
    }
}

impl crate::engine::LayIbusEngine {
    pub(crate) fn input_mode_label(&self, is_ru: bool) -> InputModeLabel {
        InputModeLabel::for_backend(is_ru, self.config.active_layout_backend())
    }

    pub(crate) fn hint_appearance(&self) -> Option<lay::config::ImeHintStyle> {
        match self.client_context.saved_appearance.as_deref() {
            Some(saved) => saved.0,
            None => self.config.hint_appearance(),
        }
    }

    pub(crate) fn current_hint_style(&self) -> HintStyle {
        appearance_style(&self.config, self.hint_appearance())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CompletionPresentation {
    Inline,
    Auxiliary,
}

// Preserve the actual pre-refactor serializer for unmodified desktop backends.
// Keep this independent of future KDE and GNOME presentation changes.
const OTHER_BACKEND_HINT_STYLE: HintStyle = HintStyle {
    foreground: Some(0x000000),
    background: Some(0xffffff),
    auxiliary_underline: Some(0),
    preedit_underline: 0,
};

pub(crate) fn completion_presentation(backend: LayoutBackend) -> CompletionPresentation {
    match backend {
        LayoutBackend::Gnome => crate::gnome::display::COMPLETION_PRESENTATION,
        LayoutBackend::Kde => crate::kde::display::COMPLETION_PRESENTATION,
        LayoutBackend::Niri | LayoutBackend::X11 => CompletionPresentation::Auxiliary,
    }
}

/// KDE keeps an observed typed prefix out of the displayed composition.
/// Other backends retain their established literal-preedit presentation.
pub(crate) fn commits_observed_literal_prefix(backend: LayoutBackend) -> bool {
    backend == LayoutBackend::Kde
}

fn hint_style(backend: LayoutBackend) -> HintStyle {
    match backend {
        LayoutBackend::Kde => crate::kde::display::HINT_STYLE,
        LayoutBackend::Gnome => crate::gnome::display::HINT_STYLE,
        LayoutBackend::Niri | LayoutBackend::X11 => OTHER_BACKEND_HINT_STYLE,
    }
}

impl From<LayoutBackend> for HintStyle {
    fn from(backend: LayoutBackend) -> Self {
        hint_style(backend)
    }
}

impl From<&lay::config::LayConfig> for HintStyle {
    fn from(config: &lay::config::LayConfig) -> Self {
        appearance_style(config, config.hint_appearance())
    }
}

fn appearance_style(
    config: &lay::config::LayConfig,
    appearance: Option<lay::config::ImeHintStyle>,
) -> HintStyle {
    let Some(profile) = appearance else {
        return hint_style(config.active_layout_backend());
    };
    let underline = u32::from(profile.paint.underline);
    HintStyle {
        foreground: profile.inline_foreground(),
        background: profile.paint.background,
        auxiliary_underline: Some(underline),
        preedit_underline: underline,
    }
}

pub(crate) fn make_hint_ibus_text(style: impl Into<HintStyle>, text: String) -> Value<'static> {
    crate::text::make_hint_ibus_text(text, style.into())
}

pub(crate) fn make_preedit_ibus_text(
    style: impl Into<HintStyle>,
    text: String,
    suggestion_start: u32,
) -> Value<'static> {
    crate::text::make_preedit_ibus_text(text, suggestion_start, style.into())
}

#[cfg(test)]
#[path = "display/tests.rs"]
mod tests;
