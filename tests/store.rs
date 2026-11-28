use mem_engine::db::database;
use mem_engine::db::store::{insert_events, NewEvent};
use sqlx::SqlitePool;

async fn test_pool() -> SqlitePool {
    let dir = tempfile::tempdir().unwrap();
    database::connect(&dir.path().join("db.sqlite")).await.unwrap()
}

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
