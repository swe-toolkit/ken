---
id: RT-NATIVE-CARRIED-SUFFIX-DEPTH-REACHED
title: "datagram_probe is refused because the work waiting behind its matches passes a fixed depth of 16. The depth was set from test programs that reach 9, and its text asks for a measurement when a real program arrives"
status: merged
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-STRING-FROM-A-LIST-ELEMENT]
blocks: []
github: null
origin: "runtime-implementer evt_32kyw9yf7eavz: the next refusal of datagram_probe after STRING. Steward-framed 2026-12-26."
---

# A real program reaches the depth bound of waiting matches

## Objective

`datagram_probe`, one of the four programs of the Linux ABI exit, gets past
this refusal: "a carried ordinary elimination's composed suffix exceeded the
bounded re-entry depth" (N0002, `BoundaryCarrier`).

## Fixed inputs (`f5ea33fb0`, STRING on the union tip `5be0ab79a`)

- **The bound.** `CARRIED_SUFFIX_REENTRY_LIMIT` is 16
  (`lowering/core.rs:1756`). When a match on a run-time value has more matches
  waiting for its answer, each arm is lowered with that waiting work under it,
  and the counter grows by one for as long as the arm is being lowered.
- **What its text says.** The bound is measured, and not an argument for
  termination: the deepest known program reaches 9. "If a real program reaches
  it, the refusal is the signal to measure that shape and raise the bound
  deliberately."
- **A second place** uses the same counter and the same bound, for the matches
  that wait in a producer (`core.rs:7762`, "pending eliminators").
- **Nesting alone does not reach it.** A pure function with 18 matches, each
  in an arm of the one before, whose answer is matched by its caller, builds
  and equals `ken run`. Programs `b18.ken` and `a18.ken` in
  `/workspaces/ken/tmp/stw-suffix.d17/` (`gen.py` writes them).
- **Measured (research, `evt_62wqsht61yk7e`).** `datagram_probe` needs depth
  21. All 21 steps are different matches, and none comes back. They are the
  client's argument reading, all inlined into one function, so a helper's
  matches count once for each call. With the bound lifted the build goes on to
  another refusal: "a root Deferred bracket settlement cannot settle locally
  inside a pending-Vis frame".
- **Small programs** in `/workspaces/ken/tmp/research-suffix.BEZW/p/`: `ha16`
  builds and `ha17` is refused at the first place; `ep16` and `ep17` do the
  same at the second. With the bound lifted, programs up to depth 80 build and
  equal `ken run`, in 1.8 GB and without a stack overflow.

## Ruling (Architect, `evt_m7an3apczz2n`)

Past 16, refuse only a match that comes back. The compiler keeps the origins of
the matches on the way, and not their number. At depth 16 or more, a match that
is already on the way is refused with N0002, and any other match is entered.
A way of 16 or less is treated as before. The way ends because lowering makes no
new origins. Reference: `b3bb78f2c7146d45d10e556c97555d616a90af8b`, branch
`architect/carried-suffix-depth-ruled`.

## Deliverable

The ruled change, for both places that use the bound.

## Acceptance

- **AC-1.** `ha17` and `ep17` build and equal `ken run`. They are red without
  the change.
- **AC-2.** The two unit rows in `lowering/core/tests/control.rs` refuse a match
  that comes back at depth 16 or more, and admit 16, 17 and 160 other matches on
  the way, for both places.
- **AC-3.** `datagram_probe` gets past this refusal. The handoff gives its next
  refusal, or that it builds, or that the build did not finish with the time
  after which it was stopped.

## Stop

Back to the Architect: `ha17` or `ep17` still refused or different, any program
refused because a match came back, or `datagram_probe` stopping at a text other
than the one above.
