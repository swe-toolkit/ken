# Host niceness — seed cases

Format: `../../README.md`.
Spec: `spec/30-surface/38-ffi-io.md` §§1.8, 1.11.5, and 1.17;
`spec/60-security/62-authority.md` §§1 and 4.
Exact Spec child: `d5b73734c65ccffe51f55965a54b5ee881a37f3d`.
Architect ruling: `evt_6nez71zg5a86c` §§2, 3, and 6.
Spec-author handoff: `evt_76ne09msm5gfs`.

These are authored acceptance expectations, not execution evidence. No
Ken-check, test, build, official conformance-runner result, CI, or landing
is claimed. Provenance is first-party: the cited Ken spec, Architect
ruling, and Spec handoff. No external references or `local/refs` were
consulted; there was no reference contact.

## Fixture

Run the surface cases in both the checked interpreter and the native lane.
Source clients import `niceness` from `Capability.System.Host` and
`change_niceness` from `Capability.Process.Child`. Compare each lane's
observations against its own fixture inputs, not against an absolute
niceness value from a different host run. The host-boundary rows below
supply raw host results to the actual operation and observe the public Ken
result; they do not supply a constructed Ken reply.

For state-change rows, use an unprivileged Linux process without the
privilege to lower its numeric niceness, with `RLIMIT_NICE` set to zero.
Use the existing grant, attenuated-Cap, and host-managed revocation
fixtures from `seed-spawn-plan-wait.md`; do not invent a public Cap
constructor or a Ken-callable `revoke`. Child-process cases also declare
`FS FullAccess` for the absolute-path fixture. A client calling both niceness
operations declares both `Process` and `System` in its effect row. The
harness records its initial value `b` and starts each lane's program at
`n = min(19, b + 4)` in `pre_exec`. The program reads `n` with `niceness`
before changing it. Keep a test executable that reports its own niceness
from inside the child process, not a system utility; use readiness and
release markers rather than a sleep to hold it across the parent operation.

Every reading of the Ken program's value is an in-program `niceness` call.
The child fixture reports its own value from inside that child. Do not use
`ps` or `/proc/PID/stat` for the `ken` process as an oracle: Linux niceness
is per thread, and the interpreter's host-operation thread can differ from
the process's first thread. If the state fixture starts at 19, record that
as a gap: positive changes cannot distinguish a changed value from no
change there.

## Read and effect boundary

### surface/ffi-io/niceness-read-is-a-fresh-system-fact

- promise class: durable host-behavior invariant.
- spec: §1.8(4) and §1.17.
- given: Call `niceness` in a client with `visits [System]` and no Process
  grant. At the host-return seam, first supply `-1` with `EACCES`; on the
  next call return `-1` without changing `errno`, then return `6` with
  `errno` zero. Supply `-1` with `EPERM` on another call, then the valid
  values `-20` and `19` with `errno` zero, followed by `-21` and `20`
  with `errno` zero. Also check an otherwise identical client whose
  declared effect row omits `System`.
- expect: The first call returns `Err IOError.PermissionDenied`; the next
  returns `Ok -1` despite the stale `errno`, then `Ok 6`. The `EPERM`
  call returns `Err (IOError.Other 1)`, the in-range values return `Ok`,
  and each out-of-range value returns `Err IOError.Unsupported`. Each
  result is for that call, not a cached earlier answer. The `[System]`
  client accepts without a Cap argument; the empty-row client rejects
  statically with `EFFECT-ESCAPE` naming `System`.
- controls: The valid `-1` after the EACCES call proves that stale `errno`
  does not turn it into an error. `EACCES` and `EPERM` have different
  specified errors. `-20` and `19` are the inclusive in-range controls for
  the out-of-range values.
- why: `getpriority` can return `-1` as a valid niceness. The error is
  determined by `errno`, not by the value alone; a system error is not a
  fabricated value or a partial `Ok` answer.

## Changing niceness

### surface/ffi-io/change-niceness-adds-and-affects-only-later-children

- promise class: durable host-behavior invariant.
- spec: §1.11.5 and §1.17.
- given: In each lane, use a declared Process grant with EXECUTE and the
  effect row `[Process, System]`. Start one child and hold it before its
  own niceness read. In the parent, call `change_niceness 3` twice and
  read with `niceness` after each call. Release the first child after both
  changes, then start a second child and have it report its own niceness.
- expect: Both changes return `Ok Unit`. The parent reads
  `min(19, n + 3)` and then `min(19, n + 6)`. The child already running
  across the changes reports its value from when it started, `n`; the
  child started afterwards reports `min(19, n + 6)`. An otherwise
  identical client that removes `Process` while retaining `System`
  rejects statically with `EFFECT-ESCAPE` naming `Process`.
