---
id: APP-COREUTILS-SPLIT-PIECE-IS-THE-INPUT
title: "split compares its input with a piece by name before it opens the piece. If the names change in between, the piece can go over the input"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [RT-FS-METADATA-OF-AN-OPEN-FILE]
blocks: []
github: null
origin: "foundation-implementer evt_2g0t6qy4bc2n1; the Architect kept it apart from RT-FS-OPEN-AN-EXISTING-FILE-TO-WRITE (evt_1a3kv51w90e7c). Steward-framed 2026-12-26."
---

# A piece is compared with the input before it is emptied

## Objective

`split` never empties the file that it reads, whatever happens to the names.

## Fixed inputs

- `split` opens each piece with `CreateOrTruncate`, so the file is empty as soon as
  it is open. The look that compares it with the input comes before, by name. The
  text of `split.ken.md` states the gap.
- `CreateOrKeep` and `setLength` are on `main`. With RT-FS-METADATA-OF-AN-OPEN-FILE
  a handle that is open to write says which file it is.
- GNU `split` opens the piece without emptying it, compares the two open files, and
  empties it then.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** A piece is opened with `CreateOrKeep`, compared with the input by handle,
  and emptied only when they differ. When they are the same file, the message and
  exit code are GNU's, and the input keeps its octets.
- **AC-2.** The row that swaps names in the METADATA package gets one more swap: the
  piece's name leads to the input only while the piece is opened. It is red with the
  old order.
- **AC-3.** The rows against GNU stay green, among them pieces that exist and are
  longer than the new one. The text drops the gap.
- **AC-4, two other pages.** `pwd.ken.md` and `printenv.ken.md` say that their
  native build is refused. RT-NATIVE-LIST-HEAD-FROM-CARRIED-LIST removed that
  refusal, and both build (adversary, `evt_6ry2d0qnzhgyk`: 101 s and 172 s of processor time).
  The findings say what holds now, after one build of each. `env.ken.md` quotes the
  same refusal: one build with a limit of 30 minutes, and the page gives its result.

## Stop

- A piece of a kind that `CreateOrKeep` refuses worked before.

Checks: 2 fired: the order of look and open is the implementer's report, and the text
of the tool says the same; I have not run the swap.
