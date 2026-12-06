# Gcd has a right-zero identity — seed cases

Format: `../../README.md`.
Spec: `spec/50-stdlib/68-numerical.md` §31.
Frame: `SPEC-NUMERICAL-GCD-ZERO-IDENTITY`.
Architect AC-0: `evt_shc4sgcyctmt`.

Status: authored expectations, not executed by CV. These cases exercise the
open right-zero law, its left-zero derivation through commutation, closed
controls, and false twins with matching positive controls. They do not verify
the generic proof body or characterize gcd's search strategy. AC-0's scratch
checks are evidence about its own probes, not execution of these seed fences
or the official conformance runner.

## Accepted open law and closed controls

This is the accepted prefix used by both refused twins. The twin cases each use
a fresh copy of this prefix and append only their own declaration.

```ken
import Algorithm.Numeric.Gcd (gcd, Divides, MkDivides, divides_gcd, gcd_divides_left, gcd_divides_right)
import Core.Logic.Transport (trans)

theorem gcd_zero_right (a : Nat) : Equal Nat (gcd a Zero) a = (proof zero_r for gcd) a

theorem gcd_zero_left (b : Nat) : Equal Nat (gcd Zero b) b = trans Nat (gcd Zero b) (gcd b Zero) b ((proof comm for gcd) Zero b) ((proof zero_r for gcd) b)

const four : Nat = Suc (Suc (Suc (Suc Zero)))

theorem gcd_four_zero : Equal Nat (gcd four Zero) four = Proved

theorem gcd_zero_zero : Equal Nat (gcd Zero Zero) Zero = Proved

theorem gcd_four_zero_law : Equal Nat (gcd four Zero) four = (proof zero_r for gcd) four
```

### stdlib/numerical/gcd-zero-right-open-law

- spec: §31, attached `zero_r for gcd`.
- promise class: durable invariant.
- given: the accepted prefix above, with `a` open in `gcd_zero_right`.
- expect: the open law application accepts.
- measured: Architect AC-0 reports the law application accepted in scratch;
  it did not execute this seed fence.
- claimed: for open `a`, the public attached proof establishes
  `Equal Nat (gcd a Zero) a` without an additional premise.
- gap: applying the public proof does not verify its generic body.
- why: the client applies the exact §31 law with `a` open; the closed values
  alone cannot establish that general application.

### stdlib/numerical/gcd-zero-left-via-commutation

- spec: §31, `zero_r for gcd` composed with §30 `comm for gcd`.
- promise class: durable invariant.
- given: the accepted prefix above, with `b` open in `gcd_zero_left`.
- expect: the left-zero equation accepts using only public `comm`, public
  `zero_r`, and `trans`.
- measured: Architect AC-0 reports the separate open derivation accepted in
  scratch; it did not execute this seed fence.
- claimed: clients can derive `Equal Nat (gcd Zero b) b` from the right-zero
  law and commutation.
- gap: this client does not check the catalog's complete public export set.
- controls: the body uses `(proof comm for gcd) Zero b` followed by
  `(proof zero_r for gcd) b`; it does not apply a separate left-zero law.
- why: the equality follows by transitivity through `gcd b Zero`.

### stdlib/numerical/gcd-zero-closed-controls

- spec: §31, closed right-zero instances.
- promise class: durable invariant.
- given: the accepted prefix above, including `four`.
- expect: `gcd_four_zero` and `gcd_zero_zero` accept by `Proved`, with results
  four and Zero respectively; `gcd_four_zero_law` also accepts by applying
  `zero_r` at four.
- measured: Architect AC-0 reports the two `Proved` controls and the law
  application accepted in scratch; it did not execute this seed fence.
- claimed: `gcd 4 Zero = 4` and `gcd Zero Zero = Zero`; the law also applies
  at the closed value four.
- gap: these closed controls do not establish the generic law body or its
  behavior for other inputs.
- controls: the closed `Proved` claims use the same proof form at four and
  zero; the separate law application checks the attached proof at four.

## Same-form right-zero control at zero

This measured control is a separate source fence, not part of the accepted
prefix used by the false twins.

