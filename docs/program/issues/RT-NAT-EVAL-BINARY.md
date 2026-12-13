---
id: RT-NAT-EVAL-BINARY
title: "The evaluator holds every Nat as a chain of Suc cells, so readRange fuel, varint decode, natural_digits, wc's Counts and head's allowance each cost about 470 B per unit of input. Give the evaluator a binary Nat behind two choke points keyed on the checked Zero and Suc identities, with no kernel change, so those counters take constant memory per value"
status: ready
owner: verify
size: L
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Architect carry in the APP-COREUTILS-WC-HEAD AC-0 (evt_5rgjtdzx7yy90): a unary Nat used as a runtime counter over input-sized data is the shared cause at five sites. Research advisory evt_7d10pd0kn04yw. Architect AC-0 evt_4vqnsw0e5ktka splits the class fix into A (this WP), B RT-NAT-NATIVE-ONE-REPRESENTATION (after the L1 CASL slices) and C RT-NAT-PRIMITIVE-TABLE (only on evidence from A). Steward-framed, 2026-12-13."
---

# Binary Nat in the evaluator

## Objective

The evaluator represents a runtime `Nat` as a binary value. The kernel,
the elaborator, every spec law and every catalog proof stay unary and
byte-identical. This is the Idris 2 posture: the representation lives
only in the tested-not-trusted runtime, which never feeds conversion
(`spec/40-runtime/45-native-backend.md:57`).

The representation and choke points are the Architect's shape in
`evt_4vqnsw0e5ktka` ruling 1A:

- `NatVal { Small(u64), Big(Rc<BigUint>) }`, canonical with `Big` iff
  the value exceeds `u64::MAX`, and a new `EvalVal::Nat(NatVal)` arm.
- **Construction.** `make_ctor` (`eval.rs:632`), every direct
  `EvalVal::Ctor { id: … }` build (eval.rs 3, machine.rs 1, value.rs 1),
  `CtorPending` saturation and `buffer_nat_value` (`eval.rs:7080`) route
  through one smart constructor keyed on `fs.zero_id` / `fs.suc_id`.
- **Case dispatch.** Every eliminator and match reads constructors
  through one `ctor_view`, in the recursive evaluator and `machine.rs`.

No primitive table: every one of the five sites steps by one, so O(1)
steps remove the memory cost. `elim_Nat` still takes v steps.

## Settled inputs (main `5feee3ab8`)

- Scope is `crates/ken-interp` (`eval.rs`, `eval/machine.rs`,
  `eval/value.rs`, `lib.rs`, `proof_erasure_checker.rs`) and the
  ken-cli value display (`lib.rs`, `repl.rs`).
- Measured `EvalVal::Ctor {` match sites: eval.rs 125, lib.rs 23,
  machine.rs 5, value.rs 4, proof_erasure_checker.rs 2, ken-cli lib.rs
  10, repl.rs 6.
- Publication stays unary: `to_rt` (`eval.rs:417`) emits the
  `spec/40-runtime/41-values.md` §3a constructor encoding.
- ken-kernel does not depend on ken-interp; ken-elaborator links it only
  as a dev-dependency.

## Acceptance

- **AC-1, constructor and case laws.** For v in {0, 1, 2, 63, 64, 65,
  4096} the interpreter's result equals the kernel's unary normal form,
  counted. Unit tests at `u64::MAX`: `succ` gives `Big`, `pred` of it
  gives `Small(u64::MAX)`, and round trips compare equal from either
  side. Dropping the re-narrowing in `pred` turns a pin red.
- **AC-2, one representation.** An allowed-inventory scan places every
  `EvalVal::Ctor {` construction inside the smart constructor, and a
  run-time pin finds no `Ctor { id: suc_id | zero_id }` in a Nat
  corpus's results. Bypassing the smart constructor at one site turns a
  pin red.
- **AC-3, consumer sweep.** Every match site above is classified as
  reading through `ctor_view`, non-Nat only, or needing a `Nat` arm; no
  wildcard swallows `Nat`. `to_rt` of `Nat(v)` gives the same §3a bytes
  as a hand-built Suc chain for v in {0, 1, 7, 300}. CLI display is
  byte-identical on a Nat-printing corpus.
- **AC-4, memory flat in v.** Run the readRange-fuel program and the wc
  `Counts` path at two sizes 16x apart under `env -u RUST_MIN_STACK`;
  report peak RSS and wall time. The slope stays far below 470 B per
  unit; disabling the smart-constructor redirect grows RSS about 16x.
  Each of the five sites without a runnable program is a GAP row.
- **AC-5, trust guard.** Kernel `trusted_base()` set-diff is zero and no
  kernel file changes. This is a guard against scope creep, not evidence.

## Stop

Stop and route to the Steward on any of the Architect's S1-S3, S5:

- an `EvalVal` reaching a `Term` that the elaborator, kernel or
  conversion reads;
- a consumer that needs v Suc cells on a hot path that `ctor_view`
  cannot serve;
- Nat published on a per-effect or per-step path, so §3a unary bytes
  bring the memory back (a binary canonical encoding is Spec's call);
- any proposal that the kernel or elaborator reduce binary Nat.

At release, check overlap with live candidates that touch
`crates/ken-interp/src/eval.rs`.
