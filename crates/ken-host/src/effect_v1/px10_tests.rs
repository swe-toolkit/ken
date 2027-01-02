use super::*;
use crate::test_support::{wait_until_blocked, Blocked};
use std::io::Read;

struct ProcessBackend;
impl HostEffectBackendV1 for ProcessBackend {
    fn console_write(&mut self, _: ConsoleStreamV1, _: &[u8]) -> Result<(), IoErrorIdentityV1> {
        Err(IoErrorIdentityV1::Unsupported)
    }
    fn console_flush(&mut self, _: ConsoleStreamV1) -> Result<(), IoErrorIdentityV1> {
        Err(IoErrorIdentityV1::Unsupported)
    }
    fn console_is_terminal(&mut self, _: ConsoleStreamV1) -> bool { false }
    fn fs_read_file(&mut self, _: &CapabilityGrantV1, _: &[u8]) -> Result<Vec<u8>, FileErrorCauseV1> {
        Err(FileErrorCauseV1::Io(IoErrorIdentityV1::Unsupported))
    }
    fn fs_write_file(&mut self, _: &CapabilityGrantV1, _: &[u8], _: CreatePolicyV1, _: &[u8])
        -> Result<(), FileErrorCauseV1> {
        Err(FileErrorCauseV1::Io(IoErrorIdentityV1::Unsupported))
    }
}

