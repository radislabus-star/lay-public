//! Shared runtime configuration.
//!
//! The daemon, GNOME tray and future desktop frontends must use one config
//! schema. Keep the schema here instead of duplicating it in desktop-specific
//! adapters.

mod active;
mod defaults;
mod hint_style;
mod load;
mod pipeline;
mod runtime_flags;
mod types;
mod weights;

pub use crate::text_backend::TextBackendPreference;
pub use defaults::{default_typing_assist_pipeline, default_typing_assist_rules};
pub use hint_style::{HintPaint, ImeHintStyle};
pub(crate) use pipeline::sort_typing_assist_pipeline;
pub use pipeline::{
    normalize_typing_assist_pipeline, typing_assist_pipeline_for_auto_replace,
    typing_assist_pipeline_for_policy,
};
pub use runtime_flags::{
    publish_runtime_config, runtime_debug_action_log, runtime_fragment_layout_enabled,
    runtime_usage_learning_enabled,
};
pub use types::{CorrectionEngine, CorrectionSafety, LayConfig, TypingAssistRuleConfig};

pub const CONFIG_PATH: &str = ".config/lay/config.json";
pub const CONFIG_PATH_ENV: &str = "LAY_CONFIG_PATH";

pub fn config_path() -> std::path::PathBuf {
    if let Ok(path) = std::env::var(CONFIG_PATH_ENV) {
        return std::path::PathBuf::from(path);
    }
    let home = std::env::var("HOME").unwrap_or_default();
    std::path::PathBuf::from(home).join(CONFIG_PATH)
}

#[cfg(test)]
#[path = "config_tests.rs"]
mod tests;
