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
| L1 | runtime | The Linux ABI program is complete (`docs/program/10-linux-abi-completion.md` §6). Now: separate library compilation, operator 2026-12-29: "Proceed with filling the library gaps, except for the last one" (shared libraries, calls from C); then "defer C-callable library functions until after linux ABI 2", with repairs of native builds beside it | `LANG-NATIVE-LIBRARY-EFFECTFUL-EXPORTS` (M, T1; operator 2026-12-29: "yes, do input/output in libraries next"; thread `thr_7etnj375wzbpp`), runtime-implementer. In review: `LANG-EFFECT-ROW-OF-AN-IMPORTED-MUTUAL-PROC` (S, T1; an imported proc loses its output; thread `thr_6cz9ah4zthwzt`), ergo-qa, `RT-NATIVE-THAW-USES-A-CELL-FOR-EACH-OCTET` (S, T1; ordinary code: a program that puts 40,000 octets into a buffer crashes; thread `thr_2paag3vh81rmx`), language-qa. | `LANG-NATIVE-LIBRARY-REQUIRES-AND-TYPES-ALONE` (S, T1; `requires`, and a type by itself), `RT-NATIVE-LIBRARY-LINKED-HOST-CODE` (L, T1; the second step of input/output), `RT-INTERP-MATCH-ARM-BINDS-ITS-FIELDS-AT-ONCE` (S, T1; `ken run` pays for each field of a match), `RT-NATIVE-STACK-OF-A-STATED-SIZE` (S, T1; ordinary code: a list of 100,000 elements crashes), `RT-NATIVE-CONTROL-WORD-RUN-TIME-ROW` (S, T2; tests only) | None |
| L1b | language | Linux ABI nodes that run alongside L1 (operator 2026-11-22, 2026-11-27); elaborator gaps that block L3 | `LANG-NATIVE-LIBRARY-SHARES-CATALOG-TYPES` (M, T1; a program and a library have two types for one of the catalog; anchor `evt_5wh67b66we38y`), language-implementer. In review: `LANG-NATIVE-CHOSEN-FUNCTIONS-IN-A-CHAIN` (M, T1; ordinary code: options that build on each other double the program; thread `thr_337kbfaedvq56`), language-qa. | `LANG-NATIVE-LIBRARY-USES-ANOTHER-LIBRARY` (M, T1), `LANG-NATIVE-LIBRARY-CLASSES` (L, T1; classes and instances in a library), then `RT-NATIVE-RECURSIVE-RESULT-SHARED` (S, T1; ordinary code: a recursive result that is used twice doubles the work at each level, and the program does not end), `LANG-NATIVE-CONSTRUCTOR-VALUES-THAT-USE-EACH-OTHER` (S, T1; ordinary code: 24 names that hold constructor values do not build), `LANG-NATIVE-CHOSEN-RECORD-TAKEN-APART-FIRST` (S, T1; ordinary code: a handler taken out in front of a loop), `LANG-NATIVE-FUNCTION-IN-ONE-CONSTRUCTOR-DATA-IN-ANOTHER` (S, T1; a function or a number, chosen while the program runs), `LANG-NATIVE-NESTED-RESULT-USED-IN-A-RUN-TIME-ARM` (S, T1; stops `kv_service`), `LANG-NATIVE-HOST-CLOSURE-FORMAL-PASSED-ON` (S, T1; stops `kv_service`), `LANG-NATIVE-PARTIAL-CALL-IN-A-LET` (S, T1; a native program ends without its answer), `LANG-EFFECT-ROW-A-CLASS-HIDES-ITS-EFFECT` (S, T1; a function can have an effect that its type does not show), `LANG-NATIVE-RECURSIVE-FUNCTION-ANSWERS-ITS-TYPE-PARAMETER` (S, T1; ordinary code: `foldl` of the catalog is refused natively), `LANG-NATIVE-RECURSIVE-FUNCTION-PASSED-BY-NAME` (S, T1; ordinary code: a recursive function handed on by its name), `LANG-NATIVE-PROOF-ABOUT-A-COMPUTED-NUMBER` (S, T1; a build does not end), `LANG-NATIVE-REFUSAL-DOUBLES-WITH-EACH-PROJECTION` (S, T2; a refusal can take minutes), `LANG-NATIVE-KEPT-RECORD-HAS-NO-TYPE` (S, T2; a build without the optimizer panics), `LANG-SCOPE-BOUNDARY-DEPENDENCY-ORDER` (L, T1; ordinary code: a function cannot call a later one when a `record` or a `class` stands between them), `LANG-NESTED-MATCH-CARRIES-EVIDENCE-NOBODY-ASKS-FOR` (S, T1; a match inside a match is refused with a message about positivity), `LANG-NATIVE-FOLD-IN-A-REPEATED-CALL` (S, T1; ordinary code: a loop that adds up tree folds is refused), `LANG-NATIVE-BIND-OVER-A-LISTED-RESULT` (S, T1), `LANG-NATIVE-FOLD-OVER-A-RESULT` (S, T1), `RT-NATIVE-TWO-FOLDS-AFTER-A-RECURSIVE-CALL` (S, T1; ordinary code), `LANG-NATIVE-RESULT-USED-TWICE-IN-A-FOLD` (S, T1; a maximum over a tree is refused), `LANG-NESTED-RESULT-OF-A-CONTAINER-WITH-THE-TREE-TWICE` (S, T1; ordinary code: `recursive result for` a tree in a pair of trees is refused), `RT-NATIVE-LIST-TAIL-OF-TWO-CONSTANTS` (S, T1; ordinary code: a list with one of two constant tails is refused), `LANG-EFFECT-ESCAPE-NAMES-ITS-CALL` (S, T2; an error says `<unknown>` for a call), `RT-NATIVE-TAIL-CALL-MATCH-REPEATED-SCAN` (S, T2; three repeated searches in a build), `LANG-NATIVE-PAIR-FROM-A-MATCH-ARM` (S, T1; ordinary code: a recursive function cannot answer with a pair), `LANG-NATIVE-NESTED-PATTERN-SPLIT-BEFORE-ITS-OWN-FIELD` (S, T1; ordinary code: a nested pattern is refused), `RT-NATIVE-BRACKET-ARM-BESIDE-A-LOOP` (S, T1; ordinary code: open one file, or loop over the operands), `LANG-NATIVE-NESTED-PATTERN-ARM-UNDER-A-BIND` (S, T1; ordinary code: a match on the first three operands is refused), `LANG-NATIVE-LOOP-IGNORES-ITS-STEP` (S, T1), `LANG-NATIVE-DECLARATION-CALLED-IN-A-STORED-FUNCTION` (M, T1), `RT-NATIVE-RECURSIVE-ANSWER-ENDS-IN-BRACKET` (M, T1; ordinary code: a loop that finishes by opening a resource), `LANG-NESTED-ARM-OBLIGATION-AND-PREMISE` (M, T1), `LANG-NESTED-PATTERN-REFINED-RESULT` (S, T1), `LANG-NATIVE-NESTED-PATTERN-UNREAD-RESULT` (S, T1; a false fault in ordinary code), `LANG-NESTED-MATCH-CALL-SCRUTINEE-GOAL` (M, T1), `RT-NATIVE-CALL-ANSWER-CHOSEN-BY-RUNTIME-LIST` (M, T1; ordinary code), `LANG-NATIVE-PURE-RECURSIVE-CALL-COUNTED-AS-IO` (S, T1; `printf`'s first refusal), `LANG-NATIVE-DEPENDENT-MOTIVE-ERASED-PREMISE` (M, T1), `RT-NATIVE-BRACKET-BODY-LEFT-NESTED-BRANCH` (M, T1), then `LANG-NATIVE-PROOF-LAMBDA-MATCH-ARM` (M, T1), `LANG-RECURSIVE-CALLEE-ENDPOINT-CALLER-TELESCOPE` (S, T1), `LANG-NATIVE-TYPE-HEAD-DECODER-DESYNC` (S, T2), `LANG-PURE-FUNCTION-TAKES-EFFECT-BY-NAME` (S, T2; a pure function named `write` is refused), `LANG-ELAB-TYPE-ASCRIPTION-NOT-ENFORCED` (S, T2), `LANG-KENFMT-ARROW-CHAIN-SPINE-REBUILD` (S, T2), `LANG-ELAB-INSTANCE-HEAD-ARITY-PANIC`, `LANG-KENFMT-CANONICAL-OUTPUT-FAILS-SPLAY-GATE`, `LANG-KENFMT-NESTED-MATCH-SCRUTINEE`, `LANG-INDEX-CONVOY-COMPOUND-INDEX-PARAMETER` (S, T1; a one-line match is refused), `LANG-INDEX-CONVOY-DEPENDENT-INDEX-REFUTATION`, `LANG-INDEX-CONVOY-LARGE-INDEX-FAMILY`, `LANG-LET-VALUE-CERTIFICATE-SEARCH`, `LANG-LET-BARE-TYPE-PARAMETER-UNIVERSE`, `KERNEL-CAST-STUCK-PARAMETER-PAYLOAD-INDEX` (S, T1); `LANG-ELAB-KERNEL-BACKED-NESTING-DEPTH` held (`evt_7cfm3vw7334yb`) | None |
| L1b | verify | Native-build repairs on the Verify ring; CI capacity (operator 2026-12-13) | `RT-NATIVE-KEPT-FUNCTION-ANSWER-FIELD-DECIDED-BY-A-FIELD` (S, T1; two kinds of answer that built before are refused; thread `thr_4ky00812ss0jh`), `RT-NATIVE-LOOP-THAT-READS-TWICE-LOST-A-BUILD` (S, T1; ordinary code: a loop that reads twice built before and is refused; anchor `evt_4y2v1vsad2pmd`), verify-implementer. In review: `RT-NATIVE-BUILDS-LOST-AFTER-A-PERFORMED-CHOICE` (S, T1; two programs that built before are refused; thread `thr_49qm64y6jnsx2`), foundation-qa, `RT-NATIVE-BUFFER-OR-WRITE-AFTER-A-WRITE-IN-A-BUFFER` (S, T1; ordinary code; thread `thr_7ewr8msz80ssc`), foundation-qa. | `RT-NATIVE-INDEXED-MATCH-LENGTH-PARAMETER` (M, T1), `RT-NATIVE-DIVISION-BY-ZERO-DIAGNOSTIC` (S, T2), `RT-NATIVE-CAPACITY-EXHAUSTED-DIAGNOSTIC` (S, T1), then `RT-NATIVE-STACK-OVERFLOW-DIAGNOSTIC` (S, T2), `RT-NATIVE-LOCAL-RESPONSE-DRIVE-UNREACHED` (S, T1; code of the compiler that no known program reaches), `RT-NATIVE-REPEATED-INPUT-MATCH-GROWTH` (S, T1) | None |
| L3 | foundation | Components in dependency order for the driving apps (`docs/program/06-catalog-campaign.md` practical program); verified coreutils (operator 2026-12-11) | `RT-FS-CHANGE-OWNER` (S, T1; `chown`, `chgrp` and `cp -p`; one new right; anchor `evt_2v0vqs3jvnas6`), the Architect's ruling first, then foundation-implementer. In review: `CAT-COLLECTIONS-CONTAINS-IN-ITS-PLACE` (S, T2; functions of the catalog move to the module where they belong; thread `thr_3ngqmem8evzt8`), ergo-qa, `APP-KV-SERVICE-STARTS-FROM-A-LONG-LOG` (M, T1; the service cannot be restarted with a long log; thread `thr_sgyvvqzgkka1`), verify-qa. | `APP-KV-SERVICE-RUNS-NATIVELY` (M, T1; waits for three packages) | None |
| L3b | ergo | Practical client pair workloads: verified coreutils (operator 2026-12-11) with reuse and authoring findings | `APP-COREUTILS-INSTALL` (M, T2; copy files into place with a mode; thread `thr_557hw8cb6w33a`), ergo-implementer. In review: `APP-COREUTILS-LS-COLUMNS` (M, T2; the columns and colours of `ls`; thread `thr_2vxcd81dj2y53`), runtime-qa, `APP-COREUTILS-ID-OF-USERS-THAT-SHARE-A-NUMBER` (S, T2; thread `thr_5xawsg6tfz72g`), runtime-qa. | `APP-COREUTILS-DIRCOLORS` (S, T2; the colours of `ls` from a database; the patterns of the shell go into the catalog). New tools are literate `.ken.md` | None |
| Spec | spec enclave | Serves L1, L3, L3b and L1b contracts | None | None | None |

Down (operator 2026-12-06): kernel and doc rings, librarian. Research stays up.