```ken
import Algorithm.Numeric.Gcd (gcd, Divides, MkDivides, divides_gcd, gcd_divides_left, gcd_divides_right)

theorem gcd_zero_zero_law : Equal Nat (gcd Zero Zero) Zero = (proof zero_r for gcd) Zero
```

### stdlib/numerical/gcd-zero-law-at-zero-control

- spec: §31, attached `zero_r for gcd`, including the zero instance.
- promise class: durable invariant.
- given: the source fence above.
- expect: `gcd_zero_zero_law` accepts using the same attached-law form as the
  open false twin below.
- measured: Architect AC-0 reports applying the law at Zero accepted in
  scratch; it did not execute this seed fence.
- claimed: the law application is valid at `a = Zero`.
- gap: this single instance does not establish the law for every `a`.
- controls: the open true claim applies the same law at open `a`; the false
  twin changes the claimed endpoint to Zero for all `a`.

## Refuse the false open law application

Use a fresh copy of the complete accepted prefix above and append only this
twin in its own source fence.

```ken
theorem gcd_zero_is_zero (a : Nat) : Equal Nat (gcd a Zero) Zero = (proof zero_r for gcd) a
```

### stdlib/numerical/gcd-zero-false-open-law-refused

- spec: §31, `zero_r for gcd`.
- promise class: durable invariant.
- given: a fresh accepted prefix, followed by `gcd_zero_is_zero` alone.
- expect: it is refused with `KernelRejected(TypeMismatch)` within its own
  declaration; the refusal span covers its proof token. Do not pin an exact
  span, diagnostic wording, or `GlobalId`.
- measured: Architect AC-0 reports this refusal in the twin's declaration,
  with the span covering its proof token; it did not execute this seed fence.
- claimed: the universal claim that `gcd a Zero` equals Zero is false;
  it fails at `a = four`.
- gap: the open twin and one counterexample do not characterize every false
  use of the law.
- controls: `gcd_zero_right` accepts the same attached proof form with the
  correct endpoint `a`; `gcd_zero_zero_law` accepts that form at `a = Zero`;
  `gcd_four_zero` establishes the value four at `a = 4`.
- why: the law's right endpoint is `a`, not Zero. At four, the claimed
  equality is false; the refusal is not a limitation of the proof form.

## Refuse the false closed value

Use another fresh copy of the complete accepted prefix above and append only
the closed twin in its own source fence.

```ken
theorem gcd_four_zero_is_zero : Equal Nat (gcd four Zero) Zero = Proved
```

### stdlib/numerical/gcd-zero-false-closed-value-refused

- spec: §31, `gcd 4 Zero = 4`.
- promise class: durable invariant.
- given: a fresh accepted prefix, followed by `gcd_four_zero_is_zero` alone.
- expect: it is refused with `KernelRejected(TypeMismatch)` within its own
  declaration; the refusal span covers its proof token. Do not pin an exact
  span, diagnostic wording, or `GlobalId`.
- measured: Architect AC-0 reports this refusal in the twin's declaration,
  with the span covering its proof token; it did not execute this seed fence.
- claimed: the closed value of `gcd four Zero` is not Zero.
- gap: this one false value claim does not characterize other inputs.
- controls: `gcd_four_zero` accepts the same expression and `Proved` form
  with the correct endpoint `four`; `gcd_zero_zero` gives the true zero
  instance.
- why: at four, the right-zero identity gives `four`, so the claim that the
  result is Zero is false.

## Evidence boundary and provenance

Architect AC-0 checked scratch probes on landed main `22bbf8683`, including
`ken check` and formatting. Its accepted prefix, law applications, closed
controls, false twins, and unchanged trusted identity set are scratch evidence;
this CV-authored seed and the official conformance runner were not executed.
Bare open `Refl` and `Proved` probes are not refusal promises and are not
encoded as refusals. No official conformance execution, CI, publication, or
landing is claimed.

Provenance: first-party Ken materials only—the Steward frame, Spec child
`cbbcb34fe64297d72d3eb7dd0ebb6dbf1e7873b7`, Architect AC-0
`evt_shc4sgcyctmt`, the existing Gcd catalog and seed, and first principles.
No external references, `local/refs`, or copyleft material were consulted.
