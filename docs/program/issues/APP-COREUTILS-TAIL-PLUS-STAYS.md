---
id: APP-COREUTILS-TAIL-PLUS-STAYS
title: "tail forgets the + of an earlier -n or -c, so tail -n +3 -n 2 f writes the wrong lines with exit 0. It also does not read a first argument -c or - the old way when _POSIX2_VERSION asks for it"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-TAIL-FOLLOW]
blocks: []
github: null
origin: "Adversary evt_a8mx3maxzt0j, the hunt of a85902b36; GNU's answers measured by the Steward 2026-12-27. L3b, the parity tool of cycle 12."
---

# The + of an amount stays

## Objective

`examples/tail/tail.ken.md` reads several amounts, and the two short old forms, as
GNU `tail` 9.7 does.

## Fixed inputs

- **GNU's answers:** `/workspaces/ken/tmp/stw-tail-plus.9S4Y/measure.sh`, output in
  `out.txt`, 113 command lines. `f` holds the lines 1 to 15.
- **Once one `-n` or `-c` has a `+`, each later one counts from the start too,**
  whether it has a `+`, a `-` or no sign, and whether it counts lines or octets.
  The last number and the last unit count:

| Command | GNU 9.7 | The tool |
|---|---|---|
| `tail -n +3 -n 2 f`, `-n +3 -n -2 f`, `-c +20 -n 2 f` | from line 2 on | the last 2 lines |
| `tail -n +14 -c 2 f` | from octet 2 on | the last 2 octets |
| `tail -n +3 -n 0 f` | everything | nothing |
| `tail -n 2 -n +14 f` | from line 14 on | the same |

- **With `_POSIX2_VERSION` below 200112,** a first argument `-c` or `-` that has at
  most one operand after it is an old form:

| Command | 199209, 200111 | 200112, 200809, unset |
|---|---|---|
| `tail -c f` | the last 10 octets of `f` | `invalid number of bytes: 'f'`, exit 1 |
| `tail - f` | the last 10 lines of `f` | standard input, then `f`, with headers |
| `tail -c` | the last 10 octets of standard input | `option requires an argument -- 'c'` |
| `tail -c f f` | `invalid number of bytes: 'f'` | the same |

- **In the tool:** `parse_amount` and `with_amount` replace the earlier amount whole;
  `old_amount` answers `NotOld` for `-` and `-c` at once. The page states "The last
  of `-n` and `-c` counts".

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Every command line of `out.txt` that ends by itself is a row of
  `gnu.txt`, or has one already, and agrees in output, message and exit code.
- **AC-2.** The page states the rule of the `+` and the two old forms.
- **AC-3.** Mutations: an amount that forgets the earlier `+` reddens a row, and an
  `old_amount` that ignores the version reddens another.
- **AC-4.** A sweep, not committed: 300 random lines of one to four amounts, old
  forms and versions, against GNU. No difference is left without a stated reason.
- **AC-5.** `tail -f -s 0x1000.` followed by 65,536 zeros waits, as in GNU; today it
  spins (Architect, `evt_4kgqma0cdva28`: `largest_exponent` is too small for a
  hexadecimal number). A row shows the wait, since the output is the same.
- **AC-6.** CI is green.

## Stop

- A command line of `out.txt` needs an operation that the host does not have.

Checks: 4 fired: `_POSIX2_VERSION` is read by the tool already, for `+N`. 6 fired:
the sign was tried with lines, octets, `-z`, `--lines=`, two files and operands
between the options. 7 fired: the control `-n 2 -n +14` agrees today and must still.
