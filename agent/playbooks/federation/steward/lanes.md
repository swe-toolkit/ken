# Live lane roster

Current state only; the operator owns lanes, order and objectives. Hard limit
80 lines. Link git and WP threads, never copy; no standalone currency commits.

## Live roster direction (operative rulings, retained verbatim)

- **2026-09-23, doc-only review:** "doc only merges may have reviewers. However, if it is a
  doc change that I directed you to make a review is not necessary."

## Catalog direction

- **2026-09-25, built-ins:** "it is a language design weakness to allow
  built-ins to be overriden. It makes for confusing code, allows obfuscation
  and is therefore a security risk. Anything in the prelude should be
  considered "built-in" and therefore a fixed part of the language surface."
  Then: "Because the built-in and prelude definitions can't be overriden,
  then -- out of kindness to the authors of ken code -- they should be the
  minimal set required." Then: "any convenience names that are not required
  by the prelude rules above (or the kernel built-ins) should be considered
  technical debt and moved to packages."
- **2026-09-13:** "The proofs are not done. A catalog package is not finished
  until its proofs are complete. Declaring that they are tested computation is
  less valuable than proven correct behavior."
- **2026-09-13:** "computational tests are not part of the package, so a reader
  cannot trust them as intrinsics, but must believe that the implementation of
  both the package and its tests was done correctly. This is inherently
  inferior and weakens the promise that ken strives to make."
- **2026-12-06, package completeness:** the package spec (Spec team) states
  the laws a package needs to be complete; once proved, it is complete. "in
  the interest of 'good enough' breadth, we should focus on adding more useful
  packages, rather than proving new laws on already completed packages."
- **2026-12-06, practical catalog:** systems redirect, then the briefing
  `docs/PRACTICAL-CATALOG-STEWARD-BRIEFING.md` (client pair, dependencies
  first; Foundation components, Ergo reuse and authoring findings). "The
  catalog should still be organized into layers, but each package should be
  driven by a concrete application as a tool, service, etc." JSON: "full
  floating point ... take the platform's text to float and float to text
  capabilities as axiomatic."

## Runtime and streamline direction

- **2026-09-21, how to read L1 difficulty:** clearing ignored tests "is
  fundamentally about closing gaps left during initial implementation. Because
  these were left it is expected that at least some of the underlying issues
  are difficult ... and this difficulty could be indicative of fundamental
  weakness in the implementation and lead to restructuring." Restructuring is
  admissible; difficulty is the signal. Size it as a node.
- **2026-12-07, no census:** "yes, drop the census. This is not worth the
  effort. Rely on CI. stopping them now stops the waste. stop them now and
  don't do this again."

## Authorized roster

**L1 Runtime, L1b Language (+ Verify), L3 Foundation, L3b Ergo.** **2026-12-05,
L3b:** "Once the CI changes have landed, let's open a second lane for catalog
work." **2026-11-22, L1b:** "Approved. Use the language ring." **2026-11-27,
L1b:** "Use L1b to handle any and all nodes in the linux ABI campaign nodes that
can run alongside L1." **2026-09-27, CI:** "keep the 20-job cap; fit CI under
it." **2026-10-22:** bracket chain "keep separate" (land link by link).
**2026-11-15, CI:** "sounds good. you have permission to change ci.yml as above,
or to delegate as you deem fit". **2026-12-18, L3b:** "Interleave the effort on
coreutils by cycling across these 4 categories": breadth from text, filesystem,
process, then one landed tool for depth; "simultaneously a practical program, a
demo, and a search for weakenesses in the language or compiler." Then: "the
examples should be in the same literate .ken.md style as the catalog."

## Current state

