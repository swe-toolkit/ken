//! Spec 71 §4: typed JSON object bodies. Kernel-check open clients of the five
//! completion laws and concrete importing clients of `decode_body_complete`
//! and `encode_body_round_trip`, and evaluate the §4.4 and §4.5 rows and shape
//! matrices against answers built here from independent octets.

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
    "Data.Collections.Derived",
    "Data.Numeric.Nat.Arithmetic",
    "Data.Serialization.JsonText",
];
const LAWS: [&str; 5] = [
    "decode_body_sound",
    "decode_body_complete",
    "encode_body_round_trip",
    "natural_fits",
    "natural_digits_value",
];
const IMPORTS: &str = r#"
import Data.Serialization.JsonMembers
  (MemberPresence, MemberRequired, MemberOptional, MemberShape, ShapeAny,
   ShapeNatural, ShapeNumber, ShapeString, ShapeBool, ShapeArray, ShapeObject,
   MemberSpec, MkMemberSpec, Decoded, Present, Absent, BodyRefusal,
   BodyMalformed, BodyTrailing, BodyNotObject, MemberUndeclared,
   MemberDuplicate, MemberMissing, MemberWrongShape, Decoding, decode_body,
   json_blank, all_declared, agree, body_law, decode_body_sound,
   decode_body_complete, encode_body, value_fits, fits, distinct_names,
   natural_digits, natural_value, digits_value, encode_body_round_trip,
   natural_fits, natural_digits_value)
import Data.Serialization.JsonText
  (JsonText, TextError, TextIncomplete, TextUnexpected, TextNull, TextBool,
   TextNumber, TextString, TextArray, TextObject, read)
import Protocol.Encoding.Varint (Octet, MkOctet)
import Core.Classes.LawfulClasses (IsTrue)
import Data.Numeric.Nat.Arithmetic (mul)
"#;

/// The stated stack for `three_digit_spelling_reads_back`. Measured by setting
/// this constant on this worktree's debug build: the test aborts at 3328 KiB
/// and passes at 3584 KiB. 8 MiB is about 2.3 times the passing size. The
/// depth is legitimate: `natural_digits` counts up from zero, one non-tail
/// call per unit, and the interpreter evaluates a hundred of them. Every other
/// test here runs on the default test-thread stack.
const THREE_DIGIT_STACK_BYTES: usize = 8 << 20;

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

theorem client_encode_body_round_trip
      (specs : List MemberSpec)
      (values : List Decoded)
      (distinct : IsTrue (distinct_names specs))
      (fitting : IsTrue (fits specs values))
    : Equal Decoding
        (decode_body specs (encode_body specs values))
        (Ok BodyRefusal (List Decoded) values) =
  encode_body_round_trip specs values distinct fitting

theorem client_natural_fits (n : Nat)
    : IsTrue (value_fits ShapeNatural (natural_value n)) =
  natural_fits n

theorem client_natural_digits_value (n : Nat)
    : Equal Nat (digits_value (natural_digits n)) n =
  natural_digits_value n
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

fn nat(n: usize) -> String {
    (0..n).fold("Zero".to_owned(), |tail, _| format!("(Suc {tail})"))
}

fn decoded(items: &[String]) -> String {
    list("Decoded", items)
}

/// Evaluate `decode_body specs body` and the expected `Decoding`, and compare.
fn row(env: &mut ElabEnv, label: &str, specs: &str, body: &[u8], expected: &str) {
    let observed = format!("decode_body {specs} {}", wire(body));
    observe(env, label, "Decoding", &observed, expected);
}

