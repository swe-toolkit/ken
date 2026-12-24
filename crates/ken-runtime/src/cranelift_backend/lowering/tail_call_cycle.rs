//! RT-NATIVE-TAIL-CALL-CYCLE-CONSTANT-STACK: run a cycle of tail calls between
//! generated units as one loop.
//!
//! `self_tail_call` turns a unit's tail call of itself into a jump. A cycle
//! through several units has no one Function to jump inside, and each callee's
//! frame lives in its caller, so the caller cannot return first either. The
//! frame moves out instead:
//!
//! - **Body.** Each unit on a cycle is defined as a separate body. It has the
//!   unit's code and one more return word: 0, or the member to run next. A tail
//!   call to another member writes that member's inputs over the incoming frame
//!   and returns its number.
//! - **Loop.** One Function per cycle calls bodies until one returns 0, then
//!   puts that member's trap and result words where every entry reads them.
//! - **Entry.** The unit's own Function, which every other caller still calls,
//!   owns a frame large enough for every member, and enters the loop.
//!
//! So a member's stack frame is gone before the next member runs. A tail call
//! qualifies by the same match and the same `StackAddressPin` as a self call: a
//! call with work left after it, such as a bracket's release or a control-stack
//! check, stays a call and enters the loop anew.

use super::loop_head::LoopHead;
use super::scratch_slots::{define_with_merged_slots, ScratchSlots};
use super::self_tail_call::{
    direct_callee, enter_own_frame, match_tail_call, remove_from, StackAddressPin, TailCall,
    TailCallFacts, UnitFrameLayout,
};
use super::units::IndexedFunction;
use super::{backend_module, verify_cranelift_function, LoweringCause};
use crate::activation_services::{
    UNIT_CALL_FRAME_BYTES, UNIT_CALL_FRAME_HOST_DISPATCH_CONTEXT, UNIT_CALL_FRAME_SLOTS,
};
use crate::cranelift_backend::surface::CraneliftBackendError;
use cranelift_codegen::cursor::{Cursor, FuncCursor};
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{
    types, AbiParam, Function, Inst, InstBuilder, MemFlags, Opcode, StackSlotData, StackSlotKind,
    TrapCode, UserFuncName, Value,
};
use cranelift_codegen::Context;
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext, Switch};
use cranelift_module::{FuncId, Linkage, Module};
use std::collections::{BTreeMap, BTreeSet};

/// A call of another held unit: the tail call it is, or why it stays a call.
struct UnitCall {
    callee: FuncId,
    tail: Result<TailCall, String>,
}

/// A finished Function, and what its definition still needs to know.
pub(super) struct HeldFunction {
    ctx: Context,
    scratch: ScratchSlots,
}

impl TailCallFacts {
    /// Keep a finished Function that calls another unit: whether it is on a
    /// cycle is known only when every Function is finished. Any other Function
    /// can be defined now, and gets its scratch slots back.
    pub(super) fn hold_for_tail_call_cycles(
        &mut self,
        id: FuncId,
        ctx: &mut Context,
        scratch: ScratchSlots,
    ) -> Option<ScratchSlots> {
        let func = &ctx.func;
        let calls_a_unit = func
            .layout
            .blocks()
            .flat_map(|block| func.layout.block_insts(block))
            .filter_map(|inst| direct_callee(func, inst))
            .any(|callee| callee != id && self.frames.contains_key(&callee));
        if !calls_a_unit {
            return Some(scratch);
        }
        let ctx = std::mem::replace(ctx, Context::new());
        self.held.insert(id, HeldFunction { ctx, scratch });
        None
    }

    /// Define every held Function, each cycle of tail calls as one loop.
    pub(super) fn define_held_functions<M: Module>(
        &mut self,
        module: &mut M,
    ) -> Result<(), CraneliftBackendError> {
        let mut held = std::mem::take(&mut self.held);
        let mut edges = BTreeMap::new();
        for (id, function) in &held {
            edges.insert(*id, self.unit_calls(*id, &function.ctx.func, &held)?);
        }
        for members in cycles(&edges) {
            self.define_cycle(module, &members, &mut edges, &mut held)?;
        }
        for (id, mut function) in held {
            define_with_merged_slots(
                module,
                id,
                &mut function.ctx,
                &function.scratch,
                &self.writers,
            )?;
        }
        Ok(())
    }

    fn layout(&self, unit: FuncId) -> Option<&UnitFrameLayout> {
        self.frames.get(&unit)?.as_ref()
    }

    /// The calls `id` makes to other held units.
    fn unit_calls(
        &self,
        id: FuncId,
        func: &Function,
        held: &BTreeMap<FuncId, HeldFunction>,
    ) -> Result<Vec<UnitCall>, CraneliftBackendError> {
        let mut unit_calls = Vec::new();
        let Some(own) = self.layout(id) else {
            return Ok(unit_calls);
        };
        let func = IndexedFunction::new(func);
        let calls = func
            .layout
            .blocks()
            .flat_map(|block| func.layout.block_insts(block))
            .filter_map(|inst| Some((inst, direct_callee(&func, inst)?)))
            .filter(|(_, callee)| *callee != id && held.contains_key(callee))
            .collect::<Vec<_>>();
        let mut pin = None;
        for (call, callee) in calls {
            let Some(layout) = self.layout(callee) else {
                continue;
            };
            let tail = match match_tail_call(&func, call, layout, own)? {
                Ok(tail) => tail,
                Err(reason) => {
                    unit_calls.push(UnitCall {
                        callee,
                        tail: Err(reason.to_string()),
                    });
                    continue;
                }
            };
            if pin.is_none() {
                pin = Some(StackAddressPin::new(&func, &self.writers, true)?);
            }
            let admitted = pin.as_ref().expect("built above").admits(&tail, layout)?;
            unit_calls.push(UnitCall {
                callee,
                tail: admitted.map(|()| tail),
            });
        }
        Ok(unit_calls)
    }

