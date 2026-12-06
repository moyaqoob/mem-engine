use mem_engine::{cli, db, init, view};
use std::path::PathBuf;

fn project_root() -> PathBuf {
    std::fs::canonicalize(".").expect("cwd")
}

fn project_key(root: &PathBuf) -> String {
    let s = root.to_string_lossy();
    s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = project_root();
    let project = project_key(&root);

    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [] | ["help"] | ["-h"] | ["--help"] => cli::help(),
        ["init"] => match init::init_project(&root) {
            Ok(()) => println!("initialized .mem-engine/ (gitignore + pre-push)"),
            Err(e) => eprintln!("init failed: {e}"),
        },
        rest => {
            let db_path = root.join(".mem-engine").join("db.sqlite");
            let pool = match db::database::connect(&db_path).await {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("database: {e}\ntry: mem-engine init");
                    return;
                }
            };
            match rest {
                ["sync"] => cli::sync(&pool, &project).await,
                ["why", n] => match cli::why(&pool, &project, n).await {
                    Ok(s) => println!("{s}"),
                    Err(e) => eprintln!("{e}"),
                },
                // demoted aliases → session today
                ["events"] | ["resume"] => {
                    cli::show_lens(&pool, &project, view::Lens::Session, &[]).await
                }
                [lens, window @ ..] => match view::parse_lens(lens) {
                    Some(l) => cli::show_lens(&pool, &project, l, window).await,
                    None => {
                        eprintln!("unknown command '{lens}'");
                        cli::usage();
                    }
                },
                [] => cli::help(),
            }
        }
    }
}
