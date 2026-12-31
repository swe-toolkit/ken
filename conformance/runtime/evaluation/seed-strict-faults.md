# Runtime faults in strict positions

Run each program separately, first with the reference interpreter and then
as a native executable on a backend that supports `div_int`. Run each again
with only the divisor changed to `2` as a non-faulting control. The two
fault/effect cases use a writable stdout captured as bytes. Native build
success alone is not a verdict.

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

## runtime/evaluation/bool-and-evaluates-unneeded-right

- spec: `42 §2`, `18a §5.4`, `33 §6.1`, `45 §4`.
- promise class: durable invariant.
- given: run this program in the interpreter and as a native executable. The
  first argument `x` makes the divisor zero; the control argument `xxx` makes
  it two.

```ken
program capabilities FS APartial

import Capability.Process.Exit (host_pure)
import Core.Classes.LawfulClasses (bool_and)

proc main (input : ProcessInput) (_caps : ProgramCaps APartial)
    : HostIO APartial ExitCode visits [FS] =
  match input {
    MkProcessInput arguments _ _ ↦
      match arguments {
        Nil ↦ host_pure APartial ExitCode (ExitCode.Failure 255);
        Cons first _ ↦
          let divisor = sub_int (bytes_length first) 1 in
          match bool_and False (eq_int (div_int 14 divisor) 7) {
            True ↦ host_pure APartial ExitCode (ExitCode.Failure 1);
            False ↦ host_pure APartial ExitCode ExitCode.Success
          }
      }
  }
```

- expect: with `x`, both lanes fault at runtime while evaluating the right
  operand. With `xxx`, the right operand is `True`, `bool_and` returns `False`,
  and both lanes complete normally.
- why: a short-circuiting call would skip the faulting right operand and
  complete the `x` row as `False`.

## runtime/evaluation/bool-or-evaluates-unneeded-right

- spec: `42 §2`, `18a §5.4`, `33 §6.1`, `45 §4`.
- promise class: durable invariant.
- given: run this program in the interpreter and as a native executable. The
  first argument `x` makes the divisor zero; the control argument `xxx` makes
  it two.

```ken
program capabilities FS APartial

import Capability.Process.Exit (host_pure)
import Core.Classes.LawfulClasses (bool_or)

proc main (input : ProcessInput) (_caps : ProgramCaps APartial)
    : HostIO APartial ExitCode visits [FS] =
  match input {
    MkProcessInput arguments _ _ ↦
      match arguments {
        Nil ↦ host_pure APartial ExitCode (ExitCode.Failure 255);
        Cons first _ ↦
          let divisor = sub_int (bytes_length first) 1 in
          match bool_or True (eq_int (div_int 14 divisor) 7) {
            True ↦ host_pure APartial ExitCode ExitCode.Success;
            False ↦ host_pure APartial ExitCode (ExitCode.Failure 2)
          }
      }
  }
```

- expect: with `x`, both lanes fault at runtime while evaluating the right
  operand. With `xxx`, the right operand is `True`, `bool_or` returns `True`,
  and both lanes complete normally.
- why: a short-circuiting call would skip the faulting right operand and
  complete the `x` row as `True`.

## runtime/evaluation/strict-fault-precedes-later-effect

- spec: `42 §2` and `§6.4`, `45 §4`, `18a §5.2` (`div_int`), `§5.7`
  (`int_to_uint8_raw`), `38 §1.4` (`bytes_encode`), `36 §2.1` (Console Write),
  `30-intrinsic-ledger` (host status for `ExitCode.Failure`). See also
  [Console.Text] for byte output and [Process.Exit] §2 for the exit ABI.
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

## runtime/evaluation/strict-fault-preserves-prior-effect

- spec: same as `strict-fault-precedes-later-effect`.
- given: write `p` first. The write's continuation contains the same strict
  initializer and later write as the preceding case.

```ken
program capabilities FS APartial

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

proc main
      (_input : ProcessInput) (_caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    ExitCode
    (host_console
      APartial
      (Result IOError Unit)
      (write ConsoleStream.Stdout (bytes_encode "p")))
    (λ_prefix.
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
          (λ_written.
            host_pure APartial ExitCode (ExitCode.Failure (int_to_uint8_raw quotient))))
```

- expect: both lanes write exactly `p` (no newline), then fault on the zero
  divisor. Empty stdout loses the earlier write; `px` performs the later one.
- control: with divisor `2`, both write exactly `px` and exit normally with
  status 3. The same effects are reachable, and the control fixes their order.
- why: this pins a nonempty prefix independently of the terminal fault. A
  backend that moves the fault before `p` or after `x` fails the same test.

## runtime/evaluation/type-argument-does-not-fault-but-adjacent-value-does

- spec: `42 §2` and `§3.2`; `18a §5.2` (`div_int`).
- given: a type argument contains a division by zero. The adjacent value
  argument also uses `div_int`, but its divisor is `2` in the first run.
  Use writable stdout and capture its bytes in both lanes.

```ken
program capabilities FS APartial

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

data Indexed : Int → Type where {
  MkIndexed : (index : Int) → Indexed index
}

fn pick (_t : Type) (_n : Int) : Int = 1

proc main
      (_input : ProcessInput) (_caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [Console] =
  let answer =
    pick (Indexed (div_int 6 0)) (div_int 6 2)
  in
    host_bind
      APartial
      (Result IOError Unit)
      ExitCode
      (host_console
        APartial
        (Result IOError Unit)
        (write
          ConsoleStream.Stdout
          (bytes_encode
            (match eq_int answer 1 {
              True ↦ "1";
              False ↦ "wrong"
            }))))
      (λ_. host_pure APartial ExitCode ExitCode.Success)
```

- expect: both lanes complete normally and write exactly `1` (no newline).
- control: change only the adjacent value argument to `div_int 6 0`, leaving
  the type argument unchanged. Both lanes fault on the zero divisor before
  writing the result. A build refusal or unrelated trap does not count.
- why: neither argument is read by `pick`, but only the type is outside
  the strict fault rule. Forcing the type would fail the first run; ignoring
  the fault in the adjacent value would fail the control.
- clean-room record: `42 §2`, `§3.2`, and ruling `evt_aqrdt8jcz3tr`;
  no reference implementations consulted.

## Coverage boundary

AC-1 compares single faults with an unread and a read result. The two
fault/effect cases add effect order, not ordering between faults. This file
has no first-fault discriminator for two independent faults. The
[whole-pair child-result case][whole-pair order] in `seed-evaluation.md`
checks this order in the reference interpreter under `42 §3.3` and `§2`.
Its native order check remains a gap: the native process boundary does not
distinguish the two zero-divisor operations in that case.

[whole-pair order]:
  seed-evaluation.md#runtimeevaluationwhole-pair-child-results-are-read-left-to-right
[Console.Text]: ../../../catalog/packages/Capability/Console/Text.ken.md
[Process.Exit]: ../../../catalog/packages/Capability/Process/Exit.ken.md
