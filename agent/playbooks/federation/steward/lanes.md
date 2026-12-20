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
| L1 | runtime | Linux ABI program to its §6 exit (`docs/program/10-linux-abi-completion.md` §6: four exit programs run native) | `RT-NATIVE-BRACKET-DEAD-CLOSURE-ARGUMENT-COPY` (M, T1; anchor `evt_594npwdz9fdng`; recut to per-worker executability after M2 `evt_4f7ezrbxggc36`). CHECKED-IH `d0b4e3844`, GRAFTED-SPINE `96bf20abb` and ROOT-OPEN `60ea09a4d` routed | `RT-NATIVE-BRACKET-CONTINUATION-CONSTANT-STACK` (M, T1; Adversary `evt_zstqabhenyt4`: bracket loop SIGSEGV at 1413 iterations; Architect AC-0) | DEAD-CLOSURE building (R2 withdrawn; LIVE from emitted instructions); words-peak carry folds into the next capacity-profile WP (`evt_37sz3myjyv9sy`) |
| L1b | language | Linux ABI nodes that run alongside L1 (operator 2026-11-22, 2026-11-27); elaborator gaps that block L3 | `LANG-DATAGRAM-HOST-COMPUTATION-ARGUMENT` (M, T1; anchor `evt_1k0j5177sek83`; R6 accepted `evt_5rvc1n0q6913r`; evaluator row asserts native/interpreter parity `evt_10v4hg9wcy11r`; QA on new tip). BINDER, RESOLVE, CONVOY, MODULE-TEMPORAL routed | `LANG-RECURSIVE-CALLEE-MULTI-ROOT-SEGMENT` (M, T1; datagram template-45 split; Architect AC-0), then `LANG-NAT-DECIMAL-LITERAL-KERNEL-MISMATCH`, `LANG-KENFMT-ARROW-CHAIN-SPINE-REBUILD` (S, T2), `LANG-ELAB-INSTANCE-HEAD-ARITY-PANIC`, `LANG-KENFMT-CANONICAL-OUTPUT-FAILS-SPLAY-GATE`, `LANG-KENFMT-NESTED-MATCH-SCRUTINEE`; `LANG-ELAB-KERNEL-BACKED-NESTING-DEPTH` held (`evt_7cfm3vw7334yb`) | Sequential ring: release the next WP only after the active one routes |
| L1b | verify | Native-build exit prerequisites on the Verify ring; CI capacity (operator 2026-12-13) | `RT-IR-EVALUATOR-CALL-ARGUMENT-ORDER` (M, T2; Architect residual `evt_10v4hg9wcy11r`; AC-0 consumer census first). `CI-SHARD-WALL-BALANCE` respin on basis 50599092850 with no speed correction (Architect `evt_bwqssfxxrjhe`, AC-1 `evt_7t8sm2tz24tnw`); draft-PR publish under merge hold, verify-qa reads that run, Steward confirms the merge. READ-RANGE `22879ffdb` at publisher M5 stop (shard 4 red; verify-leader attributes, priority); SPENT-CONT `986cf0de6` held on it (`thr_3561zabp33np0`) | `RT-NATIVE-READ-RANGE-BOUNDARY-CARRIER-PRIMITIVE-OPERAND` (M, T2), `RT-NATIVE-CLOSURE-ARGUMENT-STATIC-RUN-ASSEMBLY` (L), `RT-NATIVE-TREE-MIRROR-K-CAPTURE-STATIC-SOURCE` (L), `RT-NATIVE-INT-TO-UINT64-RAW-CARRIED-OPERAND` (M, T2) | None |
| L3 | foundation | Components in dependency order for the driving apps (`docs/program/06-catalog-campaign.md` practical program); verified coreutils (operator 2026-12-11) | `CAT-DATA-TEXT-EXPAND-TAB-COST` `71232285b` routed (`evt_74cfxj6thp2k0`). WHOLE-FILE-READ `4b6b7a446` and BASE64 `ea3826612` routed. `CAT-SYSTEM-IO-READ-RANGE-FAILED-STATE` `18306cbf6` parked until READ-RANGE lands | `CAT-SYSTEM-IO-FILE-UNREADABLE-REASON` (M, T2; Architect `evt_12g26bgrnf1qc`): kick from main when WHOLE-FILE-READ lands | Ring idle until WHOLE-FILE-READ lands |
| L3b | ergo | Practical client pair workloads: verified coreutils (operator 2026-12-11) with reuse and authoring findings | `APP-COREUTILS-TIMEOUT` (M, T2; kicked from `d5f3bc507` `evt_31zy2m63myxkb`). BASE64 `14e3660ad` routed. TSORT-DIAGNOSTICS `4f05b561d`, SHELL-ESCAPE `86c8a48f6` routed (lands right after ROOT-OPEN); FACTOR `c96ac6648`, SLEEP, EXPAND routed; `APP-COREUTILS-CAT` `093d0b6a5` stopped on READ-RANGE-FAILED-STATE | `APP-COREUTILS-BASE32` on BASE64 landing, then numfmt (client of HUMAN-SIZE; owns the `Int` to `BinNat` adapter). New tools are literate `.ken.md` | None |
| Spec | spec enclave | Serves L3 and L3b package contracts | `SPEC-DATA-HUMAN-SIZE-SCALE` (L, T1; anchor `evt_7db24me4yeqb9`, thread `thr_3g14fcmdshqje`; AC-0 `evt_2tbxnhpxgqjcx`, carrier `evt_6np8kreaa6p0d`: shared `Data.Numeric.Binary` then `Data.Text.HumanSize`, feasibility gate first). TAB-COST routed | The contract the next cycle-4 filesystem or process tool needs | None |

Seats down by operator direction (2026-12-06): kernel ring, doc ring,
librarian. Research is required (2026-12-08). Build slots: 2 at `-j4`.
