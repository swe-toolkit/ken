# System.IO

`System.IO` exposes explicitly positioned, single-transfer buffer I/O.
`readAt` and `writeAt` never maintain a hidden file cursor. `readAt` returns
`ReadProgress.ReadEof` or a positive `ReadProgress.ReadSome`; `writeAt`
returns a positive `WriteProgress.Wrote`, while a zero host write is the
distinct `NoProgress` error. `spanBytes` (`freeze`)
copies only the validated current span.

`writeAll` recurses over its initial `BufferSpan` budget. The checked prelude
equations for entry, stop, request, first-error, done, and continue name the
loop and private response step. The write-all and resource-law tests verify
them as implementation equations, but a Strict client cannot state them:
their helper vocabulary is private. The private step cannot mint a public
`BufferSpan`. `write_all_advance_start_prop` states the public offset claim;
`write_all_advance_start` proves it, and
`write_all_exact_prefix_prop::exact_prefix` proves the prefix claim. Both
hold by computation today; cite the named laws rather than relying on that
reduction. This package proves the response arithmetic needed for each
`Wrote`. Errors need no count premise; every successful response supplies
`write_all_count_fits` for the span named by that request.

| Clause | Client-usable loop law | Response arithmetic |
|---|---|---|
| Termination at most initial budget | Internal loop equation | `write_all_strict_decrease` |
| Exact prefix | `write_all_advance_start`, `write_all_exact_prefix_prop::exact_prefix` | `write_all_count_fits` |
| Success completeness | Internal loop equation | `write_all_fuel_sufficient`, `write_all_complete_after_wrote`, `write_all_zero_budget` |
| First error unchanged | Internal loop equation | No response premise |
| All successful writes finish | Internal loop equation | `write_all_fuel_sufficient`, `write_all_complete_after_wrote` |

The old observer-only helpers below remain checked utilities, but their
claims do not establish the loop's behavior. No law adds an axiom or trusted
entry. Exactly-once settlement and liveness remain delegated runtime
properties.

