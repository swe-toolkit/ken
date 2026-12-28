//! RT-NATIVE-UNIT-FRAME-SIZE R2: scratch stack slots whose uses never overlap
//! share one slot (Architect evt_6d2vh7xze0kbp).
//!
//! Lowering creates a slot for every use, because several passes read one use
//! by the identity of its slot. Cranelift gives each named slot its own place
//! in the frame, so a unit's frame grew with the number of its calls. Emission
//! records here which slot serves which use, and when that use ends. The merge
//! runs last, just before a Function is defined.
//!
//! **What merges.** The payload and header of a unit call, the words a decode
//! helper writes, the view of an exact integer, and one-word results. A slot
//! merges only when every use of its address is a direct load or store, a call
//! argument, or, for a payload, the store into its own header. Any other use
//! keeps the slot as it is.
//!
//! **A view points into itself.** The decoder of a small integer writes its one
//! limb into the view and leaves the limb's address there. So a read through the
//! limb pointer of a view, or a call that gets it, counts as a read of the view.
//! Any use of that pointer the check cannot follow keeps the view as it is.
//!
//! **The check.** A wrong end would silently overwrite a live argument, so the
//! record is not trusted. Each use claims the shared slot at one point, the
//! nearest common dominator of its accesses. Following the control flow, every
//! access must find the slot still claimed by its own use, and every read must
//! find it written since the claim. A write does not claim: a call's payload is
//! filled over several stores with other calls between them, and a second store
//! would otherwise hide that such a call had overwritten the first one's word.
//!
//! **Unpinned residual.** The check tells whether a use has written its slot,
//! not which words. It also assumes that a callee does not keep the address of
//! its incoming frame or out slot after it returns, except in the view it was
//! given. `with_frame_slot_observations` reports any generated Function that
//! could.

use super::self_tail_call::ScalarWriters;
use super::{backend_module, CraneliftBackendError, LoweringCause};
use crate::activation_services::{UNIT_CALL_FRAME_BYTES, UNIT_CALL_FRAME_SLOTS};
use crate::cranelift_backend::surface::define_native_function;
use crate::native_int_clif::{VIEW_BYTES, VIEW_LIMBS};
use cranelift_codegen::dominator_tree::DominatorTree;
use cranelift_codegen::flowgraph::ControlFlowGraph;
use cranelift_codegen::ir::{
    Block, Function, Inst, InstructionData, Opcode, StackSlot, StackSlotData, StackSlotKind,
    UserFuncName, Value, ValueDef,
};
use cranelift_codegen::Context;
use cranelift_frontend::FunctionBuilder;
use cranelift_module::{FuncId, Module};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

/// What a scratch slot holds.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum ScratchKind {
    /// The slots of a callee's frame.
    Payload,
    /// The frame envelope that names a payload.
    Header,
    /// The capture words a decode helper writes.
    Decode,
    /// The sign, length and limbs of an exact integer.
    View,
    /// The one word a helper writes.
    Word,
}

/// The slots that become one: uses of one kind, none open at the same time.
type Group = (ScratchKind, usize);

#[derive(Clone, Copy, Debug)]
struct ScratchUse {
    group: Group,
    /// For a header, the payload it names.
    payload: Option<StackSlot>,
}

/// The scratch slots of the one Function under construction. It travels with
/// the Function until the merge.
#[derive(Default)]
pub(super) struct ScratchSlots {
    /// The Function the slots belong to. A slot number means nothing elsewhere.
    function: Option<UserFuncName>,
    uses: BTreeMap<StackSlot, ScratchUse>,
    open: BTreeSet<Group>,
}

impl ScratchSlots {
    /// The slots of a callee's frame, in use until `end`.
    pub(super) fn begin_payload(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        bytes: u32,
    ) -> StackSlot {
        self.begin(builder, ScratchKind::Payload, bytes)
    }

    /// The envelope that names `payload`. Its use ends with the payload's.
    pub(super) fn payload_header(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        payload: StackSlot,
    ) -> StackSlot {
        let bytes = u32::try_from(UNIT_CALL_FRAME_BYTES).expect("a call frame's size fits u32");
        let slot = create(builder, bytes);
        if let Some(index) = self.uses.get(&payload).map(|payload| payload.group.1) {
            self.record(builder, slot, (ScratchKind::Header, index), Some(payload));
        }
        slot
    }

    /// The words a decode helper writes, in use until `end`.
    pub(super) fn begin_decode(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        bytes: u32,
    ) -> StackSlot {
        self.begin(builder, ScratchKind::Decode, bytes)
    }

    /// The view an exact-integer decoder writes, in use until `end`. The limbs
    /// may lie in the view itself, so the use ends after their last read.
    pub(super) fn begin_view(&mut self, builder: &mut FunctionBuilder<'_>) -> StackSlot {
        self.begin(builder, ScratchKind::View, VIEW_BYTES)
    }

    /// The word a helper writes. It is read before the next one is asked for,
    /// so these uses need no recorded end.
    pub(super) fn word(&mut self, builder: &mut FunctionBuilder<'_>) -> StackSlot {
        let slot = create(builder, 8);
        self.record(builder, slot, (ScratchKind::Word, 0), None);
        slot
    }

    /// Nothing emitted from here on reads or writes `slot`.
    pub(super) fn end(&mut self, slot: StackSlot) {
        if let Some(ended) = self.uses.get(&slot) {
            self.open.remove(&ended.group);
        }
    }

