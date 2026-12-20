//! LANG-KENFMT-SPINE-BINDER-ARROW-CHAIN: a broken arrow chain in a binder
//! type keeps one domain per line when one of its domains is a same-head
//! spine. Spec `30-surface/31-lexical.md` 257-258: "In a broken arrow or
//! dependent-pair chain, each domain occupies one line and each
//! continuation line begins with the arrow". The spine still packs as
//! LANG-KENFMT-SPINE-SUB-RUN-EXTENT made it pack
//! (`kenfmt_spine_sub_run_extent.rs`).
//!
//! The repair is the Architect's ruling on this WP: inside
//! `sub_run_spine_slice`, a depth-0 `→` after the first token makes the
//! arrow chain the outer break structure, and each domain is printed on
//! its own.

use ken_elaborator::layout::{format_ken, CANONICAL_WIDTH};

/// `head (head (... (head leaf)))`, `depth` frames.
fn spine(head: &str, depth: usize, leaf: &str) -> String {
    format!(
        "{}{head} {leaf}{}",
        format!("{head} (").repeat(depth - 1),
        ")".repeat(depth - 1)
    )
}

/// The frame's S: twelve `Option` frames over `Int` (Architect ruling
/// evt_501y993srfwbr).
fn option_spine() -> String {
    spine("Option", 12, "Int")
}

