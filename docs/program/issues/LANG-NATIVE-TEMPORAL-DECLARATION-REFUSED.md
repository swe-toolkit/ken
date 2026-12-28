---
id: LANG-NATIVE-TEMPORAL-DECLARATION-REFUSED
title: "A program or library whose file holds a temporal declaration does not build natively: E0070, missing stable symbol. Build it, and keep the declaration in the package as a delegated obligation"
status: active
owner: language
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary evt_2y1zct2fn2qr1, reproduced by the Steward. L1b. Steward-framed 2026-12-28."
---

# A file with a temporal declaration builds natively

## Objective

`ken native-build`, with and without `--library`, accepts a source with a
top-level `temporal` declaration. The program behaves as it does without the line,
and the package carries the obligation.

## Fixed inputs (on `06da84240`)

`run.sh KEN LIB_A` in
`/workspaces/ken/tmp/adversary-scratch/temporal-stops-the-native-build/` runs both
pairs. Each pair differs in one line: `temporal response { always wanted_event }`.

| File | `ken run` | Native |
|---|---|---|
| `plain` | exit 0 | builds |
| `temporal` | exit 0 | `E0070 missing stable symbol for admitted global g901` |
| `library_plain` | - | builds |
| `library_temporal` | - | `E0070`, the same words |

- **Cause:** `elaborate_temporal` (`crates/ken-elaborator/src/elab.rs:25378`) takes
  a fresh number as `def_id` and gives the kernel no declaration for it, on purpose:
  the obligation must not enter the trusted base. The two builds put the `def_id`
  of every result into the list of admitted declarations
  (`compiler_driver.rs:3075`, `compiler_driver/native_library.rs:179`), and
  `emit_package_from_env` finds no symbol for it.
- **An imported module** with a `temporal` declaration builds today.
- **Spec 46 §3, §6 and §9:** a `temporal{}` declaration is recorded in the package
  as an obligation with its stable id, such as `f.temporal.0`. It is never a proof
  and has no effect on the meaning of the code. Spec 72 §4 adds nothing to the
  trusted base.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

The two lists hold only what the kernel admitted. Say in the handoff how a result
without a kernel declaration is told from one that has lost it, so that a real loss
still ends in `E0070`. Say also whether the package of `temporal` holds
`response.temporal.0` once it builds; if it does not, add it as section 6 asks.

## Acceptance

- **AC-1.** `temporal` and `library_temporal` build and give the results of
  `plain` and `library_plain`. Each is a row, red on the base.
- **AC-2.** The package of `temporal` lists the obligation `response.temporal.0`
  as delegated, and `trusted_base()` is the same as for `plain`.
- **AC-3.** A declaration that the kernel should have and does not is still
  refused with `E0070`; a row or a unit test shows it.
- **AC-4.** The object of a program without `temporal` keeps its octets. CI is
  green.

## Stop

- The package format has no place for a delegated obligation. Then the first two
  acceptance points stand alone, and the format goes to the Architect.

Checks: 4 fired: both pairs were run again on `06da84240` with the results above.
8 fired: one line is the only difference in each pair.
