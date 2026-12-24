//! Text made at run time: `string_to_list_char`, `list_char_to_string` and
//! `bytes_decode` on operands the compiler does not know.
//!
//! A `Char` is carried as its Unicode scalar. A `String` node holds NFC UTF-8,
//! and no other bytes ever reach a node of that class: unnormalized text stays
//! in a scratch `Bytes` node that no program value names.

use super::*;
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::Value;

/// Declare the one support function text lowering calls:
/// `ken_text_v1_nfc(input, len, output, capacity) -> i64`.
pub(in crate::cranelift_backend::lowering::core) fn declare_text_nfc<M: Module>(
    module: &mut M,
) -> Result<FuncId, CraneliftBackendError> {
    let pointer = module.target_config().pointer_type();
    let mut signature = module.make_signature();
    signature
        .params
        .extend([pointer, types::I64, pointer, types::I64].map(AbiParam::new));
    signature.returns.push(AbiParam::new(types::I64));
    module
        .declare_function("ken_text_v1_nfc", Linkage::Import, &signature)
        .map_err(|err| backend_module(LoweringCause::Backend, err.to_string()))
}

/// A byte source that outlives a claim. A carried word is viewed again after
/// one. No claim moves a published table today (`BoundaryRegion::reserve` says
/// why), so this keeps the code correct if one ever does; no test can show it.
#[derive(Clone, Copy)]
pub(super) enum TextSource {
    Carried(CarriedBoundaryWord),
    /// Host or process-input memory, which no claim moves.
    Span { data: Value, len: Value },
}

impl<'a> Lowering<'a> {
    fn require_equal(builder: &mut FunctionBuilder<'_>, left: Value, right: Value) {
        let same = builder.ins().icmp(IntCC::Equal, left, right);
        let same = builder.ins().uextend(types::I64, same);
        Self::require_i64(builder, same, 1);
    }

    /// Fail closed unless `value` is a Unicode scalar: at most U+10FFFF and not
    /// a surrogate.
    fn require_scalar(builder: &mut FunctionBuilder<'_>, value: Value) {
        let low = builder.ins().icmp_imm(IntCC::UnsignedLessThan, value, 0xd800);
        let from_high = builder.ins().iadd_imm(value, -0xe000);
        let high = builder
            .ins()
            .icmp_imm(IntCC::UnsignedLessThan, from_high, 0x11_0000 - 0xe000);
        let scalar = builder.ins().bor(low, high);
        let scalar = builder.ins().uextend(types::I64, scalar);
        Self::require_i64(builder, scalar, 1);
    }

    /// The UTF-8 length of a checked scalar.
    fn scalar_width(builder: &mut FunctionBuilder<'_>, value: Value) -> Value {
        let mut width = builder.ins().iconst(types::I64, 1);
        for bound in [0x80, 0x800, 0x1_0000] {
            let wider = builder
                .ins()
                .icmp_imm(IntCC::UnsignedGreaterThanOrEqual, value, bound);
            let wider = builder.ins().uextend(types::I64, wider);
            width = builder.ins().iadd(width, wider);
        }
        width
    }

    /// Write a checked scalar as UTF-8 at `offset` and return the next offset.
    fn store_scalar_utf8(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        word: CarriedBoundaryWord,
        offset: Value,
        value: Value,
    ) -> Result<Value, CraneliftBackendError> {
        let done = builder.create_block();
        builder.append_block_param(done, types::I64);
        for (width, bound, lead) in [
            (1_i64, Some(0x80), 0_i64),
            (2, Some(0x800), 0xc0),
            (3, Some(0x1_0000), 0xe0),
            (4, None, 0xf0),
        ] {
            let wider = bound.map(|bound| {
                let this = builder.create_block();
                let wider = builder.create_block();
                let fits = builder.ins().icmp_imm(IntCC::UnsignedLessThan, value, bound);
                builder.ins().brif(fits, this, &[], wider, &[]);
                builder.switch_to_block(this);
                wider
            });
            for position in 0..width {
                let shifted = builder.ins().ushr_imm(value, 6 * (width - 1 - position));
                let byte = if position == 0 {
                    builder.ins().bor_imm(shifted, lead)
                } else {
                    let low = builder.ins().band_imm(shifted, 0x3f);
                    builder.ins().bor_imm(low, 0x80)
                };
                let at = builder.ins().iadd_imm(offset, position);
                self.store_text_byte(builder, word, at, byte)?;
            }
            let next = builder.ins().iadd_imm(offset, width);
            builder.ins().jump(done, &[next.into()]);
            if let Some(wider) = wider {
                builder.switch_to_block(wider);
            }
        }
        builder.switch_to_block(done);
        Ok(builder.block_params(done)[0])
    }

