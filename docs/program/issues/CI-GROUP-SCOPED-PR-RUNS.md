---
id: CI-GROUP-SCOPED-PR-RUNS
title: "Every non-catalog PR still runs both the language and the catalog shards, split 7/6 across 13 jobs. Partition the tests into groups by what a change can break, run only the groups a PR's changed paths reach, spread each group's tests across the jobs the 20-job account cap leaves free, and back the skipped groups with a full run on main after merge"
status: merged
owner: verify
size: L
tier: T1
gate: architect
depends_on: [CI-CATALOG-ONLY-TEST-SELECTION]
blocks: []
github: null
origin: "Operator 2026-12-09: break the tests into logical groups, make each PR affect one group, run only that group, split each group across the available jobs; then \"concur with recs. you may make these changes\" or delegate to verify. The recommendations it concurs with: groups follow the dependency direction, shard counts fit the account-wide 20-job cap with two publisher slots, and a post-merge full run on main is the backstop. That supersedes the 2026-10-26 no-push-run ruling recorded in the ci.yml header, and replaces Increment C of CI-CATALOG-ONLY-TEST-SELECTION. Steward-framed."
---

# Run only the test groups a PR can break

## Settled inputs (main `c9fb897c3`; anchors perishable)

- **Modes today.** `classify-paths` in `.github/workflows/ci.yml` sets
  `mode` to `doc-only`, `catalog-only` or `full`
  (`scripts/ci-doc-only.py`, `scripts/ci-catalog-only.py`). `test-shard`
  is 13 jobs; under `full`, shards 1-7 are the language lane and 8-13 the
  catalog lane (`CI_SHARD_LANE`). The tests are duration-balanced by
  `scripts/ci-duration-shard.py`.
- **The cap is account-wide.** Run 36285524404 asked for 28 jobs: 20
  started at once and the rest waited up to 499s (ci.yml comment above
  `test-shard`). The publisher runs two PRs at once. Native parity (5
  jobs), Z3 and the guard jobs share the cap.
- **The direction is one way.** The language layer is prior to the
  catalog and enforced (CI-CATALOG-ONLY-TEST-SELECTION). A catalog change
  cannot break a language test. A change to the checker (`ken-kernel`,
  `ken-elaborator`) can break catalog tests. Some tests in language crates
  read catalog files, for example `cat_kenfmt_c_capstone` walks
  `catalog/`. A test belongs to every group whose inputs it reads.
- **Runtime is not a separate group.** The C1 premise that a
  `ken-runtime` or `ken-host`-only landing skips the catalog tests is
  false (Architect AC-0 `evt_7r4k4h8073tzv`): catalog tests run on the
  runtime, so a runtime-only landing selects every pool.

## Rulings (thread `thr_6s5dfr1xs9j7t`)

- **Selection (AC-0 `evt_7r4k4h8073tzv`).** The unit is the test target.
  Target T in package P runs if a changed path is in P's closure
  (transitive normal and build deps, plus P's own dev-deps and their
  closures), in T's read set, or is a global input. Global inputs:
  `Cargo.toml`, `Cargo.lock`, member manifests, `rust-toolchain*`,
  `.cargo/`, the Dockerfile, `ci.yml`, and any `scripts/` file CI runs.
  One `closure()` implementation, generalized in
  `scripts/ci-z3-relevant.py`. Unmapped, empty or error selects all.
- **Pools** by `ci_shard_lanes.test_lane`: catalog (catalog-lane rows in
  any crate), cli (language rows in `ken-cli` and `ken-verify`), core
  (all other language rows). No runtime pool.
- **Read sets.** A mechanism-built inventory over `spec/`,
  `conformance/`, `examples/`, `library/` and
  `crates/ken-cli/tests/fixtures/`, guarded by a self-test. The
  formatter-corpus gate folds into it. `library/` leaves the doc-only
  allowlist.
- **Read-set guard (Architect `evt_7rzwfz38s8f6p`).** A static scanner
  cannot see a computed path. The literal census stays as a fast
  pre-run check for literal paths only. The required guard is a runtime
  file-syscall audit of every executed test target in every CI run
  (`strace` through the target runner in shard jobs only), plus a
  build-time audit of `target/<profile>/deps/*.d` that catches
  `include_str!(concat!(..))`. An uncovered repo read outside the
  target's closure fails the shard and names the row to add; no silent
  fallback to full. Stop and route if cli-pool overhead exceeds 15% or
  the hosted runner refuses `strace`. Residual: the boundary is every
  read performed in a CI run. Unexecuted env-gated, ignored, filtered
  or cfg-only reads are outside it; the main backstop audits all targets
  after landing.
