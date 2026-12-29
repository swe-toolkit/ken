//! Section 73 §4: the checksummed record log, its two recovery laws at exact
//! inherited trust, and the seven seed rows in the interpreter.

use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use ken_elaborator::ElabEnv;
use ken_interp::eval::{ctor_view, eval, CheckedNatIds, EvalStore, EvalVal};
use ken_kernel::{Decl, GlobalEnv, GlobalId, Term};

// Provisioned baseline for interpreter evaluation only; the loader, checker
// and elaboration run on the test thread. On the debug build the seed rows
// overflow at 2560 KiB and all complete at 2816 KiB; 6 MiB gives that bound
// about 2x headroom.
const EVAL_STACK_BYTES: usize = 6 * 1024 * 1024;

// The seed states no numeric deadline. This is the fixed 30-second harness
// deadline the protocol seeds use (seed-message-framing.md), applied to each
// interpreter evaluation; it is a harness limit, not a timing guarantee.
const ROW_DEADLINE: Duration = Duration::from_secs(30);

const PACKAGE: &str = "Protocol.Encoding.RecordLog";
const PROVIDERS: &[&str] = &[
    "Protocol.Encoding.Varint",
    "Protocol.Encoding.Frame",
    "Protocol.Encoding.Crc32",
    "Data.Collections.Derived",
    "Data.Collections.List",
    "Data.Numeric.Nat.Arithmetic",
    "Core.Logic.Compare",
    "Core.Classes.LawfulClasses",
    "Core.Logic.Transport",
];
const LAWS: &[&str] = &["recover_encode_log", "recover_torn_tail"];

const IMPORTS: &str = r#"
import Protocol.Encoding.RecordLog
  (Recovery, Recovered, encode_record, encode_log, append_record, recover,
   recover_encode_log, recover_torn_tail)
import Protocol.Encoding.Varint (Octet, MkOctet)
import Data.Collections.Derived (list_append)
import Data.Collections.List (length)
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
/// so a package-local postulate is in the population too. The kernel's
/// `Top`, its sole inhabitant `tt` (the surface `Proved`) and `Bottom` are
/// excluded by their checked identities: the kernel declares them as fixed
/// vocabulary, like `Type` and `Ω`, outside the trusted base. The proofs here
/// close collapsed goals with `Proved`, and Frame's inherited
/// `frame_incomplete_prefix` discharges impossible arms with `absurd`.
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
/// primitive reports exactly `add_int` beyond its `Refl` twin over `Int`; a
/// theorem closed by `Proved` in every branch reports nothing, while its twin
/// that reaches the axiom in one branch beside a `Proved` branch reports
/// exactly the axiom; a theorem that discharges an impossible premise with
/// `absurd` reports nothing. CLAIMED: the body observer used on the
/// record-log laws sees an indirect axiom or primitive dependency, including
/// one inside a match branch, and its `Top`/`tt`/`Bottom` exclusion hides
/// nothing else. THE GAP: it observes checked terms only; it says nothing
/// about the interpreter.
#[test]
fn body_observer_detects_axiom_and_primitive_dependencies() {
    let mut env = with_providers();
    env.elaborate_file(
        r#"
axiom log_fixture_fact : (n : Nat) → Equal Nat n n

theorem log_fixture_helper (n : Nat) : Equal Nat n n = log_fixture_fact n

theorem clean_nat (n : Nat) : Equal Nat n n = Refl
theorem via_axiom (n : Nat) : Equal Nat n n = log_fixture_helper n

theorem clean_int (n : Int) : Equal Int n n = Refl
theorem via_primitive (n : Int) : Equal Int (add_int n n) (add_int n n) = Refl

fn log_fixture_true (b : Bool) : Bool = True

theorem clean_proved (b : Bool) : Equal Bool (log_fixture_true b) True =
  match b {
    True ↦ Proved;
    False ↦ Proved
  }

theorem log_fixture_bridge (n : Nat) (fact : Equal Nat n n) (b : Bool)
    : Equal Bool (log_fixture_true b) True = Proved

theorem clean_absurd (impossible : Equal Bool True False) : Equal Nat Zero (Suc Zero) =
  absurd impossible

theorem proved_beside_axiom (n : Nat) (b : Bool) : Equal Bool (log_fixture_true b) True =
  match b {
    True ↦ log_fixture_bridge n (log_fixture_helper n) True;
    False ↦ Proved
  }
"#,
    )
    .expect("fixture bodies check");
    let id = |name: &str| env.globals[name];
    assert!(unchecked_reached(&env.env, id("clean_nat")).1.is_empty());
    let via_axiom = unchecked_reached(&env.env, id("via_axiom")).1;
    assert_eq!(via_axiom.len(), 1, "exactly the axiom: {via_axiom:?}");
    assert!(
        matches!(env.env.lookup(*via_axiom.first().unwrap()), Some(Decl::Opaque { name, .. })
            if name.rsplit('.').next() == Some("log_fixture_fact")),
        "the reached identity is the fixture axiom"
    );
    // `Int` is itself a primitive carrier, so both Int twins reach it; the
    // body's use of `add_int` is the whole difference.
    let clean_int = unchecked_reached(&env.env, id("clean_int")).1;
    assert_eq!(clean_int, BTreeSet::from([id("Int")]));
    let via_primitive = unchecked_reached(&env.env, id("via_primitive")).1;
    assert_eq!(&via_primitive - &clean_int, BTreeSet::from([id("add_int")]));
    assert!(unchecked_reached(&env.env, id("clean_proved")).1.is_empty());
    assert!(unchecked_reached(&env.env, id("clean_absurd")).1.is_empty());
    assert_eq!(
        unchecked_reached(&env.env, id("proved_beside_axiom")).1,
        via_axiom,
        "the branch axiom, and nothing else"
    );
}

