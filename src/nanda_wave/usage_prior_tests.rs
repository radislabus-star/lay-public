use super::*;

fn restoration_event(original: &str, proposal: &str) -> UsageEvent {
    UsageEvent::from_typing_memory_event(
        &TypingMemoryEvent::observed_manual_restoration(original, proposal)[0],
    )
}

#[test]
fn exact_restorations_need_three_distinct_episodes_in_hot_and_cold_memory() {
    let mut counts = UsageCounts::default();
    let mut hot = UsageHotState::default();
    for index in 1..=3 {
        let event = restoration_event("Хунлу", "Хунту");
        // Re-delivery cannot turn one correction into three confirmations.
        for _ in 0..3 {
            add_usage_event_count(&mut counts, &event);
            hot.apply_event(&event);
        }
        let cold = usage_snapshot_from_counts(counts.clone());
        let live = UsagePriorSnapshot {
            hot: Arc::new(hot.clone()),
        };
        for snapshot in [&cold, &live] {
            assert_eq!(snapshot.hot.restoration_count("хунлу"), index);
            assert_eq!(
                snapshot.changes_protected_word("Хунлу ", "Хунту "),
                index == 3
            );
        }
    }
    let snapshot = usage_snapshot_from_counts(counts);
    assert!(snapshot.changes_protected_word("ООО Хунлу ", "ООО Хунту "));
    assert!(!snapshot.changes_protected_word("Хунлу потм ", "Хунлу потом "));
    assert!(!snapshot.changes_protected_word("Хунлуб ", "Хунту "));
    assert!(!snapshot.changes_protected_word("Хунту ", "Хунлу "));
}

#[test]
fn restoration_votes_exclude_unconfirmed_nonexact_and_unbound_feedback() {
    let original = "Вербика";
    let proposal = "Вербина";
    let mut events = TypingMemoryEvent::observed_system_apply(
        original,
        proposal,
        TypingMemoryEvidenceSource::Autocorrect,
        TypingMemoryOperation::Replacement,
    );
    events.extend(TypingMemoryEvent::confirmed_user_correction(
        original,
        proposal,
        "Вербила",
        "replacement",
    ));
    events.extend(TypingMemoryEvent::accepted_ime("", original));
    events.extend(TypingMemoryEvent::typed_tail(original));
    for _ in 0..3 {
        events.extend(TypingMemoryEvent::reverted_system_apply(
            original,
            proposal,
            TypingMemoryEvidenceSource::Autocorrect,
            TypingMemoryOperation::Replacement,
        ));
    }
    let mut cold = UsageCounts::default();
    let mut hot = UsageHotState::default();
    for event in events.iter().map(UsageEvent::from_typing_memory_event) {
        assert!(restorations::restored_word(&event).is_none());
        for _ in 0..3 {
            add_usage_event_count(&mut cold, &event);
            hot.apply_event(&event);
        }
    }
    for variant in 0..4 {
        let mut event = restoration_event(original, proposal);
        match variant {
            0 => event.episode_id = None,
            1 => event.schema = None,
            2 => event.outcome = Some("censored".into()),
            _ => event.restoration_observed = false,
        }
        assert!(restorations::restored_word(&event).is_none());
    }
    assert!(cold.restored_words.is_empty());
    assert_eq!(hot.restoration_count("вербика"), 0);
}

#[test]
fn exact_user_restoration_receipt_protects_only_the_changed_word() {
    let events = TypingMemoryEvent::confirmed_user_correction(
        "в ООО Хунлу",
        "в ООО Хунту",
        "в ООО Хунлу",
        "typing-assist",
    );
    let mut counts = UsageCounts::default();
    for event in events.iter().map(UsageEvent::from_typing_memory_event) {
        add_usage_event_count(&mut counts, &event);
    }
    assert_eq!(counts.restored_words.len(), 1);
    assert_eq!(counts.restored_words["хунлу"].len(), 1);
}

