# System.IO

`System.IO` exposes single-transfer buffer I/O, at an explicit offset or in order.
`readAt` and `writeAt` neither use nor move the file's position; `readNext` and
`writeNext` transfer [in order](#in-order). `readAt` returns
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
import Capability.Console.Text (read)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Buffer
  (BufferHandle,
    MkBufferWindow,
    buffer_span_budget,
    thaw,
    transfer_count_int,
    transfer_count_nat,
    transfer_count_nat_succ,
    transfer_count_predecessor,
    transfer_count_remaining)

import Capability.System.Resource
  (ResourceBodyErr,
    ResourceBodyResult,
    ResourceBracketResult,
    ResourceEnd,
    ResourceNoValue,
    ResourceReleased,
    ResourceUnreleased,
    resource_as_error,
    resource_bracket_end,
    withBuffer,
    withResource)

export write_all_exact_prefix_prop,
  write_all_advance_start_prop,
  write_all_advance_start,
  readAt,
  readNext,
  readDirectoryBatch,
  writeAt,
  writeNext,
  setLength,
  sync,
  writeAll,
  writeBytesAt,
  writeNextBytes,
  spanBytes,
  ReadRangeComplete,
  ReadRangeEof,
  ReadRangeShort,
  ReadRangeFailed,
  ReadRangeStepFailed,
  Turn,
  Again,
  Done,
  repeat_turns,
  repeat_turns_on,
  loop_doublings,
  turns,
  turns_on,
  pure_turn,
  turn_answers,
  turn_onward,
  InputChunk,
  InputEnd,
  InputOctets,
  InputFailed,
  readStdinChunk,
  readStdinUpTo,
  readFileChunk,
  readNextChunk,
  readNextUpTo,
  CopyEnd,
  CopiedToEnd,
  SourceUnreadable,
  TargetUnwritable,
  copyToEnd,
  FileFold,
  FileFolded,
  FileUnopenable,
  FileUnreadable,
  FileExceeded,
  foldFile,
  foldStdin,
  DirectoryListing,
  DirectoryListed,
  DirectoryUnreadable,
  DirectoryExceeded,
  readDirectoryEntries

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.List (foldl, list_append, list_concat, reverse_onto)

import Data.Numeric.Nat.Arithmetic (add, mul)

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

## Writing bytes at an offset

`writeBytesAt` writes a `Bytes` value at a file offset through one buffer. It
`thaw`s the bytes into the buffer at window start 0, then hands the minted span
to `writeAll`. Empty `Bytes` return `Ok` at once, without visiting the host,
checking the offset, or changing the buffer, as `readRange` does for a zero
length. Bytes longer than the buffer's capacity return `InvalidBounds` from
`thaw` before any host visit; nothing is written, the buffer is unchanged, and
nothing is clamped or split into chunks.

A thaw failure and a write failure are both `ResourceError`, and the result
does not keep them apart. A settled buffer or file returns `Closed`; any other
write failure is `writeAll`'s first error, unchanged. After a write failure the
buffer window still holds the bytes and any prefix already written stays
written; nothing is rolled back.

For nonempty bytes, `Ok` means the buffer's live window is `[0, length)` and
holds the bytes, and the file holds them at `[offset, offset + length)`; empty
bytes leave the buffer and its live window unchanged. The full write is the
table's success-completeness row: `write_all_fuel_sufficient`,
`write_all_zero_budget` and `write_all_complete_after_wrote`, over the private
loop equations. The loop's fuel is the span's budget, so a client may use the
bytes it passed in place of reading the written span back.

```ken
pub proc writeBytesAt
      (a : Auth)
      (file : Resource ResourceKind.FsHandle)
      (offset : Int)
      (buffer : BufferHandle)
      (bytes : Bytes)
    : HostIO a (Result ResourceError Unit)
    visits [FS] =
  match eq_int (bytes_length bytes) (0 : Int) {
    True ↦ host_pure a (Result ResourceError Unit) (Ok ResourceError Unit MkUnit);
    False ↦
      host_bind
        a
        (Result ResourceError BufferSpan)
        (Result ResourceError Unit)
        (thaw a buffer (0 : Int) bytes)
        (λstaged.
          match staged {
            Err error ↦ host_pure a (Result ResourceError Unit) (Err ResourceError Unit error);
            Ok span ↦ writeAll a file offset buffer span
          })
  }
```

## Repeating a step

A loop over an input takes a step, looks at what came of it, and goes on or stops.
`repeat_turns` is that loop. `step` gets the state so far and answers with a
`Turn`: `Again state` to go on, or `Done value` to stop. The step may read, write
or do nothing at all, so one loop serves a fold, a copy and a search that stops
early.

The loop makes at most 2 to the power `doublings` turns, by structural recursion:
each level runs the level below it twice. `Again state` as the result means that
the bound ran out, and `state` is the state reached. `loop_doublings` is 54, for a
loop that should end only when its input does: 2^54 turns are about 1.8 x 10^16.

The loop returns its `Turn` to the level above. A loop that is handed the rest of
the work as a function would do the same, but the native build refuses it.

```ken
pub data Turn s r = Again s | Done r

pub fn repeat_turns
      (a : Auth)
      (s : Type)
      (r : Type)
      (step : s → HostIO a (Turn s r))
      (doublings : Nat)
      (state : s)
    : HostIO a (Turn s r) =
  match doublings {
    Zero ↦ step state;
    Suc half ↦
      host_bind
        a
        (Turn s r)
        (Turn s r)
        (repeat_turns a s r step half state)
        (repeat_turns_on a s r step half)
  }

pub fn repeat_turns_on
      (a : Auth)
      (s : Type)
      (r : Type)
      (step : s → HostIO a (Turn s r))
      (doublings : Nat)
      (turn : Turn s r)
    : HostIO a (Turn s r) =
  match turn {
    Done value ↦ host_pure a (Turn s r) (Done s r value);
    Again reached ↦ repeat_turns a s r step doublings reached
  }

pub const loop_doublings : Nat =
  let six : Nat = Suc (Suc (Suc (Suc (Suc (Suc Zero))))) in mul six (Suc (Suc (Suc six)))
```

Three laws state the loop for any step. With no doublings it is one step
(`repeat_turns_once`). One doubling more is the loop, and then the loop again from
the state reached, unless it is done (`repeat_turns_twice`). For a step that is a
function without effects, the loop is `turns`, the same recursion without effects
(`repeat_turns_pure`).

```ken
pub fn turns
      (s : Type) (r : Type) (next : s → Turn s r) (doublings : Nat) (state : s)
    : Turn s r =
  match doublings {
    Zero ↦ next state;
    Suc half ↦ turns_on s r next half (turns s r next half state)
  }

pub fn turns_on
      (s : Type) (r : Type) (next : s → Turn s r) (doublings : Nat) (turn : Turn s r)
    : Turn s r =
  match turn {
    Done value ↦ Done s r value;
    Again reached ↦ turns s r next doublings reached
  }

pub fn pure_turn
      (a : Auth) (s : Type) (r : Type) (next : s → Turn s r) (state : s)
    : HostIO a (Turn s r) =
  host_pure a (Turn s r) (next state)

pub theorem repeat_turns_once
      (a : Auth) (s : Type) (r : Type) (step : s → HostIO a (Turn s r)) (state : s)
    : Equal (HostIO a (Turn s r)) (repeat_turns a s r step Zero state) (step state) =
  Refl

pub theorem repeat_turns_twice
      (a : Auth) (s : Type) (r : Type) (step : s → HostIO a (Turn s r)) (half : Nat) (state : s)
    : Equal
        (HostIO a (Turn s r))
        (repeat_turns a s r step (Suc half) state)
        (host_bind
          a
          (Turn s r)
          (Turn s r)
          (repeat_turns a s r step half state)
          (repeat_turns_on a s r step half)) =
  Refl

pub theorem repeat_turns_pure
      (a : Auth) (s : Type) (r : Type) (next : s → Turn s r) (doublings : Nat) (state : s)
    : Equal
        (HostIO a (Turn s r))
        (repeat_turns a s r (pure_turn a s r next) doublings state)
        (host_pure a (Turn s r) (turns s r next doublings state)) =
  match doublings {
    Zero ↦ Refl;
    Suc half ↦
      let
        first : HostIO a (Turn s r) = repeat_turns a s r (pure_turn a s r next) half state;
        reached : Turn s r = turns s r next half state
      in
        trans
          (HostIO a (Turn s r))
          (host_bind
            a
            (Turn s r)
            (Turn s r)
            first
            (repeat_turns_on a s r (pure_turn a s r next) half))
          (repeat_turns_on a s r (pure_turn a s r next) half reached)
          (host_pure a (Turn s r) (turns_on s r next half reached))
          (cong
            (HostIO a (Turn s r))
            (HostIO a (Turn s r))
            first
            (host_pure a (Turn s r) reached)
            (λgiven.
              host_bind
                a
                (Turn s r)
                (Turn s r)
                given
                (repeat_turns_on a s r (pure_turn a s r next) half))
            (repeat_turns_pure a s r next half state))
          (repeat_turns_pure_on a s r next half reached)
  }

theorem repeat_turns_pure_on
      (a : Auth) (s : Type) (r : Type) (next : s → Turn s r) (half : Nat) (turn : Turn s r)
    : Equal
        (HostIO a (Turn s r))
        (repeat_turns_on a s r (pure_turn a s r next) half turn)
        (host_pure a (Turn s r) (turns_on s r next half turn)) =
  match turn {
    Done value ↦ Refl;
    Again reached ↦ repeat_turns_pure a s r next half reached
  }
```

Most steps here ask the host one question and then decide by its answer alone.
`turn_answers` is what a list of answers comes to when each is taken in turn and
the first `Done` ends it. The laws of the folds and of `readDirectoryEntries` are
stated with it, for any list of answers. They do not say that the loop asks the
host once for each answer. For a loop that reads a file or standard input, the
[host model](HostModel.ken.md#loops) can say it: `run_host_repeat_turns` gives the
whole run as a function of what the model answers. It does not describe the reading
of a folder yet, so tests that answer each read by hand cover that.

```ken
pub fn turn_answers
      (s : Type)
      (r : Type)
      (t : Type)
      (answer : s → t → Turn s r)
      (answers : List t)
      (state : s)
    : Turn s r =
  match answers {
    Nil ↦ Again s r state;
    Cons first rest ↦ turn_onward s r t answer rest (answer state first)
  }

pub fn turn_onward
      (s : Type)
      (r : Type)
      (t : Type)
      (answer : s → t → Turn s r)
      (rest : List t)
      (turn : Turn s r)
    : Turn s r =
  match turn {
    Done value ↦ Done s r value;
    Again reached ↦ turn_answers s r t answer rest reached
  }
```

## In order

`readNext` and `writeNext` answer as `readAt` and `writeAt` do and take the same
window and span, but no offset. An open file has one position. It is 0 when the file
is opened, and each of the two starts there and moves it by the octets that it
transferred. An error or the end does not move it.

- **They work on every file, also one that has no offsets.** A pipe, a socket and a
  terminal refuse `readAt` and `writeAt` with "Illegal seek", number 29. They can
  only be read and written in order.
- **`readNext` waits for octets, and `writeNext` for room.** `ReadEof` on a pipe says
  that every writer has gone. On a terminal it says that this read found the end; the
  next one may give more.
- **Two openings of one file have two positions.** A held standard stream shares its
  position with `read`, and with every process that has the same stream.

## Writing bytes in order

`writeNextBytes` writes a `Bytes` value at the position of an open file, so also to a
pipe or a terminal. As `writeBytesAt` it takes no more bytes than `buffer` holds and
gives `InvalidBounds` for more, before it writes anything. After a write failure any
prefix already written stays written.

A write may take fewer octets than it was given. Then the rest is written next, until
nothing is left. Each write takes at least one octet, so the loop's bound of 2^54
writes is out of reach: no buffer is that long.

```ken
pub proc writeNextBytes
      (a : Auth) (file : Resource ResourceKind.FsHandle) (buffer : BufferHandle) (bytes : Bytes)
    : HostIO a (Result ResourceError Unit)
    visits [FS] =
  host_bind
    a
    (Turn Bytes (Result ResourceError Unit))
    (Result ResourceError Unit)
    (write_next_piece a file buffer bytes)
    (λturn.
      match turn {
        Done written ↦ host_pure a (Result ResourceError Unit) written;
        Again left ↦
          host_bind
            a
            (Turn Bytes (Result ResourceError Unit))
            (Result ResourceError Unit)
            (repeat_turns
              a
              Bytes
              (Result ResourceError Unit)
              (write_next_piece a file buffer)
              loop_doublings
              left)
            (λlast.
              host_pure
                a
                (Result ResourceError Unit)
                (match last {
                  Done written ↦ written;
                  Again _ ↦ Err ResourceError Unit ResourceError.NoProgress
                }))
      })

-- One write. `Again` has what it did not take.
proc write_next_piece
      (a : Auth) (file : Resource ResourceKind.FsHandle) (buffer : BufferHandle) (bytes : Bytes)
    : HostIO a (Turn Bytes (Result ResourceError Unit))
    visits [FS] =
  match bytes_length bytes {
    0 ↦
      host_pure
        a
        (Turn Bytes (Result ResourceError Unit))
        (Done Bytes (Result ResourceError Unit) (Ok ResourceError Unit MkUnit));
    _ ↦
      host_bind
        a
        (Result ResourceError BufferSpan)
        (Turn Bytes (Result ResourceError Unit))
        (thaw a buffer (0 : Int) bytes)
        (λstaged.
          match staged {
            Err error ↦
              host_pure
                a
                (Turn Bytes (Result ResourceError Unit))
                (Done Bytes (Result ResourceError Unit) (Err ResourceError Unit error));
            Ok span ↦
              host_bind
                a
                (Result ResourceError WriteProgress)
                (Turn Bytes (Result ResourceError Unit))
                (writeNext a file buffer span)
                (λtaken.
                  host_pure
                    a
                    (Turn Bytes (Result ResourceError Unit))
                    (written_so_far bytes taken))
          })
  }

-- The host never reports more than it was given; if it did, that would be an error.
fn written_so_far
      (bytes : Bytes) (taken : Result ResourceError WriteProgress)
    : Turn Bytes (Result ResourceError Unit) =
  match taken {
    Err error ↦ Done Bytes (Result ResourceError Unit) (Err ResourceError Unit error);
    Ok (WriteProgress.Wrote count) ↦
      let taken_octets : Int =
        transfer_count_int count
      in
        match bytes_slice bytes taken_octets (sub_int (bytes_length bytes) taken_octets) {
          None ↦
            Done
              Bytes
              (Result ResourceError Unit)
              (Err ResourceError Unit ResourceError.InvalidBounds);
          Some left ↦
            match bytes_length left {
              0 ↦ Done Bytes (Result ResourceError Unit) (Ok ResourceError Unit MkUnit);
              _ ↦ Again Bytes (Result ResourceError Unit) left
            }
        }
  }
```

## Reading a chunk

`readStdinChunk`, `readNextChunk` and `readFileChunk` each read once and answer
alike: `InputOctets` with at least one octet, `InputEnd`, or `InputFailed` with
the reason. A console error is given as `ResourceError.ResourceHostIO`, so a
program can take its input from either and need not know which.

`readStdinChunk` asks for 4096 octets, and `readStdinUpTo` for `limit`, which
must be at least 1. What a read takes from standard input it returns, so a
program that wants only a part of it leaves the rest to the next command by
asking for no more. `readNextChunk` reads an open file in order, and
`readFileChunk` at the offset it is given. Both ask for as many as `buffer`
holds and copy them out before they return, so the buffer can be used again at
once. `readNextUpTo` asks for `limit` at most, which must be at least 1, so that
a pipe keeps the rest for its next reader. A read may give fewer octets than
were asked for. That is not the end of the input.

A program that reads a named file from its start to its end uses `readNextChunk`: it
also reads a pipe and a terminal.

```ken
pub data InputChunk = InputEnd | InputOctets Bytes | InputFailed ResourceError

pub proc readStdinChunk (a : Auth) : HostIO a InputChunk visits [Console] =
  readStdinUpTo a chunk_capacity

pub proc readStdinUpTo (a : Auth) (limit : Int) : HostIO a InputChunk visits [Console] =
  host_bind
    a
    (Result IOError ReadResult)
    InputChunk
    (host_console a (Result IOError ReadResult) (read ConsoleStream.Stdin limit))
    (λobserved.
      host_pure
        a
        InputChunk
        (match observed {
          Err cause ↦ InputFailed (ResourceError.ResourceHostIO cause);
          Ok ReadResult.Eof ↦ InputEnd;
          Ok (ReadResult.Chunk octets) ↦ InputOctets octets
        }))

pub proc readFileChunk
      (a : Auth) (file : Resource ResourceKind.FsHandle) (buffer : BufferHandle) (offset : Int)
    : HostIO a InputChunk
    visits [FS] =
  host_bind
    a
    (Result ResourceError ReadProgress)
    InputChunk
    (readAt a file offset buffer (MkBufferWindow (0 : Int) beyond_any_buffer))
    (chunk_read a buffer)

pub proc readNextChunk
      (a : Auth) (file : Resource ResourceKind.FsHandle) (buffer : BufferHandle)
    : HostIO a InputChunk
    visits [FS] =
  readNextUpTo a file buffer beyond_any_buffer

pub proc readNextUpTo
      (a : Auth) (file : Resource ResourceKind.FsHandle) (buffer : BufferHandle) (limit : Int)
    : HostIO a InputChunk
    visits [FS] =
  host_bind
    a
    (Result ResourceError ReadProgress)
    InputChunk
    (readNext a file buffer (MkBufferWindow (0 : Int) limit))
    (chunk_read a buffer)

-- Copies out of `buffer` what a read has put there.
proc chunk_read
      (a : Auth) (buffer : BufferHandle) (observed : Result ResourceError ReadProgress)
    : HostIO a InputChunk
    visits [FS] =
  match observed {
    Err error ↦ host_pure a InputChunk (InputFailed error);
    Ok ReadProgress.ReadEof ↦ host_pure a InputChunk InputEnd;
    Ok (ReadProgress.ReadSome span _) ↦
      host_bind
        a
        (Result ResourceError Bytes)
        InputChunk
        (spanBytes a buffer span)
        (λfrozen.
          host_pure
            a
            InputChunk
            (match frozen {
              Err error ↦ InputFailed error;
              Ok octets ↦ InputOctets octets
            }))
  }

const chunk_capacity : Int = 4096

-- A window longer than the buffer is cut to it.
const beyond_any_buffer : Int = 9007199254740992
```

## Copying in order

`copyToEnd` copies an open file into another one, from the position of each to the
end of `source`, both [in order](#in-order). So either may be a pipe, a terminal or a
device. It writes each chunk before it reads the next one: `target` need not wait for
the end of `source`, and no more than one chunk is held.

The answer says which side failed. What was written before that stays written. A
source without an end, such as `/dev/zero`, is copied until a write fails. The loop's
bound of 2^54 chunks counts as a failed read with `NoProgress`.

```ken
pub data CopyEnd = CopiedToEnd | SourceUnreadable ResourceError | TargetUnwritable ResourceError

pub proc copyToEnd
      (a : Auth)
      (source : Resource ResourceKind.FsHandle)
      (target : Resource ResourceKind.FsHandle)
      (buffer : BufferHandle)
    : HostIO a CopyEnd
    visits [FS] =
  host_bind
    a
    (Turn Unit CopyEnd)
    CopyEnd
    (repeat_turns a Unit CopyEnd (copy_chunk a source target buffer) loop_doublings MkUnit)
    (λturn.
      host_pure
        a
        CopyEnd
        (match turn {
          Done ended ↦ ended;
          Again _ ↦ SourceUnreadable ResourceError.NoProgress
        }))

proc copy_chunk
      (a : Auth)
      (source : Resource ResourceKind.FsHandle)
      (target : Resource ResourceKind.FsHandle)
      (buffer : BufferHandle)
      (_ : Unit)
    : HostIO a (Turn Unit CopyEnd)
    visits [FS] =
  host_bind
    a
    InputChunk
    (Turn Unit CopyEnd)
    (readNextChunk a source buffer)
    (λchunk.
      match chunk {
        InputEnd ↦ host_pure a (Turn Unit CopyEnd) (Done Unit CopyEnd CopiedToEnd);
        InputFailed error ↦
          host_pure a (Turn Unit CopyEnd) (Done Unit CopyEnd (SourceUnreadable error));
        InputOctets octets ↦
          host_bind
            a
            (Result ResourceError Unit)
            (Turn Unit CopyEnd)
            (writeNextBytes a target buffer octets)
            (λwritten.
              host_pure
                a
                (Turn Unit CopyEnd)
                (match written {
                  Err error ↦ Done Unit CopyEnd (TargetUnwritable error);
                  Ok _ ↦ Again Unit CopyEnd MkUnit
                }))
      })
```

## Folding a whole input

`foldFile` opens a named file for reading under a capability and reads it [in
order](#in-order) to its end, through a buffer of its own. So the name may also
be that of a pipe or a terminal. `foldStdin` reads standard input to its end.
Each chunk is handed to `fold` with the state so far, once and in order. A fold
keeps only its state, so an input need not fit in memory to be counted or
summarized.

The result fails closed, and it keeps the state reached:

- `FileFolded state` arises only from the end of the input. `state` is the fold
  over every octet before it.
- `FileUnopenable cause` means that the file could not be opened. The operation
  and the name that the error carried are foldFile's open and the caller's own
  `path`. `foldStdin` never gives it.
- `FileUnreadable state reason` is every other failure: `state` is the fold over
  what was read before it, and `initial` if nothing was. When a read and a release
  both fail, `reason` is the read's. When only a release fails, the input was read
  as far as `state` says, and `reason` is the release's.
- `FileExceeded state` means that the loop's bound of 2^54 reads ran out.

A client renders the reason itself; this package does not turn an `IOError` into
text.

A `Bytes` fold that appends each chunk with `bytes_concat` copies what it holds on
every chunk, which is quadratic in the input's length. For a file's whole contents
as one `Bytes`, `readFile` reads it in one scoped open and read to end.

```ken
pub data FileFold (state : Type) : Type where {
  FileFolded : state → FileFold state;
  FileUnopenable : IOError → FileFold state;
  FileUnreadable : state → ResourceError → FileFold state;
  FileExceeded : state → FileFold state
}

pub proc foldStdin
      (a : Auth) (state : Type) (initial : state) (fold : state → Bytes → state)
    : HostIO a (FileFold state)
    visits [Console] =
  fold_source a state (readStdinChunk a) initial fold

pub proc foldFile
      (a : Auth)
      (state : Type)
      (cap : Cap a)
      (path : Bytes)
      (initial : state)
      (fold : state → Bytes → state)
    : HostIO a (FileFold state)
    visits [FS] =
  host_bind
    a
    (Result FileError (ResourceBracketResult (FileFold state) (FileFold state)))
    (FileFold state)
    (withResource
      a
      (FileFold state)
      (FileFold state)
      cap
      path
      ResourceOpenMode.ResourceRead
      (λfile. resource_as_error a (FileFold state) (fold_opened a state initial fold file)))
    (λopened.
      host_pure
        a
        (FileFold state)
        (match opened {
          Err (MkFileError _ _ cause) ↦ FileUnopenable state cause;
          Ok bracket ↦
            file_fold_released state initial (resource_bracket_end (FileFold state) bracket)
        }))

proc fold_opened
      (a : Auth)
      (state : Type)
      (initial : state)
      (fold : state → Bytes → state)
      (file : Resource ResourceKind.FsHandle)
    : HostIO a (FileFold state)
    visits [FS] =
  host_bind
    a
    (Result ResourceError (ResourceBracketResult (FileFold state) (FileFold state)))
    (FileFold state)
    (withBuffer
      a
      (FileFold state)
      (FileFold state)
      chunk_capacity
      (λbuffer.
        resource_as_error
          a
          (FileFold state)
          (fold_source a state (readNextChunk a file buffer) initial fold)))
    (λbuffered.
      host_pure
        a
        (FileFold state)
        (match buffered {
          Err error ↦ FileUnreadable state initial error;
          Ok bracket ↦
            file_fold_released state initial (resource_bracket_end (FileFold state) bracket)
        }))
```

Both folds are `fold_source` over an action that reads the next chunk.
`file_fold_chunk` is all that is done with a chunk: it is the only place where
`fold` is called.

```ken
fn fold_source
      (a : Auth)
      (state : Type)
      (source : HostIO a InputChunk)
      (initial : state)
      (fold : state → Bytes → state)
    : HostIO a (FileFold state) =
  host_bind
    a
    (Turn state (FileFold state))
    (FileFold state)
    (repeat_turns
      a
      state
      (FileFold state)
      (fold_source_step a state source fold)
      loop_doublings
      initial)
    (λturn. host_pure a (FileFold state) (file_fold_ended state turn))

fn fold_source_step
      (a : Auth)
      (state : Type)
      (source : HostIO a InputChunk)
      (fold : state → Bytes → state)
      (seen : state)
    : HostIO a (Turn state (FileFold state)) =
  host_bind
    a
    InputChunk
    (Turn state (FileFold state))
    source
    (λchunk. host_pure a (Turn state (FileFold state)) (file_fold_chunk state fold seen chunk))

pub fn file_fold_chunk
      (state : Type) (fold : state → Bytes → state) (seen : state) (chunk : InputChunk)
    : Turn state (FileFold state) =
  match chunk {
    InputEnd ↦ Done state (FileFold state) (FileFolded state seen);
    InputFailed error ↦ Done state (FileFold state) (FileUnreadable state seen error);
    InputOctets octets ↦ Again state (FileFold state) (fold seen octets)
  }

pub fn file_fold_ended (state : Type) (turn : Turn state (FileFold state)) : FileFold state =
  match turn {
    Done outcome ↦ outcome;
    Again seen ↦ FileExceeded state seen
  }
```

Three laws state what a fold comes to, for any chunks. `file_fold_chunks` is what
the loop makes of `chunks` followed by `last`, from the state `seen`.

- The chunks and then the end give `FileFolded` of the fold over the chunks
  (`file_fold_to_the_end`).
- The chunks and then a failed read give `FileUnreadable` of the same state, with
  the read's reason (`file_fold_to_a_failure`).
- The chunks alone, when the bound runs out, give `FileExceeded` of the same state
  (`file_fold_to_the_bound`).

Each is proved by induction on the chunks, for any state to start from.

```ken
pub fn file_fold_chunks
      (state : Type)
      (fold : state → Bytes → state)
      (seen : state)
      (chunks : List Bytes)
      (last : List InputChunk)
    : FileFold state =
  file_fold_ended
    state
    (turn_answers
      state
      (FileFold state)
      InputChunk
      (file_fold_chunk state fold)
      (input_chunks chunks last)
      seen)

pub fn input_chunks (chunks : List Bytes) (last : List InputChunk) : List InputChunk =
  match chunks {
    Nil ↦ last;
    Cons octets rest ↦ Cons InputChunk (InputOctets octets) (input_chunks rest last)
  }

pub theorem file_fold_to_the_end
      (state : Type) (fold : state → Bytes → state) (seen : state) (chunks : List Bytes)
    : Equal
        (FileFold state)
        (file_fold_chunks state fold seen chunks (Cons InputChunk InputEnd (Nil InputChunk)))
        (FileFolded state (foldl Bytes state fold seen chunks)) =
  match chunks {
    Nil ↦ Refl;
    Cons octets rest ↦ file_fold_to_the_end state fold (fold seen octets) rest
  }

pub theorem file_fold_to_a_failure
      (state : Type)
      (fold : state → Bytes → state)
      (seen : state)
      (chunks : List Bytes)
      (error : ResourceError)
    : Equal
        (FileFold state)
        (file_fold_chunks
          state
          fold
          seen
          chunks
          (Cons InputChunk (InputFailed error) (Nil InputChunk)))
        (FileUnreadable state (foldl Bytes state fold seen chunks) error) =
  match chunks {
    Nil ↦ Refl;
    Cons octets rest ↦ file_fold_to_a_failure state fold (fold seen octets) rest error
  }

pub theorem file_fold_to_the_bound
      (state : Type) (fold : state → Bytes → state) (seen : state) (chunks : List Bytes)
    : Equal
        (FileFold state)
        (file_fold_chunks state fold seen chunks (Nil InputChunk))
        (FileExceeded state (foldl Bytes state fold seen chunks)) =
  match chunks {
    Nil ↦ Refl;
    Cons octets rest ↦ file_fold_to_the_bound state fold (fold seen octets) rest
  }
```

A file has two brackets around the loop, for the file and for the buffer.
`file_fold_released` says what a fold is after such a bracket has ended. If the
release failed, a complete fold and a fold that met the bound become
`FileUnreadable` with their state, and an earlier failure stays as it is. A bracket
that lost its body's value gives `FileUnreadable` of `initial`. That arm is not
reached here, because each body hands over its fold through `resource_as_error`.
There is one law for each arm.

```ken
pub fn file_fold_released
      (state : Type) (initial : state) (ended : ResourceEnd (FileFold state))
    : FileFold state =
  match ended {
    ResourceReleased outcome ↦ outcome;
    ResourceNoValue error ↦ FileUnreadable state initial error;
    ResourceUnreleased outcome error ↦
      match outcome {
        FileFolded seen ↦ FileUnreadable state seen error;
        FileExceeded seen ↦ FileUnreadable state seen error;
        FileUnreadable seen earlier ↦ FileUnreadable state seen earlier;
        FileUnopenable cause ↦ FileUnopenable state cause
      }
  }

pub theorem file_fold_released_keeps
      (state : Type) (initial : state) (outcome : FileFold state)
    : Equal
        (FileFold state)
        (file_fold_released state initial (ResourceReleased (FileFold state) outcome))
        outcome =
  Refl

pub theorem file_fold_no_value
      (state : Type) (initial : state) (error : ResourceError)
    : Equal
        (FileFold state)
        (file_fold_released state initial (ResourceNoValue (FileFold state) error))
        (FileUnreadable state initial error) =
  Refl

pub theorem file_fold_unreleased_folded
      (state : Type) (initial : state) (seen : state) (error : ResourceError)
    : Equal
        (FileFold state)
        (file_fold_released
          state
          initial
          (ResourceUnreleased (FileFold state) (FileFolded state seen) error))
        (FileUnreadable state seen error) =
  Refl

pub theorem file_fold_unreleased_exceeded
      (state : Type) (initial : state) (seen : state) (error : ResourceError)
    : Equal
        (FileFold state)
        (file_fold_released
          state
          initial
          (ResourceUnreleased (FileFold state) (FileExceeded state seen) error))
        (FileUnreadable state seen error) =
  Refl

pub theorem file_fold_unreleased_unreadable
      (state : Type)
      (initial : state)
      (seen : state)
      (earlier : ResourceError)
      (error : ResourceError)
    : Equal
        (FileFold state)
        (file_fold_released
          state
          initial
          (ResourceUnreleased (FileFold state) (FileUnreadable state seen earlier) error))
        (FileUnreadable state seen earlier) =
  Refl

pub theorem file_fold_unreleased_unopenable
      (state : Type) (initial : state) (cause : IOError) (error : ResourceError)
    : Equal
        (FileFold state)
        (file_fold_released
          state
          initial
          (ResourceUnreleased (FileFold state) (FileUnopenable state cause) error))
        (FileUnopenable state cause) =
  Refl
```

## Reading a directory

`readDirectoryEntries` reads an open directory to its end and returns every
entry, in the order the host gave them. `readDirectoryBatch` answers with the
entries of one kernel read, so a caller of that alone sees only the start of a
large directory.

The three results cannot be taken for one another:

- `DirectoryListed entries` means that the host reported the end, and `entries`
  are all it returned.
- `DirectoryUnreadable entries error` means that a read failed. `entries` came
  before the failure, and there are none if the first read failed, because the
  host returns no empty batch. The read is not tried again.
- `DirectoryExceeded entries` means that the bound was reached first. `entries`
  are those read so far, and there may be more.

The caller chooses the bound, as a number of doublings: the loop is `repeat_turns`
and makes at most 2 to the power `doublings` reads. The read that reports the end
is one of them, so a directory of `n` batches needs `n + 1`. A bound of 65536 reads
is then the number 16, and not a unary number of 65536 constructors.

The entries are held until the end is reached. A caller that must act on each
batch, or that cannot hold them all, loops over `readDirectoryBatch` itself.

```ken
pub data DirectoryListing =
  DirectoryListed (List DirEntry)
  | DirectoryUnreadable (List DirEntry) ResourceError
  | DirectoryExceeded (List DirEntry)

pub proc readDirectoryEntries
      (a : Auth) (dir : DirectoryHandle) (doublings : Nat)
    : HostIO a DirectoryListing
    visits [FS] =
  host_bind
    a
    (Turn (List DirEntry) DirectoryListing)
    DirectoryListing
    (repeat_turns
      a
      (List DirEntry)
      DirectoryListing
      (read_directory_step a dir)
      doublings
      (Nil DirEntry))
    (λturn. host_pure a DirectoryListing (directory_listing turn))

proc read_directory_step
      (a : Auth) (dir : DirectoryHandle) (newest : List DirEntry)
    : HostIO a (Turn (List DirEntry) DirectoryListing)
    visits [FS] =
  host_bind
    a
    (Result ResourceError DirectoryProgress)
    (Turn (List DirEntry) DirectoryListing)
    (readDirectoryBatch a dir)
    (λreply.
      host_pure a (Turn (List DirEntry) DirectoryListing) (directory_answer newest reply))
```

The loop's state is the entries so far, newest first. `directory_answer` is the
whole of what the loop does with one answer from the host, and
`directory_listing` is what the loop's result comes to. `reverse_onto` puts one
list in front of another in reverse, one entry at a time. It adds a batch to the
entries so far, and at the end it turns them round.

```ken
pub fn directory_answer
      (newest : List DirEntry) (reply : Result ResourceError DirectoryProgress)
    : Turn (List DirEntry) DirectoryListing =
  match reply {
    Err error ↦
      Done
        (List DirEntry)
        DirectoryListing
        (DirectoryUnreadable (reverse_onto DirEntry newest (Nil DirEntry)) error);
    Ok progress ↦
      match progress {
        DirectoryProgress.DirectoryEnd ↦
          Done
            (List DirEntry)
            DirectoryListing
            (DirectoryListed (reverse_onto DirEntry newest (Nil DirEntry)));
        DirectoryProgress.DirectoryEntries entries ↦
          Again (List DirEntry) DirectoryListing (reverse_onto DirEntry entries newest)
      }
  }

pub fn directory_listing (turn : Turn (List DirEntry) DirectoryListing) : DirectoryListing =
  match turn {
    Done listing ↦ listing;
    Again newest ↦ DirectoryExceeded (reverse_onto DirEntry newest (Nil DirEntry))
  }
```

The laws say what a list of answers comes to. `directory_answers` is what the loop
makes of one reply for each batch and then those in `last`, and `list_concat` gives
the entries of the batches, one batch after the other. For any list of batches,
`directory_listed_in_order` states that when the host answers with those batches
and then the end, the result is `DirectoryListed` of the batches joined in order.
No entry is dropped, repeated or moved. `directory_unreadable_in_order` and
`directory_exceeded_in_order` state the same of the entries that come before a
failed read, and before the bound.

```ken
pub fn directory_batch_replies
      (batches : List (List DirEntry)) (last : List (Result ResourceError DirectoryProgress))
    : List (Result ResourceError DirectoryProgress) =
  match batches {
    Nil ↦ last;
    Cons batch rest ↦
      Cons
        (Result ResourceError DirectoryProgress)
        (Ok ResourceError DirectoryProgress (DirectoryProgress.DirectoryEntries batch))
        (directory_batch_replies rest last)
  }

pub fn directory_answers
      (batches : List (List DirEntry))
      (last : List (Result ResourceError DirectoryProgress))
      (newest : List DirEntry)
    : DirectoryListing =
  directory_listing
    (turn_answers
      (List DirEntry)
      DirectoryListing
      (Result ResourceError DirectoryProgress)
      directory_answer
      (directory_batch_replies batches last)
      newest)

pub theorem directory_listed_in_order
      (batches : List (List DirEntry))
    : Equal DirectoryListing
        (directory_answers
          batches
          (Cons
            (Result ResourceError DirectoryProgress)
            (Ok ResourceError DirectoryProgress DirectoryProgress.DirectoryEnd)
            (Nil (Result ResourceError DirectoryProgress)))
          (Nil DirEntry))
        (DirectoryListed (list_concat DirEntry batches)) =
  directory_batches_answered
    batches
    (Cons
      (Result ResourceError DirectoryProgress)
      (Ok ResourceError DirectoryProgress DirectoryProgress.DirectoryEnd)
      (Nil (Result ResourceError DirectoryProgress)))
    (λentries. DirectoryListed entries)
    (λnewest. Refl)
    (Nil DirEntry)

pub theorem directory_unreadable_in_order
      (batches : List (List DirEntry)) (error : ResourceError)
    : Equal DirectoryListing
        (directory_answers
          batches
          (Cons
            (Result ResourceError DirectoryProgress)
            (Err ResourceError DirectoryProgress error)
            (Nil (Result ResourceError DirectoryProgress)))
          (Nil DirEntry))
        (DirectoryUnreadable (list_concat DirEntry batches) error) =
  directory_batches_answered
    batches
    (Cons
      (Result ResourceError DirectoryProgress)
      (Err ResourceError DirectoryProgress error)
      (Nil (Result ResourceError DirectoryProgress)))
    (λentries. DirectoryUnreadable entries error)
    (λnewest. Refl)
    (Nil DirEntry)

pub theorem directory_exceeded_in_order
      (batches : List (List DirEntry))
    : Equal DirectoryListing
        (directory_answers
          batches
          (Nil (Result ResourceError DirectoryProgress))
          (Nil DirEntry))
        (DirectoryExceeded (list_concat DirEntry batches)) =
  directory_batches_answered
    batches
    (Nil (Result ResourceError DirectoryProgress))
    (λentries. DirectoryExceeded entries)
    (λnewest. Refl)
    (Nil DirEntry)
```

All three come from `directory_batches_answered`, by induction on the batches. It
holds for any `last` whose listing is built from the entries so far, turned round.
The step under it is `reverse_onto::twice`: putting a batch in front of the entries
so far, and then turning everything round, leaves the batch in order after them.

```ken
theorem directory_batches_answered
      (batches : List (List DirEntry))
      (last : List (Result ResourceError DirectoryProgress))
      (listing : List DirEntry → DirectoryListing)
      (ends : (newest : List DirEntry)
        → Equal
        DirectoryListing
        (directory_answers (Nil (List DirEntry)) last newest)
        (listing (reverse_onto DirEntry newest (Nil DirEntry))))
      (newest : List DirEntry)
    : Equal DirectoryListing
        (directory_answers batches last newest)
        (listing (reverse_onto DirEntry newest (list_concat DirEntry batches))) =
  match batches {
    Nil ↦ ends newest;
    Cons batch rest ↦
      let with_batch : List DirEntry =
        reverse_onto DirEntry batch newest
      in
        trans
          DirectoryListing
          (directory_answers rest last with_batch)
          (listing (reverse_onto DirEntry with_batch (list_concat DirEntry rest)))
          (listing
            (reverse_onto
              DirEntry
              newest
              (list_append DirEntry batch (list_concat DirEntry rest))))
          (directory_batches_answered rest last listing ends with_batch)
          (cong
            (List DirEntry)
            DirectoryListing
            (reverse_onto DirEntry with_batch (list_concat DirEntry rest))
            (reverse_onto
              DirEntry
              newest
              (list_append DirEntry batch (list_concat DirEntry rest)))
            listing
            (reverse_onto::twice DirEntry batch newest (list_concat DirEntry rest)))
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
the end. A host failure is `ReadRangeFailed at acc error`: `at` is the
offset of the read that failed and `acc` is the state the last step returned,
or `initial` if no chunk was stepped, so a client that carries state past the
range can continue from it. A failure the step returns is
`ReadRangeStepFailed`. Neither is retried. A negative length reaches
`readAt` as a request with invalid bounds and fails closed there.

The bound depends on neither the range nor the buffer. The loop is structural
recursion on a closed depth, `loop_doublings`, which is 54: each level
runs the level below it twice, so the loop makes at most 2^54 reads (about
1.8 x 10^16) and holds at most 54 pending continuations, whatever `length` is.
That termination is proved by structure and needs no premise about the host.
Every request asks for what is left of the range and the host clamps it to the
buffer, so a buffer of any positive capacity reads any range, one window at a
time. Each successful read advances the offset by `transfer_count_nat count`,
which is at least one octet (`read_range_read_advances`, proved). That a range
of `length` octets therefore needs at most `length` reads is claimed, not
proved: the kernel leaves `leq_int` and `eq_int` unreduced on variables, so it
cannot relate the number of reads to `length`. It is measured on a 65-octet
range read one octet at a time and on a 10^12-octet request over a 65-octet
file. `ReadRangeShort` is therefore reachable only when a response breaks the
count premise, or when `length` is more than 2^54.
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

pub data ReadRangeError (state : Type) (failure : Type) : Type where {
  ReadRangeFailed : Int → state → ResourceError → ReadRangeError state failure;
  ReadRangeStepFailed : failure → ReadRangeError state failure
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
    : HostIO a (Result (ReadRangeError state failure) (ReadRangeEnd state))
    visits [FS] =
  match eq_int length (0 : Int) {
    True ↦
      host_pure
        a
        (Result (ReadRangeError state failure) (ReadRangeEnd state))
        (Ok
          (ReadRangeError state failure)
          (ReadRangeEnd state)
          (ReadRangeComplete state initial));
    False ↦
      read_range_doubling
        a
        failure
        state
        file
        buffer
        step
        (add_int offset length)
        loop_doublings
        offset
        initial
        (λreached updated.
          read_range_spent a failure state (add_int offset length) reached updated)
  }

proc read_range_doubling
      (a : Auth)
      (failure : Type)
      (state : Type)
      (file : Resource ResourceKind.FsHandle)
      (buffer : BufferHandle)
      (step : Int → state → BufferSpan → HostIO a (Result failure state))
      (end : Int)
      (depth : Nat)
      (offset : Int)
      (acc : state)
      (spent : Int
        → state
        → HostIO
        a
        (Result (ReadRangeError state failure) (ReadRangeEnd state)))
    : HostIO a (Result (ReadRangeError state failure) (ReadRangeEnd state))
    visits [FS] =
  match depth {
    Zero ↦
      match eq_int offset end {
        True ↦
          host_pure
            a
            (Result (ReadRangeError state failure) (ReadRangeEnd state))
            (Ok
              (ReadRangeError state failure)
              (ReadRangeEnd state)
              (ReadRangeComplete state acc));
        False ↦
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
            (λreached updated count. spent reached updated)
      };
    Suc half ↦
      read_range_doubling
        a
        failure
        state
        file
        buffer
        step
        end
        half
        offset
        acc
        (λreached updated.
          read_range_doubling a failure state file buffer step end half reached updated spent)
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
        (Result (ReadRangeError state failure) (ReadRangeEnd state)))
    : HostIO a (Result (ReadRangeError state failure) (ReadRangeEnd state))
    visits [FS] =
  host_bind
    a
    (Result ResourceError ReadProgress)
    (Result (ReadRangeError state failure) (ReadRangeEnd state))
    (readAt a file offset buffer (MkBufferWindow (0 : Int) (sub_int end offset)))
    (λobserved.
      match observed {
        Err error ↦
          host_pure
            a
            (Result (ReadRangeError state failure) (ReadRangeEnd state))
            (Err
              (ReadRangeError state failure)
              (ReadRangeEnd state)
              (ReadRangeFailed state failure offset acc error));
        Ok ReadProgress.ReadEof ↦
          host_pure
            a
            (Result (ReadRangeError state failure) (ReadRangeEnd state))
            (Ok
              (ReadRangeError state failure)
              (ReadRangeEnd state)
              (ReadRangeEof state offset acc));
        Ok (ReadProgress.ReadSome span count) ↦
          host_bind
            a
            (Result failure state)
            (Result (ReadRangeError state failure) (ReadRangeEnd state))
            (step offset acc span)
            (λstepped.
              match stepped {
                Err problem ↦
                  host_pure
                    a
                    (Result (ReadRangeError state failure) (ReadRangeEnd state))
                    (Err
                      (ReadRangeError state failure)
                      (ReadRangeEnd state)
                      (ReadRangeStepFailed state failure problem));
                Ok updated ↦ next (add_int offset (transfer_count_int count)) updated count
              })
      })

-- The last leaf's read may land exactly on `end`, so running out is
-- Complete there and Short only with octets left.
proc read_range_spent
      (a : Auth) (failure : Type) (state : Type) (end : Int) (offset : Int) (acc : state)
    : HostIO a (Result (ReadRangeError state failure) (ReadRangeEnd state))
    visits [FS] =
  match eq_int offset end {
    True ↦
      host_pure
        a
        (Result (ReadRangeError state failure) (ReadRangeEnd state))
        (Ok (ReadRangeError state failure) (ReadRangeEnd state) (ReadRangeComplete state acc));
    False ↦
      host_pure
        a
        (Result (ReadRangeError state failure) (ReadRangeEnd state))
        (Ok
          (ReadRangeError state failure)
          (ReadRangeEnd state)
          (ReadRangeShort state offset acc))
  }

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
        (HostIO a (Result (ReadRangeError state failure) (ReadRangeEnd state)))
        (readRange a failure state file buffer offset length initial step)
        (host_pure
          a
          (Result (ReadRangeError state failure) (ReadRangeEnd state))
          (Ok
            (ReadRangeError state failure)
            (ReadRangeEnd state)
            (ReadRangeComplete state initial))) =
  cong
    Bool
    (HostIO a (Result (ReadRangeError state failure) (ReadRangeEnd state)))
    (eq_int length no_octets)
    True
    (λzero.
      match zero {
        True ↦
          host_pure
            a
            (Result (ReadRangeError state failure) (ReadRangeEnd state))
            (Ok
              (ReadRangeError state failure)
              (ReadRangeEnd state)
              (ReadRangeComplete state initial));
        False ↦
          read_range_doubling
            a
            failure
            state
            file
            buffer
            step
            (add_int offset length)
            loop_doublings
            offset
            initial
            (λreached updated.
              read_range_spent a failure state (add_int offset length) reached updated)
      })
    empty

pub theorem read_range_read_advances
      (count : TransferCount)
    : Equal Nat (transfer_count_nat count) (Suc (transfer_count_predecessor count)) =
  transfer_count_nat_succ count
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
