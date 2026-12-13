//! Section 71 §2: checked JsonText laws and byte-plane conformance.

use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;

use ken_elaborator::ElabEnv;
use ken_interp::eval::{eval, EvalStore, EvalVal};
use ken_kernel::{Decl, GlobalEnv, GlobalId, Term};

// The new wire vectors overflow the default 2 MiB test stack in interpreter
// erasure during evaluation, not in the loader or checker. The behavior rows,
// the fraction and exponent rows included, complete at 4 MiB on the debug
// build (re-measured with those rows: 2 MiB overflows at
// `short_escapes_in_key_and_value`); give that bound 2× headroom. Only
// evaluation and comparison use this stack.
const EVAL_STACK_BYTES: usize = 8 * 1024 * 1024;

const PACKAGE: &str = "Data.Serialization.JsonText";
const PROVIDERS: &[&str] = &[
    "Protocol.Encoding.Varint",
    "Data.Collections.Derived",
    "Core.Classes.LawfulClasses",
    "Core.Logic.Transport",
];
const LAWS: &[&str] = &[
    "read_render",
    "read_render_incomplete_prefix",
    "ensure_fraction_marked",
];

fn with_providers() -> ElabEnv {
    let mut env = ElabEnv::new().expect("compiler base");
    let roots = roots();
    for provider in PROVIDERS {
        env.elaborate_module_from_roots(&roots, provider)
            .unwrap_or_else(|error| panic!("{provider} roots-loads: {error:?}"));
    }
    env
}

fn roots() -> Vec<PathBuf> {
    vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")]
}

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn forbidden(env: &GlobalEnv, before: &BTreeSet<GlobalId>) -> BTreeSet<GlobalId> {
    let required: BTreeSet<_> = [
        "string_to_list_char_retraction",
        "ord_int_refl",
        "ord_int_antisym",
        "ord_int_trans",
        "ord_int_total",
    ]
    .iter()
    .map(|label| {
        let mut ids = before.iter().copied().filter(|id| {
            matches!(env.lookup(*id), Some(Decl::Opaque { name, .. })
                if name.rsplit('.').next() == Some(*label))
        });
        let id = ids.next().unwrap_or_else(|| panic!("missing {label}"));
        assert_eq!(ids.next(), None, "ambiguous {label}");
        id
    })
    .collect();
    before
        .iter()
        .copied()
        .filter(|id| {
            required.contains(id)
                || matches!(env.lookup(*id), Some(Decl::Opaque { name, .. })
                    if name.rsplit('.').next().is_some_and(|label| label.starts_with("ord_int_")))
        })
        .collect()
}

/// Start at the actual, unnormalized checked proof, not its proposition or
/// an erased/normalized client. Traverse each reachable declaration once. Also
/// visit declaration types conservatively: e.g. a constructor is not a Const
/// term, but its index types may refer to checked constants.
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

fn check_body(
    env: &GlobalEnv,
    law: GlobalId,
    banned: &BTreeSet<GlobalId>,
) -> Result<usize, BTreeSet<GlobalId>> {
    let closure = checked_body_closure(env, law);
    let hits = closure
        .intersection(banned)
        .copied()
        .collect::<BTreeSet<_>>();
    if hits.is_empty() {
        Ok(closure.len())
    } else {
        Err(hits)
    }
}

// Durable invariant: a body-only dependency on an imported private axiom
// cannot be hidden behind a public theorem. The two root propositions are
// identical, each body checks, and applying the detector is the only contrast.
#[test]
fn body_observer_detects_indirect_forbidden_axiom() {
    let mut env = with_providers();
    let before = trusted(&env);
    let banned = forbidden(&env.env, &before);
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
    assert_eq!(before, trusted(&env), "mutation adds no trusted identities");
    let clean = env.globals["clean"];
    let mutated = env.globals["mutated"];
    assert_eq!(env.env.const_type(clean), env.env.const_type(mutated));
    let clean_count = check_body(&env.env, clean, &banned).expect("clean body");
    let hits = check_body(&env.env, mutated, &banned).expect_err("mutated body must be rejected");
    assert_eq!(hits.len(), 1);
    assert!(
        matches!(env.env.lookup(*hits.first().unwrap()), Some(Decl::Opaque { name, .. })
        if name.rsplit('.').next() == Some("string_to_list_char_retraction"))
    );
    eprintln!(
        "body observer clean closure={clean_count}, mutation hits={hits:?}; unchanged trust={}",
        before.len()
    );
}

