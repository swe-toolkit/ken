---
id: LANG-NATIVE-FUNCTION-RECORD-CHOSEN-AT-RUN-TIME
title: "A native build refuses a record that holds a function, when a match on a number chooses the record and a loop uses it"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-LET-CONSTRUCTOR-FIELD-REPEATED]
blocks: [LANG-NATIVE-CHOSEN-RECORD-TAKEN-APART-FIRST, LANG-NATIVE-PARTIAL-CALL-IN-A-LET]
github: null
origin: "Architect evt_6e070se3q4rbg, section 5; repeated by the Steward on UNION-36's compiler, who framed it 2026-12-28."
---

# A handler that is chosen once and used in a loop

## Objective

A record or data value that holds a function, chosen by a match at run time and named
with `let`, builds natively and equals `ken run` where a loop uses it.

## Fixed inputs

```ken
data Handler = MkH (Int → Int)
fn pick (n : Int) : Handler =
  match leq_int n (3 : Int) { True ↦ MkH (λx. add_int x n); False ↦ MkH (λx. x) }
fn answer (n : Int) : Int =
  let h : Handler = pick n in sum (map (λb. run h b) (ones …))
```

- **Refused** with N0001, "Call: callee is not a closure". The program is
  `hplain.ken` in `/workspaces/ken/tmp/stw-ctorfind.0Gwf/`, with its profile.
- **Why:** native code cannot keep a function inside data that is made at run
  time. The package before this one asks that for a constructor's field
  (`storable` in `kept_functions.rs`), but not for the whole value of a `let`.
- **The same record inside `Some`** builds (`hsome.ken`, in
  `/workspaces/ken/.scratch/arch-ctorfield/`).

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Whether `storable`, asked in
  `StrictHead::enter`, is the whole repair. If the value is then written at each
  use, a costly part of `pick` must still be computed once.
- **AC-1.** Rows that build and equal `ken run` for 1 and 80 elements: the program
  above; a record with two functions and a number; a choice between three records.
- **AC-2.** No example is lost, and no landed count moves by more than the change
  explains.
- **Mutation.** Without the question the first row is refused. CI is green.

## Stop

- A program that builds on main is refused. Two programs are excepted, `cz_sel` and
  `cz_sel2`: they were made up to find the limit, and one row states their refusal
  (`evt_73cf8qzex65bk`).
- The function has to live in memory at run time. That needs a decision of its own.

Checks: 4 fired: the program was built with the compiler of UNION-36 and refused.
