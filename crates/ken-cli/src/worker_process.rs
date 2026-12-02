//! The process boundary around the CLI's elaboration worker (AC-2, option 1).
//!
//! The parent re-executes this binary with the same arguments and inherited
//! stdio, and waits. The child runs the unchanged 256-MiB worker path. A
//! native-stack overflow on any child thread is classified by the Rust
//! runtime's own guard-page handler, which prints its message and aborts; it
//! is never reimplemented here. The child only records, on a side channel,
//! that a SIGSEGV/SIGBUS reached that handler. The parent reports the coded
//! refusal exactly when the child died of SIGABRT after such a record. Every
//! other exit is propagated unchanged.

use crate::cli_errors::{emit_cli_error, CliError};
use std::ffi::OsStr;
use std::io::Read;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::process::ExitStatusExt;
use std::process::{Child, Command, ExitStatus};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::OnceLock;

/// The child's inherited channels: `<fault fd>:<parent pid>:<fault dev>:
/// <fault ino>:<lifeline fd>:<lifeline dev>:<lifeline ino>`.
const WORKER_CHILD_VAR: &str = "KEN_CLI_WORKER_CHILD_FAULT_FD";

pub(crate) enum Role {
    /// The marker names two pipes this process holds.
    Child { fault: RawFd, lifeline: RawFd },
    /// No marker, or one naming pipes this process does not hold and not
    /// written by its parent.
    Parent,
    /// This process's parent wrote a marker naming pipes it does not hold.
    ProtocolFault,
}

/// Remove the marker before any child process starts. Holding both named
/// pipes authenticates this child even when its parent died before `role()`.
pub(crate) fn role() -> Role {
    let marker = std::env::var_os(WORKER_CHILD_VAR);
    std::env::remove_var(WORKER_CHILD_VAR);
    let Some(marker) = marker.as_deref().and_then(OsStr::to_str) else {
        return Role::Parent;
    };
    let fields: Vec<&str> = marker.split(':').collect();
    let [fault, pid, fault_dev, fault_ino, lifeline, life_dev, life_ino] = fields[..] else {
        return Role::Parent;
    };
    let (
        Ok(fault),
        Ok(pid),
        Ok(fault_dev),
        Ok(fault_ino),
        Ok(lifeline),
        Ok(life_dev),
        Ok(life_ino),
    ) = (
        fault.parse::<RawFd>(),
        pid.parse::<libc::pid_t>(),
        fault_dev.parse::<u64>(),
        fault_ino.parse::<u64>(),
        lifeline.parse::<RawFd>(),
        life_dev.parse::<u64>(),
        life_ino.parse::<u64>(),
    )
    else {
        return Role::Parent;
    };
    // Holding both named pipes is the child evidence; no descendant inherits
    // them. A dead parent changes getppid but closes the lifeline writer.
    if pipe_identity(fault) == Some((fault_dev, fault_ino))
        && pipe_identity(lifeline) == Some((life_dev, life_ino))
    {
        return Role::Child { fault, lifeline };
    }
    // SAFETY: getppid(2) has no preconditions and cannot fail.
    if pid == unsafe { libc::getppid() } {
        Role::ProtocolFault
    } else {
        Role::Parent
    }
}

/// `(st_dev, st_ino)` of `fd` when it is an open FIFO.
fn pipe_identity(fd: RawFd) -> Option<(u64, u64)> {
    // SAFETY: fstat(2) fills the zeroed local buffer or fails on a bad fd.
    let mut stat: libc::stat = unsafe { std::mem::zeroed() };
    if unsafe { libc::fstat(fd, &mut stat) } != 0 || stat.st_mode & libc::S_IFMT != libc::S_IFIFO {
        return None;
    }
    Some((stat.st_dev as u64, stat.st_ino as u64))
}

