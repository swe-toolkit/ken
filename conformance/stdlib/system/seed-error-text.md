# Host error text conformance seed

[§95](../../../spec/50-stdlib/95-error-text.md) fixes the `io_error_text`
reason bytes and §6's lost-output text. The results below omit the tool name
and final LF, and contain no final NUL.

## stdlib/system/error-text-named-causes

- spec: §95.2.
- promise: exact named-cause text.
- given: Pass each `IOError` constructor below to `io_error_text`.
- expect: Exactly the bytes shown. For the ten errno-bearing causes,
  `errno_text` at the canonical number and `io_error_text (Other n)` also
  return those bytes.
- why: `NotDirectory` and `IsDirectory` differ, even though both are
  related to directory operations. The capability causes have no errno.

| Cause | Canonical errno | Result |
| --- | ---: | --- |
| `NotFound` | 2 | `b"No such file or directory"` |
| `PermissionDenied` | 13 | `b"Permission denied"` |
| `BrokenPipe` | 32 | `b"Broken pipe"` |
| `Interrupted` | 4 | `b"Interrupted system call"` |
| `AlreadyExists` | 17 | `b"File exists"` |
| `InvalidInput` | 22 | `b"Invalid argument"` |
| `IsDirectory` | 21 | `b"Is a directory"` |
| `NotDirectory` | 20 | `b"Not a directory"` |
| `NotEmpty` | 39 | `b"Directory not empty"` |
| `Unsupported` | 95 | `b"Operation not supported"` |
| `CapabilityDenied` | None | `b"Capability denied"` |
| `Revoked` | None | `b"Capability revoked"` |

## stdlib/system/error-text-errno-table

- spec: §95.2.
- promise: exact Linux generic errno table, pinned position by position.
- given: Each `Int` below, passed to `errno_text` and as `IOError.Other`
  to `io_error_text`.
- expect: Both paths return exactly the bytes shown. All numbers in this
  table are listed. Positions 41 and 58 are unlisted, not aliases of
  the following row.
- why: Tests all 131 positive named numbers, including the six host
  cases 5, 24, 28, 30, 36, and 40. A deletion cannot shift later texts
  without a mismatch. An `Other` fallback that ignores errno cannot
  produce `No space left on device` for 28.

