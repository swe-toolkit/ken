//! Linux readiness leaves and the §1.16 wait/registration policy.

#![allow(unsafe_code)]

use super::*;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd};

type Registrations = std::collections::BTreeMap<u16, ReadinessRegistrationV1>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ReadinessInterestV1 {
    Readable = 0,
    Writable = 1,
    PeerClosed = 2,
    ChildExited = 3,
}

impl ReadinessInterestV1 {
    pub fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            0 => Self::Readable,
            1 => Self::Writable,
            2 => Self::PeerClosed,
            3 => Self::ChildExited,
            _ => return None,
        })
    }

    fn bit(self) -> u32 {
        (match self {
            Self::Readable | Self::ChildExited => libc::EPOLLIN,
            Self::Writable => libc::EPOLLOUT,
            Self::PeerClosed => libc::EPOLLRDHUP,
        }) as u32
    }

    fn report_mask(self) -> u32 {
        // ERR/HUP are always delivered by epoll. There is no deterministic
        // loopback witness for ERR alone on listener or peer-closure interest.
        self.bit() | (libc::EPOLLERR | libc::EPOLLHUP) as u32
    }

    fn check_fit(self, kind: ResourceKindV1) -> Result<(), SemanticErrorV1> {
        use ResourceKindV1 as K;
        let fits = match kind {
            K::SocketStream => matches!(self, Self::Readable | Self::Writable | Self::PeerClosed),
            K::SocketListener | K::EventCounter | K::MonotonicTimer | K::SignalClaim => self == Self::Readable,
            K::ChildProcess => self == Self::ChildExited,
            K::SocketDatagram => matches!(self, Self::Readable | Self::Writable),
            K::PipeRead => matches!(self, Self::Readable | Self::PeerClosed),
            K::PipeWrite => self == Self::Writable,
            K::FsHandle | K::Buffer | K::Mapping | K::SpawnPlan | K::ReadinessSet => {
                return Err(SemanticErrorV1::Io(IoErrorIdentityV1::Unsupported));
            }
        };
        if fits {
            Ok(())
        } else {
            Err(SemanticErrorV1::Io(IoErrorIdentityV1::InvalidInput))
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ReadinessModeV1 {
    LevelTriggered = 0,
    EdgeTriggered = 1,
    OneShot = 2,
}

impl ReadinessModeV1 {
    pub fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            0 => Self::LevelTriggered,
            1 => Self::EdgeTriggered,
            2 => Self::OneShot,
            _ => return None,
        })
    }

    fn check_fit(self, kind: ResourceKindV1) -> Result<(), SemanticErrorV1> {
        use ResourceKindV1 as K;
        if self == Self::LevelTriggered
            || matches!(
                kind,
                K::SocketStream | K::SocketListener | K::SocketDatagram | K::EventCounter | K::MonotonicTimer | K::SignalClaim
            )
        {
            Ok(())
        } else {
            Err(SemanticErrorV1::Io(IoErrorIdentityV1::InvalidInput))
        }
    }

    fn mask(self) -> u32 {
        match self {
            Self::LevelTriggered => 0,
            Self::EdgeTriggered => libc::EPOLLET as u32,
            Self::OneShot => libc::EPOLLONESHOT as u32,
        }
    }
}

/// Synchronous descriptor operation at the readiness backend boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadinessControlV1 {
    Add(u16, ReadinessInterestV1, ReadinessModeV1),
    Delete,
    Rearm(u16, ReadinessInterestV1),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadinessEventV1 {
    MemberReady(u16, ReadinessInterestV1),
    MemberReleased(u16),
}

