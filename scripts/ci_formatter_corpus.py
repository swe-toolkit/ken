"""Exact nextest identities of the optional formatter whole-corpus rows."""

# This is an allowlist of skips, not a substring or binary-wide exclusion.
# An additional test is scheduled by default, regardless of its name.
FORMATTER_CORPUS_TESTS = frozenset({
    ("ken-elaborator", "r_layer_tests::kenfmt_b4_splicing::formatter_corpus_is_prose_ast_idempotence_and_width_preserving_part_1_of_3"),
    ("ken-elaborator", "r_layer_tests::kenfmt_b4_splicing::formatter_corpus_is_prose_ast_idempotence_and_width_preserving_part_2_of_3"),
    ("ken-elaborator", "r_layer_tests::kenfmt_b4_splicing::formatter_corpus_is_prose_ast_idempotence_and_width_preserving_part_3_of_3"),
})

# Only present in the feature-on lib build; never use this to filter the
# default workspace inventory. The exactness and partition pins always run.
CATALOG_FORMATTER_CORPUS_TESTS = frozenset({
    ("ken-elaborator", "r_layer_tests::cat_kenfmt_corpus::formatter_corpus_is_prose_ast_idempotence_and_width_preserving_part_1_of_3"),
    ("ken-elaborator", "r_layer_tests::cat_kenfmt_corpus::formatter_corpus_is_prose_ast_idempotence_and_width_preserving_part_2_of_3"),
    ("ken-elaborator", "r_layer_tests::cat_kenfmt_corpus::formatter_corpus_is_prose_ast_idempotence_and_width_preserving_part_3_of_3"),
})
