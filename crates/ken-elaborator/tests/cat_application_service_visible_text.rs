//! Chapter 76 §1.1: `visible` and `visible_text` in
//! `Application.Service.Connection`. The seed client of
//! `conformance/stdlib/application-service/seed-visible-text.md` is
//! kernel-checked here, and the evaluated conversion is compared with octets
//! built independently from Rust integers.

use std::path::PathBuf;

use ken_elaborator::{ElabEnv, NumericLitVal};
use ken_interp::eval::{decimal_value, eval, EvalStore, EvalVal, ListCharIds};
use ken_kernel::Decl;

const IMPORTS: &str = r#"
import Application.Service.Connection (Wire, visible, visible_text)
import Protocol.Encoding.Varint (Octet, MkOctet)
"#;

// The accepted client of the seed, as corrected by its erratum (a3a34681d):
// the two non-empty order rows are closed by `Refl` at `List Octet`. The
// kernel reduces both the predicate and the conversion.
const SEED_CLIENT: &str = r#"
const text_empty : String = ""
const text_forward : String = " A~"
const text_backward : String = "~A "
const text_space : String = " "
const text_tilde : String = "~"
const text_unit_sep : String = "a\u{1F}b"
const text_del : String = "a\u{7F}b"
const text_tab : String = "a\tb"
const text_e_acute : String = "a\u{E9}b"
const text_spaced : String = "a b"
const text_request : String = "GET /x"

theorem empty_is_visible : Equal Bool (visible text_empty) True = Proved
theorem leading_space_is_visible : Equal Bool (visible text_forward) True = Proved
theorem trailing_space_is_visible : Equal Bool (visible text_backward) True = Proved

theorem lower_edge_is_visible : Equal Bool (visible text_space) True = Proved
theorem upper_edge_is_visible : Equal Bool (visible text_tilde) True = Proved
theorem below_lower_edge : Equal Bool (visible text_unit_sep) False = Proved
theorem above_upper_edge : Equal Bool (visible text_del) False = Proved
theorem middle_tab : Equal Bool (visible text_tab) False = Proved
theorem middle_non_ascii : Equal Bool (visible text_e_acute) False = Proved

theorem spaced_text_is_visible : Equal Bool (visible text_spaced) True = Proved
theorem request_prefix_is_visible : Equal Bool (visible text_request) True = Proved
const spaced_wire : Wire = visible_text "a b" Proved

const x20 : Octet = MkOctet False False False False False True False False
const x41 : Octet = MkOctet True False False False False False True False
const x7e : Octet = MkOctet False True True True True True True False

theorem empty_wire : Equal Wire (visible_text text_empty Proved) (Nil Octet) = Proved
theorem wire_in_order
    : Equal (List Octet) (visible_text text_forward Proved)
        (Cons Octet x20 (Cons Octet x41 (Cons Octet x7e (Nil Octet)))) = Refl
theorem wire_other_order
    : Equal (List Octet) (visible_text text_backward Proved)
        (Cons Octet x7e (Cons Octet x41 (Cons Octet x20 (Nil Octet)))) = Refl
"#;

fn env_with_imports() -> ElabEnv {
    let mut env = ElabEnv::new().expect("base environment");
    env.set_catalog_roots_v1(&[
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
    ])
    .expect("checked catalog root");
    env.elaborate_file(IMPORTS).expect("client imports");
    env
}

/// The stated stack for every row: a provisioned baseline, not a depth
/// claim. Measured on this file's rows (dev profile, `Builder::stack_size`,
/// `RUST_MIN_STACK` unset), as largest overflowing / smallest passing size:
/// seed client 2 / 3 MiB, proof refusal 1 / 2 MiB, evaluation sweep
/// 3 / 4 MiB. The deepest row needs at most 4 MiB; 32 MiB is 8x that, which
/// absorbs frame-size drift between compiler versions and profiles.
const STACK_BYTES: usize = 32 * 1024 * 1024;

fn on_stated_stack(body: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(STACK_BYTES)
        .spawn(body)
        .expect("spawn the stated-stack thread")
        .join()
        .unwrap_or_else(|p| std::panic::resume_unwind(p));
}

fn store_for(env: &ElabEnv) -> EvalStore {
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
    store
}

fn value(env: &ElabEnv, store: &mut EvalStore, binding: &str) -> EvalVal {
    let Some(Decl::Transparent { body, .. }) = env.env.lookup(env.globals[binding]) else {
        panic!("{binding} did not elaborate to a transparent body");
    };
    eval(&[], body, &env.env, store)
}

// Ground observations: constructor identity and payloads, not arena slots.
fn same_ground(lhs: &EvalVal, rhs: &EvalVal) -> bool {
    match (lhs, rhs) {
        (
            EvalVal::Ctor {
                id: a, args: xs, ..
            },
            EvalVal::Ctor {
                id: b, args: ys, ..
            },
        ) => {
            a == b
                && xs.len() == ys.len()
                && xs.iter().zip(ys.iter()).all(|(x, y)| same_ground(x, y))
        }
        (EvalVal::Bool(a), EvalVal::Bool(b)) => a == b,
        (EvalVal::Unknown, EvalVal::Unknown) => true,
        (EvalVal::IndFormerVal { id: a }, EvalVal::IndFormerVal { id: b }) => a == b,
        _ => false,
    }
}

