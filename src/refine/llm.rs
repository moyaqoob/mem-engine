use crate::db::store::{self, Event};
use serde::Deserialize;
use sqlx::PgPool;
use std::io::Write;
use std::process::{Command, Stdio};

#[derive(Deserialize, Debug)]
pub struct ParsedFact {
    pub kind: String,
    pub text: String,
    pub events: Vec<i64>,
}

pub fn build_prompt(evs: &[Event]) -> String {
    let mut p = String::from(
        "Extract the project facts from these terminal/chat events. Reply with ONLY a JSON array of \
         {\"kind\":\"task|decision|failure|question\",\"text\":\"...\",\"events\":[event ids]}. \
         Cite only ids listed below. Be specific, not a summary.\n\n",
    );
    for e in evs {
        // shortcut: bodies cut to 1500 chars to keep the prompt small; full text stays in events
        let body: String = e.body.chars().take(1500).collect();
        p.push_str(&format!("[{}] {}: {}\n", e.id, e.source, body));
    }
    p
}

/// Whole batch is rejected if the reply is not JSON or cites an id outside `allowed`.
pub fn parse_facts(reply: &str, allowed: &[i64]) -> Result<Vec<ParsedFact>, String> {
    let json = reply.trim().trim_start_matches("```json").trim_start_matches("```").trim_end_matches("```").trim();
    let facts: Vec<ParsedFact> = serde_json::from_str(json).map_err(|e| format!("reply is not valid facts JSON: {e}"))?;
    for f in &facts {
        if let Some(bad) = f.events.iter().find(|id| !allowed.contains(id)) {
            return Err(format!("fact cites unknown event id {bad}"));
        }
    }
    Ok(facts)
}

pub async fn run_llm(pool: &PgPool, project: &str) -> Result<usize, String> {
    let evs = store::unrefined(pool, project, "claude:").await.map_err(|e| e.to_string())?;
    let mut created = 0;
    for batch in evs.chunks(40) {
        let mut child = Command::new("claude")
            .arg("-p")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("claude not runnable: {e}"))?;
        // prompt goes over stdin: Windows caps command-line length
        child.stdin.take().unwrap().write_all(build_prompt(batch).as_bytes()).map_err(|e| e.to_string())?;
        let out = child.wait_with_output().map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(format!("claude -p failed: {}", String::from_utf8_lossy(&out.stderr)));
        }
        let ids: Vec<i64> = batch.iter().map(|e| e.id).collect();
        let facts = parse_facts(&String::from_utf8_lossy(&out.stdout), &ids)?;
        let ts = batch.last().map_or(0, |e| e.ts);
        for f in &facts {
            store::insert_fact(pool, project, &f.kind, &f.text, ts, &f.events).await.map_err(|e| e.to_string())?;
        }
        store::mark_refined(pool, &ids).await.map_err(|e| e.to_string())?;
        created += facts.len();
    }
    Ok(created)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unknown_event_id() {
        let r = parse_facts(r#"[{"kind":"task","text":"x","events":[99]}]"#, &[1, 2]);
        assert!(r.unwrap_err().contains("99"));
    }

    #[test]
    fn rejects_non_json() {
        assert!(parse_facts("sorry, I can't", &[1]).is_err());
    }

    #[test]
    fn accepts_fenced_json() {
        let r = parse_facts("```json\n[{\"kind\":\"task\",\"text\":\"x\",\"events\":[1]}]\n```", &[1]).unwrap();
        assert_eq!(r.len(), 1);
    }
}
