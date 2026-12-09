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
| L1 | runtime | Linux ABI program to its §6 exit (`docs/program/10-linux-abi-completion.md` §6: four exit programs run native) | `RT-NATIVE-EVENT-COUNTER-TIMER-PARITY` B r2 rebased `01ad57d24` (`thr_7k6z3tf17pkxr`) | C r1 `7ff102252`, then `RT-NATIVE-COMPOSED-DISCHARGE-VERIFY-GATE`, then `RT-NATIVE-NESTED-BRACKET-CONTINUATION-SHAPES` (Arch AC-0 first), then the BB respin, then PENDING-CALL; `RT-NATIVE-BRACKETED-CLOCK-SLEEP-PARITY` after EC B/C (Arch D0 first) | B r2: Runtime QA, Architect, Decision, then route |
| L1b | language | Linux ABI nodes that run alongside L1 (operator 2026-11-27) | `LANG-NESTED-LIFTED-IH-NATIVE-USE` B/D `d1723568c` routed, publishing (`thr_5x40nrgng4et7`) | `LANG-NATIVE-NONTAIL-IH-RETURNING-CALL` (`thr_5phvxy3w748y5`, `24e4b9234`), then `LANG-NATIVE-CARRIED-IH-BINDERFIELD-TRANSPORT` (Arch D0 first), then `RT-NATIVE-BUILD-DECISION-NORMALIZATION-COST` | B/D landing releases the NONTAIL rebase |
| L1b | verify | Native-build exit prerequisites on the Verify ring | `CI-GROUP-SCOPED-PR-RUNS` (`thr_6s5dfr1xs9j7t`; 81748e2d0 red at M5 and withdrawn; respin under Architect ruling `evt_10h9f7yhyjd72`) | `RT-NATIVE-SOURCE-SELECTOR-BORROWED-PARITY`, then `RT-NATIVE-CASE-SPLIT-FRAME-COMMUTE` (AC-0 `evt_akntdj1csq9f`) | Respin with per-job-kind local audit rc; a third M5 red calls Research |
| L3 | foundation | Practical client pair components in dependency order (`docs/program/06-catalog-campaign.md`, practical roadmap; operator 2026-12-09) | `SPEC-PROTOCOL-HTTP1-ROUTING` catalog child `dc7fc0b1e` (`thr_7p55899xsvnpp`; QA blocked on Route test stack margin) | `SPEC-DATA-JSON-BODY-DECODE` (typed kv_service PUT body; Arch AC-0 first) | Respin for the stack margin, then rebase over DURABLE (kv_service.ken) and targeted re-QA |
| L3b | ergo | Practical client pair workloads (`tree_verify`, then `kv_service` slices) with reuse and authoring findings | `APP-KV-SERVICE-DURABLE` `d25a7409b` routed (`thr_73zfe4axbe6e8`) | `APP-SERVICE-LIFECYCLE-CHUNKED-SEND` (file_service replies over 2 KiB get no reply; spec 76 send sentence) | Landing releases CHUNKED-SEND |
| Spec | spec enclave | Native libraries Stage 1 landed; serves L3 and L3b specs | None (ROUTING section 75 §2 and spec 76 landed or carried in DURABLE) | JSON body decode contract for `SPEC-DATA-JSON-BODY-DECODE`; Stage 2 after the Linux ABI exit | None |

Seats down by operator direction (2026-12-06): kernel ring, doc ring,
librarian. Research is required (2026-12-08). Build slots: 2 at `-j4`.
