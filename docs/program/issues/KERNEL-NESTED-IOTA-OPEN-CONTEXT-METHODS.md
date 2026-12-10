---
id: KERNEL-NESTED-IOTA-OPEN-CONTEXT-METHODS
title: "Kernel incompleteness: the nested-eliminator helpers re-infer the motive's sort and re-check built host methods in an empty context, so an open motive or captured outer variable raises VarOutOfScope (infer_elim refuses; whnf leaves iota stuck). Infer the leaf sort once in the real context and thread it, so open nested matches check and reduce"
status: merged
owner: language
size: M
gate: architect
tier: T1
depends_on: []
blocks: [LANG-NESTED-INDUCTIVE-DEPENDENT-MATCH-OUTER-SCOPE]
github: null
origin: "Architect D1 disposition evt_n1m9r9ca7rx2 on LANG-NESTED-LIFTED-IH-NATIVE-USE filed the iota finding. Re-scoped by the Architect's OUTER-SCOPE kernel disposition evt_4s5b8yg4qct2x (thr_3206m1ea7y3r4), same class, and placed on L1b. The kernel ring is down (operator 2026-12-06), so the Language ring implements under the Architect gate. Steward-framed."
---

# Nested eliminator helpers drop the real context

## Objective

A dependent match on a nested inductive whose motive or methods mention an
outer variable checks and reduces exactly as the closed form does. The
kernel accepts nothing new: today every such path refuses or gets stuck,
and none accepts a false term.

## Fixed inputs (origin/main `8facf8ca5`; anchors perishable)

- **Motive sort, two sites** in `crates/ken-kernel/src/inductive.rs`.
  `intrinsic_former_lift_type` (:1454) calls
  `infer_motive_level(env, &Context::new(), ..)` at :1484.
  `intrinsic_former_lift_term` (:2060) does the same at :2084. The motive
  there is the caller's motive weakened past fields and binders, so it is
  open.
- **Built host method check, one site.** :2045
  `crate::check::check(env, &Context::new(), &body, &host_method_type)`
  checks a body whose embedded methods are weakened only by `binder_count`.
  When those methods capture an outer variable, `iota_reduct` returns
  `VarOutOfScope { index: 3, depth: 1 }`. The witness is r3in, in
  `/workspaces/ken/tmp/language-lifted-D1.B6xIYt/`.
- **Entry points.** `method_type` (:2138) has no `ctx` parameter.
  `infer_elim` (check.rs:703) has already computed `motive_sort` in the
  right ctx at :690. `iota_reduct` (:2293) reaches :2084 through
  `structured_lift_term`. conv.rs:353 swallows its error with
  `if let Ok(..)`, which leaves the redex stuck.
- **The OUTER-SCOPE repro** (SHA256 `4cdf60d2...`, Architect report
  `evt_5chz9me59a1tr`) gives K0001 `VarOutOfScope` on main and on both
  LIFTED-IH squashes. Language's probe3 patch holds the kernel test below.

## Deliverable (Architect design, evt_4s5b8yg4qct2x)

- Infer the leaf sort once, lazily, from the un-weakened motive in the
  context where it is in scope. Keep it in a `MotiveLeafSort` holding a
  `OnceCell<Sort>`, and thread it through `structured_lift_type` and
  `structured_lift_term` into both intrinsic helpers. They call
  `leaf.get()?` in place of the empty-context inference. A `Sort` carries
  only a `Level`, so passing it down is exact under weakening.
- Add `method_type_in(env, ctx, ..)` and `iota_reduct_in(env, ctx, ..)`.
  `method_type` and `iota_reduct` stay as wrappers over the `_in` forms
  with `&Context::new()`, unchanged for closed motives.
- Kernel callers move to the `_in` forms with their real ctx:
  `infer_elim` at check.rs:703, and conv.rs:353.
- Do not re-infer through a guest-params path.
- Make the :2045 host-method check sound in an open context in the same
  change. Under `iota_reduct_in`, either check against the real ctx or
  show the check is redundant with the leaf sort. If that needs its own
  design, stop and return it to the Architect; do not guess.

## Acceptance

- **A1.** The kernel test
  `open_nested_motive_infers_before_method_type_drops_context` passes
  through full `infer_elim`. Reverting the :1484 site reddens it.
- **A2.** The same open motive reduces through `iota_reduct_in` in
  conversion, in a definitional-equality row that is stuck today.
  Reverting the :2084 site reddens it. The r3in redex reduces under `whnf`
  in its measured open context, and a closed-method nested iota row
  reduces as before.
- **A3.** The OUTER-SCOPE repro passes the K0001 site under the CLI
  build.
- **A4, the consumer sweep.** Classify every `method_type(` and
  `iota_reduct(` caller across `crates/`: about 52 matches, `git grep` at
  the candidate. Each is either closed-motive and keeps the wrapper, or
  open-motive and moves to `_in` with its ctx. Decide the elab.rs sites
  the Architect named (4757, 4783, 5107, 5765, 6692, 8050, 8289, 9744,
  28053, 28394, 28683, 31218) one by one, not by assumption.
- **A5.** Record a per-site classification of the remaining
  `Context::new()` uses in inductive.rs: :122, 1047, 1259, 1415, 1548,
  1578, 1624-5, 1720, 1782-3. :1548, :1720 and :1782-3 move to the
  threaded ctx; the type side passes the empty context. Each unchanged
  site outside the threaded set is either exact-or-empty with its Err
  propagated and never defaulted, or builds a real ctx (:1047). The two
  `classify` sites :673 and :748 are recorded as pre-existing fail-closed
  residuals, with probe receipts a5-{base,probe}.log. They go to
  `KERNEL-FIELD-DOMAIN-SORT-IN-TELESCOPE` (Architect amendment
  `evt_ccg49k2d9jf`, replacing the closed-domain premise).
- **A6.** Name the kernel and elaborator targets run. Full CI is green on
  the exact candidate.

## Stop conditions

- The fix changes what the kernel accepts beyond these open-context
  shapes, or adds a trusted fact: return it to the Architect.
- The :2045 check needs a design the ruling does not give.
- A consumer in A4 cannot be classified without a context it does not
  have.

Checks: 2 fired. The Architect's fan-in names the two
`infer_motive_level` sites. The third empty-context site, the :2045 host
method check, sits on the same `iota_reduct` path; it is this node's
original finding and is folded in rather than left as a sibling. 3 fired:
`git grep 'method_type(\|iota_reduct('` over crates/ at 8facf8ca5 gives 52
matches, and the A4 sweep covers all of them.

## Closure

Landed `5d8ad64ca` (PR #5899) against the frame as approved at exact
`e0480da09`. OUTER-SCOPE A1 reruns on the landing; NORMALIZATION-COST
rebases onto it.
