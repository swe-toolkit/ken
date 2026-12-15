---
id: CAT-PROTOCOL-ENCODING-HOST-OCTET
title: "Byte clients that convert host UInt8 to Octet must import the HTTP Connection closure (ken check 79.9 s against 6.3 s), so cksum keeps a local copy. Hoist from_host, to_host and octet_of_code into Protocol.Encoding"
status: ready
owner: foundation
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-CKSUM-CRC32B]
blocks: []
github: null
origin: "Architect carry from the CKSUM review, evt_4kf5razsb5ksx (ruling evt_258dmcqj9qas5 kept the cksum duplicate). Operator 2026-12-11: verified coreutils, with reuse findings. Steward-framed, 2026-12-15."
---

# Host-byte adapters beside Octet

## Objective

Make the generic `UInt8`/`Octet` adapters importable without the HTTP
closure, then delete the duplicate in `examples/cksum`. The next
consumer is `examples/base64` (APP-COREUTILS-BASE64), which reads host
bytes into §73 §5's `List Octet` codec. It does not wait for this WP;
if it lands first with its own copy, that copy joins the sweep.

## Settled inputs

- **Release.** Release when CKSUM lands, so `examples/cksum` is on main.
  The Foundation ring takes this after CAT-DATA-TEXT-FOLD.
- **The declarations.** `from_host : List UInt8 → Wire`, `to_host` and
  `octet_of_code` are at
  `catalog/packages/Application/Service/Connection.ken.md:220-262`, with
  private helper `remainder`. Their contract is §76 lines 72-74 and
  135-148. `Octet` is at `Protocol/Encoding/Varint.ken.md:106`.
- **Measured cost.** `ken check` on cksum took 79.9 s with the
  Connection import and 6.3 s without it (CKSUM review).
- **Deferral notes.** `Frame.ken.md:695`, `Varint.ken.md:1476` and §73
  §2.3 call the adapter unproved client glue for the first byte-stream
  client. That client has arrived, and the adapter stays unproved: this
  WP adds no law about it.

## AC-0 (ruled, Architect evt_7epaqgc9s2sfh)

- **Home.** `Protocol.Encoding.Varint`, directly after `octet_value`
  (Varint.ken.md:129). Put `from_host` and `to_host` first, then
  `octet_of_code`, then the private `remainder`. Varint gains
  `import Data.Numeric.FixedWidth (intToUInt8)`, its one new dependency.
- **Types.** `Wire` stays in Connection (`pub const Wire : Type =
  List Octet`). The moved signatures say `List Octet`:
  `from_host (bytes : List UInt8) : List Octet` and
  `to_host (octets : List Octet) : Option (List UInt8)`. Spellings and
  bodies are otherwise unchanged.
- **No re-export.** Ken's `export` names a module's own constructors, and
  a forwarding definition in Connection would be the duplicate this WP
  removes. Consumers migrate to import from Varint.

## AC-1 (Spec ring, before the catalog edit)

Relocation only, with no change in behaviour. Move the three signatures
(§76 lines 72-74) and their semantics (§76 lines 135-148, including
`octet_of_code 256` and the round-trip clause) into §73.1. §76.1 then
cites §73.1 for them, as it does for `Octet`, and §75:689 updates its
`to_host` citation. Gate: Architect.

## Deliverable (Foundation)

The four declarations in Varint as ruled, removed from Connection. These
consumers import from Varint (the Architect's grep of every source root
at main):
- `catalog/packages/Application/Service/Lifecycle.ken.md:75`, which drops
  the two names from its Connection import;
- `examples/file_service`, `examples/kv_service`;
- `crates/ken-cli/tests/fixtures/cat_connection_round_trip.ken`;
- `crates/ken-interp/tests/cat_interp_constant_stack_recursion.rs:29`,
  whose embedded source changes its import line only;
- `examples/cksum`, which deletes `octet_of` and `odd` and replaces its
  README adapter paragraph with one sentence naming the import.

The comment mentions at `machine.rs:19` and `stack_tests.rs:27/233` need
no edit. The two deferral notes say the adapter now lives in Varint and is
still unproved.

## Acceptance

- **AC-2.** Time cksum's `ken check` and its named target against CKSUM's
  6.3 s check and 184.5 s serial target. The Varint import must stay in
  that class, not the 79.9 s class. If the FixedWidth import moves it
  materially, report back before handoff.
- **AC-3.** The other consumers check and their tests pass unchanged, and
  the stack-recursion row's measured n/4n behaviour is unchanged.
- **AC-4.** `git grep -n -w -E 'from_host|to_host|octet_of_code'` over
  every source root shows no import of them from
  `Application.Service.Connection`.
- **AC-5.** `trusted_base()` is the same identity set before and after.
  There is no primitive, kernel, surface or host change.

## Stop

Hand back if:
- moving the declarations changes any law or proof in Connection;
- the home module would itself need an import of
  `Application.Service.*`;
- a consumer's output changes.

Checks: 3 fired: the Architect grepped every source root at main for the
consumer population (evt_7epaqgc9s2sfh); `examples/cksum` is not yet on
main. 10 fired: the move keeps one definition per name.
