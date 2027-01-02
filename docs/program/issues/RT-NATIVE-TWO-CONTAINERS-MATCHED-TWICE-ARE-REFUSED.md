---
id: RT-NATIVE-TWO-CONTAINERS-MATCHED-TWICE-ARE-REFUSED
title: "A fold that matches two containers of children twice each built natively before UNION-97 and is refused since (E0079)"
status: active
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-CHILDREN-RESULTS-SHARED]
blocks: []
github: null
origin: "Adversary evt_1dn81r74tsqj7, 2027-01-02, on UNION-97; built again and Steward-framed the same day. Regression."
---

# Two containers, each matched twice

## Objective

A program that the native build accepted before UNION-97 is accepted again, and a
container that is matched twice is still opened once.

## Fixed inputs

- **The program** `refused.ken`, in
  `/workspaces/ken/tmp/adversary-scratch/two-containers-matched-twice-are-refused/`
  (copy it): a node with `Bx R` and `List R`, each matched twice. It ends with 13
  and 34 under `ken run` and with the compiler of UNION-94. That of UNION-97 refuses
  it with E0079, `checked_computational_ih_outside_its_frame`.
- **The cause is the package** `RT-NATIVE-CHILDREN-RESULTS-SHARED`: with its switch
  off the program builds. Its limit on growth is not the reason.
- **Opened by hand** in either order, the program builds.

## Acceptance

- **AC-0 (Architect), before code.** The step that makes the refusal, and the repair.
- **AC-1.** `refused.ken` builds and equals `ken run`, and its five controls stay.
- **AC-2.** The same with three containers, and with two of one type.
- **AC-3.** At least 300 random folds over two and three containers, each matched
  twice: none is refused that builds with the package switched off, and each equals
  `ken run`.
- The rows of `rt_native_children_results_shared` stay green. CI is green.

## Stop

- Opening a container and accepting every older program exclude each other.

Checks: 4 fired: the program was built and run with the compilers of UNION-94 and
UNION-97.
