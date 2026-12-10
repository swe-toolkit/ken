//! Nested-inductive contract-point-4 conformance.
//!
//! Binds exactly these cases from
//! `conformance/kernel/inductive/seed-nested.md`:
//! - `nested-ds9-shapes-admitted`, `nested-fresh-carrier-admitted`, and
//!   `nested-positive-chain-composes`;
//! - `nested-negative-under-positive` and
//!   `nested-negative-transparent-sigma-control` (AC-K5);
//! - `nested-unknown-head-rejected` and `nested-nonpositive-rejected`
//!   (AC-K6–AC-K7);
//! - `nested-direct-and-wstyle-controls-unchanged` (AC-K8).
//!
//! `nested-size-uses-lift` and both structural-result selector sorts execute in
//! the elaborator's full-pipeline bindings. The durable unary `ProofWrap`
//! positive also passes its generated `All^Omega` method's kernel re-check. The
//! remaining dependent-motive gap is narrower: the committed binary `ProofJoin`
//! transition sentinel reaches both residual associations and selectors, then
//! requires the exact final method-recheck type mismatch. This positivity file
//! does not claim the eventual binary positive.
//!
//! Exact executing bindings:
//! - `nested-ds9-shapes-admitted` ->
//!   `checked_transparent_sigma_aliases_admit_renamed_nested_paths`;
//! - `nested-fresh-carrier-admitted` and `nested-positive-chain-composes` ->
//!   `seed_fresh_bag_rose_and_deep_paths_admit_structurally`;
//! - `nested-negative-under-positive` ->
//!   `seed_negative_under_fresh_positive_bag_rejects_only_inner_arrow`;
//! - `nested-negative-transparent-sigma-control` ->
//!   `checked_transparent_sigma_alias_rejects_inner_arrow_negative`;
//! - `nested-unknown-head-rejected` ->
//!   `seed_bound_head_is_unknown_and_rejected`;
//! - `nested-nonpositive-rejected` ->
//!   `nested_negative_unknown_and_non_positive_paths_reject_separately`;
//! - `nested-direct-and-wstyle-controls-unchanged` -> the unchanged
//!   `acceptance.rs` direct controls and `k1p5_wstyle.rs` suite.

use ken_kernel::env::PrimReduction;
use ken_kernel::inductive::{derive_parameter_polarities, iota_reduct, method_type, peel_pi};
use ken_kernel::subst::weaken;
use ken_kernel::{
    check, declare_def, declare_inductive, declare_primitive, infer, whnf, ConstructorDecl,
    Context, CtorSpec, GlobalEnv, GlobalId, InductiveDecl, InductiveSpec, KernelError, Level,
    ParameterPolarity, Term,
};

fn ty0() -> Term {
    Term::Type(Level::zero())
}

fn former(id: GlobalId) -> Term {
    Term::indformer(id, vec![])
}

fn constructor(id: GlobalId) -> Term {
    Term::constructor(id, vec![])
}

fn app2(function: Term, first: Term, second: Term) -> Term {
    Term::app(Term::app(function, first), second)
}

fn declare_bool(env: &mut GlobalEnv) -> GlobalId {
    declare_inductive(env, |_| InductiveSpec {
        level_params: vec![],
        params: vec![],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![
            CtorSpec {
                args: vec![],
                target_indices: vec![],
            },
            CtorSpec {
                args: vec![],
                target_indices: vec![],
            },
        ],
    })
    .expect("Bool")
}

fn declare_list(env: &mut GlobalEnv) -> GlobalId {
    declare_inductive(env, |list| InductiveSpec {
        level_params: vec![],
        params: vec![ty0()],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![
            CtorSpec {
                args: vec![],
                target_indices: vec![],
            },
            CtorSpec {
                args: vec![Term::var(0), Term::app(former(list), Term::var(1))],
                target_indices: vec![],
            },
        ],
    })
    .expect("List")
}

fn declare_product_alias(env: &mut GlobalEnv) -> GlobalId {
    declare_def(
        env,
        vec![],
        Term::pi(ty0(), Term::pi(ty0(), ty0())),
        Term::lam(
            ty0(),
            Term::lam(ty0(), Term::sigma(Term::var(1), Term::var(1))),
        ),
    )
    .expect("checked transparent non-dependent Sigma alias")
}

