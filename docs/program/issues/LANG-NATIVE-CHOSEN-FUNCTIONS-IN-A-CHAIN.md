---
id: LANG-NATIVE-CHOSEN-FUNCTIONS-IN-A-CHAIN
title: "A native program doubles in size with every function that is chosen by an option and calls the one before: 8 such names give 1 MB, 12 do not build"
status: active
owner: language
size: M
tier: T1
gate: architect
depends_on: [LANG-NATIVE-LETS-THAT-USE-EACH-OTHER]
blocks: [LANG-NATIVE-CONSTRUCTOR-VALUES-THAT-USE-EACH-OTHER, LANG-NATIVE-FUNCTION-IN-ONE-CONSTRUCTOR-DATA-IN-ANOTHER]
github: null
origin: "Architect evt_da6xhbzj15ra and evt_7m0c4aa99j4h1; language-implementer evt_185anhsxfpab5, 2026-12-29. Repeated by the Steward. Steward-framed 2026-12-29. L1b."
---

# Functions chosen one after another

## Objective

A function that builds its answer from several functions, each chosen by an option
and each using the one before, gives a native program whose size grows with its text.

## Fixed inputs (compiler of `4a9f913a7`)

This is how a tool puts its options together: number the line or not, then mark its
end or not, then show its tabs or not.

```ken
let g1 : Int → Int = match leq_int n (1 : Int) {
  True ↦ g0; False ↦ λy. add_int (g0 y) (1 : Int) } in
let g2 : Int → Int = match leq_int n (2 : Int) {
  True ↦ g1; False ↦ λy. mul_int (g1 y) (2 : Int) } in …
```

| names | object file | with a function in both arms (`zs_no`) |
|---|---|---|
| 4 | 138,840 | 178,584 |
| 6 | 314,680 | 517,896 |
| 8 | 1,018,096 | 2,038,264 |
| 12 | not measured | not done in 40 s |

- **All that build answer as `ken run`.** On `514167030` the second column is 177 KB
  for 4 names and 1,677 KB for 8, so it doubles there too.
- **It is not the step of LETS-THAT-USE-EACH-OTHER:** its repair leaves these times
  and sizes as they are.
- **Where:** a function cannot stand in a `let` in native code, so `enter_choice`
  writes the chosen value at each use, once in each arm of the next choice.
- **Not measured:** whether `without_unread` in `kept_choice.rs` doubles by itself,
  when an arm holds the chain and also names a value that is kept once (`zs_un`).
- Programs: `plain4.ken`, `plain6.ken`, `plain.ken` and `one.sh` in
  `/workspaces/ken/tmp/stw-chosen.hEPr/`; `zs_no*`, `zs_un*` in
  `/workspaces/ken/tmp/language-lets/`; `zz_chan*` in
  `/workspaces/ken/.scratch/arch-share/p/`. Keep `ulimit -v 5000000`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Two things:
  - **The form of the repair.** `LANG-NATIVE-FUNCTION-RECORD-CHOSEN-AT-RUN-TIME`
    keeps the decision of a choice as a value and chooses at the call. Say why that
    does not end the copies here.
  - **The steps that double,** `without_unread` included, each by measurement.
- **AC-1.** Rows for the chain with 8, 16 and 40 names, equal to `ken run` with every
  option on, every option off, and one in the middle. The object for 16 names is less
  than 2.5 times that for 8.
- **AC-2.** The same with a function in both arms, and with a value kept once beside
  the chain in an arm.
- **AC-3.** Each choice is made once for one element and for 80, by a count of work.
- **AC-4.** The programs of `examples/` that build natively give the same objects, or
  smaller ones.
- **Mutation.** The old step turns AC-1 red by size. CI is green.

## Stop

- A function would have to live in memory at run time. That needs a decision of its
  own.

Checks: 4 fired: six programs were built and run here in both lanes; 12 names were
not. 3 fired: `docs/program/issues` was searched for chosen functions; the two
nearest packages are named above.
