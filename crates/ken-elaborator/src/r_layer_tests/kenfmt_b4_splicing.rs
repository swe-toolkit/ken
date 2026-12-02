//! WP B4 — literate `.ken.md` canonicalization and byte-exact splicing.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use ken_elaborator::error::ElabError;
use ken_elaborator::format::canonicalize_lexed_tokens;
use ken_elaborator::layout::{display_width, format_ken, CANONICAL_WIDTH};
use ken_elaborator::lossless::{parse_lossless, TriviaKind};
use ken_elaborator::resolve::resolve_decls;
use ken_elaborator::{extract_ken_md, format_ken_md, KenMdFenceRole};

fn ast_shape(source: &str) -> String {
    let parsed = parse_lossless(source).expect("source must parse");
    erase_debug_spans(format!("{:?}", parsed.typed_decls()))
}

fn resolved_shape(source: &str) -> String {
    let parsed = parse_lossless(source).expect("source must parse");
    let resolved = resolve_decls(parsed.typed_decls()).expect("source must resolve");
    erase_debug_spans(format!("{resolved:?}"))
}

fn erase_debug_spans(mut debug: String) -> String {
    const PREFIX: &str = "Span { start: ";
    while let Some(start) = debug.find(PREFIX) {
        let Some(relative_end) = debug[start..].find(" }") else {
            break;
        };
        debug.replace_range(start..start + relative_end + 2, "Span");
    }
    debug
}

fn non_body_bytes(source: &str) -> String {
    let extraction = extract_ken_md(source).expect("formatted Markdown must extract");
    let mut out = String::new();
    let mut cursor = 0usize;
    for fence in &extraction.fences {
        out.push_str(&source[cursor..fence.body_range.start]);
        cursor = fence.body_range.end;
    }
    out.push_str(&source[cursor..]);
    out
}

#[test]
fn ac1_extractor_exposes_all_four_roles_and_marker_spans_additively() {
    let markdown = "Prose before\n\
```ken\nconst source : Nat = Zero\n```\n\
```ken ignore\nconst ignored : Nat = Zero\n```\n\
```text\nconst other : Nat = Zero\n```\n\
```ken reject\nconst rejected : Nat = missing\n```\n\
```ken example\nconst example : Nat = Zero\n```\n\
Prose after\n";
    let extraction = extract_ken_md(markdown).expect("all canonical roles extract");

    assert_eq!(
        extraction
            .fences
            .iter()
            .map(|fence| fence.role)
            .collect::<Vec<_>>(),
        vec![
            KenMdFenceRole::Source,
            KenMdFenceRole::Ignore,
            KenMdFenceRole::Reject,
            KenMdFenceRole::Example,
        ]
    );
    assert_eq!(extraction.compiled_ranges.len(), 1);
    assert_eq!(extraction.reject_ranges.len(), 1);
    assert_eq!(extraction.example_ranges.len(), 1);
    assert!(!extraction.source.contains("ignored"));

    for fence in &extraction.fences {
        let opener = &markdown[fence.opener_span.start..fence.opener_span.end];
        assert!(opener.starts_with("```ken"));
        assert_eq!(
            &markdown[fence.closer_span.start..fence.closer_span.end],
            "```"
        );
        assert!(markdown.is_char_boundary(fence.body_range.start));
        assert!(markdown.is_char_boundary(fence.body_range.end));
    }
}

#[test]
fn ac2_parse_first_role_gate_has_both_fallback_and_hard_error_orientations() {
    let parseable = "fn id (x : Nat) : Nat = (x)\n";
    for role in ["ken", "ken ignore", "ken reject", "ken example"] {
        let document = format!("```{role}\n{parseable}```\n");
        let formatted = format_ken_md(&document).expect("parseable bodies fully format");
        assert!(formatted.contains("fn id (x : Nat) : Nat = (x)\n"));
    }

    let ignore = "```ken ignore\nfn unfinished (f : Nat -> Nat) : Nat =\n```\n";
    let formatted_ignore = format_ken_md(ignore).expect("incomplete ignore falls back");
    assert_eq!(
        formatted_ignore,
        "```ken ignore\nfn unfinished (f : Nat → Nat) : Nat =\n```\n"
    );

    let reject = "```ken reject\nconst broken : Nat = 0 <= -- keep -> in comment\n```\n";
    let formatted_reject = format_ken_md(reject).expect("syntax reject falls back");
    assert_eq!(
        formatted_reject,
        "```ken reject\nconst broken : Nat = 0 ≤ -- keep -> in comment\n```\n"
    );
    assert_eq!(
        canonicalize_lexed_tokens("temporal T { x -> y }\n\"keep ->\" @ ->")
            .expect("recovering token canon"),
        "temporal T { x -> y }\n\"keep ->\" @ →"
    );

    for role in ["ken", "ken example"] {
        let document = format!("```{role}\nconst broken : Nat =\n```\n");
        match format_ken_md(&document).expect_err("tangled/checked body must parse") {
            ElabError::ParseError { msg, span } => {
                assert!(msg.contains(&format!("`{role}` fence body")), "{msg}");
                assert!(span.start >= document.find("const broken").unwrap());
            }
            other => panic!("expected role-specific ParseError, got {other:?}"),
        }
    }
}

