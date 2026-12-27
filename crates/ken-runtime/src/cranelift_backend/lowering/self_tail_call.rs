//! RT-NATIVE-BRACKET-CONTINUATION-CONSTANT-STACK: run a self tail call of a
//! generated unit as a loop (Architect evt_6zs2b3m7wa1fh, evt_2hzemp9n1h9w9).
//!
//! The pass runs on a finished Cranelift Function, after every validator that
//! reads its calls. A call of the Function being defined becomes a jump when
//! all three of these hold:
//!
//! - **The exits only pass through.** A nonzero status is returned unchanged,
//!   a trap word is copied to this unit's own trap slot, and the result word is
//!   copied to this unit's own result slot. When the frames have a record of a
//!   returned step, a record with a member is copied to this unit's own, word
//!   for word. Any other instruction after the call leaves the call alone. That
//!   includes the `cstack_top` call a carried loop makes before it returns, so
//!   a call made with this Function's own control-stack records open is never
//!   rewritten.
//! - **The callee would run under this Function's own services and
//!   host-dispatch context.** The loop keeps using them.
//! - **No stack address can outlive the iteration** (`StackAddressPin`). A
//!   call keeps the caller's stack slots alive; a loop overwrites them.
//!
//! The jump copies the callee's Parameter and Capture words into this unit's
//! own incoming frame, clears the frame's other slots and its record's member,
//! and enters a header placed after the entry block's parameters, so every load
//! from the frame runs again.
//!
//! **Unpinned residual.** The pin reads this Function only. A different unit
//! that stored its *incoming* frame pointer in a node would store an address
//! in this Function's frame, and nothing here would see it. No current scalar
//! writer does that. `frame_non_retaining` detects it, but today it certifies
//! staged bodies only. The pin does not follow a word stored through a pointer
//! that is not one of this Function's own slots. The lowering stores only into
//! its own incoming frame that way.
//!
//! `tail_call_cycle` covers tail calls between different units, by the same
//! match and the same pin.

use super::loop_head::LoopHead;
use super::tail_call_cycle::HeldFunction;
use super::units::{resolve_stack_address, IndexedFunction};
use super::{backend_module, verify_cranelift_function, Lowering, LoweringCause};
use crate::activation_services::{UNIT_CALL_FRAME_HOST_DISPATCH_CONTEXT, UNIT_CALL_FRAME_SLOTS};
use crate::cranelift_backend::planning::{AbiSlot, AbiSlotKind, PendingVisFrameRegion};
use crate::cranelift_backend::surface::CraneliftBackendError;
use cranelift_codegen::cursor::{Cursor, FuncCursor};
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{
    types, Block, Function, GlobalValueData, Inst, InstBuilder, InstructionData, MemFlags, Opcode,
    StackSlot, Value, ValueDef,
};
use cranelift_module::{FuncId, Module};
use std::collections::{BTreeMap, BTreeSet};

/// One unit's activation frame as its callers write and read it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct UnitFrameLayout {
    /// Parameter and Capture slots, which a caller fills.
    pub(super) inputs: Vec<i32>,
    /// Every other slot, which a new activation starts with cleared.
    pub(super) cleared: Vec<i32>,
    pub(super) trap: i32,
    pub(super) result: i32,
    /// Past its declared slots, the record of a step that the unit returns for
    /// its owner to perform. A nonzero member says that there is one.
    pub(super) pending_vis: Option<PendingVisFrameRegion>,
}

impl UnitFrameLayout {
    pub(super) fn new(
        slots: &[AbiSlot],
        offsets: &[u32],
        pending_vis: Option<PendingVisFrameRegion>,
    ) -> Result<Self, CraneliftBackendError> {
        let mut inputs = Vec::new();
        let mut cleared = Vec::new();
        let mut trap = None;
        let mut result = None;
        for (slot, offset) in slots.iter().zip(offsets) {
            let offset = i32::try_from(*offset).map_err(|_| {
                backend_module(
                    LoweringCause::Capacity,
                    "a unit frame slot offset exceeds addressable range".to_string(),
                )
            })?;
            match slot.kind {
                AbiSlotKind::Parameter | AbiSlotKind::Capture => inputs.push(offset),
                AbiSlotKind::Control | AbiSlotKind::Store => cleared.push(offset),
                AbiSlotKind::Trap => {
                    cleared.push(offset);
                    trap = Some(offset);
                }
                AbiSlotKind::Result => {
                    cleared.push(offset);
                    result = Some(offset);
                }
            }
        }
        let (Some(trap), Some(result)) = (trap, result) else {
            return Err(backend_module(
                LoweringCause::PlannerInvariant,
                "a unit frame declares no trap or result slot".to_string(),
            ));
        };
        Ok(Self {
            inputs,
            cleared,
            trap,
            result,
            pending_vis,
        })
    }
}

/// The bytes of a record's captures and of its continuation inputs.
pub(super) fn record_size(layout: &UnitFrameLayout) -> Option<(i32, u32)> {
    layout.pending_vis.map(|region| {
        (
            region.continuation_inputs - region.captures,
            region.frame_bytes - region.continuation_inputs as u32,
        )
    })
}

/// Where each word of a record goes when it moves from `source` to
/// `destination`, which has the same size: every capture, every continuation
/// input, and last the member, which says that the others are there.
pub(super) fn record_words(
    source: &PendingVisFrameRegion,
    destination: &PendingVisFrameRegion,
) -> Result<Vec<(i32, i32)>, CraneliftBackendError> {
    let end = i32::try_from(source.frame_bytes).map_err(|_| {
        backend_module(
            LoweringCause::Capacity,
            "a returned step's record exceeds addressable range".to_string(),
        )
    })?;
    let run = |from: i32, end: i32, to: i32| {
        (0..end - from)
            .step_by(8)
            .map(move |at| (from + at, to + at))
    };
    let (inputs, inputs_to) = (source.continuation_inputs, destination.continuation_inputs);
    let captures = run(source.captures, inputs, destination.captures);
    let inputs = run(inputs, end, inputs_to);
    let member = (source.discriminant, destination.discriminant);
    Ok(captures.chain(inputs).chain([member]).collect())
}

/// What the pass needs to know beyond the Function itself, recorded where each
/// fact is made.
#[derive(Default)]
pub(super) struct TailCallFacts {
    /// The frame of every unit some emitted call entered, by callee. `None`
    /// when two calls disagree on it, and then no call is rewritten.
    pub(super) frames: BTreeMap<FuncId, Option<UnitFrameLayout>>,
    /// The Functions whose arguments can become a node's scalar.
    pub(super) writers: ScalarWriters,
    /// The helper a loop calls at its head, `None` until it is recorded.
    pub(super) loop_release: Option<FuncId>,
    /// Finished Functions that call another unit, held until every tail call
    /// between units is known.
    pub(super) held: BTreeMap<FuncId, HeldFunction>,
    /// The declaration each defined unit is the body of.
    #[cfg(feature = "px8-ds-test-support")]
    pub(super) declarations: BTreeMap<FuncId, String>,
}

/// The Functions through which a generated body stores a node scalar.
#[derive(Clone, Debug, Default)]
pub(super) struct ScalarWriters {
    /// `store_scalar(arena, word, value)`. `None` means it was never recorded,
    /// and then no call is rewritten.
    pub(super) store_scalar: Option<FuncId>,
    /// `helper(services, out, leaves..)`. Their bodies store scalars from the
    /// leaves.
    pub(super) transfer_helpers: BTreeSet<FuncId>,
}

impl TailCallFacts {
    pub(super) fn record_store_scalar(&mut self, id: FuncId) {
        self.writers.store_scalar = Some(id);
    }

    pub(super) fn record_loop_release(&mut self, id: FuncId) {
        self.loop_release = Some(id);
    }

    pub(super) fn record_transfer_helper(&mut self, id: FuncId) {
        self.writers.transfer_helpers.insert(id);
    }

    pub(super) fn record_frame(&mut self, callee: FuncId, layout: UnitFrameLayout) {
        self.frames
            .entry(callee)
            .and_modify(|known| {
                if known.as_ref() != Some(&layout) {
                    *known = None;
                }
            })
            .or_insert(Some(layout));
    }

    #[cfg(feature = "px8-ds-test-support")]
    pub(super) fn record_declaration(&mut self, unit: FuncId, declaration: Option<&str>) {
        if let Some(declaration) = declaration {
            self.declarations.insert(unit, declaration.to_string());
        }
    }
}

impl Lowering<'_> {
    /// Rewrite the self tail calls of the finished Function `id`.
    pub(super) fn loop_self_tail_calls<M: Module>(
        &mut self,
        module: &mut M,
        id: FuncId,
        ctx: &mut cranelift_codegen::Context,
    ) -> Result<(), CraneliftBackendError> {
        let emitted = calls_of(&ctx.func, id);
        if emitted.is_empty() {
            return Ok(());
        }
        let kept = match self.tail_calls.frames.get(&id) {
            Some(Some(layout)) => {
                let facts = &self.tail_calls;
                rewrite(module, ctx, id, layout, &facts.writers, facts.loop_release)?
            }
            Some(None) | None => {
                vec!["the callee has no one recorded unit frame".to_string(); emitted.len()]
            }
        };
        #[cfg(feature = "px8-ds-test-support")]
        record_self_tail_calls(SelfTailCallObservation {
            function: id.as_u32(),
            declaration: self.tail_calls.declarations.get(&id).cloned(),
            emitted: emitted.len(),
            remaining: calls_of(&ctx.func, id).len(),
            kept,
        });
        #[cfg(not(feature = "px8-ds-test-support"))]
        drop(kept);
        Ok(())
    }
}

