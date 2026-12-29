---
id: LANG-NATIVE-LIBRARY-SHARES-CATALOG-TYPES
title: "A program and a library that both import a type from the catalog have two different types"
status: active
owner: language
size: M
tier: T1
gate: architect
depends_on: [LANG-NATIVE-LIBRARY-GENERIC-AND-HIGHER-ORDER-EXPORTS]
blocks: [LANG-NATIVE-LIBRARY-CLASSES, LANG-NATIVE-LIBRARY-USES-ANOTHER-LIBRARY]
github: null
origin: "Measured by the Steward 2026-12-29 while framing input/output in libraries (operator, the same day). L1."
---

# One catalog type on both sides

## Objective

The library exports `good`. The program imports `Validation` from the catalog as the
library does, and calls `good (Valid Int Int 7)`. It builds and answers 7, as it does
from source:

```ken
import Data.Sums.Validation (Validation, Valid, Invalid)
pub fn good (v : Validation Int Int) : Int =
  match v { Valid n ↦ n; Invalid e ↦ (0 : Int) }
```

## Fixed inputs

- **Refused today** with K0004, a type mismatch of two families. The same program
  with the source exits with 7. Programs: `T.ken` and `t2/M.ken` in
  `/workspaces/ken/tmp/stw-libio.S4Cd/`.
- **49 §2.3 says so:** a catalog declaration used by a library is the library's own,
  and only types of the prelude are shared.
- A library cannot import another library (C0028).
- Public functions of `Capability.System.IO` answer with types of the catalog
  (`InputChunk`, `FileFold`), so two libraries that use it cannot work together.

- **The same question for a name passed on from the prelude:** `readAt` and
  `writeAll` of `Capability.System.IO`, among others, are declarations that both
  sides have already. `readAt` cannot be named as an export (`evt_6wyqd1ysj5xzr`).

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

**AC-0, the Architect:** when two declarations from one catalog module are the same
type, and which check before the link shows it. Then the text of chapter 49 (Spec
enclave) and the change.

## Acceptance

- **AC-1.** The program above, and one with two libraries that both use the type.
- **AC-2.** A library built from a catalog whose declaration of the type differs is
  refused before the link, by name.
- **AC-2a.** A library exports a name that its module passes on from the prelude, and
  the program uses it as the prelude's own.
- **AC-3.** A message about two types that look the same says where each comes from.

## Stop

- The kernel would have to take two declarations for one.

Checks: 4 fired: the refusal and the control from source were run.
