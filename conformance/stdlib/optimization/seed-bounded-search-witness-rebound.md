# A found witness is the result at any bound above it

Format: `../../README.md`.
Spec target: `spec/50-stdlib/72-optimization.md` §2.10, as ruled by
Architect AC-0 `evt_6kdspad1vw2xm` on exact base
`3ac4e7e754d17346235a9fd9a82b757d57b2897d`.
Frame: `docs/program/issues/SPEC-OPTIMIZATION-FIND-BELOW-WITNESS-REBOUND.md`,
read from bundle commit `9d2e63de7` for framing only.

The assigned base predates the independent §2.10 Spec child. This seed
records AC-0's settled contract; it does not claim that the Spec child has
assembled or landed. The seed is an authored expectation, not official
conformance-runner execution. No tests, seed runner, CI, publication or landing
are claimed.

For the predicate `above_two`, the first hit is `three`. Therefore a search
below `ten` and a search below `four` both return `Some three`, while a search
below `three` returns `None`. The open law client leaves the predicate and all
bounds open; it must use the law rather than compute a particular result.

## Accepted client

The accepted client has one source fence. Its law application is open in
`p`, `bound`, `other` and `n`, with the order premise first. The closed controls
show the results below `three`, `four` and `ten`; the closed law application
moves the witness from ten to four. `control_ten_to_four` is the same-form
positive control for the refused twin.

```ken
import Algorithm.Optimization.BoundedSearch
  (find_below, find_below_witness_rebound)

import Data.Numeric.Nat.Order (lt_nat)

const two : Nat = Suc (Suc Zero)
const three : Nat = Suc two
const four : Nat = Suc three
const ten : Nat = Suc (Suc (Suc (Suc (Suc (Suc four)))))

fn above_two (n : Nat) : Bool = lt_nat two n

theorem witness_rebound_open
      (p : Nat → Bool) (bound : Nat) (other : Nat) (n : Nat)
    : Equal Bool (lt_nat n other) True
      → Equal (Option Nat) (find_below p bound) (Some Nat n)
      → Equal (Option Nat) (find_below p other) (Some Nat n) =
  find_below_witness_rebound p bound other n

theorem found_below_ten
    : Equal (Option Nat) (find_below above_two ten) (Some Nat three) =
  Proved

theorem found_below_four
    : Equal (Option Nat) (find_below above_two four) (Some Nat three) =
  Proved

theorem none_below_three
    : Equal (Option Nat) (find_below above_two three) (None Nat) =
  Proved

theorem rebound_ten_to_four
    : Equal (Option Nat) (find_below above_two four) (Some Nat three) =
  find_below_witness_rebound above_two ten four three Proved found_below_ten

theorem control_ten_to_four
    : Equal (Option Nat) (find_below above_two ten) (Some Nat three)
      → Equal (Option Nat) (find_below above_two four) (Some Nat three) =
  λfound. Proved
```

### `stdlib/optimization/bounded-search-witness-rebound-open`

- promise class: durable invariant.
- spec: §2.10, per Architect AC-0.
- given: arbitrary `p`, `bound`, `other` and `n`, with premises
  `Equal Bool (lt_nat n other) True` followed by
  `Equal (Option Nat) (find_below p bound) (Some Nat n)`.
- expect: the open client accepts by applying
  `find_below_witness_rebound p bound other n`.
- measured: Architect AC-0's isolated D0 reports that this open claim
  accepts by the law application. Replacing the body with `Refl`, `Proved`
  or the observed-result premise alone refuses in scratch.
- claimed: if an observed `Some n` below `bound` satisfies `n < other`,
  the search below `other` returns that same `Some n`; no order between the
  two bounds is needed.
- gap: an open law client does not verify the theorem body or test its trust
  boundary.
- why: the predicate and all bounds remain open, so a specific search result
  cannot close the accepted row by computation.

### `stdlib/optimization/bounded-search-witness-rebound-controls`

- promise class: durable invariant.
- spec: §2.4, §2.10 and Architect AC-0's closed controls.
- given: use the same `above_two` predicate and separate bounds `three`,
  `four` and `ten` from the accepted client.
- expect: `find_below above_two three` is `None`; the searches below `four`
  and `ten` are each `Some three`. Each direct equality is closed by `Proved`.
- control: the strict predicate is `two < n`; thus `three` is the first hit,
  the bound-three range excludes it, and the other two bounds include it.