fn declare_pair(env: &mut GlobalEnv) -> GlobalId {
    declare_inductive(env, |_| InductiveSpec {
        level_params: vec![],
        params: vec![ty0(), ty0()],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![CtorSpec {
            args: vec![Term::var(1), Term::var(1)],
            target_indices: vec![],
        }],
    })
    .expect("Pair")
}

fn declare_box(env: &mut GlobalEnv) -> GlobalId {
    declare_inductive(env, |_| InductiveSpec {
        level_params: vec![],
        params: vec![ty0()],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![CtorSpec {
            args: vec![Term::var(0)],
            target_indices: vec![],
        }],
    })
    .expect("Box")
}

fn declare_bag(env: &mut GlobalEnv) -> GlobalId {
    declare_inductive(env, |bag| InductiveSpec {
        level_params: vec![],
        params: vec![ty0()],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![
            CtorSpec {
                args: vec![],
                target_indices: vec![],
            },
            CtorSpec {
                args: vec![Term::var(0)],
                target_indices: vec![],
            },
            CtorSpec {
                args: vec![
                    Term::app(former(bag), Term::var(0)),
                    Term::app(former(bag), Term::var(1)),
                ],
                target_indices: vec![],
            },
        ],
    })
    .expect("Bag")
}

fn declare_wrap(env: &mut GlobalEnv) -> GlobalId {
    declare_inductive(env, |_| InductiveSpec {
        level_params: vec![],
        params: vec![ty0()],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![CtorSpec {
            args: vec![Term::var(0)],
            target_indices: vec![],
        }],
    })
    .expect("Wrap")
}

fn positivity_error(result: Result<GlobalId, KernelError>) -> String {
    match result {
        Err(KernelError::PositivityViolation(message)) => message,
        Err(other) => panic!("expected PositivityViolation, got {other}"),
        Ok(id) => panic!("expected rejection, admitted {id:?}"),
    }
}

#[test]
fn declared_positive_paths_admit_list_pair_and_fresh_container_nesting() {
    // Durable invariant / normative compatibility vector (AC-K1/AC-K2): the
    // rule follows recorded polarity, including a newly declared former.
    let mut env = GlobalEnv::new();
    let bool_id = declare_bool(&mut env);
    let list = declare_list(&mut env);
    let pair = declare_pair(&mut env);
    let fresh = declare_box(&mut env);
    let composed = declare_inductive(&mut env, |_| InductiveSpec {
        level_params: vec![],
        params: vec![ty0()],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![CtorSpec {
            args: vec![Term::app(former(fresh), Term::var(0))],
            target_indices: vec![],
        }],
    })
    .expect("positive composition");
    assert_eq!(
        env.inductive(composed).unwrap().parameter_polarities,
        vec![ParameterPolarity::StrictlyPositive]
    );

    let nested = declare_inductive(&mut env, |json| InductiveSpec {
        level_params: vec![],
        params: vec![],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![
            CtorSpec {
                args: vec![],
                target_indices: vec![],
            },
            CtorSpec {
                args: vec![Term::app(former(list), former(json))],
                target_indices: vec![],
            },
            CtorSpec {
                args: vec![Term::app(
                    former(list),
                    app2(former(pair), former(bool_id), former(json)),
                )],
                target_indices: vec![],
            },
            CtorSpec {
                args: vec![Term::app(former(fresh), former(json))],
                target_indices: vec![],
            },
            CtorSpec {
                args: vec![Term::app(former(composed), former(json))],
                target_indices: vec![],
            },
        ],
    })
    .expect("all declared-positive paths admit nesting");

    let declaration = env.inductive(nested).expect("nested declaration");
    assert_eq!(declaration.constructors.len(), 5);
}

