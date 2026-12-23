---
id: CAT-DATA-NUMERIC-NAT-TO-INT
title: "Fifteen files each write their own Nat to Int conversion, three of them in the catalog. Export one from Data.Numeric.Nat.Arithmetic with its laws, and import it"
status: merged
owner: foundation
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-DATE]
blocks: []
github: null
origin: "Authoring finding of APP-COREUTILS-DATE, confirmed by the Architect in evt_2evvsvy86rap6. Operator 2026-07-11: a repeated idiom should be supported. L3 components. Steward-framed 2026-12-22."
---

# One conversion from Nat to Int

## Objective

A program that needs a `Nat` as an `Int` imports the conversion.

## Fixed inputs (main `f5609ac66`)

- **No public conversion exists** in `catalog/`.
- **Private copies in the catalog:** `natural_int` in `Data.Text.HumanSize`,
  `natural_to_int` in `Data.Time.CivilDate`, `dump_digit_int` in
  `Data.Text.ByteDump`.
- **Private copies in the examples:** `date`, `timeout`, `wc`, `factor`,
  `datagram_probe`, `line_service`, `supervisor`, and `ackermann`,
  `factorial`, `fibonacci`, `fizzbuzz` and `gcd` under `rosetta`.
- `wc` and `factor` pass an accumulator, so a large count does not deepen the
  stack. The others recurse without one.
- `Data.Numeric.Nat.Arithmetic` holds the `Nat` operations and their laws, and
  uses no `Int` today.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

`pub fn nat_to_int (n : Nat) : Int` in `Data.Numeric.Nat.Arithmetic`, with
laws for `Zero` and `Suc`, and for `add` if the `Int` laws already in Ken prove
it. If they do not, say so in the package text and add no axiom.

The definition must handle a count as large as `wc`'s without a deeper stack.
If that makes the `Suc` law need a proof, prove it.

Then replace the private copies in the catalog and in every example except
`datagram_probe`, `line_service` and `supervisor`. Those three are being made
to build natively; they change after that.

## Acceptance

- **AC-1.** The named files hold no private copy, and each touched package's
  and tool's own tests stay green.
- **AC-2.** The laws check, and `trusted_base()` is unchanged. Changing the
  step from 1 to 2 makes the `Suc` law fail.
- **AC-3.** Converting 100,000 works under `ken run`. CI is green.

## Stop

- A replaced copy turns out to behave differently from the others.

Checks: 3 fired: searched `catalog/` and `examples/` for functions from `Nat`
to `Int`. `kv_service`'s `nat_offset` adds an offset and is left alone.
