---
id: RT-NATIVE-ANSWER-OF-A-CALLED-PROCEDURE-IN-A-BRACKET
title: "A native build refuses a procedure whose answer is used in a bracket, if it calls another procedure that recurs and answers a Result"
status: ready
owner: verify
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-PERFORMING-HELPER-WRITTEN-OUT-AT-EVERY-CALL]
blocks: []
github: null
origin: "verify-implementer evt_4d87mryaj7ha1, case 2, and Architect evt_4zcddmbqc1m4d, 2027-01-01. Steward-framed the same day. L1."
---

# One procedure's answer inside another's bracket

## Objective

`bracket_once_rec1.ken` builds natively and equals `ken run`: a procedure that is
called once writes through another one that recurs, and its own answer ends the
body of a bracket.

## Fixed inputs

- **Programs** in `/workspaces/ken/tmp/stw-answer-in-bracket/`, with the repair of
  `LANG-NATIVE-PERFORMING-HELPER-WRITTEN-OUT-AT-EVERY-CALL` (`69d5e912d`):

| Program | Native |
|---|---|
| `bracket_once_rec1`: `big`, called once, calls `putr`, which recurs | refused; `ken run` ends with 21 |
| `p_bracket`, where `big` is called twice and so stays a procedure | builds and is right |
| `k_loud`, `k_loud_once`, where the called `loud` does not recur | build and are right |
| `k_result`, `k_count`, `k_exit`, `k_data`, `k_once`, the neighbours | build and are right, also with kept calls |

- **The refusal:** N0003, "Constructor: child 0 is held with a ActivationOwned
  referent lifetime and can be owned by InvocationArena, which its own producer
  occurrence's ownership record did not plan".
- **Why it matters:** the packages before this one keep a large procedure as a
  call, and go back to today's form where that is refused. A program that is too
  large without kept calls, as `dd` is, has no form to go back to.
- **The cause is not known.**

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** The cause, by programs that differ in one
  place each, and who owns the answer after the repair.
- **AC-1.** `bracket_once_rec1` builds and equals `ken run` with no operand, a
  short one and a long one. So does a twin where the answer leaves two brackets.
- **AC-2.** `p_bracket`, `k_loud` and `k_loud_once` keep their objects.
- **AC-3.** A loop of 100,000 such answers does not grow with its rounds.
- **Mutation.** Without the repair AC-1 is red. CI is green.

## Stop

- The repair would let an answer live longer than what it refers to.

Checks: 9 fired: five neighbours that build each differ from the refused
programs in one place. 2 fired: the refusal is quoted, its cause is open.
