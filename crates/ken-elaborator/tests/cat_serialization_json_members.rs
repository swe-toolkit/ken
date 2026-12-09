//! Spec 71 §4: typed JSON object bodies. Kernel-check open clients of the two
//! completion laws and a concrete importing client of `decode_body_complete`,
//! and evaluate the §4.4 rows and shape matrix against answers built here from
//! independent octets.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::ElabEnv;
use ken_interp::eval::{eval, EvalStore, EvalVal};
use ken_kernel::{Decl, GlobalEnv, GlobalId};

const PACKAGE: &str = "Data.Serialization.JsonMembers";
const PROVIDERS: &[&str] = &[
    "Core.Classes.LawfulClasses",
    "Core.Logic.Compare",
    "Core.Logic.Transport",
    "Protocol.Encoding.Varint",
    "Data.Serialization.JsonText",
];
const LAWS: [&str; 2] = ["decode_body_sound", "decode_body_complete"];
const IMPORTS: &str = r#"
import Data.Serialization.JsonMembers
  (MemberPresence, MemberRequired, MemberOptional, MemberShape, ShapeAny,
   ShapeNatural, ShapeNumber, ShapeString, ShapeBool, ShapeArray, ShapeObject,
   MemberSpec, MkMemberSpec, Decoded, Present, Absent, BodyRefusal,
   BodyMalformed, BodyTrailing, BodyNotObject, MemberUndeclared,
   MemberDuplicate, MemberMissing, MemberWrongShape, Decoding, decode_body,
   json_blank, all_declared, agree, body_law, decode_body_sound,
   decode_body_complete)
import Data.Serialization.JsonText
  (JsonText, TextError, TextIncomplete, TextUnexpected, TextNull, TextBool,
   TextNumber, TextString, TextArray, TextObject, read)
import Protocol.Encoding.Varint (Octet, MkOctet)
import Core.Classes.LawfulClasses (IsTrue)
"#;

// Durable invariant: these clients depend on the law types, not proof bodies.
const OPEN_CLIENTS: &str = r#"
theorem client_decode_body_sound
      (specs : List MemberSpec) (input : List Octet)
    : body_law specs input (decode_body specs input) =
  decode_body_sound specs input

theorem client_decode_body_complete
      (specs : List MemberSpec)
      (input : List Octet)
      (ms : List (Pair (List Octet) JsonText))
      (rest : List Octet)
      (ds : List Decoded)
      (parsed : Equal
        (Result TextError (Pair JsonText (List Octet)))
        (read input)
        (Ok
          TextError
          (Pair JsonText (List Octet))
          (mk_pair JsonText (List Octet) (TextObject ms) rest)))
      (blank : IsTrue (json_blank rest))
      (a : all_declared specs ms)
      (g : agree ms specs ds)
    : Equal Decoding (decode_body specs input) (Ok BodyRefusal (List Decoded) ds) =
  decode_body_complete specs input ms rest ds parsed blank a g
"#;

fn roots() -> Vec<PathBuf> {
    vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")]
}

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

/// Load the providers, then the package, and check that the package adds no
/// trust and owns both laws as checked bodies. Returns the provider trust set.
fn load(env: &mut ElabEnv) -> BTreeSet<GlobalId> {
    let roots = roots();
    for provider in PROVIDERS {
        env.elaborate_module_from_roots(&roots, provider)
            .unwrap_or_else(|err| panic!("{provider} must load: {err:?}"));
    }
    let before = trusted(env);
    assert!(!before.is_empty(), "provider trust must be populated");
    let owned = env
        .elaborate_module_from_roots(&roots, PACKAGE)
        .unwrap_or_else(|err| panic!("{PACKAGE} must load: {err:?}"));
    let after = trusted(env);
    assert_eq!(before, after, "new trusted facts at package load");
    assert!(
        owned.iter().all(|id| !after.contains(id)),
        "JsonMembers owns no trusted identity"
    );
    for law in LAWS {
        let id = env.globals[&format!("{PACKAGE}.{law}")];
        assert!(owned.contains(&id), "{law} must belong to {PACKAGE}");
        assert!(
            matches!(env.env.lookup(id), Some(Decl::Transparent { .. })),
            "{law} must have a checked Transparent body"
        );
    }
    env.elaborate_file(IMPORTS).expect("client imports");
    before
}

