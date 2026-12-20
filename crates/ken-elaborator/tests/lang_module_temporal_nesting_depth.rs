//! LANG-MODULE-TEMPORAL-NESTING-DEPTH AC-1: a source of nested `module`
//! blocks and a source with a long `not` chain each load, on a thread with
//! the standard library's default stack, instead of aborting.
//!
//! Sources are inline; the rows read no repository file.

use std::process::Command;

use ken_elaborator::{elaborate_temporal_expr, ElabEnv, Pred, Temporal, TemporalExpr};

/// The nesting depth of the module row: eight times the depth of 33 at which
/// a nested-module load aborted at base `131dc2739` (frame amendment
/// `evt_6h82pza3za7hs`).
const MODULE_DEPTH: usize = 256;
/// The length of the `not` chain: above the depths at which elaborating
/// (2000 to 4000) and cloning (4000 to 8000) a chain aborted at base
/// `131dc2739`, so the row crosses both walks.
const NOT_DEPTH: usize = 16384;
/// The stack of the thread each row loads on: the standard library's default
/// for a spawned thread. A walk that keeps a native frame per level overflows
/// it well below each row's depth (a module level cost about 59 KiB), so a row
/// completes only if every walk its load reaches is iterative. The size is
/// fixed here, and the row runs in a child without `RUST_MIN_STACK`, so the
/// outcome is a property of the walks and not of the stack the test harness
/// happened to be given.
const STACK_BYTES: usize = 2 * 1024 * 1024;
const CHILD: &str = "KEN_MODULE_TEMPORAL_DEPTH_CHILD";

/// Run `row` on a thread of `STACK_BYTES`, in a child process without
/// `RUST_MIN_STACK`. An overflow aborts the child; the parent reports it with
/// the child's own message, which names the row's thread.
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
    let output = Command::new(std::env::current_exe().expect("test executable path"))
        .args([name, "--exact", "--test-threads=1"])
        .env(CHILD, "1")
        .env_remove("RUST_MIN_STACK")
        .output()
        .expect("the child must start");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !stderr.contains("has overflowed its stack"),
        "{name}: the load overflowed its {STACK_BYTES}-byte stack\n{stderr}"
    );
    assert!(
        output.status.success() && stdout.contains("1 passed"),
        "{name}: {}\n{stdout}{stderr}",
        output.status
    );
}

/// `MODULE_DEPTH` nested `module` blocks around one `pub const`, then a
/// root declaration that names the constant through every block.
fn nested_modules_source() -> (String, String) {
    let mut source = String::new();
    let mut path = String::new();
    for level in 0..MODULE_DEPTH {
        source.push_str(&format!("module M{level} {{\n"));
        path.push_str(&format!("M{level}."));
    }
    source.push_str("pub const leaf : Nat = Zero\n");
    source.push_str(&"}\n".repeat(MODULE_DEPTH));
    path.push_str("leaf");
    source.push_str(&format!("const outer : Nat = {path}\n"));
    (source, path)
}

/// Promise class: durable invariant. MEASURED: at depth 256, on a 2 MiB
/// thread, a source of nested modules loads; the innermost constant is
/// produced under its full module path, and a root declaration that names it
/// through every block checks after it. CLAIMED: expanding a module block
/// keeps no native frame per enclosing block, and each block's scope resumes
/// with its child's exports once the child is expanded. THE GAP: one shape is
/// driven, a single chain of blocks with one member each; the load time grows
/// faster than linearly in depth (frame amendment item 3) and is not asserted.
#[test]
fn nested_modules_load_at_depth() {
    on_the_stated_stack("nested_modules_load_at_depth", || {
        let (source, path) = nested_modules_source();
        let mut env = ElabEnv::new().expect("the environment builds");
        let results = env
            .elaborate_file_v1(&source)
            .unwrap_or_else(|error| panic!("the nested modules load: {error:?}"));
        let names: Vec<&str> = results.iter().map(|result| result.name.as_str()).collect();
        assert_eq!(names, [path.as_str(), "outer"]);
    });
}

/// Promise class: durable invariant. MEASURED: on a 2 MiB thread, a
/// `temporal` block whose formula is `not` applied `NOT_DEPTH` times to one
/// event loads, its obligation's formula is that many `not` nodes over the
/// event, and the result is dropped. CLAIMED: cloning a surface formula and
/// elaborating it keep no native frame per level of nesting. THE GAP: only
/// the prefix `not` is driven; the other prefix and binary operators share
/// the same two walks, and they are covered by those walks, not by a row.
#[test]
fn not_chain_loads_at_depth() {
    on_the_stated_stack("not_chain_loads_at_depth", || {
        let source = format!("temporal t {{ {}p }}\n", "not ".repeat(NOT_DEPTH));
        let mut env = ElabEnv::new().expect("the environment builds");
        let results = env
            .elaborate_file_v1(&source)
            .unwrap_or_else(|error| panic!("the not chain loads: {error:?}"));
        assert_eq!(results.len(), 1);
        let obligations = &results[0].temporal_obligations;
        assert_eq!(obligations.len(), 1);
        let mut formula = &obligations[0].formula;
        let mut nots = 0;
        while let Temporal::Not(inner) = formula {
            nots += 1;
            formula = inner;
        }
        assert_eq!(nots, NOT_DEPTH);
        assert_eq!(formula, &Temporal::Atom(Pred::Event("p".to_string())));
        drop(results);
    });
}

/// Promise class: durable invariant. MEASURED: a formula that uses every
/// surface operator, with operands that differ in each position, clones to an
/// equal formula, and elaborates to the tree that the core constructors and
/// the derived-operator helpers build by hand (spec 72 §3, §4). CLAIMED: the
/// worklist walks keep each operand in its own position and expand each
/// derived operator as before. THE GAP: one formula; it runs on the ambient
/// thread, since its depth is small and stack is not its subject.
#[test]
fn every_operator_keeps_its_operands_through_clone_and_elaboration() {
    fn atom(name: &str) -> Box<TemporalExpr> {
        Box::new(TemporalExpr::Atom(name.to_string()))
    }
    fn event(name: &str) -> Temporal {
        Temporal::Atom(Pred::Event(name.to_string()))
    }
    let surface = TemporalExpr::Leadsto(
        Box::new(TemporalExpr::And(
            Box::new(TemporalExpr::Not(atom("a"))),
            Box::new(TemporalExpr::Next(atom("b"))),
        )),
        Box::new(TemporalExpr::Or(
            Box::new(TemporalExpr::Until(
                atom("c"),
                Box::new(TemporalExpr::Eventually(atom("d"))),
            )),
            Box::new(TemporalExpr::Always(atom("top"))),
        )),
    );
    assert_eq!(surface.clone(), surface);

    let first = Temporal::And(
        Box::new(Temporal::Not(Box::new(event("a")))),
        Box::new(Temporal::Next(Box::new(event("b")))),
    );
    let second = Temporal::Or(
        Box::new(Temporal::Until(
            Box::new(event("c")),
            Box::new(Temporal::eventually(&event("d"))),
        )),
        Box::new(Temporal::always(&Temporal::Atom(Pred::Top))),
    );
    assert_eq!(
        elaborate_temporal_expr(&surface),
        Temporal::leadsto(&first, &second)
    );
}
