---
id: LANG-KENFMT-NESTED-MATCH-SCRUTINEE
title: "Formatter repair: ken fmt --check refuses with E0060 a source that ken check accepts when a match scrutinee is itself a match; format it parse-preserving and idempotent"
status: ready
owner: language
size: S
tier: T2
gate: architect
depends_on: [LANG-PARSER-ALL-FORMS-HEAP-STACK]
blocks: []
github: null
origin: "Measured by the language implementer during LANG-PARSER-ALL-FORMS-HEAP-STACK handoff (language-leader evt_2fgym0f9nk6g2, thr_2at368xenjm1t), identical at base 881bff4a2 and candidate 87c73390e. Steward disposition evt_3mdm6ag13pgag. L1b language. Steward-framed 2026-12-17."
---

# `ken fmt` refuses a match whose scrutinee is a match

## Settled inputs (measured at `881bff4a2` and `87c73390e`)

- A bound program containing `match match x { A |-> x } { A |-> x }`:
  `ken check` is rc 0 with no output; `ken fmt --check` is rc 1 with
  E0060 (`elab.internal`).
- The parenthesized scrutinee `match (match x { ... }) { ... }` and a
  two-arm nested-scrutinee control also check and also fail `fmt`.
- A single `match` checks and `fmt --check` gives the ordinary C0016, so
  the refusal is specific to a match in scrutinee position.
- E0060 in the formatter comes from an internal error, most likely the
  re-parse guard in `crates/ken-elaborator/src/layout.rs`
  (`check_comments_retained`, "formatter output does not parse"). This is
  unconfirmed. Record the message and name the site first.

- A second program is refused the same way on 2026-12-31 (`evt_6c3qbd0ykqvrp`):
  `fn f (n : Nat) (m : Nat) : Nat = match (match n { Zero ↦ m; Suc k ↦ k })
  { Zero ↦ Zero; Suc j ↦ j }`. The message says that the parser expected a
  closing bracket and found the end. Until the repair no catalog page can hold
  such a function, because CI asks for the layout of `ken fmt`.
  It becomes a fixture too.

Treat anchors as perishable. If an input is false on the landed base, stop
and report.

## Deliverable

`ken fmt` formats every source that `ken check` accepts in which a match
scrutinee is a match, parenthesized or not. The output re-parses to the
same declarations, and a second format is byte-identical. Repair the cause
at its owner (printer or parser span). Output does not change for any
source that already round-trips.

## Acceptance

- **AC-1 (red first).** The three measured sources are fixtures. At base
  they fail with E0060. On the candidate each formats, re-parses to an
  equal AST, and is idempotent. The handoff names the E0060 message and
  site at base.
- **AC-2.** Reverting the repair reddens AC-1 on a named row and
  assertion. Any other scrutinee-position form that shares the cause
  (found by reading the same printer or span arm) is fixed and pinned, or
  named with a disposition.
- **AC-3.** The formatter corpus gates stay green, with no output change.
  New tests have `scripts/ci-read-sets.d/<test-stem>.tsv` rows. CI is green.

## Stops

Hand back if the repair needs a grammar change: `check` and `fmt` would
then disagree on what the language is, which is an Architect question. Also
hand back if the repair changes the output for an already-canonical source.

Checks: 8 fired. "fmt passes" is also what a source without a nested
scrutinee produces, so AC-1 is red first on the three measured sources, and
AC-2's revert must redden a named row. 3 fired: a grep of `catalog/` finds
no nested-match scrutinee (the `match matches_*` hits are identifiers), so
no catalog consumer is blocked and the node does not jump the L1b queue.
