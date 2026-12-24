//! CC2 (`Data.Text.Codec` + `Capability.Parsing.Numeric`) acceptance —
//! `docs/program/wp/cc2-text-codec-numeric.md`.
//!
//! The packages consume catalog dependencies. Elaborate the dependency closure
//! in one ordered shared `ElabEnv`, including the separately-homed bijection
//! prerequisite, then elaborate every checked fence.

#[path = "support/catalog_or.rs"]
mod catalog_or;

use std::collections::BTreeSet;

use ken_elaborator::{ElabEnv, NumericLitVal};
use ken_interp::eval::{eval, eval_checked, EvalStore, EvalVal, ListCharIds};
use ken_kernel::{Decl, GlobalId, Term};

const STRING_BIJECTION_KEN_MD: &str =
    include_str!("../../../catalog/packages/Data/Text/StringBijection.ken.md");
const STRING_KEYS_KEN_MD: &str =
    include_str!("../../../catalog/packages/Data/Text/StringKeys.ken.md");
const CODEC_KEN_MD: &str = include_str!("../../../catalog/packages/Data/Text/Codec.ken.md");
const NUMERIC_KEN_MD: &str =
    include_str!("../../../catalog/packages/Capability/Parsing/Numeric.ken.md");

fn dependency_env_with_lawful_owned() -> (ElabEnv, Vec<GlobalId>) {
    let mut env = ElabEnv::empty().expect("prelude bootstrap");
    let transport_owned = catalog_or::load_core_logic_compare(&mut env);
    catalog_or::expose_core_logic_transport(&mut env, &transport_owned);
    let lawful_owned = env
        .elaborate_module_from_roots(&[catalog_or::catalog_root()], "Core.Classes.LawfulClasses")
        .expect("Core.Classes.LawfulClasses must load as a qualified module");
    assert!(
        !env.globals.contains_key("leq_nat"),
        "LC must not provide a flat test alias"
    );
    (env, lawful_owned)
}

fn dependency_env() -> ElabEnv {
    dependency_env_with_lawful_owned().0
}

fn load_derived_dependencies(env: &mut ElabEnv) -> Vec<GlobalId> {
    // Numeric and Derived both import this module. The fixture below forgets
    // what Derived loads, so it is loaded once before.
    env.elaborate_module_from_roots(&[catalog_or::catalog_root()], "Data.Numeric.Nat.Arithmetic")
        .expect("Data.Numeric.Nat.Arithmetic must roots-load");
    catalog_or::load_derived_fixture(env);
    let diagnostic_owned = env
        .elaborate_module_from_roots(&[catalog_or::catalog_root()], "Capability.Diagnostics.Core")
        .expect("Capability.Diagnostics.Core must roots-load after Derived");
    diagnostic_owned
}

fn full_env() -> (ElabEnv, Vec<GlobalId>) {
    let mut env = dependency_env();
    env.elaborate_ken_md_file(STRING_BIJECTION_KEN_MD)
        .expect("StringBijection prerequisite must elaborate");
    env.elaborate_ken_md_file(STRING_KEYS_KEN_MD)
        .expect("StringKeys must elaborate");
    let diagnostic_owned = load_derived_dependencies(&mut env);
    env.elaborate_ken_md_file(CODEC_KEN_MD)
        .expect("Codec must elaborate");
    env.elaborate_ken_md_file(NUMERIC_KEN_MD)
        .expect("Numeric must elaborate");
    (env, diagnostic_owned)
}

fn lit_to_eval(value: &NumericLitVal, mkdecimalpair_id: GlobalId) -> EvalVal {
    match value {
        NumericLitVal::Int(n) => EvalVal::from(n.clone()),
        NumericLitVal::Float(f) => EvalVal::Float(*f),
        NumericLitVal::Float32(f) => EvalVal::Float32(*f),
        NumericLitVal::Decimal { coeff, exp } => {
            ken_interp::decimal_value(mkdecimalpair_id, coeff.clone(), *exp)
        }
        NumericLitVal::Str(s) => EvalVal::Str(s.clone()),
        NumericLitVal::Bytes(b) => EvalVal::Bytes(b.clone()),
    }
}

