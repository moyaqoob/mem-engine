use crate::db::store::NewEvent;
use std::path::PathBuf;
use std::process::Command;

fn unix(rfc3339: &str) -> i64 {
    chrono::DateTime::parse_from_rfc3339(rfc3339).map(|d| d.timestamp()).unwrap_or(0)
}

/// Lines look like `hash|2026-11-21 10:00:00 +0530|subject` (git `%ci`).
pub fn parse_git_log(raw: &str) -> Vec<NewEvent> {
    raw.lines()
        .filter_map(|line| {
            let line = line.trim();
            let date = line.splitn(3, '|').nth(1)?;
            let ts = chrono::DateTime::parse_from_str(date, "%Y-%m-%d %H:%M:%S %z").ok()?.timestamp();
            Some(NewEvent { source: "git:commit".into(), ts, body: line.into() })
        })
        .collect()
}

pub fn parse_shell_history(raw: &str) -> Vec<NewEvent> {
    raw.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        // shortcut: history has no timestamps, so ts=0 and duplicate commands collapse; upgrade with a shell wrapper
        .map(|l| NewEvent { source: "shell:cmd".into(), ts: 0, body: l.into() })
        .collect()
}

pub fn shell_history_path() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(appdata).join(r"Microsoft\Windows\PowerShell\PSReadLine\ConsoleHost_history.txt"))
}

/// Text of a transcript entry: `message.content` is a string or a list of blocks.
fn entry_text(v: &serde_json::Value) -> String {
    match &v["message"]["content"] {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Array(blocks) => blocks
            .iter()
            .filter(|b| b["type"] == "text")
            .filter_map(|b| b["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

pub fn parse_transcript(jsonl: &str) -> Vec<NewEvent> {
    jsonl
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter_map(|v| {
            let source = match v["type"].as_str()? {
                "user" => "claude:user",
                "assistant" => "claude:assistant",
                _ => return None,
            };
            let body = entry_text(&v);
            if body.trim().is_empty() {
                return None;
            }
            Some(NewEvent { source: source.into(), ts: unix(v["timestamp"].as_str().unwrap_or("")), body })
        })
        .collect()
}

pub fn transcript_dir(project: &str) -> PathBuf {
    let slug: String = project.chars().map(|c| if matches!(c, ':' | '\\' | '/') { '-' } else { c }).collect();
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).unwrap_or_default();
    PathBuf::from(home).join(".claude").join("projects").join(slug)
}

pub fn collect_transcripts(project: &str) -> Vec<NewEvent> {
    let Ok(rd) = std::fs::read_dir(transcript_dir(project)) else { return vec![] };
    rd.flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "jsonl"))
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .flat_map(|s| parse_transcript(&s))
        .collect()
}

pub fn collect_mrs() -> Vec<NewEvent> {
    let out = Command::new("gh")
        .args(["pr", "list", "--state", "all", "--json", "number,title,state,updatedAt"])
        .output();
    let out = match out {
        Ok(o) if o.status.success() => o,
        _ => {
            eprintln!("note: merge requests skipped (gh missing or not a GitHub repo)");
            return vec![];
        }
    };
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(&out.stdout) else { return vec![] };
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|p| NewEvent {
                    source: "mr".into(),
                    ts: unix(p["updatedAt"].as_str().unwrap_or("")),
                    body: format!("#{} [{}] {}", p["number"], p["state"].as_str().unwrap_or(""), p["title"].as_str().unwrap_or("")),
                })
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
