//! Exercise the installed CLI contract with isolated files and no desktop or network.
use std::io::Write;
use std::process::{Command, Output, Stdio};

fn lay() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_lay"));
    command
        .env_clear()
        .env("HOME", "/nonexistent")
        .env("LC_ALL", "C.UTF-8");
    command
}

fn pipe(options: &[&str], input: &[u8]) -> Output {
    with_input(lay().args(options), input)
}

fn with_input(command: &mut Command, input: &[u8]) -> Output {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn cli_decoding_errors_are_not_successful_empty_input() {
    let reply = pipe(&[], b"abc\xff");
    assert_eq!(reply.status.code(), Some(1));
    assert!(reply.stdout.is_empty());
    assert!(String::from_utf8_lossy(&reply.stderr).contains("stdin"));
}

#[test]
fn cli_filter_preserves_indentation_blank_lines_and_final_newline() {
    for text in ["  ", "\t\r\n\n", "\u{a0}", ""] {
        let reply = pipe(&[], text.as_bytes());
        assert!(reply.status.success());
        assert_eq!(reply.stdout, text.as_bytes());
    }
    let reply = pipe(&["--no-llm"], b"  ghbdtn\n\n");
    assert!(reply.status.success());
    assert_eq!(reply.stdout, "  привет\n\n".as_bytes());
}

#[test]
fn cli_word_or_diagnostic_requests_need_nonempty_input() {
    for option in [
        "--restore-word",
        "--explain-correct",
        "--compare-candidate-routes",
    ] {
        let reply = pipe(&[option], b" \n\t");
        assert_eq!(reply.status.code(), Some(2), "{option}");
        assert!(reply.stdout.is_empty());
        assert!(!reply.stderr.is_empty());
    }
}

#[test]
fn cli_explicit_argument_must_not_be_replaced_by_clipboard_contents() {
    let reply = lay().args(["--clipboard", "text"]).output().unwrap();
    assert_eq!(reply.status.code(), Some(2));
    assert!(reply.stdout.is_empty());
}

#[test]
fn cli_reports_ignored_options_before_loading_a_model() {
    for options in [
        ["--smart", "--no-llm"],
        ["--candidate-route", "full-wave"],
        ["--explain-correct", "--compare-candidate-routes"],
        ["--restore-word", "--compare-candidate-routes"],
        ["--smart", "--restore-word"],
    ] {
        let reply = lay().args(options).output().unwrap();
        assert_eq!(reply.status.code(), Some(2), "{options:?}");
        assert!(reply.stdout.is_empty());
    }
}

#[test]
fn cli_hint_status_rejects_an_unreadable_profile_instead_of_reporting_fast_input() {
    for path in ["/dev/null", "/"] {
        let reply = lay()
            .env("LAY_CONFIG_PATH", path)
            .arg("--hint-status")
            .output()
            .unwrap();
        assert_eq!(reply.status.code(), Some(1), "{path}");
        assert!(reply.stdout.is_empty());
        assert!(!reply.stderr.is_empty());
    }
    for (profile, expected) in [(b"[]", 1), (b"{}", 0)] {
        let reply = with_input(
            lay()
                .env("LAY_CONFIG_PATH", "/dev/stdin")
                .arg("--hint-status"),
            profile,
        );
        assert_eq!(reply.status.code(), Some(expected));
        assert_eq!(reply.stdout.is_empty(), expected != 0);
    }
    let reply = lay().arg("--hint-status").output().unwrap();
    assert!(reply.status.success());
    assert_eq!(reply.stdout, b"fast-input\n");
}

#[test]
#[cfg(target_os = "linux")]
fn cli_output_device_failure_does_not_abort_or_claim_success() {
    for mode in ["--no-llm", "--explain-correct"] {
        let full = std::fs::OpenOptions::new()
            .write(true)
            .open("/dev/full")
            .unwrap();
        let reply = lay().args([mode, "ghbdtn"]).stdout(full).output().unwrap();
        assert_eq!(reply.status.code(), Some(1));
        let err = String::from_utf8_lossy(&reply.stderr);
        assert!(err.contains("stdout"));
        assert!(!err.contains("panicked"));
    }
}

#[test]
#[cfg(unix)]
fn cli_td616_clears_only_the_existing_private_recent_actions_journal() {
    use std::fs;
    use std::os::unix::fs::{symlink, DirBuilderExt, PermissionsExt};

    let home = std::env::temp_dir().join(format!("lay-td616-cli-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&home).unwrap();
    let dir = home.join(".local/share/lay");
    let journal = dir.join("recent_actions.jsonl");
    let unrelated = dir.join("timing_profile.jsonl");
    let content = b"{\"kind\":\"typing-assist\"}\n";
    let clear = || {
        lay()
            .env("HOME", &home)
            .arg("--clear-recent-actions")
            .output()
            .unwrap()
    };

    let help = lay().arg("--help").output().unwrap();
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("--clear-recent-actions"));
    assert_eq!(clear().status.code(), Some(1));
    assert!(!dir.exists());
    fs::create_dir_all(&dir).unwrap();
    fs::write(&journal, content).unwrap();
    fs::write(&unrelated, b"keep").unwrap();
    fs::set_permissions(&journal, fs::Permissions::from_mode(0o644)).unwrap();
    let mixed = lay()
        .env("HOME", &home)
        .args(["--clear-recent-actions", "ghbdtn"])
        .output()
        .unwrap();
    assert_eq!(mixed.status.code(), Some(2));
    assert_eq!(fs::read(&journal).unwrap(), content);

    for _ in 0..2 {
        let reply = clear();
        assert!(reply.status.success(), "{:?}", reply.stderr);
        assert!(reply.stdout.is_empty());
        assert_eq!(fs::read(&journal).unwrap(), b"");
        assert_eq!(
            fs::metadata(&journal).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }

    fs::write(&journal, content).unwrap();
    fs::set_permissions(&journal, fs::Permissions::from_mode(0o400)).unwrap();
    assert_eq!(clear().status.code(), Some(1));
    assert_eq!(fs::read(&journal).unwrap(), content);
    fs::remove_file(&journal).unwrap();

    symlink(&unrelated, &journal).unwrap();
    assert_eq!(clear().status.code(), Some(1));
    assert_eq!(fs::read_link(&journal).unwrap(), unrelated);
    fs::remove_file(&journal).unwrap();
    fs::hard_link(&unrelated, &journal).unwrap();
    assert_eq!(clear().status.code(), Some(1));
    assert_eq!(fs::read(&journal).unwrap(), b"keep");
    assert_eq!(fs::read(&unrelated).unwrap(), b"keep");
    fs::remove_dir_all(&home).unwrap();
}
