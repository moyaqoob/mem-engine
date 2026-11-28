use mem_engine::{cli, db};
use std::path::PathBuf;

#[tokio::main]
async fn main() {
    let db_path = PathBuf::from(".mem-engine").join("db.sqlite");
    let pool = db::database::connect(&db_path)
        .await
        .expect("database: failed to connect");
    let project = std::fs::canonicalize(".").expect("cwd").to_string_lossy().into_owned();
    // canonicalize on Windows yields a \?\ prefix; strip it so it matches Claude's folder slug
    let project = project.strip_prefix(r"\\?\").unwrap_or(&project).to_string();

    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["sync"] => cli::sync(&pool, &project).await,
        ["events"] => cli::events(&pool, &project).await,
        ["resume"] => cli::resume(&pool, &project).await,
        ["why", n] => match cli::why(&pool, &project, n).await {
            Ok(s) => println!("{s}"),
            Err(e) => eprintln!("{e}"),
        },
        _ => eprintln!("usage: mem-engine sync | events | resume | why <n>"),
    }
}
