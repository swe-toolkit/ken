//! Integration assertions relocated in-crate with the internal R layer.

mod acceptance;
#[cfg(all(test, feature = "catalog-unit-tests"))]
mod cat_kenfmt_corpus;
mod constrained_instance_elaboration;
mod ds1_empty_dec_acceptance;
mod effects;
mod formatter_corpus;
mod kenfmt_b3_layout;
mod kenfmt_b4_splicing;
mod kenfmt_let_layout;
mod lang_fixity_decl_surface;
mod lang_structural_result_elab;
mod lc_acceptance;
mod let4_multi_binding;
mod n4_program_admits;
