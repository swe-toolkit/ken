//! I-7 pure `ProcessInput` environment and working-directory projectors.

#[path = "support/catalog_or.rs"]
mod catalog_or;

use std::collections::BTreeSet;

use ken_elaborator::{ElabEnv, NumericLitVal};
use ken_interp::eval::{apply, eval, EvalStore, EvalVal, ListCharIds};
use ken_kernel::{Decl, GlobalId};

const ENVIRONMENT_KEN_MD: &str =
    include_str!("../../../catalog/packages/Capability/Process/Environment.ken.md");
const WORKING_DIRECTORY_KEN_MD: &str =
    include_str!("../../../catalog/packages/Capability/Process/WorkingDirectory.ken.md");

/// The prelude and the modules that Environment imports.
fn provider_env() -> ElabEnv {
    let mut env = ElabEnv::empty().expect("prelude bootstrap");
    for provider in ["Core.Classes.LawfulClasses", "Core.Logic.Transport"] {
        env.elaborate_module_from_roots(&[catalog_or::catalog_root()], provider)
            .unwrap_or_else(|error| panic!("{provider} must roots-load: {error:?}"));
    }
    env
}

fn full_env() -> ElabEnv {
    let mut env = provider_env();
    env.elaborate_ken_md_file(ENVIRONMENT_KEN_MD)
        .expect("Capability.Process.Environment must elaborate over its imports");
    env.elaborate_ken_md_file(WORKING_DIRECTORY_KEN_MD)
        .expect("Capability.Process.WorkingDirectory must elaborate over the prelude");
    env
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

fn constructor_value(id: GlobalId, args: Vec<EvalVal>) -> EvalVal {
    EvalVal::Ctor {
        id,
        args: ken_interp::Fields::new(args),
    }
}

fn eval_global(env: &ElabEnv, store: &mut EvalStore, name: &str) -> EvalVal {
    let id = env.globals[name];
    match env.env.lookup(id) {
        Some(Decl::Transparent { body, .. }) => eval(&[], body, &env.env, store),
        other => panic!("`{name}` must be transparent, got {other:?}"),
    }
}

fn call_global(
    env: &ElabEnv,
    store: &mut EvalStore,
    name: &str,
    arguments: impl IntoIterator<Item = EvalVal>,
) -> EvalVal {
    let mut value = eval_global(env, store, name);
    for argument in arguments {
        value = apply(value, argument, &env.env, store);
    }
    value
}

fn list_value(env: &ElabEnv, values: impl IntoIterator<Item = EvalVal>) -> EvalVal {
    let values: Vec<_> = values.into_iter().collect();
    values.into_iter().rev().fold(
        constructor_value(env.prelude_env.nil_id, vec![EvalVal::Unknown]),
        |tail, head| constructor_value(env.prelude_env.cons_id, vec![EvalVal::Unknown, head, tail]),
    )
}

fn environment_entries(
    env: &ElabEnv,
    pairs: impl IntoIterator<Item = (Vec<u8>, Vec<u8>)>,
) -> EvalVal {
    list_value(
        env,
        pairs.into_iter().map(|(key, value)| {
            constructor_value(
                env.prelude_env.mkprod_id,
                vec![
                    EvalVal::Unknown,
                    EvalVal::Unknown,
                    EvalVal::Bytes(key),
                    EvalVal::Bytes(value),
                ],
            )
        }),
    )
}

fn process_input(
    env: &ElabEnv,
    arguments: impl IntoIterator<Item = Vec<u8>>,
    environment: impl IntoIterator<Item = (Vec<u8>, Vec<u8>)>,
    working_directory: Vec<u8>,
) -> EvalVal {
    constructor_value(
        env.globals["MkProcessInput"],
        vec![
            list_value(env, arguments.into_iter().map(EvalVal::Bytes)),
            environment_entries(env, environment),
            EvalVal::Bytes(working_directory),
        ],
    )
}

fn process_input_fields<'a>(env: &ElabEnv, value: &'a EvalVal) -> &'a [EvalVal] {
    match value {
        EvalVal::Ctor { id, args, .. }
            if *id == env.globals["MkProcessInput"] && args.len() == 3 =>
        {
            args.as_slice()
        }
        other => panic!("expected a fully applied MkProcessInput, got {other:?}"),
    }
}

