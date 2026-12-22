//! Exact compatibility vectors from §96 and
//! `conformance/stdlib/text/seed-backslash-escape.md`, plus local trust identity.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::PathBuf;

use ken_elaborator::{ElabEnv, NumericLitVal};
use ken_interp::eval::{eval_checked, EvalStore, EvalVal, ListCharIds};
use ken_kernel::Decl;

const MODULE: &str = "Data.Text.BackslashEscape";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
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

fn load(source: &str) -> (ElabEnv, EvalStore) {
    let mut env = ElabEnv::new().expect("prelude");
    env.elaborate_module_from_roots(&[root()], MODULE)
        .expect("BackslashEscape roots-loads");
    env.elaborate_file(source).expect("fixture elaborates");
    let store = make_store(&env);
    (env, store)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End<'a> {
    Exhausted,
    Stopped,
    Missing,
    Invalid(&'a [u8]),
}

use End::{Exhausted, Invalid, Missing, Stopped};

type Outcome<'a> = (&'a [u8], End<'a>);
type Vector = (&'static [u8], [Outcome<'static>; 3]);

// Exact byte and end-tag vectors, from GNU 9.7 and the raw-Bytes contract.
const ROWS: &[Vector] = &[
    (
        b"\\a",
        [
            (b"\x07", Exhausted),
            (b"\x07", Exhausted),
            (b"\x07", Exhausted),
        ],
    ),
    (
        b"\\b",
        [
            (b"\x08", Exhausted),
            (b"\x08", Exhausted),
            (b"\x08", Exhausted),
        ],
    ),
    (
        b"\\e",
        [
            (b"\x1b", Exhausted),
            (b"\x1b", Exhausted),
            (b"\x1b", Exhausted),
        ],
    ),
    (
        b"\\f",
        [
            (b"\x0c", Exhausted),
            (b"\x0c", Exhausted),
            (b"\x0c", Exhausted),
        ],
    ),
    (
        b"\\n",
        [
            (b"\x0a", Exhausted),
            (b"\x0a", Exhausted),
            (b"\x0a", Exhausted),
        ],
    ),
    (
        b"\\r",
        [
            (b"\x0d", Exhausted),
            (b"\x0d", Exhausted),
            (b"\x0d", Exhausted),
        ],
    ),
    (
        b"\\t",
        [
            (b"\x09", Exhausted),
            (b"\x09", Exhausted),
            (b"\x09", Exhausted),
        ],
    ),
    (
        b"\\v",
        [
            (b"\x0b", Exhausted),
            (b"\x0b", Exhausted),
            (b"\x0b", Exhausted),
        ],
    ),
    (
        b"\\\\",
        [(b"\\", Exhausted), (b"\\", Exhausted), (b"\\", Exhausted)],
    ),
    (
        b"p\\cx",
        [(b"p", Stopped), (b"p", Stopped), (b"p", Stopped)],
    ),
    (
        b"\\1",
        [
            (b"\x01", Exhausted),
            (b"\x01", Exhausted),
            (b"\x01", Exhausted),
        ],
    ),
    (
        b"\\12",
        [
            (b"\x0a", Exhausted),
            (b"\x0a", Exhausted),
            (b"\x0a", Exhausted),
        ],
    ),
    (
        b"\\123",
        [(b"S", Exhausted), (b"S", Exhausted), (b"S", Exhausted)],
    ),
    (
        b"\\400",
        [
            (b"\x00", Exhausted),
            (b"\x00", Exhausted),
            (b"\x00", Exhausted),
        ],
    ),
    (
        b"\\x4",
        [
            (b"\x04", Exhausted),
            (b"\x04", Exhausted),
            (b"\x04", Exhausted),
        ],
    ),
    (
        b"\\x41",
        [(b"A", Exhausted), (b"A", Exhausted), (b"A", Exhausted)],
    ),
    (
        b"\\x414",
        [(b"A4", Exhausted), (b"A4", Exhausted), (b"A4", Exhausted)],
    ),
    (
        b"\\q",
        [
            (b"\\q", Exhausted),
            (b"\\q", Exhausted),
            (b"\\q", Exhausted),
        ],
    ),
    (
        b"\\8",
        [
            (b"\\8", Exhausted),
            (b"\\8", Exhausted),
            (b"\\8", Exhausted),
        ],
    ),
    (
        b"\\'",
        [
            (b"\\'", Exhausted),
            (b"\\'", Exhausted),
            (b"\\'", Exhausted),
        ],
    ),
    (
        b"\\E",
        [
            (b"\\E", Exhausted),
            (b"\\E", Exhausted),
            (b"\\E", Exhausted),
        ],
    ),
    (
        b"\\",
        [(b"\\", Exhausted), (b"\\", Exhausted), (b"\\", Exhausted)],
    ),
    (
        b"\\0101",
        [(b"A", Exhausted), (b"\x081", Exhausted), (b"A", Exhausted)],
    ),
    (
        b"\\\"",
        [(b"\\\"", Exhausted), (b"\"", Exhausted), (b"\"", Exhausted)],
    ),
    (
        b"\\x",
        [(b"\\x", Exhausted), (b"", Missing), (b"", Missing)],
    ),
    (
        b"\\xg",
        [(b"\\xg", Exhausted), (b"", Missing), (b"", Missing)],
    ),
    (
        b"\\u41",
        [(b"\\u41", Exhausted), (b"", Missing), (b"", Missing)],
    ),
    (
        b"\\u0041",
        [
            (b"\\u0041", Exhausted),
            (b"A", Exhausted),
            (b"A", Exhausted),
        ],
    ),
    (
        b"\\U00000041",
        [
            (b"\\U00000041", Exhausted),
            (b"A", Exhausted),
            (b"A", Exhausted),
        ],
    ),
    (
        b"\\ud800",
        [
            (b"\\ud800", Exhausted),
            (b"", Invalid(b"\\ud800")),
            (b"", Invalid(b"\\ud800")),
        ],
    ),
    (
        b"\\u00e9",
        [
            (b"\\u00e9", Exhausted),
            (b"\xc3\xa9", Exhausted),
            (b"\xc3\xa9", Exhausted),
        ],
    ),
    (
        b"\\Uffffffffz",
        [
            (b"\\Uffffffffz", Exhausted),
            (b"\\UFFFFFFFFz", Exhausted),
            (b"\\UFFFFFFFFz", Exhausted),
        ],
    ),
    (
        b"\\U00110000",
        [
            (b"\\U00110000", Exhausted),
            (b"\\U00110000", Exhausted),
            (b"\\U00110000", Exhausted),
        ],
    ),
    (
        b"\\uDFFF",
        [
            (b"\\uDFFF", Exhausted),
            (b"", Invalid(b"\\udfff")),
            (b"", Invalid(b"\\udfff")),
        ],
    ),
    (
        b"p\\UDaDaDaDaZ",
        [
            (b"p\\UDaDaDaDaZ", Exhausted),
            (b"p\\UDADADADAZ", Exhausted),
            (b"p\\UDADADADAZ", Exhausted),
        ],
    ),
    (
        b"p\\U0000DaDaZ",
        [
            (b"p\\U0000DaDaZ", Exhausted),
            (b"p", Invalid(b"\\U0000dada")),
            (b"p", Invalid(b"\\U0000dada")),
        ],
    ),
    (
        b"\\u212B\\u0344\\u2126",
        [
            (b"\\u212B\\u0344\\u2126", Exhausted),
            (b"\xe2\x84\xab\xcd\x84\xe2\x84\xa6", Exhausted),
            (b"\xe2\x84\xab\xcd\x84\xe2\x84\xa6", Exhausted),
        ],
    ),
    (
        b"\\u0000",
        [
            (b"\\u0000", Exhausted),
            (b"\x00", Exhausted),
            (b"\x00", Exhausted),
        ],
    ),
    (
        b"\\u007f",
        [
            (b"\\u007f", Exhausted),
            (b"\x7f", Exhausted),
            (b"\x7f", Exhausted),
        ],
    ),
    (
        b"\\u0080",
        [
            (b"\\u0080", Exhausted),
            (b"\xc2\x80", Exhausted),
            (b"\xc2\x80", Exhausted),
        ],
    ),
    (
        b"\\u07ff",
        [
            (b"\\u07ff", Exhausted),
            (b"\xdf\xbf", Exhausted),
            (b"\xdf\xbf", Exhausted),
        ],
    ),
    (
        b"\\u0800",
        [
            (b"\\u0800", Exhausted),
            (b"\xe0\xa0\x80", Exhausted),
            (b"\xe0\xa0\x80", Exhausted),
        ],
    ),
    (
        b"\\uffff",
        [
            (b"\\uffff", Exhausted),
            (b"\xef\xbf\xbf", Exhausted),
            (b"\xef\xbf\xbf", Exhausted),
        ],
    ),
    (
        b"\\U00010000",
        [
            (b"\\U00010000", Exhausted),
            (b"\xf0\x90\x80\x80", Exhausted),
            (b"\xf0\x90\x80\x80", Exhausted),
        ],
    ),
    (
        b"\\U0010ffff",
        [
            (b"\\U0010ffff", Exhausted),
            (b"\xf4\x8f\xbf\xbf", Exhausted),
            (b"\xf4\x8f\xbf\xbf", Exhausted),
        ],
    ),
    (
        b"p\\xgZ",
        [(b"p\\xgZ", Exhausted), (b"p", Missing), (b"p", Missing)],
    ),
    (
        b"p\\u41!Z",
        [(b"p\\u41!Z", Exhausted), (b"p", Missing), (b"p", Missing)],
    ),
    (
        b"p\\U0000004Z",
        [
            (b"p\\U0000004Z", Exhausted),
            (b"p", Missing),
            (b"p", Missing),
        ],
    ),
    (
        b"p\\n\\c\\xg",
        [
            (b"p\x0a", Stopped),
            (b"p\x0a", Stopped),
            (b"p\x0a", Stopped),
        ],
    ),
    (
        b"p\\\\cZ",
        [
            (b"p\\cZ", Exhausted),
            (b"p\\cZ", Exhausted),
            (b"p\\cZ", Exhausted),
        ],
    ),
    (
        b"\\0000",
        [
            (b"\x00", Exhausted),
            (b"\x000", Exhausted),
            (b"\x00", Exhausted),
        ],
    ),
    (b"", [(b"", Exhausted), (b"", Exhausted), (b"", Exhausted)]),
    (
        b"a\x00\xff%bZ",
        [
            (b"a\x00\xff%bZ", Exhausted),
            (b"a\x00\xff%bZ", Exhausted),
            (b"a\x00\xff%bZ", Exhausted),
        ],
    ),
];

