//! LANG-RESOLVE-ELAB-NESTING-DEPTH AC-1: the resolver resolves a source
//! nested 65536 deep, and drops what it produced, on a thread with the
//! standard library's default stack.

use std::process::Command;
use std::time::{Duration, Instant};

use super::*;
use crate::parser::{parse_decls, parse_expr};

/// The nesting depth of every row, as AC-1 states it.
const DEPTH: usize = 65536;
/// The stack of the thread each row runs on: the standard library's default
/// for a spawned thread. A walk that keeps a native frame per level of
/// nesting overflows it at a depth of a few hundred (AC-0 measured 147 to
/// 1053), so 65536 completes only if every walk the row reaches is iterative.
/// The size is fixed here, and the row runs in a child without
/// `RUST_MIN_STACK`, so the outcome is a property of the walks and not of the
/// stack the test harness happened to be given.
const STACK_BYTES: usize = 2 * 1024 * 1024;
const CHILD: &str = "KEN_RESOLVE_DEPTH_CHILD";

/// Run `row` on a thread of `STACK_BYTES`, in a child process without
/// `RUST_MIN_STACK`. An overflow aborts the child, and the parent reports it
/// with the child's own message, which names the row's thread.
fn on_the_stated_stack(name: &str, row: fn()) {
    if std::env::var_os(CHILD).is_some() {
        std::thread::Builder::new()
            .name(name.to_owned())
            .stack_size(STACK_BYTES)
            .spawn(row)
            .expect("spawn the stated-stack thread")
            .join()
            .expect("the row's own assertions hold");
        return;
    }
    let (_, module) = module_path!()
        .split_once("::")
        .expect("a module of this crate");
    let output = Command::new(std::env::current_exe().expect("test executable path"))
        .args([&format!("{module}::{name}"), "--exact"])
        .env(CHILD, "1")
        .env_remove("RUST_MIN_STACK")
        .output()
        .expect("the child must start");
    assert!(
        output.status.success() && String::from_utf8_lossy(&output.stdout).contains("1 passed"),
        "{name}: {}\n{}{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

/// `open` repeated `DEPTH` times, then `leaf`, then `close` repeated.
fn nest(open: &str, leaf: &str, close: &str) -> String {
    format!("{}{leaf}{}", open.repeat(DEPTH), close.repeat(DEPTH))
}

/// Parse, resolve and drop an expression on the current thread.
fn resolves_expr(source: String) {
    let expr = parse_expr(&source).expect("the row's source parses");
    let resolved = resolve_expr_standalone(&expr).expect("the row's source resolves");
    drop(resolved);
    drop(expr);
}

/// Parse, resolve and drop a declaration list on the current thread.
fn resolves_decls(source: String) {
    let decls = parse_decls(&source).expect("the row's source parses");
    let resolved = resolve_decls(&decls).expect("the row's source resolves");
    assert_eq!(resolved.len(), decls.len());
    drop(resolved);
    drop(decls);
}

/// A parameter type nested `DEPTH` deep.
fn param_type(open: &str, leaf: &str, close: &str) {
    resolves_decls(format!(
        "fn f (x : {}) : Nat = Zero",
        nest(open, leaf, close)
    ));
}

/// A pattern nested `DEPTH` deep.
fn pattern(source: String) {
    resolves_expr(format!("match x {{ {source} |-> x }}"));
}

/// The longest `nested_or_pattern_nests` may take to parse, resolve and drop
/// its source on the debug test binary. Source: LANG-RESOLVE-OR-PATTERN-
/// REMAP-DEPTH AC-2, which asks for a bound between the measured time of the
/// single-pass remap and that of the per-level remap with the worklist kept,
/// at least 4x from each. Measured on one development machine at depth
/// 65536: 0.77 s with the single-pass remap, 345 s with the per-level remap
/// and the worklist kept. 16 s is near their geometric mean, about 21x from
/// each.
const NESTED_OR_BOUND: Duration = Duration::from_secs(16);

/// Run `row` and require it to finish within `NESTED_OR_BOUND`.
///
/// Promise class: durable invariant, a pattern that nests or-patterns
/// resolves in time linear in its size (AC-2; Architect ruling
/// `evt_dx1hra9ng8fy`, which numbers the slots under an or-pattern once, at
/// the outermost or-pattern; LANG-RESOLVE-OR-PATTERN-WILDCARD-BINDING-GROWTH
/// AC-1 and AC-2, which extend it to alternatives that bind anonymous
/// positions). MEASURED: one source of depth 65536 finishes within the bound.
/// CLAIMED: resolution does not revisit a subtree, or the bindings it made,
/// once per enclosing or-pattern. THE GAP: an elapsed time is a proxy for the growth
/// rate, read at one size; it separates the two only because the per-level
/// remap at this depth is far slower than the bound, and a runner many times
/// slower than the one measured would red it without a regression.
fn within_bound(row: fn()) {
    let start = Instant::now();
    row();
    let elapsed = start.elapsed();
    assert!(
        elapsed < NESTED_OR_BOUND,
        "took {elapsed:?}, over the bound of {NESTED_OR_BOUND:?}"
    );
}

/// Promise class: durable invariant, one row per nesting form of the
/// resolver. MEASURED: at depth 65536, on a 2 MiB thread, the row's source
/// parses, resolves, and the resolved tree and the surface tree are dropped,
/// with no overflow. CLAIMED: the resolver's expression, type and pattern
/// walks, and the drop of what they produce, use native stack independent
/// of nesting depth. THE GAP: only the forms named below are driven; each is
/// nested in one position. A form whose arm shares the walk is covered by the
/// walk, not by a row of its own.
macro_rules! rows {
    ($($name:ident => $body:expr;)*) => {$(
        #[test]
        fn $name() {
            on_the_stated_stack(stringify!($name), || $body);
        }
    )*};
}

rows! {
    // Expressions.
    record_field_value_nests => resolves_expr(nest("{ a = ", "x", " }"));
    match_body_nests => resolves_expr(nest("match x { A |-> ", "x", " }"));
    match_scrutinee_nests => resolves_expr(nest("match ", "x", " { A |-> x }"));
    match_guard_nests => resolves_expr(nest("match x { A if ", "x", " |-> x }"));
    let_body_nests => resolves_expr(nest("let x = x in ", "x", ""));
    let_value_nests => resolves_expr(nest("let x = ", "x", " in x"));
    if_condition_nests => resolves_expr(nest("if ", "x", " then x else x"));
    if_then_nests => resolves_expr(nest("if x then ", "x", " else x"));
    if_else_nests => resolves_expr(nest("if x then x else ", "x", ""));
    lambda_body_nests => resolves_expr(nest("\\x. ", "x", ""));
    truncation_nests => resolves_expr(nest("|| ", "x", " ||"));
    binder_domain_nests => resolves_expr(nest("(x : ", "x", ") -> x"));
    pi_codomain_nests => resolves_expr(nest("(x : x) -> ", "x", ""));
    // `f x x .. x`: one application per argument, nested in its function.
    application_chain_nests => resolves_expr(nest("", "x", " x"));
    tuple_component_nests => resolves_expr(nest("(x, ", "x", ")"));
    // A declaration body keeps a user operator's operands in one spine until
    // reassociation; `parse_expr` would reassociate them into applications.
    user_operator_operand_nests => resolves_decls(format!(
        "const d : Nat = {}",
        nest("x <+> (", "x", ")")
    ));
    // Parameter types.
    type_application_nests => param_type("List (", "Nat", ")");
    // `List Nat Nat .. Nat`: one type application per argument.
    type_application_chain_nests => param_type("", "List", " Nat");
    arrow_nests => param_type("Nat -> ", "Nat", "");
    effect_arrow_nests => param_type("Nat -> [E] ", "Nat", "");
    pi_type_codomain_nests => param_type("(y : y) -> ", "y", "");
    pi_type_domain_nests => param_type("(y : ", "Nat", ") -> Nat");
    sigma_type_codomain_nests => param_type("(y : y) × ", "y", "");
    type_truncation_nests => param_type("|| ", "Nat", " ||");
    refinement_base_nests => param_type("{ y : ", "Nat", " | y }");
    // Patterns.
    constructor_pattern_nests => pattern(nest("Suc (", "Zero", ")"));
    tuple_pattern_nests => pattern(nest("(y, ", "Zero", ")"));
    record_pattern_nests => pattern(nest("{ a = ", "Zero", " }"));
    as_pattern_nests => pattern(format!(
        "{}Zero{}",
        "(".repeat(DEPTH),
        (0..DEPTH).map(|i| format!(" as y{i})")).collect::<String>()
    ));
    // Source: LANG-RESOLVE-OR-PATTERN-REMAP-DEPTH AC-1. One or-pattern whose
    // first alternative nests: the slot remap of its alternatives walks the
    // whole chain, so it must iterate.
    or_pattern_alternative_nests => pattern(format!(
        "({} | Zero)",
        nest("Suc (", "Zero", ")")
    ));
    // Source: LANG-RESOLVE-OR-PATTERN-REMAP-DEPTH AC-2. Or-patterns nested in
    // or-patterns: each level's remap must not walk the levels below it.
    nested_or_pattern_nests => within_bound(|| pattern(nest("(Zero | Suc ", "Zero", ")")));
    // Source: LANG-RESOLVE-OR-PATTERN-WILDCARD-BINDING-GROWTH AC-1. Each
    // level's second alternative binds an anonymous position, so every
    // enclosing or-pattern has one more below it: they must be numbered once,
    // not passed up through each level.
    nested_or_pattern_wildcard_nests =>
        within_bound(|| pattern(nest("(Suc (", "Zero", ") | Suc _)")));
    // Source: LANG-RESOLVE-OR-PATTERN-WILDCARD-BINDING-GROWTH AC-2. A literal
    // occupies an anonymous position as `_` does.
    nested_or_pattern_literal_nests => within_bound(|| pattern(nest("(Suc (", "Zero", ") | 7)")));
}

/// The rule of the original pairwise scan: the first pair `(i, j)`, `i < j`,
/// ordered by `i` and then `j`, whose names are equal and not `_` and of which
/// at least one is an alias; its alias, or `i` when both are.
fn pairwise_colliding_alias(bindings: &[PatternBinding]) -> Option<usize> {
    for (i, binding) in bindings.iter().enumerate() {
        for (j, other) in bindings.iter().enumerate().skip(i + 1) {
            if binding.name != "_"
                && binding.name == other.name
                && (binding.is_as_alias || other.is_as_alias)
            {
                return Some(if binding.is_as_alias { i } else { j });
            }
        }
    }
    None
}

/// Promise class: durable invariant, the alias-collision diagnostic is
/// unchanged. MEASURED: on every list of up to six bindings over the names
/// `a`, `b` and `_`, each an alias or not, the linear scan reports the same
/// binding as the pairwise scan it replaced. CLAIMED: `resolve_pattern`
/// reports the same alias for every pattern. THE GAP: the names a pattern
/// can bind are not limited to three; the scan only compares names for
/// equality, so three names, one of them `_`, are every case it can tell
/// apart.
#[test]
fn colliding_alias_matches_the_pairwise_rule() {
    let atoms = [
        ("a", false),
        ("a", true),
        ("b", false),
        ("b", true),
        ("_", false),
        ("_", true),
    ];
    let mut checked = 0;
    for len in 0..=6u32 {
        for mut code in 0..atoms.len().pow(len) {
            let bindings: Vec<_> = (0..len)
                .map(|_| {
                    let (name, is_as_alias) = atoms[code % atoms.len()];
                    code /= atoms.len();
                    PatternBinding {
                        name: name.to_owned(),
                        span: Span::zero(),
                        alias_slot: None,
                        is_as_alias,
                    }
                })
                .collect();
            let linear = colliding_alias(&bindings).map(|found| {
                bindings
                    .iter()
                    .position(|binding| std::ptr::eq(binding, found))
                    .expect("a binding of the list")
            });
            assert_eq!(linear, pairwise_colliding_alias(&bindings), "{:?}", {
                bindings
                    .iter()
                    .map(|binding| (&binding.name, binding.is_as_alias))
                    .collect::<Vec<_>>()
            });
            checked += 1;
        }
    }
    assert_eq!(checked, (0..=6).map(|len| 6usize.pow(len)).sum::<usize>());
}
