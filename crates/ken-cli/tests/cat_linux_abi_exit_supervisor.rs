//! Acceptance for the Linux supervisor (spec 38 §§1.11, 1.16): each behaviour
//! in the interpreter, and the native build beside it.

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

#[path = "support/native_frames.rs"]
mod native_frames;
#[path = "support/waiting_service.rs"]
mod waiting_service;
use ken_runtime::boundary_resource_profile::{
    BoundaryRegionLimitsV1, BoundaryResourceProfileV3, InvocationCallLimitsV3,
    RuntimeResourceLimitsV2,
};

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

/// The native process's stack, set on that process so that neither the
/// caller's `ulimit -s` nor `RUST_MIN_STACK` decides a row.
///
/// Linux's default soft limit. The largest workload here is `MANY_LAUNCHES`
/// launches, which need about 0.6 MiB; two children ended by TERM need 128
/// KiB. Each further launch adds about 20 KiB, because `run_actions` recurses
/// inside the child's bracket.
const NATIVE_STACK_BYTES: libc::rlim_t = 8 * 1024 * 1024;

/// RT-NATIVE-UNIT-FRAME-SIZE AC-1: the stack one child without a restart runs
/// on. It needs less than 0.1 MiB. It needed 8.7 MiB while each copy of `run_actions`
/// emitted a dispatch arm for every label of its sibling copies, and 1.2 MiB
/// while each use of a scratch slot had its own place in the frame.
const ONE_CHILD_STACK_BYTES: libc::rlim_t = 4 * 1024 * 1024;

/// More launches than `NATIVE_STACK_BYTES` held while each use of a scratch
/// slot had its own place in the frame. It held 17 or 18.
const MANY_LAUNCHES: usize = 26;

