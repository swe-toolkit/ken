---
id: CAT-COMMAND-LINE-DESCRIBED-OPTIONS
title: "One library for command lines: a tool describes its options as data and gets the reading and the help text from it. cat is the first tool on it, and ArgParse goes or stands on it"
status: active
owner: ergo
size: M
tier: T1
gate: architect
depends_on: [APP-COREUTILS-A-SIGNAL-REACHES-THE-COMMAND, LANG-AUTHORITY-LEVELS-SAY-WHAT-THEY-ALLOW]
blocks: [APP-COREUTILS-ONE-OPTION-READER, APP-COREUTILS-CAT-IS-PROVED]
github: null
origin: "Operator 2026-12-31, reviewing examples/cat: \"Every programming language in use professionally that I am aware of has a library to support this. Is there a catalog library for argument parsing?\" Then: \"yes, schedule it ahead of the next parity tool\". L3b."
---

# Options described once

## Objective

A tool states its options in one place, as data. From that it gets the reading
of the command line as GNU tools do it, and its help text. `examples/cat` is
written on it, and the catalog has one library for this, not two.

## Fixed inputs

- **`Capability.Process.Options`** reads as GNU does: letters that share an
  argument, values in the same or the next argument, shortened long names, `--`,
  options after operands. A tool gives the long names as data (`MkValuedName
  Bytes Takes a`) and the letters as a function. It has laws and seven users in
  `examples/`, and `chown` and `chgrp` through `OwnerChange`. It writes no help.
- **`Application.CommandLine.ArgParse`** takes a description (options, operands,
  subcommands), gives help from it and reports all errors together. It has laws.
  It knows neither shared letters nor `--name=value` nor `--`, and no tool or
  package imports it, only tests.
- **`examples/cat`** reads its options itself: the sections "Options" and "Long
  options" of its page, about 265 lines. It has recorded GNU rows and builds
  natively.
- **No list of options read:** the design notes of `Options` say why. The
  reading is a loop with a state, so a long command line needs no more stack in
  a native program.
- **No functions in the description.** Native code refuses a list whose elements
  hold functions, and a value that is a function in one constructor and data in
  another (`LANG-NATIVE-FUNCTIONS-IN-A-LIST-MADE-AT-RUN-TIME`,
  `LANG-NATIVE-FUNCTION-IN-ONE-CONSTRUCTOR-DATA-IN-ANOTHER`). A description
  holds a name of the tool's own type for each option; what it means stands in
  the tool's step.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** The types of the description, and where
  they stand: in `Options`, or in a package on top of it. What becomes of
  `ArgParse`: rebuilt on the same reading, with its laws kept, or removed with
  its tests. No third way stays.
- **AC-1.** `cat` has no reader of its own. All its recorded rows stay as they
  are, also the messages for wrong, shortened and ambiguous options.
- **AC-2.** The help text of `cat` comes from the same description: an option
  that is added there is read and is in the help, with no second place to
  change.
- **AC-3.** `cat` builds natively and equals `ken run` on its native rows. The
  size of its page and the time of its build, before and after, are in the
  handoff.
- **AC-4.** Laws, stated by the package and proved: the help names every
  described option once, in the order of the description; an option that is not
  described is refused.
- **AC-5.** The seven tools that use `Options` today keep their rows.
- **Mutation.** One option taken out of the description turns a row of the
  reading and one of the help red. CI is green.

## Stop

- A recorded GNU row of `cat` could not be kept.
- `cat` would no longer build natively.

Checks: 3 fired: users of both packages searched in `catalog/`, `examples/` and
`crates/`. 4 fired: `cat` and seven tools show the reading; the description of
letters as data has not been written yet.
