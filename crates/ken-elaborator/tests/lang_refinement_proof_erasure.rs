//! Typed Ω erasure reaches the emitted package, the native runtime IR and the
//! interpreter through one kernel-classified plan.

use std::collections::{BTreeMap, BTreeSet};

use ken_elaborator::checked_core::{
    canonical_decl_bytes, checked_core_declaration_body_view, emit_checked_core_package,
    CheckedCoreArtifactInputs, CheckedCoreBodyViewError, CheckedCoreBodyViewSelection,
    CheckedCorePackage, CheckedCorePackageError, CheckedCorePackageHeader,
    CheckedCoreSemanticInputs, LowerabilityStatus, StableSymbol, StableSymbolTable,
    SymbolNamespace,
};
use ken_elaborator::erasure::{erase_checked_core_package_for_target, ErasureError};
use ken_elaborator::omega_erasure::omega_erasure_plan;
use ken_elaborator::ElabEnv;
use ken_interp::eval::{eval_checked, EvalStore, EvalVal};
use ken_kernel::{declare_def, declare_postulate, Context, Decl, GlobalEnv, GlobalId, Term};
use ken_runtime::{
    evaluate_runtime_ir_expr, RuntimeDeclarationKind, RuntimeExpr, RuntimeGroundValue,
    RuntimeIrSeedEnvironment, RuntimeObservation, RuntimeValue,
};
use num_bigint::BigInt;

fn int(n: i64) -> Term {
    Term::IntLit(BigInt::from(n))
}

fn sym(name: &str) -> StableSymbol {
    StableSymbol::declaration("omega_plan", &[], name)
}

fn package(env: &GlobalEnv, named: &[(GlobalId, &str)], bodies: &[GlobalId]) -> CheckedCorePackage {
    let mut table = StableSymbolTable::new();
    let mut semantic = CheckedCoreSemanticInputs::default();
    for (id, name) in named {
        let symbol = sym(name);
        table.insert_global(*id, symbol.clone());
        semantic.symbols.insert(symbol);
    }
    for id in bodies {
        let decl = env.lookup(*id).expect("checked declaration exists");
        let Decl::Transparent { body, ty, .. } = decl else {
            panic!("body must be admitted transparently");
        };
        let symbol = named
            .iter()
            .find(|(candidate, _)| candidate == id)
            .map(|(_, name)| sym(name))
            .expect("stable symbol exists");
        semantic.declarations.insert(
            symbol.clone(),
            canonical_decl_bytes(decl, &table).expect("canonical body"),
        );
        semantic.omega_erasure_plans.insert(
            symbol.clone(),
            omega_erasure_plan(env, body, ty).expect("kernel classifies the checked body"),
        );
        semantic
            .lowerability
            .insert(symbol, LowerabilityStatus::Supported);
    }
    emit_checked_core_package(
        CheckedCorePackageHeader::v0(
            "ken-elaborator:omega-plan-test",
            "ken-kernel:test",
            "spec/40-runtime/46",
            "spec/10-kernel/18a",
            StableSymbol::new(SymbolNamespace::Module, vec!["omega_plan".to_string()]),
        ),
        CheckedCoreArtifactInputs {
            semantic,
            source_identity: BTreeMap::new(),
            annotations: BTreeMap::new(),
        },
    )
    .expect("package emits")
}

fn native_body(
    package: &CheckedCorePackage,
    target: &StableSymbol,
    selected: &[StableSymbol],
) -> RuntimeExpr {
    let program = erase_checked_core_package_for_target(package, selected.iter())
        .expect("typed package lowers");
    let decl = program
        .declarations
        .iter()
        .find(|d| d.symbol == target.to_string())
        .expect("target lowered");
    let RuntimeDeclarationKind::Transparent { body } = &decl.kind else {
        panic!("transparent runtime target required")
    };
    body.clone()
}

fn observed(body: &RuntimeExpr) -> RuntimeObservation {
    evaluate_runtime_ir_expr(body, &RuntimeIrSeedEnvironment::empty())
        .expect("runtime IR evaluates")
}

