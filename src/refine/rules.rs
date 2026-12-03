use crate::db::store::{self, Event};
use sqlx::SqlitePool;

/// Turn raw events into facts with fixed rules (no LLM).
/// Returns (kind, text, cited event ids).
pub fn rule_facts(evs: &[Event]) -> Vec<(String, String, Vec<i64>)> {
    evs.iter()
        .filter_map(|e| match e.source.as_str(){
            "git:commit" => {
                let subject = e.body.splitn(3, '|').nth(2)?;
                Some(("commit".to_string(), subject.to_string(), vec![e.id]))
            }
            "shell:cmd" if e.body.starts_with("cargo ") || e.body.starts_with("git ") => {
                Some(("command".to_string(), e.body.clone(), vec![e.id]))
            }
            "mr" => Some(("mr".to_string(), e.body.clone(), vec![e.id])),
            
            "claude:user" | "claude:assistant" => {
                let text: String = e.body.chars().take(200).collect();
                if text.trim().is_empty() {
                    return None;
                }
                Some(("chat".to_string(), text, vec![e.id]))
            }
            _ => None,
        })
        .collect()
}

pub async fn run_rules(pool: &SqlitePool, project: &str) -> Result<usize, sqlx::Error> {
    let evs = store::unrefined_all(pool, project).await?;
    let facts = rule_facts(&evs);
    for (kind, text, ids) in &facts {
        let ts = evs.iter().find(|e| e.id == ids[0]).map_or(0, |e| e.ts);
        store::insert_fact(pool, project, kind, text, ts, ids).await?;
    }
    // Mark every unrefined event we looked at, even if no fact was made (noise).
    store::mark_refined(pool, &evs.iter().map(|e| e.id).collect::<Vec<_>>()).await?;
    Ok(facts.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commit_event_becomes_commit_fact() {
        let e = Event {
            id: 7,
            source: "git:commit".into(),
            ts: 1,
            body: "abc|2026-11-21 10:00:00 +0530|fix bug".into(),
        };
        assert_eq!(rule_facts(&[e]), vec![("commit".into(), "fix bug".into(), vec![7])]);
    }
}
