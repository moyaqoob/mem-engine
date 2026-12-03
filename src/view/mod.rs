mod format;

use crate::db::store::{self, Event};
use crate::timewin::{self, Window};
use chrono::Local;
use format::window_label;
use sqlx::SqlitePool;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lens {
    Session,
    Files,
    Commits,
    Commands,
}

pub fn parse_lens(s: &str) -> Option<Lens> {
    match s {
        "session" => Some(Lens::Session),
        "files" => Some(Lens::Files),
        "commits" => Some(Lens::Commits),
        "commands" => Some(Lens::Commands),
        _ => None,
    }
}

pub async fn show(pool: &SqlitePool, project: &str, lens: Lens, window: Window) -> Result<(), String> {
    let earliest = store::earliest_ts(pool, project).await.map_err(|e| e.to_string())?;
    let (start, end) = timewin::resolve(&window, Local::now(), earliest);
    let mut evs = store::events_between(pool, project, start, end)
        .await
        .map_err(|e| e.to_string())?;

    // Shell history has ts=0 (no real time). Only pull it into the commands lens,
    // never into session — otherwise "since" dumps the whole history file.
    if matches!(lens, Lens::Commands) {
        let extra = store::events_between(pool, project, 0, 1).await.map_err(|e| e.to_string())?;
        for e in extra {
            if e.source == "shell:cmd" && !evs.iter().any(|x| x.id == e.id) {
                evs.push(e);
            }
        }
    }

    let label = window_label(&window);
    let text = match lens {
        Lens::Session => {
            if evs.is_empty() {
                empty(&label);
                return Ok(());
            }
            format::format_session(&evs, &label)
        }
        Lens::Commits => {
            if !evs.iter().any(|e| e.source == "git:commit") {
                empty(&label);
                return Ok(());
            }
            format::format_commits(&evs, &label)
        }
        Lens::Files => {
            if !evs.iter().any(|e| e.source == "git:file") {
                empty(&label);
                return Ok(());
            }
            format::format_files(&evs, &label)
        }
        Lens::Commands => {
            let has = evs.iter().any(|e| {
                e.source == "shell:cmd" && (e.body.starts_with("git ") || e.body.starts_with("cargo "))
            });
            if !has {
                empty(&label);
                return Ok(());
            }
            format::format_commands(&evs, &label)
        }
    };
    print!("{text}");
    Ok(())
}

fn empty(label: &str) {
    println!("nothing recorded for {label} — try: mem-engine sync");
}

/// Exposed for formatter tests.
pub use format::{format_commits, format_commands, format_files, format_session};

pub fn sample_event(source: &str, body: &str) -> Event {
    Event { id: 1, source: source.into(), ts: 1, body: body.into() }
}