    pub(super) fn store_text_byte(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        word: CarriedBoundaryWord,
        at: Value,
        byte: Value,
    ) -> Result<(), CraneliftBackendError> {
        let refs = self.carrier_refs()?;
        let arena = self.carrier_arena()?;
        let write = builder
            .ins()
            .call(refs.store_byte, &[arena, word.word, at, byte]);
        Self::require_i64(builder, builder.inst_results(write)[0], BOUNDARY_OK);
        Ok(())
    }

    /// The scalar at the head of a run-time `List Char` node. A scalar always
    /// fits an immediate, so a boxed head is never decoded.
    fn carried_char_head(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        node: CarriedBoundaryWord,
    ) -> Result<Value, CraneliftBackendError> {
        let head = self.emit_carrier_field(builder, node, 0)?;
        let tag = builder
            .ins()
            .band_imm(head.word, crate::boundary_value::BOUNDARY_TAG_MASK as i64);
        Self::require_i64(builder, tag, BoundaryTag::ImmediateInt as i64);
        let value = self.emit_carrier_scalar(builder, head)?;
        Self::require_scalar(builder, value);
        Ok(value)
    }

    pub(super) fn view_text(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        source: TextSource,
    ) -> Result<(Value, Value), CraneliftBackendError> {
        match source {
            TextSource::Span { data, len } => Ok((data, len)),
            TextSource::Carried(word) => {
                let (data, len, outcome) = self.view_carried_bytes_word(builder, word)?;
                Self::require_i64(builder, outcome, 0);
                Ok((data, len))
            }
        }
    }

    fn call_text_nfc(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        arguments: [Value; 4],
    ) -> Result<Value, CraneliftBackendError> {
        let nfc = self.function_local.text_nfc.ok_or_else(|| {
            unsupported(
                LoweringCause::PlannerInvariant,
                "PrimitiveCall",
                "run-time text has no normalizer import",
            )
        })?;
        let call = builder.ins().call(nfc, &arguments);
        Ok(builder.inst_results(call)[0])
    }

    /// The NFC length of `source`, or the normalizer's negative refusal.
    fn emit_nfc_length(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        source: TextSource,
    ) -> Result<Value, CraneliftBackendError> {
        let (data, len) = self.view_text(builder, source)?;
        let pointer = builder.func.dfg.value_type(data);
        let nowhere = builder.ins().iconst(pointer, 0);
        let nothing = builder.ins().iconst(types::I64, 0);
        self.call_text_nfc(builder, [data, len, nowhere, nothing])
    }

    /// A fresh `String` of `length` NFC bytes, `source`'s measured length.
    fn emit_nfc_string(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        source: TextSource,
        length: Value,
    ) -> Result<CarriedBoundaryWord, CraneliftBackendError> {
        let negative = builder.ins().icmp_imm(IntCC::SignedLessThan, length, 0);
        let negative = builder.ins().uextend(types::I64, negative);
        Self::require_i64(builder, negative, 0);
        let (tag, class) = Self::carrier_handle_disposition(&Lowered::String(String::new()))?;
        let string = self.emit_carrier_bytes_claim(builder, tag, class, length)?;
        // Both views are taken after the claim, and nothing is claimed between
        // them and the write.
        let (data, len) = self.view_text(builder, source)?;
        let (output, capacity) = self.view_text(builder, TextSource::Carried(string))?;
        let wrote = self.call_text_nfc(builder, [data, len, output, capacity])?;
        Self::require_equal(builder, wrote, length);
        Ok(string)
    }