- **Doctests (Architect `evt_6ph506vsb3ftg`, D3b `evt_3t39bf6fc9jt`).**
  Doctest executions are inside the runtime audit. The owner of package
  P's doctests is lib binary-id P, taken from cargo's `CARGO_PKG_NAME`
  and checked against metadata, never from the `rust_out` trace
  basename. The runner names the trace `doctest.<package>.<pid>`; a new
  `doctest` audit mode maps `Doc-tests` sections through metadata lib
  names and fails closed on an unknown trace, a missing trace for an
  executed section, or an unmapped section. Controls D1-D8, D3b and R6
  plus the three mutations and the live probe are in the ruling.
  Residual: compile-time inputs of doctest code (rustdoc emits no
  dep-info); population measured zero at `d1d32d3ee`, and one needs a
  hand row if it appears.
- **Budget (Steward `evt_7hz1wat8q6wcr`, amended by Architect
  `evt_3tp23ehavyry6` and `evt_e403he5vwdb9`).** Full mode: 13 shards
  split by lane in proportion to test-seconds (the fallback allocator),
  plus 7 fixed jobs. Scoped mode: F counts
  native parity as 5 only when the `rt_parity_native` target is
  selected and Z3 as 2 when its gate fires. N_lang = ceil(S_lang/1520)
  and N_cat = ceil(S_cat/1520), each at least 1 when that lane has rows,
  with N_lang + N_cat at most 10 - F; shrink the larger lane first.
  Lanes never share a job. If the rank wall, 380 + max(S/(4N),
  longest), exceeds 2,030s, fall back to 13 shards plus F, split by lane
  in proportion.
- **Backstop.** A `push` run on `main`, concurrency `ci-main-backstop`,
  `cancel-in-progress: false`. It reports and does not gate.
- **#5883 M5 classes (Architect `evt_52gk3wcqhg39j`).** A1: an
  unfinished known syscall (`= ?`) keeps its attempted reads. A2: an
  identity-free `???` record is discharged only on a recorded group exit
  of a known thread group with no later syscall for that TID; otherwise it
  fails closed. B: an in-checkout ENOENT/ENOTDIR probe is covered by a
  content prefix or an owner `membership(D)` row for the exact deepest
  existing tracked ancestor D. C: `RUSTC_WRAPPER` is set only on the build
  steps it times, never inherited by test processes.
- **Scope amendment (Steward `evt_7f0gkmzq9tg65`).** One test-only edit
  outside the tool tree, in the same candidate for semantic atomicity:
  the `px11_live_px10_child_has_no_parent_socket_descriptors` body in
  `crates/ken-host/src/net_v1.rs` waits for one stdout readiness byte
  before enumerating `/proc/<pid>/fd` and keeps the `read_link` expect.
  Bar: 0/200 under the CI strace runner. No production ken-host change.

## Deliverable

1. **Groups.** The core, cli and catalog pools (Rulings). Each changed
   path maps to the groups whose build closure or read set contains it.
   An unmapped path, an error or an empty list gives all groups.
2. **Selection.** `classify-paths` emits the selected groups. The shard
   jobs run only the selected groups' tests, duration-balanced across the
   group's job count. The publisher accepts a run whose selected groups
   are green. Every run carries the read-set guard (Rulings).
3. **Job counts.** Each group's job count is set from measured walls
   within the cap, assuming two concurrent PRs plus the fixed jobs.
   Record the point where one more job stops shortening the group's wall.
4. **Backstop.** A `push` run on `main` runs every group. It is reported,
   not a merge gate.

## Acceptance

- **AC-0 (Architect, before code).** Rule the group set and the
  path-to-group map, including tests that read another group's inputs,
  and the job count per group with the measurement it rests on.
- **AC-1 (fail closed).** The classifier self-test covers an empty list,
  an unmapped path, an error and a cross-group change; each selects every
  group it must. Also: a `library/`-only change selects
  `library_documentation_gates`; a read-set-only change without the
  parity reader selects no parity; no job mixes the two lanes. The audit
  parser controls and the computed-path negative control are those in
  `evt_4v6y5gm8hscqk`.