/// Every direct call of `target` in `func`, in layout order.
fn calls_of(func: &Function, target: FuncId) -> Vec<Inst> {
    func.layout
        .blocks()
        .flat_map(|block| func.layout.block_insts(block))
        .filter(|inst| direct_callee(func, *inst) == Some(target))
        .collect()
}

pub(super) fn direct_callee(func: &Function, inst: Inst) -> Option<FuncId> {
    Lowering::decode_direct_callee(func, inst).ok()
}

/// A unit call whose exits all pass through, and the frame it fills.
pub(super) struct TailCall {
    pub(super) call: Inst,
    pub(super) payload: StackSlot,
}

/// Rewrite every self tail call of `id` that qualifies, and return why each
/// other self call was kept.
fn rewrite<M: Module>(
    module: &mut M,
    ctx: &mut cranelift_codegen::Context,
    id: FuncId,
    layout: &UnitFrameLayout,
    writers: &ScalarWriters,
    loop_release: Option<FuncId>,
) -> Result<Vec<String>, CraneliftBackendError> {
    let mut kept = Vec::new();
    let mut tail_calls = Vec::new();
    {
        let func = IndexedFunction::new(&ctx.func);
        // Built at the first call whose exits match, so a unit whose
        // recursion is not a tail call pays only for the match.
        let mut pin = None;
        for call in calls_of(&func, id) {
            let tail_call = match match_tail_call(&func, call, layout, layout)? {
                Ok(tail_call) => tail_call,
                Err(reason) => {
                    kept.push(reason.to_string());
                    continue;
                }
            };
            if pin.is_none() {
                pin = Some(StackAddressPin::new(&func, writers, true)?);
            }
            match pin
                .as_ref()
                .expect("built above")
                .admits(&tail_call, layout)?
            {
                Ok(()) => tail_calls.push(tail_call),
                Err(reason) => kept.push(reason),
            }
        }
    }
    if tail_calls.is_empty() {
        return Ok(kept);
    }
    let func = &mut ctx.func;
    let entry = func
        .layout
        .entry_block()
        .expect("a matched Function has an entry block");
    let frame = func.dfg.block_params(entry)[0];
    let first = func
        .layout
        .first_inst(entry)
        .expect("the entry block has a terminator");
    let header = func.dfg.make_block();
    func.layout.split_block(header, first);
    let mut cursor = FuncCursor::new(func).at_bottom(entry);
    cursor.ins().jump(header, &[]);
    for TailCall { call, payload } in tail_calls {
        enter_own_frame(func, call, payload, frame, layout);
        FuncCursor::new(func).at_inst(call).ins().jump(header, &[]);
        remove_from(func, call);
    }
    LoopHead::new(module, func, loop_release)?.run_before(func, first, layout)?;
    let isa = module.isa();
    // The exits of a rewritten call are unreachable now, and they name results
    // of an instruction that is gone.
    ctx.flowgraph();
    ctx.eliminate_unreachable_code(isa)
        .map_err(|error| backend_module(LoweringCause::FinishedCode, error.to_string()))?;
    verify_cranelift_function(&ctx.func, isa)?;
    Ok(kept)
}

/// Write a callee's inputs over this unit's own incoming frame, and clear the
/// callee's other slots and its record's member, as a caller does. All inputs
/// are read before any is written.
pub(super) fn enter_own_frame(
    func: &mut Function,
    call: Inst,
    payload: StackSlot,
    frame: Value,
    callee: &UnitFrameLayout,
) {
    let pointer = func.dfg.value_type(frame);
    let mut cursor = FuncCursor::new(func).at_inst(call);
    let words = callee
        .inputs
        .iter()
        .map(|offset| cursor.ins().stack_load(types::I64, payload, *offset))
        .collect::<Vec<_>>();
    let slots = cursor
        .ins()
        .load(pointer, MemFlags::trusted(), frame, UNIT_CALL_FRAME_SLOTS);
    for (word, offset) in words.into_iter().zip(&callee.inputs) {
        cursor
            .ins()
            .store(MemFlags::trusted(), word, slots, *offset);
    }
    let zero = cursor.ins().iconst(types::I64, 0);
    let member = callee.pending_vis.map(|record| record.discriminant);
    for offset in callee.cleared.iter().chain(&member) {
        cursor
            .ins()
            .store(MemFlags::trusted(), zero, slots, *offset);
    }
}

/// Remove `call` and everything after it in its block. A terminator inserted
/// before it takes their place.
pub(super) fn remove_from(func: &mut Function, call: Inst) {
    let block = func
        .layout
        .inst_block(call)
        .expect("the call is in the layout");
    while let Some(inst) = func.layout.last_inst(block) {
        func.layout.remove_inst(inst);
        if inst == call {
            break;
        }
    }
}

/// The words the exits of a unit call can hold.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ExitWord {
    Status,
    /// `status != 0`.
    Failed,
    Trap,
    /// `trap != 0`.
    Trapped,
    Result,
    /// The word at this offset of the callee's record.
    Record(i32),
    /// `member != 0`.
    Present,
    Constant(i64),
}

/// How far the copy of a returned step's record has come.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum RecordPhase {
    /// The member is not tested yet, or the frames have no record.
    Untested,
    /// The member is zero: there is nothing to copy.
    Absent,
    /// The member is nonzero, and this many words are copied.
    Copied(usize),
}

/// How far down the unit-call protocol an exit path has come.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ExitPhase {
    /// After the call: the status is not read yet.
    Called,
    /// The status is nonzero.
    Failed,
    /// The status is zero: the trap word is not read yet.
    Succeeded,
    /// The trap word is nonzero. The flag records its copy to this unit's own
    /// trap slot.
    Trapped { copied: bool },
    /// The trap word is zero. The flag records the result word's copy to this
    /// unit's own result slot.
    Returned { copied: bool, record: RecordPhase },
}

pub(super) type Matched<T> = Result<T, &'static str>;

/// Match one unit call against the whole protocol of a tail call.
///
/// `callee` lays out the frame the exits read, `own` the one they write. They
/// are the same layout for a self call.
pub(super) fn match_tail_call(
    func: &IndexedFunction<'_>,
    call: Inst,
    callee: &UnitFrameLayout,
    own: &UnitFrameLayout,
) -> Result<Matched<TailCall>, CraneliftBackendError> {
    // Units that pass a returned step up to one owner have records of one size.
    if record_size(callee) != record_size(own) {
        return Ok(Err(
            "the callee's record of a returned step has another size than this unit's",
        ));
    }
    let record = match (&callee.pending_vis, &own.pending_vis) {
        (Some(source), Some(destination)) => record_words(source, destination)?,
        _ => Vec::new(),
    };
    let Some(entry) = func.layout.entry_block() else {
        return Ok(Err("no entry block"));
    };
    let &[frame, services] = func.dfg.block_params(entry) else {
        return Ok(Err("the entry block does not take a frame and services"));
    };
    let &[envelope, passed_services] = func.dfg.inst_args(call) else {
        return Ok(Err("the call does not pass a frame and services"));
    };
    if func.dfg.resolve_aliases(passed_services) != services {
        return Ok(Err("the call passes different services"));
    }
    let Some((header, 0)) = resolve_stack_address(func, envelope)? else {
        return Ok(Err("the callee frame is not a stack slot"));
    };
    let payload = match callee_payload(func, call, header, frame)? {
        Ok(payload) => payload,
        Err(reason) => return Ok(Err(reason)),
    };
    Ok(
        exits_pass_through(func, call, payload, frame, callee, own, &record)
            .map(|()| TailCall { call, payload }),
    )
}