- controls: When `n` is below 16, the reads distinguish adding each
  change from setting niceness to the change argument or treating the
  operation as idempotent. The held child and the later child distinguish
  the value of the calling thread from what a new child inherits.
- gap: If `n` is 16 or greater, the second positive change saturates at
  19 and cannot distinguish repeated addition from an idempotent result.
  If `n` is 19, neither the changes nor inheritance can be distinguished
  by their values. Report these fixture gaps instead of claiming those
  observations discriminate.
- why: Each call adds to the current niceness and cuts at 19. It changes
  the calling program's thread, not a child that was already running.

### surface/ffi-io/change-niceness-clamps-values-and-preserves-sign

- promise class: durable host-behavior invariant.
- spec: §1.11.5.
- given: Use fresh runs under the unprivileged fixture, with effect row
  `[Process, System]` and a starting value `n` below 19 and above -20.
  In separate positive runs, call `change_niceness 100` and
  `change_niceness 2^200`. In paired runs from the same `n`, call
  `change_niceness (-2^200)` and `change_niceness 2^200`. Also call
  `change_niceness (-1)` in a fresh run. In a separate privileged
  fixture that permits lowering niceness to -20, start above -20 and call
  `change_niceness (-100)`.
- expect: The unprivileged positive calls return `Ok Unit` and an
  in-program read returns 19. The negative `-1` and `-2^200` calls return
  `Err (ResourceHostIO IOError.PermissionDenied)` and a following
  in-program read remains `n`. The privileged `-100` call returns
  `Ok Unit` and a following read returns -20.
- controls: The large negative/positive pair differs only by sign. The
  positive member succeeds at 19; the negative member preserves the old
  value and reports the host denial. The `100` case controls the large
  positive value with a smaller out-of-range magnitude.
- why: Every `Int` reaches the operation, its sum is cut to -20 through
  19 before the host operation, and Linux can refuse a move to a lower
  numeric niceness for this unprivileged fixture.

### surface/ffi-io/change-niceness-requires-execute-and-live-grant

- promise class: durable authority invariant.
- spec: §1.11.5; `62 §§1, 4`.
- given: Keep the process fixture, starting value and call fixed across
  separate runs. Start below 16 so the positive control's change is
  observable. Use effect row `[Process, System]` and an authorized
  Process Cap with EXECUTE as the positive control; an otherwise valid
  attenuated Cap without EXECUTE; and a valid EXECUTE grant that the
  harness revokes before the operation is admitted. Read `niceness`
  before and after each attempted change. The harness performs revocation
  as host management, not as a Ken call.
- expect: The positive control's `change_niceness 3` returns `Ok Unit`
  and changes the in-program reading. The cap without EXECUTE returns
  `Err (ResourceHostIO IOError.CapabilityDenied)`; the revoked grant
  returns `Err (ResourceHostIO IOError.Revoked)`. Both failed cases leave
  the reading unchanged and make no niceness change.
- controls: The positive control has the same input and effect row with a
  live, sufficiently-righted grant. The two denials are tested separately;
  a refusal from either one is not evidence for the other.
- why: `change_niceness` requires EXECUTE on a declared Process grant,
  and revocation before admission blocks the operation without changing
  process state. The `niceness` read itself needs no Process capability.

### surface/ffi-io/change-niceness-zero-still-observes-host-error

- promise class: durable host-error invariant.
- spec: §1.8(4) and §1.11.5.
- given: In separate fresh runs with effect row `[Process, System]` and
  a valid EXECUTE grant, arrange for the host operation to return
  `EACCES`. Call `change_niceness 0` in one run and
  `change_niceness 1` in the other. In both, read the current niceness
  before and after the call. Keep `niceness` itself available.
- expect: Both calls return
  `Err (ResourceHostIO IOError.PermissionDenied)` and leave the value
  unchanged. They are operation results, not a terminal failure or a
  `ProcessOperation` result.
- controls: The denied `1` call proves the host denial fixture is active.
  If the zero change skips the host operation, it returns `Ok Unit`
  instead of the expected denial.
- why: A zero change still makes the host operation. EACCES maps to
  `IOError.PermissionDenied` inside the `ResourceHostIO` result.

## Provenance and evidence boundary

The seed is grounded in the exact Spec child and the first-party ruling and
handoff cited above. It does not assert syscall numbers, wire tags, internal
resource representation, or a `ProcessOperation` case. The observations
are authored expectations; no execution, build, mutation run, or test result
is claimed.
