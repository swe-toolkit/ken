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
| L1 | runtime | Linux ABI program to its §6 exit (`docs/program/10-linux-abi-completion.md` §6: four exit programs run native) | `RT-NATIVE-BRACKET-DEAD-CLOSURE-ARGUMENT-COPY` respin (thread `thr_74d9aj2b17jhw`; `1b4546867` with QA) | `RT-NATIVE-BRACKET-CONTINUATION-CONSTANT-STACK` (M, T1; AC-0 `evt_6zs2b3m7wa1fh`, thread `thr_50ykxy3zyqbzt`), then N0004 `RT-NATIVE-STAGED-RESULT-NON-STAGED-WORKER-REALIZATION`, N0003 `RT-PLANNER-DUPLICATE-DEFERRED-RESPONSE-AT-VIS`, then `RT-NATIVE-PER-ITERATION-NODE-RELEASE`; each T1, Architect AC-0 | CONSTANT-STACK production edits start from main once DEAD-CLOSURE lands |
| L1b | language | Linux ABI nodes that run alongside L1 (operator 2026-11-22, 2026-11-27); elaborator gaps that block L3 | `LANG-LET-VALUE-LOST-IN-REFL-AND-INDEXED-BRANCH` (S, T1; thread `thr_165vy0rq36v5m`, AC-0 first). ARROW-GOAL `767037f6d`, LET regression `54348050a` and literal fix `2bb3b9fe6` routed, in that order | `LANG-RECURSIVE-CALLEE-MULTI-ROOT-SEGMENT` respin of `972521e65` (thread `thr_ybrm7k75f066`; Architect resolution `evt_67216xt6eqc6d`), then `LANG-RECURSIVE-CALLEE-ENDPOINT-CALLER-TELESCOPE` (S, T1), `LANG-ELAB-TYPE-ASCRIPTION-NOT-ENFORCED` (S, T2), `LANG-CONVOY-PLANNER-SIBLING-REFUSALS` (M, T1), `LANG-KENFMT-ARROW-CHAIN-SPINE-REBUILD` (S, T2), `LANG-ELAB-INSTANCE-HEAD-ARITY-PANIC`, `LANG-KENFMT-CANONICAL-OUTPUT-FAILS-SPLAY-GATE`, `LANG-KENFMT-NESTED-MATCH-SCRUTINEE`; `LANG-ELAB-KERNEL-BACKED-NESTING-DEPTH` held (`evt_7cfm3vw7334yb`) | On READ-RANGE landing, the respin goes first at the next clean seam |
| L1b | verify | Native-build exit prerequisites on the Verify ring; CI capacity (operator 2026-12-13) | `RT-NATIVE-SYNTHESIZED-AGGREGATE-RECORD-INDEX` (S, T2; thread `thr_1gzpr62qy65se`). PX12 nonblocking `eef07b7c4` approved, held to rebase after DEAD-CLOSURE. READ-RANGE `5ca72bc1a` and INT-TO-UINT64 `16910dc8f` routed | SPENT-CONT `986cf0de6` rebase on READ-RANGE landing, then `RT-NATIVE-TREE-MIRROR-K-CAPTURE-STATIC-SOURCE` (L), `RT-NATIVE-LIST-FOLD-READAT-OFFSET-OWNERSHIP` (M, T1), `RT-NATIVE-READ-RANGE-BOUNDARY-CARRIER-PRIMITIVE-OPERAND` (M, T2), `RT-NATIVE-CLOSURE-ARGUMENT-STATIC-RUN-ASSEMBLY` (L) | SPENT rebase goes first when READ-RANGE lands |
| L3 | foundation | Components in dependency order for the driving apps (`docs/program/06-catalog-campaign.md` practical program); verified coreutils (operator 2026-12-11) | `RT-FS-METADATA-WITHOUT-READ-OPEN` (M, T1; thread `thr_58fn9y1tje9bh`; on ROOT-OPEN `60ea09a4d`; du needs it). Beside it `RT-INTERP-PENDING-MATCH-MEMORY` (M, T1; AC-0 first). `CAT-SYSTEM-IO-FILE-UNREADABLE-REASON` `7e7ac2d68` routed | `CAT-SYSTEM-IO-READ-RANGE-FAILED-STATE` `18306cbf6` | FAILED-STATE rebases when READ-RANGE lands (lieutenant publishes) |
| L3b | ergo | Practical client pair workloads: verified coreutils (operator 2026-12-11) with reuse and authoring findings | `APP-COREUTILS-SORT-FLAGS` (M, T2; cycle-4 depth). NUMFMT `f3b57838a` routed. `APP-COREUTILS-DIAGNOSTICS-ONTO-SHELL-ESCAPE`: cut 1 `86c8a48f6` (after ROOT-OPEN `60ea09a4d`) and cut 2 `fb254de27` routed. BASE32 `c1448aa8d` and TIMEOUT `a74d1af6e` routed; `APP-COREUTILS-CAT` `093d0b6a5` stopped on FAILED-STATE | `APP-COREUTILS-DU` (M, T2) after its contract, ROOT-OPEN and the metadata repair land; then date on the civil-date contract. New tools are literate `.ken.md` | Cut 3 when cut 1 lands |
| Spec | spec enclave | Serves L3 and L3b package contracts | `SPEC-DATA-TIME-CIVIL-DATE` (M, T1; anchor `evt_29fp6391h7rft`; cycle-4 process slot, client `examples/date`). APPARENT-USAGE `fde606ac7` routed | Three stale signal-claim refusal statements (`evt_41wwvyr7716ee`) | Respin on `evt_7r7266r4cssr7`: the laws must pin the leap rule |

Seats down by operator direction (2026-12-06): kernel ring, doc ring,
librarian. Research is required (2026-12-08). Build slots: 2 at `-j4`.
