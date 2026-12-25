# Host error text

`Capability.System.ErrorText` supplies the reason bytes for diagnostics
that report a host error. It performs no I/O. Apart from the lost-output
text in §6, it leaves diagnostic layout to the caller. It is distinct from
`Capability.Filesystem.Errors`, which names constructors rather than giving
reasons for people to read.

## 1. Interface

```ken
pub fn io_error_text (e : IOError) : Bytes
pub fn errno_text (n : Int) : Bytes
pub fn io_error_errno (e : IOError) : Option Int
pub fn errno_listed (n : Int) : Bool
pub fn unknown_errno_text (n : Int) : Bytes
pub fn printable_line (xs : List UInt8) : Bool
pub fn all_printable (xs : List UInt8) : Bool
pub fn is_printable (b : UInt8) : Bool
```

`io_error_text` takes the `IOError` already delivered to the caller. Use
`errno_text` when the caller has the number itself. The table is fixed;
neither function calls `strerror`, inspects the current locale, appends a
terminator, nor adds a utility name, filename, colon, or final LF.

## 2. Named causes and bare numbers

For each named cause in the following table, `io_error_errno` returns
`Some Int` with the canonical number shown. `io_error_text` then returns
`errno_text` at that number. For `Other n`, `io_error_errno` returns
`Some Int n` without changing the number.

| Cause | Canonical errno | Bytes |
| --- | ---: | --- |
| `NotFound` | 2 | `No such file or directory` |
| `PermissionDenied` | 13 | `Permission denied` |
| `BrokenPipe` | 32 | `Broken pipe` |
| `Interrupted` | 4 | `Interrupted system call` |
| `AlreadyExists` | 17 | `File exists` |
| `InvalidInput` | 22 | `Invalid argument` |
| `IsDirectory` | 21 | `Is a directory` |
| `NotDirectory` | 20 | `Not a directory` |
| `NotEmpty` | 39 | `Directory not empty` |
| `Unsupported` | 95 | `Operation not supported` |

`CapabilityDenied` and `Revoked` have no canonical errno. For these,
`io_error_errno` returns `None Int`, and `io_error_text` returns
`Capability denied` and `Capability revoked`, respectively.

`errno_listed` is true for 1 through 133 inclusive, except 41 and 58.
For these 131 numbers `errno_text` gives the glibc 2.41 C-locale
spellings recorded in the [errno table seed][seed]. The numbers are for
Linux x86-64 and other Linux targets using that same generic errno table.
The result does not adapt to a different target's assignments or locale.

