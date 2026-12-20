---
id: LANG-DATAGRAM-HOST-COMPUTATION-ARGUMENT
title: "datagram_probe native-build stops at E0079 idle_events [host_computation_argument]: a HostIO computation passed as a call argument is refused because native code would run it at the call. Lower it so it runs only where the callee uses it, as the interpreter does"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: [LANG-DATAGRAM-HOST-CLOSURE-PARTIAL-APPLICATION]
blocks: [LINUX-ABI-EXIT-DATAGRAM-PROBE]
github: null
origin: "Next datagram refusal after HOST-CLOSURE AC-1 a417d3312, measured by language-qa evt_5rt159418ct03 and accepted as a residual by the Architect evt_23h8sk79q1kax. L1b language, operator 2026-11-27. Steward-framed 2026-12-17."
---

# A HostIO argument runs where the callee uses it

## Objective

`ken native-build examples/datagram_probe/datagram_probe.ken` gets past
`idle_events`: a call argument that is a HostIO computation lowers to
native code that performs it only where, and as often as, the callee runs
it. This matches the interpreter's behaviour, and no other refusal is
weakened.

## Settled inputs

- **Refusal.** `refuse_performing_argument` (`erasure.rs` ~:1102-1127) raises
  `host_computation_argument` when
  `runtime_expression_performs(argument, performing)` holds under a
  performed-member authority. Its comment states the hazard: native code would
  run the computation at the call, but the interpreter runs it never, once or
  many times.
- **Measured at `a417d3312`** (language-qa `evt_5rt159418ct03`): release
  native-build exits 1 with
  `E0079 ... idle_events [host_computation_argument] ... performs a HostIO computation when the call is made`.
  QA mapped it to `server_datagrams`'s `next (responder_next ...)` from the
  source only. In `idle_events` itself,
  `checked (Nonblocking Signal) Unit (signal_claim_take AFull claim) 28 (λsignal. ...)`
  passes a HostIO computation by position. Neither mapping is measured.
- **Existing pins.** `rt_native_nonroot_hostio_effect_answer.rs` pins
  `host_computation_argument` on `h1`, `h2`, `h3`, `j1` and `l1`. Each pin
  either flips with a stated reason or keeps the refusal because its argument
  stays unsound to defer.

## Design ruling

The Architect's AC-0 ruling `evt_1z4wm257zemm4` governs; amendment of record
`evt_nd57njgpbmr3`. Base origin/main 8c894a83f. Summary only, the ruling text
wins:

- **R1.** The arity-0 HostIO formal set of an admitted recursive member comes
  from its checked signature alone (`thunk_host_formals`), kept apart from
  `member_host_arguments`, with no stack guard, and applies at every call
  site (`lower_emitted_member_call`, the recursive-spine and direct-spine host
  paths, computational-IH invocations, the root). A convention argument is a
  bare-Var pass-through or a fresh zero-param LexicalClosure over
  `lower_checked_host_computation`; anything else refuses
  `host_thunk_argument_unlowered`. `saturates` is not reused at arity 0.
- **R2.** Force by binder identity at the host-computation result and at the
  performed-bind scrutinee, each as a zero-argument Call on Var.
- **R3.** One pre-walk of the owner's checked body; any other occurrence
  refuses `host_thunk_formal_escape` with its checked path.
- **R4.** No memoization. Uncapturable carried operands refuse
  `host_thunk_carried_capture`; move-only captures refuse
  `host_thunk_owned_capture`.
- **R5, respin** (Architect `evt_rm2xr6zjj1kz` on `ecd88fb83`, which still
  stopped at `idle_events`: a pure record-projection match at formal 3 inside
  the thunk body). Where `lower_thunk_argument` builds a fresh closure,
  arguments of the body's declaration-headed application spine at a
  non-HostIO formal that hold a computational match are lowered at the
  construction site in the caller's activation and appended to the closure's
  captures; the body reads hoisted value k as `Var(runtime_depth + k)`,
  substituted by node identity through `NativeLoweringPlanCollector`. Kept as
  refusals: a match under an inner Lambda or Let, inside a HostIO-formal
  argument, or under a non-declaration head. The Q1 placeholder is
  `erased_constructor_field()` (`Bool(false)`); `Record{fields: []}` is
  refused by the carrier with N0003.

## Acceptance

