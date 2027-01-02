# Conformance corpus

The executable, black-box behavioral tests that define "correct Ken." Each case
pins a specific spec section (`../spec/`) and states an **input → expected
behavior** that any conforming implementation must satisfy. Conformance is the
CI gate every team's work passes (`../docs/program/04-git-and-integration.md`);
it is also how the Spec enclave cross-checks the spec against permissive
references and first principles (`../CLEAN-ROOM.md`).

## Layout

```
conformance/
  kernel/        — 10-kernel/ behaviors (universes, pi-sigma, inductive,
                   identity, observational, conversion, judgments)
  verify/        — 20-verification/ (spec-syntax, obligations, prover,
                   diagnostics, protocol)
  surface/       — 30-surface/ (lexical, grammar, declarations, classes,
                   modules, data-match, numbers, effects, collections, ffi-io,
                   elaboration)
  runtime/       — 40-runtime/ (values, evaluation, termination, capacity,
                   native backend differential-equivalence)
  stdlib/        — 50-stdlib/ (lawful instances, verified building blocks)
  security/      — 60-security/ (information flow, constant-time discipline,
                   capabilities & authority, trust model & TCB, policy-as-code)
  behavioral/    — 70-behavioral/ (assumption-boundary export emitter,
                   trace/instrumentation contract, Temporal datatype +
                   delegated export flow, agentic boundary)
```

## Case format

Until the surface syntax and harness are fixed, cases are written as
**structured markdown** (or a small JSON/TOML once the harness lands,
OQ-harness). Each case:

```
## <case-id>          e.g. kernel/universes/type-in-type-rejected
- spec: <section>     e.g. spec/10-kernel/12-universes.md §1
- given: <input>      a core term / surface program / obligation
- expect: <behavior>  accepts | rejects(reason) | reduces-to(v) | proved
                      | disproved(countermodel) | incomplete(hole) | error(kind)
- why: <one line>     the property this pins (often a non-reproduction of a
                      prototype gap, or a soundness commitment)
```

Cases tagged **(oracle)** are to be confirmed against Ken's reference
interpreter once it is available; before then, ground them against the existing
`/spec`, permissive references, and first principles. Cases tagged
**(soundness)** encode a kernel soundness commitment
(`../spec/10-kernel/README.md §5`) and must never regress.

## Seeds

This directory is seeded with representative cases per area (the files below)
that establish the format and pin the **load-bearing non-reproductions** of the
prototype's gaps. The build teams grow the corpus as they implement; a spec
claim with no conformance case is a claim no one can rely on
(`../spec/00-overview.md`).

- `kernel/seed-kernel.md` — `Type:Type` rejection, dependent Σ, `J` on
  non-`refl`, SCT accept/reject (the four kernel commitments most worth pinning
  first).
- `kernel/seed-k1.md` — K1-scoped subset (33 seed cases covering AC-1 through
  AC-8).
- `kernel/inductive/seed-wstyle.md` — K1.5 W-style/Π-bound induction:
  structural admission, function-shaped IH, W-style ι, conversion, and
  unchanged direct/negative controls.
- `kernel/inductive/seed-nested.md` — the nested-positive extension (`14 §3.2`,
  `§7.8`, `§8.5`, `§9.5`): fresh-carrier structural admission with no name
  allow-list, load-bearing lifted IH and nested ι, separate unknown/
  non-positive/nested-negative controls, and unchanged direct/W-style behavior.
- `kernel/inductive/seed-own-parameters.md` — a direct recursive occurrence at
  the family's own parameters is accepted, while an occurrence at another
  parameter is refused at declaration (`14 §1`, `§6`).
- `kernel/observational/seed-observational.md` — K2-scoped seed cases (Omega-PI,
  funext, propext, Eq-by-type, cast regularity/computation, J-on-nonrefl,
  quotients, truncation, UIP).
