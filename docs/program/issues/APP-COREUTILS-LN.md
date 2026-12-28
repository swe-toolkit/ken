---
id: APP-COREUTILS-LN
title: "Add ln: hard and symbolic links, into a directory or under a new name, with -f that replaces by a rename"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [RT-FS-MAKE-A-LINK]
blocks: [APP-COREUTILS-LN-SAME-NAME-BY-ANOTHER-PATH]
github: null
origin: "Operator 2026-12-18: coreutils cycle, filesystem slot. Steward measured GNU ln 9.7 here, LC_ALL=C, 2026-12-28. Steward-framed 2026-12-28."
---

# ln

## Objective

A new literate tool, `examples/ln/ln.ken.md`, that makes links as GNU `ln` does.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`)

**All 86 measured cases** are in `/workspaces/ken/tmp/stw-ln-gnu.Rv9n/out.txt`,
made by `m.sh` beside it: command, exit, both streams and what changed. The
fixture has files `f`, `g`, `d/x`, directories `d`, `e`, and links `lf` to `f`,
`ld` to `d`, `dang` to nothing. Take the rows from there. The ones that shape
the tool:

**Command line.** `ln [-sfnvTLP] [-t DIR] TARGET... [LINK|DIR]` with the long
names of these options. One operand makes the link in `.`. `--` ends the options.

| command | result |
|---|---|
| `ln lf n`, `ln -L lf n` | `n` is a second name of the link; of `f` |
| `ln -s e ld`, `ln -sn e ld` | makes `d/e`; `ld`: `File exists` |
| `ln -sfn e ld`, `ln -sf f dang` | the link itself is replaced |
| `ln -sv f n`, `ln -v f n` | stdout `'n' -> 'f'`; `'n' => 'f'` |
| `ln -s d/x .` | `./x`, whose text is `d/x` |
| `ln none f d` | one error, `d/f` is made, exit 1 |

**Errors**, each `ln: ` and exit 1:

| command | text |
|---|---|
| `ln f g`, `ln -s f g` | `failed to create hard link 'g': File exists`; `… symbolic link …` |
| `ln f none/n` | `failed to create hard link 'none/n' => 'f': No such file or directory` |
| `ln d n` | `d: hard link not allowed for directory`, the name not quoted |
| `ln none n` | `failed to access 'none': No such file or directory` |
| `ln -f f f` | `'f' and 'f' are the same file` |
| `ln -sfT e d` | `d: cannot overwrite directory` |
| `ln -f f f d` | `will not overwrite just-created 'd/f' with 'f'`; the first is made |
| `ln -t f g` | `target 'f' is not a directory` |

**Replacing.** With `-f` the old entry stays until the new one is in its place:
the tool makes the link under an unused name in the same directory and renames it
over the old one. `rename_file` moves a symbolic link itself.

**Divergences to state**, each with its own row: `-b`, `-S`, `--backup`, `-i`,
`-r`, `-d` and `-F` are refused by name, exit 1, before anything is made. Paths
stay inside the working directory; **the text of a symbolic link may lead
anywhere.** The standing list for coreutils tools applies.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Every row matches GNU's entries, stdout, stderr and exit in `ken run`.
  Expected bytes are recorded constants; no test runs a system tool.
- **AC-2.** After each error row, every old entry is as before. A failed rename
  leaves no entry of the tool behind. The page says what another process can
  overtake.
- **AC-3.** One native build is tried with `ln -s f n`. The handoff gives the
  first refusal, or that it builds, or that it did not finish and the time.
- **AC-4.** Mutations, each red on a named row and green on restore: `-n`
  ignored; `-f` removes first and then makes the link, on a row whose link
  cannot be made; the check for a name already made is dropped. CI is green.

## Stop

- A row needs a host operation that is not there.

Checks: 4 fired: `rename_file` acts on a symbolic link itself (spec 38 §1.12), so
replacing one is possible. 8 fired: `ln -s e ld` against `ln -sn e ld` separates
following the destination from treating it as a name.
