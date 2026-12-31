---
id: LANG-NATIVE-PAIR-BEHIND-A-LET
title: "Ordinary code is refused natively: a recursive function gets a pair or a record that another function makes from a number of the run"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-CLASS-WITH-TWO-FIELDS-HANDED-ON]
blocks: []
github: null
origin: "Found by language-implementer beside LANG-NATIVE-CLASS-WITH-TWO-FIELDS-HANDED-ON (evt_gdxy0arms31z). Measured and Steward-framed 2026-12-30. Takes over what is left of LANG-NATIVE-PAIR-FROM-A-MATCH-ARM."
---

# A pair behind a let

## Objective

This ordinary program builds natively and equals `ken run`:

```ken
record Two2 { low : Int, high : Int }
fn go (d : Two2) (n : Nat) (acc : Int) : Int = match n {
  Zero ↦ add_int acc d.low;
  Suc m ↦ go d m (add_int acc d.high) }
fn by (n : Int) : Two2 = { low = mul_int n 3, high = add_int n 4 }

go (by (int_of (count args))) (count args) 0
```

## Fixed inputs

Each program was run with 0 to 3 arguments. The refusal is the same on UNION-67's
compiler and on the one with both candidates of the package this depends on
(`ken-dig`): E0075, `stale_field_identity_order`, "pair body has no package-owned
expected record/Sigma type". Programs, `run.sh KEN LIB.a NAME`:
`/workspaces/ken/tmp/stw-letpair.XHDR/`.

| The first argument of `go` | Native |
|---|---|
| `by` of a number of the run (`call_by`), as a plain pair (`call_by_s`) | refused |
| the same under a name (`v_let_named`), or with the number under a name (`v_name_first`) | refused |
| the same in a function of its own (`v_in_fn`, `v_in_fn_param`) | refused |
| `let n = … in { … }` written there (`v_inner_let_direct`), or in the function (`v_inner_let`) | refused |
| the same under `Some`, taken out by a match (`v_option`) | refused |
| `call_field`, `call_let`: the function comes out of a data value by a match | refused |
| the record written there (`direct`), or `by 7` (`by_const`) | right |
| a function that reads its number once (`v_one_use`) | right |
| `by` of a number of the run, given to a function without a loop (`once_by`) | right |
| a match chooses the record (`pick_go`) | right |

- **What separates them:** the refused ones reach the decoder with a `let` around the
  pair; a number that is read once, or is a constant, leaves no `let`. This is read
  off the table, not traced in the compiler.
- **Where:** `decode_supported_record_sigma_construction` in
  `crates/ken-elaborator/src/checked_core.rs` gets no expected type.
- **`cp` and `tsort`** of `examples/` stop with the same text (language-implementer).
  Whether the cause is the same is open.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0, to the Architect before code.** Which step loses the type of the pair at
  the `let`, and where it comes from after the repair. It comes from what was checked
  and is not inferred again.
- **AC-1.** Every refused program of the table is a row that builds and equals `ken
  run` for 0 to 3 arguments. The right ones stay right.
- **AC-2.** Three more forms are rows: a `let` inside a `let`; a record whose one
  field is a record made the same way; a pair with a proof in one half.
- **AC-3.** A division by zero in the field that nobody reads, and one in the number
  under the `let`, fault in both lanes, in the same order.
- **AC-4.** The order that this one takes over: `c_snd_rec`, `e_param`, `f_arm`,
  `w_fn`, `w_nested` and `c_mixed` build by now, each gets a row if it has none.
  `d_fault`, a pair with a division in one half under `Cons` in the arm of a match,
  is still refused in `tag` with the text above; it builds too.
- **AC-5.** The handoff says what `tsort` and `cp` answer after the repair: built, or
  the next refusal with its place.
- **Mutation.** Without the repair AC-1 is red with E0075. CI is green.

## Stop

- The type is not at hand in the checked form at the place of the `let`.

Checks: 9 fired: number of the run against constant, read once against twice, loop
against no loop, and record against plain pair were each measured. 3 fired: the issue
files were searched for the text of the refusal; the one order that covers it is
taken over.