#[test]
fn subset_pair_with_open_proof_is_only_its_carrier() {
    // Promise class: durable invariant (42 §3.2, 46 §4, 47 §1).
    // MEASURED: the same checked Σ pair returns Int 7 through native IR and
    // interpreter despite an opaque open proof; native never encodes a pair.
    // CLAIMED: a kernel-Ω-classified codomain erases the proof and collapses
    // the pair. THE GAP: the emitted plan must be the one both paths consume.
    let mut elaborated = ElabEnv::new().expect("prelude admits");
    let int_id = elaborated.globals["Int"];
    let int_ty = Term::const_(int_id, vec![]);
    let eq = |x: Term| Term::Eq(Box::new(int_ty.clone()), Box::new(x.clone()), Box::new(x));
    let sigma = Term::sigma(int_ty.clone(), eq(Term::var(0)));
    let hole = declare_postulate(&mut elaborated.env, "open_proof".into(), vec![], eq(int(7)))
        .expect("typed open proof");
    let pair = Term::pair(int(7), Term::const_(hole, vec![]));
    ken_kernel::check(&elaborated.env, &Context::new(), &pair, &sigma)
        .expect("kernel checks subset pair");
    let pair_id = declare_def(&mut elaborated.env, vec![], sigma.clone(), pair.clone())
        .expect("admitted pair");
    let package = package(
        &elaborated.env,
        &[(int_id, "Int"), (hole, "hole"), (pair_id, "pair")],
        &[pair_id],
    );
    let target = sym("pair");
    let plan = &package.artifact.semantic.omega_erasure_plans[&target];
    assert_eq!(plan.collapsed_sigmas, BTreeSet::from([0]));
    assert_eq!(plan.erased_subterms, BTreeSet::from([2]));
    assert_eq!(
        observed(&native_body(&package, &target, &[target.clone()])),
        RuntimeObservation::Returned(RuntimeGroundValue::Int(7.into()))
    );
    let mut store = EvalStore::for_prelude(&elaborated.prelude_env);
    assert!(matches!(
        eval_checked(&pair, &sigma, &elaborated.env, &mut store).expect("interpreter classifies"),
        EvalVal::Int(7)
    ));

    // Projection of that checked subset pair is the identity, not a runtime
    // field read; the deferred source proof remains an admitted assumption.
    let projection = Term::proj1(Term::const_(pair_id, vec![]));
    let projection_id = declare_def(
        &mut elaborated.env,
        vec![],
        int_ty.clone(),
        projection.clone(),
    )
    .expect("checked first projection");
    let projected = crate::package(
        &elaborated.env,
        &[
            (int_id, "Int"),
            (hole, "hole"),
            (pair_id, "pair"),
            (projection_id, "project"),
        ],
        &[pair_id, projection_id],
    );
    let selected = vec![sym("project"), sym("pair")];
    assert_eq!(
        observed(&native_body(&projected, &sym("project"), &selected)),
        RuntimeObservation::Returned(RuntimeGroundValue::Int(7.into()))
    );
    assert!(matches!(
        eval_checked(&projection, &int_ty, &elaborated.env, &mut store)
            .expect("interpreter first projection"),
        EvalVal::Int(7)
    ));

    let mut missing = package.clone();
    missing
        .artifact
        .semantic
        .omega_erasure_plans
        .remove(&target);
    let missing = emit_checked_core_package(missing.header, missing.artifact)
        .expect("valid older package remains inspectable");
    assert!(
        matches!(erase_checked_core_package_for_target(&missing, [&target]), Err(ErasureError::UnsupportedErasure { symbol, reason }) if symbol == target && reason.contains("missing kernel-classified Ω erasure plan"))
    );

    // AC-5 structural refusal, one arm at a time. The emitter recomputes
    // both hashes for each mutated plan, so a stale hash cannot mask the
    // intended range, tag, or maximal-subtree validator arm.
    for (label, variant, reason) in [
        ("subterm_range", 0, "erased_subterms id 999 outside"),
        ("binder_range", 1, "erased_binders id 999 outside"),
        ("sigma_range", 2, "collapsed_sigmas id 999 outside"),
        ("binder_tag", 3, "erased binder id 1 has tag"),
        ("sigma_tag", 4, "collapsed Σ id 1 has tag"),
        ("not_maximal", 5, "inside maximal erased subtree"),
    ] {
        let mut invalid = package.clone();
        let plan = invalid
            .artifact
            .semantic
            .omega_erasure_plans
            .get_mut(&target)
            .unwrap();
        match variant {
            0 => {
                plan.erased_subterms.insert(999);
            }
            1 => {
                plan.erased_binders.insert(999);
            }
            2 => {
                plan.collapsed_sigmas.insert(999);
            }
            3 => {
                plan.erased_binders.insert(1);
            }
            4 => {
                plan.collapsed_sigmas.insert(1);
            }
            5 => {
                plan.erased_subterms.insert(0);
            }
            _ => unreachable!(),
        }
        let err = emit_checked_core_package(invalid.header, invalid.artifact)
            .expect_err("malformed plan must not validate");
        assert!(
            matches!(&err, CheckedCorePackageError::MalformedOmegaErasurePlan { symbol, reason: why }
                if symbol == &target && why.contains(reason)),
            "{label}: {err:?}"
        );
    }
}

