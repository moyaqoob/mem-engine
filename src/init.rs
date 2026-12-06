use std::path::Path;

const GITIGNORE_LINE: &str = ".mem-engine/";

const PRE_PUSH: &str = r#"#!/bin/sh
# mem-engine: refresh local memory; never block push
if command -v mem-engine >/dev/null 2>&1; then
  MEM_ENGINE_NO_UI=1 mem-engine sync || echo "mem-engine: sync failed (push continues)" >&2
fi
exit 0
"#;

/// Create `.mem-engine/`, ensure `.gitignore`, install non-blocking `pre-push` hook.
pub fn init_project(repo_root: &Path) -> Result<(), String> {
    let mem = repo_root.join(".mem-engine");
    std::fs::create_dir_all(&mem).map_err(|e| format!("create .mem-engine: {e}"))?;

    ensure_gitignore(repo_root)?;
    install_pre_push(repo_root)?;
    Ok(())
}

fn ensure_gitignore(repo_root: &Path) -> Result<(), String> {
    let path = repo_root.join(".gitignore");
    let mut contents = if path.exists() {
        std::fs::read_to_string(&path).map_err(|e| format!("read .gitignore: {e}"))?
    } else {
        String::new()
    };
    let has = contents.lines().any(|l| {
        let t = l.trim();
        t == GITIGNORE_LINE || t == ".mem-engine"
    });
    if has {
        return Ok(());
    }
    if !contents.is_empty() && !contents.ends_with('\n') {
        contents.push('\n');
    }
    contents.push_str(GITIGNORE_LINE);
    contents.push('\n');
    std::fs::write(&path, contents).map_err(|e| format!("write .gitignore: {e}"))
}

fn install_pre_push(repo_root: &Path) -> Result<(), String> {
    let hooks = repo_root.join(".git").join("hooks");
    if !hooks.is_dir() {
        return Err("not a git repo (.git/hooks missing); run from a repository root".into());
    }
    let hook = hooks.join("pre-push");
    if hook.exists() {
        let existing = std::fs::read_to_string(&hook).unwrap_or_default();
        if existing.contains("mem-engine sync") {
            return Ok(());
        }
        let mut merged = existing;
        if !merged.ends_with('\n') {
            merged.push('\n');
        }
        merged.push_str("\n# --- mem-engine ---\n");
        merged.push_str(PRE_PUSH);
        std::fs::write(&hook, merged).map_err(|e| format!("update pre-push: {e}"))?;
    } else {
        std::fs::write(&hook, PRE_PUSH).map_err(|e| format!("write pre-push: {e}"))?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755));
    }
    Ok(())
}