- **AC-2 (replay).** On the last ten landings, each selects the groups
  the map gives. A runtime-only landing selects every pool, a checker
  change runs language and catalog, a catalog-only landing runs only
  catalog. A planted edit to a catalog-reading language test selects
  catalog.
- **AC-3 (measured).** One single-group PR under the new layout, with its
  run wall and queue waits reported against the last same-kind run under
  the 13-shard layout. The backstop run on main is green after it lands.
- **AC-4 (stop 14, `evt_62fn0mbtvyf18`, `evt_5c9y9fhxqpzj3`).** Full mode
  and scoped fallback use the same proportional allocator and duration
  basis. Report all 13 candidate and baseline Test-step walls and both
  realized lane splits. A Test wall over 40 minutes stops routing rather
  than increasing the 45-minute Test timeout. Tracing stays on; live
  progress is separate from terminal timing evidence. The one-run timing
  snapshot goes stale as the test population moves; refresh is follow-up.

## Runtime audit residual

The audit observes file syscalls in the traced process tree. File reads
performed through `io_uring` or by an already-running external daemon
would not appear in those traces. This is a limitation, not a CI gate.

On base `b6dbcb151`, `git grep -n -i -e io_uring -e io-uring` over
`crates/`, `Cargo.lock`, and `scripts/` returned no matches. A source scan
for daemon commands, client libraries, socket connects, and resolver use
found no tests contacting an already-running external daemon. The socket
connects inspected were to test-created TCP or Unix peers, including the
file, KV, datagram, network-service, and PX11 socket fixtures. The PX11
resolver uses a fixture table rather than an external resolver. These
source scans do not establish absence of dynamically reached mechanisms.

## Hard stops

§1a count 14 (next research trigger at 15; `evt_5m6qqpyhpgr9b`).
At count 7 the next trigger was 9 (entry 7 ruled `evt_52gk3wcqhg39j`;
Research advisory `evt_6qqzm0a7nrqk0`,
closure ruling `evt_4cc92qvgw45`; count rulings `evt_pedzd15tby16`,
`evt_7fc7ywecmwn8c`, `evt_4dh4m8rywg7b`). Rule 6 (`evt_6nttfpymk3tfy`,
directory-handle open and fstat admission) and the fd-lifecycle contract
(`evt_3bg6vanx80vsz`) are rulings, not stops, and do not advance the count.
Symptom inventory:

1. computed path construction evades the literal read census; keyed on
   the source spelling of the path.
2. doctest execution has no nextest binary-id; keyed on test-harness
   identity (trace basename).
3. nested cargo under the inherited target runner (ptrace EPERM) and a
   signal-killed child's exit record rejected by the parser; keyed on the
   traced process tree and strace's record grammar.
4. hosted tests read inputs that `scripts/ci-read-sets.tsv` does not
   register (run 48351202504 on `0d5e682f0`; for example
   `ken-elaborator::r3_c2_source_mixed_branch` reading `crates/ken-runtime`
   and `crates/ken-cli`); keyed on the read inventory.
5. M5 red on `07ab4bd5d` (run 48392444565, read audit on shards 2, 6, 7
   and 10; withdrawn `evt_5c0gjd2n3phra`). Uncovered `S`/`S.ken` probes
   and `S.ken.md` opens of catalog modules, conformance ancestor opens,
   and an unpaired strace `<unfinished ...>` record; keyed on the read
   inventory and strace's record grammar (entries 3 and 4). Separately,
   interleaved audit lines from concurrent writers hid shard 7's reason;
   keyed on the emitter (ruling `evt_7fc7ywecmwn8c`).
6. While building the entry-5 repairs, nested `cargo build` under the W
   roster (`mrc_4a1_feature_gate_holds_at_the_artifact`) lists the
   checkout root, `crates/` and `crates/ken-host/**` when a fresh target
   dir has no build-script fingerprint; keyed on target-dir cache state
   and the nested tool's internal enumeration.
7. #5883 audit: `???` unfinished records; ENOENT catalog-root probes; CI
   RUSTC_WRAPPER inherited by a test's nested cargo. Keyed on
   runner/instrumentation population (A, C) and undeclared negative
   lookups (B).
