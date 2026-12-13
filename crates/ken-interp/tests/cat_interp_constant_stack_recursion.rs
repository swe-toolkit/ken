//! RT-INTERP-CONSTANT-STACK-RECURSION obligation 5: the catalog's
//! `from_host`/`to_host` on one fixed stated stack at n and 4n.
//!
//! The row runs on a thread whose stack is set here with
//! `Builder::stack_size`, never by `RUST_MIN_STACK`: the stated size is the
//! claim. A regression aborts the test process with a stack overflow rather
//! than failing an assertion. The language-layer shapes (`length`, argument
//! and `let` recursion) are pinned in-crate by `eval::stack_tests`; this file
//! is a `cat_` target because `Application.Service.Connection` is catalog
//! code, absent from the language-only CI projection.

use std::path::PathBuf;
use std::thread;

use ken_elaborator::{ElabEnv, NumericLitVal};
use ken_interp::eval::{decimal_value, eval, EvalStore, EvalVal, ListCharIds};
use ken_interp::Fields;
use ken_kernel::Term;

/// 8 MiB, which also covers elaborating the catalog packages on the same
/// thread. The Architect measured the recursive evaluator at 30,256 debug
/// bytes per object-level call, so on this stack it exhausts at about 277
/// calls: `from_host` passed at n = 256 and failed at 512. The row uses
/// n = 4096 and 4n = 16384 on the same stack, 14 and 59 times that bound.
const STATED_STACK_BYTES: usize = 8 * 1024 * 1024;
const N: usize = 4096;

const PROBE: &str = r#"
import Application.Service.Connection (from_host, to_host)

fn round_trip (xs : List UInt8) : Option (List UInt8) = to_host (from_host xs)
"#;

fn catalog_env() -> (ElabEnv, EvalStore) {
    let mut env = ElabEnv::new().expect("base env");
    env.set_catalog_roots_v1(&[
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
    ])
    .expect("checked catalog root");
    env.elaborate_file(PROBE).expect("probe source elaborates");
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    for (id, literal) in &env.num_values {
        let value = match literal {
            NumericLitVal::Int(n) => EvalVal::from(n.clone()),
            NumericLitVal::Float(f) => EvalVal::Float(*f),
            NumericLitVal::Float32(f) => EvalVal::Float32(*f),
            NumericLitVal::Decimal { coeff, exp } => {
                decimal_value(env.prelude_env.mkdecimalpair_id, coeff.clone(), *exp)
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
    (env, store)
}

/// A native `List UInt8`, in the runtime's own representation of one.
fn octets(bytes: &[u8], env: &ElabEnv) -> EvalVal {
    let mut list = EvalVal::Ctor {
        id: env.prelude_env.nil_id,
        args: Fields::new(vec![EvalVal::Unknown]),
    };
    for byte in bytes.iter().rev() {
        list = EvalVal::Ctor {
            id: env.prelude_env.cons_id,
            args: Fields::new(vec![EvalVal::Unknown, EvalVal::Int(i64::from(*byte)), list]),
        };
    }
    list
}

/// The octets of a `List UInt8` value, or `None` if it is not one.
fn bytes_of(value: &EvalVal, env: &ElabEnv) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut current = value;
    loop {
        match current {
            EvalVal::Ctor { id, .. } if *id == env.prelude_env.nil_id => return Some(out),
            EvalVal::Ctor { id, args } if *id == env.prelude_env.cons_id => {
                let EvalVal::Int(byte) = args.get(1)? else {
                    return None;
                };
                out.push(u8::try_from(*byte).ok()?);
                current = args.get(2)?;
            }
            _ => return None,
        }
    }
}

/// SOURCE: RT-INTERP-CONSTANT-STACK-RECURSION AC-0 obligation 5.
/// MEASURED: on one 8 MiB stated stack, `to_host (from_host xs)` returns
/// `Some xs` for n = 4096 and 4n = 16384 octets. CLAIMED: the reply path's
/// conversions, one recursing in a constructor argument and one matching on
/// its recursive result, do not grow the evaluator's native stack with the
/// length of the wire (durable invariant). THE GAP: two lengths on one stack
/// show independence of n for these two functions only.
#[test]
fn connection_round_trip_at_n_and_4n_shares_one_small_stated_stack() {
    thread::Builder::new()
        .name("stated-stack".to_owned())
        .stack_size(STATED_STACK_BYTES)
        .spawn(|| {
            let (env, mut store) = catalog_env();
            let id = *env
                .globals
                .get("round_trip")
                .expect("round_trip is declared");
            let call = Term::App(Box::new(Term::const_(id, vec![])), Box::new(Term::Var(0)));
            for n in [N, 4 * N] {
                let bytes: Vec<u8> = (0..n).map(|i| (i % 251) as u8).collect();
                let result = eval(&[octets(&bytes, &env)], &call, &env.env, &mut store);
                let EvalVal::Ctor { id, args } = &result else {
                    panic!("round_trip at {n} is not a constructor");
                };
                assert_eq!(*id, env.prelude_env.some_id, "round_trip at {n} is Some");
                assert_eq!(
                    bytes_of(args.last().expect("payload"), &env),
                    Some(bytes),
                    "round_trip at {n} returns its input"
                );
            }
        })
        .expect("spawn stated-stack thread")
        .join()
        .expect("stated-stack work completed");
}