/// Promise class: durable invariant.
///
/// MEASURED: the exact trusted `GlobalId` set is equal before and after
/// roots-loading the package and after elaborating open clients of both
/// laws; each law is a package-owned `Transparent` declaration whose checked
/// body closure contains no `Opaque` or `Primitive` declaration beyond the
/// kernel's `Top`, `tt` and `Bottom` vocabulary; the clients
/// apply each law at variables, not closed inputs. CLAIMED: both §4.3 laws
/// are proved in the package with zero trusted-base delta. THE GAP: neither
/// law observes the checksum comparison (spec §4.4); the bit-flip seed row
/// below is the pin on rejection.
#[test]
fn laws_are_owned_checked_and_trust_neutral() {
    let mut env = with_providers();
    let before = trusted(&env);
    let owned = env
        .elaborate_module_from_roots(&roots(), PACKAGE)
        .expect("RecordLog roots-loads with its checked laws");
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
theorem open_round_trip (records : List (List Octet))
    : Equal Recovery (recover (encode_log records))
        (Recovered records (length Octet (encode_log records))) =
  recover_encode_log records

theorem open_torn_tail
      (records : List (List Octet)) (payload : List Octet)
      (pre : List Octet) (o : Octet) (post : List Octet)
    : Equal (List Octet) (list_append Octet pre (Cons Octet o post)) (encode_record payload)
      → Equal Recovery (recover (list_append Octet (encode_log records) pre))
          (Recovered records (length Octet (encode_log records))) =
  recover_torn_tail records payload pre o post
"#,
    )
    .expect("both exact open law signatures");
    assert_eq!(before, trusted(&env), "clients add no trust");
}

