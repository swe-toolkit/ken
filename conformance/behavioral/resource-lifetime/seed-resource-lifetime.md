# Resource-lifetime obligation conformance seeds

Format: `../../README.md`. RL-A–RL-G pin the direct file-only
`ResourceLifetimeObligation` body in the behavioral export's `T` channel.
RL-H–RL-K extend PX12 readiness-member plans and ordered event bindings,
including `PipeRead` and `PipeWrite` for `PX12-PIPE-READINESS`, `EventCounter`
for `PX12-EVENTFD`, `MonotonicTimer` for `PX12-TIMERFD`, and `SignalClaim` for
`PX12-SIGNALFD`. RL-J adds the `ReadinessRearm` set-only binding.
These contracts correlate resource lifetimes for external Ward to monitor.
They do not make resources affine in Ken, discharge the obligation, or
promote a Ward result to `proved`.

The PX7 contract is Spec-owned and is the oracle for the landed PX7-F
emitter. The PX7-R producer inventory, trace carrier, and PX7-F schema
route are real; the file-only cases derive their event and identity fields
from those producers, not a future source surface. RL-C remains deferred
to the external Ward monitor consumer; it is Ward-delegated and out of
Ken. The PX12 cases pin the Spec-owned readiness extension, not a Ward
monitor verdict.

## PX7 producer grounding and file-only schema

The landed producer chain is:

- `HostOpV1::{FsOpen, FsHandleMetadata, ResourceRelease}` in
  `crates/ken-host/src/effect_v1.rs` is the exact host-ABI operation set;
- the sole `EffectEvent.resource_bindings` carries exactly
  `[(Target, r)]` for each of the three file-only lifecycle events;
- a successful `FsOpen` returns `CanonicalReplyV1::ResourceAcquired` with the
  same `ResourceTraceIdentityV1`;
- `ResourceRelease` returns a `ResourceSettlementObservationV1`, or a
  `ReleaseFailed` error, retaining that same identity and the settlement
  outcome; and
- PX7-R's real resource lane observes the same acquisition-order identity on
  `FsOpen`, metadata use, and release. The identity is deliberately independent
  of fd, slot/generation, inode, pointer, and executor provenance.

The conformance oracle uses this locked schema shape. Field names below are the
normative schema names of `71 §2.2–§2.3`, not guesses at a PX7-F source
spelling:

```text
ResourceLifetimeObligation {
  body_kind: ResourceLifetimeObligation,
  obligation_id: String,
  status: delegated,
  correlation: ResourceLifetimeCorrelation {
    identity_type: ResourceTraceIdentityV1,
    event_field: EffectEvent.resource_bindings,
    role_type: ResourceBindingRole,
    canonical_order: OperationDefined,
  },
  plans: [
    ResourceLifetimePlan {
      resource_kind: FsHandle,
      bind_at: Successful(FsOpen, Target),
      require_same_at: [
        (FsHandleMetadata, Target),
        (ResourceRelease, Target),
      ],
    },
  ],
  monitor_template: WardResourceLifetimeMonitor {
    correlate_every_role_binding: true,
    successful_acquire_settles_exactly_once: true,
    forbid_successful_use_after_settlement: true,
    require_no_live_bracket_owned_identity_on:
      [NormalReturn, ReturnedError, ControlledTrap],
    retain_settlement_outcome: true,
  },
}
```

`correlation` is a binder template, not a concrete identity serialized before
execution. `bind_at: Successful(FsOpen, Target)` binds one runtime identity
`r`; every matching metadata-use and settlement event is selected by
`EffectEvent.resource_bindings = [(Target, r)]`. The runtime value `r` is not
serialized or hashed; the static `ResourceLifetimeCorrelation` descriptor is.
This is one correlated obligation. Independent event predicates mentioning
`FsOpen`, `FsHandleMetadata`, and `ResourceRelease` are not an alternative
encoding.

The whole `T` entry, including the resource-lifetime body, participates in the
existing canonical export hash. Changing an operation, correlation rule, or
monitor property changes the hash. Literal outer wire-key spellings remain
governed by the existing behavioral-export contract; this seed locks the field
set and values above, not a second out-of-band serialization.

## RL-A. Conforming correlated obligation

### resource-lifetime/correlated-body-validates

