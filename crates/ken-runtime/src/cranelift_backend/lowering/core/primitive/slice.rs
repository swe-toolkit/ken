//! `bytes_slice` on operands the compiler does not know
//! (RT-NATIVE-BYTES-SLICE-RUNTIME-SPAN, Architect evt_ymx2ekfc3y7m).
//!
//! A slice is a copy. The octets of a response or an argument are host memory,
//! which no node can name, and a loop's release accepts no two nodes on one
//! span. So nothing has to keep the source alive once the slice exists.

use super::text::TextSource;
use super::*;
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::Value;

/// An exact Int: its Small or Big tag, and the payload that tag gives a meaning.
#[derive(Clone, Copy)]
struct SliceBound {
    tag: Value,
    payload: Value,
}

impl<'a> Lowering<'a> {
    pub(super) fn lower_dynamic_bytes_slice(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        seat: StaticOriginId,
        args: &[LoweringOperand],
        partiality: &RuntimePartiality,
    ) -> Result<CarriedBoundaryWord, CraneliftBackendError> {
        let RuntimePartiality::SafeOption { none, some, .. } = partiality else {
            return Err(unsupported(
                LoweringCause::Fragment,
                "PrimitiveCall",
                "bytes_slice requires safe Option result metadata",
            ));
        };
        // The checked call names its constructors; the fixed roles must be
        // those same ones before their identities can stand for them.
        if [none, some] != [&self.process_symbols.option_none, &self.process_symbols.option_some] {
            return Err(unsupported(
                LoweringCause::PlannerInvariant,
                "PrimitiveCall",
                "bytes_slice's checked result constructors are not the planned ones",
            ));
        }
        let [bytes, start, length] = args else {
            return Err(unsupported(
                LoweringCause::PlannerInvariant,
                "PrimitiveCall",
                "bytes_slice requires exactly three operands",
            ));
        };
        let source = match bytes {
            LoweringOperand::Specialized(Lowered::Bytes(bytes)) => {
                let (data, len) = self.constant_text(builder, bytes)?;
                TextSource::Span { data, len }
            }
            bytes => Self::run_time_bytes(
                builder,
                bytes,
                "bytes_slice requires an ordinary bytes value",
                "bytes_slice only supports Bytes arguments in native lowering",
            )?,
        };
        let start = self.slice_bound(builder, start)?;
        let length = self.slice_bound(builder, length)?;
        let [none_node, some_node] = self.sliced_constructors(seat)?;

        let (_, size) = self.view_text(builder, source)?;
        let inside = Self::emit_slice_is_inside(builder, start, length, size);
        let (start, length) = (start.payload, length.payload);
        let found = builder.create_block();
        let absent = builder.create_block();
        let done = builder.create_block();
        builder.append_block_param(done, types::I64);
        builder.ins().brif(inside, found, &[], absent, &[]);

        builder.switch_to_block(absent);
        let answer = self.emit_bytes_list_node(builder, none_node, &[])?;
        builder.ins().jump(done, &[answer.word.into()]);

        builder.switch_to_block(found);
        let (tag, class) = Self::carrier_handle_disposition(&Lowered::Bytes(Vec::new()))?;
        let slice = self.emit_carrier_bytes_claim(builder, tag, class, length)?;
        // Viewed again, because the claim may end the first view.
        let (data, _) = self.view_text(builder, source)?;
        let from = builder.ins().iadd(data, start);
        self.emit_carrier_bytes_copy(builder, slice, from, length, None)?;
        let answer = self.emit_bytes_list_node(builder, some_node, &[slice])?;
        builder.ins().jump(done, &[answer.word.into()]);

        builder.switch_to_block(done);
        Ok(CarriedBoundaryWord { word: builder.block_params(done)[0] })
    }

    /// Whether `start..start + length` lies in a source of `size` octets.
    ///
    /// An Int is Small exactly when it fits `i64`, so a Big bound is negative or
    /// above every size; its payload is a slot number and must not be compared.
    /// A negative Small bound is above every size when read as unsigned. The
    /// room is subtracted rather than the end added, so nothing wraps when
    /// `start` is inside.
    fn emit_slice_is_inside(
        builder: &mut FunctionBuilder<'_>,
        start: SliceBound,
        length: SliceBound,
        size: Value,
    ) -> Value {
        let small = crate::NATIVE_INT_SMALL_TAG_V1 as i64;
        let start_is_small = builder.ins().icmp_imm(IntCC::Equal, start.tag, small);
        let length_is_small = builder.ins().icmp_imm(IntCC::Equal, length.tag, small);
        let start_fits =
            builder.ins().icmp(IntCC::UnsignedLessThanOrEqual, start.payload, size);
        let room = builder.ins().isub(size, start.payload);
        let length_fits =
            builder.ins().icmp(IntCC::UnsignedLessThanOrEqual, length.payload, room);
        let small = builder.ins().band(start_is_small, length_is_small);
        let fits = builder.ins().band(start_fits, length_fits);
        builder.ins().band(small, fits)
    }

    fn slice_bound(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        operand: &LoweringOperand,
    ) -> Result<SliceBound, CraneliftBackendError> {
        let bound = match operand {
            LoweringOperand::Carried(word) => self.decode_carried_int_operand(builder, *word)?,
            LoweringOperand::Specialized(bound) => bound.clone(),
            LoweringOperand::Residual(_) => {
                return Err(CraneliftBackendError::ResidualRepresentationRequired {
                    site: "bytes_slice requires ordinary bounds",
                });
            }
        };
        let Lowered::Int { value: payload, known } = bound else {
            return Err(unsupported(
                LoweringCause::Fragment,
                "PrimitiveCall",
                "bytes_slice only supports Int bounds in native lowering",
            ));
        };
        let tag = self.native_int_tag(builder, payload, known)?;
        Ok(SliceBound { tag, payload })
    }

    /// The planned `[None, Some]` nodes of one `bytes_slice` seat.
    fn sliced_constructors(
        &self,
        seat: StaticOriginId,
    ) -> Result<[(AggregateOccurrenceId, u64); 2], CraneliftBackendError> {
        let mismatch = || {
            unsupported(
                LoweringCause::PlannerInvariant,
                "PrimitiveCall",
                "bytes_slice requires planned None and Some Bytes",
            )
        };
        let owner = self.defining_emission_owner.ok_or_else(mismatch)?;
        let root = SynthesizedAggregatePath::root(SynthesizedAggregateRoot::PrimitiveResult);
        let [none, some] =
            [Role::OptionNone, Role::OptionSome].map(SynthesizedConstructorRole::Fixed);
        let plan = &self.static_transition_plan;
        let (none_path, some_path) = (root.alternative(0), root.alternative(1));
        if plan.synthesized_dynamic_alternatives(seat, &root)? != [none, some]
            || plan.synthesized_aggregate_children(owner, seat, &some_path, some)?
                != [SynthesizedAggregateNode::HostResponseReferent { class: BoundaryClass::Bytes }]
        {
            return Err(mismatch());
        }
        let node = |path: &SynthesizedAggregatePath, constructor, role| {
            Ok::<_, CraneliftBackendError>((
                plan.synthesized_aggregate_occurrence(owner, seat, path, constructor)?,
                self.synthesized_fixed_identity(role)?.tag_abi_word()?,
            ))
        };
        Ok([
            node(&none_path, none, Role::OptionNone)?,
            node(&some_path, some, Role::OptionSome)?,
        ])
    }
}
