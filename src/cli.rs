use crate::data::{collect, git};
use crate::db::store;
use crate::refine::rules;
use crate::timewin;
use crate::view::{self, Lens};
use sqlx::SqlitePool;

/// Collect from sources → store raw events → extract facts with rules (no LLM).
pub async fn sync(pool: &SqlitePool, project: &str) {
    let mut evs = collect::parse_git_log(&git::log());
    evs.extend(collect::parse_git_files(&git::files_log()));
    if let Some(p) = collect::shell_history_path() {
        if let Ok(raw) = std::fs::read_to_string(p) {
            evs.extend(collect::parse_shell_history(&raw));
        }
    }
    evs.extend(collect::collect_transcripts(project));
    evs.extend(collect::collect_mrs());
    match store::insert_events(pool, project, &evs).await {
        Ok(n) => println!("events: {n} new"),
        Err(e) => return eprintln!("events: failed: {e}"),
    }
    match rules::run_rules(pool, project).await {
        Ok(n) => println!("facts: {n} new"),
        Err(e) => eprintln!("rules: failed: {e}"),
    }
}

pub async fn show_lens(pool: &SqlitePool, project: &str, lens: Lens, window_args: &[&str]) {
    let (window, consumed) = match timewin::parse_window(window_args) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{e}");
            return;
        }
    };
    if !window_args.is_empty() && consumed == 0 {
        eprintln!(
            "unknown window '{}' (today|yesterday|since|on YYYY-MM-DD)",
            window_args[0]
        );
        return;
    }
    if consumed < window_args.len() {
        eprintln!("unexpected arguments after window");
        return;
    }
    if let Err(e) = view::show(pool, project, lens, window).await {
        eprintln!("{e}");
    }
}

/// Map the user's "n" (1-based) to a fact id.
pub fn pick(n: &str, facts: &[(i64, String, String)]) -> Result<i64, String> {
    let i: usize = n.trim().parse().map_err(|_| format!("'{n}' is not a number"))?;
    facts
        .get(i.wrapping_sub(1))
        .map(|f| f.0)
        .ok_or(format!("no fact {i}; there are {}", facts.len()))
}

pub async fn why(pool: &SqlitePool, project: &str, n: &str) -> Result<String, String> {
    let facts = store::facts_for(pool, project).await.map_err(|e| e.to_string())?;
    let id = pick(n, &facts)?;
    let evs = store::events_for_fact(pool, id).await.map_err(|e| e.to_string())?;
    Ok(evs
        .iter()
        .map(|e| format!("[{}] {}: {}", e.id, e.source, e.body))
        .collect::<Vec<_>>()
        .join("\n"))
}

pub fn usage() {
    eprintln!(
        "usage: mem-engine init | sync | session|files|commits|commands [today|yesterday|since|on YYYY-MM-DD] | why <n>"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> Vec<(i64, String, String)> {
        vec![(10, "task".into(), "x".into())]
    }

    #[test]
    fn why_rejects_non_number() {
        assert!(pick("abc", &facts()).unwrap_err().contains("not a number"));
    }

    #[test]
    fn why_out_of_range_message() {
        assert!(pick("999", &facts()).unwrap_err().contains("no fact 999"));
        assert!(pick("0", &facts()).is_err());
        assert_eq!(pick("1", &facts()), Ok(10));
    }
}
