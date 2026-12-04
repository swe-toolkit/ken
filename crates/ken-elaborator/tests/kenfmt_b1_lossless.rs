//! WP B1 acceptance: lossless AST + token/trivia source representation.

use ken_elaborator::lossless::{parse_lossless, CommentPlacement, FormattableSource};

fn assert_round_trip(label: &str, source: &str) {
    let lossless = parse_lossless(source)
        .unwrap_or_else(|error| panic!("{label}: source must parse: {error:?}"));
    let rebuilt = lossless.reconstruct();
    assert_eq!(rebuilt.as_bytes(), source.as_bytes(), "{label}: byte drift");

    let reparsed = parse_lossless(&rebuilt)
        .unwrap_or_else(|error| panic!("{label}: rebuilt source must parse: {error:?}"));
    assert_eq!(
        format!("{:?}", lossless.typed_decls()),
        format!("{:?}", reparsed.typed_decls()),
        "{label}: reconstructed source changed the semantic AST"
    );
}

#[test]
fn leading_trailing_and_interstitial_comments_have_stable_unique_homes() {
    // Historical note (LANG-COMMENT-POPULATION-PARITY D6): `-- trailing`'s
    // same-line-after-a-declaration-with-a-following-declaration shape was
    // previously the sole discharge of LANG-TRIVIA-KIND-MAPPING-PIN's `Line`
    // arm -- a cross-file coupling that was a scope decision, not an
    // impossibility (`CommentKind` remains `pub(crate)`, so an integration
    // test still cannot name the arms or separate a within-class pair
    // behaviorally). Superseded by `comment_kind_mapping_tests`
    // (`src/lossless.rs`), which pins all four arms directly and in-crate;
    // this fixture carries no pin obligation and its shape is free to change.
    let source = "-- leading\n\
const a : Nat = Zero -- trailing\n\
const b : Nat = (\n\
  -- interstitial\n\
  Zero\n\
)\n";
    let lossless = parse_lossless(source).expect("focused ambiguity source must parse");
    assert_eq!(lossless.reconstruct(), source);

    let placements: Vec<_> = lossless
        .comment_attachments()
        .iter()
        .map(|attachment| {
            (
                &source[attachment.comment_span.start..attachment.comment_span.end],
                attachment.placement,
            )
        })
        .collect();
    assert_eq!(
        placements,
        vec![
            ("-- leading", CommentPlacement::Leading),
            ("-- trailing", CommentPlacement::Trailing),
            ("-- interstitial", CommentPlacement::Interstitial),
        ]
    );

    assert_eq!(
        lossless
            .comments_for_span(lossless.typed_decls()[0].span())
            .len(),
        1,
        "the own-line leading comment homes on the following declaration"
    );
    for attachment in lossless.comment_attachments() {
        assert_eq!(
            lossless.comments_for_span(&attachment.home_span).len(),
            1,
            "each focused comment has one span-keyed AST home"
        );
    }
}

#[test]
fn block_and_doc_comments_are_counted_for_attachment() {
    // LANG-COMMENT-POPULATION-PARITY D4/AC-1/AC-2 -- a fixture the pre-widen
    // `TriviaKind::LineComment`-only filter undercounted: one block comment,
    // one doc-line comment, neither a `LineComment`. This is the population
    // `catalog/`'s corpus walk cannot exercise, since no catalog source
    // contains a block or doc comment.
    assert_round_trip(
        "block-and-doc",
        "{- leading block -}\nconst a : Nat = Zero --- doc for b\nconst b : Nat = Zero\n",
    );
}

#[test]
fn public_consumer_depends_only_on_the_formattable_source_interface() {
    fn consume(source: &dyn FormattableSource) -> (usize, usize, String) {
        (
            source.typed_decls().len(),
            source.comment_attachments().len(),
            source.reconstruct(),
        )
    }

    let source = "const identity (x : Nat) : Nat = x -- kept\n";
    let lossless = parse_lossless(source).expect("source must parse");
    assert_eq!(consume(lossless.as_ref()), (1, 1, source.to_owned()));
}