#[test]
fn checked_transparent_sigma_aliases_admit_renamed_nested_paths() {
    // Durable invariant (AC-K1): checked transparent definitions expose the
    // primitive Sigma positivity rule. Distinct names with the same body must
    // produce the same verdict; an inductive-parameter path does not bind this.
    let mut env = GlobalEnv::new();
    let bool_id = declare_bool(&mut env);
    let list = declare_list(&mut env);
    let product = declare_product_alias(&mut env);
    let renamed_product = declare_product_alias(&mut env);
    assert_ne!(product, renamed_product);
    assert!(env.transparent_body(product).is_some());
    assert!(env.transparent_body(renamed_product).is_some());

    let nested = declare_inductive(&mut env, |json| InductiveSpec {
        level_params: vec![],
        params: vec![],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![
            CtorSpec {
                args: vec![],
                target_indices: vec![],
            },
            CtorSpec {
                args: vec![Term::app(former(list), former(json))],
                target_indices: vec![],
            },
            CtorSpec {
                args: vec![Term::app(
                    former(list),
                    app2(Term::const_(product, vec![]), former(bool_id), former(json)),
                )],
                target_indices: vec![],
            },
            CtorSpec {
                args: vec![Term::app(
                    former(list),
                    app2(
                        Term::const_(renamed_product, vec![]),
                        former(bool_id),
                        former(json),
                    ),
                )],
                target_indices: vec![],
            },
        ],
    })
    .expect("transparent Sigma aliases admit both renamed nested paths");

    assert_eq!(env.inductive(nested).unwrap().constructors.len(), 4);
}

#[test]
fn seed_fresh_bag_rose_and_deep_paths_admit_structurally() {
    // Durable invariant (AC-K2): fresh names work because their recorded
    // parameter polarity composes. Bag/Rose covers the named seed carrier;
    // Deep prevents a one-former traversal cap from hiding behind that case.
    let mut env = GlobalEnv::new();
    let bag = declare_bag(&mut env);
    assert_eq!(
        env.inductive(bag).unwrap().parameter_polarities,
        vec![ParameterPolarity::StrictlyPositive]
    );

    let rose = declare_inductive(&mut env, |rose| InductiveSpec {
        level_params: vec![],
        params: vec![],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![
            CtorSpec {
                args: vec![],
                target_indices: vec![],
            },
            CtorSpec {
                args: vec![Term::app(former(bag), former(rose))],
                target_indices: vec![],
            },
        ],
    })
    .expect("fresh Bag Rose path admits");
    assert_eq!(env.inductive(rose).unwrap().constructors.len(), 2);

    let wrap = declare_wrap(&mut env);
    let deep = declare_inductive(&mut env, |deep| InductiveSpec {
        level_params: vec![],
        params: vec![],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![CtorSpec {
            args: vec![Term::app(
                former(bag),
                Term::app(former(wrap), former(deep)),
            )],
            target_indices: vec![],
        }],
    })
    .expect("two fresh positive carrier positions compose");
    assert_eq!(env.inductive(deep).unwrap().constructors.len(), 1);
}

#[test]
fn seed_bound_head_is_unknown_and_rejected() {
    // Durable invariant (AC-K6): a bound F has no declaration-backed polarity.
    let mut env = GlobalEnv::new();
    let unknown = declare_inductive(&mut env, |family| InductiveSpec {
        level_params: vec![],
        params: vec![Term::pi(ty0(), ty0())],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![CtorSpec {
            args: vec![Term::app(
                Term::var(0),
                Term::app(former(family), Term::var(0)),
            )],
            target_indices: vec![],
        }],
    });
    assert!(positivity_error(unknown).contains("non-strictly-positive"));
}

#[test]
fn seed_negative_under_fresh_positive_bag_rejects_only_inner_arrow() {
    // Durable discriminating pair (AC-K5): the same fresh Bag path accepts a
    // direct recursive payload and rejects only when that payload is negative.
    let mut env = GlobalEnv::new();
    let empty = declare_inductive(&mut env, |_| InductiveSpec {
        level_params: vec![],
        params: vec![],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![],
    })
    .expect("Empty");
    let bag = declare_bag(&mut env);

    declare_inductive(&mut env, |good| InductiveSpec {
        level_params: vec![],
        params: vec![],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![CtorSpec {
            args: vec![Term::app(former(bag), former(good))],
            target_indices: vec![],
        }],
    })
    .expect("Bag Good positive control");

    let bad = declare_inductive(&mut env, |bad| InductiveSpec {
        level_params: vec![],
        params: vec![],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![CtorSpec {
            args: vec![Term::app(former(bag), Term::pi(former(bad), former(empty)))],
            target_indices: vec![],
        }],
    });
    assert!(positivity_error(bad).contains("non-strictly-positive"));
}

