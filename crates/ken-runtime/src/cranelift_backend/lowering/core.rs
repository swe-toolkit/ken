//! The lowering core -- reducible, not the indivisible SCC RT-SPLIT
//! §10.1/§10.2 first called it.
//!
//! Moved verbatim from `cranelift_backend.rs` in RT-SPLIT slice 4; the
//! 29-method SCC plus `compile_expr_into_module`. **Doc erratum reconciled
//! at `RT-BACKEND-SPLIT-CLOSURE` (item 18):** items 11-12 falsified the
//! "indivisible" claim -- `RT-LOWERING-VALUES-BOUNDARY-SPLIT` (item 11) and
//! `RT-SOURCE-MACHINE-TYPES-SPLIT` (item 12) each relocated whole method
//! families out to sibling modules (`boundary.rs`, `source.rs`) via
//! `pub(super)`, with the struct and its field ownership retained at the
//! LCA. The realized structure: **type/field-ownership is LCA-pinned in
//! `core.rs`; method families relocate to sibling modules via
//! `pub(super)`** -- a comment reconciliation, not a further code move,
//! grounded by Architect `evt_4x0gdq2vmyz8j`, which ruled `core.rs` IS
//! reducible. Imports come only from this module's parent, per §10.5.

// Re-exported at facade scope so this module's `tests` subtree inherits the
// same names; a private `use` cannot be re-globbed by a descendant.
pub(in crate::cranelift_backend) use super::*;

// `RT-EMITTER-CALLS-RETURNS-SPLIT` `D1` -- `RECURSIVE_POSITION_UNIT_CALLS`
// and its accessor moved to the sibling `calls` module (this file's own
// `compile_expr_into_module` still touches the static directly to reset it,
// and the `core/tests` glob chain still reaches the accessor by bare name,
// matching the `boundary`/`source` imports' own re-export shape).
use super::joins::joined_value_continues;
use crate::cranelift_backend::surface::LoweringCause;
#[cfg(test)]
use super::calls::{recursive_position_unit_calls, RECURSIVE_POSITION_UNIT_CALLS};

// `RT-LOWERING-VALUES-BOUNDARY-SPLIT` `D1` — `LoweredVariant`,
// `BoundaryDisposition` and (under `#[cfg(test)]`) `BoundaryTransferInvokingSite`
// arrive via `use super::*` above (`mod.rs` needs them directly and
// re-exports them there). The rest of the `boundary` vocabulary has no
// production caller in this file -- only its `tests` subtree does -- so it
// is imported in `tests/mod.rs` instead (AC-8 class 2), not here.

#[cfg(any(test, feature = "px8-ds-test-support"))]
thread_local! {
    static EXIT_CODE_CASE_OF_CASE_ROUTES: std::cell::Cell<usize> =
        const { std::cell::Cell::new(0) };
}

#[cfg(any(test, feature = "px8-ds-test-support"))]
fn note_exit_code_case_of_case_route() {
    EXIT_CODE_CASE_OF_CASE_ROUTES.with(|routes| {
        let count = routes.get() + 1;
        routes.set(count);
        if std::env::var_os("RT_TREE_ROUTE_CENSUS").is_some() {
            eprintln!("RT_TREE_ROUTE_CENSUS hit={count}");
        }
    });
}

#[cfg(feature = "px8-ds-test-support")]
#[doc(hidden)]
pub fn with_exit_code_case_of_case_route_count<T>(operation: impl FnOnce() -> T) -> (T, usize) {
    struct Restore(usize);
    impl Drop for Restore {
        fn drop(&mut self) {
            EXIT_CODE_CASE_OF_CASE_ROUTES.with(|routes| routes.set(self.0));
        }
    }
    let prior = EXIT_CODE_CASE_OF_CASE_ROUTES.with(|routes| routes.replace(0));
    let _restore = Restore(prior);
    let result = operation();
    let count = EXIT_CODE_CASE_OF_CASE_ROUTES.with(std::cell::Cell::get);
    (result, count)
}

/// Observe the emitted answer relation and detached seat on real program builds.
/// No event is recorded without an explicit test-support observation window.
#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProducerAlternativeAnswerObservation {
    Writer {
        owner: String,
        result: u32,
        target: u32,
        issued_member: bool,
        raw_answer: bool,
        returned_carried: bool,
    },
    Seat {
        owner: String,
        result: u32,
        members: usize,
        carried: bool,
        same_word: bool,
        instructions_emitted: usize,
    },
}

#[cfg(feature = "px8-ds-test-support")]
thread_local! {
    static PRODUCER_ALTERNATIVE_ANSWERS:
        std::cell::RefCell<Option<Vec<ProducerAlternativeAnswerObservation>>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(feature = "px8-ds-test-support")]
#[doc(hidden)]
pub fn with_producer_alternative_answer_observations<T>(
    operation: impl FnOnce() -> T,
) -> (T, Vec<ProducerAlternativeAnswerObservation>) {
    PRODUCER_ALTERNATIVE_ANSWERS.with(|slot| {
        assert!(slot.borrow().is_none(), "answer observation windows cannot nest");
        *slot.borrow_mut() = Some(Vec::new());
    });
    let result = operation();
    let rows = PRODUCER_ALTERNATIVE_ANSWERS.with(|slot| {
        slot.borrow_mut().take().expect("answer observation window")
    });
    (result, rows)
}

#[cfg(feature = "px8-ds-test-support")]
fn record_producer_alternative_answer(row: ProducerAlternativeAnswerObservation) {
    PRODUCER_ALTERNATIVE_ANSWERS.with(|slot| {
        if let Some(rows) = slot.borrow_mut().as_mut() {
            rows.push(row);
        }
    });
}

/// Test-only observation at the actual multi-edge detached-result refusal.
#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DetachedResultSeatRefusalObservation {
    /// Each causal edge's own result and construct, observed as a pair.
    pub edges: Vec<(u32, u32)>,
}

#[cfg(feature = "px8-ds-test-support")]
thread_local! {
    static DETACHED_RESULT_SEAT_REFUSALS:
        std::cell::RefCell<Option<Vec<DetachedResultSeatRefusalObservation>>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(feature = "px8-ds-test-support")]
pub fn with_detached_result_seat_refusals<T>(
    operation: impl FnOnce() -> T,
) -> (T, Vec<DetachedResultSeatRefusalObservation>) {
    DETACHED_RESULT_SEAT_REFUSALS.with(|slot| {
        assert!(slot.borrow().is_none(), "detached-result observation windows cannot nest");
        *slot.borrow_mut() = Some(Vec::new());
    });
    let result = operation();
    let rows = DETACHED_RESULT_SEAT_REFUSALS.with(|slot| {
        slot.borrow_mut().take().expect("detached-result observation window")
    });
    (result, rows)
}

mod primitive;

#[cfg(test)]
#[derive(Clone, Copy, Debug)]
struct RtSeedDirectWord {
    worker_body_origin: StaticOriginId,
    source_owner: PredeclaredFunctionId,
    ordinal: u32,
    word: cranelift_codegen::ir::Value,
}

#[cfg(test)]
thread_local! {
    static RT_SEED_DIRECT_WORDS: std::cell::RefCell<Vec<RtSeedDirectWord>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
fn rt_seed_direct_words_take() -> Vec<RtSeedDirectWord> {
    RT_SEED_DIRECT_WORDS.with(|cell| std::mem::take(&mut *cell.borrow_mut()))
}

/// The lowered capture operands of one lexical closure construction, with a
/// captured static formal replaced by its capture run after the dynamic
/// captures. `has_static_slot` is whether any capture was replaced.
pub(super) struct SplicedClosureCaptures {
    pub(super) operands: Vec<LoweringOperand>,
    /// What each operand is, beside it (Architect evt_4arqpm925jchd, 2).
    pub(super) words: Vec<SplicedCaptureWord>,
    pub(super) has_static_slot: bool,
}

/// One word of a lexical closure's capture run as the splice built it: a
/// literal capture at its own occurrence, or word `word` of the `argument`th
/// static capture's run, which replaces the literal capture at position
/// `slot` (whose occurrence is `origin`). The run coordinate
/// `(argument, word, slot)` is derived from the splice alone, independently
/// of the planner's `ClosureCaptureWord`, which the boundary emitter compares
/// it against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::cranelift_backend) enum SplicedCaptureWord {
    Literal { origin: StaticOriginId },
    Run { argument: u32, word: u32, slot: u32, origin: StaticOriginId },
}

impl SplicedCaptureWord {
    /// The source occurrence the word stands at: its own, or the static
    /// capture's its run replaces.
    pub(in crate::cranelift_backend) fn origin(self) -> StaticOriginId {
        match self {
            SplicedCaptureWord::Literal { origin } | SplicedCaptureWord::Run { origin, .. } => origin,
        }
    }
}

struct ClaimedContinuationResult {
    identity: ContinuationCallIdentity,
    recursive_position: u32,
    answer: RoutedAnswer,
}

#[derive(Clone)]
enum ContinuationOperandEnvironment {
    DirectEmission,
    CheckedIhTransport(CheckedIhEnvironmentTransport),
}

// `RT-SOURCE-MACHINE-TYPES-SPLIT` `D2` -- `source::tests` (a sibling
// subtree, not a descendant of `core`) reaches this module's widened
// shared fixtures by path, so the module itself must be nameable from
// there too; `pub(super)` alone reaches `lowering` but not a further
// descendant, so this needs the full `lowering`-subtree qualifier.
#[cfg(test)]
pub(in crate::cranelift_backend::lowering) mod tests;

/// Both eliminator kinds use the same checked-family identity test. A case
/// whose spelling merely resembles ITree must not make an exit a family frame.
fn floor_itree_frame_has_case<'a>(
    symbols: &crate::NativeProcessSymbols,
    constructors: impl IntoIterator<Item = &'a RuntimeSymbol>,
) -> bool {
    constructors
        .into_iter()
        .any(|constructor| symbols.is_itree_constructor(constructor))
}

#[cfg(test)]
mod itree_role_identity_tests {
    use super::*;

    /// Promise class: durable invariant (spec/40-runtime/45-native-backend.md).
    /// MEASURED: the exact production eliminator-case predicate rejects a
    /// non-floor ITree-looking Ret and admits a checked Ret under another name.
    /// CLAIMED: terminal exit handling uses checked ITree family identity.
    /// THE GAP: this tests the predicate's two constructor populations, not
    /// every path into lower_computational_producer_construct.
    #[test]
    fn terminal_exit_frame_uses_closed_checked_itree_case_identity() {
        let mut symbols = crate::NativeProcessSymbols::legacy_prelude();
        symbols.itree_ret = "ctor:checked::Session::Return".to_string();
        symbols.itree_vis = "ctor:checked::Session::Visible".to_string();
        let wrong = concat!("ctor:other::ITree", "::Ret").to_string();
        assert!(!floor_itree_frame_has_case(&symbols, [&wrong]));
        assert!(floor_itree_frame_has_case(&symbols, [&symbols.itree_ret]));
        assert!(floor_itree_frame_has_case(
            &symbols,
            [&wrong, &symbols.itree_vis]
        ));
    }
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct InvocationReturnTransportDecision {
    owner: ContinuationEmissionOwner,
    producer: StaticOriginId,
    has_transport: bool,
}

#[cfg(test)]
thread_local! {
    static INVOCATION_RETURN_TRANSPORT_DECISIONS:
        std::cell::RefCell<Vec<InvocationReturnTransportDecision>> =
        const { std::cell::RefCell::new(Vec::new()) };
    static C2_UNIT_EMISSION_EPOCH: std::cell::Cell<Option<u64>> =
        const { std::cell::Cell::new(None) };
    static SUPPRESS_REQUIRED_CONSUMER_ROUTE: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
    static REQUIRED_CONSUMER_ROUTE_SUPPRESSIONS: std::cell::Cell<usize> =
        const { std::cell::Cell::new(0) };
}

/// Compile-preserving controls for the two consumption seats of the
/// handler-owned Deferred-response decomposition, for the in-place bracket
/// settlement that now consumes a marked S's K at its handler, and for the
/// carried stack that keeps a bracket's return clause.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HandlerOwnedDeferredResponseMutation {
    SuppressUnitlessDrive,
    SuppressLocalContinuationDrive,
    SuppressBracketInPlaceContinuation,
    DropBracketReturnClause,
}

#[cfg(feature = "px8-ds-test-support")]
thread_local! {
    static HANDLER_OWNED_DEFERRED_RESPONSE_MUTATION:
        std::cell::Cell<Option<HandlerOwnedDeferredResponseMutation>> =
        const { std::cell::Cell::new(None) };
    static HANDLER_OWNED_DEFERRED_RESPONSE_MUTATION_APPLICATIONS:
        std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static DROPPED_BRACKET_RETURN_CLAUSES: std::cell::RefCell<Vec<(u32, String)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(feature = "px8-ds-test-support")]
pub fn with_handler_owned_deferred_response_mutation<T>(
    mutation: HandlerOwnedDeferredResponseMutation,
    operation: impl FnOnce() -> T,
) -> (T, usize) {
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            HANDLER_OWNED_DEFERRED_RESPONSE_MUTATION.with(|slot| slot.set(None));
        }
    }
    HANDLER_OWNED_DEFERRED_RESPONSE_MUTATION.with(|slot| {
        assert_eq!(
            slot.replace(Some(mutation)),
            None,
            "handler-owned Deferred-response mutations cannot nest",
        );
    });
    HANDLER_OWNED_DEFERRED_RESPONSE_MUTATION_APPLICATIONS.with(|count| count.set(0));
    DROPPED_BRACKET_RETURN_CLAUSES.with(|clauses| clauses.borrow_mut().clear());
    let _restore = Restore;
    let result = operation();
    let applications =
        HANDLER_OWNED_DEFERRED_RESPONSE_MUTATION_APPLICATIONS.with(std::cell::Cell::get);
    (result, applications)
}

#[cfg(feature = "px8-ds-test-support")]
pub fn handler_owned_deferred_response_mutation_is_exact() -> bool {
    HANDLER_OWNED_DEFERRED_RESPONSE_MUTATION.with(|slot| slot.get().is_none())
}

/// The (region ordinal, clause origin) pairs the current
/// DropBracketReturnClause scope removed from a carried stack, recorded at
/// the seat that drops them rather than read back from the refusal.
#[cfg(feature = "px8-ds-test-support")]
pub fn dropped_bracket_return_clauses() -> Vec<(u32, String)> {
    DROPPED_BRACKET_RETURN_CLAUSES.with(|clauses| clauses.borrow().clone())
}

#[cfg(feature = "px8-ds-test-support")]
fn record_dropped_bracket_return_clauses(clauses: impl Iterator<Item = (u32, StaticOriginId)>) {
    DROPPED_BRACKET_RETURN_CLAUSES.with(|dropped| {
        dropped
            .borrow_mut()
            .extend(clauses.map(|(region, clause)| (region, format!("{clause:?}"))));
    });
}

#[cfg(not(feature = "px8-ds-test-support"))]
fn record_dropped_bracket_return_clauses(_: impl Iterator<Item = (u32, StaticOriginId)>) {}

#[cfg(feature = "px8-ds-test-support")]
fn handler_owned_deferred_response_mutation_applies(
    mutation: HandlerOwnedDeferredResponseMutation,
) -> bool {
    let applies =
        HANDLER_OWNED_DEFERRED_RESPONSE_MUTATION.with(|slot| slot.get() == Some(mutation));
    if applies {
        HANDLER_OWNED_DEFERRED_RESPONSE_MUTATION_APPLICATIONS
            .with(|count| count.set(count.get() + 1));
    }
    applies
}

#[cfg(not(feature = "px8-ds-test-support"))]
fn handler_owned_deferred_response_mutation_applies(
    _: HandlerOwnedDeferredResponseMutation,
) -> bool {
    false
}

#[cfg(test)]
fn reset_invocation_return_transport_decisions() {
    INVOCATION_RETURN_TRANSPORT_DECISIONS.with(|decisions| decisions.borrow_mut().clear());
}

#[cfg(test)]
fn invocation_return_transport_decisions() -> Vec<InvocationReturnTransportDecision> {
    INVOCATION_RETURN_TRANSPORT_DECISIONS.with(|decisions| decisions.borrow().clone())
}

#[cfg(test)]
pub(in crate::cranelift_backend) fn with_required_consumer_route_suppressed<T>(
    run: impl FnOnce() -> T,
) -> (T, usize) {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            SUPPRESS_REQUIRED_CONSUMER_ROUTE.with(|cell| cell.set(self.0));
        }
    }
    let previous = SUPPRESS_REQUIRED_CONSUMER_ROUTE.with(|cell| cell.replace(true));
    REQUIRED_CONSUMER_ROUTE_SUPPRESSIONS.with(|cell| cell.set(0));
    let restore = Restore(previous);
    let result = run();
    let applications = REQUIRED_CONSUMER_ROUTE_SUPPRESSIONS.with(std::cell::Cell::get);
    drop(restore);
    (result, applications)
}

/// **`D2` reachability — how many times the ported seed-callee arm reached its
/// HANDOFF POINT: arity checked, every capture resolved, inputs handed to the
/// existing typed call path.**
///
/// Without this the `AC-6` controls cannot discriminate. The canonical seed
/// returned `7` on the retired monolithic lane and `7` through the port, so
/// a green observation is consistent with the port never running. Counting the
/// arm's own handoff is what separates "the program still works" from "the
/// program went through the mechanism `D2` built".
///
/// **This is NOT an emission oracle, and the distinction is load-bearing.** The
/// increment precedes `call_declared_unit`, and the actual call instruction is
/// emitted later in the unchanged transport (`lowering/mod.rs`, at the
/// `builder.ins().call`). Between the two, target lookup, descriptor and input
/// checks, carrier transfer and host-context resolution can all still refuse.
/// So `(Err(_), count == 1)` is reachable **without any unit call existing**.
///
/// ⇒ The count alone proves the **handoff**. Evidence for a *completed* typed
/// unit call is the pair **successful outcome AND count 1**, which is how every
/// positive row below reads it. A count of **0** proves refusal *before* the
/// handoff, which is the distinct thing `AC-6.2` asserts.
#[cfg(test)]
thread_local! {
    static SEED_CALLEE_UNIT_PORTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(in crate::cranelift_backend) fn reset_seed_callee_unit_ports() {
    SEED_CALLEE_UNIT_PORTS.with(|cell| cell.set(0));
}

#[cfg(test)]
pub(in crate::cranelift_backend) fn seed_callee_unit_ports() -> usize {
    SEED_CALLEE_UNIT_PORTS.with(std::cell::Cell::get)
}

/// **`R3` — a TEST-ONLY arm for the `D2f` emitter installer.**
///
/// **This does not arm anything in production.** `D2F_EMITTER_ARMED` stays
/// `false` and is the only authority a production compile consults; this switch
/// is `#[cfg(test)]`, defaults to off, and is reset by the guard below.
///
/// **It exists because the ruling forbids a narrative-only stop claim.**
/// Architect `evt_6kn9ckdnbf0ph` §5 requires the corrected comment on that
/// installer to *"have a control or assertion that becomes red when the
/// statement ceases to be true"*. The statement is about what the **armed**
/// compile does, so pinning it needs a seat that can arm — and a `const` in a
/// function body has none. Without this switch the corrected comment would be
/// exactly the unfalsifiable planning authority the ruling is retiring.
#[cfg(test)]
thread_local! {
    static D2F_EMITTER_TEST_ARM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Arm the `D2f` installer for the current test thread. **Always pair with
/// [`D2fEmitterTestArm`]** so an early return or a panicking assertion cannot
/// leave the thread armed for the next test that runs on it.
#[cfg(test)]
fn set_d2f_emitter_test_arm(armed: bool) {
    D2F_EMITTER_TEST_ARM.with(|cell| cell.set(armed));
}

/// RAII arm, so "armed" can never outlive the block that wanted it.
///
/// The thread-local switches in this file are reset by explicit calls, and that
/// is safe for counters — a stale count is read, not acted on. **An armed gate
/// is different in kind**: leaking it changes what a *later, unrelated* compile
/// does, and the ruling's "never permanently" is a property of the whole suite
/// rather than of one test.
#[cfg(test)]
pub(in crate::cranelift_backend) struct D2fEmitterTestArm;

#[cfg(test)]
impl D2fEmitterTestArm {
    pub(in crate::cranelift_backend) fn arm() -> Self {
        set_d2f_emitter_test_arm(true);
        Self
    }
}

#[cfg(test)]
impl Drop for D2fEmitterTestArm {
    fn drop(&mut self) {
        set_d2f_emitter_test_arm(false);
    }
}

#[cfg(test)]
fn d2f_emitter_test_armed() -> bool {
    D2F_EMITTER_TEST_ARM.with(std::cell::Cell::get)
}

#[cfg(not(test))]
fn d2f_emitter_test_armed() -> bool {
    false
}

/// Test-only corruption of the checked static worker presented at the fused
/// consuming-call closure boundary.
#[cfg(test)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum D2fWorkerBodyMutation {
    Exact,
    UseConsumingCallOrigin,
}

#[cfg(test)]
thread_local! {
    static D2F_WORKER_BODY_MUTATION: std::cell::Cell<D2fWorkerBodyMutation> =
        const { std::cell::Cell::new(D2fWorkerBodyMutation::Exact) };
}

/// Run one compile with a single worker-body defect installed. The guard
/// restores exact behaviour if lowering returns early or unwinds.
#[cfg(test)]
pub(in crate::cranelift_backend) fn with_d2f_worker_body_mutation<R>(
    mutation: D2fWorkerBodyMutation,
    run: impl FnOnce() -> R,
) -> R {
    struct Restore(D2fWorkerBodyMutation);

    impl Drop for Restore {
        fn drop(&mut self) {
            D2F_WORKER_BODY_MUTATION.with(|cell| cell.set(self.0));
        }
    }

    let previous = D2F_WORKER_BODY_MUTATION.with(|cell| cell.replace(mutation));
    let _restore = Restore(previous);
    run()
}

/// Test-only corruption of the consuming-call identity presented to the claim
/// closure after the production selector has selected the exact claim.
#[cfg(test)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum D2fConsumingCallMutation {
    Exact,
    UseProjectedArgumentOccurrence,
}

#[cfg(test)]
thread_local! {
    static D2F_CONSUMING_CALL_MUTATION: std::cell::Cell<D2fConsumingCallMutation> =
        const { std::cell::Cell::new(D2fConsumingCallMutation::Exact) };
}

/// Run one compile with a single post-selection consuming-call defect. The
/// guard restores exact behaviour if lowering returns early or unwinds.
#[cfg(test)]
pub(in crate::cranelift_backend) fn with_d2f_consuming_call_mutation<R>(
    mutation: D2fConsumingCallMutation,
    run: impl FnOnce() -> R,
) -> R {
    struct Restore(D2fConsumingCallMutation);

    impl Drop for Restore {
        fn drop(&mut self) {
            D2F_CONSUMING_CALL_MUTATION.with(|cell| cell.set(self.0));
        }
    }

    let previous = D2F_CONSUMING_CALL_MUTATION.with(|cell| cell.replace(mutation));
    let _restore = Restore(previous);
    run()
}

/// Test-only corruption of the real declared-call operand run after the exact
/// fusion claim and all hoistable closure checks have succeeded.
#[cfg(test)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum D2fCallBuildMutation {
    Exact,
    WithholdLastDeclaredInput,
}

#[cfg(test)]
thread_local! {
    static D2F_CALL_BUILD_MUTATION: std::cell::Cell<D2fCallBuildMutation> =
        const { std::cell::Cell::new(D2fCallBuildMutation::Exact) };
    static D2F_CALL_BUILD_MUTATION_APPLICATIONS: std::cell::Cell<usize> =
        const { std::cell::Cell::new(0) };
}

/// Run one compile with a post-selection declared-call defect. The application
/// count proves the compile reached the real call-build boundary rather than an
/// earlier selector or preflight refusal.
#[cfg(test)]
pub(in crate::cranelift_backend) fn with_d2f_call_build_mutation<R>(
    mutation: D2fCallBuildMutation,
    run: impl FnOnce() -> R,
) -> (R, usize) {
    struct Restore(D2fCallBuildMutation);

    impl Drop for Restore {
        fn drop(&mut self) {
            D2F_CALL_BUILD_MUTATION.with(|cell| cell.set(self.0));
        }
    }

    let previous = D2F_CALL_BUILD_MUTATION.with(|cell| cell.replace(mutation));
    D2F_CALL_BUILD_MUTATION_APPLICATIONS.with(|cell| cell.set(0));
    let _restore = Restore(previous);
    let result = run();
    let applications = D2F_CALL_BUILD_MUTATION_APPLICATIONS.with(std::cell::Cell::get);
    (result, applications)
}

/// Test-only reintroduction of the forbidden direct fused call at the outer
/// realization's post-field seam.
#[cfg(test)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum D2fPostFieldDirectCallMutation {
    Exact,
    ReintroduceDirectFusionCall,
}

#[cfg(test)]
thread_local! {
    static D2F_POST_FIELD_DIRECT_CALL_MUTATION:
        std::cell::Cell<D2fPostFieldDirectCallMutation> =
        const { std::cell::Cell::new(D2fPostFieldDirectCallMutation::Exact) };
    static D2F_POST_FIELD_DIRECT_CALL_SCOPE: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
    static D2F_DEFERRED_POST_FIELD_DIRECT_CALL:
        std::cell::RefCell<Option<D2fDeferredPostFieldDirectCall>> =
        const { std::cell::RefCell::new(None) };
    static D2F_POST_FIELD_DIRECT_CALL_APPLICATIONS: std::cell::Cell<usize> =
        const { std::cell::Cell::new(0) };
}

/// Run one compile with the post-field route mutation installed. The
/// application count is recorded only after the real consuming call has been
/// selected and all of its closure checks have succeeded.
#[cfg(test)]
pub(in crate::cranelift_backend) fn with_d2f_post_field_direct_call_mutation<R>(
    mutation: D2fPostFieldDirectCallMutation,
    run: impl FnOnce() -> R,
) -> (R, usize) {
    struct Restore(D2fPostFieldDirectCallMutation);

    impl Drop for Restore {
        fn drop(&mut self) {
            D2F_POST_FIELD_DIRECT_CALL_MUTATION.with(|cell| cell.set(self.0));
            D2F_POST_FIELD_DIRECT_CALL_SCOPE.with(|cell| cell.set(false));
            D2F_DEFERRED_POST_FIELD_DIRECT_CALL.with(|cell| {
                cell.borrow_mut().take();
            });
        }
    }

    let previous = D2F_POST_FIELD_DIRECT_CALL_MUTATION.with(|cell| cell.replace(mutation));
    D2F_POST_FIELD_DIRECT_CALL_SCOPE.with(|cell| cell.set(false));
    D2F_DEFERRED_POST_FIELD_DIRECT_CALL.with(|cell| {
        assert!(
            cell.borrow_mut().take().is_none(),
            "a prior post-field direct-call mutation left a deferred call behind"
        );
    });
    D2F_POST_FIELD_DIRECT_CALL_APPLICATIONS.with(|cell| cell.set(0));
    let _restore = Restore(previous);
    let result = run();
    let applications = D2F_POST_FIELD_DIRECT_CALL_APPLICATIONS.with(std::cell::Cell::get);
    (result, applications)
}

#[cfg(test)]
struct D2fPostFieldDirectCallScope(bool);

#[cfg(test)]
impl D2fPostFieldDirectCallScope {
    fn enter() -> Self {
        let active = D2F_POST_FIELD_DIRECT_CALL_MUTATION.with(std::cell::Cell::get)
            == D2fPostFieldDirectCallMutation::ReintroduceDirectFusionCall;
        if active {
            D2F_POST_FIELD_DIRECT_CALL_SCOPE.with(|cell| {
                assert!(
                    !cell.replace(true),
                    "the post-field direct-call mutation scope cannot nest"
                );
            });
        }
        Self(active)
    }
}

#[cfg(test)]
impl Drop for D2fPostFieldDirectCallScope {
    fn drop(&mut self) {
        if self.0 {
            D2F_POST_FIELD_DIRECT_CALL_SCOPE.with(|cell| cell.set(false));
        }
    }
}

#[cfg(test)]
fn d2f_post_field_direct_call_scope_is_active() -> bool {
    D2F_POST_FIELD_DIRECT_CALL_SCOPE.with(std::cell::Cell::get)
}

/// The production exclusion. Mutation proof temporarily relaxes only this
/// predicate while leaving the deferred real call and its population intact.
#[cfg(test)]
fn d2f_post_field_direct_call_is_excluded() -> bool {
    D2F_POST_FIELD_DIRECT_CALL_MUTATION.with(std::cell::Cell::get)
        == D2fPostFieldDirectCallMutation::ReintroduceDirectFusionCall
}

/// Test-only loss of the real claim after the outer selector has selected it
/// and completed closure, but before the selected body may be lowered.
#[cfg(test)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum D2fOuterClaimStateMutation {
    Exact,
    EscapeAfterClosure,
}

#[cfg(test)]
thread_local! {
    static D2F_OUTER_CLAIM_STATE_MUTATION: std::cell::Cell<D2fOuterClaimStateMutation> =
        const { std::cell::Cell::new(D2fOuterClaimStateMutation::Exact) };
    static D2F_OUTER_CLAIM_STATE_MUTATION_APPLICATIONS: std::cell::Cell<usize> =
        const { std::cell::Cell::new(0) };
}

/// Run one compile with the selected outer claim removed from the outstanding
/// population after closure. The application count distinguishes the intended
/// post-closure corruption from an earlier selector refusal.
#[cfg(test)]
pub(in crate::cranelift_backend) fn with_d2f_outer_claim_state_mutation<R>(
    mutation: D2fOuterClaimStateMutation,
    run: impl FnOnce() -> R,
) -> (R, usize) {
    struct Restore(D2fOuterClaimStateMutation);

    impl Drop for Restore {
        fn drop(&mut self) {
            D2F_OUTER_CLAIM_STATE_MUTATION.with(|cell| cell.set(self.0));
        }
    }

    let previous =
        D2F_OUTER_CLAIM_STATE_MUTATION.with(|cell| cell.replace(mutation));
    D2F_OUTER_CLAIM_STATE_MUTATION_APPLICATIONS.with(|cell| cell.set(0));
    let _restore = Restore(previous);
    let result = run();
    let applications =
        D2F_OUTER_CLAIM_STATE_MUTATION_APPLICATIONS.with(std::cell::Cell::get);
    (result, applications)
}

/// The production detector, separate from the test-only ledger corruption so
/// mutation proof can retain the escaped population while relaxing only this
/// check.
fn fusion_outer_claim_is_outstanding(
    ledger: &FusionRegionClaimLedger,
    fusion: StaticContinuationFusionId,
) -> bool {
    ledger.claim(fusion).is_some()
}

/// Test-only corruption of the already-projected fused capture suffix.
///
/// Every altered member is a real projection through the selected claim and
/// the current function's entry ABI. No arm constructs an authority or an ABI
/// operand; the arms only remove, repeat, reorder, or reselect values already
/// present in that exact projection.
#[cfg(test)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum D2fCaptureProjectionMutation {
    Exact,
    DropLast,
    DuplicateFirst,
    SwapFirstTwo,
    UseSecondSourceForFirst,
}

#[cfg(test)]
thread_local! {
    static D2F_CAPTURE_PROJECTION_MUTATION: std::cell::Cell<D2fCaptureProjectionMutation> =
        const { std::cell::Cell::new(D2fCaptureProjectionMutation::Exact) };
    static D2F_CAPTURE_PROJECTION_MUTATION_APPLICATIONS: std::cell::Cell<usize> =
        const { std::cell::Cell::new(0) };
    static D2F_CAPTURE_PROJECTION_POPULATIONS: std::cell::RefCell<Vec<(usize, usize)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Run one compile with a post-projection capture defect. The observed pair is
/// `(claim inputs, real entry-ABI projections)` before the mutation, so the
/// control distinguishes Exact's two-member population from ReHomed's empty
/// comparator independently of whether an alteration can apply.
#[cfg(test)]
pub(in crate::cranelift_backend) fn with_d2f_capture_projection_mutation<R>(
    mutation: D2fCaptureProjectionMutation,
    run: impl FnOnce() -> R,
) -> (R, usize, Vec<(usize, usize)>) {
    struct Restore(D2fCaptureProjectionMutation);

    impl Drop for Restore {
        fn drop(&mut self) {
            D2F_CAPTURE_PROJECTION_MUTATION.with(|cell| cell.set(self.0));
        }
    }

    let previous = D2F_CAPTURE_PROJECTION_MUTATION.with(|cell| cell.replace(mutation));
    D2F_CAPTURE_PROJECTION_MUTATION_APPLICATIONS.with(|cell| cell.set(0));
    D2F_CAPTURE_PROJECTION_POPULATIONS.with(|cell| cell.borrow_mut().clear());
    let _restore = Restore(previous);
    let result = run();
    let applications =
        D2F_CAPTURE_PROJECTION_MUTATION_APPLICATIONS.with(std::cell::Cell::get);
    let populations =
        D2F_CAPTURE_PROJECTION_POPULATIONS.with(|cell| cell.borrow().clone());
    (result, applications, populations)
}

/// The production capture-integrity detector, separate from the test-only
/// suffix corruption so mutation proof can retain the altered population while
/// relaxing only this relation.
fn fusion_capture_projection_is_exact(
    expected: &[ContinuationSourceSlotAuthority],
    projected: &[(ContinuationSourceSlotAuthority, LoweringOperand)],
) -> bool {
    expected
        .iter()
        .eq(projected.iter().map(|(authority, _)| authority))
}

#[cfg(test)]
thread_local! {
    static D2F_TARGET_AUTHORITY_VALIDATIONS: std::cell::Cell<usize> =
        const { std::cell::Cell::new(0) };
}

/// Observe whether one real compile reaches the fused target-authority
/// validator. The count is reachability only: the current sole writer derives
/// every compared field from the same claim, so no wrong-target relation is
/// manufactured for this control.
#[cfg(test)]
pub(in crate::cranelift_backend) fn observe_d2f_target_authority_validation<R>(
    run: impl FnOnce() -> R,
) -> (R, usize) {
    D2F_TARGET_AUTHORITY_VALIDATIONS.with(|cell| cell.set(0));
    let result = run();
    let validations = D2F_TARGET_AUTHORITY_VALIDATIONS.with(std::cell::Cell::get);
    (result, validations)
}

fn fusion_target_carries_claim_authority(
    target: &super::units::DeclaredUnitCall,
    claim: &FusionRegionClaim,
    seat: StaticOriginId,
) -> bool {
    #[cfg(test)]
    D2F_TARGET_AUTHORITY_VALIDATIONS.with(|cell| {
        cell.set(cell.get().saturating_add(1));
    });
    target.origin == claim.redirect().callee_origin() && target.call_site_origin == seat
}

/// **`RT-PRODUCER-MATCH-PORT` `D2` — a HANDOFF counter, and named so.**
///
/// Incremented once the composed ordinary frame has been checked for the three
/// pieces of state the carried elimination cannot express, immediately before
/// `lower_carried_match`. **That call can still refuse**, so `(Err(_), count ==
/// 1)` is reachable with no elimination emitted.
///
/// ⇒ The count alone proves the arm **took the port** rather than refusing ahead
/// of it. Evidence for a *completed* carried elimination is the pair **successful
/// outcome AND count 1**; a count of **0** proves a refusal strictly before the
/// handoff. Every row below reads it as that pair, never alone.
#[cfg(test)]
thread_local! {
    static PRODUCER_MATCH_UNIT_PORTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(in crate::cranelift_backend) fn reset_producer_match_unit_ports() {
    PRODUCER_MATCH_UNIT_PORTS.with(|cell| cell.set(0));
}

#[cfg(test)]
pub(in crate::cranelift_backend) fn producer_match_unit_ports() -> usize {
    PRODUCER_MATCH_UNIT_PORTS.with(std::cell::Cell::get)
}


/// **`RT-RECURSOR-TRANSPORT` `D2` — the backedge-propagation counter and its
/// suppression mutation.** Test-only.
///
/// The counter is not bookkeeping: the repair's claim is that the protocol
/// marker is propagated *exactly once*, at the suffix-consumption boundary. A
/// guard that never fired would leave the old refusal, and a guard that fired
/// on an ordinary value would return early from a consumer that still owes its
/// eliminator. Counting separates those from "it works".
#[cfg(test)]
thread_local! {
    static RT_D2_BACKEDGE_PROPAGATIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(in crate::cranelift_backend) fn record_rt_d2_backedge_propagation() {
    RT_D2_BACKEDGE_PROPAGATIONS.with(|count| count.set(count.get() + 1));
}

#[cfg(test)]
pub(in crate::cranelift_backend) fn rt_d2_backedge_propagations() -> usize {
    RT_D2_BACKEDGE_PROPAGATIONS.with(std::cell::Cell::get)
}

#[cfg(test)]
pub(in crate::cranelift_backend) fn reset_rt_d2_backedge_propagations() {
    RT_D2_BACKEDGE_PROPAGATIONS.with(|count| count.set(0));
}

/// `RT-CARRIED-CONTINUATION-RESUME` `D2` counters, on the same discipline as
/// the two blocks above.
///
/// `RT-SOURCE-MACHINE-TYPES-SPLIT` `D1` split the `LRC_D2A`/`LRC_D2B`
/// counters this comment originally introduced out of this block and into
/// `source.rs`, alongside their own domain's mutation-control family; the
/// `CCR_D2_*` counters below are a different, retained domain and stayed.
#[cfg(test)]
thread_local! {
    /// The DENOMINATOR: `Carried` x `Active` arrivals, counted **before** the
    /// suppression and before the composed-eliminator guard, so a zero route
    /// count reads as "the route declined" rather than "the arm was never
    /// reached".
    static CCR_D2_ACTIVE_ARRIVALS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// Arrivals actually routed to `resume_active_continuation`.
    static CCR_D2_ACTIVE_ROUTES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// `D3`'s mutation: restore the old joint refusal for `Active`, which must
    /// recreate the exact attributed refusal on both measured rows.
    static CCR_D2_SUPPRESS_ACTIVE_ROUTE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}


// ⛔ THE TWO WRONG-ROOT MUTATIONS ARE NOT CONSTRUCTIBLE AT THIS ARM, and this
// is recorded rather than approximated.
//
// The ruling asked additionally for a whole-root-function substitution and a
// no-join sibling root. Both need a `StaticOriginId` that is not the body's,
// and **no such origin is in scope here**: `required_join_origins` is keyed on
// a `PredeclaredFunctionId` rather than an origin, and the only other origin
// this arm can reach -- the enclosing selected scope -- is a
// `RecursorProducerOriginId`, a different type entirely.
//
// Manufacturing one by reaching outside the arm would be widening, and naming a
// different origin "the root function" would be a control that passes for a
// reason unrelated to the shape it claims. The suppression mutation below is
// the one this seam can honestly carry.



#[cfg(test)]
pub(in crate::cranelift_backend) fn ccr_d2_active_arrivals() -> usize {
    CCR_D2_ACTIVE_ARRIVALS.with(std::cell::Cell::get)
}

#[cfg(test)]
pub(in crate::cranelift_backend) fn ccr_d2_active_routes() -> usize {
    CCR_D2_ACTIVE_ROUTES.with(std::cell::Cell::get)
}

#[cfg(test)]
pub(in crate::cranelift_backend) fn reset_ccr_d2_counts() {
    CCR_D2_ACTIVE_ARRIVALS.with(|count| count.set(0));
    CCR_D2_ACTIVE_ROUTES.with(|count| count.set(0));
}



// **`RT-LEXICAL-RECURSOR-CONSUMERS` `D2f` — did a PRODUCTION compile build a
// fusion identity plane, and what did it resolve?**
//
// Records one entry per compile that reaches the builder. The count matters as
// much as the size: an empty vector means production never reached the builder
// at all, which is the state this increment ends and is indistinguishable from
// "reached and resolved nothing" if only sizes are kept.
#[cfg(test)]
thread_local! {
    static D2F_PRODUCTION_FUSION_PLANES: std::cell::RefCell<Vec<usize>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
fn d2f_note_production_fusion_plane(len: usize) {
    D2F_PRODUCTION_FUSION_PLANES.with(|cell| cell.borrow_mut().push(len));
}

/// Drains every production fusion plane built on this thread since the last
/// take.
#[cfg(test)]
pub(in crate::cranelift_backend) fn d2f_production_fusion_planes_take() -> Vec<usize> {
    D2F_PRODUCTION_FUSION_PLANES.with(|cell| std::mem::take(&mut *cell.borrow_mut()))
}

/// `D2f` Deliverable 0 — one production builder arrival, and WHAT it resolved.
///
/// The `D2f` wiring partial records only a size, which answers "did production
/// reach the builder" and nothing else. The applied-root gate distinguishes
/// **phases** its rows reach, so it needs more than a size:
///
/// - **whether an oriented plan was present at all** — the old seed witness's
///   row is defined by that absence;
/// - **the resolved key and descriptor themselves**, because "exactly one
///   key/ID/descriptor" and "the production path resolved the same key the
///   planner controls derive" are claims a count cannot carry;
/// - **the generated-definition population**, so a resolved plane at definition
///   zero is distinguishable from emission having happened.
///
/// **No row count is stated here, deliberately.** An earlier revision said
/// "the gate's three rows", and the gate then grew a `ReHomed` positive and the
/// `AC-6a` phase split while this sentence stayed put — a false premise sitting
/// above the very type the live gate consumes. **What this observation owes its
/// consumer is a list of facts, not a census of who reads them**, and the count
/// was never load-bearing.
///
/// **Additive. The existing `planes` observation is deliberately left
/// alone.** It carries the landed arrival control's whole claim, and this
/// observation answers different questions beside it rather than replacing it.
///
/// **There is no resolved-count field**, on purpose: it would be `keys.len()`
/// read a second time, and an assertion comparing the two would restate one
/// read rather than check anything.
///
/// **Measured constancy boundary.**
/// `d2f_0_the_applied_root_production_path_gate` pins the five input
/// populations at `(4, 2, 0, 2, 1)` for the perturbed `ExactSuffix` and
/// `CallIdentity` causes, while
/// `r3_4b_input_observation_is_artifact_identical_when_disabled` pins the same
/// tuple for unperturbed `Exact`. The latter resolves one key and descriptor;
/// the former two resolve none. The `walked` input-population count is
/// structurally constant across downstream declines for every witness, not
/// merely empirically constant across those three causes: it is the admitted
/// discovery ledger's length, counted before the per-candidate loop in which
/// all thirteen eliminations occur. It therefore cannot establish whether a
/// decline occurred or attribute one.
///
/// This constancy is specific to `walked`, not to `REACH`.
/// `RT-4B-UNIQUENESS-GATE-REACH` observes exit 12 of 13, after eleven prior
/// eliminations, so that later count remains sensitive to upstream declines.
///
/// This feature-scoped observation record and its accessor are diagnostic
/// machinery for the governed C2 control. They are not a supported production
/// API.
#[cfg(any(test, feature = "r3-4b-observation"))]
#[doc(hidden)]
#[derive(Clone, Debug)]
pub struct D2fGateArrival {
    /// Whether the production compile carried an oriented plan into the builder.
    pub oriented_present: bool,
    /// The keys this compile interned. Empty is lawful: an unmarked witness
    /// resolves nothing.
    pub(in crate::cranelift_backend) keys: Vec<StaticContinuationFusionKey>,
    /// The descriptors minted alongside them, each carrying its own id.
    pub(in crate::cranelift_backend) descriptors: Vec<StaticContinuationFusionDescriptor>,
    /// The generated-definition population, read from the ABI plane and not
    /// from the fusion plane above it. **Zero until the emitter exists**; the
    /// gate pins that zero beside a resolved plane so the later `0 -> 1` is a
    /// statement about emission.
    pub fusion_definitions: usize,
    /// The admitted-continuation-discovery ledger entries the production
    /// enumerator actually walked.
    pub walked_admitted_continuation_discoveries: usize,
    /// The oriented plan's frame-template population.
    pub oriented_frames: usize,
    /// The oriented plan's checked recursive-call-template population.
    pub oriented_recursive_calls: usize,
    /// The oriented plan's computational-IH-slot-template population.
    pub oriented_computational_ih_slots: usize,
    /// The oriented plan's computational-IH-call-template population.
    pub oriented_computational_ih_calls: usize,
}

#[cfg(any(test, feature = "r3-4b-observation"))]
impl D2fGateArrival {
    /// Number of fusion keys the existing observation recorded.
    pub fn resolved_key_count(&self) -> usize {
        self.keys.len()
    }

    /// Number of fusion descriptors the existing observation recorded.
    pub fn resolved_descriptor_count(&self) -> usize {
        self.descriptors.len()
    }
}

#[cfg(any(test, feature = "r3-4b-observation"))]
thread_local! {
    static D2F_GATE_ARRIVALS: std::cell::RefCell<Vec<D2fGateArrival>> =
        const { std::cell::RefCell::new(Vec::new()) };
    static D2F_GATE_OBSERVATION_ENABLED: std::cell::Cell<bool> =
        const { std::cell::Cell::new(cfg!(test)) };
}

#[cfg(any(test, feature = "r3-4b-observation"))]
#[inline(never)]
fn d2f_gate_note_arrival(
    fusion: &StaticContinuationFusionPlan,
    transition: &StaticTransitionPlan<'_>,
    oriented: Option<&crate::OrientedSubcontinuationPlanV1>,
) {
    if !D2F_GATE_OBSERVATION_ENABLED.get() {
        return;
    }
    D2F_GATE_ARRIVALS.with(|cell| {
        cell.borrow_mut().push(D2fGateArrival {
            oriented_present: oriented.is_some(),
            keys: fusion.observed_keys().to_vec(),
            descriptors: fusion.observed_descriptors().to_vec(),
            fusion_definitions: transition.observed_fusion_definition_count(),
            walked_admitted_continuation_discoveries: fusion
                .observed_walked_admitted_continuation_discoveries(),
            oriented_frames: oriented.map_or(0, |plan| plan.frames.len()),
            oriented_recursive_calls: oriented.map_or(0, |plan| plan.recursive_calls.len()),
            oriented_computational_ih_slots: oriented
                .map_or(0, |plan| plan.computational_ih_slots.len()),
            oriented_computational_ih_calls: oriented
                .map_or(0, |plan| plan.computational_ih_calls.len()),
        });
    });
}

#[cfg(test)]
fn set_d2f_gate_observation_enabled(enabled: bool) {
    D2F_GATE_OBSERVATION_ENABLED.set(enabled);
}

/// Drains every production fusion-builder arrival on this thread since the last
/// take. **An empty vector means the builder was never reached** — which is a
/// different fact from reaching it and resolving nothing, and the gate's
/// validator-refusal row is exactly the former.
#[cfg(any(test, feature = "r3-4b-observation"))]
pub(in crate::cranelift_backend) fn d2f_gate_arrivals_take() -> Vec<D2fGateArrival> {
    D2F_GATE_ARRIVALS.with(|cell| std::mem::take(&mut *cell.borrow_mut()))
}

/// Feature-scoped handle for the existing D2f observation.
///
/// This is doc-hidden diagnostic machinery for governed compiler controls, not
/// a supported production API. Dropping it restores the preceding thread-local
/// state; [`Self::finish`] additionally returns the arrivals recorded in this
/// scope.
#[cfg(feature = "r3-4b-observation")]
#[doc(hidden)]
pub struct D2fGateObservationScope {
    previous_enabled: bool,
    previous_arrivals: Option<Box<Vec<D2fGateArrival>>>,
}

#[cfg(feature = "r3-4b-observation")]
impl D2fGateObservationScope {
    fn restore(&mut self) {
        let Some(previous_arrivals) = self.previous_arrivals.take() else {
            return;
        };
        D2F_GATE_OBSERVATION_ENABLED.set(self.previous_enabled);
        D2F_GATE_ARRIVALS.with(|cell| {
            *cell.borrow_mut() = *previous_arrivals;
        });
    }

    /// Close this scope and return its recorded arrivals.
    pub fn finish(mut self) -> Vec<D2fGateArrival> {
        let arrivals = d2f_gate_arrivals_take();
        self.restore();
        arrivals
    }
}

#[cfg(feature = "r3-4b-observation")]
impl Drop for D2fGateObservationScope {
    fn drop(&mut self) {
        self.restore();
    }
}

/// Install the existing D2f observation on this thread.
///
/// Feature-scoped and doc-hidden: this is an unsupported diagnostic accessor,
/// not production API. With no scope installed the feature-on recorder remains
/// inert.
#[cfg(feature = "r3-4b-observation")]
#[doc(hidden)]
pub fn d2f_gate_observation_scope() -> D2fGateObservationScope {
    let previous_arrivals = d2f_gate_arrivals_take();
    let previous_enabled = D2F_GATE_OBSERVATION_ENABLED.replace(true);
    D2fGateObservationScope {
        previous_enabled,
        previous_arrivals: Some(Box::new(previous_arrivals)),
    }
}



#[cfg(test)]
pub(in crate::cranelift_backend) fn set_ccr_d2_suppress_active_route(suppress: bool) {
    CCR_D2_SUPPRESS_ACTIVE_ROUTE.with(|cell| cell.set(suppress));
}

#[cfg(test)]
fn ccr_d2_suppress_active_route() -> bool {
    CCR_D2_SUPPRESS_ACTIVE_ROUTE.with(std::cell::Cell::get)
}

// `RT-MATCH-RECURSOR-CONSUMERS` `AC-1`, frame section 4a.
//
// The cross-crate census recorder. **OBSERVATION ONLY.**
//
// **The split this rests on is a property of the code, not a convention.**
// The planner predicate that supplies each row is ordinary production code
// that walks the exact `RuntimeExpr` and declarations. Only the recorder below
// is gated; the observation extends while production behavior does not.
//
// **The recorder may not remove a residual, set an exclusion, choose an
// authority, alter a planner/ABI value, or affect any result.** Every function
// here takes `&` inputs and returns either nothing or an index into its own
// row buffer. With no recorder installed each one is a thread-local read and a
// return, which is what "feature-on with no recorder installed is inert"
// means.
//
// **Rows accumulate in a `Vec`, never a set or a map.** A census key that
// collides **deduplicates**, so the population would read smaller *and
// cleaner* than it is — the failure mode that looks like success. Appending
// makes that unrepresentable rather than merely avoided.
//
// **The recorder is thread-local, so a scope observes compilations on its
// own thread.** A harness that compiles on a spawned thread must install the
// scope there. Stated because a silently empty census and a genuinely empty
// population are the two readings this must never conflate.
#[cfg(any(test, feature = "px8-ds-test-support"))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MatchRecursorCensusRow {
    /// Test-binary / process identity.
    pub run: u32,
    /// Test / thread identity. `<unnamed>` when the thread carries no name.
    pub thread: String,
    /// Per-run compilation ordinal. The three fields together are the row key;
    /// a test name alone is not an identity.
    pub ordinal: u64,
    /// The **complete** residual set for this entry, recorded for every entry
    /// and not only for firing rows. A census of firings is a numerator, not a
    /// population.
    pub residuals: Vec<String>,
    /// Whether `validate_oriented_subcontinuation_transport` admitted this
    /// compilation. `false` means it returned before the selector.
    pub validator_admitted: bool,
    /// Whether this entry reached the selector. Preserves the equation
    /// `entry = selector-arrival ⊎ pre-selector-return`: every entry is a row,
    /// and this flag partitions them.
    pub reached_selector: bool,
    /// The **unmodified production** authority, when the entry reached the
    /// selector. Recorded, never chosen.
    pub authority: Option<String>,
}

#[cfg(any(test, feature = "px8-ds-test-support"))]
thread_local! {
    static MRC_CENSUS: std::cell::RefCell<Option<Vec<MatchRecursorCensusRow>>> =
        const { std::cell::RefCell::new(None) };
}

// `RT-BRANCHED-SCRUTINEE-UNIT-BODY-PORT` records resolver entry in
// `recursive_position_unit_body`, plain-Match branch entry in
// `resolve_recursive_unit_body`, successful plain-Match arm-body lookups, and
// direct non-`Construct` route-1 returns.
// The later BoundaryCarrier refusal has other producers, so it cannot identify
// this route on its own.
#[cfg(any(test, feature = "px8-ds-test-support"))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchedScrutineeUnitBodyRoute1 {
    pub route1: bool,
    pub match_branch_entered: bool,
    pub match_arms_walked: usize,
    pub plain_match: bool,
    pub match_scrutinee_is_var: bool,
    pub match_cases: usize,
    pub construct_bodies: bool,
}

#[cfg(any(test, feature = "px8-ds-test-support"))]
thread_local! {
    static BRANCHED_SCRUTINEE_UNIT_BODY_ROUTE1:
        std::cell::RefCell<Option<Vec<BranchedScrutineeUnitBodyRoute1>>> =
            const { std::cell::RefCell::new(None) };
    static BRANCHED_SCRUTINEE_UNIT_BODY_SKIP_MATCH_BRANCH_ENTRY: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
}

/// Run `body` while recording resolver entry, plain-Match branch entry, successful
/// plain-Match arm-body lookups, and direct route-1 returns from
/// `recursive_position_unit_body` on this thread.
///
/// Hidden and default-off: this observer is inert unless a test scope installs
/// its counter, and it does not affect the `None` returned by production.
#[cfg(any(test, feature = "px8-ds-test-support"))]
#[doc(hidden)]
pub fn with_branched_scrutinee_unit_body_route1<R>(
    body: impl FnOnce() -> R,
) -> (R, Vec<BranchedScrutineeUnitBodyRoute1>) {
    struct Restore(Option<Vec<BranchedScrutineeUnitBodyRoute1>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            BRANCHED_SCRUTINEE_UNIT_BODY_ROUTE1.with(|cell| {
                *cell.borrow_mut() = self.0.take();
            });
        }
    }

    let previous = BRANCHED_SCRUTINEE_UNIT_BODY_ROUTE1
        .with(|cell| cell.borrow_mut().replace(Vec::new()));
    let restore = Restore(previous);
    let value = body();
    let count = BRANCHED_SCRUTINEE_UNIT_BODY_ROUTE1
        .with(|cell| cell.borrow_mut().take())
        .unwrap_or_default();
    drop(restore);
    (value, count)
}

#[cfg(any(test, feature = "px8-ds-test-support"))]
#[doc(hidden)]
pub fn with_branched_scrutinee_unit_body_match_branch_entry_suppressed<R>(
    body: impl FnOnce() -> R,
) -> R {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            BRANCHED_SCRUTINEE_UNIT_BODY_SKIP_MATCH_BRANCH_ENTRY.with(|cell| cell.set(self.0));
        }
    }
    let restore = Restore(BRANCHED_SCRUTINEE_UNIT_BODY_SKIP_MATCH_BRANCH_ENTRY
        .with(|cell| cell.replace(true)));
    let result = body();
    drop(restore);
    result
}

#[cfg(any(test, feature = "px8-ds-test-support"))]
fn record_branched_scrutinee_unit_body_route1(
    origin: StaticOriginId,
    scrutinee: &RuntimeExpr,
) {
    record_settlement_footprint(SettlementFootprintEvent::Route1 {
        origin: origin.observation_ordinal(),
        route1: true,
    });
    BRANCHED_SCRUTINEE_UNIT_BODY_ROUTE1.with(|cell| {
        if let Some(rows) = cell.borrow_mut().as_mut() {
            let (plain_match, match_scrutinee_is_var, match_cases, construct_bodies) = match scrutinee {
                RuntimeExpr::Match { scrutinee, cases, .. } => (
                    true,
                    matches!(scrutinee.as_ref(), RuntimeExpr::Var(_)),
                    cases.len(),
                    cases
                        .iter()
                        .all(|case| matches!(case.body, RuntimeExpr::Construct { .. })),
                ),
                _ => (false, false, 0, false),
            };
            let row = rows.last_mut().expect("route-1 entry row");
            let match_branch_entered = row.match_branch_entered;
            let match_arms_walked = row.match_arms_walked;
            *row = BranchedScrutineeUnitBodyRoute1 {
                route1: true,
                match_branch_entered,
                match_arms_walked,
                plain_match,
                match_scrutinee_is_var,
                match_cases,
                construct_bodies,
            };
        }
    });
}

#[cfg(any(test, feature = "px8-ds-test-support"))]
fn record_branched_scrutinee_unit_body_entry() {
    BRANCHED_SCRUTINEE_UNIT_BODY_ROUTE1.with(|cell| {
        if let Some(rows) = cell.borrow_mut().as_mut() {
            rows.push(BranchedScrutineeUnitBodyRoute1 {
                route1: false,
                match_branch_entered: false,
                match_arms_walked: 0,
                plain_match: false,
                match_scrutinee_is_var: false,
                match_cases: 0,
                construct_bodies: false,
            });
        }
    });
}

#[cfg(any(test, feature = "px8-ds-test-support"))]
fn record_branched_scrutinee_unit_body_match_branch_entered() {
    BRANCHED_SCRUTINEE_UNIT_BODY_ROUTE1.with(|cell| {
        if let Some(row) = cell.borrow_mut().as_mut().and_then(|rows| rows.last_mut()) {
            row.match_branch_entered = true;
        }
    });
}

#[cfg(any(test, feature = "px8-ds-test-support"))]
fn record_branched_scrutinee_unit_body_match_arm_walked() {
    BRANCHED_SCRUTINEE_UNIT_BODY_ROUTE1.with(|cell| {
        if let Some(row) = cell.borrow_mut().as_mut().and_then(|rows| rows.last_mut()) {
            row.match_arms_walked += 1;
        }
    });
}

fn recursive_position_construct_argument(
    args: &[RuntimeExpr],
    position: usize,
    missing_is_noncarrying_match_arm: bool,
) -> Result<Option<&RuntimeExpr>, CraneliftBackendError> {
    match args.get(position) {
        Some(argument) => Ok(Some(argument)),
        None if missing_is_noncarrying_match_arm => Ok(None),
        None => Err(backend_module(LoweringCause::PlannerInvariant,
            "recursive position is outside its source constructor".to_string(),
        )),
    }
}

#[cfg(test)]
mod branched_scrutinee_unit_body_observer_tests {
    use super::*;

    #[test]
    fn plain_match_branch_entry_is_retained_when_the_same_resolution_reaches_route1() {
        let (_, rows) = with_branched_scrutinee_unit_body_route1(|| {
            record_branched_scrutinee_unit_body_entry();
            record_branched_scrutinee_unit_body_match_branch_entered();
            record_branched_scrutinee_unit_body_route1(
                StaticOriginId::for_validation_observation(0), &RuntimeExpr::Var(0));
        });
        assert_eq!(rows.len(), 1);
        assert!(rows[0].match_branch_entered && rows[0].route1, "{rows:?}");
    }

    #[test]
    fn direct_construct_missing_recursive_position_still_refuses() {
        let error = recursive_position_construct_argument(&[], 0, false)
            .expect_err("a direct Construct without the position must refuse");
        assert!(
            format!("{error:?}").contains("recursive position is outside its source constructor"),
            "direct Construct refusal identity changed: {error:?}"
        );
    }

    #[test]
    fn noncarrying_match_arm_missing_recursive_position_returns_none() {
        assert!(
            recursive_position_construct_argument(&[], 0, true)
                .expect("a non-carrying Match arm is supported")
                .is_none()
        );
    }
}

pub(in crate::cranelift_backend) fn agreeing_recursive_body_unit<Unit>(
    declared_units: impl IntoIterator<Item = Unit>,
) -> Result<Option<Unit>, CraneliftBackendError>
where
    Unit: Copy + Eq + std::fmt::Debug,
{
    let mut declared_units = declared_units.into_iter();
    let Some(expected) = declared_units.next() else {
        return Ok(None);
    };
    for unit in declared_units {
        if expected != unit {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ComputationalMatch",
                format!(
                    "plain Match branches declare different recursive body units: \
                     {expected:?} versus {unit:?}"
                ),
            ));
        }
    }
    Ok(Some(expected))
}

#[cfg(test)]
mod branched_scrutinee_unit_body_port_tests {
    use super::agreeing_recursive_body_unit;
    use crate::cranelift_backend::surface::{CraneliftBackendError, UnsupportedLowering};

    #[test]
    fn plain_match_declared_body_units_refuse_disagreement_and_the_mutation_discriminates() {
        let matching = agreeing_recursive_body_unit([41_u8, 41]);
        assert_eq!(matching.expect("matching arms must agree"), Some(41));

        let disagreement = agreeing_recursive_body_unit([41_u8, 42])
            .expect_err("mutating one reachable arm unit must refuse");
        match disagreement {
            CraneliftBackendError::Unsupported(UnsupportedLowering { construct, reason, .. }) => {
                assert_eq!(construct, "ComputationalMatch");
                assert_eq!(
                    reason,
                    "plain Match branches declare different recursive body units: 41 versus 42"
                );
            }
            other => panic!("expected the plain-Match disagreement refusal, got {other:?}"),
        }
    }
}

/// Run `body` with the census recorder installed on this thread, and return its
/// value together with the rows recorded.
///
/// Hidden and default-off: with no scope active the recorder is `None` and
/// every hook below returns immediately. Prior state is restored on unwind.
#[cfg(any(test, feature = "px8-ds-test-support"))]
#[doc(hidden)]
pub fn with_match_recursor_census<R>(body: impl FnOnce() -> R) -> (R, Vec<MatchRecursorCensusRow>) {
    struct Restore(Option<Vec<MatchRecursorCensusRow>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            MRC_CENSUS.with(|cell| *cell.borrow_mut() = self.0.take());
        }
    }

    let previous = MRC_CENSUS.with(|cell| cell.borrow_mut().replace(Vec::new()));
    let restore = Restore(previous);
    let value = body();
    let rows = MRC_CENSUS
        .with(|cell| cell.borrow_mut().take())
        .unwrap_or_default();
    drop(restore);
    (value, rows)
}

/// Record one entry row, before the transport validator runs. Returns the row
/// index, or `None` when no recorder is installed.
#[cfg(any(test, feature = "px8-ds-test-support"))]
fn mrc_census_begin(
    _expr: &RuntimeExpr,
    _declarations: &BTreeMap<&str, &RuntimeDeclaration>,
) -> Option<usize> {
    // The installed check and the push take separate short borrows, with the
    // production walk between them holding none -- so the recorder cannot
    // deadlock on a re-entrant borrow however that walk grows.
    if !MRC_CENSUS.with(|cell| cell.borrow().is_some()) {
        return None;
    }
    let residuals = Vec::new();
    MRC_CENSUS.with(|cell| {
        let mut slot = cell.borrow_mut();
        let rows = slot.as_mut()?;
        let ordinal = rows.len() as u64;
        rows.push(MatchRecursorCensusRow {
            run: std::process::id(),
            thread: std::thread::current()
                .name()
                .unwrap_or("<unnamed>")
                .to_string(),
            ordinal,
            residuals,
            validator_admitted: false,
            reached_selector: false,
            authority: None,
        });
        Some(rows.len() - 1)
    })
}

#[cfg(any(test, feature = "px8-ds-test-support"))]
fn mrc_census_validator(index: Option<usize>, admitted: bool) {
    let Some(index) = index else { return };
    MRC_CENSUS.with(|cell| {
        if let Some(row) = cell
            .borrow_mut()
            .as_mut()
            .and_then(|rows| rows.get_mut(index))
        {
            row.validator_admitted = admitted;
        }
    });
}

#[cfg(any(test, feature = "px8-ds-test-support"))]
fn mrc_census_selector(index: Option<usize>) {
    let Some(index) = index else { return };
    MRC_CENSUS.with(|cell| {
        if let Some(row) = cell
            .borrow_mut()
            .as_mut()
            .and_then(|rows| rows.get_mut(index))
        {
            row.reached_selector = true;
            row.authority = Some("FunctionizedUnits".to_string());
        }
    });
}

/// The child-process transport for the census above (frame section 4a.1).
///
/// This wraps the child's native-build compilation attempt and, when the parent
/// has opened a session, writes exactly one envelope after the attempt and
/// before the CLI converts its result to an exit. It installs the SAME scope and
/// the same rows as the in-process path; there is no second enumerator, schema,
/// or sampling rule here.
///
/// # Why this item is not feature-gated
///
/// The gate is on this crate's feature, and the call site is in `ken-cli`'s
/// binary. `ken-cli` declares no feature of its own: it receives
/// `px8-ds-test-support` only through its `[dev-dependencies]` edge onto this
/// crate, which enables the feature on *this* crate's unit without ever defining
/// a `cfg` that `ken-cli`'s own sources could test. A gated item would therefore
/// not exist for the binary in the default build, and the call could not be
/// written at all.
///
/// So the item is always present and the entire behaviour is gated. With the
/// feature off this is a direct call to `body` and nothing below is compiled in.
#[doc(hidden)]
pub fn with_child_match_recursor_census<R>(body: impl FnOnce() -> R) -> R {
    #[cfg(not(feature = "px8-ds-test-support"))]
    return body();

    #[cfg(feature = "px8-ds-test-support")]
    {
        let Some(session) = ChildCensusSession::from_environment() else {
            // Feature on, no session: inert. No scope is installed and no
            // artifact is created, so this child is indistinguishable from one
            // that was never observed.
            return body();
        };
        let (value, rows) = with_match_recursor_census(body);
        session.write_envelope(&rows);
        value
    }
}

/// The observation session a parent test opened for one child.
///
/// These three values select only *which* observation session is recorded and
/// *where* its envelope is written. Nothing reachable from here can choose a
/// residual, an exclusion, an authority, a lane, a source, or any planner/ABI
/// value -- the rows come from the same production walk as the in-process path.
#[cfg(feature = "px8-ds-test-support")]
struct ChildCensusSession {
    session: String,
    parent: String,
    sink: std::path::PathBuf,
}

#[cfg(feature = "px8-ds-test-support")]
impl ChildCensusSession {
    const SESSION_VAR: &'static str = "KEN_MRC_CENSUS_SESSION";
    const PARENT_VAR: &'static str = "KEN_MRC_CENSUS_PARENT";
    const SINK_VAR: &'static str = "KEN_MRC_CENSUS_SINK";

    /// All three must be present and non-empty. A partial environment is
    /// treated as no session at all rather than as a half-open one, so the
    /// inert case has a single definition.
    fn from_environment() -> Option<Self> {
        let session = std::env::var(Self::SESSION_VAR).ok()?;
        let parent = std::env::var(Self::PARENT_VAR).ok()?;
        let sink = std::env::var(Self::SINK_VAR).ok()?;
        if session.is_empty() || parent.is_empty() || sink.is_empty() {
            return None;
        }
        Some(Self {
            session,
            parent,
            sink: std::path::PathBuf::from(sink),
        })
    }

    /// Write one versioned envelope with no-overwrite semantics.
    ///
    /// Every failure here is silent on purpose. Frame 4a.1 puts observation
    /// failure in the *parent* test: a missing, short, or wrong-session envelope
    /// must red the parent's control, and must not change this child's exit
    /// status, stdout, stderr, artifact, or diagnostic. So there is nothing to
    /// report here and nowhere to report it that would not violate that.
    ///
    /// `pid` is written as supplementary evidence only. The merged identity is
    /// `(session, parent, ordinal)`: PIDs are reused, and the child thread is
    /// commonly just `main`, so neither can carry an identity axis.
    ///
    /// The trailing `end` line is what makes a truncated write detectable as
    /// *incomplete* rather than as a legitimately smaller census.
    fn write_envelope(&self, rows: &[MatchRecursorCensusRow]) {
        use std::fmt::Write as _;
        use std::io::Write as _;

        let mut text = String::new();
        let _ = writeln!(text, "mrc-census-envelope\tv1");
        let _ = writeln!(text, "session\t{}", self.session);
        let _ = writeln!(text, "parent\t{}", self.parent);
        let _ = writeln!(text, "pid\t{}", std::process::id());
        let _ = writeln!(text, "rows\t{}", rows.len());
        for row in rows {
            let _ = writeln!(
                text,
                "row\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                row.ordinal,
                row.run,
                row.thread,
                row.validator_admitted,
                row.reached_selector,
                row.authority.as_deref().unwrap_or("-"),
                row.residuals.join(","),
            );
        }
        let _ = writeln!(text, "end\t{}", rows.len());

        let Ok(mut file) = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&self.sink)
        else {
            return;
        };
        let _ = file.write_all(text.as_bytes());
    }
}

/// The bounded re-entry depth for continuing a composed suffix behind a carried
/// ordinary elimination.
///
/// A measured bound, not a termination argument: the remaining suffix does not
/// shrink at every re-entry, so its length is not the measure. The deepest
/// measured member is the two-deep carried Nat predecessor row, which reaches
/// depth 7 with per-arm suffixes and 9 once ordinary-headed suffixes join once.
/// The bound exists to make termination a property of the code rather than of
/// an unexercised argument. If a real program reaches it, the refusal is the
/// signal to measure that shape and raise the bound deliberately.
const CARRIED_SUFFIX_REENTRY_LIMIT: usize = 16;

/// `RT-CARRIED-ORDINARY-COMPOSITION` `D2` counters, on the chain's standing
/// discipline: the denominator is taken BEFORE the guard so a mutation cannot
/// manufacture its own zero.
#[cfg(test)]
thread_local! {
    /// Arrivals at the arm carrying a nonempty suffix.
    static COC_D2_SUFFIX_ARRIVALS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// Suffixes actually continued after a successful elimination.
    static COC_D2_SUFFIX_CONTINUATIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(in crate::cranelift_backend) fn coc_d2_suffix_arrivals() -> usize {
    COC_D2_SUFFIX_ARRIVALS.with(std::cell::Cell::get)
}

#[cfg(test)]
pub(in crate::cranelift_backend) fn coc_d2_suffix_continuations() -> usize {
    COC_D2_SUFFIX_CONTINUATIONS.with(std::cell::Cell::get)
}

#[cfg(test)]
pub(in crate::cranelift_backend) fn reset_coc_d2_counts() {
    COC_D2_SUFFIX_ARRIVALS.with(|count| count.set(0));
    COC_D2_SUFFIX_CONTINUATIONS.with(|count| count.set(0));
}

/// `D3`'s mutation at the repaired root: restore the pre-`D2` refusal instead of
/// continuing the suffix.
///
/// The restored text is spelled here rather than referenced, because `D2`
/// DELETED it from production -- the only other occurrence is a comment. That is
/// exactly why `D3` cannot assert its absence: a string no code can produce is
/// absent for free. This arm makes it producible again, so the pairing of
/// "absent under the repair" with "present under the mutation" measures
/// something.
#[cfg(test)]
thread_local! {
    static COC_D2_SUPPRESS_CONTINUATION: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
}

#[cfg(test)]
pub(in crate::cranelift_backend) fn set_coc_d2_suppress_continuation(suppress: bool) {
    COC_D2_SUPPRESS_CONTINUATION.with(|cell| cell.set(suppress));
}

#[cfg(test)]
fn coc_d2_suppress_continuation() -> bool {
    COC_D2_SUPPRESS_CONTINUATION.with(std::cell::Cell::get)
}

/// **`RT-CARRIER-BYTESPAN-OBSERVE` `D2` — the reply byte span, MASKED at the
/// typed producer** (Architect `dec_12s3j2gj67c66`).
///
/// ⭐ **Why the masking lives HERE and not in the carrier.** Since `D2`,
/// [`Lowered::ResponseBytes`] means *a byte span that will be dereferenced and
/// copied*, so **every instance must independently be a valid span** — being
/// the arm a runtime discriminant does not select cannot legalize a pointer
/// nobody established. The carrier now materializes only the selected
/// `HostResult` child, but this typed producer still normalizes the template at
/// the point where `success`, the operation and the byte source are all already
/// in scope. No consumer relies on an inactive template being materialized.
///
/// ⛔ **Not a placeholder lane and not a new representation.** The unselected
/// arm is the canonical EMPTY span `{null, 0}` — an ordinary, lawful
/// `ResponseBytes` whose copy loop runs zero times. Nothing downstream learns a
/// new shape.
///
/// ⚠ **This deliberately does NOT rest on the dispatcher clearing
/// `reply.bytes`.** That is a true implementation fact today and it is not an
/// ABI-authority contract; building on it would silently promote an
/// implementation detail into one. The mask makes the span self-validating
/// regardless of what the reply buffer happens to hold.
///
/// **`D4b` / `AC-10` — the `select` pair moved INTO
/// [`SafeByteSpan::masked_at_producer`].** This function is no longer the place
/// the invariant is kept; it is a caller that cannot avoid it. Reading the two
/// reply fields is all that is left here, because the only route from a
/// `{span, success}` triple to a `ResponseBytes` now emits the mask itself.
pub(super) fn masked_reply_response_bytes(
    builder: &mut FunctionBuilder<'_>,
    pointer_type: cranelift_codegen::ir::Type,
    reply: cranelift_codegen::ir::StackSlot,
    data_offset: u32,
    len_offset: u32,
    success: cranelift_codegen::ir::Value,
) -> Lowered {
    let pointer = builder.ins().stack_load(
        pointer_type,
        reply,
        i32::try_from(data_offset).expect("reply bytes data offset is u32"),
    );
    let len = builder.ins().stack_load(
        types::I64,
        reply,
        i32::try_from(len_offset).expect("reply bytes len offset is u32"),
    );
    Lowered::ResponseBytes(SafeByteSpan::masked_at_producer(
        builder,
        pointer_type,
        pointer,
        len,
        success,
    ))
}

#[cfg(test)]
fn c2_unit_emission_epoch() -> Option<u64> {
    C2_UNIT_EMISSION_EPOCH.with(std::cell::Cell::get)
}

/// `RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role-c1` — arm a sentinel that entering
/// the inner lowering clears.
///
/// `compile_expr_into_module_with_root_projection` resets this epoch to
/// `Some(0)` on entry, and that reset is the **only** writer of a non-sentinel
/// value before any planning happens. So a sentinel that survives a call proves
/// the inner lowerer was never entered — which is what "refuses before
/// planning" has to mean to be checkable, rather than a claim about the label
/// on an error.
#[cfg(test)]
pub(crate) fn arm_lowering_entry_sentinel() {
    C2_UNIT_EMISSION_EPOCH.with(|epoch| epoch.set(Some(LOWERING_ENTRY_SENTINEL)));
}

/// Whether the inner lowering was entered since the sentinel was armed.
#[cfg(test)]
pub(crate) fn lowering_was_entered() -> bool {
    C2_UNIT_EMISSION_EPOCH.with(std::cell::Cell::get) != Some(LOWERING_ENTRY_SENTINEL)
}

#[cfg(test)]
const LOWERING_ENTRY_SENTINEL: u64 = u64::MAX;


type ConsumedSubcontinuationFrame = (u64, u64);

/// **`D8m`** — withhold the tuple the checked bridge transports, restoring the
/// pre-`D8m` shape at that one site.
#[cfg(test)]
thread_local! {
    static D8M_SUPPRESS_TRANSPORTED_TUPLE: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
}

#[cfg(test)]
pub(in crate::cranelift_backend) fn set_d8m_suppress_transported_tuple(armed: bool) {
    D8M_SUPPRESS_TRANSPORTED_TUPLE.with(|cell| cell.set(armed));
}

#[cfg(test)]
fn d8m_suppress_transported_tuple() -> bool {
    D8M_SUPPRESS_TRANSPORTED_TUPLE.with(std::cell::Cell::get)
}

/// **`D8m`** — give the bridge the WRAPPER's own occurrence instead of the
/// wrapped match's, which is child 0 of it.
///
/// The marker names the frame; the match IS the frame. Every origin-keyed
/// lookup downstream -- case bodies, the planner's continuation origin -- has to
/// land on the match, and substituting the wrapper is the one-node-off error a
/// single checked occurrence cannot see: with one occurrence any origin that
/// resolves at all resolves to the only candidate.
#[cfg(test)]
thread_local! {
    static D8M_WRAPPER_ORIGIN_SUBSTITUTION: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
}

#[cfg(test)]
pub(in crate::cranelift_backend) fn set_d8m_wrapper_origin_substitution(armed: bool) {
    D8M_WRAPPER_ORIGIN_SUBSTITUTION.with(|cell| cell.set(armed));
}

#[cfg(test)]
fn d8m_wrapper_origin_substitution() -> bool {
    D8M_WRAPPER_ORIGIN_SUBSTITUTION.with(std::cell::Cell::get)
}

/// **`D8m`** — consume the marker with a default the source match does not
/// carry.
///
/// The bridge consumes through the existing pair, and that pair holds the
/// marker to the shape the plan transported for it. Withholding the tuple proves
/// the identity is carried; this proves the identity is carried FOR THE MATCH
/// THE MARKER WRAPPED, rather than for whatever shape the bridge happens to hold
/// by the time it consumes.
#[cfg(test)]
thread_local! {
    static D8M_FOREIGN_CONSUMED_SHAPE: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
}

#[cfg(test)]
pub(in crate::cranelift_backend) fn set_d8m_foreign_consumed_shape(armed: bool) {
    D8M_FOREIGN_CONSUMED_SHAPE.with(|cell| cell.set(armed));
}

#[cfg(test)]
fn d8m_foreign_consumed_shape() -> bool {
    D8M_FOREIGN_CONSUMED_SHAPE.with(std::cell::Cell::get)
}




/// **`D8n`** — restore the old compile-wide lifetime and insert-time gate.
/// Both halves are required: the finished-Function validator deliberately no
/// longer reads the consumed set, so sharing it without restoring its old
/// refusal would leave the historical negative mutation inert.
#[cfg(test)]
thread_local! {
    static D8N_COMPILE_WIDE_LIFECYCLE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
pub(in crate::cranelift_backend) fn set_d8n_compile_wide_lifecycle(armed: bool) {
    D8N_COMPILE_WIDE_LIFECYCLE.with(|cell| cell.set(armed));
}

#[cfg(test)]
pub(super) fn d8n_compile_wide_lifecycle() -> bool {
    D8N_COMPILE_WIDE_LIFECYCLE.with(std::cell::Cell::get)
}

/// Transactions checked-frame consumption across mutually exclusive lowering
/// successors. A successor begins at the common predecessor baseline, while
/// the union remains authoritative after their join.
pub(super) struct CheckedFrameBranchScope {
    baseline: BTreeSet<ConsumedSubcontinuationFrame>,
    union: BTreeSet<ConsumedSubcontinuationFrame>,
}

/// **`RT-CONTSRC-PRODUCER-LOCAL` `D8o` — the ambient body-authority binding.**
///
/// ⭐⭐ **Both ambient facts are bound for the lifetime of ONE emitted body and
/// cleared afterwards, so a later `Function` cannot inherit residue.** Before
/// `D8o` only two of the three source-bearing body kinds wrote them: an
/// ordinary unit body and a generated-context body did, and a **specialization
/// body did not** -- so throughout it both fields held whatever the previously
/// defined body left behind.
///
/// ⛔ **Why that was quiet, which is the census's real finding.** Of the eight
/// production readers of `defining_emission_owner`, two fail closed and two
/// compare -- residue there becomes a refusal, and someone sees it. The other
/// **four DECLINE**: `composed_recursive_argument_binding` keeps the ordinary
/// route, and the three synthesized-aggregate sites return `None`/`Ok(())`. A
/// declining reader cannot tell "no body is being defined" from "a body is
/// being defined and left the wrong value here", so a stale owner simply
/// changes the answer. See `docs/notes/rt-contsrc-d8o-ambient-body-authority-
/// census.md`.
///
/// ⛔ **The owner is supplied, never inferred.** Not from the `FuncId`, not
/// from the raw body's origin, not from the prior ambient value: each body kind
/// passes the exact fact the planner issued for it. A specialization body's
/// owner is exactly `ContinuationEmissionOwner::Specialization(unit.id)`.
///
/// ⛔ On exit both fields are RESTORED to what the enclosing scope held, which
/// is `None` at the top level. Clearing unconditionally would be wrong for a
/// nested pass; restoring is correct for both and does not have to know which
/// it is in.
pub(super) struct AmbientBodyAuthority {
    enclosing_owner: Option<ContinuationEmissionOwner>,
    enclosing_unit: Option<DefiningUnit>,
    enclosing_instance: Option<EffectiveInstance>,
    enclosing_physical: Option<PhysicalOwner>,
    enclosing_body_raw_owner: Option<SourceBodyOwner>,
    physical_body: bool,
}

impl AmbientBodyAuthority {
    /// Bind one emitted body's authority, before any source lowering.
    ///
    /// CAPACITY step 7b (AC-B ruling): every scope, nested or physical, also
    /// installs the source body owner of the body being entered, supplied by
    /// the caller from the planner-issued root of that body. A nested scope
    /// that lowers another function's source inline otherwise leaves the
    /// enclosing body's owner in place for its readers.
    pub(super) fn bind(
        compiler: &mut Lowering<'_>,
        owner: ContinuationEmissionOwner,
        unit: DefiningUnit,
        body_raw_owner: SourceBodyOwner,
    ) -> Result<Self, CraneliftBackendError> {
        // CAPACITY step 7b: the emitted instance, computed before anything is
        // installed so a refusal leaves the enclosing scope untouched. Its only
        // construction: the planner's instance of `unit` under `owner`.
        let instance = compiler.static_transition_plan.effective_instance(owner, unit.function())?;
        let scope = Self {
            enclosing_owner: compiler.defining_emission_owner,
            enclosing_unit: compiler.defining_unit,
            enclosing_instance: compiler.body_instance,
            enclosing_physical: compiler.emitting_function_owner,
            enclosing_body_raw_owner: compiler.body_raw_owner,
            physical_body: false,
        };
        compiler.defining_emission_owner = Some(owner);
        compiler.defining_unit = Some(unit);
        compiler.body_instance = Some(instance);
        compiler.body_raw_owner = Some(body_raw_owner);
        // `D8o` — the observation, taken AFTER installation and read back out of
        // the LIVE fields, under the Function currently being defined.
        //
        // ⛔ Not the bind arguments. Recording those would say only that this
        // function was called with them; reading the fields says what any
        // reader in this body will actually see, which is the property the
        // census is about. The two differ exactly when the install is wrong.
        //
        // ⛔ The inherited pair is the load-bearing half -- with the release in
        // place it is `None` at every body, and a release that failed to restore
        // shows up here as the previous body's facts arriving as this one's
        // enclosing scope.
        #[cfg(test)]
        crate::cranelift_backend::lowering::record_d8o_body_authority(
            compiler.defining_function_id,
            compiler
                .defining_emission_owner
                .expect("just installed above"),
            compiler.defining_unit.expect("just installed above").function(),
            scope.enclosing_owner,
            scope.enclosing_unit.map(DefiningUnit::function),
        );
        Ok(scope)
    }

    /// A new Function body is the only boundary that installs physical
    /// placement. Nested ambient scopes change record authority, not its
    /// emitted Function. Only the four unit/context body-definition sites
    /// call this variant; the other bind sites preserve the physical owner.
    ///
    /// CAPACITY step 7, item 3: it also installs the body raw owner, the
    /// semantic-plane authority source-iterated raw-owner records compare
    /// against, computed once per body by the caller.
    pub(super) fn bind_body(
        compiler: &mut Lowering<'_>,
        owner: ContinuationEmissionOwner,
        unit: DefiningUnit,
        body_raw_owner: SourceBodyOwner,
    ) -> Result<Self, CraneliftBackendError> {
        let mut scope = Self::bind(compiler, owner, unit, body_raw_owner)?;
        scope.physical_body = true;
        // Step 7b: the sole `PhysicalOwner` construction site.
        compiler.emitting_function_owner = Some(PhysicalOwner::placed(owner));
        Ok(scope)
    }

    /// Release it, restoring the enclosing scope's facts.
    pub(super) fn release(self, compiler: &mut Lowering<'_>) {
        // ⛔ `D8o` — the pre-repair behaviour, restored under test: the body's
        // facts are LEFT in place instead of being rolled back, so the next
        // body inherits them. That is exactly the residue this binding removes.
        #[cfg(test)]
        if crate::cranelift_backend::lowering::d8o_inherit_residue() {
            return;
        }
        compiler.defining_emission_owner = self.enclosing_owner;
        compiler.defining_unit = self.enclosing_unit;
        compiler.body_instance = self.enclosing_instance;
        compiler.body_raw_owner = self.enclosing_body_raw_owner;
        if self.physical_body {
            compiler.emitting_function_owner = self.enclosing_physical;
        }
    }
}

/// A planner-declared inline entry into another source body's retained root
/// (a settled bracket K, an inline drive K) inside the same emitted Function
/// and record authority. Swaps only the source body owner; release restores it.
///
/// CAPACITY step 7b follow-up ruling: the K root stays in the same emitted
/// Function and under the same record authority, so neither the emission
/// owner nor the defining unit moves. Only the semantic body owner the
/// source-iterated raw-owner records compare against changes, and it is the
/// owner of the planner-named root being entered, never of a read occurrence.
pub(super) struct SourceBodyEntry {
    enclosing_body_raw_owner: Option<SourceBodyOwner>,
}

impl SourceBodyEntry {
    pub(super) fn enter(
        compiler: &mut Lowering<'_>,
        body_root: StaticOriginId,
    ) -> Result<Self, CraneliftBackendError> {
        let owner = compiler.static_transition_plan.source_body_owner(body_root)?;
        let scope = Self { enclosing_body_raw_owner: compiler.body_raw_owner };
        compiler.body_raw_owner = Some(owner);
        Ok(scope)
    }

    pub(super) fn release(self, compiler: &mut Lowering<'_>) {
        compiler.body_raw_owner = self.enclosing_body_raw_owner;
    }
}

/// A marked S's host effect borrows its base owner's records while code stays
/// in the same emitted Function. Release restores exactly the prior authority.
///
/// CAPACITY step 7b (Architect owner-role ruling): the binding also installs
/// the source body owner of the effect origin itself, the semantic owner the
/// effect's source-iterated seat records name. The innermost binding wins.
struct EffectAuthority {
    enclosing_owner: Option<ContinuationEmissionOwner>,
    enclosing_unit: Option<DefiningUnit>,
    enclosing_body_raw_owner: Option<SourceBodyOwner>,
}

impl EffectAuthority {
    fn bind(compiler: &mut Lowering<'_>, owner: ContinuationEmissionOwner,
            unit: DefiningUnit, effect_origin: StaticOriginId)
            -> Result<Self, CraneliftBackendError> {
        let source = compiler.static_transition_plan.source_body_owner(effect_origin)?;
        let scope = Self {
            enclosing_owner: compiler.defining_emission_owner,
            enclosing_unit: compiler.defining_unit,
            enclosing_body_raw_owner: compiler.body_raw_owner,
        };
        compiler.defining_emission_owner = Some(owner);
        compiler.defining_unit = Some(unit);
        compiler.body_raw_owner = Some(source);
        Ok(scope)
    }

    fn release(self, compiler: &mut Lowering<'_>) {
        compiler.defining_emission_owner = self.enclosing_owner;
        compiler.defining_unit = self.enclosing_unit;
        compiler.body_raw_owner = self.enclosing_body_raw_owner;
    }
}

/// **`RT-CONTSRC-PRODUCER-LOCAL` `D8n` — the per-`Function` checked-frame
/// transaction.**
///
/// ⭐⭐ **Consumption is a fact about ONE emitted function, not about a
/// compile.** `consumed_subcontinuation_frames` was a single compile-wide set,
/// so a source body lowered into two generated `Function`s -- an ordinary
/// declaration body and the specialization body derived from the same text --
/// consumed the same `(invocation_id, frame_id)` twice and refused. That is not
/// a double consumption: it is one consumption in each of two functions, which
/// is exactly what a split body means.
///
/// ⛔ **The identity key is untouched.** No emission-owner, `FuncId` or
/// `PredeclaredFunctionId` salt: salting the key would make one source frame
/// two identities and quietly permit a real double consumption inside a single
/// function. What was wrong was the ledger's LIFETIME, not what it counts.
///
/// ⛔ **Distinct from [`CheckedFrameBranchScope`], and they nest.** Branch
/// successors are mutually exclusive paths through ONE function that rejoin, so
/// their consumption unions at the join. Separate emitted functions never
/// rejoin, so theirs must not: each starts empty and the enclosing set is
/// restored afterwards. Using the branch scope here would union two functions'
/// consumption into one set and reintroduce the collision one level up.
///
/// ⛔ **No active marker may cross the boundary in either direction.** A
/// function body that begins with a marker pending would consume a frame its
/// caller entered; one that ends with a marker pending has entered a frame
/// nobody consumed, and the enclosing restore would then hide it.
pub(super) struct CheckedFrameFunctionScope {
    enclosing_consumed: BTreeSet<ConsumedSubcontinuationFrame>,
}

impl CheckedFrameFunctionScope {
    /// Begin one generated `Function`'s consumption transaction.
    pub(super) fn open(compiler: &mut Lowering<'_>) -> Result<Self, CraneliftBackendError> {
        if compiler.active_subcontinuation_frame.is_some() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "OrientedSubcontinuationPlanV1",
                "a checked subcontinuation marker was still active when a generated function                  body began, so that body would consume a frame its caller entered",
            ));
        }
        if compiler.checked_frame_events.is_some() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "OrientedSubcontinuationPlanV1",
                "a generated Function opened a nested checked frame validation scope",
            ));
        }
        compiler.checked_frame_events = Some(FrameEvents::default());
        // ⛔ `D8n` test mutation: share the set compile-wide instead of
        // starting empty per Function. The same mutation restores the old
        // insert-time refusal at the central receipt seam; sharing alone no
        // longer refuses now that the validator reads finished-Function events.
        #[cfg(test)]
        if d8n_compile_wide_lifecycle() {
            return Ok(Self {
                enclosing_consumed: compiler.consumed_subcontinuation_frames.clone(),
            });
        }
        Ok(Self {
            enclosing_consumed: std::mem::take(&mut compiler.consumed_subcontinuation_frames),
        })
    }

    /// End it, restoring the enclosing function's own consumption.
    pub(super) fn close(
        self,
        compiler: &mut Lowering<'_>,
        func: &Function,
    ) -> Result<(), CraneliftBackendError> {
        let events = compiler.checked_frame_events.take().ok_or_else(|| unsupported(LoweringCause::PlannerInvariant,
            "OrientedSubcontinuationPlanV1",
            "a generated Function closed without its checked frame validation scope",
        ))?;
        let dangling = compiler.active_subcontinuation_frame.take();
        events.validate(func)?;
        // ⛔ Under the compile-wide switch the body's consumption is LEFT in
        // place instead of being rolled back, which is the other half of the
        // pre-`D8n` behaviour. Restoring here while sharing at `open` would
        // still hand the second function an empty set and reproduce nothing --
        // the mutation has to be faithful at both ends or it measures neither.
        #[cfg(test)]
        if d8n_compile_wide_lifecycle() {
            if dangling.is_some() {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "OrientedSubcontinuationPlanV1",
                    "a generated function body ended with a checked subcontinuation marker still                      active, so it entered a frame nothing consumed",
                ));
            }
            return Ok(());
        }
        compiler.consumed_subcontinuation_frames = self.enclosing_consumed;
        if dangling.is_some() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "OrientedSubcontinuationPlanV1",
                "a generated function body ended with a checked subcontinuation marker still                  active, so it entered a frame nothing consumed",
            ));
        }
        Ok(())
    }
}

/// Independent finished-Function token lattice. Frame scopes can close before
/// the composed-call verifier; token scopes must remain open until its verified
/// instructions have been recorded against the same Function.
pub(super) struct CheckedTokenFunctionScope;

impl CheckedTokenFunctionScope {
    pub(super) fn open(compiler: &mut Lowering<'_>) -> Result<Self, CraneliftBackendError> {
        if compiler.checked_call_token_events.is_some() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "OrientedSubcontinuationPlanV1",
                "a generated Function opened a nested continuation call token scope",
            ));
        }
        compiler.checked_call_token_events = Some(FrameEvents::default());
        Ok(Self)
    }

    pub(super) fn close(
        self,
        compiler: &mut Lowering<'_>,
        func: &Function,
    ) -> Result<(), CraneliftBackendError> {
        let events = compiler.checked_call_token_events.take().ok_or_else(|| {
            unsupported(LoweringCause::PlannerInvariant,
                "OrientedSubcontinuationPlanV1",
                "a generated Function closed without its continuation call token scope",
            )
        })?;
        events.validate_named(func, "continuation call token")
    }
}

impl CheckedFrameBranchScope {
    #[track_caller]
    pub(super) fn capture(consumed: &BTreeSet<ConsumedSubcontinuationFrame>) -> Self {
        if std::env::var_os("KEN_FRAME_CENSUS").is_some() {
            let caller = std::panic::Location::caller();
            eprintln!("KEN_FRAME_SCOPE site={}:{}", caller.file(), caller.line());
        }
        Self {
            baseline: consumed.clone(),
            union: consumed.clone(),
        }
    }

    pub(super) fn start_successor(&self) -> BTreeSet<ConsumedSubcontinuationFrame> {
        self.baseline.clone()
    }

    pub(super) fn merge_successor(&mut self, consumed: &BTreeSet<ConsumedSubcontinuationFrame>) {
        self.union.extend(consumed.iter().copied());
    }

    pub(super) fn finish(self) -> BTreeSet<ConsumedSubcontinuationFrame> {
        self.union
    }

    #[cfg(any(test, feature = "px8-ds-test-support"))]
    fn harness(
        consumed: &mut BTreeSet<ConsumedSubcontinuationFrame>,
        mutation: FrameScopeHarnessMutation,
    ) -> FrameScopeHarnessWitness {
        let key = (71, 23);
        let mut scope = Self::capture(consumed);

        let mut first_successor = scope.start_successor();
        let first_consume_succeeds = first_successor.insert(key);
        let same_successor_duplicate_rejected = !first_successor.insert(key);
        scope.merge_successor(&first_successor);

        let mut second_successor = match mutation {
            FrameScopeHarnessMutation::SharedLedger => first_successor.clone(),
            FrameScopeHarnessMutation::Exact | FrameScopeHarnessMutation::DropUnion => {
                scope.start_successor()
            }
        };
        let second_successor_first_consume_succeeds = second_successor.insert(key);
        scope.merge_successor(&second_successor);

        *consumed = match mutation {
            FrameScopeHarnessMutation::DropUnion => scope.baseline,
            FrameScopeHarnessMutation::Exact | FrameScopeHarnessMutation::SharedLedger => {
                scope.finish()
            }
        };
        let post_join_duplicate_rejected = !consumed.insert(key);

        FrameScopeHarnessWitness {
            first_consume_succeeds,
            same_successor_duplicate_rejected,
            second_successor_first_consume_succeeds,
            post_join_duplicate_rejected,
        }
    }
}

#[cfg(any(test, feature = "px8-ds-test-support"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FrameScopeHarnessWitness {
    first_consume_succeeds: bool,
    same_successor_duplicate_rejected: bool,
    second_successor_first_consume_succeeds: bool,
    post_join_duplicate_rejected: bool,
}

#[cfg(any(test, feature = "px8-ds-test-support"))]
#[derive(Clone, Copy)]
enum FrameScopeHarnessMutation {
    Exact,
    SharedLedger,
    DropUnion,
}


pub(in crate::cranelift_backend) fn compile_expr_into_module<'a, M: Module>(
    module: M,
    function_name: &str,
    linkage: Linkage,
    // `'a`, not an anonymous borrow: the plan files each planned occurrence's term
    // by reference, so the source tree must outlive the lowering that resolves
    // tags against it. Nothing borrowed reaches `CompiledModule`, which has no
    // lifetime parameter — see `Lowering::static_transition_plan`.
    expr: &'a RuntimeExpr,
    seed_env: &'a NativeSeedEnvironment,
    declarations: BTreeMap<&'a str, &'a RuntimeDeclaration>,
    staged_process_input: Option<&RuntimeValue>,
    process_mode: bool,
    process_symbols: Option<&crate::NativeProcessSymbols>,
    native_join_plan: Option<crate::NativeJoinPlanV1>,
    oriented_subcontinuation_plan: Option<crate::OrientedSubcontinuationPlanV1>,
) -> Result<CompiledModule<M>, CraneliftBackendError> {
    // `D1b-role-c1` — the SEED lane. `None` here means "no checked package
    // supplied an authority", which is lawful only because seed IR is minted in
    // the legacy namespace deliberately. ⛔ Package-backed compiles do NOT come
    // through here: they call the `*_program_*` entries below, which take a
    // resolved authority and cannot express absence.
    let resolved = process_symbols
        .cloned()
        .unwrap_or_else(seed_only_legacy_authority);
    let refused = std::cell::Cell::new(None);
    let mut source_exprs = BTreeMap::new();
    compile_expr_into_module_with_root_projection(
        module,
        function_name,
        linkage,
        expr,
        seed_env,
        declarations,
        staged_process_input,
        process_mode,
        &resolved,
        &crate::CheckedBinderIhFields::default(),
        native_join_plan,
        oriented_subcontinuation_plan,
        false,
        false,
        &BTreeSet::new(),
        &refused,
        &mut source_exprs,
    )
}

/// Compile an object entry whose public scalar launcher consumes a scalar,
/// while generated-unit calls continue to exchange their planner-selected
/// carrier words internally.
pub(in crate::cranelift_backend) fn compile_expr_into_object_module<'a, M: Module>(
    module: M,
    function_name: &str,
    linkage: Linkage,
    expr: &'a RuntimeExpr,
    seed_env: &'a NativeSeedEnvironment,
    declarations: BTreeMap<&'a str, &'a RuntimeDeclaration>,
    staged_process_input: Option<&RuntimeValue>,
    process_mode: bool,
    process_symbols: Option<&crate::NativeProcessSymbols>,
    native_join_plan: Option<crate::NativeJoinPlanV1>,
    oriented_subcontinuation_plan: Option<crate::OrientedSubcontinuationPlanV1>,
) -> Result<CompiledModule<M>, CraneliftBackendError> {
    // `D1b-role-c1` — the SEED lane. `None` here means "no checked package
    // supplied an authority", which is lawful only because seed IR is minted in
    // the legacy namespace deliberately. ⛔ Package-backed compiles do NOT come
    // through here: they call the `*_program_*` entries below, which take a
    // resolved authority and cannot express absence.
    let resolved = process_symbols
        .cloned()
        .unwrap_or_else(seed_only_legacy_authority);
    let refused = std::cell::Cell::new(None);
    let mut source_exprs = BTreeMap::new();
    compile_expr_into_module_with_root_projection(
        module,
        function_name,
        linkage,
        expr,
        seed_env,
        declarations,
        staged_process_input,
        process_mode,
        &resolved,
        &crate::CheckedBinderIhFields::default(),
        native_join_plan,
        oriented_subcontinuation_plan,
        !process_mode,
        process_mode,
        &BTreeSet::new(),
        &refused,
        &mut source_exprs,
    )
}

/// The legacy prelude authority, named for the one lane entitled to it.
///
/// `RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role-c1`. Seed IR is minted in the
/// `prelude::` namespace on purpose, so lowering it against legacy spellings is
/// correct rather than a fallback. ⛔ Nothing package-backed may call this: the
/// program entries below take a resolved authority and have no `None` to fill.
fn seed_only_legacy_authority() -> crate::NativeProcessSymbols {
    crate::NativeProcessSymbols::legacy_prelude()
}

/// Package-backed JIT compilation, against an authority the caller resolved.
///
/// ⛔ Non-`Option` on purpose. There is no path from here to
/// `seed_only_legacy_authority` -- a package that cannot produce an authority is
/// refused by the validation lane before reaching this function.
#[allow(clippy::too_many_arguments)]
pub(in crate::cranelift_backend) fn compile_program_expr_into_module<'a, M: Module>(
    module: M,
    function_name: &str,
    linkage: Linkage,
    expr: &'a RuntimeExpr,
    seed_env: &'a NativeSeedEnvironment,
    declarations: BTreeMap<&'a str, &'a RuntimeDeclaration>,
    staged_process_input: Option<&RuntimeValue>,
    process_mode: bool,
    process_symbols: &crate::NativeProcessSymbols,
    binder_ih_fields: &crate::CheckedBinderIhFields,
    native_join_plan: Option<crate::NativeJoinPlanV1>,
    oriented_subcontinuation_plan: Option<crate::OrientedSubcontinuationPlanV1>,
    forced_carrier_joins: &BTreeSet<StaticOriginId>,
    refused_scalar_join: &std::cell::Cell<Option<StaticOriginId>>,
    source_exprs: &mut BTreeMap<StaticOriginId, *const RuntimeExpr>,
) -> Result<CompiledModule<M>, CraneliftBackendError> {
    compile_expr_into_module_with_root_projection(
        module,
        function_name,
        linkage,
        expr,
        seed_env,
        declarations,
        staged_process_input,
        process_mode,
        process_symbols,
        binder_ih_fields,
        native_join_plan,
        oriented_subcontinuation_plan,
        false,
        false,
        forced_carrier_joins,
        refused_scalar_join,
        source_exprs,
    )
}

/// Package-backed object compilation, against a resolved authority. See above.
#[allow(clippy::too_many_arguments)]
pub(in crate::cranelift_backend) fn compile_program_expr_into_object_module<'a, M: Module>(
    module: M,
    function_name: &str,
    linkage: Linkage,
    expr: &'a RuntimeExpr,
    seed_env: &'a NativeSeedEnvironment,
    declarations: BTreeMap<&'a str, &'a RuntimeDeclaration>,
    staged_process_input: Option<&RuntimeValue>,
    process_mode: bool,
    process_symbols: &crate::NativeProcessSymbols,
    binder_ih_fields: &crate::CheckedBinderIhFields,
    native_join_plan: Option<crate::NativeJoinPlanV1>,
    oriented_subcontinuation_plan: Option<crate::OrientedSubcontinuationPlanV1>,
    forced_carrier_joins: &BTreeSet<StaticOriginId>,
    refused_scalar_join: &std::cell::Cell<Option<StaticOriginId>>,
    source_exprs: &mut BTreeMap<StaticOriginId, *const RuntimeExpr>,
) -> Result<CompiledModule<M>, CraneliftBackendError> {
    compile_expr_into_module_with_root_projection(
        module,
        function_name,
        linkage,
        expr,
        seed_env,
        declarations,
        staged_process_input,
        process_mode,
        process_symbols,
        binder_ih_fields,
        native_join_plan,
        oriented_subcontinuation_plan,
        !process_mode,
        process_mode,
        forced_carrier_joins,
        refused_scalar_join,
        source_exprs,
    )
}

#[allow(clippy::too_many_arguments)]
fn compile_expr_into_module_with_root_projection<'a, M: Module>(
    mut module: M,
    function_name: &str,
    linkage: Linkage,
    expr: &'a RuntimeExpr,
    seed_env: &'a NativeSeedEnvironment,
    declarations: BTreeMap<&'a str, &'a RuntimeDeclaration>,
    staged_process_input: Option<&RuntimeValue>,
    process_mode: bool,
    process_symbols: &crate::NativeProcessSymbols,
    binder_ih_fields: &crate::CheckedBinderIhFields,
    native_join_plan: Option<crate::NativeJoinPlanV1>,
    oriented_subcontinuation_plan: Option<crate::OrientedSubcontinuationPlanV1>,
    project_public_scalar_root: bool,
    _root_trap_process_sentinel: bool,
    forced_carrier_joins: &BTreeSet<StaticOriginId>,
    refused_scalar_join: &'a std::cell::Cell<Option<StaticOriginId>>,
    source_exprs: &mut BTreeMap<StaticOriginId, *const RuntimeExpr>,
) -> Result<CompiledModule<M>, CraneliftBackendError> {
    #[cfg(test)]
    {
        scale_b_reset_emission_attempt();
        C2_UNIT_EMISSION_EPOCH.with(|epoch| epoch.set(Some(0)));
        RECURSIVE_POSITION_UNIT_CALLS.with(|calls| calls.set(0));
        reset_d8_join_conversion_counts();
    }
    // `RT-MATCH-RECURSOR-CONSUMERS` 4a: the census entry row, recorded BEFORE
    // the transport validator, because that validator returns `?` and a row
    // taken after it could not see a pre-selector return. Every entry is a row;
    // `reached_selector` partitions them.
    #[cfg(any(test, feature = "px8-ds-test-support"))]
    let census_row = mrc_census_begin(expr, &declarations);
    let transport_validated = validate_oriented_subcontinuation_transport(
        expr,
        &declarations,
        oriented_subcontinuation_plan.as_ref(),
    );
    #[cfg(any(test, feature = "px8-ds-test-support"))]
    mrc_census_validator(census_row, transport_validated.is_ok());
    transport_validated?;
    let closed_ih_continuations = oriented_subcontinuation_plan
        .as_ref()
        .map(|plan| {
            crate::ClosedIhContinuationSetV1::enumerate(plan, &process_symbols.itree_vis)
                .map_err(|refusal| {
                    unsupported(
                        LoweringCause::PlannerInvariant,
                        "ClosedIhContinuationSetV1",
                        refusal.reason(),
                    )
                })
        })
        .transpose()?;
    #[cfg(any(test, feature = "px8-ds-test-support"))]
    mrc_census_selector(census_row);
    // Boundary A of RT-NATIVE-FNSPLIT: close and validate the factored static
    // graph before Cranelift sees any semantic body. The plan's positional
    // child-origin table is reachable from the lowering, so
    // every occurrence carries the static name the planner already gave it.
    //
    // ⚠ The plan also outlives this call's borrow of `expr` and holds each planned
    // occurrence BY REFERENCE, because a retained closure body is now selected by
    // its origin rather than carried as a clone. The emitter is otherwise
    // unchanged, and nothing borrowed reaches `CompiledModule`.
    // `RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role-c1`. The authority arrives
    // resolved. ⛔ The `unwrap_or_else(legacy_prelude)` that used to stand here
    // is GONE, not relocated: a package-backed compile reaches this function
    // only through `compile_program_expr`/`compile_program_expr_object`, both of
    // which derive their authority through the fail-closed validation lane, so
    // there is no longer any path by which a package silently lowers against
    // prelude spellings its own checked package never recorded.
    let mut static_transition_plan = plan_static_transition_graph_with_symbols_and_forced_carrier(
        expr,
        &declarations,
        process_symbols,
        if process_mode {
            AbiRootIngress::Process
        } else {
            AbiRootIngress::Value
        },
        true,
        forced_carrier_joins,
    )?;
    static_transition_plan.check_forced_source_expr_identity(forced_carrier_joins, source_exprs)?;
    // No full compilation may execute Boxed R until a graph-authorized
    // consumer and a discriminating execution witness exist. The planner
    // still issues its complete slot schema; this boundary is before every
    // lowered unit, so no Boxed writer or decoder can emit native code.
    if static_transition_plan.recursive_carrier_slots().iter().any(|slot|
        slot.variants.iter().any(|variant|
            variant.schema == RecursiveCarrierMemberSchema::Boxed)) {
        #[cfg(any(test, feature = "px8-ds-test-support"))]
        record_boxed_member_compile_refusal();
        return Err(unsupported(LoweringCause::PlannerInvariant,
            "RecursiveResidual", "a Boxed carrier member has no executed consumer",
        ));
    }
    // The static source walk issues provisional zero-argument IH-force slot
    // children. Cross-check their exact oriented templates at the earliest
    // join of the two plans, before fusion or any other install can refuse:
    // source Call shape alone cannot prove the template the emitter consults.
    for (child, _, call_template_id) in static_transition_plan.recursive_ih_force_slot_members() {
        let oriented = oriented_subcontinuation_plan.as_ref().ok_or_else(|| unsupported(LoweringCause::PlannerInvariant,
            "CheckedIhFunctionalRepresentation",
            "an IH-force slot child has no oriented plan",
        ))?;
        let call = oriented.computational_ih_call(call_template_id).ok_or_else(|| unsupported(LoweringCause::PlannerInvariant,
            "CheckedIhFunctionalRepresentation",
            "an IH-force slot child has no oriented call template",
        ))?;
        if call.arity != 0 {
            return Err(unsupported(LoweringCause::PlannerInvariant, "CheckedIhFunctionalRepresentation", format!(
                "IH-force slot child {child:?} was classified functional at plan time but its oriented call template has arity {}",
                call.arity,
            )));
        }
        oriented.computational_ih_slot(call.slot_template_id).ok_or_else(|| unsupported(LoweringCause::PlannerInvariant,
            "CheckedIhFunctionalRepresentation",
            "an IH-force slot child names a slot the oriented plan does not hold",
        ))?;
    }
    // The static planner settled each relay. Confirm that every resolved IH
    // call arms a closed template that actually contains that escaping call.
    if let Some(protocol) = static_transition_plan.pending_vis_settlements.protocol.as_ref() {
        for relay in protocol.relays.values() {
            let super::PendingVisRelayResume::Row { call_template_id, .. } = &relay.resume else {
                continue;
            };
            let template = closed_ih_continuations
                .as_ref()
                .ok_or(crate::ClosedIhContinuationRefusalV1::NoCheckedCall)
                .and_then(|closed| closed.arm(*call_template_id))
                .map_err(|refusal| {
                    unsupported(
                        LoweringCause::PlannerInvariant,
                        "ClosedIhContinuationSetV1",
                        refusal.reason(),
                    )
                })?;
            if !template.escaping_calls.contains(call_template_id) {
                return Err(unsupported(
                    LoweringCause::PlannerInvariant,
                    "ClosedIhContinuationSetV1",
                    "a relay's IH call is not an escaping call of its closed template",
                ));
            }
        }
    }
    // **`RT-LEXICAL-RECURSOR-CONSUMERS` `D2f` — the fusion identity plane is
    // built HERE, and this is the first production compile that has ever built
    // one.**
    //
    // `D2h` landed the plane as production state under `allow(dead_code)`
    // awaiting its consumer; every call site was inside `#[cfg(test)]`, so the
    // emitter's input did not exist on any real compile.
    //
    // ⛔ **Sited at this call rather than inside the planner, and that is a
    // design choice with a reason.** The plane is a function of the static
    // transition plan AND the oriented plan, and this is the only scope where
    // both are authoritative at once: the planner has no oriented plan and no
    // other use for one, and by the time `Lowering` exists it has already begun
    // emitting. Threading the oriented plan into
    // `plan_static_transition_graph_with_symbols` would have touched 158 call
    // sites to serve the one production caller that is right here.
    //
    // ⚠ It is `D2h`'s builder, called — not re-derived. The key, the slot-role
    // derivation, the interner and the exact re-derivation validator are fixed
    // inputs and are untouched.
    let static_continuation_fusion_plan = build_static_continuation_fusion_plan(
        &static_transition_plan,
        expr,
        &declarations,
        oriented_subcontinuation_plan.as_ref(),
    )?;
    // Pending-call admission also needs the checked call-template authority.
    // Install it before emission, in the only scope holding both plans. The
    // emitter does not read this read-only increment-1 decision.
    static_transition_plan
        .install_selected_pending_calls(oriented_subcontinuation_plan.as_ref())?;
    // **The wiring's own observation, and it exists because the increment is
    // otherwise unobservable.**
    //
    // ⛔ Building the plane and dropping it would compile, warn once, and be
    // indistinguishable from not building it at all. This records that a
    // production compile REACHED the builder and what it resolved, so a control
    // can assert the plane is live on the witness rather than asserting that a
    // function exists. The emitter increment replaces this consumer with the
    // real one; until then the observation IS the consumer.
    #[cfg(test)]
    d2f_note_production_fusion_plane(static_continuation_fusion_plan.len());
    // `D2f` Deliverable 0 — the gate's own observation, alongside the wiring
    // partial's size rather than replacing it.
    #[cfg(any(test, feature = "r3-4b-observation"))]
    d2f_gate_note_arrival(
        &static_continuation_fusion_plan,
        &static_transition_plan,
        oriented_subcontinuation_plan.as_ref(),
    );
    // `RT-LEXICAL-RECURSOR-CONSUMERS` `D2f` — THE FIRST BEHAVIOUR-CHANGING
    // STEP. Everything above this point observed the plane; from here the plane
    // decides what the artifact contains.
    //
    // The three statements are one transaction in the order they appear, and the
    // order is the mechanism:
    //
    // 1. **Install the plane and its ABI arena together.** `continuation_fusions`
    //    is a join over both, so a plane installed without its arena would
    //    declare regions with no frame contract.
    // 2. **Preflight every region against the COMPLETE executable population.**
    //    `FusionRegionClaimLedger::preflight` reads the plan with no ownership
    //    installed, which is why its per-region refusals are decided against the
    //    population the source actually has rather than one a partial install
    //    already narrowed.
    // 3. **Install body ownership**, which is what removes the producer's
    //    standalone unit from `executable_units` and its inbound invocation from
    //    `executable_call_edges`. Both projections read `body_dispositions`, so
    //    the declaration pass below and every downstream projection see one
    //    answer.
    //
    // All three sit BEFORE `declare_unit_bundle`. Declaring the bundle first
    // would forward-declare a `Function` for the producer unit that this install
    // then removes from the definition population — the undefined phantom the
    // `D5a` ruling names, arrived at from the other direction.
    //
    // On a compile with no fused region every one of these is a no-op over an
    // empty plane: `preflight` returns an empty ledger and `install_fusion_owned_
    // bodies` moves an empty map. That is why this is unconditional rather than
    // guarded on `is_empty()` — a guard would make the zero case take a
    // different path from the one the non-zero case exercises.
    //
    // **THE PLANE IS NOT INSTALLED. THE CONSTANT GATES THE INSTALLER, AND
    // NOTHING ELSE — read its extent, not its value.** The `if` below closes
    // around exactly one call. `preflight`, `install_fusion_owned_bodies` (which
    // is `?`-propagated) and `define_static_continuation_fusion_bodies` all run
    // unconditionally on every production compile, as do the bundle map, the
    // redirect and the takeover. They are inert because
    // `continuation_fusions()` is empty on a plan with no installed plane —
    // **inert by empty population, not by the gate.** Arming therefore changes
    // those stages' DATA, not their reachability.
    //
    // ⇒ Do not read `D2F_EMITTER_ARMED: false` as "the chain is absent". It is
    // present and running on nothing. Confirming the constant is `false` is not
    // the same as confirming what it covers, and an earlier description of this
    // very block made exactly that substitution.
    //
    // **MEASURED, on the empty population, because "inert" was asserted before
    // it was tested.** Skipping all three stages outright leaves `-p ken-runtime
    // --lib` at 893 passed / 0 failed, identical to running them. By inspection
    // of the residual: `preflight` mutates nothing and cannot fail (its loop
    // body is unreachable and `continuation_fusions()` compares 0 against 0);
    // `install_fusion_owned_bodies` writes an empty map plus its once-only flag,
    // whose only readers are a second install and `body_dispositions`, where an
    // empty map is the identity. `define_static_continuation_fusion_bodies` is
    // the one that is **not literally a no-op**: it computes
    // `resolve_worker_targets` before its empty loop and discards the result.
    // That is wasted work but adds no reachable refusal — `define_unit_bodies`
    // makes the identical unconditional call in this same block on every
    // compile, so this pass only changes which caller would raise it first.
    //
    // **This is a labelled un-wired partial, and the label is not a
    // formality.** The wired form runs through the WHOLE of lowering. **MEASURED
    // at `83546180`, armed via `D2fEmitterTestArm` on an isolated `Exact`
    // compile:** every one of the six unit calls is emitted, both composed edges
    // among them, and the compile then stops at the ROOT RESULT.
    //
    // **THERE IS NO LONGER A TERMINAL STOP. The armed compile COMPLETES on both
    // roots**, pinned by `d2f_armed_compile_completes_and_its_populations_are_
    // pinned` rather than asserted here. That row was a transition sentinel for
    // five successive stops and has now retired itself by reaching its own
    // boundary; the five are listed on its doc comment so the movement stays
    // auditable.
    //
    // **SUPERSEDED, recorded rather than deleted.** The last two stops this block
    // named were:
    //
    // ```text
    // Unsupported(StaticWorkerBinding,
    //   "a computational recursor's selected recursive argument requires an
    //    ordinary specialized constructor field, and this field transports a
    //    static worker ...")          <- cleared by the two-member binder wiring
    //
    // Unsupported(StaticWorkerBinding,
    //   "... was rebound into the binding authority as transport ... and never
    //    consumed at an exact-Var call")
    //                                 <- cleared by the SHARED-transport ruling
    // ```
    //
    // ⛔ **Completion is not execution.** Nothing measured here runs the emitted
    // code or checks that it computes the right answer, and the gate below stays
    // `false`. What is established is that the chain lowers end to end.
    //
    // **The eliminator-role axis landed and the datatype trap is gone.**
    // `evt_43ng4f578mdvv`: the Inner composition issues
    // `AnswerAfterComputationalFrame` from its edge's planner-authored consumer
    // continuation, the shared consumer re-checks the actual stack head, removes
    // exactly one frame, clears the role and routes the UNCHANGED same-phase
    // operand on. The worker-transporting field is now REACHED by an eliminator
    // instead of dying in a statically unselected match.
    //
    // **Four links of the ordered chain now hold on both roots.** The `R` local
    // selected-body descent completes; inside it the claim's exact checked
    // consuming call (17 / 13) is reached; the fused invocation is emitted there
    // through the normal descriptor-driven ABI; and the region claim is consumed
    // exactly once, after the call was accepted. `r3_outer_dispatches()` and
    // `r3_fused_invocations()` are each length one per compile, pinned as a pair
    // — a descent with no invocation is the region left unrealized, and an
    // invocation with no descent is a call assembled from operands nobody
    // lowered.
    //
    // **What remains is the next link.** The census below was taken BEFORE the
    // role axis landed and its second row is now superseded — recorded rather
    // than deleted, because the first row still holds and the movement is what
    // makes the advance auditable. MEASURED then, probes reverted:
    //
    // ```text
    // recognize   construct=30 defining=unit 2      (Exact)
    // recognize   construct=26 defining=unit 3      (ReHomed)
    // constructor_field_bindings   ENTERED ZERO TIMES in either compile
    // ```
    //
    // The worker field IS recognized at construction, so the producer half of
    // the transport chain runs. What never happened *then* was the destructuring
    // half: `constructor_field_bindings` is the sole minting seat — *"the field
    // enters lexical binding authority here"* — and no eliminator reached it.
    //
    // ⛔ **THAT THIRD ROW IS NOW FALSE, and it is kept because the census is what
    // made the gap findable.** `constructor_field_bindings` is entered on both
    // roots: the composed eliminator calls it once per selected case and derives
    // the induction-hypothesis prefix from its output. The field is rebound, the
    // transport is minted, and it is consumed at the body's exact-`Var` call.
    // A reader who greps this block for the destructuring seat must not conclude
    // from the row above that it is still unreached.
    //
    // ⇒ Per `evt_5edhqyyhw4585`'s chain the missing step was the **immediate
    // existing outer eliminator** consuming the `I` composition's local result,
    // and that is the step the two-member binder wiring supplied. The composed
    // eliminator now reaches the constructor-field seat, which is what turned the
    // census's open question into a closed one.
    //
    // **That guard is the mechanism working, and the residual is exactly one
    // unnarrowed projection.** Under `P = O ⊎ I ⊎ R` (Architect
    // `evt_6bm54j10w1n88`) the Outer consumer-binding identity is realized once
    // by the fusion-owned body and region claim, emits no call, and must never
    // reach a call seat. Three projections have been narrowed to `O` — the
    // residual result edges, the definition pass's target range, and the emitted
    // -call closure's callee population — and each narrowing advanced the stop.
    // A fourth still routes `R` here; the guard refuses rather than letting it
    // take whichever path it lands in, which is why the stop is a refusal and
    // never a silently duplicated realization.
    //
    // **THE SPLICE-CAPABILITY STOP IS RETIRED WITH ITS MECHANISM**, not moved:
    // `StaticContinuationFusion: "a fusion-composition splice issued a
    // capability that no dynamic invocation segment consumed"`. The capability
    // was minted for a dynamic invocation segment this mechanism does not build,
    // and its issuance, its closeout and its whole representation are gone.
    //
    // **The local selected-body composition has LANDED and the stop moved
    // forward past every refusal above.** MEASURED on both roots: the inner
    // composed identity reaches the composition seat, its target's exact
    // selected case body is lowered locally, and its phase-bearing operand
    // answers the producer's own constructor —
    // `producer-construct origin=36 answered_by_continuation=true` on `Exact`
    // (32 on `ReHomed`). The fused body then lowers to completion, `Ok`, and
    // the refusal above is its EXIT closeout rather than a lowering failure.
    //
    // **THE STOP IS NOT A REGRESSION AND THE DISTINCTION IS LOAD-BEARING.**
    // `lower_fused_producer_through_suffix` issues the splice capability, and
    // its closeout has THREE arms: spent, outstanding, and *descent failed*, in
    // which the capability is **withdrawn and the original error propagates**.
    // Every previous armed compile on this witness took that third arm, so the
    // outstanding arm has **never been evaluated here before**. What changed is
    // that the descent now succeeds; whether the capability would have been
    // consumed under a successful direct-call descent is **not observable**,
    // because the direct path never produced one.
    //
    // **MEASURED, and it is the open question:** the capability is issued on the
    // FUSED body's own frame (continuation origin 10 on `Exact`, 6 on
    // `ReHomed`), while the only composition realized is at continuation origin
    // 25 / 21 — a different frame. And of the TWO planned composed edges, only
    // the `Inner` reaches a claim seat at all: the `Outer`'s producer construct
    // (39 on `Exact`, 35 on `ReHomed`) reaches **no claim seat anywhere in the
    // armed compile**. Do not read either fact as settling which repair is
    // owed — three readings survive and none has been probed.
    //
    // **THE PREVIOUS MEASURED STOP**, superseded and recorded so the movement is
    // auditable: `ContinuationSpecialization: "the claimed continuation target
    // was not declared into this function"` — the fail-closed intermediate of the
    // half-landed replacement, when `O = P \ F` had closed the direct path for
    // `F` and nothing yet opened the local one.
    //
    // **AND THE ONE BEFORE THAT**, kept because its withdrawal is what the
    // ruling turned on: the root-result escape in `emit_result` ->
    // `ground_value` -> `into_specialized_at`, on the fusion key's OWN producer
    // — construct 30, field 29 on `Exact` (26 / 25 on `ReHomed`), the only
    // worker field in the compile, built after every call and never rebound.
    //
    // **That order was the pre-mechanism one and was NOT a refutation.**
    // Architect `evt_6kn9ckdnbf0ph`: the worker is a compiler-local intermediate
    // BETWEEN two lowering steps of the composition, never an operand of either
    // ordinary call ABI — so it not appearing in a declared operand run says
    // nothing about the mechanism. An earlier falsifier that required it to
    // appear there is **withdrawn**; it tested the very ABI crossing local
    // composition removes.
    //
    // ⇒ **The local lowering retired the two paragraphs above, exactly as this
    // block said it would**, and the control reddened on the commit that did it.
    // That is the whole difference from the prose this replaces, which claimed a
    // step-5 / step-6 stop that had silently stopped being true with nothing to
    // catch it. What retires the CURRENT stop is a ruling on the splice
    // capability's seat, and the control will red again when it lands.
    //
    // ---- DURABLE. A RULING, NOT A MEASUREMENT. `D1`/`D2` DO NOT TOUCH IT, AND
    // ---- THE RETIREMENT INSTRUCTION BELOW EXCLUDES IT BY NAME.
    //
    // Architect `evt_1q7v9fcw5hd87`. The answer to the mixed-frame refusal
    // (`OrientedSubcontinuationPlanV1: oriented segment mixes checked and
    // inferred computational frames`, in `compose_oriented_subcontinuation`) is
    // the node's `DP`, which gives the producer occurrence its own transported
    // checked identity. **That refusal is no longer the terminal stop** — the
    // measured stop is the root-result escape recorded above — but the ruling
    // about how it may be answered is unaffected by where the compile stops.
    // **A fusion-only admission of the guard, and copying or inferring the
    // consumer's identity onto the producer, are both ruled `unlawful` rather
    // than merely out of scope.**
    //
    // **This copy is not the authority, and it is not the only record.** The
    // ruling is carried in full by `docs/program/issues/`
    // `RT-LEXICAL-R3-FUSION-EMITTER.md` and by the WP frame beside it, and that
    // is where a successor should go for its statement and its scope. MEASURED
    // at `49072fb8`: `evt_1q7v9fcw5hd87` appears **once under `crates/`** — this
    // line — and in four files under `docs/program/`. What this copy buys is
    // **proximity, not authority**: someone editing this block is in the
    // compiler, not necessarily in the node.
    //
    // Note WHEN it matters: a successor meets the mixed-frame refusal and
    // reaches for one of those two shortcuts. **It becomes relevant as the
    // compile advances, not obsolete** — which is why it survived the retirement
    // of the stale stop prose around it rather than sharing its fate.
    //
    // **Arm through `D2fEmitterTestArm` and nothing else.** Arming moves all
    // three of `d2f_0`'s positive roots off the baseline refusal that gate pins,
    // so `d2f_0` reds under a leaked arm — which is why the arm is RAII and
    // scoped to one block rather than a set/reset pair. The three roots do not
    // agree on where they land, and a panic surfaces only the first.
    //
    //   - `Exact` and `ReHomed` reach the root-result stop recorded above.
    //   - `ProducerArity` **never reaches it.** It refuses earlier, at
    //     `ComputationalMatch: case ctor:fixture::D2gOut::Node expects 1
    //     constructor arguments but value has 2` — that cause's own widened
    //     producer construct meeting the one-argument case, which is the whole
    //     reason the cause exists.
    //   - Unarmed, all three give the `in-flight activation` baseline. That is
    //     the control, and it is what makes the split attributable to arming.
    //
    // ⇒ **The terminal-stop population is two roots, not three.**
    // `ProducerArity` is a positive of `d2f_0` and is **not** a witness for it.
    const D2F_EMITTER_ARMED: bool = false;
    if D2F_EMITTER_ARMED || d2f_emitter_test_armed() {
        static_transition_plan
            .install_static_continuation_fusions(static_continuation_fusion_plan)?;
    }
    let mut fusion_claims = FusionRegionClaimLedger::preflight(&static_transition_plan)?;
    static_transition_plan.install_fusion_owned_bodies(&mut fusion_claims)?;
    static_transition_plan.install_host_carried_recursors(oriented_subcontinuation_plan.as_ref())?;
    // Fusion and selected-pending-call records use checked metadata only
    // available at this last planning boundary, still before IR emission.
    static_transition_plan.validate_closure_argument_owners()?;
    // CASL C4: the closure-argument override population must be executable.
    // Here, not at construction: it reads the body dispositions, which
    // include the fusion-owned bodies installed just above.
    static_transition_plan.closure_argument_worker_disposition_refusal()?;
    // The route authority decided above; refuse a host-carried key whose
    // case bodies need the inline composition before any IR exists.
    static_transition_plan.validate_host_carried_routes()?;
    #[cfg(test)]
    scale_b_begin_emission_attempt(&static_transition_plan, true);
    let mut sig = module.make_signature();
    sig.params
        .push(AbiParam::new(module.target_config().pointer_type()));
    sig.params
        .push(AbiParam::new(module.target_config().pointer_type()));
    sig.returns.push(AbiParam::new(types::I64));

    #[cfg(test)]
    C2_UNIT_EMISSION_EPOCH.with(|epoch| {
        epoch.set(Some(
            epoch
                .get()
                .expect("the C2 compilation epoch was initialized")
                .checked_add(1)
                .expect("the C2 compilation epoch fits u64"),
        ));
    });
    let func_id = module
        .declare_function(function_name, linkage, &sig)
        .map_err(|err| backend_module(LoweringCause::Backend, err.to_string()))?;
    let native_int_wrapping_mutation = {
        #[cfg(test)]
        {
            NATIVE_INT_LOWERING_MUTATION.with(std::cell::Cell::get)
                == NativeIntLoweringMutation::Wrapping
        }
        #[cfg(not(test))]
        {
            false
        }
    };
    let native_int = crate::native_int_clif::emit_native_int_local_graph(
        &mut module,
        native_int_wrapping_mutation,
    )?;
    // `RT-FNSPLIT-B2V` `D3` — the boundary-value interface is declared and
    // defined in EVERY module, a fixed Θ(1) population, so a unit can project a
    // transfer wherever it is emitted rather than only where some caller
    // arranged a decoder.
    //
    // ⛔ `D6` INERT: nothing calls these yet. This adds no generated function
    // for any semantic origin, no cross-owner call and no second body-emission
    // authority — `RT-FNSPLIT-B2F` performs the switch-over that consumes them.
    // The population is emitted unconditionally so that B2F's switch-over is a
    // change of caller, never a change of what a module contains.
    // ⛔ `RECUT 2` — the emission plan is DERIVED from the representation
    // authority here, at the single-owner seam, and passed into the emitter.
    // The emitter consumes it to build the helper bodies' legal class sets; it
    // does not restate the authority and cannot reach it (`BoundaryInput` is
    // private to `cranelift_backend::lowering`). Ruled in scope and required by
    // the Architect: production codegen consumption is not `B2F` activation.
    let boundary_plan = crate::boundary_emission_plan::BoundaryEmissionPlan::derive();
    // ⭐ `RT-FNSPLIT-C1` `AC-C8` — the emitted graph's result is **consumed**,
    // not bound to `_`. ⚠ Labelled honestly: this is *necessary, not
    // sufficient*. Consuming the handle only proves the helpers are reachable;
    // `AC-C7`'s three per-eliminator executable-edge tests are what make it
    // evidence that the carrier is live. ⛔ Do not report this line alone.
    let boundary_value_abi = crate::boundary_value_clif::emit_boundary_value_local_graph(
        &mut module,
        &native_int,
        &boundary_plan,
    )?;
    let host_dispatch = if process_mode {
        let mut host_sig = module.make_signature();
        host_sig
            .params
            .push(AbiParam::new(module.target_config().pointer_type()));
        host_sig.params.push(AbiParam::new(types::I64));
        host_sig
            .params
            .push(AbiParam::new(module.target_config().pointer_type()));
        host_sig.params.push(AbiParam::new(types::I64));
        host_sig.params.push(AbiParam::new(types::I64));
        host_sig.returns.push(AbiParam::new(types::I64));
        Some(
            module
                .declare_function("ken_host_dispatch_v1", Linkage::Import, &host_sig)
                .map_err(|err| backend_module(LoweringCause::Backend, err.to_string()))?,
        )
    } else {
        None
    };
    // Runtime-selected calls use the activation's checked one-use authority;
    // neither helper is a planner trap or a host-effect dispatch.
    let mut ticket_sig = module.make_signature();
    ticket_sig.params.push(AbiParam::new(module.target_config().pointer_type()));
    ticket_sig.params.push(AbiParam::new(types::I64));
    ticket_sig.params.push(AbiParam::new(types::I64));
    ticket_sig.params.push(AbiParam::new(module.target_config().pointer_type()));
    ticket_sig.returns.push(AbiParam::new(types::I64));
    let selected_call_issue = module
        .declare_function("ken_selected_call_v1_issue", Linkage::Import, &ticket_sig)
        .map_err(|err| backend_module(LoweringCause::Backend, err.to_string()))?;
    let pointer = module.target_config().pointer_type();
    let mut declare_control_stack = |name, params: &[types::Type]| {
        let mut signature = module.make_signature();
        signature.params.extend(params.iter().copied().map(AbiParam::new));
        signature.returns.push(AbiParam::new(types::I64));
        module.declare_function(name, Linkage::Import, &signature)
            .map_err(|err| backend_module(LoweringCause::Backend, err.to_string()))
    };
    let control_stack = super::ControlStackHelpers {
        push: declare_control_stack("ken_activation_v1_cstack_push", &[pointer, types::I64, pointer, types::I64])?,
        top: declare_control_stack("ken_activation_v1_cstack_top", &[pointer, pointer, pointer])?,
        pop: declare_control_stack("ken_activation_v1_cstack_pop", &[pointer, types::I64, pointer, types::I64])?,
    };
    let mut region_capacity_sig = module.make_signature();
    region_capacity_sig
        .params
        .push(AbiParam::new(module.target_config().pointer_type()));
    for _ in 0..3 {
        region_capacity_sig.params.push(AbiParam::new(types::I64));
    }
    region_capacity_sig.returns.push(AbiParam::new(types::I64));
    let record_region_capacity = module
        .declare_function(
            "ken_activation_v1_record_region_capacity",
            Linkage::Import,
            &region_capacity_sig,
        )
        .map_err(|err| backend_module(LoweringCause::Backend, err.to_string()))?;
    let mut consume_sig = module.make_signature();
    consume_sig.params.push(AbiParam::new(module.target_config().pointer_type()));
    consume_sig.params.push(AbiParam::new(module.target_config().pointer_type()));
    consume_sig.params.push(AbiParam::new(types::I64));
    consume_sig.params.push(AbiParam::new(types::I64));
    consume_sig.returns.push(AbiParam::new(types::I64));
    let selected_call_consume = module
        .declare_function("ken_selected_call_v1_consume", Linkage::Import, &consume_sig)
        .map_err(|err| backend_module(LoweringCause::Backend, err.to_string()))?;
    // ⭐ `RT-FNSPLIT-B2F` `D1` — forward-declare the WHOLE target-unit bundle
    // before any body (root or unit) is defined. A unit body may call any other
    // unit, so declaring every signature first is what makes the call graph
    // order-independent; a declare-and-define-in-one-pass loop could not emit a
    // call to a unit it had not reached yet.
    //
    // ⛔ The population is `B2O`'s validated owner partition as `B2R` described
    // it. This call does not derive it and must never be made to.
    // ⭐ `RT-FNSPLIT-B2F` `AC-11` clause 3 — the per-transfer representability
    // proof runs HERE, before a single unit is declared, defined or called.
    //
    // ⛔ Its position is the discharge. Moving this call below
    // `declare_unit_bundle` would satisfy everything the check asserts and prove
    // nothing about emission, and ⛔ no path may substitute `AbiPlane::validate`,
    // `C4`, or descriptor existence for it.
    // ⭐ The attempt epoch is stamped HERE, on the last statement before the
    // proof, so that "this compile reached emission and declared zero units" is
    // observable as a distinct outcome from "this compile never got here".
    // ⛔ Not inside `declare_unit_bundle`: stamping there would make the zero
    // reading unreachable, because observing the epoch would require declaring
    // the unit whose absence is the thing being measured.
    #[cfg(test)]
    super::units::b2f_reached_emission_seam();
    static_transition_plan.validate_emitted_transfers_are_representable()?;
    let unit_bundle = super::units::declare_unit_bundle(&mut module, &static_transition_plan)?;
    // `RT-FNSPLIT-B2F` `D4` — resolve every cross-owner call edge against the
    // bundle before a single body is defined.
    let call_edges = super::units::resolve_call_edges(&static_transition_plan, &unit_bundle)?;
    // ⭐ `RT-FNSPLIT-B2F` `D3` — mint the artifact-static seed material before
    // any function context exists. `B2R` declared `GroundValueCarrier` as
    // `BorrowedForActivation` from `ArtifactStatic` and deliberately minted
    // nothing; this is the counterpart that gives the borrow an owner which
    // outlives every activation.
    //
    // ⛔ Minted from the environment, never from the plan: resolving which
    // symbols a unit captures would add an `origin -> expression` lookup, and
    // `AC-4` holds that count at exactly one.
    let seed_material = super::seed_material::mint_seed_material(&mut module, seed_env)?;
    let mut ctx = module.make_context();
    ctx.func = Function::with_name_signature(UserFuncName::user(0, func_id.as_u32()), sig);
    // ⭐ `RT-FNSPLIT-B2F` `S6` — the module-level identities, gathered under one
    // name so the root and every future unit body resolve them through **one**
    // operation. What stood here was twenty inline `declare_*_in_func` calls;
    // the point of the move is that a helper cannot be present in the root's
    // function and absent from a unit's by someone forgetting to copy a line.
    //
    // ⚠ `seed_material` is `D3`'s minted artifact-static material: a `DataId` is
    // a module-level identity and cannot be addressed from inside a body, so it
    // is resolved into this `Function` exactly as the native-int and
    // boundary-carrier helpers are.
    let helpers = ArtifactHelpers {
        seed_material: &seed_material,
        host_dispatch,
        selected_call_issue,
        control_stack,
        record_region_capacity,
        selected_call_consume,
        native_int: &native_int,
        boundary_value_abi: &boundary_value_abi,
    };
    let root_function_local = helpers.declare_in_func(&mut module, &mut ctx.func, None);
    // Independent validation inputs are captured before graph construction.
    // They remain opaque to every emission operation and are consumed only by
    // the finished graph query, so AC-3 can vary one across whole compilations.
    //
    // CAPACITY step 7, Architect stop-A ruling: a specialized row is keyed by
    // its response owner. Two owners' rows can share one vis and one producer
    // call; a `(vis, producer)` key collapses them into one member with two
    // lawful terminals. Deferred rows have no owner.
    let grafted_spine_validation_inputs = {
        let ledger = static_transition_plan
            .static_response_feasibility_ledger_all()?
            .map_err(|infeasible| infeasible.refusal())?;
        let owners = static_transition_plan
            .static_response_owner_specializations()?
            .map_err(|infeasible| infeasible.refusal())?;
        let mut rows = BTreeSet::new();
        for owner in owners.iter() {
            let mut matching = ledger.iter().filter(|row| row.id() == owner.response());
            let (Some(row), None) = (matching.next(), matching.next()) else {
                return Err(backend_module(
                    LoweringCause::PlannerInvariant,
                    "a response owner does not name exactly one validated response row".to_string(),
                ));
            };
            // The owner is entered only at its selected caller; that token
            // call is tagged with its construct occurrence. `row.
            // producer_call_origin()` is lowered inside the K specialization
            // and is not on the owner's dispatch path.
            rows.insert(GraftedSpineValidationRow::Specialized {
                owner: owner.id(),
                member: row.vis_origin(),
                expected_source: owner.selected_caller().producer_construct_origin(),
            });
        }
        // Pre-query population pin: one specialized row per response owner.
        let specialized_owners = rows
            .iter()
            .filter_map(|row| match row {
                GraftedSpineValidationRow::Specialized { owner, .. } => Some(*owner),
                GraftedSpineValidationRow::Deferred { .. } => None,
            })
            .collect::<BTreeSet<_>>();
        let specialized_rows = rows
            .iter()
            .filter(|row| matches!(row, GraftedSpineValidationRow::Specialized { .. }))
            .count();
        if specialized_rows != owners.len() || specialized_owners.len() != owners.len() {
            return Err(backend_module(
                LoweringCause::PlannerInvariant,
                format!(
                    "grafted-spine validation covers {specialized_rows} specialized rows over {} owners; \
                     the planner has {} response owners",
                    specialized_owners.len(),
                    owners.len()
                ),
            ));
        }
        rows.extend(static_transition_plan.static_response_deferred().iter().map(|row| {
            GraftedSpineValidationRow::Deferred {
                member: row.vis_origin(),
                expected_source: row.producer_call_origin(),
            }
        }));
        rows
    };
    let pending_vis_record_protocol = static_transition_plan.pending_vis_settlements.protocol.clone();
    let response_owner_settlements = static_transition_plan.pending_vis_settlements.owners.clone();
    let response_bracket_exits = static_transition_plan.pending_vis_settlements.bracket_exits.clone();
    let bracket_view = BracketSettlementControlView::from_plan(&static_transition_plan)?;
    let bracket_ledger = BracketSettlementLedger::open(&bracket_view);
    let mut compiler = Lowering {
        pending_vis_record_protocol,
        response_owner_settlements,
        response_bracket_exits,
        bracket_view,
        bracket_clause_body: None,
        bracket_ledger,
        bracket_effect_claim: None,
        continuation_claims: None,
        lowered_construct_origins: BTreeSet::new(),
        fusion_compositions: None,
        static_worker_fields: StaticWorkerFieldLedger::default(),
        // `D2f` — the preflighted ledger, moved in whole. Handed over rather
        // than rebuilt here: preflight read the plan BEFORE ownership was
        // installed, and a ledger rebuilt at this point would validate every
        // region against the population its own install already narrowed.
        fusion_claims: Some(fusion_claims),
        fused_consumer_authority: None,
        continuation_candidates: None,
        checked_call_ledger: None,
        defining_unit: None,
        body_instance: None,
        defining_emission_owner: None,
        emitting_function_owner: None,
        body_raw_owner: None,
        defining_function_id: None,
        transfer_helpers: Default::default(),
        aggregate_allocations: None,
        host_effect_seats: None,
        seed_env,
        declarations,
        grafted_spine_builder: Some(GraftedSpineControlGraphBuilder::new(
            unit_bundle.grafted_spine_scope_population(),
            grafted_spine_validation_inputs,
        )?),
        grafted_spine_graph: None,
        static_transition_plan,
        result_table: BTreeMap::new(),
        next_token: 0,
        next_recursor_frame_provenance: 0,
        next_recursor_producer_origin: 0,
        next_continuation_activation: 0,
        next_continuation_cursor: 0,
        next_invocation_return_boundary: 0,
        next_source_join: 0,
        next_source_predecessor: 0,
        live_source_continuations: 0,
        carried_suffix_reentries: 0,
        source_control_root: None,
        active_oriented_semantic_regions: 0,
        active_carried_computational_eliminations: Vec::new(),
        scalar_operand_refused: false,
        refused_scalar_join: Some(refused_scalar_join),
        native_join_plan,
        consumed_join_sites: BTreeSet::new(),
        root_terminal_authority: None,
        active_join_site: None,
        oriented_subcontinuation_plan,
        consumed_subcontinuation_frames: BTreeSet::new(),
        checked_frame_events: None,
        checked_call_token_events: None,
        active_subcontinuation_frame: None,
        recursive_call_markers: Default::default(),
        pending_recursive_call: None,
        pending_computational_ih_call: None,
        active_recursive_invocations: Vec::new(),
        next_recursive_invocation_instance: 1,
        dynamic_splice_edges: BTreeMap::new(),
        next_dynamic_splice_edge: 1,
        assumptions: BTreeSet::new(),
        unsupported: Vec::new(),
        process_object: process_mode,
        process_symbols: process_symbols.clone(),
        binder_ih_fields: binder_ih_fields.clone(),
        sealed_binder_field_trap: None,
        deferred_carried_self_resumption: None,
        #[cfg(test)]
        native_int_mutation: NATIVE_INT_LOWERING_MUTATION.with(std::cell::Cell::get),
        #[cfg(test)]
        bounded_nat_mutation: BoundedNatLoweringMutation::Exact,
        function_local: root_function_local,
    };
    let unit_bundle = &unit_bundle;
    let call_edges = &call_edges;
    let root_result = {
            // `RT-DECL-CLOSURE-PORT` `D5a` checkpoint 2, extended by
            // `RT-CONTINUATION-EDGE-DISPOSITION` `D2` — THE ONE ARTIFACT
            // LIFETIME, opened and closed HERE rather than inside any single
            // definition pass.
            //
            // **Two sibling ledgers share it since `D2`**: the claim ledger
            // opened just below, and the candidate ledger opened beside it.
            // One lifetime, not one ledger and not one equality.
            //
            // ⛔ It used to open and close inside `define_unit_bodies`, which
            // is the FIRST of the passes that declare, claim and emit causal
            // calls. Its exact-set equality therefore ran while the
            // generated-context pass had not yet had a chance to declare
            // anything, and would report a planned token absent that was about
            // to be discharged. ⇒ The defect was the *lifetime*, not the
            // equality.
            //
            // The position is the whole deliverable. Both endpoints sit in
            // this one block, around every pass that can own a causal token, so
            // the global laws are visible in a single place instead of being a
            // property a reader must reconstruct from three files. Since `D2`
            // there are two of them over two populations -- `resolved =
            // declared = planned` over the full planner set, and `discharged =
            // claimed = call_obligations` over the derived subset -- preceded
            // by the candidate ledger's totality check.
            //
            // There is deliberately no per-pass partial close and no MIRRORED
            // ledger. The candidate ledger is not a mirror: it holds a
            // different population, settled by different seats, and it exists
            // so a candidate can authorize a binding without asserting a call.
            // The passes accumulate into these two and they are checked once.
            super::units::open_continuation_claim_ledger(&mut compiler, unit_bundle)?;
            // `RT-LEXICAL-RECURSOR-CONSUMERS` `D2f` — define each fused
            // region BEFORE the ordinary bodies, and the order is forced.
            //
            // The three operations on one region are `define`, `redirect`, and
            // `take over`, and the takeover **consumes the claim**. The
            // consumer's takeover happens inside its own body, so it runs in the
            // pass below; a definition pass placed after it would find the claim
            // already spent and could not read the region's authorities at all.
            // This is therefore not a readability choice, unlike the two
            // passes further down: the affine ledger orders these two.
            //
            // Every target was forward-declared in the one up-front bundle pass,
            // so nothing here depends on a body existing yet — the fused body's
            // own calls resolve through the same declared bundle every other
            // generated `Function` uses.
            super::units::define_static_continuation_fusion_bodies(
                &mut module,
                &mut compiler,
                helpers,
                unit_bundle,
                call_edges,
            )?;
            let root_result = super::units::define_unit_bodies(
                &mut module,
                &mut compiler,
                helpers,
                unit_bundle,
                call_edges,
                staged_process_input,
            )?;
            // `D5a` checkpoint 4 step 3 — the reaching mutation for the
            // shared artifact lifetime, and it is the checkpoint-2 defect
            // itself: close after the FIRST definition pass, before any
            // generated `Function` exists.
            //
            // **It moves the COMPOSITE closeout's window.** Since `D2` this
            // call closes the candidate ledger's totality check and the claim
            // ledger's two laws together, so the mutation varies when all of
            // them are taken -- not one ledger and not one equality. Nothing
            // about any of the laws themselves moves; only the window they are
            // taken over, which is what keeps the refusal attributable to the
            // lifetime. Candidates are genuinely unsettled at that point, so
            // candidate totality is the refusal it reaches, and
            // `ced_d2_the_composite_early_close_reaches_candidate_totality_on_the_generalized_owner_domain`
            // is the control that pins it.
            #[cfg(test)]
            if d5a_route_mutation() == D5aRouteMutation::CloseLedgerAfterTheFirstPass {
                record_d5a_route_application();
                super::units::close_continuation_claim_ledger(&mut compiler)?;
                // `D7` — the relation's enforced laws close here: every event
                // maps to exactly one record, every committed pair is unique,
                // every related record is in `P`, no body is built twice, and
                // no event set is left open.
                //
                // ⚠ `image(R) ⊆ P`, deliberately not equality. `P` is a closed
                // AUTHORIZATION population: it plans a record for every
                // allocation-reachable node of every seat's tree under every
                // emission owner the seat may be lowered by, while one
                // compilation emits only the bodies it has. An unused record is
                // lawful, and requiring equality refused ordinary programs by
                // 1 to 132 records when measured.
                let _aggregate_relation =
                    super::units::close_aggregate_allocation_ledger(&mut compiler)?;
                let _effect_seats = super::units::close_host_effect_seat_ledger(&mut compiler)?;
            }
            // Stage every generated Result participant before certifying any
            // publication. A declaration or partially emitted function is not
            // a finished authority for another generated caller.
            let mut staged_result_bodies = super::units::stage_continuation_bodies(
                &mut module,
                &mut compiler,
                helpers,
                unit_bundle,
            )?;
            staged_result_bodies.extend(super::units::stage_continuation_context_bodies(
                &mut module,
                &mut compiler,
                helpers,
                unit_bundle,
                call_edges,
            )?);
            let expected_response_owners = compiler
                .static_transition_plan
                .static_response_owner_specializations()?
                .map_err(|infeasible| {
                    backend_module(LoweringCause::Fragment, format!(
                        "compile-time response specialization is infeasible at {:?}: {}",
                        infeasible.vis_origin(),
                        infeasible.reason(),
                    ))
                })?
                .len();
            let staged_response_owners = super::units::stage_static_response_owner_bodies(
                &mut module,
                &mut compiler,
                helpers,
                unit_bundle,
                call_edges,
            )?;
            if staged_response_owners.len() != expected_response_owners {
                return Err(backend_module(LoweringCause::PlannerInvariant, format!(
                    "the response-owner body population is incomplete: expected \
                     {expected_response_owners}, defined {}",
                    staged_response_owners.len(),
                )));
            }
            staged_result_bodies.extend(staged_response_owners);
            super::units::close_and_define_staged_result_bodies(
                &mut module,
                &mut compiler,
                helpers,
                staged_result_bodies,
            )?;
            compiler.finish_grafted_spine_control_graph()?;
            compiler.require_complete_join_plan_consumption()?;
            compiler.require_complete_dynamic_splice_edge_consumption()?;
            super::units::define_root_adapter(
                &mut module,
                &mut compiler,
                helpers,
                unit_bundle,
                func_id,
                process_mode,
                project_public_scalar_root,
            )?;
            compiler.recursive_call_markers.close()?;
            // Every generated `Function` that can own a causal token now exists
            // and has recorded itself, so the composite closeout runs here.
            //
            // **Composite, not one equality.** Since `D2` this seat closes the
            // candidate ledger first -- totality, then the derived
            // `DirectCall union ComposedCall` subset -- and then the claim
            // ledger's exact-set laws over TWO populations: `resolved =
            // declared = planned` over the full planner population, and
            // `discharged = claimed = call_obligations` over the derived
            // subset. The singular phrasing this replaces predates `D2` and
            // became false when the populations separated.
            //
            // ⚠ Closing right after the last definition pass and before the
            // root adapter is the tempting spot. It is closed after the adapter
            // instead: the adapter is itself a generated `Function`, and
            // closing before it would make a causal ref declared there
            // invisible to the laws rather than caught by them. It declares
            // none today — that is a fact about the adapter, not a reason to
            // narrow the window.
            //
            // `D2k-1b-i` — the conservation close sits beside the causal and
            // fused-region ledgers because it answers the same shape of
            // question: an obligation opened in one descent whose discharge can
            // only be checked once every descent is done.
            compiler.require_complete_static_worker_disposition()?;
            // Every source definition and the root adapter has now run. This
            // is representation closure, not the D0 equivalence observation.
            compiler.bracket_ledger.close()?;
            super::units::close_continuation_claim_ledger(&mut compiler)?;
            // `D2f` — the fused-region ledger's four-way closeout: ownership,
            // definition, redirect and takeover are each exactly the installed
            // population. Closed here, beside the causal ledger and after every
            // generated `Function` exists, so a region that was redirected but
            // never taken over is caught rather than shipped.
            if let Some(ledger) = compiler.fusion_claims.take() {
                ledger.close()?;
            }
            // `D7` — the relation's enforced laws close here: every event
            // maps to exactly one record, every committed pair is unique,
            // every related record is in `P`, no body is built twice, and
            // no event set is left open.
            //
            // ⚠ `image(R) ⊆ P`, deliberately not equality. `P` is a closed
            // AUTHORIZATION population: it plans a record for every
            // allocation-reachable node of every seat's tree under every
            // emission owner the seat may be lowered by, while one
            // compilation emits only the bodies it has. An unused record is
            // lawful, and requiring equality refused ordinary programs by
            // 1 to 132 records when measured.
            let _aggregate_relation =
                super::units::close_aggregate_allocation_ledger(&mut compiler)?;
            // `D7` — planned seats against consumed seats, exactly.
            let _effect_seats = super::units::close_host_effect_seat_ledger(&mut compiler)?;
            root_result
    };
    let trap_catalog = compiler.static_transition_plan.trap_catalog();
    let carrier_identity_catalog = compiler.static_transition_plan.carrier_identity_catalog()?;
    debug_assert!(compiler.sealed_binder_field_trap.is_none());
    // Existing lowering and closeout errors take precedence. Even if they all
    // succeed, a non-tail self-resumption cannot commit an artifact.
    if let Some(DeferredCarriedSelfResumption { origin: _origin, frame }) =
        compiler.deferred_carried_self_resumption.take()
    {
        return Err(unsupported(
            LoweringCause::Fragment,
            "CarriedSelfResumption",
            format!(
                "a carried induction hypothesis is used in non-tail position \
                 (pending {frame}); a jump to the active header would discard \
                 that work, and no callable recursor target exists"
            ),
        ));
    }
    let compiled = CompiledModule::from_parts(
        module,
        func_id,
        root_result.decoder,
        compiler.result_table,
        root_result.trap,
        trap_catalog,
        carrier_identity_catalog,
        true,
        compiler.assumptions,
        compiler.unsupported,
    );
    #[cfg(test)]
    scale_b_finish_emission_attempt();
    Ok(compiled)
}

// The composed machine's completed return is separate from its trampoline
// control. This inert prefix has only the ordinary product; adding another
// semantic return class is a separate protocol change, not a fallback here.
enum ComposedReturn {
    Ordinary(LoweringOperand),
}

enum ProducerTrampolineWork<'a> {
    Value {
        answer: RoutedAnswer,
        eliminators: Vec<EliminatorFrame<'a>>,
    },
    // An in-place bracket S has performed its effect. Its lexical K is lowered
    // at the trampoline's own depth, never under the producer stack, and its
    // value continues through the remaining eliminators as an ordinary answer.
    LexicalK {
        body: StaticOriginId,
        env: Vec<LoweringEnvironmentBinding>,
        eliminators: Vec<EliminatorFrame<'a>>,
    },
}

// One step either transfers the real routed answer to the next iteration or
// completes. The enum is deliberately exhaustive: there is no empty state and
// no out-parameter whose presence has to agree with an unrelated return value.
// Both payloads are boxed compiler-owned state so the wider sum does not
// inflate every recursive Rust lowering frame; neither box is emitted runtime
// state.
enum ProducerTrampolineStep<'a> {
    Continue(Box<ProducerTrampolineWork<'a>>),
    Complete(Box<ComposedReturn>),
}

impl ProducerTrampolineStep<'_> {
    fn ordinary(value: LoweringOperand) -> Self {
        Self::Complete(Box::new(ComposedReturn::Ordinary(value)))
    }
}

#[cfg(test)]
thread_local! {
    static COMPOSED_BORROWED_OPTION_SUFFIXES: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// How a handler-owned response's K is entered (CAPACITY step 7b,
/// Architect evt_182n74qc05pzk). `Body` is today's route: K's body with its
/// exact source captures. `Worker` names the capturing worker K's code is;
/// its captures are that worker's ABI and are entered only through the
/// worker's declared target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ResponseKEntry {
    Body,
    Worker {
        worker: ClosureArgumentSpecializationId,
        boundary_environment: Option<AggregateOccurrenceId>,
    },
}

impl<'a> Lowering<'a> {
    /// Seal a settlement placement read against the physical Function owner.
    /// Passing a transient record authority here is a named planner error,
    /// even when both values have the same enum type.
    pub(super) fn checked_placement_owner(
        &self,
        selected: Option<PhysicalOwner>,
    ) -> Result<Option<ContinuationEmissionOwner>, CraneliftBackendError> {
        if selected != self.emitting_function_owner {
            return Err(backend_module(LoweringCause::PlannerInvariant,
                "placement read through effect authority".to_string()));
        }
        Ok(selected.map(PhysicalOwner::emission_owner))
    }

    pub(super) fn resume_active_continuation(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        value: LoweringOperand,
        active: ActiveContinuationFrame<'_>,
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        #[cfg(test)]
        super::source::q1_record_terminal_resume(self.live_source_continuations);
        let Some((head, tail)) = active.pending.split_first() else {
            return Ok(value);
        };
        // ⭐⭐ **`RT-RECURSOR-TRANSPORT` `D2` — PROPAGATE THE BACKEDGE PROTOCOL
        // MARKER** (Architect `evt_bqg3gjwkp350`).
        //
        // `Lowered::RecursiveBackedge` is **not a value**. It says a
        // tail-recursive edge has ALREADY been emitted as a CFG jump, the
        // current block is predecessor-free, and every enclosing combinator
        // must propagate the marker rather than consume it. Handing it to the
        // outer ordinary eliminator asks a protocol token to be a constructor,
        // which is the refusal `D1` measured.
        //
        // ⛔ The guard sits HERE, before `mint_continuation_cursor`, the
        // successor `Active` frame and any eliminator work, so the
        // predecessor-free path emits no suffix block, allocation, call, claim
        // or occurrence-plan consumption. ⛔ It is deliberately NOT inside
        // `lower_computational_match_value_composed`: that consumer should not
        // hide an invalid caller handing it protocol machinery.
        //
        // ⛔ Matches `Specialized(RecursiveBackedge)` only — not `Trap`, not
        // `Carried`, not any ordinary specialized variant. A pending active
        // continuation over an ordinary value still consumes its next
        // eliminator.
        if match &value {
            LoweringOperand::Specialized(Lowered::RecursiveBackedge) => true,
            LoweringOperand::Residual(_) => false,
            LoweringOperand::Specialized(_) | LoweringOperand::Carried(_) => false,
        } {
            #[cfg(test)]
            record_rt_d2_backedge_propagation();
            return Ok(value);
        }
        let cursor = self.mint_continuation_cursor();
        let successor = EliminatorFrame::Active(ActiveContinuationFrame {
            activation: active.activation,
            cursor,
            parent: Some(&active),
            pending: tail,
            selected_ancestry: active.selected_ancestry,
            source_lineage: active.source_lineage,
            source_selected_cursor: active.source_selected_cursor,
            selected_scope: active.selected_scope,
        });
        self.lower_computational_match_value_composed(
            builder,
            RoutedAnswer::direct(value),
            &[*head, successor],
        )
    }

    /// ⛔⛔ **`AC-C4` clause 3 — a carried residual is a transferred VALUE, never
    /// a transferred callable.** So an induction-hypothesis invocation against
    /// one may not carry source arguments, and this refuses **before** any
    /// invocation segment is installed or any semantic region entered.
    ///
    /// ⭐ **The zero-argument structural IH route is the admitted carried
    /// route**, and it is the only one. A function-valued recursive field would
    /// need the residual to *be* a closure over the carrier — the durable
    /// closure lane the ruling explicitly withholds — so it stays excluded by
    /// the existing closure-transfer prohibition rather than by a new check.
    ///
    /// ⚠ **Why this is a shared associated fn and not four inline `if`s.** Each
    /// of the four residual consumers reaches its carried arm by a different
    /// route, and a refusal that drifted at one of them would be a hole with
    /// three green siblings — the shape `AC-C7` already caught once on this
    /// node. One body, one message, one place to mutate.
    ///
    /// ⚠ Takes a **count**, not a slice: the four consumers hold their argument
    /// lists in two different forms (source `RuntimeExpr`s on three routes, an
    /// already-lowered operand vector on the source-machine route), and the
    /// property is about arity in both. A slice parameter would have forced one
    /// of them to spell its own refusal.
    pub(super) fn reject_carried_residual_arguments(arguments: usize) -> Result<(), CraneliftBackendError> {
        if arguments == 0 {
            return Ok(());
        }
        Err(unsupported(LoweringCause::Fragment,
            "BoundaryCarrier",
            format!(
                "a carried recursive hypothesis is an eliminated value, not a callable, \
                 so it takes no arguments, but the call provides {arguments}"
            ),
        ))
    }

    /// `call_origin` is the origin of the `Call` occurrence `args` belong to.
    #[allow(clippy::too_many_arguments)]
    fn lower_recursor_residual_call(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        residual: &LoweringOperand,
        args: &[RuntimeExpr],
        call_origin: StaticOriginId,
        argument_env: &[LoweringEnvironmentBinding],
        saved_producer_env: &[LoweringEnvironmentBinding],
        outer_eliminators: &[EliminatorFrame<'_>],
        recursive_unit_body: Option<RecursiveUnitBodySelection>,
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        // ⭐⭐ `AC-C4` — the carried residual, taken BEFORE the specialized
        // shapes so a carried word never reaches a template probe.
        if let LoweringOperand::Carried(word) = residual {
            if let Some(body) = recursive_unit_body {
                let inputs = args
                    .iter()
                    .enumerate()
                    .map(|(position, arg)| {
                        let arg = self.child_occurrence(call_origin, 1 + position, arg)?;
                        self.lower_expr(builder, arg, argument_env)
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                // ⚠ No invocation segment is in scope on the pending-`Let`
                // resumption, so no coordinates can be supplied. The callee
                // fails closed if this body has a generated context.
                let returned = self.with_grafted_spine_call_source(call_origin, |this| {
                    this.call_selected_recursive_position_unit(
                        builder, body, None, None, |_, _, _| Ok(inputs.clone()),
                    )
                })?;
                return self.lower_computational_match_value_composed(
                    builder,
                    RoutedAnswer::direct(returned),
                    outer_eliminators,
                );
            }
            Self::reject_carried_residual_arguments(args.len())?;
            return self.lower_computational_match_value_composed(
                builder,
                RoutedAnswer::direct(LoweringOperand::Carried(*word)),
                outer_eliminators,
            );
        }
        let residual = residual.specialized_ref_at("a pending-let recursor residual")?;
        if let Lowered::BoundedNat(predecessor) = residual {
            if !args.is_empty() {
                return Err(unsupported(LoweringCause::Fragment,
                    "BoundedNat",
                    "structural Nat recursive hypothesis takes no arguments",
                ));
            }
            return self.lower_bounded_nat_computational(
                builder,
                *predecessor,
                false,
                outer_eliminators,
            );
        }
        let Lowered::Closure {
            captures,
            words: _,
            params,
            body,
            boundary_environment,
            worker,
        } = residual
        else {
            return Err(unsupported(LoweringCause::Fragment,
                "ComputationalMatch",
                "recursive constructor field is not a closure",
            ));
        };
        Self::refuse_unrouted_boundary_environment(boundary_environment.is_some())?;
        Self::refuse_unrouted_closure_worker(*worker)?;
        let mut call_env = args
            .iter()
            .enumerate()
            .map(|(position, arg)| {
                let arg = self.child_occurrence(call_origin, 1 + position, arg)?;
                self.lower_expr(builder, arg, argument_env)
                    .map(LoweringEnvironmentBinding::Value)
            })
            .collect::<Result<Vec<_>, _>>()?;
        if params.len() != call_env.len() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ComputationalMatch",
                format!(
                    "recursive field expects {} args but call provides {}",
                    params.len(),
                    call_env.len()
                ),
            ));
        }
        extend_captures(&mut call_env, captures.iter().cloned());
        call_env.extend_from_slice(saved_producer_env);
        self.lower_computational_producer_expr(
            builder,
            self.retained_body_occurrence(*body)?,
            &call_env,
            outer_eliminators,
        )
    }

    /// `static_origin` is the `ComputationalMatch` occurrence's own origin, so
    /// `scrutinee` is its child `0` and case *i*'s body is its child `1 + i`.
    #[allow(clippy::too_many_arguments)]
    fn lower_computational_match_expr(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        scrutinee: SourceOccurrence<'_>,
        cases: &[crate::RuntimeComputationalMatchCase],
        default: &RuntimeTrap,
        static_origin: StaticOriginId,
        producer_env: &[LoweringEnvironmentBinding],
        eliminator_env: &[LoweringEnvironmentBinding],
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        // `D8m` — the shared derivation. ⛔ Not re-spelled here: the checked
        // bridge must carry this exact tuple, and two spellings is how they part.
        let checked = self.checked_computational_frame(builder, cases, default)?;
        let provenance = self.mint_recursor_frame_provenance();
        self.lower_computational_producer_expr(
            builder,
            scrutinee,
            producer_env,
            &[EliminatorFrame::Computational(
                ComputationalEliminatorFrame {
                    cases,
                    default,
                    env: eliminator_env,
                    static_origin,
                    retained_scrutinee_index: None,
                    deferred_constructor_case: None,
                    provenance,
                    checked_frame_id: checked.id,
                    checked_invocation_id: checked.invocation_id,
                    checked_invocation_source: checked.invocation_source,
                    checked_invocation_depth: checked.invocation_depth,
                    answer_route: SourceComputationalAnswerRoute::DirectScrutinee,
                },
            )],
        )
    }

    /// Lowers one source occurrence as a *producer* under a stack of eliminator
    /// frames.
    ///
    /// This is the second traversal of the same source population — the one that
    /// reaches occurrences the direct descent does not — so it threads origins by
    /// exactly the same table as `lower_expr`: no guessed subset, both routes or
    /// neither.
    pub(super) fn lower_computational_producer_expr<'b>(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        occurrence: SourceOccurrence<'b>,
        producer_env: &'b [LoweringEnvironmentBinding],
        eliminators: &[EliminatorFrame<'b>],
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        #[cfg(feature = "px8-ds-test-support")]
        crate::cranelift_backend::lowering::source_body_census::note_arrival(
            "lower_computational_producer_expr",
            occurrence.static_origin,
            self.body_raw_owner,
            self.static_transition_plan.source_body_owner(occurrence.static_origin).ok(),
        );
        let mut step = self.lower_computational_producer_expr_once(
            builder,
            occurrence,
            producer_env,
            eliminators,
        )?;
        // Every exit is named by the step protocol. An ordinary public boundary
        // can extract only a completed ordinary result.
        loop {
            step = match step {
                ProducerTrampolineStep::Continue(work) => match *work {
                    ProducerTrampolineWork::Value {
                        answer,
                        eliminators,
                    } => self.lower_computational_match_value_composed_once(
                        builder,
                        answer,
                        &eliminators,
                    )?,
                    ProducerTrampolineWork::LexicalK {
                        body,
                        env,
                        eliminators,
                    } => self.lower_bracket_lexical_k(builder, body, &env, eliminators)?,
                },
                ProducerTrampolineStep::Complete(returned) => {
                    let ComposedReturn::Ordinary(value) = *returned;
                    return Ok(value);
                }
            };
        }
    }

    // Kept out of line: every nested trampoline level holds its loop frame on
    // the stack, and only a settled bracket needs the room to lower K.
    #[inline(never)]
    fn lower_bracket_lexical_k<'b>(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        body: StaticOriginId,
        env: &[LoweringEnvironmentBinding],
        eliminators: Vec<EliminatorFrame<'b>>,
    ) -> Result<ProducerTrampolineStep<'b>, CraneliftBackendError> {
        let k_body = self.retained_body_occurrence(body)?;
        // CAPACITY step 7b follow-up: the settled bracket's K root is another
        // source body, entered inline. Released before `?` so an error path
        // restores the enclosing owner too.
        let entry = SourceBodyEntry::enter(self, body)?;
        let lowered = self.lower_expr(builder, k_body, env);
        entry.release(self);
        let answer = RoutedAnswer::direct(lowered?);
        Ok(ProducerTrampolineStep::Continue(Box::new(
            ProducerTrampolineWork::Value {
                answer,
                eliminators,
            },
        )))
    }

    fn continue_composed_value<'b>(
        &mut self,
        answer: RoutedAnswer,
        eliminators: &[EliminatorFrame<'b>],
    ) -> ProducerTrampolineStep<'b> {
        ProducerTrampolineStep::Continue(Box::new(ProducerTrampolineWork::Value {
            answer,
            eliminators: eliminators.to_vec(),
        }))
    }

    /// The one route for a branch arm under an eliminator suffix. An empty
    /// suffix (the arm lowers to the branch's own join) takes the ordinary
    /// expression entry; the producer entry requires a non-empty suffix. Out
    /// of line, so each recursive branch frame holds one call.
    #[inline(never)]
    pub(super) fn lower_join_arm<'b>(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        body: SourceOccurrence<'b>,
        env: &'b [LoweringEnvironmentBinding],
        suffix: &[EliminatorFrame<'b>],
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        if suffix.is_empty() {
            self.lower_expr(builder, body, env)
        } else {
            self.lower_computational_producer_expr(builder, body, env, suffix)
        }
    }

    #[inline(never)]
    fn branch_join_plan_token(
        &self,
        origin: StaticOriginId,
        joins_once: bool,
    ) -> Result<JoinPlanToken, CraneliftBackendError> {
        if joins_once {
            self.consumed_composed_join_plan_token(origin, &[])
        } else {
            self.consumed_join_plan_token(origin)
        }
    }

    #[inline(never)]
    fn finish_planned_join_step<'b>(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        merge: cranelift_codegen::ir::Block,
        join_plan: &JoinPlanToken,
        merge_kind: Option<ScalarMergeKind>,
        join: &'static str,
        after_join: Option<&[EliminatorFrame<'b>]>,
    ) -> Result<ProducerTrampolineStep<'b>, CraneliftBackendError> {
        let joined = self.finish_planned_join(builder, merge, join_plan, merge_kind, join)?;
        Ok(self.continue_joined_step(joined, after_join))
    }

    fn continue_joined_step<'b>(
        &mut self,
        joined: LoweringOperand,
        after_join: Option<&[EliminatorFrame<'b>]>,
    ) -> ProducerTrampolineStep<'b> {
        match after_join {
            Some(suffix) if joined_value_continues(&joined) => {
                self.continue_composed_value(RoutedAnswer::direct(joined), suffix)
            }
            _ => ProducerTrampolineStep::ordinary(joined),
        }
    }

    #[deny(unreachable_patterns)]
    fn lower_computational_producer_expr_once<'b>(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        occurrence: SourceOccurrence<'b>,
        producer_env: &'b [LoweringEnvironmentBinding],
        eliminators: &[EliminatorFrame<'b>],
    ) -> Result<ProducerTrampolineStep<'b>, CraneliftBackendError> {
        let SourceOccurrence {
            expr: scrutinee,
            static_origin,
        } = occurrence;
        if eliminators.is_empty() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ComputationalMatch",
                "nested computational producer has no eliminator",
            ));
        }
        // An invocation-return frame ordinarily marks an expression boundary:
        // lower the producer by the ordinary expression machine and return its
        // value unchanged.  A checked-IH transport crossing is the one exact
        // exception.  It must reach the producer dispatcher so the destination
        // constructor can replace its escaping closure child with the
        // force-owned carrier word.
        //
        // The predicate is per producer, not per plan.  Mixed plans contain
        // ordinary invocation returns beside transport destinations, and a
        // plan-wide "has transports" test would route the ordinary producer
        // through tree decomposition (where, for example, ProcessExitStatus is
        // not a constructor scrutinee).
        if matches!(eliminators[0], EliminatorFrame::InvocationReturn(_)) {
            let producer_has_transport = match self.defining_emission_owner {
                Some(owner) => self
                    .static_transition_plan
                    .checked_ih_environment_transport_at(owner, static_origin)?
                    .is_some(),
                None => false,
            };
            #[cfg(test)]
            if let Some(owner) = self.defining_emission_owner {
                INVOCATION_RETURN_TRANSPORT_DECISIONS.with(|decisions| {
                    decisions
                        .borrow_mut()
                        .push(InvocationReturnTransportDecision {
                            owner,
                            producer: static_origin,
                            has_transport: producer_has_transport,
                        });
                });
            }
            if !producer_has_transport {
                return self
                    .lower_expr(builder, occurrence, producer_env)
                    .map(ProducerTrampolineStep::ordinary);
            }
        }
        if let EliminatorFrame::PendingLet(continuation) = eliminators[0] {
            let value = self.lower_expr(builder, occurrence, producer_env)?;
            let value = match value {
                LoweringOperand::Specialized(Lowered::RecursiveBackedge) => {
                    return Ok(ProducerTrampolineStep::ordinary(
                        LoweringOperand::Specialized(Lowered::RecursiveBackedge),
                    ));
                }
                residual @ LoweringOperand::Residual(_) => residual,
                other @ (LoweringOperand::Specialized(_) | LoweringOperand::Carried(_)) => other,
            };
            let value = match value {
                LoweringOperand::Specialized(Lowered::Trap(trap)) => {
                    return Ok(ProducerTrampolineStep::ordinary(
                        LoweringOperand::Specialized(Lowered::Trap(trap)),
                    ));
                }
                residual @ LoweringOperand::Residual(_) => residual,
                other @ (LoweringOperand::Specialized(_) | LoweringOperand::Carried(_)) => other,
            };
            let mut continuation_env = vec![LoweringEnvironmentBinding::Value(value)];
            continuation_env.extend_from_slice(continuation.env);
            return self
                .lower_recursor_residual_call(
                    builder,
                    continuation.residual,
                    continuation.args,
                    continuation.call_origin,
                    &continuation_env,
                    continuation.env,
                    &eliminators[1..],
                    continuation.recursive_unit_body,
                )
                .map(ProducerTrampolineStep::ordinary);
        }
        if let EliminatorFrame::Active(active) = eliminators[0] {
            let construct_has_transport = if matches!(scrutinee, RuntimeExpr::Construct { .. }) {
                match self.defining_emission_owner {
                    Some(owner) => self
                        .static_transition_plan
                        .checked_ih_environment_transport_at(owner, static_origin)?
                        .is_some(),
                    None => false,
                }
            } else {
                false
            };
            if !construct_has_transport
                && !matches!(
                    scrutinee,
                    RuntimeExpr::Let { .. }
                        | RuntimeExpr::Call { .. }
                        | RuntimeExpr::Match { .. }
                        | RuntimeExpr::ComputationalMatch { .. }
                        | RuntimeExpr::If { .. }
                )
            {
                let value = self.lower_expr(builder, occurrence, producer_env)?;
                return self
                    .resume_active_continuation(builder, value, active)
                    .map(ProducerTrampolineStep::ordinary);
            }
        }
        // Peel tail-position producer matches iteratively. The previous
        // recursive composition allocated one very large Rust stack frame per
        // source Match; checked host programs carry long normalization chains,
        // so the correct composed route overflowed before reaching its
        // transport. The eliminator stack is already explicit data -- retain it
        // on the heap and advance the source occurrence in a loop.
        let mut current = SourceOccurrence {
            expr: scrutinee,
            static_origin,
        };
        let mut composed_eliminators = eliminators.to_vec();
        let iterative_composition = matches!(
            self.defining_emission_owner,
            Some(ContinuationEmissionOwner::Specialization(_))
        ) && !self
            .static_transition_plan
            .checked_ih_environment_transport_source_identities()
            .is_empty();
        loop {
            if !iterative_composition {
                break;
            }
            match current.expr {
                RuntimeExpr::Match {
                    scrutinee: nested,
                    cases,
                    default,
                    borrowed_lane,
                } => {
                    let nested = self.child_occurrence(current.static_origin, 0, nested)?;
                    let producer_route = (self.process_object
                        && matches!(
                            self.defining_emission_owner,
                            Some(ContinuationEmissionOwner::Specialization(_))
                        ))
                        || requires_heterogeneous_deforestation(nested.expr)
                        || self.declaration_call_produces_deforestable_aggregate(nested.expr);
                    if !producer_route {
                        break;
                    }
                    self.enter_source_occurrence_plan(current.static_origin)?;
                    composed_eliminators.insert(
                        0,
                        EliminatorFrame::Ordinary(OrdinaryEliminatorFrame {
                            cases,
                            borrowed_lane: *borrowed_lane,
                            default,
                            env: producer_env,
                            static_origin: current.static_origin,
                            retained_scrutinee_index: None,
                            deferred_constructor_case: None,
                        }),
                    );
                    current = nested;
                }
                RuntimeExpr::ComputationalMatch {
                    scrutinee: nested,
                    cases,
                    default,
                } => {
                    self.enter_source_occurrence_plan(current.static_origin)?;
                    let checked = self.checked_computational_frame(builder, cases, default)?;
                    let provenance = self.mint_recursor_frame_provenance();
                    composed_eliminators.insert(
                        0,
                        EliminatorFrame::Computational(ComputationalEliminatorFrame {
                            cases,
                            default,
                            env: producer_env,
                            static_origin: current.static_origin,
                            retained_scrutinee_index: None,
                            deferred_constructor_case: None,
                            provenance,
                            checked_frame_id: checked.id,
                            checked_invocation_id: checked.invocation_id,
                            checked_invocation_source: checked.invocation_source,
                            checked_invocation_depth: checked.invocation_depth,
                            answer_route: SourceComputationalAnswerRoute::DirectScrutinee,
                        }),
                    );
                    current = self.child_occurrence(current.static_origin, 0, nested)?;
                }
                _ => break,
            }
        }
        let SourceOccurrence {
            expr: scrutinee,
            static_origin,
        } = current;
        let eliminators = composed_eliminators.as_slice();
        self.enter_source_occurrence_plan(static_origin)?;
        match scrutinee {
            RuntimeExpr::CheckedSubcontinuationFrame { frame_id, body } => {
                self.enter_checked_subcontinuation_frame(builder, *frame_id)?;
                let body = self.child_occurrence(static_origin, 0, body)?;
                let result = self.lower_computational_producer_expr(
                    builder,
                    body,
                    producer_env,
                    eliminators,
                );
                if self.active_subcontinuation_frame.take().is_some() {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "OrientedSubcontinuationPlanV1",
                        "checked subcontinuation marker was not consumed by its frame",
                    ));
                }
                result.map(ProducerTrampolineStep::ordinary)
            }
            RuntimeExpr::CheckedRecursiveInvocation {
                call_template_id,
                body,
                ..
            } => {
                let instance = self.enter_checked_recursive_invocation(builder, static_origin, *call_template_id, body)?;
                let body = self.child_occurrence(static_origin, 0, body)?;
                let result = self.lower_computational_producer_expr(
                    builder,
                    body,
                    producer_env,
                    eliminators,
                );
                let left = self.leave_checked_recursive_invocation(instance);
                // A failed body may still owe its call marker. Preserve its error.
                let value = result?;
                left?;
                Ok(ProducerTrampolineStep::ordinary(value))
            }
            RuntimeExpr::CheckedComputationalIHSlots { body, .. } => {
                let body = self.child_occurrence(static_origin, 0, body)?;
                self.lower_computational_producer_expr(builder, body, producer_env, eliminators)
                    .map(ProducerTrampolineStep::ordinary)
            }
            RuntimeExpr::CheckedComputationalIHInvocation {
                call_template_id,
                kind,
                binder_morphism,
                body,
                ..
            } => {
                // `D8f` — the marker's application occurrence, derived once and
                // used both to enter the marker and to lower the body, so the
                // occupancy check compares against the occurrence the lowering
                // actually visits.
                let body = self.child_occurrence(static_origin, 0, body)?;
                self.enter_checked_computational_ih_invocation(
                    *call_template_id,
                    *kind,
                    *binder_morphism,
                    body.expr,
                    static_origin,
                    body.static_origin,
                )?;
                let value = self.lower_computational_producer_expr(
                    builder,
                    body,
                    producer_env,
                    eliminators,
                )?;
                self.finish_checked_computational_ih_marker(value)
                    .map(ProducerTrampolineStep::ordinary)
            }
            RuntimeExpr::Let { value, body } => {
                self.lower_computational_producer_let(builder, static_origin, value, body, producer_env, eliminators)
            }
            RuntimeExpr::Call { callee, args } => self
                .lower_computational_producer_call(
                    builder,
                    static_origin,
                    callee,
                    args,
                    producer_env,
                    eliminators,
                )
                .map(ProducerTrampolineStep::ordinary),
            RuntimeExpr::Construct { constructor, args } => {
                self.lowered_construct_origins.insert(static_origin);
                self.function_local.lowered_construct_origins.insert(static_origin);
                if self.function_local.unselected_calls_settled
                    && self.function_local.statically_unselected_calls.iter()
                        .any(|identity| identity.producer_construct_origin() == static_origin)
                {
                    return Err(backend_module(
                        LoweringCause::PlannerInvariant,
                        "a statically unselected continuation call's producer Construct was lowered after \
                         its owner's closeout settled it".to_string(),
                    ));
                }
                self.lower_computational_producer_construct(
                    builder,
                    static_origin,
                    constructor,
                    args,
                    producer_env,
                    eliminators,
                )
            },
            RuntimeExpr::Match {
                scrutinee,
                cases: producer_cases,
                default: producer_default,
                borrowed_lane,
            } => self
                .lower_computational_producer_match(
                    builder,
                    static_origin,
                    scrutinee,
                    producer_cases,
                    *borrowed_lane,
                    producer_default,
                    producer_env,
                    eliminators,
                )
                .map(ProducerTrampolineStep::ordinary),
            RuntimeExpr::ComputationalMatch {
                scrutinee: inner_scrutinee,
                cases: inner_cases,
                default: inner_default,
            } => {
                // Fuse the inner eliminator ahead of the outer stack. Its
                // selected case body remains a producer for every outer frame;
                // no intermediate aggregate is materialized or exit-lowered.
                let mut composed = Vec::with_capacity(eliminators.len() + 1);
                let provenance = self.mint_recursor_frame_provenance();
                let checked = self.checked_computational_frame(builder, inner_cases, inner_default)?;
                composed.push(EliminatorFrame::Computational(
                    ComputationalEliminatorFrame {
                        cases: inner_cases,
                        default: inner_default,
                        env: producer_env,
                        static_origin,
                        retained_scrutinee_index: None,
                        deferred_constructor_case: None,
                        provenance,
                        checked_frame_id: checked.id,
                        checked_invocation_id: checked.invocation_id,
                        checked_invocation_source: checked.invocation_source,
                        checked_invocation_depth: checked.invocation_depth,
                        answer_route: SourceComputationalAnswerRoute::DirectScrutinee,
                    },
                ));
                composed.extend_from_slice(eliminators);
                let inner_scrutinee = self.child_occurrence(static_origin, 0, inner_scrutinee)?;
                self.lower_computational_producer_expr(
                    builder,
                    inner_scrutinee,
                    producer_env,
                    &composed,
                )
                .map(ProducerTrampolineStep::ordinary)
            }
            RuntimeExpr::If {
                scrutinee,
                then_expr,
                else_expr,
            } => {
                self.lower_computational_producer_if(builder, static_origin, scrutinee, then_expr, else_expr, producer_env, eliminators)
            }
            _ => {
                // Everything this producer dispatcher does not special-case is
                // handed to `lower_expr` **as the same occurrence**, origin
                // included — the producer-side twin of the source machine's
                // fallback arm.
                let value = self.lower_expr(
                    builder,
                    SourceOccurrence {
                        expr: scrutinee,
                        static_origin,
                    },
                    producer_env,
                )?;
                Ok(self.continue_composed_value(
                    RoutedAnswer::direct(value),
                    eliminators,
                ))
            }
        }
    }

    #[inline(never)]
    #[track_caller]
    fn lower_computational_producer_let<'b>(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        static_origin: StaticOriginId,
        value: &RuntimeExpr,
        body: &RuntimeExpr,
        producer_env: &[LoweringEnvironmentBinding],
        eliminators: &[EliminatorFrame<'b>],
    ) -> Result<ProducerTrampolineStep<'b>, CraneliftBackendError> {
        // The `Let`'s own children: value `0`, body `1`. When the body
        // is itself the `Call` below, that `Call` occurrence's origin is
        // this body child — which is what the pending-let frame carries
        // so its arguments stay positionally derivable.
        let body_origin = self
            .static_transition_plan
            .child_static_origin(static_origin, 1)?;
        if reaches_environment_computational_recursor(body, producer_env, 1) {
            if let RuntimeExpr::Call { callee, args } = body {
                if let RuntimeExpr::Var(index) = callee.as_ref() {
                    if let Some(index) = (*index as usize).checked_sub(1) {
                        let recursor = match producer_env.get(index) {
                            Some(LoweringEnvironmentBinding::Value(
                                LoweringOperand::Specialized(
                                    callee @ Lowered::ComputationalRecursorClosure { .. },
                                ),
                            )) => Some(callee),
                            Some(LoweringEnvironmentBinding::Value(
                                LoweringOperand::Residual(_),
                            )) => None,
                            Some(LoweringEnvironmentBinding::Value(
                                LoweringOperand::Specialized(_) | LoweringOperand::Carried(_),
                            )) => None,
                            Some(LoweringEnvironmentBinding::StaticWorker(_)) | None => None,
                        };
                        if let Some(callee) = recursor {
                            let (residual, boundary) = decompose_computational_recursor(
                                LoweringOperand::Specialized(callee.clone()),
                            );
                            let (activation, invocation) = boundary.expect(
                                "recursor closure carries a continuation delimiter",
                            );
                            let recursive_unit_body = invocation.recursive_unit_body;
                            let resume_cursor = invocation.resume_cursor;
                            let current =
                                active_recursor_frame(eliminators).ok_or_else(|| {
                                    unsupported(LoweringCause::PlannerInvariant,
                                        "ComputationalRecursor",
                                        "recursive invocation has no active continuation",
                                    )
                                })?;
                            let _resume = find_continuation_cursor(current, resume_cursor)
                                .ok_or_else(|| {
                                    unsupported(LoweringCause::PlannerInvariant,
                                        "ComputationalRecursor",
                                        "recursive invocation cursor is not active",
                                    )
                                })?;
                            if !recursor_invocation_is_checked(&invocation) {
                                validate_recursor_invocation_segment(&invocation)?;
                            }
                            let dynamic_splice_edges =
                                self.take_dynamic_splice_edges(&invocation)?;
                            let installed = compose_oriented_subcontinuation(
                                self.oriented_subcontinuation_plan.as_ref(),
                                self.active_recursive_invocations.last().copied(),
                                activation,
                                invocation,
                                dynamic_splice_edges,
                            )?;
                            let frames = installed_oriented_eliminator_frames(&installed);
                            let mut composed = Vec::with_capacity(frames.len() + 2);
                            composed.push(EliminatorFrame::PendingLet(
                                PendingLetContinuationFrame {
                                    residual: &residual,
                                    args,
                                    call_origin: body_origin,
                                    env: producer_env,
                                    recursive_unit_body,
                                },
                            ));
                            composed.extend(frames);
                            composed.push(EliminatorFrame::InvocationReturn(self.mint_invocation_return_boundary()));
                            self.enter_oriented_semantic_region(installed.checked);
                            let value = self.child_occurrence(static_origin, 0, value)?;
                            let returned = self.lower_computational_producer_expr(
                                builder,
                                value,
                                producer_env,
                                &composed,
                            );
                            self.leave_oriented_semantic_region(installed.checked);
                            let returned = returned?;
                            return Ok(self.continue_composed_value(
                                RoutedAnswer::direct(returned),
                                eliminators,
                            ));
                        }
                    }
                }
            }
        }
        let value_occurrence = self.child_occurrence(static_origin, 0, value)?;
        let body_occurrence = SourceOccurrence {
            expr: body,
            static_origin: body_origin,
        };
        let value = self.lower_expr(builder, value_occurrence, producer_env)?;
        let value = match value {
            LoweringOperand::Specialized(Lowered::Trap(trap)) => {
                return Ok(ProducerTrampolineStep::ordinary(
                    LoweringOperand::Specialized(Lowered::Trap(trap)),
                ));
            }
            residual @ LoweringOperand::Residual(_) => residual,
            other @ (LoweringOperand::Specialized(_) | LoweringOperand::Carried(_)) => other,
        };
        let mut body_env = vec![LoweringEnvironmentBinding::Value(value)];
        body_env.extend_from_slice(producer_env);
        self.lower_computational_producer_expr(
            builder,
            body_occurrence,
            &body_env,
            eliminators,
        )
        .map(ProducerTrampolineStep::ordinary)
    }

    #[inline(never)]
    #[track_caller]
    fn lower_computational_producer_if<'b>(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        static_origin: StaticOriginId,
        scrutinee: &RuntimeExpr,
        then_expr: &RuntimeExpr,
        else_expr: &RuntimeExpr,
        producer_env: &[LoweringEnvironmentBinding],
        eliminators: &[EliminatorFrame<'b>],
    ) -> Result<ProducerTrampolineStep<'b>, CraneliftBackendError> {
        let scrutinee = self.child_occurrence(static_origin, 0, scrutinee)?;
        let then_expr = self.child_occurrence(static_origin, 1, then_expr)?;
        let else_expr = self.child_occurrence(static_origin, 2, else_expr)?;
        let selected = self.lower_expr(builder, scrutinee, producer_env)?;
        let (value, known) = match MatchScrutinee::classify(selected) {
            MatchScrutinee::Bool { value, known } => (value, known),
            MatchScrutinee::Carried(_)
            | MatchScrutinee::Residual(_)
            | MatchScrutinee::RecursiveBackedge
            | MatchScrutinee::HostResult { .. }
            | MatchScrutinee::BorrowedOption { .. }
            | MatchScrutinee::BorrowedNativeValue { .. }
            | MatchScrutinee::DynamicConstructor(_)
            | MatchScrutinee::BoundedNat(_)
            | MatchScrutinee::StructuralNat(_)
            | MatchScrutinee::ProcessExitStatus { .. }
            | MatchScrutinee::Constructor { .. }
            | MatchScrutinee::Opaque(_) => return Err(unsupported(LoweringCause::Fragment,
                "ComputationalMatch",
                "tree-producing If scrutinee is not Bool",
            )),
        };
        if let Some(known) = known {
            let unselected = if known { else_expr } else { then_expr };
            self.disposition_statically_unselected_source_subtree(
                unselected.static_origin,
                super::joins::UnselectedRootSeat::KnownBoolIf,
            )?;
            return self
                .lower_computational_producer_expr(
                    builder,
                    if known { then_expr } else { else_expr },
                    producer_env,
                    eliminators,
                )
                .map(ProducerTrampolineStep::ordinary);
        }
        let (arm_suffix, after_join) = self.join_once_suffix(static_origin, eliminators);
        let join_plan = self.branch_join_plan_token(static_origin, after_join.is_some())?;
        let then_block = builder.create_block();
        let else_block = builder.create_block();
        let merge = join_plan
            .has_continuing_predecessor
            .then(|| builder.create_block());
        if let Some(merge) = merge {
            self.append_planned_join_params(builder, merge, &join_plan);
        }
        builder.ins().brif(value, then_block, &[], else_block, &[]);
        let mut merge_kind = None;
        let mut terminal_trap = None;
        for (block, branch) in [(then_block, then_expr), (else_block, else_expr)] {
            builder.switch_to_block(block);
            let lowered = self.lower_join_arm(builder, branch, producer_env, arm_suffix)?;
            match &lowered {
                LoweringOperand::Specialized(Lowered::Trap(trap)) => {
                    terminal_trap.get_or_insert_with(|| trap.clone());
                }
                LoweringOperand::Residual(_) => {}
                LoweringOperand::Specialized(_) | LoweringOperand::Carried(_) => {}
            }
            if self.seal_source_trap_branch(builder, &lowered)? {
                continue;
            }
            let merge = merge.ok_or_else(|| {
                backend_module(LoweringCause::PlannerInvariant,
                    "join plan omitted a producer If merge despite a continuing \
                     predecessor"
                        .to_string(),
                )
            })?;
            self.jump_planned_join_arm(
                builder,
                merge,
                &join_plan,
                branch.static_origin,
                lowered,
                &mut merge_kind,
                "ComputationalMatch",
            )?;
        }
        let Some(merge) = merge else {
            let unreachable = builder.create_block();
            builder.switch_to_block(unreachable);
            let trap = terminal_trap.ok_or_else(|| {
                backend_module(LoweringCause::PlannerInvariant,
                    "producer If join omitted both a continuing predecessor and a \
                     source trap"
                        .to_string(),
                )
            })?;
            return Ok(ProducerTrampolineStep::ordinary(
                LoweringOperand::Specialized(Lowered::Trap(trap)),
            ));
        };
        self.finish_planned_join_step(
            builder,
            merge,
            &join_plan,
            merge_kind,
            "ComputationalMatch",
            after_join,
        )
    }

    /// **`RT-LEXICAL-RECURSOR-CONSUMERS` `D2f` — take over the fused region
    /// whose suffix sits at `continuation_origin`, if this body owns one.**
    ///
    /// `Ok(None)` is the ordinary answer and means exactly *"no installed fused
    /// region names this occurrence as its suffix"* — it is the common path on
    /// every compile, and the caller must go on to eliminate normally.
    ///
    /// **Selected by the occurrence AND the unit being defined**, both
    /// supplied rather than searched. The consumer's identity is what stops a
    /// fused region installed for one unit from being taken over inside another
    /// that happens to share a continuation origin.
    pub(super) fn take_fused_region_at(
        &mut self,
        continuation_origin: StaticOriginId,
    ) -> Result<Option<StaticContinuationFusionId>, CraneliftBackendError> {
        let Some(defining) = self.defining_unit else {
            return Ok(None);
        };
        // ---- `RT-LEXICAL-R3-FUSION-EMITTER` `D3` — A REGION DOES NOT TAKE
        // ---- ITSELF OVER, and without this it does.
        //
        // The selection below keys on `consumer_owner`, and the fused body
        // lowers the consumer's suffix under the consumer's identity — that is
        // `D1`, working as designed. So inside the fused function the region's
        // own suffix presents as an eligible takeover of the region it is
        // *currently defining*, and the claim is spent there.
        //
        // MEASURED, armed, before this guard existed: the takeover fired with
        // `defining_unit = consumer`, `seat = StaticOriginId(37)`,
        // `continuation_origin = StaticOriginId(10)` during
        // `define_static_continuation_fusion_bodies`, which runs BEFORE
        // `define_unit_bodies`. By the time the consumer's own unit was
        // defined the claim was gone, `redirect_fused_producer_invocations`
        // inserted nothing, and the seat refused with *"retained body
        // StaticOriginId(37) has no graph-derived call target in this unit"*.
        // The seat named by that refusal is the claim's own seat, which is what
        // ties the two halves together.
        //
        // **The existing guard could not see this.** Its doc says the consumer
        // identity is what stops a region *"being taken over inside another
        // unit that happens to share a continuation origin"* — a rule about a
        // DIFFERENT unit. The fused body is not a different unit; it is the same
        // consumer identity in a second function, which is precisely the case
        // the ownership check cannot distinguish.
        //
        // Keyed on the region, never on "am I in a fused body": `D1`'s
        // `fused_consumer_authority` names the one `continuation_origin` this
        // body is defining. A different region's suffix reached from inside this
        // one is still eligible, and still takes over.
        if self
            .fused_consumer_authority
            .is_some_and(|(origin, _)| origin == continuation_origin)
        {
            return Ok(None);
        }
        let Some(ledger) = self.fusion_claims.as_ref() else {
            return Ok(None);
        };
        let mut matched = ledger.planned().iter().copied().filter(|fusion| {
            ledger.claim(*fusion).is_some_and(|claim| {
                claim.continuation_origin() == continuation_origin
                    && claim.consumer_defining_unit() == defining
            })
        });
        let Some(fusion) = matched.next() else {
            return Ok(None);
        };
        if matched.next().is_some() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticContinuationFusion",
                "two installed fused regions claim one consumer continuation occurrence in one \
                 unit, so which suffix this seat hands over is undetermined",
            ));
        }
        let seat = ledger
            .claim(fusion)
            .expect("the claim was present at the filter above")
            .seat();
        let ledger = self
            .fusion_claims
            .as_mut()
            .expect("the ledger was present at the borrow above");
        ledger.consume(fusion, seat)?;
        Ok(Some(fusion))
    }

    /// **`RT-LEXICAL-RECURSOR-CONSUMERS` `D2f` — the fused region's body: the
    /// producer's tree-producing form consumed by the consumer's eliminator, in
    /// one pass.**
    ///
    /// This is a **seat**, not a mechanism: it assembles the consumer's own
    /// eliminator frame from that consumer's occurrence and hands it to the
    /// producer dispatcher. Nothing here selects a case, reads a constructor
    /// template, or decides a route — each already has exactly one authority, and
    /// a second copy on the fusion path is how the fused body would come to
    /// disagree with the unfused one it must match.
    ///
    /// **The dispatcher is entered with the eliminator ALREADY on the stack.**
    /// Lowering the producer to a value first and eliminating after is the shape
    /// this replaces: it materializes the in-flight activation the producer has
    /// no value representation for, and refuses with the producer's own
    /// `"names an in-flight activation"` — the exact refusal the fusion exists to
    /// remove.
    ///
    /// `answer_route` is `DirectScrutinee`, like every construction site that
    /// is not `SourceContinuation::ComputationalMatchScrutinee`. The producer's
    /// result reaches this eliminator inside one frame, not as a checked answer
    /// returned across a specialization boundary, so raising the route would
    /// claim a check no call performed.
    ///
    /// **This seat switches no authority.** The caller holds one ambient
    /// authority across the whole call, so the consumer's case bodies below are
    /// lowered under whatever the caller bound — today the *producer's*. The
    /// per-body switch is excluded, later Architect-ruled wiring; if it lands it
    /// belongs to the caller's bind, not here.
    pub(super) fn lower_fused_producer_through_suffix(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        producer: SourceOccurrence<'a>,
        continuation_origin: StaticOriginId,
        checked_frame_id: u64,
        cases: &[crate::RuntimeComputationalMatchCase],
        default: &RuntimeTrap,
        parameters: &[LoweringEnvironmentBinding],
        captures: &[LoweringEnvironmentBinding],
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        let provenance = self.mint_recursor_frame_provenance();
        // ── `RT-LEXICAL-R3-FUSION-EMITTER` `D2` — THE FUSION-SPECIFIC
        //    CHECKED-FRAME ADOPTION, at the same interior seam as `D1` ──
        //
        // The fused function already opens its own fresh
        // `CheckedFrameFunctionScope`, so `active_subcontinuation_frame` is
        // `None` here and the suffix would otherwise lower **unchecked** — the
        // consumer's marker was crossed in the consumer's own body, which this
        // function is not.
        //
        // ⇒ Re-enter the frame identity **the claim was preflighted against**,
        // locally, so the ordinary checked consumer below consumes it here.
        // Nothing is re-homed: the marker is not moved out of the consumer's
        // source, and no new frame is minted. This is a local re-entry of an
        // identity that already exists on the claim's checked transport, which
        // is itself a member of the complete key the claim's identity came from.
        //
        // **The consumer is the EXISTING one.** `checked_computational_frame`
        // below is the same call every checked computational match makes, and
        // it validates the frame against the transported plan's fingerprint. A
        // fused body that entered a frame the plan does not agree with is
        // refused there, by machinery this deliberately does not duplicate.
        //
        // The scope's `close` still requires the frame to have been consumed:
        // if the suffix somehow did not consume it, the fused body ends with a
        // marker active and is refused rather than silently emitting.
        self.enter_checked_subcontinuation_frame(builder, checked_frame_id)?;
        let checked = self.checked_computational_frame(builder, cases, default)?;
        // ---- `RT-LEXICAL-R3-FUSION-EMITTER` `D3` — THE SPLICE CAPABILITY IS
        // ---- RETIRED HERE, NOT RE-SEATED. Architect `evt_6bm54j10w1n88`.
        //
        // It was minted for a dynamic invocation segment this mechanism does not
        // build. MEASURED on both armed roots before the ruling: issued on the
        // Outer/fused frame (continuation origin 10 / 6) with
        // `checked_invocation_source = None` and depth zero; the only local
        // composition is the Inner one, under frame 25 / 21; and no
        // `make_computational_recursor` occurs after the Inner result. No
        // dynamic segment exists that could lawfully present or consume it.
        //
        // Consuming it at fusion close to green the assertion, or moving it to
        // the Inner call seat, each manufactures a receipt for an event that did
        // not occur. Neither was done.
        let frame = ComputationalEliminatorFrame {
            cases,
            default,
            env: captures,
            static_origin: continuation_origin,
            retained_scrutinee_index: None,
            deferred_constructor_case: None,
            provenance,
            checked_frame_id: checked.id,
            checked_invocation_id: checked.invocation_id,
            checked_invocation_source: checked.invocation_source,
            checked_invocation_depth: checked.invocation_depth,
            answer_route: SourceComputationalAnswerRoute::DirectScrutinee,
        };
        let lowered = self.lower_computational_producer_expr(
            builder,
            producer,
            parameters,
            &[EliminatorFrame::Computational(frame)],
        );
        // The descent's own result IS the fused body's result. There is no
        // capability scope to close: the outstanding-capability closeout was
        // retired with the capability itself, and reinstating either half would
        // reinstate an obligation nothing in this mechanism can discharge.
        lowered
    }

    pub(super) fn lower_computational_match_value_composed<'b>(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        scrutinee: RoutedAnswer,
        eliminators: &[EliminatorFrame<'b>],
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        let mut step = ProducerTrampolineStep::Continue(Box::new(ProducerTrampolineWork::Value {
            answer: scrutinee,
            eliminators: eliminators.to_vec(),
        }));
        // Continue owns the next routed answer; Complete is the only public
        // return. No operand is cloned to keep these two states in agreement.
        loop {
            step = match step {
                ProducerTrampolineStep::Continue(work) => match *work {
                    ProducerTrampolineWork::Value {
                        answer,
                        eliminators,
                    } => self.lower_computational_match_value_composed_once(
                        builder,
                        answer,
                        &eliminators,
                    )?,
                    ProducerTrampolineWork::LexicalK {
                        body,
                        env,
                        eliminators,
                    } => self.lower_bracket_lexical_k(builder, body, &env, eliminators)?,
                },
                ProducerTrampolineStep::Complete(returned) => {
                    let ComposedReturn::Ordinary(value) = *returned;
                    return Ok(value);
                }
            };
        }
    }

    #[deny(unreachable_patterns)]
    fn lower_computational_match_value_composed_once<'b>(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        scrutinee: RoutedAnswer,
        eliminators: &[EliminatorFrame<'b>],
    ) -> Result<ProducerTrampolineStep<'b>, CraneliftBackendError> {
        self.require_bracket_clause_on_stack(eliminators, None)?;
        // ---- `RT-LEXICAL-R3-FUSION-EMITTER` `D3` — THE ANSWER DISPOSITION,
        // ---- processed BEFORE phase classification and head selection.
        // ---- Architect `evt_43ng4f578mdvv`.
        //
        // ⛔ Exhaustive over the role axis with no wildcard: `Scrutinee` falls
        // through to the unchanged ordinary path below, and a future third role
        // must be a compile error here rather than silently taking it.
        //
        // ⛔ **The operand is not touched.** Same value, same phase, same route
        // — a `Specialized` answer stays specialized. What this does is remove
        // the ONE frame the producer already discharged and hand the value on;
        // converting the phase would be a different mechanism and is exactly
        // what the ruling forbids.
        match scrutinee.role {
            EliminatorRole::Scrutinee => {}
            EliminatorRole::AnswerAfterComputationalFrame {
                continuation_origin,
            } => {
                // The exact head is RE-CHECKED here, against the actual stack,
                // rather than trusted from the issuer. The composition seat
                // closed it too; this is the consumption-side dual, and it is
                // the one that sees the stack as it actually stands at delivery.
                let Some(EliminatorFrame::Computational(head)) = eliminators.first() else {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "StaticContinuationFusion",
                        "a composed answer was delivered with no computational frame at the head \
                         of the eliminator stack, so the frame it claims to have discharged is \
                         not the one waiting for it",
                    ));
                };
                if head.static_origin != continuation_origin {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "StaticContinuationFusion",
                        format!(
                            "a composed answer names discharged continuation {continuation_origin:?} \
                             while the eliminator stack's head is {:?}; discharging a frame that \
                             is not the head would leave the real head expecting a scrutinee it \
                             never receives",
                            head.static_origin
                        ),
                    ));
                }
                // EXACTLY ONE frame is removed. Not zero -- the producer already
                // ran it -- and not two, which would discharge a frame nobody
                // answered for.
                let remaining = &eliminators[1..];
                let cleared = RoutedAnswer {
                    value: scrutinee.value,
                    route: scrutinee.route,
                    role: EliminatorRole::Scrutinee,
                };
                return Ok(if remaining.is_empty() {
                    ProducerTrampolineStep::ordinary(cleared.value)
                } else {
                    self.continue_composed_value(cleared, remaining)
                });
            }
        }
        let incoming_route = scrutinee.route;
        let scrutinee = scrutinee.value;
        let Some(eliminator) = eliminators.first().copied() else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ComputationalMatch",
                "nested computational producer has no eliminator",
            ));
        };
        match eliminator {
            EliminatorFrame::Computational(frame) => {
                self.enter_source_occurrence_plan(frame.static_origin)?;
            }
            EliminatorFrame::Ordinary(frame) => {
                self.enter_source_occurrence_plan(frame.static_origin)?;
            }
            EliminatorFrame::PendingLet(_)
            | EliminatorFrame::InvocationReturn(_)
            | EliminatorFrame::Active(_) => {}
        }
        // ⭐ The forwarding arm comes FIRST and stays phase-preserving: an
        // invocation return hands the operand straight back, so a `Carried`
        // survives it untouched. Only the composition path below reads a
        // compile-time template, so only that path takes the boundary.
        if matches!(eliminator, EliminatorFrame::InvocationReturn(_)) {
            return Ok(ProducerTrampolineStep::ordinary(scrutinee));
        }
        #[cfg(test)]
        let trace = |owner, kind| d5a_trace(format!(
            "RT-D2 E COMPOSED-CONSUMER owner={:?} actual_kind={} eliminators={:?}",
            owner,
            kind,
            eliminators
                .iter()
                .map(|frame| match frame {
                    EliminatorFrame::Computational(f) => ("Computational", Some(f.static_origin)),
                    EliminatorFrame::Ordinary(f) => ("Ordinary", Some(f.static_origin)),
                    EliminatorFrame::PendingLet(_) => ("PendingLet", None),
                    EliminatorFrame::InvocationReturn(_) => ("InvocationReturn", None),
                    EliminatorFrame::Active(_) => ("Active", None),
                })
                .collect::<Vec<_>>(),
        ));
        let lower_carrier = |this: &mut Self, builder: &mut FunctionBuilder<'_>, word: CarriedBoundaryWord| {
            match eliminator {
                EliminatorFrame::Computational(mut frame) => {
                    // `D6a` -- the predecessor's route RAISES the frame's, and
                    // never lowers it. The frame's own field stays the
                    // recursor-layer producer's authority; this is the call-result
                    // producer's, and the two join.
                    let frame_field = frame.answer_route;
                    frame.answer_route = RoutedAnswer {
                        value: LoweringOperand::Carried(word),
                        route: incoming_route,
                        role: EliminatorRole::Scrutinee,
                    }
                    .raise(frame.answer_route);
                    #[cfg(test)]
                    if d6a_route_mutation() == D6aRouteMutation::OverwriteIncomingWithFrameField {
                        record_d6a_route_application();
                        frame.answer_route = frame_field;
                    }
                    #[cfg(test)]
                    record_d6a_route_event(D6aRouteEvent::ConsumerRoute {
                        seat: D6aConsumerSeat::Composed,
                        static_origin: frame.static_origin,
                        incoming: incoming_route,
                        frame_field,
                        joined: frame.answer_route,
                    });
                    let remaining = &eliminators[1..];
                    let mut returned_from_unit = false;
                    let result = this.lower_carried_computational_match(
                        builder, word, frame, remaining, &[], CarriedSelfResumption::Composed,
                        &mut returned_from_unit,
                    )?;
                    Ok(if returned_from_unit && !remaining.is_empty() {
                        this.continue_composed_value(RoutedAnswer::direct(result), remaining)
                    } else {
                        ProducerTrampolineStep::ordinary(result)
                    })
                }
                // ── RT-PRODUCER-MATCH-PORT `D2` — THE CELL IS NOW LIVE ──────
                //
                // This arm used to refuse, on the reasoning that "a deforestable
                // producer is by construction one whose shape was read at compile
                // time, so a carried scrutinee cannot arrive here from today's
                // corpus". **That premise is false now, and `RT-SEED-CALL-PORT`
                // `D3` is what falsified it.** `requires_heterogeneous_
                // deforestation` classifies on the SOURCE shape -- a `Call`
                // producing a `Construct` is deforestable -- while the callee is
                // now lowered as a separately owned unit whose result crosses as
                // a carried word. Both are true at once, which the old comment
                // took to be impossible.
                //
                // The port is a delegation, not a new transport: the elimination
                // is `Self::lower_carried_match`, the same one the direct
                // `RuntimeExpr::Match` route uses at its own carried arm. The
                // producer-call scrutinee becomes a separately owned unit and its
                // typed result crosses that boundary into these cases.
                //
                // Three pieces of frame state this delegation CANNOT express are
                // refused rather than dropped. `lower_carried_match` takes cases,
                // default, origin and env and nothing else, so a frame carrying
                // more is not something this port has ported -- and silently
                // discarding it would be an unsound accept, not a narrower one.
                EliminatorFrame::Ordinary(frame) => {
                    if let Some(index) = frame.retained_scrutinee_index {
                        return Err(unsupported(LoweringCause::PlannerInvariant,
                            "BoundaryCarrier",
                            format!(
                                "a carried producer-call scrutinee reached an ordinary \
                                 eliminator that retains its scrutinee at binder {index}; the \
                                 carried elimination has no slot for a retained scrutinee, so \
                                 this shape is not ported"
                            ),
                        ));
                    }
                    if frame.deferred_constructor_case.is_some() {
                        return Err(unsupported(LoweringCause::PlannerInvariant,
                            "BoundaryCarrier",
                            "a carried producer-call scrutinee reached an ordinary eliminator \
                             carrying a deferred constructor case, whose fields are selected \
                             from a compile-time shape the carrier does not have",
                        ));
                    }
                    // **`RT-CARRIED-ORDINARY-COMPOSITION` `D2` — CONTINUE THE
                    // SUFFIX INSTEAD OF REFUSING IT.**
                    //
                    // The carried elimination consumes exactly one frame, which
                    // is why a composed suffix behind it used to refuse rather
                    // than be dropped. It does not need to express the suffix:
                    // it RETURNS a `LoweringOperand`, so the suffix is continued
                    // by composing that returned value against the remaining
                    // eliminators and re-entering this same consumer -- the
                    // shape the specialized path already uses.
                    //
                    // The carried Match lowers each selected case body beneath
                    // the remaining producer stack. Applying the suffix only
                    // after standalone case lowering is too late: a raw closure
                    // in the case body would already have crossed.
                    let suffix = &eliminators[1..];
                    #[cfg(test)]
                    if !suffix.is_empty() {
                        COC_D2_SUFFIX_ARRIVALS.with(|count| count.set(count.get() + 1));
                    }
                    // `D3`'s mutation, placed AFTER the denominator above and
                    // deliberately not folded into it: a suppressed run must
                    // still show the arm was reached, or a zero continuation
                    // count would be an artifact of the mutation rather than a
                    // measurement.
                    #[cfg(test)]
                    if !suffix.is_empty() && coc_d2_suppress_continuation() {
                        return Err(unsupported(LoweringCause::PlannerInvariant,
                            "BoundaryCarrier",
                            "a carried producer-call scrutinee reached an ordinary eliminator \
                             with further composed eliminators behind it; the carried \
                             elimination consumes exactly one frame, so the remainder would be \
                             silently dropped",
                        ));
                    }
                    // ⇒ Fail closed past a bounded re-entry depth. See the field's
                    // own comment for why the lexicographic measure is stated but
                    // NOT relied on: every measured member has a suffix of length
                    // one, so depth two is unexercised, and this node does not
                    // ship a termination argument whose only witness is an
                    // argument.
                    if !suffix.is_empty() {
                        this.carried_suffix_reentries += 1;
                        if this.carried_suffix_reentries > CARRIED_SUFFIX_REENTRY_LIMIT {
                            this.carried_suffix_reentries -= 1;
                            return Err(unsupported(LoweringCause::Capacity,
                                "BoundaryCarrier",
                                "a carried ordinary elimination's composed suffix exceeded the                                  bounded re-entry depth; the continuation is refused rather than                                  recursing without a measured bound",
                            ));
                        }
                    }
                    #[cfg(test)]
                    PRODUCER_MATCH_UNIT_PORTS.with(|calls| calls.set(calls.get() + 1));
                    let eliminated = this.lower_carried_match(
                        builder,
                        word,
                        frame.cases,
                        frame.borrowed_lane,
                        frame.default,
                        frame.static_origin,
                        frame.env,
                        Some(suffix),
                    );
                    #[cfg(test)]
                    if !suffix.is_empty() && eliminated.is_ok() {
                        COC_D2_SUFFIX_CONTINUATIONS.with(|count| count.set(count.get() + 1));
                    }
                    if !suffix.is_empty() {
                        this.carried_suffix_reentries -= 1;
                    }
                    eliminated.map(ProducerTrampolineStep::ordinary)
                }
                // **`RT-CARRIED-CONTINUATION-RESUME` `D2` — ROUTE THE ACTIVE
                // FRAME TO THE EXISTING RESUME, WHICH IS PHASE-AGNOSTIC.**
                //
                // This arm used to refuse both continuation variants together.
                // The refusal was right about `PendingLet` and wrong about
                // `Active`, and the difference is the operand's PHASE rather
                // than the frame: `D1` measured these same two programs reaching
                // this same frame at this same seat with a `Specialized` operand
                // and passing. Only the phase moves.
                //
                // `resume_active_continuation` takes a `LoweringOperand`, not a
                // `Lowered` -- so a carried value is expressible at that entry
                // point by its signature, not by inference. It is also what the
                // specialized path already does for an `Active` frame, at two
                // landed sites. This mirrors a landed route rather than adding a
                // transport.
                EliminatorFrame::Active(active) => {
                    #[cfg(test)]
                    CCR_D2_ACTIVE_ARRIVALS.with(|count| count.set(count.get() + 1));
                    // Fail closed on a shape nothing has exhibited, exactly as
                    // the carried `Ordinary` arm above already does and for the
                    // same reason: the resume consumes the frame's OWN pending
                    // suffix, so composed eliminators behind it would be dropped
                    // silently. `D1` measured zero remaining eliminators on both
                    // members of this population, so this refuses only shapes
                    // outside what was measured.
                    if !eliminators[1..].is_empty() {
                        return Err(unsupported(LoweringCause::PlannerInvariant,
                            "BoundaryCarrier",
                            "a carried scrutinee reached an active continuation frame with \
                             further composed eliminators behind it; the resume consumes the \
                             frame's own pending suffix, so the remainder would be silently \
                             dropped",
                        ));
                    }
                    #[cfg(test)]
                    if ccr_d2_suppress_active_route() {
                        return Err(unsupported(LoweringCause::PlannerInvariant,
                            "BoundaryCarrier",
                            "a carried scrutinee reached a continuation frame that resumes a \
                             compile-time value rather than eliminating one",
                        ));
                    }
                    #[cfg(test)]
                    CCR_D2_ACTIVE_ROUTES.with(|count| count.set(count.get() + 1));
                    this.resume_active_continuation(builder, LoweringOperand::Carried(word), active)
                        .map(ProducerTrampolineStep::ordinary)
                }
                // `PendingLet` keeps the original refusal verbatim. `D1` measured
                // its population EMPTY at this base -- zero arrivals in either
                // phase across the whole lib suite -- and the specialized path
                // through this same function carries a landed
                // `unreachable!("pending Let continuations are consumed before
                // value composition")` saying the same thing for a stated reason.
                //
                // That is a fact about THIS TREE, not a property: the arm stays
                // fail-closed precisely because an empty population is not proof
                // of permanent unreachability, and building a mechanism here
                // would be a proof over nothing.
                EliminatorFrame::PendingLet(_) => Err(unsupported(LoweringCause::PlannerInvariant,
                    "BoundaryCarrier",
                    "a carried scrutinee reached a continuation frame that resumes a \
                     compile-time value rather than eliminating one",
                )),
                // Answered above, before this match; spelled so the frame set
                // stays wildcard-free.
                EliminatorFrame::InvocationReturn(_) => Ok(ProducerTrampolineStep::ordinary(
                    LoweringOperand::Carried(word),
                )),
            }
        };
        let (constructor, synthesized_identity, occurrence, args) = match MatchScrutinee::classify(scrutinee) {
            MatchScrutinee::Carried(word) => return lower_carrier(self, builder, word),
            operand @ MatchScrutinee::Residual(residual) => {
                if matches!(eliminator, EliminatorFrame::Ordinary(_)) {
                    let word = self.decode_residual_child(builder, residual)?;
                    return lower_carrier(self, builder, word);
                }
                operand.into_operand().specialized_at("a composed computational-match scrutinee")?;
                unreachable!("a residual is never specialized")
            }
            MatchScrutinee::HostResult {
                success,
                error,
                ok,
                err_constructor,
                ok_constructor,
            } => {
                let EliminatorFrame::Ordinary(frame) = eliminator else {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ComputationalMatch",
                        "a specialized host result reached a non-ordinary composed eliminator",
                    ));
                };
                let remaining = &eliminators[1..];
                let (arm_suffix, after_join) =
                    self.join_once_suffix(frame.static_origin, remaining);
                let join_plan =
                    self.consumed_composed_join_plan_token(frame.static_origin, arm_suffix)?;
                let ok_block = builder.create_block();
                let err_block = builder.create_block();
                let merge = join_plan
                    .has_continuing_predecessor
                    .then(|| builder.create_block());
                if let Some(merge) = merge {
                    self.append_planned_join_params(builder, merge, &join_plan);
                }
                builder.ins().brif(success, ok_block, &[], err_block, &[]);
                let mut merge_kind = None;
                for (block, constructor, payload) in [
                    (ok_block, ok_constructor.as_str(), *ok),
                    (err_block, err_constructor.as_str(), *error),
                ] {
                    builder.switch_to_block(block);
                    let lowered = if let Some((index, case)) =
                        dynamic_host_result_producer_case(frame.cases, constructor)?
                    {
                        let case_env = env_with([payload], frame.env);
                        let body = self.case_body_occurrence(frame.static_origin, index, &case.body)?;
                        self.lower_join_arm(builder, body, &case_env, arm_suffix)?
                    } else {
                        LoweringOperand::Specialized(Lowered::Trap(frame.default.clone()))
                    };
                    if self.seal_source_trap_branch(builder, &lowered)? {
                        continue;
                    }
                    let merge = merge.ok_or_else(|| {
                        backend_module(LoweringCause::PlannerInvariant,
                            "join plan omitted a composed HostResult Match merge despite a continuing predecessor"
                                .to_string(),
                        )
                    })?;
                    self.jump_planned_join_arm(
                        builder,
                        merge,
                        &join_plan,
                        frame.static_origin,
                        lowered,
                        &mut merge_kind,
                        "ComputationalMatch",
                    )?;
                }
                let Some(merge) = merge else {
                    let unreachable = builder.create_block();
                    builder.switch_to_block(unreachable);
                    return Ok(ProducerTrampolineStep::ordinary(
                        LoweringOperand::Specialized(Lowered::Trap(frame.default.clone())),
                    ));
                };
                return self.finish_planned_join_step(
                    builder,
                    merge,
                    &join_plan,
                    merge_kind,
                    "ComputationalMatch",
                    after_join,
                );
            }
            MatchScrutinee::Bool { value, known } => {
                let EliminatorFrame::Ordinary(frame) = eliminator else {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ComputationalMatch",
                        "a specialized Bool reached a non-ordinary composed eliminator",
                    ));
                };
                let true_case =
                    frame.cases.iter().enumerate().find(|(_, case)| {
                        case.binders == 0 && case.constructor.ends_with("::Bool::True")
                    });
                let false_case =
                    frame.cases.iter().enumerate().find(|(_, case)| {
                        case.binders == 0 && case.constructor.ends_with("::Bool::False")
                    });
                let (Some(true_case), Some(false_case)) = (true_case, false_case) else {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ComputationalMatch",
                        "a composed Bool Match requires zero-binder True and False cases",
                    ));
                };
                let remaining = &eliminators[1..];
                if let Some(selected) = known {
                    let (index, case) = if selected { true_case } else { false_case };
                    self.disposition_statically_unselected_match_cases(
                        frame.static_origin,
                        Some(index),
                    )?;
                    let body = self.case_body_occurrence(frame.static_origin, index, &case.body)?;
                    return if remaining.is_empty() {
                        self.lower_expr(builder, body, frame.env)
                    } else {
                        self.lower_computational_producer_expr(builder, body, frame.env, remaining)
                    }
                    .map(ProducerTrampolineStep::ordinary);
                }
                let (arm_suffix, after_join) =
                    self.join_once_suffix(frame.static_origin, remaining);
                let join_plan =
                    self.consumed_composed_join_plan_token(frame.static_origin, arm_suffix)?;
                let true_block = builder.create_block();
                let false_block = builder.create_block();
                let merge = join_plan
                    .has_continuing_predecessor
                    .then(|| builder.create_block());
                if let Some(merge) = merge {
                    self.append_planned_join_params(builder, merge, &join_plan);
                }
                builder.ins().brif(value, true_block, &[], false_block, &[]);
                let mut merge_kind = None;
                for (block, (index, case)) in [(true_block, true_case), (false_block, false_case)] {
                    builder.switch_to_block(block);
                    let body = self.case_body_occurrence(frame.static_origin, index, &case.body)?;
                    let lowered = self.lower_join_arm(builder, body, frame.env, arm_suffix)?;
                    if self.seal_source_trap_branch(builder, &lowered)? {
                        continue;
                    }
                    let merge = merge.ok_or_else(|| {
                        backend_module(LoweringCause::PlannerInvariant,
                            "join plan omitted a composed Bool Match merge despite a continuing predecessor"
                                .to_string(),
                        )
                    })?;
                    self.jump_planned_join_arm(
                        builder,
                        merge,
                        &join_plan,
                        body.static_origin,
                        lowered,
                        &mut merge_kind,
                        "ComputationalMatch",
                    )?;
                }
                let Some(merge) = merge else {
                    let unreachable = builder.create_block();
                    builder.switch_to_block(unreachable);
                    return Ok(ProducerTrampolineStep::ordinary(
                        LoweringOperand::Specialized(Lowered::Trap(frame.default.clone())),
                    ));
                };
                return self.finish_planned_join_step(
                    builder,
                    merge,
                    &join_plan,
                    merge_kind,
                    "ComputationalMatch",
                    after_join,
                );
            }
            MatchScrutinee::DynamicConstructor(dynamic) => {
                let EliminatorFrame::Ordinary(frame) = eliminator else {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ComputationalMatch",
                        "a dynamic constructor reached a non-ordinary composed eliminator",
                    ));
                };
                return self
                    .lower_dynamic_constructor_match(
                        builder,
                        dynamic,
                        DynamicConstructorContinuation::Producer {
                            cases: frame.cases,
                            default: frame.default,
                            env: frame.env,
                            static_origin: frame.static_origin,
                            eliminators: &eliminators[1..],
                        },
                    )
                    .map(ProducerTrampolineStep::ordinary);
            }
            MatchScrutinee::BoundedNat(nat) => {
                return self
                    .lower_bounded_nat_computational(builder, nat, false, eliminators)
                    .map(ProducerTrampolineStep::ordinary);
            }
            MatchScrutinee::StructuralNat(nat) => {
                return self
                    .lower_bounded_nat_computational(
                        builder,
                        BoundedNatV1::derived_from_validated(nat.value),
                        true,
                        eliminators,
                    )
                    .map(ProducerTrampolineStep::ordinary);
            }
            status @ MatchScrutinee::ProcessExitStatus { .. } => {
                #[cfg(test)]
                trace(self.defining_emission_owner, "ProcessExitStatus");
                let EliminatorFrame::Active(active) = eliminator else {
                    return Err(unsupported(LoweringCause::Fragment,
                        "ComputationalMatch",
                        "scrutinee is not a constructor value after ordinary expression lowering",
                    ));
                };
                if !eliminators[1..].is_empty() {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ComputationalMatch",
                        "a specialized ordinary-live scrutinee reached an active continuation frame \
                         with further composed eliminators behind it; the resume consumes the \
                         frame's own pending suffix, so the remainder would be silently dropped",
                    ));
                }
                return self
                    .resume_active_continuation(
                        builder,
                        status.into_operand(),
                        active,
                    )
                    .map(ProducerTrampolineStep::ordinary);
            }
            MatchScrutinee::BorrowedOption { present, value, none, some } => {
                #[cfg(test)]
                trace(self.defining_emission_owner, "BorrowedOption");
                let EliminatorFrame::Ordinary(frame) = eliminator else {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ComputationalMatch",
                        "a borrowed option reached a non-ordinary composed eliminator",
                    ));
                };
                if let Some(index) = frame.retained_scrutinee_index {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "BoundaryCarrier",
                        format!("a borrowed option scrutinee reached an ordinary eliminator that retains its scrutinee at binder {index}; this shape is not ported"),
                    ));
                }
                if frame.deferred_constructor_case.is_some() {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "BoundaryCarrier",
                        "a borrowed option scrutinee reached an ordinary eliminator carrying a deferred constructor case",
                    ));
                }
                #[cfg(test)]
                COMPOSED_BORROWED_OPTION_SUFFIXES.with(|seen| seen.borrow_mut().push(eliminators.len() - 1));
                return self.lower_borrowed_option_selection(
                    builder, present, value, &none, &some, frame.cases, frame.default,
                    frame.static_origin, frame.env,
                    OptionSelectionMode::ComposedContinuation { eliminators: &eliminators[1..] },
                ).map(ProducerTrampolineStep::ordinary);
            }
            MatchScrutinee::Constructor { constructor, synthesized_identity, occurrence, args } => {
                #[cfg(test)]
                trace(self.defining_emission_owner, "Constructor");
                (constructor, synthesized_identity, occurrence, args)
            }
            _refused @ (MatchScrutinee::RecursiveBackedge
            | MatchScrutinee::BorrowedNativeValue { .. }
            | MatchScrutinee::Opaque(_)) => {
                #[cfg(test)]
                trace(self.defining_emission_owner, _refused.observation_kind());
                return Err(unsupported(LoweringCause::Fragment,
                    "ComputationalMatch",
                    "scrutinee is not a constructor value after ordinary expression lowering",
                ));
            }
        };
        self.lower_composed_constructor_case(
            builder, constructor, synthesized_identity, occurrence, args, eliminators,
        )
    }

    #[inline(never)]
    #[track_caller]
    fn lower_composed_constructor_case<'b>(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        constructor: RuntimeSymbol,
        synthesized_identity: Option<ConstructorIdentity>,
        occurrence: Option<AggregateOccurrenceId>,
        args: Vec<ConstructorField>,
        eliminators: &[EliminatorFrame<'b>],
    ) -> Result<ProducerTrampolineStep<'b>, CraneliftBackendError> {
        let eliminator = eliminators[0];
        let retained_scrutinee = Lowered::Constructor {
            constructor: constructor.clone(),
            synthesized_identity,
            // Retaining a scrutinee re-presents the SAME producer, so it keeps
            // the same occurrence. Dropping it here would make the retained
            // copy refuse where the original emitted.
            occurrence,
            args: args.clone(),
        };
        let remaining_eliminators = &eliminators[1..];
        let (body, case_env) = match eliminator {
            EliminatorFrame::Computational(eliminator) => {
                let (case_index, case, _) = match select_computational_case(
                    std::slice::from_ref(&eliminator),
                    &constructor,
                ) {
                    Ok(selected) => selected,
                    Err(trap) => {
                        self.disposition_statically_unselected_match_cases(
                            eliminator.static_origin,
                            None,
                        )?;
                        return Ok(ProducerTrampolineStep::ordinary(
                            LoweringOperand::Specialized(Lowered::Trap(trap)),
                        ));
                    }
                };
                self.disposition_statically_unselected_match_cases(
                    eliminator.static_origin,
                    Some(case_index),
                )?;
                if case.argument_binders != args.len() {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ComputationalMatch",
                        format!(
                            "case {} expects {} constructor arguments but value has {}",
                            case.constructor,
                            case.argument_binders,
                            args.len()
                        ),
                    ));
                }
                let mut seen = BTreeSet::new();
                for position in case.recursive_positions.iter().copied() {
                    if !seen.insert(position) || position >= args.len() {
                        return Err(unsupported(LoweringCause::PlannerInvariant,
                            "ComputationalMatch",
                            format!(
                                "case {} has malformed recursive position {position}",
                                case.constructor
                            ),
                        ));
                    }
                }

                let splice_caller = active_recursor_frame(remaining_eliminators);
                let mut selected_ancestry = splice_caller
                    .map(|active| active.selected_ancestry.to_vec())
                    .unwrap_or_default();
                selected_ancestry.push(eliminator.provenance);
                let mut pending: Vec<_> = remaining_eliminators
                    .iter()
                    .copied()
                    .filter(|frame| !matches!(frame, EliminatorFrame::Active(_)))
                    .collect();
                if let Some(active) = splice_caller {
                    pending.extend_from_slice(active.pending);
                }
                let activation = self.mint_continuation_activation();
                let cursor = self.mint_continuation_cursor();
                let producer_origin = self.mint_recursor_producer_origin();
                let selected_scope = OwnedSelectedScope {
                    scope_origin: producer_origin,
                    parent_scope: splice_caller
                        .and_then(|active| active.selected_scope)
                        .map(|scope| scope.scope_origin),
                    frame: ComputationalRecursorFramePayload {
                        cases: eliminator.cases.to_vec(),
                        default: eliminator.default.clone(),
                        outer_env: eliminator.env.to_vec(),
                        static_origin: eliminator.static_origin,
                        provenance: eliminator.provenance,
                        checked_frame_id: eliminator.checked_frame_id,
                        checked_invocation_id: eliminator.checked_invocation_id,
                        checked_invocation_source: eliminator.checked_invocation_source,
                        checked_invocation_depth: eliminator.checked_invocation_depth,
                    },
                };
                let selected_scope = Some(selected_scope);
                let active_state = ActiveContinuationFrame {
                    activation,
                    cursor,
                    parent: splice_caller.and_then(|active| active.parent),
                    pending: &pending,
                    selected_ancestry: &selected_ancestry,
                    source_lineage: splice_caller
                        .map(|active| active.source_lineage)
                        .unwrap_or(&[]),
                    source_selected_cursor: splice_caller
                        .and_then(|active| active.source_selected_cursor),
                    selected_scope: selected_scope.as_ref(),
                };

                #[cfg(test)]
                px8j_record_source_event(Px8jSourceTraceEvent::Mint {
                    path: Px8jProducerPath::Composed,
                    origin: producer_origin,
                    cursor,
                    siblings: case.ih_binder_count(),
                    parent_scope: splice_caller
                        .and_then(|active| active.selected_scope)
                        .map(|scope| scope.scope_origin),
                });
                let mut induction_hypotheses = Vec::with_capacity(case.ih_binder_count());
                let ih_slots =
                    self.computational_ih_slots_for_case(case, eliminator.checked_frame_id)?;
                // ---- `RT-LEXICAL-RECURSOR-CONSUMERS` `D2e` — THE ORDER
                // ---- AUTHORITY IS ADOPTED HERE. This site CHECKS the layout
                // ---- rather than merely agreeing with it.
                //
                // The hypothesis prefix runs in REVERSE declaration order, and
                // `CheckedCaseBinderLayout::for_case` is the one place that order
                // is spelled. Production reversed it at **five** sites, each with
                // its own `.rev()`, and the type's own doc named four of them
                // (`4939`, `5496`, `7094`, `13708`) as un-adopted. **This is the
                // first adoption**, so a change to the order is now a four-site
                // change, and this seat is no longer one of them: the loop below
                // still walks `.rev()` to *drive* the construction, but every slot
                // it fills is checked against the layout's own answer, so a
                // divergence refuses here instead of shipping a permuted run.
                //
                // ⛔ Not a second derivation of the order. The layout is derived
                // from the case's own checked declaration and nothing else -- not
                // from this env, not from a lowered shape -- which is what makes
                // the comparison a cross-check between two authorities rather than
                // this site agreeing with itself.
                //
                // ⛔ Refusing rather than reordering. A permuted run is a wrong
                // program, not a repairable one: `D6a` measured that a single
                // shifted slot surfaces as an out-of-range `Var` at the *tail*,
                // nowhere near the position that moved.
                //
                // **MEASURED, not assumed to run.** Both comparisons here were
                // inverted as a positive control and **76** `ken-runtime` tests
                // went red on this diagnostic, on ordinary witnesses -- so the
                // adoption is exercised across the whole composed-eliminator
                // population and not only on the armed `D2f` roots. **CLAIMED:**
                // the run this site assembles agrees with the layout. **THE GAP:**
                // agreement is checked for the slots the layout ranges over -- the
                // hypothesis prefix and the constructor arguments -- and the frame
                // environment appended after it is outside that range, where
                // `role_at` answers `FrameEnvironment` for any index and so states
                // nothing to disagree with.
                let binder_layout = CheckedCaseBinderLayout::for_case(case)?;
                // ---- `RT-LEXICAL-R3-FUSION-EMITTER` `D3` — THE ONE REBIND,
                // ---- AHEAD OF THE PREFIX, because the IH is DERIVED FROM IT.
                // ---- Architect `evt_37715knv356yp`.
                //
                // **The transport names the recognized source FIELD's single entry
                // into lexical binding authority. It does not name one binder
                // member.** The two members are distinct callable *views* of one
                // joined worker -- not two recognized fields and not two
                // obligations -- so the obligation is:
                //
                // ```text
                // recognized source worker field
                //   -> one rebind transport
                //   -> two authorized binder projections { IH, selected argument }
                //   -> one exact-Var consumption through EITHER projection
                // ```
                //
                // ⛔ This SUPERSEDES the earlier `transport: None` sub-rule for the
                // IH in `evt_5yhm9c78dm27s`. That sub-rule made a source-field
                // obligation member-specific, and the ledger red it produced is
                // exactly what falsified it: the body reached its producer through
                // the hypothesis, so the only consumption available could not pay
                // segment 2's debt. The two-member law, the bind-all law, the
                // one-mint law and the exact-once close all stand unchanged; only
                // the lawful *carrier population* of that one transport changes.
                //
                // ⛔ `constructor_field_bindings` stays the SOLE rebind/mint
                // authority, and this is why the call is hoisted here rather than
                // left at `extend_constructor_fields` below: the prefix must be
                // able to read the already-rebound binding. Minting from IH
                // construction, or rebinding a second time for the prefix, would
                // be a second obligation behind one recognition -- which the close
                // refuses by design.
                //
                // ⭐ **The authorization for sharing is NOT "same worker body".**
                // It is the exact tuple -- same `ConstructorField::StaticWorker`
                // recognition, same defining scope, same `CheckedCaseBinderLayout`
                // recursive position, and the paired `InductionHypothesis` /
                // `ConstructorChild` roles. Deriving the prefix member *from* the
                // field binding at the layout-checked recursive position is what
                // makes that tuple structural here: there is no lookup by body, no
                // search, and no way to reach a same-bodied worker from another
                // recognition or another scope.
                // ---- EVERY LAYOUT REFUSAL RUNS BEFORE THE FIRST MUTATION.
                //
                // `constructor_field_bindings` below **mints**: it moves each
                // recognized field into binding authority and issues its transport,
                // and the ledger has no un-rebind. So the whole plan is checked
                // against the layout FIRST, on the case's own declaration, and only
                // then is anything rebound. A refusal after the mint would leave a
                // recognition transitioned to a transport this compile then
                // abandons, which the close would report as an outstanding
                // obligation -- a second, misleading refusal standing in front of
                // the real one.
                //
                // This is also the ordering control 6 of `evt_37715knv356yp` asks
                // for: a layout / recursive-position disagreement refuses *before*
                // the shared projection is installed, and now before it even
                // exists.
                for (slot, position) in case.ih_positions().rev().enumerate() {
                    match binder_layout.role_at(slot) {
                        CheckedCaseBinderRole::InductionHypothesis { recursive_position }
                            if recursive_position as usize == position
                                && slot >= case.lifted_host_positions.len() => {}
                        CheckedCaseBinderRole::LiftedHostInductionHypothesis { source_position }
                            if source_position as usize == position
                                && slot < case.lifted_host_positions.len() => {}
                        other => {
                            return Err(unsupported(LoweringCause::Capacity,
                                "ComputationalMatch",
                                format!(
                                    "this case's induction-hypothesis prefix would assemble \
                                     recursive source position {position} at binder slot {slot}, \
                                     where the checked case binder layout says {other:?} belongs; \
                                     the prefix order and its single authority disagree, and a \
                                     run assembled either way would shift every later binder"
                                ),
                            ));
                        }
                    }
                }
                for field_position in 0..case.argument_binders {
                    let slot = case.ih_binder_count() + field_position;
                    match binder_layout.role_at(slot) {
                        CheckedCaseBinderRole::ConstructorChild {
                            field_position: named,
                        } if named as usize == field_position => {}
                        other => {
                            return Err(unsupported(LoweringCause::Capacity,
                                "ComputationalMatch",
                                format!(
                                    "this case would bind constructor source position \
                                     {field_position} at binder slot {slot}, where the checked \
                                     case binder layout says {other:?} belongs"
                                ),
                            ));
                        }
                    }
                }
                let field_bindings = self.constructor_field_bindings(&args)?;
                for (slot_index, position) in (0..case.ih_binder_count()).rev().zip(case.ih_positions().rev()) {
                    // `RT-CONTSPEC-ACTIVATE` `D3` — THE PRODUCER OCCURRENCE
                    // IS HERE, and the claim cannot be made yet.
                    //
                    // `claim_and_call_continuation` below is ready and takes
                    // the ruled four-field selector. Three of its operands are
                    // in scope: the active computational-frame origin, the
                    // case index, and this recursive position. The fourth --
                    // the actual producer `Construct` origin -- is NOT: this
                    // function receives an already-lowered scrutinee operand,
                    // and `producer_origin` here is a minted
                    // `RecursorProducerOriginId`, a different axis entirely.
                    //
                    // ⛔ Substituting the frame origin or the minted recursor
                    // id would compile and would silently never match, so the
                    // ledger would report leftover claims and point at the
                    // wrong thing. Threading the real origin is a lowering
                    // signature change and is routed rather than invented.
                    let slot_template_id = ih_slots[slot_index];
                    // ---- `RT-LEXICAL-R3-FUSION-EMITTER` `D3` — THE TWO-MEMBER
                    // ---- WORKER LAW AT THIS SEAT. Architect `evt_5yhm9c78dm27s`.
                    //
                    // What was MEASURED before the rule, kept because it is the
                    // population this arm exists for: on both armed roots, once
                    // the eliminator-role axis landed, `args[position]` at the
                    // ruled recursive position is the producer's compiler-only
                    // STATIC WORKER field (origin 29 on `Exact`, 25 on
                    // `ReHomed`). The old unconditional `specialized_at` refused
                    // it -- a worker binding has no value representation -- and
                    // that refusal was a missing disposition, not a defect in the
                    // field.
                    //
                    // ⇒ THE RULE: at the ruled recursive position emit **two
                    // distinct compiler-only `StaticWorkerBinding` members over
                    // the same joined worker** -- the induction hypothesis here in
                    // the reversed recursive prefix, and the original
                    // static-worker argument in segment 2's source-order
                    // constructor-field run. This mirrors the sibling
                    // `continuation_case_binder_run` in `units.rs`, whose
                    // `InductionHypothesis` / `SelectedRecursiveArgument` pair is
                    // the same two members under the same law.
                    //
                    // ⛔ **Do not "fix" this by skipping the position.** `D6a`
                    // records that this loop once did exactly that: the IH then
                    // stood in for the argument as well as the hypothesis and
                    // every later binder shifted down one slot. The skip option is
                    // REFUTED, not merely dispreferred.
                    //
                    // ---- WHERE SEGMENT 2 COMES FROM, MEASURED not assumed.
                    //
                    // The grounding commit read `composed_recursive_argument_
                    // binding` as this seat's segment-2 authority. That is right
                    // about the DEFERRED-CONSTRUCTOR path (`core.rs:6458`, its
                    // sole caller) and **wrong about this one**, and the
                    // difference is what the field already is:
                    //
                    // | seat | `args[position]` | segment-2 authority |
                    // |---|---|---|
                    // | deferred constructor | a lowered `Lowered::Closure` | `composed_recursive_argument_binding` converts it |
                    // | HERE | already a `ConstructorField::StaticWorker` | `constructor_field_bindings` rebinds it |
                    //
                    // ⇒ **Segment 2 at this seat is already correct and needs no
                    // edit.** `extend_constructor_fields` below routes every field
                    // through `constructor_field_bindings`, whose
                    // `ConstructorField::StaticWorker` arm already emits
                    // `LoweringEnvironmentBinding::StaticWorker` at the field's own
                    // source position and mints its transport there. Wiring
                    // `composed_recursive_argument_binding` in here would hand a
                    // `ConstructorField` to a builder that requires a lowered
                    // closure, and would be a SECOND segment-2 authority over one
                    // position -- exactly the drift its single ownership prevents.
                    // So the whole missing half is the IH member below.
                    //
                    // ---- THE TWO FACETS OF THE IH MEMBER, each decided rather
                    // ---- than defaulted.
                    //
                    // **Route `RawWorker`.** `GeneratedContext` is reachable by an
                    // induction hypothesis **iff** the planner issued a context for
                    // this `(specialization, worker body)` pair AND the unit
                    // resolved it -- and it is the unit's own retarget outcome that
                    // decides the second half (`units.rs`, `retargeted_worker_body`).
                    // This seat is the source-machine composed descent inside the
                    // producer's body: it holds no continuation-specialization unit
                    // and performs no retarget, so there is no resolved context for
                    // this binding to name. That is the documented route-degenerate
                    // case and it is lawful. ⛔ An issued context this seat did not
                    // resolve is not one it may name, so nothing here re-asks the
                    // planner for one.
                    //
                    // **Discharge `DirectSpecializationCall`**, stated positively.
                    // `ComposedSourceContinuation` is `D8i`'s facet for the
                    // *selected recursive argument*; the hypothesis answers for no
                    // composed causal obligation.
                    //
                    // **The transport is the SHARED one, carried across from the
                    // already-rebound selected-argument binding.** This is the half
                    // `evt_37715knv356yp` corrected: the hypothesis is not a fresh
                    // construction that happens to name the same body, it is the
                    // *same obligation viewed as a callee*, so it must carry the
                    // same opaque transport, the same recognition/scope provenance,
                    // and the same closure occurrence, body, arity and ordered
                    // captures. The first exact-`Var` call through EITHER member
                    // consumes it; a call through the sibling afterwards is a
                    // duplicate consumption and refuses at that call; if neither is
                    // called the close still refuses. `note_consuming_call` remains
                    // the terminal writer for both.
                    let binder = match &field_bindings[position] {
                        // ⛔ EXHAUSTIVE with no wildcard: a future third binding kind
                        // must be a compile error at this binder, forcing a
                        // decision about what it means at a recursive position,
                        // rather than silently taking the ordinary arm.
                        LoweringEnvironmentBinding::StaticWorker(rebound) => {
                            if slot_index >= case.recursive_positions.len() {
                                return Err(unsupported(LoweringCause::PlannerInvariant,
                                    "LiftedHostReentry", "a lifted-host element is a static worker"));
                            }
                            // ⭐ **Struct update, deliberately, and it is the
                            // mechanism rather than brevity.** Everything that must
                            // be preserved is preserved *because it is not
                            // mentioned* -- transport, closure occurrence, worker
                            // body, declared arity and ordered captures all come
                            // across untouched, and a future field added to
                            // `StaticWorkerBinding` is shared by default rather than
                            // silently dropped from the hypothesis. Only the two
                            // facets ruled for the IH are named.
                            //
                            // ⛔ Not rebuilt through `construct_static_worker_
                            // binding`: that constructor issues `transport: None`,
                            // which is precisely the superseded sub-rule, and
                            // overwriting its answer afterwards would put a second
                            // authority on the field the ledger keys.
                            LoweringEnvironmentBinding::StaticWorker(StaticWorkerBinding {
                                route: StaticWorkerCallRoute::RawWorker,
                                discharge: ContinuationDischarge::DirectSpecializationCall,
                                ..rebound.clone()
                            })
                        }
                        LoweringEnvironmentBinding::Value(operand) => {
                            // The ordinary pre-worker population, unchanged. It
                            // reads the field through the same one binder authority
                            // the run is assembled from, so there is no second
                            // reading of `args` here to drift from it.
                            let induction_hypothesis = self.make_computational_recursor(
                                // ⭐ `AC-C4` clause 1 — the SPECIALIZED caller
                                // wraps explicitly, so the phase is stated at the
                                // call site rather than inferred by the callee.
                                LoweringOperand::Specialized(operand.clone().specialized_at(
                                    "a computational recursor's selected recursive argument",
                                )?),
                                eliminator.cases.to_vec(),
                                eliminator.default.clone(),
                                eliminator.env.to_vec(),
                                eliminator.static_origin,
                                eliminator.provenance,
                                eliminator.checked_frame_id,
                                slot_template_id,
                                producer_origin,
                                position,
                                RecursorLayerRole::SelectsOccurrence {
                                    origin: producer_origin,
                                },
                                activation,
                                cursor,
                                splice_caller,
                                None,
                                None,
                            )?;
                            #[cfg(test)]
                            px8j_record_recursor_carrier(
                                Px8jProducerPath::Composed,
                                &induction_hypothesis,
                            );
                            LoweringEnvironmentBinding::Value(induction_hypothesis)
                        }
                    };
                    induction_hypotheses.push(binder);
                }
                let mut case_env = induction_hypotheses;
                #[cfg(test)]
                record_d2k_owner_event(D2kOwnerEvent::StaticMatchBinderDescent {
                    site: "extend_constructor_fields@composed",
                    eliminated_origin: eliminator.static_origin,
                });
                // ⛔ The bindings assembled ABOVE, extended -- not a second call to
                // `constructor_field_bindings`. A second call would `rebind` every
                // worker field again, and the close refuses a second transport
                // standing behind one recognition. `D6a`'s "ALL constructor
                // arguments in source order" is unchanged: this is the same
                // source-order vector, and the recursive one is included.
                case_env.extend(field_bindings);
                // ---- `D2e` — THE ASSEMBLY CHECKED, not just the plan.
                //
                // ⛔ **Not redundant with the pre-pass above, and the difference is
                // which object each one is about.** The pre-pass checks the PLAN --
                // the layout against the case's declared positions, before anything
                // is minted. This checks what was actually ASSEMBLED. They come
                // apart if the construction drops or duplicates a member while the
                // plan was lawful, which is a builder defect rather than a layout
                // one and is exactly the class `D6a` measured: a run of the wrong
                // length displaces the frame environment, and the symptom surfaces
                // as an out-of-range `Var` at the tail rather than at the member
                // that moved. Both directions -- short and long -- are refused.
                if case_env.len() != binder_layout.binder_count() {
                    return Err(unsupported(LoweringCause::Capacity,
                        "ComputationalMatch",
                        format!(
                            "this case assembled a {}-member binder run before its frame \
                             environment, where the checked case binder layout says {} members \
                             belong; a run of the wrong length shifts every enclosing binder \
                             rather than failing at the member that moved",
                            case_env.len(),
                            binder_layout.binder_count()
                        ),
                    ));
                }
                // The assembled run's static-worker members, recorded as the
                // sharing relation's only observable -- see
                // `record_r3_run_worker_members`. Taken here, after the whole run
                // exists and before the frame environment is appended, so a row is
                // exactly one case's binder run.
                #[cfg(test)]
                crate::cranelift_backend::lowering::record_r3_run_worker_members(&case_env);
                // ⛔ The per-slot constructor-argument walk that used to sit here
                // moved into the pre-pass above, where it runs before the mint. It
                // is NOT duplicated down here: the same comparison on the same two
                // inputs in two places is one check with two chances to drift, and
                // the earlier position is strictly better because it precedes the
                // mutation. Only the length check above belongs after assembly,
                // because only it is about what was built.
                let frame_env = match self.materialize_eliminator_frame_env(
                    builder,
                    EliminatorFrame::Computational(eliminator),
                    &retained_scrutinee,
                )? {
                    Ok(env) => env,
                    Err(trap) => {
                        return Ok(ProducerTrampolineStep::ordinary(
                            LoweringOperand::Specialized(Lowered::Trap(trap)),
                        ));
                    }
                };
                case_env.extend(frame_env);
                let case_body =
                    self.case_body_occurrence(eliminator.static_origin, case_index, &case.body)?;
                // ── `RT-LEXICAL-R3-FUSION-EMITTER` `D1` — THE PER-PHASE
                //    AUTHORITY SWITCH, at the only point that can express it ──
                //
                // Authority runs producer -> consumer -> producer, and this is
                // the consumer phase. The fused function is lowered under the
                // producer's authority throughout; the one span that belongs to
                // the consumer is **its own case body**, which is exactly what
                // is lowered below.
                //
                // **Keyed on the frame, not on the fusion.** The switch fires
                // when this eliminator's `static_origin` equals the region's
                // `continuation_origin` -- the consumer continuation the claim
                // names. Nothing here searches for a claim, and nothing asserts
                // a `frame_origin` equality: the carrier gate covers one
                // function and the two origins are not the same coordinate.
                //
                // **Why it has to be here rather than at the fused function's
                // entry.** Collapsing producer and consumer lowering into one
                // dispatcher call was forced -- lowering the producer to a value
                // first relocates its own in-flight-activation refusal into the
                // fused body -- and that collapse deleted the function-level
                // boundary the switch used to sit at. This is the only place the
                // consumer's case body is identifiable as such.
                //
                // The bound owner is the consumer's `Predeclared` identity.
                // **Never `Fusion`**: that stays region and definition identity
                // only. `release` restores the producer's facts, which is the
                // third phase and is why the guard is scoped rather than set.
                //
                // CAPACITY step 7b (AC-B ruling): the scope also installs the
                // source body owner of the consumer continuation it enters,
                // from the region's own `continuation_origin`, checked against
                // the consumer's planned unit before anything is bound.
                let switch = match self
                    .fused_consumer_authority
                    .filter(|(origin, _)| *origin == eliminator.static_origin)
                {
                    Some((_, consumer_owner)) => {
                        let owner = ContinuationEmissionOwner::Predeclared(consumer_owner.function());
                        let body_raw_owner =
                            self.static_transition_plan.source_body_owner(eliminator.static_origin)?;
                        self.static_transition_plan
                            .check_body_raw_owner(body_raw_owner, owner, consumer_owner, None)?;
                        Some(AmbientBodyAuthority::bind(self, owner, consumer_owner, body_raw_owner)?)
                    }
                    None => None,
                };
                let lowered = if case.ih_binder_count() != 0 || self.is_lifted_host_target(eliminator.checked_frame_id) {
                    self.lower_source_machine(builder, case_body, &case_env, &active_state)
                } else if remaining_eliminators.is_empty() {
                    let invocation_return = EliminatorFrame::InvocationReturn(self.mint_invocation_return_boundary());
                    self.lower_computational_producer_expr(
                        builder,
                        case_body,
                        &case_env,
                        &[invocation_return],
                    )
                } else {
                    self.lower_computational_producer_expr(
                        builder,
                        case_body,
                        &case_env,
                        remaining_eliminators,
                    )
                };
                // Restored on BOTH outcomes. An early `?` here would leave the
                // consumer's authority installed for whatever the caller lowers
                // next, which is the residue `AmbientBodyAuthority`'s release
                // exists to prevent.
                if let Some(switch) = switch {
                    switch.release(self);
                }
                return lowered.map(ProducerTrampolineStep::ordinary);
            }
            EliminatorFrame::Ordinary(eliminator) => {
                let (case_index, case) = match select_ordinary_case(eliminator, &constructor) {
                    Ok(selected) => selected,
                    Err(trap) => {
                        self.disposition_statically_unselected_match_cases(
                            eliminator.static_origin,
                            None,
                        )?;
                        return Ok(ProducerTrampolineStep::ordinary(
                            LoweringOperand::Specialized(Lowered::Trap(trap)),
                        ));
                    }
                };
                self.disposition_statically_unselected_match_cases(
                    eliminator.static_origin,
                    Some(case_index),
                )?;
                if case.binders != args.len() {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "Match",
                        format!(
                            "case {} expects {} binders but constructor has {} args",
                            case.constructor,
                            case.binders,
                            args.len()
                        ),
                    ));
                }
                #[cfg(test)]
                record_d2k_owner_event(D2kOwnerEvent::StaticMatchBinderDescent {
                    site: "bound_constructor_fields@ordinary-eliminator",
                    eliminated_origin: eliminator.static_origin,
                });
                let mut case_env = self.bound_constructor_fields(&args, &[])?;
                let frame_env = match self.materialize_eliminator_frame_env(
                    builder,
                    EliminatorFrame::Ordinary(eliminator),
                    &retained_scrutinee,
                )? {
                    Ok(env) => env,
                    Err(trap) => {
                        return Ok(ProducerTrampolineStep::ordinary(
                            LoweringOperand::Specialized(Lowered::Trap(trap)),
                        ));
                    }
                };
                case_env.extend(frame_env);
                (
                    self.case_body_occurrence(eliminator.static_origin, case_index, &case.body)?,
                    case_env,
                )
            }
            EliminatorFrame::PendingLet(_) => {
                unreachable!("pending Let continuations are consumed before value composition")
            }
            EliminatorFrame::InvocationReturn(_) => {
                unreachable!("invocation returns are consumed before value composition")
            }
            EliminatorFrame::Active(active) => {
                return self
                    .resume_active_continuation(
                        builder,
                        LoweringOperand::Specialized(retained_scrutinee),
                        active,
                    )
                    .map(ProducerTrampolineStep::ordinary);
            }
        };
        if remaining_eliminators.is_empty() {
            let invocation_return = EliminatorFrame::InvocationReturn(self.mint_invocation_return_boundary());
            self.lower_computational_producer_expr(
                builder,
                body,
                &case_env,
                &[invocation_return],
            )
        } else {
            self.lower_computational_producer_expr(builder, body, &case_env, remaining_eliminators)
        }
        .map(ProducerTrampolineStep::ordinary)
    }

    /// The checked bracket marker is transparent to selected-operation shape,
    /// but its planned origin is not: constructor identity belongs to its
    /// positional child, not to the marker occurrence.
    fn selected_operation_source<'src>(
        &self,
        source: &'src RuntimeExpr,
        origin: StaticOriginId,
    ) -> Result<(&'src RuntimeExpr, StaticOriginId), CraneliftBackendError> {
        let operation = crate::cranelift_backend::planning::peel_checked_bracket_operation(source);
        let operation_origin = if matches!(source, RuntimeExpr::CheckedBracketFinalizer { .. }) {
            self.static_transition_plan.child_static_origin(origin, 0)?
        } else {
            origin
        };
        Ok((operation, operation_origin))
    }

    /// Execute a carried P1 `Vis` only in its planner-selected nearest handler.
    ///
    /// The ordinary writeAll unit still computes the recursive ITree value. The
    /// handler owns the effect and invokes the value's existing lexical K once;
    /// the checked route then re-enters the already-active carried eliminator.
    /// No closure, continuation identity, or route is stored across a return.
    fn drive_deferred_no_unit_response_call(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        returned: LoweringOperand,
        row: &crate::cranelift_backend::planning::DeferredResponseRow,
    ) -> Result<(CarriedBoundaryWord, cranelift_codegen::ir::Value), CraneliftBackendError> {
        let LoweringOperand::Carried(tree) = returned else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a unit-less response call did not return its existing carrier word",
            ));
        };
        let vis_origin = row.vis_origin();
        let handler_owner = self
            .static_transition_plan
            .admitted_deferred_handler_owner(row)?
            .ok_or_else(|| {
                unsupported(LoweringCause::PlannerInvariant,
                    "StaticResponseDeferred",
                    "a unit-less response has no unique nearest static handler owner",
                )
            })?;
        if self.defining_emission_owner != Some(handler_owner) {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a unit-less response was driven outside its unique nearest static handler owner",
            ));
        }
        let RuntimeExpr::Construct { args: vis_args, .. } =
            self.static_transition_plan.source_occurrence(vis_origin)?
        else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a unit-less response row does not name its source Vis",
            ));
        };
        let [operation_source, k_source] = vis_args.as_slice() else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a unit-less response Vis does not have one operation and one K",
            ));
        };
        let operation_origin = self
            .static_transition_plan
            .child_static_origin(vis_origin, 0)?;
        let RuntimeExpr::Construct {
            args: operation_fields,
            ..
        } = operation_source
        else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a unit-less response Vis operation is not its planned coproduct",
            ));
        };
        let [selected_source] = operation_fields.as_slice() else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a unit-less response operation coproduct has no unique selected field",
            ));
        };
        let selected_origin = self
            .static_transition_plan
            .child_static_origin(operation_origin, 0)?;
        let (mut selected_source, mut selected_origin) =
            self.selected_operation_source(selected_source, selected_origin)?;
        // P3: an operation can sit under nested coproduct injections. Descend
        // only along the planner's own route selection: each wrapper is a
        // one-field Construct on the path to the row's selected operation
        // leaf, and the leaf itself is never unwrapped.
        let mut wrapper_origins = Vec::new();
        while selected_origin != row.selected_operation_origin() {
            let RuntimeExpr::Construct { args, .. } = selected_source else {
                return Err(unsupported(
                    LoweringCause::PlannerInvariant,
                    "StaticResponseDeferred",
                    "a unit-less response operation path leaves its constructor spine before the selected leaf",
                ));
            };
            let [inner_source] = args.as_slice() else {
                return Err(unsupported(
                    LoweringCause::PlannerInvariant,
                    "StaticResponseDeferred",
                    "a unit-less response wrapper above the selected leaf does not have one field",
                ));
            };
            wrapper_origins.push(selected_origin);
            let inner_origin = self
                .static_transition_plan
                .child_static_origin(selected_origin, 0)?;
            (selected_source, selected_origin) =
                self.selected_operation_source(inner_source, inner_origin)?;
        }
        let RuntimeExpr::Construct {
            args: selected_fields,
            ..
        } = selected_source
        else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a unit-less response row has no selected operation constructor",
            ));
        };
        let k_origin = self
            .static_transition_plan
            .child_static_origin(vis_origin, 1)?;
        let RuntimeExpr::LexicalClosure {
            captures,
            params,
            body: _,
        } = k_source
        else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a unit-less response row has no exact lexical K",
            ));
        };
        if params.len() != 1 {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a unit-less response K does not accept exactly one HostResult",
            ));
        }
        let k_body = self
            .static_transition_plan
            .child_static_origin(k_origin, 0)?;

        let tag = self.emit_carrier_tag(builder, tree)?;
        let vis_identity = self
            .static_transition_plan
            .constructor_symbol_identity(vis_origin)?
            .tag_abi_word()?;
        let vis_identity = Self::carrier_identity_immediate(builder, vis_identity);
        let is_selected_vis = builder.ins().icmp(
            cranelift_codegen::ir::condcodes::IntCC::Equal,
            tag,
            vis_identity,
        );
        let drive = builder.create_block();
        let passthrough = builder.create_block();
        let merge = builder.create_block();
        builder.append_block_param(merge, types::I64);
        builder.append_block_param(merge, types::I64);
        builder
            .ins()
            .brif(is_selected_vis, drive, &[], passthrough, &[]);

        builder.switch_to_block(passthrough);
        let direct = builder.ins().iconst(
            types::I64,
            SourceComputationalAnswerRoute::DIRECT_CONTROL_WORD,
        );
        builder
            .ins()
            .jump(merge, &[tree.word.into(), direct.into()]);

        builder.switch_to_block(drive);
        let tree_fields = self.emit_carrier_field_count(builder, tree)?;
        Self::require_i64(builder, tree_fields, 2);
        let operation = self.emit_carrier_field(builder, tree, 0)?;
        let k = self.emit_carrier_field(builder, tree, 1)?;
        // A private residual in K's field must refuse before even one host
        // request is dispatched, not after the operation's side effect.
        self.refuse_private_recursive_residual(builder, k)?;

        let operation_tag = self.emit_carrier_tag(builder, operation)?;
        let expected_operation = self
            .static_transition_plan
            .constructor_symbol_identity(operation_origin)?
            .tag_abi_word()?;
        let expected_operation = Self::carrier_identity_immediate(builder, expected_operation);
        let operation_matches = builder.ins().icmp(
            cranelift_codegen::ir::condcodes::IntCC::Equal,
            operation_tag,
            expected_operation,
        );
        Self::require_i64(builder, operation_matches, 1);
        let operation_arity = self.emit_carrier_field_count(builder, operation)?;
        Self::require_i64(builder, operation_arity, 1);
        let mut selected = self.emit_carrier_field(builder, operation, 0)?;
        for wrapper_origin in wrapper_origins {
            let wrapper_tag = self.emit_carrier_tag(builder, selected)?;
            let expected_wrapper = self
                .static_transition_plan
                .constructor_symbol_identity(wrapper_origin)?
                .tag_abi_word()?;
            let expected_wrapper = Self::carrier_identity_immediate(builder, expected_wrapper);
            let wrapper_matches = builder.ins().icmp(
                cranelift_codegen::ir::condcodes::IntCC::Equal,
                wrapper_tag,
                expected_wrapper,
            );
            Self::require_i64(builder, wrapper_matches, 1);
            let wrapper_arity = self.emit_carrier_field_count(builder, selected)?;
            Self::require_i64(builder, wrapper_arity, 1);
            selected = self.emit_carrier_field(builder, selected, 0)?;
        }

        let selected_tag = self.emit_carrier_tag(builder, selected)?;
        let expected_selected = self
            .static_transition_plan
            .constructor_symbol_identity(selected_origin)?
            .tag_abi_word()?;
        let expected_selected = Self::carrier_identity_immediate(builder, expected_selected);
        let selected_matches = builder.ins().icmp(
            cranelift_codegen::ir::condcodes::IntCC::Equal,
            selected_tag,
            expected_selected,
        );
        Self::require_i64(builder, selected_matches, 1);
        let selected_arity = self.emit_carrier_field_count(builder, selected)?;
        Self::require_i64(
            builder,
            selected_arity,
            i64::try_from(selected_fields.len()).map_err(|_| {
                unsupported(LoweringCause::Capacity,
                    "StaticResponseDeferred",
                    "a unit-less response operation arity exceeds the carrier word",
                )
            })?,
        );
        let mut effect_env = Vec::with_capacity(selected_fields.len());
        for position in 0..selected_fields.len() {
            effect_env.push(LoweringEnvironmentBinding::Value(LoweringOperand::Carried(
                self.emit_carrier_field(builder, selected, position)?,
            )));
        }
        let effect = self.retained_body_occurrence(row.effect_origin())?;
        let RuntimeExpr::Effect {
            family,
            operation: effect_operation,
            capability,
            args: effect_args,
            ..
        } = effect.expr
        else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a unit-less response row names no host effect",
            ));
        };
        if *effect_operation != row.operation() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a unit-less response row disagrees with its host effect",
            ));
        }
        let response = self.lower_process_host_effect(
            builder,
            family,
            *effect_operation,
            capability.as_ref(),
            effect_args,
            effect.static_origin,
            &effect_env,
        )?;
        if !super::units::static_response_shape_matches(self, *effect_operation, &response)? {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a unit-less response effect did not produce its operation's response shape",
            ));
        }

        let k_fields = self.emit_carrier_field_count(builder, k)?;
        Self::require_i64(
            builder,
            k_fields,
            i64::try_from(captures.len()).map_err(|_| {
                unsupported(LoweringCause::Capacity,
                    "StaticResponseDeferred",
                    "a unit-less response K capture count exceeds the carrier word",
                )
            })?,
        );
        let mut k_inputs = Vec::with_capacity(captures.len() + 1);
        k_inputs.push(response);
        for position in 0..captures.len() {
            k_inputs.push(LoweringOperand::Carried(
                self.emit_carrier_field(builder, k, position)?,
            ));
        }
        let resumed = self.call_declared_unit(
            builder,
            k_body,
            &k_inputs,
            #[cfg(test)]
            None,
        )?;
        let LoweringOperand::Carried(resumed) = resumed else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a unit-less response K did not return its existing carrier result",
            ));
        };
        let checked = builder.ins().iconst(
            types::I64,
            SourceComputationalAnswerRoute::CHECKED_CONTROL_WORD,
        );
        builder
            .ins()
            .jump(merge, &[resumed.word.into(), checked.into()]);

        builder.switch_to_block(merge);
        Ok((
            CarriedBoundaryWord {
                word: builder.block_params(merge)[0],
            },
            builder.block_params(merge)[1],
        ))
    }

    /// Consume a Deferred `Vis` inside its statically selected response handler.
    ///
    /// The established P1 route proves a one-use, tail-resumptive lexical K. The
    /// bounded P2 route proves the `Vis` is on the finite response frontier and
    /// calls the exact lexical K once; the K body retains its ordinary source
    /// semantics, including zero or multiple reads of that typed parameter.
    /// Operation fields may already be carried or may still be specialized;
    /// both routes validate the same source identities before the existing
    /// synchronous host dispatch. The drive calls K's one planned context
    /// through a recorded route and receives the current HostResult rather
    /// than a prior body result. The context returns K's raw result; the drive
    /// applies the handler's complete eliminator run, beginning with the
    /// route's recorded continuation.
    fn drive_handler_owned_deferred_response(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        vis_origin: StaticOriginId,
        lowered_args: &[LoweringOperand],
        row: &crate::cranelift_backend::planning::DeferredResponseRow,
        producer_eliminators: Option<&[EliminatorFrame<'_>]>,
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        let handler_owner = self
            .static_transition_plan
            .admitted_deferred_handler_owner(row)?
            .ok_or_else(|| {
                unsupported(LoweringCause::PlannerInvariant,
                    "StaticResponseDeferred",
                    "a Deferred response has no unique nearest static handler owner",
                )
            })?;
        if self.defining_emission_owner != Some(handler_owner) {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a Deferred response was driven outside its unique nearest static handler owner",
            ));
        }
        if row.vis_origin() != vis_origin {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a handler-owned response row names a different source Vis",
            ));
        }
        self.drive_response_at_source(
            builder, vis_origin, lowered_args, row.operation_root_origin(),
            row.effect_origin(), row.operation(), None, producer_eliminators, row,
        )
    }

    /// Perform a handler-owned Deferred response at its Construct-Vis source
    /// and transfer its exact lexical K through the planned context. The
    /// context returns K's raw result; this drive applies the complete
    /// eliminator run, including the first recorded continuation. In-place
    /// settlement calls `perform_response_at_source` instead of this path.
    fn drive_response_at_source(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        vis_origin: StaticOriginId,
        lowered_args: &[LoweringOperand],
        operation_root_origin: StaticOriginId,
        effect_origin: StaticOriginId,
        planned_operation: ken_host::HostOpV1,
        effect_authority: Option<(ContinuationEmissionOwner, DefiningUnit)>,
        producer_eliminators: Option<&[EliminatorFrame<'_>]>,
        row: &crate::cranelift_backend::planning::DeferredResponseRow,
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        let (body, entry, k_env) = self.perform_response_at_source(
            builder,
            vis_origin,
            lowered_args,
            operation_root_origin,
            effect_origin,
            planned_operation,
            effect_authority,
        )?;
        let owner = self.defining_emission_owner.ok_or_else(|| unsupported(
            LoweringCause::PlannerInvariant, "StaticResponseDeferred",
            "a handler-owned drive transfer has no defining emission owner",
        ))?;
        let Some(record) = self.static_transition_plan
            .handler_resumption_at_vis(vis_origin, owner)?.cloned()
        else {
            // Only a unit-less P1 is unplanned: K runs here under the live
            // stack, as the established one-use tail-resumptive route.
            if row.sub_case()
                != crate::cranelift_backend::planning::DeferredResponseSubCase::NoContinuationUnit
            {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "StaticResponseDeferred",
                    "a handler-owned Deferred response has no planned resumption",
                ));
            }
            if let ResponseKEntry::Worker { worker, boundary_environment } = entry {
                // K's code is its capturing worker: enter it through the
                // worker's declared target with K's parameter, then its
                // captures, exactly as the specialized-closure call arm does.
                let k_inputs = k_env.into_iter().map(|binding| match binding {
                    LoweringEnvironmentBinding::Value(value) => Ok(value),
                    LoweringEnvironmentBinding::StaticWorker(_) => Err(unsupported(
                        LoweringCause::PlannerInvariant, "StaticResponseDeferred",
                        "a checked response K environment contains a non-value binding",
                    )),
                }).collect::<Result<Vec<_>, _>>()?;
                let returned = self.invoke_specialized_closure(
                    builder, boundary_environment, Some(worker), body, &k_inputs,
                )?;
                return match producer_eliminators {
                    Some(eliminators) => self.lower_computational_match_value_composed(
                        builder, RoutedAnswer::direct(returned), eliminators,
                    ),
                    None => Ok(returned),
                };
            }
            let k_body = self.retained_body_occurrence(body)?;
            return match producer_eliminators {
                Some(eliminators) => {
                    let eliminators = eliminators.to_vec();
                    self.lower_computational_producer_expr(builder, k_body, &k_env, &eliminators)
                }
                None => self.lower_expr(builder, k_body, &k_env),
            };
        };
        let route = &record.route;
        if record.row != (row.vis_origin(), row.operation_root_origin(), row.effect_origin())
            || body != route.worker_body_origin || vis_origin != route.vis_origin
            || owner != route.handler
        {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a handler-owned drive's K body or owner is not its recorded route",
            ));
        }
        let Some(eliminators) = producer_eliminators else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a context-transfer drive has no producer eliminator frames",
            ));
        };
        let Some(first) = eliminators.first() else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a context-transfer drive has an empty eliminator run",
            ));
        };
        // Identity, not consumption: the context returns K's raw result,
        // so the first frame still applies to it.
        let EliminatorFrame::Computational(first) = first else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a handler-owned drive's first eliminator is not computational",
            ));
        };
        if first.static_origin != route.continuation_origin {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a planned resumption's first eliminator frame is not its route's continuation",
            ));
        }
        // K's own handler-owned responses must lower under their owner: here,
        // K runs under the live stack, which already threads its continuation.
        if record.execution
            == crate::cranelift_backend::planning::PlannedResumptionExecution::AtHandler
        {
            if matches!(entry, ResponseKEntry::Worker { .. }) {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "StaticResponseDeferred",
                    "a worker-entered response K reached an at-handler route; K's own responses lower under the live stack",
                ));
            }
            let k_body = self.retained_body_occurrence(body)?;
            let eliminators = eliminators.to_vec();
            // CAPACITY step 7b follow-up: `body == route.worker_body_origin`
            // was checked above, so the planner's route names this K root.
            let entry = SourceBodyEntry::enter(self, body)?;
            let lowered = self.lower_computational_producer_expr(builder, k_body, &k_env, &eliminators);
            entry.release(self);
            return lowered;
        }
        if matches!(entry, ResponseKEntry::Worker { .. }) {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a worker-entered response K reached a context transfer planned for its body layout",
            ));
        }
        let k_inputs = k_env.into_iter().map(|binding| match binding {
            LoweringEnvironmentBinding::Value(value) => Ok(value),
            LoweringEnvironmentBinding::StaticWorker(_) => Err(unsupported(
                LoweringCause::PlannerInvariant, "StaticResponseDeferred",
                "a checked response K environment contains a non-value binding",
            )),
        }).collect::<Result<Vec<_>, _>>()?;
        let resumed = self.call_declared_context(
            builder, route.context, body, &k_inputs, None, Some(&route.capture_claims),
            Some(&record),
        )?.0;
        self.lower_computational_match_value_composed(
            builder, RoutedAnswer::direct(resumed), eliminators,
        )
    }

    /// Perform the response's host effect at its Construct-Vis source and
    /// return its exact lexical K body with the environment K is entered with.
    /// The caller decides where K is lowered.
    pub(super) fn perform_response_at_source(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        vis_origin: StaticOriginId,
        lowered_args: &[LoweringOperand],
        operation_root_origin: StaticOriginId,
        effect_origin: StaticOriginId,
        planned_operation: ken_host::HostOpV1,
        effect_authority: Option<(ContinuationEmissionOwner, DefiningUnit)>,
    ) -> Result<(StaticOriginId, ResponseKEntry, Vec<LoweringEnvironmentBinding>), CraneliftBackendError> {
        let [operation, k] = lowered_args else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a handler-owned response Vis does not have one operation and one K",
            ));
        };
        let RuntimeExpr::Construct { args: vis_args, .. } =
            self.static_transition_plan.source_occurrence(vis_origin)?
        else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a handler-owned response row does not name a source Vis",
            ));
        };
        let [operation_source, k_source] = vis_args.as_slice() else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a handler-owned response source does not have one operation and one K",
            ));
        };
        let operation_origin = self
            .static_transition_plan
            .child_static_origin(vis_origin, 0)?;
        if operation_origin != operation_root_origin {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a handler-owned response row disagrees with its operation root",
            ));
        }
        let RuntimeExpr::Construct {
            args: operation_fields,
            ..
        } = operation_source
        else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a handler-owned response operation is not its planned coproduct",
            ));
        };
        let [selected_source] = operation_fields.as_slice() else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a handler-owned response coproduct has no unique selected field",
            ));
        };
        let selected_origin = self
            .static_transition_plan
            .child_static_origin(operation_origin, 0)?;
        let (selected_source, selected_origin) =
            self.selected_operation_source(selected_source, selected_origin)?;
        let RuntimeExpr::Construct {
            args: selected_sources,
            ..
        } = selected_source
        else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a handler-owned response has no selected operation constructor",
            ));
        };

        let selected_fields = match operation {
            LoweringOperand::Carried(operation) => {
                let tag = self.emit_carrier_tag(builder, *operation)?;
                let expected = self
                    .static_transition_plan
                    .constructor_symbol_identity(operation_origin)?
                    .tag_abi_word()?;
                let expected = Self::carrier_identity_immediate(builder, expected);
                let matches = builder.ins().icmp(
                    cranelift_codegen::ir::condcodes::IntCC::Equal,
                    tag,
                    expected,
                );
                Self::require_i64(builder, matches, 1);
                let fields = self.emit_carrier_field_count(builder, *operation)?;
                Self::require_i64(builder, fields, 1);
                let selected = self.emit_carrier_field(builder, *operation, 0)?;
                let selected_tag = self.emit_carrier_tag(builder, selected)?;
                let expected_selected = self
                    .static_transition_plan
                    .constructor_symbol_identity(selected_origin)?
                    .tag_abi_word()?;
                let expected_selected =
                    Self::carrier_identity_immediate(builder, expected_selected);
                let selected_matches = builder.ins().icmp(
                    cranelift_codegen::ir::condcodes::IntCC::Equal,
                    selected_tag,
                    expected_selected,
                );
                Self::require_i64(builder, selected_matches, 1);
                let selected_arity = self.emit_carrier_field_count(builder, selected)?;
                Self::require_i64(
                    builder,
                    selected_arity,
                    i64::try_from(selected_sources.len()).map_err(|_| {
                        unsupported(LoweringCause::Capacity,
                            "StaticResponseDeferred",
                            "a handler-owned response operation arity exceeds the carrier word",
                        )
                    })?,
                );
                (0..selected_sources.len())
                    .map(|position| {
                        self.emit_carrier_field(builder, selected, position)
                            .map(LoweringOperand::Carried)
                    })
                    .collect::<Result<Vec<_>, _>>()?
            }
            LoweringOperand::Specialized(Lowered::Constructor {
                synthesized_identity,
                args,
                ..
            }) => {
                let expected = self
                    .static_transition_plan
                    .constructor_symbol_identity(operation_origin)?;
                if *synthesized_identity != Some(expected) || args.len() != 1 {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "StaticResponseDeferred",
                        "a specialized handler-owned response disagrees with its operation coproduct",
                    ));
                }
                let selected = args[0]
                    .specialized_at("a handler-owned response's selected operation constructor")?;
                let Lowered::Constructor {
                    synthesized_identity,
                    args,
                    ..
                } = selected
                else {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "StaticResponseDeferred",
                        "a specialized handler-owned response has no selected operation constructor",
                    ));
                };
                let expected = self
                    .static_transition_plan
                    .constructor_symbol_identity(selected_origin)?;
                if *synthesized_identity != Some(expected) || args.len() != selected_sources.len() {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "StaticResponseDeferred",
                        "a specialized handler-owned response disagrees with its selected operation",
                    ));
                }
                args.iter()
                    .map(|field| {
                        field
                            .specialized_at("a handler-owned response operation field")
                            .cloned()
                            .map(LoweringOperand::Specialized)
                    })
                    .collect::<Result<Vec<_>, _>>()?
            }
            LoweringOperand::Specialized(_) => {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "StaticResponseDeferred",
                    "a handler-owned response operation is neither carried nor a specialized constructor",
                ));
            }
            LoweringOperand::Residual(_) => return Err(
                CraneliftBackendError::ResidualRepresentationRequired {
                    site: "a handler-owned response operation",
                },
            ),
        };

        let k_origin = self
            .static_transition_plan
            .child_static_origin(vis_origin, 1)?;
        let RuntimeExpr::LexicalClosure {
            captures: source_captures,
            params: source_params,
            ..
        } = k_source
        else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a handler-owned response has no exact lexical K",
            ));
        };
        let expected_k_body = self
            .static_transition_plan
            .child_static_origin(k_origin, 0)?;
        let LoweringOperand::Specialized(Lowered::Closure {
            captures,
            params,
            body,
            boundary_environment,
            worker,
            ..
        }) = k
        else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a handler-owned response K is not its static closure",
            ));
        };
        if params != source_params
            || params.len() != 1
            || *body != expected_k_body
        {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a handler-owned response K disagrees with its exact source closure",
            ));
        }
        // CAPACITY step 7b (Architect evt_182n74qc05pzk): a K naming a
        // capturing worker carries that worker's ABI, never the body's source
        // captures, so the capture count is checked per entry kind.
        let entry = self.response_k_entry(
            k_origin,
            *body,
            *worker,
            *boundary_environment,
            captures.len(),
            source_captures.len(),
        )?;

        let effect = self.retained_body_occurrence(effect_origin)?;
        let RuntimeExpr::Effect {
            family,
            operation,
            capability,
            args,
            ..
        } = effect.expr
        else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a handler-owned response row names no host effect",
            ));
        };
        if *operation != planned_operation {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a driven response row disagrees with its host effect",
            ));
        }
        let effect_env = selected_fields
            .into_iter()
            .map(LoweringEnvironmentBinding::Value)
            .collect::<Vec<_>>();
        let prior_driven_effect = self
            .function_local
            .driven_deferred_response_effect
            .replace(effect.static_origin);
        // A marked bracket's effect owns records under its checked row's base
        // owner, even when this S is emitted in another owner's body. This
        // binding ends before K: its closure and arguments stay copy-lexical.
        let authority = effect_authority
            .map(|(owner, unit)| EffectAuthority::bind(self, owner, unit, effect_origin))
            .transpose()?;
        let response = self.lower_process_host_effect(
            builder,
            family,
            *operation,
            capability.as_ref(),
            args,
            effect.static_origin,
            &effect_env,
        );
        if let Some(authority) = authority {
            authority.release(self);
        }
        self.function_local.driven_deferred_response_effect = prior_driven_effect;
        let response = response?;
        if !matches!(
            response,
            LoweringOperand::Specialized(Lowered::HostResult { .. })
        ) {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a handler-owned response effect did not produce a HostResult",
            ));
        }
        let mut k_env = Vec::with_capacity(captures.len() + 1);
        k_env.push(LoweringEnvironmentBinding::Value(response));
        k_env.extend(
            captures
                .iter()
                .cloned()
                .map(LoweringEnvironmentBinding::Value),
        );
        Ok((*body, entry, k_env))
    }

    /// How a handler-owned response's K is entered (CAPACITY step 7b,
    /// Architect evt_182n74qc05pzk). A K without a worker is entered as its
    /// body with its exact source captures. A K naming a capturing worker is
    /// entered only through that worker's declared target, and only when the
    /// installed body instance builds that worker at K.
    pub(super) fn response_k_entry(
        &self,
        k_origin: StaticOriginId,
        body: StaticOriginId,
        worker: Option<ClosureArgumentSpecializationId>,
        boundary_environment: Option<AggregateOccurrenceId>,
        captures: usize,
        source_captures: usize,
    ) -> Result<ResponseKEntry, CraneliftBackendError> {
        let Some(worker) = worker else {
            if captures != source_captures {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "StaticResponseDeferred",
                    "a handler-owned response K disagrees with its exact source closure",
                ));
            }
            return Ok(ResponseKEntry::Body);
        };
        let built = match self.body_instance {
            Some(instance) => self
                .static_transition_plan
                .capturing_worker_of(instance, k_origin)?,
            None => None,
        };
        if built != Some(worker) {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a handler-owned response K names a worker its instance does not build at K",
            ));
        }
        let target = self
            .function_local
            .capturing_worker_calls
            .get(&worker)
            .ok_or_else(|| unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a handler-owned response K's worker has no declared target in this function",
            ))?;
        if target.origin != body {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticResponseDeferred",
                "a handler-owned response K's worker executes another body",
            ));
        }
        Ok(ResponseKEntry::Worker { worker, boundary_environment })
    }

    fn lower_computational_producer_call(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        static_origin: StaticOriginId,
        callee: &RuntimeExpr,
        args: &[RuntimeExpr],
        producer_env: &[LoweringEnvironmentBinding],
        eliminators: &[EliminatorFrame<'_>],
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        let join_plan = self.consumed_join_plan_token(static_origin)?;
        let callee = self.child_occurrence(static_origin, 0, callee)?;
        let callee = self.lower_expr(builder, callee, producer_env)?;
        match callee {
            LoweringOperand::Specialized(Lowered::DeclarationClosure {
                reference,
                symbol,
                captures,
                params,
                body,
            }) => {
                // `RT-DECL-CLOSURE-PORT` `D4`, consumer 2 of 3.
                let mut call_args = Vec::with_capacity(args.len());
                for (position, argument) in args.iter().enumerate() {
                    let argument = self.child_occurrence(static_origin, 1 + position, argument)?;
                    let argument = self.lower_declaration_argument(builder, reference, position, argument, producer_env)?;
                    if let LoweringEnvironmentBinding::Value(value) = &argument {
                        if let Some(dead) = protocol_only_child(value) {
                            return Ok(dead);
                        }
                    }
                    call_args.push(argument);
                }
                let args = call_args;
                // `RT-DECL-CLOSURE-PORT` `D4`, consumer 2 of 3. The declared
                // unit returns its tree; the pending eliminators still receive
                // it, exactly as the `Closure` arm composes its invocation.
                let returned = self.with_grafted_spine_call_source(static_origin, |this| {
                    this.call_declaration_closure_unit(
                        builder, reference, &symbol, &params, captures, args,
                    )
                })?;
                self.lower_computational_match_value_composed(
                    builder,
                    RoutedAnswer::direct(returned),
                    eliminators,
                )
            }
            LoweringOperand::Specialized(Lowered::Closure {
                captures,
                words: _,
                params,
                body,
                boundary_environment,
                worker,
            }) => {
                if params.len() != args.len() {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ComputationalMatch",
                        format!(
                            "tree producer expects {} args but call provides {}",
                            params.len(),
                            args.len()
                        ),
                    ));
                }
                let mut call_inputs = Vec::with_capacity(args.len());
                for (position, arg) in args.iter().enumerate() {
                    let arg = self.child_occurrence(static_origin, 1 + position, arg)?;
                    let lowered = self.lower_expr(builder, arg, producer_env)?;
                    if let Some(dead) = protocol_only_child(&lowered) {
                        return Ok(dead);
                    }
                    let carried = match lowered {
                        LoweringOperand::Carried(word) => LoweringOperand::Carried(word),
                        LoweringOperand::Residual(residual) => LoweringOperand::Residual(residual),
                        LoweringOperand::Specialized(value) => LoweringOperand::Carried(
                            self.transfer_into_carrier(builder, arg.static_origin, &value)?,
                        ),
                    };
                    call_inputs.push(carried);
                }
                // These operands serve two different roles below: a
                // unit call's ordered inputs, and the prefix of a
                // lexical environment. They stay operands here, and
                // only the environment role crosses the binding
                // authority -- there is no route back the other way.
                call_inputs.extend(captures);
                let returned = self.with_grafted_spine_call_source(static_origin, |this| {
                    this.invoke_specialized_closure(
                        builder,
                        boundary_environment,
                        worker,
                        body,
                        &call_inputs,
                    )
                })?;
                if let Some(row) = self
                    .static_transition_plan
                    .deferred_no_unit_response_in_body(body)?
                {
                    let current_owns_response = self
                        .static_transition_plan
                        .admitted_deferred_handler_owner(&row)?
                        .is_some_and(|owner| self.defining_emission_owner == Some(owner));
                    if current_owns_response {
                        if let Some(owner) = self.defining_emission_owner {
                            if self
                                .static_transition_plan
                                .relay_drive_pair(row.vis_origin(), owner)?
                                .is_some()
                            {
                                return Err(backend(BackendFailure::PlannerInvariant(format!(
                                    "relay: pair minted for a source the handler-owned Deferred drive consumes (arm 6223-unitless, vis {:?}, owner {owner:?})",
                                    row.vis_origin(),
                                ))));
                            }
                        }
                    }
                    if !current_owns_response
                        || handler_owned_deferred_response_mutation_applies(
                            HandlerOwnedDeferredResponseMutation::SuppressUnitlessDrive,
                        )
                    {
                        return self.lower_computational_match_value_composed(
                            builder,
                            RoutedAnswer::direct(returned),
                            eliminators,
                        );
                    }
                    let (returned, route_control) =
                        self.drive_deferred_no_unit_response_call(builder, returned, &row)?;
                    let Some((first, remaining)) = eliminators.split_first() else {
                        return Err(unsupported(LoweringCause::PlannerInvariant,
                            "StaticResponseDeferred",
                            "a unit-less response call has no receiving eliminator",
                        ));
                    };
                    let EliminatorFrame::Computational(first) = first else {
                        return Err(unsupported(LoweringCause::PlannerInvariant,
                            "StaticResponseDeferred",
                            "a unit-less response call is not received by its computational frame",
                        ));
                    };
                    let remaining_origins = remaining
                        .iter()
                        .map(|frame| match frame {
                            EliminatorFrame::Computational(frame) => Ok(frame.static_origin),
                            _ => Err(unsupported(LoweringCause::PlannerInvariant,
                                "StaticResponseDeferred",
                                "a handler-owned Deferred response has a non-computational frame before its owner boundary",
                            )),
                        })
                        .collect::<Result<Vec<_>, _>>()?;
                    let prefix_len = self
                        .static_transition_plan
                        .deferred_response_handler_prefix_len(&row, &remaining_origins)?
                        .ok_or_else(|| {
                            unsupported(LoweringCause::PlannerInvariant,
                                "StaticResponseDeferred",
                                "a unit-less response subtree has no nearest enclosing handler frame",
                            )
                        })?;
                    let local_remaining = remaining.get(..prefix_len).ok_or_else(|| {
                        unsupported(LoweringCause::PlannerInvariant,
                            "StaticResponseDeferred",
                            "a handler-owned response prefix exceeds its eliminator stack",
                        )
                    })?;
                    // A bracket return clause past the handler's prefix stays on the
                    // stack the carried match lowers under, unless the kept prefix
                    // holds a clause of its own, whose settlement carries the outer
                    // frames.
                    // The regions this emission instance lowers (step 7).
                    let placement = self.checked_placement_owner(self.emitting_function_owner)?;
                    let is_clause = |origin: StaticOriginId| {
                        self.bracket_view
                            .regions_at(placement)
                            .any(|region| region.clause_origin() == Some(origin))
                    };
                    let kept_holds_clause = is_clause(first.static_origin)
                        || remaining_origins[..prefix_len].iter().copied().any(is_clause);
                    let outer_holds_clause =
                        remaining_origins[prefix_len..].iter().copied().any(is_clause);
                    let carried_remaining = if kept_holds_clause || !outer_holds_clause {
                        local_remaining
                    } else if handler_owned_deferred_response_mutation_applies(
                        HandlerOwnedDeferredResponseMutation::DropBracketReturnClause,
                    ) {
                        let dropped = &remaining_origins[prefix_len..];
                        record_dropped_bracket_return_clauses(
                            self.bracket_view.regions_at(placement).filter_map(|region| {
                                let clause = region.clause_origin()?;
                                dropped
                                    .contains(&clause)
                                    .then(|| (region.id().ordinal(), clause))
                            }),
                        );
                        local_remaining
                    } else {
                        remaining
                    };
                    return self.lower_carried_computational_match_with_control(
                        builder,
                        returned,
                        route_control,
                        *first,
                        carried_remaining,
                        CarriedRetSinkAuthority::DriveFedCheckedAnswer,
                    );
                }
                self.lower_computational_match_value_composed(
                    builder,
                    RoutedAnswer::direct(returned),
                    eliminators,
                )
            }
            LoweringOperand::Specialized(
                mut callee @ Lowered::ComputationalRecursorClosure { .. },
            ) => {
                let checked_ih_invocation =
                    self.mint_checked_computational_ih_instance(&mut callee)?;
                let (base, boundary) =
                    decompose_computational_recursor(LoweringOperand::Specialized(callee));
                let (activation, invocation) =
                    boundary.expect("recursor closure carries an invocation segment");
                let recursive_unit_body = invocation.recursive_unit_body;
                // `D5a` checkpoint 4 step 1 — read the retained source
                // coordinates BEFORE the segment is installed, beside the
                // existing pre-move field read. Both are facts of the
                // invocation, so both are taken while it is still in hand
                // rather than reconstructed afterwards.
                let carried_coordinates = CarriedInvocationCoordinates::of(&invocation)?;
                let current = active_recursor_frame(eliminators).ok_or_else(|| {
                    unsupported(LoweringCause::PlannerInvariant,
                        "ComputationalRecursor",
                        "recursive producer invocation has no active continuation",
                    )
                })?;
                let _resume = find_continuation_cursor(current, invocation.resume_cursor)
                    .ok_or_else(|| {
                        unsupported(LoweringCause::PlannerInvariant,
                            "ComputationalRecursor",
                            "recursive producer invocation cursor is not active",
                        )
                    })?;
                if !recursor_invocation_is_checked(&invocation) {
                    validate_recursor_invocation_segment(&invocation)?;
                }
                let dynamic_splice_edges = self.take_dynamic_splice_edges(&invocation)?;
                let installed = compose_oriented_subcontinuation(
                    self.oriented_subcontinuation_plan.as_ref(),
                    checked_ih_invocation
                        .or_else(|| self.active_recursive_invocations.last().copied()),
                    activation,
                    invocation,
                    dynamic_splice_edges,
                )?;
                let mut composed = installed_oriented_eliminator_frames(&installed);
                composed.push(EliminatorFrame::InvocationReturn(self.mint_invocation_return_boundary()));
                // ⭐⭐ `AC-C4` — the carried residual resumes the SAME
                // computational eliminator over the carried word, under
                // the same semantic-region bracket the specialized
                // `BoundedNat` arm below uses. ⛔ Not `specialized_at`,
                // ⛔ not a reconstructed `Lowered`, ⛔ not the producer.
                if let LoweringOperand::Carried(word) = base {
                    if let Some(body) = recursive_unit_body {
                        let inputs = args
                            .iter()
                            .enumerate()
                            .map(|(position, arg)| {
                                let arg =
                                    self.child_occurrence(static_origin, 1 + position, arg)?;
                                self.lower_expr(builder, arg, producer_env)
                            })
                            .collect::<Result<Vec<_>, _>>()?;
                        self.enter_oriented_semantic_region(installed.checked);
                        let coordinates = carried_coordinates;
                        let returned = self
                            .with_grafted_spine_call_source(static_origin, |this| {
                                this.call_selected_recursive_position_unit(
                                    builder, body, Some(coordinates), None,
                                    |_, _, _| Ok(inputs.clone()),
                                )
                            })
                            .and_then(|value| {
                                self.lower_computational_match_value_composed(
                                    builder,
                                    RoutedAnswer::direct(value),
                                    &composed,
                                )
                            });
                        self.leave_oriented_semantic_region(installed.checked);
                        let returned = returned?;
                        return self.lower_computational_match_value_composed(
                            builder,
                            RoutedAnswer::direct(returned),
                            eliminators,
                        );
                    }
                    Self::reject_carried_residual_arguments(args.len())?;
                    self.enter_oriented_semantic_region(installed.checked);
                    let returned = self.lower_computational_match_value_composed(
                        builder,
                        RoutedAnswer::direct(LoweringOperand::Carried(word)),
                        &composed,
                    );
                    self.leave_oriented_semantic_region(installed.checked);
                    let returned = returned?;
                    return self.lower_computational_match_value_composed(
                        builder,
                        RoutedAnswer::direct(returned),
                        eliminators,
                    );
                }
                let base = base.specialized_at("a recursor residual in a producer call")?;
                if let Lowered::BoundedNat(predecessor) = base {
                    if !args.is_empty() {
                        return Err(unsupported(LoweringCause::Fragment,
                            "BoundedNat",
                            "structural Nat recursive hypothesis takes no arguments",
                        ));
                    }
                    self.enter_oriented_semantic_region(installed.checked);
                    let returned = self.lower_bounded_nat_computational(
                        builder,
                        predecessor,
                        false,
                        &composed,
                    );
                    self.leave_oriented_semantic_region(installed.checked);
                    let returned = returned?;
                    return self.lower_computational_match_value_composed(
                        builder,
                        RoutedAnswer::direct(returned),
                        eliminators,
                    );
                }
                let Lowered::Closure {
                    captures,
                    words: _,
                    params,
                    body,
                    boundary_environment,
                    worker,
                } = base
                else {
                    return Err(unsupported(LoweringCause::Fragment,
                        "ComputationalMatch",
                        "recursive constructor field is not a closure",
                    ));
                };
                if params.len() != args.len() {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ComputationalMatch",
                        format!(
                            "recursive field expects {} args but call provides {}",
                            params.len(),
                            args.len()
                        ),
                    ));
                }
                let mut call_inputs = Vec::with_capacity(args.len());
                for (position, arg) in args.iter().enumerate() {
                    let arg = self.child_occurrence(static_origin, 1 + position, arg)?;
                    let lowered = self.lower_expr(builder, arg, producer_env)?;
                    if let Some(dead) = protocol_only_child(&lowered) {
                        return Ok(dead);
                    }
                    let carried = match lowered {
                        LoweringOperand::Carried(word) => LoweringOperand::Carried(word),
                        LoweringOperand::Residual(residual) => LoweringOperand::Residual(residual),
                        LoweringOperand::Specialized(value) => LoweringOperand::Carried(
                            self.transfer_into_carrier(builder, arg.static_origin, &value)?,
                        ),
                    };
                    call_inputs.push(carried);
                }
                // Two roles, as above: ordered unit-call inputs, or the
                // prefix of a lexical environment. Only the second
                // crosses the binding authority.
                call_inputs.extend(captures);
                self.enter_oriented_semantic_region(installed.checked);
                let returned = self.with_grafted_spine_call_source(static_origin, |this| {
                    this.invoke_specialized_closure(
                        builder,
                        boundary_environment,
                        worker,
                        body,
                        &call_inputs,
                    )
                })?;
                let returned = self.lower_computational_match_value_composed(
                    builder,
                    RoutedAnswer::direct(returned),
                    &composed,
                );
                self.leave_oriented_semantic_region(installed.checked);
                let returned = returned?;
                self.lower_computational_match_value_composed(
                    builder,
                    RoutedAnswer::direct(returned),
                    eliminators,
                )
            }
            LoweringOperand::Specialized(_) | LoweringOperand::Carried(_) => Err(unsupported(LoweringCause::Fragment,
                "ComputationalMatch",
                "tree producer callee is not a closure",
            )),
            LoweringOperand::Residual(_) => Err(unsupported(LoweringCause::Fragment,
                "ComputationalMatch",
                "tree producer callee is not a closure",
            )),
        }
    }

    #[deny(unreachable_patterns)]
    fn lower_computational_producer_match(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        static_origin: StaticOriginId,
        scrutinee: &RuntimeExpr,
        producer_cases: &[crate::RuntimeMatchCase],
        borrowed_lane: crate::BorrowedLaneAdmission,
        producer_default: &RuntimeTrap,
        producer_env: &[LoweringEnvironmentBinding],
        eliminators: &[EliminatorFrame<'_>],
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        let scrutinee = self.child_occurrence(static_origin, 0, scrutinee)?;
        let producer_route = self.process_object
            && !self
                .static_transition_plan
                .checked_ih_environment_transport_source_identities()
                .is_empty();
        if producer_route {
            let mut composed = Vec::with_capacity(eliminators.len() + 1);
            composed.push(EliminatorFrame::Ordinary(OrdinaryEliminatorFrame {
                cases: producer_cases,
                borrowed_lane,
                default: producer_default,
                env: producer_env,
                static_origin,
                retained_scrutinee_index: None,
                deferred_constructor_case: None,
            }));
            composed.extend_from_slice(eliminators);
            return self.lower_computational_producer_expr(
                builder,
                scrutinee,
                producer_env,
                &composed,
            );
        }
        // The checked ExitCode outer family needs its constructor in each
        // inner arm before the standalone NativeScalarPair join. Other families
        // retain the prior lowering path until each has its own parity case.
        if let RuntimeExpr::Match {
            scrutinee: inner,
            cases: inner_cases,
            default: inner_default,
            borrowed_lane: inner_borrowed_lane,
        } = scrutinee.expr
        {
            let symbols = &self.process_symbols;
            let all_in = |family: &[&RuntimeSymbol]| {
                producer_cases
                    .iter()
                    .all(|case| family.iter().any(|symbol| &case.constructor == *symbol))
            };
            let outer_needs_composition = !producer_cases.is_empty()
                && all_in(&[&symbols.exit_success, &symbols.exit_failure]);
            if outer_needs_composition {
                #[cfg(any(test, feature = "px8-ds-test-support"))]
                note_exit_code_case_of_case_route();
                let inner_scrutinee = self.child_occurrence(scrutinee.static_origin, 0, inner)?;
                let mut composed = Vec::with_capacity(eliminators.len() + 2);
                composed.push(EliminatorFrame::Ordinary(OrdinaryEliminatorFrame {
                    cases: inner_cases,
                    borrowed_lane: *inner_borrowed_lane,
                    default: inner_default,
                    env: producer_env,
                    static_origin: scrutinee.static_origin,
                    retained_scrutinee_index: None,
                    deferred_constructor_case: None,
                }));
                composed.push(EliminatorFrame::Ordinary(OrdinaryEliminatorFrame {
                    cases: producer_cases,
                    borrowed_lane,
                    default: producer_default,
                    env: producer_env,
                    static_origin,
                    retained_scrutinee_index: None,
                    deferred_constructor_case: None,
                }));
                composed.extend_from_slice(eliminators);
                return self.lower_computational_producer_expr(
                    builder,
                    inner_scrutinee,
                    producer_env,
                    &composed,
                );
            }
        }
        let selected = self.lower_expr(builder, scrutinee, producer_env)?;
        let lower_carrier = |this: &mut Self, builder: &mut FunctionBuilder<'_>, word| {
            if !eliminators.is_empty() {
                this.carried_suffix_reentries += 1;
                if this.carried_suffix_reentries > CARRIED_SUFFIX_REENTRY_LIMIT {
                    this.carried_suffix_reentries -= 1;
                    return Err(unsupported(LoweringCause::Capacity,
                        "BoundaryCarrier",
                        "a carried producer match's pending eliminators exceeded the bounded re-entry depth",
                    ));
                }
            }
            let eliminated = this.lower_carried_match(
                builder, word, producer_cases, borrowed_lane, producer_default, static_origin, producer_env,
                Some(eliminators),
            );
            if !eliminators.is_empty() {
                this.carried_suffix_reentries -= 1;
            }
            return eliminated;
        };
        let (constructor, args) = match MatchScrutinee::classify(selected) {
            MatchScrutinee::Carried(word) => return lower_carrier(self, builder, word),
            MatchScrutinee::Residual(residual) => {
                let word = self.decode_residual_child(builder, residual)?;
                return lower_carrier(self, builder, word);
            }
            MatchScrutinee::Bool { value, known } => {
                let true_case = producer_cases
                    .iter()
                    .enumerate()
                    .find(|(_, case)| case.binders == 0 && case.constructor.ends_with("::Bool::True"));
                let false_case = producer_cases
                    .iter()
                    .enumerate()
                    .find(|(_, case)| case.binders == 0 && case.constructor.ends_with("::Bool::False"));
                let (Some(true_case), Some(false_case)) = (true_case, false_case) else {
                    return Err(unsupported(LoweringCause::Fragment,
                        "ComputationalMatch",
                        "Bool tree producer requires True and False cases",
                    ));
                };
                if let Some(known) = known {
                    let (index, case) = if known { true_case } else { false_case };
                    self.disposition_statically_unselected_match_cases(static_origin, Some(index))?;
                    let body = self.case_body_occurrence(static_origin, index, &case.body)?;
                    return self.lower_computational_producer_expr(
                        builder,
                        body,
                        producer_env,
                        eliminators,
                    );
                }
                // Use local value lanes when the suffix follows the join.
                let (arm_suffix, after_join) = self.join_once_suffix(static_origin, eliminators);
                let join_plan =
                    self.consumed_composed_join_plan_token(static_origin, arm_suffix)?;
                let true_block = builder.create_block();
                let false_block = builder.create_block();
                let merge = join_plan
                    .has_continuing_predecessor
                    .then(|| builder.create_block());
                if let Some(merge) = merge {
                    self.append_planned_join_params(builder, merge, &join_plan);
                }
                builder.ins().brif(value, true_block, &[], false_block, &[]);
                let mut merge_kind = None;
                for (block, (index, producer_case)) in
                    [(true_block, true_case), (false_block, false_case)]
                {
                    builder.switch_to_block(block);
                    let body = self.case_body_occurrence(static_origin, index, &producer_case.body)?;
                    let lowered = self.lower_join_arm(builder, body, producer_env, arm_suffix)?;
                    if self.seal_source_trap_branch(builder, &lowered)? {
                        continue;
                    }
                    let merge = merge.ok_or_else(|| {
                        backend_module(LoweringCause::PlannerInvariant,
                            "join plan omitted a producer Bool Match merge despite a \
                             continuing predecessor"
                                .to_string(),
                        )
                    })?;
                    self.jump_planned_join_arm(
                        builder,
                        merge,
                        &join_plan,
                        body.static_origin,
                        lowered,
                        &mut merge_kind,
                        "ComputationalMatch",
                    )?;
                }
                let Some(merge) = merge else {
                    let unreachable = builder.create_block();
                    builder.switch_to_block(unreachable);
                    return Ok(LoweringOperand::Specialized(Lowered::Trap(
                        producer_default.clone(),
                    )));
                };
                return self.finish_planned_join_then(
                    builder,
                    merge,
                    &join_plan,
                    merge_kind,
                    "ComputationalMatch",
                    after_join,
                );
            }
            MatchScrutinee::HostResult {
                success,
                error,
                ok,
                err_constructor,
                ok_constructor,
            } => {
                let (arm_suffix, after_join) = self.join_once_suffix(static_origin, eliminators);
                let join_plan =
                    self.consumed_composed_join_plan_token(static_origin, arm_suffix)?;
                let ok_block = builder.create_block();
                let err_block = builder.create_block();
                let merge = join_plan
                    .has_continuing_predecessor
                    .then(|| builder.create_block());
                if let Some(merge) = merge {
                    self.append_planned_join_params(builder, merge, &join_plan);
                }
                builder.ins().brif(success, ok_block, &[], err_block, &[]);
                let mut merge_kind = None;
                for (block, constructor, payload) in [
                    (ok_block, ok_constructor.as_str(), *ok),
                    (err_block, err_constructor.as_str(), *error),
                ] {
                    builder.switch_to_block(block);
                    let lowered = if let Some((index, producer_case)) =
                        dynamic_host_result_producer_case(producer_cases, constructor)?
                    {
                        let case_env = env_with([payload], producer_env);
                        let body =
                            self.case_body_occurrence(static_origin, index, &producer_case.body)?;
                        self.lower_join_arm(builder, body, &case_env, arm_suffix)?
                    } else {
                        LoweringOperand::Specialized(Lowered::Trap(producer_default.clone()))
                    };
                    if self.seal_source_trap_branch(builder, &lowered)? {
                        continue;
                    }
                    let merge = merge.ok_or_else(|| {
                        backend_module(LoweringCause::PlannerInvariant,
                            "join plan omitted a producer HostResult merge despite a \
                             continuing predecessor"
                                .to_string(),
                        )
                    })?;
                    self.jump_planned_join_arm(
                        builder,
                        merge,
                        &join_plan,
                        static_origin,
                        lowered,
                        &mut merge_kind,
                        "ComputationalMatch",
                    )?;
                }
                let Some(merge) = merge else {
                    let unreachable = builder.create_block();
                    builder.switch_to_block(unreachable);
                    return Ok(LoweringOperand::Specialized(Lowered::Trap(
                        producer_default.clone(),
                    )));
                };
                return self.finish_planned_join_then(
                    builder,
                    merge,
                    &join_plan,
                    merge_kind,
                    "ComputationalMatch",
                    after_join,
                );
            }
            MatchScrutinee::BorrowedOption {
                present,
                value,
                none,
                some,
            } => {
                return self.lower_borrowed_option_selection(
                    builder, present, value, &none, &some, producer_cases, producer_default,
                    static_origin, producer_env, OptionSelectionMode::ComposedContinuation { eliminators },
                );
            }
            MatchScrutinee::DynamicConstructor(dynamic) => {
                return self.lower_dynamic_constructor_match(
                    builder,
                    dynamic,
                    DynamicConstructorContinuation::Producer {
                        cases: producer_cases,
                        default: producer_default,
                        env: producer_env,
                        static_origin,
                        eliminators,
                    },
                );
            }
            MatchScrutinee::BoundedNat(nat) => {
                let frame = OrdinaryEliminatorFrame {
                    cases: producer_cases,
                    borrowed_lane,
                    default: producer_default,
                    env: producer_env,
                    static_origin,
                    retained_scrutinee_index: None,
                    deferred_constructor_case: None,
                };
                let mut composed = Vec::with_capacity(eliminators.len() + 1);
                composed.push(EliminatorFrame::Ordinary(frame));
                composed.extend_from_slice(eliminators);
                return self.lower_bounded_nat_computational(builder, nat, false, &composed);
            }
            MatchScrutinee::StructuralNat(nat) => {
                let frame = OrdinaryEliminatorFrame {
                    cases: producer_cases,
                    borrowed_lane,
                    default: producer_default,
                    env: producer_env,
                    static_origin,
                    retained_scrutinee_index: None,
                    deferred_constructor_case: None,
                };
                let mut composed = Vec::with_capacity(eliminators.len() + 1);
                composed.push(EliminatorFrame::Ordinary(frame));
                composed.extend_from_slice(eliminators);
                return self.lower_bounded_nat_computational(
                    builder,
                    BoundedNatV1::derived_from_validated(nat.value),
                    true,
                    &composed,
                );
            }
            MatchScrutinee::Constructor { constructor, args, .. } => (constructor, args),
            MatchScrutinee::RecursiveBackedge
            | MatchScrutinee::BorrowedNativeValue { .. }
            | MatchScrutinee::ProcessExitStatus { .. }
            | MatchScrutinee::Opaque(_) => return Err(unsupported(LoweringCause::Fragment,
                "ComputationalMatch",
                "tree-producing match scrutinee is not Bool or a constructor",
            )),
        };
        let Some((case_index, producer_case)) = producer_cases
            .iter()
            .enumerate()
            .find(|(_, case)| case.constructor == constructor)
        else {
            self.disposition_statically_unselected_match_cases(static_origin, None)?;
            return Ok(LoweringOperand::Specialized(Lowered::Trap(
                producer_default.clone(),
            )));
        };
        self.disposition_statically_unselected_match_cases(static_origin, Some(case_index))?;
        if producer_case.binders != args.len() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ComputationalMatch",
                "tree-producing match constructor arity changed",
            ));
        }
        #[cfg(test)]
        record_d2k_owner_event(D2kOwnerEvent::StaticMatchBinderDescent {
            site: "bound_constructor_fields@producer-env",
            eliminated_origin: static_origin,
        });
        let case_env = self.bound_constructor_fields(&args, producer_env)?;
        let body = self.case_body_occurrence(static_origin, case_index, &producer_case.body)?;
        self.lower_computational_producer_expr(builder, body, &case_env, eliminators)
    }

    fn lower_computational_producer_construct<'b>(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        static_origin: StaticOriginId,
        constructor: &RuntimeSymbol,
        args: &[RuntimeExpr],
        producer_env: &[LoweringEnvironmentBinding],
        eliminators: &[EliminatorFrame<'b>],
    ) -> Result<ProducerTrampolineStep<'b>, CraneliftBackendError> {
        let physical = self.checked_placement_owner(self.emitting_function_owner)?;
        if let Some(region) = self.bracket_view.settlement_for(
            static_origin, physical,
        )?.cloned() {
            match region.mode() {
                BracketSettlementMode::InPlace if handler_owned_deferred_response_mutation_applies(
                    HandlerOwnedDeferredResponseMutation::SuppressBracketInPlaceContinuation,
                ) => {}
                BracketSettlementMode::InPlace | BracketSettlementMode::Deferred if region.row().is_some() => {
                    self.require_root_deferred_local_settlement(&region)?;
                    let lowered_args = match self.lower_construct_arguments(builder, static_origin, args, producer_env)? {
                        std::ops::ControlFlow::Break(dead) => return Ok(ProducerTrampolineStep::ordinary(dead)),
                        std::ops::ControlFlow::Continue(args) => args,
                    };
                    let (body, env) =
                        self.settle_bracket_at_source(builder, &region, &lowered_args)?;
                    // CAPACITY step 7b follow-up: the K root entered below must
                    // be the one the planner's row names.
                    if !region.row().is_some_and(|row| row.k_body_origin() == body) {
                        return Err(Self::bracket_error("a settled bracket K is not its row's K body"));
                    }
                    if let Some(value) = self.transfer_bracket_k(builder, &region, body, &env, producer_env)? {
                        let value = self.continue_joined_operand(builder, value, Some(eliminators))?;
                        return Ok(ProducerTrampolineStep::ordinary(value));
                    }
                    return Ok(ProducerTrampolineStep::Continue(Box::new(
                        ProducerTrampolineWork::LexicalK {
                            body,
                            env,
                            eliminators: eliminators.to_vec(),
                        },
                    )));
                }
                BracketSettlementMode::InPlace => return Err(backend_module(
                    LoweringCause::PlannerInvariant,
                    "an InPlace bracket has no response row".to_string(),
                )),
                BracketSettlementMode::Deferred => {
                    self.require_deferred_settlement_driver()?;
                    self.bracket_ledger.consume_settlement(region.id(), region.mode(),
                        region.body_exit(), static_origin)?;
                    self.bracket_ledger.consume_outcome_merge(region.id(), region.outcome_merge())?;
                    self.bracket_ledger.consume_resume(region.id(), region.resume())?;
                    // The existing producer deforestation continues below this claim.
                }
            }
        }
        let eliminator = eliminators[0];
        if let Some(row) = self
            .static_transition_plan
            .deferred_response_at_vis(static_origin)?
        {
            let current_owns_response = self
                .static_transition_plan
                .bounded_deferred_response_handler_owner(&row)?
                .is_some_and(|owner| self.defining_emission_owner == Some(owner));
            if current_owns_response {
                if let Some(owner) = self.defining_emission_owner {
                    if self
                        .static_transition_plan
                        .relay_drive_pair(static_origin, owner)?
                        .is_some()
                    {
                        return Err(backend(BackendFailure::PlannerInvariant(format!(
                            "relay: pair minted for a source the handler-owned Deferred drive consumes (arm 6987-bounded, vis {static_origin:?}, owner {owner:?})",
                        ))));
                    }
                }
            }
            if current_owns_response
                && !handler_owned_deferred_response_mutation_applies(
                    HandlerOwnedDeferredResponseMutation::SuppressLocalContinuationDrive,
                )
            {
                let lowered_args = match self.lower_construct_arguments(builder, static_origin, args, producer_env)? {
                    std::ops::ControlFlow::Break(dead) => return Ok(ProducerTrampolineStep::ordinary(dead)),
                    std::ops::ControlFlow::Continue(args) => args,
                };
                let resumed = self.drive_handler_owned_deferred_response(
                    builder,
                    static_origin,
                    &lowered_args,
                    &row,
                    Some(eliminators),
                )?;
                return Ok(ProducerTrampolineStep::ordinary(resumed));
            }
        }
        // An admitted relay source stays under its enclosing eliminator:
        // fusion selects the producer path, and its installed response owner
        // performs the effect. The handler-owned Deferred route above retains
        // precedence and its own inline K, but there is no relay drive here.
        let terminal_exit = constructor == &self.process_symbols.exit_success
            || constructor == &self.process_symbols.exit_failure;
        let itree_frame = match eliminator {
            EliminatorFrame::Computational(frame) => floor_itree_frame_has_case(
                &self.process_symbols,
                frame.cases.iter().map(|case| &case.constructor),
            ),
            EliminatorFrame::Ordinary(frame) => floor_itree_frame_has_case(
                &self.process_symbols,
                frame.cases.iter().map(|case| &case.constructor),
            ),
            EliminatorFrame::PendingLet(_) => {
                unreachable!("pending Let continuations are consumed before dispatch")
            }
            EliminatorFrame::InvocationReturn(_) => false,
            EliminatorFrame::Active(_) => false,
        };
        if terminal_exit && itree_frame {
            return self.lower_producer_terminal_exit(builder, static_origin, constructor, args, producer_env);
        }
        if matches!(eliminator, EliminatorFrame::InvocationReturn(_)) {
            return self.lower_producer_invocation_result(builder, static_origin, constructor, args, producer_env);
        }
        if let EliminatorFrame::Active(active) = eliminator {
            return self.lower_producer_active_transport(builder, static_origin, args, producer_env, active);
        }
        // `D3` retains the selected computational case facts: the
        // claim at the producer occurrence below needs the case index
        // and that case's ruled recursive positions, and re-selecting
        // them later would be a second selection authority.
        let mut selected_computational: Option<(StaticOriginId, usize, Vec<usize>)> = None;
        let (case_body, argument_binder_offset) = match eliminator {
            EliminatorFrame::Computational(eliminator) => {
                let (case_index, case) = match eliminator
                    .cases
                    .iter()
                    .enumerate()
                    .find(|(_, case)| case.constructor == *constructor)
                {
                    Some(selected) => selected,
                    None => {
                        self.disposition_statically_unselected_match_cases(
                            eliminator.static_origin,
                            None,
                        )?;
                        return Ok(ProducerTrampolineStep::ordinary(
                            LoweringOperand::Specialized(Lowered::Trap(eliminator.default.clone())),
                        ));
                    }
                };
                self.disposition_statically_unselected_match_cases(
                    eliminator.static_origin,
                    Some(case_index),
                )?;
                if case.argument_binders != args.len() {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ComputationalMatch",
                        format!(
                            "case {} expects {} constructor arguments but value has {}",
                            case.constructor,
                            case.argument_binders,
                            args.len()
                        ),
                    ));
                }
                let mut seen = BTreeSet::new();
                for position in case.recursive_positions.iter().copied() {
                    if !seen.insert(position) || position >= args.len() {
                        return Err(unsupported(LoweringCause::PlannerInvariant,
                            "ComputationalMatch",
                            format!(
                                "case {} has malformed recursive position {position}",
                                case.constructor
                            ),
                        ));
                    }
                }
                selected_computational = Some((
                    eliminator.static_origin,
                    case_index,
                    case.recursive_positions.clone(),
                ));
                (
                    self.case_body_occurrence(eliminator.static_origin, case_index, &case.body)?,
                    case.recursive_positions.len(),
                )
            }
            EliminatorFrame::Ordinary(eliminator) => {
                let (case_index, case) = match select_ordinary_case(eliminator, constructor) {
                    Ok(selected) => selected,
                    Err(trap) => {
                        self.disposition_statically_unselected_match_cases(
                            eliminator.static_origin,
                            None,
                        )?;
                        return Ok(ProducerTrampolineStep::ordinary(
                            LoweringOperand::Specialized(Lowered::Trap(trap)),
                        ));
                    }
                };
                self.disposition_statically_unselected_match_cases(
                    eliminator.static_origin,
                    Some(case_index),
                )?;
                if case.binders != args.len() {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "Match",
                        format!(
                            "case {} expects {} binders but constructor has {} args",
                            case.constructor,
                            case.binders,
                            args.len()
                        ),
                    ));
                }
                (
                    self.case_body_occurrence(eliminator.static_origin, case_index, &case.body)?,
                    0,
                )
            }
            EliminatorFrame::PendingLet(_) => {
                unreachable!("pending Let continuations are consumed before dispatch")
            }
            EliminatorFrame::InvocationReturn(_) => {
                unreachable!("invocation returns are consumed before dispatch")
            }
            EliminatorFrame::Active(_) => {
                unreachable!("active continuation cursors do not consume constructors")
            }
        };

        // The bridge eliminator's cases live in the selected case body
        // itself (`immediate_binder_eliminator` matches only a body that
        // IS a match), so that body's origin is their parent.
        let bridge =
            immediate_binder_eliminator(case_body.expr, argument_binder_offset, args.len());
        let bridge =
            bridge.filter(|(field, _)| requires_heterogeneous_deforestation(&args[*field]));

        if let Some((field, consumer)) = bridge {
            return self.lower_producer_constructor_bridge(
                builder, static_origin, constructor, args, producer_env, eliminators,
                case_body, field, consumer, selected_computational.as_ref(),
            );
        }

        let lowered_args = match self.lower_construct_arguments(builder, static_origin, args, producer_env)? {
            std::ops::ControlFlow::Break(dead) => return Ok(ProducerTrampolineStep::ordinary(dead)),
            std::ops::ControlFlow::Continue(args) => args,
        };

        // `RT-CONTSPEC-ACTIVATE` `D3` — THE PRODUCER OCCURRENCE.
        //
        // Fields are lowered; nothing has been transferred into a
        // carrier and the identity-erasing join has not run. This is
        // the seat where the four-field selector's operands all exist
        // and where the exact token is claimed at most once.
        let mut continuation_result: Option<ClaimedContinuationResult> = None;
        if let Some((frame_origin, case_index, recursive_positions)) =
            selected_computational.as_ref()
        {
            // ---- `D3` — THE OUTER-REALIZATION DISPATCH, before any
            // ---- ordinary continuation-call resolution or emission.
            //
            // `evt_2564nv6yqqs2q`. The field run above is complete and
            // nothing has been emitted for this seat yet, which is the
            // measured precondition the ruling turns on. An `R` identity
            // is realized here, once, by calling the already-declared
            // fused target; the fused function computes the whole
            // composed region, so its result IS this seat's result and
            // the eliminator below must not run over it a second time.
            for position in recursive_positions.iter().copied() {
                if let Some(realized) = self.dispatch_fusion_owned_outer_realization(
                    builder,
                    static_origin,
                    *frame_origin,
                    *case_index,
                    position,
                    &lowered_args,
                    producer_env,
                )? {
                    return Ok(ProducerTrampolineStep::ordinary(realized));
                }
            }
            for position in recursive_positions.iter().copied() {
                // `D9` — the WHOLE lowered field run is handed down; the
                // ordinary run is assembled from the planner's envelope
                // at the one seat that resolves the unit.
                //
                // ⛔ This site used to build the run itself, filtering
                // out the recursive field, under a comment claiming
                // *"worker captures follow in capture-ordinal order"*.
                // They did not: nothing here or downstream appended
                // them, so a continuation whose selected worker had
                // captures was called with its declared parameter tail
                // unfilled.
                // A claim with a planned binding consumes the Vis constructor;
                // every admitted relay edge was required to have a performing
                // owner during planning, before this lowering seat runs.
                if let Some(returned) = self.claim_and_call_continuation(
                    builder,
                    static_origin,
                    *frame_origin,
                    *case_index,
                    position,
                    &lowered_args,
                    producer_env,
                    eliminators,
                )? {
                    // The call's own value is the result after the
                    // consumed computational frame, and it is never
                    // discarded: it is handed to the frame consumption
                    // in place of the constructor that would have been
                    // produced. Returning it directly here would skip
                    // the frame's planned-join disposition, which the
                    // emitter accounts for separately.
                    continuation_result = Some(returned);
                }
            }
        }
        // A claimed continuation result replaces this producer
        // constructor. Building the raw constructor first is both
        // semantically dead and unsound for a functional recursive
        // field: it offers the raw closure to boundary transfer before
        // the call result can substitute it. A checked-IH transport
        // adds the exact two-endpoint closure below; ordinary claimed
        // continuations take the same no-eager-construction rule.
        if let Some(claimed) = continuation_result.take() {
            let destination_owner = self.defining_emission_owner.ok_or_else(|| {
                unsupported(LoweringCause::PlannerInvariant,
                    "CheckedIhEnvironmentTransport",
                    "a claimed continuation result reached a constructor with no emission owner",
                )
            })?;
            if let Some(transport) = self
                .static_transition_plan
                .checked_ih_environment_transport(
                    destination_owner,
                    static_origin,
                    claimed.recursive_position,
                    claimed.identity.target(),
                )?
            {
                let child_origin = self
                    .static_transition_plan
                    .child_static_origin(static_origin, transport.recursive_position() as usize)?;
                if child_origin != transport.seat()
                    || transport.destination_owner() != destination_owner
                    || transport.destination_construct_origin() != static_origin
                {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "CheckedIhEnvironmentTransport",
                        "the authorized transport's stable closure seat or destination endpoint disagrees with the crossing being lowered",
                    ));
                }
                if !matches!(&claimed.answer.value, LoweringOperand::Carried(_)) {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "CheckedIhEnvironmentTransport",
                        "the force-materialized checked-IH environment did not return a carrier word to its authorized crossing",
                    ));
                }
            }
            return Ok(self.continue_composed_value(claimed.answer, eliminators));
        }

        let produced = if lowered_args.iter().any(|argument| match argument {
            LoweringOperand::Carried(_) => true,
            LoweringOperand::Residual(_) => true,
            LoweringOperand::Specialized(_) => false,
        }) {
            LoweringOperand::Carried(self.transfer_constructor_operands(
                builder,
                static_origin,
                constructor,
                &lowered_args,
                Some(producer_env),
            )?)
        } else {
            let template = Lowered::Constructor {
                constructor: constructor.clone(),
                // Carry the plan's already-resolved source identity with
                // the template.  A later unit boundary may receive this
                // result after nested producer traversal, where the
                // caller occurrence is not the constructor occurrence
                // and therefore cannot lawfully re-query its atom.
                synthesized_identity: Some(
                    self.static_transition_plan
                        .constructor_symbol_identity(static_origin)?,
                ),
                // `D7` -- the allocation lane is the second fact resolved
                // at the producer and carried with the template.
                occurrence: Some(self.static_transition_plan.source_aggregate_occurrence_in_body(self.body_raw_owner,
                    static_origin,
                    PlannedAggregateShape::Constructor,
                )?),
                args: specialized_constructor_fields_at(&lowered_args, "a constructor argument")?,
            };
            if self.constructor_template_obligated(&template)? {
                LoweringOperand::Carried(self.transfer_constructor_operands(
                    builder,
                    static_origin,
                    constructor,
                    &lowered_args,
                    Some(producer_env),
                )?)
            } else {
                LoweringOperand::Specialized(template)
            }
        };
        // `D6a` upstream half -- ordinary evaluation STARTS direct and
        // the exact producer RAISES it. ⛔ Not a default written at the
        // consumer: a site that hard-codes `DirectScrutinee` on a path an
        // exact call result reaches would erase the fact being transported.
        let answer = RoutedAnswer::direct(produced);
        Ok(self.continue_composed_value(answer, eliminators))
    }

    #[inline(never)]
    #[track_caller]
    fn lower_producer_constructor_bridge<'b>(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        static_origin: StaticOriginId,
        constructor: &RuntimeSymbol,
        args: &[RuntimeExpr],
        producer_env: &[LoweringEnvironmentBinding],
        eliminators: &[EliminatorFrame<'b>],
        case_body: SourceOccurrence<'_>,
        field: usize,
        consumer: ImmediateBinderEliminator<'_>,
        selected_computational: Option<&(StaticOriginId, usize, Vec<usize>)>,
    ) -> Result<ProducerTrampolineStep<'b>, CraneliftBackendError> {
        let eliminator = eliminators[0];
        let lowered_prefix = args[..field]
            .iter()
            .enumerate()
            .map(|(position, arg)| {
                let arg = self.child_occurrence(static_origin, position, arg)?;
                self.lower_expr(builder, arg, producer_env)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let prefix_trap = lowered_prefix.iter().find_map(|value| match value {
            LoweringOperand::Specialized(Lowered::Trap(trap)) => Some(trap),
            LoweringOperand::Residual(_) => None,
            LoweringOperand::Specialized(_) | LoweringOperand::Carried(_) => None,
        });
        if let Some(trap) = prefix_trap {
            return Ok(ProducerTrampolineStep::ordinary(
                LoweringOperand::Specialized(Lowered::Trap(trap.clone())),
            ));
        }

        let splice_caller = active_recursor_frame(&eliminators[1..]);
        let mut selected_ancestry = splice_caller
            .map(|active| active.selected_ancestry.to_vec())
            .unwrap_or_default();
        if let EliminatorFrame::Computational(frame) = eliminator {
            selected_ancestry.push(frame.provenance);
        }
        let mut pending: Vec<_> = eliminators[1..]
            .iter()
            .copied()
            .filter(|frame| !matches!(frame, EliminatorFrame::Active(_)))
            .collect();
        if let Some(active) = splice_caller {
            pending.extend_from_slice(active.pending);
        }
        let selected_active = ActiveContinuationFrame {
            activation: self.mint_continuation_activation(),
            cursor: self.mint_continuation_cursor(),
            parent: splice_caller.and_then(|active| active.parent),
            pending: &pending,
            selected_ancestry: &selected_ancestry,
            source_lineage: splice_caller
                .map(|active| active.source_lineage)
                .unwrap_or(&[]),
            source_selected_cursor: splice_caller
                .and_then(|active| active.source_selected_cursor),
            selected_scope: splice_caller.and_then(|active| active.selected_scope),
        };
        // ⭐ The prefix rebuilds the enclosing constructor's own
        // **template** below (`outer_scrutinee`), so it is a
        // specialized-only surface, not a spine edge.
        let lowered_prefix =
            specialized_operands_at(&lowered_prefix, "a deferred constructor prefix")?;
        let deferred = DeferredConstructorCaseEnvironment {
            constructor,
            lowered_prefix: &lowered_prefix,
            selected_field: field,
            trailing_fields: &args[field + 1..],
            construct_origin: static_origin,
            producer_env,
            outer_eliminator: eliminator,
            splice_caller,
            selected_active,
        };
        let mut composed = Vec::with_capacity(2);
        composed.push(match consumer {
            ImmediateBinderEliminator::Computational { cases, default } => {
                // `D8m` — which arm this composed site took, at the
                // one place that knows.
                #[cfg(test)]
                crate::cranelift_backend::lowering::record_d8m_bridge_arm(
                    self.defining_function_id,
                    crate::cranelift_backend::lowering::D8mBridgeArm::Computational,
                );
                EliminatorFrame::Computational(ComputationalEliminatorFrame {
                    cases,
                    default,
                    env: &[],
                    static_origin: case_body.static_origin,
                    retained_scrutinee_index: None,
                    deferred_constructor_case: Some(&deferred),
                    provenance: self.mint_recursor_frame_provenance(),
                    // `D8m` — an UNWRAPPED bridge stays all-None.
                    // The source declared no frame here, so there is
                    // none to preserve, and inventing one is exactly
                    // what this checkpoint forbids.
                    checked_frame_id: None,
                    checked_invocation_id: None,
                    checked_invocation_source: None,
                    checked_invocation_depth: 0,
                    answer_route: SourceComputationalAnswerRoute::DirectScrutinee,
                })
            }
            // ⭐⭐ `D8m` — THE SOURCE FRAME, PRESERVED THROUGH THE
            // BRIDGE.
            //
            // ⛔ Entered and consumed through the EXISTING pair, and
            // only here, after the existing gates have already
            // selected the bridge. That is deliberate: the
            // consumption path is where the fingerprint agreement
            // and the consumed-once law live, so routing through it
            // means this adds no second validator and cannot drift
            // from the one the direct path uses.
            ImmediateBinderEliminator::CheckedComputational {
                frame_id,
                cases,
                default,
            } => {
                #[cfg(test)]
                crate::cranelift_backend::lowering::record_d8m_bridge_arm(
                    self.defining_function_id,
                    crate::cranelift_backend::lowering::D8mBridgeArm::CheckedComputational,
                );
                self.enter_checked_subcontinuation_frame(builder, frame_id)?;
                // ⛔ `D8m` — CONSUME WITH A SHAPE THE SOURCE MATCH
                // DOES NOT CARRY, under test only. Same marker, same
                // cases, one field of the default changed: the
                // consumption law must refuse, which is what makes
                // "the bridge is held to the match the marker
                // wrapped" a measured fact rather than a reading of
                // the call site.
                let consumed_default = default;
                #[cfg(test)]
                let foreign_default = RuntimeTrap {
                    code: default.code.clone(),
                    message: format!("{} foreign", default.message),
                };
                #[cfg(test)]
                let consumed_default = if d8m_foreign_consumed_shape() {
                    &foreign_default
                } else {
                    consumed_default
                };
                // ⭐ `D8m` — the SAME derivation the direct path
                // uses, whole. All four facts, not the id alone.
                let checked = self.checked_computational_frame(builder, cases, consumed_default)?;
                // ⛔ `D8m` — SUPPRESS THE TRANSPORTED TUPLE, under
                // test only. The marker is still entered and
                // consumed above, so the plan side is untouched and
                // only the transport is withheld: the bridge then
                // carries what it carried before this checkpoint,
                // and the detached-frame refusal must come back.
                #[cfg(test)]
                let checked = if d8m_suppress_transported_tuple() {
                    CheckedComputationalFrame {
                        id: None,
                        invocation_id: None,
                        invocation_source: None,
                        invocation_depth: 0,
                    }
                } else {
                    checked
                };
                EliminatorFrame::Computational(ComputationalEliminatorFrame {
                    cases,
                    default,
                    env: &[],
                    // ⛔ CHILD 0 of the marker occurrence, never the
                    // wrapper's own origin. The marker names the
                    // frame; the match IS the frame, and every
                    // origin-keyed lookup downstream -- case bodies,
                    // the planner's continuation origin -- must land
                    // on the match.
                    static_origin: {
                        let wrapped = self
                            .child_occurrence(case_body.static_origin, 0, case_body.expr)?
                            .static_origin;
                        // `D8m` — SUBSTITUTE THE WRAPPER'S OWN
                        // OCCURRENCE, under test only. One node off,
                        // and the only difference is which of two
                        // nested occurrences downstream lookups key
                        // on.
                        #[cfg(test)]
                        let wrapped = if d8m_wrapper_origin_substitution() {
                            case_body.static_origin
                        } else {
                            wrapped
                        };
                        wrapped
                    },
                    retained_scrutinee_index: None,
                    deferred_constructor_case: Some(&deferred),
                    provenance: self.mint_recursor_frame_provenance(),
                    checked_frame_id: checked.id,
                    checked_invocation_id: checked.invocation_id,
                    checked_invocation_source: checked.invocation_source,
                    checked_invocation_depth: checked.invocation_depth,
                    // ⛔ UNCHANGED. Checked-frame presence is an
                    // identity fact, not a routing one; making it
                    // move the answer route would make the two forms
                    // of one source match lower differently.
                    answer_route: SourceComputationalAnswerRoute::DirectScrutinee,
                })
            }
            ImmediateBinderEliminator::Ordinary { cases, default, borrowed_lane } => {
                #[cfg(test)]
                crate::cranelift_backend::lowering::record_d8m_bridge_arm(
                    self.defining_function_id,
                    crate::cranelift_backend::lowering::D8mBridgeArm::Ordinary,
                );
                EliminatorFrame::Ordinary(OrdinaryEliminatorFrame {
                    cases,
                    borrowed_lane,
                    default,
                    env: &[],
                    static_origin: case_body.static_origin,
                    retained_scrutinee_index: None,
                    deferred_constructor_case: Some(&deferred),
                })
            }
        });
        composed.push(EliminatorFrame::Active(selected_active));
        let selected = self.child_occurrence(static_origin, field, &args[field])?;
        // `RT-CONTINUATION-EDGE-DISPOSITION` `D1` — the candidates
        // whose call seat this bridge bypasses, read from the plan's
        // own binding query rather than reconstructed here.
        let bypassed = match selected_computational {
            None => Vec::new(),
            Some((frame_origin, case_index, recursive_positions)) => {
                let mut bypassed = Vec::new();
                for position in recursive_positions.iter().copied() {
                    if let Some(identity) =
                        self.static_transition_plan.continuation_call_binding_for(
                            self.defining_emission_owner,
                            static_origin,
                            *frame_origin,
                            u32::try_from(*case_index).map_err(|_| {
                                unsupported(LoweringCause::Capacity,
                                    "ComputationalMatch",
                                    "continuation alternative exhausted",
                                )
                            })?,
                            u32::try_from(position).map_err(|_| {
                                unsupported(LoweringCause::Capacity,
                                    "ComputationalMatch",
                                    "continuation recursive position exhausted",
                                )
                            })?,
                        )?
                    {
                        bypassed.push(identity);
                    }
                }
                bypassed
            }
        };
        // `D3` — the ordered causal observation at bridge ENTRY,
        // recorded on EVERY run so the unmutated and armed arms are
        // comparable at the same seat for the same identity.
        #[cfg(test)]
        for identity in &bypassed {
            super::units::d3_record(super::units::D3Event::BridgeEntry {
                identity: identity.clone(),
                settled: self.d3_raw_settled(identity),
                pending_composed: self.d3_raw_pending_composed(identity),
            });
        }
        // `D3` mutation 2 — settle on ENTRY, before the scope is
        // known to have completed. Nothing else moves.
        if super::units::d3_mutation()
            == super::units::D3Mutation::MarkInlineBeforeBridgeCompletion
        {
            for identity in &bypassed {
                if !self.continuation_candidate_is_consumed(identity) {
                    #[cfg(test)]
                    super::units::d3_record(super::units::D3Event::Settle {
                        identity: identity.clone(),
                        disposition: super::units::CandidateDisposition::InlineNoCall,
                        seat: super::units::D3Seat::BridgeEntry,
                    });
                    self.settle_continuation_candidate(
                        identity,
                        super::units::CandidateDisposition::InlineNoCall,
                    )?;
                }
            }
        }
        let outcome =
            self.lower_computational_producer_expr(builder, selected, producer_env, &composed);
        // **Settled only on `Ok`, and only while still unconsumed.**
        // A bridge that is ENTERED and then fails is not an inline
        // completion -- `D0` measured 25 such candidates and folding
        // them in would manufacture members. And a candidate the
        // bridge's own body went on to discharge is already settled,
        // so the consumed test is what makes "unconsumed" a read of
        // the ledger rather than an assumption about order.
        let completed = match super::units::d3_mutation() {
            // `D3` mutation 2 -- settle as though the scope had
            // completed, whatever it actually did. Only this one
            // bit moves; the settlement itself is the production
            // one below.
            super::units::D3Mutation::MarkInlineBeforeBridgeCompletion => true,
            _ => outcome.is_ok(),
        };
        // `D3` — the ordered causal observation at bridge EXIT. The
        // two feed reads are RAW, deliberately not routed through
        // `continuation_candidate_is_consumed`: that is the
        // function mutation 3 mutates, and an instrument reading
        // through it would agree with the mutation instead of
        // exposing it.
        #[cfg(test)]
        for identity in &bypassed {
            super::units::d3_record(super::units::D3Event::BridgeExit {
                identity: identity.clone(),
                completed,
                settled: self.d3_raw_settled(identity),
                pending_composed: self.d3_raw_pending_composed(identity),
            });
        }
        if completed {
            for identity in &bypassed {
                if !self.continuation_candidate_is_consumed(identity) {
                    #[cfg(test)]
                    super::units::d3_record(super::units::D3Event::Settle {
                        identity: identity.clone(),
                        disposition: super::units::CandidateDisposition::InlineNoCall,
                        seat: super::units::D3Seat::BridgeExit,
                    });
                    self.settle_continuation_candidate(
                        identity,
                        super::units::CandidateDisposition::InlineNoCall,
                    )?;
                }
            }
        }
        outcome.map(ProducerTrampolineStep::ordinary)
    }

    #[inline(never)]
    #[track_caller]
    fn lower_producer_terminal_exit<'b>(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        static_origin: StaticOriginId,
        constructor: &RuntimeSymbol,
        args: &[RuntimeExpr],
        producer_env: &[LoweringEnvironmentBinding],
    ) -> Result<ProducerTrampolineStep<'b>, CraneliftBackendError> {
        let lowered_args = match self.lower_construct_arguments(builder, static_origin, args, producer_env)? {
            std::ops::ControlFlow::Break(dead) => return Ok(ProducerTrampolineStep::ordinary(dead)),
            std::ops::ControlFlow::Continue(args) => args,
        };
        Ok(ProducerTrampolineStep::ordinary(
            LoweringOperand::Specialized(Lowered::Constructor {
                constructor: constructor.clone(),
                synthesized_identity: Some(
                    self.static_transition_plan
                        .constructor_symbol_identity(static_origin)?,
                ),
                // `D7` -- the allocation lane is the second fact resolved
                // at the producer and carried with the template.
                occurrence: Some(self.static_transition_plan.source_aggregate_occurrence_in_body(self.body_raw_owner,
                    static_origin,
                    PlannedAggregateShape::Constructor,
                )?),
                args: specialized_constructor_fields_at(
                    &lowered_args,
                    "a constructor argument",
                )?,
            }),
        ))
    }

    #[inline(never)]
    #[track_caller]
    fn lower_producer_invocation_result<'b>(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        static_origin: StaticOriginId,
        constructor: &RuntimeSymbol,
        args: &[RuntimeExpr],
        producer_env: &[LoweringEnvironmentBinding],
    ) -> Result<ProducerTrampolineStep<'b>, CraneliftBackendError> {
        let lowered_args = match self.lower_construct_arguments(builder, static_origin, args, producer_env)? {
            std::ops::ControlFlow::Break(dead) => return Ok(ProducerTrampolineStep::ordinary(dead)),
            std::ops::ControlFlow::Continue(args) => args,
        };
        self.record_pending_vis_construct(
            builder, static_origin, constructor, &lowered_args,
        )?;
        let destination_owner = self.defining_emission_owner.ok_or_else(|| {
            unsupported(LoweringCause::PlannerInvariant,
                "CheckedIhEnvironmentTransport",
                "a terminal producer crossing has no destination emission owner",
            )
        })?;
        if let Some(transport) = self
            .static_transition_plan
            .checked_ih_environment_transport_at(destination_owner, static_origin)?
            .cloned()
        {
            let child_origin = self
                .static_transition_plan
                .child_static_origin(static_origin, transport.recursive_position() as usize)?;
            if child_origin != transport.seat() {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "CheckedIhEnvironmentTransport",
                    "a terminal transport's stable closure seat is not the recursive child being replaced",
                ));
            }
            let claimed = self.call_checked_ih_environment_transport(
                builder,
                &transport,
                &lowered_args,
                producer_env,
            )?;
            if !matches!(&claimed.answer.value, LoweringOperand::Carried(_)) {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "CheckedIhEnvironmentTransport",
                    "a terminal checked-IH transport did not return the force-materialized carrier word",
                ));
            }
            return Ok(ProducerTrampolineStep::ordinary(claimed.answer.value));
        }
        if lowered_args.iter().any(|argument| match argument {
            LoweringOperand::Carried(_) => true,
            LoweringOperand::Residual(_) => true,
            LoweringOperand::Specialized(_) => false,
        }) {
            Ok(ProducerTrampolineStep::ordinary(LoweringOperand::Carried(
                self.transfer_constructor_operands(
                    builder,
                    static_origin,
                    constructor,
                    &lowered_args,
                    Some(producer_env),
                )?,
            )))
        } else {
            let template = Lowered::Constructor {
                constructor: constructor.clone(),
                synthesized_identity: Some(
                    self.static_transition_plan
                        .constructor_symbol_identity(static_origin)?,
                ),
                occurrence: Some(self.static_transition_plan.source_aggregate_occurrence_in_body(self.body_raw_owner,
                    static_origin,
                    PlannedAggregateShape::Constructor,
                )?),
                args: specialized_constructor_fields_at(
                    &lowered_args,
                    "a constructor argument",
                )?,
            };
            let value = if self.constructor_template_obligated(&template)? {
                LoweringOperand::Carried(self.transfer_constructor_operands(
                    builder,
                    static_origin,
                    constructor,
                    &lowered_args,
                    Some(producer_env),
                )?)
            } else {
                LoweringOperand::Specialized(template)
            };
            Ok(ProducerTrampolineStep::ordinary(value))
        }
    }

    #[inline(never)]
    #[track_caller]
    fn lower_producer_active_transport<'b>(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        static_origin: StaticOriginId,
        args: &[RuntimeExpr],
        producer_env: &[LoweringEnvironmentBinding],
        active: ActiveContinuationFrame<'b>,
    ) -> Result<ProducerTrampolineStep<'b>, CraneliftBackendError> {
        let lowered_args = match self.lower_construct_arguments(builder, static_origin, args, producer_env)? {
            std::ops::ControlFlow::Break(dead) => return Ok(ProducerTrampolineStep::ordinary(dead)),
            std::ops::ControlFlow::Continue(args) => args,
        };
        let destination_owner = self.defining_emission_owner.ok_or_else(|| {
            unsupported(LoweringCause::PlannerInvariant,
                "CheckedIhEnvironmentTransport",
                "an active producer crossing has no destination emission owner",
            )
        })?;
        let transport = self
            .static_transition_plan
            .checked_ih_environment_transport_at(
                destination_owner,
                static_origin,
            )?
            .cloned()
            .ok_or_else(|| {
                unsupported(LoweringCause::PlannerInvariant,
                    "CheckedIhEnvironmentTransport",
                    "an active constructor was routed around ordinary lowering but has no authorized transport edge",
                )
            })?;
        let child_origin = self
            .static_transition_plan
            .child_static_origin(static_origin, transport.recursive_position() as usize)?;
        if child_origin != transport.seat() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "CheckedIhEnvironmentTransport",
                "an active transport's stable closure seat is not the recursive child being replaced",
            ));
        }
        let claimed = self.call_checked_ih_environment_transport(
            builder,
            &transport,
            &lowered_args,
            producer_env,
        )?;
        self
            .resume_active_continuation(builder, claimed.answer.value, active)
            .map(ProducerTrampolineStep::ordinary)
    }

    fn lower_bounded_nat_computational(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        nat: BoundedNatV1,
        structural: bool,
        eliminators: &[EliminatorFrame<'_>],
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        let eliminator = eliminators[0];
        if matches!(eliminator, EliminatorFrame::InvocationReturn(_)) {
            return Ok(if structural {
                LoweringOperand::Specialized(Lowered::StructuralNat(StructuralNatV1 {
                    value: nat.value,
                }))
            } else {
                LoweringOperand::Specialized(Lowered::BoundedNat(nat))
            });
        }
        if let EliminatorFrame::Active(active) = eliminator {
            let value = if structural {
                Lowered::StructuralNat(StructuralNatV1 { value: nat.value })
            } else {
                Lowered::BoundedNat(nat)
            };
            return self.resume_active_continuation(
                builder,
                LoweringOperand::Specialized(value),
                active,
            );
        }
        let remaining = &eliminators[1..];
        let (zero_body, suc_body, computational) = match eliminator {
            EliminatorFrame::Computational(frame) => {
                let zero = frame.cases.iter().enumerate().find(|(_, case)| {
                    case.constructor == self.process_symbols.nat_zero
                        && case.argument_binders == 0
                        && case.recursive_positions.is_empty()
                });
                let suc = frame.cases.iter().enumerate().find(|(_, case)| {
                    case.constructor == self.process_symbols.nat_suc
                        && case.argument_binders == 1
                        && case.recursive_positions.as_slice() == [0]
                });
                let (Some((zero_index, zero)), Some((suc_index, suc))) = (zero, suc) else {
                    return Err(unsupported(LoweringCause::Fragment,
                        "BoundedNat",
                        "computational Nat requires Zero and one recursive Suc predecessor",
                    ));
                };
                (
                    self.case_body_occurrence(frame.static_origin, zero_index, &zero.body)?,
                    self.case_body_occurrence(frame.static_origin, suc_index, &suc.body)?,
                    true,
                )
            }
            EliminatorFrame::Ordinary(frame) => {
                let zero = frame.cases.iter().enumerate().find(|(_, case)| {
                    case.constructor == self.process_symbols.nat_zero && case.binders == 0
                });
                let suc = frame.cases.iter().enumerate().find(|(_, case)| {
                    case.constructor == self.process_symbols.nat_suc && case.binders == 1
                });
                let (Some((zero_index, zero)), Some((suc_index, suc))) = (zero, suc) else {
                    return Err(unsupported(LoweringCause::Fragment,
                        "BoundedNat",
                        "ordinary Nat frame requires exact Zero and Suc predecessor arms",
                    ));
                };
                (
                    self.case_body_occurrence(frame.static_origin, zero_index, &zero.body)?,
                    self.case_body_occurrence(frame.static_origin, suc_index, &suc.body)?,
                    false,
                )
            }
            EliminatorFrame::PendingLet(_) => {
                unreachable!("pending Let continuations are consumed before Nat composition")
            }
            EliminatorFrame::InvocationReturn(_) => {
                unreachable!("invocation returns are consumed before Nat composition")
            }
            EliminatorFrame::Active(_) => {
                unreachable!("active continuation cursors do not consume Nat values")
            }
        };
        let join_origin = match eliminator {
            EliminatorFrame::Computational(frame) => frame.static_origin,
            EliminatorFrame::Ordinary(frame) => frame.static_origin,
            EliminatorFrame::PendingLet(_)
            | EliminatorFrame::InvocationReturn(_)
            | EliminatorFrame::Active(_) => {
                unreachable!("non-join eliminators returned before bounded-Nat emission")
            }
        };
        let join_plan = self.consumed_join_plan_token(join_origin)?;
        // An ordinary Nat match selects one arm; only a computational frame
        // folds. Each selected arm reaches the join in its planned
        // representation, so a carried result needs no scalar pair.
        if !computational {
            return self.lower_bounded_nat_selection(
                builder,
                nat,
                structural,
                eliminator,
                [zero_body, suc_body],
                remaining,
                &join_plan,
            );
        }

        let zero_value = builder.ins().iconst(types::I64, 0);
        let zero_nat = if structural {
            Lowered::StructuralNat(StructuralNatV1 { value: zero_value })
        } else {
            Lowered::BoundedNat(BoundedNatV1::derived_from_validated(zero_value))
        };
        let zero_frame_env =
            match self.materialize_eliminator_frame_env(builder, eliminator, &zero_nat)? {
                Ok(env) => env,
                Err(trap) => return Ok(LoweringOperand::Specialized(Lowered::Trap(trap))),
            };
        let zero_lowered = if remaining.is_empty() {
            self.lower_expr(builder, zero_body, &zero_frame_env)?
        } else {
            self.lower_computational_producer_expr(builder, zero_body, &zero_frame_env, remaining)?
        };
        let (initial, result_kind) =
            self.merge_scalar_branch(builder, &join_plan, zero_lowered, "BoundedNat")?;

        let loop_block = builder.create_block();
        let step_block = builder.create_block();
        let done_block = builder.create_block();
        #[cfg(test)]
        let break_decrement =
            self.bounded_nat_mutation == BoundedNatLoweringMutation::BrokenDecrement;
        #[cfg(not(test))]
        let break_decrement = false;
        #[cfg(test)]
        let expose_raw_predecessor =
            self.bounded_nat_mutation == BoundedNatLoweringMutation::RawScalarPredecessor;
        #[cfg(not(test))]
        let expose_raw_predecessor = false;
        builder.append_block_param(loop_block, types::I64);
        builder.append_block_param(loop_block, types::I64);
        builder.append_block_param(loop_block, types::I64);
        if break_decrement {
            builder.append_block_param(loop_block, types::I64);
        }
        builder.append_block_param(done_block, types::I64);
        builder.append_block_param(done_block, types::I64);
        if break_decrement {
            builder.ins().jump(
                loop_block,
                &[
                    zero_value.into(),
                    initial.tag.into(),
                    initial.payload.into(),
                    zero_value.into(),
                ],
            );
        } else {
            builder.ins().jump(
                loop_block,
                &[
                    zero_value.into(),
                    initial.tag.into(),
                    initial.payload.into(),
                ],
            );
        }

        builder.switch_to_block(loop_block);
        let predecessor_value = builder.block_params(loop_block)[0];
        let induction = NativeScalarPairV1 {
            tag: builder.block_params(loop_block)[1],
            payload: builder.block_params(loop_block)[2],
        };
        if break_decrement {
            let fuel = builder.block_params(loop_block)[3];
            let compare_block = builder.create_block();
            let exhausted = builder.ins().icmp(
                cranelift_codegen::ir::condcodes::IntCC::UnsignedGreaterThan,
                fuel,
                nat.value,
            );
            let nontermination = builder.ins().iconst(types::I64, -2);
            builder.ins().brif(
                exhausted,
                done_block,
                &[zero_value.into(), nontermination.into()],
                compare_block,
                &[],
            );
            builder.switch_to_block(compare_block);
        }
        let complete = builder.ins().icmp(
            cranelift_codegen::ir::condcodes::IntCC::Equal,
            predecessor_value,
            nat.value,
        );
        builder.ins().brif(
            complete,
            done_block,
            &[induction.tag.into(), induction.payload.into()],
            step_block,
            &[],
        );

        builder.switch_to_block(step_block);
        let successor_value = if break_decrement {
            predecessor_value
        } else {
            builder.ins().iadd_imm(predecessor_value, 1)
        };
        let observed_predecessor = if expose_raw_predecessor {
            nat.value
        } else {
            predecessor_value
        };
        let predecessor = if structural {
            Lowered::StructuralNat(StructuralNatV1 {
                value: observed_predecessor,
            })
        } else {
            Lowered::BoundedNat(BoundedNatV1::derived_from_validated(observed_predecessor))
        };
        let retained = if structural {
            Lowered::StructuralNat(StructuralNatV1 {
                value: successor_value,
            })
        } else {
            Lowered::BoundedNat(BoundedNatV1::derived_from_validated(successor_value))
        };
        let frame_env =
            match self.materialize_eliminator_frame_env(builder, eliminator, &retained)? {
                Ok(env) => env,
                Err(trap) => return Ok(LoweringOperand::Specialized(Lowered::Trap(trap))),
            };
        let induction = self.lowered_from_scalar_pair(result_kind, induction);
        let mut suc_env = Vec::new();
        if computational {
            suc_env.push(LoweringEnvironmentBinding::Value(
                LoweringOperand::Specialized(induction),
            ));
        }
        suc_env.push(LoweringEnvironmentBinding::Value(
            LoweringOperand::Specialized(predecessor),
        ));
        suc_env.extend(frame_env);
        let suc_lowered = if remaining.is_empty() {
            self.lower_expr(builder, suc_body, &suc_env)?
        } else {
            self.lower_computational_producer_expr(builder, suc_body, &suc_env, remaining)?
        };
        let (next, next_kind) =
            self.merge_scalar_branch(builder, &join_plan, suc_lowered, "BoundedNat")?;
        if next_kind != result_kind {
            return Err(unsupported(LoweringCause::Fragment,
                "BoundedNat",
                "recursive Suc result disagrees with the Zero result kind",
            ));
        }
        if break_decrement {
            let fuel = builder.block_params(loop_block)[3];
            let next_fuel = builder.ins().iadd_imm(fuel, 1);
            builder.ins().jump(
                loop_block,
                &[
                    successor_value.into(),
                    next.tag.into(),
                    next.payload.into(),
                    next_fuel.into(),
                ],
            );
        } else {
            builder.ins().jump(
                loop_block,
                &[successor_value.into(), next.tag.into(), next.payload.into()],
            );
        }

        builder.switch_to_block(done_block);
        Ok(LoweringOperand::Specialized(self.lowered_from_scalar_pair(
            result_kind,
            NativeScalarPairV1 {
                tag: builder.block_params(done_block)[0],
                payload: builder.block_params(done_block)[1],
            },
        )))
    }

    /// The ordinary-frame half of [`Self::lower_bounded_nat_computational`]:
    /// branch on zero, bind the predecessor in the `Suc` arm, and jump each
    /// continuing arm to the frame's planned join.
    #[allow(clippy::too_many_arguments)]
    fn lower_bounded_nat_selection(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        nat: BoundedNatV1,
        structural: bool,
        eliminator: EliminatorFrame<'_>,
        [zero_body, suc_body]: [SourceOccurrence<'_>; 2],
        remaining: &[EliminatorFrame<'_>],
        join_plan: &JoinPlanToken,
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        if let (_, Some(after_join)) = self.join_once_suffix(join_plan.origin, remaining) {
            return self.lower_bounded_nat_selection_then_continue(
                builder,
                nat,
                structural,
                eliminator,
                [zero_body, suc_body],
                join_plan.origin,
                after_join,
            );
        }
        let arm_suffix = remaining;
        let as_nat = |value| {
            if structural {
                Lowered::StructuralNat(StructuralNatV1 { value })
            } else {
                Lowered::BoundedNat(BoundedNatV1::derived_from_validated(value))
            }
        };
        let zero_block = builder.create_block();
        let suc_block = builder.create_block();
        let merge = join_plan
            .has_continuing_predecessor
            .then(|| builder.create_block());
        if let Some(merge) = merge {
            self.append_planned_join_params(builder, merge, join_plan);
        }
        let is_zero = builder.ins().icmp_imm(
            cranelift_codegen::ir::condcodes::IntCC::Equal,
            nat.value,
            0,
        );
        builder.ins().brif(is_zero, zero_block, &[], suc_block, &[]);
        let mut merge_kind = None;
        let mut terminal_trap = None;
        for (block, body, binds_predecessor) in
            [(zero_block, zero_body, false), (suc_block, suc_body, true)]
        {
            builder.switch_to_block(block);
            let mut arm_env = Vec::new();
            if binds_predecessor {
                let predecessor = nat.predecessor(builder);
                arm_env.push(LoweringEnvironmentBinding::Value(
                    LoweringOperand::Specialized(as_nat(predecessor.value)),
                ));
            }
            let lowered =
                match self.materialize_eliminator_frame_env(builder, eliminator, &as_nat(nat.value))? {
                    Ok(frame_env) => {
                        arm_env.extend(frame_env);
                        self.lower_join_arm(builder, body, &arm_env, arm_suffix)?
                    }
                    Err(trap) => LoweringOperand::Specialized(Lowered::Trap(trap)),
                };
            if let LoweringOperand::Specialized(Lowered::Trap(trap)) = &lowered {
                terminal_trap.get_or_insert_with(|| trap.clone());
            }
            if self.seal_source_trap_branch(builder, &lowered)? {
                continue;
            }
            let merge = merge.ok_or_else(|| {
                backend_module(
                    LoweringCause::PlannerInvariant,
                    "join plan omitted a BoundedNat merge despite a continuing predecessor"
                        .to_string(),
                )
            })?;
            self.jump_planned_join_arm(
                builder,
                merge,
                join_plan,
                body.static_origin,
                lowered,
                &mut merge_kind,
                "BoundedNat",
            )?;
        }
        let Some(merge) = merge else {
            let unreachable = builder.create_block();
            builder.switch_to_block(unreachable);
            let trap = terminal_trap.ok_or_else(|| {
                backend_module(
                    LoweringCause::PlannerInvariant,
                    "BoundedNat join omitted both a continuing predecessor and a source trap"
                        .to_string(),
                )
            })?;
            return Ok(LoweringOperand::Specialized(Lowered::Trap(trap)));
        };
        self.finish_planned_join(builder, merge, join_plan, merge_kind, "BoundedNat")
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn lower_bounded_nat_selection_then_continue(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        nat: BoundedNatV1,
        structural: bool,
        eliminator: EliminatorFrame<'_>,
        bodies: [SourceOccurrence<'_>; 2],
        join_origin: StaticOriginId,
        after_join: &[EliminatorFrame<'_>],
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        let local_join = self.consumed_composed_join_plan_token(join_origin, &[])?;
        let joined = self.lower_bounded_nat_selection(
            builder,
            nat,
            structural,
            eliminator,
            bodies,
            &[],
            &local_join,
        )?;
        self.continue_joined_operand(builder, joined, Some(after_join))
    }

    pub(super) fn materialize_eliminator_frame_env(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        eliminator: EliminatorFrame<'_>,
        retained_scrutinee: &Lowered,
    ) -> Result<Result<Vec<LoweringEnvironmentBinding>, RuntimeTrap>, CraneliftBackendError> {
        let (env, retained_index, deferred, construct) = match eliminator {
            EliminatorFrame::Computational(frame) => (
                frame.env,
                frame.retained_scrutinee_index,
                frame.deferred_constructor_case,
                "ComputationalMatch",
            ),
            EliminatorFrame::Ordinary(frame) => (
                frame.env,
                frame.retained_scrutinee_index,
                frame.deferred_constructor_case,
                "Match",
            ),
            EliminatorFrame::PendingLet(_) => {
                unreachable!("pending Let continuations do not materialize environments")
            }
            EliminatorFrame::InvocationReturn(_) => {
                unreachable!("invocation returns do not materialize environments")
            }
            EliminatorFrame::Active(_) => {
                unreachable!("active continuation cursors do not materialize environments")
            }
        };
        let Some(deferred) = deferred else {
            let mut env = env.to_vec();
            if let Some(index) = retained_index {
                if index > env.len() {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        construct,
                        "retained scrutinee index exceeds the frame environment",
                    ));
                }
                env.insert(
                    index,
                    LoweringEnvironmentBinding::Value(LoweringOperand::Specialized(
                        retained_scrutinee.clone(),
                    )),
                );
            }
            return Ok(Ok(env));
        };
        if deferred.lowered_prefix.len() != deferred.selected_field {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "Construct",
                "selected constructor field prefix does not match its binder index",
            ));
        }

        let mut constructor_args = deferred.lowered_prefix.to_vec();
        constructor_args.push(retained_scrutinee.clone());
        // The trailing fields are the constructor's own children, continuing
        // past the selected one: `child(construct_origin, selected_field + 1 + j)`.
        for (offset, field) in deferred.trailing_fields.iter().enumerate() {
            let field = self.child_occurrence(
                deferred.construct_origin,
                deferred.selected_field + 1 + offset,
                field,
            )?;
            let lowered = self.lower_expr(builder, field, deferred.producer_env)?;
            if let LoweringOperand::Specialized(Lowered::Trap(trap)) = lowered {
                return Ok(Err(trap));
            }
            // ⭐ These become `outer_scrutinee`'s constructor **template** below,
            // so this is a specialized-only surface, not a spine edge.
            constructor_args.push(lowered.specialized_at("a deferred constructor field")?);
        }
        let outer_scrutinee = Lowered::Constructor {
            constructor: deferred.constructor.to_string(),
            synthesized_identity: Some(
                self.static_transition_plan
                    .constructor_symbol_identity(deferred.construct_origin)?,
            ),
            // `D7` -- the allocation lane is the second fact resolved
            // at the producer and carried with the template.
            occurrence: Some(self.static_transition_plan.source_aggregate_occurrence_in_body(self.body_raw_owner,
                deferred.construct_origin,
                PlannedAggregateShape::Constructor,
            )?),
            // `constructor_args` stays `Vec<Lowered>` because it is also the
            // case operand list below. Only the template it feeds carries the
            // closed field kind, and every field it builds is ordinary.
            args: constructor_args
                .iter()
                .cloned()
                .map(ConstructorField::specialized)
                .collect(),
        };
        let outer_tail = match self.materialize_eliminator_frame_env(
            builder,
            deferred.outer_eliminator,
            &outer_scrutinee,
        )? {
            Ok(env) => env,
            Err(trap) => return Ok(Err(trap)),
        };

        match deferred.outer_eliminator {
            EliminatorFrame::Computational(frame) => {
                let Some((alternative, case)) = frame
                    .cases
                    .iter()
                    .enumerate()
                    .find(|(_, case)| case.constructor == deferred.constructor)
                else {
                    return Ok(Err(frame.default.clone()));
                };
                if case.argument_binders != constructor_args.len() {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ComputationalMatch",
                        format!(
                            "case {} expects {} constructor arguments but value has {}",
                            case.constructor,
                            case.argument_binders,
                            constructor_args.len()
                        ),
                    ));
                }
                let mut seen = BTreeSet::new();
                for position in case.recursive_positions.iter().copied() {
                    if !seen.insert(position) || position >= constructor_args.len() {
                        return Err(unsupported(LoweringCause::PlannerInvariant,
                            "ComputationalMatch",
                            format!(
                                "case {} has malformed recursive position {position}",
                                case.constructor
                            ),
                        ));
                    }
                }
                let mut induction_hypotheses = Vec::with_capacity(case.ih_binder_count());
                let ih_slots =
                    self.computational_ih_slots_for_case(case, frame.checked_frame_id)?;
                let producer_origin = self.mint_recursor_producer_origin();
                #[cfg(test)]
                px8j_record_source_event(Px8jSourceTraceEvent::Mint {
                    path: Px8jProducerPath::DeferredConstructor,
                    origin: producer_origin,
                    cursor: deferred.selected_active.cursor,
                    siblings: case.ih_binder_count(),
                    parent_scope: deferred
                        .selected_active
                        .selected_scope
                        .map(|scope| scope.scope_origin),
                });
                for (slot_index, position) in (0..case.ih_binder_count()).rev().zip(case.ih_positions().rev()) {
                    let slot_template_id = ih_slots[slot_index];
                    let induction_hypothesis = self.make_computational_recursor(
                        LoweringOperand::Specialized(constructor_args[position].clone()),
                        frame.cases.to_vec(),
                        frame.default.clone(),
                        outer_tail.clone(),
                        frame.static_origin,
                        frame.provenance,
                        frame.checked_frame_id,
                        slot_template_id,
                        producer_origin,
                        position,
                        RecursorLayerRole::SelectsOccurrence {
                            origin: producer_origin,
                        },
                        deferred.selected_active.activation,
                        deferred.selected_active.cursor,
                        deferred.splice_caller,
                        None,
                        None,
                    )?;
                    #[cfg(test)]
                    px8j_record_recursor_carrier(
                        Px8jProducerPath::DeferredConstructor,
                        &induction_hypothesis,
                    );
                    induction_hypotheses
                        .push(LoweringEnvironmentBinding::Value(induction_hypothesis));
                }
                // ⭐ `D8d` — THE ONE ENVIRONMENT AUTHORITY at the selected
                // recursive source-order position.
                //
                // Every nonrecursive position stays a `Value`, the IH prefix
                // above and the outer frame below are untouched, and a recursive
                // position the planner has no target for keeps its existing
                // `Value` binding -- "no target" is the ordinary
                // non-specialized path, exactly as a missing continuation call
                // binding is, and never a licence to invent one.
                //
                // ⛔ A `StaticWorker`, deliberately NOT a specialized
                // `Value(Closure)`. The capsule has no value representation, so
                // reading it in value position fails closed at `value_at` --
                // which is the property `D8e`'s consumer will be the sole lawful
                // way around. Until then this binding is intentionally
                // unreadable, and nothing here manufactures a consumer for it.
                for (position, lowered) in constructor_args.into_iter().enumerate() {
                    // `D3` mutation 1 — withhold the binding the candidate
                    // authorizes, leaving the candidate itself untouched.
                    let suppress_binding = super::units::d3_mutation()
                        == super::units::D3Mutation::SuppressBindingInstallation;
                    let binding = match self.composed_recursive_argument_binding(
                        case,
                        deferred.construct_origin,
                        frame.static_origin,
                        alternative,
                        position,
                        &lowered,
                    )? {
                        Some(worker) if !suppress_binding => {
                            // `D3` — the binding seat, keyed by the identity
                            // this target's own coordinate selects. Only a
                            // COMPOSED authority is recorded: an ordinary
                            // induction hypothesis answers for no causal
                            // obligation, so it has no identity to key on and
                            // is not what mutation 1 is about.
                            #[cfg(test)]
                            if let Ok(identity) = worker.composed_continuation_authority() {
                                super::units::d3_record(super::units::D3Event::BindingInstalled {
                                    identity: identity.clone(),
                                    kind: super::units::D3BindingKind::StaticWorker,
                                });
                            }
                            LoweringEnvironmentBinding::StaticWorker(worker)
                        }
                        Some(worker) => {
                            // The SUBSTITUTION, recorded at the same seat and
                            // under the same key, so row 1's pair is one edge
                            // observed twice rather than two observations that
                            // merely resemble each other.
                            #[cfg(test)]
                            if let Ok(identity) = worker.composed_continuation_authority() {
                                super::units::d3_record(super::units::D3Event::BindingInstalled {
                                    identity: identity.clone(),
                                    kind: super::units::D3BindingKind::Value,
                                });
                            }
                            let _ = &worker;
                            LoweringEnvironmentBinding::Value(LoweringOperand::Specialized(lowered))
                        }
                        None => {
                            LoweringEnvironmentBinding::Value(LoweringOperand::Specialized(lowered))
                        }
                    };
                    induction_hypotheses.push(binding);
                }
                induction_hypotheses.extend(outer_tail);
                Ok(Ok(induction_hypotheses))
            }
            EliminatorFrame::Ordinary(frame) => {
                let (_case_index, case) = match select_ordinary_case(frame, deferred.constructor) {
                    Ok(selected) => selected,
                    Err(trap) => return Ok(Err(trap)),
                };
                if case.binders != constructor_args.len() {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "Match",
                        format!(
                            "case {} expects {} binders but constructor has {} args",
                            case.constructor,
                            case.binders,
                            constructor_args.len()
                        ),
                    ));
                }
                constructor_args.extend(specialized_bindings_at(
                    &outer_tail,
                    "a deferred constructor's trailing field",
                )?);
                Ok(Ok(bound_values(
                    constructor_args
                        .into_iter()
                        .map(LoweringOperand::Specialized),
                )))
            }
            EliminatorFrame::PendingLet(_) => {
                unreachable!("pending Let continuations cannot be deferred constructor frames")
            }
            EliminatorFrame::InvocationReturn(_) => {
                unreachable!("invocation returns cannot be deferred constructor frames")
            }
            EliminatorFrame::Active(_) => {
                unreachable!("active continuation cursors cannot be deferred constructor frames")
            }
        }
    }


    /// Resolves a retained closure body's static origin back to its source term.
    ///
    /// ⭐ **This is the only `origin -> expression` lookup in the backend, and the
    /// only place `StaticTransitionPlan::source_occurrence` is called.**
    /// `RT-FNSPLIT-B2A-C` shipped a pin (its N3) asserting that no such lookup
    /// existed, because at that point the origin was provenance and a lookup would
    /// have been an unaudited second authority. B2A-S **retires that pin on
    /// purpose** and replaces it with the opposite one: one resolution route,
    /// observed behaviorally by
    /// `every_origin_to_expression_resolution_goes_through_the_single_route`.
    ///
    /// ⛔ Do not call the plan's resolver anywhere else, and do not widen this to
    /// take anything but an origin. The moment a caller can pass a term, a
    /// pointer, or a hash alongside the tag, the tag has stopped being the
    /// authority and this is decoration again.
    ///
    /// ⚠ Stated precisely, **with its window**, because the two counts differ and
    /// conflating them would overclaim: there is **one** lookup (this function),
    /// and `grep -c 'self.retained_body_occurrence('` in this file returns
    /// **eight** — **seven** retained-closure consumption sites (application,
    /// resume, declaration-call) plus **one** internal composition by
    /// `machine_body_occurrence`, which is this function's own caller rather than
    /// a further consumer.
    ///
    /// Those seven do not share a single lowering *entry point*, because a retained
    /// body is lowered by whichever specialized path the call shape selects. What
    /// makes selection closed is therefore not one caller but that
    /// `Lowered::Closure`/`DeclarationClosure` carry only a tag — so this is the
    /// *only* way any of them can reach a term at all.
    /// **`RT-CONTSPEC-ACTIVATE` `D3` — claim one exact causal token at its
    /// producer occurrence and emit the declared direct continuation call.**
    ///
    /// The selector is the ruled four-field one, and the only facts lowering
    /// supplies are ones it actually has here: the actual `Construct` origin,
    /// the active computational-frame origin, the case index, and this member
    /// of the case's ruled recursive positions. The call-site sequence is
    /// never supplied or derived -- it stays opaque inside the identity the
    /// planner returns.
    ///
    /// No binding is the non-specialized path: the producer keeps its existing
    /// route unchanged. A binding claims exactly once, with the unit currently
    /// being defined supplied as an INDEPENDENT owner check, and calls this
    /// Function's own declared `FuncRef` -- never one borrowed from another
    /// function.
    /// **`RT-CONTSPEC-ACTIVATE` `D3` — claim one exact causal token at its
    /// producer occurrence and emit the declared direct continuation call.**
    ///
    /// The selector is the ruled four-field one, built only from facts this
    /// seat actually holds: the planner-issued producer `Construct`
    /// occurrence, the active computational-frame origin, the selected case
    /// index, and one member of that case's ruled recursive positions. The
    /// call-site sequence is never supplied or derived -- it stays opaque
    /// inside the identity the planner returns.
    ///
    /// No binding is the non-specialized path: the producer keeps its existing
    /// route untouched, and the final ledger equality is what catches a
    /// genuinely lost planned call.
    ///
    /// The call goes through the **existing** unit-call protocol with the full
    /// declared target, so no second ABI is invented here.
    #[allow(clippy::too_many_arguments)]
    /// **`RT-CONTINUATION-EDGE-DISPOSITION` `D1`** — settle one candidate at
    /// the seat that observed the event. Inert when no candidate ledger is open,
    /// which is every non-`FunctionizedUnits` path.
    pub(super) fn settle_continuation_candidate(
        &mut self,
        identity: &ContinuationCallIdentity,
        disposition: super::units::CandidateDisposition,
    ) -> Result<(), CraneliftBackendError> {
        match self.continuation_candidates.as_mut() {
            Some(ledger) => ledger.settle(identity, disposition),
            None => Ok(()),
        }
    }

    /// The "still unconsumed" half of the `InlineNoCall` condition, and it is
    /// **two** reads rather than one.
    ///
    /// Settling on the ledger is not sufficient, and that is a measurement:
    /// composed discharges are settled at `verify_recorded_composed_discharges`,
    /// which runs on the FINISHED CLIF — strictly after this bridge has
    /// returned. So a composed candidate is still unsettled here, and a
    /// settled-only test classified 17 committed `D8*` controls' candidates
    /// `InlineNoCall` and then hit the double-settlement refusal when
    /// verification promoted them.
    ///
    /// The pending feed is the one thing visible at both times: the composed
    /// claim is RECORDED during lowering and PROMOTED after verification. So
    /// consumption is "already settled, or a composed claim is pending" —
    /// and it reads `pending_composed_discharges` rather than duplicating the
    /// decision about what will be promoted.
    /// **`D3` instrument — the settled half, read RAW.**
    ///
    /// Separate from [`Self::continuation_candidate_is_consumed`] on purpose:
    /// that function is a mutation target, so the trace must not reach the
    /// ledger through it.
    #[cfg(test)]
    fn d3_raw_settled(&self, identity: &ContinuationCallIdentity) -> bool {
        self.continuation_candidates
            .as_ref()
            .is_some_and(|ledger| ledger.is_settled(identity))
    }

    /// **`D3` instrument — the pending-composed half, read RAW.** This is the
    /// half mutation 3 suppresses, so reading it directly is what lets the
    /// trace show the mutation settled inline *while a composed claim was
    /// already pending*.
    #[cfg(test)]
    fn d3_raw_pending_composed(&self, identity: &ContinuationCallIdentity) -> bool {
        self.function_local
            .pending_composed_discharges
            .iter()
            .any(|pending| &pending.identity == identity)
    }

    pub(super) fn continuation_candidate_is_consumed(
        &self,
        identity: &ContinuationCallIdentity,
    ) -> bool {
        if self
            .continuation_candidates
            .as_ref()
            .is_some_and(|ledger| ledger.is_settled(identity))
        {
            return true;
        }
        // `D3` mutation 3 -- drop the pending half, so a candidate a composed
        // call is about to claim reads as unconsumed and is settled inline
        // first. The settled half above is untouched.
        if super::units::d3_mutation() == super::units::D3Mutation::MarkInlineAfterComposedCall {
            return false;
        }
        self.function_local
            .pending_composed_discharges
            .iter()
            .any(|pending| &pending.identity == identity)
    }

    /// **`RT-LEXICAL-R3-FUSION-EMITTER` `D3` — THE OUTER-REALIZATION DISPATCH,
    /// at the producer-dispatcher's post-field / pre-call seam.**
    ///
    /// Architect `evt_2564nv6yqqs2q`, ruled against a reverted chronology trace
    /// rather than ahead of one. At this seam, on both armed roots and before
    /// any consumer-body fusion call has emitted, the lowering already holds
    /// every piece of planner-issued authority the dispatch needs: the exact
    /// resolved identity, its `FusionOwnedOuterRealization`, the same fusion's
    /// outstanding `FusionRegionClaim`, the declared fusion target in this
    /// `Function`'s `unit_calls`, and the complete checked operand run.
    ///
    /// **The selector is the opaque identity relation and nothing else.** Every
    /// coordinate equality below is a CLOSURE CHECK APPLIED AFTER SELECTION --
    /// never a search key, never a fallback, never a source-tree inference.
    /// Selecting on origin or body coincidence is the aliasing this node has
    /// refused throughout.
    ///
    /// **This is the single authority point, and there is deliberately no
    /// second copy.** The source-machine `ComputationalMatchScrutinee` hook is
    /// downstream residue on an execution shape these roots never take -- it is
    /// attempted zero times in either armed compile -- and the shared call
    /// funnel is too late, because an `R` identity reaching it already means
    /// this dispatch was missed. That funnel's refusal stays as a backstop and
    /// correct execution makes it unreachable.
    ///
    /// `Ok(None)` is the ordinary answer: no realization for this identity, and
    /// the caller takes the byte-identical ordinary path.
    #[allow(clippy::too_many_arguments)]
    fn dispatch_fusion_owned_outer_realization(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        producer_construct_origin: StaticOriginId,
        continuation_origin: StaticOriginId,
        producer_alternative: usize,
        recursive_position: usize,
        fields: &[LoweringOperand],
        producer_env: &[LoweringEnvironmentBinding],
    ) -> Result<Option<LoweringOperand>, CraneliftBackendError> {
        let alternative = u32::try_from(producer_alternative).map_err(|_| {
            unsupported(LoweringCause::Capacity, "StaticContinuationFusion", "case index exceeds addressable range")
        })?;
        let position = u32::try_from(recursive_position).map_err(|_| {
            unsupported(LoweringCause::Capacity,
                "StaticContinuationFusion",
                "recursive position exceeds addressable range",
            )
        })?;
        let Some(identity) = self.static_transition_plan.continuation_call_binding_for(
            self.defining_emission_owner,
            producer_construct_origin,
            continuation_origin,
            alternative,
            position,
        )?
        else {
            return Ok(None);
        };
        let Some(realization) = self
            .static_transition_plan
            .fusion_outer_realizations()
            .get(&identity)
            .cloned()
        else {
            return Ok(None);
        };

        // ---- CLOSURE, COMPLETE, BEFORE ANY MUTATION.
        //
        // Every fallible fact is established here. Nothing below this block may
        // fail after the call is emitted or the claim is settled, because a
        // partial settlement is exactly the state an affine ledger cannot
        // describe.
        let defining = self.defining_unit.ok_or_else(|| {
            unsupported(LoweringCause::PlannerInvariant,
                "StaticContinuationFusion",
                "a fusion-owned outer realization was dispatched with no unit being defined",
            )
        })?;
        let defining_owner = self.defining_emission_owner.ok_or_else(|| {
            unsupported(LoweringCause::PlannerInvariant,
                "StaticContinuationFusion",
                "a fusion-owned outer realization was dispatched with no emission owner bound",
            )
        })?;
        if realization.emission_owner() != defining_owner {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticContinuationFusion",
                format!(
                    "a fusion-owned outer realization names emission owner {:?} while {defining_owner:?} \
                     is being defined; the realization is dispatched from the consumer's own \
                     function and a foreign one holds none of its operands",
                    realization.emission_owner()
                ),
            ));
        }
        let ledger = self.fusion_claims.as_ref().ok_or_else(|| {
            unsupported(LoweringCause::PlannerInvariant,
                "StaticContinuationFusion",
                "a fusion-owned outer realization was dispatched with no region claim ledger open",
            )
        })?;
        let claim = ledger.claim(realization.fusion()).ok_or_else(|| {
            unsupported(LoweringCause::PlannerInvariant,
                "StaticContinuationFusion",
                "a fusion-owned outer realization has no outstanding region claim; the claim is \
                 spent, replayed or escaped, and dispatching against a consumed claim would \
                 realize one region twice",
            )
        })?;
        if claim.consumer_defining_unit() != defining {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticContinuationFusion",
                "a fusion-owned outer realization's region claim names a different consumer than \
                 the unit being defined",
            ));
        }
        if realization.consumer_continuation_origin() != claim.continuation_origin()
            || realization.selected_case_body() != claim.selected_case_body()
            || realization.producer_body() != claim.producer_body()
            || realization.producer_body() != claim.redirect().callee_origin()
        {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticContinuationFusion",
                "a fusion-owned outer realization does not close against its region claim on \
                 continuation origin, selected case body, or producer/redirect body",
            ));
        }
        // The population-side control moves THIS exact, already-selected claim
        // out of the outstanding map after every closure check above. It does
        // not call `consume`, write the consumed ledger, construct a claim, or
        // touch a sibling ledger.
        #[cfg(test)]
        if D2F_OUTER_CLAIM_STATE_MUTATION.with(std::cell::Cell::get)
            == D2fOuterClaimStateMutation::EscapeAfterClosure
        {
            let escaped = self
                .fusion_claims
                .as_mut()
                .expect("the selected claim's ledger remains installed")
                .escape_selected_claim_for_test(realization.fusion());
            assert!(
                escaped,
                "the selected claim must still be outstanding at corruption"
            );
            D2F_OUTER_CLAIM_STATE_MUTATION_APPLICATIONS.with(|cell| {
                cell.set(cell.get().saturating_add(1));
            });
        }
        let ledger = self.fusion_claims.as_ref().ok_or_else(|| {
            unsupported(LoweringCause::PlannerInvariant,
                "StaticContinuationFusion",
                "a fusion-owned outer realization was dispatched with no region claim ledger open",
            )
        })?;
        if !fusion_outer_claim_is_outstanding(ledger, realization.fusion()) {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticContinuationFusion",
                "a fusion-owned outer realization's selected region claim is no longer \
                 outstanding after closure; the claim is spent, replayed or escaped, and local \
                 descent would realize one region twice",
            ));
        }
        // ---- THE ACTION IS NON-CALLING. Architect `evt_5edhqyyhw4585`.
        //
        // ⚠ **The direct call this seat used to attempt is WITHDRAWN, and the
        // reason is a measurement rather than a preference.** The earlier ruling
        // assembled the fused invocation here from *"the already-lowered
        // recursive producer field parameter run"*. Measured on both armed
        // roots, that run is `[Spec(Closure)]` -- the producer's compiler-only
        // worker -- which has no durable lane and cannot cross an ABI. The
        // constructor has exactly one field and it is the recursive one, so
        // there was no other operand here to supply.
        //
        // ⇒ **The two runs are different axes.** The field run supplies the
        // local WORKER BINDING; the fused invocation's ordinary parameters come
        // from the claim's exact checked consuming `Call`, which is reached
        // INSIDE the body lowered below. That is why this seat descends rather
        // than calls.
        //
        // ⛔ **The claim is NOT consumed here.** Only the external call emitted
        // in the claim's consumer owner consumes it, and only after that call is
        // accepted. Consuming it at this seat would settle an obligation whose
        // call has not been built, which is precisely the partial settlement the
        // affine ledger cannot describe.
        //
        // ⛔ **No `R` specialization call, and no boundary conversion.** The
        // worker stays in the local environment; the target's omitted standalone
        // `Function` is not defined and not called.
        let operands = self.assemble_continuation_call_operands(
            &identity,
            fields,
            recursive_position,
            producer_env,
            defining,
            defining_owner,
            ContinuationOperandEnvironment::DirectEmission,
        )?;
        let worker_body = operands.body.worker_body_origin;
        let retargeted_worker_body = match (
            self.function_local.worker_calls.get(&worker_body),
            self.function_local.raw_worker_calls.get(&worker_body),
        ) {
            (Some(current), Some(raw)) if current.function != raw.function => Some(worker_body),
            _ => None,
        };
        // Under the R target's OWN checked authority, released on the error path
        // too so an early exit cannot leave it installed over the caller's body.
        //
        // CAPACITY step 7b (AC-B ruling): including the source body owner of
        // the worker body being entered, checked before the bind.
        let target_owner = ContinuationEmissionOwner::Specialization(realization.target());
        let body_raw_owner =
            self.static_transition_plan.source_body_owner(operands.body.worker_body_origin)?;
        self.static_transition_plan.check_body_raw_owner(
            body_raw_owner,
            target_owner,
            operands.consumer_owner,
            Some(operands.consumer_owner),
        )?;
        let ambient =
            AmbientBodyAuthority::bind(self, target_owner, operands.consumer_owner, body_raw_owner)?;
        #[cfg(test)]
        let post_field_direct_call_scope = D2fPostFieldDirectCallScope::enter();
        let lowered = super::units::lower_continuation_selected_case_body(
            self,
            builder,
            &operands.body,
            &operands.envelope,
            &operands.ordinary,
            &operands.continuation_inputs,
            retargeted_worker_body,
        );
        #[cfg(test)]
        drop(post_field_direct_call_scope);
        ambient.release(self);
        let lowered = lowered?;
        // The mutation has walked the exact selected body to its exact
        // consuming call and brought that call's already-validated target and
        // operand run back to this post-field seam. Production excludes the
        // direct call here before either affine event. The code after the guard
        // is test-only mutation-proof machinery: relaxing only the exclusion
        // must make the same real call complete without changing its inputs.
        #[cfg(test)]
        if let Some(deferred) =
            D2F_DEFERRED_POST_FIELD_DIRECT_CALL.with(|cell| cell.borrow_mut().take())
        {
            if d2f_post_field_direct_call_is_excluded() {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "StaticContinuationFusion",
                    "a fused invocation was reintroduced directly at the outer realization's \
                     post-field seam; this seam may lower the selected body locally but may not \
                     call the fused target or an R specialization",
                ));
            }
            let (returned, _call) = self.call_declared_unit_target(
                builder,
                deferred.target,
                &deferred.operands,
                None,
                None,
            )?;
            self.fusion_claims
                .as_mut()
                .expect("the deferred call retained its outstanding claim")
                .consume(deferred.fusion, deferred.seat)?;
            crate::cranelift_backend::lowering::record_r3_fused_invocation(
                deferred.fusion,
                deferred.consuming_call,
            );
            return Ok(Some(returned));
        }
        #[cfg(test)]
        crate::cranelift_backend::lowering::record_r3_outer_dispatch(
            realization.fusion(),
            realization.target(),
        );
        Ok(Some(lowered))
    }

    /// Refuse a delivery inside a bracket return clause's scrutinee when the
    /// exact clause frame has disappeared from this function's stack.
    fn require_bracket_clause_on_stack(
        &self,
        eliminators: &[EliminatorFrame<'_>],
        claim_origin: Option<StaticOriginId>,
    ) -> Result<(), CraneliftBackendError> {
        let Some(body) = self.bracket_clause_body else { return Ok(()) };
        let Some(head) = eliminators.iter().find_map(|frame| match frame {
            EliminatorFrame::Computational(computational) => Some(computational.static_origin),
            _ => None,
        }) else { return Ok(()) };
        // An answer inside a return clause's scrutinee must still reach a
        // settlement: the clause itself, the clause of a region nested in that
        // scrutinee (which settles through its own S), or an Active
        // continuation that carries the rest of the stack.
        if eliminators.iter().any(|frame| matches!(frame, EliminatorFrame::Active(_))) {
            return Ok(());
        }
        // The regions this emission instance lowers (step 7, item 3).
        let placement = self.checked_placement_owner(self.emitting_function_owner)?;
        for region in self.bracket_view.clauses_inside_at(body, placement)? {
            let Some(clause) = region.clause_origin() else { continue };
            if region.clause_scrutinee_contains(head)
                && !eliminators.iter().any(|frame| matches!(frame,
                    EliminatorFrame::Computational(computational)
                        if computational.static_origin == clause
                            || (region.clause_scrutinee_contains(computational.static_origin)
                                && self.bracket_view.regions_at(placement).any(|nested|
                                    nested.clause_origin() == Some(computational.static_origin)))))
            {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "BracketReturnClause",
                    format!(
                        "a claim inside region {}'s body runs without its return clause {:?} \
                         (claim origin {:?}, stack head {:?}, body {:?})",
                        region.id().ordinal(), clause, claim_origin.unwrap_or(head), head, body,
                    ),
                ));
            }
        }
        Ok(())
    }

    fn claim_and_call_continuation(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        producer_construct_origin: StaticOriginId,
        continuation_origin: StaticOriginId,
        producer_alternative: usize,
        recursive_position: usize,
        fields: &[LoweringOperand],
        producer_env: &[LoweringEnvironmentBinding],
        // `D3` — the ACTUAL eliminator stack at this seat, so the composition
        // closes against the real head rather than a remembered origin.
        eliminators: &[EliminatorFrame<'_>],
    ) -> Result<Option<ClaimedContinuationResult>, CraneliftBackendError> {
        self.require_bracket_clause_on_stack(eliminators, Some(producer_construct_origin))?;
        let alternative = u32::try_from(producer_alternative).map_err(|_| {
            unsupported(LoweringCause::Capacity, "ComputationalMatch", "case index exceeds addressable range")
        })?;
        let position = u32::try_from(recursive_position).map_err(|_| {
            unsupported(LoweringCause::Capacity,
                "ComputationalMatch",
                "recursive position exceeds addressable range",
            )
        })?;
        #[cfg(test)]
        d5a_trace(format!(
            "CLAIM entry defining={:?} construct={producer_construct_origin:?} \
             continuation={continuation_origin:?} alt={alternative} pos={position}",
            self.defining_unit
        ));
        // The claim regime exists only while the unit-definition pass is open.
        // Outside it -- a direct lowering harness, or an authority that never
        // opens the ledger -- there is no ledger to claim against and no
        // close() to satisfy, so the producer keeps its existing route. This
        // is the ledger's own presence, not a guess about the caller.
        if self.continuation_claims.is_none() {
            #[cfg(test)]
            d5a_trace("  CLAIM outcome=NoLedger".to_string());
            return Ok(None);
        }
        let Some(identity) = self.static_transition_plan.continuation_call_binding_for(
            self.defining_emission_owner,
            producer_construct_origin,
            continuation_origin,
            alternative,
            position,
        )?
        else {
            #[cfg(test)]
            d5a_trace("  CLAIM outcome=NoBinding".to_string());
            return Ok(None);
        };
        #[cfg(test)]
        d5a_trace(format!("  CLAIM bound identity={identity:?}"));

        let destination_owner = self.defining_emission_owner.ok_or_else(|| {
            unsupported(LoweringCause::PlannerInvariant,
                "CheckedIhEnvironmentTransport",
                "a continuation result crossing has no destination emission owner",
            )
        })?;
        if let Some(transport) = self
            .static_transition_plan
            .checked_ih_environment_transport(
                destination_owner,
                producer_construct_origin,
                position,
                identity.target(),
            )?
            .cloned()
        {
            if transport.source_call_identity() != &identity
                || transport.source_owner()
                    != ContinuationEmissionOwner::Specialization(identity.target())
            {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "CheckedIhEnvironmentTransport",
                    "the authorized transport's source endpoint is not the causal continuation target selected at this crossing",
                ));
            }
            return self
                .call_checked_ih_environment_transport(builder, &transport, fields, producer_env)
                .map(Some);
        }
        // `D1`/`D2` — settlement is NOT here. It sits inside
        // `claim_and_call_resolved_continuation`, which both direct consumption
        // seats funnel through. See the note there.
        // CAPACITY step 7 (Architect A ruling): the selected token call is
        // the call that enters a response owner's dispatching Function, so it
        // carries the construct occurrence this lowering holds. The
        // detached-result seat has no construct occurrence and stays untagged.
        let claimed = self.with_grafted_spine_call_source(producer_construct_origin, |this| {
            this.claim_and_call_resolved_continuation(
                builder,
                &identity,
                fields,
                recursive_position,
                producer_env,
                eliminators,
            )
        })?;
        Ok(Some(ClaimedContinuationResult {
            identity,
            recursive_position: position,
            answer: claimed,
        }))
    }

    fn call_checked_ih_environment_transport(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        transport: &CheckedIhEnvironmentTransport,
        fields: &[LoweringOperand],
        producer_env: &[LoweringEnvironmentBinding],
    ) -> Result<ClaimedContinuationResult, CraneliftBackendError> {
        let identity = transport.source_call_identity().clone();
        if transport.source_owner() != ContinuationEmissionOwner::Specialization(identity.target())
            || transport.source_specialization() != identity.target()
        {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "CheckedIhEnvironmentTransport",
                "the transport's source owner, source specialization and causal target are not one stable code identity",
            ));
        }
        let destination_owner = self.defining_emission_owner.ok_or_else(|| {
            unsupported(LoweringCause::PlannerInvariant,
                "CheckedIhEnvironmentTransport",
                "an authorized transport was reached with no destination emission owner",
            )
        })?;
        if destination_owner != transport.destination_owner() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "CheckedIhEnvironmentTransport",
                "the transport was consumed outside its exact destination owner",
            ));
        }
        let defining = self.defining_unit.ok_or_else(|| {
            unsupported(LoweringCause::PlannerInvariant,
                "CheckedIhEnvironmentTransport",
                "an authorized transport was reached outside a unit definition",
            )
        })?;
        // The FuncRef is minted into this destination Function from the edge;
        // it is never copied from the source Function. One source occurrence
        // may be emitted in multiple mutually-exclusive runtime branches, so
        // declaration lookup is reusable while the planner edge itself remains
        // one exact two-endpoint authority.
        let target = self
            .function_local
            .continuation_calls
            .get(&identity)
            .cloned()
            .ok_or_else(|| {
                unsupported(LoweringCause::PlannerInvariant,
                    "CheckedIhEnvironmentTransport",
                    "the force-materialization target was not declared into the authorized transport destination",
                )
            })?;
        let operands = self.assemble_continuation_call_operands(
            &identity,
            fields,
            transport.recursive_position() as usize,
            producer_env,
            defining,
            destination_owner,
            ContinuationOperandEnvironment::CheckedIhTransport(transport.clone()),
        )?;
        let mut inputs = operands.ordinary;
        inputs.extend(operands.continuation_inputs.iter().cloned());
        let (returned, call) = self.call_declared_unit_target(
            builder,
            target,
            &inputs,
            None,
            #[cfg(test)]
            None,
        )?;
        self.function_local
            .checked_ih_transport_emissions
            .push((transport.clone(), call));
        if !self.continuation_candidate_is_consumed(&identity) {
            self.settle_continuation_candidate(
                &identity,
                super::units::CandidateDisposition::InlineNoCall,
            )?;
        }
        #[cfg(feature = "px8-ds-test-support")]
        let original = returned.clone();
        // No issued set reads a labelled member answer: every answer, in a
        // set or not, is the producer's own word.
        let answer = returned;
        #[cfg(feature = "px8-ds-test-support")]
        if PRODUCER_ALTERNATIVE_ANSWERS.with(|slot| slot.borrow().is_some()) {
            let raw_answer = match (&original, &answer) {
                (LoweringOperand::Carried(before), LoweringOperand::Carried(after)) =>
                    before.word == after.word,
                (LoweringOperand::Specialized(_), LoweringOperand::Specialized(_)) => true,
                (LoweringOperand::Residual(_), LoweringOperand::Residual(_)) => true,
                _ => false,
            };
            record_producer_alternative_answer(ProducerAlternativeAnswerObservation::Writer {
                owner: format!("{:?}", identity.emission_owner()),
                result: identity.producer_result_origin().observation_ordinal(),
                target: identity.target().observation_ordinal(),
                issued_member: self.static_transition_plan.producer_alternative_set_of(&identity)?.is_some(),
                raw_answer,
                returned_carried: matches!(original, LoweringOperand::Carried(_)),
            });
        }
        Ok(ClaimedContinuationResult {
            identity,
            recursive_position: transport.recursive_position(),
            answer: RoutedAnswer::checked(answer),
        })
    }

    /// Resolve the capture-only role at a constructor/materialization seat.
    /// This entry point cannot return an application result or emit a
    /// continuation call.
    pub(super) fn checked_ih_captured_environment_from_case_environment(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        transport: &CheckedIhEnvironmentTransport,
        env: &[LoweringEnvironmentBinding],
    ) -> Result<CheckedIhCapturedEnvironment, CraneliftBackendError> {
        let identity = transport.source_call_identity();
        let destination_owner = self.defining_emission_owner.ok_or_else(|| {
            unsupported(LoweringCause::PlannerInvariant,
                "CheckedIhCapturedEnvironment",
                "a checked-IH environment materialization has no destination emission owner",
            )
        })?;
        if destination_owner != transport.destination_owner()
            || transport.source_specialization() != identity.target()
        {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "CheckedIhCapturedEnvironment",
                "the checked-IH environment materialization disagrees with its transport endpoints",
            ));
        }
        let unit = self
            .static_transition_plan
            .continuation_units()?
            .into_iter()
            .find(|unit| unit.id() == transport.source_specialization())
            .ok_or_else(|| {
                unsupported(LoweringCause::PlannerInvariant,
                    "CheckedIhCapturedEnvironment",
                    "the checked-IH environment transport has no source continuation unit",
                )
            })?;
        let recursive_count = unit.recursive_positions().len();
        let field_count = unit
            .ordinary_envelope()?
            .iter()
            .filter(|role| {
                matches!(
                    role,
                    ContinuationOrdinaryEnvelopeRole::NonrecursiveConstructorField { .. }
                )
            })
            .count()
            .checked_add(recursive_count)
            .ok_or_else(|| {
                unsupported(LoweringCause::Capacity,
                    "CheckedIhCapturedEnvironment",
                    "the checked-IH source constructor field count overflowed",
                )
            })?;
        let selected_index = recursive_count
            .checked_add(unit.recursive_position() as usize)
            .ok_or_else(|| {
                unsupported(LoweringCause::Capacity,
                    "CheckedIhCapturedEnvironment",
                    "the checked-IH selected recursive field index overflowed",
                )
            })?;
        if env.len() < recursive_count.saturating_add(field_count) {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "CheckedIhCapturedEnvironment",
                "the selected case environment is shorter than its IH prefix plus constructor fields",
            ));
        }
        match env.get(selected_index) {
            Some(LoweringEnvironmentBinding::Value(LoweringOperand::Residual(residual))) => {
                // Assert Child Kq; the existing R stays typed for transport.
                let _ = self.checked_ih_transport_child(
                    builder, LoweringOperand::Residual(*residual), transport,
                )?;
                Ok(CheckedIhCapturedEnvironment {
                    word: CheckedIhEnvironmentOperand::Residual(*residual),
                })
            }
            Some(LoweringEnvironmentBinding::Value(LoweringOperand::Carried(word))) => {
                let _ = self.checked_ih_transport_child(
                    builder, LoweringOperand::Carried(*word), transport,
                )?;
                Ok(CheckedIhCapturedEnvironment {
                    word: CheckedIhEnvironmentOperand::Synthesized(*word),
                })
            }
            Some(LoweringEnvironmentBinding::StaticWorker(worker)) => {
                if worker.closure_origin != transport.seat()
                    || worker.body_origin != unit.worker_body_origin()
                    || worker.declared_arity != unit.worker_declared_arity()
                    || worker.captures.len() != unit.worker_capture_count()
                {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "CheckedIhCapturedEnvironment",
                        "the selected worker disagrees with the transport's stable closure identity",
                    ));
                }
                self.emit_checked_ih_captured_environment(builder, worker)
            }
            Some(LoweringEnvironmentBinding::Value(LoweringOperand::Specialized(_)))

            | None => {
                Err(unsupported(LoweringCause::PlannerInvariant,
                    "CheckedIhCapturedEnvironment",
                    "the selected checked-IH field holds neither its static worker nor its carried captured environment",
                ))
            }
        }
    }

    /// Recheck a lexical index against the same consumer-seat source walk
    /// before reading any value. A corrupted plan refuses at this boundary.
    fn verify_checked_ih_transport_consumer_index(
        &self,
        transport: &CheckedIhEnvironmentTransport,
        ordinal: u32,
        coordinate: ContinuationSourceCoordinate,
        seat: CheckedIhTransportConsumerSeat,
        destination: CheckedIhTransportInputDestination,
    ) -> Result<(), CraneliftBackendError> {
        let CheckedIhTransportInputDestination::LexicalEnvironment(index) = destination else {
            return Ok(()); // EntryFrame already names its validated ABI frame.
        };
        let origin = match seat {
            CheckedIhTransportConsumerSeat::Assembly(origin) => origin,
            CheckedIhTransportConsumerSeat::Application { coordinate, .. } =>
                coordinate.invocation_origin(),
        };
        let derived = self.static_transition_plan.derive_checked_ih_transport_input_at(
            transport, ordinal, coordinate, origin,
        )?;
        if index != derived {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "CheckedIhTransportConsumerSeat",
                "a checked-IH transport input disagrees with its consumer-seat walk",
            ));
        }
        Ok(())
    }

    /// Apply one carried Direct checked-IH environment through its exact
    /// planner-issued continuation call. The only runtime selector is the
    /// already-validated Direct route variant.
    pub(super) fn call_direct_checked_ih_transport_from_case_environment(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        transport: &CheckedIhEnvironmentTransport,
        projection: &CheckedIhGeneratedEntryProjection,
        pending: PendingCheckedIhCall,
        callee_origin: StaticOriginId,
        env: &[LoweringEnvironmentBinding],
    ) -> Result<CheckedIhApplicationResult, CraneliftBackendError> {
        match projection.route() {
            CheckedIhGeneratedEntryRoute::DirectInvocationReturn { .. } => {}
            CheckedIhGeneratedEntryRoute::TailProducerToRet => {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "CheckedIhApplicationResult",
                    "a Tail producer route reached the Direct checked-IH application emitter",
                ));
            }
        }
        if !projection.direct_source_matches_governed_arrival() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "CheckedIhApplicationResult",
                "the Direct application source record does not equal its validated governed arrival",
            ));
        }
        let identity = transport.source_call_identity().clone();
        let destination_owner = self.defining_emission_owner.ok_or_else(|| {
            unsupported(LoweringCause::PlannerInvariant,
                "CheckedIhApplicationResult",
                "a Direct checked-IH application has no destination emission owner",
            )
        })?;
        if destination_owner != transport.destination_owner()
            || transport.source_specialization() != identity.target()
        {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "CheckedIhApplicationResult",
                "the Direct checked-IH application disagrees with its transport endpoints",
            ));
        }
        let unit = self
            .static_transition_plan
            .continuation_units()?
            .into_iter()
            .find(|unit| unit.id() == transport.source_specialization())
            .ok_or_else(|| {
                unsupported(LoweringCause::PlannerInvariant,
                    "CheckedIhApplicationResult",
                    "the Direct transport source has no continuation unit",
                )
            })?;
        let recursive_count = unit.recursive_positions().len();
        let recursive_position = unit.recursive_position();
        let worker_capture_count = unit.worker_capture_count();
        let envelope = unit.ordinary_envelope()?.to_vec();
        let continuation_inputs = unit.continuation_inputs()?.to_vec();
        let field_count = envelope
            .iter()
            .filter(|role| {
                matches!(
                    role,
                    ContinuationOrdinaryEnvelopeRole::NonrecursiveConstructorField { .. }
                )
            })
            .count()
            .checked_add(recursive_count)
            .ok_or_else(|| {
                unsupported(LoweringCause::Capacity,
                    "CheckedIhApplicationResult",
                    "the Direct source constructor field count overflowed",
                )
            })?;
        let field_start = recursive_count;
        if env.len() < field_start.saturating_add(field_count) {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "CheckedIhApplicationResult",
                "the Direct case environment is shorter than its IH prefix plus constructor fields",
            ));
        }
        let selected_index = field_start
            .checked_add(recursive_position as usize)
            .ok_or_else(|| {
                unsupported(LoweringCause::Capacity,
                    "CheckedIhApplicationResult",
                    "the Direct selected recursive field index overflowed",
                )
            })?;
        let environment = match env.get(selected_index) {
            Some(LoweringEnvironmentBinding::Value(LoweringOperand::Residual(residual))) => {
                CheckedIhEnvironmentOperand::Residual(*residual)
            }
            Some(LoweringEnvironmentBinding::Value(LoweringOperand::Carried(word))) => {
                CheckedIhEnvironmentOperand::Synthesized(*word)
            }
            Some(LoweringEnvironmentBinding::StaticWorker(_)) => {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "CheckedIhApplicationResult",
                    "a Direct application requires the carried captured environment, not a static worker",
                ));
            }
            Some(LoweringEnvironmentBinding::Value(LoweringOperand::Specialized(_)))

            | None => {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "CheckedIhApplicationResult",
                    "the Direct application has no carried captured environment at its ruled recursive field",
                ));
            }
        };

        let record = self
            .static_transition_plan
            .aggregate_record_view(transport.source_record())?;
        if record.shape() != PlannedAggregateShape::Constructor
            || record.declared_children().map(|children| children.iter()
                .take_while(|child| matches!(child, SynthesizedAggregateNode::WorkerCaptureOperand(_)))
                .count()) != Some(worker_capture_count)
        {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "CheckedIhApplicationResult",
                "the Direct captured environment record disagrees with the planner-issued worker capture run",
            ));
        }

        let environment = self.checked_ih_transport_child(
            builder, environment.into_operand(), transport,
        )?;
        let mut captures = Vec::with_capacity(worker_capture_count);
        for role in &envelope {
            if let ContinuationOrdinaryEnvelopeRole::WorkerCapture {
                ordinal, source, ..
            } = role
            {
                if let ContinuationWorkerCaptureSource::StaticArgumentRun { .. } = source {
                    return Err(unsupported(LoweringCause::Fragment, "ClosureArgument",
                        "a checked-IH application names a closure-argument worker's static argument run word, which native lowering does not assemble",
                    ));
                }
                let ContinuationWorkerCaptureSource::Lexical(origin) = source else {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "CheckedIhApplicationResult",
                        "a Direct worker capture has no lexical source occurrence",
                    ));
                };
                let operand =
                    self.emit_carrier_field(builder, environment, *ordinal as usize)?;
                captures.push((*ordinal, *origin, operand));
            }
        }

        #[cfg(feature = "px8-ds-test-support")]
        let mutation = checked_ih_direct_application_mutation();
        #[cfg(feature = "px8-ds-test-support")]
        match mutation {
            CheckedIhDirectApplicationMutation::PermuteCaptures => {
                if captures.len() < 2 {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "CheckedIhApplicationResult",
                        "the capture-permutation control found no non-degenerate Direct capture population",
                    ));
                }
                captures.swap(0, 1);
            }
            CheckedIhDirectApplicationMutation::DropCapture => {
                captures.pop();
            }
            CheckedIhDirectApplicationMutation::Exact
            | CheckedIhDirectApplicationMutation::DropCall
            | CheckedIhDirectApplicationMutation::VaryTransportIdentity
            | CheckedIhDirectApplicationMutation::EnvironmentForResult => {}
        }
        if captures.len() != worker_capture_count {
            #[cfg(feature = "px8-ds-test-support")]
            record_checked_ih_direct_application(CheckedIhDirectApplicationObservation {
                defining_function: self.defining_function_id.map(FuncId::as_u32),
                invocation_origin: format!("{:?}", pending.invocation_origin),
                application_origin: format!("{:?}", pending.application_origin),
                callee_origin: format!("{callee_origin:?}"),
                source_call_identity: format!("{identity:?}"),
                capture_count: captures.len(),
                emitted_call_count: 0,
                emitted_call: None,
                application_result_from_call: false,
            });
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "CheckedIhApplicationResult",
                "the Direct captured environment has a missing planner-ordered capture",
            ));
        }
        let suffix = captures
            .iter()
            .map(|(ordinal, origin, _)| (*ordinal, *origin))
            .collect::<Vec<_>>();
        if let Err(error) = self
            .static_transition_plan
            .validate_checked_ih_capture_suffix(transport.source_owner(), transport.seat(), &suffix)
        {
            #[cfg(feature = "px8-ds-test-support")]
            record_checked_ih_direct_application(CheckedIhDirectApplicationObservation {
                defining_function: self.defining_function_id.map(FuncId::as_u32),
                invocation_origin: format!("{:?}", pending.invocation_origin),
                application_origin: format!("{:?}", pending.application_origin),
                callee_origin: format!("{callee_origin:?}"),
                source_call_identity: format!("{identity:?}"),
                capture_count: captures.len(),
                emitted_call_count: 0,
                emitted_call: None,
                application_result_from_call: false,
            });
            return Err(error);
        }

        let mut captures = captures.into_iter();
        let mut inputs = Vec::with_capacity(envelope.len() + continuation_inputs.len());
        for role in &envelope {
            match role {
                ContinuationOrdinaryEnvelopeRole::NonrecursiveConstructorField {
                    source_position,
                } => inputs.push(
                    env.get(field_start + *source_position as usize)
                        .ok_or_else(|| {
                            unsupported(LoweringCause::PlannerInvariant,
                                "CheckedIhApplicationResult",
                                "a Direct nonrecursive field is outside the selected case environment",
                            )
                        })?
                        .value_at("a Direct checked-IH nonrecursive field")?
                        .clone(),
                ),
                ContinuationOrdinaryEnvelopeRole::WorkerCapture { ordinal, .. } => {
                    let (projected_ordinal, _, operand) = captures.next().ok_or_else(|| {
                        unsupported(LoweringCause::PlannerInvariant,
                            "CheckedIhApplicationResult",
                            "the Direct capture projection ended before its planner envelope",
                        )
                    })?;
                    if projected_ordinal != *ordinal {
                        return Err(unsupported(LoweringCause::PlannerInvariant,
                            "CheckedIhApplicationResult",
                            "the Direct capture projection is not in planner order",
                        ));
                    }
                    inputs.push(LoweringOperand::Carried(operand));
                }
            }
        }
        if captures.next().is_some() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "CheckedIhApplicationResult",
                "the Direct capture projection exceeds its planner envelope",
            ));
        }

        if continuation_inputs.len() != transport.continuation_input_count() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "CheckedIhApplicationResult",
                "the Direct continuation-input morphism has the wrong arity",
            ));
        }
        let access = self.function_local.checked_ih_generated_entry_access.as_ref()
            .ok_or_else(|| unsupported(LoweringCause::PlannerInvariant,
                "CheckedIhTransportConsumerSeat", "the Direct consumer has no generated-entry access"))?;
        let seat = CheckedIhTransportConsumerSeat::application(
            access.context(), pending.invocation_origin, pending.application_origin, callee_origin,
        );
        for input in continuation_inputs {
            let destination = self.static_transition_plan
                .continuation_input_index(transport, input.ordinal, input.coordinate, seat)
                .ok_or_else(|| {
                    unsupported(LoweringCause::PlannerInvariant,
                        "CheckedIhApplicationResult",
                        "the Direct transport has no destination for one continuation input at its application seat",
                    )
                })?;
            self.verify_checked_ih_transport_consumer_index(
                transport, input.ordinal, input.coordinate, seat, destination,
            )?;
            let operand = match destination {
                CheckedIhTransportInputDestination::LexicalEnvironment(index) => env
                    .get(index as usize)
                    .ok_or_else(|| {
                        unsupported(LoweringCause::PlannerInvariant,
                            "CheckedIhApplicationResult",
                            "a Direct lexical input is outside the selected case environment",
                        )
                    })?
                    .value_at("a Direct checked-IH continuation input")?
                    .clone(),
                CheckedIhTransportInputDestination::EntryFrame(slot) => self
                    .function_local
                    .defining_abi_operands
                    .get(slot as usize)
                    .cloned()
                    .ok_or_else(|| {
                        unsupported(LoweringCause::PlannerInvariant,
                            "CheckedIhApplicationResult",
                            "a Direct entry-frame input is outside the current ABI frame",
                        )
                    })?,
            };
            inputs.push(operand);
        }

        #[cfg(feature = "px8-ds-test-support")]
        let requested_identity =
            if mutation == CheckedIhDirectApplicationMutation::VaryTransportIdentity {
                self.function_local
                    .continuation_calls
                    .keys()
                    .find(|candidate| *candidate != &identity)
                    .cloned()
                    .ok_or_else(|| {
                        unsupported(LoweringCause::PlannerInvariant,
                        "CheckedIhApplicationResult",
                        "the transport-identity control found no neighboring declared continuation",
                    )
                    })?
            } else {
                identity.clone()
            };
        #[cfg(not(feature = "px8-ds-test-support"))]
        let requested_identity = identity.clone();
        if requested_identity != identity {
            #[cfg(feature = "px8-ds-test-support")]
            record_checked_ih_direct_application(CheckedIhDirectApplicationObservation {
                defining_function: self.defining_function_id.map(FuncId::as_u32),
                invocation_origin: format!("{:?}", pending.invocation_origin),
                application_origin: format!("{:?}", pending.application_origin),
                callee_origin: format!("{callee_origin:?}"),
                source_call_identity: format!("{identity:?}"),
                capture_count: worker_capture_count,
                emitted_call_count: 0,
                emitted_call: None,
                application_result_from_call: false,
            });
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "CheckedIhApplicationResult",
                "the Direct declared-call lookup varied away from the selected transport identity",
            ));
        }
        let target = self
            .function_local
            .continuation_calls
            .get(&requested_identity)
            .cloned()
            .ok_or_else(|| {
                unsupported(LoweringCause::PlannerInvariant,
                    "CheckedIhApplicationResult",
                    "the Direct transport target was not declared into the current Function",
                )
            })?;

        #[cfg(feature = "px8-ds-test-support")]
        if mutation == CheckedIhDirectApplicationMutation::DropCall {
            record_checked_ih_direct_application(CheckedIhDirectApplicationObservation {
                defining_function: self.defining_function_id.map(FuncId::as_u32),
                invocation_origin: format!("{:?}", pending.invocation_origin),
                application_origin: format!("{:?}", pending.application_origin),
                callee_origin: format!("{callee_origin:?}"),
                source_call_identity: format!("{identity:?}"),
                capture_count: worker_capture_count,
                emitted_call_count: 0,
                emitted_call: None,
                application_result_from_call: false,
            });
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "CheckedIhApplicationResult",
                "the Direct application emitted zero calls for one governed arrival",
            ));
        }

        let (returned, call) = self.call_declared_unit_target(
            builder,
            target,
            &inputs,
            None,
            #[cfg(test)]
            None,
        )?;
        self.function_local
            .checked_ih_transport_emissions
            .push((transport.clone(), call));
        if !self.continuation_candidate_is_consumed(&identity) {
            self.settle_continuation_candidate(
                &identity,
                super::units::CandidateDisposition::InlineNoCall,
            )?;
        }

        #[cfg(feature = "px8-ds-test-support")]
        if mutation == CheckedIhDirectApplicationMutation::EnvironmentForResult {
            let _substituted = CheckedIhApplicationResult {
                word: environment,
            };
            record_checked_ih_direct_application(CheckedIhDirectApplicationObservation {
                defining_function: self.defining_function_id.map(FuncId::as_u32),
                invocation_origin: format!("{:?}", pending.invocation_origin),
                application_origin: format!("{:?}", pending.application_origin),
                callee_origin: format!("{callee_origin:?}"),
                source_call_identity: format!("{identity:?}"),
                capture_count: worker_capture_count,
                emitted_call_count: 1,
                emitted_call: Some(format!("{call:?}")),
                application_result_from_call: false,
            });
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "CheckedIhApplicationResult",
                "the Direct application substituted its captured environment for the emitted call Result",
            ));
        }

        let result = CheckedIhApplicationResult::from_declared_call(returned)?;
        #[cfg(feature = "px8-ds-test-support")]
        record_checked_ih_direct_application(CheckedIhDirectApplicationObservation {
            defining_function: self.defining_function_id.map(FuncId::as_u32),
            invocation_origin: format!("{:?}", pending.invocation_origin),
            application_origin: format!("{:?}", pending.application_origin),
            callee_origin: format!("{callee_origin:?}"),
            source_call_identity: format!("{identity:?}"),
            capture_count: worker_capture_count,
            emitted_call_count: 1,
            emitted_call: Some(format!("{call:?}")),
            application_result_from_call: true,
        });
        Ok(result)
    }

    #[cfg(feature = "px8-ds-test-support")]
    pub(super) fn formed_base_path_selected_value_kind(
        &self,
        transport: &CheckedIhEnvironmentTransport,
        env: &[LoweringEnvironmentBinding],
    ) -> &'static str {
        // Read the exact selected binding that call_tail reads below, without
        // changing its production behavior or turning a diagnostic miss into
        // a new build refusal.
        let Ok(units) = self.static_transition_plan.continuation_units() else {
            return "UnknownUnit";
        };
        let Some(unit) = units.into_iter().find(|unit| unit.id() == transport.source_specialization())
        else {
            return "UnknownUnit";
        };
        let Some(index) = unit
            .recursive_positions()
            .len()
            .checked_add(unit.recursive_position() as usize)
        else {
            return "UnknownIndex";
        };
        match env.get(index) {
            Some(LoweringEnvironmentBinding::Value(LoweringOperand::Residual(_))) => "Residual",
            Some(LoweringEnvironmentBinding::Value(LoweringOperand::Carried(_))) => "Carried",
            Some(LoweringEnvironmentBinding::Value(LoweringOperand::Specialized(_))) => "Specialized",
            Some(LoweringEnvironmentBinding::StaticWorker(_)) => "StaticWorker",
            None => "MissingBinding",
        }
    }

    pub(super) fn call_tail_checked_ih_transport_from_case_environment(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        transport: &CheckedIhEnvironmentTransport,
        env: &[LoweringEnvironmentBinding],
        consumer_seat: Option<CheckedIhTransportConsumerSeat>,
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        let identity = transport.source_call_identity().clone();
        let destination_owner = self.defining_emission_owner.ok_or_else(|| {
            unsupported(LoweringCause::PlannerInvariant,
                "CheckedIhEnvironmentTransport",
                "a checked-IH force transport has no destination emission owner",
            )
        })?;
        if destination_owner != transport.destination_owner()
            || transport.source_specialization() != identity.target()
        {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "CheckedIhEnvironmentTransport",
                "the checked-IH force transport disagrees with its source or destination endpoint",
            ));
        }
        let unit = self
            .static_transition_plan
            .continuation_units()?
            .into_iter()
            .find(|unit| unit.id() == transport.source_specialization())
            .ok_or_else(|| {
                unsupported(LoweringCause::PlannerInvariant,
                    "CheckedIhEnvironmentTransport",
                    "the transport source has no continuation unit",
                )
            })?;
        let recursive_count = unit.recursive_positions().len();
        let field_count = unit
            .ordinary_envelope()?
            .iter()
            .filter(|role| {
                matches!(
                    role,
                    ContinuationOrdinaryEnvelopeRole::NonrecursiveConstructorField { .. }
                )
            })
            .count()
            .checked_add(recursive_count)
            .ok_or_else(|| {
                unsupported(LoweringCause::Capacity,
                    "CheckedIhEnvironmentTransport",
                    "the transport source constructor field count overflowed",
                )
            })?;
        let field_start = recursive_count;
        let fields_end = field_start.checked_add(field_count).ok_or_else(|| {
            unsupported(LoweringCause::Capacity,
                "CheckedIhEnvironmentTransport",
                "the transport source case environment range overflowed",
            )
        })?;
        if env.len() < fields_end {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "CheckedIhEnvironmentTransport",
                "the selected case environment is shorter than its IH prefix plus constructor field run",
            ));
        }
        let selected_index = field_start
            .checked_add(unit.recursive_position() as usize)
            .ok_or_else(|| {
                unsupported(LoweringCause::Capacity,
                    "CheckedIhEnvironmentTransport",
                    "the selected recursive field index overflowed",
                )
            })?;
        let selected_worker = match env.get(selected_index) {
            Some(LoweringEnvironmentBinding::StaticWorker(worker)) => worker,
            Some(LoweringEnvironmentBinding::Value(operand @ (LoweringOperand::Residual(_)
                | LoweringOperand::Carried(_)))) => {
                // A pass-through retains R; an unwrapped ordinary K stays K.
                let _ = self.checked_ih_transport_child(builder, operand.clone(), transport)?;
                if !self.continuation_candidate_is_consumed(&identity) {
                    self.settle_continuation_candidate(
                        &identity,
                        super::units::CandidateDisposition::InlineNoCall,
                    )?;
                }
                return Ok(operand.clone());
            }
            Some(LoweringEnvironmentBinding::Value(LoweringOperand::Specialized(_)))

            | None => {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "CheckedIhEnvironmentTransport",
                    "the transport source case environment holds neither its selected static worker nor the already-transported environment word at the ruled recursive field",
                ));
            }
        };
        if selected_worker.closure_origin != transport.seat()
            || selected_worker.body_origin != unit.worker_body_origin()
            || selected_worker.declared_arity != unit.worker_declared_arity()
            || selected_worker.captures.len() != unit.worker_capture_count()
        {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "CheckedIhEnvironmentTransport",
                "the selected worker binding disagrees with the transport's stable closure code identity",
            ));
        }

        let envelope = unit.ordinary_envelope()?;
        let mut ordinary = Vec::with_capacity(envelope.len());
        let mut suffix = Vec::new();
        for role in &envelope {
            match role {
                ContinuationOrdinaryEnvelopeRole::NonrecursiveConstructorField {
                    source_position,
                } => {
                    let binding = env
                        .get(field_start + *source_position as usize)
                        .ok_or_else(|| {
                            unsupported(LoweringCause::PlannerInvariant,
                                "CheckedIhEnvironmentTransport",
                                "a nonrecursive transport field is outside the selected case environment",
                            )
                        })?;
                    ordinary.push(
                        binding
                            .value_at("a checked-IH transport nonrecursive field")?
                            .clone(),
                    );
                }
                ContinuationOrdinaryEnvelopeRole::WorkerCapture {
                    ordinal, source, ..
                } => {
                    if let ContinuationWorkerCaptureSource::StaticArgumentRun { .. } = source {
                        return Err(unsupported(LoweringCause::Fragment, "ClosureArgument",
                            "a checked-IH transport names a closure-argument worker's static argument run word, which native lowering does not assemble",
                        ));
                    }
                    let ContinuationWorkerCaptureSource::Lexical(origin) = source else {
                        return Err(unsupported(LoweringCause::PlannerInvariant,
                            "CheckedIhEnvironmentTransport",
                            "a checked-IH transport capture has no lexical source occurrence",
                        ));
                    };
                    let capture = selected_worker
                        .captures
                        .get(*ordinal as usize)
                        .cloned()
                        .ok_or_else(|| {
                            unsupported(LoweringCause::PlannerInvariant,
                                "CheckedIhEnvironmentTransport",
                                "a transport capture ordinal is outside the selected worker's capture run",
                            )
                        })?;
                    suffix.push((*ordinal, *origin));
                    ordinary.push(capture);
                }
            }
        }
        self.static_transition_plan
            .validate_checked_ih_capture_suffix(
                transport.source_owner(),
                transport.seat(),
                &suffix,
            )?;

        let inputs_view = unit.continuation_inputs()?;
        if inputs_view.len() != transport.continuation_input_count() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "CheckedIhEnvironmentTransport",
                "the transport continuation-input morphism has the wrong arity",
            ));
        }
        let seat = consumer_seat.ok_or_else(|| unsupported(LoweringCause::PlannerInvariant,
            "CheckedIhTransportConsumerSeat", "the Tail consumer has no admitted current-call seat"))?;
        let mut continuation_inputs = Vec::with_capacity(inputs_view.len());
        for input in inputs_view {
            let destination = self.static_transition_plan
                .continuation_input_index(transport, input.ordinal, input.coordinate, seat)
                .ok_or_else(|| {
                    unsupported(LoweringCause::PlannerInvariant,
                        "CheckedIhEnvironmentTransport",
                        "the transport has no destination for one declared input at its Tail seat",
                    )
                })?;
            self.verify_checked_ih_transport_consumer_index(
                transport, input.ordinal, input.coordinate, seat, destination,
            )?;
            let operand = match destination {
                CheckedIhTransportInputDestination::LexicalEnvironment(index) => env
                    .get(index as usize)
                    .ok_or_else(|| {
                        unsupported(LoweringCause::PlannerInvariant,
                            "CheckedIhEnvironmentTransport",
                            "a transport lexical destination is outside the selected case environment",
                        )
                    })?
                    .value_at("a checked-IH transport continuation input")?
                    .clone(),
                CheckedIhTransportInputDestination::EntryFrame(slot) => self
                    .function_local
                    .defining_abi_operands
                    .get(slot as usize)
                    .cloned()
                    .ok_or_else(|| {
                        unsupported(LoweringCause::PlannerInvariant,
                            "CheckedIhEnvironmentTransport",
                            "a transport entry-frame destination is outside the current ABI frame",
                        )
                    })?,
            };
            continuation_inputs.push(operand);
        }
        ordinary.extend(continuation_inputs.iter().cloned());
        let target = self
            .function_local
            .continuation_calls
            .get(&identity)
            .cloned()
            .ok_or_else(|| {
                unsupported(LoweringCause::PlannerInvariant,
                    "CheckedIhEnvironmentTransport",
                    "the checked-IH force target was not declared into the transport destination",
                )
            })?;
        let (returned, call) = self.call_declared_unit_target(
            builder,
            target,
            &ordinary,
            None,
            #[cfg(test)]
            None,
        )?;
        self.function_local
            .checked_ih_transport_emissions
            .push((transport.clone(), call));
        if !self.continuation_candidate_is_consumed(&identity) {
            self.settle_continuation_candidate(
                &identity,
                super::units::CandidateDisposition::InlineNoCall,
            )?;
        }
        Ok(returned)
    }

    /// D3-RECUT (b2), the R3 answer-collapse closeout — run the specialized
    /// continuation unit's k-Match at the collapse for a governed Tail composed
    /// return, routing the bare deforested answer to the function-local shared
    /// `Ret` block.
    ///
    /// Architect ruling `evt_3yqs95r5x2ang` (R3, the option-(a) realization). The
    /// InlineNoCall carried-environment return is the transport's
    /// captured-environment carrier: its `source_record` is a `Constructor` whose
    /// fields are the selected worker captures at capture ordinal (measured:
    /// `children == worker_capture_count`). We reassemble the continuation unit's
    /// ordinary frame from words that are ALREADY LIVE at the collapse:
    ///
    /// - nonrecursive producer-`Construct` fields from the current case
    ///   environment (`env[field_start + source_position]`);
    /// - selected worker captures PROJECTED from the captured-environment carrier
    ///   (`emit_carrier_field(captured_word, ordinal)`) — the exact means the
    ///   Direct route already uses (see `call_direct_*`, `emit_carrier_field(
    ///   environment.word, *ordinal)`), NOT the InlineNoCall-absent worker;
    /// - continuation inputs from the transport's validated input destinations.
    ///
    /// Then it runs the unit body's deforested payload
    /// (`Construct{ ITree::Ret, [payload] }`) on that frame via `lower_expr`,
    /// which for a non-trivial k routes the carried scrutinee through
    /// `lower_carried_match`; for a trivial/identity k the payload is a plain
    /// word. The result is the bare answer the `ITree::Ret` would wrap, i.e.
    /// exactly the shared `Ret` block's single input, so it routes straight
    /// there. No stored/carried runtime value is introduced and no worker is
    /// consulted — the AC-NO-BOUNDARY-REOPEN means-(a) boundary holds. The jump
    /// seals this predecessor; the caller returns the `RecursiveBackedge`
    /// disposition.
    /// The R3 forward-Ret shape gate, at CONSUMPTION (Architect ruling A,
    /// evt_h0vgd11g5xfb). Formation is unnarrowed -- every real Tail producer-to-Ret
    /// route forms its authority (`planned == formed == base`) -- so a formed Tail
    /// authority's worker body may be either a pure `Ret{Match}` remap or an
    /// effect-performing body. The forward-SSA-edge closeout claims ONLY the pure
    /// `Construct{ ..::ITree::Ret, [payload] }` shape (the funded READ half); an
    /// effect body returns `false` and the seam routes it through the existing
    /// machinery (the base `call_tail -> Continue` path), which inc2's (a) closeout
    /// will later consume instead. This is the sole place the shape is decided.
    pub(super) fn tail_worker_body_is_ret_kmatch(
        &self,
        transport: &CheckedIhEnvironmentTransport,
    ) -> Result<bool, CraneliftBackendError> {
        let body_origin = self
            .static_transition_plan
            .continuation_units()?
            .into_iter()
            .find(|unit| unit.id() == transport.source_specialization())
            .ok_or_else(|| {
                unsupported(LoweringCause::PlannerInvariant,
                    "ComposedReturnForwardRet",
                    "the transport source has no continuation unit",
                )
            })?
            .worker_body_origin();
        Ok(matches!(
            self.retained_body_occurrence(body_origin)?.expr,
            RuntimeExpr::Construct { constructor, args }
                if constructor == &self.process_symbols.itree_ret && args.len() == 1
        ))
    }

    /// (A) preventive collapsibility guard (inc2, Architect evt_1z9x00y6ydjtf).
    /// A thin consumption-side wrapper over the plan predicate: the forward-Ret
    /// edge may fire ONLY for a value-returning tail whose producer result reaches
    /// the strict-Ret sink through pure value-narrowing. The seat ANDs this with
    /// `tail_worker_body_is_ret_kmatch`; a non-collapsible (effect / recursor /
    /// join-resuming) tail falls to the base source-machine path. Fail-safe: any
    /// ambiguity is `false` (base). Scopes the edge without narrowing formation.
    pub(super) fn tail_route_is_forward_edge_collapsible(
        &self,
        transport: &CheckedIhEnvironmentTransport,
    ) -> Result<bool, CraneliftBackendError> {
        self.static_transition_plan
            .checked_ih_forward_edge_route_collapsible(transport)
    }

    #[cfg(feature = "px8-ds-test-support")]
    pub(super) fn tail_route_forward_edge_body_purities(
        &self,
        transport: &CheckedIhEnvironmentTransport,
    ) -> Result<Vec<bool>, CraneliftBackendError> {
        self.static_transition_plan
            .checked_ih_forward_edge_route_body_purities(transport)
    }

    pub(super) fn emit_composed_return_ret_kmatch_closeout(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        authority: ComposedReturnForwardRetAuthority,
        transport: &CheckedIhEnvironmentTransport,
        env: &[LoweringEnvironmentBinding],
        consumer_seat: Option<CheckedIhTransportConsumerSeat>,
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        self.pending_computational_ih_call.take();
        // The InlineNoCall carried-environment return IS the captured-environment
        // carrier; this call also settles the continuation candidate exactly once.
        let captured = self.call_tail_checked_ih_transport_from_case_environment(
            builder, transport, env, consumer_seat,
        )?;
        let captured_word = match captured {
            LoweringOperand::Residual(residual) => self.checked_ih_transport_child(
                builder, LoweringOperand::Residual(residual), transport,
            )?,
            LoweringOperand::Carried(word) => word,
            LoweringOperand::Specialized(_) => return Err(unsupported(LoweringCause::PlannerInvariant,
                "ComposedReturnRetKMatch",
                "the InlineNoCall continuation return is not a captured-environment word",
            )),
        };
        // The context body's Parameter-0 (`outcome`) is the continuation's bound
        // result, held in the captured-environment carrier at the descriptor-derived
        // ordinal the planner recorded on the Tail route (R3 Case-B, Architect
        // ruling evt_6s66s11vtf2m1). Read it from the plan proof; never a literal
        // ordinal, never a numeric formula.
        let outcome_ordinal = authority._plan.fresh_result_capture_ordinal() as usize;
        // Read every owned fact off the continuation unit up front, so the unit
        // view is dropped before any `&mut self` emit below.
        let (envelope, inputs_view, body_origin) = {
            let unit = self
                .static_transition_plan
                .continuation_units()?
                .into_iter()
                .find(|unit| unit.id() == transport.source_specialization())
                .ok_or_else(|| {
                    unsupported(LoweringCause::PlannerInvariant,
                        "ComposedReturnRetKMatch",
                        "the transport source has no continuation unit",
                    )
                })?;
            (
                unit.ordinary_envelope()?,
                unit.continuation_inputs()?,
                unit.worker_body_origin(),
            )
        };
        let mut ordinary = Vec::with_capacity(envelope.len() + transport.continuation_input_count());
        for role in &envelope {
            match role {
                ContinuationOrdinaryEnvelopeRole::NonrecursiveConstructorField { .. } => {
                    // Parameter-0 = the continuation's bound result (`outcome`),
                    // projected from the captured-environment carrier at the
                    // descriptor-derived ordinal — the same means-(a) projection the
                    // captures use, sourced from the Tail route's recorded ordinal.
                    let field =
                        self.emit_carrier_field(builder, captured_word, outcome_ordinal)?;
                    ordinary.push(LoweringOperand::Carried(field));
                }
                ContinuationOrdinaryEnvelopeRole::WorkerCapture { ordinal, source, .. } => {
                    if let ContinuationWorkerCaptureSource::StaticArgumentRun { .. } = source {
                        return Err(unsupported(LoweringCause::Fragment, "ClosureArgument",
                            "a composed return names a closure-argument worker's static argument run word, which native lowering does not assemble",
                        ));
                    }
                    let ContinuationWorkerCaptureSource::Lexical(_) = source else {
                        return Err(unsupported(LoweringCause::PlannerInvariant,
                            "ComposedReturnRetKMatch",
                            "a continuation worker capture has no lexical source occurrence",
                        ));
                    };
                    // Means-(a): project the capture from the captured-environment
                    // carrier already present at the collapse — the same route the
                    // Direct application uses — never the InlineNoCall-absent worker.
                    let field = self.emit_carrier_field(builder, captured_word, *ordinal as usize)?;
                    ordinary.push(LoweringOperand::Carried(field));
                }
            }
        }
        if inputs_view.len() != transport.continuation_input_count() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ComposedReturnRetKMatch",
                "the transport continuation-input morphism has the wrong arity",
            ));
        }
        let seat = consumer_seat.ok_or_else(|| unsupported(LoweringCause::PlannerInvariant,
            "CheckedIhTransportConsumerSeat", "the closeout has no admitted current-call seat"))?;
        for input in &inputs_view {
            let destination = self.static_transition_plan
                .continuation_input_index(transport, input.ordinal, input.coordinate, seat)
                .ok_or_else(|| {
                    unsupported(LoweringCause::PlannerInvariant,
                        "ComposedReturnRetKMatch",
                        "the transport has no destination for one declared input at its closeout seat",
                    )
                })?;
            self.verify_checked_ih_transport_consumer_index(
                transport, input.ordinal, input.coordinate, seat, destination,
            )?;
            let operand = match destination {
                CheckedIhTransportInputDestination::LexicalEnvironment(index) => env
                    .get(index as usize)
                    .ok_or_else(|| {
                        unsupported(LoweringCause::PlannerInvariant,
                            "ComposedReturnRetKMatch",
                            "a transport lexical destination is outside the selected case environment",
                        )
                    })?
                    .value_at("a composed-return k-Match continuation input")?
                    .clone(),
                CheckedIhTransportInputDestination::EntryFrame(slot) => self
                    .function_local
                    .defining_abi_operands
                    .get(slot as usize)
                    .cloned()
                    .ok_or_else(|| {
                        unsupported(LoweringCause::PlannerInvariant,
                            "ComposedReturnRetKMatch",
                            "a transport entry-frame destination is outside the current ABI frame",
                        )
                    })?,
            };
            ordinary.push(operand);
        }
        // The continuation body is `Construct{ ITree::Ret, [ deforested payload ] }`.
        // Running the single payload argument on the reassembled frame yields the
        // bare answer the `ITree::Ret` would wrap — i.e. exactly the shared Ret
        // block's input.
        let body_expr = self.retained_body_occurrence(body_origin)?.expr.clone();
        let RuntimeExpr::Construct { args, .. } = &body_expr else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ComposedReturnRetKMatch",
                "the continuation body is not an ITree::Ret constructor",
            ));
        };
        let [payload] = args.as_slice() else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ComposedReturnRetKMatch",
                "the ITree::Ret continuation body does not carry exactly one payload argument",
            ));
        };
        let payload = self.child_occurrence(body_origin, 0, payload)?;
        let payload_origin = payload.static_origin;
        let frame_env: Vec<LoweringEnvironmentBinding> = ordinary
            .into_iter()
            .map(LoweringEnvironmentBinding::Value)
            .collect();
        // CAPACITY step 7b follow-up: the payload is a child of the transport
        // unit's planner-named worker body root, another source body entered
        // inline here. Released before `?`.
        let entry = SourceBodyEntry::enter(self, body_origin)?;
        let answer = self.lower_expr(builder, payload, &frame_env);
        entry.release(self);
        let answer = answer?;
        if match &answer {
            LoweringOperand::Specialized(Lowered::RecursiveBackedge) => true,
            LoweringOperand::Residual(_) => false,
            LoweringOperand::Specialized(_) | LoweringOperand::Carried(_) => false,
        } {
            return Ok(LoweringOperand::Specialized(Lowered::RecursiveBackedge));
        }
        let answer = self.carried_join_arm(
            builder,
            payload_origin,
            answer,
            None,
            "a composed-return Ret k-Match answer",
        )?;
        #[cfg(feature = "px8-ds-test-support")]
        let edge_word = if composed_return_forward_ret_authority_mutation()
            == ComposedReturnForwardRetAuthorityMutation::SubstituteForwardEdgeWord
        {
            // AC-CAUSAL-PAIR (b): keep the edge and the sink but carry an
            // independent non-result word; a fixture that still greened would not
            // depend on the exact k-Match answer reaching the exit.
            builder.ins().iconst(types::I64, 0)
        } else {
            answer.word
        };
        #[cfg(not(feature = "px8-ds-test-support"))]
        let edge_word = answer.word;
        builder
            .ins()
            .jump(authority.return_body, &[edge_word.into()]);
        Ok(LoweringOperand::Specialized(Lowered::RecursiveBackedge))
    }

    /// **`RT-DECL-CLOSURE-PORT` `D5a` — the claim/call machinery, factored to
    /// run after identity resolution and shared by both consumption seats.**
    ///
    /// ⭐ The split is the whole point of `D5a` contract 4. The retained-frame
    /// seat resolves its identity from the four-field selector because the
    /// active computational frame still holds alternative and position; the
    /// detached-result seat resolves the *same kind* of identity from the
    /// planner's result-edge projection because that frame is gone. ⛔ Neither
    /// seat is privileged and neither fakes the other's operands: what is
    /// common — claim once under the defining owner, resolve this Function's
    /// own declared target, append the projected captures, emit one direct
    /// call, record the `Inst` — lives here exactly once.
    /// **`RT-CONTSRC-PRODUCER-LOCAL` `D3b` (re-cut) — resolve the DIRECT
    /// EMISSION claim**, the one consumer that reads `producer_env`.
    ///
    /// ⛔ **It takes only `views.direct_emission`.** There is no arm that falls
    /// back to the capture view, and none that searches for "whichever claim
    /// fits": the two consumers hold different environments, which is exactly
    /// what `D3c` measured, so borrowing the other's index is the defect.
    ///
    /// ⛔ **Root provenance is not consulted.** Both root arms are lawful here;
    /// what must hold is that the claim names *this* seat or *this* frame.
    /// Census of the direct-emission resolver's arrivals (Architect
    /// evt_4arzpwv9hrxsa), keyed (caller, claim, destination, defining-owner
    /// kind). Test support only: under `px8-ds-test-support`, when
    /// `KEN_SFRAME_CLAIM_CENSUS` names a file, one line per arrival is appended
    /// to it, so a subprocess build is observable from its test.
    #[cfg(feature = "px8-ds-test-support")]
    pub(super) fn record_direct_emission_census(
        &self,
        caller: &str,
        claim: ContinuationEnvironmentClaim,
        destination: CheckedIhTransportInputDestination,
    ) {
        use std::io::Write as _;
        let Some(path) = std::env::var_os("KEN_SFRAME_CLAIM_CENSUS") else {
            return;
        };
        let claim = match claim {
            ContinuationEnvironmentClaim::CurrentLexical { .. } => "CurrentLexical",
            ContinuationEnvironmentClaim::ClosureArgumentLexical { .. } => "ClosureArgumentLexical",
            ContinuationEnvironmentClaim::EntryFrame { frame, .. } => match frame {
                ContinuationFrameIdentity::Predeclared(_) => "EntryFrame(Predeclared)",
                ContinuationFrameIdentity::GeneratedContext { .. } => "EntryFrame(Generated)",
                ContinuationFrameIdentity::ClosureArgument(_) => "EntryFrame(ClosureArgument)",
            },
        };
        let destination = match destination {
            CheckedIhTransportInputDestination::LexicalEnvironment(_) => "LexicalEnvironment",
            CheckedIhTransportInputDestination::EntryFrame(_) => "EntryFrame",
        };
        let owner = match self.defining_emission_owner {
            Some(ContinuationEmissionOwner::Predeclared(_)) => "Predeclared",
            Some(ContinuationEmissionOwner::ClosureArgument(_)) => "ClosureArgument",
            Some(ContinuationEmissionOwner::Specialization(_)) => "Generated",
            Some(ContinuationEmissionOwner::Fusion(_)) => "Fusion",
            None => "None",
        };
        if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(file, "census caller={caller} claim={claim} destination={destination} owner={owner}");
        }
    }

    pub(super) fn resolve_direct_emission_claim(
        &self,
        requested: &ContinuationSourceSlotAuthority,
        views: ContinuationAvailabilityViews,
        defining_owner: ContinuationEmissionOwner,
        seat: ContinuationDirectEmissionSeat,
    ) -> Result<CheckedIhTransportInputDestination, CraneliftBackendError> {
        // ⛔ The complete requested slot is threaded in, not reassembled here.
        // The alias rule tests exact equality of the whole record, so a seam that
        // rebuilt it would be a second definition of "the same value".
        let coordinate = requested.coordinate;
        let Some(claim) = views.direct_emission else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ContinuationSpecialization",
                format!(
                    "a continuation input carries no direct-emission availability claim, so \
                     nothing says where this emission seat holds {coordinate:?}; \
                     RT-CONTSRC-PRODUCER-LOCAL D3b refuses rather than reading the \
                     context-capture claim, which is an index into a different environment"
                ),
            ));
        };
        match claim {
            // Native lowering does not emit a closure-argument specialization's
            // continuations; the owner validator refuses them before emission.
            ContinuationEnvironmentClaim::ClosureArgumentLexical {
                specialization,
                producer_result_origin,
                emission_origin,
                lexical_environment_origin,
                nearest_alias_index,
            } => {
                // A closure-argument unit lowers its original owner's body under S, so the
                // lexical environment at this seat is the original owner's. The planner's
                // index is checked against the planner's own walk of that seat, never
                // re-derived here.
                if defining_owner != ContinuationEmissionOwner::ClosureArgument(specialization) {
                    return Err(self.static_transition_plan.closure_argument_unowned_family_refusal(specialization, crate::cranelift_backend::planning::ClosureArgumentOwnerFamily::ContinuationLowering));
                }
                if seat.emission_origin != emission_origin
                    || seat.producer_result_origin != producer_result_origin
                {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ContinuationSpecialization",
                        "a closure-argument lexical claim is keyed to a different emission occurrence \
                         than the one now emitting, so the binder depth it counted is not the depth in \
                         force here",
                    ));
                }
                // m4 (CASL AC-2): shift the index this consumer indexes with,
                // between the claim and its revalidation, so the revalidation
                // must refuse it. The counter proves the mutation fired.
                #[cfg(feature = "casl-closure-argument-lexical-shift")]
                let nearest_alias_index = if crate::cranelift_backend::lowering::casl_shift_closure_argument_lexical_index() {
                    crate::cranelift_backend::lowering::record_casl_closure_argument_lexical_shift();
                    nearest_alias_index.wrapping_add(1)
                } else {
                    nearest_alias_index
                };
                let original_owner = self.static_transition_plan
                    .closure_argument_specialization(specialization)?
                    .original_owner;
                verify_current_lexical_availability(
                    &self.static_transition_plan,
                    original_owner,
                    producer_result_origin,
                    emission_origin,
                    lexical_environment_origin,
                    requested,
                    nearest_alias_index,
                )?;
                Ok(CheckedIhTransportInputDestination::LexicalEnvironment(nearest_alias_index))
            }
            ContinuationEnvironmentClaim::CurrentLexical {
                emission_owner,
                producer_result_origin,
                emission_origin,
                lexical_environment_origin,
                nearest_alias_index,
            } => {
                // ⛔ A current-lexical claim is authority over a PREDECLARED
                // retained environment. A generated context lowers a raw body
                // and does not stand in the producer's semantic environment, so
                // the claim is refused BEFORE any operand run is indexed.
                let ContinuationEmissionOwner::Predeclared(owner) = defining_owner else {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ContinuationSpecialization",
                        "a current-lexical availability claim was presented to a generated \
                         emission context, which holds no retained lexical environment for the \
                         producer; its nearest-alias index has nothing here to index and \
                         RT-CONTSRC-PRODUCER-LOCAL D3b refuses rather than reading it as a \
                         frame slot",
                    ));
                };
                if emission_owner != owner {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ContinuationSpecialization",
                        format!(
                            "a current-lexical claim names emission owner {emission_owner:?}, \
                             which is not the unit currently being defined ({owner:?}), so its \
                             index counts binders in an environment this seat never stands in"
                        ),
                    ));
                }
                if seat.emission_origin != emission_origin
                    || seat.producer_result_origin != producer_result_origin
                {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ContinuationSpecialization",
                        "a current-lexical claim is keyed to a different emission occurrence \
                         than the one now emitting, so the binder depth it counted is not the \
                         depth in force here",
                    ));
                }
                // `D3b` — the two CONSUMPTION-boundary mutations.
                //
                // ⛔ Applied here, between the claim and its revalidation, and
                // nowhere else. They perturb what this consumer INDEXES WITH,
                // which is the decision the revalidation below exists to check;
                // perturbing the claim earlier would measure the planner instead.
                //
                // ⚠ **Re-seated by the re-cut.** These previously fired inside
                // `resolve_continuation_immediate`, which the re-cut deleted, and
                // for one commit they fired nowhere at all -- the row kept
                // asserting while measuring the unmutated route. That is why the
                // row asserts `applications > 0` before it asserts anything about
                // the refusal.
                #[cfg(test)]
                let nearest_alias_index = {
                    use crate::cranelift_backend::lowering::{
                        d3b_consumer_mutation, record_d3b_consumer_application, D3bConsumerMutation,
                    };
                    match d3b_consumer_mutation() {
                        D3bConsumerMutation::Exact => nearest_alias_index,
                        D3bConsumerMutation::ConsumeLocatorIndex => {
                            match coordinate {
                                ContinuationSourceCoordinate::ProducerLocal { locator, .. } => {
                                    record_d3b_consumer_application();
                                    locator.environment_index
                                }
                                // ⛔ Declines rather than perturbing an entry
                                // root: an entry coordinate carries no locator,
                                // so there is no introduction index to consume
                                // and a substitute would measure an invented
                                // number.
                                ContinuationSourceCoordinate::EntryAbi { .. } => {
                                    nearest_alias_index
                                }
                            }
                        }
                        D3bConsumerMutation::ShiftProducerLocalSlot => match coordinate {
                            ContinuationSourceCoordinate::ProducerLocal { .. } => {
                                record_d3b_consumer_application();
                                nearest_alias_index.wrapping_add(1)
                            }
                            ContinuationSourceCoordinate::EntryAbi { .. } => nearest_alias_index,
                        },
                    }
                };
                // ⭐ The claim's index is CHECKED against the planner's own walk
                // of this seat, never re-derived here. See
                // `verify_current_lexical_availability`.
                verify_current_lexical_availability(
                    &self.static_transition_plan,
                    emission_owner,
                    producer_result_origin,
                    emission_origin,
                    lexical_environment_origin,
                    requested,
                    nearest_alias_index,
                )?;
                Ok(CheckedIhTransportInputDestination::LexicalEnvironment(nearest_alias_index))
            }
            ContinuationEnvironmentClaim::EntryFrame {
                frame,
                declared_slot,
            } => {
                // The direct-emission consumer reads an entry frame only when
                // the emitting frame IS that frame -- a generated context
                // emitting from its own operand run.
                self.verify_entry_frame(coordinate, frame, declared_slot, defining_owner)?;
                Ok(CheckedIhTransportInputDestination::EntryFrame(declared_slot))
            }
        }
    }

    /// **`D3b` (re-cut) — resolve the CONTEXT-CAPTURE claim**, the consumer that
    /// reads `function_local.defining_abi_operands`.
    ///
    /// ⛔ A current-lexical claim is **refused outright** here: this consumer
    /// holds an entry-frame operand run and no semantic environment at all, so a
    /// nearest-alias index has nothing to index. That refusal is by **consumer
    /// environment identity**, not by root domain.
    pub(super) fn resolve_context_capture_claim(
        &self,
        coordinate: ContinuationSourceCoordinate,
        views: ContinuationAvailabilityViews,
        defining_owner: ContinuationEmissionOwner,
    ) -> Result<u32, CraneliftBackendError> {
        let Some(claim) = views.context_capture else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ContinuationSpecialization",
                format!(
                    "a generated context capture carries no context-capture availability claim, \
                     so nothing says where this frame holds {coordinate:?}; \
                     RT-CONTSRC-PRODUCER-LOCAL D3b refuses rather than reading the \
                     direct-emission claim, whose index counts binders in a lexical environment \
                     this consumer does not hold"
                ),
            ));
        };
        match claim {
            ContinuationEnvironmentClaim::ClosureArgumentLexical { specialization, .. } => Err(self.static_transition_plan.closure_argument_unowned_family_refusal(specialization, crate::cranelift_backend::planning::ClosureArgumentOwnerFamily::ContinuationLowering)),
            ContinuationEnvironmentClaim::CurrentLexical { .. } => Err(unsupported(LoweringCause::PlannerInvariant,
                "ContinuationSpecialization",
                "a current-lexical availability claim was presented to the entry-frame capture \
                 consumer, which holds an ABI operand run and no semantic environment; a \
                 nearest-alias lexical index is not a frame slot and \
                 RT-CONTSRC-PRODUCER-LOCAL D3b refuses rather than indexing with it",
            )),
            ContinuationEnvironmentClaim::EntryFrame {
                frame,
                declared_slot,
            } => {
                self.verify_entry_frame(coordinate, frame, declared_slot, defining_owner)?;
                Ok(declared_slot)
            }
        }
    }

    /// **`D3b` (re-cut) — an entry-frame claim is lawful only where the frame it
    /// names is the frame this consumer actually holds, AND that frame really
    /// declares a member for the full coordinate at the declared slot.**
    ///
    /// ⛔ Membership is the check, not a numeric agreement. The retired law
    /// compared `immediate_slot` against `source_abi_position`, which is a
    /// relation between a frame position and a ROOT position — the coupling
    /// `D3c` falsified.
    fn verify_entry_frame(
        &self,
        coordinate: ContinuationSourceCoordinate,
        frame: ContinuationFrameIdentity,
        declared_slot: u32,
        defining_owner: ContinuationEmissionOwner,
    ) -> Result<(), CraneliftBackendError> {
        match (frame, defining_owner) {
            // A closure-argument unit is defined under its own
            // `ClosureArgument(S)` owner, so a claim naming S's entry frame is
            // checked against S's entry run, as the predeclared arm below.
            (
                ContinuationFrameIdentity::ClosureArgument(named),
                ContinuationEmissionOwner::ClosureArgument(held),
            ) => {
                if named != held {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ContinuationSpecialization",
                        format!(
                            "an entry-frame claim names closure-argument frame {named:?}, which \
                             is not the frame being defined ({held:?}); its declared slot indexes \
                             an operand run this consumer does not hold"
                        ),
                    ));
                }
                self.static_transition_plan.verify_closure_argument_entry_frame_membership(
                    named,
                    coordinate,
                    declared_slot,
                )
            }
            (_, ContinuationEmissionOwner::ClosureArgument(specialization))
            | (ContinuationFrameIdentity::ClosureArgument(specialization), _) => Err(self.static_transition_plan.closure_argument_unowned_family_refusal(specialization, crate::cranelift_backend::planning::ClosureArgumentOwnerFamily::ContinuationLowering)),
            (
                ContinuationFrameIdentity::Predeclared(named),
                ContinuationEmissionOwner::Predeclared(held),
            ) => {
                if named != held {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ContinuationSpecialization",
                        format!(
                            "an entry-frame claim names predeclared frame {named:?}, which is \
                             not the frame being defined ({held:?}); its declared slot indexes \
                             an operand run this consumer does not hold"
                        ),
                    ));
                }
                // ⛔ **Membership, at the exact predeclared descriptor.** A
                // ProducerLocal member cannot be invented here: the entry source
                // enumeration produces exactly the entry ABI run, so a mid-body
                // value is simply absent and this refuses.
                verify_predeclared_entry_frame_membership(
                    &self.static_transition_plan,
                    named,
                    coordinate,
                    declared_slot,
                )
            }
            (
                ContinuationFrameIdentity::GeneratedContext {
                    context: claimed_context,
                    specialization,
                    worker_body_origin,
                },
                ContinuationEmissionOwner::Specialization(held),
            ) => {
                if specialization != held {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ContinuationSpecialization",
                        format!(
                            "an entry-frame claim names the generated context of \
                             specialization {specialization:?}, which is not the specialization \
                             whose frame is being defined ({held:?})"
                        ),
                    ));
                }
                // ⭐⭐ **The three-sided revalidation the ruling asks for.** The
                // claim is finalized, so it carries both the resolved
                // `ContinuationContextId` and the key it was resolved from. This
                // re-resolves that key against the plan in hand and checks the
                // answer AGREES with the recorded id.
                //
                // ⛔ Not redundant with finalization. Finalization proves the key
                // resolved uniquely *in the plan it ran over*; this proves the
                // consumer is holding that same plan. The two could only disagree
                // if a claim were carried across plans -- which is precisely the
                // failure that must not be able to hide behind a plausible id.
                let context = self
                    .static_transition_plan
                    .continuation_context_for(specialization, worker_body_origin)?
                    .ok_or_else(|| {
                        unsupported(LoweringCause::PlannerInvariant,
                            "ContinuationSpecialization",
                            "an entry-frame claim names a generated context frame that the \
                             planner never interned, so no declared capture run exists to \
                             discharge it",
                        )
                    })?;
                // `D4b` — the BEHAVIOURAL non-vacuity counter and the identity
                // mutation, both on the live consumer path rather than in a
                // construction control.
                #[cfg(test)]
                let claimed_context = {
                    crate::cranelift_backend::lowering::record_d4b_generated_frame_consumption();
                    match crate::cranelift_backend::lowering::d4b_frame_mutation() {
                        crate::cranelift_backend::lowering::D4bFrameMutation::Exact => {
                            claimed_context
                        }
                        // ⛔ Perturbs the RECORDED id, which is exactly the input
                        // the agreement check reads. The key it resolves from is
                        // left intact, so what reds is the disagreement and not a
                        // failure to resolve.
                        crate::cranelift_backend::lowering::D4bFrameMutation::WrongClaimedContext => {
                            claimed_context.d4b_displaced()
                        }
                    }
                };
                for resumption in self.static_transition_plan.handler_resumptions() {
                    if resumption.emission_owner == defining_owner
                        && resumption.route.worker_body_origin == worker_body_origin
                        && (resumption.route.handler != defining_owner
                            || resumption.route.context != claimed_context
                            || resumption.route.context != context.id())
                    {
                        return Err(unsupported(LoweringCause::PlannerInvariant,
                            "StaticResponseDeferred",
                            "a resumption entry frame disagrees with its recorded owner or generated context route",
                        ));
                    }
                }
                if context.id() != claimed_context {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ContinuationSpecialization",
                        format!(
                            "an entry-frame claim carries generated context {claimed_context:?}, \
                             but its own (specialization, worker body) key resolves to {:?} in \
                             the plan being lowered; the recorded identity and the key it was \
                             resolved from disagree",
                            context.id()
                        ),
                    ));
                }
                if declared_slot < context.parameters() {
                    let members = self
                        .static_transition_plan
                        .continuation_context_parameter_members(context.id())?;
                    let mut found = None;
                    for (position, member) in members.iter().enumerate() {
                        if *member != coordinate {
                            continue;
                        }
                        if found.is_some() {
                            return Err(unsupported(LoweringCause::PlannerInvariant,
                                "ContinuationSpecialization",
                                "a generated context's parameter run declares two members for one continuation coordinate, so the declared slot is ambiguous",
                            ));
                        }
                        found = Some(position);
                    }
                    let position = found.ok_or_else(|| unsupported(LoweringCause::PlannerInvariant,
                        "ContinuationSpecialization",
                        format!("a generated context's parameter run declares no member for {coordinate:?}"),
                    ))?;
                    if u32::try_from(position).ok() != Some(declared_slot) {
                        return Err(unsupported(LoweringCause::PlannerInvariant,
                            "ContinuationSpecialization",
                            format!("an entry-frame claim declares parameter slot {declared_slot} for {coordinate:?}, but the generated context declares that member at slot {position}"),
                        ));
                    }
                    return Ok(());
                }
                let captures = context.captures()?;
                let mut found = None;
                for (position, capture) in captures.iter().enumerate() {
                    if capture.coordinate != coordinate {
                        continue;
                    }
                    if found.is_some() {
                        return Err(unsupported(LoweringCause::PlannerInvariant,
                            "ContinuationSpecialization",
                            "a generated context declares two members for one continuation \
                             coordinate, so the declared slot is ambiguous; \
                             RT-CONTSRC-PRODUCER-LOCAL D3b refuses rather than taking the first",
                        ));
                    }
                    found = Some(position);
                }
                let position = found.ok_or_else(|| {
                    unsupported(LoweringCause::PlannerInvariant,
                        "ContinuationSpecialization",
                        format!(
                            "a generated context declares no member for {coordinate:?}, so its \
                             frame cannot make that value available; this fails closed rather \
                             than falling back to a root position"
                        ),
                    )
                })?;
                let expected = u32::try_from(position)
                    .ok()
                    .and_then(|position| context.parameters().checked_add(position))
                    .ok_or_else(|| {
                        unsupported(LoweringCause::Capacity,
                            "ContinuationSpecialization",
                            "generated context capture slot exhausted",
                        )
                    })?;
                if expected != declared_slot {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ContinuationSpecialization",
                        format!(
                            "an entry-frame claim declares slot {declared_slot} for \
                             {coordinate:?}, but the generated context declares that member at \
                             slot {expected}; the two disagree, so at least one of them names a \
                             different value"
                        ),
                    ));
                }
                Ok(())
            }
            (ContinuationFrameIdentity::Predeclared(named), ContinuationEmissionOwner::Specialization(held)) => {
                Err(unsupported(LoweringCause::PlannerInvariant,
                    "ContinuationSpecialization",
                    format!(
                        "an entry-frame claim names predeclared frame {named:?} while the frame \
                         being defined is the generated context of {held:?}; a predeclared \
                         entry run is not reachable from a generated context and \
                         RT-CONTSRC-PRODUCER-LOCAL D3b refuses rather than indexing its own"
                    ),
                ))
            }
            (
                ContinuationFrameIdentity::GeneratedContext { specialization, .. },
                ContinuationEmissionOwner::Predeclared(held),
            ) => Err(unsupported(LoweringCause::PlannerInvariant,
                "ContinuationSpecialization",
                format!(
                    "an entry-frame claim names the generated context of {specialization:?} while the \
                     frame being defined is predeclared {held:?}; a generated context's capture \
                     run is not this function's entry run"
                ),
            )),
            // **`RT-LEXICAL-RECURSOR-CONSUMERS` `D2f` — both fusion pairs
            // refuse, and neither is waiting on the emitter to become an
            // acceptance.**
            //
            // `ContinuationFrameIdentity` has no fusion variant, so a claim
            // reaching here always names *someone else's* frame while the frame
            // being defined is a fused region. Indexing a predeclared entry run
            // or a generated context's capture run from inside that region is
            // the ruling's own stop condition: the fused region's activation is
            // local, and a frame claim that crossed into it would be exactly the
            // export the class forbids.
            //
            // When the emitter lands, the lawful successor is a frame identity
            // of its own validated against its own descriptor — not a
            // relaxation of either arm below.
            (
                ContinuationFrameIdentity::Predeclared(named),
                ContinuationEmissionOwner::Fusion(held),
            ) => Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticContinuationFusion",
                format!(
                    "an entry-frame claim names predeclared frame {named:?} while the frame \
                     being defined is static continuation fusion {held:?}; a fused region does \
                     not hold another unit's entry run and RT-LEXICAL-RECURSOR-CONSUMERS D2f \
                     refuses rather than indexing one"
                ),
            )),
            (
                ContinuationFrameIdentity::GeneratedContext { specialization, .. },
                ContinuationEmissionOwner::Fusion(held),
            ) => Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticContinuationFusion",
                format!(
                    "an entry-frame claim names the generated context of {specialization:?} \
                     while the frame being defined is static continuation fusion {held:?}; a \
                     generated context's capture run is not a fused region's frame and reading \
                     one from the other would carry activation state across the boundary"
                ),
            )),
        }
    }
    /// **`RT-CONTINUATION-EDGE-DISPOSITION` `D1`/`D2` — `DirectCall` settles
    /// HERE, at the funnel, and that placement is a measured correction.**
    ///
    /// `D1` settled inside `claim_and_call_continuation`, which is only the
    /// **retained-frame** seat. This function is shared: the **detached-result**
    /// seat calls it directly from `eliminate_detached_producer_continuation`.
    /// So a candidate consumed by a direct call at that second seat was left
    /// unsettled and carried no pending composed discharge — which meant the
    /// deferred bridge's two negative conditions both held and it would have
    /// been settled `InlineNoCall`. **A real direct call would have been
    /// recorded as an inline non-call.**
    ///
    /// `D1` never surfaced it because nothing required the population to be
    /// total. `D2` is that requirement, which is exactly why the Steward asked
    /// for this audit at this checkpoint rather than at `D3`.
    ///
    /// ⇒ **This is the third time on this campaign that an instrument or a
    /// settlement placed at one consumer was blind to another.** The rule that
    /// keeps being relearned: put it at the funnel every caller passes through,
    /// not at the caller you happened to be reading.
    ///
    /// Settling on `Ok` only, and covering every return including the
    /// mutation-driven early one, is what the wrapper buys over a per-return
    /// call.
    fn claim_and_call_resolved_continuation(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        identity: &ContinuationCallIdentity,
        // `D9` — the producer constructor's WHOLE lowered field run and the
        // ruled recursive position, not a pre-assembled ordinary run. ⛔ The
        // assembly moved here because `unit` is resolved here: both callers
        // previously built their own run from the nonrecursive fields alone,
        // and each carried a comment claiming the captures were appended by the
        // other side. One authority, one assembly, both callers.
        fields: &[LoweringOperand],
        recursive_position: usize,
        producer_env: &[LoweringEnvironmentBinding],
        eliminators: &[EliminatorFrame<'_>],
    ) -> Result<RoutedAnswer, CraneliftBackendError> {
        // **`RT-LEXICAL-R3-FUSION-EMITTER` `D3` — the fusion-local fork, and
        // it is HERE, at the funnel every direct consumption seat passes
        // through.**
        //
        // Not at either caller. This node has now paid three times for an
        // instrument or a settlement placed at one consumer while another
        // reached the same machinery by a different route -- the paragraph
        // below this one records the last time. A fork at the retained-frame
        // seat alone would leave the detached-result seat emitting a direct
        // call for an identity the planner composed.
        //
        // **Probed by WHOLE identity, and the probe is total.** An identity
        // with no composed edge takes the byte-identical direct path below;
        // nothing about its target, body, owner or origin is consulted, and
        // there is no domain scan. `F` is empty unless a fusion was installed,
        // so this is inert on every artifact that has none.
        // `RT-LEXICAL-R3-FUSION-EMITTER` `D3` — `R` MUST NEVER REACH THIS
        // FUNNEL, and reaching it is a refusal rather than a second fork.
        //
        // `evt_6bm54j10w1n88`: the Outer consumer-binding identity is realized
        // once by the fusion-owned body, emits no call, and lowers no second
        // selected body. So there is nothing for this seat to do with one --
        // composing it here would duplicate a realization that already
        // happened, and calling it would emit the call the mechanism removes.
        //
        // Fail-closed by design. Whatever still routes an `R` identity here is
        // the defect, and this names it at the seat rather than letting the
        // identity take whichever path it lands in.
        //
        // ---- **THE ROUTE THAT STILL REACHES IT IS LOCATED. It is NOT a
        // ---- projection, and that is the finding.**
        //
        // MEASURED on both armed roots, probes reverted:
        //
        // ```text
        // retained-frame seat  construct=39 cont=10 alt=0 pos=0 defining=unit 3   (Exact)
        // retained-frame seat  construct=35 cont=6  alt=0 pos=0 defining=unit 1   (ReHomed)
        // take_fused_region_at   ENTERED ZERO TIMES in either compile
        // ```
        //
        // The consumer's OWN standalone unit body lowers its producer occurrence
        // through the **producer-dispatcher** route, and
        // `take_fused_region_at` — the seat that would hand that region to the
        // fused function instead — is offered **only on the source-machine
        // `ComputationalMatchScrutinee` continuation.** The consumer never
        // takes that route here, so the takeover is never offered at all.
        //
        // ⇒ Meanwhile `redirect_fused_producer_invocations` DID install the
        // consumer's call to the fused function at the claim's seat. So without
        // a takeover the consumer's body would both call the fused function and
        // lower the same producer inline — the second selected-body lowering
        // `evt_6bm54j10w1n88` forbids. **This guard is what stops that**, which
        // is why the stop is a refusal and never a duplicated realization.
        //
        // ⚠ **This is a missing SEAT, not a population to narrow, so it is not
        // repaired here.** It is the fourth time on this node that an
        // instrument or settlement placed at one consumer was blind to another
        // reaching the same machinery by a different route — the same shape as
        // the `D1`/`D2` correction that moved `DirectCall` settlement to the
        // shared funnel. The precedent says the answer is a seat every route
        // passes through rather than a second copy on this one; **which point
        // that is, is a mechanism decision and is routed rather than chosen
        // here.**
        if self
            .static_transition_plan
            .fusion_outer_realizations()
            .contains_key(identity)
        {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticContinuationFusion",
                "a fusion-owned outer identity reached the shared continuation call funnel; it is                  realized once by the fusion-owned body and has no call edge, so whichever                  projection routed it here is naming a call that does not exist",
            ));
        }
        if self
            .static_transition_plan
            .fusion_composed_edge(identity)
            .is_some()
        {
            // Returns BEFORE the `DirectCall` settlement below. A fusion-local
            // identity is not a `DirectCall`, is not a `ComposedCall`, and is
            // not in the candidate ledger's domain at all -- `O` is what that
            // ledger opens over. Settling one here would put an `F` member into
            // a population the closeout requires to equal `O`.
            return self.compose_continuation_locally(
                builder,
                identity,
                fields,
                recursive_position,
                producer_env,
                eliminators,
            );
        }
        let required_consumer = self
            .static_transition_plan
            .required_consumer_projection_for(identity);
        #[cfg(test)]
        let required_consumer = if required_consumer.is_some()
            && SUPPRESS_REQUIRED_CONSUMER_ROUTE.with(std::cell::Cell::get)
        {
            REQUIRED_CONSUMER_ROUTE_SUPPRESSIONS
                .with(|applications| applications.set(applications.get() + 1));
            None
        } else {
            required_consumer
        };
        // CP2: a statically selected response caller keeps this exact funnel and
        // operand assembly but targets its response-owner declaration instead of
        // taking the required-consumer inline path. The opaque identity is the
        // selector; no operation tag, closure, environment or runtime route is
        // consulted here. Non-response identities retain the byte-for-behaviour
        // required-consumer path below.
        //
        // R1b -- THE SECOND ROUTE-AWAY FROM THIS FUNNEL, stated here rather than
        // left implicit in an accessor. A call identity can carry a DETACHED
        // return-context proof instead of a direct-outer projection.
        // `required_consumer_projection_for` returns `Option<DirectOuterProjection>`,
        // so a detached identity arrives here as `None` and takes the ordinary
        // call path below -- it is NOT an absent projection and NOT an error.
        // Its consumer is `detached_return_context_for`, a different accessor on
        // a different route. The type is what excludes it: there is no value of
        // `DirectOuterProjection` a detached proof could become, so this funnel
        // cannot be handed one, and no runtime check here is load-bearing for
        // that. If this ever returns the enum again, the exclusion is gone and
        // the three direct-outer accessors stop being total.
        if let Some(required) = required_consumer.filter(|_| {
            !self
                .static_transition_plan
                .is_static_response_selected_caller(identity)
        }) {
            let answer = self.realize_required_consumer_locally(
                builder,
                identity,
                required,
                fields,
                recursive_position,
                producer_env,
                eliminators,
            )?;
            self.settle_continuation_candidate(
                identity,
                super::units::CandidateDisposition::InlineNoCall,
            )?;
            return Ok(answer);
        }
        let answer = self.claim_and_call_resolved_continuation_inner(
            builder,
            identity,
            fields,
            recursive_position,
            producer_env,
        )?;
        // `D3` — the funnel was REACHED and RETURNED. A distinct event from a
        // settlement attempt, because mutation 4's row must say "the call was
        // preserved AND nothing was settled", and one event standing for both
        // facts makes that sentence unstateable.
        #[cfg(test)]
        super::units::d3_record(super::units::D3Event::DirectFunnelReturned {
            identity: identity.clone(),
        });
        // Recorded immediately before each ledger call, so a REFUSED second
        // settlement still leaves its attempt in the trace.
        #[cfg(test)]
        let mark = |identity: &ContinuationCallIdentity| {
            super::units::d3_record(super::units::D3Event::Settle {
                identity: identity.clone(),
                disposition: super::units::CandidateDisposition::DirectCall,
                seat: super::units::D3Seat::DirectFunnel,
            });
        };
        match super::units::d3_mutation() {
            // `D3` mutation 4 -- withhold the settlement, leaving a real
            // direct call unsettled. The call itself is unchanged.
            super::units::D3Mutation::OmitFinalDisposition => {}
            // `D3` mutation 5 -- settle the same candidate twice.
            super::units::D3Mutation::DoubleDisposition => {
                #[cfg(test)]
                mark(identity);
                self.settle_continuation_candidate(
                    identity,
                    super::units::CandidateDisposition::DirectCall,
                )?;
                #[cfg(test)]
                mark(identity);
                self.settle_continuation_candidate(
                    identity,
                    super::units::CandidateDisposition::DirectCall,
                )?;
            }
            _ => {
                #[cfg(test)]
                mark(identity);
                self.settle_continuation_candidate(
                    identity,
                    super::units::CandidateDisposition::DirectCall,
                )?;
            }
        }
        Ok(answer)
    }

    /// **`RT-LEXICAL-R3-FUSION-EMITTER` `D3` — the target specialization's own
    /// operands, assembled at the call edge, for BOTH realizations.**
    ///
    /// Architect `evt_6kn9ckdnbf0ph` step 1: *"assemble that target
    /// specialization's ordinary envelope and ordered continuation inputs
    /// through its existing planner projections."* **That is not a step the
    /// local composition adds — it is the step the direct call already
    /// performed**, and this factoring is what makes "the same operands" a fact
    /// rather than a claim. The two realizations differ in what they DO with
    /// these runs, and in nothing about how the runs are built.
    ///
    /// **The two runs are returned separately and are not concatenated
    /// here.** A direct call wants them end to end as one operand run; a local
    /// composition consumes them at different seats, because they are the
    /// target body's `Parameter` and `Capture` runs and the body reads each from
    /// its own place. Concatenating here would force the composition to split on
    /// a length, which is a boundary neither seat owns.
    ///
    /// Every guard below is the direct path's own, moved unchanged: the
    /// selected closure's identity/arity/capture agreement, the envelope's
    /// order and provenance, the assembled cardinality against the DECLARED
    /// parameter count, the injectivity of resolved immediate slots, and both
    /// observatories. A fusion-local identity is therefore held to the exact
    /// same operand contract as an ordinary one; nothing is skipped for it.
    /// The operand a continuation envelope's static argument run word names
    /// (Architect evt_4arqpm925jchd, 5). The literal capture at `slot` of the
    /// closure at `closure_origin` must be a `Var` the producer environment
    /// binds to a static worker; the operand is word `word` of that binding's
    /// run, and `argument` must be the slot's ordinal among the literal's
    /// static captures. Every miss is a named planner invariant.
    fn envelope_static_run_word(
        &self,
        closure_origin: StaticOriginId,
        argument: u32,
        word: u32,
        slot: u32,
        producer_env: &[LoweringEnvironmentBinding],
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        let refuse = |why: &str| unsupported(LoweringCause::PlannerInvariant,
            "ContinuationSpecialization",
            format!("a continuation envelope's static argument run word {why}"),
        );
        let closure = self.retained_body_occurrence(closure_origin)?;
        let RuntimeExpr::LexicalClosure { captures, .. } = closure.expr else {
            return Err(refuse("names a closure occurrence that is not a lexical closure"));
        };
        let static_binding = |position: usize| -> Result<Option<&StaticWorkerBinding>, CraneliftBackendError> {
            let capture = self.child_occurrence(closure_origin, 1 + position, &captures[position])?;
            Ok(match capture.expr {
                RuntimeExpr::Var(index) => match producer_env.get(*index as usize) {
                    Some(LoweringEnvironmentBinding::StaticWorker(binding)) => Some(binding),
                    _ => None,
                },
                _ => None,
            })
        };
        let slot = slot as usize;
        if slot >= captures.len() {
            return Err(refuse("names a capture slot outside its closure"));
        }
        let Some(binding) = static_binding(slot)? else {
            return Err(refuse("names a capture slot that is not a static worker binding in the producer environment"));
        };
        let mut ordinal = 0u32;
        for position in 0..slot {
            if static_binding(position)?.is_some() {
                ordinal += 1;
            }
        }
        if ordinal != argument {
            return Err(refuse("names a static argument ordinal that disagrees with its slot"));
        }
        binding
            .captures
            .get(word as usize)
            .cloned()
            .ok_or_else(|| refuse("names a word outside its static worker binding's run"))
    }

    fn assemble_continuation_call_operands(
        &mut self,
        identity: &ContinuationCallIdentity,
        fields: &[LoweringOperand],
        recursive_position: usize,
        producer_env: &[LoweringEnvironmentBinding],
        defining: DefiningUnit,
        defining_owner: ContinuationEmissionOwner,
        operand_environment: ContinuationOperandEnvironment,
    ) -> Result<ContinuationCallOperands, CraneliftBackendError> {
        // Capture slots come from the EXACT producer environment, addressed by
        // the projected `source_owner` + `source_abi_position`. ⛔
        // `ordinary_abi_position` is not a source position and is never used
        // as one -- it indexes the producer's own ABI, which this call is not
        // reading.
        let unit = self
            .static_transition_plan
            .continuation_units()?
            .into_iter()
            .find(|unit| unit.id() == identity.target())
            .ok_or_else(|| {
                unsupported(LoweringCause::PlannerInvariant,
                    "ContinuationSpecialization",
                    "the claimed target has no projected continuation unit",
                )
            })?;
        // ⭐⭐ **`RT-CONTSRC-PRODUCER-LOCAL` `D9` — THE ORDINARY RUN IS THE
        // PLANNER'S ENVELOPE, not the nonrecursive fields alone.**
        //
        // ⛔ **What this replaced, and why it was a defect rather than a
        // shortfall.** The previous assembly filtered the ruled recursive field
        // out of `args` and stopped, under a comment claiming *"captures are
        // appended by the shared machinery from the planner's own ordered
        // projection"*. **No such append exists**: the shared machinery adds the
        // continuation inputs and nothing else. So a continuation whose selected
        // worker has captures was called with the nonrecursive prefix only, and
        // the callee's declared `Parameter` run went unfilled. Measured by the
        // Architect on the `AC-1` row (`evt_1y7h08xd7ermp`): a callee declaring
        // 6 `Parameter` + 2 `Capture` received 1 ordinary + 2 continuation
        // inputs.
        //
        // ⭐ The values were never missing. The selected recursive field IS the
        // closure, and its ordered capture vector is already in hand here at the
        // exact source-bearing seat -- this node's landed phase-bearing
        // closure-capture representation put it there. The envelope says which
        // of them go where.
        //
        // ⛔ The envelope is the planner's ORDERED sequence and is consumed in
        // its own order. Each role is resolved from the authority that owns it:
        // a nonrecursive field from its **exact lowered source position**, a
        // worker capture from the **selected closure's own ordered capture
        // vector at that exact ordinal**. ⛔ A capture ordinal is NOT a generic
        // environment index and is never used as one -- that is the cross-plane
        // aliasing this node removed, and reintroducing it here would alias the
        // closure's capture run onto the producer's environment.
        let envelope = unit.ordinary_envelope()?;
        // `D9b` — the envelope perturbations, under test only. ⛔ Each moves ONE
        // fact of the planner's own sequence and leaves the assembler, the field
        // run and the selected closure untouched, so a refusal is attributable
        // to the moved role rather than to a rewritten assembly. Applied to the
        // sequence the assembler is about to read, which is the producer input
        // the role relation is about.
        #[cfg(test)]
        let envelope = crate::cranelift_backend::lowering::d9_perturb_envelope(envelope);
        // `D9b` — the assembled run, recorded per role position AFTER assembly.
        // ⛔ Recorded as a keyed sequence, never a multiset: a bag of five
        // capture values proves only that the right values exist somewhere, and
        // is satisfied by any permutation of them.
        #[cfg(test)]
        let recorded_envelope = envelope.clone();
        // The selected recursive field, by the ruled position. Its identity is
        // checked against the planner's own worker facts before a single
        // capture is read from it, so a capture taken below is known to have
        // come from the closure the plan selected.
        let selected = fields.get(recursive_position).ok_or_else(|| {
            unsupported(LoweringCause::PlannerInvariant,
                "ContinuationSpecialization",
                "the ruled recursive position names no field of the planned producer constructor",
            )
        })?;
        let (selected_captures, selected_body, selected_arity, selected_environment, selected_worker) = match selected {
            LoweringOperand::Specialized(Lowered::Closure {
                captures,
                words: _,
                params,
                body,
                boundary_environment,
                worker,
            }) => (captures, *body, params.len(), *boundary_environment, *worker),
            LoweringOperand::Specialized(_) | LoweringOperand::Carried(_) => {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "ContinuationSpecialization",
                    format!(
                        "the ruled recursive field at position {recursive_position} is not a retained \
                         closure, so this continuation's selected worker has no capture run to \
                         assemble from"
                    ),
                ));
            }
            LoweringOperand::Residual(_) => {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "ContinuationSpecialization",
                    format!(
                        "the ruled recursive field at position {recursive_position} is not a retained \
                         closure, so this continuation's selected worker has no capture run to \
                         assemble from"
                    ),
                ));
            }
        };
        if selected_body != unit.worker_body_origin() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ContinuationSpecialization",
                format!(
                    "the ruled recursive field is a closure over body {selected_body:?}, but this \
                     continuation's selected worker names body {:?}",
                    unit.worker_body_origin()
                ),
            ));
        }
        // A closure naming a capturing worker carries that worker's ABI, so it
        // fills only a continuation whose key describes the same worker.
        if selected_worker != unit.worker_capturing_specialization() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ContinuationSpecialization",
                "the ruled recursive field's capturing closure worker disagrees with this \
                 continuation's selected worker",
            ));
        }
        if selected_arity != unit.worker_declared_arity() as usize {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ContinuationSpecialization",
                format!(
                    "the ruled recursive field is a closure of arity {selected_arity}, but this \
                     continuation's selected worker declares {}",
                    unit.worker_declared_arity()
                ),
            ));
        }
        if selected_captures.len() != unit.worker_capture_count() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ContinuationSpecialization",
                format!(
                    "the ruled recursive field closes over {} values, but this continuation's \
                     selected worker declares {} captures",
                    selected_captures.len(),
                    unit.worker_capture_count()
                ),
            ));
        }
        // A returned boundary carrier stores captures in its environment's
        // positional order. Tie the record to this worker before ordinal reads.
        let environment_origins = match selected_environment {
            Some(record) => {
                let environment = self
                    .static_transition_plan
                    .boundary_closure_environment_by_record(record)?;
                if environment.seat() != unit.worker_closure_origin()
                    || environment.body_origin() != selected_body
                    || environment.capture_words().len() != selected_captures.len()
                {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ContinuationSpecialization",
                        "the selected closure's boundary environment is not this continuation's worker closure run",
                    ));
                }
                // A run word has no source occurrence; the envelope's run-word
                // arm refuses before reading this position.
                Some(environment.capture_words().iter().map(|word| match word {
                    crate::cranelift_backend::planning::ClosureCaptureWord::Occurrence(origin) => Some(*origin),
                    crate::cranelift_backend::planning::ClosureCaptureWord::StaticArgumentRun { .. } => None,
                }).collect::<Vec<_>>())
            }
            None => None,
        };
        let mut ordinary = Vec::with_capacity(envelope.len());
        let mut worker_captures = Vec::with_capacity(unit.worker_capture_count());
        let mut checked_capture_suffix = Some(Vec::new());
        // ⛔ Capture roles are consumed in ascending contiguous ordinal order
        // from zero. The envelope is a SEQUENCE, so two roles carrying swapped
        // ordinals is a different run, and taking each ordinal as it comes
        // without this check would assemble that different run silently.
        let mut next_capture_ordinal = 0u32;
        let mut seen_capture = false;
        for (role_position, role) in envelope.iter().enumerate() {
            match role {
                ContinuationOrdinaryEnvelopeRole::NonrecursiveConstructorField {
                    source_position,
                } => {
                    if seen_capture {
                        return Err(unsupported(LoweringCause::PlannerInvariant,
                            "ContinuationSpecialization",
                            format!(
                                "the ordinary envelope holds a nonrecursive field at role \
                                 position {role_position} after a worker capture; the ruled \
                                 envelope is the nonrecursive prefix followed by the capture run, \
                                 and a call assembled from a permuted envelope fills the callee's \
                                 declared parameters with the wrong values"
                            ),
                        ));
                    }
                    let source = *source_position as usize;
                    if source == recursive_position {
                        return Err(unsupported(LoweringCause::PlannerInvariant,
                            "ContinuationSpecialization",
                            format!(
                                "the ordinary envelope names source position {source} as a \
                                 nonrecursive field, but that is the ruled recursive position; \
                                 the selected recursive field is a compiler-only member and never \
                                 an ordinary operand"
                            ),
                        ));
                    }
                    let field = fields.get(source).ok_or_else(|| {
                        unsupported(LoweringCause::PlannerInvariant,
                            "ContinuationSpecialization",
                            format!(
                                "the ordinary envelope names source position {source}, outside \
                                 the planned producer constructor's {}-field run",
                                fields.len()
                            ),
                        )
                    })?;
                    // ⛔ Cloned WHOLE, at its own phase. A carried field stays
                    // carried; re-wrapping it as specialized here would be the
                    // cross-plane aliasing this node removed.
                    ordinary.push(field.clone());
                }
                ContinuationOrdinaryEnvelopeRole::WorkerCapture {
                    ordinal,
                    closure_origin,
                    source,
                    ..
                } => {
                    seen_capture = true;
                    if *closure_origin != unit.worker_closure_origin() {
                        return Err(unsupported(LoweringCause::PlannerInvariant,
                            "ContinuationSpecialization",
                            format!(
                                "the ordinary envelope's capture at role position {role_position} \
                                 names closure occurrence {closure_origin:?}, but this \
                                 continuation's selected worker is closure {:?}; a capture read \
                                 from another closure's run is another closure's value",
                                unit.worker_closure_origin()
                            ),
                        ));
                    }
                    if *ordinal != next_capture_ordinal {
                        return Err(unsupported(LoweringCause::PlannerInvariant,
                            "ContinuationSpecialization",
                            format!(
                                "the ordinary envelope's capture at role position {role_position} \
                                 names ordinal {ordinal}, where the ruled run's next ordinal is \
                                 {next_capture_ordinal}; the capture run is contiguous from zero \
                                 in envelope order, and two roles with exchanged ordinals \
                                 assemble a different call"
                            ),
                        ));
                    }
                    let mut run_operand = None;
                    match source {
                        ContinuationWorkerCaptureSource::Lexical(origin) => {
                            if let Some(origins) = environment_origins.as_ref() {
                                if origins.get(*ordinal as usize) != Some(&Some(*origin)) {
                                    return Err(unsupported(LoweringCause::PlannerInvariant,
                                        "ContinuationSpecialization",
                                        format!(
                                            "the ordinary envelope's capture ordinal {ordinal} names \
                                             lexical origin {origin:?}, but the selected closure's \
                                             boundary environment holds {:?} at that position",
                                            origins.get(*ordinal as usize)
                                        ),
                                    ));
                                }
                            }
                            if let Some(suffix) = checked_capture_suffix.as_mut() {
                                suffix.push((*ordinal, *origin));
                            }
                        }
                        ContinuationWorkerCaptureSource::Seed => {
                            if environment_origins.is_some() {
                                return Err(unsupported(LoweringCause::PlannerInvariant,
                                    "ContinuationSpecialization",
                                    "a seed capture source names a closure reconstructed from a positional boundary environment",
                                ));
                            }
                            checked_capture_suffix = None;
                        }
                        // A closure-argument capturing worker's static argument
                        // run word (Architect evt_4arqpm925jchd, 5): word `word`
                        // of the static worker binding the literal capture at
                        // `slot` resolves to in the producer environment. It
                        // has no source occurrence, so like a seed word it
                        // leaves no checked capture suffix.
                        ContinuationWorkerCaptureSource::StaticArgumentRun { argument, word, slot } => {
                            run_operand = Some(self.envelope_static_run_word(
                                *closure_origin,
                                *argument,
                                *word,
                                *slot,
                                producer_env,
                            )?);
                            checked_capture_suffix = None;
                        }
                    }
                    let capture = match run_operand {
                        Some(operand) => operand,
                        None => selected_captures.get(*ordinal as usize).ok_or_else(|| {
                            unsupported(LoweringCause::PlannerInvariant,
                                "ContinuationSpecialization",
                                format!(
                                    "the ordinary envelope names capture ordinal {ordinal}, outside \
                                     the selected closure's {}-value capture run",
                                    selected_captures.len()
                                ),
                            )
                        })?.clone(),
                    };
                    // ⛔ The operand is taken WHOLE, at its own phase. A carried
                    // capture stays carried: this is the phase-bearing edge, and
                    // re-reading it as a specialized template here is what the
                    // representation exists to prevent.
                    ordinary.push(capture.clone());
                    worker_captures.push((*ordinal, capture));
                    next_capture_ordinal = next_capture_ordinal.wrapping_add(1);
                }
            }
        }
        if next_capture_ordinal as usize != selected_captures.len() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ContinuationSpecialization",
                format!(
                    "the ordinary envelope consumed {next_capture_ordinal} of the selected \
                     closure's {} captures; the whole capture run is the callee's declared \
                     parameter tail and a short run leaves declared parameters unfilled",
                    selected_captures.len()
                ),
            ));
        }
        if let Some(suffix) = checked_capture_suffix {
            self.static_transition_plan
                .validate_checked_ih_capture_suffix(
                    ContinuationEmissionOwner::Specialization(unit.id()),
                    unit.worker_closure_origin(),
                    &suffix,
                )?;
        }
        // The final cardinality, against the continuation's own declared
        // ordinary-parameter count. ⛔ Checked against the DECLARATION rather
        // than against the envelope's length: the two are separate planner
        // facts, and comparing the assembled run with the sequence it was
        // assembled from would be an identity.
        if ordinary.len() != unit.ordinary_parameters() as usize {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ContinuationSpecialization",
                format!(
                    "the assembled ordinary run holds {} operands but this continuation declares \
                     {} ordinary parameters",
                    ordinary.len(),
                    unit.ordinary_parameters()
                ),
            ));
        }
        // `D9b` — the assembled run, recorded per role position AFTER assembly
        // and AFTER the declared-header cardinality validation above.
        //
        // ⛔ **The order is the point, and it was wrong.** This recorder used to
        // stand immediately BEFORE that check, so a run the assembler was about
        // to REJECT still entered the positive relation. The row that reads this
        // log asserts a property of runs the compiler accepted; admitting a
        // rejected one would let a refusal contribute the very evidence that it
        // did not happen.
        //
        // ⛔ Recorded as a keyed sequence, never a multiset: a bag of capture
        // values proves only that the right values exist somewhere, and is
        // satisfied by any permutation of them. The assembler's INPUTS are
        // recorded beside it so the expectation can be derived without reading
        // the assembled run.
        #[cfg(test)]
        crate::cranelift_backend::lowering::record_d9_assembly(
            crate::cranelift_backend::lowering::D9Assembly {
                unit: unit.id(),
                roles: recorded_envelope
                    .iter()
                    .map(crate::cranelift_backend::lowering::d9_role_key)
                    .collect(),
                operands: ordinary
                    .iter()
                    .map(crate::cranelift_backend::lowering::d9_operand_identity)
                    .collect(),
                fields: fields
                    .iter()
                    .map(crate::cranelift_backend::lowering::d9_operand_identity)
                    .collect(),
                captures: selected_captures
                    .iter()
                    .map(crate::cranelift_backend::lowering::d9_operand_identity)
                    .collect(),
            },
        );
        // `RT-LEXICAL-R3-FUSION-EMITTER` `D3` — the two runs stay SEPARATE.
        //
        // They used to be one vector, because the one consumer that existed
        // concatenated them into a call's operand run. The local composition
        // consumes them at different seats -- the ordinary envelope is the
        // target body's `Parameter` run and the continuation inputs are its
        // `Capture` run -- so a concatenation here would have to be undone by
        // splitting on a length, which is a boundary neither seat owns. The
        // direct path concatenates at its own call site instead, in the same
        // order, and that order is asserted there.
        let mut continuation_inputs = Vec::new();
        #[cfg(test)]
        d5a_trace(format!(
            "  CAPTURES defining={defining:?} consumer={:?} producer={:?} env_len={} inputs={:?}",
            unit.consumer_owner(),
            unit.producer_owner(),
            producer_env.len(),
            unit.continuation_inputs()?
                .iter()
                .map(|input| input.coordinate)
                .collect::<Vec<_>>()
        ));
        // `RT-CONTSRC-PRODUCER-LOCAL` `D4a` — the observatory's seam half.
        //
        // ⛔ **It observes and returns nothing.** It stands ahead of the
        // coordinate refusal below precisely because that refusal is still in
        // force: `D4a` measures the operands a `D3b` consumer WOULD index, and
        // measuring them is not consuming them. Test-only; the refusal below is
        // untouched and still fires on every one of these inputs.
        #[cfg(test)]
        for input in unit
            .continuation_inputs()?
            .into_iter()
            .filter(|_| crate::cranelift_backend::lowering::d4a_armed())
        {
            use crate::cranelift_backend::lowering::{
                d4a_describe_binding, d4a_record_seam, d4a_slot_selection,
                ContinuationEnvironmentClaim, ContinuationSourceCoordinate, D4aSeamObservation,
                D4aSlotSelection,
            };
            let ContinuationSourceCoordinate::ProducerLocal { binding, locator } = input.coordinate
            else {
                continue;
            };
            // `D3b` re-cut — the observatory reads the DIRECT-EMISSION view,
            // which is the one this seat consumes. ⛔ Not "whichever view has a
            // current-lexical claim": taking the context-capture view here would
            // measure an operand run this seat does not hold.
            let Some(ContinuationEnvironmentClaim::CurrentLexical {
                nearest_alias_index,
                ..
            }) = input.availability.direct_emission
            else {
                continue;
            };
            let locator_index = locator.environment_index;
            // `D4a` mutation point. ⭐ The mutation perturbs WHICH INDEX the
            // instrument reads, which is exactly the choice a `D3b` consumer
            // will have to make. Production is not routed through it.
            let selected = match d4a_slot_selection() {
                D4aSlotSelection::Exact | D4aSlotSelection::SwapSlots => nearest_alias_index,
                D4aSlotSelection::UseLocatorIndex => locator_index,
            };
            let at = |index: u32| d4a_describe_binding(producer_env.get(index as usize));
            let (nearest_alias_operand, locator_operand) =
                if d4a_slot_selection() == D4aSlotSelection::SwapSlots {
                    (at(locator_index), at(selected))
                } else {
                    (at(selected), at(locator_index))
                };
            d4a_record_seam(D4aSeamObservation {
                binding_origin: binding.binding_origin,
                nearest_alias_index,
                locator_index,
                nearest_alias_operand,
                locator_operand,
            });
        }
        // `RT-CONTSRC-PRODUCER-LOCAL` `D3c` — the entry-ABI observatory's seat
        // half.
        //
        // ⛔ **It observes and returns nothing**, exactly like `D4a`'s half
        // above, and it is `#[cfg(test)]` throughout.
        //
        // ⚠ This comment previously added that "the resolution below is
        // untouched and still copies `source_abi_position` into the immediate
        // slot". That was true while `D3c` was a measurement-only checkpoint and
        // is now false: the resolution below consumes the planner-issued
        // nearest-exact-alias availability, and copying a root ABI position is
        // precisely the defect `D3c` measured and `D3b` removed. The observatory
        // itself is unchanged — what changed is what it observes.
        //
        // ⭐ It records the emitting environment and the entry ABI operand run
        // **as production holds them**, and does no reasoning: the control
        // re-derives where the entry value actually sits. The instrument must
        // not be the oracle it is used to test.
        #[cfg(test)]
        if crate::cranelift_backend::lowering::d3c_armed()
            && matches!(defining_owner, ContinuationEmissionOwner::Predeclared(_))
        {
            use crate::cranelift_backend::lowering::{
                d3c_position_selection, d3c_record_seat, d4a_describe_binding,
                ContinuationSourceCoordinate as D3cCoordinate, D3cPositionSelection,
                D3cSeatObservation,
            };
            let vector = unit.continuation_inputs()?;
            let entry_abi_inputs = vector
                .iter()
                .filter(|i| matches!(i.coordinate, D3cCoordinate::EntryAbi { .. }))
                .count();
            let producer_local_inputs = vector
                .iter()
                .filter(|i| matches!(i.coordinate, D3cCoordinate::ProducerLocal { .. }))
                .count();
            let emission_environment = producer_env
                .iter()
                .map(|binding| d4a_describe_binding(Some(binding)))
                .collect::<Vec<_>>();
            let abi_operands = self.function_local.defining_abi_operands.len();
            // The independent source-descriptor authority. Both facts come
            // from the slot walk's recorded KINDS, so the derived position
            // below is computed from the descriptor and never found by looking
            // for the operand in the environment.
            let source_parameter_run = self
                .function_local
                .defining_abi_slot_kinds
                .iter()
                .filter(|kind| **kind == AbiSlotKind::Parameter)
                .count();
            for input in &vector {
                let D3cCoordinate::EntryAbi {
                    source_abi_position,
                    ..
                } = input.coordinate
                else {
                    continue;
                };
                // The entry oracle: production's own record of the operand that
                // arrived at this ABI position, taken at unit entry from the
                // slot walk, with no environment index in play.
                let entry_operand = d4a_describe_binding(
                    self.function_local
                        .defining_abi_operands
                        .get(source_abi_position as usize)
                        .map(|operand| LoweringEnvironmentBinding::Value(operand.clone()))
                        .as_ref(),
                );
                // `D3c` mutation point. The selection perturbs WHICH POSITION
                // of the real emission environment the instrument reads: the
                // measured one, or the root ABI position that the RETIRED
                // `RootIsImmediate` substitution used. Production today reads
                // neither -- it resolves `CurrentLexical`'s
                // `nearest_alias_index`. The root position itself is still
                // lawful production provenance on the `EntryAbi` coordinate;
                // only indexing an environment with it is the retired shape.
                let observed_position = match d3c_position_selection() {
                    D3cPositionSelection::SourceAbiPosition => Some(source_abi_position),
                    D3cPositionSelection::MeasuredImmediate => emission_environment
                        .iter()
                        .position(|operand| *operand == entry_operand)
                        .and_then(|position| u32::try_from(position).ok()),
                };
                let observed_operand = match observed_position {
                    Some(position) => d4a_describe_binding(producer_env.get(position as usize)),
                    None => "none".to_string(),
                };
                d3c_record_seat(D3cSeatObservation {
                    entry_abi_inputs,
                    producer_local_inputs,
                    source_abi_position,
                    entry_operand,
                    abi_operands,
                    source_slot_kind: self
                        .function_local
                        .defining_abi_slot_kinds
                        .get(source_abi_position as usize)
                        .copied(),
                    source_parameter_run,
                    emission_environment: emission_environment.clone(),
                    observed_position,
                    observed_operand,
                });
            }
        }
        let mut resolved_slots: Vec<(
            ContinuationSourceCoordinate,
            CheckedIhTransportInputDestination,
        )> = Vec::new();
        let continuation_inputs_view = unit.continuation_inputs()?;
        if let ContinuationOperandEnvironment::CheckedIhTransport(transport) = &operand_environment
        {
            if transport.continuation_input_count() != continuation_inputs_view.len() {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "CheckedIhEnvironmentTransport",
                    "the transport's source-to-destination input morphism and the target continuation's declared input run have different arities",
                ));
            }
        }
        for input in continuation_inputs_view {
            // `RT-CONTSRC-PRODUCER-LOCAL` `D1` — present a producer-local
            // coordinate to this seam, so its refusal is measured rather than
            // merely written. ⛔ Applied BEFORE the domain match, because the
            // question is what the match does with a domain it cannot locate.
            #[cfg(test)]
            let input = {
                let mut input = input;
                if d5a_route_mutation() == D5aRouteMutation::PresentProducerLocalCoordinate {
                    record_d5a_route_application();
                    input.coordinate = ContinuationSourceCoordinate::producer_local_probe();
                }
                input
            };
            // `RT-CONTSRC-PRODUCER-LOCAL` `D1` `D3` consumer 3 of 3 — the
            // emission resolver. ⛔ Exhaustive over the coordinate domains with
            // no default and no fallthrough: this seam indexes an environment,
            // and a domain it has not been taught to locate must refuse rather
            // than index with whatever integer it can reach.
            // Retained for the `D5a` route mutation below, which rewrites an
            // availability using the ROOT position and must keep doing so.
            #[cfg(test)]
            let source_abi_position = match input.coordinate {
                ContinuationSourceCoordinate::EntryAbi {
                    source_abi_position,
                    ..
                } => source_abi_position,
                ContinuationSourceCoordinate::ProducerLocal { .. } => u32::MAX,
            };
            // `D5a` checkpoint 4 step 3 -- the capture projection's three
            // reaching mutations. ⛔ Each perturbs one COORDINATE the projection
            // supplies; the two guards below are untouched.
            #[cfg(test)]
            let input = {
                let mut input = input;
                match d5a_route_mutation() {
                    // ⭐ **The re-cut sharpens this row rather than porting it.**
                    // Under the retired law "read the root position as the
                    // immediate slot" was a type-level substitution; `D3c`
                    // measured it as the live defect, so it is now expressed as
                    // what it actually is — the claim's index replaced by
                    // `source_abi_position` with the claim's ENVIRONMENT left
                    // intact. That is the substitution `D3c` flipped, and it is
                    // now caught by the planner walk rather than by an equality.
                    D5aRouteMutation::ReadRootPositionAsImmediateSlot => {
                        record_d5a_route_application();
                        input.availability.direct_emission = input
                            .availability
                            .direct_emission
                            .map(|claim| d3b_replace_claim_index(claim, source_abi_position));
                    }
                    // ⛔ Scoped to the SPECIALIZATION arm, whose direct-emission
                    // claim is an entry-frame one. Applied to a predeclared
                    // emitter the current-lexical revalidation refuses first, and
                    // the row would name the bounds guard while measuring the
                    // membership one.
                    D5aRouteMutation::PerturbImmediateSlotOutOfRange => {
                        if matches!(defining_owner, ContinuationEmissionOwner::Specialization(_)) {
                            record_d5a_route_application();
                            let out_of_range =
                                u32::try_from(producer_env.len()).unwrap_or(u32::MAX);
                            input.availability.direct_emission = input
                                .availability
                                .direct_emission
                                .map(|claim| d3b_replace_claim_index(claim, out_of_range));
                        }
                    }
                    // ⛔ Scoped to the PREDECLARED arm, whose direct-emission
                    // claim is current-lexical. `+1` moves the nearest-alias index
                    // off the binder depth the planner walked, which the
                    // revalidation must catch.
                    D5aRouteMutation::PerturbPredeclaredImmediateSlot => {
                        if matches!(defining_owner, ContinuationEmissionOwner::Predeclared(_)) {
                            if let Some(claim) = input.availability.direct_emission {
                                record_d5a_route_application();
                                let moved = d3b_claim_index(claim).wrapping_add(1);
                                input.availability.direct_emission =
                                    Some(d3b_replace_claim_index(claim, moved));
                            }
                        }
                    }
                    _ => {}
                }
                input
            };
            // `RT-CONTSRC-PRODUCER-LOCAL` `D2b` — the emission seam matches the
            // AVAILABILITY domain, exactly as it already matches the coordinate
            // domain above. ⛔ No wildcard: `D2b` projects the two producer-local
            // availabilities and `D3` teaches this seam to consume them. Until
            // then a lexical index must not be handed to `producer_env`, which
            // is an ABI operand run — the two are different environments, and
            // indexing one with the other's index names a different value.
            //
            // ⭐ Unreachable today by construction, since the coordinate match
            // above has already refused every producer-local coordinate and the
            // projection only builds these arms for that domain. It is written
            // anyway because "unreachable" is a claim about the current
            // projection, and this seam must not be the place that discovers it
            // was wrong.
            // `RT-CONTSRC-PRODUCER-LOCAL` `D3b` — the seam resolves the
            // (coordinate, availability) PAIR, not each half in turn, and it
            // does so AFTER the `D5a` route mutations so that what they perturb
            // is what this reads.
            //
            // ⛔ **Pairing is the unit because the domains are not independent.**
            // The projection builds `EntryAbi` availability only for an entry
            // coordinate and the two producer-local availabilities only for a
            // producer-local one, so a crossed pair is not a case to handle but
            // a statement that the projection and this seam disagree about what
            // the value IS. Matching the halves separately lets a crossed pair
            // through whenever both halves are individually well-formed, which
            // is exactly the shape that reads as safe.
            let destination = match &operand_environment {
                ContinuationOperandEnvironment::DirectEmission => self.resolve_direct_emission_claim(
                    &input.requested_source_slot(),
                    input.availability,
                    defining_owner,
                    ContinuationDirectEmissionSeat {
                        producer_result_origin: unit.producer_result_origin(),
                        emission_origin: unit.producer_construct_origin(),
                    },
                )
                .inspect(|_destination| {
                    #[cfg(feature = "px8-ds-test-support")]
                    if let Some(claim) = input.availability.direct_emission {
                        self.record_direct_emission_census("assembly", claim, *_destination);
                    }
                })?,
                ContinuationOperandEnvironment::CheckedIhTransport(transport) => self
                    .static_transition_plan.continuation_input_index(
                        transport, input.ordinal, input.coordinate,
                        CheckedIhTransportConsumerSeat::Assembly(unit.producer_construct_origin()),
                    )
                    .ok_or_else(|| {
                        unsupported(LoweringCause::PlannerInvariant,
                            "CheckedIhEnvironmentTransport",
                            format!(
                                "the transport morphism has no destination environment coordinate for source input ordinal {} at {:?}",
                                input.ordinal, input.coordinate,
                            ),
                        )
                    })?,
            };
            // `D3b` (re-cut) — INJECTIVITY, over the whole emission.
            //
            // ⭐ **The re-cut widens this law, and that is a consequence of the
            // correction rather than an extra.** Under the retired representation
            // the law had to be scoped to the producer-local domain, because an
            // entry-ABI `immediate_slot` was a position in the ABI frame while a
            // producer-local index was a position in the lexical frame, and
            // comparing the two integers was itself the cross-frame conflation.
            //
            // ⛔ Now every claim at one direct-emission seat names a position in
            // **the same environment** — this seat's own. So two inputs
            // resolving to one slot is unambiguously two values claiming one
            // place, and at least one of them would be emitted carrying the
            // other's operand. It is the consumption-side dual of the planner's
            // refusal of a coordinate present at two positions of the seat.
            if let Some((seen, _)) = resolved_slots.iter().find(|(_, held)| *held == destination) {
                if *seen != input.coordinate {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ContinuationSpecialization",
                        format!(
                            "two distinct continuation inputs of one emission resolve to the \
                             same destination {destination:?}: {seen:?} and {:?}. One position \
                             cannot hold both values, so at least one would be emitted carrying \
                             the other's operand",
                            input.coordinate
                        ),
                    ));
                }
            }
            resolved_slots.push((input.coordinate, destination));
            if let ContinuationOperandEnvironment::CheckedIhTransport(transport) = &operand_environment {
                self.verify_checked_ih_transport_consumer_index(
                    transport, input.ordinal, input.coordinate,
                    CheckedIhTransportConsumerSeat::Assembly(unit.producer_construct_origin()),
                    destination,
                )?;
            }
            let operand = match (&operand_environment, destination) {
                (
                    ContinuationOperandEnvironment::DirectEmission,
                    CheckedIhTransportInputDestination::LexicalEnvironment(immediate_slot),
                ) => {
                    let binding = producer_env.get(immediate_slot as usize).ok_or_else(|| {
                        unsupported(LoweringCause::PlannerInvariant,
                            "ContinuationSpecialization",
                            format!(
                                "a continuation input names immediate slot {} outside the emitting \
                                 context's environment of {} bindings; note this is the IMMEDIATE \
                                 slot, whose meaning is fixed by the availability domain {:?} and \
                                 not by any root position beside it",
                                immediate_slot,
                                producer_env.len(),
                                input.availability,
                            ),
                        )
                    })?;
                    binding.value_at({
                        #[cfg(test)]
                        crate::cranelift_backend::lowering::record_d2k_owner_event(
                            crate::cranelift_backend::lowering::D2kOwnerEvent::ValueAtCaller { site: "core.rs continuation capture" },
                        );
                        "a continuation capture input"
                    })?.clone()
                }
                // Lawful only because the resolver already ran
                // `verify_entry_frame`: the named frame is the defining
                // owner's, and the slot is a declared member of its entry run.
                (
                    ContinuationOperandEnvironment::DirectEmission,
                    CheckedIhTransportInputDestination::EntryFrame(slot),
                ) => self
                    .function_local
                    .defining_abi_operands
                    .get(slot as usize)
                    .cloned()
                    .ok_or_else(|| {
                        unsupported(LoweringCause::PlannerInvariant,
                            "ContinuationSpecialization",
                            format!(
                                "a direct-emission entry-frame claim names slot {slot} outside the defining unit's {} ABI operands",
                                self.function_local.defining_abi_operands.len(),
                            ),
                        )
                    })?,
                (
                    ContinuationOperandEnvironment::CheckedIhTransport(_),
                    CheckedIhTransportInputDestination::LexicalEnvironment(index),
                ) => producer_env
                    .get(index as usize)
                    .ok_or_else(|| {
                        unsupported(LoweringCause::PlannerInvariant,
                            "CheckedIhEnvironmentTransport",
                            format!(
                                "the transport morphism names lexical environment index {index} outside the composed producer environment's {} bindings",
                                producer_env.len(),
                            ),
                        )
                    })?
                    .value_at("a checked-IH transport continuation input")?
                    .clone(),
                (
                    ContinuationOperandEnvironment::CheckedIhTransport(_),
                    CheckedIhTransportInputDestination::EntryFrame(slot),
                ) => self
                    .function_local
                    .defining_abi_operands
                    .get(slot as usize)
                    .cloned()
                    .ok_or_else(|| {
                        unsupported(LoweringCause::PlannerInvariant,
                            "CheckedIhEnvironmentTransport",
                            format!(
                                "the transport morphism names entry-frame slot {slot} outside the destination's {} ABI operands",
                                self.function_local.defining_abi_operands.len(),
                            ),
                        )
                    })?,
            };
            #[cfg(test)]
            if matches!(&operand_environment, ContinuationOperandEnvironment::DirectEmission) {
                if let (ContinuationSourceCoordinate::EntryAbi { source_owner, .. },
                    LoweringOperand::Carried(word)) = (input.coordinate, &operand) {
                    RT_SEED_DIRECT_WORDS.with(|cell| cell.borrow_mut().push(RtSeedDirectWord {
                        worker_body_origin: unit.worker_body_origin(),
                        source_owner,
                        ordinal: input.ordinal,
                        word: word.word,
                    }));
                }
            }
            continuation_inputs.push(operand);
        }
        Ok(ContinuationCallOperands {
            body: super::units::ContinuationSelectedCaseBody {
                id: unit.id(),
                continuation_origin: unit.continuation_origin(),
                producer_alternative: unit.producer_alternative(),
                recursive_position: unit.recursive_position(),
                worker_closure_origin: unit.worker_closure_origin(),
                worker_body_origin: unit.worker_body_origin(),
                worker_declared_arity: unit.worker_declared_arity(),
                worker_capture_count: unit.worker_capture_count(),
            },
            consumer_owner: unit.consumer_defining_unit(),
            envelope,
            ordinary,
            worker_captures,
            continuation_inputs,
        })
    }

    /// **`RT-LEXICAL-R3-FUSION-EMITTER` `D3` — the fusion-local realization:
    /// lower the target's exact selected case body HERE, at its call edge.**
    ///
    /// Architect `evt_6kn9ckdnbf0ph`, the four ruled steps, in order:
    ///
    /// 1. assemble the target specialization's ordinary envelope and ordered
    ///    continuation inputs through its existing planner projections;
    /// 2. lower that target's exact selected case body **locally**, under the
    ///    target's own checked authority;
    /// 3. return its phase-bearing [`LoweringOperand`] directly into the
    ///    caller's existing exact eliminator;
    /// 4. emit **no** target call, result slot, `emit_result`, `ground_value`
    ///    or ABI conversion for that identity.
    ///
    /// **What is replaced is the REALIZATION, not the source.** The
    /// producer's construct origin, its ownership and its body are all
    /// unchanged; what moves is where the exact continuation specialization is
    /// lowered — from a standalone `Function` reached across a result ABI, to
    /// its own call edge. Steps 1 and 2 are literally the direct path's own
    /// machinery, shared rather than reimplemented, which is why a fusion-local
    /// identity is held to exactly the same operand and body contract as an
    /// ordinary one.
    ///
    /// **No result slot and no `emit_result`.** The definition pass wrote the
    /// body's answer to its frame's `Result` offset because a callee has to;
    /// there is no frame and no callee here, and the operand is handed straight
    /// to the caller's eliminator. The inner local result may be the specialized
    /// constructor template containing the compiler-only worker — the outer
    /// eliminator destructures it, which is where `constructor_field_bindings`
    /// mints the exact transport instance. **The worker is an intermediate
    /// between two compiler-local steps and crosses no ABI**, which is the whole
    /// property the composition exists to obtain.
    ///
    /// **This does not touch the `FusionRegionClaimLedger`.** Consuming a
    /// composition does not spend the region claim; redirect and takeover remain
    /// the sole redirect and claim-consumption seats.
    fn compose_continuation_locally(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        identity: &ContinuationCallIdentity,
        fields: &[LoweringOperand],
        recursive_position: usize,
        producer_env: &[LoweringEnvironmentBinding],
        eliminators: &[EliminatorFrame<'_>],
    ) -> Result<RoutedAnswer, CraneliftBackendError> {
        let identity = identity.clone();
        let defining = self.defining_unit.ok_or_else(|| {
            unsupported(LoweringCause::PlannerInvariant,
                "StaticContinuationFusion",
                "a fusion-local composition was reached with no unit currently being defined",
            )
        })?;
        let defining_owner = self.defining_emission_owner.ok_or_else(|| {
            unsupported(LoweringCause::PlannerInvariant,
                "StaticContinuationFusion",
                "a fusion-local composition was reached with no emission owner bound for the \
                 context currently being defined",
            )
        })?;
        // ---- `D3` — THE ELIMINATOR-ROLE CLOSURE, before the affine consumption
        // ---- and before the selected body is lowered. `evt_43ng4f578mdvv`.
        //
        // The Inner edge is already selected above; this closes the frame it is
        // about to answer for. ⛔ All four facts, and none of them selects
        // anything: the edge's planner-authored consumer continuation, the
        // ACTUAL computational stack head, that head's exact origin, and the
        // target's own selected-body continuation origin.
        let Some(EliminatorFrame::Computational(head)) = eliminators.first() else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticContinuationFusion",
                "an Inner composition was reached with no computational frame at the head of the \
                 eliminator stack; the detached-result seat holds none, and this refuses rather \
                 than inferring which frame the composed answer would discharge",
            ));
        };
        let edge = self
            .static_transition_plan
            .fusion_composed_edge(&identity)
            .cloned()
            .ok_or_else(|| {
                unsupported(LoweringCause::PlannerInvariant,
                    "StaticContinuationFusion",
                    "an Inner composition seat was reached for an identity with no composed edge; \
                     the fork above selected it, so a disagreement here means two authorities \
                     over which edges are locally composed",
                )
            })?;
        let discharged = edge.consumer_continuation_origin();
        if head.static_origin != discharged {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticContinuationFusion",
                format!(
                    "an Inner composition would answer for continuation {discharged:?} while the \
                     eliminator stack's head is {:?}; answering for a frame that is not the head \
                     leaves the real head expecting a scrutinee it never receives",
                    head.static_origin
                ),
            ));
        }

        // The affine consumption, BEFORE any operand is assembled and before a
        // single instruction is emitted.
        //
        // The order is the mechanism. A composition that is going to be
        // refused -- unknown identity, foreign owner, disagreeing target, or a
        // replay -- must be refused with nothing emitted for it, exactly as the
        // direct path claims before it calls. Consuming afterwards would leave a
        // locally lowered body in the caller's block that the refusal cannot
        // retract.
        //
        // The target handed in is the CALL IDENTITY's own, not the edge's, so
        // the ledger's comparison is between two separate planner facts about
        // one call rather than a record against itself.
        let target = identity.target();
        let (_fusion, _layer) = self
            .fusion_compositions
            .as_mut()
            .ok_or_else(|| {
                unsupported(LoweringCause::PlannerInvariant,
                    "StaticContinuationFusion",
                    "a fusion-local composition was reached with no composition ledger open; the \
                     realization would then be affine-unaccounted, and an unconsumed plan member \
                     is the case that reads as success because nothing was emitted",
                )
            })?
            .consume(&identity, defining_owner, target)?;
        // The realized population, recorded AFTER the consumption succeeded.
        #[cfg(test)]
        crate::cranelift_backend::lowering::record_r3_local_composition(target, _layer);
        // Step 1 — the SAME assembly the direct call performs.
        let operands = self.assemble_continuation_call_operands(
            &identity,
            fields,
            recursive_position,
            producer_env,
            defining,
            defining_owner,
            ContinuationOperandEnvironment::DirectEmission,
        )?;
        // `D5a` — whether THIS function retargeted the target's worker body to a
        // generated execution context, read from this function's own two tables.
        //
        // Not re-asked of the planner. An issued context this function did
        // not resolve is not a context the induction hypothesis may name, and
        // the definition pass reads its own retarget outcome for exactly that
        // reason. The two tables are what the retarget itself writes: it
        // overwrites `worker_calls` and leaves `raw_worker_calls` at the raw
        // target, so a difference between them IS the retarget having happened
        // in this function.
        let worker_body = operands.body.worker_body_origin;
        let retargeted_worker_body = match (
            self.function_local.worker_calls.get(&worker_body),
            self.function_local.raw_worker_calls.get(&worker_body),
        ) {
            (Some(current), Some(raw)) if current.function != raw.function => Some(worker_body),
            _ => None,
        };
        // Step 2 — the target's OWN checked authority, for the body's extent.
        //
        // Bound and released around the lowering rather than for this whole
        // function: the caller's body resumes under its own authority the moment
        // the composed operand is in hand. The release runs on the error path
        // too, which is why the result is held rather than `?`-ed -- an early
        // exit here would leave the target's authority installed over the rest
        // of the caller's body, and the next reader in it would see facts
        // belonging to a specialization it is not lowering.
        //
        // CAPACITY step 7b (AC-B ruling): the source body owner of the worker
        // body being entered is computed and checked before the bind, so a
        // refusal leaves nothing installed.
        let target_owner = ContinuationEmissionOwner::Specialization(target);
        let body_raw_owner =
            self.static_transition_plan.source_body_owner(operands.body.worker_body_origin)?;
        self.static_transition_plan.check_body_raw_owner(
            body_raw_owner,
            target_owner,
            operands.consumer_owner,
            Some(operands.consumer_owner),
        )?;
        let ambient =
            AmbientBodyAuthority::bind(self, target_owner, operands.consumer_owner, body_raw_owner)?;
        let lowered = super::units::lower_continuation_selected_case_body(
            self,
            builder,
            &operands.body,
            &operands.envelope,
            &operands.ordinary,
            &operands.continuation_inputs,
            retargeted_worker_body,
        );
        ambient.release(self);
        let lowered = lowered?;
        // Step 3 — the phase-bearing operand, straight back to the caller's
        // existing exact eliminator.
        //
        // `checked`, and this is the ruled third caller of it. The doc on
        // `RoutedAnswer::checked` names two and forbids a third without a
        // ruling; `evt_6kn9ckdnbf0ph` is that ruling. The value returned IS the
        // result of the exact continuation specialization the identity names --
        // its own selected case body, lowered under its own authority, with the
        // affine consumption already recorded above. What changed is that the
        // result arrives without a call, not that a weaker producer now raises
        // the route.
        // ⛔ The ANSWER role, and this is its only issuer. The continuation
        // origin is the composed edge's planner-authored consumer continuation,
        // closed above against the actual stack head; nothing here derives it
        // from the operand's shape or from the target's origin.
        Ok(RoutedAnswer::composed_answer(lowered, discharged))
    }

    /// Realize one planner-validated required-consumer projection without
    /// exporting a compiler-only static worker through a function ABI.
    ///
    /// The projection is deliberately separate from static fusion. It neither
    /// consumes nor consults the fusion claim ledger. Its only authority is the
    /// independently rederived plan relation keyed by the exact call identity.
    /// Lowering receives the opaque validated pair, checks its source-level and
    /// consumer-level eliminators against the actual stack, and does not
    /// rederive either body coordinate.
    fn realize_required_consumer_locally(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        identity: &ContinuationCallIdentity,
        required: DirectOuterProjection,
        fields: &[LoweringOperand],
        recursive_position: usize,
        producer_env: &[LoweringEnvironmentBinding],
        eliminators: &[EliminatorFrame<'_>],
    ) -> Result<RoutedAnswer, CraneliftBackendError> {
        let identity = identity.clone();
        let defining = self.defining_unit.ok_or_else(|| {
            unsupported(LoweringCause::PlannerInvariant,
                "ContinuationSpecialization",
                "a required-consumer realization was reached with no unit currently being \
                 defined",
            )
        })?;
        let defining_owner = self.defining_emission_owner.ok_or_else(|| {
            unsupported(LoweringCause::PlannerInvariant,
                "ContinuationSpecialization",
                "a required-consumer realization was reached with no emission owner bound for \
                 the context currently being defined",
            )
        })?;
        let operands = self.assemble_continuation_call_operands(
            &identity,
            fields,
            recursive_position,
            producer_env,
            defining,
            defining_owner,
            ContinuationOperandEnvironment::DirectEmission,
        )?;
        let Some(EliminatorFrame::Computational(head)) = eliminators.first() else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ContinuationSpecialization",
                "a required-consumer realization has no computational frame at the head of its \
                 eliminator stack",
            ));
        };
        if head.static_origin != operands.body.continuation_origin {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ContinuationSpecialization",
                format!(
                    "a required-consumer realization would answer for continuation {:?}, but \
                     the eliminator stack's head is {:?}",
                    operands.body.continuation_origin, head.static_origin
                ),
            ));
        }
        let source = required.source();
        let suffix = &eliminators[1..];
        let Some(EliminatorFrame::Computational(source_frame)) = suffix.first() else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ContinuationSpecialization",
                "a required-consumer realization has no source-level computational consumer \
                 after the frame its target body discharges",
            ));
        };
        if source_frame.static_origin != source.eliminator_origin() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ContinuationSpecialization",
                format!(
                    "a required-consumer realization projects source eliminator {:?}, but the \
                     exact next computational frame is {:?}",
                    source.eliminator_origin(),
                    source_frame.static_origin
                ),
            ));
        }
        let required_index = usize::from(
            source.body_origin() != required.body_origin()
                || source.eliminator_origin() != required.eliminator_origin(),
        );
        let Some(EliminatorFrame::Computational(required_frame)) = suffix.get(required_index)
        else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ContinuationSpecialization",
                "a required-consumer realization has no computational frame at the projected \
                 consumer level",
            ));
        };
        if required_frame.static_origin != required.eliminator_origin() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ContinuationSpecialization",
                format!(
                    "a required-consumer realization projects required eliminator {:?}, but the \
                     exact consumer-level frame is {:?}",
                    required.eliminator_origin(),
                    required_frame.static_origin
                ),
            ));
        }

        let worker_body = operands.body.worker_body_origin;
        let retargeted_worker_body = match (
            self.function_local.worker_calls.get(&worker_body),
            self.function_local.raw_worker_calls.get(&worker_body),
        ) {
            (Some(current), Some(raw)) if current.function != raw.function => Some(worker_body),
            _ => None,
        };
        let target = identity.target();
        // CAPACITY step 7b (AC-B ruling): as at the other selected-case seams.
        let target_owner = ContinuationEmissionOwner::Specialization(target);
        let body_raw_owner =
            self.static_transition_plan.source_body_owner(operands.body.worker_body_origin)?;
        self.static_transition_plan.check_body_raw_owner(
            body_raw_owner,
            target_owner,
            operands.consumer_owner,
            Some(operands.consumer_owner),
        )?;
        let ambient =
            AmbientBodyAuthority::bind(self, target_owner, operands.consumer_owner, body_raw_owner)?;
        let lowered = super::units::lower_continuation_selected_case_body(
            self,
            builder,
            &operands.body,
            &operands.envelope,
            &operands.ordinary,
            &operands.continuation_inputs,
            retargeted_worker_body,
        );
        ambient.release(self);
        let lowered = lowered?;
        Ok(RoutedAnswer::composed_answer(
            lowered,
            operands.body.continuation_origin,
        ))
    }

    fn claim_and_call_resolved_continuation_inner(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        identity: &ContinuationCallIdentity,
        // `D9` — the producer constructor's WHOLE lowered field run and the
        // ruled recursive position, not a pre-assembled ordinary run. ⛔ The
        // assembly moved here because `unit` is resolved here: both callers
        // previously built their own run from the nonrecursive fields alone,
        // and each carried a comment claiming the captures were appended by the
        // other side. One authority, one assembly, both callers.
        fields: &[LoweringOperand],
        recursive_position: usize,
        producer_env: &[LoweringEnvironmentBinding],
    ) -> Result<RoutedAnswer, CraneliftBackendError> {
        let identity = identity.clone();
        let defining = self.defining_unit.ok_or_else(|| {
            unsupported(LoweringCause::PlannerInvariant,
                "ContinuationSpecialization",
                "a continuation claim was reached with no unit currently being defined",
            )
        })?;
        // `D5a` — the EMISSION owner of the context currently executing, which
        // is a different question from which predeclared unit's body this is.
        // ⛔ Not derived from `defining`: a generated specialization context
        // lowers a raw body and would otherwise be mistaken for that raw body's
        // predeclared owner, which is the whole conflation being removed.
        let defining_owner = self.defining_emission_owner.ok_or_else(|| {
            unsupported(LoweringCause::PlannerInvariant,
                "ContinuationSpecialization",
                "a continuation claim was reached with no emission owner bound for the context \
                 currently being defined",
            )
        })?;
        // The EXACT target, resolved first.
        let exact_target = self
            .function_local
            .continuation_calls
            .get(&identity)
            .cloned()
            .ok_or_else(|| {
                unsupported(LoweringCause::PlannerInvariant,
                    "ContinuationSpecialization",
                    format!(
                        "the claimed continuation target was not declared into this function \
                         (target {:?}, token emission owner {:?}, producer owner {:?}, \
                         producer construct {:?}, defining owner {:?})",
                        identity.target(),
                        identity.emission_owner(),
                        identity.producer_owner(),
                        identity.producer_construct_origin(),
                        defining_owner,
                    ),
                )
            })?;
        // `D4` control, on the real causal call seam: substitute ONLY the
        // emitted `FuncRef` with another callable already declared into this
        // same function, on the same unit-call ABI.
        //
        // ⭐ Header, slots, offsets, inputs, identity and owner are all
        // retained, so the call is still emitted and the ONLY thing that moves
        // is the callee identity -- which is what makes the finished-CLIF
        // oracle's rejection attributable to one cause.
        //
        // ⛔ No fall back to exact, and no widening: if this function declares
        // no other unit-call target the control rejects loudly rather than
        // silently becoming the identity.
        #[cfg(test)]
        let target = match CONTINUATION_EMISSION_MUTATION.with(std::cell::Cell::get) {
            ContinuationEmissionMutation::SubstituteEmittedFuncRef => {
                let substitute = self
                    .function_local
                    .worker_calls
                    .values()
                    .chain(self.function_local.unit_calls.values())
                    .chain(self.function_local.declaration_calls.values())
                    .map(|call| call.function)
                    .find(|function| *function != exact_target.function)
                    .ok_or_else(|| {
                        unsupported(LoweringCause::PlannerInvariant,
                            "ContinuationSpecialization",
                            "the D4 emitted-ref substitution found no other unit-call target \
                             declared into this function; that is a fact about this function's \
                             declarations, not a licence to import a FuncRef from another \
                             function",
                        )
                    })?;
                units::DeclaredUnitCall {
                    function: substitute,
                    ..exact_target
                }
            }
            // `RT-CONTSPEC-WITNESS` `D7` reachability sentinel: redirect to a
            // DISTINCT SAME-SHAPED target to show this seam is REACHED.
            //
            // ⛔ Not a behavioural oracle. The mutated arm is rejected by the
            // finished-CLIF equality gate and never executes; `AC-9`'s executed
            // witness is `SubstituteContinuationBodyDefinition`, at the
            // definition-binding seat this gate cannot see.
            //
            // ⛔ The predicate is `RT-WORKER-BIND`'s: equal declared arity and
            // equal capture count, read as the counts of this unit's own
            // declared `Parameter` and `Capture` slots. It is deliberately NOT
            // a comparison of ABI layout -- no width, alignment, offset,
            // carrier, ownership or header is consulted -- and NOT origin
            // inequality, which would make any other target qualify.
            ContinuationEmissionMutation::RedirectToDistinctSameShapedTarget => {
                // ⛔ Both sides are read from the SAME source -- each call's own
                // declared record -- so the comparison cannot be an artefact of
                // two different derivations disagreeing. The exact target is a
                // continuation specialization and is not an `emittable_units`
                // member, so a plan-side lookup answers `None` for it and the
                // control would refuse for its own reason rather than measure
                // anything. Measured, not reasoned: it did exactly that.
                let declared_shape = |call: &units::DeclaredUnitCall| {
                    (
                        call.slots
                            .iter()
                            .filter(|slot| slot.kind == AbiSlotKind::Parameter)
                            .count(),
                        call.slots
                            .iter()
                            .filter(|slot| slot.kind == AbiSlotKind::Capture)
                            .count(),
                    )
                };
                let exact_shape = declared_shape(&exact_target);
                let substitute = self
                    .function_local
                    .worker_calls
                    .values()
                    .chain(self.function_local.unit_calls.values())
                    .chain(self.function_local.declaration_calls.values())
                    .find(|call| {
                        call.function != exact_target.function
                            && declared_shape(call) == exact_shape
                    })
                    .map(|call| call.function)
                    .ok_or_else(|| {
                        unsupported(LoweringCause::PlannerInvariant,
                            "ContinuationSpecialization",
                            "the D7 same-shaped redirect found no DISTINCT target with the same \
                             declared arity and capture count declared into this function; per \
                             the frame that is a missing fixture precondition, not a discharge",
                        )
                    })?;
                units::DeclaredUnitCall {
                    function: substitute,
                    ..exact_target
                }
            }
            _ => exact_target,
        };
        #[cfg(not(test))]
        let target = exact_target;
        // Claim exactly once, with the defining unit supplied independently of
        // the token so the owner check is a real comparison.
        // `D4` controls, on the real claim: present the same exact token a
        // second time, or present an owner that is not the unit actually being
        // defined. Both perturb this call seam, not a pre-body ledger.
        #[cfg(test)]
        let mutation = CONTINUATION_EMISSION_MUTATION.with(std::cell::Cell::get);
        #[cfg(test)]
        let claimed_owner = if mutation == ContinuationEmissionMutation::ClaimUnderWrongOwner {
            // An actually wrong current owner: any planned owner that is not
            // the unit being defined.
            // ⛔ Drawn from the PLANNED UNIT population, not from the causal
            // calls' own owners, and with NO fall back to `defining`.
            //
            // ⭐ It used to read `continuation_calls().find(owner != defining)
            // .unwrap_or(defining)`. In this seam's real population there is
            // exactly one causal token and its owner IS the unit being defined,
            // so `find` returned `None` and the mutation silently became the
            // IDENTITY -- a committed control that could not fire, green since
            // `457b9fc6` for the same structural reason the same-shaped redirect
            // could not reach the call seam. Measured, not reasoned: the control
            // passed until this fallback was removed.
            self.static_transition_plan
                .emittable_units()?
                .iter()
                .map(|unit| ContinuationEmissionOwner::Predeclared(unit.function()))
                .find(|owner| *owner != defining_owner)
                .ok_or_else(|| {
                    unsupported(LoweringCause::PlannerInvariant,
                        "ContinuationSpecialization",
                        "the D4 wrong-owner control found no planned unit other than the one being \
                         defined; a control with no wrong owner to present must fail loudly rather \
                         than quietly claim under the right one",
                    )
                })?
        } else {
            defining_owner
        };
        #[cfg(not(test))]
        let claimed_owner = defining_owner;
        let ledger = self.continuation_claims.as_mut().ok_or_else(|| {
            unsupported(LoweringCause::PlannerInvariant,
                "ContinuationSpecialization",
                "a continuation claim was reached with no open claim ledger",
            )
        })?;
        ledger.claim_exact(&identity, claimed_owner)?;
        self.record_checked_call_token(builder, &identity)?;
        #[cfg(test)]
        d5a_trace(format!(
            "  CLAIM outcome=Claimed target={:?} owner={claimed_owner:?}",
            identity.target()
        ));
        #[cfg(test)]
        if mutation == ContinuationEmissionMutation::ClaimTokenTwice {
            self.continuation_claims
                .as_mut()
                .expect("claim ledger remains open")
                .claim_exact(&identity, claimed_owner)?;
            self.record_checked_call_token(builder, &identity)?;
        }

        // `D3` — the operands, through the ONE assembly both realizations share.
        let operands = self.assemble_continuation_call_operands(
            &identity,
            fields,
            recursive_position,
            producer_env,
            defining,
            defining_owner,
            ContinuationOperandEnvironment::DirectEmission,
        )?;
        // The direct call's operand run: the ordinary envelope followed by the
        // continuation inputs in ordinal order. The order is asserted by the
        // callee's own declared slot walk, which is what the assembly above
        // validated each half against separately.
        let mut inputs = operands.ordinary;
        inputs.extend(operands.continuation_inputs);

        #[cfg(test)]
        let duplicate_target = target.clone();
        let (returned, call) = self.call_declared_unit_target(
            builder,
            target,
            &inputs,
            None,
            #[cfg(test)]
            None,
        )?;
        // `4b` -- anchor the emitted instruction to the exact causal token.
        //
        // ⭐ The `Inst`, not the target: the callee is decoded back out of the
        // finished CLIF by `verify_emitted_continuation_calls`. Recording
        // `target` here would compare the emitter's own input with itself and
        // would agree with the `D4` redirect, which is precisely the vacuous
        // shape this gate exists to avoid.
        //
        // Every direct call instruction is recorded, including mutually
        // exclusive arms of one identity. The token lattice, not this map's
        // insertion order, rejects a same-path second receipt (R2).
        // `4b` closure control: emit the call and skip the record, so the
        // finished-CLIF sweep has an emission the records cannot account for.
        #[cfg(test)]
        let record = CONTINUATION_EMISSION_MUTATION.with(std::cell::Cell::get)
            != ContinuationEmissionMutation::SuppressEmissionRecord;
        #[cfg(not(test))]
        let record = true;
        if record {
            self.function_local
                .continuation_emissions
                .entry(identity.clone())
                .or_default()
                .insert(call);
        }
        self.record_checked_call_token_inst(
            builder.func,
            FrameEventKind::Receipt,
            &identity,
            call,
        )?;
        // Test-only population-side mutation: issue a second real call on this
        // path, record both Insts, and let only the R2 lattice rule reject.
        #[cfg(test)]
        if mutation == ContinuationEmissionMutation::DuplicateDirectCall {
            let (_, second) =
                self.call_declared_unit_target(builder, duplicate_target, &inputs, None, None)?;
            self.function_local
                .continuation_emissions
                .entry(identity.clone())
                .or_default()
                .insert(second);
            self.record_checked_call_token_inst(
                builder.func,
                FrameEventKind::Receipt,
                &identity,
                second,
            )?;
        }
        #[cfg(test)]
        d5a_trace("  CLAIM outcome=CallEmitted".to_string());
        // ⭐⭐ `D6a` upstream half — PRODUCER 2, and this is the only place it
        // fires. The authority is the opaque `ContinuationCallIdentity` this
        // function consumed: the owner/affine claim has succeeded above and the
        // emitted callee has been checked against `identity.target()`, so the
        // value being returned is the result of that exact call and nothing
        // else. ⛔ Nothing about the origin, the frame, the owner, the tag or
        // the ABI is consulted, and a static-worker or raw unit call cannot
        // reach this line at all.
        //
        // The trace records `identity.target()` — the authority's OWN exact
        // identity, read back out of the value this function consumed. ⛔ Not
        // `target`, which is the emitter's input and would agree with itself.
        #[cfg(test)]
        record_d6a_route_event(D6aRouteEvent::CallResultRaised {
            target: identity.target(),
        });
        #[cfg(test)]
        if d6a_route_mutation() == D6aRouteMutation::DropCallResultRoute {
            record_d6a_route_application();
            return Ok(RoutedAnswer::direct(returned));
        }
        Ok(RoutedAnswer::checked(returned))
    }

    /// **`RT-DECL-CLOSURE-PORT` `D5a` — the detached-result consumption seat.**
    ///
    /// Where fixed-point discovery detaches a producer as an ordinary unit
    /// result, the active computational frame is already gone by the time the
    /// result exists, so the four-field selector's operands do not exist here.
    /// ⛔ They are not reconstructed and not faked: authority comes from the
    /// planner's own result-edge projection for the unit being defined, taken
    /// **before** this function was defined.
    ///
    /// This seat sits after the exact retained result is lowered and **before**
    /// [`Lowering::transfer_unit_result_into_carrier`], allocation, publication
    /// or join — which is where the landed object fixture was measured to
    /// refuse (`UNIT-RESULT transfer origin=36` immediately precedes
    /// `BOUNDARY-REFUSAL`).
    ///
    /// ## What each outcome means, because "zero" is the one that reads wrong
    ///
    /// - **No residual edge** — this owner has no planner-issued call left to
    ///   discharge here, either because it never had one or because the
    ///   retained-frame seat already emitted it. The ordinary path is correct
    ///   and untouched. ⚠ This is *not* the contract's "zero member is a hard
    ///   stop": an owner that genuinely owes a call and emits none is caught by
    ///   the whole-pass laws -- `resolved = declared = planned`, and since
    ///   `D2` `discharged = claimed = call_obligations` over the derived subset --
    ///   which is the global affine closure of contract 5. A local stop here
    ///   would red every unit in the program that lawfully owns no call.
    /// - **More than one residual edge** — an unresolved multi-member
    ///   composition. ⛔ Rejected. One result value cannot discharge two causal
    ///   calls, and picking one would make lowering the authority for a fact the
    ///   planner owns.
    /// - **Exactly one** — the ruled case. The lowered result must *be* the
    ///   planned constructor at that edge's construct origin, checked against
    ///   the planner's own identity rather than against its name or shape.
    ///
    /// ## The five guards, and how each one is reached
    ///
    /// ⭐ These were carried as **explicitly unexercised** through checkpoints 1
    /// to 3: the only fixture reaching this seat refused further along, so a
    /// control written then would have compared a red against a red. Checkpoint
    /// 4 made the route positive, and each is now red by its own reaching
    /// mutation on the witness that compiles —
    /// `d5a_the_detached_result_seats_five_guards_are_each_reached_by_a_real_mutation`,
    /// with the [`D5aRouteMutation`] variant named beside it:
    ///
    /// | guard | reaching mutation |
    /// |---|---|
    /// | multi-member projection | `DuplicateResidualEdge` |
    /// | result is not a constructor | `CarryNonConstructorResult` |
    /// | identity disagreement | `StripLoweredConstructorIdentity` |
    /// | position outside the field run | `PerturbRecursivePosition` |
    /// | field run versus declared run | `PerturbOrdinaryParameterCount` |
    ///
    /// ⛔ Every one perturbs what this seat is **handed**, never the guard that
    /// inspects it.
    pub(super) fn eliminate_detached_producer_continuation(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        result_edges: &[ContinuationResultEdge],
        lowered: LoweringOperand,
        unit_env: &[LoweringEnvironmentBinding],
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        let mut residual = result_edges
            .iter()
            .filter(|edge| {
                // ⭐⭐ `RT-CONTSRC-PRODUCER-LOCAL` `D8k` — the residual is what
                // NEITHER verified form has discharged.
                //
                // A causal call answered by a composed source continuation is
                // not detached: the producer's constructor was eliminated in
                // place and the obligation was met by the raw-worker call the
                // source machine made. Before this, only a direct emission
                // could clear an edge, which is why the declaration-owned
                // composed witness refused here — the seat asked the unit to
                // RETURN a producer constructor the composed path exists to
                // consume.
                //
                // ⛔ **The claim, not only the verified relation, and that
                // ordering is forced.** This seat runs while the function is
                // still being built; `composed_discharges` is populated from
                // `pending_composed_discharges` only once the CLIF is finished,
                // which is strictly later. Reading the verified relation alone
                // here would always see it empty and clear nothing.
                //
                // ⇒ What makes this sound is that an unverified claim cannot
                // survive to an artifact: `verify_recorded_composed_discharges`
                // runs before this function is published and refuses the whole
                // compile if any claim fails. So no object exists in which a
                // claim that was never verified suppressed a residual. That is
                // a property of the ORDER of the two passes, and it is why
                // neither may be moved without re-deriving it.
                let claimed = self
                    .function_local
                    .pending_composed_discharges
                    .iter()
                    .any(|pending| pending.identity == edge.identity);
                !self
                    .function_local
                    .continuation_emissions
                    .contains_key(&edge.identity)
                    && !self
                        .function_local
                        .composed_discharges
                        .contains_key(&edge.identity)
                    && !claimed
                    // Like the composed claim above, this suppresses a residual
                    // before verification only because publication subsequently
                    // verifies the actual K transfer instruction, or refuses.
                    && !self.function_local.pending_k_transfer_discharges.iter()
                        .any(|record| record.identity == edge.identity)
                    && !self.function_local.statically_unselected_calls.contains(&edge.identity)
            })
            .collect::<Vec<_>>();
        // `D5a` checkpoint 4 step 3 — the multi-member reaching mutation.
        //
        // ⛔ The SAME edge presented twice, not a fabricated second one: what the
        // guard rejects is two undischarged causal calls landing on one result
        // value, and a synthesized edge would additionally differ in identity,
        // leaving the refusal attributable to either fact.
        #[cfg(test)]
        if d5a_route_mutation() == D5aRouteMutation::DuplicateResidualEdge {
            if let Some(first) = residual.first().copied() {
                residual.push(first);
            }
        }
        // `D5a` checkpoint 4 step 3 — the non-constructor reaching mutation.
        //
        // A carried boundary word is a real operand of the only other class this
        // seat can be handed, so the guard rejects the case it names rather than
        // a shape invented for the test.
        #[cfg(test)]
        let lowered = if d5a_route_mutation() == D5aRouteMutation::CarryNonConstructorResult
            && !residual.is_empty()
        {
            LoweringOperand::Carried(CarriedBoundaryWord {
                word: builder.ins().iconst(types::I64, 0),
            })
        } else {
            lowered
        };
        // `D5a` checkpoint 4 step 3 — the identity-disagreement reaching
        // mutation. The result stays a specialized constructor with the same
        // fields; only its synthesized identity is withdrawn, so what the guard
        // reads is exactly the planner-identity comparison and nothing else.
        #[cfg(test)]
        let lowered = if d5a_route_mutation() == D5aRouteMutation::StripLoweredConstructorIdentity
            && !residual.is_empty()
        {
            match lowered {
                LoweringOperand::Specialized(Lowered::Constructor {
                    constructor,
                    synthesized_identity: _,
                    occurrence,
                    args,
                }) => LoweringOperand::Specialized(Lowered::Constructor {
                    constructor,
                    synthesized_identity: None,
                    // `D7` — carried through UNCHANGED, because this mutation's
                    // whole claim is that it withdraws the identity and nothing
                    // else. Withdrawing the occurrence as well would make the
                    // guard's refusal attributable to either field, and the row
                    // would stop measuring the identity comparison it names.
                    occurrence,
                    args,
                }),
                other => other,
            }
        } else {
            lowered
        };
        #[cfg(any(test, feature = "px8-ds-test-support"))]
        if std::env::var_os("RT_TREE_DETACHED_CENSUS").is_some() {
            eprintln!(
                "RT_TREE_DETACHED_CENSUS residual={} owner={:?} function={:?}",
                residual.len(),
                self.defining_emission_owner,
                self.defining_function_id,
            );
        }
        // Repeated edges are not alternatives, even when the result belongs
        // to an issued set. Keep the original D5a refusal's exact site.
        if residual.len() > 1 && residual.iter().enumerate().any(|(index, edge)| {
            residual[index + 1..].iter().any(|other| other.identity == edge.identity)
        }) {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ContinuationSpecialization",
                format!("the detached-result seat projected {} undischarged causal calls onto one \
                    unit result; duplicate residual edges are never runtime alternatives", residual.len()),
            ));
        }
        let resolution = if residual.is_empty() {
            None
        } else {
            Some(self.static_transition_plan.resolve_producer_result_edges(&residual)?)
        };
        let edge = match resolution {
            None => return Ok(lowered),
            Some(ProducerResultResolution::Single) => residual[0],
            Some(ProducerResultResolution::Alternatives(set)) => {
                // Each member's answer reaches this seat as its producer's
                // own carried word. No writer labels it, so the seat passes
                // it through unchanged.
                #[cfg(feature = "px8-ds-test-support")]
                let before = builder.func.dfg.num_insts();
                #[cfg(feature = "px8-ds-test-support")]
                let input_word = match &lowered {
                    LoweringOperand::Carried(word) => Some(word.word),
                    _ => None,
                };
                let LoweringOperand::Carried(word) = lowered else {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ProducerAlternativeSet",
                        "an issued alternative result has no carried word at its detached seat",
                    ));
                };
                #[cfg(feature = "px8-ds-test-support")]
                if PRODUCER_ALTERNATIVE_ANSWERS.with(|slot| slot.borrow().is_some()) {
                    record_producer_alternative_answer(ProducerAlternativeAnswerObservation::Seat {
                        owner: format!("{:?}", set.emission_owner),
                        result: set.result.observation_ordinal(),
                        members: set.members.len(),
                        carried: true,
                        same_word: input_word == Some(word.word),
                        instructions_emitted: builder.func.dfg.num_insts() - before,
                    });
                }
                return Ok(LoweringOperand::Carried(word));
            }
        };
        #[cfg(test)]
        d5a_trace(format!(
            "  DETACHED-SEAT edge result={:?} construct={:?} pos={} target={:?}",
            edge.producer_result_origin,
            edge.producer_construct_origin,
            edge.recursive_position,
            edge.identity.target()
        ));
        if self
            .static_transition_plan
            .checked_ih_environment_transport_source(&edge.identity)
            .is_some()
            && matches!(&lowered, LoweringOperand::Carried(_))
        {
            // The source specialization's carried result is the transport
            // payload, including when the destination unit's owner is the
            // call's planner emitter. Membership, not owner equality, decides.
            return Ok(lowered);
        }
        // Contract 4, first clause: validate the specialized result's PLANNED
        // constructor identity and field run.
        //
        // ⛔ The check runs against the planner's identity for the projected
        // construct origin -- not against the constructor's name, its arity
        // alone, or the presence of a closure among its fields. Using the
        // emitted closure shape as the selector is exactly what contract 3
        // forbids; here the shape is not consulted at all, and a result that is
        // not the planned constructor rejects instead of being carried.
        let LoweringOperand::Specialized(Lowered::Constructor {
            synthesized_identity,
            args,
            ..
        }) = &lowered
        else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ContinuationSpecialization",
                format!("a projected causal call reached the detached-result seat with a unit result that \
                 is not a specialized constructor, so the planned producer constructor it must \
                 replace is not present; owner={:?}; function={:?}; edge={:?}/{:?}/{:?}; operand={}",
                    self.defining_emission_owner, self.defining_function_id,
                    edge.producer_construct_origin, edge.producer_result_origin, edge.identity.target(),
                    match &lowered { LoweringOperand::Carried(_) => "Carried", LoweringOperand::Residual(_) => "Residual", _ => "Specialized-nonconstructor" }),
            ));
        };
        let planned_identity = self
            .static_transition_plan
            .constructor_symbol_identity(edge.producer_construct_origin)?;
        if *synthesized_identity != Some(planned_identity) {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ContinuationSpecialization",
                "the unit result at a projected causal edge is not the planner's own constructor \
                 for that edge's producer Construct origin",
            ));
        }
        // `D5a` checkpoint 4 step 3 — the out-of-range reaching mutation. Taken
        // as the planned constructor's own arity, so the perturbation is "one
        // past the field run" by construction rather than a literal that a
        // wider constructor would quietly bring back into range.
        #[cfg(test)]
        let position = if d5a_route_mutation() == D5aRouteMutation::PerturbRecursivePosition {
            args.len()
        } else {
            edge.recursive_position as usize
        };
        #[cfg(not(test))]
        let position = edge.recursive_position as usize;
        if position >= args.len() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ContinuationSpecialization",
                "a projected causal edge names a ruled recursive position outside the planned \
                 constructor's field run",
            ));
        }
        let unit = self
            .static_transition_plan
            .continuation_units()?
            .into_iter()
            .find(|unit| unit.id() == edge.identity.target())
            .ok_or_else(|| {
                unsupported(LoweringCause::PlannerInvariant,
                    "ContinuationSpecialization",
                    "the projected target has no continuation unit",
                )
            })?;
        // `D5a` checkpoint 4 step 3 — the field-run reaching mutation.
        //
        // ⛔ Applied AFTER the position guard above, so the two are separable:
        // the position it reads is still the ruled one and still in range, and
        // the only thing that moves is the declared ordinary run this count is
        // compared against.
        #[cfg(test)]
        let ordinary_declared =
            if d5a_route_mutation() == D5aRouteMutation::PerturbOrdinaryParameterCount {
                unit.ordinary_parameters() as usize + 1
            } else {
                unit.ordinary_parameters() as usize
            };
        #[cfg(not(test))]
        let ordinary_declared = unit.ordinary_parameters() as usize;
        // The field run, against the PLANNER'S OWN stated relation:
        // `nonrecursive_field_count = ordinary_parameters - worker_capture_count`
        // (`ContinuationUnit::ordinary_envelope`). Every field but the ruled
        // recursive one becomes an ordinary operand, and the selected worker's
        // capture run is the rest of the declared parameter tail.
        //
        // ⛔ **This used to read `args.len() != ordinary_declared + 1`, and that
        // is the pre-`D9` premise surviving as a precondition.** It is the same
        // defect `D9` removed one level down — *"the ordinary run is the
        // nonrecursive fields alone"* — left behind at the guard ABOVE the
        // assembly when the assembly itself was corrected. It is exact whenever
        // the selected worker has zero captures, which is every witness this
        // crate had, so nothing measured it. On a worker with captures it
        // refuses a LAWFUL producer: a 2-field constructor whose continuation
        // declares 3 ordinary parameters (1 nonrecursive + 2 captures) is
        // exactly the ruled shape, and the old form rejected it as a
        // disagreement.
        let nonrecursive_declared = ordinary_declared
            .checked_sub(unit.worker_capture_count())
            .ok_or_else(|| {
                unsupported(LoweringCause::PlannerInvariant,
                    "ContinuationSpecialization",
                    format!(
                        "this continuation declares {ordinary_declared} ordinary parameters but its \
                         selected worker declares {} captures, so the ruled envelope has no \
                         nonrecursive prefix",
                        unit.worker_capture_count()
                    ),
                )
            })?;
        if args.len() != nonrecursive_declared + 1 {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ContinuationSpecialization",
                format!(
                    "the planned producer constructor has {} fields but its continuation declares \
                     {ordinary_declared} ordinary parameters over a selected worker with {} \
                     captures, leaving a {nonrecursive_declared}-field nonrecursive prefix; with \
                     exactly the ruled recursive field omitted the field run must exceed that \
                     prefix by one",
                    args.len(),
                    unit.worker_capture_count()
                ),
            ));
        }
        let identity = edge.identity.clone();
        // ⚠ `D6a`: this result becomes the defining unit's own result and
        // therefore crosses a FUNCTION BOUNDARY, which carries only the word.
        // The route is dropped here on purpose -- the caller re-attests from
        // its own exact claimed call identity, and a callee that wrote a hidden
        // route bit is exactly what the transport contract forbids.
        // `D9` — the whole planned field run, at its own phase, plus the ruled
        // position. The assembly is the shared seat's.
        let field_run = args
            .iter()
            .map(|arg| {
                Ok(LoweringOperand::Specialized(
                    arg.specialized_at("a resolved continuation's field run")?
                        .clone(),
                ))
            })
            .collect::<Result<Vec<_>, CraneliftBackendError>>()?;
        // `D3` — the detached-result seat holds NO eliminator stack: the active
        // computational frame is already gone by the time the result exists.
        // Architect `evt_43ng4f578mdvv` is explicit that a detached-result
        // consumption REFUSES rather than inferring a destination, so the empty
        // slice is the honest input and the composition seat refuses on it.
        // Passing the retained-frame seat's stack, or fabricating one, would be
        // exactly the inference the ruling forbids.
        Ok(self
            .claim_and_call_resolved_continuation(
                builder, &identity, &field_run, position, unit_env, &[],
            )?
            .value)
    }

    /// **`D3` -- the callee-only consumer.**
    ///
    /// Emits the call to a statically-bound worker: validate the argument
    /// count against the declared arity, lower the explicit arguments in
    /// source order, append the stored captures **without phase conversion**,
    /// resolve this function's own `DeclaredUnitCall` by exact body origin,
    /// and call it through `call_declared_unit_target`.
    ///
    /// There is no `call_indirect`, no runtime selection, no tag or layout
    /// dispatch, no environment decode, and no body re-lowering: the target is
    /// a declared unit and the call is an ordinary direct call to it.
    ///
    /// The target comes from `worker_calls`, which was minted **into this
    /// function** (`D4`). Reading it here rather than from the binding is what
    /// keeps a `FuncRef` from ever crossing a function boundary.
    /// **`RT-LEXICAL-R3-FUSION-EMITTER` `D3` — the fused invocation, emitted at
    /// the claim's EXACT checked consuming call.** Architect `evt_5edhqyyhw4585`.
    ///
    /// The producer constructor's recursive field is the callee/worker binding
    /// and never crosses the ABI; this call's own ordered explicit arguments are
    /// the fused target's ordinary parameter run. Two axes, and confusing them
    /// is the assembly the earlier post-field direct call was withdrawn for.
    ///
    /// `Ok(None)` is the ordinary answer: no claim names this occurrence, and
    /// the caller emits its ordinary static-worker call unchanged.
    pub(super) fn dispatch_fused_consuming_call(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        worker: &StaticWorkerBinding,
        inputs: &[LoweringOperand],
        static_origin: StaticOriginId,
        visited_arguments: Option<&[StaticOriginId]>,
    ) -> Result<Option<StaticWorkerCallOutcome>, CraneliftBackendError> {
        let Some(ledger) = self.fusion_claims.as_ref() else {
            return Ok(None);
        };
        // ⛔ THE SELECTOR, and it is the only one: this occurrence IS the claim's
        // exact checked consuming call. Nothing about the worker, the owner or
        // any origin participates in choosing; they are all closure below.
        let mut matched = ledger
            .planned()
            .iter()
            .copied()
            .filter(|fusion| {
                ledger
                    .claim(*fusion)
                    .is_some_and(|claim| claim.consuming_call() == static_origin)
            });
        let Some(fusion) = matched.next() else {
            return Ok(None);
        };
        if matched.next().is_some() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticContinuationFusion",
                "two outstanding fused regions claim one consuming call occurrence, so which \
                 region this invocation belongs to is undetermined",
            ));
        }
        let claim = ledger
            .claim(fusion)
            .expect("the claim was present at the filter above")
            .clone();

        // The population-side control changes the binding presented to this
        // closure only after the exact consuming call selected the claim. The
        // replacement is another real occurrence in the same compile, never a
        // sentinel or a hand-built claim.
        #[cfg(test)]
        let worker = {
            let mut worker = worker.clone();
            match D2F_WORKER_BODY_MUTATION.with(std::cell::Cell::get) {
                D2fWorkerBodyMutation::Exact => {}
                D2fWorkerBodyMutation::UseConsumingCallOrigin => {
                    worker.body_origin = static_origin;
                }
            }
            worker
        };
        #[cfg(test)]
        let worker = &worker;

        // ---- CLOSURE, COMPLETE, BEFORE ANY MUTATION.
        let defining = self.defining_unit.ok_or_else(|| {
            unsupported(LoweringCause::PlannerInvariant,
                "StaticContinuationFusion",
                "a fused consuming call was reached with no unit currently being defined",
            )
        })?;
        let defining_owner = self.defining_emission_owner.ok_or_else(|| {
            unsupported(LoweringCause::PlannerInvariant,
                "StaticContinuationFusion",
                "a fused consuming call was reached with no emission owner bound",
            )
        })?;
        // ---- THE DEFINITION-LOCAL SELF EDGE DECLINES; IT DOES NOT REFUSE.
        //
        // ⚠ **Measured correction.** This began as a refusal and reddened on
        // both armed roots: the fused body contains the claim's consuming call
        // too, and reaches this seam FIRST. `evt_5edhqyyhw4585` is explicit that
        // the definition-local self edge remains non-consuming — non-consuming
        // is lawful, so the seam must hand it back to the ordinary
        // static-worker path rather than reject the compile.
        //
        // ⛔ The two cases are told apart by the authority the fused body
        // already binds, not by guessing from the owner: inside the fused
        // definition `fused_consumer_authority` names this region's own
        // continuation origin. A mismatch that is NOT that case is a real
        // wrong-owner arrival and still refuses.
        if self
            .fused_consumer_authority
            .is_some_and(|(origin, _)| origin == claim.continuation_origin())
        {
            return Ok(None);
        }
        // The EMISSION owner closes against the two lawful shapes, named rather
        // than loosened.
        //
        // ⚠ **Measured correction, and it is the second one at this seam.** I
        // first required `Predeclared(defining)`, which reddened on both roots:
        // the call is reached during the `R` LOCAL DESCENT, which is deliberately
        // bound under the `R` target's own checked authority, so the ambient
        // emission owner is `Specialization(R target)` and that is correct. The
        // consumer-owner requirement is about the defining UNIT, which was right
        // all along; the emission owner is a second axis and needed its own
        // statement.
        //
        // ⛔ Not widened to "any specialization": it must be the `R` target of
        // THIS fusion, read from the realization relation rather than accepted
        // because it is a specialization.
        let r_target = self
            .static_transition_plan
            .fusion_outer_realizations()
            .values()
            .find(|realization| realization.fusion() == fusion)
            .map(|realization| realization.target());
        let owner_is_lawful = defining_owner == ContinuationEmissionOwner::Predeclared(defining.function())
            || r_target
                .is_some_and(|target| defining_owner == ContinuationEmissionOwner::Specialization(target));
        if claim.consumer_defining_unit() != defining || !owner_is_lawful {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticContinuationFusion",
                "a fused consuming call was reached outside both the claim's consumer owner and \
                 the region's own fused definition; only the external call emitted in the \
                 consumer owner realizes the region",
            ));
        }
        // The production selector above supplies the exact Call occurrence.
        // The test mutation is deliberately downstream of that selection and
        // of the definition-local decline. It substitutes a real occurrence
        // the external descent visited in this compile's projected argument
        // run. The run itself remains unchanged and is checked independently
        // below.
        let checked_consuming_call = static_origin;
        #[cfg(test)]
        let checked_consuming_call = match D2F_CONSUMING_CALL_MUTATION.with(std::cell::Cell::get) {
            D2fConsumingCallMutation::Exact => checked_consuming_call,
            D2fConsumingCallMutation::UseProjectedArgumentOccurrence => {
                let alternative = visited_arguments
                    .and_then(|visited| visited.first())
                    .copied()
                    .expect("the governed R3 descent visited its projected argument run");
                assert!(
                    ![
                        checked_consuming_call,
                        claim.seat(),
                        claim.producer_body(),
                        claim.redirect().callee_origin(),
                    ]
                    .contains(&alternative),
                    "the alternative occurrence must not collapse call-site and callee/body \
                     identity"
                );
                alternative
            }
        };
        if checked_consuming_call != claim.consuming_call() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticContinuationFusion",
                format!(
                    "the selected fused consuming Call occurrence {checked_consuming_call:?} is \
                     not the claim's exact consuming Call {:?}; its ordered ordinary parameter \
                     run belongs to another call site",
                    claim.consuming_call(),
                ),
            ));
        }
        if worker.body_origin != claim.producer_body()
            || claim.producer_body() != claim.redirect().callee_origin()
        {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticContinuationFusion",
                format!(
                    "a fused consuming call's checked worker body {:?} is not the claim's producer \
                     body {:?} or its redirect callee {:?}; the invocation would enter a body the \
                     region never claimed",
                    worker.body_origin,
                    claim.producer_body(),
                    claim.redirect().callee_origin(),
                ),
            ));
        }
        // ⛔ THE ORDERED PARAMETER PROJECTION, compared against what this
        // descent ACTUALLY VISITED. A consumer that cannot report its visited
        // origins is refused rather than exempted: the equality is the whole
        // content of the parameter half, and skipping it for one route is how a
        // second route comes to assemble a different run.
        let visited = visited_arguments.ok_or_else(|| {
            unsupported(LoweringCause::PlannerInvariant,
                "StaticContinuationFusion",
                "a fused consuming call was reached by a consumer that does not report the \
                 argument origins it visited, so the claim's ordered parameter projection cannot \
                 be checked against what was lowered",
            )
        })?;
        if visited != claim.invocation_parameters() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticContinuationFusion",
                format!(
                    "a fused consuming call visited argument origins {visited:?} where the \
                     claim's ordered parameter projection is {:?}; a moved, reordered, short or \
                     long run fills the fused frame's declared parameters with other values",
                    claim.invocation_parameters()
                ),
            ));
        }
        if inputs.len() != visited.len() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticContinuationFusion",
                "a fused consuming call lowered a different number of operands than argument \
                 origins it visited",
            ));
        }
        // The declared fusion target, at the claim-issued seat. Not searched for.
        let seat = claim.seat();
        let target = self.function_local.unit_calls.get(&seat).cloned().ok_or_else(|| {
            unsupported(LoweringCause::PlannerInvariant,
                "StaticContinuationFusion",
                format!(
                    "this function declares no fused-region target at the claim-issued seat \
                     {seat:?}; the redirect that installs it has not run here"
                ),
            )
        })?;
        // This is a future-divergence guard, not an independently variable
        // relation today: `redirect_fused_producer_invocations` constructs the
        // map key, `DeclaredUnitCall::origin`, and `call_site_origin` from this
        // same claim. A wrong-target mutation becomes expressible, and owes a
        // refusal control, if `DeclaredUnitCall` gains independently supplied
        // target/lookup authority, that constructor gains a claim-independent
        // path, or another writer or map merge can populate a claim seat.
        if !fusion_target_carries_claim_authority(&target, claim, seat) {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticContinuationFusion",
                "the target declared at the claim-issued seat does not carry the claim's own \
                 lookup and call-site authority",
            ));
        }
        if inputs.len() != target.header.parameters as usize {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticContinuationFusion",
                format!(
                    "a fused consuming call supplies {} ordinary operands but the declared fused \
                     target declares {} parameter slots",
                    inputs.len(),
                    target.header.parameters
                ),
            ));
        }
        // ⛔ **The COMPILER-ONLY class is refused here, before mutation; the rest
        // of the ABI check belongs to the descriptor-driven emitter and is not
        // duplicated.**
        //
        // ⚠ **Measured correction, the third at this seam.** I first required
        // every ordinary operand to be `Carried`. That reddened on both roots at
        // position 0: the consuming call's sole argument is the source `Unit`
        // value, which lowers to a lawful SPECIALIZED operand and has a perfectly
        // good boundary representation. "Specialized" is not the defect.
        //
        // What has no durable lane is a CLOSURE — that is exactly what the
        // withdrawn post-field assembly tried to pass, and it is the one class
        // worth catching before the call begins to build rather than mid-build.
        // Everything else is validated against the real slot contract by
        // `call_declared_unit_target`, which owns that check; restating it here
        // would be a second ABI authority.
        for (position, operand) in inputs.iter().enumerate() {
            if match operand {
                LoweringOperand::Specialized(Lowered::Closure { .. }) => true,
                LoweringOperand::Residual(_) => false,
                LoweringOperand::Specialized(_) | LoweringOperand::Carried(_) => false,
            } {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "StaticContinuationFusion",
                    format!(
                        "a fused consuming call's ordinary operand at position {position} is a \
                         closure, which is runtime-local with no durable lane, so it cannot fill \
                         the fused frame's declared parameter slot"
                    ),
                ));
            }
        }
        // The CAPTURE SUFFIX, distinct from the parameters, projected from
        // `claim.inputs()` through this function's entry ABI in its recorded
        // order.
        let mut captures = Vec::new();
        for (ordinal, input) in claim.inputs().iter().enumerate() {
            let ContinuationSourceCoordinate::EntryAbi {
                source_owner,
                source_abi_position,
                ..
            } = input.coordinate
            else {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "StaticContinuationFusion",
                    format!(
                        "the fused region's checked input at ordinal {ordinal} is not an \
                         entry-ABI coordinate; this seam reads the consumer's own entry frame and \
                         has nowhere to locate another domain"
                    ),
                ));
            };
            if source_owner != defining.function() {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "StaticContinuationFusion",
                    format!(
                        "the fused region's checked input at ordinal {ordinal} is owned by \
                         {source_owner:?}, not the {defining:?} being defined"
                    ),
                ));
            }
            let operand = self
                .function_local
                .defining_abi_operands
                .get(source_abi_position as usize)
                .cloned()
                .ok_or_else(|| {
                    unsupported(LoweringCause::PlannerInvariant,
                        "StaticContinuationFusion",
                        format!(
                            "the fused region's checked input at ordinal {ordinal} names entry ABI \
                             position {source_abi_position}, outside this function's {}-operand \
                             entry run",
                            self.function_local.defining_abi_operands.len()
                        ),
                    )
                })?;
            captures.push((input.clone(), operand));
        }
        #[cfg(test)]
        D2F_CAPTURE_PROJECTION_POPULATIONS.with(|cell| {
            cell.borrow_mut()
                .push((claim.inputs().len(), captures.len()));
        });
        // The population-side control acts only after the exact claim, owner,
        // consuming Call, worker body, parameter run, target and entry-ABI
        // sources have all closed. Every arm changes the already-real suffix;
        // none changes the claim or obtains another source relation.
        #[cfg(test)]
        {
            let mutation = D2F_CAPTURE_PROJECTION_MUTATION.with(std::cell::Cell::get);
            let applied = match mutation {
                D2fCaptureProjectionMutation::Exact => false,
                D2fCaptureProjectionMutation::DropLast => captures.pop().is_some(),
                D2fCaptureProjectionMutation::DuplicateFirst => {
                    if let Some(first) = captures.first().cloned() {
                        captures.insert(0, first);
                        true
                    } else {
                        false
                    }
                }
                D2fCaptureProjectionMutation::SwapFirstTwo => {
                    if captures.len() >= 2 {
                        captures.swap(0, 1);
                        true
                    } else {
                        false
                    }
                }
                D2fCaptureProjectionMutation::UseSecondSourceForFirst => {
                    if captures.len() >= 2 {
                        captures[0] = captures[1].clone();
                        true
                    } else {
                        false
                    }
                }
            };
            if applied {
                D2F_CAPTURE_PROJECTION_MUTATION_APPLICATIONS.with(|cell| {
                    cell.set(cell.get().saturating_add(1));
                });
            }
        }
        if !fusion_capture_projection_is_exact(claim.inputs(), &captures) {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticContinuationFusion",
                "the fused call's capture suffix does not preserve the claim's exact ordered \
                 input projection; a capture was dropped, duplicated, reordered or read from \
                 another entry-ABI source",
            ));
        }
        if captures.len() != target.header.captures as usize {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticContinuationFusion",
                format!(
                    "the checked input run projects {} captures but the declared fused target \
                     declares {}",
                    captures.len(),
                    target.header.captures
                ),
            ));
        }

        // ---- THE ACTION.
        //
        // ⚠ **This comment previously read "all fallible validation is above",
        // and that was FALSE** — `consume` below is fallible, and no reading of
        // the code makes it otherwise. Adversary finding on `555642ba`.
        //
        // The true statement is narrower and is the one that matters:
        // **everything HOISTABLE is above the action, and the one check whose
        // answer can only change AS A RESULT of the action is below, where it
        // must be.** Consumption is that check. Hoisting it would settle the
        // claim for a call that had not been built, which is exactly the partial
        // settlement the affine ledger cannot describe — so its position is a
        // requirement, not an oversight, and it must not be "fixed" by moving.
        let mut operands = inputs.to_vec();
        operands.extend(captures.into_iter().map(|(_, operand)| operand));
        // The post-field control defers THIS exact call after every closure
        // check above, preserving the selected claim, worker binding, ordered
        // ordinary run, capture suffix and declared target. No source walk or
        // second relation reconstructs it at the outer seam.
        #[cfg(test)]
        if d2f_post_field_direct_call_scope_is_active() {
            let placeholder = inputs
                .first()
                .cloned()
                .expect("the governed fused call has a non-empty ordinary run");
            D2F_DEFERRED_POST_FIELD_DIRECT_CALL.with(|cell| {
                let replaced = cell.borrow_mut().replace(D2fDeferredPostFieldDirectCall {
                    fusion,
                    seat,
                    consuming_call: static_origin,
                    target,
                    operands,
                });
                assert!(
                    replaced.is_none(),
                    "one outer selected-body descent may defer only one fused call"
                );
            });
            D2F_POST_FIELD_DIRECT_CALL_APPLICATIONS.with(|cell| {
                cell.set(cell.get().saturating_add(1));
            });
            return Ok(Some(StaticWorkerCallOutcome::DeferredPostField(
                placeholder,
            )));
        }
        // The late-failure control withholds one input only after the exact
        // claim, target, parameter run and capture suffix have all been checked.
        // `call_declared_unit_target` then applies its real descriptor-driven
        // frame validation and refuses before it emits a call instruction.
        #[cfg(test)]
        if D2F_CALL_BUILD_MUTATION.with(std::cell::Cell::get)
            == D2fCallBuildMutation::WithholdLastDeclaredInput
        {
            operands
                .pop()
                .expect("the governed fused call has a non-empty declared input run");
            D2F_CALL_BUILD_MUTATION_APPLICATIONS.with(|cell| {
                cell.set(cell.get().saturating_add(1));
            });
        }
        let (returned, call) = self.call_declared_unit_target(
            builder,
            target,
            &operands,
            None,
            #[cfg(test)]
            None,
        )?;
        // The claim is consumed ONLY after the call was accepted. A failed build
        // above leaves it outstanding with no partial settlement.
        //
        // ⚠ **`seat` here is `claim.seat()`, so the ledger's own seat guard is
        // VACUOUS on this caller** — a second adversary finding, and the
        // coordinate read it turns on is now settled rather than assumed:
        // `FusionRegionClaim::seat()` is `redirect.call_site_origin()`, which is
        // **not** `consuming_call`. Measured on both roots: seat 37 / 33 against
        // consuming call 17 / 13.
        //
        // ⇒ **The parameter is therefore NOT collapsed**, because the two
        // coordinates being distinct is exactly what leaves room for the guard
        // to become a real cross-check. But it cannot become one *here*: the
        // only origin this seat holds independently of the claim is
        // `static_origin`, which by the selector above IS the consuming call, so
        // passing it would refuse every lawful consumption. Every other source —
        // `unit_calls`, `target.call_site_origin` — is keyed by the seat and is
        // circular. **Reported rather than papered over; the derivation that
        // would make this a live check does not exist at either caller today.**
        self.fusion_claims
            .as_mut()
            .expect("the ledger was present at the borrow above")
            .consume(fusion, seat)?;
        #[cfg(test)]
        crate::cranelift_backend::lowering::record_r3_fused_invocation(fusion, static_origin);
        Ok(Some(StaticWorkerCallOutcome::Emitted(
            returned,
            StaticWorkerEmission {
                inst: call,
                supplied_operands: operands.len(),
            },
        )))
    }



    /// **The static-capture splice: the capture loop of a lexical closure
    /// bound by a `Let`.**
    ///
    /// A capture that is exactly a static worker binding (a static closure
    /// formal) has no word. The capturing closure's specialized worker
    /// receives that binding's capture run after the dynamic captures, in
    /// capture order. Only a closure the planner made a capturing worker of
    /// this emission splices; `constructs_capturing_worker` is the only
    /// source of that fact, and any other static binding still refuses as a
    /// value through `value_at`.
    ///
    /// Every lexical closure construction site splices through this: the
    /// binder, the value arm, the immediately applied callee and the
    /// match-case closure (Architect evt_4nbwj150b7532, 1 and 3e). A site
    /// that builds a closure value also names the worker
    /// ([`Self::spliced_closure_worker`]).
    pub(super) fn lower_spliced_closure_captures(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        static_origin: StaticOriginId,
        captures: &[RuntimeExpr],
        env: &[LoweringEnvironmentBinding],
    ) -> Result<SplicedClosureCaptures, CraneliftBackendError> {
        let capturing_worker = match self.body_instance {
            Some(instance) => self.static_transition_plan.constructs_capturing_worker(instance, static_origin)?,
            None => false,
        };
        let mut operands = Vec::with_capacity(captures.len());
        let mut words = Vec::with_capacity(captures.len());
        let mut static_runs = Vec::new();
        let mut static_words = Vec::new();
        // The ordinal of the next static capture among this literal's static
        // captures: the run coordinate's `argument`.
        let mut static_arguments = 0u32;
        for (position, capture) in captures.iter().enumerate() {
            let capture = self.child_occurrence(static_origin, 1 + position, capture)?;
            if let RuntimeExpr::Var(index) = capture.expr {
                if let Some(LoweringEnvironmentBinding::StaticWorker(worker)) = env.get(*index as usize)
                    .filter(|_| capturing_worker)
                {
                    let slot = u32::try_from(position).map_err(|_| unsupported(LoweringCause::Capacity,
                        "ClosureArgument", "a static capture position exceeds the coordinate space"))?;
                    for (word, run_word) in worker.captures.iter().enumerate() {
                        let word = u32::try_from(word).map_err(|_| unsupported(LoweringCause::Capacity,
                            "ClosureArgument", "a static capture run exceeds the coordinate space"))?;
                        static_runs.push(run_word.clone());
                        static_words.push(SplicedCaptureWord::Run {
                            argument: static_arguments,
                            word,
                            slot,
                            origin: capture.static_origin,
                        });
                    }
                    static_arguments = static_arguments.checked_add(1).ok_or_else(|| unsupported(
                        LoweringCause::Capacity, "ClosureArgument",
                        "a closure's static capture count exceeds the coordinate space"))?;
                    continue;
                }
            }
            operands.push(self.lower_expr(builder, capture, env)?);
            words.push(SplicedCaptureWord::Literal { origin: capture.static_origin });
        }
        let has_static_slot = operands.len() != captures.len();
        operands.extend(static_runs);
        words.extend(static_words);
        Ok(SplicedClosureCaptures { operands, words, has_static_slot })
    }

    /// The capturing worker a lexical closure built off the binder path names
    /// as its code, checked against the splice that produced its captures.
    ///
    /// A capturing worker's ABI is the dynamic captures followed by its static
    /// arguments' runs, so its closure value exists only when the splice found
    /// a static slot. A worker without one, or a static slot without a worker,
    /// has no consistent capture run and refuses.
    pub(super) fn spliced_closure_worker(
        &self,
        closure_origin: StaticOriginId,
        spliced: &SplicedClosureCaptures,
    ) -> Result<Option<ClosureArgumentSpecializationId>, CraneliftBackendError> {
        let worker = match self.body_instance {
            Some(instance) => self.static_transition_plan.capturing_worker_of(instance, closure_origin)?,
            None => None,
        };
        if worker.is_some() != spliced.has_static_slot {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ClosureArgument",
                "a capturing closure worker's static capture run disagrees with the static slots its closure spliced",
            ));
        }
        Ok(worker)
    }

    /// **`D2` -- the binder-lowering helper.** Lowers a `Let`'s bound value
    /// into the one binding authority.
    ///
    /// The default is exactly what it was before this node:
    /// `Value(lower_expr(..))`. The single new outcome is a lexical closure
    /// **any** of whose captures is carried, which installs a
    /// [`LoweringEnvironmentBinding::StaticWorker`] instead -- that case
    /// previously failed closed in `specialized_operands_at`, which is the
    /// narrowing this node removes.
    ///
    /// All captures are classified **exhaustively before** the outcome is
    /// selected. The selection is never made from syntax spelling, and never
    /// from a partially emitted `specialized_at` failure: the captures are
    /// lowered in full first, then counted.
    ///
    /// `RuntimeExpr::Closure` keeps its own arm rather than sharing this one.
    /// Its captures are seed-provenance symbols resolved to JIT-time ground
    /// values, not lexical children, so it has no carried capture to find and
    /// projecting it as one would conflate the two provenances the ABI keeps
    /// apart.
    pub(super) fn lower_binder(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        occurrence: SourceOccurrence<'_>,
        env: &[LoweringEnvironmentBinding],
    ) -> Result<LoweringEnvironmentBinding, CraneliftBackendError> {
        let SourceOccurrence {
            expr,
            static_origin,
        } = occurrence;
        let RuntimeExpr::LexicalClosure {
            captures,
            params,
            body,
        } = expr
        else {
            // Every other binder, `RuntimeExpr::Closure` included, keeps the
            // pre-existing route unchanged.
            return self
                .lower_expr(builder, occurrence, env)
                .map(LoweringEnvironmentBinding::Value);
        };
        // Positional projection from this occurrence: body is exact child 0,
        // lexical capture `i` is exact child `1 + i`. The declaration order
        // (`captures, params, body`) is NOT the child order.
        let body = self.child_occurrence(static_origin, 0, body)?;
        let SplicedClosureCaptures {
            operands: lowered_captures,
            words: lowered_words,
            has_static_slot,
        } = self.lower_spliced_closure_captures(builder, static_origin, captures, env)?;

        // Exhaustive classification, completed before anything is selected.
        let mut carried = 0usize;
        let mut specialized = 0usize;
        for capture in &lowered_captures {
            match capture {
                LoweringOperand::Carried(_) => carried += 1,
                // The closure retains R; this count only distinguishes a
                // runtime capture from a compiler-specialized template.
                LoweringOperand::Residual(_) => carried += 1,
                LoweringOperand::Specialized(_) => specialized += 1,
            }
        }
        debug_assert_eq!(carried + specialized, lowered_captures.len());

        // `AC-5` mutation 1 lives on this exact branch: with the narrowing
        // restored, a carried capture takes the specialized-only fold again
        // and the ordinary witness must go red.
        #[cfg(test)]
        let narrowing_restored = STATIC_WORKER_MUTATION.with(std::cell::Cell::get)
            == StaticWorkerMutation::RestoreCarriedCaptureNarrowing;
        #[cfg(not(test))]
        let narrowing_restored = false;
        if !has_static_slot && (carried == 0 || narrowing_restored) {
            let boundary_environment =
                self.boundary_closure_environment_record(static_origin)?;
            // All-specialized: preserve the existing compile-time closure.
            //
            // ⭐ **The narrowing STAYS on this branch, and deleting it would
            // make `AC-5` mutation 1 vacuous.** `captures` is now phase-bearing,
            // so storing the operands unchanged would compile — and under
            // `RestoreCarriedCaptureNarrowing` a carried capture would then sail
            // through the very fold the mutation exists to force it into,
            // turning the control into the identity. On the exact path
            // `carried == 0`, so this is a total unwrap-and-reassert; under the
            // mutation it is the pre-node refusal, unchanged.
            return Ok(LoweringEnvironmentBinding::Value(
                LoweringOperand::Specialized(Lowered::Closure {
                    captures: specialized_operands_at(&lowered_captures, "a closure capture")?
                        .into_iter()
                        .map(LoweringOperand::Specialized)
                        .collect(),
                    // All literal on this branch: no static slot was spliced.
                    words: lowered_words,
                    params: params.clone(),
                    body: body.static_origin,
                    boundary_environment,
                    // No static slot was spliced on this branch, so the
                    // capture run is the source closure's and the code is the
                    // body's own unit.
                    worker: None,
                }),
            ));
        }

        let declared_arity = u32::try_from(params.len()).map_err(|_| {
            unsupported(LoweringCause::Capacity,
                "StaticWorkerBinding",
                "source closure parameter count exceeds addressable range",
            )
        })?;
        // A capturing worker's run is its own ABI's; every other closure's run
        // is the retained definition's capture list.
        let projected = if has_static_slot { lowered_captures.len() } else { captures.len() };
        self.construct_static_worker_binding(
            static_origin,
            body.static_origin,
            declared_arity,
            projected,
            lowered_captures,
            // `D6a` — an ordinary lexical closure binder. There is no enclosing
            // specialization here, so the planner issued no generated context
            // for this occurrence and the raw body is the only callee it can
            // ever have named.
            StaticWorkerCallRoute::RawWorker,
            // `D8i` — a lexical-closure capsule answers for no composed causal
            // obligation. Stated, not defaulted.
            ContinuationDischarge::DirectSpecializationCall,
        )
        .map(LoweringEnvironmentBinding::StaticWorker)
    }


    /// **`D2` -- THE SOLE CONSTRUCTION ROUTE for a static worker binding.**
    ///
    /// The projection is positional and exact, taken from the closure's own
    /// retained occurrence: the closure origin is the occurrence origin, the
    /// body origin is exact child `0`, and lexical capture `i` is exact child
    /// `1 + i`. Declared arity is the source parameter count.
    ///
    /// There is no source re-walk and no global closure search here -- the
    /// caller has already resolved the occurrence and lowered the captures
    /// through `child_occurrence`, and this routine only validates and
    /// installs.
    ///
    /// Every one of the checks below runs **before** the binding is returned,
    /// so a missing, duplicate, wrong-body, wrong-arity or wrong-capture fact
    /// rejects before any worker call could be emitted. `captures` arrive as
    /// `LoweringOperand` and are stored unchanged: a carried capture stays
    /// carried, and nothing here converts a phase.
    ///
    /// **`RT-CONTSRC-PRODUCER-LOCAL` `D6a`** — `route` is supplied by the
    /// caller, which is the only party that knows the **role** the binding is
    /// being built for. Nothing here derives it: every check below is against
    /// the raw template contract and is identical on both routes, which is
    /// exactly why the route cannot be recovered from anything this function
    /// validates. See [`StaticWorkerCallRoute`].
    pub(super) fn construct_static_worker_binding(
        &self,
        closure_origin: StaticOriginId,
        body_origin: StaticOriginId,
        declared_arity: u32,
        source_capture_count: usize,
        captures: Vec<LoweringOperand>,
        route: StaticWorkerCallRoute,
        // `D8i` — REQUIRED, so omission is a compile error rather than a silent
        // `DirectSpecializationCall`. ⛔ Not an `Option`, not defaulted, and not
        // inferred from `route`: the two facets are independent, and a caller
        // that has not decided which causal obligation its binding may answer
        // for has not finished building it.
        discharge: ContinuationDischarge,
    ) -> Result<StaticWorkerBinding, CraneliftBackendError> {
        // 1. The capture vector agrees with the retained definition. The caller
        //    builds it from the retained children, so a disagreement means the
        //    two walks diverged rather than that the source is odd.
        if captures.len() != source_capture_count {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticWorkerBinding",
                format!(
                    "retained definition declares {source_capture_count} lexical captures but \
                     {} were projected",
                    captures.len()
                ),
            ));
        }

        // 2. This function has the RAW TEMPLATE contract for `body_origin`.
        //
        // `D5a` checkpoint 1: this reads `worker_templates`, not `unit_calls`.
        // The template is the raw worker's own descriptor and carries no
        // `FuncRef`, so every check below is about the raw contract even when
        // the call this binding eventually drives has been retargeted to a
        // generated context. ⛔ Reading the call target here instead would
        // validate the context against the raw closure's arity and either
        // reject a lawful retarget or, worse, silently accept a wrong one.
        let target = self
            .function_local
            .worker_templates
            .get(&body_origin)
            .ok_or_else(|| {
                unsupported(LoweringCause::PlannerInvariant,
                    "StaticWorkerBinding",
                    format!(
                        "no raw worker template for body origin {body_origin:?} in this function"
                    ),
                )
            })?;

        // 3. The declared unit call is the one for this exact body origin. The
        //    map is keyed by origin, so a disagreement here means the entry was
        //    built for another body -- a wrong-body fact, not a lookup miss.
        // `RT-CONTSPEC-ACTIVATE` `D1b` — the PAIRED invariant, replacing the
        // invalid `target.origin == body_origin` step.
        //
        // The declared record is keyed by the callable SOURCE BODY and retains
        // the scheduling entry as its target origin. Comparing the target
        // origin to the body origin was checking the wrong end of the pair;
        // both ends are now checked against what each actually names.
        if target.call_site_origin != body_origin {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticWorkerBinding",
                format!(
                    "declared unit call is keyed by source body {:?} but the worker body origin \
                     is {body_origin:?}",
                    target.call_site_origin
                ),
            ));
        }
        // The target origin is the scheduling entry by construction of the
        // declared record. It is NOT required to differ from the source body:
        // for the root adapter and for single-occurrence units the two ends
        // legitimately coincide, and demanding distinctness here was my own
        // over-strictness rather than the ruled invariant.

        // 4. The descriptor's parameter count is the declared arity.
        if target.header.parameters != declared_arity {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticWorkerBinding",
                format!(
                    "worker descriptor declares {} parameters but the source closure declares \
                     {declared_arity}",
                    target.header.parameters
                ),
            ));
        }

        // 5. The descriptor's capture count is the capture vector's length.
        let descriptor_captures = usize::try_from(target.header.captures).map_err(|_| {
            unsupported(LoweringCause::Capacity,
                "StaticWorkerBinding",
                "worker descriptor capture count exceeds addressable range",
            )
        })?;
        if descriptor_captures != captures.len() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticWorkerBinding",
                format!(
                    "worker descriptor declares {descriptor_captures} captures but {} were \
                     projected from the retained definition",
                    captures.len()
                ),
            ));
        }

        // 6. Slots, offsets and frame bytes are taken from that descriptor
        //    unchanged, so they must agree with it before installation. The
        //    slot run is the authority for the counts, and `frame_bytes` is
        //    derived from it -- a slot run that disagrees with the header is a
        //    descriptor this binding must not carry.
        if target.slots.len() != target.offsets.len() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticWorkerBinding",
                format!(
                    "worker descriptor has {} slots but {} offsets",
                    target.slots.len(),
                    target.offsets.len()
                ),
            ));
        }
        let slot_parameters = target
            .slots
            .iter()
            .filter(|slot| matches!(slot.kind, AbiSlotKind::Parameter))
            .count();
        let slot_captures = target
            .slots
            .iter()
            .filter(|slot| matches!(slot.kind, AbiSlotKind::Capture))
            .count();
        if slot_parameters != declared_arity as usize || slot_captures != descriptor_captures {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticWorkerBinding",
                format!(
                    "worker descriptor slot run declares {slot_parameters} parameters and \
                     {slot_captures} captures, disagreeing with its header's {declared_arity} \
                     and {descriptor_captures}"
                ),
            ));
        }
        if target.header.frame_bytes == 0 && !target.slots.is_empty() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "StaticWorkerBinding",
                "worker descriptor declares a non-empty slot run in a zero-byte frame",
            ));
        }

        // ⭐ `D7` — the ORDERED capture contract, on the route that already
        // owned the count. Checks 1-6 above validate the descriptor's shape;
        // this validates the capture RUN against it, so the binder route and the
        // value route are gated by one function rather than two spellings that
        // can drift.
        self.validate_retained_callable_capture_contract(
            closure_origin,
            body_origin,
            AbiCaptureProvenance::Lexical,
            declared_arity as usize,
            &captures,
        )?;
        // `D8i` — the defect switch, applied to the SUPPLIED facet and only to
        // an ordinary one. ⛔ It substitutes a real, planner-issued authority
        // taken from the target population, searched for an emission owner that
        // is not this unit's. Nothing here fabricates an identity, because
        // nothing outside planning can.
        #[cfg(test)]
        let discharge = if crate::cranelift_backend::lowering::d8i_foreign_authority()
            && matches!(discharge, ContinuationDischarge::DirectSpecializationCall)
        {
            let mut foreign = None;
            for target in self.static_transition_plan.composed_call_targets()? {
                if Some(target.call_identity().emission_owner()) != self.defining_emission_owner {
                    foreign = Some(target.call_identity().clone());
                    break;
                }
            }
            match foreign {
                Some(identity) => ContinuationDischarge::ComposedSourceContinuation(identity),
                None => discharge,
            }
        } else {
            discharge
        };

        // ⭐⭐ `D8i` — THE AUTHORITY GUARD, and it is about the OWNER.
        //
        // A composed authority names the emission owner its own causal call
        // belongs to; `D8h` held the target and the token to that agreement at
        // minting. This binding is being built inside one defining emission
        // owner's pass. If the two differ, the binding would transport an
        // obligation belonging to a function that is not the one emitting it,
        // and a later discharge would answer for a call this frame cannot make.
        //
        // ⛔ Refused, not corrected: there is no lawful repair, because the
        // right authority for this owner may not exist at all. And checked HERE
        // rather than at consumption -- a binding that never should have
        // carried the authority must not exist to be consumed, and `D8j` must
        // not have to re-litigate provenance it was handed.
        if let ContinuationDischarge::ComposedSourceContinuation(identity) = &discharge {
            if Some(identity.emission_owner()) != self.defining_emission_owner {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "StaticWorkerBinding",
                    format!(
                        "a composed causal authority names emission owner {:?}, but this binding \
                         is being constructed under {:?}; a binding cannot transport an \
                         obligation that belongs to a different emitter",
                        identity.emission_owner(),
                        self.defining_emission_owner
                    ),
                ));
            }
        }

        // The observation, written AFTER every validation, from the facet the
        // call site supplied.
        #[cfg(test)]
        crate::cranelift_backend::lowering::record_d8i_discharge(
            crate::cranelift_backend::lowering::D8iDischargeRecord {
                body_origin,
                composed: match &discharge {
                    ContinuationDischarge::DirectSpecializationCall => None,
                    ContinuationDischarge::ComposedSourceContinuation(identity) => {
                        Some((identity.emission_owner(), identity.target()))
                    }
                },
            },
        );
        Ok(StaticWorkerBinding {
            closure_origin,
            body_origin,
            declared_arity,
            captures,
            route,
            discharge,
            // Bound directly by the lexical binder, not rebound out of a
            // constructor field. A consumption of this binding discharges no
            // conservation obligation, which is exactly what stops an ordinary
            // worker call from paying a transported field's debt.
            transport: None,
        })
    }

    #[cfg_attr(feature = "px8-ds-test-support", track_caller)]
    pub(super) fn retained_body_occurrence(
        &self,
        static_origin: StaticOriginId,
    ) -> Result<SourceOccurrence<'a>, CraneliftBackendError> {
        #[cfg(feature = "px8-ds-test-support")]
        crate::cranelift_backend::lowering::source_body_census::note_root(
            static_origin,
            std::panic::Location::caller(),
        );
        // ⭐ `AC-4`'s behavioural half. This route and
        // `StaticTransitionPlan::source_occurrence` are counted separately, and
        // the claim is that they move **together**: a resolution performed
        // without passing through here is the second route `AC-4` forbids, and
        // it shows up as `resolutions > invocations`.
        #[cfg(test)]
        crate::cranelift_backend::planning::ac4_note_route_invocation();
        Ok(SourceOccurrence {
            expr: self
                .static_transition_plan
                .source_occurrence(static_origin)?,
            static_origin,
        })
    }


    /// Derives one **positional** child occurrence of `parent`.
    ///
    /// This is the lowering's sole route to a child's static name. `position` is
    /// the child's source-field ordinal in the planner's own child order (see the
    /// table on `lower_expr`), and the value comes out of B1R's checked
    /// positional child-origin range. There is deliberately no other route: not
    /// pointer identity, not the term's content or hash, not clone order, not
    /// visit order, and no arithmetic that mints an origin
    /// for it.
    pub(super) fn child_occurrence<'x>(
        &self,
        parent: StaticOriginId,
        position: usize,
        child: &'x RuntimeExpr,
    ) -> Result<SourceOccurrence<'x>, CraneliftBackendError> {
        Ok(SourceOccurrence {
            expr: child,
            static_origin: self
                .static_transition_plan
                .child_static_origin(parent, position)?,
        })
    }



    /// Derives the occurrence of case *index*'s body under a match occurrence.
    ///
    /// Both match variants lay their children out as `[scrutinee, case 0 body,
    /// case 1 body, …]`, so a case body is child `1 + index`. Cases are the one
    /// place the lowering reaches a body by *searching* (by constructor name),
    /// and a search recovers no position — so every such site enumerates to
    /// recover the index rather than deriving identity from the match it found.
    pub(super) fn case_body_occurrence<'x>(
        &self,
        parent: StaticOriginId,
        index: usize,
        body: &'x RuntimeExpr,
    ) -> Result<SourceOccurrence<'x>, CraneliftBackendError> {
        self.child_occurrence(parent, 1 + index, body)
    }





    /// `D2k-1b-i` — the `Construct` producer's static-worker recognition, one
    /// entry per source argument.
    ///
    /// **This is the whole of "recognize the binding BEFORE `value_at`", and it
    /// is a lookup rather than a lowering.** It reads each argument's binding
    /// out of the environment and emits nothing, so an argument answered `Some`
    /// here is never handed to [`Self::lower_expr`] and the value-producing read
    /// that used to refuse it is not taken at all. Recognizing after lowering
    /// would be too late by exactly one refusal.
    ///
    /// **A bare `Var` is the only shape recognized, and that is the measured
    /// population rather than a convenience.** `D2k-1a` measured all five walls
    /// at the bare-`Var` value read. A worker reached through any other
    /// expression form still refuses at
    /// [`LoweringEnvironmentBinding::value_at`], unchanged — a fail-closed
    /// residual, never a silent pass.
    ///
    /// **The environment match is exhaustive**, so a future binding kind is a
    /// compile error here rather than falling into "not a worker".
    pub(super) fn recognized_constructor_worker_fields(
        args: &[RuntimeExpr],
        env: &[LoweringEnvironmentBinding],
    ) -> Vec<Option<StaticWorkerBinding>> {
        args.iter()
            .map(|arg| {
                let RuntimeExpr::Var(index) = arg else {
                    return None;
                };
                match env.get(*index as usize) {
                    Some(LoweringEnvironmentBinding::StaticWorker(binding)) => {
                        Some(binding.clone())
                    }
                    Some(LoweringEnvironmentBinding::Value(_))
                    | None => None,
                }
            })
            .collect()
    }

    /// `D2k-1b-i` — the compiler-only constructor template for a `Construct` at
    /// least one of whose arguments is a recognized static-worker binding.
    ///
    /// **A template built here is NON-MATERIALIZABLE, and this function refuses
    /// rather than falling back to the carrier.**
    /// [`Self::transfer_constructor_operands`] is deliberately not reachable
    /// from this path: it allocates the parent aggregate before it transfers a
    /// child, so routing here into it would put the refusal *behind* an
    /// allocation, which is the *"descends partway and then refuses"* shape the
    /// ruling forbids.
    ///
    /// **This makes nothing green.** Every consumer that needs a value out of
    /// the worker field still refuses; what moves is *where*, from the bare-`Var`
    /// value read to the field reader that first needs a value.
    pub(super) fn static_worker_constructor_template(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        static_origin: StaticOriginId,
        constructor: &str,
        args: &[RuntimeExpr],
        recognized: &[Option<StaticWorkerBinding>],
        env: &[LoweringEnvironmentBinding],
    ) -> Result<Lowered, CraneliftBackendError> {
        let mut fields = Vec::with_capacity(args.len());
        for (position, arg) in args.iter().enumerate() {
            if let Some(binding) = recognized[position].clone() {
                // The owner/argument relation is the PLANNER's: the field's
                // static name is derived from (this constructor's origin, this
                // source-field ordinal) through the same sole route
                // `child_occurrence` takes, never from emission proximity. A
                // constructor argument that is itself a `Construct` therefore
                // cannot be mistaken for this field's owner.
                let field_origin = self
                    .static_transition_plan
                    .child_static_origin(static_origin, position)?;
                #[cfg(test)]
                crate::cranelift_backend::lowering::record_d2k_owner_event(
                    crate::cranelift_backend::lowering::D2kOwnerEvent::StaticWorkerField {
                        owner: static_origin,
                        position,
                        field_origin,
                        constructor: constructor.to_string(),
                    },
                );
                // The conservation ledger opens HERE, on the same planner key
                // the field carries. Recognizing a worker is what creates the
                // obligation, so the obligation is recorded at recognition and
                // not at any later point that could be skipped.
                let recognition = self.static_worker_fields.recognize(
                    static_origin,
                    position,
                    field_origin,
                    constructor,
                    self.defining_function_id,
                )?;
                fields.push(ConstructorField::StaticWorker {
                    binding,
                    field_origin,
                    recognition,
                });
                continue;
            }
            let occurrence = self.child_occurrence(static_origin, position, arg)?;
            match self.lower_expr(builder, occurrence, env)? {
                // The ordinary path collapses the whole template to the
                // backedge, which discards every field. Doing that here would
                // discard the worker silently, and what a worker transported
                // across a recursive CFG edge means is not ruled. Refusing is
                // the answer that cannot be wrong.
                LoweringOperand::Specialized(Lowered::RecursiveBackedge) => {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "StaticWorkerBinding",
                        "a constructor transporting a static worker field also reached a \
                         recursive CFG backedge argument, and collapsing the template to that \
                         backedge would discard the worker",
                    ));
                }
                LoweringOperand::Specialized(value) => {
                    fields.push(ConstructorField::specialized(value));
                }
                // The refusal that keeps this template off the carrier. A
                // carried sibling is what sends the ordinary path into
                // `transfer_constructor_operands`, and that allocates before it
                // stores. Refusing here is *before the first allocation*.
                LoweringOperand::Carried(_) => {
                    return Err(unsupported(LoweringCause::Fragment,
                        "StaticWorkerBinding",
                        "a constructor transporting a static worker field cannot also carry a \
                         boundary word: the template has no runtime representation, so the \
                         runtime transfer its carried sibling requires is refused here, ahead \
                         of any allocation",
                    ));
                }
                LoweringOperand::Residual(_) => return Err(unsupported(LoweringCause::Fragment,
                    "StaticWorkerBinding",
                    "a private residual cannot be stored beside a static worker template",
                )),
            }
        }
        Ok(Lowered::Constructor {
            constructor: constructor.into(),
            synthesized_identity: Some(
                self.static_transition_plan
                    .constructor_symbol_identity(static_origin)?,
            ),
            occurrence: Some(self.static_transition_plan.source_aggregate_occurrence_in_body(self.body_raw_owner,
                static_origin,
                PlannedAggregateShape::Constructor,
            )?),
            args: fields,
        })
    }

    /// Resolve the residual suffix at its interned specialization's creation
    /// Construct. Worker values are the literal closure's already-evaluated
    /// captures; missing context captures use only this emitter's finalized
    /// direct-emission claim, never the generated context's future ABI run.
    fn recursive_residual_checked_ih_fields(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        parent: StaticOriginId,
        position: usize,
        emission_env: Option<&[LoweringEnvironmentBinding]>,
        disposition: &RecursiveResidualDisposition,
        child_origin: StaticOriginId,
        seat: StaticOriginId,
    ) -> Result<Vec<(RecursiveCarrierRole, CarriedBoundaryWord)>, CraneliftBackendError> {
        let owner = self.defining_emission_owner.ok_or_else(|| unsupported(LoweringCause::PlannerInvariant,
            "RecursiveResidual", "a checked-IH store has no emission owner",
        ))?;
        if owner != disposition.owner {
            return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a checked-IH store has a foreign emission owner"));
        }
        let env = emission_env.ok_or_else(|| unsupported(LoweringCause::PlannerInvariant,
            "RecursiveResidual", "a checked-IH store has no selected case environment",
        ))?;
        let unit = self.static_transition_plan.continuation_units()?.into_iter()
            .find(|unit| unit.id() == disposition.specialization)
            .ok_or_else(|| unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a checked-IH store has no unit"))?;
        let context = self.static_transition_plan.continuation_contexts()?.into_iter()
            .find(|context| context.id() == disposition.context)
            .ok_or_else(|| unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a checked-IH store has no context"))?;
        let slot = self.static_transition_plan
            .recursive_carrier_for_specialization(disposition.specialization)?
            .ok_or_else(|| unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a checked-IH store has no issued slot"))?;
        let variant = slot.variant(disposition.specialization)?;
        let edge = slot.edge(disposition.specialization,
            RecursiveCarrierStoreKind::CheckedIhForce, parent, owner)?;
        if !matches!(edge.child, RecursiveCarrierChild::CheckedIhForceChild { origin, .. }
            if origin == child_origin)
            || disposition.record.is_none()
            || unit.worker_closure_origin() != seat
            || context.enclosing_specialization() != unit.id()
        {
            return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a checked-IH store changed its issued source schema"));
        }
        let frame = self.retained_body_occurrence(unit.continuation_origin())?;
        let RuntimeExpr::ComputationalMatch { cases, .. } = frame.expr else {
            return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a checked-IH store has no computational case"));
        };
        let case = cases.get(unit.producer_alternative() as usize).ok_or_else(|| unsupported(LoweringCause::PlannerInvariant,
            "RecursiveResidual", "a checked-IH store names a missing selected case",
        ))?;
        let claims = context.captures()?;
        let run = super::units::continuation_case_binder_run(
            case.argument_binders, &case.recursive_positions, unit.recursive_position(),
            &unit.ordinary_envelope()?, claims.len(),
        )?;
        if run.len() != env.len() || position as u32 != disposition.position {
            return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a checked-IH store's case environment changed"));
        }
        let mut worker = None;
        let mut inputs = vec![None; claims.len()];
        for (index, source) in run.into_iter().enumerate() {
            match source {
                super::units::ContinuationCaseBinderSource::InductionHypothesis => {
                    let LoweringEnvironmentBinding::StaticWorker(bound) = &env[index] else {
                        return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a checked-IH store's IH is not a static worker"));
                    };
                    if worker.replace(bound.clone()).is_some() {
                        return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a checked-IH store has two worker bindings"));
                    }
                }
                super::units::ContinuationCaseBinderSource::ContinuationInput(ordinal) => {
                    let LoweringEnvironmentBinding::Value(value) = &env[index] else {
                        return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a checked-IH store's input is not a value"));
                    };
                    let entry = inputs.get_mut(ordinal).ok_or_else(|| unsupported(LoweringCause::PlannerInvariant,
                        "RecursiveResidual", "a checked-IH input ordinal is outside its issued run",
                    ))?;
                    if entry.replace(value.clone()).is_some() {
                        return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a checked-IH input is bound twice"));
                    }
                }
                _ => {}
            }
        }
        let worker = worker.ok_or_else(|| unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a checked-IH store has no IH binding"))?;
        if worker.closure_origin != seat || worker.captures.len() != unit.worker_capture_count() {
            return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a checked-IH store's worker disagrees with its minting record"));
        }
        let mut operands = Vec::with_capacity(variant.roles.len().saturating_sub(1));
        if let Some(label) = variant.label {
            operands.push((RecursiveCarrierRole::Label,
                LoweringOperand::Specialized(Lowered::Int {
                    value: builder.ins().iconst(types::I64, i64::from(label)),
                    known: Some(i64::from(label)),
                })));
        }
        for (ordinal, value) in worker.captures.into_iter().enumerate() {
            let role = RecursiveCarrierRole::WorkerCapture {
                seat, ordinal: u32::try_from(ordinal).map_err(|_| unsupported(LoweringCause::PlannerInvariant,
                    "RecursiveResidual", "a checked-IH worker ordinal exceeds its ABI",
                ))?,
            };
            variant.role_index(role)?;
            operands.push((role, value));
        }
        for (ordinal, input) in claims.iter().enumerate() {
            if input.ordinal as usize != ordinal {
                return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "checked-IH context claims are out of order"));
            }
            let role = RecursiveCarrierRole::ContinuationInput { ordinal: input.ordinal };
            variant.role_index(role)?;
            let value = inputs[ordinal].take().ok_or_else(|| unsupported(LoweringCause::PlannerInvariant,
                "RecursiveResidual", "a checked-IH context input has no selected case source",
            ))?;
            operands.push((role, value));
        }
        for (_, operand) in &operands {
            let specialized = match operand {
                LoweringOperand::Specialized(value) => Some(value),
                LoweringOperand::Residual(_) => None,
                LoweringOperand::Carried(_) => None,
            };
            if let Some(value) = specialized {
                if value.contains_boundary_closure_environment()? {
                    self.represented_boundary_admissibility(value)?;
                } else {
                    value.boundary_transfer_admissibility()?;
                }
                self.source_aggregate_preflight(value)?;
            }
        }
        operands.into_iter().map(|(role, operand)| {
            let word = match operand {
                LoweringOperand::Carried(word) => word,
                // W/C fields are ordinary values in I-0, not nested R slots.
                LoweringOperand::Residual(residual) =>
                    self.decode_residual_child(builder, residual)?,
                LoweringOperand::Specialized(value) =>
                    self.transfer_into_carrier(builder, child_origin, &value)?,
            };
            Ok((role, word))
        }).collect()
    }

    fn recursive_residual_creation_fields(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        parent: StaticOriginId,
        position: usize,
        child: &LoweringOperand,
        emission_env: Option<&[LoweringEnvironmentBinding]>,
        disposition: &RecursiveResidualDisposition,
    ) -> Result<Vec<(RecursiveCarrierRole, CarriedBoundaryWord)>, CraneliftBackendError> {
        if let RecursiveResidualChildKind::CheckedIhForce { child: child_origin, seat, .. } = disposition.child {
            if self.static_transition_plan.child_static_origin(parent, position)? != child_origin {
                return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a checked-IH store has a foreign child occurrence"));
            }
            return self.recursive_residual_checked_ih_fields(
                builder, parent, position, emission_env, disposition, child_origin, seat,
            );
        }
        let LoweringOperand::Specialized(Lowered::Closure {
            captures, body, boundary_environment, worker, ..
        }) = child else {
            return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a creation-site residual has no literal lexical-closure capture run"));
        };
        if captures.len() != disposition.worker_captures as usize {
            return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "the creation site's literal worker captures disagree with the issued W run"));
        }
        let owner = self.defining_emission_owner.ok_or_else(|| {
            unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "the creation site has no active emission owner")
        })?;
        if owner != disposition.owner {
            return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "the creation site's emission owner differs from its interned specialization"));
        }
        let context = self.static_transition_plan.continuation_contexts()?.into_iter()
            .find(|view| view.id() == disposition.context)
            .ok_or_else(|| unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "the creation site has no declared generated context"))?;
        let unit = self.static_transition_plan.continuation_units()?.into_iter()
            .find(|view| view.id() == disposition.specialization)
            .ok_or_else(|| unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "the creation site has no interned specialization"))?;
        if context.enclosing_specialization() != unit.id()
            || unit.producer_construct_origin() != parent
            || unit.recursive_position() as usize != position
            || unit.emission_owner() != owner
            || unit.worker_body_origin() != *body
            || unit.worker_capturing_specialization() != *worker
        {
            return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "the context and its specialization disagree on the creation field"));
        }
        let claims = context.captures()?;
        if claims.len() != disposition.context_captures as usize {
            return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "the creation site's Capture run disagrees with its issued schema"));
        }
        let point = self.static_transition_plan.per_emitter_materializations().iter()
            .find(|point| point.specialization == disposition.specialization
                && point.producer_construct_origin == parent
                && point.recursive_position as usize == position
                && point.emission_origin == parent && point.owner == owner
                && point.kind == MaterializationKind::ConstructEmission)
            .cloned().ok_or_else(|| unsupported(LoweringCause::PlannerInvariant,
                "RecursiveResidual", "the creation-site residual has no per-emitter materialization",
            ))?;
        if point.captures.len() != captures.len() + claims.len() {
            return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "the creation-site materialization has an incomplete capture run"));
        }
        let slot = self.static_transition_plan
            .recursive_carrier_for_specialization(disposition.specialization)?
            .ok_or_else(|| unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "the creation writer has no issued slot"))?;
        let variant = slot.variant(disposition.specialization)?.clone();
        let edge = slot.edge(disposition.specialization, RecursiveCarrierStoreKind::ConstructEmission,
            parent, owner)?;
        let child_origin = self.static_transition_plan.child_static_origin(parent, position)?;
        if !matches!(edge.child, RecursiveCarrierChild::ConstructChild { origin, record }
                if origin == child_origin && Some(record) == *boundary_environment)
            || child_origin != unit.worker_closure_origin()
            || Some(variant.record) != disposition.record
        {
            return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "the literal Child disagrees with its governed construct edge"));
        }
        let env = emission_env.ok_or_else(|| unsupported(LoweringCause::PlannerInvariant,
            "RecursiveResidual", "the creation site did not retain the emitter's lexical environment",
        ))?;
        let mut operands = Vec::with_capacity(variant.roles.len() - 1);
        if let Some(label) = variant.label {
            let value = builder.ins().iconst(types::I64, i64::from(label));
            operands.push((RecursiveCarrierRole::Label,
                LoweringOperand::Specialized(Lowered::Int {
                    value, known: Some(i64::from(label)),
                })));
        }
        for (index, value) in captures.iter().enumerate() {
            let capture = &point.captures[index];
            let ordinal = u32::try_from(index).map_err(|_| unsupported(LoweringCause::PlannerInvariant,
                "RecursiveResidual", "a literal worker capture ordinal exceeds the carrier ABI",
            ))?;
            let role = RecursiveCarrierRole::WorkerCapture {
                seat: child_origin, ordinal,
            };
            // The already-lowered lexical closure supplies its own capture
            // operands. A generated owner's source-slot NoClaim is not used
            // as permission or as a way to reconstruct those operands.
            if capture.run != CaptureRun::Worker || capture.ordinal != ordinal {
                return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a literal worker capture is outside its issued role run"));
            }
            variant.role_index(role)?;
            operands.push((role, value.clone()));
        }
        for (index, input) in claims.iter().enumerate() {
            let capture = &point.captures[captures.len() + index];
            if capture.run != CaptureRun::Context || capture.ordinal != input.ordinal
                || capture.ordinal as usize != index || capture.source != Some(input.coordinate)
            {
                return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a creation-site Capture ordinal disagrees with its per-emitter source"));
            }
            let PerEmitterCaptureClaim::FinalizedFrame(claim) = &capture.claim else {
                return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a creation-site Capture has no finalized emitter-frame claim"));
            };
            let claim = *claim;
            let destination = self.resolve_direct_emission_claim(
                &input.requested_source_slot(),
                ContinuationAvailabilityViews {
                    direct_emission: Some(claim), context_capture: None,
                },
                owner,
                ContinuationDirectEmissionSeat {
                    producer_result_origin: unit.producer_result_origin(),
                    emission_origin: parent,
                },
            )?;
            #[cfg(feature = "px8-ds-test-support")]
            self.record_direct_emission_census("residual", claim, destination);
            let value = match destination {
                CheckedIhTransportInputDestination::LexicalEnvironment(slot) => env.get(slot as usize)
                    .ok_or_else(|| unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a creation-site lexical claim is outside the emitter environment"))?
                    .value_at("a creation-site residual Capture")?,
                CheckedIhTransportInputDestination::EntryFrame(slot) => {
                    operands.push((RecursiveCarrierRole::ContinuationInput { ordinal: input.ordinal },
                        self.function_local.defining_abi_operands.get(slot as usize)
                            .cloned().ok_or_else(|| unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a creation-site frame claim is outside its declared ABI run"))?));
                    continue;
                }
            };
            operands.push((RecursiveCarrierRole::ContinuationInput { ordinal: input.ordinal },
                value.clone()));
        }
        // All specialized children are screened before the first suffix word
        // is emitted, so a late non-transferable alias cannot partially build
        // an otherwise publishable private record.
        for (_, operand) in &operands {
            let specialized = match operand {
                LoweringOperand::Specialized(value) => Some(value),
                LoweringOperand::Residual(_) => None,
                LoweringOperand::Carried(_) => None,
            };
            if let Some(value) = specialized {
                if value.contains_boundary_closure_environment()? {
                    self.represented_boundary_admissibility(value)?;
                } else {
                    value.boundary_transfer_admissibility()?;
                }
                self.source_aggregate_preflight(value)?;
            }
        }
        let origin = self.static_transition_plan.child_static_origin(parent, position)?;
        operands.into_iter().map(|(role, operand)| {
            let word = match operand {
                LoweringOperand::Carried(word) => word,
                // Creation-site W/C roles hold the decoded ordinary Child.
                LoweringOperand::Residual(residual) =>
                    self.decode_residual_child(builder, residual)?,
                LoweringOperand::Specialized(value) => self.transfer_into_carrier(builder, origin, &value)?,
            };
            Ok((role, word))
        }).collect()
    }

    /// Whether the plan issued a construct-site store obligation for any field
    /// of this source constructor template under the current emission owner.
    /// It is the same question `emit_carrier_transfer` asks before refusing, so
    /// a template that answers yes is built here, where its emitter
    /// environment still exists, rather than refused later at transfer.
    pub(super) fn constructor_template_obligated(
        &self,
        template: &Lowered,
    ) -> Result<bool, CraneliftBackendError> {
        let Lowered::Constructor {
            synthesized_identity: Some(identity),
            occurrence: Some(occurrence),
            args,
            ..
        } = template
        else {
            return Ok(false);
        };
        for position in 0..args.len() {
            if self
                .static_transition_plan
                .slot_store_obligation(
                    self.defining_emission_owner,
                    *occurrence,
                    *identity,
                    position as u32,
                )?
                .is_some()
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Build one source constructor directly in the boundary carrier when at
    /// least one child has already crossed a generated-unit edge.
    ///
    /// The constructor identity and child origins still come exclusively from
    /// the static plan.  A carried child is stored unchanged; a specialized
    /// sibling crosses through the sole producer before both are joined in the
    /// same runtime node.
    pub(super) fn transfer_constructor_operands(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        origin: StaticOriginId,
        constructor: &str,
        args: &[LoweringOperand],
        emission_env: Option<&[LoweringEnvironmentBinding]>,
    ) -> Result<CarriedBoundaryWord, CraneliftBackendError> {
        if constructor == self.process_symbols.exit_failure
            && self.function_local.terminal_result_origins.contains(&origin)
        {
            if let [code] = args {
                match code {
                    LoweringOperand::Carried(code) => {
                        return self.transfer_carried_failure_exit_status(builder, *code);
                    }
                    LoweringOperand::Residual(residual) => {
                        let decoded = self.decode_residual_child(builder, *residual)?;
                        return self.transfer_carried_failure_exit_status(builder, decoded);
                    }
                    LoweringOperand::Specialized(_) => {}
                }
            }
        }
        let constructor_identity = self.static_transition_plan.constructor_symbol_identity(origin)?;
        let identity = constructor_identity.tag_abi_word()?;
        // ⛔ **This was an unconditional `PersistentGround`, and it is the
        // defect `D7`'s aggregate subclosure exists to remove.** Every carried
        // aggregate was allocated persistent regardless of its children, so a
        // constructor over an invocation-owned child became a persistent parent
        // naming storage that dies first — the dangling relation `store_field`
        // refuses, surfacing at runtime as `BOUNDARY_ERR_ESCAPE` rather than at
        // the producer that created it.
        let (occurrence, class) = self.aggregate_carrier_authority(
            origin,
            &Lowered::Constructor {
                constructor: RuntimeSymbol::from(constructor),
                synthesized_identity: None,
                occurrence: None,
                args: Vec::new(),
            },
            PlannedAggregateShape::Constructor,
        )?;
        // **`D2k-1b-i` — the whole-graph screen runs HERE, ahead of the
        // parent's allocation.** The store loop below transfers each
        // specialized child through `transfer_into_carrier`, which screens that
        // child; but by then this constructor is already allocated, so a child
        // refused there is refused *after* a partial publication. Screening
        // every specialized child up front is what makes "refuses before any
        // allocation" true of the whole tree rather than of its root — the same
        // reason `transfer_into_carrier` itself splits the walk from the
        // emission.
        //
        // This cannot refuse anything the store loop would have admitted:
        // both checks are pure, take no coordinate, and are exactly the two
        // `transfer_into_carrier` runs on the same value one step later. What
        // moves is *when*, and nothing else.
        for (position, argument) in args.iter().enumerate() {
            let specialized = match argument {
                LoweringOperand::Specialized(value) => Some(value),
                LoweringOperand::Residual(_) => None,
                LoweringOperand::Carried(_) => None,
            };
            if let Some(value) = specialized {
                // A specialized Vis with a raw lexical K has escaped its
                // response owner. Its K is a closure, but reporting only the
                // generic closure-transfer error hides the earlier ownership
                // violation. Other raw closures retain their ordinary refusal.
                if position == 1
                    && matches!(value, Lowered::Closure { .. } | Lowered::DeclarationClosure { .. })
                    && !value.contains_boundary_closure_environment()?
                    && self.function_local.static_response_owner.is_none()
                    && self.static_transition_plan.specialized_response_at_vis(origin)
                {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "StaticResponseDeferred",
                        "a deferred host response is compiler control and can only enter its exact response owner",
                    ));
                }
                if value.contains_boundary_closure_environment()? {
                    self.represented_boundary_admissibility(value)?;
                } else {
                    value.boundary_transfer_admissibility()?;
                }
                self.source_aggregate_preflight(value)?;
            }
        }
        // Preflight the complete residual suffix before allocating the parent.
        // The planner has already included its lane in the parent's meet.
        let owner = self.defining_emission_owner;
        enum IssuedCarrierStore {
            Residual(RecursiveResidualDisposition),
            Boxed(RecursiveCarrierBoxedStore),
        }
        let mut residual_fields = Vec::with_capacity(args.len());
        for position in 0..args.len() {
            // Every member of an issued slot must write R. Resolve its exact
            // sealed writer before parent allocation, not from the operand's
            // apparent class or the presence of a capture disposition.
            let store = self.static_transition_plan.slot_store_obligation(
                owner, occurrence, constructor_identity, position as u32,
            )?.map(|store| match store {
                RecursiveCarrierStore::Residual(disposition) =>
                    IssuedCarrierStore::Residual(disposition.clone()),
                RecursiveCarrierStore::Boxed(boxed) => IssuedCarrierStore::Boxed(boxed.clone()),
            });
            if store.is_some() && matches!(args[position], LoweringOperand::Residual(_)) {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "RecursiveResidual", "an issued residual slot received an already-residual operand",
                ));
            }
            let issued = match store {
                Some(IssuedCarrierStore::Residual(disposition)) => {
                    let record = disposition.record.ok_or_else(|| unsupported(LoweringCause::PlannerInvariant,
                        "RecursiveResidual", "the creation-site residual has no governed private Record",
                    ))?;
                    let fields = self.recursive_residual_creation_fields(
                        builder, origin, position, &args[position], emission_env, &disposition,
                    )?;
                    let slot = self.static_transition_plan
                        .recursive_carrier_for_specialization(disposition.specialization)?
                        .ok_or_else(|| unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a residual writer lost its issued slot"))?;
                    let variant = slot.variant(disposition.specialization)?.clone();
                    if variant.schema != RecursiveCarrierMemberSchema::Residual
                        || (disposition.child == RecursiveResidualChildKind::LexicalClosure
                            && variant.record != record)
                        || fields.len() + 1 != variant.roles.len()
                        || fields.len() + 1 != disposition.field_count() {
                        return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "the creation-site record changed after issuance"));
                    }
                    Some((record, fields, variant, RecursiveCarrierSlotKey::of(slot)))
                }
                Some(IssuedCarrierStore::Boxed(boxed)) => {
                    let record = boxed.record.ok_or_else(|| unsupported(LoweringCause::PlannerInvariant,
                        "RecursiveResidual", "the boxed creation site has no governed private Record",
                    ))?;
                    let slot = self.static_transition_plan
                        .recursive_carrier_for_specialization(boxed.specialization)?
                        .ok_or_else(|| unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a boxed writer lost its issued slot"))?;
                    let variant = slot.variant(boxed.specialization)?.clone();
                    let edge = slot.edge(boxed.specialization, RecursiveCarrierStoreKind::ConstructEmission,
                        origin, owner.ok_or_else(|| unsupported(LoweringCause::PlannerInvariant,
                            "RecursiveResidual", "a boxed writer lost its emission owner",
                        ))?)?;
                    let child_origin = self.static_transition_plan.child_static_origin(origin, position)?;
                    let LoweringOperand::Specialized(Lowered::Closure {
                        boundary_environment: Some(child_record), ..
                    }) = &args[position] else {
                        return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a boxed writer has no ordinary constructor Child"));
                    };
                    if variant.schema != RecursiveCarrierMemberSchema::Boxed
                        || variant.record != record || variant.label != Some(boxed.label)
                        || variant.roles != [RecursiveCarrierRole::Child, RecursiveCarrierRole::Label]
                        || !matches!(edge.child, RecursiveCarrierChild::ConstructChild { origin, record }
                            if origin == child_origin && record == *child_record) {
                        return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a boxed writer changed its issued Child or variant"));
                    }
                    let slot_key = RecursiveCarrierSlotKey::of(slot);
                    let label = i64::from(boxed.label);
                    let label_value = builder.ins().iconst(types::I64, label);
                    let label_word = self.transfer_into_carrier(builder, child_origin,
                        &Lowered::Int { value: label_value, known: Some(label) })?;
                    Some((record, vec![(RecursiveCarrierRole::Label, label_word)],
                        variant, slot_key))
                }
                None => None,
            };
            residual_fields.push(issued);
        }
        // An unissued constructor field is an ordinary K destination. Decode
        // every arriving R before the parent exists, preserving whole-tree
        // preflight even when the last argument requires the conversion.
        let mut decoded = vec![None; args.len()];
        for (position, argument) in args.iter().enumerate() {
            if let LoweringOperand::Residual(residual) = argument {
                debug_assert!(residual_fields[position].is_none());
                #[cfg(any(test, feature = "px8-ds-test-support"))]
                record_site_a_residual_none_arrival(origin);
                decoded[position] = Some(self.decode_residual_child(builder, *residual)?);
            }
        }
        let word = self.emit_checked_aggregate_alloc(
            builder,
            GovernedAllocationSite::CarriedConstructor,
            occurrence,
            PlannedAggregateShape::Constructor,
            class,
            args.len(),
        )?;
        self.emit_carrier_store_tag_id(builder, word, identity)?;
        for (position, argument) in args.iter().enumerate() {
            let child_origin = self
                .static_transition_plan
                .child_static_origin(origin, position)?;
            let child = match argument {
                LoweringOperand::Carried(child) => *child,
                LoweringOperand::Specialized(value) => {
                    if value.contains_boundary_closure_environment()? {
                        self.transfer_represented_boundary_value(builder, child_origin, value)?
                    } else {
                        self.transfer_into_carrier(builder, child_origin, value)?
                    }
                }
                LoweringOperand::Residual(_) => decoded[position]
                    .expect("residual operands were decoded before allocation"),
            };
            if let Some((record, fields, variant, slot_key)) = &residual_fields[position] {
                if fields.len() + 1 != variant.roles.len() {
                    return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a construct carrier writer changed its issued variant"));
                }
                let mut assigned = vec![None; variant.roles.len()];
                assigned[variant.role_index(RecursiveCarrierRole::Child)?] = Some(child);
                for (role, word) in fields {
                    let index = variant.role_index(*role)?;
                    if assigned[index].replace(*word).is_some() {
                        return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a construct carrier role was supplied twice"));
                    }
                }
                if assigned.iter().any(Option::is_none) {
                    return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a construct carrier role has no operand"));
                }
                let wrapped = self.emit_checked_aggregate_alloc(
                    builder, GovernedAllocationSite::CarriedConstructor,
                    *record, PlannedAggregateShape::Record, BoundaryClass::Record,
                    assigned.len(),
                )?;
                self.emit_carrier_store_tag_id(builder, wrapped, 1)?;
                for (index, word) in assigned.into_iter().enumerate() {
                    self.emit_carrier_store_field(builder, wrapped, index,
                        word.expect("construct carrier roles were checked complete"))?;
                }
                let residual = CarriedResidualWord::issue(wrapped.word, *slot_key);
                self.store_residual_field_passthrough(builder, word, position, residual)?;
            } else {
                self.emit_carrier_store_field(builder, word, position, child)?;
            }
        }
        self.register_generated_constructor_authority(constructor_identity, word)?;
        Ok(word)
    }

    /// Preserve the established process-exit mapping when the failure code
    /// crosses a unit edge before its enclosing constructor is lowered.
    ///
    /// Every valid native exit code is inside the immediate-Int domain. A
    /// non-immediate Int is therefore invalid without decoding its magnitude;
    /// the immediate arm reads the scalar through the carrier ABI and applies
    /// the same `0 -> 1`, `1..=255 -> self`, otherwise `-3` mapping used by
    /// `emit_process_exit_status`.
    pub(super) fn transfer_carried_failure_exit_status(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        code: CarriedBoundaryWord,
    ) -> Result<CarriedBoundaryWord, CraneliftBackendError> {
        let tag = builder
            .ins()
            .band_imm(code.word, crate::boundary_value::BOUNDARY_TAG_MASK as i64);
        let immediate = builder.ins().icmp_imm(
            cranelift_codegen::ir::condcodes::IntCC::Equal,
            tag,
            BoundaryTag::ImmediateInt as i64,
        );
        let immediate_block = builder.create_block();
        let invalid_block = builder.create_block();
        let merge = builder.create_block();
        builder.append_block_param(merge, types::I64);
        builder
            .ins()
            .brif(immediate, immediate_block, &[], invalid_block, &[]);

        builder.switch_to_block(immediate_block);
        let value = self.emit_carrier_scalar(builder, code)?;
        let zero = builder.ins().iconst(types::I64, 0);
        let one = builder.ins().iconst(types::I64, 1);
        let malformed = builder.ins().iconst(types::I64, -3);
        let positive = builder.ins().icmp(
            cranelift_codegen::ir::condcodes::IntCC::UnsignedGreaterThan,
            value,
            zero,
        );
        let within_max = builder.ins().icmp_imm(
            cranelift_codegen::ir::condcodes::IntCC::UnsignedLessThanOrEqual,
            value,
            255,
        );
        let valid = builder.ins().band(positive, within_max);
        let nonzero = builder.ins().select(valid, value, malformed);
        let is_zero =
            builder
                .ins()
                .icmp(cranelift_codegen::ir::condcodes::IntCC::Equal, value, zero);
        let status = builder.ins().select(is_zero, one, nonzero);
        builder.ins().jump(merge, &[status.into()]);

        builder.switch_to_block(invalid_block);
        let malformed = builder.ins().iconst(types::I64, -3);
        builder.ins().jump(merge, &[malformed.into()]);

        builder.switch_to_block(merge);
        let status = self.return_exit_sentinel(builder, builder.block_params(merge)[0])?;
        self.emit_carrier_immediate(builder, BoundaryTag::ImmediateExitStatus, status)
    }




    /// Emit the declared call that evaluates one computational recursive
    /// position on the functionized path.
    ///
    /// Keeping this as a distinct operation makes the S1 boundary mechanical:
    /// a recursive position cannot accidentally return to source-body
    /// re-lowering without bypassing the one operation that emits its call.
    /// **`RT-CONTSRC-PRODUCER-LOCAL` `D8d` — the one target-derived environment
    /// binding, at the selected recursive source-order position.**
    ///
    /// `None` for every nonrecursive position, and for a recursive position the
    /// planner issued no [`ComposedCallTarget`] for. ⛔ That second `None` is
    /// the **ordinary non-specialized path**, not a gap: it is the same shape
    /// `continuation_call_binding_for` already uses, where no binding means the
    /// producer keeps its existing route untouched. The entire pre-`D5a`
    /// population lives there.
    ///
    /// ⛔ The selector is the exact `D8a` five-field one, and every field is
    /// supplied from a fact this seat already holds: the defining unit's
    /// emission owner, the deferred constructor's own occurrence, the active
    /// computational frame's origin, the selected case index, and this position.
    /// Nothing is derived from the lowered value's shape, from arity, or from
    /// which of the two targets exists.
    ///
    /// ## What comes from where, and why it is split that way
    ///
    /// | fact | source |
    /// |---|---|
    /// | closure occurrence, raw body, declared arity, capture **count** | the planner-issued target |
    /// | capture **operands** | the lowered closure at this position |
    ///
    /// ⭐ That split is the established `D6a` idiom, not a compromise. Identity
    /// and shape are planner facts and lowering may not re-derive them; the
    /// operands are runtime values that only this frame holds, and the planner
    /// carries provenance for them rather than the values themselves. The
    /// constructor then re-checks the two against each other, so a divergence
    /// refuses rather than silently binding a short capture run.
    ///
    /// ⛔ The route is [`StaticWorkerCallRoute::RawWorker`], fixed by `D6a`'s
    /// law that a selected recursive argument takes the raw worker
    /// unconditionally. It is **not selected** here — nothing reads route
    /// eligibility to decide it, which would be the route-selected emission this
    /// checkpoint excludes.
    ///
    /// Fails closed when the planner names a target and the lowered value at
    /// that position is not a closure: the planner's provenance says it is one,
    /// so a disagreement is two authorities differing about the same source
    /// position, and binding either answer would pick a winner.
    fn composed_recursive_argument_binding(
        &self,
        case: &crate::RuntimeComputationalMatchCase,
        construct_origin: StaticOriginId,
        frame_origin: StaticOriginId,
        alternative: usize,
        position: usize,
        lowered: &Lowered,
    ) -> Result<Option<StaticWorkerBinding>, CraneliftBackendError> {
        if !case.recursive_positions.contains(&position) {
            return Ok(None);
        }
        // No defining owner means no unit-definition pass is open, so there is
        // no owner to key the selector on. The producer keeps its existing
        // route, as it does when the claim ledger is absent.
        #[cfg(test)]
        d8d_record_site();
        let Some(emission_owner) = self.defining_emission_owner else {
            return Ok(None);
        };
        let alternative = u32::try_from(alternative).map_err(|_| {
            unsupported(LoweringCause::Capacity, "ComputationalMatch", "case index exceeds addressable range")
        })?;
        let recursive_position = u32::try_from(position).map_err(|_| {
            unsupported(LoweringCause::Capacity,
                "ComputationalMatch",
                "recursive position exceeds addressable range",
            )
        })?;

        let selector = (
            emission_owner,
            construct_origin,
            frame_origin,
            alternative,
            recursive_position,
        );
        let Some(target) = self
            .static_transition_plan
            .composed_call_targets()?
            .into_iter()
            .find(|target| target.selector() == selector)
        else {
            return Ok(None);
        };

        let Lowered::Closure { captures, worker, .. } = lowered else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ComputationalMatch",
                format!(
                    "the planner issued a composed-call target at recursive position \
                     {position}, whose provenance names a closure occurrence, but this frame \
                     lowered {} there; two authorities disagree about one source position and \
                     binding either would be choosing between them",
                    lowered_value_kind(lowered)
                ),
            ));
        };

        // The binding below routes to the raw worker.
        Self::refuse_unrouted_closure_worker(*worker)?;
        #[cfg(test)]
        d8d_record_binding();
        let worker = target.worker();
        self.construct_static_worker_binding(
            worker.closure_origin(),
            worker.body_origin(),
            worker.declared_arity(),
            worker.captures().len(),
            captures.clone(),
            StaticWorkerCallRoute::RawWorker,
            // ⭐ `D8i` — the transported authority, taken from `D8h`'s pairing
            // on this exact target and carried unchanged. ⛔ Not resolved again
            // here: the target already carries the identity its own five-field
            // coordinate selects, and a second lookup would be a second
            // authority for one fact.
            ContinuationDischarge::ComposedSourceContinuation(target.call_identity().clone()),
        )
        .map(Some)
    }

    /// **`RT-CONTSRC-PRODUCER-LOCAL` `D8j` — CLAIM one composed discharge.**
    ///
    /// Reached from `D8e`'s two source-machine static-worker completions and
    /// from nowhere else. By the time it runs, the raw-worker call has been
    /// emitted by the shared route-selected emitter and its result is in hand
    /// under the control the seat was entered with.
    ///
    /// ⛔ **Installing the binding, beginning the argument run, or seeing a
    /// worker-shaped value is not discharge, and none of those reaches here.**
    /// The two callers are the completions, after the emitter.
    ///
    /// ⭐ This performs verifications 1 and 2 — the ones whose evidence exists
    /// now — and records the rest for the finished CLIF. Verifications 3, 4 and
    /// 5 need the instruction stream, which does not exist until the function
    /// is finalized; claiming them here would mean asserting facts about
    /// instructions nobody has read.
    pub(super) fn claim_composed_discharge(
        &mut self,
        worker: &StaticWorkerBinding,
        emission: StaticWorkerEmission,
        result: &LoweringOperand,
        source_control_before: usize,
    ) -> Result<(), CraneliftBackendError> {
        // Whether a composed obligation is owed at all is the BINDING's own
        // statement, read from the facet `D8i` transports.
        //
        // ⛔ The test switch below forces the attempt on an ordinary binding.
        // That population is unreachable in production -- an ordinary binding
        // owes nothing and this arm is not entered for one -- but it is
        // reachable by a defect, which is what separates this guard from the
        // owner-collision refusal `D8b` deleted: that one's population the
        // planner proved impossible, and no switch could instantiate it.
        // ⛔ Under the switch the binding itself is replaced by an ORDINARY
        // clone of the very binding that was about to discharge -- same
        // closure, body, arity, captures and route, direct facet. That is what
        // makes the refusal below attributable to the facet and to nothing
        // else. ⭐ The composed arm cannot be built here even to undo it: it
        // needs a planner-issued identity.
        #[cfg(test)]
        let ordinary_clone;
        #[cfg(test)]
        let worker = if d8j_mutation() == D8jMutation::DischargeFromOrdinaryBinding {
            ordinary_clone = StaticWorkerBinding {
                discharge: ContinuationDischarge::DirectSpecializationCall,
                ..worker.clone()
            };
            &ordinary_clone
        } else {
            worker
        };
        #[cfg(test)]
        let attempt = matches!(
            worker.discharge,
            ContinuationDischarge::ComposedSourceContinuation(_)
        ) || d8j_mutation() == D8jMutation::DischargeFromOrdinaryBinding;
        #[cfg(not(test))]
        let attempt = matches!(
            worker.discharge,
            ContinuationDischarge::ComposedSourceContinuation(_)
        );
        if !attempt {
            return Ok(());
        }
        // ⭐ The authority is obtained THROUGH the accessor, which is what makes
        // an ordinary binding refuse here rather than silently discharge
        // nothing.
        let identity = worker.composed_continuation_authority()?.clone();
        // `D8o` correction 4 — the EMITTER BODY, recorded at the real composed
        // claim seam from the live ambient fields plus the Function being
        // defined. ⛔ Never inferred from `identity.emission_owner()`: that is
        // the field the owner guard below validates, so reading it here would
        // make the population question answer itself.
        #[cfg(test)]
        crate::cranelift_backend::lowering::record_d8o_composed_claim_body(
            self.defining_function_id,
            self.defining_emission_owner,
        );

        // `D8j` verification 1 -- the identity came from the exact paired
        // planner target.
        //
        // ⛔ Resolved by finding the target whose OWN pairing is this identity,
        // then holding that target's worker provenance against the binding.
        // Searching by body origin or by the binding's shape would be the
        // reconstruction `D8h` forbids, and would also answer for the wrong
        // layer wherever two layers share a body.
        let targets = self.static_transition_plan.composed_call_targets()?;
        #[cfg(test)]
        let identity = match d8j_mutation() {
            // A different EXACT identity, taken from the population -- the
            // shape a same-symbol shortcut would produce. ⛔ Not fabricated:
            // nothing outside planning can build one.
            D8jMutation::SubstituteAnotherExactIdentity => targets
                .iter()
                .map(|target| target.call_identity().clone())
                .find(|candidate| *candidate != identity)
                .unwrap_or(identity),
            _ => identity,
        };
        let mut paired = None;
        for target in &targets {
            if *target.call_identity() == identity {
                if paired.is_some() {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ContinuationDischarge",
                        "two composed-call targets carry one causal identity, so a discharge \
                         cannot say which coordinate it answers for",
                    ));
                }
                paired = Some(target);
            }
        }
        let paired = paired.ok_or_else(|| {
            unsupported(LoweringCause::PlannerInvariant,
                "ContinuationDischarge",
                "a composed discharge presents a causal identity no composed-call target is \
                 paired with, so the authority did not come from the planner target this \
                 consumption is standing in for",
            )
        })?;
        let declared_operands = paired
            .worker()
            .captures()
            .len()
            .checked_add(paired.worker().declared_arity() as usize)
            .ok_or_else(|| {
                unsupported(LoweringCause::Capacity,
                    "ContinuationDischarge",
                    "declared operand run exceeds range",
                )
            })?;
        if paired.worker().body_origin() != worker.body_origin
            || paired.worker().declared_arity() != worker.declared_arity
            || paired.worker().captures().len() != worker.captures.len()
        {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ContinuationDischarge",
                format!(
                    "a composed discharge's paired target names worker body {:?} with arity {} \
                     and {} captures, but the binding being consumed names {:?} with arity {} \
                     and {} captures; the authority and the callee come from different targets",
                    paired.worker().body_origin(),
                    paired.worker().declared_arity(),
                    paired.worker().captures().len(),
                    worker.body_origin,
                    worker.declared_arity,
                    worker.captures.len()
                ),
            ));
        }

        // `D8j` verification 2 -- the CLAIMING function is the identity's own
        // emission owner.
        //
        // ⛔ Independent of `D8i`'s construction-time guard, and deliberately
        // re-derived: that one asked whether the binding could be BUILT here,
        // this asks whether this function may ANSWER with it. A binding can
        // legitimately be constructed in one pass and, were it ever to travel,
        // consumed in another.
        #[cfg(test)]
        let claiming = match d8j_mutation() {
            D8jMutation::WrongClaimingOwner => None,
            _ => self.defining_emission_owner,
        };
        #[cfg(not(test))]
        let claiming = self.defining_emission_owner;
        if claiming != Some(identity.emission_owner()) {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ContinuationDischarge",
                format!(
                    "a composed discharge claims a causal call owned by {:?}, but the function \
                     making the claim is {claiming:?}; only the emitting owner may answer for \
                     its own causal call",
                    identity.emission_owner()
                ),
            ));
        }

        // Admission. The pending claim is read before verification, by
        // residual clearing and by `continuation_candidate_is_consumed`, so it
        // may exist only in a pass that verifies it before publication. Ahead
        // of the test-only suppression below, so no switch can bypass it.
        if !self.function_local.verifies_recorded_discharges {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ContinuationDischarge",
                "a composed discharge is claimed in a pass that does not verify recorded \
                 discharges before publication",
            ));
        }

        // Recorded for the finished CLIF. ⛔ Suppressible under test so that
        // "the call was emitted and nothing was discharged" is a state the row
        // can distinguish from a correct run.
        #[cfg(test)]
        if d8j_mutation() == D8jMutation::SuppressDischargeAfterRealCall {
            return Ok(());
        }
        let inst = emission.inst;
        // `D3` — the composed claim is RECORDED here, during lowering, and
        // PROMOTED only after finished-CLIF verification. The gap between those
        // two is the window mutations 2 and 3 exploit from opposite ends, so
        // the recording itself is an ordered observation.
        #[cfg(test)]
        super::units::d3_record(super::units::D3Event::ComposedRecorded {
            identity: identity.clone(),
        });
        self.function_local
            .pending_composed_discharges
            .push(PendingComposedDischarge {
                identity,
                inst,
                worker_body_origin: worker.body_origin,
                declared_operands,
                supplied_operands: emission.supplied_operands,
                result: match result {
                    LoweringOperand::Carried(word) => Some(word.word),
                    LoweringOperand::Specialized(_) => None,
                    LoweringOperand::Residual(_) => return Err(
                        CraneliftBackendError::ResidualRepresentationRequired {
                            site: "a composed discharge result without a declared R result slot",
                        },
                    ),
                },
                source_control: (source_control_before, self.live_source_continuations),
            });
        Ok(())
    }



    /// Resolve the declared body unit of a callable recursive position in the
    /// source form that owns the carried child, **within the already-selected
    /// constructor's bucket**.
    ///
    /// Structural-data recursive positions return `None`; they resume the
    /// eliminator directly and take no arguments. A lexical closure with
    /// captures also returns `None` because its carried value does not expose
    /// those capture operands to a generated call frame.
    ///
    /// ⭐⭐ **`RT-BRANCH-LOCAL-DECLARED-CALLABLE` `D1` — the branch-local cut.**
    /// Authority is resolved against the producer arms that construct
    /// `selected_constructor`, not against the whole source. Whole-source
    /// agreement was too coarse for a `Match` whose arms differ: on the
    /// `Ret`/`Vis` shape, `Ret` carries no recursive position and vetoed the
    /// resolution for the `Vis` case, which cannot observe a `Ret` child at
    /// all. ⛔ This is a partition, **not** a relaxation — every rule that
    /// applies inside the bucket is unchanged, and an empty bucket yields
    /// `None` rather than an unwitnessed unit.
    fn recursive_position_unit_body(
        &self,
        eliminator_origin: StaticOriginId,
        position: usize,
        selected_constructor: &RuntimeSymbol,
        pending_outer_frames: usize,
    ) -> Result<Option<RecursiveUnitBodySelection>, CraneliftBackendError> {
        #[cfg(any(test, feature = "px8-ds-test-support"))]
        record_branched_scrutinee_unit_body_entry();
        let eliminator = self.retained_body_occurrence(eliminator_origin)?;
        let RuntimeExpr::ComputationalMatch { scrutinee, cases, .. } = eliminator.expr else {
            return Err(backend_module(LoweringCause::PlannerInvariant,
                "recursive-position metadata names a non-computational eliminator".to_string(),
            ));
        };
        let scrutinee = self.child_occurrence(eliminator_origin, 0, scrutinee)?;
        let selected = self.resolve_recursive_unit_body(
            scrutinee.static_origin, position, selected_constructor,
        )?;
        if let Some(body) = selected {
            return Ok(Some(RecursiveUnitBodySelection::Exact(body)));
        }
        // A carried scrutinee is not a literal source Construct, so the
        // source-only fast path cannot name its lexical body. A planner-issued
        // slot declares R for every member of its exact flow, including any
        // Boxed members. An absent slot retains the ordinary Active descent.
        let case_index = cases.iter().position(|case| &case.constructor == selected_constructor)
            .ok_or_else(|| unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "the selected constructor is absent from its computational frame"))?;
        let identity = self.static_transition_plan.case_constructor_identity(eliminator_origin, case_index)?;
        let position = u32::try_from(position).map_err(|_| {
            unsupported(LoweringCause::Capacity, "RecursiveResidual", "a recursive position exceeds the planner's ABI")
        })?;
        let candidates = self.static_transition_plan.recursive_residual_candidates(
            eliminator_origin, identity, position,
        )?;
        let slot = self.static_transition_plan.recursive_carrier_slot(
            eliminator_origin, identity, position,
        )?;
        if let Some(slot) = slot {
            if slot.flow != candidates {
                return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "the gate's candidate flow changed after slot issuance"));
            }
        }
        // A residual may replace the Active descent only when the source
        // machine has no pending outer frame. Count both directly pending
        // frames and the pending tail carried by an Active frame at the call
        // site; issuance and the slot schemas are independent of this choice.
        if pending_outer_frames > 0 {
            return Ok(None);
        }
        match (slot, candidates.as_slice()) {
            (None, _) => Ok(None),
            (Some(slot), [candidate]) => {
                // A singleton issued slot has a wrapped member by the slot
                // issuer's rule; an unwrapped singleton cannot mint Boxed.
                if slot.variant(*candidate)?.schema != RecursiveCarrierMemberSchema::Residual {
                    return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a singleton residual gate has a boxed member"));
                }
                let body = self.static_transition_plan.continuation_units()?.into_iter()
                    .find(|unit| unit.id() == *candidate)
                    .ok_or_else(|| unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "the gate's sole candidate has no worker body"))?
                    .worker_body_origin();
                Ok(Some(RecursiveUnitBodySelection::ResidualExact {
                    body, pending_outer_frames,
                }))
            }
            (Some(slot), [_, _, ..]) => {
                for candidate in candidates {
                    slot.variant(candidate)?;
                }
                Ok(Some(RecursiveUnitBodySelection::Labelled {
                    eliminator: eliminator_origin, constructor: identity, position,
                    pending_outer_frames,
                }))
            }
            (Some(_), []) => Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "an issued slot has no gate candidates")),
        }
    }


    /// Guard the labelled sum at the gate before any recursive child is bound
    /// as a plain value. Each arm decodes its own W/M field count; no candidate
    /// can borrow another candidate's schema, and no label has a default body.
    fn guard_labelled_recursive_residual(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        residual: CarriedResidualWord,
        eliminator: StaticOriginId,
        constructor: ConstructorIdentity,
        position: u32,
    ) -> Result<(), CraneliftBackendError> {
        let slot = self.static_transition_plan.recursive_carrier_slot(
            eliminator, constructor, position,
        )?.ok_or_else(|| unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a labelled gate has no planner slot"))?;
        if slot.flow.len() < 2 || residual.slot() != RecursiveCarrierSlotKey::of(slot) {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "RecursiveResidual", "the labelled gate has no matching issued slot",
            ));
        }
        let _ = self.decode_residual_child(builder, residual)?;
        Ok(())
    }

    /// **`RT-CAPTURE-PROJECTION-GROW` `D3` — is every capture of this
    /// recursive-position closure supplied by a RESOLVABLE planner claim?**
    ///
    /// Lineage: this is the widening
    /// [`RT-CAPTURE-SUPPLY-DECLARED-INPUTS`]'s `D1` spec described — the gate
    /// condition moves from *captures empty* to *captures all
    /// planner-recoverable*. `D1`'s projection growth is what makes it
    /// satisfiable at all; before that, every capture-bearing closure was
    /// word-only and the predicate below was false for the whole population.
    ///
    /// ⛔ **STRICTLY-JUSTIFIED, FAIL-CLOSED, AND NEVER A RELAXATION.** A capture
    /// set is admitted only when the generated context owning this body declares
    /// a claim for EVERY capture and every one of those claims is resolvable —
    /// `availability.context_capture` present. A set with even one
    /// unrecoverable capture still refuses, exactly as before. Nothing here
    /// admits a capture the planner cannot supply, and nothing reads the carried
    /// word.
    ///
    /// ⛔ `context_capture` is the field `resolve_context_capture_claim`
    /// consumes; a `None` there is precisely the refusal this gate must respect
    /// rather than route around. `CurrentLexical` is deliberately NOT accepted
    /// as evidence: it locates a value in a semantic environment the capture
    /// consumer does not hold, which is why that consumer refuses it.
    fn recursive_position_captures_all_planner_recoverable(
        &self,
        body_origin: StaticOriginId,
        captures: usize,
    ) -> Result<bool, CraneliftBackendError> {
        let contexts = self.static_transition_plan.continuation_contexts()?;
        let mut owning = contexts
            .iter()
            .filter(|context| context.worker_body_origin() == body_origin);
        let Some(context) = owning.next() else {
            // No generated context owns this body, so there is no capture plan
            // to supply anything: refuse, as before.
            return Ok(false);
        };
        if owning.next().is_some() {
            // Two contexts for one body is an ambiguity this gate refuses rather
            // than resolving by taking the first.
            return Ok(false);
        }
        let claims = context.captures()?;
        if claims.len() != captures {
            // ⛔ Cardinality is part of the predicate, not a detail. A plan that
            // covers only some captures cannot supply the rest, and admitting on
            // a partial plan is exactly the unsound accept this gate exists to
            // prevent.
            return Ok(false);
        }
        // The same planner-issued field schema governs the construction,
        // composed gate and retarget. This selects the static body only after
        // the lexical Capture run's cardinality has matched its claims.
        if self.static_transition_plan.recursive_residual_for_worker_body(body_origin)? {
            return Ok(true);
        }
        Ok(claims
            .iter()
            .all(|claim| claim.availability.context_capture.is_some()))
    }

    fn resolve_recursive_unit_body(
        &self,
        source_origin: StaticOriginId,
        position: usize,
        selected_constructor: &RuntimeSymbol,
    ) -> Result<Option<StaticOriginId>, CraneliftBackendError> {
        let source = self.retained_body_occurrence(source_origin)?;
        let RuntimeExpr::Construct { constructor, args } = source.expr else {
            if let RuntimeExpr::Match { cases, .. } = source.expr {
                #[cfg(any(test, feature = "px8-ds-test-support"))]
                if BRANCHED_SCRUTINEE_UNIT_BODY_SKIP_MATCH_BRANCH_ENTRY.with(std::cell::Cell::get) {
                    return Ok(None);
                }
                #[cfg(any(test, feature = "px8-ds-test-support"))]
                record_branched_scrutinee_unit_body_match_branch_entered();
                let mut declared_units = Vec::with_capacity(cases.len());
                for (case_index, case) in cases.iter().enumerate() {
                    let body = self.case_body_occurrence(source_origin, case_index, &case.body)?;
                    #[cfg(any(test, feature = "px8-ds-test-support"))]
                    record_branched_scrutinee_unit_body_match_arm_walked();
                    if let RuntimeExpr::Construct { constructor, args } = body.expr {
                        // ⭐⭐ `D1` — THE BUCKET. An arm that constructs a
                        // different constructor cannot be the producer of the
                        // child this case is eliminating, so it is not evidence
                        // about this case's authority and does not veto it.
                        //
                        // ⛔ Skipping is sound only because the key is the
                        // constructor the arm CONSTRUCTS, not the constructor it
                        // matches on: if the scrutinee took this arm, the value
                        // is that other constructor and the selected case is
                        // never entered.
                        if constructor != selected_constructor {
                            continue;
                        }
                        // ⛔ Unchanged INSIDE the bucket — an arm that really
                        // does construct the selected constructor must carry the
                        // position (`RT-RECURSIVE-POSITION-ARM-ARITY`'s rule).
                        if recursive_position_construct_argument(args, position, true)?.is_none() {
                            return Ok(None);
                        }
                    }
                    let Some(unit) = self.resolve_recursive_unit_body(
                        body.static_origin,
                        position,
                        selected_constructor,
                    )?
                    else {
                        return Ok(None);
                    };
                    declared_units.push(unit);
                }
                return agreeing_recursive_body_unit(declared_units);
            }
            #[cfg(any(test, feature = "px8-ds-test-support"))]
            record_branched_scrutinee_unit_body_route1(source_origin, source.expr);
            return Ok(None);
        };
        // `D1` for a direct source. A literal Construct of another constructor
        // cannot produce the child the selected case eliminates, so that case
        // has no unit here: the Match arm's answer for an empty bucket, never a
        // projection of the other constructor's argument.
        if constructor != selected_constructor {
            return Ok(None);
        }
        let Some(argument) = recursive_position_construct_argument(args, position, false)? else {
            return Ok(None);
        };
        let argument = self.child_occurrence(source_origin, position, argument)?;
        match argument.expr {
            // ⭐ The zero-capture fast path, kept: nothing to claim, so the
            // widened predicate below is trivially true and this avoids asking
            // the planner about a body with no captures at all.
            RuntimeExpr::LexicalClosure { captures, body, .. } if captures.is_empty() => Ok(Some(
                self.child_occurrence(argument.static_origin, 0, body)?
                    .static_origin,
            )),
            // ⭐⭐ `RT-CAPTURE-PROJECTION-GROW` `D3` — captures all
            // planner-recoverable. See the predicate's own doc for the lineage
            // and the fail-closed posture; a set that is not fully recoverable
            // falls through to the refusing arm below, unchanged.
            RuntimeExpr::LexicalClosure { captures, body, .. }
                if {
                    let body_origin = self.child_occurrence(argument.static_origin, 0, body)?;
                    self.recursive_position_captures_all_planner_recoverable(
                        body_origin.static_origin,
                        captures.len(),
                    )?
                } =>
            {
                Ok(Some(
                    self.child_occurrence(argument.static_origin, 0, body)?
                        .static_origin,
                ))
            }
            RuntimeExpr::Closure { body, .. } => Ok(Some(
                self.child_occurrence(argument.static_origin, 0, body)?
                    .static_origin,
            )),
            RuntimeExpr::Value(_)
            | RuntimeExpr::Var(_)
            | RuntimeExpr::Let { .. }
            | RuntimeExpr::If { .. }
            | RuntimeExpr::PrimitiveCall { .. }
            | RuntimeExpr::Construct { .. }
            | RuntimeExpr::Match { .. }
            | RuntimeExpr::ComputationalMatch { .. }
            | RuntimeExpr::Record { .. }
            | RuntimeExpr::Project { .. }
            | RuntimeExpr::LexicalClosure { .. }
            | RuntimeExpr::DeclarationRef { .. }
            | RuntimeExpr::ImportedDeclarationRef { .. }
            | RuntimeExpr::Call { .. }
            | RuntimeExpr::Effect { .. }
            | RuntimeExpr::Trap(_)
            | RuntimeExpr::CheckedBracketFinalizer { .. }
            | RuntimeExpr::CheckedJoinSite { .. }
            | RuntimeExpr::CheckedSubcontinuationFrame { .. }
            | RuntimeExpr::CheckedRecursiveInvocation { .. }
            | RuntimeExpr::CheckedComputationalIHSlots { .. }
            | RuntimeExpr::CheckedComputationalIHInvocation { .. } => Ok(None),
        }
    }

    fn register_composed_return_ret_sink(
        &mut self,
        sink: ActiveCarriedComputationalRetSink,
    ) -> Result<(), CraneliftBackendError> {
        let mut matches = self
            .active_carried_computational_eliminations
            .iter_mut()
            .filter(|active| active.active_frame_origin == sink.active_frame_origin);
        let Some(active) = matches.next() else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ComposedReturnRetSink",
                "the strict Ret sink has no exact active carried frame",
            ));
        };
        if matches.next().is_some() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ComposedReturnRetSink",
                "the strict Ret sink has more than one exact active carried frame",
            ));
        }
        if active.ret_sink.is_some() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ComposedReturnRetSink",
                "the active carried frame received more than one strict Ret sink",
            ));
        }
        active.ret_sink = Some(sink);
        #[cfg(feature = "px8-ds-test-support")]
        record_composed_return_ret_sink_installation(
            self.defining_function_id,
            active.header,
            sink,
        );
        Ok(())
    }

    /// Resolve one strict `Ret` sink by its complete compiler-only coordinate.
    /// D1 records its installation-time validation through this function; D2
    /// reuses the same checks without double-counting that D1 observation.
    fn resolve_composed_return_ret_sink(
        &self,
        active_frame_origin: StaticOriginId,
        ret_case_body_origin: StaticOriginId,
        ret_input_field_position: u32,
        record_d1_lookup: bool,
    ) -> Result<Block, CraneliftBackendError> {
        let mut matches = self
            .active_carried_computational_eliminations
            .iter()
            .filter(|active| active.active_frame_origin == active_frame_origin);
        let Some(active) = matches.next() else {
            let message = if self.active_carried_computational_eliminations.is_empty() {
                "the strict Ret sink lookup has no active carried frame"
            } else {
                "the strict Ret sink lookup names a different active carried frame"
            };
            return Err(unsupported(LoweringCause::PlannerInvariant, "ComposedReturnRetSink", message));
        };
        if matches.next().is_some() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ComposedReturnRetSink",
                "the strict Ret sink lookup found more than one active carried frame",
            ));
        }
        let Some(sink) = active.ret_sink else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ComposedReturnRetSink",
                "the active carried frame has no installed strict Ret sink",
            ));
        };
        if sink.active_frame_origin != active_frame_origin {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ComposedReturnRetSink",
                "the installed strict Ret sink belongs to a different active frame",
            ));
        }
        if sink.ret_case_body_origin != ret_case_body_origin {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ComposedReturnRetSink",
                "the installed strict Ret sink belongs to a different Ret case body",
            ));
        }
        if sink.ret_input_field_position != ret_input_field_position {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ComposedReturnRetSink",
                "the installed strict Ret sink belongs to a different Ret input binder",
            ));
        }
        #[cfg(feature = "px8-ds-test-support")]
        if record_d1_lookup {
            record_composed_return_ret_sink_exact_lookup(
                self.defining_function_id,
                active.header,
                sink,
            );
        }
        Ok(sink.return_body)
    }

    /// Resolve one strict `Ret` sink by its complete compiler-only coordinate.
    /// This is the D1 seam only: the exact lookup validates the installed
    /// population, but no result or control edge consumes the returned block.
    pub(super) fn composed_return_ret_sink(
        &self,
        active_frame_origin: StaticOriginId,
        ret_case_body_origin: StaticOriginId,
        ret_input_field_position: u32,
    ) -> Result<Block, CraneliftBackendError> {
        self.resolve_composed_return_ret_sink(
            active_frame_origin,
            ret_case_body_origin,
            ret_input_field_position,
            true,
        )
    }

    fn finish_composed_return_forward_ret_authority(
        &self,
        proof: CheckedIhForwardRetPlanProof,
    ) -> Result<ComposedReturnForwardRetAuthority, CraneliftBackendError> {
        #[cfg(feature = "px8-ds-test-support")]
        let requested_field = if composed_return_forward_ret_authority_mutation()
            == ComposedReturnForwardRetAuthorityMutation::WrongSink
        {
            proof.ret_input_field_position().wrapping_add(1)
        } else {
            proof.ret_input_field_position()
        };
        #[cfg(not(feature = "px8-ds-test-support"))]
        let requested_field = proof.ret_input_field_position();
        let return_body = self
            .resolve_composed_return_ret_sink(
                proof.active_frame_origin(),
                proof.ret_case_body_origin(),
                requested_field,
                false,
            )
            .map_err(|error| {
                unsupported(LoweringCause::PlannerInvariant,
                    "ComposedReturnForwardRetAuthority",
                    format!(
                        "the selected forward Ret plan does not match the unique emission sink; \
                         plan=({:?}, {:?}, {}); active={:?}; cause={error:?}",
                        proof.active_frame_origin(),
                        proof.ret_case_body_origin(),
                        requested_field,
                        self.active_carried_computational_eliminations
                            .iter()
                            .map(|active| (
                                active.active_frame_origin,
                                active.ret_sink.map(|sink| (
                                    sink.ret_case_body_origin,
                                    sink.ret_input_field_position,
                                )),
                            ))
                            .collect::<Vec<_>>(),
                    ),
                )
            })?;
        if requested_field != proof.ret_input_field_position() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ComposedReturnForwardRetAuthority",
                "the selected forward Ret plan does not match the unique emission sink",
            ));
        }
        #[cfg(feature = "px8-ds-test-support")]
        record_composed_return_forward_ret_authority(&proof, format!("{return_body:?}"));
        Ok(ComposedReturnForwardRetAuthority {
            _plan: proof,
            return_body,
        })
    }

    /// Join one post-selection planner member proof to the unique function-local
    /// Ret sink. D3 consumes the resulting authority in the governed Tail
    /// producer-to-Ret route (`source.rs`): its `return_body` is the sole forward
    /// SSA edge target for the governed call's Trap-checked runtime Result. A
    /// non-governed current call never reaches this consumer -- the outcome is
    /// dropped there -- so the edge is gated on the governed projection.
    pub(super) fn composed_return_forward_ret_authority(
        &self,
        access: &CheckedIhGeneratedEntryAccess,
        transport: &CheckedIhEnvironmentTransport,
    ) -> Result<ComposedReturnForwardRetAuthorityOutcome, CraneliftBackendError> {
        let Some(proof) = self
            .static_transition_plan
            .checked_ih_forward_ret_plan_proof(access, transport)?
        else {
            return Ok(ComposedReturnForwardRetAuthorityOutcome::NonApplicable);
        };
        // A continuation a marked bracket settlement owns is consumed by that
        // settlement (evt_4t14zmba83hjm); keyed on the proof's exact identity.
        if let Some(settlement) = self
            .static_transition_plan
            .bracket_settlement_owning_continuation(proof.source_call_identity())?
        {
            return Ok(ComposedReturnForwardRetAuthorityOutcome::ConsumedBySettlement(
                proof, settlement,
            ));
        }
        #[cfg(feature = "px8-ds-test-support")]
        {
            let mutation = composed_return_forward_ret_authority_mutation();
            if mutation == ComposedReturnForwardRetAuthorityMutation::SuppressForInertness {
                return Ok(ComposedReturnForwardRetAuthorityOutcome::SuppressedForInertness);
            }
            if let ComposedReturnForwardRetAuthorityMutation::RemoveTailAuthorityAt(target) =
                mutation
            {
                if take_composed_return_forward_ret_population_mutation(
                    target,
                    proof.source_call_identity(),
                ) {
                    return Ok(ComposedReturnForwardRetAuthorityOutcome::MissingRequired);
                }
            }
            if let ComposedReturnForwardRetAuthorityMutation::DuplicateTailAuthorityAt(target) =
                mutation
            {
                if take_composed_return_forward_ret_population_mutation(
                    target,
                    proof.source_call_identity(),
                ) {
                    let first = self.finish_composed_return_forward_ret_authority(proof)?;
                    let duplicate_proof = self
                        .static_transition_plan
                        .checked_ih_forward_ret_plan_proof(access, transport)?
                        .ok_or_else(|| {
                            unsupported(LoweringCause::PlannerInvariant,
                                "ComposedReturnForwardRetAuthority",
                                "the duplicate-authority control lost its exact Tail plan",
                            )
                        })?;
                    let duplicate =
                        self.finish_composed_return_forward_ret_authority(duplicate_proof)?;
                    return Ok(ComposedReturnForwardRetAuthorityOutcome::Duplicated(
                        first, duplicate,
                    ));
                }
            }
        }
        let assessment = self.static_transition_plan
            .strict_ret_sink_assessment(proof.active_frame_origin())?
            .ok_or_else(|| unsupported(LoweringCause::PlannerInvariant,
                "ComposedReturnForwardRetAuthority",
                "a formed Tail plan has no logical Ret input assessment",
            ))?;
        if assessment.ret_case_body_origin != proof.ret_case_body_origin() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "ComposedReturnForwardRetAuthority",
                "the selected Tail plan disagrees with its assessed Ret body",
            ));
        }
        if assessment.status != StrictRetSinkStatus::Ready {
            #[cfg(feature = "px8-ds-test-support")]
            if std::env::var_os("KEN_RT_RET_BASE_CENSUS").is_some() {
                eprintln!(
                    "RT_BASE_CONSTRUCT thread={:?} frame={} status={:?}",
                    std::thread::current().name(),
                    proof.active_frame_origin().ticket_body_ordinal(),
                    assessment.status,
                );
            }
            return Ok(ComposedReturnForwardRetAuthorityOutcome::FormedBasePath(proof));
        }
        Ok(ComposedReturnForwardRetAuthorityOutcome::Formed(
            self.finish_composed_return_forward_ret_authority(proof)?,
        ))
    }

    fn install_and_validate_composed_return_ret_sink(
        &mut self,
        sink: ActiveCarriedComputationalRetSink,
    ) -> Result<(), CraneliftBackendError> {
        #[cfg(feature = "px8-ds-test-support")]
        {
            use ComposedReturnRetSinkMutation as Mutation;

            record_composed_return_ret_sink_mutation_application();
            let mutation = composed_return_ret_sink_mutation();
            if mutation == Mutation::SuppressForInertness {
                return Ok(());
            }
            if mutation != Mutation::Missing {
                self.register_composed_return_ret_sink(sink)?;
            }
            if mutation == Mutation::DuplicateInstallation {
                return self.register_composed_return_ret_sink(sink);
            }
            if mutation == Mutation::DuplicateActiveFrame {
                let duplicate = self
                    .active_carried_computational_eliminations
                    .iter()
                    .rev()
                    .find(|active| active.active_frame_origin == sink.active_frame_origin)
                    .cloned()
                    .expect("the sink was installed into one exact active frame");
                self.active_carried_computational_eliminations
                    .push(duplicate);
            }
            let active_frame_origin = if mutation == Mutation::WrongActiveFrame {
                sink.ret_case_body_origin
            } else {
                sink.active_frame_origin
            };
            let ret_case_body_origin = if mutation == Mutation::WrongRetBody {
                sink.active_frame_origin
            } else {
                sink.ret_case_body_origin
            };
            let ret_input_field_position = if mutation == Mutation::WrongBinder {
                sink.ret_input_field_position.wrapping_add(1)
            } else {
                sink.ret_input_field_position
            };
            self.composed_return_ret_sink(
                active_frame_origin,
                ret_case_body_origin,
                ret_input_field_position,
            )?;
            return Ok(());
        }

        #[cfg(not(feature = "px8-ds-test-support"))]
        {
            self.register_composed_return_ret_sink(sink)?;
            self.composed_return_ret_sink(
                sink.active_frame_origin,
                sink.ret_case_body_origin,
                sink.ret_input_field_position,
            )?;
            Ok(())
        }
    }

    /// ⭐⭐ **`D3` — `ComputationalMatch` eliminating a carried value.**
    ///
    /// Structurally the same three runtime questions as
    /// [`Self::lower_carried_match`] — identity, arity, positional child — over
    /// the same one authority. The differences are the computational frame's:
    /// the arity compared is `argument_binders`, the frame contributes its own
    /// environment, and a case may declare **recursive positions**.
    ///
    /// ## ⭐⭐ Recursive positions are BUILT here — `AC-C4`, on the Architect's
    /// ## single-field license
    ///
    /// A recursive position builds an *induction hypothesis* over the child at
    /// that position. Over a carried scrutinee that child is a **carried word**,
    /// so the IH's residual must hold one — which
    /// [`Lowered::ComputationalRecursorClosure::residual`] now does, as a
    /// `Box<LoweringOperand>`.
    ///
    /// ⚠ **This function previously refused recursive positions and named the
    /// fork for the Architect. That refusal was SCAFFOLD, and the ruling
    /// rejected the branch it was holding open** — *"the recursive-position
    /// refusal is not an acceptable `C1` residual."* It is recorded here rather
    /// than deleted silently, because the arm and a shipped boundary are
    /// textually the same thing and only the prose says which one this is.
    ///
    /// ⭐ **The metadata is MINTED exactly as the specialized composed path
    /// mints it, and ⛔ none of it is derived from the carried word.** Static
    /// origin, checked-frame id, IH slot templates, activation, cursor and
    /// producer origin all come from `eliminator` and the compiler's own
    /// counters — the carried word contributes the *value* and nothing else.
    /// That separation is the ruling's clause 5, and it is what control 3
    /// perturbs.
    pub(super) fn lower_carried_computational_match(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        scrutinee: CarriedBoundaryWord,
        eliminator: ComputationalEliminatorFrame<'_>,
        remaining_eliminators: &[EliminatorFrame<'_>],
        source_pending: &[EliminatorFrame<'_>],
        self_resumption: CarriedSelfResumption,
        returned_from_unit: &mut bool,
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        // ⛔⛔ TERMINATION — refused BEFORE any block is created, so a hang can
        // never be half-emitted. See
        // `Lowering::active_carried_computational_eliminations` for why inlining
        // a carried recursion cannot terminate.
        //
        // ⚠ **This bounds INVOKING an induction hypothesis, ⛔ not declaring a
        // recursive position.** A case with `recursive_positions` still mints
        // its IH over the carried child, still puts it in `case_env`, and still
        // eliminates — everything below runs. Only re-entering *this same*
        // eliminator refuses.
        if let Some(active) = self
            .active_carried_computational_eliminations
            .iter()
            .rev()
            .find(|active| active.active_frame_origin == eliminator.static_origin
                && active.checked_frame_id == eliminator.checked_frame_id)
        {
            let header = active.header;
            const CARRIED_BINDER_FIELD_TRAP_CODE: u8 = 77;
            match self_resumption {
                CarriedSelfResumption::LiveSuffix { frame } => {
                    if !self.has_carried_recursor(eliminator) {
                        self.deferred_carried_self_resumption.get_or_insert(
                            DeferredCarriedSelfResumption { origin: eliminator.static_origin, frame },
                        );
                        // Keep the terminal marker for downstream validation, but
                        // never jump across the live suffix.
                        builder.ins().trap(cranelift_codegen::ir::TrapCode::unwrap_user(
                            CARRIED_BINDER_FIELD_TRAP_CODE + 1,
                        ));
                        let unreachable = builder.create_block();
                        builder.switch_to_block(unreachable);
                        return Ok(LoweringOperand::Specialized(Lowered::RecursiveBackedge));
                    }
                }
                CarriedSelfResumption::BinderField { .. }
                    if self.has_carried_recursor(eliminator) => {}
                CarriedSelfResumption::BinderField { origin, field } => {
                    if self.sealed_binder_field_trap.is_some() {
                        return Err(unsupported(LoweringCause::PlannerInvariant,
                            "CarriedSelfResumption",
                            "a sealed binder-field trap is already pending",
                        ));
                    }
                    // A jump would discard construction of a binder-shaped field.
                    // Trap instead; executed-edge support belongs to NONTAIL.
                    builder.ins().trap(cranelift_codegen::ir::TrapCode::unwrap_user(
                        CARRIED_BINDER_FIELD_TRAP_CODE,
                    ));
                    let unreachable = builder.create_block();
                    builder.switch_to_block(unreachable);
                    let token = SealedBinderFieldTrap {
                        origin, field, sealed_block: unreachable,
                    };
                    self.sealed_binder_field_trap = Some(token);
                    #[cfg(test)]
                    px8tr_record_trap_provenance(Px8trTrapProvenanceEvent::CarriedLoopBinderFieldSealed {
                        checked_frame_id: eliminator.checked_frame_id,
                        origin: format!("{origin:?}"),
                        field,
                    });
                    #[cfg(feature = "px8-ds-test-support")]
                    {
                        record_checked_ih_fresh_result_route_sealed_binder_field(
                            eliminator.static_origin,
                            token,
                        );
                        observe_d1_route_control_sealed(
                            eliminator.checked_frame_id,
                            eliminator.answer_route,
                        );
                    }
                    return Ok(LoweringOperand::Specialized(Lowered::RecursiveBackedge));
                }
                CarriedSelfResumption::TailAdmitted | CarriedSelfResumption::Composed => {}
            }
            let returns = self.has_carried_recursor(eliminator)
                && (matches!(self_resumption,
                    CarriedSelfResumption::LiveSuffix { .. } | CarriedSelfResumption::BinderField { .. })
                    || carried_entry_pending(remaining_eliminators, source_pending)? != active.entry_pending);
            #[cfg(feature = "px8-ds-test-support")]
            if !returns {
                record_checked_ih_fresh_result_route_active_edge(
                    eliminator.static_origin,
                    self_resumption,
                    scrutinee.word,
                    header,
                    builder.block_params(header)[0],
                    eliminator.answer_route,
                );
            }
            let route_control_word = carried_computational_loop_control_word(
                eliminator.checked_frame_id,
                CarriedComputationalLoopEdge::ActiveSelfResumption,
                #[cfg(test)]
                match self_resumption {
                    CarriedSelfResumption::TailAdmitted => CarriedLoopEdgeClassification::TailAdmitted,
                    CarriedSelfResumption::Composed => CarriedLoopEdgeClassification::Composed,
                    CarriedSelfResumption::LiveSuffix { .. }
                    | CarriedSelfResumption::BinderField { .. } => CarriedLoopEdgeClassification::Composed,
                },
                eliminator.answer_route,
            );
            let route_control = builder.ins().iconst(types::I64, route_control_word);
            if returns {
                *returned_from_unit = true;
                let result = self.lower_carried_resume_site(builder, header, scrutinee, route_control)?;
                #[cfg(feature = "px8-ds-test-support")]
                if let CarriedSelfResumption::BinderField { origin, field } = self_resumption {
                    record_checked_ih_fresh_result_route_returned_binder_field(
                        eliminator.static_origin, origin, field,
                    );
                }
                return Ok(result);
            }
            builder.ins().jump(header, &[scrutinee.word, route_control]);
            let unreachable = builder.create_block();
            builder.switch_to_block(unreachable);
            return Ok(LoweringOperand::Specialized(Lowered::RecursiveBackedge));
        }

        let route_control_word = carried_computational_loop_control_word(
            eliminator.checked_frame_id,
            CarriedComputationalLoopEdge::Initial,
            #[cfg(test)]
            CarriedLoopEdgeClassification::Initial,
            eliminator.answer_route,
        );
        let route_control = builder.ins().iconst(types::I64, route_control_word);
        if self.has_carried_recursor(eliminator) {
            *returned_from_unit = true;
            return self.lower_host_carried_recursor(builder, scrutinee, route_control, eliminator);
        }
        self.lower_carried_computational_header(
            builder, scrutinee, route_control, eliminator, remaining_eliminators,
            source_pending, CarriedRetSinkAuthority::Assessed,
        )
    }

    fn has_carried_recursor(&self, eliminator: ComputationalEliminatorFrame<'_>) -> bool {
        eliminator.checked_frame_id.is_some_and(|frame| {
            self.static_transition_plan.is_host_carried_recursor(
                super::super::planning::CarriedRecursorKey { origin: eliminator.static_origin, frame },
            )
        })
    }

    fn lower_carried_computational_header(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        scrutinee: CarriedBoundaryWord,
        route_control: cranelift_codegen::ir::Value,
        eliminator: ComputationalEliminatorFrame<'_>,
        remaining_eliminators: &[EliminatorFrame<'_>],
        source_pending: &[EliminatorFrame<'_>],
        sink_authority: CarriedRetSinkAuthority,
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        let stack_controlled = self.has_carried_recursor(eliminator);
        let base = if stack_controlled {
            Some(self.carried_control_stack_top(builder)?[0])
        } else {
            None
        };
        let entry_pending = if !stack_controlled {
            Vec::new()
        } else {
            carried_entry_pending(remaining_eliminators, source_pending)?
        };
        let header = builder.create_block();
        builder.append_block_param(header, types::I64);
        builder.append_block_param(header, types::I64);
        builder.ins().jump(header, &[scrutinee.word, route_control]);
        builder.switch_to_block(header);
        let scrutinee = CarriedBoundaryWord { word: builder.block_params(header)[0] };
        let route_control = builder.block_params(header)[1];
        self.active_carried_computational_eliminations.push(ActiveCarriedComputationalElimination {
            active_frame_origin: eliminator.static_origin,
            checked_frame_id: eliminator.checked_frame_id,
            entry_pending,
            header,
            ret_sink: None,
            resume_sites: stack_controlled.then(Vec::new),
        });
        let lowered = self.lower_carried_computational_match_inner(
            builder, scrutinee, route_control, eliminator, remaining_eliminators, sink_authority,
        );
        let active = self.active_carried_computational_eliminations.pop()
            .expect("the carried header installed its active frame");
        debug_assert_eq!(active.header, header);
        let lowered = lowered?;
        match (base, active.resume_sites, &lowered) {
            (Some(base), Some(sites), LoweringOperand::Carried(result)) => {
                self.lower_carried_return_dispatch(builder, header, base, *result, sites)?;
            }
            // A pushed record that no carried return pops would desynchronize
            // the activation's control stack, so refuse rather than emit it.
            (_, Some(sites), _) if !sites.is_empty() => {
                return Err(unsupported(LoweringCause::PlannerInvariant, "CarriedSelfResumption",
                    "a carried header pushed a resume record but has no carried return to dispatch it"));
            }
            _ => {}
        }
        Ok(lowered)
    }

    fn lower_carried_computational_match_with_control(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        scrutinee: CarriedBoundaryWord,
        route_control: cranelift_codegen::ir::Value,
        eliminator: ComputationalEliminatorFrame<'_>,
        remaining_eliminators: &[EliminatorFrame<'_>],
        sink_authority: CarriedRetSinkAuthority,
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        let active = self.active_carried_computational_eliminations.iter().rev().find(|active|
            active.active_frame_origin == eliminator.static_origin
                && active.checked_frame_id == eliminator.checked_frame_id);
        if let Some(active) = active {
            let header = active.header;
            if self.has_carried_recursor(eliminator)
                && carried_entry_pending(remaining_eliminators, &[])? != active.entry_pending
            {
                let returned = self.lower_carried_resume_site(builder, header, scrutinee, route_control)?;
                return self.resume_carried_recursor_result(builder, returned, remaining_eliminators);
            }
            let header_width = builder.block_params(header).len();
            let mut arguments = vec![scrutinee.word, route_control];
            arguments.extend((2..header_width).map(|_| builder.ins().iconst(types::I64, 0)));
            builder.ins().jump(header, &arguments);
            let unreachable = builder.create_block();
            builder.switch_to_block(unreachable);
            return Ok(LoweringOperand::Specialized(Lowered::RecursiveBackedge));
        }
        if self.has_carried_recursor(eliminator) {
            let returned = self.lower_host_carried_recursor(builder, scrutinee, route_control, eliminator)?;
            return self.resume_carried_recursor_result(builder, returned, remaining_eliminators);
        }
        self.lower_carried_computational_header(
            builder, scrutinee, route_control, eliminator, remaining_eliminators, &[], sink_authority,
        )
    }

    fn lower_host_carried_recursor(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        scrutinee: CarriedBoundaryWord,
        route_control: cranelift_codegen::ir::Value,
        eliminator: ComputationalEliminatorFrame<'_>,
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        let boundary = self.mint_invocation_return_boundary();
        self.lower_carried_computational_header(
            builder, scrutinee, route_control, eliminator,
            &[EliminatorFrame::InvocationReturn(boundary)], &[], CarriedRetSinkAuthority::Assessed,
        )
    }

    fn lower_carried_resume_site(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        header: Block,
        scrutinee: CarriedBoundaryWord,
        route: cranelift_codegen::ir::Value,
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        let resume = builder.create_block();
        let word = builder.append_block_param(resume, types::I64);
        let (push_call, push_buffer) = self.emit_carried_stack_transfer(builder, resume, true)?;
        let issue_next = builder.current_block().expect("control-stack success block");
        let header_width = builder.block_params(header).len();
        let mut arguments = vec![scrutinee.word, route];
        arguments.extend((2..header_width).map(|_| builder.ins().iconst(types::I64, 0)));
        builder.ins().jump(header, &arguments);
        let sites = self.active_carried_computational_eliminations.iter_mut().rev()
            .find(|active| active.header == header)
            .and_then(|active| active.resume_sites.as_mut())
            .ok_or_else(|| backend_module(LoweringCause::PlannerInvariant,
                "returning carried edge has no active control-stack header".to_string()))?;
        sites.push(CarriedResumeSite { resume, issue_next, push_call, push_buffer });
        builder.switch_to_block(resume);
        Ok(LoweringOperand::Carried(CarriedBoundaryWord { word }))
    }

    fn emit_carried_stack_transfer(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        resume: Block,
        push: bool,
    ) -> Result<(cranelift_codegen::ir::Inst, cranelift_codegen::ir::StackSlot), CraneliftBackendError> {
        use cranelift_codegen::ir::{StackSlotData, StackSlotKind};
        let buffer = builder.create_sized_stack_slot(StackSlotData::new(StackSlotKind::ExplicitSlot, 8, 3));
        let services = self.function_local.services_pointer.ok_or_else(|| {
            backend_module(LoweringCause::PlannerInvariant,
                "carried transfer has no published activation services".to_string())
        })?;
        let pointer = builder.func.dfg.value_type(services);
        let address = builder.ins().stack_addr(pointer, buffer, 0);
        let tag = builder.ins().iconst(types::I64, i64::from(resume.as_u32()) + 1);
        let count = builder.ins().iconst(types::I64, 0);
        let call = self.call_control_stack(builder, |refs| if push { refs.push } else { refs.pop },
            &[tag, address, count])?;
        Ok((call, buffer))
    }

    fn lower_carried_return_dispatch(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        header: Block,
        base: cranelift_codegen::ir::Value,
        result: CarriedBoundaryWord,
        sites: Vec<CarriedResumeSite>,
    ) -> Result<(), CraneliftBackendError> {
        use cranelift_codegen::ir::condcodes::IntCC;
        let [depth, tag] = self.carried_control_stack_top(builder)?;
        let dispatch_exit = builder.current_block().expect("control-stack top success block");
        let equal = builder.ins().icmp(IntCC::Equal, depth, base);
        let suffix = builder.create_block();
        let dispatch = builder.create_block();
        builder.ins().brif(equal, suffix, &[], dispatch, &[]);
        builder.switch_to_block(dispatch);
        let above = builder.ins().icmp(IntCC::UnsignedGreaterThan, depth, base);
        let scan = builder.create_block();
        let invalid = builder.create_block();
        builder.ins().brif(above, scan, &[], invalid, &[]);
        builder.switch_to_block(scan);
        for site in sites {
            let matched = builder.ins().icmp_imm(IntCC::Equal, tag, i64::from(site.resume.as_u32()) + 1);
            let pop = builder.create_block();
            let next = builder.create_block();
            builder.ins().brif(matched, pop, &[], next, &[]);
            builder.switch_to_block(pop);
            let (pop_call, pop_buffer) = self.emit_carried_stack_transfer(builder, site.resume, false)?;
            let pop_next = builder.current_block().expect("control-stack pop success block");
            builder.ins().jump(site.resume, &[result.word]);
            self.function_local.carried_resume_wiring.transfers.push(CarriedResumeTransfer {
                header, resume: site.resume, issue_next: site.issue_next,
                push_call: site.push_call, push_buffer: site.push_buffer, pop_call, pop_buffer, pop_next,
            });
            builder.switch_to_block(next);
        }
        builder.ins().jump(invalid, &[]);
        builder.switch_to_block(invalid);
        let trap = builder.ins().iconst(types::I64, -1);
        builder.ins().return_(&[trap]);
        self.record_checked_frame_terminal(builder, FrameTerminalKind::Abort)?;
        self.function_local.carried_resume_wiring.dispatched_exits.insert(dispatch_exit, suffix);
        builder.switch_to_block(suffix);
        Ok(())
    }

    fn resume_carried_recursor_result(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        returned: LoweringOperand,
        remaining: &[EliminatorFrame<'_>],
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        if remaining.is_empty() {
            Ok(returned)
        } else {
            self.lower_computational_match_value_composed(
                builder, RoutedAnswer::direct(returned), remaining,
            )
        }
    }

    fn lower_carried_computational_match_inner(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        scrutinee: CarriedBoundaryWord,
        route_control: cranelift_codegen::ir::Value,
        eliminator: ComputationalEliminatorFrame<'_>,
        remaining_eliminators: &[EliminatorFrame<'_>],
        sink_authority: CarriedRetSinkAuthority,
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        #[cfg(test)]
        record_d6a_route_event(D6aRouteEvent::CarriedEliminationEntered {
            static_origin: eliminator.static_origin,
            route: eliminator.answer_route,
            cases: eliminator.cases.len(),
        });
        if eliminator.cases.is_empty() {
            #[cfg(test)]
            record_d6a_route_event(D6aRouteEvent::CarriedDefaultSealed {
                static_origin: eliminator.static_origin,
                route: eliminator.answer_route,
            });
            return Ok(LoweringOperand::Specialized(Lowered::Trap(
                eliminator.default.clone(),
            )));
        }
        // ⛔ A deferred constructor case rebuilds a `Lowered::Constructor`
        // *around* the scrutinee, which needs a compile-time template for the
        // parent. Refused rather than approximated.
        if eliminator.deferred_constructor_case.is_some() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "BoundaryCarrier",
                "a carried scrutinee reached a deferred constructor case, which \
                 reconstructs a compile-time constructor around the eliminated value",
            ));
        }

        let tag = self.emit_carrier_tag(builder, scrutinee)?;
        let field_count = self.emit_carrier_field_count(builder, scrutinee)?;

        let merge = builder.create_block();
        builder.append_block_param(merge, types::I64);

        // The planning-owned assessment is the same predicate used by Tail
        // formation, authority selection, and response admission. Only Ready
        // installs the shared Ret block; other logical Ret inputs still form.
        let return_case = if px8tr_deforested_answer_route_enabled() {
            let assessment = self.static_transition_plan
                .strict_ret_sink_assessment(eliminator.static_origin)?;
            #[cfg(feature = "px8-ds-test-support")]
            if let Some(assessment) = assessment {
                record_composed_return_ret_assessment(eliminator.static_origin, assessment.status);
            }
            assessment
                .filter(|assessment| match assessment.status {
                    StrictRetSinkStatus::Ready => true,
                    StrictRetSinkStatus::PendingCheckedControl => {
                        sink_authority == CarriedRetSinkAuthority::DriveFedCheckedAnswer
                    }
                    StrictRetSinkStatus::PendingTopology => false,
                })
                .map(|assessment| {
                    let return_case = eliminator.cases.get(assessment.ret_case_index).ok_or_else(|| {
                        unsupported(LoweringCause::PlannerInvariant, "ComposedReturnRetSink", "the Ready Ret case index is absent at emission")
                    })?;
                    Ok((assessment, return_case))
                })
                .transpose()?
        } else {
            None
        };
        let return_body = if let Some((assessment, return_case)) = return_case {
            let ret_case_body_origin = self
                .case_body_occurrence(
                    eliminator.static_origin,
                    assessment.ret_case_index,
                    &return_case.body,
                )?
                .static_origin;
            if ret_case_body_origin != assessment.ret_case_body_origin {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "ComposedReturnRetSink",
                    "the Ready Ret body disagrees with the planned strict sink",
                ));
            }
            let block = builder.create_block();
            builder.append_block_param(block, types::I64);
            self.install_and_validate_composed_return_ret_sink(
                ActiveCarriedComputationalRetSink {
                    active_frame_origin: eliminator.static_origin,
                    ret_case_body_origin,
                    ret_input_field_position: 0,
                    return_body: block,
                },
            )?;
            Some(block)
        } else {
            None
        };

        let pending_owner_ret_only = self.static_transition_plan
            .owner_fed_match_population(eliminator.static_origin, self.defining_emission_owner)?
            .is_some();
        for (index, case) in eliminator.cases.iter().enumerate() {
            // ⛔ Malformed recursive positions are rejected before any code is
            // emitted for this case, exactly as the specialized composed path
            // rejects them. ⚠ The bound is `argument_binders` — the case's own
            // declared arity — and ⛔ NOT anything read off the carried word:
            // the word's `field_count` is checked against that same arity
            // below, at runtime, which is where a disagreement belongs.
            let mut seen = BTreeSet::new();
            for position in case.recursive_positions.iter().copied() {
                if !seen.insert(position) || position >= case.argument_binders {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ComputationalMatch",
                        format!(
                            "case {} has malformed recursive position {position}",
                            case.constructor
                        ),
                    ));
                }
            }
            let identity = self
                .static_transition_plan
                .case_constructor_identity(eliminator.static_origin, index)?
                .tag_abi_word()?;
            let identity = Self::carrier_identity_immediate(builder, identity);
            let selected = builder.create_block();
            let next = builder.create_block();
            let matched = builder.ins().icmp(
                cranelift_codegen::ir::condcodes::IntCC::Equal,
                tag,
                identity,
            );
            builder.ins().brif(matched, selected, &[], next, &[]);

            builder.switch_to_block(selected);
            if pending_owner_ret_only && case.constructor == self.process_symbols.itree_vis {
                // Internal: returned carrier is not Ret after a validated
                // response owner. The owner checks exact Ret identity and
                // arity before storing Result, so native success cannot reach
                // this terminator. The unique user trap code identifies this
                // compiler invariant on a test-only owner-check bypass.
                builder.ins().trap(cranelift_codegen::ir::TrapCode::unwrap_user(73));
                self.record_checked_frame_terminal(builder, FrameTerminalKind::Abort)?;
                #[cfg(feature = "px8-ds-test-support")]
                {
                    let emission_owner = self.defining_emission_owner.ok_or_else(|| backend_module(LoweringCause::PlannerInvariant,
                        "a validated owner Vis trap has no defining emission owner".to_string(),
                    ))?;
                    crate::cranelift_backend::planning::record_selected_pending_match_emission(
                        eliminator.static_origin,
                        emission_owner,
                        crate::cranelift_backend::planning::SelectedPendingMatchEmissionKind::ValidatedOwnerVisTrap,
                    );
                }
                builder.switch_to_block(next);
                continue;
            }
            let binders = i64::try_from(case.argument_binders).map_err(|_| {
                unsupported(LoweringCause::Capacity,
                    "BoundaryCarrier",
                    "a case binds more constructor arguments than the carrier ABI can count",
                )
            })?;
            Self::require_i64(builder, field_count, binders);

            let mut children = Vec::with_capacity(case.argument_binders);
            let case_identity = self.static_transition_plan
                .case_constructor_identity(eliminator.static_origin, index)?;
            for position in 0..case.argument_binders {
                let child = self.emit_carrier_field(builder, scrutinee, position)?;
                #[cfg(test)]
                px8j_record_carrier_field_projection(Px8jProducerPath::Composed, position, child);
                let residual = if case.recursive_positions.contains(&position) {
                    self.static_transition_plan.recursive_carrier_slot(
                        eliminator.static_origin, case_identity, position as u32,
                    )?.map(|slot| CarriedResidualWord::issue(child.word, RecursiveCarrierSlotKey::of(slot)))
                } else {
                    None
                };
                children.push(match residual {
                    Some(residual) => LoweringOperand::Residual(residual),
                    None => LoweringOperand::Carried(child),
                });
            }

            // The strict Ret continuation is lowered once. Its ordinary
            // constructor arm and the checked whole-answer arm feed the same
            // carried payload block; recursive-position IHs and the body are
            // built only after that join, so neither predecessor gets a second
            // lowering with a different environment shape.
            if return_case
                .as_ref()
                .is_some_and(|(assessment, _)| assessment.ret_case_index == index)
            {
                let return_body =
                    return_body.expect("a strict return case has a shared return-body block");
                let [LoweringOperand::Carried(returned)] = children.as_slice() else {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ComputationalMatch",
                        "the strict return case did not bind one carried payload",
                    ));
                };
                builder.ins().jump(return_body, &[returned.word.into()]);
                builder.switch_to_block(return_body);
                let returned = CarriedBoundaryWord {
                    word: builder.block_params(return_body)[0],
                };
                children = vec![LoweringOperand::Carried(returned)];
            }

            // ── ⭐⭐ `AC-C4` — the induction hypotheses over carried children ──
            //
            // ⚠ **Order is load-bearing and matches the specialized composed
            // path exactly:** `[IHs, reversed] ++ [children] ++ [frame env]`.
            // De Bruijn indices in the case body are positional, so a different
            // order here would silently rebind every recursive-position body.
            let mut induction_hypotheses = Vec::with_capacity(case.ih_binder_count());
            let mut active_scope = None;
            if case.ih_binder_count() != 0 || self.is_lifted_host_target(eliminator.checked_frame_id) {
                let ih_slots =
                    self.computational_ih_slots_for_case(case, eliminator.checked_frame_id)?;
                let activation = self.mint_continuation_activation();
                let cursor = self.mint_continuation_cursor();
                let producer_origin = self.mint_recursor_producer_origin();
                let splice_caller = active_recursor_frame(remaining_eliminators);
                #[cfg(test)]
                px8j_record_source_event(Px8jSourceTraceEvent::Mint {
                    path: Px8jProducerPath::Composed,
                    origin: producer_origin,
                    cursor,
                    siblings: case.ih_binder_count(),
                    parent_scope: splice_caller
                        .and_then(|active| active.selected_scope)
                        .map(|scope| scope.scope_origin),
                });
                for (slot_index, position) in (0..case.ih_binder_count()).rev().zip(case.ih_positions().rev()) {
                    let slot_template_id = ih_slots[slot_index];
                    // ⭐ Clause 1 — the CARRIED arm passes its projected operand
                    // **directly**. ⛔ No wrap, no `specialized_at`, no template.
                    let selected_body = if pending_owner_ret_only {
                        // This IH is not consumed by the reachable Ret arm;
                        // the Vis arm terminates above before any IH is built.
                        None
                    } else {
                        self.recursive_position_unit_body(
                            eliminator.static_origin, position, &case.constructor,
                            remaining_eliminators.iter().filter(|frame|
                                !matches!(frame, EliminatorFrame::Active(_))).count()
                                + active_recursor_frame(remaining_eliminators)
                                    .map_or(0, |active| active.pending.len()),
                        )?
                    };
                    match selected_body {
                        Some(selection @ RecursiveUnitBodySelection::Exact(body))
                        | Some(selection @ RecursiveUnitBodySelection::ResidualExact { body, .. }) => {
                            selection.require_trivial_residual_continuation()?;
                            if let Some(context) = self.static_transition_plan.carried_invocation_context_in(
                                self.defining_emission_owner, eliminator.static_origin, position as u32, body,
                            )? {
                                let identity = self.static_transition_plan
                                    .case_constructor_identity(eliminator.static_origin, index)?;
                                if let Some(disposition) = self.static_transition_plan
                                    .recursive_residual_for_context(context, identity, position as u32)?
                                    .filter(|entry| entry.wrapped()).cloned()
                                {
                                    let residual = match children[position] {
                                        LoweringOperand::Residual(residual) => residual,
                                        LoweringOperand::Carried(_) | LoweringOperand::Specialized(_) => {
                                            return Err(unsupported(LoweringCause::PlannerInvariant,
                                                "RecursiveResidual", "the bound gate child has no issued residual",
                                            ));
                                        }
                                    };
                                    let slot = self.static_transition_plan.recursive_carrier_for_specialization(
                                        disposition.specialization,
                                    )?.ok_or_else(|| unsupported(LoweringCause::PlannerInvariant,
                                        "RecursiveResidual", "the bound gate has no issued slot",
                                    ))?;
                                    if residual.slot() != RecursiveCarrierSlotKey::of(slot) {
                                        return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "the bound gate names a foreign slot"));
                                    }
                                    let _ = self.decode_residual_child(builder, residual)?;
                                }
                            }
                        }
                        Some(selection @ RecursiveUnitBodySelection::Labelled {
                            eliminator, constructor, position: selected, ..
                        }) => {
                            selection.require_trivial_residual_continuation()?;
                            if selected as usize != position {
                                return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "the selected label names a different recursive field"));
                            }
                            let residual = match children[position] {
                                LoweringOperand::Residual(residual) => residual,
                                LoweringOperand::Carried(_) | LoweringOperand::Specialized(_) => {
                                    return Err(unsupported(LoweringCause::PlannerInvariant,
                                        "RecursiveResidual", "the labelled gate child has no issued residual",
                                    ));
                                }
                            };
                            self.guard_labelled_recursive_residual(builder, residual, eliminator, constructor, selected)?;
                        }
                        None => {}
                    }
                    let induction_hypothesis = self.make_computational_recursor(
                        children[position].clone(),
                        eliminator.cases.to_vec(),
                        eliminator.default.clone(),
                        eliminator.env.to_vec(),
                        eliminator.static_origin,
                        eliminator.provenance,
                        eliminator.checked_frame_id,
                        slot_template_id,
                        producer_origin,
                        position,
                        RecursorLayerRole::SelectsOccurrence {
                            origin: producer_origin,
                        },
                        activation,
                        cursor,
                        splice_caller,
                        None,
                        selected_body,
                    )?;
                    #[cfg(test)]
                    px8j_record_recursor_carrier(Px8jProducerPath::Composed, &induction_hypothesis);
                    induction_hypotheses.push(LoweringEnvironmentBinding::Value(
                        induction_hypothesis,
                    ));
                }
                active_scope = Some((activation, cursor, producer_origin, splice_caller));
            }

            let mut case_env = induction_hypotheses;
            case_env.extend(bound_values(children));
            // The frame's own environment, with the retained scrutinee inserted
            // where the frame asked for it. ⭐ Retention is phase-preserving:
            // the retained value is the **same carried word**, ⛔ never a
            // materialized template of it.
            let mut frame_env = eliminator.env.to_vec();
            if let Some(retained) = eliminator.retained_scrutinee_index {
                if retained > frame_env.len() {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ComputationalMatch",
                        "retained scrutinee index exceeds the frame environment",
                    ));
                }
                frame_env.insert(
                    retained,
                    LoweringEnvironmentBinding::Value(LoweringOperand::Carried(scrutinee)),
                );
            }
            case_env.extend(frame_env);

            let body = self.case_body_occurrence(eliminator.static_origin, index, &case.body)?;
            let body_origin = body.static_origin;
            let lowered =
                if let Some((activation, cursor, producer_origin, splice_caller)) = active_scope {
                    // ⭐ A case with recursive positions descends through the SOURCE
                    // MACHINE, as the specialized composed path does — the body's IH
                    // call needs a live continuation to resume into, and that is the
                    // machinery that supplies one. ⛔ The only difference between
                    // this block and its specialized twin is the phase of the
                    // children; every identity below is the frame's.
                    let mut selected_ancestry = splice_caller
                        .map(|active| active.selected_ancestry.to_vec())
                        .unwrap_or_default();
                    selected_ancestry.push(eliminator.provenance);
                    let mut pending: Vec<_> = remaining_eliminators
                        .iter()
                        .copied()
                        .filter(|frame| !matches!(frame, EliminatorFrame::Active(_)))
                        .collect();
                    if let Some(active) = splice_caller {
                        pending.extend_from_slice(active.pending);
                    }
                    let selected_scope = OwnedSelectedScope {
                        scope_origin: producer_origin,
                        parent_scope: splice_caller
                            .and_then(|active| active.selected_scope)
                            .map(|scope| scope.scope_origin),
                        frame: ComputationalRecursorFramePayload {
                            cases: eliminator.cases.to_vec(),
                            default: eliminator.default.clone(),
                            outer_env: eliminator.env.to_vec(),
                            static_origin: eliminator.static_origin,
                            provenance: eliminator.provenance,
                            checked_frame_id: eliminator.checked_frame_id,
                            checked_invocation_id: eliminator.checked_invocation_id,
                            checked_invocation_source: eliminator.checked_invocation_source,
                            checked_invocation_depth: eliminator.checked_invocation_depth,
                        },
                    };
                    let active_state = ActiveContinuationFrame {
                        activation,
                        cursor,
                        parent: splice_caller.and_then(|active| active.parent),
                        pending: &pending,
                        selected_ancestry: &selected_ancestry,
                        source_lineage: splice_caller
                            .map(|active| active.source_lineage)
                            .unwrap_or(&[]),
                        source_selected_cursor: splice_caller
                            .and_then(|active| active.source_selected_cursor),
                        selected_scope: Some(&selected_scope),
                    };
                    self.lower_source_machine(builder, body, &case_env, &active_state)?
                } else if remaining_eliminators.is_empty() {
                    self.lower_expr(builder, body, &case_env)?
                } else {
                    self.lower_computational_producer_expr(
                        builder,
                        body,
                        &case_env,
                        remaining_eliminators,
                    )?
                };
            if !matches!(
                lowered,
                LoweringOperand::Specialized(Lowered::RecursiveBackedge)
            ) {
                let word = self.carried_join_arm(
                    builder,
                    body_origin,
                    lowered,
                    None,
                    "a carried `ComputationalMatch` arm",
                )?;
                builder.ins().jump(merge, &[word.word.into()]);
            }
            #[cfg(feature = "px8-ds-test-support")]
            if case.constructor == self.process_symbols.itree_vis {
                if let Some(emission_owner) = self.defining_emission_owner {
                    crate::cranelift_backend::planning::record_selected_pending_match_emission(
                        eliminator.static_origin,
                        emission_owner,
                        crate::cranelift_backend::planning::SelectedPendingMatchEmissionKind::OrdinaryVisBodyLowered,
                    );
                }
            }

            builder.switch_to_block(next);
        }

        // ── ⭐⭐ `RT-DECL-CLOSURE-PORT` `D6a` — THE CHECKED-ANSWER FALLBACK ──
        //
        // Reached only after **every** ordinary case's exact planner-issued tag
        // has been compared and missed. ⛔ That ordering is the mechanism, not a
        // convenience: an ordinary carried `ITree` constructor still takes its
        // own case, and this arm can never shadow one.
        //
        // The checked recursive worker returns the checked *answer*
        // (`Result::Ok` on the governed witness), which the **specialized** arm
        // sends to the unique guarded `ITree::Ret` continuation. The carried arm
        // used to ask instead whether that answer was literally an `ITree`
        // constructor — it is not — and seal the closed default. This restores
        // the same guarded route on the same fact.
        //
        // ⛔ **No phase forgery.** The carried word is fed to the return case's
        // one retained argument **as itself**: nothing is decoded, converted to
        // `Lowered`, recovered as a template, or selected at runtime, and no
        // constructor is matched by name. The guard is a compile-time property
        // of the case *topology*, identical to the specialized arm's, and the
        // word never participates in it.
        if let Some((_return_assessment, _return_case)) = return_case {
            let checked_route = builder.create_block();
            let default_route = builder.create_block();
            let route_is_checked = builder.ins().icmp_imm(
                cranelift_codegen::ir::condcodes::IntCC::Equal,
                route_control,
                SourceComputationalAnswerRoute::CHECKED_CONTROL_WORD,
            );
            builder
                .ins()
                .brif(route_is_checked, checked_route, &[], default_route, &[]);
            builder.switch_to_block(checked_route);

            // ⭐ The EMISSION discriminator for this branch.
            //
            // ⚠ Deliberately not `DeforestedAnswerResumed`. That event is
            // recorded while lowering the **specialized** branch and is
            // therefore compile-time evidence about a choice the emitted CFG
            // makes elsewhere — it cannot testify that a *carried* runtime word
            // took this route, and reusing it here would make a compile-time
            // fact read as a runtime one. This says only what it knows: the
            // carried route was emitted, for this frame, into this return case.
            // The runtime half is the linked artifact's exit status.
            #[cfg(test)]
            if let Some(checked_frame_id) = eliminator.checked_frame_id {
                px8tr_record_trap_provenance(Px8trTrapProvenanceEvent::CarriedAnswerRouteEmitted {
                    checked_frame_id,
                    return_constructor: _return_case.constructor.clone(),
                });
            }
            #[cfg(test)]
            record_d6a_route_event(D6aRouteEvent::CarriedFallbackEmitted {
                static_origin: eliminator.static_origin,
            });
            // The checked answer is the return case's retained argument, not a
            // projected field. Feed it to the same block as the ordinary Ret
            // child; that block already owns the only lowering of the Ret body.
            let return_body =
                return_body.expect("a strict return case has a shared return-body block");
            #[cfg(feature = "px8-ds-test-support")]
            let body = self.case_body_occurrence(
                eliminator.static_origin,
                _return_assessment.ret_case_index,
                &_return_case.body,
            )?;
            #[cfg(feature = "px8-ds-test-support")]
            let body_origin = body.static_origin;
            #[cfg(feature = "px8-ds-test-support")]
            if let Some(header) = self
                .active_carried_computational_eliminations
                .iter()
                .rev()
                .find(|active| active.active_frame_origin == eliminator.static_origin)
                .map(|active| active.header)
            {
                record_checked_ih_fresh_result_route_ret_input(
                    eliminator.static_origin,
                    body_origin,
                    header,
                    scrutinee.word,
                );
            }
            builder.ins().jump(return_body, &[scrutinee.word.into()]);

            builder.switch_to_block(default_route);
            #[cfg(test)]
            record_d6a_route_event(D6aRouteEvent::CarriedDefaultSealed {
                static_origin: eliminator.static_origin,
                route: eliminator.answer_route,
            });
            let defaulted = LoweringOperand::Specialized(Lowered::Trap(eliminator.default.clone()));
            if !self.seal_source_trap_branch(builder, &defaulted)? {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "ComputationalMatch",
                    "the carried computational match's closed default did not seal its branch",
                ));
            }
        } else {
            // ⛔ Every other way of arriving here keeps the existing closed
            // default, unchanged: `DirectScrutinee`, a disabled fallback,
            // malformed or ambiguous return topology, and every unmatched
            // ordinary carried scrutinee.
            #[cfg(test)]
            record_d6a_route_event(D6aRouteEvent::CarriedDefaultSealed {
                static_origin: eliminator.static_origin,
                route: eliminator.answer_route,
            });
            let defaulted = LoweringOperand::Specialized(Lowered::Trap(eliminator.default.clone()));
            if !self.seal_source_trap_branch(builder, &defaulted)? {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "ComputationalMatch",
                    "the carried computational match's closed default did not seal its branch",
                ));
            }
        }

        builder.switch_to_block(merge);
        Ok(LoweringOperand::Carried(CarriedBoundaryWord {
            word: builder.block_params(merge)[0],
        }))
    }

    /// Isolate the recursive match arm from `lower_expr`'s stack frame.
    /// Native construction nests carried matches inside constructor descent;
    /// the match arm's live locals must not be retained by every recursive
    /// `lower_expr` call, even when that call is not itself a match.
    #[deny(unreachable_patterns)]
    fn lower_runtime_match_expr(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        static_origin: StaticOriginId,
        scrutinee: &RuntimeExpr,
        cases: &[crate::ir::RuntimeMatchCase],
        borrowed_lane: crate::BorrowedLaneAdmission,
        default: &RuntimeTrap,
        env: &[LoweringEnvironmentBinding],
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        let scrutinee_occurrence = self.child_occurrence(static_origin, 0, scrutinee)?;
        let producer_route = requires_heterogeneous_deforestation(scrutinee)
            || self.declaration_call_produces_deforestable_aggregate(scrutinee);
        if producer_route {
            return self.lower_computational_producer_expr(
                builder,
                scrutinee_occurrence,
                env,
                &[EliminatorFrame::Ordinary(OrdinaryEliminatorFrame {
                    cases,
                    borrowed_lane,
                    default,
                    env,
                    static_origin,
                    retained_scrutinee_index: None,
                    deferred_constructor_case: None,
                })],
            );
        }
        let lowered_scrutinee = self.lower_expr(builder, scrutinee_occurrence, env)?;
        let (constructor, args) = match MatchScrutinee::classify(lowered_scrutinee) {
            MatchScrutinee::Carried(word) => return self.lower_carried_match(
                builder, word, cases, borrowed_lane, default, static_origin, env, None,
            ),
            MatchScrutinee::Residual(residual) => {
                let child = self.decode_residual_child(builder, residual)?;
                return self.lower_carried_match(
                    builder, child, cases, borrowed_lane, default, static_origin, env, None,
                );
            }
            MatchScrutinee::BorrowedNativeValue { pointer } => {
                let join_plan = self.consumed_join_plan_token(static_origin)?;
                return self.lower_borrowed_match(
                    builder,
                    pointer,
                    cases,
                    default,
                    static_origin,
                    env,
                    &join_plan,
                );
            }
            MatchScrutinee::BorrowedOption {
                present,
                value,
                none,
                some,
            } => {
                return self.lower_borrowed_option_selection(
                    builder,
                    present,
                    value,
                    &none,
                    &some,
                    cases,
                    default,
                    static_origin,
                    env,
                    OptionSelectionMode::OrdinaryJoin,
                );
            }
            MatchScrutinee::BoundedNat(nat) => {
                return self.lower_bounded_nat_match(
                    builder,
                    nat,
                    false,
                    cases,
                    default,
                    static_origin,
                    env,
                );
            }
            MatchScrutinee::StructuralNat(nat) => {
                return self.lower_bounded_nat_match(
                    builder,
                    BoundedNatV1::derived_from_validated(nat.value),
                    true,
                    cases,
                    default,
                    static_origin,
                    env,
                );
            }
            MatchScrutinee::HostResult {
                success,
                error,
                ok,
                err_constructor,
                ok_constructor,
            } => {
                return self.lower_dynamic_host_result_match(
                    builder,
                    success,
                    *error,
                    *ok,
                    &err_constructor,
                    &ok_constructor,
                    cases,
                    default,
                    static_origin,
                    env,
                );
            }
            MatchScrutinee::DynamicConstructor(dynamic) => {
                return self.lower_dynamic_constructor_match(
                    builder,
                    dynamic,
                    DynamicConstructorContinuation::Ordinary {
                        cases,
                        default,
                        env,
                        static_origin,
                    },
                );
            }
            MatchScrutinee::Bool { value, known } => {
                // ⭐ These two cases are found by CONSTRUCTOR NAME, and a
                // search yields no position — so both lookups enumerate and
                // keep the index. The index, not the found body, is what the
                // origin is derived from.
                let true_case = cases.iter().enumerate().find(|(_, case)| {
                    case.binders == 0 && case.constructor.ends_with("::Bool::True")
                });
                let false_case = cases.iter().enumerate().find(|(_, case)| {
                    case.binders == 0 && case.constructor.ends_with("::Bool::False")
                });
                let (Some(true_case), Some(false_case)) = (true_case, false_case) else {
                    return Err(unsupported(LoweringCause::Fragment,
                        "Match",
                        "Bool match requires zero-binder True and False cases",
                    ));
                };
                if let Some(selected) = known {
                    let (index, case) = if selected { true_case } else { false_case };
                    self.disposition_statically_unselected_match_cases(
                        static_origin,
                        Some(index),
                    )?;
                    let body = self.case_body_occurrence(static_origin, index, &case.body)?;
                    return self.lower_expr(builder, body, env);
                }
                let join_plan = self.consumed_join_plan_token(static_origin)?;
                let true_block = builder.create_block();
                let false_block = builder.create_block();
                let merge = join_plan
                    .has_continuing_predecessor
                    .then(|| builder.create_block());
                if let Some(merge) = merge {
                    self.append_planned_join_params(builder, merge, &join_plan);
                }
                builder
                    .ins()
                    .brif(value, true_block, &[], false_block, &[]);
                let mut merge_kind = None;
                let mut terminal_trap = None;
                for (block, (index, case)) in
                    [(true_block, true_case), (false_block, false_case)]
                {
                    builder.switch_to_block(block);
                    let body = self.case_body_occurrence(static_origin, index, &case.body)?;
                    let lowered = self.lower_expr(builder, body, env)?;
                    match &lowered {
                        LoweringOperand::Specialized(Lowered::Trap(trap)) => {
                            terminal_trap.get_or_insert_with(|| trap.clone());
                        }
                        LoweringOperand::Residual(_) => {}
                        LoweringOperand::Specialized(_) | LoweringOperand::Carried(_) => {}
                    }
                    if self.seal_source_trap_branch(builder, &lowered)? {
                        continue;
                    }
                    let merge = merge.ok_or_else(|| {
                        backend_module(LoweringCause::PlannerInvariant,
                            "join plan omitted a Bool Match merge despite a continuing \
                             predecessor"
                                .to_string(),
                        )
                    })?;
                    self.jump_planned_join_arm(
                        builder,
                        merge,
                        &join_plan,
                        body.static_origin,
                        lowered,
                        &mut merge_kind,
                        "Match",
                    )?;
                }
                let Some(merge) = merge else {
                    let unreachable = builder.create_block();
                    builder.switch_to_block(unreachable);
                    let trap = terminal_trap.ok_or_else(|| {
                        backend_module(LoweringCause::PlannerInvariant,
                            "Bool Match join omitted both a continuing predecessor and a \
                             source trap"
                                .to_string(),
                        )
                    })?;
                    return Ok(LoweringOperand::Specialized(Lowered::Trap(trap)));
                };
                return self.finish_planned_join(
                    builder,
                    merge,
                    &join_plan,
                    merge_kind,
                    "Match",
                );
            }
            MatchScrutinee::Constructor { constructor, args, .. } => (constructor, args),
            _refused @ (MatchScrutinee::RecursiveBackedge
            | MatchScrutinee::ProcessExitStatus { .. }
            | MatchScrutinee::Opaque(_)) => {
                #[cfg(any(test, feature = "checked-ih-realization-observation"))]
                record_checked_ih_realization_observation(
                    CheckedIhRealizationObservation::MatchRefusal {
                        site: CheckedIhMatchRefusalSite::GenericExpressionSelector,
                        origin_ordinal: None,
                        operand_kind: _refused.observation_kind(),
                    },
                );
                return Err(unsupported(LoweringCause::Fragment, "Match", "scrutinee is not a constructor value"));
            }
        };
        let Some((index, case)) = cases
            .iter()
            .enumerate()
            .find(|(_, case)| case.constructor == constructor)
        else {
            self.disposition_statically_unselected_match_cases(
                static_origin,
                None,
            )?;
            return Ok(LoweringOperand::Specialized(Lowered::Trap(default.clone())));
        };
        self.disposition_statically_unselected_match_cases(
            static_origin,
            Some(index),
        )?;
        if case.binders != args.len() {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "Match",
                format!(
                    "case {} expects {} binders but constructor has {} args",
                    case.constructor,
                    case.binders,
                    args.len()
                ),
            ));
        }
        #[cfg(test)]
        record_d2k_owner_event(D2kOwnerEvent::StaticMatchBinderDescent {
            site: "bound_constructor_fields@direct-descent",
            eliminated_origin: static_origin,
        });
        let case_env = self.bound_constructor_fields(&args, env)?;
        let body = self.case_body_occurrence(static_origin, index, &case.body)?;
        {
            if let RuntimeExpr::LexicalClosure {
                captures,
                params,
                body: closure_body,
            } = body.expr
            {
                if params.len() != args.len() {
                    return Err(unsupported(LoweringCause::Fragment,
                        "Match",
                        format!(
                            "selected case closure expects {} parameters but the matched \
                             constructor supplies {} fields",
                            params.len(),
                            args.len()
                        ),
                    ));
                }

                // The applied form is admitted; the D1 applied form is
                // unmeasured. The case binder check above and this
                // parameter check establish one exact run: every matched
                // field becomes one closure parameter, in source order,
                // before the capture suffix is appended.
                #[cfg(test)]
                let callee = self.generated_unit_call_body_callee(body.static_origin);
                let mut inputs = args
                    .iter()
                    .map(|field| {
                        let field = field
                            .specialized_at("a static Match case closure parameter")?
                            .clone();
                        self.carry_call_input(
                            builder,
                            body.static_origin,
                            LoweringOperand::Specialized(field),
                            #[cfg(test)]
                            GeneratedUnitCallInputCaller::StaticMatchCaseParameter,
                            #[cfg(test)]
                            callee,
                        )
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                #[cfg(any(test, feature = "checked-ih-realization-observation"))]
                let matched_field_words = inputs
                    .iter()
                    .map(|input| match input {
                        LoweringOperand::Carried(word) => Ok(word.word),
                        LoweringOperand::Residual(_) => Err(
                            CraneliftBackendError::ResidualRepresentationRequired {
                                site: "a static Match case parameter observation",
                            },
                        ),
                        LoweringOperand::Specialized(_) => Err(backend_module(LoweringCause::PlannerInvariant,
                            "a static Match case parameter reached the observation as a compile-time operand"
                                .to_string(),
                        )),
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                // The static capture splice (Architect evt_4nbwj150b7532, 3e).
                // The call stays body-keyed: this emission's override table
                // already maps a capturing worker's body to its worker.
                let spliced = self.lower_spliced_closure_captures(
                    builder,
                    body.static_origin,
                    captures,
                    &case_env,
                )?;
                for (capture, word) in spliced.operands.into_iter().zip(spliced.words) {
                    let carried = self.carry_call_input(
                        builder,
                        word.origin(),
                        capture,
                        #[cfg(test)]
                        GeneratedUnitCallInputCaller::StaticMatchCaseCapture,
                        #[cfg(test)]
                        callee,
                    )?;
                    inputs.push(carried);
                }
                #[cfg(any(test, feature = "checked-ih-realization-observation"))]
                record_checked_ih_realization_observation(
                    CheckedIhRealizationObservation::StaticMatchCaseCallAbi {
                        matched_field_count: args.len(),
                        // The call ABI's capture suffix, spliced.
                        capture_count: inputs.len().saturating_sub(args.len()),
                        matched_field_prefix_in_source_order: inputs
                            .iter()
                            .take(args.len())
                            .zip(&matched_field_words)
                            .all(|(input, expected)| {
                                match input {
                                    LoweringOperand::Carried(word) if word.word == *expected => true,
                                    LoweringOperand::Residual(_) => false,
                                    LoweringOperand::Specialized(_) | LoweringOperand::Carried(_) => false,
                                }
                            }),
                    },
                );
                let closure_body = self
                    .child_occurrence(body.static_origin, 0, closure_body)?
                    .static_origin;
                return self.call_declared_unit(
                    builder,
                    closure_body,
                    &inputs,
                    #[cfg(test)]
                    None,
                );
            }
        }
        self.lower_expr(builder, body, &case_env)
    }

    /// The bracket half of a `Construct` at a marked S, kept out of the
    /// recursive `lower_expr` frame. An InPlace region settles here; a
    /// Deferred one is claimed and only its id returns.
    #[inline(never)]
    fn lower_construct_bracket_entry(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        static_origin: StaticOriginId,
        args: &[RuntimeExpr],
        env: &[LoweringEnvironmentBinding],
    ) -> ConstructBracketEntry {
        let physical = match self.checked_placement_owner(self.emitting_function_owner) {
            Ok(owner) => owner,
            Err(error) => return ConstructBracketEntry::Done(Box::new(Err(error))),
        };
        let region = match self.bracket_view.settlement_for(
            static_origin, physical,
        ) {
            Ok(Some(region)) => region.clone(),
            Ok(None) => return ConstructBracketEntry::Unmarked,
            Err(error) => return ConstructBracketEntry::Done(Box::new(Err(error))),
        };
        if self.static_transition_plan
            .response_disposition_at_operation_root(static_origin).is_some() {
            return ConstructBracketEntry::Done(Box::new(Err(backend_module(
                LoweringCause::PlannerInvariant,
                "a marked S acquired an ordinary operation-root disposition".to_string(),
            ))));
        }
        match region.mode() {
            BracketSettlementMode::InPlace if handler_owned_deferred_response_mutation_applies(
                HandlerOwnedDeferredResponseMutation::SuppressBracketInPlaceContinuation,
            ) => ConstructBracketEntry::Unmarked,
            BracketSettlementMode::InPlace | BracketSettlementMode::Deferred if region.row().is_some() => ConstructBracketEntry::Done(Box::new((|| {
                self.require_root_deferred_local_settlement(&region)?;
                let lowered_args = args.iter().enumerate()
                    .map(|(position, arg)| {
                        let arg = self.child_occurrence(static_origin, position, arg)?;
                        self.lower_expr(builder, arg, env)
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                let (body, k_env) =
                    self.settle_bracket_at_source(builder, &region, &lowered_args)?;
                // CAPACITY step 7b follow-up: as at the producer construct.
                if !region.row().is_some_and(|row| row.k_body_origin() == body) {
                    return Err(Self::bracket_error("a settled bracket K is not its row's K body"));
                }
                if let Some(value) = self.transfer_bracket_k(builder, &region, body, &k_env, env)? {
                    return Ok(value);
                }
                let k_body = self.retained_body_occurrence(body)?;
                let entry = SourceBodyEntry::enter(self, body)?;
                let lowered = self.lower_expr(builder, k_body, &k_env);
                entry.release(self);
                lowered
            })())),
            BracketSettlementMode::InPlace => ConstructBracketEntry::Done(Box::new(Err(backend_module(
                LoweringCause::PlannerInvariant,
                "an InPlace bracket has no response row".to_string(),
            )))),
            BracketSettlementMode::Deferred => {
                let claim = self.require_deferred_settlement_driver().and_then(|()| {
                    self.bracket_ledger.consume_settlement(
                        region.id(), region.mode(), region.body_exit(), static_origin,
                    )
                });
                match claim {
                    Ok(()) => ConstructBracketEntry::Claimed(region.id()),
                    Err(error) => ConstructBracketEntry::Done(Box::new(Err(error))),
                }
            }
        }
    }

    /// Close a Deferred settlement claimed by `lower_construct_bracket_entry`
    /// once its constructor has lowered, then return that constructor.
    #[inline(never)]
    fn close_construct_bracket(
        &mut self,
        bracket: Option<BracketSettlementId>,
        constructed: LoweringOperand,
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        let Some(id) = bracket else { return Ok(constructed) };
        let region = self.bracket_view.region(id).ok_or_else(|| backend_module(
            LoweringCause::PlannerInvariant,
            "a claimed bracket settlement has no validated region".to_string(),
        ))?;
        let (outcome_merge, resume) = (region.outcome_merge(), region.resume());
        self.bracket_ledger.consume_outcome_merge(id, outcome_merge)?;
        self.bracket_ledger.consume_resume(id, resume)?;
        Ok(constructed)
    }

    /// Descend through ordinary constructor arguments outside the recursive
    /// dispatch frame; the marked settlement path retains its own ordering.
    #[inline(never)]
    fn lower_construct_arguments(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        static_origin: StaticOriginId,
        args: &[RuntimeExpr],
        env: &[LoweringEnvironmentBinding],
    ) -> Result<std::ops::ControlFlow<LoweringOperand, Vec<LoweringOperand>>, CraneliftBackendError> {
        use std::ops::ControlFlow;
        let mut lowered_args = Vec::with_capacity(args.len());
        for (position, arg) in args.iter().enumerate() {
            let arg = self.child_occurrence(static_origin, position, arg)?;
            let lowered = self.lower_expr(builder, arg, env)?;
            if let Some(dead) = protocol_only_child(&lowered) {
                return Ok(ControlFlow::Break(dead));
            }
            lowered_args.push(lowered);
        }
        Ok(ControlFlow::Continue(lowered_args))
    }

    /// Keep the record field collection out of the recursive dispatcher.
    #[inline(never)]
    fn lower_record_expr(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        static_origin: StaticOriginId,
        fields: &[(String, RuntimeExpr)],
        env: &[LoweringEnvironmentBinding],
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        let lowered_fields = fields
            .iter()
            .enumerate()
            .map(|(position, (name, expr))| {
                let expr = self.child_occurrence(static_origin, position, expr)?;
                Ok((position, name.clone(), self.lower_expr(builder, expr, env)?))
            })
            .collect::<Result<Vec<_>, CraneliftBackendError>>()?;
        let lowered_fields = lowered_fields
            .into_iter()
            .map(|(position, name, value)| {
                Ok(LoweredRecordField {
                    name,
                    // The field schema is resolved at the producer. The name
                    // is compile-time spelling, not its checked identity.
                    identity: Some(
                        self.static_transition_plan
                            .record_field_identity(static_origin, position)?,
                    ),
                    value: value.specialized_at("a record field's value")?,
                })
            })
            .collect::<Result<Vec<_>, CraneliftBackendError>>()?;
        Ok(LoweringOperand::Specialized(Lowered::Record {
            occurrence: Some(self.static_transition_plan.source_aggregate_occurrence_in_body(self.body_raw_owner,
                static_origin,
                PlannedAggregateShape::Record,
            )?),
            fields: lowered_fields,
        }))
    }

    #[inline(never)]
    fn origin_only_bracket_owned_refusal() -> Result<LoweringOperand, CraneliftBackendError> {
        Err(backend_module(
            LoweringCause::PlannerInvariant,
            "a bracket-owned response reached the origin-only operation-root disposition"
                .to_string(),
        ))
    }

    /// Lowers one source occurrence.
    ///
    /// ## The per-variant child-position table
    ///
    /// ⭐ **A child's position is its index in the `children: &[StaticNodeId]`
    /// slice the planner hands to `expression_node` / `expression_seed`** — *not*
    /// the `ordinal` parameter of `plan_expr`, which keys the frame's syntax and
    /// path stores instead. Reading positions off the `plan_expr` call sites
    /// gives the wrong table for every multi-child variant.
    ///
    /// | variant | positions (planner `children` order) |
    /// |---|---|
    /// | `CheckedJoinSite` / `CheckedSubcontinuationFrame` / `CheckedRecursiveInvocation` / `CheckedComputationalIHSlots` / `CheckedComputationalIHInvocation` | `0` = body |
    /// | `Value` / `Var` / `DeclarationRef` / `ImportedDeclarationRef` / `Trap` | no expression children |
    /// | `Let` | `0` = value, `1` = body |
    /// | `If` | `0` = scrutinee, `1` = then, `2` = else |
    /// | `PrimitiveCall` / `Construct` | `i` = `args[i]` |
    /// | `Record` | `i` = `fields[i]`'s value |
    /// | `Project` | `0` = record |
    /// | `Match` | `0` = scrutinee, `1 + i` = `cases[i].body` |
    /// | `ComputationalMatch` | `0` = scrutinee, `1 + i` = `cases[i].body` — ⚠ and it is the **sole** variant whose `entry != occurrence.node` (second axis below) |
    /// | `Closure` | `0` = body |
    /// | `LexicalClosure` | ⚠ `0` = **body**, `1 + i` = `captures[i]` |
    /// | `Call` | `0` = callee, `1 + i` = `args[i]` |
    /// | `Effect` | ⚠ capability present: `0` = `capability.value`, `1 + i` = `args[i]`; absent: `i` = `args[i]` |
    ///
    /// The planner's order and this walk's traversal **agree** on every variant.
    /// Two of them disagree with *declaration field order*, which is the trap a
    /// future author would fall into, so they are marked ⚠ above and again at
    /// their arms:
    ///
    /// 1. `LexicalClosure` declares `captures, params, body` but plans **body
    ///    first**, because the body is planned before the capture sequence.
    /// 2. `Effect`'s capability takes position `0` **only when present**, so the
    ///    argument base is a conditional offset rather than a constant.
    ///
    /// ## ⭐ THE SECOND AXIS: `entry` vs `occurrence`
    ///
    /// Positional agreement does **not** imply that the identity a parent
    /// schedules is the identity that owns the child record. `plan_expr` returns
    /// both (`PlannedExpr { entry, occurrence }`), and the positions above are
    /// always indexed by the **occurrence**.
    ///
    /// | | `entry == occurrence.node`? |
    /// |---|---|
    /// | every variant except `ComputationalMatch` | **yes**, by construction — they all return through `expression_node` |
    /// | `ComputationalMatch` | **no**, and deliberately: its record is seeded on its `SourceReturnResume` while a parent still schedules its scrutinee. It is the SOLE split. |
    ///
    /// ⛔ Passing an `entry` where an `occurrence` belongs is a category error, not
    /// an off-by-one. The seed API takes `&[StaticOriginId]`
    /// so the type now prevents it; do not re-conflate the two axes.
    ///
    /// ⛔ Where the two orders could ever disagree the **planner's** position
    /// wins: the plane's records are already laid out against it.
    #[deny(unreachable_patterns)]
    pub(super) fn lower_expr(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        occurrence: SourceOccurrence<'_>,
        env: &[LoweringEnvironmentBinding],
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        #[cfg(feature = "px8-ds-test-support")]
        crate::cranelift_backend::lowering::source_body_census::note_arrival(
            "lower_expr",
            occurrence.static_origin,
            self.body_raw_owner,
            self.static_transition_plan.source_body_owner(occurrence.static_origin).ok(),
        );
        // Entry 17: a unit-answer Call in a K context's own result walk yields
        // the unit's direct-style answer; the K result seat needs an ITree
        // carrier, so this occurrence is wrapped as `ITree::Ret answer`.
        if matches!(occurrence.expr, RuntimeExpr::Call { .. }) {
            if let Some(&(record, identity)) =
                self.function_local.k_unit_answer_wraps.get(&occurrence.static_origin)
            {
                let wrapped = self
                    .lower_expr_occurrence(builder, occurrence, env)
                    .and_then(|answer| {
                        self.wrap_k_unit_answer(builder, record, identity, answer)
                    });
                if wrapped.is_ok() {
                    check_function_entity_capacity(builder.func, "expression-exit")?;
                }
                return wrapped;
            }
        }
        // Keep the result intact: unpacking and repacking the large operand
        // here adds stack cost at every recursive level in debug builds.
        let lowered = self.lower_expr_occurrence(builder, occurrence, env);
        // Exit seam: code an occurrence emits after its children return lands
        // after every entry check beneath it, so check again on the way out.
        if lowered.is_ok() {
            check_function_entity_capacity(builder.func, "expression-exit")?;
        }
        lowered
    }

    /// Entry 17: allocate the planned `ITree::Ret` node around one unit
    /// answer. A trap passes through unchanged; any operand that is not a
    /// carried answer is refused rather than reinterpreted.
    fn wrap_k_unit_answer(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        record: AggregateOccurrenceId,
        identity: ConstructorIdentity,
        answer: LoweringOperand,
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        let child = match answer {
            LoweringOperand::Carried(word) => word,
            LoweringOperand::Residual(residual) => self.decode_residual_child(builder, residual)?,
            LoweringOperand::Specialized(Lowered::Trap(trap)) => {
                return Ok(LoweringOperand::Specialized(Lowered::Trap(trap)));
            }
            LoweringOperand::Specialized(value) => {
                return Err(backend_module(
                    LoweringCause::PlannerInvariant,
                    format!(
                        "a K context unit-answer Call lowered to a specialized {} rather than a \
                         carried answer",
                        lowered_value_kind(&value),
                    ),
                ));
            }
        };
        let word = self.emit_checked_aggregate_alloc(
            builder,
            GovernedAllocationSite::CarriedConstructor,
            record,
            PlannedAggregateShape::Constructor,
            BoundaryClass::Constructor,
            1,
        )?;
        self.emit_carrier_store_tag_id(builder, word, identity.tag_abi_word()?)?;
        self.emit_carrier_store_field(builder, word, 0, child)?;
        self.register_generated_constructor_authority(identity, word)?;
        Ok(LoweringOperand::Carried(word))
    }

    fn lower_expr_occurrence(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        occurrence: SourceOccurrence<'_>,
        env: &[LoweringEnvironmentBinding],
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        check_function_entity_capacity(builder.func, "expression-entry")?;
        let SourceOccurrence {
            expr,
            static_origin,
        } = occurrence;
        self.enter_source_occurrence_plan(static_origin)?;
        match expr {
            RuntimeExpr::Value(value) => self
                .lower_value(builder, value)
                .map(LoweringOperand::Specialized),
            RuntimeExpr::CheckedBracketFinalizer { body, .. } => {
                let body = self.child_occurrence(static_origin, 0, body)?;
                self.lower_expr(builder, body, env)
            }
            RuntimeExpr::CheckedJoinSite { site_id, body } => {
                if self.active_join_site.replace(*site_id).is_some() {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "NativeJoinPlanV1",
                        "nested checked join occurrence marker",
                    ));
                }
                let body = self.child_occurrence(static_origin, 0, body)?;
                let result = self.lower_expr(builder, body, env);
                if self.active_join_site.take().is_some() {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "NativeJoinPlanV1",
                        "checked join occurrence marker was not consumed",
                    ));
                }
                result
            }
            RuntimeExpr::CheckedSubcontinuationFrame { frame_id, body } => {
                self.enter_checked_subcontinuation_frame(builder, *frame_id)?;
                let body = self.child_occurrence(static_origin, 0, body)?;
                let result = self.lower_expr(builder, body, env);
                if self.active_subcontinuation_frame.take().is_some() {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "OrientedSubcontinuationPlanV1",
                        "checked subcontinuation marker was not consumed by its frame",
                    ));
                }
                result
            }
            RuntimeExpr::CheckedRecursiveInvocation {
                call_template_id,
                body,
                ..
            } => {
                let instance = self.enter_checked_recursive_invocation(
                    builder,
                    static_origin,
                    *call_template_id,
                    body,
                )?;
                let body = self.child_occurrence(static_origin, 0, body)?;
                let result = self.lower_expr(builder, body, env);
                let left = self.leave_checked_recursive_invocation(instance);
                // A body that failed to lower never reached its call, so the marker is still
                // pending; surface the body's own error, not the bookkeeping refusal.
                let value = result?;
                left?;
                Ok(value)
            }
            RuntimeExpr::CheckedComputationalIHSlots { body, .. } => {
                let body = self.child_occurrence(static_origin, 0, body)?;
                self.lower_expr(builder, body, env)
            }
            RuntimeExpr::CheckedComputationalIHInvocation {
                call_template_id,
                kind,
                binder_morphism,
                body,
                ..
            } => {
                // `D8f` — same derivation, same reason.
                let body = self.child_occurrence(static_origin, 0, body)?;
                self.enter_checked_computational_ih_invocation(
                    *call_template_id,
                    *kind,
                    *binder_morphism,
                    body.expr,
                    static_origin,
                    body.static_origin,
                )?;
                let value = self.lower_expr(builder, body, env)?;
                self.finish_checked_computational_ih_marker(value)
            }
            // A `Var` here is a value-producing position, so it accepts only
            // `Value`. A static worker binding fails closed in `value_at`
            // rather than being cloned out as if it were a value.
            RuntimeExpr::Var(index) => {
                #[cfg(test)]
                {
                    if let Some(LoweringEnvironmentBinding::StaticWorker(_)) =
                        env.get(*index as usize)
                    {
                        // Paired: the caller is carried IN the read event, so
                        // no scan can pick up a stale predecessor.
                        crate::cranelift_backend::lowering::record_d2k_owner_event(
                            crate::cranelift_backend::lowering::D2kOwnerEvent::StaticWorkerRead {
                                origin: static_origin,
                                site: "core.rs Var in value position",
                            },
                        );
                    }
                    crate::cranelift_backend::lowering::record_d2k_owner_event(
                        crate::cranelift_backend::lowering::D2kOwnerEvent::ValueAtCaller {
                            site: "core.rs Var in value position",
                        },
                    );
                }
                let binding = env.get(*index as usize).ok_or_else(|| {
                    unsupported(LoweringCause::PlannerInvariant, "Var", format!("no runtime binding for index {index}"))
                })?;
                match binding.value_at("a Var in value position")? {
                    LoweringOperand::Residual(residual) => Ok(LoweringOperand::Carried(
                        self.decode_residual_child(builder, *residual)?,
                    )),
                    operand @ (LoweringOperand::Specialized(_) | LoweringOperand::Carried(_)) => {
                        Ok(operand.clone())
                    }
                }
            }
            RuntimeExpr::PrimitiveCall { primitive, args } => {
                self.lower_primitive_call(builder, primitive, args, static_origin, env)
            }
            RuntimeExpr::Let { value, body } => {
                let value = self.child_occurrence(static_origin, 0, value)?;
                let bound = self.lower_binder(builder, value, env)?;
                // `RT-CONTSRC-PRODUCER-LOCAL` `D4a` — the binder-creation seat.
                // ⭐ The observatory's independent half: the operand and the
                // occurrence that creates it are both in hand HERE, with no
                // environment index involved. Test-only; production is
                // unchanged.
                #[cfg(test)]
                if crate::cranelift_backend::lowering::d4a_armed() {
                    crate::cranelift_backend::lowering::d4a_record_created(
                        value.static_origin,
                        crate::cranelift_backend::lowering::d4a_describe_binding(Some(&bound)),
                    );
                }
                // The two short-circuits below are value-shaped, so they read
                // through the binding rather than around it. A static worker
                // binding is neither a backedge nor a trap, so it falls
                // through to the ordinary installation.
                if let LoweringEnvironmentBinding::Value(lowered_value) = &bound {
                    if match &lowered_value {
                        LoweringOperand::Specialized(Lowered::RecursiveBackedge) => true,
                        LoweringOperand::Residual(_) => false,
                        LoweringOperand::Specialized(_) | LoweringOperand::Carried(_) => false,
                    } {
                        return Ok(LoweringOperand::Specialized(Lowered::RecursiveBackedge));
                    }
                    match lowered_value {
                        LoweringOperand::Specialized(Lowered::Trap(trap)) => {
                            return Ok(LoweringOperand::Specialized(Lowered::Trap(trap.clone())));
                        }
                        LoweringOperand::Residual(_) => {}
                        LoweringOperand::Specialized(_) | LoweringOperand::Carried(_) => {}
                    }
                }
                let mut body_env = vec![bound];
                body_env.extend_from_slice(env);
                let body = self.child_occurrence(static_origin, 1, body)?;
                self.lower_expr(builder, body, &body_env)
            }
            RuntimeExpr::If {
                scrutinee,
                then_expr,
                else_expr,
            } => {
                let scrutinee = self.child_occurrence(static_origin, 0, scrutinee)?;
                let then_expr = self.child_occurrence(static_origin, 1, then_expr)?;
                let else_expr = self.child_occurrence(static_origin, 2, else_expr)?;
                let lowered_scrutinee = self.lower_expr(builder, scrutinee, env)?;
                let (value, known) = match MatchScrutinee::classify(lowered_scrutinee) {
                    MatchScrutinee::Bool { value, known } => (value, known),
                    backedge @ MatchScrutinee::RecursiveBackedge => return Ok(backedge.into_operand()),
                    MatchScrutinee::Carried(_)
                    | MatchScrutinee::Residual(_)
                    | MatchScrutinee::HostResult { .. }
                    | MatchScrutinee::BorrowedOption { .. }
                    | MatchScrutinee::BorrowedNativeValue { .. }
                    | MatchScrutinee::DynamicConstructor(_)
                    | MatchScrutinee::BoundedNat(_)
                    | MatchScrutinee::StructuralNat(_)
                    | MatchScrutinee::ProcessExitStatus { .. }
                    | MatchScrutinee::Constructor { .. }
                    | MatchScrutinee::Opaque(_) => return Err(unsupported(LoweringCause::Fragment,
                        "If",
                        "branch lowering requires a Bool scrutinee",
                    )),
                };
                if let Some(scrutinee) = known {
                    let unselected = if scrutinee { else_expr } else { then_expr };
                    self.disposition_statically_unselected_source_subtree(
                        unselected.static_origin,
                        super::joins::UnselectedRootSeat::KnownBoolIf,
                    )?;
                    return if scrutinee {
                        self.lower_expr(builder, then_expr, env)
                    } else {
                        self.lower_expr(builder, else_expr, env)
                    };
                }
                let join_plan = self.consumed_join_plan_token(static_origin)?;
                let then_block = builder.create_block();
                let else_block = builder.create_block();
                let merge = join_plan
                    .has_continuing_predecessor
                    .then(|| builder.create_block());
                if let Some(merge) = merge {
                    self.append_planned_join_params(builder, merge, &join_plan);
                }
                builder.ins().brif(value, then_block, &[], else_block, &[]);
                let mut merge_kind = None;
                let mut terminal_trap = None;
                for (block, arm) in [(then_block, then_expr), (else_block, else_expr)] {
                    builder.switch_to_block(block);
                    let lowered = self.lower_expr(builder, arm, env)?;
                    match &lowered {
                        LoweringOperand::Specialized(Lowered::Trap(trap)) => {
                            terminal_trap.get_or_insert_with(|| trap.clone());
                        }
                        LoweringOperand::Residual(_) => {}
                        LoweringOperand::Specialized(_) | LoweringOperand::Carried(_) => {}
                    }
                    if self.seal_source_trap_branch(builder, &lowered)? {
                        continue;
                    }
                    let merge = merge.ok_or_else(|| {
                        backend_module(LoweringCause::PlannerInvariant,
                            "join plan omitted an If merge despite a continuing predecessor"
                                .to_string(),
                        )
                    })?;
                    self.jump_planned_join_arm(
                        builder,
                        merge,
                        &join_plan,
                        arm.static_origin,
                        lowered,
                        &mut merge_kind,
                        "If",
                    )?;
                }
                let Some(merge) = merge else {
                    let unreachable = builder.create_block();
                    builder.switch_to_block(unreachable);
                    let trap = terminal_trap.ok_or_else(|| {
                        backend_module(LoweringCause::PlannerInvariant,
                            "If join omitted both a continuing predecessor and a source trap"
                                .to_string(),
                        )
                    })?;
                    return Ok(LoweringOperand::Specialized(Lowered::Trap(trap)));
                };
                self.finish_planned_join(builder, merge, &join_plan, merge_kind, "If")
            }
            RuntimeExpr::Construct { constructor, args } => {
                self.lower_expression_construct(builder, static_origin, constructor, args, env)
            }
            RuntimeExpr::Match { scrutinee, cases, default, borrowed_lane } => {
                self.lower_runtime_match_expr(builder, static_origin, scrutinee, cases, *borrowed_lane, default, env)
            }
            RuntimeExpr::ComputationalMatch {
                scrutinee,
                cases,
                default,
            } => {
                let scrutinee = self.child_occurrence(static_origin, 0, scrutinee)?;
                self.lower_computational_match_expr(
                    builder,
                    scrutinee,
                    cases,
                    default,
                    static_origin,
                    env,
                    env,
                )
            }
            RuntimeExpr::Record { fields } => {
                self.lower_record_expr(builder, static_origin, fields, env)
            }
            RuntimeExpr::Project { record, field } => {
                let record = self.child_occurrence(static_origin, 0, record)?;
                let lowered_record = self.lower_expr(builder, record, env)?;
                // ⭐ `D4`'s two-phase arm. ⛔ No wildcard over the phase: a
                // third `LoweringOperand` inhabitant must break compilation
                // here rather than silently taking whichever arm a `_` had
                // swallowed (`§2g`, `D5`).
                match lowered_record {
                    // ── the CARRIED route — `record_field` at runtime ──────
                    LoweringOperand::Carried(word) => {
                        // ⭐ `D1`/`D2`: the key is the artifact-static field
                        // identity of **this `Project` occurrence**, from the
                        // one authority the producer's `store_name` also used.
                        //
                        // ⚠ The `field` **string** is deliberately NOT the key.
                        // It is the compile-time spelling; keying on it would be
                        // the second derivation `D2` forbids — and it is also
                        // what makes `AC-C5` work, because a record whose fields
                        // are reordered relative to declaration still projects
                        // correctly when the lookup is by interned name rather
                        // than by position.
                        let identity = self
                            .static_transition_plan
                            .project_field_identity(static_origin)?
                            .name_abi_word()?;
                        let selected = self.emit_carrier_record_field(builder, word, identity)?;
                        // ⭐ `§2g`, verbatim: *"projected children remain
                        // `Carried`."* ⛔ Not materialized into a `Lowered`
                        // template — that is the wall itself.
                        Ok(LoweringOperand::Carried(selected))
                    }
                    LoweringOperand::Residual(_) => return Err(
                        CraneliftBackendError::ResidualRepresentationRequired {
                            site: "ordinary source Record projection",
                        },
                    ),
                    // ── the pre-existing SPECIALIZED route, unchanged ──────
                    LoweringOperand::Specialized(lowered) => {
                        // Borrowed ingress supplies only Bytes and the
                        // ProcessInput/List/Prod constructors, never a record
                        // (Pair is a Sigma and erases to Record). A
                        // process-family match still binds a borrowed leaf for
                        // a list whose element is a record; that leaf cannot run.
                        // Fail closed in it rather than refusing the unit, as
                        // primitive.rs and abort_borrowed_match already do.
                        if matches!(lowered, Lowered::BorrowedNativeValue { .. }) {
                            let failure = builder.ins().iconst(types::I64, -1);
                            builder.ins().return_(&[failure]);
                            self.record_checked_frame_terminal(builder, FrameTerminalKind::Abort)?;
                            let unreachable = builder.create_block();
                            builder.switch_to_block(unreachable);
                            // Hand on what the Carried route of this arm yields
                            // for a projected field, so the rest of this dead
                            // leaf lowers like the live carried leaf. A Trap here
                            // is Opaque to every scrutinee classifier and has no
                            // planner identity. The word never executes.
                            let dead = builder.ins().iconst(types::I64, 0);
                            return Ok(LoweringOperand::Carried(CarriedBoundaryWord { word: dead }));
                        }
                        let Lowered::Record { fields, .. } = lowered else {
                            return Err(unsupported(LoweringCause::Fragment,
                                "Project",
                                "record projection needs a record value",
                            ));
                        };
                        fields
                            .into_iter()
                            .find_map(|held| (held.name == *field).then_some(held.value))
                            .map(LoweringOperand::Specialized)
                            .ok_or_else(|| unsupported(LoweringCause::Fragment, "Project", format!("missing field {field}")))
                    }
                }
            }
            // Site 1 of 3. The occurrence's own origin is in scope here, so the
            // body's origin is `child(_, 0)` — determined, not searched for.
            // ⭐ The origin is now the *whole* carrier: the body is not cloned into
            // the closure at all, and the term is recovered from the plan by this
            // name when a call site re-lowers it. The clone this site used to make
            // was the second authority the chain exists to remove.
            RuntimeExpr::Closure {
                captures,
                params,
                body,
            } => {
                let body = self.child_occurrence(static_origin, 0, body)?;
                let lowered_captures = captures
                    .iter()
                    .map(|symbol| {
                        // Seed captures are resolved to JIT-time ground values,
                        // so this arm asserts the phase; there is no carried
                        // seed capture for it to lose.
                        self.lower_seed_capture(builder, symbol)
                            .map(LoweringOperand::Specialized)
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                // A seed capture is a symbol, not a lexical child, so it has
                // no occurrence of its own; its word names this closure's.
                let words = vec![SplicedCaptureWord::Literal { origin: static_origin }; lowered_captures.len()];
                Ok(LoweringOperand::Specialized(Lowered::Closure {
                    captures: lowered_captures,
                    words,
                    params: params.clone(),
                    body: body.static_origin,
                    boundary_environment: None,
                    // Seed captures are ground values, never a static run.
                    worker: None,
                }))
            }
            // D7, site 2 of 3.
            //
            // ⚠ HAZARD 1 (D3): the planner plans the **body first** and the
            // capture sequence after it, so body is position `0` and capture *i*
            // is `1 + i` — the declaration order (`captures, params, body`) is
            // NOT the child order. Evaluation order below is unchanged: the
            // captures are still lowered before the body is retained.
            RuntimeExpr::LexicalClosure {
                captures,
                params,
                body,
            } => {
                let body = self.child_occurrence(static_origin, 0, body)?;
                // The static capture splice, then the worker it is the ABI of
                // (Architect evt_4nbwj150b7532, 3e). Without a capturing
                // worker the splice lowers every capture as a value, exactly
                // as before, and the worker is `None`.
                let spliced = self.lower_spliced_closure_captures(builder, static_origin, captures, env)?;
                let worker = self.spliced_closure_worker(static_origin, &spliced)?;
                self.finish_lowered_lexical_closure(
                    static_origin,
                    body.static_origin,
                    params,
                    spliced.operands,
                    spliced.words,
                    worker,
                )
            }
            RuntimeExpr::DeclarationRef { symbol } => {
                self.lower_declaration_ref(builder, static_origin, symbol)
            }
            RuntimeExpr::ImportedDeclarationRef {
                symbol,
                dependency,
                dependency_semantic_hash,
            } => Err(unsupported(LoweringCause::Fragment,
                "ImportedDeclarationRef",
                format!(
                    "imported declaration {symbol} from {dependency} @ {dependency_semantic_hash} requires dependency linking"
                ),
            )),
            RuntimeExpr::Call { callee, args } => {
                self.lower_expression_call(builder, static_origin, callee, args, env)
            }
            RuntimeExpr::Trap(trap) => Ok(LoweringOperand::Specialized(Lowered::Trap(trap.clone()))),
            // ⚠ HAZARD 2 (D3): the capability occupies child position `0` **only
            // when present**, so the argument base is `1` with a capability and
            // `0` without it. A constant base would mis-key every argument of
            // every capability-carrying effect, and nothing in the types would
            // notice.
            RuntimeExpr::Effect {
                family,
                operation,
                capability,
                args,
                ..
            } if self.process_object => self.lower_process_host_effect(
                builder,
                family,
                *operation,
                capability.as_ref(),
                args,
                static_origin,
                env,
            ),
            RuntimeExpr::Effect { family, operation, .. } => Err(unsupported(LoweringCause::Fragment,
                "Effect",
                format!(
                    "effect {family}.{} is not modeled in the supported native subset",
                    *operation as u16
                ),
            )),
        }
    }

    #[inline(never)]
    fn finish_lowered_lexical_closure(
        &mut self,
        static_origin: StaticOriginId,
        body_origin: StaticOriginId,
        params: &[String],
        captures: Vec<LoweringOperand>,
        words: Vec<SplicedCaptureWord>,
        worker: Option<ClosureArgumentSpecializationId>,
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        #[cfg(feature = "px8-ds-test-support")]
        super::record_returned_vis_lexical_captures(
            &self.static_transition_plan,
            static_origin,
            &captures,
            self.function_local.grafted_spine_scope,
        )?;
        // ⭐⭐ **`D7` — THE closure-capture cell, and the seat the
        // framed reaching row stops at.**
        //
        // A lexical capture reaches this closure at its own phase, and a
        // capture that arrived through a declared ABI slot is `Carried`.
        // The former `specialized_operands_at` fold demanded a
        // compile-time template for every one of them, so a lawfully
        // mixed environment had no representation at all and refused
        // here — even when, as measured, the enclosing aggregate stays a
        // specialized template and nothing ever crosses a boundary.
        //
        // ⛔ Storing the operands unchanged does not make the capsule
        // transferable. `boundary_transfer_admissibility` still refuses
        // the outer closure **before** descending into these captures,
        // so a carried capture cannot become a way to reach the carrier
        // through a callable that is itself refused.
        //
        // ⭐ The gate runs on the MIXED case only, and the scoping is
        // deliberate. An all-specialized lexical closure is the
        // pre-existing shape and does not require a planner-issued
        // worker template to exist at all; demanding one would reject
        // programs this node never touched. A runtime-word capture,
        // whether K or R, creates the obligation by committing the callee
        // to loading an exact activation-frame slot.
        if captures.iter().any(|capture| match capture {
            LoweringOperand::Carried(_) => true,
            LoweringOperand::Residual(_) => true,
            LoweringOperand::Specialized(_) => false,
        }) {
            self.validate_retained_callable_capture_contract(
                static_origin,
                body_origin,
                AbiCaptureProvenance::Lexical,
                params.len(),
                &captures,
            )?;
        }
        let boundary_environment =
            self.boundary_closure_environment_record(static_origin)?;
        Ok(LoweringOperand::Specialized(Lowered::Closure {
            captures,
            words,
            params: params.to_vec(),
            body: body_origin,
            boundary_environment,
            worker,
        }))
    }

    #[inline(never)]
    #[track_caller]
    fn lower_expression_call(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        static_origin: StaticOriginId,
        callee: &RuntimeExpr,
        args: &[RuntimeExpr],
        env: &[LoweringEnvironmentBinding],
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        let join_plan = self.consumed_join_plan_token(static_origin)?;
        let callee = self.child_occurrence(static_origin, 0, callee)?;
        // **`D3` -- THE SOLE CONSUMER of a static worker binding.**
        //
        // Only a `Call` whose callee is an exact `Var` resolving to
        // `StaticWorker` may consume one, and this is the only place
        // that reads the arm without going through `value_at`. It sits
        // ahead of every other callee route precisely so the binding is
        // consumed here or fails closed everywhere else: a `Var`
        // resolving to `Value` falls through to the pre-existing paths
        // untouched.
        if let RuntimeExpr::Var(index) = callee.expr {
            if let Some(LoweringEnvironmentBinding::StaticWorker(worker)) =
                env.get(*index as usize)
            {
                let worker = worker.clone();
                // `D2k-1b-i` — the terminal disposition. A worker that
                // reaches this arm is consumed; the conservation close
                // counts it against the fields a static elimination
                // rebound.
                self.static_worker_fields
                    .note_consuming_call(worker.transport, static_origin, self.defining_function_id)?;
                #[cfg(test)]
                crate::cranelift_backend::lowering::record_d2k_owner_event(
                    crate::cranelift_backend::lowering::D2kOwnerEvent::StaticWorkerCallConsumed {
                        origin: static_origin,
                    },
                );
                // **`D5a` — the checked-IH marker is consumed HERE, on
                // the application, before a single instruction of it is
                // emitted.** Every identity is cross-checked against the
                // checked plan first; a refusal leaves the marker
                // pending so closeout still fails closed.
                // `D8f` — the occurrence of THIS call, so a marker is
                // consumed only by the application the plan issued it
                // for. An ordinary selected-argument call reaching this
                // seat with a marker pending leaves it pending.
                let pending = self.pending_computational_ih_call;
                let disposition = self.consume_checked_ih_marker_at_static_worker_call(
                    u64::from(*index),
                    args.len(),
                    static_origin,
                )?;
                if let Some(pending) = pending {
                    if let Some(environment) = self
                        .materialize_checked_ih_static_worker_application(
                            builder,
                            pending,
                            disposition,
                            &worker,
                        )?
                    {
                        return Ok(environment.into_operand());
                    }
                }
                return self.call_static_worker(
                    builder,
                    &worker,
                    args,
                    static_origin,
                    env,
                );
            }
        }
        {
            // **`RT-SEED-CALL-PORT` `D2` — the callee-position seed
            // unit** (Architect `evt_7p8dmg1rez02c`).
            //
            // This is the `LexicalClosure` arm below applied one form
            // over, and it differs in exactly one thing: the capture
            // MATERIAL. A `Closure`'s captures are seed symbols
            // resolved out of the explicit seed environment, so they go
            // through `lower_seed_capture` and never through
            // `child_occurrence`/`lower_expr`. That is the same
            // `Seed`/`Lexical` split the declaration-body arm already
            // makes; this reaches it from call position.
            //
            // Deliberately NOT routed through `Lowered::
            // DeclarationClosure` below: a literal callee has no
            // declaration reference, no symbol identity and no
            // checked-call template, so there is nothing for the
            // identity join to validate. The unit transport is reused;
            // the declaration-specific identity route is not.
            //
            // No `Constructor`/`Record` capture environment is
            // synthesized and no aggregate is allocated, so the
            // campaign doc's Trap 5 preflight obligation is VACUOUS
            // here. Recorded rather than discharged, and no token is
            // minted -- a per-unit token would manufacture state this
            // mechanism does not have.
            if let RuntimeExpr::Closure {
                captures,
                params,
                body,
            } = callee.expr
            {
                if params.len() != args.len() {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "Call",
                        format!(
                            "closure expects {} args but call provides {}",
                            params.len(),
                            args.len()
                        ),
                    ));
                }
                let closure_origin = callee.static_origin;
                #[cfg(test)]
                let callee_body_origin =
                    self.generated_unit_call_body_callee(closure_origin);
                let mut inputs = Vec::with_capacity(args.len());
                for (position, argument) in args.iter().enumerate() {
                    let argument = self.child_occurrence(static_origin, 1 + position, argument)?;
                    let lowered = self.lower_expr(builder, argument, env)?;
                    if let Some(dead) = protocol_only_child(&lowered) {
                        return Ok(dead);
                    }
                    let carried = self.carry_call_input(
                        builder,
                        argument.static_origin,
                        lowered,
                        #[cfg(test)]
                        GeneratedUnitCallInputCaller::SourceClosureArgument,
                        #[cfg(test)]
                        callee_body_origin,
                    )?;
                    inputs.push(carried);
                }
                // Capture SOURCE order, appended after the full
                // parameter run: the callee unit's ABI inputs are
                // `Parameter ++ Capture`, and the two runs are not
                // interchangeable even when their arities coincide.
                inputs.extend(
                    captures
                        .iter()
                        .map(|capture| {
                            // Seed captures resolve to JIT-time ground
                            // values, so this asserts the phase rather
                            // than preserving one. There is no carried
                            // seed capture to lose, which is why these
                            // do not go through `carry_call_input`.
                            self.lower_seed_capture(builder, capture)
                                .map(LoweringOperand::Specialized)
                        })
                        .collect::<Result<Vec<_>, _>>()?,
                );
                // The planner plans the body FIRST, so the body is the
                // closure's child `0`. A `Closure`'s captures are
                // symbols rather than expressions, so unlike the
                // lexical form they occupy no child slots at all.
                let body = self
                    .child_occurrence(closure_origin, 0, body)?
                    .static_origin;
                // Counted at the HANDOFF point, AFTER arity and every
                // capture have resolved: an arity or capture refusal
                // leaves this at zero, so the count means "this arm
                // resolved its inputs and handed them to the typed call
                // path" rather than "the arm was entered".
                //
                // It does NOT mean a call instruction exists. The
                // transport below can still refuse, so pair the count
                // with the run's outcome before claiming emission.
                #[cfg(test)]
                SEED_CALLEE_UNIT_PORTS.with(|calls| calls.set(calls.get() + 1));
                return self.with_grafted_spine_call_source(static_origin, |this| {
                    this.call_declared_unit(
                        builder,
                        body,
                        &inputs,
                        #[cfg(test)]
                        None,
                    )
                });
            }
            if let RuntimeExpr::LexicalClosure {
                captures,
                params,
                body,
            } = callee.expr
            {
                if params.len() != args.len() {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "Call",
                        format!(
                            "closure expects {} args but call provides {}",
                            params.len(),
                            args.len()
                        ),
                    ));
                }
                let closure_origin = callee.static_origin;
                #[cfg(test)]
                let callee_body_origin =
                    self.generated_unit_call_body_callee(closure_origin);
                // ⭐ **Each input crosses the boundary at ITS OWN
                // caller-side occurrence.** The exact origins are
                // already issued two lines up — `child_occurrence` for
                // every argument and every capture — and the
                // predecessor threw them away, leaving
                // `call_declared_unit_target` to transfer whatever
                // arrived specialized at `target.origin`, the callee's
                // scheduling entry. Nothing new is derived here and no
                // body is searched; the answer the planner already gave
                // is simply carried through to the transfer.
                let mut inputs = Vec::with_capacity(args.len());
                for (position, argument) in args.iter().enumerate() {
                    let argument = self.child_occurrence(static_origin, 1 + position, argument)?;
                    let lowered = self.lower_expr(builder, argument, env)?;
                    if let Some(dead) = protocol_only_child(&lowered) {
                        return Ok(dead);
                    }
                    let carried = self.carry_call_input(
                        builder,
                        argument.static_origin,
                        lowered,
                        #[cfg(test)]
                        GeneratedUnitCallInputCaller::SourceLexicalClosureArgument,
                        #[cfg(test)]
                        callee_body_origin,
                    )?;
                    inputs.push(carried);
                }
                // The static capture splice (Architect evt_4nbwj150b7532, 3e).
                // The call stays body-keyed: this emission's override table
                // already maps a capturing worker's body to its worker.
                let spliced = self.lower_spliced_closure_captures(builder, closure_origin, captures, env)?;
                for (capture, word) in spliced.operands.into_iter().zip(spliced.words) {
                    let carried = self.carry_call_input(
                        builder,
                        word.origin(),
                        capture,
                        #[cfg(test)]
                        GeneratedUnitCallInputCaller::SourceLexicalClosureCapture,
                        #[cfg(test)]
                        callee_body_origin,
                    )?;
                    inputs.push(carried);
                }
                let body = self
                    .child_occurrence(closure_origin, 0, body)?
                    .static_origin;
                return self.with_grafted_spine_call_source(static_origin, |this| {
                    this.call_declared_unit(
                        builder,
                        body,
                        &inputs,
                        #[cfg(test)]
                        None,
                    )
                });
            }
        }
        let lowered_callee = self.lower_expr(builder, callee, env)?;
        match lowered_callee {
            LoweringOperand::Specialized(Lowered::DeclarationClosure {
                reference,
                symbol,
                captures,
                params,
                body,
            }) => {
                // `RT-DECL-CLOSURE-PORT` `D4`, consumer 1 of 3 -- the
                // ordinary lowering route.
                let mut call_args = Vec::with_capacity(args.len());
                for (position, argument) in args.iter().enumerate() {
                    let argument = self.child_occurrence(static_origin, 1 + position, argument)?;
                    let argument = self.lower_declaration_argument(builder, reference, position, argument, env)?;
                    if let LoweringEnvironmentBinding::Value(value) = &argument {
                        if let Some(dead) = protocol_only_child(value) {
                            return Ok(dead);
                        }
                    }
                    call_args.push(argument);
                }
                let args = call_args;
                self.with_grafted_spine_call_source(static_origin, |this| {
                    this.call_declaration_closure_unit(
                        builder, reference, &symbol, &params, captures, args,
                    )
                })
            }
            LoweringOperand::Specialized(Lowered::Closure {
                captures,
                words: _,
                params,
                body,
                boundary_environment,
                worker,
            }) => {
                let mut call_inputs = Vec::with_capacity(args.len());
                for (position, arg) in args.iter().enumerate() {
                    let arg = self.child_occurrence(static_origin, 1 + position, arg)?;
                    let lowered = self.lower_expr(builder, arg, env)?;
                    if let Some(dead) = protocol_only_child(&lowered) {
                        return Ok(dead);
                    }
                    let carried = match lowered {
                        LoweringOperand::Carried(word) => LoweringOperand::Carried(word),
                        LoweringOperand::Residual(residual) => LoweringOperand::Residual(residual),
                        LoweringOperand::Specialized(value) => {
                            LoweringOperand::Carried(self.transfer_into_carrier(
                                builder,
                                arg.static_origin,
                                &value,
                            )?)
                        }
                    };
                    call_inputs.push(carried);
                }
                if params.len() != call_inputs.len() {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "Call",
                        format!(
                            "closure expects {} args but call provides {}",
                            params.len(),
                            call_inputs.len()
                        ),
                    ));
                }
                // Two roles, as above. A lexical closure's body sees
                // exactly its arguments and captures, so the
                // environment role is the bare installation with no
                // enclosing spine behind it.
                call_inputs.extend(captures);
                self.with_grafted_spine_call_source(static_origin, |this| {
                    this.invoke_specialized_closure(
                        builder,
                        boundary_environment,
                        worker,
                        body,
                        &call_inputs,
                    )
                })
            }
            LoweringOperand::Specialized(
                mut callee @ Lowered::ComputationalRecursorClosure { .. },
            ) => {
                let checked_ih_invocation =
                    self.mint_checked_computational_ih_instance(&mut callee)?;
                let (base, boundary) = decompose_computational_recursor(
                    LoweringOperand::Specialized(callee),
                );
                let (activation, invocation) = boundary.expect(
                    "recursor closure carries an invocation segment",
                );
                let recursive_unit_body = invocation.recursive_unit_body;
                // `D5a` checkpoint 4 step 1 — read the retained source
                // coordinates BEFORE the segment is installed, beside the
                // existing pre-move field read. Both are facts of the
                // invocation, so both are taken while it is still in hand
                // rather than reconstructed afterwards.
                let carried_coordinates =
                    CarriedInvocationCoordinates::of(&invocation)?;
                if !recursor_invocation_is_checked(&invocation) {
                    validate_recursor_invocation_segment(&invocation)?;
                }
                let dynamic_splice_edges =
                    self.take_dynamic_splice_edges(&invocation)?;
                let installed = compose_oriented_subcontinuation(
                    self.oriented_subcontinuation_plan.as_ref(),
                    checked_ih_invocation
                        .or_else(|| self.active_recursive_invocations.last().copied()),
                    activation,
                    invocation,
                    dynamic_splice_edges,
                )?;
                let mut frames = installed_oriented_eliminator_frames(&installed);
                frames.push(EliminatorFrame::InvocationReturn(self.mint_invocation_return_boundary()));
                // ⭐⭐ `AC-C4` — the carried residual on the direct
                // `lower_expr` call route.
                if let LoweringOperand::Carried(word) = base {
                    if let Some(body) = recursive_unit_body {
                        let inputs = args
                            .iter()
                            .enumerate()
                            .map(|(position, arg)| {
                                let arg = self.child_occurrence(
                                    static_origin,
                                    1 + position,
                                    arg,
                                )?;
                                self.lower_expr(builder, arg, env)
                            })
                            .collect::<Result<Vec<_>, _>>()?;
                        self.enter_oriented_semantic_region(installed.checked);
                        let coordinates = carried_coordinates;
                        let result = self
                            .with_grafted_spine_call_source(static_origin, |this| {
                                this.call_selected_recursive_position_unit(
                                    builder, body, Some(coordinates), None,
                                    |_, _, _| Ok(inputs.clone()),
                                )
                            })
                            .and_then(|value| {
                                self.lower_computational_match_value_composed(
                                    builder,
                                    RoutedAnswer::direct(value),
                                    &frames,
                                )
                            });
                        self.leave_oriented_semantic_region(installed.checked);
                        return result;
                    }
                    Self::reject_carried_residual_arguments(args.len())?;
                    self.enter_oriented_semantic_region(installed.checked);
                    let result = self.lower_computational_match_value_composed(
                        builder,
                        RoutedAnswer::direct(LoweringOperand::Carried(word)),
                        &frames,
                    );
                    self.leave_oriented_semantic_region(installed.checked);
                    return result;
                }
                let base =
                    base.specialized_at("a recursor residual in a direct call")?;
                if let Lowered::BoundedNat(predecessor) = base {
                    if !args.is_empty() {
                        return Err(unsupported(LoweringCause::Fragment,
                            "BoundedNat",
                            "structural Nat recursive hypothesis takes no arguments",
                        ));
                    }
                    self.enter_oriented_semantic_region(installed.checked);
                    let result = self.lower_bounded_nat_computational(
                        builder,
                        predecessor,
                        false,
                        &frames,
                    );
                    self.leave_oriented_semantic_region(installed.checked);
                    return result;
                }
                let Lowered::Closure {
                    captures,
                    words: _,
                    params,
                    body,
                    boundary_environment,
                    worker,
                } = base
                else {
                    return Err(unsupported(LoweringCause::Fragment,
                        "ComputationalMatch",
                        "recursive constructor field is not a closure",
                    ));
                };
                Self::refuse_unrouted_boundary_environment(
                    boundary_environment.is_some(),
                )?;
                Self::refuse_unrouted_closure_worker(worker)?;
                let mut call_inputs = args
                    .iter()
                    .enumerate()
                    .map(|(position, arg)| {
                        let arg =
                            self.child_occurrence(static_origin, 1 + position, arg)?;
                        self.lower_expr(builder, arg, env)
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                if params.len() != call_inputs.len() {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ComputationalMatch",
                        format!(
                            "recursive field expects {} args but call provides {}",
                            params.len(),
                            call_inputs.len()
                        ),
                    ));
                }
                // Two roles, as above: ordered unit-call inputs, or an
                // environment prefix. Only the second is bound.
                call_inputs.extend(captures);
                self.enter_oriented_semantic_region(installed.checked);
                let coordinates = carried_coordinates;
                let result = self
                    .with_grafted_spine_call_source(static_origin, |this| {
                        this.call_declared_recursive_position_unit(
                            builder,
                            body,
                            &call_inputs,
                            Some(coordinates),
                            None,
                        )
                    })
                    .and_then(|value| {
                        self.lower_computational_match_value_composed(
                            builder,
                            RoutedAnswer::direct(value),
                            &frames,
                        )
                    });
                self.leave_oriented_semantic_region(installed.checked);
                result
            }
            LoweringOperand::Specialized(_) | LoweringOperand::Carried(_) => {
                Err(unsupported(LoweringCause::Fragment, "Call", "callee is not a closure"))
            }
            LoweringOperand::Residual(_) => {
                Err(unsupported(LoweringCause::Fragment, "Call", "callee is not a closure"))
            }
        }
    }

    #[inline(never)]
    #[track_caller]
    fn lower_expression_construct(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        static_origin: StaticOriginId,
        constructor: &String,
        args: &[RuntimeExpr],
        env: &[LoweringEnvironmentBinding],
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        self.lowered_construct_origins.insert(static_origin);
        self.function_local.lowered_construct_origins.insert(static_origin);
        if self.function_local.unselected_calls_settled
            && self.function_local.statically_unselected_calls.iter()
                .any(|identity| identity.producer_construct_origin() == static_origin)
        {
            return Err(backend_module(
                LoweringCause::PlannerInvariant,
                "a statically unselected continuation call's producer Construct was lowered after \
                 its owner's closeout settled it".to_string(),
            ));
        }
        // Kept out of this recursive frame: only a claimed Deferred
        // settlement's Copy id stays live across the arm below.
        let bracket = match self.lower_construct_bracket_entry(
            builder, static_origin, args, env,
        ) {
            ConstructBracketEntry::Done(result) => return *result,
            ConstructBracketEntry::Claimed(id) => Some(id),
            ConstructBracketEntry::Unmarked => None,
        };
        // Recut §7 total match (AC-2) over the response classify verdict.
        // No catch-all: adding a ResponseDisposition variant reddens the
        // build here.
        use crate::cranelift_backend::planning::{ResponseDisposition, StaticResponseSite};
        match self
            .static_transition_plan
            .response_disposition_at_operation_root(static_origin)
        {
            // A response root is compiler control only in a function
            // whose incoming callers are all retargeted to its owner.
            // A row at this root alone does not license the placeholder.
            Some(ResponseDisposition::Specialized)
                if self.function_local.static_response_owner.is_none() =>
            {
                let scope = self.function_local.grafted_spine_scope.ok_or_else(|| {
                    backend_module(LoweringCause::PlannerInvariant, "a response operation root is lowered outside a defined function scope".to_string())
                })?;
                let site = StaticResponseSite::OperationRoot(static_origin);
                if self.static_transition_plan
                    .static_response_placeholder_licensed(site, scope)?
                    && !self.static_transition_plan.relay_drive_operation_root(
                        static_origin, self.defining_emission_owner,
                    )?
                {
                    return Ok(LoweringOperand::Specialized(
                        Lowered::StaticResponseDeferred { site },
                    ));
                }
                // Unlicensed: the root lowers ordinarily rather than
                // supplying a placeholder without an owner retarget.
            }
            // Only the keyed bracket query mints BracketOwned. An
            // origin-only query yielding it has collapsed distinct
            // settlement instances at one S; ordinary lowering here
            // would bypass the settlement. Child 3 replaces this arm.
            Some(ResponseDisposition::BracketOwned(_)) => {
                return Self::origin_only_bracket_owned_refusal();
            }
            // Deferred (R3): the residual falls through to the ordinary
            // Construct arm below -- main's pre-WP lowering, the exact path
            // that compiled and ran at 4a088d8aa, no placeholder/owner. A
            // Specialized root INSIDE its owner and a non-response Construct
            // also lower normally.
            Some(ResponseDisposition::Specialized)
            | Some(ResponseDisposition::Deferred)
            | None => {}
        }
        #[cfg(test)]
        crate::cranelift_backend::lowering::record_d2k_owner_event(
            crate::cranelift_backend::lowering::D2kOwnerEvent::ConstructEntered {
                origin: static_origin,
                constructor: constructor.clone(),
            },
        );
        // `D2k-1b-i` — RECOGNITION RUNS BEFORE ANY ARGUMENT IS
        // LOWERED. That ordering is the mechanism, not a style: the
        // lookup emits nothing, so when it answers "worker" no
        // value-producing read has been taken and there is nothing for
        // `value_at` to have refused. This was the first armed
        // dispatch; `RT-SRCMACHINE-CTOR-RECOGNITION-ARM` added the
        // source-machine dispatch to this same classifier and
        // template. The two `Construct` producers in
        // `lower_computational_producer_expr` stay fail-closed at
        // `value_at` for now, which is a refusal rather than a partial
        // descent.
        let recognized = Self::recognized_constructor_worker_fields(args, env);
        if recognized.iter().any(Option::is_some) {
            let constructed = self.static_worker_constructor_template(
                builder, static_origin, constructor, args, &recognized, env,
            )?;
            return self.close_construct_bracket(
                bracket, LoweringOperand::Specialized(constructed));
        }
        let lowered_args = match self.lower_construct_arguments(builder, static_origin, args, env)? {
            std::ops::ControlFlow::Break(dead) => return Ok(dead),
            std::ops::ControlFlow::Continue(args) => args,
        };
        if lowered_args
            .iter()
            .any(|arg| matches!(arg, LoweringOperand::Specialized(Lowered::RecursiveBackedge)))
        {
            return Ok(LoweringOperand::Specialized(Lowered::RecursiveBackedge));
        }
        if let Some(row) = self
            .static_transition_plan
            .deferred_response_at_vis(static_origin)?
        {
            if self
                .static_transition_plan
                .admitted_deferred_handler_owner(&row)?
                .is_some_and(|owner| self.defining_emission_owner == Some(owner))
            {
                if let Some(owner) = self.defining_emission_owner {
                    if self
                        .static_transition_plan
                        .relay_drive_pair(static_origin, owner)?
                        .is_some()
                    {
                        return Err(backend(BackendFailure::PlannerInvariant(format!(
                            "relay: pair minted for a source the handler-owned Deferred drive consumes (arm 16783-admitted, vis {static_origin:?}, owner {owner:?})",
                        ))));
                    }
                }
                // Transfer contract: when the planner records a Transfer
                // resumption for this Vis and owner, K runs at the transfer
                // target and returns its raw result, which is performed
                // there. This Construct is that result, so it is built, not
                // driven. A missing record (the unit-less P1 route) keeps the
                // drive, and an AtHandler record keeps its path and refusal.
                let transfer_performs_elsewhere = match self.defining_emission_owner {
                    Some(owner) => self
                        .static_transition_plan
                        .handler_resumption_at_vis(static_origin, owner)?
                        .is_some_and(|record| {
                            record.execution
                                == crate::cranelift_backend::planning::PlannedResumptionExecution::Transfer
                        }),
                    None => false,
                };
                if !transfer_performs_elsewhere
                    && !handler_owned_deferred_response_mutation_applies(
                        HandlerOwnedDeferredResponseMutation::SuppressLocalContinuationDrive,
                    )
                {
                    return self.drive_handler_owned_deferred_response(
                        builder,
                        static_origin,
                        &lowered_args,
                        &row,
                        None,
                    );
                }
            }
        }
        if lowered_args.is_empty()
            && (constructor == &self.process_symbols.bool_true
                || constructor == &self.process_symbols.bool_false)
        {
            let known = constructor == &self.process_symbols.bool_true;
            return Ok(LoweringOperand::Specialized(Lowered::Bool {
                value: builder.ins().iconst(types::I64, i64::from(known)),
                known: Some(known),
            }));
        }
        if constructor == &self.process_symbols.nat_zero && lowered_args.is_empty() {
            return Ok(LoweringOperand::Specialized(Lowered::StructuralNat(StructuralNatV1 {
                value: builder.ins().iconst(types::I64, 0),
            })));
        }
        if constructor == &self.process_symbols.nat_suc {
            if let [argument] = lowered_args.as_slice() {
                let predecessor = match argument {
                    LoweringOperand::Specialized(Lowered::StructuralNat(predecessor)) => {
                        Some(predecessor)
                    }
                    LoweringOperand::Residual(_) => None,
                    LoweringOperand::Specialized(_) | LoweringOperand::Carried(_) => None,
                };
                if let Some(predecessor) = predecessor {
                    return Ok(LoweringOperand::Specialized(Lowered::StructuralNat(
                        StructuralNatV1 {
                            value: builder.ins().iadd_imm(predecessor.value, 1),
                        },
                    )));
                }
            }
        }
        self.record_pending_vis_construct(
            builder, static_origin, constructor, &lowered_args,
        )?;
        if lowered_args.iter().any(|argument| match argument {
            LoweringOperand::Carried(_) => true,
            LoweringOperand::Residual(_) => true,
            LoweringOperand::Specialized(_) => false,
        }) {
            let constructed = self.transfer_constructor_operands(
                builder, static_origin, constructor, &lowered_args, Some(env),
            )?;
            return self.close_construct_bracket(
                bracket, LoweringOperand::Carried(constructed));
        }
        let template = Lowered::Constructor {
            constructor: constructor.clone(),
            synthesized_identity: Some(
                self.static_transition_plan
                    .constructor_symbol_identity(static_origin)?,
            ),
            // `D7` -- the allocation lane is the second fact resolved
            // at the producer and carried with the template.
            occurrence: Some(self.static_transition_plan.source_aggregate_occurrence_in_body(self.body_raw_owner,
                static_origin,
                PlannedAggregateShape::Constructor,
            )?),
            args: specialized_constructor_fields_at(
                &lowered_args,
                "a constructor argument",
            )?,
        };
        let constructed = if self.constructor_template_obligated(&template)? {
            LoweringOperand::Carried(self.transfer_constructor_operands(
                builder, static_origin, constructor, &lowered_args, Some(env),
            )?)
        } else {
            LoweringOperand::Specialized(template)
        };
        self.close_construct_bracket(bracket, constructed)
    }

    fn lower_declaration_ref(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        reference_origin: StaticOriginId,
        symbol: &RuntimeSymbol,
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        let declaration = self
            .declarations
            .get(symbol.as_str())
            .copied()
            .ok_or_else(|| {
                unsupported(LoweringCause::PlannerInvariant,
                    "DeclarationRef",
                    format!("{symbol} is not present in the exact RuntimeProgram"),
                )
            })?;
        let RuntimeDeclarationKind::Transparent { body } = &declaration.kind else {
            return Err(unsupported(LoweringCause::Fragment,
                "DeclarationRef",
                format!("{symbol} is not an executable transparent declaration"),
            ));
        };
        // D6/D7: a `DeclarationRef` is a childless leaf, and the declaration's
        // body is a **separately planned** source occurrence, reachable by name.
        // That is why this construction site needs no threading — and why it must
        // not suggest the two `lower_expr` closure arms are nearly done. Only
        // transparent declarations are planned, which is exactly the set that
        // survives the rejection above, so a missing occurrence is a planner bug.
        let declaration_origin = self
            .static_transition_plan
            .declaration_occurrence_origin(symbol.as_str())
            .ok_or_else(|| {
                // A planner invariant, not a capacity limit: this declaration is
                // transparent, so the planner planned it.
                backend(BackendFailure::PlannerInvariant(format!(
                    "transparent declaration {symbol} has no planned source occurrence"
                )))
            })?;
        // ⭐⭐ **`RT-DECL-CLOSURE-PORT` `D4` — BOTH closure seed forms retain a
        // compiler-only callable binding, and evaluating the naked
        // `DeclarationRef` never calls the unit.**
        //
        // ⚠ Before `D4` only the `Closure` arm produced a binding here. A
        // `LexicalClosure`-bodied declaration fell through to the
        // `FunctionizedUnits` arm below and was called with `&[]` — an empty
        // input slice against a unit that declares this declaration's
        // parameters and captures. That call was unreachable in production
        // (the declaration still took the retired monolithic route) but it was
        // wrong-arity by construction, and
        // "unreachable today" is not the property this needs.
        //
        // ⚠ The two arms differ in their capture MATERIAL and only there.
        // `Closure` captures are seed symbols resolved out of seed material;
        // `LexicalClosure` captures are expressions of the declaration's own
        // body. That is the `Seed` / `Lexical` split `D3` established at the
        // ABI boundary, reaching the same distinction one layer up.
        let seed_binding = match body {
            RuntimeExpr::Closure {
                captures,
                params,
                body,
            } => {
                let body = self.child_occurrence(declaration_origin, 0, body)?;
                let captures = captures
                    .iter()
                    .map(|capture| {
                        // Seed captures resolve to JIT-time ground values, so
                        // this arm ASSERTS the phase rather than preserving
                        // one: there is no carried seed capture to lose.
                        self.lower_seed_capture(builder, capture)
                            .map(LoweringOperand::Specialized)
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                Some((captures, params.clone(), body.static_origin))
            }
            RuntimeExpr::LexicalClosure {
                captures,
                params,
                body,
            } => {
                // ⚠ HAZARD (`D3`): the planner plans the body FIRST and the
                // capture sequence after it, so body is child `0` and capture
                // *i* is child `1 + i` — the declaration order
                // (`captures, params, body`) is NOT the child order.
                let body = self.child_occurrence(declaration_origin, 0, body)?;
                let captures = captures
                    .iter()
                    .enumerate()
                    .map(|(position, capture)| {
                        let capture =
                            self.child_occurrence(declaration_origin, 1 + position, capture)?;
                        // ⛔ The EMPTY environment, not the reference site's.
                        // A declaration body is closed — that is why the
                        // recursive-descent arm below lowers it with `&[]` too
                        // — so a capture expression of this closure cannot see,
                        // and must not be able to see, whatever bindings happen
                        // to be live where the declaration was referenced.
                        self.lower_expr(builder, capture, &[])
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                // `D7` — a declaration closure's LEXICAL captures reach it at
                // their own phases, exactly as a lexical closure's do, so they
                // are stored unchanged. The former `specialized_operands_at`
                // fold here is the same narrowing removed at the lexical sites.
                Some((captures, params.clone(), body.static_origin))
            }
            _ => None,
        };
        if let Some((captures, params, body)) = seed_binding {
            return Ok(LoweringOperand::Specialized(Lowered::DeclarationClosure {
                reference: reference_origin,
                symbol: symbol.clone(),
                captures,
                params,
                body,
            }));
        }
        {
            // ⛔⛔ **The empty-input call, and the guard that keeps it lawful.**
            //
            // Reaching here means this declaration's body is not a closure
            // seed, so its scheduling entry IS its unit and the call genuinely
            // takes no inputs. The planner decided the same thing
            // independently — from the declaration's *planned occurrence*, not
            // from the `RuntimeExpr` arm matched above — and recorded it. ⇒ The
            // two derivations are cross-checked here, so a callable target can
            // only reach this `&[]` call if the planner and the lowering
            // disagree about what the declaration is, which fails closed rather
            // than emitting a wrong-arity call.
            let class = self
                .static_transition_plan
                .declaration_call_target_class(reference_origin)
                .ok_or_else(|| {
                    backend(BackendFailure::PlannerInvariant(format!(
                        "declaration reference to {symbol} has no planned call target class"
                    )))
                })?;
            if class != DeclarationCallTargetClass::SchedulingEntry {
                return Err(backend(BackendFailure::PlannerInvariant(format!(
                    "declaration {symbol} lowers as a zero-input thunk but its planned call \
                     targets a declaration-owned callable unit"
                ))));
            }
            self.call_declared_declaration_unit(builder, reference_origin, &[], None)
        }
    }








}

/// Which environment a `D3b` resolution's index is an index INTO, and what root
/// provenance it carries. ⛔ Two fields, not one: the index alone cannot say
/// which environment it belongs to, and that is the conflation the closed
/// availability sum exists to prevent.
#[derive(Clone, Copy, Debug)]
struct ContinuationImmediateResolution {
    immediate_slot: u32,
    root: ContinuationImmediateRoot,
}

#[derive(Clone, Copy, Debug)]
enum ContinuationImmediateRoot {
    EntryAbi {
        source_owner: PredeclaredFunctionId,
        source_abi_position: u32,
    },
    /// ⛔ Carries no position, deliberately. A producer-local value has no ABI
    /// position in any environment, and a field here would be a place for one to
    /// be invented.
    ProducerLocal,
}

/// **`D3b` re-cut — the exact occurrence the direct-emission consumer stands at.**
///
/// ⛔ A `CurrentLexical` claim counts binders at ONE seat. Presenting it at a
/// different occurrence would read an index derived at one depth as if it held
/// at another, so the consumer carries its own seat and refuses a claim keyed
/// elsewhere.
#[derive(Clone, Copy, Debug)]
pub(super) struct ContinuationDirectEmissionSeat {
    pub(super) producer_result_origin: StaticOriginId,
    pub(super) emission_origin: StaticOriginId,
}

/// The index a claim carries, whichever environment it names. **Mutation
/// support only.**
///
/// ⛔ Deliberately NOT available to production. Reading "the index" without
/// first answering "which environment" is the conflation the claim sum exists
/// to prevent; a mutation is allowed to ask it precisely because its job is to
/// corrupt the index while leaving the environment intact, so that what the
/// consumer catches is the index and not a shape mismatch.
#[cfg(test)]
fn d3b_claim_index(claim: ContinuationEnvironmentClaim) -> u32 {
    match claim {
        ContinuationEnvironmentClaim::CurrentLexical {
            nearest_alias_index,
            ..
        }
        | ContinuationEnvironmentClaim::ClosureArgumentLexical {
            nearest_alias_index,
            ..
        } => nearest_alias_index,
        ContinuationEnvironmentClaim::EntryFrame { declared_slot, .. } => declared_slot,
    }
}

/// Replace a claim's index, preserving its environment and every identity field.
/// **Mutation support only** — see [`d3b_claim_index`].
#[cfg(test)]
fn d3b_replace_claim_index(
    claim: ContinuationEnvironmentClaim,
    index: u32,
) -> ContinuationEnvironmentClaim {
    match claim {
        ContinuationEnvironmentClaim::CurrentLexical {
            emission_owner,
            producer_result_origin,
            emission_origin,
            lexical_environment_origin,
            nearest_alias_index: _,
        } => ContinuationEnvironmentClaim::CurrentLexical {
            emission_owner,
            producer_result_origin,
            emission_origin,
            lexical_environment_origin,
            nearest_alias_index: index,
        },
        ContinuationEnvironmentClaim::ClosureArgumentLexical {
            specialization,
            producer_result_origin,
            emission_origin,
            lexical_environment_origin,
            nearest_alias_index: _,
        } => ContinuationEnvironmentClaim::ClosureArgumentLexical {
            specialization,
            producer_result_origin,
            emission_origin,
            lexical_environment_origin,
            nearest_alias_index: index,
        },
        ContinuationEnvironmentClaim::EntryFrame { frame, .. } => {
            ContinuationEnvironmentClaim::EntryFrame {
                frame,
                declared_slot: index,
            }
        }
    }
}

/// What the bracket half of a `Construct` left for `lower_expr` to do.
enum ConstructBracketEntry {
    Unmarked,
    Done(Box<Result<LoweringOperand, CraneliftBackendError>>),
    Claimed(BracketSettlementId),
}
