//! spec 38 §1.10: delayed forwarding, claim delivery count, and lifeline.
#![cfg(target_os = "linux")]

use std::fs;
use std::io::{self, BufRead, BufReader};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::MetadataExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

const FENCE_WINDOW: Duration = Duration::from_secs(5);
const ROW_TIMEOUT: Duration = Duration::from_secs(60);
const READY_TIMEOUT: Duration = Duration::from_secs(120);
const POLL_INTERVAL: Duration = Duration::from_millis(10);

struct Run {
    parent: Child,
    lines: Receiver<String>,
    worker: Option<i32>,
    collected: bool,
}

impl Run {
    fn launch(counting: bool) -> Self {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
        let source = manifest.join("tests/fixtures/signal_group_late_copy.ken");
        let mut cmd = Command::new(PathBuf::from(env!("CARGO_BIN_EXE_ken")));
        cmd.current_dir(manifest.join("../.."))
            .arg("run")
            .arg(source)
            .process_group(0)
            .env_remove("KEN_CLI_WORKER_CHILD_FAULT_FD")
            .stdin(Stdio::null())
            .stdout(Stdio::piped());
        if counting {
            cmd.args(["--", "count"]);
        }
        // SAFETY: pre_exec uses only stack initialization and signal syscalls.
        unsafe {
            cmd.pre_exec(|| {
                let mut mask = std::mem::zeroed();
                if libc::sigemptyset(&mut mask) != 0
                    || libc::sigprocmask(libc::SIG_SETMASK, &mask, std::ptr::null_mut()) != 0
                    || libc::signal(libc::SIGUSR1, libc::SIG_DFL) == libc::SIG_ERR
                {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let mut parent = cmd.spawn().expect("launch isolated ken run job");
        let stdout = parent.stdout.take().unwrap();
        let (tx, lines) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                if tx.send(line.expect("read fixture stdout")).is_err() {
                    break;
                }
            }
        });
        let mut run = Self {
            parent,
            lines,
            worker: None,
            collected: false,
        };
        run.expect_line("ready", READY_TIMEOUT);
        let pid = run.pid();
        let children = fs::read_to_string(format!("/proc/{pid}/task/{pid}/children")).unwrap();
        let children: Vec<_> = children.split_whitespace().collect();
        assert_eq!(
            children.len(),
            1,
            "ready fixture has one worker: {children:?}"
        );
        let worker = children[0].parse::<i32>().unwrap();
        run.worker = Some(worker);
        // SAFETY: getpgid names the live parent and its ready worker.
        assert_eq!(unsafe { libc::getpgid(pid) }, pid);
        assert_eq!(
            unsafe { libc::getpgid(worker) },
            pid,
            "worker stays in the parent's group"
        );
        run
    }

    fn pid(&self) -> i32 {
        self.parent.id() as i32
    }
    fn worker(&self) -> i32 {
        self.worker.unwrap()
    }

    fn stop_parent(&self) {
        let pid = self.pid();
        send(pid, libc::SIGSTOP);
        let deadline = Instant::now() + FENCE_WINDOW;
        loop {
            let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
            let state = stat.rsplit_once(") ").unwrap().1.split_whitespace().next();
            if state == Some("T") {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "parent {pid} did not enter stopped state"
            );
            thread::sleep(POLL_INTERVAL);
        }
    }

    fn expect_line(&self, expected: &str, timeout: Duration) {
        assert_eq!(self.lines.recv_timeout(timeout).as_deref(), Ok(expected));
    }

    fn handled_while_stopped(&self) -> bool {
        match self.lines.recv_timeout(FENCE_WINDOW) {
            Err(RecvTimeoutError::Timeout) => false,
            Ok(line) => {
                assert_eq!(line, "handled");
                true
            }
            Err(other) => panic!("fixture stdout ended while parent was stopped: {other}"),
        }
    }

    fn reap(&mut self, expected: Expected) {
        let deadline = Instant::now() + ROW_TIMEOUT;
        loop {
            if let Some(status) = self.parent.try_wait().unwrap() {
                expected.check(status);
                self.collected = true;
                return;
            }
            assert!(Instant::now() < deadline, "ken job did not exit");
            thread::sleep(POLL_INTERVAL);
        }
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        if !self.collected {
            // SAFETY: this is the isolated process group created by launch.
            unsafe { libc::kill(-self.pid(), libc::SIGKILL) };
            let _ = self.parent.wait();
        }
    }
}

#[derive(Clone, Copy)]
enum Expected {
    Success,
    Signaled(i32),
}

impl Expected {
    fn check(self, status: ExitStatus) {
        match self {
            Self::Success => assert_eq!(status.code(), Some(0), "expected exit 0: {status:?}"),
            Self::Signaled(raw) => assert_eq!(
                status.signal(),
                Some(raw),
                "expected signal {raw}: {status:?}"
            ),
        }
    }
}

fn send(pid_or_group: i32, signal: i32) {
    // SAFETY: each caller supplies a live fixture PID or its isolated PGID.
    assert_eq!(
        unsafe { libc::kill(pid_or_group, signal) },
        0,
        "signal {signal} to {pid_or_group}: {}",
        io::Error::last_os_error()
    );
}

#[derive(Clone, Copy)]
enum Delivery {
    Group,
    Worker,
    ParentThenWorker,
}

fn once(delivery: Delivery) {
    let mut run = Run::launch(false);
    run.stop_parent();
    match delivery {
        Delivery::Group => send(-run.pid(), libc::SIGUSR1),
        Delivery::Worker => send(run.worker(), libc::SIGUSR1),
        Delivery::ParentThenWorker => {
            send(run.pid(), libc::SIGUSR1);
            send(run.worker(), libc::SIGUSR1);
        }
    }
    run.expect_line("taken", ROW_TIMEOUT);
    let early = run.handled_while_stopped();
    println!("handled while parent stopped: {early}");
    // The window is diagnostic; the verdict does not depend on elapsed time.
    send(run.pid(), libc::SIGCONT);
    if !early {
        run.expect_line("handled", ROW_TIMEOUT);
    }
    run.reap(Expected::Success);
}

/// Durable invariant: a group send taken before release does not terminate
/// this worker late. This row does not isolate discard vs pre-begin drain.
#[test]
fn group_copy_does_not_outlive_release() {
    once(Delivery::Group);
}

/// Durable invariant: the same pause/continue leaves a worker-only send alone.
#[test]
fn worker_pid_only_delivery_is_unchanged() {
    once(Delivery::Worker);
}

/// Durable invariant: a late parent-only forward is covered by the same fence.
#[test]
fn pending_parent_pid_copy_does_not_outlive_release() {
    once(Delivery::ParentThenWorker);
}

/// Durable invariant: the worker's live fence and ack pipe ends are marked
/// close-on-exec. This observes the worker, not an embedded interpreter.
#[test]
fn worker_release_pipe_ends_are_close_on_exec() {
    let mut run = Run::launch(false);
    let proc = PathBuf::from(format!("/proc/{}", run.worker()));
    let environ = fs::read(proc.join("environ")).expect("read worker exec environment");
    let marker = environ
        .split(|&b| b == 0)
        .find_map(|entry| entry.strip_prefix(b"KEN_CLI_WORKER_CHILD_FAULT_FD="))
        .expect("live worker must have a launch marker");
    let fields: Vec<_> = std::str::from_utf8(marker).unwrap().split(':').collect();
    assert_eq!(fields[1].parse::<i32>().unwrap(), run.pid());
    // Resolve the two new pipe ends by their launch identities, not fixed fd
    // numbers. Check that each still refers to that pipe before reading flags.
    for (name, start) in [("fence", 7), ("ack", 10)] {
        let fd = fields[start];
        let device = fields[start + 1].parse::<u64>().unwrap();
        let inode = fields[start + 2].parse::<u64>().unwrap();
        let meta = fs::metadata(proc.join("fd").join(fd)).expect("worker pipe is live");
        assert_eq!((meta.dev(), meta.ino()), (device, inode), "{name} identity");
        let info = fs::read_to_string(proc.join("fdinfo").join(fd)).expect("read worker fdinfo");
        let flags = info
            .lines()
            .find_map(|line| line.strip_prefix("flags:"))
            .expect("Linux fdinfo must report flags");
        let flags = i32::from_str_radix(flags.trim(), 8).expect("octal fdinfo flags");
        assert_ne!(
            flags & libc::O_CLOEXEC,
            0,
            "worker {name} fd {fd} must be CLOEXEC (flags {flags:#o})"
        );
    }
    send(run.worker(), libc::SIGUSR1);
    run.expect_line("taken", ROW_TIMEOUT);
    run.expect_line("handled", ROW_TIMEOUT);
    run.reap(Expected::Success);
}

/// Durable invariant: lifeline still owns parent death, even during a release.
/// SIGKILL's status is the parent's; the worker pidfd observes worker exit.
#[test]
fn stopped_parent_death_still_ends_worker_during_release() {
    let mut run = Run::launch(false);
    // SAFETY: pidfd_open holds a reference to the ready worker's identity.
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, run.worker(), 0u32) };
    assert!(fd >= 0, "pidfd_open: {}", io::Error::last_os_error());
    let worker = unsafe { OwnedFd::from_raw_fd(fd as i32) };
    run.stop_parent();
    send(-run.pid(), libc::SIGUSR1);
    run.expect_line("taken", ROW_TIMEOUT);
    let early = run.handled_while_stopped();
    println!("handled before parent death: {early}");
    send(run.pid(), libc::SIGKILL);
    let mut descriptor = libc::pollfd {
        fd: worker.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    let killed_at = Instant::now();
    // SAFETY: poll writes to one initialized descriptor record.
    let status = unsafe { libc::poll(&mut descriptor, 1, 5_000) };
    assert_eq!(status, 1, "worker still live after parent death");
    assert_ne!(
        descriptor.revents & libc::POLLIN,
        0,
        "worker pidfd not readable"
    );
    println!(
        "worker exited {:.3}s after parent death",
        killed_at.elapsed().as_secs_f64()
    );
    run.reap(Expected::Signaled(libc::SIGKILL));
}