    fn define_cycle<M: Module>(
        &self,
        module: &mut M,
        members: &[FuncId],
        edges: &mut BTreeMap<FuncId, Vec<UnitCall>>,
        held: &mut BTreeMap<FuncId, HeldFunction>,
    ) -> Result<(), CraneliftBackendError> {
        let layouts = members
            .iter()
            .map(|member| self.layout(*member).expect("a member's frame is recorded"))
            .collect::<Vec<_>>();
        // The outcome of the last member follows the largest member's frame.
        let outcome = layouts
            .iter()
            .flat_map(|layout| layout.inputs.iter().chain(&layout.cleared))
            .max()
            .map_or(0, |offset| offset + 8);
        let number = |unit: FuncId| {
            members
                .iter()
                .position(|member| *member == unit)
                .map(|index| index as i64 + 1)
        };
        let unit_signature = held[&members[0]].ctx.func.signature.clone();
        let mut body_signature = unit_signature.clone();
        body_signature.returns.push(AbiParam::new(types::I64));
        let mut loop_signature = unit_signature.clone();
        loop_signature.params.push(AbiParam::new(types::I64));
        let first = members[0].as_u32();
        let mut declare = |name: String, signature: &cranelift_codegen::ir::Signature| {
            module
                .declare_function(&name, Linkage::Local, signature)
                .map_err(|error| backend_module(LoweringCause::Backend, error.to_string()))
        };
        let run = declare(format!("ken_tail_cycle_{first}"), &loop_signature)?;
        let bodies = members
            .iter()
            .map(|member| {
                declare(
                    format!("ken_tail_body_{}", member.as_u32()),
                    &body_signature,
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        #[cfg(feature = "px8-ds-test-support")]
        self.record_tail_call_cycle(members, edges);

        for (member, body) in members.iter().zip(&bodies) {
            let HeldFunction { mut ctx, scratch } = held.remove(member).expect("a member is held");
            let sites = edges
                .remove(member)
                .unwrap_or_default()
                .into_iter()
                .filter_map(|edge| Some((edge.tail.ok()?, edge.callee, number(edge.callee)?)))
                .collect::<Vec<_>>();
            ctx.func.signature.returns.push(AbiParam::new(types::I64));
            finish_with_no_next(&mut ctx.func);
            let entry = ctx.func.layout.entry_block().expect("a unit has a body");
            let frame = ctx.func.dfg.block_params(entry)[0];
            for (TailCall { call, payload }, callee, next) in sites {
                let layout = self.layout(callee).expect("a member's frame is recorded");
                enter_own_frame(&mut ctx.func, call, payload, frame, layout);
                let mut cursor = FuncCursor::new(&mut ctx.func).at_inst(call);
                let status = cursor.ins().iconst(types::I64, 0);
                let next = cursor.ins().iconst(types::I64, next);
                cursor.ins().return_(&[status, next]);
                remove_from(&mut ctx.func, call);
            }
            ctx.flowgraph();
            ctx.eliminate_unreachable_code(module.isa())
                .map_err(|error| backend_module(LoweringCause::FinishedCode, error.to_string()))?;
            self.define(module, *body, ctx, &scratch)?;
        }

        let mut func = Function::with_name_signature(
            UserFuncName::user(0, run.as_u32()),
            loop_signature.clone(),
        );
        build_loop(module, &mut func, &bodies, &layouts, outcome, self.loop_release)?;
        let unshared = ScratchSlots::default();
        self.define(module, run, Context::for_function(func), &unshared)?;

        for (index, member) in members.iter().enumerate() {
            let mut func = Function::with_name_signature(
                UserFuncName::user(0, member.as_u32()),
                unit_signature.clone(),
            );
            build_entry(
                module,
                &mut func,
                run,
                layouts[index],
                index as i64 + 1,
                outcome,
            );
            self.define(module, *member, Context::for_function(func), &unshared)?;
        }
        Ok(())
    }

    fn define<M: Module>(
        &self,
        module: &mut M,
        id: FuncId,
        mut ctx: Context,
        scratch: &ScratchSlots,
    ) -> Result<(), CraneliftBackendError> {
        verify_cranelift_function(&ctx.func, module.isa())?;
        define_with_merged_slots(module, id, &mut ctx, scratch, &self.writers)
    }
}

/// The groups of units that tail-call each other, directly or not.
fn cycles(edges: &BTreeMap<FuncId, Vec<UnitCall>>) -> Vec<Vec<FuncId>> {
    let reached = edges
        .keys()
        .map(|start| {
            let mut seen = BTreeSet::new();
            let mut pending = vec![*start];
            while let Some(unit) = pending.pop() {
                let calls = edges.get(&unit).into_iter().flatten();
                for edge in calls.filter(|edge| edge.tail.is_ok()) {
                    if seen.insert(edge.callee) {
                        pending.push(edge.callee);
                    }
                }
            }
            (*start, seen)
        })
        .collect::<BTreeMap<_, _>>();
    let mut placed = BTreeSet::new();
    let mut found = Vec::new();
    for (unit, seen) in &reached {
        if placed.contains(unit) || !seen.contains(unit) {
            continue;
        }
        let members = seen
            .iter()
            .copied()
            .filter(|other| reached.get(other).is_some_and(|back| back.contains(unit)))
            .collect::<Vec<_>>();
        placed.extend(members.iter().copied());
        found.push(members);
    }
    found
}

/// Every return of the unit ends the loop, until a tail call says otherwise.
fn finish_with_no_next(func: &mut Function) {
    let returns = func
        .layout
        .blocks()
        .flat_map(|block| func.layout.block_insts(block))
        .filter(|inst| func.dfg.insts[*inst].opcode() == Opcode::Return)
        .collect::<Vec<Inst>>();
    for inst in returns {
        let mut words = func.dfg.inst_args(inst).to_vec();
        let mut cursor = FuncCursor::new(func).at_inst(inst);
        words.push(cursor.ins().iconst(types::I64, 0));
        cursor.ins().return_(&words);
        func.layout.remove_inst(inst);
    }
}

fn build_loop<M: Module>(
    module: &mut M,
    func: &mut Function,
    bodies: &[FuncId],
    layouts: &[&UnitFrameLayout],
    outcome: i32,
    loop_release: Option<FuncId>,
) -> Result<(), CraneliftBackendError> {
    let bodies = bodies
        .iter()
        .map(|body| module.declare_func_in_func(*body, func))
        .collect::<Vec<_>>();
    let mut context = FunctionBuilderContext::new();
    let mut builder = FunctionBuilder::new(func, &mut context);
    let flags = MemFlags::trusted();
    let entry = builder.create_block();
    let turn = builder.create_block();
    let failed = builder.create_block();
    let unknown = builder.create_block();
    builder.append_block_params_for_function_params(entry);
    builder.append_block_param(turn, types::I64);
    builder.append_block_param(failed, types::I64);
    builder.switch_to_block(entry);
    let &[frame, services, first] = builder.block_params(entry) else {
        unreachable!("the loop takes a frame, services and a member")
    };
    let pointer = builder.func.dfg.value_type(frame);
    let slots = builder
        .ins()
        .load(pointer, flags, frame, UNIT_CALL_FRAME_SLOTS);
    builder.ins().jump(turn, &[first]);
    builder.switch_to_block(turn);
    let member = builder.block_params(turn)[0];
    let mut switch = Switch::new();
    let runs = bodies
        .iter()
        .enumerate()
        .map(|(index, _)| {
            let block = builder.create_block();
            switch.set_entry(index as u128 + 1, block);
            block
        })
        .collect::<Vec<_>>();
    switch.emit(&mut builder, member, unknown);
    let mut turns = Vec::new();
    for ((block, body), layout) in runs.into_iter().zip(bodies).zip(layouts) {
        builder.switch_to_block(block);
        let call = builder.ins().call(body, &[frame, services]);
        turns.push((call, *layout));
        let &[status, next] = builder.inst_results(call) else {
            unreachable!("a body returns a status and the next member")
        };
        let succeeded = builder.create_block();
        let done = builder.create_block();
        branch(&mut builder, status, (failed, &[status]), (succeeded, &[]));
        builder.switch_to_block(succeeded);
        branch(&mut builder, next, (turn, &[next]), (done, &[]));
        builder.switch_to_block(done);
        let trap = builder.ins().load(types::I64, flags, slots, layout.trap);
        let result = builder.ins().load(types::I64, flags, slots, layout.result);
        builder.ins().store(flags, trap, slots, outcome);
        builder.ins().store(flags, result, slots, outcome + 8);
        let ok = builder.ins().iconst(types::I64, 0);
        builder.ins().return_(&[ok]);
    }
    builder.switch_to_block(failed);
    let status = builder.block_params(failed)[0];
    builder.ins().return_(&[status]);
    builder.switch_to_block(unknown);
    builder.ins().trap(TrapCode::unwrap_user(1));
    builder.seal_all_blocks();
    builder.finalize();
    let head = LoopHead::new(module, func, loop_release)?;
    for (first, layout) in turns {
        head.run_before(func, first, layout)?;
    }
    Ok(())
}

fn build_entry<M: Module>(
    module: &mut M,
    func: &mut Function,
    run: FuncId,
    layout: &UnitFrameLayout,
    number: i64,
    outcome: i32,
) {
    let run = module.declare_func_in_func(run, func);
    let mut context = FunctionBuilderContext::new();
    let mut builder = FunctionBuilder::new(func, &mut context);
    let flags = MemFlags::trusted();
    let mut slot = |bytes: i32| {
        builder.func.create_sized_stack_slot(StackSlotData::new(
            StackSlotKind::ExplicitSlot,
            bytes as u32,
            4,
        ))
    };
    let shared = slot(outcome + 16);
    let envelope = slot(UNIT_CALL_FRAME_BYTES);
    let entry = builder.create_block();
    builder.append_block_params_for_function_params(entry);
    builder.switch_to_block(entry);
    let &[frame, services] = builder.block_params(entry) else {
        unreachable!("a unit takes a frame and services")
    };
    let pointer = builder.func.dfg.value_type(frame);
    let slots = builder
        .ins()
        .load(pointer, flags, frame, UNIT_CALL_FRAME_SLOTS);
    let dispatch = builder
        .ins()
        .load(pointer, flags, frame, UNIT_CALL_FRAME_HOST_DISPATCH_CONTEXT);
    for offset in &layout.inputs {
        let word = builder.ins().load(types::I64, flags, slots, *offset);
        builder.ins().stack_store(word, shared, *offset);
    }
    let zero = builder.ins().iconst(types::I64, 0);
    for offset in &layout.cleared {
        builder.ins().stack_store(zero, shared, *offset);
    }
    let address = builder.ins().stack_addr(pointer, shared, 0);
    builder
        .ins()
        .stack_store(address, envelope, UNIT_CALL_FRAME_SLOTS);
    builder
        .ins()
        .stack_store(dispatch, envelope, UNIT_CALL_FRAME_HOST_DISPATCH_CONTEXT);
    let envelope = builder.ins().stack_addr(pointer, envelope, 0);
    let number = builder.ins().iconst(types::I64, number);
    let call = builder.ins().call(run, &[envelope, services, number]);
    let status = builder.inst_results(call)[0];
    let failed = builder.create_block();
    let succeeded = builder.create_block();
    let trapped = builder.create_block();
    let returned = builder.create_block();
    branch(&mut builder, status, (failed, &[]), (succeeded, &[]));
    builder.switch_to_block(failed);
    builder.ins().return_(&[status]);
    builder.switch_to_block(succeeded);
    let trap = builder.ins().stack_load(types::I64, shared, outcome);
    branch(&mut builder, trap, (trapped, &[]), (returned, &[]));
    builder.switch_to_block(trapped);
    builder.ins().store(flags, trap, slots, layout.trap);
    builder.ins().return_(&[zero]);
    builder.switch_to_block(returned);
    let result = builder.ins().stack_load(types::I64, shared, outcome + 8);
    builder.ins().store(flags, result, slots, layout.result);
    builder.ins().return_(&[zero]);
    builder.seal_all_blocks();
    builder.finalize();
}

type Target<'a> = (cranelift_codegen::ir::Block, &'a [Value]);

/// Go to `set` when `word` is nonzero, and to `clear` otherwise.
fn branch(builder: &mut FunctionBuilder<'_>, word: Value, set: Target<'_>, clear: Target<'_>) {
    let nonzero = builder.ins().icmp_imm(IntCC::NotEqual, word, 0);
    builder.ins().brif(nonzero, set.0, set.1, clear.0, clear.1);
}

/// One call from a unit on a cycle to another unit on the same cycle.
#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CycleCallObservation {
    pub caller: u32,
    pub callee: u32,
    /// Why the call stayed a call. `None` for a call the loop makes instead.
    pub kept: Option<String>,
}

/// One cycle of units that was defined as a loop.
#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TailCallCycleObservation {
    /// Each member, with the declaration it implements when it implements one.
    pub members: Vec<(u32, Option<String>)>,
    /// Every call between two different members, as emitted.
    pub calls: Vec<CycleCallObservation>,
}

