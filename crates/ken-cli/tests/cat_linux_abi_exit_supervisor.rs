//! Interpreter acceptance for the Linux supervisor (spec 38 §§1.11, 1.16).

#![cfg(target_os = "linux")]

use std::fs::{self, File};
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::symlink;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;
const WATCHDOG: Duration = Duration::from_secs(120);
const LAUNCH_RECORD: &str = "pids";

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn example() -> PathBuf {
    repository().join("examples/supervisor/supervisor.ken")
}

fn ken() -> Command {
    Command::new(env!("CARGO_BIN_EXE_ken"))
}

fn until<T>(mut observe: impl FnMut() -> Option<T>, context: impl FnOnce() -> String) -> T {
    let deadline = Instant::now() + WATCHDOG;
    loop {
        if let Some(result) = observe() {
            return result;
        }
        if Instant::now() >= deadline {
            panic!("test watchdog: {}", context());
        }
        thread::sleep(Duration::from_millis(25));
    }
}

struct Run {
    cli: Child,
    root: PathBuf,
    status: Option<ExitStatus>,
    children: Vec<RecordedChild>,
}

impl Run {
    fn launch(source: &Path, cwd: &Path, argv: &[&str]) -> Self {
        let mut cmd = ken();
        cmd.arg("run")
            .arg(source)
            .arg("--")
            .args(argv)
            .current_dir(cwd)
            .stdin(Stdio::null())
            .stdout(File::create(cwd.join("stdout")).unwrap())
            .stderr(File::create(cwd.join("stderr")).unwrap())
            .process_group(0);
        // SAFETY: the forked CLI alone gets an empty launch mask and default
        // INT/TERM dispositions. The closure makes only async-signal-safe calls.
        unsafe {
            cmd.pre_exec(|| {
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
            cli: cmd.spawn().expect("spawn ken run"),
            root: cwd.to_path_buf(),
            status: None,
            children: Vec::new(),
        }
    }

    fn stdout(&self) -> String {
        fs::read_to_string(self.root.join("stdout")).unwrap()
    }

    fn stderr(&self) -> String {
        fs::read_to_string(self.root.join("stderr")).unwrap()
    }

    fn wait(&mut self) -> ExitStatus {
        let dir = self.root.clone();
        self.status = Some(until(
            || self.cli.try_wait().unwrap(),
            || format!("ken run did not exit; {}", dir.display()),
        ));
        self.status.unwrap()
    }

    fn ready(&mut self, count: usize) {
        let dir = self.root.clone();
        let pids = until(
            || {
                if let Some(status) = self.cli.try_wait().unwrap() {
                    self.status = Some(status);
                    panic!("CLI exited before handshake: {status:?}; {}", self.stderr());
                }
                let log = match fs::read_to_string(dir.join(LAUNCH_RECORD)) {
                    Ok(log) => log,
                    Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
                    Err(error) => panic!("read launch records: {error}"),
                };
                let pids: Vec<i32> = log
                    .split_inclusive('\n')
                    .filter_map(|line| line.strip_suffix('\n'))
                    .map(|line| line.parse().expect("test child records one PID per line"))
                    .collect();
                assert!(pids.len() <= count, "unexpected extra child: {pids:?}");
                (pids.len() == count && self.stdout().lines().any(|line| line == "supervising"))
                    .then_some(pids)
            },
            || {
                format!(
                    "no ready line plus {count} child records; {}",
                    dir.display()
                )
            },
        );
        for pid in pids {
            assert!(!self.children.iter().any(|child| child.pid == pid));
            self.children.push(RecordedChild::open(pid));
        }
        assert!(self.children.iter().all(RecordedChild::running));
    }

    fn send(&self, signal: i32) {
        assert!(self.status.is_none());
        // SAFETY: send to this test's own, unreaped CLI PID, never its group.
        let rc = unsafe { libc::kill(self.cli.id() as i32, signal) };
        assert_eq!(rc, 0, "{}", io::Error::last_os_error());
    }

    fn records(&self) -> String {
        fs::read_to_string(self.root.join(LAUNCH_RECORD)).unwrap()
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        if self.status.is_none() {
            // SAFETY: launch created a new process group and the leader is
            // still unreaped. This is watchdog cleanup, not a tested delivery.
            unsafe { libc::kill(-(self.cli.id() as i32), libc::SIGKILL) };
            let _ = self.cli.wait();
        }
    }
}

struct RecordedChild {
    pid: i32,
    fd: OwnedFd,
}

impl RecordedChild {
    fn open(pid: i32) -> Self {
        assert!(pid > 1, "expected a test-owned child PID");
        // SAFETY: pid is from the controlled fixture; pidfd_open has no pointer
        // arguments. Subsequent observations and cleanup use this exact process.
        let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0u32) };
        assert!(fd >= 0, "pidfd_open({pid}): {}", io::Error::last_os_error());
        Self {
            pid,
            fd: unsafe { OwnedFd::from_raw_fd(fd as i32) },
        }
    }

