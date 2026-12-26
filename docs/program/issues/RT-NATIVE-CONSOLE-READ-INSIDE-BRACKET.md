---
id: RT-NATIVE-CONSOLE-READ-INSIDE-BRACKET
title: "native-build refuses a read of standard input, or the removal of a directory, that stands directly in the body of a buffer or a mapping, although a write there works"
status: merged
owner: verify
size: S
tier: T1
gate: architect
depends_on: []
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Found by the Steward 2026-12-25 while reducing RT-NATIVE-FREEZE-WRITE-THEN-RECURSION; cause and sibling by language-implementer evt_33s6s1m1gzw1m. L1b. Steward-framed 2026-12-25."
---

# Read standard input while a resource is open

## Objective

A program that calls `read ConsoleStream.Stdin n` or `remove_directory` in the body
of `withBuffer` or `withMapping` builds natively and equals `ken run`.

## Fixed inputs (language union `34e601f44`)

The refusal is `N0003`, "seat Argument(0) of ConsoleRead needs ConstructorTag, which
it cannot observe in CarriedWord". Programs, `run2.sh` and `res.txt` are in
`/workspaces/ken/tmp/stw-freeze.JVi7`; `run2.sh` feeds `zz` on standard input.

| Program | What it does | Native |
|---|---|---|
| `t_read_ignored` | in `withBuffer`: read, ignore the answer, end | refused |
| `j_read_only`, `r_in_proc` | the same, prints the octets; `read` in its own `proc` | refused |
| `w2_mapping` | as `t_read_ignored`, in `withMapping` | refused |
| `p_outside_inline`, `q_outside_proc` | the same read without a bracket | builds, equal |
| `s_write_inline` | in `withBuffer`: a write to a named stream | builds, equal |
| `x_is_terminal` | in `withBuffer`: `is_terminal ConsoleStream.Stdin` | builds, equal |
| `y3_no_lines` | the reader of `tree_mirror`, a recursive `proc`, in `withMapping` | builds, equal |

- **Likely cause, read and not built:** a carried tag is readable only if
  `host_effect_constructor_dispatch` (`planning/static_transition/effects.rs`) lists
  its constructors. For the console it lists `ConsoleWrite`, `ConsoleFlush` and
  `ConsoleIsTerminal`, not `ConsoleRead`.
- `FsRemoveDirectory` argument 0 has the same gap: `remove_directory` in
  `withBuffer` is refused with the same text.
- **`tree_mirror` needs it.** With `RT-NATIVE-NESTED-PATTERN-BEFORE-A-FIELD` and
  `RT-NATIVE-LIST-HEAD-FROM-CARRIED-LIST` in, its build stops at `FsRemoveDirectory`
  with this text (`evt_19sxdyytcaym3`). It calls `remove_directory` in
  `perform_action` and in `actions_then_cleanup`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** The cause, and every operation whose tag seat
  has no list.
- **AC-1.** The refused programs, and one with `remove_directory`, build and equal
  `ken run`, on empty standard input and on `zz`. The others still do. The handoff
  quotes the next refusal of `tree_mirror`, or says that it builds.
- **AC-2.** A row for the recursive reader keeps building.
- **AC-3.** The repair undone, AC-1 is red with the text above. A carried word that
  is no stream is still refused at run time. CI is green.

## Stop

- A second refusal stands behind this one in `t_read_ignored`.

Checks: 9 fired: the bracket, the operation and the stream were each changed alone,
with the results above. 7 fired: the reader of `tree_mirror` itself was built.
