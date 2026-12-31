//! lay — конвертер раскладки клавиатуры.
//!
//! Двухрежимная логика:
//! 1. Словарная конвертация US ↔ RU (микросекунды, детерминированно).
//! 2. Гибридный smart/model-режим включается явно через `--smart`.

mod voice;

use clap::{Parser, ValueEnum};
use std::io::{self, IsTerminal, Read, Write};
use std::process;

use lay::{config, correction_core, dict, llm, typing_assist, typing_context};

#[derive(Parser, Debug)]
#[command(
    name = "lay",
    group(clap::ArgGroup::new("analysis").args(["explain_correct", "restore_word", "compare_candidate_routes"])),
    version,
    about = "Keyboard layout switcher and typing helper"
)]
struct Args {
    #[command(flatten)]
    voice: voice::VoiceOptions,

    #[arg(
        long,
        exclusive = true,
        help = "Проверить настройки подсказок без ввода текста"
    )]
    hint_status: bool,

    #[arg(
        long,
        exclusive = true,
        help = "Очистить журнал последних действий Lay"
    )]
    clear_recent_actions: bool,

    /// Текст для конвертации (если пусто — читаем stdin, буфер или выделение).
    text: Vec<String>,

    /// Читать из/писать в буфер обмена.
    #[arg(short, long, conflicts_with = "text")]
    clipboard: bool,

    /// Перевести выделенный текст и положить результат в буфер обмена.
    #[arg(long, conflicts_with_all = [
        "clipboard", "text", "smart", "explain_correct", "restore_word",
        "compare_candidate_routes"
    ])]
    selection: bool,

    /// Принудительно использовать LLM (даже если словарь дал хороший результат).
    #[arg(short, long, conflicts_with_all = ["no_llm", "analysis"])]
    smart: bool,

    /// Не использовать LLM ни при каких условиях.
    #[arg(long)]
    no_llm: bool,

    /// Legacy option: сохранён для совместимости, в простом режиме LLM не включается автоматически.
    #[arg(long, default_value_t = 0.7)]
    threshold: f32,

    /// Печатать какой метод сработал.
    #[arg(short, long)]
    verbose: bool,

    /// Объяснить решение автокоррекции after-space для текста.
    #[arg(long)]
    explain_correct: bool,

    /// Восстановить одно испорченное слово через общий correction core.
    #[arg(long)]
    restore_word: bool,

    /// Явно выбрать route для correction core explain/restore.
    #[arg(long, value_enum, requires = "analysis")]
    candidate_route: Option<CandidateRouteArg>,

    /// Сравнить `full-wave` против выбранного route на одном и том же входе.
    #[arg(long)]
    compare_candidate_routes: bool,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, ValueEnum)]
enum CandidateRouteArg {
    #[value(alias = "l2-field-shadow")]
    CanonicalL2Field,
    FullWave,
}

impl CandidateRouteArg {
    fn into_route(self) -> correction_core::CandidateReadoutRoute {
        match self {
            Self::CanonicalL2Field => correction_core::CandidateReadoutRoute::CanonicalL2Field,
            Self::FullWave => correction_core::CandidateReadoutRoute::FullWave,
        }
    }
}

fn write_text(text: &str) {
    write_output(format_args!("{text}"));
}

fn write_output(args: std::fmt::Arguments<'_>) {
    let mut out = io::stdout().lock();
    if let Err(error) = out.write_fmt(args).and_then(|_| out.flush()) {
        // A consumer such as head may intentionally close the pipe early.
        if error.kind() != io::ErrorKind::BrokenPipe {
            eprintln!("Не удалось записать stdout ({error})");
            process::exit(1);
        }
    }
}

fn hint_config() -> io::Result<config::LayConfig> {
    let path = config::config_path();
    match std::fs::read(&path) {
        // Serde also accepts positional arrays for structs, including [] for
        // a defaulted profile. The configuration file must be a JSON object.
        Ok(data) if data.iter().find(|c| !c.is_ascii_whitespace()) != Some(&b'{') => Err(
            io::Error::new(io::ErrorKind::InvalidData, "ожидался объект настроек Lay"),
        ),
        Ok(data) => serde_json::from_slice(&data)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "повреждён профиль Lay")),
        Err(error)
            if error.kind() == io::ErrorKind::NotFound
                && std::env::var_os(config::CONFIG_PATH_ENV).is_none()
                && !path.is_symlink() =>
        {
            Ok(config::LayConfig::default())
        }
        Err(error) => Err(error),
    }
}

