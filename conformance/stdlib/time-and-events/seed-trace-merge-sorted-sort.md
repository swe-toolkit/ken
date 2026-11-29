# Merging sorted traces is sorting their append — seed cases

Format: `../../README.md`.
Spec: `spec/50-stdlib/69-time-and-events.md` §26.

These authored source cases target the checked generic
`trace_merge_sorted_sort` law. The accepted client is open in both input
traces. A closed twin separates stability from membership: both sides contain
the same two events, but in opposite orders.

Architect AC-0 checked the generic proof and closed controls in scratch on
`5990af398872a53d69cad0dfa75d5df7f81e2e92`, with no trust-identity change.
That is not execution of this seed or the official conformance runner. This
seed is authored expectation, not runner evidence; no CI, publication, landing,
or landed trust measurement is claimed.

## Shared prefix

Use this prefix for each case independently. Both events have time 1 and
distinct payloads. The controls establish the left-biased merge order and the
stable sort order of the reversed append before the refused twin.

```ken
import Data.Collections.Derived (sort, list_append)

import Data.Time.EventTrace
  (Event, MkEvent, event_before, trace_merge, trace_merge_sorted_sort)

data Source : Type where {
  SourceA : Source;
  SourceB : Source
}

const event_a : Event Source = MkEvent Source (Suc Zero) SourceA

const event_b : Event Source = MkEvent Source (Suc Zero) SourceB

const only_a : List (Event Source) = Cons (Event Source) event_a (Nil (Event Source))

const only_b : List (Event Source) = Cons (Event Source) event_b (Nil (Event Source))

const a_then_b : List (Event Source) = Cons (Event Source) event_a only_b

const b_then_a : List (Event Source) = Cons (Event Source) event_b only_a

theorem merge_keeps_a_first
    : Equal
        (List (Event Source))
        (trace_merge
          Source
          (sort (Event Source) (event_before Source) only_a)
          (sort (Event Source) (event_before Source) only_b))
        a_then_b =
  Refl

theorem swapped_sort_puts_b_first
    : Equal
        (List (Event Source))
        (sort (Event Source) (event_before Source) (list_append (Event Source) only_b only_a))
        b_then_a =
  Refl
```

## stdlib/time-and-events/sorted-merge-equals-sorted-append

- spec: §26, `trace_merge_sorted_sort`.
- promise class: durable invariant.
- given: arbitrary open lists `xs` and `ys` of `Event Source`.
- expect: accept `open_sorted_merge` by applying the public law.
- measured: the law application at the exact generic type, with no ordering
  premises.
- claimed: the theorem applies to arbitrary finite traces after sorting each
  input.
- gap: this client does not prove the generic theorem or measure the trusted
  base.
- why: both input traces remain open, so computation alone cannot establish
  the equality.

Append this block to a fresh copy of the shared prefix:

```ken
theorem open_sorted_merge
      (xs : List (Event Source)) (ys : List (Event Source))
    : Equal
        (List (Event Source))
        (trace_merge
          Source
          (sort (Event Source) (event_before Source) xs)
          (sort (Event Source) (event_before Source) ys))
        (sort (Event Source) (event_before Source) (list_append (Event Source) xs ys)) =
  trace_merge_sorted_sort Source xs ys
```

With the same type and a fresh copy of the prefix, replacing the law body by
`Refl` refuses because the sides are not convertible; replacing it by `Proved`
refuses with `KernelRejected TypeMismatch`. These are controls for the claim
that the open client needs the law.

## stdlib/time-and-events/reject-swapped-sorted-append

- spec: §26, `trace_merge_sorted_sort` and its stable tie behavior.
- promise class: durable invariant.
- given: the two one-event traces in the shared prefix, each stamped at time 1.
- expect: refuse `twin_swapped` with `KernelRejected TypeMismatch`, bounded to
  its declaration. The same claim with `Proved` refuses with
  `KernelRejected TypeMismatch`; with `Refl` it refuses with `TypeMismatch`
  at the `Refl` token.
- measured: the closed controls produce `a_then_b` for the merge and
  `b_then_a` for sorting the swapped append; the refused law-based twin claims
  these lists equal.
- claimed: the law preserves the left-biased stable order on equal-time
  events; it does not permit swapping the append operands.
- gap: the finite witness does not prove the generic law or test all ties.
- why: the controls show both results contain the same two events, so refusal
  witnesses order, not membership.

Append this block to a fresh copy of the shared prefix, without the accepted
block:

```ken
theorem twin_swapped
    : Equal
        (List (Event Source))
        (trace_merge
          Source
          (sort (Event Source) (event_before Source) only_a)
          (sort (Event Source) (event_before Source) only_b))
        (sort (Event Source) (event_before Source) (list_append (Event Source) only_b only_a)) =
  trace_merge_sorted_sort Source only_a only_b
```

An open swapped-append claim is not included as the discriminator: it can refuse
from neutral non-convertibility even when true. The closed controls above make
the false order claim independently observable.