fn make_store(env: &ElabEnv) -> EvalStore {
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    let mkdecimalpair_id = env.prelude_env.mkdecimalpair_id;
    for (id, value) in &env.num_values {
        store
            .num_values
            .insert(*id, lit_to_eval(value, mkdecimalpair_id));
    }
    store.list_char_ids = Some(ListCharIds {
        nil_id: env.prelude_env.nil_id,
        cons_id: env.prelude_env.cons_id,
    });
    store
}

fn eval_global(env: &ElabEnv, store: &mut EvalStore, name: &str) -> EvalVal {
    let id = env.globals[name];
    match env.env.lookup(id) {
        Some(Decl::Transparent { body, ty, .. }) => {
            eval_checked(body, ty, &env.env, store).expect("checked body erases")
        }
        other => panic!("`{name}` must be transparent, got {other:?}"),
    }
}

fn ctor_args<'a>(env: &ElabEnv, value: &'a EvalVal, name: &str) -> &'a [EvalVal] {
    let expected = env.globals[name];
    match value {
        EvalVal::Ctor { id, args, .. } if *id == expected => args.as_ref().as_slice(),
        other => panic!("expected `{name}`, got {other:?}"),
    }
}

fn small_int(value: &EvalVal) -> i64 {
    match value {
        EvalVal::Int(n) => *n,
        other => panic!("expected a small Int, got {other:?}"),
    }
}

fn bool_value(env: &ElabEnv, value: &EvalVal) -> bool {
    match value {
        EvalVal::Bool(value) => *value,
        EvalVal::Ctor { id, args, .. } if *id == env.globals["True"] && args.is_empty() => true,
        EvalVal::Ctor { id, args, .. } if *id == env.globals["False"] && args.is_empty() => false,
        other => panic!("expected a Bool, got {other:?}"),
    }
}

fn nat_count(env: &ElabEnv, value: &EvalVal) -> u64 {
    ken_interp::eval::CheckedNatIds::from_prelude(&env.prelude_env)
        .count(value)
        .unwrap_or_else(|| panic!("expected a ground Nat, got {value:?}"))
}

fn assert_transparent_globals(env: &ElabEnv, names: &[&str]) {
    for name in names {
        let id = *env
            .globals
            .get(*name)
            .unwrap_or_else(|| panic!("expected checked global `{name}`"));
        assert!(
            env.env.transparent_body(id).is_some(),
            "`{name}` must be a real transparent, kernel-checked term"
        );
    }
}