- why: these independent closed results establish the true observation and
  false conclusion used by the premise-dropped twin.

### `stdlib/optimization/bounded-search-witness-rebound-downward`

- promise class: durable invariant.
- spec: §2.10 and Architect AC-0.
- given: apply the law to `above_two`, moving the observed result below `ten`
  to the target bound `four`. On the same accepted prefix, attempt the
  same-form `control_ten_to_four` direct claim.
- expect: `rebound_ten_to_four` accepts with the true order premise
  `three < four` and `found_below_ten`; `control_ten_to_four` also accepts by
  `Proved` without citing the law.
- control: the closed results below four and ten independently compute to
  `Some three`.
- why: the closed law application exercises the downward witness case; the
  same-form direct control prevents a false refusal from masquerading as a
  premise-specific result.

## Refused twin: drops only the order premise

The refused input is a fresh copy of the entire accepted client above, with
only the false claim appended. It keeps the observed-result premise true, but
claims the result below `three`, where the independent control computes
`None`. The same-form control at `four` accepts on the repeated prefix.

```ken
import Algorithm.Optimization.BoundedSearch
  (find_below, find_below_witness_rebound)

import Data.Numeric.Nat.Order (lt_nat)

const two : Nat = Suc (Suc Zero)
const three : Nat = Suc two
const four : Nat = Suc three
const ten : Nat = Suc (Suc (Suc (Suc (Suc (Suc four)))))

fn above_two (n : Nat) : Bool = lt_nat two n

theorem witness_rebound_open
      (p : Nat → Bool) (bound : Nat) (other : Nat) (n : Nat)
    : Equal Bool (lt_nat n other) True
      → Equal (Option Nat) (find_below p bound) (Some Nat n)
      → Equal (Option Nat) (find_below p other) (Some Nat n) =
  find_below_witness_rebound p bound other n

theorem found_below_ten
    : Equal (Option Nat) (find_below above_two ten) (Some Nat three) =
  Proved

theorem found_below_four
    : Equal (Option Nat) (find_below above_two four) (Some Nat three) =
  Proved

theorem none_below_three
    : Equal (Option Nat) (find_below above_two three) (None Nat) =
  Proved

theorem rebound_ten_to_four
    : Equal (Option Nat) (find_below above_two four) (Some Nat three) =
  find_below_witness_rebound above_two ten four three Proved found_below_ten

theorem control_ten_to_four
    : Equal (Option Nat) (find_below above_two ten) (Some Nat three)
      → Equal (Option Nat) (find_below above_two four) (Some Nat three) =
  λfound. Proved

-- Refuse: the observed hit at ten does not carry to the equal bound three.
theorem refuse_rebound_ten_to_three
    : Equal (Option Nat) (find_below above_two ten) (Some Nat three)
      → Equal (Option Nat) (find_below above_two three) (Some Nat three) =
  λfound. Proved
```

### `stdlib/optimization/bounded-search-witness-rebound-without-order-refused`

- promise class: durable invariant.
- spec: §2.10 and Architect AC-0.
- given: the full accepted client prefix, followed only by
  `refuse_rebound_ten_to_three`.
- expect: the prefix accepts; the appended theorem is refused within its own
  declaration with `KernelRejected(TypeMismatch)`. Do not pin a finer span,
  a GlobalId or diagnostic wording.
- measured: Architect AC-0's isolated D0 reports the observed premise is true
  (`find_below above_two ten = Some three`), while the target result is false
  (`find_below above_two three = None`). The same-form direct control at four
  accepts on the same prefix.
- claimed: a reported witness does not carry to a bound that is not above it.
- gap: this one counterexample does not characterize every predicate or pair
  of bounds for which the premise is false.
- why: the refusal is due to the missing order premise, not a false observed
  result or a generally rejected proof form.

## Evidence boundary

Architect AC-0 `evt_6kdspad1vw2xm` reports an isolated D0 on exact base
`3ac4e7e754d17346235a9fd9a82b757d57b2897d`, with `arch_d0_rebound.rs` 1/1,
rc 0, no added `Axiom`, and exact trusted `GlobalId` sets unchanged (114 →
114). The open law application accepts; its `Refl`, `Proved` and observed-
result-only probes refuse in scratch. The closed controls compute as stated,
and the premise-dropped twin is refused within its declaration. These are
Architect scratch results, not execution of this committed seed or of the
official conformance runner. No tests, seed runner, assembled AC-T, CI,
publication or landing are claimed. No external references were consulted.
