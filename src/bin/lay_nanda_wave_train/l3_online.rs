#[path = "l3_online/feedback.rs"]
mod feedback;
#[path = "l3_online/journal.rs"]
mod journal;
#[path = "l3_online/proof_chain.rs"]
mod proof_chain;
#[path = "l3_online/remote_proof.rs"]
mod remote_proof;
#[path = "l3_online/selector.rs"]
mod selector;

use feedback::{
    enforce_relation_bound, insert_relation_observation, relation_observation, ObservationSource,
    OnlineState, UsageEvent, DIRECT_STATE_FORMAT, LEGACY_STATE_FORMAT, PROOF_PIPELINE_REVISION,
    STATE_FORMAT,
};
use proof_chain::attempt_relation;
use selector::select_impact_probe;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

struct Paths {
    root: PathBuf,
    usage_events: PathBuf,
    base: PathBuf,
    manifest: PathBuf,
    state: PathBuf,
    full_proof_corpus: PathBuf,
    full_proof_surface: PathBuf,
    full_proof_runner: Option<PathBuf>,
}

impl Paths {
    fn discover() -> io::Result<Self> {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME is not set"))?;
        let wave = home.join(".local/share/lay/nanda_wave");
        let root = wave.join("l3-online");
        let proof_root = wave.join("l3-proof");
        Ok(Self {
            usage_events: wave.join("word_usage_events.jsonl"),
            base: wave.join("l3_context_phase.nwpc"),
            manifest: wave.join("l3_context_phase.runtime.json"),
            state: root.join("state.json"),
            full_proof_corpus: std::env::var_os("LAY_L3_ONLINE_FULL_PROOF_CORPUS")
                .map(PathBuf::from)
                .unwrap_or_else(|| proof_root.join("fixed-base-corpus-80k.txt")),
            full_proof_surface: std::env::var_os("LAY_L3_ONLINE_FULL_PROOF_SURFACE")
                .map(PathBuf::from)
                .unwrap_or_else(|| proof_root.join("surface-geometry-exact.jsonl")),
            full_proof_runner: std::env::var_os("LAY_L3_ONLINE_FULL_PROOF_RUNNER")
                .map(PathBuf::from),
            root,
        })
    }
}

pub(super) fn run(args: &[String]) -> io::Result<()> {
    let once = args.iter().any(|arg| arg == "--once");
    let replay_existing = args.iter().any(|arg| arg == "--replay-existing-feedback");
    let poll_ms = arg_u64(args, "--poll-ms").unwrap_or(5_000).max(250);
    let paths = Paths::discover()?;
    fs::create_dir_all(&paths.root)?;
    ensure_manifest(&paths)?;
    let loaded = load_state(&paths.state)?;
    let state_exists = loaded.is_some();
    let (mut state, migrated) = loaded.unwrap_or_default();

    if initialize_source_cursor(&paths, &mut state, state_exists)? {
        println!(
            "{}",
            serde_json::json!({
                "kind": "l3_online_initialized",
                "manifest": paths.manifest,
                "proof_pipeline_revision": state.proof_pipeline_revision,
                "source_offset": state.source_offset,
                "source_inode": state.source_inode,
                "historical_events_replayed": false,
            })
        );
    }
    if replay_existing || migrated {
        println!("{}", replay_existing_feedback(&paths, &mut state)?);
        save_state(&paths.state, &state)?;
    }

    if once {
        return process_once(&paths, &mut state);
    }

    let mut failed_cycles = 0_u32;
    loop {
        match process_once(&paths, &mut state) {
            Ok(()) => failed_cycles = 0,
            Err(error) => {
                failed_cycles = failed_cycles.saturating_add(1);
                eprintln!("lay-l3-online cycle failed: {error}");
            }
        }
        thread::sleep(Duration::from_millis(cycle_delay_ms(
            poll_ms,
            failed_cycles,
        )));
    }
}

fn cycle_delay_ms(poll_ms: u64, failed_cycles: u32) -> u64 {
    if failed_cycles == 0 {
        return poll_ms;
    }
    poll_ms
        .max(5_000)
        .saturating_mul(1_u64 << failed_cycles.min(6))
        .min(poll_ms.max(300_000))
}

