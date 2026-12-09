# Stream-service lifecycle

Run a framed service with shared readiness, peer buffering and shutdown.

## Contents

- [Motivation](#1-motivation)
- [Definition](#2-definition)
- [Using it](#3-using-it)
- [Laws & proofs](#4-laws--proofs)
- [Design notes](#5-design-notes)
- [References](#6-references)
- [Trust & derivation](#7-trust--derivation)

## 1. Motivation

Run a framed service with shared readiness, peer buffering and shutdown.

## 2. Definition

```ken
import Capability.Console.Text (print_line)

import Capability.Net.Stream
  (SocketAddress,
    with_socket_listener,
    with_socket_accept,
    receive_socket,
    send_socket,
    close_socket)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Buffer
  (BufferHandle,
    BufferWindow,
    MkBufferWindow,
    freeze,
    thaw,
    transfer_count_int,
    transfer_count_nat)

import Capability.System.Readiness
  (with_readiness_set,
    with_signal_claim,
    signal_claim_take,
    Signal,
    Nonblocking,
    readiness_register,
    readiness_deregister,
    readiness_wait,
    ReadinessOutcome,
    ReadinessReady,
    ReadinessExpired,
    MemberReady,
    MemberReleased,
    ReadableInterest,
    LevelTriggered)

import Capability.System.Resource
  (ResourceBodyResult,
    ResourceBodyOk,
    ResourceBodyErr,
    ResourceBracketResult,
    ResourceBracketOk,
    ResourceBracketBodyError,
    ResourceBracketReleaseError,
    ResourceBracketBodyAndReleaseError,
    withBuffer)

import Application.Service.Connection
  (Wire, Frame, Ending, Hold, Close, Drained, MkDrained, step, from_host, to_host)

import Data.Collections.List (length)

import Data.Numeric.FixedWidth (intToUInt16)

import Protocol.Encoding.Varint (Octet)

pub proc serve
      (a : Auth)
      (s : Type)
      (q : Type)
      (r : Type)
      (reader : List Octet → Frame q r)
      (handler : s → q → HostIO a (Pair s Wire))
      (refuse : r → Wire)
      (start : s)
      (budget : Nat)
      (cap : Cap a)
      (address : SocketAddress)
    : HostIO a ExitCode
    visits [FS, Net, Console] =
  host_bind
    a
    (Result ResourceError (ResourceBracketResult Unit Unit))
    ExitCode
    (with_signal_claim
      a
      Unit
      Unit
      (Cons Signal Signal.Terminate (Cons Signal Signal.Interrupt (Nil Signal)))
      (serve_claim a s q r reader handler refuse start budget cap address))
    (λanswer.
      match settled answer {
        True ↦ host_pure a ExitCode ExitCode.Success;
        False ↦ host_pure a ExitCode (ExitCode.Failure 70)
      })

proc serve_claim
      (a : Auth)
      (s : Type)
      (q : Type)
      (r : Type)
      (reader : Wire → Frame q r)
      (handler : s → q → HostIO a (Pair s Wire))
      (refuse : r → Wire)
      (start : s)
      (budget : Nat)
      (cap : Cap a)
      (address : SocketAddress)
      (claim : Claim)
    : HostIO a Body
    visits [FS, Net, Console] =
  host_bind
    a
    (Result ResourceError (ResourceBracketResult Unit Unit))
    Body
    (with_readiness_set
      a
      Unit
      Unit
      (serve_set a s q r reader handler refuse start budget cap address claim))
    (λanswer.
      match settled answer {
        True ↦ passed a;
        False ↦ failed a
      })

proc serve_set
      (a : Auth)
      (s : Type)
      (q : Type)
      (r : Type)
      (reader : Wire → Frame q r)
      (handler : s → q → HostIO a (Pair s Wire))
      (refuse : r → Wire)
      (start : s)
      (budget : Nat)
      (cap : Cap a)
      (address : SocketAddress)
      (claim : Claim)
      (set : Set)
    : HostIO a Body
    visits [FS, Net, Console] =
  host_bind
    a
    (Result ResourceError Unit)
    Body
    (readiness_register
      a
      set
      ResourceKind.SignalClaim
      claim
      ReadableInterest
      LevelTriggered
      (0 : UInt16))
    (λregistered.
      match registered {
        Err _ ↦ failed a;
        Ok _ ↦
          host_bind
            a
            (Result ResourceError (ResourceBracketResult Unit Unit))
            Body
            (withBuffer
              a
              Unit
              Unit
              (2048 : Int)
              (serve_buffer a s q r reader handler refuse start budget cap address set claim))
            (λanswer.
              match settled answer {
                True ↦ passed a;
                False ↦ failed a
              })
      })

proc serve_buffer
      (a : Auth)
      (s : Type)
      (q : Type)
      (r : Type)
      (reader : Wire → Frame q r)
      (handler : s → q → HostIO a (Pair s Wire))
      (refuse : r → Wire)
      (start : s)
      (budget : Nat)
      (cap : Cap a)
      (address : SocketAddress)
      (set : Set)
      (claim : Claim)
      (buffer : BufferHandle)
    : HostIO a Body
    visits [FS, Net, Console] =
  host_bind
    a
    (Result ResourceError (ResourceBracketResult Unit Unit))
    Body
    (with_socket_listener
      a
      Unit
      Unit
      cap
      address
      (serve_listener a s q r reader handler refuse start budget set claim buffer))
    (λanswer.
      match settled answer {
        True ↦ passed a;
        False ↦ failed a
      })

proc serve_listener
      (a : Auth)
      (s : Type)
      (q : Type)
      (r : Type)
      (reader : Wire → Frame q r)
      (handler : s → q → HostIO a (Pair s Wire))
      (refuse : r → Wire)
      (start : s)
      (budget : Nat)
      (set : Set)
      (claim : Claim)
      (buffer : BufferHandle)
      (listener : Listener)
    : HostIO a Body
    visits [FS, Net, Console] =
  host_bind
    a
    (Result ResourceError Unit)
    Body
    (readiness_register
      a
      set
      ResourceKind.SocketListener
      listener
      ReadableInterest
      LevelTriggered
      (1 : UInt16))
    (λregistered.
      match registered {
        Err _ ↦ failed a;
        Ok _ ↦
          host_bind
            a
            Unit
            Body
            (host_console a Unit (print_line "serving"))
            (λ_.
              serve_loop
                a
                s
                q
                r
                reader
                handler
                refuse
                set
                claim
                listener
                buffer
                budget
                start
                (Nil Peer)
                (2 : Int))
      })

proc serve_loop
      (a : Auth)
      (s : Type)
      (q : Type)
      (r : Type)
      (reader : Wire → Frame q r)
      (handler : s → q → HostIO a (Pair s Wire))
      (refuse : r → Wire)
      (set : Set)
      (claim : Claim)
      (listener : Listener)
      (buffer : BufferHandle)
      (fuel : Nat)
      (entries : s)
      (peers : Peers)
      (index : Int)
    : HostIO a Body
    visits [FS, Net, Console] =
  match fuel {
    Zero ↦ passed a;
    Suc more ↦
      let next =
        serve_loop a s q r reader handler refuse set claim listener buffer more
      in
        host_bind
          a
          (Result ResourceError ReadinessOutcome)
          Body
          (readiness_wait a set forever)
          (λanswer.
            match answer {
              Ok (ReadinessReady event _) ↦
                match event {
                  MemberReady tag _ ↦
                    dispatch
                      a
                      s
                      q
                      r
                      reader
                      handler
                      refuse
                      set
                      claim
                      listener
                      buffer
                      tag
                      entries
                      peers
                      index
                      next;
                  MemberReleased _ ↦ next entries peers index
                };
              Ok ReadinessExpired ↦ passed a;
              Err _ ↦ failed a
            })
  }

proc dispatch
      (a : Auth)
      (s : Type)
      (q : Type)
      (r : Type)
      (reader : Wire → Frame q r)
      (handler : s → q → HostIO a (Pair s Wire))
      (refuse : r → Wire)
      (set : Set)
      (claim : Claim)
      (listener : Listener)
      (buffer : BufferHandle)
      (tag : UInt16)
      (entries : s)
      (peers : Peers)
      (index : Int)
      (next : Next a s)
    : HostIO a Body
    visits [FS, Net, Console] =
  match tag_is tag (0 : Int) {
    True ↦
      host_bind
        a
        (Result ResourceError (Nonblocking Signal))
        Body
        (signal_claim_take a claim)
        (λtaken.
          match taken {
            Ok (Nonblocking.Completed _) ↦ passed a;
            Ok Nonblocking.WouldBlock ↦ next entries peers index;
            Err _ ↦ failed a
          });
    False ↦
      match tag_is tag (1 : Int) {
        True ↦ accept_peer a s q r reader handler refuse set listener entries peers index next;
        False ↦
          match peer_with tag peers {
            None ↦ next entries peers index;
            Some peer ↦
              receive_from
                a
                s
                q
                r
                reader
                handler
                refuse
                set
                buffer
                peer
                entries
                peers
                index
                next
          }
      }
  }

proc accept_peer
      (a : Auth)
      (s : Type)
      (q : Type)
      (r : Type)
      (reader : Wire → Frame q r)
      (handler : s → q → HostIO a (Pair s Wire))
      (refuse : r → Wire)
      (set : Set)
      (listener : Listener)
      (entries : s)
      (peers : Peers)
      (index : Int)
      (next : Next a s)
    : HostIO a Body
    visits [FS, Net, Console] =
  match intToUInt16 index {
    None ↦ failed a;
    Some tag ↦
      host_bind
        a
        (Result ResourceError (ResourceBracketResult Unit Unit))
        Body
        (with_socket_accept
          a
          Unit
          Unit
          listener
          (λstream.
            host_bind
              a
              (Result ResourceError Unit)
              Body
              (readiness_register
                a
                set
                ResourceKind.SocketStream
                stream
                ReadableInterest
                LevelTriggered
                tag)
              (λregistered.
                match registered {
                  Ok _ ↦
                    next
                      entries
                      (Cons Peer (MkPeer tag stream (Nil Octet)) peers)
                      (add_int index (1 : Int));
                  Err _ ↦ failed a
                })))
        (λaccepted.
          match accepted {
            Ok (ResourceBracketOk _) ↦ passed a;
            Ok (ResourceBracketBodyError _) ↦ failed a;
            Ok (ResourceBracketReleaseError _) ↦ failed a;
            Ok (ResourceBracketBodyAndReleaseError _ _) ↦ failed a;
            Err _ ↦ next entries peers index
          })
  }

proc receive_from
      (a : Auth)
      (s : Type)
      (q : Type)
      (r : Type)
      (reader : Wire → Frame q r)
      (handler : s → q → HostIO a (Pair s Wire))
      (refuse : r → Wire)
      (set : Set)
      (buffer : BufferHandle)
      (peer : Peer)
      (entries : s)
      (peers : Peers)
      (index : Int)
      (next : Next a s)
    : HostIO a Body
    visits [FS, Net, Console] =
  match peer {
    MkPeer tag stream pending ↦
      let
        others = without_peer tag peers;
        ended : Unit → HostIO a Body = λ_. next entries others index
      in
        host_bind
          a
          (Result ResourceError ReadProgress)
          Body
          (receive_socket a stream buffer window)
          (λreceived.
            match received {
              Ok (ReadProgress.ReadSome span _) ↦
                host_bind
                  a
                  (Result ResourceError Bytes)
                  Body
                  (freeze a buffer span)
                  (λfrozen.
                    match frozen {
                      Ok payload ↦
                        drive_peer
                          a
                          s
                          q
                          r
                          reader
                          handler
                          refuse
                          set
                          buffer
                          tag
                          stream
                          pending
                          (from_host (bytes_to_list payload))
                          entries
                          others
                          index
                          next;
                      Err _ ↦ close_peer a set tag stream ended
                    });
              Ok ReadProgress.ReadEof ↦ close_peer a set tag stream ended;
              Err _ ↦ close_peer a set tag stream ended
            })
  }

proc drive_peer
      (a : Auth)
      (s : Type)
      (q : Type)
      (r : Type)
      (reader : Wire → Frame q r)
      (handler : s → q → HostIO a (Pair s Wire))
      (refuse : r → Wire)
      (set : Set)
      (buffer : BufferHandle)
      (tag : UInt16)
      (stream : Stream)
      (pending : Wire)
      (bytes : Wire)
      (state : s)
      (others : Peers)
      (index : Int)
      (next : Next a s)
    : HostIO a Body
    visits [FS, Net, Console] =
  match step q r reader pending bytes {
    MkDrained items ending ↦
      drive
        a
        s
        q
        r
        handler
        refuse
        stream
        buffer
        state
        items
        ending
        (λupdated.
          λkeep.
            match keep {
              None ↦ close_peer a set tag stream (λ_. next updated others index);
              Some suffix ↦ next updated (Cons Peer (MkPeer tag stream suffix) others) index
            })
  }

-- Execute and send each reply before running the next handler. Failure
-- keeps the state returned by the last handler, but abandons this batch.
proc drive
      (a : Auth)
      (s : Type)
      (q : Type)
      (r : Type)
      (handler : s → q → HostIO a (Pair s Wire))
      (refuse : r → Wire)
      (stream : Stream)
      (buffer : BufferHandle)
      (state : s)
      (items : List q)
      (ending : Ending r)
      (next : s → Option Wire → HostIO a Body)
    : HostIO a Body
    visits [FS, Net, Console] =
  match items {
    Cons item later ↦
      host_bind
        a
        (Pair s Wire)
        Body
        (handler state item)
        (λanswered.
          let updated =
            pair_fst s Wire answered
          in
            host_bind
              a
              Bool
              Body
              (send_wire a stream buffer (pair_snd s Wire answered))
              (λsent.
                match sent {
                  False ↦ next updated (None Wire);
                  True ↦ drive a s q r handler refuse stream buffer updated later ending next
                }));
    Nil ↦
      match ending {
        Hold kept ↦ next state (Some Wire kept);
        Close reason ↦
          match reason {
            None ↦ next state (None Wire);
            Some why ↦
              host_bind
                a
                Bool
                Body
                (send_wire a stream buffer (refuse why))
                (λ_. next state (None Wire))
          }
      }
  }

proc send_wire
      (a : Auth) (stream : Stream) (buffer : BufferHandle) (wire : Wire)
    : HostIO a Bool
    visits [FS, Net] =
  match to_host wire {
    None ↦ host_pure a Bool False;
    Some Nil ↦ host_pure a Bool True;
    Some (Cons first rest) ↦
      send_all a stream buffer (Cons UInt8 first rest) (Suc (length UInt8 rest))
  }

proc close_peer
      (a : Auth) (set : Set) (tag : UInt16) (stream : Stream) (next : Unit → HostIO a Body)
    : HostIO a Body
    visits [FS, Net] =
  host_bind
    a
    (Result ResourceError Unit)
    Body
    (readiness_deregister a set tag)
    (λ_. host_bind a (Result ResourceError Unit) Body (close_socket a stream) (λ_. next MkUnit))

fn settled (answer : Result ResourceError (ResourceBracketResult Unit Unit)) : Bool =
  match answer {
    Ok (ResourceBracketOk _) ↦ True;
    Ok (ResourceBracketBodyError _) ↦ False;
    Ok (ResourceBracketReleaseError _) ↦ False;
    Ok (ResourceBracketBodyAndReleaseError _ _) ↦ False;
    Err _ ↦ False
  }

fn passed (a : Auth) : HostIO a Body = host_pure a Body (ResourceBodyOk Unit Unit MkUnit)

fn failed (a : Auth) : HostIO a Body = host_pure a Body (ResourceBodyErr Unit Unit MkUnit)

fn peer_with (tag : UInt16) (peers : Peers) : Option Peer =
  match peers {
    Nil ↦ None Peer;
    Cons peer tail ↦
      match peer {
        MkPeer found _ _ ↦
          match tag_is tag (uint16_to_int found) {
            True ↦ Some Peer peer;
            False ↦ peer_with tag tail
          }
      }
  }

fn without_peer (tag : UInt16) (peers : Peers) : Peers =
  match peers {
    Nil ↦ Nil Peer;
    Cons peer tail ↦
      match peer {
        MkPeer found _ _ ↦
          match tag_is tag (uint16_to_int found) {
            True ↦ tail;
            False ↦ Cons Peer peer (without_peer tag tail)
          }
      }
  }

fn tag_is (tag : UInt16) (value : Int) : Bool = eq_int (uint16_to_int tag) value

fn Next (a : Auth) (s : Type) : Type = s → Peers → Int → HostIO a Body

const Peers : Type = List Peer

data Peer = MkPeer UInt16 Stream Wire

proc send_all
      (a : Auth) (stream : Stream) (buffer : BufferHandle) (bytes : List UInt8) (fuel : Nat)
    : HostIO a Bool
    visits [FS, Net] =
  send_remaining a stream buffer bytes (2048 : Int) fuel

-- bytes is the unsent reply; room bounds the still-unwritten part of
-- the current chunk. Each successful send consumes at least one byte,
-- so the reply length bounds all attempts.
proc send_remaining
      (a : Auth)
      (stream : Stream)
      (buffer : BufferHandle)
      (bytes : List UInt8)
      (room : Int)
      (fuel : Nat)
    : HostIO a Bool
    visits [FS, Net] =
  match fuel {
    Zero ↦ host_pure a Bool False;
    Suc more ↦
      host_bind
        a
        (Result ResourceError BufferSpan)
        Bool
        (thaw a buffer (0 : Int) (list_to_bytes (take_bytes room bytes)))
        (λthawed.
          match thawed {
            Err _ ↦ host_pure a Bool False;
            Ok span ↦
              host_bind
                a
                (Result ResourceError WriteProgress)
                Bool
                (send_socket a stream buffer span)
                (λsent.
                  match sent {
                    Err _ ↦ host_pure a Bool False;
                    Ok (WriteProgress.Wrote count) ↦
                      match drop_bytes (transfer_count_nat count) bytes {
                        Nil ↦ host_pure a Bool True;
                        Cons first rest ↦
                          send_remaining
                            a
                            stream
                            buffer
                            (Cons UInt8 first rest)
                            (next_chunk_room room (transfer_count_int count))
                            more
                      }
                  })
          })
  }

fn next_chunk_room (room : Int) (sent : Int) : Int =
  let unwritten =
    sub_int room sent
  in
    match eq_int unwritten (0 : Int) {
      True ↦ (2048 : Int);
      False ↦ unwritten
    }

fn take_bytes (room : Int) (bytes : List UInt8) : List UInt8 =
  match bytes {
    Nil ↦ Nil UInt8;
    Cons first rest ↦
      match eq_int room (0 : Int) {
        True ↦ Nil UInt8;
        False ↦ Cons UInt8 first (take_bytes (sub_int room (1 : Int)) rest)
      }
  }

fn drop_bytes (count : Nat) (bytes : List UInt8) : List UInt8 =
  match count {
    Zero ↦ bytes;
    Suc rest ↦
      match bytes {
        Nil ↦ Nil UInt8;
        Cons _ later ↦ drop_bytes rest later
      }
  }

const forever : Deadline =
  Deadline.MkDeadline (MonotonicInstant.MkMonotonicInstant (9223372036854775807 : Int))

-- One shared host buffer; a read is frozen before any reply can thaw into it.
const window : BufferWindow = MkBufferWindow (0 : Int) (128 : Int)

const Body : Type = ResourceBodyResult Unit Unit

const Claim : Type = Resource ResourceKind.SignalClaim

const Set : Type = Resource ResourceKind.ReadinessSet

const Listener : Type = Resource ResourceKind.SocketListener

const Stream : Type = Resource ResourceKind.SocketStream
```

## 3. Using it

The application supplies a reader, handler, refusal reply and initial state.
`serve` is parametric in the authority index. It uses only authority-parametric
socket, buffer, readiness, signal and console operations and adds no authority.
The program's declaration fixes `a`: `kv_service` instantiates `AFull` (its
Unix listener requires `FS AFull`), and `file_service` instantiates `APartial`
with `Net Loopback`.

## 4. Laws & proofs

The pure framing laws are in [Connection](Connection.ken.md).
They do not equate effectful runs in the presence of transport failures.

## 5. Design notes

The reader owns framing; application handlers own reply policy.

## 6. References

[Stream-service lifecycle, §76](../../../../spec/50-stdlib/76-application-stream-service-lifecycle.md).

## 7. Trust & derivation

No new axioms or primitives.
