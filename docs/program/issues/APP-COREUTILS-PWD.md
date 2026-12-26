---
id: APP-COREUTILS-PWD
title: "The pwd client: print the working directory as GNU pwd 9.7 does, and refuse -L when the tool cannot tell whether PWD names that directory"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-LOST-OUTPUT-SHARED, CAT-PROCESS-ENVIRONMENT-LOOKUP]
blocks: []
github: null
origin: "Cycle 11, process slot (operator 2026-12-18). Steward-framed 2026-12-25; GNU 9.7 and ken run measured the same day."
---

# The pwd client

## Objective

A new tool, `examples/pwd/pwd.ken.md`, literate as `examples/env/env.ken.md` is.
With `LC_ALL=C`, `pwd [-LP]... [--] [ARG]...` writes what GNU `pwd` 9.7 writes and
exits as it does, or refuses in the one case below.

## Fixed inputs

- **The directory** is the third field of `ProcessInput`. Under `ken run` in `link`,
  a link to `real`, it is `.../real`, as `pwd -P` prints.
- **No program can import the function for it.**
  `Capability.Process.WorkingDirectory` declares `process_working_directory` and
  exports nothing; `import ... (process_working_directory)` is refused with
  `UnboundName`. This package exports it, as `Capability.Process.Environment`
  exports `process_environment`.
- **A file outside the start directory cannot be looked at** without a wider root, so
  the tool cannot ask whether `/some/link` is the directory it runs in.
- **GNU's answers**, all with output and exit, are in
  `/workspaces/ken/tmp/stw-pwd-gnu.coPn/out.txt`. Started in `D/link`, a link to
  `D/real`:

| `PWD` | Command | Output | Exit |
|---|---|---|---|
| `D/link` | `pwd`, `pwd -P`, `pwd -LP` | `D/real` | 0 |
| `D/link` | `pwd -L`, `pwd -PL`; `pwd` with `POSIXLY_CORRECT` set | `D/link` | 0 |
| `D/real` | `pwd -L` | `D/real` | 0 |
| not set, empty, `link`, `D/link/.`, `D/link/sub/..` | `pwd -L` | `D/real` | 0 |
| any | `pwd x`, `pwd -`, `pwd -- -x` | `D/real`, and on stderr `ignoring non-option arguments` | 0 |
| any | `pwd -x` | `invalid option -- 'x'` and the `Try` line | 1 |
| any | `pwd > /dev/full` | `write error: No space left on device` | 1 |

If a fixed input is false on the landed base, stop and report the mismatch.

## The one refusal

With `-L`, GNU prints `PWD` if it starts with `/`, has no component `.` or `..`, and
names the working directory. The tool decides from the text alone:

1. `PWD` fails one of the first two tests, or has 4,096 octets or more: print the
   directory, as GNU does.
2. `PWD` is the directory's own text, apart from repeated or final slashes: print
   `PWD` as it is written, as GNU does.
3. Otherwise the tool cannot know. It says so on stderr, prints nothing on stdout,
   and exits 1. It never guesses.

## Accepted divergences, each with its own row

- The refusal above.
- Where a directory above may not be searched, GNU prints the directory for a `PWD`
  that differs from it in slashes; the tool prints `PWD`. Both name one directory.
- Long options are refused as unknown ones are, with exit 1.
- In a removed directory `ken run` stops before the program starts, with its own
  message and exit 1. GNU also exits 1, with another message.
- The standing list of divergences (`evt_3bjbtwcp2k4n4`) applies.

## Acceptance

- **AC-1.** Rows against GNU in the interpreter for each command in that file that is
  not a stated divergence: stdout, stderr and exit.
- **AC-2.** Mutations, each red in a named row: print `PWD` in case 3; print the
  directory in case 3; let the first of `-L` and `-P` win.
- **AC-3.** The native clause: the text records the first answer of
  `ken native-build`: its first refusal, or that it builds, or after how long it was
  stopped. CI is green.

## Stop

- The tool prints a wrong directory with exit 0 in any case.

Checks: 3 fired: no other node names `pwd`, and no source imports the
working-directory package. 4 fired: the import was tried and is refused; the same
program with a direct match prints the directory. 8 fired: printing the directory in
case 3 gives `D/real` where GNU gives `D/link`, both with exit 0.
