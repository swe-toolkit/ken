---
id: APP-COREUTILS-TAIL-FOLLOW
title: "tail follows growing files as GNU tail does: -f, -F, --follow, --retry and -s, with a file that is replaced, removed, shortened or created while it runs"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [APP-COREUTILS-TAIL-DROP-IN]
blocks: []
github: null
origin: "Cycle 12, parity slot, second part (operator 2026-12-18, 2026-12-22). Steward-framed 2026-12-26; GNU 9.7 measured the same day."
---

# tail follows a file

## Objective

`examples/tail/tail.ken.md` does what GNU `tail` 9.7 does with the options that
follow a file. It completes the parity that `APP-COREUTILS-TAIL-DROP-IN` began.

## Fixed inputs

- **GNU's answers:** `/workspaces/ken/tmp/stw-tail-gnu/follow/`. `measure.sh
  DIR` and `more.sh DIR` print them, each case in a new folder under `DIR`;
  `out.txt` and `out2.txt` hold 186 and 28 of them.
- **GNU has two ways to wait,** and they differ in a few answers. **The tool
  does what GNU does with `---disable-inotify`:** it looks at each file, then
  sleeps for the interval of `-s`, 1 second if none is given.
- What GNU does while it follows `f` (`-F` is `--follow=name --retry`):

| Event | `-f` | `-F` | `--follow=name` |
|---|---|---|---|
| `f` grows | prints the new octets | the same | the same |
| `f` gets shorter | `tail: f: file truncated`, then all of it | the same | the same |
| Another file is moved over `f` | keeps to the old file | `tail: 'f' has been replaced;  following new file`, then all of it | as `-F` |
| `f` is removed | keeps to the old file | `tail: 'f' has become inaccessible: No such file or directory`, and waits | `tail: f: No such file or directory`, `tail: no files remaining`, exit 1 |
| It comes back | nothing | `tail: 'f' has appeared;  following new file`, then all of it | |
| It was missing from the start | gives up on it | says so, and waits for it | gives up on it |

- With two files, a header is printed when the file whose octets come next is not
  the last one printed. With `-f`, GNU follows standard input if it is a file and
  reads it to its end if it is a pipe. Ken cannot tell them apart yet, so the tool
  prints it to its end, says that it cannot be followed and gives the name up
  (`evt_1qhgxf7r8k7fs`; `RT-CONSOLE-STANDARD-INPUT-METADATA`); `-F -` is `tail:
  cannot follow '-' by name`.
- **What Ken has:** `metadata_device_major`, `metadata_device_minor` and
  `metadata_inode` tell whether a name still means the open file;
  `monotonic_now` and `sleep_until`; `readRange` at an offset; `turns` for a
  loop.
- **What Ken lacks:** a way to ask whether a process that is not a child still
  runs, so `--pid` cannot be done.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

- `-f`, `-F`, `--follow[=descriptor|name]`, `--retry`, `-s`, the old forms `-1f`
  and `+2f`, with GNU's messages. `--max-unchanged-stats` is read and checked;
  the tool looks at the name on every turn.
- **No octet is lost when a log is rotated.** What was written to the old file
  before the tool sees the replacement is printed first. So the open file is
  held from turn to turn; opening it by name on every turn would lose its end.
- **One turn costs the same after a day as after a minute,** in time and memory.
- **Proved in the text:** the decision of one turn, from the state of the open
  file and of its name to what is printed and what is followed next, as a pure
  function with its laws: the same file and size print nothing, a smaller size
  starts from 0, another identity finishes the old file first.

## Accepted divergences, each with its own row

- Those of `tail` so far.
- `--pid=N` together with an option that follows is refused with a plain message
  and exit 1. It comes with a host operation for a process by its number.
- A write that fails while it follows ends the tool with GNU's message for a
  lost write, and exit 1. GNU goes on after some of them.
- An event that is over before the tool looks again is not reported.

## Acceptance

- **AC-1.** Rows for the table, for one and for two files, and for every case of
  both scripts with `---disable-inotify` that is not a stated divergence. A row
  waits for the output it expects, with a limit, and never for a fixed time.
- **AC-2.** The rotation row: append, move another file over the name, append to
  the old file, all between two looks. Every octet of the old file comes before
  the message.
- **AC-3.** 2,000 turns at `-s 0` with no change take no more memory than 200,
  and 2,000 turns in which the file grows take no more than 200. **Amended**
  (`evt_2s07a20kh3cea`): this holds as it stands for `-f`. With `-F` each look opens
  a name, and `ken run` keeps 32 octets for every such operation until
  `RT-INTERP-ONE-ROOT-PER-CAPABILITY` lands. The row for `-F` allows exactly that,
  as a bound computed from the number of looks, and names the package.
- **AC-4.** Mutations, each red on a named row: the identity is not compared;
  the old file is not finished; a shorter file keeps its offset; the header is
  printed on every turn.
- **AC-5.** The first native refusal, or that it builds, or that the build did
  not finish and when it was stopped. CI is green.

## Stop

- An open file cannot be held across the turns of a loop while a name is opened
  again. Two shapes to try first: a name that appears is opened inside what is
  already open; on a replacement every open file is read to its end, all are
  closed, and those followed by name are opened again and compared.

Checks: 4 fired: identity, clock and offset reads are in the catalog; no
operation asks about a foreign process, so `--pid` is a divergence. 6 fired: the
two ways of GNU were compared case by case; they differ for a name that becomes
a directory and for one file named twice.
