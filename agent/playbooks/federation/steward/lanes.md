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
| L1 | runtime | Linux ABI program to its §6 exit (`docs/program/10-linux-abi-completion.md` §6: four exit programs run native) | `RT-NATIVE-CLOSURE-ARGUMENT-PENDING-ADMISSION-OWNERSHIP` respin onto C4 `417b4e76b` (`06a021e4d` withdrawn, `evt_5j8eqw4ckp4k9`); combined tip measures line_service's next stop (`evt_1eaz1wahbzn16`) | `RT-NATIVE-SUPERSEDED-BODY-TEMPLATE-LEDGER` (supervisor; base = PA respin; AC-0 vs C4 `evt_3h8hn955me1h6`), then `RT-NAT-NATIVE-ONE-REPRESENTATION` (frame after CASL, `evt_4vqnsw0e5ktka`); let-RHS `match` dup (`evt_40abk3fyyg4b1`) | Respin -> runtime QA -> Architect -> Decision -> route behind C4 |
| L1b | language | Linux ABI nodes that run alongside L1 (operator 2026-11-27) | `RT-NATIVE-CLOSURE-ARGUMENT-WORKER-DISPOSITION` (CASL C4) routed `417b4e76b` (`dec_1k5e0n6g09wx6`); `KERNEL-FIELD-DOMAIN-SORT-IN-TELESCOPE` publishing `8cfd6faf4` | None: no language-owned wall known on line_service's path (Architect `evt_1eaz1wahbzn16`) | Frame from the PA-on-C4 combined-tip first error if it returns to the Architect as non-runtime |
| L1b | verify | Native-build exit prerequisites on the Verify ring; CI capacity (operator 2026-12-13) | `RT-NATIVE-NAT-RECURSION-HOSTIO-COPRODUCT` (kicked `evt_5x97hejc9gft4`; re-measure first); `LANG-NATIVE-CARRIED-RECURSIVE-SCRUTINEE-LOWERING` routed `8f220214d` (`dec_70kstpderxkaz`) | Answer kind for non-scalar InvocationReturn answers (LOWERING residual) only if a measured defect names it | Re-measure s23/cnth/s21, then AC-0 |
| L3 | foundation | Components in dependency order for the driving apps (`docs/program/06-catalog-campaign.md` practical program); verified coreutils `wc`, `head`, `sort`, `uniq` (operator 2026-12-11) | `LANG-KENFMT-PAREN-GAP-COMMENT-LOSS` (AC-0 `evt_6xrnsnf7nj8yv`; scope (A) guard `evt_6vzwanz562zb0`) | `CAT-DATA-TEXT-TRANSLATE` (waits on `SPEC-DATA-TEXT-TRANSLATE`), then `LANG-KENFMT-INTERIOR-COMMENT-LOSS` | Build; release the CAT frame when the spec contract lands |
| L3b | ergo | Practical client pair workloads: verified coreutils (operator 2026-12-11) with reuse and authoring findings | `APP-COREUTILS-TAIL-CUT` `562b3bafe` publishing; `CI-RUN-FRESHNESS-AND-SPEC-SCOPE` landed `dbc3e35ff` | `APP-COREUTILS-TR` (framed; waits on `CAT-DATA-TEXT-TRANSLATE`) | Compact the ring on landings; idles until the CAT frame lands |
| Spec | spec enclave | Serves L3 and L3b package contracts | `SPEC-DATA-TEXT-TRANSLATE` (kicked `evt_64b68rq0xphnh`; TAIL-FIELDS AC-2 landed `b1610ccd6`) | Contracts for the Ergo clients as their frames need them | Architect AC-0, then authoring, CV, Decision, route |

Seats down by operator direction (2026-12-06): kernel ring, doc ring,
librarian. Research is required (2026-12-08). Build slots: 2 at `-j4`.
