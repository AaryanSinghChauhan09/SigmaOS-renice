//! renice — process priority adjustment engine for SigmaOS.
//!
//! Wraps `setpriority(2)`/`getpriority(2)` via libc for process,
//! process-group, and user targets; resolves `-u` names through
//! `/etc/passwd` and `-c` commands through `/proc/*/comm`.
//!
//! Inspired by `renice(1)` (coreutils); clean-room Rust.

#![warn(missing_docs)]

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// renice errors.
#[derive(Debug, thiserror::Error)]
pub enum ReniceError {
    /// I/O failure.
    #[error("io: {0}")]
    Io(#[from] io::Error),
    /// setpriority/getpriority syscall failure.
    #[error("setpriority: {0}")]
    Priority(String),
    /// Unknown user name.
    #[error("no such user: {0}")]
    NoUser(String),
    /// No targets given.
    #[error("no process, user, or command specified")]
    NoTarget,
}

/// Priority domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Domain {
    /// Single process (`-p`).
    Process,
    /// Process group (`-g`).
    Pgroup,
    /// All processes of a user (`-u`).
    User,
}

/// One resolved target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// Domain.
    pub domain: Domain,
    /// pid / pgid / uid.
    pub id: i32,
    /// Display label (pid number, user name, command name).
    pub label: String,
}

/// Clamp a nice increment result into -20..=19.
pub fn clamp_nice(v: i64) -> i32 {
    v.clamp(-20, 19) as i32
}

/// getpriority(2) wrapper. Returns nice value -20..=19.
pub fn get_nice(domain: Domain, id: i32) -> Result<i32, ReniceError> {
    let which = match domain {
        Domain::Process => libc::PRIO_PROCESS,
        Domain::Pgroup => libc::PRIO_PGRP,
        Domain::User => libc::PRIO_USER,
    };
    // SAFETY: getpriority may legitimately return -1, so errno must be
    // cleared first and checked after.
    unsafe { *libc::__errno_location() = 0 };
    let v = unsafe { libc::getpriority(which, id as u32) };
    let err = unsafe { *libc::__errno_location() };
    if v == -1 && err != 0 {
        return Err(ReniceError::Priority(
            io::Error::from_raw_os_error(err).to_string(),
        ));
    }
    Ok(v)
}

/// setpriority(2) wrapper.
pub fn set_nice(domain: Domain, id: i32, nice: i32) -> Result<(), ReniceError> {
    let which = match domain {
        Domain::Process => libc::PRIO_PROCESS,
        Domain::Pgroup => libc::PRIO_PGRP,
        Domain::User => libc::PRIO_USER,
    };
    // SAFETY: plain syscall wrapper; nice already clamped by caller.
    let rc = unsafe { libc::setpriority(which, id as u32, nice) };
    if rc != 0 {
        return Err(ReniceError::Priority(
            io::Error::last_os_error().to_string(),
        ));
    }
    Ok(())
}

/// Resolve a user name to uid via `/etc/passwd` text.
pub fn uid_of(name: &str, passwd_text: &str) -> Option<u32> {
    for line in passwd_text.lines() {
        let f: Vec<&str> = line.split(':').collect();
        if f.len() >= 3 && f[0] == name {
            return f[2].parse().ok();
        }
    }
    None
}

/// Apply `increment` to one target: read old nice, compute clamped
/// new value, set it, return (old, new).
pub fn adjust(target: &Target, increment: i32) -> Result<(i32, i32), ReniceError> {
    let old = get_nice(target.domain, target.id)?;
    let new = clamp_nice(old as i64 + increment as i64);
    if new != old {
        set_nice(target.domain, target.id, new)?;
    }
    Ok((old, new))
}

/// Collect pids whose `/proc/<pid>/comm` equals `name` (case-sensitive,
/// like pkill -x). `proc_root` is fixture-overridable.
pub fn pids_named(name: &str, proc_root: &Path) -> Vec<i32> {
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir(proc_root) else {
        return out;
    };
    for e in rd.flatten() {
        let fname = e.file_name().to_string_lossy().into_owned();
        let Ok(pid) = fname.parse::<i32>() else {
            continue;
        };
        if let Ok(comm) = fs::read_to_string(e.path().join("comm")) {
            if comm.trim() == name {
                out.push(pid);
            }
        }
    }
    out.sort_unstable();
    out
}

/// Process name for display (`/proc/<pid>/comm` or stat fallback).
pub fn proc_name(pid: i32, proc_root: &Path) -> String {
    fs::read_to_string(proc_root.join(pid.to_string()).join("comm"))
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| pid.to_string())
}

/// Default proc root.
pub fn default_proc() -> PathBuf {
    PathBuf::from("/proc")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamp_bounds() {
        assert_eq!(clamp_nice(-100), -20);
        assert_eq!(clamp_nice(0), 0);
        assert_eq!(clamp_nice(5), 5);
        assert_eq!(clamp_nice(100), 19);
    }

    #[test]
    fn get_self_nice() {
        let pid = std::process::id() as i32;
        let v = get_nice(Domain::Process, pid).unwrap();
        assert!((-20..=19).contains(&v));
    }

    #[test]
    fn adjust_self_roundtrip() {
        let pid = std::process::id() as i32;
        let t = Target {
            domain: Domain::Process,
            id: pid,
            label: pid.to_string(),
        };
        let before = get_nice(Domain::Process, pid).unwrap();
        // +0 is a no-op that must succeed
        let (old, new) = adjust(&t, 0).unwrap();
        assert_eq!(old, before);
        assert_eq!(new, before);
        // restore not needed (unchanged)
    }

    #[test]
    fn uid_of_parses() {
        let pw = "root:x:0:0:root:/root:/bin/bash\nbob:x:1000:1000::/home/bob:/bin/sh\n";
        assert_eq!(uid_of("root", pw), Some(0));
        assert_eq!(uid_of("bob", pw), Some(1000));
        assert_eq!(uid_of("nobody", pw), None);
    }

    #[test]
    fn pids_named_fixture() {
        let dir = std::env::temp_dir().join(format!("renice-fix-{}", std::process::id()));
        fs::create_dir_all(dir.join("123")).unwrap();
        fs::create_dir_all(dir.join("456")).unwrap();
        fs::create_dir_all(dir.join("abc")).unwrap(); // non-pid dir
        fs::write(dir.join("123/comm"), "myapp\n").unwrap();
        fs::write(dir.join("456/comm"), "other\n").unwrap();
        fs::write(dir.join("abc/comm"), "myapp\n").unwrap(); // ignored
        let v = pids_named("myapp", &dir);
        assert_eq!(v, vec![123]);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn proc_name_reads_comm() {
        let dir = std::env::temp_dir().join(format!("renice-nm-{}", std::process::id()));
        fs::create_dir_all(dir.join("99")).unwrap();
        fs::write(dir.join("99/comm"), "thing\n").unwrap();
        assert_eq!(proc_name(99, &dir), "thing");
        assert_eq!(proc_name(98, &dir), "98");
        fs::remove_dir_all(&dir).ok();
    }
}
