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
| L1 | runtime | Linux ABI program to its §6 exit (`docs/program/10-linux-abi-completion.md` §6: four exit programs run native) | `RT-NATIVE-BRACKET-NESTED-OUTCOME-MATCH` (`thr_7zp112w5gz6p7`; respin `323b873d6` in Architect delta review) | EC B r2 `bf6634902`, then C r1 `7ff102252`, then `RT-NATIVE-COMPOSED-DISCHARGE-VERIFY-GATE`, then the BB respin, then PENDING-CALL; `RT-NATIVE-BRACKETED-CLOCK-SLEEP-PARITY` after EC B/C (Arch D0 first) | NESTED rebases on BORROWED and the A+C respin as each lands (`core.rs`); EC B r2 rebases after NESTED lands |
| L1b | language | Linux ABI nodes that run alongside L1 (operator 2026-11-27) | `LANG-NESTED-LIFTED-IH-NATIVE-USE` A+C respin `a52eacc4d` in Language QA (`thr_5x40nrgng4et7`) | LIFTED-IH B and D rebase on A+C, then `LANG-NATIVE-NONTAIL-IH-RETURNING-CALL` (clauses 1-5 building, `thr_5phvxy3w748y5`), then `LANG-NATIVE-CARRIED-IH-BINDERFIELD-TRANSPORT` (Arch D0 first), then `RT-NATIVE-BUILD-DECISION-NORMALIZATION-COST` | A+C: QA, then Architect and a fresh Decision; refresh the union SHA if BORROWED lands first |
| L1b | verify | Native-build exit prerequisites on the Verify ring | `RT-NATIVE-BORROWED-LANE-CHECKED-TYPE` respin `f266a7d49` publishing (PR #5838) | `CI-GROUP-SCOPED-PR-RUNS` (operator 2026-12-09; Arch AC-0 first; kicked when BORROWED lands), then `RT-NATIVE-SOURCE-SELECTOR-BORROWED-PARITY` (after A+C lands), then `RT-NATIVE-CASE-SPLIT-FRAME-COMMUTE` (AC-0 `evt_akntdj1csq9f`) | SOURCE-SELECTOR waits on A+C; CASE-SPLIT branches from the BRACKET-BIND landing (`thr_7k6z3tf17pkxr`) |
| L3 | foundation | Practical client pair components in dependency order (`docs/program/06-catalog-campaign.md`): JSON text floats bridged to `Json` (HTTP/1.1, JSON text, record log landed) | `SPEC-JSON-TEXT-FLOAT-BRIDGE` `a8f9d58bf` publishing (`thr_6bj17efcwhznz`) | `LANG-KENFMT-PAREN-LET-IN-INDENT` (formatter vs capstone splay row; Arch AC-0 first); ordered map waits on a measured need | Operator: next L3 objective (fork posted) |
| L3b | ergo | Practical client pair workloads (`tree_verify`, then `kv_service` slices) with reuse and authoring findings | STREAM child respin (lemma hoist, Arch evt_1ks7xggfyxhd4; `thr_4p5tbqw78vdhv`); `RT-INTERP-LAZINESS-WITNESS` `d5ac743b` in review (`thr_2f8hj2xbgtsg8`) | `APP-KV-SERVICE-DURABLE` (with the spec 76 `octet_code` dedup), kicked when STREAM lands | None |
| Spec | spec enclave | Native libraries Stage 1 landed; serves L3 and L3b specs | None | Spec 76 `octet_code` amendment, staged for `APP-KV-SERVICE-DURABLE`; Stage 2 after the Linux ABI exit | None |

Seats down by operator direction (2026-12-06): kernel ring, doc ring,
librarian. Research is required (2026-12-08). Build slots: 2 at `-j4`.
