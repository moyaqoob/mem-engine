use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;

/// Connect to Postgres and create tables from schema.sql if they don't exist.
pub async fn connect(database_url: &str) -> Result<PgPool, sqlx::Error> {
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(database_url)
        .await?;

    // include_str! embeds schema.sql into the binary at compile time
    sqlx::raw_sql(include_str!("schema.sql"))
        .execute(&pool)
        .await?;

    println!("database: schema ready");
    Ok(pool)
}