- `kernel/inductive/seed-k4-omega-motive-elim.md` — K4 **elimination into `Ω`**
  (`14 §3`): the general eliminator's motive codomain is a **sort** (`Type ℓ' ∪
  Ω_l`, not a wildcard), so an `Ω`-codomain motive **proves a per-branch-varying
  proposition** by case-split on a relevant scrutinee — the **capability flip**
  (`refl : (x:Bool) → IsTrue (bool_leq x x)` via `elim_Bool`; accepts post-K4,
  rejected pre-K4) that un-gates the lawful-classes accept arm; the **non-sort
  codomain reject** (sort, not wildcard); **sort-agnostic ι** (no new reduction
  path); and the ★ **conv-embedding commutation** (into-`Ω` narrows — two elims
  with the same motive but different proof methods are **conv-equal**, proof
  irrelevance preserved through conversion with no new conv rule; a
  proof-relevant-`Ω`-elim leak-out is the danger it rules out).
- `kernel/observational/seed-k5-omega-fragment.md` — K5 **the observational
  fragment** (`16 §1.4`): the two prelude rules that **close** the two `Eq`
  reducts — `(Top-Intro)` `tt : Top` (same-nullary-ctor ⇝ `Top`) and
  `(Bottom-Elim)` `absurd C p : C` **with `C : Omega_l` only** (distinct-ctor ⇝
  `Bottom`, ex-falso). `Top`/`Bottom` are **bare `Omega_0` sub-singleton prelude
  constants**, not the K1 `Unit`/`Empty` coerced in (`§1.3` correction). Seven
  discriminating cases: the two **capability flips** (`tt` closes a `Top`-goal,
  `tt ∉ trusted_base()`; `absurd` discharges from a `Bottom`-hyp) with
  pre/post-K5 verdict flips; the **motive-is-a-sort** boundary (`Omega`-only,
  not a wildcard — `Type`-motive rejected); the **proof-is-`Bottom`** premise (a
  non-`Bottom` proof rejected — the consistency-critical net); the ★★ **AC6
  SCT-launder** reject (a recursion hidden in an `absurd` subterm must be
  rejected — flips to admit against a `collect_calls` that skips `absurd`; the
  K2c hole one position over); the **no-new-rule** posture (`absurd` neutral,
  `eq_reduce` unchanged, Ω-PI conversion); and the **antisym two-branch**
  integration (`tt`/`absurd` close a decidable-order law — the `51 §6`
  complete-instance un-gate).
- `verify/seed-verify.md` — a proved postcondition, a disproved one with a
  countermodel, an incomplete one with a hole, and the soundness regression (Z3
  cannot force a false `proved`).
- `surface/seed-surface.md` — elaboration invariants (well-typed output,
  ambiguity-is-an-error), retired Bool primitive-name refusals, and matching
  derived-operation values; the `data`/`match`/refinement cases are homed in
  `data-match/` (below).
- `surface/effects/seed-effects.md` — `36` effect-row inference, higher-order
  parameter-row handoff, interaction-tree denotation, capability gating,
  state/handlers, and action-valued `let` cases with runtime and erased-context
  controls.
- `surface/seed-parser-nesting-limit.md` — parser-stage acceptance at level
  65536 and the E0001 message/span at level 65537; red until the parser nesting
  limit lands, with no later-processing guarantee.
- `surface/operators/seed-reserved-infix-names.md` — the exact six reserved
  notation identities admitted as ordinary symbolic global names: isolated
  four-context rows plus a simultaneous distinct-body fixture pin both omission
  and cross-row non-collapse; an excluded-grammar matrix keeps local/structural
  names identifier-only; two token-class operator-value triples, seven
  identifier-head pairs, and fourteen generic/reserved operator-head pairs pin
  both `application_atom`-bearing productions; alias pairs remain one identity;
  `!=` and `in` remain refused with live controls. Reserved-name and
  non-temporal application-atom arms are red until
  `LANG-RESERVED-INFIX-NAMES`; the temporal rows separately wait on the
  unavailable `RED-UNTIL-TEMPORAL-EXPRESSION-SURFACE`.
- `surface/operators/seed-standard-infix-binding.md` — the standard **meanings**
  of `∧ ∨ ≤ ≥ ≠`, their standard fixities, and the use-site call-completion
  contract. Identity rows pin that `∧ ∨ ≤` are re-exports of the extant
  standard bindings rather than second definitions, and that `≥` is derived
  over `leq` rather than an `Ord` field the class never declared; the
  completion rows pin the policy to the defining `GlobalId` across an alias, a
  user's own `≤`, and an explicit partial application; the `≠` rows pin the
  closed five-carrier comparator inventory, `Decimal` keyed on its registered
  representation, and the two distinct refusals (a closable table miss versus a
  structural refusal that no registration closes). Rows needing completion are
  red until `LANG-STANDARD-INFIX-CALL-COMPLETION`; the identity, class-field
  and inventory rows are live.
- `surface/operators/seed-membership-binding.md` — `∈`'s standard meaning, its
  carrier-first completion, and the provider discipline. Resolution rows cover
  all four standard views over three heads (the set arm shares the ordered-key
  head, so a coarser key collapses two of them); the inference-order row uses a
  query type two providers accept, the one arrangement where LHS-first and
  carrier-first disagree; the witness row pairs a view validated under one
  comparator with a second that orders differently, because a single-comparator
  fixture is green under both implementations. `Membership Tree` is refused with
  the canonical-one-per-head conflict named as the reason, and missing versus
  ambiguous providers must be distinguishable. `Bool`-primary is asserted
  structurally, since no value-level case separates it from an `Ω` elimination.
  Completion rows are red until `LANG-MEMBERSHIP-OPERATOR-SURFACE`; the
  `Bool`-primary and fixity rows are live.
- `surface/data-match/seed-data-match.md` — L2 sum types + `match` + refinements
  (`34`): real constructors + a computing `elim_D`, `match`→`elim_D` (nested),
  the **required exhaustiveness** safety (non-exhaustive rejects naming the
  unmatched pattern; kernel-backed totality, `34 §4.4`), reachability, indexed
  (GADT-like) families (explicit dependent-constructor signatures,
  impossible-application rejects *while* the impossible arm is
  omittable-by-absurdity, omitted possible arms reject), per-branch definitional
  refinement (`22 §3` hypothesis), proof-returning dependent `match` motives
  into `Ω` with wrong-specialized-branch rejection, and refinement types as
  checked subset-Σ values (pair plus proof obligation on introduction,
  `Proj1` on free forgetting).
- `surface/numbers/seed-numbers.md` — L1 numeric model (`35`): arbitrary-
  precision `Int` exactness above 2⁵³, literal defaulting (`2:Int`/`2.0:Float`/
  `2.0d:Decimal`), the fixed-width no-overflow obligation + no-silent-wrap seal,
  `Decimal`-exact-vs-`Float`-honest, explicit conversions, the kernel-primitive
  vs prelude-law boundary, `Char` surrogate exclusion.
- `surface/numbers/seed-f1-bignum-int.md` — WP F1 genuine arbitrary-precision
  `Int` (`18a §5.2.1`, first Phase-2 BUILTINS tranche WP): no-wrap totality
  across the **i128 ceiling** (the distinct non-reproduction from
  `seed-numbers.md` AC1's f64 carrier — closes the OF1 2⁶⁶ blind-spot), the
  `18a §3` **independent** differential oracle (never the production crate on
  both sides), the eval↔`Value::BigInt` store round-trip F1 **establishes**
  (byte-identity + `minimal_limbs`; no `to_rt` `BigInt` arm today), and the
  workspace-green + §63/ADR-0009 crate-vetting hard-ACs.
- `surface/numbers/seed-decimal-char-demote.md` — WP Decimal/Char DEMOTE
  (`18a §5.6.1`/`§5.9.1`/`§5.2.2`, second Phase-2 BUILTINS tranche): a **TCB
  removal by removal-not-shadowing** — native `*_decimal` ops + the `Char`
  primitive **type** deleted, replaced at the source level by derived
  `(coeff:Int, exp:Int)` + subset `Char = Σ(c:Int).isScalar c` over F1 bignum
  `Int`. The checked-Char Σ/pair representation and its distinction from `Int`
  are **deferred — W5**; current lowering remains carrier-only. Pulls up the
  **`leq_int` ordering arm** (ruling (A), the derived-def prerequisite) with
  its **independent** differential oracle (never `num-bigint`'s `Ord`
  both-sides); closes **both F4 halves** (saturating-`mul` *and* the sharp
  false-`True` `eq` — a wrong value in the tested-not-trusted ring, not a false
  proof); the derived `Decimal`/`Char` **ops** remain live. The `Num`/`DecEq`/
  `Ord` **law**-carrying instances re-home to the lawful-classes lane; checked-
  Char projection/law lifting is **W5-deferred**. Char pin 1's
  `isScalar := IsTrue(inRangeBool)` Ω-encoding is live; checked pair extraction
  computing the scalar proof is deferred with the runtime face.
- `surface/collections/seed-collections.md` — L3 strings & collections (`37`):
  `String` as a canonically encoded **NFC UTF-8 primitive**: byte-length ≠
  char-length through live interpreter values; `byte_length`/`char_length`
  and other unpromoted Ops remain opaque to kernel conversion, with their
  `Refl` equations deferred to K3. The kernel-WHNF Op rules cover the
  registered Int and UInt8 literal operations (`16 §2.2`) and checked-literal
  `string_to_list_char` (`../spec/10-kernel/17-conversion.md §1`); **not**
  `List Char`;
  `List`/`Option`/`Result` transparent
  inductive (L2) and `Array` abstract with durable kind `0x06` and extensional
  persistent behavior (the heap `Map`/`Set` `0x07`/`0x08`
  model is **superseded** by the proved BST, `stdlib/map/seed-map.md`); the
  combinator laws as **emitted propositions**; **infinitude without
  coinduction** (the fuel-bounded inductive `unfoldUpTo` + the
  no-coinductive-**construct** absence net); the `DecEq`-key **verdict flip**;
  and the verified `sort` whose imported `is_sorted` plus count-equality
  `Perm a (eq_from_ord a leq) ys xs` obligation is asserted with the `Perm`
  conjunct present.
- `surface/bytes-io/seed-bytes-io.md` — L6 `Bytes` + binary I/O (`38 §1`):
  `Bytes` as a `14 §5` primitive (`0x05`, immutable, `b"…"`/`0x[…]` literals),
  interpreter-side primitive-operation behavior + no-silent-OOB partiality,
  effect-tracked I/O
  (`read_bytes`/`send` carry their `[FS]`/`[Net]` rows — the L5 `36 §1.4` gate,
  referenced not duplicated), explicit `encode`/`decode` (no hidden charset),
  and the one-directional round-trip law:
  ```text
  ∀ (s : String). Equal (Result Utf8Error String)
    (bytes_decode (bytes_encode s)) (Ok Utf8Error String s)
  ```
  is provable; the reverse is **not** a law.
- `surface/bytes-structural-view/seed-bytes-structural-view.md` — SUB-1's
  bounded `Bytes ↔ List UInt8` view (`37 §2.6`): both runtime inverse
  directions, the exact four-name `trusted_base()` delta, the registered-
  postulate-vs-`Refl` honesty discriminator, and a real structural byte fold
  with no cached length or consumer `Axiom`.
- `surface/ffi-io/seed-ffi-io.md` — L7 `foreign` FFI + the trust boundary
  (`38 §2–§4`): a `foreign` is a typed, effect-rowed, capability-gated **listed
  postulate** (`declare_postulate` → `trusted_base()`); foreign-as-listed-
  postulate routed through the **real** B1 export (the dependency pair —
  relied-on-by-**call** listed in `P` / not-relied-on absent), `pure`-as-claim
  projects to *trusted* **never** `Q` (the over-claim pair, trusted-by-typing-
  is-not-`Q`), boundary `requires`/`ensures` lower to runtime-checked `tested`
  assertions, effects mandatory via the real `36 §1.4` escape check (the flip)
  with the **`pure`-but-effectful** named residual, capability+effect
  composition (couples Sec2), and a G6 round-trip proof in an FFI-using verified
  component.
- `surface/ffi-io/seed-root-execution.md` — effective-root startup
  admission (`32 §1`, `33 §3.2.1`, `38 §1.10.1`): the exact header-marker
  forms, the effective-UID/marker truth table across interpreter and native
  startup, and the marker's separation from filesystem authority and
  command-line/environment inputs.
- `surface/ffi-io/seed-directory-stream.md` — ABI-S2 directory batches:
  empty and multi-batch results, sticky `DirectoryEnd`, exactly-once names for
  an unmodified directory without an order promise, and `NotDirectory` under
  `FileOperation.OpReadDirectory` when a regular file is opened as a directory.
- `surface/ffi-io/seed-filesystem-directory-bracket.md` —
  RT-FS-NAMES-FROM-AN-OPEN-FOLDER, `38 §1.14.3`, `62 §3.3`: no-follow
  links, opened-directory identity, both opening forms, held-right and
  metadata boundaries, EXECUTE/Net removal, returned-cap revocation and slot
  reuse, rooted paths, mode-000 opening, and nested brackets.
- `surface/ffi-io/seed-directory-stream-enoent.md` —
  SPEC-REMOVED-DIRECTORY-END `38 §1.14.2`: ENOENT from a removed held
  directory yields sticky End in both lanes; per-entry status ENOENT omits
  only that record, including the middle, fill-end, and sole-entry positions.
  Other read and status errors remain errors; batches stay nonempty and within
  one 32768-byte fill.
- `surface/ffi-io/seed-clock-entropy.md` — RT-CLOCK `38 §1.15`: Strict
  package-home import pairs, the two scoped clock floor families, process-local
  monotonic readings, deadline domain and same-clock behavior, exact entropy
  count bounds, and `Unsupported` when the kernel source is unavailable.
- `surface/ffi-io/seed-system-host-facts.md` — RT-HOST-FACTS-OF-THE-SYSTEM
  `38 §1.17`: ordered raw system names, fresh affinity counts, process IDs
  and group order; full, fresh user/group account records, raw name octets,
  no-lookup key refusals, ordered group lists and database limits; exact
  `EPERM` mapping and the `System` effect-row boundary.
- `surface/ffi-io/seed-host-niceness.md` — RT-HOST-NICENESS `38 §§1.11.5,
  1.17`, `62 §§1, 4`: read/change effect rows and authority, host error
  mapping, numeric clipping and sign discrimination, and per-thread child
  inheritance and non-retroactivity.
- `surface/ffi-io/seed-nonblocking-socket.md` — PX12 Inc A `38 §1.13.4`:
  receive, accept and datagram outcomes; stream and datagram send backpressure;
  stream EOF and datagram bounds for zero windows; blocking-socket behavior;
  and the exported accept-lifetime plan.
- `surface/ffi-io/seed-filesystem-metadata.md` — RT-FS-METADATA
  `38 §1.12`: both metadata APIs report `FileKind.KFifo` for a FIFO with no
  reader or writer, under a finite observation bound; the owner, block and
  device-number fields of each kind; and the kinds in a directory batch.
- `surface/ffi-io/seed-filesystem-unreadable-link.md` —
  RT-FS-LINK-READ-REFUSAL-LOST `38 §1.12`: `PermissionDenied` for unreadable
  symlink text under either policy, with final-link metadata behavior retained.
- `surface/ffi-io/seed-filesystem-link-inspection-errors.md` —
  SPEC-LINK-READ-ERROR `38 §1.12`:
  injected `EIO` during component inspection and `ENOENT` from an identified
  link-text read preserve their exact `FileError` causes under both policies;
  the latter is distinguished from ordinary missing-entry lookup by the
  fixture's failure-site witness, with direct `read_link` errors distinguished
  from intermediate inspection.
- `surface/ffi-io/seed-filesystem-link-text.md` — RT-FS-TEXT-OF-A-LINK
  `38 §1.12`: raw, complete and fresh link text; intermediate and final
  component behavior under both policies; the `FS` effect row; and the
  metadata-right boundary at dispatch.
- `surface/ffi-io/seed-filesystem-link-creation.md` — RT-FS-MAKE-A-LINK
  `38 §1.12`: raw symbolic-link text and scope, hard-link alias behavior,
  no-replacement and path-suffix errors, exact create rights, and the two
  HostOp identities.
- `surface/ffi-io/seed-filesystem-private-entry.md` — RT-FS-CREATE-PRIVATE-ENTRY
  `38 §1.3.1`/`§1.12`, `62 §1`: private file and directory modes at creation,
  `AlreadyExists` for occupied and dangling entries, unchanged normal-create
  controls, and authority/effect parity.
- `surface/ffi-io/seed-filesystem-set-times.md` — RT-FS-SET-TIMES
  `38 §1.12`: independent access and modification times, no-op and host-clock
  behavior, final-link versus entry semantics, roots and path refusals,
  signed-time bounds, authority and effect gates, Linux timestamp policy, and
  the `FsSetTimes` host-operation contract.
- `surface/ffi-io/seed-filesystem-change-owner.md` — RT-FS-CHANGE-OWNER
  `38 §1.12` and `62 §4.2`: the dedicated authority right, numeric range and
  precedence, Linux host authorization and error mapping, the both-`None`
  host call and set-id/ctime effects, final-link/root/suffix behavior, and the
  `FsChangeOwner` contract.
- `surface/ffi-io/seed-filesystem-root-mode.md` — RT-FS-CHANGE-MODE-OF-THE-ROOT
  `38 §1.12`: changing the held root's mode through `.`, permission denial for
  name lookups while search is removed, and undoing the lock with cleanup-safe
  mode restoration.
- `surface/ffi-io/seed-filesystem-absolute-paths.md` — RT-FS-ABSOLUTE-PATHS
  `38 §1.12.1`: root spellings `/`, `//`, and `/.`; whole-system absolute,
  start-relative, `..`, and all path-operation families; smaller-root and
  omitted-root escape controls; links, rename-stable start folder, search
  permission, proc-link access to unlinked files, pipe positioned-I/O errors,
  unavailable start handle, and directory-bracket confinement.