// Promise class: durable invariant. MEASURED: the shared production dispatcher
// rejects a full-FS token without EXECUTE and, with a declared grant, exposes
// stdout bytes and a typed cached exit via its real glibc backend. CLAIMED:
// Process declaration adds spawn authority without changing existing FullAccess.
// THE GAP: the public Ken prelude and native C path need independent end-to-end
// witnesses; this component test alone does not establish either one.
#[test]
fn process_dispatch_requires_declared_execute_and_releases_child_pipes_before_wait() {
    let mut backend = ProcessBackend;
    let mut revocation = crate::RevocationDomain::default();
    let mut capabilities = CapabilityTableV1::default();
    let plain = capabilities.insert(CapabilityGrantV1::mint_root(
        program_caps_fs_trace_identity_v1(),
        crate::Cap::mint(crate::AUTH_FULL_ACCESS, "FS"), &mut revocation,
    ));
    let declared = capabilities.insert(CapabilityGrantV1::mint_root(
        program_caps_fs_trace_identity_v1(),
        crate::Cap::mint(crate::AUTH_FULL_ACCESS, "FS").with_declared_process_grant(), &mut revocation,
    ));
    let mut resources = ResourceTableV1::default();
    let open = CanonicalRequestV1::ProcessPlanOpen { program: b"/bin/echo".to_vec() };
    macro_rules! dispatch {
        ($backend:expr, $resources:expr, $op:expr, $cap:expr, $input:expr, $request:expr) => {
            dispatch_host_op_v1($backend, &capabilities, &revocation, $resources,
                                $op, $cap, $input, $request).unwrap()
        };
    }
    let denied = dispatch!(&mut backend, &mut resources, HostOpV1::ProcessPlanOpen,
        Some(plain), ResourceInputsV1::None, &open);
    assert_eq!(denied.outcome, CanonicalOutcomeV1::Error(SemanticErrorV1::Io(
        IoErrorIdentityV1::CapabilityDenied)));
    assert!(denied.resource_token.is_none());

    let accepted = dispatch!(&mut backend, &mut resources, HostOpV1::ProcessPlanOpen,
        Some(declared), ResourceInputsV1::None, &open);
    assert!(matches!(accepted.outcome, CanonicalOutcomeV1::Success(
        CanonicalReplyV1::ResourceAcquired { resource_kind: ResourceKindV1::SpawnPlan, .. })));
    let plan = accepted.resource_token.unwrap();
    for argument in [b"caller-zero".as_slice(), b"PX10-ALIVE".as_slice()] {
        let pushed = dispatch!(&mut backend, &mut resources, HostOpV1::ProcessPlanPush,
            None, ResourceInputsV1::Target(plan),
            &CanonicalRequestV1::ProcessPlanPush {
                field: 0, first: argument.to_vec(), second: Vec::new(), scalar: 0,
            });
        assert_eq!(pushed.outcome, CanonicalOutcomeV1::Success(CanonicalReplyV1::Unit));
    }
    let pushed = dispatch!(&mut backend, &mut resources, HostOpV1::ProcessPlanPush,
        None, ResourceInputsV1::Target(plan),
        &CanonicalRequestV1::ProcessPlanPush {
            field: 2, first: Vec::new(), second: Vec::new(), scalar: 1,
        });
    assert_eq!(pushed.outcome, CanonicalOutcomeV1::Success(CanonicalReplyV1::Unit));

    let child_reply = dispatch!(&mut backend, &mut resources, HostOpV1::ProcessSpawn,
        None, ResourceInputsV1::Target(plan), &CanonicalRequestV1::ProcessSpawn);
    assert!(matches!(child_reply.outcome, CanonicalOutcomeV1::Success(
        CanonicalReplyV1::ResourceAcquired { resource_kind: ResourceKindV1::ChildProcess, .. })));
    let child = child_reply.resource_token.unwrap();
    let consumed = dispatch!(&mut backend, &mut resources, HostOpV1::ProcessSpawn,
        None, ResourceInputsV1::Target(plan), &CanonicalRequestV1::ProcessSpawn);
    assert_eq!(consumed.outcome, CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(
        ResourceErrorV1::Closed)));

    let pipe_reply = dispatch!(&mut backend, &mut resources, HostOpV1::ProcessTakePipe,
        None, ResourceInputsV1::Target(child),
        &CanonicalRequestV1::ProcessTakePipe { fd: 1 });
    assert!(matches!(pipe_reply.outcome, CanonicalOutcomeV1::Success(
        CanonicalReplyV1::ResourceAcquired { resource_kind: ResourceKindV1::PipeRead, .. })));
    let pipe = pipe_reply.resource_token.unwrap();
    let again = dispatch!(&mut backend, &mut resources, HostOpV1::ProcessTakePipe,
        None, ResourceInputsV1::Target(child),
        &CanonicalRequestV1::ProcessTakePipe { fd: 1 });
    assert_eq!(again.outcome, CanonicalOutcomeV1::Error(SemanticErrorV1::Io(
        IoErrorIdentityV1::InvalidInput)));
    let buffer = dispatch!(&mut backend, &mut resources, HostOpV1::BufferAllocate,
        None, ResourceInputsV1::None, &CanonicalRequestV1::BufferAllocate { capacity: 64 })
        .resource_token.unwrap();
    let read = dispatch!(&mut backend, &mut resources, HostOpV1::ResourceStreamRead,
        None, ResourceInputsV1::FileBuffer { file: pipe, buffer },
        &CanonicalRequestV1::ResourceStreamRead { buffer_start: 0, length: 64 });
    assert!(matches!(read.outcome, CanonicalOutcomeV1::Success(
        CanonicalReplyV1::ReadProgress(ReadProgressV1::ReadSome { .. }))));
    let frozen = dispatch!(&mut backend, &mut resources, HostOpV1::BufferFreeze,
        None, ResourceInputsV1::BufferSpanTarget { target: buffer, span_origin: buffer },
        &CanonicalRequestV1::BufferFreeze { start: 0, length: 11 });
    assert_eq!(frozen.outcome, CanonicalOutcomeV1::Success(
        CanonicalReplyV1::Bytes(b"PX10-ALIVE\n".to_vec())));
    for _ in 0..2 {
        let waited = dispatch!(&mut backend, &mut resources, HostOpV1::ProcessWait,
            None, ResourceInputsV1::Target(child), &CanonicalRequestV1::ProcessWait);
        assert_eq!(waited.outcome, CanonicalOutcomeV1::Success(
            CanonicalReplyV1::ChildExit(crate::ChildExitV1::Exited(0))));
    }
    let settled = dispatch!(&mut backend, &mut resources, HostOpV1::ResourceRelease,
        None, ResourceInputsV1::Target(child), &CanonicalRequestV1::ResourceRelease);
    assert!(matches!(settled.outcome, CanonicalOutcomeV1::Success(
        CanonicalReplyV1::ResourceSettlement(ResourceSettlementObservationV1 {
            resource_kind: ResourceKindV1::ChildProcess,
            outcome: ResourceSettlementOutcomeV1::Released, ..
        }))));
    let closed = dispatch!(&mut backend, &mut resources, HostOpV1::ResourceStreamRead,
        None, ResourceInputsV1::FileBuffer { file: pipe, buffer },
        &CanonicalRequestV1::ResourceStreamRead { buffer_start: 0, length: 1 });
    assert_eq!(closed.outcome, CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(
        ResourceErrorV1::Closed)));
    assert!(resources.finalize_all_with(&mut backend).iter().all(|settled|
        settled.resource_kind == ResourceKindV1::Buffer));
}

