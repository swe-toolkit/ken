# Runtime faults in strict positions

Run each program separately, first with the reference interpreter and then
as a native executable on a backend that supports `div_int`. Run each again
with only the divisor changed to `2` as a non-faulting control. Only the
third program requests an effect. Native build success alone is not a verdict.

The observation is a runtime division-by-zero fault versus normal completion,
not the diagnostic wording or an exit number shared by both lanes. A build
refusal or an unrelated trap does not satisfy any fault row.

## runtime/evaluation/unread-strict-division-faults

- spec: `42 §2` (strict positions), `45 §4` (differential equivalence),
  `18a §5.2` (`div_int`)
- given: a `let` initializer divides by zero; the body does not read it.

```ken
program capabilities FS APartial

import Capability.Process.Exit (host_pure)

fn main (_input : ProcessInput) (_caps : ProgramCaps APartial) : HostIO APartial ExitCode =
  let quotient = div_int 6 0 in host_pure APartial ExitCode ExitCode.Success
```

- expect: **both lanes fault at runtime** on the zero divisor. Neither
  completes normally. With divisor `2`, both complete successfully.
- why: the `let` initializer is strict, so it faults before its body even
  though the result is unread. Substituting the body alone would complete
  successfully on the zero row and fail this case.

## runtime/evaluation/read-strict-division-faults

- spec: same as `unread-strict-division-faults`; also `18a §5.4` for
  `eq_int 3 3` in the nonzero control.
- given: the same initializer, now used to select the exit result.

```ken
program capabilities FS APartial

import Capability.Process.Exit (host_pure)

fn main (_input : ProcessInput) (_caps : ProgramCaps APartial) : HostIO APartial ExitCode =
  let quotient =
    div_int 6 0
  in
    match eq_int quotient 3 {
      True ↦ host_pure APartial ExitCode ExitCode.Success;
      False ↦ host_pure APartial ExitCode (ExitCode.Failure 2)
    }
```

- expect: **both lanes fault at runtime** on the zero divisor, before either
  arm is selected. With divisor `2`, the quotient is `3` and both complete
  successfully via the `True` arm.
- why: reading the result changes neither the strict position nor the fault.
  The twin separates a defect that discards unread computation from a defect
  in division itself.

## runtime/evaluation/strict-fault-precedes-later-effect

- spec: `42 §2` and `§6.4`, `45 §4`, `18a §5.2` (`div_int`).
- given: the strict initializer precedes a console write; the continuation
  uses its result only after the write.

```ken
program capabilities FS APartial

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

proc main
      (_input : ProcessInput) (_caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [Console] =
  let quotient =
    div_int 6 0
  in
    host_bind
      APartial
      (Result IOError Unit)
      ExitCode
      (host_console
        APartial
        (Result IOError Unit)
        (write ConsoleStream.Stdout (bytes_encode "x")))
      (λ_written. host_pure APartial ExitCode (ExitCode.Failure (int_to_uint8_raw quotient)))
```

- expect: both lanes fault at runtime on the zero divisor, with empty
  stdout. Printing `x` and then raising the correct fault fails the case.
- control: with divisor `2`, both write exactly the byte `x` (no newline)
  and exit normally with status 3, the quotient. A build refusal or an
  unrelated trap does not satisfy the fault row.
- why: equal terminal fault outcomes alone cannot detect a backend that
  delays the strict initializer until after the write.

## Coverage boundary

AC-1 compares single faults with an unread and a read result. The third
case adds fault/effect ordering, not ordering between faults. None of the
cases observes which of two independent faults propagates first; that
rule in `42 §2` is not pinned here.
