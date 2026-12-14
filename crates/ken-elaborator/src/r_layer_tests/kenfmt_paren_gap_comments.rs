//! LANG-KENFMT-PAREN-GAP-COMMENT-LOSS: a comment inside application
//! parentheses survives `ken fmt`, and a generated comment-bearing oracle
//! checks every token gap of a seed family that the fixed-point formatter
//! corpus cannot contain (Architect AC-0 `evt_6xrnsnf7nj8yv`, Steward scope
//! ruling (A) `evt_6vzwanz562zb0`). LANG-KENFMT-INTERIOR-COMMENT-LOSS extends
//! the oracle to the interior and declaration-level gaps, checks that each
//! comment keeps its neighbouring tokens, and retires the refused inventory
//! (Architect AC-0 `evt_2p68gy2ewg8a9`). LANG-KENFMT-STACKED-COMMENT-FIXED-POINT
//! adds gaps holding two same-line comments to the oracle, and named rows for
//! the repros (Architect AC-0 `evt_2kz644khh8cdm`).

use ken_elaborator::error::ElabError;
use ken_elaborator::format_ken_md;
use ken_elaborator::layout::{comment_trivia, format_ken, DROP_FOR_GUARD_TEST};
use ken_elaborator::lossless::parse_lossless;

use super::formatter_corpus::comment_texts;

const PREFIX: &str = "const a : T =\n  ";

fn unit(body: &str) -> String {
    format!("{PREFIX}{body}\n")
}

/// AC-1 golden rows. Each expected output is the Architect's probe output
/// for the ruled landing place: a gap comment stays inside its own parens,
/// on the side where it was found, and its hard line breaks the enclosing
/// groups (`31-lexical`).
///
/// Promise class: transition sentinel for the paren-gap comment layout. The
/// exact bytes are this WP's ruled layout, not a contract; the rows retire
/// on a framed change to gap-comment placement. MEASURED: each row formats
/// to these bytes and a second pass is byte-identical. CLAIMED: the gap
/// comment is kept, inside its parens, on its side. GAP: the bytes also pin
/// incidental layout (indent, the two-space trailing separator).
const GOLDEN: &[(&str, &str, &str)] = &[
    (
        "close_gap_block",
        "wrap (b c {- note -})",
        "const a : T =\n  wrap\n    (b c  {- note -}\n    )\n",
    ),
    (
        "close_gap_line",
        "wrap (b c -- note\n  )",
        "const a : T =\n  wrap\n    (b c  -- note\n    )\n",
    ),
    (
        "open_gap_block",
        "wrap ({- note -} b c)",
        "const a : T =\n  wrap\n    (  {- note -}\n    b c)\n",
    ),
    (
        "nested_close_gap",
        "wrap ((b c) {- note -})",
        "const a : T =\n  wrap\n    ((b c)  {- note -}\n    )\n",
    ),
    (
        "body_root",
        "(b c {- note -})",
        "const a : T =\n  (b c  {- note -}\n  )\n",
    ),
    (
        "kept_head",
        "(b c {- note -}) d",
        "const a : T =\n  (b c  {- note -}\n  )\n    d\n",
    ),
];

/// The frame's three controls plus the between-argument control. Their
/// expected bytes are the base (`d494577d7`) formatter's output, unchanged by
/// this WP. Promise class: transition sentinel, as above.
const CONTROLS: &[(&str, &str, &str)] = &[
    (
        "single_argument",
        "(b {- note -})",
        "const a : T =\n  (b  {- note -}\n  )\n",
    ),
    (
        "tuple",
        "(b, c {- note -})",
        "const a : T =\n  (b, c  {- note -}\n  )\n",
    ),
    (
        "single_argument_line",
        "(b -- note\n)",
        "const a : T =\n  (b  -- note\n  )\n",
    ),
    (
        "between_arguments",
        "wrap b {- note -} c",
        "const a : T =\n  wrap\n    b\n    {- note -}\n    c\n",
    ),
];

