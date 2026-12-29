//! Section 73 §3: the reflected IEEE CRC-32 package, its two checked laws at
//! exact inherited trust, and the seed's known-answer rows in the interpreter.

use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use ken_elaborator::ElabEnv;
use ken_interp::eval::{eval, EvalStore, EvalVal};
use ken_kernel::{Decl, GlobalEnv, GlobalId, Term};

// Provisioned baseline for interpreter evaluation only; the loader, checker
// and elaboration run on the test thread. On the debug build the seed rows
// overflow at 2304 KiB and all complete at 2560 KiB (the nine-octet rows are
// the deepest); 5 MiB gives that bound 2x headroom.
const EVAL_STACK_BYTES: usize = 5 * 1024 * 1024;

const PACKAGE: &str = "Protocol.Encoding.Crc32";
const PROVIDERS: &[&str] = &[
    "Protocol.Encoding.Varint",
    "Data.Collections.Derived",
    "Core.Classes.LawfulClasses",
    "Core.Logic.Transport",
];
const LAWS: &[&str] = &["crc32_update_append", "crc32_append"];

const IMPORTS: &str = r#"
import Protocol.Encoding.Crc32
  (Crc32, MkCrc32, crc32_init, crc32_update, crc32_final, crc32,
   crc32_octets, crc32_value, crc32_update_append, crc32_append)
import Protocol.Encoding.Varint (Octet, MkOctet, octet_value)
import Data.Collections.Derived (list_append)
"#;

fn roots() -> Vec<PathBuf> {
    vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")]
}

fn with_providers() -> ElabEnv {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in PROVIDERS {
        env.elaborate_module_from_roots(&roots(), provider)
            .unwrap_or_else(|error| panic!("{provider} roots-loads: {error:?}"));
    }
    env
}

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

/// Every declaration that states a fact or an operation without a checked
/// body: an `Opaque` constant (axiom, postulate, opaque hole) or a
/// `Primitive`. Taken from the whole environment, not from the trusted base,
/// so a package-local postulate is in the population too. The kernel's `Top`,
/// its sole inhabitant `tt` (the surface `Proved`) and `Bottom` are excluded by
/// their checked identities, as in the record log's test: the kernel declares
/// them as fixed vocabulary, outside the trusted base. The proof that the
/// checksum by four bits is the one by bits closes finite cases with `Proved`.
fn unchecked(env: &GlobalEnv) -> BTreeSet<GlobalId> {
    let vocabulary = [env.top_id(), env.tt_id(), env.bottom_id()];
    env.declarations()
        .iter()
        .filter_map(|declaration| match declaration {
            Decl::Opaque { id, .. } | Decl::Primitive { id, .. } => Some(*id),
            _ => None,
        })
        .filter(|id| !vocabulary.contains(id))
        .collect()
}

/// Start at the checked proof body, not its proposition. Traverse each
/// reachable declaration once, and visit declaration types conservatively.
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

fn unchecked_reached(env: &GlobalEnv, law: GlobalId) -> (usize, BTreeSet<GlobalId>) {
    let closure = checked_body_closure(env, law);
    let hits = closure.intersection(&unchecked(env)).copied().collect();
    (closure.len(), hits)
}

