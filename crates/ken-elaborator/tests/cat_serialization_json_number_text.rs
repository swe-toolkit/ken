//! Section 71 §3: the JSON number-leaf bridge, its checked laws and rows.

use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use ken_elaborator::{ElabEnv, NumericLitVal};
use ken_interp::eval::{eval, EvalStore, EvalVal, ListCharIds};
use ken_kernel::{Decl, GlobalEnv, GlobalId, Term};

/// Provisioning a baseline (stated-stacks act 2) for interpreter rows only.
/// MEASURED on the candidate (debug build): the row tests overflow at 1 MiB
/// (`fraction`, `integral_float`) and pass at 1.5 MiB and 2 MiB. The stated
/// 4 MiB is 2x the 2 MiB pass and about 2.7x the 1.5 MiB pass. Loading and
/// checking run on the test thread, not on this stack.
const EVAL_STACK_BYTES: usize = 4 * 1024 * 1024;

/// Per-row interpreter deadline. The §71.3 rows state no timeout of their
/// own; this is the harness bound, asserted per evaluation so a hang fails
/// the row instead of the target.
const ROW_DEADLINE: Duration = Duration::from_secs(30);

const PACKAGE: &str = "Data.Serialization.JsonNumberText";
const PROVIDERS: &[&str] = &[
    "Protocol.Encoding.Varint",
    "Data.Collections.Derived",
    "Core.Classes.LawfulClasses",
    "Core.Logic.Transport",
    "Core.Logic.Conjunction",
    "Core.Logic.Not",
    "Capability.Diagnostics.Core",
    "Capability.Parsing.Numeric",
    "Data.Serialization.Json",
    "Data.Serialization.JsonText",
];
const LAWS: &[&str] = &[
    "text_number_to_json_malformed",
    "text_number_to_json_marked",
    "text_number_to_json_unmarked",
    "json_float_to_text_spelling",
];

fn roots() -> Vec<PathBuf> {
    vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")]
}

fn with_providers() -> ElabEnv {
    let mut env = ElabEnv::new().expect("compiler base");
    let roots = roots();
    for provider in PROVIDERS {
        env.elaborate_module_from_roots(&roots, provider)
            .unwrap_or_else(|error| panic!("{provider} roots-loads: {error:?}"));
    }
    env
}

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

/// Every trusted declaration the checked body reaches, transitively through
/// bodies and types. Starts at the actual checked proof, not its statement.
fn checked_body_closure(env: &GlobalEnv, law: GlobalId) -> BTreeSet<GlobalId> {
    let Some(Decl::Transparent { body, .. }) = env.lookup(law) else {
        panic!("law {law:?} has no checked body");
    };
    let mut terms = vec![body];
    let mut seen = HashSet::new();
    let mut ids = BTreeSet::new();
    while let Some(term) = terms.pop() {
        if !seen.insert(std::ptr::from_ref(term)) {
            continue;
        }
        terms.extend(term.children());
        let id = match term {
            Term::Const { id, .. } | Term::IndFormer { id, .. } => *id,
            Term::Elim { fam, .. } => *fam,
            Term::Constructor { id, .. } => {
                ids.insert(*id);
                env.constructor(*id)
                    .expect("checked constructor resolves")
                    .0
                    .id
            }
            _ => continue,
        };
        if !ids.insert(id) {
            continue;
        }
        match env.lookup(id).expect("checked global reference resolves") {
            Decl::Transparent { ty, body, .. } => terms.extend([ty, body]),
            Decl::Opaque { ty, .. } | Decl::Primitive { ty, .. } => terms.push(ty),
            Decl::Inductive(ind) => {
                terms.push(&ind.former_type);
                terms.extend(&ind.params);
                terms.extend(&ind.indices);
                for ctor in &ind.constructors {
                    terms.push(&ctor.type_);
                    terms.extend(&ctor.args);
                    terms.extend(&ctor.target_indices);
                }
            }
        }
    }
    ids
}

/// Trusted `Opaque` declarations (axioms and postulates) the body reaches.
/// A trusted `Primitive` is an operation, such as `string_to_float`, that the
/// law's statement itself mentions; reaching it is not a premise. A proof
/// that used a fact about a primitive would reach that fact's `Opaque`
/// declaration, which this set catches.
fn trusted_premises(
    env: &GlobalEnv,
    law: GlobalId,
    trusted: &BTreeSet<GlobalId>,
) -> (BTreeSet<GlobalId>, BTreeSet<GlobalId>) {
    let closure = checked_body_closure(env, law);
    let mut premises = BTreeSet::new();
    let mut operations = BTreeSet::new();
    for id in closure.intersection(trusted) {
        match env.lookup(*id) {
            Some(Decl::Primitive { .. }) => {
                operations.insert(*id);
            }
            _ => {
                premises.insert(*id);
            }
        }
    }
    (premises, operations)
}

