# SigmaOS-renice

Process priority adjustment — renice by pid/name/user with permission checks

**Status:** beta · stability `beta` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `component`
- **Depends on:** none declared
- **Test evidence:** `Compiles and passes AAA unit tests`
- **Next milestone:** Hardware and runtime integration

## Overview

Process scheduling-priority adjustment for SigmaOS — the `renice(1)`
counterpart to `SigmaOS-nice`.

Where `nice` sets the priority of a *new* command, `renice` adjusts
*existing* processes, process groups, or all processes owned by a user.

## Usage

```sh
sigmaos-renice -n 5 -p 1234          # +5 nice on pid 1234
sigmaos-renice -n -3 -c nginx        # raise priority of all "nginx" procs
sigmaos-renice -n 10 -u builder      # all processes of user "builder"
sigmaos-renice -n 5 -g 4200          # whole process group
```

Options: `-n/--increment N` (required; -20..19, may be negative with
privilege), `-p/--pid`, `-g/--pgrp`, `-u/--user`, `-c/--command`,
`-v/--verbose` (print `old -> new` per target). Exit 0 on success,
1 on per-target failure, 2 on usage errors.

## Implementation

- `src/lib.rs` — `setpriority(2)`/`getpriority(2)` wrappers (process /
  pgrp / user domains), `clamp_nice` to -20..19, `/etc/passwd` user→uid
  resolution, `/proc/<pid>/comm` name matching, errno-correct
  getpriority handling (`-1` is a legal return).
- `src/main.rs` — CLI arg parsing, target resolution, per-target
  reporting; `#![forbid(unsafe_code)]` — the single libc boundary is
  documented in lib.rs.

## Differences vs coreutils renice

- No legacy `renice PRIORITY PID...` form (modern `-n` only).
- No POSIXLY_CORRECT / `-`/`+` niceness display decoration; prints
  raw nice values with `old -> new`.
- `-c` matches `comm` exactly (pkill `-x` semantics), not cmdline
  substring matching.

## License

GPL-3.0-or-later.

## See Also

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-renice)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
