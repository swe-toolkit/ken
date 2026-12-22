//! Typed scanner vectors for §97 and `seed-printf-format.md`.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::PathBuf;

use ken_elaborator::{ElabEnv, NumericLitVal};
use ken_interp::eval::{eval_checked, EvalStore, EvalVal, ListCharIds};
use ken_kernel::Decl;

const MODULE: &str = "Data.Text.PrintfFormat";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
}

fn load(source: &str) -> (ElabEnv, EvalStore) {
    let mut env = ElabEnv::new().expect("prelude");
    env.elaborate_module_from_roots(&[root()], MODULE)
        .expect("PrintfFormat roots-loads");
    env.elaborate_file(source).expect("fixtures elaborate");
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
    (env, store)
}

fn eval(name: &str, env: &ElabEnv, store: &mut EvalStore) -> EvalVal {
    let Some(Decl::Transparent { body, ty, .. }) = env.env.lookup(env.globals[name]) else {
        panic!("{name} must be transparent");
    };
    eval_checked(body, ty, &env.env, store)
        .unwrap_or_else(|error| panic!("evaluate {name}: {error:?}"))
}

fn octets(input: &str) -> String {
    let mut out = String::new();
    for b in input.bytes() {
        write!(out, "(Cons UInt8 ({b} : UInt8) ").unwrap();
    }
    out.push_str("(Nil UInt8)");
    out.push_str(&")".repeat(input.len()));
    out
}

fn pieces(items: &[String]) -> String {
    items
        .iter()
        .rev()
        .fold("(Nil PrintfPiece)".into(), |tail, item| {
            format!("(Cons PrintfPiece ({item}) {tail})")
        })
}

fn text(s: &str) -> String {
    format!("PrintfText {}", octets(s))
}

fn invalid(s: &str) -> String {
    format!("PrintfBad {} PrintfInvalidConversion", octets(s))
}

fn floating(s: &str) -> String {
    format!("PrintfBad {} PrintfUnsupportedFloating", octets(s))
}

fn position(p: &str) -> String {
    if p.is_empty() {
        "(None (List UInt8))".into()
    } else {
        format!("(Some (List UInt8) {})", octets(p))
    }
}

// The test notation uses the empty string for absent width/precision, `.`
// for a present precision of zero, and `*N` for star with an explicit index.
fn amount(w: &str) -> String {
    if w.is_empty() {
        "(None PrintfAmount)".into()
    } else if let Some(arg) = w.strip_prefix('*') {
        format!("(Some PrintfAmount (PrintfArgument {}))", position(arg))
    } else {
        let digits = if w == "." { "" } else { w };
        format!("(Some PrintfAmount (PrintfFixed {}))", octets(digits))
    }
}

fn apply(p: &str, f: &str, w: &str, pr: &str, m: &str, k: &str) -> String {
    format!(
        "PrintfApply (MkPrintfDirective {} {} {} {} {} Printf{k})",
        position(p),
        octets(f),
        amount(w),
        amount(pr),
        octets(m)
    )
}

const IMPORT: &str = "import Data.Text.PrintfFormat (PrintfPiece, PrintfAmount, \
    PrintfFixed, PrintfArgument, PrintfText, PrintfPercent, PrintfApply, PrintfBad, \
    PrintfInvalidConversion, PrintfUnsupportedFloating, MkPrintfDirective, \
    PrintfD, PrintfI, PrintfU, PrintfO, PrintfX, PrintfUpperX, PrintfC, PrintfS, PrintfB, PrintfQ, \
    scan_printf_format, printf_pieces_octets, printf_text_valid)\n";

