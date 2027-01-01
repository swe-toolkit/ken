//! The checked target exports the member's own lifetime, not the set's.

use ken_elaborator::compiler_driver::{compile_checked_target_denotation, CompilerSource};
use ken_elaborator::export::{emit_checked_target_export, ResourceLifetimeBindingPoint};
use ken_host::{HostOpV1, ResourceBindingRole, ResourceKindV1};

const SOURCE: &str = r#"
program capabilities FS FullAccess, Net Unix, Process, RootExecution Allow

import Capability.Net.Stream (SocketAddress, socket_unix_path, with_socket_listener, with_socket_connection)
import Capability.Net.Datagram (with_datagram_socket)
import Capability.Process.Child (ChildPipe, spawn_plan, take_stdin, take_stdout, withChild, with_stdin, with_stdout)
import Capability.Process.Exit (host_bind, host_pure)
import Capability.System.Readiness (with_readiness_set, with_event_counter, event_counter_add, event_counter_take, with_monotonic_timer, monotonic_timer_arm, monotonic_timer_disarm, monotonic_timer_take, with_signal_claim, signal_claim_take, Signal, User1, Nonblocking, readiness_register, ReadableInterest, WritableInterest, ChildExitedInterest, LevelTriggered)
import Capability.System.Resource (ResourceBodyResult, ResourceBodyOk, ResourceBodyErr, ResourceBracketResult, ResourceBracketOk)

proc after_register
      (action : HostIO FullAccess (Result ResourceError Unit))
      (next : HostIO FullAccess (ResourceBodyResult Unit Unit))
    : HostIO FullAccess (ResourceBodyResult Unit Unit) visits [FS, Net, Process] =
  host_bind FullAccess (Result ResourceError Unit) (ResourceBodyResult Unit Unit) action
    (λobserved. match observed {
      Ok _ ↦ next;
      Err _ ↦ host_pure FullAccess (ResourceBodyResult Unit Unit) (ResourceBodyErr Unit Unit MkUnit)
    })

proc as_body (action : HostIO FullAccess (Result ResourceError (ResourceBracketResult Unit Unit)))
    : HostIO FullAccess (ResourceBodyResult Unit Unit) visits [FS, Net, Process] =
  host_bind FullAccess (Result ResourceError (ResourceBracketResult Unit Unit)) (ResourceBodyResult Unit Unit) action
    (λobserved. match observed {
      Ok (ResourceBracketOk _) ↦ host_pure FullAccess (ResourceBodyResult Unit Unit) (ResourceBodyOk Unit Unit MkUnit);
      Ok _ ↦ host_pure FullAccess (ResourceBodyResult Unit Unit) (ResourceBodyErr Unit Unit MkUnit);
      Err _ ↦ host_pure FullAccess (ResourceBodyResult Unit Unit) (ResourceBodyErr Unit Unit MkUnit)
    })

proc register_counter (set : Resource ResourceKind.ReadinessSet)
      (counter : Resource ResourceKind.EventCounter)
    : HostIO FullAccess (ResourceBodyResult Unit Unit) visits [FS, Net, Process] =
  after_register
    (readiness_register FullAccess set ResourceKind.EventCounter counter ReadableInterest LevelTriggered (7 : UInt16))
    (host_bind FullAccess (Result ResourceError (Nonblocking Unit)) (ResourceBodyResult Unit Unit)
      (event_counter_add FullAccess counter 1)
      (λ_. host_bind FullAccess (Result ResourceError (Nonblocking UInt64)) (ResourceBodyResult Unit Unit)
        (event_counter_take FullAccess counter)
        (λ_. host_pure FullAccess (ResourceBodyResult Unit Unit) (ResourceBodyOk Unit Unit MkUnit))))

proc register_timer (set : Resource ResourceKind.ReadinessSet)
      (timer : Resource ResourceKind.MonotonicTimer)
    : HostIO FullAccess (ResourceBodyResult Unit Unit) visits [FS, Net, Process] =
  after_register
    (readiness_register FullAccess set ResourceKind.MonotonicTimer timer ReadableInterest LevelTriggered (8 : UInt16))
    (after_register
      (monotonic_timer_arm FullAccess timer (Deadline.MkDeadline (MonotonicInstant.MkMonotonicInstant 0)) (None Int))
      (after_register (monotonic_timer_disarm FullAccess timer)
        (host_bind FullAccess (Result ResourceError (Nonblocking UInt64)) (ResourceBodyResult Unit Unit)
          (monotonic_timer_take FullAccess timer)
          (λ_. host_pure FullAccess (ResourceBodyResult Unit Unit) (ResourceBodyOk Unit Unit MkUnit)))))

proc register_signal_claim (set : Resource ResourceKind.ReadinessSet)
      (claim : Resource ResourceKind.SignalClaim)
    : HostIO FullAccess (ResourceBodyResult Unit Unit) visits [FS, Net, Process] =
  after_register
    (readiness_register FullAccess set ResourceKind.SignalClaim claim ReadableInterest LevelTriggered (9 : UInt16))
    (host_bind FullAccess (Result ResourceError (Nonblocking Signal)) (ResourceBodyResult Unit Unit)
      (signal_claim_take FullAccess claim)
      (λ_. host_pure FullAccess (ResourceBodyResult Unit Unit) (ResourceBodyOk Unit Unit MkUnit)))

