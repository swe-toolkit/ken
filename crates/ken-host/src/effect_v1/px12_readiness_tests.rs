//! §1.16 host witnesses, including refusal order and the syscall boundary.

use super::*;
use crate::RevocationDomain;
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, BorrowedFd, FromRawFd, OwnedFd};
use std::os::unix::net::UnixStream;

#[derive(Default)]
struct CountingBackend {
    controls: usize,
    counter_transfers: usize,
    timer_calls: usize,
    signal_opens: usize,
    last_control: Option<ReadinessControlV1>,
    rearm_failure: Option<IoErrorIdentityV1>,
    timeouts: Vec<i32>,
}

impl HostEffectBackendV1 for CountingBackend {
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
    fn event_counter_add(
        &mut self,
        counter: BorrowedFd<'_>,
        amount: u64,
    ) -> Result<Option<()>, SemanticErrorV1> {
        self.counter_transfers += 1;
        event_counter::add(counter, amount)
    }
    fn event_counter_take(
        &mut self,
        counter: BorrowedFd<'_>,
    ) -> Result<Option<u64>, SemanticErrorV1> {
        self.counter_transfers += 1;
        event_counter::take(counter)
    }
    fn monotonic_timer_arm(
        &mut self, fd: BorrowedFd<'_>, first: u64, period: Option<u64>,
    ) -> Result<(), IoErrorIdentityV1> {
        self.timer_calls += 1;
        timer::arm(fd, first, period)
    }
    fn monotonic_timer_disarm(&mut self, fd: BorrowedFd<'_>) -> Result<(), IoErrorIdentityV1> {
        self.timer_calls += 1;
        timer::disarm(fd)
    }
    fn monotonic_timer_take(&mut self, fd: BorrowedFd<'_>) -> Result<Option<u64>, SemanticErrorV1> {
        self.timer_calls += 1;
        timer::take(fd)
    }
    fn signal_claim_create_fd(&mut self, signals: u8) -> Result<OwnedFd, IoErrorIdentityV1> {
        self.signal_opens += 1;
        signal::create_fd(signals)
    }
    fn readiness_control(
        &mut self,
        epoll: BorrowedFd<'_>,
        member: BorrowedFd<'_>,
        action: ReadinessControlV1,
    ) -> Result<(), IoErrorIdentityV1> {
        self.controls += 1;
        self.last_control = Some(action);
        if let (ReadinessControlV1::Rearm(..), Some(error)) = (action, self.rearm_failure) {
            return Err(error);
        }
        readiness::control(epoll, member, action)
    }
    fn readiness_poll(
        &mut self,
        epoll: BorrowedFd<'_>,
        maxevents: usize,
        timeout: i32,
    ) -> Result<Vec<(u64, u32)>, IoErrorIdentityV1> {
        self.timeouts.push(timeout);
        readiness::poll(epoll, maxevents, timeout)
    }
}

#[derive(Default)]
struct Harness {
    backend: CountingBackend,
    capabilities: CapabilityTableV1,
    revocation: RevocationDomain,
    resources: ResourceTableV1,
}

impl Harness {
    fn dispatch(
        &mut self,
        op: HostOpV1,
        input: ResourceInputsV1,
        req: CanonicalRequestV1,
    ) -> HostDispatchReplyV1 {
        dispatch_host_op_v1(
            &mut self.backend,
            &self.capabilities,
            &self.revocation,
            &mut self.resources,
            op,
            None,
            input,
            &req,
        )
        .unwrap()
    }

    fn open(&mut self) -> ResourceTokenV1 {
        let reply = self.dispatch(
            HostOpV1::ReadinessOpen,
            ResourceInputsV1::None,
            CanonicalRequestV1::ReadinessOpen,
        );
        assert!(matches!(
            reply.outcome,
            CanonicalOutcomeV1::Success(CanonicalReplyV1::ResourceAcquired {
                resource_kind: ResourceKindV1::ReadinessSet,
                ..
            })
        ));
        reply.resource_token.unwrap()
    }

    fn grant(&mut self) -> CapabilityGrantV1 {
        CapabilityGrantV1::mint_root(
            CapabilityTraceIdentity("px12:test".into()),
            crate::Cap::mint(crate::AUTH_FULL_ACCESS, "FS")
                .with_declared_net_grant(&[crate::NetClassV1::Loopback]),
            &mut self.revocation,
        )
    }

    fn stream(&mut self, grant: &CapabilityGrantV1) -> (ResourceTokenV1, UnixStream) {
        let (receiver, sender) = UnixStream::pair().unwrap();
        let (token, _) = self.resources.insert_socket(
            receiver.into(),
            ResourceKindV1::SocketStream,
            grant.revocation_node,
            None,
            crate::SocketFamilyV1::Unix,
        );
        (token, sender)
    }

    fn register(
        &mut self,
        set: ResourceTokenV1,
        member: ResourceTokenV1,
        kind: ResourceKindV1,
        interest: ReadinessInterestV1,
        tag: u16,
    ) -> CanonicalOutcomeV1 {
        self.register_mode(
            set,
            member,
            kind,
            interest,
            ReadinessModeV1::LevelTriggered,
            tag,
        )
        .outcome
    }

    fn register_mode(
        &mut self,
        set: ResourceTokenV1,
        member: ResourceTokenV1,
        kind: ResourceKindV1,
        interest: ReadinessInterestV1,
        mode: ReadinessModeV1,
        tag: u16,
    ) -> HostDispatchReplyV1 {
        self.dispatch(
            HostOpV1::ReadinessRegister,
            ResourceInputsV1::ReadinessMember { set, member },
            CanonicalRequestV1::ReadinessRegister {
                kind,
                interest,
                mode,
                tag,
            },
        )
    }

    fn rearm(&mut self, set: ResourceTokenV1, tag: u16) -> HostDispatchReplyV1 {
        self.dispatch(
            HostOpV1::ReadinessRearm,
            ResourceInputsV1::Target(set),
            CanonicalRequestV1::ReadinessRearm { tag },
        )
    }

    fn deregister(&mut self, set: ResourceTokenV1, tag: u16) -> CanonicalOutcomeV1 {
        self.dispatch(
            HostOpV1::ReadinessDeregister,
            ResourceInputsV1::Target(set),
            CanonicalRequestV1::ReadinessDeregister { tag },
        )
        .outcome
    }

    fn wait(&mut self, set: ResourceTokenV1, deadline: Option<u64>) -> CanonicalOutcomeV1 {
        self.dispatch(
            HostOpV1::ReadinessWait,
            ResourceInputsV1::Target(set),
            CanonicalRequestV1::ReadinessWait { deadline },
        )
        .outcome
    }

    fn release(&mut self, token: ResourceTokenV1) {
        assert!(matches!(
            self.dispatch(
                HostOpV1::ResourceRelease,
                ResourceInputsV1::Target(token),
                CanonicalRequestV1::ResourceRelease
            )
            .outcome,
            CanonicalOutcomeV1::Success(CanonicalReplyV1::ResourceSettlement(_))
        ));
    }
}

fn ok(reply: CanonicalReplyV1) -> CanonicalOutcomeV1 {
    CanonicalOutcomeV1::Success(reply)
}
fn io(cause: IoErrorIdentityV1) -> CanonicalOutcomeV1 {
    CanonicalOutcomeV1::Error(SemanticErrorV1::Io(cause))
}
fn ready(head: ReadinessEventV1, tail: Vec<ReadinessEventV1>) -> CanonicalOutcomeV1 {
    ok(CanonicalReplyV1::Readiness(ReadinessOutcomeV1::Ready(
        head, tail,
    )))
}
fn expired() -> CanonicalOutcomeV1 {
    ok(CanonicalReplyV1::Readiness(ReadinessOutcomeV1::Expired))
}

#[allow(unsafe_code)]
fn blocking_pipe() -> (OwnedFd, OwnedFd) {
    let mut fds = [-1; 2];
    // SAFETY: pipe2 writes two slots; success transfers ownership of both fds.
    assert_eq!(unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) }, 0);
    unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) }
}

fn pipe_close_deadline() -> Option<u64> {
    // Concurrent spawn tests can temporarily inherit CLOEXEC descriptors
    // between fork and exec. Allow the last kernel reference to close.
    Some(u64::try_from(monotonic_nanoseconds_v1() + 5_000_000_000).unwrap())
}

fn pipe_owner(h: &mut Harness, owner: ResourceOwnerV1, kind: ResourceKindV1) -> ResourceTokenV1 {
    let grant = h.grant();
    h.resources
        .insert_owner(
            owner,
            kind,
            crate::RightSet::NONE,
            Some(grant.revocation_node),
        )
        .0
}

fn assert_pipe_mode_misfit(
    kind: ResourceKindV1,
    interest: ReadinessInterestV1,
    mode: ReadinessModeV1,
) {
    use ResourceBindingRole::{Member, Target};
    let mut h = Harness::default();
    let set = h.open();
    let (_, set_id, _) = h
        .resources
        .typed_owner(set, ResourceKindV1::ReadinessSet)
        .unwrap();
    let (reader, writer) = blocking_pipe();
    let (owner, _peer) = match kind {
        ResourceKindV1::PipeRead => (ResourceOwnerV1::PipeRead(reader), writer),
        ResourceKindV1::PipeWrite => (ResourceOwnerV1::PipeWrite(writer), reader),
        _ => unreachable!("pipe test requires a pipe kind"),
    };
    let pipe = pipe_owner(&mut h, owner, kind);
    let (_, pipe_id, _) = h.resources.typed_owner(pipe, kind).unwrap();

    let refusal = h.register_mode(set, pipe, kind, interest, mode, 1);
    assert_eq!(refusal.outcome, io(IoErrorIdentityV1::InvalidInput));
    assert_eq!(refusal.resource_bindings, [(Target, set_id)]);
    assert_eq!(h.backend.controls, 0);

    let level = h.register_mode(
        set,
        pipe,
        kind,
        interest,
        ReadinessModeV1::LevelTriggered,
        1,
    );
    assert_eq!(level.outcome, ok(CanonicalReplyV1::Unit));
    assert_eq!(
        level.resource_bindings,
        [(Target, set_id), (Member, pipe_id)]
    );
    assert_eq!(h.backend.controls, 1);
}