#[test]
fn omega_let_binder_is_erased_without_a_runtime_binding() {
    // Promise class: durable invariant (42 §3.2, 46 §4, 47 §1).
    // MEASURED: the kernel-checked Let proof binder is in erased_binders;
    // native IR contains no Let binding and both evaluators return Int 9.
    // CLAIMED: Ω classification, not the spelling of the proof, removes the
    // bound value from runtime computation. THE GAP: this checks a closed
    // proof-bound Let; open uses of its de Bruijn variable need separate pins.
    let mut elaborated = ElabEnv::new().expect("prelude admits");
    let int_id = elaborated.globals["Int"];
    let int_ty = Term::const_(int_id, vec![]);
    let proof_ty = Term::Eq(Box::new(int_ty.clone()), Box::new(int(9)), Box::new(int(9)));
    let hole = declare_postulate(
        &mut elaborated.env,
        "opaque_let_proof".into(),
        vec![],
        proof_ty.clone(),
    )
    .expect("typed opaque proof admits");
    let body = Term::Let {
        ty: Box::new(proof_ty),
        val: Box::new(Term::const_(hole, vec![])),
        body: Box::new(int(9)),
    };
    ken_kernel::check(&elaborated.env, &Context::new(), &body, &int_ty)
        .expect("kernel checks proof-bound Let");
    let let_id = declare_def(&mut elaborated.env, vec![], int_ty.clone(), body.clone())
        .expect("checked Let definition admits");
    let package = package(
        &elaborated.env,
        &[(int_id, "Int"), (hole, "hole"), (let_id, "proof_let")],
        &[let_id],
    );
    let target = sym("proof_let");
    let plan = &package.artifact.semantic.omega_erasure_plans[&target];
    assert_eq!(
        plan.erased_binders,
        BTreeSet::from([0]),
        "kernel-Ω-classified Let binder is erased"
    );
    assert_eq!(plan.erased_subterms, BTreeSet::from([5]));
    let lowered = native_body(&package, &target, &[target.clone()]);
    assert!(
        !matches!(lowered, RuntimeExpr::Let { .. }),
        "erased Let binder leaves no runtime binding"
    );
    assert_eq!(
        observed(&lowered),
        RuntimeObservation::Returned(RuntimeGroundValue::Int(9.into()))
    );
    let mut store = EvalStore::for_prelude(&elaborated.prelude_env);
    assert!(matches!(
        eval_checked(&body, &int_ty, &elaborated.env, &mut store)
            .expect("interpreter evaluates the checked Let"),
        EvalVal::Int(9)
    ));
}