- **AC-0.** Done: `evt_14t256ans2vy2` (callee `server_datagrams`, formal 4).
- **AC-1.** A unit test: `HostIO AFull X` and a `const` alias of it classify at
  arity 0, `Nat -> HostIO AFull X` does not. Rows in
  `rt_native_nonroot_hostio_effect_answer`, each with native and interpreter
  parity on exit and stdout and each red at 8c894a83f with
  `host_computation_argument`: t2 `rep2` (two uses through pass-through, `rrww`,
  exit 3); j1 and l1 flipped (empty stdout, exit 5); h1, h2, h3 flipped (`rw`,
  `w`, `w`, exit 3). h6 becomes native/interpreter parity at exit 7, stdout `r`;
  j1 and l1 reach exit 5 with empty stdout on both engines through the Q1
  dead-position placeholder; j5 exit 5; i1 unchanged (amendment 3, Architect
  `evt_6tffx8kzxd8x9`). A unit test: the placeholder `Record{fields: []}` at a
  dead thunk position reaches the declared unit with no N0001 (as built: the
  `erased_constructor_field()` placeholder). `c10_match_scrutinee` becomes
  native/interpreter parity, as h6 did (`evt_rm2xr6zjj1kz`). The datagram row
  moves past `idle_events` at the tip, with zero-use and two-use stream parity;
  report the next refusal or the artifact hashes, and the datagram closure's
  capture representations. New host_thunk_tests rows (R5): (a) a recursive call
  in a thunk body with a record-projection match at a pure formal shows
  interpreter/native parity; (b) the same match under an inner lambda still
  refuses `host_thunk_body_oriented_match`; (c) disabling the hoist turns (a)
  red with that refusal. t2, j1, l1, j5, c10 and h6 are unchanged by R5.
  A t2 structural pin: both
  forces are a zero-argument Call on Var, the self-call argument is a bare Var,
  main's argument is one empty-params LexicalClosure. An escape pin (ruling
  `evt_4wx4mrb9ksb9x`, amendment `evt_6w90sj5h5gsr`): fixture
  `x1_rept_box_field_escape.ken`, verbatim from the ruling (sha256
  ba86f88e2d3b16ea1fcac34358c079d26c564ad172813cbb01f617e45d0bcbbd), a row in
  `hostio_refusal_rows`: native-build exit 1 with `[host_thunk_formal_escape]`
  and no artifact, interpreter `rw` exit 3; report the checked path. A census
  over examples/, crates/*/tests fixtures and conformance/ of programs that
  native-build today with such a formal: none newly refuses.
- **AC-2.** In two halves (`evt_rm2xr6zjj1kz`): disabling Q1 reddens j1, l1
  and j5; a full R2 revert reddens the live rows and the t2 force-count pin,
  each by name.
  Reverting R1/R2 or the Q1 liveness rule reddens h6.
  With the R3 walk disabled, x1 stops producing `[host_thunk_formal_escape]`;
  report what it produces. A build that runs with parity at `rw`/3 is handed
  back, not fixed.
- **AC-3.** Every new test has its `scripts/ci-read-sets.d/<test-stem>.tsv` row.
  CI is green.

## Stops

Hand back if:
- the fix performs the argument at the call site in any case where the
  interpreter would not (the zero-use fixture must not perform);
- it needs a kernel change, a new HostIO primitive, or a `catalog/` edit;
- the performed-bind route cannot take the R2 shape;
- the backend refuses a zero-argument indirect Call to a host closure;
- any capture is move-only;
- after the R5 hoist, the plan still reaches `host_thunk_body_oriented_match`,
  or `oriented_segment_split` from a non-thunk template: advancing hand-back
  with the message; never lower under the caller's frame. The 3rd advancing
  stop on this question goes to Research and the Steward before a ruling;
- an argument on the hoisted spine is lowered through a function that does not
  hold the collector: report the function and line; add no global or second
  channel.

## §1b hard-stop inventory

1. "a deferred HostIO argument whose formal is never forced, or whose body is
   a separate activation, was planned as if forced within the caller's
   activation — keyed on where the thunk runs." (§1a 0 -> 1, advancing.)
2. "a pure argument computed inside a deferred thunk body was framed as an
   activation of the caller (an oriented frame owned by the caller in a fresh
   segment); keyed on where the thunk runs." (§1a 1 -> 2, advancing;
   `evt_rm2xr6zjj1kz`. Shares entry 1's key; below the predicate trigger.)
