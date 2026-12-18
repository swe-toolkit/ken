//! A dependent `let` group is elaborated and checked in bounded native stack.
//! Contract: spec/10-kernel/18-judgments.md §2 (Let-Inf, Let-Check).

use std::path::PathBuf;
use std::process::Command;

use ken_elaborator::ElabEnv;
use ken_kernel::{Decl, GlobalId, Term};

/// Four times `word32_add`'s 52 dependent bindings, the deepest catalog group
/// when this row was written.
const BINDINGS: usize = 208;
/// The standard library's default for a spawned thread, stated so that the
/// rows do not depend on the machine. With substitution in either kernel `Let`
/// rule, or with a native frame set per binding in an elaborator pass, this
/// group overflows it.
const STACK_BYTES: usize = 2 * 1024 * 1024;
const CHILD: &str = "KEN_LET_GROUP_DEPTH_CHILD";

/// Run `check` on a thread with `STACK_BYTES`, in a child process: an overflow
/// aborts the child, and the assertion reports it under `row`'s name.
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
    let output = Command::new(std::env::current_exe().expect("test executable path"))
        .args([row, "--exact"])
        .env(CHILD, "1")
        .env_remove("RUST_MIN_STACK")
        .output()
        .expect("depth child must start");
    assert!(
        output.status.success()
            && String::from_utf8_lossy(&output.stdout).contains("1 passed"),
        "{row}: {BINDINGS} bindings must check on {STACK_BYTES} bytes: {}\n{}{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Load a module holding `source` through the module loader.
fn load_module(source: &str) -> (ElabEnv, Vec<GlobalId>) {
    let scratch = tempfile::tempdir().expect("scratch package root");
    let root: PathBuf = scratch.path().join("packages");
    std::fs::create_dir_all(&root).expect("package root");
    std::fs::write(root.join("Deep.ken"), source).expect("write the module");
    let mut env = ElabEnv::new().expect("prelude");
    let ids = env
        .elaborate_module_from_roots(&[root], "Deep")
        .expect("the module loads");
    (env, ids)
}

/// Load a module holding `source` and return the admitted body of `deep`, its
/// second declaration, and the identity of the first.
fn load(source: &str) -> (Term, GlobalId) {
    let (env, ids) = load_module(source);
    let transparent = |wanted: usize| {
        env.env
            .declarations()
            .iter()
            .filter_map(|decl| match decl {
                Decl::Transparent { id, body, .. } if ids.contains(id) => Some((body.clone(), *id)),
                _ => None,
            })
            .nth(wanted)
            .expect("the module's declaration")
    };
    (transparent(1).0, transparent(0).1)
}

/// `v0 = g x x; v1 = g v0 x; ..`
fn bindings() -> String {
    bindings_over("x")
}

fn bindings_over(x: &str) -> String {
    (0..BINDINGS)
        .map(|i| match i {
            0 => format!("    v0 = g {x} {x}"),
            _ => format!("    v{i} = g v{} {x}", i - 1),
        })
        .collect::<Vec<_>>()
        .join(";\n")
}

/// Walk the whole group: every value is `g v_{i-1} x`, sharing its predecessor
/// by name rather than by copy. Returns the group's final body.
fn assert_group(mut term: &Term, g: GlobalId) -> &Term {
    let apply = |first: Term, second: Term| {
        Term::app(Term::app(Term::const_(g, vec![]), first), second)
    };
    for i in 0..BINDINGS {
        let Term::Let { val, body, .. } = term else {
            panic!("binding {i} is not a let: {term:?}")
        };
        assert!(
            **val == apply(Term::var(0), Term::var(i)),
            "binding {i} does not name its predecessor"
        );
        term = body;
    }
    term
}

/// Promise class: durable, bounded resource invariant.
///
/// MEASURED: a module whose function body is a 208-binding dependent group
/// loads on a 2 MiB thread, and the admitted core shares every value by name.
/// CLAIMED: every pass from the module loader to admission handles the deepest
/// catalog group on a default thread, with room to spare.
/// THE GAP: one shape at one depth. A pass that recurses with small frames
/// passes too, so this row does not show that one iterates; the in-crate row
/// `a_group_elaborates_every_value_at_one_stack_position` does, for the
/// elaborator. A group whose inferred type repeats its binders is not covered.
#[test]
fn a_checked_let_group_loads_on_the_stated_stack() {
    on_the_stated_stack("a_checked_let_group_loads_on_the_stated_stack", || {
        let (body, g) = load(&format!(
            "fn g (a : Nat) (b : Nat) : Nat = a\n\
             fn deep (x : Nat) : Nat =\n  let\n{}\n  in\n    v{}\n",
            bindings(),
            BINDINGS - 1,
        ));
        let Term::Lam(_, group) = &body else { panic!("{body:?}") };
        assert_eq!(*assert_group(group, g), Term::var(0));
    });
}

/// As above, with the group heading an application, so that the elaborator
/// and the kernel (`Let-Inf`) both infer its type.
#[test]
fn an_inferred_let_group_loads_on_the_stated_stack() {
    on_the_stated_stack("an_inferred_let_group_loads_on_the_stated_stack", || {
        let (body, g) = load(&format!(
            "fn g (a : Nat) (b : Nat) : Nat = a\n\
             fn deep (x : Nat) : Nat =\n  (let\n{}\n  in\n    g v{}) x\n",
            bindings(),
            BINDINGS - 1,
        ));
        let Term::Lam(_, applied) = &body else { panic!("{body:?}") };
        let Term::App(group, argument) = &**applied else { panic!("not an application") };
        assert_eq!(**argument, Term::var(0));
        assert_eq!(
            *assert_group(group, g),
            Term::app(Term::const_(g, vec![]), Term::var(0))
        );
    });
}

/// A recursive call at a refined parameter is admitted through a private
/// worker, whose body the elaborator builds by rewriting the whole core.
///
/// Promise class: durable, bounded resource invariant.
/// MEASURED: a 208-binding group in such a function loads on a 2 MiB thread,
/// and the module gains a recursive worker, which only that rewrite builds.
/// CLAIMED: the rewrite does not spend a native frame set per binding.
/// THE GAP: the group follows the recursive call. A call inside the group
/// carries its argument's obligation, whose type is closed over every earlier
/// binding; the kernel recurses over that telescope and overflows sooner.
#[test]
fn a_refined_recursion_rewrites_a_let_group_on_the_stated_stack() {
    on_the_stated_stack(
        "a_refined_recursion_rewrites_a_let_group_on_the_stated_stack",
        || {
            let (env, ids) = load_module(&format!(
                "fn g (a : Nat) (b : Nat) : Nat = a\n\
                 def AnyNat = {{ x : Nat | Top }}\n\
                 fn deep (n : AnyNat) : Nat = match n {{\n  \
                   Zero |-> Zero ;\n  \
                   Suc m |-> let r = deep m in\n    let\n{}\n    in\n      v{}\n}}\n",
                bindings_over("r"),
                BINDINGS - 1,
            ));
            let deep = *ids.last().expect("the module's declarations");
            assert!(!env.env.is_recursive_transparent(deep), "deep is a wrapper");
            let Some(Decl::Transparent { body, .. }) = env.env.lookup(deep) else {
                panic!("deep is admitted with its body")
            };
            let worker = applied_head(body);
            assert!(!ids.contains(&worker), "the worker is private");
            assert!(env.env.is_recursive_transparent(worker));
        },
    );
}

/// The constant that a chain of lambdas applies.
fn applied_head(mut term: &Term) -> GlobalId {
    loop {
        term = match term {
            Term::Lam(_, body) => body,
            Term::App(function, _) => function,
            Term::Const { id, .. } => return *id,
            other => panic!("not an applied constant: {other:?}"),
        };
    }
}

/// Each `Axiom` elaborated declares one postulate, so the count of new
/// postulates is the number of times the group's values were elaborated.
///
/// Promise class: durable invariant, a bound on elaboration work.
/// MEASURED: a group of 32 `Axiom` values adds 32 postulates, checked and
/// inferred.
/// CLAIMED: a `let` value is elaborated once.
/// THE GAP: a group that retries with a branch equation elaborates again from
/// a rolled-back environment, which this count cannot see; this one has no
/// branch and never retries.
#[test]
fn each_let_value_is_elaborated_once() {
    const VALUES: usize = 32;
    let group = (0..VALUES)
        .map(|i| format!("v{i} : Equal Nat Zero Zero = Axiom"))
        .collect::<Vec<_>>()
        .join("; ");
    let result = VALUES - 1;
    for (mode, source) in [
        ("checked", format!("theorem deep : Equal Nat Zero Zero = let {group} in v{result}")),
        (
            "inferred",
            format!(
                "fn same (n : Nat) : Nat = n\n\
                 fn deep (x : Nat) : Nat = (let {group} in same) x"
            ),
        ),
    ] {
        let mut env = ElabEnv::new().expect("prelude");
        let before = env.env.trusted_base().len();
        env.elaborate_file(&source).expect("the group elaborates");
        assert_eq!(env.env.trusted_base().len() - before, VALUES, "{mode}");
    }
}
