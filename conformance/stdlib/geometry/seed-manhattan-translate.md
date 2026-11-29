# Manhattan translation conformance seeds

Format: `../../README.md`.
Spec: `spec/50-stdlib/67-geometry.md` §26.
Architect AC-0: `evt_35fb53dnjpejn`.
Architect attached-API correction: `evt_4631wr3y14ty5`.

The accepted client is open in both points and both offsets, and applies
NatBox's public law `manhattan::translate`, attached to `manhattan`. Closed
controls give distance one before and after a shared translation, and distance
two after scaling.
Each refusal below starts from a fresh copy of the accepted prefix and adds
only its named theorem.

## Accepted open client and closed controls

### geometry/manhattan-translate-open-client-and-closed-controls

The shared accepted prefix is:

```ken
import Data.Numeric.Nat.Arithmetic (add, mul)
import Algorithm.Geometry.NatBox (Point, MkPoint, manhattan)

const zero : Nat = Zero
const one : Nat = Suc zero
const two : Nat = Suc one
const three : Nat = Suc two

theorem translated_distance_open
      (px : Nat) (py : Nat) (qx : Nat) (qy : Nat) (dx : Nat) (dy : Nat)
    : Equal Nat
        (manhattan (MkPoint (add px dx) (add py dy)) (MkPoint (add qx dx) (add qy dy)))
        (manhattan (MkPoint px py) (MkPoint qx qy)) =
  (proof translate for manhattan) px py qx qy dx dy

const p : Point = MkPoint zero zero
const q : Point = MkPoint one zero
const scaled_p : Point = MkPoint (mul zero (Suc one)) (mul zero (Suc one))
const scaled_q : Point = MkPoint (mul one (Suc one)) (mul zero (Suc one))

theorem original_distance_is_one : Equal Nat (manhattan p q) one = Proved

theorem scaled_distance_is_two : Equal Nat (manhattan scaled_p scaled_q) two = Proved

theorem translated_closed_distance_is_one :
  Equal Nat (manhattan (MkPoint (add zero two) (add zero three)) (MkPoint (add one two) (add zero three))) one =
  Proved
```

- promise class: durable invariant.
- given: a fresh program with the shared prefix above.
- expect: the open theorem is accepted by applying the attached public law
  `manhattan::translate`; the three closed theorems are accepted.
- controls: the original points have distance one, their scaling by two has
  distance two, and their shared translation has distance one.
- gap: the open client checks public-law usability, not the law's proof body
  or the package's trusted-base delta.
- why: the arbitrary inputs remain open in the accepted law application;
  closed controls independently pin the concrete values used below.

## The open client does not close by reflexivity

For this case, start from a fresh copy of the accepted prefix. Append only
this declaration, with the same type as `translated_distance_open`:

```ken
theorem reject_translate_by_computation
      (px : Nat) (py : Nat) (qx : Nat) (qy : Nat) (dx : Nat) (dy : Nat)
    : Equal Nat
        (manhattan (MkPoint (add px dx) (add py dy)) (MkPoint (add qx dx) (add qy dy)))
        (manhattan (MkPoint px py) (MkPoint qx qy)) =
  Refl
```

### geometry/manhattan-translate-open-refl-refusal

- promise class: durable invariant.
- spec: `spec/50-stdlib/67-geometry.md` §26.
- given: the fresh accepted prefix plus the same open theorem, closed with
  `Refl` instead of `manhattan::translate`.
- expect: `TypeMismatch` at the appended theorem's `Refl`; the open sides
  are not convertible.
- claimed: this row shows the equality does not close by reflexivity.
- gap: the refusal does not show the equality false; the accepted law row is
  positive evidence for arbitrary common translation.
- why: only the proof terminal changes, while the arbitrary point and offset
  inputs remain open.

## Scaling is not a shared translation

For this case, start from another fresh copy of the accepted prefix and
append only the scaling twin:

```ken
theorem reject_scaling_preserves_distance :
  Equal Nat (manhattan scaled_p scaled_q) (manhattan p q) = Proved
```

### geometry/manhattan-scaling-does-not-preserve-distance

- promise class: durable invariant.
- spec: `spec/50-stdlib/67-geometry.md` §26.
- given: the fresh accepted prefix plus the scaling twin above.
- expect: the scaling twin is rejected at its own theorem with
  `KernelRejected`.
- controls: in the same accepted prefix, the original distance is one and
  the distance after scaling both points by two is two. The translated
  distance control remains one.
- claimed: Manhattan distance is not invariant under positive scaling.
- gap: the refusal alone is not a falsity witness. The closed values, not
  the open `Refl` refusal, establish that the scaling claim is false.
- why: the scaling twin asserts equality of the closed values two and one;
  the separate controls expose those unequal endpoints.

## Provenance and evidence boundary

This seed follows Architect AC-0 `evt_35fb53dnjpejn` and the attached-API
correction `evt_4631wr3y14ty5`. The approved Spec-child §26 at
`9e9d18fc4c27e92544d54626985098312d46557c` has the same-base property
contract; its flat API name is superseded by the correction, and its approval
does not cover this respin. Its parent is the seed's assigned base. No
reference implementations were consulted; there was no copyleft contact.
Architect AC-0 reports scratch observations for the original client, closed
controls, and both refusals; the correction reports the attached-client form
and its observed refusal behavior. These are authored expectations, not
execution of this CV child or official-runner results. CV ran no tests or
builds, and no official conformance runner, CI, assembly, or landing is
claimed.
