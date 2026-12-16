//! Test-only process readiness (CI-TEST-KILL-AFTER-LOADER).
//!
//! A test that SIGKILLs a process it just exec'd can land the kill inside
//! ld.so. Strace then may print an undecodable `???` entry whose only witness
//! is its own SIGKILL reap, and the CI read audit correctly refuses that
//! record. Before such a kill, wait until the target is blocked in its own
//! program, which by construction is past the loader.
//!
//! The kernel serves `/proc/<pid>/syscall` only to a same-uid ancestor under
//! Yama ptrace_scope 1, so the caller must be the target's ancestor.
//! `crates/ken-cli/tests/support/process_blocked.rs` is the ken-cli copy for
//! integration tests; both assert the same postcondition.

use std::time::{Duration, Instant};

/// The blocking call a caller names for its target. Neither ld.so nor libc
/// startup makes either call, so each state is past the loader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Blocked {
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

/// One observation: whether `pid` is in `state`, and the last line (or read
/// error) seen, for the failure message.
fn observe(pid: libc::pid_t, state: Blocked) -> (bool, String) {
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
pub(crate) fn wait_until_blocked(pid: libc::pid_t, state: Blocked) {
    let deadline = Instant::now() + state.bound();
    while !observe(pid, state).0 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_blocked(pid, state);
}

/// The postcondition shared with the ken-cli copy.
pub(crate) fn assert_blocked(pid: libc::pid_t, state: Blocked) {
    let (holds, last) = observe(pid, state);
    assert!(
        holds,
        "pid {pid} not blocked in {state:?} within {:?}; last /proc syscall line: {last:?}",
        state.bound()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn syscall_lines_classify_by_named_state() {
        let sleep = format!(
            "{} 0x1 0x0 0x7ffd 0x0 0x0 0x0 0x7ffd 0x7f",
            libc::SYS_clock_nanosleep
        );
        let legacy = format!(
            "{} 0x7ffd 0x0 0x0 0x0 0x0 0x0 0x7ffd 0x7f",
            libc::SYS_nanosleep
        );
        let stdin = format!(
            "{} 0x0 0x7ffd 0x2000 0x0 0x0 0x0 0x7ffd 0x7f",
            libc::SYS_read
        );
        let other_fd = format!(
            "{} 0x3 0x7ffd 0x2000 0x0 0x0 0x0 0x7ffd 0x7f",
            libc::SYS_read
        );
        let loader = format!(
            "{} 0xffffff9c 0x7ffd 0x80000 0x0 0x0 0x0 0x7ffd 0x7f",
            libc::SYS_openat
        );
        assert!(line_matches(Blocked::Sleep, &sleep));
        assert!(line_matches(Blocked::Sleep, &legacy));
        assert!(line_matches(Blocked::ReadStdin, &stdin));
        for (state, line) in [
            (Blocked::Sleep, stdin.as_str()),
            (Blocked::ReadStdin, sleep.as_str()),
            (Blocked::ReadStdin, other_fd.as_str()),
            (Blocked::Sleep, loader.as_str()),
            (Blocked::ReadStdin, loader.as_str()),
            (Blocked::Sleep, "running"),
            (Blocked::Sleep, "-1 0x7ffd 0x7f"),
        ] {
            assert!(!line_matches(state, line), "{state:?} accepted {line:?}");
        }
    }

    /// Both states against one live target: the shell's `read` builtin with
    /// an open, empty stdin pipe. The builtin must not consume input past the
    /// line it returns, and a pipe cannot seek back, so it blocks in read(0)
    /// itself. A copying utility such as `cat` may block in splice(2)
    /// instead, depending on its version (a hosted runner showed syscall
    /// 275). ReadStdin holds after the wait; Sleep fails and its message
    /// names the pid and the expected state.
    #[test]
    fn postcondition_holds_for_the_named_state_and_fires_for_another() {
        let mut child = std::process::Command::new("sh")
            .args(["-c", "read -r line || exit 0"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let pid = child.id() as libc::pid_t;
        wait_until_blocked(pid, Blocked::ReadStdin);
        let wrong = std::panic::catch_unwind(|| assert_blocked(pid, Blocked::Sleep));
        drop(child.stdin.take());
        assert!(child.wait().unwrap().success());
        let message = wrong.expect_err("a stdin read satisfied Sleep");
        let message = message
            .downcast_ref::<String>()
            .expect("formatted assert message");
        assert!(
            message.contains(&format!("pid {pid} not blocked in Sleep")),
            "{message}"
        );
    }
}