    /// Sum `weigh` over a run-time list's Cons nodes.
    ///
    /// The walk is Floyd's, because the store admits a cycle and adoption,
    /// which refuses one, is not on this path. Every malformed node fails
    /// closed through `require_i64` at run time.
    pub(super) fn measure_carried_list(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        word: CarriedBoundaryWord,
        weigh: impl FnOnce(
            &mut Self,
            &mut FunctionBuilder<'_>,
            CarriedBoundaryWord,
        ) -> Result<Value, CraneliftBackendError>,
    ) -> Result<Value, CraneliftBackendError> {
        let nil = self.synthesized_fixed_identity(Role::ListNil)?.tag_abi_word()?;
        let cons = self.synthesized_fixed_identity(Role::ListCons)?.tag_abi_word()?;
        // (hare, tortoise, total, parity), starting at (word, word, 0, 0).
        let visit = builder.create_block();
        for _ in 0..4 {
            builder.append_block_param(visit, types::I64);
        }
        let nil_node = builder.create_block();
        let cons_node = builder.create_block();
        let advance_tortoise = builder.create_block();
        let step = builder.create_block();
        builder.append_block_param(step, types::I64);
        let measured = builder.create_block();
        builder.append_block_param(measured, types::I64);
        let zero = builder.ins().iconst(types::I64, 0);
        builder
            .ins()
            .jump(visit, &[word.word.into(), word.word.into(), zero.into(), zero.into()]);

        builder.switch_to_block(visit);
        let hare = CarriedBoundaryWord { word: builder.block_params(visit)[0] };
        let tortoise = CarriedBoundaryWord { word: builder.block_params(visit)[1] };
        let total = builder.block_params(visit)[2];
        let parity = builder.block_params(visit)[3];
        self.require_canonical_list_node(builder, hare)?;
        let tag = self.emit_carrier_tag(builder, hare)?;
        let fields = self.emit_carrier_field_count(builder, hare)?;
        let nil_tag = Self::carrier_identity_immediate(builder, nil);
        let is_nil = builder.ins().icmp(IntCC::Equal, tag, nil_tag);
        builder.ins().brif(is_nil, nil_node, &[], cons_node, &[]);

        builder.switch_to_block(nil_node);
        Self::require_i64(builder, fields, 0);
        builder.ins().jump(measured, &[total.into()]);

        builder.switch_to_block(cons_node);
        let cons_tag = Self::carrier_identity_immediate(builder, cons);
        Self::require_equal(builder, tag, cons_tag);
        Self::require_i64(builder, fields, 2);
        let weight = weigh(self, builder, hare)?;
        let next_total = builder.ins().iadd(total, weight);
        let next_hare = self.emit_carrier_field(builder, hare, 1)?;
        let slow = builder.ins().icmp_imm(IntCC::Equal, parity, 1);
        builder
            .ins()
            .brif(slow, advance_tortoise, &[], step, &[tortoise.word.into()]);

        builder.switch_to_block(advance_tortoise);
        let next_tortoise = self.emit_carrier_field(builder, tortoise, 1)?;
        builder.ins().jump(step, &[next_tortoise.word.into()]);

        builder.switch_to_block(step);
        let next_tortoise = builder.block_params(step)[0];
        let next_parity = builder.ins().bxor_imm(parity, 1);
        let same = builder.ins().icmp(IntCC::Equal, next_hare.word, next_tortoise);
        let same = builder.ins().uextend(types::I64, same);
        Self::require_i64(builder, same, 0);
        builder.ins().jump(
            visit,
            &[
                next_hare.word.into(),
                next_tortoise.into(),
                next_total.into(),
                next_parity.into(),
            ],
        );

        builder.switch_to_block(measured);
        Ok(builder.block_params(measured)[0])
    }