fn initialize_source_cursor(
    paths: &Paths,
    state: &mut OnlineState,
    state_exists: bool,
) -> io::Result<bool> {
    // A persisted empty cursor is also initialized. Its first journal may
    // have been created while the trainer was stopped.
    if state_exists {
        return Ok(false);
    }
    journal::initialize_cursor(&paths.usage_events, state)?;
    save_state(&paths.state, state)?;
    Ok(true)
}

fn process_once(paths: &Paths, state: &mut OnlineState) -> io::Result<()> {
    let batch = journal::read_new_events(&paths.usage_events, state)?;
    match batch.mode {
        journal::JournalReadMode::Append => {}
        journal::JournalReadMode::Compacted => {
            state.feedback.journal_compactions =
                state.feedback.journal_compactions.saturating_add(1);
        }
        journal::JournalReadMode::Reanchored => {
            state.feedback.journal_reanchors_without_overlap = state
                .feedback
                .journal_reanchors_without_overlap
                .saturating_add(1);
        }
    }
    let mut observations = 0_usize;
    let mut direct_observations = 0_usize;
    let mut partial_ime_edit_observations = 0_usize;
    for line in batch.text.lines() {
        let Ok(event) = serde_json::from_str::<UsageEvent>(line) else {
            continue;
        };
        let Some(observation) = relation_observation(state, &event) else {
            continue;
        };
        observations = observations.saturating_add(1);
        match observation.source {
            ObservationSource::DirectCorrection => {
                direct_observations = direct_observations.saturating_add(1)
            }
            ObservationSource::PartialImeEdit => {
                partial_ime_edit_observations = partial_ime_edit_observations.saturating_add(1)
            }
        }
        insert_relation_observation(state, observation);
    }
    enforce_relation_bound(state);
    save_state(&paths.state, state)?;

    let ready = select_impact_probe(state);
    let Some(key) = ready else {
        if observations > 0 || batch.mode != journal::JournalReadMode::Append {
            println!(
                "{}",
                serde_json::json!({
                    "kind": "l3_online_feedback_recorded",
                    "journal_mode": format!("{:?}", batch.mode),
                    "journal_overlap_lines": batch.overlap_lines,
                    "new_observations": observations,
                    "direct_correction_observations": direct_observations,
                    "partial_ime_edit_observations": partial_ime_edit_observations,
                    "causal_ime_choice_observations": 0,
                    "proof_pipeline_revision": state.proof_pipeline_revision,
                    "pending_relations": state.pending.len(),
                    "recent_ime_rejections": 0,
                })
            );
        }
        return Ok(());
    };

    let relation = state.pending.get(&key).cloned().expect("ready relation");
    let generation = state.generation.saturating_add(1);
    let report = attempt_relation(paths, generation, &relation)?;
    let passed = report.get("verdict").and_then(|value| value.as_str()) == Some("PASS");
    state.generation = generation;
    if passed {
        state.pending.remove(&key);
        state.admitted_deltas = state.admitted_deltas.saturating_add(1);
    } else if let Some(relation) = state.pending.get_mut(&key) {
        relation.last_attempted_episodes = relation.independent_episodes();
    }
    save_state(&paths.state, state)?;
    println!("{report}");
    Ok(())
}

fn replay_existing_feedback(
    paths: &Paths,
    state: &mut OnlineState,
) -> io::Result<serde_json::Value> {
    if state.replayed_source_bytes > 0 {
        return Ok(serde_json::json!({
            "kind": "l3_online_feedback_replay",
            "status": "already_completed",
            "source_bytes": state.replayed_source_bytes,
            "proof_pipeline_revision": state.proof_pipeline_revision,
            "pending_relations": state.pending.len(),
            "runtime_authority": false,
        }));
    }
    let snapshot = journal::read_full_snapshot(&paths.usage_events)?;
    let text = snapshot.text();
    let mut parsed_events = 0_usize;
    let mut observations = 0_usize;
    let mut direct_observations = 0_usize;
    let mut partial_ime_edit_observations = 0_usize;
    for line in text.lines() {
        let Ok(event) = serde_json::from_str::<UsageEvent>(line) else {
            continue;
        };
        parsed_events = parsed_events.saturating_add(1);
        state.feedback.replayed_events = state.feedback.replayed_events.saturating_add(1);
        let Some(observation) = relation_observation(state, &event) else {
            continue;
        };
        observations = observations.saturating_add(1);
        match observation.source {
            ObservationSource::DirectCorrection => {
                direct_observations = direct_observations.saturating_add(1)
            }
            ObservationSource::PartialImeEdit => {
                partial_ime_edit_observations = partial_ime_edit_observations.saturating_add(1)
            }
        }
        insert_relation_observation(state, observation);
    }
    enforce_relation_bound(state);
    state.replayed_source_bytes = snapshot.complete_bytes();
    snapshot.anchor(state);
    Ok(serde_json::json!({
        "kind": "l3_online_feedback_replay",
        "status": "completed",
        "source_bytes": state.replayed_source_bytes,
        "parsed_events": parsed_events,
        "relation_observations": observations,
        "direct_correction_observations": direct_observations,
        "partial_ime_edit_observations": partial_ime_edit_observations,
        "causal_ime_choice_observations": 0,
        "proof_pipeline_revision": state.proof_pipeline_revision,
        "pending_relations": state.pending.len(),
        "ready_relations": state.pending.values().filter(|relation| relation.ready_for_impact_probe()).count(),
        "runtime_authority": false,
    }))
}