- `surface/ffi-io/seed-console-read-size.md` — RT-CONSOLE-READ-SIZE-LIMIT
  `38 §1.12`: a negative console read size is `InvalidInput` without reading,
  and a size above 65536 is a read of at most 65536 octets, however large.
- `surface/ffi-io/seed-standard-stream-metadata.md` —
  RT-CONSOLE-STANDARD-INPUT-METADATA `38 §1.18`: one new host operation and
  private `FSOp` constructor, the `[Console, FS]` row, close-on-exec duplicate,
  stream rights (including `writeAt`, `setLength`, and `sync` refusal and the
  directory-handle type boundary), metadata and positioned-read behavior,
  Linux stdin results, closed-stream startup and later-file isolation,
  replacement and duplication failure, and the second `FsHandle` export origin.
  The wrapper and package names are imported from their homes; selectors use
  the scoped `ConsoleStream` constructors.
- `surface/ffi-io/seed-mapping.md` — ABI-S6 `38 §1.9`: opaque bounded mapping
  views and private file-backed writes, including a held-stdin case that needs
  only the stream's read right and leaves the backing file unchanged.
- `surface/ffi-io/seed-console-write.md` — RT-CONSOLE-WRITE-LOST-UNFINISHED-LINE
  `36 §2.1`: stdout and stderr accept every byte before `Ok`; after `Err`, no
  later operation delivers an unwritten suffix; closed or non-writable output
  streams retain the `Ok` exception.
