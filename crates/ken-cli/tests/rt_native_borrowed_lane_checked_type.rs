//! Native/interpreter parity for the checked-type guard on borrowed matches.
#![cfg(target_os = "linux")]

#[path = "support/borrowed_lane_parity.rs"]
mod borrowed_lane_parity;
use borrowed_lane_parity::{parity, parity_runs, Run};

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

/// Runs without an environment.
fn runs<'a, const N: usize>(cases: [(&'a [&'a str], &'a str, i32); N]) -> [Run<'a>; N] {
    cases.map(|(args, stdout, exit)| Run {
        args,
        env: &[],
        stdout,
        exit,
    })
}

// The text programs digest the texts of a list into the exit code: of a list
// written in the program when there is no argument, else of the arguments
// decoded at run time. The expected codes were computed apart from Ken.
const TEXTS: &[&str] = &["", "ab", "\u{e9}", "\u{20ac}", "\u{1d11e}\u{e9}\u{20ac}z"];

#[test]
fn string_to_list_char_of_a_list_element_matches_interpreter() {
    parity_runs(
        include_str!("fixtures/borrowed_lane_checked_type/text_chars.ken"),
        &runs([(&[], "", 223), (TEXTS, "", 139)]),
    );
}

#[test]
fn bytes_encode_of_a_list_element_matches_interpreter() {
    parity_runs(
        include_str!("fixtures/borrowed_lane_checked_type/text_octets.ken"),
        &runs([(&[], "", 32), (TEXTS, "", 219)]),
    );
}

#[test]
fn joined_list_of_texts_matches_interpreter() {
    parity_runs(
        include_str!("fixtures/borrowed_lane_checked_type/text_join.ken"),
        &runs([(&[], "", 29), (TEXTS, "", 148)]),
    );
}

#[test]
fn text_in_a_listed_pair_matches_interpreter() {
    parity(
        include_str!("fixtures/borrowed_lane_checked_type/text_in_pair.ken"),
        13,
        &["a", "bc"],
        &[],
    );
}

#[test]
fn list_of_an_alias_of_string_matches_interpreter() {
    parity(
        include_str!("fixtures/borrowed_lane_checked_type/text_alias.ken"),
        10,
        &["a", "bc"],
        &[],
    );
}

// A `List UInt8` read before a host call: with an input lane, the code after
// the call was lowered into a dead block and the build stopped.
#[test]
fn first_octet_used_after_a_host_call_in_a_bracket_matches_interpreter() {
    parity_runs(
        include_str!("fixtures/borrowed_lane_checked_type/octet_first.ken"),
        &runs([(&["3"], "x", 0), (&["4"], "x", 20)]),
    );
}

/// The same with a character. `Char` is a refinement of `Int`, not a primitive.
///
/// SOURCE: spec 37 §2.3 (the `List Char` view of a string) and spec 45 §4 (both
/// lanes agree). Promise class: durable invariant; the statuses and the output
/// are read off the program. MEASURED: output and exit status in both lanes for
/// a digit that passes and one that does not. CLAIMED: a character read from a
/// list may be used after a host call in a bracket. GAP: one program shape.
#[test]
fn first_character_used_after_a_host_call_in_a_bracket_matches_interpreter() {
    parity_runs(
        include_str!("fixtures/borrowed_lane_checked_type/character_first.ken"),
        &runs([(&["3"], "x", 0), (&["4"], "x", 20)]),
    );
}

/// The element's type is a variable, so the match keeps its input lane. The arm
/// there hands the element on and must not read it.
///
/// SOURCE: spec 45 §4 (both lanes agree). Promise class: durable invariant; the
/// output is read off the program. MEASURED: output and exit status in both lanes
/// for two arguments. CLAIMED: a generic function over a list builds natively
/// although its input lane can read no element. GAP: the lane itself is not
/// observed; if lowering read the element there, the build would be refused.
#[test]
fn list_of_an_open_element_given_to_a_function_matches_interpreter() {
    parity_runs(
        include_str!("fixtures/borrowed_lane_checked_type/open_lane_list_function.ken"),
        &runs([(&["abc"], "cba", 0), (&["xyz"], "zyx", 0)]),
    );
}

/// As above, with the element given to a class method.
///
/// SOURCE, promise class, CLAIMED and GAP: as above. MEASURED: the same, for a
/// sum of octets that is met and one that is not.
#[test]
fn list_of_an_open_element_read_by_a_class_method_matches_interpreter() {
    parity_runs(
        include_str!("fixtures/borrowed_lane_checked_type/open_lane_class_method.ken"),
        &runs([(&["abc"], "yes", 0), (&["xyz"], "no", 0)]),
    );
}

#[test]
fn number_from_octets_used_after_a_host_call_in_a_bracket_matches_interpreter() {
    parity_runs(
        include_str!("fixtures/borrowed_lane_checked_type/octet_number.ken"),
        &runs([(&["03"], "x", 0), (&["04"], "x", 20), (&["-3"], "x", 20)]),
    );
}

#[test]
fn octets_matched_after_a_clock_read_in_a_bracket_match_interpreter() {
    parity_runs(
        include_str!("fixtures/borrowed_lane_checked_type/octet_after_clock.ken"),
        &runs([(&["a"], "", 0), (&["b"], "", 5)]),
    );
}