/// The payload slot the callee frame `header` names at `call`.
///
/// The header slot must be used by nothing but its two field stores, both in
/// the call's own block before it, and the call: then what those stores wrote
/// is what the callee reads.
fn callee_payload(
    func: &IndexedFunction<'_>,
    call: Inst,
    header: StackSlot,
    frame: Value,
) -> Result<Matched<StackSlot>, CraneliftBackendError> {
    let block = func.layout.inst_block(call);
    let mut addresses = BTreeSet::new();
    let mut slots = None;
    let mut context = None;
    for inst in func.insts() {
        match func.dfg.insts[inst] {
            InstructionData::StackStore {
                arg,
                stack_slot,
                offset,
                ..
            } if stack_slot == header => {
                if func.layout.inst_block(inst) != block || func.layout.pp_cmp(inst, call).is_gt() {
                    return Ok(Err("the callee frame is written away from the call"));
                }
                let field = match i32::from(offset) {
                    UNIT_CALL_FRAME_SLOTS => &mut slots,
                    UNIT_CALL_FRAME_HOST_DISPATCH_CONTEXT => &mut context,
                    _ => return Ok(Err("the callee frame has an unknown field")),
                };
                if field.replace(arg).is_some() {
                    return Ok(Err("a callee frame field is written twice"));
                }
            }
            InstructionData::StackLoad {
                opcode, stack_slot, ..
            } if stack_slot == header => {
                if opcode != Opcode::StackAddr {
                    return Ok(Err("the callee frame is read back"));
                }
                addresses.extend(func.dfg.inst_results(inst).iter().copied());
            }
            _ => {}
        }
    }
    for inst in func.insts().filter(|inst| *inst != call) {
        if func
            .dfg
            .inst_values(inst)
            .any(|value| addresses.contains(&func.dfg.resolve_aliases(value)))
        {
            return Ok(Err("the callee frame address has another use"));
        }
    }
    let (Some(slots), Some(context)) = (slots, context) else {
        return Ok(Err("the callee frame is not filled"));
    };
    if !loads_frame_field(func, context, frame, UNIT_CALL_FRAME_HOST_DISPATCH_CONTEXT) {
        return Ok(Err("the call passes a different host-dispatch context"));
    }
    match resolve_stack_address(func, slots)? {
        Some((payload, 0)) => Ok(Ok(payload)),
        _ => Ok(Err("the callee payload is not a stack slot")),
    }
}

/// Whether `value` is this unit's own frame field at `field`, as its prologue
/// loads it.
fn loads_frame_field(func: &Function, value: Value, frame: Value, field: i32) -> bool {
    let ValueDef::Result(inst, 0) = func.dfg.value_def(func.dfg.resolve_aliases(value)) else {
        return false;
    };
    matches!(
        func.dfg.insts[inst],
        InstructionData::Load { opcode: Opcode::Load, arg, offset, .. }
            if func.dfg.resolve_aliases(arg) == frame && i32::from(offset) == field
    )
}

/// Follow every path from `call` to a return and require the exact
/// pass-through of the status, the trap word and the result word, and the exact
/// copy of `record`, the words of a returned step.
fn exits_pass_through(
    func: &Function,
    call: Inst,
    payload: StackSlot,
    frame: Value,
    callee: &UnitFrameLayout,
    own: &UnitFrameLayout,
    record: &[(i32, i32)],
) -> Matched<()> {
    let &[status] = func.dfg.inst_results(call) else {
        return Err("the call does not return one status");
    };
    let member = record.last().map(|(from, _)| *from);
    let mut paths = vec![(
        func.layout.next_inst(call),
        ExitPhase::Called,
        BTreeMap::from([(status, ExitWord::Status)]),
        BTreeSet::new(),
    )];
    while let Some((mut cursor, mut phase, mut words, mut visited)) = paths.pop() {
        loop {
            let inst = cursor.ok_or("an exit block has no terminator")?;
            cursor = func.layout.next_inst(inst);
            let word = |words: &BTreeMap<Value, ExitWord>, value: Value| {
                let value = func.dfg.resolve_aliases(value);
                words
                    .get(&value)
                    .copied()
                    .or_else(|| match func.dfg.value_def(value) {
                        ValueDef::Result(definition, 0) => match func.dfg.insts[definition] {
                            InstructionData::UnaryImm {
                                opcode: Opcode::Iconst,
                                imm,
                            } => Some(ExitWord::Constant(imm.bits())),
                            _ => None,
                        },
                        _ => None,
                    })
            };
            let enter = |words: &BTreeMap<Value, ExitWord>,
                         destination: &cranelift_codegen::ir::BlockCall,
                         phase: ExitPhase|
             -> Matched<_> {
                let block: Block = destination.block(&func.dfg.value_lists);
                let mut visited = visited.clone();
                if !visited.insert(block) {
                    return Err("an exit path loops");
                }
                let mut next = words.clone();
                for (parameter, argument) in func
                    .dfg
                    .block_params(block)
                    .iter()
                    .zip(destination.args_slice(&func.dfg.value_lists))
                {
                    match word(words, *argument) {
                        Some(known) => next.insert(*parameter, known),
                        None => next.remove(parameter),
                    };
                }
                Ok((func.layout.first_inst(block), phase, next, visited))
            };
            match &func.dfg.insts[inst] {
                InstructionData::UnaryImm {
                    opcode: Opcode::Iconst,
                    ..
                } => {}
                InstructionData::IntCompareImm {
                    opcode: Opcode::IcmpImm,
                    arg,
                    cond,
                    imm,
                } if *cond == IntCC::NotEqual && imm.bits() == 0 => {
                    let test = match word(&words, *arg) {
                        Some(ExitWord::Status) => ExitWord::Failed,
                        Some(ExitWord::Trap) => ExitWord::Trapped,
                        Some(ExitWord::Record(from)) if Some(from) == member => ExitWord::Present,
                        _ => {
                            return Err(
                                "an exit tests a word other than the status, trap or member",
                            )
                        }
                    };
                    words.insert(func.dfg.inst_results(inst)[0], test);
                }
                InstructionData::StackLoad {
                    opcode: Opcode::StackLoad,
                    stack_slot,
                    offset,
                } if *stack_slot == payload
                    && func.dfg.value_type(func.dfg.inst_results(inst)[0]) == types::I64 =>
                {
                    let offset = i32::from(*offset);
                    let loaded = match phase {
                        ExitPhase::Succeeded if offset == callee.trap => ExitWord::Trap,
                        ExitPhase::Returned { .. } if offset == callee.result => ExitWord::Result,
                        ExitPhase::Returned { .. }
                            if record.iter().any(|(from, _)| *from == offset) =>
                        {
                            ExitWord::Record(offset)
                        }
                        _ => return Err("an exit reads another word of the callee frame"),
                    };
                    words.insert(func.dfg.inst_results(inst)[0], loaded);
                }
                InstructionData::Store {
                    opcode: Opcode::Store,
                    args: [stored, address],
                    offset,
                    ..
                } if loads_frame_field(func, *address, frame, UNIT_CALL_FRAME_SLOTS) => {
                    let offset = i32::from(*offset);
                    phase = match (phase, word(&words, *stored)) {
                        (ExitPhase::Trapped { copied: false }, Some(ExitWord::Trap))
                            if offset == own.trap =>
                        {
                            ExitPhase::Trapped { copied: true }
                        }
                        (
                            ExitPhase::Returned {
                                copied: false,
                                record,
                            },
                            Some(ExitWord::Result),
                        ) if offset == own.result => ExitPhase::Returned {
                            copied: true,
                            record,
                        },
                        (
                            ExitPhase::Returned {
                                copied,
                                record: RecordPhase::Copied(words),
                            },
                            Some(ExitWord::Record(from)),
                        ) if record.get(words) == Some(&(from, offset)) => ExitPhase::Returned {
                            copied,
                            record: RecordPhase::Copied(words + 1),
                        },
                        _ => return Err("an exit writes another word of this unit's frame"),
                    };
                }
                InstructionData::Jump {
                    opcode: Opcode::Jump,
                    destination,
                } => {
                    let next = enter(&words, destination, phase)?;
                    (cursor, phase, words, visited) = next;
                }
                InstructionData::Brif {
                    arg,
                    blocks: [taken, other],
                    ..
                } => {
                    let (set, clear) = match (phase, word(&words, *arg)) {
                        (ExitPhase::Called, Some(ExitWord::Failed)) => {
                            (ExitPhase::Failed, ExitPhase::Succeeded)
                        }
                        (ExitPhase::Succeeded, Some(ExitWord::Trapped)) => (
                            ExitPhase::Trapped { copied: false },
                            ExitPhase::Returned {
                                copied: false,
                                record: RecordPhase::Untested,
                            },
                        ),
                        (
                            ExitPhase::Returned {
                                copied,
                                record: RecordPhase::Untested,
                            },
                            Some(ExitWord::Present),
                        ) => (
                            ExitPhase::Returned {
                                copied,
                                record: RecordPhase::Copied(0),
                            },
                            ExitPhase::Returned {
                                copied,
                                record: RecordPhase::Absent,
                            },
                        ),
                        _ => return Err("an exit branches on another condition"),
                    };
                    let taken = enter(&words, taken, set)?;
                    let other = enter(&words, other, clear)?;
                    paths.push(taken);
                    (cursor, phase, words, visited) = other;
                }
                InstructionData::MultiAry {
                    opcode: Opcode::Return,
                    ..
                } => {
                    let &[returned] = func.dfg.inst_args(inst) else {
                        return Err("an exit does not return one status");
                    };
                    match (phase, word(&words, returned)) {
                        (ExitPhase::Failed, Some(ExitWord::Status))
                        | (ExitPhase::Trapped { copied: true }, Some(ExitWord::Constant(0))) => {}
                        (
                            ExitPhase::Returned {
                                copied: true,
                                record: phase,
                            },
                            Some(ExitWord::Constant(0)),
                        ) if match phase {
                            RecordPhase::Untested => record.is_empty(),
                            RecordPhase::Absent => true,
                            RecordPhase::Copied(words) => words == record.len(),
                        } => {}
                        _ => {
                            return Err("an exit returns something other than the callee's outcome")
                        }
                    }
                    break;
                }
                _ => return Err("an exit does something other than pass the outcome through"),
            }
        }
    }
    Ok(())
}

