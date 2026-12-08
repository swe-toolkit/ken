---
id: RT-INTERP-INTERN-COMPOUND-COST
title: "The interpreter interns every constructor application by canonically encoding the whole value and keeping those bytes in the arena on a miss, so building a k-element structure one step at a time costs O(k^2) time and O(k^2) retained memory; JsonText reads a 1000-element array at 148 times a plain walk. Make interning cost independent of the size of reachable substructure"
status: ready
owner: runtime
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Architect ruling evt_3krw76tkjyhef on CAT-JSON-TEXT-LINEAR-READ (array row moved here verbatim). Measured product defect on the practical client pair (kv_service JSON bodies). Steward-filed per COORDINATION section 2."
---

# Interning costs O(arity), not O(reachable size)

## Objective

Interning a constructor value in the interpreter costs time and arena
bytes bounded by the node's own arity, not by the size of the value
reachable from it. Then a reader that builds a k-element accumulator
one step at a time is linear, and JsonText reads arrays at the cost of a
plain walk.

## Settled inputs (main `5345bfaec`; anchors perishable)

- **Mechanism** (Architect evt_3krw76tkjyhef): `make_ctor`
  (`crates/ken-interp/src/eval.rs:561`) calls `intern` (`:543`), which
  deep-converts with `to_rt` (`:344`). `Space::intern`
  (`crates/ken-runtime-support/src/store.rs:246`) runs
  `encode_canonical` over the whole value (`:250`) and, on a miss,
  `arena.append(canon_bytes)` (`:281`) keeps the full bytes. `Value` has
  no slot-reference variant.
- **Measured** at CAT-JSON-TEXT-LINEAR-READ `d47ed4dc9` (no `push`),
  interpreter, net of the N=10 read (13.40 s, 79.5 MB): array read at N
  = 125, 250, 500, 1000 takes 3.50, 10.42, 59.35, 626.5 s; N=2000 times
  out past 1280 s. Plain walk at N=500, 1000, 2000 takes 1.09, 4.24,
  28.2 s. Peak RSS net 13.8, 46.4, 137 MB at N=125, 250, 500.
- **Design** (Architect rules at AC-0): (a) a Merkle canonical
  encoding, where a compound child is encoded as its slot id; or (b)
  lazy interning at observation boundaries in place of interning on
  every `make_ctor`.

## Deliverable

The design ruled at AC-0, in `ken-interp` and `ken-runtime-support`,
with every value an evaluation observes unchanged.

## Acceptance

- **Array row (moved verbatim from CAT-JSON-TEXT-LINEAR-READ).** On the
  interpreter, net of the N=10 load baseline, the JsonText flat-array
  read takes no more than 3 times the net plain-walk control at the same
  length, at N=1000 and N=2000. Peak RSS net grows linearly in N, with
  no quadratic arena. QA re-measures on the exact tip.
- **Values unchanged.** The interpreter, conformance and catalog rows
  that ran green at the base pass unchanged; this is "green in CI".
- **Mutation.** Reverting the encoding or interning site alone brings
  the N=1000 array read back above 10 times its net time on the tip.

## Stop conditions

- The design would change a byte format that the spec or a durable or
  exported boundary states (canonical bytes, hash or slot identity at a
  publication or serialization edge; spec 41 and 44): stop for the
  Architect and Spec.
- The string row of CAT-JSON-TEXT-LINEAR-READ fails on its tip; that
  row joins this WP's acceptance, at the same 3 times bound.
