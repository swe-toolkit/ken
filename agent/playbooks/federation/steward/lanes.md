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
| L1 | runtime | Linux ABI program to its §6 exit (`docs/program/10-linux-abi-completion.md` §6: four exit programs run native) | `RT-NATIVE-SUPERVISOR-CARRIER-TRANSFER-CAPACITY` (§1a 5; entry 5 `evt_570vg9fnkbq4k`, calls.rs:1744; slot-binder probe `evt_1288j3sb8ahcf`, then arm C, then close) | `RT-NAT-NATIVE-ONE-REPRESENTATION` | Implementer on the slot-binder probe (no repair); Architect rules (A) extraction or (B) new mechanism; next Research trigger at 6 |
| L1b | language | Linux ABI nodes that run alongside L1 (operator 2026-11-27) | None: ring released | None: no language-owned wall known on line_service's path (Architect `evt_1eaz1wahbzn16`) | Frame only from a measured non-runtime first error |
| L1b | verify | Native-build exit prerequisites on the Verify ring; CI capacity (operator 2026-12-13) | `RT-NATIVE-RECURSIVE-INVOCATION-TEMPLATE-BINDING` `f352b7d60` (routed, PR 6089), then `RT-NATIVE-TREE-MIRROR-PERFORMED-SCRUTINEE-DIRECT` `23099b21b` | None framed | On the TB landing, rebase TREE-MIRROR onto it; QA, Architect exact tip, fresh Decision |
| L3 | foundation | Components in dependency order for the driving apps (`docs/program/06-catalog-campaign.md` practical program); verified coreutils (operator 2026-12-11) | `CAT-DATA-TEXT-FOLD` (kicked `evt_29qmsd9xj7ggr`); `CAT-DATA-BINARY-BASE64` `016de8d29` routed | `CAT-PROTOCOL-ENCODING-HOST-OCTET` (Architect carry `evt_4kf5razsb5ksx`; on the CKSUM landing, after FOLD; Architect AC-0 first) | Ring builds the fold package; lieutenant lands B64 |
| L3b | ergo | Practical client pair workloads: verified coreutils (operator 2026-12-11) with reuse and authoring findings | `APP-COREUTILS-CKSUM-CRC32B` (respin to `from_host`, Architect `evt_1f900yp8en5yv`), then `APP-COREUTILS-BASE64` (kick on the B64 landing) | `APP-COREUTILS-FOLD` after the fold package; tsort over `Algorithm.Graphs.Dependency` needs no new package | JOIN `06d994f7a` and NL `7159c3b9f` queued |
| Spec | spec enclave | Serves L3 and L3b package contracts | `SPEC-DATA-TEXT-FOLD` (AC-1 landed `53e355a97`; AC-2 seed `03c18b25d` routed `evt_3h3f3f4aa59d0`) | `SPEC-DATA-TEXT-EXPAND` (framed; kick when the fold AC-2 seed lands) | Lieutenant lands the AC-2 seed; then compact the ring and kick |

Seats down by operator direction (2026-12-06): kernel ring, doc ring,
librarian. Research is required (2026-12-08). Build slots: 2 at `-j4`.