/// The sources of an address.
#[derive(Default)]
struct AddressSources {
    /// The stack slots it can point into.
    slots: BTreeSet<StackSlot>,
    /// Every other value its arithmetic ends at: a loaded word, a call result,
    /// a constant, or a source such as `get_stack_pointer`. If one of them can
    /// hold a stack address, it can point into a slot `slots` does not name, so
    /// a caller must put them all through `reached`.
    unresolved: BTreeSet<Value>,
}

/// The precondition that no address of a stack slot of this Function reaches a
/// word the next iteration can read (Architect evt_2hzemp9n1h9w9, item 2).
///
/// A call keeps its caller's stack slots alive for as long as the callee runs.
/// A jump does not: the next iteration writes the same slots, so a node or an
/// argument holding the address of one would silently read the new contents.
///
/// Three populations can carry such an address, and each is walked back to its
/// sources: the call's own Parameter and Capture words, the value of every
/// `store_scalar`, and every leaf of every transfer helper, whose body stores
/// scalars and does not pass this seam's caller.
pub(super) struct StackAddressPin<'f, 'g> {
    func: &'g IndexedFunction<'f>,
    /// Whether the first parameter is a frame that a generated caller owns, as
    /// every unit's is.
    has_frame: bool,
    /// Every value stored into each stack slot of this Function.
    stores: BTreeMap<StackSlot, Vec<Value>>,
    /// The words stored at an exact offset of a stack slot.
    words: BTreeSet<(StackSlot, i32)>,
    /// Why the walk refuses every self call here: a node scalar can hold a
    /// stack address, or the stores of this Function cannot all be placed.
    scalars: Result<(), String>,
}

impl<'f, 'g> StackAddressPin<'f, 'g> {
    pub(super) fn new(
        func: &'g IndexedFunction<'f>,
        writers: &ScalarWriters,
        has_frame: bool,
    ) -> Result<Self, CraneliftBackendError> {
        let mut pin = Self {
            func,
            has_frame,
            stores: BTreeMap::new(),
            words: BTreeSet::new(),
            scalars: Ok(()),
        };
        let Some(store_scalar) = writers.store_scalar else {
            pin.scalars = Err("the scalar store helper is not known".to_string());
            return Ok(pin);
        };
        let mut scalars = Vec::new();
        let mut unresolved_addresses = BTreeSet::new();
        for inst in func.insts() {
            let data = &func.dfg.insts[inst];
            match data {
                InstructionData::StackStore {
                    arg,
                    stack_slot,
                    offset,
                    ..
                } => {
                    pin.stores.entry(*stack_slot).or_default().push(*arg);
                    pin.words.insert((*stack_slot, i32::from(*offset)));
                }
                InstructionData::Store {
                    args: [stored, address],
                    ..
                }
                | InstructionData::StoreNoOffset {
                    args: [stored, address],
                    ..
                } => {
                    let address = pin.address_sources(*address)?;
                    if let Some(object) = address
                        .unresolved
                        .iter()
                        .find(|source| is_data_address(func, **source))
                    {
                        pin.scalars = Err(format!("a store can write a data object: {object}"));
                        return Ok(pin);
                    }
                    for slot in address.slots {
                        pin.stores.entry(slot).or_default().push(*stored);
                    }
                    unresolved_addresses.extend(
                        address
                            .unresolved
                            .into_iter()
                            .filter(|source| !pin.is_incoming_frame(*source)),
                    );
                }
                InstructionData::Call { .. } => {
                    let first = match direct_callee(func, inst) {
                        Some(callee) if callee == store_scalar => 2,
                        Some(callee) if writers.transfer_helpers.contains(&callee) => 2,
                        _ => continue,
                    };
                    scalars.extend(func.dfg.inst_args(inst).iter().skip(first).copied());
                }
                _ if !data.opcode().is_call() && data.opcode().can_store() => {
                    pin.scalars = Err(format!(
                        "{} stores a word the walk cannot name",
                        data.opcode()
                    ));
                    return Ok(pin);
                }
                _ => {}
            }
        }
        // A store through a stack address that names no slot writes one `stores`
        // does not show, so nothing read back from a slot can be trusted.
        if let Some(source) = pin.reached(unresolved_addresses.into_iter().collect())? {
            pin.scalars = Err(format!(
                "a store can write a stack slot the walk cannot name: {source}"
            ));
            return Ok(pin);
        }
        pin.scalars = pin.reached(scalars)?.map_or(Ok(()), |source| {
            Err(format!("a node scalar can hold a stack address: {source}"))
        });
        Ok(pin)
    }

    /// Whether `call` can become a jump without a stack address outliving the
    /// iteration that made it.
    pub(super) fn admits(
        &self,
        tail_call: &TailCall,
        layout: &UnitFrameLayout,
    ) -> Result<Result<(), String>, CraneliftBackendError> {
        if let Err(reason) = &self.scalars {
            return Ok(Err(reason.clone()));
        }
        let payload = tail_call.payload;
        if layout
            .inputs
            .iter()
            .any(|offset| !self.words.contains(&(payload, *offset)))
        {
            return Ok(Err(
                "an input word of the callee has no visible store".to_string()
            ));
        }
        // Every word stored in the payload slot, so an input word written on
        // several paths is followed on each.
        let words = self.stores.get(&payload).cloned().unwrap_or_default();
        Ok(self.reached(words)?.map_or(Ok(()), |source| {
            Err(format!("an argument can hold a stack address: {source}"))
        }))
    }

    /// The first source of `values` that is, or cannot be shown not to be, the
    /// address of a stack slot of this Function.
    fn reached(&self, values: Vec<Value>) -> Result<Option<String>, CraneliftBackendError> {
        let func = self.func;
        let mut seen = BTreeSet::new();
        let mut pending = values;
        while let Some(value) = pending.pop() {
            let value = func.dfg.resolve_aliases(value);
            if !seen.insert(value) {
                continue;
            }
            if self.is_incoming_frame(value) {
                return Ok(Some(format!("{value} points into the incoming frame")));
            }
            let inst = match func.dfg.value_def(value) {
                ValueDef::Param(block, index) => {
                    pending.extend(self.incoming(block, index)?);
                    continue;
                }
                ValueDef::Union(left, right) => {
                    pending.extend([left, right]);
                    continue;
                }
                ValueDef::Result(inst, _) => inst,
            };
            let data = &func.dfg.insts[inst];
            match data {
                InstructionData::Call { .. }
                | InstructionData::CallIndirect { .. }
                | InstructionData::UnaryImm {
                    opcode: Opcode::Iconst,
                    ..
                }
                | InstructionData::UnaryIeee32 { .. }
                | InstructionData::UnaryIeee64 { .. } => {}
                _ if is_comparison(func, inst) || is_data_address(func, value) => {}
                InstructionData::StackLoad {
                    opcode: Opcode::StackLoad,
                    stack_slot,
                    ..
                } => {
                    pending.extend(self.stores.get(stack_slot).into_iter().flatten());
                }
                InstructionData::Load { arg, .. } | InstructionData::LoadNoOffset { arg, .. }
                    if !data.opcode().can_store() =>
                {
                    // A load of other memory reads what some store put there,
                    // and the scalar walk covers the stores of a node.
                    let address = self.address_sources(*arg)?;
                    for slot in &address.slots {
                        pending.extend(self.stores.get(slot).into_iter().flatten());
                    }
                    // A word read out of the incoming frame is an input.
                    pending.extend(
                        address
                            .unresolved
                            .into_iter()
                            .filter(|source| !self.is_incoming_frame(*source)),
                    );
                }
                _ => match forwarded_operands(func, inst) {
                    Some(operands) => pending.extend(operands),
                    None => {
                        return Ok(Some(format!("{value} = {}", func.dfg.display_inst(inst))));
                    }
                },
            }
        }
        Ok(None)
    }

    /// Whether `value` is this unit's own frame envelope or its slot region.
    /// The next activation writes over that region.
    fn is_incoming_frame(&self, value: Value) -> bool {
        if !self.has_frame {
            return false;
        }
        let func = self.func;
        let Some(entry) = func.layout.entry_block() else {
            return true;
        };
        let Some(frame) = func.dfg.block_params(entry).first().copied() else {
            return true;
        };
        value == frame || loads_frame_field(func, value, frame, UNIT_CALL_FRAME_SLOTS)
    }

