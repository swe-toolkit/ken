---
id: APP-COREUTILS-CHMOD
title: "The chmod client: set the mode of files, and with -R of whole trees, by number or by clauses such as u+x,go-w, as GNU chmod 9.7 does"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [APP-COREUTILS-RM, APP-COREUTILS-LOST-OUTPUT-SHARED]
blocks: []
github: null
origin: "Cycle 10, filesystem slot (operator 2026-12-18). Steward-framed 2026-12-25; GNU 9.7 measured the same day."
---

# The chmod client

## Objective

A new tool, `examples/chmod/chmod.ken.md`, literate as `examples/rm/rm.ken.md` is.
With `LC_ALL=C`, `chmod [-R] [-v] [-c] [-f] [--] MODE FILE...` writes what GNU
`chmod` 9.7 writes, exits as it does, and leaves the same modes.

## Fixed inputs

- **Operations.** `change_mode` and `file_metadata` in
  `Capability.Filesystem.Authority`; `examples/tree_mirror` calls both.
  `change_mode` takes 0 to 7777 (octal) and refuses the root directory `.`.
- **GNU's answers.** 37 commands with output and exit are in
  `/workspaces/ken/tmp/stw-chmod-gnu.5Ti2/out.txt`. They ran in one shell, umask
  022, in the UTF-8 locale, so its quotes are not the ones of `LC_ALL=C`. Rerun each
  in a new folder. Among them:

| Command | Result |
|---|---|
| `chmod -v go-r f`, from 744 | `mode of 'f' changed from 0744 (rwxr--r--) to 0700 (rwx------)` |
| `chmod a=rX f d` | `X` gives execute to `d`, and to `f` only if it had one |
| `chmod 755 d`, from 2755 | `d` stays 2755; `chmod 00755 d` clears the bit |
| `chmod 9 f`, `u+q`, `77777` | `invalid mode` and the `Try` line, exit 1 |
| `chmod 000 l`, a link to `f` | `f` changes, the link does not |
| `chmod 644 dl`, dangling | `cannot operate on dangling symlink 'dl'`, exit 1 |
| `chmod -v 644 f nope` | changes `f`, reports `nope` twice, exit 1 |

If a fixed input is false on the landed base, stop and report the mismatch.

## Accepted divergences, each with its own row

- An absolute operand, and a link that leads out of the directory, are refused.
- **A clause without `u`, `g`, `o` or `a`** (`+x`, `-w`) goes by the umask, which a
  program cannot read. The tool refuses it, changes nothing, exits 1, and says to
  write `a+x`. It never guesses.
- Long options, `--reference` included, are refused as unknown options are.
- The standing list of divergences (`evt_3bjbtwcp2k4n4`) applies.

## Acceptance

- **AC-1.** Rows against GNU in the interpreter for every command in that file that
  is not a stated divergence: stdout, stderr, exit and the modes afterwards.
- **AC-2.** The mode reader is a function without effects. A row compares it with GNU
  for every mix of `ugoa`, `+-=` and `rwxXst` or a copied class, on a file and on a
  directory, from modes 0, 644, 755 and 7777.
- **AC-3, the safety row.** A tree holds links to a file and a directory outside it.
  After `chmod -R` both keep their modes. Mutation: follow a link in the walk; the
  row reddens.
- **AC-4.** `chmod -R u-rx d` and `-R u+rx d` on a tree that the user cannot enter
  behave as GNU's do: the order in which a directory and its contents change decides
  this. CI is green.

## Stop

- A mode is set that the user did not ask for, in any case not listed above.

Checks: 4 fired: a landed program calls both operations. 3 fired: no other node names
`chmod`; the umask is in neither spec 38 nor the catalog. 8 fired: AC-3 compares the
targets outside the tree, whose modes a walk that follows links would change.