#[test]
fn omega_let_erasure_preserves_outer_runtime_variable() {
    // Promise class: durable invariant (42 §3.2, 46 §4, 47 §1).
    // MEASURED: within λ x:Int, erasing the proof-bound Let removes its
    // binder while the body's outer x remains a live runtime variable.
    // CLAIMED: de Bruijn remapping skips the erased binder, not x.
    // THE GAP: this covers one outer binder; nested outer contexts and
    // other runtime-expression constructors need their own controls.
    let mut elaborated = ElabEnv::new().expect("prelude admits");
    let int_id = elaborated.globals["Int"];
    let int_ty = Term::const_(int_id, vec![]);
    let proof_ty = Term::Eq(
        Box::new(int_ty.clone()),
        Box::new(Term::var(0)),
        Box::new(Term::var(0)),
    );
    let proof_let = Term::Let {
        ty: Box::new(proof_ty),
        val: Box::new(Term::Refl(Box::new(Term::var(0)))),
        body: Box::new(Term::var(1)),
    };
    let function_ty = Term::pi(int_ty.clone(), int_ty.clone());
    let function = Term::lam(int_ty.clone(), proof_let);
    ken_kernel::check(&elaborated.env, &Context::new(), &function, &function_ty)
        .expect("kernel checks proof-bound Let under an outer runtime binder");
    let function_id = declare_def(&mut elaborated.env, vec![], function_ty, function)
        .expect("checked function admits");
    let call = Term::app(Term::const_(function_id, vec![]), int(7));
    let target_id = declare_def(&mut elaborated.env, vec![], int_ty.clone(), call.clone())
        .expect("checked call admits");
    let package = package(
        &elaborated.env,
        &[
            (int_id, "Int"),
            (function_id, "proof_let_function"),
            (target_id, "proof_let_call"),
        ],
        &[function_id, target_id],
    );
    let function_symbol = sym("proof_let_function");
    let plan = &package.artifact.semantic.omega_erasure_plans[&function_symbol];
    assert_eq!(
        plan.erased_binders,
        BTreeSet::from([2]),
        "only the proof Let binder is erased, not the outer λ"
    );
    let target = sym("proof_let_call");
    let lowered = native_body(&package, &target, &[target.clone(), function_symbol]);
    assert_eq!(
        observed(&lowered),
        RuntimeObservation::Returned(RuntimeGroundValue::Int(7.into())),
        "outer x survives native Let-binder remapping"
    );
    let mut store = EvalStore::for_prelude(&elaborated.prelude_env);
    assert!(matches!(
        eval_checked(&call, &int_ty, &elaborated.env, &mut store)
            .expect("interpreter evaluates the checked open-context Let"),
        EvalVal::Int(7)
    ));
}