- `surface/classes/seed-classes.md` — Lc typeclasses/constraints (classes-as-
  subobjects, `33 §5` + `39 §6`, ADR 0008): a `class` → a Σ+η **record**, an
  `instance` → a **record value** with real law proofs, and `where C A` → an
  implicit instance argument discharged by **search**. Eight discriminating ACs:
  coherence (same `(class, head-type)` → same canonical), the orphan / overlap /
  ambiguity pairs (never a silent pick), **the sort *is* the discriminant**
  (property Ω vs structure `Type` — the both-keyed `sort_sigma`; forcing
  structure→Ω is the Σ-sort trap), named-instance explicit escape, **SCT-bounded
  termination** on the reified dictionary group (the real
  `declare_recursive_group` + `sct_check` + reification faithfulness), `derive`
  as an untrusted kernel-re-checked candidate, and a lawful instance's law proof
  cited by the prover. A **kernel-backed vs elaborator-convention** split:
  AC4/6/7/8 bottom out in landed producers; the coherence convention (AC1/2/3/5)
  is netted solely by conformance.
- `surface/classes/seed-class-field-purity.md` — SURF-2 class-field purity:
  optional `[const|fn|proc]` markers on class fields, erased-before-kernel
  metadata parsed and stored on the class, and instance checking through the
  SURF-1 purity checker. Unmarked fields remain unclassified for marker checks;
  declared type rows still release on named reads, and positional class reads
  release all field rows. It covers nested tuple and named record patterns,
  refinement-coercion reads, and per-field instance-row checks: the head row
  does not cover an instance field, and one field's row does not spread to a
  pure sibling. The marker stays outside the AC4 Type/Omega sort discriminant;
  `proc traverse` remains pinned for CAT-2 D3 with zero kernel, Cargo.lock,
  and trusted-base delta.
- `surface/declarations/seed-named-proof-claims.md` — `prop` families,
  `theorem` declarations, attached `proof` canonicalization, explicit bare/grouped/
  canonical selector identity, and the bare-name-rejects/selector-resolves pair.
- `surface/declarations/seed-inline-attached-proof-selection.md` — inline-child
  selection by checked subject identity, child and provider proof sources, and
  the enclosing-proof position boundary.