| Errno | Symbol | Result |
| ---: | --- | --- |
| 1 | `EPERM` | `b"Operation not permitted"` |
| 2 | `ENOENT` | `b"No such file or directory"` |
| 3 | `ESRCH` | `b"No such process"` |
| 4 | `EINTR` | `b"Interrupted system call"` |
| 5 | `EIO` | `b"Input/output error"` |
| 6 | `ENXIO` | `b"No such device or address"` |
| 7 | `E2BIG` | `b"Argument list too long"` |
| 8 | `ENOEXEC` | `b"Exec format error"` |
| 9 | `EBADF` | `b"Bad file descriptor"` |
| 10 | `ECHILD` | `b"No child processes"` |
| 11 | `EAGAIN` | `b"Resource temporarily unavailable"` |
| 12 | `ENOMEM` | `b"Cannot allocate memory"` |
| 13 | `EACCES` | `b"Permission denied"` |
| 14 | `EFAULT` | `b"Bad address"` |
| 15 | `ENOTBLK` | `b"Block device required"` |
| 16 | `EBUSY` | `b"Device or resource busy"` |
| 17 | `EEXIST` | `b"File exists"` |
| 18 | `EXDEV` | `b"Invalid cross-device link"` |
| 19 | `ENODEV` | `b"No such device"` |
| 20 | `ENOTDIR` | `b"Not a directory"` |
| 21 | `EISDIR` | `b"Is a directory"` |
| 22 | `EINVAL` | `b"Invalid argument"` |
| 23 | `ENFILE` | `b"Too many open files in system"` |
| 24 | `EMFILE` | `b"Too many open files"` |
| 25 | `ENOTTY` | `b"Inappropriate ioctl for device"` |
| 26 | `ETXTBSY` | `b"Text file busy"` |
| 27 | `EFBIG` | `b"File too large"` |
| 28 | `ENOSPC` | `b"No space left on device"` |
| 29 | `ESPIPE` | `b"Illegal seek"` |
| 30 | `EROFS` | `b"Read-only file system"` |
| 31 | `EMLINK` | `b"Too many links"` |
| 32 | `EPIPE` | `b"Broken pipe"` |
| 33 | `EDOM` | `b"Numerical argument out of domain"` |
| 34 | `ERANGE` | `b"Numerical result out of range"` |
| 35 | `EDEADLK` | `b"Resource deadlock avoided"` |
| 36 | `ENAMETOOLONG` | `b"File name too long"` |
| 37 | `ENOLCK` | `b"No locks available"` |
| 38 | `ENOSYS` | `b"Function not implemented"` |
| 39 | `ENOTEMPTY` | `b"Directory not empty"` |
| 40 | `ELOOP` | `b"Too many levels of symbolic links"` |
| 42 | `ENOMSG` | `b"No message of desired type"` |
| 43 | `EIDRM` | `b"Identifier removed"` |
| 44 | `ECHRNG` | `b"Channel number out of range"` |
| 45 | `EL2NSYNC` | `b"Level 2 not synchronized"` |
| 46 | `EL3HLT` | `b"Level 3 halted"` |
| 47 | `EL3RST` | `b"Level 3 reset"` |
| 48 | `ELNRNG` | `b"Link number out of range"` |
| 49 | `EUNATCH` | `b"Protocol driver not attached"` |
| 50 | `ENOCSI` | `b"No CSI structure available"` |
| 51 | `EL2HLT` | `b"Level 2 halted"` |
| 52 | `EBADE` | `b"Invalid exchange"` |
| 53 | `EBADR` | `b"Invalid request descriptor"` |
| 54 | `EXFULL` | `b"Exchange full"` |
| 55 | `ENOANO` | `b"No anode"` |
| 56 | `EBADRQC` | `b"Invalid request code"` |
| 57 | `EBADSLT` | `b"Invalid slot"` |
| 59 | `EBFONT` | `b"Bad font file format"` |
| 60 | `ENOSTR` | `b"Device not a stream"` |
| 61 | `ENODATA` | `b"No data available"` |
| 62 | `ETIME` | `b"Timer expired"` |
| 63 | `ENOSR` | `b"Out of streams resources"` |
| 64 | `ENONET` | `b"Machine is not on the network"` |
| 65 | `ENOPKG` | `b"Package not installed"` |
| 66 | `EREMOTE` | `b"Object is remote"` |
| 67 | `ENOLINK` | `b"Link has been severed"` |
| 68 | `EADV` | `b"Advertise error"` |
| 69 | `ESRMNT` | `b"Srmount error"` |
| 70 | `ECOMM` | `b"Communication error on send"` |
| 71 | `EPROTO` | `b"Protocol error"` |
| 72 | `EMULTIHOP` | `b"Multihop attempted"` |
| 73 | `EDOTDOT` | `b"RFS specific error"` |
| 74 | `EBADMSG` | `b"Bad message"` |
| 75 | `EOVERFLOW` | `b"Value too large for defined data type"` |
| 76 | `ENOTUNIQ` | `b"Name not unique on network"` |
| 77 | `EBADFD` | `b"File descriptor in bad state"` |
| 78 | `EREMCHG` | `b"Remote address changed"` |
| 79 | `ELIBACC` | `b"Can not access a needed shared library"` |
| 80 | `ELIBBAD` | `b"Accessing a corrupted shared library"` |
| 81 | `ELIBSCN` | `b".lib section in a.out corrupted"` |
| 82 | `ELIBMAX` | `b"Attempting to link in too many shared libraries"` |
| 83 | `ELIBEXEC` | `b"Cannot exec a shared library directly"` |
| 84 | `EILSEQ` | `b"Invalid or incomplete multibyte or wide character"` |
| 85 | `ERESTART` | `b"Interrupted system call should be restarted"` |
| 86 | `ESTRPIPE` | `b"Streams pipe error"` |
| 87 | `EUSERS` | `b"Too many users"` |
| 88 | `ENOTSOCK` | `b"Socket operation on non-socket"` |
| 89 | `EDESTADDRREQ` | `b"Destination address required"` |
| 90 | `EMSGSIZE` | `b"Message too long"` |
| 91 | `EPROTOTYPE` | `b"Protocol wrong type for socket"` |
| 92 | `ENOPROTOOPT` | `b"Protocol not available"` |
| 93 | `EPROTONOSUPPORT` | `b"Protocol not supported"` |
| 94 | `ESOCKTNOSUPPORT` | `b"Socket type not supported"` |
| 95 | `EOPNOTSUPP` | `b"Operation not supported"` |
| 96 | `EPFNOSUPPORT` | `b"Protocol family not supported"` |
| 97 | `EAFNOSUPPORT` | `b"Address family not supported by protocol"` |
| 98 | `EADDRINUSE` | `b"Address already in use"` |
| 99 | `EADDRNOTAVAIL` | `b"Cannot assign requested address"` |
| 100 | `ENETDOWN` | `b"Network is down"` |
| 101 | `ENETUNREACH` | `b"Network is unreachable"` |
| 102 | `ENETRESET` | `b"Network dropped connection on reset"` |
| 103 | `ECONNABORTED` | `b"Software caused connection abort"` |
| 104 | `ECONNRESET` | `b"Connection reset by peer"` |
| 105 | `ENOBUFS` | `b"No buffer space available"` |
| 106 | `EISCONN` | `b"Transport endpoint is already connected"` |
| 107 | `ENOTCONN` | `b"Transport endpoint is not connected"` |
| 108 | `ESHUTDOWN` | `b"Cannot send after transport endpoint shutdown"` |
| 109 | `ETOOMANYREFS` | `b"Too many references: cannot splice"` |
| 110 | `ETIMEDOUT` | `b"Connection timed out"` |
| 111 | `ECONNREFUSED` | `b"Connection refused"` |
| 112 | `EHOSTDOWN` | `b"Host is down"` |
| 113 | `EHOSTUNREACH` | `b"No route to host"` |
| 114 | `EALREADY` | `b"Operation already in progress"` |
| 115 | `EINPROGRESS` | `b"Operation now in progress"` |
| 116 | `ESTALE` | `b"Stale file handle"` |
| 117 | `EUCLEAN` | `b"Structure needs cleaning"` |
| 118 | `ENOTNAM` | `b"Not a XENIX named type file"` |
| 119 | `ENAVAIL` | `b"No XENIX semaphores available"` |
| 120 | `EISNAM` | `b"Is a named type file"` |
| 121 | `EREMOTEIO` | `b"Remote I/O error"` |
| 122 | `EDQUOT` | `b"Disk quota exceeded"` |
| 123 | `ENOMEDIUM` | `b"No medium found"` |
| 124 | `EMEDIUMTYPE` | `b"Wrong medium type"` |
| 125 | `ECANCELED` | `b"Operation canceled"` |
| 126 | `ENOKEY` | `b"Required key not available"` |
| 127 | `EKEYEXPIRED` | `b"Key has expired"` |
| 128 | `EKEYREVOKED` | `b"Key has been revoked"` |
| 129 | `EKEYREJECTED` | `b"Key was rejected by service"` |
| 130 | `EOWNERDEAD` | `b"Owner died"` |
| 131 | `ENOTRECOVERABLE` | `b"State not recoverable"` |
| 132 | `ERFKILL` | `b"Operation not possible due to RF-kill"` |
| 133 | `EHWPOISON` | `b"Memory page has hardware error"` |