/// Evaluate both expressions at type `ty` and compare their ground values.
fn observe(env: &mut ElabEnv, label: &str, ty: &str, observed: &str, expected: &str) {
    let elaborate = |env: &mut ElabEnv, role: &str, src: &str| {
        env.elaborate_expr(label, &format!("({src} : {ty})"))
            .unwrap_or_else(|error| panic!("{label} ({role}): {error:?}"))
            .0
    };
    let lhs = elaborate(env, "observed", observed);
    let rhs = elaborate(env, "expected", expected);
    let mut store = EvalStore::for_prelude(&env.prelude_env);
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

/// SOURCE: spec 71 §4.3 (the law vocabulary and the two completion laws),
/// §4.4 (a client applies `decode_body_complete`) and §4.5 (the three
/// encoding completion laws).
/// PROMISE CLASS: durable invariant.
/// MEASURED: the providers' exact trusted identity set is equal before and
/// after the package load and after its clients, the package owns no trusted
/// identity, and all five laws are owned Transparent bodies. Open clients restate
/// each law's spec type, with `Member` spelled out, and discharge it with the
/// law. A concrete client proves that `{"a":1}` decodes to
/// `[Present 1, Absent]` under the §4.4 declarations by applying
/// `decode_body_complete` to closed evidence built only from public names,
/// and a second client applies `encode_body_round_trip` to the §4.5
/// three-declaration row with both premises discharged by computation.
/// CLAIMED: the five laws are checked without trust growth and usable at
/// their stated types, and the public vocabulary is enough to discharge the
/// completion laws' premises for a real body.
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
    // `z` required natural, `m` optional any, `a` required any, with `m`
    // absent: both premises are closed and compute to truth.
    let round_trip = format!(
        r#"
theorem client_round_trip_witness
    : Equal Decoding
        (decode_body {specs} (encode_body {specs} {values}))
        (Ok BodyRefusal (List Decoded) {values}) =
  encode_body_round_trip {specs} {values} Proved Proved
"#,
        specs = order_specs(),
        values = order_values(),
    );
    env.elaborate_file(&round_trip)
        .expect("a concrete importing client of encode_body_round_trip");
    assert_eq!(before, trusted(&env), "clients changed the trust set");
}

/// In order: `z` required natural, `m` optional any, `a` required any.
fn order_specs() -> String {
    specs(&[
        spec(b"z", "MemberRequired", "ShapeNatural"),
        spec(b"m", "MemberOptional", "ShapeAny"),
        spec(b"a", "MemberRequired", "ShapeAny"),
    ])
}

/// `[Present (natural_value 12), Absent, Present TextNull]`.
fn order_values() -> String {
    decoded(&[
        present(&format!("(natural_value {})", nat(12))),
        "Absent".to_owned(),
        present("TextNull"),
    ])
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

fn string(octets: &[u8]) -> String {
    format!("(TextString {})", wire(octets))
}

fn array(items: &[String]) -> String {
    format!("(TextArray {})", list("JsonText", items))
}

fn encoded(env: &mut ElabEnv, label: &str, specs: &str, values: &str, expected: &[u8]) {
    let observed = format!("encode_body {specs} {values}");
    observe(env, label, "List Octet", &observed, &wire(expected));
}

fn truth(value: bool) -> &'static str {
    if value {
        "True"
    } else {
        "False"
    }
}

