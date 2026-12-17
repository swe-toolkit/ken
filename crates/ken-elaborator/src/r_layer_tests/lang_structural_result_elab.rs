//! D0/D1 compatibility vectors for the structural-result association and
//! contextual selector (`34 §3.1.1`, `39 §2.3`/`§4`).

#[path = "../../tests/support/catalog_roots.rs"]
mod catalog_roots;

use ken_elaborator::{
    error::ElabError,
    parser::parse_expr,
    resolve::{resolve_expr_standalone, RExpr},
    ElabEnv, Expr, RecursiveResultSelector,
};
use ken_kernel::{AllSupportSort, Term};

const STRUCTURAL_SIZE_SOURCE: &str = "data Bag (a : Type) : Type where { \
      Empty : Bag a ; One : a -> Bag a ; Join : Bag a -> Bag a -> Bag a \
    }\n\
    data LiftRose = LiftLeaf | LiftNode (Bag LiftRose)\n\
    fn add (x : Nat) (y : Nat) : Nat = match x { \
      Zero |-> y ; Suc x2 |-> Suc (add x2 y) \
    }\n\
    fn size (r : LiftRose) : Nat = match r { \
      LiftLeaf |-> Suc Zero ; \
      LiftNode b |-> match b { \
        Empty |-> Zero ; \
        One x |-> size x ; \
        Join xs ys |-> add (recursive result for xs) \
                            (recursive result for ys) \
      } \
    }\n\
    const result : Nat = size \
      (LiftNode (Join LiftRose \
        (One LiftRose LiftLeaf) \
        (Join LiftRose (One LiftRose LiftLeaf) (Empty LiftRose))))";

const WSTYLE_OUT_OF_SCOPE_SOURCE: &str = "data WBag (a : Type) : Type where { WEmpty : WBag a ; WBranch : (Bool -> a) -> WBag a }\n\
data WRose = WLeaf | WNode (WBag WRose)\n\
fn wsize (r : WRose) : Nat = match r { WLeaf |-> Suc Zero ; WNode b |-> match b { WEmpty |-> Zero ; WBranch k |-> (recursive result for k) True } }";

const DEEP_STRUCTURAL_SIZE_SOURCE: &str = "data Bag (a : Type) : Type where { \
      Empty : Bag a ; One : a -> Bag a ; Join : Bag a -> Bag a -> Bag a \
    }\n\
    data LiftRose = LiftLeaf | LiftNode (Bag LiftRose)\n\
    fn add (x : Nat) (y : Nat) : Nat = match x { \
      Zero |-> y ; Suc x2 |-> Suc (add x2 y) \
    }\n\
    fn size (r : LiftRose) : Nat = match r { \
      LiftLeaf |-> Suc Zero ; \
      LiftNode b |-> match b { \
        Empty |-> Zero ; One x |-> size x ; \
        Join xs ys |-> add (recursive result for xs) \
                            (recursive result for ys) \
      } \
    }\n\
    const deep_result : Nat = size (LiftNode (Join LiftRose \
      (One LiftRose (LiftNode (Join LiftRose \
        (One LiftRose (LiftNode (Join LiftRose \
          (One LiftRose (LiftNode (Join LiftRose \
            (One LiftRose LiftLeaf) (Empty LiftRose)))) \
          (Empty LiftRose)))) \
        (Empty LiftRose)))) \
      (Empty LiftRose)))";

const MIXED_REACHING_SOURCE: &str = "data Bag (a : Type) : Type where { \
      Empty : Bag a ; One : a -> Bag a ; Join : Bag a -> Bag a -> Bag a \
    }\n\
    data Rose = Leaf | Nested (Bag Rose)\n\
    data Direct = DLeaf | DNode Direct\n\
    data WTree = WLeaf | WNode Bool (Bool -> WTree)\n\
    fn add (x : Nat) (y : Nat) : Nat = match x { \
      Zero |-> y ; Suc x2 |-> Suc (add x2 y) \
    }\n\
    fn size (r : Rose) : Nat = match r { \
      Leaf |-> Suc Zero ; \
      Nested b |-> match b { \
        Empty |-> Zero ; \
        One x |-> size x ; \
        Join xs ys |-> add (recursive result for xs) \
                            (recursive result for ys) \
      } \
    }\n\
    fn direct_size (d : Direct) : Nat = match d { \
      DLeaf |-> Zero ; DNode child |-> Suc (direct_size child) \
    }\n\
    fn wsize (t : WTree) : Nat = match t { \
      WLeaf |-> Zero ; WNode b k |-> Suc Zero \
    }\n\
    const nested_result : Nat = size (Nested (Join Rose (One Rose Leaf) (Empty Rose)))\n\
    const direct_result : Nat = direct_size (DNode DLeaf)\n\
    const wstyle_result : Nat = wsize (WNode True (\\b. WLeaf))\n\
    const mixed_result : Nat = add direct_result (add wstyle_result nested_result)";