- spec: `71 §2.2/§2.3/§3.3/§5.1`;
  `73 §2.4/§2.6`; ADR 0021, "Expressibility prerequisite"
- given: the real checked `px7f_export_resource` producer, whose
  denotation-derived `Σ` contains `FsOpen`, `FsHandleMetadata`, and
  `ResourceRelease`; run the PX7-F export emitter and obtain its single
  resource-lifetime `T` entry
- expect: the entry validates against the exact schema above: the direct
  `ResourceLifetimeObligation` body discriminator, a stable obligation id,
  `status = delegated`, one `FsHandle` plan with
  `bind_at = Successful(FsOpen, Target)` and
  `require_same_at = [(FsHandleMetadata, Target),
  (ResourceRelease, Target)]`; the exact four-field
  `ResourceLifetimeCorrelation` descriptor; and the exact five-field
  `WardResourceLifetimeMonitor` template, including
  `[NormalReturn, ReturnedError, ControlledTrap]`
- expect: the complete direct file-only body is content-bound in `T` and has
  the one intentional schema-collapse hash
  `ken-export-v0:1bf3cb3f5b648ea7`
- expect: before publishing `T` or its hash, the emitter validates that each of
  the three lifecycle operations named by the body is in that producer-derived
  `Σ`
- expect: for a runtime instance with acquisition identity `r`, external Ward
  matches metadata-use and release only when their
  `EffectEvent.resource_bindings` equal exactly `[(Target, r)]`; a release
  outcome, including `ReleaseFailed`, remains observable
- why: this is the positive arm of the correlation discriminator. It proves the
  emitter produced a single identity-bound obligation, not merely that all
  three operation names occur somewhere in `T`.

## RL-B. Uncorrelated lookalike is rejected

### resource-lifetime/independent-event-atoms-do-not-validate

- spec: `71 §2.2/§2.3`; ADR 0021, "Expressibility prerequisite"
- given: the same body discriminator, obligation id, `delegated` status,
  file-only plan, and exact five-field `WardResourceLifetimeMonitor` value as
  RL-A, but replace only the canonical `ResourceLifetimeCorrelation` descriptor
  with independent event atoms:

```text
event(FsOpen)
event(FsHandleMetadata)
event(ResourceRelease)
```

- expect: the Spec-oracle route rejects the body during schema validation; no
  `T` entry and no hash are emitted for the malformed body. PX7-T does not pin
  a diagnostic spelling for this pre-emission route
- why: this is the negative arm. A validator that checks only operation-set
  membership and monitor-property presence accepts both RL-A and RL-B. The
  correct validator accepts RL-A and rejects RL-B because the lookalike cannot
  state that the settled resource is the acquired resource. The verdict
  therefore flips on correlation alone.

## RL-C. Wrong identity does not satisfy the template

### resource-lifetime/different-settlement-identity-does-not-match

- status: **RED-UNTIL-EXTERNAL-WARD-MONITOR-CONSUMER; Ward-delegated /
  out-of-Ken**
- spec: `71 §2.2/§2.3`; `73 §2.2/§2.4`
- given: one conforming RL-A template and two runtime traces that differ only
  in the release identity:
  - positive: `FsOpen(r1); FsHandleMetadata(r1); ResourceRelease(r1)`;
  - negative: `FsOpen(r1); FsHandleMetadata(r1); ResourceRelease(r2)` where
    `r1 != r2`
- expect: the positive trace matches one lifetime and reaches one terminal
  settlement; the negative trace does not settle `r1` and does not satisfy the
  obligation
- why: a constant/global key or an operation-name-only monitor accepts both.
  Holding operation order and every non-identity field fixed makes identity
  correlation the sole discriminating variable. This consumer check is staged
  to Ward; RL-A/RL-B are the build-now PX7-F emitter/schema gate.

## RL-D. Exact landed operation inventory

### resource-lifetime/file-only-operation-set-is-closed

- spec: `71 §2.2/§2.3`; ADR 0021, "Host catalog and
  fail-visible errors"
- given: the resource-lifetime body emitted for the PX7-F bracket
- expect: the sole `FsHandle` plan binds at `Successful(FsOpen, Target)` and
  requires the same identity at exactly `(FsHandleMetadata, Target)` then
  `(ResourceRelease, Target)`; no generic `ResourceAcquire`, `FsClose`,
  read/write/seek, or second resource-kind operation appears
