//! LANG-CHECKED-CORE-HASH-COVERS-TEXT-CONSTANTS: the value of a constant is in the
//! package's octets.
//!
//! SOURCE: `spec/40-runtime/46-checked-core-package.md` sections 1.3 (*Literal
//! payloads*), 3.1, 3.2 and 7; `docs/program/issues/
//! LANG-CHECKED-CORE-HASH-COVERS-TEXT-CONSTANTS.md` AC-1; the Architect's ruling
//! `evt_2qwzxehqfw0tj`.

use super::native_library::{native_name, records_digest};
use super::native_program_example_exclusion::on_native_stack;
use super::*;
use ken_kernel::Term;
use ken_runtime::LibraryExportShape;
use crate::checked_core::{consume_checked_core_package_for_target, CanonicalSink};
use crate::saved_export::{read_saved_export, saved_export_digest, write_saved_export};

const F: &str = "pub fn f (n : Int) : Int = n\n";

pub(super) fn environment(text: &str) -> (ElabEnv, Vec<ElabResult>) {
    let mut env = ElabEnv::new().expect("prelude");
    let results = env.elaborate_file_v1(text).expect(text);
    (env, results)
}

/// The package of a module, as a library's identity takes it, or as it is compiled.
pub(super) fn emitted(
    (env, results): &(ElabEnv, Vec<ElabResult>),
    native: bool,
) -> Result<CheckedCorePackage, CompilerDriverError> {
    emit_package_from_env(
        &CompilerManifest::new("L", Vec::new()),
        &[],
        env,
        &env.env.decls().map(Decl::id).collect::<Vec<_>>(),
        &PackageObligations::of(results, &[]),
        &BTreeSet::new(),
        native.then(|| b"LiteralValueTest".to_vec()),
    )
}

/// The hash of the plain and of the native package, and the native name that an
/// `Int -> Int` export gets from the first.
fn identities(text: &str) -> (u64, u64, String) {
    let module = environment(text);
    let plain = emitted(&module, false).expect(text);
    let native = emitted(&module, true).expect(text);
    let int = || ken_runtime::LibraryType {
        name: "Int".into(),
        carrier: ken_runtime::LibraryCarrier::Int,
    };
    let shape = LibraryExportShape {
        arguments: vec![int()],
        result: int(),
    };
    let symbol = StableSymbol::declaration("L", &[], "f");
    let hash = plain.core_semantic_hash;
    let name = native_name(
        &plain.header.package_identity,
        hash,
        &symbol,
        &shape,
        &records_digest(&[]),
    );
    (hash, native.core_semantic_hash, name)
}

/// Promise class: durable invariant. MEASURED: a module with a constant of each type,
/// and one variant for each constant, in which only its value is another. Each variant
/// has other hashes, in the plain package and in the native one, and another native
/// name; so has the module in which two texts are exchanged. A comment, line breaks and
/// the spelling of one text change nothing. CLAIMED: a package that says something else
/// has another identity. THE GAP: one pair of values for each type; FNV-1a does not
/// exclude a collision.
#[test]
fn a_constant_of_another_value_gives_another_identity() {
    on_native_stack(|| {
        let constants = [
            ("String", "\"one\"", "\"three\""),
            ("String", "\"\"", "\"three\""),
            ("String", "\"\u{e9}\"", "\"e\""),
            ("Bytes", "b\"one\"", "b\"three\""),
            ("Int8", "5", "6"),
            ("Int16", "5", "6"),
            ("Int32", "5", "6"),
            ("Int64", "5", "6"),
            ("UInt16", "5", "6"),
            ("UInt32", "5", "6"),
            ("UInt64", "5", "6"),
            ("Float", "1.5", "2.5"),
            ("Float32", "1.5f32", "2.5f32"),
            // One number in two forms is two constants.
            ("Decimal", "1.5d", "1.50d"),
            // These stand in the terms.
            ("Int", "5", "6"),
            ("UInt8", "5", "6"),
            ("Char", "'a'", "'b'"),
        ];
        let module = |values: &[&str]| {
            let lines = constants.iter().zip(values).enumerate();
            let lines = lines.map(|(n, ((ty, ..), value))| format!("const k{n} : {ty} = {value}\n"));
            F.to_string() + &lines.collect::<String>()
        };
        let values = constants.map(|(_, value, _)| value);
        let text = module(&values);
        let base = identities(&text);
        let differs = |values: &[&str], what: &str| {
            let other = identities(&module(values));
            assert_ne!(base.0, other.0, "{what}: the plain package");
            assert_ne!(base.1, other.1, "{what}: the native package");
            assert_ne!(base.2, other.2, "{what}: the native name");
        };
        for (n, (ty, value, other)) in constants.iter().enumerate() {
            let mut values = values;
            values[n] = other;
            differs(&values, &format!("{ty} {value}"));
        }
        let mut exchanged = values;
        exchanged.swap(0, 2);
        differs(&exchanged, "exchanged texts");

        let same = text.replace('\u{e9}', "e\u{301}").replace(" = ", " =\n  ");
        assert_eq!(base, identities(&format!("-- a remark\n{same}")));
    });
}