/// Promise class: normative compatibility vector for the public Linux signal
/// numbers that end a child; durable invariant for Target admission and held
/// identity. MEASURED: each signal through ProcessSignal returns Unit and a
/// matching waited Signaled exit; 0, 4 and the numbers of the signals that stop
/// a child terminal-refuse while the held child lives. CLAIMED: only these
/// numbers and 18, which has the next row, can be sent to a child resource by
/// this operation. THE GAP: a raw PID send to a different process needs the
/// decoy mutation; that is not implied by a matching exit on this child.
#[test]
fn process_signal_ends_a_child_and_refuses_invalid_numbers() {
    let mut backend = ProcessBackend;
    for signal in [1_u64, 2, 3, 9, 10, 12, 15] {
        let mut revocation = crate::RevocationDomain::default();
        let provenance = revocation.mint_root();
        let mut plan = crate::SpawnPlanV1::new(b"/bin/sh".to_vec()).unwrap();
        for arg in [
            b"sh".as_slice(),
            b"-c".as_slice(),
            b"ulimit -c 0; printf x; exec sleep 30".as_slice(),
        ] {
            plan.push_argument(arg.to_vec()).unwrap();
        }
        plan.set_stdio(1, crate::ChildStdioV1::Pipe).unwrap();
        let mut child = plan.spawn().unwrap();
        let mut ready = [0_u8; 1];
        std::fs::File::from(child.take_pipe(1).unwrap())
            .read_exact(&mut ready)
            .unwrap();
        assert_eq!(ready, *b"x");
        // The ready byte precedes `exec sleep`; SIGKILL alone has no delivery
        // witness, so it must land past the loader. Catchable signals keep
        // their existing timing (CI-TEST-KILL-AFTER-LOADER).
        if signal == 9 {
            wait_until_blocked(child.pid(), Blocked::Sleep);
        }
        let mut resources = ResourceTableV1::default();
        let (token, _) = resources.insert_child(child, provenance);
        let capabilities = CapabilityTableV1::default();
        let request = CanonicalRequestV1::ProcessSignal { signal };
        let dispatched = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::ProcessSignal,
            None,
            ResourceInputsV1::Target(token),
            &request,
        )
        .unwrap();
        assert_eq!(
            dispatched.outcome,
            CanonicalOutcomeV1::Success(CanonicalReplyV1::Unit)
        );
        let waited = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::ProcessWait,
            None,
            ResourceInputsV1::Target(token),
            &CanonicalRequestV1::ProcessWait,
        )
        .unwrap();
        assert_eq!(
            waited.outcome,
            CanonicalOutcomeV1::Success(CanonicalReplyV1::ChildExit(crate::ChildExitV1::Signaled(
                signal as u8
            )))
        );
        let cached = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::ProcessSignal,
            None,
            ResourceInputsV1::Target(token),
            &request,
        )
        .unwrap();
        assert_eq!(
            cached.outcome,
            CanonicalOutcomeV1::Error(SemanticErrorV1::Io(IoErrorIdentityV1::Other(libc::ESRCH)))
        );
        resources.finalize_all_with(&mut backend);
    }

    for invalid in [0_u64, 4, 19, 20, 21, 22] {
        let mut revocation = crate::RevocationDomain::default();
        let provenance = revocation.mint_root();
        let mut plan = crate::SpawnPlanV1::new(b"/bin/sh".to_vec()).unwrap();
        for arg in [
            b"sh".as_slice(),
            b"-c".as_slice(),
            b"printf x; exec sleep 30".as_slice(),
        ] {
            plan.push_argument(arg.to_vec()).unwrap();
        }
        plan.set_stdio(1, crate::ChildStdioV1::Pipe).unwrap();
        let mut child = plan.spawn().unwrap();
        let mut ready = [0];
        std::fs::File::from(child.take_pipe(1).unwrap())
            .read_exact(&mut ready)
            .unwrap();
        let mut resources = ResourceTableV1::default();
        let (token, _) = resources.insert_child(child, provenance);
        let capabilities = CapabilityTableV1::default();
        let denied = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            HostOpV1::ProcessSignal,
            None,
            ResourceInputsV1::Target(token),
            &CanonicalRequestV1::ProcessSignal { signal: invalid },
        );
        assert!(matches!(
            denied,
            Err(TerminalErrorV1::MalformedHostAbiField)
        ));
        let (owner, _, _) = resources
            .typed_owner_mut(token, ResourceKindV1::ChildProcess)
            .unwrap();
        let ResourceOwnerV1::Child(child) = owner else {
            unreachable!()
        };
        assert_child_lives_before_cleanup(&mut child.process);
        wait_until_blocked(child.process.pid(), Blocked::Sleep);
        child.process.send_signal(libc::SIGKILL).unwrap();
        assert_eq!(
            child.process.wait().unwrap(),
            crate::ChildExitV1::Signaled(9),
            "invalid signal {invalid} reached child before refusal"
        );
        resources.finalize_all_with(&mut backend);
    }
}

