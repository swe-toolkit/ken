---
id: LANG-NATIVE-FOLD-IN-A-CONTAINER-ANSWERS-A-STORED-FUNCTION
title: "A fold whose child stands in a container is refused if it answers data that holds a function: a closure cannot cross the boundary"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-A-STORED-FUNCTION-AND-WHAT-IT-COMPUTES]
blocks: []
github: null
origin: "Architect evt_636hsj3zzhctg, 2027-01-02; built again and Steward-framed the same day. L1b."
---

# A tree's fold answers data with a function, also when the child is in a container

## Objective

A fold that answers a choice or a record holding a function builds natively when the
child stands in a container, as it does when the child is a field of its own.

## Fixed inputs

- **The program.** `box_once`:

  ```text
  data Pick = Nope | Has Int (Int → Int)
  fn run (p : Pick) : Int = match p { Nope ↦ 4; Has n f ↦ f n }
  data Bx a = MkBx a
  data R = E Int | N Int (Bx R)
  fn fold (t : R) : Pick = match t {
    E v ↦ Has v (λk. add_int k 1);
    N x c ↦ match c {
      MkBx b ↦ Has (run (recursive result for b)) (λk. add_int k x) } }
  ```

  It is refused with N0001, "a closure cannot cross the boundary: it is
  runtime-local". `ken run` answers 24, 25 and 28 for 0 to 2 operands.
- **Two more are refused the same way:** a container with two fields (`box_two`) and
  a result that is read twice (`two_once`). The report adds
  `Option (Int → Int)` in place of `Pick`.
- **The gap is old.** The compilers of UNION-94 and UNION-99 refuse all three with
  the same words. The same `Pick` with recursion over a `Nat` or a plain choice
  builds and answers right.
- **A debug build of `ken` panics** at the `debug_assert!` in `refused()`
  (`crates/ken-elaborator/src/omega_erasure/stored_functions.rs`): the kernel cannot
  infer an introduction form. The prototype of the package this one depends on
  panics too. So the rewrite makes a term that the kernel refuses, and the release
  build falls back to the old path.
- **Programs:** `/workspaces/ken/tmp/stw-pick.LL53/`, a copy of the Architect's.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0, before code.** The first term that the kernel refuses, printed, and the
  step of the rewrite that makes it. It goes to the Architect with the repair.
- **AC-1.** `box_once`, `box_two`, `two_once` and the form with `Option` build and
  equal `ken run` for 0 to 2 operands. The debug build does not panic.
- **AC-2.** The repair undone makes the rows of AC-1 red.
- **No program that builds today is refused.** CI is green.

## Stop

- The term is right and the kernel refuses it: say which rule refuses it, and stop.

Checks: 4 fired: three refused programs and one control were built here with two
compilers; the panic is the report's.
