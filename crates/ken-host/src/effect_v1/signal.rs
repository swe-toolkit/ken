//! Linux signalfd leaves. Claim acquisition, reads and settlement run on the
//! program thread; the registry prohibits overlapping process-wide claims.

#![allow(unsafe_code)]

use super::*;
use std::mem::{MaybeUninit, size_of};
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd};
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SignalV1 {
    Hangup,
    Interrupt,
    User1,
    User2,
    Terminate,
}

impl SignalV1 {
    pub const ALL: [Self; 5] = [
        Self::Hangup,
        Self::Interrupt,
        Self::User1,
        Self::User2,
        Self::Terminate,
    ];

    pub const fn index(self) -> u8 {
        match self {
            Self::Hangup => 0,
            Self::Interrupt => 1,
            Self::User1 => 2,
            Self::User2 => 3,
            Self::Terminate => 4,
        }
    }

    pub const fn to_raw(self) -> libc::c_int {
        match self {
            Self::Hangup => libc::SIGHUP,
            Self::Interrupt => libc::SIGINT,
            Self::User1 => libc::SIGUSR1,
            Self::User2 => libc::SIGUSR2,
            Self::Terminate => libc::SIGTERM,
        }
    }

    fn bit(self) -> u8 {
        1 << self.index()
    }
}

const ALL_BITS: u8 = (1 << SignalV1::ALL.len()) - 1;

#[derive(Default)]
struct Registry {
    claimed: u8,
    added: u8,
    added_by: [Option<libc::pid_t>; SignalV1::ALL.len()],
}

static REGISTRY: Mutex<Registry> = Mutex::new(Registry {
    claimed: 0,
    added: 0,
    added_by: [None; SignalV1::ALL.len()],
});

fn registry() -> std::sync::MutexGuard<'static, Registry> {
    REGISTRY
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn mask(bits: u8) -> libc::sigset_t {
    // SAFETY: initialize the set before inserting valid libc signal constants.
    unsafe {
        let mut result = MaybeUninit::zeroed();
        libc::sigemptyset(result.as_mut_ptr());
        let mut result = result.assume_init();
        for s in SignalV1::ALL {
            if bits & s.bit() != 0 {
                libc::sigaddset(&mut result, s.to_raw());
            }
        }
        result
    }
}

fn thread_mask(how: libc::c_int, set: Option<&libc::sigset_t>) -> io::Result<libc::sigset_t> {
    let mut old = MaybeUninit::zeroed();
    // SAFETY: set is null or a valid input; old can hold the returned mask.
    let rc = unsafe {
        libc::pthread_sigmask(
            how,
            set.map_or(std::ptr::null(), std::ptr::from_ref),
            old.as_mut_ptr(),
        )
    };
    if rc != 0 {
        return Err(io::Error::from_raw_os_error(rc));
    }
    // SAFETY: pthread_sigmask initialized the previous mask on success.
    Ok(unsafe { old.assume_init() })
}

/// None means keep the ordinary spawn inheritance path, without SETSIGMASK.
pub(crate) fn child_mask() -> io::Result<Option<libc::sigset_t>> {
    let added = {
        let registry = registry();
        if registry.added == 0 {
            return Ok(None);
        }
        // A claim in a separate in-process embedding thread does not add
        // bits to this spawning thread's mask.
        let caller = tid();
        SignalV1::ALL.iter().fold(0, |bits, &s| {
            if registry.added_by[usize::from(s.index())] == Some(caller) {
                bits | s.bit()
            } else {
                bits
            }
        })
    };
    if added == 0 {
        return Ok(None);
    }
    let mut current = thread_mask(libc::SIG_BLOCK, None)?;
    for s in SignalV1::ALL {
        if added & s.bit() != 0 {
            // SAFETY: current is an initialized mask and the signal is valid.
            unsafe {
                libc::sigdelset(&mut current, s.to_raw());
            }
        }
    }
    Ok(Some(current))
}

/// The `ken run` worker's fence with its forwarding parent (spec 38 §1.10).
/// `begin` returns once the parent discards every copy of the claimed raw
/// signals it reads; `complete` returns once it has discarded every copy read
/// before the request and forwards again. Both return at once if it is gone.
#[derive(Clone, Copy)]
pub struct ClaimReleaseFenceV1 {
    pub begin: fn(claimed: &[libc::c_int]),
    pub complete: fn(),
}

static FENCE: OnceLock<ClaimReleaseFenceV1> = OnceLock::new();

/// Install the process's one release fence before any claim exists.
pub fn install_claim_release_fence_v1(fence: ClaimReleaseFenceV1) -> bool {
    FENCE.set(fence).is_ok()
}

#[derive(Debug)]
pub struct SignalClaimOwnerV1 {
    fd: Option<OwnedFd>,
    claimed: u8,
    added: u8,
    thread: libc::pid_t,
}

fn tid() -> libc::pid_t {
    // SAFETY: gettid takes no arguments and returns the calling thread's id.
    unsafe { libc::gettid() }
}

impl SignalClaimOwnerV1 {
    pub(super) fn as_fd(&self) -> BorrowedFd<'_> {
        self.fd
            .as_ref()
            .expect("live signal claim owns its descriptor")
            .as_fd()
    }
}

