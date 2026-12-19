//! CC6b `Capability.Filesystem.Path.Posix` acceptance.

#[path = "support/catalog_or.rs"]
mod catalog_or;

use std::collections::BTreeSet;
use std::ops::{Deref, DerefMut};

use ken_elaborator::{ElabEnv, NumericLitVal};
use ken_interp::eval::{apply, eval, EvalStore, EvalVal, ListCharIds};
use ken_kernel::{Decl, GlobalId};

include!("support/catalog_private/cat_cc6b_path_posix_acceptance.rs");

const PATH_POSIX_PUBLIC: [&str; 16] = [
    "MkPath",
    "Path",
    "path_is_absolute",
    "path_join",
    "path_join_valid",
    "path_normalize",
    "path_normalize_absolute_has_no_dotdot",
    "path_normalize_has_no_dot",
    "path_normalize_idempotent",
    "path_parent",
    "path_parse",
    "path_parse_render_parse",
    "path_parse_render_valid",
    "path_parse_valid",
    "path_render",
    "path_valid",
];

struct PosixFixture {
    inner: ElabEnv,
    owned: Vec<GlobalId>,
    path_constructor: GlobalId,
}

impl Deref for PosixFixture {
    type Target = ElabEnv;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl DerefMut for PosixFixture {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}

impl PosixFixture {
    fn checked_id(&self, name: &str) -> GlobalId {
        if name == "MkPath" {
            return self.path_constructor;
        }
        catalog_or::provider_owned_id(&self.inner, &self.owned, PATH_POSIX_MODULE, name)
            .unwrap_or_else(|error| panic!("Posix owner {name}: {error}"))
    }
}

fn full_env() -> PosixFixture {
    let mut env = ElabEnv::new().expect("prelude bootstrap");
    let owned = env
        .elaborate_module_from_roots(&[catalog_or::catalog_root()], PATH_POSIX_MODULE)
        .expect("Capability.Filesystem.Path.Posix must roots-load its declared dependencies");
    env.elaborate_file(&format!(
        "import {PATH_POSIX_MODULE} ({})",
        PATH_POSIX_PUBLIC.join(", ")
    ))
    .expect("the curated Posix surface must import together");
    let path = catalog_or::provider_owned_id(&env, &owned, PATH_POSIX_MODULE, "Path")
        .expect("Posix owns checked Path");
    let path_constructor = env
        .env
        .inductive(path)
        .expect("Path must be checked inductive")
        .constructors
        .iter()
        .find(|ctor| ctor.id == env.globals[&format!("{PATH_POSIX_MODULE}.MkPath")])
        .expect("MkPath must belong to Path")
        .id;
    for surface in PATH_POSIX_PUBLIC {
        assert!(
            !env.globals.contains_key(surface),
            "Posix `{surface}` must not enter the flat test fixture"
        );
    }
    PosixFixture {
        inner: env,
        owned,
        path_constructor,
    }
}

fn literal_value(value: &NumericLitVal, mkdecimalpair_id: GlobalId) -> EvalVal {
    match value {
        NumericLitVal::Int(n) => EvalVal::from(n.clone()),
        NumericLitVal::Float(f) => EvalVal::Float(*f),
        NumericLitVal::Float32(f) => EvalVal::Float32(*f),
        NumericLitVal::Decimal { coeff, exp } => {
            ken_interp::decimal_value(mkdecimalpair_id, coeff.clone(), *exp)
        }
        NumericLitVal::Str(s) => EvalVal::Str(s.as_str().into()),
        NumericLitVal::Bytes(b) => EvalVal::Bytes(b.clone()),
    }
}

fn make_store(env: &ElabEnv) -> EvalStore {
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    for (id, value) in &env.num_values {
        store
            .num_values
            .insert(*id, literal_value(value, env.prelude_env.mkdecimalpair_id));
    }
    store.list_char_ids = Some(ListCharIds {
        nil_id: env.prelude_env.nil_id,
        cons_id: env.prelude_env.cons_id,
    });
    store
}

fn resync_literals(env: &ElabEnv, store: &mut EvalStore) {
    for (id, value) in &env.num_values {
        store
            .num_values
            .entry(*id)
            .or_insert_with(|| literal_value(value, env.prelude_env.mkdecimalpair_id));
    }
}

fn eval_global(env: &PosixFixture, store: &mut EvalStore, name: &str) -> EvalVal {
    let id = if PATH_POSIX_PUBLIC.contains(&name) {
        env.checked_id(name)
    } else {
        env.globals[name]
    };
    match env.env.lookup(id) {
        Some(Decl::Transparent { body, .. }) => eval(&[], body, &env.env, store),
        other => panic!("`{name}` must be transparent, got {other:?}"),
    }
}

fn bool_value(env: &ElabEnv, value: &EvalVal) -> bool {
    match value {
        EvalVal::Ctor { id, .. } if *id == env.globals["True"] => true,
        EvalVal::Ctor { id, .. } if *id == env.globals["False"] => false,
        EvalVal::Bool(value) => *value,
        other => panic!("expected Bool, got {other:?}"),
    }
}

fn call_global(
    env: &PosixFixture,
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

fn path_parts<'a>(env: &PosixFixture, value: &'a EvalVal) -> (bool, &'a EvalVal) {
    match value {
        EvalVal::Ctor { id, args, .. } if *id == env.path_constructor => {
            let absolute = match &args[0] {
                EvalVal::Ctor { id, .. } if *id == env.globals["True"] => true,
                EvalVal::Ctor { id, .. } if *id == env.globals["False"] => false,
                EvalVal::Bool(value) => *value,
                other => panic!("Path absolute flag must be Bool, got {other:?}"),
            };
            (absolute, &args[1])
        }
        other => panic!("expected Path, got {other:?}"),
    }
}

fn list_segments(env: &ElabEnv, value: &EvalVal) -> Vec<Vec<u8>> {
    let mut segments = Vec::new();
    let mut current = value;
    loop {
        match current {
            EvalVal::Ctor { id, .. } if *id == env.globals["Nil"] => return segments,
            EvalVal::Ctor { id, args, .. } if *id == env.globals["Cons"] => {
                let mut bytes = Vec::new();
                let mut segment = &args[1];
                loop {
                    match segment {
                        EvalVal::Ctor { id, .. } if *id == env.globals["Nil"] => break,
                        EvalVal::Ctor { id, args, .. } if *id == env.globals["Cons"] => {
                            match &args[1] {
                                EvalVal::Int(byte) => {
                                    bytes.push(u8::try_from(*byte).expect("UInt8"))
                                }
                                other => panic!("segment byte must be UInt8, got {other:?}"),
                            }
                            segment = &args[2];
                        }
                        other => panic!("segment must be List UInt8, got {other:?}"),
                    }
                }
                segments.push(bytes);
                current = &args[2];
            }
            other => panic!("segments must be List (List UInt8), got {other:?}"),
        }
    }
}

#[test]
fn ordered_dependency_closure_elaborates_path_package() {
    let env = full_env();
    for name in PATH_POSIX_PUBLIC {
        let id = env.checked_id(name);
        assert!(
            env.env.lookup(id).is_some() || env.env.constructor(id).is_some(),
            "missing checked `{name}`"
        );
    }
}

#[test]
fn parse_render_and_normalize_are_byte_exact_at_posix_edges() {
    let env = full_env();
    let mut store = make_store(&env);
    let cases: &[(&[u8], bool, &[&[u8]], &[u8])] = &[
        (b"", false, &[], b""),
        (b"/", true, &[], b"/"),
        (b"a//b/", false, &[b"a", b"b"], b"a/b"),
        (b"/..", true, &[], b"/"),
        (b"../a", false, &[b"..", b"a"], b"../a"),
        (b"a/../../b", false, &[b"..", b"b"], b"../b"),
        (b"../..", false, &[b"..", b".."], b"../.."),
    ];
    for (raw, absolute, normalized_segments, rendered) in cases {
        let parsed = call_global(
            &env,
            &mut store,
            "path_parse",
            [EvalVal::Bytes(raw.to_vec())],
        );
        if *raw == b"a//b/" {
            let validity = call_global(&env, &mut store, "path_valid", [parsed.clone()]);
            assert!(
                !matches!(validity, EvalVal::Unknown),
                "public path validity became Unknown"
            );
            assert!(bool_value(&env, &validity), "parsed path must be valid");
        }
        let normalized = call_global(&env, &mut store, "path_normalize", [parsed]);
        assert!(
            !matches!(normalized, EvalVal::Unknown),
            "normalization became Unknown for {raw:?}"
        );
        let (actual_absolute, segments) = path_parts(&env, &normalized);
        assert_eq!(actual_absolute, *absolute, "case {raw:?}");
        assert_eq!(
            list_segments(&env, segments),
            normalized_segments
                .iter()
                .map(|segment| segment.to_vec())
                .collect::<Vec<_>>(),
            "case {raw:?}"
        );
        let renormalized = call_global(&env, &mut store, "path_normalize", [normalized.clone()]);
        let (renormalized_absolute, renormalized_segments) = path_parts(&env, &renormalized);
        assert_eq!(renormalized_absolute, actual_absolute, "case {raw:?}");
        assert_eq!(
            list_segments(&env, renormalized_segments),
            list_segments(&env, segments),
            "normalization must be idempotent for {raw:?}"
        );
        assert_eq!(
            call_global(&env, &mut store, "path_render", [normalized]),
            EvalVal::Bytes(rendered.to_vec()),
            "case {raw:?}"
        );
    }
}

#[test]
fn invalid_utf8_survives_the_structured_boundary_without_decoding() {
    let env = full_env();
    let mut store = make_store(&env);
    let invalid = vec![b'/', 0xff, 0xfe, b'/', 0x80, b'a'];
    let parsed = call_global(
        &env,
        &mut store,
        "path_parse",
        [EvalVal::Bytes(invalid.clone())],
    );
    let (absolute, segments) = path_parts(&env, &parsed);
    assert!(absolute);
    assert_eq!(
        list_segments(&env, segments),
        vec![vec![0xff, 0xfe], vec![0x80, b'a']]
    );
    assert_eq!(
        call_global(&env, &mut store, "path_render", [parsed]),
        EvalVal::Bytes(invalid)
    );
}

#[test]
fn validity_rejects_the_old_counterexamples_and_accepts_dotdot() {
    let mut env = full_env();
    env.elaborate_file(
        r#"
        const cc6b_invalid_empty : Path =
          MkPath False (Cons (List UInt8) (Nil UInt8) (Nil (List UInt8)))
        const cc6b_invalid_slash : Path =
          MkPath False
            (Cons
              (List UInt8)
              (Cons UInt8 (47 : UInt8) (Nil UInt8))
              (Nil (List UInt8)))
        const cc6b_valid_dotdot : Path =
          MkPath False
            (Cons
              (List UInt8)
              (Cons UInt8 (46 : UInt8) (Cons UInt8 (46 : UInt8) (Nil UInt8)))
              (Nil (List UInt8)))
        "#,
    )
    .expect("validity discriminator paths must elaborate");
    let mut store = make_store(&env);
    resync_literals(&env, &mut store);
    for (name, path_name, expected) in [
        ("empty", "cc6b_invalid_empty", false),
        ("slash-bearing", "cc6b_invalid_slash", false),
        ("valid but unnormalized dotdot", "cc6b_valid_dotdot", true),
    ] {
        let path = eval_global(&env, &mut store, path_name);
        assert_eq!(
            bool_value(
                &env,
                &call_global(&env, &mut store, "path_valid", [path.clone()])
            ),
            expected,
            "{name} validity"
        );
        if expected {
            let rendered = call_global(&env, &mut store, "path_render", [path.clone()]);
            let reparsed = call_global(&env, &mut store, "path_parse", [rendered]);
            assert_eq!(path_parts(&env, &reparsed).0, path_parts(&env, &path).0);
            assert_eq!(
                list_segments(&env, path_parts(&env, &reparsed).1),
                list_segments(&env, path_parts(&env, &path).1)
            );
        }
    }
}

// The cost row's operand length: long enough that a split evaluating both
// branches at every byte (2^256 calls) cannot finish.
const COST_OPERAND_OCTETS: usize = 256;

// The row took 8 s locally at the fixed split, loading the package included.
// Fifteen times that absorbs a shared CI runner; the old split needs 2^256
// calls and cannot finish inside any deadline.
const COST_DEADLINE: std::time::Duration = std::time::Duration::from_secs(120);

/// SOURCE: CAT-FILESYSTEM-PATH-POSIX-SPLIT-COST AC-1 (Ergo QA on
/// APP-COREUTILS-MKDIR: a 35-byte operand exceeded 240 s).
/// MEASURED: `path_parse` under the checked interpreter on a 256-byte operand
/// that repeats a 32-byte unit mixing single and doubled slashes, `.`, `..`,
/// dotted names and non-UTF-8 bytes, against a deadline.
/// CLAIMED: the parse finishes before the deadline, and its absolute flag and
/// segment list equal splitting the operand on `/` and dropping empty pieces,
/// the lexical contract `path_parse` keeps before normalization (durable
/// invariant). A split that evaluates both recursive branches per byte does
/// not finish.
/// GAP: the deadline is wall-clock on one operand length; the row does not
/// count calls. Appending each byte to the segment in progress costs that
/// segment's length, so the row does not show the parse is linear in bytes,
/// only that it is not exponential.
#[test]
fn parse_of_a_256_byte_mixed_operand_finishes_with_the_split_segments() {
    let unit: &[u8] = b"/usr//./../lib/\xff\xfe/x..y/a.b/../qq";
    let operand: Vec<u8> = unit
        .iter()
        .copied()
        .cycle()
        .take(COST_OPERAND_OCTETS)
        .collect();
    let expected_absolute = operand.first() == Some(&b'/');
    let expected: Vec<Vec<u8>> = operand
        .split(|byte| *byte == b'/')
        .filter(|piece| !piece.is_empty())
        .map(<[u8]>::to_vec)
        .collect();
    for mixed in [&b"."[..], b"..", b"usr", b"\xff\xfe"] {
        assert!(
            expected.iter().any(|segment| segment == mixed),
            "the operand must mix {mixed:?} segments in"
        );
    }
    let (sender, receiver) = std::sync::mpsc::channel();
    let input = operand.clone();
    std::thread::spawn(move || {
        let env = full_env();
        let mut store = make_store(&env);
        let parsed = call_global(&env, &mut store, "path_parse", [EvalVal::Bytes(input)]);
        let (absolute, segments) = path_parts(&env, &parsed);
        let _ = sender.send((absolute, list_segments(&env, segments)));
    });
    let started = std::time::Instant::now();
    let (absolute, segments) = receiver.recv_timeout(COST_DEADLINE).unwrap_or_else(|_| {
        panic!("path_parse of {COST_OPERAND_OCTETS} octets exceeded {COST_DEADLINE:?}")
    });
    eprintln!(
        "path_parse cost row: {:?} (deadline {COST_DEADLINE:?})",
        started.elapsed()
    );
    assert_eq!(operand.len(), COST_OPERAND_OCTETS);
    assert_eq!(absolute, expected_absolute);
    assert_eq!(segments, expected);
}
