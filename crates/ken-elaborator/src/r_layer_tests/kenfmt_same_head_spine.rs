//! LANG-KENFMT-SAME-HEAD-SPINE-LAYOUT width rows, run through the formatter
//! corpus's own checks (`check_unit`: shape, comments, fixed point and
//! `check_unit_width`). The layout rows are in
//! `tests/kenfmt_same_head_spine.rs`.

use super::formatter_corpus::check_unit;

fn suc_chain(depth: usize) -> String {
    format!("{}Zero{}", "(Suc ".repeat(depth), ")".repeat(depth))
}

/// A `Cons Word32 (MkWord32 ...) (... (Nil Word32))` chain of `entries`
/// frames, the shape of the SHA-256 round-constant table.
fn word32_table(entries: u32) -> String {
    let mut chain = String::from("(Nil Word32)");
    for index in (0..entries).rev() {
        let value = index.wrapping_mul(0x9e37_79b9);
        let bools: Vec<&str> = (0..32)
            .rev()
            .map(|bit| {
                if value >> bit & 1 == 1 {
                    "True"
                } else {
                    "False"
                }
            })
            .collect();
        chain = format!("(Cons Word32 (MkWord32 {}) {chain})", bools.join(" "));
    }
    chain
}

/// Promise class: durable invariant. MEASURED: the unchanged corpus checks
/// pass on 64-deep `Suc` chains in a signature type and in a term, and on a
/// 64-entry `Cons Word32 (MkWord32 ...)` table. CLAIMED: constructor spines
/// of any depth fit the canonical width. THE GAP: the per-level layout these
/// replace exceeds 96 columns at this depth, so the row reddens if a
/// spine's tail is nested again; it does not bound a frame whose own
/// arguments are wider than the width.
#[test]
fn same_head_spines_of_depth_64_pass_the_corpus_width_check() {
    let source = format!(
        "theorem deep (xs : List Octet) : Equal Nat (length Octet (blocks xs)) {chain} =\n  Refl\n\nconst deep_term : Nat =\n  add (length Octet xs) {chain}\n\nconst round_constants : List Word32 =\n  {table}\n",
        chain = suc_chain(64),
        table = word32_table(64),
    );
    check_unit("depth-64 spines", &source);
}
