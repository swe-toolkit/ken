---
id: APP-COREUTILS-CAT-IS-PROVED
title: "cat is the first tool whose page proves what it prints, for all files and options, and shows a reader what Ken is for"
status: active
owner: ergo
size: M
tier: T1
gate: architect
depends_on: [CAT-HOST-MODEL, CAT-COMMAND-LINE-DESCRIBED-OPTIONS, CAT-SYSTEM-IO-OPERAND-SOURCE]
blocks: [APP-COREUTILS-PROOFS-FOR-THE-TOOLS-AT-PARITY]
github: null
origin: "Operator 2026-12-31: \"yes, schedule the host model and cat proofs, and include proofs in the coreutils program in addition to breadth and GNU equivalence.\" Steward-framed the same day. L3b."
---

# What cat does, proved

## Objective

The page of `examples/cat` states in a few short theorems what the program does,
and the kernel checks them.

## Fixed inputs

- **What is printed is pure already:** `render`, `render_octet` and
  `chunk_rendered` compute it from the options, a cursor and the octets.
  Theorems about them need no model.
- **The rest is an action,** proved against `CAT-HOST-MODEL`.
- **The recorded GNU rows stay.** A theorem says what the program does; the rows
  say that GNU does the same.

## Deliverable, in three candidates

1. **The pure part. It needs only the option library:** without options the
   output is the input; the output does not depend on where the input is cut
   into pieces; the numbers go up by one from 1; `-s` leaves no two blank lines
   together; `-v` leaves no control octet but newline and tab.
2. **`cat` reads its operands through the package**
   (`CAT-SYSTEM-IO-OPERAND-SOURCE`), whose laws the last candidate uses. AC-3
   decides. An empty name gets the message of GNU.
3. **The whole program, against the model:** the output is the rendered content
   of the operands in order; an operand that cannot be read gives one message,
   and the others are still printed; the exit code is 0 exactly if nothing
   failed.

The first candidate holds three things beside the page (Architect
`evt_2658fzr87ap04`): the catalog page `Data.Binary.EveryOctet`, the law
`visible_under_v` in `Data.Text.Visible`, and law 13 in chapter 85. The theorem
about `-v` asks that the octets are among the 256, since the kernel does not
know it by itself, and the page says so.

## Acceptance

- **AC-1.** Each statement above is a named claim on the page, with a proof and
  no `Axiom`. The proofs of the third candidate stand beside the page, in
  `examples/cat/cat_proof.ken.md`; a test joins the two and checks them
  (Architect `evt_2a1s44p854gxs`). If a statement is false, the handoff shows
  the case; it is a fault of the tool or a statement to correct.
- **AC-2.** A section near the top gives the theorems in words, each with its
  name, and what is not proved: that Linux answers as the model does, other
  programs that change a file meanwhile, signals.
- **AC-3.** Every recorded row stays, and the native build has the size and the
  speed it had, within 2 percent.
- **AC-4.** The time of `ken check` on the page is in the handoff, before and
  after.
- **Mutation.** For three theorems, one fault in the program that makes the
  proof fail to check. CI is green.

## Stop

- A proof needs a change of the program that makes it slower or harder to read.

Checks: 3 fired: the pure functions were listed from the page. 8 fired: each
theorem has to fail for a program with a fault.