fn main() {
    let args = Args::parse();

    if args.voice.requested() {
        if let Err(message) = args.voice.run() {
            eprintln!("{message}");
            process::exit(1);
        }
        return;
    }

    if args.clear_recent_actions {
        if let Err(error) = lay::action_log::clear_recent_actions() {
            eprintln!("Не удалось очистить журнал Lay ({error})");
            process::exit(1);
        }
        return;
    }

    if args.hint_status {
        let config = hint_config().unwrap_or_else(|error| {
            eprintln!("Не удалось проверить настройки подсказок ({error})");
            process::exit(1);
        });
        let status = if config.active_nanda_precognition() {
            "enabled"
        } else if !config.active_text_backend().should_try_ime() {
            "fast-input"
        } else if !config.nanda_precognition {
            "prediction-off"
        } else {
            "weights-zero"
        };
        write_text(&format!("{status}\n"));
        return;
    }

    let clipboard_output = args.clipboard || args.selection;
    let text = if clipboard_output {
        match read_clipboard(args.selection) {
            Ok(t) => t,
            Err(e) => {
                if args.selection {
                    eprintln!("⚠ не удалось прочитать выделенный текст: {e}");
                } else {
                    eprintln!("⚠ не удалось прочитать буфер: {e}");
                }
                process::exit(1);
            }
        }
    } else if !args.text.is_empty() {
        args.text.join(" ")
    } else if io::stdin().is_terminal() {
        eprintln!(
            "Использование: lay <текст>  |  lay --clipboard  |  lay --selection  |  echo '...' | lay"
        );
        process::exit(1);
    } else {
        let mut s = String::new();
        if let Err(error) = io::stdin().read_to_string(&mut s) {
            eprintln!("Не удалось прочитать stdin ({error})");
            process::exit(1);
        }
        s
    };

    if text.trim().is_empty() {
        if args.selection {
            eprintln!("⚠ выделение не содержит текста");
            process::exit(1);
        }
        if args.restore_word || args.explain_correct || args.compare_candidate_routes {
            eprintln!("Для анализа требуется непустой текст.");
            process::exit(2);
        }
        if !clipboard_output {
            write_text(&text);
        }
        return;
    }

    if args.explain_correct {
        let cfg = config::LayConfig::load();
        let route = selected_candidate_route(
            &args,
            correction_core::CandidateReadoutRoute::live_default(),
        );
        let explanation = explain_typing_assist_like_runtime(&text, &cfg);
        print_typing_explanation(&explanation);
        print_nanda_explanation(&text, &cfg, route);
        print_correction_core_explanation(&text, &cfg, route);
        return;
    }

    if args.compare_candidate_routes {
        let cfg = config::LayConfig::load();
        let target_route = selected_candidate_route(
            &args,
            correction_core::CandidateReadoutRoute::live_default(),
        );
        let report = compare_candidate_routes(&text, &cfg, target_route);
        let report = serde_json::to_string_pretty(&report).expect("serialize compare report");
        write_text(&report);
        write_text("\n");
        return;
    }

    if args.restore_word {
        let cfg = config::LayConfig::load();
        let route = selected_candidate_route(
            &args,
            correction_core::CandidateReadoutRoute::live_default(),
        );
        let words = text
            .lines()
            .map(str::trim)
            .filter(|word| !word.is_empty())
            .collect::<Vec<_>>();
        if words.is_empty()
            || words
                .iter()
                .any(|word| word.split_whitespace().count() != 1)
        {
            eprintln!("--restore-word принимает одно слово или поток из одного слова на строку");
            process::exit(2);
        }

        let mut restored_words = Vec::with_capacity(words.len());
        for word in words {
            let (restored, source) = restore_word(word, &cfg, route);
            if args.verbose {
                eprintln!("[{source}] {word:?} -> {restored:?}");
            }
            restored_words.push(restored);
        }
        write_text(&restored_words.join("\n"));
        return;
    }

    let (result, method) = convert(&text, &args);

    if clipboard_output {
        if let Err(e) = write_clipboard(&result) {
            eprintln!("⚠ не удалось записать в буфер: {e}");
            process::exit(1);
        }
        if args.verbose {
            eprintln!("[{method}] {text:?} → {result:?}");
        } else {
            eprintln!("✓ в буфере обмена ({method})");
        }
    } else {
        if args.verbose {
            eprintln!("[{method}]");
        }
        write_text(&result);
        if text.ends_with('\n') && !result.ends_with('\n') {
            write_text("\n");
        }
    }
}

