//! Typed, well-nested control graph for generated Cranelift units.
//!
//! This graph is deliberately produced from finished Cranelift functions. It
//! records opaque function-local node names only after every `Inst` has been
//! checked against the `Function` that owns it. No Cranelift entity, symbol,
//! declaration ordinal, or module function number crosses into the graph.

use std::collections::{BTreeMap, BTreeSet};

use cranelift_codegen::flowgraph::ControlFlowGraph;
use cranelift_codegen::ir::{
    condcodes::IntCC, Block, ExternalName, Function, Inst, InstructionData, Opcode, ValueDef,
};
use cranelift_module::FuncId;

use super::planning::{
    ContinuationContextId, ContinuationSpecializationId, PredeclaredFunctionId,
    StaticContinuationFusionId, StaticOriginId, StaticResponseOwnerId,
};
use super::surface::{BackendFailure, CraneliftBackendError};

fn graph_error(reason: impl Into<String>) -> CraneliftBackendError {
    CraneliftBackendError::Backend(BackendFailure::Module { reason: reason.into(), cause: crate::cranelift_backend::surface::LoweringCause::PlannerInvariant })
}

/// Whether a generated-unit `return` carries a status provably nonzero on
/// entry to its block: a nonzero `iconst`, or the status-propagation form
/// (the block's single predecessor is `brif (icmp_imm ne s, 0)` whose
/// then-edge, and only that edge, enters the block, and the return returns
/// `s`). Every other return is a success exit, fail-closed.
fn return_status_is_abort(
    func: &Function,
    cfg: &ControlFlowGraph,
    block: Block,
    inst: Inst,
) -> Result<bool, CraneliftBackendError> {
    let [status] = func.dfg.inst_args(inst) else {
        return Err(graph_error(
            "a generated-unit return does not carry exactly one status word",
        ));
    };
    let status = func.dfg.resolve_aliases(*status);
    if let ValueDef::Result(def, _) = func.dfg.value_def(status) {
        if let InstructionData::UnaryImm { opcode: Opcode::Iconst, imm } = func.dfg.insts[def] {
            return Ok(imm.bits() != 0);
        }
    }
    let mut preds = cfg.pred_iter(block);
    let (Some(pred), None) = (preds.next(), preds.next()) else {
        return Ok(false);
    };
    let InstructionData::Brif { arg, blocks: [then_call, else_call], .. } = func.dfg.insts[pred.inst]
    else {
        return Ok(false);
    };
    if then_call.block(&func.dfg.value_lists) != block
        || else_call.block(&func.dfg.value_lists) == block
    {
        return Ok(false);
    }
    let ValueDef::Result(cmp, _) = func.dfg.value_def(func.dfg.resolve_aliases(arg)) else {
        return Ok(false);
    };
    Ok(matches!(func.dfg.insts[cmp],
        InstructionData::IntCompareImm {
            opcode: Opcode::IcmpImm, cond: IntCC::NotEqual, arg: tested, imm,
        } if imm.bits() == 0 && func.dfg.resolve_aliases(tested) == status
    ))
}

fn graph_capacity_error(reason: impl Into<String>) -> CraneliftBackendError {
    CraneliftBackendError::Backend(BackendFailure::Module { reason: reason.into(), cause: crate::cranelift_backend::surface::LoweringCause::Capacity })
}

/// The five sealed generated-unit families.
///
/// There is intentionally no open or numeric variant. Adding a sixth family
/// makes every exhaustive match over this type fail to compile until that
/// family's entry, exit, calls, returns and terminals are accounted for.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) enum GraftedSpineFunctionScope {
    Predeclared(PredeclaredFunctionId),
    Continuation(ContinuationSpecializationId),
    Response(StaticResponseOwnerId),
    ContinuationContext(ContinuationContextId),
    Fusion(StaticContinuationFusionId),
}

impl GraftedSpineFunctionScope {
    fn has_continuation_entry(self) -> bool {
        match self {
            Self::Predeclared(_) | Self::Response(_) | Self::Fusion(_) => false,
            Self::Continuation(_) | Self::ContinuationContext(_) => true,
        }
    }
}

/// An opaque node name meaningful only together with its typed function scope.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) struct GraftedSpineNode {
    scope: GraftedSpineFunctionScope,
    local: GraftedSpineLocalNodeId,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct GraftedSpineLocalNodeId(u32);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GraftedSpineNodeKind {
    FunctionEntry,
    ContinuationEntry,
    Body,
    CallerLocalCall,
    CallReturn { call: GraftedSpineLocalNodeId },
    FunctionExit,
    /// A generated-unit return whose status word is provably nonzero: an
    /// abort sink. It has no edge to `FunctionExit`, so it never sets
    /// `can_exit` (CAPACITY step 7, Architect M-c ruling).
    AbortExit,
    TerminalDispatch,
}

/// One generated-unit call observed at its actual `builder.ins().call` seam.
///
/// `inst` is transient: it is accepted only by `observe_emitted_function`,
/// validated against that one function, translated to an opaque local node,
/// and then dropped.
#[derive(Clone, Copy, Debug)]
pub(in crate::cranelift_backend) struct PendingGraftedSpineCall {
    inst: Inst,
    source: Option<StaticOriginId>,
    kind: GraftedSpineEntryKind,
}

impl PendingGraftedSpineCall {
    pub(in crate::cranelift_backend) fn new(
        inst: Inst,
        source: Option<StaticOriginId>,
        kind: GraftedSpineEntryKind,
    ) -> Self {
        Self { inst, source, kind }
    }
}

/// How an attributed call enters its target. Recorded by the emitting seat,
/// never inferred from the graph (CAPACITY, Architect PX8-F exit ruling).
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) enum GraftedSpineEntryKind {
    /// The caller consumes no value from the callee. A seed must not leave a
    /// finite well-nested path unconsumed.
    Dispatch,
    /// The caller consumes the callee's success return as a value (the
    /// checked-IH transport). That return is the delivery.
    ValueReturning,
}

/// One planner-derived validation row (CAPACITY step 7, Architect stop-A
/// ruling). A specialized row is keyed by its response owner as well as its
/// `(member, expected_source)`: two owners' rows may share one vis and one
/// producer call, and keying on the pair alone collapses them into one
/// member with two lawful terminals. A deferred row has no owner.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) enum GraftedSpineValidationRow {
    Specialized {
        owner: StaticResponseOwnerId,
        member: StaticOriginId,
        expected_source: StaticOriginId,
    },
    Deferred {
        member: StaticOriginId,
        expected_source: StaticOriginId,
    },
}

// `query` is the only reader, and its callers are test-support observation.
#[cfg_attr(not(any(test, feature = "px8-ds-test-support")), allow(dead_code))]
impl GraftedSpineValidationRow {
    fn member(self) -> StaticOriginId {
        match self {
            Self::Specialized { member, .. } | Self::Deferred { member, .. } => member,
        }
    }

    fn expected_source(self) -> StaticOriginId {
        match self {
            Self::Specialized { expected_source, .. } | Self::Deferred { expected_source, .. } => {
                expected_source
            }
        }
    }

    #[cfg(any(test, feature = "px8-ds-test-support"))]
    fn expected_source_mut(&mut self) -> &mut StaticOriginId {
        match self {
            Self::Specialized { expected_source, .. } | Self::Deferred { expected_source, .. } => {
                expected_source
            }
        }
    }

    #[cfg(any(test, feature = "px8-ds-test-support"))]
    fn owner_ordinal(self) -> Option<u32> {
        match self {
            Self::Specialized { owner, .. } => Some(owner.ordinal()),
            Self::Deferred { .. } => None,
        }
    }
}

/// One host terminal observed independently at the emitted dispatch call.
#[derive(Clone, Copy, Debug)]
pub(in crate::cranelift_backend) struct PendingGraftedSpineTerminal {
    inst: Inst,
    member: StaticOriginId,
    body: StaticOriginId,
    /// A value supplied from the existing `AbiSlotKind::Control` lane. The
    /// precursor never emits or transports one; `None` is the behavior-inert
    /// observation available before D0 installs its affine member words.
    control_word: Option<u64>,
}

impl PendingGraftedSpineTerminal {
    pub(in crate::cranelift_backend) fn new(
        inst: Inst,
        member: StaticOriginId,
        body: StaticOriginId,
    ) -> Self {
        Self {
            inst,
            member,
            body,
            control_word: None,
        }
    }