fn decode_outcome<'a>(env: &ElabEnv, value: &'a EvalVal) -> Outcome<'a> {
    let is_ctor = |id, constructor| env.globals[&format!("{MODULE}.{constructor}")] == id;
    let EvalVal::Ctor { id, args } = value else {
        panic!("expected EscapeResult: {value:?}");
    };
    assert!(is_ctor(*id, "MkEscapeResult"));
    let [EvalVal::Bytes(prefix), EvalVal::Ctor { id, args }] = args.as_slice() else {
        panic!("expected exact EscapeResult fields: {value:?}");
    };
    let end = match args.as_slice() {
        [] if is_ctor(*id, "Exhausted") => Exhausted,
        [] if is_ctor(*id, "Stopped") => Stopped,
        [EvalVal::Ctor { id: error, args }] if is_ctor(*id, "Malformed") => match args.as_slice() {
            [] if is_ctor(*error, "MissingHexadecimal") => Missing,
            [EvalVal::Bytes(payload)] if is_ctor(*error, "InvalidUniversalCharacter") => {
                Invalid(payload)
            }
            _ => panic!("unexpected EscapeError: {value:?}"),
        },
        _ => panic!("unexpected EscapeEnd: {value:?}"),
    };
    (prefix, end)
}

fn byte_expr(input: &[u8]) -> String {
    let mut expr = String::new();
    for byte in input {
        write!(expr, "(Cons UInt8 ({byte} : UInt8) ").unwrap();
    }
    expr.push_str("(Nil UInt8)");
    expr.push_str(&")".repeat(input.len()));
    expr
}

