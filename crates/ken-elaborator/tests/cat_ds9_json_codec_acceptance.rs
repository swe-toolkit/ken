//! DS-9 (`Json` codec) D1-D2 acceptance plus the bounded D3 decoder probe.
//!
//! AC-1 binds the ordinary nested-inductive `Json` signature. AC-2 binds the
//! structural `List Char` cursor dictionary, its concrete behavior, its four
//! transparent proof witnesses, and a zero-`trusted_base()` delta. The D3 probe
//! measures only whether a real recursive decoder can construct both nested
//! list result shapes; it makes no production codec or theorem claim.

#[path = "support/catalog_or.rs"]
mod catalog_or;

use std::collections::{BTreeMap, BTreeSet};

use ken_elaborator::{ElabEnv, ElabError, NumericLitVal};
use ken_interp::eval::{eval, EvalStore, EvalVal, ListCharIds};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const JSON_MODULE: &str = "Data.Serialization.Json";
const JSON_PUBLIC_IMPORT: &str = r#"
import Data.Serialization.Json
  (Json,
    JsonNumeric,
    JsonInt,
    JsonFloat,
    JsonNull,
    JsonBool,
    JsonNumber,
    JsonString,
    JsonArray,
    JsonObject,
    char_cursor_ops,
    char_cursor_peek_has_remaining,
    char_cursor_advance_progress,
    char_cursor_end_valid,
    char_cursor_laws)
"#;
const CURSOR_PUBLIC_IMPORT: &str = r#"
import Capability.Parsing.Cursor
  (CursorAdvanceProgress,
    CursorEndValid,
    CursorLaws,
    CursorPeekHasRemaining,
    cursor_advance,
    cursor_locate,
    cursor_peek,
    cursor_remaining)
"#;

fn json_env() -> (ElabEnv, BTreeSet<GlobalId>) {
    let mut env = ElabEnv::new().expect("base environment");
    for provider in ["Data.Collections.Derived", "Capability.Parsing.Cursor"] {
        env.elaborate_module_from_roots(&[catalog_or::catalog_root()], provider)
            .unwrap_or_else(|error| panic!("Json provider {provider} must roots-load: {error:?}"));
    }
    let trusted_before = env.env.trusted_base().into_iter().collect();
    assert!(
        !env.globals.contains_key("length"),
        "Json's Derived import must supply length rather than an ambient alias"
    );
    env.elaborate_module_from_roots(&[catalog_or::catalog_root()], JSON_MODULE)
        .expect("Data.Serialization.Json must roots-load through declared imports");
    (env, trusted_before)
}

fn global_id(env: &ElabEnv, name: &str) -> GlobalId {
    env.globals
        .get(name)
        .copied()
        .or_else(|| env.globals.get(&format!("{JSON_MODULE}.{name}")).copied())
        .unwrap_or_else(|| panic!("missing `{name}` global"))
}

fn ctor_args<'a>(env: &ElabEnv, value: &'a EvalVal, name: &str) -> &'a [EvalVal] {
    let expected = global_id(env, name);
    match value {
        EvalVal::Ctor { id, args, .. } if *id == expected => args.as_ref().as_slice(),
        other => panic!("expected `{name}`, got {other:?}"),
    }
}

fn assert_transparent_global(env: &ElabEnv, name: &str) {
    let id = global_id(env, name);
    assert!(
        matches!(env.env.lookup(id), Some(Decl::Transparent { .. })),
        "`{name}` must be a real transparent, kernel-checked global"
    );
}

fn transparent_body_is_saturated_provider_application(
    env: &ElabEnv,
    consumer: GlobalId,
    provider: GlobalId,
) -> bool {
    let provider_type = match env.env.lookup(provider) {
        Some(Decl::Transparent { ty, .. }) => ty,
        _ => return false,
    };
    let mut arity = 0;
    let mut current_type = provider_type;
    while let Term::Pi(_, body) = current_type {
        arity += 1;
        current_type = body;
    }
    if arity == 0 {
        return false;
    }

    let Some((_, body)) = env.env.transparent_body(consumer) else {
        return false;
    };
    let mut current = &body;
    while let Term::Lam(_, body) = current {
        current = body;
    }
    let mut argument_count = 0;
    while let Term::App(function, _) = current {
        argument_count += 1;
        current = function;
    }
    argument_count == arity && matches!(current, Term::Const { id, .. } if *id == provider)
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
    let mut store = EvalStore::new();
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
        Some(Decl::Transparent { body, .. }) => eval(&[], body, &env.env, store),
        other => panic!("`{name}` must be transparent, got {other:?}"),
    }
}

fn nat_count(env: &ElabEnv, value: &EvalVal) -> u64 {
    match value {
        EvalVal::Ctor { id, args, .. } if *id == env.prelude_env.zero_id && args.is_empty() => 0,
        EvalVal::Ctor { id, args, .. } if *id == env.prelude_env.suc_id && args.len() == 1 => {
            1 + nat_count(env, &args[0])
        }
        other => panic!("expected Nat, got {other:?}"),
    }
}

fn list_char_codepoints(env: &ElabEnv, value: &EvalVal) -> Vec<u32> {
    let mut out = Vec::new();
    let mut current = value.clone();
    loop {
        match &current {
            EvalVal::Ctor { id, .. } if *id == env.prelude_env.nil_id => return out,
            EvalVal::Ctor { id, args, .. } if *id == env.prelude_env.cons_id => {
                match &args[1] {
                    EvalVal::Int(n) => out.push(*n as u32),
                    other => panic!("expected Int-typed Char, got {other:?}"),
                }
                current = args[2].clone();
            }
            other => panic!("expected List Char, got {other:?}"),
        }
    }
}

fn list_count(env: &ElabEnv, value: &EvalVal) -> u64 {
    match value {
        EvalVal::Ctor { id, .. } if *id == env.globals["Nil"] => 0,
        EvalVal::Ctor { id, args, .. } if *id == env.globals["Cons"] && args.len() >= 3 => {
            1 + list_count(env, &args[2])
        }
        other => panic!("expected List, got {other:?}"),
    }
}