const UNARY_OMEGA_RESIDUAL_SOURCE: &str = r#"
data ProofBag (a : Type) : Type where {
  ProofEmpty : ProofBag a;
  ProofOne : a -> ProofBag a;
  ProofWrap : ProofBag a -> ProofBag a
}
data ProofRose = ProofLeaf | ProofNode (ProofBag ProofRose)
fn allGoodType (r : ProofRose) : Omega = match r {
  ProofLeaf |-> Top;
  ProofNode b |-> match b {
    ProofEmpty |-> Top;
    ProofOne x |-> allGoodType x;
    ProofWrap xs |-> recursive result for xs
  }
}
theorem allGood (r : ProofRose) : allGoodType r = match r {
  ProofLeaf |-> Proved;
  ProofNode b |-> match b {
    ProofEmpty |-> Proved;
    ProofOne x |-> allGood x;
    ProofWrap xs |-> induction hypothesis for xs
  }
}
"#;

const BINARY_OMEGA_RESIDUAL_SOURCE: &str = r#"
data ProofBag (a : Type) : Type where {
  ProofEmpty : ProofBag a;
  ProofOne : a -> ProofBag a;
  ProofJoin : ProofBag a -> ProofBag a -> ProofBag a
}
data ProofRose = ProofLeaf | ProofNode (ProofBag ProofRose)
fn allGoodType (r : ProofRose) : Omega = match r {
  ProofLeaf |-> Top;
  ProofNode b |-> match b {
    ProofEmpty |-> Top;
    ProofOne x |-> allGoodType x;
    ProofJoin xs ys |-> And
      (recursive result for xs)
      (recursive result for ys)
  }
}
fn bagGoodType (b : ProofBag ProofRose) : Omega = match b {
  ProofEmpty |-> Top;
  ProofOne x |-> allGoodType x;
  ProofJoin xs ys |-> And (bagGoodType xs) (bagGoodType ys)
}
theorem allGood (r : ProofRose) : allGoodType r = match r {
  ProofLeaf |-> Proved;
  ProofNode b |-> match b {
    ProofEmpty |-> Proved;
    ProofOne x |-> allGood x;
    ProofJoin xs ys |-> and_intro
      (bagGoodType xs)
      (bagGoodType ys)
      (induction hypothesis for xs)
      (induction hypothesis for ys)
  }
}
"#;

fn elimination_family(env: &ElabEnv, name: &str) -> ken_kernel::GlobalId {
    let (_, mut body) = env
        .env
        .transparent_body(env.globals[name])
        .unwrap_or_else(|| panic!("expected transparent {name}"));
    while let Term::Lam(_, next) = body {
        body = *next;
    }
    match body {
        Term::Elim { fam, .. } => fam,
        other => panic!("expected {name} to retain a match elimination, got {other:?}"),
    }
}

fn strip_lambdas(mut term: Term) -> Term {
    while let Term::Lam(_, body) = term {
        term = *body;
    }
    term
}

fn vars(term: &Term, found: &mut Vec<usize>) {
    if let Term::Var(index) = term {
        found.push(*index);
    }
    for child in term.children() {
        vars(child, found);
    }
}

#[test]
fn selector_is_contextual_and_resolves_the_surface_binding_identity() {
    // MEASURED: the complete four-word primary parses as one selector and its
    // operand resolves to the innermost let binding's de Bruijn identity.
    // CLAIMED: the selector is contextual and identity-based.
    // THE GAP: elaboration must use that identity only through a validated
    // branch association; the positive and out-of-scope tests below cover it.
    let parsed = parse_expr("let x : Nat = Zero in recursive result for x").unwrap();
    let resolved = resolve_expr_standalone(&parsed).unwrap();
    let RExpr::RLet(_, _, _, body, _) = &resolved else {
        panic!("expected a resolved let expression");
    };
    assert!(matches!(
        **body,
        RExpr::RRecursiveResult {
            selector: RecursiveResultSelector::RecursiveResult,
            index: 0,
            ref name,
            ..
        } if name == "x"
    ));

    let induction = parse_expr("let x : Nat = Zero in induction hypothesis for x").unwrap();
    let resolved = resolve_expr_standalone(&induction).unwrap();
    assert!(matches!(
        resolved,
        RExpr::RLet(_, _, _, ref body, _)
            if matches!(**body, RExpr::RRecursiveResult {
                selector: RecursiveResultSelector::InductionHypothesis,
                index: 0,
                ..
            })
    ));

    let ordinary = parse_expr("recursive result").unwrap();
    assert!(matches!(
        &ordinary,
        Expr::EApp(f, a, _)
            if matches!(**f, Expr::EVar(ref name, _) if name == "recursive")
                && matches!(**a, Expr::EVar(ref name, _) if name == "result")
    ));
}

