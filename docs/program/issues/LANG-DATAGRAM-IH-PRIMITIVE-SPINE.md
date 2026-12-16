---
id: LANG-DATAGRAM-IH-PRIMITIVE-SPINE
title: "Once past main's checked write, datagram_probe native-build refuses with E0074: the checked computational IH collector finds a primitive application whose raw spine and checked view disagree in decimal_digits. Find the disagreement and make the collector accept the lawful shape"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: [LANG-DATAGRAM-MAIN-CHECKED-WRITE-COST]
blocks: []
github: null
origin: "Next boundary reported by LANG-DATAGRAM-MAIN-CHECKED-WRITE-COST AC-1 (language-qa evt_6t9yn16efx59h, Architect evt_56ybtv42z1er4). Steward-framed 2026-12-16."
---

# The datagram probe's decimal_digits passes the IH template collector

## Objective

Make `datagram_probe` native-build get past the checked computational IH
template collection for `native-program::decimal_digits`. Then report the
next boundary.

## Settled inputs

- **Measured boundary.** language-qa ran this on exact WRITE-COST tip
  `991c42646`, with the assigned-base catalog. It returned rc=1 after
  43.2 s, with no artifact:
  `error[E0074]: ... missing required checked computational IH primitive
  application spine metadata for decl:native-program::decimal_digits`.
  The run script is
  `/workspaces/ken/tmp/language-dgram-main-write-cost-qa-991c/run-datagram.sh`.
- **The refusal site.** The arm is
  `ComputationalIHTemplateCollector::visit`, in the
  `CheckedCoreBodyTerm::PrimitiveApplication` case
  (`crates/ken-elaborator/src/compiler_driver.rs`, near :2170).
  - It refuses when the argument count of `term_application_spine_exact`
    on the raw kernel term differs from `view.arguments.len()`.
  - The caller is `checked_computational_ih_templates` (:2276). It runs
    after `emit_checked_core_package`.
- **The source.** `decimal_digits` is at
  `examples/datagram_probe/datagram_probe.ken:255`. It recurses over the
  places list. Its body applies `add_int digit (48 : Int)` and
  `eq_int digit (0 : Int)` with literal arguments, and calls `split_digit`
  and `char_or_zero`.

## AC-0 (measure, then Architect rules)

- **Which occurrence.** Name the primitive and the raw term at the
  refused occurrence. Give the raw spine head and argument count, and the
  checked view's primitive and argument count.
- **Why they differ.** Find out why the counts differ. For example, the
  raw term may be partially applied, eta-expanded, carry a type argument,
  or reach the primitive through a `Let` or constant. Name the producer
  of each side.
- **Siblings.** Check whether the record, dictionary and projection
  spine arms (the same `visit`) can disagree in the same way on this
  input.
- **Ruling.** The Architect rules the repair from this measurement.

Use at most two bounded runs with log-only markers, restored byte for
byte. Make no repair before the ruling.

## AC-1

- **Gets past `decimal_digits`.** `datagram_probe` native-build gets
  past the IH template collection within the 360 s watchdog, and the next
  boundary is reported.
- **Controls unchanged.** The shape-1 control (`rt_bracket_region_net.ken`)
  and one completing example produce byte-identical IH slot and call
  seeds before and after.
- **The pin.** A named test reddens when the repair is reverted. It
  must redden at the collector arm, not at a later native stage.

## Stop

Hand back if:
- the checked view is wrong rather than the collector's reading of the
  raw term (that is a checked-core producer question for the Architect);
- the repair would change canonical declaration bytes or a checked Ω plan
  of any existing declaration;
- the repair would change the kernel or the TCB.

Checks: 2 fired: the guard is the `PrimitiveApplication` arm's count
equality. Its fan-in is every primitive occurrence in an IH-bearing body,
and the sibling spine arms of the same `visit` are listed under AC-0.
8 fired: a native success downstream cannot tell a repaired collector
from a skipped one, so AC-1's pin is placed at the collector arm.
