//! Test-only process readiness (CI-TEST-KILL-AFTER-LOADER), shared by
//! ken-cli integration tests.
//!
//! A test that SIGKILLs a process it just exec'd can land the kill inside
//! ld.so. Strace then may print an undecodable `???` entry whose only witness
//! is its own SIGKILL reap, and the CI read audit correctly refuses that
//! record. Before such a kill, wait until the target is blocked in its own
//! program, which by construction is past the loader.
//!
//! The kernel serves `/proc/<pid>/syscall` only to a same-uid ancestor under
//! Yama ptrace_scope 1, so the caller must be the target's ancestor.
//! `ken-host`'s `test_support` module is the crate-internal copy; both assert
//! the same postcondition.
#![allow(dead_code)] // Each including test binary uses a subset.

use std::time::{Duration, Instant};

/// The blocking call a caller names for its target. Neither ld.so nor libc
/// startup makes either call, so each state is past the loader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocked {
    /// `/proc/<pid>/syscall` field 0 is `SYS_clock_nanosleep` or
    /// `SYS_nanosleep`, as in `sleep`.
    Sleep,
    /// Some task's `/proc/<pid>/task/<tid>/syscall` field 0 is `SYS_read`
    /// and field 1, the fd argument, is 0x0.
    ReadStdin,
}

impl Blocked {
    /// How long to wait for this state before failing. A sleep target blocks
    /// within milliseconds of exec. A stdin reader is an own-program worker
    /// that does real startup work first: 1.30-1.49 s unloaded. Its bound
    /// matches abi_s5's existing CI wait for the same predicate.
    fn bound(self) -> Duration {
        match self {
            Blocked::Sleep => Duration::from_secs(5),
            Blocked::ReadStdin => Duration::from_secs(120),
        }
    }
}

fn line_matches(state: Blocked, line: &str) -> bool {
    let mut fields = line.split_whitespace();
    let number = fields
        .next()
        .and_then(|field| field.parse::<libc::c_long>().ok());
    match state {
        Blocked::Sleep => {
            number == Some(libc::SYS_clock_nanosleep) || number == Some(libc::SYS_nanosleep)
        }
        Blocked::ReadStdin => number == Some(libc::SYS_read) && fields.next() == Some("0x0"),
    }
}

/// Whether `pid` is in `state` now, without waiting. abi_s5 polls this
/// across candidate pids under its own bound.
pub fn blocked(pid: u32, state: Blocked) -> bool {
    observe(pid, state).0
}

/// One observation: whether `pid` is in `state`, and the last line (or read
/// error) seen, for the failure message.
fn observe(pid: u32, state: Blocked) -> (bool, String) {
    let paths = match state {
        Blocked::Sleep => vec![format!("/proc/{pid}/syscall")],
        Blocked::ReadStdin => match std::fs::read_dir(format!("/proc/{pid}/task")) {
            Ok(entries) => entries
                .filter_map(|entry| entry.ok())
                .map(|entry| {
                    format!(
                        "/proc/{pid}/task/{}/syscall",
                        entry.file_name().to_string_lossy()
                    )
                })
                .collect(),
            Err(error) => return (false, format!("/proc/{pid}/task: {error}")),
        },
    };
    let mut last = String::from("<no task>");
    for path in paths {
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                let line = text.trim_end().to_owned();
                if line_matches(state, &line) {
                    return (true, line);
                }
                last = line;
            }
            Err(error) => last = format!("{path}: {error}"),
        }
    }
    (false, last)
}

/// Wait until `pid` is blocked in `state`, then assert it. The assert is the
/// pin: a caller that skips the wait reaches it while the target is still in
/// the loader, and it fires.
pub fn wait_until_blocked(pid: u32, state: Blocked) {
    let deadline = Instant::now() + state.bound();
    while !observe(pid, state).0 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_blocked(pid, state);
}

/// The postcondition shared with the ken-cli copy.
pub fn assert_blocked(pid: u32, state: Blocked) {
    let (holds, last) = observe(pid, state);
    assert!(
        holds,
        "pid {pid} not blocked in {state:?} within {:?}; last /proc syscall line: {last:?}",
        state.bound()
    );
}
