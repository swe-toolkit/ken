//! NETWORK-SERVICE AC-1: the pure policy adds no trusted identities.

use ken_elaborator::ElabEnv;
use ken_kernel::GlobalId;
use std::{collections::BTreeSet, path::PathBuf};

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn with_providers() -> ([PathBuf; 1], ElabEnv) {
    let roots = [PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")];
    let mut env = ElabEnv::new().expect("prelude");
    for provider in [
        "Data.Numeric.Nat.Arithmetic",
        "Core.Logic.Transport",
        "Core.Classes.LawfulClasses",
        "Core.Logic.OrdResult",
        "Data.Numeric.Nat.Order",
        "Data.Collections.Derived",
        "Data.Collections.List",
    ] {
        env.elaborate_module_from_roots(&roots, provider)
            .unwrap_or_else(|error| panic!("load {provider}: {error:?}"));
    }
    (roots, env)
}

/// Durable invariant. MEASURED: identities before and after elaborating
/// Capability.Net.LineService in the same environment. CLAIMED: the package
/// and its proofs add no assumptions. GAP: this is a delta, not a claim
/// about the absence of inherited trust or about the effectful example.
#[test]
fn line_service_preserves_the_preloaded_trusted_identity_set() {
    let (roots, mut env) = with_providers();
    let before = trusted(&env);
    let ids = env
        .elaborate_module_from_roots(&roots, "Capability.Net.LineService")
        .expect("the protocol and its laws check");
    let after = trusted(&env);
    eprintln!(
        "LineService: {} checked ids, trust {} -> {}",
        ids.len(),
        before.len(),
        after.len()
    );
    assert_eq!(
        before, after,
        "the protocol must not add trusted identities"
    );
}

/// A client that states each public law of the package in full and proves it
/// with the law itself.
const LAWS: &str = r#"
import Capability.Net.LineService
  (ServiceState, ServiceEvent, ServiceAction, ServiceStep, ConnectionSlot,
   MkServiceState, MkServiceStep, Serving, SlotOpen, SlotClosed,
   ConnectionPending, BytesReceived, ConnectionEnded, StopRequested,
   AcceptConnection, SendReply, CloseConnection, ExitService,
   service_step, step_state, step_actions, state_slots, run_events, replies_in,
   newline_count, replies_within, reply_scope, any_accept, exit_allowed,
   closes_within, close_scope, stays_open,
   responses_need_complete_requests, responses_stay_on_their_connection,
   no_accept_after_stop, exit_only_when_idle, errors_close_only_their_connection,
   other_connections_stay_open)
import Core.Classes.LawfulClasses (IsTrue, leq_nat)

theorem client_need_complete
      (state : ServiceState) (target : Nat) (received : List UInt8)
    : IsTrue
        (leq_nat
          (replies_in (step_actions (service_step state (BytesReceived target received))))
          (newline_count received)) =
  responses_need_complete_requests state target received

theorem client_stay_on_connection
      (state : ServiceState) (event : ServiceEvent)
    : IsTrue (replies_within (reply_scope event) (step_actions (service_step state event))) =
  responses_stay_on_their_connection state event

theorem client_no_accept
      (state : ServiceState) (events : List ServiceEvent)
    : Equal Bool
        (any_accept (run_events state (Cons ServiceEvent StopRequested events)))
        False =
  no_accept_after_stop state events

theorem client_exit_idle
      (state : ServiceState) (event : ServiceEvent)
    : IsTrue (exit_allowed (service_step state event)) =
  exit_only_when_idle state event

theorem client_close_only
      (state : ServiceState) (event : ServiceEvent)
    : IsTrue (closes_within (close_scope event) (step_actions (service_step state event))) =
  errors_close_only_their_connection state event

theorem client_others_open
      (state : ServiceState) (event : ServiceEvent) (index : Nat)
    : IsTrue
        (stays_open
          (close_scope event)
          index
          (state_slots state)
          (state_slots (step_state (service_step state event)))) =
  other_connections_stay_open state event index
"#;

/// The words of the laws, each on a case where it says no, or counts.
const WORDS: &str = r#"
const one : Nat = Suc Zero

const open : ConnectionSlot = SlotOpen (Nil UInt8) one Zero

const two_open : ServiceState =
  MkServiceState Serving
    (Cons ConnectionSlot open (Cons ConnectionSlot open (Nil ConnectionSlot)))

const pending : List ServiceEvent = Cons ServiceEvent ConnectionPending (Nil ServiceEvent)

fn only (action : ServiceAction) : List ServiceAction =
  Cons ServiceAction action (Nil ServiceAction)

theorem a_reply_counts
    : Equal Nat (replies_in (only (SendReply Zero (Nil UInt8)))) one = Proved

theorem no_octets_no_request : Equal Nat (newline_count (Nil UInt8)) Zero = Proved

theorem a_reply_elsewhere_is_seen (received : List UInt8)
    : Equal Bool
        (replies_within
          (reply_scope (BytesReceived Zero received))
          (only (SendReply one (Nil UInt8))))
        False = Proved

theorem a_running_service_accepts
    : Equal Bool (any_accept (run_events two_open pending)) True = Proved

theorem an_exit_with_open_connections_is_seen
    : Equal Bool (exit_allowed (MkServiceStep two_open (only ExitService))) False = Proved

theorem a_close_elsewhere_is_seen
    : Equal Bool
        (closes_within (close_scope (ConnectionEnded Zero)) (only (CloseConnection one)))
        False = Proved

theorem a_close_without_cause_is_seen
    : Equal Bool
        (closes_within (close_scope ConnectionPending) (only (CloseConnection Zero)))
        False = Proved

theorem a_lost_connection_is_seen
    : Equal Bool
        (stays_open
          (close_scope (ConnectionEnded Zero))
          one
          (state_slots two_open)
          (Cons ConnectionSlot open (Cons ConnectionSlot SlotClosed (Nil ConnectionSlot))))
        False = Proved
"#;

/// Durable invariant. MEASURED: a client states the six public laws of
/// Capability.Net.LineService in full and proves each by citing the package,
/// with no new trusted identity; and each word of those statements says no, or
/// counts, on a small closed case. CLAIMED: the protocol of the line service
/// is proved, condition 3 of the exit in `docs/program/10-linux-abi-completion.md`
/// section 6. THE GAP: what counts as a request in the octets received is
/// looked at for none received only, because the kernel does not reduce an
/// octet; the example's own loop is not part of the laws.
#[test]
fn line_service_proves_its_public_laws() {
    let (roots, mut env) = with_providers();
    env.elaborate_module_from_roots(&roots, "Capability.Net.LineService")
        .expect("the protocol and its laws check");
    let before = trusted(&env);
    env.elaborate_file(&[LAWS, WORDS].concat())
        .expect("a client can cite each law as it is stated here");
    assert_eq!(trusted(&env), before, "the laws must not be assumed");
}
