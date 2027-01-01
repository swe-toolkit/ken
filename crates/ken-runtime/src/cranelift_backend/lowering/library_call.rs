//! The caller's side of `library_export`: a call of a function that another object
//! defines (`spec/40-runtime/49-library-artifact-contract.md` section 4).
//!
//! Each imported function gets one Local helper, `(services, w0_1, w1_1, .., w0_n,
//! w1_n, result) -> status`. It puts the carriers into memory of its own and calls
//! the Global name. A generated unit passes words, as to any other helper, and
//! needs no slot of a new kind.

use std::collections::BTreeMap;

use cranelift_codegen::ir::{
    types, AbiParam, FuncRef, Function, InstBuilder, StackSlotData, StackSlotKind,
};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_module::{FuncId, Linkage, Module};

use super::{
    backend_module, unsupported, CraneliftBackendError, Lowered, Lowering, LoweringCause,
    LoweringOperand, StaticOriginId,
};
use crate::cranelift_backend::surface::define_native_function;
use crate::{LibraryCarrier, LibraryExportShape, LibraryFunctions, LibraryType};

const CARRIER_BYTES: i32 = 16;
const CARRIER_WORD1: i32 = 8;

/// The helper of one imported function. `Ref` as for the other helpers: a
/// `FuncId` in the module, a `FuncRef` in one function of it.
#[derive(Clone)]
pub(super) struct LibraryCall<Ref> {
    helper: Ref,
    shape: LibraryExportShape,
}

pub(super) type LibraryCalls<Ref> = BTreeMap<String, LibraryCall<Ref>>;

/// Declares and defines the helpers. Without an imported function the module stays
/// as it is.
pub(super) fn define_library_calls<M: Module>(
    module: &mut M,
    functions: &LibraryFunctions,
) -> Result<LibraryCalls<FuncId>, CraneliftBackendError> {
    let mut calls = LibraryCalls::new();
    for (index, (name, shape)) in functions.iter().enumerate() {
        let helper = define_library_call(module, index, name, shape)?;
        let shape = shape.clone();
        calls.insert(name.clone(), LibraryCall { helper, shape });
    }
    Ok(calls)
}

pub(super) fn declare_library_calls_in_func<M: Module>(
    calls: &LibraryCalls<FuncId>,
    module: &mut M,
    func: &mut Function,
) -> LibraryCalls<FuncRef> {
    let mut declare = |call: &LibraryCall<FuncId>| LibraryCall {
        helper: module.declare_func_in_func(call.helper, func),
        shape: call.shape.clone(),
    };
    calls
        .iter()
        .map(|(name, call)| (name.clone(), declare(call)))
        .collect()
}

fn define_library_call<M: Module>(
    module: &mut M,
    index: usize,
    name: &str,
    shape: &LibraryExportShape,
) -> Result<FuncId, CraneliftBackendError> {
    let failed = |error: cranelift_module::ModuleError| {
        backend_module(LoweringCause::Backend, error.to_string())
    };
    let bytes = super::library_export::argument_count(shape)?
        .checked_mul(CARRIER_BYTES as u32)
        .filter(|bytes| i32::try_from(*bytes).is_ok())
        .ok_or_else(|| {
            unsupported(
                LoweringCause::Capacity,
                "LibraryCall",
                "an argument lies beyond the addressable range",
            )
        })?;
    let pointer = module.target_config().pointer_type();
    let mut signature = module.make_signature();
    signature.params.extend([AbiParam::new(pointer); 3]);
    signature.returns.push(AbiParam::new(types::I64));
    let import = module
        .declare_function(name, Linkage::Import, &signature)
        .map_err(failed)?;

    let mut signature = module.make_signature();
    signature.params.push(AbiParam::new(pointer));
    let words = 2 * shape.arguments.len();
    signature
        .params
        .extend(std::iter::repeat_n(AbiParam::new(types::I64), words));
    signature.params.push(AbiParam::new(pointer));
    signature.returns.push(AbiParam::new(types::I64));
    let helper = module
        .declare_function(
            &format!("ken_library_call_{index}_local"),
            Linkage::Local,
            &signature,
        )
        .map_err(failed)?;

    let mut context = module.make_context();
    context.func.signature = signature;
    let import = module.declare_func_in_func(import, &mut context.func);
    let mut builder_context = FunctionBuilderContext::new();
    let mut builder = FunctionBuilder::new(&mut context.func, &mut builder_context);
    let entry = builder.create_block();
    builder.append_block_params_for_function_params(entry);
    builder.switch_to_block(entry);
    let parameters = builder.block_params(entry).to_vec();
    let [services, words @ .., result] = &parameters[..] else {
        return Err(backend_module(
            LoweringCause::PlannerInvariant,
            "a library call has neither services nor a result".to_string(),
        ));
    };
    let carriers =
        builder.create_sized_stack_slot(StackSlotData::new(StackSlotKind::ExplicitSlot, bytes, 3));
    for (at, word) in (0..).step_by(CARRIER_WORD1 as usize).zip(words) {
        builder.ins().stack_store(*word, carriers, at);
    }
    let carriers = builder.ins().stack_addr(pointer, carriers, 0);
    let call = builder.ins().call(import, &[*services, carriers, *result]);
    let status = builder.inst_results(call)[0];
    builder.ins().return_(&[status]);
    builder.seal_all_blocks();
    builder.finalize();
    define_native_function(module, helper, &mut context)?;
    Ok(helper)
}

