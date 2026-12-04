# Ken compiler architecture review for the Steward

The review found a build-profile defect in elaborator scope cleanup, a gap
between native plan collection and value erasure, and unnecessary complexity
in native preparation and package processing. Preserve the kernel's ownership
of termination and the interpreter and native compiler's shared entrypoint
check. The first work package should restore elaboration state in every
build profile.

The review sampled the compiler at `ff6f0a4bacf53c9b8ab789164357e3fc4c558b07`.
It used the normal CLI routes, factorial's flat recursive `Nat` match, a
closely matched refused recursive call, and the native `walk` fixture. The
review inspected production code and existing test assertions. Test execution,
the effect of skipped cleanup on individual programs, and performance
measurements remain open. File links identify the reviewed code. Reconfirm
each premise on the implementation base when framing the work.

The [review plan](COMPILER-ARCHITECTURE-REVIEW.md) describes the criteria and
the three parallel reads behind these findings.

## Compiler walkthrough

`ken-cli` selects the command and source-loading route. The parser in
`ken-elaborator` produces `Expr::EMatch`. Resolution scopes the pattern
binder and produces `RExpr::RMatch`. Elaboration constructs `Term::Elim`.
Factorial's annotated result and flat arms select `check_match_dependent`
with a constant motive. Nested constructor patterns use the general pattern
matrix. The name of the flat handler is a poor guide to this dispatch unless
the reader has already found the selector.
[Factorial](../examples/rosetta/factorial/factorial.ken#L45)
· [Parser](../crates/ken-elaborator/src/parser.rs#L4802)
· [Resolver](../crates/ken-elaborator/src/resolve.rs#L2439)
· [Match selector](../crates/ken-elaborator/src/elab.rs#L3881)

Recursive elaboration stages the signature as opaque so the body can refer
to its own checked identity. The kernel checks the body, runs size-change
termination, checks for cycles through external transparent definitions, and
installs the transparent body and its decreasing positions. Conversion also
uses those positions. A matching test pair uses a refined `Nat` parameter
and changes the recursive argument from the predecessor `m` to the original
`n`. The latter test asserts the exact termination error.
[Recursive elaboration](../crates/ken-elaborator/src/elab.rs#L23513)
· [Kernel admission](../crates/ken-kernel/src/check.rs#L1810)
· [Conversion consumer](../crates/ken-kernel/src/conv.rs#L802)
· [Accepted argument](../crates/ken-elaborator/tests/lang_refined_parameter_structural_recursion.rs#L198)
· [Rejected argument](../crates/ken-elaborator/tests/lang_refined_parameter_structural_recursion.rs#L227)

`ken run` and `ken native-build` share checked-main admission. The interpreter
evaluates checked kernel terms and drives the resulting `HostIO` tree. Native
preparation packages the checked definitions, normalizes acyclic helpers
behind barriers that retain recursive declaration references, and erases
to `RuntimeProgram` with native plans. `ken-runtime` emits a Cranelift object
and links it with the support archive. `ken-runtime-support` owns the IR,
value and store types, and the linked support. `ken-host` supplies the OS
boundary. The native `walk` test checks for a retained self-reference and
compares linked and interpreted observations against explicit exit statuses.
The compilation spec assigns native preservation to differential testing.
[Checked-main admission](../crates/ken-elaborator/src/program_admission.rs#L109)
· [Interpreter path](../crates/ken-cli/src/lib.rs#L444)
· [Recursive closure](../crates/ken-elaborator/src/compiler_driver.rs#L2773)
· [Object and linker](../crates/ken-runtime/src/object_linker_packaging.rs#L1249)
· [Runtime support](../crates/ken-runtime-support/src/lib.rs#L1)
· [Native test](../crates/ken-cli/tests/px8l_recursive_decl_native.rs#L118)
· [Native preservation contract](../spec/40-runtime/45-native-backend.md#L47)

## Proposed work packages

These are candidate cuts for the Steward to size and route. Start with the
Language repair. The Doc ring can independently correct the as-built guide.
Within the native path, take the narrow preparation cleanup early. Release the
erasure repair after a focused probe establishes the failing route. The two
package-processing cleanups can be reviewed independently, with implementation
timed around other changes to the same compiler-driver code.

### 1. Restore elaborator scope in all build profiles

**Suggested owner:** Language. **Priority:** first. **Depends on:** none.

**Evidence.** Ten active-split pops and eleven hidden-binder pops occur in
`debug_assert_eq!` in `elab.rs`. Those operands are skipped with debug
assertions disabled. Later refinement logic reads the top active split, and
surface-name lookup skips positions recorded as hidden. The flat match path
and checked `if` both have these pops. The general pattern matrix already
shows unconditional cleanup followed by the assertion.
[Flat match](../crates/ken-elaborator/src/elab.rs#L11089)
· [Checked if](../crates/ken-elaborator/src/elab.rs#L2792)
· [Refinement consumer](../crates/ken-elaborator/src/elab.rs#L1087)
· [Name lookup](../crates/ken-elaborator/src/elab.rs#L1256)
· [Existing cleanup](../crates/ken-elaborator/src/elab.rs#L27739)

**Deliverable.** Restore the active-split and hidden-binder stacks in ordinary
code. Consolidate their exit operations where the invariants match. Keep
retry snapshot semantics, diagnostics, and the recursive frame budget intact.

**Acceptance evidence.** Recount the affected sites on the work-package
base. Pin at least one discriminating check for each stack with assertions
disabled. Check that a nested or sibling scope sees the original outer split
or its new visible binder after exit, and exercise an error from the enclosed
operation. Run the same rows with assertions enabled. Target the
`lang_infer_if_split_demand_route` integration binary and the relevant rows
of `elab_recursive_frame_budget`. The latter already includes a nested
dependent-match stack guard.
[If and match fixtures](../crates/ken-elaborator/tests/lang_infer_if_split_demand_route.rs#L93)
· [Stack guard](../crates/ken-elaborator/tests/elab_recursive_frame_budget.rs#L142)

### 2. Put the live compiler routes in the implementation guide

**Suggested owner:** Doc, with Librarian review. **Depends on:** none.

**Evidence.** The native guide describes report-based packaging that takes
runtime-run and comparison reports. `ken native-build` reaches the bound
process packaging API, which takes a `RuntimeProgram`, checked entrypoint
metadata, and a resource profile. The erasure guide currently leads with the
generic package route. The command uses checked-host erasure with a join plan.
[Native guide](../library/guide/compiler/native-backend.md#L11)
· [Erasure guide](../library/guide/compiler/artifacts-and-erasure.md#L26)
· [Report-based packaging](../crates/ken-runtime/src/object_linker_packaging.rs#L832)
· [Bound process packaging](../crates/ken-runtime/src/object_linker_packaging.rs#L1184)

**Deliverable and acceptance.** In the compiler guide, trace both native APIs
by name and show how to reach the one the command uses. Add source links for
the flat versus nested match dispatch and the ownership of IR, lowering,
linked support, and host services. A reader starting from `ken native-build`
or from an annotated `Nat` match should reach the correct implementation and
be able to tell which admission, erasure, and artifact checks that route
actually performs. Keep the guide's tested assurance language.

### 3. Make the production native preparation stages explicit

**Suggested owner:** Runtime, with Architect review. **Depends on:** none.

**Evidence.** `prepare_native_program_from_elaborated` carries an admitted
package, normalized bodies, a planned package, and an executable view. The
flag `main_has_host_effect` is set to `true` after checked-main admission and
still guards three branches, including an alternate erasure call. A `Ret`-only
`HostIO` root follows the checked-host path too. Preparation already returns an
immutable compiler-owned object that emission consumes.
[Flag and admission](../crates/ken-elaborator/src/compiler_driver.rs#L2692)
· [Normalized body writer](../crates/ken-elaborator/src/compiler_driver.rs#L2884)
· [Executable view](../crates/ken-elaborator/src/compiler_driver.rs#L3043)
· [Preparation boundary](../crates/ken-elaborator/src/compiler_driver.rs#L3131)

**Deliverable.** Make mandatory checked-host preparation unconditional and
give the normalization, erasure and planning, and final artifact binding
steps code-level boundaries a reader can follow from the entry. Preserve
the separate generic package API and the coupling between each body version
and its positional erasure plan. Keep the current meaning of the source
package and executable-view identities.

**Acceptance evidence.** Compare selected closure membership, hashes and
plan bytes at the relevant boundaries before and after the cleanup for a
`Ret`-only root and an effectful root. Check that both produce the same
expected observations as before and that a refused recursive source still
fails before emission. Target named rows in `px4b_native_production` and
`px8l_recursive_decl_native`. The latter covers finite recursion and explicit
exit statuses under different runtime inputs.
[Production control](../crates/ken-cli/tests/px4b_native_production.rs#L82)
· [Recursive control](../crates/ken-cli/tests/px8l_recursive_decl_native.rs#L118)

### 4. Preserve native plan context through value erasure

**Suggested owner:** Runtime, with Architect review. **Depends on:** a probe
that demonstrates the producer-to-consumer mismatch on the implementation
base. The native preparation cleanup can land first without changing the
probe's success condition.

**Evidence.** The collector visits primitive operands and retained record
fields for calls of a computational induction hypothesis. Planned value
lowering delegates both forms to ordinary erasure. The ordinary recursive
calls carry neither the plan nor its occurrence path. If a collected call
appears exclusively there, the final consumption check can reject an unbound
seed. The trace establishes that the two traversals differ. A triggering Ken
input remains to be shown.
[Collector](../crates/ken-elaborator/src/compiler_driver.rs#L2165)
· [Fallback](../crates/ken-elaborator/src/erasure.rs#L4337)
· [Record recursion](../crates/ken-elaborator/src/erasure.rs#L7487)
· [Primitive recursion](../crates/ken-elaborator/src/erasure.rs#L7701)
· [Consumption check](../crates/ken-elaborator/src/erasure.rs#L1840)

**Probe.** Adapt the `Join` example in `nc14_data_match_lowering` so a single
recursive-result use appears in a primitive operand. Try a retained field
as a second case. Use `prepare_native_target_sources` to check that the
producer creates a seed for the intended occurrence and that the planned
consumer either loses it or succeeds. Use a corresponding direct use and the
existing unplanned route as controls. If normalization changes the source
shape, report which checked body reaches the collector and recut the repair
around the measured failing form.
[Source example](../crates/ken-elaborator/tests/nc14_data_match_lowering.rs#L37)
· [Planned and unplanned entries](../crates/ken-elaborator/tests/nc14_data_match_lowering.rs#L181)

**Deliverable and acceptance.** Give ordinary value lowering one account of
its executable children, with explicit support for plan state and checked
occurrence paths. Preserve the independent collector, erased-field omission,
and the exactly-once check. The repaired rows should consume the appropriate
seed, emit a marker at the expected occurrence, and agree with the interpreter
and a literal expected result. Demonstrate that bypassing plan propagation
or omitting a required seed fails the intended assertion. Use the named
`nc14_data_match_lowering` rows and a normal native CLI row if the probe also
reaches the application route.

### 5. Reuse checked-package validation within each traversal

**Suggested owner:** Runtime. **Depends on:** none. Coordinate the edit with
the preparation and erasure packages because the files overlap.

**Evidence and deliverable.** The induction-hypothesis collector and the host
declaration-closure walk call the raw body-view API once per declaration.
That API rechecks the package header, coherence and fingerprints. Reuse
`ValidatedCheckedCorePackage` and the internal body-view API as the closure
index already does. Keep public validation and per-target selection checks.
Obtain a fresh witness for the normalized package after a rewrite.
[Validation and witness](../crates/ken-elaborator/src/checked_core.rs#L1453)
· [Collector loop](../crates/ken-elaborator/src/compiler_driver.rs#L2286)
· [Declaration walk](../crates/ken-elaborator/src/erasure.rs#L317)
· [Existing reuse](../crates/ken-elaborator/src/compiler_driver.rs#L5999)

**Acceptance evidence.** Count validation calls for a fixture with multiple
reached declarations and show that each traversal validates its immutable
package once. Compare selected views and artifact identities. Stale target
selection and malformed raw packages should still fail their existing checks.
Use the named body-view stale-package test and applicable closure-index and
data-match test rows. Treat elapsed-time savings as unmeasured unless timed.
[Stale-package test](../crates/ken-elaborator/src/checked_core.rs#L7456)
· [Closure-index controls](../crates/ken-elaborator/src/compiler_driver/closure_index_tests.rs#L299)

### 6. Build the recursion metadata graph once per package

**Suggested owner:** Runtime. **Depends on:** none.

**Evidence and deliverable.** `add_admitted_recursion_metadata` builds the
whole reverse reference graph inside its per-component loop. Hoist that
construction while preserving the current component ordering and symbol
assignment. A graph helper can follow if it has another consumer with the
same edge contract. The package walker skips type positions, while the
kernel's transparent-reference index includes them. Preserve each traversal's
edge selection.
[Reverse graph](../crates/ken-elaborator/src/compiler_driver.rs#L4149)
· [Executable references](../crates/ken-elaborator/src/compiler_driver.rs#L4224)
· [Kernel reference index](../crates/ken-kernel/src/env.rs#L852)

**Acceptance evidence.** Compare emitted group membership, deterministic
symbols, and package hashes on an acyclic declaration set, a self-cycle,
and a mutual group. Use a mixed graph with more than one component to check
that the reverse graph is built once. Retain the native recursive-closure
check in `px8l_recursive_decl_native`. The proof and termination authority
remain the kernel's existing admission gate.
