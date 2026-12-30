---
id: LANG-NATIVE-LIBRARY-REQUIRES-AND-TYPES-ALONE
title: "A compiled library cannot export a function with a requires clause, nor a type that no exported function mentions"
status: active
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-LIBRARY-EFFECTFUL-EXPORTS]
blocks: []
github: null
origin: "Operator 2026-12-29: proceed with filling the library gaps, except shared libraries and calls from C. Steward-framed the same day. L1."
---

# Two small gaps of a library's exports

## Objective

A library exports `small`, `Num` and `Shape` below. A program that is built with the
library alone checks and answers as with the library's source.

```ken
pub fn small (n : Int) (x : Int) : Int
  requires Equal Bool (leq_int n x) True
  = n
pub def Num = Int
pub data Shape = Dot | Box Int Int
```

## Fixed inputs

Compiler of UNION-51, `L.ken` in `/workspaces/ken/tmp/stw-libio.S4Cd/`.

- **`small`** is refused: "it has a `requires` clause". A saved export does not say
  which premises a call must prove (49 §4.1), so a program would call it unproved.
- **`Num`** is refused: "its result is a type". **A data type** is refused with "it
  has no body", which does not tell the reason.
- A type that an exported function mentions gets its name in the program (49 §2.3).
- **The form is there:** the companion's declaration table takes a new kind of entry
  without a new version (Architect, `evt_2v992m3g4ewy` section 1). For premises it
  holds two numbers.
- **A missing entry hides nothing** (`evt_6wyqd1ysj5xzr`): the premise is an argument
  in the checked type. Without the numbers `small n x` is refused with K0004 and
  `small n x h` builds.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

1. **AC-0, the Architect, ruled** (`evt_4r94010yrm1gn`): the content of the entry for
   premises and its check on import; how a type that stands alone is listed. A type
   named with `--library` puts it and its public constructors into the type table,
   with no code.
2. The text of chapter 49 (Spec enclave), and the change.

## Acceptance

- **AC-1.** The build with the library gives the same open obligations as the build
  from source: the same names and places, none more and none fewer. A build prints an
  open obligation and goes on. A call with a proof in scope has no such line.
- **AC-2.** A companion with wrong numbers is refused, or a call with it is never
  accepted without the proof. A row for each.
- **AC-3.** A library that exports only types builds. A program makes a `Shape`,
  matches on it and uses `Num`. The example exports `Dot` and `Box`; a type without
  exported constructors is a row of its own.
- **The rows and mutations** of the ruling (`evt_4r94010yrm1gn`, section 6).
- **Mutation:** drop the premise on the way into the program; AC-1 is red.

## Stop

- The kernel or the format of the saved export would have to change.

Checks: 4 fired: the three refusals were run.
