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
| L1 | runtime | Linux ABI program to its §6 exit (`docs/program/10-linux-abi-completion.md` §6: four exit programs run native) | CAPACITY B respin `c6117f8f8` (PR #6225) held: CI shard 5 timed out in three `px10_plan_census_tests` rows; runtime-implementer comparing the rows at the candidate vs main `3e761f8ee` (`thr_3y5c5tqjdkn89`, `evt_1vvtg18ez5xfa`) | `RT-NATIVE-BRACKET-SETTLEMENT-WORKER-ROUTE` (early-released `evt_2mcv9af0g84qb`; rebases and routes after CAPACITY lands), then `RT-FS-AUTHORITY-ROOT-OPEN` (kicked `evt_42f479msx6jfr`); ready: `RT-NATIVE-BRACKET-CHECKED-IH-CAPTURE-SOURCE-OCCURRENCE`, `RT-NATIVE-BRACKET-DEAD-CLOSURE-ARGUMENT-COPY`, `RT-NATIVE-GRAFTED-SPINE-SEED-RELATIVE-REACHABILITY` | Hang only at the candidate: respin (new SHA, QA, Architect delta, Decision). Normal on both: flake re-trigger. Words-peak carry folds into the next capacity-profile WP (`evt_37sz3myjyv9sy`) |
| L1b | language | Linux ABI nodes that run alongside L1 (operator 2026-11-22, 2026-11-27); elaborator gaps that block L3 | KERNEL-UINT8 positive-control delta `d6d0436c4` at language-qa (`thr_6c3jktrqg2mbt`), then Architect delta, Decision, route (TSV serial). BOUND-ARMS landed `1964bdd14` | `LANG-KENFMT-SPINE-SUB-RUN-EXTENT` (ready, M, T2; Architect `evt_501y993srfwbr`), then `LANG-ELAB-NESTED-PATTERN-ARITY-PANIC` resumes (parked `3e0832f01`), then `LANG-RESOLVE-OR-PATTERN-WILDCARD-BINDING-GROWTH`, `LANG-CONVOY-NESTED-INDEX-BINDER-PREMISE`, `LANG-MODULE-TEMPORAL-NESTING-DEPTH`, `LANG-DATAGRAM-HOST-COMPUTATION-ARGUMENT`, `LANG-KENFMT-NESTED-MATCH-SCRUTINEE`; `LANG-ELAB-KERNEL-BACKED-NESTING-DEPTH` held (`evt_7cfm3vw7334yb`) | Sequential ring: release the next WP only after the active one routes. 8 `library/SOURCE-ATTESTATIONS` pins drift from its reformat (not CI-gated; Librarian when reseated) |
| L1b | verify | Native-build exit prerequisites on the Verify ring; CI capacity (operator 2026-12-13) | `CI-DURATION-BASIS-REFRESH` landed `b9e276154`, AC-3 pending on the CONVOY re-run; `RT-NATIVE-READ-RANGE-SPENT-CONTINUATION-ARGUMENT` Step 1 `986cf0de6` held on the READ-RANGE landing (`thr_3561zabp33np0`) | After SPENT-CONT (Architect `evt_qh3d29tfj0ce`): `RT-NATIVE-READ-RANGE-BOUNDARY-CARRIER-PRIMITIVE-OPERAND` (M, T2), then `RT-NATIVE-CLOSURE-ARGUMENT-STATIC-RUN-ASSEMBLY` (L); `RT-NATIVE-TREE-MIRROR-K-CAPTURE-STATIC-SOURCE` (L); `RT-NATIVE-INT-TO-UINT64-RAW-CARRIED-OPERAND` (M, T2; CAPACITY residual, Architect `evt_70nf15tvae8yt`) | READ-RANGE `96e50b4cd` routed (`evt_7b8d7mf6jn88j`); SPENT-CONT rebases and routes after its landing |
| L3 | foundation | Components in dependency order for the driving apps (`docs/program/06-catalog-campaign.md` practical program); verified coreutils (operator 2026-12-11) | `CAT-SYSTEM-IO-READ-RANGE-FAILED-STATE` `18306cbf6` Architect-approved (`evt_6wn045wkxx2yw`), at QA; rebases onto FOLD/SUM/JOIN/NL (published next, `evt_5pjqx29z5je6r`), then routes; `CAT-DATA-TEXT-UNEXPAND` `383cb1947` parked until EXPAND `db8ef141d` (routed, TSV serial) lands | Next foundation component per the practical program | UNEXPAND rebase preempts on the EXPAND landing |
| L3b | ergo | Practical client pair workloads: verified coreutils (operator 2026-12-11) with reuse and authoring findings | `APP-COREUTILS-SHA256SUM` (cycle 2 text slot) kicked `evt_2q03tb1314dgh`, ergo-implementer building; `APP-COREUTILS-CAT` `093d0b6a5` stopped on READ-RANGE-FAILED-STATE; `APP-COREUTILS-TSORT` AC-1 waits for RT-INTERP and `CAT-VECTOR-FIN-DECEQ` | Cycle 1: SEQ landed `4892b4425`; `-LS` `ed518ef78` and `-ENV` `7fbc10dd0` (`evt_34ybq82cws9nk`) routed (TSV serial); `-CAT-DROP-IN` after CAT. Cycle 2: a filesystem tool, then `sleep` (after DURATION-TEXT), then a depth turn. New tools are literate `.ken.md`; a landed `.ken` tool converts in its depth turn. Queued: BASE64 `872ec416d` (B64 landing, AC-4), EXPAND (EXPAND landing), BASE32 (BASE64 tool landing) | FACTOR `51f0cb832`, SUM `0fe97a128`, B64 and FOLD `7551b4cff` queued with the lieutenant |
| Spec | spec enclave | Serves L3 and L3b package contracts | `SPEC-DATA-TIME-DURATION-TEXT` (S, T1; client `sleep`) kicked `evt_5jgzz4z2xnx30`; blocked on the Architect AC-0 ruling (package home, exact Rational vs rounded nanoseconds, Completion laws) | Next package contract the coreutils cycle needs (filesystem slot) | One-seed fix `SPEC-SEED-NUMBERS-INT-EQ-PROVED` (`thr_6vwv03z2700pb`, CV only) |

Seats down by operator direction (2026-12-06): kernel ring, doc ring,
librarian. Research is required (2026-12-08). Build slots: 2 at `-j4`.
