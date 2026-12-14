---
id: LANG-NATIVE-N0003-FORWARDING-BIND-FROM-CHECKED-PROGRAM
title: "A checked public-surface program reaches the N0003 compiler-bug refusal 'fold is not a forwarding bind' in the native static transition planner. N0003 is documented as reachable only from hand-built input. Make the program get a typed unsupported refusal or a supported route"
status: merged
owner: language
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Architect REACH disposition evt_1kgmbe0pbtbrx (thr_14gk2dkhs870r): REACH probe P1 passes ken check and the native build fails with N0003. Steward-filed per COORDINATION section 2."
---

# A checked program never reaches N0003

## Objective

A program that passes `ken check` gets either a supported native route
or a typed unsupported refusal (N0001), never the N0003 "please report
this compiler bug" planner invariant. The REACH P1 program is the
minimal witness.

## Settled inputs (main `d494577d7`; anchors perishable)

- **The witness** (`producer/p1/main.ken` under
  `/workspaces/ken/tmp/language-bc-reach.h0b1G0/`; text below). It
  passes `ken check` (rc 0), and `ken run` prints `stdout` for input `a`
  and `stderr` for input `b`, status 0. The native build, default and
  observer, fails rc 1 with no object:
  `error[N0003]: ken native-build: ObjectEmission/checked_process_object:
  Cranelift backend failure: native static transition planner invariant
  failed; please report this compiler bug: fold is not a forwarding bind`.
- **The site.** `forwarding_bind` in
  `crates/ken-runtime/src/cranelift_backend/planning/static_transition/brackets.rs`
  (~`:522`, the vis-case shape test).
- **The promise it breaks.** The N0003 compatibility vector in
  `crates/ken-runtime/src/cranelift_backend/lowering/core/primitive/tests.rs`
  (~`:17`) says the family is reached only by hand-built input that
  bypasses checked admission.
- **The neighbouring refusal.** The inline and helper spellings of the
  same body already refuse with N0001
  `PendingCallAdmission: ... UnsupportedRouteEdge`.

```
program capabilities FS AFull, RootExecution Allow

import Capability.Console.Text (read, write)
import Capability.Process.Exit (host_bind, host_console, host_pure)
import Capability.System.Resource (ResourceBodyOk, ResourceBodyResult, ResourceBracketOk, ResourceBracketResult, withBuffer)

fn choose_stdout (bytes : Bytes) : Bool =
  match bytes_at bytes (0 : Int) {
    Some byte ↦ eq_int (uint8_to_int byte) (97 : Int);
    None ↦ False
  }

proc run_body (bytes : Bytes) : HostIO AFull ExitCode visits [FS, Console] =
  host_bind AFull (Result ResourceError (ResourceBracketResult Unit Unit)) ExitCode
    (withBuffer AFull Unit Unit (8 : Int)
      (\_buffer. host_bind AFull (Result IOError Unit) (ResourceBodyResult Unit Unit)
        (host_console AFull (Result IOError Unit)
          (match choose_stdout bytes {
            True ↦ write ConsoleStream.Stdout (bytes_encode "stdout\n");
            False ↦ write ConsoleStream.Stderr (bytes_encode "stderr\n")
          }))
        (\_. host_pure AFull (ResourceBodyResult Unit Unit) (ResourceBodyOk Unit Unit MkUnit))))
    (\outcome. match outcome {
      Ok (ResourceBracketOk _) ↦ host_pure AFull ExitCode ExitCode.Success;
      Ok _ ↦ host_pure AFull ExitCode (ExitCode.Failure 73);
      Err _ ↦ host_pure AFull ExitCode (ExitCode.Failure 74)
    })

proc main (_input : ProcessInput) (_caps : ProgramCaps AFull)
    : HostIO AFull ExitCode visits [FS, Console] =
  host_bind AFull (Result IOError ReadResult) ExitCode
    (host_console AFull (Result IOError ReadResult) (read ConsoleStream.Stdin (1 : Int)))
    (\incoming. match incoming {
      Ok (ReadResult.Chunk bytes) ↦ run_body bytes;
      Ok ReadResult.Eof ↦ host_pure AFull ExitCode (ExitCode.Failure 65);
      Err _ ↦ host_pure AFull ExitCode (ExitCode.Failure 66)
    })
```

## Scope

Admission or planning for this body shape, plus a CLI fixture row for the
witness. No change to the durable plan or template byte formats.

## Acceptance

- **AC-0 (Architect, before code).** Rule refusal (N0001 at checked
  admission, naming the route edge) or support (a native route matching
  `ken run`), from the implementer's account of why admission lets this
  shape through to `forwarding_bind`.
- **AC-1.** The witness builds per the ruling: an N0001 typed refusal
  with no N0003, or a native run byte-identical to `ken run` with the
  same status for inputs `a`, `b` and EOF.
- **AC-2.** Revert the change and the fixture row reddens with N0003;
  restore byte-identically. The N0003 compatibility vector stays green.
- **AC-3.** CI green.

## Stop

Stop and report if the fix needs a durable byte-format change, or if
other checked programs reach a different N0003 arm (return the list
rather than widening).
