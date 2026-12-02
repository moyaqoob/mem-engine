use std::process::Command;

pub fn current()->String {
    let output = Command::new("git")
        .args(["branch", "--show-current"])
        .output()
        .expect("failed to run git");

    let branch = String::from_utf8_lossy(&output.stdout).to_string();

    branch
}

pub fn status()->String {
    let output = Command::new("git")
        .args(["status", "--porcelain"])
        .output()
        .expect("failed to run git");

    let status = String::from_utf8_lossy(&output.stdout).to_string();
    let status = status.trim().to_string();
    if status.is_empty() {
        println!("status: clean");
    } else {
        println!("status:\n{status}");
    }
    status
}

pub fn log()->String {
    let output = Command::new("git")
        .args(["log", "-10", "--format=%H|%ci|%s"])
        .output()
        .expect("failed to run git");

    String::from_utf8_lossy(&output.stdout).to_string()
}

/// Commit unix times + file paths (for the files lens).
pub fn files_log() -> String {
    let output = Command::new("git")
        .args(["log", "-20", "--name-only", "--pretty=format:---%ct---"])
        .output()
        .expect("failed to run git");
    String::from_utf8_lossy(&output.stdout).to_string()
}