#[test]
fn checked_transparent_sigma_alias_rejects_inner_arrow_negative() {
    // Durable discriminating pairs (AC-K5): the same checked transparent Sigma
    // alias accepts a direct recursive component and rejects the occurrence in
    // an inner arrow domain, independently in each Sigma component. This reaches
    // head WHNF and both component descents, not former polarity data.
    let mut env = GlobalEnv::new();
    let empty = declare_inductive(&mut env, |_| InductiveSpec {
        level_params: vec![],
        params: vec![],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![],
    })
    .expect("Empty");
    let unit = declare_inductive(&mut env, |_| InductiveSpec {
        level_params: vec![],
        params: vec![],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![CtorSpec {
            args: vec![],
            target_indices: vec![],
        }],
    })
    .expect("Unit");
    let product = declare_product_alias(&mut env);
    assert!(env.transparent_body(product).is_some());

    declare_inductive(&mut env, |good| InductiveSpec {
        level_params: vec![],
        params: vec![],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![CtorSpec {
            args: vec![app2(
                Term::const_(product, vec![]),
                former(good),
                former(unit),
            )],
            target_indices: vec![],
        }],
    })
    .expect("Product Good Unit positive control");

    let bad = declare_inductive(&mut env, |bad| InductiveSpec {
        level_params: vec![],
        params: vec![],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![CtorSpec {
            args: vec![app2(
                Term::const_(product, vec![]),
                Term::pi(former(bad), former(empty)),
                former(unit),
            )],
            target_indices: vec![],
        }],
    });
    assert!(positivity_error(bad).contains("non-strictly-positive"));

    declare_inductive(&mut env, |good| InductiveSpec {
        level_params: vec![],
        params: vec![],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![CtorSpec {
            args: vec![app2(
                Term::const_(product, vec![]),
                former(unit),
                former(good),
            )],
            target_indices: vec![],
        }],
    })
    .expect("Product Unit Good positive control");

    let bad = declare_inductive(&mut env, |bad| InductiveSpec {
        level_params: vec![],
        params: vec![],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![CtorSpec {
            args: vec![app2(
                Term::const_(product, vec![]),
                former(unit),
                Term::pi(former(bad), former(empty)),
            )],
            target_indices: vec![],
        }],
    });
    assert!(positivity_error(bad).contains("non-strictly-positive"));
}

#[test]
fn nested_negative_unknown_and_non_positive_paths_reject_separately() {
    // Durable invariants (AC-K5/6/7): three different fail-closed boundaries.
    let mut env = GlobalEnv::new();
    let bool_id = declare_bool(&mut env);
    let list = declare_list(&mut env);
    let opaque = declare_primitive(
        &mut env,
        vec![],
        Term::pi(ty0(), ty0()),
        PrimReduction::OpaqueType,
    )
    .expect("opaque unary former");
    let contra = declare_inductive(&mut env, |_| InductiveSpec {
        level_params: vec![],
        params: vec![ty0()],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![CtorSpec {
            args: vec![Term::pi(Term::var(0), former(bool_id))],
            target_indices: vec![],
        }],
    })
    .expect("contravariant carrier declaration");
    assert_eq!(
        env.inductive(contra).unwrap().parameter_polarities,
        vec![ParameterPolarity::NonPositive]
    );

    let nested_negative = declare_inductive(&mut env, |bad| InductiveSpec {
        level_params: vec![],
        params: vec![],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![CtorSpec {
            args: vec![Term::app(
                former(list),
                Term::pi(former(bad), former(bool_id)),
            )],
            target_indices: vec![],
        }],
    });
    assert!(positivity_error(nested_negative).contains("non-strictly-positive"));

    let unknown = declare_inductive(&mut env, |bad| InductiveSpec {
        level_params: vec![],
        params: vec![],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![CtorSpec {
            args: vec![Term::app(Term::const_(opaque, vec![]), former(bad))],
            target_indices: vec![],
        }],
    });
    assert!(positivity_error(unknown).contains("non-strictly-positive"));

    let non_positive = declare_inductive(&mut env, |bad| InductiveSpec {
        level_params: vec![],
        params: vec![],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![CtorSpec {
            args: vec![Term::app(former(contra), former(bad))],
            target_indices: vec![],
        }],
    });
    assert!(positivity_error(non_positive).contains("non-strictly-positive"));
}

