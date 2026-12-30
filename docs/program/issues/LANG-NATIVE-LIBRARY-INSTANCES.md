---
id: LANG-NATIVE-LIBRARY-INSTANCES
title: "A program that is built with a compiled library does not find the instances that the library declares"
status: active
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-LIBRARY-CLASSES]
blocks: []
github: null
origin: "Operator 2026-12-29: proceed with filling the library gaps, except shared libraries and calls from C. Part B of LANG-NATIVE-LIBRARY-CLASSES, split by the Steward 2026-12-30 on the Architect's ruling evt_79p35a9mm2x6c. L1b."
---

# The instances of a compiled library

## Objective

A library declares a class and an instance, or an instance of a catalog class for its
own type. A program that is built with the library alone uses the instance by its
name and through `where`, and answers as with the library's source.

## Fixed inputs

- The companion has the kinds `class` and `instance` since
  `LANG-NATIVE-LIBRARY-CLASSES` (version 7). This package adds entries and no form.
- The ruling is point 3 of `evt_79p35a9mm2x6c`, on the plan `evt_fdzhy8h7f1xr`:
  - A library brings an instance of its own if the exported types reach the class or
    the head. It repeats this until nothing is added, since an instance brings its
    class, head and premises.
  - The instance's name can be imported if its class is public, whatever the head is.
    An instance of a private class must not get a name that can be imported.
  - An instance that cannot be exported is left out with a note that says what
    follows: the program finds no such instance, though it does from source.
- The instances of a file module come with that module's import and not with the
  library.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Rows, each linked and from source with equal answers: the library's own
  class at the library's own instance; a catalog class at a type of the library; an
  instance with a premise, `Shows (List a) where Shows a`, used at `List Int`; an
  instance that is brought only because another one needs it.
- **AC-2.** An instance of a private class cannot be imported by name. An instance
  with an unproved law is left out, and the note says so.
- **AC-3.** `Data.Collections.OrderedTable` builds as a library with every public
  function that the rules admit, and a program looks a key up in a table of its own.
- **AC-4.** A program that declares an instance which the library has as well is
  refused, and the message says whose the first one is.
- **Mutation.** The step that repeats done only once turns the last row of AC-1 red.
  CI is green.

## Stop

- An instance needs an entry of another form than the two kinds.

Checks: 4 fired: the two kinds and their content are fixed by the ruling. 7 fired:
the rows are those that the ruling lists for point 3.
