use lay::config::LayConfig;
use lay::desktop::LayoutBackend;
use lay::text_backend::TextBackendPreference;
use std::sync::OnceLock;
#[cfg(not(test))]
use std::{
    sync::Mutex,
    time::{Duration, Instant, SystemTime},
};

use super::{detect_auto_layout_backend_hint, ENTER_AUTOCORRECT_EXPERIMENT_ENV};

#[path = "config_runtime/nanda.rs"]
mod nanda;
pub(super) use nanda::active_nanda_wave_options;

static AUTO_LAYOUT_BACKEND_HINT: OnceLock<Option<LayoutBackend>> = OnceLock::new();

#[cfg(not(test))]
const CONFIG_CACHE_CHECK_INTERVAL: Duration = Duration::from_millis(250);

#[cfg(not(test))]
struct CachedLayConfig {
    config: LayConfig,
    modified: Option<SystemTime>,
    checked_at: Instant,
}

#[cfg(not(test))]
static CONFIG_CACHE: OnceLock<Mutex<CachedLayConfig>> = OnceLock::new();

fn current_config() -> LayConfig {
    #[cfg(test)]
    {
        // Binary tests link the library without its `cfg(test)` isolation.
        // Mutating the process policy here would leak compact IME authority
        // into every later test in the same process.
        LayConfig::load()
    }
    #[cfg(not(test))]
    {
        let cache = CONFIG_CACHE.get_or_init(|| {
            Mutex::new(CachedLayConfig {
                config: LayConfig::load(),
                modified: config_modified_at(),
                checked_at: Instant::now(),
            })
        });
        let mut cache = cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if cache.checked_at.elapsed() < CONFIG_CACHE_CHECK_INTERVAL {
            sync_hot_runtime(&cache.config);
            return cache.config.clone();
        }
        cache.checked_at = Instant::now();
        let modified = config_modified_at();
        if modified != cache.modified {
            cache.config = LayConfig::load();
            cache.modified = modified;
        }
        sync_hot_runtime(&cache.config);
        cache.config.clone()
    }
}

#[cfg(not(test))]
fn sync_hot_runtime(config: &LayConfig) {
    sync_hot_field_runtime(config);
}

#[cfg(not(test))]
fn sync_hot_field_runtime(config: &LayConfig) {
    lay::hot_field::set_process_policy(daemon_hot_field_policy(config));
}

#[cfg(not(test))]
fn config_modified_at() -> Option<SystemTime> {
    std::fs::metadata(lay::config::config_path())
        .and_then(|metadata| metadata.modified())
        .ok()
}

pub(super) fn active_replace_words() -> usize {
    current_config().active_replace_words()
}

pub(super) fn active_typing_assist_words() -> usize {
    current_config().active_typing_assist_words()
}

pub(super) fn active_layout_backend() -> LayoutBackend {
    let config = current_config();
    let backend = config.active_layout_backend();
    let configured = config.layout_backend.trim().to_ascii_lowercase();
    if configured != "auto" {
        return backend;
    }
    if let Some(hint) = *AUTO_LAYOUT_BACKEND_HINT.get_or_init(detect_auto_layout_backend_hint) {
        return hint;
    }
    backend
}

pub(super) fn active_text_backend() -> TextBackendPreference {
    current_config().active_text_backend()
}

#[cfg(not(test))]
pub(super) fn active_auto_replace() -> bool {
    let cfg = current_config();
    cfg.active_text_backend().daemon_owns_text_mutation() && cfg.auto_replace
}

#[cfg(not(test))]
pub(super) fn active_typing_assist() -> bool {
    let cfg = current_config();
    cfg.active_text_backend().daemon_owns_text_mutation() && cfg.typing_assist
}

pub(super) fn active_boundary_correction() -> bool {
    let cfg = current_config();
    daemon_boundary_correction_active(&cfg)
}

fn daemon_boundary_correction_active(cfg: &LayConfig) -> bool {
    cfg.active_text_backend().daemon_owns_text_mutation()
        && (cfg.auto_replace || cfg.typing_assist || cfg.auto_switch_layout)
}

pub(super) fn active_enter_autocorrect() -> bool {
    let cfg = current_config();
    let config_enabled =
        cfg.active_text_backend().daemon_owns_text_mutation() && cfg.enter_autocorrect;
    let env_value = std::env::var(ENTER_AUTOCORRECT_EXPERIMENT_ENV).ok();
    active_enter_autocorrect_from_env(config_enabled, env_value.as_deref())
}

pub(super) fn active_enter_autocorrect_from_env(
    config_enabled: bool,
    env_value: Option<&str>,
) -> bool {
    config_enabled
        && env_value.is_none_or(|value| {
            matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            )
        })
}

pub(super) fn active_auto_switch_layout() -> bool {
    current_config().auto_switch_layout
}

#[cfg(not(test))]
pub(super) fn active_correction_safety() -> lay::config::CorrectionSafety {
    current_config().active_correction_safety()
}

pub(super) fn active_learning_log() -> bool {
    current_config().debug_action_log
        && current_config().learning_log
        && daemon_input_retention_allowed()
}

pub(super) fn daemon_input_retention_allowed() -> bool {
    // Raw shadow input has no bound privacy fact in IME mode. Personalized
    // feedback then belongs to the admitted IME owner, not this raw buffer.
    daemon_hot_field_policy(&current_config()).allows_full_nanda_authority()
}

pub(super) fn active_nanda_trace() -> bool {
    let cfg = current_config();
    daemon_nanda_trace_active(&cfg)
}