fn ensure_manifest(paths: &Paths) -> io::Result<()> {
    if paths.manifest.is_file() {
        return Ok(());
    }
    if !paths.base.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("L3 base package is missing: {}", paths.base.display()),
        ));
    }
    lay::nanda_wave::initialize_l3_context_composite_manifest(&paths.manifest, &paths.base)?;
    Ok(())
}

fn load_state(path: &Path) -> io::Result<Option<(OnlineState, bool)>> {
    let file = match lay::private_file::open_regular_file_for_read(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(None);
        }
        Err(error) => return Err(error),
    };
    check_state_metadata(&file.metadata()?)?;
    let mut state: OnlineState =
        serde_json::from_reader(io::BufReader::new(file)).map_err(io::Error::other)?;
    if state.format == LEGACY_STATE_FORMAT {
        state.format = STATE_FORMAT.to_string();
        state.proof_pipeline_revision = PROOF_PIPELINE_REVISION;
        state.source_offset = 0;
        state.source_device = 0;
        state.source_inode = 0;
        state.source_tail_hashes.clear();
        state.pending.clear();
        state.event_ordinal = 0;
        state.replayed_source_bytes = 0;
        state.feedback = Default::default();
        return Ok(Some((state, true)));
    }
    if state.format == DIRECT_STATE_FORMAT {
        state.format = STATE_FORMAT.to_string();
        state.proof_pipeline_revision = PROOF_PIPELINE_REVISION;
        for (key, relation) in &mut state.pending {
            if relation.episode_ids.is_empty() {
                relation.episode_ids = relation
                    .scenes
                    .iter()
                    .enumerate()
                    .map(|(index, _)| format!("v2-{key}-{index}"))
                    .collect();
            }
        }
        return Ok(Some((state, true)));
    }
    if state.format != STATE_FORMAT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("unsupported L3 online state format: {}", state.format),
        ));
    }
    if state.proof_pipeline_revision != PROOF_PIPELINE_REVISION {
        state.proof_pipeline_revision = PROOF_PIPELINE_REVISION;
        for relation in state.pending.values_mut() {
            relation.last_attempted_episodes = 0;
        }
        return Ok(Some((state, true)));
    }
    Ok(Some((state, false)))
}

fn check_state_metadata(metadata: &fs::Metadata) -> io::Result<()> {
    use std::os::unix::fs::MetadataExt;
    if !metadata.is_file() || metadata.nlink() != 1 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected a regular L3 checkpoint",
        ));
    }
    Ok(())
}

