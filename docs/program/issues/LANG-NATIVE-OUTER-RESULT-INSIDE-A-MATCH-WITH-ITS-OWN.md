---
id: LANG-NATIVE-OUTER-RESULT-INSIDE-A-MATCH-WITH-ITS-OWN
title: "A fold is refused natively if it reads a child's result inside a match that has recursive results of its own, such as a sum over two optional children (E0079), and one that builds can fault where `ken run` answers"
status: merged
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-UNREAD-CHILD-RESULT-HIDES-A-FAULT, LANG-NATIVE-RESULT-WRITTEN-AT-EACH-READ-GROWS-THE-BUILD]
blocks: [LANG-NATIVE-A-REFUSED-FORM-HAS-A-WAY-BACK]
github: null
origin: "Architect evt_4eg5rz4ewdvbw section 3, on a gap that runtime-implementer reported (evt_20trxcydgxfrg). Steward-framed 2026-12-31; moved up the same day (evt_5zyf7nkk9g9sv). L1."
---

# A child's result inside another match

## Objective

A fold that looks at one container inside the match on another builds natively,
whichever children's results the inner arms read, and equals `ken run`.

## Fixed inputs

Programs and `c.sh` (native build against `ken run`):
`/workspaces/ken/tmp/stw-outer.m2e1/`. The most ordinary one, `opt_sum`:

```text
data T = Leaf Int | Node (Option T) (Option T)

Node c d ↦ match c {
  None ↦ 1;
  Some p ↦ match d {
    None ↦ recursive result for p;
    Some q ↦ add_int (recursive result for p) (recursive result for q)
  }
}
```

| Program | What the arms of the inner match read | Native |
|---|---|---|
| `opt_sum` | `p`; `p` and `q` | refused |
| `optbeside`, `twolist` (two lists), `one` (one list, its second cell) | `p`; `q` | refused |
| `both`, `each`, `inlast` | `p` in one arm or in both, beside `q` | refused |
| `let` | a `let` names `p`'s result in front of the match | refused |
| `three` | three children, one inside the other | refused |
| `twice` | `p` twice in one arm; `q` in the other | equal |
| `sep` | `p`, and the result for the rest of the same list | equal |
| `plain`, `opt_ctl` | the inner match has no result that is read | equal |
| `opt_let` | the two matches stand beside each other | equal |

- **The refusal** is E0079, `checked_computational_ih_outside_its_frame`: "a
  recursive result is used inside another match that has recursive results of
  its own, or as its scrutinee". Both compilers were tried: UNION-77's, and the
  prototype `c9` of the package that this one waits for.
- **`twice` builds for a side reason:** a result that is read more than once is
  bound in front of the inner match, so nothing is read inside it.
- **That binding leaves a gap,** which the package in `depends_on` pins with one
  row that names this work order: with `Leaf 0` for `p` and `div_int 12 k` at a
  leaf, a run that takes the other arm answers under `ken run` and faults
  natively, if the container is known only while the program runs.
- **The gap has a second form** (Architect `evt_27x8y2vmv1ejw`): the outer
  result is read once, in a function that is given to a helper that folds, and
  the list ends at run time. `ken run` answers 41 and native faults:
  `/workspaces/ken/.scratch/arch-unread/p/n8_pick_runt.ken`.
- **It has a third form, in trees that stand in the source** (Architect
  `evt_3w55dz1y07fqr` section 5): one node with two lists, both written out.
  `ken run` ends with 60, 60, 80, 60 for 0 to 3 arguments (run here too); native
  faults without an argument: `/workspaces/ken/.scratch/arch-grow/p/enc_2.ken`.
  Its twin `encr_2`, with the second list made at run time, faults in the same
  case. By reading: the check whether a match has results of its own knows the
  evidence of the first list and not that of a second one beside it.
- **The rule** is `spec/40-runtime/42` §3.3 as that package changes it: a
  child's result is evaluated where it is read.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** How native code reads the outer result
  inside the inner match, and that it's computed at most once in a run.
- **AC-1.** Every program of the table equals `ken run` for 0 to 3 arguments,
  and so does `opt_sum` over a tree that a loop builds, five levels deep.
- **AC-2.** The pinned row of the gap turns, and `n8_pick_runt` and `enc_2` and
  `encr_2` get one each: both lanes answer. Its program and the known-tree twin
  have one row each with a child that faults and is read, and one with a child
  that faults and isn't.
- **AC-2b.** A result that is a pair and is used whole is read from left to
  right (`42` §3.3). The conformance case
  `whole-pair-child-results-are-read-left-to-right` has no test yet: add one.
  Its gap note says where native order can be seen, since the exit status cannot
  show it.
- **AC-3.** The work of `opt_sum` and of `twice` over a tree 20 levels deep, one
  child at each level, stays linear in both lanes.
- **Mutation.** The repair undone brings the refusal back on `opt_sum`. The
  result bound in front of the inner match turns AC-2 red. CI is green.

## Stop

- A result that can fault would be computed in a run that doesn't read it. Or one
  that every run of a place reads would be computed twice there. (Amended after
  AC-0, Architect `evt_53tm29625951d` section 2.)

## Not in scope

- Actions: a fold in `HostIO` with this shape is
  `LANG-NATIVE-BIND-OVER-A-LISTED-RESULT`.

Checks: 4 fired: all fourteen programs were built here, and the refused ones
were run under `ken run`. 9 fired: what is read twice, the kind of container,
and nested against beside each have a program that differs in it alone.
