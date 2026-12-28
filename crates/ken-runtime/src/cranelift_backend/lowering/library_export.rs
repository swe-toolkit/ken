//! The C boundary of one library export
//! (`spec/40-runtime/49-library-artifact-contract.md` section 4).
//!
//! Two functions. The Global one has the signature of the contract. It writes
//! both carrier pointers into a record on its stack and calls the Local one, the
//! module's root adapter, whose parameters are a frame and the services like
//! those of every generated function: the checks of finished code rely on that
//! order.

use cranelift_codegen::ir::{
    types, AbiParam, InstBuilder, MemFlags, StackSlotData, StackSlotKind, Value,
};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_module::{FuncId, Linkage, Module};

use super::{
    backend_module, unsupported, BoundaryTag, CarriedBoundaryWord, CraneliftBackendError, Lowered,
    Lowering, LoweringCause, LoweringOperand, NativeScalarPairV1, ScalarMergeKind,
};
use crate::{LibraryCarrier, LibraryExportShape};

const INGRESS_ARGUMENTS: i32 = 0;
const INGRESS_RESULT: i32 = 8;
const INGRESS_BYTES: u32 = 16;
const CARRIER_BYTES: usize = 16;
const CARRIER_WORD1: i32 = 8;

pub(in crate::cranelift_backend) fn argument_count(
    shape: &LibraryExportShape,
) -> Result<u32, CraneliftBackendError> {
    u32::try_from(shape.arguments.len()).map_err(|_| {
        unsupported(
            LoweringCause::Capacity,
            "LibraryExport",
            "too many arguments",
        )
    })
}

/// The two carrier pointers of the caller.
pub(super) struct LibraryIngress {
    pub(super) arguments: Value,
    pub(super) result: Value,
}

pub(super) fn load_ingress(
    builder: &mut FunctionBuilder<'_>,
    pointer: types::Type,
    record: Value,
) -> LibraryIngress {
    let mut load = |offset| {
        let address = builder
            .ins()
            .load(pointer, MemFlags::trusted(), record, offset);
        Lowering::require_nonzero(builder, address);
        address
    };
    LibraryIngress {
        arguments: load(INGRESS_ARGUMENTS),
        result: load(INGRESS_RESULT),
    }
}

