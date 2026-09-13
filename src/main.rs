mod data;
mod db;

#[tokio::main]
async fn main() {
    // Load DATABASE_URL from .env (Rust does not read .env by itself)
    dotenvy::dotenv().expect("failed to read .env");

    println!("memory layer.");

    data::git::current();
    data::git::status();
    data::git::log();

    let database_url = std::env::var("DATABASE_URL")
        .expect("set DATABASE_URL in .env");

    match db::database::connect(&database_url).await {
        Ok(_pool) => println!("database: connected"),
        Err(err) => eprintln!("database: failed to connect: {err}"),
    }

    println!("this is the end");
}