    fn running(&self) -> bool {
        let mut item = libc::pollfd {
            fd: self.fd.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        loop {
            // SAFETY: one initialized pollfd backed by a live OwnedFd.
            let ready = unsafe { libc::poll(&mut item, 1, 0) };
            match ready {
                0 => return true,
                1 => return false,
                _ if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted => continue,
                _ => panic!("poll child {}: {}", self.pid, io::Error::last_os_error()),
            }
        }
    }

    fn reaped(&self) -> bool {
        let info =
            fs::read_to_string(format!("/proc/self/fdinfo/{}", self.fd.as_raw_fd())).unwrap();
        let pid: i32 = info
            .lines()
            .find_map(|line| line.strip_prefix("Pid:"))
            .expect("Linux pidfd fdinfo has a Pid field")
            .trim()
            .parse()
            .unwrap();
        pid == -1 // Exited alone is not enough: an unreaped zombie keeps its PID.
    }
}

impl Drop for RecordedChild {
    fn drop(&mut self) {
        // SAFETY: the pidfd cannot be reused for another process. Best-effort
        // cleanup handles the deliberate orphan(s) in the missing-claim twin.
        unsafe {
            libc::syscall(
                libc::SYS_pidfd_send_signal,
                self.fd.as_raw_fd(),
                libc::SIGKILL,
                std::ptr::null::<libc::siginfo_t>(),
                0u32,
            );
        }
    }
}

fn counted_child(policy: &[&str], exit: &str, expected: usize) {
    let root = tempfile::tempdir().unwrap();
    let mut argv = policy.to_vec();
    argv.extend([
        "/bin/sh",
        "counted-child",
        "-c",
        "printf '%s\\n' \"$0\" >> pids; exit \"$1\"",
        "plan-argv",
        exit,
    ]);
    let mut run = Run::launch(&example(), root.path(), &argv);
    assert_eq!(run.wait().code(), Some(0), "{}", run.stderr());
    let log = run.records();
    let records: Vec<&str> = log.lines().collect();
    assert_eq!(records, vec!["plan-argv"; expected]);
}

/// R1 durable invariant. MEASURED: replay the same failing command at two
/// restart bounds. CLAIMED: the cap counts restarts, not the first launch.
/// GAP: the checked law covers other plans and event traces.
#[test]
fn supervisor_restarts_only_up_to_the_planned_bound() {
    counted_child(&["restart", "2"], "3", 3);
    counted_child(&["restart", "1"], "3", 2);
}

/// R2 durable invariant. MEASURED: failed `never` and successful `restart`
/// each record only the initial child. CLAIMED: neither triggers a restart.
/// GAP: these commands sample normal OS exits; the policy also handles other events.
#[test]
fn supervisor_retires_never_restart_and_successful_children() {
    counted_child(&["never"], "3", 1);
    counted_child(&["restart", "3"], "0", 1);
}

fn shutdown(source: &Path, cwd: &Path, signal: i32, two_children: bool, claim: bool) {
    const SLEEPER: [&str; 4] = [
        "/bin/sh",
        "sleeper",
        "-c",
        "printf '%s\\n' \"$$\" >> pids; exec /bin/sleep 300",
    ];
    let mut argv = if two_children {
        vec!["never"]
    } else {
        vec!["restart", "3"]
    };
    argv.extend(SLEEPER);
    if two_children {
        argv.extend(["--", "restart", "5"]);
        argv.extend(SLEEPER);
    }
    let count = if two_children { 2 } else { 1 };
    let mut run = Run::launch(source, cwd, &argv);
    run.ready(count);
    run.send(signal);
    let status = run.wait();
    if claim {
        assert_eq!(status.code(), Some(0), "{status:?}; {}", run.stderr());
        assert!(
            run.children.iter().all(RecordedChild::reaped),
            "a recorded child was not reaped"
        );
    } else {
        assert_eq!(
            status.signal(),
            Some(signal),
            "{status:?}; {}",
            run.stderr()
        );
        assert!(
            run.children.iter().all(RecordedChild::running),
            "the twin did not leave both children running"
        );
    }
    assert_eq!(
        run.records().lines().count(),
        count,
        "no new launch after stop"
    );
}

/// R3 durable invariant. MEASURED: pid-directed TERM exits 0 with both
/// children reaped, but replacing only the claim gives signal death with two
/// living children. CLAIMED: the executor needs the claim to shut down here.
/// GAP: process-group delivery and children that ignore TERM are out of scope.
#[test]
fn supervisor_sigterm_reaps_both_children_unlike_missing_claim() {
    let root = tempfile::tempdir().unwrap();
    shutdown(&example(), root.path(), libc::SIGTERM, true, true);

    let twin = tempfile::tempdir().unwrap();
    symlink(repository().join("catalog"), twin.path().join("catalog")).unwrap();
    let variant = twin.path().join("supervisor.ken");
    let source = fs::read_to_string(example()).unwrap();
    let claim = "(Cons Signal Signal.Terminate (Cons Signal Signal.Interrupt (Nil Signal)))";
    assert_eq!(
        source.matches(claim).count(),
        1,
        "unique claim operand for the test mutation"
    );
    fs::write(
        &variant,
        source.replace(claim, "(Cons Signal Signal.User1 (Nil Signal))"),
    )
    .unwrap();
    shutdown(&variant, twin.path(), libc::SIGTERM, true, false);
}

/// R4 durable invariant. MEASURED: pid-directed INT exits 0 and reaps the
/// already-running child without another launch. CLAIMED: INT also requests
/// shutdown. GAP: this covers one pid-directed send, not group delivery.
#[test]
fn supervisor_sigint_reaps_the_child_without_restarting() {
    let root = tempfile::tempdir().unwrap();
    shutdown(&example(), root.path(), libc::SIGINT, false, true);
}

/// Durable invariant: malformed groups fail before any attempt to run a plan.
#[test]
fn supervisor_rejects_missing_argv0_and_a_trailing_separator() {
    for argv in [
        vec!["never", "/bin/true"],
        vec!["never", "/bin/true", "true", "--"],
    ] {
        let root = tempfile::tempdir().unwrap();
        let mut run = Run::launch(&example(), root.path(), &argv);
        assert_eq!(run.wait().code(), Some(2), "{argv:?}: {}", run.stderr());
    }
}

/// Transition sentinel for the closure-argument worker x continuation template
/// composition (Architect evt_3etsx6ed206zz, evt_2rgcz27b0dhm); retire it when
/// a closure-argument specialization's capturing-closure worker whose body is
/// template-only is lowered. MEASURED: the native build passes the
/// closure-argument owner validation and the static-worker member population
/// (RT-NATIVE-CLOSURE-ARGUMENT-SPECIALIZATION-LOWERING), then refuses with no
/// artifacts at the last planning boundary, before any unit body, because the
/// worker overrides of its closure-argument specializations name worker bodies
/// with a D5a continuation-template disposition. CLAIMED: those workers are
/// not executable, so no emission could call them. Behind this refusal the
/// build reaches the checked recursive template ledger (template 24 in body
/// 3237, one of the refused bodies), measured as this row's mutation witness.
/// GAP: no unit body is defined, so native lowering of the closure-argument
/// specializations is not exercised here; this pins the first refusal only,
/// not native parity.
// CASL m2/m4 debt: when this wall moves, the slice that moves it must run CASL
// m2 (helper forced Predeclared) and m4 (lexical index shift, applications > 0)
// on this row before landing.
#[test]
fn supervisor_native_build_refuses_a_closure_argument_worker_on_a_continuation_template() {
    let root = tempfile::tempdir().unwrap();
    let profile = root.path().join("profile.json");
    fs::write(&profile, PROFILE).unwrap();
    let out = tempfile::tempdir_in(root.path()).unwrap();
    let output = ken()
        .arg("native-build")
        .arg(example())
        .arg(out.path())
        .arg(profile)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    let first_error = stderr
        .lines()
        .find(|line| line.starts_with("error["))
        .unwrap_or_else(|| panic!("expected a native error, got {stderr:?}"));
    assert_eq!(
        first_error,
        concat!(
            "error[N0001]: ken native-build: ObjectEmission/checked_process_object: ",
            "unsupported runtime-IR lowering: ClosureArgument: ",
            "a capturing closure in decl:native-program::run_actions is specialized for a ",
            "closure argument, and its worker body is template-only: every continuation ",
            "specialization selecting it retargeted to a generated context; a closure-argument ",
            "worker does not compose with that yet"
        )
    );
    assert_eq!(fs::read_dir(out.path()).unwrap().count(), 0);
}