- expect: each body operation is a member of the real producer's
  denotation-derived `Σ`; neither the body nor its monitor may manufacture an
  alphabet member absent from the checked perform graph
- why: the oracle follows PX7-R's landed closed inventory. An imagined future
  operation makes the schema unproducible by the prerequisite it claims to
  describe.

## RL-E. Delegated, content-hashed, and one-way

### resource-lifetime/body-participates-in-T-hash

- spec: `71 §2.2/§2.3/§3.3/§5.1`; `73 §2.5/§2.6`; ADR 0021
- given: emit RL-A twice and inspect the canonical `T` preimage used for its
  export hash; as a hash-sensitivity control, change only one descriptor field
  in that preimage
- expect: the identical body yields the identical export hash; the canonical
  preimage contains every field of `ResourceLifetimeCorrelation`; changing
  only one descriptor field changes the recomputed hash. The mutated descriptor
  remains schema-invalid and is not accepted as a second emission
- expect: the body is hashed inside `T`, with no out-of-band resource-lifetime
  field; the runtime-bound value `r` is absent from both export and hash
- expect: status remains `delegated`; an external-Ward accept/reject result
  cannot write `proved`, cannot move the entry to `Q`, and cannot enter kernel
  or runtime control flow
- why: the first pair rejects a nondeterministic hash; the changed-descriptor
  arm rejects a constant hash or a hash that omits the correlation descriptor.
  The one-way assertion preserves the existing G-Ward seam.

## RL-F. Existing temporal route remains byte-for-byte semantic

### resource-lifetime/ordinary-temporal-entry-is-unchanged

- spec: `71 §2.1/§2.2/§2.3/§3.3`; `72 §5`;
  correlation-only boundary
- given: an ordinary existing `temporal { ... }` declaration that does not
  express a resource lifetime, emitted before and after enabling the PX7-T
  route
- expect: it remains the existing `TEntry { formula: Temporal }`, with the same
  `delegated` status, formula projection, canonical representation, and hash;
  it is not rewritten as `ResourceLifetimeObligation`
- why: PX7-T supersedes `TemporalObligation` only where acquire/use/settle
  identity correlation is required. A broad replacement weakens or re-spells
  the landed temporal route and fails this control.

## RL-G. Missing lifecycle operation rejects before export

### resource-lifetime/missing-use-operation-is-outside-alphabet

- spec: `71 §2.2/§2.3/§3.3`; I3 alphabet closure
- given: keep the real resource target's declared row byte-identical, including
  `FsHandleMetadata`, but replace its body with a pure return so the checked
  perform graph and denotation-derived `Σ` no longer contain
  `FsHandleMetadata`; run the real checked-target emitter
- expect: emission rejects
  `TemporalSymbolOutsideAlphabet("FsHandleMetadata")` before publishing a
  resource-lifetime `T` entry or content hash
- why: this is the independent I3 negative. A route that copies the declared
  row, trusts the body/monitor operation list, or manufactures a family member
  accepts both RL-A and RL-G; the denotation-derived route accepts RL-A and
  rejects RL-G.

## RL-H. Readiness member plans

### resource-lifetime/readiness-member-plans

- promise class: durable invariant.
- spec: `71 §2.3` and `38 §1.16.2`, `§1.16.5–§1.16.7`.
- given: a checked target whose denotation-derived `Σ` contains a
  readiness-set acquisition, registration, deregistration, wait, re-arm,
  and release, plus the acquisition, `ReadinessRegister`, and
  `ResourceRelease` for one member of each registrable kind:
  `SocketListener`, `SocketStream`, `SocketDatagram`, `ChildProcess`,
  `PipeRead`, `PipeWrite`, `EventCounter`, `MonotonicTimer`, and
  `SignalClaim`. The pipe members also have their `ResourceStreamRead` or
  `ResourceStreamWrite` use in `Σ`. The EventCounter member also has
  `EventCounterAdd` and `EventCounterTake` in `Σ`; the MonotonicTimer member
  has `MonotonicTimerArm`, `MonotonicTimerDisarm` and `MonotonicTimerTake`.
  `EventCounter`, `MonotonicTimer` and `SignalClaim` have no originating
  grant. For the SignalClaim member, `SignalClaimTake` is also in `Σ` before
  its registration.
