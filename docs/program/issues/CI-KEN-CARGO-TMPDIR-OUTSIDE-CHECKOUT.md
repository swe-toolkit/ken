---
id: CI-KEN-CARGO-TMPDIR-OUTSIDE-CHECKOUT
title: "scripts/ken-cargo points TMPDIR inside the main checkout, so a Ken program a test writes to a temp directory resolves the main checkout's catalog and passes locally where CI fails. Move build scratch to a path no catalog root sits above"
status: ready
owner: verify
size: S
tier: T2
gate: verify-qa
depends_on: [CI-MAIN-BACKSTOP-FIT]
blocks: []
github: null
origin: "Operator ruling 2026-12-11 (Verify ring, after BACKSTOP-FIT). Two CI reds on 2026-12-10 passed locally this way: the RT-INTERP 1 MiB connection test and the OUTER-SCOPE fixture importing Data.Serialization.JsonText. Steward-framed, 2026-12-11."
---

# Build scratch outside every checkout

## Objective

A Ken source file that a test writes under `ken-cargo`'s TMPDIR resolves no
catalog unless the test supplies one, as on a CI runner.

## Settled inputs

- **The cause.** `scripts/ken-cargo` defaults `TMPDIR` to
  `/workspaces/ken/tmp` (line 45). Catalog discovery takes the nearest
  `catalog/packages` at or above a file's directory
  (`catalog_root_at_or_above`, crates/ken-elaborator/src/modules.rs:2702).
  `/workspaces/ken` is the main checkout, so every file under its `tmp/`
  sees the main checkout's catalog, not the worktree's, and not the
  stripped catalog of a CI group.
- **The constraint the default serves.** Scratch must not go to `/tmp`,
  which is a RAM-backed tmpfs that ken-runtime suites exhaust (comment at
  lines 32-40). The repo volume is mounted only at `/workspaces/ken`; the
  container overlay `/` is on disk and has room. The reaper (line 128) and
  the lock directory (line 55, which must not follow TMPDIR) keep their
  behavior.
- **Out of scope:** catalog discovery itself. The rule is right; the scratch
  location is wrong.

## Acceptance

- **AC-1.** Under `ken-cargo`, a test that writes `x.ken` importing a
  catalog module to `std::env::temp_dir()` and checks it fails with the
  unresolved-module diagnostic, asserted against a literal. The same file
  placed in a worktree's own `catalog/packages` tree still resolves. The
  default scratch path is on disk, not tmpfs.
- **AC-2.** Mutation: restore the line-45 default. AC-1's row passes the
  import and reddens. It is green again on restore.
- **AC-3.** `KEN_TMPDIR` still overrides; the reaper still deletes only aged
  `ken-*` directories, now at the new path
  (`scripts/test-ken-cargo-reaper.sh` passes). CI is green.

## Stop conditions

- The only disk path with room is under a checkout. STOP to the Steward
  with the measured mounts.
- A test in the workspace depends on finding the main checkout's catalog
  from scratch. List it and STOP; it is a latent CI failure, not a reason
  to keep the default.

Checks: 4 fired: ken-cargo line 45, the reaper at 128 and
`catalog_root_at_or_above` exist as cited; `df` shows `/workspaces/ken` on
the repo volume and `/` on the overlay with 243G free. 8 fired: AC-1 names
the unresolved-module diagnostic, which the current default does not
produce.
