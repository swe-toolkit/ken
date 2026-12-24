# Live lane roster

Current state only, 80 lines at most. Link git and WP threads; never copy them.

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
**2026-12-23:** a native build is not part of a tool's parity.

## Current state

| Lane | Ring | Objective | Active WP | Next WP | Blocker / next action |
|---|---|---|---|---|---|
| L1 | runtime | Linux ABI program to its §6 exit (`docs/program/10-linux-abi-completion.md` §6: four exit programs run native) | `RT-NATIVE-UNIT-FRAME-SIZE` (T1; thread `thr_77ype5s3vpsz5`): R1 on main; R2 approved by the Architect and runtime-qa, rebased as `41634f8ad`; both approvals hold; runtime-leader owes the Decision. `RT-NATIVE-PER-ITERATION-NODE-RELEASE` (T1; thread `thr_2vs7vaq3vajd2`; `line_service` needs it): ruled, runtime-implementer testing on R2. | `RT-NATIVE-BRACKETS-IN-SEQUENCE-GROWTH` (M, T1; ordinary code; size grows 1.6 times per bracket) | None |
| L1b | language | Linux ABI nodes that run alongside L1 (operator 2026-11-22, 2026-11-27); elaborator gaps that block L3 | `RT-NATIVE-CLOSURE-ARGUMENT-NESTED-BRACKET-PLACEMENT` `fbfca765f` (M, T1; thread `thr_4n3gjdbq4e237`), built; cuts from main once FORWARDED lands. `RT-NATIVE-FUNCTION-PARAMETER-FORWARDED` `bd65bd437` (M, T1; thread `thr_3cq659a4xs0nj`; `tree_mirror`'s `sort` needs it; it also ends the kept-`let` regression on main): Architect approved, language-qa next. `RT-NATIVE-LEFT-NESTED-BIND-OVER-BRACKET` (M, T1; `tree_mirror` has it; thread `thr_6xkxx9q2z42re`), ruled (`evt_3as0ghp1wsxme`), language-implementer testing. `LANG-ERASURE-PLAN-LET-DEFINITION` (S, T1; a checked program crashes `ken run`; thread `thr_54wqtgbhtnewn`), reference `b5bb8e9af`, rows written. `LANG-NATIVE-KEPT-LET-BESIDE-BRACKET` (M, T1; second change only; thread `thr_5dvbcgsg3f08w`), built; cuts from main after WRITES-LOST. `LANG-NESTED-ARM-OUTER-NAME-AFTER-INNER-SPLIT` (S, T1; a regression on main) with `LANG-NATIVE-RECURSIVE-CALL-CLOSURE-WRITES-LOST` (S, T1; a native program silently loses output), `8c3fa2255`, thread `thr_atgs2gan24cs`: Architect approved, language-qa after FORWARDED. `RT-NATIVE-WC-BUILD-DOES-NOT-FINISH` `ac59c3cbf` (M, T1; thread `thr_7qvbdpc7akh0n`): Architect approved, language-qa after FORWARDED | `LANG-NATIVE-BIND-FUNCTION-PARAMETER-CALL` (S, T1; file loops; reference `262ef7551`) after WRITES-LOST and FORWARDED, `RT-NATIVE-RELAY-RESUME-ROW-NAMES-SPECIALIZATION` (M, T1; `datagram_probe` stops there) after NESTED-BRACKET-PLACEMENT, `LANG-NESTED-ARM-OBLIGATION-AND-PREMISE` (M, T1), `LANG-NESTED-PATTERN-REFINED-RESULT` (S, T1), `LANG-NATIVE-NESTED-PATTERN-UNREAD-RESULT` (S, T1; a false fault in ordinary code) after its interpreter half, `RT-NATIVE-MUTUAL-RECURSION-ONE-ORIENTED-MEMBER` (S, T1), `LANG-NESTED-MATCH-CALL-SCRUTINEE-GOAL` (M, T1), `RT-NATIVE-CALL-ANSWER-CHOSEN-BY-RUNTIME-LIST` (M, T1; ordinary code), `RT-NATIVE-PERFORMED-CALL-BESIDE-BRACKET-ARM` (M, T1; `cat`'s first refusal), `LANG-NATIVE-HOST-CLOSURE-FORMAL-PASSED-ON` (S, T1), `LANG-NATIVE-PURE-RECURSIVE-CALL-COUNTED-AS-IO` (S, T1; `printf`'s first refusal), `LANG-NATIVE-ARGUMENT-EVALUATED-ONCE` (M, T1; ruled) after FORWARDED, KEPT-LET and LET-DEFINITION, and `RT-NATIVE-RECURSIVE-RESULT-SHARED` (S, T1), `RT-NATIVE-PLANNER-REPEATED-WORK` (M, T2) with `RT-CHECKED-PACKAGE-VALIDATE-ONCE` (S, T2) after WC-BUILD, `LANG-NATIVE-DEPENDENT-MOTIVE-ERASED-PREMISE` (M, T1), `RT-NATIVE-BRACKET-BODY-LEFT-NESTED-BRANCH` (M, T1), then `LANG-NATIVE-PROOF-LAMBDA-MATCH-ARM` (M, T1), `LANG-RECURSIVE-CALLEE-ENDPOINT-CALLER-TELESCOPE` (S, T1), `LANG-NATIVE-TYPE-HEAD-DECODER-DESYNC` (S, T2), `LANG-ELAB-TYPE-ASCRIPTION-NOT-ENFORCED` (S, T2), `LANG-KENFMT-ARROW-CHAIN-SPINE-REBUILD` (S, T2), `LANG-ELAB-INSTANCE-HEAD-ARITY-PANIC`, `LANG-KENFMT-CANONICAL-OUTPUT-FAILS-SPLAY-GATE`, `LANG-KENFMT-NESTED-MATCH-SCRUTINEE`, `LANG-INDEX-CONVOY-DEPENDENT-INDEX-REFUTATION`, `LANG-INDEX-CONVOY-LARGE-INDEX-FAMILY`, `LANG-LET-VALUE-CERTIFICATE-SEARCH`, `LANG-LET-BARE-TYPE-PARAMETER-UNIVERSE`, `KERNEL-CAST-STUCK-PARAMETER-PAYLOAD-INDEX` (S, T1); `LANG-ELAB-KERNEL-BACKED-NESTING-DEPTH` held (`evt_7cfm3vw7334yb`) | None |
| L1b | verify | Native-build exit prerequisites on the Verify ring; CI capacity (operator 2026-12-13) | `RT-NATIVE-BRACKET-BODY-INPUT-MATCH-TRAP` `0af33265d` (M, T1; a silent crash on main; thread `thr_3swy2mw1t3n1r`): one CI row red; the Architect ruled the respin (`evt_2sghr69qh6a76`), verify-implementer testing. `RT-NATIVE-CLOSURE-ARGUMENT-FLOW-CURRIED-APPLICATION` `9c6d62d6f` (M, T1; `readRange`, which `tree_mirror` calls; thread `thr_4qzb1q2qm9046`): Architect approved; rebases after FORWARDED. `RT-NATIVE-FAULT-ORDER-FUNCTION-RESULT` `92385901f` (M, T1; a lost fault; thread `thr_bjb1y139k8ja`): Architect approved, in QA. `CI-OPTIMIZED-DEVELOPMENT-BUILDS` (M, T2; operator 2026-12-23; thread `thr_13d229qgzcj7g`), ruled for CI only (`evt_359r2zehwwa3`), verify-implementer testing the candidate. `RT-NATIVE-BYTES-SLICE-RUNTIME-SPAN` (M, T1; `tree_mirror` and `wc` need it), AC-0 while that build waits | `RT-NATIVE-NESTED-BRACKET-DECLARATION-CALL` (S, T1; an ordinary nested bracket is refused), `RT-NATIVE-NESTED-RESULT-LET-FAULT-DROPPED` (S, T1; a lost fault) after its interpreter half, `RT-NATIVE-PRIMITIVE-ELEMENT-LIST-BORROWED-LANE` (M, T1), `RT-NATIVE-INDEXED-MATCH-LENGTH-PARAMETER` (M, T1), `RT-NATIVE-LIFTED-RESULT-BUILDS-MALFORMED-EXIT` (M, T1; builds, then stops for every input) after TRAP, `CI-READ-AUDIT-OPAQUE-CONTEXT` (S, T2; each unexplained red repeats a CI run), `RT-NATIVE-DIVISION-BY-ZERO-DIAGNOSTIC` (S, T2), `RT-NATIVE-CAPACITY-EXHAUSTED-DIAGNOSTIC` (S, T2), `RT-NATIVE-REPEATED-INPUT-MATCH-GROWTH` (S, T1) | None |
| L3 | foundation | Components in dependency order for the driving apps (`docs/program/06-catalog-campaign.md` practical program); verified coreutils (operator 2026-12-11) | `RT-FS-WRITE-WITHOUT-SECOND-DESCRIPTOR` (S, T2; a failed `write_file` can empty a file; thread `thr_7t7smadj9p0yf`), `eaa939722`: Architect approved, in QA; lands alone. `RT-SYMLINK-LANE` (M, T1; no tool can open a symbolic link; thread `thr_553h8s9bgqbve`), `0aaccf261`: Architect and CV approved, foundation-qa next; foundation-leader puts it in one candidate with PAIR-TYPE and SPEC-ROOT. `RT-INTERP-PAIR-TYPE-AGREEMENT` `96dc85e56` (M, T1; `ken run` refuses a list of pairs; thread `thr_5qrjn11jydq65`): Architect approved, in QA. `CAT-DATA-TEXT-BACKSLASH-ESCAPE-CONSTANT-STACK` (M, T1; a long `echo -e` crashes), `c2ad2e768`: Architect approved, rebasing onto main, foundation-qa after SYMLINK. `RT-INTERP-NESTED-FIELD-MATCH-RUNS-RECURSION` (S, T1; `ken run` faults where the program answers), `7fd103d66`, Architect and foundation-qa next. `LANG-PRELUDE-BOOL-OPERATIONS-DERIVED` (M, T1; `ken run` stops on ordinary Boolean code; thread `thr_5qyy27n9gtt0w`), ruled, foundation-implementer building | `CAT-SYSTEM-IO-FOLD-STDIN` (S, T2), `RT-INTERP-CONSTANT-EVALUATED-ONCE` (S, T1; `du` pays 1.8 s per directory), `RT-INTERP-BOOL-ONE-FORM` (S, T1; a checked program stops) after BOOL-OPERATIONS, `CAT-DATA-COLLECTIONS-REVERSE-CONSTANT-STACK` (S, T2), `CAT-SYSTEM-IO-READ-DIRECTORY-ENTRIES` (S, T2) after RM | None |
| L3b | ergo | Practical client pair workloads: verified coreutils (operator 2026-12-11) with reuse and authoring findings | `APP-COREUTILS-UNIQ-DROP-IN` (M, T2; cycle 7 parity slot; thread `thr_3hdb5qs202rqg`), `eed2b79f2`: Architect approved, in QA. `APP-COREUTILS-WC-MV-FAILURE-PATHS` `df3f1dc38` (S, T2; thread `thr_4efa784f4gd6h`): Architect approved, ergo-qa after UNIQ. `APP-COREUTILS-SHELL-QUOTE-ADOPTION` (S, T2; thread `thr_41eks2md1kgg2`), `deda0d575`: Architect and CV approved, ergo-qa after WC-MV. `CAT-DATA-NUMERIC-DECIMAL-PRINTER` (S, T2; thread `thr_6xt8y3mvvw86g`), `4bf163760`: Architect approved, ergo-qa after SHELL-QUOTE. `APP-COREUTILS-MKDIR-VERBOSE-QUOTING` `5a45150ea` (S, T2), Architect on its delta, ergo-qa after the decimal printer. `APP-COREUTILS-TEST` (M, T2; cycle 8 process slot), ergo-implementer. `APP-COREUTILS-RM` (M, T2; cycle 8 filesystem slot; thread `thr_jvctmykmxrey`), `f0b9971b2`: Architect approved, ergo-qa after MKDIR. | `APP-COREUTILS-LOST-OUTPUT-SHARED` (S, T2; `mv -v`). New tools are literate `.ken.md` | None |
| Spec | spec enclave | Serves L3, L3b and L1b contracts | `SPEC-ROOT-EXECUTION-DECLARATION` `d75dea63e` (S, T1; thread `thr_78060g7cce6b6`): CV and Architect approved; lands with `RT-SYMLINK-LANE` | None | None |

Down (operator 2026-12-06): kernel and doc rings, librarian. Research stays up.
