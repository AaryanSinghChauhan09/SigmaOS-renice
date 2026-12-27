//! CLI-level tests for sigmaos-renice (AAA).

use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_sigmaos-renice")
}

fn sleeper() -> std::process::Child {
    // spawn a child we can renice safely: `sleep 30`
    Command::new("sleep").arg("30").spawn().unwrap()
}

#[test]
fn help_exits_zero() {
    let out = Command::new(bin()).arg("--help").output().unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("nice"));
}

#[test]
fn version_exits_zero() {
    let out = Command::new(bin()).arg("--version").output().unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("sigmaos-renice"));
}

#[test]
fn unknown_option_fails() {
    let out = Command::new(bin()).arg("--bogus").output().unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn missing_increment_fails() {
    let mut child = sleeper();
    let pid = child.id().to_string();
    let out = Command::new(bin()).args(["-p", &pid]).output().unwrap();
    child.kill().ok();
    child.wait().ok();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn bad_increment_fails() {
    let out = Command::new(bin())
        .args(["-n", "abc", "-p", "1"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn bad_pid_fails() {
    let out = Command::new(bin())
        .args(["-n", "5", "-p", "abc"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn renice_own_child() {
    let mut child = sleeper();
    let pid = child.id().to_string();
    // +5 on our own child is always permitted
    let out = Command::new(bin())
        .args(["-n", "5", "-p", &pid, "-v"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("->"));
    // restore to 0
    let _ = Command::new(bin()).args(["-n", "-5", "-p", &pid]).output();
    child.kill().ok();
    child.wait().ok();
}

#[test]
fn renice_clamps_at_19() {
    let mut child = sleeper();
    let pid = child.id().to_string();
    // +100 clamps to 19
    let out = Command::new(bin())
        .args(["-n", "100", "-p", &pid, "-v"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("19"), "got: {s}");
    child.kill().ok();
    child.wait().ok();
}

#[test]
fn nonexistent_pid_fails() {
    // pid 999999 almost certainly doesn't exist
    let out = Command::new(bin())
        .args(["-n", "5", "-p", "999999"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn unknown_user_fails() {
    let out = Command::new(bin())
        .args(["-n", "5", "-u", "no_such_user_xyz_123"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn command_target_resolves() {
    let mut child = sleeper();
    let out = Command::new(bin())
        .args(["-n", "3", "-c", "sleep", "-v"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("sleep"));
    child.kill().ok();
    child.wait().ok();
}

#[test]
fn no_targets_fails() {
    let out = Command::new(bin()).args(["-n", "5"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
}