```ken
import Capability.Process.Exit (host_bind, host_pure)

import Capability.System.Buffer
  (BufferHandle,
    MkBufferWindow,
    buffer_span_budget,
    transfer_count_int,
    transfer_count_nat,
    transfer_count_nat_succ,
    transfer_count_predecessor,
    transfer_count_remaining)

export write_all_exact_prefix_prop,
  write_all_advance_start_prop,
  write_all_advance_start,
  readAt,
  readDirectoryBatch,
  writeAt,
  setLength,
  sync,
  writeAll,
  spanBytes,
  ReadRangeComplete,
  ReadRangeEof,
  ReadRangeShort,
  ReadRangeFailed,
  ReadRangeStepFailed

import Core.Logic.Transport (cong, sym, trans)

import Data.Numeric.Nat.Arithmetic (add)

pub fn write_all_count_fits (span : BufferSpan) (count : TransferCount) : Prop =
  Equal
    Nat
    (add (transfer_count_nat count) (transfer_count_remaining count))
    (buffer_span_budget span)

pub theorem write_all_strict_decrease
      (span : BufferSpan) (count : TransferCount) (fits : write_all_count_fits span count)
    : Equal Nat
        (add (Suc (transfer_count_remaining count)) (transfer_count_predecessor count))
        (buffer_span_budget span) =
  trans
    Nat
    (add (Suc (transfer_count_remaining count)) (transfer_count_predecessor count))
    (add (transfer_count_nat count) (transfer_count_remaining count))
    (buffer_span_budget span)
    (trans
      Nat
      (add (Suc (transfer_count_remaining count)) (transfer_count_predecessor count))
      (add (Suc (transfer_count_predecessor count)) (transfer_count_remaining count))
      (add (transfer_count_nat count) (transfer_count_remaining count))
      (write_all_successor_sum
        (transfer_count_predecessor count)
        (transfer_count_remaining count))
      (cong
        Nat
        Nat
        (Suc (transfer_count_predecessor count))
        (transfer_count_nat count)
        (λn. add n (transfer_count_remaining count))
        (sym
          Nat
          (transfer_count_nat count)
          (Suc (transfer_count_predecessor count))
          (transfer_count_nat_succ count))))
    fits

pub theorem write_all_fuel_sufficient
      (span : BufferSpan)
      (count : TransferCount)
      (rest : Nat)
      (slack : Nat)
      (fits : write_all_count_fits span count)
      (fuel : Equal Nat (add (buffer_span_budget span) slack) (Suc rest))
    : Equal Nat
        (add (transfer_count_remaining count) (add slack (transfer_count_predecessor count)))
        rest =
  let
    remaining = transfer_count_remaining count;
    predecessor = transfer_count_predecessor count;
    budget = buffer_span_budget span;
    step_budget : Equal Nat (add (Suc remaining) predecessor) budget =
      write_all_strict_decrease span count fits;
    total_fuel : Equal Nat (add (add (Suc remaining) predecessor) slack) (Suc rest) =
      trans
        Nat
        (add (add (Suc remaining) predecessor) slack)
        (add budget slack)
        (Suc rest)
        (cong
          Nat
          Nat
          (add (Suc remaining) predecessor)
          budget
          (λavailable. add available slack)
          step_budget)
        fuel;
    next_fuel : Equal Nat (Suc (add remaining (add slack predecessor))) (Suc rest) =
      trans
        Nat
        (Suc (add remaining (add slack predecessor)))
        (add (add (Suc remaining) predecessor) slack)
        (Suc rest)
        (sym
          Nat
          (add (add (Suc remaining) predecessor) slack)
          (Suc (add remaining (add slack predecessor)))
          (write_all_fuel_shape remaining predecessor slack))
        total_fuel
  in
    write_all_suc_cancel (add remaining (add slack predecessor)) rest next_fuel

pub theorem write_all_complete_after_wrote
      (span : BufferSpan)
      (count : TransferCount)
      (fits : write_all_count_fits span count)
      (done : Equal Nat (transfer_count_remaining count) Zero)
    : Equal Nat (transfer_count_nat count) (buffer_span_budget span) =
  trans
    Nat
    (transfer_count_nat count)
    (add (transfer_count_nat count) (transfer_count_remaining count))
    (buffer_span_budget span)
    (J
      (λremaining _.
        Equal Nat (transfer_count_nat count) (add (transfer_count_nat count) remaining))
      Refl
      (sym Nat (transfer_count_remaining count) Zero done))
    fits

pub theorem write_all_zero_budget
      (budget : Nat)
    : (slack : Nat) → Equal Nat (add budget slack) Zero → Equal Nat budget Zero =
  λslack.
    match slack {
      Zero ↦ λzero. zero;
      Suc more ↦ λzero. absurd zero
    }

theorem write_all_terminates (fuel : Nat) : Equal Nat (write_all_call_bound fuel) fuel =
  proof termination for write_all_call_bound fuel

theorem write_all_preserves_exact_prefix
      (span : BufferSpan) (count : TransferCount)
    : write_all_exact_prefix_prop span count =
  proof exact_prefix for write_all_exact_prefix_prop span count

theorem write_all_success_is_complete : Equal Bool (write_all_complete Zero) True =
  proof success_complete for write_all_complete

theorem write_all_preserves_first_error
      (error : ResourceError)
    : Equal
        (Result ResourceError Unit)
        (write_all_first_error error)
        (Err ResourceError Unit error) =
  proof first_error for write_all_first_error error

theorem write_all_all_success_holds
      (fuel : Nat)
    : Equal Bool (write_all_all_success fuel) True =
  proof all_success for write_all_all_success fuel

theorem write_all_fuel_shape
      (remaining : Nat) (predecessor : Nat) (slack : Nat)
    : Equal Nat
        (add (add (Suc remaining) predecessor) slack)
        (Suc (add remaining (add slack predecessor))) =
  trans
    Nat
    (add (add (Suc remaining) predecessor) slack)
    (add (Suc remaining) (add predecessor slack))
    (Suc (add remaining (add slack predecessor)))
    (sym
      Nat
      (add (Suc remaining) (add predecessor slack))
      (add (add (Suc remaining) predecessor) slack)
      ((proof assoc for add) (Suc remaining) predecessor slack))
    (trans
      Nat
      (add (Suc remaining) (add predecessor slack))
      (Suc (add remaining (add predecessor slack)))
      (Suc (add remaining (add slack predecessor)))
      ((proof suc_l for add) remaining (add predecessor slack))
      (cong
        Nat
        Nat
        (add predecessor slack)
        (add slack predecessor)
        (λother. Suc (add remaining other))
        ((proof comm for add) predecessor slack)))

theorem write_all_successor_sum
      (predecessor : Nat) (remaining : Nat)
    : Equal Nat (add (Suc remaining) predecessor) (add (Suc predecessor) remaining) =
  trans
    Nat
    (add (Suc remaining) predecessor)
    (Suc (add remaining predecessor))
    (add (Suc predecessor) remaining)
    ((proof suc_l for add) remaining predecessor)
    (trans
      Nat
      (Suc (add remaining predecessor))
      (Suc (add predecessor remaining))
      (add (Suc predecessor) remaining)
      (cong
        Nat
        Nat
        (add remaining predecessor)
        (add predecessor remaining)
        Suc
        ((proof comm for add) remaining predecessor))
      (sym
        Nat
        (add (Suc predecessor) remaining)
        (Suc (add predecessor remaining))
        ((proof suc_l for add) predecessor remaining)))

theorem write_all_suc_cancel
      (left : Nat) (right : Nat) (same_successor : Equal Nat (Suc left) (Suc right))
    : Equal Nat left right =
  cong Nat Nat (Suc left) (Suc right) write_all_nat_predecessor same_successor

fn write_all_nat_predecessor (n : Nat) : Nat =
  match n {
    Zero ↦ Zero;
    Suc earlier ↦ earlier
  }

fn write_all_call_bound (fuel : Nat) : Nat =
  match fuel {
    Zero ↦ Zero;
    Suc rest ↦ Suc (write_all_call_bound rest)
  }

proof termination for write_all_call_bound
      (fuel : Nat)
    : Equal Nat (write_all_call_bound fuel) fuel =
  match fuel {
    Zero ↦ Proved;
    Suc rest ↦
      cong
        Nat
        Nat
        (write_all_call_bound rest)
        rest
        Suc
        ((proof termination for write_all_call_bound) rest)
  }

fn write_all_complete (remaining : Nat) : Bool =
  match remaining {
    Zero ↦ True;
    Suc rest ↦ False
  }

proof success_complete for write_all_complete : Equal Bool (write_all_complete Zero) True =
  Proved

fn write_all_first_error (error : ResourceError) : Result ResourceError Unit =
  Err ResourceError Unit error

proof first_error for write_all_first_error
      (error : ResourceError)
    : Equal
        (Result ResourceError Unit)
        (write_all_first_error error)
        (Err ResourceError Unit error) =
  Refl

fn write_all_all_success (fuel : Nat) : Bool =
  match fuel {
    Zero ↦ True;
    Suc rest ↦ write_all_all_success rest
  }

proof all_success for write_all_all_success
      (fuel : Nat)
    : Equal Bool (write_all_all_success fuel) True =
  match fuel {
    Zero ↦ Proved;
    Suc rest ↦ (proof all_success for write_all_all_success) rest
  }
```

