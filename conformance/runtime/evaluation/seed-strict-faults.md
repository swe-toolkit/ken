# Runtime faults in strict positions

Run the two programs separately, first with the reference interpreter and
then as native executables on a backend that supports `div_int`. Run each
again with only the divisor changed to `2` as a successful control. The
programs request no effects. Native build success alone is not a verdict.

The observation is a runtime division-by-zero fault versus normal completion,
not the diagnostic wording or an exit number shared by both lanes. A build
refusal or an unrelated trap does not satisfy either fault row.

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

## Coverage boundary

AC-1 compares single faults with an unread and a read result. Neither case
observes which of two independent faults propagates first; that ordering
rule in `42 §2` is not pinned here.
