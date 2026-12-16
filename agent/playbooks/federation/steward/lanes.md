# Live lane roster

Current state only; the operator owns lanes, order and objectives. Hard limit
80 lines. Link git and WP threads, never copy; no standalone currency commits.

## Live roster direction (operative rulings, retained verbatim)

- **2026-08-22:** "playbook = stable discipline, this file = mutable roster."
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

- **2026-09-19:** "It is too slow. You need to streamline the process and focus
  on forward movement, not management."
- **2026-09-21, how to read L1 difficulty:** clearing ignored tests "is
  fundamentally about closing gaps left during initial implementation. Because
  these were left it is expected that at least some of the underlying issues
  are difficult ... and this difficulty could be indicative of fundamental
  weakness in the implementation and lead to restructuring."
- **2026-12-07, no census:** "yes, drop the census. This is not worth the
  effort. Rely on CI. stopping them now stops the waste. stop them now and
  don't do this again."

**Restructuring is admissible; difficulty is the signal.** Size it as a node.

## Authorized roster

**L1 Runtime, L1b Language (+ Verify), L3 Foundation, L3b Ergo.** **2026-12-05,
L3b:** "Once the CI changes have landed, let's open a second lane for catalog
work." **2026-11-22, L1b:** "Approved. Use the language ring." **2026-11-27,
L1b:** "Use L1b to handle any and all nodes in the linux ABI campaign nodes
that can run alongside L1." **2026-09-27, CI:** "keep the 20-job cap; fit CI
under it." **2026-10-22:** bracket chain "keep separate" (land link by link).
**2026-11-15, CI:** "sounds good. you have permission to change ci.yml as
above, or to delegate as you deem fit".

## Current state

| Lane | Ring | Objective | Active WP | Next WP | Blocker / next action |
|---|---|---|---|---|---|
| L1 | runtime | Linux ABI program to its §6 exit (`docs/program/10-linux-abi-completion.md` §6: four exit programs run native) | `RT-NATIVE-SUPERVISOR-CARRIER-TRANSFER-CAPACITY` closing on 7b-7d plus item B (`0b3c5e8c0`), AC-1 narrowed for the three bracket rows (7e D0 arm E2, Architect `evt_2jvpf0acxg0pw`) | `RT-NATIVE-BRACKET-SETTLEMENT-WORKER-ROUTE` (ready; D0 first), then `RT-NATIVE-GRAFTED-SPINE-SEED-RELATIVE-REACHABILITY` (ready; §1a 18 law, Architect `evt_42pp63ymp7m5x`) | CAPACITY `aa03eae78` routed (`evt_5hvha2tg3vcd3`); on its landing, amend and kick the worker route. FIXED-WIDTH `c17c3af95`: one-row `ci-read-sets.tsv` respin, then QA range, Architect, fresh Decision |
| L1b | language | Linux ABI nodes that run alongside L1 (operator 2026-11-27); elaborator gaps that block L3 | `LANG-DATAGRAM-RUNTIME-MATCH-CENSUS-CONS-BINDER` AC-0 (read-only on `ef0848ed6`) and `LANG-PARSER-NESTED-EXPR-STACK-DEPTH` (in language QA); `LANG-CATALOG-SOURCE-DEPTH-STACK-OVERFLOW` held on operator fork K1/K0 (`evt_7c3wvskkp3k47`) | `LANG-PARSER-ALL-FORMS-HEAP-STACK` (ready; after the parser WP) | IH-PRIMITIVE-SPINE `ef0848ed6` routed (`evt_1x5jy6zffzppk`); CENSUS AC-1 after its landing and the Architect's AC-0 ruling |
| L1b | verify | Native-build exit prerequisites on the Verify ring; CI capacity (operator 2026-12-13) | TREE-MIRROR respin `93ab41063` in Verify QA; `CI-TEST-KILL-AFTER-LOADER` AC-0 (Architect `evt_5xa8efd2k9hjz`) | `RT-NATIVE-READ-RANGE-SPENT-CONTINUATION-ARGUMENT` (ready; AC-0 log-only first) | TREE-MIRROR: QA, Architect, fresh Decision, then route; READ-RANGE rebases onto its landing |
| L3 | foundation | Components in dependency order for the driving apps (`docs/program/06-catalog-campaign.md` practical program); verified coreutils (operator 2026-12-11) | None: HOST-OCTET landed `fb5e6b3f3` | `CAT-VECTOR-FIN-DECEQ` (stopped at AC-0; waits for `LANG-INSTANCE-HEAD-INDEX-SORT`), then `CAT-DATA-TEXT-UNEXPAND` (on the EXPAND landing) | Idle by named blocker: EXPAND `a5ee4e773` and LANG `b75785d02` routed; on the LANG landing, FIN-DECEQ AC-0b |
| L3b | ergo | Practical client pair workloads: verified coreutils (operator 2026-12-11) with reuse and authoring findings | `APP-COREUTILS-FACTOR` `51f0cb832` routed (`evt_j2aebkk11kpp`); `APP-COREUTILS-TSORT` AC-1 waits for RT-INTERP `d499019f6` and `CAT-VECTOR-FIN-DECEQ` | `APP-COREUTILS-BASE64` `872ec416d` (on the B64 landing, AC-4), `APP-COREUTILS-EXPAND` (on the EXPAND landing), `APP-COREUTILS-BASE32` (on the BASE64 tool landing) | SUM `0fe97a128`, JOIN, NL, B64 and FOLD `7551b4cff` queued with the lieutenant |
| Spec | spec enclave | Serves L3 and L3b package contracts | `SPEC-DATA-BINARY-SHA256` AC-1 r3 `8b2f790f7` (kenfmt only, r2 shape) | SHA256 AC-2 seed `4b46fd048` (CV; after the AC-1 landing) | Held on `LANG-CATALOG-SOURCE-DEPTH-STACK-OVERFLOW` (operator fork K1/K0); then Architect identity re-vote and a fresh Decision |

Seats down by operator direction (2026-12-06): kernel ring, doc ring,
librarian. Research is required (2026-12-08). Build slots: 2 at `-j4`.
