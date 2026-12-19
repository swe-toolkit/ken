---
id: APP-COREUTILS-TSORT
title: "The coreutils tsort tool does not exist. Build examples/tsort over the proved dependency order so `tsort FILE` output matches GNU byte for byte"
status: ready
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [CAT-VECTOR-FIN-DECEQ, RT-INTERP-DECEQ-LIST-CHECK-ALLOCATION]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils. Ergo client of the landed Algorithm.Graphs.Dependency (L3b); needs no new package beyond the AC-0 ruling. Steward-framed, 2026-12-15."
---

# The tsort client

## Objective

A new tool, `examples/tsort/tsort.ken`, with a README in the shape of
`examples/wc/README.md`. `tsort FILE` reads whitespace-separated token
pairs `x y` (x before y). It prints every distinct token once, one per
line, in an order where each pair's x comes before its y. A pair `x x`
names x and adds no edge. The order and each printed line must come with
a checked `TopoOrder` from `Algorithm.Graphs.Dependency`, not a runtime
test.

## Settled inputs

- **Governing ruling.** AC-0 is met: Architect evt_5q0twye3n90tg rules
  the route, the `DecEq (Fin n)` home and the loop reporting. A later
  ruling in that thread governs over it. Write the tool against an
  abstract `(d : DecEq (Fin n))` now. AC-1 waits for
  CAT-VECTOR-FIN-DECEQ to land.
- **Release.** Ready now. `Algorithm.Graphs.Dependency` is on main:
  `Graph`, `TopoOrder` (unique, complete, every edge forward),
  `OrderOrCycle` and `dependency_order_or_cycle` (:1144). `Finite (Fin n)`
  is `fin_finite` in `Data.Finite.Finite` (:59). Number the tokens in
  input order and use them as the vertex type.
- **Known gap.** Main has no `DecEq (Fin n)` instance. `DecEq` instances
  exist only for Int, Bool, Char, UInt8, Bytes, String, Pair and List
  (`Core/Classes/LawfulClasses.ken.md`). AC-0 rules where it comes from.
- **Model.** `examples/wc/wc.ken` for reading FILE with
  `System.IO.readRange` from the grant root, and
  `crates/ken-cli/tests/cat_coreutils_wc.rs` for the harness. There is no
  standard input. Exactly one FILE is required.
- **GNU order (measured, coreutils 9.7).** GNU's output is one fixed
  order, not just any valid one. It starts a queue with the tokens that
  have no predecessor, in byte-sorted order. It prints the head of the
  queue. It then visits that token's successors in reverse input order,
  and enqueues each one whose last predecessor has now been printed.
  - `a b`, `b c` prints `a b c`.
  - `c d`, `a b`, `b d` prints `a c b d`.
  - `b a`, `b c`, `d d` prints `b d c a`. The successors of b are
    visited c first.
  - Tabs, blank lines and repeated spaces separate tokens like a single
    space. `\t a  b`, ``, `c\td` prints `a c b d`.
  - An empty file prints nothing and exits 0.
  - A 1000-edge chain `i i+1` prints `1` to `1001` in order.
- **GNU errors.**
  - A cycle: GNU prints `tsort: FILE: input contains a loop:`, then one
    `tsort: TOKEN` line per loop member, to standard error. One run can
    print several blocks; the five loop rows in the ruling are AC-1 rows. It still
    prints every token to standard output and exits 1. `a b`, `b a`,
    `c c` prints `c a b` on standard output and `a`, `b` as the loop.
  - An odd token count prints `tsort: FILE: input contains an odd number
    of tokens` and exits 1.
  - A missing file prints `tsort: FILE: No such file or directory` and
    exits 1.
- **Divergences.** The README records each:
  - No standard input, and `-` is not a file name.
  - A second operand or any option exits 2 with usage. GNU exits 1; the
    tool keeps head's exit-code scheme.

## Acceptance

- **AC-0. Route, before any code (Architect).** GNU's order is not the
  order that `dependency_order_or_cycle` returns. The Architect rules how
  the tool produces GNU's order with a checked `TopoOrder`, using only
  exports already on main. One candidate: compute GNU's order in the tool
  as a list, then prove it unique, complete and forward. The Architect
  also rules where `DecEq (Fin n)` comes from: a proved instance local to
  the tool, which the README records as a carry like FOLD's Int-to-Nat
  helper, or a Foundation catalog addition that this WP then waits for.
  Last, the Architect rules how the loop members on standard error are
  chosen. Pick one of two outcomes:
  - GNU's members, byte-equal;
  - a `Cycle` from the package, with the difference recorded as a README
    divergence.
- **AC-1.** Standard output and standard error are byte-equal to GNU
  `tsort FILE` for every row in GNU order and GNU errors above. A loop
  row's standard error is byte-equal only if AC-0 ruled GNU's members.
  Record the constants from GNU.
- **AC-2.** Exit codes: 0 for an order, 1 for a loop, an odd token count
  or an unreadable file, 2 for usage, 3 for a failed write.
- **AC-3.** Mutations, each red on a named row and green on restore:
  - visit successors in input order instead of reverse input order;
  - start the queue in input order instead of byte-sorted order;
  - exit 0 when the input contains a loop;
  - enqueue a successor before its last predecessor is printed. This must
    go red as the internal-error exit, not as a wrong order.
- **AC-4.** Every new test file has its `scripts/ci-read-sets.d/<test-stem>.tsv` row.
  CI is green.

## Stop conditions

- Beyond what AC-0 rules, the tool needs a new catalog component or
  law, or a change to `Algorithm.Graphs.Dependency`. Stop and report
  what is missing; the Steward frames it as a Foundation node.
- The 1000-edge chain does not finish or runs out of memory. Record it as
  a GAP with its size and time, as COMM did, and keep that row at the
  largest size that finishes.

Checks: 4 fired: `TopoOrder`, `MkTopoOrder`, `OrderOrCycle` and
`dependency_order_or_cycle` are exported in
`catalog/packages/Algorithm/Graphs/Dependency.ken.md` on main (:873,
:1137, :1144), and `fin_finite` is at `Data/Finite/Finite.ken.md:59`. The obligation
`DecEq (Fin n)` has no instance on main, so AC-0 must rule on it. The
package says it gives no canonical order (:17-24), so AC-0 is needed. 8
fired: under each of the first two AC-3 mutations, the result is still a
valid topological order. Only the GNU-order rows `b a`/`b c`/`d d` and
`c d`/`a b`/`b d` tell them apart, so AC-1 must compare bytes, not
validity.
