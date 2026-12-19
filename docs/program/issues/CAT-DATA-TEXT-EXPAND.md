---
id: CAT-DATA-TEXT-EXPAND
title: "The coreutils expand client needs the fixed-stop tab expansion that SPEC-DATA-TEXT-EXPAND contracts, and no catalog package implements it. Add Data.Text.Expand and prove its six Completion laws"
status: ready
owner: foundation
size: M
tier: T2
gate: architect
depends_on: [SPEC-DATA-TEXT-EXPAND, SPEC-DATA-TEXT-EXPAND-LAW-PREMISES]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils. Catalog child of SPEC-DATA-TEXT-EXPAND. Foundation ring (L3) builds the component; Ergo builds the expand client. Steward-framed, 2026-12-15."
---

# Fixed-stop tab expansion in the catalog

## Objective

Implement every declaration of spec/50-stdlib/80-tab-expansion.md exactly
as stated, and prove each of its six Completion laws at the stated type.
The client is `examples/expand`, framed after this lands.

## Settled inputs

- **Release.** Release when SPEC-DATA-TEXT-EXPAND-LAW-PREMISES lands.
  The EXPAND AC-2 seed may land later; AC-2 below waits for it, and
  nothing else does.
- **The contract.** It is §80 as amended by
  SPEC-DATA-TEXT-EXPAND-LAW-PREMISES (Architect `evt_5hdf1zak1eqjd`).
  Take the names, types and helper shapes from the landed text, not from
  this frame:
  - `ExpandState`, `expand_start`, `ExpandStep`, `is_tab`,
    `is_backspace`, `expand_byte`, `expand_step` (its recursive shape
    is normative), `expand_list` and `expand_bytes`;
  - the public `expand_sp`, and the private `converts`,
    `is_expand_sp`, `sp_or_not_tab`, `emissions`, `next` and
    `expand_join_steps`;
  - the five theorems `expand_newline`, `expand_backspace`,
    `expand_other`, `expand_no_tab` and `expand_chunked`, and
    `expand_stops`, a `pub fn` that returns a `Divides` witness and
    must be a total checked term.
- **Home.** `catalog/packages/Data/Text/Expand.ken.md`, module
  `Data.Text.Expand`. Import `is_newline` from `Data.Text.Lines`,
  `is_blank` from `Data.Text.Fold`, and `Divides` from
  `Algorithm.Numeric.Gcd` (Architect). Take the list, order and Boolean
  vocabulary from the modules §80 §4 names. `Data.Text.Fold` is the model
  for a stateful byte step with a chunk-join law, and
  `crates/ken-elaborator/tests/cat_data_text_fold.rs` is the model for
  the test.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Deliverable

The package and its laws, proved in Ken, with no `Axiom`. `trusted_base()` is
unchanged as an identity set, and there is no primitive, kernel, surface or host
change. Add one test file under `crates/ken-elaborator/tests/` with its
`scripts/ci-read-sets.d/<test-stem>.tsv` rows.

## Acceptance

- **AC-0.** Before module authoring, compile a skeleton of `expand_byte`
  and `expand_step` with all six law statements at the WP base, and
  report each law as checked or refused. No postulate. A refused law is
  a stop, not a workaround.
- **AC-1.** All six laws are kernel-checked at their stated types.
  Mutations, each red and then green on restore:
  - store the column modulo `tab_size`, and the BS-then-HT row from
    column four (§80 §1) is red;
  - reset the column on CR, and the CR row below is red;
  - in rule 2, emit zero SPs when the column is already on a stop, and
    `expand_stops` is refused.
- **AC-2.** The §80 seed evaluates as written once it lands. Until then
  the same rows are evaluations in the test: `a` BS `b` HT `c` at
  width four, whole and split after `b`; `ab` CR `c` HT `d`; and HT `a`
  HT `b` under `-i`.
- **AC-3.** `trusted_base()` is the same identity set before and after.

## Stop

Hand back if:
- a law needs a new trusted declaration;
- a law needs a change to `Data.Text.Lines`, `Data.Text.Fold`,
  `Algorithm.Numeric.Gcd` or `Data.Collections.Derived`;
- `expand_stops` cannot be stated with the `(x : P) × Q` form §80 uses.

Checks: 4 fired: `Divides` with constructor `MkDivides quotient proof`
(Gcd:40), `is_newline` (Lines:375), `is_blank` (Fold:92), `list_append`
(Derived:103), `filter` (Derived:605), `length` (List:26), `add`
(Arithmetic:18), `sub` (Nat/Order:326) and `lt_nat` (Nat/Order:520)
exist on main 27aa7b7eb. 8 fired: the modulo-column mutation leaves
every row that never steps back across a stop unchanged, so AC-1 names
the one §80 row that distinguishes it: BS then HT from column four gives
one SP honestly and four under the mutant.

## SYMPTOM INVENTORY (append one line per hard-stop; never rewrite history)

1. §80 laws stated through a byte-value test on a literal the kernel
   cannot reduce (`not_space sp`, `is_tab sp`) — keyed on the literal
   value of an emitted byte.