// Durable invariants under the current mode contract. MEASURED: exact
// replies, bindings and backend control counts on a real admitted pipe,
// changing only mode for the same set/member/interest/tag. CLAIMED: these
// modes are refused before Member binding or epoll. GAP: host dispatch only;
// the landed checked CLI pipe test separately witnesses interpreter admission.
#[test]
fn pipe_readable_edge_misfit_binds_only_set_before_control() {
    assert_pipe_mode_misfit(
        ResourceKindV1::PipeRead,
        ReadinessInterestV1::Readable,
        ReadinessModeV1::EdgeTriggered,
    );
}

#[test]
fn pipe_peer_closed_one_shot_misfit_binds_only_set_before_control() {
    assert_pipe_mode_misfit(
        ResourceKindV1::PipeRead,
        ReadinessInterestV1::PeerClosed,
        ReadinessModeV1::OneShot,
    );
}

#[test]
fn pipe_writable_edge_misfit_binds_only_set_before_control() {
    assert_pipe_mode_misfit(
        ResourceKindV1::PipeWrite,
        ReadinessInterestV1::Writable,
        ReadinessModeV1::EdgeTriggered,
    );
}

/// Durable invariant. MEASURED: a real pipe goes from idle to readable to
/// released exactly once. CLAIMED: live readiness and release are distinct.
/// GAP: the CLI row takes the pipe from a child instead of injecting an fd.
#[test]
fn pipe_readable_reports_data_and_retires_after_release() {
    use ReadinessInterestV1::Readable;
    let mut h = Harness::default();
    let set = h.open();
    let (r, w) = blocking_pipe();
    let pipe = pipe_owner(
        &mut h,
        ResourceOwnerV1::PipeRead(r),
        ResourceKindV1::PipeRead,
    );
    assert_eq!(
        h.register(set, pipe, ResourceKindV1::PipeRead, Readable, 1),
        ok(CanonicalReplyV1::Unit)
    );
    assert_eq!(h.wait(set, Some(0)), expired());
    let mut writer = File::from(w);
    writer.write_all(b"x").unwrap();
    assert_eq!(
        h.wait(set, Some(0)),
        ready(ReadinessEventV1::MemberReady(1, Readable), vec![])
    );
    h.release(pipe);
    assert_eq!(
        h.wait(set, Some(0)),
        ready(ReadinessEventV1::MemberReleased(1), vec![])
    );
    assert_eq!(h.wait(set, Some(0)), expired());
    assert_eq!(h.deregister(set, 1), io(IoErrorIdentityV1::NotFound));
    drop(writer);
}

/// Durable invariant. MEASURED: the same queued byte is not a peer-closed
/// event with a live writer, but closing the writer makes the tag ready.
/// CLAIMED: data alone does not report pipe writer closure. GAP: one writer.
#[test]
fn pipe_peer_closed_reports_writer_hangup_not_data() {
    use ReadinessInterestV1::PeerClosed;
    let mut h = Harness::default();
    let set = h.open();
    let (r, w) = blocking_pipe();
    let pipe = pipe_owner(
        &mut h,
        ResourceOwnerV1::PipeRead(r),
        ResourceKindV1::PipeRead,
    );
    assert_eq!(
        h.register(set, pipe, ResourceKindV1::PipeRead, PeerClosed, 2),
        ok(CanonicalReplyV1::Unit)
    );
    let mut writer = File::from(w);
    writer.write_all(b"x").unwrap();
    assert_eq!(h.wait(set, Some(0)), expired(), "data alone");
    drop(writer);
    assert_eq!(
        h.wait(set, pipe_close_deadline()),
        ready(ReadinessEventV1::MemberReady(2, PeerClosed), vec![])
    );
}

/// Durable invariant. MEASURED: each writable wait at a free slot allows a
/// blocking 4096-byte transfer; a full pipe expires even after a one-byte
/// drain, then a full page of drain restores writable. CLAIMED: this span
/// fits after writable. GAP: isolated writer, no concurrent capacity use.
#[test]
#[allow(unsafe_code)]
fn pipe_writable_completes_bounded_writes_until_full_and_after_page_drain() {
    const SPAN: usize = 4096;
    use ReadinessInterestV1::Writable;
    let mut h = Harness::default();
    let set = h.open();
    let (r, w) = blocking_pipe();
    // SAFETY: w is a live pipe, and these queries have no pointer operands.
    let capacity = unsafe { libc::fcntl(w.as_raw_fd(), libc::F_GETPIPE_SZ) };
    let page_size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    let capacity = usize::try_from(capacity).unwrap();
    let page = usize::try_from(page_size).unwrap();
    assert!(page >= SPAN && page % SPAN == 0 && capacity >= page && capacity % page == 0);
    let pipe = pipe_owner(
        &mut h,
        ResourceOwnerV1::PipeWrite(w),
        ResourceKindV1::PipeWrite,
    );
    assert_eq!(
        h.register(set, pipe, ResourceKindV1::PipeWrite, Writable, 3),
        ok(CanonicalReplyV1::Unit)
    );
    let (buffer, _) = h.resources.insert_buffer(SPAN as u64).unwrap();
    let (owner, _, _) = h
        .resources
        .typed_owner_mut(buffer, ResourceKindV1::Buffer)
        .unwrap();
    let ResourceOwnerV1::Buffer(region) = owner else {
        unreachable!("fresh buffer")
    };
    region.bytes.fill(b'x');
    region.install_window(0, SPAN);
    let write = |h: &mut Harness| {
        h.dispatch(
            HostOpV1::ResourceStreamWrite,
            ResourceInputsV1::FileBufferSpan {
                file: pipe,
                target_buffer: buffer,
                span_origin: buffer,
            },
            CanonicalRequestV1::ResourceStreamWrite {
                buffer_start: 0,
                length: SPAN as u64,
            },
        )
        .outcome
    };
    let wrote = ok(CanonicalReplyV1::WriteProgress(WriteProgressV1::Wrote(
        TransferCountV1::new(SPAN as u64, SPAN as u64).unwrap(),
    )));
    let writable = ready(ReadinessEventV1::MemberReady(3, Writable), vec![]);
    // Cap the fill independently of the oracle so a false Writable cannot
    // cause a blocking write to a known-full pipe. On larger-page kernels,
    // fill the remainder of each slot from its independently known capacity.
    for _ in 0..capacity / page {
        assert_eq!(h.wait(set, Some(0)), writable);
        for _ in 0..page / SPAN {
            assert_eq!(write(&mut h), wrote);
        }
    }
    assert_eq!(h.wait(set, Some(0)), expired(), "full pipe");
    let mut reader = File::from(r);
    let mut drained = vec![0; page];
    reader.read_exact(&mut drained[..1]).unwrap();
    assert_eq!(
        h.wait(set, Some(0)),
        expired(),
        "one byte is not a free page"
    );
    reader.read_exact(&mut drained[1..]).unwrap();
    assert_eq!(drained, vec![b'x'; page]);
    assert_eq!(h.wait(set, Some(0)), writable);
    assert_eq!(write(&mut h), wrote);
    drop(reader);
    assert_eq!(
        h.wait(set, pipe_close_deadline()),
        writable,
        "closed reader reports ERR"
    );
    assert_eq!(write(&mut h), io(IoErrorIdentityV1::BrokenPipe));
}

/// Durable invariant. MEASURED: admitted owners yield exact fit refusals
/// without reaching ctl; a valid registration reaches the same counter.
/// CLAIMED: fit is checked before epoll. GAP: public operands are checked
/// separately in the CLI target.
#[test]
fn pipe_interest_and_unsupported_kind_refusals_precede_epoll_control() {
    use ReadinessInterestV1::*;
    use ResourceKindV1 as Kind;
    let mut h = Harness::default();
    let grant = h.grant();
    let set = h.open();
    let (r, w) = blocking_pipe();
    let read = pipe_owner(&mut h, ResourceOwnerV1::PipeRead(r), Kind::PipeRead);
    let write = pipe_owner(&mut h, ResourceOwnerV1::PipeWrite(w), Kind::PipeWrite);
    for (token, kind, interest) in [
        (read, Kind::PipeRead, Writable),
        (read, Kind::PipeRead, ChildExited),
        (write, Kind::PipeWrite, Readable),
        (write, Kind::PipeWrite, PeerClosed),
        (write, Kind::PipeWrite, ChildExited),
    ] {
        assert_eq!(
            h.register(set, token, kind, interest, 1),
            io(IoErrorIdentityV1::InvalidInput),
            "{kind:?}/{interest:?}"
        );
    }
    let root = crate::open_root(&crate::RootPath::new("/dev").unwrap()).unwrap();
    let file = crate::open_resource_at_v1(
        &root,
        &crate::PathComponent::new(b"null").unwrap(),
        crate::OpenRequest::Read,
    )
    .unwrap();
    let (file, _) =
        h.resources
            .insert_fs_handle(file, crate::RightSet::NONE, grant.revocation_node);
    let (buffer, _) = h.resources.insert_buffer(1).unwrap();
    let region = MappingRegionV1::try_new_anonymous(4096, MappingProtectionV1::Writable).unwrap();
    let (mapping, _) = h.resources.insert_mapping(region, None).unwrap();
    let (plan, _) = h.resources.insert_plan(
        crate::SpawnPlanV1::new(b"/bin/true".to_vec()).unwrap(),
        grant.revocation_node,
    );
    let other_set = h.open();
    for (token, kind) in [
        (file, Kind::FsHandle),
        (buffer, Kind::Buffer),
        (mapping, Kind::Mapping),
        (plan, Kind::SpawnPlan),
        (other_set, Kind::ReadinessSet),
    ] {
        assert_eq!(
            h.register(set, token, kind, Readable, 1),
            io(IoErrorIdentityV1::Unsupported),
            "{kind:?}"
        );
    }
    assert_eq!(h.backend.controls, 0);
    assert_eq!(
        h.register(set, write, Kind::PipeWrite, Writable, 1),
        ok(CanonicalReplyV1::Unit)
    );
    assert_eq!(h.backend.controls, 1);
}

