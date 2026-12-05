# Capability.Net.DatagramProbe

Plan fixed-frame probe exchanges, bounded datagram retries and stream fallback.

## Contents

[Motivation](#motivation), [Definition](#definition), [Using it](#using-it),
[Laws & proofs](#laws--proofs), [Design notes](#design-notes),
[References](#references), [Trust & derivation](#trust--derivation).

## Motivation

A delayed answer may belong to an earlier attempt in the current exchange,
or to an exchange that has already ended. Keep that distinction in a pure
transition shared by the interpreter example and the proof. A separate
responder transition plans replies without opening a socket.

## Definition

A request ID is a list of bytes. On the wire it has exactly eight bytes,
following the `Q` (request) or `A` (answer) tag. The types and transitions
below use lists; the application converts the frames to and from `Bytes`.

```ken
import Core.Classes.LawfulClasses
  (DecEq,
    DecEq_instance_List,
    DecEq_instance_UInt8,
    IsTrue,
    leq_nat,
    uint8_deceq_eq,
    uint8_deceq_complete)

import Core.Logic.Conjunction (And, and_intro)

import Core.Logic.Or (Or, Inl, Inr)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived
  (list_append,
    list_elem,
    list_elem_head,
    list_elem_later,
    list_elem_append_left,
    list_elem_append_right,
    list_elem_transport)

import Data.Collections.List (length)

import Data.Numeric.Nat.Arithmetic (add)

import Data.Numeric.Nat.Order (lt_nat)

pub const RequestId : Type = List UInt8

pub data ClientPhase = Idle | AwaitingDatagram | AwaitingStream | Answered

export Idle, AwaitingDatagram, AwaitingStream, Answered

pub data ClientState =
  MkClientState Nat Nat (List RequestId) (List RequestId) (List RequestId) ClientPhase

pub data ClientEvent = Begin | Attempt RequestId | Answer RequestId | Malformed

export Begin, Attempt, Answer, Malformed

pub data ClientAction =
  SendDatagram RequestId
  | ArmTimer
  | OpenStream RequestId
  | Accept RequestId
  | Drop RequestId
  | Fail

export SendDatagram, ArmTimer, OpenStream, Accept, Drop, Fail

pub data ClientStep = MkClientStep ClientState (List ClientAction)

export MkClientStep

pub data ProbePolicy = AnswerAll | DropFirst Nat | MuteDatagrams | ReplayPrevious

export AnswerAll, DropFirst, MuteDatagrams, ReplayPrevious

pub data ProbeTransport = DatagramRequest | StreamRequest

export DatagramRequest, StreamRequest

pub data ResponderState = MkResponderState Nat (Option (List UInt8))

pub data ProbeReceipt (address : Type) : Type where {
  Received : ProbeTransport → address → List UInt8 → ProbeReceipt address
}

export Received

pub data ProbeReply (address : Type) : Type where {
  Reply : address → List UInt8 → ProbeReply address
}

export Reply

pub data ResponderStep (address : Type) : Type where {
  MkResponderStep : ResponderState → List (ProbeReply address) → ResponderStep address
}

export MkResponderStep

pub fn client_step (state : ClientState) (event : ClientEvent) : ClientStep =
  match event {
    Begin ↦ begin_exchange state;
    Attempt id ↦ attempt_exchange state id;
    Answer id ↦ answer_exchange state id;
    Malformed ↦ malformed_answer state
  }

pub fn responder_step
      (address : Type)
      (policy : ProbePolicy)
      (state : ResponderState)
      (receipt : ProbeReceipt address)
    : ResponderStep address =
  match receipt {
    Received transport sender frame ↦
      addressed_plan address sender (plan_response policy state transport (parse_request frame))
  }

pub theorem accept_only_outstanding
      (state : ClientState) (id : RequestId)
    : list_elem RequestId id (action_accepts (client_actions (client_step state (Answer id))))
      → list_elem RequestId id (outstanding state) =
  accept_at_phase state id (client_phase state)

pub theorem accepted_at_most_once
      (budget : Nat) (events : List ClientEvent)
    : distinct_ids (accepted (run_client (client_start budget) events)) =
  let start =
    client_start budget
  in
    id_unique
      (run_client start events)
      (run_id_invariant
        events
        start
        (mk_id_invariant
          start
          (λid. λmember. λ_. absurd member)
          (λid. λmember. absurd member)
          Proved))

pub theorem attempts_within_budget
      (budget : Nat) (events : List ClientEvent)
    : within_budget (run_client (client_start budget) events) =
  run_budget events (client_start budget) Proved

pub theorem send_counts_attempt
      (state : ClientState) (event : ClientEvent)
    : send_count_contract state event =
  match event {
    Begin ↦ count_at_begin state;
    Attempt id ↦ count_at_attempt state id (client_phase state);
    Answer id ↦ count_at_answer state id (client_phase state);
    Malformed ↦ count_at_malformed state (client_phase state)
  }

pub theorem responder_replies_to_sender
      (address : Type)
      (policy : ProbePolicy)
      (state : ResponderState)
      (receipt : ProbeReceipt address)
      (peer : address)
      (frame : List UInt8)
    : list_elem
        (ProbeReply address)
        (Reply address peer frame)
        (responder_replies address (responder_step address policy state receipt))
      → Equal address peer (received_sender address receipt) =
  match receipt {
    Received transport sender request ↦
      plan_reply_destination
        address
        sender
        (plan_response policy state transport (parse_request request))
        peer
        frame
  }

pub theorem run_replies_to_receipt_senders
      (address : Type)
      (policy : ProbePolicy)
      (receipts : List (ProbeReceipt address))
      (peer : address)
      (frame : List UInt8)
    : (state : ResponderState)
      → list_elem
        (ProbeReply address)
        (Reply address peer frame)
        (run_replies address policy state receipts)
      → list_elem address peer (sender_history address receipts) =
  match receipts {
    Nil ↦ λstate. λnever. absurd never;
    Cons receipt later ↦
      λstate.
        λmember.
          let
            step = responder_step address policy state receipt;
            reply = Reply address peer frame;
            sender = received_sender address receipt;
            later_senders = sender_history address later
          in
            split_append
              (ProbeReply address)
              reply
              (responder_replies address step)
              (run_replies address policy (responder_next address step) later)
              (list_elem address peer (Cons address sender later_senders))
              (λhere.
                list_elem_transport
                  address
                  sender
                  peer
                  (sym
                    address
                    peer
                    sender
                    (responder_replies_to_sender address policy state receipt peer frame here))
                  (Cons address sender later_senders)
                  (list_elem_head address sender later_senders))
              (λafter.
                list_elem_later
                  address
                  peer
                  sender
                  later_senders
                  (run_replies_to_receipt_senders
                    address
                    policy
                    later
                    peer
                    frame
                    (responder_next address step)
                    after))
              member
  }

pub fn client_start (budget : Nat) : ClientState =
  MkClientState budget Zero (Nil RequestId) (Nil RequestId) (Nil RequestId) Idle

pub const responder_start : ResponderState = MkResponderState Zero (None (List UInt8))

pub fn next_client (step : ClientStep) : ClientState =
  match step {
    MkClientStep state _ ↦ state
  }

pub fn client_actions (step : ClientStep) : List ClientAction =
  match step {
    MkClientStep _ actions ↦ actions
  }

pub fn client_attempts (state : ClientState) : Nat =
  match state {
    MkClientState _ attempts _ _ _ _ ↦ attempts
  }

pub fn client_budget (state : ClientState) : Nat =
  match state {
    MkClientState budget _ _ _ _ _ ↦ budget
  }

pub fn client_phase (state : ClientState) : ClientPhase =
  match state {
    MkClientState _ _ _ _ _ phase ↦ phase
  }

pub fn outstanding (state : ClientState) : List RequestId =
  match state {
    MkClientState _ _ pending _ _ _ ↦ pending
  }

pub fn retired (state : ClientState) : List RequestId =
  match state {
    MkClientState _ _ _ sent _ _ ↦ sent
  }

pub fn accepted (state : ClientState) : List RequestId =
  match state {
    MkClientState _ _ _ _ history _ ↦ history
  }

pub fn outstanding_attempt (state : ClientState) (id : RequestId) : Option Nat =
  find_attempt id (client_attempts state) (outstanding state)

pub fn run_client (state : ClientState) (events : List ClientEvent) : ClientState =
  match events {
    Nil ↦ state;
    Cons event later ↦ run_client (next_client (client_step state event)) later
  }

const request_tag : UInt8 = 81

const answer_tag : UInt8 = 65

pub fn encode_request (id : RequestId) : List UInt8 = Cons UInt8 request_tag id

pub fn encode_answer (id : RequestId) : List UInt8 = Cons UInt8 answer_tag id

pub fn parse_request (frame : List UInt8) : Option RequestId = parse_frame request_tag frame

pub fn parse_answer (frame : List UInt8) : Option RequestId = parse_frame answer_tag frame

const eight : Nat = Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero)))))))

fn eight_bytes (count : Nat) : Bool =
  match lt_nat count eight {
    True ↦ False;
    False ↦ leq_nat count eight
  }

fn valid_frame (id : RequestId) (tag_ok : Bool) (size_ok : Bool) : Option RequestId =
  match tag_ok {
    False ↦ None RequestId;
    True ↦
      match size_ok {
        False ↦ None RequestId;
        True ↦ Some RequestId id
      }
  }

fn parse_frame (tag : UInt8) (frame : List UInt8) : Option RequestId =
  match frame {
    Nil ↦ None RequestId;
    Cons received_tag id ↦
      valid_frame id (uint8_deceq_eq tag received_tag) (eight_bytes (length UInt8 id))
  }

theorem parse_encode
      (tag : UInt8) (id : RequestId) (size : Equal Nat (length UInt8 id) eight)
    : Equal (Option RequestId) (parse_frame tag (Cons UInt8 tag id)) (Some RequestId id) =
  let
    tag_ok = uint8_deceq_eq tag tag;
    size_ok = eight_bytes (length UInt8 id)
  in
    trans
      (Option RequestId)
      (valid_frame id tag_ok size_ok)
      (valid_frame id True size_ok)
      (Some RequestId id)
      (cong
        Bool
        (Option RequestId)
        tag_ok
        True
        (λsame_tag. valid_frame id same_tag size_ok)
        (uint8_deceq_complete tag tag Refl))
      (cong
        Nat
        (Option RequestId)
        (length UInt8 id)
        eight
        (λcount. valid_frame id True (eight_bytes count))
        size)

pub theorem parse_encode_request
      (id : RequestId) (size : Equal Nat (length UInt8 id) eight)
    : Equal (Option RequestId) (parse_request (encode_request id)) (Some RequestId id) =
  parse_encode request_tag id size

pub theorem parse_encode_answer
      (id : RequestId) (size : Equal Nat (length UInt8 id) eight)
    : Equal (Option RequestId) (parse_answer (encode_answer id)) (Some RequestId id) =
  parse_encode answer_tag id size

const request_id_eq : DecEq RequestId = DecEq_instance_List UInt8 DecEq_instance_UInt8

data IdMembership (id : RequestId) (ids : List RequestId) : Type where {
  IdPresent : list_elem RequestId id ids → IdMembership id ids;
  IdAbsent : (list_elem RequestId id ids → Bottom) → IdMembership id ids
}

fn decide_cons
      (id : RequestId)
      (head : RequestId)
      (tail : List RequestId)
      (in_tail : IdMembership id tail)
      (matches_head : Bool)
    : Equal Bool (request_id_eq.eq id head) matches_head
      → IdMembership id (Cons RequestId head tail) =
  match matches_head {
    True ↦
      λdecision.
        IdPresent
          id
          (Cons RequestId head tail)
          (trunc_intro
            (Inl
              (Equal RequestId id head)
              (list_elem RequestId id tail)
              (request_id_eq.sound id head decision)));
    False ↦
      λdecision.
        match in_tail {
          IdPresent member ↦
            IdPresent
              id
              (Cons RequestId head tail)
              (list_elem_later RequestId id head tail member);
          IdAbsent absent ↦
            IdAbsent
              id
              (Cons RequestId head tail)
              (λmember.
                elim_trunc
                  Bottom
                  (λwhere_id.
                    match where_id {
                      Inl same ↦
                        contradict_decision
                          (request_id_eq.eq id head)
                          decision
                          (request_id_eq.complete id head same);
                      Inr later ↦ absent later
                    })
                  member)
        }
  }

fn decide_member (id : RequestId) (ids : List RequestId) : IdMembership id ids =
  match ids {
    Nil ↦ IdAbsent id (Nil RequestId) (λmember. member);
    Cons head tail ↦
      decide_cons id head tail (decide_member id tail) (request_id_eq.eq id head) Refl
  }

theorem contradict_decision
      (decision : Bool)
    : Equal Bool decision False → IsTrue decision → Bottom =
  match decision {
    True ↦ λis_false. λis_true. is_false;
    False ↦ λis_false. λis_true. is_true
  }

fn find_attempt (id : RequestId) (ordinal : Nat) (pending : List RequestId) : Option Nat =
  match pending {
    Nil ↦ None Nat;
    Cons sent later ↦
      match request_id_eq.eq id sent {
        True ↦ Some Nat ordinal;
        False ↦
          match ordinal {
            Zero ↦ None Nat;
            Suc earlier ↦ find_attempt id earlier later
          }
      }
  }

fn one_action (state : ClientState) (action : ClientAction) : ClientStep =
  MkClientStep state (Cons ClientAction action (Nil ClientAction))

fn no_action (state : ClientState) : ClientStep = MkClientStep state (Nil ClientAction)

fn begin_exchange (state : ClientState) : ClientStep =
  match state {
    MkClientState budget _ _ past history phase ↦
      match phase {
        Idle ↦
          no_action (MkClientState budget Zero (Nil RequestId) past history AwaitingDatagram);
        Answered ↦
          no_action (MkClientState budget Zero (Nil RequestId) past history AwaitingDatagram);
        AwaitingDatagram ↦ one_action state Fail;
        AwaitingStream ↦ one_action state Fail
      }
  }

fn attempt_exchange (state : ClientState) (id : RequestId) : ClientStep =
  attempt_at_phase state id (client_phase state)

fn attempt_at_phase (state : ClientState) (id : RequestId) (phase : ClientPhase) : ClientStep =
  match phase {
    AwaitingDatagram ↦
      fresh_attempt
        state
        id
        (decide_member id (outstanding state))
        (decide_member id (retired state));
    Idle ↦ one_action state Fail;
    AwaitingStream ↦ one_action state Fail;
    Answered ↦ one_action state Fail
  }

fn fresh_attempt
      (state : ClientState)
      (id : RequestId)
      (pending : IdMembership id (outstanding state))
      (past : IdMembership id (retired state))
    : ClientStep =
  match pending {
    IdPresent _ ↦ one_action state Fail;
    IdAbsent _ ↦
      match past {
        IdPresent _ ↦ one_action state Fail;
        IdAbsent _ ↦
          send_or_fallback state id (lt_nat (client_attempts state) (client_budget state))
      }
  }

fn send_or_fallback (state : ClientState) (id : RequestId) (below_budget : Bool) : ClientStep =
  match below_budget {
    True ↦
      MkClientStep
        (MkClientState
          (client_budget state)
          (Suc (client_attempts state))
          (Cons RequestId id (outstanding state))
          (retired state)
          (accepted state)
          AwaitingDatagram)
        (Cons ClientAction (SendDatagram id) (Cons ClientAction ArmTimer (Nil ClientAction)));
    False ↦
      one_action
        (MkClientState
          (client_budget state)
          (client_attempts state)
          (Cons RequestId id (Nil RequestId))
          (list_append RequestId (outstanding state) (retired state))
          (accepted state)
          AwaitingStream)
        (OpenStream id)
  }

fn answer_exchange (state : ClientState) (id : RequestId) : ClientStep =
  answer_at_phase state id (client_phase state)

fn answer_at_phase (state : ClientState) (id : RequestId) (phase : ClientPhase) : ClientStep =
  match phase {
    Idle ↦ one_action state (Drop id);
    Answered ↦ one_action state (Drop id);
    AwaitingDatagram ↦ answer_pending state id (decide_member id (outstanding state));
    AwaitingStream ↦ answer_pending state id (decide_member id (outstanding state))
  }

fn answer_pending
      (state : ClientState) (id : RequestId) (pending : IdMembership id (outstanding state))
    : ClientStep =
  match pending {
    IdAbsent _ ↦ one_action state (Drop id);
    IdPresent _ ↦
      one_action
        (MkClientState
          (client_budget state)
          (client_attempts state)
          (Nil RequestId)
          (list_append RequestId (outstanding state) (retired state))
          (list_append RequestId (accepted state) (Cons RequestId id (Nil RequestId)))
          Answered)
        (Accept id)
  }

fn malformed_answer (state : ClientState) : ClientStep =
  malformed_at_phase state (client_phase state)

fn malformed_at_phase (state : ClientState) (phase : ClientPhase) : ClientStep =
  match phase {
    AwaitingStream ↦ one_action state Fail;
    Idle ↦ no_action state;
    Answered ↦ no_action state;
    AwaitingDatagram ↦ no_action state
  }

data ResponsePlan = ResponseFrames ResponderState (List (List UInt8))

fn addressed_plan
      (address : Type) (sender : address) (plan : ResponsePlan)
    : ResponderStep address =
  match plan {
    ResponseFrames state frames ↦
      MkResponderStep address state (address_frames address sender frames)
  }

fn address_frames
      (address : Type) (sender : address) (frames : List (List UInt8))
    : List (ProbeReply address) =
  match frames {
    Nil ↦ Nil (ProbeReply address);
    Cons frame later ↦
      Cons
        (ProbeReply address)
        (Reply address sender frame)
        (address_frames address sender later)
  }

fn plan_response
      (policy : ProbePolicy)
      (state : ResponderState)
      (transport : ProbeTransport)
      (request : Option RequestId)
    : ResponsePlan =
  match request {
    None ↦ ResponseFrames state (Nil (List UInt8));
    Some id ↦ reply_request policy state transport id
  }

fn reply_request
      (policy : ProbePolicy)
      (state : ResponderState)
      (transport : ProbeTransport)
      (id : RequestId)
    : ResponsePlan =
  match state {
    MkResponderState ordinal previous ↦
      let frame =
        encode_answer id
      in
        match transport {
          StreamRequest ↦ emit_reply ordinal previous frame (replays policy);
          DatagramRequest ↦
            match policy {
              AnswerAll ↦ emit_reply (Suc ordinal) previous frame False;
              ReplayPrevious ↦ emit_reply (Suc ordinal) previous frame True;
              MuteDatagrams ↦
                ResponseFrames (MkResponderState (Suc ordinal) previous) (Nil (List UInt8));
              DropFirst count ↦
                match lt_nat ordinal count {
                  True ↦
                    ResponseFrames (MkResponderState (Suc ordinal) previous) (Nil (List UInt8));
                  False ↦ emit_reply (Suc ordinal) previous frame False
                }
            }
        }
  }

fn replays (policy : ProbePolicy) : Bool =
  match policy {
    ReplayPrevious ↦ True;
    AnswerAll ↦ False;
    DropFirst _ ↦ False;
    MuteDatagrams ↦ False
  }

fn emit_reply
      (ordinal : Nat) (previous : Option (List UInt8)) (frame : List UInt8) (replay : Bool)
    : ResponsePlan =
  let
    current = Cons (List UInt8) frame (Nil (List UInt8));
    replies =
      match replay {
        False ↦ current;
        True ↦
          match previous {
            None ↦ current;
            Some previous_frame ↦ Cons (List UInt8) previous_frame current
          }
      }
  in
    ResponseFrames (MkResponderState ordinal (Some (List UInt8) frame)) replies

pub fn action_accepts (actions : List ClientAction) : List RequestId =
  match actions {
    Nil ↦ Nil RequestId;
    Cons action later ↦
      match action {
        Accept id ↦ Cons RequestId id (action_accepts later);
        SendDatagram _ ↦ action_accepts later;
        ArmTimer ↦ action_accepts later;
        OpenStream _ ↦ action_accepts later;
        Drop _ ↦ action_accepts later;
        Fail ↦ action_accepts later
      }
  }

theorem accept_at_phase
      (state : ClientState) (id : RequestId) (phase : ClientPhase)
    : list_elem RequestId id (action_accepts (client_actions (answer_at_phase state id phase)))
      → list_elem RequestId id (outstanding state) =
  match phase {
    Idle ↦ λnot_accepted. absurd not_accepted;
    Answered ↦ λnot_accepted. absurd not_accepted;
    AwaitingDatagram ↦ accept_at_guard state id (decide_member id (outstanding state));
    AwaitingStream ↦ accept_at_guard state id (decide_member id (outstanding state))
  }

theorem accept_at_guard
      (state : ClientState) (id : RequestId) (guard : IdMembership id (outstanding state))
    : list_elem RequestId id (action_accepts (client_actions (answer_pending state id guard)))
      → list_elem RequestId id (outstanding state) =
  match guard {
    IdPresent member ↦ λ_. member;
    IdAbsent _ ↦ λnot_accepted. absurd not_accepted
  }

pub fn within_budget (state : ClientState) : Omega =
  IsTrue (leq_nat (client_attempts state) (client_budget state))

theorem run_budget
      (events : List ClientEvent)
    : (state : ClientState) → within_budget state → within_budget (run_client state events) =
  match events {
    Nil ↦ λstate. λbound. bound;
    Cons event later ↦
      λstate.
        λbound.
          run_budget
            later
            (next_client (client_step state event))
            (step_budget state event bound)
  }

theorem step_budget
      (state : ClientState) (event : ClientEvent)
    : within_budget state → within_budget (next_client (client_step state event)) =
  match event {
    Begin ↦ budget_at_begin state;
    Attempt id ↦ budget_at_attempt_phase state id (client_phase state);
    Answer id ↦ budget_at_answer_phase state id (client_phase state);
    Malformed ↦ budget_at_malformed state (client_phase state)
  }

theorem budget_at_begin
      (state : ClientState)
    : within_budget state → within_budget (next_client (begin_exchange state)) =
  match state {
    MkClientState cap attempts pending past history phase ↦
      budget_at_begin_phase cap attempts pending past history phase
  }

theorem budget_at_begin_phase
      (cap : Nat)
      (attempts : Nat)
      (pending : List RequestId)
      (past : List RequestId)
      (history : List RequestId)
      (phase : ClientPhase)
    : within_budget (MkClientState cap attempts pending past history phase)
      → within_budget
        (next_client (begin_exchange (MkClientState cap attempts pending past history phase))) =
  match phase {
    Idle ↦ λ_. Proved;
    Answered ↦ λ_. Proved;
    AwaitingDatagram ↦ λbound. bound;
    AwaitingStream ↦ λbound. bound
  }

theorem budget_at_attempt_phase
      (state : ClientState) (id : RequestId) (phase : ClientPhase)
    : within_budget state → within_budget (next_client (attempt_at_phase state id phase)) =
  match phase {
    Idle ↦ λbound. bound;
    Answered ↦ λbound. bound;
    AwaitingStream ↦ λbound. bound;
    AwaitingDatagram ↦
      budget_at_fresh_attempt
        state
        id
        (decide_member id (outstanding state))
        (decide_member id (retired state))
  }

theorem budget_at_fresh_attempt
      (state : ClientState)
      (id : RequestId)
      (pending : IdMembership id (outstanding state))
      (past : IdMembership id (retired state))
    : within_budget state → within_budget (next_client (fresh_attempt state id pending past)) =
  match pending {
    IdPresent _ ↦ λbound. bound;
    IdAbsent _ ↦
      match past {
        IdPresent _ ↦ λbound. bound;
        IdAbsent _ ↦
          budget_at_send state id (lt_nat (client_attempts state) (client_budget state)) Refl
      }
  }

theorem budget_at_send
      (state : ClientState) (id : RequestId) (below_budget : Bool)
    : Equal Bool (lt_nat (client_attempts state) (client_budget state)) below_budget
      → within_budget state
      → within_budget (next_client (send_or_fallback state id below_budget)) =
  match below_budget {
    True ↦
      λwithin.
        λ_. (proof to_leq_suc for lt_nat) (client_attempts state) (client_budget state) within;
    False ↦ λ_. λbound. bound
  }

theorem budget_at_answer_phase
      (state : ClientState) (id : RequestId) (phase : ClientPhase)
    : within_budget state → within_budget (next_client (answer_at_phase state id phase)) =
  match phase {
    Idle ↦ λbound. bound;
    Answered ↦ λbound. bound;
    AwaitingDatagram ↦ budget_at_answer state id (decide_member id (outstanding state));
    AwaitingStream ↦ budget_at_answer state id (decide_member id (outstanding state))
  }

theorem budget_at_answer
      (state : ClientState) (id : RequestId) (guard : IdMembership id (outstanding state))
    : within_budget state → within_budget (next_client (answer_pending state id guard)) =
  match guard {
    IdPresent _ ↦ λbound. bound;
    IdAbsent _ ↦ λbound. bound
  }

theorem budget_at_malformed
      (state : ClientState) (phase : ClientPhase)
    : within_budget state → within_budget (next_client (malformed_at_phase state phase)) =
  match phase {
    Idle ↦ λbound. bound;
    Answered ↦ λbound. bound;
    AwaitingStream ↦ λbound. bound;
    AwaitingDatagram ↦ λbound. bound
  }

-- The two cross-list facts say where ids can move; distinctness is only
-- about accepted ids, not all possible lists in an arbitrary state.
fn separated (pending : List RequestId) (past : List RequestId) : Omega =
  (id : RequestId) → list_elem RequestId id pending → list_elem RequestId id past → Bottom

fn included (history : List RequestId) (past : List RequestId) : Omega =
  (id : RequestId) → list_elem RequestId id history → list_elem RequestId id past

pub fn distinct_ids (ids : List RequestId) : Omega =
  match ids {
    Nil ↦ Top;
    Cons head tail ↦ And (list_elem RequestId head tail → Bottom) (distinct_ids tail)
  }

fn id_invariant (state : ClientState) : Omega =
  And
    (separated (outstanding state) (retired state))
    (And (included (accepted state) (retired state)) (distinct_ids (accepted state)))

theorem mk_id_invariant
      (state : ClientState)
      (apart : separated (outstanding state) (retired state))
      (inside : included (accepted state) (retired state))
      (unique : distinct_ids (accepted state))
    : id_invariant state =
  let
    apart_goal = separated (outstanding state) (retired state);
    inside_goal = included (accepted state) (retired state);
    unique_goal = distinct_ids (accepted state)
  in
    and_intro
      apart_goal
      (And inside_goal unique_goal)
      apart
      (and_intro inside_goal unique_goal inside unique)

theorem id_separated
      (state : ClientState) (inv : id_invariant state)
    : separated (outstanding state) (retired state) =
  inv.1

theorem id_included
      (state : ClientState) (inv : id_invariant state)
    : included (accepted state) (retired state) =
  inv.2.1

theorem id_unique
      (state : ClientState) (inv : id_invariant state)
    : distinct_ids (accepted state) =
  inv.2.2

theorem run_id_invariant
      (events : List ClientEvent)
    : (state : ClientState) → id_invariant state → id_invariant (run_client state events) =
  match events {
    Nil ↦ λstate. λknown. known;
    Cons event later ↦
      λstate.
        λknown.
          run_id_invariant
            later
            (next_client (client_step state event))
            (step_id_invariant state event known)
  }

theorem step_id_invariant
      (state : ClientState) (event : ClientEvent)
    : id_invariant state → id_invariant (next_client (client_step state event)) =
  match event {
    Begin ↦ invariant_at_begin state;
    Attempt id ↦ invariant_at_attempt state id (client_phase state);
    Answer id ↦ invariant_at_answer state id (client_phase state);
    Malformed ↦ invariant_at_malformed state (client_phase state)
  }

theorem invariant_at_begin
      (state : ClientState)
    : id_invariant state → id_invariant (next_client (begin_exchange state)) =
  match state {
    MkClientState cap sends pending past history phase ↦
      invariant_at_begin_phase cap sends pending past history phase
  }

theorem invariant_at_begin_phase
      (cap : Nat)
      (sends : Nat)
      (pending : List RequestId)
      (past : List RequestId)
      (history : List RequestId)
      (phase : ClientPhase)
    : id_invariant (MkClientState cap sends pending past history phase)
      → id_invariant
        (next_client (begin_exchange (MkClientState cap sends pending past history phase))) =
  match phase {
    Idle ↦
      λknown. reset_pending_invariant (MkClientState cap sends pending past history Idle) known;
    Answered ↦
      λknown.
        reset_pending_invariant (MkClientState cap sends pending past history Answered) known;
    AwaitingDatagram ↦ λknown. known;
    AwaitingStream ↦ λknown. known
  }

theorem reset_pending_invariant
      (state : ClientState) (known : id_invariant state)
    : id_invariant
        (MkClientState
          (client_budget state)
          Zero
          (Nil RequestId)
          (retired state)
          (accepted state)
          AwaitingDatagram) =
  mk_id_invariant
    (MkClientState
      (client_budget state)
      Zero
      (Nil RequestId)
      (retired state)
      (accepted state)
      AwaitingDatagram)
    (λid. λmember. λ_. absurd member)
    (id_included state known)
    (id_unique state known)

theorem invariant_at_attempt
      (state : ClientState) (id : RequestId) (phase : ClientPhase)
    : id_invariant state → id_invariant (next_client (attempt_at_phase state id phase)) =
  match phase {
    Idle ↦ λknown. known;
    Answered ↦ λknown. known;
    AwaitingStream ↦ λknown. known;
    AwaitingDatagram ↦
      invariant_at_fresh
        state
        id
        (decide_member id (outstanding state))
        (decide_member id (retired state))
  }

theorem invariant_at_fresh
      (state : ClientState)
      (id : RequestId)
      (pending : IdMembership id (outstanding state))
      (past : IdMembership id (retired state))
    : id_invariant state → id_invariant (next_client (fresh_attempt state id pending past)) =
  match pending {
    IdPresent _ ↦ λknown. known;
    IdAbsent not_pending ↦
      match past {
        IdPresent _ ↦ λknown. known;
        IdAbsent not_retired ↦
          invariant_at_send
            state
            id
            (lt_nat (client_attempts state) (client_budget state))
            not_pending
            not_retired
      }
  }

theorem invariant_at_send
      (state : ClientState) (id : RequestId) (below_budget : Bool)
    : (list_elem RequestId id (outstanding state) → Bottom)
      → (list_elem RequestId id (retired state) → Bottom)
      → id_invariant state
      → id_invariant (next_client (send_or_fallback state id below_budget)) =
  match below_budget {
    True ↦
      λnot_pending.
        λnot_retired.
          λknown.
            mk_id_invariant
              (next_client (send_or_fallback state id True))
              (separate_cons
                id
                (outstanding state)
                (retired state)
                not_retired
                (id_separated state known))
              (id_included state known)
              (id_unique state known);
    False ↦
      λnot_pending.
        λnot_retired.
          λknown.
            let
              pending = outstanding state;
              past = retired state;
              retired_next = list_append RequestId pending past
            in
              mk_id_invariant
                (next_client (send_or_fallback state id False))
                (separate_cons
                  id
                  (Nil RequestId)
                  retired_next
                  (split_append RequestId id pending past Bottom not_pending not_retired)
                  (λother. λmember. λ_. absurd member))
                (λother.
                  λin_history.
                    list_elem_append_right
                      RequestId
                      other
                      pending
                      past
                      (id_included state known other in_history))
                (id_unique state known)
  }

theorem separate_cons
      (id : RequestId)
      (pending : List RequestId)
      (past : List RequestId)
      (fresh : list_elem RequestId id past → Bottom)
      (apart : separated pending past)
    : separated (Cons RequestId id pending) past =
  λother.
    λin_pending.
      λin_past.
        elim_trunc
          Bottom
          (λwhere_id.
            match where_id {
              Inl same ↦ fresh (list_elem_transport RequestId other id same past in_past);
              Inr later ↦ apart other later in_past
            })
          in_pending

theorem split_append
      (a : Type) (id : a) (left : List a) (right : List a) (goal : Omega)
    : (list_elem a id left → goal)
      → (list_elem a id right → goal)
      → list_elem a id (list_append a left right)
      → goal =
  match left {
    Nil ↦ λon_left. λon_right. on_right;
    Cons head tail ↦
      λon_left.
        λon_right.
          λmember.
            elim_trunc
              goal
              (λwhere_id.
                match where_id {
                  Inl same ↦
                    on_left (trunc_intro (Inl (Equal a id head) (list_elem a id tail) same));
                  Inr later ↦
                    split_append
                      a
                      id
                      tail
                      right
                      goal
                      (λin_tail. on_left (list_elem_later a id head tail in_tail))
                      on_right
                      later
                })
              member
  }

theorem invariant_at_answer
      (state : ClientState) (id : RequestId) (phase : ClientPhase)
    : id_invariant state → id_invariant (next_client (answer_at_phase state id phase)) =
  match phase {
    Idle ↦ λknown. known;
    Answered ↦ λknown. known;
    AwaitingDatagram ↦ invariant_answer_guard state id (decide_member id (outstanding state));
    AwaitingStream ↦ invariant_answer_guard state id (decide_member id (outstanding state))
  }

theorem invariant_answer_guard
      (state : ClientState) (id : RequestId) (guard : IdMembership id (outstanding state))
    : id_invariant state → id_invariant (next_client (answer_pending state id guard)) =
  match guard {
    IdAbsent _ ↦ λknown. known;
    IdPresent member ↦ invariant_after_accept state id member
  }

theorem invariant_after_accept
      (state : ClientState)
      (id : RequestId)
      (member : list_elem RequestId id (outstanding state))
    : id_invariant state
      → id_invariant
        (next_client (answer_pending state id (IdPresent id (outstanding state) member))) =
  λknown.
    let
      pending = outstanding state;
      past = retired state;
      history = accepted state;
      new_accept = Cons RequestId id (Nil RequestId);
      retired_next = list_append RequestId pending past;
      member_next = list_elem_append_left RequestId id pending past member
    in
      mk_id_invariant
        (next_client (answer_pending state id (IdPresent id pending member)))
        (λother. λin_pending. λ_. absurd in_pending)
        (λother.
          λin_history.
            split_append
              RequestId
              other
              history
              new_accept
              (list_elem RequestId other retired_next)
              (λprior.
                list_elem_append_right
                  RequestId
                  other
                  pending
                  past
                  (id_included state known other prior))
              (λlatest.
                list_elem_transport
                  RequestId
                  id
                  other
                  (sym RequestId other id (member_singleton other id latest))
                  retired_next
                  member_next)
              in_history)
        (distinct_snoc
          history
          id
          (λprior. id_separated state known id member (id_included state known id prior))
          (id_unique state known))

theorem member_singleton
      (candidate : RequestId) (only_id : RequestId)
    : list_elem RequestId candidate (Cons RequestId only_id (Nil RequestId))
      → Equal RequestId candidate only_id =
  λmember.
    elim_trunc
      (Equal RequestId candidate only_id)
      (λwhere_id.
        match where_id {
          Inl same ↦ same;
          Inr later ↦ absurd later
        })
      member

theorem distinct_snoc
      (history : List RequestId) (fresh : RequestId)
    : (list_elem RequestId fresh history → Bottom)
      → distinct_ids history
      → distinct_ids (list_append RequestId history (Cons RequestId fresh (Nil RequestId))) =
  match history {
    Nil ↦ λnot_accepted. λunique. (λmember.member, Proved);
    Cons head tail ↦
      λnot_accepted.
        λunique.
          let
            singleton = Cons RequestId fresh (Nil RequestId);
            excludes_head =
              split_append
                RequestId
                head
                tail
                singleton
                Bottom
                unique.1
                (λat_end.
                  not_accepted
                    (list_elem_transport
                      RequestId
                      head
                      fresh
                      (member_singleton head fresh at_end)
                      (Cons RequestId head tail)
                      (list_elem_head RequestId head tail)));
            tail_unique =
              distinct_snoc
                tail
                fresh
                (λprior. not_accepted (list_elem_later RequestId fresh head tail prior))
                unique.2
          in
            (excludes_head, tail_unique)
  }

theorem invariant_at_malformed
      (state : ClientState) (phase : ClientPhase)
    : id_invariant state → id_invariant (next_client (malformed_at_phase state phase)) =
  match phase {
    Idle ↦ λknown. known;
    Answered ↦ λknown. known;
    AwaitingDatagram ↦ λknown. known;
    AwaitingStream ↦ λknown. known
  }

pub fn responder_next (address : Type) (step : ResponderStep address) : ResponderState =
  match step {
    MkResponderStep state _ ↦ state
  }

pub fn responder_replies
      (address : Type) (step : ResponderStep address)
    : List (ProbeReply address) =
  match step {
    MkResponderStep _ replies ↦ replies
  }

fn reply_address (address : Type) (reply : ProbeReply address) : address =
  match reply {
    Reply peer _ ↦ peer
  }

pub fn received_sender (address : Type) (receipt : ProbeReceipt address) : address =
  match receipt {
    Received _ sender _ ↦ sender
  }

theorem plan_reply_destination
      (address : Type)
      (sender : address)
      (plan : ResponsePlan)
      (peer : address)
      (frame : List UInt8)
    : list_elem
        (ProbeReply address)
        (Reply address peer frame)
        (responder_replies address (addressed_plan address sender plan))
      → Equal address peer sender =
  match plan {
    ResponseFrames _ frames ↦ frame_destination address sender frames peer frame
  }

theorem frame_destination
      (address : Type)
      (sender : address)
      (frames : List (List UInt8))
      (peer : address)
      (frame : List UInt8)
    : list_elem
        (ProbeReply address)
        (Reply address peer frame)
        (address_frames address sender frames)
      → Equal address peer sender =
  match frames {
    Nil ↦ λnever. absurd never;
    Cons first later ↦
      λmember.
        elim_trunc
          (Equal address peer sender)
          (λwhere_reply.
            match where_reply {
              Inl same ↦
                cong
                  (ProbeReply address)
                  address
                  (Reply address peer frame)
                  (Reply address sender first)
                  (reply_address address)
                  same;
              Inr rest ↦ frame_destination address sender later peer frame rest
            })
          member
  }

pub fn sender_history (address : Type) (receipts : List (ProbeReceipt address)) : List address =
  match receipts {
    Nil ↦ Nil address;
    Cons receipt later ↦
      Cons address (received_sender address receipt) (sender_history address later)
  }

pub fn run_replies
      (address : Type)
      (policy : ProbePolicy)
      (state : ResponderState)
      (receipts : List (ProbeReceipt address))
    : List (ProbeReply address) =
  match receipts {
    Nil ↦ Nil (ProbeReply address);
    Cons receipt later ↦
      let step =
        responder_step address policy state receipt
      in
        list_append
          (ProbeReply address)
          (responder_replies address step)
          (run_replies address policy (responder_next address step) later)
  }

fn datagram_send_count (actions : List ClientAction) : Nat =
  match actions {
    Nil ↦ Zero;
    Cons action later ↦
      match action {
        SendDatagram _ ↦ Suc (datagram_send_count later);
        ArmTimer ↦ datagram_send_count later;
        OpenStream _ ↦ datagram_send_count later;
        Accept _ ↦ datagram_send_count later;
        Drop _ ↦ datagram_send_count later;
        Fail ↦ datagram_send_count later
      }
  }

fn after_begin (phase : ClientPhase) (before : Nat) : Nat =
  match phase {
    Idle ↦ Zero;
    Answered ↦ Zero;
    AwaitingDatagram ↦ before;
    AwaitingStream ↦ before
  }

fn counted_attempts (state : ClientState) (step : ClientStep) : Omega =
  let sends =
    datagram_send_count (client_actions step)
  in
    And
      (IsTrue (leq_nat sends (Suc Zero)))
      (Equal Nat (client_attempts (next_client step)) (add (client_attempts state) sends))

fn counted_begin (state : ClientState) (step : ClientStep) : Omega =
  And
    (Equal Nat (datagram_send_count (client_actions step)) Zero)
    (Equal
      Nat
      (client_attempts (next_client step))
      (after_begin (client_phase state) (client_attempts state)))

pub fn send_count_contract (state : ClientState) (event : ClientEvent) : Omega =
  let step =
    client_step state event
  in
    match event {
      Begin ↦ counted_begin state step;
      Attempt _ ↦ counted_attempts state step;
      Answer _ ↦ counted_attempts state step;
      Malformed ↦ counted_attempts state step
    }

theorem count_at_begin (state : ClientState) : counted_begin state (begin_exchange state) =
  match state {
    MkClientState cap sends pending past history phase ↦
      count_begin_phase cap sends pending past history phase
  }

theorem count_begin_phase
      (cap : Nat)
      (sends : Nat)
      (pending : List RequestId)
      (past : List RequestId)
      (history : List RequestId)
      (phase : ClientPhase)
    : counted_begin
        (MkClientState cap sends pending past history phase)
        (begin_exchange (MkClientState cap sends pending past history phase)) =
  match phase {
    Idle ↦ (Proved, Proved);
    Answered ↦ (Proved, Proved);
    AwaitingDatagram ↦ (Proved, Refl);
    AwaitingStream ↦ (Proved, Refl)
  }

theorem count_at_attempt
      (state : ClientState) (id : RequestId) (phase : ClientPhase)
    : counted_attempts state (attempt_at_phase state id phase) =
  match phase {
    Idle ↦ (Proved, Refl);
    Answered ↦ (Proved, Refl);
    AwaitingStream ↦ (Proved, Refl);
    AwaitingDatagram ↦
      count_fresh_attempt
        state
        id
        (decide_member id (outstanding state))
        (decide_member id (retired state))
  }

theorem count_fresh_attempt
      (state : ClientState)
      (id : RequestId)
      (pending : IdMembership id (outstanding state))
      (past : IdMembership id (retired state))
    : counted_attempts state (fresh_attempt state id pending past) =
  match pending {
    IdPresent _ ↦ (Proved, Refl);
    IdAbsent _ ↦
      match past {
        IdPresent _ ↦ (Proved, Refl);
        IdAbsent _ ↦
          count_at_send state id (lt_nat (client_attempts state) (client_budget state))
      }
  }

theorem count_at_send
      (state : ClientState) (id : RequestId) (below_budget : Bool)
    : counted_attempts state (send_or_fallback state id below_budget) =
  match below_budget {
    True ↦ (Proved, Refl);
    False ↦ (Proved, Refl)
  }

theorem count_at_answer
      (state : ClientState) (id : RequestId) (phase : ClientPhase)
    : counted_attempts state (answer_at_phase state id phase) =
  match phase {
    Idle ↦ (Proved, Refl);
    Answered ↦ (Proved, Refl);
    AwaitingDatagram ↦ count_answer_guard state id (decide_member id (outstanding state));
    AwaitingStream ↦ count_answer_guard state id (decide_member id (outstanding state))
  }

theorem count_answer_guard
      (state : ClientState) (id : RequestId) (guard : IdMembership id (outstanding state))
    : counted_attempts state (answer_pending state id guard) =
  match guard {
    IdPresent _ ↦ (Proved, Refl);
    IdAbsent _ ↦ (Proved, Refl)
  }

theorem count_at_malformed
      (state : ClientState) (phase : ClientPhase)
    : counted_attempts state (malformed_at_phase state phase) =
  match phase {
    Idle ↦ (Proved, Refl);
    Answered ↦ (Proved, Refl);
    AwaitingStream ↦ (Proved, Refl);
    AwaitingDatagram ↦ (Proved, Refl)
  }
```

## Using it

Start the client with `client_start budget`. Apply `client_step` to `Begin`
before the exchange, `Attempt id` for each fresh ID, and `Answer id` or
`Malformed` for incoming frames. Execute the returned actions in order and
carry `next_client` to the next event. `outstanding_attempt` recovers the
ordinal of an answered datagram from the state before its `Answer` step.

Start the responder with `responder_start` and choose one policy for the run.
Pass the actual sender and the received frame to `responder_step`. Execute
`responder_replies` and retain `responder_next`. Stream requests do not
consume the drop policy's datagram quota. Malformed frames change neither the
responder state nor its replies.

## Laws & proofs

- `accept_only_outstanding` ties an emitted acceptance to membership in the
  outstanding list before the step.
- `accepted_at_most_once` inducts over any input event list. Outstanding
  and retired IDs remain disjoint, and all accepted IDs remain retired.
  On acceptance these facts rule out membership in the previous acceptance
  history, so appending the accepted ID preserves pairwise distinctness.
- `attempts_within_budget` inducts over the same run. `send_counts_attempt`
  connects the counter to the emitted send actions, with a separate reset
  case for a legal `Begin`.
- `responder_replies_to_sender` covers every reply under every policy:
  addressing occurs after the payload plan and always uses the current
  receipt's sender. The run corollary proves membership among receipt senders.
- `parse_encode_request` and `parse_encode_answer` give the round trips for
  any ID whose length is eight.

## Design notes

An ID is checked against both outstanding and retired IDs before any send.
A collision yields `Fail`. Outstanding datagram IDs are kept newest first so
an answer to an older attempt can still be accepted. Moving to the stream
retires all datagram IDs and installs just the fresh stream ID. A stale or
unsolicited answer yields `Drop`; malformed stream data yields `Fail`.

The protocol does not guarantee delivery or a successful connection. The
application manages deadlines, entropy, socket lifetimes, and I/O failures.

## References

- [FFI and I/O](../../../../spec/30-surface/38-ffi-io.md), §§1.13, 1.15–1.16.

## Trust & derivation

The state transition and proofs use the existing `DecEq (List UInt8)`
instance and its soundness and completeness fields for ID equality.
Membership is `Data.Collections.Derived.list_elem`. The package adds no
axiom, primitive, effect or capability; imported providers keep their
inherited trust.
