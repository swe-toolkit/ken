# Capability.Process.Supervisor

Plan child restarts and shutdown as checked, pure state transitions.

## Contents

[Motivation](#motivation), [Definition](#definition), [Using it](#using-it),
[Laws & proofs](#laws--proofs), [Design notes](#design-notes),
[References](#references), [Trust & derivation](#trust--derivation).

## Motivation

Keep the policy for starting, restarting and stopping children separate from
process effects. The policy consumes ordered events and emits actions tagged
by plan index. A caller can inspect or prove properties of that sequence
without starting any children or depending on a clock.

## Definition

A plan is a `List ChildSpec`. Each entry contains an executable path, an
argument vector with the caller's `argv[0]` first, and a restart policy. The
slot at the same index holds the remaining restart budget or is retired.
`ChildEnded` carries that index and a failure flag; `StopRequested` is the
same event regardless of how the caller received it.

### Plan, transition and public laws

```ken
import Core.Classes.LawfulClasses (IsTrue, bool_and, bool_not, bool_or, leq_nat)

import Core.Logic.OrdResult (OrdResult, Lt, Eq, Gt)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived (list_append, nth)

import Data.Collections.List (length)

import Data.Numeric.Nat.Arithmetic (add)

import Data.Numeric.Nat.Order (compare, leq_nat_add_left_bound, lt_nat)

pub data RestartPolicy = NeverRestart | RestartOnFailure Nat

export NeverRestart, RestartOnFailure

pub data ChildSpec = MkChildSpec Bytes (List Bytes) RestartPolicy

export MkChildSpec

pub data ChildSlot = SlotLive Nat | SlotRetired

export SlotLive, SlotRetired

pub data SupervisorPhase = Supervising | ShuttingDown

export Supervising, ShuttingDown

pub data SupervisorState = MkSupervisorState SupervisorPhase (List ChildSlot)

export MkSupervisorState

pub data SupervisorEvent = ChildEnded Nat Bool | StopRequested

export ChildEnded, StopRequested

pub data SupervisorAction = SpawnChild Nat | TerminateChild Nat | ExitSupervisor

export SpawnChild, TerminateChild, ExitSupervisor

pub data SupervisorStep = MkSupervisorStep SupervisorState (List SupervisorAction)

export MkSupervisorStep

pub fn supervisor_start (plan : List ChildSpec) : SupervisorStep =
  MkSupervisorStep
    (MkSupervisorState Supervising (initial_slots plan))
    (list_append
      SupervisorAction
      (spawn_from Zero plan)
      (exit_when (any_live (initial_slots plan))))

pub fn supervisor_step (state : SupervisorState) (event : SupervisorEvent) : SupervisorStep =
  match state {
    MkSupervisorState phase slots ↦
      match event {
        ChildEnded index failed ↦
          MkSupervisorStep
            (MkSupervisorState phase (ended_slots phase failed index slots))
            (ended_actions
              index
              (ended_restarts phase failed index slots)
              (ended_slots phase failed index slots));
        StopRequested ↦
          match phase {
            ShuttingDown ↦
              MkSupervisorStep (MkSupervisorState ShuttingDown slots) (Nil SupervisorAction);
            Supervising ↦
              MkSupervisorStep
                (MkSupervisorState ShuttingDown slots)
                (list_append
                  SupervisorAction
                  (terminate_live Zero slots)
                  (exit_when (any_live slots)))
          }
      }
  }

pub theorem restarts_within_bound
      (plan : List ChildSpec) (index : Nat) (events : List SupervisorEvent)
    : IsTrue
        (leq_nat
          (spawns_of index (run_events (step_state (supervisor_start plan)) events))
          (planned_bound index plan)) =
  trans
    Bool
    (leq_nat
      (spawns_of index (run_events (step_state (supervisor_start plan)) events))
      (planned_bound index plan))
    (leq_nat
      (spawns_of index (run_events (step_state (supervisor_start plan)) events))
      (restarts_left index (initial_slots plan)))
    True
    (cong
      Nat
      Bool
      (planned_bound index plan)
      (restarts_left index (initial_slots plan))
      (λz. leq_nat (spawns_of index (run_events (step_state (supervisor_start plan)) events)) z)
      (sym
        Nat
        (restarts_left index (initial_slots plan))
        (planned_bound index plan)
        (initial_left plan index)))
    (run_spawn_budget index events (step_state (supervisor_start plan)))

pub theorem no_spawn_after_stop
      (state : SupervisorState) (events : List SupervisorEvent)
    : Equal Bool
        (any_spawn (run_events state (Cons SupervisorEvent StopRequested events)))
        False =
  match state {
    MkSupervisorState phase slots ↦
      match phase {
        ShuttingDown ↦ stopping_never_spawns events slots;
        Supervising ↦
          trans
            Bool
            (any_spawn
              (list_append
                SupervisorAction
                (list_append
                  SupervisorAction
                  (terminate_live Zero slots)
                  (exit_when (any_live slots)))
                (run_events (MkSupervisorState ShuttingDown slots) events)))
            (any_spawn (run_events (MkSupervisorState ShuttingDown slots) events))
            False
            (trans
              Bool
              (any_spawn
                (list_append
                  SupervisorAction
                  (list_append
                    SupervisorAction
                    (terminate_live Zero slots)
                    (exit_when (any_live slots)))
                  (run_events (MkSupervisorState ShuttingDown slots) events)))
              (any_spawn
                (list_append
                  SupervisorAction
                  (exit_when (any_live slots))
                  (run_events (MkSupervisorState ShuttingDown slots) events)))
              (any_spawn (run_events (MkSupervisorState ShuttingDown slots) events))
              (terminate_no_spawn
                (exit_when (any_live slots))
                (run_events (MkSupervisorState ShuttingDown slots) events)
                slots
                Zero)
              (exit_no_spawn
                (any_live slots)
                (run_events (MkSupervisorState ShuttingDown slots) events)))
            (stopping_never_spawns events slots)
      }
  }

pub theorem exit_only_when_idle
      (state : SupervisorState) (event : SupervisorEvent)
    : IsTrue (exit_allowed (supervisor_step state event)) =
  match state {
    MkSupervisorState phase slots ↦
      match event {
        ChildEnded target failed ↦
          ended_exit_allowed
            target
            (ended_slots phase failed target slots)
            (ended_restarts phase failed target slots);
        StopRequested ↦
          match phase {
            ShuttingDown ↦ Proved;
            Supervising ↦
              trans
                Bool
                (bool_or
                  (bool_not
                    (any_exit
                      (list_append
                        SupervisorAction
                        (terminate_live Zero slots)
                        (exit_when (any_live slots)))))
                  (bool_not (any_live slots)))
                (bool_or
                  (bool_not (any_exit (exit_when (any_live slots))))
                  (bool_not (any_live slots)))
                True
                (cong
                  Bool
                  Bool
                  (any_exit
                    (list_append
                      SupervisorAction
                      (terminate_live Zero slots)
                      (exit_when (any_live slots))))
                  (any_exit (exit_when (any_live slots)))
                  (λb. bool_or (bool_not b) (bool_not (any_live slots)))
                  (terminate_no_exit (exit_when (any_live slots)) slots Zero))
                (exit_when_allowed (any_live slots))
          }
      }
  }

pub theorem spawned_children_are_planned
      (plan : List ChildSpec) (events : List SupervisorEvent)
    : IsTrue
        (spawns_within
          (length ChildSpec plan)
          (list_append
            SupervisorAction
            (step_actions (supervisor_start plan))
            (run_events (step_state (supervisor_start plan)) events))) =
  let
    count = length ChildSpec plan;
    spawns = spawn_from Zero plan;
    exits = exit_when (any_live (initial_slots plan));
    later = run_events (step_state (supervisor_start plan)) events
  in
    trans
      Bool
      (spawns_within
        count
        (list_append SupervisorAction (list_append SupervisorAction spawns exits) later))
      (spawns_within
        count
        (list_append SupervisorAction spawns (list_append SupervisorAction exits later)))
      True
      (cong
        (List SupervisorAction)
        Bool
        (list_append SupervisorAction (list_append SupervisorAction spawns exits) later)
        (list_append SupervisorAction spawns (list_append SupervisorAction exits later))
        (λz. spawns_within count z)
        ((proof assoc for list_append) SupervisorAction spawns exits later))
      (spawn_from_within
        plan
        (length ChildSpec plan)
        (list_append
          SupervisorAction
          (exit_when (any_live (initial_slots plan)))
          (run_events (step_state (supervisor_start plan)) events))
        Zero
        (leq_rewrite_left
          (add Zero (length ChildSpec plan))
          (length ChildSpec plan)
          (length ChildSpec plan)
          ((proof zero_l for add) (length ChildSpec plan))
          ((proof refl for leq_nat) (length ChildSpec plan)))
        (trans
          Bool
          (spawns_within
            (length ChildSpec plan)
            (list_append
              SupervisorAction
              (exit_when (any_live (initial_slots plan)))
              (run_events (step_state (supervisor_start plan)) events)))
          (spawns_within
            (length ChildSpec plan)
            (run_events (step_state (supervisor_start plan)) events))
          True
          (exit_within
            (length ChildSpec plan)
            (any_live (initial_slots plan))
            (run_events (step_state (supervisor_start plan)) events))
          (within_rewrite
            (length ChildSpec plan)
            (length ChildSlot (initial_slots plan))
            (run_events (step_state (supervisor_start plan)) events)
            (sym
              Nat
              (length ChildSlot (initial_slots plan))
              (length ChildSpec plan)
              (initial_length plan))
            (run_within events (step_state (supervisor_start plan))))))
```

### Observers

Use `step_state` and `step_actions` to consume a step. The other observers
summarize a plan, state, or action trace for clients and proofs.

```ken
pub fn policy_bound (policy : RestartPolicy) : Nat =
  match policy {
    NeverRestart ↦ Zero;
    RestartOnFailure bound ↦ bound
  }

pub fn child_bound (spec : ChildSpec) : Nat =
  match spec {
    MkChildSpec _ _ policy ↦ policy_bound policy
  }

pub fn planned_bound (index : Nat) (plan : List ChildSpec) : Nat =
  match nth ChildSpec index plan {
    None ↦ Zero;
    Some spec ↦ child_bound spec
  }

pub fn initial_slots (plan : List ChildSpec) : List ChildSlot =
  match plan {
    Nil ↦ Nil ChildSlot;
    Cons spec rest ↦ Cons ChildSlot (SlotLive (child_bound spec)) (initial_slots rest)
  }

pub fn any_live (slots : List ChildSlot) : Bool =
  match slots {
    Nil ↦ False;
    Cons slot rest ↦
      match slot {
        SlotLive _ ↦ True;
        SlotRetired ↦ any_live rest
      }
  }

pub fn step_state (step : SupervisorStep) : SupervisorState =
  match step {
    MkSupervisorStep state _ ↦ state
  }

pub fn step_actions (step : SupervisorStep) : List SupervisorAction =
  match step {
    MkSupervisorStep _ actions ↦ actions
  }

pub fn state_slots (state : SupervisorState) : List ChildSlot =
  match state {
    MkSupervisorState _ slots ↦ slots
  }

pub fn run_events
      (state : SupervisorState) (events : List SupervisorEvent)
    : List SupervisorAction =
  match events {
    Nil ↦ Nil SupervisorAction;
    Cons event rest ↦
      list_append
        SupervisorAction
        (step_actions (supervisor_step state event))
        (run_events (step_state (supervisor_step state event)) rest)
  }

pub fn spawns_of (index : Nat) (actions : List SupervisorAction) : Nat =
  match actions {
    Nil ↦ Zero;
    Cons action rest ↦ count_if (spawns_child index action) (spawns_of index rest)
  }

pub fn any_spawn (actions : List SupervisorAction) : Bool =
  match actions {
    Nil ↦ False;
    Cons action rest ↦
      match action {
        SpawnChild _ ↦ True;
        TerminateChild _ ↦ any_spawn rest;
        ExitSupervisor ↦ any_spawn rest
      }
  }

pub fn any_exit (actions : List SupervisorAction) : Bool =
  match actions {
    Nil ↦ False;
    Cons action rest ↦
      match action {
        SpawnChild _ ↦ any_exit rest;
        TerminateChild _ ↦ any_exit rest;
        ExitSupervisor ↦ True
      }
  }

pub fn spawns_within (count : Nat) (actions : List SupervisorAction) : Bool =
  match actions {
    Nil ↦ True;
    Cons action rest ↦
      match action {
        SpawnChild index ↦ bool_and (lt_nat index count) (spawns_within count rest);
        TerminateChild _ ↦ spawns_within count rest;
        ExitSupervisor ↦ spawns_within count rest
      }
  }

pub fn exit_allowed (step : SupervisorStep) : Bool =
  match step {
    MkSupervisorStep state actions ↦
      bool_or (bool_not (any_exit actions)) (bool_not (any_live (state_slots state)))
  }
```

### Private helpers and lemmas

The transition helpers operate on individual slots and traverse the plan or
slot list. The lemmas relate those traversals to the action observers.

```ken
fn slot_restarts (phase : SupervisorPhase) (failed : Bool) (slot : ChildSlot) : Bool =
  match phase {
    ShuttingDown ↦ False;
    Supervising ↦
      match slot {
        SlotRetired ↦ False;
        SlotLive left ↦
          match failed {
            False ↦ False;
            True ↦
              match left {
                Zero ↦ False;
                Suc _ ↦ True
              }
          }
      }
  }

fn slot_after (phase : SupervisorPhase) (failed : Bool) (slot : ChildSlot) : ChildSlot =
  match phase {
    ShuttingDown ↦ SlotRetired;
    Supervising ↦
      match slot {
        SlotRetired ↦ SlotRetired;
        SlotLive left ↦
          match failed {
            False ↦ SlotRetired;
            True ↦
              match left {
                Zero ↦ SlotRetired;
                Suc rest ↦ SlotLive rest
              }
          }
      }
  }

fn ended_restarts
      (phase : SupervisorPhase) (failed : Bool) (index : Nat) (slots : List ChildSlot)
    : Bool =
  match slots {
    Nil ↦ False;
    Cons slot rest ↦
      match index {
        Zero ↦ slot_restarts phase failed slot;
        Suc k ↦ ended_restarts phase failed k rest
      }
  }

fn ended_slots
      (phase : SupervisorPhase) (failed : Bool) (index : Nat) (slots : List ChildSlot)
    : List ChildSlot =
  match slots {
    Nil ↦ Nil ChildSlot;
    Cons slot rest ↦
      match index {
        Zero ↦ Cons ChildSlot (slot_after phase failed slot) rest;
        Suc k ↦ Cons ChildSlot slot (ended_slots phase failed k rest)
      }
  }

fn exit_when (live : Bool) : List SupervisorAction =
  match live {
    True ↦ Nil SupervisorAction;
    False ↦ Cons SupervisorAction ExitSupervisor (Nil SupervisorAction)
  }

fn ended_actions
      (index : Nat) (restarts : Bool) (slots : List ChildSlot)
    : List SupervisorAction =
  match restarts {
    True ↦ Cons SupervisorAction (SpawnChild index) (Nil SupervisorAction);
    False ↦ exit_when (any_live slots)
  }

fn terminate_live (index : Nat) (slots : List ChildSlot) : List SupervisorAction =
  match slots {
    Nil ↦ Nil SupervisorAction;
    Cons slot rest ↦
      match slot {
        SlotLive _ ↦
          Cons SupervisorAction (TerminateChild index) (terminate_live (Suc index) rest);
        SlotRetired ↦ terminate_live (Suc index) rest
      }
  }

fn spawn_from (index : Nat) (plan : List ChildSpec) : List SupervisorAction =
  match plan {
    Nil ↦ Nil SupervisorAction;
    Cons _ rest ↦ Cons SupervisorAction (SpawnChild index) (spawn_from (Suc index) rest)
  }

fn same_index (left : Nat) (right : Nat) : Bool =
  match compare left right {
    Lt ↦ False;
    Eq ↦ True;
    Gt ↦ False
  }

fn count_if (hit : Bool) (count : Nat) : Nat =
  match hit {
    True ↦ Suc count;
    False ↦ count
  }

fn spawns_child (index : Nat) (action : SupervisorAction) : Bool =
  match action {
    SpawnChild other ↦ same_index index other;
    TerminateChild _ ↦ False;
    ExitSupervisor ↦ False
  }

fn slot_left (slot : ChildSlot) : Nat =
  match slot {
    SlotLive left ↦ left;
    SlotRetired ↦ Zero
  }

fn restarts_left (index : Nat) (slots : List ChildSlot) : Nat =
  match slots {
    Nil ↦ Zero;
    Cons slot rest ↦
      match index {
        Zero ↦ slot_left slot;
        Suc k ↦ restarts_left k rest
      }
  }

fn budget_step (hit : Bool) (after : Nat) (before : Nat) : Bool =
  match hit {
    True ↦ leq_nat (Suc after) before;
    False ↦ leq_nat after before
  }

theorem slot_budget
      (phase : SupervisorPhase) (failed : Bool) (slot : ChildSlot)
    : IsTrue
        (budget_step
          (bool_and (slot_restarts phase failed slot) True)
          (slot_left (slot_after phase failed slot))
          (slot_left slot)) =
  match phase {
    ShuttingDown ↦ Proved;
    Supervising ↦
      match slot {
        SlotRetired ↦ Proved;
        SlotLive left ↦
          match failed {
            False ↦ Proved;
            True ↦
              match left {
                Zero ↦ Proved;
                Suc rest ↦ (proof refl for leq_nat) rest
              }
          }
      }
  }

theorem budget_unchanged
      (restarts : Bool) (left : Nat)
    : IsTrue (budget_step (bool_and restarts False) left left) =
  match restarts {
    True ↦ (proof refl for leq_nat) left;
    False ↦ (proof refl for leq_nat) left
  }

theorem ended_budget
      (phase : SupervisorPhase) (failed : Bool) (slots : List ChildSlot)
    : (target : Nat)
      → (index : Nat)
      → IsTrue
        (budget_step
          (bool_and (ended_restarts phase failed target slots) (same_index index target))
          (restarts_left index (ended_slots phase failed target slots))
          (restarts_left index slots)) =
  match slots {
    Nil ↦ λtarget. λindex. Proved;
    Cons slot rest ↦
      λtarget.
        match target {
          Zero ↦
            λindex.
              match index {
                Zero ↦ slot_budget phase failed slot;
                Suc k ↦
                  budget_unchanged (slot_restarts phase failed slot) (restarts_left k rest)
              };
          Suc t ↦
            λindex.
              match index {
                Zero ↦ budget_unchanged (ended_restarts phase failed t rest) (slot_left slot);
                Suc k ↦ ended_budget phase failed rest t k
              }
        }
  }

theorem budget_carry
      (hit : Bool) (count : Nat) (after : Nat) (before : Nat)
    : IsTrue (leq_nat count after)
      → IsTrue (budget_step hit after before)
      → IsTrue (leq_nat (count_if hit count) before) =
  match hit {
    True ↦ λc. λs. (proof trans for leq_nat) (Suc count) (Suc after) before c s;
    False ↦ λc. λs. (proof trans for leq_nat) count after before c s
  }

theorem exit_spawns
      (index : Nat) (live : Bool) (rest : List SupervisorAction)
    : Equal Nat
        (spawns_of index (list_append SupervisorAction (exit_when live) rest))
        (spawns_of index rest) =
  match live {
    True ↦ Refl;
    False ↦ Refl
  }

theorem ended_spawns
      (index : Nat)
      (target : Nat)
      (slots : List ChildSlot)
      (rest : List SupervisorAction)
      (restarts : Bool)
    : Equal Nat
        (spawns_of
          index
          (list_append SupervisorAction (ended_actions target restarts slots) rest))
        (count_if (bool_and restarts (same_index index target)) (spawns_of index rest)) =
  match restarts {
    True ↦ Refl;
    False ↦ exit_spawns index (any_live slots) rest
  }

theorem terminate_spawns
      (index : Nat)
      (tail : List SupervisorAction)
      (rest : List SupervisorAction)
      (slots : List ChildSlot)
    : (from : Nat)
      → Equal Nat
        (spawns_of
          index
          (list_append
            SupervisorAction
            (list_append SupervisorAction (terminate_live from slots) tail)
            rest))
        (spawns_of index (list_append SupervisorAction tail rest)) =
  match slots {
    Nil ↦ λfrom. Refl;
    Cons slot others ↦
      λfrom.
        match slot {
          SlotLive _ ↦ terminate_spawns index tail rest others (Suc from);
          SlotRetired ↦ terminate_spawns index tail rest others (Suc from)
        }
  }

theorem leq_rewrite_left
      (left : Nat) (left2 : Nat) (right : Nat)
    : Equal Nat left left2 → IsTrue (leq_nat left2 right) → IsTrue (leq_nat left right) =
  λe.
    λh.
      trans
        Bool
        (leq_nat left right)
        (leq_nat left2 right)
        True
        (cong Nat Bool left left2 (λz. leq_nat z right) e)
        h

theorem step_spawn_budget
      (index : Nat)
      (rest : List SupervisorAction)
      (state : SupervisorState)
      (event : SupervisorEvent)
    : IsTrue
        (leq_nat
          (spawns_of index rest)
          (restarts_left index (state_slots (step_state (supervisor_step state event)))))
      → IsTrue
        (leq_nat
          (spawns_of
            index
            (list_append SupervisorAction (step_actions (supervisor_step state event)) rest))
          (restarts_left index (state_slots state))) =
  match state {
    MkSupervisorState phase slots ↦
      match event {
        ChildEnded target failed ↦
          λh.
            leq_rewrite_left
              (spawns_of
                index
                (list_append
                  SupervisorAction
                  (ended_actions
                    target
                    (ended_restarts phase failed target slots)
                    (ended_slots phase failed target slots))
                  rest))
              (count_if
                (bool_and (ended_restarts phase failed target slots) (same_index index target))
                (spawns_of index rest))
              (restarts_left index slots)
              (ended_spawns
                index
                target
                (ended_slots phase failed target slots)
                rest
                (ended_restarts phase failed target slots))
              (budget_carry
                (bool_and (ended_restarts phase failed target slots) (same_index index target))
                (spawns_of index rest)
                (restarts_left index (ended_slots phase failed target slots))
                (restarts_left index slots)
                h
                (ended_budget phase failed slots target index));
        StopRequested ↦
          match phase {
            ShuttingDown ↦ λh. h;
            Supervising ↦
              λh.
                leq_rewrite_left
                  (spawns_of
                    index
                    (list_append
                      SupervisorAction
                      (list_append
                        SupervisorAction
                        (terminate_live Zero slots)
                        (exit_when (any_live slots)))
                      rest))
                  (spawns_of index rest)
                  (restarts_left index slots)
                  (trans
                    Nat
                    (spawns_of
                      index
                      (list_append
                        SupervisorAction
                        (list_append
                          SupervisorAction
                          (terminate_live Zero slots)
                          (exit_when (any_live slots)))
                        rest))
                    (spawns_of
                      index
                      (list_append SupervisorAction (exit_when (any_live slots)) rest))
                    (spawns_of index rest)
                    (terminate_spawns index (exit_when (any_live slots)) rest slots Zero)
                    (exit_spawns index (any_live slots) rest))
                  h
          }
      }
  }

theorem run_spawn_budget
      (index : Nat) (events : List SupervisorEvent)
    : (state : SupervisorState)
      → IsTrue
        (leq_nat
          (spawns_of index (run_events state events))
          (restarts_left index (state_slots state))) =
  match events {
    Nil ↦ λstate. Proved;
    Cons event rest ↦
      λstate.
        step_spawn_budget
          index
          (run_events (step_state (supervisor_step state event)) rest)
          state
          event
          (run_spawn_budget index rest (step_state (supervisor_step state event)))
  }

theorem initial_left
      (plan : List ChildSpec)
    : (index : Nat)
      → Equal Nat (restarts_left index (initial_slots plan)) (planned_bound index plan) =
  match plan {
    Nil ↦ λindex. Proved;
    Cons spec rest ↦
      λindex.
        match index {
          Zero ↦ Refl;
          Suc k ↦ initial_left rest k
        }
  }

theorem stopping_restarts_nothing
      (failed : Bool) (slots : List ChildSlot)
    : (target : Nat) → Equal Bool (ended_restarts ShuttingDown failed target slots) False =
  match slots {
    Nil ↦ λtarget. Proved;
    Cons slot rest ↦
      λtarget.
        match target {
          Zero ↦ Proved;
          Suc t ↦ stopping_restarts_nothing failed rest t
        }
  }

theorem exit_no_spawn
      (live : Bool) (rest : List SupervisorAction)
    : Equal Bool
        (any_spawn (list_append SupervisorAction (exit_when live) rest))
        (any_spawn rest) =
  match live {
    True ↦ Refl;
    False ↦ Refl
  }

theorem terminate_no_spawn
      (tail : List SupervisorAction) (rest : List SupervisorAction) (slots : List ChildSlot)
    : (from : Nat)
      → Equal Bool
        (any_spawn
          (list_append
            SupervisorAction
            (list_append SupervisorAction (terminate_live from slots) tail)
            rest))
        (any_spawn (list_append SupervisorAction tail rest)) =
  match slots {
    Nil ↦ λfrom. Refl;
    Cons slot others ↦
      λfrom.
        match slot {
          SlotLive _ ↦ terminate_no_spawn tail rest others (Suc from);
          SlotRetired ↦ terminate_no_spawn tail rest others (Suc from)
        }
  }

theorem stopping_never_spawns
      (events : List SupervisorEvent)
    : (slots : List ChildSlot)
      → Equal Bool
        (any_spawn (run_events (MkSupervisorState ShuttingDown slots) events))
        False =
  match events {
    Nil ↦ λslots. Proved;
    Cons event rest ↦
      λslots.
        match event {
          ChildEnded target failed ↦
            trans
              Bool
              (any_spawn
                (list_append
                  SupervisorAction
                  (ended_actions
                    target
                    (ended_restarts ShuttingDown failed target slots)
                    (ended_slots ShuttingDown failed target slots))
                  (run_events
                    (MkSupervisorState
                      ShuttingDown
                      (ended_slots ShuttingDown failed target slots))
                    rest)))
              (any_spawn
                (list_append
                  SupervisorAction
                  (ended_actions target False (ended_slots ShuttingDown failed target slots))
                  (run_events
                    (MkSupervisorState
                      ShuttingDown
                      (ended_slots ShuttingDown failed target slots))
                    rest)))
              False
              (cong
                Bool
                Bool
                (ended_restarts ShuttingDown failed target slots)
                False
                (λb.
                  any_spawn
                    (list_append
                      SupervisorAction
                      (ended_actions target b (ended_slots ShuttingDown failed target slots))
                      (run_events
                        (MkSupervisorState
                          ShuttingDown
                          (ended_slots ShuttingDown failed target slots))
                        rest)))
                (stopping_restarts_nothing failed slots target))
              (trans
                Bool
                (any_spawn
                  (list_append
                    SupervisorAction
                    (exit_when (any_live (ended_slots ShuttingDown failed target slots)))
                    (run_events
                      (MkSupervisorState
                        ShuttingDown
                        (ended_slots ShuttingDown failed target slots))
                      rest)))
                (any_spawn
                  (run_events
                    (MkSupervisorState
                      ShuttingDown
                      (ended_slots ShuttingDown failed target slots))
                    rest))
                False
                (exit_no_spawn
                  (any_live (ended_slots ShuttingDown failed target slots))
                  (run_events
                    (MkSupervisorState
                      ShuttingDown
                      (ended_slots ShuttingDown failed target slots))
                    rest))
                (stopping_never_spawns rest (ended_slots ShuttingDown failed target slots)));
          StopRequested ↦ stopping_never_spawns rest slots
        }
  }

theorem exit_when_allowed
      (live : Bool)
    : Equal Bool (bool_or (bool_not (any_exit (exit_when live))) (bool_not live)) True =
  match live {
    True ↦ Proved;
    False ↦ Proved
  }

theorem ended_exit_allowed
      (target : Nat) (slots : List ChildSlot) (restarts : Bool)
    : Equal Bool
        (bool_or
          (bool_not (any_exit (ended_actions target restarts slots)))
          (bool_not (any_live slots)))
        True =
  match restarts {
    True ↦ Proved;
    False ↦ exit_when_allowed (any_live slots)
  }

theorem terminate_no_exit
      (tail : List SupervisorAction) (slots : List ChildSlot)
    : (from : Nat)
      → Equal Bool
        (any_exit (list_append SupervisorAction (terminate_live from slots) tail))
        (any_exit tail) =
  match slots {
    Nil ↦ λfrom. Refl;
    Cons slot others ↦
      λfrom.
        match slot {
          SlotLive _ ↦ terminate_no_exit tail others (Suc from);
          SlotRetired ↦ terminate_no_exit tail others (Suc from)
        }
  }

theorem or_true (b : Bool) : Equal Bool (bool_or b True) True =
  match b {
    True ↦ Proved;
    False ↦ Proved
  }

theorem restart_in_range
      (phase : SupervisorPhase) (failed : Bool) (slots : List ChildSlot)
    : (target : Nat)
      → IsTrue
        (bool_or
          (bool_not (ended_restarts phase failed target slots))
          (lt_nat target (length ChildSlot slots))) =
  match slots {
    Nil ↦ λtarget. Proved;
    Cons slot rest ↦
      λtarget.
        match target {
          Zero ↦ or_true (bool_not (slot_restarts phase failed slot));
          Suc t ↦ restart_in_range phase failed rest t
        }
  }

theorem ended_length
      (phase : SupervisorPhase) (failed : Bool) (slots : List ChildSlot)
    : (target : Nat)
      → Equal Nat
        (length ChildSlot (ended_slots phase failed target slots))
        (length ChildSlot slots) =
  match slots {
    Nil ↦ λtarget. Proved;
    Cons slot rest ↦
      λtarget.
        match target {
          Zero ↦ Refl;
          Suc t ↦
            cong
              Nat
              Nat
              (length ChildSlot (ended_slots phase failed t rest))
              (length ChildSlot rest)
              Suc
              (ended_length phase failed rest t)
        }
  }

theorem exit_within
      (count : Nat) (live : Bool) (rest : List SupervisorAction)
    : Equal Bool
        (spawns_within count (list_append SupervisorAction (exit_when live) rest))
        (spawns_within count rest) =
  match live {
    True ↦ Refl;
    False ↦ Refl
  }

theorem ended_within
      (count : Nat)
      (target : Nat)
      (slots : List ChildSlot)
      (rest : List SupervisorAction)
      (restarts : Bool)
    : IsTrue (bool_or (bool_not restarts) (lt_nat target count))
      → IsTrue (spawns_within count rest)
      → IsTrue
        (spawns_within
          count
          (list_append SupervisorAction (ended_actions target restarts slots) rest)) =
  match restarts {
    True ↦
      λin_range.
        λtail.
          (proof intro for bool_and)
            (lt_nat target count)
            (spawns_within count rest)
            in_range
            tail;
    False ↦
      λin_range.
        λtail.
          trans
            Bool
            (spawns_within
              count
              (list_append SupervisorAction (exit_when (any_live slots)) rest))
            (spawns_within count rest)
            True
            (exit_within count (any_live slots) rest)
            tail
  }

theorem terminate_within
      (count : Nat)
      (tail : List SupervisorAction)
      (rest : List SupervisorAction)
      (slots : List ChildSlot)
    : (from : Nat)
      → Equal Bool
        (spawns_within
          count
          (list_append
            SupervisorAction
            (list_append SupervisorAction (terminate_live from slots) tail)
            rest))
        (spawns_within count (list_append SupervisorAction tail rest)) =
  match slots {
    Nil ↦ λfrom. Refl;
    Cons slot others ↦
      λfrom.
        match slot {
          SlotLive _ ↦ terminate_within count tail rest others (Suc from);
          SlotRetired ↦ terminate_within count tail rest others (Suc from)
        }
  }

theorem within_rewrite
      (count : Nat) (count2 : Nat) (actions : List SupervisorAction)
    : Equal Nat count count2
      → IsTrue (spawns_within count2 actions)
      → IsTrue (spawns_within count actions) =
  λe.
    λh.
      trans
        Bool
        (spawns_within count actions)
        (spawns_within count2 actions)
        True
        (cong Nat Bool count count2 (λz. spawns_within z actions) e)
        h

theorem step_within
      (rest : List SupervisorAction) (state : SupervisorState) (event : SupervisorEvent)
    : IsTrue
        (spawns_within
          (length ChildSlot (state_slots (step_state (supervisor_step state event))))
          rest)
      → IsTrue
        (spawns_within
          (length ChildSlot (state_slots state))
          (list_append SupervisorAction (step_actions (supervisor_step state event)) rest)) =
  match state {
    MkSupervisorState phase slots ↦
      match event {
        ChildEnded target failed ↦
          λh.
            ended_within
              (length ChildSlot slots)
              target
              (ended_slots phase failed target slots)
              rest
              (ended_restarts phase failed target slots)
              (restart_in_range phase failed slots target)
              (within_rewrite
                (length ChildSlot slots)
                (length ChildSlot (ended_slots phase failed target slots))
                rest
                (sym
                  Nat
                  (length ChildSlot (ended_slots phase failed target slots))
                  (length ChildSlot slots)
                  (ended_length phase failed slots target))
                h);
        StopRequested ↦
          match phase {
            ShuttingDown ↦ λh. h;
            Supervising ↦
              λh.
                trans
                  Bool
                  (spawns_within
                    (length ChildSlot slots)
                    (list_append
                      SupervisorAction
                      (list_append
                        SupervisorAction
                        (terminate_live Zero slots)
                        (exit_when (any_live slots)))
                      rest))
                  (spawns_within (length ChildSlot slots) rest)
                  True
                  (trans
                    Bool
                    (spawns_within
                      (length ChildSlot slots)
                      (list_append
                        SupervisorAction
                        (list_append
                          SupervisorAction
                          (terminate_live Zero slots)
                          (exit_when (any_live slots)))
                        rest))
                    (spawns_within
                      (length ChildSlot slots)
                      (list_append SupervisorAction (exit_when (any_live slots)) rest))
                    (spawns_within (length ChildSlot slots) rest)
                    (terminate_within
                      (length ChildSlot slots)
                      (exit_when (any_live slots))
                      rest
                      slots
                      Zero)
                    (exit_within (length ChildSlot slots) (any_live slots) rest))
                  h
          }
      }
  }

theorem run_within
      (events : List SupervisorEvent)
    : (state : SupervisorState)
      → IsTrue
        (spawns_within (length ChildSlot (state_slots state)) (run_events state events)) =
  match events {
    Nil ↦ λstate. Proved;
    Cons event rest ↦
      λstate.
        step_within
          (run_events (step_state (supervisor_step state event)) rest)
          state
          event
          (run_within rest (step_state (supervisor_step state event)))
  }

theorem initial_length
      (plan : List ChildSpec)
    : Equal Nat (length ChildSlot (initial_slots plan)) (length ChildSpec plan) =
  match plan {
    Nil ↦ Proved;
    Cons spec rest ↦
      cong
        Nat
        Nat
        (length ChildSlot (initial_slots rest))
        (length ChildSpec rest)
        Suc
        (initial_length rest)
  }

theorem spawn_from_within
      (plan : List ChildSpec) (count : Nat) (rest : List SupervisorAction)
    : (from : Nat)
      → IsTrue (leq_nat (add from (length ChildSpec plan)) count)
      → IsTrue (spawns_within count rest)
      → IsTrue
        (spawns_within count (list_append SupervisorAction (spawn_from from plan) rest)) =
  match plan {
    Nil ↦ λfrom. λfits. λtail. tail;
    Cons spec others ↦
      λfrom.
        λfits.
          λtail.
            (proof intro for bool_and)
              (lt_nat from count)
              (spawns_within
                count
                (list_append SupervisorAction (spawn_from (Suc from) others) rest))
              ((proof from_leq_suc for lt_nat)
                from
                count
                ((proof trans for leq_nat)
                  (Suc from)
                  (Suc (add from (length ChildSpec others)))
                  count
                  (leq_nat_add_left_bound from (length ChildSpec others))
                  fits))
              (spawn_from_within
                others
                count
                rest
                (Suc from)
                (leq_rewrite_left
                  (add (Suc from) (length ChildSpec others))
                  (Suc (add from (length ChildSpec others)))
                  count
                  ((proof suc_l for add) from (length ChildSpec others))
                  fits)
                tail)
  }
```

## Using it

Start with `supervisor_start plan`. Interpret `step_actions` in order and
save `step_state` for the next call to `supervisor_step`. For example, a
single child with `RestartOnFailure 2` starts once and can start twice more
on failure. A successful exit retires that child even with budget remaining.
An empty plan exits without spawning anything.

A live executor maps a nonzero exit, a signal exit, or a spawn or wait error
to `ChildEnded index True`. On `StopRequested` it interprets `TerminateChild`
actions and continues reporting child exits; a second request does not
reissue termination actions. See the
[Linux example](../../../../examples/supervisor/README.md) for the launch
grammar.

## Laws & proofs

| Law | Proof strategy |
| --- | --- |
| `restarts_within_bound` | A spawn spends one unit at the chosen slot. Induction over the events bounds their spawns by the initialized budget. |
| `no_spawn_after_stop` | Neither the stopping step nor steps in `ShuttingDown` emit spawns. Induction preserves that fact for the remaining events. |
| `exit_only_when_idle` | Retirement recomputes liveness before emitting exit; termination actions cannot emit exit themselves. |
| `spawned_children_are_planned` | Starting enumerates only plan indices. A step preserves slot-list length, and a restart requires a slot at its index. List-append associativity combines the start and event traces. |

The first law counts only actions after the initial start. The last law
includes the start actions and proves an index bound, not a host-process
property. The executor uses that index to read both path and argv from the
plan; the package never opens a process or handles a resource.

## Design notes

A shutdown request changes phase before emitting termination actions. Only
end events retire slots. This lets an executor keep waiting for children
instead of treating signal delivery as reaping. The example holds brackets
for children inside the readiness set and signal claim, so on normal
settlement child release precedes claim release.

The Linux executor does not escalate beyond SIGTERM. A child that ignores it
can keep shutdown waiting; escalation would require a clock-driven policy.
A process-group signal can reach both the worker and CLI parent, which can
forward a late copy after the claim restores the program mask. Exit 0 is not
guaranteed for that case; the example exercises signals directed at the CLI
parent PID. Spurious wakes spend the example's finite fuel; exhaustion requests
shutdown through `supervisor_step` and then leaves the brackets to settle.

The example runs in the interpreter. Native lowering does not yet admit
polymorphic applications at inductive type arguments, and the byte-equality
parser also hits a native closure-selection gap through `bytes_deceq_eq`.
Neither is a limitation of the pure transition or its proofs.

## References

[Ken's host contract](../../../../spec/30-surface/38-ffi-io.md) describes
child plans and signals (§1.11), readiness (§1.16), and signal claims
(§1.16.7). The [child](Child.ken.md) and
[readiness](../System/Readiness.ken.md) packages expose those operations to
an executor.

## Trust & derivation

The definition uses ordinary sums, structural recursion on lists and Nat,
and existing list, Boolean, order and transport operations. Its public
surface comprises the plan, state, event, action and step types, the two
transition entry points, the observers, and the four laws above.

Checking the module adds no trusted identity after its provider closure is
loaded. The trust check compares the exact `trusted_base()` identity sets
before and after loading, rather than treating inherited assumptions as new
or proving equality of counts only. This does not prove host behavior: the
example's process and signal observations are checked by interpreter tests.