fn save_state(path: &Path, state: &OnlineState) -> io::Result<()> {
    match path.symlink_metadata() {
        Ok(metadata) => {
            check_state_metadata(&metadata)?;
            if metadata.permissions().readonly() {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let mut bytes = serde_json::to_vec_pretty(state).map_err(io::Error::other)?;
    bytes.push(b'\n');
    lay::private_file::write_private_bytes_atomic(path, &bytes)
}

fn arg_u64(args: &[String], flag: &str) -> Option<u64> {
    args.iter()
        .position(|arg| arg == flag)
        .and_then(|index| args.get(index + 1))
        .and_then(|value| value.parse().ok())
}

#[cfg(test)]
mod tests {
    #[test]
    fn td590_bad_checkpoint_is_not_replaced_by_an_empty_state() {
        use super::{load_state, save_state, OnlineState};
        use std::fs;
        use std::os::unix::fs::{symlink, DirBuilderExt, MetadataExt, PermissionsExt};

        let dir = std::env::temp_dir().join(format!("lay-td590-checkpoint-{}", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        let path = dir.join("state.json");
        let missing = load_state(&path).unwrap();
        assert!(missing.is_none());
        assert_eq!(missing.unwrap_or_default().0.generation, 0);
        fs::create_dir(&path).unwrap();
        assert!(load_state(&path).is_err());
        fs::remove_dir(&path).unwrap();

        let mut state = OnlineState {
            generation: 19,
            source_offset: 467,
            ..OnlineState::default()
        };
        save_state(&path, &state).unwrap();
        let preserved = fs::read(&path).unwrap();
        let loaded = load_state(&path).unwrap().unwrap().0;
        assert_eq!((loaded.generation, loaded.source_offset), (19, 467));
        let alias = dir.join("alias");
        for hard in [false, true] {
            if hard {
                fs::hard_link(&path, &alias).unwrap();
            } else {
                symlink(&path, &alias).unwrap();
            }
            assert!(load_state(&alias).is_err());
            assert!(save_state(&alias, &OnlineState::default()).is_err());
            assert_eq!(fs::read(&path).unwrap(), preserved);
            fs::remove_file(&alias).unwrap();
        }
        fs::set_permissions(&path, fs::Permissions::from_mode(0o200)).unwrap();
        if fs::read(&path).is_err() {
            assert!(load_state(&path).is_err());
        }
        fs::set_permissions(&path, fs::Permissions::from_mode(0o400)).unwrap();
        assert!(save_state(&path, &OnlineState::default()).is_err());
        assert_eq!(fs::read(&path).unwrap(), preserved);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        let old_inode = fs::metadata(&path).unwrap().ino();
        state.generation += 1;
        save_state(&path, &state).unwrap();
        let metadata = fs::metadata(&path).unwrap();
        assert_ne!(metadata.ino(), old_inode);
        assert_eq!(metadata.permissions().mode() & 0o777, 0o600);
        let loaded = load_state(&path).unwrap().unwrap().0;
        assert_eq!((loaded.generation, loaded.source_offset), (20, 467));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn failed_online_cycles_back_off_without_changing_success_polling() {
        assert_eq!(super::cycle_delay_ms(5_000, 0), 5_000);
        assert_eq!(super::cycle_delay_ms(5_000, 1), 10_000);
        assert_eq!(super::cycle_delay_ms(5_000, 2), 20_000);
        assert_eq!(super::cycle_delay_ms(5_000, 100), 300_000);
        assert_eq!(super::cycle_delay_ms(250, 100), 300_000);
        assert_eq!(super::cycle_delay_ms(600_000, 1), 600_000);
        assert_eq!(super::cycle_delay_ms(u64::MAX, 100), u64::MAX);
    }

    use super::*;
    use feedback::PendingRelation;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn empty_journal_initialization_does_not_skip_first_appended_events() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("lay-l3-online-empty-{unique}"));
        let wave = root.join("wave");
        let online = wave.join("l3-online");
        fs::create_dir_all(&online).unwrap();
        let paths = Paths {
            root: online.clone(),
            usage_events: wave.join("events.jsonl"),
            base: wave.join("base.nwpc"),
            manifest: wave.join("runtime.json"),
            state: online.join("state.json"),
            full_proof_corpus: wave.join("proof.txt"),
            full_proof_surface: wave.join("surface.jsonl"),
            full_proof_runner: None,
        };
        let row = b"{\"kind\":\"accepted_fix\"}\n";
        for initially_empty_file in [false, true] {
            if initially_empty_file {
                fs::write(&paths.usage_events, []).unwrap();
            }
            let mut state = OnlineState::default();
            assert!(initialize_source_cursor(&paths, &mut state, false).unwrap());
            assert_eq!(state.source_offset, 0);
            fs::write(&paths.usage_events, row).unwrap();
            let (mut state, migrated) = load_state(&paths.state).unwrap().unwrap();
            assert!(!migrated);
            assert!(!initialize_source_cursor(&paths, &mut state, true).unwrap());
            assert_eq!(state.source_offset, 0);
            let batch = journal::read_new_events(&paths.usage_events, &mut state).unwrap();
            assert_eq!(batch.text.as_bytes(), row);
            assert!(journal::read_new_events(&paths.usage_events, &mut state)
                .unwrap()
                .text
                .is_empty());
            fs::remove_file(&paths.state).unwrap();
            fs::remove_file(&paths.usage_events).unwrap();
        }

        // Truly fresh installation: old history is still skipped.
        fs::write(&paths.usage_events, row).unwrap();
        let mut state = OnlineState::default();
        assert!(initialize_source_cursor(&paths, &mut state, false).unwrap());
        assert_eq!(state.source_offset, row.len() as u64);
        assert!(journal::read_new_events(&paths.usage_events, &mut state)
            .unwrap()
            .text
            .is_empty());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn v1_state_migration_clears_heuristic_pending_but_preserves_admission_ordinal() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("lay-l3-online-v1-{unique}.json"));
        let mut old = OnlineState {
            format: LEGACY_STATE_FORMAT.to_string(),
            generation: 7,
            admitted_deltas: 3,
            ..OnlineState::default()
        };
        old.pending.insert(
            "слово\u{1f}сайт".to_string(),
            PendingRelation {
                rejected: "слово".to_string(),
                expected: "сайт".to_string(),
                scenes: vec!["пример один".to_string(), "пример два".to_string()],
                episode_ids: vec!["old-1".to_string(), "old-2".to_string()],
                last_attempted_episodes: 2,
                last_observed_ordinal: 20,
            },
        );
        save_state(&path, &old).unwrap();

        let (migrated, changed) = load_state(&path).unwrap().unwrap();

        assert!(changed);
        assert_eq!(migrated.format, STATE_FORMAT);
        assert!(migrated.pending.is_empty());
        assert_eq!(migrated.generation, 7);
        assert_eq!(migrated.admitted_deltas, 3);
        assert_eq!(migrated.replayed_source_bytes, 0);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn v2_state_migration_preserves_direct_relations_as_independent_episodes() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("lay-l3-online-v2-{unique}.json"));
        let mut old = OnlineState {
            format: DIRECT_STATE_FORMAT.to_string(),
            ..OnlineState::default()
        };
        old.pending.insert(
            "слово\u{1f}сайт".to_string(),
            PendingRelation {
                rejected: "слово".to_string(),
                expected: "сайт".to_string(),
                scenes: vec!["пример один".to_string(), "пример два".to_string()],
                episode_ids: Vec::new(),
                last_attempted_episodes: 0,
                last_observed_ordinal: 20,
            },
        );
        save_state(&path, &old).unwrap();

        let (migrated, changed) = load_state(&path).unwrap().unwrap();

        assert!(changed);
        assert_eq!(migrated.format, STATE_FORMAT);
        let relation = migrated.pending.values().next().unwrap();
        assert_eq!(relation.independent_episodes(), 2);
        assert_eq!(relation.distinct_scenes(), 2);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn proof_pipeline_revision_retries_old_watch_once_without_changing_evidence() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("lay-l3-online-proof-revision-{unique}.json"));
        let mut old = OnlineState {
            proof_pipeline_revision: 0,
            generation: 2,
            admitted_deltas: 1,
            ..OnlineState::default()
        };
        old.pending.insert(
            "old-watch".to_string(),
            PendingRelation {
                rejected: "source".to_string(),
                expected: "target".to_string(),
                scenes: vec!["scene one".to_string(), "scene two".to_string()],
                episode_ids: vec!["episode-1".to_string(), "episode-2".to_string()],
                last_attempted_episodes: 2,
                last_observed_ordinal: 20,
            },
        );
        save_state(&path, &old).unwrap();

        let (mut migrated, changed) = load_state(&path).unwrap().unwrap();

        assert!(changed);
        assert_eq!(migrated.proof_pipeline_revision, PROOF_PIPELINE_REVISION);
        assert_eq!(migrated.generation, 2);
        assert_eq!(migrated.admitted_deltas, 1);
        let relation = migrated.pending.values_mut().next().unwrap();
        assert_eq!(relation.independent_episodes(), 2);
        assert_eq!(relation.distinct_scenes(), 2);
        assert_eq!(relation.last_attempted_episodes, 0);
        assert!(relation.ready_for_impact_probe());

        relation.last_attempted_episodes = relation.independent_episodes();
        save_state(&path, &migrated).unwrap();
        let (loaded, changed_again) = load_state(&path).unwrap().unwrap();
        assert!(!changed_again);
        assert!(!loaded
            .pending
            .values()
            .next()
            .unwrap()
            .ready_for_impact_probe());
        let _ = fs::remove_file(path);
    }
}
