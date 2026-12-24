//! By-value checks for §87, `conformance/stdlib/text/seed-shell-escape-quoting.md`.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::PathBuf;

use ken_elaborator::{ElabEnv, NumericLitVal};
use ken_interp::eval::{eval_checked, EvalStore, EvalVal, ListCharIds};
use ken_kernel::Decl;

const MODULE: &str = "Data.Text.ShellEscape";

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

// This fixture adapter observes the guards independently of the renderer.
// Only the initial two bytes are tags; the rest are the actual list output.
const FIXTURE: &str = r#"
import Data.Text.ShellEscape (shell_escape_needs_quote, shell_escape_double, shell_escape_list, shell_escape_bytes)

fn tag (b : Bool) : UInt8 = match b { False ↦ (0 : UInt8); True ↦ (1 : UInt8) }

fn observe (input : Bytes) : Bytes =
  let xs = bytes_to_list input in
  list_to_bytes
    (Cons UInt8 (tag (shell_escape_needs_quote xs))
      (Cons UInt8 (tag (shell_escape_double xs)) (shell_escape_list xs)))
"#;

#[derive(Debug)]
struct Row {
    label: &'static str,
    input: Vec<u8>,
    needs: bool,
    double: bool,
    output: Vec<u8>,
}

impl Row {
    fn new(label: &'static str, input: &[u8], needs: bool, double: bool, output: &[u8]) -> Self {
        Self {
            label,
            input: input.to_vec(),
            needs,
            double,
            output: output.to_vec(),
        }
    }
}

fn literal(bytes: &[u8]) -> String {
    let mut literal = String::from("b\"");
    for byte in bytes {
        write!(literal, "\\x{byte:02x}").expect("write byte literal");
    }
    literal.push('"');
    literal
}

fn eval_bytes(name: &str, env: &ElabEnv, store: &mut EvalStore) -> Vec<u8> {
    let id = env.globals[name];
    let Some(Decl::Transparent { body, ty, .. }) = env.env.lookup(id) else {
        panic!("{name} must be transparent");
    };
    let EvalVal::Bytes(got) = eval_checked(body, ty, &env.env, store)
        .unwrap_or_else(|error| panic!("evaluate {name}: {error:?}"))
    else {
        panic!("{name} must evaluate to Bytes");
    };
    got
}

