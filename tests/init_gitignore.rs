use mem_engine::init::init_project;
use std::fs;

#[test]
fn init_creates_mem_engine_and_gitignore() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join(".git").join("hooks")).unwrap();

    init_project(root).unwrap();

    assert!(root.join(".mem-engine").is_dir());
    let gi = fs::read_to_string(root.join(".gitignore")).unwrap();
    assert!(gi.lines().any(|l| l.trim() == ".mem-engine/"));
    let hook = fs::read_to_string(root.join(".git").join("hooks").join("pre-push")).unwrap();
    assert!(hook.contains("mem-engine sync"));
    assert!(hook.contains("exit 0"));
}

#[test]
fn init_is_idempotent_on_gitignore() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join(".git").join("hooks")).unwrap();
    fs::write(root.join(".gitignore"), "target/\n.mem-engine/\n").unwrap();

    init_project(root).unwrap();
    let gi = fs::read_to_string(root.join(".gitignore")).unwrap();
    assert_eq!(gi.matches(".mem-engine/").count(), 1);
}
