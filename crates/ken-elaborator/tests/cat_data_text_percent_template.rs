//! By-value checks for §94 and `conformance/stdlib/text/seed-percent-template.md`.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::PathBuf;

use ken_elaborator::{ElabEnv, NumericLitVal};
use ken_interp::eval::{eval_checked, EvalStore, EvalVal, ListCharIds};
use ken_kernel::Decl;

const MODULE: &str = "Data.Text.PercentTemplate";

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
        .expect("PercentTemplate roots-loads");
    env.elaborate_file(source).expect("fixture elaborates");
    let store = make_store(&env);
    (env, store)
}

type Prefix = (Vec<u8>, Vec<u8>, Option<Vec<u8>>, Vec<u8>);

#[derive(Debug, PartialEq, Eq)]
enum Segment {
    Literal(Vec<u8>),
    Directive(Prefix, u8),
    Unfinished(Prefix),
}

fn octet(value: &EvalVal) -> u8 {
    let EvalVal::Int(n) = value else {
        panic!("expected a UInt8: {value:?}");
    };
    u8::try_from(*n).expect("UInt8 range")
}

fn decode_list<T>(env: &ElabEnv, mut value: &EvalVal, item: impl Fn(&EvalVal) -> T) -> Vec<T> {
    let mut result = Vec::new();
    loop {
        match value {
            EvalVal::Ctor { id, args } if *id == env.prelude_env.nil_id && args.len() == 1 => {
                return result
            }
            EvalVal::Ctor { id, args } if *id == env.prelude_env.cons_id && args.len() == 3 => {
                result.push(item(&args[1]));
                value = &args[2];
            }
            other => panic!("expected list: {other:?}"),
        }
    }
}

// Read the actual evaluated constructors, not a reconstruction by the package
// or its checker. In particular Some [] and None are distinct observations.
fn eval_segments(name: &str, env: &ElabEnv, store: &mut EvalStore) -> Vec<Segment> {
    let Some(Decl::Transparent { body, ty, .. }) = env.env.lookup(env.globals[name]) else {
        panic!("{name} must be transparent");
    };
    let value = eval_checked(body, ty, &env.env, store)
        .unwrap_or_else(|error| panic!("evaluate {name}: {error:?}"));
    let bytes = |a: &EvalVal| decode_list(env, a, octet);
    let prefix = |value: &EvalVal| {
        let EvalVal::Ctor { id, args } = value else {
            panic!("expected prefix: {value:?}");
        };
        assert_eq!(
            *id,
            env.globals["Data.Text.PercentTemplate.MkPercentPrefix"]
        );
        let [f, w, p, m] = args.as_slice() else {
            panic!("unexpected prefix fields: {args:?}");
        };
        let precision = match p {
            EvalVal::Ctor { id, args } if *id == env.prelude_env.none_id && args.len() == 1 => None,
            EvalVal::Ctor { id, args } if *id == env.prelude_env.some_id && args.len() == 2 => {
                Some(bytes(&args[1]))
            }
            other => panic!("expected optional precision: {other:?}"),
        };
        (bytes(f), bytes(w), precision, bytes(m))
    };
    decode_list(env, &value, |value| {
        let EvalVal::Ctor { id, args } = value else {
            panic!("expected segment: {value:?}");
        };
        match args.as_slice() {
            [text] if *id == env.globals["Data.Text.PercentTemplate.PercentLiteral"] => {
                Segment::Literal(bytes(text))
            }
            [p, c] if *id == env.globals["Data.Text.PercentTemplate.PercentDirective"] => {
                Segment::Directive(prefix(p), octet(c))
            }
            [p] if *id == env.globals["Data.Text.PercentTemplate.PercentUnfinished"] => {
                Segment::Unfinished(prefix(p))
            }
            _ => panic!("unexpected segment constructor: {value:?}"),
        }
    })
}

fn f(fs: &str, w: &str, p: Option<&str>, m: &str) -> Prefix {
    (
        fs.as_bytes().to_vec(),
        w.as_bytes().to_vec(),
        p.map(|ds| ds.as_bytes().to_vec()),
        m.as_bytes().to_vec(),
    )
}

fn l(s: &str) -> Segment {
    Segment::Literal(s.as_bytes().to_vec())
}
fn d(fs: &str, w: &str, p: Option<&str>, m: &str, c: u8) -> Segment {
    Segment::Directive(f(fs, w, p, m), c)
}
fn u(fs: &str, w: &str, p: Option<&str>, m: &str) -> Segment {
    Segment::Unfinished(f(fs, w, p, m))
}

