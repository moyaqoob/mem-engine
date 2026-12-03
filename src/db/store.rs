use sqlx::{SqlitePool, Row};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

#[derive(Debug, Clone)]
pub struct NewEvent {
    pub source: String,
    pub ts: i64,
    pub body: String,
}

#[derive(Debug, Clone)]
pub struct Event {
    pub id: i64,
    pub source: String,
    pub ts: i64,
    pub body: String,
}

fn event_hash(project: &str, source: &str, ts: i64, body: &str) -> String {
    let mut h = DefaultHasher::new();
    project.hash(&mut h);
    source.hash(&mut h);
    ts.hash(&mut h);
    body.hash(&mut h);
    format!("{:016x}", h.finish())
}

/// Insert events; duplicates (same project/source/ts/body) are ignored. Returns rows inserted.
pub async fn insert_events(pool: &SqlitePool, project: &str, evs: &[NewEvent]) -> Result<u64, sqlx::Error> {
    let mut n = 0;
    for e in evs {
        let hash = event_hash(project, &e.source, e.ts, &e.body);
        n += sqlx::query(
            "INSERT INTO events (project, source, ts, body, hash)
             VALUES (?, ?, ?, ?, ?)
             ON CONFLICT (hash) DO NOTHING",
        )
        .bind(project)
        .bind(&e.source)
        .bind(e.ts)
        .bind(&e.body)
        .bind(&hash)
        .execute(pool)
        .await?
        .rows_affected();
    }
    Ok(n)
}

pub async fn unrefined(pool: &SqlitePool, project: &str, source_prefix: &str) -> Result<Vec<Event>, sqlx::Error> {
    let pattern = format!("{source_prefix}%");
    let rows = sqlx::query(
        "SELECT id, source, ts, body FROM events
         WHERE project = ? AND refined = 0 AND source LIKE ? ORDER BY id",
    )
    .bind(project)
    .bind(&pattern)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| Event { id: r.get("id"), source: r.get("source"), ts: r.get("ts"), body: r.get("body") })
        .collect())
}

pub async fn mark_refined(pool: &SqlitePool, ids: &[i64]) -> Result<(), sqlx::Error> {
    for id in ids {
        sqlx::query("UPDATE events SET refined = 1 WHERE id = ?")
            .bind(id)
            .execute(pool)
            .await?;
    }
    Ok(())
}

pub async fn insert_fact(
    pool: &SqlitePool, project: &str, kind: &str, text: &str, ts: i64, event_ids: &[i64],
) -> Result<i64, sqlx::Error> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO facts (project, kind, text, ts) VALUES (?, ?, ?, ?) RETURNING id",
    )
    .bind(project).bind(kind).bind(text).bind(ts)
    .fetch_one(pool)
    .await?;
    for e in event_ids {
        sqlx::query("INSERT INTO fact_events (fact_id, event_id) VALUES (?, ?) ON CONFLICT DO NOTHING")
            .bind(id).bind(e).execute(pool).await?;
    }
    Ok(id)
}

/// (fact id, kind, text) in stable display order: by kind, then id.
pub async fn facts_for(pool: &SqlitePool, project: &str) -> Result<Vec<(i64, String, String)>, sqlx::Error> {
    let rows = sqlx::query("SELECT id, kind, text FROM facts WHERE project = ? ORDER BY kind, id")
        .bind(project)
        .fetch_all(pool)
        .await?;
    Ok(rows.iter().map(|r| (r.get("id"), r.get("kind"), r.get("text"))).collect())
}

pub async fn events_for_fact(pool: &SqlitePool, fact_id: i64) -> Result<Vec<Event>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT e.id, e.source, e.ts, e.body FROM events e
         JOIN fact_events fe ON fe.event_id = e.id WHERE fe.fact_id = ? ORDER BY e.id",
    )
    .bind(fact_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| Event { id: r.get("id"), source: r.get("source"), ts: r.get("ts"), body: r.get("body") })
        .collect())
}

/// All events for a project, newest first (raw collected data).
pub async fn events_for(pool: &SqlitePool, project: &str, limit: i64) -> Result<Vec<Event>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT id, source, ts, body FROM events WHERE project = ? ORDER BY id DESC LIMIT ?",
    )
    .bind(project)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| Event { id: r.get("id"), source: r.get("source"), ts: r.get("ts"), body: r.get("body") })
        .collect())
}

/// Events in half-open range `[start_ts, end_ts)`.
pub async fn events_between(
    pool: &SqlitePool, project: &str, start_ts: i64, end_ts: i64,
) -> Result<Vec<Event>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT id, source, ts, body FROM events
         WHERE project = ? AND ts >= ? AND ts < ? ORDER BY ts, id",
    )
    .bind(project)
    .bind(start_ts)
    .bind(end_ts)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| Event { id: r.get("id"), source: r.get("source"), ts: r.get("ts"), body: r.get("body") })
        .collect())
}

pub async fn earliest_ts(pool: &SqlitePool, project: &str) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_scalar("SELECT MIN(ts) FROM events WHERE project = ? AND ts > 0")
        .bind(project)
        .fetch_one(pool)
        .await
}

/// Unrefined events of any source (for rules-only refine).
pub async fn unrefined_all(pool: &SqlitePool, project: &str) -> Result<Vec<Event>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT id, source, ts, body FROM events
         WHERE project = ? AND refined = 0 ORDER BY id",
    )
    .bind(project)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| Event { id: r.get("id"), source: r.get("source"), ts: r.get("ts"), body: r.get("body") })
        .collect())
}