#[test]
fn printf_format_matches_typed_scanner_rows() {
    let mut rows = vec![
        ("", vec![]),
        ("%%", vec!["PrintfPercent".into()]),
        ("%*d", vec![apply("", "", "*", "", "", "D")]),
        ("%.*d", vec![apply("", "", "", "*", "", "D")]),
        ("%5.3d", vec![apply("", "", "5", "3", "", "D")]),
        ("%-4x", vec![apply("", "-", "4", "", "", "X")]),
        ("%.X", vec![apply("", "", "", ".", "", "UpperX")]),
        ("%2$s", vec![apply("2", "", "", "", "", "S")]),
        ("%00001$s", vec![apply("00001", "", "", "", "", "S")]),
        ("%2$*1$d", vec![apply("2", "", "*1", "", "", "D")]),
        ("%.*2$d", vec![apply("", "", "", "*2", "", "D")]),
        ("%'Id", vec![apply("", "'I", "", "", "", "D")]),
        ("%5c", vec![apply("", "", "5", "", "", "C")]),
        ("%hlLjtzs", vec![apply("", "", "", "", "hlLjtz", "S")]),
        ("%1$b", vec![apply("1", "", "", "", "", "B")]),
        ("%#o", vec![apply("", "#", "", "", "", "O")]),
        ("%0i", vec![apply("", "0", "", "", "", "I")]),
        ("%Iu", vec![apply("", "I", "", "", "", "U")]),
        (
            "%s-%s\\n",
            vec![
                apply("", "", "", "", "", "S"),
                text("-"),
                apply("", "", "", "", "", "S"),
                text(r"\n"),
            ],
        ),
        (
            r"%d|%5.3d|%-4x|%*d|%.*d\n",
            vec![
                apply("", "", "", "", "", "D"),
                text("|"),
                apply("", "", "5", "3", "", "D"),
                text("|"),
                apply("", "-", "4", "", "", "X"),
                text("|"),
                apply("", "", "*", "", "", "D"),
                text("|"),
                apply("", "", "", "*", "", "D"),
                text(r"\n"),
            ],
        ),
        ("x", vec![text("x")]),
        ("%qd", vec![apply("", "", "", "", "", "Q"), text("d")]),
        ("%2$qd", vec![apply("2", "", "", "", "", "Q"), text("d")]),
        ("%hqd", vec![invalid("%hq"), text("d")]),
        ("%*qd", vec![invalid("%*q"), text("d")]),
        ("%*5d", vec![invalid("%*5"), text("d")]),
        ("%*123d", vec![invalid("%*1"), text("23d")]),
        ("%*0$d", vec![invalid("%*0"), text("$d")]),
        ("%0$s", vec![invalid("%0$"), text("s")]),
        ("%$s", vec![invalid("%$"), text("s")]),
        ("%1$1$s", vec![invalid("%1$1$"), text("s")]),
        ("%5-d", vec![invalid("%5-"), text("d")]),
        ("%l5d", vec![invalid("%l5"), text("d")]),
        ("%.-5d", vec![invalid("%.-"), text("5d")]),
        (r"%\\d", vec![invalid("%\\"), text(r"\d")]),
        (r"\%s", vec![text(r"\%s")]),
        (r"\\%s", vec![text(r"\\"), apply("", "", "", "", "", "S")]),
        (r"\045s", vec![text(r"\045s")]),
        (r"A\c%y", vec![text(r"A\c"), invalid("%y")]),
        ("a\\", vec![text("a\\")]),
        ("%#f", vec![floating("%#f")]),
        ("%'5f", vec![floating("%'5f")]),
    ];
    for bad in [
        "%", "%5", "%5.", "%1$", "%*", "%l", "%y", "%5%", "%-b", "%3q", "%05s", "%0c", "%#d",
        "%#s", "%'x", "%.1c", "%lb", "%-%", "%l%", "%2$%", "%3b", "%.1b",
    ] {
        rows.push((bad, vec![invalid(bad)]));
    }
    let mut source = format!("{IMPORT}const want_valid : Bool = True\n");
    for (i, (input, want)) in rows.iter().enumerate() {
        writeln!(
            source,
            "const got_{i} : List PrintfPiece = scan_printf_format (list_to_bytes {})",
            octets(input)
        )
        .unwrap();
        writeln!(
            source,
            "const want_{i} : List PrintfPiece = {}",
            pieces(want)
        )
        .unwrap();
        writeln!(
            source,
            "const spelled_{i} : Bytes = list_to_bytes (printf_pieces_octets got_{i})"
        )
        .unwrap();
        writeln!(source, "const valid_{i} : Bool = printf_text_valid got_{i}").unwrap();
    }
    let (env, mut store) = load(&source);
    let want_valid = eval("want_valid", &env, &mut store);
    for (i, (input, _)) in rows.iter().enumerate() {
        assert_eq!(
            eval(&format!("got_{i}"), &env, &mut store),
            eval(&format!("want_{i}"), &env, &mut store),
            "typed pieces for {input:?}"
        );
        assert_eq!(
            eval(&format!("spelled_{i}"), &env, &mut store),
            EvalVal::Bytes(input.as_bytes().to_vec()),
            "reconstruction for {input:?}"
        );
        assert_eq!(
            eval(&format!("valid_{i}"), &env, &mut store),
            want_valid,
            "text validity for {input:?}"
        );
    }
}

