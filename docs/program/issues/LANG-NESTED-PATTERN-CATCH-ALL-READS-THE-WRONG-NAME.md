---
id: LANG-NESTED-PATTERN-CATCH-ALL-READS-THE-WRONG-NAME
title: "After a nested pattern, the arm for everything else reads another variable than the one that is written. The program is accepted and answers wrongly"
status: merged
owner: foundation
size: S
tier: T1
gate: architect
depends_on: []
blocks: [LANG-NESTED-PATTERN-ANSWER-OF-A-PARAMETER-TYPE]
github: null
origin: "foundation-implementer 2026-12-31, evt_5x9n8dp7s3n7e, beside CAT-SERVICE-GOES-ON-AFTER-A-STOP. Reproduced by the Steward in 22 programs, natively too, and framed the same day. L3 ring, for the language."
---

# The arm for everything else reads its own names

## Objective

In every arm of a match a name stands for what is written, however deep the
patterns of the other arms are.

## Fixed inputs

```ken
fn pick (s0 : String) (s1 : String) (s2 : String) (a : Option Nat) : String =
  match a { None ↦ "none"; Some (Suc Zero) ↦ s0; Some _ ↦ s1 }
```

- **`pick "s0" "s1" "s2" (Some Nat (Suc (Suc Zero)))` answers `s2`.** `ken run`
  and the native program agree on it. `Some Nat Zero` answers `s1`, as it should.
  The compilers of UNION-78 and of `dabd0ece3` do the same.
- **When:** a pattern in another arm goes two constructors deeper than the place
  where `_` stands, and the value goes that way. Then a name from outside is off
  by one.
- **The same fault has four faces.** The programs are in
  `/workspaces/ken/tmp/stw-catchall.B2Dk/` and its folder `w` (`go.sh` runs them
  all; `*.want` holds the right lines):

| What comes | Programs |
|---|---|
| a wrong answer, no error | `orig`, `name`, `opt`, `list`, `bare`, `nat`, `w/later` |
| K0004 for a correct program: the shifted name has another type | `w/own`, `w/tail`, `deep3`, `two` |
| E0038, "split-column binder is bound by a variable row": the arm uses its own name for the rest | `used`, `w/sib2`, `w/letv` |
| right today, and stays right | `mid`, `w/pars`, `w/sib`, `w/sib3` |

- **Not seen in real code.** 129 pairs of such arms stand in `catalog/`,
  `examples/`, `library/`, `conformance/` and the tests; the nine in `catalog/`
  and `examples/` were read, and none reads a name from outside.
- **Likely place, by reading only:** the source slots for split columns in the
  pattern matrix, `crates/ken-elaborator/src/elab.rs`
  (`virtual_surface_positions`, `skipped_ih`).
- **`w/letv` shows that the name need not be the arm's own:** `v` there is an
  ordinary `let` in front of the match, and the message is untrue.

- **One cause, and it is wider** (`evt_52c7ynpqqwxyj`): a column that is split gives a
  slot to every `_`, also to one that the source did not write. Three more places
  count wrongly: literals (`Some (W1 5)` beside `Some _`), pairs and records, and
  names inside an or-pattern. Two of them answer wrongly without an error.
- **Beside it:** the type of an `as` name in a nested pair or record column is taken
  one binder too near, so a correct program is refused with K0004.
- **The ruling** (Architect `evt_4nncbva3x4vf6`) has the rule, a second half with
  or-patterns (`k_hid1` to `k_hid4`), a third cause (E0038, `j_m2`), the rows, the
  generator for AC-3 and the exact search for AC-5.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0, a short post before code.** The cause, and whether the four faces have
  one. A face with another cause becomes a package of its own; the wrong answer
  is repaired here in any case.
- **AC-1.** The programs of the first two rows give the lines of `*.want`, under
  `ken run` and, for three of them, natively.
- **AC-2.** The programs of the third row are right, or AC-0 has named them as
  another cause. `w/letv` in particular is accepted.
- **AC-3, no luck of types.** A generated test: patterns up to four constructors
  deep, one to three names in front of the match and one to three behind it, all
  of one type and all of different values, `_` and a name at each depth. Every
  answer equals the one of the same match written flat.
- **AC-4.** This theorem is refused before and proved after:
  `Equal String (pick s0 s1 s2 (Some Nat (Suc (Suc Zero)))) s1`.
- **AC-4b.** The three further places and the `as` name have rows, and the generated
  test of AC-3 covers literals, pairs, records and or-patterns.
- **AC-5.** The 129 pairs are searched again with the repaired compiler: each
  file that holds one still checks, and the handoff names each program whose
  answer changed.
- **Mutation.** The repair undone turns a row of AC-1 and one of AC-3 red. CI is
  green.

## Stop

- The repair would need a change of the kernel.
- A correct program of the catalog or the examples is refused by it.

Checks: 4 fired: the programs were run before the frame was written. 6 fired:
129 pairs come from a search by text, one arm to a line. 8 fired: three names of
one type and different values tell the right name from the next one.