fn readable_stream(
    h: &mut Harness,
    mode: ReadinessModeV1,
) -> (ResourceTokenV1, ResourceTokenV1, UnixStream) {
    let grant = h.grant();
    let set = h.open();
    let (stream, peer) = h.stream(&grant);
    assert_eq!(
        h.register_mode(
            set,
            stream,
            ResourceKindV1::SocketStream,
            ReadinessInterestV1::Readable,
            mode,
            1
        )
        .outcome,
        ok(CanonicalReplyV1::Unit)
    );
    (set, stream, peer)
}

fn stream_readable() -> CanonicalOutcomeV1 {
    ready(
        ReadinessEventV1::MemberReady(1, ReadinessInterestV1::Readable),
        vec![],
    )
}

/// B1, durable invariant: two waits report the same undrained level.
#[test]
fn level_reports_again_without_draining() {
    let mut h = Harness::default();
    let (set, _, mut peer) = readable_stream(&mut h, ReadinessModeV1::LevelTriggered);
    peer.write_all(b"x").unwrap();
    assert_eq!(h.wait(set, Some(0)), stream_readable());
    assert_eq!(h.wait(set, Some(0)), stream_readable());
}

/// B2, durable invariant: partial drain does not restore an edge; an
/// arrival after drain-to-WouldBlock does. GAP: stream/readable only.
#[test]
fn edge_does_not_repeat_until_later_arrival() {
    let mut h = Harness::default();
    let (set, stream, mut peer) = readable_stream(&mut h, ReadinessModeV1::EdgeTriggered);
    peer.write_all(b"a").unwrap();
    peer.write_all(b"b").unwrap();
    assert_eq!(h.wait(set, Some(0)), stream_readable());
    let deadline = u64::try_from(monotonic_nanoseconds_v1()).unwrap() + 10_000_000;
    assert_eq!(
        h.wait(set, Some(deadline)),
        expired(),
        "undrained edge does not repeat"
    );
    let (ResourceOwnerV1::SocketStream { fd, .. }, _, _) = h
        .resources
        .typed_owner(stream, ResourceKindV1::SocketStream)
        .unwrap()
    else {
        unreachable!()
    };
    let mut byte = [0];
    assert_eq!(
        crate::net_v1::receive_nonblocking(fd, &mut byte).unwrap(),
        Some(1)
    );
    assert_eq!(byte, *b"a");
    assert_eq!(
        h.wait(set, Some(0)),
        expired(),
        "partial drain leaves no new edge"
    );
    let (ResourceOwnerV1::SocketStream { fd, .. }, _, _) = h
        .resources
        .typed_owner(stream, ResourceKindV1::SocketStream)
        .unwrap()
    else {
        unreachable!()
    };
    assert_eq!(
        crate::net_v1::receive_nonblocking(fd, &mut byte).unwrap(),
        Some(1)
    );
    assert_eq!(byte, *b"b");
    assert_eq!(
        crate::net_v1::receive_nonblocking(fd, &mut byte).unwrap(),
        None
    );
    peer.write_all(b"c").unwrap();
    assert_eq!(h.wait(set, Some(0)), stream_readable());
}

/// B3, durable invariant: new bytes cannot rearm one-shot, but MOD reports
/// the still-readable socket without draining it. GAP: no concurrent reader.
#[test]
fn one_shot_requires_rearm_even_after_new_arrival() {
    let mut h = Harness::default();
    let (set, _, mut peer) = readable_stream(&mut h, ReadinessModeV1::OneShot);
    peer.write_all(b"a").unwrap();
    assert_eq!(h.wait(set, Some(0)), stream_readable());
    peer.write_all(b"b").unwrap();
    assert_eq!(h.wait(set, Some(0)), expired(), "second wait before rearm");
    let (_, id, _) = h
        .resources
        .typed_owner(set, ResourceKindV1::ReadinessSet)
        .unwrap();
    for _ in 0..2 {
        let reply = h.rearm(set, 1);
        assert_eq!(reply.resource_bindings, [(ResourceBindingRole::Target, id)]);
        assert_eq!(reply.outcome, ok(CanonicalReplyV1::Unit));
    }
    assert_eq!(h.backend.controls, 3);
    assert_eq!(h.wait(set, Some(0)), stream_readable());
    assert_eq!(h.wait(set, Some(0)), expired());
}

/// B4, durable invariant: only a live, admitted one-shot reaches MOD;
/// releasing a fired member still produces exactly one release event.
#[test]
fn rearm_checks_mode_release_and_revocation_before_control() {
    let mut h = Harness::default();
    for mode in [
        ReadinessModeV1::LevelTriggered,
        ReadinessModeV1::EdgeTriggered,
    ] {
        let (set, _, _peer) = readable_stream(&mut h, mode);
        let before = h.backend.controls;
        let (_, id, _) = h
            .resources
            .typed_owner(set, ResourceKindV1::ReadinessSet)
            .unwrap();
        for (tag, error) in [
            (9, IoErrorIdentityV1::NotFound),
            (1, IoErrorIdentityV1::InvalidInput),
        ] {
            let reply = h.rearm(set, tag);
            assert_eq!(reply.outcome, io(error));
            assert_eq!(reply.resource_bindings, [(ResourceBindingRole::Target, id)]);
        }
        assert_eq!(h.backend.controls, before);
    }
    let grant = h.grant();
    let set = h.open();
    let (stream, mut peer) = h.stream(&grant);
    assert_eq!(
        h.register_mode(
            set,
            stream,
            ResourceKindV1::SocketStream,
            ReadinessInterestV1::Readable,
            ReadinessModeV1::OneShot,
            1
        )
        .outcome,
        ok(CanonicalReplyV1::Unit)
    );
    peer.write_all(b"x").unwrap();
    assert_eq!(h.wait(set, Some(0)), stream_readable());
    let (_, id, _) = h
        .resources
        .typed_owner(set, ResourceKindV1::ReadinessSet)
        .unwrap();
    let before = h.backend.controls;
    assert!(grant.revoke(&mut h.revocation));
    let reply = h.rearm(set, 1);
    assert_eq!(reply.outcome, io(IoErrorIdentityV1::Revoked));
    assert_eq!(reply.resource_bindings, [(ResourceBindingRole::Target, id)]);
    assert_eq!(h.backend.controls, before);

    let (set, stream, mut peer) = readable_stream(&mut h, ReadinessModeV1::OneShot);
    let before = h.backend.controls;
    h.backend.rearm_failure = Some(IoErrorIdentityV1::Interrupted);
    assert_eq!(h.rearm(set, 1).outcome, io(IoErrorIdentityV1::Interrupted));
    assert_eq!(h.backend.controls, before + 1);
    h.backend.rearm_failure = None;
    peer.write_all(b"x").unwrap();
    assert_eq!(h.wait(set, Some(0)), stream_readable());
    h.release(stream);
    let before = h.backend.controls;
    let (_, id, _) = h
        .resources
        .typed_owner(set, ResourceKindV1::ReadinessSet)
        .unwrap();
    let reply = h.rearm(set, 1);
    assert_eq!(reply.outcome, ok(CanonicalReplyV1::Unit));
    assert_eq!(reply.resource_bindings, [(ResourceBindingRole::Target, id)]);
    assert_eq!(
        h.wait(set, Some(0)),
        ready(ReadinessEventV1::MemberReleased(1), vec![])
    );
    assert_eq!(h.rearm(set, 1).outcome, io(IoErrorIdentityV1::NotFound));
    assert_eq!(h.backend.controls, before);
}

/// B5, durable invariant: non-level child modes refuse before binding the
/// member or calling epoll. The same live pidfd registers at Level.
#[test]
fn child_mode_misfit_binds_only_set_before_control() {
    let mut h = Harness::default();
    let grant = h.grant();
    let set = h.open();
    let (_, id, _) = h
        .resources
        .typed_owner(set, ResourceKindV1::ReadinessSet)
        .unwrap();
    let child = child_plan().spawn().unwrap();
    let (child, _) = h.resources.insert_child(child, grant.revocation_node);
    let kind = ResourceKindV1::ChildProcess;
    let interest = ReadinessInterestV1::ChildExited;
    for mode in [ReadinessModeV1::EdgeTriggered, ReadinessModeV1::OneShot] {
        let reply = h.register_mode(set, child, kind, interest, mode, 1);
        assert_eq!(reply.outcome, io(IoErrorIdentityV1::InvalidInput));
        assert_eq!(reply.resource_bindings, [(ResourceBindingRole::Target, id)]);
        assert_eq!(h.backend.controls, 0);
    }
    assert_eq!(
        h.register(set, child, kind, interest, 1),
        ok(CanonicalReplyV1::Unit)
    );
    assert_eq!(h.backend.controls, 1);
    h.release(child);
}

/// Durable invariant. MEASURED: zero-time polls distinguish no data, second
/// pair readable, and both pairs readable (tag order). CLAIMED: the returned
/// interest is selected by kernel readiness, not registration order. GAP:
/// socketpairs rather than program-acquired TCP; CLI covers the checked lane.
#[test]
fn only_ready_pairs_report_in_tag_order_at_expired_entry() {
    let mut h = Harness::default();
    let grant = h.grant();
    let set = h.open();
    let (a, mut a_peer) = h.stream(&grant);
    let (b, mut b_peer) = h.stream(&grant);
    let kind = ResourceKindV1::SocketStream;
    let read = ReadinessInterestV1::Readable;
    assert_eq!(
        h.register(set, a, kind, read, 50),
        ok(CanonicalReplyV1::Unit)
    );
    assert_eq!(
        h.register(set, b, kind, read, 2),
        ok(CanonicalReplyV1::Unit)
    );
    assert_eq!(h.wait(set, Some(0)), expired());
    b_peer.write_all(b"b").unwrap();
    assert_eq!(
        h.wait(set, Some(0)),
        ready(ReadinessEventV1::MemberReady(2, read), vec![])
    );
    a_peer.write_all(b"a").unwrap();
    assert_eq!(
        h.wait(set, Some(0)),
        ready(
            ReadinessEventV1::MemberReady(2, read),
            vec![ReadinessEventV1::MemberReady(50, read)]
        )
    );
    assert_eq!(h.backend.timeouts, [0, 0, 0]);
}

