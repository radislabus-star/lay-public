use super::super::{tail_with_max_bytes, DebugLogLine};
use super::*;
use std::io;
use std::path::PathBuf;
use std::sync::mpsc::sync_channel;
use std::time::Duration;

fn message(line: &str, stamp: Option<Stamp>) -> DebugLogLine {
    DebugLogLine {
        path: PathBuf::new(),
        line: line.into(),
        stamp,
    }
}

#[test]
fn permissions_and_short_reads_never_fabricate_an_identity() {
    fn denied() -> io::Result<&'static [u8]> {
        Err(io::ErrorKind::PermissionDenied.into())
    }
    let missing = Identity::read(denied(), denied());
    assert_eq!(missing.run, None);
    assert_eq!(missing.gnu_build_id, None);

    let image_only = Identity::read(Ok(&[1; 15][..]), Ok(&fixture()[..]));
    assert_eq!(image_only.run, None);
    assert_eq!(
        image_only.gnu_build_id.as_deref(),
        Some("000102030405060708090a0b0c0d0e0f10111213")
    );
    let run_only = Identity::read(Ok(&[0x0a; 16][..]), denied());
    assert_eq!(run_only.run.unwrap(), "0a".repeat(16));
    assert_eq!(run_only.gnu_build_id, None);
}

#[test]
fn saturated_counter_and_pre_epoch_time_become_unavailable() {
    let count = AtomicU64::new(u64::MAX - 1);
    let last = Stamp::at(&count, UNIX_EPOCH + Duration::from_micros(1234));
    assert_eq!(last.seq.unwrap().get(), u64::MAX);
    assert_eq!(last.us.unwrap().get(), 1234);
    let mut out = String::new();
    for _ in 0..2 {
        let missing = Stamp::at(&count, UNIX_EPOCH - Duration::from_secs(5));
        assert!(missing.seq.is_none() && missing.us.is_none());
        message(r#"{"kind":"ibus_preedit"}"#, Some(missing)).append_to(&mut out);
    }
    for line in out.lines() {
        let row: serde_json::Value = serde_json::from_str(line).unwrap();
        let meta = row["lay_trace"].as_object().unwrap();
        assert!(meta["seq"].is_null() && meta["us"].is_null());
    }
    assert_eq!(count.load(Relaxed), u64::MAX);
}

#[test]
fn captured_before_send_does_not_mean_written_first() {
    let count = AtomicU64::new(0);
    let now = UNIX_EPOCH + Duration::from_secs(1);
    let first = Stamp::at(&count, now);
    let next = Stamp::at(&count, now);
    let mut body = String::new();
    let line =
        r#" {"kind":"candidate_before_apply","nested":{"text":"старое\"}\u0041","lay_trace":1} } "#;
    for stamp in [next, first] {
        message(line, Some(stamp)).append_to(&mut body);
    }
    let rows: Vec<serde_json::Value> = body
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["lay_trace"]["seq"], 2);
    assert_eq!(rows[1]["lay_trace"]["seq"], 1);
    assert_eq!(rows[0]["lay_trace"]["run"], rows[1]["lay_trace"]["run"]);
    assert_eq!(rows[1]["lay_trace"]["us"], 1_000_000);
    assert_eq!(rows[1]["lay_trace"].as_object().unwrap().len(), 4);
    assert_eq!(rows[1]["kind"], "candidate_before_apply");
    assert!(rows[1].get("applied").is_none());
    assert!(!rows[1]["lay_trace"].to_string().contains("старое"));
    for row in body.lines() {
        assert!(row.starts_with(line.trim_end().strip_suffix('}').unwrap()));
        assert!(row.ends_with("} "));
    }
    let kept = tail_with_max_bytes(&body, body.len() / 2);
    assert_eq!(kept.lines().count(), 1);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(kept).unwrap(),
        rows[1]
    );
}

#[test]
fn ordinary_output_legacy_text_and_reserved_keys_are_not_rewritten() {
    for line in [
        "",
        "not a record",
        "[]",
        "{}",
        "{bad json}",
        "{\"kind\":null}",
        "{\"kind\":\"x\"}\n{\"kind\":\"y\"}",
        r#"{"kind":"x","lay_trace":null}"#,
        r#"{"kind":"x","lay_\u0074race":{"run":"prior"}}"#,
    ] {
        let mut out = String::new();
        message(line, Some(Stamp::capture())).append_to(&mut out);
        assert_eq!(out, format!("{line}\n"));
    }
    let mut out = String::new();
    let generic = "{\"kind\":\"unrelated\"}\n";
    message(generic, None).append_to(&mut out);
    assert_eq!(out, generic);
}

#[test]
fn full_and_disconnected_queues_are_best_effort() {
    let (tx, rx) = sync_channel(1);
    message("first", Some(Stamp::capture())).enqueue(&tx);
    message("second", Some(Stamp::capture())).enqueue(&tx);
    assert_eq!(rx.try_recv().unwrap().line, "first");
    assert!(rx.try_recv().is_err());
    drop(rx);
    message("last", Some(Stamp::capture())).enqueue(&tx);
}

fn fixture() -> Vec<u8> {
    let mut image = vec![0u8; 120];
    image[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
    image[16] = 3;
    image[20] = 1;
    image[32] = 64;
    image[52] = 64;
    image[54] = 56;
    image[56] = 1;
    image[64] = 4;
    image[72] = 120;
    image[96] = 36;
    image.extend_from_slice(&4u32.to_le_bytes());
    image.extend_from_slice(&20u32.to_le_bytes());
    image.extend_from_slice(&3u32.to_le_bytes());
    image.extend_from_slice(b"GNU\0");
    image.extend(0u8..20);
    image
}

#[test]
fn only_complete_unambiguous_program_notes_count() {
    let image = fixture();
    assert_eq!(
        build_id(&image).unwrap(),
        "000102030405060708090a0b0c0d0e0f10111213"
    );
    let mut no_note = image.clone();
    no_note[64] = 1; // PT_LOAD
    assert!(build_id(&no_note).is_none());
    let mut elf32 = image.clone();
    elf32[4] = 1;
    assert!(build_id(&elf32).is_none());
    let mut big_endian = image.clone();
    big_endian[5] = 2;
    assert!(build_id(&big_endian).is_none());
    for cut in 0..image.len() {
        assert!(build_id(&image[..cut]).is_none());
    }
    for i in [
        0, 4, 5, 6, 16, 20, 32, 52, 54, 56, 64, 72, 96, 120, 124, 128, 132,
    ] {
        let mut bad = image.clone();
        bad[i] = 255;
        assert!(build_id(&bad).is_none(), "offset {i}");
    }
    for (start, width) in [(32, 8), (72, 8), (96, 8), (120, 4), (124, 4), (136, 20)] {
        let mut bad = image.clone();
        bad[start..start + width].fill(if start == 136 { 0 } else { 255 });
        assert!(build_id(&bad).is_none());
    }
    let mut duplicate = image.clone();
    duplicate[96] = 72;
    duplicate.extend_from_slice(&image[120..]);
    assert!(build_id(&duplicate).is_none());
    let mut unrelated = image.clone();
    unrelated[128] = 1;
    unrelated[96] = 72;
    unrelated.extend_from_slice(&image[120..]);
    assert_eq!(build_id(&unrelated), build_id(&image));
    let mut outside = image.clone();
    outside[72..80].copy_from_slice(&32768u64.to_le_bytes());
    outside.resize(32768, 0);
    outside.extend_from_slice(&image[120..]);
    assert!(image_build_id(&outside[..]).is_none());
}
