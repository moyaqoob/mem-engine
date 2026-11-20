mod cli;
mod data;
mod db;
mod refine;

#[tokio::main]
async fn main() {
    // Load DATABASE_URL from .env (Rust does not read .env by itself)
    dotenvy::dotenv().expect("failed to read .env");
    let url = std::env::var("DATABASE_URL").expect("set DATABASE_URL in .env");
    let pool = db::database::connect(&url).await.expect("database: failed to connect");
    let project = std::fs::canonicalize(".").expect("cwd").to_string_lossy().into_owned();
    // canonicalize on Windows yields a \?\ prefix; strip it so it matches Claude's folder slug
    let project = project.strip_prefix(r"\\?\").unwrap_or(&project).to_string();

    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["sync"] => cli::sync(&pool, &project).await,
        ["resume"] => cli::resume(&pool, &project).await,
        ["why", n] => match cli::why(&pool, &project, n).await {
            Ok(s) => println!("{s}"),
            Err(e) => eprintln!("{e}"),
        },
        _ => eprintln!("usage: mem-engine sync | resume | why <n>"),
    }
}
