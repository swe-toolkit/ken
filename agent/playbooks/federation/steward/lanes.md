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
| L1 | runtime | Linux ABI program to its §6 exit (`docs/program/10-linux-abi-completion.md` §6: four exit programs run native) | `RT-NATIVE-CLOSURE-NEST-WITH-A-DIRECT-HOST-CALL` (S, T1; a nested resource is refused; it holds the Boolean package; thread `thr_715zbew7knv0h`), `c23d84bd2`: Architect approved, runtime-qa; runtime-implementer adds one row. `RT-NATIVE-STRING-FROM-A-LIST-ELEMENT` (S, T1; `datagram_probe` stops there; thread `thr_2grq19w1befyw`), ruled (`evt_15e51cbransbj`), runtime-implementer after it. `RT-NATIVE-CALL-IN-A-DEAD-BRANCH` (S, T1), approved, in `wp/L1-UNION-12-r4`. `RT-NATIVE-CARRIED-ANSWER-AT-A-RESPONSE-OWNER` (S, T1; one directory read in a bracket is refused; thread `thr_7e2jbxzj98fpj`), approved, in `wp/L1-UNION-13` | `RT-NATIVE-CODE-AFTER-BRANCH-COPIED` (L, T1), `RT-NATIVE-ANSWERS-KEPT-UNTIL-EXIT` (M, T1; a native program holds every octet it has read) after EFFECT-TRACE, `RT-NATIVE-RECURSIVE-FUNCTION-FRAME` (S, T1) after ARGUMENT-EVALUATED-ONCE, only if that leaves it needed | None |
| L1b | language | Linux ABI nodes that run alongside L1 (operator 2026-11-22, 2026-11-27); elaborator gaps that block L3 | `LANG-NATIVE-BIND-FUNCTION-PARAMETER-CALL` (S, T1; file loops; `tree_mirror` needs it; thread `thr_2s07senfv5vqd`) and `LANG-NATIVE-HANDED-ON-STEP-PERFORMED-EARLY` (M, T1; wrong output; thread `thr_1qqtwaej3rthm`), one candidate, `2c4c20be9`: Architect approved, language-qa. `LANG-NATIVE-ARGUMENT-EVALUATED-ONCE` (M, T1; `base64` builds, then crashes at 18 octets; thread `thr_7qvbdpc7akh0n`), ruled, language-implementer | `RT-NATIVE-RECURSIVE-ANSWER-ENDS-IN-BRACKET` (M, T1; ordinary code: a loop that finishes by opening a resource) after LEFT-NESTED, `LANG-NESTED-ARM-OBLIGATION-AND-PREMISE` (M, T1), `LANG-NESTED-PATTERN-REFINED-RESULT` (S, T1), `LANG-NATIVE-NESTED-PATTERN-UNREAD-RESULT` (S, T1; a false fault in ordinary code), `LANG-NESTED-MATCH-CALL-SCRUTINEE-GOAL` (M, T1), `RT-NATIVE-CALL-ANSWER-CHOSEN-BY-RUNTIME-LIST` (M, T1; ordinary code), `RT-NATIVE-PERFORMED-CALL-BESIDE-BRACKET-ARM` (M, T1; `cat`'s first refusal), `LANG-NATIVE-HOST-CLOSURE-FORMAL-PASSED-ON` (S, T1), `LANG-NATIVE-PURE-RECURSIVE-CALL-COUNTED-AS-IO` (S, T1; `printf`'s first refusal), `RT-NATIVE-RECURSIVE-RESULT-SHARED` (S, T1), `RT-NATIVE-PLANNER-REPEATED-WORK` (M, T2) with `RT-CHECKED-PACKAGE-VALIDATE-ONCE` (S, T2) after WC-BUILD, `LANG-NATIVE-DEPENDENT-MOTIVE-ERASED-PREMISE` (M, T1), `RT-NATIVE-BRACKET-BODY-LEFT-NESTED-BRANCH` (M, T1), then `LANG-NATIVE-PROOF-LAMBDA-MATCH-ARM` (M, T1), `LANG-RECURSIVE-CALLEE-ENDPOINT-CALLER-TELESCOPE` (S, T1), `LANG-NATIVE-TYPE-HEAD-DECODER-DESYNC` (S, T2), `LANG-PURE-FUNCTION-TAKES-EFFECT-BY-NAME` (S, T2; a pure function named `write` is refused), `LANG-ELAB-TYPE-ASCRIPTION-NOT-ENFORCED` (S, T2), `LANG-KENFMT-ARROW-CHAIN-SPINE-REBUILD` (S, T2), `LANG-ELAB-INSTANCE-HEAD-ARITY-PANIC`, `LANG-KENFMT-CANONICAL-OUTPUT-FAILS-SPLAY-GATE`, `LANG-KENFMT-NESTED-MATCH-SCRUTINEE`, `LANG-INDEX-CONVOY-COMPOUND-INDEX-PARAMETER` (S, T1; a one-line match is refused), `LANG-INDEX-CONVOY-DEPENDENT-INDEX-REFUTATION`, `LANG-INDEX-CONVOY-LARGE-INDEX-FAMILY`, `LANG-LET-VALUE-CERTIFICATE-SEARCH`, `LANG-LET-BARE-TYPE-PARAMETER-UNIVERSE`, `KERNEL-CAST-STUCK-PARAMETER-PAYLOAD-INDEX` (S, T1); `LANG-ELAB-KERNEL-BACKED-NESTING-DEPTH` held (`evt_7cfm3vw7334yb`) | None |
| L1b | verify | Native-build exit prerequisites on the Verify ring; CI capacity (operator 2026-12-13) | `RT-NATIVE-SELECTED-CONSTANT-CONTAINER-RECURSION` (M, T1; a regression: programs that built are refused; thread `thr_j00hg395ad5x`), approved, in `wp/L1-UNION-12-r4`; it also closes `RT-NATIVE-LIFTED-RESULT-BUILDS-MALFORMED-EXIT`. `RT-NATIVE-SECOND-NONBLOCKING-ACCEPT-TRAPS` (S, T1; rows only, `main` cures the trap; thread `thr_2d7pytm28y5gy`), verify-implementer runs them, then verify-qa. `RT-NATIVE-NESTED-PATTERN-BEFORE-A-FIELD` (S, T1; ordinary code; thread `thr_2ys6xhg83vk8v`), Architect approved, verify-qa in `wp/L1-UNION-13`. `RT-NATIVE-LIST-HEAD-FROM-CARRIED-LIST` (S, T1; every one-byte helper is refused; thread `thr_r4v1hy7h5hac`), the same. `RT-NATIVE-MUTUAL-RECURSION-ONE-ORIENTED-MEMBER` (S, T1; `tree_mirror` stops there next; thread `thr_18cm62nw1e3rj`), the same. `RT-NATIVE-NESTED-RESULT-LET-FAULT-DROPPED` (S, T1; a lost fault; thread `thr_2jzd8jv5ngn01`), ruled (`evt_2q5m9phdh7ey`), then `RT-NATIVE-RECURSION-OVER-A-LIST-OF-PAIRS-OF-ITSELF` (M, T1; `tree_mirror` stops there next; anchor `evt_7ggkg6eec4r9k`), both verify-implementer | `RT-NATIVE-SAME-OPERATION-IN-ITS-OWN-ARM` (S, T1; an operation repeated in the arm of the first is refused, or builds and then traps), `RT-NATIVE-CHOSEN-ACTION-THEN-RECURSIVE-CALL` (M, T1; a program builds and then traps), `RT-NATIVE-NESTED-BRACKET-DECLARATION-CALL` (S, T1; an ordinary nested bracket is refused), `RT-NATIVE-ARM-BRACKET-THEN-MORE-WORK` (M, T1; ordinary code: a resource used in one arm, with work after it, is refused), `RT-NATIVE-FREEZE-WRITE-THEN-RECURSION` (S, T1; octets taken from a buffer, one step, then a loop), `RT-NATIVE-INDEXED-MATCH-LENGTH-PARAMETER` (M, T1), `RT-NATIVE-DIVISION-BY-ZERO-DIAGNOSTIC` (S, T2), `RT-NATIVE-CAPACITY-EXHAUSTED-DIAGNOSTIC` (S, T2), then `RT-NATIVE-STACK-OVERFLOW-DIAGNOSTIC` (S, T2), `RT-NATIVE-REPEATED-INPUT-MATCH-GROWTH` (S, T1) | None |
| L3 | foundation | Components in dependency order for the driving apps (`docs/program/06-catalog-campaign.md` practical program); verified coreutils (operator 2026-12-11) | `LANG-PRELUDE-BOOL-OPERATIONS-DERIVED` (M, T1; `ken run` stops on ordinary Boolean code), approved; in `wp/L1-UNION-13`. One stack on it, `wp/L3-INTERP-UNION`, by foundation-implementer: `RT-INTERP-TYPE-ARGUMENT-FAULTS` (S, T1; `ken run` stops where native prints the answer; thread `thr_34aa8enarca71`), foundation-qa; `RT-INTERP-CONSTANT-EVALUATED-ONCE` (S, T1; thread `thr_70wd4j9e4ncwb`) and `RT-PAIR-UNREAD-HALF-FAULT-SKIPPED` (S, T1; thread `thr_1h2sffpk92kb7`), language-qa; foundation-implementer tests the change that the Architect asked for (`evt_7psax7ff5e61v`); `RT-INTERP-BOOL-ONE-FORM` (S, T1; thread `thr_7zsn7jy8pvsek`), foundation-qa. `CAT-SYSTEM-IO-FOLD-STDIN` (M, T2; thread `thr_2pc2gm062geb9`), approved, in `wp/L1-UNION-12-r4`. `RT-FS-LINK-READ-IO-ERROR` (S, T1; `rm -f` hides an I/O error; thread `thr_3rp3qhcna67hs`) and `RT-FS-READ-OF-A-REMOVED-DIRECTORY` (S, T1; thread `thr_6p8455n63v7a0`), approved, in `wp/L1-UNION-12-r4` | `RT-FS-OPEN-AN-EXISTING-FILE-TO-WRITE` (S, T1; `cp` fails where GNU writes; `truncate -c`) after TYPE-ARGUMENT-FAULTS, `CAT-DATA-BINARY-BYTES-JOIN` (S, T2; ten files copy one function), `RT-FS-METADATA-OF-AN-OPEN-FILE` (S, T1; `cp` and `split` cannot check the file they hold), `RT-INTERP-EQUATION-SIDE-FAULTS` (S, T1) after TYPE-ARGUMENT-FAULTS, `RT-FS-CHANGE-MODE-OF-THE-ENTRY` (S, T1; `chmod -R` can be sent through a link) after CHMOD, `CAT-DATA-COLLECTIONS-REVERSE-CONSTANT-STACK` (M, T2) | None |
| L3b | ergo | Practical client pair workloads: verified coreutils (operator 2026-12-11) with reuse and authoring findings | `APP-COREUTILS-RM-VANISHED-DIRECTORY` (S, T2; `rm` can remove a tree that GNU keeps; thread `thr_1kaa2pfxk7d13`), `ae1d62f32`: Architect approved, ergo-qa. `APP-COREUTILS-RMDIR` (S, T2; cycle 12, filesystem; thread `thr_dr6f391xetd2`), `b2b3b1c71`: Architect approved, ergo-qa. `APP-COREUTILS-YES` (S, T2; cycle 12, process; thread `thr_7c0y3k62qdprs`), then `RT-NATIVE-EFFECT-TRACE-KEPT-WITHOUT-OBSERVER` (S, T2; a native program keeps a record of all it writes; anchor `evt_5az0csz5h5mns`), both ergo-implementer. `APP-COREUTILS-SHARED-INPUT-LOOP` (M, T2; thread `thr_6jk8tdra56b4f`), approved, in `wp/L1-UNION-12-r4`. `CAT-PROCESS-ENVIRONMENT-LOOKUP` (S, T2; thread `thr_6mtr6kgk9vcs1`), `e19f5fca1`, and `APP-COREUTILS-PWD` (S, T2; cycle 11, process; thread `thr_thdn5r2n3nvq`), `be6899971`: Architect approved, runtime-qa. `APP-COREUTILS-LS-HEAD-SPLIT-DIFFERENCES` (S, T2), approved, in `wp/L1-UNION-12-r4`. `APP-COREUTILS-CHMOD-TWO-DIFFERENCES` (S, T2; thread `thr_7hajcntx1fp98`), `5e4e00128`: Architect approved, ergo-qa. `RT-NATIVE-ENVIRONMENT-ENTRY-SHAPES` (S, T2; thread `thr_7pnnrrhtfek5q`), ergo-implementer makes four changes (`evt_5bvx0fxmry006`), then verify-qa. `APP-COREUTILS-BASENC` (M, T2; cycle 11, text; thread `thr_31ajtcxy1sx09`), `078a472c3`: ergo-qa after FOLD-STDIN, then the Architect. | `APP-COREUTILS-CP-LINK-OUT-OF-THE-SOURCE` (S, T2; two differences from GNU), then `APP-COREUTILS-PR` (M, T2; cycle 12, text). New tools are literate `.ken.md` | None |
| Spec | spec enclave | Serves L3, L3b and L1b contracts | None | None | None |

Down (operator 2026-12-06): kernel and doc rings, librarian. Research stays up.