fn list_bytes(env: &ElabEnv, value: &EvalVal) -> Vec<Vec<u8>> {
    let mut current = value;
    let mut result = Vec::new();
    loop {
        match current {
            EvalVal::Ctor { id, .. } if *id == env.prelude_env.nil_id => return result,
            EvalVal::Ctor { id, args, .. } if *id == env.prelude_env.cons_id => {
                match &args[1] {
                    EvalVal::Bytes(bytes) => result.push(bytes.clone()),
                    other => panic!("expected Bytes list element, got {other:?}"),
                }
                current = &args[2];
            }
            other => panic!("expected List Bytes, got {other:?}"),
        }
    }
}

fn environment_pairs(env: &ElabEnv, value: &EvalVal) -> Vec<(Vec<u8>, Vec<u8>)> {
    let mut current = value;
    let mut result = Vec::new();
    loop {
        match current {
            EvalVal::Ctor { id, .. } if *id == env.prelude_env.nil_id => return result,
            EvalVal::Ctor { id, args, .. } if *id == env.prelude_env.cons_id => {
                match &args[1] {
                    EvalVal::Ctor { id, args, .. }
                        if *id == env.prelude_env.mkprod_id && args.len() == 4 =>
                    {
                        match (&args[2], &args[3]) {
                            (EvalVal::Bytes(key), EvalVal::Bytes(value)) => {
                                result.push((key.clone(), value.clone()));
                            }
                            other => panic!("expected Bytes environment pair, got {other:?}"),
                        }
                    }
                    other => panic!("expected Prod Bytes Bytes, got {other:?}"),
                }
                current = &args[2];
            }
            other => panic!("expected List (Prod Bytes Bytes), got {other:?}"),
        }
    }
}

#[test]
fn both_packages_elaborate_as_transparent_structural_projectors() {
    let env = full_env();
    for name in [
        "process_environment",
        "replace_process_environment",
        "process_environment::round_trip",
        "environment_value",
        "environment_value::no_entries",
        "environment_value::first_has_name",
        "environment_value::first_has_another_name",
        "process_working_directory",
        "replace_process_working_directory",
        "process_working_directory::round_trip",
    ] {
        let id = *env
            .globals
            .get(name)
            .unwrap_or_else(|| panic!("expected checked global `{name}`"));
        assert!(
            env.env.transparent_body(id).is_some(),
            "`{name}` must be a transparent, kernel-checked term"
        );
    }
}

#[test]
fn invalid_environment_bytes_round_trip_and_preserve_argv_and_cwd() {
    let env = full_env();
    let mut store = make_store(&env);
    let invalid_key = vec![0xff, 0x80, b'K'];
    let invalid_value = vec![0xfe, 0xc0, b'V'];
    let source = process_input(
        &env,
        [b"source-argv".to_vec()],
        [(invalid_key.clone(), invalid_value.clone())],
        b"/source".to_vec(),
    );
    let projected = call_global(&env, &mut store, "process_environment", [source]);

    let target_argv = vec![b"target".to_vec(), vec![0x81, b'A']];
    let target_cwd = vec![b'/', 0x82, b'd'];
    let target = process_input(
        &env,
        target_argv.clone(),
        [(b"OLD".to_vec(), b"old".to_vec())],
        target_cwd.clone(),
    );
    let replaced = call_global(
        &env,
        &mut store,
        "replace_process_environment",
        [projected, target],
    );
    let projected_again = call_global(&env, &mut store, "process_environment", [replaced.clone()]);

    assert_eq!(
        environment_pairs(&env, &projected_again),
        vec![(invalid_key, invalid_value)],
        "invalid UTF-8 key and value must survive projection/replacement/projection"
    );
    let fields = process_input_fields(&env, &replaced);
    assert_eq!(list_bytes(&env, &fields[0]), target_argv);
    assert_eq!(fields[2], EvalVal::Bytes(target_cwd));
}