For every unlisted number, `errno_text` returns `unknown_errno_text`.
This is `Unknown error ` followed by the exact decimal spelling of the
number. Use
[`render_decimal`](59-parsing-syntax-diagnostics.md#10-decimal-rendering)
on its magnitude and prepend a minus sign if the number is negative.
Zero is deliberately `Unknown error 0`, not `Success`: the host also
supplies `Other 0` for a failure without an OS error number. There is no
such override for other unlisted C `int` values.

## 3. Host boundary

These functions cannot recover a code that the host has already
classified as a named cause. For instance, `ENOSYS` arrives as
`Unsupported` rather than `Other 38`; the latter would give `Function not
implemented`. Linux errno 1 (`EPERM`) is not merged: it arrives as
`Other 1` and gives `Operation not permitted`
([38 §1.8](../30-surface/38-ffi-io.md)). This contract does not change the
host's classification or the propagation of the payload in `Other`.

`is_printable` is true for bytes 32 through 126 inclusive. `all_printable`
is true when every byte satisfies `is_printable`, including on the empty
list. `printable_line` requires both a nonempty list and `all_printable`.
In particular it rules out LF, CR, and NUL. The package checks the bytes
it selects and replaces an out-of-range byte of a line with `?`; this
protects the printable property, not the correctness of a table entry.

## 4. Completion laws

```ken
pub theorem io_error_text_errno (e : IOError) (n : Int)
      (h : Equal (Option Int) (io_error_errno e) (Some Int n))
  : Equal Bytes (io_error_text e) (errno_text n)

pub theorem errno_text_unlisted (n : Int)
      (h : Equal Bool (errno_listed n) False)
  : Equal Bytes (errno_text n) (unknown_errno_text n)

pub theorem io_error_text_printable (e : IOError)
  : IsTrue (printable_line (bytes_to_list (io_error_text e)))
```

- `io_error_text_errno` lets tools use the same reason for a host
  classification and its canonical numeric code. For example,
  `io_error_text IOError.NotFound` and `io_error_text (IOError.Other 2)`
  give the same bytes.
- `errno_text_unlisted` lets a tool with a bare errno use the same
  fallback as a tool with `Other n`.
- `io_error_text_printable` lets a tool put the reason in one diagnostic
  line without escaping it, including for every `Other n`.

The laws do not establish the contents of the errno table. The seed
checks those bytes position by position. The [checked package][package]
uses the existing `Bytes` view of [§18a](../10-kernel/18a-primitive-registry.md).
This package adds no native lowering; a native client needs the compiler
support for the integer division used by `render_decimal`.

## 5. Host cause of a resource error

```ken
pub fn resource_io_error (e : ResourceError) : Option IOError
```

For `ResourceHostIO cause` and `ReleaseFailed _ _ cause`, the function
returns `Some IOError cause` with the payload unchanged. For every other
constructor it returns `None IOError`. The match names each constructor
explicitly: adding a constructor requires a new arm.

This operation neither performs I/O nor renders text. A caller can use
`io_error_text` on a present cause and choose its own wording when the
result is `None`.

## 6. Reporting lost standard output

```ken
pub data LostOutput = NoneLost | LostWithReason IOError | LostWithoutReason
pub fn after_write (written : Result IOError Unit) (output : LostOutput)
  : LostOutput
pub fn after_message (output : LostOutput) : LostOutput
pub fn write_error_text (output : LostOutput) : Option Bytes
```

Start with `NoneLost`. In event order, apply `after_write` to the result of
each line write to standard output and `after_message` for each diagnostic
message on standard error. A failed write records
`LostWithReason cause` with that write's `IOError`, whatever the previous
state. A successful write leaves the state unchanged. A message changes
`LostWithReason cause` to `LostWithoutReason` and leaves the other two
states unchanged.

Use `write_error_text` once, at the end of the run. It returns `None Bytes`
if no line was lost. With a retained cause it returns `Some Bytes` of
`write error: ` followed by `io_error_text cause`. If a message on standard
error followed the last lost line, it returns `Some Bytes` of `write error`
with no reason. A later lost line supplies a new cause. This order follows
observations of GNU coreutils 9.7. The caller adds any tool name and final
LF, performs the writes, and chooses the exit status.

### Completion laws

```ken
pub theorem message_drops_reason (cause : IOError) (output : LostOutput)
  : Equal LostOutput
      (after_message (after_write (Err IOError Unit cause) output))
      LostWithoutReason

pub theorem later_loss_restores_reason (cause : IOError) (output : LostOutput)
  : Equal LostOutput
      (after_write (Err IOError Unit cause) (after_message output))
      (LostWithReason cause)

pub theorem message_loses_nothing
  : Equal LostOutput (after_message NoneLost) NoneLost

pub theorem good_write_changes_nothing (done : Unit) (output : LostOutput)
  : Equal LostOutput (after_write (Ok IOError Unit done) output) output
```

- `message_drops_reason` lets a tool omit the reason after a later message.
- `later_loss_restores_reason` lets a tool report the new cause when another
  line is lost after a message.
- `message_loses_nothing` lets a tool issue a message without recording a
  loss when no output was lost.
- `good_write_changes_nothing` lets a tool continue writing after a failure
  without letting a successful write hide or change the recorded loss.

[package]: ../../catalog/packages/Capability/System/ErrorText.ken.md
[seed]: ../../conformance/stdlib/system/seed-error-text.md