    /// Bind an observation to the word already carried in
    /// `AbiSlotKind::Control`. This records no second token and emits nothing.
    pub(in crate::cranelift_backend) fn with_control_word(
        inst: Inst,
        member: StaticOriginId,
        body: StaticOriginId,
        control_word: u64,
    ) -> Self {
        Self {
            inst,
            member,
            body,
            control_word: Some(control_word),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct IntraFunctionEdge {
    from: GraftedSpineLocalNodeId,
    to: GraftedSpineLocalNodeId,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GraftedSpineCall {
    caller: GraftedSpineFunctionScope,
    source: Option<StaticOriginId>,
    kind: GraftedSpineEntryKind,
    call: GraftedSpineLocalNodeId,
    return_site: GraftedSpineLocalNodeId,
    target: GraftedSpineFunctionScope,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GraftedSpineTerminal {
    member: StaticOriginId,
    body: StaticOriginId,
    /// The emitted Function that observed this terminal. Validation selects
    /// a specialized row's terminal by this field, never by its node.
    scope: GraftedSpineFunctionScope,
    node: GraftedSpineNode,
    control_word: Option<u64>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct GraftedSpineFunctionGraph {
    scope: GraftedSpineFunctionScope,
    entry: GraftedSpineLocalNodeId,
    continuation_entry: Option<GraftedSpineLocalNodeId>,
    exit: GraftedSpineLocalNodeId,
    nodes: BTreeMap<GraftedSpineLocalNodeId, GraftedSpineNodeKind>,
    flow: BTreeSet<IntraFunctionEdge>,
    calls: Vec<GraftedSpineCall>,
    terminals: Vec<GraftedSpineTerminal>,
}

impl GraftedSpineFunctionGraph {
    fn node(&self, local: GraftedSpineLocalNodeId) -> GraftedSpineNode {
        GraftedSpineNode {
            scope: self.scope,
            local,
        }
    }
}

/// One typed interprocedural edge. These edges are descriptive; realizability
/// is computed with matched call/return summaries rather than ordinary graph
/// transitive closure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum GraftedSpineTypedEdge {
    IntraFunction {
        from: GraftedSpineNode,
        to: GraftedSpineNode,
    },
    CallToEntry {
        call: GraftedSpineNode,
        entry: GraftedSpineNode,
    },
    CalleeExitToExactReturn {
        exit: GraftedSpineNode,
        call: GraftedSpineNode,
        return_site: GraftedSpineNode,
    },
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) struct GraftedSpineSeedEdge {
    pub(in crate::cranelift_backend) source: StaticOriginId,
    pub(in crate::cranelift_backend) kind: GraftedSpineEntryKind,
    pub(in crate::cranelift_backend) call: GraftedSpineNode,
    pub(in crate::cranelift_backend) target: GraftedSpineFunctionScope,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) struct GraftedSpineRealizableSummary {
    pub(in crate::cranelift_backend) call: GraftedSpineNode,
    pub(in crate::cranelift_backend) return_site: GraftedSpineNode,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct GraftedSpineQuery {
    pub(in crate::cranelift_backend) seeds: Vec<GraftedSpineSeedEdge>,
    pub(in crate::cranelift_backend) terminal: GraftedSpineNode,
    pub(in crate::cranelift_backend) terminal_member: StaticOriginId,
    pub(in crate::cranelift_backend) terminal_body: StaticOriginId,
    pub(in crate::cranelift_backend) summaries: Vec<GraftedSpineRealizableSummary>,
}

#[cfg(any(test, feature = "px8-ds-test-support"))]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GraftedSpineValidationMutation {
    Exact,
    /// Records only the terminal population (member, body, node, control
    /// word): no validation query and no topology rendering. Applies no
    /// mutation.
    TerminalsOnly,
    /// Queries every planner row instead of only the sorted first, and
    /// records topology and terminals as `Exact` does. Applies no mutation.
    AllRows,
    SubstituteExpectedSource {
        /// The response owner of a specialized row; `None` names a deferred row.
        owner: Option<u32>,
        member: u32,
        original: u32,
        replacement: u32,
    },
}

#[cfg(any(test, feature = "px8-ds-test-support"))]
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct GraftedSpineObservedTerminal {
    pub member: u32,
    pub body: u32,
    pub node: String,
    pub control_word: Option<u64>,
}

#[cfg(any(test, feature = "px8-ds-test-support"))]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GraftedSpineValidationObservation {
    /// The response owner of a specialized row; `None` for a deferred row.
    pub owner: Option<u32>,
    pub member: u32,
    pub expected_source: u32,
    pub outcome: Result<(), String>,
}

#[cfg(any(test, feature = "px8-ds-test-support"))]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GraftedSpineActualLoweringObservation {
    pub topology: Vec<String>,
    pub terminals: Vec<GraftedSpineObservedTerminal>,
    pub validations: Vec<GraftedSpineValidationObservation>,
}

#[cfg(any(test, feature = "px8-ds-test-support"))]
thread_local! {
    static GRAFTED_SPINE_VALIDATION_MUTATION:
        std::cell::Cell<Option<GraftedSpineValidationMutation>> = const {
            std::cell::Cell::new(None)
        };
    static GRAFTED_SPINE_VALIDATION_MUTATION_APPLICATIONS: std::cell::Cell<usize> =
        const { std::cell::Cell::new(0) };
    static GRAFTED_SPINE_ACTUAL_LOWERING_OBSERVATIONS:
        std::cell::RefCell<Vec<GraftedSpineActualLoweringObservation>> = const {
            std::cell::RefCell::new(Vec::new())
        };
}

#[cfg(any(test, feature = "px8-ds-test-support"))]
pub fn with_grafted_spine_validation_mutation<T>(
    mutation: GraftedSpineValidationMutation,
    operation: impl FnOnce() -> T,
) -> (T, Vec<GraftedSpineActualLoweringObservation>, usize) {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            GRAFTED_SPINE_VALIDATION_MUTATION.with(|active| active.set(None));
            GRAFTED_SPINE_VALIDATION_MUTATION_APPLICATIONS.with(|count| count.set(0));
            GRAFTED_SPINE_ACTUAL_LOWERING_OBSERVATIONS
                .with(|observations| observations.borrow_mut().clear());
        }
    }

    GRAFTED_SPINE_ACTUAL_LOWERING_OBSERVATIONS
        .with(|observations| observations.borrow_mut().clear());
    GRAFTED_SPINE_VALIDATION_MUTATION_APPLICATIONS.with(|count| count.set(0));
    GRAFTED_SPINE_VALIDATION_MUTATION.with(|active| active.set(Some(mutation)));
    let reset = Reset;
    let result = operation();
    let observations = GRAFTED_SPINE_ACTUAL_LOWERING_OBSERVATIONS
        .with(|recorded| std::mem::take(&mut *recorded.borrow_mut()));
    let applications = GRAFTED_SPINE_VALIDATION_MUTATION_APPLICATIONS.with(std::cell::Cell::get);
    drop(reset);
    (result, observations, applications)
}

fn prepare_validation_inputs(
    validation_inputs: impl IntoIterator<Item = GraftedSpineValidationRow>,
) -> Vec<GraftedSpineValidationRow> {
    #[allow(unused_mut)]
    let mut inputs = validation_inputs
        .into_iter()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    #[cfg(any(test, feature = "px8-ds-test-support"))]
    if let Some(mutation) = GRAFTED_SPINE_VALIDATION_MUTATION.with(std::cell::Cell::get) {
        for row in &mut inputs {
            match mutation {
                GraftedSpineValidationMutation::Exact
                | GraftedSpineValidationMutation::TerminalsOnly
                | GraftedSpineValidationMutation::AllRows => {}
                GraftedSpineValidationMutation::SubstituteExpectedSource {
                    owner: selected_owner,
                    member: selected_member,
                    original,
                    replacement,
                } if row.owner_ordinal() == selected_owner
                    && row.member().observation_ordinal() == selected_member
                    && row.expected_source().observation_ordinal() == original =>
                {
                    *row.expected_source_mut() =
                        StaticOriginId::for_validation_observation(replacement);
                    GRAFTED_SPINE_VALIDATION_MUTATION_APPLICATIONS.with(|count| {
                        count.set(
                            count
                                .get()
                                .checked_add(1)
                                .expect("the grafted-spine validation mutation count fits usize"),
                        )
                    });
                }
                GraftedSpineValidationMutation::SubstituteExpectedSource { .. } => {}
            }
        }
    }
    inputs
}

/// Artifact-wide graph builder. Its expected population is the declaration
/// bundle, while its observed population is the five body-definition passes.
#[derive(Default)]
pub(in crate::cranelift_backend) struct GraftedSpineControlGraphBuilder {
    expected: BTreeSet<GraftedSpineFunctionScope>,
    validation_inputs: Vec<GraftedSpineValidationRow>,
    functions: BTreeMap<GraftedSpineFunctionScope, GraftedSpineFunctionGraph>,
}

impl GraftedSpineControlGraphBuilder {
    pub(in crate::cranelift_backend) fn new(
        expected: impl IntoIterator<Item = GraftedSpineFunctionScope>,
        validation_inputs: impl IntoIterator<Item = GraftedSpineValidationRow>,
    ) -> Result<Self, CraneliftBackendError> {
        let mut closed = BTreeSet::new();
        for scope in expected {
            if !closed.insert(scope) {
                return Err(graph_error(format!(
                    "the grafted-spine declaration population repeats typed scope {scope:?}"
                )));
            }
        }
        Ok(Self {
            expected: closed,
            validation_inputs: prepare_validation_inputs(validation_inputs),
            functions: BTreeMap::new(),
        })
    }

    /// Translate a finished Function that recorded no abort terminal.
    #[cfg(test)]
    fn observe_emitted_function(
        &mut self,
        scope: GraftedSpineFunctionScope,
        func: &Function,
        pending_calls: Vec<PendingGraftedSpineCall>,
        pending_terminals: Vec<PendingGraftedSpineTerminal>,
        resolve_target: impl Fn(FuncId) -> Option<GraftedSpineFunctionScope>,
    ) -> Result<(), CraneliftBackendError> {
        self.observe_emitted_function_with_abort_records(
            scope,
            func,
            pending_calls,
            pending_terminals,
            Vec::new(),
            resolve_target,
        )
    }