/// Durable invariant. MEASURED: live-B revocation blocks both polling and
/// a pending release result; removing B lets A report once without polling.
/// CLAIMED: admission precedes both wait results. GAP: no child-exit sweep.
#[test]
fn revoked_live_member_leaves_released_candidate_registered_until_recovery() {
    let mut h = Harness::default();
    let a_grant = h.grant();
    let b_grant = h.grant();
    let set = h.open();
    let (a, _a_peer) = h.stream(&a_grant);
    let (b, _b_peer) = h.stream(&b_grant);
    let kind = ResourceKindV1::SocketStream;
    let read = ReadinessInterestV1::Readable;
    assert_eq!(
        h.register(set, a, kind, read, 1),
        ok(CanonicalReplyV1::Unit)
    );
    assert_eq!(
        h.register(set, b, kind, read, 2),
        ok(CanonicalReplyV1::Unit)
    );
    h.release(a);
    assert!(b_grant.revoke(&mut h.revocation));
    assert_eq!(h.wait(set, Some(0)), io(IoErrorIdentityV1::Revoked));
    assert!(h.backend.timeouts.is_empty());
    assert_eq!(h.deregister(set, 2), ok(CanonicalReplyV1::Unit));
    assert_eq!(
        h.wait(set, Some(0)),
        ready(ReadinessEventV1::MemberReleased(1), vec![])
    );
    assert!(h.backend.timeouts.is_empty());
    assert_eq!(h.wait(set, Some(0)), expired());
    assert_eq!(h.deregister(set, 1), io(IoErrorIdentityV1::NotFound));
}

/// Durable invariant except the named child successor sentinel. MEASURED:
/// exact error plus unchanged ctl/wait leaf counts for every rejected input;
/// successful adds/deletes exercise the same instrument. CLAIMED: these
/// shape, provenance and domain errors precede the relevant syscall. GAP:
/// typed well-formedness of public Ken operands is checked at its own seam.
#[test]
fn registration_and_wait_refusals_precede_epoll_syscalls() {
    let mut h = Harness::default();
    let grant = h.grant();
    let revoked = h.grant();
    let set = h.open();
    let (a, _a_peer) = h.stream(&grant);
    let (b, _b_peer) = h.stream(&grant);
    let (c, _c_peer) = h.stream(&revoked);
    let kind = ResourceKindV1::SocketStream;
    let read = ReadinessInterestV1::Readable;
    h.release(c);
    assert_eq!(
        h.register(set, c, kind, read, 5),
        CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(ResourceErrorV1::Closed))
    );
    let (c, _c_peer2) = h.stream(&revoked);
    assert!(revoked.revoke(&mut h.revocation));
    assert_eq!(
        h.register(set, c, kind, read, 5),
        io(IoErrorIdentityV1::Revoked)
    );
    assert_eq!(
        h.register(set, a, kind, ReadinessInterestV1::ChildExited, 5),
        io(IoErrorIdentityV1::InvalidInput)
    );
    assert_eq!(h.deregister(set, 5), io(IoErrorIdentityV1::NotFound));
    assert_eq!(h.wait(set, None), io(IoErrorIdentityV1::InvalidInput));
    assert_eq!(h.backend.controls, 0);
    assert!(h.backend.timeouts.is_empty());
    assert_eq!(
        h.register(set, a, kind, read, 5),
        ok(CanonicalReplyV1::Unit)
    );
    assert_eq!(
        h.register(set, a, kind, read, 6),
        io(IoErrorIdentityV1::AlreadyExists)
    );
    assert_eq!(
        h.register(set, b, kind, read, 5),
        io(IoErrorIdentityV1::AlreadyExists)
    );
    assert_eq!(h.backend.controls, 1);
    h.release(a);
    // The prior registration remains live as a tag, but its slot generation
    // is no longer the member identity. It can be removed without ctl DEL.
    let (new_a, _new_peer) = h.stream(&grant);
    assert_eq!(
        h.register(set, new_a, kind, read, 6),
        ok(CanonicalReplyV1::Unit)
    );
    assert_eq!(h.deregister(set, 5), ok(CanonicalReplyV1::Unit));
    assert_eq!(h.backend.controls, 2);
    assert_eq!(h.wait(set, Some(0)), expired());
    assert_eq!(h.deregister(set, 6), ok(CanonicalReplyV1::Unit));
    assert_eq!(h.backend.controls, 3);

    h.release(set);
    h.release(new_a);
    h.release(b);
    h.release(c);
}

// Normative compatibility vector (§1.16.2). MEASURED: accepted dispatch,
// exact resource bindings and Add with the original interest and mode for
// each fitted socket pair. CLAIMED: every socket kind admits both non-Level
// modes and forwards them unchanged. GAP: this pins Add at the backend seam,
// not the raw Linux bitmask; the separate stream rows witness mode behavior.
fn assert_socket_nonlevel_modes(
    h: &mut Harness,
    socket: ResourceTokenV1,
    kind: ResourceKindV1,
    interests: &[ReadinessInterestV1],
) {
    use ResourceBindingRole::{Member, Target};
    let (_, socket_id, _) = h.resources.typed_owner(socket, kind).unwrap();
    for &interest in interests {
        for mode in [ReadinessModeV1::EdgeTriggered, ReadinessModeV1::OneShot] {
            let set = h.open();
            let (_, set_id, _) = h
                .resources
                .typed_owner(set, ResourceKindV1::ReadinessSet)
                .unwrap();
            let controls = h.backend.controls;
            let reply = h.register_mode(set, socket, kind, interest, mode, 1);
            assert_eq!(
                reply.outcome,
                ok(CanonicalReplyV1::Unit),
                "{kind:?}/{interest:?}/{mode:?}"
            );
            assert_eq!(
                reply.resource_bindings,
                [(Target, set_id), (Member, socket_id)]
            );
            assert_eq!(h.backend.controls, controls + 1);
            assert_eq!(
                h.backend.last_control,
                Some(ReadinessControlV1::Add(1, interest, mode))
            );
            h.release(set);
        }
    }
}

#[test]
fn stream_admits_both_nonlevel_modes_for_every_fitting_interest() {
    use ReadinessInterestV1::{PeerClosed, Readable, Writable};
    let mut h = Harness::default();
    let grant = h.grant();
    let (stream, _peer) = h.stream(&grant);
    assert_socket_nonlevel_modes(
        &mut h,
        stream,
        ResourceKindV1::SocketStream,
        &[Readable, Writable, PeerClosed],
    );
}

#[test]
fn listener_admits_both_nonlevel_modes_for_readable_interest() {
    let mut h = Harness::default();
    let grant = h.grant();
    let kind = ResourceKindV1::SocketListener;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let (listener, _) = h.resources.insert_socket(
        listener.into(),
        kind,
        grant.revocation_node,
        None,
        crate::SocketFamilyV1::Ip,
    );
    assert_socket_nonlevel_modes(&mut h, listener, kind, &[ReadinessInterestV1::Readable]);
}

#[test]
fn datagram_admits_both_nonlevel_modes_for_every_fitting_interest() {
    use ReadinessInterestV1::{Readable, Writable};
    let mut h = Harness::default();
    let grant = h.grant();
    let root = crate::FsHandle::Virtual(0);
    let socket = crate::net_v1::datagram_bind(
        &root,
        &crate::SocketAddressV1::Inet4 {
            octets: [127, 0, 0, 1],
            port: 0,
        },
    )
    .unwrap();
    let (socket, _) = h.resources.insert_datagram(
        socket,
        crate::NetScopeV1::default(),
        root,
        grant.revocation_node,
    );
    assert_socket_nonlevel_modes(
        &mut h,
        socket,
        ResourceKindV1::SocketDatagram,
        &[Readable, Writable],
    );
}

/// Durable invariant. MEASURED: datagram write readiness and stream peer
/// close each carry the registered interest, and both are level-triggered.
/// CLAIMED: these interests come from their own epoll bits. THE GAP: this
/// does not isolate EPOLLERR from the registered bit or EPOLLHUP.
#[test]
fn datagram_writable_and_stream_peer_close_keep_their_interests() {
    let mut h = Harness::default();
    let grant = h.grant();
    let set = h.open();
    let root = crate::FsHandle::Virtual(0);
    let socket = crate::net_v1::datagram_bind(
        &root,
        &crate::SocketAddressV1::Inet4 {
            octets: [127, 0, 0, 1],
            port: 0,
        },
    )
    .unwrap();
    let (datagram, _) = h.resources.insert_datagram(
        socket,
        crate::NetScopeV1::default(),
        root,
        grant.revocation_node,
    );
    let (stream, peer) = h.stream(&grant);
    let writable = ReadinessInterestV1::Writable;
    let closed = ReadinessInterestV1::PeerClosed;
    assert_eq!(
        h.register(set, datagram, ResourceKindV1::SocketDatagram, writable, 2),
        ok(CanonicalReplyV1::Unit)
    );
    assert_eq!(
        h.register(set, stream, ResourceKindV1::SocketStream, closed, 1),
        ok(CanonicalReplyV1::Unit)
    );
    assert_eq!(
        h.wait(set, Some(0)),
        ready(ReadinessEventV1::MemberReady(2, writable), vec![])
    );
    peer.shutdown(std::net::Shutdown::Write).unwrap();
    let expected = ready(
        ReadinessEventV1::MemberReady(1, closed),
        vec![ReadinessEventV1::MemberReady(2, writable)],
    );
    assert_eq!(h.wait(set, Some(0)), expected);
    assert_eq!(h.wait(set, Some(0)), expected);
    h.release(set);
    h.release(stream);
    h.release(datagram);
}

fn child_plan() -> crate::SpawnPlanV1 {
    let mut plan = crate::SpawnPlanV1::new(b"/bin/cat".to_vec()).unwrap();
    plan.push_argument(b"cat".to_vec()).unwrap();
    plan.set_stdio(0, crate::ChildStdioV1::Pipe).unwrap();
    plan
}

