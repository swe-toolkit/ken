---
id: RT-CONSOLE-WRITE-LOST-UNFINISHED-LINE
title: "A write to standard output says Ok while an unfinished line is still in the host's buffer, and the error at exit is dropped. cat, tail, tac and others lose output and exit 0. Report the failure from the write"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "ergo-implementer evt_1s9dbxk94r9pg (cat, head), found in APP-COREUTILS-LOST-OUTPUT-SHARED. Widened by the Steward's measurement 2026-12-24."
---

# A write that says Ok has been written

## Objective

When a write to standard output cannot be delivered, the program is told, also
if the text does not end in a newline. This holds in `ken run` and natively.

## Fixed inputs (main `dea027c11`)

Each tool wrote an unfinished line into `/dev/full` under `ken run`. GNU 9.7
gives `write error` and exit 1 in every case.

| Ken tool | Exit |
|---|---|
| `cat`, `head`, `tail`, `tac`, `expand`, `unexpand`, on a file holding `x` | 0, no message |
| `basename -z`, `dirname -z`, `base64 -w0`, `base32 -w0` | 0, no message |
| `echo -n`, `printf`, `seq -s,`, `tee` | reported |
| `cat` on a file holding `x` and a newline, the control | reported |

- The tools in the third row call `flush` or end the line. The others do not.
- `console_write` uses Rust's `io::stdout()`, which holds an unfinished line and
  returns `Ok` (`ken-interp/src/eval.rs`, `ken-host/src/abi_v1.rs`).
- Natively, `finalize_resources` flushes at exit and drops the error.
- The native lane has the same code but was not run. Neither was a write larger
  than the buffer.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** The proposed form: `console_write` to
  standard output flushes before it returns, in both lanes. The Architect rules
  on that, and on the bytes that stay in the buffer after a failed flush: a later
  write must not deliver them after the program was told that they were lost.
- **AC-1.** Each of the ten silent tools now ends as it already does when a
  finished line is lost, and never with exit 0. No tool source changes for this.
  One native row covers a small program. Some tools (`expand`, `nl`, `join`) end
  that case with exit 3 and no message; that is not part of this package.
- **AC-2.** Measure a program that writes one byte 100,000 times with no newline,
  before and after, into a file and a pipe. State the cost.
- **AC-3.** Taking the flush out reddens a row in each lane. The order of output
  between the two standard streams is unchanged in the existing rows. CI is green.

## Stop

- AC-2 shows a tool in `examples/` more than twice as slow on ordinary input.

Checks: 3 fired: 30 commands of the tools in `examples/` were run into
`/dev/full` beside GNU: 10 were silent and 5 reported. The other 15 say nothing:
12 stopped at an option or operand that Ken's tool does not take, and 3 gave only
an exit code. 8 fired: `cat` with and without the final
newline differs in that byte alone.
