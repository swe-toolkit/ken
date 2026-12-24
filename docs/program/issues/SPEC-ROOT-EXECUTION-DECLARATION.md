---
id: SPEC-ROOT-EXECUTION-DECLARATION
title: "The compiler accepts `RootExecution Allow` in a program header and refuses to run as root without it, but no chapter of the spec says so. State the syntax, the check and the terminal outcome"
status: merged
owner: spec
size: S
tier: T1
gate: architect
depends_on: [RT-SYMLINK-LANE]
blocks: []
github: null
origin: "Architect finding, RT-SYMLINK-LANE spec review evt_5gnp2a8t7p7gs. The behaviour is ADR 0019. Steward-framed 2026-12-23."
---

# State the root-execution declaration

## Objective

A reader of the spec alone can tell which program headers allow a run as
effective user 0, and what happens to a program that does not.

## Fixed inputs

- **The decision** is `docs/adr/0019-capability-evolution-and-process-admission.md`:
  an omitted word means deny; the word is a startup check, not a capability
  and not a field of `ProgramCaps`; the check runs before any grant or effect;
  a denied run ends in `TerminalErrorV1::RootExecutionDenied` with no output
  and no change to files.
- **The parser** (`crates/ken-elaborator/src/parser.rs`), run by the Steward on
  a compiler built from main:

  | header after `program capabilities` | result |
  |---|---|
  | `FS AFull` | runs |
  | `FS AFull, RootExecution Allow` | runs |
  | `FS AFull, RootExecution Deny` | parse error, "expected 'Allow' after 'RootExecution'" |
  | `RootExecution Allow, FS AFull`; `RootExecution Allow` | E0007, unknown capability family |
  | `FS AFull, RootExecution Allow, RootExecution Allow` | parse error |

- **The spec** has no mention of it. RT-SYMLINK-LANE makes the grammar list the
  capability families one by one, so the omission reads as a refusal.

## Deliverable

The production in `spec/30-surface/32-grammar.md`, the rule in
`33-declarations.md`, the startup check and outcome in `38-ffi-io.md`, and
conformance cases. No compiler change.

## Acceptance

- **AC-1.** Conformance cases cover each header form above, and a run as root
  with and without the word: outcome, exit status, empty output, no change to
  files. Each case names the existing test that shows it, or says that none
  does.
- **AC-2.** The text says that the word is no capability and that no flag or
  environment variable can add it.

## Stop

The compiler and ADR 0019 disagree on any case. Report it; do not write the
spec to match either one.

Checks: 3 fired: searched `spec/`, `conformance/`, `docs/adr/` and `crates/*/src`;
only the ADR and the code mention it. 6 fired: six header forms were run.
