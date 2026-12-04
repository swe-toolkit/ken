"""Default workspace test lanes; keep the existing global shard numbering."""

SHARD_LANES = {
    "language": tuple(range(7)),
    "catalog": tuple(range(7, 13)),
}


# These original lib tests need crate-private registry observations. They
# compile in either tree, but their catalog oracles run only on full shards.
CATALOG_PRIVATE_LIB_TESTS = frozenset({
    "r_layer_tests::cat_bool_pub_export::primitive_class_owner_instances_are_canonical_across_isolated_consumers",
    "r_layer_tests::cat_bytes_keys_closeout::bytes_keys_direct_lawfulclasses_provider_is_exact",
    "r_layer_tests::cat_bytes_keys_closeout::bytes_keys_owned_inventory_is_empty_and_standalone",
    "r_layer_tests::cat_effectful_classes_import::effectful_classes_local_dictionary_inventory_is_exact",
    "r_layer_tests::cat_effectful_classes_pub_export::effectful_classes_publication_preserves_class_and_instance_owners",
    "r_layer_tests::cat_lawful_functors_pub_export::lawful_functors_bool_algebra_uses_only_lawfulclasses_canonical_family",
    "r_layer_tests::cat_lawful_functors_pub_export::lawful_functors_list_instance_selects_derived_map_and_both_laws",
    "r_layer_tests::cat_lawful_functors_pub_export::lawful_functors_selective_consumer_retains_provider_identity_and_trust",
    "r_layer_tests::cat_ord_nat_canonical_owner::order_facade_carries_relation_and_dictionary_identities",
    "r_layer_tests::cat_ord_nat_canonical_owner::ownership_move_preserves_trust_posture_and_behavior",
    "r_layer_tests::cat_ord_nat_canonical_owner::registry_has_one_lawful_classes_owned_ord_nat_dictionary",
    "r_layer_tests::cat_order_pub_export::selective_consumer_preserves_local_and_reexported_provider_identities",
    "r_layer_tests::cat_priority_queue_acceptance::bounded_4216_traces_down_order_match_independent_literal_multisets",
    "r_layer_tests::cat_priority_queue_acceptance::bounded_4216_traces_up_order_match_independent_literal_multisets",
    "r_layer_tests::cat_priority_queue_acceptance::empty_singleton_duplicates_and_pop_persistence_match_seed",
    "r_layer_tests::cat_priority_queue_acceptance::entries_ties_self_merge_count_vectors_and_persistence_match_seed",
    "r_layer_tests::cat_priority_queue_acceptance::kernel_checked_program_structure_derives_right_spine_costs",
    "r_layer_tests::cat_priority_queue_acceptance::public_client_constructs_peeks_merges_and_drains_exact_exports",
    "r_layer_tests::cat_priority_queue_acceptance::recursive_leftist_validity_and_isolated_malformed_fixtures",
    "r_layer_tests::cat_priority_queue_acceptance::two_lawful_orders_equal_function_interop_and_opposite_type_refusal",
    "r_layer_tests::cat_tier_d_cursor_import::diagnostics_core_loader_visible_inventory_is_exact",
    "r_layer_tests::cat_tier_d_cursor_import::diagnostics_core_publication_is_visibility_only",
    "r_layer_tests::cat_tier_d_cursor_import::formatting_doc_imports_are_canonical_and_visibility_only",
    "r_layer_tests::cat_tier_d_cursor_import::formatting_doc_loader_visible_inventory_is_exact",
    "r_layer_tests::cat_tier_d_cursor_import::parsing_cursor_imports_are_canonical_and_visibility_only",
    "r_layer_tests::cat_tier_d_cursor_import::parsing_cursor_loader_visible_inventory_is_exact",
    "r_layer_tests::cat_tier_d_decoder_import::decoder_alt_zero_progress_keeps_failure_instead_of_fallback",
    "r_layer_tests::cat_tier_d_decoder_import::decoder_preservation_laws_elaborate_for_parsing_source_and_span_client",
    "r_layer_tests::cat_tier_d_decoder_import::parsing_decoder_imports_exact_canonical_cursor_surface",
    "r_layer_tests::cat_tier_d_decoder_import::parsing_decoder_loader_visible_inventory_is_exact",
    "r_layer_tests::cat_tier_d_decoder_import::parsing_decoder_unconsumed_siblings_remain_private",
    "r_layer_tests::cat_tier_d_parsing_group_import::parsing_module_implementation_siblings_remain_private",
    "r_layer_tests::cat_tier_d_parsing_group_import::parsing_module_loader_visible_inventory_is_exact_and_coherent",
    "r_layer_tests::cat_tier_d_parsing_group_import::parsing_module_provider_closure_is_exact_and_sibling_disjoint",
    "r_layer_tests::cat_tier_d_parsing_group_import::parsing_numeric_implementation_siblings_remain_private",
    "r_layer_tests::cat_tier_d_parsing_group_import::parsing_numeric_loader_visible_inventory_is_exact",
    "r_layer_tests::cat_tier_d_parsing_group_import::parsing_numeric_provider_closure_is_exact_and_sibling_disjoint",
    "r_layer_tests::cat_tier_d_parsing_group_import::process_arguments_implementation_helper_remains_private",
    "r_layer_tests::cat_tier_d_parsing_group_import::process_arguments_loader_visible_inventory_is_exact_and_coherent",
    "r_layer_tests::cat_tier_d_parsing_group_import::process_arguments_provider_closure_is_exact_and_sibling_disjoint",
    "r_layer_tests::cat_tier_d_posix_import::filesystem_path_posix_imports_are_exact_canonical_and_internals_private",
    "r_layer_tests::cat_tier_d_posix_import::filesystem_path_posix_loader_visible_inventory_is_exact_and_usable",
    "r_layer_tests::cat_tier_d_process_environment_import::process_environment_checked_provider_ledger_is_empty",
    "r_layer_tests::cat_tier_d_process_environment_import::process_environment_loader_visible_surface_is_exact_and_usable",
    "r_layer_tests::cat_tier_d_process_environment_import::process_environment_publication_is_visibility_only",
    "r_layer_tests::cat_tier_d_render_import::diagnostics_render_imports_are_exact_canonical_and_helpers_private",
    "r_layer_tests::cat_tier_d_render_import::diagnostics_render_loader_visible_inventory_is_exact_and_usable",
    "r_layer_tests::cat_tier_e_argparse_import::argparse_checked_laws_retain_real_parser_and_distinct_endpoints",
    "r_layer_tests::cat_tier_e_argparse_import::argparse_checked_provider_and_schema_closure_is_exact",
    "r_layer_tests::cat_tier_e_argparse_import::argparse_help_order_law_is_usable_for_nonempty_specs",
    "r_layer_tests::cat_tier_e_argparse_import::argparse_loader_visible_inventory_is_exact",
    "r_layer_tests::cat_tier_e_argparse_import::argparse_publication_is_visibility_only",
    "r_layer_tests::cat_tier_e_decoder_import::decoder_checked_provider_and_schema_closure_is_exact",
    "r_layer_tests::cat_tier_e_decoder_import::decoder_loader_visible_inventory_is_exact_and_usable",
    "r_layer_tests::cat_tier_e_decoder_import::decoder_private_helpers_reject_external_imports",
    "r_layer_tests::cat_tier_e_decoder_import::decoder_selective_import_ledger_is_exact",
    "r_layer_tests::cat_tier_e_json_import::json_checked_provider_identity_closure_is_exact",
    "r_layer_tests::cat_tier_e_json_import::json_loader_visible_inventory_is_exact",
    "r_layer_tests::cat_tier_e_json_import::json_publication_is_visibility_only",
    "r_layer_tests::cat_tier_e_schema_import::schema_checked_provider_identity_closure_is_exact",
    "r_layer_tests::cat_tier_e_schema_import::schema_issue_sequence_law_has_a_two_rejection_client",
    "r_layer_tests::cat_tier_e_schema_import::schema_loader_visible_inventory_is_exact",
    "r_layer_tests::cat_tier_e_schema_import::schema_publication_is_visibility_only",
    "r_layer_tests::cc6b_path_posix_acceptance::package_roots_loads_and_adds_zero_trust",
    "r_layer_tests::lang_mod_catalog_evidence_frontier::catalog_evidence_frontier_is_closed_and_honest_part_1_of_4",
    "r_layer_tests::lang_mod_catalog_evidence_frontier::catalog_evidence_frontier_is_closed_and_honest_part_2_of_4",
    "r_layer_tests::lang_mod_catalog_evidence_frontier::catalog_evidence_frontier_is_closed_and_honest_part_3_of_4",
    "r_layer_tests::lang_mod_catalog_evidence_frontier::catalog_evidence_frontier_is_closed_and_honest_part_4_of_4",
    "r_layer_tests::lang_mod_catalog_evidence_frontier::console_home_grants_and_char_literal_dependency_are_explained",
    "r_layer_tests::lang_mod_catalog_evidence_frontier::facade_exported_length_is_directly_import_explained",
    "r_layer_tests::lang_mod_catalog_evidence_frontier::minimisation_indirect_length_is_not_a_source_prerequisite",
    "r_layer_tests::lang_mod_catalog_evidence_frontier::missing_direct_import_edge_keeps_provider_identity_a_prerequisite",
    "r_layer_tests::lang_mod_catalog_evidence_frontier::successful_empty_facade_has_exact_interface_identity_evidence",
    "r_layer_tests::lang_mod_catalog_evidence_frontier::system_error_file_operation_is_floor_not_home_granted",
    "r_layer_tests::lang_mod_catalog_evidence_frontier::written_file_operation_resolves_from_the_scoped_floor",
    "r_layer_tests::lang_mod_catalog_evidence_frontier::written_lowercase_name_is_not_hidden_by_imported_closure",
})
CATALOG_PRIVATE_IDS = frozenset(
    ("ken-elaborator", name) for name in CATALOG_PRIVATE_LIB_TESTS
)


def binary_lane(binary_name):
    return "catalog" if binary_name.startswith("cat_") else "language"


def test_lane(binary_name, identity):
    if identity in CATALOG_PRIVATE_IDS:
        return "catalog"
    return binary_lane(binary_name)