    fn begin(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        kind: ScratchKind,
        bytes: u32,
    ) -> StackSlot {
        let slot = create(builder, bytes);
        let group = (0..)
            .map(|index| (kind, index))
            .find(|group| !self.open.contains(group))
            .expect("finitely many uses are open");
        self.open.insert(group);
        self.record(builder, slot, group, None);
        slot
    }

    fn record(
        &mut self,
        builder: &FunctionBuilder<'_>,
        slot: StackSlot,
        group: Group,
        payload: Option<StackSlot>,
    ) {
        self.function
            .get_or_insert_with(|| builder.func.name.clone());
        self.uses.insert(slot, ScratchUse { group, payload });
    }

    /// Give the uses of each group one slot, as large as its largest.
    pub(super) fn merge(&self, func: &mut Function) -> Result<(), CraneliftBackendError> {
        let Some(function) = &self.function else {
            return Ok(());
        };
        if *function != func.name {
            return Err(refused(
                func,
                "its scratch slots belong to another Function",
            ));
        }
        let accesses = Accesses::of(func, &self.uses);
        let mut groups = BTreeMap::<Group, Vec<StackSlot>>::new();
        for (slot, scratch) in &self.uses {
            if !accesses.kept.contains(slot) {
                groups.entry(scratch.group).or_default().push(*slot);
            }
        }
        groups.retain(|_, slots| slots.len() > 1);
        if groups.is_empty() {
            return Ok(());
        }
        check(func, &accesses.events, &groups)?;
        let mut shared = BTreeMap::new();
        for slots in groups.values() {
            let first = slots[0];
            let used = |slot: &&StackSlot| accesses.used.contains(*slot);
            let size = |slot: &StackSlot| func.sized_stack_slots[*slot].size;
            let align = |slot: &StackSlot| func.sized_stack_slots[*slot].align_shift;
            let size = slots.iter().filter(used).map(size).max().unwrap_or(0);
            let align = slots.iter().map(align).max().unwrap_or(0);
            for slot in slots {
                func.sized_stack_slots[*slot].size = 0;
                shared.insert(*slot, first);
            }
            func.sized_stack_slots[first].size = size;
            func.sized_stack_slots[first].align_shift = align;
        }
        for inst in instructions(func) {
            if let InstructionData::StackLoad { stack_slot, .. }
            | InstructionData::StackStore { stack_slot, .. } = &mut func.dfg.insts[inst]
            {
                if let Some(first) = shared.get(stack_slot) {
                    *stack_slot = *first;
                }
            }
        }
        Ok(())
    }
}

fn create(builder: &mut FunctionBuilder<'_>, bytes: u32) -> StackSlot {
    builder.create_sized_stack_slot(StackSlotData::new(StackSlotKind::ExplicitSlot, bytes, 3))
}

/// Define a finished Function, after merging its scratch slots.
pub(super) fn define_with_merged_slots<M: Module>(
    module: &mut M,
    id: FuncId,
    ctx: &mut Context,
    scratch: &ScratchSlots,
    writers: &ScalarWriters,
) -> Result<(), CraneliftBackendError> {
    #[cfg(feature = "px8-ds-test-support")]
    let before = observing().then(|| slot_bytes(&ctx.func));
    scratch.merge(&mut ctx.func)?;
    #[cfg(feature = "px8-ds-test-support")]
    if let Some(before) = before {
        record_frame_slots(id, &ctx.func, before, writers)?;
    }
    #[cfg(not(feature = "px8-ds-test-support"))]
    let _ = writers;
    define_native_function(module, id, ctx)
}

fn instructions(func: &Function) -> Vec<Inst> {
    func.layout
        .blocks()
        .flat_map(|block| func.layout.block_insts(block))
        .collect()
}

fn refused(func: &Function, reason: &str) -> CraneliftBackendError {
    backend_module(
        LoweringCause::PlannerInvariant,
        format!("the scratch slots of {} cannot merge: {reason}", func.name),
    )
}

/// The slot whose address `value` is, as `stack_addr` gives it.
fn slot_address(func: &Function, value: Value) -> Option<StackSlot> {
    let ValueDef::Result(inst, 0) = func.dfg.value_def(func.dfg.resolve_aliases(value)) else {
        return None;
    };
    match func.dfg.insts[inst] {
        InstructionData::StackLoad {
            opcode: Opcode::StackAddr,
            stack_slot,
            ..
        } => Some(stack_slot),
        _ => None,
    }
}

