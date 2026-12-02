use crate::db::store::Event;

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
    let mut chat = Vec::new();
    let mut files = Vec::new();
    for e in evs {
        match e.source.as_str() {
            "git:commit" => commits.push(e),
            "shell:cmd" => commands.push(e),
            "mr" => activity.push(e),
            "claude:user" | "claude:assistant" => chat.push(e),
            "git:file" => files.push(e),
            _ => activity.push(e),
        }
    }
    let mut out = format!("session · {label}\n");
    section(&mut out, "Commits", &commits, |e| commit_subject(&e.body));
    let files_u = unique_by_body(&files);
    section(&mut out, "Files", &files_u, |e| e.body.clone());
    section(&mut out, "Commands", &commands, |e| e.body.clone());
    section(&mut out, "Activity", &activity, |e| e.body.clone());
    section(&mut out, "Chat", &chat, |e| e.body.clone());
    out
}

pub fn format_commits(evs: &[Event], label: &str) -> String {
    let mut out = format!("commits · {label}\n");
    let list: Vec<_> = evs.iter().filter(|e| e.source == "git:commit").collect();
    if list.is_empty() {
        out.push_str("  (none)\n");
    } else {
        for e in list {
            out.push_str(&format!("  · {}\n", commit_subject(&e.body)));
        }
    }
    out
}

pub fn format_files(evs: &[Event], label: &str) -> String {
    let files: Vec<_> = evs.iter().filter(|e| e.source == "git:file").collect();
    let files = unique_by_body(&files);
    let mut out = format!("files · {label}\n");
    if files.is_empty() {
        out.push_str("  (none)\n");
    } else {
        for e in &files {
            out.push_str(&format!("  · {}\n", e.body));
        }
    }
    out
}

pub fn format_commands(evs: &[Event], label: &str) -> String {
    let mut out = format!("commands · {label}\n");
    let cmds: Vec<_> = evs
        .iter()
        .filter(|e| e.source == "shell:cmd")
        .filter(|e| e.body.starts_with("git ") || e.body.starts_with("cargo "))
        .collect();
    if cmds.is_empty() {
        out.push_str("  (none)\n");
    } else {
        for e in cmds {
            out.push_str(&format!("  · {}\n", e.body));
        }
    }
    out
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

fn section(out: &mut String, title: &str, items: &[&Event], line: impl Fn(&Event) -> String) {
    if items.is_empty() {
        return;
    }
    out.push_str(&format!("\n{title}\n"));
    for item in items {
        out.push_str(&format!("  · {}\n", line(item)));
    }
}