fn explain_typing_assist_like_runtime(
    text: &str,
    cfg: &config::LayConfig,
) -> typing_assist::TypingAssistExplanation {
    let pipeline = typing_context::typing_assist_pipeline_for_context(
        cfg.auto_replace,
        active_typing_safety(cfg),
        &cfg.typing_assist_pipeline,
        text,
    );
    let whole = explain_typing_assist_runtime(text, cfg, &pipeline);
    if whole.output.is_some() {
        return whole;
    }

    for word_count in [2, 1] {
        if let Some(explanation) = explain_completed_tail(text, cfg, word_count) {
            return explanation;
        }
    }

    whole
}

fn explain_completed_tail(
    text: &str,
    cfg: &config::LayConfig,
    word_count: usize,
) -> Option<typing_assist::TypingAssistExplanation> {
    let (leading, core, trailing) = typing_assist::split_edge_whitespace(text);
    let segments = typing_assist::split_ws_segments(core);
    if segments.len() < 3 {
        return None;
    }

    let mut suffix_start = core.len();
    let mut non_ws_seen = 0;
    for (segment, is_ws) in segments.iter().rev() {
        suffix_start -= segment.len();
        if !is_ws {
            non_ws_seen += 1;
            if non_ws_seen == word_count {
                break;
            }
        }
    }
    if non_ws_seen != word_count {
        return None;
    }

    let mut suffix = String::new();
    suffix.push_str(leading);
    suffix.push_str(&core[suffix_start..]);
    suffix.push_str(trailing);

    let pipeline = typing_context::typing_assist_pipeline_for_context(
        cfg.auto_replace,
        active_typing_safety(cfg),
        &cfg.typing_assist_pipeline,
        text,
    );
    let explanation = explain_typing_assist_runtime(&suffix, cfg, &pipeline);
    explanation.output.is_some().then_some(explanation)
}

fn active_typing_safety(cfg: &config::LayConfig) -> config::CorrectionSafety {
    cfg.active_correction_safety()
}

fn selected_candidate_route(
    args: &Args,
    default: correction_core::CandidateReadoutRoute,
) -> correction_core::CandidateReadoutRoute {
    args.candidate_route
        .map(CandidateRouteArg::into_route)
        .unwrap_or(default)
}

fn compare_candidate_routes(
    text: &str,
    cfg: &config::LayConfig,
    target_route: correction_core::CandidateReadoutRoute,
) -> serde_json::Value {
    let inputs = comparison_inputs(text);
    let samples = inputs
        .iter()
        .map(|input| compare_candidate_routes_for_input(input, cfg, target_route))
        .collect::<Vec<_>>();
    let surface_diverged = samples
        .iter()
        .filter(|sample| sample["selected_surface_diverged"].as_bool() == Some(true))
        .count();
    let gate_diverged = samples
        .iter()
        .filter(|sample| sample["selected_gate_diverged"].as_bool() == Some(true))
        .count();
    let provenance_diverged = samples
        .iter()
        .filter(|sample| sample["selected_provenance_diverged"].as_bool() == Some(true))
        .count();
    let surface_identical = samples.len().saturating_sub(surface_diverged);
    serde_json::json!({
        "kind": "candidate_route_compare",
        "reference_route": route_name(correction_core::CandidateReadoutRoute::compare_reference()),
        "target_route": route_name(target_route),
        "sample_count": samples.len(),
        "selected_surface_diverged": surface_diverged,
        "selected_surface_identical": surface_identical,
        "selected_gate_diverged": gate_diverged,
        "selected_provenance_diverged": provenance_diverged,
        "samples": samples,
    })
}

fn comparison_inputs(text: &str) -> Vec<String> {
    let lines = text
        .lines()
        .map(str::to_string)
        .filter(|line| !line.trim().is_empty())
        .collect::<Vec<_>>();
    if lines.is_empty() || (lines.len() == 1 && !text.contains('\n')) {
        vec![text.to_string()]
    } else {
        lines
    }
}