#[test]
fn ac3_descending_splices_prevent_multi_fence_offset_drift() {
    let source = "Before\n\
```ken\nfn choose (x : Bool) : Bool = match x { True |-> True; False |-> False }\n```\n\
Middle\n\
```ken ignore\nfn incomplete (f : Nat -> Nat) : Nat =\n```\n\
After\n";
    let formatted = format_ken_md(source).expect("multi-fence document formats");
    let extraction = extract_ken_md(&formatted).expect("formatted document re-extracts");

    assert_eq!(extraction.fences.len(), 2);
    assert_eq!(extraction.fences[0].role, KenMdFenceRole::Source);
    assert_eq!(extraction.fences[1].role, KenMdFenceRole::Ignore);
    assert!(formatted[extraction.fences[0].body_range.clone()].contains("True ↦ True"));
    assert!(formatted[extraction.fences[1].body_range.clone()].contains("Nat → Nat"));
    assert!(formatted.ends_with("```\nAfter\n"));
}

#[test]
fn ac4_prose_markers_and_non_ken_fences_are_byte_identical() {
    let source =
        "A long prose paragraph with ->, |->, and ```ken-looking text that is not a marker.\n\n\n  ```ken\nindented fence-looking prose stays prose\n  ```\n\
```text\nfn untouched (x : Nat) : Nat = x -> x\n```\n\n\
Between fences, preserve  every   byte.\n\
```ken\nfn choose (x : Bool) : Bool = match x { True |-> True; False |-> False }\n```\n\n\n\
```ken ignore\nfn unfinished (f : Nat -> Nat) : Nat =\n```\n\
Tail.\n";
    let formatted = format_ken_md(source).expect("adversarial Markdown formats");

    assert_eq!(non_body_bytes(&formatted), non_body_bytes(source));
    assert!(formatted.contains("  ```ken\nindented fence-looking prose stays prose"));
    assert!(formatted.contains("```text\nfn untouched (x : Nat) : Nat = x -> x\n```"));
}

#[test]
fn ac5_full_document_is_byte_idempotent_and_canonical_input_is_a_noop() {
    let source = "Heading\n```ken\nconst answer : Nat = (Zero)\n```\n";
    let once = format_ken_md(source).expect("formats once");
    assert_eq!(format_ken_md(&once).expect("formats twice"), once);

    let canonical = "Heading\n```ken\nconst answer : Nat = Zero\n```\n";
    assert_eq!(format_ken_md(canonical).unwrap(), canonical);
}

#[test]
fn ac5_empty_fences_are_first_pass_fixed_points_in_all_roles() {
    let source = "```ken\n```\n```ken ignore\n```\n```ken reject\n```\n```ken example\n```\n";
    assert_eq!(format_ken_md(source).unwrap(), source);
}

// Durable invariant: these fixtures observe the exact output, comment
// multiplicity, and fixed point for end-of-unit comments. They do not cover
// every source position or width; the corpus exercises other attachments.
#[test]
fn root_line_comment_survives_plain_formatting() {
    let source = "const a : Nat = Zero\n-- tail\n";
    check_unit("F1", source);
    assert_eq!(
        format_ken(source).unwrap(),
        "const a : Nat = Zero\n\n-- tail\n",
        "F1: exact output"
    );
}

#[test]
fn root_line_comment_survives_literate_formatting() {
    let source = "```ken\nconst a : Nat = Zero\n-- tail\n```\n";
    check_literate_unit("F2", source);
    assert_eq!(
        format_ken_md(source).unwrap(),
        "```ken\nconst a : Nat = Zero\n\n-- tail\n```\n",
        "F2: exact output"
    );
}

#[test]
fn comment_only_unit_is_retained_and_fixed() {
    let source = "-- only\n";
    check_unit("F3", source);
    assert_eq!(format_ken(source).unwrap(), source);
}

#[test]
fn root_doc_and_block_comments_survive_formatting() {
    for (label, comment) in [("F4 doc", "--- doc tail"), ("F4 block", "{- blk -}")] {
        let source = format!("const a : Nat = Zero\n{comment}\n");
        check_unit(label, &source);
        assert_eq!(
            format_ken(&source).unwrap(),
            format!("const a : Nat = Zero\n\n{comment}\n"),
            "{label}: exact output"
        );
    }
}

const CORPUS_PARTS: usize = 3;