    /// Translate one finished Function. `abort_records` lists the last
    /// instruction of each block whose emitting call recorded
    /// `FrameTerminalKind::Abort`; a return among them is an abort exit
    /// whatever its status word holds (calls.rs returns status zero with
    /// TrapWord set). The class comes from the emitting call, never from the
    /// status word alone.
    pub(in crate::cranelift_backend) fn observe_emitted_function_with_abort_records(
        &mut self,
        scope: GraftedSpineFunctionScope,
        func: &Function,
        pending_calls: Vec<PendingGraftedSpineCall>,
        pending_terminals: Vec<PendingGraftedSpineTerminal>,
        abort_records: Vec<Inst>,
        resolve_target: impl Fn(FuncId) -> Option<GraftedSpineFunctionScope>,
    ) -> Result<(), CraneliftBackendError> {
        if !self.expected.contains(&scope) {
            return Err(graph_error(format!(
                "finished generated function {scope:?} was absent from the sealed declaration population"
            )));
        }
        if self.functions.contains_key(&scope) {
            return Err(graph_error(format!(
                "generated function {scope:?} was recorded twice in the grafted spine"
            )));
        }

        let layout_insts = func
            .layout
            .blocks()
            .flat_map(|block| func.layout.block_insts(block))
            .collect::<BTreeSet<_>>();
        let mut calls_by_inst = BTreeMap::new();
        for pending in pending_calls {
            if !layout_insts.contains(&pending.inst) {
                return Err(graph_error(
                    "a grafted-spine call instruction does not belong to its recorded Function",
                ));
            }
            if func.dfg.insts[pending.inst].opcode() != Opcode::Call {
                return Err(graph_error(
                    "a grafted-spine call observation does not name a direct call instruction",
                ));
            }
            if calls_by_inst.insert(pending.inst, pending).is_some() {
                return Err(graph_error(
                    "one caller-local instruction was recorded as two generated-unit calls",
                ));
            }
        }
        let mut terminals_by_inst = BTreeMap::new();
        for pending in pending_terminals {
            if !layout_insts.contains(&pending.inst) {
                return Err(graph_error(
                    "a grafted-spine terminal instruction does not belong to its recorded Function",
                ));
            }
            if func.dfg.insts[pending.inst].opcode() != Opcode::Call {
                return Err(graph_error(
                    "a grafted-spine terminal observation does not name a direct dispatch call",
                ));
            }
            terminals_by_inst
                .entry(pending.inst)
                .or_insert_with(Vec::new)
                .push(pending);
        }
        let mut abort_returns = BTreeSet::new();
        for inst in abort_records {
            if !layout_insts.contains(&inst) {
                return Err(graph_error(
                    "a recorded abort terminal does not belong to its recorded Function",
                ));
            }
            abort_returns.insert(inst);
        }
        if calls_by_inst
            .keys()
            .any(|inst| terminals_by_inst.contains_key(inst))
        {
            return Err(graph_error(
                "one instruction cannot be both a generated-unit call and a host terminal",
            ));
        }

        let mut next = 0u32;
        let mut nodes = BTreeMap::new();
        let mut allocate = |kind, nodes: &mut BTreeMap<_, _>| {
            let id = GraftedSpineLocalNodeId(next);
            next = next.checked_add(1).ok_or_else(|| {
                graph_capacity_error("one generated function exhausted grafted-spine local node ids")
            })?;
            nodes.insert(id, kind);
            Ok::<_, CraneliftBackendError>(id)
        };
        let entry = allocate(GraftedSpineNodeKind::FunctionEntry, &mut nodes)?;
        let continuation_entry = scope
            .has_continuation_entry()
            .then(|| allocate(GraftedSpineNodeKind::ContinuationEntry, &mut nodes))
            .transpose()?;
        let exit = allocate(GraftedSpineNodeKind::FunctionExit, &mut nodes)?;

        let mut block_nodes = BTreeMap::new();
        for block in func.layout.blocks() {
            block_nodes.insert(block, allocate(GraftedSpineNodeKind::Body, &mut nodes)?);
        }
        let entry_block = func.layout.entry_block().ok_or_else(|| {
            graph_error("a finished generated function has no layout entry block")
        })?;
        let entry_body = *block_nodes.get(&entry_block).ok_or_else(|| {
            graph_error("a finished generated function's entry block was not translated")
        })?;
        let mut flow = BTreeSet::new();
        let entry_tail = continuation_entry.unwrap_or(entry);
        flow.insert(IntraFunctionEdge {
            from: entry,
            to: continuation_entry.unwrap_or(entry_body),
        });
        if continuation_entry.is_some() {
            flow.insert(IntraFunctionEdge {
                from: entry_tail,
                to: entry_body,
            });
        }

        let cfg = ControlFlowGraph::with_function(func);
        let mut calls = Vec::new();
        let mut terminals = Vec::new();
        for block in func.layout.blocks() {
            let block_node = block_nodes[&block];
            let mut prior = block_node;
            let mut ended_by_return = false;
            for inst in func.layout.block_insts(block) {
                let local = if let Some(pending) = calls_by_inst.remove(&inst) {
                    let InstructionData::Call { func_ref, .. } = func.dfg.insts[inst] else {
                        unreachable!("pending generated-unit calls were checked as direct calls")
                    };
                    let ExternalName::User(name_ref) = func.dfg.ext_funcs[func_ref].name else {
                        return Err(graph_error(
                            "a generated-unit call names a non-user endpoint",
                        ));
                    };
                    let user = &func.params.user_named_funcs()[name_ref];
                    if user.namespace != 0 {
                        return Err(graph_error(
                            "a generated-unit call names a foreign user-function namespace",
                        ));
                    }
                    let target = resolve_target(FuncId::from_u32(user.index)).ok_or_else(|| {
                        graph_error("a generated-unit call names an unknown typed endpoint")
                    })?;
                    let call = allocate(GraftedSpineNodeKind::CallerLocalCall, &mut nodes)?;
                    let return_site =
                        allocate(GraftedSpineNodeKind::CallReturn { call }, &mut nodes)?;
                    flow.insert(IntraFunctionEdge {
                        from: prior,
                        to: call,
                    });
                    calls.push(GraftedSpineCall {
                        caller: scope,
                        source: pending.source,
                        kind: pending.kind,
                        call,
                        return_site,
                        target,
                    });
                    prior = return_site;
                    continue;
                } else if let Some(observed) = terminals_by_inst.remove(&inst) {
                    let terminal = allocate(GraftedSpineNodeKind::TerminalDispatch, &mut nodes)?;
                    for pending in observed {
                        terminals.push(GraftedSpineTerminal {
                            member: pending.member,
                            body: pending.body,
                            scope,
                            node: GraftedSpineNode {
                                scope,
                                local: terminal,
                            },
                            control_word: pending.control_word,
                        });
                    }
                    terminal
                } else if func.dfg.insts[inst].opcode() == Opcode::Return
                    && (abort_returns.contains(&inst)
                        || return_status_is_abort(func, &cfg, block, inst)?)
                {
                    allocate(GraftedSpineNodeKind::AbortExit, &mut nodes)?
                } else {
                    allocate(GraftedSpineNodeKind::Body, &mut nodes)?
                };
                flow.insert(IntraFunctionEdge {
                    from: prior,
                    to: local,
                });
                prior = local;
                if func.dfg.insts[inst].opcode() == Opcode::Return {
                    // An abort sink has no edge to the success exit.
                    if nodes.get(&local) != Some(&GraftedSpineNodeKind::AbortExit) {
                        flow.insert(IntraFunctionEdge {
                            from: prior,
                            to: exit,
                        });
                    }
                    ended_by_return = true;
                }
            }
            if !ended_by_return {
                for successor in cfg.succ_iter(block) {
                    let successor = *block_nodes.get(&successor).ok_or_else(|| {
                        graph_error("a CFG successor was absent from the local node translation")
                    })?;
                    flow.insert(IntraFunctionEdge {
                        from: prior,
                        to: successor,
                    });
                }
            }
        }
        if !calls_by_inst.is_empty() || !terminals_by_inst.is_empty() {
            return Err(graph_error(
                "a locally validated grafted-spine observation was not consumed by layout translation",
            ));
        }

        let function = GraftedSpineFunctionGraph {
            scope,
            entry,
            continuation_entry,
            exit,
            nodes,
            flow,
            calls,
            terminals,
        };
        self.functions.insert(scope, function);
        Ok(())
    }

    /// RT-NATIVE-BRACKET-DEAD-CLOSURE-ARGUMENT-COPY (c): the body population
    /// closes over the Functions lowering defined. A capturing worker that no
    /// emitted instruction referenced is declared and never defined, so its
    /// scope leaves the expected set; one that did record a body refuses.
    pub(in crate::cranelift_backend) fn exclude_undefined_scopes(
        &mut self,
        dead: &BTreeSet<GraftedSpineFunctionScope>,
        report: &str,
    ) -> Result<(), CraneliftBackendError> {
        for scope in dead {
            if self.functions.contains_key(scope) {
                return Err(graph_error(format!(
                    "grafted-spine scope {scope:?} recorded a body but its capturing worker was \
                     never defined; {report}"
                )));
            }
            if !self.expected.remove(scope) {
                return Err(graph_error(format!(
                    "dead capturing-worker scope {scope:?} was never declared; {report}"
                )));
            }
        }
        Ok(())
    }

    pub(in crate::cranelift_backend) fn finish(
        self,
    ) -> Result<
        (
            GraftedSpineControlGraph,
            Vec<GraftedSpineValidationRow>,
        ),
        CraneliftBackendError,
    > {
        let observed = self.functions.keys().copied().collect::<BTreeSet<_>>();
        if observed != self.expected {
            return Err(graph_error(format!(
                "grafted-spine body population does not close over the sealed declarations: expected {:?}, observed {:?}",
                self.expected, observed
            )));
        }
        let graph = GraftedSpineControlGraph {
            functions: self.functions,
        };
        graph.validate()?;
        Ok((graph, self.validation_inputs))
    }
}

/// Finished behavior-inert control graph.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct GraftedSpineControlGraph {
    functions: BTreeMap<GraftedSpineFunctionScope, GraftedSpineFunctionGraph>,
}

/// One fact of the seed-relative domain for the queried member M
/// (Architect `evt_42pp63ymp7m5x`). The domain is seed-relative: every fact
/// starts at a seed, so `Zero` on a node means control reaches it within the
/// seed's activation with Unsettled(M) already killed.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum SettlementFact {
    Zero,
    Unsettled,
}

/// The frame a seed-relative fact lives in. Facts never enter a nested
/// call; they cross it on the call-to-return-site edge. So a seed's facts
/// live only in the activation the seed enters and, for a Dispatch seed, in
/// the seed's own caller after that activation returns.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum SeedFrame {
    Callee,
    Caller,
}

impl GraftedSpineFunctionGraph {
    fn call_at(&self, local: GraftedSpineLocalNodeId) -> Option<&GraftedSpineCall> {
        self.calls.iter().find(|call| call.call == local)
    }

    fn flow_successors(
        &self,
        local: GraftedSpineLocalNodeId,
    ) -> impl Iterator<Item = GraftedSpineLocalNodeId> + '_ {
        self.flow
            .range(
                IntraFunctionEdge {
                    from: local,
                    to: GraftedSpineLocalNodeId(0),
                }..,
            )
            .take_while(move |edge| edge.from == local)
            .map(|edge| edge.to)
    }
}

impl GraftedSpineControlGraph {
    #[cfg(any(test, feature = "px8-ds-test-support"))]
    pub(in crate::cranelift_backend) fn observe_actual_lowering_validation(
        &self,
        validation_inputs: impl IntoIterator<Item = GraftedSpineValidationRow>,
    ) {
        if GRAFTED_SPINE_VALIDATION_MUTATION
            .with(std::cell::Cell::get)
            .is_none()
        {
            return;
        }
        let mutation = GRAFTED_SPINE_VALIDATION_MUTATION.with(std::cell::Cell::get);
        let terminals_only = mutation == Some(GraftedSpineValidationMutation::TerminalsOnly);
        let all_rows = mutation == Some(GraftedSpineValidationMutation::AllRows);
        // The sorted first planner row is stable across the two compilations.
        // Its expected source was already captured (and, for the second run,
        // mutated) before any emitted Function entered the graph builder.
        let validations = if terminals_only {
            Vec::new()
        } else {
            validation_inputs
                .into_iter()
                .take(if all_rows { usize::MAX } else { 1 })
                .map(
                    |row| GraftedSpineValidationObservation {
                        owner: row.owner_ordinal(),
                        member: row.member().observation_ordinal(),
                        expected_source: row.expected_source().observation_ordinal(),
                        outcome: self
                            .query(row)
                            .map(|_| ())
                            .map_err(|error| error.to_string()),
                    },
                )
                .collect()
        };
        let terminals = self
            .functions
            .values()
            .flat_map(|function| {
                function
                    .terminals
                    .iter()
                    .map(|terminal| GraftedSpineObservedTerminal {
                        member: terminal.member.observation_ordinal(),
                        body: terminal.body.observation_ordinal(),
                        node: format!("{:?}", terminal.node),
                        control_word: terminal.control_word,
                    })
            })
            .collect();
        GRAFTED_SPINE_ACTUAL_LOWERING_OBSERVATIONS.with(|observations| {
            observations
                .borrow_mut()
                .push(GraftedSpineActualLoweringObservation {
                    topology: if terminals_only {
                        Vec::new()
                    } else {
                        self.typed_edges()
                            .into_iter()
                            .map(|edge| format!("{edge:?}"))
                            .collect()
                    },
                    terminals,
                    validations,
                })
        });
    }