- `surface/declarations/seed-def-refinement.md` — SURF-def-refinement: the
  `type` → `def` declaration-keyword rename (refinement + alias RHS forms),
  the discriminating negative (`type` no longer parses as a declaration),
  `type` reserved as a free identifier too, and the should-have value-position
  steering diagnostic.
- `surface/declarations/seed-declaration-collisions.md` — N1 fail-closed
  top-level declaration collisions (ADR 0014 MRES-5/7/8): an ordinary duplicate
  and a class/constructor same-name collision hard-reject through one specific
  diagnostic, paired with the live arity-gated `Eq`/`J` sugar coexistence
  control. The reject arms are explicitly red until N1 Lane B.
- `surface/declarations/seed-namespace-export.md` — ADR 0014 MRES-6 #39 and
  ADR 0016 N5 namespace/re-export oracle: latent import×import and
  import×prelude clashes, the same-identity carve-out, facade and renamed
  re-export `GlobalId` preservation, facade-vs-body scope, a structured
  re-export-site collision, MRES-4d instance carry, and abstract-constructor
  hiding. The Language namespace/export follow-on executes the producer arms.
- `surface/declarations/seed-axiom-named-postulates.md` — additive `axiom N : T`
  mechanical sugar for `theorem N : T = Axiom`, with readable derived
  provenance, plus the repeated-`Axiom` discriminator: one semantic owner label
  shared by distinct `GlobalId` identities.
- `surface/formatting/seed-canonical-format.md` — WP S canonical formatter
  acceptance oracle (`31 §1`): the eight semantic gates (byte idempotence,
  parse and elaboration preservation, whole-catalog posture, literate prose
  identity, trivia/literal preservation, deterministic 88-column width, and
  token-role ambiguity), with controlled pairs for arrows, `:`/`::`, dot
  roles, `l`/level, keyword `in`/glyph-only `Member` name, every protected
  literal form, and all four literate fence roles. Formatter-output cases are
  red until B3–C; the narrow
  unparseable `ignore`/`reject` exemption remains token-aware.
- `surface/elaboration/seed-multi-binding-let.md` — LET-4 sequential local
  binding groups: separator/match-boundary parses, left-to-right dependent
  scope with specific self/later/duplicate negatives, grouped-versus-nested
  core and effect-tree identity, independently S6-derived exact formatter
  bytes in both orientations, and a separate human AC-READER gate. Grouped
  inputs are red until the LET-4 surface lands; formatter bytes additionally
  require its formatter arm.
- `surface/elaboration/seed-expression-sigma.md` — expression-position Σ
  (`32 §2–3`, `33 §3.1–3.3`, `13 §4`): lowercase `and` exported as `And` and
  explicitly imported by a consumer; conversion in both directions against
  type-position Σ, plus the relevant-first `Type`-versus-Ω sort discriminator.
- `surface/taxonomy/minimality.md` — ES1's two-arm surface minimality
  contract: every primitive-signature identity and internal-provision identity
  is derived into the exact 64-name floor, including the account reply types,
  with its parent-derived constructor closure and separate Pair companions.
  This is a target, not a new execution report.
- `surface/modules/seed-modules.md` — ES3 minimal modules/imports (`33 §3-4`,
  the bounded L4 slice): `module`/`import`/`pub`/abstract-export **elaborate
  away** to the kernel's single flat append-only `Σ` (`11 §4`) — **zero new
  kernel feature, zero `trusted_base()` delta** (the ES1 minimality invariant
  applied to modules; a module program and its fully-qualified equivalent
  produce **identical** `Σ`/`trusted_base()`). Abstract export **IS** the
  existing opaque constant (byte-identical kernel rep; a client `match` on a
  hidden constructor is a **surface** name error). Visibility is
  **private-by-default + `pub`** (settled), resolution is **surface-only** — the
  private-name-access and N3 module-level local/import or prelude clashes are
  surface diagnostics that **never reach the kernel**. N3 pins explicit
  resolution by positive de-selection or per-name rename, keeps narrower
  lexical binder shadowing innermost-wins, and rejects `hiding` at parse time.
  N2's landed in-repo cross-file loader golden resolves another leaf through
  the plural root API with exactly one root, while adding only a back-edge
  flips the same fixture to the specific `ImportCycle` diagnostic naming
  `A → B → A`. The module/import contract-completion fold adds controlled
  suffix/`pub` eligibility, fresh dependency-closed scopes, closed-floor versus
  arbitrary-global resolution, root/source refusal, lazy poisoned-sibling, and
  catalog-front-end reachability cases without duplicating the existing
  identity/cycle/flat-`Σ` homes. N4 adds source-world anonymous
  `program`/`package` boundaries,
  explicit `admits`, the direct-use-versus-transitive-coherence discriminator,
  self-admission, defining-package provenance, intra-package overlap, and
  MRES-4f's source `ImportCycle` construction. A both-package collision oracle
  is explicitly red until compiled manifests meet at the package-manager
  boundary. I-4 §C adds the program-header capability manifest: the
  `capabilities` parser and runner carry the declared per-family authority, a
  source program using `FS`
  without that clause reaches the named `MissingCapability` static reject, and
  admits-only / capability-only controls keep instance dispatch and authority
  minting orthogonal. Each assertion names its parser, N4, or
  I-4 §B reachability gate; re-export-carried instance surfaces and multi-root
  precedence remain out.
- `surface/modules/seed-saved-modules.md` — `33 §3.2.2`: `ken check`,
  `ken run`, and `ken native-build` preserve source-equivalent answers,
  reports, run effects, and output files. A `--library` build and a
  native-build importing a library cover source-only library builds and
  shared declarations reached from an export type; changed-source,
  cache-setting, and unusable-folder boundaries are covered. Cache format,
  hits, and eviction are not pinned.
- `surface/modules/seed-pair-strict-boundary.md` — the compiler-origin floor
  boundary for named `Pair`: a build-gated four-name Strict accept matrix on the
  existing ids, the exact 64-name floor-identity roster (8 signature and 56
  internal-provision identities, not all types), including the two account
  reply families, and a separate three-companion
  inventory, collision and same-shape/distinct-id controls, transparent-Sigma
  β/η, representation-derived nested positivity, and fresh post-realization
  Strict closure. It preserves class-owned `Ord Nat` and Pair-instance
  placement plus attached-proof obligations while excluding core `Term::Pair`,
  runtime `EvalVal::Pair`, and local declarations that merely use the spelling.
- `surface/modules/seed-strict-package-homes.md` — exact checked package-home
  identity and import pairs, including the five account lookup operations and
  the two timestamp setter homes; the scoped fourteen-case `FileOperation`
  family; and operation-idempotence classifications. Its census distinguishes
  the 96-row Increment 3a baseline from later filesystem and package-home
  additions.