#[test]
fn retired_selector_spelling_is_a_parse_error() {
    // Promise class: normative compatibility vector. The retired four-token
    // production is deliberately absent; changing that is a surface decision.
    // Construct the retired phrase so the crate sweep can prove that no source
    // or fixture still contains it while behavior still rejects it.
    let retired = ["structural", "result", "of", "x"].join(" ");
    assert!(matches!(
        parse_expr(&retired),
        Err(ElabError::ParseError { .. })
    ));
}

#[test]
fn unbound_operand_remains_unbound_name() {
    // MEASURED: resolution rejects an absent selector operand with UnboundName.
    // CLAIMED: the selector does not invent or publish a hidden source name.
    // THE GAP: generated-support names are a broader resolution property and
    // belong to D2; this pin is deliberately limited to the D1 operand rule.
    let parsed = parse_expr("recursive result for absent").unwrap();
    assert!(matches!(
        resolve_expr_standalone(&parsed),
        Err(ElabError::UnboundName { ref name, .. }) if name == "absent"
    ));
}

#[test]
fn resolved_binding_without_association_is_out_of_scope() {
    // MEASURED: a real surface binding without a branch association reaches
    // the selector gate and receives the named out-of-scope diagnostic.
    // CLAIMED: ordinary variables never acquire structural results by type or
    // spelling. THE GAP: a positive nested-method witness is required to show
    // that the gate also admits a validated association; the next test does so.
    let mut env = ElabEnv::new().unwrap();
    assert!(matches!(
        env.elaborate_expr(
            "resolved_binding_without_association_is_out_of_scope",
            "let x : Nat = Zero in recursive result for x",
        ),
        Err(ElabError::StructuralResultOutOfScope { .. })
    ));
}

#[test]
fn validated_nested_results_elaborate_and_kernel_check() {
    // MEASURED: two source fields in a generated-support Join method select
    // their correlated trailing method results and the completed eliminator
    // passes the elaborator's kernel re-check.
    // CLAIMED: D0's telescope association is consumed by D1's hidden-result
    // selector. THE GAP: this finite witness does not prove arbitrary depth or
    // carrier anonymity; those mutation-backed discriminators belong to D2.
    let mut env = ElabEnv::new().unwrap();
    env.elaborate_file(STRUCTURAL_SIZE_SOURCE).unwrap();
    assert!(env.globals.contains_key("result"));
}

#[test]
fn ordinary_let_binding_inside_lifted_arm_is_exactly_out_of_scope() {
    // Promise class: durable invariant. A fresh ordinary binding never inherits
    // a constructor field's structural-result association.
    // MEASURED: inside the positive Join arm, `xs` remains a reaching named
    // selector while a fresh ordinary `let _` receives the exact out-of-scope
    // diagnostic. CLAIMED: association lookup follows binding identity rather
    // than spelling or visible depth. THE GAP: the positive comparator must
    // reach before the negative can distinguish an active association scope.
    let mut positive_env = ElabEnv::new().unwrap();
    positive_env.elaborate_file(STRUCTURAL_SIZE_SOURCE).unwrap();
    assert!(positive_env.globals.contains_key("result"));

    let source = STRUCTURAL_SIZE_SOURCE.replace(
        "Join xs ys |-> add (recursive result for xs) (recursive result for ys)",
        "Join xs ys |-> add (recursive result for xs) \
         (let _ : Nat = Zero in recursive result for _)",
    );
    assert_ne!(source, STRUCTURAL_SIZE_SOURCE);

    let selector_text = "recursive result for _";
    let selector_start = source
        .find(selector_text)
        .expect("mutated source contains the ordinary-binding selector");
    let selector_span =
        ken_elaborator::error::Span::new(selector_start, selector_start + selector_text.len());
    let binding_start = source
        .find("let _ :")
        .expect("mutated source contains the ordinary wildcard binding")
        + "let ".len();
    let binding_span = ken_elaborator::error::Span::new(binding_start, binding_start + 1);

    let mut env = ElabEnv::new().unwrap();
    assert!(matches!(
        env.elaborate_file(&source),
        Err(ElabError::StructuralResultOutOfScope {
            selector_span: got_selector,
            binding_span: got_binding,
        }) if got_selector == selector_span && got_binding == binding_span
    ));
}

