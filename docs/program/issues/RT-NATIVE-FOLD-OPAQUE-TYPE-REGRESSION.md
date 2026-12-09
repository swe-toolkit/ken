---
id: RT-NATIVE-FOLD-OPAQUE-TYPE-REGRESSION
title: "Since THAW B (2d0873ba5), a function whose return type is a transparent alias of an opaque primitive type (fn IntOf (n : Nat) : Type = Int; g : IntOf n) is refused by native-build with E0075 unsupported_dependent_motive, though it built and ran at f076261ed. Restore native acceptance of that shape without giving back the THAW build-cost cut"
status: merged
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-BUILD-THAW-FIXTURE-COST]
blocks: []
github: null
origin: "Adversary finding evt_2kc83p3v23tbr on 2d0873ba5 (RT-NATIVE-BUILD-THAW-FIXTURE-COST B): a fail-closed native acceptance regression introduced by a cost-only WP whose contract was not to change which programs build. Steward-filed per COORDINATION section 2."
---

# A primitive-type alias native-builds again

## Objective

After THAW B, whether native-build accepts a program again depends only
on the program's meaning, not on whether a return type is spelled
through a transparent alias of an opaque primitive type. The
THAW fixture's build-cost cut stays.

## Settled inputs (main `2d0873ba5`)

- **The repro** (Adversary evt_2kc83p3v23tbr; fixture header is the
  `code` helper plus `import Capability.Process.Exit (host_pure)`):

      fn IntOf (n : Nat) : Type = Int
      fn g (n : Nat) : IntOf n = match n { Zero |-> (3 : Int); Suc k |-> g k }
      main = ExitCode.Failure (match eq_int (g (Suc (Suc Zero))) (3 : Int)
               { True |-> (12 : UInt8); False |-> (13 : UInt8) })

  `ken run` exits 12. At f076261ed, native-build succeeds and the
  executable exits 12. At 2d0873ba5, native-build fails with E0075:
  `decl:native-program::g` fails in lane `unsupported_dependent_motive`.
- **Mechanism, as reported.**
  - `normalize_folding` (`crates/ken-kernel/src/conv.rs:510-560`) leaves
    a fold constant folded unless its whnf is one of a fixed list of
    canonical forms, or has an IndFormer or Constructor head. An opaque
    primitive Const such as `Int` (`PrimReduction::OpaqueType`,
    `crates/ken-elaborator/src/numbers.rs:455`) is not on that list.
  - So `g`'s motive reaches the body view as `λn. IntOf n`, which the
    classifier refuses at `checked_core.rs:4881`.
  - The control `fn NatOf (n : Nat) : Type = Nat` builds, because `Nat`
    is an IndFormer.
- **Not trusted.** The only production caller of `normalize_folding` is
  the native body view (`compiler_driver.rs:2940`). Kernel checking and
  conversion are untouched.
- **Which heads count as canonical is the Architect's call.** That
  includes primitive types, postulated opaque types, and whether a fold
  should stay when its whnf has a type-variable head. Ask for the ruling
  before building if the right set is not obvious from the fold's
  documented contract at `conv.rs:506`.

## Deliverable

One change to the fold's stay-folded condition, or to how fold
candidates are selected, so that an alias whose unfolding exposes a
canonical type unfolds. The IntOf repro is a named row.

## Controls

1. **The IntOf repro** native-builds and exits 12, matching the
   interpreter. It is shown red at 2d0873ba5 with the E0075 text above.
2. **The NatOf control** and the `Same a` / `walk3` program from the
   Adversary report keep their 2d0873ba5 outcome, built and exit 12.
3. **Mutation.** Revert the condition change and the IntOf row goes red
   with the same E0075 text.

The THAW fixture native-build stays within the cost the THAW WP
accepted. Measure it once on the same host as the THAW handoff.

## Stop condition

Stop and report if restoring the IntOf shape needs an unfold that brings
back THAW's build cost on the fixture, or touches kernel checking or
conversion.
