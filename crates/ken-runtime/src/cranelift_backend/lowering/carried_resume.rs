//! Complete the raw-word spill/restore for the logical returns of A and D.
//!
//! Liveness follows the ordinary call/return graph: an issue edge continues
//! at its own resume block, and a carried exit continues at its host suffix.
//! The actual CFG instead jumps back to the header and resumes by dispatch.

use super::{backend_module, CarriedResumeWiring, Lowering, LoweringCause};
use crate::cranelift_backend::surface::CraneliftBackendError;
use cranelift_codegen::cursor::{Cursor, FuncCursor};
use cranelift_codegen::dominator_tree::DominatorTree;
use cranelift_codegen::flowgraph::ControlFlowGraph;
use cranelift_codegen::ir::{
    types, Block, Function, Inst, InstBuilder, StackSlot, StackSlotData, StackSlotKind, Value,
    ValueDef,
};
use std::collections::{BTreeMap, BTreeSet};

fn invariant(message: &str) -> CraneliftBackendError {
    backend_module(LoweringCause::PlannerInvariant, message.to_string())
}

impl Lowering<'_> {
    pub(super) fn finish_carried_resumptions(
        &mut self,
        func: &mut Function,
    ) -> Result<(), CraneliftBackendError> {
        let wiring = std::mem::take(&mut self.function_local.carried_resume_wiring);
        if wiring.transfers.is_empty() {
            return Ok(());
        }
        finish(func, wiring)
    }
}

fn finish(func: &mut Function, wiring: CarriedResumeWiring) -> Result<(), CraneliftBackendError> {
    // Block uses exclude the block's own parameters and exclude locals that
    // are defined before their use. Branch argument uses belong to the source
    // block, not to the destination parameter's definition.
    let blocks = func.layout.blocks().collect::<Vec<_>>();
    let issues = wiring.transfers.iter().map(|site| (site.issue_next, site.resume))
        .collect::<BTreeMap<_, _>>();
    let mut successors = BTreeMap::<Block, Vec<Block>>::new();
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
        let edges = if let Some(target) = issues.get(&block).or_else(|| wiring.dispatched_exits.get(&block)) {
            vec![*target]
        } else {
            func.layout.last_inst(block).into_iter().flat_map(|terminator| {
                func.dfg.insts[terminator].branch_destination(&func.dfg.jump_tables)
                    .iter().map(|target| target.block(&func.dfg.value_lists))
            }).collect()
        };
        successors.insert(block, edges);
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

    // Values defined strictly before the active header have not been
    // overwritten by jumping back to it. Only values redefined across the
    // loop need to be in a dynamic record.
    let cfg = ControlFlowGraph::with_function(func);
    let dom = DominatorTree::with_function(func, &cfg);
    let mut slots = BTreeMap::<Value, StackSlot>::new();
    let mut transfers = Vec::new();
    for site in wiring.transfers {
        let mut payload = Vec::new();
        for &value in &live[&site.resume] {
            let defined = match func.dfg.value_def(value) {
                ValueDef::Param(block, _) => block,
                ValueDef::Result(inst, _) => func.layout.inst_block(inst)
                    .ok_or_else(|| invariant("resume value was not defined in the host CFG"))?,
                ValueDef::Union(..) => return Err(invariant("resume value is an optimized union")),
            };
            if defined != site.header && dom.dominates(defined, site.header, &func.layout) {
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