/// Parent: run this invocation in a child process and return its exit code.
pub(crate) fn run_parent(relay_run_signals: bool) -> i32 {
    let spawned = (|| -> std::io::Result<_> {
        let executable = std::env::current_exe()?;
        let mut fds = [0 as RawFd; 2];
        // SAFETY: pipe(2) writes two fresh descriptors into `fds`, each owned
        // exactly once below. Only the writer is made inheritable.
        let (reader, writer) = unsafe {
            if libc::pipe(fds.as_mut_ptr()) == -1 {
                return Err(std::io::Error::last_os_error());
            }
            let reader = std::fs::File::from_raw_fd(fds[0]);
            let writer = std::fs::File::from_raw_fd(fds[1]);
            libc::fcntl(fds[0], libc::F_SETFD, libc::FD_CLOEXEC);
            (reader, writer)
        };
        // The parent owns the lifeline writer for all of run_parent. Exec of
        // the worker child closes that writer; only its reader is inherited.
        let mut life_fds = [0 as RawFd; 2];
        let (lifeline_reader, lifeline_writer) = unsafe {
            if libc::pipe(life_fds.as_mut_ptr()) == -1 {
                return Err(std::io::Error::last_os_error());
            }
            let read = std::fs::File::from_raw_fd(life_fds[0]);
            let write = std::fs::File::from_raw_fd(life_fds[1]);
            if libc::fcntl(life_fds[1], libc::F_SETFD, libc::FD_CLOEXEC) == -1 {
                return Err(std::io::Error::last_os_error());
            }
            (read, write)
        };
        let fd = writer.as_raw_fd();
        let (dev, ino) = pipe_identity(fd)
            .ok_or_else(|| std::io::Error::other("the worker pipe has no FIFO identity"))?;
        let life_fd = lifeline_reader.as_raw_fd();
        let (life_dev, life_ino) = pipe_identity(life_fd)
            .ok_or_else(|| std::io::Error::other("the lifeline has no FIFO identity"))?;
        let marker = format!(
            "{fd}:{}:{dev}:{ino}:{life_fd}:{life_dev}:{life_ino}",
            std::process::id()
        );
        let child = Command::new(executable)
            .args(std::env::args_os().skip(1))
            .env(WORKER_CHILD_VAR, marker)
            .spawn()?;
        drop(writer);
        drop(lifeline_reader);
        Ok((child, reader, lifeline_writer))
    })();
    let (mut child, mut reader, _lifeline_writer) = match spawned {
        Ok(spawned) => spawned,
        Err(error) => {
            emit_cli_error(CliError::ElaborationWorkerSpawn(error));
            return 1;
        }
    };
    // Spawn first: the child must inherit the launcher's mask, not the relay mask.
    let waited = (|| {
        if relay_run_signals {
            let relay = SignalRelay::new()?;
            let status = relay.wait(&mut child)?;
            Ok((status, Some(relay)))
        } else {
            child.wait().map(|status| (status, None))
        }
    })();
    let (status, relay) = match waited {
        Ok(status) => status,
        Err(error) => {
            emit_cli_error(CliError::ElaborationWorkerSpawn(error));
            return 1;
        }
    };
    let mut faults = Vec::new();
    let _ = reader.read_to_end(&mut faults);
    if let Some(code) = status.code() {
        return code;
    }
    let signal = status.signal().unwrap_or(libc::SIGABRT);
    if signal == libc::SIGABRT && !faults.is_empty() {
        emit_cli_error(CliError::ElaborationWorkerStackOverflow);
        return 1;
    }
    // Not the runtime's overflow abort: terminate with the child's signal.
    // SAFETY: restoring the default disposition and raising in this
    // single-threaded parent has no other effect.
    unsafe {
        libc::signal(signal, libc::SIG_DFL);
        if relay.as_ref().is_some_and(|r| libc::sigismember(&r.forwarded, signal) == 1) {
            let mut one = empty_mask();
            libc::sigaddset(&mut one, signal);
            libc::pthread_sigmask(libc::SIG_UNBLOCK, &one, std::ptr::null_mut());
        }
        libc::raise(signal);
    }
    128 + signal
}

fn empty_mask() -> libc::sigset_t {
    // SAFETY: initialize a fresh set with sigemptyset before use.
    unsafe {
        let mut set = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        set
    }
}

// The run relay has precisely the same closed set as SignalV1. The CLI
// binary does not link ken-host directly; the posture test checks these bits.
const CLAIMABLE_SIGNALS: [libc::c_int; 5] = [
    libc::SIGHUP, libc::SIGINT, libc::SIGUSR1, libc::SIGUSR2, libc::SIGTERM,
];