fn formatted(source: &str) -> String {
    let output = format_ken(source).expect("fixture must format");
    assert_eq!(format_ken(&output).unwrap(), output, "not a fixed point");
    output
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The 257-258 property over one broken chain of `arrows` top-level
/// arrows, for inputs whose only `→` tokens are those arrows:
///
/// - every `→` in the output begins its line, so no two domains share a
///   line (the failing layout leaves `→ Int → Bool` or `Int → Bool →` on
///   one line, which puts a `→` mid-line);
/// - there are exactly `arrows` of them, so the chain did not lose or gain
///   an arrow;
/// - all continuation lines start at one column;
/// - no line exceeds the canonical width.
fn assert_one_domain_per_line(output: &str, arrows: usize) {
    let lines: Vec<&str> = output.lines().collect();
    let arrow_lines: Vec<&&str> = lines.iter().filter(|line| line.contains('→')).collect();
    assert_eq!(
        arrow_lines.len(),
        arrows,
        "expected {arrows} arrow lines:\n{output}"
    );
    for line in &arrow_lines {
        assert_eq!(
            line.matches('→').count(),
            1,
            "two domains share the line `{line}`:\n{output}"
        );
        assert!(
            line.trim_start().starts_with('→'),
            "continuation line `{line}` does not begin with the arrow:\n{output}"
        );
    }
    let column = indent(arrow_lines[0]);
    for line in &arrow_lines {
        assert_eq!(
            indent(line),
            column,
            "arrow line `{line}` is not at the chain's column:\n{output}"
        );
    }
    for line in &lines {
        assert!(
            line.chars().count() <= CANONICAL_WIDTH,
            "`{line}` exceeds {CANONICAL_WIDTH} columns"
        );
    }
}

// AC-1. Promise class: normative compatibility vector. The bytes are the
// Architect's measured output for the frame's two repro inputs. They
// follow the existing controls for spine placement: a spine in the first
// domain continues at the arrows' column (as `axiom ax2 : S → Int → Bool`
// does), and a spine in a later domain continues at its `→` line + 2 (as
// `axiom ax : Int → Bool → S` does). MEASURED: these bytes, and that each
// is a fixed point. CLAIMED: a binder chain holding a spine breaks one
// domain per line. THE GAP: two positions of the spine; the class rows
// below add a middle domain and an application domain.

#[test]
fn spine_in_first_binder_domain_is_the_pinned_chain() {
    let source = format!("fn b2 (f : {} → Int → Bool) : Int = 0\n", option_spine());
    let expected = concat!(
        "fn b2\n",
        "      (f : Option (Option (Option (Option (Option (Option (Option (Option (Option (Option\n",
        "        (Option (Option Int)))))))))))\n",
        "        → Int\n",
        "        → Bool)\n",
        "    : Int =\n",
        "  0\n",
    );
    assert_eq!(formatted(&source), expected);
}

#[test]
fn spine_in_last_binder_domain_is_the_pinned_chain() {
    let source = format!("fn b (f : Int → Bool → {}) : Int = 0\n", option_spine());
    let expected = concat!(
        "fn b\n",
        "      (f : Int\n",
        "        → Bool\n",
        "        → Option (Option (Option (Option (Option (Option (Option (Option (Option (Option (Option\n",
        "          (Option Int))))))))))))\n",
        "    : Int =\n",
        "  0\n",
    );
    assert_eq!(formatted(&source), expected);
}

// Class rows. Promise class: durable invariant. Each row holds the 257-258
// property of `assert_one_domain_per_line` for a spine in a position the
// AC-1 pins do not cover. MEASURED: one input per position. CLAIMED: any
// binder chain holding a spine breaks one domain per line. THE GAP:
// positions not listed; dependent-pair chains in a binder are not rows.

/// A spine in a middle domain.
#[test]
fn spine_in_middle_binder_domain_breaks_one_domain_per_line() {
    let output = formatted(&format!(
        "fn m (f : Int → {} → Bool) : Int = 0\n",
        option_spine()
    ));
    assert_one_domain_per_line(&output, 2);
}

/// A non-spine application domain before the spine: its own atoms stay
/// together on its line (`List Pad`), which a chain-wide consistent group
/// would have split.
#[test]
fn application_domain_before_spine_stays_on_its_line() {
    let output = formatted(&format!(
        "fn n (f : List Pad → {} → Nat) : Int = 0\n",
        option_spine()
    ));
    assert_one_domain_per_line(&output, 2);
    assert!(
        output
            .lines()
            .any(|line| line.trim_end().ends_with("(f : List Pad")),
        "`List Pad` must stay together on the binder line:\n{output}"
    );
}

/// A chain with the spine in two domains.
#[test]
fn spines_in_two_binder_domains_break_one_domain_per_line() {
    let output = formatted(&format!(
        "fn w (f : {} → Int → {}) : Int = 0\n",
        option_spine(),
        option_spine()
    ));
    assert_one_domain_per_line(&output, 2);
}

// AC-2 differential. Promise class: normative compatibility vector. These
// inputs conformed at the WP base 7c4799104 and must print the same bytes
// after the repair; the expected bytes are the base formatter's output,
// confirmed by running this binary with the repair reverted. MEASURED:
// these bytes. CLAIMED: the repair moves no layout outside binder arrow
// chains holding a spine. THE GAP: one input per control.

/// A binder chain with no spine, padded past the width.
#[test]
fn binder_chain_without_spine_is_unchanged() {
    let pad = "PaddingTypeWithAVeryLongName";
    let source = format!("fn p (f : {pad} → {pad} → {pad} → Nat) : Int = 0\n");
    let expected = concat!(
        "fn p\n",
        "      (f : PaddingTypeWithAVeryLongName\n",
        "        → PaddingTypeWithAVeryLongName\n",
        "        → PaddingTypeWithAVeryLongName\n",
        "        → Nat)\n",
        "    : Int =\n",
        "  0\n",
    );
    assert_eq!(formatted(&source), expected);
}

#[test]
fn axiom_chain_control_is_unchanged() {
    let source = format!("axiom ax : Int → Bool → {}\n", option_spine());
    let expected = concat!(
        "axiom ax\n",
        "    : Int\n",
        "      → Bool\n",
        "      → Option (Option (Option (Option (Option (Option (Option (Option (Option (Option (Option\n",
        "        (Option Int)))))))))))\n",
    );
    assert_eq!(formatted(&source), expected);
}

#[test]
fn result_type_chain_control_is_unchanged() {
    let source = format!("fn r (x : Int) : Int → Bool → {} = r x\n", option_spine());
    let expected = concat!(
        "fn r\n",
        "      (x : Int)\n",
        "    : Int\n",
        "      → Bool\n",
        "      → Option (Option (Option (Option (Option (Option (Option (Option (Option (Option (Option\n",
        "        (Option Int))))))))))) =\n",
        "  r x\n",
    );
    assert_eq!(formatted(&source), expected);
}

#[test]
fn constructor_chain_control_is_unchanged() {
    let source = format!(
        "data D : Type where {{\n  MkD : Int → Bool → {} → Nat → D\n}}\n",
        option_spine()
    );
    let expected = concat!(
        "data D : Type where {\n",
        "  MkD :\n",
        "    Int\n",
        "    → Bool\n",
        "    → Option (Option (Option (Option (Option (Option (Option (Option (Option (Option (Option\n",
        "      (Option Int)))))))))))\n",
        "    → Nat\n",
        "    → D\n",
        "}\n",
    );
    assert_eq!(formatted(&source), expected);
}
