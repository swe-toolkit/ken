use std::collections::HashMap;
use std::process::Command;

use crate::error::Span;
use crate::resolve::RExpr;

use super::{rewrite_rexpr, Scope};

/// The chain length. With the `let` arm recursing once per binding, the
/// rewriter alone on `STACK_BYTES` rewrote 208 bindings and overflowed at 416
/// (unoptimized test build, measured at LANG-CATALOG-SOURCE-DEPTH-STACK-OVERFLOW
/// union 25614c13d). The arm that loops rewrote 100000. 8000 is about twenty
/// times the recursive ceiling, so a smaller frame per level does not hide a
/// return to recursion.
const LETS: usize = 8000;
/// The stack of the worker thread: the standard library's default for a
/// spawned thread, as in `lang_let_group_depth`. A fixed size makes the row a
/// property of the rewriter rather than of whatever stack the harness was
/// given, and the child runs without `RUST_MIN_STACK` so this size is the one
/// in force.
const STACK_BYTES: usize = 2 * 1024 * 1024;
const CHILD: &str = "KEN_MODULE_RLET_CHAIN_CHILD";

/// Run `check` on a thread with `STACK_BYTES`, in a child process without
/// `RUST_MIN_STACK`. A stack overflow aborts the child, and the parent reports
/// it as this row's failure.
fn on_the_stated_stack(row: &str, check: fn()) {
    if std::env::var_os(CHILD).is_some() {
        std::thread::Builder::new()
            .stack_size(STACK_BYTES)
            .spawn(check)
            .expect("spawn the stated-stack thread")
            .join()
            .expect("the row's own assertions hold");
        return;
    }
    let (_, module) = module_path!()
        .split_once("::")
        .expect("a module of this crate");
    let output = Command::new(std::env::current_exe().expect("test executable path"))
        .args([&format!("{module}::{row}"), "--exact"])
        .env(CHILD, "1")
        .env_remove("RUST_MIN_STACK")
        .output()
        .expect("the child must start");
    assert!(
        output.status.success() && String::from_utf8_lossy(&output.stdout).contains("1 passed"),
        "{row}: {}\n{}{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Source: LANG-CATALOG-SOURCE-DEPTH-STACK-OVERFLOW, AC-2b ("restoring the
/// recursion in `rewrite_rexpr`'s `RLet` arm reddens" a named row) and the
/// frame's module-rewrite clause (Steward ruling `evt_a9ww4gs6xjc`: the `RLet`
/// body arm of `rewrite_rexpr_inner_rlet` iterates, in rewrite order). AC-2b
/// names the AC-1 rows, but on top of LANG-RESOLVE-ELAB-NESTING-DEPTH they
/// stay green with that recursion restored, so this row carries AC-2b
/// (Steward ruling `evt_pxabh914cvpe`). Row: this test; assertion: the
/// child's success, then `depth == LETS` and the binding order.
/// Promise class: durable invariant, the module rewriter spends constant
/// native stack per `let` that is directly the body of a `let`.
/// MEASURED: `rewrite_rexpr` on a chain of `LETS` lets, with no callers' frames
/// below it, succeeds on a 2 MiB thread and returns the chain in its order.
/// CLAIMED: a long `let` group costs the rewriter no native stack per binding.
/// THE GAP: only the chain of bodies is covered. A `let` nested in a value or
/// a type annotation is rewritten by recursion, and so are the other arms.
/// The rows in `lang_let_group_depth` pass with the recursive arm too, since
/// at 208 bindings other walks set their ceiling first.
#[test]
fn a_let_chain_rewrites_in_constant_stack() {
    on_the_stated_stack("a_let_chain_rewrites_in_constant_stack", || {
        let mut chain = RExpr::RVar(0, "x0".into(), Span::zero());
        for i in 0..LETS {
            chain = RExpr::RLet(
                format!("x{i}"),
                None,
                Box::new(RExpr::RUniv(None, Span::zero())),
                Box::new(chain),
                Span::zero(),
            );
        }
        let rewritten = rewrite_rexpr(&Scope::default(), &HashMap::new(), chain)
            .expect("a chain of unannotated lets rewrites");
        let mut level = &rewritten;
        let mut depth = 0;
        while let RExpr::RLet(name, _, _, body, _) = level {
            assert_eq!(*name, format!("x{}", LETS - 1 - depth), "binding order");
            depth += 1;
            level = body;
        }
        assert_eq!(depth, LETS, "every binding survives the rewrite");
        assert!(
            matches!(level, RExpr::RVar(0, _, _)),
            "the innermost body survives"
        );
    });
}