const CODEC_IMPORTS: &str = r#"
import Data.Serialization.JsonText
  (JsonText, TextNull, TextBool, TextNumber, TextString, TextArray, TextObject,
   TextError, TextIncomplete, TextUnexpected,
   read, render, text_well_formed, text_is_composite, text_suffix_ok,
   number_has_marker, ensure_fraction,
   read_render, read_render_incomplete_prefix, ensure_fraction_marked)
import Protocol.Encoding.Varint (Octet, MkOctet)
import Data.Collections.Derived (list_append)
const JtReading : Type = Result TextError (Pair JsonText (List Octet))
"#;

const OPEN_CLIENTS: &str = r#"
theorem open_round_trip (v : JsonText) (rest : List Octet)
      (valid : Equal Bool (text_well_formed v) True)
      (suffix : Equal Bool (text_suffix_ok v rest) True)
    : Equal JtReading (read (list_append Octet (render v) rest))
        (Ok TextError (Pair JsonText (List Octet)) (mk_pair JsonText (List Octet) v rest)) =
  read_render v rest valid suffix

theorem open_prefix (v : JsonText) (prefix : List Octet) (next : Octet) (tail : List Octet)
      (valid : Equal Bool (text_well_formed v) True)
      (composite : Equal Bool (text_is_composite v) True)
      (split : Equal (List Octet) (list_append Octet prefix (Cons Octet next tail)) (render v))
    : Equal JtReading (read prefix) (Err TextError (Pair JsonText (List Octet)) TextIncomplete) =
  read_render_incomplete_prefix v prefix next tail valid composite split

theorem open_marked (spelling : List Octet)
    : Equal Bool (number_has_marker (ensure_fraction spelling)) True =
  ensure_fraction_marked spelling
"#;

// Durable invariant. The body traversal sees checked constant references,
// including indirect ones through private declarations. It does not count
// source tokens or treat every axiom in the imports as used by the law.
#[test]
fn completion_laws_check_at_exact_inherited_trust() {
    let mut env = with_providers();
    let before = trusted(&env);
    let banned = forbidden(&env.env, &before);
    let owned = env
        .elaborate_module_from_roots(&roots(), PACKAGE)
        .expect("JsonText loads with checked laws on the default test stack");
    let after = trusted(&env);
    assert_eq!(before, after, "package changes exact trusted GlobalIds");
    eprintln!(
        "trusted GlobalIds {} -> {}; forbidden {banned:?}",
        before.len(),
        after.len()
    );
    eprintln!("exact inherited set (both snapshots): {before:?}");
    for law in LAWS {
        let id = env.globals[&format!("{PACKAGE}.{law}")];
        assert!(owned.contains(&id), "expected an owned {law}");
        let seen = check_body(&env.env, id, &banned)
            .unwrap_or_else(|hits| panic!("{law} reaches forbidden GlobalIds {hits:?}"));
        eprintln!("{law} ({id:?}): {seen} reachable identities; forbidden intersection empty");
    }
    env.elaborate_file(CODEC_IMPORTS)
        .expect("public codec imports");
    env.elaborate_file(OPEN_CLIENTS)
        .expect("all exact open law signatures");
    assert_eq!(before, trusted(&env), "clients add no trust");
}

fn codec() -> ElabEnv {
    let mut env = with_providers();
    env.elaborate_module_from_roots(&roots(), PACKAGE)
        .expect("JsonText roots-loads");
    env.elaborate_file(CODEC_IMPORTS)
        .expect("public codec imports");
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

fn list<'a>(ty: &str, values: impl DoubleEndedIterator<Item = &'a str>) -> String {
    values.rev().fold(format!("(Nil {ty})"), |tail, head| {
        format!("(Cons {ty} {head} {tail})")
    })
}

fn wire(xs: &[u8]) -> String {
    list(
        "Octet",
        xs.iter()
            .copied()
            .map(octet)
            .collect::<Vec<_>>()
            .iter()
            .map(String::as_str),
    )
}

fn number(ds: &[u8]) -> String {
    format!("(TextNumber {})", wire(ds))
}

fn string(xs: &[u8]) -> String {
    format!("(TextString {})", wire(xs))
}

fn array(items: &[&str]) -> String {
    format!("(TextArray {})", list("JsonText", items.iter().copied()))
}

