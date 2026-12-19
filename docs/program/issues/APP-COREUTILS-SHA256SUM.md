---
id: APP-COREUTILS-SHA256SUM
title: "The coreutils sha256sum tool does not exist. Build examples/sha256sum so sha256sum FILE... prints GNU's digest lines byte for byte over the landed SHA-256 package"
status: ready
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [SPEC-DATA-BINARY-SHA256]
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils cycle across text, filesystem and process; SPEC-DATA-BINARY-SHA256 Stop: the client goes to Ergo when the package lands. Text slot of cycle 2. Steward-framed 2026-12-19."
---

# The sha256sum client

## Objective

A new tool, `examples/sha256sum/sha256sum.ken.md`: a literate program in
the catalog's style (operator 2026-12-18), with no separate README.
`sha256sum FILE...` prints, for each file in order, the lowercase hex
digest, two spaces and the name, as GNU `sha256sum` 9.7 does. Record
each authoring obstacle in the literate file as an authoring finding,
naming the `crates/` or catalog cause where one is known.

## Settled inputs (main `4892b4425`)

- **Digest.** `Protocol.Encoding.Sha256` exports
  `sha256 (xs : List Octet) : List Octet` (`Sha256.ken.md:54`), landed in
  `e37c1b99c` with its length and padding laws. Do not reimplement it.
- **Reading files.** `examples/cksum/cksum.ken` reads each file with
  `readRange` and reports a read failure per file. Reuse that shape.
- **GNU 9.7, measured on this host:**
  - `sha256sum abc empty` prints
    `ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  abc`
    and then
    `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  empty`.
    It exits 0.
  - `sha256sum nosuch abc` prints
    `sha256sum: nosuch: No such file or directory` on stderr, still
    prints the `abc` line, and exits 1.
  - A name containing a newline is escaped: the line begins with `\` and
    the newline in the name prints as `\n`. For `new<LF>line` holding
    `x`, the line is `\2d711642b726b04401627ca9fbac32f5c8530fb1903cc4db02258717921a4881  new\nline`.
- **Interpreter cost.** The Adversary measured about 16 s per 64-octet
  block in the interpreter (`evt_27dtjx807pegj`). Keep every fixture to
  at most two blocks (119 octets or fewer).
- **Out of scope:** standard input and `-`, `-b`, `-c`/`--check`,
  `--tag` and every other option. Record each as a divergence. The
  native build refuses at the package's `padding_plan`
  (`evt_27dtjx807pegj`), so native is out of scope; record it as a
  finding, do not repair it here.

Treat anchors as perishable. If a fixed input is false on the landed
base, stop and report the mismatch; do not build around it.

## Acceptance

- **AC-1.** The three measured rows, plus a 56-octet file (two blocks),
  are byte-equal on stdout, stderr and exit status to the GNU output
  recorded in the test.
- **AC-2.** Mutations: print uppercase hex; print one space instead of
  two; stop at the first unreadable file. Each must fail a named row and
  pass again once restored.
- **AC-3.** CI is green.

## Stop

- The tool needs a new catalog component or law.
- The two-block row takes longer than 10 minutes in the debug
  interpreter. Record the time as a GAP; do not optimize the package.

Checks: 4 fired: `sha256` over `List Octet` is landed at
`Sha256.ken.md:54`; `cksum.ken` imports `readRange` from
`Capability.System.IO`, so the read path exists. 8 fired: the
unreadable-file row separates a tool that stops at the first failure
(the `abc` line is missing) from one that continues.
