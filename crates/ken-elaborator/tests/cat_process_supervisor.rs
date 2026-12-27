use std::{collections::BTreeSet, path::PathBuf};

use ken_elaborator::ElabEnv;
use ken_kernel::GlobalId;

fn with_providers() -> ([PathBuf; 1], ElabEnv) {
    let roots = [PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")];
    let mut env = ElabEnv::new().expect("strict prelude");
    for provider in [
        "Data.Numeric.Nat.Arithmetic",
        "Core.Logic.Transport",
        "Core.Classes.LawfulClasses",
        "Data.Numeric.Nat.Order",
        "Data.Collections.Derived",
        "Data.Collections.List",
    ] {
        env.elaborate_module_from_roots(&roots, provider)
            .unwrap_or_else(|error| panic!("preload {provider}: {error:?}"));
    }
    (roots, env)
}

/// Durable invariant. MEASURED: the kernel's nonempty trusted identity set is
/// unchanged across the package load. CLAIMED: the checked policy adds no
/// assumptions. GAP: provider trust is inherited; the exact provider preload
/// isolates the policy's contribution and makes no claim about host execution.
#[test]
fn supervisor_package_adds_no_trusted_identities() {
    let (roots, mut env) = with_providers();
    let before: BTreeSet<GlobalId> = env.env.trusted_base().into_iter().collect();
    assert!(!before.is_empty(), "the pre-source floor must be present");
    let checked = env
        .elaborate_module_from_roots(&roots, "Capability.Process.Supervisor")
        .expect("check the transition and all its proofs");
    assert!(
        !checked.is_empty(),
        "the package must contribute checked declarations"
    );
    let after: BTreeSet<GlobalId> = env.env.trusted_base().into_iter().collect();
    eprintln!("Supervisor trust: {} -> {}", before.len(), after.len());
    assert_eq!(after, before, "Supervisor changed the trusted identity set");
}

/// A client that states each public law of the package in full and proves it
/// with the law itself.
const LAWS: &str = r#"
import Capability.Process.Supervisor
  (ChildSpec, ChildSlot, SupervisorState, SupervisorEvent, SupervisorAction, SupervisorStep,
   MkChildSpec, RestartOnFailure, SlotLive, Supervising, MkSupervisorState, MkSupervisorStep,
   ChildEnded, StopRequested, SpawnChild, ExitSupervisor,
   supervisor_start, supervisor_step, step_state, step_actions, run_events, spawns_of,
   planned_bound, any_spawn, exit_allowed, spawns_within,
   restarts_within_bound, no_spawn_after_stop, exit_only_when_idle,
   spawned_children_are_planned)
import Core.Classes.LawfulClasses (IsTrue, leq_nat)
import Data.Collections.Derived (list_append)
import Data.Collections.List (length)

theorem client_restarts
      (plan : List ChildSpec) (index : Nat) (events : List SupervisorEvent)
    : IsTrue
        (leq_nat
          (spawns_of index (run_events (step_state (supervisor_start plan)) events))
          (planned_bound index plan)) =
  restarts_within_bound plan index events

theorem client_no_spawn
      (state : SupervisorState) (events : List SupervisorEvent)
    : Equal Bool
        (any_spawn (run_events state (Cons SupervisorEvent StopRequested events)))
        False =
  no_spawn_after_stop state events

theorem client_exit_idle
      (state : SupervisorState) (event : SupervisorEvent)
    : IsTrue (exit_allowed (supervisor_step state event)) =
  exit_only_when_idle state event

theorem client_planned
      (plan : List ChildSpec) (events : List SupervisorEvent)
    : IsTrue
        (spawns_within
          (length ChildSpec plan)
          (list_append
            SupervisorAction
            (step_actions (supervisor_start plan))
            (run_events (step_state (supervisor_start plan)) events))) =
  spawned_children_are_planned plan events
"#;

/// The words of the laws, each on a case where it says no, or counts.
const WORDS: &str = r#"
const one : Nat = Suc Zero

const one_live : SupervisorState =
  MkSupervisorState Supervising (Cons ChildSlot (SlotLive one) (Nil ChildSlot))

const failure : List SupervisorEvent =
  Cons SupervisorEvent (ChildEnded Zero True) (Nil SupervisorEvent)

fn only (action : SupervisorAction) : List SupervisorAction =
  Cons SupervisorAction action (Nil SupervisorAction)

theorem a_spawn_counts : Equal Nat (spawns_of Zero (only (SpawnChild Zero))) one = Proved

theorem the_bound_is_the_plan (name : Bytes) (arguments : List Bytes) (bound : Nat)
    : Equal Nat
        (planned_bound
          Zero
          (Cons ChildSpec
            (MkChildSpec name arguments (RestartOnFailure bound))
            (Nil ChildSpec)))
        bound = Refl

theorem a_running_supervisor_restarts
    : Equal Bool (any_spawn (run_events one_live failure)) True = Proved

theorem an_exit_with_a_live_child_is_seen
    : Equal Bool (exit_allowed (MkSupervisorStep one_live (only ExitSupervisor))) False = Proved

theorem a_child_outside_the_plan_is_seen
    : Equal Bool (spawns_within one (only (SpawnChild one))) False = Proved
"#;

/// Durable invariant. MEASURED: a client states the four public laws of
/// Capability.Process.Supervisor in full and proves each by citing the package,
/// with no new trusted identity; and each word of those statements says no, or
/// counts, on a small closed case. CLAIMED: the restart policy is proved,
/// condition 3 of the exit in `docs/program/10-linux-abi-completion.md`
/// section 6. THE GAP: the example's own loop is not part of the laws.
#[test]
fn supervisor_proves_its_public_laws() {
    let (roots, mut env) = with_providers();
    env.elaborate_module_from_roots(&roots, "Capability.Process.Supervisor")
        .expect("check the transition and all its proofs");
    let before: BTreeSet<GlobalId> = env.env.trusted_base().into_iter().collect();
    env.elaborate_file(&[LAWS, WORDS].concat())
        .expect("a client can cite each law as it is stated here");
    let after: BTreeSet<GlobalId> = env.env.trusted_base().into_iter().collect();
    assert_eq!(after, before, "the laws must not be assumed");
}