#[cfg(feature = "px8-ds-test-support")]
thread_local! {
    static TAIL_CALL_CYCLES: std::cell::RefCell<Option<Vec<TailCallCycleObservation>>> =
        const { std::cell::RefCell::new(None) };
}

/// Run `f` and return a row for each cycle of tail calls defined in it.
#[cfg(feature = "px8-ds-test-support")]
pub fn with_tail_call_cycle_observations<T>(
    f: impl FnOnce() -> T,
) -> (T, Vec<TailCallCycleObservation>) {
    let prior = TAIL_CALL_CYCLES.with(|cell| cell.borrow_mut().replace(Vec::new()));
    let out = f();
    let rows = TAIL_CALL_CYCLES
        .with(|cell| std::mem::replace(&mut *cell.borrow_mut(), prior))
        .unwrap_or_default();
    (out, rows)
}

#[cfg(feature = "px8-ds-test-support")]
impl TailCallFacts {
    fn record_tail_call_cycle(&self, members: &[FuncId], edges: &BTreeMap<FuncId, Vec<UnitCall>>) {
        let row = TailCallCycleObservation {
            members: members
                .iter()
                .map(|member| {
                    let declaration = self.declarations.get(member).cloned();
                    (member.as_u32(), declaration)
                })
                .collect(),
            calls: members
                .iter()
                .flat_map(|caller| edges[caller].iter().map(move |edge| (caller, edge)))
                .filter(|(_, edge)| members.contains(&edge.callee))
                .map(|(caller, edge)| CycleCallObservation {
                    caller: caller.as_u32(),
                    callee: edge.callee.as_u32(),
                    kept: edge.tail.as_ref().err().cloned(),
                })
                .collect(),
        };
        TAIL_CALL_CYCLES.with(|cell| {
            if let Some(rows) = cell.borrow_mut().as_mut() {
                rows.push(row);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::loop_head::stand_in::{self, Does};
    use super::*;
    use crate::cranelift_backend::artifact::new_jit_module_for_lowering_tests;
    use cranelift_codegen::ir::FuncRef;
    use cranelift_jit::JITModule;

    /// `first(count, x, y)`.
    fn first_layout() -> UnitFrameLayout {
        UnitFrameLayout {
            inputs: vec![0, 8, 16],
            cleared: vec![24, 32, 40],
            trap: 32,
            result: 40,
            pending_vis: false,
        }
    }

    /// `second(count, x)`. Its Control slot is where `first` has `y`, and its
    /// trap and result slots are not where `first` has them.
    fn second_layout() -> UnitFrameLayout {
        UnitFrameLayout {
            inputs: vec![0, 8],
            cleared: vec![16, 24, 32],
            trap: 24,
            result: 32,
            pending_vis: false,
        }
    }

    const SECOND_CONTROL: i32 = 16;
    const FRAME_WORDS: usize = 6;

    /// `x` at `second`'s last turn that makes it trap, or fail.
    const TRAPS: i64 = 1000;
    const FAILS: i64 = 2000;
    const TRAP_WORD: i64 = 77;
    const FAILED_STATUS: i64 = 9;

    /// The one thing a row changes about the two units.
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum Shape {
        Cycle,
        /// `second` adds its Control slot to the word it returns.
        SecondReadsControl,
        /// `first` adds one to what `second` returns on every fourth count.
        FirstUsesTheResult,
        /// `first` stores its frame envelope in a node.
        FirstStoresItsEnvelope,
        /// `first` stores the address of its slots in a node.
        FirstStoresItsSlots,
        /// `first` passes the address of its slots to `second`.
        FirstPassesItsSlots,
    }

    struct Units {
        module: JITModule,
        facts: TailCallFacts,
        first: FuncId,
        second: FuncId,
    }

    /// The words of one unit's prologue.
    #[derive(Clone, Copy)]
    struct Own {
        slots: Value,
        host: Value,
        services: Value,
    }

    fn begin(builder: &mut FunctionBuilder<'_>) -> (Value, Own) {
        let entry = builder.create_block();
        builder.append_block_params_for_function_params(entry);
        builder.switch_to_block(entry);
        let &[frame, services] = builder.block_params(entry) else {
            unreachable!()
        };
        let mut field = |offset| {
            builder
                .ins()
                .load(types::I64, MemFlags::trusted(), frame, offset)
        };
        let slots = field(UNIT_CALL_FRAME_SLOTS);
        let host = field(UNIT_CALL_FRAME_HOST_DISPATCH_CONTEXT);
        let own = Own {
            slots,
            host,
            services,
        };
        (frame, own)
    }

    fn input(builder: &mut FunctionBuilder<'_>, own: Own, offset: i32) -> Value {
        builder
            .ins()
            .load(types::I64, MemFlags::trusted(), own.slots, offset)
    }

    fn finish(builder: &mut FunctionBuilder<'_>, own: Own, offset: i32, word: Value) {
        builder
            .ins()
            .store(MemFlags::trusted(), word, own.slots, offset);
        let done = builder.ins().iconst(types::I64, 0);
        builder.ins().return_(&[done]);
    }

    /// Call a unit as lowering does, and leave the builder where the callee
    /// returned a result: a failure is returned and a trap is copied up.
    fn call_unit(
        builder: &mut FunctionBuilder<'_>,
        callee: FuncRef,
        layout: &UnitFrameLayout,
        words: &[Value],
        own: Own,
        own_layout: &UnitFrameLayout,
    ) -> Value {
        let mut slot = |bytes: usize| {
            let bytes = u32::try_from(bytes).expect("small");
            let data = StackSlotData::new(StackSlotKind::ExplicitSlot, bytes, 3);
            builder.create_sized_stack_slot(data)
        };
        let payload = slot(FRAME_WORDS * 8);
        let header = slot(UNIT_CALL_FRAME_BYTES as usize);
        assert_eq!(words.len(), layout.inputs.len());
        for (word, offset) in words.iter().zip(&layout.inputs) {
            builder.ins().stack_store(*word, payload, *offset);
        }
        let zero = builder.ins().iconst(types::I64, 0);
        for offset in &layout.cleared {
            builder.ins().stack_store(zero, payload, *offset);
        }
        let address = builder.ins().stack_addr(types::I64, payload, 0);
        builder
            .ins()
            .stack_store(address, header, UNIT_CALL_FRAME_SLOTS);
        builder
            .ins()
            .stack_store(own.host, header, UNIT_CALL_FRAME_HOST_DISPATCH_CONTEXT);
        let envelope = builder.ins().stack_addr(types::I64, header, 0);
        let call = builder.ins().call(callee, &[envelope, own.services]);
        let status = builder.inst_results(call)[0];
        let [failed, check, trapped, returned] = [(); 4].map(|()| builder.create_block());
        branch(builder, status, (failed, &[]), (check, &[]));
        builder.switch_to_block(failed);
        builder.ins().return_(&[status]);
        builder.switch_to_block(check);
        let trap = builder.ins().stack_load(types::I64, payload, layout.trap);
        branch(builder, trap, (trapped, &[]), (returned, &[]));
        builder.switch_to_block(trapped);
        finish(builder, own, own_layout.trap, trap);
        builder.switch_to_block(returned);
        builder.ins().stack_load(types::I64, payload, layout.result)
    }

    /// `first(0, x, y)` is `x + 2y`, and otherwise `second(count - 1, x + 2y)`.
    fn emit_first(builder: &mut FunctionBuilder<'_>, [second, store]: [FuncRef; 2], shape: Shape) {
        let (frame, own) = begin(builder);
        let layout = first_layout();
        let [count, x, y] = [0, 8, 16].map(|offset| input(builder, own, offset));
        let stored = match shape {
            Shape::FirstStoresItsEnvelope => frame,
            Shape::FirstStoresItsSlots => builder.ins().iadd_imm(own.slots, 8),
            _ => y,
        };
        builder.ins().call(store, &[own.services, count, stored]);
        let twice = builder.ins().ishl_imm(y, 1);
        let sum = builder.ins().iadd(x, twice);
        let [last, more, tail] = [(); 3].map(|()| builder.create_block());
        branch(builder, count, (more, &[]), (last, &[]));
        builder.switch_to_block(last);
        finish(builder, own, layout.result, sum);
        builder.switch_to_block(more);
        let next = builder.ins().iadd_imm(count, -1);
        let passed = if shape == Shape::FirstPassesItsSlots {
            own.slots
        } else {
            sum
        };
        if shape == Shape::FirstUsesTheResult {
            let kept = builder.create_block();
            let rest = builder.ins().band_imm(count, 3);
            branch(builder, rest, (tail, &[]), (kept, &[]));
            builder.switch_to_block(kept);
            let words = [next, passed];
            let word = call_unit(builder, second, &second_layout(), &words, own, &layout);
            let word = builder.ins().iadd_imm(word, 1);
            finish(builder, own, layout.result, word);
        } else {
            builder.ins().jump(tail, &[]);
        }
        builder.switch_to_block(tail);
        let words = [next, passed];
        let word = call_unit(builder, second, &second_layout(), &words, own, &layout);
        finish(builder, own, layout.result, word);
    }

    /// `second(0, x)` is `x`, a trap or a failure, and otherwise
    /// `first(count - 1, x + 1, 5)`.
    fn emit_second(builder: &mut FunctionBuilder<'_>, [first, store]: [FuncRef; 2], shape: Shape) {
        let (_, own) = begin(builder);
        let layout = second_layout();
        let [count, x, control] = [0, 8, SECOND_CONTROL].map(|offset| input(builder, own, offset));
        builder.ins().call(store, &[own.services, count, x]);
        let [last, more, trap, checked, fail, done] = [(); 6].map(|()| builder.create_block());
        branch(builder, count, (more, &[]), (last, &[]));
        builder.switch_to_block(last);
        let traps = builder.ins().icmp_imm(IntCC::Equal, x, TRAPS);
        builder.ins().brif(traps, trap, &[], checked, &[]);
        builder.switch_to_block(trap);
        let word = builder.ins().iconst(types::I64, TRAP_WORD);
        finish(builder, own, layout.trap, word);
        builder.switch_to_block(checked);
        let fails = builder.ins().icmp_imm(IntCC::Equal, x, FAILS);
        builder.ins().brif(fails, fail, &[], done, &[]);
        builder.switch_to_block(fail);
        let status = builder.ins().iconst(types::I64, FAILED_STATUS);
        builder.ins().return_(&[status]);
        builder.switch_to_block(done);
        let word = if shape == Shape::SecondReadsControl {
            builder.ins().iadd(x, control)
        } else {
            x
        };
        finish(builder, own, layout.result, word);
        builder.switch_to_block(more);
        let next = builder.ins().iadd_imm(count, -1);
        let more = builder.ins().iadd_imm(x, 1);
        let five = builder.ins().iconst(types::I64, 5);
        let words = [next, more, five];
        let word = call_unit(builder, first, &first_layout(), &words, own, &layout);
        finish(builder, own, layout.result, word);
    }

    fn body(module: &JITModule, id: FuncId, parameters: usize) -> Context {
        let mut signature = module.make_signature();
        let word = AbiParam::new(types::I64);
        signature.params.extend(vec![word; parameters]);
        signature.returns.push(word);
        let name = UserFuncName::user(0, id.as_u32());
        Context::for_function(Function::with_name_signature(name, signature))
    }

    /// Both units, held as `define_finished_function` holds them.
    fn units(shape: Shape) -> Units {
        units_with(shape, Does::Nothing)
    }

    fn units_with(shape: Shape, release: Does) -> Units {
        let mut module = new_jit_module_for_lowering_tests().expect("JIT module constructs");
        let release = stand_in::define(&mut module, release);
        let mut declare = |name: &str, parameters: usize| {
            let mut signature = module.make_signature();
            let word = AbiParam::new(types::I64);
            signature.params.extend(vec![word; parameters]);
            signature.returns.push(word);
            module
                .declare_function(name, Linkage::Local, &signature)
                .expect("declares")
        };
        let store = declare("store_scalar", 3);
        let first = declare("first", 2);
        let second = declare("second", 2);

        let mut ctx = body(&module, store, 3);
        let mut context = FunctionBuilderContext::new();
        let mut builder = FunctionBuilder::new(&mut ctx.func, &mut context);
        let entry = builder.create_block();
        builder.append_block_params_for_function_params(entry);
        builder.switch_to_block(entry);
        let zero = builder.ins().iconst(types::I64, 0);
        builder.ins().return_(&[zero]);
        builder.seal_all_blocks();
        builder.finalize();
        module.define_function(store, &mut ctx).expect("defines");

        let mut facts = TailCallFacts::default();
        facts.record_store_scalar(store);
        facts.record_loop_release(release);
        facts.record_frame(first, first_layout());
        facts.record_frame(second, second_layout());
        type Emit = fn(&mut FunctionBuilder<'_>, [FuncRef; 2], Shape);
        for (id, callee, emit) in [
            (first, second, emit_first as Emit),
            (second, first, emit_second as Emit),
        ] {
            let mut ctx = body(&module, id, 2);
            let refs = [callee, store].map(|id| module.declare_func_in_func(id, &mut ctx.func));
            let mut builder = FunctionBuilder::new(&mut ctx.func, &mut context);
            emit(&mut builder, refs, shape);
            builder.seal_all_blocks();
            builder.finalize();
            verify_cranelift_function(&ctx.func, module.isa()).expect("the unit verifies");
            let scratch = ScratchSlots::default();
            assert!(
                facts
                    .hold_for_tail_call_cycles(id, &mut ctx, scratch)
                    .is_none(),
                "a unit that calls another is held"
            );
        }
        Units {
            module,
            facts,
            first,
            second,
        }
    }

    impl Units {
        /// Why each call `caller` makes to the other unit stays a call, or
        /// `None` for a tail call.
        fn verdicts(&self, caller: FuncId) -> Vec<Option<String>> {
            let held = &self.facts.held;
            self.facts
                .unit_calls(caller, &held[&caller].ctx.func, held)
                .expect("decides")
                .into_iter()
                .map(|call| call.tail.err())
                .collect()
        }

        /// Define both units and return whether they became one loop.
        fn define(&mut self) -> bool {
            self.facts
                .define_held_functions(&mut self.module)
                .expect("defines");
            self.module.finalize_definitions().expect("finalizes");
            let name = format!("ken_tail_cycle_{}", self.first.as_u32());
            self.module.get_name(&name).is_some()
        }

        /// The status, trap word and result word of `unit(inputs)`.
        fn run(&self, unit: FuncId, layout: &UnitFrameLayout, inputs: &[i64]) -> (i64, i64, i64) {
            // Fixed, so the depth a call per turn would need cannot fit: a
            // million frames of 64 bytes or more are at least 64 MB.
            const STACK_BYTES: usize = 256 * 1024;
            let code = self.module.get_finalized_function(unit) as usize;
            let services = stand_in::services();
            let mut words = [0_i64; FRAME_WORDS];
            for (offset, word) in layout.inputs.iter().zip(inputs) {
                words[*offset as usize / 8] = *word;
            }
            let words = std::thread::Builder::new()
                .stack_size(STACK_BYTES)
                .spawn(move || {
                    let mut envelope = [0_i64; UNIT_CALL_FRAME_BYTES as usize / 8];
                    envelope[UNIT_CALL_FRAME_SLOTS as usize / 8] = words.as_mut_ptr() as i64;
                    // SAFETY: `code` is a finalized unit whose module outlives
                    // this thread; it takes two words and returns one, and the
                    // envelope names a live frame.
                    let status = unsafe {
                        let run: extern "C" fn(*const i64, i64) -> i64 = std::mem::transmute(code);
                        run(envelope.as_ptr(), services)
                    };
                    (status, *std::hint::black_box(&words))
                })
                .expect("spawns")
                .join()
                .expect("runs");
            let (status, words) = words;
            let word = |offset: i32| words[offset as usize / 8];
            (status, word(layout.trap), word(layout.result))
        }
    }

    /// `first(count, x, y)` by its definition, without the calls.
    fn first_by_definition(count: i64, x: i64, y: i64) -> i64 {
        let sum = x.wrapping_add(y.wrapping_mul(2));
        if count == 0 {
            sum
        } else {
            second_by_definition(count - 1, sum)
        }
    }

    /// `second(count, x)`: two turns add 11 to `x`.
    fn second_by_definition(count: i64, x: i64) -> i64 {
        x.wrapping_add(11 * ((count + 1) / 2))
    }

    /// Durable invariant (Architect evt_1da8ndyj6k3gw). MEASURED: two units
    /// that tail-call each other, with two and three inputs and with trap and
    /// result words at different offsets, become one loop; from either entry it
    /// returns the word the calls would, at counts up to a million, on a
    /// 256 KiB stack. CLAIMED: a cycle runs in constant stack and each entry
    /// answers in its own layout. THE GAP: hand-built units; the native rows
    /// run generated ones.
    #[test]
    fn two_units_that_tail_call_each_other_run_as_one_loop() {
        let mut units = units(Shape::Cycle);
        assert_eq!(units.verdicts(units.first), [None]);
        assert_eq!(units.verdicts(units.second), [None]);
        assert!(units.define(), "the two units are not on a cycle");
        for count in [0, 1, 2, 3, 1_000_000, 1_000_001] {
            assert_eq!(
                units.run(units.first, &first_layout(), &[count, 3, 4]),
                (0, 0, first_by_definition(count, 3, 4)),
                "first, count {count}"
            );
            assert_eq!(
                units.run(units.second, &second_layout(), &[count, 3]),
                (0, 0, second_by_definition(count, 3)),
                "second, count {count}"
            );
        }
    }

    /// Durable invariant (Architect evt_5x9en5df2hn2s). MEASURED: with a helper
    /// that renames the last input at every turn but a loop's first, either entry
    /// returns what the definitions give with the same renaming; the last input
    /// is the third of `first` and the second of `second`. With one that refuses
    /// at the second turn, a loop that gets there returns -1. CLAIMED: each
    /// member's turn releases for that member's inputs, before its body runs.
    /// THE GAP: hand-built units, and a stand-in for the helper.
    #[test]
    fn each_turn_releases_for_the_member_it_runs() {
        let by_definition = |mut first: bool, mut count: i64, mut x: i64, mut y: i64| loop {
            let sum = if first { x + 2 * y } else { x };
            if count == 0 {
                return sum;
            }
            (count, x, y) = if first {
                (count - 1, sum + 1, 0)
            } else {
                (count - 1, sum + 1, 5 + 1)
            };
            first = !first;
        };
        let mut units = units_with(Shape::Cycle, Does::Renames);
        assert!(units.define(), "the two units are not on a cycle");
        for count in [0, 1, 2, 3, 1000] {
            assert_eq!(
                units.run(units.first, &first_layout(), &[count, 3, 4]),
                (0, 0, by_definition(true, count, 3, 4)),
                "first, count {count}"
            );
            assert_eq!(
                units.run(units.second, &second_layout(), &[count, 3]),
                (0, 0, by_definition(false, count, 3, 0)),
                "second, count {count}"
            );
        }
        let mut units = units_with(Shape::Cycle, Does::Refuses);
        assert!(units.define(), "the two units are not on a cycle");
        assert_eq!(
            units.run(units.first, &first_layout(), &[0, 3, 4]),
            (0, 0, 11)
        );
        assert_eq!(units.run(units.first, &first_layout(), &[1, 3, 4]).0, -1);
    }

    /// Durable invariant (Architect evt_1da8ndyj6k3gw). MEASURED: `second`
    /// adds its Control slot, which holds `first`'s third input when `first`
    /// hands over, and returns the word it returns when called. CLAIMED: a
    /// member starts with its own slots cleared, whatever the one before it
    /// left there. THE GAP: one slot of one member.
    #[test]
    fn a_member_starts_with_its_own_slots_cleared() {
        let mut units = units(Shape::SecondReadsControl);
        assert!(units.define(), "the two units are not on a cycle");
        for count in [1, 3, 5] {
            assert_eq!(
                units.run(units.first, &first_layout(), &[count, 3, 4]),
                (0, 0, first_by_definition(count, 3, 4)),
                "count {count}"
            );
        }
    }

    /// Durable invariant (Architect evt_1da8ndyj6k3gw). MEASURED: when `second`
    /// traps, or returns a nonzero status, on a later turn, a caller of either
    /// entry finds the trap word in that entry's trap slot, or gets the status.
    /// CLAIMED: the loop loses neither outcome. THE GAP: the result word after
    /// a trap is not read by any caller, and not asserted.
    #[test]
    fn a_trap_or_a_failure_of_a_later_member_reaches_the_entry() {
        let mut units = units(Shape::Cycle);
        assert!(units.define(), "the two units are not on a cycle");
        for (last, expected) in [(TRAPS, (0, TRAP_WORD)), (FAILS, (FAILED_STATUS, 0))] {
            let observe = |(status, trap, _): (i64, i64, i64)| (status, trap);
            let from_first = units.run(units.first, &first_layout(), &[1, last - 8, 4]);
            assert_eq!(observe(from_first), expected, "first, last word {last}");
            let from_second = units.run(units.second, &second_layout(), &[2, last - 11]);
            assert_eq!(observe(from_second), expected, "second, last word {last}");
        }
    }

    /// Durable invariant (Architect evt_1da8ndyj6k3gw). MEASURED: `first` adds
    /// one to `second`'s result on every fourth count, so that call stays while
    /// its other call becomes a turn, and the word counts every addition.
    /// CLAIMED: a call with work left after it enters the loop anew and
    /// returns to that work. THE GAP: a used result stands for a bracket's
    /// release and a control-stack check.
    #[test]
    fn a_call_with_work_left_after_it_enters_the_loop_again() {
        let mut units = units(Shape::FirstUsesTheResult);
        let kept = "an exit does something other than pass the outcome through";
        assert_eq!(
            units.verdicts(units.first),
            [Some(kept.to_string()), None],
            "one call uses the result and the other passes it on"
        );
        assert!(units.define(), "the two units are not on a cycle");
        for count in [3, 4, 40, 41] {
            // `first` runs at every second count below its own.
            let kept = (1..=count).filter(|at| (count - at) % 2 == 0 && at % 4 == 0);
            assert_eq!(
                units.run(units.first, &first_layout(), &[count, 3, 4]),
                (0, 0, first_by_definition(count, 3, 4) + kept.count() as i64),
                "count {count}"
            );
        }
    }

    /// Durable invariant (Architect evt_1da8ndyj6k3gw). MEASURED: `first`'s
    /// call stays a call, for the reason given, when it stores its envelope or
    /// the address of its slots in a node, or passes that address on; and no
    /// loop is made. CLAIMED: a unit whose incoming frame could be read after
    /// the next member overwrites it is not on a cycle. THE GAP: the two frame
    /// addresses of a prologue; a pointer in an input word is an input.
    #[test]
    fn a_unit_that_keeps_its_incoming_frame_stays_off_the_cycle() {
        for (shape, reason) in [
            (Shape::FirstStoresItsEnvelope, "a node scalar"),
            (Shape::FirstStoresItsSlots, "a node scalar"),
            (Shape::FirstPassesItsSlots, "an argument"),
        ] {
            let mut units = units(shape);
            let verdicts = units.verdicts(units.first);
            let [Some(kept)] = verdicts.as_slice() else {
                panic!("{shape:?}: the call is not kept: {verdicts:?}")
            };
            assert!(
                kept.starts_with(reason) && kept.ends_with("points into the incoming frame"),
                "{shape:?} was kept for another reason: {kept}"
            );
            assert!(!units.define(), "{shape:?}: the units became a loop");
        }
    }
}