#[test]
fn relevant_sigma_pair_keeps_both_components() {
    // Promise class: durable invariant (42 §3.2, 47 §1).
    // MEASURED: Σ Int Int keeps both named fields; a proof-first Σ with
    // computational codomain retains only its named second runtime field,
    // and projecting that field agrees with typed interpreter evaluation.
    // CLAIMED: the codomain decides collapse; an Ω first field has no slot.
    // THE GAP: the plan/body binding and the projection's checked base type
    // must refer to the same admitted declarations.
    let mut elaborated = ElabEnv::new().expect("prelude admits");
    let int_id = elaborated.globals["Int"];
    let int_ty = Term::const_(int_id, vec![]);
    let sigma = Term::sigma(int_ty.clone(), int_ty.clone());
    let pair = Term::pair(int(7), int(8));
    let pair_id = declare_def(&mut elaborated.env, vec![], sigma.clone(), pair.clone())
        .expect("relevant pair admits");
    let package = package(
        &elaborated.env,
        &[(int_id, "Int"), (pair_id, "pair")],
        &[pair_id],
    );
    let target = sym("pair");
    let plan = &package.artifact.semantic.omega_erasure_plans[&target];
    assert!(plan.collapsed_sigmas.is_empty());
    let native = native_body(&package, &target, &[target.clone()]);
    assert_eq!(
        observed(&native),
        RuntimeObservation::Returned(RuntimeGroundValue::Record {
            fields: vec![
                ("first".into(), RuntimeGroundValue::Int(7.into())),
                ("second".into(), RuntimeGroundValue::Int(8.into()))
            ]
        })
    );
    let mut store = EvalStore::for_prelude(&elaborated.prelude_env);
    let result =
        eval_checked(&pair, &sigma, &elaborated.env, &mut store).expect("typed interpreter");
    assert!(
        matches!(result, EvalVal::Pair { fst, snd, .. } if matches!(*fst, EvalVal::Int(7)) && matches!(*snd, EvalVal::Int(8)))
    );
    let first = Term::proj1(Term::const_(pair_id, vec![]));
    let first_id = declare_def(&mut elaborated.env, vec![], int_ty.clone(), first.clone())
        .expect("relevant first projection admits");
    let first_package = crate::package(
        &elaborated.env,
        &[
            (int_id, "Int"),
            (pair_id, "pair"),
            (first_id, "plain_first"),
        ],
        &[pair_id, first_id],
    );
    assert_eq!(
        observed(&native_body(
            &first_package,
            &sym("plain_first"),
            &[sym("plain_first"), sym("pair")],
        )),
        RuntimeObservation::Returned(RuntimeGroundValue::Int(7.into()))
    );
    assert!(matches!(
        eval_checked(&first, &int_ty, &elaborated.env, &mut store)
            .expect("typed relevant first projection"),
        EvalVal::Int(7)
    ));

    // The first domain is itself Ω-classified, but the codomain remains Int.
    // Changing Σ-collapse classification to the first domain would collapse
    // this pair even though its second component is computational.
    let proof_ty = Term::Eq(
        Box::new(Term::const_(int_id, vec![])),
        Box::new(int(7)),
        Box::new(int(7)),
    );
    let hole = declare_postulate(
        &mut elaborated.env,
        "relevant_first_proof".into(),
        vec![],
        proof_ty.clone(),
    )
    .expect("open proof admits");
    let proof_sigma = Term::sigma(proof_ty, Term::const_(int_id, vec![]));
    let proof_pair = Term::pair(Term::const_(hole, vec![]), int(8));
    ken_kernel::check(&elaborated.env, &Context::new(), &proof_pair, &proof_sigma)
        .expect("kernel checks proof-first relevant pair");
    let proof_pair_id = declare_def(
        &mut elaborated.env,
        vec![],
        proof_sigma.clone(),
        proof_pair.clone(),
    )
    .expect("proof-first pair admits");
    let proof_package = crate::package(
        &elaborated.env,
        &[
            (int_id, "Int"),
            (hole, "proof"),
            (proof_pair_id, "proof_pair"),
        ],
        &[proof_pair_id],
    );
    let target = sym("proof_pair");
    let lowered = native_body(&proof_package, &target, &[target.clone()]);
    let plan = &proof_package.artifact.semantic.omega_erasure_plans[&target];
    assert!(
        plan.collapsed_sigmas.is_empty(),
        "a computational codomain retains its Σ pair"
    );
    assert_eq!(plan.erased_subterms, BTreeSet::from([1]));
    let mut store = EvalStore::for_prelude(&elaborated.prelude_env);
    let result = eval_checked(&proof_pair, &proof_sigma, &elaborated.env, &mut store)
        .expect("interpreter retains proof-first relevant pair");
    assert!(
        matches!(&result, EvalVal::Pair { fst, snd, .. }
        if matches!(&**fst, EvalVal::Neutral)
            && matches!(&**snd, EvalVal::Int(8))),
        "observed: {result:?}"
    );
    assert!(
        matches!(&lowered, RuntimeExpr::Record { fields }
        if fields.len() == 1 && fields[0].0 == "second"
            && matches!(&fields[0].1, RuntimeExpr::Value(RuntimeValue::Int(value)) if *value == 8.into())),
        "the erased first field has no slot, and the second keeps its name: {lowered:?}"
    );
    assert_eq!(
        observed(&lowered),
        RuntimeObservation::Returned(RuntimeGroundValue::Record {
            fields: vec![("second".into(), RuntimeGroundValue::Int(8.into()))],
        })
    );

    // The same checked pair, not an unrelated hand-built record: its second
    // projection must be admitted and address the surviving field by name.
    let second = Term::proj2(Term::const_(proof_pair_id, vec![]));
    let second_id = declare_def(&mut elaborated.env, vec![], int_ty.clone(), second.clone())
        .expect("checked second projection admits");
    let projected = crate::package(
        &elaborated.env,
        &[
            (int_id, "Int"),
            (hole, "proof"),
            (proof_pair_id, "proof_pair"),
            (second_id, "second"),
        ],
        &[proof_pair_id, second_id],
    );
    assert_eq!(
        observed(&native_body(
            &projected,
            &sym("second"),
            &[sym("second"), target.clone()],
        )),
        RuntimeObservation::Returned(RuntimeGroundValue::Int(8.into()))
    );
    assert!(matches!(
        eval_checked(&second, &int_ty, &elaborated.env, &mut store)
            .expect("typed second projection"),
        EvalVal::Int(8)
    ));

    // The first projection is Ω-typed, so it must be erased before any
    // decoder can emit a Project("first") on the omitted field.
    let first = Term::proj1(Term::const_(proof_pair_id, vec![]));
    let first_type = Term::Eq(Box::new(int_ty.clone()), Box::new(int(7)), Box::new(int(7)));
    let first_id = declare_def(&mut elaborated.env, vec![], first_type, first)
        .expect("checked proof projection admits");
    let first_package = crate::package(
        &elaborated.env,
        &[
            (int_id, "Int"),
            (hole, "proof"),
            (proof_pair_id, "proof_pair"),
            (first_id, "first"),
        ],
        &[proof_pair_id, first_id],
    );
    assert!(
        first_package.artifact.semantic.omega_erasure_plans[&sym("first")]
            .erased_subterms
            .contains(&0)
    );

    // Ω in the second slot collapses the entire Sigma, rather than creating
    // a retained StructuralPair with a missing second field.
    let subset = Term::sigma(
        int_ty.clone(),
        Term::Eq(
            Box::new(int_ty.clone()),
            Box::new(Term::var(0)),
            Box::new(Term::var(0)),
        ),
    );
    let subset_id = declare_def(
        &mut elaborated.env,
        vec![],
        subset,
        Term::pair(int(7), Term::const_(hole, vec![])),
    )
    .expect("proof-second Sigma admits");
    let subset_package = crate::package(
        &elaborated.env,
        &[(int_id, "Int"), (hole, "proof"), (subset_id, "subset")],
        &[subset_id],
    );
    let subset_plan = &subset_package.artifact.semantic.omega_erasure_plans[&sym("subset")];
    assert_eq!(subset_plan.collapsed_sigmas, BTreeSet::from([0]));
    assert_eq!(
        observed(&native_body(
            &subset_package,
            &sym("subset"),
            &[sym("subset")]
        )),
        RuntimeObservation::Returned(RuntimeGroundValue::Int(7.into()))
    );
}

