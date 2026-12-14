//! LANG-KENFMT-PAREN-GAP-COMMENT-LOSS: a comment inside application
//! parentheses survives `ken fmt`, and a generated comment-bearing oracle
//! checks every token gap of a seed family that the fixed-point formatter
//! corpus cannot contain (Architect AC-0 `evt_6xrnsnf7nj8yv`, Steward scope
//! ruling (A) `evt_6vzwanz562zb0`).

use ken_elaborator::error::ElabError;
use ken_elaborator::format_ken_md;
use ken_elaborator::layout::format_ken;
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

/// The ten generator seeds of the AC-0 ruling. Together they reach both
/// callers of `with_source_parens`, every reconstructed printer (application,
/// lambda, let, arrow, match), nested parens, head flattening and the broken
/// over-width form.
fn seeds() -> Vec<String> {
    vec![
        "wrap b c".to_owned(),
        "wrap (b c)".to_owned(),
        "(b c)".to_owned(),
        "wrap ((b c))".to_owned(),
        "f ((g x) y)".to_owned(),
        format!(
            "wrap ({} {} {})",
            "b".repeat(38),
            "c".repeat(42),
            "d".repeat(20)
        ),
        "wrap (λx. x)".to_owned(),
        "wrap (let y = b in y)".to_owned(),
        "wrap (b → c)".to_owned(),
        "wrap (match b { Nil ↦ c; Cons x r ↦ x })".to_owned(),
    ]
}

/// Interior gaps that still lose their comment after this WP: the loss is in
/// the lambda, let, arrow and match printers, not in the parens, and is
/// owed by LANG-KENFMT-INTERIOR-COMMENT-LOSS. Each row is (seed index, token
/// before the gap, token after it). The comment guard refuses each of them.
/// The first ten rows are the AC-0 ruling's inventory. The `c|;` row is the
/// one lexed-token gap the ruling's hand count joined (`c;`); it loses its
/// comment on base at the body root too, in the match printer.
///
/// Promise class: transition sentinel. Each row goes red with "delete this
/// row" when its gap starts keeping the comment, and the interior WP retires
/// the inventory. MEASURED: a commented row returns `FormatterCommentLoss`
/// naming the inserted comment at its inserted offset. CLAIMED: `ken fmt`
/// refuses rather than silently deleting the comment. GAP: only these seeds'
/// shapes are measured.
const REFUSED: &[(usize, &str, &str)] = &[
    (6, ".", "x"),
    (7, "let", "y"),
    (7, "=", "b"),
    (8, "b", "→"),
    (8, "→", "c"),
    (9, "{", "Nil"),
    (9, "↦", "c"),
    (9, "c", ";"),
    (9, ";", "Cons"),
    (9, "↦", "x"),
    (9, "x", "}"),
];