#[derive(Clone, Copy, PartialEq, Eq)]
enum CorpusKind {
    PlainKen,
    Literate,
}

struct CorpusUnit {
    path: PathBuf,
    bytes: u64,
    kind: CorpusKind,
}

fn discover_formatter_corpus() -> Vec<CorpusUnit> {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut units = Vec::new();
    collect_sources(&repository.join("catalog"), true, &mut units);
    for root in ["examples/rosetta", "spec"] {
        let directory = repository.join(root);
        if directory.exists() {
            collect_sources(&directory, false, &mut units);
        }
    }
    units
}

fn collect_sources(directory: &Path, include_plain: bool, out: &mut Vec<CorpusUnit>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect_sources(&path, include_plain, out);
            continue;
        }
        let kind = if include_plain && path.extension().is_some_and(|ext| ext == "ken") {
            CorpusKind::PlainKen
        } else if path.to_string_lossy().ends_with(".ken.md") {
            CorpusKind::Literate
        } else {
            continue;
        };
        let bytes = fs::metadata(&path).unwrap().len();
        out.push(CorpusUnit { path, bytes, kind });
    }
}

fn partition_corpus(units: &[CorpusUnit]) -> [Vec<&CorpusUnit>; CORPUS_PARTS] {
    let mut order: Vec<_> = units.iter().collect();
    order.sort_unstable_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.path.cmp(&b.path)));
    let mut parts: [Vec<_>; CORPUS_PARTS] = std::array::from_fn(|_| Vec::new());
    let mut bytes = [0; CORPUS_PARTS];
    for unit in order {
        let part = (0..CORPUS_PARTS).min_by_key(|&i| (bytes[i], i)).unwrap();
        parts[part].push(unit);
        bytes[part] += unit.bytes;
    }
    parts
}

/// Promise class: durable invariant.
/// MEASURED: the partition of the discovered population contains each path
/// exactly once. CLAIMED: no discovered formatter unit is omitted or repeated
/// across parts. THE GAP: the part tests share this partitioner; this test
/// does not check the roots or whether a part runs its oracles on every unit.
#[test]
fn formatter_corpus_parts_cover_every_unit_exactly_once() {
    let units = discover_formatter_corpus();
    let expected: BTreeSet<_> = units.iter().map(|unit| &unit.path).collect();
    let mut seen = BTreeSet::new();
    for part in partition_corpus(&units) {
        for unit in part {
            assert!(
                seen.insert(&unit.path),
                "duplicate unit: {}",
                unit.path.display()
            );
        }
    }
    let missing: Vec<_> = expected.difference(&seen).collect();
    assert!(
        missing.is_empty(),
        "formatter corpus partition dropped units: {missing:?}"
    );
    assert_eq!(seen, expected);
    assert!(
        units
            .iter()
            .filter(|unit| unit.kind == CorpusKind::Literate)
            .any(|unit| {
                let source = fs::read_to_string(&unit.path).unwrap();
                extract_ken_md(&source)
                    .unwrap()
                    .fences
                    .iter()
                    .any(|fence| parse_lossless(&source[fence.body_range.clone()]).is_ok())
            }),
        "whole-corpus gate found no parseable literate fence bodies"
    );
}

// Durable invariant (all three parts). MEASURED: each assigned unit keeps its
// prose where applicable, comment multiset, parsed shape (or lowered shape),
// byte fixed point, and width bound. CLAIMED: corpus formatting preserves
// these properties. THE GAP: this covers the discovered corpus, not all Ken;
// the exactness test independently checks completeness of part membership.
fn check_formatter_corpus_part(part: usize) {
    let units = discover_formatter_corpus();
    for unit in &partition_corpus(&units)[part] {
        let source = fs::read_to_string(&unit.path).unwrap();
        let label = unit.path.display().to_string();
        match unit.kind {
            CorpusKind::PlainKen => check_unit(&label, &source),
            CorpusKind::Literate => check_literate_unit(&label, &source),
        }
    }
}

#[test]
fn formatter_corpus_is_prose_ast_idempotence_and_width_preserving_part_1_of_3() {
    check_formatter_corpus_part(0);
}

#[test]
fn formatter_corpus_is_prose_ast_idempotence_and_width_preserving_part_2_of_3() {
    check_formatter_corpus_part(1);
}

#[test]
fn formatter_corpus_is_prose_ast_idempotence_and_width_preserving_part_3_of_3() {
    check_formatter_corpus_part(2);
}

