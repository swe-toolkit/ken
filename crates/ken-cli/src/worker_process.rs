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
/// <fault ino>:<lifeline fd>:<lifeline dev>:<lifeline ino>:<fence fd>:
/// <fence dev>:<fence ino>:<ack fd>:<ack dev>:<ack ino>`.
///
/// The name is reserved. `role` removes every entry that has it, so an entry
/// of that name that the caller of `ken` set does not reach the program.
const WORKER_CHILD_VAR: &str = "KEN_CLI_WORKER_CHILD_FAULT_FD";

pub(crate) enum Role {
    /// The marker names four pipes this process holds.
    Child {
        fault: RawFd,
        lifeline: RawFd,
        fence: RawFd,
        ack: RawFd,
    },
    /// No authenticated channels and no parseable claim naming the actual parent.
    Parent,
    /// The marker claims the actual parent, but its channels cannot be authenticated.
    ProtocolFault,
}

/// Remove the marker before starting any child process.
pub(crate) fn role() -> Role {
    let marker = std::env::var_os(WORKER_CHILD_VAR);
    std::env::remove_var(WORKER_CHILD_VAR);
    let Some(marker) = marker.as_deref().and_then(OsStr::to_str) else {
        return Role::Parent;
    };
    let fields: Vec<&str> = marker.split(':').collect();
    if let Some(child) = held_channels(&fields) {
        return child;
    }
    // Field 2 is the parent PID in both layouts. A claim naming the actual
    // parent without authenticated channels is a protocol fault, not a re-exec.
    let claimed = fields
        .get(1)
        .and_then(|pid| pid.parse::<libc::pid_t>().ok());
    // SAFETY: getppid(2) has no preconditions and cannot fail.
    if claimed == Some(unsafe { libc::getppid() }) {
        Role::ProtocolFault
    } else {
        Role::Parent
    }
}

/// Authenticate by all four held pipes even if the parent died before `role()`.
/// A dead parent changes `getppid` but closes the lifeline writer.
fn held_channels(fields: &[&str]) -> Option<Role> {
    let &[fault, pid, fault_dev, fault_ino, lifeline, life_dev, life_ino, fence, fence_dev, fence_ino, ack, ack_dev, ack_ino] =
        fields
    else {
        return None;
    };
    pid.parse::<libc::pid_t>().ok()?;
    let channel = |fd: &str, dev: &str, ino: &str| -> Option<RawFd> {
        let fd = fd.parse::<RawFd>().ok()?;
        let identity = (dev.parse::<u64>().ok()?, ino.parse::<u64>().ok()?);
        (pipe_identity(fd) == Some(identity)).then_some(fd)
    };
    Some(Role::Child {
        fault: channel(fault, fault_dev, fault_ino)?,
        lifeline: channel(lifeline, life_dev, life_ino)?,
        fence: channel(fence, fence_dev, fence_ino)?,
        ack: channel(ack, ack_dev, ack_ino)?,
    })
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
        // The fence: the worker writes requests and reads acknowledgements.
        let (fence_reader, fence_writer) = worker_pipe(true)?;
        let (ack_reader, ack_writer) = worker_pipe(false)?;
        let fence_fd = fence_writer.as_raw_fd();
        let (fence_dev, fence_ino) = pipe_identity(fence_fd)
            .ok_or_else(|| std::io::Error::other("the fence has no FIFO identity"))?;
        let ack_fd = ack_reader.as_raw_fd();
        let (ack_dev, ack_ino) = pipe_identity(ack_fd)
            .ok_or_else(|| std::io::Error::other("the fence ack has no FIFO identity"))?;
        let fd = writer.as_raw_fd();
        let (dev, ino) = pipe_identity(fd)
            .ok_or_else(|| std::io::Error::other("the worker pipe has no FIFO identity"))?;
        let life_fd = lifeline_reader.as_raw_fd();
        let (life_dev, life_ino) = pipe_identity(life_fd)
            .ok_or_else(|| std::io::Error::other("the lifeline has no FIFO identity"))?;
        let marker = format!(
            "{fd}:{}:{dev}:{ino}:{life_fd}:{life_dev}:{life_ino}:{fence_fd}:{fence_dev}:{fence_ino}:{ack_fd}:{ack_dev}:{ack_ino}",
            std::process::id()
        );
        // The marker goes into this process's own environment, which the child
        // then inherits as it is. `Command::env` would build a new one from a
        // sorted map: one entry for each name, in alphabetical order, and none
        // without `=`. The program that `ken run` runs would see that.
        //
        // Changing the environment is sound only while no other thread can read
        // it. `main` calls this function before it starts its one thread, and
        // does not start that thread at all in the parent. The signal relay
        // comes after the spawn. `role` removed any earlier marker.
        std::env::set_var(WORKER_CHILD_VAR, marker);
        let child = Command::new(executable)
            .args(std::env::args_os().skip(1))
            .spawn()?;
        drop(writer);
        drop(lifeline_reader);
        drop(fence_writer);
        drop(ack_reader);
        Ok((child, reader, lifeline_writer, (fence_reader, ack_writer)))
    })();
    let (mut child, mut reader, _lifeline_writer, fence) = match spawned {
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
            let status = relay.wait(&mut child, &fence.0, &fence.1)?;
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

/// Inherit only the selected end across the re-exec boundary.
fn worker_pipe(parent_reads: bool) -> std::io::Result<(OwnedFd, OwnedFd)> {
    let mut fds = [0; 2];
    // SAFETY: pipe2 fills the two slots on success, transferring ownership.
    if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) } == -1 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: the successful pipe2 returned two newly owned descriptors.
    let (reader, writer) = unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) };
    let worker_end = if parent_reads { &writer } else { &reader };
    // SAFETY: worker_end owns a valid descriptor.
    if unsafe { libc::fcntl(worker_end.as_raw_fd(), libc::F_SETFD, 0) } == -1 {
        return Err(std::io::Error::last_os_error());
    }
    Ok((reader, writer))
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

