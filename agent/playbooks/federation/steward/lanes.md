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
| L1 | runtime | Linux ABI program to its §6 exit (`docs/program/10-linux-abi-completion.md` §6: four exit programs run native) | `RT-NATIVE-BRACKET-REGION-IN-DIRECT-STYLE-HOST-COMPUTATION` correction 1 (`thr_200aa3yteh61w`; D0' ruling `evt_5g3vdtgkk4ebk`; §1a 2) | `RT-NATIVE-BRACKETED-CLOCK-SLEEP-PARITY` (Arch D0 first) | Build, exact-tip QA with M1-M3, Architect, Decision |
| L1b | language | Linux ABI nodes that run alongside L1 (operator 2026-11-27) | `RT-NATIVE-BUILD-DECISION-NORMALIZATION-COST` `cb21039a1` at QA (`thr_6az3ej0rvgrxr`); `LANG-NESTED-INDUCTIVE-DEPENDENT-MATCH-OUTER-SCOPE` test-only respin (M5 red: fixture imports a stripped catalog module, `evt_78rtx7rbqkjtm`) | `RT-INTERP-NESTED-ELIM-OPEN-MOTIVE` (after RT-INTERP lands; D0 `evt_7vkbc33ey56d3`, `thr_2pktxet7wpthx`), then `LANG-NATIVE-NONTAIL-IH-RETURNING-CALL` (`thr_5phvxy3w748y5`), then `LANG-NATIVE-CARRIED-IH-BINDERFIELD-TRANSPORT` (Arch D0 first). Draft follow-up `KERNEL-FIELD-DOMAIN-SORT-IN-TELESCOPE` (fail-closed) | NORMALIZATION-COST QA, Architect, Decision; OUTER-SCOPE respin, QA, Architect, Decision |
| L1b | verify | Native-build exit prerequisites on the Verify ring | `CI-GROUP-SCOPED-PR-RUNS` respin of `88e676213` (M5 red: real-strace reap rows fail on the hosted strace, `evt_4kwd5c0nakan3`; `thr_6s5dfr1xs9j7t`) | `RT-NATIVE-BRACKET-BIND-PERFORMED-SCRUTINEE` respin (`9ca0d7f16`; rebase and re-QA), then `RT-NATIVE-SOURCE-SELECTOR-BORROWED-PARITY`, then `RT-NATIVE-CASE-SPLIT-FRAME-COMMUTE` (AC-0 `evt_akntdj1csq9f`) | Respin, QA, Architect, Decision. On landing route DOC-629 `9ba9db3cd` and kick the BB respin |
| L3 | foundation | Practical client pair components in dependency order (`docs/program/06-catalog-campaign.md`, practical roadmap; operator 2026-12-09) | `SPEC-DATA-JSON-BODY-ENCODE` AC-2 respin of `91a97530d` (M5 red: formatter corpus on `JsonMembers.ken.md` fence 15, `evt_5a76xxb4ck21s`; `thr_1kvxf5fzeakm9`); `CAT-OCTETS-EQ-LIST-LAWS` stacked on it | `CAT-JSON-NATURAL-DIGITS-DEPTH` (test-only row, AC-0 `evt_4s5qb092nar1k`; after CAT-OCTETS and RT-INTERP) | ENCODE respin, QA, Architect, Decision |
| L3b | ergo | Practical client pair workloads (`tree_verify`, then `kv_service` slices) with reuse and authoring findings | `RT-INTERP-CONSTANT-STACK-RECURSION` `71221c53c` routed (`dec_2340855yd933f`; `thr_7y9478nfb1t4n`; `APP-SERVICE-WIRE-TO-HOST-STACK` closes as subsumed if its AC-1/AC-2 are green after it lands) | `APP-SERVICE-HTTP1-STATUS-REPLY` (AC-0 `evt_4w187dxr0xrhp`; spec child landed `dff9139bf`; waits on RT-INTERP) | Lieutenant publishes; landing releases the WIRE check and HTTP1 |
| Spec | spec enclave | Native libraries Stage 1 landed; serves L3 and L3b specs | `CAT-OCTETS-EQ-LIST-LAWS` spec 73 + seed child `ff7cf6434` routed (`dec_3nk8an0qn4zk3`) | Spec for the next L3/L3b node that needs one | None queued; idle by design |

Seats down by operator direction (2026-12-06): kernel ring, doc ring,
librarian. Research is required (2026-12-08). Build slots: 2 at `-j4`.