    fn validate(&self) -> Result<(), CraneliftBackendError> {
        for function in self.functions.values() {
            for call in &function.calls {
                let call_kind = function.nodes.get(&call.call);
                let return_kind = function.nodes.get(&call.return_site);
                if call_kind != Some(&GraftedSpineNodeKind::CallerLocalCall) {
                    return Err(graph_error(
                        "a grafted-spine call binding does not name a caller-local call node",
                    ));
                }
                if return_kind != Some(&GraftedSpineNodeKind::CallReturn { call: call.call }) {
                    return Err(graph_error(
                        "a grafted-spine call returns to a site owned by a different call",
                    ));
                }
                if !self.functions.contains_key(&call.target) {
                    return Err(graph_error(format!(
                        "a grafted-spine call names unknown typed endpoint {:?}",
                        call.target
                    )));
                }
            }
            for terminal in &function.terminals {
                if function.nodes.get(&terminal.node.local)
                    != Some(&GraftedSpineNodeKind::TerminalDispatch)
                {
                    return Err(graph_error(
                        "a terminal observation was moved to an entry or body node",
                    ));
                }
            }
        }
        Ok(())
    }

    fn validate_terminal_control_words(
        &self,
        node: GraftedSpineNode,
    ) -> Result<(), CraneliftBackendError> {
        let claims = self
            .functions
            .values()
            .flat_map(|function| function.terminals.iter())
            .filter(|terminal| terminal.node == node)
            .collect::<Vec<_>>();
        if claims.len() <= 1 {
            return Ok(());
        }
        let mut words = BTreeSet::new();
        for claim in claims {
            let Some(word) = claim.control_word else {
                return Err(graph_error(format!(
                    "terminal {node:?} serves several members without distinct words supplied from the existing Control slot"
                )));
            };
            if !words.insert(word) {
                return Err(graph_error(format!(
                    "terminal {node:?} repeats one existing Control-slot word"
                )));
            }
        }
        Ok(())
    }

    pub(in crate::cranelift_backend) fn typed_edges(&self) -> Vec<GraftedSpineTypedEdge> {
        let mut edges = Vec::new();
        for function in self.functions.values() {
            edges.extend(
                function
                    .flow
                    .iter()
                    .map(|edge| GraftedSpineTypedEdge::IntraFunction {
                        from: function.node(edge.from),
                        to: function.node(edge.to),
                    }),
            );
            for call in &function.calls {
                let callee = &self.functions[&call.target];
                edges.push(GraftedSpineTypedEdge::CallToEntry {
                    call: function.node(call.call),
                    entry: callee.node(callee.entry),
                });
                edges.push(GraftedSpineTypedEdge::CalleeExitToExactReturn {
                    exit: callee.node(callee.exit),
                    call: function.node(call.call),
                    return_site: function.node(call.return_site),
                });
            }
        }
        edges
    }

    /// The functions whose Normal exit is reachable from their entry on a
    /// well-nested path: the Zero summary. A call crosses to its return site
    /// only when its callee is in the set. A host terminal is not a sink:
    /// control continues past it. An abort exit has no edge to the Normal
    /// exit. The set only grows, once per function, so the loop ends.
    fn normal_exit_scopes(&self) -> BTreeSet<GraftedSpineFunctionScope> {
        let mut exits = BTreeSet::new();
        loop {
            let mut grew = false;
            for function in self.functions.values() {
                if exits.contains(&function.scope) {
                    continue;
                }
                let mut seen = BTreeSet::new();
                let mut work = vec![function.entry];
                while let Some(local) = work.pop() {
                    if !seen.insert(local) {
                        continue;
                    }
                    if let Some(call) = function.call_at(local) {
                        if exits.contains(&call.target) {
                            work.push(call.return_site);
                        }
                        continue;
                    }
                    work.extend(function.flow_successors(local));
                }
                if seen.contains(&function.exit) {
                    exits.insert(function.scope);
                    grew = true;
                }
            }
            if !grew {
                return exits;
            }
        }
    }

    /// Run one seed under the seed-relative law and return the terminals
    /// that kill Unsettled(M) on some realizable path from it.
    ///
    /// Unsettled(M) starts at the seed callee's entry: a Dispatch seed passes
    /// it in, a ValueReturning seed has it born there. `claims` names M's
    /// terminals; each kills Unsettled(M), and reaching one with only Zero is
    /// the double-settlement error. Every other terminal is identity and
    /// control continues past it. An abort exit kills every fact without
    /// error. A nested call, seed or not, carries the caller's facts only on
    /// its call-to-return-site edge, and only when its callee can return
    /// normally; its own activation, if it is a seed, is judged as that seed.
    /// The callee's Normal exit discharges a ValueReturning seed and returns
    /// a Dispatch seed's facts to the exact return site of the seed call. The
    /// caller's Normal exit with Unsettled(M) live is the unsettled error.
    fn settle_seed(
        &self,
        seed: &GraftedSpineCall,
        member: StaticOriginId,
        claims: &BTreeSet<GraftedSpineNode>,
        normal_exits: &BTreeSet<GraftedSpineFunctionScope>,
    ) -> Result<BTreeSet<GraftedSpineNode>, CraneliftBackendError> {
        let caller = &self.functions[&seed.caller];
        let callee = &self.functions[&seed.target];
        let seed_node = caller.node(seed.call);
        let mut kills = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut work = vec![(SeedFrame::Callee, callee.entry, SettlementFact::Unsettled)];
        while let Some((frame, local, fact)) = work.pop() {
            if !seen.insert((frame, local, fact)) {
                continue;
            }
            let function = match frame {
                SeedFrame::Callee => callee,
                SeedFrame::Caller => caller,
            };
            let node = function.node(local);
            let mut fact = fact;
            if claims.contains(&node) {
                if fact == SettlementFact::Zero {
                    return Err(graph_error(format!(
                        "member {member:?} is settled twice: terminal {node:?} is reached after \
                         Unsettled(M) from seed {seed_node:?} was already killed"
                    )));
                }
                kills.insert(node);
                fact = SettlementFact::Zero;
            }
            if function.nodes.get(&local) == Some(&GraftedSpineNodeKind::AbortExit) {
                continue;
            }
            if local == function.exit {
                match (frame, seed.kind) {
                    (SeedFrame::Callee, GraftedSpineEntryKind::ValueReturning) => {}
                    (SeedFrame::Callee, GraftedSpineEntryKind::Dispatch) => {
                        work.push((SeedFrame::Caller, seed.return_site, fact));
                    }
                    (SeedFrame::Caller, _) if fact == SettlementFact::Unsettled => {
                        return Err(graph_error(format!(
                            "member {member:?} can leave a finite well-nested source path \
                             unconsumed: Unsettled(M) from seed {seed_node:?} reaches the Normal \
                             exit of its caller {:?}",
                            caller.scope
                        )));
                    }
                    (SeedFrame::Caller, _) => {}
                }
                continue;
            }
            if let Some(nested) = function.call_at(local) {
                if normal_exits.contains(&nested.target) {
                    work.push((frame, nested.return_site, fact));
                }
                continue;
            }
            work.extend(
                function
                    .flow_successors(local)
                    .map(|successor| (frame, successor, fact)),
            );
        }
        Ok(kills)
    }

