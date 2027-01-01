# `ErrorText` — one-line reasons for host errors

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

Tools that report `NAME: REASON` need a common spelling for the reason,
including an errno that has no named `IOError` constructor. `io_error_text`
returns only that reason, without separators or a newline.

A tool that lost lines of standard output says so once, at the end of its run.
GNU gives the reason there only if no message went to standard error after the
last lost line. This package also keeps the record that decides it.

## Definition

```ken
import Core.Classes.LawfulClasses (IsTrue, bool_and, charToInt)

import Data.Numeric.FixedWidth (intToUInt8)

import Core.Logic.Transport (cong, trans)

import Data.Text.Lines (is_newline)

import Capability.Parsing.Numeric (render_decimal)

pub fn resource_io_error (e : ResourceError) : Option IOError =
  match e {
    ResourceError.ResourceHostIO cause ↦ Some IOError cause;
    ResourceError.Closed ↦ None IOError;
    ResourceError.MalformedResource ↦ None IOError;
    ResourceError.RightNotHeld _ _ ↦ None IOError;
    ResourceError.ReleaseFailed _ _ cause ↦ Some IOError cause;
    ResourceError.ResourceKindMismatch _ _ ↦ None IOError;
    ResourceError.BufferLimit ↦ None IOError;
    ResourceError.AllocationFailed ↦ None IOError;
    ResourceError.InvalidOffset ↦ None IOError;
    ResourceError.InvalidBounds ↦ None IOError;
    ResourceError.NoProgress ↦ None IOError;
    ResourceError.MappingLimit ↦ None IOError
  }

-- One reason for every failure of a resource. A failure that is not the host's has no errno.

pub fn resource_error_text (e : ResourceError) : Bytes =
  match resource_io_error e {
    Some cause ↦ io_error_text cause;
    None ↦ b"Unrecognized error"
  }

pub fn has_errno (number : Int) (e : IOError) : Bool =
  match io_error_errno e {
    Some found ↦ eq_int found number;
    None ↦ False
  }

-- The reader of a pipe has gone.

pub fn is_broken_pipe (e : IOError) : Bool = has_errno 32 e

pub fn io_error_text (e : IOError) : Bytes = list_to_bytes (io_error_octets e)

pub fn errno_text (n : Int) : Bytes = list_to_bytes (errno_octets n)

pub fn unknown_errno_text (n : Int) : Bytes = list_to_bytes (unknown_octets n)

pub fn errno_listed (n : Int) : Bool = has_octet (errno_line n)

pub fn io_error_errno (e : IOError) : Option Int =
  match e {
    IOError.NotFound ↦ Some Int 2;
    IOError.PermissionDenied ↦ Some Int 13;
    IOError.CapabilityDenied ↦ None Int;
    IOError.BrokenPipe ↦ Some Int 32;
    IOError.Interrupted ↦ Some Int 4;
    IOError.AlreadyExists ↦ Some Int 17;
    IOError.InvalidInput ↦ Some Int 22;
    IOError.IsDirectory ↦ Some Int 21;
    IOError.NotDirectory ↦ Some Int 20;
    IOError.NotEmpty ↦ Some Int 39;
    IOError.Unsupported ↦ Some Int 95;
    IOError.Revoked ↦ None Int;
    IOError.Other n ↦ Some Int n
  }

-- What became of the lines that a tool wrote to standard output.
-- `LostWithoutReason`: a message on standard error followed the last lost line.

pub data LostOutput = NoneLost | LostWithReason IOError | LostWithoutReason

export NoneLost, LostWithReason, LostWithoutReason

-- The record after a write to standard output.

pub fn after_write (written : Result IOError Unit) (output : LostOutput) : LostOutput =
  match written {
    Ok _ ↦ output;
    Err cause ↦ LostWithReason cause
  }

-- The record after a message on standard error.

pub fn after_message (output : LostOutput) : LostOutput =
  match output {
    NoneLost ↦ NoneLost;
    LostWithReason _ ↦ LostWithoutReason;
    LostWithoutReason ↦ LostWithoutReason
  }

-- What to report at the end of the run, or nothing if no line was lost.

pub fn write_error_text (output : LostOutput) : Option Bytes =
  match output {
    NoneLost ↦ None Bytes;
    LostWithReason cause ↦ Some Bytes (bytes_concat b"write error: " (io_error_text cause));
    LostWithoutReason ↦ Some Bytes b"write error"
  }

pub fn printable_line (xs : List UInt8) : Bool =
  match xs {
    Nil ↦ False;
    Cons b rest ↦ all_printable (Cons UInt8 b rest)
  }

pub fn all_printable (xs : List UInt8) : Bool =
  match xs {
    Nil ↦ True;
    Cons b rest ↦ bool_and (is_printable b) (all_printable rest)
  }

pub fn is_printable (b : UInt8) : Bool =
  bool_and (leq_int (32 : Int) (uint8_to_int b)) (leq_int (uint8_to_int b) (126 : Int))

fn io_error_octets (e : IOError) : List UInt8 = cause_octets e (io_error_errno e)

fn cause_octets (e : IOError) (found : Option Int) : List UInt8 =
  match found {
    Some n ↦ errno_octets n;
    None ↦ words (own_words e)
  }

-- Only `CapabilityDenied` and `Revoked` have no errno.
fn own_words (e : IOError) : Bytes =
  match e {
    IOError.NotFound ↦ denied_words;
    IOError.PermissionDenied ↦ denied_words;
    IOError.CapabilityDenied ↦ denied_words;
    IOError.BrokenPipe ↦ denied_words;
    IOError.Interrupted ↦ denied_words;
    IOError.AlreadyExists ↦ denied_words;
    IOError.InvalidInput ↦ denied_words;
    IOError.IsDirectory ↦ denied_words;
    IOError.NotDirectory ↦ denied_words;
    IOError.NotEmpty ↦ denied_words;
    IOError.Unsupported ↦ denied_words;
    IOError.Revoked ↦ revoked_words;
    IOError.Other _ ↦ denied_words
  }

fn errno_octets (n : Int) : List UInt8 = or_unknown n (errno_line n)

fn or_unknown (n : Int) (line : List UInt8) : List UInt8 =
  match line {
    Nil ↦ unknown_octets n;
    Cons b rest ↦ Cons UInt8 b rest
  }

fn has_octet (xs : List UInt8) : Bool =
  match xs {
    Nil ↦ False;
    Cons _ _ ↦ True
  }

fn errno_line (n : Int) : List UInt8 = in_range (leq_int 1 n) n

fn in_range (positive : Bool) (n : Int) : List UInt8 =
  match positive {
    True ↦ line_at (bytes_to_list (errno_block n)) (block_line n);
    False ↦ Nil UInt8
  }

fn block_line (n : Int) : Int =
  match leq_int n 16 {
    True ↦ n;
    False ↦
      match leq_int n 32 {
        True ↦ sub_int n 16;
        False ↦
          match leq_int n 48 {
            True ↦ sub_int n 32;
            False ↦
              match leq_int n 64 {
                True ↦ sub_int n 48;
                False ↦
                  match leq_int n 80 {
                    True ↦ sub_int n 64;
                    False ↦
                      match leq_int n 96 {
                        True ↦ sub_int n 80;
                        False ↦
                          match leq_int n 112 {
                            True ↦ sub_int n 96;
                            False ↦
                              match leq_int n 128 {
                                True ↦ sub_int n 112;
                                False ↦ sub_int n 128
                              }
                          }
                      }
                  }
              }
          }
      }
  }

fn line_at (xs : List UInt8) (n : Int) : List UInt8 =
  match xs {
    Nil ↦ Nil UInt8;
    Cons b rest ↦
      match eq_int n 1 {
        True ↦ first_line (Cons UInt8 b rest);
        False ↦ line_at rest (after_octet n (is_newline b))
      }
  }

fn pick (yes : Bool) (xs : List UInt8) (ys : List UInt8) : List UInt8 =
  match yes {
    True ↦ xs;
    False ↦ ys
  }

fn after_octet (n : Int) (ends : Bool) : Int =
  match ends {
    True ↦ sub_int n (1 : Int);
    False ↦ n
  }

fn first_line (xs : List UInt8) : List UInt8 =
  match xs {
    Nil ↦ Nil UInt8;
    Cons b rest ↦
      match is_newline b {
        True ↦ Nil UInt8;
        False ↦ Cons UInt8 (guarded b (is_printable b)) (first_line rest)
      }
  }

fn guarded (b : UInt8) (yes : Bool) : UInt8 =
  match yes {
    True ↦ b;
    False ↦ (63 : UInt8)
  }

fn words (b : Bytes) : List UInt8 = or_mark (first_line (bytes_to_list b))

fn or_mark (xs : List UInt8) : List UInt8 =
  match xs {
    Nil ↦ Cons UInt8 63 (Nil UInt8);
    Cons b rest ↦ Cons UInt8 b rest
  }

fn unknown_octets (n : Int) : List UInt8 =
  words (bytes_concat unknown_prefix (signed n (leq_int (0 : Int) n)))

fn signed (n : Int) (natural : Bool) : Bytes =
  match natural {
    True ↦ digits n;
    False ↦ bytes_concat minus_sign (digits (sub_int (0 : Int) n))
  }

fn digits (n : Int) : Bytes = list_to_bytes (digit_octets (render_decimal n))

fn digit_octets (cs : List Char) : List UInt8 =
  match cs {
    Nil ↦ Nil UInt8;
    Cons c rest ↦ Cons UInt8 (octet_or_mark (intToUInt8 (charToInt c))) (digit_octets rest)
  }

fn octet_or_mark (found : Option UInt8) : UInt8 =
  match found {
    None ↦ (63 : UInt8);
    Some b ↦ b
  }

const minus_sign : Bytes = bytes_encode "-"

const unknown_prefix : Bytes = bytes_encode "Unknown error "

const denied_words : Bytes = bytes_encode "Capability denied"

const revoked_words : Bytes = bytes_encode "Capability revoked"

fn errno_block (n : Int) : Bytes =
  match leq_int n 16 {
    True ↦ errno_block_0;
    False ↦
      match leq_int n 32 {
        True ↦ errno_block_1;
        False ↦
          match leq_int n 48 {
            True ↦ errno_block_2;
            False ↦
              match leq_int n 64 {
                True ↦ errno_block_3;
                False ↦
                  match leq_int n 80 {
                    True ↦ errno_block_4;
                    False ↦
                      match leq_int n 96 {
                        True ↦ errno_block_5;
                        False ↦
                          match leq_int n 112 {
                            True ↦ errno_block_6;
                            False ↦
                              match leq_int n 128 {
                                True ↦ errno_block_7;
                                False ↦ errno_block_8
                              }
                          }
                      }
                  }
              }
          }
      }
  }

const errno_block_0 : Bytes =
  bytes_encode
    "Operation not permitted\nNo such file or directory\nNo such process\nInterrupted system call\nInput/output error\nNo such device or address\nArgument list too long\nExec format error\nBad file descriptor\nNo child processes\nResource temporarily unavailable\nCannot allocate memory\nPermission denied\nBad address\nBlock device required\nDevice or resource busy\n"

const errno_block_1 : Bytes =
  bytes_encode
    "File exists\nInvalid cross-device link\nNo such device\nNot a directory\nIs a directory\nInvalid argument\nToo many open files in system\nToo many open files\nInappropriate ioctl for device\nText file busy\nFile too large\nNo space left on device\nIllegal seek\nRead-only file system\nToo many links\nBroken pipe\n"

const errno_block_2 : Bytes =
  bytes_encode
    "Numerical argument out of domain\nNumerical result out of range\nResource deadlock avoided\nFile name too long\nNo locks available\nFunction not implemented\nDirectory not empty\nToo many levels of symbolic links\n\nNo message of desired type\nIdentifier removed\nChannel number out of range\nLevel 2 not synchronized\nLevel 3 halted\nLevel 3 reset\nLink number out of range\n"

const errno_block_3 : Bytes =
  bytes_encode
    "Protocol driver not attached\nNo CSI structure available\nLevel 2 halted\nInvalid exchange\nInvalid request descriptor\nExchange full\nNo anode\nInvalid request code\nInvalid slot\n\nBad font file format\nDevice not a stream\nNo data available\nTimer expired\nOut of streams resources\nMachine is not on the network\n"

const errno_block_4 : Bytes =
  bytes_encode
    "Package not installed\nObject is remote\nLink has been severed\nAdvertise error\nSrmount error\nCommunication error on send\nProtocol error\nMultihop attempted\nRFS specific error\nBad message\nValue too large for defined data type\nName not unique on network\nFile descriptor in bad state\nRemote address changed\nCan not access a needed shared library\nAccessing a corrupted shared library\n"

const errno_block_5 : Bytes =
  bytes_encode
    ".lib section in a.out corrupted\nAttempting to link in too many shared libraries\nCannot exec a shared library directly\nInvalid or incomplete multibyte or wide character\nInterrupted system call should be restarted\nStreams pipe error\nToo many users\nSocket operation on non-socket\nDestination address required\nMessage too long\nProtocol wrong type for socket\nProtocol not available\nProtocol not supported\nSocket type not supported\nOperation not supported\nProtocol family not supported\n"

const errno_block_6 : Bytes =
  bytes_encode
    "Address family not supported by protocol\nAddress already in use\nCannot assign requested address\nNetwork is down\nNetwork is unreachable\nNetwork dropped connection on reset\nSoftware caused connection abort\nConnection reset by peer\nNo buffer space available\nTransport endpoint is already connected\nTransport endpoint is not connected\nCannot send after transport endpoint shutdown\nToo many references: cannot splice\nConnection timed out\nConnection refused\nHost is down\n"

const errno_block_7 : Bytes =
  bytes_encode
    "No route to host\nOperation already in progress\nOperation now in progress\nStale file handle\nStructure needs cleaning\nNot a XENIX named type file\nNo XENIX semaphores available\nIs a named type file\nRemote I/O error\nDisk quota exceeded\nNo medium found\nWrong medium type\nOperation canceled\nRequired key not available\nKey has expired\nKey has been revoked\n"

const errno_block_8 : Bytes =
  bytes_encode
    "Key was rejected by service\nOwner died\nState not recoverable\nOperation not possible due to RF-kill\nMemory page has hardware error\n"
```