/// Durable invariant. MEASURED: an idle held child expires, closing its
/// stdin permits pidfd readiness before ProcessWait, and ProcessWait makes
/// repeated readiness a syscall-free sweep. Known-at-ADD and known-after-ADD
/// deregister differently. GAP: the program fixture covers Ken reification.
#[test]
fn child_pidfd_then_wait_recorded_exit_are_distinct_ready_routes() {
    let mut h = Harness::default();
    let grant = h.grant();
    let set = h.open();
    let other = h.open();
    let mut child = child_plan().spawn().unwrap();
    let stdin = child.take_pipe(0).unwrap();
    let (child, _) = h.resources.insert_child(child, grant.revocation_node);
    let kind = ResourceKindV1::ChildProcess;
    let interest = ReadinessInterestV1::ChildExited;
    let event = ready(ReadinessEventV1::MemberReady(8, interest), vec![]);
    assert_eq!(
        h.register(set, child, kind, ReadinessInterestV1::Readable, 8),
        io(IoErrorIdentityV1::InvalidInput)
    );
    assert_eq!(h.backend.controls, 0);
    assert_eq!(
        h.register(set, child, kind, interest, 8),
        ok(CanonicalReplyV1::Unit)
    );
    assert_eq!(h.backend.controls, 1);
    assert_eq!(h.wait(set, Some(0)), expired());
    drop(stdin);
    let deadline = u64::try_from(monotonic_nanoseconds_v1()).unwrap() + 5_000_000_000;
    assert_eq!(h.wait(set, Some(deadline)), event);
    assert_eq!(h.backend.timeouts.len(), 2);
    assert_eq!(
        h.dispatch(
            HostOpV1::ProcessWait,
            ResourceInputsV1::Target(child),
            CanonicalRequestV1::ProcessWait
        )
        .outcome,
        ok(CanonicalReplyV1::ChildExit(crate::ChildExitV1::Exited(0)))
    );
    assert_eq!(h.wait(set, Some(0)), event);
    assert_eq!(h.wait(set, Some(0)), event);
    assert_eq!(
        h.register(other, child, kind, interest, 8),
        ok(CanonicalReplyV1::Unit)
    );
    assert_eq!(h.wait(other, Some(0)), event);
    assert_eq!(h.backend.timeouts.len(), 2);
    assert_eq!(h.backend.controls, 1);
    assert_eq!(h.deregister(other, 8), ok(CanonicalReplyV1::Unit));
    assert_eq!(h.backend.controls, 1);
    assert_eq!(h.deregister(set, 8), ok(CanonicalReplyV1::Unit));
    assert_eq!(h.backend.controls, 2);
    h.release(set);
    h.release(other);
    h.release(child);
}

/// Durable invariant. MEASURED: the fd-less state registers and reports in
/// tag order with a released stream, but neither result bypasses admission.
/// GAP: the already-reaped owner state is injected; not kernel auto-reap.
#[test]
fn child_reaped_at_spawn_sweeps_only_after_all_live_grants_admit() {
    let mut h = Harness::default();
    let child_grant = h.grant();
    let stream_grant = h.grant();
    let revoked = h.grant();
    let set = h.open();
    let (stale, _) = h.stream(&stream_grant);
    let (blocked, _peer) = h.stream(&revoked);
    let child = crate::process_v1::reaped_at_spawn_for_test();
    let (child, _) = h.resources.insert_child(child, child_grant.revocation_node);
    let child_kind = ResourceKindV1::ChildProcess;
    let stream_kind = ResourceKindV1::SocketStream;
    let interest = ReadinessInterestV1::ChildExited;
    assert_eq!(
        h.register(set, child, child_kind, interest, 2),
        ok(CanonicalReplyV1::Unit)
    );
    assert_eq!(
        h.register(set, child, child_kind, interest, 4),
        io(IoErrorIdentityV1::AlreadyExists)
    );
    assert_eq!(h.backend.controls, 0);
    assert_eq!(
        h.register(set, stale, stream_kind, ReadinessInterestV1::Readable, 1),
        ok(CanonicalReplyV1::Unit)
    );
    assert_eq!(
        h.register(set, blocked, stream_kind, ReadinessInterestV1::Readable, 3),
        ok(CanonicalReplyV1::Unit)
    );
    h.release(stale);
    assert!(revoked.revoke(&mut h.revocation));
    assert_eq!(h.wait(set, Some(0)), io(IoErrorIdentityV1::Revoked));
    assert_eq!(h.deregister(set, 3), ok(CanonicalReplyV1::Unit));
    let child_ready = ReadinessEventV1::MemberReady(2, interest);
    assert_eq!(
        h.wait(set, Some(0)),
        ready(ReadinessEventV1::MemberReleased(1), vec![child_ready])
    );
    assert_eq!(h.wait(set, Some(0)), ready(child_ready, vec![]));
    assert!(child_grant.revoke(&mut h.revocation));
    assert_eq!(h.wait(set, Some(0)), io(IoErrorIdentityV1::Revoked));
    assert_eq!(h.deregister(set, 2), ok(CanonicalReplyV1::Unit));
    assert_eq!(h.backend.controls, 3);
    assert!(h.backend.timeouts.is_empty());
    h.release(set);
    h.release(blocked);
    // Existing process settlement can report ECHILD here. Readiness does
    // not change settlement or invent a ChildExit status for this owner.
    let _ = h.dispatch(
        HostOpV1::ResourceRelease,
        ResourceInputsV1::Target(child),
        CanonicalRequestV1::ResourceRelease,
    );
}

/// Durable invariant. Registration correlates only fitting members, after
/// the set, with identities from acquisition rather than decoded tokens.
#[test]
fn registration_binds_target_then_only_a_fitting_member() {
    use ResourceBindingRole::{Member, Target};
    fn acquired(
        reply: HostDispatchReplyV1,
        kind: ResourceKindV1,
    ) -> (ResourceTokenV1, ResourceTraceIdentityV1) {
        let CanonicalOutcomeV1::Success(CanonicalReplyV1::ResourceAcquired {
            resource_kind,
            identity,
            ..
        }) = reply.outcome
        else {
            panic!("expected {kind:?} acquisition: {:?}", reply.outcome);
        };
        assert_eq!(resource_kind, kind);
        (reply.resource_token.unwrap(), identity)
    }
    let mut h = Harness::default();
    let grant = CapabilityGrantV1::mint_root(
        CapabilityTraceIdentity("px12:member-binding".into()),
        crate::Cap::mint(crate::AUTH_FULL_ACCESS, "FS")
            .with_declared_process_grant()
            .with_declared_net_grant(&[crate::NetClassV1::Loopback]),
        &mut h.revocation,
    );
    let node = grant.revocation_node;
    let cap = h.capabilities.insert(grant);
    let (set, set_id) = acquired(
        h.dispatch(
            HostOpV1::ReadinessOpen,
            ResourceInputsV1::None,
            CanonicalRequestV1::ReadinessOpen,
        ),
        ResourceKindV1::ReadinessSet,
    );
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let (stream, stream_id) = acquired(
        dispatch_host_op_v1(
            &mut h.backend,
            &h.capabilities,
            &h.revocation,
            &mut h.resources,
            HostOpV1::NetConnect,
            Some(cap),
            ResourceInputsV1::None,
            &CanonicalRequestV1::NetConnect {
                address: crate::SocketAddressV1::Inet4 {
                    octets: [127, 0, 0, 1],
                    port: listener.local_addr().unwrap().port(),
                },
            },
        )
        .unwrap(),
        ResourceKindV1::SocketStream,
    );
    let plan = dispatch_host_op_v1(
        &mut h.backend,
        &h.capabilities,
        &h.revocation,
        &mut h.resources,
        HostOpV1::ProcessPlanOpen,
        Some(cap),
        ResourceInputsV1::None,
        &CanonicalRequestV1::ProcessPlanOpen {
            program: b"/bin/true".to_vec(),
        },
    )
    .unwrap()
    .resource_token
    .unwrap();
    assert_eq!(
        h.dispatch(
            HostOpV1::ProcessPlanPush,
            ResourceInputsV1::Target(plan),
            CanonicalRequestV1::ProcessPlanPush {
                field: 0,
                first: b"true".to_vec(),
                second: vec![],
                scalar: 0
            }
        )
        .outcome,
        ok(CanonicalReplyV1::Unit)
    );
    let (child, child_id) = acquired(
        h.dispatch(
            HostOpV1::ProcessSpawn,
            ResourceInputsV1::Target(plan),
            CanonicalRequestV1::ProcessSpawn,
        ),
        ResourceKindV1::ChildProcess,
    );
    let root = crate::open_root(&crate::RootPath::new("/dev").unwrap()).unwrap();
    let file = crate::open_resource_at_v1(
        &root,
        &crate::PathComponent::new(b"null").unwrap(),
        crate::OpenRequest::Read,
    )
    .unwrap();
    let (file, _) = h
        .resources
        .insert_fs_handle(file, crate::RightSet::NONE, node);
    let mut register = |member, kind, interest, tag| {
        h.dispatch(
            HostOpV1::ReadinessRegister,
            ResourceInputsV1::ReadinessMember { set, member },
            CanonicalRequestV1::ReadinessRegister {
                kind,
                interest,
                tag,
                mode: ReadinessModeV1::LevelTriggered,
            },
        )
    };
    let a = register(
        stream,
        ResourceKindV1::SocketStream,
        ReadinessInterestV1::Readable,
        1,
    );
    let b = register(
        file,
        ResourceKindV1::FsHandle,
        ReadinessInterestV1::Readable,
        2,
    );
    let c = register(
        child,
        ResourceKindV1::ChildProcess,
        ReadinessInterestV1::ChildExited,
        3,
    );
    h.release(set);
    h.release(stream);
    h.release(file);
    h.release(child);
    assert_eq!(a.outcome, ok(CanonicalReplyV1::Unit));
    assert_eq!(
        a.resource_bindings,
        [(Target, set_id), (Member, stream_id)],
        "stream registration binding order"
    );
    assert_eq!(b.outcome, io(IoErrorIdentityV1::Unsupported));
    assert_eq!(
        b.resource_bindings,
        [(Target, set_id)],
        "unsupported member must not bind"
    );
    assert_eq!(c.outcome, ok(CanonicalReplyV1::Unit));
    assert_eq!(
        c.resource_bindings,
        [(Target, set_id), (Member, child_id)],
        "child registration binding order"
    );
}