/// The octet with `code`, least significant bit first, built from the
/// integer's bits rather than from the package's counter.
fn octet(code: u32) -> String {
    let mut out = "(MkOctet".to_owned();
    for bit in 0..8 {
        out.push_str(if code & (1 << bit) == 0 {
            " False"
        } else {
            " True"
        });
    }
    out.push(')');
    out
}

fn wire(codes: impl DoubleEndedIterator<Item = u32>) -> String {
    codes.rev().fold("(Nil Octet)".to_owned(), |tail, code| {
        format!("(Cons Octet {} {tail})", octet(code))
    })
}

fn ken_string(codes: impl Iterator<Item = u32>) -> String {
    let body: String = codes.map(|c| format!("\\u{{{c:X}}}")).collect();
    format!("\"{body}\"")
}

/// Durable invariant (seed `visible-text-output`, `visible-text-range`,
/// `visible-text-not-token-grammar`). MEASURED: the seed's accepted client
/// kernel-checks, so both `visible` and `visible_text` reduce in the kernel.
/// CLAIMED: empty text, order, the inclusive 32 and 126 edges, out-of-range
/// middles and the range-not-grammar cases behave as §76.1.1 states. THE GAP: finite inputs, not all strings;
/// the sweep below covers every single visible code by evaluation.
#[test]
fn seed_client_checks_by_kernel_reduction() {
    on_stated_stack(|| {
        let mut env = env_with_imports();
        env.elaborate_file(SEED_CLIENT)
            .unwrap_or_else(|err| panic!("seed client must check: {err:?}"));
    });
}

/// Durable invariant (seed `visible-text-proof-required`). MEASURED: the
/// spaced text checks with `Proved`, and the same text with its middle
/// character changed to tab, DEL, unit separator (31) or é (233) is refused.
/// CLAIMED: `Proved` cannot discharge the precondition for text outside
/// 32..126. THE GAP: no diagnostic code or wording is pinned.
#[test]
fn proof_argument_refuses_text_outside_the_visible_range() {
    on_stated_stack(|| {
        let mut env = env_with_imports();
        env.elaborate_file("const accepted_wire : Wire = visible_text \"a b\" Proved")
            .unwrap_or_else(|err| panic!("the visible control must check: {err:?}"));
        for (name, middle) in [
            ("tab", 9u32),
            ("del", 127),
            ("unit_sep", 31),
            ("e_acute", 233),
        ] {
            let source = format!(
                "const refused_{name} : Wire = visible_text {} Proved",
                ken_string([u32::from(b'a'), middle, u32::from(b'b')].into_iter())
            );
            assert!(
                env.elaborate_file(&source).is_err(),
                "{name}: code {middle} must not satisfy IsTrue (visible text)"
            );
        }
    });
}

/// Durable invariant. MEASURED: the evaluated `visible_text` of the 95
/// visible characters in ascending order, and of the same characters in
/// descending order, equals octets built from the integers 32..=126; and
/// `visible` of each single character with code 0..=255 is True exactly for
/// 32..=126. CLAIMED: every visible character maps to the octet of its own
/// code, in input order, and the predicate's bounds are inclusive and exact.
/// THE GAP: evaluation, not the kernel; the kernel is exercised by the seed row.
#[test]
fn every_visible_character_evaluates_to_its_own_code() {
    on_stated_stack(|| {
        let mut env = env_with_imports();
        let visible_codes = 32u32..=126;
        let mut source = format!(
            "const up_observed : Wire = visible_text {} Proved\n\
             const up_expected : Wire = {}\n\
             const down_observed : Wire = visible_text {} Proved\n\
             const down_expected : Wire = {}\n",
            ken_string(visible_codes.clone()),
            wire(visible_codes.clone()),
            ken_string(visible_codes.clone().rev()),
            wire(visible_codes.clone().rev()),
        );
        for code in 0u32..=255 {
            let expected = if visible_codes.contains(&code) {
                "True"
            } else {
                "False"
            };
            source.push_str(&format!(
                "const single_{code}_observed : Bool = visible {}\n\
                 const single_{code}_expected : Bool = {expected}\n",
                ken_string(std::iter::once(code))
            ));
        }
        env.elaborate_file(&source)
            .unwrap_or_else(|err| panic!("sweep client must check: {err:?}"));
        let mut store = store_for(&env);
        let mut names = vec!["up".to_owned(), "down".to_owned()];
        names.extend((0u32..=255).map(|code| format!("single_{code}")));
        for name in names {
            let lhs = value(&env, &mut store, &format!("{name}_observed"));
            let rhs = value(&env, &mut store, &format!("{name}_expected"));
            assert!(
                same_ground(&lhs, &rhs),
                "{name}: got {lhs:?}, expected {rhs:?}"
            );
        }
    });
}
