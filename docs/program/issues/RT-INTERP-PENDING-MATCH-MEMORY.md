---
id: RT-INTERP-PENDING-MATCH-MEMORY
title: "The interpreter keeps about 13.5 KiB for every byte that Data.Text.Lines.lines splits, so sort, uniq, comm, cut, join, nl and paste need about 14 GiB for a 1 MiB file. Bound the memory a pending match holds"
status: merged
owner: foundation
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils tools are also a search for weaknesses in the language or compiler. Found by the Ergo ring in seven landed tools and in APP-COREUTILS-SORT-FLAGS (evt_7m1e94gb3g1rp). Steward probed it 2026-12-22. Steward-framed 2026-12-22."
---

# Memory held by a match on a recursive result

## Objective

A structural recursion that matches on its own recursive result costs
memory close to one that only builds a constructor from it. `lines` on a
1 MiB file fits in a normal machine.

## Settled inputs (debug `ken`, main `8cb945e03` or later)

Peak memory of `ken run`, one probe program per row; the program that only
reads the file peaks at 76 MiB.

| recursion over the input bytes | input | peak | per byte |
|---|---|---|---|
| `Cons x (rec rest)` | 32 KiB | 96 MiB | 0.6 KiB |
| `Cons x (rec rest)` | 16 KiB | 82 MiB | 0.4 KiB |
| `put x (rec rest)`, `put` builds the `Cons` | 16 KiB | 93 MiB | 1.1 KiB |
| `Cons x (same (rec rest))`, `same` matches once | 16 KiB | 155 MiB | 4.9 KiB |
| `split_lines`, two nested matches | 16 KiB | 292 MiB | 13.5 KiB |
| `split_lines` | 32 KiB | 516 MiB | 13.8 KiB |

- The cost is linear in the input and does not depend on line length:
  lines of 1, 8, 33 and 128 bytes all peak at 292 MiB for 16 KiB.
- All four recursions go equally deep, so depth alone is not the cause.
- `split_lines` is `split_cons (is_newline x) x (split_lines rest)`
  (`catalog/packages/Data/Text/Lines.ken.md:144`).
- `RT-INTERP-CONSTANT-STACK-RECURSION` moved pending work from the native
  stack to the machine's `Kont` stack
  (`crates/ken-interp/src/eval/machine.rs:283`). Most `Kont` cases hold an
  `Rc<Env>`, and `extend` builds a new environment per binding. That is
  where to look first, not a finding.
- Probes, inputs and a runner that reports peak memory:
  `/workspaces/ken/tmp/interp-recursion-memory/`.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Deliverable

**AC-0, to the Architect before code:** name what holds the memory, with a
measurement: which `Kont`, environment or value, how many per byte, and
whether it is still needed when the match runs or merely still held. Then
the Architect rules the repair.

The repair is in `ken-interp`. Rewriting `lines` as a left fold with a
reverse is not the deliverable: it hides the cost from one package.

## Acceptance

- **AC-1.** The `lines` probe costs at most 2 KiB per input byte at 16 and
  32 KiB, and the `same` probe at most 1.5 KiB. The program output is
  unchanged.
- **AC-2.** A deterministic test in `crates/ken-interp` counts what AC-0
  names (retained entries or cells, not process memory) at two input
  lengths. Reverting the repair turns it red.
- **AC-3.** The landed `sort` on a 64 KiB file prints the same bytes with
  peak memory under 256 MiB, and is not slower. CI is green.

## Stop conditions

- The held memory is needed by the evaluation order the spec fixes. Report
  which value, and what a package author should write instead.
- The repair changes the kernel, the erasure contract in `/spec`, or the
  trusted base.

Checks: 4 fired: every row is a program that ran, on the landed catalog.
8 fired: the constructor-only recursion at the same depth stays at
0.6 KiB, so a fix that only shortens the list or the depth is not
measured by these rows. 9 fired: line length was varied on its own and
does not matter.