/// Durable invariant: exactly two deliveries if the direct copy was taken
/// before the forward. The stop forces that ordering, not a benchmark delay.
#[test]
fn in_claim_group_copy_counts_two_when_direct_take_precedes_forward() {
    let mut run = Run::launch(true);
    run.stop_parent();
    send(-run.pid(), libc::SIGUSR1);
    run.expect_line("take", ROW_TIMEOUT);
    send(run.pid(), libc::SIGCONT);
    run.expect_line("take", ROW_TIMEOUT);
    run.expect_line("expired", ROW_TIMEOUT);
    run.reap(Expected::Success);
    assert_eq!(
        run.lines.recv_timeout(FENCE_WINDOW),
        Err(RecvTimeoutError::Disconnected)
    );
}

/// Informational R6; delivery count under natural scheduling is not a gate.
#[test]
fn natural_group_delivery_observation() {
    for _ in 0..3 {
        let mut run = Run::launch(true);
        send(-run.pid(), libc::SIGUSR1);
        let mut takes = 0;
        loop {
            match run.lines.recv_timeout(ROW_TIMEOUT).unwrap().as_str() {
                "take" => takes += 1,
                "empty" => {}
                "expired" => break,
                other => panic!("unexpected fixture output: {other}"),
            }
        }
        println!("natural group delivery: {takes} takes");
        run.reap(Expected::Success);
    }
}
