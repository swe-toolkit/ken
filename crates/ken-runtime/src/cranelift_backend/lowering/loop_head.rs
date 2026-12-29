//! RT-NATIVE-PER-ITERATION-NODE-RELEASE: the call at the head of a generated
//! loop that releases what its finished iterations made. The release itself is
//! `ken_runtime_support::loop_release`.
//!
//! Lowering makes loops in two places, and both use this: the header that
//! `self_tail_call` adds to a unit, and the turn of each member in the loop that
//! `tail_call_cycle` builds. The call comes before the iteration reads an input,
//! because it may rename the inputs. A turn makes it only when a count of either
//! region, or what the replies of the host count for, has reached the trigger the
//! last call left in the loop's state.

use super::self_tail_call::UnitFrameLayout;
use super::{backend_module, LoweringCause};
use crate::activation_services::{
    SERVICES_BOUNDARY_ARENA, SERVICES_REPLIES, UNIT_CALL_FRAME_SLOTS,
};
use crate::boundary_value::ARENA_PERSISTENT;
use crate::cranelift_backend::surface::CraneliftBackendError;
use crate::loop_release::{LoopCountOwner, LOOP_STATE_BYTES, LOOP_TRIGGERS};
use cranelift_codegen::cursor::{Cursor, FuncCursor};
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{
    types, FuncRef, Function, Inst, InstBuilder, MemFlags, StackSlot, StackSlotData,
    StackSlotKind, Value,
};
use cranelift_module::{FuncId, Module};

/// The state of one loop, and the Function that releases for it.
pub(super) struct LoopHead {
    release: FuncRef,
    state: StackSlot,
    frame: Value,
    services: Value,
    /// The two published region headers, read once: they do not move.
    invocation: Value,
    persistent: Value,
    /// The replies of the host, which do not move either.
    replies: Value,
}

impl LoopHead {
    /// Give `func`, whose first two parameters are a unit frame and the
    /// services, the state of one loop. `release` is `None` only if lowering
    /// never recorded it.
    pub(super) fn new<M: Module>(
        module: &mut M,
        func: &mut Function,
        release: Option<FuncId>,
    ) -> Result<Self, CraneliftBackendError> {
        let release = release.ok_or_else(|| {
            backend_module(
                LoweringCause::PlannerInvariant,
                "a loop has no recorded release helper".to_string(),
            )
        })?;
        let release = module.declare_func_in_func(release, func);
        let state = func.create_sized_stack_slot(StackSlotData::new(
            StackSlotKind::ExplicitSlot,
            LOOP_STATE_BYTES as u32,
            3,
        ));
        let entry = func.layout.entry_block().expect("a loop has an entry block");
        let &[frame, services, ..] = func.dfg.block_params(entry) else {
            unreachable!("a loop takes a frame and services")
        };
        let pointer = func.dfg.value_type(services);
        let mut cursor = FuncCursor::new(func).at_first_insertion_point(entry);
        // With every trigger at zero, the first turn calls the helper, which
        // finds the state clear and fills it in.
        let zero = cursor.ins().iconst(types::I64, 0);
        for offset in (0..LOOP_STATE_BYTES).step_by(8) {
            cursor.ins().stack_store(zero, state, offset);
        }
        let flags = MemFlags::trusted();
        let invocation = cursor
            .ins()
            .load(pointer, flags, services, SERVICES_BOUNDARY_ARENA);
        let persistent = cursor
            .ins()
            .load(pointer, flags, invocation, ARENA_PERSISTENT);
        // An activation without a persistent region is not published. If one
        // were, this would call the helper too often, and read nothing wrong.
        let persistent = cursor.ins().select(persistent, persistent, invocation);
        let replies = cursor
            .ins()
            .load(pointer, flags, services, SERVICES_REPLIES);
        Ok(Self {
            release,
            state,
            frame,
            services,
            invocation,
            persistent,
            replies,
        })
    }