#[test]
fn paren_gap_comments_land_inside_their_parens_and_controls_are_unchanged() {
    for (label, body, expected) in GOLDEN.iter().chain(CONTROLS) {
        let source = unit(body);
        let first = format_ken(&source)
            .unwrap_or_else(|error| panic!("{label}: format failed: {error:?}\n{source}"));
        assert_eq!(first, *expected, "{label}: layout\n{source}");
        let second = format_ken(&first)
            .unwrap_or_else(|error| panic!("{label}: second format failed: {error:?}"));
        assert_eq!(second, first, "{label}: not a fixed point");
    }
}

/// One generator seed: a whole unit, and the byte range whose token gaps the
/// generator comments. An expression seed comments only the gaps of its body;
/// a declaration seed comments every gap of the unit.
struct Seed {
    name: &'static str,
    source: String,
    range: std::ops::Range<usize>,
}

fn expression_seed(name: &'static str, body: &str) -> Seed {
    Seed {
        name,
        source: unit(body),
        range: PREFIX.len()..PREFIX.len() + body.len(),
    }
}

fn declaration_seed(name: &'static str, source: &str) -> Seed {
    Seed {
        name,
        source: source.to_owned(),
        range: 0..source.len(),
    }
}

/// The generator seeds.
///
/// - The ten expression seeds of the PAREN-GAP AC-0 ruling. Together they
///   reach both callers of `with_source_parens`, every reconstructed printer
///   (application, lambda, let, arrow, match), nested parens, head flattening
///   and the broken over-width form.
/// - Four let seeds at the body root for the interior WP's let rulings: the
///   frame's keyword-crossing `in|y` input, and the three joints a merged
///   nested let re-spells (`in let`, the `;` where a shadowed name splits the
///   merge, and the closing paren after the inner body).
/// - The seven declaration seeds of the interior AC-0 ruling, whose ruled
///   gaps are `DECLARATION_GAPS`.
/// - An instance field whose value is a match, so the braces nested in a
///   token-sliced block item reach `doc_token_slice`'s brace arm.
/// - A match arm whose body is itself a match, so the compound arm's
///   `↦|body` gap is reached as well as the simple arm's.
/// - Seeds for the forms the interior frame left unmeasured: module (one
///   child, and two children joined by `;`, so the module-owned
///   child-to-`;` gap is reached), a `where` block on a prop, an effect row,
///   a record, and signature clauses.
fn seeds() -> Vec<Seed> {
    vec![
        expression_seed("app", "wrap b c"),
        expression_seed("app_paren", "wrap (b c)"),
        expression_seed("root_paren", "(b c)"),
        expression_seed("nested_paren", "wrap ((b c))"),
        expression_seed("head_paren", "f ((g x) y)"),
        expression_seed(
            "over_width",
            &format!(
                "wrap ({} {} {})",
                "b".repeat(38),
                "c".repeat(42),
                "d".repeat(20)
            ),
        ),
        expression_seed("lambda", "wrap (λx. x)"),
        expression_seed("let", "wrap (let y = b in y)"),
        expression_seed("arrow", "wrap (b → c)"),
        expression_seed("match", "wrap (match b { Nil ↦ c; Cons x r ↦ x })"),
        expression_seed(
            "match_compound_arm",
            "wrap (match b { Nil ↦ match c { A ↦ d }; Cons x r ↦ x })",
        ),
        expression_seed("root_let", "let y = b in y"),
        expression_seed("nested_let", "let x = b in let y = c in y"),
        expression_seed("shadowed_let", "let x = b in let y = c; x = y in x"),
        expression_seed("paren_nested_let", "let x = b in (let y = c in y)"),
        declaration_seed("fn", "fn f (x : T) : T =\n  g x\n"),
        declaration_seed("const", "const a : T =\n  wrap b\n"),
        declaration_seed("data", "data D = A | B\n"),
        declaration_seed("dataw", "data D : Type where {\n  A : D;\n  B : D\n}\n"),
        declaration_seed("class", "class C (a : Type) {\n  p : Omega\n}\n"),
        declaration_seed(
            "instance",
            "instance C T {\n  eq = e ;\n  sound = Axiom\n}\n",
        ),
        declaration_seed(
            "theorem",
            "theorem t (x : T) : P x =\n  match x { Lo ↦ Proved ; Hi ↦ Proved }\n",
        ),
        declaration_seed(
            "instance_nested_match",
            "instance C T {\n  eq = match x {\n    A ↦ b;\n    B ↦ c\n  }\n}\n",
        ),
        declaration_seed("module", "module M {\n  const a : T = b\n}\n"),
        declaration_seed(
            "module_semicolon",
            "module M {\n  const a : T = b;\n  const d : T = e\n}\n",
        ),
        declaration_seed(
            "prop_where",
            "prop P (a : Type) : Ω where {\n  p : P a\n}\n",
        ),
        declaration_seed(
            "effect_row",
            "proc greet (name : String) : IO Unit visits [Console] = print_line name\n",
        ),
        declaration_seed("record", "record Point {\n  x : Int, y : Int\n}\n"),
        declaration_seed(
            "signature_clauses",
            "fn incr (n : Nat) requires P n ensures Q n : Nat = Suc n\n",
        ),
    ]
}