/// Promise class: durable invariant.
///
/// MEASURED: a client theorem whose body reaches a local axiom through a
/// helper is reported with exactly that axiom, while its `Refl` twin at the
/// same proposition reports nothing; a theorem whose body uses the `add_int`
/// primitive reports exactly `add_int` beyond its `Refl` twin over `Int`. CLAIMED: the body observer used on the CRC
/// laws sees an indirect axiom or primitive dependency. THE GAP: it observes
/// checked terms only; it says nothing about the interpreter.
#[test]
fn body_observer_detects_axiom_and_primitive_dependencies() {
    let mut env = with_providers();
    env.elaborate_file(
        r#"
axiom crc_fixture_fact : (n : Nat) → Equal Nat n n

theorem crc_fixture_helper (n : Nat) : Equal Nat n n = crc_fixture_fact n

theorem clean_nat (n : Nat) : Equal Nat n n = Refl
theorem via_axiom (n : Nat) : Equal Nat n n = crc_fixture_helper n

theorem clean_int (n : Int) : Equal Int n n = Refl
theorem via_primitive (n : Int) : Equal Int (add_int n n) (add_int n n) = Refl
"#,
    )
    .expect("fixture bodies check");
    let id = |name: &str| env.globals[name];
    assert!(unchecked_reached(&env.env, id("clean_nat")).1.is_empty());
    let via_axiom = unchecked_reached(&env.env, id("via_axiom")).1;
    assert_eq!(via_axiom.len(), 1, "exactly the axiom: {via_axiom:?}");
    assert!(
        matches!(env.env.lookup(*via_axiom.first().unwrap()), Some(Decl::Opaque { name, .. })
            if name.rsplit('.').next() == Some("crc_fixture_fact")),
        "the reached identity is the fixture axiom"
    );
    // `Int` is itself a primitive carrier, so both Int twins reach it; the
    // body's use of `add_int` is the whole difference.
    let clean_int = unchecked_reached(&env.env, id("clean_int")).1;
    assert_eq!(clean_int, BTreeSet::from([id("Int")]));
    let via_primitive = unchecked_reached(&env.env, id("via_primitive")).1;
    assert_eq!(&via_primitive - &clean_int, BTreeSet::from([id("add_int")]));
}

/// Promise class: durable invariant.
///
/// MEASURED: the exact trusted `GlobalId` set is equal before and after
/// roots-loading the package and after elaborating open clients of both
/// laws; each law is a package-owned `Transparent` declaration whose checked
/// body closure contains no `Opaque` or `Primitive` declaration; the clients
/// apply each law at variables, not closed inputs. CLAIMED: both §3.2 laws are
/// proved in the package with zero trusted-base delta. THE GAP: the laws do
/// not pin the polynomial, initial value or complement; the seed rows below
/// do.
#[test]
fn laws_are_owned_checked_and_trust_neutral() {
    let mut env = with_providers();
    let before = trusted(&env);
    let owned = env
        .elaborate_module_from_roots(&roots(), PACKAGE)
        .expect("Crc32 roots-loads with its checked laws");
    let after = trusted(&env);
    assert_eq!(before, after, "package changes exact trusted GlobalIds");
    eprintln!(
        "trusted GlobalIds {} -> {}; exact set equal",
        before.len(),
        after.len()
    );
    for law in LAWS {
        let id = env.globals[&format!("{PACKAGE}.{law}")];
        assert!(owned.contains(&id), "expected an owned {law}");
        let (seen, hits) = unchecked_reached(&env.env, id);
        assert!(hits.is_empty(), "{law} reaches unchecked {hits:?}");
        eprintln!("{law} ({id:?}): {seen} reachable identities, none unchecked");
    }
    env.elaborate_file(IMPORTS).expect("public imports");
    env.elaborate_file(
        r#"
theorem open_update_append (register : Crc32) (xs : List Octet) (ys : List Octet)
    : Equal Crc32 (crc32_update register (list_append Octet xs ys))
        (crc32_update (crc32_update register xs) ys) =
  crc32_update_append register xs ys

theorem open_append (xs : List Octet) (ys : List Octet)
    : Equal Crc32 (crc32 (list_append Octet xs ys))
        (crc32_final (crc32_update (crc32_update crc32_init xs) ys)) =
  crc32_append xs ys
"#,
    )
    .expect("both exact open law signatures");
    assert_eq!(before, trusted(&env), "clients add no trust");
}

fn package() -> ElabEnv {
    let mut env = with_providers();
    env.elaborate_module_from_roots(&roots(), PACKAGE)
        .expect("Crc32 roots-loads");
    env.elaborate_file(IMPORTS).expect("public imports");
    env
}

