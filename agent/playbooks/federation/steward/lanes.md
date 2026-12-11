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
| L1 | runtime | Linux ABI program to its §6 exit (`docs/program/10-linux-abi-completion.md` §6: four exit programs run native) | Slice 3 `RT-NATIVE-CLOSURE-ARGUMENT-AGGREGATE-FAMILY-OWNERSHIP` (anchor `evt_6e6vr4hkva1b7`), stacked on slice 2 `ad2f88872` (routed); widened to own the reader closure (`evt_3y83j2trwfxzq`); size L, no recut (`evt_1xjke9za39d5p`) | Let-RHS `match` dup (`evt_40abk3fyyg4b1`); draft `RT-NATIVE-STATIC-CLOSURE-VALUE-POSITION-BUILD` (not §6) | Implementer on the ruled closure plus `members` re-key and map census (`evt_6xhzk3x09s541`); §1a count 2 |
| L1b | language | Linux ABI nodes that run alongside L1 (operator 2026-11-27) | `LANG-NATIVE-NONTAIL-IH-RETURNING-CALL` recut A, exact `00c9aaf32` (`thr_5phvxy3w748y5`) | Split `evt_18r0xfexzb9b6`: `LANG-NATIVE-CARRIED-IH-BINDERFIELD-TRANSPORT` (slice A, M), then `LANG-NATIVE-CARRIED-IH-BINDERFIELD-BC` (L). Draft follow-up `KERNEL-FIELD-DOMAIN-SORT-IN-TELESCOPE` (fail-closed) | Exact-tip QA, then Architect |
| L1b | verify | Native-build exit prerequisites on the Verify ring | BRACKET-LET/CASE-SPLIT successor `add8551d8` (`e4eab9995` withdrawn red); `RT-NATIVE-STATIC-RESPONSE-INFEASIBLE-PRECEDENCE` (anchor `evt_6pxb9mnb3fcnw`), AC-0 ruled `evt_jw18pdj90e36`, builds on the successor's QA'd SHA | FULL_JOBS pin `evt_75p4b7wygwq4p` (after slice B lands), disjoint single source `evt_6ddcx5p97278e`; publisher-gate probes 9a, 9b, 11b | Successor at fresh exact-tip QA; PX10 race `b368ee76e` and BACKSTOP-FIT slice B `293d14ec1` with the lieutenant |
| L3 | foundation | Practical client pair components in dependency order (`docs/program/06-catalog-campaign.md`, practical roadmap; operator 2026-12-09) | None (CAT-JSON-NATURAL-DIGITS-DEPTH landed `501d7e818`) | Per operator fork | Operator fork open: ordered map, new driving app, or lend to Linux ABI exit |
| L3b | ergo | Practical client pair workloads (`tree_verify`, then `kv_service` slices) with reuse and authoring findings | `APP-SYSTEM-IO-WRITE-BYTES-AT` respin exact `77280d756` (routed, PR #5975; `537b5063f` red, closed) | `APP-SYSTEM-IO-READ-RANGE-BOUNDED-FUEL` (Adversary `evt_1e8d8ebzwrdf3`); then a second driving app (operator fork, L3). Duplicate glue left sits in exit programs, held to the exit | Kick BOUNDED-FUEL on landing |
| Spec | spec enclave | Native libraries Stage 1 landed; serves L3 and L3b specs | None (WIRE-TEXT-LITERAL spec child r3 landed `8aca70f1c`) | Spec for the next L3/L3b node that needs one | None queued; idle by design |

Seats down by operator direction (2026-12-06): kernel ring, doc ring,
librarian. Research is required (2026-12-08). Build slots: 2 at `-j4`.
