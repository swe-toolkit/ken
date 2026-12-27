---
id: RT-CONSOLE-READ-TAKES-NO-MORE-THAN-IT-RETURNS
title: "A console read takes 8,192 octets from standard input and hands out only what was asked, so a program loses input that belongs to the next command, and gets a short read where more is there. dd then writes other octets than GNU with exit 0"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: []
blocks: [APP-COREUTILS-DD]
github: null
origin: "ergo-implementer evt_d9966w3ax0pz, the Stop condition of APP-COREUTILS-DD; reproduced by the Steward 2026-12-27 with the landed head."
---

# A read takes what it returns

## Objective

`ConsoleOp.Read` on standard input takes from the system exactly the octets that
it returns, in both lanes. `dd` and `head -c` then leave the rest of their input to
the command that follows, as GNU does.

## Fixed inputs

- Both hosts read through `io::stdin().lock()`, a buffered reader of the Rust
  library: `ken-interp/src/eval.rs`, `console_read` of the process host, and
  `ken-host/src/abi_v1.rs`, `console_read`. Nothing else in the two crates reads
  standard input.
- **Measured,** `big` a file of 35,000 octets, under `ken run`:

| Command | GNU 9.7 | Ken |
|---|---|---|
| `(head -c 7 >/dev/null; head -c 7) <big`, the first `head` ours | octets 8 to 14 | octets from 8,193 on |
| `dd bs=3000 count=3 <big` | 9,000 octets | 8,192 octets, exit 0 |
| `dd bs=3000 skip=3 count=1 <big` | 3,000 octets | 3,000 other octets, exit 0 |

- `head` asks for 4,096 octets at a time (`readStdinChunk`), so it needs its own
  repair. GNU leaves a file of 35,000 octets at 7, 0 and 5,000 after `-c 7`, `-c 0`
  and `-c 5000`.
- `ken_host::write_stdout_v1` is one function that both lanes call to write to
  standard output without a buffer.
- **A closed standard input reads as empty today,** and the coreutils pages state
  that. The library's reader makes it so; a direct read gives an error. It stays as
  it is: this package changes no answer but the ones above.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** One function in `ken-host` reads descriptor 0 with one `read`, and both
  lanes call it. A read of 0 octets, end of input, a closed descriptor, a folder as
  standard input and an interrupted read answer as before.
- **AC-2, spec first.** Spec 36 says that a read takes no more than it returns, and
  that it may return fewer than asked. The CV approves the sentence.
- **AC-3.** Rows in both lanes with a real descriptor, a file and a pipe: two
  programs that share the input, a program that starts a child which reads on, and
  a read across octet 8,192 of a file.
- **AC-4.** Mutation: the buffered reader turns the shared-input rows red.
- **AC-5.** The time of `cat`, `wc` and `head` on 10 MB from standard input is
  given before and after. A tool that reads in small pieces and becomes slower by
  more than a tenth is named.
- **AC-6.** `head -c 7`, `-c 0` and `-c 5000` leave a shared file where GNU does, as
  rows. `head -n` keeps the divergence that its page states: it would have to move
  standard input back.
- **AC-7.** CI is green.

## Stop

- A landed tool depends on the short read at octet 8,192.

Checks: 3 fired: `stdin()` stands at one read in each host crate; the REPL has its
own. 4 fired: `write_stdout_v1` exists and both lanes use it. 8 fired: a row whose
input is shorter than 8,192 octets and not shared passes with the fault.