- `runtime/seed-runtime.md` and `runtime/values/README.md` — closure-free
  canonical bytes + extensional equality with private storage;
  ordinary-closure opacity, aggregate `DecEq` absence, and transitive
  publication refusal; `Int` past 2⁵³ exact; `unknown` propagation.
- `runtime/capacity/seed-capacity.md` — X2 resource behavior (`44`):
  profile-declared accounting, **typed** non-stack limit refusal and fatal
  control-stack signal termination, semantics-invisible reclamation,
  logical-space isolation + escape survival, no stale alias/false merge, and no
  semantic lattice dependency.
- `runtime/backend/seed-backend.md` — X3a native backend **differential
  equivalence** (`45`): the interpreter is the oracle (`42 §5`). Compare
  closure-free ground observations, using selected applications and
  projections for callable results, never closure identity. Compare covered
  runtime faults and their preceding effects as well (`42 §2`); capacity
  limits remain profile-specific (`44 §2`). The entry also covers the
  **observable/unobservable** discriminating pair (an observation divergence
  **rejects** / an unobservable-internal strategy difference **admits**, `42 §2`
  layers-may-differ), the **not-in-TCB** posture (a codegen bug is a wrong
  observation, **never a false `proved`** — the trust chain kernel `Q` /
  interpreter-oracle `tested` / backend `tested`, **not** kernel-backed),
  determinism-carries, the `44` capacity cross-ref, and `47 §1`/`46 §4`
  function-field erasure with unread, read-once, and faulting-fill controls.
  A design/discipline corpus: the interpreter half is landed
  (`crates/ken-interp`), the backend half
  is `(oracle)`/X3-build-deferred; target-agnostic (`OQ-backend-target` stays
  operator-open).
- `runtime/seed-checked-core-literal-values.md` — Chapter 46 literal payload
  values in `core_semantic_hash`, module and native-name propagation, term
  controls, and earlier-v0 inspection.
- `runtime/seed-native-library-contract.md` — Chapter 49's companion v8:
  separate-object import, pinned refusals, trust lanes, fixity, and effect-row
  and charged-position declaration-table checks.
- `runtime/seed-native-library-data-values.md` — Chapter 49's companion v8:
  data-value and erasure cases, second-table Float, function-field and
  applied-pair exports, stable constructor identity, canonical inputs, and
  refusal of companion versions 0 through 7.
- `runtime/seed-native-library-generic-and-higher-order-exports.md` — Chapter
  49's consumer-compiled generic/higher-order exports, second-table ordering,
  name reach, the `big` source refusal, `Quiet` producer-row walk, producer
  refusals, and trust-report distinction.
- `runtime/seed-native-library-records-and-type-names.md` — Chapter 46's
  checked field-name metadata and Chapter 49's declared-type name reach,
  private-record projection, public class type names and class-entry metadata
  separate from record fields, effect-row type inclusion, v8 released rows,
  field-table validation, and field-bound native names.
- `runtime/seed-native-library-classes-and-instances.md` — Chapter 49's v8
  class and instance encodings, class-name reach, class-signature exports,
  effect-walk controls, identity and assumption checks; only automatic
  instance rows are gated by `LANG-NATIVE-LIBRARY-INSTANCES`.
- `runtime/seed-native-library-shared-catalog-types.md` — Chapter 49's
  catalog file-module identity sharing, refusal and load-order boundaries,
  prelude pass-through, and module constructor-number rule.
- `runtime/seed-native-library-requires-and-types-alone.md` — Chapter 49
  premise-count checking and source-equivalent obligations; standalone type
  exports; six source-equivalence groups, eight changed-companion cases, and
  three mutation obligations. Group 6 uses the 47 public function, procedure,
  constant, and theorem declarations of `Capability.System.IO`, including
  `write_all_count_fits`; it excludes the module-level export list.
- `runtime/seed-native-library-uses-another-library.md` — Chapters 46 §1.3
  and 49 library-on-library linkage: nine source-equivalence rows, single
  definition with adapter control, dependency pins and pre-link refusals,
  trust reporting, the archive-symbol unit row, and five mutations.
- `runtime/evaluation/seed-j-endpoint-comparison.md` — `J` with stuck
  primitive and match endpoints: matching and differing operands, branches,
  and captures under a dependent motive, plus a regular-motive control
  (`42 §3.2`).
- `runtime/evaluation/seed-strict-faults.md` — unread/read strict
  zero-divisor faults, strict `bool_and`/`bool_or` argument faults, and the
  fault-before-effect observation (`42 §2`).
- `stdlib/mirror-verification/seed-mirror-verification.md` — APP-TREE-VERIFY
  checksum folding, exact manifest-line prefixes and separator parsing, and
  strict display-path escape behavior. The seed does not assert the
  undelivered path round-trip law.
- `stdlib/binary/seed-int-binary-conversion.md` — §90's `Int`/`BinNat`
  conversions: fitting-width round-trip vectors, low-bit and width-boundary
  behavior, negative and zero-width inputs, and direct `bin_to_int` values.
- `stdlib/text/seed-shell-escape-quoting.md` — §87's diagnostic, `%q`, and
  always-quoted name behavior, including bare-versus-quoted, double/single
  quote modes, agreement, and NUL.
- `stdlib/host-model/seed-host-model.md` — Chapter 99's pure model and
  request/reply agreement contract: universal witness, mismatch controls,
  sticky `AskOther`, visible openings that can change a file, bracket and
  wrapper laws, `repeat_turns`, and `cat` observations. Contract
  expectations only; no Linux agreement claim.
