---
id: PX11-INTERP-COMPUTED-BOOL-OPERAND
title: "The interpreter's host-request decode accepts a Bool operand only as the True or False constructor node, so a Bool computed by a primitive (the immediate EvalVal::Bool) falls to the fail-closed arm and a well-typed program that sets a stream option or removes a directory with a computed flag dies with X0001 unhandled effect, while the native build runs it. Accept the immediate Bool at every Bool host-operand decode and keep every other value fail-closed"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Architect ruling evt_5gfhdcxha5c1s section 3 on PX11-NATIVE-DATAGRAM-OPTION-PARITY Inc A, measured on main's interpreter; Steward scope evt_csaedkxb3r8c places it on L1b. Operator 2026-11-27: L1b handles the Linux ABI campaign nodes that can run alongside L1. Steward-filed per COORDINATION section 2."
---

# A computed Bool reaches the host on the interpreter

## Objective

A program that passes a computed Bool, such as `eq_int a b`, as a host
operand runs on `ken run` exactly as it does with a literal `True` or
`False`. Every other operand value still refuses fail-closed.

## Settled inputs (main `f15b2cb41`; anchors re-checked at release)

- **The two decode sites.** `crates/ken-interp/src/eval.rs` matches the
  operand only against constructor nodes keyed by `ids.true_id` and
  `ids.false_id`, with `_ => return Some(Err(()))` otherwise:
  - `FsRemoveDirectory` `recursive` (`:6537`-`:6541`);
  - `NetStreamOptionSet` `enabled` (`:6928`-`:6932`).
- **The value that falls through.** A Bool computed by a primitive is the
  immediate `EvalVal::Bool`; the interpreter already converts it elsewhere
  (`:346`, `:1217`).
- **The measurement (Architect `evt_5gfhdcxha5c1s`).** On main's
  interpreter, `px11_option_inline.ken` with `True` replaced by
  `(eq_int (1 : Int) (1 : Int))` exits 1 with X0001; with the literal it
  exits 0. The native build runs the computed form.
- **Census.** A grep for `ids.true_id` in `eval.rs` finds these two decode
  sites and two constructions (`:7353`, `:7512`), which build replies and
  are out of scope.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The Bool operand decode in `eval.rs` and interpreter rows in the owning
test targets. No change to the native lane, the host wire, spec 38 or any
operation.

## Acceptance

- **AC-0 (Architect, before code).** Confirm the census of Bool
  host-operand decodes by the `ids.true_id` key, and rule whether one shared
  helper replaces the two matches.
- **AC-1.** For each site, an interpreter row with a computed Bool operand
  (`eq_int` on literals) produces the same exit status and output as the
  literal row. A row passing a non-Bool value, if the type admits one, still
  refuses.
- **AC-2 (mutation).** Drop the immediate-Bool arm at one site. Its computed
  row reddens with X0001 and the other site's row does not. Restore
  byte-identically.
- **AC-3.** Every touched test target passes on the exact candidate with
  no name filter, and QA re-runs it there. Full-workspace CI is green on
  the exact candidate.

## Stop conditions

- A row needs a change to native behaviour, the wire or spec 38.
- The census finds a Bool decode whose accepted set is not exactly the two
  Bool values.

Checks: 4 fired. I read both decode matches on `f15b2cb41`; each refuses
`EvalVal::Bool`. 8 fired. The literal row passes with and without the fix,
so only the computed row separates the repair.
