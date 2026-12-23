//! Durable invariants from spec/50-stdlib/98-basic-regex.md and the matching
//! conformance seed. GNU observations are fixed byte inputs, never run here.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::PathBuf;

use ken_elaborator::{ElabEnv, NumericLitVal};
use ken_interp::eval::{eval_checked, EvalStore, EvalVal, ListCharIds};
use ken_kernel::Decl;

const MODULE: &str = "Data.Text.BasicRegex";

#[derive(Clone, Copy)]
enum Want {
    Search(bool),
    Error(&'static str),
    Parsed,
}
use Want::{Error, Parsed, Search};

type Row = (&'static str, &'static [u8], &'static [u8], Want);
const ROWS: &[Row] = &[
    (
        "direct_word_edge_star_anchored",
        br"^a\b*$",
        br"a*",
        Search(true),
    ),
    ("plus", br"^a\+$", br"aa", Search(true)),
    ("optional", br"^a\?$", br"a", Search(true)),
    ("double_star", br"^a**$", br"aaa", Search(true)),
    ("bare_plus", br"^a+$", br"a+", Search(true)),
    ("leading_brace", br"^\{$", br"{", Search(true)),
    ("range_interval", br"^a\{2,3\}$", br"aaa", Search(true)),
    ("no_lower", br"^a\{,2\}$", br"aa", Search(true)),
    ("no_upper", br"^a\{2,\}$", br"aaaaa", Search(true)),
    ("leading_star", br"^*a$", br"*a", Search(true)),
    ("group_leading_star", br"^\(*a\)$", br"*a", Search(true)),
    ("inner_caret", br"^a^b$", br"a^b", Search(true)),
    ("inner_dollar", br"^a$b$", br"a$b", Search(true)),
    ("group_caret", br"\(^a\)", br"a", Search(true)),
    ("branch_caret", br"a\|^b", br"b", Search(true)),
    ("first_bracket", br"^[]a]$", br"]", Search(true)),
    ("final_dash", br"^[a-]$", br"-", Search(true)),
    ("literal_backslash", br"^[a\]$", br"\", Search(true)),
    ("digit_class", br"^[[:digit:]]$", br"7", Search(true)),
    ("collating_symbol", br"[[.a.]]", br"a", Search(true)),
    ("equivalence_class", br"[[=a=]]", br"a", Search(true)),
    ("word_nonalpha", br"^\w$", br"_", Search(true)),
    ("not_word", br"^\W$", br".", Search(true)),
    ("space_tab", br"^\s$", b"\x09", Search(true)),
    ("word_start_end", br"\<ab\>", br"x.ab.y", Search(true)),
    ("wildcard_high", br"^.$", b"\xff", Search(true)),
    ("unknown_escape", br"^\q$", br"q", Search(true)),
    ("escape_n", br"^\n$", br"n", Search(true)),
    (
        "valid_gnu_backref",
        br"^\(a\)\1$",
        br"",
        Error("BackReference"),
    ),
    ("twice_start", br"^\(^a\)", br"a", Search(true)),
    ("twice_end", br"\(a$\)$", br"a", Search(true)),
    ("empty_end_start", br"\($\)\(^\)", br"", Search(true)),
    ("twice_word", br"\(a\>\)\(\b b\)", br"a b", Search(true)),
    ("nullable_before_start", br"x*\(^a\)", br"a", Search(true)),
    ("opposite_edge_empty", br"\B", br"", Search(true)),
    ("literal_second_caret", br"^^a", br"^a", Search(true)),
    ("dollar_repeated", br"$*", br"$$", Search(true)),
    ("dollar_repeated_consumes", br"^$*a$", br"$a", Search(true)),
    ("dollar_repeated_empty", br"^$*a$", br"a", Search(true)),
    (
        "dollar_repeated_nonmember",
        br"^$*a$",
        br"xa",
        Search(false),
    ),
    ("plus_of_leading_star", br"^*\+$", br"**", Search(true)),
    ("leading_plus", br"^\+$", br"+", Search(true)),
    ("leading_question", br"^\?$", br"?", Search(true)),
    (
        "absolute_start_leading_star",
        br"\`\*a$",
        br"*a",
        Search(true),
    ),
    ("absolute_anchors", br"\`a\'", br"a", Search(true)),
    ("complement_set_zero", br"^[^a]$", b"\x00", Search(true)),
    ("complement_word_zero", br"^\W$", b"\x00", Search(true)),
    ("complement_space_zero", br"^\S$", b"\x00", Search(true)),
    ("space_vt", br"^\s$", b"\x0b", Search(true)),
    ("space_ff", br"^\s$", b"\x0c", Search(true)),
    ("space_cr", br"^\s$", b"\x0d", Search(true)),
    ("escaped_zero", br"^\0$", br"0", Search(true)),
    ("trailing_empty_branch", br"a\|", br"", Search(true)),
    ("leading_empty_branch", br"\|a", br"", Search(true)),
    ("empty_group", br"\(\)", br"", Search(true)),
    ("collation_range", br"^[[.a.]-c]$", br"b", Search(true)),
    ("dash_range", br"^[--/]$", br".", Search(true)),
    ("percent_dash_range", br"^[%--]$", br"+", Search(true)),
    ("bracket_range", br"^[]-a]$", br"_", Search(true)),
    ("bound_255", br"^a\{255\}$", br"", Parsed),
    ("bound_256", br"^a\{256\}$", br"", Error("TooBig")),
    (
        "nested_oversize",
        br"^\(a\{65\}\)\{64\}$",
        br"",
        Error("TooBig"),
    ),
    ("too_many_pieces", br"^a\{2,3\}$", br"aaaa", Search(false)),
    ("reversed_set_exit", br"^[^]a]$", br"]", Search(false)),
    ("reversed_range", br"^[z-a]$", br"b", Search(false)),
    ("inside_word", br"\bab\b", br"xab", Search(false)),
    ("wildcard_two", br"^.$", br"ab", Search(false)),
    ("wildcard_zero", br"^a.b$", b"a\x00b", Search(false)),
    ("direct_word_edge_star", br"\b*", br"a*", Search(true)),
    (
        "direct_word_edge_brace",
        br"\b\{2\}",
        br"a{2}",
        Search(true),
    ),
    ("direct_word_edge_plus", br"\b\+", br"a+", Search(true)),
    ("direct_word_edge_question", br"\b\?", br"a?", Search(true)),
    ("absolute_end_star", br"\'*", br"a", Search(false)),
    ("inner_absolute_start_star", br"a\`*", br"a", Search(false)),
    ("grouped_word_edge_star", br"\(\b\)*a", br"ba", Search(true)),
    ("direct_word_start_no_star", br"\<*a", br"a", Search(false)),
    (
        "direct_word_edge_empty_no_star",
        br"\b*",
        br"",
        Search(false),
    ),
    ("direct_word_edge_no_star", br"\b*", br"a", Search(false)),
    ("second_caret_required", br"^^a", br"a", Search(false)),
    ("no_inner_anchor", br"x*\(^a\)", br"xa", Search(false)),
    ("wildcard_only_zero", br"^.$", b"\x00", Search(false)),
    ("no_space_zero", br"^\s$", b"\x00", Search(false)),
    ("open_group", br"\(a", br"", Error("UnmatchedGroup")),
    ("close_group", br"a\)", br"", Error("UnmatchedGroupEnd")),
    (
        "interval_no_content",
        br"a\{",
        br"",
        Error("UnmatchedInterval"),
    ),
    (
        "interval_no_end",
        br"a\{1",
        br"",
        Error("UnmatchedInterval"),
    ),
    (
        "interval_junk_then_eof",
        br"a\{1x",
        br"",
        Error("UnmatchedInterval"),
    ),
    (
        "interval_unescaped_end",
        br"a\{1}",
        br"",
        Error("UnmatchedInterval"),
    ),
    (
        "interval_escaped_backslash",
        br"a\{1\\}",
        br"",
        Error("UnmatchedInterval"),
    ),
    (
        "interval_bad_content",
        br"a\{x\}",
        br"",
        Error("BadInterval"),
    ),
    ("interval_empty", br"a\{\}", br"", Error("BadInterval")),
    (
        "interval_descending",
        br"a\{3,2\}",
        br"",
        Error("BadInterval"),
    ),
    ("interval_huge", br"a\{99999\}", br"", Error("TooBig")),
    (
        "interval_bound_before_order",
        br"a\{99999,2\}",
        br"",
        Error("TooBig"),
    ),
    (
        "interval_syntax_before_bound",
        br"a\{99999x\}",
        br"",
        Error("BadInterval"),
    ),
    ("bracket_unclosed", br"[a", br"", Error("UnmatchedBracket")),
    (
        "bracket_unclosed_first_member",
        br"[]",
        br"",
        Error("UnmatchedBracket"),
    ),
    (
        "bracket_unclosed_negated_first_member",
        br"[^]",
        br"",
        Error("UnmatchedBracket"),
    ),
    ("bracket_open_only", br"[", br"", Error("UnfinishedBracket")),
    (
        "bracket_negated_open_only",
        br"[^",
        br"",
        Error("UnfinishedBracket"),
    ),
    (
        "bracket_open_in_group",
        br"\([",
        br"",
        Error("UnfinishedBracket"),
    ),
    ("class_unknown", br"[[:foo:]]", br"", Error("BadClassName")),
    (
        "class_left_end",
        br"[[:digit:]-a]",
        br"",
        Error("BadRangeEnd"),
    ),
    (
        "class_right_end",
        br"[a-[:digit:]]",
        br"",
        Error("BadRangeEnd"),
    ),
    (
        "equivalence_left_end",
        br"[[=a=]-z]",
        br"",
        Error("BadRangeEnd"),
    ),
    (
        "equivalence_right_end",
        br"[a-[=z=]]",
        br"",
        Error("BadRangeEnd"),
    ),
    ("range_chained", br"[a-c-e]", br"", Error("BadRangeEnd")),
    ("collation_long", br"[[.ab.]]", br"", Error("BadCollation")),
    ("slash_final", br"a\", br"", Error("TrailingBackslash")),
    ("plain_inside", br"ab+", br"Yab+X", Search(true)),
    ("plain_absent", br"ab+", br"abx", Search(false)),
    ("plain_empty", br"", br"an input", Search(true)),
    ("absolute_start_bare_star", br"\`*a$", br"*a", Search(true)),
    (
        "range_on_both_collating_endpoints",
        br"^[[.a.]-[.c.]]$",
        br"b",
        Search(true),
    ),
    (
        "read_order_backref_first",
        br"\1[",
        br"",
        Error("BackReference"),
    ),
    (
        "read_order_bad_range_first",
        br"[a-c-e]\1",
        br"",
        Error("BadRangeEnd"),
    ),
    ("plain_high_nul", b"\xff\x00", b"a\xff\x00z", Search(true)),
];

const DIAGNOSTICS: &[(&str, &[u8])] = &[
    ("UnmatchedGroup", br"Unmatched ( or \("),
    ("UnmatchedGroupEnd", br"Unmatched ) or \)"),
    ("UnmatchedInterval", br"Unmatched \{"),
    ("BadInterval", br"Invalid content of \{\}"),
    ("TooBig", b"Regular expression too big"),
    ("UnmatchedBracket", b"Unmatched [, [^, [:, [., or [="),
    ("BadClassName", b"Invalid character class name"),
    ("BadRangeEnd", b"Invalid range end"),
    ("BadCollation", b"Invalid collation character"),
    ("TrailingBackslash", b"Trailing backslash"),
    ("BackReference", b"Back-references are not supported"),
    ("UnfinishedBracket", b"Invalid regular expression"),
];

fn bytes_literal(bytes: &[u8]) -> String {
    let mut text = String::from("b\"");
    for byte in bytes {
        write!(text, "\\x{byte:02x}").expect("write byte literal");
    }
    text.push('"');
    text
}

fn evaluated(env: &ElabEnv, store: &mut EvalStore, name: &str) -> EvalVal {
    let Some(Decl::Transparent { ty, body, .. }) = env.env.lookup(env.globals[name]) else {
        panic!("{name} must be a checked transparent definition");
    };
    eval_checked(body, ty, &env.env, store)
        .unwrap_or_else(|error| panic!("evaluate {name}: {error:?}"))
}

fn catalog() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
}

fn fixture_store(env: &ElabEnv) -> EvalStore {
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    store.list_char_ids = Some(ListCharIds {
        nil_id: env.prelude_env.nil_id,
        cons_id: env.prelude_env.cons_id,
    });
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
    store
}

#[test]
fn basic_regex_matches_the_byte_contract() {
    let mut env = ElabEnv::new().expect("prelude");
    env.elaborate_module_from_roots(&[catalog()], MODULE)
        .expect("load BasicRegex");

    let mut fixture = r#"
        import Data.Text.BasicRegex
          (BasicRegexError, basic_regex, basic_regex_search, basic_regex_error_text,
           UnmatchedGroup, UnmatchedGroupEnd, UnmatchedInterval, BadInterval, TooBig,
           UnmatchedBracket, BadClassName, BadRangeEnd, BadCollation, TrailingBackslash,
           BackReference, UnfinishedBracket)

        fn decide (pattern : Bytes) (line : Bytes) : Result BasicRegexError Bool =
          match basic_regex (bytes_to_list pattern) {
            Err e ↦ Err BasicRegexError Bool e;
            Ok r ↦ Ok BasicRegexError Bool (basic_regex_search r (bytes_to_list line))
          }
        fn parse_only (pattern : Bytes) : Result BasicRegexError Bool =
          match basic_regex (bytes_to_list pattern) {
            Err e ↦ Err BasicRegexError Bool e;
            Ok _ ↦ Ok BasicRegexError Bool True
          }
    "#
    .to_owned();
    for (name, pattern, line, want) in ROWS {
        let pat = bytes_literal(pattern);
        let call = match want {
            Search(_) => format!("decide {pat} {}", bytes_literal(line)),
            Error(_) | Parsed => format!("parse_only {pat}"),
        };
        let expected = match want {
            Search(true) | Parsed => "Ok BasicRegexError Bool True".to_owned(),
            Search(false) => "Ok BasicRegexError Bool False".to_owned(),
            Error(reason) => format!("Err BasicRegexError Bool {reason}"),
        };
        writeln!(
            fixture,
            "const got_{name} : Result BasicRegexError Bool = {call}"
        )
        .unwrap();
        writeln!(
            fixture,
            "const want_{name} : Result BasicRegexError Bool = {expected}"
        )
        .unwrap();
    }
    for (ctor, _) in DIAGNOSTICS {
        writeln!(
            fixture,
            "const text_{ctor} : Bytes = basic_regex_error_text {ctor}"
        )
        .unwrap();
    }
    env.elaborate_file(&fixture)
        .expect("closed byte fixtures elaborate");
    let mut store = fixture_store(&env);
    for (name, _, _, _) in ROWS {
        let got = evaluated(&env, &mut store, &format!("got_{name}"));
        let want = evaluated(&env, &mut store, &format!("want_{name}"));
        assert_eq!(got, want, "{name}");
    }
    for (ctor, expected) in DIAGNOSTICS {
        assert_eq!(
            evaluated(&env, &mut store, &format!("text_{ctor}")),
            EvalVal::Bytes(expected.to_vec()),
            "{ctor}"
        );
    }
}

#[test]
fn basic_regex_exports_checked_laws_without_new_trust() {
    let root = catalog();
    let mut env = ElabEnv::new().expect("prelude");
    for provider in [
        "Data.Collections.Derived",
        "Data.Collections.List",
        "Core.Classes.LawfulClasses",
        "Core.Logic.And",
        "Core.Logic.Or",
        "Core.Logic.Transport",
        "Core.Logic.Compare",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Numeric.Nat.Order",
    ] {
        env.elaborate_module_from_roots(std::slice::from_ref(&root), provider)
            .unwrap_or_else(|error| panic!("load {provider}: {error:?}"));
    }
    let before: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    let regex = "Algorithm.FormalLanguages.Regex";
    let regex_owned = env
        .elaborate_module_from_roots(std::slice::from_ref(&root), regex)
        .expect("load Regex");
    assert_eq!(before, env.env.trusted_base().into_iter().collect());
    let prefix_laws = [
        "regex_longest_prefix_sound",
        "regex_longest_prefix_longest",
        "regex_longest_prefix_none",
    ];
    env.elaborate_file(&format!("import {regex} ({})", prefix_laws.join(", ")))
        .expect("all three prefix laws are public");
    for law in prefix_laws {
        let id = env.globals[&format!("{regex}.{law}")];
        assert!(regex_owned.contains(&id), "{law} must belong to Regex");
        assert!(
            matches!(env.env.lookup(id), Some(Decl::Transparent { .. })),
            "{law} must be checked"
        );
    }
    let owned = env
        .elaborate_module_from_roots(&[root], MODULE)
        .expect("load BasicRegex");
    assert_eq!(before, env.env.trusted_base().into_iter().collect());

    let laws = [
        "basic_regex_search_sound",
        "basic_regex_search_complete",
        "basic_regex_plain_sound",
        "basic_regex_plain_complete",
        "interval_sound",
        "interval_complete",
        "basic_regex_match_span_sound",
        "basic_regex_match_span_leftmost",
        "basic_regex_match_span_longest",
        "basic_regex_match_span_none",
        "at_line_start_sound",
        "at_line_start_complete",
    ];
    env.elaborate_file(&format!("import {MODULE} ({})", laws.join(", ")))
        .expect("all twelve BasicRegex laws are public");
    for law in laws {
        let id = env.globals[&format!("{MODULE}.{law}")];
        assert!(owned.contains(&id), "{law} must belong to BasicRegex");
        assert!(
            matches!(env.env.lookup(id), Some(Decl::Transparent { .. })),
            "{law} must be checked"
        );
    }
}

// Rows from conformance/stdlib/text/seed-basic-regex-match-span.md.
type Span = Option<(u8, u8)>;
type SpanRow = (&'static str, &'static [u8], &'static [u8], Span, Span);
const SPANS: &[SpanRow] = &[
    (
        "longest_prefix",
        br"foo\|foobar",
        b"foobar",
        Some((0, 6)),
        Some((0, 6)),
    ),
    (
        "early_shorter",
        br"ab\|b*",
        b"abxxbbb",
        Some((0, 2)),
        Some((0, 2)),
    ),
    ("early_empty", b"b*", b"aabb", Some((0, 0)), Some((0, 0))),
    ("leading_gap", b"^a", b"a", Some((0, 1)), Some((0, 1))),
    ("original_left", br"^ab\|b", b"xab", Some((2, 1)), None),
    ("original_right", br"a\>\|b", b"ab", Some((1, 1)), None),
    (
        "last_possible_end",
        b".*X",
        b"aXbX",
        Some((0, 4)),
        Some((0, 4)),
    ),
    ("true_end_required", b"abc$", b"abcd", None, None),
    ("later_literal", b"b", b"abc", Some((1, 1)), None),
    ("absent_literal", b"z", b"abc", None, None),
    ("empty_subject", b"", b"", Some((0, 0)), Some((0, 0))),
    ("end_boundary", b"$", b"abc", Some((3, 0)), None),
    ("byte_coordinates", b"a", b"\xc3\xa9a", Some((2, 1)), None),
];

fn nat(n: u8) -> String {
    (0..n).fold("Zero".to_owned(), |rest, _| format!("(Suc {rest})"))
}

#[test]
fn basic_regex_matches_the_span_seed() {
    let mut env = ElabEnv::new().expect("prelude");
    env.elaborate_module_from_roots(&[catalog()], MODULE)
        .expect("load BasicRegex");
    let mut fixture = r#"
      import Algorithm.FormalLanguages.Regex (Regex, Eps, Sym, Cat, Alt, regex_longest_prefix)
      import Data.Text.BasicRegex (BasicRegexError, ByteClass, Item, Only, accepts_byte,
        RegexMatchSpan, ByteSpan, UnmatchedGroup, basic_regex, basic_regex_search,
        at_line_start, basic_regex_match_span, basic_regex_has_group)

      data Observation = SawSpan Bool (Option RegexMatchSpan)
      data GroupPolicy = RefuseGroup | ProceedToSpan

      fn observe (r : Regex (Item ByteClass)) (line : List UInt8) : Result BasicRegexError Observation =
        Ok BasicRegexError Observation (SawSpan (basic_regex_search r line) (basic_regex_match_span r line))

      fn find (pattern : Bytes) (line : Bytes) (anchor : Bool) : Result BasicRegexError Observation =
        match basic_regex (bytes_to_list pattern) {
          Err e ↦ Err BasicRegexError Observation e;
          Ok r ↦ match anchor {
            True ↦ observe (at_line_start r) (bytes_to_list line);
            False ↦ observe r (bytes_to_list line)
          }
        }

      fn literal (w : List UInt8) : Regex ByteClass =
        match w {
          Nil ↦ Eps ByteClass;
          Cons b rest ↦ Cat ByteClass (Sym ByteClass (Only b)) (literal rest)
        }
      fn prefix (r : Regex ByteClass) (w : Bytes) : Option Nat =
        regex_longest_prefix UInt8 ByteClass accepts_byte r (bytes_to_list w)
      const got_proper_prefix : Option Nat = prefix (literal (bytes_to_list b"ab")) b"abc"
      const want_proper_prefix : Option Nat = Some Nat (Suc (Suc Zero))
      const got_competing_prefixes : Option Nat =
        prefix (Alt ByteClass (literal (bytes_to_list b"foo")) (literal (bytes_to_list b"foobar"))) b"foobar"
      const want_competing_prefixes : Option Nat = Some Nat (Suc (Suc (Suc (Suc (Suc (Suc Zero))))))
      const got_only_empty_prefix : Option Nat = prefix (Eps ByteClass) b"abc"
      const want_only_empty_prefix : Option Nat = Some Nat Zero
      const got_later_is_not_prefix : Option Nat = prefix (literal (bytes_to_list b"b")) b"abc"
      const want_later_is_not_prefix : Option Nat = None Nat

      fn policy (pattern : List UInt8) : Result BasicRegexError GroupPolicy =
        match basic_regex pattern {
          Err e ↦ Err BasicRegexError GroupPolicy e;
          Ok _ ↦ match basic_regex_has_group pattern {
            True ↦ Ok BasicRegexError GroupPolicy RefuseGroup;
            False ↦ Ok BasicRegexError GroupPolicy ProceedToSpan
          }
        }
    "#.to_owned();
    let mut rows = [
        "proper_prefix",
        "competing_prefixes",
        "only_empty_prefix",
        "later_is_not_prefix",
    ]
    .map(str::to_owned)
    .to_vec();
    for &(id, pattern, line, anywhere, anchored) in SPANS {
        let pattern = bytes_literal(pattern);
        let line = bytes_literal(line);
        for (anchor, want) in [("False", anywhere), ("True", anchored)] {
            let name = format!("{id}_{anchor}");
            let expected = match want {
                None => "SawSpan False (None RegexMatchSpan)".to_owned(),
                Some((s, n)) => format!(
                    "SawSpan True (Some RegexMatchSpan (ByteSpan {} {}))",
                    nat(s),
                    nat(n)
                ),
            };
            writeln!(fixture, "const got_{name} : Result BasicRegexError Observation = find {pattern} {line} {anchor}").unwrap();
            writeln!(fixture, "const want_{name} : Result BasicRegexError Observation = Ok BasicRegexError Observation ({expected})").unwrap();
            rows.push(name);
        }
    }
    for (id, pattern, flag, outcome) in [
        (
            "real_group",
            br"^\(a\)b".as_slice(),
            "True",
            "Ok BasicRegexError GroupPolicy RefuseGroup",
        ),
        (
            "bracket_member",
            br"[\(]b".as_slice(),
            "False",
            "Ok BasicRegexError GroupPolicy ProceedToSpan",
        ),
        (
            "quoted_backslash",
            br"a\\*(b".as_slice(),
            "False",
            "Ok BasicRegexError GroupPolicy ProceedToSpan",
        ),
        (
            "quoted_then_optional",
            br"\\\?ab".as_slice(),
            "False",
            "Ok BasicRegexError GroupPolicy ProceedToSpan",
        ),
        (
            "unclosed_group",
            br"\(a".as_slice(),
            "True",
            "Err BasicRegexError GroupPolicy UnmatchedGroup",
        ),
    ] {
        let pattern = bytes_literal(pattern);
        writeln!(
            fixture,
            "const got_{id}_flag : Bool = basic_regex_has_group (bytes_to_list {pattern})"
        )
        .unwrap();
        writeln!(fixture, "const want_{id}_flag : Bool = {flag}").unwrap();
        writeln!(fixture, "const got_{id}_policy : Result BasicRegexError GroupPolicy = policy (bytes_to_list {pattern})").unwrap();
        writeln!(
            fixture,
            "const want_{id}_policy : Result BasicRegexError GroupPolicy = {outcome}"
        )
        .unwrap();
        rows.push(format!("{id}_flag"));
        rows.push(format!("{id}_policy"));
    }
    env.elaborate_file(&fixture).expect("span seed elaborates");
    let mut store = fixture_store(&env);
    for name in rows {
        let got = evaluated(&env, &mut store, &format!("got_{name}"));
        let want = evaluated(&env, &mut store, &format!("want_{name}"));
        assert_eq!(got, want, "{name}");
    }
}
