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
| L1 | runtime | Linux ABI program to its §6 exit (`docs/program/10-linux-abi-completion.md` §6: four exit programs run native) | `RT-NATIVE-STATIC-CLOSURE-RESPONSE-ARGUMENT` (lifts AGG slice 3's named refusal; build on AGG `2d2e50140`) | Let-RHS `match` dup (`evt_40abk3fyyg4b1`); draft `RT-NATIVE-STATIC-CLOSURE-VALUE-POSITION-BUILD` (not §6) | AGG slice 3 `2d2e50140` routed (`dec_2cy29ybrcz1ca`); Architect AC-0 on the new WP next; §1a AGG count 6 |
| L1b | language | Linux ABI nodes that run alongside L1 (operator 2026-11-27) | `LANG-NATIVE-CARRIED-IH-BINDERFIELD-TRANSPORT` recut R2, in-host lowering (anchor `evt_4vx8bd8tn7mh7`; ruling `evt_7twtmf7pprdwz`) | `LANG-NATIVE-CARRIED-IH-BINDERFIELD-BC`, re-sized from R2 item 5. Draft follow-up `KERNEL-FIELD-DOMAIN-SORT-IN-TELESCOPE` (fail-closed) | HELD: G3 stop `evt_6tqtc7fqwfasy` (px_live, key 1216); CARRIED-A at 3, research advisory then Architect recut (`evt_1m9kfe86qsyy9`); WIP `c2ccfd5c7` |
| L1b | verify | Native-build exit prerequisites on the Verify ring | `LANG-NATIVE-CARRIED-SCRUTINEE-PENDING-EXEC-EQ-RUN` planner refusal on `CheckedRecursiveInvocation` in a scrutinee (re-ruling `evt_hqmzzxm5jzwc`, G2 recut), ROUTED `bd02c0281` (`evt_1y7y8qj66fcj8`); DEAD-RECURSION approved `05806c364` (`dec_3mtkq1pes6dj2`) | FULL_JOBS pin `evt_75p4b7wygwq4p`; draft `LANG-NATIVE-CARRIED-RECURSIVE-SCRUTINEE-LOWERING` (after R2); `CI-KEN-CARGO-TMPDIR-OUTSIDE-CHECKOUT` (operator 2026-12-11), disjoint single source `evt_6ddcx5p97278e`; publisher-gate probes 9a, 9b, 11b | Conflicts with NONTAIL in `lowering/units.rs`: rebase after NONTAIL and IP `10b7743b2` land, QA the resolution delta (`evt_5hrf1qzvwemb3`) |
| L3 | foundation | Components in dependency order for the driving apps (`docs/program/06-catalog-campaign.md` practical program); verified coreutils `wc`, `head`, `sort`, `uniq` (operator 2026-12-11) | Routed, all four tools' components: ORD-BYTES `03a314a3b`, TEXT-LINES `a3ff42a86`, DEDUP `dc15f614b` (`dec_3wgmx2n9r688s`), MERGE-SORT rebase `a2bc0d35c` (`dec_2ay6m8mm0a029`) | Catalog child of `SPEC-DATA-TEXT-TAIL-FIELDS` (`tail`, `cut`) on its landing | Idle on landings; respin any red |
| L3b | ergo | Practical client pair workloads (`tree_verify`, then `kv_service` slices) with reuse and authoring findings | `APP-SYSTEM-IO-WRITE-BYTES-AT` respin exact `77280d756` (routed, PR #5975; `537b5063f` red, closed) | `APP-SYSTEM-IO-READ-RANGE-BOUNDED-FUEL` (Adversary `evt_1e8d8ebzwrdf3`); then the `wc` and `head` clients on Foundation's `CAT-DATA-TEXT-LINES` (coreutils, operator 2026-12-11). Duplicate glue left sits in exit programs, held to the exit | Kick BOUNDED-FUEL on landing |
| Spec | spec enclave | Serves L3 and L3b package contracts | `SPEC-DATA-TEXT-TAIL-FIELDS` AC-1 `d1feaec26` and AC-2 `fe2927447` routed (`dec_243ygfbay91re`) | Contracts for the Ergo `sort`/`uniq` clients as their frames need them | Idle on landings; Foundation `tail`/`cut` child framed on AC-2 landing |

Seats down by operator direction (2026-12-06): kernel ring, doc ring,
librarian. Research is required (2026-12-08). Build slots: 2 at `-j4`.