fn check_rows(rows: &[Row], adapter: Option<&Row>) {
    assert!(!rows.is_empty());
    let mut env = ElabEnv::new().expect("prelude");
    env.elaborate_module_from_roots(&[root()], MODULE)
        .expect("ShellEscape roots-loads");
    let mut source = FIXTURE.to_owned();
    for (i, row) in rows.iter().enumerate() {
        writeln!(
            source,
            "const shell_row_{i} : Bytes = observe {}",
            literal(&row.input)
        )
        .expect("write row");
    }
    if let Some(row) = adapter {
        writeln!(
            source,
            "const adapter_row : Bytes = shell_escape_bytes {}",
            literal(&row.input)
        )
        .expect("write adapter row");
    }
    env.elaborate_file(&source).expect("fixture elaborates");
    let mut store = make_store(&env);
    let mut errors = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let got = eval_bytes(&format!("shell_row_{i}"), &env, &mut store);
        let [needs, double, output @ ..] = got.as_slice() else {
            panic!(
                "{} {:02x?}: two guard tags are required",
                row.label, row.input
            );
        };
        if (*needs, *double) != (u8::from(row.needs), u8::from(row.double)) {
            errors.push(format!(
                "{} {:02x?} guard tags: got {needs}/{double}, want {}/{}",
                row.label,
                row.input,
                u8::from(row.needs),
                u8::from(row.double)
            ));
        }
        if output != row.output {
            errors.push(format!(
                "{} {:02x?} output: got {output:02x?}, want {:02x?}",
                row.label, row.input, row.output
            ));
        }
        if !output.iter().all(|byte| (b' '..=b'~').contains(byte)) {
            errors.push(format!(
                "{} {:02x?} nonprintable output: {output:02x?}",
                row.label, row.input
            ));
        }
    }
    if let Some(row) = adapter {
        let got = eval_bytes("adapter_row", &env, &mut store);
        if got != row.output {
            errors.push(format!(
                "{} adapter: got {got:02x?}, want {:02x?}",
                row.label, row.output
            ));
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

/// Normative compatibility vectors: the two measured §87.2 printable sweeps
/// and the position-sensitive guards. Expected bytes are from the specified
/// classes, not from the package's guard tables or from a round trip.
/// The measured population fixes these tested positions, not every string.
#[test]
fn positional_sweeps_select_exact_guards_and_spellings() {
    let mut rows = Vec::new();
    for x in b' '..=b'~' {
        let input = [b'a', x, b'b'];
        let output = if x == b'\'' {
            b"\"a'b\"".to_vec()
        } else if b" !\"$&()*:;<=>?[\\^`|".contains(&x) {
            vec![b'\'', b'a', x, b'b', b'\'']
        } else {
            input.to_vec()
        };
        rows.push(Row::new(
            "interior",
            &input,
            output != input,
            x == b'\'',
            &output,
        ));

        let input = [b'a', b'\'', x, b'b'];
        let double = x.is_ascii_alphanumeric() || b" '%+,-./:@]_".contains(&x);
        let output = if double {
            vec![b'"', b'a', b'\'', x, b'b', b'"']
        } else {
            vec![b'\'', b'a', b'\'', b'\\', b'\'', b'\'', x, b'b', b'\'']
        };
        rows.push(Row::new("after apostrophe", &input, true, double, &output));
    }
    rows.extend([
        Row::new("empty", b"", true, false, b"''"),
        Row::new("leading hash", b"#a", true, false, b"'#a'"),
        Row::new("trailing hash", b"a#", false, false, b"a#"),
        Row::new("leading tilde", b"~a", true, false, b"'~a'"),
        Row::new("trailing tilde", b"a~", false, false, b"a~"),
        Row::new("lone open brace", b"{", true, false, b"'{'"),
        Row::new("lone close brace", b"}", true, false, b"'}'"),
        Row::new("trailing open brace", b"a{", false, false, b"a{"),
        Row::new("paired braces", b"{}", false, false, b"{}"),
    ]);
    check_rows(&rows, None);
}

/// Normative compatibility vectors: §87.2 and the leading-hash-tilde seed.
/// The first byte can admit either marker; later markers still exclude
/// double quoting even when the first byte is eligible.
#[test]
fn leading_hash_and_tilde_admit_double_quotes_only_in_first_position() {
    let rows = [
        Row::new(
            "leading hash with apostrophe",
            b"#a'",
            true,
            true,
            b"\"#a'\"",
        ),
        Row::new(
            "leading tilde with apostrophe",
            b"~'b",
            true,
            true,
            b"\"~'b\"",
        ),
        Row::new("leading tilde path", b"~/it's", true, true, b"\"~/it's\""),
        Row::new("interior hash", b"a'#b", true, false, br"'a'\''#b'"),
        Row::new(
            "leading and trailing hash",
            b"#'a#",
            true,
            false,
            br"'#'\''a#'",
        ),
    ];
    check_rows(&rows, None);
}

/// Normative compatibility vectors: AC-2 plus state transitions on either
/// side of a control run (§87.3). NUL rows are Ken-defined (§87.4). Here the
/// exact comparator and printable predicate inspect evaluated output, with
/// no claim that this finite population proves printability in general.
#[test]
fn control_runs_apostrophes_and_nul_have_exact_outputs() {
    let rows = [
        Row::new(
            "parenthesis discriminator",
            b"a'(b",
            true,
            false,
            br"'a'\''(b'",
        ),
        Row::new("bare-brace discriminator", b"{", true, false, b"'{'"),
        Row::new(
            "apostrophe immediately after run",
            b"\x01\x02'b",
            true,
            false,
            br"''$'\001\002'\''b'",
        ),
        Row::new("locale discriminator", b"it's", true, true, b"\"it's\""),
        Row::new("separated apostrophes", b"a'b'c", true, true, b"\"a'b'c\""),
        Row::new("just apostrophes", b"''", true, true, b"\"''\""),
        Row::new("reopen after TAB", b"a\tb", true, false, br"'a'$'\t''b'"),
        Row::new(
            "run after apostrophe",
            b"a'\x80",
            true,
            false,
            br"'a'\'''$'\200'",
        ),
        Row::new("run to EOF", b"a\x01", true, false, br"'a'$'\001'"),
        Row::new(
            "apostrophe between run and text",
            b"\x01'a",
            true,
            false,
            br"''$'\001'\''a'",
        ),
        Row::new(
            "apostrophe after run and EOF",
            b"a\x01'",
            true,
            false,
            br"'a'$'\001'\'''",
        ),
        Row::new(
            "run on both sides of apostrophe",
            b"\x01'\x02",
            true,
            false,
            br"''$'\001'\'''$'\002'",
        ),
        Row::new(
            "consecutive apostrophes after run",
            b"\x01''",
            true,
            false,
            br"''$'\001'\'''\'''",
        ),
        Row::new(
            "backslash after run",
            b"\x01\\",
            true,
            false,
            br"''$'\001''\'",
        ),
        Row::new(
            "named escapes",
            b"\x07\x08\t\n\x0b\x0c\r",
            true,
            false,
            br"''$'\a\b\t\n\v\f\r'",
        ),
        Row::new("ESC is octal", b"\x1b", true, false, br"''$'\033'"),
        Row::new("DEL is octal", b"\x7f", true, false, br"''$'\177'"),
        Row::new(
            "first high byte is octal",
            b"\x80",
            true,
            false,
            br"''$'\200'",
        ),
        Row::new("NUL", b"\0", true, false, br"''$'\000'"),
        Row::new("NUL before digit", b"\x001", true, false, br"''$'\000''1'"),
    ];
    let adapter = Row::new(
        "Bytes adapter",
        b"\x01\x02'b",
        true,
        false,
        br"''$'\001\002'\''b'",
    );
    check_rows(&rows, Some(&adapter));
}

/// Normative compatibility vectors for §87.6. Measured: the evaluated Bytes
/// must equal the nine literal GNU 9.7 C-locale outputs. Claimed: colon does
/// not trigger `%q` quoting, but the other guards and render modes still apply.
/// The gap: these values do not establish agreement for every byte sequence.
#[test]
fn printf_operand_quoting_matches_c_locale_vectors() {
    let rows: &[(&str, &[u8], &[u8])] = &[
        ("interior colon stays bare", b"a:b", b"a:b"),
        ("plain word stays bare", b"abc", b"abc"),
        ("lone colon stays bare", b":", b":"),
        ("colon with apostrophe", b"it's:x", b"\"it's:x\""),
        ("colon with space", b"a:b c", b"'a:b c'"),
        ("empty operand", b"", b"''"),
        ("leading hash", b"#a", b"'#a'"),
        ("lone brace", b"{", b"'{'"),
        ("tab run", b"a\tb", br"'a'$'\t''b'"),
    ];
    let mut env = ElabEnv::new().expect("prelude");
    env.elaborate_module_from_roots(&[root()], MODULE)
        .expect("ShellEscape roots-loads");
    let mut source = String::from("import Data.Text.ShellEscape (shell_escape_operand_bytes)\n");
    for (i, (_, input, _)) in rows.iter().enumerate() {
        writeln!(
            source,
            "const operand_row_{i} : Bytes = shell_escape_operand_bytes {}",
            literal(input)
        )
        .expect("write operand row");
    }
    env.elaborate_file(&source)
        .expect("operand fixture elaborates");
    let mut store = make_store(&env);
    for (i, (label, input, want)) in rows.iter().enumerate() {
        let got = eval_bytes(&format!("operand_row_{i}"), &env, &mut store);
        assert_eq!(got.as_slice(), *want, "{label} {input:02x?}");
    }
}

/// Normative compatibility vectors for `shell_escape_always_bytes`. Measured:
/// the evaluated Bytes must equal the name GNU 9.7 `ls` and `mv` wrote, with
/// `LC_ALL=C`, in `cannot access NAME` and `cannot stat NAME`. Claimed: a name
/// that needs no quotes gets them, and the choice between the two forms is the
/// diagnostic renderer's. The gap: these are 15 names, not every sequence.
#[test]
fn always_quoting_matches_c_locale_vectors() {
    let rows: &[(&str, &[u8], &[u8])] = &[
        ("plain word", b"abc", b"'abc'"),
        ("interior hash", b"a#", b"'a#'"),
        ("brace pair", b"{}", b"'{}'"),
        ("colon", b"a:b", b"'a:b'"),
        ("space", b"a b", b"'a b'"),
        ("empty name", b"", b"''"),
        ("leading hash", b"#a", b"'#a'"),
        ("apostrophe", b"it's", b"\"it's\""),
        ("apostrophe and colon", b"it's:x", b"\"it's:x\""),
        ("two apostrophes", b"''", b"\"''\""),
        ("leading hash and apostrophe", b"#a'", b"\"#a'\""),
        ("apostrophe and parenthesis", b"a'(b", br"'a'\''(b'"),
        ("apostrophe and later hash", b"a'#b", br"'a'\''#b'"),
        ("tab", b"a\tb", br"'a'$'\t''b'"),
        ("high byte", b"\xff", br"''$'\377'"),
    ];
    let mut env = ElabEnv::new().expect("prelude");
    env.elaborate_module_from_roots(&[root()], MODULE)
        .expect("ShellEscape roots-loads");
    let mut source = String::from("import Data.Text.ShellEscape (shell_escape_always_bytes)\n");
    for (i, (_, input, _)) in rows.iter().enumerate() {
        writeln!(
            source,
            "const always_row_{i} : Bytes = shell_escape_always_bytes {}",
            literal(input)
        )
        .expect("write always row");
    }
    env.elaborate_file(&source)
        .expect("always fixture elaborates");
    let mut store = make_store(&env);
    let mut errors = Vec::new();
    for (i, (label, input, want)) in rows.iter().enumerate() {
        let got = eval_bytes(&format!("always_row_{i}"), &env, &mut store);
        if got.as_slice() != *want {
            errors.push(format!(
                "{label} {input:02x?}: got {got:02x?}, want {want:02x?}"
            ));
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

/// Normative compatibility vectors for §87.7, from the seed's table. Measured:
/// both guards, the always-quoted value and the selective value of each name.
/// Claimed: the two functions differ on a name that needs no quotes and agree
/// on the others. The gap: the values follow from the chapter, not from GNU,
/// and no operating-system name can hold the NUL.
#[test]
fn always_and_selective_quoting_match_the_seed() {
    let rows: &[(&str, &[u8], bool, bool, &[u8], &[u8])] = &[
        (
            "no quotes needed",
            b"file",
            false,
            false,
            b"'file'",
            b"file",
        ),
        ("double", b"it's", true, true, b"\"it's\"", b"\"it's\""),
        (
            "escaped single",
            b"a'(b",
            true,
            false,
            br"'a'\''(b'",
            br"'a'\''(b'",
        ),
        ("empty", b"", true, false, b"''", b"''"),
        ("NUL", b"\0", true, false, br"''$'\000'", br"''$'\000'"),
    ];
    let mut env = ElabEnv::new().expect("prelude");
    env.elaborate_module_from_roots(&[root()], MODULE)
        .expect("ShellEscape roots-loads");
    let mut source = format!("import Data.Text.ShellEscape (shell_escape_always_bytes)\n{FIXTURE}");
    for (i, (_, input, ..)) in rows.iter().enumerate() {
        let input = literal(input);
        writeln!(source, "const guards_{i} : Bytes = observe {input}").expect("write row");
        writeln!(
            source,
            "const always_{i} : Bytes = shell_escape_always_bytes {input}"
        )
        .expect("write row");
        writeln!(
            source,
            "const selective_{i} : Bytes = shell_escape_bytes {input}"
        )
        .expect("write row");
    }
    env.elaborate_file(&source)
        .expect("seed fixture elaborates");
    let mut store = make_store(&env);
    for (i, (label, _, needs, double, always, selective)) in rows.iter().enumerate() {
        let guards = eval_bytes(&format!("guards_{i}"), &env, &mut store);
        assert_eq!(
            guards[..2],
            [u8::from(*needs), u8::from(*double)],
            "{label}: guards"
        );
        let got = eval_bytes(&format!("always_{i}"), &env, &mut store);
        assert_eq!(got.as_slice(), *always, "{label}: always");
        let got = eval_bytes(&format!("selective_{i}"), &env, &mut store);
        assert_eq!(got.as_slice(), *selective, "{label}: selective");
    }
}

/// Durable invariant: equality of checked trusted declaration identities
/// after loading the ruled provider set and then the package, not a fixed
/// count and not a scan of the catalog text.
#[test]
fn shell_escape_adds_no_trusted_identity() {
    let mut env = ElabEnv::new().expect("prelude");
    let roots = [root()];
    for provider in [
        "Core.Classes.LawfulClasses",
        "Data.Collections.Derived",
        "Data.Text.OperandQuote",
    ] {
        env.elaborate_module_from_roots(&roots, provider)
            .unwrap_or_else(|error| panic!("load {provider}: {error:?}"));
    }
    let before: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    env.elaborate_module_from_roots(&roots, MODULE)
        .expect("ShellEscape roots-loads");
    let after: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    assert_eq!(after, before);
}