const COUNTER_TAG: u16 = 11;
const COUNTER: ResourceKindV1 = ResourceKindV1::EventCounter;

impl Harness {
    fn counter(&mut self) -> (ResourceTokenV1, ResourceTraceIdentityV1) {
        let reply = self.dispatch(
            HostOpV1::EventCounterOpen,
            ResourceInputsV1::None,
            CanonicalRequestV1::EventCounterOpen,
        );
        let CanonicalOutcomeV1::Success(CanonicalReplyV1::ResourceAcquired {
            resource_kind: ResourceKindV1::EventCounter,
            identity,
            ..
        }) = reply.outcome
        else {
            panic!("open counter: {reply:?}");
        };
        assert_eq!(reply.capability_identity, None);
        assert_eq!(
            reply.resource_bindings,
            [(ResourceBindingRole::Target, identity)]
        );
        (reply.resource_token.unwrap(), identity)
    }

    fn counter_add(&mut self, token: ResourceTokenV1, amount: u64) -> HostDispatchReplyV1 {
        self.dispatch(
            HostOpV1::EventCounterAdd,
            ResourceInputsV1::Target(token),
            CanonicalRequestV1::EventCounterAdd { amount },
        )
    }

    fn counter_take(&mut self, token: ResourceTokenV1) -> HostDispatchReplyV1 {
        self.dispatch(
            HostOpV1::EventCounterTake,
            ResourceInputsV1::Target(token),
            CanonicalRequestV1::EventCounterTake,
        )
    }
}

fn registered_counter(
    h: &mut Harness,
    mode: ReadinessModeV1,
) -> (ResourceTokenV1, ResourceTokenV1, ResourceTraceIdentityV1) {
    use ResourceBindingRole::{Member, Target};
    let set = h.open();
    let (counter, id) = h.counter();
    let (_, set_id, _) = h
        .resources
        .typed_owner(set, ResourceKindV1::ReadinessSet)
        .unwrap();
    let reply = h.register_mode(
        set,
        counter,
        COUNTER,
        ReadinessInterestV1::Readable,
        mode,
        COUNTER_TAG,
    );
    assert_eq!(
        reply.outcome,
        ok(CanonicalReplyV1::Unit),
        "register {mode:?} counter"
    );
    assert_eq!(reply.resource_bindings, [(Target, set_id), (Member, id)]);
    (set, counter, id)
}

fn counter_ready() -> CanonicalOutcomeV1 {
    ready(
        ReadinessEventV1::MemberReady(COUNTER_TAG, ReadinessInterestV1::Readable),
        vec![],
    )
}

fn counter_deadline() -> Option<u64> {
    Some(u64::try_from(monotonic_nanoseconds_v1() + 5_000_000).unwrap())
}

/// Durable invariant. MEASURED: real Level expiry, post-write readiness,
/// drain, empty take and expiry through dispatch. CLAIMED: Level tracks
/// outstanding arrivals. GAP: this does not measure scheduler latency.
#[test]
fn event_counter_level_reports_arrival_then_expires_after_drain() {
    use CanonicalReplyV1::{EventCount, Unit, WouldBlock};
    let mut h = Harness::default();
    let (set, counter, id) = registered_counter(&mut h, ReadinessModeV1::LevelTriggered);
    assert_eq!(h.wait(set, counter_deadline()), expired(), "fresh counter");
    let add = h.counter_add(counter, 3);
    assert_eq!(add.resource_bindings, [(ResourceBindingRole::Target, id)]);
    assert_eq!(add.outcome, ok(Unit));
    assert_eq!(
        h.wait(set, counter_deadline()),
        counter_ready(),
        "post-write readiness"
    );
    let take = h.counter_take(counter);
    assert_eq!(take.resource_bindings, [(ResourceBindingRole::Target, id)]);
    assert_eq!(take.outcome, ok(EventCount(3)));
    assert_eq!(
        h.counter_take(counter).outcome,
        ok(WouldBlock),
        "empty take"
    );
    assert_eq!(h.wait(set, counter_deadline()), expired(), "after drain");
}

/// Durable invariant. MEASURED: a second add without an intervening drain
/// reports again under ET. CLAIMED: each successful add is an arrival.
/// GAP: the trace uses serial writes, not concurrent producers.
#[test]
fn event_counter_edge_reports_each_add_even_without_a_drain() {
    use CanonicalReplyV1::{EventCount, Unit};
    let mut h = Harness::default();
    let (set, counter, _) = registered_counter(&mut h, ReadinessModeV1::EdgeTriggered);
    assert_eq!(h.counter_add(counter, 1).outcome, ok(Unit));
    assert_eq!(h.wait(set, counter_deadline()), counter_ready());
    assert_eq!(h.wait(set, counter_deadline()), expired());
    assert_eq!(h.counter_add(counter, 1).outcome, ok(Unit));
    assert_eq!(h.wait(set, counter_deadline()), counter_ready());
    assert_eq!(h.counter_take(counter).outcome, ok(EventCount(2)));
    assert_eq!(h.wait(set, counter_deadline()), expired());
}

/// Durable invariant. MEASURED: a further add stays silent until MOD.
/// CLAIMED: reporting consumes the arm, not the counter value. GAP: this
/// pins the public sequence, not the kernel's epoll implementation.
#[test]
fn event_counter_one_shot_suppresses_until_rearmed() {
    use CanonicalReplyV1::{EventCount, Unit};
    let mut h = Harness::default();
    let (set, counter, _) = registered_counter(&mut h, ReadinessModeV1::OneShot);
    assert_eq!(h.counter_add(counter, 1).outcome, ok(Unit));
    assert_eq!(h.wait(set, counter_deadline()), counter_ready());
    assert_eq!(h.counter_add(counter, 1).outcome, ok(Unit));
    assert_eq!(h.wait(set, counter_deadline()), expired());
    assert_eq!(h.rearm(set, COUNTER_TAG).outcome, ok(Unit));
    assert_eq!(h.wait(set, counter_deadline()), counter_ready());
    assert_eq!(h.counter_take(counter).outcome, ok(EventCount(2)));
}

/// Durable invariant. MEASURED: a pending counter becomes one MemberReleased
/// and its tag is reusable. CLAIMED: release retires its membership.
/// GAP: the token check observes closure, not a raw descriptor number.
#[test]
fn event_counter_release_reports_once_and_retires_tag() {
    let mut h = Harness::default();
    let (set, counter, _) = registered_counter(&mut h, ReadinessModeV1::LevelTriggered);
    assert_eq!(
        h.counter_add(counter, 1).outcome,
        ok(CanonicalReplyV1::Unit)
    );
    h.release(counter);
    assert_eq!(
        h.wait(set, counter_deadline()),
        ready(ReadinessEventV1::MemberReleased(COUNTER_TAG), vec![])
    );
    assert_eq!(h.wait(set, counter_deadline()), expired());
    let (replacement, _) = h.counter();
    assert_eq!(
        h.register(
            set,
            replacement,
            COUNTER,
            ReadinessInterestV1::Readable,
            COUNTER_TAG
        ),
        ok(CanonicalReplyV1::Unit)
    );
}

/// Normative compatibility vector. MEASURED: max fits; +1 WouldBlock;
/// exact max survives until drained. CLAIMED: overflow does not mutate.
/// GAP: no upper-half Ken arithmetic is needed or exercised by this test.
#[test]
fn event_counter_overflow_preserves_exact_u64_count() {
    use CanonicalReplyV1::{EventCount, Unit, WouldBlock};
    let mut h = Harness::default();
    let (counter, _) = h.counter();
    let max = u64::MAX - 1;
    assert_eq!(h.counter_add(counter, max).outcome, ok(Unit));
    assert_eq!(h.counter_add(counter, 1).outcome, ok(WouldBlock));
    assert_eq!(h.counter_take(counter).outcome, ok(EventCount(max)));
    assert_eq!(h.counter_take(counter).outcome, ok(WouldBlock));
}

/// Durable invariant. MEASURED: both forbidden amounts and three interest
/// misfits return InvalidInput without invoking the leaf; live positive
/// controls do invoke it. CLAIMED: invalid input is rejected before Linux.
/// GAP: the counter measures backend entries, not general process syscalls.
#[test]
fn event_counter_invalid_inputs_bind_only_target_before_syscalls() {
    use ResourceBindingRole::Target;
    let mut h = Harness::default();
    let set = h.open();
    let (counter, id) = h.counter();
    let (_, set_id, _) = h
        .resources
        .typed_owner(set, ResourceKindV1::ReadinessSet)
        .unwrap();
    for amount in [0, u64::MAX] {
        let reply = h.counter_add(counter, amount);
        assert_eq!(
            reply.outcome,
            io(IoErrorIdentityV1::InvalidInput),
            "amount {amount}"
        );
        assert_eq!(reply.resource_bindings, [(Target, id)]);
        assert_eq!(h.backend.counter_transfers, 0);
    }
    for interest in [
        ReadinessInterestV1::Writable,
        ReadinessInterestV1::PeerClosed,
        ReadinessInterestV1::ChildExited,
    ] {
        let reply = h.register_mode(
            set,
            counter,
            COUNTER,
            interest,
            ReadinessModeV1::LevelTriggered,
            COUNTER_TAG,
        );
        assert_eq!(
            reply.outcome,
            io(IoErrorIdentityV1::InvalidInput),
            "interest {interest:?}"
        );
        assert_eq!(reply.resource_bindings, [(Target, set_id)]);
        assert_eq!(h.backend.controls, 0);
    }
    assert_eq!(
        h.counter_add(counter, 1).outcome,
        ok(CanonicalReplyV1::Unit)
    );
    assert_eq!(h.backend.counter_transfers, 1);
    assert_eq!(
        h.register(
            set,
            counter,
            COUNTER,
            ReadinessInterestV1::Readable,
            COUNTER_TAG
        ),
        ok(CanonicalReplyV1::Unit)
    );
    assert_eq!(h.backend.controls, 1);
}

