---
id: SPEC-DATA-TEXT-LINES
title: "The coreutils `wc` and `head` clients need newline records and ASCII-whitespace words over Bytes, counted over a stream read in chunks. Contract a Data.Text lines package with its Completion laws, including that chunked counting equals whole-input counting"
status: merged
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils is the next driving application (wc, head, sort, uniq). Shared dependency of `wc` and `head`. Steward-framed."
---

# Lines and words over bytes, counted in chunks

## Objective

A spec chapter section contracts a package (home ruled at AC-0,
provisionally `Data.Text.Lines`) with a `Completion laws` list. Its
operations split a `Bytes` input into newline-terminated records and
count lines, ASCII-whitespace-separated words and bytes. Clients:
`wc` (counts) and `head -n` (prefix through the n-th newline). `sort`
and `uniq` read lines through the same split.

## Settled inputs (main `52e8c5bcc`)

- `bytes_to_list`, `list_to_bytes` and their roundtrip are landed
  (`LawfulClasses.ken.md:2409`); a count can be a fold over the view.
- `System.IO.readRange` reads a file in bounded chunks
  (`IO.ken.md:372`). A tool sees chunks, so a count that is only defined
  on the whole input does not serve it.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Completion laws (ruled at AC-0, `evt_13a8hx5cfk8qv`)

1. `lines_concat`: joining the records reproduces the input.
2. `line_count_newlines`: the line count equals the number of `0x0a`
   bytes (the `wc -l` meaning, so an unterminated tail does not count).
3. `count_chunked`: for a count state with a carried in-word flag,
   counting `a` then `b` equals counting `a ++ b`. Every chunking of the
   input gives the same counts.
4. `head_prefix`: `head n` is a prefix of the input that contains
   `min n (line count)` newlines and ends at one, unless it is the whole
   input.
5. `head_chunked`: `head_step` over `a`, then over `b` at the newlines
   still owed, emits `head n (a ++ b)`. The `head` client reads chunks
   and stops at n lines, so streaming head is in this cut (Steward
   `evt_7jv51wneecnnx`).

## Acceptance

- **AC-0 (Architect).** Rules home, names and the count-state shape that
  makes law 3 hold.
- **AC-1.** The section states every operation and law by public type.
  The CV and the Architect review it, with a Decision.
- **AC-2.** A seed where `"a bc\n"` counts 1 line, 2 words and 5
  bytes whether it is fed whole or split as `"a b"` and `"c\n"`. Refused
  twin: a count that resets the in-word flag at each chunk gives 3 words
  on the split.

## Stop

Hand back if law 3 needs a state that a client cannot carry between
`readRange` calls, or a change to a primitive byte operation.

The catalog child goes to the ring the Steward names on landing
(Ergo, which assembles `wc` and `head`).