fn package() -> ElabEnv {
    let mut env = ElabEnv::new().expect("base environment");
    load(&mut env);
    env
}

fn octet(byte: u8) -> String {
    let mut out = "(MkOctet".to_owned();
    for bit in 0..8 {
        out.push_str(if byte & (1 << bit) == 0 {
            " False"
        } else {
            " True"
        });
    }
    out.push(')');
    out
}

fn list(ty: &str, items: &[String]) -> String {
    items
        .iter()
        .rev()
        .fold(format!("(Nil {ty})"), |tail, head| {
            format!("(Cons {ty} {head} {tail})")
        })
}

fn wire(bytes: &[u8]) -> String {
    list(
        "Octet",
        &bytes.iter().map(|&b| octet(b)).collect::<Vec<_>>(),
    )
}

fn number(spelling: &[u8]) -> String {
    format!("(TextNumber {})", wire(spelling))
}

fn object(members: &[(&[u8], String)]) -> String {
    let pairs: Vec<String> = members
        .iter()
        .map(|(name, value)| format!("(mk_pair (List Octet) JsonText {} {value})", wire(name)))
        .collect();
    format!(
        "(TextObject {})",
        list("(Pair (List Octet) JsonText)", &pairs)
    )
}

fn spec(name: &[u8], presence: &str, shape: &str) -> String {
    format!("(MkMemberSpec {} {presence} {shape})", wire(name))
}

fn specs(items: &[String]) -> String {
    list("MemberSpec", items)
}

/// `a` required with `ShapeNatural`, then `b` optional with `ShapeAny`.
fn witness_specs() -> String {
    specs(&[
        spec(b"a", "MemberRequired", "ShapeNatural"),
        spec(b"b", "MemberOptional", "ShapeAny"),
    ])
}

fn ok(decoded: &[String]) -> String {
    format!("Ok BodyRefusal (List Decoded) {}", list("Decoded", decoded))
}

fn err(refusal: &str) -> String {
    format!("Err BodyRefusal (List Decoded) {refusal}")
}

fn present(value: &str) -> String {
    format!("(Present {value})")
}

fn named(refusal: &str, name: &[u8]) -> String {
    format!("({refusal} {})", wire(name))
}

// Ground observations: compare constructor identity and payloads, skipping
// the constructor's type parameters. A new unexpected value kind fails closed.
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

/// Evaluate `decode_body specs body` and the expected `Decoding`, and compare.
fn row(env: &mut ElabEnv, label: &str, specs: &str, body: &[u8], expected: &str) {
    let elaborate = |env: &mut ElabEnv, role: &str, src: &str| {
        env.elaborate_expr(label, &format!("({src} : Decoding)"))
            .unwrap_or_else(|error| panic!("{label} ({role}): {error:?}"))
            .0
    };
    let lhs = elaborate(
        env,
        "observed",
        &format!("decode_body {specs} {}", wire(body)),
    );
    let rhs = elaborate(env, "expected", expected);
    let mut store = EvalStore::new();
    store
        .num_values
        .insert(env.class_env.record_nil_val_id, EvalVal::Bool(false));
    let lhs = eval(&[], &lhs, &env.env, &mut store);
    let rhs = eval(&[], &rhs, &env.env, &mut store);
    assert!(
        same_ground(&env.env, &lhs, &rhs),
        "{label}: got {lhs:?}, expected {rhs:?}"
    );
}