    /// Where `address` can come from, by address arithmetic alone.
    fn address_sources(&self, address: Value) -> Result<AddressSources, CraneliftBackendError> {
        let func = self.func;
        let mut sources = AddressSources::default();
        let mut seen = BTreeSet::new();
        let mut pending = vec![address];
        while let Some(value) = pending.pop() {
            let value = func.dfg.resolve_aliases(value);
            if !seen.insert(value) {
                continue;
            }
            match func.dfg.value_def(value) {
                ValueDef::Param(block, index) => pending.extend(self.incoming(block, index)?),
                ValueDef::Union(left, right) => pending.extend([left, right]),
                ValueDef::Result(inst, _) if is_comparison(func, inst) => {}
                ValueDef::Result(inst, _) => match func.dfg.insts[inst] {
                    InstructionData::StackLoad {
                        opcode: Opcode::StackAddr,
                        stack_slot,
                        ..
                    } => {
                        sources.slots.insert(stack_slot);
                    }
                    _ => match forwarded_operands(func, inst) {
                        Some(operands) => pending.extend(operands),
                        None => {
                            sources.unresolved.insert(value);
                        }
                    },
                },
            }
        }
        Ok(sources)
    }

    /// The values a block parameter takes. The entry block's are the caller's.
    fn incoming(&self, block: Block, index: usize) -> Result<Vec<Value>, CraneliftBackendError> {
        let mut incoming = Vec::new();
        if self.func.layout.entry_block() == Some(block) {
            return Ok(incoming);
        }
        for predecessor in self.func.cfg().pred_iter(block) {
            let data = &self.func.dfg.insts[predecessor.inst];
            for destination in data.branch_destination(&self.func.dfg.jump_tables) {
                if destination.block(&self.func.dfg.value_lists) != block {
                    continue;
                }
                let arguments = destination.args_slice(&self.func.dfg.value_lists);
                incoming.push(*arguments.get(index).ok_or_else(|| {
                    backend_module(
                        LoweringCause::FinishedCode,
                        "a branch omits a block argument".to_string(),
                    )
                })?);
            }
        }
        Ok(incoming)
    }
}

/// The operands `inst` computes its results from, when it computes them from
/// nothing else: it reads no memory, has no side effect, and has an operand.
/// If no operand can hold a stack address, no result can.
///
/// `None` for an instruction without operands, so `stack_addr` and
/// `get_stack_pointer` are sources and never forwarded. A comparison qualifies
/// although its result is a truth value, so a caller handles it first.
fn forwarded_operands(func: &Function, inst: Inst) -> Option<Vec<Value>> {
    let opcode = func.dfg.insts[inst].opcode();
    if opcode.is_call()
        || opcode.is_branch()
        || opcode.is_terminator()
        || opcode.can_load()
        || opcode.can_store()
        || opcode.other_side_effects()
    {
        return None;
    }
    let operands = func.dfg.inst_args(inst);
    let operands = if opcode == Opcode::Select {
        &operands[1..]
    } else {
        operands
    };
    (!operands.is_empty()).then(|| operands.to_vec())
}

/// Whether `value` is the address of a data object of the module. The linker
/// places such an object, so it is in no stack frame, and the lowering declares
/// every one of them read-only (`constant_text.rs`, `seed_material.rs`), so a
/// word loaded from one is no stack address either. `new` refuses a store into
/// one, which keeps the second half true. Any other kind of global value can
/// be, or can load, an address this walk knows nothing about.
fn is_data_address(func: &Function, value: Value) -> bool {
    let ValueDef::Result(inst, 0) = func.dfg.value_def(func.dfg.resolve_aliases(value)) else {
        return false;
    };
    let InstructionData::UnaryGlobalValue {
        opcode: Opcode::GlobalValue,
        global_value,
    } = func.dfg.insts[inst]
    else {
        return false;
    };
    matches!(
        func.global_values[global_value],
        GlobalValueData::Symbol { tls: false, .. }
    )
}

fn is_comparison(func: &Function, inst: Inst) -> bool {
    matches!(
        func.dfg.insts[inst],
        InstructionData::IntCompare { .. }
            | InstructionData::IntCompareImm { .. }
            | InstructionData::FloatCompare { .. }
    )
}

/// How `func` could keep the address of one of its own stack slots in a node.
#[cfg(feature = "px8-ds-test-support")]
pub(super) fn keeps_an_own_address(
    func: &Function,
    writers: &ScalarWriters,
) -> Result<Option<String>, CraneliftBackendError> {
    let func = IndexedFunction::new(func);
    Ok(StackAddressPin::new(&func, writers, false)?.scalars.err())
}

/// How `func` could keep the address of a frame or an out slot that its caller
/// owns: in a node, or, for a helper that writes an out slot, by any use of
/// that slot's address but a store to it or a call. It takes the first
/// parameter for a frame, which the root adapter's is not.
#[cfg(feature = "px8-ds-test-support")]
pub(super) fn keeps_a_callers_address(
    func: &Function,
    id: FuncId,
    writers: &ScalarWriters,
) -> Result<Option<String>, CraneliftBackendError> {
    let func = IndexedFunction::new(func);
    if let Err(reason) = StackAddressPin::new(&func, writers, true)?.scalars {
        return Ok(Some(reason));
    }
    let entry = func.layout.entry_block();
    let Some(&[_, out, ..]) = entry.map(|entry| func.dfg.block_params(entry)) else {
        return Ok(None);
    };
    if !writers.transfer_helpers.contains(&id) {
        return Ok(None);
    }
    for inst in func.insts() {
        let uses = |values: &[Value]| {
            values
                .iter()
                .any(|value| func.dfg.resolve_aliases(*value) == out)
        };
        let written = match &func.dfg.insts[inst] {
            InstructionData::Store {
                args: [stored, _], ..
            } => !uses(&[*stored]),
            InstructionData::Call { .. } => {
                direct_callee(&func, inst) != writers.store_scalar || writers.store_scalar.is_none()
            }
            _ => false,
        };
        if !written && uses(&func.dfg.inst_values(inst).collect::<Vec<_>>()) {
            let inst = func.dfg.display_inst(inst);
            return Ok(Some(format!(
                "the out slot's address has another use: {inst}"
            )));
        }
    }
    Ok(None)
}

/// One finished Function that called itself as emitted.
#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SelfTailCallObservation {
    pub function: u32,
    /// The declaration the Function implements, when it implements one.
    pub declaration: Option<String>,
    /// Direct calls of itself as emitted.
    pub emitted: usize,
    /// Direct calls of itself in the Function that was defined.
    pub remaining: usize,
    /// Why each remaining call was kept.
    pub kept: Vec<String>,
}

#[cfg(feature = "px8-ds-test-support")]
thread_local! {
    static SELF_TAIL_CALLS: std::cell::RefCell<Option<Vec<SelfTailCallObservation>>> =
        const { std::cell::RefCell::new(None) };
}

/// Run `f` and return a row for each Function defined in it that called itself
/// as emitted.
#[cfg(feature = "px8-ds-test-support")]
pub fn with_self_tail_call_observations<T>(
    f: impl FnOnce() -> T,
) -> (T, Vec<SelfTailCallObservation>) {
    let prior = SELF_TAIL_CALLS.with(|cell| cell.borrow_mut().replace(Vec::new()));
    let out = f();
    let rows = SELF_TAIL_CALLS
        .with(|cell| std::mem::replace(&mut *cell.borrow_mut(), prior))
        .unwrap_or_default();
    (out, rows)
}

