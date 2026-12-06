use mem_engine::db::store::Event;
use mem_engine::view::{format_commits, format_files, format_session};

fn ev(id: i64, source: &str, body: &str) -> Event {
    Event { id, source: source.into(), ts: 1, body: body.into() }
}

#[test]
fn session_groups_commits_and_files() {
    let evs = [
        ev(1, "git:commit", "abc|2026-11-21 10:00:00 +0530|fix bug"),
        ev(2, "git:file", "src/main.rs"),
        ev(3, "shell:cmd", "cargo test"),
        ev(4, "shell:cmd", "ls -la"), // noisy; hidden from session
    ];
    let s = format_session(&evs, "today");
    assert!(s.contains("session · today"));
    assert!(s.contains("Commits"));
    assert!(s.contains("fix bug"));
    assert!(s.contains("Files"));
    assert!(s.contains("src/\n"));
    assert!(s.contains("· main.rs"));
    assert!(s.contains("Commands"));
    assert!(s.contains("cargo test"));
    assert!(!s.contains("ls -la"));
}

#[test]
fn session_caps_long_lists() {
    let mut evs = Vec::new();
    for i in 0..30 {
        evs.push(ev(i, "git:commit", &format!("h|2026-11-21 10:00:00 +0530|commit-{i}")));
    }
    let s = format_session(&evs, "since start");
    assert!(s.contains("… and 18 more"));
    assert!(s.contains("commit-29"));
    assert!(!s.contains("commit-0"));
}

#[test]
fn commits_lists_subjects() {
    let evs = [ev(1, "git:commit", "h|2026-11-21 10:00:00 +0530|hello")];
    let s = format_commits(&evs, "yesterday");
    assert!(s.contains("hello"));
}

#[test]
fn files_dedupes_paths() {
    let evs = [ev(1, "git:file", "a.rs"), ev(2, "git:file", "a.rs"), ev(3, "git:file", "b.rs")];
    let s = format_files(&evs, "today");
    assert_eq!(s.matches("a.rs").count(), 1);
    assert!(s.contains("b.rs"));
    assert!(s.contains("files · today · 2 changed"));
}

#[test]
fn files_groups_by_folder() {
    let evs = [
        ev(1, "git:file", "src/cli.rs"),
        ev(2, "git:file", "src/view/format.rs"),
        ev(3, "git:file", "README.md"),
    ];
    let s = format_files(&evs, "today");
    assert!(s.contains("files · today · 3 changed"));
    assert!(s.contains("  src/\n    · cli.rs\n"));
    assert!(s.contains("  ./\n    · README.md\n"));
    assert!(s.contains("  src/view/\n    · format.rs\n"));
    assert!(!s.contains("src/cli.rs"));
}
