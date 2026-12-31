---
id: APP-COREUTILS-ONE-BASE-CODEC
title: "base64 and base32 read and write through the codec of basenc, in pieces, and lose the differences from GNU that the strict codec brought"
status: ready
owner: ergo
size: M
tier: T1
gate: architect
depends_on: [APP-COREUTILS-FAILED-WRITE-EXITS-ONE]
blocks: []
github: null
origin: "Operator 2026-12-31: \"dispatch an agent to review the extant coreutils examples for similar direct implementations that can be uses of catalog packages, either packages we have already implemented or ones that we should implement.\" From that review, /workspaces/ken/tmp/stw-reuse-review/REPORT.md. L3b."
---

# One codec for three tools

## Objective

The codec that `basenc` has on its page becomes a package, and `base64` and
`base32` use it. They take input of any size in pieces and answer as GNU does
where they state a difference today.

## Fixed inputs

- **The report,** finding 3: `base32` and `base64` are one page twice. Both take
  the whole file and call strict codecs. So they state differences that `basenc`
  does not have: joined padding (`TWE=TWFu`), input without padding, `-i`, and
  memory that grows with the file.
- **The codec** is about 570 lines of `examples/basenc/basenc.ken.md`, with a
  proof that it does not matter where the input is cut (`run_in_parts`).
- **The strict packages stay** for programs that must refuse.
- `basenc` is refused natively today (`RT-NATIVE-BYTES-AT-COMPUTED-INDEX`).

## Acceptance

- **AC-0 (Architect), before code.** The exports of the package, a proposal is
  `Protocol.Encoding.BaseText`; the encodings are data.
- **AC-1.** The three tools have no codec of their own. Each difference that
  goes away has a row against GNU; the ones that stay are stated.
- **AC-2.** 20 MB through `base64` and back give the same octets; memory does
  not grow with the input.
- **AC-3.** The proof on parts goes with the codec.
- **Mutation.** A wrong place in one alphabet turns a row red. CI is green.

## Stop

- One of the tools would become slower than today by more than a tenth.

Checks: 3 fired: the three pages were read in the review.
