//! Native/interpreter parity for the checked-type guard on borrowed matches.
#![cfg(target_os = "linux")]

#[path = "support/borrowed_lane_parity.rs"]
mod borrowed_lane_parity;
use borrowed_lane_parity::parity;

#[test]
fn list_of_user_data_matches_interpreter() {
    parity(
        include_str!("fixtures/borrowed_lane_checked_type/b_probe.ken"),
        0,
        &[],
        &[],
    );
}

// Keep the borrowed ingress controls separate from the excluded-list cases:
// an implementation excluding every List still passes the latter cases.
#[test]
fn argv_list_bytes_keeps_borrowed_lane() {
    parity(
        include_str!("fixtures/borrowed_lane_checked_type/argv.ken"),
        0,
        &["ab", "xyz"],
        &[],
    );
}

#[test]
fn env_list_of_byte_pairs_keeps_borrowed_lane() {
    parity(
        include_str!("fixtures/borrowed_lane_checked_type/env.ken"),
        0,
        &[],
        &[("X", "abc")],
    );
}

#[test]
fn list_bool_non_tail_element_match_matches_interpreter() {
    parity(
        include_str!("fixtures/borrowed_lane_checked_type/ce1.ken"),
        12,
        &[],
        &[],
    );
}

#[test]
fn custom_list_non_tail_element_match_matches_interpreter() {
    parity(
        include_str!("fixtures/borrowed_lane_checked_type/data_l.ken"),
        12,
        &[],
        &[],
    );
}