fn compare_candidate_routes_for_input(
    input: &str,
    cfg: &config::LayConfig,
    target_route: correction_core::CandidateReadoutRoute,
) -> serde_json::Value {
    let compact = resolve_with_route(
        input,
        cfg,
        correction_core::CandidateReadoutRoute::compare_reference(),
    );
    let target = resolve_with_route(input, cfg, target_route);
    let compact_selected = compact.selected.as_ref();
    let target_selected = target.selected.as_ref();
    let selected_surface_diverged = selected_surface_diverged(compact_selected, target_selected);
    let selected_gate_diverged = selected_gate_diverged(compact_selected, target_selected);
    let selected_provenance_diverged =
        selected_provenance_diverged(compact_selected, target_selected);
    serde_json::json!({
        "input": input,
        "input_class": compact.event.input_class.as_str(),
        "selected_surface_diverged": selected_surface_diverged,
        "selected_gate_diverged": selected_gate_diverged,
        "selected_provenance_diverged": selected_provenance_diverged,
        "reference": resolution_summary_json(
            correction_core::CandidateReadoutRoute::compare_reference(),
            &compact,
        ),
        "target": resolution_summary_json(target_route, &target),
    })
}

fn selected_surface_diverged(
    left: Option<&correction_core::UnifiedCorrectionCandidate>,
    right: Option<&correction_core::UnifiedCorrectionCandidate>,
) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => left.replacement != right.replacement,
        (None, None) => false,
        _ => true,
    }
}

fn selected_gate_diverged(
    left: Option<&correction_core::UnifiedCorrectionCandidate>,
    right: Option<&correction_core::UnifiedCorrectionCandidate>,
) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => {
            left.gate.action != right.gate.action
                || left.gate.reason != right.gate.reason
                || left.error_class != right.error_class
        }
        (None, None) => false,
        _ => true,
    }
}

fn selected_provenance_diverged(
    left: Option<&correction_core::UnifiedCorrectionCandidate>,
    right: Option<&correction_core::UnifiedCorrectionCandidate>,
) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => {
            left.source != right.source || left.source_id != right.source_id
        }
        (None, None) => false,
        _ => true,
    }
}

fn restore_word(
    word: &str,
    cfg: &config::LayConfig,
    route: correction_core::CandidateReadoutRoute,
) -> (String, &'static str) {
    let completed = format!("{word} ");
    let resolution = correction_core::resolve_text_correction(correction_core::CorrectionRequest {
        text: &completed,
        lexical_authority_frame: None,
        auto_replace: true,
        typing_assist: true,
        auto_switch_layout: true,
        correction_safety: active_typing_safety(cfg),
        typing_assist_pipeline: &cfg.typing_assist_pipeline,
        nanda_autocorrect: true,
        nanda_candidate_route: route,
        nanda_wave_options: cfg.active_nanda_wave_options(),
        mode: correction_core::CorrectionMode::NandaOnly,
    });

    match resolution.selected {
        Some(candidate) => (candidate.replacement.trim().to_string(), "correction-core"),
        None => (word.to_string(), "keep"),
    }
}

fn resolve_with_route(
    text: &str,
    cfg: &config::LayConfig,
    route: correction_core::CandidateReadoutRoute,
) -> correction_core::CorrectionResolution {
    correction_core::resolve_text_correction(correction_core::CorrectionRequest {
        text,
        lexical_authority_frame: None,
        auto_replace: true,
        typing_assist: true,
        auto_switch_layout: true,
        correction_safety: active_typing_safety(cfg),
        typing_assist_pipeline: &cfg.typing_assist_pipeline,
        nanda_autocorrect: true,
        nanda_candidate_route: route,
        nanda_wave_options: cfg.active_nanda_wave_options(),
        mode: correction_core::CorrectionMode::NandaOnly,
    })
}

