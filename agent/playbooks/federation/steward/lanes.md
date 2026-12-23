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
| L1 | runtime | Linux ABI program to its §6 exit (`docs/program/10-linux-abi-completion.md` §6: four exit programs run native) | `RT-NATIVE-UNIT-FRAME-SIZE` (T1; thread `thr_77ype5s3vpsz5`): R1 `0eb632ad3` in runtime-qa's delta review; R2 building. `RT-NATIVE-TAIL-CALL-CYCLE-CONSTANT-STACK` `6340e1727` (T1; thread `thr_7hz2xmk2rj5g8`), on R1: Architect approved, runtime-qa next | `RT-NATIVE-PER-ITERATION-NODE-RELEASE` (T1, Architect AC-0) | None |
| L1b | language | Linux ABI nodes that run alongside L1 (operator 2026-11-22, 2026-11-27); elaborator gaps that block L3 | `RT-NATIVE-CLOSURE-ARGUMENT-NESTED-BRACKET-PLACEMENT` `fbfca765f` (M, T1; thread `thr_4n3gjdbq4e237`), built; cuts from main once FORWARDED lands. `RT-NATIVE-FUNCTION-PARAMETER-FORWARDED` `fcd68267b` (M, T1; thread `thr_3cq659a4xs0nj`; `tree_mirror`'s `sort` needs it; it also ends the kept-`let` regression on main): Architect approved, in QA. `LANG-NATIVE-KEPT-LET-BESIDE-BRACKET` (M, T1; second change only; thread `thr_5dvbcgsg3f08w`), built; cuts from main after WRITES-LOST. `LANG-NATIVE-REFINED-CALL-IN-CONSTRUCTOR-SHARED` `1179d1e01` (S, T1; thread `thr_6s6qzag4g4zr6`): routed. `LANG-NESTED-ARM-OUTER-NAME-AFTER-INNER-SPLIT` `cba13e18c` (S, T1; a regression on main; thread `thr_5qvvbc5nnha78`): Architect approved, language-qa after FORWARDED. `LANG-NATIVE-RECURSIVE-CALL-CLOSURE-WRITES-LOST` (S, T1; a native program silently loses output), language-implementer | `RT-NATIVE-RELAY-RESUME-ROW-NAMES-SPECIALIZATION` (M, T1; `datagram_probe` stops there) after NESTED-BRACKET-PLACEMENT, `LANG-NESTED-ARM-OBLIGATION-AND-PREMISE` (M, T1), `LANG-NESTED-PATTERN-REFINED-RESULT` (S, T1), `LANG-NATIVE-NESTED-PATTERN-UNREAD-RESULT` (S, T1; a false fault in ordinary code) after its interpreter half, `RT-NATIVE-WC-BUILD-DOES-NOT-FINISH` (M, T1), `RT-NATIVE-MUTUAL-RECURSION-ONE-ORIENTED-MEMBER` (S, T1), `LANG-NESTED-MATCH-CALL-SCRUTINEE-GOAL` (M, T1), `RT-NATIVE-LEFT-NESTED-BIND-OVER-BRACKET` (M, T1; `tree_mirror` has it), `RT-NATIVE-CALL-ANSWER-CHOSEN-BY-RUNTIME-LIST` (M, T1; ordinary code), `RT-NATIVE-PERFORMED-CALL-BESIDE-BRACKET-ARM` (M, T1; `cat`'s first refusal), `LANG-NATIVE-HOST-CLOSURE-FORMAL-PASSED-ON` (S, T1), `LANG-NATIVE-PURE-RECURSIVE-CALL-COUNTED-AS-IO` (S, T1; `printf`'s first refusal), `LANG-NATIVE-ARGUMENT-EVALUATED-ONCE` (M, T1) and `RT-NATIVE-RECURSIVE-RESULT-SHARED` (S, T1), `LANG-NATIVE-DEPENDENT-MOTIVE-ERASED-PREMISE` (M, T1), `RT-NATIVE-BRACKET-BODY-LEFT-NESTED-BRANCH` (M, T1), then `LANG-NATIVE-PROOF-LAMBDA-MATCH-ARM` (M, T1), `LANG-RECURSIVE-CALLEE-ENDPOINT-CALLER-TELESCOPE` (S, T1), `LANG-NATIVE-TYPE-HEAD-DECODER-DESYNC` (S, T2), `LANG-ELAB-TYPE-ASCRIPTION-NOT-ENFORCED` (S, T2), `LANG-KENFMT-ARROW-CHAIN-SPINE-REBUILD` (S, T2), `LANG-ELAB-INSTANCE-HEAD-ARITY-PANIC`, `LANG-KENFMT-CANONICAL-OUTPUT-FAILS-SPLAY-GATE`, `LANG-KENFMT-NESTED-MATCH-SCRUTINEE`, `LANG-INDEX-CONVOY-DEPENDENT-INDEX-REFUTATION`, `LANG-INDEX-CONVOY-LARGE-INDEX-FAMILY`, `LANG-LET-VALUE-CERTIFICATE-SEARCH`, `LANG-LET-BARE-TYPE-PARAMETER-UNIVERSE`, `KERNEL-CAST-STUCK-PARAMETER-PAYLOAD-INDEX` (S, T1); `LANG-ELAB-KERNEL-BACKED-NESTING-DEPTH` held (`evt_7cfm3vw7334yb`) | None |
| L1b | verify | Native-build exit prerequisites on the Verify ring; CI capacity (operator 2026-12-13) | `RT-NATIVE-BRACKET-RESULT-MATCH-WRITING-ARMS` `f79910ed2` (M, T1; thread `thr_73y48k9wpeh7r`), Architect approved, in QA; rebases on main. `RT-NATIVE-RUNTIME-STRING-FROM-CHARS` `93fd17630` (thread `thr_5ew6ke9f8nghe`; `datagram_probe` needs it), QA approved; rebasing on main. `RT-NATIVE-BRACKET-BODY-INPUT-MATCH-TRAP` `0af33265d` (M, T1; a silent crash on main; thread `thr_3swy2mw1t3n1r`): Architect approved, verify-qa next. `RT-NATIVE-CLOSURE-ARGUMENT-FLOW-CURRIED-APPLICATION` (M, T1; `readRange`, which `tree_mirror` calls; thread `thr_4qzb1q2qm9046`), runtime half building; needs WRITES-LOST. `CI-BUILD-QUEUE-FIRST-COME` (S, T2; operator 2026-12-23) | `RT-NATIVE-FAULT-ORDER-FUNCTION-RESULT` (M, T1; a lost fault), `RT-NATIVE-NESTED-RESULT-LET-FAULT-DROPPED` (S, T1; a lost fault) after its interpreter half, `RT-NATIVE-PRIMITIVE-ELEMENT-LIST-BORROWED-LANE` (M, T1), `RT-NATIVE-INDEXED-MATCH-LENGTH-PARAMETER` (M, T1), `CI-READ-AUDIT-OPAQUE-CONTEXT` (S, T2; each unexplained red repeats a CI run), `RT-NATIVE-DIVISION-BY-ZERO-DIAGNOSTIC` (S, T2), `RT-NATIVE-CAPACITY-EXHAUSTED-DIAGNOSTIC` (S, T2), `RT-NATIVE-REPEATED-INPUT-MATCH-GROWTH` (S, T1) | None |
| L3 | foundation | Components in dependency order for the driving apps (`docs/program/06-catalog-campaign.md` practical program); verified coreutils (operator 2026-12-11) | `RT-FS-WRITE-OPEN-LEAST-MODE` (M, T2; thread `thr_7q4354g4j1127`; an interpreter append can lose data) `209cfbdd9`, rebased over file metadata: Architect approved, in QA. `RT-INTERP-NESTED-PATTERN-RECURSION-DOUBLES` `dd2102544` (S, T1; thread `thr_2w48c0a9q8hj`; `ken run` never finishes ordinary lookups, and can compute a wrong fault): Architect approved, foundation-qa next. `RT-SYMLINK-LANE` (M, T1; no tool can open a symbolic link; thread `thr_553h8s9bgqbve`), ruled, building | `RT-INTERP-NESTED-FIELD-MATCH-RUNS-RECURSION` (S, T1; `ken run` faults where the program answers) after the nested-pattern repair, `RT-INTERP-LARGE-INTEGER-OPERANDS` (S, T2; `ken run` stops on an integer of 2^63 or more), `RT-INTERP-PAIR-TYPE-AGREEMENT` (M, T1; `ken run` refuses a list of pairs), then `CAT-DATA-NUMERIC-INT-TO-BINNAT` (S, T2) after STAT, `CAT-SYSTEM-IO-FOLD-STDIN` (S, T2) after WC | None |
| L3b | ergo | Practical client pair workloads: verified coreutils (operator 2026-12-11) with reuse and authoring findings | `APP-COREUTILS-SPLIT` `a63c8cd8e` (M, T2; thread `thr_6qq604ken1kh3`) and `APP-COREUTILS-STAT` `efcd3fe99` (M, T2; thread `thr_455eybewkem7w`): Architect approved, in QA; they land with `mv` as one batch, `wp/APP-COREUTILS-SPLIT-STAT-MV`, on file metadata. `APP-COREUTILS-RESOURCE-IO-ERROR-ADOPTION` (S, T2; thread `thr_65pvzknzb7sex`): approved; lands with the regex packages. `APP-COREUTILS-WC-DROP-IN` (M, T2; thread `thr_s4g9xa07rtty`), the parity slot, `be2acd27a`: Architect approved, ergo-qa after `mv`. `APP-COREUTILS-MV` `06d23e108` (M, T2; filesystem slot; thread `thr_nnqhz4qnb5yp`): Architect approved, ergo-qa next `APP-COREUTILS-CSPLIT` (M, T2; cycle 7 text slot), ergo-implementer | Cycle 7: `APP-COREUTILS-EXPR` (M, T2; process slot) after `SPEC-DATA-TEXT-REGEX-MATCH-SPAN`. New tools are literate `.ken.md` | None |
| Spec | spec enclave | Serves L3, L3b and L1b contracts | `SPEC-FORMAL-LANGUAGES-LINEAR-MATCHER` with `SPEC-DATA-TEXT-BASIC-REGEX` (`csplit` needs it): approved, red in CI on one layout row, repair with spec-author. `SPEC-DATA-TEXT-REGEX-MATCH-SPAN` (M, T1; thread `thr_2hn94p1r559cf`; `expr` needs it): `8bf8dc016`, all nine laws proved, approved; same batch | None framed | None |

Down (operator 2026-12-06): kernel and doc rings, librarian. Research stays up.