fn assert_positivity_violation(source: &str, shape: &str) {
    let mut env = ElabEnv::new().expect("base environment");
    env.elaborate_module_from_roots(&[catalog_or::catalog_root()], "Core.Logic.EmptyDec")
        .expect("checked Empty provider must load before the negative shape");
    match env.elaborate_file(source) {
        Err(ElabError::KernelRejected {
            error: KernelError::PositivityViolation(message),
            ..
        }) => assert!(
            message.contains("non-strictly-positive occurrence"),
            "{shape} must fail at positivity admission, got {message:?}"
        ),
        other => panic!("{shape} must reject with PositivityViolation, got {other:?}"),
    }
}

#[test]
fn json_roots_loads_from_only_its_declared_imports() {
    // Durable invariant (AC-SELF-SUFFICIENT).
    // MEASURED: a fresh base environment roots-loads only the Json module and
    // resolves its complete dependency closure. CLAIMED: the package declares
    // every import it needs. THE GAP: the two provider-removal probes are D0
    // evidence; this committed test guards the positive production path.
    let mut env = ElabEnv::new().expect("base environment");
    assert!(!env.globals.contains_key("length"));
    assert!(!env.globals.contains_key("CursorOps"));
    env.elaborate_module_from_roots(&[catalog_or::catalog_root()], JSON_MODULE)
        .expect("Json must roots-load without an acceptance-fixture preload");
    assert!(env.globals.contains_key("Data.Serialization.Json.Json"));
    assert!(env
        .globals
        .contains_key("Data.Serialization.Json.char_cursor_laws"));
}

#[test]
fn intrinsic_all_lift_admits_public_json_nested_pair_and_direct_list_control() {
    // Durable invariant (KERNEL-INTRINSIC-ALL-LIFT-NESTED-POSITIVE).
    // MEASURED: the checked elaborator constructs match methods for both the
    // direct List Self path and public Json's List (Pair String Self) path.
    // CLAIMED: guest-path recovery follows every already-admitted positive
    // recursive shape after aligning its field term to WHNF. THE GAP: this
    // checks method admission, not runtime use of the generated IH.
    let (mut env, trusted_before) = json_env();
    env.elaborate_file(
        r#"
        data DirectListJson : Type where {
          DirectListNull : DirectListJson;
          DirectListValues : List DirectListJson → DirectListJson
        }

        fn direct_list_match (value : DirectListJson) : Nat =
          match value {
            DirectListNull ↦ Zero;
            DirectListValues values ↦ Zero
          }
        "#,
    )
    .expect("the established direct List Self match must remain admitted");

    env.elaborate_file(&format!(
        r#"{JSON_PUBLIC_IMPORT}
        fn nested_list_pair_match (value : Json) : Nat =
          match value {{
            JsonNull ↦ Zero;
            JsonBool flag ↦ Zero;
            JsonNumber number ↦ Zero;
            JsonString string ↦ Zero;
            JsonArray values ↦ Zero;
            JsonObject members ↦ Zero
          }}
        "#
    ))
    .expect("public Json's nested List (Pair String Self) match must elaborate");

    let trusted_after: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    assert_eq!(
        trusted_after, trusted_before,
        "positive guest-path alignment must add zero trusted declarations"
    );
}

#[test]
fn intrinsic_all_lift_direct_pi_domain_remains_rejected() {
    // Durable invariant. MEASURED: the direct negative occurrence reaches the
    // named positivity error. CLAIMED: WHNF alignment cannot cross a Pi domain.
    // THE GAP: the former-nested sibling is exercised independently below.
    assert_positivity_violation(
        r#"
        import Core.Logic.EmptyDec (Empty as CheckedEmpty)
        data DirectNegative : Type where {
          MkDirectNegative : (DirectNegative → CheckedEmpty) → DirectNegative
        }
        "#,
        "direct Pi-domain recursive occurrence",
    );
}

#[test]
fn intrinsic_all_lift_former_nested_pi_domain_remains_rejected() {
    // Durable invariant. MEASURED: the exact outer-List/transparent-Pair path
    // rejects when Self moves into Pair's inner Pi domain. CLAIMED: only an
    // existing positive RecursiveShape edge can reach guest recovery. THE GAP:
    // other unknown/non-positive former positions remain in the established
    // nested-inductives corpus rather than being restated here.
    assert_positivity_violation(
        r#"
        import Core.Logic.EmptyDec (Empty as CheckedEmpty)
        data FormerNestedNegative : Type where {
          MkFormerNestedNegative
            : List (Pair (FormerNestedNegative → CheckedEmpty) Unit)
            → FormerNestedNegative
        }
        "#,
        "former-nested Pi-domain recursive occurrence",
    );
}

