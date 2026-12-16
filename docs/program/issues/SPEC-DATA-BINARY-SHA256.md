---
id: SPEC-DATA-BINARY-SHA256
title: "The coreutils sha256sum client needs a SHA-256 digest over octets, and no spec section or catalog package provides one. Contract the FIPS 180-4 digest with its padding and length laws"
status: ready
owner: spec
size: M
tier: T1
gate: architect
depends_on: [LANG-CATALOG-SOURCE-DEPTH-STACK-OVERFLOW]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils; 2026-12-06: favour breadth. Spec lane runway after SPEC-DATA-BINARY-BASE32 AC-2 and SPEC-FILESYSTEM-PATH-BASENAME-DIRNAME. Steward-framed, 2026-12-16."
---

# SHA-256 over octets

## Objective

Contract the digest behind `sha256sum` (GNU coreutils 9.7): SHA-256 as
defined by FIPS 180-4, as a function from an octet list to 32 octets,
with a `Completion laws` list. Client: a future `examples/sha256sum`.
The contract covers only the digest. Hex rendering, the `HASH  NAME`
line, `-` for standard input, `--check` and the error messages are
client work.

## Settled inputs (main `9505ced8a`)

- **No 32-bit word type exists; two routes do.** SHA-256 needs XOR,
  AND, NOT, rotation and addition modulo 2^32. `Protocol.Encoding.Crc32`
  holds its register as `MkCrc32`, 32 `Bool` fields with XOR and shifts
  only, over `List Octet`. `Data.Binary.Sum` rotates and adds on `Int`
  with `mod_int` over `List UInt8` (`Sum.ken.md:42`). No public word type
  with modular addition exists in `catalog/packages/`. Either route needs
  no new primitive or trust; the choice, and `Octet` or `UInt8` input, is
  AC-0's.
- **GNU 9.7 digests, measured** (lowercase hex of the 32 octets):
  - `""`: `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`
  - `abc`: `ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad`
  - the 56-octet `abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq`:
    `248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1`
  - 55 octets of `a`:
    `9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318`
  - 56 octets of `a`:
    `b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a`
  - 64 octets of `a`:
    `ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb`

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Completion laws (Architect rules the final list at AC-0)

1. `sha256_length`: `sha256 xs` has length 32 for every octet list.
2. `sha256_pad_length`: the padded message has length a multiple of 64,
   and it is the least such length of at least `length xs + 9`.
3. `sha256_pad_prefix`: the padded message begins with `xs`, then the
   octet `0x80`, and ends with the 8-octet big-endian bit length of `xs`.

## Acceptance

- **AC-0 (Architect).** Rules the home (a new section of spec 73 beside
  CRC-32, or `Data.Binary`), the word representation, and whether a
  public 32-bit word type with addition belongs in this package or in its
  own. Rules the final law list.
- **AC-1.** The section states the digest and every law by public type.
  The package proves the laws. The CV and the Architect review it, with a
  Decision.
- **AC-2.** A seed with the six digests above. The 55- and 56-octet rows
  are the padding boundary: 55 octets fit one block and 56 need two. A
  padder that sizes the message as `length xs + 1` rounded up to 64
  agrees on 55 and fails on 56.

## Stop

Hand back if any law needs a new primitive, a kernel change or a new
class. Also hand back if the one-block digest of `abc` takes longer
than 60 s in the interpreter: record the time and do not optimize in
this WP.

The `sha256sum` client goes to Ergo, framed when this lands.

Checks: 4 fired: `Crc32` is 32 `Bool` fields with XOR and shifts only
(`Crc32.ken.md:71`); `bsd_sum_step` rotates and adds on `Int` with
`mod_int` (`Sum.ken.md:42`); no public word type with modular addition
exists, so the representation is an AC-0 ruling, not a settled input. 8 fired:
the 56-octet row separates the correct padder from one that forgets the
8-octet length field when sizing, and the 55-octet row cannot.
