//! WP C — executable soundness gate over the frozen reformat corpus.

use std::fs;
use std::path::{Path, PathBuf};

use ken_elaborator::layout::{display_width, format_ken, CANONICAL_WIDTH, INDENT_WIDTH};
use ken_elaborator::lexer::Token;
use ken_elaborator::lossless::parse_lossless;
use ken_elaborator::parser::parse_decls;
use ken_elaborator::{extract_ken_md, format_ken_md, Decl, Expr};

#[test]
fn canonical_live_corpus_is_a_fixed_point() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut literate = Vec::new();
    collect(&repository.join("catalog"), ".ken.md", &mut literate);
    let mut plain = Vec::new();
    collect(&repository.join("examples/rosetta"), ".ken", &mut plain);
    plain.push(
        repository.join("catalog/packages/Tooling/Verification/ProofErasureBoundaryChecker.ken"),
    );
    literate.sort();
    plain.sort();
    assert!(!literate.is_empty(), "literate corpus must not be empty");
    assert!(!plain.is_empty(), "plain corpus must not be empty");

    for path in plain {
        let source = fs::read_to_string(&path).unwrap();
        let formatted =
            format_ken(&source).unwrap_or_else(|error| panic!("{}: {error:?}", path.display()));
        assert_eq!(formatted, source, "{}", path.display());
        assert_no_zero_indent_continuation(&path.display().to_string(), &source);
    }

    for path in literate {
        let source = fs::read_to_string(&path).unwrap();
        let formatted =
            format_ken_md(&source).unwrap_or_else(|error| panic!("{}: {error:?}", path.display()));
        assert_eq!(formatted, source, "{}", path.display());
        let extraction = extract_ken_md(&source).unwrap();
        for (index, fence) in extraction.fences.iter().enumerate() {
            let body = &source[fence.body_range.clone()];
            if parse_lossless(body).is_ok() {
                assert_no_zero_indent_continuation(
                    &format!("{} fence {index}", path.display()),
                    body,
                );
            }
        }
    }
}