- expect: the real checked-target export's `T` body contains these
  `require_same_at` sequences, one in each named member-kind plan:
  - `SocketListener`:
    `[(ReadinessRegister, Member), (ResourceRelease, Target)]`
  - `SocketStream`:
    `[(ReadinessRegister, Member), (ResourceRelease, Target)]`
  - `SocketDatagram`:
    `[(ReadinessRegister, Member), (ResourceRelease, Target)]`
  - `ChildProcess`:
    `[(ReadinessRegister, Member), (ResourceRelease, Target)]`
  - `PipeRead`:
    `[(ResourceStreamRead, File), (ReadinessRegister, Member),
      (ResourceRelease, Target)]`
  - `PipeWrite`:
    `[(ResourceStreamWrite, File), (ReadinessRegister, Member),
      (ResourceRelease, Target)]`
  - `EventCounter` binds at `Successful(EventCounterOpen, Target)` and
    requires same at
    `[(EventCounterAdd, Target), (EventCounterTake, Target),
      (ReadinessRegister, Member), (ResourceRelease, Target)]`.
  - `MonotonicTimer` binds at
    `Successful(MonotonicTimerOpen, Target)` and requires same at:

    ```text
    [(MonotonicTimerArm, Target), (MonotonicTimerDisarm, Target),
      (MonotonicTimerTake, Target), (ReadinessRegister, Member),
      (ResourceRelease, Target)]
    ```
  - `SignalClaim` binds at `Successful(SignalClaimOpen, Target)` and
    requires same at:

    ```text
    [(SignalClaimTake, Target), (ReadinessRegister, Member),
      (ResourceRelease, Target)]
    ```
- expect: the `ReadinessSet` plan lists `(ReadinessRegister, Target)`
  and `(ReadinessRearm, Target)` with no Member role. Its
  `require_same_at` entries are Target-only, matching the
  `READINESS_REQUIRE_SAME_AT` contract. In the global inventory,
  `(ReadinessRearm, Target)` follows `(ReadinessWait, Target)` and
  precedes `(ResourceRelease, Target)`; the set identity remains bound
  at Target.
- control: with all nine kinds, `SignalClaimTake` and `ReadinessRearm` in `Σ`,
  omitting any member plan or the SignalClaim take point, moving a Member
  point past release, adding Member to the set plan, omitting the re-arm point,
  or moving it past release fails the expected output.
- why: each kind is asserted independently; no one plan's presence can
  witness another kind's lifetime.

## RL-I. Readiness event binding order

### resource-lifetime/readiness-registration-event-bindings

- promise class: durable invariant.
- spec: `38 §1.16.2`, `§1.16.5–§1.16.7` and `71 §2.3`.
- given: one live, admitted set with trace identity `s`; live, admitted
  listener, stream, datagram and Inc B child members, each with a valid
  originating grant; and a child bracket with distinct taken stdout and
  stderr `PipeRead` ends and stdin `PipeWrite`, each with valid child
  provenance. Also hold live `EventCounter`, `MonotonicTimer` and
  `SignalClaim` resources, none with an originating grant. Register these ten
  members with distinct valid tags, using `LevelTriggered` and respectively
  `ReadableInterest`, `ReadableInterest`, `ReadableInterest`,
  `ChildExitedInterest`, `ReadableInterest`, `PeerClosedInterest`,
  `WritableInterest`, `ReadableInterest`, `ReadableInterest` and
  `ReadableInterest`. Their distinct `ResourceTraceIdentityV1` identities
  are named `listener`, `stream`, `datagram`, `child`, `stdout`, `stderr`,
  `stdin`, `counter`, `timer` and `signal`.
  Also hold a live, admitted `FsHandle` under a valid originating grant;
  attempt its step-2 registration with a fresh tag in the same set. Then
  deregister each of the ten successful tags. Finally call
  `ReadinessWait` on the still-live empty set with deadline zero.
- expect: each successful `ReadinessRegister`'s
  `EffectEvent.resource_bindings` is exactly:

```text
SocketListener -> [(Target, s), (Member, listener)]
SocketStream -> [(Target, s), (Member, stream)]
SocketDatagram -> [(Target, s), (Member, datagram)]
ChildProcess -> [(Target, s), (Member, child)]
PipeRead stdout -> [(Target, s), (Member, stdout)]
PipeRead stderr -> [(Target, s), (Member, stderr)]
PipeWrite stdin -> [(Target, s), (Member, stdin)]
EventCounter -> [(Target, s), (Member, counter)]
MonotonicTimer -> [(Target, s), (Member, timer)]
SignalClaim -> [(Target, s), (Member, signal)]
```

