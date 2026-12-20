---
id: SPEC-DATA-HUMAN-SIZE-SCALE
title: "No catalog function renders a byte count the way numfmt --to and ls -h do. Contract GNU's C-locale human-readable scaling of a 64-bit count (si, iec, iec-i; round from zero) as one checked package"
status: ready
owner: spec
size: L
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils cycle runs text, filesystem, process, then depth; 2026-12-06: every package driven by a client. Cycle-4 text slot: the client is examples/numfmt (--to=si|iec|iec-i); ls -h and du -h are the second callers. Spec lane runway after the TAB-COST spec stage. Steward measured GNU numfmt 9.7 and ls 9.7 here 2026-12-20. Steward-framed 2026-12-20."
---

# Human-readable size scale

## Objective

Contract GNU's human-readable scaling of a count `n` in `0 .. 2^64 - 1`
in the C locale as a total function from a scale (`si`, `iec`, `iec-i`)
and `n` to bytes, with a `Completion laws` list, in one checked package.
The client is the cycle-4 text tool `examples/numfmt`
(`numfmt --to=SCALE`, default rounding). `ls -h`, `ls --si` and `du -h`
are the second callers. Building `numfmt` is the Ergo WP that follows;
it is not in this WP, and neither is parsing (`--from`).

## Fixed inputs (main `ce1433213`, GNU coreutils 9.7, `LC_ALL=C`, x86-64)

Measured as `numfmt --to=SCALE N`, and for the second caller as the size
column of `ls -lh` and `ls -l --si` on a file truncated to `N` bytes.

- **Agreement.** `ls -lh` equals `numfmt --to=iec`, and `ls -l --si`
  equals `numfmt --to=si`, on all 14 sizes measured: 0, 1, 999, 1000,
  1023, 1024, 1025, 1536, 10239, 10240, 10241, 1048575, 1048576 and
  123456789.
- **Below the base.** `n` below the base (1000 for `si`, 1024 for `iec`
  and `iec-i`) renders as its decimal digits with no suffix: `999` si,
  `1023` iec, `1023` iec-i, `0`.
- **One decimal below ten.** A scaled value below 10 is rounded up to one
  decimal place: si `1000` gives `1.0k`, `1001` gives `1.1k`, `1100`
  gives `1.1k`, `1101` gives `1.2k`, `1500` gives `1.5k`; iec `1024`
  gives `1.0K`, `1025` gives `1.1K`, `1126` gives `1.1K`, `1127` gives
  `1.2K`.
- **Integer at ten and above.** si `9950` and `9951` give `10k`, `9999`
  gives `10k`, `99999` gives `100k`; iec `10239` gives `10K`, `10241`
  gives `11K`.
- **Carry into the next unit.** iec `1047552` gives `1023K`, `1047553`
  gives `1.0M`; si `999999` gives `1.0M`; `123456789` gives si `124M`
  and iec `118M`.
- **Suffixes.** si uses lowercase `k` then `M G T P E` (and `Z Y R` past
  the domain); iec uses `K M G T P E`; iec-i appends `i` (`1024` gives
  `1.0Ki`, `1048576` gives `1.0Mi`).
- **Domain top.** `2^63 - 1` gives si `9.3E` and iec `8.0E`;
  `2^64 - 1` gives si `19E`.

GNU numfmt computes in `long double`. Above `2^64` that loses exactness
for every scale (`2^80` gives iec `1.1Y`, not `1.0Y`). Below `2^64` it
still rounds iec and iec-i down by one tenth on 21 inputs, all at `E`;
`ls -lh`, `ls -l --si` and `du -h --apparent-size` give the exact
ceiling there (Architect `evt_2tbxnhpxgqjcx`). The contract is the exact
ceiling. The 21 numfmt rows go in the build-side test as "GNU numfmt
divergence, not reproduced", not in the seed. The domain stops at
`2^64 - 1`; every Linux byte count fits.

**Client decision (Steward `evt_5avvc2mb1hy4d`).** The Ergo numfmt
client follows this contract and lists the 21 rows in its Divergences.

Treat anchors as perishable. If a fixed input is false on the landed
base, stop and report the mismatch; do not build around it. Rows not
measured above (every unit boundary to `E`, iec-i at the carry) are the
author's to measure and record.

## Carrier (Architect `evt_6np8kreaa6p0d`, Steward `evt_3t9am160z1d8v`)

Peano `Nat` cannot hold `10^6` or `2^64 - 1`, and `Int` laws are
postulate-only, so the input is a canonical binary natural. The surface is
`human_size_of (s : HumanScale) (b : BinNat) : HumanSize` and
`human_size s b : Bytes`. The laws keep their `Nat` meaning through
`nat_of_bin`, and the domain is `leq_nat (bin_width b) 64 = True`.
`HumanSize` fields stay `Nat`. Seed and test inputs use `bin_of_digits`.

## Scope

- Two packages and their chapters, in this order inside one candidate:
  `Data.Numeric.Binary` (catalog/packages/Data/Numeric/Binary.ken.md,
  spec/50-stdlib/90-binary-naturals.md), exporting `BinPos`, `BinNat`,
  `nat_of_bin`, `bin_of_nat`, `bin_width`, `bin_add`, `bin_mul`,
  `bin_leq`, a division with its law and `bin_of_digits`, each with its
  homomorphism law. Then `Data.Text.HumanSize`
  (catalog/packages/Data/Text/HumanSize.ken.md), which imports it.
- Not in scope: migrating Varint's private copy, and the client's `Int`
  to `BinNat` stat adapter (the numfmt client WP owns it).
- A build-side test for facts that are not laws, with its read-set rows
  in its own `scripts/ci-read-sets.d/<test-stem>.tsv` fragment.
- Do not change `examples/`, `Capability.Parsing.Numeric`, or field and
  padding handling (`--field`, `--padding`, `--format` are the client's).

## Acceptance

- **AC-0 (Architect).** Rules the home, prefix and law list. The list
  must cover at least: identity below the base; the rendered value read
  back is at least `n` and less than `n` plus one display step (round up,
  never down); monotonicity in `n`; and the suffix is the unit whose base
  power the scaled value falls under after the carry.
- **AC-1.** The chapter states the function and every law by public
  type, and the package proves the laws. CV and Architect review, then a
  Decision.
- **AC-2.** A seed with every measured row above, by value. These rows
  must hold: si `1101` gives `1.2k`, si `9950` gives `10k`, iec `1047553`
  gives `1.0M`, iec-i `1023` gives `1023`, and `2^64 - 1` gives si `19E`.

## Stop

**Feasibility gate, before proofs.** With the same 22 s cap,
`human_size` finishes for si and iec at `1101`, `10^6`, `2^63 - 1` and
`2^64 - 1`, each built with `bin_of_digits`. If any does not, hard-stop
with the timings. Also stop and name the term if a proof or conversion
check forces a value of `2^20` or more into Peano form.

Hand back if a law needs a new primitive, a kernel change or a new class,
or if the Architect rules that the function belongs inside an existing
package whose contract would change.

Checks: 4 fired: the client's call is `scale_size : SizeScale -> Nat ->
Bytes` (or the Architect's home and names); decimal digits come from
`render_decimal : Int -> List Char` at
`catalog/packages/Capability/Parsing/Numeric.ken.md:642`, which wc
already calls. 6 fired: the population is the sizes GNU numfmt and ls
9.7 render on this host, measured row by row above; the agreement claim
covers the 14 sizes named, not every size.
