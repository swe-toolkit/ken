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
    thaw,
    transfer_count_int,
    transfer_count_nat,
    transfer_count_nat_succ,
    transfer_count_predecessor,
    transfer_count_remaining)

import Capability.System.Resource
  (ResourceBodyErr,
    ResourceBodyOk,
    ResourceBodyResult,
    ResourceBracketBodyAndReleaseError,
    ResourceBracketBodyError,
    ResourceBracketOk,
    ResourceBracketReleaseError,
    ResourceBracketResult,
    withBuffer,
    withResource)

export write_all_exact_prefix_prop,
  write_all_advance_start_prop,
  write_all_advance_start,
  readAt,
  readDirectoryBatch,
  writeAt,
  setLength,
  sync,
  writeAll,
  writeBytesAt,
  spanBytes,
  ReadRangeComplete,
  ReadRangeEof,
  ReadRangeShort,
  ReadRangeFailed,
  ReadRangeStepFailed,
  FileFold,
  FileFolded,
  FileUnopenable,
  FileUnreadable,
  FileExceeded,
  foldFile,
  file_fold_opened,
  file_fold_ended,
  file_fold_bracket,
  file_fold_body_result,
  file_fold_eof_folds,
  file_fold_complete_exceeds,
  file_fold_short_exceeds,
  file_fold_open_failed_unopenable,
  file_fold_failed_unreadable,
  file_fold_step_failed_unreadable,
  file_fold_body_error_unreadable,
  file_fold_release_error_unreadable,
  file_fold_body_and_release_error_unreadable,
  file_fold_unreadable_fails_body,
  file_fold_folded_completes_body,
  file_fold_unopenable_completes_body,
  file_fold_exceeded_completes_body,
  DirectoryListing,
  DirectoryListed,
  DirectoryUnreadable,
  DirectoryExceeded,
  readDirectoryEntries,
  DirectoryScan,
  DirectoryScanning,
  DirectoryScanned,
  directory_scan_reply,
  directory_scan_listing,
  directory_joined,
  directory_before,
  directory_scan_replies,
  directory_batch_replies,
  directory_listed_in_order,
  directory_unreadable_in_order,
  directory_exceeded_in_order

import Core.Logic.Transport (cong, sym, trans)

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

## Folding a whole file

`foldFile` opens a named file for reading under a capability and reads it
from offset 0 to end of file. It acquires the file with `withResource`, a
4096-octet client buffer with `withBuffer`, and reads through `readRange`.
Each chunk is frozen with `spanBytes` and handed to `fold` with the state so
far. `fold` is called once per chunk, in offset order, and the file and the
buffer are both settled before the result returns.

The result fails closed. `FileFolded acc` arises only from `ReadRangeEof`:
the host reported end of file, and `acc` is the fold over every octet before
it. `ReadRangeComplete` and `ReadRangeShort` both give `FileExceeded`; the
range is 2^53 octets, so either means the file is at least that long, and
neither is reachable below that size. An open error `MkFileError _ _ cause`
gives `FileUnopenable cause`; the operation and the name it drops are
foldFile's open and the caller's own `path`. Every other failure gives
`FileUnreadable reason`, where `reason` is the `ResourceError` that caused
it: a buffer error, a read or step error, or a bracket error. When both the
body and the release fail, the body's error is the reason. Both bodies end
in `file_fold_body_result`, which returns `FileUnreadable reason` to its
bracket as `ResourceBodyErr reason` and every other outcome as
`ResourceBodyOk`. A bracket whose body succeeded and whose release failed
keeps only the release error, so a read error returned as `ResourceBodyOk`
would be lost there.

The two arms let a client word an open failure and a read failure differently,
as GNU tac does. A client renders the reason itself; this package does not
turn an `IOError` into text.

The first nine laws below state each arm of `file_fold_opened`,
`file_fold_ended` and `file_fold_bracket`, with the exact reason each failure
carries, and close by computation. The five over `file_fold_ended` exhaust
`ReadRangeEnd` and `ReadRangeError`, so together they state that `FileFolded`
comes only from `ReadRangeEof`. The next four state `file_fold_body_result` on
each `FileFold` constructor. How a bracket combines the body's result with its
release is a private prelude step, which no law here can name.