/// The declaration-level gaps of the interior AC-0 ruling, as (seed, token
/// before the gap, token after it). Each row must name exactly one generated
/// gap, so the generator's population contains every ruled gap; the generator
/// then checks each with every `CommentKind` (24 gaps, 72 inputs), alongside
/// every other gap of the same seeds.
///
/// Promise class: normative compatibility vector for the generator's
/// population: the rows are the ruled gaps, not a count derived from the
/// seeds. MEASURED: each row matches one lexed gap of its seed. CLAIMED: the
/// generated oracle reaches every ruled declaration gap. GAP: none beyond the
/// seeds' own shapes.
const DECLARATION_GAPS: &[(&str, &str, &str)] = &[
    ("fn", "f", "("),
    ("fn", ")", ":"),
    ("fn", "=", "g"),
    ("const", "a", ":"),
    ("const", "=", "wrap"),
    ("data", "=", "A"),
    ("data", "A", "|"),
    ("data", "|", "B"),
    ("dataw", "D", ":"),
    ("dataw", "Type", "where"),
    ("dataw", "{", "A"),
    ("dataw", "D", ";"),
    ("dataw", ";", "B"),
    ("dataw", "D", "}"),
    ("class", "C", "("),
    ("class", "{", "p"),
    ("class", "Omega", "}"),
    ("instance", "{", "eq"),
    ("instance", "e", ";"),
    ("instance", ";", "sound"),
    ("instance", "Axiom", "}"),
    ("theorem", "t", "("),
    ("theorem", ")", ":"),
    ("theorem", "=", "match"),
];

/// How a generated comment sits in its gap. `Block` and `Line` follow the
/// token before the gap on its line, so they attach as trailing comments;
/// `OwnLine` is a block comment on a line of its own, so it attaches as an
/// interstitial or leading comment. `BlockBlock` and `BlockLine` put two
/// comments in the gap, both on the line of the token before it: a block
/// comment followed by a second block comment or by a line comment, so both
/// attach as trailing comments (LANG-KENFMT-STACKED-COMMENT-FIXED-POINT).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CommentKind {
    Block,
    Line,
    OwnLine,
    BlockBlock,
    BlockLine,
}

const COMMENT_KINDS: [CommentKind; 5] = [
    CommentKind::Block,
    CommentKind::Line,
    CommentKind::OwnLine,
    CommentKind::BlockBlock,
    CommentKind::BlockLine,
];

/// Every boundary between consecutive tokens inside the seed's range, as the
/// byte offset of the end of the token before it, and the two tokens' text.
fn gaps(seed: &Seed) -> Vec<(usize, String, String)> {
    let source = &seed.source;
    let parsed = parse_lossless(source).expect("seed parses");
    let tokens: Vec<_> = parsed
        .tokens()
        .iter()
        .filter(|token| token.span.start >= seed.range.start && token.span.end <= seed.range.end)
        .map(|token| (token.span.start, token.span.end))
        .collect();
    tokens
        .windows(2)
        .map(|pair| {
            (
                pair[0].1,
                source[pair[0].0..pair[0].1].to_owned(),
                source[pair[1].0..pair[1].1].to_owned(),
            )
        })
        .collect()
}