#[cfg(feature = "px8-ds-test-support")]
fn record_self_tail_calls(row: SelfTailCallObservation) {
    SELF_TAIL_CALLS.with(|cell| {
        if let Some(rows) = cell.borrow_mut().as_mut() {
            rows.push(row);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::super::loop_head::stand_in::{self, Does};
    use super::*;
    use crate::activation_services::UNIT_CALL_FRAME_BYTES;
    use crate::cranelift_backend::artifact::new_jit_module_for_lowering_tests;
    use cranelift_codegen::ir::{
        AbiParam, ArgumentPurpose, ExternalName, FuncRef, StackSlotData, StackSlotKind,
        UserFuncName,
    };
    use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
    use cranelift_jit::JITModule;
    use cranelift_module::{Linkage, Module};

    const COUNT: i32 = 0;
    const FIRST: i32 = 8;
    const SECOND: i32 = 16;
    const CONTROL: i32 = 24;
    const TRAP: i32 = 32;
    const RESULT: i32 = 40;
    /// The record of a returned step: a member, two captures and one
    /// continuation input.
    const MEMBER: i32 = 48;
    const RECORD: PendingVisFrameRegion = PendingVisFrameRegion {
        discriminant: MEMBER,
        captures: 56,
        continuation_inputs: 72,
        frame_bytes: 80,
    };
    const FRAME_WORDS: usize = 10;

    fn layout() -> UnitFrameLayout {
        UnitFrameLayout {
            inputs: vec![COUNT, FIRST, SECOND],
            cleared: vec![CONTROL, TRAP, RESULT],
            trap: TRAP,
            result: RESULT,
            pending_vis: None,
        }
    }

    /// The layout of the fixture's frame. The shapes with a step have a record.
    fn layout_of(shape: Shape) -> UnitFrameLayout {
        UnitFrameLayout {
            pending_vis: shape.has_record().then_some(RECORD),
            ..layout()
        }
    }

    /// The one thing each fixture changes about the matching self tail call.
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum Shape {
        TailCall,
        ControlStackTopBeforeReturn,
        StackAddressStored,
        StackAddressLeaf,
        StackAddressArgument,
        ShiftedArgument,
        ShiftedStackAddressArgument,
        StackPointerArgument,
        /// The word passed is an address in a data object of the module.
        DataAddressArgument,
        /// The word passed is read from such an object.
        WordLoadedFromData,
        WordStoredIntoData,
        ThreadLocalAddressArgument,
        VmContextArgument,
        StackAddressStoredThroughLoadedAddress,
        StackAddressLoadedThroughLoadedAddress,
        StackAddressStoredThroughStackPointer,
        StackAddressPassedThroughStackPointer,
        WordLoadedThroughStackPointer,
        WordLoadedThroughCallResult,
        OtherHostDispatchContext,
        OtherServices,
        ResultUsed,
        TrapDropped,
        /// The frame has a record, and the last call returns a step.
        ReturnsAStep,
        /// The same, but the last call returns no step, and each call before it
        /// leaves a member in the unit's own record.
        ReturnsNoStep,
        /// The exit copies the record without its first capture.
        RecordWordLeftOut,
        /// The exit writes each capture where the other belongs.
        RecordWordsSwapped,
        /// The exit copies the record without a test of the member.
        RecordMemberUntested,
        /// The exit does not copy the record.
        RecordDropped,
    }

    impl Shape {
        fn has_record(self) -> bool {
            matches!(
                self,
                Self::ReturnsAStep
                    | Self::ReturnsNoStep
                    | Self::RecordWordLeftOut
                    | Self::RecordWordsSwapped
                    | Self::RecordMemberUntested
                    | Self::RecordDropped
            )
        }
    }

    struct Fixture {
        module: JITModule,
        ctx: cranelift_codegen::Context,
        unit: FuncId,
        writers: ScalarWriters,
        release: FuncId,
    }

    fn slot(builder: &mut FunctionBuilder<'_>, bytes: usize) -> StackSlot {
        builder.create_sized_stack_slot(StackSlotData::new(
            StackSlotKind::ExplicitSlot,
            u32::try_from(bytes).expect("small"),
            3,
        ))
    }

    /// `unit(count, first, second)` returns `first + control` when `count` is
    /// zero, and otherwise returns `unit(count - 1, second, first)`. It writes
    /// its own Control slot before it calls, so a loop that did not clear the
    /// slot would return a different word. It also stores a scalar, calls a
    /// transfer helper with an out pointer, and tests a word a callee wrote,
    /// as generated bodies do.
    fn fixture(shape: Shape) -> Fixture {
        fixture_with(shape, Does::Nothing)
    }

    fn fixture_with(shape: Shape, release: Does) -> Fixture {
        let mut module = new_jit_module_for_lowering_tests().expect("JIT module constructs");
        let release = stand_in::define(&mut module, release);
        let mut helper = |name: &str, parameters: usize| {
            let mut signature = module.make_signature();
            signature
                .params
                .extend((0..parameters).map(|_| AbiParam::new(types::I64)));
            signature.returns.push(AbiParam::new(types::I64));
            let id = module
                .declare_function(name, Linkage::Local, &signature)
                .expect("declares");
            let mut ctx = module.make_context();
            ctx.func = Function::with_name_signature(UserFuncName::user(0, id.as_u32()), signature);
            let mut context = FunctionBuilderContext::new();
            let mut builder = FunctionBuilder::new(&mut ctx.func, &mut context);
            let entry = builder.create_block();
            builder.append_block_params_for_function_params(entry);
            builder.switch_to_block(entry);
            let zero = builder.ins().iconst(types::I64, 0);
            builder.ins().return_(&[zero]);
            builder.seal_all_blocks();
            builder.finalize();
            module.define_function(id, &mut ctx).expect("defines");
            id
        };
        let store_scalar = helper("store_scalar", 3);
        let transfer = helper("transfer", 3);
        let cstack_top = helper("cstack_top", 2);
        let mut signature = module.make_signature();
        signature
            .params
            .extend([AbiParam::new(types::I64), AbiParam::new(types::I64)]);
        signature.returns.push(AbiParam::new(types::I64));
        if shape == Shape::VmContextArgument {
            // A function without such a parameter may not name the context.
            signature.params[1].purpose = ArgumentPurpose::VMContext;
        }
        let unit = module
            .declare_function("unit", Linkage::Local, &signature)
            .expect("declares");
        let mut ctx = module.make_context();
        ctx.func = Function::with_name_signature(UserFuncName::user(0, unit.as_u32()), signature);
        let refs = [unit, store_scalar, transfer, cstack_top]
            .map(|id| module.declare_func_in_func(id, &mut ctx.func));
        emit_unit(&mut ctx.func, refs, shape);
        verify_cranelift_function(&ctx.func, module.isa()).expect("the fixture verifies");
        let writers = ScalarWriters {
            store_scalar: Some(store_scalar),
            transfer_helpers: BTreeSet::from([transfer]),
        };
        Fixture {
            module,
            ctx,
            unit,
            writers,
            release,
        }
    }

    fn emit_unit(func: &mut Function, refs: [FuncRef; 4], shape: Shape) {
        let [unit, store_scalar, transfer, cstack_top] = refs;
        let flags = MemFlags::trusted();
        let mut context = FunctionBuilderContext::new();
        let mut builder = FunctionBuilder::new(func, &mut context);
        let scratch = slot(&mut builder, 8);
        let cell = slot(&mut builder, 8);
        let payload = slot(&mut builder, FRAME_WORDS * 8);
        let header = slot(&mut builder, UNIT_CALL_FRAME_BYTES as usize);
        let entry = builder.create_block();
        builder.append_block_params_for_function_params(entry);
        builder.switch_to_block(entry);
        let &[frame, services] = builder.block_params(entry) else {
            unreachable!()
        };
        let slots = builder
            .ins()
            .load(types::I64, flags, frame, UNIT_CALL_FRAME_SLOTS);
        let host = builder.ins().load(
            types::I64,
            flags,
            frame,
            UNIT_CALL_FRAME_HOST_DISPATCH_CONTEXT,
        );
        let count = builder.ins().load(types::I64, flags, slots, COUNT);
        let first = builder.ins().load(types::I64, flags, slots, FIRST);
        let second = builder.ins().load(types::I64, flags, slots, SECOND);
        let control = builder.ins().load(types::I64, flags, slots, CONTROL);
        let scratch_address = builder.ins().stack_addr(types::I64, scratch, 0);

        // A scalar store and a transfer. The out pointer is a stack address,
        // and so is the request a callee writes its flag through: neither is a
        // stored word.
        let stored = if shape == Shape::StackAddressStored {
            scratch_address
        } else {
            first
        };
        builder.ins().call(store_scalar, &[services, count, stored]);
        let out = builder.ins().stack_addr(types::I64, scratch, 0);
        let leaf = if shape == Shape::StackAddressLeaf {
            scratch_address
        } else {
            second
        };
        let answer = builder.ins().call(transfer, &[services, out, leaf]);
        let answer = builder.inst_results(answer)[0];
        let succeeded = builder.ins().icmp_imm(IntCC::Equal, answer, 0);
        let flag = builder.ins().uextend(types::I64, succeeded);
        builder.ins().call(store_scalar, &[services, count, flag]);

        let recurse = builder.create_block();
        let base = builder.create_block();
        let finish = builder.create_block();
        builder.append_block_param(finish, types::I64);
        builder.ins().brif(count, recurse, &[], base, &[]);

        builder.switch_to_block(base);
        if shape == Shape::ReturnsAStep {
            for offset in [MEMBER, 56, 64, 72] {
                let word = builder.ins().iadd_imm(first, i64::from(offset));
                builder.ins().store(flags, word, slots, offset);
            }
        }
        let word = builder.ins().iadd(first, control);
        builder.ins().jump(finish, &[word]);

        builder.switch_to_block(recurse);
        let dirty = builder.ins().iconst(types::I64, 0x5a5a);
        builder.ins().store(flags, dirty, slots, CONTROL);
        if shape == Shape::ReturnsNoStep {
            builder.ins().store(flags, dirty, slots, MEMBER);
        }
        let next = builder.ins().iadd_imm(count, -1);
        let passed = match shape {
            Shape::StackAddressArgument => {
                builder.ins().stack_store(scratch_address, cell, 0);
                builder.ins().stack_load(types::I64, cell, 0)
            }
            Shape::ShiftedArgument => builder.ins().sshr_imm(second, 32),
            Shape::ShiftedStackAddressArgument => builder.ins().sshr_imm(scratch_address, 32),
            Shape::StackPointerArgument => builder.ins().get_stack_pointer(types::I64),
            Shape::DataAddressArgument
            | Shape::WordLoadedFromData
            | Shape::WordStoredIntoData
            | Shape::ThreadLocalAddressArgument => {
                let object = builder.func.create_global_value(GlobalValueData::Symbol {
                    name: ExternalName::testcase("text"),
                    offset: 0.into(),
                    colocated: true,
                    tls: shape == Shape::ThreadLocalAddressArgument,
                });
                let object = builder.ins().global_value(types::I64, object);
                let address = builder.ins().iadd_imm(object, 8);
                match shape {
                    Shape::WordLoadedFromData => builder.ins().load(types::I64, flags, address, 0),
                    Shape::WordStoredIntoData => {
                        builder.ins().store(flags, first, address, 0);
                        second
                    }
                    _ => address,
                }
            }
            Shape::VmContextArgument => {
                let context = builder.func.create_global_value(GlobalValueData::VMContext);
                builder.ins().global_value(types::I64, context)
            }
            Shape::StackAddressStoredThroughLoadedAddress => {
                let pointer = slot(&mut builder, 8);
                let cell_address = builder.ins().stack_addr(types::I64, cell, 0);
                builder.ins().stack_store(cell_address, pointer, 0);
                let loaded = builder.ins().stack_load(types::I64, pointer, 0);
                builder.ins().store(flags, scratch_address, loaded, 0);
                builder.ins().stack_load(types::I64, cell, 0)
            }
            Shape::StackAddressLoadedThroughLoadedAddress => {
                let pointer = slot(&mut builder, 8);
                let cell_address = builder.ins().stack_addr(types::I64, cell, 0);
                builder.ins().stack_store(cell_address, pointer, 0);
                builder.ins().stack_store(scratch_address, cell, 0);
                let loaded = builder.ins().stack_load(types::I64, pointer, 0);
                builder.ins().load(types::I64, flags, loaded, 0)
            }
            // The argument itself is loaded from a named slot no visible store
            // gives a stack address, so only the store can refuse it.
            Shape::StackAddressStoredThroughStackPointer => {
                let pointer = builder.ins().get_stack_pointer(types::I64);
                builder.ins().store(flags, scratch_address, pointer, 0);
                builder.ins().stack_store(second, cell, 0);
                builder.ins().stack_load(types::I64, cell, 0)
            }
            Shape::StackAddressPassedThroughStackPointer => {
                let pointer = builder.ins().get_stack_pointer(types::I64);
                builder.ins().store(flags, scratch_address, pointer, 0);
                builder.ins().load(types::I64, flags, pointer, 0)
            }
            Shape::WordLoadedThroughStackPointer => {
                let pointer = builder.ins().get_stack_pointer(types::I64);
                builder.ins().load(types::I64, flags, pointer, 0)
            }
            Shape::WordLoadedThroughCallResult => {
                let node = builder.ins().call(store_scalar, &[services, count, second]);
                let node = builder.inst_results(node)[0];
                builder.ins().store(flags, second, node, 0);
                builder.ins().load(types::I64, flags, node, 0)
            }
            _ => {
                builder.ins().stack_store(second, cell, 0);
                builder.ins().stack_load(types::I64, cell, 0)
            }
        };
        let zero = builder.ins().iconst(types::I64, 0);
        for (word, offset) in [
            (next, COUNT),
            (passed, FIRST),
            (first, SECOND),
            (zero, CONTROL),
            (zero, TRAP),
            (zero, MEMBER),
        ] {
            builder.ins().stack_store(word, payload, offset);
        }
        let slots_address = builder.ins().stack_addr(types::I64, payload, 0);
        builder
            .ins()
            .stack_store(slots_address, header, UNIT_CALL_FRAME_SLOTS);
        let host = if shape == Shape::OtherHostDispatchContext {
            services
        } else {
            host
        };
        builder
            .ins()
            .stack_store(host, header, UNIT_CALL_FRAME_HOST_DISPATCH_CONTEXT);
        let envelope = builder.ins().stack_addr(types::I64, header, 0);
        let services = if shape == Shape::OtherServices {
            count
        } else {
            services
        };
        let call = builder.ins().call(unit, &[envelope, services]);
        let status = builder.inst_results(call)[0];
        let failed = builder.ins().icmp_imm(IntCC::NotEqual, status, 0);
        let failure = builder.create_block();
        let check = builder.create_block();
        let trap = builder.create_block();
        let result = builder.create_block();
        builder.ins().brif(failed, failure, &[], check, &[]);
        builder.switch_to_block(failure);
        builder.ins().return_(&[status]);
        builder.switch_to_block(check);
        let trap_word = builder.ins().stack_load(types::I64, payload, TRAP);
        let trapped = builder.ins().icmp_imm(IntCC::NotEqual, trap_word, 0);
        builder.ins().brif(trapped, trap, &[], result, &[]);
        builder.switch_to_block(trap);
        if shape != Shape::TrapDropped {
            builder.ins().store(flags, trap_word, slots, TRAP);
        }
        let done = builder.ins().iconst(types::I64, 0);
        builder.ins().return_(&[done]);
        builder.switch_to_block(result);
        let mut word = builder.ins().stack_load(types::I64, payload, RESULT);
        if shape.has_record() && shape != Shape::RecordDropped {
            let copy = builder.create_block();
            let ready = builder.create_block();
            if shape == Shape::RecordMemberUntested {
                builder.ins().jump(copy, &[]);
            } else {
                let member = builder.ins().stack_load(types::I64, payload, MEMBER);
                let present = builder.ins().icmp_imm(IntCC::NotEqual, member, 0);
                builder.ins().brif(present, copy, &[], ready, &[]);
            }
            builder.switch_to_block(copy);
            let words = match shape {
                Shape::RecordWordLeftOut => vec![(64, 64), (72, 72), (MEMBER, MEMBER)],
                Shape::RecordWordsSwapped => {
                    vec![(56, 64), (64, 56), (72, 72), (MEMBER, MEMBER)]
                }
                _ => vec![(56, 56), (64, 64), (72, 72), (MEMBER, MEMBER)],
            };
            for (from, to) in words {
                let word = builder.ins().stack_load(types::I64, payload, from);
                builder.ins().store(flags, word, slots, to);
            }
            builder.ins().jump(ready, &[]);
            builder.switch_to_block(ready);
        }
        if shape == Shape::ControlStackTopBeforeReturn {
            builder.ins().call(cstack_top, &[services, out]);
        }
        if shape == Shape::ResultUsed {
            word = builder.ins().iadd_imm(word, 1);
        }
        builder.ins().jump(finish, &[word]);

        // Both arms leave through one join, so the result word crosses a block
        // parameter on its way to this unit's result slot.
        builder.switch_to_block(finish);
        let word = builder.block_params(finish)[0];
        builder.ins().store(flags, word, slots, RESULT);
        let done = builder.ins().iconst(types::I64, 0);
        builder.ins().return_(&[done]);
        builder.seal_all_blocks();
        builder.finalize();
    }

    /// The status and result word of the finished `unit(inputs)`.
    fn run_unit(module: &JITModule, unit: FuncId, inputs: [i64; 3]) -> (i64, i64) {
        let (status, words) = run_frame(module, unit, inputs);
        (status, words[RESULT as usize / 8])
    }

    /// The status of the finished `unit(inputs)`, and the frame its caller reads.
    fn run_frame(module: &JITModule, unit: FuncId, inputs: [i64; 3]) -> (i64, [i64; FRAME_WORDS]) {
        // Fixed, so the depth a call per iteration would need cannot fit: a
        // million frames are at least 16 MB.
        const STACK_BYTES: usize = 256 * 1024;
        let code = module.get_finalized_function(unit) as usize;
        let services = stand_in::services();
        std::thread::Builder::new()
            .stack_size(STACK_BYTES)
            .spawn(move || {
                let [count, first, second] = inputs;
                let mut words = [0_i64; FRAME_WORDS];
                words[..3].copy_from_slice(&[count, first, second]);
                let mut envelope = [0_i64; UNIT_CALL_FRAME_BYTES as usize / 8];
                envelope[usize::try_from(UNIT_CALL_FRAME_SLOTS).unwrap() / 8] =
                    words.as_mut_ptr() as i64;
                // SAFETY: `code` is the finalized unit, whose module outlives
                // this thread; its signature is two words in and one out, and
                // the envelope names a live frame.
                let status = unsafe {
                    let run: extern "C" fn(*const i64, i64) -> i64 = std::mem::transmute(code);
                    run(envelope.as_ptr(), services)
                };
                (status, *std::hint::black_box(&words))
            })
            .expect("spawns")
            .join()
            .expect("runs")
    }

    /// Durable invariant (Architect evt_5x9en5df2hn2s). MEASURED: with a helper
    /// that renames the last input at every turn but a loop's first, the unit
    /// returns what its definition gives with the same renaming, twice in a row;
    /// and with one that refuses at the second turn, a loop that gets there
    /// returns -1. CLAIMED: the helper runs once a turn, before any input is
    /// read, over all of them, with state that starts at zero in every call of
    /// the unit. THE GAP: a hand-built unit, and a stand-in for the helper.
    #[test]
    fn a_loop_releases_before_it_reads_its_inputs() {
        let looping = |release: Does| {
            let Fixture {
                mut module,
                mut ctx,
                unit,
                writers,
                release,
            } = fixture_with(Shape::TailCall, release);
            rewrite(
                &mut module,
                &mut ctx,
                unit,
                &layout(),
                &writers,
                Some(release),
            )
            .expect("rewrites");
            module
                .define_function(unit, &mut ctx)
                .expect("the loop defines");
            module.finalize_definitions().expect("finalizes");
            (module, unit)
        };
        let by_definition = |count: i64| {
            let (mut first, mut second) = (11, 22);
            for _ in 0..count {
                (first, second) = (second, first + 1);
            }
            first
        };
        let (module, unit) = looping(Does::Renames);
        for count in [0, 1, 2, 7, 1000] {
            for _ in 0..2 {
                let observed = run_unit(&module, unit, [count, 11, 22]);
                assert_eq!(observed, (0, by_definition(count)), "count {count}");
            }
        }
        let (module, unit) = looping(Does::Refuses);
        assert_eq!(run_unit(&module, unit, [0, 11, 22]), (0, 11));
        assert_eq!(run_unit(&module, unit, [1, 11, 22]).0, -1);
    }

    /// Durable invariant (Architect evt_2hzemp9n1h9w9 item 4). MEASURED: a unit
    /// whose self call matches loses it, and the loop returns the word the
    /// recursion would for an odd and an even count, on a 256 KiB stack at a
    /// million iterations. Its arguments swap on every call and it dirties its
    /// Control slot, so a word copied to the wrong slot, or a frame that was
    /// not cleared, returns another word. CLAIMED: the rewrite
    /// is a loop with the call's meaning. THE GAP: a hand-built unit; the
    /// native rows run generated ones.
    #[test]
    fn a_matching_self_tail_call_becomes_a_loop() {
        let Fixture {
            mut module,
            mut ctx,
            unit,
            writers,
            release,
        } = fixture(Shape::TailCall);
        assert_eq!(
            calls_of(&ctx.func, unit).len(),
            1,
            "the fixture calls itself"
        );
        let kept = rewrite(
            &mut module,
            &mut ctx,
            unit,
            &layout(),
            &writers,
            Some(release),
        )
        .expect("rewrites");
        assert_eq!(kept, Vec::<String>::new());
        assert_eq!(calls_of(&ctx.func, unit), Vec::new());
        module
            .define_function(unit, &mut ctx)
            .expect("the loop defines");
        module.finalize_definitions().expect("finalizes");
        for (count, expected) in [(0, 11), (1_000_000, 11), (1_000_001, 22)] {
            let observed = run_unit(&module, unit, [count, 11, 22]);
            assert_eq!(observed, (0, expected), "count {count}");
        }
    }

    /// Durable invariant (Architect evt_25s9zy445vvzg). MEASURED: a unit whose
    /// frame has a record of a returned step loses its self call. When the last
    /// turn returns a step, the caller finds each word of the record in its
    /// place; when it returns none, and every turn before it left a member in
    /// the frame, the caller finds the member zero. CLAIMED: a self call that
    /// passes a step up becomes a loop with its meaning. THE GAP: a hand-built
    /// unit; no generated unit leaves a member in its own frame at such a call.
    #[test]
    fn a_self_call_that_passes_a_returned_step_up_becomes_a_loop() {
        for shape in [Shape::ReturnsAStep, Shape::ReturnsNoStep] {
            let Fixture {
                mut module,
                mut ctx,
                unit,
                writers,
                release,
            } = fixture(shape);
            let layout = layout_of(shape);
            let kept = rewrite(
                &mut module,
                &mut ctx,
                unit,
                &layout,
                &writers,
                Some(release),
            )
            .expect("rewrites");
            assert_eq!(kept, Vec::<String>::new(), "{shape:?}");
            assert_eq!(calls_of(&ctx.func, unit), Vec::new(), "{shape:?}");
            module
                .define_function(unit, &mut ctx)
                .expect("the loop defines");
            module.finalize_definitions().expect("finalizes");
            for (count, last) in [(0, 11), (1, 22), (2, 11), (1_000_000, 11), (1_000_001, 22)] {
                let (status, words) = run_frame(&module, unit, [count, 11, 22]);
                assert_eq!((status, words[5]), (0, last), "{shape:?}, count {count}");
                if shape == Shape::ReturnsAStep {
                    let record = [last + 48, last + 56, last + 64, last + 72];
                    assert_eq!(words[6..], record, "count {count}");
                } else {
                    assert_eq!(words[6], 0, "count {count}");
                }
            }
        }
    }

    /// Durable invariant (Architect evt_727qvgvd3ra56). MEASURED: the matching
    /// unit still becomes a loop when the word it passes is shifted first, when
    /// it is stored and loaded through an address a call returned, and when it is
    /// an address in a data object of the module or a word of one. CLAIMED: the
    /// pin follows a word through an instruction that computes from its operands
    /// alone, and takes neither a call's result nor a data object for an address
    /// of this unit's slots, so host-reply arithmetic, node fields and constant
    /// texts do not stop the rewrite. THE GAP: one such opcode; the units below
    /// that shift a stack address, that use the stack pointer as the address, and
    /// that pass another kind of global value or write a data object, are the
    /// refused pairs.
    #[test]
    fn a_word_computed_from_admitted_words_is_admitted() {
        for shape in [
            Shape::ShiftedArgument,
            Shape::WordLoadedThroughCallResult,
            Shape::DataAddressArgument,
            Shape::WordLoadedFromData,
        ] {
            let Fixture {
                mut module,
                mut ctx,
                unit,
                writers,
                release,
            } = fixture(shape);
            let kept = rewrite(
                &mut module,
                &mut ctx,
                unit,
                &layout(),
                &writers,
                Some(release),
            )
            .expect("rewrites");
            assert_eq!(kept, Vec::<String>::new(), "{shape:?}");
            assert_eq!(calls_of(&ctx.func, unit), Vec::new(), "{shape:?}");
        }
    }

    /// Durable invariant (Architect evt_2hzemp9n1h9w9 items 2 to 4,
    /// evt_727qvgvd3ra56). MEASURED: each unit below, the matching unit with
    /// one change, is left exactly as it was, for the reason its change gives;
    /// so are the unit that passes a returned step up, with one change to its
    /// copy of the record (Architect evt_25s9zy445vvzg), and the matching unit
    /// when the scalar store is not known. CLAIMED: each guard refuses by
    /// itself. THE GAP: `get_stack_pointer`, as an argument and as an address
    /// stored or loaded through, stands for every source without an operand.
    #[test]
    fn a_self_call_that_does_not_qualify_stays_a_call() {
        let unchanged = |shape: Shape, layout: &UnitFrameLayout, known: bool, reason: &str| {
            let Fixture {
                mut module,
                mut ctx,
                unit,
                mut writers,
                release,
            } = fixture(shape);
            if !known {
                writers.store_scalar = None;
            }
            let before = ctx.func.display().to_string();
            let kept = rewrite(&mut module, &mut ctx, unit, layout, &writers, Some(release))
                .expect("decides");
            assert_eq!(
                ctx.func.display().to_string(),
                before,
                "{shape:?} changed the unit"
            );
            let [kept] = kept.as_slice() else {
                panic!("{shape:?}: one self call: {kept:?}")
            };
            assert!(
                kept.starts_with(reason),
                "{shape:?} was kept for another reason: {kept}"
            );
        };
        let outcome = "an exit returns something other than the callee's outcome";
        let frame = "an exit writes another word of this unit's frame";
        for (shape, reason) in [
            (Shape::RecordWordLeftOut, frame),
            (Shape::RecordWordsSwapped, frame),
            (Shape::RecordMemberUntested, frame),
            (Shape::RecordDropped, outcome),
            (
                Shape::ControlStackTopBeforeReturn,
                "an exit does something other than pass the outcome through",
            ),
            (
                Shape::StackAddressStored,
                "a node scalar can hold a stack address",
            ),
            (
                Shape::StackAddressLeaf,
                "a node scalar can hold a stack address",
            ),
            (
                Shape::StackAddressArgument,
                "an argument can hold a stack address",
            ),
            (
                Shape::ShiftedStackAddressArgument,
                "an argument can hold a stack address",
            ),
            (
                Shape::StackPointerArgument,
                "an argument can hold a stack address",
            ),
            (
                Shape::ThreadLocalAddressArgument,
                "an argument can hold a stack address",
            ),
            (
                Shape::VmContextArgument,
                "an argument can hold a stack address",
            ),
            (Shape::WordStoredIntoData, "a store can write a data object"),
            (
                Shape::StackAddressStoredThroughLoadedAddress,
                "a store can write a stack slot the walk cannot name",
            ),
            (
                Shape::StackAddressLoadedThroughLoadedAddress,
                "an argument can hold a stack address",
            ),
            (
                Shape::StackAddressStoredThroughStackPointer,
                "a store can write a stack slot the walk cannot name",
            ),
            (
                Shape::StackAddressPassedThroughStackPointer,
                "a store can write a stack slot the walk cannot name",
            ),
            (
                Shape::WordLoadedThroughStackPointer,
                "an argument can hold a stack address",
            ),
            (
                Shape::OtherHostDispatchContext,
                "the call passes a different host-dispatch context",
            ),
            (Shape::OtherServices, "the call passes different services"),
            (
                Shape::ResultUsed,
                "an exit does something other than pass the outcome through",
            ),
            (Shape::TrapDropped, outcome),
        ] {
            unchanged(shape, &layout_of(shape), true, reason);
        }
        unchanged(
            Shape::TailCall,
            &layout(),
            false,
            "the scalar store helper is not known",
        );
    }
}