fn five_signals() -> libc::sigset_t {
    let mut set = empty_mask();
    for signal in CLAIMABLE_SIGNALS {
        // SAFETY: initialized set, valid libc signal number.
        unsafe { libc::sigaddset(&mut set, signal) };
    }
    set
}

fn set_mask(how: libc::c_int, set: &libc::sigset_t) -> std::io::Result<libc::sigset_t> {
    let mut old = empty_mask();
    // SAFETY: set and old are valid masks; pthread_sigmask returns errno directly.
    let rc = unsafe { libc::pthread_sigmask(how, set, &mut old) };
    if rc == 0 { Ok(old) } else { Err(std::io::Error::from_raw_os_error(rc)) }
}

struct SignalRelay {
    forwarded: libc::sigset_t,
    fd: OwnedFd,
}

impl SignalRelay {
    fn new() -> std::io::Result<Self> {
        let mut forwarded = five_signals();
        // Blocking FIVE adds only F; exclude the already blocked bits from the fd.
        let old = set_mask(libc::SIG_BLOCK, &forwarded)?;
        for raw in CLAIMABLE_SIGNALS {
            // SAFETY: both sets are initialized and raw is a valid signal.
            unsafe {
                if libc::sigismember(&old, raw) == 1 {
                    libc::sigdelset(&mut forwarded, raw);
                }
            }
        }
        // SAFETY: initialized mask; signalfd(-1, ...) returns a fresh descriptor.
        let fd = unsafe { libc::signalfd(-1, &forwarded, libc::SFD_CLOEXEC | libc::SFD_NONBLOCK) };
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(Self { forwarded, fd: unsafe { OwnedFd::from_raw_fd(fd) } })
    }

    fn wait(&self, child: &mut Child) -> std::io::Result<ExitStatus> {
        let pid = child.id() as libc::pid_t;
        // SAFETY: child is unreaped and pidfd_open with flags 0 creates a new fd.
        let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0u32) };
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        let exit = unsafe { OwnedFd::from_raw_fd(fd as RawFd) };
        let mut descriptors = [
            libc::pollfd { fd: exit.as_raw_fd(), events: libc::POLLIN, revents: 0 },
            libc::pollfd { fd: self.fd.as_raw_fd(), events: libc::POLLIN, revents: 0 },
        ];
        loop {
            // SAFETY: both descriptors are owned, and the array has two writable records.
            let rc = unsafe { libc::poll(descriptors.as_mut_ptr(), 2, -1) };
            if rc < 0 {
                let error = std::io::Error::last_os_error();
                if error.kind() == std::io::ErrorKind::Interrupted { continue; }
                return Err(error);
            }
            if descriptors[0].revents & libc::POLLIN != 0 {
                return child.wait();
            }
            if descriptors.iter().any(|fd| fd.revents & (libc::POLLERR | libc::POLLNVAL | libc::POLLHUP) != 0) {
                return Err(std::io::Error::other("worker signal relay descriptor failed"));
            }
            if descriptors[1].revents & libc::POLLIN != 0 {
                self.forward_one(pid)?;
            }
        }
    }

    fn forward_one(&self, pid: libc::pid_t) -> std::io::Result<()> {
        let mut info = std::mem::MaybeUninit::<libc::signalfd_siginfo>::uninit();
        let size = std::mem::size_of::<libc::signalfd_siginfo>();
        // SAFETY: the fd is owned and info holds exactly one record.
        let n = unsafe { libc::read(self.fd.as_raw_fd(), info.as_mut_ptr().cast(), size) };
        if n < 0 {
            let error = std::io::Error::last_os_error();
            return match error.kind() {
                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted => Ok(()),
                _ => Err(error),
            };
        }
        if n as usize != size {
            return Err(std::io::Error::other("short worker signal relay record"));
        }
        // SAFETY: read initialized a whole record; the worker is still unreaped.
        let raw = unsafe { info.assume_init() }.ssi_signo as libc::c_int;
        if unsafe { libc::kill(pid, raw) } < 0 {
            let error = std::io::Error::last_os_error();
            if error.raw_os_error() != Some(libc::ESRCH) { return Err(error); }
        }
        Ok(())
    }
}

static LAUNCH_MASK: OnceLock<libc::sigset_t> = OnceLock::new();

