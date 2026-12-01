# Merging sorted batches is sorting their concatenation

Format: `../../README.md`.
Spec: `spec/50-stdlib/69-time-and-events.md` §27.

These authored source cases target the checked generic
`trace_merge_all_sorted_sort` law. The accepted client leaves `traces`
open and closes only through the public law. Closed controls distinguish
per-batch sorting from merging an unsorted batch and check tie order across
batches. The examples do not establish the generic theorem or a trust
measurement.

Architect AC-0 `evt_5dm74832e5xh9` checked the generic law and these
closed controls in scratch on `12fb4cb4671bd8cba9c468c99c9c7134b2023382`.
That scratch check did not execute the authored seed or the official
conformance runner. Foundation reported that local package test
`cat_time_merge_all_sorted_sort` passed 4/4 on assembled candidate
`859216e8824380c418cbfe27df96a651a16b42fe`, including the corresponding
accepted and refusal/control fixtures. That package test is not official
conformance-runner execution. No CI, publication, landing, or landed trust
measurement is claimed. No diagnostic reason strings are pinned. No
references were consulted.

## Shared prefix

Use this prefix independently for each case. The first two controls expose
the one-batch order difference. The last two expose the earlier-batch tie
order on both sides; none uses the new law.

```ken
import Data.Collections.Derived (sort, map, list_concat)

import Data.Time.EventTrace
  (Event, MkEvent, event_before, trace_merge_all, trace_merge_all_sorted_sort)

data Source : Type where {
  SourceA : Source;
  SourceB : Source;
  SourceX : Source
}

const late : Event Source = MkEvent Source (Suc (Suc Zero)) SourceA

const early : Event Source = MkEvent Source (Suc Zero) SourceB

const early_then_late : List (Event Source) =
  Cons (Event Source) early (Cons (Event Source) late (Nil (Event Source)))

const late_then_early : List (Event Source) =
  Cons (Event Source) late (Cons (Event Source) early (Nil (Event Source)))

const one_batch : List (List (Event Source)) =
  Cons (List (Event Source)) late_then_early (Nil (List (Event Source)))

theorem merge_unsorted_batch_keeps_order
    : Equal (List (Event Source)) (trace_merge_all Source one_batch) late_then_early =
  Refl

theorem sort_concat_puts_early_first
    : Equal
        (List (Event Source))
        (sort (Event Source) (event_before Source) (list_concat (Event Source) one_batch))
        early_then_late =
  Refl

const tie_a : Event Source = MkEvent Source (Suc Zero) SourceA

const tie_b : Event Source = MkEvent Source (Suc Zero) SourceB

const third : Event Source = MkEvent Source (Suc (Suc (Suc Zero))) SourceX

const first_batch : List (Event Source) =
  Cons (Event Source) third (Cons (Event Source) tie_a (Nil (Event Source)))

const second_batch : List (Event Source) = Cons (Event Source) tie_b (Nil (Event Source))

const two_batches : List (List (Event Source)) =
  Cons
    (List (Event Source))
    first_batch
    (Cons (List (Event Source)) second_batch (Nil (List (Event Source))))

const a_b_third : List (Event Source) =
  Cons
    (Event Source)
    tie_a
    (Cons (Event Source) tie_b (Cons (Event Source) third (Nil (Event Source))))

theorem merge_sorted_tie_keeps_first_batch_first
    : Equal
        (List (Event Source))
        (trace_merge_all
          Source
          (map
            (List (Event Source))
            (List (Event Source))
            (sort (Event Source) (event_before Source))
            two_batches))
        a_b_third =
  Refl

theorem sort_concat_tie_keeps_first_batch_first
    : Equal
        (List (Event Source))
        (sort (Event Source) (event_before Source) (list_concat (Event Source) two_batches))
        a_b_third =
  Refl
```

## stdlib/time-and-events/sorted-batches-merge-is-sorted-concatenation

- spec: §27, `trace_merge_all_sorted_sort`.
- promise class: durable invariant.
- given: arbitrary open `traces : List (List (Event Source))`.
- expect: accept `open_sorted_batches` by applying the public law.
- measured: the exact generic law application; `traces` remains open.
- claimed: sorting every input batch before merging yields the sort of
  their concatenation, with no ordering premise on the batches.
- gap: this client does not prove the generic theorem or measure the
  trusted base.
- why: computation cannot close the equation for open batches. On a fresh
  prefix, replacing the law body separately with `Refl` or `Proved` refuses.
  Those controls establish that the accepted client relies on the law.

Append this block to a fresh copy of the shared prefix:

```ken
theorem open_sorted_batches
      (traces : List (List (Event Source)))
    : Equal
        (List (Event Source))
        (trace_merge_all
          Source
          (map
            (List (Event Source))
            (List (Event Source))
            (sort (Event Source) (event_before Source))
            traces))
        (sort (Event Source) (event_before Source) (list_concat (Event Source) traces)) =
  trace_merge_all_sorted_sort Source traces
```

## stdlib/time-and-events/reject-batch-merge-without-per-batch-sort

- spec: §27, `trace_merge_all_sorted_sort`.
- promise class: durable invariant.
- given: the one-batch fixture in the shared prefix, containing `late`
  at time 2 followed by `early` at time 1.
- expect: the `twin_unsorted_batch` claim is refused in its declaration.
- measured: the independent `Refl` controls establish that merging the
  batch yields `[late, early]` while sorting its concatenation yields
  `[early, late]`; the twin then claims these lists equal.
- claimed: removing the per-batch sort does not preserve the batch-sort
  law for arbitrary input batches.
- gap: this finite counterexample refutes the twin, not the generic law
  with per-batch sorting.
- why: both sides contain the same two events in different orders, so the
  refusal witnesses the missing per-batch sort rather than membership or
  neutral non-convertibility.

Append this block to a fresh copy of the shared prefix, without the
accepted block:

```ken
theorem twin_unsorted_batch
    : Equal
        (List (Event Source))
        (trace_merge_all Source one_batch)
        (sort (Event Source) (event_before Source) (list_concat (Event Source) one_batch)) =
  trace_merge_all_sorted_sort Source one_batch
```

## stdlib/time-and-events/cross-batch-timestamp-tie-keeps-batch-order

- spec: §27, `trace_merge_all_sorted_sort`.
- promise class: durable invariant.
- given: the two-batch fixture in the shared prefix. Its first batch
  contains `third` at time 3 followed by `tie_a` at time 1; its second
  batch contains `tie_b` at time 1.
- expect: both closed `Refl` controls accept with `a_b_third`.
- measured: merging the individually sorted batches and sorting their
  concatenation each yield `tie_a`, then `tie_b`, then `third`.
- claimed: an earlier batch's event precedes a later batch's event at an
  equal timestamp.
- gap: this closed fixture checks one cross-batch tie; it does not prove
  the generic law or all tie positions.
- why: the events have distinct payloads, so their equal timestamps make
  the stable order observable.
