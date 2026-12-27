---
id: LANG-EFFECT-ESCAPE-NAMES-ITS-CALL
title: "The error for an undeclared effect says via <unknown> instead of naming the call that brings the effect in"
status: ready
owner: language
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "foundation-implementer evt_77z48ccqt059q; conformance-validator evt_7f11gbadeh0wt. Reproduced by the Steward 2026-12-27. Steward-framed 2026-12-27."
---

# The error for an undeclared effect names the call

## Objective

When a procedure performs an effect that its `visits` row leaves out, the error
names the call that first brings the effect in.

## Fixed inputs

- **Contract:** `spec/30-surface/36-effects.md` §1.4 requires, for each escaping
  effect, a witness: the `perform_E`, or the call whose latent row first introduces
  the effect along the inferred path. `39-elaboration.md` §7.3(1) says the same.
- **Measured:** `say` writes to the console and declares `visits [FS]`. `ken check`
  answers "EffectEscapes in 'say': Console (via <unknown>)". It is the same for
  every file operation. Program: `/workspaces/ken/tmp/stw-u27/two/esc.ken`.
- **Where:** `check_row_poly_escape`
  (`crates/ken-elaborator/src/effects/row_poly.rs`)
  writes the word `<unknown>` for every concrete effect. Its sibling `check_escape`
  (`effects/check.rs`) takes a map of witnesses; its callers may leave it empty.
- **A seed waits for this:** `filesystem-link-text-requires-declared-fs-effect`
  expects `read_link` as the witness.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** The error names the call, as it is written in the source, for: one host
  operation of each kind that a program can import (file, console, clock, network,
  process), a call of the program's own procedure, and a call through an import
  under another name.
- **AC-2.** With two undeclared effects, each has its own call. With two calls that
  bring in the same effect, the first in source order is named.
- **AC-3.** An effect that comes in through a function parameter keeps an answer that
  names the parameter. `<unknown>` no longer appears in any message of this check.
- **AC-4.** The set of accepted programs does not change. The seed above passes as it
  is written.
- **Mutation.** Dropping the recorded call turns AC-1 red. CI is green.

## Stop

- Naming the call would change which programs the check accepts.

Checks: 4 fired: `ken check` was run on a program of this shape and gives the
reported words. 2 fired: two functions build this error, and both are named above.