A fold keeps only its state, so a file need not fit in memory to be counted
or summarized. A `Bytes` fold that appends each chunk with `bytes_concat`
copies what it holds on every chunk, which is quadratic in the file's length.
For a file's whole contents as one `Bytes`, `readFile` reads it in one
scoped open and read to end.

```ken
pub data FileFold (state : Type) : Type where {
  FileFolded : state → FileFold state;
  FileUnopenable : IOError → FileFold state;
  FileUnreadable : ResourceError → FileFold state;
  FileExceeded : FileFold state
}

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
    (Result FileError (ResourceBracketResult ResourceError (FileFold state)))
    (FileFold state)
    (withResource
      a
      ResourceError
      (FileFold state)
      cap
      path
      ResourceOpenMode.ResourceRead
      (file_fold_open a state initial fold))
    (λopened. host_pure a (FileFold state) (file_fold_opened state opened))

proc file_fold_open
      (a : Auth)
      (state : Type)
      (initial : state)
      (fold : state → Bytes → state)
      (file : Resource ResourceKind.FsHandle)
    : HostIO a (ResourceBodyResult ResourceError (FileFold state))
    visits [FS] =
  host_bind
    a
    (Result ResourceError (ResourceBracketResult ResourceError (FileFold state)))
    (ResourceBodyResult ResourceError (FileFold state))
    (withBuffer
      a
      ResourceError
      (FileFold state)
      file_fold_chunk_capacity
      (file_fold_body a state initial fold file))
    (λbuffered.
      host_pure
        a
        (ResourceBodyResult ResourceError (FileFold state))
        (file_fold_body_result
          state
          (match buffered {
            Err e ↦ FileUnreadable state e;
            Ok bracket ↦ file_fold_bracket state bracket
          })))

proc file_fold_body
      (a : Auth)
      (state : Type)
      (initial : state)
      (fold : state → Bytes → state)
      (file : Resource ResourceKind.FsHandle)
      (buffer : BufferHandle)
    : HostIO a (ResourceBodyResult ResourceError (FileFold state))
    visits [FS] =
  host_bind
    a
    (Result (ReadRangeError state ResourceError) (ReadRangeEnd state))
    (ResourceBodyResult ResourceError (FileFold state))
    (readRange
      a
      ResourceError
      state
      file
      buffer
      (0 : Int)
      file_fold_range_length
      initial
      (file_fold_step a state fold buffer))
    (λended.
      host_pure
        a
        (ResourceBodyResult ResourceError (FileFold state))
        (file_fold_body_result state (file_fold_ended state ended)))

proc file_fold_step
      (a : Auth)
      (state : Type)
      (fold : state → Bytes → state)
      (buffer : BufferHandle)
      (offset : Int)
      (seen : state)
      (span : BufferSpan)
    : HostIO a (Result ResourceError state)
    visits [FS] =
  host_bind
    a
    (Result ResourceError Bytes)
    (Result ResourceError state)
    (spanBytes a buffer span)
    (λfrozen.
      host_pure
        a
        (Result ResourceError state)
        (match frozen {
          Err e ↦ Err ResourceError state e;
          Ok octets ↦ Ok ResourceError state (fold seen octets)
        }))

pub fn file_fold_opened
      (state : Type)
      (opened : Result FileError (ResourceBracketResult ResourceError (FileFold state)))
    : FileFold state =
  match opened {
    Err (MkFileError _ _ cause) ↦ FileUnopenable state cause;
    Ok bracket ↦ file_fold_bracket state bracket
  }

pub fn file_fold_ended
      (state : Type) (ended : Result (ReadRangeError state ResourceError) (ReadRangeEnd state))
    : FileFold state =
  match ended {
    Ok (ReadRangeEof _ acc) ↦ FileFolded state acc;
    Ok (ReadRangeComplete _) ↦ FileExceeded state;
    Ok (ReadRangeShort _ _) ↦ FileExceeded state;
    Err (ReadRangeFailed _ _ e) ↦ FileUnreadable state e;
    Err (ReadRangeStepFailed e) ↦ FileUnreadable state e
  }

pub fn file_fold_bracket
      (state : Type) (bracket : ResourceBracketResult ResourceError (FileFold state))
    : FileFold state =
  match bracket {
    ResourceBracketOk outcome ↦ outcome;
    ResourceBracketBodyError e ↦ FileUnreadable state e;
    ResourceBracketReleaseError e ↦ FileUnreadable state e;
    ResourceBracketBodyAndReleaseError body _ ↦ FileUnreadable state body
  }

pub fn file_fold_body_result
      (state : Type) (outcome : FileFold state)
    : ResourceBodyResult ResourceError (FileFold state) =
  match outcome {
    FileUnreadable reason ↦ ResourceBodyErr ResourceError (FileFold state) reason;
    FileFolded acc ↦ ResourceBodyOk ResourceError (FileFold state) (FileFolded state acc);
    FileUnopenable cause ↦
      ResourceBodyOk ResourceError (FileFold state) (FileUnopenable state cause);
    FileExceeded ↦ ResourceBodyOk ResourceError (FileFold state) (FileExceeded state)
  }

pub theorem file_fold_eof_folds
      (state : Type) (reached : Int) (acc : state)
    : Equal
        (FileFold state)
        (file_fold_ended
          state
          (Ok
            (ReadRangeError state ResourceError)
            (ReadRangeEnd state)
            (ReadRangeEof state reached acc)))
        (FileFolded state acc) =
  Refl

pub theorem file_fold_complete_exceeds
      (state : Type) (acc : state)
    : Equal
        (FileFold state)
        (file_fold_ended
          state
          (Ok
            (ReadRangeError state ResourceError)
            (ReadRangeEnd state)
            (ReadRangeComplete state acc)))
        (FileExceeded state) =
  Proved

pub theorem file_fold_short_exceeds
      (state : Type) (reached : Int) (acc : state)
    : Equal
        (FileFold state)
        (file_fold_ended
          state
          (Ok
            (ReadRangeError state ResourceError)
            (ReadRangeEnd state)
            (ReadRangeShort state reached acc)))
        (FileExceeded state) =
  Proved

pub theorem file_fold_open_failed_unopenable
      (state : Type) (operation : FileOperation) (name : Option Bytes) (cause : IOError)
    : Equal
        (FileFold state)
        (file_fold_opened
          state
          (Err
            FileError
            (ResourceBracketResult ResourceError (FileFold state))
            (MkFileError operation name cause)))
        (FileUnopenable state cause) =
  Refl

pub theorem file_fold_failed_unreadable
      (state : Type) (reached : Int) (acc : state) (error : ResourceError)
    : Equal
        (FileFold state)
        (file_fold_ended
          state
          (Err
            (ReadRangeError state ResourceError)
            (ReadRangeEnd state)
            (ReadRangeFailed state ResourceError reached acc error)))
        (FileUnreadable state error) =
  Refl

pub theorem file_fold_step_failed_unreadable
      (state : Type) (error : ResourceError)
    : Equal
        (FileFold state)
        (file_fold_ended
          state
          (Err
            (ReadRangeError state ResourceError)
            (ReadRangeEnd state)
            (ReadRangeStepFailed state ResourceError error)))
        (FileUnreadable state error) =
  Refl

pub theorem file_fold_body_error_unreadable
      (state : Type) (error : ResourceError)
    : Equal
        (FileFold state)
        (file_fold_bracket
          state
          (ResourceBracketBodyError ResourceError (FileFold state) error))
        (FileUnreadable state error) =
  Refl

pub theorem file_fold_release_error_unreadable
      (state : Type) (error : ResourceError)
    : Equal
        (FileFold state)
        (file_fold_bracket
          state
          (ResourceBracketReleaseError ResourceError (FileFold state) error))
        (FileUnreadable state error) =
  Refl

pub theorem file_fold_body_and_release_error_unreadable
      (state : Type) (body : ResourceError) (error : ResourceError)
    : Equal
        (FileFold state)
        (file_fold_bracket
          state
          (ResourceBracketBodyAndReleaseError ResourceError (FileFold state) body error))
        (FileUnreadable state body) =
  Refl

pub theorem file_fold_unreadable_fails_body
      (state : Type) (reason : ResourceError)
    : Equal
        (ResourceBodyResult ResourceError (FileFold state))
        (file_fold_body_result state (FileUnreadable state reason))
        (ResourceBodyErr ResourceError (FileFold state) reason) =
  Refl

pub theorem file_fold_folded_completes_body
      (state : Type) (acc : state)
    : Equal
        (ResourceBodyResult ResourceError (FileFold state))
        (file_fold_body_result state (FileFolded state acc))
        (ResourceBodyOk ResourceError (FileFold state) (FileFolded state acc)) =
  Refl

pub theorem file_fold_unopenable_completes_body
      (state : Type) (cause : IOError)
    : Equal
        (ResourceBodyResult ResourceError (FileFold state))
        (file_fold_body_result state (FileUnopenable state cause))
        (ResourceBodyOk ResourceError (FileFold state) (FileUnopenable state cause)) =
  Refl

pub theorem file_fold_exceeded_completes_body
      (state : Type)
    : Equal
        (ResourceBodyResult ResourceError (FileFold state))
        (file_fold_body_result state (FileExceeded state))
        (ResourceBodyOk ResourceError (FileFold state) (FileExceeded state)) =
  Proved

-- The client buffer's capacity in octets.
const file_fold_chunk_capacity : Int = 4096

-- 2^53, below readRange's bound of 2^54 reads. A longer file is FileExceeded.
const file_fold_range_length : Int = 9007199254740992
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

The caller chooses the bound, as a number of doublings: the loop makes at most
2 to the power `doublings` reads. The read that reports the end is one of them,
so a directory of `n` batches needs `n + 1`. As in `readRange`, each level runs
the level below it twice. A bound of 65536 reads is then the number 16, and not
a unary number of 65536 constructors.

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
    DirectoryScan
    DirectoryListing
    (directory_scan_doubling a dir doublings (Nil DirEntry))
    (λscan. host_pure a DirectoryListing (directory_scan_listing scan))

proc directory_scan_doubling
      (a : Auth) (dir : DirectoryHandle) (doublings : Nat) (newest : List DirEntry)
    : HostIO a DirectoryScan
    visits [FS] =
  match doublings {
    Zero ↦
      host_bind
        a
        (Result ResourceError DirectoryProgress)
        DirectoryScan
        (readDirectoryBatch a dir)
        (λreply.
          host_pure a DirectoryScan (directory_scan_reply (DirectoryScanning newest) reply));
    Suc half ↦
      host_bind
        a
        DirectoryScan
        DirectoryScan
        (directory_scan_doubling a dir half newest)
        (λscan.
          match scan {
            DirectoryScanned listing ↦ host_pure a DirectoryScan (DirectoryScanned listing);
            DirectoryScanning updated ↦ directory_scan_doubling a dir half updated
          })
  }
```

