---
id: LANG-DATAGRAM-MAIN-CHECKED-WRITE-COST
title: "Once past E0084, datagram_probe native-build spends more than 314 s in write_checked_transparent_declaration for native-program::main and times out at 360 s. Find the substep and make writing the normalized main finish"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: [LANG-DATAGRAM-BRACKET-FINALIZER-OK-BINDER]
blocks: []
github: null
origin: "Language phase attribution on DATAGRAM WIP f14178f72 (language-implementer evt_4cx4f5rssy5cq, language-leader evt_4k01ssr4gh6q8), routed as a separate cost per the Architect's diagnostic ruling. Steward-framed 2026-12-15."
---

# The datagram probe's main finishes its checked write

## Objective

Make `datagram_probe` native-build get past writing the normalized checked
declaration `native-program::main`. Then report the next boundary.

## Settled inputs

- **Measured boundary.** Two 360 s runs were made on exact WIP `f14178f72`
  (tree `a2c1c8bda`), with the default worker stack and a 2,621,440 KiB
  VM cap.
  - All 31 declaration markers completed. The last was `main`, at
    45,423 ms, with 12 cumulative regions.
  - The process then stayed in `write_checked_transparent_declaration`
    (`compiler_driver.rs:4035`) for more than 314 s.
  - No normalized-package emission, artifact or exit followed.
  - The receipts are in `/workspaces/ken/tmp/language-dgram-phase.UZ9Tzz/`.
- **The writer has three substeps.** None of them reads bracket regions.
  - `canonical_decl_bytes`;
  - `omega_erasure_plan_with_memo`;
  - `canonical_body_node_count`, followed by the node-count equality
    check.
- **No base comparison.** Before the DATAGRAM WP, E0084 stops the input
  earlier, so this cost was never reachable. The blocking shape-1 control
  (`rt_bracket_region_net.ken`) completes at both base and WIP.

## AC-0 (measure, then Architect rules)

- **Substep.** Time each of the three substeps on `main`.
- **Size.** Record the kernel `Term` preorder node count of `main`'s
  normalized body, and its count of distinct shared subterms if the writer
  has one.
- **Second program.** Give the same two numbers for one completing
  program of similar source size.
- **Ruling.** The Architect rules the repair from this measurement: a
  quadratic or unshared walk in the writer, or a body that normalization
  has already made too large.

Use at most two bounded runs with log-only markers, restored byte for
byte. Make no repair before the ruling.

## AC-1

- **Gets past `main`.** `datagram_probe` native-build gets past `main`'s
  write within the 360 s watchdog, and the next boundary is reported.
- **Bytes unchanged.** Canonical declaration bytes and Ω plans for the
  shape-1 control, and for one completing example, are byte-identical
  before and after.

## Stop

Hand back if:
- the cost is the size of the normalized body itself, which is a
  normalization question for the Architect, not a writer repair;
- the repair would change canonical encoding bytes or a checked Ω plan of
  any existing declaration;
- the repair would change the kernel or the TCB.

Checks: 8 fired: the 360 s timeout alone cannot separate writer cost from
an unfinished region consumer. The per-declaration markers place the last
completed phase at `main`, and the region-consumer counts were zero on
this input (evt_4k01ssr4gh6q8).
