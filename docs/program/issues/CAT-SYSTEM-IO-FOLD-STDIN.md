---
id: CAT-SYSTEM-IO-FOLD-STDIN
title: "cat and wc each carry their own loop over standard input, and foldFile forgets what it had counted when a read fails. Give the catalog one fold over standard input, and return the state reached"
status: merged
owner: foundation
size: M
tier: T2
gate: architect
depends_on: [APP-COREUTILS-WC-DROP-IN, APP-COREUTILS-CSPLIT, APP-COREUTILS-WC-MV-FAILURE-PATHS]
blocks: []
github: null
origin: "Architect review of APP-COREUTILS-WC-DROP-IN (evt_3m0v1xnbpmhft). Operator 2026-07-11: an idiom seen twice belongs in the language's own support. Steward-framed 2026-12-23."
---

# One fold over standard input

## Objective

`Capability.System.IO` folds standard input as it folds a file. Both folds
return the state they had reached when a read failed. `cat` and `wc` use them.

## Fixed inputs

- `foldFile` returns `FileFolded`, `FileUnopenable`, `FileUnreadable` or
  `FileExceeded`. Only the first carries a state, so a file that fails part way
  prints zeros in `wc`. GNU prints what it had counted.
- `wc --files0-from=F` loses its list of names in the same way. When a read fails
  after the first, GNU counts the names it had and says `read error`, but only for
  a list of more than 10 MiB (10,485,761 bytes). Up to 10 MiB it counts nothing
  and says `cannot read file names from 'F'` (`evt_60f81dwvrxvtz`).
- `examples/wc/wc.ken.md` has `fold_stdin`, a loop of at most 2^54 reads by
  structural recursion on a closed depth. `examples/cat/cat.ken.md` has
  `read_stdin`, the same loop with an effect at each chunk.
- `examples/split/split.ken.md` has a third form, `repeat` over `Turn`: a step
  that reads, writes and says when it is done. `csplit` repeats it. `split` and
  `unexpand` each define `stdin_chunk` and `file_chunk`
  (`evt_5bha4weaj5m43`).
- Six tools look a name up in the environment. That is
  `CAT-PROCESS-ENVIRONMENT-LOOKUP`, not this package.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Scope

- `Capability.System.IO`, `wc`, `cat` where a fold with an effect per chunk
  fits, every other reader of `FileFold`, and their tests.
- Change `FileFold` in place; do not keep the old form beside it.

## Acceptance

- **AC-0 (Architect).** Ruled: `evt_6dxactvzn667z`. One public loop, `repeat_turns`,
  serves both folds, `readDirectoryEntries` and the tools `wc`, `cat`, `head`,
  `split`, `csplit`, `tac` and `shuf`. `foldl` moves to `Data.Collections.List`, and
  the bracket helper to `Capability.System.Resource`. The other tools are
  `APP-COREUTILS-SHARED-INPUT-LOOP`.
- **AC-1.** Each new arm has a law that states what it carries, as the present
  arms do. No new axiom.
- **AC-2.** `wc` prints GNU's counts for a file whose second read fails, and
  follows GNU on both sides of 10 MiB for a list of names. A function of the
  metadata with a law serves the second: only a regular file of at most
  10,485,760 bytes gives no names. Where GNU then prints a wrong reason, `wc` prints
  the true one and says so. The two divergences that stand today are removed. Every
  other row of both tools is unchanged.
- **AC-3.** Mutations, each red on a named row: return the initial state on a
  failure; stop at a short read. CI is green.

## Stop

- A row needs a new host operation, or the shared loop makes `cat`'s native
  refusal worse.

Checks: 3 fired: the readers of `FileFold` are to be grepped over `catalog/`,
`examples/` and `crates/*/tests` as the first step.