- expect: the live/admitted step-2 `FsHandle` registration refuses with
  `ResourceHostIO IOError.Unsupported`; its own
  `EffectEvent.resource_bindings` is exactly `[(Target, s)]`, with no
  Member entry because step 2 did not accept that kind.
- expect: each `ReadinessDeregister` of a known successful tag returns
  `Ok Unit`; each event's own `EffectEvent.resource_bindings` is exactly
  `[(Target, s)]`.
- expect: after all ten tags are deregistered, the empty-set wait with
  deadline zero returns `ReadinessExpired`; its own
  `EffectEvent.resource_bindings` is exactly `[(Target, s)]`.
- distinction: `MemberReady` is a readiness-result constructor, not a
  `ResourceBindingRole.Member` binding.
- gap: these cases pin the exported plan and runtime trace, not an
  external Ward monitor's later correlation verdict.
- why: successful registrations directly witness Member; the refusal
  is a separate stage control, not positive evidence for that binding.

## RL-J. Readiness re-arm event binding

### resource-lifetime/readiness-rearm-set-only-binding

- promise class: durable invariant.
- spec: `38 §1.16.2` and `71 §2.3`.
- given: one live, admitted set with trace identity `s` and a live,
  admitted stream member with identity `member` and a valid originating
  grant. Register the member with `ReadableInterest`, `OneShot`, and tag
  `1`; then call `ReadinessRearm` on that tag while it is still armed.
- expect: the successful `ReadinessRegister` event binds exactly
  `[(Target, s), (Member, member)]`. `ReadinessRearm` returns `Ok Unit`
  and its `EffectEvent.resource_bindings` is exactly `[(Target, s)]`.
- gap: this pins the re-arm event binding and exported plan, not an
  external Ward monitor verdict.
- why: re-arm acts on the set and tag; it does not bind the member.

## RL-K. SignalClaim event bindings

### resource-lifetime/signal-claim-ordered-event-bindings

- promise class: durable invariant.
- spec: `71 §2.3` and `38 §1.16.7`.
- given: keep a readiness set with trace identity `s` outside a
  `with_signal_claim [User1]` bracket whose claim identity is `signal`. In the
  in-process host harness, send SIGUSR1 with `tgkill` to the claim's program
  thread and call `SignalClaimTake`. Then register the claim with
  `ReadableInterest`, `LevelTriggered` and tag `7`. Let the claim bracket
  release while the set remains live.
- expect: the successful `SignalClaimOpen` event binds exactly
  `[(Target, signal)]`. Take returns `Completed User1` and binds exactly
  `[(Target, signal)]`; `ReadinessRegister` binds exactly
  `[(Target, s), (Member, signal)]`; and `ResourceRelease` binds exactly
  `[(Target, signal)]`. The exported `SignalClaim` plan binds at Open and
  orders its other points as Take at Target, registration at Member, then
  release at Target.
- gap: this pins the emitted resource-binding trace and plan, not an external
  Ward monitor verdict.
- why: the three ordered uses must refer to one claim identity while
  registration also binds the readiness set.

## PX12 provenance and evidence boundary

RL-H and RL-I are grounded in `/spec/70-behavioral/71` §2.3,
`/spec/30-surface/38` §1.16.2, Architect AC-0
`evt_2t5ccdbkh6h09`, Pipe Readiness AC-0 `evt_19ctvagpefsh7`, and Pipe
Readiness Spec child `938b77b5a332c6907835e927a0d895156c635edb`. RL-J's
re-arm expectation follows PX12-NONBLOCKING Inc B AC-0
`evt_432fk9wq6jk7r` and reviewed Spec child
`dc5932e377d8de59521d13f47f139c67b7cfdb40` on exact Inc B base
`0a9a3b6eb2c7c59f9d4530a00419949d46f1d3c7`. The `EventCounter` plan and
binding additions follow PX12-EVENTFD Architect AC-0 `evt_xxtdvmd7w3sq`
on exact base `1b9e29428e82068bba9b8f8b4568590cec13b887`. The
`MonotonicTimer` plan and binding additions follow PX12-TIMERFD Architect
AC-0 `evt_7qge9qddm64f8` on exact base
`fffe42d9f6a530573ec131d62b4ca9b67f10dfea`. `SignalClaim` follows
PX12-SIGNALFD Architect AC-0 R9 `evt_3rtqj6cb0hpae` and reviewed Spec child
`b15902e210af1a050c6dfeb558b8f0538d56b254` (`evt_4r87enpyvd1aj`) on exact
base `3ac4e7e754d17346235a9fd9a82b757d57b2897d`. No reference
implementations were consulted; there was no copyleft contact. These are
authored expectations, not official runner results. No CI, publication, or
landing result is claimed. External Ward monitor execution remains delegated.

