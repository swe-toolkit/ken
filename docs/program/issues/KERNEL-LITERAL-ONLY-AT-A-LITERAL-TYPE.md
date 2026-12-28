---
id: KERNEL-LITERAL-ONLY-AT-A-LITERAL-TYPE
title: "The kernel admits a literal of any type, an empty one included, and its report of assumptions leaves literals out: today only the elaborator keeps a literal of type Bottom away"
status: active
owner: foundation
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Architect evt_t6x2wt45kcw5 section 6.1, ruling KERNEL-RECHECK-SAVED-EXPORT. Steward-framed 2026-12-27."
---

# A literal has a literal's type

## Objective

The kernel refuses a declaration classified as a literal unless its type is one
that has literals. No caller, trusted or not, can get an unreported assumption
that way.

## Fixed inputs

- **The gap.** `declare_primitive` with `PrimReduction::Literal`
  (`crates/ken-kernel/src/check.rs`) checks only that the type is a type.
  `GlobalEnv::trusted_base` (`env.rs`) leaves out everything classified as a
  literal. So a literal of type `Bottom` would be a false proof with an empty
  report.
- **No false proof exists today.** The Architect read the four places in the
  product that make literals. Each uses a type fixed by the prelude.
- **Why it matters.** Spec 18 §5 says that soundness does not rest on the
  elaborator, and that the report lists every primitive. Here neither holds.
- **Not simple.** `Decimal` literals stand at a data type, and
  `literal_classification_is_the_only_primitive_accounting_exclusion`
  (`crates/ken-elaborator/tests/km_literal_trust_accounting.rs`) admits a literal
  at `Type 0`.
- **The list of literal types** is in the ruling for the saved export
  (`evt_t6x2wt45kcw5`, section 2).

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** How the kernel learns which types have
  literals, who may say so and until when, and whether a literal at any other type
  is refused or reported. Name the change to spec 18 §4 and §5, if there is one.
- **AC-1.** Through the public functions of `ken-kernel`, a literal at `Bottom`,
  at an equality type and at a function type is refused, or it is in
  `trusted_base()`, as AC-0 rules. Each has its row.
- **AC-2.** Every literal that Ken's surface has today is still admitted, and the
  report for the prelude is unchanged.
- **Mutation.** Taking the check out turns AC-1 red. CI is green.

## Stop

- The kernel would need a new reduction rule, or would have to know the meaning of
  a literal and not only its type.

Checks: 2 fired: the Architect counted four product callers, and the kernel's own
check asks only for a type. 4 fired: read in `check.rs` and `env.rs` at
`4743c01c9`.
