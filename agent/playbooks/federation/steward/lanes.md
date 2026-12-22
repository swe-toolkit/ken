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
process, then one landed tool for depth, "selecting one for feature-parity with
the original" (2026-12-22): one tool, never shared adoption; "simultaneously a practical program, a
demo, and a search for weakenesses in the language or compiler." Then: "the
examples should be in the same literate .ken.md style as the catalog."

## Current state

| Lane | Ring | Objective | Active WP | Next WP | Blocker / next action |
|---|---|---|---|---|---|
| L1 | runtime | Linux ABI program to its §6 exit (`docs/program/10-linux-abi-completion.md` §6: four exit programs run native) | `RT-NATIVE-NODES-DOUBLE-PER-CONNECTION` `b40c843e8` (thread `thr_6gc6vvcxf0rfm`), compiler code approved, one test row owed, QA by verify-qa. `RT-NATIVE-UNIT-FRAME-SIZE` (T1; thread `thr_77ype5s3vpsz5`), ruled, building R1. In QA, in order: `RT-PLANNER-DUPLICATE-DEFERRED-RESPONSE-AT-VIS` `877de4b67` (thread `thr_2ff6r4kra5qvp`), `RT-NATIVE-PENDING-VIS-WORKER-CAPSULE` `0fb488af0` (thread `thr_500kxabssz6nj`; `supervisor` builds with it) | `RT-NATIVE-TAIL-CALL-CYCLE-CONSTANT-STACK` (T1; thread `thr_7hz2xmk2rj5g8`), ruled, then UNIT-FRAME-SIZE R2, then `RT-NATIVE-PER-ITERATION-NODE-RELEASE` (T1, Architect AC-0) | None |
| L1b | language | Linux ABI nodes that run alongside L1 (operator 2026-11-22, 2026-11-27); elaborator gaps that block L3 | `LANG-NESTED-ARM-SCRUTINEE-NAME` (S, T1; kick `evt_aq0yj96wcdmp`), building on SIBLING-REFUSALS. `KERNEL-CAST-REDUCE-INDUCTIVE-SCRUTINEE` `4f031e9e7` (thread `thr_7rnq9w7e7nr33`), QA and Architect approved, CV's vote owed on `53309781f`. `LANG-LET-VALUE-LOST-IN-OBLIGATION-GOAL` `8b6b35c95` (thread `thr_772spjf98zk27`), approved, rebasing. In QA: `LANG-CONVOY-PLANNER-SIBLING-REFUSALS` `d9cf795d3` (thread `thr_6swy6np0ykc3r`), Architect approved. `LANG-NATIVE-ERASURE-RECURSIVE-PREMISE` `f4a20cf7e` (thread `thr_3rfaj1a1g8jev`), Architect approved, rebasing onto the console batch | `RT-NATIVE-FUNCTION-PARAMETER-FORWARDED` (M, T1; `datagram_probe` stops there), `RT-NATIVE-MUTUAL-RECURSION-ONE-ORIENTED-MEMBER` (S, T1), `LANG-NESTED-MATCH-CALL-SCRUTINEE-GOAL` (M, T1), `RT-NATIVE-BRACKET-RESULT-MATCH-WRITING-ARMS` (M, T1), `RT-NATIVE-LEFT-NESTED-BIND-OVER-BRACKET` (M, T1), `LANG-NATIVE-ARGUMENT-EVALUATED-ONCE` (M, T1) and `RT-NATIVE-RECURSIVE-RESULT-SHARED` (S, T1) after NODES-DOUBLE, `LANG-NATIVE-DEPENDENT-MOTIVE-ERASED-PREMISE` (M, T1), then `LANG-NATIVE-PROOF-LAMBDA-MATCH-ARM` (M, T1), `LANG-RECURSIVE-CALLEE-ENDPOINT-CALLER-TELESCOPE` (S, T1), `LANG-ELAB-TYPE-ASCRIPTION-NOT-ENFORCED` (S, T2), `LANG-KENFMT-ARROW-CHAIN-SPINE-REBUILD` (S, T2), `LANG-ELAB-INSTANCE-HEAD-ARITY-PANIC`, `LANG-KENFMT-CANONICAL-OUTPUT-FAILS-SPLAY-GATE`, `LANG-KENFMT-NESTED-MATCH-SCRUTINEE`, `LANG-INDEX-CONVOY-DEPENDENT-INDEX-REFUTATION`, `LANG-INDEX-CONVOY-LARGE-INDEX-FAMILY`, `LANG-LET-VALUE-CERTIFICATE-SEARCH`, `LANG-LET-BARE-TYPE-PARAMETER-UNIVERSE`, `KERNEL-CAST-STUCK-PARAMETER-PAYLOAD-INDEX` (S, T1); `LANG-ELAB-KERNEL-BACKED-NESTING-DEPTH` held (`evt_7cfm3vw7334yb`) | None |
| L1b | verify | Native-build exit prerequisites on the Verify ring; CI capacity (operator 2026-12-13) | In CI: `SERIAL-BATCH-CONSOLE-STRICT` `ccad738f3` (thread `thr_1p0krdtpeymsm`), eight members, called the console batch here. `RT-NATIVE-RUNTIME-STRING-FROM-CHARS` (M, T1; thread `thr_5ew6ke9f8nghe`; `datagram_probe` needs it), final tests | `RT-NATIVE-CLOSURE-ARGUMENT-STATIC-RUN-ASSEMBLY` (L), `RT-NATIVE-TREE-MIRROR-K-CAPTURE-STATIC-SOURCE` (L), `RT-NATIVE-PRIMITIVE-ELEMENT-LIST-BORROWED-LANE` (M, T1), `RT-NATIVE-INDEXED-MATCH-LENGTH-PARAMETER` (M, T1), `RT-NATIVE-DIVISION-BY-ZERO-DIAGNOSTIC` (S, T2), `RT-NATIVE-CAPACITY-EXHAUSTED-DIAGNOSTIC` (S, T2) | None |
| L3 | foundation | Components in dependency order for the driving apps (`docs/program/06-catalog-campaign.md` practical program); verified coreutils (operator 2026-12-11) | In QA, in order: `RT-INTERP-PAIR-TYPE-CAST` `e70cd721e` (thread `thr_3tk1f6vgx4v6f`), `CAT-SYSTEM-IO-FOLD-FILE-BOTH-FAIL-REASON` `64858154e` (thread `thr_421ctpj219tz2`), `RT-HOST-EPERM-IDENTITY` `2374a9b66` (thread `thr_5q9ngjwd4ywmd`; lands after ERROR-TEXT-ADOPTION). `RT-FS-HOLD-WITHOUT-READ-OPEN` `497b9413c` (thread `thr_46dnf8a0dwx88`), repaired, last test; lands after the console batch. `RT-FS-METADATA-OWNER-BLOCKS-KIND` `72e96dc1d` (M, T1; thread `thr_5fzhe5eqnm7c2`), last tests | `RT-SYMLINK-LANE` (M, T1): no tool can open a symbolic link; `CAT-DATA-NUMERIC-NAT-TO-INT` (S, T2) after DATE | None |
| L3b | ergo | Practical client pair workloads: verified coreutils (operator 2026-12-11) with reuse and authoring findings | In CI: `SERIAL-BATCH-DIAG-PRINTF` `6c2d92657` (DIAG cut 3 and PRINTF-FORMAT). `APP-COREUTILS-CAT-DROP-IN` (M, T2; thread `thr_4grqtc8600v52`), the parity slot, in QA. `APP-COREUTILS-DATE` `c102996b1` (thread `thr_ndp17bdbfd69`), approved, Decision owed by ergo-qa. In QA: `APP-COREUTILS-ERROR-TEXT-ADOPTION` `fd4fc0132` (thread `thr_2j6dnmn99s4et`), which rebases after the CI batch | `APP-COREUTILS-ECHO` (S, T2), `stat` after METADATA-OWNER-BLOCKS-KIND and `printf` after PRINTF-FORMAT. New tools are literate `.ken.md` | None |
| Spec | spec enclave | Serves L3, L3b and L1b contracts | In CI: `SPEC-DATA-TEXT-PRINTF-FORMAT`, in `SERIAL-BATCH-DIAG-PRINTF` | None framed | None |

Down (operator 2026-12-06): kernel and doc rings, librarian. Research stays up.
