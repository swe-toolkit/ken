---
id: RT-NATIVE-LIBRARY-LINKED-HOST-CODE
title: "A program compiles a library's input and output code itself, because an archive may hold no code that calls the host"
status: closed
owner: runtime
size: L
tier: T1
gate: architect
depends_on: [LANG-NATIVE-LIBRARY-EFFECTFUL-EXPORTS]
blocks: []
github: null
origin: "Operator 2026-12-29: input/output in libraries next. Second step, after effects cross in the checked body. Steward-framed 2026-12-29. L1."
---

# Code that calls the host, linked from the archive

## Objective

A function that does input or output runs from the library's archive, and a program
that uses it does not compile its body again.

## Fixed inputs

- After `LANG-NATIVE-LIBRARY-EFFECTFUL-EXPORTS` a program compiles such a body from
  the saved export. It is right, but nothing of its build time is saved.
- **49 §5** fixes the symbols that an archive may use and names
  `ken_host_dispatch_v1` as not among them. **§4.3:** no closure, frame or host
  context crosses.
- The program is the only owner of the activation, the services block and the process
  frame (49 §5).

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

1. **AC-0, the Architect, on measurements by the implementer.** What share of a build
   the bodies with effects take, on `Capability.System.IO` and on one service. Then
   the call: how an export reaches the host through the caller, who owns an open
   resource when the library's code ends early, and which new profile an old
   program refuses.
2. **The text** of chapter 49 (Spec enclave), then the change.

## Acceptance

- **AC-1.** The programs of the first step, with the bodies from the archive. The
  test of 49 §7.1 shows that the program takes them from there.
- **AC-2.** Same output, exit and ordered host operations as from source, also when a
  host operation fails inside the library.
- **AC-3.** A resource that the library's code opened is closed once, on each way
  out.
- **AC-4.** The build time of a program with the library, stated beside the first
  step.

## Stop

- The measurement of AC-0 shows no gain that a user would notice. Then report, and
  the Steward decides whether to go on.

Closed on 2026-12-31 (Steward), on the measurement `evt_614xrvhhb55g`:

- **At most** 1.8 s of 3.0 s (copy program) and 8.5 s of 44 s (`file_service`) lie in
  the bodies that a program compiles for its library.
- **Nearly all of that is out of reach:** the functions are generic, take an open
  resource, or answer with a host action, and 49 section 4.1 admits none of these in
  the first table. What it would admit saves nothing measurable in the service.
- **It stays closed until after Linux ABI II** (operator, 2026-12-31: "concur, leave
  it closed until after linux ABI 2"). It is then looked at beside shared libraries
  and calls from C, and it needs archives that may hold generic code, or copies of
  it for fixed types. `RT-NATIVE-BUILD-LOADS-SAVED-MODULES` saves more for every
  program.

Checks: 8 fired: the measured part that the contract admits is below the two seconds
that the kick set as the limit.