pub(super) fn active_nanda_precognition() -> bool {
    let cfg = current_config();
    daemon_precognition_trace_active(&cfg)
}

fn daemon_nanda_trace_active(cfg: &LayConfig) -> bool {
    // Runtime action logs remain under debug_action_log. Full NANDA wave trace
    // is heavier: in IME mode it belongs to lay-ibus-engine, not the daemon.
    cfg.debug_action_log && daemon_hot_field_policy(cfg).allows_full_nanda_authority()
}

fn daemon_precognition_trace_active(cfg: &LayConfig) -> bool {
    // IME owns live precognition display and timing. The daemon may keep this
    // trace path only for non-IME experiments, otherwise it loads a second
    // NANDA wave route on key/space events.
    cfg.nanda_precognition && daemon_nanda_trace_active(cfg)
}

#[cfg(not(test))]
pub(super) fn active_nanda_autocorrect() -> bool {
    let cfg = current_config();
    daemon_nanda_autocorrect_active(&cfg)
}

fn daemon_nanda_autocorrect_active(cfg: &LayConfig) -> bool {
    cfg.active_text_backend().daemon_owns_text_mutation() && cfg.nanda_autocorrect
}

fn daemon_hot_field_policy(cfg: &LayConfig) -> lay::hot_field::HotFieldPolicy {
    lay::hot_field::HotFieldPolicy::daemon_for_text_backend(cfg.active_text_backend())
}

#[cfg(not(test))]
pub(super) fn active_typing_assist_pipeline_for_auto_replace(
    context: &str,
) -> Vec<lay::config::TypingAssistRuleConfig> {
    let cfg = current_config();
    let safety = cfg.active_correction_safety();
    lay::typing_context::typing_assist_pipeline_for_context_with_layout(
        cfg.auto_replace,
        cfg.auto_switch_layout,
        safety,
        &cfg.typing_assist_pipeline,
        context,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_reads_do_not_mutate_process_hot_field_authority() {
        let original = lay::hot_field::process_policy();

        let _ = current_config();

        assert_eq!(lay::hot_field::process_policy(), original);
    }

    #[test]
    fn ime_backend_does_not_enable_daemon_precognition_trace() {
        let cfg = LayConfig {
            text_backend: "ime".to_string(),
            debug_action_log: true,
            nanda_precognition: true,
            ..LayConfig::default()
        };

        assert!(!daemon_precognition_trace_active(&cfg));
    }

    #[test]
    fn ime_backend_does_not_enable_heavy_daemon_wave_trace() {
        let cfg = LayConfig {
            text_backend: "ime".to_string(),
            debug_action_log: true,
            ..LayConfig::default()
        };

        assert!(!daemon_nanda_trace_active(&cfg));
    }

    #[test]
    fn runtime_backends_use_compact_nanda_without_full_reference_authority() {
        for text_backend in ["ime", "auto"] {
            let cfg = LayConfig {
                text_backend: text_backend.to_string(),
                nanda_autocorrect: true,
                ..LayConfig::default()
            };
            assert!(!daemon_nanda_autocorrect_active(&cfg));
            assert!(!daemon_hot_field_policy(&cfg).allows_full_nanda_authority());
        }
    }

    #[test]
    fn direct_ime_owners_disable_daemon_text_decisions() {
        for (auto_replace, typing_assist, auto_switch_layout) in [
            (true, false, false),
            (false, true, false),
            (false, false, true),
        ] {
            let cfg = LayConfig {
                text_backend: "uinput".to_string(),
                auto_replace,
                typing_assist,
                auto_switch_layout,
                ..LayConfig::default()
            };
            assert!(daemon_boundary_correction_active(&cfg));
        }

        let disabled = LayConfig {
            text_backend: "uinput".to_string(),
            auto_replace: false,
            typing_assist: false,
            auto_switch_layout: false,
            ..LayConfig::default()
        };
        assert!(!daemon_boundary_correction_active(&disabled));

        for text_backend in ["ime", "auto"] {
            let cfg = LayConfig {
                text_backend: text_backend.to_string(),
                auto_replace: true,
                typing_assist: true,
                enter_autocorrect: true,
                nanda_autocorrect: true,
                ..LayConfig::default()
            };

            assert!(!cfg.active_text_backend().daemon_owns_text_mutation());
            assert!(!daemon_boundary_correction_active(&cfg));
            assert!(!daemon_nanda_autocorrect_active(&cfg));
        }
    }

    #[test]
    fn uinput_backend_can_keep_daemon_precognition_trace_explicitly() {
        let cfg = LayConfig {
            text_backend: "uinput".to_string(),
            debug_action_log: true,
            nanda_precognition: true,
            ..LayConfig::default()
        };

        assert!(daemon_precognition_trace_active(&cfg));
    }

    #[test]
    fn uinput_backend_can_keep_heavy_daemon_wave_trace_explicitly() {
        let cfg = LayConfig {
            text_backend: "uinput".to_string(),
            debug_action_log: true,
            ..LayConfig::default()
        };

        assert!(daemon_nanda_trace_active(&cfg));
    }

    #[test]
    fn uinput_backend_can_keep_full_daemon_nanda_autocorrect_explicitly() {
        let cfg = LayConfig {
            text_backend: "uinput".to_string(),
            nanda_autocorrect: true,
            ..LayConfig::default()
        };

        assert!(daemon_hot_field_policy(&cfg).allows_full_nanda_authority());
    }
}