#[test]
fn percent_template_matches_exact_segments() {
    let rows: &[(&str, &[Segment], &[Segment])] = &[
        (
            "%%",
            &[d("", "", None, "", b'%')],
            &[d("", "", None, "", b'%')],
        ),
        (
            "x%",
            &[l("x"), u("", "", None, "")],
            &[l("x"), u("", "", None, "")],
        ),
        ("%-", &[u("-", "", None, "")], &[u("-", "", None, "")]),
        ("%5", &[u("", "5", None, "")], &[u("", "5", None, "")]),
        (
            "%5%",
            &[d("", "5", None, "", b'%')],
            &[u("", "5", None, ""), u("", "", None, "")],
        ),
        (
            "%Q",
            &[d("", "", None, "", b'Q')],
            &[d("", "", None, "", b'Q')],
        ),
        (
            "%5Q",
            &[d("", "5", None, "", b'Q')],
            &[d("", "5", None, "", b'Q')],
        ),
        (
            "%_5s",
            &[d("", "", None, "", b'_'), l("5s")],
            &[d("_", "5", None, "", b's')],
        ),
        (
            "%_5d",
            &[d("", "", None, "", b'_'), l("5d")],
            &[d("_", "5", None, "", b'd')],
        ),
        (
            "%.3X",
            &[d("", "", Some("3"), "", b'X')],
            &[d("", "", None, "", b'.'), l("3X")],
        ),
        (
            "%.X",
            &[d("", "", Some(""), "", b'X')],
            &[d("", "", None, "", b'.'), l("X")],
        ),
        (
            "%5:z",
            &[d("", "5", None, "", b':'), l("z")],
            &[d("", "5", None, ":", b'z')],
        ),
        (
            "%:d",
            &[d("", "", None, "", b':'), l("d")],
            &[d("", "", None, "", b':'), l("d")],
        ),
        (
            "%Hd",
            &[d("", "", None, "H", b'd')],
            &[d("", "", None, "", b'H'), l("d")],
        ),
        (
            "%Hs",
            &[d("", "", None, "", b'H'), l("s")],
            &[d("", "", None, "", b'H'), l("s")],
        ),
        (
            "%E5y",
            &[d("", "", None, "", b'E'), l("5y")],
            &[d("", "", None, "E", b'5'), l("y")],
        ),
        (
            "%EOy",
            &[d("", "", None, "", b'E'), l("Oy")],
            &[d("", "", None, "E", b'O'), l("y")],
        ),
        (
            "%::::z",
            &[d("", "", None, "", b':'), l(":::z")],
            &[d("", "", None, "::::", b'z')],
        ),
        (
            "%5Ey",
            &[d("", "5", None, "", b'E'), l("y")],
            &[d("", "5", None, "E", b'y')],
        ),
        (
            "%--5s",
            &[d("--", "5", None, "", b's')],
            &[d("--", "5", None, "", b's')],
        ),
        (
            "%-_d",
            &[d("-", "", None, "", b'_'), l("d")],
            &[d("-_", "", None, "", b'd')],
        ),
        (
            "%_-d",
            &[d("", "", None, "", b'_'), l("-d")],
            &[d("_-", "", None, "", b'd')],
        ),
        (
            "%5%Y",
            &[d("", "5", None, "", b'%'), l("Y")],
            &[u("", "5", None, ""), d("", "", None, "", b'Y')],
        ),
        (
            "%E:z",
            &[d("", "", None, "", b'E'), l(":z")],
            &[d("", "", None, "E:", b'z')],
        ),
        (
            "%:Ez",
            &[d("", "", None, "", b':'), l("Ez")],
            &[d("", "", None, "", b':'), l("Ez")],
        ),
        (
            "%I10s",
            &[d("I", "10", None, "", b's')],
            &[d("", "", None, "", b'I'), l("10s")],
        ),
        (
            "%10%%",
            &[d("", "10", None, "", b'%'), u("", "", None, "")],
            &[u("", "10", None, ""), d("", "", None, "", b'%')],
        ),
        (
            "%HLd",
            &[d("", "", None, "", b'H'), l("Ld")],
            &[d("", "", None, "", b'H'), l("Ld")],
        ),
        (
            "%10::d",
            &[d("", "10", None, "", b':'), l(":d")],
            &[d("", "10", None, "", b':'), l(":d")],
        ),
        (
            "%Lr",
            &[d("", "", None, "L", b'r')],
            &[d("", "", None, "", b'L'), l("r")],
        ),
        (
            "%005d",
            &[d("00", "5", None, "", b'd')],
            &[d("00", "5", None, "", b'd')],
        ),
        (
            "%2000000000Y",
            &[d("", "2000000000", None, "", b'Y')],
            &[d("", "2000000000", None, "", b'Y')],
        ),
    ];
    let mut source = "import Data.Text.PercentTemplate (PercentSegment, PercentLiteral, PercentDirective, PercentUnfinished, MkPercentPrefix, scan_percent_template, stat_percent_dialect, date_percent_dialect)\n".to_owned();
    for (i, (template, _, _)) in rows.iter().enumerate() {
        for dialect in ["stat", "date"] {
            writeln!(source, "const {dialect}_{i} : List PercentSegment = scan_percent_template {dialect}_percent_dialect b{template:?}").unwrap();
        }
    }
    let (env, mut store) = load(&source);
    let mut mismatches = Vec::new();
    for (i, (template, stat, date)) in rows.iter().enumerate() {
        for (dialect, want) in [("stat", *stat), ("date", *date)] {
            let got = eval_segments(&format!("{dialect}_{i}"), &env, &mut store);
            if got != want {
                mismatches.push(format!(
                    "{dialect} {template:?}: got {got:?}, want {want:?}"
                ));
            }
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

#[test]
fn percent_template_adds_no_trusted_identity() {
    let mut env = ElabEnv::new().expect("prelude");
    let roots = [root()];
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Logic.Transport",
        "Data.Collections.Derived",
        "Data.Collections.List",
    ] {
        env.elaborate_module_from_roots(&roots, provider)
            .unwrap_or_else(|error| panic!("load {provider}: {error:?}"));
    }
    let before: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    env.elaborate_module_from_roots(&roots, MODULE)
        .expect("PercentTemplate roots-loads");
    let after: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    assert_eq!(after, before);
}