8. #5898 shard 8: `exit(0 <detached ...>` from hosted strace 6.19,
   unmeasured locally (6.13); keyed on strace's record grammar under the
   hosted tool version (`evt_4kr8qhhqyqpcw`).
9. Closure-witness vocabulary (the `+++` banners) taken from a local probe
   under a print configuration different from the producer's; strace's
   `-e signal` filter also gates `+++ killed by` banners. Keyed on producer
   print configuration (`evt_7408kp0kvafr1`).
10. Death-in-syscall result spellings (`= ? <unavailable>`, unresumed
   `<unfinished ...>` then reap, `???() = ?`); keyed on result-suffix
   spelling. Closed: a non-returning call is classified by its decoded
   inputs and its own TID's reap record, not its spelling
   (`evt_41vaad1dvhh3d`).
11. Hosted 6.19 `lang_elab_worker_parent_death`: a thread-creating clone3
   cut off by the test's deliberate group kill has no result, and the
   creation-without-result arm rejects it; keyed on strace's printed
   result, not ptrace's attach guarantee (`evt_55ypbweeg0229`). Closed
   structurally by `evt_6y1g5x8zz1cw6`: admission keys on the kernel
   attach invariant and the creator relation.
12. ec3aa98c1 short-pair captures (2 of 8): `readlink(<root>) <unfinished
   ...>` then the TID's SIGKILL leaves result `?`; the structural root
   proof admits only printed results 0/EINVAL, so `unmapped read root .`;
   keyed on the printed result class (`evt_2nh97nr1d0394`). Blocks QA and
   routing; ruling held for the count-12 Research advisory
   (`evt_7wyya1zvmjc0p`).
13. opaque `???(` entry discharged only on a group-kill witness printed
    before it — keyed on strace print order around a kill

14. e02a7be66 retrigger run 48585532494: catalog Test 11/13 and 13/13 still
    running past the 45-minute rule under the read-audit tracer (shard 12
    passed at 32m35s; untraced main baseline 26/42/41m); keyed on per-shard
    traced wall time on hosted runners, never measured against a stated budget.

§1b count 14. Entries 3 to 13 share one predicate: the audit admits shapes
enumerated from observed output of a black-box tool, and that output varies
along an axis the observer did not hold fixed (environment, tool version,
cache state, print flags). A further vocabulary entry is not the fix;
Research is pulled at 9 on trace-completeness certification and again at
12. Entries 10 to 12 narrow it: an admission arm keyed on a call's printed
result, while kill timing decides whether any result is printed. The
result-side closure is structural: every result-keyed admission arm
states its verdict for the no-result class explicitly, in one pass. At
ec3aa98c1 that population is six arms (`root_fd_probe`, the :636 gate,
`root_probe_role`, `structural`, `negative_lookup_directory`,
`membership_handle`); each now sends `?` to the input fall-through by
omission (`evt_7wyya1zvmjc0p`). Closed by ruling `evt_7ace6qh30ak8g`: one
`?` verdict per result-keyed arm, by the over-approximation rule (a `?`
call is every result it could return; an arm admits it only on premises
from arguments, the fd table or the path's class). Entry 13 covers the
remaining print-order guard. With no earlier witness, an attributed opaque
entry needs its own TID's SIGKILL reap, whether or not strace prints a resume
(`evt_3yxkcg9yjzwg7`).

As stated at count 7, the shared predicate for entries 3 to 6: the admission data
(trace grammar, read inventory) was enumerated from the population local
runs observe, and the audit judges it against the population the hosted
runner reaches. Closure: measure the inventory against the hosted logs,
never against local QA. Steps that a red `Test` skips (catalog-unit,
`Doctests`) contribute no reads to that run's audit, so a run certifies
the inventory only for the steps that ran. When the reader is a black-box
tool, the shapes vary with tool version and cache state, not only with the
environment (`evt_4dh4m8rywg7b`). Entries 4 to 6 are closed by the
membership-dependency rule (`evt_4cc92qvgw45`): a listing is admitted by the
directory it lists, as a read of that directory's membership, whatever the
reader's image, tool version or cache state.

## Stop conditions

Stop and report if a group cannot be given a closed path map without
including nearly every path, or if no job count fits two concurrent PRs
under the cap without queueing.
