use crate::data::{collect, git};
use crate::db::store;
use crate::refine::{llm, rules};
use sqlx::PgPool;

pub async fn sync(pool: &PgPool, project: &str) {
    let mut evs = collect::parse_git_log(&git::log());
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
        Ok(n) => println!("rule facts: {n} new"),
        Err(e) => eprintln!("rules: failed: {e}"),
    }
    match llm::run_llm(pool, project).await {
        Ok(n) => println!("llm facts: {n} new"),
        Err(e) => eprintln!("llm: skipped, events stay unrefined: {e}"),
    }
}

pub async fn resume(pool: &PgPool, project: &str) {
    let facts = store::facts_for(pool, project).await.unwrap_or_default();
    if facts.is_empty() {
        return println!("nothing remembered yet; run `sync`");
    }
    let mut kind = "";
    for (i, (_, k, text)) in facts.iter().enumerate() {
        if k != kind {
            println!("\n{k}:");
            kind = k;
        }
        println!("  {}. {text}", i + 1);
    }
}

/// Map the user's "n" (1-based, as printed by resume) to a fact id.
pub fn pick(n: &str, facts: &[(i64, String, String)]) -> Result<i64, String> {
    let i: usize = n.trim().parse().map_err(|_| format!("'{n}' is not a number"))?;
    facts.get(i.wrapping_sub(1)).map(|f| f.0).ok_or(format!("no fact {i}; there are {}", facts.len()))
}

pub async fn why(pool: &PgPool, project: &str, n: &str) -> Result<String, String> {
    let facts = store::facts_for(pool, project).await.map_err(|e| e.to_string())?;
    let id = pick(n, &facts)?;
    let evs = store::events_for_fact(pool, id).await.map_err(|e| e.to_string())?;
    Ok(evs.iter().map(|e| format!("[{}] {}: {}", e.id, e.source, e.body)).collect::<Vec<_>>().join("\n"))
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
