//! Native/interpreter parity for the checked-type guard on borrowed matches.
#![cfg(target_os = "linux")]

use std::fs;
use std::path::Path;
use std::process::{Command, Output};
use std::time::Instant;

const PROFILE: &str =
    include_str!("fixtures/rt_native_nested_inductive_recursion_trap/profile.json");
const CRC_STANDARD: &str = include_str!("fixtures/borrowed_lane_checked_type/crc32_standard.ken");

fn assert_exit(output: Output, expected: i32, lane: &str) {
    assert_eq!(
        output.status.code(),
        Some(expected),
        "{lane}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stdout.is_empty(), "{lane}: unexpected stdout");
}

fn parity(program: &str, expected: i32, args: &[&str], env: &[(&str, &str)]) {
    let started = Instant::now();
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    let source = dir.path().join("program.ken");
    let profile = dir.path().join("profile.json");
    let artifacts = dir.path().join("native");
    fs::write(&source, program).unwrap();
    fs::write(&profile, PROFILE).unwrap();
    fs::create_dir(&artifacts).unwrap();
    let ken = Path::new(env!("CARGO_BIN_EXE_ken"));
    let run = Command::new(ken)
        .arg("run")
        .arg(&source)
        .arg("--")
        .args(args)
        .env_clear()
        .envs(env.iter().copied())
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_exit(run, expected, "interpreter");
    let build = Command::new(ken)
        .arg("native-build")
        .arg(&source)
        .arg(&artifacts)
        .arg(&profile)
        .env_remove("RUST_MIN_STACK")
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "native-build: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    let native = Command::new(artifacts.join("ken-starter"))
        .args(args)
        .env_clear()
        .envs(env.iter().copied())
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_exit(native, expected, "linked native");
    eprintln!(
        "borrowed lane parity wall={:.3}s",
        started.elapsed().as_secs_f64()
    );
}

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
        include_str!("fixtures/borrowed_lane_checked_type/crc32_empty.ken"),
        0,
        &[],
        &[],
    );
}
