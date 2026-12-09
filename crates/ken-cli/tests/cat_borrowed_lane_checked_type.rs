//! Native/interpreter parity for borrowed matches using catalog CRC32.
#![cfg(target_os = "linux")]

#[path = "support/borrowed_lane_parity.rs"]
mod borrowed_lane_parity;
use borrowed_lane_parity::parity;

const CRC_STANDARD: &str =
    include_str!("fixtures/cat_borrowed_lane_checked_type/crc32_standard.ken");

#[test]
fn crc32_standard_matches_interpreter() {
    parity(CRC_STANDARD, 12, &[], &[]);
}

#[test]
fn crc32_off_by_one_matches_interpreter() {
    parity(
        &CRC_STANDARD.replace("3421780262", "3421780263"),
        11,
        &[],
        &[],
    );
}

#[test]
fn crc32_empty_matches_interpreter() {
    parity(
        include_str!("fixtures/cat_borrowed_lane_checked_type/crc32_empty.ken"),
        0,
        &[],
        &[],
    );
}