/// Durable invariant. MEASURED: stale tokens yield Closed before the amount
/// or interest guard, without bindings or leaf entries. CLAIMED: ordinary
/// admission dominates counter semantics. GAP: this is synchronous dispatch.
#[test]
fn event_counter_closed_refuses_add_take_and_register_before_guards() {
    let mut h = Harness::default();
    let set = h.open();
    let (counter, _) = h.counter();
    h.release(counter);
    for reply in [
        h.counter_add(counter, 0),
        h.counter_take(counter),
        h.register_mode(
            set,
            counter,
            COUNTER,
            ReadinessInterestV1::Writable,
            ReadinessModeV1::LevelTriggered,
            COUNTER_TAG,
        ),
    ] {
        assert_eq!(
            reply.outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(ResourceErrorV1::Closed))
        );
        assert!(reply.resource_bindings.is_empty());
    }
    assert_eq!((h.backend.counter_transfers, h.backend.controls), (0, 0));
}

const TIMER: ResourceKindV1 = ResourceKindV1::MonotonicTimer;
const TIMER_TAG: u16 = 12;

impl Harness {
    fn timer(&mut self) -> (ResourceTokenV1, ResourceTraceIdentityV1) {
        let reply = self.dispatch(HostOpV1::MonotonicTimerOpen, ResourceInputsV1::None,
            CanonicalRequestV1::MonotonicTimerOpen);
        let CanonicalOutcomeV1::Success(CanonicalReplyV1::ResourceAcquired {
            resource_kind: TIMER, identity, ..
        }) = reply.outcome else { panic!("timer open: {reply:?}"); };
        assert_eq!(reply.capability_identity, None);
        assert_eq!(reply.resource_bindings, [(ResourceBindingRole::Target, identity)]);
        (reply.resource_token.unwrap(), identity)
    }

    fn timer_op(&mut self, t: ResourceTokenV1, request: CanonicalRequestV1) -> HostDispatchReplyV1 {
        let op = match request {
            CanonicalRequestV1::MonotonicTimerArm { .. } => HostOpV1::MonotonicTimerArm,
            CanonicalRequestV1::MonotonicTimerDisarm => HostOpV1::MonotonicTimerDisarm,
            CanonicalRequestV1::MonotonicTimerTake => HostOpV1::MonotonicTimerTake,
            _ => unreachable!("timer operation requires a held timer"),
        };
        self.dispatch(op, ResourceInputsV1::Target(t), request)
    }

    fn timer_arm(&mut self, t: ResourceTokenV1, first: u64, period: Option<u64>) {
        assert_eq!(self.timer_op(t, CanonicalRequestV1::MonotonicTimerArm {
            first: Some(first), period: period.map(Some),
        }).outcome, ok(CanonicalReplyV1::Unit));
    }
}

fn timer_deadline(ms: u64) -> u64 {
    u64::try_from(monotonic_nanoseconds_v1()).unwrap() + ms * 1_000_000
}

fn registered_timer(h: &mut Harness, mode: ReadinessModeV1) -> (ResourceTokenV1, ResourceTokenV1) {
    let set = h.open();
    let (t, id) = h.timer();
    let (_, set_id, _) = h.resources.typed_owner(set, ResourceKindV1::ReadinessSet).unwrap();
    let reply = h.register_mode(set, t, TIMER, ReadinessInterestV1::Readable, mode, TIMER_TAG);
    assert_eq!(reply.outcome, ok(CanonicalReplyV1::Unit), "register timer {mode:?}");
    assert_eq!(reply.resource_bindings, [(ResourceBindingRole::Target, set_id), (ResourceBindingRole::Member, id)]);
    (set, t)
}

fn timer_ready() -> CanonicalOutcomeV1 {
    ready(ReadinessEventV1::MemberReady(TIMER_TAG, ReadinessInterestV1::Readable), vec![])
}

/// Durable invariant. Measured: Level wait and take before/after absolute
/// expiry, drain and disarm. Claimed: readiness follows unread expiries.
/// Gap: bounded positive waits are harness limits, not a latency guarantee.
#[test]
fn monotonic_timer_level_reports_expiry_and_disarm() {
    use CanonicalRequestV1::{MonotonicTimerDisarm, MonotonicTimerTake};
    let mut h = Harness::default();
    let (set, t) = registered_timer(&mut h, ReadinessModeV1::LevelTriggered);
    assert_eq!(h.wait(set, Some(timer_deadline(50))), expired(), "fresh timer");
    h.timer_arm(t, timer_deadline(3000), None);
    assert_eq!(h.wait(set, Some(timer_deadline(100))), expired(), "not before deadline");
    h.timer_arm(t, timer_deadline(20), None);
    assert_eq!(h.wait(set, Some(timer_deadline(5000))), timer_ready(), "absolute arm");
    assert_eq!(h.timer_op(t, MonotonicTimerTake).outcome, ok(CanonicalReplyV1::EventCount(1)));
    assert_eq!(h.timer_op(t, MonotonicTimerTake).outcome, ok(CanonicalReplyV1::WouldBlock), "drained take");
    assert_eq!(h.wait(set, Some(timer_deadline(50))), expired(), "drained timer");
    h.timer_arm(t, timer_deadline(30), None);
    assert_eq!(h.timer_op(t, MonotonicTimerDisarm).outcome, ok(CanonicalReplyV1::Unit));
    assert_eq!(h.wait(set, Some(timer_deadline(200))), expired(), "disarmed timer");
    assert_eq!(h.timer_op(t, MonotonicTimerTake).outcome, ok(CanonicalReplyV1::WouldBlock));
}

#[test]
fn monotonic_timer_fresh_take_would_block() {
    let mut h = Harness::default();
    let (t, id) = h.timer();
    let reply = h.timer_op(t, CanonicalRequestV1::MonotonicTimerTake);
    assert_eq!(reply.outcome, ok(CanonicalReplyV1::WouldBlock));
    assert_eq!(reply.resource_bindings, [(ResourceBindingRole::Target, id)]);
}

fn assert_timer_count(h: &mut Harness, t: ResourceTokenV1, min: u64) {
    let reply = h.timer_op(t, CanonicalRequestV1::MonotonicTimerTake);
    assert!(matches!(reply.outcome, CanonicalOutcomeV1::Success(CanonicalReplyV1::EventCount(n)) if n >= min),
        "expected at least {min} expiries: {reply:?}");
}

/// Durable invariant. Measured: periodic lower bounds and past one-shot.
/// Claimed: accumulation includes elapsed periods. Gap: no exact periodic
/// count or scheduler precision is required.
#[test]
fn monotonic_timer_counts_periods_including_past_deadlines() {
    let mut h = Harness::default();
    let (set, t) = registered_timer(&mut h, ReadinessModeV1::LevelTriggered);
    let n = timer_deadline(0);
    h.timer_arm(t, n + 10_000_000, Some(10_000_000));
    sleep_until_monotonic_v1(n + 50_000_000);
    assert_timer_count(&mut h, t, 2);
    let n = timer_deadline(0);
    sleep_until_monotonic_v1(n + 30_000_000);
    h.timer_arm(t, n, Some(10_000_000));
    assert_eq!(h.wait(set, Some(timer_deadline(5000))), timer_ready());
    assert_timer_count(&mut h, t, 3);
    h.timer_arm(t, 0, None);
    assert_eq!(h.wait(set, Some(timer_deadline(5000))), timer_ready());
    assert_eq!(h.timer_op(t, CanonicalRequestV1::MonotonicTimerTake).outcome, ok(CanonicalReplyV1::EventCount(1)));
}

#[test]
fn monotonic_timer_edge_does_not_repeat_before_take() {
    let mut h = Harness::default();
    let (set, t) = registered_timer(&mut h, ReadinessModeV1::EdgeTriggered);
    h.timer_arm(t, timer_deadline(20), Some(20_000_000));
    assert_eq!(h.wait(set, Some(timer_deadline(5000))), timer_ready());
    assert_eq!(h.wait(set, Some(timer_deadline(100))), expired());
    assert_timer_count(&mut h, t, 1);
    assert_eq!(h.wait(set, Some(timer_deadline(5000))), timer_ready());
}

#[test]
fn monotonic_timer_one_shot_rearm_reports_unread_expiry() {
    let mut h = Harness::default();
    let (set, t) = registered_timer(&mut h, ReadinessModeV1::OneShot);
    h.timer_arm(t, timer_deadline(10), Some(10_000_000));
    assert_eq!(h.wait(set, Some(timer_deadline(5000))), timer_ready());
    assert_eq!(h.wait(set, Some(timer_deadline(100))), expired());
    assert_eq!(h.rearm(set, TIMER_TAG).outcome, ok(CanonicalReplyV1::Unit));
    assert_eq!(h.wait(set, Some(timer_deadline(5000))), timer_ready());
    assert_timer_count(&mut h, t, 1);
}

#[test]
fn monotonic_timer_rearm_and_disarm_discard_unread_counts() {
    use CanonicalRequestV1::{MonotonicTimerDisarm, MonotonicTimerTake};
    let mut h = Harness::default();
    let (set, t) = registered_timer(&mut h, ReadinessModeV1::LevelTriggered);
    h.timer_arm(t, 0, None);
    assert_eq!(h.wait(set, Some(timer_deadline(5000))), timer_ready());
    h.timer_arm(t, timer_deadline(3000), None);
    assert_eq!(h.timer_op(t, MonotonicTimerTake).outcome, ok(CanonicalReplyV1::WouldBlock));
    h.timer_arm(t, 0, None);
    assert_eq!(h.wait(set, Some(timer_deadline(5000))), timer_ready());
    for _ in 0..2 {
        assert_eq!(h.timer_op(t, MonotonicTimerDisarm).outcome, ok(CanonicalReplyV1::Unit));
        assert_eq!(h.timer_op(t, MonotonicTimerTake).outcome, ok(CanonicalReplyV1::WouldBlock));
    }
}

