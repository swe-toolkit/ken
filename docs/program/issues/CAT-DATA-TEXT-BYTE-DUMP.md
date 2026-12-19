---
id: CAT-DATA-TEXT-BYTE-DUMP
title: "The coreutils od client needs the od -t x1 row, squeeze and address behavior that SPEC-DATA-TEXT-BYTE-DUMP contracts, and no catalog package implements it. Add Data.Text.ByteDump and prove its five Completion laws"
status: ready
owner: foundation
size: L
tier: T2
gate: architect
depends_on: [SPEC-DATA-TEXT-BYTE-DUMP]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils. Catalog child of SPEC-DATA-TEXT-BYTE-DUMP (§84 candidate 4a5a8e36e, Decision dec_7sw3dqt51tyxj; Architect APPROVE evt_7xe776g1gcb6e). Foundation ring (L3) builds the component; Ergo builds the od client after it lands. Steward-framed 2026-12-17."
---

# `od -t x1` byte dumps in the catalog

## Objective

Implement every declaration of spec/50-stdlib/84-byte-dump.md exactly as
stated, and prove its five Completion laws at the stated types. The client
is `examples/od`, framed after this lands.

## Settled inputs

- **Release.** Release when §84 lands on main. Take the names, types and
  helper shapes from the landed text, not from this frame.
- **The contract** (at candidate `4a5a8e36e`):
  - data: `DumpRow`, `DumpEntry`, `DumpRadix`;
  - functions: `dump_rows`, `dump_end`, `dump_entries`, `dump_expand`
    (partial, `Option`), `byte_hex`, `dump_address_digits`,
    `dump_read_address`, `byte_dump_list` and `byte_dump`;
  - the §3 private helpers (`dump_payload`, `dump_full`, `dump_widths`,
    `dump_offsets_from`, `dump_full_differs`, `dump_canonical_after`,
    `dump_canonical`);
  - the theorems `dump_rows_concat`, `dump_verbose_shape`,
    `squeeze_expand`, `squeeze_canonical` and `address_roundtrip`.
- **Home.** `catalog/packages/Data/Text/ByteDump.ken.md`, module
  `Data.Text.ByteDump`. `byte_hex` is the only public UInt8 renderer:
  do not add a second one. The Bytes operation is the list operation
  between the `bytes_to_list` and `list_to_bytes` built-ins (§37.2.6).
  `Data.Text.Expand` and its test file are the models.
- **The uniqueness argument in §84 §3 is first-principles, not a checked
  theorem.** Do not state or prove it.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch.

## Deliverable

The package and its laws, proved in Ken, with no `Axiom`. `trusted_base()` is
unchanged as an identity set, and there is no primitive, kernel, surface or host
change. Add one test file under `crates/ken-elaborator/tests/` with its
`scripts/ci-read-sets.d/<test-stem>.tsv` rows.

## Acceptance

- **AC-0.** Before authoring the module, compile a skeleton of the data
  types, `dump_rows`, `dump_entries` and `dump_expand`, together with all
  five law statements, at the WP base. Report each law as checked or
  refused. Use no postulate. A refused statement is a stop.
- **AC-1.** All five laws are kernel-checked at their stated types.
- **AC-2.** The §84 §4 observations evaluate byte-for-byte as written:
  through the Spec seed if it has landed and the harness reads it,
  otherwise as evaluations in the test. They cover:
  - empty input in all three address modes;
  - `foo\n`;
  - 48 zero bytes;
  - zeros, `A`, zeros;
  - 17 zero bytes, with and without `-v`;
  - `-A x` on `a..u`;
  - `-A n` on `foo\n`;
  - both address width-growth boundaries, as the finisher applied to the
    counter state at each boundary length (Steward amendment
    `evt_6rzje64cc9keq`, seam entry Architect `evt_p2cwprvsmt9q`): octal
    state `[7,7,7,7,7,7,7]` finishes to `7777777` and, incremented, to
    `10000000`; hex state `[15,15,15,15,15,15]` finishes to `ffffff` and,
    incremented, to `1000000`. Two companion rows go through
    `dump_address_digits` from a Nat at a real carry: octal 63 and 64 give
    `0000077` and `0000100`, hex 255 and 256 give `0000ff` and `000100`.
    No entry taking a Nat length fits a test budget at 2^21 or 2^24; the
    AC-1 laws carry the counter and the final line for every input.
- **AC-3.** The four §84 §4 refused twins are mutants. Each goes red on
  its named row and law and green on restore:
  - suppress-any-earlier: zeros, `A`, zeros; L3;
  - short-prefix squeeze: 17 zeros without `-v`; L3;
  - row-number address: verbose 17 bytes; L2;
  - identity squeeze: 48 zeros; L4.
- **AC-4.** `trusted_base()` is the same identity set before and after.

## Stop

Hand back if a law needs:
- a new trusted declaration;
- a change to a package outside this home;
- a Nat division or modulus lemma that the catalog does not provide.
  Name the lemma and its statement; the Architect rules whether it
  belongs in an arithmetic package.

Checks: 4 fired. The Architect's AC-0 probe at the §84 tip checked every
law statement, with the section's imports, at rc 0 (evt_7xe776g1gcb6e).
`bytes_to_list` and `list_to_bytes` are declared in §37.2.6. 8 fired. The
identity-squeeze mutant expands correctly, so a round-trip row cannot
catch it. AC-3 pins it to L4 on 48 zeros, which the Architect proved
refutes the identity twin.
