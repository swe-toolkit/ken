# Process supervisor transitions — conformance seed

Format: `../../README.md`.
Package contract: `catalog/packages/Capability/Process/Supervisor.ken.md`.
Supporting process operations: `spec/30-surface/38-ffi-io.md` §1.11 and
§1.16.7.
Frame: `docs/program/issues/LINUX-ABI-EXIT-SUPERVISOR.md`.

These are authored acceptance expectations, not execution evidence. CV did
not run `ken check`, the official conformance runner, CI, or a native build.
The cases exercise the pure transition API only; they do not establish the
interpreter loop, process-group signal delivery, child cleanup, or native
behavior.

## surface/ffi-io/supervisor-stop-suppresses-restart

- promise class: durable invariant.
- spec: package contract in
  `catalog/packages/Capability/Process/Supervisor.ken.md`; supporting
  operations in `spec/30-surface/38-ffi-io.md` §1.11 and §1.16.7.
- given: in a fresh source importing the public Supervisor package names,
  define `one_live` as `MkSupervisorState Supervising` with a singleton
  `ChildSlot` list containing `SlotLive (Suc Zero)`. The event tail is one
  `ChildEnded Zero True`. Add `stopped_failure_spawns_nothing`, asserting
  `Equal Bool (any_spawn (run_events one_live events)) False` by `Proved`,
  where `events` is `StopRequested` followed by that tail. Also add
  `stopped_by_law` with the same result type, using
  `no_spawn_after_stop one_live tail` as its proof.
- expect: both declarations are accepted.
- measured: the direct closed proposition and its public theorem application
  both typecheck from the same state and event sequence.
- claimed: after shutdown begins, a failing child does not produce a restart
  action; the public `no_spawn_after_stop` theorem is usable by a client.
- gap: this is one state and event sequence. It does not establish the
  universal theorem body, the interpreter loop, or any host signal behavior.
- why: `StopRequested` moves the state to `ShuttingDown`; the later child
  failure retires its slot instead of restarting it. The direct proposition
  is the accepted control for the theorem application.

## surface/ffi-io/supervisor-failure-before-stop-restarts

- promise class: durable invariant.
- spec: package contract in
  `catalog/packages/Capability/Process/Supervisor.ken.md`; supporting
  operations in `spec/30-surface/38-ffi-io.md` §1.11 and §1.16.7.
- given: in a fresh source with the same accepted prefix and `one_live` state,
  append `unstopped_failure_spawns_nothing`, asserting
  `Equal Bool (any_spawn (run_events one_live events)) False` by `Proved`,
  where `events` contains only `ChildEnded Zero True`.
- expect: the prefix is accepted; the appended false proposition is refused
  with `KernelRejected`. Do not pin a finer error variant, stage, span, or
  message.
- measured: the rejection of the appended declaration, with the accepted
  prefix as its source-validity control.
- claimed: while supervising with one restart remaining, a failed child
  produces a spawn action. The no-spawn guarantee is scoped to a sequence
  beginning with `StopRequested`.
- gap: this checks one live slot and one failure event. It does not cover
  other restart counts, policies, event sequences, or process execution.
- why: compared with the preceding case, the same state and failing event
  are used; only the leading `StopRequested` is absent. The correct transition
  emits `SpawnChild Zero`, so the asserted no-spawn proposition is false. A
  transition that suppresses this pre-shutdown restart would accept the twin
  and fail this case.
