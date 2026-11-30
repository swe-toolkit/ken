# ProcessInput argument-vector conformance

Format: `../../README.md`.
Spec: `spec/30-surface/33-declarations.md` §3.2.1. The distinction from a
child process's caller-supplied `argv[0]` is in
`spec/30-surface/38-ffi-io.md` §1.11.1.

These are authored expectations, not seed-runner execution. No tests, official
conformance execution, CI, publication or landing are claimed.

## surface/ffi-io/process-input-arguments-exclude-program-name

- promise class: durable invariant.
- spec: `spec/30-surface/33-declarations.md` §3.2.1.
- given: Use one checked `main` probe whose `HostIO` result is
  `ExitCode.Success` exactly when its `ProcessInput.arguments` has length 2,
  element 0 is raw byte string `a` (`0x61`), and element 1 is raw byte string
  `b` (`0x62`); otherwise its result is `ExitCode.Failure`. Run the same
  source with `ken run f.ken -- a b` and as a native artifact launched as
  `prog a b`. Keep the source, argument bytes, environment and working
  directory fixed; `prog` is distinct from `a` and `b`.
- expect: both invocations supply exactly `[a, b]` to `main` and have result
  `ExitCode.Success`. Neither the script path `f.ken` nor the native program
  name `prog` is an element of `ProcessInput.arguments`.
- control: the exact-length and ordered-value predicate returns
  `ExitCode.Failure` for a list containing `prog` or the swapped list
  `[b, a]`. The `ken run` invocation is the positive control for the same
  source and arguments.
- why: the program-name distinction is observable in the native lane: including
  `prog` makes the list length 3 and fails the probe. This checks the running
  program's own entry input, not the separate child launch vector whose first
  caller-supplied entry is `argv[0]` under §1.11.1.

## surface/ffi-io/process-input-empty-arguments

- promise class: durable invariant.
- spec: `spec/30-surface/33-declarations.md` §3.2.1.
- given: Use a checked `main` probe whose `HostIO` result is
  `ExitCode.Success` exactly when `ProcessInput.arguments` is empty;
  otherwise its result is `ExitCode.Failure`. Run it as `ken run f.ken` and
  as a native artifact launched as `prog` with no arguments after its
  program name. Also use a host-launch fixture that invokes native `main`
  with no argument vector (`argc = 0`).
- expect: all three entries supply an empty argument list and have result
  `ExitCode.Success`.
- control: run the same empty-list probe with one argument after the program
  name in each lane; each list is nonempty and its result is
  `ExitCode.Failure`.
- why: this covers the ordinary no-argument launch and the specified
  empty-vector boundary. If the native starter includes `argv[0]`, the
  `prog` launch supplies `[prog]` and fails the empty-list probe.

Clean-room provenance: no external references were consulted. These cases are
grounded in the approved §3.2.1 contract, Architect AC-0 ruling
`evt_20jpr7kyrs6dk`, and first-principles behavior. The `spawn_plan` clause is
cited only to keep the child launch vector distinct from this entry's
`ProcessInput.arguments`.
