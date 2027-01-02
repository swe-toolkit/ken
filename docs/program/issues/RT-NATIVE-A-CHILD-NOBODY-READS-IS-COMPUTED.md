---
id: RT-NATIVE-A-CHILD-NOBODY-READS-IS-COMPUTED
title: "A native fold computes the result of a child that the run never reads, if that result cannot fault. A program that ends at once under ken run may not end"
status: merged
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-CHILDREN-RESULTS-SHARED, RT-NATIVE-A-LET-COPIES-WHAT-FOLLOWS-IT]
blocks: [RT-NATIVE-A-TEST-RUNS-AGAIN-FOR-EACH-CHILD]
github: null
origin: "Adversary evt_1pwehh8jrw6gg, 2027-01-02, on UNION-97; built again and Steward-framed the same day. L1b."
---

# A result that nobody reads is not computed

## Objective

A native program evaluates a recursive result only if the run reads it, whether or
not the result can fault (`spec/40-runtime/42-evaluation.md` §3.3).

## Fixed inputs

- **The program** `matched_twice`: a tree whose subtrees are shared, 40 levels deep.
  The run reads one child and never the other. It ends with 13 in 0.002 s with the
  compiler of UNION-94 and does not end with that of UNION-97.
- **The cause:** a result that cannot fault and that one path can read twice gets a
  `let` at the start of the arm (`share_in_arm` and `bind_parts`,
  `crates/ken-elaborator/src/omega_erasure.rs`), so every run computes it.
  UNION-97 opens a container that is matched twice, and more programs come there.
- **An older half:** with one match on the container, it has not ended since
  UNION-77.
- **Moving the `let` to the reads is no repair** (AC-0, `evt_1mj0phjwntcsr`): then
  `two_arguments` and `data_twice` double their work at each level for other
  numbers.
- **Programs:** `/workspaces/ken/tmp/unread/p/` and the Architect's in
  `/workspaces/ken/.scratch/arch-guard/p/`.

## Acceptance

- **AC-0 (Architect): ruled** in `evt_2dz1jwmx0p3nk`. The `let` stays in front. Its
  value becomes a match on a `Bool` that says whether this run reads the result, and
  a finished value of the type where it does not. Where that cannot be told, the
  answer is yes, and today's `let` stays.
- **AC-1.** `matched_twice`, `matched_once`, `matched_once_named`, and
  `two_arguments` and `data_twice` with small and with large numbers, end with the
  answer of `ken run`. So do the other rows of the ruling's section 5.
- **AC-2.** `ordinary_tree` takes at most twice the processor time that it takes with
  the compiler of UNION-94.
- **AC-3.** At least 300 random folds equal `ken run`, and the handoff says how many
  took the new form. A mistake in the question is a wrong answer.
- **No program that builds today is refused.** An object changes only where the new
  form was taken. CI is green.

## Stop

- An older program is refused, ends differently, or grows by more than a fifth.
- The question has to answer "no" for a reason that the ruling does not name.

Checks: 4 fired: four programs built and run with the compilers of UNION-94 and
UNION-97. 7 fired: the twin whose leaf can fault ends with 13 on UNION-97.