fn name_of(env: &GlobalEnv, id: GlobalId) -> String {
    match env.lookup(id) {
        Some(Decl::Opaque { name, .. }) => name.clone(),
        other => format!("{other:?}"),
    }
}

/// Surface spellings of `ids`, for reporting only.
fn spellings(env: &ElabEnv, ids: &BTreeSet<GlobalId>) -> BTreeSet<String> {
    env.globals
        .iter()
        .filter(|(_, id)| ids.contains(id))
        .map(|(name, _)| name.clone())
        .collect()
}

// SOURCE: spec 71 §3.2 (no trusted premise about Float or String).
// PROMISE CLASS: durable invariant (detector self-test).
// MEASURED: two proofs of one proposition, one routed through the inherited
// String retraction axiom. The detector reports that axiom for the routed
// proof only.
// CLAIMED: `trusted_premises` sees an axiom hidden behind a helper.
// THE GAP: the fixture exercises one indirect axiom, not every trusted kind.
#[test]
fn premise_observer_detects_an_indirect_axiom() {
    let mut env = with_providers();
    let before = trusted(&env);
    env.elaborate_file(
        r#"
import Data.Text.StringBijection (string_to_list_char_injective)

theorem helper (s : String) : Equal String s s =
  string_to_list_char_injective s s Refl

theorem clean (s : String) : Equal String s s = Refl
theorem mutated (s : String) : Equal String s s = helper s
"#,
    )
    .expect("both proof bodies check");
    let all = trusted(&env);
    let clean = env.globals["clean"];
    let mutated = env.globals["mutated"];
    assert_eq!(env.env.const_type(clean), env.env.const_type(mutated));
    let (clean_hits, _) = trusted_premises(&env.env, clean, &all);
    let (hits, _) = trusted_premises(&env.env, mutated, &all);
    assert!(clean_hits.is_empty(), "clean body: {clean_hits:?}");
    let names: Vec<_> = hits.iter().map(|id| name_of(&env.env, *id)).collect();
    assert!(
        names
            .iter()
            .any(|name| name.ends_with("string_to_list_char_retraction")),
        "routed body must reach the retraction axiom, got {names:?}"
    );
    eprintln!(
        "premise observer: clean 0, routed {names:?}; providers' trust {}",
        before.len()
    );
}

const IMPORTS: &str = r#"
import Data.Serialization.JsonNumberText
  (NumberError, NumberMalformed, NumberNotFinite,
   text_number_to_json, json_float_to_text,
   text_number_to_json_malformed, text_number_to_json_marked,
   text_number_to_json_unmarked, json_float_to_text_spelling)
import Data.Serialization.Json
  (Json, JsonNumber, JsonNumeric, JsonInt, JsonFloat)
import Data.Serialization.JsonText (JsonText, TextNumber, text_well_formed, number_has_marker)
import Protocol.Encoding.Varint (Octet, MkOctet)
import Core.Logic.Conjunction (And)
import Core.Logic.Not (Not)
const Read : Type = Result NumberError JsonNumeric
const Write : Type = Result NumberError (List Octet)
"#;

const OPEN_CLIENTS: &str = r#"
theorem open_malformed (s : List Octet)
      (bad : Equal Bool (text_well_formed (TextNumber s)) False)
    : Equal Read (text_number_to_json s) (Err NumberError JsonNumeric NumberMalformed) =
  text_number_to_json_malformed s bad

theorem open_marked (s : List Octet) (n : Int)
      (marked : Equal Bool (number_has_marker s) True)
    : Not (Equal Read (text_number_to_json s) (Ok NumberError JsonNumeric (JsonInt n))) =
  text_number_to_json_marked s n marked

theorem open_unmarked (s : List Octet) (x : Float)
      (unmarked : Equal Bool (number_has_marker s) False)
    : Not (Equal Read (text_number_to_json s) (Ok NumberError JsonNumeric (JsonFloat x))) =
  text_number_to_json_unmarked s x unmarked

theorem open_spelling (x : Float) (s : List Octet)
      (out : Equal Write (json_float_to_text x) (Ok NumberError (List Octet) s))
    : And (Equal Bool (text_well_formed (TextNumber s)) True)
          (Equal Bool (number_has_marker s) True) =
  json_float_to_text_spelling x s out
"#;