fn polarity_fixture(
    params: Vec<Term>,
    indices: Vec<Term>,
    args: Vec<Term>,
    target_indices: Vec<Term>,
) -> InductiveDecl {
    InductiveDecl {
        id: GlobalId(900),
        level_params: vec![],
        params,
        parameter_polarities: vec![],
        indices,
        level: Level::zero(),
        constructors: vec![ConstructorDecl {
            id: GlobalId(901),
            args,
            target_indices,
            type_: ty0(),
            recursive_positions: vec![],
        }],
        former_type: ty0(),
    }
}

#[test]
fn polarity_producer_covers_all_four_positions_with_independent_mutations() {
    // Durable invariant (D1b/D2 gate): each position independently changes the
    // record. These four mutations are the controls, not four spellings of one.
    let argument = polarity_fixture(vec![ty0()], vec![], vec![Term::var(0)], vec![]);
    assert_eq!(
        derive_parameter_polarities(&GlobalEnv::new(), &argument),
        vec![ParameterPolarity::StrictlyPositive]
    );
    let mut argument_mutation = argument.clone();
    argument_mutation.constructors[0].args[0] = Term::pi(Term::var(0), ty0());
    assert_eq!(
        derive_parameter_polarities(&GlobalEnv::new(), &argument_mutation),
        vec![ParameterPolarity::NonPositive]
    );

    let target = polarity_fixture(vec![ty0()], vec![ty0()], vec![], vec![Term::var(0)]);
    assert_eq!(
        derive_parameter_polarities(&GlobalEnv::new(), &target),
        vec![ParameterPolarity::NonPositive]
    );
    let mut target_mutation = target.clone();
    target_mutation.constructors[0].target_indices.clear();
    assert_eq!(
        derive_parameter_polarities(&GlobalEnv::new(), &target_mutation),
        vec![ParameterPolarity::StrictlyPositive]
    );

    let index = polarity_fixture(vec![ty0()], vec![Term::var(0)], vec![], vec![]);
    assert_eq!(
        derive_parameter_polarities(&GlobalEnv::new(), &index),
        vec![ParameterPolarity::NonPositive]
    );
    let mut index_mutation = index.clone();
    index_mutation.indices[0] = ty0();
    assert_eq!(
        derive_parameter_polarities(&GlobalEnv::new(), &index_mutation),
        vec![ParameterPolarity::StrictlyPositive]
    );

    let dependent_parameter = polarity_fixture(vec![ty0(), Term::var(0)], vec![], vec![], vec![]);
    assert_eq!(
        derive_parameter_polarities(&GlobalEnv::new(), &dependent_parameter),
        vec![
            ParameterPolarity::NonPositive,
            ParameterPolarity::StrictlyPositive,
        ]
    );
    let mut parameter_mutation = dependent_parameter.clone();
    parameter_mutation.params[1] = ty0();
    assert_eq!(
        derive_parameter_polarities(&GlobalEnv::new(), &parameter_mutation),
        vec![
            ParameterPolarity::StrictlyPositive,
            ParameterPolarity::StrictlyPositive,
        ]
    );
}

