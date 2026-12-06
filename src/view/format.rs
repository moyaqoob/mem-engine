use crate::db::store::Event;
use std::collections::BTreeMap;

const MAX_COMMITS: usize = 12;
const MAX_FILES: usize = 20;
const MAX_COMMANDS: usize = 15;
const MAX_ACTIVITY: usize = 8;

pub fn window_label(window: &crate::timewin::Window) -> String {
    use crate::timewin::Window;
    match window {
        Window::Today => "today".into(),
        Window::Yesterday => "yesterday".into(),
        Window::Since => "since start".into(),
        Window::On { y, m, d } => format!("on {y:04}-{m:02}-{d:02}"),
    }
}

pub fn format_session(evs: &[Event], label: &str) -> String {
    let mut commits = Vec::new();
    let mut commands = Vec::new();
    let mut activity = Vec::new();
    let mut files = Vec::new();
    for e in evs {
        match e.source.as_str() {
            "git:commit" => commits.push(e),
            "shell:cmd" if is_dev_command(&e.body) => commands.push(e),
            "mr" => activity.push(e),
            "git:file" => files.push(e),
            // shell noise + chat stay out of session — use sharper lenses later if needed
            "shell:cmd" | "claude:user" | "claude:assistant" => {}
            _ => activity.push(e),
        }
    }
    let mut out = format!("session · {label}\n");
    capped_section(&mut out, "Commits", &commits, MAX_COMMITS, |e| commit_subject(&e.body));
    let files_u = unique_by_body(&files);
    files_section(&mut out, &files_u);
    capped_section(&mut out, "Commands", &commands, MAX_COMMANDS, |e| e.body.clone());
    capped_section(&mut out, "Activity", &activity, MAX_ACTIVITY, |e| e.body.clone());
    out
}

pub fn format_commits(evs: &[Event], label: &str) -> String {
    let mut out = format!("commits · {label}\n");
    let list: Vec<_> = evs.iter().filter(|e| e.source == "git:commit").collect();
    if list.is_empty() {
        out.push_str("  (none)\n");
    } else {
        let show = take_last(&list, MAX_COMMITS);
        for e in &show {
            out.push_str(&format!("  · {}\n", commit_subject(&e.body)));
        }
        more(&mut out, list.len(), show.len());
    }
    out
}

pub fn format_files(evs: &[Event], label: &str) -> String {
    let files: Vec<_> = evs.iter().filter(|e| e.source == "git:file").collect();
    let files = unique_by_body(&files);
    let mut out = format!("files · {label} · {} changed\n", files.len());
    if files.is_empty() {
        out.push_str("\n  (none)\n");
    } else {
        files_body(&mut out, &files);
    }
    out
}

pub fn format_commands(evs: &[Event], label: &str) -> String {
    let mut out = format!("commands · {label}\n");
    let cmds: Vec<_> = evs
        .iter()
        .filter(|e| e.source == "shell:cmd" && is_dev_command(&e.body))
        .collect();
    if cmds.is_empty() {
        out.push_str("  (none)\n");
    } else {
        let show = take_last(&cmds, MAX_COMMANDS);
        for e in &show {
            out.push_str(&format!("  · {}\n", e.body));
        }
        more(&mut out, cmds.len(), show.len());
    }
    out
}

fn is_dev_command(body: &str) -> bool {
    body.starts_with("git ") || body.starts_with("cargo ")
}

fn commit_subject(body: &str) -> String {
    body.splitn(3, '|').nth(2).unwrap_or(body).to_string()
}

fn unique_by_body<'a>(evs: &[&'a Event]) -> Vec<&'a Event> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for e in evs {
        if seen.insert(e.body.as_str()) {
            out.push(*e);
        }
    }
    out
}

/// Prefer the most recent items (end of time-ordered list).
fn take_last<'a>(items: &[&'a Event], max: usize) -> Vec<&'a Event> {
    if items.len() <= max {
        items.to_vec()
    } else {
        items[items.len() - max..].to_vec()
    }
}

fn more(out: &mut String, total: usize, shown: usize) {
    if total > shown {
        out.push_str(&format!("  … and {} more\n", total - shown));
    }
}

fn files_section(out: &mut String, files: &[&Event]) {
    if files.is_empty() {
        return;
    }
    out.push_str("\nFiles\n");
    files_body(out, files);
}

/// Shared by the session and files views: capped, grouped by folder.
fn files_body(out: &mut String, files: &[&Event]) {
    let show = take_last(files, MAX_FILES);
    let paths: Vec<&str> = show.iter().map(|e| e.body.as_str()).collect();
    grouped(out, &paths);
    more(out, files.len(), show.len());
}

/// Print paths under their folder, so a long list reads as a tree.
fn grouped(out: &mut String, paths: &[&str]) {
    let mut dirs: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for &path in paths {
        let (dir, name) = match path.rfind('/') {
            Some(i) => (&path[..=i], &path[i + 1..]),
            None => ("./", path),
        };
        dirs.entry(dir).or_default().push(name);
    }
    for (dir, names) in dirs {
        out.push_str(&format!("  {dir}\n"));
        for name in names {
            out.push_str(&format!("    · {name}\n"));
        }
    }
}

fn capped_section(
    out: &mut String,
    title: &str,
    items: &[&Event],
    max: usize,
    line: impl Fn(&Event) -> String,
) {
    if items.is_empty() {
        return;
    }
    out.push_str(&format!("\n{title}\n"));
    let show = take_last(items, max);
    for item in &show {
        out.push_str(&format!("  · {}\n", line(item)));
    }
    more(out, items.len(), show.len());
}