#[test]
fn relevant_sigma_second_projection_from_a_checked_variable_keeps_its_field() {
    // Durable invariant (47 §1, 42 §3.2). MEASURED: a lambda whose
    // argument is proof-first Sigma projects its computational second field
    // through a checked variable and a native call, returning Int 8.
    // CLAIMED: the variable-base projection uses the same no-first-slot
    // layout as the direct-declaration case. THE GAP: the call must pass the
    // checked pair through the executable argument route, not inline 8.
    let mut elaborated = ElabEnv::new().expect("prelude admits");
    let int_id = elaborated.globals["Int"];
    let int_ty = Term::const_(int_id, vec![]);
    let proof_ty = Term::Eq(Box::new(int_ty.clone()), Box::new(int(7)), Box::new(int(7)));
    let hole = declare_postulate(
        &mut elaborated.env,
        "variable_sigma_proof".into(),
        vec![],
        proof_ty.clone(),
    )
    .expect("open proof admits");
    let sigma = Term::sigma(proof_ty, int_ty.clone());
    let pair_id = declare_def(
        &mut elaborated.env,
        vec![],
        sigma.clone(),
        Term::pair(Term::const_(hole, vec![]), int(8)),
    )
    .expect("proof-first pair admits");
    let accessor_ty = Term::pi(sigma.clone(), int_ty.clone());
    let accessor_id = declare_def(
        &mut elaborated.env,
        vec![],
        accessor_ty,
        Term::lam(sigma, Term::proj2(Term::var(0))),
    )
    .expect("checked variable projection admits");
    let call = Term::app(
        Term::const_(accessor_id, vec![]),
        Term::const_(pair_id, vec![]),
    );
    let call_id = declare_def(&mut elaborated.env, vec![], int_ty.clone(), call.clone())
        .expect("accessor call admits");
    let package = crate::package(
        &elaborated.env,
        &[
            (int_id, "Int"),
            (hole, "proof"),
            (pair_id, "pair"),
            (accessor_id, "accessor"),
            (call_id, "call"),
        ],
        &[pair_id, accessor_id, call_id],
    );
    assert_eq!(
        observed(&native_body(
            &package,
            &sym("call"),
            &[sym("call"), sym("accessor"), sym("pair")],
        )),
        RuntimeObservation::Returned(RuntimeGroundValue::Int(8.into()))
    );
    let mut store = EvalStore::for_prelude(&elaborated.prelude_env);
    assert!(matches!(
        eval_checked(&call, &int_ty, &elaborated.env, &mut store).expect("typed accessor call"),
        EvalVal::Int(8)
    ));
}

