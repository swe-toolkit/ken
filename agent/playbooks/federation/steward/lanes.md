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
| L1 | runtime | Linux ABI program to its §6 exit (`docs/program/10-linux-abi-completion.md` §6: four exit programs run native) | `RT-NATIVE-SUPERVISOR-CARRIER-TRANSFER-CAPACITY` (§1a 6; recut to step 7, per-instance plan view, Architect `evt_5gv5rwp6m516m`) | `RT-NAT-NATIVE-ONE-REPRESENTATION` | §1a 13 (next trigger 15). Instance fix accepted at WIP `100db66e8` (`evt_1ddb6p5b09kyx`); entry 13 is the response consumer at core.rs:6960 refusing a spliced K worker. P8 log and the `Lowered::Closure` consumer census, then the Architect rules the fix. FIXED-WIDTH `c17c3af95` withdrawn for a missing `ci-read-sets.tsv` row (`evt_5jm3swn3pyp0a`): one-row child respin, then QA range, Architect, fresh Decision |
| L1b | language | Linux ABI nodes that run alongside L1 (operator 2026-11-27); elaborator gaps that block L3 | `LANG-CONVOY-DEPENDENT-MOTIVE-ROWS` (pins for the landed CONVOY arms; kicked `evt_6xwykh23rfq33`) | `LANG-DATAGRAM-MAIN-CHECKED-WRITE-COST` (writing `main` exceeds 314 s) | DATAGRAM AC-1 `6f4fbd3e1` and LANG `b75785d02` routed |
| L1b | verify | Native-build exit prerequisites on the Verify ring; CI capacity (operator 2026-12-13) | `RT-NATIVE-READ-RANGE-RECURSIVE-TEMPLATE-ENDPOINTS` (tree_mirror's next refusal at `readRange`'s doubling self-calls) | None framed | AC-0 re-measures on TREE-MIRROR `cbc166382` + APP-ORDER `60fcba162` (both routed; local merge until landed), then Architect rules |
| L3 | foundation | Components in dependency order for the driving apps (`docs/program/06-catalog-campaign.md` practical program); verified coreutils (operator 2026-12-11) | `CAT-PROTOCOL-ENCODING-HOST-OCTET` catalog part (released `evt_70jzpyzqfdjtf` on the CKSUM landing `101aa1428`) | `CAT-VECTOR-FIN-DECEQ` (stopped at AC-0; waits for `LANG-INSTANCE-HEAD-INDEX-SORT`), then `CAT-DATA-TEXT-UNEXPAND` (on the EXPAND landing) | HOST-OCTET `15cfb6898` and EXPAND `a5ee4e773` routed; on the LANG landing, FIN-DECEQ AC-0b |
| L3b | ergo | Practical client pair workloads: verified coreutils (operator 2026-12-11) with reuse and authoring findings | `APP-COREUTILS-SUM` (released on the SUM landing `90aefb8ea`); RT-INTERP `d499019f6` routed, then `APP-COREUTILS-TSORT` AC-1 (also waits for `CAT-VECTOR-FIN-DECEQ`) | `APP-COREUTILS-BASE64` `872ec416d` (on the B64 landing, AC-4), `APP-COREUTILS-EXPAND` (on the EXPAND landing), `APP-COREUTILS-BASE32` (on the BASE64 tool landing); `APP-COREUTILS-FACTOR` ready now, after SUM | SUM `0fe97a128` routed; FACTOR kicks on this bundle's landing. JOIN, NL, B64 and FOLD `7551b4cff` queued with the lieutenant |
| Spec | spec enclave | Serves L3 and L3b package contracts | `SPEC-FILESYSTEM-PATH-BASENAME-DIRNAME` (kicked `evt_5hhg8n9cdn9vc`; AC-0 Architect) | None framed | BASENAME AC-1 `fa19a49df` routed; AC-2 seed (four twins) next. FACTOR AC-2 `594daf5c7` routed; BASE32 AC-2 seed owed |

Seats down by operator direction (2026-12-06): kernel ring, doc ring,
librarian. Research is required (2026-12-08). Build slots: 2 at `-j4`.
