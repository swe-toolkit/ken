---
id: LANG-ELAB-INSTANCE-HEAD-ARITY-PANIC
title: "An instance head naming an under-applied family panics ken check (exit 101) in build_ctor_buckets_once. Admit written types at the instance head, and every other raw elab_type route that feeds a body before the kernel check, as a diagnostic"
status: ready
owner: language
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary evt_533gtet6x589n on LANG-ELAB-NESTED-PATTERN-ARITY-PANIC (c2405a97a): unclosed sibling route. L1b language: elaborator gaps. Steward-framed 2026-12-20."
---

# An under-applied family at an instance head is a diagnostic

## Objective

`LANG-ELAB-NESTED-PATTERN-ARITY-PANIC` established that a written type
naming an under-applied family is a diagnostic from `ken check`, never a
panic. It guarded signatures, let annotations, ascriptions and the bucket
arity check. An instance head is another written type, and it still
reaches match compilation unchecked.

## Settled inputs

- **Reproducer** (reported at origin/main 131dc2739, debug `ken check`):

  ```
  data Triple (s : Type) (f : Type) : Type where {
    MkTriple : Int → s → f → Triple s f;
    Other : f → Triple s f
  }
  class Pick a {
    pick : a → Int
  }
  instance Pick (Result (Triple Bool) Int) {
    pick = λp. match p {
      Err (MkTriple n _ _) ↦ n;
      Err (Other _) ↦ (1 : Int);
      Ok n ↦ n
    }
  }
  ```

  Exit 101, `index out of bounds` at `ken-kernel/src/subst.rs:264`, via
  `elaborate_associated_rdecl`, `check_match_result`,
  `infer_match_with_predicates` and `build_ctor_buckets_once`.
- **Reported controls.** The head `Result (Triple Bool Bool) Int` exits 0.
  The same bad head with body `λp. (0 : Int)` exits 1 with K0004.
- **Route.** `elab_instance_decl` (`elab.rs` near :21445) calls
  `elab_type` on the head with no `ensure_written_type_is_a_type`. Other
  raw `elab_type` callers named by the reporter and not probed: the
  constraint head (near :21518), `resolve_instance_dictionary` (near
  :17513), class, effect and cell types (near :22379, :22528, :22533), and
  the `infer_pi`/`infer_sigma` domains (near :15483, :15516).

## Acceptance

- **AC-0.** Reproduce at the build head. For each raw `elab_type` caller
  listed above, state whether its result can feed match compilation or
  another kernel-substituting walk before the declaration's kernel check.
- **AC-1.** The reproducer exits 1 with a user diagnostic, not 101. Every
  caller AC-0 finds reachable gets the same admission and a row (inline
  source), each red at the base with the panic. The well-formed control
  still checks.
- **AC-2.** Reverting the instance-head admission reddens its row; name
  the row and assertion. Existing `lang_elab_nested_pattern_arity_panic`
  rows stay green. CI green, with a `scripts/ci-read-sets.d/` fragment
  only if a new test reads files.

## Stops

Hand back if a reachable route needs a kernel change, or if the admission
refuses a source that checks at the base.

Checks: 2 fired: the fan-in is every raw `elab_type` caller, not only the
reported route; AC-0 enumerates them at the build head. 7 fired: the
predecessor's fix closed its counterexample on four routes; AC-1 re-runs
the same shape on each sibling AC-0 finds reachable.
