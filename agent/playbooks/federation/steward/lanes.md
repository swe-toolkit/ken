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
| L1 | runtime | Linux ABI program to its §6 exit (`docs/program/10-linux-abi-completion.md` §6: four exit programs run native) | `RT-NATIVE-BRACKET-CONTINUATION-CONSTANT-STACK` `e7fdc03d0`, Architect approved, runtime-qa's closing verdict owed (thread `thr_50ykxy3zyqbzt`). In QA, in order: `RT-NATIVE-STAGED-RESULT-NON-STAGED-WORKER-REALIZATION` `2e54b766a` (thread `thr_7s3zcwc1xh6mh`), `RT-PLANNER-DUPLICATE-DEFERRED-RESPONSE-AT-VIS` `877de4b67` (thread `thr_2ff6r4kra5qvp`), `RT-NATIVE-NODES-DOUBLE-PER-CONNECTION` `23c9968d8` (thread `thr_6gc6vvcxf0rfm`). `RT-NATIVE-PENDING-VIS-WORKER-CAPSULE` (L, T1; thread `thr_500kxabssz6nj`), building | `RT-NATIVE-TAIL-CALL-CYCLE-CONSTANT-STACK`, `RT-NATIVE-UNIT-FRAME-SIZE`, then `RT-NATIVE-PER-ITERATION-NODE-RELEASE`; each T1, Architect AC-0 | None |
| L1b | language | Linux ABI nodes that run alongside L1 (operator 2026-11-22, 2026-11-27); elaborator gaps that block L3 | In CI: `SERIAL-BATCH-MULTI-ROOT-BACKSLASH-FUNCAST` `3824270d7` (thread `thr_6swy6np0ykc3r`), called the batch below. `LANG-CONVOY-PLANNER-SIBLING-REFUSALS` (M, T1; same thread), out of the batch and in repair as ruled in `evt_733r1djb8kb8c`. `LANG-LET-VALUE-LOST-IN-REFL-AND-INDEXED-BRANCH` `eae709f4d`, approved, in the batch after it. `LANG-LET-VALUE-LOST-IN-OBLIGATION-GOAL` `a7d510c89` (thread `thr_772spjf98zk27`), Architect approved; QA's check of the added seed case, then CV's vote. In QA: `KERNEL-CAST-REDUCE-INDUCTIVE-SCRUTINEE` `4f031e9e7` (thread `thr_7rnq9w7e7nr33`). `LANG-NATIVE-ERASURE-RECURSIVE-PREMISE` (M, T1; thread `thr_3rfaj1a1g8jev`), paused for SIBLING-REFUSALS | `LANG-NESTED-ARM-SCRUTINEE-NAME` (S, T1) after SIBLING-REFUSALS, then `LANG-NESTED-MATCH-CALL-SCRUTINEE-GOAL` (M, T1), `RT-NATIVE-BRACKET-RESULT-MATCH-WRITING-ARMS` (M, T1), `RT-NATIVE-LEFT-NESTED-BIND-OVER-BRACKET` (M, T1), `LANG-NATIVE-ARGUMENT-EVALUATED-ONCE` (M, T1) after NODES-DOUBLE, `LANG-NATIVE-DEPENDENT-MOTIVE-ERASED-PREMISE` (M, T1), then `LANG-NATIVE-PROOF-LAMBDA-MATCH-ARM` (M, T1), `LANG-RECURSIVE-CALLEE-ENDPOINT-CALLER-TELESCOPE` (S, T1), `LANG-ELAB-TYPE-ASCRIPTION-NOT-ENFORCED` (S, T2), `LANG-KENFMT-ARROW-CHAIN-SPINE-REBUILD` (S, T2), `LANG-ELAB-INSTANCE-HEAD-ARITY-PANIC`, `LANG-KENFMT-CANONICAL-OUTPUT-FAILS-SPLAY-GATE`, `LANG-KENFMT-NESTED-MATCH-SCRUTINEE`, `LANG-INDEX-CONVOY-DEPENDENT-INDEX-REFUTATION`, `LANG-INDEX-CONVOY-LARGE-INDEX-FAMILY`, `LANG-LET-VALUE-CERTIFICATE-SEARCH`, `LANG-LET-BARE-TYPE-PARAMETER-UNIVERSE`, `KERNEL-CAST-STUCK-PARAMETER-PAYLOAD-INDEX` (S, T1); `LANG-ELAB-KERNEL-BACKED-NESTING-DEPTH` held (`evt_7cfm3vw7334yb`) | When the batch lands, native-build `datagram_probe` and report its first refusal |
| L1b | verify | Native-build exit prerequisites on the Verify ring; CI capacity (operator 2026-12-13) | `SERIAL-BATCH-STRICT-SPENT-STACK-LET` `1eee73afa` (thread `thr_1p0krdtpeymsm`): STRICT-FAULT-ORDER, LET and SPENT-R2 approved, file check done; runtime-qa's CONSTANT-STACK verdict owed, then a rebase after the batch. In CI: `RT-NATIVE-LIST-FOLD-READAT-OFFSET-OWNERSHIP` `8a54959d6` (thread `thr_xdvt5wvw6j1m`). Next batch: `RT-NATIVE-CONSOLE-READ-CARRIED-SIZE` `6e2c83be5` (thread `thr_1r6zx76a54p53`) and `RT-CONSOLE-READ-SIZE-LIMIT-SHARED` `111db31ef`, approved, with `RT-NATIVE-RESOLVE-NAME-CARRIED-NAME` `e6cd98ffd` (thread `thr_22k7wwe3n01cz`), in QA. `RT-NATIVE-RUNTIME-STRING-FROM-CHARS` (M, T1; thread `thr_5ew6ke9f8nghe`; `datagram_probe` needs it), building | `RT-NATIVE-PRIMITIVE-ELEMENT-LIST-BORROWED-LANE` (M, T1), `RT-NATIVE-CLOSURE-ARGUMENT-STATIC-RUN-ASSEMBLY` (L), `RT-NATIVE-TREE-MIRROR-K-CAPTURE-STATIC-SOURCE` (L), `RT-NATIVE-DIVISION-BY-ZERO-DIAGNOSTIC` (S, T2), `RT-NATIVE-CAPACITY-EXHAUSTED-DIAGNOSTIC` (S, T2) | None |
| L3 | foundation | Components in dependency order for the driving apps (`docs/program/06-catalog-campaign.md` practical program); verified coreutils (operator 2026-12-11) | In the batch: `RT-INTERP-FUNCTION-TYPE-CAST`. In QA, in order: `CAT-SYSTEM-IO-FOLD-FILE-BOTH-FAIL-REASON` `538557e36` (thread `thr_421ctpj219tz2`), `RT-INTERP-PAIR-TYPE-CAST` `e70cd721e` (thread `thr_3tk1f6vgx4v6f`), `RT-HOST-EPERM-IDENTITY` `2374a9b66` (thread `thr_5q9ngjwd4ywmd`; lands after ERROR-TEXT-ADOPTION). `RT-FS-HOLD-WITHOUT-READ-OPEN` `424b6a4bf` (thread `thr_46dnf8a0dwx88`), text corrected; QA's check comes right after FOLD-FILE. `RT-FS-METADATA-OWNER-BLOCKS-KIND` (M, T1; thread `thr_5fzhe5eqnm7c2`), building | `RT-SYMLINK-LANE` (M, T1): no tool can open a symbolic link | None |
| L3b | ergo | Practical client pair workloads: verified coreutils (operator 2026-12-11) with reuse and authoring findings | In the batch: `APP-COREUTILS-ADDITIONS-BATCH` `670defc78` (UNEXPAND, TEE, PERCENT-TEMPLATE, ERROR-TEXT, MODE-TEXT). Approved: DIAG cut 3 `18606fc5e` (thread `thr_10a081pps76ve`), rebases when the batch lands. In QA, in order: `APP-COREUTILS-ERROR-TEXT-ADOPTION` `f1961af32` (thread `thr_2j6dnmn99s4et`), `APP-COREUTILS-DATE` `354824151` (thread `thr_ndp17bdbfd69`). `APP-COREUTILS-CAT-DROP-IN` (M, T2; thread `thr_4grqtc8600v52`), the parity slot owed since cycle 1, building | `APP-COREUTILS-ECHO` (S, T2), `stat` after METADATA-OWNER-BLOCKS-KIND and `printf` after PRINTF-FORMAT. New tools are literate `.ken.md` | None |
| Spec | spec enclave | Serves L3, L3b and L1b contracts | In the batch: `SPEC-DATA-TEXT-BACKSLASH-ESCAPE` `49298cc3a`. Approved: `SPEC-DATA-TEXT-PRINTF-FORMAT` `fe627a4b5` (thread `thr_11grtapwpfxxc`), rebases when the batch lands | None framed | None |

Down (operator 2026-12-06): kernel and doc rings, librarian. Research stays up.