- `stdlib/classes/seed-lawful-classes.md` — ES4 lawful structure classes
  (`Eq`/`DecEq`/`Ord`, `50-stdlib/51`): the **laws-PROVED** discipline — an
  instance's law fields are **real kernel proofs**, so "lawful ≡
  zero-`trusted_base()`-delta" (AC3, the law-side of ES1's zero-delta): a
  **law-less** dictionary (postulated/holed/stubbed law fields) is **rejected as
  unlawful** (non-empty delta / re-check fail) while the real instance accepts —
  the discriminating flip, grep the law fields for `declare_postulate`/holes;
  the `Ord` **totality** law is `Ω`-clean as the Bool-equation
  `IsTrue (leq x y || leq y x)` (no truncation); and `where Ord a` supplies the
  **same** `sort` obligation as the explicit comparator (AC2,
  reflect-don't-extend). **Carrier axis (`§6`):** "lawful ≡ zero-delta" holds on
  an **inductive** carrier; a **primitive** carrier is audited-delta (its
  ∀-laws unprovable — no eliminator — so a *declared* delta, not zero) —
  `primitive-carrier-declared-audited-delta`. The zero-delta real-proofs path is
  realizable now for the **live-`Eq`-conclusion** laws (`refl`/`trans`/`total`,
  `Eq`'s `refl`) via **K4** (`3be0e30`); the **concrete-equality-conclusion**
  laws (`antisym`/`sound`/`complete` → `Top`/`Bottom`) needed the **K5 + K7**
  kernel capability (K5's `tt`/`absurd` terms `1c84a30`; K7's `eq_at_inductive`
  operand-`whnf` fix `4ae2baf`, `16 §8.1`) — both now landed, so they are **real
  zero-delta proofs on main** (ES4-lawproofs-remainder `9a82745`: `Ord Bool`'s
  `antisym`, `DecEq Bool`'s `sound`/`complete`, no `Axiom` remaining); `Eq`'s
  `sym`/`trans` are likewise **real zero-delta** via **case-split** (not K6 —
  each branch computes concretely, so the `conv_struct` `Eq`-congruence is never
  exercised; K6 stays a sound-but-customerless forward gap). The first real
  instances (`Ord Bool` `refl`/`trans`/`total`, `Eq Bool` `refl`) are on main
  (**ES4-lawproofs**, `72e38a5`, Team Language); `Ord Bool`, `Eq Bool`, and
  `DecEq Bool` are now **complete** zero-delta lawful instances (`9a82745` + the
  `Eq Bool` `sym`/`trans` WP). The `absurd`
  subterm is traversed by the
  `trusted_base_delta` cone walk
  (`absurd-subterm-postulate-counted-in-delta`, the elaborator-accounting
  sibling of the K5 seed's SCT launder net). Static face; declared-vs-hidden
  honesty enforceable throughout.
- `stdlib/map/seed-map.md` — Map-container proved `Map k v` over `Ord k`
  (`50-stdlib/52`, VAL2 #8 / OQ-A): a **proved, pure, `Ord k`-keyed**
  associative map shipped as **package Ken out of `trusted_base()`** — a bare
  unbalanced BST (`data Tree k v = Leaf | Node …`) whose operations use pure
  `const`/`fn` definitions and whose every correctness law is a **real kernel
  proof, not a postulate**; it **retires** the opaque `Map`/`Set` primitive
  (net-negative TCB). AC1 (inductive-not-primitive + `trusted_base()` shrinks), AC2
  (real-interpreter `insert`/`lookup` round-trips, ordered `toList`, the
  `letter-frequency` shape — value-flips, `Char`/`Bool` keys), AC3
  (**proved-not-stubbed** via the real `trusted_base_delta` cone walk — a
  stubbed `Axiom` map-proof grows the delta and is rejected **for the right
  reason**, exercised not textual; the load- bearing net, with the X1
  not-a-value-flip flag), the `§2.1` canonical-carrier `antisym → Equal`
  localization pair (`Int`/`Char`/`Bool` sound vs `Decimal` `Bottom`), and the
  named `§7` deferrals (`delete`, balance, the proof-relevant permutation law).
  **Red-until-built** — the build's acceptance target; companion supersession
  reconcile in `surface/collections/seed-collections.md`.
- `stdlib/collections/seed-ordered-table.md` — `Data.Collections.OrderedTable`
  `update` feeds `Some` for a present key and `None` for an absent key; both
  paths instantiate `updated_is_inserted` and pin ordered `to_list` results.
- `stdlib/time-and-events/seed-trace-merge-singletons-sort.md` — AC-2's
  equal-time, different-payload singleton tie: first-event-first values and
  both public equations accept; the fresh-prefix swapped insertion equation
  is refused at the kernel as `KernelRejected(TypeMismatch)`.
- `stdlib/time-and-events/seed-trace-merge-ordered-sort.md` — §22's
  ordered-trace merge equals the sorted append; a plain-append conclusion
  refuses at the closing `Refl`.
- `stdlib/time-and-events/seed-trace-merge-all-ordered-sort.md` — §23's
  ordered-batch merge equals the sorted concatenation; a plain-concatenation
  conclusion and a premise-free claim are refused at `Refl`.
- `security/ifc/seed-ifc.md` — Sec1 information-flow-by-typing (the
  implicit-flow discriminator, label joins, capability-gated declassify, the
  relational by-proof mode).
- `security/ct/seed-ct.md` — Sec1ct `@ct` constant-time discipline (the taint-
  axis orientation pair, the sealed `LeakSink` set, declassify ends the span,
  the CT-in-parameter `Q` promise).
- `security/capabilities/seed-capabilities.md` — Sec2 authority discipline
  (`62`): no ambient authority (a no-cap/no-row `fn` is inert), least by
  default, **monotone-downward attenuation** (the order-dual non-degenerate pair
  — weaker-accepts/stronger-rejects — over a trusted-Rust + conformance-netted
  refinement bound; plus the enumerated absence of any amplifying operation),
  transitive revocation plus the **RED-UNTIL-ABI-REVOKE** bounded OS-operation
  contract (selective lineage, two exact `Revoked` projections, admission, and
  settlement; mechanism/general spaces remain open), statically-known audit
  points + declassify-in-delta, authority+flow composition, and I-5's
  **RED-UNTIL-I-5** least-privilege FS roots: named
  pre-syscall denials, paired scope/right/symlink discriminators, product-meet
  narrowing, byte-path-bypass absence, and the inode-pinned structural TOCTOU
  oracle.
- `security/trust-model/seed-trust-model.md` — Sec4 trust model & TCB (`64`):
  the **enumerable TCB** (empty ⟺ verified — the no-phantom `[landed producer]`
  `trusted_base()` pair, plus the completeness omission-net `[by construction]`:
  a real `foreign`/hole surfaces via the `declare_postulate`→`Opaque`
  choke-point, a checked def never does, and the named retired Bool primitive
  IDs are absent from `trusted_base()`), **authorship-independence** (the
  de-Bruijn security reading `[structural]` — a false-proposition cert is
  rejected regardless of any author framing; `check` exposes no provenance
  channel), the **trusting-trust invariant** (`ken-kernel`'s dependency closure
  carries no Ken-generated artifact — `[structural / architectural]`), and the
  **honest limits** normative + first-class (spec ≠ intent the headline
  residual risk). Trust levels tagged per case — no "kernel-backed" over-claim
  on the by-construction / structural faces.
- `security/policy/seed-policy.md` — Sec5 policy-as-code (`65`, ADR 0007):
  *authored by compliance, enforced by the compiler*. The **binding guarantee**
  (a policy-`Secret` value to a `Public`-cleared sink **fails to compile** via
  the real `l_sink`/`flows_to` — `SECRET⊑PUBLIC` false; + the `pc`-join implicit
  flow), **non-weakenability** as a property of the **landed** enforcement
  (`flows_to` doesn't consult authorship; the policy-`binding` mechanism is
  `[deferred: OQ-policy]`, oracle-tagged), declassification gated by the
  policy-granted capability (real `check_declassify` + a downgrade-direction
  guard), the **`@ct`** static face (the order-dual pair; runtime Ward face
  `[deferred]`), and governance riding the `63` supply-chain
  (`trusted_base_delta` payload). **Soundness anchor (AC4):** policy is
  *data + binding* — **no new kernel, no new metatheory** (empty delta),
  `[structural/by-construction]` and
  **trusted-by-typing → `P`/`tested`, never `Q`/"kernel-backed"** (the corpus is
  the net, not the kernel).
- `security/supply-chain/seed-discharge-attestation.md` — Sec6 discharge-
  attestation contract (`63 §5a`, `OQ-discharge-attestation` DECIDED, ward
  `f33276b`): the Ken-visible field set (all B1-emitted), the **one-way gate**
  over the outcome vocabulary (**no outcome — not even `discharged` — promotes a
  `T` to `proved`**; extends B1's
  `delegated-obligation-never-promoted-to-proved` over the four outcomes + the
  `Q@ct` channel — the trusted-by-typing → `P`/`tested` never `Q` shape), the
  **Ward-internal boundary** (a correctness
  judgment reading `policy`/`bound`/`evidence`/`ct.method`/`regression` is
  rejected), reject-missing-`ward.version` / accept-ignore-unknown, and
  `id`-stable-across-`export.hash`-change. Static face; the three-check
  deployment gate is the named Team-Verify build follow-on.
- `behavioral/export/seed-export.md` — B1 assumption-boundary export emitter
  (the `Q`/`P`/`Σ`/`T`/`G` status→field projection: the no-over-claim pair,
  alphabet reuse, the no-measure seal, the one-way gate, content-hash
  reproducibility).
- `behavioral/export/seed-saved-export-recheck.md` — AC-4 saved-export v0
  reader: each reader refusal class, including the independent digest boundary,
  plus an accepted export reporting a reachable ordinary assumption.
- `behavioral/temporal/seed-temporal.md` — B2 `Temporal Σ` datatype + export
  flow (`72`): temporal/behavioral logic as deeply-embedded LTL/μ **data** over
  the B1 `Σ` (admitted by K1; first-order fixpoint binding load-bearing);
  derived `◇`/`□`/`leadsto` are `until`/`not` syntax, not constructors; the
  surface→`delegated`→`T` export flow is **total, constant, one-way** (never
  `Q`/`P`); a buildable-now reason-*about* closedness metatheorem; and the
  **structural absence** of any kernel modality (reason *about*, never *with*).
- `behavioral/trace/seed-trace.md` — B3 trace/instrumentation contract
  (`73`): the runtime companion to the B1 export — the `Σ`-event schema at the
  effect boundary, correlation keys for multi-`space` traces, the runtime
  `Q`/`P` assertion points, and the monitor projected from `T`. Runtime event
  envelopes preserve every `Vis`; only transitively closure-free envelopes
  serialize/content-hash, with isolated op-argument/response/terminal-result
  refusal controls. An **untrusted one-way projection** of already-verified
  content + instrumentation: adds nothing to the trusted base, proves nothing
  new.
- `behavioral/resource-lifetime/seed-resource-lifetime.md` — the PX7 file-only
  `ResourceLifetimeObligation` and PX12 readiness-member extension: correlated
  `T` plans, Member-role plan sites, ordered `EffectEvent.resource_bindings`,
  the external Ward template, content-hash participation, and the unchanged
  ordinary-`Temporal` control.
- `behavioral/buffer-io/seed-buffer-io.md` — PX8-T's role-labelled
  multi-resource direct schema and positioned-buffer contract: canonical
  File/Buffer bindings, target-specialized per-kind plans, Ward-delegated /
  out-of-Ken monitor ownership, exact progress sums, four reaching `writeAll`
  branches, the reversed `ResourceKindMismatch` pair, deterministic
  `BufferLimitsV1`, one resource-export rebaseline, the unchanged no-acquire
  control, and PX8-SPAN-PROV's acquisition-binding oracles: SP-A freeze is
  complete on the interpreter; its only both-engine arm is ignored and fails
  during native object emission under [[RT-COMPMATCH-TREE-SCRUTINEE]] when
  forced. Write, precedence, and slot-reuse are complete on the interpreter
  but have no executing native arm; all four native cells remain
  `BLOCKED-ON-RT-COMPMATCH-TREE-SCRUTINEE`
  ([[RT-COMPMATCH-TREE-SCRUTINEE]]).
- `behavioral/file-io/seed-descriptor-operations.md` — DESCRIPTOR's
  black-box `setLength` and `sync` behavior: retained-prefix truncation,
  zero-filled extension, pre-dispatch refusals, host flush request/outcome,
  the non-claim about machine-failure durability, and the `FD_CLOEXEC`
  observation for each `ResourceOpenMode` handle and all held-standard-stream
  duplicates, separate from the PX10 child-descriptor control.
- `behavioral/agentic/seed-agentic.md` — B4 the agentic boundary (WS-B capstone,
  `74`): assuring an embedded agent's outputs **reduces to the existing seam**
  aimed at a maximally-nondeterministic component (agent = maximal `P`) — **no
  new mechanism**. The four assurances **partition** the four-way status: safety
  envelope→`proved`/`Q` (the propose/act capability split), metamorphic→
  `tested`/`P`, RV watchdog→`delegated`/`T`, output quality→`unknown` (never
  `proved` — safety, **never** quality). A **projection-fidelity** corpus:
  AC1/AC2/AC5 drive landed producers (the export projection, the real
  `Cap E`/no-ambient flip, the `trusted_base()` flip); AC3/AC4 pin the landed
  projection and carry their deferred discharge engines (the `[rel-deferred]`
  relational reducer, the `(oracle)`/B2 live monitor) as named triggers.
