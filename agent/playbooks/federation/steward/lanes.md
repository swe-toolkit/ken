# Live lane roster

Current state only; the operator owns lanes, order and objectives. Hard limit
80 lines. Link git and WP threads, never copy; no standalone currency commits.

## Live roster direction (operative rulings, retained verbatim)

- **2026-08-22:** "playbook = stable discipline, this file = mutable roster."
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

- **2026-09-19:** "It is too slow. You need to streamline the process and focus
  on forward movement, not management."
- **2026-09-21, how to read L1 difficulty:** clearing ignored tests "is
  fundamentally about closing gaps left during initial implementation. Because
  these were left it is expected that at least some of the underlying issues
  are difficult ... and this difficulty could be indicative of fundamental
  weakness in the implementation and lead to restructuring."
- **2026-12-07, no census:** "yes, drop the census. This is not worth the
  effort. Rely on CI. stopping them now stops the waste. stop them now and
  don't do this again."

**Restructuring is admissible; difficulty is the signal.** Size it as a node.

## Authorized roster

**L1 Runtime, L1b Language (+ Verify), L3 Foundation, L3b Ergo.** **2026-12-05,
L3b:** "Once the CI changes have landed, let's open a second lane for catalog
work." **2026-11-22, L1b:** "Approved. Use the language ring." **2026-11-27,
L1b:** "Use L1b to handle any and all nodes in the linux ABI campaign nodes
that can run alongside L1." **2026-09-27, CI:** "keep the 20-job cap; fit CI
under it." **2026-10-22:** bracket chain "keep separate" (land link by link).
**2026-11-15, CI:** "sounds good. you have permission to change ci.yml as
above, or to delegate as you deem fit".

## Current state