#[test]
fn printf_text_checker_distinguishes_bad_cuts() {
    let mut source = IMPORT.to_owned();
    let rows = [
        (vec![text("")], false),
        (vec![text(r"\%s")], true),
        (vec![text("%s")], false),
        (vec![text("a"), text("b")], false),
        (vec![text("a"), invalid("%y")], true),
        (vec![text("a"), invalid("no opener")], false),
        (vec![text("\\"), "PrintfPercent".into()], false),
        (vec![text(r"\\"), "PrintfPercent".into()], true),
        (vec![text("\\")], true),
    ];
    for (i, (items, expected)) in rows.iter().enumerate() {
        writeln!(
            source,
            "const got_{i} : Bool = printf_text_valid {}",
            pieces(items)
        )
        .unwrap();
        writeln!(
            source,
            "const want_{i} : Bool = {}",
            if *expected { "True" } else { "False" }
        )
        .unwrap();
    }
    let (env, mut store) = load(&source);
    for i in 0..rows.len() {
        assert_eq!(
            eval(&format!("got_{i}"), &env, &mut store),
            eval(&format!("want_{i}"), &env, &mut store),
            "text cut {i}"
        );
    }
}

#[test]
fn printf_format_adds_no_trusted_identity() {
    let mut env = ElabEnv::new().expect("prelude");
    let roots = [root()];
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Logic.Transport",
        "Data.Collections.Derived",
        "Data.Collections.List",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Numeric.Nat.Order",
        "Data.Numeric.Binary",
    ] {
        env.elaborate_module_from_roots(&roots, provider)
            .unwrap_or_else(|error| panic!("load {provider}: {error:?}"));
    }
    let before: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    env.elaborate_module_from_roots(&roots, MODULE)
        .expect("PrintfFormat roots-loads");
    let after: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    assert_eq!(after, before);
}

const NUMBER_IMPORTS: &str = "import Data.Numeric.Binary (BinNat, BinPos, BinZero, BinOf, PosOne, PosBit)\n\
    import Data.Text.PrintfFormat (PrintfRead, PrintfInteger, MkPrintfRead, PrintfNonNegative, \
    PrintfNegative, PrintfIntegerOK, PrintfExpectedNumeric, PrintfPartialNumeric, PrintfNumericRange, \
    PrintfCharacterTail, read_printf_signed, read_printf_unsigned, printf_signed_fits, \
    printf_unsigned_fits, PrintfAlignment, PrintfAlignRight, PrintfAlignLeft, PrintfZeroFill, \
    MkPrintfFieldSpec, PrintfFieldValue, PrintfUnsignedStyle, PrintfMinusOnly, PrintfSpaceSign, \
    PrintfPlusSign, PrintfSignedField, \
    PrintfUnsignedField, PrintfByteField, PrintfTextField, PrintfDecimal, PrintfOctal, \
    PrintfLowerHex, PrintfUpperHex, render_printf_field, pad_printf_octets)\n";

// Group fixture bits into nibbles. This keeps literal elaboration shallow
// even for the exact 64-bit endpoints, without using the tested reader.
fn number_source() -> String {
    let mut source = NUMBER_IMPORTS.to_owned();
    for nibble in 0..16 {
        let mut term = "p".to_owned();
        for k in (0..4).rev() {
            let bit = if nibble & (1 << k) == 0 {
                "False"
            } else {
                "True"
            };
            term = format!("(PosBit {bit} {term})");
        }
        writeln!(
            source,
            "fn fixture_bits_{nibble} (p : BinPos) : BinPos = {term}"
        )
        .unwrap();
    }
    source
}

fn positive(n: u128) -> String {
    assert!(n > 0);
    let mut p = String::from("PosOne");
    let top = n.ilog2();
    for k in (top - top % 4..top).rev() {
        let bit = if n & (1 << k) == 0 { "False" } else { "True" };
        p = format!("(PosBit {bit} {p})");
    }
    for chunk in (0..top / 4).rev() {
        p = format!("(fixture_bits_{} {p})", (n >> (chunk * 4)) & 15);
    }
    p
}

