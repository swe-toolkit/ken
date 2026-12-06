# Shared translation preserves box area — seed cases

Format: `../../README.md`.
Spec: `spec/50-stdlib/67-geometry.md` §31, in Spec child
`9df2090d7aa97a86c6e75f6e2b76fb97bf61b71c`.
Architect AC-0: `evt_2ys6gnpdrxdb9`.

Status: authored expectations, not executed by CV. This seed targets the
public §31 contract and does not verify the generic proof body. CV ran no
tests or official conformance runner. No CI, publication, or landing is
claimed.

## Accepted open client and closed controls

The open client applies `(proof translate for area)` with all six
coordinates open. The same prefix has closed `Proved` controls for the
unit box, a high-corner move, and a matching both-corners move.

```ken
import Data.Numeric.Nat.Arithmetic (add)
import Algorithm.Geometry.NatBox (MkPoint, Box, MkBox, area)

const n0 : Nat = Zero
const n1 : Nat = Suc n0
const n2 : Nat = Suc n1
const n3 : Nat = Suc n2
const n4 : Nat = Suc n3
const n5 : Nat = Suc n4
const n6 : Nat = Suc n5
const n7 : Nat = Suc n6
const n8 : Nat = Suc n7
const n9 : Nat = Suc n8

theorem area_translate_open
      (lx : Nat) (ly : Nat) (hx : Nat) (hy : Nat) (dx : Nat) (dy : Nat)
    : Equal Nat
        (area (MkBox (MkPoint (add lx dx) (add ly dy)) (MkPoint (add hx dx) (add hy dy))))
        (area (MkBox (MkPoint lx ly) (MkPoint hx hy))) =
  (proof translate for area) lx ly hx hy dx dy

const unit_box : Box = MkBox (MkPoint n0 n0) (MkPoint n1 n1)
const high_moved_box : Box = MkBox (MkPoint n0 n0) (MkPoint n2 n2)
const both_moved_box : Box = MkBox (MkPoint n1 n1) (MkPoint n2 n2)

theorem unit_box_area_is_four :
  Equal Nat (area unit_box) n4 = Proved

theorem high_moved_box_area_is_nine :
  Equal Nat (area high_moved_box) n9 = Proved

theorem both_moved_box_area_matches_unit :
  Equal Nat (area both_moved_box) (area unit_box) = Proved
```

### `geometry/area-translate-open-client-and-closed-controls`

- spec: §31, `area::translate`.
- promise class: durable invariant.
- given: the complete prefix above, with `lx`, `ly`, `hx`, `hy`, `dx`, and
  `dy` open in `area_translate_open`.
- expect: accept the open law application and the three closed controls.
- measured: Architect AC-0 reports the open application and closed
  values in scratch; it did not execute this seed fence.
- claimed: a shared translation preserves area; the unit box has area 4,
  the high-moved box has area 9, and the both-moved box has the unit box's
  area.
- gap: the closed controls do not establish the generic law or verify its
  proof body.
- why: all six inputs remain open in the law application; the controls
  separately ground the concrete values used by the refused twin.

## A high-corner-only move is not a general area law

Start from a fresh copy of the complete accepted prefix above and append
only the following theorem. It uses the same six open coordinates and the
same public proof form as `area_translate_open`; only the low-corner
translation is absent.

```ken
theorem area_translate_high_corner_only
      (lx : Nat) (ly : Nat) (hx : Nat) (hy : Nat) (dx : Nat) (dy : Nat)
    : Equal Nat
        (area (MkBox (MkPoint lx ly) (MkPoint (add hx dx) (add hy dy))))
        (area (MkBox (MkPoint lx ly) (MkPoint hx hy))) =
  (proof translate for area) lx ly hx hy dx dy
```

### `geometry/area-translate-high-corner-only-refusal`

- spec: §31, `area::translate`.
- promise class: durable invariant.
- given: a fresh accepted prefix and the open high-corner-only twin above.
- expect: refuse the high-corner-only claim.
- measured: Architect AC-0 reports refusal of the corresponding scratch
  client; it did not execute this seed fence.
- controls: the accepted prefix has area 4 for `(0,0)-(1,1)` and area 9
  for `(0,0)-(2,2)`.
- claimed: moving only the high corner is not a general area-preservation
  law.
- gap: the concrete controls witness a counterexample but do not establish
  the generic theorem.
- why: the open twin differs from the accepted law only by omitting the
  low-corner translation; the closed values show the one-sided move can
  change area from 4 to 9. No diagnostic class or rejection stage is
  asserted.

## Evidence boundary and provenance

Architect AC-0 reports the accepted open client, closed controls, and
refused twin from scratch on `82739fc79eaa7b0a9b42463ad82e6264504ca90f`.
Those observations are not execution of these seed fences or the official
conformance runner. CV ran no tests or `ken check` on this child. No CI,
publication, or landing is claimed.

Provenance: first-party Ken Spec child
`9df2090d7aa97a86c6e75f6e2b76fb97bf61b71c`, Architect AC-0
`evt_2ys6gnpdrxdb9`, and first-principles inclusive-span arithmetic. No
external references, `local/refs`, or copyleft material were consulted.