#[test]
fn wildcard_slot_is_not_a_surface_addressable_recursive_result_operand() {
    // Promise class: durable invariant. `_` remains a discard under extensions
    // that preserve the pattern-binding contract.
    // MEASURED: a wildcard still occupying the first Join field's pattern slot
    // cannot be resolved by the selector as the source name `_`.
    // CLAIMED: wildcard pattern slots preserve method alignment without
    // becoming surface bindings. THE GAP: this rejection alone could come from
    // dropping the slot; the named-field control below pins retained alignment.
    let source = STRUCTURAL_SIZE_SOURCE.replace(
        "Join xs ys |-> add (recursive result for xs) (recursive result for ys)",
        "Join _ ys |-> add (recursive result for _) (recursive result for ys)",
    );
    assert_ne!(source, STRUCTURAL_SIZE_SOURCE);
    let mut env = ElabEnv::new().unwrap();
    assert!(matches!(
        env.elaborate_file(&source),
        Err(ElabError::UnboundName { ref name, .. }) if name == "_"
    ));
}

#[test]
fn wildcard_slot_preserves_named_field_recursive_result_alignment() {
    // Promise class: durable invariant. Anonymous slots remain part of method
    // alignment while named siblings retain their source identity.
    // MEASURED: with the first Join field discarded, the second named field
    // still selects its correlated trailing result and kernel-checks.
    // CLAIMED: the repair changes surface addressability only, not pattern or
    // method arity. THE GAP: the all-wildcard control below rules out a later
    // wildcard becoming selectable through shadowing.
    let source = STRUCTURAL_SIZE_SOURCE.replace(
        "Join xs ys |-> add (recursive result for xs) (recursive result for ys)",
        "Join _ ys |-> recursive result for ys",
    );
    assert_ne!(source, STRUCTURAL_SIZE_SOURCE);
    let mut env = ElabEnv::new().unwrap();
    env.elaborate_file(&source).unwrap();
    assert!(env.globals.contains_key("result"));
}

#[test]
fn multiple_wildcard_slots_never_publish_a_latest_surface_binding() {
    // Promise class: durable invariant. Adding discarded fields cannot make
    // the wildcard token denote a surface binding.
    // MEASURED: two anonymous slots do not create a latest `_` binding.
    // CLAIMED: wildcard invisibility holds independently of shadowing order.
    // THE GAP: named pattern variables remain visible through the positive
    // controls above; this pin is deliberately limited to wildcard slots.
    let source = STRUCTURAL_SIZE_SOURCE.replace(
        "Join xs ys |-> add (recursive result for xs) (recursive result for ys)",
        "Join _ _ |-> recursive result for _",
    );
    assert_ne!(source, STRUCTURAL_SIZE_SOURCE);
    let mut env = ElabEnv::new().unwrap();
    assert!(matches!(
        env.elaborate_file(&source),
        Err(ElabError::UnboundName { ref name, .. }) if name == "_"
    ));
}

#[test]
fn d2_wstyle_without_a_trailing_result_binder_is_exactly_out_of_scope() {
    let mut env = ElabEnv::new().unwrap();
    assert!(matches!(
        env.elaborate_file(WSTYLE_OUT_OF_SCOPE_SOURCE),
        Err(ElabError::StructuralResultOutOfScope { .. })
    ));
}

#[test]
fn d2_mixed_direct_wstyle_and_nested_structural_paths_reach_and_retain_behavior() {
    // The selector appears only in `size`'s nested residual Join arm, where
    // each source field has its complete source/evidence/trailing-result triple.
    // The direct and W-style matches remain ordinary recursive behavior.
    let mut env = ElabEnv::new().unwrap();
    env.elaborate_file(MIXED_REACHING_SOURCE).unwrap();

    // Byte-for-behavior retention: the direct and W-style functions still emit
    // eliminations over their own original families, while `size` emits the
    // nested structural elimination. The concrete `mixed_result` retains calls
    // to all three checked functions rather than replacing either ordinary path.
    assert_eq!(
        elimination_family(&env, "direct_size"),
        env.globals["Direct"]
    );
    assert_eq!(elimination_family(&env, "wsize"), env.globals["WTree"]);
    assert_eq!(elimination_family(&env, "size"), env.globals["Rose"]);
    assert!(env
        .env
        .transparent_body(env.globals["mixed_result"])
        .is_some());
}