#[test]
fn production_nested_lift_is_consumed_and_iota_computes() {
    // Durable invariant (AC-K3/4/14): a production-admitted nested field gets
    // one structured IH. The method consumes that binder in a checked let; if
    // the binder is removed, the same body is ill-typed. Iota supplies it and
    // the complete eliminator computes to Leaf.
    let mut env = GlobalEnv::new();
    let box_id = declare_box(&mut env);
    let family = declare_inductive(&mut env, |tree| InductiveSpec {
        level_params: vec![],
        params: vec![],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![
            CtorSpec {
                args: vec![],
                target_indices: vec![],
            },
            CtorSpec {
                args: vec![Term::app(former(box_id), former(tree))],
                target_indices: vec![],
            },
        ],
    })
    .expect("production nested family");
    let declaration = env.inductive(family).expect("nested family declaration");
    let leaf = declaration.constructors[0].id;
    let wrap = declaration.constructors[1].id;
    let box_ctor = env.inductive(box_id).unwrap().constructors[0].id;
    let family_type = former(family);
    let motive = Term::Ascript(
        Box::new(Term::lam(family_type.clone(), family_type.clone())),
        Box::new(Term::pi(family_type.clone(), ty0())),
    );
    let wrap_type =
        method_type(&env, declaration, 1, &motive, &[], &[]).expect("nested method type");
    let (domains, _) = peel_pi(&wrap_type);
    assert_eq!(domains.len(), 2, "field plus one structured IH");
    let consuming_body = Term::Let {
        ty: Box::new(weaken(&domains[1], 1)),
        val: Box::new(Term::var(0)),
        body: Box::new(constructor(leaf)),
    };
    let wrap_method = Term::lam(
        domains[0].clone(),
        Term::lam(domains[1].clone(), consuming_body.clone()),
    );
    check(&env, &Context::new(), &wrap_method, &wrap_type).expect("lift-consuming method checks");
    let missing_lift = Term::lam(domains[0].clone(), consuming_body);
    assert!(check(&env, &Context::new(), &missing_lift, &wrap_type).is_err());

    let leaf_method = constructor(leaf);
    let boxed_leaf = Term::app(
        Term::app(constructor(box_ctor), family_type.clone()),
        constructor(leaf),
    );
    let scrutinee = Term::app(constructor(wrap), boxed_leaf);
    let eliminator = Term::Elim {
        fam: family,
        level_args: vec![],
        params: vec![],
        motive: Box::new(motive),
        methods: vec![leaf_method, wrap_method],
        indices: vec![],
        scrut: Box::new(scrutinee),
    };
    infer(&env, &Context::new(), &eliminator).expect("kernel checks nested eliminator");
    assert!(
        matches!(whnf(&env, &Context::new(), &eliminator), Term::Constructor { id, .. } if id == leaf)
    );
}

#[test]
fn nested_recursive_host_composes_method_lift_and_iota() {
    // Durable invariant (14 §§3.2, 7.8, 8.5): a checked-positive path
    // remains consumable when the admitted host former is itself nested-
    // recursive. This reaches production `method_type` and the matching iota
    // construction; rejecting `RecursiveShape::Former` in host-IH extraction
    // makes the first `method_type` call fail.
    let mut env = GlobalEnv::new();
    let list = declare_list(&mut env);
    let nested = declare_inductive(&mut env, |nested| InductiveSpec {
        level_params: vec![],
        params: vec![ty0()],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![
            CtorSpec {
                args: vec![],
                target_indices: vec![],
            },
            CtorSpec {
                args: vec![Term::app(
                    former(list),
                    Term::app(former(nested), Term::var(0)),
                )],
                target_indices: vec![],
            },
        ],
    })
    .expect("nested-recursive host former");
    let outer = declare_inductive(&mut env, |outer| InductiveSpec {
        level_params: vec![],
        params: vec![],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![CtorSpec {
            args: vec![Term::app(former(nested), former(outer))],
            target_indices: vec![],
        }],
    })
    .expect("outer family through nested-recursive host");

    let outer_decl = env.inductive(outer).expect("outer declaration");
    let wrap = outer_decl.constructors[0].id;
    let nested_decl = env.inductive(nested).expect("nested declaration");
    let nested_leaf = nested_decl.constructors[0].id;
    let outer_type = former(outer);
    let motive = Term::Ascript(
        Box::new(Term::lam(outer_type.clone(), outer_type.clone())),
        Box::new(Term::pi(outer_type.clone(), ty0())),
    );
    let wrap_type = method_type(&env, outer_decl, 0, &motive, &[], &[])
        .expect("method lift composes through nested-recursive host");
    let (domains, _) = peel_pi(&wrap_type);
    assert_eq!(domains.len(), 2, "field plus composed structured IH");
    let wrap_method = Term::lam(
        domains[0].clone(),
        Term::lam(
            domains[1].clone(),
            Term::app(weaken(&constructor(wrap), 2), Term::var(1)),
        ),
    );
    check(&env, &Context::new(), &wrap_method, &wrap_type).expect("composed lifted method checks");

    let nested_outer_leaf = Term::app(constructor(nested_leaf), outer_type.clone());
    let scrutinee = Term::app(constructor(wrap), nested_outer_leaf);
    let eliminator = Term::Elim {
        fam: outer,
        level_args: vec![],
        params: vec![],
        motive: Box::new(motive),
        methods: vec![wrap_method],
        indices: vec![],
        scrut: Box::new(scrutinee.clone()),
    };
    infer(&env, &Context::new(), &eliminator)
        .expect("kernel checks composed nested-former eliminator");
    iota_reduct(
        &env,
        outer_decl,
        0,
        &[],
        &[],
        match &eliminator {
            Term::Elim { motive, .. } => motive,
            _ => unreachable!(),
        },
        match &eliminator {
            Term::Elim { methods, .. } => methods,
            _ => unreachable!(),
        },
        &[Term::app(constructor(nested_leaf), outer_type.clone())],
    )
    .expect("composed nested-former iota term is generated");
    assert_eq!(whnf(&env, &Context::new(), &eliminator), scrutinee);
}

