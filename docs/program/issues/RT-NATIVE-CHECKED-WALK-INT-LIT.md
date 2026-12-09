---
id: RT-NATIVE-CHECKED-WALK-INT-LIT
title: "native-build refuses every recursive function over List Char with E0075 'malformed checked declaration bytes ... unsupported term tag \"int_lit\"', because the checked-core canonical walker term_contains_free_var has no int_lit arm. Make the canonical walkers total over the encoder's int_lit tag so these programs build and match the interpreter"
status: merged
owner: verify
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary finding evt_xmqywchh5gty in the blast radius of 5e7e2fe5d (APP-KV-SERVICE-MEMORY): pre-existing, fail-closed. Steward-filed per COORDINATION section 2, on the idle Verify ring, after the RT-NATIVE-FOLD-OPAQUE-TYPE-REGRESSION precedent."
---

# Native build accepts recursion over List Char

## Objective

A recursive function over `List Char` builds natively and prints what
`ken run` prints. Today native-build refuses it with E0075 in lane
`malformed_checked_declaration_body`.

## Settled inputs (main `5e7e2fe5d`)

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

- **The refusal.** `term_contains_free_var`
  (`crates/ken-elaborator/src/checked_core.rs:5558`) has no `"int_lit"` arm.
  Its fall-through at `:5635` returns `unsupported term tag "int_lit"`. It is
  reached through `canonical_term_contains_free_var` (`:5546`) from the
  motive-binder check at `:5024`.
- **The tag is legitimate.** The encoder emits `int_lit` at `:2664`. The
  sibling walkers `skip_term` and the node collector already accept it. It
  arrives from Char's derived carrier; the repro has no Int literal.
- **A second walker lacks the arm.** `term_has_dependent_sigma` (`:4563`)
  falls through the same way. The Adversary did not reach it, but the
  pair-body expected-type check feeds it the same input class (`:3935`,
  `:4429`).
- **Repro** (from the finding; confirm it red at base as the first step):

  ```ken
  program capabilities FS APartial
  import Capability.Console.Text (print_line)
  import Capability.Process.Exit (host_program)
  fn copy (xs : List Char) : List Char =
    match xs { Nil ↦ Nil Char; Cons x rest ↦ Cons Char x (copy rest) }
  fn shown (xs : List Char) : String =
    match xs { Nil ↦ "empty"; Cons _ _ ↦ "nonempty" }
  const seed : List Char = string_to_list_char "ab"
  proc main (_input : ProcessInput) (_caps : ProgramCaps APartial)
      : HostIO APartial ExitCode visits [Console] =
    host_program APartial (print_line (shown (copy seed)))
  ```

  With `Bool` in place of `Char` it builds natively today.
- **Clients.** `examples/kv_service` fails the same way at
  `Capability::Parsing::Numeric::digits_text`. Exit program
  `examples/datagram_probe` uses `List Char`.

## Scope

`crates/ken-elaborator/src/checked_core.rs` and one CLI test file under
`crates/ken-cli/tests/`. The encoder, the kernel and the walkers' results for
other tags do not change.

## Deliverable

An `int_lit` arm in both `term_contains_free_var` and
`term_has_dependent_sigma`, each consuming the literal's payload exactly as
`skip_term` does. An integer literal has no free variable and no dependent
sigma.

## Acceptance

1. **The repro builds and agrees.** A named CLI test native-builds the repro
   and the `Bool` control. Each native run prints `nonempty`, identical to
   `ken run`. At base `5e7e2fe5d` the `Char` row is red with the E0075
   above.
2. **Both arms are live.** A named unit test passes canonical bytes
   containing an `int_lit` term to each walker and expects `Ok`. Removing
   either arm makes its row red; restore byte-identically.
3. **Reach, measured.** Report the native-build result for
   `examples/datagram_probe` and for `examples/kv_service` (the latter
   takes about 10 minutes, so run it once). They need not build, but
   neither may stop on this E0075 lane.

## Stop condition

Stop and hand back if the native output differs from `ken run` for either
row after the arms are added. Also stop if the fix needs a change to the
encoder or to the kernel.

Checks: 7 fired: swept the four canonical walkers in checked_core.rs; two
lack the int_lit arm, and both are in scope. 9 fired: the Bool control
isolates the element type as the only varied axis.
