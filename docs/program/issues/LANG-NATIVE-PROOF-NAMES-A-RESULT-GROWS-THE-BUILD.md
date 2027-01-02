---
id: LANG-NATIVE-PROOF-NAMES-A-RESULT-GROWS-THE-BUILD
title: "A native build gets slower with every level of a tree if the proof in a fold's answer names a child's result more than once, although no proof is compiled"
status: merged
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-FOLD-THAT-ANSWERS-DATA-GROWS-THE-BUILD]
blocks: [RT-NATIVE-A-TABLE-IS-COMPILED-WHERE-IT-IS-USED]
github: null
origin: "Architect 2027-01-01, evt_5dg8smkg4gwta, found in the review of LANG-NATIVE-FOLD-THAT-ANSWERS-DATA-GROWS-THE-BUILD; the same on UNION-83. Steward-framed the same day. L1."
---

# A proof costs the build nothing that grows with the tree

## Objective

A fold that answers a value and a proof about it builds about as fast as the same
fold without the proof.

## Fixed inputs

- **Measured** (processor time; the object is the same with both compilers):

| The proof | Levels of the value | FOLD-DATA | UNION-83 |
|---|---|---|---|
| names the result once | 8 | 1.6 s | 1.7 s |
| twice | 4, 6, 8 | 1.5, 1.8, 2.7 s | 1.6, 1.7, 2.7 s |
| four nested pairs, two proofs that each name it six times | 1, 2, 3 | 1.5, 1.7, 6.2 s | 1.5, 1.8, 6.4 s |
| the same | 4 | no program after 20 s | not run |

- **`ken run` answers all of them,** and no part of the proof is in the object.
- **Ordinary code:** a fold that returns a number with the evidence that it is in
  bounds is the usual shape of a verified program.
- **Not known:** which step of the build does the work. The factor per level is
  about the number of times that the proof names the result.
- **Programs:** `/workspaces/ken/.scratch/arch-folddata/p/`, `h_n*.ken` and
  `f_d4p2n2_*.ken`. `three.sh NAME` in the folder above builds and compares them.
  Copy them before running them.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Which step walks the proof at each level, and
  where it is cut off. A proof is still checked by the kernel once.
- **AC-1.** The programs of the table build in at most twice the time of their
  twin without the proof, also the last one.
- **AC-2.** The object of each stays the same, octet by octet.
- **AC-3.** A wrong proof in the same place is refused as before.
- **Mutation.** The cut removed turns AC-1 red. CI is green.

## Stop

- The cut would leave a proof that the kernel has not checked.

Checks: 6 fired: the numbers are the Architect's, from eight programs; I ran none
of them again.
