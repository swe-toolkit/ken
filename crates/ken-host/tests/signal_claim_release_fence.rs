//! Dedicated process: a release-fence installation cannot be reset.
#![cfg(target_os = "linux")]

use ken_host::{
    dispatch_host_op_v1, install_claim_release_fence_v1, CanonicalOutcomeV1, CanonicalReplyV1,
    CanonicalRequestV1, CapabilityGrantV1, CapabilityTableV1, ClaimReleaseFenceV1, ConsoleStreamV1,
    CreatePolicyV1, FileErrorCauseV1, HostEffectBackendV1, HostOpV1, IoErrorIdentityV1,
    ResourceInputsV1, ResourceTableV1, RevocationDomain, SignalV1,
};
use std::os::fd::{FromRawFd, OwnedFd};
use std::sync::{Mutex, OnceLock};

static CLAIM_FD: OnceLock<libc::c_int> = OnceLock::new();
static OBSERVATIONS: Mutex<Vec<Observation>> = Mutex::new(Vec::new());

#[derive(Debug, PartialEq, Eq)]
struct Observation {
    begin_set: Option<Vec<libc::c_int>>,
    blocked: bool,
    pending: bool,
    fd_open: bool,
}

fn usr1_set() -> libc::sigset_t {
    // SAFETY: initialize the set before inserting a valid signal number.
    unsafe {
        let mut set = std::mem::zeroed();
        assert_eq!(libc::sigemptyset(&mut set), 0);
        assert_eq!(libc::sigaddset(&mut set, libc::SIGUSR1), 0);
        set
    }
}

fn blocked() -> bool {
    // SAFETY: this queries the calling thread, without changing its mask.
    unsafe {
        let mut set = std::mem::zeroed();
        assert_eq!(
            libc::pthread_sigmask(libc::SIG_BLOCK, std::ptr::null(), &mut set),
            0
        );
        libc::sigismember(&set, libc::SIGUSR1) == 1
    }
}

fn pending() -> bool {
    // SAFETY: sigpending initializes the local set.
    unsafe {
        let mut set = std::mem::zeroed();
        assert_eq!(libc::sigpending(&mut set), 0);
        libc::sigismember(&set, libc::SIGUSR1) == 1
    }
}

fn observe(begin_set: Option<Vec<libc::c_int>>) {
    // SAFETY: F_GETFD queries the exact descriptor number the backend opened.
    let fd_open = unsafe { libc::fcntl(*CLAIM_FD.get().unwrap(), libc::F_GETFD) } >= 0;
    OBSERVATIONS.lock().unwrap().push(Observation {
        begin_set,
        blocked: blocked(),
        pending: pending(),
        fd_open,
    });
}

struct ClaimBackend;

impl HostEffectBackendV1 for ClaimBackend {
    fn console_write(&mut self, _: ConsoleStreamV1, _: &[u8]) -> Result<(), IoErrorIdentityV1> {
        unreachable!()
    }
    fn console_flush(&mut self, _: ConsoleStreamV1) -> Result<(), IoErrorIdentityV1> {
        unreachable!()
    }
    fn console_is_terminal(&mut self, _: ConsoleStreamV1) -> bool {
        unreachable!()
    }
    fn fs_read_file(
        &mut self,
        _: &CapabilityGrantV1,
        _: &[u8],
    ) -> Result<Vec<u8>, FileErrorCauseV1> {
        unreachable!()
    }
    fn fs_write_file(
        &mut self,
        _: &CapabilityGrantV1,
        _: &[u8],
        _: CreatePolicyV1,
        _: &[u8],
    ) -> Result<(), FileErrorCauseV1> {
        unreachable!()
    }
    fn signal_claim_create_fd(&mut self, signals: u8) -> Result<OwnedFd, IoErrorIdentityV1> {
        assert_eq!(signals, 1 << SignalV1::User1.index());
        // SAFETY: the initialized mask is valid; signalfd returns a fresh fd.
        let fd = unsafe { libc::signalfd(-1, &usr1_set(), libc::SFD_NONBLOCK | libc::SFD_CLOEXEC) };
        assert!(fd >= 0, "{}", std::io::Error::last_os_error());
        CLAIM_FD.set(fd).unwrap();
        Ok(unsafe { OwnedFd::from_raw_fd(fd) })
    }
}

/// Durable invariant. The real settlement reaches both hook calls on the
/// claiming thread, with begin before drain/close and complete before unblock.
/// This observes the owner, not the parent's relay or pipe transport.
#[test]
fn claim_release_brackets_drain_and_close_before_unblocking() {
    // SAFETY: give this dedicated test thread a known initial USR1 posture.
    assert_eq!(
        unsafe { libc::pthread_sigmask(libc::SIG_UNBLOCK, &usr1_set(), std::ptr::null_mut()) },
        0
    );
    assert!(!blocked() && !pending());
    assert!(install_claim_release_fence_v1(ClaimReleaseFenceV1 {
        begin: |claimed| observe(Some(claimed.to_vec())),
        complete: || observe(None),
    }));
    let mut resources = ResourceTableV1::default();
    let capabilities = CapabilityTableV1::default();
    let revocation = RevocationDomain::default();
    let token = dispatch_host_op_v1(
        &mut ClaimBackend,
        &capabilities,
        &revocation,
        &mut resources,
        HostOpV1::SignalClaimOpen,
        None,
        ResourceInputsV1::None,
        &CanonicalRequestV1::SignalClaimOpen {
            signals: 1 << SignalV1::User1.index(),
        },
    )
    .unwrap()
    .resource_token
    .expect("opened claim");
    assert!(blocked(), "claim must block USR1 before the send");
    // SAFETY: tgkill addresses only the current thread, with USR1 blocked.
    let rc = unsafe {
        libc::syscall(
            libc::SYS_tgkill,
            libc::getpid(),
            libc::gettid(),
            libc::SIGUSR1,
        )
    };
    assert_eq!(rc, 0);
    assert!(pending(), "thread-directed USR1 must reach the pending set");
    let settled = dispatch_host_op_v1(
        &mut ClaimBackend,
        &capabilities,
        &revocation,
        &mut resources,
        HostOpV1::ResourceRelease,
        None,
        ResourceInputsV1::Target(token),
        &CanonicalRequestV1::ResourceRelease,
    )
    .unwrap();
    assert!(matches!(
        settled.outcome,
        CanonicalOutcomeV1::Success(CanonicalReplyV1::ResourceSettlement(_))
    ));
    let seen = OBSERVATIONS.lock().unwrap();
    assert_eq!(seen.len(), 2);
    assert_eq!(
        seen[0],
        Observation {
            begin_set: Some(vec![libc::SIGUSR1]),
            blocked: true,
            pending: true,
            fd_open: true
        }
    );
    assert!(seen[1].blocked, "complete must run while USR1 is blocked");
    assert_eq!(
        seen[1],
        Observation {
            begin_set: None,
            blocked: true,
            pending: false,
            fd_open: false
        }
    );
    assert!(!blocked(), "Drop must unblock its added USR1 bit");
}
