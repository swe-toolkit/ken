# Duration text — AC-2 seed cases

Spec: `spec/50-stdlib/86-duration-text.md` §§1–3.
Frame: `SPEC-DATA-TIME-DURATION-TEXT` AC-2.
Contract candidate: `02f912479827c8131759f26cf4f35d8c6b7c39e1`.

This is a structured black-box seed, not an executed conformance run. For
readability, `ascii("text")` denotes the `List UInt8` made from those exact
ASCII bytes; `ascii("")` is the empty list. This notation does not convert a
`String` to bytes. The non-ASCII case supplies an octet directly.

The frame's GNU-measured accepts include `+0`. Per the Architect's AC-0
correction and §2, `+0` is a contract refusal, not an accepted Ken operand.

## stdlib/time-and-events/duration-text/measured-accepted-values

- spec: §§1–2.
- promise class: normative compatibility vector.
- given: each exact raw byte operand listed below.
- expect: the corresponding structural `Option DecimalSeconds` result.
- measured: these are the frame's accepted operands, with the contract
  result specified under `DecimalSeconds`; no parser execution is claimed.
- claimed: accepted inputs preserve the coefficient and fraction count
  required by §2, including trailing fractional zeros.
- gap: this finite set does not establish the value for every grammatical
  operand or prove a Completion law.
- why: the outputs are exact constructor values, not rounded seconds.

- `ascii("0")` → `Some DecimalSeconds (MkDecimalSeconds 0 0)`.
- `ascii(".5")` → `Some DecimalSeconds (MkDecimalSeconds 5 1)`.
- `ascii("0.")` → `Some DecimalSeconds (MkDecimalSeconds 0 0)`.
- `ascii("00.0010s")` → `Some DecimalSeconds (MkDecimalSeconds 10 4)`.
- `ascii("0.000000001")` →
  `Some DecimalSeconds (MkDecimalSeconds 1 9)`.
- `ascii("1s")` → `Some DecimalSeconds (MkDecimalSeconds 1 0)`.
- `ascii("0m")` → `Some DecimalSeconds (MkDecimalSeconds 0 0)`.
- `ascii("0h")` → `Some DecimalSeconds (MkDecimalSeconds 0 0)`.
- `ascii("0d")` → `Some DecimalSeconds (MkDecimalSeconds 0 0)`.
- `ascii("1.5m")` → `Some DecimalSeconds (MkDecimalSeconds 900 1)`.

The first nine rows are the frame's GNU-measured accepts other than `+0`.
`1.5m` is the Architect-required AC-0 discriminator: the exact pair denotes
90 seconds; a parser scaling only the integer part gives 61.5 seconds.
`00.0010s` retains `fraction_digits = 4` and denotes 1/1000; dropping the
leading fractional zeros gives 1/10. The `0.000000001` row retains nine
fraction digits and coefficient one.

## stdlib/time-and-events/duration-text/default-and-suffix-controls

- spec: §§1–3.
- promise class: normative compatibility vector.
- given: the raw ASCII operands listed below.
- expect: exact `DecimalSeconds` pairs for default seconds and each
  nonzero larger suffix.
- measured: these values are derived from the §2 coefficient-and-scale rule;
  they are not GNU measurements from the frame.
- claimed: explicit seconds agree with default seconds, and each suffix
  multiplies the entire coefficient without changing the fraction count.
- gap: these examples do not prove the universal Completion laws.
- why: the nonzero `1.5` inputs discriminate scale errors that zero-valued
  `0m`, `0h`, and `0d` cannot expose.

- `ascii("0s")` → `Some DecimalSeconds (MkDecimalSeconds 0 0)`.
- `ascii("1")` → `Some DecimalSeconds (MkDecimalSeconds 1 0)`.
- `ascii("1s")` → `Some DecimalSeconds (MkDecimalSeconds 1 0)`.
- `ascii("1.5")` → `Some DecimalSeconds (MkDecimalSeconds 15 1)`.
- `ascii("1.5m")` → `Some DecimalSeconds (MkDecimalSeconds 900 1)`.
- `ascii("1.5h")` →
  `Some DecimalSeconds (MkDecimalSeconds 54000 1)`.
- `ascii("1.5d")` →
  `Some DecimalSeconds (MkDecimalSeconds 1296000 1)`.