| Lane | Ring | Objective | Active WP | Next WP | Blocker / next action |
|---|---|---|---|---|---|
| L1 | runtime | Linux ABI program to its §6 exit (`docs/program/10-linux-abi-completion.md` §6: four exit programs run native) | CAPACITY `51a1f5b33` routed (`evt_66xpcf9e6qv04`, whole WP, 44 paths); `RT-NATIVE-BRACKET-SETTLEMENT-WORKER-ROUTE` early-released on `51a1f5b33` (`evt_2mcv9af0g84qb`), edit ruled (direction T, 3-file diff, Architect `evt_730zj5tw27tme`, `thr_4vzj1t7dy9ws1`): four rows move to the checked-IH frontier | `RT-NATIVE-BRACKET-CHECKED-IH-CAPTURE-SOURCE-OCCURRENCE` (ready; aggregates.rs:5448), `RT-NATIVE-BRACKET-DEAD-CLOSURE-ARGUMENT-COPY` (ready; line_service/supervisor :478), `RT-NATIVE-GRAFTED-SPINE-SEED-RELATIVE-REACHABILITY` (ready; Architect `evt_42pp63ymp7m5x`); `RT-FS-FINAL-DOT-ENTRY-OPERATION` kicked (`evt_awe77jvr01sm`, base `2ab4f5939`; disjoint from CAPACITY) | CAPACITY queued after VISIBLE (`evt_5jhn50t55ex1m`); WORKER-ROUTE T diff rebases and routes after that landing. FIXED-WIDTH rides on CAPACITY |
| L1b | language | Linux ABI nodes that run alongside L1 (operator 2026-11-22, 2026-11-27); elaborator gaps that block L3 | `LANG-CATALOG-SOURCE-DEPTH-STACK-OVERFLOW` build child (root `evt_7bs49jh4ysbd`; module-rewrite scope `evt_a9ww4gs6xjc`); SOURCE-DEPTH union `50d69a94c` approved (`dec_17fe3ps691drx`), routes once rebased onto main (`evt_1c9f5fyyqzkhk`); CENSUS `fe36074b7` routed, HOST-CLOSURE `766402fdd` at QA (`thr_24a38xe8xf7yg`); `LANG-ELAB-KERNEL-BACKED-NESTING-DEPTH` held on the kernel-walk addendum (`evt_7cfm3vw7334yb`) | `KERNEL-UINT8-INT-LITERAL-COMPUTATION` build child (after SOURCE-DEPTH), `LANG-CONVOY-NESTED-INDEX-BINDER-PREMISE`, `LANG-RESOLVE-OR-PATTERN-REMAP-DEPTH` (Adversary `evt_7vbwgm8xsr9sq`), `LANG-MODULE-TEMPORAL-NESTING-DEPTH`, `LANG-DATAGRAM-HOST-COMPUTATION-ARGUMENT` (after HOST-CLOSURE), `LANG-KENFMT-NESTED-MATCH-SCRUTINEE` | CONVOY `dc6893fe8` AC-3 re-run on the publisher after `CI-DURATION-BASIS-REFRESH` landed `b9e276154` (`thr_2dqh2npwq3q0z`); a Test step of 38 min or more is a stop |
| L1b | verify | Native-build exit prerequisites on the Verify ring; CI capacity (operator 2026-12-13) | `CI-DURATION-BASIS-REFRESH` landed `b9e276154`, AC-3 pending on the CONVOY re-run; `RT-NATIVE-READ-RANGE-SPENT-CONTINUATION-ARGUMENT` Step 1 `986cf0de6` held on the READ-RANGE landing (`thr_3561zabp33np0`) | After SPENT-CONT (Architect `evt_qh3d29tfj0ce`): `RT-NATIVE-READ-RANGE-BOUNDARY-CARRIER-PRIMITIVE-OPERAND` (M, T2), then `RT-NATIVE-CLOSURE-ARGUMENT-STATIC-RUN-ASSEMBLY` (L); `RT-NATIVE-TREE-MIRROR-K-CAPTURE-STATIC-SOURCE` (L) | READ-RANGE `96e50b4cd` routed (`evt_7b8d7mf6jn88j`); SPENT-CONT rebases and routes after its landing |
| L3 | foundation | Components in dependency order for the driving apps (`docs/program/06-catalog-campaign.md` practical program); verified coreutils (operator 2026-12-11) | `CAT-SYSTEM-IO-READ-RANGE-FAILED-STATE` (Architect `evt_46ryesx487kje`; blocks CAT; publishes after FOLD/SUM/JOIN/NL); `CAT-DATA-TEXT-UNEXPAND` `383cb1947` parked until EXPAND `a5ee4e773` lands | Next foundation component per the practical program | UNEXPAND rebase preempts on the EXPAND landing |
| L3b | ergo | Practical client pair workloads: verified coreutils (operator 2026-12-11) with reuse and authoring findings | `APP-COREUTILS-CAT` `093d0b6a5` stopped on READ-RANGE-FAILED-STATE (resumes on its landing); FACTOR `51f0cb832` routed; `APP-COREUTILS-TSORT` AC-1 waits for RT-INTERP `d499019f6` and `CAT-VECTOR-FIN-DECEQ` | `APP-COREUTILS-BASE64` `872ec416d` (on the B64 landing, AC-4), `APP-COREUTILS-EXPAND` (on the EXPAND landing), `APP-COREUTILS-BASE32` (on the BASE64 tool landing) | SUM `0fe97a128`, JOIN, NL, B64 and FOLD `7551b4cff` queued with the lieutenant |
| Spec | spec enclave | Serves L3 and L3b package contracts | `SPEC-DATA-BINARY-SHA256` AC-1 r3 `8b2f790f7` held on `LANG-CATALOG-SOURCE-DEPTH-STACK-OVERFLOW` | SHA256 AC-2 seed `4b46fd048` (CV; after the AC-1 landing); KERNEL-UINT8 spec child landed `79ffc31c0`, its build child is L1b's | SHA256 resumes on the SOURCE-DEPTH landing |

Seats down by operator direction (2026-12-06): kernel ring, doc ring,
librarian. Research is required (2026-12-08). Build slots: 2 at `-j4`.