/// SOURCE: spec 71 §4.5 (behavioral witnesses and exact-output rows).
/// PROMISE CLASS: normative compatibility vector for the exact octets, which
/// are the contract; durable invariant for the predicate and round-trip rows.
/// MEASURED: `encode_body` gives the table's whole-body octets for the
/// optional-absent, declaration-order, unpaired, mismatched, ill-formed
/// number, escaped string, nested and duplicate-name rows; `fits` and
/// `distinct_names` give the table's answers on the same inputs; decoding
/// the two fitting rows returns their values; `natural_digits` spells 0, 9,
/// and 12 as literal ASCII, and `digits_value` reads `[]` as zero and
/// `[0x31, 0x3A]` as 20 by low bits.
/// CLAIMED: the encoder writes present members in declaration order, omits
/// absent ones rather than writing `null`, copies values unchanged, refuses
/// nothing, and the natural spelling is canonical and value-preserving.
/// THE GAP: finite rows; the round-trip and natural laws carry the general
/// claim, and the encoder's totality outside their premises is observed only
/// on these rows.
#[test]
fn encoder_rows_match_independent_octets() {
    let mut env = package();
    let twelve = format!("(natural_value {})", nat(12));
    let empty = specs(&[]);
    let witness = witness_specs();
    let required_a = |shape: &str| specs(&[spec(b"a", "MemberRequired", shape)]);
    let any_a = required_a("ShapeAny");
    let natural_a = required_a("ShapeNatural");
    let duplicates = specs(&[
        spec(b"a", "MemberOptional", "ShapeAny"),
        spec(b"a", "MemberOptional", "ShapeAny"),
    ]);
    let absent = "Absent".to_owned();
    let null = present("TextNull");

    let witness_values = decoded(&[present(&twelve), absent.clone()]);
    let order = order_specs();
    let order_values = order_values();
    let encodings: Vec<(&str, &str, String, &[u8])> = vec![
        (
            "optional_absent_omitted",
            &witness,
            witness_values.clone(),
            br#"{"a":12}"#,
        ),
        (
            "declaration_order",
            &order,
            order_values.clone(),
            br#"{"z":12,"a":null}"#,
        ),
        ("required_absent", &any_a, decoded(&[absent.clone()]), b"{}"),
        ("no_values", &any_a, decoded(&[]), b"{}"),
        ("unpaired_value", &empty, decoded(&[null.clone()]), b"{}"),
        ("empty_pair", &empty, decoded(&[]), b"{}"),
        (
            "shape_mismatch",
            &natural_a,
            decoded(&[null.clone()]),
            br#"{"a":null}"#,
        ),
        (
            "duplicates_kept",
            &duplicates,
            decoded(&[null.clone(), present(&twelve)]),
            br#"{"a":null,"a":12}"#,
        ),
        (
            "ill_formed_number",
            &any_a,
            decoded(&[present(&number(b"01"))]),
            br#"{"a":01}"#,
        ),
        (
            "escaped_string",
            &any_a,
            decoded(&[present(&string(&[0x22, 0x2F, 0x0A]))]),
            br#"{"a":"\"/\n"}"#,
        ),
        (
            "false",
            &any_a,
            decoded(&[present("(TextBool False)")]),
            br#"{"a":false}"#,
        ),
        (
            "array",
            &any_a,
            decoded(&[present(&array(&[
                "(TextBool True)".to_owned(),
                number(b"1E+2"),
            ]))]),
            br#"{"a":[true,1E+2]}"#,
        ),
        (
            "nested_object",
            &any_a,
            decoded(&[present(&object(&[
                (b"z", "(TextBool False)".to_owned()),
                (b"b", "TextNull".to_owned()),
            ]))]),
            br#"{"a":{"z":false,"b":null}}"#,
        ),
    ];
    for (label, specs, values, expected) in &encodings {
        encoded(&mut env, label, specs, values, expected);
    }

    let fitting: Vec<(&str, String, String, bool)> = vec![
        (
            "fits_witness",
            witness.clone(),
            witness_values.clone(),
            true,
        ),
        ("fits_order", order.clone(), order_values.clone(), true),
        (
            "fits_required_absent",
            any_a.clone(),
            decoded(&[absent.clone()]),
            false,
        ),
        ("fits_no_values", any_a.clone(), decoded(&[]), false),
        (
            "fits_unpaired",
            empty.clone(),
            decoded(&[null.clone()]),
            false,
        ),
        ("fits_empty", empty.clone(), decoded(&[]), true),
        (
            "fits_mismatch",
            natural_a.clone(),
            decoded(&[null.clone()]),
            false,
        ),
        (
            "fits_ill_formed",
            any_a.clone(),
            decoded(&[present(&number(b"01"))]),
            false,
        ),
        (
            "fits_duplicates",
            duplicates.clone(),
            decoded(&[absent.clone(), absent.clone()]),
            true,
        ),
    ];
    for (label, specs, values, expected) in &fitting {
        let observed = format!("fits {specs} {values}");
        observe(&mut env, label, "Bool", &observed, truth(*expected));
    }

    let prefix = specs(&[
        spec(b"a", "MemberOptional", "ShapeAny"),
        spec(b"ab", "MemberOptional", "ShapeAny"),
    ]);
    let distinct: [(&str, &str, bool); 4] = [
        ("distinct_empty", &empty, true),
        ("distinct_prefix", &prefix, true),
        ("distinct_order", &order, true),
        ("distinct_duplicates", &duplicates, false),
    ];
    for (label, specs, expected) in distinct {
        let observed = format!("distinct_names {specs}");
        observe(&mut env, label, "Bool", &observed, truth(expected));
    }

    for (label, specs, values) in [
        ("round_trip_witness", &witness, &witness_values),
        ("round_trip_order", &order, &order_values),
    ] {
        let observed = format!("decode_body {specs} (encode_body {specs} {values})");
        let expected = format!("Ok BodyRefusal (List Decoded) {values}");
        observe(&mut env, label, "Decoding", &observed, &expected);
    }
    // The order row decodes to a present `null` at `a`, not at `m`.
    observe(
        &mut env,
        "order_decodes_slots",
        "Decoding",
        &format!("decode_body {order} {}", wire(br#"{"z":12,"a":null}"#)),
        &ok(&[present(&number(b"12")), absent.clone(), null.clone()]),
    );

    for (n, spelling) in [(0, "0"), (9, "9"), (10, "10"), (12, "12")] {
        let label = format!("natural_digits_{n}");
        let observed = format!("natural_digits {}", nat(n));
        observe(
            &mut env,
            &label,
            "List Octet",
            &observed,
            &wire(spelling.as_bytes()),
        );
    }
    let values: [(&str, String, usize); 2] = [
        ("digits_value_empty", wire(b""), 0),
        ("digits_value_low_bits", wire(&[0x31, 0x3A]), 20),
    ];
    for (label, digits, expected) in values {
        let observed = format!("digits_value ({digits})");
        observe(&mut env, label, "Nat", &observed, &nat(expected));
    }
}

/// SOURCE: spec 71 §4.5 (the `value_fits` and direct `fits` tables).
/// PROMISE CLASS: durable invariant; the expected shape sets are the spec
/// table's, written here, not computed by `value_fits`.
/// MEASURED: for each of the eight table values and each of the seven
/// shapes, `value_fits` is `True` exactly for the listed shapes; `fits` on one
/// declaration `a` of that shape with `[Present v]` agrees for both
/// presences; and `[Absent]` fits each shape only when optional.
/// CLAIMED: `value_fits` requires both well-formed text and the outer shape,
/// and `fits` applies it per declaration while requiring presence only of
/// required members.
/// THE GAP: one value per row; deeper ill-formed values are represented only
/// by the array containing `01`.
#[test]
fn fits_follows_the_shape_table() {
    let mut env = package();
    const SHAPES: [&str; 7] = [
        "ShapeAny",
        "ShapeNumber",
        "ShapeNatural",
        "ShapeString",
        "ShapeBool",
        "ShapeArray",
        "ShapeObject",
    ];
    let table: [(&str, String, &[&str]); 8] = [
        ("null", "TextNull".to_owned(), &["ShapeAny"]),
        (
            "natural",
            number(b"12"),
            &["ShapeAny", "ShapeNumber", "ShapeNatural"],
        ),
        ("number", number(b"-1.5e0"), &["ShapeAny", "ShapeNumber"]),
        ("string", string(b"s"), &["ShapeAny", "ShapeString"]),
        (
            "bool",
            "(TextBool True)".to_owned(),
            &["ShapeAny", "ShapeBool"],
        ),
        (
            "array",
            array(&["TextNull".to_owned()]),
            &["ShapeAny", "ShapeArray"],
        ),
        (
            "object",
            object(&[(b"n", "(TextBool False)".to_owned())]),
            &["ShapeAny", "ShapeObject"],
        ),
        ("ill_formed_array", array(&[number(b"01")]), &[]),
    ];
    for (name, value, accepted) in &table {
        for shape in SHAPES {
            let expected = truth(accepted.contains(&shape));
            let label = format!("value_fits_{name}_{shape}");
            let observed = format!("value_fits {shape} {value}");
            observe(&mut env, &label, "Bool", &observed, expected);
            for presence in ["MemberRequired", "MemberOptional"] {
                let label = format!("fits_{name}_{shape}_{presence}");
                let one = specs(&[spec(b"a", presence, shape)]);
                let observed = format!("fits {one} {}", decoded(&[present(value)]));
                observe(&mut env, &label, "Bool", &observed, expected);
            }
        }
    }
    for shape in SHAPES {
        for (presence, expected) in [("MemberRequired", false), ("MemberOptional", true)] {
            let label = format!("fits_absent_{shape}_{presence}");
            let one = specs(&[spec(b"a", presence, shape)]);
            let observed = format!("fits {one} {}", decoded(&["Absent".to_owned()]));
            observe(&mut env, &label, "Bool", &observed, truth(expected));
        }
    }
}

/// SOURCE: spec 71 §4.5 (the `natural_digits` row at 100 and the
/// `digits_value (natural_digits 100)` row).
/// PROMISE CLASS: normative compatibility vector for the octets `100`;
/// durable invariant for the value read back.
/// MEASURED: `natural_digits (mul 10 10)` evaluates to the octets `100`, and
/// `digits_value` of it to the natural `mul 10 10`, on a thread whose stack is
/// stated in `THREE_DIGIT_STACK_BYTES`.
/// CLAIMED: a carry through two digits grows the spelling to three, with no
/// leading zero, and the spelling preserves the value.
/// THE GAP: one three-digit value; `natural_digits_value` carries the general
/// claim. The package checks no witness at 100 because converting a unary
/// hundred deepens every importer's load.
#[test]
fn three_digit_spelling_reads_back() {
    std::thread::Builder::new()
        .stack_size(THREE_DIGIT_STACK_BYTES)
        .spawn(|| {
            let mut env = package();
            let hundred = format!("(mul {} {})", nat(10), nat(10));
            let spelled = format!("natural_digits {hundred}");
            observe(
                &mut env,
                "natural_digits_100",
                "List Octet",
                &spelled,
                &wire(b"100"),
            );
            let read = format!("digits_value ({spelled})");
            observe(&mut env, "digits_value_100", "Nat", &read, &hundred);
        })
        .expect("spawn the stated-stack thread")
        .join()
        .expect("three-digit rows");
}
