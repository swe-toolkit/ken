---
id: PX11-NATIVE-RESOLVER-PARITY
title: "Spec 38 §1.13.3's injected resolver runs only on the host and interpreter lanes: a native build of a program that calls resolve_name fails with N0001 because ResolveName is a represented unavailable lane, while every other PX11 socket operation is NativeTested. Make ResolveName NativeTested, with the native runner reading the declared table once at grant time and returning the same addresses, errors and order as the interpreter"
status: active
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [PX11-INJECTED-RESOLVER]
blocks: []
github: null
origin: "docs/program/10-linux-abi-completion.md §4 PX11 (operator-COMMITTED): an injected resolver capability. PX11-INJECTED-RESOLVER left native lowering to L1 (its Scope). Lanes L1 order: after datagram and option parity, native parity for L1b's resolver. Operator 2026-10-30: \"Order the linux ABI campaign as you see fit.\" Steward-filed per COORDINATION section 2."
---

# The injected resolver runs natively

## Objective

A natively built program that declares `Resolve Table "<path>"` and calls
`resolve_name` builds, runs, and returns exactly what the interpreter
returns for the same table and name: the same addresses in the same order,
and the same typed error for each refusal. `ResolveName` becomes
`NativeTested`.

## Settled inputs (main `885723be5`; anchors re-checked at release)

- **The refusal today.** Spec 38 §1.13.3 (`38-ffi-io.md:2097`) marks the
  operation `RepresentedUnavailable` (`:2099`); its native refusal
  paragraph (`:2176`) gives `N0001`, `LoweringCause::Fragment`, effect
  `FSOp.2049`. The §1.13 PX11 status block (`:1576`) says the resolver
  "remains interpreter-only".
- **The host operation exists.** `HostOpV1::ResolveName = 0x0801`
  (`ken-host/src/effect_v1.rs:117`); the ABI catalog row is `unavailable`
  (`effect_abi_v1.catalog:145`); `ResolveNameRequestV1` is attested at
  `abi_v1.rs:453-457` but has no execution arm. `ResolverTableV1`
  (`ken-host/src/lib.rs:65`) parses the table.
- **The interpreter mints the grant.** Admission records the declared
  table as `resolve_table` (`ken-elaborator/src/program_admission.rs:32`),
  and the interpreter runner reads it once and mints the capability
  (`ken-cli/src/lib.rs:403`). The native runner has no such step, so AC-0
  rules where the native lane reads the table and how its fixed load
  failure reaches step 4 of the §1.13.3 order.
- **The pattern.** PX11 datagram Inc B (`885723be5`) made four operations
  NativeTested across `effect_abi_v1.catalog`, `abi_v1.rs`,
  `effect_v1.rs`, `lowering/effects.rs`, `planning/static_transition/`
  (`effects.rs`, `aggregates.rs`, `semantic_ir.rs`),
  `native_process_entrypoint.rs` and `ken-verify/src/catalog.rs`. Its
  first CI red was a new response constructor role interned before the
  IOError run (Architect ruling `evt_hfp60empegv8`): any new response role
  goes in `POST_IO_ERROR_ROLES` (`semantic_ir.rs:911`), and
  `rt_ignored_response_occurrence_native` is the snapshot that pins it.
- **Rows exist.** `crates/ken-cli/tests/px11_resolver.rs` holds the
  interpreter rows and the native refusal; `px11_datagram_socket.rs` is
  the paired-lane pattern.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

`ResolveName` native execution, the native grant-time table read, the
`List SocketAddress` result, the paired rows, and the spec 38 §1.13.3 and
§1.13 status turns with the seed's status line. It also corrects
`Capability/Net/Datagram.ken.md:96-97`, which still says the native lane
refuses the datagram operations: the four blocking ones are native with
parity and the two nonblocking ones stay interpreter-only (Adversary
`evt_3pg49h3c3by54`). No new operation, source word, `IOError`
constructor or table rule, and no system resolver.

## Acceptance

- **AC-0 (D0, then Architect, before code).** On the landed base, rule:
  - where the native runner reads the table, once, at grant time, and how
    a load failure is fixed for the run;
  - the reply layout for a list of addresses, and any new response
    constructor role and its interning position;
  - the consumer census of the native host-effect roster, the ABI catalog,
    the executor roster and every count-bearing sentence;
  - the §1.13.3 and §1.13 status text.
- **AC-1, parity.** Each row runs on both lanes and agrees on exit and
  stdout:
  - a name on several table lines returns every address in file order,
    IPv4 and IPv6, each with the requested port, and connecting to one
    reaches a local listener;
  - an absent name gives `NotFound`, an invalid name `InvalidInput`, a
    malformed table `InvalidInput`, and an unreadable table its read's
    I/O identity;
  - the table file changed after start is not seen.
  The old native refusal row is restated to the new outcome.
- **AC-2, mutation.** Make the native lane answer from a fixed loopback
  address instead of the table: the multi-line row reddens on the native
  lane only, and the absent-name row does not. Restore byte-identically.
- **AC-3.** Each touched test target passes on the exact candidate by
  name, including `rt_ignored_response_occurrence_native`. Full-workspace
  CI is green on the exact candidate.

## Symptom inventory

1. Carried `SocketAddress` dispatch at `NetConnect` had no constructor
   authority, keyed on whether the program spells the constructor
   (Architect `evt_5fwpczhxxvzxn`; §1a 1).

## Stop conditions

- The native lane needs a kernel rule, trusted postulate or new host
  facility.
- A row needs live network or DNS access to pass.
- The design changes an existing Net or Resolve operation, code, request
  record or error, or the table format.

Checks: 4 fired. I read §1.13.3's native refusal, the ABI catalog row, the
unexecuted request record and the interpreter's mint on `885723be5`. 6
fired. The native runner has no table read, so AC-0 rules it before code
rather than assuming the interpreter's path carries over. 8 fired. The
fixed-loopback mutant answers the multi-line row wrongly and the
absent-name row rightly, so it separates a native lane that reads the
table from one that answers constantly.