impl Lowering<'_> {
    /// Every argument is read here, before anything is written: the caller may
    /// give one carrier as an argument and as the result.
    pub(super) fn library_arguments(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        arguments: Value,
        shape: &LibraryExportShape,
    ) -> Result<Vec<LoweringOperand>, CraneliftBackendError> {
        let mut inputs = Vec::with_capacity(shape.arguments.len());
        for (index, ty) in shape.arguments.iter().enumerate() {
            let at = i32::try_from(index * CARRIER_BYTES)
                .ok()
                .filter(|at| at.checked_add(CARRIER_WORD1).is_some())
                .ok_or_else(|| {
                    unsupported(
                        LoweringCause::Capacity,
                        "LibraryExport",
                        "an argument lies beyond the addressable range",
                    )
                })?;
            let word0 = builder
                .ins()
                .load(types::I64, MemFlags::trusted(), arguments, at);
            let word1 = builder.ins().load(
                types::I64,
                MemFlags::trusted(),
                arguments,
                at + CARRIER_WORD1,
            );
            inputs.push(self.checked_carrier(builder, word0, word1, ty.carrier));
        }
        Ok(inputs)
    }

    /// The value of a carrier that code of another object wrote. A form that the
    /// contract does not know traps, that of a boundary word where the value is read:
    /// each side reads every form that its own units hand to each other.
    pub(super) fn checked_carrier(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        word0: Value,
        word1: Value,
        carrier: LibraryCarrier,
    ) -> LoweringOperand {
        LoweringOperand::Specialized(match carrier {
            LibraryCarrier::Int => {
                Self::require_one_of_i64(
                    builder,
                    word0,
                    &[
                        crate::NATIVE_INT_SMALL_TAG_V1 as i64,
                        crate::NATIVE_INT_BIG_TAG_V1 as i64,
                    ],
                );
                self.lowered_from_scalar_pair(
                    ScalarMergeKind::Int,
                    NativeScalarPairV1 {
                        tag: word0,
                        payload: word1,
                    },
                )
            }
            LibraryCarrier::Bool => {
                Self::require_one_of_i64(builder, word0, &[0, 1]);
                Self::require_i64(builder, word1, 0);
                Lowered::Bool {
                    value: word0,
                    known: None,
                }
            }
            LibraryCarrier::Word => {
                Self::require_i64(builder, word1, 0);
                return LoweringOperand::Carried(CarriedBoundaryWord { word: word0 });
            }
        })
    }

    /// The carrier of the value that a boundary word holds.
    pub(super) fn carrier_of_word(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        word: CarriedBoundaryWord,
        carrier: LibraryCarrier,
    ) -> Result<[Value; 2], CraneliftBackendError> {
        Ok(match carrier {
            LibraryCarrier::Int => {
                let Lowered::Int { value, known } =
                    self.decode_carried_int_operand(builder, word)?
                else {
                    return Err(backend_module(
                        LoweringCause::PlannerInvariant,
                        "a decoded Int is not an Int".to_string(),
                    ));
                };
                [self.native_int_tag(builder, value, known)?, value]
            }
            LibraryCarrier::Bool => {
                let tag = builder
                    .ins()
                    .band_imm(word.word, crate::boundary_value::BOUNDARY_TAG_MASK as i64);
                Self::require_i64(builder, tag, BoundaryTag::ImmediateBool as i64);
                let value = self.emit_carrier_scalar(builder, word)?;
                [value, builder.ins().iconst(types::I64, 0)]
            }
            LibraryCarrier::Word => [word.word, builder.ins().iconst(types::I64, 0)],
        })
    }

    /// No path returns status 0 without both stores.
    pub(super) fn store_library_result(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        word: CarriedBoundaryWord,
        carrier: LibraryCarrier,
        target: Value,
    ) -> Result<(), CraneliftBackendError> {
        let [word0, word1] = self.carrier_of_word(builder, word, carrier)?;
        builder.ins().store(MemFlags::trusted(), word0, target, 0);
        builder
            .ins()
            .store(MemFlags::trusted(), word1, target, CARRIER_WORD1);
        Ok(())
    }
}

/// Define `name`, the only Global function of a library object:
/// `(services, args, result) -> status`.
pub(in crate::cranelift_backend) fn define_library_entry<M: Module>(
    module: &mut M,
    name: &str,
    inner: FuncId,
) -> Result<(), CraneliftBackendError> {
    let failed = |error: cranelift_module::ModuleError| {
        backend_module(LoweringCause::Backend, error.to_string())
    };
    let pointer = module.target_config().pointer_type();
    let mut signature = module.make_signature();
    signature.params.extend([AbiParam::new(pointer); 3]);
    signature.returns.push(AbiParam::new(types::I64));
    let id = module
        .declare_function(name, Linkage::Export, &signature)
        .map_err(failed)?;
    let mut context = module.make_context();
    context.func.signature = signature;
    let callee = module.declare_func_in_func(inner, &mut context.func);
    let mut builder_context = FunctionBuilderContext::new();
    let mut builder = FunctionBuilder::new(&mut context.func, &mut builder_context);
    let entry = builder.create_block();
    builder.append_block_params_for_function_params(entry);
    builder.switch_to_block(entry);
    let [services, arguments, result] = *builder.block_params(entry) else {
        return Err(backend_module(
            LoweringCause::PlannerInvariant,
            "a library entry has not three parameters".to_string(),
        ));
    };
    let record = builder.create_sized_stack_slot(StackSlotData::new(
        StackSlotKind::ExplicitSlot,
        INGRESS_BYTES,
        3,
    ));
    builder
        .ins()
        .stack_store(arguments, record, INGRESS_ARGUMENTS);
    builder.ins().stack_store(result, record, INGRESS_RESULT);
    let record = builder.ins().stack_addr(pointer, record, 0);
    let call = builder.ins().call(callee, &[record, services]);
    let status = builder.inst_results(call)[0];
    builder.ins().return_(&[status]);
    builder.seal_all_blocks();
    builder.finalize();
    module.define_function(id, &mut context).map_err(failed)
}