/// Promise class: durable checked-identity invariant. The ordered dependency
/// closure checks the actual LC and Diagnostics owner identities, not aliases.
#[test]
fn ordered_dependency_closure_elaborates_codec_then_numeric() {
    let (mut env, lawful_owned) = dependency_env_with_lawful_owned();

    env.elaborate_ken_md_file(STRING_BIJECTION_KEN_MD)
        .expect("StringBijection.ken.md must elaborate fourth as the prerequisite");
    env.elaborate_ken_md_file(STRING_KEYS_KEN_MD)
        .expect("Data/Text/StringKeys.ken.md must elaborate fifth");
    assert_transparent_globals(&env, &["string_to_list_char_injective"]);
    for name in [
        "string_deceq_eq",
        "string_deceq_eq::sound",
        "string_deceq_eq::complete",
        "string_ord_leq",
        "string_ord_leq::refl",
        "string_ord_leq::antisym",
        "string_ord_leq::trans",
        "string_ord_leq::total",
    ] {
        let id =
            catalog_or::provider_owned_id(&env, &lawful_owned, "Core.Classes.LawfulClasses", name)
                .unwrap_or_else(|error| panic!("LawfulClasses-owned String key {name}: {error}"));
        assert!(
            env.env.transparent_body(id).is_some(),
            "{name} must be an owned transparent, checked String-key declaration"
        );
    }
    for class in ["DecEq", "Ord"] {
        let canonical = format!("Core.Classes.LawfulClasses.{class}");
        let class_id = env.globals[&canonical];
        assert!(
            env.class_env.class_by_id(class_id).is_some(),
            "{canonical} must remain a checked class"
        );
        assert!(
            lawful_owned.contains(&class_id),
            "{class} must be the class checked by LawfulClasses"
        );
        let instance = env
            .class_env
            .instance_search(&canonical, "String")
            .unwrap_or_else(|| panic!("{class} String must be a registered dictionary"));
        assert!(
            lawful_owned.contains(&instance),
            "{class} String must be checked in the LawfulClasses roots-loader run"
        );
        assert!(
            env.env.transparent_body(instance).is_some(),
            "{class} String must be an owned transparent dictionary"
        );
    }
    let diagnostic_owned = load_derived_dependencies(&mut env);

    env.elaborate_ken_md_file(CODEC_KEN_MD)
        .expect("Data/Text/Codec.ken.md and every checked fence must elaborate sixth");
    assert_transparent_globals(
        &env,
        &[
            "decode_utf8",
            "byte_is_ascii",
            "ascii_view",
            "decode_utf8::definition",
            "codec_roundtrip_anchor",
            "ascii_view_none",
            "ascii_view_some",
        ],
    );

    env.elaborate_ken_md_file(NUMERIC_KEN_MD)
        .expect("Capability/Parsing/Numeric.ken.md and every checked fence must elaborate seventh");
    assert_transparent_globals(
        &env,
        &[
            "char_to_digit",
            "numeric_error_code",
            "numeric_diagnostic",
            "numeric_argument_origin",
            "numeric_argument_origin_index_faithful",
            "numeric_argument_origin_start_faithful",
            "numeric_argument_origin_end_faithful",
            "parse_digits_at",
            "parse_nat_chars",
            "parse_int_chars",
            "parse_nat",
            "parse_int",
            "decimal_digit_value",
            "decimal_digit_to_char",
            "decimal_digit_to_char::valid",
            "decimal_digit_values",
            "format_digits",
            "parse_formatted_digits",
            "format_digits_roundtrip",
            "show_digits",
        ],
    );
    let diagnostic_id = catalog_or::provider_owned_id(
        &env,
        &diagnostic_owned,
        "Capability.Diagnostics.Core",
        "Diagnostic",
    )
    .expect("Diagnostic must be owned by the same Diagnostics.Core roots load");
    assert!(
        matches!(env.env.lookup(diagnostic_id), Some(Decl::Inductive(_))),
        "owned Diagnostic must be the checked data declaration"
    );
    for name in ["NumericErrorKind", "DecimalDigit"] {
        assert!(
            env.globals.contains_key(name),
            "expected checked data `{name}`"
        );
    }
    assert!(
        !env.globals.contains_key("NumericError"),
        "CC4 must remove the parallel NumericError carrier"
    );
}

#[test]
fn cc2_checked_code_has_zero_axiom_and_zero_trusted_base_delta() {
    for (name, source) in [
        ("StringKeys.ken.md", STRING_KEYS_KEN_MD),
        ("Codec.ken.md", CODEC_KEN_MD),
        ("Numeric.ken.md", NUMERIC_KEN_MD),
    ] {
        let extracted =
            ken_elaborator::literate::extract_ken_md(source).expect("CC2 source must extract");
        assert!(
            !extracted.source.contains("Axiom"),
            "{name}'s tangled checked code must contain no Axiom"
        );
        for range in extracted
            .example_ranges
            .iter()
            .chain(extracted.reject_ranges.iter())
        {
            assert!(
                !source[range.clone()].contains("Axiom"),
                "{name}'s checked example/reject fences must contain no Axiom"
            );
        }
    }

    let mut env = dependency_env();
    env.elaborate_ken_md_file(STRING_BIJECTION_KEN_MD)
        .expect("StringBijection prerequisite must elaborate");
    let before: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    env.elaborate_ken_md_file(STRING_KEYS_KEN_MD)
        .expect("StringKeys.ken.md must elaborate");
    load_derived_dependencies(&mut env);
    env.elaborate_ken_md_file(CODEC_KEN_MD)
        .expect("Codec.ken.md must elaborate");
    env.elaborate_ken_md_file(NUMERIC_KEN_MD)
        .expect("Numeric.ken.md must elaborate");
    let after: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    assert_eq!(
        before, after,
        "CC2's own fences must add no primitive, opaque constant, postulate, or Axiom"
    );
}