/// SOURCE: spec 71 §4.3 (the law vocabulary and the two completion laws) and
/// §4.4 (a client applies `decode_body_complete`).
/// PROMISE CLASS: durable invariant.
/// MEASURED: the providers' exact trusted identity set is equal before and
/// after the package load and after its clients, the package owns no trusted
/// identity, and both laws are owned Transparent bodies. Open clients restate
/// each law's spec type, with `Member` spelled out, and discharge it with the
/// law. A concrete client proves that `{"a":1}` decodes to
/// `[Present 1, Absent]` under the §4.4 declarations by applying
/// `decode_body_complete` to closed evidence built only from public names.
/// CLAIMED: both laws are checked without trust growth and usable at their
/// stated types, and the public vocabulary is enough to discharge the
/// completion law's premises for a real body.
/// THE GAP: provider and prelude trust is inherited; the law bodies, not
/// this test, carry the general proof.
#[test]
fn law_clients_check_at_inherited_trust() {
    let mut env = ElabEnv::new().expect("base environment");
    let before = load(&mut env);
    env.elaborate_file(OPEN_CLIENTS)
        .expect("open clients at the spec 71 §4.3 types");
    let one = number(b"1");
    let members = object(&[(b"a", one.clone())]);
    let ms = members
        .strip_prefix("(TextObject ")
        .and_then(|s| s.strip_suffix(')'))
        .expect("object payload");
    // The evidence follows the premises' closed normal forms: `read` gives a
    // pair, whose JsonText half is `Refl` and whose empty remainder is
    // `Proved`; `a` declares `a`; `g` gives `a` exactly once with value `1`,
    // which is natural, and `b` absent and optional. The member-value
    // equality is ascribed because `agree` reaches it through a predicate.
    let concrete = format!(
        r#"
theorem client_complete_witness
    : Equal Decoding
        (decode_body {specs} {input})
        ({expected}) =
  decode_body_complete
    {specs}
    {input}
    {ms}
    (Nil Octet)
    {decoded}
    (Refl, Proved)
    Proved
    (Proved, Proved)
    ((((Refl : Equal JsonText {one} {one}), Proved), Proved), ((Proved, Proved), Proved))
"#,
        specs = witness_specs(),
        input = wire(br#"{"a":1}"#),
        expected = ok(&[present(&one), "Absent".to_owned()]),
        decoded = list("Decoded", &[present(&one), "Absent".to_owned()]),
    );
    env.elaborate_file(&concrete)
        .expect("a concrete importing client of decode_body_complete");
    assert_eq!(before, trusted(&env), "clients changed the trust set");
}

/// SOURCE: spec 71 §4.2 (refusal order) and the §4.4 witness table.
/// PROMISE CLASS: durable invariant. The bodies are the table's literals; the
/// expected answers are built here from independent bytes.
/// MEASURED: under `a` required natural and `b` optional any, each of the
/// nine AC-0 rows and the separating rows decodes to the table's answer,
/// including `{k:1}` as `TextUnexpected 0x6B` rather than `TextIncomplete`,
/// declaration order over document order with a present `null`, vertical tab
/// as trailing, `1 x` as trailing rather than not-an-object, `a` as a
/// duplicate of `a`, the first undeclared member in document order, a missing
/// `a` before a duplicated `b`, and `-0`, `1.0` and `1e0` as wrong shapes.
/// CLAIMED: the decoder applies the §4.2 order and compares decoded names.
/// THE GAP: finite rows; the laws carry the general claim, and they do not
/// pin the order among member-level refusals, which these rows observe.
#[test]
fn witness_rows_follow_the_refusal_order() {
    let mut env = package();
    let specs = witness_specs();
    let one = number(b"1");
    let a = |r: &str| named(r, b"a");
    let rows: Vec<(&str, &[u8], String)> = vec![
        (
            "accepts",
            br#"{"a":1}"#,
            ok(&[present(&one), "Absent".to_owned()]),
        ),
        (
            "accepts_optional",
            br#"{"b":1,"a":1}"#,
            ok(&[present(&one), present(&one)]),
        ),
        ("missing", br#"{"b":1}"#, err(&a("MemberMissing"))),
        ("duplicate", br#"{"a":1,"a":1}"#, err(&a("MemberDuplicate"))),
        (
            "undeclared",
            br#"{"a":1,"x":1}"#,
            err(&named("MemberUndeclared", b"x")),
        ),
        ("wrong_shape", br#"{"a":-1}"#, err(&a("MemberWrongShape"))),
        ("trailing", br#"{"a":1}x"#, err("BodyTrailing")),
        ("not_object", b"1", err("BodyNotObject")),
        (
            "malformed_incomplete",
            br#"{"a":"#,
            err("(BodyMalformed TextIncomplete)"),
        ),
        (
            "malformed_unexpected",
            b"{k:1}",
            err(&format!("(BodyMalformed (TextUnexpected {}))", octet(0x6B))),
        ),
        (
            "declaration_order_and_null",
            b"{\"b\":null,\"a\":0} \t\n\r",
            ok(&[present(&number(b"0")), present("TextNull")]),
        ),
        ("vertical_tab_trails", b"{\"a\":1}\x0b", err("BodyTrailing")),
        ("trailing_before_shape", b"1 x", err("BodyTrailing")),
        (
            "decoded_names_compare",
            br#"{"a":1,"a":-1}"#,
            err(&a("MemberDuplicate")),
        ),
        (
            "first_undeclared",
            br#"{"y":0,"x":1,"y":2}"#,
            err(&named("MemberUndeclared", b"y")),
        ),
        (
            "declaration_order_refusal",
            br#"{"b":1,"b":2}"#,
            err(&a("MemberMissing")),
        ),
        ("negative_zero", br#"{"a":-0}"#, err(&a("MemberWrongShape"))),
        ("fraction", br#"{"a":1.0}"#, err(&a("MemberWrongShape"))),
        ("exponent", br#"{"a":1e0}"#, err(&a("MemberWrongShape"))),
    ];
    for (label, body, expected) in rows {
        row(&mut env, label, &specs, body, &expected);
    }
}

/// SOURCE: spec 71 §4.1 (the seven shapes) and the §4.4 shape matrix.
/// PROMISE CLASS: durable invariant. The bodies are the matrix's literals; the
/// carried values are built here from independent bytes.
/// MEASURED: for each of the six bodies under a single required `v`,
/// `ShapeAny` and the row's specialized shape return `Present` of the exact
/// value (the spelling `-1.5e0`, the string `s`, `true`, `[null]` and
/// `{"n":false}` kept whole), and every other matrix shape returns
/// `MemberWrongShape v`: 36 cases, 11 accepts and 25 refusals. `ShapeNatural`
/// refuses all six bodies, accepts `0` and `12`, and refuses `-1`, `-0`,
/// `1.0`, `1e0` and `1E0`.
/// CLAIMED: each shape tests only the value's outer constructor, and
/// `ShapeNatural` exactly the unsigned integer spellings.
/// THE GAP: one value per constructor; nested values are carried, not
/// checked against a schema, and the rows observe only that they are kept.
#[test]
fn shapes_select_outer_constructors() {
    let mut env = package();
    let v: &[u8] = b"v";
    let refused = err(&named("MemberWrongShape", v));
    let single = |shape: &str| specs(&[spec(v, "MemberRequired", shape)]);
    let carried: [(&str, &[u8], String, Option<&str>); 6] = [
        ("null", br#"{"v":null}"#, "TextNull".to_owned(), None),
        (
            "number",
            br#"{"v":-1.5e0}"#,
            number(b"-1.5e0"),
            Some("ShapeNumber"),
        ),
        (
            "string",
            br#"{"v":"s"}"#,
            format!("(TextString {})", wire(b"s")),
            Some("ShapeString"),
        ),
        (
            "bool",
            br#"{"v":true}"#,
            "(TextBool True)".to_owned(),
            Some("ShapeBool"),
        ),
        (
            "array",
            br#"{"v":[null]}"#,
            format!("(TextArray {})", list("JsonText", &["TextNull".to_owned()])),
            Some("ShapeArray"),
        ),
        (
            "object",
            br#"{"v":{"n":false}}"#,
            object(&[(b"n", "(TextBool False)".to_owned())]),
            Some("ShapeObject"),
        ),
    ];
    let matrix = [
        "ShapeAny",
        "ShapeNumber",
        "ShapeString",
        "ShapeBool",
        "ShapeArray",
        "ShapeObject",
    ];
    let (mut accepts, mut refusals) = (0, 0);
    for (kind, body, value, special) in &carried {
        for shape in matrix {
            let label = format!("{kind}_{shape}");
            if shape == "ShapeAny" || Some(shape) == *special {
                row(
                    &mut env,
                    &label,
                    &single(shape),
                    body,
                    &ok(&[present(value)]),
                );
                accepts += 1;
            } else {
                row(&mut env, &label, &single(shape), body, &refused);
                refusals += 1;
            }
        }
        let label = format!("{kind}_ShapeNatural");
        row(&mut env, &label, &single("ShapeNatural"), body, &refused);
    }
    // Spec 71 §4.4 states the matrix's population; a skipped row fails here.
    assert_eq!((accepts, refusals), (11, 25), "matrix population");
    let natural = single("ShapeNatural");
    for spelling in [&b"0"[..], b"12"] {
        let body = [&br#"{"v":"#[..], spelling, b"}"].concat();
        let label = format!("natural_accepts_{}", String::from_utf8_lossy(spelling));
        row(
            &mut env,
            &label,
            &natural,
            &body,
            &ok(&[present(&number(spelling))]),
        );
    }
    for spelling in [&b"-1"[..], b"-0", b"1.0", b"1e0", b"1E0"] {
        let body = [&br#"{"v":"#[..], spelling, b"}"].concat();
        let label = format!("natural_refuses_{}", String::from_utf8_lossy(spelling));
        row(&mut env, &label, &natural, &body, &refused);
    }
}

/// SOURCE: spec 71 §4.4, the kv_service client boundary; SPEC-DATA-JSON-BODY-DECODE
/// AC-2 (the four refused PUT bodies and their named refusals).
/// PROMISE CLASS: durable invariant. The declarations are kv_service's, built
/// here; the expected refusals are built from independent bytes.
/// MEASURED: under `replace` required natural and `value` required any,
/// `{"replace":0}` is MemberMissing `value`, `{"replace":0,"value":2,"extra":3}`
/// is MemberUndeclared `extra`, `{"replace":-1,"value":2}` is MemberWrongShape
/// `replace`, `{"replace":0,"value":2}x` is BodyTrailing, and
/// `{"value":2,"replace":0}` decodes in declaration order.
/// CLAIMED: each body kv_service refuses with 400 is refused by the decoder
/// for the named reason.
/// THE GAP: kv_service's own declaration list is not read here; the
/// cat_kv_service_memory CLI rows observe the service's statuses.
#[test]
fn kv_put_declarations_name_each_refusal() {
    let mut env = package();
    let kv = specs(&[
        spec(b"replace", "MemberRequired", "ShapeNatural"),
        spec(b"value", "MemberRequired", "ShapeAny"),
    ]);
    let rows: [(&str, &[u8], String); 5] = [
        (
            "kv_missing_value",
            br#"{"replace":0}"#,
            err(&named("MemberMissing", b"value")),
        ),
        (
            "kv_undeclared_extra",
            br#"{"replace":0,"value":2,"extra":3}"#,
            err(&named("MemberUndeclared", b"extra")),
        ),
        (
            "kv_negative_replace",
            br#"{"replace":-1,"value":2}"#,
            err(&named("MemberWrongShape", b"replace")),
        ),
        (
            "kv_trailing",
            br#"{"replace":0,"value":2}x"#,
            err("BodyTrailing"),
        ),
        (
            "kv_accepts_either_order",
            br#"{"value":2,"replace":0}"#,
            ok(&[present(&number(b"0")), present(&number(b"2"))]),
        ),
    ];
    for (label, body, expected) in rows {
        row(&mut env, label, &kv, body, &expected);
    }
}