fn object(items: &[(&[u8], &str)]) -> String {
    let pairs: Vec<_> = items
        .iter()
        .map(|(k, v)| format!("(mk_pair (List Octet) JsonText {} {v})", wire(k)))
        .collect();
    format!(
        "(TextObject {})",
        list(
            "(Pair (List Octet) JsonText)",
            pairs.iter().map(String::as_str)
        )
    )
}

// Both expressions elaborate at the same type. Compare runtime payloads,
// not the interpreter's captured environments for constructor type parameters.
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
        (EvalVal::Bool(a), EvalVal::Bool(b)) => a == b,
        (EvalVal::Pair { fst: a, snd: b, .. }, EvalVal::Pair { fst: x, snd: y, .. }) => {
            same_ground(globals, a, x) && same_ground(globals, b, y)
        }
        _ => false,
    }
}

fn eval_row(env: &mut ElabEnv, label: &str, ty: &str, lhs: &str, rhs: &str) {
    let elaborate = |env: &mut ElabEnv, role: &str, src: &str| {
        env.elaborate_expr(label, &format!("({src} : {ty})"))
            .unwrap_or_else(|error| panic!("{label} ({role}): {error:?}"))
            .0
    };
    let lhs = elaborate(env, "observed", lhs);
    let rhs = elaborate(env, "expected", rhs);
    let globals = &env.env;
    let prelude = &env.prelude_env;
    let nil_record = env.class_env.record_nil_val_id;
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name(format!("evaluate {label}"))
            .stack_size(EVAL_STACK_BYTES)
            .spawn_scoped(scope, move || {
                let mut store = EvalStore::for_prelude(prelude);
                store.num_values.insert(nil_record, EvalVal::Bool(false));
                let lhs = eval(&[], &lhs, globals, &mut store);
                let rhs = eval(&[], &rhs, globals, &mut store);
                assert!(
                    same_ground(globals, &lhs, &rhs),
                    "{label}: got {lhs:?}, expected {rhs:?}"
                );
            })
            .expect("start reference evaluation")
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
    });
}

fn read_ok(env: &mut ElabEnv, label: &str, bytes: &[u8], value: &str, suffix: &[u8]) {
    eval_row(
        env,
        label,
        "JtReading",
        &format!("read {}", wire(bytes)),
        &format!(
            "Ok TextError (Pair JsonText (List Octet)) (mk_pair JsonText (List Octet) {value} {})",
            wire(suffix)
        ),
    );
}

fn read_err(env: &mut ElabEnv, label: &str, bytes: &[u8], error: &str) {
    eval_row(
        env,
        label,
        "JtReading",
        &format!("read {}", wire(bytes)),
        &format!("Err TextError (Pair JsonText (List Octet)) {error}"),
    );
}

fn unexpected(env: &mut ElabEnv, label: &str, bytes: &[u8], byte: u8) {
    read_err(
        env,
        label,
        bytes,
        &format!("(TextUnexpected {})", octet(byte)),
    );
}

fn render_exact(env: &mut ElabEnv, label: &str, value: &str, expected: &[u8]) {
    eval_row(
        env,
        label,
        "List Octet",
        &format!("render {value}"),
        &wire(expected),
    );
}

