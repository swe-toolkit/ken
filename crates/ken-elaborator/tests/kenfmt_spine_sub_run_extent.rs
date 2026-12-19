//! LANG-KENFMT-SPINE-SUB-RUN-EXTENT: a same-head spine is recognized at
//! the application's extent, not at the printer's slice boundary
//! (Architect rulings evt_501y993srfwbr and evt_2ty3jkpz1gvn5). A spine
//! with tokens before it (`x :`, `→`, `×`, `+`, `requires`) or after it
//! (`=`) in the same printed unit gets the spine layout that the same
//! type gets alone, and the tokens around it keep their place.
//!
//! The spine rule is spec `30-surface/31-lexical.md` (as landed at
//! 64ffcce40). The whole-slice rows are in `kenfmt_same_head_spine.rs`.

use ken_elaborator::layout::{format_ken, CANONICAL_WIDTH, INDENT_WIDTH};

/// `head (head (... (head leaf)))`, `depth` frames.
fn spine(head: &str, depth: usize, leaf: &str) -> String {
    format!(
        "{}{head} {leaf}{}",
        format!("{head} (").repeat(depth - 1),
        ")".repeat(depth - 1)
    )
}

/// The ruling's type: twelve `Option` frames over `Int`.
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

/// The class property, measured on the lines of one spine.
///
/// - The outermost frame is packed on the line of the tokens before it:
///   that line holds `lead` followed by the first two frames.
/// - Every later line of the spine starts at one column: the column where
///   `lead` starts, plus `INDENT_WIDTH`. That is the enclosing syntax's
///   indentation (the clause, binder, operand or let it continues), so no
///   frame is aligned to a frame's column in the middle of a line.
/// - The spine ends on the line holding its leaf, followed by `trailing`.
/// - No line exceeds the canonical width.
///
/// `head` and `leaf` name the spine (`Option`, `Int)`). The failing layout
/// leaves `lead head` alone on its line and puts the second frame below,
/// which the first clause refuses.
fn assert_spine_packed_after(output: &str, lead: &str, head: &str, leaf: &str, trailing: &str) {
    let lines: Vec<&str> = output.lines().collect();
    let packed = format!("{lead} {head} ({head} ({head}");
    let first = lines
        .iter()
        .position(|line| line.contains(&packed))
        .unwrap_or_else(|| panic!("no line packs `{packed}`:\n{output}"));
    let last = (first..lines.len())
        .find(|&index| lines[index].contains(leaf))
        .unwrap_or_else(|| panic!("no leaf `{leaf}` after line {first}:\n{output}"));
    assert!(last > first, "the spine must break for this row:\n{output}");
    let lead_at = lines[first].find(&packed).expect("found above");
    let column = lines[first][..lead_at].chars().count() + INDENT_WIDTH;
    for line in &lines[first + 1..=last] {
        assert_eq!(
            indent(line),
            column,
            "spine line `{line}` is not at the enclosing indentation:\n{output}"
        );
        assert!(
            line.trim_start().starts_with(&format!("({head}")),
            "spine line `{line}` does not start with a frame:\n{output}"
        );
    }
    let leaf_line = lines[last].trim_end();
    assert!(
        leaf_line.ends_with(&format!("){trailing}")),
        "`{trailing}` must follow the closing run on the leaf line `{leaf_line}`:\n{output}"
    );
    for line in &lines {
        assert!(
            line.chars().count() <= CANONICAL_WIDTH,
            "`{line}` exceeds {CANONICAL_WIDTH} columns"
        );
    }
}

// AC-1. Promise class: normative compatibility vector. The bytes are the
// Architect's pinned output (evt_501y993srfwbr), which matches the axiom
// control's clause lines byte for byte. MEASURED: these bytes. CLAIMED: a
// result type followed by `=` lays out as the same type alone. THE GAP:
// one depth; the class rows below vary the position.
#[test]
fn result_type_with_body_is_the_pinned_spine() {
    let source = format!("fn s (x : Int) : {} = s x\n", option_spine());
    let expected = concat!(
        "fn s\n",
        "      (x : Int)\n",
        "    : Option (Option (Option (Option (Option (Option (Option (Option (Option (Option (Option\n",
        "      (Option Int))))))))))) =\n",
        "  s x\n",
    );
    assert_eq!(formatted(&source), expected);
}

// AC-2 class rows. Promise class: durable invariant. Each row holds the
// spine property of `assert_spine_packed_after` in one position where the
// spine is not the whole printed slice. MEASURED: one input per position.
// CLAIMED: every such position gets the spine layout. THE GAP: positions
// not listed here; the sweep is in the handoff evidence.

/// Member 2: a const type, followed by `=`.
#[test]
fn const_type_with_body_packs_the_spine() {
    let output = formatted(&format!("const c : {} = c\n", option_spine()));
    assert_spine_packed_after(&output, ":", "Option", "Int)", " =");
}

/// Member 3: an arrow codomain; the operand slice starts at `→`.
#[test]
fn arrow_codomain_packs_the_spine() {
    let output = formatted(&format!(
        "fn a (x : Int) : Int → {} = a x\n",
        option_spine()
    ));
    assert_spine_packed_after(&output, "→", "Option", "Int)", " =");
}

/// Member 4: a binder type; the slice inside the parentheses starts at
/// `x :` (`consistent_token_slice`).
#[test]
fn binder_type_packs_the_spine() {
    let output = formatted(&format!("fn b (x : {}) : Int = 0\n", option_spine()));
    assert_spine_packed_after(&output, "(x :", "Option", "Int)", ")");
}

/// Member 5: a local let annotation.
#[test]
fn let_annotation_packs_the_spine() {
    let output = formatted(&format!(
        "fn l (x : Int) : Int = let y : {} = l x in x\n",
        option_spine()
    ));
    assert_spine_packed_after(&output, "let y :", "Option", "Int)", " =");
}

