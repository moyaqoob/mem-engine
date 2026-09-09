use std::process::Command;

pub fn current() {
    let output = Command::new("git")
        .args(["branch", "--show-current"])
        .output()
        .expect("failed to run git");

    let branch = String::from_utf8_lossy(&output.stdout);
    print!("{}", branch.trim());
}
