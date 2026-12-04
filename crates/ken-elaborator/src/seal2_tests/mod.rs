//! SEAL-2 producer-closure assertions, colocated with private `ElabEnv` fields.

mod adversary_repros;
#[cfg_attr(not(feature = "catalog-unit-tests"), allow(dead_code))]
mod catalog;
mod producer_closure;
mod support;
