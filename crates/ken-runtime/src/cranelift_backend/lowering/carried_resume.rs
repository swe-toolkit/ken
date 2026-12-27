//! Complete the raw-word spill/restore for the logical returns of A and D.
//!
//! Liveness follows the ordinary call/return graph: an issue edge continues
//! at its own resume block, and a carried exit continues at its host suffix.
//! The actual CFG instead jumps back to the header and resumes by dispatch.
//! What the header reads is live at the issue edge too: the match runs again
//! in the same cells, and an outer match may have written them in between.

use super::{backend_module, CarriedResumeTransfer, CarriedResumeWiring, Lowering, LoweringCause};
use crate::cranelift_backend::surface::CraneliftBackendError;
use cranelift_codegen::cursor::{Cursor, FuncCursor};
use cranelift_codegen::ir::{
    types, Block, Function, Inst, InstBuilder, StackSlot, StackSlotData, StackSlotKind, Value,
    ValueDef,
};
use std::collections::{BTreeMap, BTreeSet};

fn invariant(message: &str) -> CraneliftBackendError {
    backend_module(LoweringCause::PlannerInvariant, message.to_string())
}

/// The blocks of one activation of each carried match. A push goes on at its own
/// resume block, and a return at the code after its match. An edge that enters a
/// header again starts another activation, so it is kept apart.
#[derive(Clone, Debug, Default)]
pub(super) struct ActivationGraph {
    pub successors: BTreeMap<Block, Vec<Block>>,
    /// Source block, header, and whether the source pushed a record first.
    pub reentries: Vec<(Block, Block, bool)>,
    /// For each header, the block that leaves its match for good.
    pub exits: BTreeMap<Block, Block>,
}

impl ActivationGraph {
    fn new(func: &Function, wiring: &CarriedResumeWiring) -> Self {
        let mut successors = func.layout.blocks().map(|block| {
            let edges = func.layout.last_inst(block).into_iter().flat_map(|terminator| {
                func.dfg.insts[terminator].branch_destination(&func.dfg.jump_tables)
                    .iter().map(|target| target.block(&func.dfg.value_lists))
            }).collect();
            (block, edges)
        }).collect::<BTreeMap<_, Vec<_>>>();
        let mut reentries = Vec::new();
        for site in &wiring.transfers {
            successors.insert(site.issue_next, vec![site.resume]);
            reentries.push((site.issue_next, site.header, true));
        }
        for &(from, header) in &wiring.tail_jumps {
            successors.insert(from, Vec::new());
            reentries.push((from, header, false));
        }
        for (&exit, &suffix) in &wiring.dispatched_exits {
            successors.insert(exit, vec![suffix]);
        }
        Self { successors, reentries, exits: wiring.exits.clone() }
    }

    /// Every block that can run between a jump to `header` and its return.
    pub(super) fn runs(&self, header: Block) -> BTreeSet<Block> {
        let mut runs = BTreeSet::new();
        let mut headers = BTreeSet::new();
        let mut entered = vec![header];
        while let Some(header) = entered.pop() {
            if !headers.insert(header) {
                continue;
            }
            // One set for each header: a block of an inner match belongs to both.
            let mut own = BTreeSet::new();
            let mut pending = vec![header];
            while let Some(block) = pending.pop() {
                if !own.insert(block) {
                    continue;
                }
                entered.extend(self.reentries.iter()
                    .filter(|(from, _, _)| *from == block).map(|(_, to, _)| *to));
                if self.exits.get(&header) != Some(&block) {
                    pending.extend(self.successors.get(&block).into_iter().flatten().copied());
                }
            }
            runs.extend(own);
        }
        runs
    }
}

impl Lowering<'_> {
    /// Also hands the activation graph to the checks that read the finished
    /// Function: a second turn of a loop is not a second use on one path.
    pub(super) fn finish_carried_resumptions(
        &mut self,
        func: &mut Function,
    ) -> Result<(), CraneliftBackendError> {
        let wiring = std::mem::take(&mut self.function_local.carried_resume_wiring);
        if wiring.transfers.is_empty() && wiring.tail_jumps.is_empty()
            && wiring.dispatched_exits.is_empty()
        {
            return Ok(());
        }
        let graph = ActivationGraph::new(func, &wiring);
        if !wiring.transfers.is_empty() {
            finish(func, wiring.transfers, &graph)?;
        }
        let graph = std::rc::Rc::new(graph);
        if let Some(events) = self.checked_frame_events.as_mut() {
            events.activations = Some(graph.clone());
        }
        if let Some(events) = self.checked_call_token_events.as_mut() {
            events.activations = Some(graph);
        }
        Ok(())
    }
}

