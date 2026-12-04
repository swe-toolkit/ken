//! NETWORK-SERVICE acceptance; spec 38 §§1.7, 1.10, 1.13 and 1.16.
#![cfg(target_os = "linux")]

use std::fs::{self, File};
use std::io;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};
use tempfile::TempDir;

// Watchdogs fail the row; a timeout is never an EOF, reset, or reply.
const START: Duration = Duration::from_secs(120);
const BUILD: Duration = Duration::from_secs(360);
const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

struct Run {
    cli: Child,
    root: TempDir,
    status: Option<ExitStatus>,
}

impl Run {
    fn spawn(root: TempDir, args: &[&Path]) -> Self {
        Self::spawn_program(root, Path::new(env!("CARGO_BIN_EXE_ken")), args)
    }

    fn spawn_program(root: TempDir, executable: &Path, args: &[&Path]) -> Self {
        let mut command = Command::new(executable);
        command
            .args(args)
            .current_dir(root.path())
            .env_remove("RUST_MIN_STACK")
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(File::create(root.path().join("stdout")).unwrap())
            .stderr(File::create(root.path().join("stderr")).unwrap());
        // SAFETY: Only the forked CLI's launch posture is changed, using
        // async-signal-safe calls before it execs. The test runner is untouched.
        unsafe {
            command.pre_exec(|| {
                for signal in [libc::SIGTERM, libc::SIGINT] {
                    if libc::signal(signal, libc::SIG_DFL) == libc::SIG_ERR {
                        return Err(io::Error::last_os_error());
                    }
                }
                let mut mask = std::mem::zeroed();
                if libc::sigemptyset(&mut mask) != 0
                    || libc::sigprocmask(libc::SIG_SETMASK, &mask, std::ptr::null_mut()) != 0
                {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        Self {
            cli: command.spawn().expect("spawn ken"),
            root,
            status: None,
        }
    }

    fn log(&self, file: &str) -> String {
        fs::read_to_string(self.root.path().join(file)).unwrap()
    }

    fn try_wait(&mut self) -> Option<ExitStatus> {
        if self.status.is_some() {
            return self.status;
        }
        // Observe the child without reaping it. Drop kills the process group
        // before reaping so the group leader's pid cannot be recycled first.
        // SAFETY: info is writable and the pid is our own child.
        let info = unsafe {
            let mut info: libc::siginfo_t = std::mem::zeroed();
            let rc = libc::waitid(
                libc::P_PID,
                self.cli.id(),
                &mut info,
                libc::WEXITED | libc::WNOHANG | libc::WNOWAIT,
            );
            if rc != 0 {
                let error = io::Error::last_os_error();
                if error.kind() == io::ErrorKind::Interrupted {
                    return None;
                }
                panic!("waitid for ken: {error}");
            }
            if info.si_pid() == 0 {
                return None;
            }
            (info.si_code, info.si_status())
        };
        let raw = match info {
            (libc::CLD_EXITED, code) => code << 8,
            (libc::CLD_KILLED, signal) => signal,
            (libc::CLD_DUMPED, signal) => signal | 0x80,
            (kind, _) => panic!("unexpected waitid status kind {kind}"),
        };
        self.status = Some(ExitStatus::from_raw(raw));
        self.status
    }

    fn wait(&mut self, limit: Duration) -> ExitStatus {
        let deadline = Instant::now() + limit;
        loop {
            if let Some(status) = self.try_wait() {
                return status;
            }
            assert!(
                Instant::now() < deadline,
                "service did not exit: {}",
                self.log("stderr")
            );
            thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        // SAFETY: The unreaped CLI was launched into its own process group.
        // Kill it before reaping the leader, in case a worker survived.
        unsafe { libc::kill(-(self.cli.id() as i32), libc::SIGKILL) };
        let _ = self.cli.wait();
    }
}

/// Durable parity. MEASURED: both lanes execute the recursive action runner
/// through its callback, print `action` and exit successfully. CLAIMED: this
/// call shape preserves its answer and effect when built natively.
/// GAP: the fixture omits the full example's policy and socket setup.
#[test]
fn native_hostio_answer_member_matches_interpreter() {
    let root = tempfile::tempdir_in("/tmp").unwrap();
    let artifacts = root.path().join("artifacts");
    fs::create_dir(&artifacts).unwrap();
    let profile = root.path().join("profile.json");
    fs::write(&profile, PROFILE).unwrap();
    let source =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/line_service_hostio_answer.ken");
    let mut run = Run::spawn(
        root,
        &[Path::new("native-build"), &source, &artifacts, &profile],
    );
    let status = run.wait(BUILD);
    let stderr = run.log("stderr");
    assert_eq!(status.code(), Some(0), "{stderr}");
    let path = PathBuf::from(run.log("stdout").trim());
    assert!(path.starts_with(&artifacts) && path.is_file(), "{path:?}");
    let mut interpreted = Run::spawn(
        tempfile::tempdir_in("/tmp").unwrap(),
        &[Path::new("run"), &source, Path::new("--"), Path::new("abc")],
    );
    let mut native = Run::spawn_program(
        tempfile::tempdir_in("/tmp").unwrap(),
        &path,
        &[Path::new("abc")],
    );
    assert_eq!(interpreted.wait(START).code(), Some(0), "{}", interpreted.log("stderr"));
    assert_eq!(native.wait(START).code(), Some(0), "{}", native.log("stderr"));
    assert_eq!(interpreted.log("stdout"), "action\n");
    assert_eq!(native.log("stdout"), interpreted.log("stdout"));
    assert_eq!(native.log("stderr"), interpreted.log("stderr"));
}