## Reading a range

`readRange` reads `length` octets starting at `offset` through one buffer
and hands each chunk to `step`, with the chunk's file offset and the state so
far. Every request uses window start 0 and asks for what is left of the
range, so `step` must consume its span before it returns: the next read
overwrites it. A client that only accumulates folds the frozen bytes; a
client that copies writes the chunk at the offset it receives.

The loop ends in one of three results. `ReadRangeComplete` means the offset
reached `offset + length`. `ReadRangeEof reached acc` means the host reported
end of file first; that is a result, not an error, because the host reported
no error. `ReadRangeShort reached acc` means the loop's bound ran out before
the end. A host failure is `ReadRangeFailed`, and a failure the step returns
is `ReadRangeStepFailed`; neither is retried. A negative length reaches
`readAt` as a request with invalid bounds and fails closed there.

The bound is the first response's `transfer_count_remaining`, a `Nat` the
host already delivers: what the first request asked for minus what it
transferred. When the range fits in the buffer, each later request asks for
exactly the previous remainder, so the remainders strictly decrease and each
later read consumes one `Suc`. `read_range_fuel_sufficient` is that
arithmetic for one response. `ReadRangeShort` is therefore reachable only
when `length` exceeds the buffer's capacity, so that the first request is
clamped and its remainder no longer covers the range, or when a response
breaks the count premise. A client whose range can exceed its buffer must
size the buffer to the range or treat `ReadRangeShort` as a failure.
`read_range_zero_length` states that a zero length returns
`ReadRangeComplete initial` at once, without visiting the host. The kernel
leaves `eq_int` unreduced, so the law takes `eq_int length 0 = True` as its
premise rather than computing it from a literal.