    /// Independently join a D0 member/source request to what lowering emitted.
    ///
    /// Neither `member` nor `expected_source` participates in graph
    /// construction. They can therefore alter this verdict and cannot alter
    /// topology or the independently observed terminal population.
    /// Validate one planner row against the finished graph.
    ///
    /// A specialized row selects the terminals of its member observed in its
    /// own response-owner Function and requires exactly one; a deferred row
    /// selects its member's terminals in every non-response Function and
    /// requires at least one. The selection is also M's whole terminal set
    /// for this row: a specialized row's member is keyed by its owner (the
    /// stop-A ruling), so the same member's terminal in another owner is
    /// another member's terminal here, and a deferred row's member is its
    /// member outside the response owners.
    ///
    /// Every seed at the expected source runs under the seed-relative law
    /// (`settle_seed`, Architect `evt_42pp63ymp7m5x`). The row is Ok iff no
    /// seed reaches an error, and the terminals that kill Unsettled(M) on
    /// some realizable path from some seed are exactly the selection.
    pub(in crate::cranelift_backend) fn query(
        &self,
        row: GraftedSpineValidationRow,
    ) -> Result<GraftedSpineQuery, CraneliftBackendError> {
        let member = row.member();
        let expected_source = row.expected_source();
        self.validate()?;
        // CAPACITY (Architect PX8-F ruling): an owner entered by a call with
        // no source cannot be validated at all, so that blind case refuses on
        // its own text before seed selection.
        if let GraftedSpineValidationRow::Specialized { owner, .. } = row {
            let unattributed = self.functions.values().any(|function| {
                function.calls.iter().any(|call| {
                    call.target == GraftedSpineFunctionScope::Response(owner) && call.source.is_none()
                })
            });
            if unattributed {
                return Err(graph_error(format!(
                    "response owner {owner:?} is entered by a call with no grafted-spine source"
                )));
            }
        }
        let seed_calls = self
            .functions
            .values()
            .flat_map(|function| function.calls.iter())
            .filter(|call| call.source == Some(expected_source))
            .collect::<Vec<_>>();
        let seeds = seed_calls
            .iter()
            .map(|call| GraftedSpineSeedEdge {
                source: expected_source,
                kind: call.kind,
                call: self.functions[&call.caller].node(call.call),
                target: call.target,
            })
            .collect::<Vec<_>>();
        if seeds.is_empty() {
            return Err(graph_error(format!(
                "member {member:?} has no actual seed edge at expected source {expected_source:?}"
            )));
        }
        let member_terminals = self
            .functions
            .values()
            .flat_map(|function| function.terminals.iter())
            .filter(|terminal| terminal.member == member)
            .collect::<Vec<_>>();
        let selected = match row {
            GraftedSpineValidationRow::Specialized { owner, .. } => {
                let selected = member_terminals
                    .iter()
                    .copied()
                    .filter(|terminal| terminal.scope == GraftedSpineFunctionScope::Response(owner))
                    .collect::<Vec<_>>();
                if selected.len() != 1 {
                    return Err(graph_error(format!(
                        "member {member:?} has {} independently observed terminals instead of one \
                         in response owner {owner:?}",
                        selected.len()
                    )));
                }
                selected
            }
            GraftedSpineValidationRow::Deferred { .. } => {
                let selected = member_terminals
                    .iter()
                    .copied()
                    .filter(|terminal| {
                        !matches!(terminal.scope, GraftedSpineFunctionScope::Response(_))
                    })
                    .collect::<Vec<_>>();
                if selected.is_empty() {
                    return Err(graph_error(format!(
                        "deferred member {member:?} has no independently observed terminal \
                         outside the response owners"
                    )));
                }
                selected
            }
        };
        for terminal in &selected {
            self.validate_terminal_control_words(terminal.node)?;
        }
        let claims = selected
            .iter()
            .map(|terminal| terminal.node)
            .collect::<BTreeSet<_>>();
        let normal_exits = self.normal_exit_scopes();
        let mut kills = BTreeSet::new();
        for seed in &seed_calls {
            kills.extend(self.settle_seed(seed, member, &claims, &normal_exits)?);
        }
        if kills != claims {
            return Err(graph_error(format!(
                "member {member:?} reaches terminals {kills:?} rather than exactly its selected \
                 terminals {claims:?}"
            )));
        }
        let summaries = self
            .functions
            .values()
            .flat_map(|function| {
                function.calls.iter().filter_map(|call| {
                    normal_exits.contains(&call.target).then_some(
                        GraftedSpineRealizableSummary {
                            call: function.node(call.call),
                            return_site: function.node(call.return_site),
                        },
                    )
                })
            })
            .collect();
        let terminal = selected[0];
        Ok(GraftedSpineQuery {
            seeds,
            terminal: terminal.node,
            terminal_member: terminal.member,
            terminal_body: terminal.body,
            summaries,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn origin(id: u32) -> StaticOriginId {
        StaticOriginId::for_test(id)
    }

    fn scope(id: u32) -> GraftedSpineFunctionScope {
        GraftedSpineFunctionScope::Predeclared(PredeclaredFunctionId::for_test(id))
    }

    fn node(scope: GraftedSpineFunctionScope, local: u32) -> GraftedSpineNode {
        GraftedSpineNode {
            scope,
            local: GraftedSpineLocalNodeId(local),
        }
    }

    fn function(
        scope: GraftedSpineFunctionScope,
        nodes: &[(u32, GraftedSpineNodeKind)],
        flow: &[(u32, u32)],
        entry: u32,
        exit: u32,
    ) -> GraftedSpineFunctionGraph {
        GraftedSpineFunctionGraph {
            scope,
            entry: GraftedSpineLocalNodeId(entry),
            continuation_entry: None,
            exit: GraftedSpineLocalNodeId(exit),
            nodes: nodes
                .iter()
                .map(|(id, kind)| (GraftedSpineLocalNodeId(*id), *kind))
                .collect(),
            flow: flow
                .iter()
                .map(|(from, to)| IntraFunctionEdge {
                    from: GraftedSpineLocalNodeId(*from),
                    to: GraftedSpineLocalNodeId(*to),
                })
                .collect(),
            calls: Vec::new(),
            terminals: Vec::new(),
        }
    }

    fn deferred(member: u32, expected_source: u32) -> GraftedSpineValidationRow {
        GraftedSpineValidationRow::Deferred {
            member: origin(member),
            expected_source: origin(expected_source),
        }
    }

    fn response(owner: u32) -> GraftedSpineFunctionScope {
        GraftedSpineFunctionScope::Response(StaticResponseOwnerId::for_test(owner))
    }

    fn specialized(owner: u32, member: u32, expected_source: u32) -> GraftedSpineValidationRow {
        GraftedSpineValidationRow::Specialized {
            owner: StaticResponseOwnerId::for_test(owner),
            member: origin(member),
            expected_source: origin(expected_source),
        }
    }

    fn two_path_graph() -> GraftedSpineControlGraph {
        two_path_graph_at(scope(1))
    }

    fn two_path_graph_at(callee: GraftedSpineFunctionScope) -> GraftedSpineControlGraph {
        let caller = scope(0);
        let mut caller_fn = function(
            caller,
            &[
                (0, GraftedSpineNodeKind::FunctionEntry),
                (1, GraftedSpineNodeKind::CallerLocalCall),
                (
                    2,
                    GraftedSpineNodeKind::CallReturn {
                        call: GraftedSpineLocalNodeId(1),
                    },
                ),
                (3, GraftedSpineNodeKind::FunctionExit),
            ],
            &[(0, 1), (2, 3)],
            0,
            3,
        );
        caller_fn.calls.push(GraftedSpineCall {
            caller,
            source: Some(origin(328)),
            kind: GraftedSpineEntryKind::Dispatch,
            call: GraftedSpineLocalNodeId(1),
            return_site: GraftedSpineLocalNodeId(2),
            target: callee,
        });
        let mut callee_fn = function(
            callee,
            &[
                (0, GraftedSpineNodeKind::FunctionEntry),
                (1, GraftedSpineNodeKind::Body),
                (2, GraftedSpineNodeKind::Body),
                (3, GraftedSpineNodeKind::Body),
                (4, GraftedSpineNodeKind::TerminalDispatch),
                (5, GraftedSpineNodeKind::FunctionExit),
            ],
            &[(0, 1), (1, 2), (1, 3), (2, 4), (3, 4)],
            0,
            5,
        );
        callee_fn.terminals.push(GraftedSpineTerminal {
            member: origin(1092),
            body: origin(1076),
            scope: callee,
            node: node(callee, 4),
            control_word: None,
        });
        GraftedSpineControlGraph {
            functions: BTreeMap::from([(caller, caller_fn), (callee, callee_fn)]),
        }
    }

    fn nested_call_graph() -> GraftedSpineControlGraph {
        let caller = scope(0);
        let middle = scope(1);
        let leaf = scope(2);
        let mut caller_fn = function(
            caller,
            &[
                (0, GraftedSpineNodeKind::FunctionEntry),
                (1, GraftedSpineNodeKind::CallerLocalCall),
                (
                    2,
                    GraftedSpineNodeKind::CallReturn {
                        call: GraftedSpineLocalNodeId(1),
                    },
                ),
                (3, GraftedSpineNodeKind::FunctionExit),
            ],
            &[(0, 1), (2, 3)],
            0,
            3,
        );
        caller_fn.calls.push(GraftedSpineCall {
            caller,
            source: Some(origin(328)),
            kind: GraftedSpineEntryKind::Dispatch,
            call: GraftedSpineLocalNodeId(1),
            return_site: GraftedSpineLocalNodeId(2),
            target: middle,
        });
        let mut middle_fn = function(
            middle,
            &[
                (0, GraftedSpineNodeKind::FunctionEntry),
                (1, GraftedSpineNodeKind::CallerLocalCall),
                (
                    2,
                    GraftedSpineNodeKind::CallReturn {
                        call: GraftedSpineLocalNodeId(1),
                    },
                ),
                (3, GraftedSpineNodeKind::FunctionExit),
            ],
            &[(0, 1), (2, 3)],
            0,
            3,
        );
        middle_fn.calls.push(GraftedSpineCall {
            caller: middle,
            source: None,
            kind: GraftedSpineEntryKind::Dispatch,
            call: GraftedSpineLocalNodeId(1),
            return_site: GraftedSpineLocalNodeId(2),
            target: leaf,
        });
        let mut leaf_fn = function(
            leaf,
            &[
                (0, GraftedSpineNodeKind::FunctionEntry),
                (1, GraftedSpineNodeKind::TerminalDispatch),
                (2, GraftedSpineNodeKind::FunctionExit),
            ],
            &[(0, 1)],
            0,
            2,
        );
        leaf_fn.terminals.push(GraftedSpineTerminal {
            member: origin(1092),
            body: origin(1076),
            scope: leaf,
            node: node(leaf, 1),
            control_word: None,
        });
        GraftedSpineControlGraph {
            functions: BTreeMap::from([(caller, caller_fn), (middle, middle_fn), (leaf, leaf_fn)]),
        }
    }

    #[test]
    fn branch_and_reconvergence_allows_two_realizable_paths_to_one_terminal() {
        let graph = two_path_graph();
        let query = graph.query(deferred(1092, 328)).unwrap();
        assert_eq!(query.seeds.len(), 1);
        assert_eq!(query.terminal, node(scope(1), 4));
    }

    #[test]
    fn several_real_seed_alternatives_may_converge_on_one_terminal() {
        let mut graph = two_path_graph();
        let caller = scope(3);
        let mut alternate = function(
            caller,
            &[
                (0, GraftedSpineNodeKind::FunctionEntry),
                (1, GraftedSpineNodeKind::CallerLocalCall),
                (
                    2,
                    GraftedSpineNodeKind::CallReturn {
                        call: GraftedSpineLocalNodeId(1),
                    },
                ),
                (3, GraftedSpineNodeKind::FunctionExit),
            ],
            &[(0, 1), (2, 3)],
            0,
            3,
        );
        alternate.calls.push(GraftedSpineCall {
            caller,
            source: Some(origin(328)),
            kind: GraftedSpineEntryKind::Dispatch,
            call: GraftedSpineLocalNodeId(1),
            return_site: GraftedSpineLocalNodeId(2),
            target: scope(1),
        });
        graph.functions.insert(caller, alternate);
        let query = graph.query(deferred(1092, 328)).unwrap();
        assert_eq!(query.seeds.len(), 2);
        assert_eq!(query.terminal, node(scope(1), 4));
    }

    #[test]
    fn deleted_intermediate_call_return_rejects_at_terminal_reachability_layer() {
        let mut graph = nested_call_graph();
        graph.functions.get_mut(&scope(1)).unwrap().calls.clear();
        let error = graph.query(deferred(1092, 328)).unwrap_err();
        assert!(
            error.to_string().contains("reaches terminals {}"),
            "{error}"
        );
    }

    #[test]
    fn mismatched_return_rejects_at_exact_return_layer() {
        let mut graph = two_path_graph();
        graph.functions.get_mut(&scope(0)).unwrap().calls[0].return_site =
            GraftedSpineLocalNodeId(3);
        let error = graph.query(deferred(1092, 328)).unwrap_err();
        assert!(
            error.to_string().contains("site owned by a different call"),
            "{error}"
        );
    }

    #[test]
    fn unknown_typed_endpoint_fails_closed() {
        let mut graph = two_path_graph();
        graph.functions.get_mut(&scope(0)).unwrap().calls[0].target = scope(99);
        let error = graph.query(deferred(1092, 328)).unwrap_err();
        assert!(
            error.to_string().contains("unknown typed endpoint"),
            "{error}"
        );
    }

    #[test]
    fn terminal_moved_to_body_rejects_at_terminal_kind_layer() {
        let mut graph = two_path_graph();
        graph
            .functions
            .get_mut(&scope(1))
            .unwrap()
            .nodes
            .insert(GraftedSpineLocalNodeId(4), GraftedSpineNodeKind::Body);
        let error = graph.query(deferred(1092, 328)).unwrap_err();
        assert!(
            error.to_string().contains("moved to an entry or body"),
            "{error}"
        );
    }

    #[test]
    fn duplicate_terminal_rejects_at_member_affinity_layer() {
        // A specialized row requires exactly one terminal in its own
        // response owner.
        let callee = response(1);
        let mut graph = two_path_graph_at(callee);
        let duplicate = GraftedSpineTerminal {
            member: origin(1092),
            body: origin(1076),
            scope: callee,
            node: node(callee, 4),
            control_word: None,
        };
        graph
            .functions
            .get_mut(&callee)
            .unwrap()
            .terminals
            .push(duplicate);
        let error = graph.query(specialized(1, 1092, 328)).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("independently observed terminals instead of one"),
            "{error}"
        );
    }

    #[test]
    fn shared_terminal_requires_injective_existing_control_words() {
        let mut graph = two_path_graph();
        let function = graph.functions.get_mut(&scope(1)).unwrap();
        function.terminals[0].control_word = Some(11);
        function.terminals.push(GraftedSpineTerminal {
            member: origin(1093),
            body: origin(1076),
            scope: scope(1),
            node: node(scope(1), 4),
            control_word: Some(12),
        });
        assert_eq!(
            graph.query(deferred(1092, 328)).unwrap().terminal,
            node(scope(1), 4)
        );
        assert_eq!(
            graph.query(deferred(1093, 328)).unwrap().terminal,
            node(scope(1), 4)
        );

        graph.functions.get_mut(&scope(1)).unwrap().terminals[1].control_word = Some(11);
        let error = graph.query(deferred(1092, 328)).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("repeats one existing Control-slot word"),
            "{error}"
        );
    }

    // CAPACITY step 7, Architect stop-A ruling. Promise class: durable
    // invariant -- two response owners' rows sharing one member and one
    // producer call validate separately, each against the terminal in its
    // own owner Function; the seed law keeps per-seed strictness.
    // MEASURED: a synthetic graph with one caller, two seeds at one source,
    // and one response-owner callee per seed. CLAIMED: the production rows
    // reach query keyed by owner (core.rs validation inputs). GAP: owner
    // keying is pinned here; the collapsed-key failure on the real artifact
    // is the selected_pending measurement.
    #[test]
    fn two_owners_sharing_member_and_source_validate_separately() {
        let caller = scope(0);
        let mut caller_fn = function(
            caller,
            &[
                (0, GraftedSpineNodeKind::FunctionEntry),
                (1, GraftedSpineNodeKind::CallerLocalCall),
                (2, GraftedSpineNodeKind::CallReturn { call: GraftedSpineLocalNodeId(1) }),
                (3, GraftedSpineNodeKind::CallerLocalCall),
                (4, GraftedSpineNodeKind::CallReturn { call: GraftedSpineLocalNodeId(3) }),
                (5, GraftedSpineNodeKind::FunctionExit),
            ],
            &[(0, 1), (0, 3), (2, 5), (4, 5)],
            0,
            5,
        );
        let mut functions = BTreeMap::new();
        for (call, owner) in [(1, 2), (3, 3)] {
            let callee = response(owner);
            caller_fn.calls.push(GraftedSpineCall {
                caller,
                source: Some(origin(77)),
                kind: GraftedSpineEntryKind::Dispatch,
                call: GraftedSpineLocalNodeId(call),
                return_site: GraftedSpineLocalNodeId(call + 1),
                target: callee,
            });
            let mut callee_fn = function(
                callee,
                &[
                    (0, GraftedSpineNodeKind::FunctionEntry),
                    (1, GraftedSpineNodeKind::TerminalDispatch),
                    (2, GraftedSpineNodeKind::FunctionExit),
                ],
                &[(0, 1)],
                0,
                2,
            );
            callee_fn.terminals.push(GraftedSpineTerminal {
                member: origin(793),
                body: origin(81),
                scope: callee,
                node: node(callee, 1),
                control_word: None,
            });
            functions.insert(callee, callee_fn);
        }
        functions.insert(caller, caller_fn);
        let graph = GraftedSpineControlGraph { functions };
        for owner in [2, 3] {
            let query = graph.query(specialized(owner, 793, 77)).unwrap();
            assert_eq!(query.terminal, node(response(owner), 1));
            assert_eq!(query.seeds.len(), 2);
        }
        // The member alone, without its owner, names two terminals; no
        // non-response terminal exists for a deferred reading.
        let error = graph.query(deferred(793, 77)).unwrap_err();
        assert!(error.to_string().contains("no independently observed terminal"), "{error}");
        let error = graph.query(specialized(4, 793, 77)).unwrap_err();
        assert!(error.to_string().contains("0 independently observed terminals instead of one"), "{error}");
    }

    /// A caller whose one call into `response(1)` has `kind`, and a callee
    /// that both reaches its one member terminal and can return successfully.
    fn exiting_callee_graph(kind: GraftedSpineEntryKind) -> GraftedSpineControlGraph {
        let caller = scope(0);
        let callee = response(1);
        let mut caller_fn = function(
            caller,
            &[
                (0, GraftedSpineNodeKind::FunctionEntry),
                (1, GraftedSpineNodeKind::CallerLocalCall),
                (2, GraftedSpineNodeKind::CallReturn { call: GraftedSpineLocalNodeId(1) }),
                (3, GraftedSpineNodeKind::FunctionExit),
            ],
            &[(0, 1), (2, 3)],
            0,
            3,
        );
        caller_fn.calls.push(GraftedSpineCall {
            caller,
            source: Some(origin(328)),
            kind,
            call: GraftedSpineLocalNodeId(1),
            return_site: GraftedSpineLocalNodeId(2),
            target: callee,
        });
        let mut callee_fn = function(
            callee,
            &[
                (0, GraftedSpineNodeKind::FunctionEntry),
                (1, GraftedSpineNodeKind::Body),
                (2, GraftedSpineNodeKind::TerminalDispatch),
                (3, GraftedSpineNodeKind::Body),
                (4, GraftedSpineNodeKind::FunctionExit),
            ],
            &[(0, 1), (1, 2), (1, 3), (3, 4)],
            0,
            4,
        );
        callee_fn.terminals.push(GraftedSpineTerminal {
            member: origin(1092),
            body: origin(1076),
            scope: callee,
            node: node(callee, 2),
            control_word: None,
        });
        GraftedSpineControlGraph {
            functions: BTreeMap::from([(caller, caller_fn), (callee, callee_fn)]),
        }
    }

    // Durable invariant (Architect PX8-F exit ruling, O1). MEASURED: the
    // verdict of one specialized row on two synthetic graphs that differ only
    // in the recorded entry kind of the seed call; the callee can return
    // successfully and reaches its one member terminal. CLAIMED: a
    // value-returning seed is judged at the callee entry, so the callee's
    // success return is its delivery and the caller's continuation after the
    // return is not charged to it; a dispatch seed keeps the no-exit law. THE
    // GAP: synthetic graph; which seat records which kind is measured by the
    // PX8-F row and its P3 mutation.
    #[test]
    fn value_returning_seed_is_judged_at_the_callee_entry() {
        let row = specialized(1, 1092, 328);
        let query = exiting_callee_graph(GraftedSpineEntryKind::ValueReturning)
            .query(row)
            .unwrap();
        assert_eq!(query.terminal, node(response(1), 2));
        assert_eq!(query.seeds.len(), 1);
        let error = exiting_callee_graph(GraftedSpineEntryKind::Dispatch)
            .query(row)
            .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("can leave a finite well-nested source path unconsumed"),
            "{error}"
        );
    }

