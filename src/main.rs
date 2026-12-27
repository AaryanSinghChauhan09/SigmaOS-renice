//! sigmaos-renice — process priority adjustment CLI.

#![forbid(unsafe_code)]

use sigmaos_renice_lib as renice;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "\
sigmaos-renice — adjust process scheduling priority (nice value)

Usage: sigmaos-renice [OPTIONS]

Options:
  -n, --increment N   priority increment (-20..19; may repeat per target)
  -p, --pid PID       adjust process id (repeatable)
  -g, --pgrp PGID     adjust process group (repeatable)
  -u, --user USER     adjust all processes of user (repeatable)
  -c, --command CMD   adjust all processes named CMD (repeatable)
      --proc-dir DIR  /proc override (fixtures/tests)
      --passwd FILE   passwd file override (default /etc/passwd)
  -v, --verbose       show old -> new for each target
      --help          show this help
      --version       print version

Nice values run -20 (highest) to +19 (lowest). Lowering priority
(negative increments) requires appropriate privileges.
";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut increment: Option<i32> = None;
    let mut pids: Vec<i32> = Vec::new();
    let mut pgrps: Vec<i32> = Vec::new();
    let mut users: Vec<String> = Vec::new();
    let mut commands: Vec<String> = Vec::new();
    let mut proc_dir = renice::default_proc();
    let mut passwd = PathBuf::from("/etc/passwd");
    let mut verbose = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => {
                print!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            "--version" => {
                println!("sigmaos-renice {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            "-n" | "--increment" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    eprintln!("sigmaos-renice: -n requires a value");
                    return ExitCode::from(2);
                };
                match v.parse::<i32>() {
                    Ok(n) => increment = Some(n),
                    Err(_) => {
                        eprintln!("sigmaos-renice: invalid increment '{v}'");
                        return ExitCode::from(2);
                    }
                }
            }
            "-p" | "--pid" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    eprintln!("sigmaos-renice: -p requires a pid");
                    return ExitCode::from(2);
                };
                match v.parse::<i32>() {
                    Ok(n) => pids.push(n),
                    Err(_) => {
                        eprintln!("sigmaos-renice: invalid pid '{v}'");
                        return ExitCode::from(2);
                    }
                }
            }
            "-g" | "--pgrp" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    eprintln!("sigmaos-renice: -g requires a pgid");
                    return ExitCode::from(2);
                };
                match v.parse::<i32>() {
                    Ok(n) => pgrps.push(n),
                    Err(_) => {
                        eprintln!("sigmaos-renice: invalid pgid '{v}'");
                        return ExitCode::from(2);
                    }
                }
            }
            "-u" | "--user" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    eprintln!("sigmaos-renice: -u requires a user");
                    return ExitCode::from(2);
                };
                users.push(v.clone());
            }
            "-c" | "--command" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    eprintln!("sigmaos-renice: -c requires a command");
                    return ExitCode::from(2);
                };
                commands.push(v.clone());
            }
            "--proc-dir" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    eprintln!("sigmaos-renice: --proc-dir requires a dir");
                    return ExitCode::from(2);
                };
                proc_dir = PathBuf::from(v);
            }
            "--passwd" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    eprintln!("sigmaos-renice: --passwd requires a file");
                    return ExitCode::from(2);
                };
                passwd = PathBuf::from(v);
            }
            "-v" | "--verbose" => verbose = true,
            other => {
                eprintln!("sigmaos-renice: unknown option: {other}");
                return ExitCode::from(2);
            }
        }
        i += 1;
    }

    let Some(n) = increment else {
        eprintln!("sigmaos-renice: -n/--increment is required");
        return ExitCode::from(2);
    };

    // Resolve user names → uids.
    let passwd_text = fs::read_to_string(&passwd).unwrap_or_default();
    let mut targets: Vec<renice::Target> = Vec::new();
    for pid in &pids {
        targets.push(renice::Target {
            domain: renice::Domain::Process,
            id: *pid,
            label: renice::proc_name(*pid, &proc_dir),
        });
    }
    for pg in &pgrps {
        targets.push(renice::Target {
            domain: renice::Domain::Pgroup,
            id: *pg,
            label: format!("pgid {pg}"),
        });
    }
    for u in &users {
        match renice::uid_of(u, &passwd_text) {
            Some(uid) => targets.push(renice::Target {
                domain: renice::Domain::User,
                id: uid as i32,
                label: u.clone(),
            }),
            None => {
                eprintln!("sigmaos-renice: no such user: {u}");
                return ExitCode::from(1);
            }
        }
    }
    for c in &commands {
        let pids = renice::pids_named(c, &proc_dir);
        if pids.is_empty() {
            eprintln!("sigmaos-renice: no process named '{c}'");
            return ExitCode::from(1);
        }
        for pid in pids {
            targets.push(renice::Target {
                domain: renice::Domain::Process,
                id: pid,
                label: c.clone(),
            });
        }
    }

    if targets.is_empty() {
        eprintln!("sigmaos-renice: no process, user, or command specified");
        return ExitCode::from(2);
    }

    let mut failed = false;
    for t in &targets {
        match renice::adjust(t, n) {
            Ok((old, new)) => {
                if verbose || t.domain != renice::Domain::Process {
                    println!("{} ({}) {} -> {}", t.id, t.label, old, new);
                }
            }
            Err(e) => {
                eprintln!("sigmaos-renice: {}: {e}", t.label);
                failed = true;
            }
        }
    }
    if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