fn package() -> ElabEnv {
    let mut env = with_providers();
    env.elaborate_module_from_roots(&roots(), PACKAGE)
        .expect("RecordLog roots-loads");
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
fn same_ground(globals: &GlobalEnv, nat: &CheckedNatIds, lhs: &EvalVal, rhs: &EvalVal) -> bool {
    if let (Some((a, xs)), Some((b, ys))) = (ctor_view(lhs, Some(nat)), ctor_view(rhs, Some(nat))) {
        let Some((family, ctor)) = globals.constructor(a) else {
            return false;
        };
        let params = family.params.len();
        let arity = params + family.constructors[ctor].args.len();
        return a == b
            && xs.len() == arity
            && ys.len() == arity
            && xs[params..]
                .iter()
                .zip(&ys[params..])
                .all(|(x, y)| same_ground(globals, nat, x, y));
    }
    match (lhs, rhs) {
        (EvalVal::Int(a), EvalVal::Int(b)) => a == b,
        (EvalVal::BigInt(a), EvalVal::BigInt(b)) => a == b,
        _ => false,
    }
}

/// Evaluate `observed` and `expected` at `ty` in the interpreter and require
/// equal ground values. Returns the time to evaluate `observed`, which must
/// finish within `ROW_DEADLINE`.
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
                assert!(
                    elapsed < ROW_DEADLINE,
                    "{label}: evaluation took {elapsed:?}, over {ROW_DEADLINE:?}"
                );
                let want = eval(&[], &expected, globals, &mut store);
                assert!(
                    same_ground(globals, store.checked_nat_ids().unwrap(), &got, &want),
                    "{label}: got {got:?}, expected {want:?}"
                );
                elapsed
            })
            .expect("start interpreter evaluation")
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    })
}

// The seed's shared vectors, written from its literal octets. None is
// computed from the package or from a CRC routine in this test.
const P2: &[u8] = b"123456789";
const P3: &[u8] = &[0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0xB9];
const R1: &[u8] = &[0x04, 0x00, 0x00, 0x00, 0x00];
const R2_HEAD: &[u8] = &[0x0D, 0x26, 0x39, 0xF4, 0xCB];
const R3_HEAD: &[u8] = &[0x0D, 0x06, 0xBA, 0x4C, 0x26];

fn cat(pieces: &[&[u8]]) -> Vec<u8> {
    pieces.concat()
}

fn r2() -> Vec<u8> {
    cat(&[R2_HEAD, P2])
}

fn r3() -> Vec<u8> {
    cat(&[R3_HEAD, P3])
}

fn nat(n: usize) -> String {
    (0..n).fold("Zero".to_owned(), |inner, _| format!("(Suc {inner})"))
}

fn payloads(records: &[&[u8]]) -> String {
    records
        .iter()
        .rev()
        .fold("(Nil (List Octet))".to_owned(), |tail, payload| {
            format!("(Cons (List Octet) {} {tail})", wire(payload))
        })
}

fn recovered(records: &[&[u8]], valid: usize) -> String {
    format!("Recovered {} {}", payloads(records), nat(valid))
}

/// Evaluate `recover` of the literal log and require `Recovered records
/// valid`, comparing both the returned payloads and the offset.
fn recover_row(
    env: &mut ElabEnv,
    label: &str,
    log: &[u8],
    records: &[&[u8]],
    valid: usize,
) -> Duration {
    eval_row(
        env,
        label,
        "Recovery",
        &format!("recover {}", wire(log)),
        &recovered(records, valid),
    )
}

