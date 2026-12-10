use std::path::PathBuf;

use ken_elaborator::ElabEnv;
use ken_kernel::{check, convert, whnf, Context, Term};

#[test]
fn r3in_nested_iota_keeps_the_open_accumulator() {
    // Durable invariant (14 §7.8). MEASURED: the checked r3in fold reduces
    // on a constructor-headed input with its accumulator still a variable.
    // CLAIMED: the generated host methods are checked at the insertion depth,
    // not as closed terms. THE GAP: this probes kernel conversion, not native
    // emission, and only the Bag lift from this fold.
    let source = include_str!(
        "../../ken-cli/tests/fixtures/rt_native_nested_inductive_recursion_trap/r3in.ken"
    );
    let roots = [PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")];
    let mut env = ElabEnv::new().expect("prelude");
    env.elaborate_isolated_file_strict_v1(&roots, source)
        .expect("unchanged r3in source checks");
    let con = |name| Term::constructor(env.globals[name], vec![]);
    let nat = Term::indformer(env.globals["Nat"], vec![]);
    let rose = Term::indformer(env.globals["LiftRose"], vec![]);
    let fold = Term::const_(env.globals["liftSizeAcc"], vec![]);
    let one_leaf = Term::app(Term::app(con("One"), rose), con("LiftLeaf"));
    let node = Term::app(con("LiftNode"), one_leaf);
    let redex = Term::app(Term::app(fold, Term::var(0)), node);
    let mut ctx = Context::new();
    ctx.push(nat.clone());
    check(&env.env, &ctx, &redex, &nat).expect("well-typed redex under acc : Nat");

    let head = whnf(&env.env, &ctx, &redex);
    assert!(
        matches!(&head, Term::App(f, _) if **f == con("Suc")),
        "r3in nested iota should expose Suc with open acc, got {head:?}"
    );
    let expected = Term::app(con("Suc"), Term::app(con("Suc"), Term::var(0)));
    assert!(
        convert(&env.env, &ctx, &nat, &redex, &expected),
        "r3in nested iota should carry acc to the leaf, got {head:?}"
    );
}
