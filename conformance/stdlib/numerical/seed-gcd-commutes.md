# Gcd is public and commutes

Format: `../../README.md`.
Spec: `spec/50-stdlib/68-numerical.md` §30.
Architect AC-0: `evt_5yrxaw368m5j`.

Status: authored expectation; not executed by CV. The seed targets §30's
public API, which is absent from the assigned base and specified in the
separate Spec child. The cases exercise public clients and closed results;
they do not verify the generic law's proof body or gcd's search strategy.
No official conformance execution, CI, publication, or landing is claimed.

## Accepted public client and controls

This is the complete accepted prefix from AC-0 §4. It applies the attached
commutation law with both inputs open, builds public `Divides` witnesses,
and checks the three closed gcd results.

```ken
import Algorithm.Numeric.Gcd (gcd, Divides, MkDivides, divides_gcd, gcd_divides_left, gcd_divides_right)

theorem gcd_commutes (a : Nat) (b : Nat) : Equal Nat (gcd a b) (gcd b a) = (proof comm for gcd) a b

fn gcd_left_witness (a : Nat) (b : Nat) : Divides (gcd a b) a = gcd_divides_left a b

fn common_divides_gcd (d : Nat) (a : Nat) (b : Nat) (da : Divides d a) (db : Divides d b) : Divides d (gcd b a) =
  divides_gcd d b a db da

const two : Nat = Suc (Suc Zero)
const four : Nat = Suc (Suc two)
const six : Nat = Suc (Suc four)
const eight : Nat = Suc (Suc six)

theorem gcd_four_six : Equal Nat (gcd four six) two = Proved

theorem gcd_six_four : Equal Nat (gcd six four) two = Proved

theorem gcd_four_eight : Equal Nat (gcd four eight) four = Proved

const two_divides_gcd_four_six : Divides two (gcd four six) =
  divides_gcd two four six (MkDivides two four two Proved) (MkDivides two six (Suc two) Proved)
```

### stdlib/numerical/gcd-commutes-open-law-and-public-contract

- spec: `spec/50-stdlib/68-numerical.md` §30.
- promise class: durable invariant.
- given: the accepted source prefix above.
- expect: the prefix is accepted, including the open `gcd_commutes` law
  application, public `Divides` clients, and the three closed results.
- measured: AC-0's scratch check accepted this prefix; it did not execute
  this Markdown seed or the official conformance runner.
- claimed: clients can use the public divisibility contract and attached
  commutation law, and can construct their own divisibility witnesses.
- gap: these clients do not verify the generic law's proof body or
  characterize gcd's implementation or search strategy.
- controls: `gcd_four_six` and `gcd_six_four` both equal `two`;
  `gcd_four_eight` equals `four`. `two_divides_gcd_four_six` constructs
  both premises with public `MkDivides` and applies `divides_gcd`.
- why: the open theorem applies the public law; the witness clients
  exercise the exported data constructor and contract functions.

## Refuse the same-form left-result twin

Use a fresh copy of the complete accepted prefix above and append only the
twin below.

```ken
theorem gcd_is_left (a : Nat) (b : Nat) : Equal Nat (gcd a b) a = (proof comm for gcd) a b
```

### stdlib/numerical/gcd-is-left-law-application-refused

- spec: `spec/50-stdlib/68-numerical.md` §30.
- promise class: durable invariant.
- given: a fresh accepted prefix, followed by the twin alone.
- expect: `gcd_is_left` is refused with `KernelRejected(TypeMismatch)`
  within its declaration. Do not pin a span or diagnostic message.
- measured: AC-0's scratch check reported that refusal in the twin's
  declaration; CV did not rerun it.
- claimed: the commutation law does not establish that `gcd a b` equals
  the left input `a`.
- gap: one false law application does not characterize all incorrect
  uses of the gcd contract.
- controls: `gcd_commutes` applies the same law to its specified right
  endpoint and is accepted. The closed controls show `gcd 6 4 = 2`, so
  the left-result claim is false at `(6, 4)`; they also show
  `gcd 4 8 = 4`, where equality with the left input happens to hold.
- why: the law's right endpoint is `gcd b a`, not `a`; the closed
  counterexample grounds the refusal in behavior, not in a claimed
  proof-form limitation.

## Evidence boundary and provenance

AC-0 measured that bare `Refl` and bare `Proved` do not close the open
`gcd_commutes` goal. Those are probe observations, not refusal promises;
this seed does not assert either proof form is refused. AC-0 also measured
the optional closed twin claiming `gcd six four = six` as refused; it is
not included as a conformance case. No particular quotient witness
returned by the public contract functions or fuel-search behavior is
pinned beyond §30's public contract.

Provenance: first-party Ken materials only—Architect AC-0
`evt_5yrxaw368m5j`, Spec §30 child
`704f1642d15a98fde3b20584f28a49b1fdb5d7a6` (context only; not included),
and the assigned-base conformance README and numerical seed format. No
external references, `local/refs`, or copyleft material were consulted.