    // Durable invariant (Architect PX8-F ruling, step 3). MEASURED: the
    // verdict of a specialized row on one synthetic graph whose only entry into
    // its response owner is tagged, then untagged. CLAIMED: an owner entered by
    // a call with no source refuses on its own text before seed selection,
    // where a lost attribution would otherwise read as "no actual seed edge";
    // the refusal names the row's own owner only. THE GAP: synthetic graph; the
    // lowering-side attribution is measured by the PX8-F row and its mutations.
    #[test]
    fn owner_entered_by_an_unattributed_call_refuses_before_seed_selection() {
        let mut graph = two_path_graph_at(response(1));
        graph.query(specialized(1, 1092, 328)).unwrap();
        for function in graph.functions.values_mut() {
            for call in &mut function.calls {
                call.source = None;
            }
        }
        let error = graph.query(specialized(1, 1092, 328)).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("is entered by a call with no grafted-spine source"),
            "{error}"
        );
        let error = graph.query(specialized(2, 1092, 328)).unwrap_err();
        assert!(!error.to_string().contains("no grafted-spine source"), "{error}");
        assert!(error.to_string().contains("no actual seed edge"), "{error}");
    }

    #[test]
    fn query_inputs_do_not_mutate_a_finished_synthetic_graph() {
        let graph = two_path_graph();
        let before_edges = graph.typed_edges();
        let before_terminals = graph
            .functions
            .values()
            .flat_map(|function| function.terminals.clone())
            .collect::<Vec<_>>();
        let error = graph.query(deferred(1092, 329)).unwrap_err();
        assert!(error.to_string().contains("no actual seed edge"), "{error}");
        assert_eq!(graph.typed_edges(), before_edges);
        assert_eq!(
            graph
                .functions
                .values()
                .flat_map(|function| function.terminals.clone())
                .collect::<Vec<_>>(),
            before_terminals
        );
    }

    /// A response-owner activation that nests itself through a context:
    /// `response(1)` either settles at its terminal and returns, or calls
    /// the context, whose ValueReturning call at the same source enters
    /// `response(1)` again. `settle_after_inner` routes the outer return
    /// from the context to the terminal; otherwise it goes to the exit.
    fn self_nesting_graph(settle_after_inner: bool) -> GraftedSpineControlGraph {
        let caller = scope(0);
        let owner = response(1);
        let context = scope(2);
        let call_return = |call| GraftedSpineNodeKind::CallReturn {
            call: GraftedSpineLocalNodeId(call),
        };
        let call = |caller, kind, local: u32, target| GraftedSpineCall {
            caller,
            source: Some(origin(328)),
            kind,
            call: GraftedSpineLocalNodeId(local),
            return_site: GraftedSpineLocalNodeId(local + 1),
            target,
        };
        let mut caller_fn = function(
            caller,
            &[
                (0, GraftedSpineNodeKind::FunctionEntry),
                (1, GraftedSpineNodeKind::CallerLocalCall),
                (2, call_return(1)),
                (3, GraftedSpineNodeKind::FunctionExit),
            ],
            &[(0, 1), (2, 3)],
            0,
            3,
        );
        caller_fn.calls.push(call(caller, GraftedSpineEntryKind::Dispatch, 1, owner));
        let after_inner = if settle_after_inner { 2 } else { 5 };
        let mut owner_fn = function(
            owner,
            &[
                (0, GraftedSpineNodeKind::FunctionEntry),
                (1, GraftedSpineNodeKind::Body),
                (2, GraftedSpineNodeKind::TerminalDispatch),
                (3, GraftedSpineNodeKind::CallerLocalCall),
                (4, call_return(3)),
                (5, GraftedSpineNodeKind::FunctionExit),
            ],
            &[(0, 1), (1, 2), (2, 5), (1, 3), (4, after_inner)],
            0,
            5,
        );
        owner_fn.calls.push(GraftedSpineCall {
            source: None,
            ..call(owner, GraftedSpineEntryKind::Dispatch, 3, context)
        });
        owner_fn.terminals.push(GraftedSpineTerminal {
            member: origin(1634),
            body: origin(1076),
            scope: owner,
            node: node(owner, 2),
            control_word: None,
        });
        let mut context_fn = function(
            context,
            &[
                (0, GraftedSpineNodeKind::FunctionEntry),
                (1, GraftedSpineNodeKind::CallerLocalCall),
                (2, call_return(1)),
                (3, GraftedSpineNodeKind::FunctionExit),
            ],
            &[(0, 1), (2, 3)],
            0,
            3,
        );
        context_fn
            .calls
            .push(call(context, GraftedSpineEntryKind::ValueReturning, 1, owner));
        GraftedSpineControlGraph {
            functions: BTreeMap::from([
                (caller, caller_fn),
                (owner, owner_fn),
                (context, context_fn),
            ]),
        }
    }

    // RT-NATIVE-GRAFTED-SPINE-SEED-RELATIVE-REACHABILITY AC-2 N4. Promise
    // class: durable invariant -- Unsettled(M) is per activation: a nested
    // activation's settlement neither settles nor double-settles the outer.
    // MEASURED: one synthetic self-nesting graph, response(1) -> context ->
    // response(1), with both seeds at one source (outer Dispatch, inner
    // ValueReturning), in two variants that differ only in where the outer
    // goes after the context returns. CLAIMED: the outer is Ok when it
    // settles after the inner returns, and refuses unsettled when it only
    // exits normally after the inner settled; a law that charged the inner
    // terminal to the outer passes the second, and a law that let caller
    // facts enter the context double-settles the first. THE GAP: synthetic
    // graph; PX8-F's owner-1 nesting is measured by the PX8-F every-owner row.
    #[test]
    fn a_nested_activation_settles_only_itself() {
        let row = specialized(1, 1634, 328);
        let query = self_nesting_graph(true).query(row).unwrap();
        assert_eq!(query.terminal, node(response(1), 2));
        assert_eq!(query.seeds.len(), 2);
        let error = self_nesting_graph(false).query(row).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("can leave a finite well-nested source path unconsumed"),
            "{error}"
        );
        assert!(error.to_string().contains(&format!("{:?}", scope(0))), "{error}");
    }

    // RT-NATIVE-GRAFTED-SPINE-SEED-RELATIVE-REACHABILITY, the member rule.
    // Promise class: durable invariant -- another member's terminal is
    // identity on M's facts and control continues past it.
    // MEASURED: the two-path synthetic graph with one branch's body node
    // turned into a terminal of another member, ahead of the member's own
    // terminal. CLAIMED: the row is Ok and settles at its own terminal; a
    // law where every terminal kills M (or absorbs) refuses, by double
    // settlement or a two-terminal reach. THE GAP: synthetic graph; on PX8-F
    // no other member's terminal lies in a seed's own frames (the
    // every-owner row's GAP).
    #[test]
    fn another_members_terminal_is_identity_and_control_continues() {
        let mut graph = two_path_graph();
        let callee = graph.functions.get_mut(&scope(1)).unwrap();
        callee
            .nodes
            .insert(GraftedSpineLocalNodeId(2), GraftedSpineNodeKind::TerminalDispatch);
        callee.terminals.push(GraftedSpineTerminal {
            member: origin(2001),
            body: origin(1076),
            scope: scope(1),
            node: node(scope(1), 2),
            control_word: None,
        });
        let query = graph.query(deferred(1092, 328)).unwrap();
        assert_eq!(query.terminal, node(scope(1), 4));
    }

    // RT-NATIVE-GRAFTED-SPINE-SEED-RELATIVE-REACHABILITY AC-2 N6 (Steward
    // amendment evt_2rvs861en1z34). Promise class: durable invariant -- a
    // non-seed call carries the caller's facts only on its call-to-return-
    // site edge, so an M terminal inside a non-seed callee settles no fact
    // of the calling seed.
    // MEASURED: a synthetic deferred row with two seeds at one source. The
    // first enters `scope(1)`, which settles at its own M terminal and then
    // makes a non-seed call to `scope(2)`. The second enters `scope(2)`
    // directly, and `scope(2)` holds the row's other M terminal. CLAIMED:
    // the row is Ok, each terminal killed by its own seed; a law that let
    // the first seed's facts flow into the non-seed callee reaches
    // `scope(2)`'s terminal with only Zero and refuses by double settlement.
    // THE GAP: synthetic graph; on PX8-F the only non-seed callee reached
    // from a seed holds no terminal of that seed's member, so this edge rule
    // is inert there.
    #[test]
    fn a_non_seed_callee_does_not_receive_the_callers_facts() {
        let caller = scope(0);
        let first = scope(1);
        let second = scope(2);
        let call_return = |call| GraftedSpineNodeKind::CallReturn {
            call: GraftedSpineLocalNodeId(call),
        };
        let call = |caller, source, local: u32, target| GraftedSpineCall {
            caller,
            source,
            kind: GraftedSpineEntryKind::Dispatch,
            call: GraftedSpineLocalNodeId(local),
            return_site: GraftedSpineLocalNodeId(local + 1),
            target,
        };
        let terminal = |scope, local| GraftedSpineTerminal {
            member: origin(1092),
            body: origin(1076),
            scope,
            node: node(scope, local),
            control_word: None,
        };
        let mut caller_fn = function(
            caller,
            &[
                (0, GraftedSpineNodeKind::FunctionEntry),
                (1, GraftedSpineNodeKind::CallerLocalCall),
                (2, call_return(1)),
                (3, GraftedSpineNodeKind::CallerLocalCall),
                (4, call_return(3)),
                (5, GraftedSpineNodeKind::FunctionExit),
            ],
            &[(0, 1), (2, 3), (4, 5)],
            0,
            5,
        );
        caller_fn.calls.push(call(caller, Some(origin(328)), 1, first));
        caller_fn.calls.push(call(caller, Some(origin(328)), 3, second));
        let mut first_fn = function(
            first,
            &[
                (0, GraftedSpineNodeKind::FunctionEntry),
                (1, GraftedSpineNodeKind::TerminalDispatch),
                (2, GraftedSpineNodeKind::CallerLocalCall),
                (3, call_return(2)),
                (4, GraftedSpineNodeKind::FunctionExit),
            ],
            &[(0, 1), (1, 2), (3, 4)],
            0,
            4,
        );
        first_fn.calls.push(call(first, None, 2, second));
        first_fn.terminals.push(terminal(first, 1));
        let mut second_fn = function(
            second,
            &[
                (0, GraftedSpineNodeKind::FunctionEntry),
                (1, GraftedSpineNodeKind::TerminalDispatch),
                (2, GraftedSpineNodeKind::FunctionExit),
            ],
            &[(0, 1), (1, 2)],
            0,
            2,
        );
        second_fn.terminals.push(terminal(second, 1));
        let graph = GraftedSpineControlGraph {
            functions: BTreeMap::from([
                (caller, caller_fn),
                (first, first_fn),
                (second, second_fn),
            ]),
        };
        let query = graph.query(deferred(1092, 328)).unwrap();
        assert_eq!(query.seeds.len(), 2);
    }

    // RT-NATIVE-GRAFTED-SPINE-SEED-RELATIVE-REACHABILITY AC-2 N5. Promise
    // class: durable invariant -- reaching an M terminal after Unsettled(M)
    // was killed on the same path is the double-settlement error.
    // MEASURED: a synthetic Dispatch seed whose callee loops from its one
    // member terminal back to it. CLAIMED: the second arrival refuses; the
    // old absorbing summary stopped at the first arrival and accepted it.
    // THE GAP: synthetic graph; no PX8-F row settles twice.
    #[test]
    fn a_second_settlement_on_one_path_refuses() {
        let mut graph = two_path_graph();
        let callee = graph.functions.get_mut(&scope(1)).unwrap();
        callee.flow.insert(IntraFunctionEdge {
            from: GraftedSpineLocalNodeId(4),
            to: GraftedSpineLocalNodeId(1),
        });
        let error = graph.query(deferred(1092, 328)).unwrap_err();
        assert!(error.to_string().contains("is settled twice"), "{error}");
    }

    // RT-NATIVE-GRAFTED-SPINE-SEED-RELATIVE-REACHABILITY AC-2 N3. Promise
    // class: durable invariant -- a return whose emitting call recorded
    // FrameTerminalKind::Abort is an abort exit even when its status word is
    // zero, so it kills every fact without error.
    // MEASURED: real Cranelift Functions translated by the builder: a
    // Dispatch seed whose callee either settles at its member terminal or
    // skips it, and both paths end at the callee's only return, a status-0
    // return; the graph is built once with that return's abort record and
    // once without it. CLAIMED: with the record the row is Ok; without it
    // the skipping path leaves the callee normally and refuses unsettled at
    // the caller exit. THE GAP: synthetic Functions; which emitters record
    // Abort is the lowering's own population (calls.rs TrapWord return).
    mod abort_record {
        use super::*;
        use cranelift_codegen::ir::{
            types::I64, AbiParam, ExtFuncData, InstBuilder, Signature, UserExternalName,
            UserFuncName,
        };
        use cranelift_codegen::isa::CallConv;
        use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};

        fn signature() -> Signature {
            let mut signature = Signature::new(CallConv::SystemV);
            signature.returns.push(AbiParam::new(I64));
            signature
        }

        fn import(func: &mut Function, index: u32) -> cranelift_codegen::ir::FuncRef {
            let name = func.declare_imported_user_function(UserExternalName::new(0, index));
            let sig = func.import_signature(signature());
            func.import_function(ExtFuncData {
                name: ExternalName::user(name),
                signature: sig,
                colocated: true,
            })
        }

        /// The seed caller: `s = call callee(); brif (s != 0), F, K`; F
        /// propagates `s` (an abort sink), K returns status 0.
        fn caller() -> (Function, Inst) {
            let mut func = Function::with_name_signature(UserFuncName::default(), signature());
            let callee = import(&mut func, 1);
            let mut context = FunctionBuilderContext::new();
            let mut builder = FunctionBuilder::new(&mut func, &mut context);
            let entry = builder.create_block();
            let fail = builder.create_block();
            let keep = builder.create_block();
            builder.switch_to_block(entry);
            let call = builder.ins().call(callee, &[]);
            let status = builder.inst_results(call)[0];
            let failed = builder.ins().icmp_imm(IntCC::NotEqual, status, 0);
            builder.ins().brif(failed, fail, &[], keep, &[]);
            builder.switch_to_block(fail);
            builder.ins().return_(&[status]);
            builder.switch_to_block(keep);
            let ok = builder.ins().iconst(I64, 0);
            builder.ins().return_(&[ok]);
            builder.seal_all_blocks();
            builder.finalize();
            (func, call)
        }

        /// The seed callee: branch to the member terminal or past it; both
        /// reach the only return, which carries status 0. Returns the
        /// Function, the terminal call and that return.
        fn callee() -> (Function, Inst, Inst) {
            let mut func = Function::with_name_signature(UserFuncName::default(), signature());
            let host = import(&mut func, 7);
            let mut context = FunctionBuilderContext::new();
            let mut builder = FunctionBuilder::new(&mut func, &mut context);
            let entry = builder.create_block();
            let settle = builder.create_block();
            let leave = builder.create_block();
            builder.switch_to_block(entry);
            let choice = builder.ins().iconst(I64, 1);
            builder.ins().brif(choice, settle, &[], leave, &[]);
            builder.switch_to_block(settle);
            let terminal = builder.ins().call(host, &[]);
            builder.ins().jump(leave, &[]);
            builder.switch_to_block(leave);
            let zero = builder.ins().iconst(I64, 0);
            let ret = builder.ins().return_(&[zero]);
            builder.seal_all_blocks();
            builder.finalize();
            (func, terminal, ret)
        }

        fn graph(record_abort: bool) -> GraftedSpineControlGraph {
            let (caller_scope, callee_scope) = (scope(0), scope(1));
            let mut builder =
                GraftedSpineControlGraphBuilder::new([caller_scope, callee_scope], []).unwrap();
            let (caller_fn, call) = caller();
            builder
                .observe_emitted_function(
                    caller_scope,
                    &caller_fn,
                    vec![PendingGraftedSpineCall::new(
                        call,
                        Some(origin(40)),
                        GraftedSpineEntryKind::Dispatch,
                    )],
                    Vec::new(),
                    |id| (id == FuncId::from_u32(1)).then_some(callee_scope),
                )
                .unwrap();
            let (callee_fn, terminal, ret) = callee();
            builder
                .observe_emitted_function_with_abort_records(
                    callee_scope,
                    &callee_fn,
                    Vec::new(),
                    vec![PendingGraftedSpineTerminal::new(terminal, origin(41), origin(42))],
                    if record_abort { vec![ret] } else { Vec::new() },
                    |_| None,
                )
                .unwrap();
            builder.finish().unwrap().0
        }

        #[test]
        fn a_recorded_abort_return_with_status_zero_kills_every_fact() {
            graph(true).query(deferred(41, 40)).unwrap();
            let error = graph(false).query(deferred(41, 40)).unwrap_err();
            assert!(
                error
                    .to_string()
                    .contains("can leave a finite well-nested source path unconsumed"),
                "{error}"
            );
        }

        #[test]
        fn an_abort_record_outside_its_function_fails_closed() {
            let scope = scope(1);
            let (callee_fn, _, _) = callee();
            let (_, foreign) = caller();
            let foreign = Inst::from_u32(foreign.as_u32() + 1000);
            let mut builder = GraftedSpineControlGraphBuilder::new([scope], []).unwrap();
            let error = builder
                .observe_emitted_function_with_abort_records(
                    scope,
                    &callee_fn,
                    Vec::new(),
                    Vec::new(),
                    vec![foreign],
                    |_| None,
                )
                .unwrap_err();
            assert!(
                error.to_string().contains("abort terminal does not belong"),
                "{error}"
            );
        }
    }

    // CAPACITY step 7, Architect M-c ruling, U1-U5. Promise class: durable
    // invariant -- a generated-unit return whose status is provably nonzero
    // (a nonzero iconst, or the single-predecessor `brif (icmp_imm ne s, 0)`
    // then-edge returning `s`) is an abort sink with no success-exit edge;
    // every other return keeps its exit edge.
    // MEASURED: real Cranelift Functions built with FunctionBuilder and
    // translated by `observe_emitted_function`. CLAIMED: the translated
    // generated units classify their returns by the same helper. GAP: the
    // population of returns in real owner Functions is measured separately.
    mod abort_exit {
        use super::*;
        use cranelift_codegen::ir::{
            types::I64, AbiParam, ExtFuncData, InstBuilder, Signature, UserExternalName,
            UserFuncName,
        };
        use cranelift_codegen::isa::CallConv;
        use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};

        fn signature() -> Signature {
            let mut signature = Signature::new(CallConv::SystemV);
            signature.returns.push(AbiParam::new(I64));
            signature
        }

        /// Translate one finished Function and report its AbortExit count and
        /// how many return nodes carry an edge to the success exit.
        fn translate(func: &Function) -> (usize, usize) {
            let scope = scope(0);
            let mut builder = GraftedSpineControlGraphBuilder::new([scope], []).unwrap();
            builder
                .observe_emitted_function(scope, func, Vec::new(), Vec::new(), |_| None)
                .unwrap();
            let graph = &builder.functions[&scope];
            let aborts = graph
                .nodes
                .values()
                .filter(|kind| **kind == GraftedSpineNodeKind::AbortExit)
                .count();
            let exits = graph.flow.iter().filter(|edge| edge.to == graph.exit).count();
            (aborts, exits)
        }

        fn constant_return(value: i64) -> Function {
            let mut func = Function::with_name_signature(UserFuncName::default(), signature());
            let mut context = FunctionBuilderContext::new();
            let mut builder = FunctionBuilder::new(&mut func, &mut context);
            let block = builder.create_block();
            builder.switch_to_block(block);
            builder.seal_block(block);
            let status = builder.ins().iconst(I64, value);
            builder.ins().return_(&[status]);
            builder.finalize();
            func
        }

        /// `s = call callee(); brif (s != 0), then, else`. `f_on_nonzero`
        /// puts F on the then-edge; `extra_f_pred` adds a second jump into F.
        fn propagation(f_on_nonzero: bool, extra_f_pred: bool) -> Function {
            let mut func = Function::with_name_signature(UserFuncName::default(), signature());
            let name = func.declare_imported_user_function(UserExternalName::new(0, 1));
            let sig = func.import_signature(signature());
            let callee = func.import_function(ExtFuncData {
                name: ExternalName::user(name),
                signature: sig,
                colocated: true,
            });
            let mut context = FunctionBuilderContext::new();
            let mut builder = FunctionBuilder::new(&mut func, &mut context);
            let entry = builder.create_block();
            let fail = builder.create_block();
            let keep = builder.create_block();
            builder.switch_to_block(entry);
            let call = builder.ins().call(callee, &[]);
            let status = builder.inst_results(call)[0];
            let failed = builder.ins().icmp_imm(IntCC::NotEqual, status, 0);
            if f_on_nonzero {
                builder.ins().brif(failed, fail, &[], keep, &[]);
            } else {
                builder.ins().brif(failed, keep, &[], fail, &[]);
            }
            builder.switch_to_block(keep);
            if extra_f_pred {
                builder.ins().jump(fail, &[]);
            } else {
                let ok = builder.ins().iconst(I64, 0);
                builder.ins().return_(&[ok]);
            }
            builder.switch_to_block(fail);
            builder.ins().return_(&[status]);
            builder.seal_all_blocks();
            builder.finalize();
            func
        }

        #[test]
        fn u1_nonzero_constant_status_is_an_abort_sink() {
            assert_eq!(translate(&constant_return(-1)), (1, 0));
        }

        #[test]
        fn u2_zero_constant_status_keeps_its_exit_edge() {
            assert_eq!(translate(&constant_return(0)), (0, 1));
        }

        #[test]
        fn u3_guarded_status_propagation_is_an_abort_sink() {
            // F aborts; K returns success.
            assert_eq!(translate(&propagation(true, false)), (1, 1));
        }

        #[test]
        fn u4_status_returned_on_the_zero_edge_is_a_success_exit() {
            // F is reached only when s == 0; both returns are success exits.
            assert_eq!(translate(&propagation(false, false)), (0, 2));
        }

        #[test]
        fn u5_status_return_with_two_predecessors_is_a_success_exit() {
            assert_eq!(translate(&propagation(true, true)), (0, 1));
        }
    }
}