    /// Visit a measured list again, from `(word, 0)` until the offset is
    /// `total`. `store` writes one node and returns the next offset.
    ///
    /// The spine is read again from the word after the claim: words are
    /// handles, so no pointer crosses it.
    pub(super) fn store_carried_list(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        word: CarriedBoundaryWord,
        total: Value,
        store: impl FnOnce(
            &mut Self,
            &mut FunctionBuilder<'_>,
            CarriedBoundaryWord,
            Value,
        ) -> Result<Value, CraneliftBackendError>,
    ) -> Result<(), CraneliftBackendError> {
        let cons = self.synthesized_fixed_identity(Role::ListCons)?.tag_abi_word()?;
        let visit = builder.create_block();
        builder.append_block_param(visit, types::I64);
        builder.append_block_param(visit, types::I64);
        let body = builder.create_block();
        let stored = builder.create_block();
        let zero = builder.ins().iconst(types::I64, 0);
        builder.ins().jump(visit, &[word.word.into(), zero.into()]);

        builder.switch_to_block(visit);
        let node = CarriedBoundaryWord { word: builder.block_params(visit)[0] };
        let offset = builder.block_params(visit)[1];
        let finished = builder.ins().icmp(IntCC::Equal, offset, total);
        builder.ins().brif(finished, stored, &[], body, &[]);

        builder.switch_to_block(body);
        self.require_canonical_list_node(builder, node)?;
        let tag = self.emit_carrier_tag(builder, node)?;
        let cons_tag = Self::carrier_identity_immediate(builder, cons);
        Self::require_equal(builder, tag, cons_tag);
        let fields = self.emit_carrier_field_count(builder, node)?;
        Self::require_i64(builder, fields, 2);
        let next = store(self, builder, node, offset)?;
        let tail = self.emit_carrier_field(builder, node, 1)?;
        builder.ins().jump(visit, &[tail.word.into(), next.into()]);

        builder.switch_to_block(stored);
        Ok(())
    }

    /// `list_char_to_string` on a list the fold cannot read.
    ///
    /// The scalars are encoded into a scratch `Bytes` node, and the `String` is
    /// that node's normal form.
    pub(super) fn lower_list_char_to_string(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        seat: StaticOriginId,
        operand: &LoweringOperand,
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        #[cfg(not(test))]
        let _ = seat;
        let (tag, class) = Self::carrier_handle_disposition(&Lowered::Bytes(Vec::new()))?;
        let scratch = match operand {
            LoweringOperand::Carried(word) => {
                let word = *word;
                #[cfg(test)]
                let word = self.test_list_to_bytes_carried_seam(builder, seat, word)?;
                let total = self.measure_carried_list(builder, word, |lowering, builder, node| {
                    let value = lowering.carried_char_head(builder, node)?;
                    Ok(Self::scalar_width(builder, value))
                })?;
                let scratch = self.emit_carrier_bytes_claim(builder, tag, class, total)?;
                self.store_carried_list(builder, word, total, |lowering, builder, node, offset| {
                    let value = lowering.carried_char_head(builder, node)?;
                    lowering.store_scalar_utf8(builder, scratch, offset, value)
                })?;
                scratch
            }
            // A constructor with a carried field is itself carried, so a
            // template's whole spine is known and only a head can be run-time.
            LoweringOperand::Specialized(list) => {
                let mut heads = Vec::new();
                for (value, known) in self.char_template_heads(list)? {
                    if known.is_none() {
                        let tag = self.native_int_tag(builder, value, None)?;
                        Self::require_i64(builder, tag, crate::NATIVE_INT_SMALL_TAG_V1 as i64);
                    }
                    Self::require_scalar(builder, value);
                    heads.push(value);
                }
                let mut total = builder.ins().iconst(types::I64, 0);
                for value in &heads {
                    let width = Self::scalar_width(builder, *value);
                    total = builder.ins().iadd(total, width);
                }
                let scratch = self.emit_carrier_bytes_claim(builder, tag, class, total)?;
                let mut offset = builder.ins().iconst(types::I64, 0);
                for value in heads {
                    offset = self.store_scalar_utf8(builder, scratch, offset, value)?;
                }
                scratch
            }
            LoweringOperand::Residual(_) => {
                return Err(CraneliftBackendError::ResidualRepresentationRequired {
                    site: "list_char_to_string requires an ordinary list value",
                });
            }
        };
        let source = TextSource::Carried(scratch);
        let length = self.emit_nfc_length(builder, source)?;
        self.emit_nfc_string(builder, source, length)
            .map(LoweringOperand::Carried)
    }

