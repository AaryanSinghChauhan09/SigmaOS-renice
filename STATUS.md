# STATUS — SigmaOS-renice

- Status: Beta
- Implementation: complete
- Tests: `cargo test` — 18 green (6 unit + 12 CLI); clippy `-D warnings` + fmt clean
- Verification: live-verified on this host (pid/group/user domains;
  EPERM on negative increment without privilege reported correctly)

## Known limits

- Nice increments only — cannot set an absolute priority (matches
  coreutils renice semantics; use `nice -n` for new commands).
- `-u` resolves via `/etc/passwd` text only (no NSS/LDAP).
- `-c` matches `/proc/<pid>/comm` exactly; cmdline substring match
  not implemented.
- Single-threaded sequential application; no JSON output.