The `1` and `1s` results are structurally equal. The `1.5m`, `1.5h`,
and `1.5d` results multiply the same coefficient and retain the same
fraction count.

## stdlib/time-and-events/duration-text/measured-refusals

- spec: §2.
- promise class: normative compatibility vector.
- given: each exact raw byte operand listed below.
- expect: `None DecimalSeconds` for every operand.
- measured: each listed refusal is in the frame's GNU 9.7 refusal set;
  positive controls are named in the same row.
- claimed: no input outside the specified number-and-suffix grammar is
  accepted.
- gap: these examples do not enumerate every invalid byte sequence.
- why: each positive control is accepted elsewhere in this seed, so a parser
  that rejects all inputs cannot satisfy both sides.

- `ascii("")` → `None DecimalSeconds`; control: `ascii("0")`.
- `ascii(".")` → `None DecimalSeconds`; control: `ascii(".5")`.
- `ascii("s")` → `None DecimalSeconds`; control: `ascii("1s")`.
- `ascii("0ss")` → `None DecimalSeconds`; control: `ascii("0s")`.
- `ascii("0S")` → `None DecimalSeconds`; control: `ascii("0s")`.
- `ascii("1.5.0")` → `None DecimalSeconds`; control: `ascii("1.5")`.
- `ascii("0 ")` → `None DecimalSeconds`; control: `ascii("0")`.

## stdlib/time-and-events/duration-text/rejects-gnu-accepted-forms

- spec: §2.
- promise class: normative compatibility vector.
- given: each exact raw byte operand listed below.
- expect: `None DecimalSeconds` for every operand.
- measured: the frame documents these as GNU-accepted forms outside the
  contract; the expected results follow Ken's grammar, not GNU parity.
- claimed: signs, whitespace, exponents, hexadecimal forms, and infinity
  spellings are outside the closed input grammar.
- gap: the seed does not classify every input accepted by GNU.
- why: the positive control for each row is an accepted numeric operand;
  acceptance by GNU cannot widen the contract.

- `ascii("+0")` → `None DecimalSeconds`; control: `ascii("0")`.
  The frame measures GNU acceptance of `+0`; the Architect rules it a
  contract refusal.
- `ascii("1e-9")` → `None DecimalSeconds`; control: `ascii("1")`.
- `ascii("0x0")` → `None DecimalSeconds`; control: `ascii("0")`.
- `ascii("inf")` → `None DecimalSeconds`; control: `ascii("1")`.
- `ascii(" 0")` → `None DecimalSeconds`; control: `ascii("0")`.

## stdlib/time-and-events/duration-text/rejects-non-ascii-byte

- spec: §2.
- promise class: normative compatibility vector.
- given: the one-byte operand `[0xFF]`.
- expect: `None DecimalSeconds`.
- control: `ascii("0")` is accepted as a decimal operand.
- measured: the input contains a non-ASCII byte at the raw-byte parser
  boundary.
- claimed: this non-ASCII byte is refused by the byte grammar.
- gap: one non-ASCII byte does not classify all non-ASCII sequences.
- why: the accepted control distinguishes the byte boundary from a
  blanket-refusal result.

## Coverage boundary

The finite vectors cover every measured accept/refuse input in the frame,
the Architect's `1.5m` correction, and the named GNU divergences in §2.
They do not execute a parser, establish all cases of the Completion laws,
or assert GNU compatibility beyond the frame's stated measurements. No
parser execution, conformance execution, CI result, or landing is claimed.

## Clean-room provenance

CV provenance for assembled candidate
`df09f3a67d30a776e52930a3e8905953a978cf8c`:
`no-reference-contact`: the CV did not consult external reference material or
reference implementations (permissive or copyleft) while preparing or
reviewing the seed and candidate. Expected outputs were derived from the
candidate's §86 contract and first-principles arithmetic. Internal sources
included Ken's issue frame (with its already-recorded GNU 9.7 observations),
conformance README/examples, and the Architect's in-space ruling. No material
under `local/refs/` was consulted. The frame's GNU observations were used as
recorded input inventory; no GNU source or utility was consulted or run. No
copyleft reference was consulted, so an originality scan is not applicable.
This record covers CV activity, not other seats' reference contact.