#[test]
fn json_and_all_six_constructors_are_real_globals() {
    // Normative compatibility vector (AC-1): names, ownership, order, and the
    // complete field telescope are public. In particular, checking the field
    // terms prevents a non-recursive `List Bool` from masquerading as the
    // required `List Json` array carrier.
    let (mut env, trusted_before) = json_env();
    let trusted_after: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    let new_trust_names: BTreeSet<_> = trusted_after
        .difference(&trusted_before)
        .map(|id| match env.env.lookup(*id) {
            Some(Decl::Opaque { name, .. }) => name.clone(),
            other => panic!("new trusted entry {id:?} must be named and opaque, got {other:?}"),
        })
        .collect();
    assert!(
        new_trust_names.is_empty(),
        "the Json carrier, character cursor, and cursor laws must add zero qualified-name \
         trusted declarations, got {new_trust_names:?}"
    );

    let json_id = global_id(&env, "Json");
    let declaration = env
        .env
        .inductive(json_id)
        .expect("`Json` must be an inductive family");
    assert_eq!(
        declaration.constructors.len(),
        6,
        "`Json` must have exactly six constructors"
    );

    let global = |name: &str| {
        *env.globals
            .get(name)
            .unwrap_or_else(|| panic!("missing `{name}` prelude global"))
    };
    let bool_type = Term::indformer(global("Bool"), vec![]);
    let int_type = Term::const_(global("Int"), vec![]);
    let float_type = Term::const_(global("Float"), vec![]);
    let string_type = Term::const_(global("String"), vec![]);
    let json_type = Term::indformer(json_id, vec![]);
    let numeric_id = global_id(&env, "JsonNumeric");
    let numeric_type = Term::indformer(numeric_id, vec![]);
    let list_type = Term::indformer(global("List"), vec![]);
    let pair_type = Term::const_(global("Pair"), vec![]);
    let list_json = Term::app(list_type.clone(), json_type.clone());
    let pair_string_json = Term::app(Term::app(pair_type, string_type.clone()), json_type.clone());
    let list_pair_string_json = Term::app(list_type, pair_string_json);

    for (expected_index, (name, signature, expected_args)) in [
        ("JsonNull", "JsonNull : Json", vec![]),
        ("JsonBool", "JsonBool : Bool → Json", vec![bool_type]),
        (
            "JsonNumber",
            "JsonNumber : JsonNumeric → Json",
            vec![numeric_type],
        ),
        (
            "JsonString",
            "JsonString : String → Json",
            vec![string_type],
        ),
        ("JsonArray", "JsonArray : List Json → Json", vec![list_json]),
        (
            "JsonObject",
            "JsonObject : List (Pair String Json) → Json",
            vec![list_pair_string_json],
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let constructor_id = global_id(&env, name);
        let (owner, actual_index) = env
            .env
            .constructor(constructor_id)
            .unwrap_or_else(|| panic!("`{name}` must be a registered constructor"));
        assert_eq!(owner.id, json_id, "`{name}` must belong to `Json`");
        assert_eq!(
            actual_index, expected_index,
            "`{name}` must retain its declared constructor position"
        );
        assert_eq!(
            owner.constructors[actual_index].args, expected_args,
            "`{name}` must retain the field shape `{signature}`"
        );
    }

    // Normative compatibility vector (spec 71 §1.1): the shared number
    // payload is one tagged family with exactly an exact-Int case and a
    // binary64 case, in that order, each storing its primitive unchanged.
    let numeric = env
        .env
        .inductive(numeric_id)
        .expect("`JsonNumeric` must be an inductive family");
    assert_eq!(
        numeric.constructors.len(),
        2,
        "`JsonNumeric` must have exactly two constructors"
    );
    for (expected_index, (name, signature, expected_args)) in [
        ("JsonInt", "JsonInt : Int → JsonNumeric", vec![int_type]),
        (
            "JsonFloat",
            "JsonFloat : Float → JsonNumeric",
            vec![float_type],
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let constructor_id = global_id(&env, name);
        let (owner, actual_index) = env
            .env
            .constructor(constructor_id)
            .unwrap_or_else(|| panic!("`{name}` must be a registered constructor"));
        assert_eq!(
            owner.id, numeric_id,
            "`{name}` must belong to `JsonNumeric`"
        );
        assert_eq!(
            actual_index, expected_index,
            "`{name}` must retain its declared constructor position"
        );
        assert_eq!(
            owner.constructors[actual_index].args, expected_args,
            "`{name}` must retain the field shape `{signature}`"
        );
    }

    // Durable invariant (AC-2): the dictionary and each component proof are
    // transparent checked terms. A proof replaced by `Axiom` changes the
    // trusted-base set above; an unresolved hole prevents package elaboration.
    for name in [
        "char_cursor_ops",
        "char_cursor_peek_has_remaining",
        "char_cursor_advance_progress",
        "char_cursor_end_valid",
        "char_cursor_laws",
    ] {
        assert_transparent_global(&env, name);
    }
    for name in [
        "char_cursor_remaining",
        "char_cursor_peek",
        "char_cursor_advance",
        "char_cursor_locate",
    ] {
        assert_transparent_global(&env, name);
    }

    // Durable invariant. MEASURED: the base environment supplies no flat alias,
    // and the roots-loaded Json source elaborates `char_cursor_remaining` as a
    // transparent
    // wrapper whose complete application spine is headed by the exact canonical
    // base List `length` identity, re-exported by Derived, at its checked arity.
    // CLAIMED: the shipped Json cursor uses that selective import rather than
    // the retired Cursor helper or an ambient alias. THE GAP: this structural
    // body-shape pin does not by itself prove runtime reduction; the concrete
    // dictionary observations below independently exercise that behavior.
    let length = catalog_or::list_length_via_derived_reexport(&mut env);
    assert_eq!(length, env.globals["Data.Collections.List.length"]);
    assert!(
        transparent_body_is_saturated_provider_application(
            &env,
            env.globals[&format!("{JSON_MODULE}.char_cursor_remaining")],
            length,
        ),
        "Json char_cursor_remaining must be headed by a saturated application of the \
         exact base List length provider"
    );

    // Durable invariant (AC-2): re-check every law witness at its literal
    // public type, independently of its declaration annotation.
    for declaration in [
        r#"theorem ds9_cursor_peek_law
             : CursorPeekHasRemaining (List Char) Char Nat char_cursor_ops =
           char_cursor_peek_has_remaining"#,
        r#"theorem ds9_cursor_advance_law
             : CursorAdvanceProgress (List Char) Char Nat char_cursor_ops =
           char_cursor_advance_progress"#,
        r#"theorem ds9_cursor_end_law
             : CursorEndValid (List Char) Char Nat char_cursor_ops =
           char_cursor_end_valid"#,
        r#"theorem ds9_cursor_laws
             : CursorLaws (List Char) Char Nat char_cursor_ops =
           char_cursor_laws"#,
    ] {
        env.elaborate_file(&format!(
            "{JSON_PUBLIC_IMPORT}\n{CURSOR_PUBLIC_IMPORT}\n{declaration}"
        ))
        .unwrap_or_else(|error| panic!("cursor acceptance probe must elaborate: {error:?}"));
    }

    // Durable invariant (AC-2): exercise the actual dictionary on non-empty
    // and empty input. These probes call the generic selectors, not the
    // implementation helpers directly.
    let cursor_behavior_source = r#"
        const ds9_cursor_input : List Char =
          Cons Char (65 : Int) (Cons Char (66 : Int) (Nil Char))
        const ds9_cursor_remaining_result : Nat =
          cursor_remaining (List Char) Char Nat char_cursor_ops ds9_cursor_input
        const ds9_cursor_location_result : Nat =
          cursor_locate (List Char) Char Nat char_cursor_ops ds9_cursor_input
        const ds9_cursor_peek_result : Option Char =
          cursor_peek (List Char) Char Nat char_cursor_ops ds9_cursor_input
        const ds9_cursor_advance_result : List Char =
          cursor_advance (List Char) Char Nat char_cursor_ops ds9_cursor_input
        const ds9_cursor_empty : List Char = Nil Char
        const ds9_cursor_empty_remaining_result : Nat =
          cursor_remaining (List Char) Char Nat char_cursor_ops ds9_cursor_empty
        const ds9_cursor_empty_location_result : Nat =
          cursor_locate (List Char) Char Nat char_cursor_ops ds9_cursor_empty
        const ds9_cursor_empty_peek_result : Option Char =
          cursor_peek (List Char) Char Nat char_cursor_ops ds9_cursor_empty
        const ds9_cursor_empty_advance_result : List Char =
          cursor_advance (List Char) Char Nat char_cursor_ops ds9_cursor_empty
        "#;
    env.elaborate_file(&format!(
        "{JSON_PUBLIC_IMPORT}\n{CURSOR_PUBLIC_IMPORT}\n{cursor_behavior_source}"
    ))
    .expect("cursor behavior fixtures must elaborate");

    let mut store = make_store(&env);
    assert_eq!(
        nat_count(
            &env,
            &eval_global(&env, &mut store, "ds9_cursor_remaining_result")
        ),
        2
    );
    assert_eq!(
        nat_count(
            &env,
            &eval_global(&env, &mut store, "ds9_cursor_location_result")
        ),
        2
    );

    let peek = eval_global(&env, &mut store, "ds9_cursor_peek_result");
    match peek {
        EvalVal::Ctor { id, args, .. } if id == env.globals["Some"] => {
            assert!(matches!(args[1], EvalVal::Int(65)));
        }
        other => panic!("non-empty cursor must peek `Some 65`, got {other:?}"),
    }
    assert_eq!(
        list_char_codepoints(
            &env,
            &eval_global(&env, &mut store, "ds9_cursor_advance_result")
        ),
        vec![66]
    );
    assert_eq!(
        nat_count(
            &env,
            &eval_global(&env, &mut store, "ds9_cursor_empty_remaining_result")
        ),
        0
    );
    assert_eq!(
        nat_count(
            &env,
            &eval_global(&env, &mut store, "ds9_cursor_empty_location_result")
        ),
        0
    );
    let empty_peek = eval_global(&env, &mut store, "ds9_cursor_empty_peek_result");
    assert!(
        matches!(empty_peek, EvalVal::Ctor { id, .. } if id == env.globals["None"]),
        "empty cursor must peek `None`, got {empty_peek:?}"
    );
    assert_eq!(
        list_char_codepoints(
            &env,
            &eval_global(&env, &mut store, "ds9_cursor_empty_advance_result")
        ),
        Vec::<u32>::new()
    );
}

#[test]
fn json_size_consumes_array_and_pair_nested_object_results() {
    // Durable invariant (D3+ nested-fold floor).
    // MEASURED: the checked Json-owner example evaluates the real private fold
    // on a mixed object/array to five nodes. CLAIMED: the direct List Json and
    // nested List (Pair String Json) results both contribute through the checked
    // carrier. THE GAP: one concrete nested value does not establish every
    // recursive case, the blocked JsonNumber formatter, or the complete codec.
    fn mentions(term: &Term, expected: GlobalId) -> bool {
        let here = match term {
            Term::Const { id, .. } | Term::IndFormer { id, .. } | Term::Constructor { id, .. } => {
                *id == expected
            }
            Term::Elim { fam, .. } => *fam == expected,
            _ => false,
        };
        here || term
            .children()
            .iter()
            .any(|child| mentions(child, expected))
    }

    let (mut env, trusted_before) = json_env();
    let owned = env
        .elaborate_module_from_roots(&[catalog_or::catalog_root()], JSON_MODULE)
        .expect("the checked Json owner must retain its identities");
    let json_size = catalog_or::provider_owned_id(&env, &owned, JSON_MODULE, "json_size")
        .expect("the Json provider must own its private size fold");
    let json = catalog_or::provider_owned_id(&env, &owned, JSON_MODULE, "Json")
        .expect("the Json provider must own its carrier");
    let constructors = env
        .env
        .inductive(json)
        .expect("Json must be an inductive family")
        .constructors
        .iter()
        .map(|constructor| constructor.id)
        .collect::<Vec<_>>();
    let array = catalog_or::provider_owned_id(&env, &constructors, JSON_MODULE, "JsonArray")
        .expect("JsonArray must belong to the owned Json carrier");
    let object = catalog_or::provider_owned_id(&env, &constructors, JSON_MODULE, "JsonObject")
        .expect("JsonObject must belong to the owned Json carrier");

    env.execute_loaded_entry_checked_fences(JSON_MODULE)
        .expect("Json's nested-size example must check in its defining module");
    assert_eq!(
        env.env.trusted_base().into_iter().collect::<BTreeSet<_>>(),
        trusted_before,
        "the Json example must not extend the trusted base"
    );
    assert_eq!(
        env.elaborate_module_from_roots(&[catalog_or::catalog_root()], JSON_MODULE)
            .expect("Json's owned population must remain available after its examples"),
        owned,
        "Json examples must not change its provider-owned population"
    );
    let example = "json_example_nested_structure_size";
    let example_id = *env
        .globals
        .get(example)
        .expect("the checked Json example must elaborate");
    assert!(
        !owned.contains(&example_id),
        "the example must not be owned by Json"
    );
    assert!(
        !env.globals
            .contains_key(&format!("{JSON_MODULE}.{example}")),
        "the example must not be published as a Json declaration"
    );
    let (_, body) = env
        .env
        .transparent_body(example_id)
        .expect("the checked Json example must have a transparent body");
    let argument = match &body {
        Term::App(function, argument) if matches!(function.as_ref(), Term::Const { id, .. } if *id == json_size) => {
            argument.as_ref()
        }
        other => {
            panic!("the checked example must return the owned json_size application, got {other:?}")
        }
    };
    assert!(
        mentions(argument, object),
        "the fold argument must contain an object"
    );
    assert!(
        mentions(argument, array),
        "the fold argument must contain an array"
    );
    for scalar in ["JsonNull", "JsonBool", "JsonString"] {
        let id = catalog_or::provider_owned_id(&env, &constructors, JSON_MODULE, scalar)
            .unwrap_or_else(|error| panic!("{scalar} must belong to Json: {error}"));
        assert!(
            mentions(argument, id),
            "the fold argument must include {scalar}"
        );
    }

    for private in ["json_size", example] {
        match env.elaborate_file(&format!("import {JSON_MODULE} ({private})")) {
            Err(ElabError::UnboundName { name, .. }) => {
                assert_eq!(name, format!("{JSON_MODULE}.{private}"));
            }
            other => panic!("{JSON_MODULE}.{private} must remain private, got {other:?}"),
        }
    }

    let mut store = make_store(&env);
    assert_eq!(
        nat_count(&env, &eval(&[], &body, &env.env, &mut store)),
        5,
        "Json size must count the object, array, and three scalar child nodes"
    );
}

/// Promise class: durable invariant for the nine private size equations.
/// MEASURED: roots loading installs each law as a transparent, provider-owned
/// kernel declaration; independent clients restate every full proposition and
/// apply the real proof, with raw checked types equal to the provider types.
/// CLAIMED: the package specifies the size fold on every Json constructor and
/// right-successor addition without a new assumption or public name. THE GAP:
/// the contract is now spelled in the provider's example fence, separately
/// elaborated from the law; raw type equality catches binder/endpoint changes.
/// Separate production-operand mutations exercise the computation.
#[test]
fn json_size_constructor_equations_are_private_checked_propositions() {
    let (mut env, trust_before) = json_env();
    let owned = env
        .elaborate_module_from_roots(&[catalog_or::catalog_root()], JSON_MODULE)
        .expect("Json owner must retain its checked identities");
    assert_eq!(
        env.env.trusted_base().into_iter().collect::<BTreeSet<_>>(),
        trust_before,
        "Json laws must add no local trust beyond the loaded provider closure"
    );
    env.elaborate_file(JSON_PUBLIC_IMPORT)
        .expect("the existing Json public API must still be importable");

    let laws = [
        "json_nat_add_right_suc",
        "json_size_null",
        "json_size_bool",
        "json_size_number",
        "json_size_string",
        "json_size_array_nil",
        "json_size_array_cons",
        "json_size_object_nil",
        "json_size_object_cons",
    ];
    let prefix = format!("{JSON_MODULE}.");
    let qualified_before: BTreeMap<_, _> = env
        .globals
        .iter()
        .filter(|(name, _)| name.starts_with(&prefix))
        .map(|(name, id)| (name.clone(), *id))
        .collect();
    let mut law_types = BTreeMap::new();
    for name in laws {
        let example = format!("json_example_contract_{name}");
        assert!(
            !env.globals.contains_key(&example),
            "{example} must come from the fence"
        );
        assert!(!qualified_before.contains_key(&format!("{JSON_MODULE}.{example}")));
        let id = catalog_or::provider_owned_id(&env, &owned, JSON_MODULE, name)
            .unwrap_or_else(|error| panic!("{name} must belong to Json: {error}"));
        let Decl::Transparent { ty, .. } = env.env.lookup(id).expect("owned law must exist") else {
            panic!("{name} must be a registered kernel-checked theorem, not an assumption");
        };
        law_types.insert(name, ty.clone());
        match env.elaborate_file(&format!("import {JSON_MODULE} ({name})")) {
            Err(ElabError::UnboundName { name: rejected, .. }) => {
                assert_eq!(rejected, format!("{JSON_MODULE}.{name}"));
            }
            other => panic!("{name} must remain private, got {other:?}"),
        }
    }
    env.execute_loaded_entry_checked_fences(JSON_MODULE)
        .expect("Json's owner-local size contracts must elaborate");
    let qualified_after: BTreeMap<_, _> = env
        .globals
        .iter()
        .filter(|(name, _)| name.starts_with(&prefix))
        .map(|(name, id)| (name.clone(), *id))
        .collect();
    assert_eq!(
        qualified_after, qualified_before,
        "fence cannot change Json-owned ids"
    );
    assert_eq!(
        env.env.trusted_base().into_iter().collect::<BTreeSet<_>>(),
        trust_before,
        "the independently checked clients must not extend the trusted base"
    );
    for (name, actual) in law_types {
        let example = format!("json_example_contract_{name}");
        let example_id = *env
            .globals
            .get(&example)
            .unwrap_or_else(|| panic!("missing {example}"));
        assert!(
            !owned.contains(&example_id),
            "{example} must not be owned by Json"
        );
        let Some(Decl::Transparent { ty: expected, .. }) = env.env.lookup(example_id) else {
            panic!("{example} must have a checked transparent body");
        };
        assert_eq!(
            actual, *expected,
            "{name} must retain its exact checked proposition"
        );
    }
}

#[test]
fn decoder_recursive_reaches_array_and_object_many_branches() {
    // Transition sentinel (D3-probe; retire when the full DS-9 decoder lands).
    // MEASURED: public Decoder composition feeds a recursive decoder over
    // explicit List Char input; the array and object branches execute
    // decoder_many and produce one nested JsonNull each with no input left.
    // CLAIMED: both recursive Json branches are reachable through the public
    // Decoder client surface. THE GAP: these two finite fixtures do not prove
    // a complete codec, a general law, or decoder_map's private behavior.
    let (mut env, trusted_before) = json_env();
    let decoder_module = "Capability.Parsing.Decoder";
    let decoder_owned = env
        .elaborate_module_from_roots(&[catalog_or::catalog_root()], decoder_module)
        .expect("Capability.Parsing.Decoder dependency must roots-load");
    assert_eq!(
        env.env.trusted_base().into_iter().collect::<BTreeSet<_>>(),
        trusted_before,
        "the Decoder client must not extend the trusted base"
    );
    let decoder_public_import = r#"import Capability.Parsing.Decoder
      (Decoder, DecoderResult, Decoded, DecoderFailed,
        decoder_bind, decoder_pure, decoder_satisfy, decoder_many,
        decoder_alt, decoder_recursive)"#;
    let recursive_decoder_source = r#"
        fn ds9_probe_token (code : Int) : Decoder (List Char) Nat Char =
          decoder_satisfy
            (List Char)
            Char
            Nat
            char_cursor_ops
            (\actual. eq_int actual code)

        const ds9_probe_null_decoder : Decoder (List Char) Nat Json =
          decoder_bind
            (List Char)
            Nat
            Char
            Json
            (ds9_probe_token (110 : Int))
            (\ignored. decoder_pure (List Char) Nat Json JsonNull)

        fn ds9_probe_array_decoder
              (recur : Decoder (List Char) Nat Json)
            : Decoder (List Char) Nat Json =
          \cur.
            match ds9_probe_token (91 : Int) cur {
              DecoderFailed err ↦ DecoderFailed (List Char) Nat Json err;
              Decoded open after_open ↦
                match decoder_many
                  (List Char)
                  Char
                  Nat
                  Json
                  char_cursor_ops
                  recur
                  after_open {
                  DecoderFailed err ↦ DecoderFailed (List Char) Nat Json err;
                  Decoded values before_close ↦
                    match ds9_probe_token (93 : Int) before_close {
                      DecoderFailed err ↦ DecoderFailed (List Char) Nat Json err;
                      Decoded close after_close ↦
                        Decoded (List Char) Nat Json (JsonArray values) after_close
                    }
                }
            }

        fn ds9_probe_object_member_decoder
              (recur : Decoder (List Char) Nat Json)
            : Decoder (List Char) Nat (Pair String Json) =
          \cur.
            match ds9_probe_token (34 : Int) cur {
              DecoderFailed err ↦
                DecoderFailed (List Char) Nat (Pair String Json) err;
              Decoded open_quote after_open_quote ↦
                match ds9_probe_token (107 : Int) after_open_quote {
                  DecoderFailed err ↦
                    DecoderFailed (List Char) Nat (Pair String Json) err;
                  Decoded key after_key ↦
                    match ds9_probe_token (34 : Int) after_key {
                      DecoderFailed err ↦
                        DecoderFailed (List Char) Nat (Pair String Json) err;
                      Decoded close_quote after_close_quote ↦
                        match ds9_probe_token (58 : Int) after_close_quote {
                          DecoderFailed err ↦
                            DecoderFailed (List Char) Nat (Pair String Json) err;
                          Decoded colon after_colon ↦
                            match recur after_colon {
                              DecoderFailed err ↦
                                DecoderFailed (List Char) Nat (Pair String Json) err;
                              Decoded value after_value ↦
                                Decoded
                                  (List Char)
                                  Nat
                                  (Pair String Json)
                                  (mk_pair String Json "k" value)
                                  after_value
                            }
                        }
                    }
                }
            }

        fn ds9_probe_object_decoder
              (recur : Decoder (List Char) Nat Json)
            : Decoder (List Char) Nat Json =
          \cur.
            match ds9_probe_token (123 : Int) cur {
              DecoderFailed err ↦ DecoderFailed (List Char) Nat Json err;
              Decoded open after_open ↦
                match decoder_many
                  (List Char)
                  Char
                  Nat
                  (Pair String Json)
                  char_cursor_ops
                  (ds9_probe_object_member_decoder recur)
                  after_open {
                  DecoderFailed err ↦ DecoderFailed (List Char) Nat Json err;
                  Decoded members before_close ↦
                    match ds9_probe_token (125 : Int) before_close {
                      DecoderFailed err ↦ DecoderFailed (List Char) Nat Json err;
                      Decoded close after_close ↦
                        Decoded (List Char) Nat Json (JsonObject members) after_close
                    }
                }
            }

        fn ds9_probe_decoder_layer
              (recur : Decoder (List Char) Nat Json)
            : Decoder (List Char) Nat Json =
          decoder_alt
            (List Char)
            Nat
            Json
            ds9_probe_null_decoder
            (decoder_alt
              (List Char)
              Nat
              Json
              (ds9_probe_array_decoder recur)
              (ds9_probe_object_decoder recur))

        const ds9_probe_decoder : Decoder (List Char) Nat Json =
          decoder_recursive
            (List Char)
            Char
            Nat
            Json
            char_cursor_ops
            ds9_probe_decoder_layer

        const ds9_probe_array_input : List Char =
          Cons
            Char
            (91 : Int)
            (Cons Char (110 : Int) (Cons Char (93 : Int) (Nil Char)))
        const ds9_probe_array_result : DecoderResult (List Char) Nat Json =
          ds9_probe_decoder ds9_probe_array_input

        const ds9_probe_object_input : List Char =
          Cons
            Char
            (123 : Int)
            (Cons
              Char
              (34 : Int)
              (Cons
                Char
                (107 : Int)
                (Cons
                  Char
                  (34 : Int)
                  (Cons
                    Char
                    (58 : Int)
                    (Cons Char (110 : Int) (Cons Char (125 : Int) (Nil Char)))))))
        const ds9_probe_object_result : DecoderResult (List Char) Nat Json =
          ds9_probe_decoder ds9_probe_object_input
        "#;
    env.elaborate_file(&format!(
        "{JSON_PUBLIC_IMPORT}\n{decoder_public_import}\n{recursive_decoder_source}"
    ))
    .expect("real recursive array/object decoder probe must elaborate");

    let decoder_result =
        catalog_or::provider_owned_id(&env, &decoder_owned, decoder_module, "DecoderResult")
            .expect("the Decoder provider must own its result carrier");
    let decoded_constructors = env
        .env
        .inductive(decoder_result)
        .expect("DecoderResult must be an inductive family")
        .constructors
        .iter()
        .map(|constructor| constructor.id)
        .collect::<Vec<_>>();
    let decoded =
        catalog_or::provider_owned_id(&env, &decoded_constructors, decoder_module, "Decoded")
            .expect("Decoded must belong to the owned DecoderResult carrier");
    fn decoded_args(value: &EvalVal, decoded: GlobalId) -> &[EvalVal] {
        match value {
            EvalVal::Ctor { id, args, .. } if *id == decoded => args.as_ref().as_slice(),
            other => panic!("expected owned Decoder.Decoded, got {other:?}"),
        }
    }

    for name in [
        "ds9_probe_array_decoder",
        "ds9_probe_object_member_decoder",
        "ds9_probe_object_decoder",
        "ds9_probe_decoder_layer",
        "ds9_probe_decoder",
    ] {
        assert_transparent_global(&env, name);
    }

    let mut store = make_store(&env);
    let array_result = eval_global(&env, &mut store, "ds9_probe_array_result");
    let array_decoded = decoded_args(&array_result, decoded);
    assert!(
        matches!(&array_decoded[3], EvalVal::Ctor { id, .. } if *id == global_id(&env, "JsonArray")),
        "array fixture must reach the JsonArray decoder_many branch"
    );
    let array_value = ctor_args(&env, &array_decoded[3], "JsonArray");
    assert_eq!(
        list_count(&env, &array_value[0]),
        1,
        "array decoder_many must construct one recursive Json element"
    );
    let null = global_id(&env, "JsonNull");
    let array_child = &ctor_args(&env, &array_value[0], "Cons")[1];
    assert!(
        matches!(array_child, EvalVal::Ctor { id, args, .. } if *id == null && args.is_empty()),
        "array's consumed null token must become JsonNull"
    );
    assert_eq!(
        list_char_codepoints(&env, &array_decoded[4]),
        Vec::<u32>::new(),
        "array fixture must consume its complete input"
    );

    let object_result = eval_global(&env, &mut store, "ds9_probe_object_result");
    let object_decoded = decoded_args(&object_result, decoded);
    assert!(
        matches!(&object_decoded[3], EvalVal::Ctor { id, .. } if *id == global_id(&env, "JsonObject")),
        "object fixture must reach the JsonObject decoder_many branch"
    );
    let object_value = ctor_args(&env, &object_decoded[3], "JsonObject");
    assert_eq!(
        list_count(&env, &object_value[0]),
        1,
        "object decoder_many must construct one recursive key/value member"
    );
    let object_member = &ctor_args(&env, &object_value[0], "Cons")[1];
    let EvalVal::Pair {
        snd: object_child, ..
    } = object_member
    else {
        panic!("object member must contain a Json value, got {object_member:?}");
    };
    assert!(
        matches!(object_child.as_ref(), EvalVal::Ctor { id, args, .. } if *id == null && args.is_empty()),
        "object's consumed null token must become JsonNull"
    );
    assert_eq!(
        list_char_codepoints(&env, &object_decoded[4]),
        Vec::<u32>::new(),
        "object fixture must consume its complete input"
    );
}

const CODEC_MODULE: &str = "Data.Serialization.JsonCodec";

/// Tagged-number client of the token codec: two closed round trips stated
/// against the public law, two closed single-token encodings, and two
/// open functions the interpreter rows below apply to raw payloads.
const TAGGED_NUMBER_CLIENT: &str = r#"
import Data.Serialization.Json
  (Json, JsonNumeric, JsonInt, JsonFloat, JsonNumber)
import Data.Serialization.JsonCodec
  (JsonToken, TokNumber, JsonError, json_encode, json_decode, json_decode_encode)

const exact_int : Int = 9007199254740993
const int_neighbour : Int = 9007199254740992
const fraction : Float = 2.5
const truncated_fraction : Float = 2.0
const float_neighbour : Float = 9007199254740992.0

theorem tagged_exact_int_round_trip
    : Equal
        (Result JsonError Json)
        (json_decode (json_encode (JsonNumber (JsonInt exact_int))))
        (Ok JsonError Json (JsonNumber (JsonInt exact_int))) =
  json_decode_encode (JsonNumber (JsonInt exact_int))

theorem tagged_fraction_round_trip
    : Equal
        (Result JsonError Json)
        (json_decode (json_encode (JsonNumber (JsonFloat fraction))))
        (Ok JsonError Json (JsonNumber (JsonFloat fraction))) =
  json_decode_encode (JsonNumber (JsonFloat fraction))

theorem tagged_exact_int_single_token
    : Equal
        (List JsonToken)
        (json_encode (JsonNumber (JsonInt exact_int)))
        (Cons JsonToken (TokNumber (JsonInt exact_int)) (Nil JsonToken)) =
  Refl

theorem tagged_fraction_single_token
    : Equal
        (List JsonToken)
        (json_encode (JsonNumber (JsonFloat fraction)))
        (Cons JsonToken (TokNumber (JsonFloat fraction)) (Nil JsonToken)) =
  Refl

fn tagged_float_tokens (payload : Float) : List JsonToken =
  json_encode (JsonNumber (JsonFloat payload))

fn tagged_float_round_trip (payload : Float) : Result JsonError Json =
  json_decode (json_encode (JsonNumber (JsonFloat payload)))

fn tagged_int_tokens (payload : Int) : List JsonToken =
  json_encode (JsonNumber (JsonInt payload))

fn tagged_int_round_trip (payload : Int) : Result JsonError Json =
  json_decode (json_encode (JsonNumber (JsonInt payload)))
"#;

fn codec_client_env() -> (ElabEnv, BTreeSet<GlobalId>) {
    let (mut env, _) = json_env();
    let trusted_before: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    env.elaborate_module_from_roots(&[catalog_or::catalog_root()], CODEC_MODULE)
        .expect("Data.Serialization.JsonCodec must roots-load over the tagged carrier");
    assert_eq!(
        env.env.trusted_base().into_iter().collect::<BTreeSet<_>>(),
        trusted_before,
        "loading the codec over the tagged carrier must add no trusted identity"
    );
    (env, trusted_before)
}

/// Apply a one-argument client function to a raw interpreter payload.
fn apply_client(env: &ElabEnv, store: &mut EvalStore, name: &str, payload: EvalVal) -> EvalVal {
    let term = Term::app(Term::const_(env.globals[name], vec![]), Term::Var(0));
    eval(&[payload], &term, &env.env, store)
}

/// The tagged payload inside a singleton `TokNumber` token list.
fn single_token_payload(env: &ElabEnv, tokens: &EvalVal) -> EvalVal {
    let cons = ctor_args(env, tokens, "Cons");
    assert_eq!(
        list_count(env, &cons[2]),
        0,
        "a number must encode as one token"
    );
    let tok_number = env.globals[&format!("{CODEC_MODULE}.TokNumber")];
    match &cons[1] {
        EvalVal::Ctor { id, args, .. } if *id == tok_number => args[0].clone(),
        other => panic!("expected the codec's `TokNumber`, got {other:?}"),
    }
}

/// The tagged payload inside `Ok (JsonNumber payload)`.
fn decoded_number_payload(env: &ElabEnv, result: &EvalVal) -> EvalVal {
    let ok = ctor_args(env, result, "Ok");
    let value = ok.last().expect("Ok carries its value");
    ctor_args(env, value, "JsonNumber")[0].clone()
}

fn float_bits(env: &ElabEnv, numeric: &EvalVal) -> u64 {
    match &ctor_args(env, numeric, "JsonFloat")[0] {
        EvalVal::Float(value) => value.to_bits(),
        other => panic!("JsonFloat must carry a binary64 payload, got {other:?}"),
    }
}

fn int_payload(env: &ElabEnv, numeric: &EvalVal) -> i64 {
    match &ctor_args(env, numeric, "JsonInt")[0] {
        EvalVal::Int(value) => *value,
        other => panic!("JsonInt must carry an exact Int payload, got {other:?}"),
    }
}

/// SOURCE: spec/50-stdlib/71-serialization.md §§1.1–1.3; the two tagged
/// token cases of conformance/stdlib/serialization/seed-json-float-numbers.md,
/// restated here (that seed has no runner and is not executed).
/// PROMISE CLASS: durable invariant.
/// MEASURED: over the roots-loaded codec, closed round trips of
/// `JsonInt 9007199254740993` and `JsonFloat 2.5` check against the public
/// generic law and their single-token encodings check by conversion; Refl
/// claims that the round trip yields `JsonFloat 2.0`, `JsonInt
/// 9007199254740992`, or a `JsonFloat` neighbour are refused. The
/// interpreter encodes and decodes the exact-Int value, the float neighbour
/// 0x4340000000000000, 2.5, negative zero, a NaN with payload bit 1, and
/// positive infinity; each token and decoded value keeps its tag and its
/// exact payload, compared by i64 value or by binary64 bit pattern.
/// CLAIMED: the token codec copies the whole tagged payload, keeps the two
/// tags distinct, and neither normalizes nor refuses non-finite payloads.
/// THE GAP: finite instances do not prove the generic laws (the token-codec
/// target checks those); no JSON text rendering is exercised.
#[test]
fn tagged_number_payloads_are_copied_exactly_through_tokens() {
    let (mut env, trusted_before) = codec_client_env();
    env.elaborate_file(TAGGED_NUMBER_CLIENT)
        .expect("the tagged-number token client must check");
    for name in [
        "tagged_exact_int_round_trip",
        "tagged_fraction_round_trip",
        "tagged_exact_int_single_token",
        "tagged_fraction_single_token",
    ] {
        assert_transparent_global(&env, name);
    }
    assert_eq!(
        env.env.trusted_base().into_iter().collect::<BTreeSet<_>>(),
        trusted_before,
        "the tagged-number client must add no trusted identity"
    );

    // False twins: truncating 2.5 to 2.0, collapsing the exact integer to
    // its binary64 neighbour, or retagging it as a float.
    for (name, claimed) in [
        ("twin_fraction_truncated", "JsonFloat truncated_fraction"),
        ("twin_int_rounded", "JsonInt int_neighbour"),
        ("twin_int_retagged", "JsonFloat float_neighbour"),
    ] {
        let source = if name == "twin_fraction_truncated" {
            "JsonFloat fraction"
        } else {
            "JsonInt exact_int"
        };
        let (mut twin_env, _) = codec_client_env();
        twin_env
            .elaborate_file(TAGGED_NUMBER_CLIENT)
            .expect("client must check before its false twin");
        let twin = format!(
            "{TAGGED_HEADER}\ntheorem {name}\n    : Equal\n        (Result JsonError Json)\n        \
             (json_decode (json_encode (JsonNumber ({source}))))\n        \
             (Ok JsonError Json (JsonNumber ({claimed}))) =\n  Refl\n"
        );
        match twin_env.elaborate_file(&twin) {
            Err(ElabError::TypeMismatch { .. })
            | Err(ElabError::KernelRejected {
                error: KernelError::TypeMismatch { .. },
                ..
            }) => {}
            other => panic!("{name} must be refused as a type mismatch, got {other:?}"),
        }
        assert!(
            !twin_env.globals.contains_key(name),
            "{name} must not be admitted"
        );
    }

    let mut store = make_store(&env);
    let exact: i64 = 9_007_199_254_740_993;
    let tokens = apply_client(&env, &mut store, "tagged_int_tokens", EvalVal::Int(exact));
    assert_eq!(
        int_payload(&env, &single_token_payload(&env, &tokens)),
        exact
    );
    let decoded = apply_client(
        &env,
        &mut store,
        "tagged_int_round_trip",
        EvalVal::Int(exact),
    );
    assert_eq!(
        int_payload(&env, &decoded_number_payload(&env, &decoded)),
        exact,
        "JsonInt must stay exact, not become its binary64 neighbour"
    );

    for (label, bits) in [
        ("binary64 neighbour 2^53", 0x4340_0000_0000_0000_u64),
        ("2.5", 0x4004_0000_0000_0000),
        ("negative zero", 0x8000_0000_0000_0000),
        ("NaN with payload bit 1", 0x7ff8_0000_0000_0001),
        ("positive infinity", 0x7ff0_0000_0000_0000),
    ] {
        let payload = EvalVal::Float(f64::from_bits(bits));
        let tokens = apply_client(&env, &mut store, "tagged_float_tokens", payload.clone());
        assert_eq!(
            float_bits(&env, &single_token_payload(&env, &tokens)),
            bits,
            "{label}: TokNumber must carry the JsonFloat payload bit-for-bit"
        );
        let decoded = apply_client(&env, &mut store, "tagged_float_round_trip", payload);
        assert_eq!(
            float_bits(&env, &decoded_number_payload(&env, &decoded)),
            bits,
            "{label}: decoding must return the same JsonFloat payload bit-for-bit"
        );
    }
}

const TAGGED_HEADER: &str = r#"
import Data.Serialization.Json
  (Json, JsonNumeric, JsonInt, JsonFloat, JsonNumber)
import Data.Serialization.JsonCodec (JsonError, json_encode, json_decode)
"#;