fn octet(byte: u8) -> String {
    let bits: Vec<_> = (0..8)
        .map(|i| {
            if byte & (1 << i) != 0 {
                "True"
            } else {
                "False"
            }
        })
        .collect();
    format!("(MkOctet {})", bits.join(" "))
}

fn wire(xs: &[u8]) -> String {
    xs.iter()
        .rev()
        .fold("(Nil Octet)".to_owned(), |tail, byte| {
            format!("(Cons Octet {} {tail})", octet(*byte))
        })
}

// Both expressions elaborate at the same type. Compare runtime payloads,
// not the interpreter's captured environments for constructor parameters.
fn same_ground(globals: &GlobalEnv, lhs: &EvalVal, rhs: &EvalVal) -> bool {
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
                    .all(|(x, y)| same_ground(globals, x, y))
        }
        (EvalVal::Int(a), EvalVal::Int(b)) => a == b,
        (EvalVal::BigInt(a), EvalVal::BigInt(b)) => a == b,
        _ => false,
    }
}

/// Evaluate `observed` and `expected` at `ty` in the interpreter and require
/// equal ground values. Returns the time to evaluate `observed`.
fn eval_row(env: &mut ElabEnv, label: &str, ty: &str, observed: &str, expected: &str) -> Duration {
    let mut elaborate = |role: &str, src: &str| {
        env.elaborate_expr(label, &format!("({src} : {ty})"))
            .unwrap_or_else(|error| panic!("{label} ({role}): {error:?}"))
            .0
    };
    let observed = elaborate("observed", observed);
    let expected = elaborate("expected", expected);
    let globals = &env.env;
    let prelude = &env.prelude_env;
    let nil_record = env.class_env.record_nil_val_id;
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name(format!("evaluate {label}"))
            .stack_size(EVAL_STACK_BYTES)
            .spawn_scoped(scope, move || {
                let mut store = EvalStore::for_prelude(prelude);
                store.num_values.insert(nil_record, EvalVal::Int(0));
                let start = Instant::now();
                let got = eval(&[], &observed, globals, &mut store);
                let elapsed = start.elapsed();
                let want = eval(&[], &expected, globals, &mut store);
                assert!(
                    same_ground(globals, &got, &want),
                    "{label}: got {got:?}, expected {want:?}"
                );
                elapsed
            })
            .expect("start interpreter evaluation")
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    })
}

/// Observe `crc` through both public views: `crc32_value` against `value` and
/// `crc32_octets` against the four little-endian octets of `value`, which the
/// test derives from the literal rather than from the package.
fn observe(env: &mut ElabEnv, label: &str, crc: &str, value: u32) {
    let as_int = eval_row(
        env,
        &format!("{label} value"),
        "Int",
        &format!("crc32_value ({crc})"),
        &format!("({value} : Int)"),
    );
    let as_octets = eval_row(
        env,
        &format!("{label} octets"),
        "List Octet",
        &format!("crc32_octets ({crc})"),
        &wire(&value.to_le_bytes()),
    );
    eprintln!("{label}: crc32_value {as_int:?}, crc32_octets {as_octets:?} (interpreter)");
}

const ASCII: &[u8] = b"123456789";

/// Seed row `crc32-empty-input`. Promise class: normative compatibility
/// vector.
///
/// MEASURED: `crc32 []` evaluates in the interpreter to 0 through
/// `crc32_value` and to four zero octets through `crc32_octets`. CLAIMED: the
/// all-ones initial register is complemented to zero with no input. THE GAP:
/// this row alone does not separate the initial value from the complement.
#[test]
fn seed_crc32_empty_input() {
    let mut env = package();
    observe(&mut env, "empty input", &format!("crc32 {}", wire(&[])), 0);
}

/// Seed row `crc32-ascii-standard-check`. Promise class: normative
/// compatibility vector.
///
/// MEASURED: `crc32` of the nine ASCII octets `123456789` evaluates to
/// 3421780262 (0xCBF43926) and to the octets 26 39 F4 CB. CLAIMED: the
/// reflected polynomial, initial value, complement and stored order match the
/// standard check value. THE GAP: one vector does not establish the step for
/// every input.
#[test]
fn seed_crc32_ascii_standard_check() {
    let mut env = package();
    observe(
        &mut env,
        "ascii 123456789",
        &format!("crc32 {}", wire(ASCII)),
        0xCBF4_3926,
    );
}