// Seed invariant: structure and unconsumed octets are independently observed;
// the integer-part boundary rows are §2.2 compatibility vectors for this codec.
#[test]
fn seed_structure_numbers_and_prefixes() {
    let mut env = codec();
    let one = number(b"1");
    let integer = object(&[(b"k", &one)]);
    let flags = array(&["TextNull", "(TextBool True)", "(TextBool False)"]);
    let nested = array(&[
        &object(&[(b"a", &one)]),
        &array(&[&object(&[(b"b", "(TextBool False)")])]),
    ]);
    let escaped = string(b"A\"B");
    read_ok(
        &mut env,
        "object_exact_suffix",
        b"{\"k\":1},\0",
        &integer,
        b",\0",
    );
    read_ok(
        &mut env,
        "nested_exact_suffix",
        br#"[{"a":1},[{"b":false}]]TAIL"#,
        &nested,
        b"TAIL",
    );
    read_ok(
        &mut env,
        "escaped_quote_exact_suffix",
        br#""A\"B"!"#,
        &escaped,
        b"!",
    );
    read_ok(
        &mut env,
        "whitespace_retains_suffix",
        b" {\t\"k\"\n:\r1 }\t!",
        &integer,
        b"\t!",
    );
    unexpected(&mut env, "vertical_tab", b"[\x0b1]", 0x0b);
    read_ok(
        &mut env,
        "literals_and_suffix",
        b"[null,true,false]!",
        &flags,
        b"!",
    );
    read_err(&mut env, "partial_literal", b"tru", "TextIncomplete");
    unexpected(&mut env, "wrong_literal_octet", b"truX", b'X');
    read_ok(
        &mut env,
        "root_literal_leaves_x",
        b"truex",
        "(TextBool True)",
        b"x",
    );
    unexpected(&mut env, "inner_literal_requires_close", b"[truex]", b'x');

    for (label, bytes, digits, rest) in [
        ("zero", &b"0"[..], &b"0"[..], &b""[..]),
        ("negative_zero", b"-0!", b"-0", b"!"),
        ("negative_integer", b"-12,", b"-12", b","),
        ("two_digits", b"12,", b"12", b","),
        ("three_digits", b"123,", b"123", b","),
    ] {
        read_ok(&mut env, label, bytes, &number(digits), rest);
    }
    read_err(&mut env, "bare_minus", b"-", "TextIncomplete");
    unexpected(&mut env, "leading_zero", b"01", b'1');
    unexpected(&mut env, "signed_leading_zero", b"-01", b'1');
    unexpected(&mut env, "minus_before_dot", b"-.", b'.');
    unexpected(&mut env, "minus_before_e", b"-e", b'e');

    for (bytes, val) in [
        (&br#"{"k":1}"#[..], integer.as_str()),
        (br#"["A\"B"]"#, &array(&[&escaped])),
    ] {
        read_ok(&mut env, "completed_composite", bytes, val, b"");
        for cut in 0..bytes.len() {
            read_err(
                &mut env,
                &format!("composite {bytes:?} at {cut}"),
                &bytes[..cut],
                "TextIncomplete",
            );
        }
    }
    read_err(
        &mut env,
        "cut_after_escape_introducer",
        b"\"A\\",
        "TextIncomplete",
    );
    unexpected(&mut env, "unquoted_key", b"{k:1}", b'k');
    unexpected(&mut env, "array_trailing_comma", b"[1,]", b']');
    unexpected(&mut env, "object_trailing_comma", br#"{"k":1,}"#, b'}');
    read_ok(&mut env, "empty_array", b"[ ]!", &array(&[]), b"!");
    read_ok(&mut env, "empty_object", b"{\n}\t", &object(&[]), b"\t");

    let ordered = object(&[(b"k", &one), (b"k", &number(b"2"))]);
    read_ok(
        &mut env,
        "ordered_duplicate_keys",
        br#"{"k":1,"k":2}"#,
        &ordered,
        b"",
    );
    read_ok(
        &mut env,
        "unicode_escaped_key",
        br#"{"a\u0022b":true}"#,
        &object(&[(b"a\"b", "(TextBool True)")]),
        b"",
    );
    render_exact(
        &mut env,
        "writer_duplicate_keys_and_negative_zero",
        &object(&[(b"k", &one), (b"k", &number(b"-0"))]),
        br#"{"k":1,"k":-0}"#,
    );
    render_exact(&mut env, "writer_literals", &flags, b"[null,true,false]");
    render_exact(
        &mut env,
        "writer_quote_and_slash",
        &string(b"A\"B/"),
        br#""A\"B/""#,
    );
    render_exact(
        &mut env,
        "writer_copies_outside_law_domain",
        &number(b"00"),
        b"00",
    );
    eval_row(
        &mut env,
        "nested_bad_number",
        "Bool",
        &format!(
            "text_well_formed {}",
            array(&[&object(&[(b"k", &number(b"00"))])])
        ),
        "False",
    );
    for suffix in [b'0', b'.', b'e', b'E'] {
        eval_row(
            &mut env,
            "invalid_number_suffix",
            "Bool",
            &format!("text_suffix_ok {one} {}", wire(&[suffix])),
            "False",
        );
    }
}

// SOURCE: spec 71 §2.2 number grammar and the §2.5 fraction/exponent rows.
// PROMISE CLASS: normative compatibility vectors. The accepted spellings,
// the refusal class at EOF, and the octet carried by each TextUnexpected are
// the §2.5 contract; a grammar change must change the spec first.
// MEASURED: `read` on literal octets against independently written leaves,
// remainders and errors; `render` against the input octets; the two public
// spelling helpers against hand-written outputs.
// CLAIMED: the reader admits exactly the RFC 8259 number grammar, keeps the
// spelling verbatim, and refuses a cut or malformed number at the first octet
// that cannot continue it.
// THE GAP: one row per grammar position, not an exhaustive census of
// spellings; the general round trip is `read_render`, checked above.
#[test]
fn seed_fraction_and_exponent_grammar() {
    let mut env = codec();
    for spelling in [
        &b"1.5"[..],
        b"-0.0",
        b"1E+2",
        b"1e-3",
        b"0e0",
        b"-12.250E-07",
    ] {
        let leaf = number(spelling);
        read_ok(&mut env, "root_number_spelling", spelling, &leaf, b"");
        render_exact(&mut env, "render_number_spelling", &leaf, spelling);
    }
    let nested = array(&[&number(b"1e-3")]);
    read_ok(&mut env, "nested_exponent", b"[1e-3]", &nested, b"");
    render_exact(&mut env, "render_nested_exponent", &nested, b"[1e-3]");
    read_ok(
        &mut env,
        "exponent_then_comma",
        b"1.5e0,",
        &number(b"1.5e0"),
        b",",
    );
    // A sign is part of a number only directly after an exponent marker.
    read_ok(&mut env, "plus_after_number", b"1+", &number(b"1"), b"+");
    read_ok(
        &mut env,
        "minus_after_fraction",
        b"1.5-",
        &number(b"1.5"),
        b"-",
    );
    unexpected(&mut env, "leading_plus", b"+1", b'+');
    unexpected(&mut env, "plus_after_sign", b"-+1", b'+');
    read_ok(
        &mut env,
        "member_with_fraction",
        br#"{"n":2.5}"#,
        &object(&[(b"n", &number(b"2.5"))]),
        b"",
    );

    for bytes in [&b"1."[..], b"1e", b"1E", b"1e+", b"1e-", b"1.5e", b"-0."] {
        read_err(
            &mut env,
            &format!("cut number {bytes:?}"),
            bytes,
            "TextIncomplete",
        );
    }
    for (bytes, byte) in [
        (&b"1.x"[..], b'x'),
        (b"1ex", b'x'),
        (b"1.e5", b'e'),
        (b".5", b'.'),
        (b"-.5", b'.'),
        (b"01.5", b'1'),
        (b"1.5.3", b'.'),
        (b"1e5.", b'.'),
        (b"1e5e", b'e'),
        (b"1e+-2", b'-'),
        (b"[1.]", b']'),
        (b"[1e]", b']'),
        (br#"{"n":1E}"#, b'}'),
    ] {
        unexpected(&mut env, &format!("bad number {bytes:?}"), bytes, byte);
    }

    let fraction = array(&[&number(b"-1.5e-3")]);
    let bytes = b"[-1.5e-3]";
    read_ok(&mut env, "completed_fraction_array", bytes, &fraction, b"");
    for cut in 0..bytes.len() {
        read_err(
            &mut env,
            &format!("fraction array at {cut}"),
            &bytes[..cut],
            "TextIncomplete",
        );
    }

    for (spelling, valid) in [
        (&b"1.5e-3"[..], "True"),
        (b"-0.0", "True"),
        (b"1.", "False"),
        (b".5", "False"),
        (b"1e", "False"),
        (b"+1", "False"),
        (b"01.5", "False"),
    ] {
        eval_row(
            &mut env,
            &format!("well_formed {spelling:?}"),
            "Bool",
            &format!("text_well_formed {}", number(spelling)),
            valid,
        );
    }
    for suffix in [b'+', b'-', b','] {
        eval_row(
            &mut env,
            "number_boundary_suffix",
            "Bool",
            &format!("text_suffix_ok {} {}", number(b"1"), wire(&[suffix])),
            "True",
        );
    }
    for (spelling, marked) in [
        (&b"12"[..], "False"),
        (b"-0", "False"),
        (b"1.5", "True"),
        (b"1e3", "True"),
        (b"1E3", "True"),
    ] {
        eval_row(
            &mut env,
            &format!("marker {spelling:?}"),
            "Bool",
            &format!("number_has_marker {}", wire(spelling)),
            marked,
        );
    }
    for (spelling, out) in [
        (&b"2"[..], &b"2.0"[..]),
        (b"-0", b"-0.0"),
        (b"1.5", b"1.5"),
        (b"1e3", b"1e3"),
        (b"", b".0"),
    ] {
        eval_row(
            &mut env,
            &format!("ensure_fraction {spelling:?}"),
            "List Octet",
            &format!("ensure_fraction {}", wire(spelling)),
            &wire(out),
        );
    }
}

// Normative compatibility vectors: independent exact UTF-8 octets and
// short/Unicode escapes, plus the paired durable raw-control refusals.
#[test]
fn seed_short_unicode_and_control_escapes() {
    let mut env = codec();
    let all_short = br#"{"\"\\\/\b\f\n\r\t/":"\"\\\/\b\f\n\r\t/"}"#;
    let canon = br#"{"\"\\/\b\f\n\r\t/":"\"\\/\b\f\n\r\t/"}"#;
    let decoded = [0x22, 0x5c, 0x2f, 0x08, 0x0c, 0x0a, 0x0d, 0x09, 0x2f];
    let obj = object(&[(&decoded, &string(&decoded))]);
    read_ok(
        &mut env,
        "short_escapes_in_key_and_value",
        all_short,
        &obj,
        b"",
    );
    render_exact(&mut env, "short_escapes_emit_raw_slash", &obj, canon);
    read_ok(
        &mut env,
        "scalar_widths",
        br#""\u0000\u007F\u0080\u0800\uD834\uDD1E""#,
        &string(&[
            0x00, 0x7f, 0xc2, 0x80, 0xe0, 0xa0, 0x80, 0xf0, 0x9d, 0x84, 0x9e,
        ]),
        b"",
    );
    read_ok(
        &mut env,
        "upper_and_lower_hex",
        br#""\u00AF\u00af""#,
        &string(&[0xc2, 0xaf, 0xc2, 0xaf]),
        b"",
    );
    read_ok(
        &mut env,
        "surrogate_endpoint_carry",
        br#""\uD800\uDC00\uDBFF\uDFFF""#,
        &string(&[0xf0, 0x90, 0x80, 0x80, 0xf4, 0x8f, 0xbf, 0xbf]),
        b"",
    );
    for bytes in [&br#""\uD834"#[..], br#""\uD834\uD"#] {
        read_err(&mut env, "surrogate_pair_cut", bytes, "TextIncomplete");
    }
    for (bytes, byte) in [
        (&br#""\uD834x"#[..], b'x'),
        (br#""\uD834""#, b'"'),
        (br#""\uD834\x"#, b'x'),
        (br#""\uD834\u0041"#, b'1'),
        (br#""\uDC00""#, b'0'),
        (br#""\q""#, b'q'),
        (br#""\u0G00""#, b'G'),
    ] {
        unexpected(&mut env, &format!("escape error {bytes:?}"), bytes, byte);
    }
    read_ok(
        &mut env,
        "unvalidated_raw_octet",
        b"\"\xff\"",
        &string(&[0xff]),
        b"",
    );
    render_exact(
        &mut env,
        "leave_raw_octet_unchanged",
        &string(&[0xff]),
        b"\"\xff\"",
    );

    for c in 0u8..0x20 {
        unexpected(
            &mut env,
            &format!("raw C0 #{c:02x}, string"),
            &[b'"', c, b'"'],
            c,
        );
        unexpected(
            &mut env,
            &format!("raw C0 #{c:02x}, key"),
            &[b'{', b'"', c, b'"', b':', b'0', b'}'],
            c,
        );
        let code = match c {
            0x08 => r"\b".to_owned(),
            0x0c => r"\f".to_owned(),
            0x0a => r"\n".to_owned(),
            0x0d => r"\r".to_owned(),
            0x09 => r"\t".to_owned(),
            _ => format!("\\u00{c:02x}"),
        };
        let str_wire = format!("\"{code}\"");
        let key_wire = format!("{{\"{code}\":0}}");
        let val = string(&[c]);
        let obj = object(&[(&[c], &number(b"0"))]);
        read_ok(
            &mut env,
            &format!("escaped C0 #{c:02x}, string"),
            str_wire.as_bytes(),
            &val,
            b"",
        );
        read_ok(
            &mut env,
            &format!("escaped C0 #{c:02x}, key"),
            key_wire.as_bytes(),
            &obj,
            b"",
        );
        render_exact(
            &mut env,
            &format!("render C0 #{c:02x}, string"),
            &val,
            str_wire.as_bytes(),
        );
        render_exact(
            &mut env,
            &format!("render C0 #{c:02x}, key"),
            &obj,
            key_wire.as_bytes(),
        );
    }
}