fn signal_bit(raw: libc::c_int) -> u8 {
    CLAIMABLE_SIGNALS
        .iter()
        .position(|&signal| signal == raw)
        .map_or(0, |i| 1 << i)
}

#[derive(Default)]
struct ReleaseFence {
    discard: u8,
}

impl ReleaseFence {
    fn forward_one(
        &self,
        read: &mut impl FnMut() -> std::io::Result<Option<libc::c_int>>,
        send: &mut impl FnMut(libc::c_int) -> std::io::Result<()>,
    ) -> std::io::Result<bool> {
        let Some(raw) = read()? else { return Ok(false) };
        if self.discard & signal_bit(raw) == 0 {
            send(raw)?;
        }
        Ok(true)
    }

    fn transition(
        &mut self,
        claimed: u8,
        mut read: impl FnMut() -> std::io::Result<Option<libc::c_int>>,
        mut send: impl FnMut(libc::c_int) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        // At begin, already-pending copies still reach the blocked worker.
        // At complete, already-pending copies still belong to the discard set.
        while self.forward_one(&mut read, &mut send)? {}
        self.discard = claimed;
        while self.forward_one(&mut read, &mut send)? {}
        Ok(())
    }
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

    fn wait(
        &self,
        child: &mut Child,
        fence: &OwnedFd,
        ack: &OwnedFd,
    ) -> std::io::Result<ExitStatus> {
        let pid = child.id() as libc::pid_t;
        // SAFETY: child is unreaped and pidfd_open with flags 0 creates a new fd.
        let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0u32) };
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        let exit = unsafe { OwnedFd::from_raw_fd(fd as RawFd) };
        let mut descriptors = [
            libc::pollfd {
                fd: exit.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            },
            libc::pollfd {
                fd: self.fd.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            },
            libc::pollfd {
                fd: fence.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            },
        ];
        let mut release = ReleaseFence::default();
        let mut read = || self.read_signal();
        let mut send = |raw| Self::send_signal(pid, raw);
        loop {
            // SAFETY: the descriptors are owned, and the array has three writable records.
            let rc = unsafe { libc::poll(descriptors.as_mut_ptr(), 3, -1) };
            if rc < 0 {
                let error = std::io::Error::last_os_error();
                if error.kind() == std::io::ErrorKind::Interrupted { continue; }
                return Err(error);
            }
            if descriptors[0].revents & libc::POLLIN != 0 {
                return child.wait();
            }
            if descriptors[..2]
                .iter()
                .any(|fd| fd.revents & (libc::POLLERR | libc::POLLNVAL | libc::POLLHUP) != 0)
            {
                return Err(std::io::Error::other(
                    "worker signal relay descriptor failed",
                ));
            }
            if descriptors[1].revents & libc::POLLIN != 0 {
                release.forward_one(&mut read, &mut send)?;
            }
            if descriptors[2].revents & libc::POLLIN != 0 {
                match read_pipe_byte(fence.as_raw_fd())? {
                    Some(byte) => {
                        release.transition(byte, &mut read, &mut send)?;
                        match write_pipe_byte(ack.as_raw_fd(), 1) {
                            Ok(()) => {}
                            Err(error) if error.kind() == std::io::ErrorKind::BrokenPipe => {
                                descriptors[2].fd = -1;
                            }
                            Err(error) => return Err(error),
                        }
                    }
                    None => descriptors[2].fd = -1,
                }
            } else if descriptors[2].revents & (libc::POLLERR | libc::POLLNVAL | libc::POLLHUP) != 0
            {
                descriptors[2].fd = -1;
            }
        }
    }

    fn read_signal(&self) -> std::io::Result<Option<libc::c_int>> {
        let mut info = std::mem::MaybeUninit::<libc::signalfd_siginfo>::uninit();
        let size = std::mem::size_of::<libc::signalfd_siginfo>();
        loop {
            // SAFETY: the fd is owned and info holds exactly one record.
            let n = unsafe { libc::read(self.fd.as_raw_fd(), info.as_mut_ptr().cast(), size) };
            if n < 0 {
                let error = std::io::Error::last_os_error();
                match error.kind() {
                    std::io::ErrorKind::WouldBlock => return Ok(None),
                    std::io::ErrorKind::Interrupted => continue,
                    _ => return Err(error),
                }
            }
            if n as usize != size {
                return Err(std::io::Error::other("short worker signal relay record"));
            }
            // SAFETY: read initialized a whole record.
            return Ok(Some(unsafe { info.assume_init() }.ssi_signo as libc::c_int));
        }
    }

    fn send_signal(pid: libc::pid_t, raw: libc::c_int) -> std::io::Result<()> {
        // SAFETY: pid names the unreaped worker and raw came from signalfd.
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
static FENCE_FD: AtomicI32 = AtomicI32::new(-1);
static ACK_FD: AtomicI32 = AtomicI32::new(-1);

/// Ask the parent to discard later copies of `claimed`, and wait until it
/// has forwarded every copy already pending. A gone parent ends the wait.
fn fence_begin(claimed: &[libc::c_int]) {
    fence_round_trip(claimed.iter().fold(0, |bits, &raw| bits | signal_bit(raw)));
}

/// Before unblocking: the parent discards the copies it holds, then forwards again.
fn fence_complete() {
    fence_round_trip(0);
}

fn fence_round_trip(byte: u8) {
    if write_pipe_byte(FENCE_FD.load(Ordering::Relaxed), byte).is_ok() {
        // EOF means the lifeline is closing too. It, not the fence, owns
        // the decision to stop the worker when its parent dies.
        let _ = read_pipe_byte(ACK_FD.load(Ordering::Relaxed));
    }
}

fn read_pipe_byte(fd: RawFd) -> std::io::Result<Option<u8>> {
    let mut byte = 0u8;
    loop {
        // SAFETY: a one-byte read into a local buffer.
        match unsafe { libc::read(fd, (&mut byte as *mut u8).cast(), 1) } {
            1 => return Ok(Some(byte)),
            0 => return Ok(None),
            _ => {
                let error = std::io::Error::last_os_error();
                if error.kind() != std::io::ErrorKind::Interrupted {
                    return Err(error);
                }
            }
        }
    }
}

fn write_pipe_byte(fd: RawFd, byte: u8) -> std::io::Result<()> {
    loop {
        // SAFETY: a one-byte write from a local buffer.
        match unsafe { libc::write(fd, (&byte as *const u8).cast(), 1) } {
            1 => return Ok(()),
            0 => return Err(std::io::ErrorKind::WriteZero.into()),
            _ => {
                let error = std::io::Error::last_os_error();
                if error.kind() != std::io::ErrorKind::Interrupted {
                    return Err(error);
                }
            }
        }
    }
}

static PREVIOUS_SEGV: OnceLock<libc::sigaction> = OnceLock::new();
static PREVIOUS_BUS: OnceLock<libc::sigaction> = OnceLock::new();

/// Child: keep the inherited channels from user subprocesses; chain the fault
/// recorder and start the lifeline watcher before the worker thread spawns.
pub(crate) fn enter_child(
    fault: RawFd,
    lifeline: RawFd,
    fence: RawFd,
    ack: RawFd,
    relay_run_signals: bool,
) -> std::io::Result<()> {
    for fd in [fence, ack] {
        // SAFETY: descriptor flags on inherited pipes this process holds.
        if unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) } == -1 {
            return Err(std::io::Error::last_os_error());
        }
    }
    if relay_run_signals {
        FENCE_FD.store(fence, Ordering::Relaxed);
        ACK_FD.store(ack, Ordering::Relaxed);
        ken_runtime::install_claim_release_fence_v1(ken_runtime::ClaimReleaseFenceV1 {
            begin: fence_begin,
            complete: fence_complete,
        });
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Durable invariant: during a release, claiming USR1 does not suppress
    /// another signal, and a pending copy at complete still belongs to the
    /// old discard set. The fake queue observes ordering, not kernel timing.
    #[test]
    fn release_fence_discards_only_claimed_signals() {
        let mut release = ReleaseFence::default();
        release
            .transition(signal_bit(libc::SIGUSR1), || Ok(None), |_| Ok(()))
            .unwrap();
        let mut pending = [libc::SIGUSR1, libc::SIGUSR2].into_iter();
        let mut forwarded = Vec::new();
        while release
            .forward_one(&mut || Ok(pending.next()), &mut |raw| {
                forwarded.push(raw);
                Ok(())
            })
            .unwrap()
        {}
        assert_eq!(
            forwarded,
            [libc::SIGUSR2],
            "forwarding between fence requests"
        );
    }

    #[test]
    fn release_fence_drains_under_each_set_before_ack() {
        let mut release = ReleaseFence::default();
        let mut forwarded = Vec::new();
        let mut epoch = [Some(libc::SIGUSR1), None, Some(libc::SIGUSR1), None].into_iter();
        release
            .transition(
                signal_bit(libc::SIGUSR1),
                || Ok(epoch.next().expect("each begin drain reads to empty")),
                |raw| {
                    forwarded.push(raw);
                    Ok(())
                },
            )
            .unwrap();
        assert_eq!(epoch.len(), 0);
        assert_eq!(
            forwarded,
            [libc::SIGUSR1],
            "pending before begin forwards, after begin discards"
        );
        forwarded.clear();

        let mut epoch = [Some(libc::SIGUSR1), Some(libc::SIGUSR2), None].into_iter();
        release
            .transition(
                0,
                || Ok(epoch.next().unwrap_or(None)),
                |raw| {
                    forwarded.push(raw);
                    Ok(())
                },
            )
            .unwrap();
        assert_eq!(epoch.len(), 0);
        assert_eq!(
            forwarded,
            [libc::SIGUSR2],
            "complete drains already pending under the old set"
        );
        forwarded.clear();

        assert!(release
            .forward_one(&mut || Ok(Some(libc::SIGUSR1)), &mut |raw| {
                forwarded.push(raw);
                Ok(())
            })
            .unwrap());
        assert_eq!(
            forwarded,
            [libc::SIGUSR1],
            "the same signal forwards after complete"
        );
    }
}