    /// The heads of a `List Char` template, in order.
    fn char_template_heads(
        &self,
        list: &Lowered,
    ) -> Result<Vec<(Value, Option<i64>)>, CraneliftBackendError> {
        let wrong_shape = || {
            unsupported(
                LoweringCause::Fragment,
                "PrimitiveCall",
                "list_char_to_string requires a List Char in native lowering",
            )
        };
        let mut heads = Vec::new();
        let mut node = list;
        loop {
            let Lowered::Constructor { constructor, args, .. } = node else {
                return Err(wrong_shape());
            };
            match args.as_slice() {
                [] if constructor == &self.process_symbols.list_nil => return Ok(heads),
                [head, tail] if constructor == &self.process_symbols.list_cons => {
                    let Lowered::Int { value, known } =
                        head.specialized_at("a list_char_to_string element")?
                    else {
                        return Err(wrong_shape());
                    };
                    heads.push((*value, *known));
                    node = tail.specialized_at("a list_char_to_string tail")?;
                }
                _ => return Err(wrong_shape()),
            }
        }
    }

    pub(super) fn lower_string_to_list_char(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        seat: StaticOriginId,
        operand: &LoweringOperand,
    ) -> Result<CarriedBoundaryWord, CraneliftBackendError> {
        let constructors = self.bytes_list_constructors(seat)?;
        match operand {
            LoweringOperand::Specialized(Lowered::String(text)) => {
                let mut tail = self.emit_bytes_list_node(builder, constructors.nil, &[])?;
                for scalar in text.chars().rev() {
                    let value = builder.ins().iconst(types::I64, i64::from(u32::from(scalar)));
                    tail = self.prepend_scalar(builder, seat, constructors, value, tail)?;
                }
                Ok(tail)
            }
            LoweringOperand::Carried(word) => {
                self.build_char_list_loop(builder, seat, constructors, *word)
            }
            LoweringOperand::Residual(_) => {
                Err(CraneliftBackendError::ResidualRepresentationRequired {
                    site: "string_to_list_char requires an ordinary String value",
                })
            }
            LoweringOperand::Specialized(_) => Err(unsupported(
                LoweringCause::Fragment,
                "PrimitiveCall",
                "string_to_list_char only supports String arguments in native lowering",
            )),
        }
    }