proc register_counters (set : Resource ResourceKind.ReadinessSet) (counter : Resource ResourceKind.EventCounter)
    : HostIO FullAccess (ResourceBodyResult Unit Unit) visits [FS, Net, Process] =
  host_bind FullAccess (ResourceBodyResult Unit Unit) (ResourceBodyResult Unit Unit)
    (register_counter set counter)
    (λ_. host_bind FullAccess (ResourceBodyResult Unit Unit) (ResourceBodyResult Unit Unit)
      (as_body (with_monotonic_timer FullAccess Unit Unit (register_timer set)))
      (λ_. as_body (with_signal_claim FullAccess Unit Unit (Cons Signal User1 (Nil Signal)) (register_signal_claim set))))

proc register_pipes (child : Resource ResourceKind.ChildProcess)
      (set : Resource ResourceKind.ReadinessSet)
    : HostIO FullAccess (ResourceBodyResult Unit Unit) visits [FS, Process, Net] =
  host_bind FullAccess (Result ResourceError (Resource ResourceKind.PipeRead)) (ResourceBodyResult Unit Unit)
    (take_stdout FullAccess child)
    (λoutcome. match outcome {
      Ok stdout ↦ after_register
        (readiness_register FullAccess set ResourceKind.PipeRead stdout ReadableInterest LevelTriggered (5 : UInt16))
        (host_bind FullAccess (Result ResourceError (Resource ResourceKind.PipeWrite)) (ResourceBodyResult Unit Unit)
          (take_stdin FullAccess child)
          (λtaken. match taken {
            Ok stdin ↦ after_register
              (readiness_register FullAccess set ResourceKind.PipeWrite stdin WritableInterest LevelTriggered (6 : UInt16))
              (as_body (with_event_counter FullAccess Unit Unit (register_counters set)));
            Err _ ↦ host_pure FullAccess (ResourceBodyResult Unit Unit) (ResourceBodyErr Unit Unit MkUnit)
          }));
      Err _ ↦ host_pure FullAccess (ResourceBodyResult Unit Unit) (ResourceBodyErr Unit Unit MkUnit)
    })

proc all_members (cap : Cap FullAccess) (stream_address : SocketAddress) (datagram_address : SocketAddress)
      (set : Resource ResourceKind.ReadinessSet)
    : HostIO FullAccess (ResourceBodyResult Unit Unit) visits [FS, Net, Process] =
  as_body (with_socket_listener FullAccess Unit Unit cap stream_address
    (λlistener. after_register
      (readiness_register FullAccess set ResourceKind.SocketListener listener ReadableInterest LevelTriggered (1 : UInt16))
      (as_body (with_socket_connection FullAccess Unit Unit cap stream_address
        (λstream. after_register
          (readiness_register FullAccess set ResourceKind.SocketStream stream ReadableInterest LevelTriggered (2 : UInt16))
          (as_body (with_datagram_socket FullAccess Unit Unit cap datagram_address
            (λdatagram. after_register
              (readiness_register FullAccess set ResourceKind.SocketDatagram datagram ReadableInterest LevelTriggered (3 : UInt16))
              (as_body (withChild FullAccess Unit Unit cap
                (with_stdin
                  (with_stdout
                    (spawn_plan (bytes_encode "/bin/true") (Cons Bytes (bytes_encode "true") (Nil Bytes)))
                    ChildPipe)
                  ChildPipe)
                (λchild. after_register
                  (readiness_register FullAccess set ResourceKind.ChildProcess child ChildExitedInterest LevelTriggered (4 : UInt16))
                  (register_pipes child set))))))))))))

proc main (_input : ProcessInput) (caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS, Net, Process] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦ match socket_unix_path (bytes_encode "./stream.sock") {
      Ok stream_address ↦ match socket_unix_path (bytes_encode "./datagram.sock") {
        Ok datagram_address ↦ host_bind FullAccess (Result ResourceError (ResourceBracketResult Unit Unit)) ExitCode
          (with_readiness_set FullAccess Unit Unit (all_members cap stream_address datagram_address))
          (λoutcome. match outcome {
            Ok (ResourceBracketOk _) ↦ host_pure FullAccess ExitCode ExitCode.Success;
            Ok _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (71 : UInt8));
            Err _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (72 : UInt8))
          });
        Err _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (73 : UInt8))
      };
      Err _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (74 : UInt8))
    }
  }
"#;

