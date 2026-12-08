---
id: KERNEL-NESTED-IOTA-OPEN-CONTEXT-METHODS
title: "Kernel incompleteness finding: iota on a constructor-headed nested eliminator whose methods capture an outer variable returns VarOutOfScope, because the host-method builder checks each built method in an empty context; whnf leaves the term stuck. Make the reduction succeed in an open context"
status: draft
owner: kernel
size: M
gate: architect
tier: T1
depends_on: []
blocks: []
github: null
origin: "Architect D1 disposition evt_n1m9r9ca7rx2 on LANG-NESTED-LIFTED-IH-NATIVE-USE directed a Kernel finding ('a kernel incompleteness finding, not a WP stop'). Fails closed: a stuck term is never accepted as reduced. Not on an authorized lane; unscheduled. Steward-filed per COORDINATION section 2."
---

# Nested iota fails in an open context

## Fixed inputs, measured at `f076261ed`

- **The site.** `crates/ken-kernel/src/inductive.rs:2045` checks each built
  host method in an empty context:
  `crate::check::check(env, &Context::new(), &body, &host_method_type)?;`.
  The body embeds the enclosing eliminator's methods, weakened only by
  `binder_count` (2010-2014).
- **The failure.** When those methods capture an outer variable, `iota_reduct`
  on a constructor-headed nested eliminator in an open context returns
  `VarOutOfScope { index: 3, depth: 1 }`, and `whnf` leaves the term
  unchanged (conv.rs:345-378).
- **The witness.** r3in, where the methods capture `acc`. The open context is
  `[acc : Nat, r : LiftRose, k : LiftRose]`. The evidence is in
  `/workspaces/ken/tmp/language-lifted-D1.B6xIYt/` (`iota.command`,
  `iota.stdout`, `iota.rc`).
- **Effect.** Conversion fails to reduce such terms. Nothing false is
  accepted. r3in kernel-checks and runs today, because checking it does not
  need this reduction.

## Deliverable

Iota on that redex reduces in an open context to the method applied to the
structured lift terms, with no change to what the kernel accepts.

## Acceptance

- **AC-1.** The r3in redex reduces under `whnf` in the measured open context.
  The reduct is convertible to the host eliminator re-entered on the element,
  with the same motive and methods (inductive.rs:1722-1734).
- **AC-2.** A closed-method nested iota row reduces as before. A reverted fix
  returns the r3in row to `VarOutOfScope`.

## Stop conditions

- The fix changes what the kernel accepts, or adds a trusted fact. Return to
  the Architect.

Checks: 4 fired: the site line and the evidence files were read at
`origin/main` `f076261ed` before filing.
