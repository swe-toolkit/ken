---
id: RT-NAT-NATIVE-ONE-REPRESENTATION
title: "Native code carries Nat in two representations, a machine scalar and a heap Constructor fallback, and machine-width Nat steps are unchecked. Give native Nat one representation, with every machine-width Nat op trapping on overflow, or stop with the consumers that block unifying"
status: ready
owner: runtime
size: M
tier: T2
gate: architect
depends_on: [RT-NAT-EVAL-BINARY]
blocks: []
github: null
origin: "Architect AC-0 evt_4vqnsw0e5ktka (RT-NAT-RUNTIME-BINARY-REPRESENTATION) split the binary-Nat class fix into A RT-NAT-EVAL-BINARY (landed e69d368fd), B this WP (after the L1 CASL slices, now landed) and C RT-NAT-PRIMITIVE-TABLE (only on evidence from A). Steward-framed, 2026-12-14."
---

# One native Nat representation

## Objective

Ruling B of `evt_4vqnsw0e5ktka`: native code carries Nat in one
representation. The kernel stays unary; the change is backend-only and
keyed on the checked identity (`zero_id` and `suc_id`), as in A.

## Settled inputs

- **The ruling.** `evt_4vqnsw0e5ktka` part B, on main `e69d368fd` or
  later: the scalar everywhere, with the heap `Constructor` fallback for
  Nat (cited at core.rs:19425ff) removed; or a stop listing each
  consumer that blocks unifying. `iadd_imm(p, 1)` and every other
  machine-width Nat op is checked and traps on overflow. A trap fails
  closed; a wrapped value would be a wrong value.
- **A has landed.** RT-NAT-EVAL-BINARY gave the evaluator a binary Nat
  keyed on the same checked identity. The native result must agree with
  `ken run` on every row below.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Acceptance

- **AC-0 (Architect).** Confirms this frame against ruling B, including
  any part-B item this frame omits, and names the overflow-trap row.
- **D0.** On the current base, list every native site that builds,
  matches or steps a Nat, and which representation each one uses. If
  any consumer cannot take the scalar, take the stop route.
- **AC-1.** A native-equals-interpreter row shows a Nat counter over
  input-sized data, using the scalar with no heap Nat cell. It goes red
  if the fallback is restored.
- **AC-2.** A row shows a Nat step at machine width trapping in native
  code, not wrapping. It goes red if the check is removed.
- **AC-3.** CI is green.

## Stop

Stop on any consumer that needs the heap form, and list them all. Also
stop on any change to the kernel, surface, catalog or primitive table.
The primitive table is C, and C is framed only on evidence from A.