## Using it

Call `io_error_text` for an `IOError`, or `errno_text` when the caller
has a bare errno. For example, `io_error_text (IOError.Other 28)` gives
`No space left on device`, and `errno_text 20` gives `Not a directory`.
Neither function performs I/O. Use `Capability.Filesystem.Errors` to
print a constructor name instead of a reason.

Given a `ResourceError`, call `resource_error_text` for a reason. A failure that
is not the host's, such as a handle that is closed already, has no errno, and its
reason is `Unrecognized error`. A program that wants other words for it calls
`resource_io_error`, which gives the host cause or `None`.

`has_errno 2 cause` asks for one errno, however the cause is spelled:
`IOError.NotFound` and `IOError.Other 2` are the same to it. `is_broken_pipe` asks
whether the reader of a pipe has gone.

A tool that goes on after a failed write starts with `NoneLost`. It passes the
record through `after_write` for each write to standard output, and through
`after_message` for each message on standard error. At the end
`write_error_text` gives what to print after the tool's name, or `None`. The
record holds no output, so each line can be written as soon as it is known.

## Laws & proofs

The numeric path and the named causes use the same lookup. An empty
lookup selects the same fallback as `unknown_errno_text`. The printable
law checks the bytes emitted by the line scanner after it replaces any
out-of-range octet with `?`. The proof of this property does not certify
the table's spellings; the conformance vectors check those separately.

