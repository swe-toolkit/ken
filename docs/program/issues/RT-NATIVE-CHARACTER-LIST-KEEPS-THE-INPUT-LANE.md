---
id: RT-NATIVE-CHARACTER-LIST-KEEPS-THE-INPUT-LANE
title: "A native program that takes a character out of a list before a host call in a bracket is refused. The compiler keeps the lane of the process input for the list, though the input holds no characters"
status: merged
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-STRING-FROM-A-LIST-ELEMENT]
blocks: []
github: null
origin: "Architect evt_9y9gfspfk3qp, from runtime-implementer's measurement evt_33f28q779ajjm. Steward-framed 2026-12-26."
---

# A list of characters is never the process input

## Objective

A native program can look at a character of a text and then use a resource, as
it can with an octet after RT-NATIVE-STRING-FROM-A-LIST-ELEMENT.

## Fixed inputs (`f5ea33fb0` and its header commit)

- **The refusal.** `/workspaces/ken/.scratch/arch-gen/c_char.ken` reads a digit
  with `string_to_list_char` and `charToInt`, then calls the host in a bracket.
  N0004: "a finished Result function has an uncertified status-zero terminal".
  The same program with an octet builds.
- **Cause.** `Char` is a refinement of `Int`. In checked core a refinement is a
  `sigma`, and `checked_type_rigid_former` answers `None` for it, so a match on
  `List Char` keeps the lane of the process input.
- **Ruled (`evt_9y9gfspfk3qp`, code there, not compiled).** A `sigma` is neither
  `Bytes` nor a `Prod`, and unfolding cannot change it. So a list or a pair
  with one in it leaves the lane.

## Deliverable

The ruled change in `checked_core.rs` and in `checked_match_borrowed_lane`.
Then make the check `list_template_is_borrowed(list)` false once and run
`rt_native_list_from_matched_element`. If all 15 rows are green, remove the
three aborts for borrowed parts in primitive lowering, and correct the header
of that file. If a row is red, the aborts stay.

## Acceptance

- **AC-1.** `c_char.ken`, copied into the fixtures, builds and equals `ken run`:
  with `3` exit 0, with `4` exit 20, both print `x`. Without the test for
  `sigma` it is red with the N0004 text.
- **AC-2.** Unit rows: a `sigma`, an alias of it, and a pair with one leave the
  lane as elements of a list.
- **AC-3.** The sweep covers only programs whose lanes change, the old rule
  against the new. None is newly refused, and none runs differently.

## Stop

`c_char.ken` is still refused, or a program is newly refused or differs: hand
back to the Architect.