#[test]
fn restoration_preferences_survive_journal_rotation_and_reload() {
    let directory = std::env::temp_dir().join(format!(
        "lay-restoration-preferences-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
    ));
    std::fs::create_dir(&directory).unwrap();
    let journal = directory.join("events.jsonl");
    let mut rows = Vec::new();
    for _ in 0..3 {
        rows.push(serde_json::to_string(&restoration_event("Хунлу", "Хунту")).unwrap());
    }
    let text = rows.join("\n");
    restorations::persist(&journal, &text).unwrap();
    restorations::persist(&journal, &text).unwrap();
    std::fs::write(&journal, "").unwrap();
    let mut counts = UsageCounts::default();
    restorations::merge(
        &mut counts.restored_words,
        restorations::load(&journal).unwrap(),
    );
    let reloaded = usage_snapshot_from_counts(compact_usage_counts_for_persist(&counts));
    assert_eq!(reloaded.hot.restoration_count("хунлу"), 3);
    assert!(reloaded.changes_protected_word("хунлу ", "хунту "));
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn learned_report_distinguishes_empty_history_from_failed_source() {
    use std::fs;
    use std::os::unix::fs::{symlink, DirBuilderExt};

    let dir = std::env::temp_dir().join(format!("lay-usage-report-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let journal = dir.join("events.jsonl");
    let missing = usage_memory_learned_report_from(Some(&journal), &UsageCounts::default());
    assert_eq!(missing["status"], "ok");
    assert_eq!(missing["summary"]["source_bytes"], 0);
    crate::private_file::write_private_text(&journal, "").unwrap();
    let empty = usage_memory_learned_report_from(Some(&journal), &UsageCounts::default());
    assert_eq!(empty["status"], "ok");
    assert_eq!(empty["summary"]["source_bytes"], 0);

    let row = "{\"ts\":1,\"kind\":\"typed\",\"word\":\"дождь\",\"context\":[]}\n";
    crate::private_file::write_private_text(&journal, row).unwrap();
    let mut counts = load_usage_event_counts_from(&journal, None).unwrap();
    let populated = usage_memory_learned_report_from(Some(&journal), &counts);
    assert_eq!(populated["status"], "ok");
    assert_eq!(populated["summary"]["source_bytes"], row.len() as u64);

    let alias = dir.join("other.jsonl");
    symlink(&journal, &alias).unwrap();
    let refused = usage_memory_learned_report_from(Some(&alias), &counts);
    assert_eq!(refused["status"], "unavailable");
    assert!(refused.get("summary").is_none());
    let preferences = restorations::path(&journal);
    crate::private_file::write_private_text(&preferences, "{").unwrap();
    load_usage_restoration_counts(&mut counts, &journal);
    assert!(counts.journal_unavailable);
    let unknown = usage_memory_learned_report_from(Some(&journal), &counts);
    assert_eq!(unknown["status"], "unavailable");
    assert!(unknown.get("summary").is_none());
    assert_eq!(fs::read_to_string(&journal).unwrap(), row);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn td586_unavailable_restorations_do_not_publish_empty_preferences() {
    use std::fs;
    use std::os::unix::fs::{symlink, DirBuilderExt, FileTypeExt};

    let dir = std::env::temp_dir().join(format!("lay-td586-prefs-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let events = dir.join("events.jsonl");
    let preferences = dir.join("user_word_restorations.json");
    let mut counts = UsageCounts::default();
    load_usage_restoration_counts(&mut counts, &events);
    assert!(!counts.journal_unavailable);
    assert!(counts.restored_words.is_empty());

    let rows = (0..3)
        .map(|_| serde_json::to_string(&restoration_event("Хунлу", "Хунту")).unwrap())
        .collect::<Vec<_>>()
        .join("\n");
    restorations::persist(&events, &rows).unwrap();
    load_usage_restoration_counts(&mut counts, &events);
    assert!(usage_snapshot_from_counts(counts.clone()).changes_protected_word("хунлу ", "хунту "));
    let saved = fs::read(&preferences).unwrap();
    let target = dir.join("reserved");
    fs::rename(&preferences, &target).unwrap();
    symlink(&target, &preferences).unwrap();
    load_usage_restoration_counts(&mut counts, &events);
    assert!(counts.journal_unavailable);
    assert!(usage_snapshot_from_counts(counts.clone()).changes_protected_word("хунлу ", "хунту "));
    assert!(restorations::persist(&events, &rows).is_err());
    assert_eq!(fs::read(&target).unwrap(), saved);

    fs::remove_file(&preferences).unwrap();
    assert!(std::process::Command::new("mkfifo")
        .args(["-m", "600"])
        .arg(&preferences)
        .status()
        .unwrap()
        .success());
    let (send, receive) = std::sync::mpsc::channel();
    let source = events.clone();
    let worker = std::thread::spawn(move || {
        let mut counts = UsageCounts::default();
        load_usage_restoration_counts(&mut counts, &source);
        assert!(counts.journal_unavailable);
        assert!(restorations::persist(&source, &rows).is_err());
        send.send(()).unwrap();
    });
    receive
        .recv_timeout(std::time::Duration::from_secs(3))
        .unwrap();
    worker.join().unwrap();
    assert!(fs::symlink_metadata(&preferences)
        .unwrap()
        .file_type()
        .is_fifo());

    fs::remove_file(&preferences).unwrap();
    fs::rename(&target, &preferences).unwrap();
    let mut restored = UsageCounts::default();
    load_usage_restoration_counts(&mut restored, &events);
    assert!(!restored.journal_unavailable);
    assert_eq!(restored.restored_words["хунлу"].len(), 3);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn restoration_preferences_serialize_concurrent_processes() {
    use std::process::{Child, Command, Stdio};
    use std::time::{Duration, Instant};
    const CHILD_ROOT: &str = "LAY_TEST_RESTORATION_CHILD_ROOT";
    if let Some(root) = std::env::var_os(CHILD_ROOT) {
        let directory = PathBuf::from(root);
        let index: usize = std::env::var("LAY_TEST_RESTORATION_CHILD_INDEX")
            .unwrap()
            .parse()
            .unwrap();
        std::fs::write(directory.join(format!("ready-{index}")), "ready").unwrap();
        let words = [
            ("Вербика", "Вербина"),
            ("Тарвис", "Тарсис"),
            ("Лунвек", "Лунбек"),
        ];
        let rows = [
            restoration_event("Хунлу", "Хунту"),
            restoration_event(words[index].0, words[index].1),
        ]
        .iter()
        .map(|event| serde_json::to_string(event).unwrap())
        .collect::<Vec<_>>()
        .join("\n");
        restorations::persist(&directory.join("events.jsonl"), &rows).unwrap();
        return;
    }
    struct Children(Vec<Child>);
    impl Drop for Children {
        fn drop(&mut self) {
            for child in &mut self.0 {
                if child.try_wait().ok().flatten().is_none() {
                    let _ = child.kill();
                }
                let _ = child.wait();
            }
        }
    }
    let directory = std::env::temp_dir().join(format!(
        "lay-restoration-processes-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&directory).unwrap();
    let journal = directory.join("events.jsonl");
    let lock = restorations::lock_preferences(&journal).unwrap();
    let mut children = Children(Vec::new());
    for index in 0..3 {
        children.0.push(Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "nanda_wave::usage_prior::tests::restoration_preferences_serialize_concurrent_processes"])
            .env(CHILD_ROOT, &directory).env("LAY_TEST_RESTORATION_CHILD_INDEX", index.to_string())
            .stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap());
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    while !(0..3).all(|index| directory.join(format!("ready-{index}")).exists()) {
        assert!(Instant::now() < deadline, "child readiness deadline");
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(100));
    for child in &mut children.0 {
        assert!(
            child.try_wait().unwrap().is_none(),
            "writer must wait for the process lock"
        );
    }
    drop(lock);
    while children
        .0
        .iter_mut()
        .any(|child| child.try_wait().unwrap().is_none())
    {
        assert!(Instant::now() < deadline, "child completion deadline");
        std::thread::sleep(Duration::from_millis(5));
    }
    for child in &mut children.0 {
        assert!(child.wait().unwrap().success());
    }
    let votes = restorations::load(&journal).unwrap();
    assert_eq!(votes["хунлу"].len(), 3);
    for word in ["вербика", "тарвис", "лунвек"] {
        assert_eq!(votes[word].len(), 1);
    }
    drop(children);
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn first_hot_readout_initializes_persisted_usage_memory_once() {
    let mut cache = UsageCache::default();
    let mut loads = 0;
    let readout_revision = super::super::candidate_gate::live_completion_cache_revision_for_tests();
    ensure_usage_cache_initialized(&mut cache, || {
        loads += 1;
        let mut counts = UsageCounts::default();
        counts.rejected_words.insert("ошибка".to_string(), 8);
        counts
    });
    ensure_usage_cache_initialized(&mut cache, || {
        panic!("an initialized hot cache must not reload on every readout")
    });

    assert_eq!(loads, 1);
    assert_eq!(cache.hot.rejected_word_count_for_tests("ошибка"), 8);
    assert!(cache.loaded_at.is_some());
    assert_eq!(
        super::super::candidate_gate::live_completion_cache_revision_for_tests(),
        readout_revision,
        "initial usage fill cannot invalidate its own first readout"
    );
    set_usage_cache_hot_from_counts(&mut cache, &UsageCounts::default());
    assert_ne!(
        super::super::candidate_gate::live_completion_cache_revision_for_tests(),
        readout_revision,
        "replacement of loaded usage must invalidate completed scores"
    );
}

#[test]
fn live_cache_owns_only_numeric_hot_state() {
    let source = include_str!("usage_prior.rs");
    let cache_body = source
        .split_once("struct UsageCache {")
        .and_then(|(_, tail)| tail.split_once('}'))
        .map(|(body, _)| body)
        .expect("UsageCache definition");
    let cold_type = ["Usage", "Counts"].concat();

    assert!(!cache_body.contains(&cold_type));
    assert!(!cache_body.contains("String"));
    assert_eq!(
        mem::size_of::<UsageCache>(),
        mem::size_of::<Option<Instant>>()
            + mem::size_of::<Arc<UsageHotState>>()
            + mem::size_of::<usize>()
    );
}

#[test]
fn legacy_usage_prior_counts_target_words() {
    let counts = legacy_usage_counts_from_json(
        r#"{
            "а\u001fпроверка": {"to":"проверка","count":2,"promoted":false},
            "б\u001fпроверка": {"to":"проверка","count":1,"promoted":true},
            "в\u001f": {"to":"","count":99,"promoted":true}
        }"#,
    );

    assert_eq!(counts.get("проверка"), Some(&6));
    assert!(!counts.contains_key(""));
}

#[test]
fn usage_events_count_typed_fix_and_ime_words() {
    let text = r#"{"ts":1,"kind":"typed","word":"дождь","context":["на","улице","идёт"]}
{"ts":2,"kind":"accepted_fix","word":"дождь","from":"дожть","to":"дождь"}
{"ts":3,"kind":"accepted_ime","word":"дождь","context":["на","улице","идёт"],"to":"дождь"}
"#;
    let mut counts = UsageCounts::default();
    add_usage_event_counts(&mut counts, text);

    assert_eq!(counts.words.get("дождь"), Some(&12));
    assert_eq!(
        counts
            .context_words
            .get("на улице идёт\u{1f}дождь")
            .copied(),
        Some(6)
    );
    assert_eq!(
        counts.context_words.get("идёт\u{1f}дождь").copied(),
        Some(6)
    );
    assert_eq!(
        counts.context_words.get("улице идёт\u{1f}дождь").copied(),
        Some(6)
    );
    assert_eq!(counts.rejected_words.get("дожть"), Some(&6));
}

#[test]
fn hot_usage_prior_compiles_string_counts_into_packed_payload() {
    let text = r#"{"ts":1,"kind":"accepted_ime","word":"сверхдлиннаялокальнаякоманда","context":["предыдущийсверхдлинныйтокен","операторскийконтекст","детальныймаршрут"],"to":"сверхдлиннаялокальнаякоманда","source":"L2LiveCandidateGate32","operation":"completion","surface":"сверхдлиннаяповерхностькандидата"}
{"ts":2,"kind":"rejected_candidate","word":"сверхдлиннаяошибкакандидата","context":["предыдущийсверхдлинныйтокен","операторскийконтекст","детальныймаршрут"],"to":"сверхдлиннаяошибкакандидата","source":"L2LiveCandidateGate32","operation":"completion","surface":"сверхдлиннаяповерхностькандидата"}
"#;
    let mut counts = UsageCounts::default();
    add_usage_event_counts(&mut counts, text);
    let cold_dictionary_logical_bytes = usage_counts_cold_dictionary_logical_bytes(&counts);
    let usage = usage_snapshot_from_counts(counts);

    assert!(usage.hot_logical_payload_bytes() > 0);
    assert!(
        usage.hot_logical_payload_bytes() < cold_dictionary_logical_bytes,
        "hot logical payload must stay smaller than reversible cold strings: hot={} cold={}",
        usage.hot_logical_payload_bytes(),
        cold_dictionary_logical_bytes
    );
    assert!(usage.word_prior("сверхдлиннаялокальнаякоманда") > 0.0);
    assert_eq!(usage.accepted_word_count("сверхдлиннаялокальнаякоманда"), 5);
    assert!(
        usage
            .hot_readout(
                &[
                    "предыдущийсверхдлинныйтокен".to_string(),
                    "операторскийконтекст".to_string(),
                    "детальныймаршрут".to_string()
                ],
                "L2LiveCandidateGate32",
                "completion",
                "*",
                "сверхдлиннаялокальнаякоманда",
            )
            .transition
            .attraction
            > 0.0
    );
}

#[test]
fn live_cache_applies_typed_events_incrementally_with_cold_parity() {
    let text = r#"{"ts":1,"kind":"typed","word":"дождь","context":["на","улице"]}
{"ts":2,"kind":"accepted_fix","word":"дождь","context":["на","улице"],"from":"на улисе дожть","to":"на улице дождь","source":"autocorrect","operation":"replacement","surface":"дождь"}
{"ts":3,"kind":"accepted_ime","word":"комитет","context":["новый"],"to":"комитет","source":"ime","operation":"completion","surface":"комитет"}
{"ts":4,"kind":"rejected_ime","word":"камитет","context":["новый"],"to":"камитет","source":"ime","operation":"completion","surface":"камитет"}
{"ts":5,"kind":"rejected_candidate","word":"даша","context":["ну"],"from":"ну исходник","to":"ну даша","source":"L2LiveCandidateGate32","operation":"completion","surface":"даша"}
"#;
    let events = usage_events_from_jsonl(text).collect::<Vec<_>>();
    let mut cold = UsageCounts::default();
    let mut cache = UsageCache::default();
    ensure_usage_cache_initialized(&mut cache, UsageCounts::default);
    let hot_owner = Arc::as_ptr(&cache.hot);

    for event in &events {
        add_usage_event_count(&mut cold, event);
        apply_usage_event_to_cache(&mut cache, event, || {
            panic!("initialized live cache must not reload cold counts")
        });
        assert_eq!(Arc::as_ptr(&cache.hot), hot_owner);
    }

    let rebuilt = UsageHotState::from_counts(&cold);
    for surface in ["дождь", "комитет", "камитет", "даша"] {
        let live = cache.hot.phase_witness(surface);
        let cold = rebuilt.phase_witness(surface);
        assert_eq!(live.supported, cold.supported, "surface={surface}");
        assert_eq!(
            live.margin.total_cmp(&0.0),
            cold.margin.total_cmp(&0.0),
            "surface={surface} live={} cold={}",
            live.margin,
            cold.margin
        );
    }
    assert_eq!(cache.hot.word_prior("дождь"), rebuilt.word_prior("дождь"));
    assert_eq!(
        cache.hot.rejected_word_prior("даша"),
        rebuilt.rejected_word_prior("даша")
    );
    assert!(cache.hot.logical_payload_bytes() > 0);
}

#[test]
fn live_cache_make_mut_clones_when_snapshot_holds_hot_state() {
    let mut cache = UsageCache::default();
    ensure_usage_cache_initialized(&mut cache, UsageCounts::default);
    let snapshot = UsagePriorSnapshot {
        hot: Arc::clone(&cache.hot),
    };
    let snapshot_owner = Arc::as_ptr(&snapshot.hot);
    let cache_owner = Arc::as_ptr(&cache.hot);

    let readout_revision = super::super::candidate_gate::live_completion_cache_revision_for_tests();
    apply_usage_event_to_cache(
        &mut cache,
        &UsageEvent {
            ts: 1,
            schema: None,
            episode_id: None,
            restoration_observed: false,
            kind: UsageEventKind::Typed,
            word: Some("дождь".to_string()),
            context: Vec::new(),
            from: None,
            to: None,
            source: None,
            operation: None,
            surface: None,
            operator: None,
            layout_direction: None,
            layout_scope: None,
            source_language: None,
            target_language: None,
            source_layout: None,
            target_layout: None,
            source_script: None,
            target_script: None,
            keyboard_geometry: None,
            identity_evidence: None,
            sentence_language: None,
            outcome: None,
            evidence_source_code: None,
            operation_code: None,
            operator_code: None,
            layout_direction_code: None,
            layout_scope_code: None,
            source_language_id: None,
            target_language_id: None,
            source_layout_id: None,
            target_layout_id: None,
            source_script_code: None,
            target_script_code: None,
            keyboard_geometry_id: None,
            identity_evidence_code: None,
            sentence_language_id: None,
            sentence_language_support_milli: None,
            sentence_language_alternative_milli: None,
            sentence_language_observed_tokens: None,
            outcome_code: None,
            completion_edit: None,
            proposal: None,
        },
        || panic!("initialized live cache must not reload cold counts"),
    );
    assert_ne!(
        super::super::candidate_gate::live_completion_cache_revision_for_tests(),
        readout_revision,
        "feedback must invalidate completed scores before applying the event"
    );

    assert_eq!(Arc::as_ptr(&snapshot.hot), snapshot_owner);
    assert_ne!(Arc::as_ptr(&cache.hot), cache_owner);
    assert_eq!(snapshot.word_prior("дождь"), 0.0);
    assert!(cache.hot.word_prior("дождь") > 0.0);
}

#[test]
fn accepted_fix_creates_negative_trace_for_corrected_away_word_only() {
    let text = r#"{"ts":1,"kind":"accepted_fix","word":"отравим","context":["мы"],"from":"мы отвравим","to":"мы отравим"}
"#;
    let mut counts = UsageCounts::default();
    add_usage_event_counts(&mut counts, text);

    assert_eq!(counts.accepted_words.get("отравим"), Some(&6));
    assert_eq!(counts.rejected_words.get("отвравим"), Some(&6));
    assert!(!counts.rejected_words.contains_key("мы"));
    assert_eq!(
        counts
            .rejected_context_words
            .get("мы\u{1f}отвравим")
            .copied(),
        Some(6)
    );
}

#[test]
fn edited_ime_attracts_final_word_without_globally_rejecting_valid_suggestion() {
    let event = TypingMemoryEvent::edited_ime("это было", "прек", "прекрасный", "прекрасно")
        .expect("partial IME edit");
    let persisted = UsageEvent::from_typing_memory_event(&event);
    let text = format!("{}\n", serde_json::to_string(&persisted).unwrap());
    let usage = snapshot_from_usage_events_for_tests(&text);

    assert_eq!(persisted.kind, UsageEventKind::EditedIme);
    assert_eq!(
        persisted
            .completion_edit
            .as_ref()
            .map(|trace| trace.preserved_suffix_chars),
        Some(4)
    );
    assert!(usage.accepted_word_count("прекрасно") > 0);
    assert_eq!(usage.rejected_word_prior("прекрасный"), 0.0);
    let context = ["это", "было"].map(String::from);
    let state = crate::transition_relation::signed_memory_state_id("прекрасный");
    let transition = usage
        .hot_readout(
            &context,
            "ime",
            persisted.operator.as_deref().unwrap(),
            &state,
            "прекрасно",
        )
        .transition;
    assert!(transition.attraction > transition.repulsion);
}

#[test]
fn state_map_summary_counts_signed_word_states() {
    let text = r#"{"ts":1,"kind":"accepted_fix","word":"отравим","context":["мы"],"from":"мы отвравим","to":"мы отравим"}
{"ts":2,"kind":"accepted_ime","word":"дождь","context":["идёт"],"to":"дождь"}
"#;
    let mut counts = UsageCounts::default();
    add_usage_event_counts(&mut counts, text);

    let signed_word_states = counts
        .accepted_words
        .keys()
        .chain(counts.rejected_words.keys())
        .collect::<HashSet<_>>()
        .len();

    assert_eq!(counts.accepted_words.len(), 2);
    assert_eq!(counts.rejected_words.len(), 1);
    assert_eq!(signed_word_states, 3);
    assert!(!counts.transition_attract.is_empty());
    assert!(counts.transition_repel.is_empty());
}

#[test]
fn transition_signal_attracts_accepted_completion() {
    let usage = snapshot_from_usage_events_for_tests(
        r#"{"ts":1,"kind":"accepted_ime","word":"дождь","context":["на","улице","идёт"],"to":"дождь","source":"ime","operation":"completion"}
"#,
    );
    let context = ["на", "улице", "идёт"].map(String::from);
    let signal = usage
        .hot_readout(
            &context,
            "L2LiveCandidateGate32",
            "completion",
            "д",
            "дождь",
        )
        .transition;

    assert!(signal.attraction > signal.repulsion);
    assert!(signal.signed_weight > 0.0);
    assert_eq!(signal.reason, "transition_attracts");
}

#[test]
fn transition_signal_attracts_accepted_state_change() {
    let usage = snapshot_from_usage_events_for_tests(
        r#"{"ts":1,"kind":"accepted_fix","word":"отравим","context":["мы"],"from":"мы отвравим","to":"мы отравим","source":"user_correction","operation":"replacement"}
"#,
    );
    let context = ["мы"].map(String::from);
    let state = crate::transition_relation::signed_memory_state_id("мы отвравим");
    let signal = usage
        .hot_readout(
            &context,
            "SemanticWordCell32",
            "replacement",
            &state,
            "мы отравим",
        )
        .transition;

    assert!(signal.attraction > signal.repulsion);
    assert!(signal.signed_weight > 0.0);
    assert_eq!(signal.reason, "transition_attracts");
}

#[test]
fn automatic_apply_is_not_positive_feedback() {
    let usage = snapshot_from_usage_events_for_tests(
        r#"{"ts":1,"kind":"accepted_fix","word":"lfdfq","from":"давай","to":"lfdfq","source":"autocorrect","operation":"replacement"}
{"ts":2,"kind":"accepted_fix","word":"vpn","from":"МЗТ","to":"VPN","source":"layout","operation":"replacement"}
"#,
    );
    let signal = usage.hot_readout(&[], "autocorrect", "replacement", "давай", "lfdfq");
    let layout_state = crate::transition_relation::signed_memory_state_id("МЗТ");
    let layout = usage.hot_readout(&[], "layout", "replacement", &layout_state, "VPN");

    assert_eq!(signal.accepted_count, 0);
    assert_eq!(signal.transition.attraction, 0.0);
    assert_eq!(layout.accepted_count, 0);
    assert_eq!(layout.transition.attraction, 0.0);
}

#[test]
fn context_ngram_keys_cover_recent_suffixes() {
    let context = ["на", "улице", "опять", "идёт"].map(String::from);

    assert_eq!(
        context_ngram_keys(&context),
        [
            "идёт",
            "опять идёт",
            "улице опять идёт",
            "на улице опять идёт"
        ]
    );
    assert_eq!(
        hot::context_ngram_ids(&context).as_slice(),
        context_ngram_keys(&context)
            .iter()
            .map(|key| hot::usage_text_id(key))
            .collect::<Vec<_>>()
    );
}

#[test]
fn context_ngram_prior_scores_partial_context_match() {
    let mut counts = UsageCounts::default();
    add_usage_event_counts(
        &mut counts,
        r#"{"ts":1,"kind":"accepted_ime","word":"дождь","context":["на","улице","опять","идёт"],"to":"дождь"}
"#,
    );

    let close_context = ["вечером", "опять", "идёт"].map(String::from);
    let far_context = ["в", "другом", "месте"].map(String::from);

    let close_score = context_ngram_prior_from_counts(&counts, &close_context, "дождь");
    let far_score = context_ngram_prior_from_counts(&counts, &far_context, "дождь");

    assert!(close_score > 0.0);
    assert_eq!(far_score, 0.0);
    assert!(close_score > far_score);
}

#[test]
fn usage_surface_words_promote_repeated_local_words() {
    let mut counts = UsageCounts::default();
    add_usage_event_counts(
        &mut counts,
        r#"{"ts":1,"kind":"typed","word":"комитет"}
{"ts":2,"kind":"accepted_fix","word":"комитет","from":"коммит","to":"комитет"}
{"ts":3,"kind":"typed","word":"x"}
"#,
    );

    let words = usage_surface_words_from_counts(counts);

    assert_eq!(words.first().map(String::as_str), Some("комитет"));
    assert!(!words.iter().any(|word| word == "x"));
}

#[test]
fn unknown_raw_cyrillic_typo_does_not_promote_usage_prior() {
    let mut counts = UsageCounts::default();
    add_usage_event_counts(
        &mut counts,
        r#"{"ts":1,"kind":"typed","word":"звгрузи","context":["пожалуйста"]}
{"ts":2,"kind":"typed","word":"загрузи","context":["пожалуйста"]}"#,
    );

    assert!(!counts.words.contains_key("звгрузи"));
    assert!(counts.words.contains_key("загрузи"));
}

#[test]
fn usage_surface_words_promote_accepted_ime_word_into_hot_set() {
    let mut counts = UsageCounts::default();
    add_usage_event_counts(
        &mut counts,
        r#"{"ts":1,"kind":"accepted_ime","word":"архитектура","context":["новая"],"to":"архитектура"}
"#,
    );

    let words = usage_surface_words_from_counts(counts);

    assert_eq!(words.first().map(String::as_str), Some("архитектура"));
}

#[test]
fn unbound_rejected_ime_cannot_create_negative_learning() {
    let text = r#"{"ts":1,"kind":"rejected_ime","word":"даша","context":["ну"],"to":"даша","source":"ime","operation":"completion"}
"#;
    let mut counts = UsageCounts::default();
    add_usage_event_counts(&mut counts, text);

    assert!(!counts.words.contains_key("даша"));
    assert!(!counts.accepted_words.contains_key("даша"));
    assert!(!counts.rejected_words.contains_key("даша"));
    assert!(!counts.rejected_context_words.contains_key("ну\u{1f}даша"));

    let usage = snapshot_from_usage_events_for_tests(text);
    let context = ["ну"].map(String::from);
    let signal = usage
        .hot_readout(&context, "L2LiveCandidateGate32", "completion", "*", "даша")
        .transition;
    assert_eq!(signal.repulsion, signal.attraction);
}

#[test]
fn full_rebuild_deduplicates_same_second_same_payload_events() {
    let text = r#"{"ts":10,"kind":"typed","word":"дождь","context":["на","улице"]}
{"ts":10,"kind":"typed","word":"дождь","context":["на","улице"]}
{"ts":11,"kind":"typed","word":"дождь","context":["на","улице"]}
"#;
    let mut counts = UsageCounts::default();

    add_usage_event_counts(&mut counts, text);

    assert_eq!(counts.words.get("дождь"), Some(&2));
}

#[test]
fn td537_legacy_prediction_retains_mass_without_claiming_an_ime_acceptance() {
    super::super::prefix_crystal::test_model();
    let input = r#"{"ts":1,"kind":"confirmed_ime_prediction","word":"дождь"}"#;
    let legacy: UsageEvent = serde_json::from_str(input).unwrap();
    let mut declared = legacy.clone();
    declared.operation = Some("prediction_match".into());
    let current = UsageEvent::from_typing_memory_event(
        &TypingMemoryEvent::confirmed_ime_prediction("", "дождь")[0],
    );
    let accepted =
        UsageEvent::from_typing_memory_event(&TypingMemoryEvent::accepted_ime("", "дождь")[0]);
    let old_accept: UsageEvent =
        serde_json::from_str(&input.replace("confirmed_ime_prediction", "accepted_ime")).unwrap();
    let mut numeric = legacy.clone();
    numeric.operation_code = current.operation_code;
    numeric.operator_code = current.operator_code;
    assert!(numeric.operation_code.is_some() && numeric.operator_code.is_some());
    let mut no_labels = current.clone();
    no_labels.operation = None;
    no_labels.operator = None;
    let mut foreign = old_accept.clone();
    foreign.source = Some("candidate".into());
    let mut blank_source = old_accept.clone();
    blank_source.source = Some(String::new());
    let mut blank_operation = old_accept.clone();
    blank_operation.operation = Some(String::new());
    let mut blank_operator = old_accept.clone();
    blank_operator.operation = Some("completion".into());
    blank_operator.operator = Some(String::new());
    for (event, mass, address) in [
        (numeric, 3, None),
        (no_labels, 0, None),
        (foreign, 5, None),
        (blank_source, 5, None),
        (blank_operation, 5, None),
        (blank_operator, 5, None),
        (declared.clone(), 3, None),
        (current, 3, None),
        (old_accept.clone(), 5, Some("дождь")),
        (accepted, 5, Some("дождь")),
        (legacy.clone(), 3, None),
    ] {
        let mut hot = UsageHotState::default();
        hot.apply_event(&event);
        let mut counts = UsageCounts::default();
        add_usage_event_count(&mut counts, &event);
        assert_eq!(counts.words.get("дождь").copied().unwrap_or_default(), mass);
        for state in [hot, UsageHotState::from_counts(&counts)] {
            assert_eq!(state.accepted_word_count("дождь"), mass);
            assert_eq!(state.standalone_ime_extension("дож"), address);
        }
    }

    let mut mixed = UsageCounts::default();
    let mut known = UsageCounts::default();
    for counts in [&mut mixed, &mut known] {
        add_usage_event_count(counts, &old_accept);
    }
    add_usage_event_count(&mut mixed, &legacy);
    add_usage_event_count(&mut known, &declared);
    assert_eq!(mixed, known);
    let id = crate::transition_relation::signed_memory_target_id("дождь");
    let key = |op| transition_key("", "ime", op, TRANSITION_ANY, &id);
    assert_eq!(mixed.transition_attract[&key("completion")], 5);
    assert_eq!(mixed.transition_attract[&key("prediction_match")], 3);
    assert_eq!(mixed.accepted_words["дождь"], 8);
}

#[test]
fn td537_only_the_journal_can_rebuild_the_ambiguous_snapshot() {
    super::super::prefix_crystal::test_model();
    let dir = std::env::temp_dir().join(format!("lay-origin-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let journal = dir.join("events");
    let cache = dir.join("counts");
    let portable = dir.join("feedback");
    let retained = concat!(
        "{\"ts\":1,\"kind\":\"confirmed_ime_prediction\",\"word\":\"дождь\"}\n",
        "{\"ts\":2,\"kind\":\"accepted_ime\",\"word\":\"проверка\"}\n",
        "{\"ts\":3,\"kind\":\"rejected_candidate\",\"word\":\"ошибка\"}\n",
    );
    let clipped = format!(
        "{}\n{retained}",
        " ".repeat(USAGE_EVENTS_MAX_BYTES as usize)
    );
    let surviving = keep_jsonl_tail_bytes(&clipped, USAGE_EVENTS_MAX_BYTES as usize);
    std::fs::write(&journal, surviving).unwrap();
    assert_eq!(std::fs::read_to_string(&journal).unwrap(), retained);

    let (len, generation) = journal_generation(&journal).unwrap();
    let mut old = UsageCounts::default();
    let previous = retained.replace(
        r#""kind":"confirmed_ime_prediction""#,
        r#""kind":"confirmed_ime_prediction","operation":"completion""#,
    );
    add_usage_event_counts(&mut old, &previous);
    let mut v15 = serde_json::json!({"schema_version":15,"source_len":len,"counts":old});
    let bytes = serde_json::to_vec(&v15).unwrap();
    std::fs::write(&portable, &bytes).unwrap();
    v15["journal"] = serde_json::to_value(generation).unwrap();
    std::fs::write(&cache, serde_json::to_vec(&v15).unwrap()).unwrap();
    assert_eq!(load_persisted_usage_counts(&portable, None).unwrap(), old);
    let stale = UsageHotState::from_counts(&old);
    assert_eq!(stale.standalone_ime_extension("дож"), Some("дождь"));

    let rebuilt = load_usage_event_counts_from(&journal, Some(&cache)).unwrap();
    let live = UsageHotState::from_counts(&rebuilt);
    assert_eq!(live.standalone_ime_extension("про"), Some("проверка"));
    assert_eq!(live.standalone_ime_extension("дож"), None);
    let id = crate::transition_relation::signed_memory_target_id("дождь");
    let key = |op| transition_key("", "ime", op, TRANSITION_ANY, &id);
    assert_eq!(old.transition_attract[&key("completion")], 3);
    assert!(!rebuilt.transition_attract.contains_key(&key("completion")));
    assert_eq!(rebuilt.transition_attract[&key("prediction_match")], 3);
    assert_eq!(rebuilt.words, old.words);
    assert_eq!(rebuilt.accepted_words, old.accepted_words);
    assert_eq!(rebuilt.rejected_words, old.rejected_words);
    assert_eq!(rebuilt.transition_repel, old.transition_repel);
    let reloaded =
        read_journal_generation(&journal, Some(&cache), |_, _| panic!("fresh cache missed"));
    assert_eq!(reloaded.unwrap(), rebuilt);
    compile_usage_feedback_snapshot(&journal, &cache).unwrap();
    assert_eq!(load_persisted_usage_counts(&cache, None).unwrap(), rebuilt);
    assert_eq!(std::fs::read(&portable).unwrap(), bytes);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn historical_unattested_prediction_positive_is_ignored() {
    let text = r#"{"ts":1,"kind":"confirmed_ime_prediction","word":"режимем","context":["в","норм"],"source":"ime","operation":"prediction_match","outcome":"confirmed_positive"}
"#;
    let mut counts = UsageCounts::default();

    add_usage_event_counts(&mut counts, text);

    assert!(!counts.words.contains_key("режимем"));
    assert!(!counts.accepted_words.contains_key("режимем"));
}

#[test]
fn typing_memory_event_routes_accepted_fix_into_usage_counts() {
    let events = TypingMemoryEvent::accepted_fix("мы отвравим", "мы отравим");
    let mut counts = UsageCounts::default();
    for event in events {
        add_usage_event_count(&mut counts, &UsageEvent::from_typing_memory_event(&event));
    }

    assert_eq!(counts.accepted_words.get("отравим"), Some(&6));
    assert_eq!(counts.rejected_words.get("отвравим"), Some(&6));
    assert!(!counts.transition_attract.is_empty());
    assert!(counts.transition_repel.is_empty());
    assert_eq!(counts.surface_observed.len(), 1);
    assert_eq!(counts.surface_attract.len(), 1);
    assert!(counts.surface_repel.is_empty());
}

#[test]
fn typing_memory_event_routes_rejected_candidate_into_l4_repulsion() {
    let events = TypingMemoryEvent::rejected_candidate(
        "ну исходник",
        "ну даша",
        "L2LiveCandidateGate32",
        "completion",
    );
    let mut counts = UsageCounts::default();
    for event in events {
        add_usage_event_count(&mut counts, &UsageEvent::from_typing_memory_event(&event));
    }

    assert!(!counts.words.contains_key("даша"));
    assert_eq!(counts.rejected_words.get("даша"), Some(&8));
    assert_eq!(counts.surface_observed.len(), 1);
    assert!(counts.surface_attract.is_empty());
    assert_eq!(counts.surface_repel.len(), 1);

    let usage = usage_snapshot_from_counts(counts);
    let context = ["ну"].map(String::from);
    let signal = usage
        .hot_readout(
            &context,
            "L2LiveCandidateGate32",
            "completion",
            &crate::transition_relation::signed_memory_state_id("ну исходник"),
            "даша",
        )
        .transition;
    assert!(signal.repulsion > signal.attraction);
    assert_eq!(signal.reason, "transition_repels");
}

#[test]
fn typed_v3_event_replays_the_legacy_signed_state_exactly() {
    let event = TypingMemoryEvent::accepted_layout_projection("ltkfq", "делай")
        .into_iter()
        .next()
        .expect("layout event");
    let typed = UsageEvent::from_typing_memory_event(&event);
    assert_eq!(typed.schema, Some(TYPED_EVENT_SCHEMA_V3));
    assert!(typed.typed_v3_is_consistent());

    let mut legacy = typed.clone();
    legacy.schema = None;
    legacy.evidence_source_code = None;
    legacy.operation_code = None;
    legacy.operator_code = None;
    legacy.layout_direction_code = None;
    legacy.layout_scope_code = None;
    legacy.outcome_code = None;

    let mut typed_counts = UsageCounts::default();
    let mut legacy_counts = UsageCounts::default();
    add_usage_event_count(&mut typed_counts, &typed);
    add_usage_event_count(&mut legacy_counts, &legacy);
    assert_eq!(typed_counts, legacy_counts);

    let encoded = serde_json::to_string(&typed).expect("encode typed event");
    let decoded: UsageEvent = serde_json::from_str(&encoded).expect("decode typed event");
    assert!(decoded.typed_v3_is_consistent());
}

#[test]
fn legacy_v1_event_remains_readable_without_typed_codes() {
    let legacy = r#"{
        "ts":1,
        "kind":"accepted_fix",
        "word":"делай",
        "context":[],
        "from":"ltkfq",
        "to":"делай",
        "source":"user_correction",
        "operation":"replacement",
        "operator":"layout_projection:en_to_ru:current_token",
        "layout_direction":"en_to_ru",
        "layout_scope":"current_token",
        "outcome":"confirmed_positive"
    }"#;
    let event: UsageEvent = serde_json::from_str(legacy).expect("decode V1 usage event");

    assert_eq!(event.schema, None);
    assert_eq!(event.evidence_source_code, None);
    assert!(UsageEventProjection::from_event(&event).is_some());

    let mut migrated = event.clone();
    migrated.enrich_typed_v2();
    assert!(migrated.typed_v2_is_consistent());

    let mut before = UsageCounts::default();
    let mut after = UsageCounts::default();
    add_usage_event_count(&mut before, &event);
    add_usage_event_count(&mut after, &migrated);
    assert_eq!(before, after);
}

#[test]
fn malformed_typed_v3_identity_fails_closed() {
    let event = TypingMemoryEvent::accepted_layout_projection("ltkfq", "делай")
        .into_iter()
        .next()
        .expect("layout event");
    let mut persisted = UsageEvent::from_typing_memory_event(&event);
    persisted.layout_direction_code = Some(LayoutProjectionDirection::RuToEn.code());

    assert!(!persisted.typed_v3_is_consistent());
    assert!(UsageEventProjection::from_event(&persisted).is_none());
}

#[test]
fn usage_count_merge_preserves_signed_surface_memory() {
    let mut target = UsageCounts::default();
    let mut source = UsageCounts::default();
    source.surface_observed.insert("surface".to_string(), 11);
    source.surface_attract.insert("surface".to_string(), 6);
    source.surface_repel.insert("surface".to_string(), 5);

    merge_usage_counts(&mut target, source);

    assert_eq!(target.surface_observed.get("surface"), Some(&11));
    assert_eq!(target.surface_attract.get("surface"), Some(&6));
    assert_eq!(target.surface_repel.get("surface"), Some(&5));
}

#[test]
fn hot_readout_collects_usage_and_rejection_in_one_pass() {
    let usage = snapshot_from_usage_events_for_tests(
        r#"{"ts":1,"kind":"accepted_fix","word":"проверить","context":["можно"],"from":"можно проврить","to":"можно проверить","source":"user_correction","operation":"replacement"}
{"ts":2,"kind":"rejected_candidate","word":"проврить","context":["можно"],"to":"проврить","source":"autocorrect","operation":"auto_undo"}
"#,
    );
    let context = ["можно".to_string()];
    let state = crate::transition_relation::signed_memory_state_id("можно проврить");

    let good = usage.hot_readout(
        &context,
        "autocorrect",
        "replacement",
        &state,
        "можно проверить",
    );
    let prepared = usage.prepare_hot_context(&context);
    let prepared_good = usage.hot_readout_prepared(
        &prepared,
        "autocorrect",
        "replacement",
        &state,
        "можно проверить",
    );
    let bad = usage.hot_readout(&context, "autocorrect", "auto_undo", "*", "проврить");

    assert_eq!(prepared_good, good);
    assert!(good.accepted_count > 0);
    assert!(good.transition.attraction > good.transition.repulsion);
    assert!(bad.rejected_count > 0);
    assert!(bad.transition.repulsion > bad.transition.attraction);
}

#[test]
fn exact_state_transition_overrides_global_target_frequency() {
    let usage = snapshot_from_usage_events_for_tests(
        r#"{"ts":1,"kind":"accepted_fix","word":"так","from":"nfr","to":"так","source":"user_correction","operation":"replacement"}
{"ts":2,"kind":"accepted_fix","word":"так","from":"другой","to":"так","source":"user_correction","operation":"replacement"}
{"ts":3,"kind":"rejected_candidate","word":"так","from":"nfr","to":"так","source":"user_correction","operation":"replacement"}
"#,
    );

    let rejected_state = crate::transition_relation::signed_memory_state_id("nfr");
    let fallback_state = crate::transition_relation::signed_memory_state_id("новый");
    let rejected = usage.hot_readout(&[], "layout", "replacement", &rejected_state, "так");
    let fallback = usage.hot_readout(&[], "layout", "replacement", &fallback_state, "так");

    assert!(rejected.transition.repulsion > rejected.transition.attraction);
    assert!(rejected.transition.state_specific);
    assert!(fallback.transition.attraction > 0.0);
    assert!(!fallback.transition.state_specific);
}

#[test]
fn context_rejection_does_not_leak_into_empty_context_transition() {
    let usage = snapshot_from_usage_events_for_tests(
        r#"{"ts":1,"kind":"accepted_fix","word":"проверь","from":"ghjdthm","to":"проверь","source":"manual_layout_replay","operation":"layout"}
{"ts":2,"kind":"rejected_candidate","word":"проверь","context":["gfzvnm"],"from":"gfzvnm ghjdthm","to":"gfzvnm проверь","source":"typing-assist","operation":"mixed_layout"}
"#,
    );
    let state = crate::transition_relation::signed_memory_state_id("ghjdthm");
    let contextual_state = crate::transition_relation::signed_memory_state_id("gfzvnm ghjdthm");

    let empty = usage.hot_readout(&[], "layout", "layout", &state, "проверь");
    let contextual = usage.hot_readout(
        &["gfzvnm".to_string()],
        "layout",
        "mixed_layout",
        &contextual_state,
        "gfzvnm проверь",
    );

    assert!(empty.transition.attraction > empty.transition.repulsion);
    assert!(contextual.transition.repulsion > contextual.transition.attraction);
}

#[test]
fn adjacent_duplicate_usage_events_ignore_timestamp() {
    let first = UsageEvent {
        ts: 1,
        schema: None,
        episode_id: None,
        restoration_observed: false,
        kind: UsageEventKind::Typed,
        word: Some("лог".to_string()),
        context: vec!["смотри".to_string()],
        from: None,
        to: None,
        source: Some("user".to_string()),
        operation: Some("typed".to_string()),
        surface: None,
        operator: None,
        layout_direction: None,
        layout_scope: None,
        source_language: None,
        target_language: None,
        source_layout: None,
        target_layout: None,
        source_script: None,
        target_script: None,
        keyboard_geometry: None,
        identity_evidence: None,
        sentence_language: None,
        outcome: None,
        evidence_source_code: None,
        operation_code: None,
        operator_code: None,
        layout_direction_code: None,
        layout_scope_code: None,
        source_language_id: None,
        target_language_id: None,
        source_layout_id: None,
        target_layout_id: None,
        source_script_code: None,
        target_script_code: None,
        keyboard_geometry_id: None,
        identity_evidence_code: None,
        sentence_language_id: None,
        sentence_language_support_milli: None,
        sentence_language_alternative_milli: None,
        sentence_language_observed_tokens: None,
        outcome_code: None,
        completion_edit: None,
        proposal: None,
    };
    let second = UsageEvent {
        ts: 2,
        ..first.clone()
    };

    assert!(usage_event_payload_eq(&first, &second));
}

#[test]
fn distinct_causal_episodes_are_not_adjacent_duplicates() {
    let first = UsageEvent {
        ts: 1,
        schema: None,
        episode_id: Some("episode-1".to_string()),
        restoration_observed: false,
        kind: UsageEventKind::AcceptedFix,
        word: Some("новости".to_string()),
        context: vec!["читай".to_string()],
        from: Some("новость".to_string()),
        to: Some("новости".to_string()),
        source: Some("user_correction".to_string()),
        operation: Some("ime_auto_undo".to_string()),
        surface: None,
        operator: None,
        layout_direction: None,
        layout_scope: None,
        source_language: None,
        target_language: None,
        source_layout: None,
        target_layout: None,
        source_script: None,
        target_script: None,
        keyboard_geometry: None,
        identity_evidence: None,
        sentence_language: None,
        outcome: Some("confirmed_positive".to_string()),
        evidence_source_code: None,
        operation_code: None,
        operator_code: None,
        layout_direction_code: None,
        layout_scope_code: None,
        source_language_id: None,
        target_language_id: None,
        source_layout_id: None,
        target_layout_id: None,
        source_script_code: None,
        target_script_code: None,
        keyboard_geometry_id: None,
        identity_evidence_code: None,
        sentence_language_id: None,
        sentence_language_support_milli: None,
        sentence_language_alternative_milli: None,
        sentence_language_observed_tokens: None,
        outcome_code: None,
        completion_edit: None,
        proposal: Some("новость".to_string()),
    };
    let second = UsageEvent {
        ts: 2,
        episode_id: Some("episode-2".to_string()),
        ..first.clone()
    };

    assert!(!usage_event_payload_eq(&first, &second));
}

#[test]
fn td589_typed_replay_requires_available_well_formed_rows() {
    use std::fs;
    use std::os::unix::fs::DirBuilderExt;

    let dir = std::env::temp_dir().join(format!("lay-td589-replay-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let path = dir.join("events.jsonl");
    let valid = "{\"ts\":1,\"kind\":\"typed\",\"word\":\"рубеж\"}\n";
    let mixed = format!("{valid}bad record\n");
    for (input, status, rows, malformed, verdict) in [
        (None, "unavailable", 0, 0, "FAIL"),
        (Some("\n"), "empty", 0, 0, "FAIL"),
        (Some("bad record\n"), "malformed", 0, 1, "FAIL"),
        (Some(mixed.as_str()), "malformed", 1, 1, "FAIL"),
        (Some(valid), "ok", 1, 0, "PASS"),
    ] {
        if let Some(text) = input {
            fs::write(&path, text).unwrap();
        }
        let report = usage_memory_typed_replay_report_json(Some(&path));
        assert_eq!(report["source_status"], status);
        assert_eq!(report["rows"], rows);
        assert_eq!(report["invalid_source_rows"], malformed);
        assert_eq!(report["verdict"], verdict);
        assert_eq!(fs::read_to_string(&path).ok().as_deref(), input);
    }
    // An ignored field must not hide an invalid byte. The encoded replacement
    // character is valid UTF-8 data.
    let encoded = format!("{},\"extra\":\"�\"}}\n", valid.trim_end_matches("}\n"));
    let mut damaged = encoded.replace('�', "!").into_bytes();
    let mark = damaged.iter_mut().find(|byte| **byte == b'!').unwrap();
    *mark = 0xff;
    for (row, valid_rows, invalid, verdict) in [
        (encoded.as_bytes(), 2, 0, "PASS"),
        (damaged.as_slice(), 1, 1, "FAIL"),
    ] {
        let bytes = [valid.as_bytes(), row].concat();
        fs::write(&path, &bytes).unwrap();
        let report = usage_memory_typed_replay_report_json(Some(&path));
        assert_eq!(report["rows"], valid_rows);
        assert_eq!(report["invalid_source_rows"], invalid);
        assert_eq!(report["source_bytes"], bytes.len());
        assert_eq!(report["verdict"], verdict);
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }

    // With exactly one full row in the tail, a leading delimiter lies just
    // outside the window. With a split row, ignore only the incomplete one.
    let limit = USAGE_EVENTS_MAX_BYTES as usize;
    let padding = vec![b' '; limit - valid.len()];
    let exact = [b"x\n".as_slice(), &padding, valid.as_bytes()].concat();
    fs::write(&path, exact).unwrap();
    let report = usage_memory_typed_replay_report_json(Some(&path));
    assert_eq!(report["verdict"], "PASS");
    assert_eq!(report["source_bytes"], limit);
    let partial = [
        b"abc".as_slice(),
        &vec![0xff; limit],
        b"\n",
        valid.as_bytes(),
    ]
    .concat();
    fs::write(&path, partial).unwrap();
    let report = usage_memory_typed_replay_report_json(Some(&path));
    assert_eq!(report["verdict"], "PASS");
    assert_eq!(report["source_bytes"], valid.len());
    fs::write(
        &path,
        [b"1".as_slice(), &padding, valid.as_bytes()].concat(),
    )
    .unwrap();
    let report = usage_memory_typed_replay_report_json(Some(&path));
    assert_eq!(report["verdict"], "FAIL");
    assert_eq!(report["rows"], 0);

    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn td595_explicit_archive_preserves_tail_boundaries_without_reading_the_prefix() {
    use std::fs;
    use std::io::{Cursor, Seek, SeekFrom, Write};
    use std::os::unix::fs::{symlink, DirBuilderExt};

    let dir = std::env::temp_dir().join(format!("lay-td595-archive-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let input = dir.join("archive.jsonl");
    let link = dir.join("archive-link.jsonl");
    symlink(&input, &link).unwrap();
    let text = "старое\nещё\nрубеж\n".as_bytes();
    fs::write(&input, text).unwrap();
    for budget in 0..=text.len() + 1 {
        let start = text.len().saturating_sub(budget);
        let mut row = start;
        while row != 0 && row < text.len() && text[row - 1] != b'\n' {
            row += 1;
        }
        let expected = &text[row..];
        assert_eq!(read_replay_archive(&link, budget).unwrap(), expected);
        assert_eq!(
            read_stream_tail(&mut Cursor::new(text), budget).unwrap(),
            expected
        );
    }
    let raw = [vec![b'x'; 24_577], b"\n\xff\nok".to_vec()].concat();
    for n in [4, 5, 96, 8192, 16384] {
        assert_eq!(read_stream_tail(&mut &raw[..], n).unwrap(), b"\xff\nok");
    }
    assert!(read_stream_tail(&mut &raw[..], 1).unwrap().is_empty());
    let open = fs::File::open(&link).unwrap();
    let snapshot = open.metadata().unwrap();
    fs::write(&input, b"{}\n").unwrap();
    assert!(read_replay_input(open, &snapshot, 32).is_none());
    assert_eq!(read_replay_archive(&input, 32).unwrap(), b"{}\n");
    let mut sparse = fs::File::create(&input).unwrap();
    sparse.seek(SeekFrom::Start(256 * 1024 * 1024)).unwrap();
    sparse.write_all("\nрубеж\n".as_bytes()).unwrap();
    assert_eq!(
        read_replay_archive(&link, 512).unwrap(),
        "рубеж\n".as_bytes()
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn compiled_feedback_snapshot_restores_exact_negative_transition() {
    let dir = std::env::temp_dir().join(format!("lay-l4-feedback-snapshot-{}", std::process::id()));
    let input = dir.join("events.jsonl");
    let output = dir.join("feedback-counts.json");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        &input,
        r#"{"ts":1,"kind":"rejected_candidate","word":"так","from":"nfr","to":"так","source":"user_correction","operation":"typing-assist","surface":"op=layout_projection|shape=replace|words=1:1"}
"#,
    )
    .unwrap();

    let report = compile_usage_feedback_snapshot(&input, &output).unwrap();
    let counts = load_persisted_usage_counts(&output, None).unwrap();
    let usage = usage_snapshot_from_counts(counts);
    let state = crate::transition_relation::signed_memory_state_id("nfr");
    let readout = usage.hot_readout(&[], "layout", "replacement", &state, "так");

    assert_eq!(report["parsed_events"], 1);
    assert_eq!(report["surface_anti_states"], 1);
    assert!(readout.transition.state_specific);
    assert!(readout.transition.repulsion > readout.transition.attraction);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn td593_feedback_compile_keeps_its_source_through_destination_aliases() {
    use std::fs;
    use std::os::unix::fs::{symlink, DirBuilderExt};

    let dir = std::env::temp_dir().join(format!("lay-td593-compile-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let input = dir.join("events.jsonl");
    let row = "{\"ts\":1,\"kind\":\"typed\",\"word\":\"рубеж\"}\n";
    fs::write(&input, row).unwrap();
    let link = dir.join("link");
    let hard = dir.join("hard");
    symlink(&input, &link).unwrap();
    fs::hard_link(&input, &hard).unwrap();
    for output in [&input, &link, &hard] {
        let error = compile_usage_feedback_snapshot(&input, output).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
        assert_eq!(fs::read_to_string(&input).unwrap(), row);
    }
    fs::remove_file(&link).unwrap();
    let destination = dir.join("counts.json");
    symlink(&destination, &link).unwrap();
    assert_eq!(
        compile_usage_feedback_snapshot(&input, &link).unwrap()["parsed_events"],
        1
    );
    assert_eq!(
        load_persisted_usage_counts(&destination, None)
            .unwrap()
            .words
            .get("рубеж"),
        Some(&1)
    );
    assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
    assert_eq!(fs::read_to_string(&input).unwrap(), row);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn compiled_feedback_snapshot_recovers_reverted_auto_undo_receipt() {
    let dir = std::env::temp_dir().join(format!(
        "lay-l4-correction-feedback-snapshot-{}",
        std::process::id()
    ));
    let input = dir.join("corrections.jsonl");
    let output = dir.join("feedback-counts.json");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        &input,
        r#"{"ts":1,"kind":"user-correction","lay_kind":"typing-assist","lay_from":"проверрка ","lay_to":"проверка ","from":"проверка ","to":"проверрка ","user_target":"проверрка "}
"#.repeat(3),
    )
    .unwrap();

    let report = compile_usage_feedback_snapshot(&input, &output).unwrap();
    let counts = load_persisted_usage_counts(&output, None).unwrap();
    // Legacy imports generate fresh runtime IDs, but are not observed manual
    // restorations. Duplicate receipts must retain only their old signed prior.
    assert!(counts.restored_words.is_empty());
    let usage = usage_snapshot_from_counts(counts);
    assert!(!usage.changes_protected_word("проверрка ", "проверка "));
    let state = crate::transition_relation::signed_memory_state_id("проверрка");
    let readout = usage.hot_readout(&[], "autocorrect", "replacement", &state, "проверка");
    let unseen = usage.hot_readout(
        &[],
        "new_runtime_source",
        "new_operator",
        &state,
        "проверит",
    );

    assert_eq!(report["usage_events"], 0);
    assert_eq!(report["correction_receipts"], 3);
    assert_eq!(report["correction_events"], 3);
    assert!(readout.transition.state_specific);
    assert!(readout.transition.repulsion > readout.transition.attraction);
    assert!(unseen.transition.state_specific);
    assert!(unseen.transition.repulsion > unseen.transition.attraction);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn corrected_state_repels_unseen_future_candidate_but_accepts_user_target() {
    let dir = std::env::temp_dir().join(format!(
        "lay-l4-correction-state-barrier-{}",
        std::process::id()
    ));
    let input = dir.join("corrections.jsonl");
    let output = dir.join("feedback-counts.json");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        &input,
        r#"{"ts":1,"kind":"user-correction","lay_kind":"typing-assist","lay_from":"cltkftv ","lay_to":"сделкаем ","from":"ем ","to":"м ","user_target":"сделкам "}
"#,
    )
    .unwrap();

    compile_usage_feedback_snapshot(&input, &output).unwrap();
    let counts = load_persisted_usage_counts(&output, None).unwrap();
    let usage = usage_snapshot_from_counts(counts);
    let state = crate::transition_relation::signed_memory_state_id("cltkftv");
    let unseen = usage.hot_readout(
        &[],
        "future_deterministic_source",
        "future_operator",
        &state,
        "седлаем",
    );
    let accepted = usage.hot_readout(
        &[],
        "future_deterministic_source",
        "future_operator",
        &state,
        "сделкам",
    );

    assert!(unseen.transition.state_specific);
    assert!(unseen.transition.repulsion > unseen.transition.attraction);
    assert!(accepted.transition.state_specific);
    assert!(accepted.transition.attraction > accepted.transition.repulsion);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn corrected_multiword_state_repels_candidate_with_a_different_context_split() {
    let dir = std::env::temp_dir().join(format!(
        "lay-l4-correction-multiword-state-{}",
        std::process::id()
    ));
    let input = dir.join("corrections.jsonl");
    let output = dir.join("feedback-counts.json");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        &input,
        r#"{"ts":1,"kind":"user-correction","lay_kind":"typing-assist","lay_from":"Ye cltkf","lay_to":"Ye сделай","from":"сделай","to":"сделНу","user_target":"Ye сделНу"}
"#,
    )
    .unwrap();

    compile_usage_feedback_snapshot(&input, &output).unwrap();
    let counts = load_persisted_usage_counts(&output, None).unwrap();
    let usage = usage_snapshot_from_counts(counts);
    let state = crate::transition_relation::signed_memory_state_id("Ye cltkf");
    let unseen = usage.hot_readout(
        &[],
        "future_layout_source",
        "future_layout_operator",
        &state,
        "Ну сделай",
    );

    assert!(unseen.transition.state_specific);
    assert!(unseen.transition.repulsion > unseen.transition.attraction);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn context_and_last_word_uses_recent_context() {
    let (context, word) =
        typing_memory::context_and_last_word("на улице опять идёт дождь ").unwrap();

    assert_eq!(word, "дождь");
    assert_eq!(context, ["на", "улице", "опять", "идёт"]);
}

#[test]
fn tail_compaction_keeps_recent_complete_lines() {
    let text = "one\ntwo\nthree\nfour\n";
    let compacted = keep_jsonl_tail_bytes(text, 11);

    assert_eq!(compacted, "three\nfour\n");
}

#[test]
fn tail_compaction_never_keeps_half_of_an_episode() {
    let b1 = "{\"episode_id\":\"b\",\"row\":1}\n";
    let b2 = "{\"episode_id\":\"b\",\"row\":2}\n";
    let c = "{\"episode_id\":\"c\",\"row\":1}\n";
    let text = format!(
        "{{\"episode_id\":\"a\",\"row\":1}}\n{{\"episode_id\":\"a\",\"row\":2}}\n{b1}{b2}{c}"
    );
    let budget_that_would_split_b = b2.len() + c.len();

    let compacted = keep_jsonl_tail_bytes(&text, budget_that_would_split_b);

    assert_eq!(compacted, c);
    assert!(!compacted.contains("\"episode_id\":\"b\""));
}

fn worker_refresh_confirmed_event_fixture() -> UsageEvent {
    let events = TypingMemoryEvent::confirmed_ime_prediction("сильный", "дождь");
    assert_eq!(events.len(), 1, "use one attested production confirmation");
    let event = UsageEvent::from_typing_memory_event(&events[0]);
    assert!(event.typed_v3_is_consistent());
    event
}

fn worker_refresh_foreign_hot_fixture() -> Arc<UsageHotState> {
    let event = TypingMemoryEvent::typed_tail("сильный ветер")
        .expect("production raw typing preserves the word and context");
    let event = UsageEvent::from_typing_memory_event(&event);
    assert!(event.typed_v3_is_consistent());
    let mut counts = UsageCounts::default();
    add_usage_event_count(&mut counts, &event);
    Arc::new(UsageHotState::from_counts(&counts))
}

fn worker_refresh_initialized_fixture() -> UsageCache {
    let mut cache = UsageCache::default();
    ensure_usage_cache_initialized(&mut cache, UsageCounts::default);
    cache.loaded_at = Some(Instant::now() - Duration::from_secs(2));
    cache
}

struct Td581Directory(PathBuf);

impl Td581Directory {
    fn new(label: &str) -> Self {
        use std::os::unix::fs::DirBuilderExt;

        let directory =
            std::env::temp_dir().join(format!("lay-td581-{label}-{}", std::process::id()));
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&directory)
            .unwrap();
        Self(directory)
    }

    fn journal(&self) -> PathBuf {
        self.0.join("events.jsonl")
    }
}

impl Drop for Td581Directory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn td581_event(word: &str) -> UsageEvent {
    UsageEvent::from_typing_memory_event(&TypingMemoryEvent::accepted_ime("лес", word)[0])
}

fn td581_line(event: &UsageEvent) -> String {
    format!("{}\n", serde_json::to_string(event).unwrap())
}

fn td581_admit(
    cache: &Mutex<UsageCache>,
    pending: &mut HashMap<PathBuf, UsagePersistBatch>,
    journal: &Path,
    event: &UsageEvent,
) {
    assert!(admit_local_usage_event(
        cache,
        event,
        |tracked| {
            let batch = pending.entry(journal.to_owned()).or_default();
            batch.text.push_str(&td581_line(event));
            batch.local_hot_events += usize::from(tracked);
            true
        },
        || panic!("test cache is initialized"),
    ));
}

fn td581_flush(
    cache: &Mutex<UsageCache>,
    pending: &mut HashMap<PathBuf, UsagePersistBatch>,
    journal: &Path,
) -> usize {
    flush_usage_persist(pending, |path, count| {
        assert_eq!(path, journal);
        let mut cache = cache.lock().unwrap();
        cache.unpersisted_local_events -= count;
    })
}

#[test]
fn td581_retries_refused_lock_and_reloads_foreign_events() {
    use std::os::unix::fs::PermissionsExt;

    let directory = Td581Directory::new("lock");
    let journal = directory.journal();
    let lock = directory.0.join(".word_usage_events.lock");
    crate::private_file::create_private_file_new(&lock).unwrap();
    std::fs::set_permissions(&lock, std::fs::Permissions::from_mode(0o644)).unwrap();
    let cache = Mutex::new(worker_refresh_initialized_fixture());
    let mut pending = HashMap::new();

    td581_admit(&cache, &mut pending, &journal, &td581_event("дождь"));
    let local_count = cache.lock().unwrap().hot.accepted_word_count("дождь");
    assert!(local_count > 0);
    assert!(td581_flush(&cache, &mut pending, &journal) > 0);
    assert_eq!(pending[&journal].journal_end, 0);
    assert_eq!(cache.lock().unwrap().unpersisted_local_events, 1);
    assert!(!journal.exists());

    std::fs::set_permissions(&lock, std::fs::Permissions::from_mode(0o600)).unwrap();
    td581_admit(&cache, &mut pending, &journal, &td581_event("ветер"));
    assert_eq!(cache.lock().unwrap().unpersisted_local_events, 2);
    assert_eq!(td581_flush(&cache, &mut pending, &journal), 0);
    assert_eq!(cache.lock().unwrap().unpersisted_local_events, 0);
    let peer = journal.clone();
    std::thread::spawn(move || {
        journal_write::persist(&peer, &td581_line(&td581_event("снег"))).unwrap();
    })
    .join()
    .unwrap();
    let parsed = std::fs::read_to_string(&journal).unwrap();
    assert_eq!(usage_events_from_jsonl(&parsed).count(), 3);

    let disk = load_usage_event_counts_from(&journal, None).unwrap();
    let mut cache = cache.lock().unwrap();
    let baseline = usage_refresh_baseline(&cache, true).unwrap();
    publish_usage_refresh(
        &mut cache,
        &baseline,
        Arc::new(UsageHotState::from_counts(&disk)),
    )
    .unwrap();
    assert_eq!(cache.hot.accepted_word_count("дождь"), local_count);
    assert_eq!(cache.hot.accepted_word_count("ветер"), local_count);
    assert_eq!(cache.hot.accepted_word_count("снег"), local_count);
}

#[test]
fn td581_retries_restoration_without_reappending_journal() {
    let directory = Td581Directory::new("restoration");
    let journal = directory.journal();
    let broken = directory.0.join("user_word_restorations.json");
    std::fs::create_dir(&broken).unwrap();
    let cache = Mutex::new(worker_refresh_initialized_fixture());
    let mut pending = HashMap::new();
    let event = restoration_event("Хунлу", "Хунту");
    td581_admit(&cache, &mut pending, &journal, &event);
    let batch_bytes = pending[&journal].text.len();

    assert_eq!(td581_flush(&cache, &mut pending, &journal), batch_bytes);
    assert_eq!(pending[&journal].journal_end, batch_bytes);
    assert_eq!(cache.lock().unwrap().unpersisted_local_events, 1);
    assert_eq!(
        std::fs::read_to_string(&journal).unwrap(),
        td581_line(&event)
    );

    let foreign = td581_line(&td581_event("ветер"));
    journal_write::persist(&journal, &foreign).unwrap();
    let next = td581_event("снег");
    td581_admit(&cache, &mut pending, &journal, &next);
    let next_batch_bytes = batch_bytes + td581_line(&next).len();
    assert_eq!(
        td581_flush(&cache, &mut pending, &journal),
        next_batch_bytes
    );
    assert_eq!(pending[&journal].journal_end, next_batch_bytes);
    assert_eq!(cache.lock().unwrap().unpersisted_local_events, 2);
    std::fs::remove_dir(&broken).unwrap();
    assert_eq!(td581_flush(&cache, &mut pending, &journal), 0);
    assert_eq!(cache.lock().unwrap().unpersisted_local_events, 0);
    assert_eq!(
        std::fs::read_to_string(&journal).unwrap(),
        td581_line(&event) + &foreign + &td581_line(&next)
    );
    assert_eq!(restorations::load(&journal).unwrap()["хунлу"].len(), 1);
}

#[test]
fn td581_queue_rejection_does_not_apply_or_hold_a_local_event() {
    let cache = Mutex::new(worker_refresh_initialized_fixture());
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    let attempt = |word| {
        admit_local_usage_event(
            &cache,
            &td581_event(word),
            |tracked| sender.try_send(tracked).is_ok(),
            || panic!("test cache is initialized"),
        )
    };
    assert!(attempt("дождь"));
    let admitted_hot = cache.lock().unwrap().hot.clone();
    assert!(!attempt("снег"));
    assert!(receiver.try_recv().unwrap());
    drop(receiver);
    assert!(!attempt("ветер"));
    let cache = cache.lock().unwrap();
    assert_eq!(cache.unpersisted_local_events, 1);
    assert!(Arc::ptr_eq(&cache.hot, &admitted_hot));
    assert_eq!(cache.hot.accepted_word_count("снег"), 0);
    assert_eq!(cache.hot.accepted_word_count("ветер"), 0);
}

#[test]
fn td581_writer_wakes_for_input_between_poll_and_wait_and_for_disconnect() {
    let (sender, receiver) = usage_persist_channel();
    let line = td581_line(&td581_event("дождь"));
    let make_record = || UsagePersistLine {
        path: PathBuf::from("events.jsonl"),
        line: line.clone(),
        tracks_local_hot: true,
    };
    assert!(matches!(
        receiver.records.try_recv(),
        Err(TryRecvError::Empty)
    ));
    assert!(sender.try_send(make_record()));
    assert!(matches!(receiver.wake.try_recv(), Err(TryRecvError::Empty)));
    assert_eq!(receiver.arm_input_notification().unwrap().line, line);

    assert!(matches!(receiver.try_recv(0), Err(TryRecvError::Empty)));
    assert!(sender.try_send(make_record()));
    assert_eq!(receiver.wait(Duration::ZERO), Ok(()));
    let record = receiver.try_recv(0).unwrap();
    assert_eq!(record.line, line);
    assert!(record.tracks_local_hot);

    assert!(matches!(receiver.try_recv(0), Err(TryRecvError::Empty)));
    drop(sender);
    assert_eq!(receiver.wait(Duration::ZERO), Ok(()));
    assert!(matches!(
        receiver.try_recv(0),
        Err(TryRecvError::Disconnected)
    ));
}

#[test]
fn td581_writer_full_batch_preserves_fifo_during_refusal_and_recovery() {
    use std::os::unix::fs::PermissionsExt;

    let directory = Td581Directory::new("writer-pressure");
    let journal = directory.journal();
    let lock = directory.0.join(journal_write::LOCK);
    crate::private_file::create_private_file_new(&lock).unwrap();
    std::fs::set_permissions(&lock, std::fs::Permissions::from_mode(0o644)).unwrap();
    let cache = Mutex::new(worker_refresh_initialized_fixture());
    let (sender, receiver) = usage_persist_channel();
    let mut pending = HashMap::new();
    td581_admit(&cache, &mut pending, &journal, &td581_event("дождь"));
    let first = &mut pending.get_mut(&journal).unwrap().text;
    let space = USAGE_PERSIST_PENDING_MAX_BYTES - 1 - first.len();
    first.insert_str(first.len() - 1, &" ".repeat(space));
    let next = td581_event("ветер");
    td581_admit(&cache, &mut pending, &journal, &next);
    let saved = pending[&journal].text.clone();
    let pending_bytes = saved.len();
    assert_eq!(
        pending_bytes,
        USAGE_PERSIST_PENDING_MAX_BYTES - 1 + td581_line(&next).len()
    );
    assert_eq!(td581_flush(&cache, &mut pending, &journal), pending_bytes);

    let queued_line = |index| format!("{{\"sequence\":{index}}}\n");
    for index in 0..USAGE_PERSIST_CHANNEL_CAPACITY {
        assert!(sender.try_send(UsagePersistLine {
            path: journal.clone(),
            line: queued_line(index),
            tracks_local_hot: false,
        }));
    }
    let hot_before_rejection = Arc::clone(&cache.lock().unwrap().hot);
    for _ in 0..3 {
        assert!(matches!(
            receiver.try_recv(pending_bytes),
            Err(TryRecvError::Empty)
        ));
        assert_eq!(
            receiver.wait(Duration::ZERO),
            Err(RecvTimeoutError::Timeout)
        );
        assert_eq!(td581_flush(&cache, &mut pending, &journal), pending_bytes);
        let rejected = td581_event("снег");
        assert!(!admit_local_usage_event(
            &cache,
            &rejected,
            |tracked| sender.try_send(UsagePersistLine {
                path: journal.clone(),
                line: td581_line(&rejected),
                tracks_local_hot: tracked,
            }),
            || panic!("test cache is initialized"),
        ));
    }
    assert!(!journal.exists());
    assert_eq!(pending[&journal].journal_end, 0);
    assert_eq!(cache.lock().unwrap().unpersisted_local_events, 2);
    assert!(Arc::ptr_eq(
        &cache.lock().unwrap().hot,
        &hot_before_rejection
    ));

    drop(sender);
    assert_eq!(receiver.wait(Duration::ZERO), Ok(()));
    assert_eq!(
        receiver.wait(Duration::ZERO),
        Err(RecvTimeoutError::Timeout)
    );
    assert!(matches!(
        receiver.try_recv(pending_bytes),
        Err(TryRecvError::Empty)
    ));
    std::fs::set_permissions(&lock, std::fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(td581_flush(&cache, &mut pending, &journal), 0);
    assert_eq!(std::fs::read_to_string(&journal).unwrap(), saved);
    assert_eq!(cache.lock().unwrap().unpersisted_local_events, 0);
    for index in 0..USAGE_PERSIST_CHANNEL_CAPACITY {
        let record = receiver.try_recv(0).unwrap();
        assert_eq!(record.path, journal);
        assert_eq!(record.line, queued_line(index));
    }
    assert!(matches!(
        receiver.try_recv(0),
        Err(TryRecvError::Disconnected)
    ));
}

#[test]
fn worker_refresh_preserves_unpersisted_local_confirmation() {
    let mut cache = worker_refresh_initialized_fixture();
    let disk_time = cache.loaded_at;
    let event = worker_refresh_confirmed_event_fixture();
    apply_usage_event_to_cache(&mut cache, &event, || {
        panic!("an initialized cache must not reload during local apply")
    });
    cache.unpersisted_local_events = 1;
    let local_prior = cache.hot.word_prior("дождь");
    let local_accepted = cache.hot.accepted_word_count("дождь");
    assert!(local_prior > 0.0);
    assert!(local_accepted > 0);
    assert!(usage_refresh_baseline(&cache, false).is_none());
    assert!(usage_refresh_baseline(&cache, true).is_none());

    // Independently exercise publication's defensive pending check, even with
    // an otherwise matching baseline. The capture helper refuses this state.
    let retained = Arc::clone(&cache.hot);
    let foreign = worker_refresh_foreign_hot_fixture();
    let foreign_identity = Arc::clone(&foreign);
    let readout_revision = super::super::candidate_gate::live_completion_cache_revision_for_tests();
    let rejected = publish_usage_refresh(&mut cache, &retained, foreign)
        .expect_err("foreign disk evidence must not erase unpersisted confirmation");
    assert!(Arc::ptr_eq(&rejected, &foreign_identity));
    assert!(Arc::ptr_eq(&cache.hot, &retained));
    assert_eq!(cache.hot.word_prior("дождь"), local_prior);
    assert_eq!(cache.hot.accepted_word_count("дождь"), local_accepted);
    assert_eq!(cache.hot.word_prior("ветер"), 0.0);
    assert_eq!(cache.loaded_at, disk_time);
    assert_eq!(cache.unpersisted_local_events, 1);
    assert_eq!(
        super::super::candidate_gate::live_completion_cache_revision_for_tests(),
        readout_revision,
        "a refused refresh must not invalidate the current completed readout"
    );
}

#[test]
fn worker_refresh_rejects_local_cow_even_after_persistence_ack() {
    let mut cache = worker_refresh_initialized_fixture();
    let disk_time = cache.loaded_at;
    let retained = usage_refresh_baseline(&cache, false).expect("stale clean baseline");
    assert_eq!(retained.word_prior("дождь"), 0.0);
    cache.unpersisted_local_events = 1;
    apply_usage_event_to_cache(
        &mut cache,
        &worker_refresh_confirmed_event_fixture(),
        || panic!("a concurrent local update cannot reload disk"),
    );
    // The successful writer acknowledgement can complete before publication;
    // this local state models that ordering without performing filesystem I/O.
    cache.unpersisted_local_events = 0;
    let changed = Arc::clone(&cache.hot);
    let local_prior = cache.hot.word_prior("дождь");
    let local_accepted = cache.hot.accepted_word_count("дождь");
    assert!(local_prior > 0.0);
    assert!(local_accepted > 0);
    assert!(!Arc::ptr_eq(&changed, &retained));
    assert_eq!(retained.word_prior("дождь"), 0.0);
    let foreign = worker_refresh_foreign_hot_fixture();
    let foreign_identity = Arc::clone(&foreign);
    let rejected = publish_usage_refresh(&mut cache, &retained, foreign)
        .expect_err("pending zero cannot authorize replacing a changed COW snapshot");
    assert!(Arc::ptr_eq(&rejected, &foreign_identity));
    assert!(Arc::ptr_eq(&cache.hot, &changed));
    assert_eq!(cache.hot.word_prior("дождь"), local_prior);
    assert_eq!(cache.hot.accepted_word_count("дождь"), local_accepted);
    assert_eq!(cache.loaded_at, disk_time);
    assert_eq!(cache.unpersisted_local_events, 0);
}

#[test]
fn worker_refresh_publishes_foreign_hot_and_invalidates_completed_readouts() {
    let mut cache = worker_refresh_initialized_fixture();
    let retained = usage_refresh_baseline(&cache, false).expect("stale clean baseline");
    let foreign = worker_refresh_foreign_hot_fixture();
    let foreign_identity = Arc::clone(&foreign);
    let foreign_prior = foreign.word_prior("ветер");
    assert!(foreign_prior > 0.0);
    assert_eq!(cache.hot.word_prior("ветер"), 0.0);
    let readout_revision = super::super::candidate_gate::live_completion_cache_revision_for_tests();
    let publication_started = Instant::now();
    assert!(publish_usage_refresh(&mut cache, &retained, foreign).is_ok());
    assert!(Arc::ptr_eq(&cache.hot, &foreign_identity));
    assert_eq!(retained.word_prior("ветер"), 0.0);
    assert_eq!(cache.hot.word_prior("ветер"), foreign_prior);
    assert_eq!(cache.hot.accepted_word_count("ветер"), 0);
    assert!(cache.loaded_at.expect("new disk snapshot time") >= publication_started);
    assert_eq!(cache.unpersisted_local_events, 0);
    assert_ne!(
        super::super::candidate_gate::live_completion_cache_revision_for_tests(),
        readout_revision,
        "foreign evidence must retire scores computed against old usage"
    );
    assert!(usage_refresh_baseline(&cache, false).is_none());
    assert!(usage_refresh_baseline(&cache, true).is_some());

    cache.loaded_at = Some(Instant::now() - Duration::from_secs(2));
    let retained = usage_refresh_baseline(&cache, false).expect("stale clean baseline");
    let identical = worker_refresh_foreign_hot_fixture();
    assert!(equivalent_default_usage(&retained, &identical, true, true));
    assert!(!equivalent_default_usage(
        &retained, &identical, false, true
    ));
    assert!(!equivalent_default_usage(
        &retained, &identical, true, false
    ));
    let mut tiny_change = (*identical).clone();
    tiny_change.apply_event(&worker_refresh_confirmed_event_fixture());
    assert!(!equivalent_default_usage(
        &retained,
        &tiny_change,
        true,
        true
    ));

    let readout_revision = super::super::candidate_gate::live_completion_cache_revision_for_tests();
    let replacement = Arc::clone(&identical);
    assert!(publish_usage_refresh_with_policy(&mut cache, &retained, identical, true).is_ok());
    assert!(Arc::ptr_eq(&cache.hot, &replacement));
    assert!(!Arc::ptr_eq(&cache.hot, &retained));
    assert!(usage_refresh_baseline(&cache, false).is_none());
    assert_eq!(
        super::super::candidate_gate::live_completion_cache_revision_for_tests(),
        readout_revision,
        "an equal refresh from the default profile preserves completed scores"
    );
    let identical = worker_refresh_foreign_hot_fixture();
    assert!(equivalent_default_usage(&retained, &identical, true, true));
    assert!(publish_usage_refresh_with_policy(&mut cache, &retained, identical, true).is_err());
    assert!(Arc::ptr_eq(&cache.hot, &replacement));
}

#[test]
fn worker_refresh_force_cannot_bypass_pending_or_local_reset_disk_age() {
    let mut cache = worker_refresh_initialized_fixture();
    cache.loaded_at = Some(Instant::now());
    assert!(usage_refresh_baseline(&cache, false).is_none());
    assert!(usage_refresh_baseline(&cache, true).is_some());
    cache.unpersisted_local_events = 1;
    assert!(usage_refresh_baseline(&cache, false).is_none());
    assert!(usage_refresh_baseline(&cache, true).is_none());
    cache.unpersisted_local_events = 0;
    cache.loaded_at = Some(Instant::now() - Duration::from_secs(2));
    let disk_time = cache.loaded_at;
    assert!(usage_refresh_baseline(&cache, false).is_some());
    cache.unpersisted_local_events = 1;
    apply_usage_event_to_cache(
        &mut cache,
        &worker_refresh_confirmed_event_fixture(),
        || panic!("local apply cannot disguise stale disk evidence with a new load"),
    );
    assert_eq!(
        cache.loaded_at, disk_time,
        "typing must not reset foreign-refresh age"
    );
    assert!(usage_refresh_baseline(&cache, false).is_none());
    // Simulated successful persistence acknowledgement exposes the same stale
    // disk time; a recent local apply must not impose another one-second delay.
    cache.unpersisted_local_events = 0;
    assert!(usage_refresh_baseline(&cache, false).is_some());
}

#[test]
fn td530_context_free_address_matches_incremental_and_compiled_memory() {
    super::super::prefix_crystal::test_model();
    let mut counts = UsageCounts::default();
    let mut hot = UsageHotState::default();
    for (word, expected) in [
        ("проверка", Some("проверка")),
        ("проверка", Some("проверка")),
        ("проверить", None),
    ] {
        let event =
            UsageEvent::from_typing_memory_event(&TypingMemoryEvent::accepted_ime("", word)[0]);
        add_usage_event_count(&mut counts, &event);
        hot.apply_event(&event);
        let cold = UsageHotState::from_counts(&counts);
        for snapshot in [&cold, &hot] {
            assert_eq!(snapshot.standalone_ime_extension("про"), expected);
            assert_eq!(snapshot.standalone_ime_extension("проверка"), None);
            assert_eq!(snapshot.standalone_ime_extension(""), None);
            assert_eq!(snapshot.standalone_ime_extension("дру"), None);
        }
    }
    assert_eq!(hot.standalone_ime_extension("проверк"), Some("проверка"));
    assert_eq!(hot.accepted_word_count("проверка"), 10);
}

#[test]
fn td530_counts_without_an_exact_completion_receipt_cannot_open_an_address() {
    super::super::prefix_crystal::test_model();
    let event = r#"{"ts":1,"kind":"accepted_ime","word":"дождь","context":[],"to":"дождь","source":"ime","operation":"completion"}"#;
    let mut counts = UsageCounts::default();
    add_usage_event_counts(&mut counts, event);
    assert_eq!(
        UsageHotState::from_counts(&counts).standalone_ime_extension("дож"),
        Some("дождь")
    );
    for row in [
        event.replace("accepted_ime", "typed"),
        event.replace("\"to\":\"дождь\"", "\"to\":\"идёт дождь\""),
        event.replace("[]", "[\"идёт\"]"),
        event.replace("\"ime\"", "\"autocorrect\""),
        event.replace("\"completion\"", "\"replacement\""),
    ] {
        assert_eq!(
            snapshot_from_usage_events_for_tests(&row).standalone_ime_extension("дож"),
            None
        );
    }
    let mut missing = counts.clone();
    missing.transition_attract.clear();
    assert_eq!(
        UsageHotState::from_counts(&missing).standalone_ime_extension("дож"),
        None
    );
    counts.accepted_words.insert("дождь".to_owned(), 0);
    assert_eq!(
        UsageHotState::from_counts(&counts).standalone_ime_extension("дож"),
        None
    );
}

#[test]
fn td533_equal_length_rotation_keeps_the_later_refusal_on_every_reload() {
    let dir = std::env::temp_dir().join(format!("lay-usage-rotation-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let journal = dir.join("events");
    let cache = dir.join("counts");
    let padded = |kind: &str, word: &str, bytes: usize| {
        let line = format!(
            r#"{{"ts":1,"kind":"{kind}","word":"{word}","context":[],"to":"{word}","source":"ime","operation":"completion"}}"#
        );
        format!("{line}{}\n", " ".repeat(bytes - 1 - line.len()))
    };
    let mut text = padded("typed", "дом", 220);
    text.push_str(&padded("accepted_ime", "дождь", 220));
    text.push_str(&padded("typed", "дом", 250).repeat(2045));
    text.push_str(&padded("typed", "дом", 210));
    assert_eq!(text.len(), 511900);
    std::fs::write(&journal, &text).unwrap();
    let read = || {
        usage_snapshot_from_counts(load_usage_event_counts_from(&journal, Some(&cache)).unwrap())
    };
    let before = read();
    assert!(cache.is_file());
    assert_eq!(before.hot.accepted_word_count("дождь"), 5);
    assert_eq!(before.rejected_word_prior("дождь"), 0.);
    text.push_str(&padded("rejected_candidate", "дождь", 220));
    assert_eq!(text.len(), 512120);
    std::fs::write(&journal, &text).unwrap();
    compact_usage_events_if_needed(
        &journal,
        &crate::private_file::open_regular_file_for_read(&journal).unwrap(),
    );
    assert_eq!(std::fs::read_to_string(&journal).unwrap(), &text[220..]);
    for _ in 0..2 {
        let after = read();
        assert_eq!(after.hot.accepted_word_count("дождь"), 5);
        assert!(after.rejected_word_prior("дождь") > 0.);
        assert_eq!(after.hot.rejected_word_count_for_tests("дождь"), 8);
    }
    let current = journal_generation(&journal).unwrap();
    assert!(load_persisted_usage_counts(&cache, Some(current)).is_some());
    // A legacy or portable snapshot cannot attest a local journal generation.
    let mut old: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&cache).unwrap()).unwrap();
    old.as_object_mut().unwrap().remove("journal").unwrap();
    std::fs::write(&cache, serde_json::to_vec(&old).unwrap()).unwrap();
    assert!(load_persisted_usage_counts(&cache, Some(current)).is_none());
    assert!(load_persisted_usage_counts(&cache, None).is_some());
    assert!(read().rejected_word_prior("дождь") > 0.);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn td533_changed_generation_retries_once_without_installing_an_unstable_result() {
    let dir = std::env::temp_dir().join(format!("lay-usage-retry-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let journal = dir.join("events");
    let cache = dir.join("counts");
    let before = r#"{"ts":1,"kind":"accepted_ime","word":"дождь","context":[],"to":"дождь","source":"ime","operation":"completion"}"#;
    let after = before.replace("дождь", "ветер");
    assert_eq!(before.len(), after.len());
    for rotate_twice in [true, false] {
        std::fs::write(&journal, before).unwrap();
        let mut reads = 0;
        let result = read_journal_generation(&journal, Some(&cache), |file, len| {
            let text = read_rebuild_window(file, len);
            reads += 1;
            if reads == 1 || rotate_twice {
                let next = if reads == 1 { &after } else { before };
                crate::private_file::write_private_bytes_atomic(&journal, next.as_bytes()).unwrap();
            }
            text
        });
        assert_eq!(reads, 2);
        if rotate_twice {
            assert!(result.is_none());
            assert!(!cache.exists());
        } else {
            let counts = result.unwrap();
            assert!(!counts.accepted_words.contains_key("дождь"));
            assert_eq!(counts.accepted_words.get("ветер"), Some(&5));
            assert!(
                load_persisted_usage_counts(&cache, journal_generation(&journal).ok()).is_some()
            );
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn td533_unreadable_cold_journal_cannot_make_a_local_choice_unique() {
    super::super::prefix_crystal::test_model();
    let dir = std::env::temp_dir().join(format!("lay-usage-cold-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("journal");
    assert!(load_usage_event_counts_from(&path, None).is_some());
    std::fs::write(&path, "").unwrap();
    assert!(load_usage_event_counts_from(&path.join("not-a-directory"), None).is_none());
    let event =
        UsageEvent::from_typing_memory_event(&TypingMemoryEvent::accepted_ime("", "дождь")[0]);
    let mut cache = UsageCache::default();
    apply_usage_event_to_cache(&mut cache, &event, || UsageCounts {
        journal_unavailable: true,
        ..UsageCounts::default()
    });
    assert_eq!(cache.hot.accepted_word_count("дождь"), 5);
    assert_eq!(cache.hot.standalone_ime_extension("дож"), None);
    let mut stable = UsageCounts::default();
    add_usage_event_count(&mut stable, &event);
    let baseline = cache.hot.clone();
    let complete = Arc::new(UsageHotState::from_counts(&stable));
    publish_usage_refresh(&mut cache, &baseline, complete).unwrap();
    assert_eq!(cache.hot.standalone_ime_extension("дож"), Some("дождь"));
    std::fs::remove_dir_all(dir).unwrap();
}

thread_local! {
    static PAUSE_USAGE_PRUNE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

// Stop one test process after taking a private copy and before publishing it.
pub(super) fn observe_pending_usage_rotation(journal: &Path) {
    if PAUSE_USAGE_PRUNE.with(|gate| gate.replace(false)) {
        let root = journal.parent().unwrap();
        std::fs::write(root.join("prepared"), []).unwrap();
        wait_for_usage_peer(|| root.join("resume").exists());
    }
}

fn wait_for_usage_peer(mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(8);
    while !ready() {
        assert!(Instant::now() < deadline, "usage writer missed the barrier");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn td538_two_processes_keep_both_sides_of_a_rotation() {
    use std::fs;
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    use std::process::Command;

    const CHILD: &str = "LAY_TEST_USAGE_PRUNE_CHILD";
    let row = |kind: &str| {
        let entry = format!(
            r#"{{"ts":1,"kind":"{kind}","word":"дождь","context":[],"to":"дождь","source":"ime","operation":"completion"}}"#
        );
        format!("{entry}{}\n", " ".repeat(219 - entry.len()))
    };
    let accepted = row("accepted_ime");
    let rejected = row("rejected_candidate");
    if let Ok(flag) = std::env::var(CHILD) {
        let dir = std::env::current_dir().unwrap();
        assert_eq!(dir.parent(), Some(std::env::temp_dir().as_path()));
        assert!(dir
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("lay-td538-"));
        let first = match flag.as_str() {
            "accepted" => accepted,
            "rejected" => rejected,
            _ => panic!("unexpected writer role"),
        };
        PAUSE_USAGE_PRUNE.with(|gate| gate.set(true));
        journal_write::persist(&dir.join("events.jsonl"), &first).unwrap();
        assert!(dir.join("prepared").exists());
        return;
    }
    for (flag, first, second) in [
        ("accepted", &accepted, &rejected),
        ("rejected", &rejected, &accepted),
    ] {
        let root = std::env::temp_dir().join(format!("lay-td538-{}-{flag}", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
        let path = root.join("events.jsonl");
        let initial = format!("{{}}{}\n", " ".repeat(997))
            + &format!("{{}}{}\n", " ".repeat(97)).repeat(5109);
        assert_eq!(initial.len(), 511900);
        crate::private_file::write_private_text(&path, &initial).unwrap();
        // Keep the child libtest report out of the parent libtest stream.
        let log_path = root.join("child.log");
        let child_log = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&log_path)
            .unwrap();
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "nanda_wave::usage_prior::tests::td538_two_processes_keep_both_sides_of_a_rotation",
                "--color=never",
                "--format=pretty",
            ])
            .env(CHILD, flag)
            .current_dir(&root)
            .stdout(child_log.try_clone().unwrap())
            .stderr(child_log)
            .spawn()
            .unwrap();
        let read_child_log = || String::from_utf8_lossy(&fs::read(&log_path).unwrap()).into_owned();
        let prepared = root.join("prepared");
        wait_for_usage_peer(|| prepared.exists() || child.try_wait().unwrap().is_some());
        if !prepared.exists() {
            let status = child.wait().unwrap();
            panic!(
                "usage writer {flag} exited before preparation ({status})\n{}",
                read_child_log()
            );
        }
        // Probe the stable inode while the peer is stopped. On the old
        // writer append first, proving the exact loss without timing guesses.
        let lock =
            crate::private_file::open_private_lock_file(&root.join(".word_usage_events.lock"))
                .unwrap();
        let held = match lock.try_lock() {
            Ok(()) => false,
            Err(fs::TryLockError::WouldBlock) => true,
            Err(fs::TryLockError::Error(e)) => panic!("cannot check writer lock: {e}"),
        };
        drop(lock);
        if held {
            fs::write(root.join("resume"), []).unwrap();
        }
        journal_write::persist(&path, second).unwrap();
        if !held {
            assert!(fs::read_to_string(&path)
                .unwrap()
                .ends_with(&format!("{first}{second}")));
            fs::write(root.join("resume"), []).unwrap();
        }
        wait_for_usage_peer(|| child.try_wait().unwrap().is_some());
        let status = child.wait().unwrap();
        let log = read_child_log();
        assert!(status.success(), "usage writer {flag} {status}\n{log}");
        assert!(
            log.lines().any(|line| line
                .starts_with("test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured;")),
            "usage writer {flag} did not run the exact test\n{log}"
        );
        let final_text = fs::read_to_string(&path).unwrap();
        let want = format!("{}{first}{second}", &initial[1000..]);
        fs::remove_dir_all(&root).unwrap();
        assert!(
            final_text == want,
            "rotation lost peer event, phase {flag}, lock held {held}, bytes {} instead of {}",
            final_text.len(),
            want.len()
        );
        assert!(held, "rotation must hold the stable lock");
    }
}

#[test]
fn td538_refuses_redirected_non_private_or_unwritable_entries() {
    use std::fs;
    use std::os::unix::fs::{symlink, DirBuilderExt, PermissionsExt};

    let root = std::env::temp_dir().join(format!("lay-td538-bad-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
    let path = root.join("events.jsonl");
    let guard = root.join(".word_usage_events.lock");
    let sentinel = root.join("other");
    let persist = || journal_write::persist(&path, "{}\n");
    crate::private_file::write_private_text(&sentinel, "private").unwrap();

    for entry in [&guard, &path] {
        symlink(&sentinel, entry).unwrap();
        assert!(persist().is_err());
        assert!(entry.is_symlink());
        fs::remove_file(entry).unwrap();
        fs::hard_link(&sentinel, entry).unwrap();
        assert!(persist().is_err());
        fs::remove_file(entry).unwrap();
        assert!(std::process::Command::new("mkfifo")
            .arg(entry)
            .status()
            .unwrap()
            .success());
        assert!(persist().is_err());
        fs::remove_file(entry).unwrap();
        assert!(!path.exists());
        fs::create_dir(entry).unwrap();
        assert!(persist().is_err());
        fs::remove_dir(entry).unwrap();
    }
    assert_eq!(fs::read_to_string(&sentinel).unwrap(), "private");
    let alias = root.join("redirect");
    symlink(&root, &alias).unwrap();
    assert!(journal_write::persist(&alias.join("events.jsonl"), "{}\n").is_err());
    assert!(journal_write::persist(&guard, "{}\n").is_err());
    assert!(!path.exists());

    fs::set_permissions(&guard, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(persist().is_err());
    assert!(!path.exists());
    fs::set_permissions(&guard, fs::Permissions::from_mode(0o600)).unwrap();
    crate::private_file::write_private_text(&path, "initial\n").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o400)).unwrap();
    if fs::OpenOptions::new().append(true).open(&path).is_err() {
        assert!(persist().is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "initial\n");
    }
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    persist().unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "initial\n{}\n");
    assert_eq!(guard.metadata().unwrap().len(), 0);
    for entry in [&path, &guard] {
        assert_eq!(
            entry.metadata().unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    fs::remove_dir_all(&root).unwrap();
}

#[cfg(target_os = "linux")]
#[test]
fn td538_waiting_writer_uses_the_new_generation_or_refuses_a_moved_lock() {
    use std::fs;
    use std::os::unix::fs::DirBuilderExt;

    let root = std::env::temp_dir().join(format!("lay-td538-rebind-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
    let dir = root.canonicalize().unwrap();
    let path = dir.join("events.jsonl");
    let guard = dir.join(".word_usage_events.lock");
    for swap_lock in [false, true] {
        let lock = crate::private_file::open_private_lock_file(&guard).unwrap();
        lock.lock().unwrap();
        crate::private_file::write_private_text(&path, "original\n").unwrap();
        let other = path.clone();
        let writer = std::thread::spawn(move || journal_write::persist(&other, "new\n"));
        // Only this test process and the synthetic lock's descriptors.
        wait_for_usage_peer(|| {
            fs::read_dir("/proc/self/fd")
                .unwrap()
                .flatten()
                .filter_map(|fd| fd.path().read_link().ok())
                .filter(|target| *target == guard)
                .count()
                == 2
        });
        assert!(!writer.is_finished());
        assert_eq!(fs::read_to_string(&path).unwrap(), "original\n");
        crate::private_file::write_private_bytes_atomic(&path, b"rotated\n").unwrap();
        if swap_lock {
            crate::private_file::write_private_bytes_atomic(&guard, b"").unwrap();
        }
        drop(lock);
        wait_for_usage_peer(|| writer.is_finished());
        assert_eq!(writer.join().unwrap().is_err(), swap_lock);
        let expected = if swap_lock {
            "rotated\n"
        } else {
            "rotated\nnew\n"
        };
        assert_eq!(fs::read_to_string(&path).unwrap(), expected);
    }
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn td594_derived_cache_cannot_replace_the_profile_inputs_or_locks() {
    use std::fs;
    use std::os::unix::fs::{symlink, DirBuilderExt};

    let dir = std::env::temp_dir().join(format!("lay-td594-cache-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let journal = dir.join("events.jsonl");
    let row = "{\"ts\":1,\"kind\":\"typed\",\"word\":\"рубеж\"}\n";
    fs::write(&journal, row).unwrap();
    let feedback = dir.join("feedback.json");
    let legacy = dir.join("legacy.json");
    let alias = dir.join("alias");
    symlink(&dir, &alias).unwrap();
    let other = dir.join("other");
    fs::create_dir(&other).unwrap();
    let overlaps = |cache: &Path| {
        usage_cache_overlaps_profile(cache, &journal, Some(&feedback), Some(&legacy))
    };
    for (protected, sentinel) in [
        (journal.with_file_name(journal_write::LOCK), ""),
        (restorations::lock_path(&journal), ""),
        (restorations::path(&journal), "{\"рубеж\":[\"prior\"]}"),
        (feedback.clone(), "{\"snapshot\":true}"),
        (legacy.clone(), "{\"legacy\":true}"),
    ] {
        fs::write(&protected, sentinel).unwrap();
        let indirect = alias.join(protected.file_name().unwrap());
        for destination in [&protected, &indirect] {
            assert!(overlaps(destination));
            let cache = (!overlaps(destination)).then_some(destination.as_path());
            let counts = load_usage_event_counts_from(&journal, cache).unwrap();
            assert_eq!(counts.words.get("рубеж"), Some(&1));
            assert_eq!(fs::read_to_string(&protected).unwrap(), sentinel);
        }
        assert!(!overlaps(&other.join(protected.file_name().unwrap())));
    }
    let portable = other.join("standalone.json");
    fs::write(&portable, "{\"portable\":true}").unwrap();
    let import_link = dir.join("portable-link.json");
    symlink(&portable, &import_link).unwrap();
    assert!(usage_cache_overlaps_profile(
        &portable,
        &journal,
        Some(&import_link),
        None
    ));
    assert_eq!(
        fs::read_to_string(&portable).unwrap(),
        "{\"portable\":true}"
    );
    let ordinary = other.join("counts.json");
    let late = dir.join("late-link");
    let chain = dir.join("nested-link");
    symlink("other/counts.json", &late).unwrap();
    symlink("late-link", &chain).unwrap();
    for input in [&late, &chain] {
        assert!(usage_cache_overlaps_profile(
            &ordinary,
            &journal,
            Some(input),
            None
        ));
        assert!(usage_cache_overlaps_profile(
            &ordinary,
            &journal,
            None,
            Some(input)
        ));
        assert!(!usage_cache_overlaps_profile(
            &other.join("another"),
            &journal,
            Some(input),
            None
        ));
    }
    assert!(!ordinary.exists());
    assert!(!overlaps(&ordinary));
    assert_eq!(
        load_usage_event_counts_from(&journal, Some(&ordinary))
            .unwrap()
            .words
            .get("рубеж"),
        Some(&1)
    );
    assert!(ordinary.is_file());
    // A formerly absent link can resolve to a cache on the next launch.
    assert!(load_portable_usage_counts(&chain).is_none());
    let bound = load_persisted_usage_counts(&ordinary, None).unwrap();
    assert_eq!(bound.words.get("рубеж"), Some(&1));
    let feedback_copy = dir.join("independent-feedback");
    let exported = encode_usage_counts_snapshot(&bound, row.len() as u64, None).unwrap();
    fs::write(&feedback_copy, exported).unwrap();
    fs::remove_file(&late).unwrap();
    symlink("independent-feedback", &late).unwrap();
    assert_eq!(load_portable_usage_counts(&chain).unwrap(), bound);
    assert!(!usage_cache_overlaps_profile(
        &ordinary,
        &journal,
        Some(&chain),
        None
    ));
    assert_eq!(fs::read_to_string(&journal).unwrap(), row);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn td585_bad_derived_paths_cannot_block_rebuild_or_replace_their_targets() {
    use std::fs;
    use std::os::unix::fs::{symlink, DirBuilderExt, FileTypeExt, PermissionsExt};

    let dir = std::env::temp_dir().join(format!("lay-td585-cache-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let journal = dir.join("events");
    let snapshot = dir.join("valid");
    let linked = dir.join("linked");
    let hard_linked = dir.join("hard-linked");
    let fifo = dir.join("fifo");
    let fifo_link = dir.join("fifo-link");
    let row = "{\"ts\":1,\"kind\":\"accepted_ime\",\"word\":\"дождь\",\"to\":\"дождь\",\"source\":\"ime\",\"operation\":\"completion\"}\n";
    crate::private_file::write_private_text(&journal, row).unwrap();
    let (len, generation) = journal_generation(&journal).unwrap();
    let mut cached = UsageCounts::default();
    cached.accepted_words.insert("ложный".to_owned(), 99);
    persist_usage_counts_snapshot_to_path(&snapshot, &cached, len, generation).unwrap();
    let saved = fs::read(&snapshot).unwrap();
    let load = |path: &Path| load_usage_event_counts_from(&journal, Some(path));
    assert_eq!(
        load(&snapshot).unwrap().accepted_words.get("ложный"),
        Some(&99)
    );
    symlink(&snapshot, &linked).unwrap();
    fs::hard_link(&snapshot, &hard_linked).unwrap();
    assert!(std::process::Command::new("mkfifo")
        .args(["-m", "600"])
        .arg(&fifo)
        .status()
        .unwrap()
        .success());
    symlink(&fifo, &fifo_link).unwrap();

    let (send, receive) = std::sync::mpsc::channel();
    let source = journal.clone();
    let paths = [
        linked.clone(),
        hard_linked.clone(),
        fifo.clone(),
        fifo_link.clone(),
    ];
    let worker = std::thread::spawn(move || {
        for path in paths {
            let rebuilt = load_usage_event_counts_from(&source, Some(&path)).unwrap();
            assert_eq!(rebuilt.accepted_words.get("дождь"), Some(&5));
            assert!(!rebuilt.accepted_words.contains_key("ложный"));
        }
        send.send(()).unwrap();
    });
    receive
        .recv_timeout(std::time::Duration::from_secs(3))
        .unwrap();
    worker.join().unwrap();

    assert_eq!(fs::read(&snapshot).unwrap(), saved);
    assert_eq!(fs::read(&hard_linked).unwrap(), saved);
    assert!(fs::symlink_metadata(&linked).unwrap().is_symlink());
    assert!(fs::symlink_metadata(&fifo).unwrap().file_type().is_fifo());
    assert!(fs::symlink_metadata(&fifo_link).unwrap().is_symlink());
    fs::remove_file(hard_linked).unwrap();
    fs::write(&snapshot, "not a snapshot").unwrap();
    assert_eq!(
        load(&snapshot).unwrap().accepted_words.get("дождь"),
        Some(&5)
    );
    assert!(load_persisted_usage_counts(&snapshot, Some((len, generation))).is_some());
    assert_eq!(
        fs::metadata(&snapshot).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let alias = dir.join("directory-link");
    symlink(&dir, &alias).unwrap();
    for path in [journal.clone(), alias.join("events")] {
        assert_eq!(load(&path).unwrap().accepted_words.get("дождь"), Some(&5));
        assert_eq!(fs::read_to_string(&journal).unwrap(), row);
    }
    let rebuilt = load(&snapshot).unwrap();
    let other = dir.join("other").join("events");
    assert_eq!(load(&other).unwrap().accepted_words.get("дождь"), Some(&5));
    assert!(other.is_file());

    let rotated = row.replace("дождь", "земля");
    crate::private_file::write_private_bytes_atomic(&journal, rotated.as_bytes()).unwrap();
    assert_ne!(
        journal_generation(&journal).unwrap().1.inode,
        generation.inode
    );
    assert_eq!(
        persist_rebuilt_usage_counts_snapshot(
            &alias.join("events"),
            &journal,
            &rebuilt,
            (len, generation),
        )
        .unwrap_err()
        .kind(),
        std::io::ErrorKind::InvalidInput,
    );
    assert_eq!(fs::read_to_string(&journal).unwrap(), rotated);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn td560_a_valid_snapshot_does_not_authorize_an_indirect_journal() {
    use std::fs;
    use std::os::unix::fs::{symlink, DirBuilderExt};

    let dir = std::env::temp_dir().join(format!("lay-td560-source-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let source = dir.join("source");
    let path = dir.join("events");
    let cache = dir.join("counts");
    let load = |p: &Path| load_usage_event_counts_from(p, Some(&cache));
    assert!(load(&path).unwrap().accepted_words.is_empty());
    assert!(!cache.exists());
    symlink(&source, &path).unwrap();
    assert!(load(&path).is_none());
    let row = r#"{"ts":1,"kind":"accepted_ime","word":"дождь","context":[],"to":"дождь","source":"ime","operation":"completion"}"#;
    crate::private_file::write_private_text(&source, row).unwrap();
    assert_eq!(load(&source).unwrap().accepted_words.get("дождь"), Some(&5));
    let saved = fs::read(&cache).unwrap();
    let generation = journal_generation(&source).unwrap();
    assert!(load_persisted_usage_counts(&cache, Some(generation)).is_some());
    assert!(load(&path).is_none());
    assert!(read_last_usage_event(&path).is_none());
    assert_eq!(fs::read(&cache).unwrap(), saved);
    fs::remove_file(&path).unwrap();
    fs::hard_link(&source, &path).unwrap();
    assert!(load(&path).is_none());
    assert!(read_usage_events_text(&path).is_none());
    fs::remove_file(&path).unwrap();
    fs::rename(&source, &path).unwrap();
    assert_eq!(load(&path).unwrap().accepted_words.get("дождь"), Some(&5));
    assert!(read_last_usage_event(&path).is_some());
    assert_eq!(fs::read_to_string(&path).unwrap(), row);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn td560_read_descriptor_survives_rename_and_retries_short_reads_once() {
    use std::fs;
    use std::os::unix::fs::DirBuilderExt;

    let dir = std::env::temp_dir().join(format!("lay-td560-read-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let path = dir.join("events");
    for truncate in [false, true] {
        crate::private_file::write_private_bytes_atomic(&path, b"before").unwrap();
        let next = if truncate { "new" } else { "second" };
        let mut calls = 0;
        let text = read_stable_journal(
            &path,
            || panic!("existing journal"),
            |file, source| {
                assert_eq!(descriptor_generation(file), Some(source));
                calls += 1;
                if calls == 1 {
                    if truncate {
                        fs::write(&path, next).unwrap();
                    } else {
                        crate::private_file::write_private_bytes_atomic(&path, next.as_bytes())
                            .unwrap();
                    }
                }
                let text = read_rebuild_window(file, source.0);
                if calls == 1 {
                    assert_ne!(descriptor_generation(file), Some(source));
                    assert_eq!(text.as_deref(), (!truncate).then_some("before"));
                } else {
                    assert_eq!(descriptor_generation(file), Some(source));
                }
                text
            },
        );
        assert_eq!(text.as_deref(), Some(next));
        assert_eq!(calls, 2);
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn td560_rebuild_and_recent_windows_keep_their_byte_boundaries() {
    use std::fs;
    use std::os::unix::fs::DirBuilderExt;

    let dir = std::env::temp_dir().join(format!("lay-td560-window-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let path = dir.join("events");
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&path)
        .unwrap();
    let tail = USAGE_EVENTS_MAX_BYTES;
    let full = USAGE_EVENTS_FULL_REBUILD_MAX_BYTES;
    for len in [0, tail, tail + 1, full, full + 1] {
        file.set_len(len).unwrap();
        let want = if len <= full { len } else { tail };
        assert_eq!(read_rebuild_window(&file, len).unwrap().len() as u64, want);
        assert_eq!(
            read_usage_events_text(&path).unwrap().len() as u64,
            len.min(tail)
        );
    }
    let bytes = b"\xd0\xb4\nx\xff";
    fs::write(&path, bytes).unwrap();
    let len = bytes.len() as u64;
    assert_eq!(read_journal_window(&file, len, len).unwrap(), "д\nx�");
    assert_eq!(read_journal_window(&file, len, len - 1).unwrap(), "x�");
    assert_eq!(read_journal_window(&file, len, 2).unwrap(), "x�");
    assert_eq!(read_journal_window(&file, len, 0).unwrap(), "");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn signed_phase_budget_survives_reload_without_clipping_usage() {
    // Match lexical rebuild order to isolate the cap from cluster ordering.
    let a = "op=completion|src=ime|lang=ru|n=1|delta=0|from=4|to=4|edit=1|pos=2";
    let b = "op=completion|src=ime|lang=ru|n=1|delta=0|from=4|to=4|edit=1|pos=3";
    for kind in ["accepted_ime", "rejected_candidate"] {
        let mut hot = UsageHotState::default();
        let mut counts = UsageCounts::default();
        for (i, surface) in [a, a, a, b].into_iter().enumerate() {
            if i == 1 {
                hot = UsageHotState::from_counts(&counts);
            }
            let row = serde_json::json!({
                "ts": i + 1, "word": "слово", "context": [], "kind": kind,
                "to": "слово", "source": "ime", "operation": "completion", "surface": surface
            });
            let text = row.to_string();
            let event = usage_events_from_jsonl(&text).next().unwrap();
            hot.apply_event(&event);
            add_usage_event_count(&mut counts, &event);
        }
        let rebuilt = UsageHotState::from_counts(&counts);
        let full = hot.surface_coverage(a);
        assert_eq!(full.observed, if kind == "accepted_ime" { 15 } else { 24 });
        for surface in [a, b] {
            let actual = hot.phase_witness(surface);
            assert!(actual.supported);
            assert_eq!(
                actual,
                rebuilt.phase_witness(surface),
                "phase budget {kind}"
            );
        }
        assert!(hot == rebuilt, "phase budget internals {kind}");
    }
}
