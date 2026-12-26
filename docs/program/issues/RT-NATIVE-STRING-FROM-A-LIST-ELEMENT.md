---
id: RT-NATIVE-STRING-FROM-A-LIST-ELEMENT
title: "A native build refuses string_to_list_char and bytes_encode on a String that comes out of a list, so no program can join a list of texts, and datagram_probe cannot build. Accept it, as Bytes already is"
status: merged
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-RELAY-RESUME-ROW-NAMES-SPECIALIZATION]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "runtime-implementer, datagram_probe's next refusal after the relay repair (evt_243z56dx1p6sm). Small programs by the Steward, 2026-12-25."
---

# A text from a list, in a native program

## Objective

A `String` that a program takes out of a list can be given to
`string_to_list_char` and `bytes_encode`, natively as in `ken run`.
`datagram_probe` gets past this refusal.

## Fixed inputs

- **The program,** on `b3d5b50da` and on the language union alike:

```ken
fn count (ws : List String) (seen : Int) : Int =
  match ws {
    Nil ↦ seen;
    Cons w rest ↦ count rest (last (string_to_list_char w) seen)
  }
```

- **The refusal:** `string_to_list_char only supports String arguments in native
  lowering`. `bytes_encode w` is refused in the same way, with its own name.
- **What builds:** the same loop over a `List Bytes` with `bytes_length`,
  `bytes_to_list`, `bytes_concat` or `bytes_decode`, each equal to `ken run`;
  and a function that only returns the element.
- **Likely cause, not proven:** the element arrives as
  `Lowered::BorrowedNativeValue`. `run_time_bytes` in
  `lowering/core/primitive/text.rs` has an arm for it;
  `lower_string_to_list_char` and the text operations beside it do not.
- Programs and results are in `/workspaces/ken/tmp/stw-strs.56gx/`
  (`w4_view_in_loop`, `v3_join_literals`, and `s1` to `s7` without `s2`, which
  is not a valid program). `join_words` in `examples/datagram_probe` is the real
  one.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0: ruled** in `evt_15e51cbransbj`. The refused code can never run: process
  input holds no `String`. A match on a list or pair whose type cannot come from
  process input leaves the input lane, by a rule in erasure. `byte_length` and
  `char_length` at run time are refused for another cause and are out.
- **AC-1.** Rows compare `ken run` and native for `string_to_list_char` and
  `bytes_encode` on an element of a written list and of a list made at run time,
  with an empty text, ASCII, and characters of two, three and four octets; also
  for an alias of `String` and for a pair that holds one. The unit rows of the
  ruling say which types leave the lane and which keep it.
- **AC-2.** `join_words` as it stands in `datagram_probe` builds in a small
  program and agrees. The handoff quotes the next refusal of `datagram_probe`,
  or says it builds.
- **AC-3.** The five mutations of the ruling, each red at the row it names. The
  rows over `argv` and `env` stay green. CI is green.
- **AC-4.** All 739 programs against the base: none is newly refused or runs
  differently. The handoff names those that were not compared.
- **AC-5.** Programs A, B and `br_dir` of
  `RT-NATIVE-PRIMITIVE-ELEMENT-LIST-BORROWED-LANE` build and equal `ken run`; that
  package then closes with this one. If one still stops, the handoff gives its
  next refusal, and that package stays open for the rest.

## Stop

- The element's memory can be released while the text is still read.

Checks: 4 fired: the small programs were built with the landed compiler. 7
fired: the sibling operations were probed; `List Bytes` builds and `List String`
does not. 3 fired: `RT-NATIVE-LIST-HEAD-FROM-CARRIED-LIST` does not cover it,
its compiler refuses the program too.