/// The text a generated comment adds to its gap. The second comment of a
/// two-comment kind is named after the first with a `b` suffix.
fn insertion(kind: CommentKind, name: &str) -> String {
    match kind {
        CommentKind::Block => format!(" {{- {name} -}} "),
        CommentKind::Line => format!(" -- {name}\n      "),
        CommentKind::OwnLine => format!("\n      {{- {name} -}}\n      "),
        CommentKind::BlockBlock => format!(" {{- {name} -}} {{- {name}b -}} "),
        CommentKind::BlockLine => format!(" {{- {name} -}} -- {name}b\n      "),
    }
}

/// Insert one comment per offset, right to left so offsets stay valid.
fn with_comments(source: &str, comments: &[(usize, String)]) -> String {
    let mut out = source.to_owned();
    let mut sorted = comments.to_vec();
    sorted.sort_by(|left, right| right.0.cmp(&left.0));
    for (offset, text) in sorted {
        out.insert_str(offset, &text);
    }
    out
}

/// Each comment of `source` with the significant tokens immediately before
/// and after it, sorted. Tokens compare by kind and payload (`Token`'s
/// equality, which ignores spans), so a respelling-free layout change keeps
/// the list equal and a comment that moves across a token changes it.
fn comment_neighbours(source: &str) -> Vec<(String, String, String)> {
    let parsed = parse_lossless(source).expect("source must parse");
    let tokens = parsed.tokens();
    let mut neighbours: Vec<_> = comment_trivia(source, parsed.as_ref())
        .into_iter()
        .map(|(text, start)| {
            let end = start + text.len();
            let before = tokens
                .iter()
                .rev()
                .find(|token| token.span.end <= start)
                .map_or_else(
                    || "start of unit".to_owned(),
                    |token| format!("{:?}", token.kind),
                );
            let after = tokens
                .iter()
                .find(|token| token.span.start >= end)
                .map_or_else(
                    || "end of unit".to_owned(),
                    |token| format!("{:?}", token.kind),
                );
            (text, before, after)
        })
        .collect();
    neighbours.sort_unstable();
    neighbours
}

/// The oracle's property: `format_ken` is Ok, the output's comment texts
/// equal the input's as a multiset, each comment sits between the same two
/// tokens as in the input, and a second pass is byte-identical. Returns a
/// failure description, or `None`.
fn formats_keeping_comments(input: &str) -> Option<String> {
    let first = match format_ken(input) {
        Ok(first) => first,
        Err(error) => return Some(format!("format failed: {error}")),
    };
    let original = comment_texts(input);
    let kept = comment_texts(&first);
    if original != kept {
        return Some(format!(
            "comment texts differ: input {original:?}, output {kept:?}\n---\n{first}"
        ));
    }
    let original = comment_neighbours(input);
    let kept = comment_neighbours(&first);
    if original != kept {
        let moved: Vec<_> = original
            .iter()
            .zip(&kept)
            .filter(|(input, output)| input != output)
            .map(|(input, output)| format!("{input:?} became {output:?}"))
            .collect();
        return Some(format!(
            "a comment changed its neighbouring tokens: {}\n---\n{first}",
            moved.join("; ")
        ));
    }
    match format_ken(&first) {
        Ok(second) if second == first => None,
        Ok(second) => Some(format!("not a fixed point:\n{first}---\n{second}")),
        Err(error) => Some(format!("second format failed: {error}")),
    }
}

