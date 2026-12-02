//! Signal delivery tests use only the CLI parent pid and an explicit handshake.

use super::fixture;
use std::io::{self, BufRead, BufReader, Read};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const SIGNAL: &str = "px12_signal_claim.ken";

struct Run(Child);

impl Drop for Run {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = self.0.kill(); // The existing lifeline stops its worker.
            let _ = self.0.wait();
        }
    }
}

impl Run {
    fn start(name: &str, cwd: &Path, blocked: bool) -> (Self, thread::JoinHandle<String>) {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_ken"));
        cmd.arg("run")
            .arg(fixture(name))
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        // SAFETY: use only signal syscalls and stack initialization in pre_exec.
        unsafe {
            cmd.pre_exec(move || {
                for sig in [libc::SIGUSR1, libc::SIGUSR2, libc::SIGTERM] {
                    if libc::signal(sig, libc::SIG_DFL) == libc::SIG_ERR {
                        return Err(io::Error::last_os_error());
                    }
                }
                let mut mask = std::mem::zeroed();
                if libc::sigemptyset(&mut mask) != 0
                    || (blocked && libc::sigaddset(&mut mask, libc::SIGUSR2) != 0)
                    || libc::sigprocmask(libc::SIG_SETMASK, &mask, std::ptr::null_mut()) != 0
                {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let mut child = Self(cmd.spawn().expect("launch ken run"));
        let stdout = child.0.stdout.take().unwrap();
        let (ready_tx, ready_rx) = std::sync::mpsc::sync_channel(1);
        let reader = thread::spawn(move || {
            let mut stdout = BufReader::new(stdout);
            let mut line = String::new();
            stdout.read_line(&mut line).unwrap();
            if ready_tx.send(line).is_err() {
                return String::new();
            }
            let mut rest = String::new();
            stdout.read_to_string(&mut rest).unwrap();
            rest
        });
        assert_eq!(
            ready_rx
                .recv_timeout(Duration::from_secs(120))
                .expect("ready handshake"),
            "ready\n",
            "{name}"
        );
        (child, reader)
    }

    fn signal(&mut self, signal: libc::c_int) {
        assert!(
            self.0.try_wait().unwrap().is_none(),
            "parent exited before delivery"
        );
        // SAFETY: this test spawned the still-unreaped CLI parent, and only
        // calls this after observing the ready handshake from its worker.
        assert_eq!(
            unsafe { libc::kill(self.0.id() as libc::pid_t, signal) },
            0,
            "{}",
            io::Error::last_os_error()
        );
    }

    fn await_exit(&mut self, timeout: Duration) -> ExitStatus {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(status) = self.0.try_wait().unwrap() {
                return status;
            }
            assert!(
                Instant::now() < deadline,
                "CLI parent did not exit after handshake"
            );
            thread::sleep(Duration::from_millis(25));
        }
    }
}

/// Durable invariant: the caller's pid, not the worker's, receives the send.
#[test]
fn signal_claim_parent_send_reports_readiness_and_drains_one_signal() {
    let root = tempfile::tempdir().unwrap();
    let (mut cli, reader) = Run::start(SIGNAL, root.path(), false);
    let start = Instant::now();
    cli.signal(libc::SIGUSR1);
    let status = cli.await_exit(Duration::from_secs(40));
    let stdout = reader.join().unwrap();
    assert_eq!(
        status.code(),
        Some(0),
        "AC-1(a) status={status:?}, signal={:?}, stdout={stdout:?}",
        status.signal()
    );
    assert!(
        start.elapsed() < Duration::from_secs(29),
        "readiness must precede the 30 s expiry"
    );
}

/// Durable invariant: an unread claim does not wake a different member, and
/// normal bracket release can discard the pending request without delivery.
#[test]
fn signal_claim_unregistered_expires_then_discards_unread_signal() {
    let root = tempfile::tempdir().unwrap();
    let (mut cli, reader) = Run::start("px12_signal_claim_unregistered.ken", root.path(), false);
    cli.signal(libc::SIGUSR1);
    let status = cli.await_exit(Duration::from_secs(15));
    assert_eq!(
        status.code(),
        Some(0),
        "AC-1(b) status={status:?}, signal={:?}, stdout={:?}",
        status.signal(),
        reader.join().unwrap()
    );
}

fn sampled_mask(path: &Path) -> u64 {
    let record = std::fs::read_to_string(path).unwrap();
    let (key, value) = record.trim().split_once(':').unwrap();
    assert_eq!(key, "SigBlk");
    u64::from_str_radix(value.trim(), 16).unwrap()
}

/// Normative compatibility vector: child masks preserve inherited USR2,
/// remove claim-added bits, and USR1 after release takes its default action.
#[test]
fn signal_claim_children_keep_only_launcher_mask_and_release_restores_default() {
    let root = tempfile::tempdir().unwrap();
    let (mut cli, reader) = Run::start("px12_signal_claim_child_mask.ken", root.path(), true);
    let during = sampled_mask(&root.path().join("during.txt"));
    let after = sampled_mask(&root.path().join("after.txt"));
    let expected = 1u64 << (libc::SIGUSR2 - 1);
    cli.signal(libc::SIGUSR1);
    if after & (1u64 << (libc::SIGUSR1 - 1)) != 0 {
        // A leaked mask blocks the signal. Finish the stdin read so this
        // diagnostic observes the wrong exit, not a hanging child.
        drop(cli.0.stdin.take());
    }
    let status = cli.await_exit(Duration::from_secs(15));
    let stdout = reader.join().unwrap();
    assert_eq!(
        during, expected,
        "AC-2(c) during mask; after={after:#x}, status={status:?}, stdout={stdout:?}"
    );
    assert_eq!(
        after, expected,
        "AC-2(c) after mask; during={during:#x}, status={status:?}, stdout={stdout:?}"
    );
    assert_eq!(
        status.signal(),
        Some(libc::SIGUSR1),
        "AC-2(c) status={status:?}"
    );
}

/// Durable invariant: launch-masked signals remain pending on the parent;
/// they are not forwarded even if the program claims the same signal.
#[test]
fn signal_claim_parent_does_not_forward_launch_blocked_signal() {
    let root = tempfile::tempdir().unwrap();
    let (mut cli, reader) = Run::start("px12_signal_claim_launch_blocked.ken", root.path(), true);
    cli.signal(libc::SIGUSR2);
    let status = cli.await_exit(Duration::from_secs(15));
    assert_eq!(
        status.code(),
        Some(0),
        "AC-2(d) status={status:?}, stdout={:?}",
        reader.join().unwrap()
    );
}
