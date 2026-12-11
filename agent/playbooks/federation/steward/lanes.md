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
| L1 | runtime | Linux ABI program to its §6 exit (`docs/program/10-linux-abi-completion.md` §6: four exit programs run native) | Slice 3 `RT-NATIVE-CLOSURE-ARGUMENT-AGGREGATE-FAMILY-OWNERSHIP` (anchor `evt_6e6vr4hkva1b7`), stacked on slice 2 `ad2f88872` (routed); widened to own the reader closure (`evt_3y83j2trwfxzq`); size L, no recut (`evt_1xjke9za39d5p`) | Draft `RT-NATIVE-STATIC-CLOSURE-RESPONSE-ARGUMENT` (§6; lifts slice 3's named refusal); Let-RHS `match` dup (`evt_40abk3fyyg4b1`); draft `RT-NATIVE-STATIC-CLOSURE-VALUE-POSITION-BUILD` (not §6) | Stop 6 ruled `evt_3hd1fep6a14a5` (Research `evt_3ha8kce06fwn0`): refuse static closure response arguments by name (items R1-R4), finish Stop A items 7-8; checkpoint `842e00a56` on `7035971e3`; §1a count 6 |
| L1b | language | Linux ABI nodes that run alongside L1 (operator 2026-11-27) | `LANG-NATIVE-NONTAIL-IH-RETURNING-CALL` recut A, exact `00c9aaf32` (`thr_5phvxy3w748y5`) | Split `evt_18r0xfexzb9b6`: `LANG-NATIVE-CARRIED-IH-BINDERFIELD-TRANSPORT` (slice A, M), then `LANG-NATIVE-CARRIED-IH-BINDERFIELD-BC` (L). Draft follow-up `KERNEL-FIELD-DOMAIN-SORT-IN-TELESCOPE` (fail-closed) | Approved `evt_5c4s8f0t6dg32` (QA `evt_2yt3wacz1y88v`); Decision `dec_6wrb5ry2er9gg`; publishes serially after BRACKET-LET (shared `continuations.rs`) |
| L1b | verify | Native-build exit prerequisites on the Verify ring | `RT-NATIVE-STATIC-RESPONSE-INFEASIBLE-PRECEDENCE` (anchor `evt_6pxb9mnb3fcnw`), successor `8d52fbc3` on `7035971e3` | `RT-NATIVE-BRACKET-BODY-STATIC-ARM-DEAD-RECURSION` (Adversary F1 `evt_k83v66jn55x8`, AC-0 Architect); then FULL_JOBS pin `evt_75p4b7wygwq4p`; `CI-KEN-CARGO-TMPDIR-OUTSIDE-CHECKOUT` (operator 2026-12-11), disjoint single source `evt_6ddcx5p97278e`; publisher-gate probes 9a, 9b, 11b | INFEASIBLE-PRECEDENCE at exact-tip Verify QA, union with main's issue path owed (BACKSTOP-FIT landed `afd48ca30`) |
| L3 | foundation | Components in dependency order for the driving apps (`docs/program/06-catalog-campaign.md` practical program); verified coreutils `wc`, `head`, `sort`, `uniq` (operator 2026-12-11) | `CAT-CLASSES-ORD-BYTES` (`sort` line order; anchor `evt_qv96v9nddxsy`, AC-0 `evt_3vq93919qr8t9`) | `CAT-SORTING-MERGE-SORT` (framed; release on spec `d75a65872` landing) | ORD-BYTES `03a314a3b` QA and Architect approved (`evt_469ev3ywa3p8n`); Decision, then route |
| L3b | ergo | Practical client pair workloads (`tree_verify`, then `kv_service` slices) with reuse and authoring findings | `APP-SYSTEM-IO-WRITE-BYTES-AT` respin exact `77280d756` (routed, PR #5975; `537b5063f` red, closed) | `APP-SYSTEM-IO-READ-RANGE-BOUNDED-FUEL` (Adversary `evt_1e8d8ebzwrdf3`); then `wc` and `head` on the catalog child of `SPEC-DATA-TEXT-LINES` (coreutils, operator 2026-12-11). Duplicate glue left sits in exit programs, held to the exit | Kick BOUNDED-FUEL on landing |
| Spec | spec enclave | Serves L3 and L3b package contracts | `SPEC-DATA-TEXT-LINES` (`wc`, `head`; anchor `evt_1zv69yreev07a`; AC-0 `evt_13a8hx5cfk8qv`, five laws) | Laws 4-5 of merge sort (`merge_all_agrees`, `dedup_sorted` for `uniq`) | Author drafting; `SPEC-SORTING-MERGE-SORT` `d75a65872` routed |

Seats down by operator direction (2026-12-06): kernel ring, doc ring,
librarian. Research is required (2026-12-08). Build slots: 2 at `-j4`.
