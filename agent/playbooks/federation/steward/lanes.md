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

**Restructuring is admissible; difficulty is the signal.** A minimal correct
repair still wins when the structure says so; the Steward sizes a
restructuring as its own node, never a separate report node.

## Authorized roster

**L1 Runtime, L1b Language (+ Verify), L3 Foundation, L3b Ergo.**
**2026-12-05, L3b:** "Once the CI changes have landed, let's open a second
lane for catalog work." **2026-11-22, L1b:** "Approved. Use the language
ring." **2026-11-27, L1b:** "Use L1b to handle any and all nodes in the linux
ABI campaign nodes that can run alongside L1." **2026-09-27, CI:** "keep the
20-job cap; fit CI under it." **2026-10-22:** bracket chain "keep separate"
(land link by link). **2026-11-15, CI:** "sounds good. you have permission to
change ci.yml as above, or to delegate as you deem fit". Completed-sequencing
rulings are in git history of this file.

## Current state

| Lane | Ring | Objective | Active WP | Next WP | Blocker / next action |
|---|---|---|---|---|---|
| L1 | runtime | Linux ABI program to its §6 exit (`docs/program/10-linux-abi-completion.md` §6: four exit programs run native) | `RT-NATIVE-BRACKET-RELEASE-DIRECT-CALL-CAPTURE` (census, re-kick `evt_8v4hwwszqpvv`) | THAW `9d98229e5` Runtime QA after the census | Runtime leader drives the census |
| L1b | language | Linux ABI nodes that run alongside L1 (operator 2026-11-27) | `RT-NATIVE-BRACKET-SETTLEMENT-REENTRY-EDGE` (L, T1; re-kick `evt_7604qkwk4re05`) | Language QA handoff | host_bind census, then QA |
| L1b | verify | Native-build exit prerequisites on the Verify ring | `RT-NATIVE-RECURSIVE-MARKER-TWO-ARM` (M; re-kick `evt_6gjzkz8g1ccv6`) | Native-build time repair, not framed | AC-2 corpus in progress |
| L3 | foundation | Practical client pair components in dependency order (`docs/program/06-catalog-campaign.md`): varint and length framing, CRC-32, record log, HTTP/1.1, JSON text codec, JSON floats | `SPEC-ENCODING-LENGTH-FRAMING` (M, T1; anchor `evt_6snmqg2mb5hzm`) | `SPEC-ENCODING-BOUNDED-DECODE` (M, T1; Architect residual `evt_1t8gm89zxrtn6`), then CRC-32 | AC-0 passed `evt_1t8gm89zxrtn6`; Spec AC-1 next; Foundation holds for the catalog child |
| L3b | ergo | Practical client pair workloads (`tree_verify`, then `kv_service` slices) with reuse and authoring findings | `APP-TREE-VERIFY` respin union onto `754b5482a` (`evt_6wqmnp45q7qpf`) | `SPEC-PROTOCOL-HTTP1-MESSAGE-FRAMING` (L, T1; AC-0 passed on main; AC-1 revision in review `thr_371wpys4wscgq`); then `kv_service` slice 1, in memory, over HTTP and the JSON text codec | Ergo resolves the union, then QA, Architect and Decision; Librarian notification owed on landing (seat down) |
| Spec | spec enclave | Native libraries Stage 1 landed; serves L3 and L3b specs | none | Stage 2 (`RT-NATIVE-LIBRARY-EMIT`, `LANG-NATIVE-LIBRARY-CHECKED-IMPORT`) after the Linux ABI exit | Spec-author shared by L3, L3b, Spec |

Seats down by operator direction (2026-12-06): kernel ring, doc ring,
librarian, research. Two build slots at `-j4` (`KEN_BUILD_SLOTS=2`).