/// Durable invariant. MEASURED: the checked export has the member-use site
/// just before settlement in each relevant plan, not in the set's plan.
/// CLAIMED: a registration correlates to the lifetime of its member. GAP:
/// the export is a static template; the host tests pin the emitted bindings.
#[test]
fn exported_lifetime_plans_bind_each_registrable_member_kind() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    // Stack watermarking on x86_64 Linux (test profile) measured a peak of
    // 1,877,952 bytes (1.791 MiB) from the worker stack top through elaboration
    // and export. Provision 4 MiB: 2,316,352 bytes (2.209 MiB) of headroom.
    let obligation = std::thread::Builder::new()
        .name("px12-readiness-member-export".into())
        .stack_size(4 * 1024 * 1024)
        .spawn(move || {
            let target = compile_checked_target_denotation(
                "px12_readiness_member_export",
                CompilerSource::new("src/main.ken", SOURCE).with_roots(vec![root]),
                "main",
            )
            .expect("alias-free checked readiness denotation");
            emit_checked_target_export(&target, &[], &Default::default(), vec![], vec![])
                .expect("checked readiness export")
                .resource_lifetime_obligation
                .expect("readiness resource-lifetime obligation")
        })
        .expect("stated readiness export stack")
        .join()
        .expect("readiness export completes");
    let plans = obligation.plans;
    let kinds = [
        ResourceKindV1::SocketListener,
        ResourceKindV1::SocketStream,
        ResourceKindV1::SocketDatagram,
        ResourceKindV1::ChildProcess,
        ResourceKindV1::PipeRead,
        ResourceKindV1::PipeWrite,
        ResourceKindV1::EventCounter,
        ResourceKindV1::MonotonicTimer,
        ResourceKindV1::SignalClaim,
    ];
    for kind in kinds {
        assert!(
            plans.iter().any(|p| p.resource_kind == kind),
            "missing {kind:?} lifetime plan"
        );
    }
    let set = plans
        .iter()
        .find(|p| p.resource_kind == ResourceKindV1::ReadinessSet)
        .expect("readiness set lifetime plan");
    let expected = [
        ResourceLifetimeBindingPoint {
            operation: HostOpV1::ReadinessRegister,
            role: ResourceBindingRole::Member,
        },
        ResourceLifetimeBindingPoint {
            operation: HostOpV1::ResourceRelease,
            role: ResourceBindingRole::Target,
        },
    ];
    let mut violations = Vec::new();
    for p in plans.iter().filter(|p| kinds.contains(&p.resource_kind)) {
        if !p.require_same_at.ends_with(&expected) {
            violations.push(format!(
                "{:?}: missing final Member then release sites",
                p.resource_kind
            ));
        }
    }
    if set
        .require_same_at
        .iter()
        .any(|site| site.role == ResourceBindingRole::Member)
    {
        violations.push("ReadinessSet must have no Member site".into());
    }
    let counter = plans
        .iter()
        .find(|p| p.resource_kind == ResourceKindV1::EventCounter)
        .expect("event counter lifetime plan");
    assert_eq!(
        counter.bind_at,
        ResourceLifetimeBindingPoint {
            operation: HostOpV1::EventCounterOpen,
            role: ResourceBindingRole::Target,
        }
    );
    assert_eq!(
        counter.require_same_at,
        [
            ResourceLifetimeBindingPoint {
                operation: HostOpV1::EventCounterAdd,
                role: ResourceBindingRole::Target
            },
            ResourceLifetimeBindingPoint {
                operation: HostOpV1::EventCounterTake,
                role: ResourceBindingRole::Target
            },
            expected[0],
            expected[1],
        ]
    );
    let timer = plans.iter().find(|p| p.resource_kind == ResourceKindV1::MonotonicTimer)
        .expect("monotonic timer lifetime plan");
    assert_eq!(timer.bind_at, ResourceLifetimeBindingPoint {
        operation: HostOpV1::MonotonicTimerOpen, role: ResourceBindingRole::Target,
    });
    assert_eq!(timer.require_same_at, [
        ResourceLifetimeBindingPoint { operation: HostOpV1::MonotonicTimerArm, role: ResourceBindingRole::Target },
        ResourceLifetimeBindingPoint { operation: HostOpV1::MonotonicTimerDisarm, role: ResourceBindingRole::Target },
        ResourceLifetimeBindingPoint { operation: HostOpV1::MonotonicTimerTake, role: ResourceBindingRole::Target },
        expected[0], expected[1],
    ]);
    let claim = plans.iter().find(|p| p.resource_kind == ResourceKindV1::SignalClaim)
        .expect("signal claim lifetime plan");
    assert_eq!(claim.bind_at, ResourceLifetimeBindingPoint {
        operation: HostOpV1::SignalClaimOpen, role: ResourceBindingRole::Target,
    });
    assert_eq!(claim.require_same_at, [
        ResourceLifetimeBindingPoint { operation: HostOpV1::SignalClaimTake, role: ResourceBindingRole::Target },
        expected[0], expected[1],
    ]);
    let member_count = plans
        .iter()
        .flat_map(|p| &p.require_same_at)
        .filter(|site| site.role == ResourceBindingRole::Member)
        .count();
    if member_count == 0 {
        violations.push("Member-site count must be at least 1, got 0".into());
    }
    assert!(
        violations.is_empty(),
        "member lifetime-plan assertions: {violations:?}"
    );
}
