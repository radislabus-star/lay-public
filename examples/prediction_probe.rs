//! Measure the shared, normal-safety word gate under a private test profile.
//! One request per line: left context, TAB, prefix. No label reaches the model.
use lay::config::{publish_runtime_config, LayConfig};
use lay::hot_field::{set_process_policy, HotFieldPolicy};
use lay::typing_cpu::{LiveCompletionRequest, LiveCompletionScene, TypingCpu};
use std::io::{self, BufRead, Write};
use std::time::{Duration, Instant};

fn rss_kib() -> (u64, u64) {
    let status = std::fs::read_to_string("/proc/self/status").expect("Linux process status");
    let kib = |key| {
        status
            .lines()
            .find(|line| line.starts_with(key))
            .and_then(|line| line.split_whitespace().nth(1))
            .and_then(|v| v.parse().ok())
            .expect("KiB")
    };
    (kib("VmRSS:"), kib("VmHWM:"))
}

fn main() -> io::Result<()> {
    assert_eq!(
        std::env::args_os().count(),
        1,
        "the release has a single predictor"
    );
    let config = LayConfig {
        text_backend: "ime".into(),
        nanda_precognition: true,
        correction_safety: "normal".into(),
        ..LayConfig::default()
    };
    set_process_policy(HotFieldPolicy::ime());
    publish_runtime_config(&config);
    // Use the ordinary preflight worker so no first word is a hidden warmup.
    let before = rss_kib();
    let started = Instant::now();
    assert!(TypingCpu::warm_ime_corrections());
    TypingCpu::refresh_usage_memory_for_live_worker();
    let warm_us = started.elapsed().as_micros();
    let common = rss_kib();
    let mut count = 0u64;
    let mut output = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let (context_prefix, partial) = line.split_once('\t').expect("context TAB prefix");
        assert!((1..=18).contains(&partial.chars().count()));
        assert!(partial.chars().all(|c| matches!(c, 'а'..='я' | 'ё')));
        let request = LiveCompletionRequest {
            context_prefix,
            partial,
            max_suffix_chars: 16,
            active_composition: true,
            allow_short_lexical: true,
            limit: 12,
        };
        if count == 0 {
            assert!(
                !request.prediction_ready(),
                "correction startup loaded the predictor"
            );
            let begin = Instant::now();
            TypingCpu::warm_word_prediction(&config);
            while !request.prediction_ready() {
                assert!(
                    begin.elapsed() < Duration::from_secs(30),
                    "prediction unavailable"
                );
                std::thread::sleep(Duration::from_millis(1));
            }
            eprintln!(
                "probe {}",
                serde_json::json!({"predictor":"V10L22",
                "common_us":warm_us,"ready_us":begin.elapsed().as_micros(),
                "before_kib":before,"common_kib":common,"ready_kib":rss_kib()})
            );
        }
        let now = Instant::now();
        let reply =
            TypingCpu::live_completion_readout_for_scene(request, LiveCompletionScene::General);
        let ns = now.elapsed().as_nanos();
        let t = reply.timing;
        let mut choices = Vec::new();
        for candidate in &reply.candidates {
            assert!(!candidate.replacement);
            assert!(!candidate.suffix.is_empty());
            assert_eq!(
                candidate.surface.strip_prefix(partial),
                Some(candidate.suffix.as_str())
            );
            assert!(candidate.suffix.chars().count() <= 16);
            choices.push((&candidate.surface, candidate.source));
        }
        {
            assert!(choices
                .iter()
                .all(|(_, source)| *source == "V10L22Completion"));
            assert_eq!(
                (t.field_producer_count, t.l11_us, t.productive_v90_us),
                (0, 0, 0)
            );
        }
        serde_json::to_writer(
            &mut output,
            &(
                ns,
                t.cache_hit,
                t.field_producer_count,
                t.l11_us,
                t.productive_v90_us,
                choices,
                projected_choices(&reply),
            ),
        )?;
        writeln!(output)?;
        count += 1;
    }
    output.flush()?;
    assert!(count > 0);
    // Do not fault in the optional package while measuring the zero profile.
    let end_kib = rss_kib();
    let model_sha256 = lay::nanda_wave::embedded_prediction_sha256();
    eprintln!(
        "probe {}",
        serde_json::json!({"count":count,"end_kib":end_kib,"model_sha256":model_sha256})
    );
    Ok(())
}

// Projection on a new neutral frame. A live client can retain a previous selection.
fn projected_choices(reply: &lay::typing_cpu::LiveCompletionReadout) -> Vec<(&str, &'static str)> {
    use lay::typing_cpu::{
        select_ime_candidate_proposals, ImeCandidateProposal, ImeCandidateReadoutRequest,
        ImeCandidateSource,
    };

    let words: Vec<_> = reply.candidates.iter().filter(|c| !c.replacement).collect();
    let proposals: Vec<_> = words
        .iter()
        .enumerate()
        .map(|(i, c)| {
            ImeCandidateProposal::new(c.suffix.clone(), c.score, ImeCandidateSource::L2Completion)
                .with_authority_order(i)
        })
        .collect();
    let projected = select_ime_candidate_proposals(ImeCandidateReadoutRequest {
        proposals: &proposals,
        limit: proposals.len(),
    });
    let selected: Vec<_> = projected
        .iter()
        .map(|p| {
            let word = words[p.authority_order.expect("L2 order")];
            assert_eq!(p.suffix, word.suffix);
            (word.surface.as_str(), word.source)
        })
        .collect();
    assert_eq!(
        selected.first().map(|p| p.0),
        words.first().map(|w| w.surface.as_str())
    );
    selected
}