/// Seed row `crc32-detects-one-bit-change`. Promise class: normative
/// compatibility vector.
///
/// MEASURED: the standard input and its twin with bit 7 of the last octet
/// set (0x39 to 0xB9) evaluate to 0xCBF43926 and 0x264CBA06. CLAIMED: the
/// high bit of an octet is fed, and this one-bit change changes the checksum.
/// THE GAP: one pair is a witness, not a collision-freedom claim.
#[test]
fn seed_crc32_detects_one_bit_change() {
    let mut env = package();
    let mut changed = ASCII.to_vec();
    changed[8] = 0xB9;
    observe(
        &mut env,
        "one-bit a",
        &format!("crc32 {}", wire(ASCII)),
        0xCBF4_3926,
    );
    observe(
        &mut env,
        "one-bit b",
        &format!("crc32 {}", wire(&changed)),
        0x264C_BA06,
    );
}

/// Seed row `crc32-two-chunk-agrees-with-one-shot`. Promise class: durable
/// invariant, with the seed's known answers.
///
/// MEASURED: with `xs = 1234` and `ys = 56789`, the one-shot `crc32 (xs ++ ys)`
/// and the resumed `crc32_final (crc32_update (crc32_update crc32_init xs)
/// ys)` both evaluate to 0xCBF43926 in both views; the two false twins,
/// finalizing between the chunks and restarting from `crc32_init` for `ys`,
/// evaluate to the seed's 0xF22931C4 and 0x131DA070. CLAIMED: the public
/// unfinalized register resumes across a split. THE GAP: one split; the law
/// for every split is `crc32_append`, checked above.
#[test]
fn seed_crc32_two_chunk_agrees_with_one_shot() {
    let mut env = package();
    let (xs, ys) = (wire(&ASCII[..4]), wire(&ASCII[4..]));
    observe(
        &mut env,
        "two-chunk one-shot",
        &format!("crc32 (list_append Octet {xs} {ys})"),
        0xCBF4_3926,
    );
    observe(
        &mut env,
        "two-chunk resumed",
        &format!("crc32_final (crc32_update (crc32_update crc32_init {xs}) {ys})"),
        0xCBF4_3926,
    );
    observe(
        &mut env,
        "false twin: finalized between chunks",
        &format!("crc32_final (crc32_update (crc32_final (crc32_update crc32_init {xs})) {ys})"),
        0xF229_31C4,
    );
    observe(
        &mut env,
        "false twin: restarted for ys",
        &format!("crc32_final (crc32_update crc32_init {ys})"),
        0x131D_A070,
    );
}

/// Spec 73 §1.1 `octet_value`, which `crc32_value` reads each stored octet
/// with since it moved from a private Crc32 helper to Varint. Promise class:
/// normative compatibility vector.
///
/// MEASURED: `octet_value` evaluates in the interpreter to the unsigned value
/// of each octet, computed here from the byte literal, for the extremes, each
/// single bit, and a mixed octet. CLAIMED: all eight bits count, bit `i` with
/// weight `2^i` and bit 7 with 128, never as a sign or continuation flag.
/// THE GAP: eleven of 256 octets; the CRC value rows above observe the same
/// reader on the stored octets of every seed checksum.
#[test]
fn octet_value_reads_all_eight_bits() {
    let mut env = package();
    let singles = (0..8).map(|i| 1u8 << i);
    for byte in [0x00, 0xFF, 0xCB].into_iter().chain(singles) {
        eval_row(
            &mut env,
            &format!("octet_value {byte:#04x}"),
            "Int",
            &format!("octet_value {}", octet(byte)),
            &format!("({byte} : Int)"),
        );
    }
}