/// Seed row `record-log-three-record-round-trip`. Promise class: normative
/// compatibility vector.
///
/// MEASURED: `encode_record` of `p1 = []`, `p2 = 123456789` and the one-bit
/// twin `p3` evaluate to the seed's literal wires `r1`, `r2` and `r3`;
/// `encode_log [p1, p2, p3]` and `append_record (encode_log [p1, p2]) p3`
/// both evaluate to `r1 ++ r2 ++ r3`; recovering that log returns
/// `Recovered [p1, p2, p3] 33`. CLAIMED: the stored layout is the length
/// prefix, then the four little-endian CRC octets of the payload alone, then
/// the payload, and recovery returns the records in order with the full log
/// length. THE GAP: three payloads; the round trip for every record list is
/// `recover_encode_log`, checked above.
#[test]
fn seed_record_log_three_record_round_trip() {
    let mut env = package();
    let wire_bytes = cat(&[R1, &r2(), &r3()]);
    let three = format!("Cons (List Octet) {} {}", wire(&[]), payloads(&[P2, P3]));
    let two = format!("Cons (List Octet) {} {}", wire(&[]), payloads(&[P2]));
    let mut total = Duration::ZERO;
    for (label, observed, expected) in [
        (
            "encode_record p1",
            format!("encode_record {}", wire(&[])),
            wire(R1),
        ),
        (
            "encode_record p2",
            format!("encode_record {}", wire(P2)),
            wire(&r2()),
        ),
        (
            "encode_record p3",
            format!("encode_record {}", wire(P3)),
            wire(&r3()),
        ),
        (
            "encode_log [p1, p2, p3]",
            format!("encode_log ({three})"),
            wire(&wire_bytes),
        ),
        (
            "append_record (encode_log [p1, p2]) p3",
            format!("append_record (encode_log ({two})) {}", wire(P3)),
            wire(&wire_bytes),
        ),
    ] {
        let elapsed = eval_row(&mut env, label, "List Octet", &observed, &expected);
        eprintln!("round trip: {label}: {elapsed:?} (interpreter)");
        total += elapsed;
    }
    let elapsed = eval_row(
        &mut env,
        "recover (encode_log [p1, p2, p3])",
        "Recovery",
        &format!("recover (encode_log ({three}))"),
        &recovered(&[&[], P2, P3], 33),
    );
    eprintln!("round trip: recover (encode_log [p1, p2, p3]): {elapsed:?} (interpreter)");
    total += elapsed;
    eprintln!("row record-log-three-record-round-trip: {total:?} total");
}

/// Seed row `record-log-torn-tail-cuts`. Promise class: durable invariant.
///
/// MEASURED: for every cut from 0 through 13 of the 14-octet `r3`, recovering
/// `r1 ++ r2 ++ r3[..cut]` returns `Recovered [p1, p2] 19`. CLAIMED: a strict
/// prefix of the next record, including the empty one at the record start,
/// leaves the first two records and their end offset unchanged. THE GAP: one
/// log; the generic statement is `recover_torn_tail`, checked above.
#[test]
fn seed_record_log_torn_tail_cuts() {
    let mut env = package();
    let first_two = cat(&[R1, &r2()]);
    let r3 = r3();
    let mut total = Duration::ZERO;
    for cut in 0..r3.len() {
        let log = cat(&[&first_two, &r3[..cut]]);
        let elapsed = recover_row(
            &mut env,
            &format!("torn tail cut {cut}"),
            &log,
            &[&[], P2],
            19,
        );
        eprintln!("torn tail: cut {cut}: {elapsed:?} (interpreter)");
        total += elapsed;
    }
    eprintln!("row record-log-torn-tail-cuts: 14 cuts, {total:?} total");
}

/// Seed row `record-log-bit-flip-stops-at-second-record`. Promise class:
/// normative compatibility vector.
///
/// MEASURED: with the last payload octet of `r2` changed from 0x39 to 0xB9
/// and its length and stored checksum kept, recovering `r1 ++ r2_bad ++ r3`
/// returns `Recovered [p1] 5`. CLAIMED: recovery compares the stored checksum
/// with the payload's CRC and stops at the first mismatch without scanning
/// the complete third record. THE GAP: one changed bit; this is not a
/// detection law. A reader that skips or self-compares the checksum returns
/// `Recovered [p1, p3, p3] 33` here, which this row rejects.
#[test]
fn seed_record_log_bit_flip_stops_at_second_record() {
    let mut env = package();
    let r2_bad = cat(&[R2_HEAD, P3]);
    assert_eq!(r2_bad.len(), r2().len());
    let log = cat(&[R1, &r2_bad, &r3()]);
    let elapsed = recover_row(&mut env, "bit flip in record two", &log, &[&[]], 5);
    eprintln!("row record-log-bit-flip-stops-at-second-record: {elapsed:?} (interpreter)");
}

