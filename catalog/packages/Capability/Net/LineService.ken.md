# Capability.Net.LineService

Frame byte requests and plan connection-local replies and shutdown.

## Contents

[Motivation](#motivation), [Definition](#definition), [Using it](#using-it),
[Laws & proofs](#laws--proofs), [Design notes](#design-notes),
[References](#references), [Trust & derivation](#trust--derivation).

## Motivation

A stream read may carry part of a request or several requests. Keep framing,
reply numbering, and shutdown in a pure transition so that the caller can
check these decisions without opening a socket or waiting for a signal.

## Definition

`SlotOpen` holds the bytes accumulated so far, the remaining byte allowance,
and the number of replies already issued on that slot. A connection's index
is its zero-based accept ordinal; its replies are numbered from one.

### State, transitions and public laws

```ken
import Core.Classes.LawfulClasses (IsTrue, bool_and, bool_not, bool_or, leq_nat)

import Core.Logic.OrdResult (OrdResult, Lt, Eq, Gt)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived (list_append, nth)

import Data.Collections.List (length)

import Data.Numeric.Nat.Arithmetic (mul)

import Data.Numeric.Nat.Order (compare)

pub data RequestToken = NewlineToken | ByteToken UInt8

export NewlineToken, ByteToken

pub data ConnectionSlot = SlotOpen (List UInt8) Nat Nat | SlotClosed

export SlotOpen, SlotClosed

pub data ServicePhase = Serving | ShuttingDown

export Serving, ShuttingDown

pub data ServiceState = MkServiceState ServicePhase (List ConnectionSlot)

export MkServiceState

pub data ServiceEvent =
  ConnectionPending
  | BytesReceived Nat (List UInt8)
  | ConnectionEnded Nat
  | StopRequested

export ConnectionPending, BytesReceived, ConnectionEnded, StopRequested

pub data ServiceAction =
  AcceptConnection Nat
  | SendReply Nat (List UInt8)
  | CloseConnection Nat
  | ExitService

export AcceptConnection, SendReply, CloseConnection, ExitService

pub data ServiceStep = MkServiceStep ServiceState (List ServiceAction)

export MkServiceStep

pub data EventScope = ScopeNone | ScopeOne Nat | ScopeAll

export ScopeNone, ScopeOne, ScopeAll

pub const service_start : ServiceState = MkServiceState Serving (Nil ConnectionSlot)

pub fn service_step (state : ServiceState) (event : ServiceEvent) : ServiceStep =
  match state {
    MkServiceState phase slots ↦
      match phase {
        ShuttingDown ↦ MkServiceStep (MkServiceState ShuttingDown slots) (Nil ServiceAction);
        Serving ↦ serving_step slots event
      }
  }

pub theorem responses_need_complete_requests
      (state : ServiceState) (target : Nat) (received : List UInt8)
    : IsTrue
        (leq_nat
          (replies_in (step_actions (service_step state (BytesReceived target received))))
          (newline_count received)) =
  match state {
    MkServiceState phase slots ↦
      match phase {
        ShuttingDown ↦ Proved;
        Serving ↦ receive_reply_bound target (request_tokens received) slots target
      }
  }

pub theorem responses_stay_on_their_connection
      (state : ServiceState) (event : ServiceEvent)
    : IsTrue (replies_within (reply_scope event) (step_actions (service_step state event))) =
  match state {
    MkServiceState phase slots ↦
      match phase {
        ShuttingDown ↦ Proved;
        Serving ↦
          match event {
            ConnectionPending ↦ Proved;
            BytesReceived target received ↦
              receive_replies_named target (request_tokens received) slots target;
            ConnectionEnded target ↦ end_no_replies target slots target;
            StopRequested ↦
              trans
                Bool
                (replies_within
                  ScopeNone
                  (list_append ServiceAction (close_open Zero slots) exit_only))
                (replies_within ScopeNone exit_only)
                True
                (close_open_no_replies exit_only slots Zero)
                Proved
          }
      }
  }

pub theorem no_accept_after_stop
      (state : ServiceState) (events : List ServiceEvent)
    : Equal Bool
        (any_accept (run_events state (Cons ServiceEvent StopRequested events)))
        False =
  match state {
    MkServiceState phase slots ↦
      match phase {
        ShuttingDown ↦ stopped_accepts_nothing events slots;
        Serving ↦
          trans
            Bool
            (any_accept
              (list_append
                ServiceAction
                (list_append ServiceAction (close_open Zero slots) exit_only)
                (run_events (MkServiceState ShuttingDown (close_all slots)) events)))
            (any_accept
              (list_append
                ServiceAction
                exit_only
                (run_events (MkServiceState ShuttingDown (close_all slots)) events)))
            False
            (close_open_no_accept
              exit_only
              (run_events (MkServiceState ShuttingDown (close_all slots)) events)
              slots
              Zero)
            (stopped_accepts_nothing events (close_all slots))
      }
  }

pub theorem exit_only_when_idle
      (state : ServiceState) (event : ServiceEvent)
    : IsTrue (exit_allowed (service_step state event)) =
  match state {
    MkServiceState phase slots ↦
      match phase {
        ShuttingDown ↦ Proved;
        Serving ↦
          match event {
            ConnectionPending ↦ Proved;
            BytesReceived target received ↦
              exit_rewrite
                (any_exit
                  (outcome_actions (receive_at target (request_tokens received) target slots)))
                (any_open
                  (outcome_slots (receive_at target (request_tokens received) target slots)))
                (receive_no_exit target (request_tokens received) slots target);
            ConnectionEnded target ↦
              exit_rewrite
                (any_exit (outcome_actions (end_at target target slots)))
                (any_open (outcome_slots (end_at target target slots)))
                (end_no_exit target slots target);
            StopRequested ↦
              trans
                Bool
                (bool_or
                  (bool_not
                    (any_exit (list_append ServiceAction (close_open Zero slots) exit_only)))
                  (bool_not (any_open (close_all slots))))
                (bool_or
                  (bool_not
                    (any_exit (list_append ServiceAction (close_open Zero slots) exit_only)))
                  True)
                True
                (cong
                  Bool
                  Bool
                  (any_open (close_all slots))
                  False
                  (λb.
                    bool_or
                      (bool_not
                        (any_exit
                          (list_append ServiceAction (close_open Zero slots) exit_only)))
                      (bool_not b))
                  (closed_none_open slots))
                (or_true
                  (bool_not
                    (any_exit (list_append ServiceAction (close_open Zero slots) exit_only))))
          }
      }
  }

pub theorem errors_close_only_their_connection
      (state : ServiceState) (event : ServiceEvent)
    : IsTrue (closes_within (close_scope event) (step_actions (service_step state event))) =
  match state {
    MkServiceState phase slots ↦
      match phase {
        ShuttingDown ↦ Proved;
        Serving ↦
          match event {
            ConnectionPending ↦ Proved;
            BytesReceived target received ↦
              receive_closes_named target (request_tokens received) slots target;
            ConnectionEnded target ↦ end_closes_named target slots target;
            StopRequested ↦
              all_scope_closes (list_append ServiceAction (close_open Zero slots) exit_only)
          }
      }
  }

pub theorem other_connections_stay_open
      (state : ServiceState) (event : ServiceEvent) (index : Nat)
    : IsTrue
        (stays_open
          (close_scope event)
          index
          (state_slots state)
          (state_slots (step_state (service_step state event)))) =
  match state {
    MkServiceState phase slots ↦
      match phase {
        ShuttingDown ↦
          match event {
            ConnectionPending ↦ implies_self (is_open index slots);
            BytesReceived target _ ↦
              or_implies_self (same_index index target) (is_open index slots);
            ConnectionEnded target ↦
              or_implies_self (same_index index target) (is_open index slots);
            StopRequested ↦ Proved
          };
        Serving ↦
          match event {
            ConnectionPending ↦ append_keeps_open fresh_slot slots index;
            BytesReceived target received ↦
              receive_keeps_others target (request_tokens received) slots target index;
            ConnectionEnded target ↦ end_keeps_others target slots target index;
            StopRequested ↦ Proved
          }
      }
  }
```

### Observers

```ken
pub fn step_state (step : ServiceStep) : ServiceState =
  match step {
    MkServiceStep state _ ↦ state
  }

pub fn step_actions (step : ServiceStep) : List ServiceAction =
  match step {
    MkServiceStep _ actions ↦ actions
  }

pub fn state_slots (state : ServiceState) : List ConnectionSlot =
  match state {
    MkServiceState _ slots ↦ slots
  }

pub fn run_events (state : ServiceState) (events : List ServiceEvent) : List ServiceAction =
  match events {
    Nil ↦ Nil ServiceAction;
    Cons event rest ↦
      list_append
        ServiceAction
        (step_actions (service_step state event))
        (run_events (step_state (service_step state event)) rest)
  }

pub fn request_tokens (received : List UInt8) : List RequestToken =
  match received {
    Nil ↦ Nil RequestToken;
    Cons byte rest ↦ Cons RequestToken (token_of byte) (request_tokens rest)
  }

pub fn newline_count (received : List UInt8) : Nat = token_newlines (request_tokens received)

pub fn replies_in (actions : List ServiceAction) : Nat =
  match actions {
    Nil ↦ Zero;
    Cons action rest ↦
      match action {
        SendReply _ _ ↦ Suc (replies_in rest);
        AcceptConnection _ ↦ replies_in rest;
        CloseConnection _ ↦ replies_in rest;
        ExitService ↦ replies_in rest
      }
  }

pub fn same_index (left : Nat) (right : Nat) : Bool = ord_is_eq (compare left right)

pub fn in_scope (scope : EventScope) (index : Nat) : Bool =
  match scope {
    ScopeNone ↦ False;
    ScopeOne target ↦ same_index index target;
    ScopeAll ↦ True
  }

pub fn reply_scope (event : ServiceEvent) : EventScope =
  match event {
    ConnectionPending ↦ ScopeNone;
    BytesReceived target _ ↦ ScopeOne target;
    ConnectionEnded _ ↦ ScopeNone;
    StopRequested ↦ ScopeNone
  }

pub fn close_scope (event : ServiceEvent) : EventScope =
  match event {
    ConnectionPending ↦ ScopeNone;
    BytesReceived target _ ↦ ScopeOne target;
    ConnectionEnded target ↦ ScopeOne target;
    StopRequested ↦ ScopeAll
  }

pub fn replies_within (scope : EventScope) (actions : List ServiceAction) : Bool =
  match actions {
    Nil ↦ True;
    Cons action rest ↦
      match action {
        SendReply index _ ↦ bool_and (in_scope scope index) (replies_within scope rest);
        AcceptConnection _ ↦ replies_within scope rest;
        CloseConnection _ ↦ replies_within scope rest;
        ExitService ↦ replies_within scope rest
      }
  }

pub fn closes_within (scope : EventScope) (actions : List ServiceAction) : Bool =
  match actions {
    Nil ↦ True;
    Cons action rest ↦
      match action {
        CloseConnection index ↦ bool_and (in_scope scope index) (closes_within scope rest);
        AcceptConnection _ ↦ closes_within scope rest;
        SendReply _ _ ↦ closes_within scope rest;
        ExitService ↦ closes_within scope rest
      }
  }

pub fn any_accept (actions : List ServiceAction) : Bool =
  match actions {
    Nil ↦ False;
    Cons action rest ↦
      match action {
        AcceptConnection _ ↦ True;
        SendReply _ _ ↦ any_accept rest;
        CloseConnection _ ↦ any_accept rest;
        ExitService ↦ any_accept rest
      }
  }

pub fn any_exit (actions : List ServiceAction) : Bool =
  match actions {
    Nil ↦ False;
    Cons action rest ↦
      match action {
        AcceptConnection _ ↦ any_exit rest;
        SendReply _ _ ↦ any_exit rest;
        CloseConnection _ ↦ any_exit rest;
        ExitService ↦ True
      }
  }

pub fn slot_open (slot : ConnectionSlot) : Bool =
  match slot {
    SlotOpen _ _ _ ↦ True;
    SlotClosed ↦ False
  }

pub fn is_open (index : Nat) (slots : List ConnectionSlot) : Bool =
  match slots {
    Nil ↦ False;
    Cons slot rest ↦
      match index {
        Zero ↦ slot_open slot;
        Suc k ↦ is_open k rest
      }
  }

pub fn any_open (slots : List ConnectionSlot) : Bool =
  match slots {
    Nil ↦ False;
    Cons slot rest ↦ bool_or (slot_open slot) (any_open rest)
  }

pub fn exit_allowed (step : ServiceStep) : Bool =
  match step {
    MkServiceStep state actions ↦
      bool_or (bool_not (any_exit actions)) (bool_not (any_open (state_slots state)))
  }

pub fn implies (premise : Bool) (conclusion : Bool) : Bool =
  bool_or (bool_not premise) conclusion

pub fn stays_open
      (scope : EventScope)
      (index : Nat)
      (before : List ConnectionSlot)
      (after : List ConnectionSlot)
    : Bool =
  match scope {
    ScopeAll ↦ True;
    ScopeNone ↦ implies (is_open index before) (is_open index after);
    ScopeOne target ↦
      bool_or (same_index index target) (implies (is_open index before) (is_open index after))
  }

pub const request_limit : Nat = mul eight eight
```

### Private helpers and lemmas

```ken
const eight : Nat = Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero)))))))

const nine : Nat = Suc eight

fn ord_is_eq (order : OrdResult) : Bool =
  match order {
    Lt ↦ False;
    Eq ↦ True;
    Gt ↦ False
  }

fn token_of (byte : UInt8) : RequestToken =
  match eq_int (uint8_to_int byte) (10 : Int) {
    True ↦ NewlineToken;
    False ↦ ByteToken byte
  }

fn token_newlines (tokens : List RequestToken) : Nat =
  match tokens {
    Nil ↦ Zero;
    Cons token rest ↦
      match token {
        NewlineToken ↦ Suc (token_newlines rest);
        ByteToken _ ↦ token_newlines rest
      }
  }

const fresh_slot : ConnectionSlot = SlotOpen (Nil UInt8) request_limit Zero

const exit_only : List ServiceAction = Cons ServiceAction ExitService (Nil ServiceAction)

fn bump_digits (digits : List Nat) : List Nat =
  match digits {
    Nil ↦ Cons Nat (Suc Zero) (Nil Nat);
    Cons digit rest ↦
      match same_index digit nine {
        True ↦ Cons Nat Zero (bump_digits rest);
        False ↦ Cons Nat (Suc digit) rest
      }
  }

fn count_digits (count : Nat) : List Nat =
  match count {
    Zero ↦ Cons Nat Zero (Nil Nat);
    Suc previous ↦ bump_digits (count_digits previous)
  }

const digit_table : List UInt8 =
  Cons
    UInt8
    (48 : UInt8)
    (Cons
      UInt8
      (49 : UInt8)
      (Cons
        UInt8
        (50 : UInt8)
        (Cons
          UInt8
          (51 : UInt8)
          (Cons
            UInt8
            (52 : UInt8)
            (Cons
              UInt8
              (53 : UInt8)
              (Cons
                UInt8
                (54 : UInt8)
                (Cons
                  UInt8
                  (55 : UInt8)
                  (Cons UInt8 (56 : UInt8) (Cons UInt8 (57 : UInt8) (Nil UInt8))))))))))

fn digit_byte (digit : Nat) : UInt8 =
  match nth UInt8 digit digit_table {
    None ↦ (48 : UInt8);
    Some byte ↦ byte
  }

fn digits_bytes (digits : List Nat) (done : List UInt8) : List UInt8 =
  match digits {
    Nil ↦ done;
    Cons digit rest ↦ digits_bytes rest (Cons UInt8 (digit_byte digit) done)
  }

pub fn reply_bytes (ordinal : Nat) (line : List UInt8) : List UInt8 =
  list_append
    UInt8
    (digits_bytes (count_digits ordinal) (Nil UInt8))
    (Cons UInt8 (32 : UInt8) (list_append UInt8 line (Cons UInt8 (10 : UInt8) (Nil UInt8))))

data ScanOutcome = MkScan ConnectionSlot (List ServiceAction)

fn scan_slot (outcome : ScanOutcome) : ConnectionSlot =
  match outcome {
    MkScan slot _ ↦ slot
  }

fn scan_actions (outcome : ScanOutcome) : List ServiceAction =
  match outcome {
    MkScan _ actions ↦ actions
  }

fn reply_then (action : ServiceAction) (outcome : ScanOutcome) : ScanOutcome =
  MkScan (scan_slot outcome) (Cons ServiceAction action (scan_actions outcome))

fn failed_scan (target : Nat) : ScanOutcome =
  MkScan SlotClosed (Cons ServiceAction (CloseConnection target) (Nil ServiceAction))

fn scan
      (target : Nat)
      (line : List UInt8)
      (room : Nat)
      (served : Nat)
      (tokens : List RequestToken)
    : ScanOutcome =
  match tokens {
    Nil ↦ MkScan (SlotOpen line room served) (Nil ServiceAction);
    Cons token rest ↦
      match token {
        NewlineToken ↦
          match line {
            Nil ↦ failed_scan target;
            Cons _ _ ↦
              reply_then
                (SendReply target (reply_bytes (Suc served) line))
                (scan target (Nil UInt8) request_limit (Suc served) rest)
          };
        ByteToken byte ↦
          match room {
            Zero ↦ failed_scan target;
            Suc left ↦
              scan
                target
                (list_append UInt8 line (Cons UInt8 byte (Nil UInt8)))
                left
                served
                rest
          }
      }
  }

data SlotsOutcome = MkSlots (List ConnectionSlot) (List ServiceAction)

fn outcome_slots (outcome : SlotsOutcome) : List ConnectionSlot =
  match outcome {
    MkSlots slots _ ↦ slots
  }

fn outcome_actions (outcome : SlotsOutcome) : List ServiceAction =
  match outcome {
    MkSlots _ actions ↦ actions
  }

fn keep_slot (slot : ConnectionSlot) (outcome : SlotsOutcome) : SlotsOutcome =
  MkSlots (Cons ConnectionSlot slot (outcome_slots outcome)) (outcome_actions outcome)

fn receive_slot
      (target : Nat)
      (tokens : List RequestToken)
      (slot : ConnectionSlot)
      (rest : List ConnectionSlot)
    : SlotsOutcome =
  match slot {
    SlotClosed ↦ MkSlots (Cons ConnectionSlot SlotClosed rest) (Nil ServiceAction);
    SlotOpen line room served ↦
      MkSlots
        (Cons ConnectionSlot (scan_slot (scan target line room served tokens)) rest)
        (scan_actions (scan target line room served tokens))
  }

fn receive_at
      (target : Nat) (tokens : List RequestToken) (position : Nat) (slots : List ConnectionSlot)
    : SlotsOutcome =
  match slots {
    Nil ↦ MkSlots (Nil ConnectionSlot) (Nil ServiceAction);
    Cons slot rest ↦
      match position {
        Zero ↦ receive_slot target tokens slot rest;
        Suc k ↦ keep_slot slot (receive_at target tokens k rest)
      }
  }

fn end_slot (target : Nat) (slot : ConnectionSlot) (rest : List ConnectionSlot) : SlotsOutcome =
  match slot {
    SlotClosed ↦ MkSlots (Cons ConnectionSlot SlotClosed rest) (Nil ServiceAction);
    SlotOpen _ _ _ ↦
      MkSlots
        (Cons ConnectionSlot SlotClosed rest)
        (Cons ServiceAction (CloseConnection target) (Nil ServiceAction))
  }

fn end_at (target : Nat) (position : Nat) (slots : List ConnectionSlot) : SlotsOutcome =
  match slots {
    Nil ↦ MkSlots (Nil ConnectionSlot) (Nil ServiceAction);
    Cons slot rest ↦
      match position {
        Zero ↦ end_slot target slot rest;
        Suc k ↦ keep_slot slot (end_at target k rest)
      }
  }

fn close_all (slots : List ConnectionSlot) : List ConnectionSlot =
  match slots {
    Nil ↦ Nil ConnectionSlot;
    Cons _ rest ↦ Cons ConnectionSlot SlotClosed (close_all rest)
  }

fn close_open (index : Nat) (slots : List ConnectionSlot) : List ServiceAction =
  match slots {
    Nil ↦ Nil ServiceAction;
    Cons slot rest ↦
      match slot {
        SlotOpen _ _ _ ↦
          Cons ServiceAction (CloseConnection index) (close_open (Suc index) rest);
        SlotClosed ↦ close_open (Suc index) rest
      }
  }

fn serving_step (slots : List ConnectionSlot) (event : ServiceEvent) : ServiceStep =
  match event {
    ConnectionPending ↦
      MkServiceStep
        (MkServiceState
          Serving
          (list_append
            ConnectionSlot
            slots
            (Cons ConnectionSlot fresh_slot (Nil ConnectionSlot))))
        (Cons
          ServiceAction
          (AcceptConnection (length ConnectionSlot slots))
          (Nil ServiceAction));
    BytesReceived target received ↦
      MkServiceStep
        (MkServiceState
          Serving
          (outcome_slots (receive_at target (request_tokens received) target slots)))
        (outcome_actions (receive_at target (request_tokens received) target slots));
    ConnectionEnded target ↦
      MkServiceStep
        (MkServiceState Serving (outcome_slots (end_at target target slots)))
        (outcome_actions (end_at target target slots));
    StopRequested ↦
      MkServiceStep
        (MkServiceState ShuttingDown (close_all slots))
        (list_append ServiceAction (close_open Zero slots) exit_only)
  }

theorem self_same (n : Nat) : Equal Bool (same_index n n) True =
  cong OrdResult Bool (compare n n) Eq ord_is_eq ((proof self_eq for compare) n)

theorem implies_self (b : Bool) : IsTrue (implies b b) =
  match b {
    True ↦ Proved;
    False ↦ Proved
  }

theorem or_true (b : Bool) : Equal Bool (bool_or b True) True =
  match b {
    True ↦ Proved;
    False ↦ Proved
  }

theorem or_implies_self (b : Bool) (x : Bool) : IsTrue (bool_or b (implies x x)) =
  match x {
    True ↦ or_true b;
    False ↦ or_true b
  }

theorem exit_rewrite
      (exits : Bool) (opened : Bool)
    : Equal Bool exits False → IsTrue (bool_or (bool_not exits) (bool_not opened)) =
  λe.
    trans
      Bool
      (bool_or (bool_not exits) (bool_not opened))
      (bool_or (bool_not False) (bool_not opened))
      True
      (cong Bool Bool exits False (λb. bool_or (bool_not b) (bool_not opened)) e)
      Proved

theorem scan_reply_bound
      (target : Nat) (tokens : List RequestToken)
    : (line : List UInt8)
      → (room : Nat)
      → (served : Nat)
      → IsTrue
        (leq_nat
          (replies_in (scan_actions (scan target line room served tokens)))
          (token_newlines tokens)) =
  match tokens {
    Nil ↦ λline. λroom. λserved. Proved;
    Cons token rest ↦
      λline.
        λroom.
          λserved.
            match token {
              NewlineToken ↦
                match line {
                  Nil ↦ Proved;
                  Cons _ _ ↦ scan_reply_bound target rest (Nil UInt8) request_limit (Suc served)
                };
              ByteToken byte ↦
                match room {
                  Zero ↦ Proved;
                  Suc left ↦
                    scan_reply_bound
                      target
                      rest
                      (list_append UInt8 line (Cons UInt8 byte (Nil UInt8)))
                      left
                      served
                }
            }
  }

theorem scan_replies_named
      (target : Nat) (tokens : List RequestToken)
    : (line : List UInt8)
      → (room : Nat)
      → (served : Nat)
      → IsTrue
        (replies_within
          (ScopeOne target)
          (scan_actions (scan target line room served tokens))) =
  match tokens {
    Nil ↦ λline. λroom. λserved. Proved;
    Cons token rest ↦
      λline.
        λroom.
          λserved.
            match token {
              NewlineToken ↦
                match line {
                  Nil ↦ Proved;
                  Cons _ _ ↦
                    trans
                      Bool
                      (bool_and
                        (same_index target target)
                        (replies_within
                          (ScopeOne target)
                          (scan_actions
                            (scan target (Nil UInt8) request_limit (Suc served) rest))))
                      (bool_and
                        True
                        (replies_within
                          (ScopeOne target)
                          (scan_actions
                            (scan target (Nil UInt8) request_limit (Suc served) rest))))
                      True
                      (cong
                        Bool
                        Bool
                        (same_index target target)
                        True
                        (λb.
                          bool_and
                            b
                            (replies_within
                              (ScopeOne target)
                              (scan_actions
                                (scan target (Nil UInt8) request_limit (Suc served) rest))))
                        (self_same target))
                      (scan_replies_named target rest (Nil UInt8) request_limit (Suc served))
                };
              ByteToken byte ↦
                match room {
                  Zero ↦ Proved;
                  Suc left ↦
                    scan_replies_named
                      target
                      rest
                      (list_append UInt8 line (Cons UInt8 byte (Nil UInt8)))
                      left
                      served
                }
            }
  }

theorem failed_closes_named
      (target : Nat)
    : IsTrue (closes_within (ScopeOne target) (scan_actions (failed_scan target))) =
  cong Bool Bool (same_index target target) True (λb. bool_and b True) (self_same target)

theorem scan_closes_named
      (target : Nat) (tokens : List RequestToken)
    : (line : List UInt8)
      → (room : Nat)
      → (served : Nat)
      → IsTrue
        (closes_within (ScopeOne target) (scan_actions (scan target line room served tokens))) =
  match tokens {
    Nil ↦ λline. λroom. λserved. Proved;
    Cons token rest ↦
      λline.
        λroom.
          λserved.
            match token {
              NewlineToken ↦
                match line {
                  Nil ↦ failed_closes_named target;
                  Cons _ _ ↦
                    scan_closes_named target rest (Nil UInt8) request_limit (Suc served)
                };
              ByteToken byte ↦
                match room {
                  Zero ↦ failed_closes_named target;
                  Suc left ↦
                    scan_closes_named
                      target
                      rest
                      (list_append UInt8 line (Cons UInt8 byte (Nil UInt8)))
                      left
                      served
                }
            }
  }

theorem scan_no_exit
      (target : Nat) (tokens : List RequestToken)
    : (line : List UInt8)
      → (room : Nat)
      → (served : Nat)
      → Equal Bool (any_exit (scan_actions (scan target line room served tokens))) False =
  match tokens {
    Nil ↦ λline. λroom. λserved. Proved;
    Cons token rest ↦
      λline.
        λroom.
          λserved.
            match token {
              NewlineToken ↦
                match line {
                  Nil ↦ Proved;
                  Cons _ _ ↦ scan_no_exit target rest (Nil UInt8) request_limit (Suc served)
                };
              ByteToken byte ↦
                match room {
                  Zero ↦ Proved;
                  Suc left ↦
                    scan_no_exit
                      target
                      rest
                      (list_append UInt8 line (Cons UInt8 byte (Nil UInt8)))
                      left
                      served
                }
            }
  }

theorem receive_reply_bound
      (target : Nat) (tokens : List RequestToken) (slots : List ConnectionSlot)
    : (position : Nat)
      → IsTrue
        (leq_nat
          (replies_in (outcome_actions (receive_at target tokens position slots)))
          (token_newlines tokens)) =
  match slots {
    Nil ↦ λposition. Proved;
    Cons slot rest ↦
      λposition.
        match position {
          Zero ↦
            match slot {
              SlotClosed ↦ Proved;
              SlotOpen line room served ↦ scan_reply_bound target tokens line room served
            };
          Suc k ↦ receive_reply_bound target tokens rest k
        }
  }

theorem receive_replies_named
      (target : Nat) (tokens : List RequestToken) (slots : List ConnectionSlot)
    : (position : Nat)
      → IsTrue
        (replies_within
          (ScopeOne target)
          (outcome_actions (receive_at target tokens position slots))) =
  match slots {
    Nil ↦ λposition. Proved;
    Cons slot rest ↦
      λposition.
        match position {
          Zero ↦
            match slot {
              SlotClosed ↦ Proved;
              SlotOpen line room served ↦ scan_replies_named target tokens line room served
            };
          Suc k ↦ receive_replies_named target tokens rest k
        }
  }

theorem receive_closes_named
      (target : Nat) (tokens : List RequestToken) (slots : List ConnectionSlot)
    : (position : Nat)
      → IsTrue
        (closes_within
          (ScopeOne target)
          (outcome_actions (receive_at target tokens position slots))) =
  match slots {
    Nil ↦ λposition. Proved;
    Cons slot rest ↦
      λposition.
        match position {
          Zero ↦
            match slot {
              SlotClosed ↦ Proved;
              SlotOpen line room served ↦ scan_closes_named target tokens line room served
            };
          Suc k ↦ receive_closes_named target tokens rest k
        }
  }

theorem receive_no_exit
      (target : Nat) (tokens : List RequestToken) (slots : List ConnectionSlot)
    : (position : Nat)
      → Equal Bool
        (any_exit (outcome_actions (receive_at target tokens position slots)))
        False =
  match slots {
    Nil ↦ λposition. Proved;
    Cons slot rest ↦
      λposition.
        match position {
          Zero ↦
            match slot {
              SlotClosed ↦ Proved;
              SlotOpen line room served ↦ scan_no_exit target tokens line room served
            };
          Suc k ↦ receive_no_exit target tokens rest k
        }
  }

theorem receive_keeps_others
      (target : Nat) (tokens : List RequestToken) (slots : List ConnectionSlot)
    : (position : Nat)
      → (index : Nat)
      → IsTrue
        (bool_or
          (same_index index position)
          (implies
            (is_open index slots)
            (is_open index (outcome_slots (receive_at target tokens position slots))))) =
  match slots {
    Nil ↦ λposition. λindex. or_true (same_index index position);
    Cons slot rest ↦
      λposition.
        match position {
          Zero ↦
            λindex.
              match index {
                Zero ↦ Proved;
                Suc k ↦
                  match slot {
                    SlotClosed ↦ implies_self (is_open k rest);
                    SlotOpen _ _ _ ↦ implies_self (is_open k rest)
                  }
              };
          Suc p ↦
            λindex.
              match index {
                Zero ↦ implies_self (slot_open slot);
                Suc k ↦ receive_keeps_others target tokens rest p k
              }
        }
  }

theorem end_no_replies
      (target : Nat) (slots : List ConnectionSlot)
    : (position : Nat)
      → IsTrue (replies_within ScopeNone (outcome_actions (end_at target position slots))) =
  match slots {
    Nil ↦ λposition. Proved;
    Cons slot rest ↦
      λposition.
        match position {
          Zero ↦
            match slot {
              SlotClosed ↦ Proved;
              SlotOpen _ _ _ ↦ Proved
            };
          Suc k ↦ end_no_replies target rest k
        }
  }

theorem end_closes_named
      (target : Nat) (slots : List ConnectionSlot)
    : (position : Nat)
      → IsTrue
        (closes_within (ScopeOne target) (outcome_actions (end_at target position slots))) =
  match slots {
    Nil ↦ λposition. Proved;
    Cons slot rest ↦
      λposition.
        match position {
          Zero ↦
            match slot {
              SlotClosed ↦ Proved;
              SlotOpen _ _ _ ↦ failed_closes_named target
            };
          Suc k ↦ end_closes_named target rest k
        }
  }

theorem end_no_exit
      (target : Nat) (slots : List ConnectionSlot)
    : (position : Nat)
      → Equal Bool (any_exit (outcome_actions (end_at target position slots))) False =
  match slots {
    Nil ↦ λposition. Proved;
    Cons slot rest ↦
      λposition.
        match position {
          Zero ↦
            match slot {
              SlotClosed ↦ Proved;
              SlotOpen _ _ _ ↦ Proved
            };
          Suc k ↦ end_no_exit target rest k
        }
  }

theorem end_keeps_others
      (target : Nat) (slots : List ConnectionSlot)
    : (position : Nat)
      → (index : Nat)
      → IsTrue
        (bool_or
          (same_index index position)
          (implies
            (is_open index slots)
            (is_open index (outcome_slots (end_at target position slots))))) =
  match slots {
    Nil ↦ λposition. λindex. or_true (same_index index position);
    Cons slot rest ↦
      λposition.
        match position {
          Zero ↦
            λindex.
              match index {
                Zero ↦ Proved;
                Suc k ↦
                  match slot {
                    SlotClosed ↦ implies_self (is_open k rest);
                    SlotOpen _ _ _ ↦ implies_self (is_open k rest)
                  }
              };
          Suc p ↦
            λindex.
              match index {
                Zero ↦ implies_self (slot_open slot);
                Suc k ↦ end_keeps_others target rest p k
              }
        }
  }

theorem append_keeps_open
      (fresh : ConnectionSlot) (slots : List ConnectionSlot)
    : (index : Nat)
      → IsTrue
        (implies
          (is_open index slots)
          (is_open
            index
            (list_append
              ConnectionSlot
              slots
              (Cons ConnectionSlot fresh (Nil ConnectionSlot))))) =
  match slots {
    Nil ↦ λindex. Proved;
    Cons slot rest ↦
      λindex.
        match index {
          Zero ↦ implies_self (slot_open slot);
          Suc k ↦ append_keeps_open fresh rest k
        }
  }

theorem all_scope_closes
      (actions : List ServiceAction)
    : IsTrue (closes_within ScopeAll actions) =
  match actions {
    Nil ↦ Proved;
    Cons action rest ↦
      match action {
        AcceptConnection _ ↦ all_scope_closes rest;
        SendReply _ _ ↦ all_scope_closes rest;
        CloseConnection _ ↦ all_scope_closes rest;
        ExitService ↦ all_scope_closes rest
      }
  }

theorem close_open_no_replies
      (tail : List ServiceAction) (slots : List ConnectionSlot)
    : (from : Nat)
      → Equal Bool
        (replies_within ScopeNone (list_append ServiceAction (close_open from slots) tail))
        (replies_within ScopeNone tail) =
  match slots {
    Nil ↦ λfrom. Refl;
    Cons slot rest ↦
      λfrom.
        match slot {
          SlotOpen _ _ _ ↦ close_open_no_replies tail rest (Suc from);
          SlotClosed ↦ close_open_no_replies tail rest (Suc from)
        }
  }

theorem close_open_no_accept
      (tail : List ServiceAction) (rest : List ServiceAction) (slots : List ConnectionSlot)
    : (from : Nat)
      → Equal Bool
        (any_accept
          (list_append
            ServiceAction
            (list_append ServiceAction (close_open from slots) tail)
            rest))
        (any_accept (list_append ServiceAction tail rest)) =
  match slots {
    Nil ↦ λfrom. Refl;
    Cons slot others ↦
      λfrom.
        match slot {
          SlotOpen _ _ _ ↦ close_open_no_accept tail rest others (Suc from);
          SlotClosed ↦ close_open_no_accept tail rest others (Suc from)
        }
  }

theorem closed_none_open
      (slots : List ConnectionSlot)
    : Equal Bool (any_open (close_all slots)) False =
  match slots {
    Nil ↦ Proved;
    Cons _ rest ↦ closed_none_open rest
  }

theorem stopped_accepts_nothing
      (events : List ServiceEvent)
    : (slots : List ConnectionSlot)
      → Equal Bool (any_accept (run_events (MkServiceState ShuttingDown slots) events)) False =
  match events {
    Nil ↦ λslots. Proved;
    Cons _ rest ↦ λslots. stopped_accepts_nothing rest slots
  }
```

## Using it

Start with `service_start`. Feed `ConnectionPending` when the listener is
ready; the returned `AcceptConnection` supplies the next slot index. Feed
`BytesReceived` with that index and the bytes from each receive. For example,
receiving `sp` and then `lit` followed by LF produces one reply, `1 split`
followed by LF. Closing the peer feeds `ConnectionEnded` for that slot.
The [line-service example](../../../../examples/line_service/README.md)
interprets the actions using a Unix socket.

## Laws & proofs

- `responses_need_complete_requests`: each reply consumes one newline token.
  Induction on the token stream bounds the reply count for an arbitrary chunk.
- `responses_stay_on_their_connection`: a transition only replies at the
  receive event's index. The scan names that index; slot traversal preserves
  it.
- `no_accept_after_stop` and `exit_only_when_idle`: shutdown closes the open
  slots and emits exit; subsequent events cannot accept. Induction on slots
  proves that closing leaves none open; induction on events proves absorption
  for the accept observer.
- `errors_close_only_their_connection` and `other_connections_stay_open`:
  close actions respect the event's scope, and a receive or end at one index
  cannot close an open slot at another. The proofs follow the slot list to
  the affected index. The explicit stop event has all-slot scope.

## Design notes

A request has one to 64 bytes before LF. The reply is the connection-local
ordinal in decimal, a space, the original bytes, and LF. An empty request or
an extra byte after the allowance is used closes only that slot and emits no
reply for that request. Any earlier complete requests in the same read still
have their replies. Closed slots are retained so indices are never reused.
`ShuttingDown` is absorbing and quiet; shutdown discards incomplete requests.

The pure proofs split on tokens and the room counter, not on a computed
byte comparison. The kernel does not decide every closed byte proposition by
reduction. The example's interpreter tests exercise concrete byte framing.

## References

- [Ken FFI and I/O](../../../../spec/30-surface/38-ffi-io.md), especially
  brackets, streams, readiness and signal claims. These govern the action
  interpreter, not the pure transition.
- [Capability.Process.Supervisor](../Process/Supervisor.ken.md) uses the same
  separation between policy and the effects that carry it out.

## Trust & derivation

The transition and laws use list and natural-number induction, comparison,
Boolean propositions and equational transport. This package adds no trusted
identities beyond the prelude and imported packages. Its public transitions,
event and action types are in [Definition](#definition); `step_state`,
`step_actions` and the law observers are in [Observers](#observers).

`cat_net_line_service` checks the trust delta after loading the dependencies.
`linux_abi_exit_network_service` checks the example against independent Unix
socket peers, not against the package's reply formatter.
