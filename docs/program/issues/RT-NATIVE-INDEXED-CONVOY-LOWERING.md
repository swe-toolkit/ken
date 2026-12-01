---
id: RT-NATIVE-INDEXED-CONVOY-LOWERING
title: "A dependent match on two same-indexed vectors elaborates to a convoy, a recursive eliminator whose motive is a Π telescope over an erased equation, so its result and each computational IH answer are functions. Native lowering compiles recursors for first-order answers only, and the native runtime has no durable closure lane, so a Vec zip refuses at the motive guard. Raise each method's arity by the motive telescope's runtime-visible binders in erasure, so each saturated IH use is a direct call, and refuse a partially applied IH at admission"
status: merged
owner: runtime
size: L
tier: T1
gate: architect
depends_on: [RT-NATIVE-INDEXED-FAMILY-LOWERING]
blocks: []
github: null
origin: "Architect ruling evt_6a134t5e4mfkr on INDEXED-FAMILY's Y4-d stop (third advancing, evt_tp1rehxgarss), after research advisory evt_7t7gydw2s34m5; Steward recut scope evt_3xmyjt1heygej. The convoy rows W1 and W2' leave RT-NATIVE-INDEXED-FAMILY-LOWERING and refuse at its pinned motive guard; their lowering is this node. L1 Linux ABI program, after PX11-NATIVE-STREAM-SOCKET-PARITY, which does not consume a convoy. Steward order."
---

# Native lowering of indexed convoys

## Objective

The Int convoy W1 builds natively and agrees with the interpreter without
sending a closure across the native boundary. W2' measures the separate carried
String/bytes-primitive refusal, pinned as N0003; the successor
`RT-NATIVE-CARRIED-BYTES-PRIMITIVE-OPERAND` owns that backend gap.

## Settled inputs (main after INDEXED lands; Architect `evt_6a134t5e4mfkr`)

- **The rows.** W1 and W2' from INDEXED's D0 (`thr_5bct5cf5t57aj`), the
  Int and String `zipPrimitive` convoys. On INDEXED's landed scope they
  refuse E0075 `unsupported_dependent_motive` at
  `decl:native-program::zipPrimitive`.
- **The motive.** `λk. λv. Π(e : Eq Nat k n). Π(w : Vec A k). Vec A n`.
  `e` is Ω-sorted and erased, and `w` is runtime-visible.
- **The walls past the guard.** With the motive's Π arm admitted, W1 and
  W2' reach object emission. There, a closure has no durable lane
  (`cranelift_backend/lowering/boundary.rs`), and a case closure of arity
  0 meets 3 constructor fields (`lowering/core.rs` ~`:17276`).
- **The fact's home.** `CheckedCoreMatchView` (`checked_core.rs` ~`:314`)
  carries the motive. `RuntimeComputationalMatchCase` (`ir.rs` ~`:817`)
  carries no motive arity, so the raising is decided in erasure.
- **Starting code.** `index_only_type` and `is_equality_type` at WIP
  `f3958b11e`, reachable from `wip/RT-NATIVE-INDEXED-CONVOY-LOWERING-y4`.
- **Design direction (ii).** Each method takes the telescope's
  runtime-visible binders as parameters, and erased `Eq` binders add none.
  Each IH use saturated against them is a direct call of the raised arity.
  A partially applied IH refuses at admission under a named lane. A
  durable closure lane (i) is not adopted.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Index-convoy motive admission and its erased application commute, plus the
rows below. AC-0 measured no IH uses or slots, so no IH-arity raising or
partial-IH lane is in scope. No kernel, surface, trust or prelude change, no
durable closure lane, and no fixture rewritten to avoid the convoy.

## Acceptance

- **AC-0 (D0, then Architect, before code).** With the Π arm restored on
  the landed base, count over W1 and W2':
  - IH uses saturated against the telescope's runtime binders;
  - partial IH uses;
  - slots that use their IH more than once.

  Attribute each emission refusal to its match or IH. The Architect then
  rules the raising, the refusal lane and the pins.
- **AC-1 (Steward-authorized recut).** W1 builds natively and agrees with
  `run_program` on exit and stdout: `(0, "")`. W3 and W4' remain native
  parity at `(41, "")`. W2' agrees with `run_program` at `(0, "seven\\n")`
  and its native build refuses with N0003 whose Display contains
  `a primitive-call operand is a specialized-only surface`. The W2' test
  documents that non-convoy control X4 refuses identically and names
  `RT-NATIVE-CARRIED-BYTES-PRIMITIVE-OPERAND` as successor.
- **AC-2.** Restore each mutation byte-identically. m1 (leading equation
  false) makes W1 refuse N0001; m2 (revert the Π arm) makes both W1 and W2'
  refuse E0075 `unsupported_dependent_motive`; m3 (disable the commute)
  makes W1 refuse N0001. Report W2' lane as well as W1's for m2.
- **AC-3.** Full-workspace CI is green on the exact candidate.

## Stop conditions

- The implementation needs a kernel, surface, trust or closure-lane change.
- A row's fixture trips the provider safety flag while it is being
  written. Stop to the Steward. No seat retries it in other wording.

## Symptom inventory (§1b)

Architect entries 1–3 carried from `RT-NATIVE-INDEXED-FAMILY-LOWERING`:

1. After Ruling 4: a convoy motive whose Π telescope depends on the motive
   binders only through Vec index arguments (W1, zipPrimitive); an elaborator
   index-refinement cast between types that differ only in Vec index arguments
   (W4'); a sigma in main (W2, unattributed). Keyed on: dependence or
   difference located only in index arguments of an indexed family (W1, W4').
   W2 is not yet keyed.
2. After the amended R1 and R2: the computational-IH paired walker (raw Term
   against CheckedCoreBodyTerm) meets a raw node that the body view lowered
   away (predicted: an index-refinement Cast, W1 and W2'); separately, W2c's
   sigma is a class-record carry outside this node. Keyed on: a raw-plane node
   with no checked-plane counterpart, after the body view erased
   runtime-invisible structure.
3. After the peel in the computational-IH walker: W1 and W2' (recursive
   convoy matches) refuse in object emission. W1: a Closure has no durable
   lane and cannot cross the boundary. W2': a selected case closure expects 0
   parameters, but the matched constructor supplies 3 fields. W3 and W4'
   (non-convoy) execute at 41. Keyed on: a recursive match whose motive is a
   Π telescope, so that its result and its computational IH answer are
   functions.

4. Commuted arm left as an applied closure; compiled as an out-of-line unit
   with a carried result, refused by a specialized-only primitive consumer,
   keyed on a closure value surviving erasure.
5. Correction to entry 4: the N0003 is independent of the convoy (X4 control
   on main `803c21e67`); keyed on a carried String reaching a specialized-only
   bytes primitive.

Checks: 2 fired: the checked-core classifier preserves Convoyed precedence,
with u2a and u2b pinning the earlier arm and its fall-through. 7 fired:
W1/W3/W4' parity and W2' N0003 refusal measured at implementation tip
`6dcd526632bc109fc9af6674cad54caf87be0669`. 8 fired: m1–m5 reddened their
named rows, including W2' moving off N0003 to E0075 on m2 and N0001 on m3.