fn unsigned(n: u128) -> String {
    if n == 0 {
        "BinZero".into()
    } else {
        format!("(BinOf {})", positive(n))
    }
}

fn signed(n: i128) -> String {
    if n < 0 {
        format!("(PrintfNegative {})", positive(n.unsigned_abs()))
    } else {
        format!("(PrintfNonNegative {})", unsigned(n as u128))
    }
}

fn nat(n: usize) -> String {
    format!("{}Zero{}", "(Suc ".repeat(n), ")".repeat(n))
}

fn bytes(input: &str) -> String {
    if input.is_ascii() {
        format!("b{input:?}")
    } else {
        let raw = input
            .bytes()
            .map(|b| format!("\\x{b:02X}"))
            .collect::<String>();
        format!("b\"{raw}\"")
    }
}

fn notice_tail(s: &str) -> String {
    format!("(PrintfCharacterTail {})", octets(s))
}

#[test]
fn printf_integer_operands_match_values_and_notices() {
    const TOP: i128 = i64::MAX as i128;
    const BOTTOM: i128 = i64::MIN as i128;
    const UTOP: u128 = u64::MAX as u128;
    const OK: &str = "PrintfIntegerOK";
    const PARTIAL: &str = "PrintfPartialNumeric";
    const EMPTY: &str = "PrintfExpectedNumeric";
    const RANGE: &str = "PrintfNumericRange";
    let tail = notice_tail("B");
    let high_bit_tail = "(PrintfCharacterTail (Cons UInt8 (169 : UInt8) (Nil UInt8)))";
    let signed_rows = [
        ("'A", 65, OK),
        ("\"A", 65, OK),
        ("'AB", 65, tail.as_str()),
        ("'é", 195, high_bit_tail),
        ("'", 0, EMPTY),
        (" 'A", 0, EMPTY),
        ("010", 8, OK),
        ("0x1f", 31, OK),
        ("0XFF", 255, OK),
        ("\t -0b101", -5, OK),
        ("+0B11", 3, OK),
        ("09", 0, PARTIAL),
        ("0x", 0, PARTIAL),
        ("0b2", 0, PARTIAL),
        ("1x", 1, PARTIAL),
        ("1 ", 1, PARTIAL),
        ("", 0, EMPTY),
        ("-", 0, EMPTY),
        ("-0", 0, OK),
        ("9223372036854775807", TOP, OK),
        ("9223372036854775808", TOP, RANGE),
        ("-9223372036854775808", BOTTOM, OK),
        ("-9223372036854775809", BOTTOM, RANGE),
        ("99999999999999999999", TOP, RANGE),
        ("99999999999999999999x", TOP, RANGE),
    ];
    let unsigned_rows = [
        ("0", 0, OK),
        ("-0", 0, OK),
        ("-1", UTOP, OK),
        ("-18446744073709551615", 1, OK),
        ("-18446744073709551616", UTOP, RANGE),
        ("18446744073709551615", UTOP, OK),
        ("18446744073709551616", UTOP, RANGE),
        ("18446744073709551616x", UTOP, RANGE),
        ("-2x", UTOP - 1, PARTIAL),
    ];
    let mut source = number_source();
    for (i, (input, value, n)) in signed_rows.iter().enumerate() {
        writeln!(
            source,
            "const s_got_{i} : PrintfRead PrintfInteger = read_printf_signed {}",
            bytes(input)
        )
        .unwrap();
        writeln!(
            source,
            "const s_want_{i} : PrintfRead PrintfInteger = MkPrintfRead PrintfInteger {} {n}",
            signed(*value)
        )
        .unwrap();
    }
    for (i, (input, value, n)) in unsigned_rows.iter().enumerate() {
        writeln!(
            source,
            "const u_got_{i} : PrintfRead BinNat = read_printf_unsigned {}",
            bytes(input)
        )
        .unwrap();
        writeln!(
            source,
            "const u_want_{i} : PrintfRead BinNat = MkPrintfRead BinNat {} {n}",
            unsigned(*value)
        )
        .unwrap();
    }
    // Use the binary literals made independently of the catalog reader and
    // its limit constants, so moving a limit and its saturation together
    // cannot keep these boundary controls green.
    let limits = [
        ("printf_signed_fits", signed(TOP), "True"),
        ("printf_signed_fits", signed(TOP + 1), "False"),
        ("printf_signed_fits", signed(BOTTOM), "True"),
        ("printf_signed_fits", signed(BOTTOM - 1), "False"),
        ("printf_unsigned_fits", unsigned(UTOP), "True"),
        ("printf_unsigned_fits", unsigned(UTOP + 1), "False"),
    ];
    for (i, (f, value, yes)) in limits.iter().enumerate() {
        writeln!(
            source,
            "const fit_got_{i} : Bool = {f} {value}\nconst fit_want_{i} : Bool = {yes}"
        )
        .unwrap();
    }
    let (env, mut store) = load(&source);
    for (i, (input, _, _)) in signed_rows.iter().enumerate() {
        assert_eq!(
            eval(&format!("s_got_{i}"), &env, &mut store),
            eval(&format!("s_want_{i}"), &env, &mut store),
            "signed operand {input:?}"
        );
    }
    for (i, (input, _, _)) in unsigned_rows.iter().enumerate() {
        assert_eq!(
            eval(&format!("u_got_{i}"), &env, &mut store),
            eval(&format!("u_want_{i}"), &env, &mut store),
            "unsigned operand {input:?}"
        );
    }
    for i in 0..limits.len() {
        assert_eq!(
            eval(&format!("fit_got_{i}"), &env, &mut store),
            eval(&format!("fit_want_{i}"), &env, &mut store),
            "numeric limit {i}"
        );
    }
}

