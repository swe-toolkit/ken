---
id: CAT-HOST-MODEL-OPENING-THAT-CHANGES-A-FILE
title: "The host model proves that a program which empties a file changes nothing"
status: merged
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [CAT-HOST-MODEL]
blocks: [APP-COREUTILS-PROOFS-FOR-THE-TOOLS-AT-PARITY]
github: null
origin: "Adversary evt_6y1htyhbafmmg (UNION-89-B), 2027-01-01. Steward-framed the same day. L3."
---

# An opening that changes a file is visible

## Objective

A theorem about a program that creates or empties a file cannot say that nothing
was visited which the model does not describe.

## Fixed inputs

- **The false promise:** `empty.ken` in
  `/workspaces/ken/tmp/adversary-scratch/host-model-open-that-empties-a-file/`
  opens its operand with `ResourceWriteCreate CreatePolicy.CreateOrTruncate` and
  writes nothing. `empty_proof.ken` proves that the last world is the first one
  but for the spent chances, and that `other_visited` is as before. A real run
  takes the file from 10 octets to 0.
- **Cause:** `after` treats `AskOpen` alike for all modes
  (`catalog/packages/Capability/System/HostModel.ken.md`), and no request
  changes `names_of`.
- **The contract** wants operations outside the description to be visible
  (`spec/50-stdlib/99-host-model.md` §3.5), and leaves changes to files to a
  later model (§1).
- **Nobody is affected yet:** `cat` and the proved copy open only to read.
  `uniq`, `sort`, `tee` and `shuf` open their output themselves.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

An opening in a mode that can create or change a file sets `other_visited`,
whatever the host answers. Openings to read and for metadata stay as they are.
Chapter 99 and the page's list of what a theorem does not say name the rule. The
handoff says for each of the modes what the host does to the file at the
opening, seen in a run, and on which side the mode therefore stands.

A model in which files change is not part of this. It comes with the first tool
whose proof needs it.

The conformance-validator votes on the chapter and its case.

## Acceptance

- **AC-1.** The theorem about `other_visited` in `empty_proof.ken` no longer
  checks, and its opposite does, for every host that agrees.
- **AC-2.** All laws of the package and the proof of the copy check as before,
  with no `Axiom`. A law that now needs the premise of a mode says so in words.
- **AC-3.** A conformance case for the changed paragraph is in the package from
  the start.
- **Mutation.** The mode ignored again makes AC-1 red. CI is green.

## Stop

- A proof on main needs such an opening to count as described.

Checks: 3 fired: the modes were listed from the prelude, the users of the model
by a search. 7 fired: AC-1 is the finding's own program.