    /// Call the helper, if a trigger is reached, before `first`, the first
    /// instruction of a turn, for the inputs of the unit that `layout`
    /// describes. Any refusal ends the Function with -1, as every other refusal
    /// of a boundary helper does.
    pub(super) fn run_before(
        &self,
        func: &mut Function,
        first: Inst,
        layout: &UnitFrameLayout,
    ) -> Result<(), CraneliftBackendError> {
        let offsets = (0..).step_by(8).take(layout.inputs.len());
        if !layout.inputs.iter().copied().eq(offsets) {
            return Err(backend_module(
                LoweringCause::PlannerInvariant,
                "a unit's inputs are not the first words of its frame".to_string(),
            ));
        }
        let turn = func.layout.inst_block(first).expect("the turn is in the layout");
        let go = func.dfg.make_block();
        func.layout.split_block(go, first);
        let [due, refused] = [(); 2].map(|()| func.dfg.make_block());
        let pointer = func.dfg.value_type(self.frame);
        let flags = MemFlags::trusted();
        let mut cursor = FuncCursor::new(func).at_bottom(turn);
        for (row, (owner, count, trigger)) in LOOP_TRIGGERS.into_iter().enumerate() {
            let owner = match owner {
                LoopCountOwner::Invocation => self.invocation,
                LoopCountOwner::Persistent => self.persistent,
                LoopCountOwner::Replies => self.replies,
            };
            let count = cursor.ins().load(types::I64, flags, owner, count);
            let trigger = cursor.ins().stack_load(types::I64, self.state, trigger);
            let reached =
                cursor
                    .ins()
                    .icmp(IntCC::UnsignedGreaterThanOrEqual, count, trigger);
            if row + 1 == LOOP_TRIGGERS.len() {
                cursor.ins().brif(reached, due, &[], go, &[]);
            } else {
                let next = cursor.func.dfg.make_block();
                cursor.ins().brif(reached, due, &[], next, &[]);
                cursor.insert_block(next);
            }
        }
        cursor.insert_block(due);
        cursor.func.layout.set_cold(due);
        let inputs = cursor
            .ins()
            .load(pointer, flags, self.frame, UNIT_CALL_FRAME_SLOTS);
        let state = cursor.ins().stack_addr(pointer, self.state, 0);
        let count = cursor.ins().iconst(types::I64, layout.inputs.len() as i64);
        let call = cursor
            .ins()
            .call(self.release, &[self.services, state, inputs, count]);
        let status = cursor.func.dfg.inst_results(call)[0];
        let failed = cursor.ins().icmp_imm(IntCC::NotEqual, status, 0);
        cursor.ins().brif(failed, refused, &[], go, &[]);
        cursor.insert_block(refused);
        cursor.func.layout.set_cold(refused);
        let refusal = cursor.ins().iconst(types::I64, -1);
        cursor.ins().return_(&[refusal]);
        Ok(())
    }
}

/// A stand-in for the release helper, for the rows of both kinds of loop.
#[cfg(test)]
pub(super) mod stand_in {
    use super::*;
    use crate::activation_services::ACTIVATION_SERVICES_BYTES;
    use crate::boundary_value::BOUNDARY_REGION_HEADER_BYTES;
    use cranelift_codegen::ir::{AbiParam, UserFuncName};
    use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
    use cranelift_jit::JITModule;
    use cranelift_module::Linkage;

    /// What the stand-in does at each turn after a loop's first.
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub(in crate::cranelift_backend::lowering) enum Does {
        Nothing,
        /// Adds 1 to the last input, as a release may rename any input.
        Renames,
        /// Returns a nonzero status.
        Refuses,
    }

    /// The services of an activation whose counts and triggers all stay zero, so
    /// that every turn calls the stand-in. Leaked: a row runs its code on another
    /// thread.
    pub(in crate::cranelift_backend::lowering) fn services() -> i64 {
        let header = Box::leak(Box::new([0_i64; BOUNDARY_REGION_HEADER_BYTES as usize / 8]));
        header[ARENA_PERSISTENT as usize / 8] = header.as_ptr() as i64;
        let mut record = [0_i64; ACTIVATION_SERVICES_BYTES as usize / 8];
        record[SERVICES_BOUNDARY_ARENA as usize / 8] = header.as_ptr() as i64;
        // Only the word that generated code reads, which stays zero as well.
        record[SERVICES_REPLIES as usize / 8] = Box::leak(Box::new(0_i64)) as *const i64 as i64;
        Box::leak(Box::new(record)).as_ptr() as i64
    }

    /// Define it in `module`. It counts turns in the loop's state, so it acts at
    /// the first turn too when the state did not start at zero.
    pub(in crate::cranelift_backend::lowering) fn define(
        module: &mut JITModule,
        does: Does,
    ) -> FuncId {
        let mut signature = module.make_signature();
        signature.params.extend([AbiParam::new(types::I64); 4]);
        signature.returns.push(AbiParam::new(types::I64));
        let id = module
            .declare_function("loop_release", Linkage::Local, &signature)
            .expect("declares");
        let mut ctx = module.make_context();
        ctx.func = Function::with_name_signature(UserFuncName::user(0, id.as_u32()), signature);
        let mut context = FunctionBuilderContext::new();
        let mut builder = FunctionBuilder::new(&mut ctx.func, &mut context);
        let flags = MemFlags::trusted();
        let [entry, later, done] = [(); 3].map(|()| builder.create_block());
        builder.append_block_params_for_function_params(entry);
        builder.switch_to_block(entry);
        let &[_, state, inputs, count] = builder.block_params(entry) else {
            unreachable!()
        };
        let turns = builder.ins().load(types::I64, flags, state, 0);
        let next = builder.ins().iadd_imm(turns, 1);
        builder.ins().store(flags, next, state, 0);
        builder.ins().brif(turns, later, &[], done, &[]);
        builder.switch_to_block(later);
        if does == Does::Renames {
            let past = builder.ins().ishl_imm(count, 3);
            let past = builder.ins().iadd(inputs, past);
            let word = builder.ins().load(types::I64, flags, past, -8);
            let word = builder.ins().iadd_imm(word, 1);
            builder.ins().store(flags, word, past, -8);
        }
        let status = i64::from(does == Does::Refuses) * 5;
        let status = builder.ins().iconst(types::I64, status);
        builder.ins().return_(&[status]);
        builder.switch_to_block(done);
        let ok = builder.ins().iconst(types::I64, 0);
        builder.ins().return_(&[ok]);
        builder.seal_all_blocks();
        builder.finalize();
        module.define_function(id, &mut ctx).expect("defines");
        id
    }
}
