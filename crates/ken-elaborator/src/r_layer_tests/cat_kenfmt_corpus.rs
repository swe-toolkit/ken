//! The catalog half of the original formatter corpus on the full tree.

use super::formatter_corpus::{self, Lane};

/// Promise class: durable invariant.
/// MEASURED: the partition of the discovered population contains each path
/// exactly once. CLAIMED: no discovered formatter unit is omitted or repeated
/// across parts. THE GAP: the part tests share this partitioner; this test
/// does not check the roots or whether a part runs its oracles on every unit.
#[test]
fn formatter_corpus_parts_cover_every_unit_exactly_once() {
    formatter_corpus::check_exactness(Lane::Catalog);
}

// Durable invariant (all three parts). MEASURED: each assigned unit keeps its
// prose where applicable, comment multiset, parsed shape (or lowered shape),
// byte fixed point, and width bound. CLAIMED: corpus formatting preserves
// these properties. THE GAP: this covers the discovered corpus, not all Ken;
// the exactness test independently checks completeness of part membership.
#[test]
fn formatter_corpus_is_prose_ast_idempotence_and_width_preserving_part_1_of_3() {
    formatter_corpus::check_formatter_corpus_part(Lane::Catalog, 0);
}

#[test]
fn formatter_corpus_is_prose_ast_idempotence_and_width_preserving_part_2_of_3() {
    formatter_corpus::check_formatter_corpus_part(Lane::Catalog, 1);
}

#[test]
fn formatter_corpus_is_prose_ast_idempotence_and_width_preserving_part_3_of_3() {
    formatter_corpus::check_formatter_corpus_part(Lane::Catalog, 2);
}

#[test]
fn formatter_corpus_language_and_catalog_partition_the_original_population() {
    formatter_corpus::check_population_partition();
}