/// Seeds whose every-gap input keeps every comment but is not a fixed point.
/// The let seed's `b|in` and `in|y` comments together break the let printer's
/// layout on base at the body root as well; owed by
/// LANG-KENFMT-INTERIOR-COMMENT-LOSS. Promise class: transition sentinel, as
/// for `REFUSED`; a row that formats to a fixed point fails with "delete this
/// row".
const NOT_FIXED_POINT: &[(usize, CommentKind)] = &[(7, CommentKind::Block), (7, CommentKind::Line)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CommentKind {
    Block,
    Line,
}

/// Every boundary between consecutive tokens of `body`, as the byte offset in
/// `unit(body)` of the end of the token before it, and the two tokens' text.
fn gaps(body: &str) -> Vec<(usize, String, String)> {
    let source = unit(body);
    let parsed = parse_lossless(&source).expect("seed parses");
    let body_tokens: Vec<_> = parsed
        .tokens()
        .iter()
        .filter(|token| {
            token.span.start >= PREFIX.len() && token.span.end <= PREFIX.len() + body.len()
        })
        .map(|token| (token.span.start, token.span.end))
        .collect();
    body_tokens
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

fn comment_text(kind: CommentKind, name: &str) -> String {
    match kind {
        CommentKind::Block => format!("{{- {name} -}}"),
        CommentKind::Line => format!("-- {name}"),
    }
}

fn insertion(kind: CommentKind, name: &str) -> String {
    match kind {
        CommentKind::Block => format!(" {} ", comment_text(kind, name)),
        CommentKind::Line => format!(" {}\n      ", comment_text(kind, name)),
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

/// The oracle's property for an input that must format: `format_ken` is Ok,
/// the output keeps the input's comment texts as a multiset, and a second
/// pass is byte-identical. Returns a failure description, or `None`.
fn formats_keeping_comments(input: &str) -> Option<String> {
    let first = match format_ken(input) {
        Ok(first) => first,
        Err(error) => return Some(format!("format failed: {error}")),
    };
    let original = comment_texts(input);
    let kept = comment_texts(&first);
    if original != kept {
        return Some(format!(
            "comment texts differ: input {original:?}, output {kept:?}"
        ));
    }
    match format_ken(&first) {
        Ok(second) if second == first => None,
        Ok(second) => Some(format!("not a fixed point:\n{first}---\n{second}")),
        Err(error) => Some(format!("second format failed: {error}")),
    }
}

/// The generated comment-bearing oracle (AC-0 section 3, AC-2).
///
/// Promise class: durable invariant for every generated input outside
/// `REFUSED` (comments kept as a multiset, output a fixed point, which holds
/// under any layout change that keeps comments); transition sentinel for the
/// `REFUSED` rows. MEASURED: for each seed, each token gap commented alone
/// with a block and with a line comment, and per seed every non-refused gap
/// commented at once with each kind. CLAIMED: no comment in a seed gap is
/// lost unseen. GAP: positions are the ten seeds' token gaps only.
#[test]
fn generated_comment_bearing_inputs_keep_every_comment_or_are_refused() {
    let seeds = seeds();
    let mut failures = Vec::new();
    let mut matched_refusals = vec![0usize; REFUSED.len()];
    let mut inputs = 0usize;
    for (seed_index, body) in seeds.iter().enumerate() {
        let source = unit(body);
        let seed_gaps = gaps(body);
        assert!(
            !seed_gaps.is_empty(),
            "seed {seed_index} `{body}` has no token gap"
        );
        let mut all_gaps = Vec::new();
        for (gap_index, (offset, before, after)) in seed_gaps.iter().enumerate() {
            let refused = REFUSED.iter().position(|row| {
                row.0 == seed_index && row.1 == before.as_str() && row.2 == after.as_str()
            });
            if let Some(row) = refused {
                matched_refusals[row] += 1;
            } else {
                all_gaps.push((*offset, gap_index));
            }
            for kind in [CommentKind::Block, CommentKind::Line] {
                inputs += 1;
                let name = format!("c{gap_index}");
                let input = with_comments(&source, &[(*offset, insertion(kind, &name))]);
                let label = format!(
                    "seed {seed_index} `{body}`, gap {gap_index} `{before}|{after}`, {kind:?}"
                );
                match refused {
                    None => {
                        if let Some(failure) = formats_keeping_comments(&input) {
                            failures.push(format!("{label}: {failure}\n{input}"));
                        }
                    }
                    Some(_) => {
                        let comment = comment_text(kind, &name);
                        let comment_start = offset + 1;
                        match format_ken(&input) {
                            Err(ElabError::FormatterCommentLoss {
                                comment: named,
                                span,
                            }) if named == comment
                                && span.start == comment_start
                                && span.end == comment_start + comment.len() => {}
                            Err(error) => failures.push(format!(
                                "{label}: refused row returned {error:?}, expected \
                                 FormatterCommentLoss for {comment:?} at {comment_start}\n{input}"
                            )),
                            Ok(_) if formats_keeping_comments(&input).is_none() => {
                                failures.push(format!(
                                    "{label}: keeps its comment now; delete this row from REFUSED"
                                ))
                            }
                            Ok(output) => failures.push(format!(
                                "{label}: lost its comment without a refusal\n{input}---\n{output}"
                            )),
                        }
                    }
                }
            }
        }
        for kind in [CommentKind::Block, CommentKind::Line] {
            inputs += 1;
            let comments: Vec<_> = all_gaps
                .iter()
                .map(|(offset, gap_index)| (*offset, insertion(kind, &format!("c{gap_index}"))))
                .collect();
            let input = with_comments(&source, &comments);
            let label = format!("seed {seed_index} `{body}`, every non-refused gap, {kind:?}");
            let failure = formats_keeping_comments(&input);
            if NOT_FIXED_POINT.contains(&(seed_index, kind)) {
                match failure {
                    None => failures.push(format!(
                        "{label}: is a fixed point now; delete this row from NOT_FIXED_POINT"
                    )),
                    Some(failure) if failure.starts_with("not a fixed point") => {}
                    Some(failure) => failures.push(format!("{label}: {failure}\n{input}")),
                }
            } else if let Some(failure) = failure {
                failures.push(format!("{label}: {failure}\n{input}"));
            }
        }
    }
    for (row, count) in REFUSED.iter().zip(&matched_refusals) {
        assert_eq!(
            *count, 1,
            "REFUSED row {row:?} must name exactly one generated gap; it names {count}"
        );
    }
    assert!(
        failures.is_empty(),
        "{} of {inputs} generated inputs failed:\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}

/// The guard's error points into the caller's file at both CLI entries: the
/// `.ken` entry maps through the formatter's raw-format-character rewrite,
/// and the `.ken.md` entry rebases a fence body's offset into the document.
/// An `ignore` fence keeps its documented fallback to token canonicalization,
/// which keeps every comment.
///
/// Promise class: durable invariant. MEASURED: the refused comment's span in
/// each entry's own input coordinates. CLAIMED: the reported offset names
/// the comment in the user's file. GAP: one refused shape per entry.
#[test]
fn comment_guard_reports_the_offset_in_the_callers_file_at_every_cli_entry() {
    let lost = "{- n -}";
    let body = format!("wrap (λx. {lost} x)");

    let rewritten = format!("const s : String = \"\u{200b}\"\n{}", unit(&body));
    let start = rewritten.find(lost).expect("comment present");
    match format_ken(&rewritten) {
        Err(ElabError::FormatterCommentLoss { comment, span }) => {
            assert_eq!(comment, lost);
            assert_eq!((span.start, span.end), (start, start + lost.len()));
        }
        other => panic!("raw-format-character unit was not refused: {other:?}"),
    }

    let fenced = unit(&body);
    let document = format!("Prose.\n\n```ken\n{fenced}```\n");
    let start = document.find(lost).expect("comment present");
    match format_ken_md(&document) {
        Err(ElabError::FormatterCommentLoss { comment, span }) => {
            assert_eq!(comment, lost);
            assert_eq!((span.start, span.end), (start, start + lost.len()));
        }
        other => panic!("ken fence was not refused: {other:?}"),
    }

    let ignored = format!("Prose.\n\n```ken ignore\n{fenced}```\n");
    let formatted = format_ken_md(&ignored).expect("ignore fence falls back");
    assert!(
        formatted.contains(lost),
        "ignore fence fallback kept the comment:\n{formatted}"
    );
}
