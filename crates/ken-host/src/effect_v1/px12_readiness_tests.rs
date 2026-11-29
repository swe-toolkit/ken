//! §1.16 host witnesses, including refusal order and the syscall boundary.

use super::*;
use crate::RevocationDomain;
use std::io::Write;
use std::os::fd::BorrowedFd;
use std::os::unix::net::UnixStream;

#[derive(Default)]
struct CountingBackend {
    controls: usize,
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
    fn readiness_control(
        &mut self,
        epoll: BorrowedFd<'_>,
        member: BorrowedFd<'_>,
        add: Option<(u16, ReadinessInterestV1)>,
    ) -> Result<(), IoErrorIdentityV1> {
        self.controls += 1;
        readiness::control(epoll, member, add)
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
            crate::Cap::mint(crate::AUTH_FULL, "FS")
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
        self.dispatch(
            HostOpV1::ReadinessRegister,
            ResourceInputsV1::ReadinessMember { set, member },
            CanonicalRequestV1::ReadinessRegister {
                kind,
                interest,
                mode: ReadinessModeV1::LevelTriggered,
                tag,
            },
        )
        .outcome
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

    let mut plan = crate::SpawnPlanV1::new(b"/bin/true".to_vec()).unwrap();
    plan.push_argument(b"true".to_vec()).unwrap();
    let (child, _) = h
        .resources
        .insert_child(plan.spawn().unwrap(), grant.revocation_node);
    assert_eq!(
        h.register(
            set,
            child,
            ResourceKindV1::ChildProcess,
            ReadinessInterestV1::ChildExited,
            9
        ),
        io(IoErrorIdentityV1::Unsupported)
    );
    assert_eq!(h.backend.controls, 3);
    h.release(child);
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
