use super::*;
use ken_elaborator::ElabEnv;
use ken_kernel::{declare_def, whnf, Context};
use ken_runtime::Canonical;

// Durable invariant: arithmetic narrows again when it crosses back over the
// boundary; this tests the representation as well as its denotation.
#[test]
fn predecessor_renarrows_at_the_machine_width_seam() {
    let top = NatVal::Small(u64::MAX);
    let wide = top.succ();
    assert!(matches!(&wide, NatVal::Big(n) if **n == BigUint::from(u64::MAX) + 1u32));
    assert_eq!(wide.pred(), Some(top.clone()));
    assert_eq!(wide.pred().unwrap().succ(), wide);
    let env = ElabEnv::new().expect("prelude");
    let ids = CheckedNatIds::from_prelude(&env.prelude_env);
    assert_eq!(ids.count(&EvalVal::Nat(top)), Some(u64::MAX));
    assert_eq!(ids.count(&EvalVal::Nat(wide)), None);
    let five = NatVal::Small(5);
    assert_eq!(five.succ().pred(), Some(five.clone()));
    assert_eq!(five.pred().unwrap().succ(), five);
    assert_eq!(NatVal::Small(0).pred(), None);
}

fn infer_nat_count(mut term: Term, globals: &GlobalEnv, ids: &CheckedNatIds) -> u64 {
    let mut count = 0;
    let ctx = Context::new();
    loop {
        // WHNF is computed by the kernel, not the evaluator's constructor view.
        match whnf(globals, &ctx, &term) {
            Term::Constructor { id, .. } if id == ids.zero_id() => return count,
            Term::App(head, tail) if matches!(*head, Term::Constructor { id, .. } if id == ids.suc_id()) =>
            {
                term = *tail;
                count += 1;
            }
            unexpected => panic!("expected kernel unary normal form, got {unexpected:?}"),
        }
    }
}

// Durable invariant: checked construction and case agree with a separately
// normalized unary term. The bounded corpus does not prove arbitrary-depth
// time or space behavior; the two-size runs measure those separately.
#[test]
fn ground_case_matches_kernel_unary_oracle_without_raw_nat() {
    let mut env = ElabEnv::new().expect("prelude");
    let observer = env
        .elaborate_decl("fn observe_nat (n : Nat) : Nat = match n { Zero |-> Zero ; Suc p |-> p }")
        .expect("checked Nat case");
    let ids = CheckedNatIds::from_prelude(&env.prelude_env);
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    let zero = Term::constructor(ids.zero_id(), vec![]);
    let suc = Term::constructor(ids.suc_id(), vec![]);
    let trusted = env.env.trusted_base();
    for size in [0, 1, 2, 63, 64, 65, 4096] {
        // Keep the input syntax shallow by naming each completed block. Both
        // reducers must unfold those checked constants; the unary oracle can
        // count the normal form a head at a time on the ordinary harness stack.
        let ty = Term::indformer(ids.nat_id(), vec![]);
        let mut input = zero.clone();
        for start in (0..size).step_by(32) {
            let count = (size - start).min(32);
            let chunk = (0..count).fold(input, |tail, _| Term::app(suc.clone(), tail));
            let id =
                declare_def(&mut env.env, vec![], ty.clone(), chunk).expect("checked Nat block");
            input = Term::const_(id, vec![]);
        }
        let actual = eval(&[], &input, &env.env, &mut store);
        assert!(
            matches!(actual, EvalVal::Nat(_)),
            "ground Nat must not be a raw constructor"
        );
        assert_eq!(
            ids.count(&actual),
            Some(infer_nat_count(input.clone(), &env.env, &ids))
        );
        let case = Term::app(Term::const_(observer, vec![]), input);
        let actual = eval(&[], &case, &env.env, &mut store);
        assert_eq!(
            ids.count(&actual),
            Some(infer_nat_count(case, &env.env, &ids))
        );
    }
    assert_eq!(env.env.trusted_base(), trusted);
}

