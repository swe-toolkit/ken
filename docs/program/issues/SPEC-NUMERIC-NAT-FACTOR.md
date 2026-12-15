---
id: SPEC-NUMERIC-NAT-FACTOR
title: "The coreutils factor client needs a prime factorisation of Nat, and no spec section or catalog package provides one. Contract it beside gcd, reusing Divides, with product, primality and order laws"
status: ready
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils; 2026-12-06: favour breadth. Spec lane runway after SPEC-DATA-BINARY-BASE32. Steward-framed, 2026-12-15."
---

# Prime factorisation of Nat

## Objective

Contract the operation behind `factor` (GNU coreutils 9.7), with a
`Completion laws` list. Client: a future `examples/factor`. The contract
covers the factor list of one natural number. Argument and stdin parsing,
the `n: f1 f2` line, `--exponents` and the error message are client work.

## Settled inputs (main `2b0dc2eed`)

- **Divisibility is contracted.** `Algorithm.Numeric.Gcd`
  (`catalog/packages/Algorithm/Numeric/Gcd.ken.md`) exports
  `Divides d n` with constructor `MkDivides (quotient : Nat)
  (Equal Nat n (mul d quotient))`, plus `gcd` and its laws. It uses an
  explicit structural fuel argument for termination. No package defines
  primality or factorisation.
- **GNU 9.7 behaviour, measured.**
  - `0` and `1` print no factors. `2`, `12`, `97` and `360` print `2`,
    `2 2 3`, `97` and `2 2 2 3 3 5`.
  - `1000000007` prints itself. `18446744073709551615` prints
    `3 5 17 257 641 65537 6700417`. `18446744073709551616` prints
    sixty-four `2`s, so the input is not bounded at 64 bits.
  - `-5` and `abc` print `is not a valid positive integer`, exit 1.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Completion laws (Architect rules the final list at AC-0)

1. `factor_product`: for `n` at least 1, the product of `factors n` is
   `n`.
2. `factor_prime`: every member `p` of `factors n` is prime: `p` is at
   least 2, and every `d` with `Divides d p` is 1 or `p`.
3. `factor_sorted`: `factors n` is nondecreasing.

`factors 0` and `factors 1` are both empty. Law 1 excludes 0 because the
empty product is 1.

## Acceptance

- **AC-0 (Architect).** Rules the home: a new section beside `gcd` with
  `Algorithm.Numeric.Factor`, or an extension of `Algorithm.Numeric.Gcd`.
  Also rules the termination shape (fuel as `gcd` does, or a measure) and
  whether a uniqueness law belongs in the list or is deferred.
- **AC-1.** The section states the operation, the primality predicate and
  every law by public type. The CV and the Architect review it, with a
  Decision.
- **AC-2.** A seed with the measured vectors above, `0` through `360`.
  Refused twin: a `factors` that returns `[2, 6]` for 12 satisfies laws 1
  and 3, and must fail law 2. A `factors` that returns `[3, 2, 2]`
  satisfies laws 1 and 2, and must fail law 3.

## Stop

Hand back if any law needs a new primitive, a kernel change or a new
class, or if reusing `Divides` would change a landed `Gcd` signature or
law.

The catalog child goes to Foundation and the `factor` client to Ergo,
each framed when its predecessor lands.