pub(super) fn open(
    signals: u8,
    create: impl FnOnce(u8) -> Result<OwnedFd, IoErrorIdentityV1>,
) -> Result<SignalClaimOwnerV1, IoErrorIdentityV1> {
    if signals == 0 || signals & !ALL_BITS != 0 {
        return Err(IoErrorIdentityV1::InvalidInput);
    }
    let mut registry = registry();
    if registry.claimed & signals != 0 {
        return Err(IoErrorIdentityV1::AlreadyExists);
    }
    let fd = create(signals)?;
    let old = thread_mask(libc::SIG_BLOCK, Some(&mask(signals)))
        .map_err(|e| crate::io_error_identity_v1(&e))?;
    let added = SignalV1::ALL.iter().fold(signals, |bits, &s| {
        // SAFETY: old is initialized; to_raw supplies valid mask members.
        if unsafe { libc::sigismember(&old, s.to_raw()) } == 1 {
            bits & !s.bit()
        } else {
            bits
        }
    });
    let thread = tid();
    registry.claimed |= signals;
    registry.added |= added;
    for s in SignalV1::ALL {
        if added & s.bit() != 0 {
            registry.added_by[usize::from(s.index())] = Some(thread);
        }
    }
    Ok(SignalClaimOwnerV1 {
        fd: Some(fd),
        claimed: signals,
        added,
        thread,
    })
}

pub(super) fn create_fd(signals: u8) -> Result<OwnedFd, IoErrorIdentityV1> {
    // SAFETY: the mask is initialized; -1 requests a new owned descriptor.
    let fd = unsafe { libc::signalfd(-1, &mask(signals), libc::SFD_NONBLOCK | libc::SFD_CLOEXEC) };
    if fd < 0 {
        return Err(crate::io_error_identity_v1(&io::Error::last_os_error()));
    }
    // SAFETY: signalfd returned a new descriptor.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

fn read_signal(fd: BorrowedFd<'_>) -> io::Result<Option<libc::signalfd_siginfo>> {
    let mut info = MaybeUninit::<libc::signalfd_siginfo>::uninit();
    let size = size_of::<libc::signalfd_siginfo>();
    // SAFETY: the descriptor is borrowed and info can hold exactly one record.
    let n = unsafe { libc::read(fd.as_raw_fd(), info.as_mut_ptr().cast(), size) };
    if n < 0 {
        let error = io::Error::last_os_error();
        return match error.raw_os_error() {
            Some(code) if code == libc::EAGAIN || code == libc::EWOULDBLOCK => Ok(None),
            _ => Err(error),
        };
    }
    if n as usize != size {
        return Err(io::ErrorKind::InvalidData.into());
    }
    // SAFETY: a full record was written and signalfd_siginfo has no invalid bit patterns.
    Ok(Some(unsafe { info.assume_init() }))
}

pub(super) fn take(owner: &SignalClaimOwnerV1) -> Result<Option<SignalV1>, SemanticErrorV1> {
    debug_assert_eq!(owner.thread, tid());
    match read_signal(owner.as_fd()) {
        Ok(None) => Ok(None),
        Ok(Some(info)) => SignalV1::ALL
            .into_iter()
            .find(|s| s.to_raw() as u32 == info.ssi_signo && owner.claimed & s.bit() != 0)
            .map(Some)
            .ok_or(SemanticErrorV1::Resource(ResourceErrorV1::InvalidBounds)),
        Err(error) if error.kind() == io::ErrorKind::InvalidData => {
            Err(SemanticErrorV1::Resource(ResourceErrorV1::InvalidBounds))
        }
        Err(error) => Err(SemanticErrorV1::Io(crate::io_error_identity_v1(&error))),
    }
}

impl Drop for SignalClaimOwnerV1 {
    fn drop(&mut self) {
        debug_assert_eq!(self.thread, tid());
        let fence = FENCE.get();
        if let Some(fence) = fence {
            let claimed: Vec<libc::c_int> = SignalV1::ALL
                .iter()
                .filter(|s| self.claimed & s.bit() != 0)
                .map(|s| s.to_raw())
                .collect();
            (fence.begin)(&claimed);
        }
        loop {
            match read_signal(self.as_fd()) {
                Ok(Some(_)) => continue,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                _ => break,
            }
        }
        drop(self.fd.take());
        if let Some(fence) = fence {
            (fence.complete)();
        }
        if self.added != 0 {
            let rc = thread_mask(libc::SIG_UNBLOCK, Some(&mask(self.added)));
            debug_assert!(rc.is_ok(), "valid signal mask must unblock: {rc:?}");
        }
        let mut registry = registry();
        registry.claimed &= !self.claimed;
        registry.added &= !self.added;
        for s in SignalV1::ALL {
            if self.added & s.bit() != 0 {
                registry.added_by[usize::from(s.index())] = None;
            }
        }
    }
}

impl ResourceTableV1 {
    pub(super) fn signal_claim_owner(
        &self,
        claim: ResourceTokenV1,
        bindings: &mut Vec<(ResourceBindingRole, ResourceTraceIdentityV1)>,
    ) -> Result<&SignalClaimOwnerV1, SemanticErrorV1> {
        let (owner, identity, _) = self
            .typed_owner(claim, ResourceKindV1::SignalClaim)
            .map_err(SemanticErrorV1::Resource)?;
        let ResourceOwnerV1::SignalClaim(owner) = owner else {
            unreachable!("validated signal claim kind")
        };
        bindings.push((ResourceBindingRole::Target, identity));
        Ok(owner)
    }
}
