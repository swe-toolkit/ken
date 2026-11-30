---
id: LANG-EXPORT-TYPE-ONLY-ALIAS-CLOSURE
title: "A checked target whose const Type alias appears only in a binder or signature type is refused at compile_checked_target_denotation with NonClosedPerformGraph, because the denotation traversal never visits Pi, Sigma or Lam binder types while the source closure includes the alias: the unmodified PX12 readiness pairs fixture cannot be exported. Make the traversal and the closure agree on type-only aliases, without admitting an alias that hides a dynamic perform"
status: merged
owner: language
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Architect AC-0 amendment evt_2t5ccdbkh6h09 (carry 2) on PX12-READINESS-WAIT Inc B, from Adversary evt_7fg6q2fdqb4dq, whose export probe had to inline the fixture's aliases. Operator 2026-11-27: L1b handles every Linux ABI campaign node that can run alongside L1. Steward-filed per COORDINATION section 2."
---

# Type-only aliases do not block a checked export

## Objective

A checked target whose `const X : Type` alias appears only in a binder or
signature type compiles through `compile_checked_target_denotation` and
exports. An alias that hides a dynamic perform is still refused.

## Settled inputs (main `56b358555`; anchors re-checked at release)

- **The reproducer.** The unmodified
  `crates/ken-cli/tests/fixtures/px12_readiness_pairs.ken` declares five
  aliases (`Socket`, `Listener`, `Set`, `Body`, `Bracket`; `:52` to `:60`).
  Its export is refused with `NonClosedPerformGraph`. Inlining the aliases
  makes it export (Adversary `evt_7fg6q2fdqb4dq`).
- **The predicted seat, from reading the code and not yet measured.**
  `Collector::visit` (`compiler_driver.rs:957`) answers `Ok(())` for
  `Term::Pi` and `Term::Sigma` (`:1034`). `Term::Lam(_, body)` visits only
  the body (`:1035`), and `visit_decl` (`:930`) walks only a declaration's
  body. So a type-only alias is in `closure.reachable_declarations` but
  never visited. The predicted arm is the second refusal (`:857`,
  "denotation traversal disagrees with the selected source closure").
  An alias passed as an explicit argument is visited through
  `Term::Const`.
- **The equality is a guard.** The `:857` check is what shows the
  traversal covered the closure. Relaxing or narrowing it needs an AC-0
  ruling, not a local edit.
- **PX12 Inc B keeps the reproducer.** Inc B does not inline the fixture's
  aliases, and its AC-M1 uses its own alias-free source (Architect
  `evt_2t5ccdbkh6h09`).

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The checked-target denotation traversal and closure comparison in
`compiler_driver.rs`, with their tests. No change to the kernel, the trusted
base, the export wire format, or any existing export hash.

## Acceptance

- **AC-0 (Architect, before code).** First measure the refusal on the
  unmodified fixture: the arm it fires, and the set difference between the
  closure and the visited set. Then rule:
  - the repair: whether the traversal visits binder and signature types,
    or the closure excludes declarations reached only through types;
  - why that choice cannot admit an alias whose body performs;
  - the fan-in: every consumer of `compile_checked_target_denotation`.
- **AC-1.** The unmodified pairs fixture exports, and its readiness rows
  run unchanged.
- **AC-2, refusal kept.** A target whose `const` alias hides a dynamic
  perform is still refused, by its existing cause.
- **AC-3, mutation.** Revert the repair: AC-1 reds at `NonClosedPerformGraph`
  and AC-2 stays refused. Restore byte-identically.
- **AC-4.** Every touched target passes by name on the exact candidate
  (COORDINATION §12), and full-workspace CI is green.

## Stop conditions

- The repair changes an existing export hash or plan snapshot.
- Admitting type-only aliases needs a kernel or trusted-base change.
- AC-0's measurement shows a different arm or a missing set that is not
  the type-only aliases. Report it rather than repairing the guess.

Checks: 4 fired. I read `Collector::visit`, `visit_decl` and the `:857`
comparison on `56b358555`; the Pi, Sigma and Lam-binder arms do not visit
types. 8 fired. AC-2 keeps a hidden-perform alias refused, so a repair that
drops the closure check passes AC-1 but fails AC-2.
