---
id: APP-COREUTILS-CUT-LF-DELIMITER
title: "examples/cut accepts LF as its delimiter and prints every line unchanged, exit 0, where LC_ALL=C cut prints the selected lines. Refuse an LF delimiter with exit 2"
status: closed
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-TAIL-CUT]
blocks: []
github: null
origin: "Adversary evt_55wngqq84b56e on APP-COREUTILS-TAIL-CUT 2cd119ee7 (silent wrong output, exit 0). Steward-framed, 2026-12-14."
---

# cut: refuse an LF delimiter

**Closed without landing (Steward, 2026-12-28).** `APP-COREUTILS-CUT-DROP-IN` takes
its place: `cut` answers as GNU does, so with an LF delimiter the fields are the
lines of the whole input. The refusal asked for here is withdrawn.

## Objective

`ken run examples/cut/cut.ken -- -d $'\n' -f LIST FILE` exits 2, writes
nothing to stdout, and writes `invalid delimiter: ` followed by the LF
byte and an LF to stderr, the same refusal as `-d ''` and `-d ,,`.
Today it exits 0 and prints every line unchanged. `LC_ALL=C cut` treats
the whole input as one record whose fields are its lines, so on
`a\nb\nc\n` with `-f 2` it prints `b\n`.

## Settled inputs (measured at `2cd119ee7`)

- `delimiter_byte` (`examples/cut/cut.ken`, about line 141) accepts any
  single byte, including 10.
- `cut_file` splits the file into lines first, so `cut_line` never sees
  a delimiter in a line and prints it unchanged.
- `crates/ken-cli/tests/cat_coreutils_cut.rs` (about line 216) tests
  only `""` and `",,"` as invalid delimiters.

Refusal is chosen over GNU's whole-input mode. The README's contract is
per-line field selection; a second record model for one delimiter is
out of scope. Treat anchors as perishable; if a fixed input is false on
the landed base, stop and report.

## Deliverable

`delimiter_byte` refuses byte 10. The README states that an LF
delimiter is refused with exit 2.

## Acceptance

- **AC-1.** The invalid-delimiter loop in `cat_coreutils_cut.rs` gains
  the LF row: exit 2, empty stdout, the exact stderr above.
- **AC-2.** Mutation: let `delimiter_byte` accept byte 10 again; the LF
  row reddens, then restores green.
- **AC-3.** The existing cut rows, including the GNU-equality vectors,
  stay green. Full CI green on the exact candidate.

## Stop conditions

- Refusing byte 10 changes any existing row's output: report it to the
  Architect.