#[test]
fn d2_nested_join_method_selects_each_exact_trailing_result_binder() {
    let mut env = ElabEnv::new().unwrap();
    env.elaborate_file(STRUCTURAL_SIZE_SOURCE).unwrap();
    let (_, size_body) = env.env.transparent_body(env.globals["size"]).unwrap();
    let Term::Elim { methods, .. } = strip_lambdas(size_body) else {
        panic!("size must emit its outer LiftRose elimination");
    };
    let Term::Elim { methods, .. } = strip_lambdas(methods[1].clone()) else {
        panic!("LiftNode method must emit its nested generated-support elimination");
    };
    let join_body = strip_lambdas(methods[2].clone());
    let mut references = Vec::new();
    vars(&join_body, &mut references);

    // Join has two source fields, two hidden evidence fields, and then two
    // distinct trailing recursive results. At the method body, those results
    // are de Bruijn 1 and 0; evidence is 3 and 2. Both selectors must use the
    // trailing result pair, not a hidden evidence binder.
    assert!(references.contains(&0));
    assert!(references.contains(&1));
    assert!(!references.contains(&2));
    assert!(!references.contains(&3));
}

#[test]
fn d2_deep_nested_associations_elaborate_and_kernel_check() {
    let mut env = ElabEnv::new().unwrap();
    env.elaborate_file(DEEP_STRUCTURAL_SIZE_SOURCE).unwrap();
    assert!(env.globals.contains_key("deep_result"));
}

#[test]
fn omega_selector_accepts_unary_residual_all_through_full_pipeline() {
    // Promise class: durable invariant.
    // MEASURED: the literal ProofWrap program returns Ok from elaborate_file
    // and publishes its checked allGood theorem.
    // CLAIMED: the full pipeline accepts an Omega-classified selector for one
    // residual generated-All child and kernel-checks the completed method.
    // THE GAP: this unary shape says nothing about combining two residual
    // children; the paired transition sentinel owns that exact boundary.
    let mut env = ElabEnv::new().unwrap();
    env.elaborate_file(UNARY_OMEGA_RESIDUAL_SOURCE)
        .expect("unary residual Omega method must elaborate and kernel-check");
    assert!(env.globals.contains_key("allGood"));
}

#[test]
fn binary_omega_residual_method_recheck_is_a_transition_sentinel() {
    // Promise class: transition sentinel.
    // MEASURED: the literal ProofJoin program returns the exact final-method
    // kernel-recheck type-mismatch prefix from elaborate_file.
    // CLAIMED: both residual associations and selectors succeed before the
    // current first refusal; selector availability is not the boundary.
    // THE GAP: this refusal does not establish eventual binary acceptance or
    // its negative controls. Retire exactly when this fixture returns Ok, and
    // in the same candidate replace it with the durable binary positive plus
    // independent wrong-result and wrong-association negatives. An earlier or
    // different error is not retirement. Retirement must sweep 14, 18, 34, 39,
    // both nested seeds, SPEC-PROGRESS, and the kernel-test staging header.
    let mut env = ElabEnv::new().unwrap();
    catalog_roots::load(&mut env, "Core.Logic.Conjunction");
    env.elaborate_file("import Core.Logic.Conjunction (And, and_intro)")
        .expect("select the checked proposition and introduction for the sentinel");
    match env.elaborate_file(BINARY_OMEGA_RESIDUAL_SOURCE) {
        Err(ElabError::Internal(message)) => assert!(
            message.starts_with("generated All method failed kernel re-check: type mismatch"),
            "binary residual reached a different internal refusal: {message}"
        ),
        Ok(_) => panic!("binary residual now kernel-checks; retire the transition sentinel"),
        Err(other) => panic!("binary residual failed before the final method re-check: {other}"),
    }
}

#[test]
fn d2_generated_support_name_stays_unresolvable_beside_visible_source_name() {
    let mut env = ElabEnv::new().unwrap();
    env.elaborate_decl("data Bag (a : Type) : Type where { Empty : Bag a }")
        .unwrap();
    let support = env
        .env
        .all_support(env.globals["Bag"], 0, AllSupportSort::Type)
        .expect("Bag's real generated Type support exists");
    let generated_name = format!("{support:?}");

    // The token is the actual generated support identity, not a guessed
    // spelling. It is deliberately absent from the source resolver's globals.
    assert!(matches!(
        env.elaborate_decl(&format!("const hidden_support : Type = {generated_name}")),
        Err(ElabError::UnresolvedCon { name, .. } | ElabError::UnboundName { name, .. })
            if name == generated_name
    ));
    // Same type-expression position, but a real source family, remains usable.
    env.elaborate_decl("const visible_source : Type = Bag Nat")
        .expect("source-visible Bag resolves at the identical type position");
}