fn resolution_summary_json(
    route: correction_core::CandidateReadoutRoute,
    resolution: &correction_core::CorrectionResolution,
) -> serde_json::Value {
    serde_json::json!({
        "route": route_name(route),
        "candidate_count": resolution.candidates.len(),
        "scoreboard": {
            "total_candidates": resolution.scoreboard.total_candidates,
            "apply_candidates": resolution.scoreboard.apply_candidates,
            "suggest_only_candidates": resolution.scoreboard.suggest_only_candidates,
            "keep_original_candidates": resolution.scoreboard.keep_original_candidates,
            "veto_candidates": resolution.scoreboard.veto_candidates,
        },
        "selected": resolution.selected.as_ref().map(candidate_summary_json),
        "candidates": resolution
            .candidates
            .iter()
            .map(candidate_summary_json)
            .collect::<Vec<_>>(),
    })
}

fn candidate_summary_json(
    candidate: &correction_core::UnifiedCorrectionCandidate,
) -> serde_json::Value {
    serde_json::json!({
        "replacement": candidate.replacement,
        "source": format!("{:?}", candidate.source),
        "source_id": candidate.source_id,
        "error_class": candidate.error_class.as_str(),
        "gate_action": format!("{:?}", candidate.gate.action),
        "gate_reason": candidate.gate.reason,
    })
}

fn route_name(route: correction_core::CandidateReadoutRoute) -> &'static str {
    match route {
        correction_core::CandidateReadoutRoute::CanonicalL2Field => "canonical-l2-field",
        correction_core::CandidateReadoutRoute::FullWave => "full-wave",
    }
}

fn explain_typing_assist_runtime(
    text: &str,
    cfg: &config::LayConfig,
    pipeline: &[config::TypingAssistRuleConfig],
) -> typing_assist::TypingAssistExplanation {
    typing_assist::explain_typing_assist_with_pipeline(text, cfg.auto_switch_layout, pipeline)
}

macro_rules! report_line {
    ($($arg:tt)*) => {
        write_output(format_args!("{}\n", format_args!($($arg)*)))
    };
}

fn print_typing_explanation(explanation: &typing_assist::TypingAssistExplanation) {
    report_line!("original: {:?}", explanation.original);
    report_line!("core: {:?}", explanation.core);
    report_line!("allow_layout_auto: {}", explanation.allow_layout_auto);
    report_line!("rules:");

    for eval in &explanation.evaluations {
        let status = if !eval.enabled {
            "disabled".to_string()
        } else if let Some(reason) = &eval.rejected {
            format!("rejected: {reason}")
        } else {
            "accepted".to_string()
        };

        if let Some(candidate) = &eval.candidate {
            report_line!(
                "  {} priority={} {} -> {:?} score={:.3}",
                eval.id,
                eval.priority,
                status,
                candidate.replacement,
                candidate.score.total
            );
        } else {
            report_line!("  {} priority={} {}", eval.id, eval.priority, status);
        }
    }

    match &explanation.chosen {
        Some(chosen) => report_line!(
            "chosen: {} -> {:?} score={:.3}",
            chosen.rule_id,
            chosen.replacement,
            chosen.score.total
        ),
        None => report_line!("chosen: none"),
    }
    match (&explanation.second, explanation.margin) {
        (Some(second), Some(margin)) => report_line!(
            "second: {} -> {:?} score={:.3} margin={:.3}",
            second.rule_id,
            second.replacement,
            second.score.total,
            margin
        ),
        (None, Some(margin)) => report_line!("second: none margin={margin:.3}"),
        _ => {}
    }
    if let Some(confidence) = explanation.confidence(1.0) {
        report_line!("confidence: {confidence:?}");
    }
    match &explanation.output {
        Some(output) => report_line!("output: {:?}", output),
        None => report_line!("output: none"),
    }
}

fn print_nanda_explanation(
    text: &str,
    cfg: &config::LayConfig,
    route: correction_core::CandidateReadoutRoute,
) {
    if !cfg.nanda_autocorrect {
        report_line!("nanda: disabled");
        return;
    }
    let resolution = correction_core::resolve_text_correction(correction_core::CorrectionRequest {
        text,
        lexical_authority_frame: None,
        auto_replace: cfg.auto_replace,
        typing_assist: cfg.typing_assist,
        auto_switch_layout: cfg.auto_switch_layout,
        correction_safety: active_typing_safety(cfg),
        typing_assist_pipeline: &cfg.typing_assist_pipeline,
        nanda_autocorrect: cfg.nanda_autocorrect,
        nanda_candidate_route: route,
        nanda_wave_options: cfg.active_nanda_wave_options(),
        mode: correction_core::CorrectionMode::NandaOnly,
    });
    report_line!(
        "nanda: candidates={} apply={} suggest={} veto={}",
        resolution.scoreboard.total_candidates,
        resolution.scoreboard.apply_candidates,
        resolution.scoreboard.suggest_only_candidates,
        resolution.scoreboard.veto_candidates
    );
    match &resolution.selected {
        Some(candidate) => report_line!(
            "nanda: transition-apply {:?} source={} gate={:?}/{}",
            candidate.replacement,
            candidate.source_id,
            candidate.gate.action,
            candidate.gate.reason
        ),
        None => report_line!("nanda: transition-keep"),
    }
}

