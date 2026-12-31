# System.Resource

`System.Resource` is the checked bracket over the runtime's generation-checked
filesystem resource table. Resource handles are ordinary copyable Ken values:
Ken does not make them affine. Liveness is runtime-enforced and Ward-checked.
An escaped copy is legal, but after its bracket settles every later use
returns `ResourceError.Closed`; insufficient rights return `RightNotHeld`. A
live token whose acquiring authority lineage has been revoked instead
returns the canonical `Revoked` identity through the resource error's
host-I/O arm before backend access; revocation never prevents settlement.
The bracket settles on normal return, returned error, and a controlled
runtime trap. Trap-primary/cleanup-secondary ordering is currently exercised
by a private caller-controlled runtime fixture; Ken has no checked-source
controlled-trap producer yet, so public checked-Ken reachability of that face
is deferred. The guarantee excludes external process destruction, abort,
fatal signal, and machine failure.

`withResource` is the only way to open a file by its path. `withStandardStream`
holds a file that the program already has: the one behind standard input, output
or error. The checked
prelude acquisition, after-open, release, and settlement equations describe
the bracket's internal steps, including the Buffer and Mapping brackets.
The resource-law and write-all tests verify these as checked implementation
equations. Their statements name private helpers such as `release_if_live`
and `resource_settle_result_for`, so a Strict client cannot state them as
package laws. An acquisition error skips the body; success runs the body
and settles the resource. A body error and a release error remain distinct.
`release` is deliberately non-idempotent; an early release invalidates every
copy, while the bracket's private finalizer treats the resulting
`ResourceError.Closed` as already settled rather than closing the OS resource
twice.

```ken
import Capability.Process.Exit (host_bind, host_pure)

export resourceMetadata,
  ResourceBodyResult,
  ResourceBodyOk,
  ResourceBodyErr,
  ResourceBracketResult,
  ResourceBracketOk,
  ResourceBracketBodyError,
  ResourceBracketReleaseError,
  ResourceBracketBodyAndReleaseError,
  withResource,
  withStandardStream,
  withBuffer,
  withMapping,
  release,
  ResourceReleased,
  ResourceUnreleased,
  ResourceNoValue

fn resource_body_success (e : Type) (a : Type) (value : a) : ResourceBodyResult e a =
  ResourceBodyOk e a value

fn resource_body_failure (e : Type) (a : Type) (error : e) : ResourceBodyResult e a =
  ResourceBodyErr e a error

fn resource_bracket_succeeded
      (e : Type) (a : Type) (outcome : ResourceBracketResult e a)
    : Bool =
  match outcome {
    ResourceBracketOk value ↦ True;
    ResourceBracketBodyError error ↦ False;
    ResourceBracketReleaseError error ↦ False;
    ResourceBracketBodyAndReleaseError body_error release_error ↦ False
  }
```

## Using it

Use `withResource` to acquire and settle a filesystem resource. A copy kept
past the bracket's settlement cannot revive the handle: a later use reports
`ResourceError.Closed`. That qualified constructor spelling distinguishes the
error from an unqualified name, which is not available in a Strict client.

## Holding a standard stream

`withStandardStream a e r stream body` gives `body` the open file that `stream`
stands for. `resourceMetadata` then says what it is: a file, a pipe or a terminal,
and its size, device and inode. The host fixes the rights of the handle:

| Stream | What the handle allows |
|---|---|
| `ConsoleStream.Stdin` | reading, and describing |
| `ConsoleStream.Stdout`, `ConsoleStream.Stderr` | describing only |

- **No capability is needed.** The caller of the program handed the file over. The
  handle has no path, and it never writes, resizes or lists. The row still names
  `Console`, so a reader sees that the program looks at a stream.
- **A read at an offset leaves the stream's position alone,** so `read` goes on
  where it was. The offset counts from the start of the file, not from that
  position: it also reaches what an earlier reader has already taken.
- **Only a file has offsets.** A pipe, a socket and a terminal answer a read at an
  offset with `ResourceHostIO` and "Illegal seek", number 29. `readNext` reads them,
  and a file as well.
- **`readNext` shares the stream's position.** It goes on where `read` stopped, and
  the other way round.
- **The bracket closes its own handle,** not the stream. A closed stream is
  `/dev/null`.

## Keeping a body's value when the release fails

A bracket whose body succeeded and whose release failed keeps only the release
error. The body's value is gone. A bracket keeps a body's error beside a release
error, so a body whose value must survive hands it over as an error.

`resource_as_error` runs an action and does that. `resource_bracket_end` reads
the bracket's result back, and there are three cases:

- `ResourceReleased value`: the body gave `value`, and the resource was released.
- `ResourceUnreleased value error`: the body gave `value`, and the release failed.
- `ResourceNoValue error`: the release failed, and the body's value is lost. A
  body made by `resource_as_error` never leads here, because it never succeeds in
  the bracket's sense.

There is one law for each arm.

```ken
pub fn resource_as_error
      (a : Auth) (r : Type) (action : HostIO a r)
    : HostIO a (ResourceBodyResult r r) =
  host_bind
    a
    r
    (ResourceBodyResult r r)
    action
    (λvalue. host_pure a (ResourceBodyResult r r) (ResourceBodyErr r r value))

pub data ResourceEnd r =
  ResourceReleased r
  | ResourceUnreleased r ResourceError
  | ResourceNoValue ResourceError

pub fn resource_bracket_end (r : Type) (bracket : ResourceBracketResult r r) : ResourceEnd r =
  match bracket {
    ResourceBracketOk value ↦ ResourceReleased r value;
    ResourceBracketBodyError value ↦ ResourceReleased r value;
    ResourceBracketReleaseError error ↦ ResourceNoValue r error;
    ResourceBracketBodyAndReleaseError value error ↦ ResourceUnreleased r value error
  }

pub theorem resource_as_error_keeps_value
      (a : Auth) (r : Type) (value : r)
    : Equal
        (HostIO a (ResourceBodyResult r r))
        (resource_as_error a r (host_pure a r value))
        (host_pure a (ResourceBodyResult r r) (ResourceBodyErr r r value)) =
  Refl

pub theorem resource_bracket_end_ok
      (r : Type) (value : r)
    : Equal
        (ResourceEnd r)
        (resource_bracket_end r (ResourceBracketOk r r value))
        (ResourceReleased r value) =
  Refl

pub theorem resource_bracket_end_body_error
      (r : Type) (value : r)
    : Equal
        (ResourceEnd r)
        (resource_bracket_end r (ResourceBracketBodyError r r value))
        (ResourceReleased r value) =
  Refl

pub theorem resource_bracket_end_release_error
      (r : Type) (error : ResourceError)
    : Equal
        (ResourceEnd r)
        (resource_bracket_end r (ResourceBracketReleaseError r r error))
        (ResourceNoValue r error) =
  Refl

pub theorem resource_bracket_end_both_errors
      (r : Type) (value : r) (error : ResourceError)
    : Equal
        (ResourceEnd r)
        (resource_bracket_end r (ResourceBracketBodyAndReleaseError r r value error))
        (ResourceUnreleased r value error) =
  Refl
```