#[test]
fn bijection_prerequisite_is_the_single_separately_homed_assumption() {
    let extracted = ken_elaborator::literate::extract_ken_md(STRING_BIJECTION_KEN_MD)
        .expect("StringBijection source must extract");
    assert_eq!(
        extracted
            .source
            .lines()
            .filter(|line| line.starts_with("axiom "))
            .count(),
        1,
        "the prerequisite must contain exactly one named assumption"
    );
    assert!(extracted
        .source
        .contains("axiom string_to_list_char_retraction"));
    assert!(extracted
        .source
        .contains("theorem string_to_list_char_injective"));

    let mut env = dependency_env();
    let before: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    env.elaborate_ken_md_file(STRING_BIJECTION_KEN_MD)
        .expect("StringBijection prerequisite must elaborate");
    let after: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    let delta: Vec<_> = after.difference(&before).copied().collect();
    assert_eq!(
        delta.len(),
        1,
        "the prerequisite must add exactly one trusted entry"
    );
    assert_transparent_globals(&env, &["string_to_list_char_injective"]);
}

#[test]
fn located_numeric_discriminators_and_codec_boundary_are_checked() {
    // MEASURED: the checked owner example uses Derived's private compare_char
    // as the comparator argument of the public list_compare operation.
    // CLAIMED: the concrete alpha/beta String-key order observation survives
    // without a private flat alias.
    // THE GAP: one checked pair does not prove general String ordering.
    let mut owner_env = ElabEnv::new().expect("base environment");
    let derived = "Data.Collections.Derived";
    let derived_owned = owner_env
        .elaborate_module_from_roots(&[catalog_or::catalog_root()], derived)
        .expect("Derived must roots-load with its public dependencies");
    let compare_char_id =
        catalog_or::provider_owned_id(&owner_env, &derived_owned, derived, "compare_char")
            .expect("the private Char comparator must be owned by Derived");
    let compare_provider = "Core.Logic.Compare";
    let result_provider = "Core.Logic.OrdResult";
    let compare_owned = owner_env
        .elaborate_module_from_roots(&[catalog_or::catalog_root()], compare_provider)
        .expect("the public comparison provider must roots-load");
    let result_owned = owner_env
        .elaborate_module_from_roots(&[catalog_or::catalog_root()], result_provider)
        .expect("the public result provider must roots-load");
    let list_compare_id =
        catalog_or::provider_owned_id(&owner_env, &compare_owned, compare_provider, "list_compare")
            .expect("list_compare must belong to its public provider");
    let ord_result_leq_id =
        catalog_or::provider_owned_id(&owner_env, &result_owned, result_provider, "ord_result_leq")
            .expect("ord_result_leq must belong to its public provider");
    assert_ne!(
        owner_env.globals.get("compare_char").copied(),
        Some(compare_char_id),
        "compare_char must not be a flat client alias"
    );
    let example_name = "derived_example_string_key_order_alpha_beta";
    assert!(
        !owner_env.globals.contains_key(example_name)
            && !owner_env
                .globals
                .contains_key(&format!("{derived}.{example_name}")),
        "the owner example must not be a provider declaration or public export"
    );
    let trust_before: BTreeSet<_> = owner_env.env.trusted_base().into_iter().collect();
    owner_env
        .execute_loaded_entry_checked_fences(derived)
        .expect("Derived owner examples must check");
    assert_eq!(
        owner_env
            .env
            .trusted_base()
            .into_iter()
            .collect::<BTreeSet<_>>(),
        trust_before,
        "the checked example must not add trust"
    );
    assert_eq!(
        catalog_or::provider_owned_id(&owner_env, &derived_owned, derived, "compare_char"),
        Ok(compare_char_id),
        "fences must retain the same provider-owned comparator"
    );
    let example_id = *owner_env
        .globals
        .get(example_name)
        .expect("owner example must check by its local identity");
    assert!(!derived_owned.contains(&example_id));
    assert!(!owner_env
        .globals
        .contains_key(&format!("{derived}.{example_name}")));
    let (_, example_body) = owner_env
        .env
        .transparent_body(example_id)
        .expect("owner example must be a checked transparent definition");
    fn applied(term: &Term) -> (&Term, Vec<&Term>) {
        let mut head = term;
        let mut args = Vec::new();
        while let Term::App(function, arg) = head {
            args.push(arg.as_ref());
            head = function.as_ref();
        }
        args.reverse();
        (head, args)
    }
    let (project_head, project_args) = applied(&example_body);
    assert_eq!(*project_head, Term::const_(ord_result_leq_id, vec![]));
    assert_eq!(project_args.len(), 1, "order must project one comparison");
    let (compare_head, compare_args) = applied(project_args[0]);
    assert_eq!(*compare_head, Term::const_(list_compare_id, vec![]));
    assert_eq!(
        compare_args.len(),
        4,
        "list comparison needs type, comparator and two lists"
    );
    assert_eq!(
        *compare_args[1],
        Term::const_(compare_char_id, vec![]),
        "the actual list comparator must be Derived-owned compare_char"
    );
    let mut order_store = make_store(&owner_env);
    let order_value = eval(&[], &example_body, &owner_env.env, &mut order_store);
    assert!(
        bool_value(&owner_env, &order_value),
        "String ordering must be lexicographic"
    );

    let (mut env, diagnostic_owned) = full_env();
    assert_transparent_globals(&env, &["ascii_view_none", "ascii_view_some"]);
    for declaration in [
        "const cc2_string_key_equal_compute : Bool = list_eq Char eqChar (string_to_list_char \"alpha\") (string_to_list_char \"alpha\")",
        "const cc2_string_key_distinct_compute : Bool = list_eq Char eqChar (string_to_list_char \"alpha\") (string_to_list_char \"beta\")",
    ] {
        env.elaborate_decl(declaration)
            .expect("equivalent String-key discriminator must elaborate");
    }
    let diagnostic_provider = "Capability.Diagnostics.Core";
    let owned_diagnostic_constructor = |family: &str, name: &str| {
        let family_id =
            catalog_or::provider_owned_id(&env, &diagnostic_owned, diagnostic_provider, family)
                .unwrap_or_else(|error| panic!("{family} must be Diagnostics.Core-owned: {error}"));
        // Constructors inherit ownership from their checked parent data declaration.
        let constructor_ids: Vec<_> = env
            .env
            .inductive(family_id)
            .expect("the owned constructor parent must be an inductive")
            .constructors
            .iter()
            .map(|constructor| constructor.id)
            .collect();
        catalog_or::provider_owned_id(&env, &constructor_ids, diagnostic_provider, name)
            .unwrap_or_else(|error| {
                panic!("{name} must be a constructor of provider-owned {family}: {error}")
            })
    };
    let mk_diagnostic_id = owned_diagnostic_constructor("Diagnostic", "MkDiagnostic");
    let argument_origin_id = owned_diagnostic_constructor("Origin", "ArgumentOrigin");
    let mk_byte_range_id = owned_diagnostic_constructor("ByteRange", "MkByteRange");
    let mk_diagnostic_code_id = owned_diagnostic_constructor("DiagnosticCode", "MkDiagnosticCode");
    fn owned_ctor_args(value: &EvalVal, expected: GlobalId) -> &[EvalVal] {
        match value {
            EvalVal::Ctor { id, args, .. } if *id == expected => args.as_ref().as_slice(),
            other => panic!("expected provider-owned constructor {expected:?}, got {other:?}"),
        }
    }
    let mut store = make_store(&env);

    assert!(
        bool_value(
            &env,
            &eval_global(&env, &mut store, "cc2_string_key_equal_compute")
        ),
        "equal String keys must compare equal"
    );
    assert!(
        !bool_value(
            &env,
            &eval_global(&env, &mut store, "cc2_string_key_distinct_compute")
        ),
        "distinct String keys must compare unequal"
    );
    let zero = eval_global(&env, &mut store, "digit_zero_result");
    assert_eq!(small_int(ctor_args(&env, &zero, "Some").last().unwrap()), 0);
    let nine = eval_global(&env, &mut store, "digit_nine_result");
    assert_eq!(small_int(ctor_args(&env, &nine, "Some").last().unwrap()), 9);
    let letter = eval_global(&env, &mut store, "letter_digit_result");
    ctor_args(&env, &letter, "None");

    let parsed = eval_global(&env, &mut store, "parsed_decimal_result");
    assert_eq!(
        small_int(ctor_args(&env, &parsed, "Ok").last().unwrap()),
        123
    );
    let negative = eval_global(&env, &mut store, "parsed_negative_result");
    assert_eq!(
        small_int(ctor_args(&env, &negative, "Ok").last().unwrap()),
        -42
    );

    for (name, expected_code, expected_position) in [
        ("empty_input_result", "text.numeric.empty-input", 0),
        ("bad_digit_result", "text.numeric.invalid-digit", 2),
    ] {
        let result = eval_global(&env, &mut store, name);
        let diagnostic = ctor_args(&env, &result, "Err").last().unwrap();
        let fields = owned_ctor_args(diagnostic, mk_diagnostic_id);
        let origin = owned_ctor_args(&fields[0], argument_origin_id);
        assert_eq!(nat_count(&env, &origin[0]), 2);
        let range = owned_ctor_args(&origin[1], mk_byte_range_id);
        assert_eq!(nat_count(&env, &range[0]), expected_position);
        assert_eq!(nat_count(&env, &range[1]), expected_position);
        let code = owned_ctor_args(&fields[1], mk_diagnostic_code_id);
        assert_eq!(code.last(), Some(&EvalVal::Str(expected_code.into())));
    }

    let ascii = eval_global(&env, &mut store, "ascii_a_view");
    assert_eq!(
        ctor_args(&env, &ascii, "Some").last(),
        Some(&EvalVal::Bool(true))
    );
    let missing = eval_global(&env, &mut store, "ascii_a_missing_view");
    ctor_args(&env, &missing, "None");
    let non_ascii = eval_global(&env, &mut store, "utf8_lead_view");
    assert_eq!(
        ctor_args(&env, &non_ascii, "Some").last(),
        Some(&EvalVal::Bool(false))
    );
}