/// Seed row `record-log-empty-input`. Promise class: durable invariant.
///
/// MEASURED: `encode_log []` evaluates to the empty octet list and
/// `recover []` to `Recovered [] 0`. CLAIMED: an empty record list writes
/// nothing, and an empty log recovers nothing at offset zero. THE GAP: an
/// incomplete first record is the torn-tail and malformed rows' concern.
#[test]
fn seed_record_log_empty_input() {
    let mut env = package();
    let encoded = eval_row(
        &mut env,
        "encode_log []",
        "List Octet",
        "encode_log (Nil (List Octet))",
        &wire(&[]),
    );
    let recovered = recover_row(&mut env, "recover []", &[], &[], 0);
    eprintln!(
        "row record-log-empty-input: encode_log {encoded:?}, recover {recovered:?} (interpreter)"
    );
}

/// Seed row `record-log-append-does-not-validate`. Promise class: durable
/// invariant.
///
/// MEASURED: `append_record [0x80] p1` evaluates to
/// `[0x80, 0x04, 0x00, 0x00, 0x00, 0x00]`. CLAIMED: appending keeps the
/// supplied log octets, here an incomplete length prefix, and adds the
/// encoded record after them. THE GAP: one input log.
#[test]
fn seed_record_log_append_does_not_validate() {
    let mut env = package();
    let elapsed = eval_row(
        &mut env,
        "append_record [0x80] p1",
        "List Octet",
        &format!("append_record {} {}", wire(&[0x80]), wire(&[])),
        &wire(&[0x80, 0x04, 0x00, 0x00, 0x00, 0x00]),
    );
    eprintln!("row record-log-append-does-not-validate: {elapsed:?} (interpreter)");
}

/// Seed row `record-log-malformed-frame-stops`. Promise class: durable
/// invariant.
///
/// MEASURED: recovering `[0x80, 0x00] ++ r1`, a non-minimal length prefix
/// followed by a complete record, returns `Recovered [] 0`. CLAIMED: a
/// malformed frame stops recovery, and the reader does not search past it for
/// a later frame. THE GAP: one malformed spelling.
#[test]
fn seed_record_log_malformed_frame_stops() {
    let mut env = package();
    let log = cat(&[&[0x80, 0x00], R1]);
    let elapsed = recover_row(&mut env, "malformed first frame", &log, &[], 0);
    eprintln!("row record-log-malformed-frame-stops: {elapsed:?} (interpreter)");
}

/// Seed row `record-log-short-checksum-body-stops`. Promise class: durable
/// invariant.
///
/// MEASURED: recovering `[0x03, 0x00, 0x00, 0x00] ++ r1`, a frame with a
/// three-octet body followed by a complete record, returns `Recovered [] 0`.
/// CLAIMED: a body shorter than four checksum octets stops recovery, and the
/// next record's octets are not borrowed to fill the checksum. THE GAP: one
/// short length.
#[test]
fn seed_record_log_short_checksum_body_stops() {
    let mut env = package();
    let log = cat(&[&[0x03, 0x00, 0x00, 0x00], R1]);
    let elapsed = recover_row(&mut env, "short checksum body", &log, &[], 0);
    eprintln!("row record-log-short-checksum-body-stops: {elapsed:?} (interpreter)");
}

/// The two sizes of the cost row, in tens of records of five octets.
const COST_RECORDS: (usize, usize) = (12, 48);

/// Rounds of the cost row: at least the first number, and more only while the
/// ratio is too high, up to the second.
const COST_ROUNDS: (usize, usize) = (3, 5);

/// The limit on the ratio of the two times.
const COST_RATIO: f64 = 6.0;