The first four laws are for the record of lost output. A message after a lost
line drops the reason, a later lost line brings one back, and neither a message
nor a good write makes a loss out of nothing.

```ken
pub theorem message_drops_reason
      (cause : IOError) (output : LostOutput)
    : Equal LostOutput
        (after_message (after_write (Err IOError Unit cause) output))
        LostWithoutReason =
  Proved

pub theorem later_loss_restores_reason
      (cause : IOError) (output : LostOutput)
    : Equal LostOutput
        (after_write (Err IOError Unit cause) (after_message output))
        (LostWithReason cause) =
  Refl

pub theorem message_loses_nothing : Equal LostOutput (after_message NoneLost) NoneLost = Proved

pub theorem good_write_changes_nothing
      (done : Unit) (output : LostOutput)
    : Equal LostOutput (after_write (Ok IOError Unit done) output) output =
  Refl

pub theorem io_error_text_errno
      (e : IOError) (n : Int) (h : Equal (Option Int) (io_error_errno e) (Some Int n))
    : Equal Bytes (io_error_text e) (errno_text n) =
  cong
    (Option Int)
    Bytes
    (io_error_errno e)
    (Some Int n)
    (λfound. list_to_bytes (cause_octets e found))
    h

pub theorem errno_text_unlisted
      (n : Int) (h : Equal Bool (errno_listed n) False)
    : Equal Bytes (errno_text n) (unknown_errno_text n) =
  unlisted_case n (errno_line n) h

pub theorem io_error_text_printable
      (e : IOError)
    : IsTrue (printable_line (bytes_to_list (io_error_text e))) =
  trans
    Bool
    (printable_line (bytes_to_list (io_error_text e)))
    (printable_line (io_error_octets e))
    True
    (cong
      (List UInt8)
      Bool
      (bytes_to_list (list_to_bytes (io_error_octets e)))
      (io_error_octets e)
      printable_line
      (list_bytes_roundtrip (io_error_octets e)))
    (error_printable e)

theorem unlisted_case
      (n : Int) (line : List UInt8)
    : Equal Bool (has_octet line) False
      → Equal Bytes (list_to_bytes (or_unknown n line)) (list_to_bytes (unknown_octets n)) =
  match line {
    Nil ↦ λh. Refl;
    Cons b rest ↦ λh. absurd h
  }

theorem error_printable (e : IOError) : IsTrue (printable_line (io_error_octets e)) =
  cause_printable e (io_error_errno e)

theorem cause_printable
      (e : IOError) (found : Option Int)
    : IsTrue (printable_line (cause_octets e found)) =
  match found {
    Some n ↦ errno_printable n;
    None ↦ words_printable (own_words e)
  }

theorem errno_printable (n : Int) : IsTrue (printable_line (errno_octets n)) =
  or_unknown_printable n (errno_line n) (in_range_printable (leq_int 1 n) n)

theorem in_range_printable
      (positive : Bool) (n : Int)
    : IsTrue (all_printable (in_range positive n)) =
  match positive {
    True ↦ line_at_printable (bytes_to_list (errno_block n)) (block_line n);
    False ↦ Proved
  }

theorem or_unknown_printable
      (n : Int) (line : List UInt8)
    : IsTrue (all_printable line) → IsTrue (printable_line (or_unknown n line)) =
  match line {
    Nil ↦ λh. words_printable (bytes_concat unknown_prefix (signed n (leq_int (0 : Int) n)));
    Cons b rest ↦ λh. h
  }

theorem words_printable (b : Bytes) : IsTrue (printable_line (words b)) =
  or_mark_printable (first_line (bytes_to_list b)) (first_line_printable (bytes_to_list b))

theorem or_mark_printable
      (xs : List UInt8)
    : IsTrue (all_printable xs) → IsTrue (printable_line (or_mark xs)) =
  match xs {
    Nil ↦ λh. Proved;
    Cons b rest ↦ λh. h
  }

theorem pick_printable
      (yes : Bool)
      (xs : List UInt8)
      (ys : List UInt8)
      (hx : IsTrue (all_printable xs))
      (hy : IsTrue (all_printable ys))
    : IsTrue (all_printable (pick yes xs ys)) =
  match yes {
    True ↦ hx;
    False ↦ hy
  }

theorem line_at_printable (xs : List UInt8) (n : Int) : IsTrue (all_printable (line_at xs n)) =
  match xs {
    Nil ↦ Proved;
    Cons b rest ↦
      pick_printable
        (eq_int n 1)
        (first_line (Cons UInt8 b rest))
        (line_at rest (after_octet n (is_newline b)))
        (first_line_printable (Cons UInt8 b rest))
        (line_at_printable rest (after_octet n (is_newline b)))
  }

theorem first_line_printable (xs : List UInt8) : IsTrue (all_printable (first_line xs)) =
  match xs {
    Nil ↦ Proved;
    Cons b rest ↦
      pick_printable
        (is_newline b)
        (Nil UInt8)
        (Cons UInt8 (guarded b (is_printable b)) (first_line rest))
        Proved
        ((proof intro for bool_and)
          (is_printable (guarded b (is_printable b)))
          (all_printable (first_line rest))
          (guarded_printable b (is_printable b) Refl)
          (first_line_printable rest))
  }

theorem guarded_printable
      (b : UInt8) (yes : Bool)
    : Equal Bool (is_printable b) yes → IsTrue (is_printable (guarded b yes)) =
  match yes {
    True ↦ λh. h;
    False ↦ λh. Proved
  }
```

## Design notes

The fixed Linux generic errno table is kept in nine `Bytes` blocks. A
line is addressed by position within its block; the empty lines for 41
and 58 preserve the later positions. Bytes blocks avoid the native
lowering obstacles of a list of strings. The `line_at` and `first_line`
branches match directly so the interpreter does not do work in an
unselected branch. Zero uses `Unknown error 0` because the host also
uses it for failures with no OS code. The range of exact decimal text
and the limits of host classification are in the chapter.

## References

- [Host error text](../../../../spec/50-stdlib/95-error-text.md)
- [Errno text vectors](../../../../conformance/stdlib/system/seed-error-text.md)
- [Bytes structural view](../../../../spec/10-kernel/18a-primitive-registry.md)

## Trust & derivation

The table records glibc 2.41 C-locale outputs observed on Linux x86-64;
no libc source was used. The computation uses the first-party ruled
prototype, the catalog's newline and decimal helpers, and the existing
byte-list view. The printable law uses `list_bytes_roundtrip`; the
remaining proofs split on the selected line or transport equality.
The package adds no trusted declarations. In particular, it neither
imports a host `strerror` operation nor adds integer lowering for native
clients.