/// Member 6: a term spine as the right operand of an infix operator. The
/// `EBinOp` is printed from tokens (`print_span`), so this is the token
/// path (Architect evt_2ty3jkpz1gvn5).
#[test]
fn infix_operand_packs_the_spine() {
    let output = formatted(&format!(
        "fn p (x : Nat) : Nat = x + {}\n",
        spine("Suc", 20, "x")
    ));
    assert_spine_packed_after(&output, "x +", "Suc", "x)", "");
}

/// Swept: a `requires` clause.
#[test]
fn requires_clause_packs_the_spine() {
    let output = formatted(&format!(
        "fn r (x : Int) : Int requires {} = x\n",
        option_spine()
    ));
    assert_spine_packed_after(&output, "requires", "Option", "Int)", " =");
}

/// Swept: an `ensures` clause.
#[test]
fn ensures_clause_packs_the_spine() {
    let output = formatted(&format!(
        "fn r (x : Int) : Int ensures {} = x\n",
        option_spine()
    ));
    assert_spine_packed_after(&output, "ensures", "Option", "Int)", " =");
}

/// Swept: a dependent arrow binder in a result type.
#[test]
fn pi_binder_type_packs_the_spine() {
    let output = formatted(&format!(
        "fn q (x : Int) : (y : {}) → Int = q x\n",
        option_spine()
    ));
    assert_spine_packed_after(&output, "(y :", "Option", "Int)", ")");
}

/// Swept: a dependent pair, the spine as the first component's type.
#[test]
fn pair_first_component_type_packs_the_spine() {
    let output = formatted(&format!(
        "fn t (x : Int) : (y : {}) × Int = t x\n",
        option_spine()
    ));
    assert_spine_packed_after(&output, "(y :", "Option", "Int)", ")");
}

/// Swept: a dependent pair, the spine as the `×` operand.
#[test]
fn pair_second_component_packs_the_spine() {
    let output = formatted(&format!(
        "fn t (x : Int) : (y : Int) × {} = t x\n",
        option_spine()
    ));
    assert_spine_packed_after(&output, "×", "Option", "Int)", " =");
}

/// Swept: a dependent pair inside a binder, the spine as the `×` operand.
#[test]
fn pair_operand_in_a_binder_packs_the_spine() {
    let output = formatted(&format!(
        "fn t (x : (y : Int) × {}) : Int = 0\n",
        option_spine()
    ));
    assert_spine_packed_after(&output, "×", "Option", "Int)", ")");
}

/// Swept: a constructor field binder in a `data ... where` block.
#[test]
fn constructor_field_binder_packs_the_spine() {
    let output = formatted(&format!(
        "data D : Type where {{\n  MkD : (f : {}) → D\n}}\n",
        option_spine()
    ));
    assert_spine_packed_after(&output, "(f :", "Option", "Int)", ")");
}

/// Swept: a constructor field type as an arrow operand.
#[test]
fn constructor_arrow_operand_packs_the_spine() {
    let output = formatted(&format!(
        "data D : Type where {{\n  MkD : Int → {} → D\n}}\n",
        option_spine()
    ));
    assert_spine_packed_after(&output, "→", "Option", "Int)", "");
}

// AC-3 controls. Promise class: normative compatibility vector. These
// inputs conformed before the repair and must print the same bytes after
// it. The axiom bytes are the ruling's (evt_501y993srfwbr); the three AST
// argument controls are the ruling's (evt_2ty3jkpz1gvn5, shown for `f`;
// `Pair` and `add` differ only in the head); the two term spines are the
// base formatter's output at 6e91925e3. MEASURED: these bytes. CLAIMED:
// the repair changes no slice that is already a whole spine, and no AST
// application. THE GAP: one depth each.

#[test]
fn axiom_result_type_control_is_unchanged() {
    let source = format!("axiom ax : {}\n", option_spine());
    let expected = concat!(
        "axiom ax\n",
        "    : Option (Option (Option (Option (Option (Option (Option (Option (Option (Option (Option\n",
        "      (Option Int)))))))))))\n",
    );
    assert_eq!(formatted(&source), expected);
}

#[test]
fn term_spine_at_line_start_control_is_unchanged() {
    let source = format!("fn t (x : Nat) : Nat = {}\n", spine("Suc", 20, "x"));
    let expected = concat!(
        "fn t (x : Nat) : Nat =\n",
        "  Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc\n",
        "  (Suc x)))))))))))))))))))\n",
    );
    assert_eq!(formatted(&source), expected);
}

#[test]
fn parenthesized_term_spine_argument_control_is_unchanged() {
    let source = format!("fn u (x : Nat) : Nat = add x ({})\n", spine("Suc", 20, "x"));
    let expected = concat!(
        "fn u (x : Nat) : Nat =\n",
        "  add\n",
        "    x\n",
        "    (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc\n",
        "    (Suc (Suc x))))))))))))))))))))\n",
    );
    assert_eq!(formatted(&source), expected);
}

#[test]
fn ast_argument_spine_controls_are_unchanged() {
    for (name, head) in [("a", "f"), ("b", "Pair"), ("e", "add")] {
        let source = format!(
            "fn {name} (x : Nat) : Nat = {head} x ({})\n",
            spine("Suc", 18, "x")
        );
        let expected = format!(
            concat!(
                "fn {name} (x : Nat) : Nat =\n",
                "  {head}\n",
                "    x\n",
                "    (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc\n",
                "    x))))))))))))))))))\n",
            ),
            name = name,
            head = head,
        );
        assert_eq!(formatted(&source), expected, "{head} control");
    }
}