pub(crate) fn enter_program_thread() -> std::io::Result<()> {
    if let Some(mask) = LAUNCH_MASK.get() {
        set_mask(libc::SIG_SETMASK, mask)?;
    }
    Ok(())
}

static FAULT_FD: AtomicI32 = AtomicI32::new(-1);
static PREVIOUS_SEGV: OnceLock<libc::sigaction> = OnceLock::new();
static PREVIOUS_BUS: OnceLock<libc::sigaction> = OnceLock::new();

/// Child: keep both channels from user subprocesses; chain the fault
/// recorder and start the lifeline watcher before the worker thread spawns.
pub(crate) fn enter_child(fault: RawFd, lifeline: RawFd, relay_run_signals: bool) -> std::io::Result<()> {
    if relay_run_signals {
        // Both this thread and the lifeline inherit/keep the full blocking set.
        let old = set_mask(libc::SIG_BLOCK, &five_signals())?;
        let _ = LAUNCH_MASK.set(old);
    }
    // SAFETY: descriptor flags and handler dispositions are set before any
    // child thread exists, including the watcher started below.
    unsafe {
        libc::fcntl(fault, libc::F_SETFD, libc::FD_CLOEXEC);
        libc::fcntl(lifeline, libc::F_SETFD, libc::FD_CLOEXEC);
        FAULT_FD.store(fault, Ordering::Relaxed);
        install(libc::SIGSEGV, &PREVIOUS_SEGV);
        install(libc::SIGBUS, &PREVIOUS_BUS);
    }
    // The parent never writes the lifeline. EOF or an error means its only
    // writer closed; a signal interruption is retried, not misclassified.
    // The fixed, local stack is independent of ambient RUST_MIN_STACK. A
    // watcher needs only its read/kill frame; failure to start is a coded
    // worker-boundary error rather than an uncoded spawn panic.
    std::thread::Builder::new()
        .name("ken-lifeline".into())
        .stack_size(64 * 1024)
        .spawn(move || {
            let mut byte = 0u8;
            loop {
                // SAFETY: a one-byte read into a local buffer.
                let n = unsafe { libc::read(lifeline, (&mut byte as *mut u8).cast(), 1) };
                if n == -1 && std::io::Error::last_os_error().raw_os_error() == Some(libc::EINTR) {
                    continue;
                }
                break;
            }
            // SAFETY: kill(2) on this process's own pid.
            unsafe { libc::kill(libc::getpid(), libc::SIGKILL) };
        })?;
    Ok(())
}

unsafe fn install(signal: libc::c_int, previous: &OnceLock<libc::sigaction>) {
    let mut old: libc::sigaction = std::mem::zeroed();
    if libc::sigaction(signal, std::ptr::null(), &mut old) != 0 {
        return;
    }
    let _ = previous.set(old);
    let mut new: libc::sigaction = std::mem::zeroed();
    new.sa_sigaction = record_fault_then_chain as *const () as usize;
    new.sa_flags = libc::SA_SIGINFO | libc::SA_ONSTACK;
    libc::sigemptyset(&mut new.sa_mask);
    libc::sigaction(signal, &new, std::ptr::null_mut());
}

extern "C" fn record_fault_then_chain(
    signal: libc::c_int,
    info: *mut libc::siginfo_t,
    context: *mut libc::c_void,
) {
    // SAFETY: write(2) and sigaction(2) are async-signal-safe; the previous
    // action was stored before this handler was installed.
    unsafe {
        let fd = FAULT_FD.load(Ordering::Relaxed);
        libc::write(fd, b"F".as_ptr().cast(), 1);
        let previous = match signal {
            libc::SIGSEGV => PREVIOUS_SEGV.get(),
            _ => PREVIOUS_BUS.get(),
        };
        match previous {
            Some(old)
                if old.sa_flags & libc::SA_SIGINFO != 0
                    && old.sa_sigaction != libc::SIG_DFL
                    && old.sa_sigaction != libc::SIG_IGN =>
            {
                type Action = extern "C" fn(libc::c_int, *mut libc::siginfo_t, *mut libc::c_void);
                let handler = std::mem::transmute::<libc::sighandler_t, Action>(old.sa_sigaction);
                handler(signal, info, context);
            }
            _ => {
                libc::signal(signal, libc::SIG_DFL);
            }
        }
    }
}