/// Promise class: normative compatibility vector for number 18. MEASURED: a
/// child that has stopped itself gets TERM and then 18 through ProcessSignal,
/// and is waited for. CLAIMED: 18 is admitted as the other numbers are, and
/// lets a stopped child go on to the end that TERM gives it. THE GAP: that
/// TERM alone does not end it is a row of `px10_signal_child` in ken-cli.
#[test]
fn process_signal_continues_a_stopped_child() {
    let mut backend = ProcessBackend;
    let mut revocation = crate::RevocationDomain::default();
    let provenance = revocation.mint_root();
    let mut plan = crate::SpawnPlanV1::new(b"/bin/sh".to_vec()).unwrap();
    for arg in [b"sh".as_slice(), b"-c", b"kill -STOP $$; exec sleep 30"] {
        plan.push_argument(arg.to_vec()).unwrap();
    }
    let child = plan.spawn().unwrap();
    let stat = format!("/proc/{}/stat", child.pid());
    let started = std::time::Instant::now();
    loop {
        let text = std::fs::read_to_string(&stat).unwrap();
        // A tracer, as in CI, makes the letter a small one.
        if text.rsplit_once(") ").unwrap().1.starts_with(['T', 't']) {
            break;
        }
        assert!(started.elapsed() < std::time::Duration::from_secs(60), "{text}");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let mut resources = ResourceTableV1::default();
    let (token, _) = resources.insert_child(child, provenance);
    let capabilities = CapabilityTableV1::default();
    for (operation, request, reply) in [
        (
            HostOpV1::ProcessSignal,
            CanonicalRequestV1::ProcessSignal { signal: 15 },
            CanonicalReplyV1::Unit,
        ),
        (
            HostOpV1::ProcessSignal,
            CanonicalRequestV1::ProcessSignal { signal: 18 },
            CanonicalReplyV1::Unit,
        ),
        (
            HostOpV1::ProcessWait,
            CanonicalRequestV1::ProcessWait,
            CanonicalReplyV1::ChildExit(crate::ChildExitV1::Signaled(15)),
        ),
    ] {
        let dispatched = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            operation,
            None,
            ResourceInputsV1::Target(token),
            &request,
        )
        .unwrap();
        assert_eq!(dispatched.outcome, CanonicalOutcomeV1::Success(reply));
    }
    resources.finalize_all_with(&mut backend);
}

