---
id: LANG-NATIVE-LIBRARY-USES-ANOTHER-LIBRARY
title: "A compiled library cannot be built on another compiled library"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: [LANG-NATIVE-LIBRARY-SHARES-CATALOG-TYPES]
blocks: []
github: null
origin: "Operator 2026-12-29: proceed with filling the library gaps, except shared libraries and calls from C. Steward-framed the same day. L1."
---

# A library on a library

## Objective

Library `U` is built from its own source and the compiled library `L`. A program that
uses `U`, or both, builds and answers as from source:

```ken
import L (plan)
pub fn two (n : Int) : Int = plan (plan n)
```

## Fixed inputs

Compiler of UNION-51, `lib2/U.ken` in `/workspaces/ken/tmp/stw-libio.S4Cd/`.

- **Refused today** with C0028, "a library cannot import another library".
- **49 §5** allows no import of another native library in an archive.
- **49 §2.3:** what a library takes from elsewhere is its own. The rule for one type
  on both sides comes from `LANG-NATIVE-LIBRARY-SHARES-CATALOG-TYPES`.
- A program pins each library by its hash (49 §6).

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

1. **AC-0, the Architect:** does `U` hold `L`'s code or name it? If it names it, how
   does the program learn which `L` it must bring, and what happens when `U` and the
   program want two versions of `L`? Prefer that a wrong pair is refused before the
   link by name.
2. The text of chapter 49 (Spec enclave), and the change.

## Acceptance

- **AC-1.** The program above, with `U` alone in its source; a type of `L` that goes
  through `U` and back into `L`; and two libraries that both use `L`.
- **AC-2.** `L`'s code is once in the program.
- **AC-3.** Another build of `L` than the one that `U` was built with is refused
  before the link, by name.
- **AC-4.** The trust report of the program lists what `L` assumes, also when only
  `U` names it.

## Stop

- The kernel would have to change.

Checks: 4 fired: the refusal was run with both orders of the options.