A scan is either still reading, with the entries so far held newest first, or
finished. `directory_scan_reply` is the whole of what the loop does with one
answer from the host, and `directory_scan_listing` is what it returns when no
more reads are made. `directory_onto` puts one list in front of another in
reverse, one entry at a time. It adds a batch to the entries so far, and at the
end it turns them round.

```ken
pub data DirectoryScan = DirectoryScanning (List DirEntry) | DirectoryScanned DirectoryListing

pub fn directory_scan_reply
      (scan : DirectoryScan) (reply : Result ResourceError DirectoryProgress)
    : DirectoryScan =
  match scan {
    DirectoryScanned listing ↦ DirectoryScanned listing;
    DirectoryScanning newest ↦
      match reply {
        Err error ↦
          DirectoryScanned (DirectoryUnreadable (directory_onto newest (Nil DirEntry)) error);
        Ok progress ↦
          match progress {
            DirectoryProgress.DirectoryEnd ↦
              DirectoryScanned (DirectoryListed (directory_onto newest (Nil DirEntry)));
            DirectoryProgress.DirectoryEntries entries ↦
              DirectoryScanning (directory_onto entries newest)
          }
      }
  }

pub fn directory_scan_listing (scan : DirectoryScan) : DirectoryListing =
  match scan {
    DirectoryScanned listing ↦ listing;
    DirectoryScanning newest ↦ DirectoryExceeded (directory_onto newest (Nil DirEntry))
  }

fn directory_onto (entries : List DirEntry) (later : List DirEntry) : List DirEntry =
  match entries {
    Nil ↦ later;
    Cons entry rest ↦ directory_onto rest (Cons DirEntry entry later)
  }
```