fn field(
    width: usize,
    precision: Option<usize>,
    left: bool,
    zero: bool,
    alt: bool,
    sign: &str,
    value: &str,
) -> String {
    let flag = |b| if b { "True" } else { "False" };
    let p = precision.map_or_else(|| "(None Nat)".into(), |x| format!("(Some Nat {})", nat(x)));
    format!(
        "render_printf_field (MkPrintfFieldSpec {} {p} {} {} {} Printf{sign}) ({value})",
        nat(width),
        flag(left),
        flag(zero),
        flag(alt)
    )
}

fn signed_field(n: i128) -> String {
    format!("PrintfSignedField {}", signed(n))
}
fn unsigned_field(style: &str, n: u128) -> String {
    format!("PrintfUnsignedField Printf{style} {}", unsigned(n))
}
fn text_field(s: &str) -> String {
    format!("PrintfTextField {}", octets(s))
}

#[test]
fn printf_fields_match_width_precision_and_prefix_rows() {
    let rows = [
        (
            field(0, None, false, false, false, "MinusOnly", &signed_field(31)),
            "31",
        ),
        (
            field(
                5,
                Some(3),
                false,
                false,
                false,
                "MinusOnly",
                &signed_field(7),
            ),
            "  007",
        ),
        (
            field(
                4,
                None,
                true,
                false,
                false,
                "MinusOnly",
                &unsigned_field("LowerHex", 255),
            ),
            "ff  ",
        ),
        (
            field(6, None, false, false, false, "MinusOnly", &signed_field(42)),
            "    42",
        ),
        (
            field(
                0,
                Some(3),
                false,
                false,
                false,
                "MinusOnly",
                &signed_field(5),
            ),
            "005",
        ),
        (
            field(
                2,
                Some(3),
                false,
                false,
                false,
                "MinusOnly",
                &signed_field(7),
            ),
            "007",
        ),
        (
            field(
                5,
                Some(3),
                false,
                true,
                false,
                "MinusOnly",
                &signed_field(7),
            ),
            "  007",
        ),
        (
            field(5, None, false, true, false, "PlusSign", &signed_field(7)),
            "+0007",
        ),
        (
            field(5, None, false, true, false, "PlusSign", &signed_field(-7)),
            "-0007",
        ),
        (
            field(4, None, false, true, false, "SpaceSign", &signed_field(2)),
            " 002",
        ),
        (
            field(4, None, true, true, false, "PlusSign", &signed_field(2)),
            "+2  ",
        ),
        (
            field(
                6,
                None,
                false,
                true,
                true,
                "MinusOnly",
                &unsigned_field("UpperHex", 47),
            ),
            "0X002F",
        ),
        (
            field(
                4,
                None,
                false,
                false,
                true,
                "MinusOnly",
                &unsigned_field("LowerHex", 0),
            ),
            "   0",
        ),
        (
            field(
                0,
                Some(0),
                false,
                false,
                true,
                "MinusOnly",
                &unsigned_field("Octal", 0),
            ),
            "0",
        ),
        (
            field(
                0,
                Some(0),
                false,
                false,
                false,
                "MinusOnly",
                &unsigned_field("Octal", 0),
            ),
            "",
        ),
        (
            field(
                0,
                Some(3),
                false,
                false,
                true,
                "MinusOnly",
                &unsigned_field("Octal", 8),
            ),
            "010",
        ),
        (
            field(
                0,
                Some(3),
                false,
                false,
                false,
                "MinusOnly",
                &unsigned_field("Octal", 8),
            ),
            "010",
        ),
        (
            field(
                0,
                None,
                false,
                false,
                true,
                "MinusOnly",
                &unsigned_field("Octal", 8),
            ),
            "010",
        ),
        (
            field(
                0,
                None,
                false,
                false,
                false,
                "MinusOnly",
                &unsigned_field("Decimal", u64::MAX as u128),
            ),
            "18446744073709551615",
        ),
        (
            field(
                0,
                None,
                false,
                false,
                false,
                "MinusOnly",
                &signed_field(i64::MIN as i128),
            ),
            "-9223372036854775808",
        ),
        (
            field(
                5,
                Some(2),
                false,
                true,
                false,
                "PlusSign",
                &text_field("abc"),
            ),
            "   ab",
        ),
        (
            field(
                2,
                None,
                true,
                false,
                false,
                "MinusOnly",
                "PrintfByteField (0 : UInt8)",
            ),
            "\0 ",
        ),
        (
            format!(
                "pad_printf_octets {} PrintfZeroFill {} {}",
                nat(6),
                octets("-"),
                octets("1")
            ),
            "-00001",
        ),
    ];
    let mut source = number_source();
    source.push_str("import Data.Collections.Derived (list_append)\n\
        fn fixture_signed (input : Bytes) : PrintfFieldValue =\n\
          match read_printf_signed input { MkPrintfRead value _ ↦ PrintfSignedField value }\n\
        fn fixture_unsigned (style : PrintfUnsignedStyle) (input : Bytes) : PrintfFieldValue =\n\
          match read_printf_unsigned input { MkPrintfRead value _ ↦ PrintfUnsignedField style value }\n");
    // Use already-resolved arguments here; argument-stream policy is not
    // implemented by the package. Exercise the readers and renderer together.
    let fields = [
        field(
            0,
            None,
            false,
            false,
            false,
            "MinusOnly",
            "fixture_signed b\"0x1f\"",
        ),
        field(
            5,
            Some(3),
            false,
            false,
            false,
            "MinusOnly",
            "fixture_signed b\"7\"",
        ),
        field(
            4,
            None,
            true,
            false,
            false,
            "MinusOnly",
            "fixture_unsigned PrintfLowerHex b\"255\"",
        ),
        field(
            6,
            None,
            false,
            false,
            false,
            "MinusOnly",
            "fixture_signed b\"42\"",
        ),
        field(
            0,
            Some(3),
            false,
            false,
            false,
            "MinusOnly",
            "fixture_signed b\"5\"",
        ),
    ];
    for (i, expr) in fields.iter().enumerate() {
        writeln!(source, "const frame_part_{i} : List UInt8 = {expr}").unwrap();
    }
    let mut joined = octets("\n");
    for i in (0..fields.len()).rev() {
        joined = format!("(list_append UInt8 frame_part_{i} {joined})");
        if i != 0 {
            joined = format!("(list_append UInt8 {} {joined})", octets("|"));
        }
    }
    writeln!(
        source,
        "const frame_output : Bytes = list_to_bytes {joined}"
    )
    .unwrap();
    for (i, (expr, _)) in rows.iter().enumerate() {
        writeln!(source, "const field_{i} : Bytes = list_to_bytes ({expr})").unwrap();
    }
    let (env, mut store) = load(&source);
    for (i, (_, expected)) in rows.iter().enumerate() {
        assert_eq!(
            eval(&format!("field_{i}"), &env, &mut store),
            EvalVal::Bytes(expected.as_bytes().to_vec()),
            "field row {i}: {:?}",
            rows[i].0
        );
    }
    assert_eq!(
        eval("frame_output", &env, &mut store),
        EvalVal::Bytes(b"31|  007|ff  |    42|005\n".to_vec())
    );
}