/// The processor time that this thread has used. Time in which another process
/// has the processor does not count, as it would on a wall clock.
fn thread_time() -> Duration {
    #[repr(C)]
    struct Timespec {
        seconds: i64,
        nanoseconds: std::ffi::c_long,
    }
    extern "C" {
        fn clock_gettime(clock: i32, time: *mut Timespec) -> i32;
    }
    /// The number of this clock on Linux.
    const CLOCK_THREAD_CPUTIME_ID: i32 = 3;
    let mut time = Timespec {
        seconds: 0,
        nanoseconds: 0,
    };
    // SAFETY: `time` is writable and has the layout of the C library's `timespec`
    // on a 64-bit Linux.
    let status = unsafe { clock_gettime(CLOCK_THREAD_CPUTIME_ID, &mut time) };
    assert_eq!(status, 0, "the clock of this thread can be read");
    Duration::new(
        u64::try_from(time.seconds).expect("a thread's time is not negative"),
        u32::try_from(time.nanoseconds).expect("a part of a second fits"),
    )
}

/// The time to recover a log of `tens` times ten empty payloads, from a fresh store.
/// The offset that recovery answers is checked after the clock stops.
fn recovery_time(env: &mut ElabEnv, tens: usize) -> Duration {
    let (tens, ten, octets) = (nat(tens), nat(10), 5 * 10 * tens as u64);
    let source = format!("(offset (recover (repeated (mul {tens} {ten}) (Nil Octet))) : Nat)");
    let (observed, _) = env
        .elaborate_expr("cost", &source)
        .expect("the row elaborates");
    let globals = &env.env;
    let prelude = &env.prelude_env;
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name("recovery cost".to_owned())
            .stack_size(EVAL_STACK_BYTES)
            .spawn_scoped(scope, move || {
                let mut store = EvalStore::for_prelude(prelude);
                let start = thread_time();
                let offset = eval(&[], &observed, globals, &mut store);
                let elapsed = thread_time() - start;
                let expected = store.checked_nat_ids().unwrap().value(octets);
                assert_eq!(format!("{offset:?}"), format!("{expected:?}"));
                elapsed
            })
            .expect("start interpreter evaluation")
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    })
}

/// APP-KV-SERVICE-STARTS-FROM-A-LONG-LOG AC-1. Promise class: durable invariant:
/// any recovery whose work for one record does not grow with the log keeps it
/// green.
///
/// MEASURED: recovery of 120 and of 480 empty records gives the offsets 600 and
/// 2,400, and the fastest run of the second takes less than six times the
/// processor time of the fastest of the first. The two run in turn, three rounds
/// at least and five at most. CLAIMED: recovery takes time in proportion to the
/// log: the ratio is 3.8. With an offset that is added so that each record walks
/// the whole rest of the log (`add size valid` in `accept`) it is 8.6.
/// THE GAP: a ratio of processor times at one pair of sizes, not a count of steps.
/// Many short records and not few long ones, because a walk over the offset costs
/// records times octets.
#[test]
fn the_cost_of_recovery_grows_with_the_log() {
    let mut env = package();
    env.elaborate_file(&format!(
        "import Data.Numeric.Nat.Arithmetic (mul)\n\
         fn repeated (n : Nat) (log : List Octet) : List Octet =\n\
           match n {{ Zero ↦ log; Suc m ↦ repeated m (list_append Octet {} log) }}\n\
         fn offset (found : Recovery) : Nat = match found {{ Recovered _ valid ↦ valid }}",
        wire(R1)
    ))
    .expect("the helpers elaborate");
    let (few, many) = COST_RECORDS;
    let (least, most) = COST_ROUNDS;
    let (mut fastest_few, mut fastest_many) = (Duration::MAX, Duration::MAX);
    let mut ratio = f64::MAX;
    for round in 1..=most {
        fastest_few = fastest_few.min(recovery_time(&mut env, few));
        fastest_many = fastest_many.min(recovery_time(&mut env, many));
        ratio = fastest_many.as_secs_f64() / fastest_few.as_secs_f64();
        eprintln!(
            "recovery cost: round {round}, {few}0 records {fastest_few:?}, {many}0 records \
             {fastest_many:?}, ratio {ratio:.2}"
        );
        if round >= least && ratio < COST_RATIO {
            break;
        }
    }
    assert!(
        ratio < COST_RATIO,
        "four times the records took {ratio:.2} times as long"
    );
}