#[test]
fn backslash_escape_matches_exact_vectors() {
    let dialects = [
        "EchoEscapes",
        "PrintfFormatEscapes",
        "PrintfArgumentEscapes",
    ];
    let mut source = format!(
        "import {MODULE} (EscapeResult, EchoEscapes, PrintfFormatEscapes, \
         PrintfArgumentEscapes, decode_backslash_escapes)\n"
    );
    for (row_index, (input, _)) in ROWS.iter().enumerate() {
        for (dialect_index, dialect) in dialects.iter().enumerate() {
            writeln!(
                source,
                "const row_{row_index}_{dialect_index} : EscapeResult = \
                 decode_backslash_escapes {dialect} (list_to_bytes {})",
                byte_expr(input)
            )
            .unwrap();
        }
    }
    let (env, mut store) = load(&source);
    let mut mismatches = Vec::new();
    for (row_index, (input, want)) in ROWS.iter().enumerate() {
        for (dialect_index, dialect) in dialects.iter().enumerate() {
            let name = format!("row_{row_index}_{dialect_index}");
            let Some(Decl::Transparent { body, ty, .. }) = env.env.lookup(env.globals[&name])
            else {
                panic!("{name} must be transparent");
            };
            let value = eval_checked(body, ty, &env.env, &mut store)
                .unwrap_or_else(|error| panic!("evaluate {name}: {error:?}"));
            let got = decode_outcome(&env, &value);
            let expected = want[dialect_index];
            if got != expected {
                mismatches.push(format!(
                    "{dialect} {input:02x?}: got {got:?}, want {expected:?}"
                ));
            }
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

#[test]
fn backslash_escape_adds_no_trusted_identity() {
    let mut env = ElabEnv::new().expect("prelude");
    let roots = [root()];
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Logic.Transport",
        "Data.Binary.BytesPrimitiveContracts",
        "Data.Collections.Derived",
    ] {
        env.elaborate_module_from_roots(&roots, provider)
            .unwrap_or_else(|error| panic!("load {provider}: {error:?}"));
    }
    let before: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    env.elaborate_module_from_roots(&roots, MODULE)
        .expect("BackslashEscape roots-loads");
    let after: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    assert_eq!(after, before);
}
