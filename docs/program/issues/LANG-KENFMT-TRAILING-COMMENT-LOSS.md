---
id: LANG-KENFMT-TRAILING-COMMENT-LOSS
title: "kenfmt drops a line comment that follows the last token of a source unit, so formatting a Ken file or a literate fence that ends in a comment silently deletes the comment, and no corpus oracle notices because the shape checks compare AST and tokens without trivia. Keep every comment through formatting and add a comment-preservation oracle over the formatter corpus that fails when an original comment is absent from the canonical output"
status: active
owner: verify
size: M
tier: T1
gate: architect
depends_on: [CI-LONG-POLE-TESTS]
blocks: []
github: null
origin: "Architect finding F-cmt in the CI-LONG-POLE-TESTS increment 3 vote (evt_14f154jc8af3h): Verify QA's M2 mutation appended a comment to Map.ken.md's last fence and kenfmt omitted it from the canonical output. Verify brought into L1b (operator 2026-09-29); the formatter corpus oracles are Verify's from CI-LONG-POLE-TESTS part 3. Steward-filed per COORDINATION section 2."
---

# The formatter keeps a comment at the end of a unit

## Objective

`ken fmt` and `format_ken_md` keep every comment of the original source in
the canonical output, including a comment after the last token of a file
or fence. The formatter corpus test fails when any original comment is
missing from the canonical body.

## Settled inputs (main `5c3b8cf0d`; anchors re-checked at release)

- **The loss is measured.** Verify QA's M2 on the increment 3 candidate
  appended a 122-column line comment to the last fence (21, Example) of
  `catalog/packages/Data/Collections/Map.ken.md`. Attachment classified
  it `Interstitial` with the root as home (span 879..1001, home 0..1002),
  and the comment is absent from both the canonical fence and the
  canonical document (`/workspaces/ken/tmp/ci-long-pole-inc3-M2-exact.log`).
- **Where it is classified.** `lossless.rs` ~`:456`-`:487` gives a
  comment with no following token `Interstitial` at the root, for doc and
  ordinary comments alike. `layout.rs` places `Interstitial` comments at
  ~`:1224`-`:1260`, ~`:1660` and ~`:1744`; which arm drops a root-homed
  end comment is for AC-0 to locate.
- **No oracle sees it.** The literate checks compare non-body bytes, the
  document fixed point, fence count and roles, and AST or token shape
  without trivia, plus width, all on the output that dropped the comment
  (Architect `evt_14f154jc8af3h`).
- **Carried residual.** For the 18 parseable Ignore and Reject fences,
  `format_ken_md` falls back to `canonicalize_lexed_tokens`
  (`format.rs:269`) when `format_ken(original)` errs, and no test asserts
  that it succeeds (same event).

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The formatter fix, a comment-trivia oracle in the merged formatter corpus
test, the Ignore and Reject `format_ken(original)` assertion, and
fixture rows. No change to comment attachment rules other than the
dropped case, to the surface grammar or to any catalog text the fix does
not reformat.

## Acceptance

- **AC-0 (Architect, before code).** Rule:
  - the arm that drops the root-homed end comment, and where the comment
    lands in canonical output (its own line after the last declaration,
    at the root indentation, or otherwise);
  - the oracle: the multiset of comment texts, whitespace-normalized as
    ruled, of each original unit equals that of its canonical body;
  - whether any catalog file reformats under the fix, and if so the list.
- **AC-1, the comment survives.** A `.ken` file and a literate fence that
  each end in a line comment format to output containing the comment,
  and the output is a fixed point.
- **AC-2, the oracle bites.** Re-apply the dropping arm and the corpus
  oracle fails naming the unit; restore byte-identically. Re-run QA's M2
  on the fixed candidate and the comment is present.
- **AC-3.** The 18 Ignore and Reject fences assert
  `format_ken(original).is_ok()`. Each touched test target passes on the
  exact candidate by name, and full-workspace CI is green on it.

## Stop conditions

- The fix needs a change to comment attachment for a case that is not
  lost today.
- A catalog file would reformat beyond the dropped comments, or a comment
  would move across a declaration boundary.
- The oracle needs to compare trivia the formatter is ruled free to
  normalize away.

Checks: 4 fired. I read the M2 log's attachment line and canonical tail,
and `lossless.rs`'s homeless-comment arm on `5c3b8cf0d`. 8 fired. The
oracle's mutant restores the exact dropping arm, so a passing oracle
separates a kept comment from a dropped one. 3 fired. The Ignore and
Reject residual is carried here, not left to a later node.
