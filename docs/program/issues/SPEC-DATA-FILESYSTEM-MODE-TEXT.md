---
id: SPEC-DATA-FILESYSTEM-MODE-TEXT
title: "No catalog function renders a file's mode the way stat -c %A, stat -c %a and ls -l do. Contract GNU's ten-character mode string and the octal mode as one checked package"
status: ready
owner: spec
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils cycle runs text, filesystem, process, then depth; 2026-12-06: every package driven by a client. Cycle-5 filesystem slot: the client is examples/stat (stat -c FORMAT); ls -go is the second caller. Spec lane runway after CAT-TEXT-SHELL-ESCAPE-LEADING-HASH-TILDE. Steward measured GNU stat and ls 9.7 here 2026-12-22. Steward-framed 2026-12-22."
---

# File mode text

## Objective

Contract two pure total functions over the mode that `FileMetadata` carries,
with a `Completion laws` list, in one checked package:

- the ten-character mode string, from a `FileKind` and the twelve mode bits;
- the octal mode, from the twelve bits.

The client is `examples/stat`, for `%A` and `%a` in `stat -c FORMAT`. It is
the Ergo WP that follows and is not in this one.

## Fixed inputs (main `88bc66822`, GNU coreutils 9.7, `LC_ALL=C`)

`stat -c '%A %a'` on a regular file, after `chmod`. The first ten characters
of `ls -l` were the same on all nineteen modes measured.

| Mode | `%A` | `%a` |
|---|---|---|
| 0000 | `----------` | `0` |
| 0001 | `---------x` | `1` |
| 0010 | `------x---` | `10` |
| 0644 | `-rw-r--r--` | `644` |
| 0755 | `-rwxr-xr-x` | `755` |
| 1000 | `---------T` | `1000` |
| 1755 | `-rwxr-xr-t` | `1755` |
| 2000 | `------S---` | `2000` |
| 2755 | `-rwxr-sr-x` | `2755` |
| 4000 | `---S------` | `4000` |
| 4755 | `-rwsr-xr-x` | `4755` |
| 6711 | `-rws--s--x` | `6711` |
| 7000 | `---S--S--T` | `7000` |
| 7777 | `-rwsrwsrwt` | `7777` |

- **First character.** `-` for a regular file, `d` for a directory, `l` for a
  symbolic link. GNU prints `p`, `s`, `c` and `b` for a FIFO, a socket, a
  character device and a block device. Ken's `FileKind` reports all four as
  `KOther`, so the function prints `?` there, and the chapter names that as a
  divergence. Widening `FileKind` is not in scope.
- **Special bits.** Set-user-ID, set-group-ID and sticky replace the execute
  character of their own triple: `s`, `s` and `t` when that execute bit is
  set, `S`, `S` and `T` when it is not.
- **Carrier.** Field 3 of `MkFileMetadata` is `Option Int`, holding
  `stx_mode & 0o7777` (`spec/30-surface/38-ffi-io.md`, the ABI-S4 list). An
  absent mode is the client's to report; it is not an input here.

If a fixed input is false on the landed base, stop and report the mismatch.

## Scope

- One chapter in `spec/50-stdlib/`, one package, one seed under
  `conformance/stdlib/`, and one test with its own read-set fragment
  `scripts/ci-read-sets.d/<test-stem>.tsv`.
- Reading a mode operand (`chmod 644`, `mkdir -m`), symbolic modes (`u+x`)
  and any example are out of scope.

## Acceptance

- **AC-0 (Architect).** Rules the home, the names, the carrier for the twelve
  bits and the law list. `Int` laws are postulate-only, so the ruling says how
  a client's `Int` becomes the carrier and what happens at 4096 and above.
  The laws cover at least: the string has ten bytes, all printable; it is
  injective on the kind and the twelve bits together; and the octal digits
  read back as the mode.
- **AC-1.** The chapter states both functions and every law by public type,
  and the package proves the laws. CV and Architect review, then a Decision.
- **AC-2.** The seed and the test carry every row of the table by value, plus
  `d`, `l` and `?` on mode 0755. Two mutants, each shown red and then
  restored: printing `s` for a set-user-ID bit without its execute bit
  reddens the 4000 row, and reading sticky from the group triple reddens the
  1755 row.

## Stop

Hand back if a law needs a new primitive, a kernel change or a new class.

Checks: 3 fired: grepped `catalog/`, `examples/`, `spec/` and `conformance/`
for `rwx`; no renderer exists. 6 fired: agreement between stat and ls covers
the nineteen modes measured, not all 4096.
