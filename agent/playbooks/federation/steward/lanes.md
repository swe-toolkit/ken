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
| L1 | runtime | Linux ABI program to its §6 exit (`docs/program/10-linux-abi-completion.md` §6: four exit programs run native) | `RT-NATIVE-CLOSURE-ARGUMENT-SPECIALIZATION-LOWERING` (SCRA landed `2b517c49e`; next walls `evt_43krq4nhpyq0`) | `RT-NATIVE-CLOSURE-ARGUMENT-PENDING-ADMISSION-OWNERSHIP` (line_service), `RT-NATIVE-SUPERSEDED-BODY-TEMPLATE-LEDGER` (supervisor) and `RT-NATIVE-CLOSURE-ARGUMENT-CARRIED-RECURSOR` (one-spec fixture), both AC-0 first (`evt_6x14nbkagdkqp`, `evt_13rrr4vzeqc5b`). Then `RT-NAT-NATIVE-ONE-REPRESENTATION` (frame after the CASL slices, `evt_4vqnsw0e5ktka`), exit native rows; let-RHS `match` dup (`evt_40abk3fyyg4b1`) | CASL respin to Architect stop-3 ruling C1-C4 (`evt_4261f3h6w33wc`), base `a9835feca` (`thr_7ck71nt8tgprv`); on landing kick PENDING-ADMISSION-OWNERSHIP |
| L1b | language | Linux ABI nodes that run alongside L1 (operator 2026-11-27) | `LANG-NATIVE-CARRIED-IH-BINDERFIELD-TRANSPORT` recut R2-prime, in-host lowering under a planner route authority (`evt_2awxhzz81qq94`), foundation-implementer on loan | `LANG-NATIVE-CARRIED-IH-BINDERFIELD-BC`, re-sized from R2 item 5. Draft follow-up `KERNEL-FIELD-DOMAIN-SORT-IN-TELESCOPE` (fail-closed) | `f119811e3` routed (`evt_5kekg0px35s2a`, PR #6024); on landing release BC to the language ring (`thr_10ew9qzaym9sp`) |
| L1b | verify | Native-build exit prerequisites on the Verify ring | `RT-NAT-EVAL-BINARY` (binary Nat in the evaluator; AC-0 `evt_4vqnsw0e5ktka`, transport `evt_6kb5acqznjh0`; elaborator test migration authorized `evt_6qj6zbsghyjbf`) | `LANG-NATIVE-CARRIED-IH-SCRUTINEE-REFUSAL` after R2-prime (ruling `evt_3s9qpaswhvqng`; both edit `carried_recursor.rs`); FULL_JOBS pin `evt_75p4b7wygwq4p`; publisher-gate probes 9a, 9b, 11b | `8d2391d6c` QA approved (`evt_11nnbqqhs42hj`), Architect exact-tip review, then Decision and route; PQ CI timing gate `evt_75g409fy9wwhz` (`thr_2qt5eptz0sscg`) |
| L3 | foundation | Components in dependency order for the driving apps (`docs/program/06-catalog-campaign.md` practical program); verified coreutils `wc`, `head`, `sort`, `uniq` (operator 2026-12-11) | `CAT-DATA-TEXT-TAIL-FIELDS` (kicked `evt_jxctg23a7ffm`, base `4f277678c`) | `LANG-KENFMT-TUPLE-ITEM-APPLICATION-LAYOUT` (`evt_4szjvht7r9822`) | TAIL-FIELDS `08f5f11c4` publishing (PR #6022); on landing kick KENFMT-TUPLE with a new root anchor; serialize `ci-read-sets.tsv` editors |
| L3b | ergo | Practical client pair workloads: verified coreutils (operator 2026-12-11) with reuse and authoring findings | `APP-COREUTILS-SORT-UNIQ` `1892826a9` routed behind TAIL-FIELDS (`evt_34df9vrhan31s`) | `APP-COREUTILS-TAIL-CUT` (framed; after SORT-UNIQ and TAIL-FIELDS land). Duplicate glue left sits in exit programs, held to the exit | On SORT-UNIQ landing, kick TAIL-CUT with a new root anchor |
| Spec | spec enclave | Serves L3 and L3b package contracts | `SPEC-DATA-TEXT-TAIL-FIELDS` AC-2 `fe2927447` (CV approved `evt_fkbw4kf3xgr`; spec-leader owns Architect review and Decision) | Contracts for the Ergo clients as their frames need them | Route AC-2 on its Decision |

Seats down by operator direction (2026-12-06): kernel ring, doc ring,
librarian. Research is required (2026-12-08). Build slots: 2 at `-j4`.