## stdlib/system/error-text-unlisted

- spec: §95.2; `59 §10`.
- frame: `CAT-DATA-NUMERIC-DECIMAL-PRINTER` (recut).
- promise: exact fallback at the holes, signed host boundaries, and high
  magnitudes.
- promise class: normative compatibility vector.
- given: Each unlisted `Int` below, passed to `errno_text` and as
  `IOError.Other` to `io_error_text`. The high values are pure function
  inputs, not host errno observations.
- expect: Both paths return the bytes shown.
- measured: no execution is claimed for the added high-value rows; their
  expected bytes follow from the contract and arithmetic.
- why: The signed host endpoints keep zero and negative handling distinct.
  The `10^17` and `±2^64` values exercise exact magnitude rendering beyond
  the former bound and isolate sign prefixing.

| Int value | Result |
| ---: | --- |
| 0 | `b"Unknown error 0"` |
| -1 | `b"Unknown error -1"` |
| 41 | `b"Unknown error 41"` |
| 58 | `b"Unknown error 58"` |
| 134 | `b"Unknown error 134"` |
| -2147483648 | `b"Unknown error -2147483648"` |
| 2147483647 | `b"Unknown error 2147483647"` |
| 100000000000000000 (`10^17`) | `b"Unknown error 100000000000000000"` |
| 18446744073709551616 (`2^64`) | `b"Unknown error 18446744073709551616"` |
| -18446744073709551616 (`-2^64`) | `b"Unknown error -18446744073709551616"` |

## stdlib/system/error-text-resource-cause

