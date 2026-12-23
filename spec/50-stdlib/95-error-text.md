# Host error text

`Capability.System.ErrorText` supplies the reason bytes for diagnostics
that report a host error. It performs no I/O and does not lay out the
rest of a diagnostic. It is distinct from `Capability.Filesystem.Errors`,
which names constructors rather than giving reasons for people to read.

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

For an unlisted number, `errno_text` returns `unknown_errno_text`. This
is `Unknown error ` followed by the number in decimal, with a leading
minus for a negative number, when its magnitude is below 10^16. This
range is the supported domain of `Capability.Parsing.Numeric.render_decimal`
and includes the full signed 32-bit host payload range. Beyond it, the
function still returns nonempty printable bytes; no exact decimal
spelling is specified. Zero is deliberately `Unknown error 0`, not
`Success`: the host also supplies `Other 0` for a failure without an OS
error number. There is no such override for other unlisted C `int` values.

## 3. Host boundary

These functions cannot recover a code that the host has already
classified as a named cause. For instance, Linux errno 1 (`EPERM`) can
arrive as `PermissionDenied`, yielding `Permission denied` rather than
its bare-errno text `Operation not permitted`. Similarly `ENOSYS` can
arrive as `Unsupported` rather than `Other 38`; the latter would give
`Function not implemented`. These distinctions matter to a tool reporting
an operation such as `chmod`. This contract does not change the host's
classification or the propagation of the payload in `Other`.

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
  line without escaping it. This law also applies to `Other n` outside
  the exact decimal range.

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

[package]: ../../catalog/packages/Capability/System/ErrorText.ken.md
[seed]: ../../conformance/stdlib/system/seed-error-text.md