    /// Decode a carried String from its last byte, prepending one Cons for each
    /// scalar. A malformed sequence fails closed; it is never skipped.
    fn build_char_list_loop(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        seat: StaticOriginId,
        constructors: BytesListConstructors,
        word: CarriedBoundaryWord,
    ) -> Result<CarriedBoundaryWord, CraneliftBackendError> {
        let (_, length) = self.view_text(builder, TextSource::Carried(word))?;
        let nil = self.emit_bytes_list_node(builder, constructors.nil, &[])?;
        // (bytes still to read, list so far)
        let test = builder.create_block();
        builder.append_block_param(test, types::I64);
        builder.append_block_param(test, types::I64);
        let body = builder.create_block();
        let done = builder.create_block();
        builder.ins().jump(test, &[length.into(), nil.word.into()]);
        builder.switch_to_block(test);
        let end = builder.block_params(test)[0];
        let tail = CarriedBoundaryWord { word: builder.block_params(test)[1] };
        builder.ins().brif(end, body, &[], done, &[]);

        builder.switch_to_block(body);
        // Only the length survives the previous view: see `TextSource`.
        let (data, _) = self.view_text(builder, TextSource::Carried(word))?;
        // Step back over continuation bytes: (end of the unread part, bits so
        // far, their count).
        let back = builder.create_block();
        for _ in 0..3 {
            builder.append_block_param(back, types::I64);
        }
        let continuation = builder.create_block();
        let lead = builder.create_block();
        let zero = builder.ins().iconst(types::I64, 0);
        builder.ins().jump(back, &[end.into(), zero.into(), zero.into()]);
        builder.switch_to_block(back);
        let unread = builder.block_params(back)[0];
        let bits = builder.block_params(back)[1];
        let count = builder.block_params(back)[2];
        // A continuation byte at index 0 leaves nothing for its lead.
        let some = builder.ins().icmp_imm(IntCC::NotEqual, unread, 0);
        let some = builder.ins().uextend(types::I64, some);
        Self::require_i64(builder, some, 1);
        let index = builder.ins().iadd_imm(unread, -1);
        let address = builder.ins().iadd(data, index);
        let byte = builder.ins().load(types::I8, MemFlags::trusted(), address, 0);
        let byte = builder.ins().uextend(types::I64, byte);
        let marker = builder.ins().band_imm(byte, 0xc0);
        let continues = builder.ins().icmp_imm(IntCC::Equal, marker, 0x80);
        builder.ins().brif(continues, continuation, &[], lead, &[]);

        builder.switch_to_block(continuation);
        let room = builder.ins().icmp_imm(IntCC::UnsignedLessThan, count, 18);
        let room = builder.ins().uextend(types::I64, room);
        Self::require_i64(builder, room, 1);
        let low = builder.ins().band_imm(byte, 0x3f);
        let low = builder.ins().ishl(low, count);
        let more = builder.ins().bor(bits, low);
        let counted = builder.ins().iadd_imm(count, 6);
        builder.ins().jump(back, &[index.into(), more.into(), counted.into()]);

        builder.switch_to_block(lead);
        // The lead byte must announce exactly the continuations just read.
        let mut mask = builder.ins().iconst(types::I64, 0x80);
        let mut expected = builder.ins().iconst(types::I64, 0);
        for (bits, wide_mask, wide_lead) in [(6, 0xe0, 0xc0), (12, 0xf0, 0xe0), (18, 0xf8, 0xf0)] {
            let this = builder.ins().icmp_imm(IntCC::Equal, count, bits);
            let wide_mask = builder.ins().iconst(types::I64, wide_mask);
            let wide_lead = builder.ins().iconst(types::I64, wide_lead);
            mask = builder.ins().select(this, wide_mask, mask);
            expected = builder.ins().select(this, wide_lead, expected);
        }
        let announced = builder.ins().band(byte, mask);
        Self::require_equal(builder, announced, expected);
        let high = builder.ins().band_not(byte, mask);
        let high = builder.ins().ishl(high, count);
        let value = builder.ins().bor(high, bits);
        Self::require_scalar(builder, value);
        let list = self.prepend_scalar(builder, seat, constructors, value, tail)?;
        builder.ins().jump(test, &[index.into(), list.word.into()]);

        builder.switch_to_block(done);
        Ok(tail)
    }