impl ReadinessEventV1 {
    pub fn tag(self) -> u16 {
        match self {
            Self::MemberReady(tag, _) | Self::MemberReleased(tag) => tag,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadinessOutcomeV1 {
    Ready(ReadinessEventV1, Vec<ReadinessEventV1>),
    Expired,
}

impl ReadinessOutcomeV1 {
    fn from_sorted(mut events: impl Iterator<Item = ReadinessEventV1>) -> Self {
        match events.next() {
            Some(head) => Self::Ready(head, events.collect()),
            None => Self::Expired,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ReadinessRegistrationV1 {
    member: ResourceTokenV1,
    identity: ResourceTraceIdentityV1,
    kind: ResourceKindV1,
    interest: ReadinessInterestV1,
    mode: ReadinessModeV1,
    installed: bool,
}

fn last_io() -> IoErrorIdentityV1 {
    io_error_identity_v1(&io::Error::last_os_error())
}

pub(super) fn open() -> Result<OwnedFd, IoErrorIdentityV1> {
    // SAFETY: no pointer arguments; a successful result transfers a new fd.
    let fd = unsafe { libc::epoll_create1(libc::EPOLL_CLOEXEC) };
    if fd < 0 {
        return Err(last_io());
    }
    // SAFETY: the successful call above returned a fresh owned descriptor.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

pub(super) fn control(
    epoll: BorrowedFd<'_>,
    member: BorrowedFd<'_>,
    action: ReadinessControlV1,
) -> Result<(), IoErrorIdentityV1> {
    let mut event = libc::epoll_event { events: 0, u64: 0 };
    let op = match action {
        ReadinessControlV1::Add(tag, interest, mode) => {
            event.events = interest.bit() | mode.mask();
            event.u64 = u64::from(tag);
            libc::EPOLL_CTL_ADD
        }
        ReadinessControlV1::Delete => libc::EPOLL_CTL_DEL,
        ReadinessControlV1::Rearm(tag, interest) => {
            event.events = interest.bit() | ReadinessModeV1::OneShot.mask();
            event.u64 = u64::from(tag);
            libc::EPOLL_CTL_MOD
        }
    };
    // SAFETY: both fds are borrowed for this call; event is live and writable.
    let result = unsafe { libc::epoll_ctl(epoll.as_raw_fd(), op, member.as_raw_fd(), &mut event) };
    if result < 0 {
        return Err(last_io());
    }
    Ok(())
}

pub(super) fn poll(
    epoll: BorrowedFd<'_>,
    maxevents: usize,
    timeout: i32,
) -> Result<Vec<(u64, u32)>, IoErrorIdentityV1> {
    let mut events = vec![libc::epoll_event { events: 0, u64: 0 }; maxevents];
    // SAFETY: the buffer is writable for maxevents elements, and no pointer
    // escapes. maxevents is in 1..=65536 by the unique UInt16 tag bound.
    let count = unsafe {
        libc::epoll_wait(
            epoll.as_raw_fd(),
            events.as_mut_ptr(),
            maxevents as i32,
            timeout,
        )
    };
    if count < 0 {
        return Err(last_io());
    }
    events.truncate(count as usize);
    Ok(events
        .into_iter()
        .map(|event| (event.u64, event.events))
        .collect())
}

fn member_fd(owner: &ResourceOwnerV1) -> Option<BorrowedFd<'_>> {
    match owner {
        ResourceOwnerV1::SocketListener { fd, .. } | ResourceOwnerV1::SocketStream { fd, .. } => {
            Some(fd.as_fd())
        }
        ResourceOwnerV1::SocketDatagram { socket, .. } => Some(socket.readiness_fd()),
        ResourceOwnerV1::Child(child) => child.process.readiness_pidfd(),
        ResourceOwnerV1::PipeRead(fd) | ResourceOwnerV1::PipeWrite(fd) | ResourceOwnerV1::EventCounter(fd)
        | ResourceOwnerV1::MonotonicTimer(fd) => Some(fd.as_fd()),
        ResourceOwnerV1::SignalClaim(owner) => Some(owner.as_fd()),
        ResourceOwnerV1::FsHandle(_)
        | ResourceOwnerV1::Directory { .. }
        | ResourceOwnerV1::DirectoryGrant(_)
        | ResourceOwnerV1::Buffer(_)
        | ResourceOwnerV1::Mapping(_)
        | ResourceOwnerV1::SpawnPlan(_)
        | ResourceOwnerV1::ReadinessSet { .. } => None,
    }
}

fn known_exit(owner: &ResourceOwnerV1, interest: ReadinessInterestV1) -> bool {
    interest == ReadinessInterestV1::ChildExited
        && matches!(owner, ResourceOwnerV1::Child(child) if child.process.readiness_exit_known())
}

impl ResourceTableV1 {
    pub(super) fn readiness_open(
        &mut self,
        backend: &mut impl HostEffectBackendV1,
    ) -> Result<(ResourceTokenV1, ResourceTraceIdentityV1), SemanticErrorV1> {
        let epoll = backend.readiness_open().map_err(SemanticErrorV1::Io)?;
        Ok(self.insert_owner(
            ResourceOwnerV1::ReadinessSet {
                epoll,
                registrations: Registrations::new(),
            },
            ResourceKindV1::ReadinessSet,
            crate::RightSet::NONE,
            None,
        ))
    }

    fn readiness_set(
        &self,
        token: ResourceTokenV1,
    ) -> Result<(&OwnedFd, &Registrations, ResourceTraceIdentityV1), SemanticErrorV1> {
        let (owner, identity, _) = self
            .typed_owner(token, ResourceKindV1::ReadinessSet)
            .map_err(SemanticErrorV1::Resource)?;
        let ResourceOwnerV1::ReadinessSet {
            epoll,
            registrations,
        } = owner
        else {
            unreachable!("validated readiness set kind")
        };
        Ok((epoll, registrations, identity))
    }

    fn readiness_registrations_mut(&mut self, token: ResourceTokenV1) -> &mut Registrations {
        let (owner, _, _) = self
            .typed_owner_mut(token, ResourceKindV1::ReadinessSet)
            .expect("set validated before its synchronous operation");
        let ResourceOwnerV1::ReadinessSet { registrations, .. } = owner else {
            unreachable!("validated readiness set kind")
        };
        registrations
    }

    pub(super) fn readiness_register(
        &mut self,
        backend: &mut impl HostEffectBackendV1,
        set: ResourceTokenV1,
        registration: ReadinessRegistrationInput,
        bindings: &mut Vec<(ResourceBindingRole, ResourceTraceIdentityV1)>,
    ) -> Result<(), SemanticErrorV1> {
        let ReadinessRegistrationInput {
            member,
            kind,
            interest,
            mode,
            tag,
        } = registration;
        // Dispatch already admitted both tokens through the ordinary lease path.
        let (epoll, registrations, set_identity) = self.readiness_set(set)?;
        let (owner, identity, _) = self
            .typed_owner(member, kind)
            .map_err(SemanticErrorV1::Resource)?;
        bindings.push((ResourceBindingRole::Target, set_identity));
        interest.check_fit(kind)?;
        mode.check_fit(kind)?;
        bindings.push((ResourceBindingRole::Member, identity));
        if registrations.contains_key(&tag) || registrations.values().any(|r| r.member == member) {
            return Err(SemanticErrorV1::Io(IoErrorIdentityV1::AlreadyExists));
        }
        let installed = !known_exit(owner, interest);
        if installed {
            let fd = member_fd(owner).expect("registrable live member has a descriptor");
            backend
                .readiness_control(
                    epoll.as_fd(),
                    fd,
                    ReadinessControlV1::Add(tag, interest, mode),
                )
                .map_err(SemanticErrorV1::Io)?;
        }
        self.readiness_registrations_mut(set).insert(
            tag,
            ReadinessRegistrationV1 {
                member,
                identity,
                kind,
                interest,
                mode,
                installed,
            },
        );
        Ok(())
    }

    fn live_readiness_member(&self, reg: &ReadinessRegistrationV1) -> Option<&ResourceOwnerV1> {
        let (owner, identity, _) = self.typed_owner(reg.member, reg.kind).ok()?;
        debug_assert_eq!(identity, reg.identity);
        Some(owner)
    }

    pub(super) fn readiness_deregister(
        &mut self,
        backend: &mut impl HostEffectBackendV1,
        set: ResourceTokenV1,
        tag: u16,
        bindings: &mut Vec<(ResourceBindingRole, ResourceTraceIdentityV1)>,
    ) -> Result<(), SemanticErrorV1> {
        let (epoll, registrations, identity) = self.readiness_set(set)?;
        bindings.push((ResourceBindingRole::Target, identity));
        let registration = registrations
            .get(&tag)
            .ok_or(SemanticErrorV1::Io(IoErrorIdentityV1::NotFound))?;
        if let Some(fd) = self
            .live_readiness_member(registration)
            .filter(|_| registration.installed)
            .and_then(member_fd)
        {
            backend
                .readiness_control(epoll.as_fd(), fd, ReadinessControlV1::Delete)
                .map_err(SemanticErrorV1::Io)?;
        }
        self.readiness_registrations_mut(set).remove(&tag);
        Ok(())
    }

    pub(super) fn readiness_rearm(
        &mut self,
        backend: &mut impl HostEffectBackendV1,
        revocation: &crate::RevocationDomain,
        set: ResourceTokenV1,
        tag: u16,
        bindings: &mut Vec<(ResourceBindingRole, ResourceTraceIdentityV1)>,
    ) -> Result<(), SemanticErrorV1> {
        let (_, registrations, identity) = self.readiness_set(set)?;
        bindings.push((ResourceBindingRole::Target, identity));
        let registration = *registrations
            .get(&tag)
            .ok_or(SemanticErrorV1::Io(IoErrorIdentityV1::NotFound))?;
        if registration.mode != ReadinessModeV1::OneShot {
            return Err(SemanticErrorV1::Io(IoErrorIdentityV1::InvalidInput));
        }
        if self.live_readiness_member(&registration).is_none() {
            return Ok(());
        }
        let lease = self.admit_resources(revocation, &[registration.member])?;
        let (epoll, _, _) = self.readiness_set(set).expect("set remains leased");
        let fd = self
            .live_readiness_member(&registration)
            .and_then(member_fd)
            .expect("live one-shot member has a descriptor");
        let result = backend
            .readiness_control(
                epoll.as_fd(),
                fd,
                ReadinessControlV1::Rearm(tag, registration.interest),
            )
            .map_err(SemanticErrorV1::Io);
        assert!(
            self.finish_admission(lease).is_empty(),
            "synchronous readiness borrow"
        );
        result
    }

    pub(super) fn readiness_wait(
        &mut self,
        backend: &mut impl HostEffectBackendV1,
        revocation: &crate::RevocationDomain,
        set: ResourceTokenV1,
        deadline: Option<u64>,
        bindings: &mut Vec<(ResourceBindingRole, ResourceTraceIdentityV1)>,
    ) -> Result<ReadinessOutcomeV1, SemanticErrorV1> {
        let (_, registrations, identity) = self.readiness_set(set)?;
        bindings.push((ResourceBindingRole::Target, identity));
        let deadline = deadline.ok_or(SemanticErrorV1::Io(IoErrorIdentityV1::InvalidInput))?;
        let mut events = Vec::new();
        let mut live = Vec::new();
        for (&tag, reg) in registrations {
            if let Some(owner) = self.live_readiness_member(reg) {
                live.push(reg.member);
                if known_exit(owner, reg.interest) {
                    events.push(ReadinessEventV1::MemberReady(tag, reg.interest));
                }
            } else {
                events.push(ReadinessEventV1::MemberReleased(tag));
            }
        }
        // Classification does not mutate the set. Known-exit children remain
        // live for admission even though they need no poll.
        let lease = self.admit_resources(revocation, &live)?;
        let result = if events.is_empty() {
            // Reborrow after lease acquisition; neither result branch may
            // return early past finish_admission.
            let (epoll, registrations, _) = self.readiness_set(set).expect("set remains leased");
            wait(backend, epoll.as_fd(), registrations, deadline).map_err(SemanticErrorV1::Io)
        } else {
            let registrations = self.readiness_registrations_mut(set);
            for event in &events {
                if let ReadinessEventV1::MemberReleased(tag) = event {
                    registrations.remove(tag);
                }
            }
            Ok(ReadinessOutcomeV1::from_sorted(events.into_iter()))
        };
        assert!(
            self.finish_admission(lease).is_empty(),
            "synchronous readiness borrow"
        );
        result
    }
}

pub(super) struct ReadinessRegistrationInput {
    pub member: ResourceTokenV1,
    pub kind: ResourceKindV1,
    pub interest: ReadinessInterestV1,
    pub mode: ReadinessModeV1,
    pub tag: u16,
}

fn wait(
    backend: &mut impl HostEffectBackendV1,
    epoll: BorrowedFd<'_>,
    registrations: &Registrations,
    deadline: u64,
) -> Result<ReadinessOutcomeV1, IoErrorIdentityV1> {
    let deadline = u128::from(deadline);
    let mut now = monotonic_nanoseconds_v1();
    loop {
        let timeout = deadline
            .saturating_sub(now)
            .div_ceil(1_000_000)
            .min(i32::MAX as u128) as i32;
        let mut ready = std::collections::BTreeMap::new();
        for (tag, mask) in backend.readiness_poll(epoll, registrations.len().max(1), timeout)? {
            let Ok(tag) = u16::try_from(tag) else {
                continue;
            };
            if let Some(reg) = registrations.get(&tag) {
                if mask & reg.interest.report_mask() != 0 {
                    ready.insert(tag, reg.interest);
                }
            }
        }
        if !ready.is_empty() {
            return Ok(ReadinessOutcomeV1::from_sorted(ready.into_iter().map(
                |(tag, interest)| ReadinessEventV1::MemberReady(tag, interest),
            )));
        }
        // An initially expired deadline still polls once; after a timed wait,
        // reaching the deadline never permits a second zero-timeout poll.
        if timeout == 0 {
            return Ok(ReadinessOutcomeV1::Expired);
        }
        now = monotonic_nanoseconds_v1();
        if now >= deadline {
            return Ok(ReadinessOutcomeV1::Expired);
        }
    }
}