impl Lowering<'_> {
    /// The answer of the library function `name`, or `None` if no library gives it.
    /// `origin` is the call's own; argument *i* is its child *i*.
    pub(super) fn lower_library_call(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        origin: StaticOriginId,
        name: &str,
        operands: &[LoweringOperand],
    ) -> Result<Option<LoweringOperand>, CraneliftBackendError> {
        let Some(call) = self.function_local.library_calls.get(name).cloned() else {
            return Ok(None);
        };
        if operands.len() != call.shape.arguments.len() {
            return Err(unsupported(
                LoweringCause::PlannerInvariant,
                "LibraryCall",
                format!(
                    "{name} takes {} arguments, but the call provides {}",
                    call.shape.arguments.len(),
                    operands.len()
                ),
            ));
        }
        let services = self.function_local.services_pointer.ok_or_else(|| {
            unsupported(
                LoweringCause::PlannerInvariant,
                "LibraryCall",
                "a library call has no activation services",
            )
        })?;
        let mut arguments = vec![services];
        for (position, (operand, ty)) in operands.iter().zip(&call.shape.arguments).enumerate() {
            let origin = self
                .static_transition_plan
                .child_static_origin(origin, position)?;
            arguments.extend(self.library_carrier(builder, origin, operand, ty)?);
        }
        let output = self
            .function_local
            .scratch
            .begin_decode(builder, CARRIER_BYTES as u32);
        let pointer = builder.func.dfg.value_type(services);
        arguments.push(builder.ins().stack_addr(pointer, output, 0));
        let status = builder.ins().call(call.helper, &arguments);
        let status = builder.inst_results(status)[0];
        // A division by zero inside the library function keeps its cause.
        Self::require_ok_or_pass(builder, status, &[ken_host::DIVISION_BY_ZERO_STATUS_V1]);
        let word0 = builder.ins().stack_load(types::I64, output, 0);
        let word1 = builder.ins().stack_load(types::I64, output, CARRIER_WORD1);
        self.function_local.scratch.end(output);
        let carrier = call.shape.result.carrier;
        Ok(Some(self.checked_carrier(builder, word0, word1, carrier)))
    }

    /// The two words of the operand that is evaluated at `origin`.
    fn library_carrier(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        origin: StaticOriginId,
        operand: &LoweringOperand,
        ty: &LibraryType,
    ) -> Result<[cranelift_codegen::ir::Value; 2], CraneliftBackendError> {
        let value = match operand {
            LoweringOperand::Carried(word) => {
                return self.carrier_of_word(builder, *word, ty.carrier);
            }
            LoweringOperand::Specialized(value) => value,
            LoweringOperand::Residual(_) => {
                return Err(CraneliftBackendError::ResidualRepresentationRequired {
                    site: "a library call requires an ordinary value",
                });
            }
        };
        match (ty.carrier, value) {
            (LibraryCarrier::Int, Lowered::Int { value, known }) => {
                Ok([self.native_int_tag(builder, *value, *known)?, *value])
            }
            (LibraryCarrier::Bool, Lowered::Bool { value, .. }) => {
                Ok([*value, builder.ins().iconst(types::I64, 0)])
            }
            (LibraryCarrier::Word, value) => {
                let word = self.transfer_into_carrier(builder, origin, value)?;
                self.carrier_of_word(builder, word, ty.carrier)
            }
            _ => Err(unsupported(
                LoweringCause::Fragment,
                "LibraryCall",
                format!("an argument is not lowered as {}", ty.name),
            )),
        }
    }
}