| Lane | Ring | Objective | Active WP | Next WP | Blocker / next action |
|---|---|---|---|---|---|
| L1 | runtime | Linux ABI program to its §6 exit (`docs/program/10-linux-abi-completion.md` §6: four exit programs run native) | CAPACITY `51a1f5b33` routed (`evt_66xpcf9e6qv04`, whole WP, 44 paths); `RT-NATIVE-BRACKET-SETTLEMENT-WORKER-ROUTE` early-released on `51a1f5b33` (`evt_2mcv9af0g84qb`), edit ruled (direction T, 3-file diff, Architect `evt_730zj5tw27tme`, `thr_4vzj1t7dy9ws1`): four rows move to the checked-IH frontier | `RT-NATIVE-BRACKET-CHECKED-IH-CAPTURE-SOURCE-OCCURRENCE` (ready; aggregates.rs:5448), `RT-NATIVE-BRACKET-DEAD-CLOSURE-ARGUMENT-COPY` (ready; line_service/supervisor :478), `RT-NATIVE-GRAFTED-SPINE-SEED-RELATIVE-REACHABILITY` (ready; Architect `evt_42pp63ymp7m5x`); `RT-FS-FINAL-DOT-ENTRY-OPERATION` kicked (`evt_awe77jvr01sm`, base `2ab4f5939`; disjoint from CAPACITY) | CAPACITY CI red (6 planner-invariant tests); step 7f recut placed (C fix plus occurrence-stamped owner, Architect `evt_1tdcf6mqp0cw1`); C green (4 recursor_fusion rows); D0 adjudicated (`evt_3vt29wag8pf85`): runtime ring builds B with B1 (five seats read `child_static_origin`) and B2 (fail-closed cross-owner refusal); value-plane readers ruled (`evt_4xa9a8yspgrjg`, §1a 19): owner check removed there, owner argument required elsewhere. WORKER-ROUTE rebases and routes after the landing. FIXED-WIDTH rides on CAPACITY |
| L1b | language | Linux ABI nodes that run alongside L1 (operator 2026-11-22, 2026-11-27); elaborator gaps that block L3 | `LANG-KENFMT-SAME-HEAD-SPINE-LAYOUT` `8bff17d42` at exact-tip QA (`evt_50zg7bcpg0yna`; ruling `evt_7hpr6v6x77t62`, AC-6). KERNEL-UINT8 `309c2e653` CI red; Architect `evt_6wek0r8bkk0yt`: child `RT-PARITY-FIXTURE-RUNTIME-SOURCED-OPERAND` lands first, then unchanged rebase + delta review; OR-PATTERN-REMAP and HOST landed; `LANG-ELAB-KERNEL-BACKED-NESTING-DEPTH` held on the kernel-walk addendum (`evt_7cfm3vw7334yb`) | `LANG-ELAB-NESTED-PATTERN-ARITY-PANIC` (released `evt_6pvkhj3y6kszc`; resumes after KENFMT routes, `evt_7yqy512pwra9a`), `LANG-RESOLVE-OR-PATTERN-WILDCARD-BINDING-GROWTH` (ready, S; Adversary `evt_5881m3755b2ta`), `LANG-CONVOY-NESTED-INDEX-BINDER-PREMISE`, `LANG-MODULE-TEMPORAL-NESTING-DEPTH`, `LANG-DATAGRAM-HOST-COMPUTATION-ARGUMENT`, `LANG-KENFMT-NESTED-MATCH-SCRUTINEE` | Sequential ring: release the next WP only after the active one routes. KENFMT landing releases SHA256 AC-1 re-route; 8 `library/SOURCE-ATTESTATIONS` pins drift from its reformat (not CI-gated; Librarian when reseated) |
| L1b | verify | Native-build exit prerequisites on the Verify ring; CI capacity (operator 2026-12-13) | `CI-DURATION-BASIS-REFRESH` landed `b9e276154`, AC-3 pending on the CONVOY re-run; `RT-NATIVE-READ-RANGE-SPENT-CONTINUATION-ARGUMENT` Step 1 `986cf0de6` held on the READ-RANGE landing (`thr_3561zabp33np0`) | After SPENT-CONT (Architect `evt_qh3d29tfj0ce`): `RT-NATIVE-READ-RANGE-BOUNDARY-CARRIER-PRIMITIVE-OPERAND` (M, T2), then `RT-NATIVE-CLOSURE-ARGUMENT-STATIC-RUN-ASSEMBLY` (L); `RT-NATIVE-TREE-MIRROR-K-CAPTURE-STATIC-SOURCE` (L) | READ-RANGE `96e50b4cd` routed (`evt_7b8d7mf6jn88j`); SPENT-CONT rebases and routes after its landing |
| L3 | foundation | Components in dependency order for the driving apps (`docs/program/06-catalog-campaign.md` practical program); verified coreutils (operator 2026-12-11) | `CAT-SYSTEM-IO-READ-RANGE-FAILED-STATE` `18306cbf6` Architect-approved (`evt_6wn045wkxx2yw`), at QA; rebases onto FOLD/SUM/JOIN/NL (published next, `evt_5pjqx29z5je6r`), then routes; `CAT-DATA-TEXT-UNEXPAND` `383cb1947` parked until EXPAND `a5ee4e773` lands | Next foundation component per the practical program | UNEXPAND rebase preempts on the EXPAND landing |
| L3b | ergo | Practical client pair workloads: verified coreutils (operator 2026-12-11) with reuse and authoring findings | `APP-COREUTILS-CAT` `093d0b6a5` stopped on READ-RANGE-FAILED-STATE (resumes on its landing); FACTOR `51f0cb832` routed; `APP-COREUTILS-TSORT` AC-1 waits for RT-INTERP `d499019f6` and `CAT-VECTOR-FIN-DECEQ` | Cycle 1 (2026-12-18): `APP-COREUTILS-SEQ` (released), then `-LS`, `-ENV`, `-CAT-DROP-IN` (after CAT). Cycle 2 framed when cycle 1 drains. New tools are literate `.ken.md`; a landed `.ken` tool converts in its depth turn. Queued already: BASE64 `872ec416d` (B64 landing, AC-4), EXPAND (EXPAND landing), BASE32 (BASE64 tool landing) | SUM `0fe97a128`, JOIN, NL, B64 and FOLD `7551b4cff` queued with the lieutenant |
| Spec | spec enclave | Serves L3 and L3b package contracts | `SPEC-DATA-BINARY-SHA256` AC-1 `2f742a6ca` route withdrawn on the formatter width row (`evt_4d7nym8mfzz8q`); package unchanged, waits for `LANG-KENFMT-SAME-HEAD-SPINE-LAYOUT` (Architect `evt_1vd6mv7k4ct07`) | SHA256 AC-2 seed `4b46fd048` (CV; after the AC-1 landing); KERNEL-UINT8 spec child landed `79ffc31c0`, its build child is L1b's; one-seed fix `SPEC-SEED-NUMBERS-INT-EQ-PROVED` (`thr_6vwv03z2700pb`, CV only) | Re-route AC-1 at a new SHA (reformatted only, fresh CV + Decision) after the kenfmt landing; AC-2 seed follows |

Seats down by operator direction (2026-12-06): kernel ring, doc ring,
librarian. Research is required (2026-12-08). Build slots: 2 at `-j4`.
