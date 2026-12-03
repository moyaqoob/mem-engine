use mem_engine::data::collect::{parse_git_files, parse_git_log, parse_shell_history, parse_transcript};

#[test]
fn git_log_parses_two_lines() {
    let raw = "abc|2026-11-21 10:00:00 +0530|first\ndef|2026-11-20 09:00:00 +0530|second\n";
    let evs = parse_git_log(raw);
    assert_eq!(evs.len(), 2);
    assert_eq!(evs[0].body, "abc|2026-11-21 10:00:00 +0530|first");
    assert!(evs[0].ts > evs[1].ts);
}

#[test]
fn git_log_skips_blank() {
    assert_eq!(parse_git_log("\n  \nnot a log line\n").len(), 0);
}

#[test]
fn git_files_parses_paths() {
    let raw = "---1700000000---\nsrc/main.rs\nsrc/lib.rs\n---1700001000---\nREADME.md\n";
    let evs = parse_git_files(raw);
    assert_eq!(evs.len(), 3);
    assert_eq!(evs[0].source, "git:file");
    assert_eq!(evs[0].body, "src/main.rs");
    assert_eq!(evs[0].ts, 1700000000);
}

#[test]
fn shell_history_handles_crlf_and_empty() {
    assert_eq!(parse_shell_history("").len(), 0);
    let evs = parse_shell_history("a\r\nb\r\n");
    assert_eq!(evs.iter().map(|e| e.body.as_str()).collect::<Vec<_>>(), ["a", "b"]);
}

#[test]
fn transcript_skips_malformed_line() {
    let j = "{\"type\":\"user\",\"timestamp\":\"2026-11-21T10:00:00Z\",\"message\":{\"content\":\"hi\"}}\n{\"type\":\"user\",\"mess";
    assert_eq!(parse_transcript(j).len(), 1);
}

#[test]
fn transcript_extracts_user_text() {
    let j = "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"thinking\",\"thinking\":\"x\"},{\"type\":\"text\",\"text\":\"done\"}]}}\n{\"type\":\"mode\"}";
    let evs = parse_transcript(j);
    assert_eq!(evs.len(), 1);
    assert_eq!(evs[0].body, "done");
    assert_eq!(evs[0].source, "claude:assistant");
}
