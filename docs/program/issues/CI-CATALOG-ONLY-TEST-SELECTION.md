---
id: CI-CATALOG-ONLY-TEST-SELECTION
title: "Every L3 catalog-law PR runs full-workspace CI (about 38 minutes) though it changes only catalog, spec, conformance and its own package test, and the serial publisher holds every other candidate behind it. Make the language layer entirely prior to the catalog, enforced by a check, so a change confined to catalog packages can run only the catalog tests; then classify that change set fail-closed"
status: merged
owner: verify
size: L
tier: T1
gate: architect
depends_on: [CI-LONG-POLE-TESTS]
blocks: []
github: null
origin: "Operator 2026-12-04 (\"concur with recs\"): Increment C, skip the catalog shards when no changed path is in the catalog suite's build closure, plus a measurement for skipping them on other language-side PRs. Operator 2026-12-03: \"catalog-only PRs only need to run the catalog tests\"; and: \"the language itself should be entirely prior (in implementation and tests) to the catalog, and should not depend on it in any way.\" Operator permission to change ci.yml or delegate; keep the 20-job cap. Steward-filed per COORDINATION section 2."
---

# Catalog-only changes run the catalog tests

## Objective

No language crate, language test or language-layer package depends on a
catalog package, and a check enforces it: language tests run against a
package root that holds only the language layer. A PR whose every changed
path is a catalog package, its spec section, its conformance seed or a
catalog package test then runs only the catalog tests, and the publisher
accepts that run. Any other change set runs full CI, as now.

## Settled inputs (main `488e8927b`; anchors re-checked at release)

- **The pattern exists.** `classify-paths` in `.github/workflows/ci.yml`
  sets `mode` from `scripts/ci-doc-only.py` (fail-closed allow and deny
  prefixes), and gates `z3_relevant` and `formatter_corpus_relevant`
  from `cargo metadata` plus a path classifier. Heavy jobs run only when
  `mode == 'full'`; `ci-tested-merge.py` records the mode.
- **There is no post-merge run on main** (operator 2026-10-26, ci.yml
  header). A test skipped on a PR is not run again until a later full
  run, which would go red on a PR that did not cause it.
- **The language depends on the catalog today** (`488e8927b`, grep of
  non-`cat_` test files naming catalog modules): 265 files; 114 name
  `Capability.*`, 82 `Core.*`, 50 `Data.*`, 6 `Algorithm.*` or
  `Application.*`; about 45 walk or census every package. Elaborator
  source names catalog content (`prelude.rs`, `export.rs`,
  `checked_core.rs`, `decimal_char.rs`, `modules.rs`). The language
  layer is Core, the spec-38 Capability surface (17 of Capability's 31
  modules) and their import closure; the other 14 Capability modules are
  catalog packages, and `Capability.Parsing.Lexer` imports an Algorithm
  package (Architect AC-0 `evt_6cd5354ydp5qx` §1).
- **The volume.** About 46 of the week's 100 product landings were L3
  catalog laws, each touching `catalog/packages/`, `spec/50-stdlib/`,
  `spec/SPEC-PROGRESS.md`, `conformance/stdlib/` and one or two
  `crates/ken-elaborator/tests/cat_*.rs` files.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The layer boundary and its enforcement check; moving or re-scoping the
language tests and source references that reach catalog packages; a
`catalog-only` mode in `classify-paths` with its classifier and
self-test, the catalog test job, the publisher's acceptance of the mode,
and status lines. No change to full or doc-only behaviour. Increments at
the Architect's seams are expected.

## Acceptance

- **AC-0 (D0, Architect, before code).** Measure and rule:
  - the language layer's package list (Core, the spec-38 Capability
    surface, and their closure), measured from the import graph and the
    production tables, and where it lives;
  - the disposition of each language test or source reference that
    reaches a catalog package: re-home it, re-scope it to the language
    layer, or move it to the catalog suite (census tests over every
    package are catalog-health checks);
  - the enforcement check, and the catalog test set's wall time against
    full CI on the last five L3 landings.
- **AC-L.** With catalog packages absent from the package root, every
  language test passes; restoring one forbidden import into a language
  test makes the enforcement check fail, observed and reverted.
- **AC-1.** The classifier fails closed: an empty list, a path outside
  the allowed set, or any error gives `full`. Its self-test covers each.
- **AC-2.** Replay: each of the last five L3 landings classifies
  `catalog-only` and its selected tests pass; a recent Runtime and a
  Language landing classify `full`. A planted edit to a language-layer
  package classifies `full`.
- **AC-3.** Full-workspace CI is green on the exact candidate, and its
  first catalog-only PR is accepted by the publisher.

- **Increment C (after B lands).**
  - **C1, closure skip.** A PR none of whose changed paths is in the
    build closure of the catalog suite (every `cat_*` target, from `cargo
    metadata` as `z3_relevant` does) skips the catalog shards. The
    classifier fails closed as in AC-1. Replay: a recent `ken-runtime`
    or `ken-host`-only landing skips; one touching `ken-elaborator` or
    `ken-kernel` runs them.
  - **C2, measurement for the operator.** Over recent CI history, how
    many language-side PRs changed a catalog test outcome, and how much
    wall time a language PR would save with the catalog shards
    non-blocking. Measure only: the non-blocking mode is the operator's
    decision.

## Stop conditions

- A language test needs a catalog package that cannot be re-homed or
  replaced without changing what it tests.
- Safety needs a post-merge run on main, which is the operator's call.
- The 20-job cap would be exceeded.
