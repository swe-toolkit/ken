# Checksummed record log

A record log stores a sequence of octet payloads as one octet list, each
payload framed with its length and a CRC-32 checksum. `encode_log` writes
a whole log and `append_record` adds one record to the end. `recover`
reads a log back and returns the records of its longest valid prefix,
together with that prefix's length in octets, which is where a writer
resumes. Two checked laws say that a complete log recovers exactly, and
that a log whose last record was only partly written recovers as if that
record had never been started.

## Contents

1. [Motivation](#1-motivation)
2. [Definition](#2-definition)
3. [Using it](#3-using-it)
4. [Laws & proofs](#4-laws--proofs)
5. [Design notes](#5-design-notes)
6. [References](#6-references)
7. [Trust & derivation](#7-trust--derivation)

## 1. Motivation

A service that keeps its state in memory, such as `kv_service`, can
survive a restart by appending each change to a log and replaying the log
when it starts. The difficulty is the end of the log. A crash can stop a
write partway through a record, and a disk can return damaged octets. The
reader has to decide where the trustworthy part of the log ends, keep
everything before that point, and tell the writer where to continue.

This package fixes the format and the rule. Each record is a frame from
`Protocol.Encoding.Frame` whose body is the payload's four CRC-32 octets
from `Protocol.Encoding.Crc32`, followed by the payload itself. Recovery
reads frames from the start and stops at the first one that is cut off,
malformed, too short to hold a checksum, or carries a checksum that does
not match its payload. It returns the payloads read before that point and
the octet offset where the stop happened. A writer truncates the log to
that offset and appends from there.

The package is a pure codec over `List Octet`. It does not open files,
make writes durable or convert host bytes; those belong to the service
that stores the log.

## 2. Definition

The package builds on the frame and CRC-32 packages and on Varint's octet
type and its shared `octet_eq` comparison. It uses `list_eq` with
`octet_eq` to compare checksums, `list_append` and `length` for octet
lists, `reverse_onto` for the list of payloads, `add` for offsets, and the
transport lemmas in its proofs.

```ken
import Core.Logic.Compare (list_eq)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived (list_append)

import Data.Collections.List (length, reverse_onto)

import Data.Numeric.Nat.Arithmetic (add)

import Protocol.Encoding.Crc32 (Crc32, MkCrc32, crc32, crc32_octets)

import Protocol.Encoding.Frame
  (FrameResult,
    FrameValue,
    FrameIncomplete,
    FrameMalformed,
    frame,
    unframe,
    unframe_frame,
    frame_incomplete_prefix)

import Protocol.Encoding.Varint (Octet, encode, octet_eq, octets_eq_self)
```

### The record layout

`Recovered records valid` is the result of recovery: the payloads read,
in log order, and the octet length of the prefix they came from.

```ken
pub data Recovery : Type where {
  Recovered : (records : List (List Octet)) → (valid : Nat) → Recovery
}

export Recovered
```

`encode_record` stores one payload. The frame body is the four stored
octets of the payload's CRC-32, least significant first, followed by the
payload unchanged. The frame writes the length prefix, which counts the
checksum and the payload together. The checksum covers only the payload:
neither the length prefix nor the checksum octets feed it. An empty
payload is allowed and still has a four-octet body. `encode_log`
concatenates the encoded records in order, with no header, separator or
terminator, and the empty list encodes to the empty log. `append_record`
adds one encoded record after the given octets. It does not check or
truncate them.

```ken
pub fn encode_record (payload : List Octet) : List Octet =
  frame (list_append Octet (crc32_octets (crc32 payload)) payload)

pub fn encode_log (records : List (List Octet)) : List Octet =
  match records {
    Nil ↦ Nil Octet;
    Cons r rest ↦ list_append Octet (encode_record r) (encode_log rest)
  }

pub fn append_record (log : List Octet) (payload : List Octet) : List Octet =
  list_append Octet log (encode_record payload)
```

For the ASCII payload `123456789`, whose checksum is `0xCBF43926`, the
record is the octets `0D 26 39 F4 CB 31 32 33 34 35 36 37 38 39` in
hexadecimal: the length 13, the four checksum octets, then the nine
payload octets. An empty payload is stored as `04 00 00 00 00`.

### Recovering the valid prefix

`recover` reads the log from its first octet, in a loop. Each step of
`recover_onto` reads one record, puts the payload in front of those read
before it and adds the frame's length to the offset, so `valid` counts
every accepted record's length prefix, checksum and payload. The loop is
given one step for every octet of the log. Every record occupies at least
one octet, so the steps never run out before the octets do. When no record
can be read, or no step is left, `recovered_onto` puts the payloads into
the order of the log. What follows them is `stopped`: no records and no
octets.

Nothing waits for the rest of the log, so a step leaves its payload behind
and no more. The length is the second argument of `add`, which takes as
many steps as that argument says: the sum costs the length of one record
and not that of the log.

```ken
pub fn recover (log : List Octet) : Recovery =
  recover_onto (length Octet log) log (Nil (List Octet)) Zero

fn recover_onto
      (fuel : Nat) (input : List Octet) (latest_first : List (List Octet)) (valid : Nat)
    : Recovery =
  match fuel {
    Zero ↦ recovered_onto latest_first valid stopped;
    Suc k ↦
      match read_record input {
        Nothing ↦ recovered_onto latest_first valid stopped;
        Record payload size rest ↦
          recover_onto k rest (Cons (List Octet) payload latest_first) (add valid size)
      }
  }

fn recovered_onto
      (latest_first : List (List Octet)) (valid : Nat) (later : Recovery)
    : Recovery =
  match later {
    Recovered records more ↦
      Recovered (reverse_onto (List Octet) latest_first records) (add more valid)
  }

const stopped : Recovery = Recovered (Nil (List Octet)) Zero
```

`read_record` reads the record at the head of the input. Its answer is
`Nothing`, or a `Record` with the payload, the frame's length in octets and
the unread remainder. `read_frame` dispatches on what `unframe` found: an
incomplete or malformed frame is no record, and a complete frame's body goes
to `read_body` with the remainder and the length. `read_body` finds no
record if the body has fewer than four octets. Otherwise it splits off the
first four as the stored checksum and passes them, with the remaining
payload, to `check_record`.

```ken
data Read = Nothing | Record (List Octet) Nat (List Octet)

fn read_record (input : List Octet) : Read = read_frame (unframe input)

fn read_frame (read : FrameResult) : Read =
  match read {
    FrameValue body rest ↦ read_body rest (length Octet (frame body)) body;
    FrameIncomplete ↦ Nothing;
    FrameMalformed ↦ Nothing
  }

fn read_body (rest : List Octet) (size : Nat) (body : List Octet) : Read =
  match body {
    Nil ↦ Nothing;
    Cons c0 b1 ↦
      match b1 {
        Nil ↦ Nothing;
        Cons c1 b2 ↦
          match b2 {
            Nil ↦ Nothing;
            Cons c2 b3 ↦
              match b3 {
                Nil ↦ Nothing;
                Cons c3 payload ↦
                  check_record
                    (Cons Octet c0 (Cons Octet c1 (Cons Octet c2 (Cons Octet c3 (Nil Octet)))))
                    payload
                    rest
                    size
              }
          }
      }
  }
```

`check_record` compares the stored octets, in order and bit for bit,
with the stored form of the payload's CRC-32. On a match it answers the
record; on a mismatch there is none. A rejected record contributes nothing,
and nothing after it is read.

```ken
fn check_record
      (stored : List Octet) (payload : List Octet) (rest : List Octet) (size : Nat)
    : Read =
  match list_eq Octet octet_eq stored (crc32_octets (crc32 payload)) {
    True ↦ Record payload size rest;
    False ↦ Nothing
  }
```

### The laws

`recover_encode_log` says that a complete encoded log recovers exactly
the records it was written from, at the full length of the log. A
service replaying a cleanly closed log gets back every record and the end
offset.

```ken
pub theorem recover_encode_log
      (records : List (List Octet))
    : Equal Recovery
        (recover (encode_log records))
        (Recovered records (length Octet (encode_log records))) =
  J
    (λlog _.
      Equal Recovery (recover log) (Recovered records (length Octet (encode_log records))))
    (recover_prefix records (Nil Octet) Proved)
    (list_append::right_unit Octet (encode_log records))
```

`recover_torn_tail` covers a crash during an append. If the octets after
a complete log are a strict prefix `pre` of the next encoded record, so
that some nonempty suffix `Cons Octet o post` was never written, then
recovery returns the complete log's records and its end offset. The
prefix may be empty. The law is about a torn write and nothing else: it
says nothing about octets that were changed rather than cut off.

```ken
pub theorem recover_torn_tail
      (records : List (List Octet))
      (payload : List Octet)
      (pre : List Octet)
      (o : Octet)
      (post : List Octet)
    : Equal (List Octet) (list_append Octet pre (Cons Octet o post)) (encode_record payload)
      → Equal Recovery
        (recover (list_append Octet (encode_log records) pre))
        (Recovered records (length Octet (encode_log records))) =
  λcut.
    recover_prefix
      records
      pre
      (frame_incomplete_prefix
        (list_append Octet (crc32_octets (crc32 payload)) payload)
        pre
        o
        post
        cut)
```

### Proof steps

These private lemmas carry the two laws. A stored checksum always matches
itself by Varint's `octets_eq_self`: `list_eq` with `octet_eq` is
reflexive.

`recover_from` and `accept` are there for the laws alone. They write the
same recovery as a plain recursion, which an induction can follow: read a
record, recover the rest of the log, then put the payload in front of what
came back and add the frame's length to its offset. `recover` does not run
them; the third group shows that it gives the same answer.

```ken
fn recover_from (fuel : Nat) (input : List Octet) : Recovery =
  match fuel {
    Zero ↦ stopped;
    Suc k ↦
      match read_record input {
        Nothing ↦ stopped;
        Record payload size rest ↦ accept size payload (recover_from k rest)
      }
  }

fn accept (size : Nat) (payload : List Octet) (later : Recovery) : Recovery =
  match later {
    Recovered records valid ↦ Recovered (Cons (List Octet) payload records) (add valid size)
  }
```

The first group reads one record. `split_checksum` shows that
`read_body` splits a body `crc32_octets c ++ payload` into exactly those
two parts. It matches on a variable checksum `c`, because
`crc32_octets (crc32 payload)` cannot reduce while `crc32 payload` is
unknown. `checksum_matches` then shows that the comparison succeeds for
the payload's own checksum. `read_encoded` combines them with Frame's
`unframe_frame`: an encoded record followed by any octets reads as that
record, with those octets as the remainder. `go_on` is what `recover_from`
does with the answer, and `recover_encoded` is one step of recovery: it
accepts the payload and continues with the remainder. `stop_at` shows that
recovery stops, with any number of steps, when the next frame is
incomplete. `recover_records` is the induction over the record list: with
at least one step per record to spare, recovery over a complete log
followed by an incomplete frame returns the log's records at its length.

```ken
theorem split_checksum
      (c : Crc32) (payload : List Octet) (rest : List Octet) (size : Nat)
    : Equal Read
        (read_body rest size (list_append Octet (crc32_octets c) payload))
        (check_record (crc32_octets c) payload rest size) =
  match c {
    MkCrc32
    r0
    r1
    r2
    r3
    r4
    r5
    r6
    r7
    r8
    r9
    r10
    r11
    r12
    r13
    r14
    r15
    r16
    r17
    r18
    r19
    r20
    r21
    r22
    r23
    r24
    r25
    r26
    r27
    r28
    r29
    r30
    r31 ↦
      Refl
  }

theorem checksum_matches
      (payload : List Octet) (rest : List Octet) (size : Nat)
    : Equal Read
        (check_record (crc32_octets (crc32 payload)) payload rest size)
        (Record payload size rest) =
  let stored =
    crc32_octets (crc32 payload)
  in
    J
      (λb _.
        Equal
          Read
          (match b {
            True ↦ Record payload size rest;
            False ↦ Nothing
          })
          (Record payload size rest))
      Refl
      (sym Bool (list_eq Octet octet_eq stored stored) True (octets_eq_self stored))

theorem read_encoded
      (payload : List Octet) (tail : List Octet)
    : Equal Read
        (read_record (list_append Octet (encode_record payload) tail))
        (Record payload (length Octet (encode_record payload)) tail) =
  let
    body = list_append Octet (crc32_octets (crc32 payload)) payload;
    size = length Octet (encode_record payload)
  in
    trans
      Read
      (read_record (list_append Octet (encode_record payload) tail))
      (read_body tail size body)
      (Record payload size tail)
      (cong
        FrameResult
        Read
        (unframe (list_append Octet (frame body) tail))
        (FrameValue body tail)
        read_frame
        (unframe_frame body tail))
      (trans
        Read
        (read_body tail size body)
        (check_record (crc32_octets (crc32 payload)) payload tail size)
        (Record payload size tail)
        (split_checksum (crc32 payload) payload tail size)
        (checksum_matches payload tail size))

fn go_on (k : Nat) (read : Read) : Recovery =
  match read {
    Nothing ↦ stopped;
    Record payload size rest ↦ accept size payload (recover_from k rest)
  }

theorem recover_encoded
      (k : Nat) (payload : List Octet) (tail : List Octet)
    : Equal Recovery
        (recover_from (Suc k) (list_append Octet (encode_record payload) tail))
        (accept (length Octet (encode_record payload)) payload (recover_from k tail)) =
  cong
    Read
    Recovery
    (read_record (list_append Octet (encode_record payload) tail))
    (Record payload (length Octet (encode_record payload)) tail)
    (go_on k)
    (read_encoded payload tail)

theorem stop_at
      (t : List Octet) (incomplete : Equal FrameResult (unframe t) FrameIncomplete) (fuel : Nat)
    : Equal Recovery (recover_from fuel t) stopped =
  match fuel {
    Zero ↦ Refl;
    Suc k ↦
      cong
        FrameResult
        Recovery
        (unframe t)
        FrameIncomplete
        (λf. go_on k (read_frame f))
        incomplete
  }

theorem recover_records
      (spare : Nat)
      (t : List Octet)
      (incomplete : Equal FrameResult (unframe t) FrameIncomplete)
      (records : List (List Octet))
    : Equal Recovery
        (recover_from
          (add spare (length (List Octet) records))
          (list_append Octet (encode_log records) t))
        (Recovered records (length Octet (encode_log records))) =
  match records {
    Nil ↦ stop_at t incomplete spare;
    Cons r rest ↦
      let
        first = encode_record r;
        later = encode_log rest;
        k = add spare (length (List Octet) rest);
        size = length Octet first
      in
        trans
          Recovery
          (recover_from (Suc k) (list_append Octet (list_append Octet first later) t))
          (accept size r (recover_from k (list_append Octet later t)))
          (Recovered (Cons (List Octet) r rest) (length Octet (list_append Octet first later)))
          (trans
            Recovery
            (recover_from (Suc k) (list_append Octet (list_append Octet first later) t))
            (recover_from (Suc k) (list_append Octet first (list_append Octet later t)))
            (accept size r (recover_from k (list_append Octet later t)))
            (cong
              (List Octet)
              Recovery
              (list_append Octet (list_append Octet first later) t)
              (list_append Octet first (list_append Octet later t))
              (recover_from (Suc k))
              (list_append::assoc Octet first later t))
            (recover_encoded k r (list_append Octet later t)))
          (trans
            Recovery
            (accept size r (recover_from k (list_append Octet later t)))
            (Recovered (Cons (List Octet) r rest) (add (length Octet later) size))
            (Recovered
              (Cons (List Octet) r rest)
              (length Octet (list_append Octet first later)))
            (cong
              Recovery
              Recovery
              (recover_from k (list_append Octet later t))
              (Recovered rest (length Octet later))
              (accept size r)
              (recover_records spare t incomplete rest))
            (cong
              Nat
              Recovery
              (add (length Octet later) size)
              (length Octet (list_append Octet first later))
              (λvalid. Recovered (Cons (List Octet) r rest) valid)
              (trans
                Nat
                (add (length Octet later) size)
                (add size (length Octet later))
                (length Octet (list_append Octet first later))
                (add::comm (length Octet later) size)
                (sym
                  Nat
                  (length Octet (list_append Octet first later))
                  (add size (length Octet later))
                  (list_append::length Octet first later)))))
  }
```

The second group supplies the steps. `recover` takes one step per octet,
and `recover_records` needs the step count written as some spare amount
plus one per record. `record_length` shows that an encoded record is at
least one octet long, and `log_fuel` writes the length of a log followed by
any octets in that form.

```ken
theorem checksum_length
      (c : Crc32) (payload : List Octet)
    : Equal Nat
        (length Octet (list_append Octet (crc32_octets c) payload))
        (Suc (Suc (Suc (Suc (length Octet payload))))) =
  match c {
    MkCrc32
    r0
    r1
    r2
    r3
    r4
    r5
    r6
    r7
    r8
    r9
    r10
    r11
    r12
    r13
    r14
    r15
    r16
    r17
    r18
    r19
    r20
    r21
    r22
    r23
    r24
    r25
    r26
    r27
    r28
    r29
    r30
    r31 ↦
      Refl
  }

fn record_spare (payload : List Octet) : Nat =
  add
    (length
      Octet
      (encode (length Octet (list_append Octet (crc32_octets (crc32 payload)) payload))))
    (Suc (Suc (Suc (length Octet payload))))

theorem record_length
      (payload : List Octet)
    : Equal Nat (length Octet (encode_record payload)) (Suc (record_spare payload)) =
  let
    body = list_append Octet (crc32_octets (crc32 payload)) payload;
    prefix = length Octet (encode (length Octet body))
  in
    trans
      Nat
      (length Octet (encode_record payload))
      (add prefix (length Octet body))
      (Suc (record_spare payload))
      (list_append::length Octet (encode (length Octet body)) body)
      (cong
        Nat
        Nat
        (length Octet body)
        (Suc (Suc (Suc (Suc (length Octet payload)))))
        (λn. add prefix n)
        (checksum_length (crc32 payload) payload))

fn log_spare (records : List (List Octet)) (t : List Octet) : Nat =
  match records {
    Nil ↦ length Octet t;
    Cons r rest ↦ add (record_spare r) (log_spare rest t)
  }

theorem fuel_step
      (m : Nat) (s : Nat) (n : Nat)
    : Equal Nat (add (Suc m) (add s n)) (add (add m s) (Suc n)) =
  trans
    Nat
    (add (Suc m) (add s n))
    (add (add (Suc m) s) n)
    (add (add m s) (Suc n))
    (add::assoc (Suc m) s n)
    (trans
      Nat
      (add (add (Suc m) s) n)
      (add (Suc (add m s)) n)
      (add (add m s) (Suc n))
      (cong Nat Nat (add (Suc m) s) (Suc (add m s)) (λx. add x n) (add::suc_l m s))
      (add::suc_l (add m s) n))

theorem log_fuel
      (t : List Octet) (records : List (List Octet))
    : Equal Nat
        (length Octet (list_append Octet (encode_log records) t))
        (add (log_spare records t) (length (List Octet) records)) =
  match records {
    Nil ↦ Refl;
    Cons r rest ↦
      let
        first = encode_record r;
        later = encode_log rest;
        m = record_spare r;
        s = log_spare rest t;
        n = length (List Octet) rest;
        size = length Octet first;
        tail_length = length Octet (list_append Octet later t)
      in
        trans
          Nat
          (length Octet (list_append Octet (list_append Octet first later) t))
          (add size tail_length)
          (add (add m s) (Suc n))
          (trans
            Nat
            (length Octet (list_append Octet (list_append Octet first later) t))
            (length Octet (list_append Octet first (list_append Octet later t)))
            (add size tail_length)
            (cong
              (List Octet)
              Nat
              (list_append Octet (list_append Octet first later) t)
              (list_append Octet first (list_append Octet later t))
              (length Octet)
              (list_append::assoc Octet first later t))
            (list_append::length Octet first (list_append Octet later t)))
          (trans
            Nat
            (add size tail_length)
            (add (Suc m) (add s n))
            (add (add m s) (Suc n))
            (trans
              Nat
              (add size tail_length)
              (add size (add s n))
              (add (Suc m) (add s n))
              (cong Nat Nat tail_length (add s n) (λx. add size x) (log_fuel t rest))
              (cong Nat Nat size (Suc m) (λx. add x (add s n)) (record_length r)))
            (fuel_step m s n))
  }
```

The third group ties the loop to `recover_from`. `recover_onto_agrees`
says it for a loop that has already read some records: it answers those
records and, after them, what `recover_from` finds in the rest.
`go_onto` is what the loop does with the answer of `read_record`, and
`accept_onto` is the step: it makes no difference whether a payload joins
the records before it or the ones after it. At the start there is nothing
before, which gives `recover_agrees`. `recover_prefix` then puts the
pieces together: recovery over a complete log followed by an incomplete
frame returns the complete log's records and length.

```ken
fn go_onto (k : Nat) (read : Read) (latest_first : List (List Octet)) (valid : Nat) : Recovery =
  match read {
    Nothing ↦ recovered_onto latest_first valid stopped;
    Record payload size rest ↦
      recover_onto k rest (Cons (List Octet) payload latest_first) (add valid size)
  }

theorem accept_onto
      (size : Nat)
      (payload : List Octet)
      (latest_first : List (List Octet))
      (valid : Nat)
      (later : Recovery)
    : Equal Recovery
        (recovered_onto (Cons (List Octet) payload latest_first) (add valid size) later)
        (recovered_onto latest_first valid (accept size payload later)) =
  match later {
    Recovered records more ↦
      cong
        Nat
        Recovery
        (add more (add valid size))
        (add (add more size) valid)
        (Recovered (reverse_onto (List Octet) latest_first (Cons (List Octet) payload records)))
        (trans
          Nat
          (add more (add valid size))
          (add more (add size valid))
          (add (add more size) valid)
          (cong Nat Nat (add valid size) (add size valid) (add more) (add::comm valid size))
          (add::assoc more size valid))
  }

theorem go_onto_agrees
      (k : Nat)
      (rest_agrees : (input : List Octet)
        → (latest_first : List (List Octet))
        → (valid : Nat)
        → Equal
        Recovery
        (recover_onto k input latest_first valid)
        (recovered_onto latest_first valid (recover_from k input)))
      (latest_first : List (List Octet))
      (valid : Nat)
      (read : Read)
    : Equal Recovery
        (go_onto k read latest_first valid)
        (recovered_onto latest_first valid (go_on k read)) =
  match read {
    Nothing ↦ Refl;
    Record payload size rest ↦
      trans
        Recovery
        (recover_onto k rest (Cons (List Octet) payload latest_first) (add valid size))
        (recovered_onto
          (Cons (List Octet) payload latest_first)
          (add valid size)
          (recover_from k rest))
        (recovered_onto latest_first valid (accept size payload (recover_from k rest)))
        (rest_agrees rest (Cons (List Octet) payload latest_first) (add valid size))
        (accept_onto size payload latest_first valid (recover_from k rest))
  }

theorem recover_onto_agrees
      (fuel : Nat)
    : (input : List Octet)
      → (latest_first : List (List Octet))
      → (valid : Nat)
      → Equal Recovery
        (recover_onto fuel input latest_first valid)
        (recovered_onto latest_first valid (recover_from fuel input)) =
  match fuel {
    Zero ↦ λinput latest_first valid. Refl;
    Suc k ↦
      λinput latest_first valid.
        go_onto_agrees k (recover_onto_agrees k) latest_first valid (read_record input)
  }

theorem nothing_before
      (later : Recovery)
    : Equal Recovery (recovered_onto (Nil (List Octet)) Zero later) later =
  match later {
    Recovered records valid ↦ Refl
  }

theorem recover_agrees
      (log : List Octet)
    : Equal Recovery (recover log) (recover_from (length Octet log) log) =
  trans
    Recovery
    (recover log)
    (recovered_onto (Nil (List Octet)) Zero (recover_from (length Octet log) log))
    (recover_from (length Octet log) log)
    (recover_onto_agrees (length Octet log) log (Nil (List Octet)) Zero)
    (nothing_before (recover_from (length Octet log) log))

theorem recover_prefix
      (records : List (List Octet)) (t : List Octet)
    : Equal FrameResult (unframe t) FrameIncomplete
      → Equal Recovery
        (recover (list_append Octet (encode_log records) t))
        (Recovered records (length Octet (encode_log records))) =
  λincomplete.
    let
      log = list_append Octet (encode_log records) t;
      fuel = add (log_spare records t) (length (List Octet) records)
    in
      trans
        Recovery
        (recover log)
        (recover_from fuel log)
        (Recovered records (length Octet (encode_log records)))
        (trans
          Recovery
          (recover log)
          (recover_from (length Octet log) log)
          (recover_from fuel log)
          (recover_agrees log)
          (cong
            Nat
            Recovery
            (length Octet log)
            fuel
            (λn. recover_from n log)
            (log_fuel t records)))
        (recover_records (log_spare records t) t incomplete records)
```

## 3. Using it

A writer that resumes an existing log first recovers it, truncates it to
`valid` octets, and only then appends. Truncation matters: appending
after a torn tail would bury a partial record in the middle of the log,
where recovery would normally stop and lose every record written after
it.

The two laws combine into the statement a service relies on after a
crash in the middle of an append: the damaged log recovers exactly as the
log did before the append began.

```ken example
import Core.Logic.Transport (sym, trans)

import Data.Collections.Derived (list_append)

import Data.Collections.List (length)

import Protocol.Encoding.RecordLog
  (Recovery,
    Recovered,
    encode_record,
    encode_log,
    recover,
    recover_encode_log,
    recover_torn_tail)

import Protocol.Encoding.Varint (Octet)

theorem crash_mid_append
      (records : List (List Octet))
      (payload : List Octet)
      (pre : List Octet)
      (o : Octet)
      (post : List Octet)
    : Equal (List Octet) (list_append Octet pre (Cons Octet o post)) (encode_record payload)
      → Equal Recovery
        (recover (list_append Octet (encode_log records) pre))
        (recover (encode_log records)) =
  λcut.
    trans
      Recovery
      (recover (list_append Octet (encode_log records) pre))
      (Recovered records (length Octet (encode_log records)))
      (recover (encode_log records))
      (recover_torn_tail records payload pre o post cut)
      (sym
        Recovery
        (recover (encode_log records))
        (Recovered records (length Octet (encode_log records)))
        (recover_encode_log records))
```

`recover` checks every checksum it reads, but neither law depends on
that: both would hold for a reader that skipped the comparison. What the
checksum buys is shown by an example instead. Changing one payload bit in
the second of three records makes recovery stop after the first record,
even though a complete third record follows; the
[seed](../../../../conformance/stdlib/protocol-encoding/seed-record-log.md)
states that case with exact octets.

## 4. Laws & proofs

`recover_records` is proved by induction on the record list, for a fixed
spare step count and a fixed tail `t` whose first frame is incomplete.
With no records the log is `t` itself, and `stop_at` shows that recovery
stops at once. For `Cons r rest` the step count is one more than for
`rest`, because `add` recurses on its second argument. The input is
regrouped with `list_append::assoc` so that the encoded record comes
first; `recover_encoded` reads it and leaves recovery of the rest, where the
induction hypothesis applies; and `list_append::length`, with `add::comm`
for the order of the sum, turns the two offsets into the length of the
encoded log.

`read_encoded` follows the reader's own steps. `unframe_frame` gives the
frame's body and the remainder, `split_checksum` splits the body, and
`checksum_matches` takes the accepting branch. The last of these rewrites
the comparison's result to `True` with `J`, using Varint's
`octets_eq_self`, which holds for any octet list.

`recover_onto_agrees` is proved by induction on the step count, for all
records read before and every offset. When a record is read, the induction
hypothesis speaks about the loop that counts this payload among the records
read before, and `accept_onto` moves it to the ones after. The payloads
agree by computation, because `reverse_onto` hands them over one at a time,
and the two sums by `add::comm` and `add::assoc`.

`recover_prefix` replaces `recover` by `recover_from` with
`recover_agrees`, and meets the step count, one per octet, with the form
`recover_records` needs. `log_fuel` proves by induction that the
length of an encoded log followed by `t` is `log_spare` plus the number
of records. Each step uses `record_length`, which shows that an encoded
record's length is a successor: its body holds four checksum octets
before the payload. `fuel_step` rearranges the sum with the associativity
and successor laws for `add`.

`recover_torn_tail` applies Frame's `frame_incomplete_prefix` to the
cut, which shows that the written prefix of the next record is an
incomplete frame, and then `recover_prefix`. `recover_encode_log` is
`recover_prefix` with the empty tail, which is incomplete by computation,
carried along `list_append::right_unit` with `J` to drop the empty tail
from the statement.

## 5. Design notes

The checksum covers the payload only, and the frame alone owns the
length. Frame's length prefix is not duplicated or checked a second time.
A damaged length can make a frame malformed or incomplete, or it can move
the apparent end of the body. A misplaced end either leaves a body too
short for a checksum or, almost always, a checksum that no longer
matches. A match makes accidental damage unlikely but does not rule it
out, and it says nothing about who wrote the record.

Recovery stops at the first bad record and does not look further. A
log is written in order, so nothing after a damaged or torn record can be
trusted to be what the writer intended, and searching for a later frame
would accept octets that only happen to parse.

`valid` adds the length of each accepted frame as `unframe` read it. For
an accepted record that frame is exactly `encode_record` of its payload,
so `valid` matches the offsets in the laws; computing it from the frame
avoids a second CRC-32 of each payload.

`recover` takes one step per octet of the log. That count is
generous, because every record is at least five octets long, but it is
the bound that needs no reasoning about the format to see that recovery
always ends. The fuel lemmas in [Proof steps](#proof-steps) are the cost
of that choice.

`recover` could be the recursion that the laws speak about. Each of its
steps would then wait for the recovery of everything after it, and keep the
rest of the log until that is done. The memory for a log would grow with
all those rests; the loop needs that of the payloads.

Reading one record and going on to the next are separate functions, joined
by the plain value `Read`. The reader could instead take a function for the
rest of the log and call it when a record is good, but then each step would
make a function that holds all the steps that are left.

The octet comparison is Varint's `octet_eq`, and the checksum comparison
is `list_eq` with it, whose reflexivity law `octets_eq_self` Varint also
provides. Varint owns `Octet`, so the comparison and its laws live beside
it and every protocol package that compares octets shares the one
definition.

## 6. References

- **Ken specification** —
  [Protocol encoding: checksummed record log](../../../../spec/50-stdlib/73-protocol-encoding.md)
  — §4: the layout, prefix recovery and the two laws.
- **Frame provider** —
  [Length-prefixed frames](Frame.ken.md)
  — `frame`, `unframe`, `unframe_frame` and `frame_incomplete_prefix`.
- **Checksum provider** —
  [CRC-32 checksums](Crc32.ken.md)
  — `crc32` and `crc32_octets`.
- **Octet provider** —
  [Unsigned varints](Varint.ken.md)
  — `Octet`, `encode`, `octet_eq` and `octets_eq_self`.
- **Comparison provider** —
  [Structural comparison](../../Core/Logic/Compare.ken.md)
  — `list_eq`.
- **Collections providers** —
  [Derived collections](../../Data/Collections/Derived.ken.md)
  and [List length](../../Data/Collections/List.ken.md)
  — `list_append` with its `assoc`, `length` and `right_unit` laws,
  `length`, and `reverse_onto`.
- **Arithmetic provider** —
  [Nat arithmetic](../../Data/Numeric/Nat/Arithmetic.ken.md)
  — `add` with its `assoc`, `comm` and `suc_l` laws.
- **Transport provider** —
  [Transport](../../Core/Logic/Transport.ken.md)
  — `cong`, `sym` and `trans`.

## 7. Trust & derivation

1. **Public API.** `Recovery` with `Recovered`; the operations
   `encode_record`, `encode_log`, `append_record` and `recover`; and two
   checked laws, `recover_encode_log` and `recover_torn_tail`. The reader
   steps and every proof step are private.
2. **Source map.**

   | Reader task | Section |
   |---|---|
   | Read the stored layout | [The record layout](#the-record-layout) |
   | Follow how recovery reads and stops | [Recovering the valid prefix](#recovering-the-valid-prefix) |
   | Resume a log after a crash | [§3](#3-using-it) |
   | Read the two laws | [The laws](#the-laws) |
   | Follow the proofs | [Proof steps](#proof-steps), [§4](#4-laws--proofs) |
   | See why the checksum covers only the payload | [§5](#5-design-notes) |
   | Check trust and validation | [§7](#7-trust--derivation), items 4 and 5 |

3. **Derivation.** `List`, `Nat`, `Bool` and Varint's `Octet` are
   existing carriers. The layout is Frame's `frame` around Crc32's stored
   checksum. Recovery is recursion on a step count over Frame's
   `unframe`, with the comparison built from `list_eq` and Varint's
   `octet_eq`. The proofs use `Refl`, `Proved`, `J`, `cong`, `sym`,
   `trans`, the `list_append` and `add` laws, and Frame's
   `unframe_frame` and `frame_incomplete_prefix`.
4. **Trusted-base delta.** Zero: both laws have checked proof bodies,
   and the package adds no `Axiom`, postulate, primitive or foreign
   operation. Inherited trust from the prelude and the providers stays
   distinct from local trust.
5. **Validation.** The
   [record-log seed](../../../../conformance/stdlib/protocol-encoding/seed-record-log.md)
   states seven cases: a three-record round trip with its exact octets,
   every strict cut of the last record, one changed payload bit in the
   second record, the empty log, an append that does not validate, and
   stops at a malformed frame and at a body too short for a checksum. The
   `cat_protocol_encoding_record_log` package test compares exact trusted
   identity sets across the package load, checks that both laws are owned
   checked bodies reaching no axiom, postulate or primitive, applies both
   laws to open clients, and evaluates every seed case in the interpreter,
   checking both the records and the offset. The changed-bit case is what
   pins the checksum comparison, which the laws leave open. The package
   test is not an official conformance run or CI.
