---
id: RT-NATIVE-BORROWED-LANE-CHECKED-TYPE
title: "Native lowering admits a match onto the borrowed process-input lane from its case set's constructor names alone, so a list of any element type gets a borrowed leaf, and a nested match on an element constructor outside the four-row borrowed table refuses at native-build although provenance makes that leaf unreachable. Key the admission on the scrutinee's checked type, carried as an explicit field on the runtime Match, with today's rule kept wherever the type is not rigidly visible"
status: merged
owner: verify
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Architect ruling evt_7dcsn0qdafqmb on ABI-S2's A-d stop (language-implementer evt_pkyezk8nayxm; hold evt_7qcp68q6b803v; research advisory evt_2by4w115x1k81). B-a evt_74gjjrbrv0jnh: the wall predates ABI-S2. Steward scope evt_wrp06ygjgj1: its own node on the Language ring, ahead of ABI-S2's consuming fixture. Closes the Architect carry 'borrowed-leaf admission' and the predicate of RT-NATIVE-BYTES-TO-LIST inventory entry 1 and ABI-S2 entry 4. L1b Linux ABI program, Steward order."
---

# Borrowed-lane admission by checked type

Re-released to the Verify ring (L1b) on main `d11f18aa9`. The carry's
trigger fired: Adversary `evt_7fjew0mbe99kz` measured a consumer of a
borrowed-leaf binder that the backstop does not cover. Because of it,
`crc32`, `crc32_update` and `crc32_value` (package landed `224001eef`)
refuse at native-build, against the §6 exit bullet that every catalog
operation is `NativeTested` or carries a probe. The design,
`evt_7dcsn0qdafqmb` §§1-2 with the recorder AC of `evt_3jvnz3jc5g36p`,
stands.

**New counterexamples (Adversary, inferred attribution, not measured):**
- `fn r (os : List Bool) : Int` with `Cons o rest |-> add_int (match o
  {True |-> 1; False |-> 0}) (r rest)`. `ken run` exits 12; native-build
  refuses with N0001 "PrimitiveCall: add_int only supports Int
  arguments" (`primitive.rs:581`).
- An accumulator `up (st x i) rest` where `st` matches a two-Bool record
  and `i : Bool` is the element. It refuses "protocol machinery is never
  a source value at a boundary" (`aggregates.rs:2240`), even on `Nil
  Bool`. This is the `crc32_update` / `step_octet` / `step_bit` shape.
- The decisive pair: the same programs over `data L = LNil | LCons Bool
  L` native-build and exit 12.

**Sequencing.** A+C of LANG-NESTED-LIFTED-IH-NATIVE-USE also edits
`source.rs`. If it lands first, rebase onto it. Neither waits on the
other.

## Objective

A natively built program that matches on the fields of a list element
whose checked type cannot be borrowed builds and runs. It agrees with the
interpreter. Programs over `argv`, `env` and generic lists keep the
borrowed lane they use today.

## Settled inputs (main `5bc385c1c`; the ruling's anchors)

- **The counterexample (B-a).** `data P = MkP Int`, a `total` over
  `List P` with a nested `match p`, called from main on a constant
  two-element list. `ken check` and `ken run` give 0. The native build
  refuses at `lower_borrowed_match`: "has no borrowed constructor
  identity".
- **The two admission readers.** `source.rs` ~`:4059` (`admits_borrowed`)
  and `joins.rs` ~`:729` (`admits_borrowed_input`). Both test only that
  every case names a constructor in `borrowed_constructor_identity`
  (`mod.rs` ~`:15051`, four rows).
- **The fact's home.** Erasure's ordinary checked-match lowering has the
  checked type in hand (`CheckedCoreMatchView`). `RuntimeMatchCase`
  (`ir.rs` ~`:806`) carries only a constructor and binders.

The ruling (`evt_7dcsn0qdafqmb` §§1-2) is the design:
- `BorrowedLaneAdmission { ByCaseFamily, ExcludedByCheckedType }` on
  `RuntimeExpr::Match`;
- `checked_type_rigid_family_head`, true only on an `ind_former` head;
- the List and Prod exclusion rule;
- both readers conjoin `ByCaseFamily`.

Build it as written. The borrowed table stays four rows, and the frame
fingerprints do not change.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The new field and its construction sites (all `ByCaseFamily` except
erasure's ruled case), the helper in `checked_core.rs`, the two readers,
and the rows below. No change to the borrowed table, the process-input
binding, the prelude, or any fixture written to avoid the nested match.

## Acceptance

- **AC-0 (Architect, before code).** On `d11f18aa9`, confirm that the
  ruled List exclusion admits both new counterexamples above (element
  head `Bool`). Confirm their refusals arise at the two named readers,
  and name any third site the refusal passes through. If the ruled rule
  does not cover them, amend it before code.
- **AC-1.** The ruling's rows (a) to (f): the B-probe program native-runs
  to exit 0; the argv, env and generic-list controls keep the borrowed
  lane and agree; an erasure pin on the emitted field; site attribution
  for both readers, with GAP and its reason if one is unreachable.
  Plus (g) and (h): both new counterexamples native-run to exit 12, and
  the `crc32` standard check (`3421780262`, exit 12), its off-by-one
  control (exit 11) and the empty input (exit 0) native-run and agree
  with `ken run`.
- **AC-2.** The ruling's mutations m1 to m4, each restored byte-identically.
  m3, which excludes every List, must redden the argv control.
- **AC-3.** Full-workspace CI is green on the exact candidate.

## Stop conditions

The ruling's pre-registered C-b and C-c go to the Architect:
- an element head arrives tagged `const`;
- a control reddens with every mutation restored.

Do not widen the rule to `const`. Do not add a table row.

Checks: 7 fired. The counterexample is the measured B-a program, re-run
as written. 8 fired. Over-exclusion still makes the counterexample green,
so m3 against the argv control is the discriminator. 2 fired. The fan-in
is the two named readers. The ruling's sweep found no third reader of
the borrowed table outside `lower_borrowed_match`.

## Adopted rulings (binding over the text above)

- **AC-0 ruled** (Architect `evt_4374ysd2fxrfn`, adopted). The ruled List
  exclusion covers both the Bool and Octet counterexamples; no design
  amendment. Sites corrected: the readers are `source.rs:4533` and
  `joins.rs:801`; `joins.rs:1387/1413` is the defensive abort; and
  `core.rs:17207` is the ungated downstream consumer that excluding the
  outer match keeps unreached. AC-1 records each row's measured reader
  route. AC-2: m1 must redden a row routed through 4533 and m2 a row
  routed through 801. **New stop C-d:** with the field implemented,
  either counterexample still refuses (the Architect names the other Trap
  producer), or either mutation reddens no row.
- **D-a disposed under D-b; m1 struck** (Architect `evt_4genxgq8v8j8n`,
  adopted). AC-2 no longer requires m1 to redden a row, and stop C-d no
  longer applies to m1. The `source.rs:4533` conjunct stays in the patch,
  fail-closed. m2, m3, m4, the off-by-one control and the erasure pin are
  still owed. **GAP-BL1** (verbatim): "source.rs:4533 conjunct: P1
  reached the source carried reader 1,330 times across 89
  rt_parity_native tests, only with effect-operation dispatch families
  (Coproduct, FSOp, ConsoleOp, ClockOp, EntropyOp), none with a borrowed
  constructor identity, so no admission depends on it. A `List Bool`
  witness at a process-object shape routes to joins.rs:801 (origin 787).
  The conjunct is retained fail-closed; no executable witness pins it."
  GAP-BL1 does not hold landing.
