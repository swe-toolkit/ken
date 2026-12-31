---
id: SPEC-HOST-MODEL
title: "The contract of a pure model of the host: what a program that reads files and writes text does, stated so that a proof can use it"
status: merged
owner: spec-enclave
size: M
tier: T1
gate: architect
depends_on: []
blocks: [LANG-HOST-ANSWERS-DESCRIBED, CAT-HOST-MODEL]
github: null
origin: "Operator 2026-12-31: \"yes, schedule the host model and cat proofs, and include proofs in the coreutils program in addition to breadth and GNU equivalence.\" Steward-framed the same day. L3."
---

# What a proof may say about files and the console

## Objective

A contract for one catalog package. With it a theorem can say: for all files and
operands, this program ends with this output and this exit code.

## Fixed inputs

- **An action is data:** `HostIO a r` is an `ITree` over the operations for
  files, console, clock and random octets (36 §2; `HostIO` in `prelude.rs`).
  `repeat_turns_pure` in `Capability.System.IO` is a theorem about one.
- **A probe shows the way:**
  `/workspaces/ken/tmp/stw-proc-proof.xT2F/p.Proved.ken` runs a console program
  against a small model and proves its output for every list of texts.
- **Private operations stand in the way.** The nodes that open, read and close
  (`PrivateFsOpen` and its family) have no public name, so that a program cannot
  make one. `IO.ken.md` says it: no law can say that a loop asks the host once
  for each answer.
- **The first user is `examples/cat`:** it opens each operand, reads it in
  pieces into one buffer, and writes to standard output and standard error. What
  it writes is computed by pure functions (`render`, `chunk_rendered`).
- **The model is no proof about Linux.** A theorem holds for a host that answers
  as the model does; that Linux does so stays with the tests (principle 8).
- **Point 3 below is ruled:** `evt_2h6wef57z0vg7`. The host is a parameter of
  the theorem; the prelude describes requests and answers one way, with numbers
  for handles. No trust is added.

## Deliverable

The contract, in the enclave's usual place for a package, with these points
settled:

1. **The world:** files by path with their octets and errors, standard input,
what was written to each stream. The least that `cat`, `wc` and `head` need; how
folders and changes to files come in later without breaking theorems. 2.
**Freedom of the host:** a read may give fewer octets than asked, a write may
take fewer. A theorem holds for every such choice. 3. **How the private
operations are reached:** the prelude gives each one its meaning in the model,
or names them for matching only. A program must not become able to make a handle
or an operation. 4. **The laws that make the package complete:** the meaning of
`host_pure`, `host_bind`, one bracket, `withBuffer`, one read, one write, and
`repeat_turns`. 5. **What a tool's theorem looks like,** written out for `cat`:
output, messages, exit code.

## Acceptance

- The Architect rules on point 3 before the text is finished; any growth of the
  trusted base is named, and then the Steward asks the operator first.
- The CV agrees that each law can be tested by a program that breaks it.
- The statement for `cat` is written in Ken, not only in words.

## Stop

- The meaning of a bracket cannot be stated without trusting something new.

Checks: 4 fired: `HostIO`, the private nodes and the probe were read or run. 5
fired: the bound on what the theorem claims stands in the inputs.
