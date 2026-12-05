//! Test-source census, run against the full (unprojected) test directory.

use ken_elaborator::parser::parse_decls;
use ken_elaborator::ElabError;
use std::path::Path;

#[path = "support/application_atom_if_census.rs"]
mod census;
use census::{has_argument_position_if, ken_fragments};

/// The phrase that identifies the ARGUMENT LOOP as the producer. No other
/// production emits it; the declaration parser's stray-token error enumerates
/// declaration keywords instead.
const ARGUMENT_LOOP_MARKER: &str = "not an application_atom";

// These known-answer literals also live in the language target, whose
// extractor control verifies the original continuation spelling.
const UNGROUPED_IF_ARG: &str = "const k : Nat = keep if c then a else b";

/// A fixture deliberately written ACROSS a `\`-continuation.
///
/// **The second physical line below carries no `"` at all.** A per-line
/// quote-parity extractor yields ZERO fragments for it, which is how a census
/// goes blind to exactly the shape it was built to find — `lang_surface_if.rs`
/// writes its fixtures this way, including the one this node exists because of.
/// This constant gives that blind spot a known answer inside the suite, so it
/// is caught here rather than rediscovered from a CI failure.
const CONTINUATION_LINE_FIXTURE: &str = "const first : Nat = Zero\n\
     const cont_arg : Nat = keep if c then a else b";

/// AC-INLINE-KEN-CENSUS. The fixture population includes Ken written inside
/// Rust test files, which a sweep keyed on `.ken` / `.ken.md` cannot reach.
///
/// Four such files were found by four separate CI failures on the previous
/// candidate and never by a census.
///
/// **The known answer is this suite's own `UNGROUPED_IF_ARG`, deliberately.**
/// The first version of this control keyed on `lang_surface_if.rs` "because it
/// contains an `if` in application-argument position" — and the same commit
/// that shipped the control MIGRATED that `if` to the grouped form, so the
/// control went on passing on legal leading-position `if`s and on one Rust
/// `match` guard. **A known answer that the node's own fix can migrate away is
/// not a known answer.** Worse, tightening the predicate correctly would have
/// REDDENED it, so it was wired to fail on its own improvement.
/// `UNGROUPED_IF_ARG` carries an argument-position `if` for exactly as long as
/// this node exists and no fix of this node can remove it.
#[test]
fn ac_inline_ken_census_reaches_rust_test_sources() {
    let tests_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut sites: Vec<(String, usize, String)> = Vec::new();

    for entry in std::fs::read_dir(&tests_dir).expect("tests dir").flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        // Test the KEN inside the string literals, not the Rust line. The Rust
        // syntax around it (`:`, `"`, `=`) is what let a Rust `match` guard
        // satisfy an earlier version.
        for fragment in ken_fragments(&text) {
            if has_argument_position_if(&fragment) {
                sites.push((name.clone(), 0, fragment));
            }
        }
    }

    // The control is on the matching LINE, not the filename: the occurrence is
    // the evidence, and a file can stop carrying one without anything failing.
    assert!(
        sites
            .iter()
            .any(|(_, _, frag)| frag.contains(UNGROUPED_IF_ARG)),
        "KNOWN-ANSWER CONTROL FAILED: the census must return the line carrying \
         UNGROUPED_IF_ARG. A census that misses a member it is guaranteed to \
         contain is blind, and its zero is not a measurement. Found: {sites:?}"
    );
}

/// No false negative anywhere in the test corpus — the sweep, not the table.
///
/// The table above is fragments I thought of. This walks every Ken fragment in
/// every `tests/*.rs` file and holds the same one-directional standard against
/// the population that actually exists. QA's point that a sweep must cover
/// EXISTING fixtures and not just new ones is what this discharges.
#[test]
fn no_false_negative_across_the_test_corpus() {
    let tests_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut checked = 0usize;
    let mut misses: Vec<String> = Vec::new();
    let mut reached_a_continuation_line = false;

    for entry in std::fs::read_dir(&tests_dir).expect("tests dir").flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        for fragment in ken_fragments(&text) {
            if fragment == CONTINUATION_LINE_FIXTURE {
                reached_a_continuation_line = true;
            }
            let rejected_from_loop = match parse_decls(&fragment) {
                Err(ElabError::ParseError { msg, .. }) => msg.contains(ARGUMENT_LOOP_MARKER),
                _ => false,
            };
            if rejected_from_loop {
                checked += 1;
                if !has_argument_position_if(&fragment) {
                    misses.push(format!("{}: {fragment}", path.display()));
                }
            }
        }
    }

    assert!(
        misses.is_empty(),
        "FALSE NEGATIVES in the corpus: {misses:#?}"
    );
    // Positive control: a sweep that examined nothing proves nothing.
    assert!(
        checked > 0,
        "the sweep found NO forbidden-shape fragment anywhere, so it cannot have \
         demonstrated the absence of misses — the instrument did not reach"
    );
    // REACH control on THIS sweep's own extraction, not on `ken_fragments` in
    // isolation. Measured: reverting only the sweep's extraction to per-line
    // quote parity left every test green, because the extractor's own control
    // calls `ken_fragments` directly and never learns what the sweep used.
    assert!(
        reached_a_continuation_line,
        "the sweep never yielded a `\\`-continuation fragment, so its zero \
         misses is a statement about what it looked at, not about the corpus"
    );
}
