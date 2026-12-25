---
id: RT-NATIVE-CONSOLE-READ-INSIDE-BRACKET
title: "native-build refuses a program that reads standard input while a buffer or a mapping is open, although writing there works; tree_mirror reads its exclusions that way"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: []
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Found by the Steward 2026-12-25 while reducing RT-NATIVE-FREEZE-WRITE-THEN-RECURSION. L1b, Linux ABI exit program (operator 2026-11-27). Steward-framed 2026-12-25."
---

# Read standard input while a resource is open

## Objective

A program that calls `read ConsoleStream.Stdin n` in the body of `withBuffer` or
`withMapping` builds natively and equals `ken run`.

## Fixed inputs (main `8f1564fb8`)

The refusal is `N0003`, "seat Argument(0) of ConsoleRead needs ConstructorTag, which
it cannot observe in CarriedWord". Programs, `run2.sh` and `res.txt` are in
`/workspaces/ken/tmp/stw-freeze.JVi7`; `run2.sh` feeds `zz` on standard input.

| Program | What it does | Native |
|---|---|---|
| `t_read_ignored` | in `withBuffer`: read, ignore the answer, end | refused |
| `j_read_only`, `r_in_proc` | the same, prints the octets; `read` in its own `proc` | refused |
| `w2_mapping` | as `t_read_ignored`, in `withMapping` | refused |
| `y_exclusions` | `read_exclusions` of `tree_mirror`, unchanged | refused earlier, N0001 |
| `p_outside_inline`, `q_outside_proc` | the same read without a bracket | builds, equal |
| `s_write_inline` | in `withBuffer`: a write to a named stream | builds, equal |
| `x_is_terminal` | in `withBuffer`: `is_terminal ConsoleStream.Stdin` | builds, equal |

- The stream is a literal in every program. So the seat table's demand for a known
  constructor is met in the source, and is lost on the way for `read` alone.
- `ConsoleWrite` 0 and `ConsoleIsTerminal` 0 have the same entry (`tag`) in
  `planning/static_transition/effects.rs`, and build.
- **Not known:** where the literal stream becomes a carried word.
- `examples/tree_mirror/tree_mirror.ken` line 228 reads like this inside
  `withMapping`, with a computed size. The refusal of `y_exclusions` is another one
  ("Closure: a closure cannot cross the boundary") and not part of this package.
- The language union with `LANG-NATIVE-BIND-FUNCTION-PARAMETER-CALL` (`f86b75cf3`)
  refuses `t_read_ignored` with the same text.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Where the stream loses its constructor, why
  `read` differs from `write`, and whether to keep it or to let the seat read a
  carried tag.
- **AC-1.** The programs refused with this text build and equal `ken run`, on empty
  standard input and on `zz`. The others still do.
- **AC-2.** One row reads standard input to its end, with a computed size, through
  a loop inside one bracket. If something else refuses it, quote that.
- **AC-3.** The repair undone, AC-1 is red with the text above. If the seat now
  reads a carried tag, a word that is no stream is still refused at run time. CI is
  green.

## Stop

- A second refusal stands behind this one in `t_read_ignored`.

Checks: 9 fired: the bracket, the operation and the stream were each changed alone,
with the results above. 3 fired: no other node names this text for `ConsoleRead`.