```ken
pub data ReadRangeEnd (state : Type) : Type where {
  ReadRangeComplete : state → ReadRangeEnd state;
  ReadRangeEof : Int → state → ReadRangeEnd state;
  ReadRangeShort : Int → state → ReadRangeEnd state
}

pub data ReadRangeError (failure : Type) : Type where {
  ReadRangeFailed : ResourceError → ReadRangeError failure;
  ReadRangeStepFailed : failure → ReadRangeError failure
}

pub proc readRange
      (a : Auth)
      (failure : Type)
      (state : Type)
      (file : Resource ResourceKind.FsHandle)
      (buffer : BufferHandle)
      (offset : Int)
      (length : Int)
      (initial : state)
      (step : Int → state → BufferSpan → HostIO a (Result failure state))
    : HostIO a (Result (ReadRangeError failure) (ReadRangeEnd state))
    visits [FS] =
  match eq_int length (0 : Int) {
    True ↦
      host_pure
        a
        (Result (ReadRangeError failure) (ReadRangeEnd state))
        (Ok (ReadRangeError failure) (ReadRangeEnd state) (ReadRangeComplete state initial));
    False ↦
      read_range_chunk
        a
        failure
        state
        file
        buffer
        step
        offset
        (add_int offset length)
        initial
        (λreached updated count.
          read_range_fuel
            a
            failure
            state
            file
            buffer
            step
            (add_int offset length)
            reached
            updated
            (transfer_count_remaining count))
  }

proc read_range_fuel
      (a : Auth)
      (failure : Type)
      (state : Type)
      (file : Resource ResourceKind.FsHandle)
      (buffer : BufferHandle)
      (step : Int → state → BufferSpan → HostIO a (Result failure state))
      (end : Int)
      (offset : Int)
      (acc : state)
      (fuel : Nat)
    : HostIO a (Result (ReadRangeError failure) (ReadRangeEnd state))
    visits [FS] =
  match eq_int offset end {
    True ↦
      host_pure
        a
        (Result (ReadRangeError failure) (ReadRangeEnd state))
        (Ok (ReadRangeError failure) (ReadRangeEnd state) (ReadRangeComplete state acc));
    False ↦
      match fuel {
        Zero ↦
          host_pure
            a
            (Result (ReadRangeError failure) (ReadRangeEnd state))
            (Ok
              (ReadRangeError failure)
              (ReadRangeEnd state)
              (ReadRangeShort state offset acc));
        Suc rest ↦
          read_range_chunk
            a
            failure
            state
            file
            buffer
            step
            offset
            end
            acc
            (λreached updated count.
              read_range_fuel a failure state file buffer step end reached updated rest)
      }
  }

proc read_range_chunk
      (a : Auth)
      (failure : Type)
      (state : Type)
      (file : Resource ResourceKind.FsHandle)
      (buffer : BufferHandle)
      (step : Int → state → BufferSpan → HostIO a (Result failure state))
      (offset : Int)
      (end : Int)
      (acc : state)
      (next : Int
        → state
        → TransferCount
        → HostIO
        a
        (Result (ReadRangeError failure) (ReadRangeEnd state)))
    : HostIO a (Result (ReadRangeError failure) (ReadRangeEnd state))
    visits [FS] =
  host_bind
    a
    (Result ResourceError ReadProgress)
    (Result (ReadRangeError failure) (ReadRangeEnd state))
    (readAt a file offset buffer (MkBufferWindow (0 : Int) (sub_int end offset)))
    (λobserved.
      match observed {
        Err error ↦
          host_pure
            a
            (Result (ReadRangeError failure) (ReadRangeEnd state))
            (Err (ReadRangeError failure) (ReadRangeEnd state) (ReadRangeFailed failure error));
        Ok ReadProgress.ReadEof ↦
          host_pure
            a
            (Result (ReadRangeError failure) (ReadRangeEnd state))
            (Ok (ReadRangeError failure) (ReadRangeEnd state) (ReadRangeEof state offset acc));
        Ok (ReadProgress.ReadSome span count) ↦
          host_bind
            a
            (Result failure state)
            (Result (ReadRangeError failure) (ReadRangeEnd state))
            (step offset acc span)
            (λstepped.
              match stepped {
                Err problem ↦
                  host_pure
                    a
                    (Result (ReadRangeError failure) (ReadRangeEnd state))
                    (Err
                      (ReadRangeError failure)
                      (ReadRangeEnd state)
                      (ReadRangeStepFailed failure problem));
                Ok updated ↦ next (add_int offset (transfer_count_int count)) updated count
              })
      })

-- A type cannot spell an `Int` literal, and the kernel leaves `eq_int`
-- neutral, so the law takes the zero comparison as its premise.
const no_octets : Int = (0 : Int)

pub theorem read_range_zero_length
      (a : Auth)
      (failure : Type)
      (state : Type)
      (file : Resource ResourceKind.FsHandle)
      (buffer : BufferHandle)
      (offset : Int)
      (length : Int)
      (initial : state)
      (step : Int → state → BufferSpan → HostIO a (Result failure state))
      (empty : Equal Bool (eq_int length no_octets) True)
    : Equal
        (HostIO a (Result (ReadRangeError failure) (ReadRangeEnd state)))
        (readRange a failure state file buffer offset length initial step)
        (host_pure
          a
          (Result (ReadRangeError failure) (ReadRangeEnd state))
          (Ok
            (ReadRangeError failure)
            (ReadRangeEnd state)
            (ReadRangeComplete state initial))) =
  cong
    Bool
    (HostIO a (Result (ReadRangeError failure) (ReadRangeEnd state)))
    (eq_int length no_octets)
    True
    (λzero.
      match zero {
        True ↦
          host_pure
            a
            (Result (ReadRangeError failure) (ReadRangeEnd state))
            (Ok
              (ReadRangeError failure)
              (ReadRangeEnd state)
              (ReadRangeComplete state initial));
        False ↦
          read_range_chunk
            a
            failure
            state
            file
            buffer
            step
            offset
            (add_int offset length)
            initial
            (λreached updated count.
              read_range_fuel
                a
                failure
                state
                file
                buffer
                step
                (add_int offset length)
                reached
                updated
                (transfer_count_remaining count))
      })
    empty

pub theorem read_range_fuel_sufficient
      (count : TransferCount)
      (rest : Nat)
      (fuel : Equal
        Nat
        (add (transfer_count_nat count) (transfer_count_remaining count))
        (Suc rest))
    : Equal Nat (add (transfer_count_remaining count) (transfer_count_predecessor count)) rest =
  let
    remaining = transfer_count_remaining count;
    predecessor = transfer_count_predecessor count;
    reordered : Equal Nat
      (Suc (add remaining predecessor))
      (add (transfer_count_nat count) remaining) =
      trans
        Nat
        (Suc (add remaining predecessor))
        (add (Suc remaining) predecessor)
        (add (transfer_count_nat count) remaining)
        (sym
          Nat
          (add (Suc remaining) predecessor)
          (Suc (add remaining predecessor))
          (write_all_fuel_shape remaining Zero predecessor))
        (trans
          Nat
          (add (Suc remaining) predecessor)
          (add (Suc predecessor) remaining)
          (add (transfer_count_nat count) remaining)
          (write_all_successor_sum predecessor remaining)
          (cong
            Nat
            Nat
            (Suc predecessor)
            (transfer_count_nat count)
            (λn. add n remaining)
            (sym
              Nat
              (transfer_count_nat count)
              (Suc predecessor)
              (transfer_count_nat_succ count))))
  in
    write_all_suc_cancel
      (add remaining predecessor)
      rest
      (trans
        Nat
        (Suc (add remaining predecessor))
        (add (transfer_count_nat count) remaining)
        (Suc rest)
        reordered
        fuel)
```

Fuel sufficiency requires the response premise. For budget one, fuel one,
slack zero, count predecessor zero, and count remaining two, the premise is
false (`1 + 2 ≠ 1`), the request reaches fuel zero with bytes left, and S2's
conclusion demands `2 = 0`. The closed false equation is rejected by `Proved`;
changing only remaining to zero makes the same terminal check. The generic
true twin below uses the premise-bearing theorem itself.

```ken reject
theorem write_all_reject_premise_free_fuel_at_exhaustion
    : Equal Nat (add (Suc (Suc Zero)) (add Zero Zero)) Zero =
  Proved
```

```ken example
theorem write_all_example_zero_remaining : Equal Nat (add Zero (add Zero Zero)) Zero = Proved

theorem write_all_example_fuel_with_premise
      (span : BufferSpan)
      (count : TransferCount)
      (rest : Nat)
      (slack : Nat)
      (fits : write_all_count_fits span count)
      (fuel : Equal Nat (add (buffer_span_budget span) slack) (Suc rest))
    : Equal Nat
        (add (transfer_count_remaining count) (add slack (transfer_count_predecessor count)))
        rest =
  write_all_fuel_sufficient span count rest slack fits fuel
```