The laws say what a sequence of answers comes to. `directory_scan_replies` is the
scan after each of `replies` in turn. `directory_batch_replies` is one reply for
each batch and then those in `last`, and `directory_joined` is the entries of the
batches, one batch after the other. For any list of batches,
`directory_listed_in_order` states that when the host answers with those
batches and then the end, the result is `DirectoryListed` of the batches joined
in order. No entry is dropped, repeated or moved. `directory_unreadable_in_order`
and `directory_exceeded_in_order` state the same of the entries that come before
a failed read, and before the bound.

They are laws of `directory_scan_reply` and `directory_scan_listing`, which the
loop calls. That the loop makes one read for each answer, and makes no more than
its bound, cannot be stated here: the operation behind `readDirectoryBatch` is
private to the prelude. Tests that answer each read by hand cover it.

```ken
pub fn directory_joined (batches : List (List DirEntry)) : List DirEntry =
  match batches {
    Nil ↦ Nil DirEntry;
    Cons batch rest ↦ directory_before batch (directory_joined rest)
  }

pub fn directory_before (entries : List DirEntry) (later : List DirEntry) : List DirEntry =
  match entries {
    Nil ↦ later;
    Cons entry rest ↦ Cons DirEntry entry (directory_before rest later)
  }

pub fn directory_scan_replies
      (replies : List (Result ResourceError DirectoryProgress)) (scan : DirectoryScan)
    : DirectoryScan =
  match replies {
    Nil ↦ scan;
    Cons reply rest ↦ directory_scan_replies rest (directory_scan_reply scan reply)
  }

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

pub theorem directory_listed_in_order
      (batches : List (List DirEntry))
    : Equal DirectoryListing
        (directory_scan_listing
          (directory_scan_replies
            (directory_batch_replies
              batches
              (Cons
                (Result ResourceError DirectoryProgress)
                (Ok ResourceError DirectoryProgress DirectoryProgress.DirectoryEnd)
                (Nil (Result ResourceError DirectoryProgress))))
            (DirectoryScanning (Nil DirEntry))))
        (DirectoryListed (directory_joined batches)) =
  directory_scan_batches
    batches
    (Cons
      (Result ResourceError DirectoryProgress)
      (Ok ResourceError DirectoryProgress DirectoryProgress.DirectoryEnd)
      (Nil (Result ResourceError DirectoryProgress)))
    (λentries. DirectoryListed entries)
    (λnewest. Refl)

pub theorem directory_unreadable_in_order
      (batches : List (List DirEntry)) (error : ResourceError)
    : Equal DirectoryListing
        (directory_scan_listing
          (directory_scan_replies
            (directory_batch_replies
              batches
              (Cons
                (Result ResourceError DirectoryProgress)
                (Err ResourceError DirectoryProgress error)
                (Nil (Result ResourceError DirectoryProgress))))
            (DirectoryScanning (Nil DirEntry))))
        (DirectoryUnreadable (directory_joined batches) error) =
  directory_scan_batches
    batches
    (Cons
      (Result ResourceError DirectoryProgress)
      (Err ResourceError DirectoryProgress error)
      (Nil (Result ResourceError DirectoryProgress)))
    (λentries. DirectoryUnreadable entries error)
    (λnewest. Refl)

pub theorem directory_exceeded_in_order
      (batches : List (List DirEntry))
    : Equal DirectoryListing
        (directory_scan_listing
          (directory_scan_replies
            (directory_batch_replies batches (Nil (Result ResourceError DirectoryProgress)))
            (DirectoryScanning (Nil DirEntry))))
        (DirectoryExceeded (directory_joined batches)) =
  directory_scan_batches
    batches
    (Nil (Result ResourceError DirectoryProgress))
    (λentries. DirectoryExceeded entries)
    (λnewest. Refl)
```