// SOURCE: spec 71 §3.2; Architect AC-0 (no round-trip fact registered).
// PROMISE CLASS: durable invariant.
// MEASURED: the exact trusted GlobalId set before and after the package load
// and its clients; each law is owned and Transparent; no law's checked body
// reaches a trusted Opaque declaration; the four exact open signatures check
// through the public imports.
// CLAIMED: the bridge adds no trust, registers no round-trip fact, and its
// laws use no premise about primitive Float or String.
// THE GAP: provider and prelude trust is inherited; the primitive operations
// the statements mention are reported, not banned.
#[test]
fn laws_are_owned_checked_and_trust_neutral() {
    let mut env = with_providers();
    let before = trusted(&env);
    let owned = env
        .elaborate_module_from_roots(&roots(), PACKAGE)
        .expect("JsonNumberText loads with checked laws");
    let after = trusted(&env);
    assert_eq!(before, after, "package changes exact trusted GlobalIds");
    eprintln!("trusted GlobalIds {} -> {}", before.len(), after.len());
    for law in LAWS {
        let id = env.globals[&format!("{PACKAGE}.{law}")];
        assert!(owned.contains(&id), "expected an owned {law}");
        let (premises, operations) = trusted_premises(&env.env, id, &after);
        let names: Vec<_> = premises.iter().map(|id| name_of(&env.env, *id)).collect();
        assert!(names.is_empty(), "{law} reaches trusted premises {names:?}");
        eprintln!(
            "{law}: no trusted premise; reaches operations {:?}",
            spellings(&env, &operations)
        );
    }
    env.elaborate_file(IMPORTS).expect("public bridge imports");
    env.elaborate_file(OPEN_CLIENTS)
        .expect("all exact open law signatures");
    assert_eq!(before, trusted(&env), "clients add no trust");
}

fn bridge() -> ElabEnv {
    let mut env = with_providers();
    env.elaborate_module_from_roots(&roots(), PACKAGE)
        .expect("JsonNumberText roots-loads");
    env.elaborate_file(IMPORTS).expect("public bridge imports");
    env
}

fn octet(byte: u8) -> String {
    let mut out = "(MkOctet".to_owned();
    for i in 0..8 {
        out.push_str(if byte & (1 << i) != 0 {
            " True"
        } else {
            " False"
        });
    }
    out.push(')');
    out
}

fn wire(xs: &[u8]) -> String {
    xs.iter()
        .rev()
        .fold("(Nil Octet)".to_owned(), |tail, byte| {
            format!("(Cons Octet {} {tail})", octet(*byte))
        })
}

