---
id: LANG-NATIVE-DATA-THAT-HOLDS-ITS-OWN-TYPE-AND-A-FUNCTION
title: "A recursive function that takes a data value with a function and a list of the same type in it, such as a command with its subcommands, is refused natively"
status: ready
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-DATA-THAT-HOLDS-A-FUNCTION]
blocks: []
github: null
origin: "foundation-implementer proposed the narrower rule in the handoff of LANG-NATIVE-DATA-THAT-HOLDS-A-FUNCTION; the Architect asked for a package of its own (evt_3ce1yxw6d6tc9). Steward-framed 2026-12-31. L3."
---

# A value with its own type inside

## Objective

A recursive function that is handed such a value builds natively and equals `ken
run`:

```text
data Chain = MkChain (List Chain) (Int → Int)

fn run (b : Chain) (s : Int) (w : List Int) : Int = match w {
  Nil ↦ s;
  Cons x r ↦ match b { MkChain _ f ↦ run b (add_int x (f s)) r }
}
```

## Fixed inputs

- **Today's rule** is `made` in
  `crates/ken-elaborator/src/omega_erasure/taken_apart.rs`: a type that stands
  anywhere in its own fields is handed on whole, and native code has no value
  for the function in it. The refusal is `N0001`, "a closure cannot cross the
  boundary".
- **The control is there:** the row "its own field" of `still_refused` in
  `rt_native_data_with_a_function_handed_on.rs`. `ken run` ends with 14 and 23.
- **The rule as proposed and approved in principle:** a type stays whole only
  where it comes back while its own parts are being listed. The family is
  remembered by its id, not as the type with its arguments. Otherwise `data N a
  = MkN (N (List a)) (Int → Int)` would never end.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** The program above and one that reads a subcommand's function by its
  place in the list equal `ken run` for 0 to 3 arguments, or the second one is
  named with its refusal and the work order that owns it.
- **AC-2.** The compiler comes to an end on `Loop` directly and inside another
  type (the rows of `a_type_without_a_last_part`), and on the type `N` above.
- **AC-3.** Rows that build today have the same objects.
- **Mutation.** The family remembered with its arguments: the row with `N` does
  not end and is stopped by its time limit. CI is green.

## Stop

- The value inside the list needs a native value of its own that holds a
  function: that is `LANG-NATIVE-FUNCTIONS-IN-A-LIST-MADE-AT-RUN-TIME`.

Checks: 4 fired: the program is a row on the landed candidate, run by its author
in both lanes. 6 fired: one constructor and no index; other forms have work
orders of their own.