#[test]
fn balanced_corpus_rejects_the_known_over_width_splay_shape() {
    let flat_field = "fusion_law : (a : Type) → (b : Type) → (c : Type) → (g : b → c) → (h : a → b) → (x : f a) → Equal (f c) (map a c (comp a b c g h) x) (map b c g (map a b h x))";
    assert!(
        display_width(flat_field) > CANONICAL_WIDTH,
        "negative fixture must exercise the doesn't-fit path"
    );
    let pre_fix = "class Functor (f : Type → Type) {\n  fusion_law : (a : Type)\n  → (b : Type)\n  → (c : Type)\n  → (g : b\n  → c)\n  → (h : a\n  → b)\n  → (x : f\n  a)\n  → Equal (f c) (map a c (comp a b c g h) x) (map b c g (map a b h x))\n}\n";
    parse_lossless(pre_fix).expect("pre-fix splay fixture must remain valid Ken");
    let rejected = splay_violations(pre_fix);
    assert!(
        rejected
            .iter()
            .any(|violation| violation.contains("mid-arrow")),
        "detector did not reject the known over-width mid-arrow splay: {rejected:?}"
    );
    assert!(
        rejected
            .iter()
            .any(|violation| violation.contains("missing +2")),
        "detector did not reject the known low-level indentation splay: {rejected:?}"
    );

    let balanced = format_ken(&format!(
        "class Functor (f : Type → Type) {{ {flat_field} }}"
    ))
    .expect("balanced control must format");
    assert!(
        splay_violations(&balanced).is_empty(),
        "balanced control was rejected:\n{balanced}"
    );

    // Same-head spine continuation (LANG-KENFMT-SAME-HEAD-SPINE-LAYOUT
    // ruling). P: a tail frame and the leaf at the opener's column pass.
    let spine = "const g : List Nat =\n  Cons Nat a\n  (Cons Nat b\n  (Cons Nat c\n  (Nil Nat)))\n";
    assert!(
        splay_violations(spine).is_empty(),
        "P: spine continuation was rejected: {:?}",
        splay_violations(spine)
    );
    // P2: the outer frame's head sits mid-line after `: ` or `→ `; the tail
    // frame and the parenthesized leaf sit at that head's column.
    for mid in [
        "axiom ax\n    : And P\n      (And\n        Q\n      (R S))\n",
        "axiom ax\n    : X\n      → And P\n        (And (Q T)\n        (R S))\n",
        "axiom ax\n    : (And P\n      (And\n        Q\n      (R S)))\n",
    ] {
        assert!(
            splay_violations(mid).is_empty(),
            "P2: mid-line spine continuation was rejected: {:?}",
            splay_violations(mid)
        );
    }
    // N1: a non-tail argument with the same head and arity at the column.
    // N2: a tail at the column inside a group whose head is not the frame's.
    // N3: a frame left of the opener line's column.
    // N4: a varid head.
    for (label, source, line) in [
        (
            "N1 non-tail",
            "const g : List Nat =\n  Cons Nat a\n  (Cons Nat b\n  (Cons Nat c (Nil Nat))\n  d)\n",
            4,
        ),
        (
            "N2 head mismatch",
            "const g : List Nat =\n  Cons Nat a\n  (Cons Nat b\n  (Wrap x\n  (Cons Nat c (Nil Nat))))\n",
            5,
        ),
        (
            "N3 left of column",
            "const g : List Nat =\n  Cons Nat a\n    (Cons Nat b\n  (Cons Nat c (Nil Nat)))\n",
            4,
        ),
        (
            "N4 varid head",
            "const g : List Nat =\n  cons a\n  (cons b\n  (cons c\n  nil))\n",
            4,
        ),
        (
            "N5 mid-line head mismatch",
            "axiom ax\n    : Or P\n      (And\n        Q\n      (R S))\n",
            5,
        ),
        (
            "N6 mid-line head off column",
            "axiom ax\n    : And P\n     (And\n       Q\n     (R S))\n",
            5,
        ),
        (
            "N7 mid-line frame closed before the tail",
            "axiom ax\n    : (And) (Wrap P\n      (And\n        Q\n      (R S)))\n",
            5,
        ),
        (
            "N8 mid-line head in a closed sibling group",
            "axiom ax\n    :(And) (Y\n      (And\n        Q\n      (R S)))\n",
            5,
        ),
        (
            "N9 mid-line parenthesized frame two levels above the tail",
            "axiom ax\n    : (And P (Wrap\n      (And Q\n      (R S))))\n",
            4,
        ),
    ] {
        parse_lossless(source).expect("spine control must remain valid Ken");
        let expected = format!("line {line}: missing +2");
        let violations = splay_violations(source);
        assert!(
            violations.iter().any(|violation| violation.starts_with(&expected)),
            "{label}: detector did not reject {expected:?}: {violations:?}"
        );
    }

    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut literate = Vec::new();
    collect(&repository.join("catalog"), ".ken.md", &mut literate);
    let mut plain = Vec::new();
    collect(&repository.join("examples/rosetta"), ".ken", &mut plain);
    plain.push(
        repository.join("catalog/packages/Tooling/Verification/ProofErasureBoundaryChecker.ken"),
    );
    literate.sort();
    plain.sort();

    for path in plain {
        let source = fs::read_to_string(&path).unwrap();
        assert_no_splay(&path.display().to_string(), &source);
    }
    for path in literate {
        let source = fs::read_to_string(&path).unwrap();
        let extraction = extract_ken_md(&source).unwrap();
        for (index, fence) in extraction.fences.iter().enumerate() {
            let body = &source[fence.body_range.clone()];
            if parse_lossless(body).is_ok() {
                assert_no_splay(&format!("{} fence {index}", path.display()), body);
            }
        }
    }
}

/// Over-width `let`s inside a parenthesized group reach the AST let printer
/// (`print_let_bindings_from`) through a paren wrapper: one as an application
/// argument, one as an application head. The `in` of each is a continuation
/// line of that group, so it must sit at the opener line's indent +
/// `INDENT_WIDTH`, and the output must be a fixed point.
const PAREN_LET_FIXTURES: &[(&str, &str)] = &[
    (
        "argument",
        "const paren_let_argument : Nat = combine_values first_argument_value (let helper_binding : Nat = some_long_function_name argument_one argument_two argument_three in helper_binding) last_argument_value\n",
    ),
    (
        "head",
        "const paren_let_head : Nat = (let helper_function : Nat → Nat = some_long_function_name argument_one argument_two argument_three in helper_function) last_argument_value\n",
    ),
];