All three come from `directory_scan_batches`, which holds for any `last` whose
listing is built from the entries so far, turned round. The step under it is
`directory_onto_onto`: putting a batch in front of the entries so far, and then
turning everything round, leaves the batch in order after them.

```ken
theorem directory_scan_batches
      (batches : List (List DirEntry))
      (last : List (Result ResourceError DirectoryProgress))
      (listing : List DirEntry → DirectoryListing)
      (ends : (newest : List DirEntry)
        → Equal
        DirectoryListing
        (directory_scan_listing (directory_scan_replies last (DirectoryScanning newest)))
        (listing (directory_onto newest (Nil DirEntry))))
    : Equal DirectoryListing
        (directory_scan_listing
          (directory_scan_replies
            (directory_batch_replies batches last)
            (DirectoryScanning (Nil DirEntry))))
        (listing (directory_joined batches)) =
  let
    newest : List DirEntry = directory_batches_onto batches (Nil DirEntry);
    after_batches : DirectoryScan =
      directory_scan_replies
        (directory_batch_replies batches last)
        (DirectoryScanning (Nil DirEntry));
    after_last : DirectoryScan = directory_scan_replies last (DirectoryScanning newest);
    in_order : List DirEntry = directory_onto newest (Nil DirEntry)
  in
    trans
      DirectoryListing
      (directory_scan_listing after_batches)
      (directory_scan_listing after_last)
      (listing (directory_joined batches))
      (cong
        DirectoryScan
        DirectoryListing
        after_batches
        after_last
        directory_scan_listing
        (directory_scan_batches_step batches last (Nil DirEntry)))
      (trans
        DirectoryListing
        (directory_scan_listing after_last)
        (listing in_order)
        (listing (directory_joined batches))
        (ends newest)
        (cong
          (List DirEntry)
          DirectoryListing
          in_order
          (directory_joined batches)
          listing
          (directory_batches_in_order batches (Nil DirEntry))))

theorem directory_scan_batches_step
      (batches : List (List DirEntry))
      (last : List (Result ResourceError DirectoryProgress))
      (newest : List DirEntry)
    : Equal DirectoryScan
        (directory_scan_replies
          (directory_batch_replies batches last)
          (DirectoryScanning newest))
        (directory_scan_replies
          last
          (DirectoryScanning (directory_batches_onto batches newest))) =
  match batches {
    Nil ↦ Refl;
    Cons batch rest ↦ directory_scan_batches_step rest last (directory_onto batch newest)
  }

theorem directory_batches_in_order
      (batches : List (List DirEntry)) (newest : List DirEntry)
    : Equal
        (List DirEntry)
        (directory_onto (directory_batches_onto batches newest) (Nil DirEntry))
        (directory_onto newest (directory_joined batches)) =
  match batches {
    Nil ↦ Refl;
    Cons batch rest ↦
      let with_batch : List DirEntry =
        directory_onto batch newest
      in
        trans
          (List DirEntry)
          (directory_onto (directory_batches_onto rest with_batch) (Nil DirEntry))
          (directory_onto with_batch (directory_joined rest))
          (directory_onto newest (directory_before batch (directory_joined rest)))
          (directory_batches_in_order rest with_batch)
          (directory_onto_onto batch newest (directory_joined rest))
  }

theorem directory_onto_onto
      (entries : List DirEntry) (newest : List DirEntry) (later : List DirEntry)
    : Equal
        (List DirEntry)
        (directory_onto (directory_onto entries newest) later)
        (directory_onto newest (directory_before entries later)) =
  match entries {
    Nil ↦ Refl;
    Cons entry rest ↦ directory_onto_onto rest (Cons DirEntry entry newest) later
  }

-- `newest` after each of `batches` has been put in front of it.
fn directory_batches_onto
      (batches : List (List DirEntry)) (newest : List DirEntry)
    : List DirEntry =
  match batches {
    Nil ↦ newest;
    Cons batch rest ↦ directory_batches_onto rest (directory_onto batch newest)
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
recursion on a closed depth, `read_range_doublings`, which is 54: each level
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
        read_range_doublings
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

-- 2^54 leaves: the first power of two at least 10^16.
const read_range_doublings : Nat = mul nat_six nat_nine

const nat_six : Nat = Suc (Suc (Suc (Suc (Suc (Suc Zero)))))

const nat_nine : Nat = Suc (Suc (Suc nat_six))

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
            read_range_doublings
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