/// The slot for which `is_view` holds and whose limbs `value` points at: the
/// pointer loaded from it, or an address some limbs further on.
fn view_of_limbs(
    func: &Function,
    value: Value,
    is_view: &impl Fn(StackSlot) -> bool,
) -> Option<StackSlot> {
    let mut value = value;
    loop {
        let ValueDef::Result(inst, 0) = func.dfg.value_def(func.dfg.resolve_aliases(value)) else {
            return None;
        };
        let (slot, offset) = match &func.dfg.insts[inst] {
            InstructionData::Binary {
                opcode: Opcode::Iadd,
                args: [pointer, _],
            } => {
                value = *pointer;
                continue;
            }
            InstructionData::StackLoad {
                opcode: Opcode::StackLoad,
                stack_slot,
                offset,
            } => (*stack_slot, *offset),
            InstructionData::Load { arg, offset, .. } => (slot_address(func, *arg)?, *offset),
            _ => return None,
        };
        return (is_view(slot) && i32::from(offset) == VIEW_LIMBS).then_some(slot);
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Access {
    Read,
    Write,
}

/// Every access to a recorded slot.
#[derive(Default)]
struct Accesses {
    /// By block, in instruction order.
    events: BTreeMap<Block, Vec<(StackSlot, Access)>>,
    used: BTreeSet<StackSlot>,
    /// The recorded slots an address of which has a use the check cannot
    /// follow.
    kept: BTreeSet<StackSlot>,
}

impl Accesses {
    fn of(func: &Function, uses: &BTreeMap<StackSlot, ScratchUse>) -> Self {
        let mut accesses = Self::default();
        let kind = |slot: StackSlot| uses.get(&slot).map(|scratch| scratch.group.0);
        let headers = uses
            .iter()
            .filter_map(|(header, scratch)| Some((*header, scratch.payload?)))
            .collect::<BTreeMap<_, _>>();
        let is_view = |slot: StackSlot| kind(slot) == Some(ScratchKind::View);
        let view = |value: Value| view_of_limbs(func, value, &is_view);
        // A payload no header names can only be read and written directly.
        for block in func.layout.blocks() {
            let mut events = Vec::new();
            for inst in func.layout.block_insts(block) {
                match &func.dfg.insts[inst] {
                    InstructionData::StackLoad {
                        opcode: Opcode::StackAddr,
                        ..
                    } => {}
                    InstructionData::StackLoad { stack_slot, .. } => {
                        events.push((*stack_slot, Access::Read));
                    }
                    InstructionData::StackStore {
                        arg,
                        stack_slot,
                        offset,
                        ..
                    } => {
                        accesses.kept.extend(view(*arg));
                        if let Some(stored) = slot_address(func, *arg) {
                            let own_header = headers.get(stack_slot) == Some(&stored)
                                && i32::from(*offset) == UNIT_CALL_FRAME_SLOTS;
                            if !own_header {
                                accesses.kept.insert(stored);
                            }
                        }
                        events.push((*stack_slot, Access::Write));
                    }
                    InstructionData::Load { arg, .. } => {
                        let read = slot_address(func, *arg).or_else(|| view(*arg));
                        events.extend(read.map(|slot| (slot, Access::Read)));
                    }
                    InstructionData::Store {
                        args: [stored, address],
                        ..
                    } => {
                        accesses.kept.extend(slot_address(func, *stored));
                        accesses.kept.extend(view(*stored));
                        accesses.kept.extend(view(*address));
                        events
                            .extend(slot_address(func, *address).map(|slot| (slot, Access::Write)));
                    }
                    InstructionData::Call { .. } => {
                        for argument in func.dfg.inst_args(inst) {
                            let Some(slot) = slot_address(func, *argument) else {
                                events.extend(view(*argument).map(|slot| (slot, Access::Read)));
                                continue;
                            };
                            match kind(slot) {
                                // The callee reads the envelope and the payload
                                // it names, and writes that payload.
                                Some(ScratchKind::Header) => {
                                    events.push((slot, Access::Read));
                                    events.push((headers[&slot], Access::Read));
                                }
                                Some(
                                    ScratchKind::Decode | ScratchKind::View | ScratchKind::Word,
                                ) => {
                                    events.push((slot, Access::Write));
                                }
                                Some(ScratchKind::Payload) => {
                                    accesses.kept.insert(slot);
                                }
                                None => {}
                            }
                        }
                    }
                    // Its first operand may be a limb pointer: `view_of_limbs`
                    // follows the sum.
                    InstructionData::Binary {
                        opcode: Opcode::Iadd,
                        args: [pointer, offset],
                    } => {
                        accesses.kept.extend(slot_address(func, *pointer));
                        accesses.kept.extend(slot_address(func, *offset));
                        accesses.kept.extend(view(*offset));
                    }
                    _ => accesses.kept.extend(
                        func.dfg
                            .inst_values(inst)
                            .filter_map(|value| slot_address(func, value).or_else(|| view(value))),
                    ),
                }
            }
            events.retain(|(slot, _)| uses.contains_key(slot));
            accesses.used.extend(events.iter().map(|(slot, _)| *slot));
            if !events.is_empty() {
                accesses.events.insert(block, events);
            }
        }
        // Whatever holds an envelope can reach the payload it names.
        for (header, payload) in &headers {
            if accesses.kept.contains(header) {
                accesses.kept.insert(*payload);
            }
        }
        accesses
    }
}

/// Which use a shared slot holds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Holds {
    /// No path reaches here yet.
    Unreached,
    /// Nothing, or different uses on different paths.
    Nothing,
    Use {
        slot: StackSlot,
        written: bool,
    },
}

impl Holds {
    fn meet(self, other: Self) -> Self {
        match (self, other) {
            (Self::Unreached, known) | (known, Self::Unreached) => known,
            (
                Self::Use { slot, written },
                Self::Use {
                    slot: other,
                    written: also,
                },
            ) if slot == other => Self::Use {
                slot,
                written: written && also,
            },
            _ => Self::Nothing,
        }
    }
}

/// Where the uses of the merged slots claim them, within one block.
#[derive(Default)]
struct Claims {
    /// Before the slot's first access in the block.
    before_access: BTreeSet<StackSlot>,
    /// At the end of the block, which has no access of the slot.
    at_end: Vec<StackSlot>,
}

/// Require that every access finds its own use's contents in the shared slot.
fn check(
    func: &Function,
    events: &BTreeMap<Block, Vec<(StackSlot, Access)>>,
    groups: &BTreeMap<Group, Vec<StackSlot>>,
) -> Result<(), CraneliftBackendError> {
    let cfg = ControlFlowGraph::with_function(func);
    let dominators = DominatorTree::with_function(func, &cfg);
    let order = dominators
        .cfg_postorder()
        .iter()
        .rev()
        .copied()
        .collect::<Vec<_>>();
    let position = order
        .iter()
        .enumerate()
        .map(|(index, block)| (*block, index))
        .collect::<BTreeMap<_, _>>();
    let group_of = groups
        .values()
        .enumerate()
        .flat_map(|(group, slots)| slots.iter().map(move |slot| (*slot, group)))
        .collect::<BTreeMap<_, _>>();

    let mut claimed_in = BTreeMap::<StackSlot, Block>::new();
    for block in &order {
        for (slot, _) in events.get(block).into_iter().flatten() {
            if group_of.contains_key(slot) {
                claimed_in
                    .entry(*slot)
                    .and_modify(|claim| {
                        *claim = common_dominator(func, &dominators, *claim, *block);
                    })
                    .or_insert(*block);
            }
        }
    }
    let mut claims = BTreeMap::<Block, Claims>::new();
    for (slot, block) in claimed_in {
        let claim = claims.entry(block).or_default();
        let accessed = events
            .get(&block)
            .is_some_and(|events| events.iter().any(|(other, _)| *other == slot));
        if accessed {
            claim.before_access.insert(slot);
        } else {
            claim.at_end.push(slot);
        }
    }

    let run = |block: Block, state: &mut [Holds]| -> Option<(StackSlot, Access)> {
        let claim = claims.get(&block);
        let mut before = claim
            .map(|claim| claim.before_access.clone())
            .unwrap_or_default();
        let mut wrong = None;
        for &(slot, access) in events.get(&block).into_iter().flatten() {
            let Some(&group) = group_of.get(&slot) else {
                continue;
            };
            let holds = &mut state[group];
            if before.remove(&slot) {
                *holds = Holds::Use {
                    slot,
                    written: false,
                };
            }
            match holds {
                Holds::Use {
                    slot: held,
                    written,
                } if *held == slot && (*written || access == Access::Write) => *written = true,
                _ => wrong = wrong.or(Some((slot, access))),
            }
        }
        for &slot in claim.into_iter().flat_map(|claim| &claim.at_end) {
            state[group_of[&slot]] = Holds::Use {
                slot,
                written: false,
            };
        }
        wrong
    };

    // The state after each block, to a fixed point.
    let width = groups.len();
    let mut after = vec![Holds::Unreached; width * order.len()];
    let mut state = vec![Holds::Nothing; width];
    let enter = |index: usize, after: &[Holds], state: &mut [Holds]| {
        // The entry block starts with nothing, and no branch returns to it.
        state.fill(if index == 0 {
            Holds::Nothing
        } else {
            Holds::Unreached
        });
        for predecessor in cfg.pred_iter(order[index]) {
            let Some(from) = position.get(&predecessor.block) else {
                continue;
            };
            for (holds, incoming) in state.iter_mut().zip(&after[from * width..]) {
                *holds = holds.meet(*incoming);
            }
        }
    };
    loop {
        let mut changed = false;
        for (index, block) in order.iter().enumerate() {
            enter(index, &after, &mut state);
            run(*block, &mut state);
            let known = &mut after[index * width..(index + 1) * width];
            if known != state {
                known.copy_from_slice(&state);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    for (index, block) in order.iter().enumerate() {
        enter(index, &after, &mut state);
        if let Some((slot, access)) = run(*block, &mut state) {
            let act = match access {
                Access::Read => "reads",
                Access::Write => "writes",
            };
            return Err(refused(
                func,
                &format!("{block} {act} {slot} after another use took its place"),
            ));
        }
    }
    Ok(())
}

/// The nearest block that every path to `left` and to `right` passes.
fn common_dominator(
    func: &Function,
    dominators: &DominatorTree,
    mut left: Block,
    mut right: Block,
) -> Block {
    let up = |block: Block| {
        dominators
            .idom(block)
            .and_then(|inst| func.layout.inst_block(inst))
            .expect("the entry block dominates every reachable block")
    };
    loop {
        match dominators.rpo_cmp_block(left, right) {
            Ordering::Equal => return left,
            Ordering::Less => right = up(right),
            Ordering::Greater => left = up(left),
        }
    }
}

/// The named stack slots of one defined Function.
#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FrameSlotObservation {
    pub function: u32,
    /// Bytes of named slots as emitted, and as defined. A transfer helper's
    /// slots are merged before it gets here, so its two numbers are equal.
    pub emitted_bytes: u64,
    pub defined_bytes: u64,
    /// The Functions it calls directly.
    pub callees: BTreeSet<u32>,
    /// How it could keep the address of one of its own slots after its use.
    pub keeps_own_address: Option<String>,
    /// How it could keep the address of a frame or an out slot its caller owns.
    /// That caller merges its slots only if it is a generated Function, so this
    /// says nothing about a Function that none of them calls.
    pub keeps_callers_address: Option<String>,
}

#[cfg(feature = "px8-ds-test-support")]
thread_local! {
    static FRAME_SLOTS: std::cell::RefCell<Option<Vec<FrameSlotObservation>>> =
        const { std::cell::RefCell::new(None) };
}

/// Run `f` and return a row for each Function defined in it.
#[cfg(feature = "px8-ds-test-support")]
pub fn with_frame_slot_observations<T>(f: impl FnOnce() -> T) -> (T, Vec<FrameSlotObservation>) {
    let prior = FRAME_SLOTS.with(|cell| cell.borrow_mut().replace(Vec::new()));
    let out = f();
    let rows = FRAME_SLOTS
        .with(|cell| std::mem::replace(&mut *cell.borrow_mut(), prior))
        .unwrap_or_default();
    (out, rows)
}

#[cfg(feature = "px8-ds-test-support")]
fn observing() -> bool {
    FRAME_SLOTS.with(|cell| cell.borrow().is_some())
}

#[cfg(any(test, feature = "px8-ds-test-support"))]
fn slot_bytes(func: &Function) -> u64 {
    func.sized_stack_slots
        .values()
        .map(|slot| u64::from(slot.size))
        .sum()
}

#[cfg(feature = "px8-ds-test-support")]
fn record_frame_slots(
    id: FuncId,
    func: &Function,
    emitted_bytes: u64,
    writers: &ScalarWriters,
) -> Result<(), CraneliftBackendError> {
    let row = FrameSlotObservation {
        function: id.as_u32(),
        emitted_bytes,
        defined_bytes: slot_bytes(func),
        callees: instructions(func)
            .into_iter()
            .filter_map(|inst| super::self_tail_call::direct_callee(func, inst))
            .map(|callee| callee.as_u32())
            .collect(),
        keeps_own_address: super::self_tail_call::keeps_an_own_address(func, writers)?,
        keeps_callers_address: super::self_tail_call::keeps_a_callers_address(func, id, writers)?,
    };
    FRAME_SLOTS.with(|cell| {
        if let Some(rows) = cell.borrow_mut().as_mut() {
            rows.push(row);
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cranelift_backend::artifact::new_jit_module_for_lowering_tests;
    use crate::native_int_clif::VIEW_SMALL;
    use cranelift_codegen::ir::condcodes::IntCC;
    use cranelift_codegen::ir::{types, AbiParam, FuncRef, InstBuilder, MemFlags};
    use cranelift_frontend::FunctionBuilderContext;
    use cranelift_module::Linkage;

    const PAYLOAD_BYTES: u32 = 24;
    const RESULT: i32 = 16;

    /// A Function under construction, emitted as lowering emits one.
    struct Emitter<'a, 'b> {
        builder: &'a mut FunctionBuilder<'b>,
        scratch: ScratchSlots,
        /// `unit(envelope, services)`: reads two words `a` and `b` of the
        /// payload and writes `10 * a + b` as its result.
        unit: FuncRef,
        /// `double(out, word)`: writes `2 * word`.
        double: FuncRef,
        /// `view(out, word)`: writes the view of the small integer `word`, whose
        /// limb lies in the view itself.
        view: FuncRef,
        /// `limb(pointer, unused)`: reads the limb there.
        limb: FuncRef,
    }

    impl Emitter<'_, '_> {
        fn constant(&mut self, word: i64) -> Value {
            self.builder.ins().iconst(types::I64, word)
        }

        fn address(&mut self, slot: StackSlot) -> Value {
            self.builder.ins().stack_addr(types::I64, slot, 0)
        }

        fn store(&mut self, word: Value, payload: StackSlot, offset: i32) {
            self.builder.ins().stack_store(word, payload, offset);
        }

        fn payload(&mut self) -> StackSlot {
            self.scratch.begin_payload(self.builder, PAYLOAD_BYTES)
        }

        /// Call `unit` on a filled payload and read its result.
        fn enter(&mut self, payload: StackSlot) -> Value {
            let slots = self.address(payload);
            let header = self.scratch.payload_header(self.builder, payload);
            self.store(slots, header, UNIT_CALL_FRAME_SLOTS);
            let envelope = self.address(header);
            let services = self.constant(0);
            self.builder.ins().call(self.unit, &[envelope, services]);
            self.builder.ins().stack_load(types::I64, payload, RESULT)
        }

        /// One whole unit call.
        fn call(&mut self, a: Value, b: Value) -> Value {
            let payload = self.payload();
            self.store(a, payload, 0);
            self.store(b, payload, 8);
            let result = self.enter(payload);
            self.scratch.end(payload);
            result
        }

        fn double(&mut self, word: Value) -> Value {
            let slot = self.scratch.word(self.builder);
            let out = self.address(slot);
            self.builder.ins().call(self.double, &[out, word]);
            self.builder.ins().stack_load(types::I64, slot, 0)
        }

        fn sum(&mut self, left: Value, right: Value) -> Value {
            self.builder.ins().iadd(left, right)
        }

        /// A view of `word`, and the pointer to its limb.
        fn view(&mut self, word: Value) -> (StackSlot, Value) {
            let slot = self.scratch.begin_view(self.builder);
            let out = self.address(slot);
            self.builder.ins().call(self.view, &[out, word]);
            let limbs = self.builder.ins().stack_load(types::I64, slot, VIEW_LIMBS);
            (slot, limbs)
        }

        fn load(&mut self, address: Value) -> Value {
            let flags = MemFlags::trusted();
            self.builder.ins().load(types::I64, flags, address, 0)
        }

        /// The limb at `limbs`, read in one of the ways in which lowering does.
        fn limb(&mut self, limbs: Value, read: ReadLimb) -> Value {
            let zero = self.constant(0);
            match read {
                ReadLimb::ByACall => {
                    let call = self.builder.ins().call(self.limb, &[limbs, zero]);
                    self.builder.inst_results(call)[0]
                }
                ReadLimb::AtAnOffset => {
                    let address = self.sum(limbs, zero);
                    self.load(address)
                }
                // Three times the same limb.
                ReadLimb::InALoop => sum_of_rounds(self, |emitter, round| {
                    let offset = emitter.builder.ins().imul_imm(round, 0);
                    let address = emitter.sum(limbs, offset);
                    emitter.load(address)
                }),
            }
        }
    }

    #[derive(Clone, Copy, Debug)]
    enum ReadLimb {
        ByACall,
        AtAnOffset,
        InALoop,
    }

    /// Each way, and how often it counts the limb.
    const READS: [(ReadLimb, i64); 3] = [
        (ReadLimb::ByACall, 1),
        (ReadLimb::AtAnOffset, 1),
        (ReadLimb::InALoop, 3),
    ];

    struct Defined {
        /// What the Function returns for 5.
        returned: i64,
        /// Bytes of its named slots, as emitted and as defined.
        emitted: u64,
        defined: u64,
    }

    /// Define a Function of one word that returns the word `emit` returns.
    fn define(emit: impl FnOnce(&mut Emitter<'_, '_>, Value) -> Value) -> Result<Defined, String> {
        let mut module = new_jit_module_for_lowering_tests().expect("JIT module constructs");
        let mut context = FunctionBuilderContext::new();
        let mut declare = |name: &str, parameters: usize| {
            let mut signature = module.make_signature();
            let word = AbiParam::new(types::I64);
            signature.params.extend(vec![word; parameters]);
            signature.returns.push(word);
            let id = module
                .declare_function(name, Linkage::Local, &signature)
                .expect("declares");
            let name = UserFuncName::user(0, id.as_u32());
            let func = Function::with_name_signature(name, signature);
            (id, Context::for_function(func))
        };
        let (unit, mut unit_ctx) = declare("unit", 2);
        let (double, mut double_ctx) = declare("double", 2);
        let (view, mut view_ctx) = declare("view", 2);
        let (limb, mut limb_ctx) = declare("limb", 2);
        let (id, mut ctx) = declare("under_test", 1);
        let flags = MemFlags::trusted();

        let mut builder = FunctionBuilder::new(&mut unit_ctx.func, &mut context);
        let entry = builder.create_block();
        builder.append_block_params_for_function_params(entry);
        builder.switch_to_block(entry);
        let envelope = builder.block_params(entry)[0];
        let slots = builder
            .ins()
            .load(types::I64, flags, envelope, UNIT_CALL_FRAME_SLOTS);
        let a = builder.ins().load(types::I64, flags, slots, 0);
        let b = builder.ins().load(types::I64, flags, slots, 8);
        let tens = builder.ins().imul_imm(a, 10);
        let result = builder.ins().iadd(tens, b);
        builder.ins().store(flags, result, slots, RESULT);
        // A callee owns its frame while it runs, so its inputs are gone after.
        builder.ins().store(flags, envelope, slots, 0);
        builder.ins().store(flags, envelope, slots, 8);
        let ok = builder.ins().iconst(types::I64, 0);
        builder.ins().return_(&[ok]);
        builder.seal_all_blocks();
        builder.finalize();

        let mut builder = FunctionBuilder::new(&mut double_ctx.func, &mut context);
        let entry = builder.create_block();
        builder.append_block_params_for_function_params(entry);
        builder.switch_to_block(entry);
        let &[out, word] = builder.block_params(entry) else {
            unreachable!()
        };
        let twice = builder.ins().iadd(word, word);
        builder.ins().store(flags, twice, out, 0);
        let ok = builder.ins().iconst(types::I64, 0);
        builder.ins().return_(&[ok]);
        builder.seal_all_blocks();
        builder.finalize();
        let mut builder = FunctionBuilder::new(&mut view_ctx.func, &mut context);
        let entry = builder.create_block();
        builder.append_block_params_for_function_params(entry);
        builder.switch_to_block(entry);
        let &[out, word] = builder.block_params(entry) else {
            unreachable!()
        };
        let small = builder.ins().iadd_imm(out, i64::from(VIEW_SMALL));
        builder.ins().store(flags, word, small, 0);
        builder.ins().store(flags, small, out, VIEW_LIMBS);
        let ok = builder.ins().iconst(types::I64, 0);
        builder.ins().return_(&[ok]);
        builder.seal_all_blocks();
        builder.finalize();
        module.define_function(view, &mut view_ctx).expect("view");

        let mut builder = FunctionBuilder::new(&mut limb_ctx.func, &mut context);
        let entry = builder.create_block();
        builder.append_block_params_for_function_params(entry);
        builder.switch_to_block(entry);
        let pointer = builder.block_params(entry)[0];
        let word = builder.ins().load(types::I64, flags, pointer, 0);
        builder.ins().return_(&[word]);
        builder.seal_all_blocks();
        builder.finalize();
        module.define_function(limb, &mut limb_ctx).expect("limb");
        module.define_function(unit, &mut unit_ctx).expect("unit");
        module
            .define_function(double, &mut double_ctx)
            .expect("double");

        let [unit, double, view, limb] = [unit, double, view, limb]
            .map(|callee| module.declare_func_in_func(callee, &mut ctx.func));
        let mut builder = FunctionBuilder::new(&mut ctx.func, &mut context);
        let entry = builder.create_block();
        builder.append_block_params_for_function_params(entry);
        builder.switch_to_block(entry);
        let input = builder.block_params(entry)[0];
        let mut emitter = Emitter {
            builder: &mut builder,
            scratch: ScratchSlots::default(),
            unit,
            double,
            view,
            limb,
        };
        let returned = emit(&mut emitter, input);
        let scratch = emitter.scratch;
        builder.ins().return_(&[returned]);
        builder.seal_all_blocks();
        builder.finalize();
        super::super::verify_cranelift_function(&ctx.func, module.isa()).expect("verifies");
        let emitted = slot_bytes(&ctx.func);
        define_with_merged_slots(
            &mut module,
            id,
            &mut ctx,
            &scratch,
            &ScalarWriters::default(),
        )
        .map_err(|error| format!("{error:?}"))?;
        let defined = slot_bytes(&ctx.func);
        module.finalize_definitions().expect("finalizes");
        let code = module.get_finalized_function(id);
        // SAFETY: `code` takes and returns one word, and its module is alive.
        let returned = unsafe {
            let run: extern "C" fn(i64) -> i64 = std::mem::transmute(code);
            run(5)
        };
        Ok(Defined {
            returned,
            emitted,
            defined,
        })
    }

    const CALL_BYTES: u64 = PAYLOAD_BYTES as u64 + UNIT_CALL_FRAME_BYTES as u64;

    /// Durable invariant: uses that follow each other share one slot, and each
    /// still reads its own words.
    #[test]
    fn uses_in_sequence_share_a_slot() {
        let calls = define(|emitter, x| {
            let two = emitter.constant(2);
            let first = emitter.call(x, two);
            let second = emitter.call(two, first);
            emitter.call(second, x)
        })
        .expect("defines");
        // 52, then 72, then 725.
        assert_eq!(calls.returned, 725);
        assert_eq!(calls.emitted, 3 * CALL_BYTES);
        assert_eq!(calls.defined, CALL_BYTES);

        let words = define(|emitter, x| {
            let twice = emitter.double(x);
            let more = emitter.double(twice);
            emitter.sum(twice, more)
        })
        .expect("defines");
        assert_eq!((words.returned, words.emitted, words.defined), (30, 16, 8));
    }

    /// Durable invariant: a call made while another call's payload is being
    /// filled gets a slot of its own.
    #[test]
    fn a_nested_use_has_its_own_slot() {
        let nested = define(|emitter, x| {
            let outer = emitter.payload();
            emitter.store(x, outer, 0);
            let two = emitter.constant(2);
            let inner = emitter.call(two, two);
            emitter.store(inner, outer, 8);
            let result = emitter.enter(outer);
            emitter.scratch.end(outer);
            emitter.call(result, x)
        })
        .expect("defines");
        // 10 * 5 + 22, then 10 * 72 + 5.
        assert_eq!(nested.returned, 725);
        assert_eq!(nested.emitted, 3 * CALL_BYTES);
        assert_eq!(nested.defined, 2 * CALL_BYTES);
    }

    /// `body(round)` for the rounds 0 to 2, summed.
    fn sum_of_rounds(
        emitter: &mut Emitter<'_, '_>,
        body: impl FnOnce(&mut Emitter<'_, '_>, Value) -> Value,
    ) -> Value {
        let turn = emitter.builder.create_block();
        let done = emitter.builder.create_block();
        emitter.builder.append_block_param(turn, types::I64);
        emitter.builder.append_block_param(turn, types::I64);
        let zero = emitter.constant(0);
        emitter.builder.ins().jump(turn, &[zero, zero]);
        emitter.builder.switch_to_block(turn);
        let &[round, sum] = emitter.builder.block_params(turn) else {
            unreachable!()
        };
        let word = body(emitter, round);
        let sum = emitter.sum(sum, word);
        let next = emitter.builder.ins().iadd_imm(round, 1);
        let more = emitter
            .builder
            .ins()
            .icmp_imm(IntCC::SignedLessThan, next, 3);
        emitter
            .builder
            .ins()
            .brif(more, turn, &[next, sum], done, &[]);
        emitter.builder.switch_to_block(done);
        sum
    }

    /// Durable invariant: uses inside a loop share the slot with uses after
    /// them and around the loop.
    #[test]
    fn uses_inside_a_loop_share_a_slot() {
        let looped = define(|emitter, x| {
            let before = emitter.call(x, x);
            let sum = sum_of_rounds(emitter, |emitter, round| {
                let first = emitter.call(round, x);
                emitter.call(first, round)
            });
            emitter.call(before, sum)
        })
        .expect("defines");
        // Rounds 50, 151, 252 make 453; before is 55.
        assert_eq!(looped.returned, 550 + 453);
        assert_eq!(looped.emitted, 4 * CALL_BYTES);
        assert_eq!(looped.defined, CALL_BYTES);
    }

    fn refusal(emit: impl FnOnce(&mut Emitter<'_, '_>, Value) -> Value) -> String {
        match define(emit) {
            Ok(defined) => panic!(
                "a use that lost its slot was defined, and returned {}",
                defined.returned
            ),
            Err(error) => error,
        }
    }

    /// Durable invariant: an end recorded too early is refused, not merged.
    #[test]
    fn a_use_that_ends_too_early_is_refused() {
        // Between the last store and the call.
        let error = refusal(|emitter, x| {
            let outer = emitter.payload();
            emitter.store(x, outer, 0);
            emitter.store(x, outer, 8);
            emitter.scratch.end(outer);
            let inner = emitter.call(x, x);
            let result = emitter.enter(outer);
            emitter.sum(result, inner)
        });
        assert!(
            error.contains("after another use took its place"),
            "{error}"
        );
        assert!(error.contains("PlannerInvariant"), "{error}");

        // Between two stores: the second one does not bring the first back.
        let error = refusal(|emitter, x| {
            let outer = emitter.payload();
            emitter.store(x, outer, 0);
            emitter.scratch.end(outer);
            let inner = emitter.call(x, x);
            emitter.store(inner, outer, 8);
            emitter.enter(outer)
        });
        assert!(error.contains("writes"), "{error}");

        // After the call, before its result is read.
        let error = refusal(|emitter, x| {
            let outer = emitter.payload();
            emitter.store(x, outer, 0);
            emitter.store(x, outer, 8);
            emitter.enter(outer);
            emitter.scratch.end(outer);
            let inner = emitter.call(x, x);
            let late = emitter.builder.ins().stack_load(types::I64, outer, RESULT);
            emitter.sum(late, inner)
        });
        assert!(error.contains("reads"), "{error}");
    }

    /// Durable invariant: a word kept from one turn of a loop to the next is
    /// refused when another use of the slot runs in between.
    #[test]
    fn a_word_kept_across_a_loop_is_refused() {
        let error = refusal(|emitter, x| {
            sum_of_rounds(emitter, |emitter, round| {
                let kept = emitter.payload();
                let old = emitter.builder.ins().stack_load(types::I64, kept, 0);
                emitter.store(round, kept, 0);
                emitter.scratch.end(kept);
                let other = emitter.call(x, x);
                emitter.sum(old, other)
            })
        });
        assert!(error.contains("reads"), "{error}");
    }

    /// Durable invariant: a slot whose address goes anywhere the check does not
    /// follow keeps its place, and the uses beside it still share theirs.
    #[test]
    fn a_slot_whose_address_has_another_use_is_kept() {
        let kept = define(|emitter, x| {
            let first = emitter.payload();
            emitter.store(x, first, 0);
            emitter.store(x, first, 8);
            let address = emitter.address(first);
            // The address passes through arithmetic, and is read later.
            let second_word = emitter.builder.ins().iadd_imm(address, 8);
            emitter.scratch.end(first);
            let two = emitter.constant(2);
            let one_call = emitter.call(two, two);
            let another = emitter.call(two, one_call);
            let word = emitter
                .builder
                .ins()
                .load(types::I64, MemFlags::trusted(), second_word, 0);
            emitter.sum(word, another)
        })
        .expect("defines");
        // 22, then 42, plus the 5 that the kept slot still holds.
        assert_eq!(kept.returned, 47);
        assert_eq!(kept.emitted, u64::from(PAYLOAD_BYTES) + 2 * CALL_BYTES);
        assert_eq!(kept.defined, u64::from(PAYLOAD_BYTES) + CALL_BYTES);
    }

    /// Durable invariant: views that follow each other share one slot, though each
    /// limb is read through a pointer that the view itself holds.
    #[test]
    fn views_in_sequence_share_a_slot() {
        for (read, times) in READS {
            let views = define(|emitter, x| {
                let mut sum = emitter.constant(0);
                for factor in [1, 10, 100] {
                    let word = emitter.builder.ins().imul_imm(x, factor);
                    let (slot, limbs) = emitter.view(word);
                    let limb = emitter.limb(limbs, read);
                    emitter.scratch.end(slot);
                    sum = emitter.sum(sum, limb);
                }
                sum
            })
            .expect("defines");
            assert_eq!(views.returned, 555 * times, "{read:?}");
            assert_eq!(views.emitted, 3 * u64::from(VIEW_BYTES), "{read:?}");
            assert_eq!(views.defined, u64::from(VIEW_BYTES), "{read:?}");
        }
    }

    /// Durable invariant: a view whose limb is read after its end is refused.
    #[test]
    fn a_view_that_ends_before_its_limb_is_read_is_refused() {
        for (read, _) in READS {
            let error = refusal(|emitter, x| {
                let (first, limbs) = emitter.view(x);
                emitter.scratch.end(first);
                let twice = emitter.sum(x, x);
                let (second, others) = emitter.view(twice);
                let other = emitter.limb(others, read);
                emitter.scratch.end(second);
                let late = emitter.limb(limbs, read);
                emitter.sum(late, other)
            });
            assert!(error.contains("reads"), "{read:?}: {error}");
            assert!(
                error.contains("after another use took its place"),
                "{read:?}: {error}"
            );
        }
    }

    /// Durable invariant: a view whose limb pointer goes where the check does not
    /// follow keeps its place, and its limb.
    #[test]
    fn a_view_whose_limb_pointer_has_another_use_is_kept() {
        let kept = define(|emitter, x| {
            let (first, limbs) = emitter.view(x);
            emitter.scratch.end(first);
            let next = emitter.builder.create_block();
            emitter.builder.append_block_param(next, types::I64);
            emitter.builder.ins().jump(next, &[limbs]);
            emitter.builder.switch_to_block(next);
            let limbs = emitter.builder.block_params(next)[0];
            let mut sum = emitter.constant(0);
            for factor in [10, 100] {
                let word = emitter.builder.ins().imul_imm(x, factor);
                let (slot, others) = emitter.view(word);
                let limb = emitter.limb(others, ReadLimb::ByACall);
                emitter.scratch.end(slot);
                sum = emitter.sum(sum, limb);
            }
            let late = emitter.load(limbs);
            emitter.sum(late, sum)
        })
        .expect("defines");
        assert_eq!(kept.returned, 555);
        assert_eq!(kept.emitted, 3 * u64::from(VIEW_BYTES));
        assert_eq!(kept.defined, 2 * u64::from(VIEW_BYTES));
    }
}