// Durable invariant (42 §3.2–3.3): case selects the observable outer head
// even when the predecessor has not evaluated to a ground numeral.
#[test]
fn open_successors_preserve_the_head_and_open_predecessor() {
    let mut env = ElabEnv::new().expect("prelude");
    let head = env
        .elaborate_decl(
            "fn open_nat_head (n : Nat) : Nat = match n { Zero |-> Zero ; Suc _ |-> Suc Zero }",
        )
        .expect("checked head observer");
    let pred = env
        .elaborate_decl(
            "fn open_nat_pred (n : Nat) : Nat = match n { Zero |-> Zero ; Suc p |-> p }",
        )
        .expect("checked predecessor observer");
    let ids = CheckedNatIds::from_prelude(&env.prelude_env);
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    let mut get = |term| eval(&[], &term, &env.env, &mut store);
    let suc = get(Term::constructor(ids.suc_id(), vec![]));
    let head = get(Term::const_(head, vec![]));
    let pred = get(Term::const_(pred, vec![]));
    let open = apply(suc.clone(), EvalVal::Neutral, &env.env, &mut store);
    let observed = apply(head, open.clone(), &env.env, &mut store);
    assert_eq!(ids.count(&observed), Some(1));
    let (head, args) = ctor_view(&observed, Some(&ids)).expect("ground successor view");
    assert_eq!(head, ids.suc_id());
    let [previous] = args.as_ref() else {
        panic!("Suc has one predecessor")
    };
    assert!(
        matches!(ctor_view(previous, Some(&ids)), Some((id, fields)) if id == ids.zero_id() && fields.is_empty())
    );
    let nested = apply(suc, open, &env.env, &mut store);
    let open_pred = apply(pred, nested, &env.env, &mut store);
    let (id, fields) = ctor_view(&open_pred, Some(&ids)).expect("open successor view");
    assert_eq!(id, ids.suc_id());
    assert_eq!(fields.as_ref(), &[EvalVal::Neutral]);
    assert_eq!(store.publish(&open_pred), Publication::Refused);
}

// Durable invariant: a value built for one regime is not silently treated
// as stuck or structurally reinterpreted in the other.
#[test]
#[should_panic(expected = "cannot publish binary Nat without checked Nat identity")]
fn unconfigured_store_refuses_binary_nat_at_publication() {
    let env = ElabEnv::new().expect("prelude");
    let ids = CheckedNatIds::from_prelude(&env.prelude_env);
    EvalStore::without_checked_nat().publish(&ids.value(1));
}

#[test]
#[should_panic(expected = "non-canonical checked Nat constructor")]
fn configured_store_refuses_raw_ground_nat_at_publication() {
    let env = ElabEnv::new().expect("prelude");
    let ids = CheckedNatIds::from_prelude(&env.prelude_env);
    let invalid = ordinary_ctor(ids.suc_id(), vec![ids.value(0)]);
    EvalStore::for_prelude(&env.prelude_env).publish(&invalid);
}

#[test]
#[should_panic(expected = "EvalStore checked Nat identity does not belong to this GlobalEnv")]
fn configured_store_refuses_a_nonmatching_environment() {
    let env = ElabEnv::new().expect("prelude");
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    eval(
        &[],
        &Term::constructor(env.prelude_env.zero_id, vec![]),
        &GlobalEnv::new(),
        &mut store,
    );
}

// Normative compatibility vector: §41.3a bytes are still constructor bytes.
#[test]
fn published_binary_nat_preserves_unary_canonical_bytes() {
    let env = ElabEnv::new().expect("prelude");
    let ids = CheckedNatIds::from_prelude(&env.prelude_env);
    for n in [0, 1, 7, 300] {
        let binary = to_rt_with_nat(&ids.value(n), Some(&ids)).expect("ground Nat publishes");
        let mut reference = RtValue::Record {
            type_id: ids.zero_id().0,
            fields: vec![],
        };
        for _ in 0..n {
            reference = RtValue::Record {
                type_id: ids.suc_id().0,
                fields: vec![reference],
            };
        }
        let (mut observed, mut expected) = (Vec::new(), Vec::new());
        binary.encode_canonical(&mut observed);
        reference.encode_canonical(&mut expected);
        assert_eq!(observed, expected);
    }
}