#[test]
fn a_sigma_behind_a_bare_name_projects_by_its_delivered_body_only() {
    // Durable invariant (46 §1.2 and §4, 47 §1). MEASURED: the second part of
    // a pair whose type is a kernel-checked name of a Sigma gives Int 8, as it
    // does for the type written out; the same package without the declaration
    // of that name refuses the projection. CLAIMED: no unchecked unfolding
    // extends this native projection route. THE GAP: the checked package must
    // carry the alias-typed declaration's real canonical type.
    let mut elaborated = ElabEnv::new().expect("prelude admits");
    let int_id = elaborated.globals["Int"];
    let int_ty = Term::const_(int_id, vec![]);
    let proof_ty = Term::Eq(Box::new(int_ty.clone()), Box::new(int(7)), Box::new(int(7)));
    let hole = declare_postulate(
        &mut elaborated.env,
        "alias_sigma_proof".into(),
        vec![],
        proof_ty.clone(),
    )
    .expect("open proof admits");
    let sigma_alias = declare_def(
        &mut elaborated.env,
        vec![],
        Term::Type(ken_kernel::Level::zero()),
        Term::sigma(proof_ty, int_ty.clone()),
    )
    .expect("type alias admits");
    let pair_id = declare_def(
        &mut elaborated.env,
        vec![],
        Term::const_(sigma_alias, vec![]),
        Term::pair(Term::const_(hole, vec![]), int(8)),
    )
    .expect("pair against Sigma alias admits");
    let projected = Term::proj2(Term::const_(pair_id, vec![]));
    let projected_id = declare_def(&mut elaborated.env, vec![], int_ty, projected)
        .expect("kernel checks alias projection");
    let target = sym("alias_second");
    for (bodies, delivered) in [
        (&[sigma_alias, pair_id, projected_id][..], true),
        (&[pair_id, projected_id], false),
    ] {
        let package = package(
            &elaborated.env,
            &[
                (int_id, "Int"),
                (hole, "proof"),
                (sigma_alias, "AliasSigma"),
                (pair_id, "alias_pair"),
                (projected_id, "alias_second"),
            ],
            bodies,
        );
        if delivered {
            let reached = [target.clone(), sym("alias_pair")];
            assert_eq!(
                observed(&native_body(&package, &target, &reached)),
                RuntimeObservation::Returned(RuntimeGroundValue::Int(8.into()))
            );
            continue;
        }
        let selection = CheckedCoreBodyViewSelection {
            package_identity: package.header.package_identity.clone(),
            package_core_semantic_hash: package.core_semantic_hash,
            package_artifact_hash: package.artifact_hash,
            target_symbol: target.clone(),
            reachable_declarations: BTreeSet::from([target.clone(), sym("alias_pair")]),
            external_symbols: BTreeSet::new(),
            dependency_semantic_hashes: BTreeMap::new(),
        };
        assert!(matches!(
            checked_core_declaration_body_view(&package, &selection, &target),
            Err(CheckedCoreBodyViewError::UnsupportedRecordProjectionShape { symbol, .. })
                if symbol == target
        ));
    }
}

#[test]
fn alias_hidden_proof_argument_erases_binder_and_application_slot() {
    // Promise class: durable invariant (42 §3.2, 46 §4).
    // MEASURED: an alias-hidden Eq hole is never evaluated, and the native
    // callee has zero runtime parameters. CLAIMED: erasure is keyed on Ω sort
    // rather than Eq or refl spelling. THE GAP: both target and callee plans
    // are selected from the same checked environment.
    let mut elaborated = ElabEnv::new().expect("prelude admits");
    let int_id = elaborated.globals["Int"];
    let int_ty = Term::const_(int_id, vec![]);
    let eq = Term::Eq(Box::new(int_ty.clone()), Box::new(int(7)), Box::new(int(7)));
    let alias = declare_def(
        &mut elaborated.env,
        vec![],
        Term::Omega(ken_kernel::Level::zero()),
        eq,
    )
    .expect("alias proposition admits");
    let p = Term::const_(alias, vec![]);
    let hole = declare_postulate(
        &mut elaborated.env,
        "opaque_proof".into(),
        vec![],
        p.clone(),
    )
    .expect("typed proof hole");
    // The returned subset proof is the bound variable. If the interpreter
    // unfolds `f` without its plan, this result stays a pair (or Unknown)
    // instead of the carrier; the variable arm is independently observable.
    let subset = Term::sigma(
        int_ty.clone(),
        Term::Eq(
            Box::new(int_ty.clone()),
            Box::new(Term::var(0)),
            Box::new(Term::var(0)),
        ),
    );
    let f_ty = Term::pi(p.clone(), subset.clone());
    let f = declare_def(
        &mut elaborated.env,
        vec![],
        f_ty.clone(),
        Term::lam(p.clone(), Term::pair(int(7), Term::var(0))),
    )
    .expect("proof lambda returning subset pair admits");
    let g = declare_def(
        &mut elaborated.env,
        vec![],
        f_ty,
        Term::lam(p.clone(), Term::app(Term::const_(f, vec![]), Term::var(0))),
    )
    .expect("proof variable passed into another binder admits");
    let call = Term::app(Term::const_(g, vec![]), Term::const_(hole, vec![]));
    let target = declare_def(&mut elaborated.env, vec![], subset.clone(), call.clone())
        .expect("proof application admits");
    let package = package(
        &elaborated.env,
        &[
            (int_id, "Int"),
            (alias, "AliasP"),
            (hole, "hole"),
            (f, "f"),
            (g, "g"),
            (target, "target"),
        ],
        &[alias, f, g, target],
    );
    assert_eq!(
        package.artifact.semantic.omega_erasure_plans[&sym("f")].erased_binders,
        BTreeSet::from([0])
    );
    assert_eq!(
        package.artifact.semantic.omega_erasure_plans[&sym("g")].erased_binders,
        BTreeSet::from([0])
    );
    assert!(package.artifact.semantic.omega_erasure_plans[&sym("g")]
        .erased_subterms
        .contains(&4)); // the variable argument, not `refl`
    assert!(
        package.artifact.semantic.omega_erasure_plans[&sym("target")]
            .erased_subterms
            .contains(&2)
    ); // the open hole at the alias
    let selected = vec![sym("target"), sym("g"), sym("f")];
    let lowered = native_body(&package, &sym("f"), &selected);
    assert!(matches!(lowered, RuntimeExpr::Closure { params, .. } if params.is_empty()));
    assert_eq!(
        observed(&native_body(&package, &sym("target"), &selected)),
        RuntimeObservation::Returned(RuntimeGroundValue::Int(7.into()))
    );
    let mut store = EvalStore::for_prelude(&elaborated.prelude_env);
    assert!(matches!(
        eval_checked(&call, &subset, &elaborated.env, &mut store).expect("typed interpreter"),
        EvalVal::Int(7)
    ));
}

