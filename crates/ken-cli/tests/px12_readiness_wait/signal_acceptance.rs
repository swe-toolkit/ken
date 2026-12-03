//! Signal delivery tests use an explicit handshake. Interpreter sends go to
//! the CLI parent, and native sends go directly to the artifact.

use super::{PROFILE, fixture, native_build};
use std::io::{self, BufRead, BufReader, Read};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const SIGNAL: &str = "px12_signal_claim.ken";

#[derive(Clone, Copy, Debug)]
enum Lane {
    Interpreter,
    Native,
}

const LANES: [Lane; 2] = [Lane::Interpreter, Lane::Native];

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
        Self::start_lane(name, cwd, blocked, Lane::Interpreter, &[])
    }

    fn start_lane(
        name: &str,
        cwd: &Path,
        blocked: bool,
        lane: Lane,
        args: &[&str],
    ) -> (Self, thread::JoinHandle<String>) {
        let mut cmd = match lane {
            Lane::Interpreter => {
                let mut cmd = Command::new(env!("CARGO_BIN_EXE_ken"));
                cmd.arg("run").arg(fixture(name));
                if !args.is_empty() {
                    cmd.arg("--");
                }
                cmd
            }
            Lane::Native => {
                let profile = cwd.join("profile.json");
                std::fs::write(&profile, PROFILE).unwrap();
                let out = cwd.join("artifact");
                std::fs::create_dir(&out).unwrap();
                let output = native_build(name, &out, &profile);
                assert_eq!(
                    output.status.code(),
                    Some(0),
                    "{name}: {}",
                    String::from_utf8_lossy(&output.stderr)
                );
                let stdout = String::from_utf8(output.stdout).unwrap();
                let executable = Path::new(stdout.trim());
                assert!(executable.starts_with(&out) && executable.is_file());
                Command::new(executable)
            }
        };
        cmd.args(args)
            .current_dir(cwd)
            .env_remove("RUST_MIN_STACK")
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
        let mut child = Self(cmd.spawn().expect("launch signal fixture"));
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
        let ready = ready_rx
            .recv_timeout(Duration::from_secs(120))
            .expect("ready handshake");
        if ready.is_empty() {
            let status = child.await_exit(Duration::from_secs(5));
            panic!("{name} {lane:?}: exited before ready: {status:?}");
        }
        assert_eq!(ready, "ready\n", "{name} {lane:?}");
        (child, reader)
    }

    fn signal(&mut self, signal: libc::c_int) {
        assert!(
            self.0.try_wait().unwrap().is_none(),
            "process exited before delivery"
        );
        // SAFETY: this test spawned the still-unreaped process and calls
        // this only after observing the ready handshake.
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
                "process did not exit after handshake"
            );
            thread::sleep(Duration::from_millis(25));
        }
    }
}

/// Durable invariant: the readiness event and claimed signal agree in both
/// lanes, including the carried list in the body of a readiness-set bracket.
#[test]
fn signal_claim_parent_send_reports_readiness_and_drains_one_signal() {
    for lane in LANES {
        assert_readiness_and_take(lane);
    }
}

fn assert_readiness_and_take(lane: Lane) {
    let root = tempfile::tempdir().unwrap();
    // One argument selects the singleton USR1 list at runtime.
    let (mut cli, reader) = Run::start_lane(SIGNAL, root.path(), false, lane, &["usr1"]);
    let start = Instant::now();
    cli.signal(libc::SIGUSR1);
    let status = cli.await_exit(Duration::from_secs(40));
    let stdout = reader.join().unwrap();
    assert_eq!(
        status.code(),
        Some(0),
        "AC-1(a) {lane:?} status={status:?}, signal={:?}, stdout={stdout:?}",
        status.signal()
    );
    assert!(stdout.is_empty(), "{lane:?} unexpected output: {stdout:?}");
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
    for lane in LANES {
        assert_child_masks(lane);
    }
}

fn assert_child_masks(lane: Lane) {
    let root = tempfile::tempdir().unwrap();
    let (mut cli, reader) = Run::start_lane(
        "px12_signal_claim_child_mask.ken",
        root.path(),
        true,
        lane,
        &[],
    );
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

/// Durable invariant: a launch-masked signal sent to the artifact itself is
/// taken as that exact signal. This does not exercise CLI forwarding.
#[test]
fn native_signal_claim_takes_signal_blocked_at_launch() {
    let root = tempfile::tempdir().unwrap();
    let (mut artifact, reader) = Run::start_lane(
        "px12_signal_claim_launch_blocked.ken",
        root.path(),
        true,
        Lane::Native,
        &[],
    );
    artifact.signal(libc::SIGUSR2);
    let status = artifact.await_exit(Duration::from_secs(15));
    let rest = reader.join().unwrap();
    assert_eq!(status.code(), Some(0), "N-LB: {status:?}, stdout={rest:?}");
    assert_eq!(rest, "taken\n", "N-LB must take the pending USR2");
}

/// Durable invariant: launch-masked signals remain pending on the parent;
/// they are not forwarded even if the program claims the same signal.
#[test]
fn signal_claim_parent_does_not_forward_launch_blocked_signal() {
    let root = tempfile::tempdir().unwrap();
    let (mut cli, reader) = Run::start("px12_signal_claim_launch_blocked.ken", root.path(), true);
    cli.signal(libc::SIGUSR2);
    let status = cli.await_exit(Duration::from_secs(15));
    let rest = reader.join().unwrap();
    assert_eq!(
        status.code(),
        Some(0),
        "AC-2(d) status={status:?}, stdout={rest:?}"
    );
    assert!(
        rest.is_empty(),
        "the launch-blocked signal was forwarded: {rest:?}"
    );
}
