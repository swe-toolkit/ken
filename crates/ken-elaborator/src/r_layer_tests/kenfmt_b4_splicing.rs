//! WP B4 — literate `.ken.md` canonicalization and byte-exact splicing.

use ken_elaborator::error::ElabError;
use ken_elaborator::format::canonicalize_lexed_tokens;
use ken_elaborator::layout::format_ken;
use ken_elaborator::{extract_ken_md, format_ken_md, KenMdFenceRole};

pub(super) use super::formatter_corpus::check_unit;
use super::formatter_corpus::{self, check_literate_unit, non_body_bytes, Lane};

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

/// Promise class: durable invariant.
/// MEASURED: the partition of the discovered population contains each path
/// exactly once. CLAIMED: no discovered formatter unit is omitted or repeated
/// across parts. THE GAP: the part tests share this partitioner; this test
/// does not check the roots or whether a part runs its oracles on every unit.
#[test]
fn formatter_corpus_parts_cover_every_unit_exactly_once() {
    formatter_corpus::check_exactness(Lane::Language);
}

// Durable invariant (all three parts). MEASURED: each assigned unit keeps its
// prose where applicable, comment multiset, parsed shape (or lowered shape),
// byte fixed point, and width bound. CLAIMED: corpus formatting preserves
// these properties. THE GAP: this covers the discovered corpus, not all Ken;
// the exactness test independently checks completeness of part membership.
#[test]
fn formatter_corpus_is_prose_ast_idempotence_and_width_preserving_part_1_of_3() {
    formatter_corpus::check_formatter_corpus_part(Lane::Language, 0);
}

#[test]
fn formatter_corpus_is_prose_ast_idempotence_and_width_preserving_part_2_of_3() {
    formatter_corpus::check_formatter_corpus_part(Lane::Language, 1);
}

#[test]
fn formatter_corpus_is_prose_ast_idempotence_and_width_preserving_part_3_of_3() {
    formatter_corpus::check_formatter_corpus_part(Lane::Language, 2);
}