#[test]
fn interpreter_projection_paths_use_erased_transparent_bodies() {
    // Promise class: durable invariant (42 §3.2, 46 §4).
    // MEASURED: a nested checked subset carrier survives both a transparent
    // accessor through an identity call and a direct projection of a global.
    // CLAIMED: projection fast paths inspect the same cached erased bodies as
    // ordinary Const unfolding. THE GAP: the caller and the callee must both
    // use the same checked environment; the two arms are pinned separately.
    let mut elaborated = ElabEnv::new().expect("prelude admits");
    let int_ty = Term::const_(elaborated.globals["Int"], vec![]);
    let proof_ty = Term::Eq(Box::new(int_ty.clone()), Box::new(int(7)), Box::new(int(7)));
    let hole = declare_postulate(&mut elaborated.env, "nested_proof".into(), vec![], proof_ty)
        .expect("open proof is checked");
    let subset = Term::sigma(
        int_ty.clone(),
        Term::Eq(
            Box::new(int_ty.clone()),
            Box::new(Term::var(0)),
            Box::new(Term::var(0)),
        ),
    );
    let source_ty = Term::sigma(int_ty.clone(), subset);
    let source = declare_def(
        &mut elaborated.env,
        vec![],
        source_ty.clone(),
        Term::pair(int(1), Term::pair(int(7), Term::const_(hole, vec![]))),
    )
    .expect("nested subset source admits");
    let identity = declare_def(
        &mut elaborated.env,
        vec![],
        Term::pi(source_ty.clone(), source_ty.clone()),
        Term::lam(source_ty.clone(), Term::var(0)),
    )
    .expect("checked wrapper admits");
    let accessor = declare_def(
        &mut elaborated.env,
        vec![],
        Term::pi(source_ty.clone(), int_ty.clone()),
        Term::lam(source_ty, Term::proj1(Term::proj2(Term::var(0)))),
    )
    .expect("nested carrier accessor admits");
    let source_ref = Term::const_(source, vec![]);
    let wrapped = Term::app(
        Term::const_(accessor, vec![]),
        Term::app(Term::const_(identity, vec![]), source_ref.clone()),
    );
    let directly_projected = Term::proj1(Term::proj2(source_ref));
    let mut store = EvalStore::for_prelude(&elaborated.prelude_env);
    assert!(matches!(
        eval_checked(&wrapped, &int_ty, &elaborated.env, &mut store)
            .expect("checked accessor through wrapper"),
        EvalVal::Int(7)
    ));
    assert!(matches!(
        eval_checked(&directly_projected, &int_ty, &elaborated.env, &mut store)
            .expect("checked projection of global"),
        EvalVal::Int(7)
    ));
}
