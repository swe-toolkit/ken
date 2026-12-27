//! The constant texts of a program, as data.
//!
//! A `Bytes` or a `String` that the compiler knows is written into one
//! read-only object of the artifact, and code that needs its octets reads them
//! from there. The size of that code does not depend on the length of the text
//! (RT-NATIVE-LONG-TEXT-WRITTEN-IN-PLACE).
//!
//! The object is declared before the first function and defined after the last:
//! a text is often the result of a fold, so the texts are known only when every
//! function is written.

use super::*;
use crate::cranelift_backend::surface::LoweringCause;
use cranelift_codegen::ir::Value;
use cranelift_module::{DataDescription, DataId};

/// The texts met so far, each one once.
#[derive(Default)]
pub(in crate::cranelift_backend) struct ConstantTexts {
    octets: Vec<u8>,
    places: BTreeMap<Vec<u8>, i64>,
}

impl ConstantTexts {
    pub(in crate::cranelift_backend) fn declare<M: Module>(
        module: &mut M,
    ) -> Result<DataId, CraneliftBackendError> {
        module
            .declare_data("ken_constant_texts", Linkage::Local, false, false)
            .map_err(|err| backend_module(LoweringCause::Backend, err.to_string()))
    }

    /// The place of `text` in the object.
    fn place(&mut self, text: &[u8]) -> Result<i64, CraneliftBackendError> {
        if let Some(place) = self.places.get(text) {
            return Ok(*place);
        }
        let place = i64::try_from(self.octets.len()).map_err(|_| {
            unsupported(
                LoweringCause::Capacity,
                "ConstantText",
                "the constant texts are longer than the ABI can name",
            )
        })?;
        self.octets.extend_from_slice(text);
        self.places.insert(text.to_vec(), place);
        Ok(place)
    }

    /// Define the object. No function may be written after this.
    pub(in crate::cranelift_backend) fn define<M: Module>(
        self,
        module: &mut M,
        id: DataId,
    ) -> Result<(), CraneliftBackendError> {
        let mut octets = self.octets;
        if octets.is_empty() {
            // A declared object must be defined, and an object has a size.
            octets.push(0);
        }
        let mut description = DataDescription::new();
        description.define(octets.into_boxed_slice());
        module
            .define_data(id, &description)
            .map_err(|err| backend_module(LoweringCause::Backend, err.to_string()))
    }
}

impl Lowering<'_> {
    /// The address and the length of a constant text. No claim moves it, and it
    /// lives as long as the program.
    pub(super) fn constant_text(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        text: &[u8],
    ) -> Result<(Value, Value), CraneliftBackendError> {
        let (object, pointer_type) = self.function_local.constant_texts.ok_or_else(|| {
            unsupported(
                LoweringCause::PlannerInvariant,
                "ConstantText",
                "this function has no reference to the constant texts",
            )
        })?;
        let length = i64::try_from(text.len()).map_err(|_| {
            unsupported(
                LoweringCause::Capacity,
                "ConstantText",
                "a constant text is longer than the ABI can name",
            )
        })?;
        let place = self
            .constant_texts
            .as_mut()
            .ok_or_else(|| {
                unsupported(
                    LoweringCause::PlannerInvariant,
                    "ConstantText",
                    "a constant text is asked for after their object is defined",
                )
            })?
            .place(text)?;
        let start = builder.ins().global_value(pointer_type, object);
        let pointer = builder.ins().iadd_imm(start, place);
        Ok((pointer, builder.ins().iconst(types::I64, length)))
    }
}