enum OpenTreeField {
    List,
    ListOfLists,
    PiToList,
}

/// Build an eliminator with an explicit, independently constructed All domain.
/// `k : Bool` is free in the ascribed motive even though its result type
/// reduces to Bool. The nested method consumes the evidence in a checked let.
fn open_list_tree_eliminator(field: OpenTreeField) -> (GlobalEnv, Context, Term, Term) {
    use ken_kernel::AllSupportSort;

    let mut env = GlobalEnv::new();
    let boolean = former(declare_bool(&mut env));
    let list = declare_list(&mut env);
    let tree = declare_inductive(&mut env, |tree| InductiveSpec {
        level_params: vec![],
        params: vec![],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![
            CtorSpec {
                args: vec![],
                target_indices: vec![],
            },
            CtorSpec {
                args: vec![match field {
                    OpenTreeField::List => Term::app(former(list), former(tree)),
                    OpenTreeField::ListOfLists => {
                        Term::app(former(list), Term::app(former(list), former(tree)))
                    }
                    OpenTreeField::PiToList => {
                        Term::pi(boolean.clone(), Term::app(former(list), former(tree)))
                    }
                }],
                target_indices: vec![],
            },
        ],
    })
    .expect("nested tree");
    let result_family = declare_def(
        &mut env,
        vec![],
        Term::pi(boolean.clone(), ty0()),
        Term::lam(boolean.clone(), boolean.clone()),
    )
    .expect("type family depending on the outer argument syntactically");
    let tree_type = former(tree);
    let list_tree = Term::app(former(list), tree_type.clone());
    let mut ctx = Context::new();
    ctx.push(boolean.clone());
    let motive = Term::Ascript(
        Box::new(Term::lam(
            tree_type.clone(),
            Term::app(Term::const_(result_family, vec![]), Term::var(1)),
        )),
        Box::new(Term::pi(tree_type.clone(), ty0())),
    );
    let support = env
        .all_support(list, 0, AllSupportSort::Type)
        .expect("List All support");
    let all = |element, predicate, value| {
        Term::app(
            app2(
                Term::indformer(support, vec![Level::zero()]),
                element,
                predicate,
            ),
            value,
        )
    };
    let nil = constructor(env.inductive(list).unwrap().constructors[0].id);
    let nil_tree = Term::app(nil.clone(), tree_type.clone());
    let (domain, value, evidence) = match field {
        OpenTreeField::List => {
            let evidence = all(tree_type, weaken(&motive, 1), Term::var(0));
            (list_tree, nil_tree, evidence)
        }
        OpenTreeField::ListOfLists => {
            let predicate = Term::lam(
                list_tree.clone(),
                all(tree_type, weaken(&motive, 2), Term::var(0)),
            );
            let evidence = all(list_tree.clone(), predicate, Term::var(0));
            (
                Term::app(former(list), list_tree.clone()),
                Term::app(nil, list_tree),
                evidence,
            )
        }
        OpenTreeField::PiToList => {
            let evidence = Term::pi(
                boolean.clone(),
                all(
                    tree_type,
                    weaken(&motive, 2),
                    Term::app(Term::var(1), Term::var(0)),
                ),
            );
            (
                Term::pi(boolean.clone(), list_tree),
                Term::lam(boolean.clone(), nil_tree),
                evidence,
            )
        }
    };
    let branch_method = Term::lam(
        domain,
        Term::lam(
            evidence.clone(),
            Term::Let {
                ty: Box::new(weaken(&evidence, 1)),
                val: Box::new(Term::var(0)),
                body: Box::new(Term::var(3)),
            },
        ),
    );
    let branch = constructor(env.inductive(tree).unwrap().constructors[1].id);
    let elim = Term::Elim {
        fam: tree,
        level_args: vec![],
        params: vec![],
        motive: Box::new(motive),
        methods: vec![Term::var(0), branch_method],
        indices: vec![],
        scrut: Box::new(Term::app(branch, value)),
    };
    (env, ctx, boolean, elim)
}

