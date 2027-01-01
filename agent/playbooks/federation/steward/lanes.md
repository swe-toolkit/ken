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
it." **2026-12-30, CI:** "concur with recs on CI changes for the use of libraries."
**2026-11-15, CI:** "sounds good. you have permission to change ci.yml as above,
or to delegate as you deem fit". **2026-12-18, L3b:** "Interleave the effort on
coreutils by cycling across these 4 categories": breadth from text, filesystem,
process, then one landed tool for depth, "selecting one for feature-parity with
the original" (2026-12-22): one tool, never shared adoption (2026-12-31: the option reader is an exception, and what the review of that day found, "uses of catalog packages, either packages we have already implemented or ones that we should implement"); "simultaneously a practical program, a
demo, and a search for weakenesses in the language or compiler." Then: "the
examples should be in the same literate .ken.md style as the catalog."
**2026-12-23:** a native build is not part of a tool's parity. **2026-12-31, proofs:** "schedule the host model and cat proofs, and include proofs in the coreutils program in addition to breadth and GNU equivalence." **2026-12-30:** "yes, the coreutils tools should be able to run as root." And: "Being able to open absolute paths is a requirement for the language to be fit for its purpose."

## Current state

| Lane | Ring | Objective | Active WP | Next WP | Blocker / next action |
|---|---|---|---|---|---|
| L1 | runtime | The Linux ABI program is complete (`docs/program/10-linux-abi-completion.md` §6). Now: separate library compilation, operator 2026-12-29: "Proceed with filling the library gaps, except for the last one" (shared libraries, calls from C); then "defer C-callable library functions until after linux ABI 2", with repairs of native builds beside it. **2026-12-31:** "concur, clear the common native refusals before linux ABI 2": the 16 coreutils refused on that day build and equal `ken run`, or the rare causes left are listed for the operator; then the Linux ABI II plan goes to them | `LANG-NATIVE-ARGUMENT-OF-AN-ARM-HAS-TWO-NAMES` (S, T1; ordinary code: three vectors of one length, a match on one of them and a bracket in an arm do not build; thread `thr_2c42x9b1q32tg`), runtime-implementer. In review: `LANG-NATIVE-ONE-FOLD-UNDOES-THE-REPAIR-OF-ANOTHER` (thread `thr_sn5vj6vz4965`). | `LANG-NATIVE-A-REFUSED-FORM-HAS-A-WAY-BACK` (M, T1; ordinary code: two forms that built before are refused), `RT-NATIVE-CHILDREN-RESULTS-SHARED` (S, T1; ordinary code: a list of children that is matched twice doubles the work at each level), `LANG-NATIVE-PROOF-NAMES-A-RESULT-GROWS-THE-BUILD` (S, T1; a proof in an answer makes the build slower with each level), `RT-NATIVE-PLANNER-LISTS-ALL-CALLS-AGAIN` (S, T1; `sort` spends eight minutes there), `LANG-NATIVE-REST-OF-THE-WORK-COMPUTED-BEFORE-THE-STEP` (M, T1; `shuf` stops there) | None |
| L1b | language | Linux ABI nodes that run alongside L1 (operator 2026-11-22, 2026-11-27); elaborator gaps that block L3 | `LANG-NATIVE-FUNCTION-PARAMETER-PARTLY-APPLIED-OR-MOVED` (S, T1; ordinary code: a function parameter handed on partly applied, or in another place; thread `thr_2m1r6wes0ea85`), language-implementer. | `LANG-EFFECT-ROW-AN-INSTANCE-HEAD-HIDES-ITS-EFFECT` (S, T1; an action is lost without an error when only the head of an instance names its effect; thread `thr_5k7v7yxr8jkwk`), `LANG-CLASS-READ-COPIES-THE-ENVIRONMENT` (S, T2; checking is slow beside a class with an effect), `LANG-EFFECT-ROW-A-LET-IGNORES-ITS-WRITTEN-TYPE` (S, T1; a `let` with its type written is refused), `LANG-NATIVE-RECURSIVE-FUNCTION-ANSWERS-A-FUNCTION` (S, T1; `sort` and `factor` stop there), `LANG-HOST-MODEL-LOADED-ON-DEMAND` (S, T1; every start of `ken` pays for the laws of the host model), `LANG-NATIVE-FUNCTION-IN-ONE-CONSTRUCTOR-DATA-IN-ANOTHER` (S, T1; ordinary code: an option is an operand or a function on the settings; `uniq` stops there), `LANG-NESTED-PATTERN-ANSWER-OF-A-PARAMETER-TYPE` (S, T1; ordinary code: a pair pattern is refused in a function for every type), `LANG-NATIVE-FUNCTIONS-IN-A-LIST-MADE-AT-RUN-TIME` (M, T1; one writer for each open file; `tee` stops there), `LANG-RECURSIVE-RESULT-FOR-A-FUNCTION-FIELD` (S, T1; ordinary code: a function cannot recurse into an action), `LANG-NATIVE-CONSTRUCTOR-VALUES-THAT-USE-EACH-OTHER` (S, T1; ordinary code: 24 names that hold constructor values do not build), `LANG-NATIVE-NAMES-INSIDE-AN-ARGUMENT` (S, T1; ordinary code: 24 names inside an argument do not build), `LANG-NATIVE-CHOSEN-RECORD-TAKEN-APART-FIRST` (S, T1; ordinary code: a handler taken out in front of a loop), `LANG-NATIVE-PARTIAL-CALL-IN-A-LET` (S, T1; a native program ends without its answer), `LANG-NATIVE-PROOF-ABOUT-A-COMPUTED-NUMBER` (S, T1; a build does not end), `LANG-NATIVE-REFUSAL-DOUBLES-WITH-EACH-PROJECTION` (S, T2; a refusal can take minutes), `LANG-NATIVE-KEPT-RECORD-HAS-NO-TYPE` (S, T2; a build without the optimizer panics), `LANG-SCOPE-BOUNDARY-DEPENDENCY-ORDER` (L, T1; ordinary code: a function cannot call a later one when a `record` or a `class` stands between them), `LANG-NESTED-MATCH-CARRIES-EVIDENCE-NOBODY-ASKS-FOR` (S, T1; a match inside a match is refused with a message about positivity), `LANG-NATIVE-BIND-OVER-A-LISTED-RESULT` (S, T1), `LANG-NATIVE-FOLD-OVER-A-RESULT` (S, T1), `LANG-NATIVE-RESULT-USED-TWICE-IN-A-FOLD` (S, T1; a maximum over a tree is refused), `LANG-NESTED-RESULT-OF-A-CONTAINER-WITH-THE-TREE-TWICE` (S, T1; ordinary code: `recursive result for` a tree in a pair of trees is refused), `LANG-FOLD-OVER-A-CONTAINER-THAT-HOLDS-PAIRS-IN-A-CONTAINER` (S, T1; a tree with pairs in a container in its container is refused), `LANG-EFFECT-ESCAPE-NAMES-ITS-CALL` (S, T2; an error says `<unknown>` for a call), `RT-NATIVE-TAIL-CALL-MATCH-REPEATED-SCAN` (S, T2; three repeated searches in a build), `LANG-NATIVE-NESTED-PATTERN-SPLIT-BEFORE-ITS-OWN-FIELD` (S, T1; ordinary code: a nested pattern is refused), `RT-NATIVE-BRACKET-ARM-BESIDE-A-LOOP` (S, T1; ordinary code: open one file, or loop over the operands), `LANG-NATIVE-NESTED-PATTERN-ARM-UNDER-A-BIND` (S, T1; ordinary code: a match on the first three operands is refused), `LANG-NATIVE-LOOP-IGNORES-ITS-STEP` (S, T1), `LANG-NATIVE-DECLARATION-CALLED-IN-A-STORED-FUNCTION` (M, T1), `RT-NATIVE-RECURSIVE-ANSWER-ENDS-IN-BRACKET` (M, T1; ordinary code: a loop that finishes by opening a resource), `LANG-NESTED-ARM-OBLIGATION-AND-PREMISE` (M, T1), `LANG-NESTED-PATTERN-REFINED-RESULT` (S, T1), `LANG-NATIVE-NESTED-PATTERN-UNREAD-RESULT` (S, T1; a false fault in ordinary code), `LANG-NESTED-MATCH-CALL-SCRUTINEE-GOAL` (M, T1), `RT-NATIVE-CALL-ANSWER-CHOSEN-BY-RUNTIME-LIST` (M, T1; ordinary code), `LANG-NATIVE-PROOF-LAMBDA-MATCH-ARM` (M, T1), `LANG-RECURSIVE-CALLEE-ENDPOINT-CALLER-TELESCOPE` (S, T1), `LANG-NATIVE-TYPE-HEAD-DECODER-DESYNC` (S, T2), `LANG-PURE-FUNCTION-TAKES-EFFECT-BY-NAME` (S, T2; a pure function named `write` is refused), `LANG-ELAB-TYPE-ASCRIPTION-NOT-ENFORCED` (S, T2), `LANG-KENFMT-ARROW-CHAIN-SPINE-REBUILD` (S, T2), `LANG-ELAB-INSTANCE-HEAD-ARITY-PANIC`, `LANG-KENFMT-CANONICAL-OUTPUT-FAILS-SPLAY-GATE`, `LANG-KENFMT-NESTED-MATCH-SCRUTINEE`, `LANG-INDEX-CONVOY-COMPOUND-INDEX-PARAMETER` (S, T1; a one-line match is refused), `LANG-INDEX-CONVOY-DEPENDENT-INDEX-REFUTATION`, `LANG-INDEX-CONVOY-LARGE-INDEX-FAMILY`, `LANG-LET-VALUE-CERTIFICATE-SEARCH`, `LANG-LET-BARE-TYPE-PARAMETER-UNIVERSE`, `KERNEL-CAST-STUCK-PARAMETER-PAYLOAD-INDEX` (S, T1); `LANG-ELAB-KERNEL-BACKED-NESTING-DEPTH` held (`evt_7cfm3vw7334yb`) | None |
| L1b | verify | Native-build repairs on the Verify ring; CI capacity (operator 2026-12-13) | `RT-NATIVE-CAPACITY-EXHAUSTED-DIAGNOSTIC` (S, T1; ordinary code: `tail` ends with 1 and prints nothing when it keeps more than 16,000 octets; thread `thr_7w7qb376gbqmx`), verify-implementer. | `LANG-NATIVE-PERFORMING-HELPER-WRITTEN-OUT-AT-EVERY-CALL` (M, T1; `dd` does not finish its build), `RT-RUN-PROGRAM-OPENS-THE-INTERPRETERS-PIPES` (S, T1; `cp f /dev/fd/4` ends with 0 and the copy is lost), `RT-NATIVE-LOOP-OVER-BLOCKS-OF-DD` (M, T1), `RT-NATIVE-ANSWER-OF-BYTES-AT-KEPT-AS-DATA` (S, T1; ordinary code: the octet that a program looked up cannot be kept in a list), `RT-NATIVE-A-CALLEE-WITH-TWO-ROOTS` (S, T1; ordinary code: a loop that folds two trees or performs two steps in a round is refused), `RT-NATIVE-STORED-CHOICE-BESIDE-TWO-RESOURCES` (S, T1; an action that is only stored stops the build of the others), `RT-NATIVE-INDEXED-MATCH-LENGTH-PARAMETER` (S, T1; three forms are left), `RT-NATIVE-STACK-OVERFLOW-DIAGNOSTIC` (S, T2), `RT-NATIVE-LOCAL-RESPONSE-DRIVE-UNREACHED` (S, T1; code of the compiler that no known program reaches), `RT-NATIVE-REPEATED-INPUT-MATCH-GROWTH` (S, T1), `CI-FEWER-BUILDS-AND-REPEATED-CHECKS` (M, T1; after the library packages) | None |
| L3 | foundation | Components in dependency order for the driving apps (`docs/program/06-catalog-campaign.md` practical program); verified coreutils (operator 2026-12-11) | `CAT-SYSTEM-IO-OPERAND-SOURCE` (M, T1; one way to read an operand; thread `thr_3ng3rf71zhn3v`), foundation-implementer. In review: `CAT-HOST-MODEL` (thread `thr_4xnkdgntxm7xj`), `LANG-HOST-ANSWERS-DESCRIBED` (thread `thr_2csnzcgzeadt2`). | `LANG-NATIVE-DATA-THAT-HOLDS-ITS-OWN-TYPE-AND-A-FUNCTION` (S, T1; a command with its subcommands) | None |
| L3b | ergo | Practical client pair workloads: verified coreutils (operator 2026-12-11) with reuse and authoring findings | `APP-COREUTILS-ONE-OPTION-READER` (L, T2; 46 tools, in batches; each page takes messages and numbers from the catalog too; thread `thr_3wsbmag4mgfgd`), ergo-implementer. Batch 1 in review, batch 2 in work. Operator 2026-12-31: "yes, schedule it ahead of the next parity tool". | Beside the batches: `APP-COREUTILS-CAT-IS-PROVED` (M, T1), then `APP-COREUTILS-PROOFS-FOR-THE-TOOLS-AT-PARITY` (L, T1; nine tools). After them: `APP-COREUTILS-ONE-BASE-CODEC` (M, T1), `APP-COREUTILS-FILE-KIND-FROM-ONE-PLACE` (M, T1), `APP-COREUTILS-PIECES-THAT-BELONG-IN-THE-CATALOG` (M, T2). `APP-COREUTILS-TIMEOUT-WAKES-A-STOPPED-COMMAND` (S, T1; `timeout 2` never ends if its command is stopped) goes with the batch that opens that page. Then: the next landed tool to feature parity (operator 2026-12-22). New tools are literate `.ken.md` | None |
| Spec | spec enclave | Serves L1, L3, L3b and L1b contracts | None | None | None |

Down (operator 2026-12-06): kernel and doc rings, librarian. Research stays up.