/// Promise class: durable invariant. MEASURED: the encoder refuses a literal whose
/// value is not known, by its name, and so does the emitter of a package. CLAIMED: no
/// constant falls out of the hash in silence.
#[test]
fn a_literal_without_a_value_has_no_octets() {
    on_native_stack(|| {
        let mut module = environment("const k : Float = 1.5\n");
        assert!(emitted(&module, false).is_ok());
        module.0.num_values.clear();
        let (symbols, table) = stable_symbols_for_env("L", &module.0, false).unwrap();
        let is_float = |decl: &&Decl| {
            matches!(decl, Decl::Primitive { ty: Term::Const { id, .. },
                reduction: ken_kernel::PrimReduction::Literal, .. }
                if *id == module.0.numeric_env.float_id)
        };
        let literal = module.0.env.decls().find(is_float).expect("the literal");
        let symbol = &symbols[&literal.id()];
        let error = canonical_decl_bytes(literal, &table).unwrap_err();
        assert_eq!(error, CanonicalEncodingError::MissingLiteralValue(symbol.clone()));
        assert!(error.to_string().contains(&symbol.to_string()), "{error}");
        for native in [false, true] {
            let refused = emitted(&module, native).unwrap_err();
            assert!(
                matches!(refused, CompilerDriverError::MissingLiteralValue { .. }),
                "{refused}"
            );
        }
    });
}

/// Promise class: normative compatibility vector (46 §7). MEASURED: a package whose
/// literals end at their tag, as every emitter wrote them before, validates with its
/// own hashes and can be inspected, and it is not the package of today. Two of them
/// with other values have one hash. CLAIMED: the earlier form remains valid and does
/// not state the value.
#[test]
fn an_earlier_package_without_the_values_can_be_inspected() {
    on_native_stack(|| {
        let of = |value: &str| {
            let module = environment(&format!("const k : Float = {value}\n"));
            let today = emitted(&module, false).unwrap();
            let mut artifact = today.artifact.clone();
            let (symbols, _) = stable_symbols_for_env("L", &module.0, false).unwrap();
            let mut shortened = 0;
            for decl in module.0.env.decls() {
                let Some((_, literal)) = literal_payload(&module.0, decl) else {
                    continue;
                };
                let mut value = CanonicalSink::new();
                value.str(&literal.kind);
                value.bytes(&literal.octets);
                let octets = artifact.semantic.declarations.get_mut(&symbols[&decl.id()]);
                let octets = octets.expect("its declaration");
                let tag = octets.strip_suffix(&value.finish()[..]).expect("its value");
                *octets = tag.to_vec();
                shortened += 1;
            }
            // The constant, and those of the prelude.
            assert!(shortened > 1);
            let earlier = emit_checked_core_package(today.header.clone(), artifact).unwrap();
            let target = StableSymbol::declaration("L", &[], "k");
            consume_checked_core_package_for_target(&earlier, [&target]).unwrap();
            assert_ne!(earlier.core_semantic_hash, today.core_semantic_hash);
            earlier.core_semantic_hash
        };
        assert_eq!(of("1.5"), of("2.5"));
    });
}

/// Promise class: durable invariant. MEASURED: after a saved export is read, the
/// octets of its text literal end with the kind and the text. CLAIMED: the reader's
/// names carry the values too.
#[test]
fn a_literal_of_a_saved_export_has_its_octets() {
    on_native_stack(|| {
        let (env, _) = environment("const k : String = \"one\"\n");
        let saved = write_saved_export(&env, env.globals["k"]).unwrap();
        let prelude = ElabEnv::new().unwrap();
        let read = read_saved_export(&prelude, &saved, saved_export_digest(&saved)).unwrap();
        let mut value = CanonicalSink::new();
        value.tag("literal");
        value.str("string");
        value.bytes(b"one");
        let value = value.finish();
        let literals = read
            .names
            .keys()
            .filter(|symbol| symbol.namespace == SymbolNamespace::Primitive)
            .collect::<Vec<_>>();
        assert_eq!(literals.len(), 1);
        let octets = read.declaration_octets(literals[0]).expect("its octets");
        assert!(octets.ends_with(&value));
    });
}