    /// `bytes_decode` on bytes the fold cannot read.
    pub(super) fn lower_dynamic_bytes_decode(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        seat: StaticOriginId,
        operand: &LoweringOperand,
        partiality: &RuntimePartiality,
    ) -> Result<CarriedBoundaryWord, CraneliftBackendError> {
        let RuntimePartiality::SafeResult { err, ok, error } = partiality else {
            return Err(unsupported(
                LoweringCause::Fragment,
                "PrimitiveCall",
                "bytes_decode requires safe Result metadata",
            ));
        };
        // The checked call names its constructors; the fixed roles must be
        // those same ones before their identities can stand for them.
        if [err, ok, error]
            != [
                &self.process_symbols.result_err,
                &self.process_symbols.result_ok,
                &self.process_symbols.utf8_invalid,
            ]
        {
            return Err(unsupported(
                LoweringCause::PlannerInvariant,
                "PrimitiveCall",
                "bytes_decode's checked result constructors are not the planned ones",
            ));
        }
        let source = Self::run_time_bytes(
            builder,
            operand,
            "bytes_decode requires an ordinary bytes value",
            "bytes_decode only supports Bytes arguments in native lowering",
        )?;
        let [invalid_node, err_node, ok_node] = self.decoded_constructors(seat)?;

        let length = self.emit_nfc_length(builder, source)?;
        let invalid = builder.create_block();
        let valid = builder.create_block();
        let done = builder.create_block();
        builder.append_block_param(done, types::I64);
        let refused =
            builder
                .ins()
                .icmp_imm(IntCC::Equal, length, ken_runtime_support::text::KEN_TEXT_ERR_NOT_UTF8);
        builder.ins().brif(refused, invalid, &[], valid, &[]);

        builder.switch_to_block(invalid);
        let error = self.emit_bytes_list_node(builder, invalid_node, &[])?;
        let answer = self.emit_bytes_list_node(builder, err_node, &[error])?;
        builder.ins().jump(done, &[answer.word.into()]);

        builder.switch_to_block(valid);
        let string = self.emit_nfc_string(builder, source, length)?;
        let answer = self.emit_bytes_list_node(builder, ok_node, &[string])?;
        builder.ins().jump(done, &[answer.word.into()]);

        builder.switch_to_block(done);
        Ok(CarriedBoundaryWord { word: builder.block_params(done)[0] })
    }

    /// The source behind a `Bytes` operand the compiler does not know.
    pub(super) fn run_time_bytes(
        builder: &mut FunctionBuilder<'_>,
        operand: &LoweringOperand,
        residual: &'static str,
        not_bytes: &'static str,
    ) -> Result<TextSource, CraneliftBackendError> {
        match operand {
            LoweringOperand::Carried(word) => Ok(TextSource::Carried(*word)),
            LoweringOperand::Specialized(Lowered::ResponseBytes(span)) => {
                Ok(TextSource::Span { data: span.pointer(), len: span.len() })
            }
            LoweringOperand::Specialized(Lowered::BorrowedNativeValue { pointer }) => {
                let (data, len) = Self::borrowed_bytes_view(builder, *pointer);
                Ok(TextSource::Span { data, len })
            }
            LoweringOperand::Residual(_) => {
                Err(CraneliftBackendError::ResidualRepresentationRequired { site: residual })
            }
            LoweringOperand::Specialized(_) => {
                Err(unsupported(LoweringCause::Fragment, "PrimitiveCall", not_bytes))
            }
        }
    }

    /// The planned `[InvalidUtf8, Err, Ok]` nodes of one `bytes_decode` seat.
    fn decoded_constructors(
        &self,
        seat: StaticOriginId,
    ) -> Result<[(AggregateOccurrenceId, u64); 3], CraneliftBackendError> {
        let mismatch = || {
            unsupported(
                LoweringCause::PlannerInvariant,
                "PrimitiveCall",
                "bytes_decode requires planned Err InvalidUtf8 and Ok String",
            )
        };
        let owner = self.defining_emission_owner.ok_or_else(mismatch)?;
        let root = SynthesizedAggregatePath::root(SynthesizedAggregateRoot::PrimitiveResult);
        let [invalid, err, ok] = [Role::Utf8Invalid, Role::ResultErr, Role::ResultOk]
            .map(SynthesizedConstructorRole::Fixed);
        let plan = &self.static_transition_plan;
        let (err_path, ok_path) = (root.alternative(0), root.alternative(1));
        let invalid_path = err_path.field(0);
        if plan.synthesized_dynamic_alternatives(seat, &root)? != [err, ok]
            || plan.synthesized_aggregate_children(owner, seat, &ok_path, ok)?
                != [SynthesizedAggregateNode::HostResponseReferent { class: BoundaryClass::String }]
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
            node(&invalid_path, invalid, Role::Utf8Invalid)?,
            node(&err_path, err, Role::ResultErr)?,
            node(&ok_path, ok, Role::ResultOk)?,
        ])
    }
}
