---
id: CAT-JSON-TEXT-LINEAR-READ
title: "Data.Serialization.JsonText read costs at least quadratic time in the length of a string, number or member list, because every accumulator appends at the tail with push; a 1000-octet string body takes about 7 minutes in the interpreter. Make read linear in its input with its laws kept, and let kv_service accept a 1 KiB body"
status: merged
owner: ergo
size: M
tier: T1
gate: architect
depends_on: [SPEC-SERIALIZATION-JSON-TEXT-CODEC, APP-KV-SERVICE-MEMORY]
blocks: []
github: null
origin: "Measured product defect: Adversary evt_1q5m5t9jv9g1p on JSON-TEXT b46fb87b9 (read timings against a plain-walk control). Driving client kv_service (docs/program/06-catalog-campaign.md, Practical software program), whose first slice caps bodies at 128 octets. Steward-filed per COORDINATION section 2."
---

# Linear JsonText read

## Objective

`read` in `Data.Serialization.JsonText` runs in time linear in its
input, with the package's laws unchanged, and `kv_service` accepts a
PUT body of 1 KiB. Client: the stateful-service half of the practical
client pair, whose bodies are under the client's control.

## Settled inputs (main `b46fb87b9`; anchors perishable)

- **Cost, measured** (Adversary evt_1q5m5t9jv9g1p, interpreter, about
  15 s fixed load). A quoted string of N octets: N=250 21.6 s, N=500
  58.8 s, N=1000 447 s, N=2000 over 900 s. A flat array of 1000
  elements: 453 s. Control, a plain walk of the same wire list: a
  2000-octet string takes 19.5 s and a 4000-octet array 42.5 s. So the
  cost is in `read`, not in building the list or loading the package.
- **Mechanism.** Every accumulator appends with `push`
  (`JsonText.ken.md:240`, `list_append xs [x]`): string and key octets
  `:801`, `:807`; number digits `:944`; array and object members
  `:736`, `:738`, `:934`, `:938`. Thirteen private lemmas are stated
  over `push` (for example `:1061`, `:1103`, `:2071`, `:2282`).
- **Client cap.** `examples/kv_service` sets `body_allowance` to 128
  octets (at APP-KV-SERVICE-MEMORY `4bc2bd90d`, routed).

## Deliverable

`read` builds every accumulator in linear total time, for example
cons-then-reverse or a difference list; the Architect rules the
representation at AC-0. The public signatures, the five laws and the
section 71 §2.5 rows are unchanged. The lemmas over `push` are restated
over the new accumulator and reproved. `kv_service` raises
`body_allowance` to 1024, and its CLI test gains one row: a PUT whose
value is a JSON string of about 1000 octets is stored and read back.

## Acceptance

- **String row, measured, not a CI row.** On the interpreter, net of
  the N=10 load baseline: a quoted string reads in no more than 3 times
  the net plain-walk control at the same length, at N=1000 and N=2000.
  QA re-measures on the exact tip and records the number either way. If
  it fails, the row moves to `RT-INTERP-INTERN-COMPOUND-COST` with the
  array row, and this WP does not hold for it. (Rescoped 12-08, Architect
  evt_3krw76tkjyhef: the flat-array row moved verbatim to that WP. The
  remaining cost is interning in the interpreter, and no catalog
  representation meets it; d47ed4dc9 reads arrays at 148 times the walk
  at N=1000 without `push`.)
- **Laws kept.** Every existing JsonText test and conformance row
  passes unchanged. No new axiom, postulate or trusted lemma.
- **Client witness.** The new kv_service CLI row passes, and the
  existing three rows pass unchanged.
- **Mutation, against the tip.** Restoring `push` at the string
  accumulator alone raises the 1000-octet string's net read to at least
  10 times the tip's own net read on the same host. If 10 times the
  tip's net exceeds the mutant's, QA reports it and does not pass.
- **No State contortion.** Do not carry the accumulator only at element
  boundaries or batch octets to win a gate; that lowers the constant,
  not the exponent (Architect disposition 1).

## Stop conditions

- A lemma cannot be reproved without changing a law's statement, the
  surface or the kernel: stop for the Architect.
- Deep nesting overflow (the same report, item 2) is fail-closed and
  out of scope; do not widen into it.
- The native build of JsonText refuses (E0075 at `JsonText::scan`);
  record any change in that result as a finding for L1, nothing more.