## Coverage map

| Acceptance criterion | Cases |
|---|---|
| PX7-T AC1: locked fields, status, template, and T hash | RL-A, RL-E |
| PX7-T AC2: one correlated obligation, not independent atoms | RL-A, RL-B, RL-C |
| PX7-T AC3: positive validates; malformed body rejects | RL-A, RL-B, RL-G |
| PX7-T AC4: correlation-only; Temporal route unchanged | RL-F |
| PX7-T AC5: file-only operation set and I3 closure | RL-D, RL-G |
| PX12: nine member-kind plans and Target-only register/re-arm set plan | RL-H |
| PX12: ten registration, refusal, deregister and wait bindings | RL-I |
| PX12: ReadinessRearm Target-only event binding | RL-J |
| PX12: SignalClaim Take/Register/Release event bindings | RL-K |

## Cross-case and reachability sweep

- **The build-now verdict flip is non-vacuous.** RL-A and RL-B hold the body
  discriminator, obligation id, status, exact file-only plan, and exact
  monitor-template value fixed. Only the structural correlation descriptor
  changes. Correct route: accept/reject. Operation-name-only route:
  accept/accept.
- **PX12 plan coverage is non-vacuous.** RL-H places all nine member kinds
  in the fixture's `Σ` and checks each plan independently. It also checks
  `ReadinessRearm` at Target after wait and before release in the set plan.
  A missing plan cannot be hidden by another kind's registration.
- **PX12 bindings are directly reached.** RL-I checks ten successful
  registrations, including separate PipeRead readable and peer-closed ends
  and a PipeWrite writable end, the live/admitted step-2 refusal,
  deregistration of each known tag, and a wait on the empty set. RL-J reaches
  a successful `ReadinessRearm` and asserts its Target-only binding. RL-K
  reaches `SignalClaimTake`, registration and release on the same claim
  identity. The refusal, each deregistration, wait and re-arm have separate
  Target-only expectations. The refusal only pins the pre-fit boundary; it is
  not evidence for successful Member binding.
- **The runtime identity flip is isolated.** RL-C holds operations, order, and
  template fixed and varies only `r1` versus `r2`. It is explicitly staged to
  the external Ward monitor consumer rather than presented as PX7-F emitter
  evidence.
- **The I3 flip reaches the real emitter.** RL-A and RL-G retain the same
  declared row and resource target. RL-G removes only the real metadata perform
  from the body, so `FsHandleMetadata` disappears from denotation-derived `Σ`.
  The correct route accepts RL-A and reaches the named pre-`T`, pre-hash
  rejection for RL-G.
- **PX7 producer reachability is explicit.** Runtime produces all three
  `EffectEvent` operations with one `ResourceTraceIdentityV1` in the exact
  `[(Target, r)]` binding. The landed checked PX7-F producer reaches all three
  in denotation-derived `Σ` and creates the `T` body through the real schema
  validator. Monitor execution and verdicts remain delegated to the external
  Ward project and never enter Ken. No case claims an unbuilt consumer is live.
- **No synthetic export emitter is accepted as evidence.** The build gate must
  drive a checked Ken program through the real export route. A unit test that
  constructs `ResourceLifetimeObligation` directly is only a schema-unit
  control and cannot discharge RL-A, RL-D, RL-E, RL-F, or RL-H.
- **Existing routes are preserved.** Ordinary `Temporal` export coverage stays
  in `../temporal/seed-temporal.md`; trace projection and the G-Ward one-way gate
  stay in `../trace/seed-trace.md`. These cases add the correlated lifetime and
  readiness-member contracts without duplicating those corpora.
