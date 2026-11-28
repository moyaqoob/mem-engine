#[tokio::test]
async fn connect_creates_events_table() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("db.sqlite");
    let pool = mem_engine::db::database::connect(&db).await.unwrap();
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sqlite_master WHERE name='events'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n, 1);
}