#[test]
fn open_nested_motive_infers_before_method_type_drops_context() {
    // Durable invariant (14 §3.2). MEASURED: infer_elim accepts the checked
    // motive and the independently built All domain in the same telescope.
    // CLAIMED: a free motive variable survives method-type construction.
    // THE GAP: one unindexed List carrier and a Type-valued motive.
    let (env, ctx, boolean, elim) = open_list_tree_eliminator(OpenTreeField::List);
    let inferred = infer(&env, &ctx, &elim).expect("open nested eliminator infers");
    assert!(ken_kernel::convert_type(&env, &ctx, &inferred, &boolean));
}

#[test]
fn open_nested_motive_iota_converts_to_the_captured_value() {
    // Durable invariant (14 §7.8). MEASURED: conversion at Bool reduces the
    // nested eliminator to k (so proof irrelevance cannot answer for iota).
    // CLAIMED: demanded Former evidence is constructed in the open context.
    // THE GAP: this consumes one List lift; it is not a Pi or Sigma lift pin.
    let (env, ctx, boolean, elim) = open_list_tree_eliminator(OpenTreeField::List);
    let normal_head = whnf(&env, &ctx, &elim);
    assert!(
        ken_kernel::convert(&env, &ctx, &boolean, &elim, &Term::var(0)),
        "open nested iota must reduce to k, got {normal_head:?}"
    );
}

#[test]
fn open_nested_iota_extends_the_generated_host_method_context() {
    // Durable invariant (14 §7.8). MEASURED: the second List lift can check its
    // generated methods under the first host method's telescope. CLAIMED: the
    // recursive evidence builder keeps the insertion context. THE GAP: the
    // demanded carrier is List (List Tree), not arbitrary nested composition.
    let (env, ctx, boolean, elim) = open_list_tree_eliminator(OpenTreeField::ListOfLists);
    check(&env, &ctx, &elim, &boolean).expect("double Former elimination checks");
    assert!(
        ken_kernel::convert(&env, &ctx, &boolean, &elim, &Term::var(0)),
        "nested iota under generated host binders did not reduce"
    );
}

#[test]
fn open_nested_iota_extends_the_pi_branch_context() {
    // Durable invariant (14 §7.8). MEASURED: the List lift inside a branching
    // function checks its generated methods under the branch binder. CLAIMED:
    // the Pi term lift extends the context. THE GAP: the one-layer Pi spine
    // need not reduce a dependent codomain to discover a second Pi layer.
    let (env, ctx, boolean, elim) = open_list_tree_eliminator(OpenTreeField::PiToList);
    check(&env, &ctx, &elim, &boolean).expect("Pi-to-Former elimination checks");
    assert!(
        ken_kernel::convert(&env, &ctx, &boolean, &elim, &Term::var(0)),
        "nested iota under a Pi branch binder did not reduce"
    );
}
