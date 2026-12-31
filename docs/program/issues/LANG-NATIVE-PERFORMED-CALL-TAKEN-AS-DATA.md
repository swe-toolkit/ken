---
id: LANG-NATIVE-PERFORMED-CALL-TAKEN-AS-DATA
title: "tee, tail and shuf are refused natively with the message that a call performs a HostIO computation where it is built, though each of the shapes in them builds alone"
status: ready
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [LANG-NATIVE-LIBRARY-FUNCTION-COMPUTES-BETWEEN-ITS-ARGUMENTS]
blocks: []
github: null
origin: "First native refusal of examples/tee, tail and shuf, measured by the Steward 2026-12-31 for the operator's ruling of that day: clear the common native refusals before linux ABI 2. L1."
---

# A performed call in a loop that opens, writes and goes on

## Objective

The shape that stops `tee`, `tail` and `shuf` builds natively and equals `ken run`.

## Fixed inputs

- **The refusal,** E0079: `[host_computation_as_data]`, "the call at checked path ..
  performs a HostIO computation where it is built". It stands in `main` for `tee` and
  `shuf` and in `tail_each` for `tail`, after the functions of the program have been
  put into each other.
- **Smaller forms of the tools,** in `/workspaces/ken/tmp/stw-refused.NHY2/p/`, built
  with `bash t/go.sh NAME` (`K` and `LIB` name the compiler; 20 to 60 s each):

| Program | What is left | Refused in |
|---|---|---|
| `tee_rep` | `tee` that only replaces files | `open_replaced`, a shorter path |
| `tee_rep2` | the same, the kept writer as a written `λ` | the same place |
| `shuf_put` | `shuf` that writes to standard output only | `main` |
| `shuf_one` | `shuf` that writes a text in one piece | `main` |

- **`shuf` itself** has first `repeat_turns requires a host-lowered closure at formal
  parameter 4`, in `write_pieces`. `shuf_put` and `shuf_one` don't get there.
- **Shapes that build and equal `ken run`,** so none of them is the cause alone:
  `s_chain` (a loop handed the rest of the work as a function), `n_chain` (the
  same with `writeNextBytes` in a file and a buffer), `s_step` (`repeat_turns`
  with a partly applied step), `l_plain` (a loop goes on through a parameter
  that is a computation), `l_writer` (the same with the writer as a parameter),
  `l_body` (the same with the whole body as a parameter).
- `tee_app`, the half of `tee` that appends, has another cause:
  `LANG-NATIVE-FUNCTIONS-IN-A-LIST-MADE-AT-RUN-TIME`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** A program of at most 40 lines with each
  cause, found by cutting down `tee_rep` and `shuf_put`, and the place that
  refuses it. If the three tools have different causes, this package takes the
  one that stops most of them, and the handoff names the others with their small
  programs.
- **AC-1.** The small programs build and equal `ken run`; an action that is only
  handed over and never reached is not performed.
- **AC-2.** `tee_rep`, `shuf_put`, `tail` and `shuf` are built once each: each equals
  `ken run`, or its next refusal is quoted.
- **Mutation.** Without the repair AC-1 is red. CI is green.

## Stop

- A program would perform an action earlier than `ken run`, or twice.
- A program that builds today is refused.

Checks: 4 fired: all programs above were built here with the compiler of
PARTLY-APPLIED, and the six that build were run in both lanes.
