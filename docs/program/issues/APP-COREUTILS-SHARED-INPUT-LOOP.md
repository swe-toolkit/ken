---
id: APP-COREUTILS-SHARED-INPUT-LOOP
title: "sort, tee, numfmt, uniq and unexpand each keep their own loop over standard input and their own bracket helper. Move them onto the catalog's loop, sources and helper"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [CAT-SYSTEM-IO-FOLD-STDIN]
blocks: []
github: null
origin: "Architect evt_6dxactvzn667z, follow-up (a) of CAT-SYSTEM-IO-FOLD-STDIN. Operator 2026-07-11: an idiom seen twice belongs in the language's own support. Steward-framed 2026-12-25."
---

# Five more tools read input through the catalog

## Objective

No coreutils tool carries its own loop over an input, its own `stdin_chunk` or
`file_chunk`, or its own copy of the bracket helper.

## Fixed inputs

- `CAT-SYSTEM-IO-FOLD-STDIN` puts `repeat_turns`, `foldStdin`, `readStdinChunk`,
  `readFileChunk` and the public bound into `Capability.System.IO`, and the
  bracket helper, named `resource_...`, into `Capability.System.Resource`. It moves
  `wc`, `cat`, `head`, `split`, `csplit`, `tac` and `shuf`.
- What stays in the other tools (`evt_41yx054b3g2yz`):

| Tool | Its own copy |
|---|---|
| `sort` | a loop over standard input that only folds |
| `tee`, `numfmt` | the same loop with an effect at each chunk |
| `uniq`, `unexpand` | that loop, and `stdin_chunk` with `file_chunk` |
| `tee`, `uniq` | the bracket helper (`as_error` or `bracket_end`) |

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** The copies are gone, and a search of `examples/` for reads of
  `ConsoleStream.Stdin` finds only calls of the catalog's functions, `tree_mirror`
  excepted.
- **AC-2.** Every present row of the five tools passes unchanged: output, messages
  and exit. No divergence is added, and one that the shared loop removes is
  deleted from the tool's text.
- **AC-3.** A tool that builds natively today still builds and agrees. For the
  others, the handoff gives the first refusal before and after.
- **AC-4.** One mutation in each tool, in its step function, reddens a row of that
  tool. CI is green.
- **Text only, in the same landing:** `examples/echo/echo.ken.md` says that about
  5,800 STRINGs overflow the stack natively. On main `8f89fe011`, 18,700 work;
  from 19,000 the run ends with exit 1 (memory), and SIGSEGV comes at 23,250.
  Measure it on the landed base and correct the sentence.

## Stop

- A tool needs something that the shared loop cannot say. Report it before giving
  that tool a private loop again.

Checks: 3 fired: the list of copies is foundation-implementer's sweep of
`catalog/`, `examples/` and `crates/*/tests`; repeat it on the landed base.