/// What runs the supervisor.
#[derive(Clone, Copy)]
enum Executor<'a> {
    /// `ken run` on this source.
    Interpreter(&'a Path),
    /// An executable `ken native-build` made, on this stack.
    Native(&'a Path, libc::rlim_t),
}

struct Run {
    cli: Child,
    root: PathBuf,
    status: Option<ExitStatus>,
    children: Vec<RecordedChild>,
}

impl Run {
    fn launch(executor: Executor<'_>, cwd: &Path, argv: &[&str]) -> Self {
        let mut cmd = match executor {
            Executor::Interpreter(source) => {
                let mut cmd = ken();
                cmd.arg("run").arg(source).arg("--");
                cmd
            }
            Executor::Native(executable, _) => {
                let mut cmd = Command::new(executable);
                cmd.env_remove("RUST_MIN_STACK");
                cmd
            }
        };
        let native_stack = match executor {
            Executor::Interpreter(_) => None,
            Executor::Native(_, bytes) => Some(bytes),
        };
        cmd.args(argv)
            .current_dir(cwd)
            .stdin(Stdio::null())
            .stdout(File::create(cwd.join("stdout")).unwrap())
            .stderr(File::create(cwd.join("stderr")).unwrap())
            .process_group(0);
        // SAFETY: the forked process alone gets an empty launch mask, default
        // INT/TERM dispositions and, when native, the stated stack. The closure
        // makes only async-signal-safe calls.
        unsafe {
            cmd.pre_exec(move || {
                if let Some(bytes) = native_stack {
                    let mut stack = std::mem::zeroed::<libc::rlimit>();
                    if libc::getrlimit(libc::RLIMIT_STACK, &mut stack) != 0 {
                        return Err(io::Error::last_os_error());
                    }
                    stack.rlim_cur = bytes;
                    if libc::setrlimit(libc::RLIMIT_STACK, &stack) != 0 {
                        return Err(io::Error::last_os_error());
                    }
                }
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
            cli: cmd.spawn().expect("spawn the supervisor"),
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
            || format!("the supervisor did not exit; {}", dir.display()),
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

    /// What a finished run showed. Recorded PIDs differ between runs, so only
    /// how many children were launched is kept.
    fn transcript(&self) -> Transcript {
        let status = self.status.expect("the run finished");
        Transcript {
            code: status.code(),
            signal: status.signal(),
            stdout: self.stdout(),
            stderr: self.stderr(),
            launches: fs::read_to_string(self.root.join(LAUNCH_RECORD))
                .map_or(0, |records| records.lines().count()),
        }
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

#[derive(Debug, PartialEq, Eq)]
struct Transcript {
    code: Option<i32>,
    signal: Option<i32>,
    stdout: String,
    stderr: String,
    launches: usize,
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

fn counted_child(
    executor: Executor<'_>,
    policy: &[&str],
    exit: &str,
    expected: usize,
) -> Transcript {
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
    let mut run = Run::launch(executor, root.path(), &argv);
    let status = run.wait();
    assert_eq!(status.code(), Some(0), "{status:?}; {}", run.stderr());
    let log = run.records();
    let records: Vec<&str> = log.lines().collect();
    assert_eq!(records, vec!["plan-argv"; expected]);
    run.transcript()
}

fn refused(executor: Executor<'_>, argv: &[&str]) -> Transcript {
    let root = tempfile::tempdir().unwrap();
    let mut run = Run::launch(executor, root.path(), argv);
    assert_eq!(run.wait().code(), Some(2), "{argv:?}: {}", run.stderr());
    run.transcript()
}

/// The two malformed groups: a command without its argv0, and a separator
/// with no group after it.
const MALFORMED: [&[&str]; 2] = [
    &["never", "/bin/true"],
    &["never", "/bin/true", "true", "--"],
];

/// R1 durable invariant. MEASURED: replay the same failing command at two
/// restart bounds. CLAIMED: the cap counts restarts, not the first launch.
/// GAP: the checked law covers other plans and event traces.
#[test]
fn supervisor_restarts_only_up_to_the_planned_bound() {
    let source = example();
    counted_child(Executor::Interpreter(&source), &["restart", "2"], "3", 3);
    counted_child(Executor::Interpreter(&source), &["restart", "1"], "3", 2);
}

/// R2 durable invariant. MEASURED: failed `never` and successful `restart`
/// each record only the initial child. CLAIMED: neither triggers a restart.
/// GAP: these commands sample normal OS exits; the policy also handles other events.
#[test]
fn supervisor_retires_never_restart_and_successful_children() {
    let source = example();
    counted_child(Executor::Interpreter(&source), &["never"], "3", 1);
    counted_child(Executor::Interpreter(&source), &["restart", "3"], "0", 1);
}

fn shutdown(executor: Executor<'_>, signal: i32, two_children: bool, claim: bool) -> Transcript {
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
    let root = tempfile::tempdir().unwrap();
    let mut run = Run::launch(executor, root.path(), &argv);
    run.ready(count);
    if let Executor::Native(..) = executor {
        // Condition 1 of program section 6: while its children run, the
        // supervisor waits, in one thread and without running.
        waiting_service::assert_waits_for_an_event(run.cli.id());
    }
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
    run.transcript()
}

/// The example with only its signal claim replaced, in `twin`, beside a link
/// to the catalog it imports.
fn without_the_claim(twin: &Path) -> PathBuf {
    symlink(repository().join("catalog"), twin.join("catalog")).unwrap();
    let variant = twin.join("supervisor.ken");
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
    variant
}

/// R3 durable invariant. MEASURED: pid-directed TERM exits 0 with both
/// children reaped, but replacing only the claim gives signal death with two
/// living children. CLAIMED: the executor needs the claim to shut down here.
/// GAP: process-group delivery and children that ignore TERM are out of scope.
#[test]
fn supervisor_sigterm_reaps_both_children_unlike_missing_claim() {
    shutdown(Executor::Interpreter(&example()), libc::SIGTERM, true, true);

    let twin = tempfile::tempdir().unwrap();
    let variant = without_the_claim(twin.path());
    shutdown(Executor::Interpreter(&variant), libc::SIGTERM, true, false);
}

/// R4 durable invariant. MEASURED: pid-directed INT exits 0 and reaps the
/// already-running child without another launch. CLAIMED: INT also requests
/// shutdown. GAP: this covers one pid-directed send, not group delivery.
#[test]
fn supervisor_sigint_reaps_the_child_without_restarting() {
    shutdown(Executor::Interpreter(&example()), libc::SIGINT, false, true);
}

/// Durable invariant: malformed groups fail before any attempt to run a plan.
#[test]
fn supervisor_rejects_missing_argv0_and_a_trailing_separator() {
    let source = example();
    for argv in MALFORMED {
        refused(Executor::Interpreter(&source), argv);
    }
}

/// Build `source` natively into `directory` and return the executable.
fn native_build(source: &Path, directory: &Path) -> PathBuf {
    let started = Instant::now();
    let output = ken()
        .arg("native-build")
        .arg(source)
        .arg(directory.join("artifact"))
        .arg(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/rt_native_result_join_phase/profile.json"),
        )
        .stdin(Stdio::null())
        .output()
        .expect("run ken native-build");
    eprintln!("supervisor: native-build took {:?}", started.elapsed());
    assert!(
        output.status.success(),
        "native build: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    directory.join("artifact/ken-starter")
}

/// As `native_build`, in this process, to read what lowering leaves on the
/// stack. The profile is the one `native_build` names.
fn native_build_with_bounded_frames(source: &Path, directory: &Path) -> PathBuf {
    let started = Instant::now();
    let text = fs::read_to_string(source).unwrap();
    let artifact = directory.join("artifact");
    fs::create_dir(&artifact).unwrap();
    let region = BoundaryRegionLimitsV1 {
        nodes: 65536,
        words: 262144,
        data_bytes: 1048576,
        native_int_limbs: 65536,
    };
    let profile = BoundaryResourceProfileV3 {
        runtime: RuntimeResourceLimitsV2 {
            invocation_epochs: u64::MAX,
        },
        call_events: InvocationCallLimitsV3 {
            event_generations: u64::MAX,
            live_pending_slots: 256,
        },
        invocation: region,
        persistent: region,
    };
    let build = move || {
        ken_cli::build_native_program_with_roots(
            &text,
            ken_cli::SourceFormat::Ken,
            &[repository().join("catalog/packages")],
            "native-program",
            &artifact,
            profile,
        )
        .map(|built| built.artifact.executable_path)
        .unwrap_or_else(|error| panic!("supervisor: the native build refused: {error}"))
    };
    // The CLI runs native-build on its 256 MiB elaboration worker; this calls
    // the library directly, so it supplies the same stack.
    let ((executable, cycles), frames) = thread::Builder::new()
        .stack_size(256 * 1024 * 1024)
        .spawn(move || {
            ken_runtime::with_frame_slot_observations(|| {
                ken_runtime::with_tail_call_cycle_observations(build)
            })
        })
        .unwrap()
        .join()
        .unwrap();
    eprintln!("supervisor: native-build took {:?}", started.elapsed());
    native_frames::assert_no_call_kept_on_a_cycle("supervisor", &cycles);
    native_frames::assert_frames_are_bounded("supervisor", &frames);
    executable
}

#[track_caller]
fn assert_native_matches_interpreter(
    case: &str,
    source: &Path,
    executable: &Path,
    stack: libc::rlim_t,
    scenario: impl Fn(Executor<'_>) -> Transcript,
) {
    let interpreted = scenario(Executor::Interpreter(source));
    let native = scenario(Executor::Native(executable, stack));
    assert_eq!(native, interpreted, "{case}: native, then interpreted");
}

/// Durable invariant. MEASURED: for one native build of the example, the exit,
/// stdout, stderr and number of launches of every scenario the rows above run,
/// and of a run of `MANY_LAUNCHES`, beside the same scenario under `ken run`;
/// and, in both, that TERM and INT leave no child unreaped. The build itself
/// keeps no call between the members of a cycle of tail calls and defines no
/// large frame (`native_frames`).
/// CLAIMED: the supervisor builds natively and matches the interpreter on these
/// workloads, on the default stack, and with one child and no restart on half
/// of it. GAP: a run with more launches than the stack or the profile's words
/// hold is not claimed (`NATIVE_STACK_BYTES`), and effect traces are not
/// compared.
#[test]
fn supervisor_native_build_matches_the_interpreter() {
    let root = tempfile::tempdir().unwrap();
    let source = example();
    let executable = native_build_with_bounded_frames(&source, root.path());
    let matches = |case: &str, scenario: &dyn Fn(Executor<'_>) -> Transcript| {
        assert_native_matches_interpreter(case, &source, &executable, NATIVE_STACK_BYTES, scenario);
    };
    let one_child = |on: Executor<'_>| counted_child(on, &["never"], "3", 1);
    assert_native_matches_interpreter(
        "one child on a small stack",
        &source,
        &executable,
        ONE_CHILD_STACK_BYTES,
        one_child,
    );
    for (policy, exit, launches) in [
        (&["restart", "2"][..], "3", 3),
        (&["restart", "1"], "3", 2),
        (&["never"], "3", 1),
        (&["restart", "3"], "0", 1),
    ] {
        matches(&format!("{policy:?}, exit {exit}"), &|on| {
            counted_child(on, policy, exit, launches)
        });
    }
    matches("many launches", &|on| {
        let restarts = (MANY_LAUNCHES - 1).to_string();
        counted_child(on, &["restart", &restarts], "3", MANY_LAUNCHES)
    });
    matches("TERM", &|on| shutdown(on, libc::SIGTERM, true, true));
    matches("INT", &|on| shutdown(on, libc::SIGINT, false, true));
    for argv in MALFORMED {
        matches(&format!("{argv:?}"), &|on| refused(on, argv));
    }
}

/// Durable invariant: the native half of R3's twin. MEASURED: with only the
/// claim replaced, TERM kills the native supervisor and leaves both children
/// running, as it does under `ken run`. CLAIMED: the native shutdown above is
/// the claim's doing. GAP: as R3's.
#[test]
fn supervisor_native_twin_without_the_claim_dies_by_the_signal() {
    let twin = tempfile::tempdir().unwrap();
    let variant = without_the_claim(twin.path());
    let executable = native_build(&variant, twin.path());
    assert_native_matches_interpreter(
        "no claim",
        &variant,
        &executable,
        NATIVE_STACK_BYTES,
        |on| shutdown(on, libc::SIGTERM, true, false),
    );
}