fn lit_to_eval(v: &NumericLitVal, mkdecimalpair_id: GlobalId) -> EvalVal {
    match v {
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

/// The interpreter store a program run gets: literal values, and the list
/// constructors the String/List Char views build with.
fn make_store(env: &ElabEnv) -> EvalStore {
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    let mkdecimalpair_id = env.prelude_env.mkdecimalpair_id;
    for (id, v) in &env.num_values {
        store
            .num_values
            .insert(*id, lit_to_eval(v, mkdecimalpair_id));
    }
    store
        .num_values
        .insert(env.class_env.record_nil_val_id, EvalVal::Bool(false));
    store.list_char_ids = Some(ListCharIds {
        nil_id: env.prelude_env.nil_id,
        cons_id: env.prelude_env.cons_id,
    });
    store
}

/// The checked `True` and `False` constructor identities. A primitive such as
/// `eq_int` returns an immediate `Bool`, a source constructor a `Ctor`; both
/// denote the same Boolean.
#[derive(Clone, Copy)]
struct Booleans {
    true_id: GlobalId,
    false_id: GlobalId,
}

fn as_bool(booleans: Booleans, value: &EvalVal) -> Option<bool> {
    match value {
        EvalVal::Bool(b) => Some(*b),
        EvalVal::Ctor { id, args, .. } if args.is_empty() && *id == booleans.true_id => Some(true),
        EvalVal::Ctor { id, args, .. } if args.is_empty() && *id == booleans.false_id => {
            Some(false)
        }
        _ => None,
    }
}

// Compare runtime payloads, not captured type-parameter environments. Floats
// compare by bit pattern, so negative zero differs from zero.
fn same_ground(globals: &GlobalEnv, booleans: Booleans, lhs: &EvalVal, rhs: &EvalVal) -> bool {
    if let (Some(a), Some(b)) = (as_bool(booleans, lhs), as_bool(booleans, rhs)) {
        return a == b;
    }
    match (lhs, rhs) {
        (
            EvalVal::Ctor {
                id: a, args: xs, ..
            },
            EvalVal::Ctor {
                id: b, args: ys, ..
            },
        ) => {
            let Some((family, ctor)) = globals.constructor(*a) else {
                return false;
            };
            let params = family.params.len();
            let arity = params + family.constructors[ctor].args.len();
            a == b
                && xs.len() == arity
                && ys.len() == arity
                && xs[params..]
                    .iter()
                    .zip(&ys[params..])
                    .all(|(x, y)| same_ground(globals, booleans, x, y))
        }
        (EvalVal::Int(a), EvalVal::Int(b)) => a == b,
        (EvalVal::BigInt(a), EvalVal::BigInt(b)) => a == b,
        (EvalVal::Float(a), EvalVal::Float(b)) => a.to_bits() == b.to_bits(),
        _ => false,
    }
}

/// Evaluates both sides in the interpreter on the stated stack and returns
/// whether their ground payloads agree, with the observed evaluation time.
fn evaluate(env: &mut ElabEnv, label: &str, ty: &str, lhs: &str, rhs: &str) -> (bool, Duration) {
    let elaborate = |env: &mut ElabEnv, role: &str, src: &str| {
        env.elaborate_expr(label, &format!("({src} : {ty})"))
            .unwrap_or_else(|error| panic!("{label} ({role}): {error:?}"))
            .0
    };
    let lhs = elaborate(env, "observed", lhs);
    let rhs = elaborate(env, "expected", rhs);
    let elab = &*env;
    let globals = &env.env;
    let booleans = Booleans {
        true_id: env.numeric_env.bool_true_id,
        false_id: env.numeric_env.bool_false_id,
    };
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name(format!("evaluate {label}"))
            .stack_size(EVAL_STACK_BYTES)
            .spawn_scoped(scope, move || {
                let mut store = make_store(elab);
                let start = Instant::now();
                let lhs = eval(&[], &lhs, globals, &mut store);
                let took = start.elapsed();
                let rhs = eval(&[], &rhs, globals, &mut store);
                let same = same_ground(globals, booleans, &lhs, &rhs);
                if !same {
                    eprintln!("{label}: got {lhs:?}, compared with {rhs:?}");
                }
                (same, took)
            })
            .expect("start reference evaluation")
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    })
}

fn row(env: &mut ElabEnv, label: &str, ty: &str, lhs: &str, rhs: &str) {
    let (same, took) = evaluate(env, label, ty, lhs, rhs);
    assert!(
        same,
        "{label}: observed value differs from the expected one"
    );
    assert!(
        took < ROW_DEADLINE,
        "{label}: {took:?} exceeds {ROW_DEADLINE:?}"
    );
    eprintln!("{label}: {took:?}");
}

fn read_ok(env: &mut ElabEnv, label: &str, spelling: &[u8], numeric: &str) {
    row(
        env,
        label,
        "Read",
        &format!("text_number_to_json {}", wire(spelling)),
        &format!("Ok NumberError JsonNumeric {numeric}"),
    );
}

fn read_err(env: &mut ElabEnv, label: &str, spelling: &[u8], error: &str) {
    row(
        env,
        label,
        "Read",
        &format!("text_number_to_json {}", wire(spelling)),
        &format!("Err NumberError JsonNumeric {error}"),
    );
}

fn write_ok(env: &mut ElabEnv, label: &str, float: &str, spelling: &[u8]) {
    row(
        env,
        label,
        "Write",
        &format!("json_float_to_text ({float})"),
        &format!("Ok NumberError (List Octet) {}", wire(spelling)),
    );
}

fn write_err(env: &mut ElabEnv, label: &str, float: &str, error: &str) {
    row(
        env,
        label,
        "Write",
        &format!("json_float_to_text ({float})"),
        &format!("Err NumberError (List Octet) {error}"),
    );
}

const NEGATIVE_ZERO: &str = "mul_float (sub_float 0.0 1.0) 0.0";