// Independent liveness observation before cleanup: an immediate SIGKILL can
// mask a forbidden prior delivery in the eventual wait result. The process
// still held by a pidfd; test observation uses that same stable identity.
fn assert_child_lives_before_cleanup(child: &mut crate::ChildProcessV1) {
    let exited = crate::process_v1::child_pidfd_exited_for_test(child, 250).unwrap();
    if exited {
        let _ = child.send_signal(libc::SIGKILL);
        let _ = child.wait();
    }
    assert!(!exited, "signal reached child before refusal");
}

/// Promise class: durable invariant. A revoked Target refuses signal delivery
/// before the host leaf, while settlement retires the child resource as Closed.
#[test]
fn process_signal_revoked_target_keeps_child_alive_and_settled_target_is_closed() {
    let mut backend = ProcessBackend;
    let mut revocation = crate::RevocationDomain::default();
    let provenance = revocation.mint_root();
    let mut plan = crate::SpawnPlanV1::new(b"/bin/sh".to_vec()).unwrap();
    for arg in [
        b"sh".as_slice(),
        b"-c".as_slice(),
        b"printf x; exec sleep 30".as_slice(),
    ] {
        plan.push_argument(arg.to_vec()).unwrap();
    }
    plan.set_stdio(1, crate::ChildStdioV1::Pipe).unwrap();
    let mut child = plan.spawn().unwrap();
    let mut ready = [0];
    std::fs::File::from(child.take_pipe(1).unwrap())
        .read_exact(&mut ready)
        .unwrap();
    let mut resources = ResourceTableV1::default();
    let (token, _) = resources.insert_child(child, provenance);
    assert!(revocation.revoke(provenance));
    let capabilities = CapabilityTableV1::default();
    let signal = CanonicalRequestV1::ProcessSignal { signal: 15 };
    let denied = dispatch_host_op_v1(
        &mut backend,
        &capabilities,
        &revocation,
        &mut resources,
        HostOpV1::ProcessSignal,
        None,
        ResourceInputsV1::Target(token),
        &signal,
    )
    .unwrap();
    assert_eq!(
        denied.outcome,
        CanonicalOutcomeV1::Error(SemanticErrorV1::Io(IoErrorIdentityV1::Revoked))
    );
    let (owner, _, _) = resources
        .typed_owner_mut(token, ResourceKindV1::ChildProcess)
        .unwrap();
    let ResourceOwnerV1::Child(child) = owner else {
        unreachable!()
    };
    assert_child_lives_before_cleanup(&mut child.process);
    wait_until_blocked(child.process.pid(), Blocked::Sleep);
    child.process.send_signal(libc::SIGKILL).unwrap();
    assert_eq!(
        child.process.wait().unwrap(),
        crate::ChildExitV1::Signaled(9),
        "revoked signal reached the live child"
    );
    resources.finalize_all_with(&mut backend);
    let closed = dispatch_host_op_v1(
        &mut backend,
        &capabilities,
        &revocation,
        &mut resources,
        HostOpV1::ProcessSignal,
        None,
        ResourceInputsV1::Target(token),
        &signal,
    )
    .unwrap();
    assert_eq!(
        closed.outcome,
        CanonicalOutcomeV1::Error(SemanticErrorV1::Resource(ResourceErrorV1::Closed))
    );
}