- spec: §95.5.
- given: Pass each `ResourceError` below to `resource_io_error`. The
  fixture supplies `trace : ResourceTraceIdentity` as an opaque datum; no
  host operation is needed to exercise the match.
- expect: The `Option IOError` shown, including the exact payload of `Some`.
- why: The two cause-carrying cases have distinct payloads. `ReleaseFailed`
  must not drop its cause, and `Closed` must not invent one. The other
  cause-free constructors are checked separately.
- test: `cat_system_error_text::resource_io_error_matches_each_constructor`.

In the table, constructor names in the input column are qualified by
`ResourceError`.

| Input | Result |
| --- | --- |
| `ResourceHostIO (IOError.Other 5)` | `Some IOError (IOError.Other 5)` |
| `Closed` | `None IOError` |
| `MalformedResource` | `None IOError` |
| `RightNotHeld (1 : Int) (2 : Int)` | `None IOError` |
| `ReleaseFailed ResourceKind.FsHandle trace (IOError.Other 28)` | `Some IOError (IOError.Other 28)` |
| `ResourceKindMismatch ResourceKind.FsHandle ResourceKind.Buffer` | `None IOError` |
| `BufferLimit` | `None IOError` |
| `AllocationFailed` | `None IOError` |
| `InvalidOffset` | `None IOError` |
| `InvalidBounds` | `None IOError` |
| `NoProgress` | `None IOError` |
| `MappingLimit` | `None IOError` |

## stdlib/system/lost-output-state-machine

- spec: §95.6 and §95.2.
- promise class: normative compatibility vector.
- given: Start each row from `NoneLost`. Apply the listed events in order;
  `after_write` records one standard-output line result, and `after_message`
  one standard-error diagnostic. Observe the final state and call
  `write_error_text` once.
- expect: the exact final state and `Option Bytes` shown.

| Ordered events from `NoneLost` | Final state | `write_error_text` |
| --- | --- | --- |
| none | `NoneLost` | `None Bytes` |
| `after_message` | `NoneLost` | `None Bytes` |
| `after_write (Ok IOError Unit MkUnit)` | `NoneLost` | `None Bytes` |
| `after_write (Err IOError Unit (IOError.Other 28))` | `LostWithReason (IOError.Other 28)` | `Some Bytes b"write error: No space left on device"` |
| `after_write (Err IOError Unit (IOError.Other 28))` → `after_message` | `LostWithoutReason` | `Some Bytes b"write error"` |
| `after_write (Err IOError Unit (IOError.Other 28))` → `after_message` → `after_message` | `LostWithoutReason` | `Some Bytes b"write error"` |
| `after_write (Err IOError Unit (IOError.Other 28))` → `after_write (Err IOError Unit (IOError.Other 5))` | `LostWithReason (IOError.Other 5)` | `Some Bytes b"write error: Input/output error"` |
| `after_write (Err IOError Unit (IOError.Other 28))` → `after_message` → `after_write (Err IOError Unit (IOError.Other 5))` | `LostWithReason (IOError.Other 5)` | `Some Bytes b"write error: Input/output error"` |
| `after_write (Err IOError Unit (IOError.Other 28))` → `after_write (Ok IOError Unit MkUnit)` | `LostWithReason (IOError.Other 28)` | `Some Bytes b"write error: No space left on device"` |
| `after_write (Err IOError Unit (IOError.Other 28))` → `after_message` → `after_write (Ok IOError Unit MkUnit)` | `LostWithoutReason` | `Some Bytes b"write error"` |

- measured: no compiler execution is claimed; outputs follow from §95.6 and
  the §95.2 vectors for `IOError.Other 28` and `IOError.Other 5`.
- claimed: each event class updates the public record as specified, and the
  end-of-run text distinguishes no loss, a retained reason, and a dropped
  reason.
- gap: these finite histories cover the state/event classes, not every error
  payload or each tool's integration path.
- why: `Other 28` and `Other 5` distinguish a new cause from stale or
  first-failure retention. The no-loss, reason and no-reason outputs distinguish
  the three states; the later-message and successful-write rows pin their
  state-preserving behavior.

## Provenance

The errno rows, except zero, are from direct `strerror` calls to glibc
2.41 on Linux x86-64 with `LC_ALL=C`. Zero is Ken's intentional override:
`strerror(0)` says `Success`, but the host uses `Other 0` for failures
without an OS error number. Capability spellings are Ken-specific.
The observations do not assert that every host operation preserves the
errno through a named `IOError` variant. The added high-magnitude rows are
contract-derived, not GNU observations.
