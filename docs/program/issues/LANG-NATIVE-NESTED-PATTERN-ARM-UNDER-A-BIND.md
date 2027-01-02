---
id: LANG-NATIVE-NESTED-PATTERN-ARM-UNDER-A-BIND
title: "native-build refuses host_bind (match args { Cons a (Cons b (Cons c rest)) ↦ a recursive I/O function; ... }) next with E0079, though the same choice written as nested matches builds"
status: active
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-PERFORMED-CALL-BESIDE-BRACKET-ARM]
blocks: []
github: null
origin: "language-implementer evt_58m1vcbsywxnp, the third limit; the Architect's ruling evt_75vcqmk57aw1y sends it here. Steward-framed 2026-12-27. L1b."
---

# A nested pattern in a match whose result is bound

## Objective

A program that reads its operands with one nested pattern, and binds the result of
the match, builds natively and equals `ken run`, as the same choice written with one
match inside another does.

## Fixed inputs (measured by language-implementer on `aa50f03a8`)

Programs and logs are in `/workspaces/ken/tmp/language-arm/`.

```ken
host_bind AFull Body ExitCode
  (match args {
    Nil ↦ passed;
    Cons a (Cons b (Cons c rest)) ↦ turns rest c;
    Cons a (Cons b (Nil)) ↦ passed;
    Cons a (Nil) ↦ passed })
  (λseen. …)
```

| Program | Shape | Native |
|---|---|---|
| `deep_pure` | as above; `turns` is recursive and writes | E0079 |
| `deep` | the other arms write once | E0079, also after the change that this package waits for |
| `nested` | two levels, written as a match inside the arm; the other arms write once | builds after that change, equal |

- **The refusal** is `[host_computation_as_data]`, "performs a HostIO computation
  where it is built", for the call of `turns`.
- **The site:** `PerformedScrutinee::direct` in
  `crates/ken-elaborator/src/erasure.rs` declines an arm that stops at a nested
  pattern.
- LANG-NATIVE-NESTED-PATTERN-SPLIT-BEFORE-ITS-OWN-FIELD is another limit of nested
  patterns, in `omega_erasure.rs`, with another text (N0001).

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** What an arm with a nested pattern looks like
  where `direct` reads it, and whether the classifier follows the inner split or the
  pattern is opened earlier. Say whether the two limits above have one cause.
- **AC-1.** `deep_pure` and `deep` build and equal `ken run`, output and exit code,
  with 0 to 4 operands, so that each arm is reached.
- **AC-2.** Rows: a pattern that splits two fields of one constructor; a last arm
  that catches the rest; an inner arm that performs nothing.
- **Mutation.** The repair undone turns AC-1 red with the text above. CI is green.

## Stop

- An arm's body or the outer continuation would be copied for each inner
  constructor.

Checks: 9 fired: the spelling was changed alone (one pattern, or one match inside
another), and it decides. 3 fired: `docs/program/issues/` was searched for the
refusal and the function; no open frame covers a nested pattern under a bind.
