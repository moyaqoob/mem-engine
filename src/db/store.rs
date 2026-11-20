use sqlx::{PgPool, Row};

pub struct NewEvent {
    pub source: String,
    pub ts: i64,
    pub body: String,
}

pub struct Event {
    pub id: i64,
    pub source: String,
    pub ts: i64,
    pub body: String,
}

/// Insert events; duplicates (same project/source/ts/body) are ignored. Returns rows inserted.
pub async fn insert_events(pool: &PgPool, project: &str, evs: &[NewEvent]) -> Result<u64, sqlx::Error> {
    let mut n = 0;
    for e in evs {
        n += sqlx::query(
            "INSERT INTO events (project, source, ts, body, hash)
             VALUES ($1, $2, $3, $4, md5($1 || '|' || $2 || '|' || $3::text || '|' || $4))
             ON CONFLICT (hash) DO NOTHING",
        )
        .bind(project)
        .bind(&e.source)
        .bind(e.ts)
        .bind(&e.body)
        .execute(pool)
        .await?
        .rows_affected();
    }
    Ok(n)
}

pub async fn unrefined(pool: &PgPool, project: &str, source_prefix: &str) -> Result<Vec<Event>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT id, source, ts, body FROM events
         WHERE project = $1 AND NOT refined AND starts_with(source, $2) ORDER BY id",
    )
    .bind(project)
    .bind(source_prefix)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| Event { id: r.get("id"), source: r.get("source"), ts: r.get("ts"), body: r.get("body") })
        .collect())
}

pub async fn mark_refined(pool: &PgPool, ids: &[i64]) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE events SET refined = true WHERE id = ANY($1)")
        .bind(ids)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn insert_fact(
    pool: &PgPool, project: &str, kind: &str, text: &str, ts: i64, event_ids: &[i64],
) -> Result<i64, sqlx::Error> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO facts (project, kind, text, ts) VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(project).bind(kind).bind(text).bind(ts)
    .fetch_one(pool)
    .await?;
    for e in event_ids {
        sqlx::query("INSERT INTO fact_events (fact_id, event_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
            .bind(id).bind(e).execute(pool).await?;
    }
    Ok(id)
}

/// (fact id, kind, text) in stable display order: by kind, then id.
pub async fn facts_for(pool: &PgPool, project: &str) -> Result<Vec<(i64, String, String)>, sqlx::Error> {
    let rows = sqlx::query("SELECT id, kind, text FROM facts WHERE project = $1 ORDER BY kind, id")
        .bind(project)
        .fetch_all(pool)
        .await?;
    Ok(rows.iter().map(|r| (r.get("id"), r.get("kind"), r.get("text"))).collect())
}

pub async fn events_for_fact(pool: &PgPool, fact_id: i64) -> Result<Vec<Event>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT e.id, e.source, e.ts, e.body FROM events e
         JOIN fact_events fe ON fe.event_id = e.id WHERE fe.fact_id = $1 ORDER BY e.id",
    )
    .bind(fact_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| Event { id: r.get("id"), source: r.get("source"), ts: r.get("ts"), body: r.get("body") })
        .collect())
}

#[cfg(test)]
pub async fn test_pool() -> PgPool {
    dotenvy::dotenv().ok();
    crate::db::database::connect(&std::env::var("DATABASE_URL").unwrap()).await.unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(b: &str) -> NewEvent {
        NewEvent { source: "shell:cmd".into(), ts: 0, body: b.into() }
    }

    #[tokio::test]
    async fn insert_is_idempotent() {
        let pool = test_pool().await;
        let project = format!("t-{}", std::process::id());
        let evs = [ev("a"), ev("b")];
        assert_eq!(insert_events(&pool, &project, &evs).await.unwrap(), 2);
        assert_eq!(insert_events(&pool, &project, &evs).await.unwrap(), 0);
    }
}
