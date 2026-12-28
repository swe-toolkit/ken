---
id: RT-INTERP-ONE-ROOT-PER-CAPABILITY
title: "ken run keeps a new revocation node for every file operation that carries a capability: a program with many such operations grows without bound"
status: merged
owner: foundation
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "ergo-implementer evt_273sdn48x7b9g, measuring tail -F. Steward-framed 2026-12-27."
---

# One capability, one root node

## Objective

In `ken run`, the run's `RevocationDomain` does not grow with the number of file
operations.

## Fixed inputs

- **Where:** `crates/ken-interp/src/eval.rs` calls `CapabilityGrantV1::mint_root`
  for each host operation whose argument is a capability, with the one domain of
  the run. Nothing in `crates/ken-host/src/revocation_v1.rs` removes a node.
- **Memory, measured** with a counting allocator on `tail -F` with one file: between
  look 200 and look 2,000 one block of 131,072 octets appears, which is 4,096 nodes
  of 32 octets. `tail -f`, which makes no such operation, does not have it.
- **Time, from reading:** `RevocationDomain::node` searches the list from the front,
  and the node just made is the last. So n operations do work in the order of n
  squared. Measured (`evt_3kbqyvyk759fz`): small. One operation at 20,000 costs 1.08
  times one at 200; a debug run reaches a factor of 2 at some 300,000 operations.
- **The native starter** mints one root (`object_linker_packaging.rs`, from reading),
  so this is the interpreter's own difference.
- No Ken program can revoke or attenuate a capability itself. Host tests can.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Where the root of a capability is kept, what
  makes two values the same capability, and why a revocation still reaches exactly
  what ADR 0022 says it reaches.
- **AC-1.** A row: a program that asks for the metadata of one path 200 and 20,000
  times holds the same number of nodes, counted in the domain.
- **AC-2.** The handoff gives the time of one operation at 200 and at 20,000, before
  and after. This is a report without a limit: the base meets any sensible one.
- **AC-3.** The landed revocation tests of `ken-host` and `ken-interp` stay green
  without a change to what they claim.
- **AC-4.** The allowance for these nodes in the `-F` row of `tail` and the sentence
  in its page are removed, if `APP-COREUTILS-TAIL-FOLLOW` has landed. CI is green.

## Stop

- It needs a change to ADR 0022, to the trace of an effect, or to the kernel.

Checks: 2 fired: the interpreter's production call of `mint_root` is one; the others
in `eval.rs` are in tests. 3 fired: no open package names it. 9 fired: `-f` and `-F`
differ in the operation by path, and only `-F` has the block.