/// Promise class: normative compatibility vector. The answers are those of the C
/// library's `getenv`, as GNU `env`, `split` and `timeout` 9.7 show them for a
/// name that stands twice, for an empty value, and for a name that is the
/// beginning of another one or the other way round.
#[test]
fn a_name_stands_for_the_value_of_its_first_entry() {
    let env = full_env();
    let mut store = make_store(&env);
    let raw = [0xff, 0x80];
    let rows: [(&[u8], &[(&[u8], &[u8])], Option<&[u8]>); 8] = [
        (b"A", &[], None),
        (b"A", &[(b"A", b"1"), (b"A", b"2")], Some(b"1")),
        (
            b"A",
            &[(b"B", b"0"), (b"A", b"1"), (b"A", b"2")],
            Some(b"1"),
        ),
        (b"A", &[(b"A", b""), (b"A", b"2")], Some(b"")),
        (b"A", &[(b"AB", b"1"), (b"A", b"2")], Some(b"2")),
        (b"AB", &[(b"A", b"1"), (b"AB", b"2")], Some(b"2")),
        (b"A", &[(b"AB", b"1"), (b"a", b"2"), (b"", b"3")], None),
        (&raw, &[(&raw[..1], b"1"), (&raw, &raw)], Some(&raw)),
    ];
    for (name, entries, expected) in rows {
        let pairs = entries
            .iter()
            .map(|(key, value)| (key.to_vec(), value.to_vec()));
        let entries = environment_entries(&env, pairs);
        let found = call_global(
            &env,
            &mut store,
            "environment_value",
            [EvalVal::Bytes(name.to_vec()), entries],
        );
        let found = match &found {
            EvalVal::Ctor { id, .. } if *id == env.globals["None"] => None,
            EvalVal::Ctor { id, args, .. } if *id == env.globals["Some"] => match &args[1] {
                EvalVal::Bytes(value) => Some(value.clone()),
                other => panic!("expected Bytes, got {other:?}"),
            },
            other => panic!("expected Option Bytes, got {other:?}"),
        };
        assert_eq!(found.as_deref(), expected, "{}", name.escape_ascii());
    }
}

#[test]
fn working_directory_round_trip_preserves_argv_and_environment() {
    let env = full_env();
    let mut store = make_store(&env);
    let arguments = vec![b"app".to_vec(), vec![0x83, b'X']];
    let environment = vec![
        (b"A".to_vec(), b"one".to_vec()),
        (vec![0xff, b'B'], vec![0xfe, b't']),
    ];
    let replacement = vec![b'/', b'w', 0x80, b'd'];
    let input = process_input(
        &env,
        arguments.clone(),
        environment.clone(),
        b"/old".to_vec(),
    );
    let replaced = call_global(
        &env,
        &mut store,
        "replace_process_working_directory",
        [EvalVal::Bytes(replacement.clone()), input],
    );
    let projected = call_global(
        &env,
        &mut store,
        "process_working_directory",
        [replaced.clone()],
    );

    assert_eq!(projected, EvalVal::Bytes(replacement));
    let fields = process_input_fields(&env, &replaced);
    assert_eq!(list_bytes(&env, &fields[0]), arguments);
    assert_eq!(environment_pairs(&env, &fields[1]), environment);
}

#[test]
fn i7_adds_zero_trusted_base_and_no_forbidden_mechanism() {
    for (name, source) in [
        ("Capability.Process.Environment", ENVIRONMENT_KEN_MD),
        ("Capability.Process.WorkingDirectory", WORKING_DIRECTORY_KEN_MD),
    ] {
        let extracted = ken_elaborator::literate::extract_ken_md(source)
            .unwrap_or_else(|error| panic!("{name} must extract: {error}"));
        for forbidden in [
            "Axiom",
            "primitive",
            "postulate",
            "opaque",
            "bytes_decode",
            "lookup_env",
            "DecEq",
            "Clock",
            "HostHandler",
            "IOOp",
        ] {
            assert!(
                !extracted.source.contains(forbidden),
                "{name} must not contain `{forbidden}`"
            );
        }
        assert!(!extracted.source.contains("data ProcessInput"));
    }

    let mut env = provider_env();
    let before: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    env.elaborate_ken_md_file(ENVIRONMENT_KEN_MD)
        .expect("Capability.Process.Environment must elaborate");
    env.elaborate_ken_md_file(WORKING_DIRECTORY_KEN_MD)
        .expect("Capability.Process.WorkingDirectory must elaborate");
    let after: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    assert_eq!(before, after, "I-7 must add zero trusted-base entries");
}