#[test]
fn parenthesized_let_puts_in_at_group_continuation_indent() {
    let failures: Vec<String> = PAREN_LET_FIXTURES
        .iter()
        .filter_map(|(label, source)| {
            paren_let_failure(source).map(|failure| format!("{label}: {failure}"))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

fn paren_let_failure(source: &str) -> Option<String> {
    assert!(
        display_width(source.trim_end()) > CANONICAL_WIDTH,
        "fixture must exercise the doesn't-fit path: {source}"
    );
    let formatted = format_ken(source).expect("fixture must format");

    let violations = splay_violations(&formatted);
    if !violations.is_empty() {
        return Some(format!(
            "formatter output failed the splay detector: {violations:?}\n{formatted}"
        ));
    }

    let lines: Vec<&str> = formatted.lines().collect();
    let indent = |line: &str| line.len() - line.trim_start().len();
    let Some(opener) = lines
        .iter()
        .position(|line| line.trim_start().starts_with("(let "))
    else {
        return Some(format!("no line opens with the let:\n{formatted}"));
    };
    let Some(in_line) = lines.iter().position(|line| line.trim() == "in") else {
        return Some(format!("the let did not break at `in`:\n{formatted}"));
    };
    if in_line <= opener || indent(lines[in_line]) != indent(lines[opener]) + INDENT_WIDTH {
        return Some(format!(
            "`in` must follow its opener at the opener indent + {INDENT_WIDTH}:\n{formatted}"
        ));
    }

    let again = format_ken(&formatted).expect("formatted fixture must format again");
    (again != formatted).then(|| format!("second format changed the output:\n{again}"))
}

/// Control for the row above: an unparenthesized `let` that breaks across
/// lines keeps `in` at the `let` line's own indent.
#[test]
fn unparenthesized_multiline_let_keeps_in_at_let_indent() {
    let source = "const top_level_let : Nat = let helper_binding : Nat = some_long_function_name argument_one argument_two argument_three in combine_values helper_binding last_argument_value\n";
    assert!(
        display_width(source.trim_end()) > CANONICAL_WIDTH,
        "control must exercise the doesn't-fit path"
    );
    let formatted = format_ken(source).expect("control must format");
    let lines: Vec<&str> = formatted.lines().collect();
    let indent = |line: &str| line.len() - line.trim_start().len();
    let let_line = lines
        .iter()
        .position(|line| line.trim_start().starts_with("let "))
        .unwrap_or_else(|| panic!("control did not break before `let`:\n{formatted}"));
    let in_line = lines
        .iter()
        .position(|line| line.trim() == "in")
        .unwrap_or_else(|| panic!("control did not break the let at `in`:\n{formatted}"));
    assert_eq!(
        indent(lines[in_line]),
        indent(lines[let_line]),
        "`in` of an unparenthesized let must stay at the let indent:\n{formatted}"
    );
    assert!(
        splay_violations(&formatted).is_empty(),
        "control output failed the splay detector:\n{formatted}"
    );
    let again = format_ken(&formatted).expect("formatted control must format again");
    assert_eq!(again, formatted, "second format must be byte-identical");
}

/// Over-width dependent-pair chains. The `return_type` row holds the packed
/// layout the formatter produced for a four-component signature chain: the
/// third component's opener sits at the end of the second component's last
/// argument line, so its arguments nest at the chain indent under a deeper
/// line. The `expression` row is a right-nested chain in a body. A chain
/// that does not fit flat must break before every `×` of that chain.
const SIGMA_CHAIN_FIXTURES: &[(&str, &str)] = &[
    (
        "return_type",
        "pub fn head_prefix\n      (n : Nat) (xs : List UInt8)\n    : (rest : List UInt8) × (joins : Equal\n          (List UInt8)\n          (list_append UInt8 (head_list n xs) rest)\n          xs) × (lf_count : Equal\n          Nat\n          (length UInt8 (filter UInt8 is_newline (head_list n xs)))\n          (min n (length UInt8 (filter UInt8 is_newline xs)))) × IsTrue\n        (head_boundary n (head_list n xs) rest) =\n  head_witness n xs\n",
    ),
    (
        "expression",
        "pub fn response_holds (status : Nat) (reason : List Octet) (fs : List Field) : Prop = (ps : IsTrue (check_status status)) × ((pr : IsTrue (reason_ok reason)) × (pf : IsTrue (fields_ok fs)) × IsTrue (no_transfer fs))\n",
    ),
];

#[test]
fn over_width_sigma_chain_breaks_at_every_times() {
    let packed = splay_violations(SIGMA_CHAIN_FIXTURES[0].1);
    assert!(
        packed
            .iter()
            .any(|violation| violation.contains("missing +2")),
        "the return_type row must hold the rejected packed shape: {packed:?}"
    );
    let failures: Vec<String> = SIGMA_CHAIN_FIXTURES
        .iter()
        .filter_map(|(label, source)| {
            sigma_chain_failure(source).map(|failure| format!("{label}: {failure}"))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

fn sigma_chain_failure(source: &str) -> Option<String> {
    let flat = source.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        display_width(&flat) > CANONICAL_WIDTH,
        "fixture must exercise the doesn't-fit path: {source}"
    );
    let formatted = format_ken(source).expect("fixture must format");

    let violations = splay_violations(&formatted);
    if !violations.is_empty() {
        return Some(format!(
            "formatter output failed the splay detector: {violations:?}\n{formatted}"
        ));
    }
    let packed = sigma_chain_packing(&formatted);
    if !packed.is_empty() {
        return Some(format!(
            "formatter output packed a broken chain: {packed:?}\n{formatted}"
        ));
    }

    let again = format_ken(&formatted).expect("formatted fixture must format again");
    (again != formatted).then(|| format!("second format changed the output:\n{again}"))
}

/// Every `×` whose chain spans more than one line must start its line. The
/// chain is the innermost enclosing parenthesized group, or the declaration
/// for a top-level `×`; the fixtures' declarations never fit on one line.
fn sigma_chain_packing(source: &str) -> Vec<String> {
    let parsed = parse_lossless(source).expect("chain detector requires parseable Ken");
    let tokens = parsed.tokens();
    let line_of = |offset: usize| source[..offset].matches('\n').count();
    let mut close_of = vec![None; tokens.len()];
    let mut open: Vec<usize> = Vec::new();
    for (position, token) in tokens.iter().enumerate() {
        match token.kind {
            Token::LParen => open.push(position),
            Token::RParen => {
                if let Some(start) = open.pop() {
                    close_of[start] = Some(position);
                }
            }
            _ => {}
        }
    }

    let mut violations = Vec::new();
    let mut parens: Vec<usize> = Vec::new();
    for (position, token) in tokens.iter().enumerate() {
        match token.kind {
            Token::LParen => parens.push(position),
            Token::RParen => {
                parens.pop();
            }
            Token::Times => {
                let chain_spans_lines = parens.last().map_or(true, |&start| {
                    close_of[start].is_some_and(|close| {
                        line_of(tokens[start].span.start) != line_of(tokens[close].span.start)
                    })
                });
                let line_start = source[..token.span.start].rfind('\n').map_or(0, |at| at + 1);
                let starts_line = source[line_start..token.span.start]
                    .chars()
                    .all(char::is_whitespace);
                if chain_spans_lines && !starts_line {
                    violations.push(format!(
                        "line {}: `×` follows the previous component of a broken chain",
                        line_of(token.span.start) + 1
                    ));
                }
            }
            _ => {}
        }
    }
    violations
}

/// Over-width applications inside comma-tuple items. Each tuple item must
/// break like the same application outside a tuple: one argument per line at
/// the head's indent + `INDENT_WIDTH`. The `tuple_item` row is the frame's
/// reproducer; the control drops its `witness_first, ` tuple wrapper and must
/// keep passing unchanged. The other rows hold arguments of every atom form
/// that is not a bare name: character and byte-string literals, names joined
/// without spaces (`Mod.name`, `xs.leq`, `x::proof`), a pre-state reference
/// (`old x`), a truncation (`‖A‖`), and the multi-word contextual selectors
/// (`recursive result for x`, `induction hypothesis for x`).
const TUPLE_ITEM_APPLICATION_FIXTURES: &[(&str, &str)] = &[
    (
        "tuple_item",
        "const tuple_item_packing : T =\n  trunc_intro (witness_first, and_intro (list_elem a witness_first (Cons a p ys)) (Equal Bool (eq x witness_first) True) (list_elem_later a witness_first p ys (and_fst (list_elem a witness_first ys) (Equal Bool (eq x witness_first) True) witness_second)) (and_snd (list_elem a witness_first ys) (Equal Bool (eq x witness_first) True) witness_second))\n",
    ),
    (
        "char_literal",
        "const tuple_char : T =\n  wrap (head, f 'x' argument_00_with_a_long_name argument_01_with_a_long_name argument_02_with_a_long_name)\n",
    ),
    (
        "byte_string",
        "const tuple_bytes : T =\n  wrap (head, f b\"payload\" argument_00_with_a_long_name argument_01_with_a_long_name argument_02_with_a_long_name)\n",
    ),
    (
        "connector",
        "const tuple_connector : T =\n  wrap (head, f Mod.name xs.leq subject::proof_name argument_00_with_a_long_name argument_01_with_a_long_name)\n",
    ),
    (
        "old",
        "const tuple_old : T =\n  wrap (head, f old x argument_00_with_a_long_name argument_01_with_a_long_name argument_02_with_a_long_name)\n",
    ),
    (
        "truncation",
        "const tuple_truncation : T =\n  wrap (head, f ‖A‖ argument_00_with_a_long_name argument_01_with_a_long_name argument_02_with_a_long_name)\n",
    ),
    (
        "selectors",
        "const tuple_selectors : T =\n  wrap (head, f recursive result for xs induction hypothesis for ys argument_00_with_a_long_name argument_01)\n",
    ),
    (
        "control",
        "const tuple_item_packing : T =\n  trunc_intro (and_intro (list_elem a witness_first (Cons a p ys)) (Equal Bool (eq x witness_first) True) (list_elem_later a witness_first p ys (and_fst (list_elem a witness_first ys) (Equal Bool (eq x witness_first) True) witness_second)) (and_snd (list_elem a witness_first ys) (Equal Bool (eq x witness_first) True) witness_second))\n",
    ),
];

/// Promise class: durable invariant. MEASURED: the formatted fixture has no
/// splay violation; in every tuple item that parses as an application and
/// spans lines, each parsed argument starts its own line at the head line's
/// indent + 2 and stays on one line when it fits; no line is over
/// `CANONICAL_WIDTH`; and it is a byte fixed point. CLAIMED: an application inside a tuple item breaks with the
/// ordinary application ladder. THE GAP: argument boundaries come from the
/// parser, which defines them; the check covers tuples that are arguments of
/// a declaration body's top-level application, which is where every fixture
/// holds its tuple.
#[test]
fn over_width_tuple_item_application_breaks_one_argument_per_line() {
    let failures: Vec<String> = TUPLE_ITEM_APPLICATION_FIXTURES
        .iter()
        .filter_map(|(label, source)| {
            tuple_item_failure(source).map(|failure| format!("{label}: {failure}"))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

fn tuple_item_failure(source: &str) -> Option<String> {
    let flat = source.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        display_width(&flat) > CANONICAL_WIDTH,
        "fixture must exercise the doesn't-fit path: {source}"
    );
    let formatted = format_ken(source).expect("fixture must format");

    let violations = splay_violations(&formatted);
    if !violations.is_empty() {
        return Some(format!(
            "formatter output failed the splay detector: {violations:?}\n{formatted}"
        ));
    }
    let misplaced = misplaced_tuple_item_arguments(&formatted);
    if !misplaced.is_empty() {
        return Some(format!(
            "formatter output misplaced tuple-item arguments: {misplaced:?}\n{formatted}"
        ));
    }
    let over_width: Vec<&str> = formatted
        .lines()
        .filter(|line| {
            display_width(line) > CANONICAL_WIDTH
                && !line
                    .split_whitespace()
                    .any(|word| display_width(word) > CANONICAL_WIDTH)
        })
        .collect();
    if !over_width.is_empty() {
        return Some(format!(
            "formatter output has lines over width: {over_width:?}\n{formatted}"
        ));
    }

    let again = format_ken(&formatted).expect("formatted fixture must format again");
    (again != formatted).then(|| format!("second format changed the output:\n{again}"))
}

/// For each tuple that is an argument of a declaration body's top-level
/// application, every item that parses as an application and spans lines
/// must put each parsed argument at the start of its own line, at the head
/// line's indent + `INDENT_WIDTH`, and an argument whose flat text fits from
/// there (with the closers that follow it) must stay on one line. Argument
/// boundaries are the parser's, so a multi-token atom (`old x`,
/// `recursive result for x`) is one argument.
fn misplaced_tuple_item_arguments(source: &str) -> Vec<String> {
    fn spine<'a>(expr: &'a Expr, arguments: &mut Vec<&'a Expr>) -> &'a Expr {
        if let Expr::EApp(function, argument, _) = expr {
            let head = spine(function, arguments);
            arguments.push(argument);
            head
        } else {
            expr
        }
    }
    let line_of = |offset: usize| source[..offset].matches('\n').count();
    let line_start = |offset: usize| source[..offset].rfind('\n').map_or(0, |at| at + 1);
    let indent_at = |offset: usize| {
        let start = line_start(offset);
        source[start..].len() - source[start..].trim_start_matches(' ').len()
    };

    let decls = parse_decls(source).expect("tuple detector requires parseable Ken");
    let mut violations = Vec::new();
    for decl in &decls {
        let Decl::ViewDecl { body, .. } = decl else {
            continue;
        };
        let mut body_arguments = Vec::new();
        spine(body, &mut body_arguments);
        for argument in body_arguments {
            let Expr::EPair(items, _) = argument else {
                continue;
            };
            for item in items {
                let mut arguments = Vec::new();
                let head = spine(item, &mut arguments);
                if arguments.is_empty() || line_of(item.span().start) == line_of(item.span().end) {
                    continue;
                }
                let expected = indent_at(head.span().start) + INDENT_WIDTH;
                for argument in arguments {
                    let offset = argument.span().start;
                    let starts_line = source[line_start(offset)..offset]
                        .chars()
                        .all(char::is_whitespace);
                    let end = argument.span().end;
                    if !starts_line || indent_at(offset) != expected {
                        violations.push(format!(
                            "line {}: tuple-item argument `{}` is not on its own line at the head indent + {INDENT_WIDTH}",
                            line_of(offset) + 1,
                            &source[offset..end]
                        ));
                    }
                    let flat = source[offset..end]
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ");
                    let closers = source[end..]
                        .chars()
                        .take_while(|ch| matches!(ch, ')' | ']' | '}' | ','))
                        .count();
                    if line_of(offset) != line_of(end)
                        && indent_at(offset) + display_width(&flat) + closers <= CANONICAL_WIDTH
                    {
                        violations.push(format!(
                            "line {}: tuple-item argument `{flat}` fits on one line but is broken",
                            line_of(offset) + 1
                        ));
                    }
                }
            }
        }
    }
    violations
}

/// Tuple patterns are outside the tuple-item application layout: a
/// constructor pattern inside a tuple keeps the layout it had before that
/// layout existed. Each row is (label, source, expected), where `expected`
/// is the base formatter's output. The two tuple rows hold a 10+10 `Cons`
/// tuple pattern and a 7+7 `MkQuad` tuple pattern; each control is the same
/// first constructor pattern without the tuple.
const TUPLE_PATTERN_FIXTURES: &[(&str, &str, &str)] = &[
    (
        "cons_tuple",
        "const c : Nat =\n  match (xs, ys) {\n    (Cons first_left_pattern second_left_pattern third_left_pattern fourth_left_pattern fifth_left_pattern sixth_left_pattern seventh_left_pattern eighth_left_pattern ninth_left_pattern tenth_left_pattern, Cons first_right_pattern second_right_pattern third_right_pattern fourth_right_pattern fifth_right_pattern sixth_right_pattern seventh_right_pattern eighth_right_pattern ninth_right_pattern tenth_right_pattern) ↦ Zero\n  }\n",
        r#"const c : Nat =
  match (xs, ys) {
    (Cons
    first_left_pattern
    second_left_pattern
    third_left_pattern
    fourth_left_pattern
    fifth_left_pattern
    sixth_left_pattern
    seventh_left_pattern
    eighth_left_pattern
    ninth_left_pattern
    tenth_left_pattern,
      Cons
      first_right_pattern
      second_right_pattern
      third_right_pattern
      fourth_right_pattern
      fifth_right_pattern
      sixth_right_pattern
      seventh_right_pattern
      eighth_right_pattern
      ninth_right_pattern
      tenth_right_pattern) ↦
      Zero
  }
"#,
    ),
    (
        "cons_control",
        "const d : Nat =\n  match xs {\n    Cons first_left_pattern second_left_pattern third_left_pattern fourth_left_pattern fifth_left_pattern sixth_left_pattern seventh_left_pattern eighth_left_pattern ninth_left_pattern tenth_left_pattern ↦ Zero\n  }\n",
        r#"const d : Nat =
  match xs {
    Cons
    first_left_pattern
    second_left_pattern
    third_left_pattern
    fourth_left_pattern
    fifth_left_pattern
    sixth_left_pattern
    seventh_left_pattern
    eighth_left_pattern
    ninth_left_pattern
    tenth_left_pattern ↦
      Zero
  }
"#,
    ),
    (
        "mkquad_tuple",
        "const t : Nat =\n  match (p, q) {\n    (MkQuad alpha_long_name beta_long_name gamma_long_name delta_long_name epsilon_long_name zeta_long_name eta_long_name, MkQuad zeta_long_name eta_long_name theta_long_name iota_long_name kappa_long_name lambda_long_name mu_long_name) ↦ Zero\n  }\n",
        r#"const t : Nat =
  match (p, q) {
    (MkQuad
    alpha_long_name
    beta_long_name
    gamma_long_name
    delta_long_name
    epsilon_long_name
    zeta_long_name
    eta_long_name,
      MkQuad
      zeta_long_name
      eta_long_name
      theta_long_name
      iota_long_name
      kappa_long_name
      lambda_long_name
      mu_long_name) ↦
      Zero
  }
"#,
    ),
    (
        "mkquad_control",
        "const u : Nat =\n  match p {\n    MkQuad alpha_long_name beta_long_name gamma_long_name delta_long_name epsilon_long_name zeta_long_name eta_long_name ↦ Zero\n  }\n",
        r#"const u : Nat =
  match p {
    MkQuad
    alpha_long_name
    beta_long_name
    gamma_long_name
    delta_long_name
    epsilon_long_name
    zeta_long_name
    eta_long_name ↦
      Zero
  }
"#,
    ),
];

/// Promise class: transition sentinel for pattern layout, named for the
/// boundary. MEASURED: each fixture formats to the bytes the base formatter
/// (`1ee5733be`) produced, and a second format leaves them unchanged.
/// CLAIMED: the tuple-item application ladder does not reach constructor
/// patterns, so tuple-pattern layout is unchanged. THE GAP: the expected
/// bytes are the current flush pattern ladder, not a stated pattern-layout
/// rule; a framed change to pattern layout retires these expectations.
#[test]
fn tuple_pattern_layout_is_unchanged_by_the_tuple_item_application_layout() {
    let failures: Vec<String> = TUPLE_PATTERN_FIXTURES
        .iter()
        .filter_map(|(label, source, expected)| {
            let formatted = format_ken(source).expect("pattern fixture must format");
            if formatted != *expected {
                return Some(format!("{label}: layout changed:\n{formatted}"));
            }
            let again = format_ken(&formatted).expect("formatted pattern fixture must format");
            (again != formatted)
                .then(|| format!("{label}: second format changed the output:\n{again}"))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

fn assert_no_splay(label: &str, source: &str) {
    let violations = splay_violations(source);
    assert!(violations.is_empty(), "{label}: {}", violations.join("; "));
}

fn splay_violations(source: &str) -> Vec<String> {
    let parsed = parse_lossless(source).expect("balance detector requires parseable Ken");
    let tokens = parsed.tokens();
    let mut matching = vec![None; tokens.len()];
    let mut open: Vec<usize> = Vec::new();
    for (position, token) in tokens.iter().enumerate() {
        match token.kind {
            Token::LParen => open.push(position),
            Token::RParen => {
                if let Some(start) = open.pop() {
                    matching[start] = Some(position);
                }
            }
            _ => {}
        }
    }

    let mut depth = vec![0usize; tokens.len()];
    let mut level = 0usize;
    for (position, token) in tokens.iter().enumerate() {
        if matches!(token.kind, Token::RParen) {
            level = level.saturating_sub(1);
        }
        depth[position] = level;
        if matches!(token.kind, Token::LParen) {
            level += 1;
        }
    }

    let mut line_starts = vec![0usize];
    for (offset, byte) in source.bytes().enumerate() {
        if byte == b'\n' && offset + 1 < source.len() {
            line_starts.push(offset + 1);
        }
    }
    let line_indent = |line: usize| {
        source[line_starts[line]..]
            .chars()
            .take_while(|ch| matches!(ch, ' ' | '\t'))
            .map(|ch| if ch == '\t' { INDENT_WIDTH } else { 1 })
            .sum::<usize>()
    };
    // Same-head spine continuation in tail position (Architect ruling,
    // LANG-KENFMT-SAME-HEAD-SPINE-LAYOUT): a tail child of the same form may
    // sit at its parent's column. Derived from tokens, paren matching and
    // columns only; it does not consult the formatter's own membership.
    let text = |index: usize| &source[tokens[index].span.start..tokens[index].span.end];
    let line_of = |offset: usize| {
        line_starts
            .partition_point(|start| *start <= offset)
            .saturating_sub(1)
    };
    let first_on_line = |index: usize| {
        let line = line_of(tokens[index].span.start);
        source[line_starts[line]..tokens[index].span.start]
            .chars()
            .all(char::is_whitespace)
    };
    let is_conid = |index: usize| text(index).chars().next().is_some_and(char::is_uppercase);
    let is_tail_of = |index: usize, group: usize| {
        let end = match tokens[index].kind {
            Token::LParen => matching[index],
            _ => Some(index),
        };
        matches!((end, matching[group]), (Some(end), Some(close)) if close == end + 1)
    };
    let spine_parent_head = |group: usize| -> Option<&str> {
        let line = line_of(tokens[group].span.start);
        if !first_on_line(group) {
            let inner = matching[group]?;
            let parent = (0..group).rev().find(|&g| {
                matches!(tokens[g].kind, Token::LParen) && matching[g].is_some_and(|c| c > inner)
            })?;
            return (matching[parent]? == inner + 1 && line_of(tokens[parent].span.start) == line)
                .then(|| text(parent + 1));
        }
        let column = line_indent(line);
        let anchor = (0..group)
            .rev()
            .find(|&i| first_on_line(i) && line_indent(line_of(tokens[i].span.start)) <= column)?;
        let anchor_line = line_of(tokens[anchor].span.start);
        let frame = if line_indent(anchor_line) == column {
            anchor
        } else {
            // Mid-line parent frame (after `: `, `→ ` or `= `): the frame
            // starts on the anchor line at the group's column and encloses the
            // group, either as a parenthesized frame still open at the group
            // or as a bare head at the group's depth with no group closed
            // below it in between.
            (anchor..group).find(|&i| {
                line_of(tokens[i].span.start) == anchor_line
                    && display_width(&source[line_starts[anchor_line]..tokens[i].span.start])
                        == column
                    && (i..group).all(|j| depth[j] >= depth[i])
                    && match tokens[i].kind {
                        Token::LParen => {
                            matching[i].is_some_and(|close| close > group)
                                && depth[i] + 1 == depth[group]
                        }
                        _ => depth[i] == depth[group],
                    }
            })?
        };
        let head = (frame..group).find(|&i| !matches!(tokens[i].kind, Token::LParen))?;
        Some(text(head))
    };

    let mut violations = Vec::new();
    let mut parens: Vec<usize> = Vec::new();
    for (position, token) in tokens.iter().enumerate() {
        let line = line_starts
            .partition_point(|start| *start <= token.span.start)
            .saturating_sub(1);
        let prefix = &source[line_starts[line]..token.span.start];
        let starts_line = prefix.chars().all(char::is_whitespace);
        let line_end = line_starts.get(line + 1).copied().unwrap_or(source.len());
        let closes_only = source[line_starts[line]..line_end]
            .trim()
            .chars()
            .all(|ch| matches!(ch, ')' | ']' | '}' | ',' | ';'));

        if starts_line {
            if let Some(&start) = parens.last() {
                let opener = &tokens[start];
                let open_line = line_starts
                    .partition_point(|line_start| *line_start <= opener.span.start)
                    .saturating_sub(1);
                let open_indent = line_indent(open_line);
                let spine_continuation = line_indent(line) == open_indent
                    && is_tail_of(position, start)
                    && is_conid(start + 1)
                    && ((matches!(token.kind, Token::LParen)
                        && text(position + 1) == text(start + 1))
                        || spine_parent_head(start) == Some(text(start + 1)));
                if line > open_line
                    && !matches!(token.kind, Token::RParen)
                    && !closes_only
                    && line_indent(line) < open_indent + INDENT_WIDTH
                    && !spine_continuation
                {
                    violations.push(format!(
                        "line {}: missing +2 continuation indentation inside parenthesized group",
                        line + 1
                    ));
                }
                if line > open_line && matches!(token.kind, Token::Arrow) {
                    if let Some(close) = matching[start] {
                        let flat = source[opener.span.start..tokens[close].span.end]
                            .split_whitespace()
                            .collect::<Vec<_>>()
                            .join(" ");
                        if display_width(&flat) <= CANONICAL_WIDTH.saturating_sub(open_indent) {
                            violations.push(format!(
                                "line {}: mid-arrow break inside a parenthesized group that fits flat",
                                line + 1
                            ));
                        }
                    }
                }
            }
        }

        match token.kind {
            Token::LParen => parens.push(position),
            Token::RParen => {
                parens.pop();
            }
            _ => {}
        }
    }
    violations
}

fn assert_no_zero_indent_continuation(label: &str, source: &str) {
    const TOP_LEVEL_PREFIXES: &[&str] = &[
        "program", "package", "view", "const", "fn", "proc", "space", "prove", "prop", "theorem",
        "proof", "axiom", "law", "data", "def", "foreign", "temporal", "record", "class",
        "instance", "derive", "module", "import", "export", "let", "pub", "--", "}",
    ];
    for (index, line) in source.lines().enumerate() {
        if line.is_empty() || line.starts_with(' ') {
            continue;
        }
        assert!(
            TOP_LEVEL_PREFIXES.iter().any(|prefix| {
                line == *prefix
                    || line
                        .strip_prefix(prefix)
                        .is_some_and(|rest| rest.starts_with(char::is_whitespace))
            }),
            "{label}: required continuation at column zero on line {}: {line}",
            index + 1
        );
    }
}

fn collect(directory: &Path, suffix: &str, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect(&path, suffix, out);
        } else if path.to_string_lossy().ends_with(suffix) {
            out.push(path);
        }
    }
}
