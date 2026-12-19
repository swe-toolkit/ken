//! The concrete-byte census required by `spec/50-stdlib/86-operand-quoting.md`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::PathBuf;

use ken_elaborator::{ElabEnv, NumericLitVal};
use ken_interp::eval::{eval_checked, EvalStore, EvalVal, ListCharIds};
use ken_kernel::Decl;

const MODULE: &str = "Data.Text.OperandQuote";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
}

fn expected_spelling(byte: u8) -> Vec<u8> {
    match byte {
        b'\'' => b"\\'".to_vec(),
        b'\\' => b"\\\\".to_vec(),
        0x07 => b"\\a".to_vec(),
        0x08 => b"\\b".to_vec(),
        b'\t' => b"\\t".to_vec(),
        b'\n' => b"\\n".to_vec(),
        0x0b => b"\\v".to_vec(),
        0x0c => b"\\f".to_vec(),
        b'\r' => b"\\r".to_vec(),
        b' '..=b'~' => vec![byte],
        _ => format!("\\{byte:03o}").into_bytes(),
    }
}

fn has_prefix_free_shape(spelling: &[u8]) -> bool {
    match spelling {
        [byte @ b' '..=b'~'] => *byte != b'\\',
        [b'\\', b'\'' | b'\\' | b'a' | b'b' | b'f' | b'n' | b'r' | b't' | b'v'] => true,
        [b'\\', b'0'..=b'3', b'0'..=b'7', b'0'..=b'7'] => true,
        _ => false,
    }
}

fn make_store(env: &ElabEnv) -> EvalStore {
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    for (id, literal) in &env.num_values {
        let value = match literal {
            NumericLitVal::Int(n) => EvalVal::from(n.clone()),
            NumericLitVal::Float(f) => EvalVal::Float(*f),
            NumericLitVal::Float32(f) => EvalVal::Float32(*f),
            NumericLitVal::Decimal { coeff, exp } => {
                ken_interp::decimal_value(env.prelude_env.mkdecimalpair_id, coeff.clone(), *exp)
            }
            NumericLitVal::Str(s) => EvalVal::Str(s.clone()),
            NumericLitVal::Bytes(b) => EvalVal::Bytes(b.clone()),
        };
        store.num_values.insert(*id, value);
    }
    store.list_char_ids = Some(ListCharIds {
        nil_id: env.prelude_env.nil_id,
        cons_id: env.prelude_env.cons_id,
    });
    store
}

/// MEASURED: the public catalog function's 256 concrete byte spellings agree
/// with an independently written §86.2 oracle, have distinct outputs, and
/// have the prescribed prefix-free shape. All three checks inspect actual
/// evaluator output and report independently.
/// CLAIMED: the concrete byte alphabet has a unique spelling and segmentation.
/// THE GAP: the Nil/Cons and wrapper equations extend this to whole operands;
/// the census is not a kernel proof about an abstract UInt8.
#[test]
fn concrete_byte_spellings_are_exact_distinct_and_prefix_free() {
    let mut env = ElabEnv::new().expect("prelude");
    env.elaborate_module_from_roots(&[root()], MODULE)
        .expect("OperandQuote roots-loads");
    let mut source = format!("import {MODULE} (quote_operand_byte)\n");
    for byte in u8::MIN..=u8::MAX {
        writeln!(
            source,
            "const quote_row_{byte} : Bytes = list_to_bytes (quote_operand_byte ({byte} : UInt8))"
        )
        .expect("write Ken fixture");
    }
    env.elaborate_file(&source).expect("byte rows elaborate");
    let mut store = make_store(&env);
    let mut spellings = BTreeMap::new();
    let mut errors = Vec::new();
    for byte in u8::MIN..=u8::MAX {
        let id = env.globals[&format!("quote_row_{byte}")];
        let Some(Decl::Transparent { body, ty, .. }) = env.env.lookup(id) else {
            panic!("row {byte:#04x} must be transparent");
        };
        let EvalVal::Bytes(got) = eval_checked(body, ty, &env.env, &mut store)
            .unwrap_or_else(|error| panic!("evaluate row {byte:#04x}: {error:?}"))
        else {
            panic!("row {byte:#04x} must evaluate to Bytes");
        };
        let want = expected_spelling(byte);
        if got != want {
            errors.push(format!("spelling {byte:#04x}: got {got:?}, want {want:?}"));
        }
        if !has_prefix_free_shape(&got) {
            errors.push(format!("shape {byte:#04x}: {got:?}"));
        }
        if let Some(prior) = spellings.insert(got.clone(), byte) {
            errors.push(format!("duplicate {prior:#04x}/{byte:#04x}: {got:?}"));
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
    assert_eq!(spellings.len(), usize::from(u8::MAX) + 1);
}

/// Compare identities after the providers have loaded, not raw prelude counts.
#[test]
fn operand_quote_adds_no_trusted_identity() {
    let mut env = ElabEnv::new().expect("prelude");
    let roots = [root()];
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Logic.Transport",
        "Data.Collections.Derived",
    ] {
        env.elaborate_module_from_roots(&roots, provider)
            .unwrap_or_else(|error| panic!("load {provider}: {error:?}"));
    }
    let before: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    env.elaborate_module_from_roots(&roots, MODULE)
        .expect("OperandQuote roots-loads");
    let after: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    assert_eq!(after, before);
}
