//! Checked-eval legs of the kernel convoy parity rows.

use ken_elaborator::ElabEnv;
use ken_interp::eval::{eval_checked, EvalStore, EvalVal};

#[path = "support/kernel_convoy_terms.rs"]
mod kernel_convoy_terms;

/// Promise class: durable invariant (42 §3.2, 46 §4). A kernel-checked
/// Bool convoy may depend on the scrutinee only in its erased Eq domain.
/// MEASURED: both backend paths return the same Int as an unconvoyed if.
/// CLAIMED: the motive dependency adds no runtime parameter or argument.
/// THE GAP: the package's typed erasure plan must feed the method decoder.
/// The native leg is `kernel_bool_convoy_matches_unconvoyed_runtime_value`
/// in `src/compiler_driver.rs`. The legs run in separate test crates;
/// parity is by a shared fixture and constant.
#[test]
fn bool_convoy_checked_eval() {
    for convoy in [false, true] {
        let mut env = ElabEnv::new().expect("closed prelude");
        let f = kernel_convoy_terms::bool_convoy(&mut env.env, &env.globals, convoy);
        let mut store = EvalStore::for_prelude(&env.prelude_env);
        assert!(matches!(
            eval_checked(&f.body, &f.int_ty, &env.env, &mut store).expect("checked eval"),
            EvalVal::Int(v) if v == kernel_convoy_terms::EXPECTED
        ));
    }
}

/// Promise class: durable invariant (42 §3.2, 46 §4). Unlike Bool, the
/// Suc method carries an actual recursive IH binder before its proof.
/// MEASURED: convoyed and plain Nat cases run at native/interp parity.
/// CLAIMED: the extra proof slot does not shift n or its IH at runtime.
/// THE GAP: the runtime match remapper must extend the source telescope.
/// The native leg is `kernel_nat_match_convoy_keeps_recursive_binders_and_erases_proof`
/// in `src/compiler_driver.rs`. The legs run in separate test crates;
/// parity is by a shared fixture and constant.
#[test]
fn nat_convoy_checked_eval() {
    for convoy in [false, true] {
        let mut env = ElabEnv::new().expect("closed prelude");
        let f = kernel_convoy_terms::nat_convoy(&mut env.env, &env.globals, convoy);
        let mut store = EvalStore::for_prelude(&env.prelude_env);
        assert!(matches!(
            eval_checked(&f.body, &f.int_ty, &env.env, &mut store).expect("checked eval"),
            EvalVal::Int(v) if v == kernel_convoy_terms::EXPECTED
        ));
    }
}
