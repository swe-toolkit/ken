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
| L1 | runtime | Linux ABI program to its §6 exit (`docs/program/10-linux-abi-completion.md` §6: four exit programs run native) | `RT-NATIVE-PURE-FUNCTION-COMPILED-AT-EVERY-CALL` (M, T1; `env` is refused for its size; thread `thr_12pvsf82n9pde`), ruled (`evt_7stngxd837js7`), runtime-implementer. In UNION-21: `RT-NATIVE-CHARACTER-LIST-KEEPS-THE-INPUT-LANE`. The four exit programs run native in CI | `LINUX-ABI-EXIT-SERVICE-SUPERVISOR` (S, T1, verify; the program's last conditions, after `RT-NATIVE-SERVICE-LOOP-THROUGH-A-STEP-CONSTANT-STACK`), `RT-NATIVE-LOOP-ANSWERS-A-NUMBER` (S, T1; ordinary code: steps, then a loop that answers a number), `RT-NATIVE-WRITE-AFTER-A-KEPT-QUOTIENT` (S, T1; ordinary code: a division, a write and a match), `RT-NATIVE-LONG-TEXT-WRITTEN-IN-PLACE` (S, T1), `RT-NATIVE-CODE-AFTER-BRANCH-COPIED` (L, T1; with these two, `mv`), `RT-NATIVE-ANSWERS-KEPT-UNTIL-EXIT` (M, T1; a native program holds every octet it has read), `RT-NATIVE-CONTROL-WORD-RUN-TIME-ROW` (S, T2; tests only) | None |
| L1b | language | Linux ABI nodes that run alongside L1 (operator 2026-11-22, 2026-11-27); elaborator gaps that block L3 | `RT-INTERP-CONTAINER-FIELD-WRAPS-THE-CHILD` (S, T1; `ken run` fails on a correct program; thread `thr_7z4y83bn06rcj`), in review (foundation-qa). `RT-NATIVE-FOLD-OVER-A-RUNTIME-TREE` (M, T1; ordinary code: a fold over a tree built from input is refused; thread `thr_7h4781j8vhcw1`), ruled (`evt_x94t23meqccb`), language-implementer. In UNION-21: `RT-NATIVE-PLANNER-COUNTS-CONTAINER-RESULTS`, `RT-INTERP-RESULT-READ-THROUGH-A-FUNCTION-FIELD` | `LANG-NATIVE-BIND-OVER-A-LISTED-RESULT` (S, T1; the compiler panics), `RT-NATIVE-LIST-TAIL-OF-TWO-CONSTANTS` (S, T1; ordinary code: a list with one of two constant tails is refused), `RT-NATIVE-TAIL-CALL-MATCH-REPEATED-SCAN` (S, T2; three repeated searches in a build), `LANG-NATIVE-PAIR-FROM-A-MATCH-ARM` (S, T1; ordinary code: a recursive function cannot answer with a pair), `LANG-NATIVE-NESTED-PATTERN-SPLIT-BEFORE-ITS-OWN-FIELD` (S, T1; ordinary code: a nested pattern is refused), `LANG-NATIVE-LOOP-IGNORES-ITS-STEP` (S, T1), `LANG-NATIVE-DECLARATION-CALLED-IN-A-STORED-FUNCTION` (M, T1), `RT-NATIVE-RECURSIVE-ANSWER-ENDS-IN-BRACKET` (M, T1; ordinary code: a loop that finishes by opening a resource), `LANG-NESTED-ARM-OBLIGATION-AND-PREMISE` (M, T1), `LANG-NESTED-PATTERN-REFINED-RESULT` (S, T1), `LANG-NATIVE-NESTED-PATTERN-UNREAD-RESULT` (S, T1; a false fault in ordinary code), `LANG-NESTED-MATCH-CALL-SCRUTINEE-GOAL` (M, T1), `RT-NATIVE-CALL-ANSWER-CHOSEN-BY-RUNTIME-LIST` (M, T1; ordinary code), `RT-NATIVE-PERFORMED-CALL-BESIDE-BRACKET-ARM` (M, T1; `cat`'s first refusal), `LANG-NATIVE-HOST-CLOSURE-FORMAL-PASSED-ON` (S, T1), `LANG-NATIVE-PURE-RECURSIVE-CALL-COUNTED-AS-IO` (S, T1; `printf`'s first refusal), `RT-NATIVE-RECURSIVE-RESULT-SHARED` (S, T1), `LANG-NATIVE-DEPENDENT-MOTIVE-ERASED-PREMISE` (M, T1), `RT-NATIVE-BRACKET-BODY-LEFT-NESTED-BRANCH` (M, T1), then `LANG-NATIVE-PROOF-LAMBDA-MATCH-ARM` (M, T1), `LANG-RECURSIVE-CALLEE-ENDPOINT-CALLER-TELESCOPE` (S, T1), `LANG-NATIVE-TYPE-HEAD-DECODER-DESYNC` (S, T2), `LANG-PURE-FUNCTION-TAKES-EFFECT-BY-NAME` (S, T2; a pure function named `write` is refused), `LANG-ELAB-TYPE-ASCRIPTION-NOT-ENFORCED` (S, T2), `LANG-KENFMT-ARROW-CHAIN-SPINE-REBUILD` (S, T2), `LANG-ELAB-INSTANCE-HEAD-ARITY-PANIC`, `LANG-KENFMT-CANONICAL-OUTPUT-FAILS-SPLAY-GATE`, `LANG-KENFMT-NESTED-MATCH-SCRUTINEE`, `LANG-INDEX-CONVOY-COMPOUND-INDEX-PARAMETER` (S, T1; a one-line match is refused), `LANG-INDEX-CONVOY-DEPENDENT-INDEX-REFUTATION`, `LANG-INDEX-CONVOY-LARGE-INDEX-FAMILY`, `LANG-LET-VALUE-CERTIFICATE-SEARCH`, `LANG-LET-BARE-TYPE-PARAMETER-UNIVERSE`, `KERNEL-CAST-STUCK-PARAMETER-PAYLOAD-INDEX` (S, T1); `LANG-ELAB-KERNEL-BACKED-NESTING-DEPTH` held (`evt_7cfm3vw7334yb`) | None |
| L1b | verify | Native-build exit prerequisites on the Verify ring; CI capacity (operator 2026-12-13) | `RT-NATIVE-SERVICE-LOOP-THROUGH-A-STEP-CONSTANT-STACK` (M, T1; the native `datagram_probe` responder dies after about 90 answers; thread `thr_6strzpmqpw383`), in review (language-qa), verify-implementer | `RT-NATIVE-CHOSEN-ACTION-THEN-RECURSIVE-CALL` (M, T1; a program builds and then traps), `RT-NATIVE-CHOSEN-ACTION-AS-A-LATER-STEP` (S, T1; ordinary code: a step chosen between two while a resource is open is refused), `RT-NATIVE-NESTED-BRACKET-DECLARATION-CALL` (S, T1; an ordinary nested bracket is refused), `RT-NATIVE-ARM-BRACKET-THEN-MORE-WORK` (M, T1; ordinary code: a resource used in one arm, with work after it, is refused), `RT-NATIVE-INDEXED-MATCH-LENGTH-PARAMETER` (M, T1), `RT-NATIVE-DIVISION-BY-ZERO-DIAGNOSTIC` (S, T2), `RT-NATIVE-CAPACITY-EXHAUSTED-DIAGNOSTIC` (S, T1), then `RT-NATIVE-STACK-OVERFLOW-DIAGNOSTIC` (S, T2), `RT-NATIVE-REPEATED-INPUT-MATCH-GROWTH` (S, T1) | None |
| L3 | foundation | Components in dependency order for the driving apps (`docs/program/06-catalog-campaign.md` practical program); verified coreutils (operator 2026-12-11) | `CAT-DATA-COLLECTIONS-REVERSE-CONSTANT-STACK` (M, T2; thread `thr_5kqw0nr1gbz6h`), ruled (`evt_3g5xmrrsk2zt4`), foundation-implementer. In review: `RT-FS-CHANGE-MODE-OF-THE-ENTRY` (S, T1; `chmod -R` can be sent through a link; thread `thr_1zq3xtw6kv7f6`), runtime-qa | `RT-FS-TEXT-OF-A-LINK` (M, T1; a program cannot read where a link points; thread `thr_723j4ggpm2qs2`, spec text in work), `RT-INTERP-ONE-ROOT-PER-CAPABILITY` (S, T1; `ken run` gets slower and larger with every file operation), `RT-FS-PARENT-STEP-NEEDS-SEARCH-RIGHT` (S, T2), `RT-INTERP-EQUATION-SIDE-FAULTS` (S, T1), `RT-CONSOLE-STANDARD-INPUT-METADATA` (M, T1; `tail -f` of a redirected file) | None |
| L3b | ergo | Practical client pair workloads: verified coreutils (operator 2026-12-11) with reuse and authoring findings | `APP-COREUTILS-CP-NO-CLOBBER-REPEATED-CHILD` (S, T2; `evt_2x31eezc51gn6`), ergo-implementer. In review: `APP-COREUTILS-TAIL-FOLLOW` and `APP-COREUTILS-TAIL-DROP-IN` (M, T2; cycle 12, parity; thread `thr_6nqtmdv4bbv75`), ergo-qa | Cycle 13: `APP-COREUTILS-REALPATH` (M, T2; after `RT-FS-TEXT-OF-A-LINK`). New tools are literate `.ken.md` | None |
| Spec | spec enclave | Serves L3, L3b and L1b contracts | None | None | None |

Down (operator 2026-12-06): kernel and doc rings, librarian. Research stays up.