/// Records the changes that reach it.
#[derive(Default)]
struct NicenessBackend(Vec<crate::NicenessChangeV1>);
impl HostEffectBackendV1 for NicenessBackend {
    fn console_write(&mut self, _: ConsoleStreamV1, _: &[u8]) -> Result<(), IoErrorIdentityV1> {
        Err(IoErrorIdentityV1::Unsupported)
    }
    fn console_flush(&mut self, _: ConsoleStreamV1) -> Result<(), IoErrorIdentityV1> {
        Err(IoErrorIdentityV1::Unsupported)
    }
    fn console_is_terminal(&mut self, _: ConsoleStreamV1) -> bool {
        false
    }
    fn fs_read_file(
        &mut self,
        _: &CapabilityGrantV1,
        _: &[u8],
    ) -> Result<Vec<u8>, FileErrorCauseV1> {
        Err(FileErrorCauseV1::Io(IoErrorIdentityV1::Unsupported))
    }
    fn fs_write_file(
        &mut self,
        _: &CapabilityGrantV1,
        _: &[u8],
        _: CreatePolicyV1,
        _: &[u8],
    ) -> Result<(), FileErrorCauseV1> {
        Err(FileErrorCauseV1::Io(IoErrorIdentityV1::Unsupported))
    }
    fn change_niceness(
        &mut self,
        change: crate::NicenessChangeV1,
    ) -> Result<(), IoErrorIdentityV1> {
        self.0.push(change);
        Ok(())
    }
}

/// Promise class: durable authority invariant (spec 38 §1.11.5, 62 §1).
///
/// MEASURED: the answer of the shared dispatcher to a change of the niceness, and the changes
/// that reach the backend: without a capability, with one that no table holds, without EXECUTE,
/// with it, and with the same one after it was revoked. CLAIMED: only a live Process grant can
/// change the niceness, and a refusal is a plain host error, not one about a file. THE GAP:
/// what the public Ken operation answers is seen in `cat_host_niceness`.
#[test]
fn a_change_of_the_niceness_needs_a_live_process_grant() {
    let mut revocation = crate::RevocationDomain::default();
    let mut capabilities = CapabilityTableV1::default();
    let full = || crate::Cap::mint(crate::AUTH_FULL_ACCESS, "FS");
    let identity = program_caps_fs_trace_identity_v1;
    let plain =
        capabilities.insert(CapabilityGrantV1::mint_root(identity(), full(), &mut revocation));
    let declared = capabilities.insert(CapabilityGrantV1::mint_root(
        identity(),
        full().with_declared_process_grant(),
        &mut revocation,
    ));
    let change = crate::NicenessChangeV1::of(false, 3).unwrap();
    let mut backend = NicenessBackend::default();
    let mut ask = |capability, revocation: &crate::RevocationDomain| {
        let reply = dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            revocation,
            &mut ResourceTableV1::default(),
            HostOpV1::ProcessChangeNiceness,
            capability,
            ResourceInputsV1::None,
            &CanonicalRequestV1::ProcessChangeNiceness { change },
        )
        .unwrap();
        (reply.outcome, std::mem::take(&mut backend.0))
    };
    let refused = |error| (CanonicalOutcomeV1::Error(SemanticErrorV1::Io(error)), vec![]);
    let unknown = CapabilityTokenV1::from_erased_identity(u64::MAX);
    for capability in [None, Some(unknown), Some(plain)] {
        let denied = refused(IoErrorIdentityV1::CapabilityDenied);
        assert_eq!(ask(capability, &revocation), denied, "{capability:?}");
    }
    let done = (CanonicalOutcomeV1::Success(CanonicalReplyV1::Unit), vec![change]);
    assert_eq!(ask(Some(declared), &revocation), done);
    assert!(capabilities.resolve(declared).unwrap().revoke(&mut revocation));
    assert_eq!(ask(Some(declared), &revocation), refused(IoErrorIdentityV1::Revoked));
}