fn finish(
    func: &mut Function,
    sites: Vec<CarriedResumeTransfer>,
    graph: &ActivationGraph,
) -> Result<(), CraneliftBackendError> {
    // Block uses exclude the block's own parameters and exclude locals that
    // are defined before their use. Branch argument uses belong to the source
    // block, not to the destination parameter's definition.
    let blocks = func.layout.blocks().collect::<Vec<_>>();
    let mut successors = graph.successors.clone();
    for &(from, header, _) in &graph.reentries {
        successors.entry(from).or_default().push(header);
    }
    let mut uses = BTreeMap::<Block, BTreeSet<Value>>::new();
    let mut defs = BTreeMap::<Block, BTreeSet<Value>>::new();
    let mut all_insts = Vec::<Inst>::new();
    let mut inst_uses = BTreeMap::<Inst, BTreeSet<Value>>::new();
    for &block in &blocks {
        let instantiated = func.layout.block_insts(block).collect::<Vec<_>>();
        let mut block_defs = func.dfg.block_params(block).iter().copied().collect::<BTreeSet<_>>();
        let mut block_uses = BTreeSet::new();
        for inst in instantiated {
            all_insts.push(inst);
            let mut inputs = BTreeSet::new();
            func.dfg.map_inst_values(inst, |value| {
                inputs.insert(value);
                value
            });
            inputs = inputs.into_iter().map(|v| func.dfg.resolve_aliases(v)).collect();
            block_uses.extend(inputs.difference(&block_defs).copied());
            block_defs.extend(func.dfg.inst_results(inst).iter().copied());
            inst_uses.insert(inst, inputs);
        }
        uses.insert(block, block_uses);
        defs.insert(block, block_defs);
    }
    let mut live = uses.clone();
    loop {
        let mut changed = false;
        for &block in blocks.iter().rev() {
            let mut next = uses[&block].clone();
            for succ in &successors[&block] {
                if let Some(succ_live) = live.get(succ) {
                    next.extend(succ_live.difference(&defs[&block]).copied());
                }
            }
            if next != live[&block] {
                live.insert(block, next);
                changed = true;
            }
        }
        if !changed { break; }
    }

    // A push saves every value that is live at its resume block and is defined
    // in a block that can run before the return. That is more than the loop of
    // the match that pushes: while it runs again, it may enter an outer match,
    // which writes its own values anew.
    let mut runs = BTreeMap::<Block, BTreeSet<Block>>::new();
    let mut slots = BTreeMap::<Value, StackSlot>::new();
    let mut transfers = Vec::new();
    for site in sites {
        let runs = runs.entry(site.header).or_insert_with(|| graph.runs(site.header));
        let mut payload = Vec::new();
        for &value in &live[&site.resume] {
            let defined = match func.dfg.value_def(value) {
                ValueDef::Param(block, _) => block,
                ValueDef::Result(inst, _) => func.layout.inst_block(inst)
                    .ok_or_else(|| invariant("resume value was not defined in the host CFG"))?,
                ValueDef::Union(..) => return Err(invariant("resume value is an optimized union")),
            };
            if !runs.contains(&defined) {
                continue;
            }
            let ty = func.dfg.value_type(value);
            if !matches!(ty, types::I8 | types::I16 | types::I32 | types::I64) {
                return Err(invariant("a carried resumption needs a non-word SSA value"));
            }
            let slot = *slots.entry(value).or_insert_with(|| {
                func.create_sized_stack_slot(StackSlotData::new(StackSlotKind::ExplicitSlot, 8, 3))
            });
            payload.push((slot, ty));
        }
        transfers.push((site, payload));
    }

    // A function-local cell is the current instance of each captured SSA
    // value. Its old instance crosses recursion only in the activation
    // record. Rewrite the original uses before inserting the stores that
    // define the cells, so the new stores read the actual definitions.
    for inst in all_insts {
        let mut remap = BTreeMap::new();
        let mut cursor = FuncCursor::new(func).at_inst(inst);
        for value in &inst_uses[&inst] {
            if let Some(&slot) = slots.get(value) {
                let ty = cursor.func.dfg.value_type(*value);
                remap.insert(*value, cursor.ins().stack_load(ty, slot, 0));
            }
        }
        if !remap.is_empty() {
            let mut replacements = Vec::new();
            cursor.func.dfg.map_inst_values(inst, |value| {
                replacements.push(value);
                value
            });
            let replacements = replacements.into_iter().map(|value| {
                remap.get(&cursor.func.dfg.resolve_aliases(value)).copied().unwrap_or(value)
            }).collect::<Vec<_>>();
            cursor.func.dfg.overwrite_inst_values(inst, replacements.into_iter());
        }
    }
    for (value, slot) in slots {
        let definition = func.dfg.value_def(value);
        let first = if let ValueDef::Param(block, _) = definition {
            Some(func.layout.first_inst(block)
                .ok_or_else(|| invariant("resume value defined in an empty block"))?)
        } else { None };
        let mut cursor = FuncCursor::new(func);
        match definition {
            ValueDef::Param(_, _) => cursor.goto_inst(first.unwrap()),
            ValueDef::Result(inst, _) => cursor.goto_after_inst(inst),
            ValueDef::Union(..) => return Err(invariant("resume value is an optimized union")),
        }
        cursor.ins().stack_store(value, slot, 0);
    }
    for (site, payload) in transfers {
        let n = i32::try_from(payload.len()).map_err(|_| invariant("resume payload too wide"))?;
        let bytes = n.checked_mul(8).ok_or_else(|| invariant("resume payload too wide"))?;
        for buffer in [site.push_buffer, site.pop_buffer] {
            func.sized_stack_slots[buffer].size = bytes.max(8) as u32;
        }
        for (call, buffer, push) in [
            (site.push_call, site.push_buffer, true),
            (site.pop_call, site.pop_buffer, false),
        ] {
            let mut cursor = FuncCursor::new(func).at_inst(call);
            if push {
                for (index, &(slot, ty)) in payload.iter().enumerate() {
                    let value = cursor.ins().stack_load(ty, slot, 0);
                    let word = if ty == types::I64 { value } else { cursor.ins().uextend(types::I64, value) };
                    cursor.ins().stack_store(word, buffer, index as i32 * 8);
                }
            }
            let count = cursor.ins().iconst(types::I64, i64::from(n));
            cursor.func.dfg.inst_args_mut(call)[3] = count;
        }
        let mut cursor = FuncCursor::new(func);
        let jump = cursor.func.layout.last_inst(site.pop_next)
            .ok_or_else(|| invariant("a carried pop has no resume edge"))?;
        cursor.goto_inst(jump);
        for (index, &(slot, ty)) in payload.iter().enumerate() {
            let word = cursor.ins().stack_load(types::I64, site.pop_buffer, index as i32 * 8);
            let value = if ty == types::I64 { word } else { cursor.ins().ireduce(ty, word) };
            cursor.ins().stack_store(value, slot, 0);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENTRY: usize = 0;
    /// The outer match: its header, the block that writes its case's values.
    const OUTER: usize = 1;
    const CASE: usize = 2;
    /// The inner match, in the outer one's case.
    const INNER: usize = 3;
    const ARM: usize = 4;
    /// The arm runs the inner match again, goes on, and may run the outer one.
    const AGAIN: usize = 5;
    const AFTER: usize = 6;
    const CHILD: usize = 7;
    const DONE: usize = 8;
    const INNER_EXIT: usize = 9;
    const INNER_SUFFIX: usize = 10;
    const OUTER_EXIT: usize = 11;
    const OUTER_SUFFIX: usize = 12;

    fn block(index: usize) -> Block {
        Block::from_u32(index as u32)
    }

    /// Two matches, one in a case of the other. With `child`, the inner match's
    /// arm also enters the outer header again.
    fn nested(child: bool) -> ActivationGraph {
        let after = if child { CHILD } else { DONE };
        let successors = [
            (ENTRY, vec![OUTER]),
            (OUTER, vec![CASE, OUTER_EXIT]),
            (CASE, vec![INNER]),
            (INNER, vec![ARM, INNER_EXIT]),
            (ARM, vec![AGAIN]),
            (AGAIN, vec![AFTER]),
            (AFTER, vec![after]),
            (CHILD, vec![DONE]),
            (DONE, vec![INNER_EXIT]),
            (INNER_EXIT, vec![INNER_SUFFIX]),
            (INNER_SUFFIX, vec![OUTER_EXIT]),
            (OUTER_EXIT, vec![OUTER_SUFFIX]),
            (OUTER_SUFFIX, vec![]),
        ];
        let mut reentries = vec![(block(AGAIN), block(INNER), true)];
        if child {
            reentries.push((block(CHILD), block(OUTER), true));
        }
        ActivationGraph {
            successors: successors
                .into_iter()
                .map(|(from, to)| (block(from), to.into_iter().map(block).collect()))
                .collect(),
            reentries,
            exits: BTreeMap::from([
                (block(INNER), block(INNER_EXIT)),
                (block(OUTER), block(OUTER_EXIT)),
            ]),
        }
    }

    // SOURCE: Architect ruling evt_x94t23meqccb, section 1 (a push saves every
    // live value defined in a block that can run before the return). Promise
    // class: durable invariant. MEASURED: the blocks that can run between a jump
    // to the inner header and its return, in two hand-built graphs that differ
    // in one jump. CLAIMED: the outer case's values are among those saved
    // exactly when the inner match can enter the outer one. THE GAP: no value is
    // saved here; the programs that read one natively are rows of `ken-cli`.
    #[test]
    fn an_inner_match_that_enters_the_outer_one_runs_its_case() {
        let runs = |child| nested(child).runs(block(INNER));
        let own = [INNER, ARM, AGAIN, AFTER, DONE, INNER_EXIT];
        assert_eq!(runs(false), own.into_iter().map(block).collect());
        let both = own.into_iter()
            .chain([CHILD, OUTER, CASE, INNER_SUFFIX, OUTER_EXIT]);
        assert_eq!(runs(true), both.map(block).collect());
    }
}