fn check_literate_unit(label: &str, source: &str) {
    let formatted = format_ken_md(source).unwrap_or_else(|error| panic!("{label}: {error:?}"));
    assert_eq!(
        non_body_bytes(&formatted),
        non_body_bytes(source),
        "{label}: prose or marker drift"
    );
    assert_eq!(
        format_ken_md(&formatted).unwrap(),
        formatted,
        "{label}: not byte-idempotent"
    );

    let before = extract_ken_md(source).unwrap();
    let after = extract_ken_md(&formatted).unwrap();
    assert_eq!(
        before.fences.len(),
        after.fences.len(),
        "{label}: fence count drift"
    );
    for (index, (original, canonical)) in before.fences.iter().zip(&after.fences).enumerate() {
        let label = format!("{label} fence {index}");
        assert_eq!(original.role, canonical.role, "{label}: fence role drift");
        let original_body = &source[original.body_range.clone()];
        if parse_lossless(original_body).is_ok() {
            let canonical_body = &formatted[canonical.body_range.clone()];
            // The shape check serves both former corpus oracles. The full
            // document fixed point also checks the second format of each body,
            // except where the literate formatter permits a token fallback.
            check_unit_shapes(&label, original_body, canonical_body);
            check_comment_texts(&label, original_body, canonical_body);
            if matches!(
                original.role,
                KenMdFenceRole::Ignore | KenMdFenceRole::Reject
            ) {
                let original_formatted = format_ken(original_body).unwrap_or_else(|error| {
                    panic!("{label}: parseable original failed to format: {error:?}")
                });
                if !original_body.is_empty() {
                    assert_eq!(
                        original_formatted, canonical_body,
                        "{label}: literate formatter differs from formatting the parseable original"
                    );
                }
                let reformatted = format_ken(canonical_body);
                let reformatted = reformatted.unwrap_or_else(|error| panic!("{label}: {error:?}"));
                assert_eq!(
                    reformatted, canonical_body,
                    "{label}: formatter is not byte-idempotent"
                );
            }
            check_unit_width(&label, canonical_body);
        }
    }
}

pub(super) fn check_unit(label: &str, source: &str) {
    let formatted = format_ken(source).unwrap_or_else(|error| panic!("{label}: {error:?}"));
    check_unit_shapes(label, source, &formatted);
    check_comment_texts(label, source, &formatted);
    assert_eq!(
        format_ken(&formatted).unwrap(),
        formatted,
        "{label}: formatter is not byte-idempotent"
    );
    check_unit_width(label, &formatted);
}

fn check_unit_shapes(label: &str, source: &str, formatted: &str) {
    parse_lossless(formatted).unwrap_or_else(|error| {
        panic!("{label}: formatted output does not parse: {error:?}\n{formatted}")
    });
    if ast_shape(source) != ast_shape(formatted) {
        assert_eq!(
            resolved_shape(source),
            resolved_shape(formatted),
            "{label}: lowered AST drift"
        );
    } else {
        assert_eq!(
            token_shape(source),
            token_shape(formatted),
            "{label}: token-stream drift"
        );
    }
}

fn comment_texts(source: &str) -> Vec<String> {
    let parsed = parse_lossless(source).expect("source must parse");
    let mut texts: Vec<_> = parsed
        .trivia()
        .iter()
        .filter(|trivia| {
            matches!(
                trivia.kind,
                TriviaKind::LineComment
                    | TriviaKind::DocLineComment
                    | TriviaKind::BlockComment
                    | TriviaKind::DocBlockComment
            )
        })
        .map(|trivia| {
            source[trivia.span.start..trivia.span.end]
                .trim_end_matches([' ', '\t'])
                .to_owned()
        })
        .collect();
    texts.sort_unstable();
    texts
}

fn check_comment_texts(label: &str, source: &str, formatted: &str) {
    let original = comment_texts(source);
    let canonical = comment_texts(formatted);
    if original != canonical {
        let mut counts = BTreeMap::<&str, isize>::new();
        for text in &original {
            *counts.entry(text).or_default() += 1;
        }
        for text in &canonical {
            *counts.entry(text).or_default() -= 1;
        }
        let missing: Vec<_> = counts.iter().filter(|(_, count)| **count > 0).collect();
        let added: Vec<_> = counts
            .iter()
            .filter(|(_, count)| **count < 0)
            .map(|(text, count)| (text, -count))
            .collect();
        panic!("{label}: comment texts differ: missing {missing:?}; added {added:?}");
    }
}

fn token_shape(source: &str) -> Vec<String> {
    parse_lossless(source)
        .expect("source must parse")
        .tokens()
        .iter()
        .map(|token| format!("{:?}", token.kind))
        .collect()
}

fn check_unit_width(label: &str, formatted: &str) {
    for (line_index, line) in formatted.lines().enumerate() {
        assert!(
            display_width(line) <= CANONICAL_WIDTH || indivisible_overflow(line),
            "{label}: breakable line {} is {} columns: {line}",
            line_index + 1,
            display_width(line)
        );
    }
}

fn indivisible_overflow(line: &str) -> bool {
    line.split_whitespace()
        .any(|word| display_width(word) > CANONICAL_WIDTH)
}