/// Promise class: normative compatibility vector (§59.10, from the seed's
/// tables). Measured: the evaluated text of each number is its ordinary
/// numeral, and `0` below zero. Claimed: `render_decimal` has no upper bound.
/// The gap: these are ten numbers from zero up and two below it, not every one.
/// The long product is (10^1000 - 1)^2, whose digits follow from arithmetic.
#[test]
fn render_decimal_is_exact_on_both_sides_of_sixteen_digits() {
    const TEN_TO_16: u128 = 10_000_000_000_000_000;
    let mut rows: Vec<(String, String)> = [
        0,
        9,
        10,
        120,
        TEN_TO_16 - 1,
        TEN_TO_16,
        10 * TEN_TO_16 - 1,
        10 * TEN_TO_16,
        1 << 64,
    ]
    .iter()
    .map(|number: &u128| (number.to_string(), number.to_string()))
    .collect();
    let nines = "9".repeat(1000);
    rows.push((
        format!("(mul_int {nines} {nines})"),
        format!("{}8{}1", "9".repeat(999), "0".repeat(999)),
    ));
    for below in ["1", "18446744073709551616"] {
        rows.push((format!("(sub_int 0 {below})"), "0".to_owned()));
    }
    let mut env = ElabEnv::new().expect("prelude");
    env.elaborate_module_from_roots(&[catalog_or::catalog_root()], "Capability.Parsing.Numeric")
        .expect("Numeric must roots-load");
    let mut source = String::from("import Capability.Parsing.Numeric (render_decimal)\n");
    for (row, (number, _)) in rows.iter().enumerate() {
        source.push_str(&format!(
            "const row_{row} : Bytes = bytes_encode (list_char_to_string (render_decimal {number}))\n"
        ));
    }
    env.elaborate_file(&source).expect("rows elaborate");
    let mut store = make_store(&env);
    let mut wrong = Vec::new();
    for (row, (number, text)) in rows.iter().enumerate() {
        let EvalVal::Bytes(got) = eval_global(&env, &mut store, &format!("row_{row}")) else {
            panic!("row {row} must evaluate to Bytes");
        };
        let got = String::from_utf8_lossy(&got).into_owned();
        if got != *text {
            wrong.push(format!("{number:.40}: got {got:.40}, want {text:.40}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn verified_roundtrip_stays_structural_and_key_instances_stay_out_of_numeric() {
    let extracted = ken_elaborator::literate::extract_ken_md(NUMERIC_KEN_MD)
        .expect("Numeric.ken.md must extract");
    let checked = extracted.source;
    assert!(checked.contains("theorem format_digits_roundtrip"));
    assert!(!checked.contains("instance DecEq String"));
    assert!(!checked.contains("instance Ord String"));
    assert!(!checked.contains("Bytes↔List"));
    assert!(
        !checked.contains("Equal String"),
        "Numeric must not claim a universal String-crossing round trip"
    );
}
