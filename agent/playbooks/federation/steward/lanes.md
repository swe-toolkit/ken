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
| L1 | runtime | Linux ABI program to its §6 exit (`docs/program/10-linux-abi-completion.md` §6: four exit programs run native) | `RT-NATIVE-SUPERVISOR-CARRIER-TRANSFER-CAPACITY` (§1a 6; recut to step 7, per-instance plan view, Architect `evt_5gv5rwp6m516m`) | `RT-NAT-NATIVE-ONE-REPRESENTATION` | Step 7 on Architect `evt_3bk86vbbxn4vw` (§1a 8; Research at 9): Changes 1-2, coverage pin, B set/restore, M-a/b/c before P7. FIXED-WIDTH `c17c3af95` owes Architect review plus Decision |
| L1b | language | Linux ABI nodes that run alongside L1 (operator 2026-11-27); elaborator gaps that block L3 | `LANG-INSTANCE-HEAD-INDEX-SORT` (blocks `CAT-VECTOR-FIN-DECEQ`) | None: no language-owned wall known on line_service's path (Architect `evt_1eaz1wahbzn16`) | Architect AC-0 design ruling, then implement |
| L1b | verify | Native-build exit prerequisites on the Verify ring; CI capacity (operator 2026-12-13) | `RT-NATIVE-TREE-MIRROR-PERFORMED-SCRUTINEE-DIRECT` (rebasing `23099b21b` onto `832303f3d`) | `RT-NATIVE-RECURSIVE-INVOCATION-APP-ORDER` (Adversary `evt_5wnhd8dq1w03r`) | QA, Architect exact tip, fresh Decision; OPAQUE `a29a32182` publishing |
| L3 | foundation | Components in dependency order for the driving apps (`docs/program/06-catalog-campaign.md` practical program); verified coreutils (operator 2026-12-11) | `CAT-DATA-TEXT-EXPAND` (stopped, §1a 1; Architect `evt_5hdf1zak1eqjd`) | `CAT-VECTOR-FIN-DECEQ` (stopped at AC-0; waits for `LANG-INSTANCE-HEAD-INDEX-SORT`), then `CAT-PROTOCOL-ENCODING-HOST-OCTET` catalog part (on the CKSUM landing) | On the LAW-PREMISES landing, restart EXPAND at AC-0 (six-law skeleton, no postulate) |
| L3b | ergo | Practical client pair workloads: verified coreutils (operator 2026-12-11) with reuse and authoring findings | `RT-INTERP-DECEQ-LIST-CHECK-ALLOCATION` (AC-0 attribution; `ken run` aborts at 3.5 GiB, evt_a59n0e8ffc42), then `APP-COREUTILS-TSORT` AC-1 (also waits for `CAT-VECTOR-FIN-DECEQ`) | `APP-COREUTILS-BASE64` `872ec416d` staged-approved, holds for the B64 landing then AC-4 | JOIN, NL, B64, CKSUM and FOLD `7551b4cff` queued with the lieutenant |
| Spec | spec enclave | Serves L3 and L3b package contracts | `SPEC-DATA-TEXT-EXPAND-LAW-PREMISES` AC-1 (§80 per Architect `evt_5hdf1zak1eqjd`, base `98b60754c`) | `SPEC-DATA-TEXT-UNEXPAND` AC-1 (AC-0 met; rulings in `thr_27rpdde5wvrfk`), on the LAW-PREMISES landing | Exact-tip Architect review, Decision, route |

Seats down by operator direction (2026-12-06): kernel ring, doc ring,
librarian. Research is required (2026-12-08). Build slots: 2 at `-j4`.