// SOURCE: spec 71 §3.3 rows and SPEC-JSON-TEXT-FLOAT-BRIDGE AC-2.
// PROMISE CLASS: normative compatibility vectors. Each expected tag, payload
// and error is the §3.3 contract; floats compare by bit pattern.
// MEASURED: `text_number_to_json` in the interpreter against independently
// written `Ok`/`Err` values, each row timed against ROW_DEADLINE.
// CLAIMED: unmarked spellings are exact integers, marked spellings are
// binary64 values, overflow is NumberNotFinite and a malformed whole
// spelling is NumberMalformed.
// THE GAP: integer rows stay inside signed 64-bit range (§3.3); no
// evaluator limit is measured.
#[test]
fn seed_text_number_to_json_rows() {
    let mut env = bridge();
    read_ok(&mut env, "fraction", b"2.5", "(JsonFloat 2.5)");
    read_ok(
        &mut env,
        "exact_integer_beyond_binary64",
        b"9007199254740993",
        "(JsonInt 9007199254740993)",
    );
    read_ok(&mut env, "negative_zero_integer", b"-0", "(JsonInt 0)");
    read_ok(
        &mut env,
        "negative_integer",
        b"-12",
        "(JsonInt (sub_int (0 : Int) (12 : Int)))",
    );
    read_ok(
        &mut env,
        "marked_integral_value",
        b"1E+2",
        "(JsonFloat 100.0)",
    );
    read_ok(
        &mut env,
        "marked_negative_zero",
        b"-0.0",
        &format!("(JsonFloat ({NEGATIVE_ZERO}))"),
    );
    read_err(&mut env, "overflow", b"1e400", "NumberNotFinite");
    read_err(&mut env, "cut_fraction", b"1.", "NumberMalformed");
    read_err(&mut env, "trailing_octet", b"1.5x", "NumberMalformed");
    read_err(&mut env, "leading_dot", b".5", "NumberMalformed");
    read_err(&mut env, "empty", b"", "NumberMalformed");

    // AC-2 as a Json value: the caller wraps the numeric result.
    row(
        &mut env,
        "wrapped_fraction",
        "Result NumberError Json",
        &format!(
            "match text_number_to_json {} {{ Ok n ↦ Ok NumberError Json (JsonNumber n); \
             Err e ↦ Err NumberError Json e }}",
            wire(b"2.5")
        ),
        "Ok NumberError Json (JsonNumber (JsonFloat 2.5))",
    );
}

// SOURCE: SPEC-JSON-TEXT-FLOAT-BRIDGE AC-2 refused twin; spec 71 §3.3.
// PROMISE CLASS: durable invariant.
// MEASURED: (1) the interpreter oracle distinguishes the conforming `2.5`
// result from the twin's `Ok (JsonInt 2)`; (2) a closed client refutes the
// twin's equation from the public marked law.
// CLAIMED: a bridge that sends `2.5` to `JsonInt 2` is nonconforming, and
// the law, not only the row, excludes it.
// THE GAP: the package-side mutation (float path returning JsonInt) is
// rejected by `ken check` at `float_not_int`, recorded in the handoff, not
// re-run here.
#[test]
fn refused_twin_sends_fraction_to_int() {
    let mut env = bridge();
    let (same, _) = evaluate(
        &mut env,
        "twin_value",
        "Read",
        &format!("text_number_to_json {}", wire(b"2.5")),
        "Ok NumberError JsonNumeric (JsonInt 2)",
    );
    assert!(!same, "the oracle must tell JsonFloat 2.5 from JsonInt 2");
    env.elaborate_file(&format!(
        r#"
const two : Int = 2

theorem twin_refused
    : Not (Equal Read (text_number_to_json {spelling})
        (Ok NumberError JsonNumeric (JsonInt two))) =
  text_number_to_json_marked {spelling} two Proved
"#,
        spelling = wire(b"2.5")
    ))
    .expect("the marked law refutes the twin's equation");
}

// SOURCE: spec 71 §3.1 and §3.3 reverse rows.
// PROMISE CLASS: normative compatibility vectors.
// MEASURED: `json_float_to_text` in the interpreter against hand-written
// octets and errors, each row timed.
// CLAIMED: the reverse keeps the float tag by appending `.0` to an unmarked
// printer result, leaves a marked one unchanged, and refuses non-finite
// values.
// THE GAP: the printer's own digits are the primitive's contract (18a
// §5.7.1); these rows check the bridge's handling of them.
#[test]
fn seed_json_float_to_text_rows() {
    let mut env = bridge();
    write_ok(&mut env, "integral_float", "2.0", b"2.0");
    write_ok(&mut env, "negative_zero", NEGATIVE_ZERO, b"-0.0");
    write_ok(&mut env, "fraction", "2.5", b"2.5");
    write_ok(&mut env, "hundred", "100.0", b"100.0");
    write_ok(&mut env, "large_exponent", "1.0e21", b"1e21");
    write_ok(&mut env, "small_fraction", "0.001", b"0.001");
    write_err(&mut env, "nan", "div_float 0.0 0.0", "NumberNotFinite");
    write_err(&mut env, "infinity", "div_float 1.0 0.0", "NumberNotFinite");
    write_err(
        &mut env,
        "negative_infinity",
        "div_float (sub_float 0.0 1.0) 0.0",
        "NumberNotFinite",
    );
}
