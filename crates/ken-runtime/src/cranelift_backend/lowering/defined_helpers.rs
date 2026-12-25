//! RT-NATIVE-IDENTICAL-TRANSFER-HELPERS: a program holds each transfer helper
//! once (Architect evt_4mftnbgfqhwzd).
//!
//! A body asks for helpers by its own planner records: owner, unit, seat and
//! occurrence. Most of these leave no trace in the helper's code, so one
//! program asked for the same code hundreds of times. Every request is still
//! emitted and checked. Then its finished body is compared with those already
//! defined, and an equal one takes its place.
//!
//! **Why finished bodies and not a key.** A fact missing from a key would share
//! a wrong body, and no program would have to show it. A comparison that sees
//! too much only leaves a second copy.

use cranelift_codegen::ir::function::FunctionStencil;
use cranelift_codegen::ir::{Function, UserExternalName};
use cranelift_module::FuncId;
use std::collections::hash_map::DefaultHasher;
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};

/// A transfer helper that is defined, with all that its code depends on.
struct DefinedTransferHelper {
    body: FunctionStencil,
    /// The Functions it calls. The body holds only indices into this list, so
    /// two bodies that call different Functions can be equal.
    names: Vec<UserExternalName>,
    id: FuncId,
}

/// The transfer helpers defined in one module, by the hash of body and names.
///
/// It is made anew with each `Lowering`. A build that is tried again after a
/// refused join has a new module, where an id from the earlier try is wrong.
#[derive(Default)]
pub(super) struct DefinedTransferHelpers {
    by_hash: BTreeMap<u64, Vec<DefinedTransferHelper>>,
}

impl DefinedTransferHelpers {
    /// The helper that already has the code of `func`. If there is none, `func`
    /// is recorded as the body of `id`, and the caller must define it.
    ///
    /// `func` must have its scratch slots merged: which slots may be merged is
    /// recorded outside the body.
    pub(super) fn find_or_record(&mut self, func: &Function, id: FuncId) -> Option<FuncId> {
        let names = func
            .params
            .user_named_funcs()
            .values()
            .cloned()
            .collect::<Vec<_>>();
        let mut hasher = DefaultHasher::new();
        func.stencil.hash(&mut hasher);
        names.hash(&mut hasher);
        // The hash only finds candidates.
        let candidates = self.by_hash.entry(hasher.finish()).or_default();
        let equal = candidates
            .iter()
            .find(|defined| defined.body == func.stencil && defined.names == names);
        if let Some(defined) = equal {
            return Some(defined.id);
        }
        candidates.push(DefinedTransferHelper {
            body: func.stencil.clone(),
            names,
            id,
        });
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cranelift_codegen::ir::{
        types, AbiParam, ExtFuncData, ExternalName, InstBuilder, Signature, UserFuncName,
    };
    use cranelift_codegen::isa::CallConv;
    use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};

    /// `own(word, ..) = callee(word) + constant`.
    fn body(own: u32, words: usize, constant: i64, callee: u32) -> Function {
        let mut signature = Signature::new(CallConv::SystemV);
        signature.params = vec![AbiParam::new(types::I64); words];
        signature.returns = vec![AbiParam::new(types::I64)];
        let mut called = Signature::new(CallConv::SystemV);
        called.params = vec![AbiParam::new(types::I64)];
        called.returns = vec![AbiParam::new(types::I64)];
        let mut func = Function::with_name_signature(UserFuncName::user(6, own), signature);
        let mut context = FunctionBuilderContext::new();
        let mut builder = FunctionBuilder::new(&mut func, &mut context);
        let entry = builder.create_block();
        builder.append_block_params_for_function_params(entry);
        builder.switch_to_block(entry);
        let word = builder.block_params(entry)[0];
        let name = builder
            .func
            .declare_imported_user_function(UserExternalName::new(0, callee));
        let signature = builder.func.import_signature(called);
        let callee = builder.func.import_function(ExtFuncData {
            name: ExternalName::User(name),
            signature,
            colocated: true,
        });
        let call = builder.ins().call(callee, &[word]);
        let result = builder.inst_results(call)[0];
        let result = builder.ins().iadd_imm(result, constant);
        builder.ins().return_(&[result]);
        builder.seal_all_blocks();
        builder.finalize();
        func
    }

    /// Promise class: durable invariant. A helper is shared exactly when its
    /// signature, its instructions and the Functions it calls are the same.
    #[test]
    fn a_defined_helper_is_shared_only_with_its_own_code() {
        let id = FuncId::from_u32;
        let mut defined = DefinedTransferHelpers::default();
        assert_eq!(defined.find_or_record(&body(1, 1, 5, 9), id(1)), None);
        // Its own name is not part of its code.
        assert_eq!(defined.find_or_record(&body(2, 1, 5, 9), id(2)), Some(id(1)));

        let other_constant = body(3, 1, 6, 9);
        assert_eq!(defined.find_or_record(&other_constant, id(3)), None);
        let other_callee = body(4, 1, 5, 8);
        assert!(other_callee.stencil == body(1, 1, 5, 9).stencil);
        assert_eq!(defined.find_or_record(&other_callee, id(4)), None);
        let other_signature = body(5, 2, 5, 9);
        assert_eq!(defined.find_or_record(&other_signature, id(5)), None);

        // Each of them is found again, and none was recorded in place of another.
        for (func, first) in [(other_constant, 3), (other_callee, 4), (other_signature, 5)] {
            assert_eq!(defined.find_or_record(&func, id(9)), Some(id(first)));
        }
    }
}
