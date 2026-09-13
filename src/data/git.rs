use std::process::Command;

pub fn current() {
    let output = Command::new("git")
        .args(["branch", "--show-current"])
        .output()
        .expect("failed to run git");

    let branch = String::from_utf8_lossy(&output.stdout);
    println!("branch: {}", branch.trim());
}

pub fn status() {
    let output = Command::new("git")
        .args(["status", "--porcelain"])
        .output()
        .expect("failed to run git");

    let status = String::from_utf8_lossy(&output.stdout);
    let status = status.trim();
    if status.is_empty() {
        println!("status: clean");
    } else {
        println!("status:\n{status}");
    }
}

pub fn log() {
    let output = Command::new("git")
        .args(["log", "-10", "--format=%H|%ci|%s"])
        .output()
        .expect("failed to run git");

    let log = String::from_utf8_lossy(&output.stdout);
    println!("log:\n{}", log.trim());
}



