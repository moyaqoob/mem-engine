use crate::db::store::{self, Event};
use sqlx::PgPool;

/// (kind, text, cited event ids)
pub fn rule_facts(evs: &[Event]) -> Vec<(String, String, Vec<i64>)> {
    evs.iter()
        .filter_map(|e| match e.source.as_str() {
            "git:commit" => {
                let subject = e.body.splitn(3, '|').nth(2)?;
                Some(("commit".to_string(), subject.to_string(), vec![e.id]))
            }
            "shell:cmd" if e.body.starts_with("cargo ") || e.body.starts_with("git ") => {
                Some(("command".to_string(), e.body.clone(), vec![e.id]))
            }
            _ => None,
        })
        .collect()
}

pub async fn run_rules(pool: &PgPool, project: &str) -> Result<usize, sqlx::Error> {
    let mut evs = store::unrefined(pool, project, "git:").await?;
    evs.extend(store::unrefined(pool, project, "shell:").await?);
    let facts = rule_facts(&evs);
    for (kind, text, ids) in &facts {
        let ts = evs.iter().find(|e| e.id == ids[0]).map_or(0, |e| e.ts);
        store::insert_fact(pool, project, kind, text, ts, ids).await?;
    }
    store::mark_refined(pool, &evs.iter().map(|e| e.id).collect::<Vec<_>>()).await?;
    Ok(facts.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::store::{insert_events, test_pool, NewEvent};

    #[test]
    fn commit_event_becomes_commit_fact() {
        let e = Event { id: 7, source: "git:commit".into(), ts: 1, body: "abc|2026-11-21 10:00:00 +0530|fix bug".into() };
        assert_eq!(rule_facts(&[e]), vec![("commit".into(), "fix bug".into(), vec![7])]);
    }

    #[tokio::test]
    async fn run_rules_is_repeatable() {
        let pool = test_pool().await;
        let project = format!("rules-{}", std::process::id());
        let evs = [NewEvent { source: "shell:cmd".into(), ts: 0, body: "cargo test".into() }];
        insert_events(&pool, &project, &evs).await.unwrap();
        assert_eq!(run_rules(&pool, &project).await.unwrap(), 1);
        assert_eq!(run_rules(&pool, &project).await.unwrap(), 0);
    }
}