/// The generated comment-bearing oracle (PAREN-GAP AC-0 section 3; interior
/// AC-1 and AC-2; stacked-comment AC-1 and AC-2).
///
/// Promise class: durable invariant. Comments kept as a multiset, each
/// between its input neighbours, and the output a fixed point hold under any
/// layout change that keeps comments where they were written. MEASURED: for
/// each seed, each token gap commented alone with each `CommentKind` (a
/// same-line block comment, a same-line line comment, an own-line block
/// comment, and two same-line comments: block then block, block then line),
/// and every gap commented at once with each kind. CLAIMED: no comment in a
/// seed gap is lost, moved across a token, or left unsettled by `ken fmt`.
/// GAP: positions are the seeds' token gaps only, and the two-comment kinds
/// are the only multi-comment gaps; an own-line comment followed by a
/// same-line one, or three comments in a gap, are not generated.
#[test]
fn generated_comment_bearing_inputs_keep_every_comment_in_place() {
    let seeds = seeds();
    let mut failures = Vec::new();
    let mut matched_rows = vec![0usize; DECLARATION_GAPS.len()];
    let mut inputs = 0usize;
    for seed in &seeds {
        let name = seed.name;
        let seed_gaps = gaps(seed);
        assert!(!seed_gaps.is_empty(), "seed {name} has no token gap");
        for (gap_index, (offset, before, after)) in seed_gaps.iter().enumerate() {
            for (row, matched) in DECLARATION_GAPS.iter().zip(matched_rows.iter_mut()) {
                if (row.0, row.1, row.2) == (name, before.as_str(), after.as_str()) {
                    *matched += 1;
                }
            }
            for kind in COMMENT_KINDS {
                inputs += 1;
                let input = with_comments(
                    &seed.source,
                    &[(*offset, insertion(kind, &format!("c{gap_index}")))],
                );
                if let Some(failure) = formats_keeping_comments(&input) {
                    failures.push(format!(
                        "seed {name}, gap {gap_index} `{before}|{after}`, {kind:?}: \
                         {failure}\n{input}"
                    ));
                }
            }
        }
        for kind in COMMENT_KINDS {
            inputs += 1;
            let comments: Vec<_> = seed_gaps
                .iter()
                .enumerate()
                .map(|(gap_index, (offset, _, _))| {
                    (*offset, insertion(kind, &format!("c{gap_index}")))
                })
                .collect();
            let input = with_comments(&seed.source, &comments);
            if let Some(failure) = formats_keeping_comments(&input) {
                failures.push(format!(
                    "seed {name}, every gap, {kind:?}: {failure}\n{input}"
                ));
            }
        }
    }
    for (row, count) in DECLARATION_GAPS.iter().zip(&matched_rows) {
        assert_eq!(
            *count, 1,
            "DECLARATION_GAPS row {row:?} must name exactly one generated gap; it names {count}"
        );
    }
    assert!(
        failures.is_empty(),
        "{} of {inputs} generated inputs failed:\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}

/// Sets the test-only fault injection in `format_ken` for its lifetime, and
/// clears it on drop, so a failing assert cannot leak the switch into a
/// later test on a reused thread.
struct DropForGuardTest;

impl DropForGuardTest {
    fn set(text: &'static str) -> Self {
        DROP_FOR_GUARD_TEST.with(|cell| cell.set(Some(text)));
        Self
    }
}

impl Drop for DropForGuardTest {
    fn drop(&mut self) {
        DROP_FOR_GUARD_TEST.with(|cell| cell.set(None));
    }
}

/// The guard's error points into the caller's file at both CLI entries: the
/// `.ken` entry maps through the formatter's raw-format-character rewrite,
/// and the `.ken.md` entry rebases a fence body's offset into the document.
/// An `ignore` fence keeps its documented fallback to token canonicalization,
/// which keeps every comment.
///
/// Promise class: durable invariant. MEASURED: the refused comment's span in
/// each entry's own input coordinates, and the `ignore` fence's fallback
/// output. CLAIMED: the reported offset names the comment in the user's
/// file. GAP: every measured shape now keeps its comments, so the refusal is
/// driven by test-only fault injection (`DROP_FOR_GUARD_TEST` removes the
/// comment from the formatted output before the guard runs); a real
/// comment-losing printer path is not exercised.
#[test]
fn comment_guard_reports_the_offset_in_the_callers_file_at_every_cli_entry() {
    let lost = "{- n -}";
    let body = format!("wrap (λx. {lost} x)");
    let rewritten = format!("const s : String = \"\u{200b}\"\n{}", unit(&body));
    let fenced = unit(&body);
    let document = format!("Prose.\n\n```ken\n{fenced}```\n");
    let ignored = format!("Prose.\n\n```ken ignore\n{fenced}```\n");

    // Without the injection every input formats and keeps the comment, so
    // the refusals below come from the injection alone.
    for input in [&rewritten, &fenced] {
        let formatted = format_ken(input).expect("formats without the injection");
        assert!(formatted.contains(lost), "comment kept:\n{formatted}");
    }
    assert!(format_ken_md(&document).expect("formats").contains(lost));

    let _drop = DropForGuardTest::set(lost);

    let start = rewritten.find(lost).expect("comment present");
    match format_ken(&rewritten) {
        Err(ElabError::FormatterCommentLoss { comment, span }) => {
            assert_eq!(comment, lost);
            assert_eq!((span.start, span.end), (start, start + lost.len()));
        }
        other => panic!("raw-format-character unit was not refused: {other:?}"),
    }

    let start = document.find(lost).expect("comment present");
    match format_ken_md(&document) {
        Err(ElabError::FormatterCommentLoss { comment, span }) => {
            assert_eq!(comment, lost);
            assert_eq!((span.start, span.end), (start, start + lost.len()));
        }
        other => panic!("ken fence was not refused: {other:?}"),
    }

    // The injection is still set, so the fence body is refused and the
    // `ignore` fence takes its fallback rather than the formatter's output.
    assert!(
        matches!(
            format_ken(&fenced),
            Err(ElabError::FormatterCommentLoss { .. })
        ),
        "the ignore fence's body is refused, so the fallback is what runs"
    );
    let formatted = format_ken_md(&ignored).expect("ignore fence falls back");
    assert!(
        formatted.contains(lost),
        "ignore fence fallback kept the comment:\n{formatted}"
    );
}

/// LANG-KENFMT-STACKED-COMMENT-FIXED-POINT AC-1 named rows: a trailing
/// comment followed by a second comment on the same line. The frame's fn
/// repro, its lambda repro (block then line comment), the two inputs that
/// already failed at `6b12cce6f` (a paren gap and a declaration-name gap),
/// and two further shapes from the Adversary report (a body gap and a lambda
/// tail). Each expected output is the Architect AC-0 placement
/// (`evt_2kz644khh8cdm`): the second comment stays on the first comment's
/// line, two spaces after it, and one hard line follows.
///
/// Promise class: transition sentinel for stacked trailing-comment layout.
/// The bytes are this WP's ruled placement, not a contract; the rows retire
/// on a framed change to trailing-comment placement. MEASURED: each row
/// formats to these bytes, keeps both comments between their input tokens,
/// and a second pass is byte-identical. CLAIMED: two same-line comments in
/// one gap format to a fixed point with the second kept on the first's
/// line. GAP: the bytes also pin incidental layout (indent, where the
/// enclosing groups break), and the rows are short, so the 96-column fit of
/// a joined comment line is not exercised.
const STACKED: &[(&str, &str, &str)] = &[
    (
        "fn_block_block",
        "fn f (x : T) : T = {- c1 -} {- c2 -}\n  x\n",
        "fn f (x : T) : T =  {- c1 -}  {- c2 -}\n  x\n",
    ),
    (
        "lambda_block_line",
        "const a : T =\n  wrap (λx. {- c1 -} -- c2\n  x)\n",
        "const a : T =\n  wrap\n    (λx.  {- c1 -}  -- c2\n      x)\n",
    ),
    (
        "paren_gap_6b12cce6f",
        "const a : T =\n  wrap ( {- cz -} {- cy -} b c)\n",
        "const a : T =\n  wrap\n    (  {- cz -}  {- cy -}\n    b c)\n",
    ),
    (
        "declaration_name_6b12cce6f",
        "const {- cz -} {- cy -} a : T = b\n",
        "const  {- cz -}  {- cy -}\n a\n    : T =\n  b\n",
    ),
    (
        "body_gap",
        "const a : T = {- cz -} {- cy -} b\n",
        "const a : T =  {- cz -}  {- cy -}\n  b\n",
    ),
    (
        "lambda_tail",
        "const a : T =\n  (λx. x {- c1 -} {- c2 -})\n",
        "const a : T =\n  (λx. x  {- c1 -}  {- c2 -}\n  )\n",
    ),
];

#[test]
fn stacked_same_line_comments_stay_on_one_line_and_reach_a_fixed_point() {
    for (label, input, expected) in STACKED {
        if let Some(failure) = formats_keeping_comments(input) {
            panic!("{label}: {failure}\n{input}");
        }
        let first = format_ken(input).expect("formats");
        assert_eq!(first, *expected, "{label}: layout\n{input}");
    }
}