#[test]
fn monotonic_timer_release_retires_registration_and_closes_operations() {
    use CanonicalRequestV1::{MonotonicTimerArm, MonotonicTimerDisarm, MonotonicTimerTake};
    let mut h = Harness::default();
    let mode = ReadinessModeV1::LevelTriggered;
    let (set, t) = registered_timer(&mut h, mode);
    h.release(t);
    assert_eq!(h.wait(set, Some(timer_deadline(50))), ready(ReadinessEventV1::MemberReleased(TIMER_TAG), vec![]));
    assert_eq!(h.wait(set, Some(timer_deadline(50))), expired());
    for reply in [h.timer_op(t, MonotonicTimerArm { first: None, period: None }),
        h.timer_op(t, MonotonicTimerDisarm), h.timer_op(t, MonotonicTimerTake),
        h.register_mode(set, t, TIMER, ReadinessInterestV1::Readable, mode, TIMER_TAG)] {
        assert_eq!(reply.outcome, CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(ResourceErrorV1::Closed)));
        assert!(reply.resource_bindings.is_empty());
    }
    assert_eq!(h.backend.timer_calls, 0);
    assert_eq!(h.backend.controls, 1);
    let (replacement, _) = h.timer();
    assert_eq!(h.register_mode(set, replacement, TIMER, ReadinessInterestV1::Readable, mode, TIMER_TAG).outcome,
        ok(CanonicalReplyV1::Unit));
}

/// Durable invariant. Measured: invalid canonical operands and interests
/// refuse before leaf/control entry. Claimed: admission precedes guards.
/// Gap: checked source projects both signed overflow cases to the same None.
#[test]
fn monotonic_timer_invalid_operands_and_interests_do_not_call_backend() {
    use CanonicalRequestV1::MonotonicTimerArm;
    use ResourceBindingRole::Target;
    let mut h = Harness::default();
    let set = h.open();
    let (t, id) = h.timer();
    let (_, set_id, _) = h.resources.typed_owner(set, ResourceKindV1::ReadinessSet).unwrap();
    for (first, period) in [(None, None), (Some(1), Some(None)), (Some(1), Some(Some(0)))] {
        let reply = h.timer_op(t, MonotonicTimerArm { first, period });
        assert_eq!(reply.outcome, io(IoErrorIdentityV1::InvalidInput), "{first:?}, {period:?}");
        assert_eq!(reply.resource_bindings, [(Target, id)]);
        assert_eq!(h.backend.timer_calls, 0);
    }
    for interest in [ReadinessInterestV1::Writable, ReadinessInterestV1::PeerClosed, ReadinessInterestV1::ChildExited] {
        let reply = h.register_mode(set, t, TIMER, interest, ReadinessModeV1::LevelTriggered, TIMER_TAG);
        assert_eq!(reply.outcome, io(IoErrorIdentityV1::InvalidInput), "{interest:?}");
        assert_eq!(reply.resource_bindings, [(Target, set_id)]);
        assert_eq!(h.backend.controls, 0);
    }
    h.timer_arm(t, timer_deadline(3000), None);
    assert_eq!(h.backend.timer_calls, 1);
    assert_eq!(h.register(set, t, TIMER, ReadinessInterestV1::Readable, TIMER_TAG), ok(CanonicalReplyV1::Unit));
    assert_eq!(h.backend.controls, 1);
}

// The kernel and the registry are process-wide. The signal rows need the
// same controlled singleton population even when the test harness is parallel.
static SIGNAL_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());
const SIGNAL_KIND: ResourceKindV1 = ResourceKindV1::SignalClaim;
const SIGNAL_TAG: u16 = 31;
const USER1: u8 = 1 << SignalV1::User1.index();
const USER2: u8 = 1 << SignalV1::User2.index();

fn open_signal(h: &mut Harness, signals: u8) -> HostDispatchReplyV1 {
    h.dispatch(HostOpV1::SignalClaimOpen, ResourceInputsV1::None,
        CanonicalRequestV1::SignalClaimOpen { signals })
}

fn acquire_signal(h: &mut Harness, signals: u8) -> ResourceTokenV1 {
    let reply = open_signal(h, signals);
    assert!(matches!(reply.outcome, CanonicalOutcomeV1::Success(
        CanonicalReplyV1::ResourceAcquired { resource_kind: SIGNAL_KIND, .. }
    )), "{:?}", reply.outcome);
    reply.resource_token.unwrap()
}

fn take_signal(h: &mut Harness, claim: ResourceTokenV1) -> HostDispatchReplyV1 {
    h.dispatch(HostOpV1::SignalClaimTake, ResourceInputsV1::Target(claim),
        CanonicalRequestV1::SignalClaimTake)
}

#[allow(unsafe_code)]
fn send_to_program_thread(signal: SignalV1) {
    // SAFETY: only the test's own current thread is the signal recipient.
    assert_eq!(unsafe { libc::syscall(libc::SYS_tgkill, libc::getpid(), libc::gettid(), signal.to_raw()) }, 0);
}

fn signal_ready() -> CanonicalOutcomeV1 {
    ready(ReadinessEventV1::MemberReady(SIGNAL_TAG, ReadinessInterestV1::Readable), vec![])
}

fn registered_claim(h: &mut Harness, mode: ReadinessModeV1) -> (ResourceTokenV1, ResourceTokenV1) {
    let set = h.open();
    let claim = acquire_signal(h, USER1 | USER2);
    let reg = h.register_mode(set, claim, SIGNAL_KIND, ReadinessInterestV1::Readable, mode, SIGNAL_TAG);
    assert_eq!(reg.outcome, ok(CanonicalReplyV1::Unit), "{mode:?}");
    (set, claim)
}

/// Durable invariant: edges follow pending transitions, not send count.
#[test]
fn signal_claim_edge_coalesces_only_the_same_pending_signal() {
    let _serial = SIGNAL_TEST.lock().unwrap();
    let mut h = Harness::default();
    let (set, claim) = registered_claim(&mut h, ReadinessModeV1::EdgeTriggered);
    send_to_program_thread(SignalV1::User1);
    assert_eq!(h.wait(set, Some(timer_deadline(10_000))), signal_ready());
    assert_eq!(h.wait(set, Some(timer_deadline(100))), expired(), "no second report");
    send_to_program_thread(SignalV1::User1);
    assert_eq!(h.wait(set, Some(timer_deadline(100))), expired(), "coalesced repeat");
    send_to_program_thread(SignalV1::User2);
    assert_eq!(h.wait(set, Some(timer_deadline(10_000))), signal_ready(), "distinct arrival");
    let taken = [take_signal(&mut h, claim).outcome, take_signal(&mut h, claim).outcome];
    for signal in [SignalV1::User1, SignalV1::User2] {
        assert!(taken.contains(&ok(CanonicalReplyV1::SignalReceived(signal))), "{taken:?}");
    }
    assert_eq!(take_signal(&mut h, claim).outcome, ok(CanonicalReplyV1::WouldBlock));
    send_to_program_thread(SignalV1::User1);
    assert_eq!(h.wait(set, Some(timer_deadline(10_000))), signal_ready(), "after drain");
}

/// Durable invariant: a registered claim obeys one-shot rearm and release.
#[test]
fn signal_claim_one_shot_rearm_and_release_report_once() {
    let _serial = SIGNAL_TEST.lock().unwrap();
    let mut h = Harness::default();
    let (set, claim) = registered_claim(&mut h, ReadinessModeV1::OneShot);
    send_to_program_thread(SignalV1::User1);
    assert_eq!(h.wait(set, Some(timer_deadline(10_000))), signal_ready());
    send_to_program_thread(SignalV1::User2);
    assert_eq!(h.wait(set, Some(timer_deadline(100))), expired());
    assert_eq!(h.rearm(set, SIGNAL_TAG).outcome, ok(CanonicalReplyV1::Unit));
    assert_eq!(h.wait(set, Some(timer_deadline(10_000))), signal_ready());
    h.release(claim);
    assert_eq!(h.wait(set, Some(timer_deadline(10_000))), ready(ReadinessEventV1::MemberReleased(SIGNAL_TAG), vec![]));
    assert_eq!(h.wait(set, Some(timer_deadline(100))), expired());
    let closed = CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(ResourceErrorV1::Closed));
    assert_eq!(take_signal(&mut h, claim).outcome, closed);
    assert_eq!(h.register(set, claim, SIGNAL_KIND, ReadinessInterestV1::Readable, SIGNAL_TAG), closed);
}

/// Durable invariant: invalid masks and fit refusals do not enter the backend.
#[test]
fn signal_claim_invalid_overlap_disjoint_and_interest_admission() {
    let _serial = SIGNAL_TEST.lock().unwrap();
    let mut h = Harness::default();
    let set = h.open();
    for signals in [0, 0x20, 0x80 | USER1] {
        let reply = open_signal(&mut h, signals);
        assert_eq!(reply.outcome, io(IoErrorIdentityV1::InvalidInput));
        assert_eq!(reply.resource_token, None);
        assert_eq!(h.backend.signal_opens, 0);
    }
    let claim = acquire_signal(&mut h, USER1);
    std::thread::spawn(|| {
        assert!(signal::child_mask().unwrap().is_none(), "the claim did not add bits on this thread");
    }).join().unwrap();
    assert_eq!(open_signal(&mut h, USER1 | USER2).outcome, io(IoErrorIdentityV1::AlreadyExists));
    assert_eq!(h.backend.signal_opens, 1, "overlap never calls signalfd");
    let disjoint = acquire_signal(&mut h, USER2);
    for interest in [ReadinessInterestV1::Writable, ReadinessInterestV1::PeerClosed, ReadinessInterestV1::ChildExited] {
        let refusal = h.register_mode(set, claim, SIGNAL_KIND, interest, ReadinessModeV1::LevelTriggered, SIGNAL_TAG);
        assert_eq!(refusal.outcome, io(IoErrorIdentityV1::InvalidInput), "{interest:?}");
        assert!(matches!(refusal.resource_bindings.as_slice(), [(ResourceBindingRole::Target, _)]));
        assert_eq!(h.backend.controls, 0);
    }
    assert_eq!(h.register(set, claim, SIGNAL_KIND, ReadinessInterestV1::Readable, SIGNAL_TAG), ok(CanonicalReplyV1::Unit));
    assert_eq!(h.backend.controls, 1);
    send_to_program_thread(SignalV1::User2);
    assert_eq!(h.wait(set, Some(timer_deadline(100))), expired(), "disjoint signal");
    assert_eq!(take_signal(&mut h, disjoint).outcome, ok(CanonicalReplyV1::SignalReceived(SignalV1::User2)));
    h.release(claim);
    acquire_signal(&mut h, USER1);
}