fn print_correction_core_explanation(
    text: &str,
    cfg: &config::LayConfig,
    route: correction_core::CandidateReadoutRoute,
) {
    let resolution = correction_core::resolve_text_correction(correction_core::CorrectionRequest {
        text,
        lexical_authority_frame: None,
        auto_replace: cfg.auto_replace,
        typing_assist: cfg.typing_assist,
        auto_switch_layout: cfg.auto_switch_layout,
        correction_safety: active_typing_safety(cfg),
        typing_assist_pipeline: &cfg.typing_assist_pipeline,
        nanda_autocorrect: cfg.nanda_autocorrect,
        nanda_candidate_route: route,
        nanda_wave_options: cfg.active_nanda_wave_options(),
        mode: correction_core::live_correction_mode(cfg.nanda_autocorrect),
    });

    report_line!("correction_core:");
    report_line!(
        "  input_class={} word={:?}",
        resolution.event.input_class.as_str(),
        resolution.event.current_word
    );
    if resolution.candidates.is_empty() {
        report_line!("  candidates: none");
    } else {
        report_line!("  candidates:");
        for candidate in &resolution.candidates {
            report_line!(
                "    source={:?}:{} class={} gate={:?}/{} -> {:?}",
                candidate.source,
                candidate.source_id,
                candidate.error_class.as_str(),
                candidate.gate.action,
                candidate.gate.reason,
                candidate.replacement
            );
        }
    }
    match &resolution.selected {
        Some(candidate) => report_line!(
            "  selected: {:?}:{} -> {:?}",
            candidate.source,
            candidate.source_id,
            candidate.replacement
        ),
        None => report_line!("  selected: none"),
    }
}

fn convert(text: &str, args: &Args) -> (String, &'static str) {
    let direction = dict::detect_direction(text);
    let dict_result = dict::convert(text, direction);

    if args.no_llm {
        return (dict_result, "dict");
    }

    if args.smart {
        return match llm::convert_hybrid(text, &dict_result) {
            Ok(Some(result)) => (result, "llm-hybrid"),
            _ => (dict_result, "dict-fallback"),
        };
    }

    (dict_result, "dict")
}

fn read_clipboard(selection: bool) -> Result<String, Box<dyn std::error::Error>> {
    let mut cb = arboard::Clipboard::new()?;
    if selection {
        #[cfg(target_os = "linux")]
        {
            use arboard::{GetExtLinux, LinuxClipboardKind};
            return Ok(cb.get().clipboard(LinuxClipboardKind::Primary).text()?);
        }
        #[cfg(not(target_os = "linux"))]
        return Err("чтение выделения поддерживается в Linux".into());
    }
    Ok(cb.get_text()?)
}

#[cfg(target_os = "linux")]
fn write_clipboard(text: &str) -> Result<(), Box<dyn std::error::Error>> {
    use std::process::{Command, Stdio};

    // X11 clipboard data belongs to its owner. The installed xclip
    // continues serving requests after the Lay command returns.
    let mut child = Command::new("xclip")
        .args(["-selection", "clipboard", "-in", "-silent"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| {
            if error.kind() == io::ErrorKind::NotFound {
                io::Error::new(error.kind(), "Установите xclip для записи в буфер")
            } else {
                error
            }
        })?;
    let written = child
        .stdin
        .take()
        .expect("xclip stdin is piped")
        .write_all(text.as_bytes());
    let status = child.wait()?;
    written?;
    if !status.success() {
        return Err(format!("xclip завершился с ошибкой ({status})").into());
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn write_clipboard(text: &str) -> Result<(), Box<dyn std::error::Error>> {
    let mut cb = arboard::Clipboard::new()?;
    cb.set_text(text.to_string())?;
    Ok(())
}
