# Capability.Process.Child

The checked child-process plan, selected pipe operations and wait result are
available through an explicit import, and so is the change of the program's own
niceness, which later children begin with.

## Contents

[Motivation](#motivation), [Definition](#definition), [Using it](#using-it),
[Laws & proofs](#laws--proofs), [Design notes](#design-notes),
[References](#references), [Trust & derivation](#trust--derivation).

## Motivation

A child plan is a pure value until `withChild` acquires a process resource.
The selected public builders, pipe operations, and child signals share one
package home. `ChildExit` remains an always-present scoped checked family, not
an export from this module.

## Definition

```ken
export ChildStdio,
  ChildPipe,
  ChildNull,
  ChildInherit,
  spawn_plan,
  with_environment,
  with_stdin,
  with_stdout,
  withChild,
  wait_child,
  take_stdout,
  read_pipe,
  write_pipe,
  close_pipe_write,
  close_pipe_read,
  SpawnPlan,
  with_stderr,
  take_stdin,
  take_stderr,
  ChildSignal,
  SignalHangup,
  SignalInterrupt,
  SignalQuit,
  SignalKill,
  SignalUser1,
  SignalUser2,
  SignalTerminate,
  SignalContinue,
  signal_child,
  change_niceness
```

## Using it

Import `spawn_plan` and `SpawnPlan` to build and name a plan. `ChildStdio`
selects its streams, including the `with_stderr` setting. `withChild` acquires
the child in a resource bracket; `take_stdin` obtains its writable pipe and
`take_stdout` or `take_stderr` obtains a readable pipe. `read_pipe` transfers
from a readable pipe. `write_pipe` transfers a `BufferSpan` through the
`PipeWrite` returned by `take_stdin`; a short write leaves its suffix for the
caller. `close_pipe_write` sends EOF to a child reading stdin before the
parent waits, and `close_pipe_read` closes a readable end early. The program
still needs the Process and full FS grants required by the
[checked process contract](../../../../spec/30-surface/38-ffi-io.md).

### Ending a child that may be stopped

A signal that ends a child, such as `SignalTerminate`, waits in a child that is
stopped, as by Ctrl-Z. Only `SignalKill` ends it at once. So a program that wants
its child to end sends `SignalContinue` after the signal: a stopped child then
goes on, and the signal reaches it. A child that runs goes on as before, and sees
`SignalContinue` only if it catches that.

### A lower priority for what comes next

`change_niceness` adds a number to the niceness of the program, and every child
that is started afterwards begins with the sum. A higher niceness means that a
program gives way to others, so this is how a program starts another one that
should not hold up the rest of the machine.

```ken example
import Capability.Process.Exit (host_bind)

import Capability.System.Resource (ResourceBodyResult, ResourceBracketResult)

proc with_nicer_child
      (cap : Cap FullAccess)
      (plan : SpawnPlan)
      (body : Resource
        ResourceKind.ChildProcess
        → HostIO
        FullAccess
        (ResourceBodyResult Unit Unit))
    : HostIO FullAccess (Result ResourceError (ResourceBracketResult Unit Unit))
    visits [Process] =
  host_bind
    FullAccess
    (Result ResourceError Unit)
    (Result ResourceError (ResourceBracketResult Unit Unit))
    (change_niceness FullAccess cap (10 : Int))
    (λ_. withChild FullAccess Unit Unit cap plan body)
```

This example starts the child also if the change is refused. A program that
must not run a child at the old priority looks at the answer first.

- **The number is added, not set.** Two changes of 3 add 6.
- **The sum is cut** to the range from -20 to 19. No `Int` is refused for its
  size.
- **Going down can be refused.** On Linux an ordinary user gets
  `Err (ResourceHostIO IOError.PermissionDenied)`, and the niceness stays. Such
  a user cannot take a change upwards back either.
- **A child that runs already keeps its own niceness.** The operation names no
  process and reaches none but this program.
- **The answer has no number.** `niceness` in
  [Capability.System.Host](../System/Host.ken.md) reads the new one.

## Laws & proofs

This package adds no declarations or proofs. The exported plan builders are
checked definitions; runtime process, pipe and lifetime behavior is not a
kernel proof introduced by this export.

## Design notes

`ChildStdio` is exported with all three public cases. `ChildSignal` has eight
cases; `signal_child` uses the held child resource, not a PID or a new grant.
No case stops a child, because a wait for a stopped child may never end.
The private positional plan constructor stays unavailable. `ChildExit` is
already a scoped floor family, so waiting does not give it a second package
identity.

`change_niceness` takes the capability, with the right that starts programs. The
niceness belongs to the whole program, and an ordinary user cannot lower it
again. So a function without a capability must not be able to slow the program
down for good. The change matters most to the children, and a program that starts
none has little use for it.

The change is cut to a size of 39 before the host is asked. That goes from any
niceness to either end of the range, so nothing is lost, and a number of any
length keeps its sign.

## References

[Ken's child-process contract](../../../../spec/30-surface/38-ffi-io.md)
sets the plan, capability, pipe-operation and niceness behavior.
[setpriority(2)](https://man7.org/linux/man-pages/man2/setpriority.2.html), the
Linux man-pages project, is the system call that changes the niceness.

## Trust & derivation

The exports reuse exact checked pre-source identities and add no postulate,
primitive or trusted-base entry. Executing a child retains the existing
runtime authority boundary and its explicit Process grant.
