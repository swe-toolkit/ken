use std::process::Command;

use super::*;
use crate::ElabEnv;

const BINDINGS: usize = 16;
/// The group length of the depth rows: twice that of `lang_let_group_depth`.
/// They call a walk with none of its callers' frames on the stack, where the
/// recursive forms of four of the walks still fit 208 to 281 `let`s.
const DEEP: usize = 416;
/// The stack of the thread each row runs on: the standard library's default
/// for a spawned thread, as in `lang_let_group_depth`. The position row
/// compares positions within this one thread, so a fixed size makes it a
/// property of the walk: a recursive walk fails by moving between bindings,
/// and never by exhausting whatever stack the test harness was given. In the
/// depth rows, a walk that spends a frame set per binding overflows it.
const STACK_BYTES: usize = 2 * 1024 * 1024;
const CHILD: &str = "KEN_LET_GROUP_POSITION_CHILD";

/// Run `check` on a thread with `STACK_BYTES`, in a child process without
/// `RUST_MIN_STACK`.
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
    let (_, module) = module_path!().split_once("::").expect("a module of this crate");
    let output = Command::new(std::env::current_exe().expect("test executable path"))
        .args([&format!("{module}::{row}"), "--exact"])
        .env(CHILD, "1")
        .env_remove("RUST_MIN_STACK")
        .output()
        .expect("the child must start");
    assert!(
        output.status.success()
            && String::from_utf8_lossy(&output.stdout).contains("1 passed"),
        "{row}: {}\n{}{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Promise class: durable invariant, constant native stack per `let` binding.
/// MEASURED: the 16 values of one group are elaborated at one native stack
/// position on a 2 MiB thread, checked and inferred.
/// CLAIMED: the elaborator's stack use does not grow with a group's length.
/// THE GAP: performed `let`s are outside it; each still elaborates its body
/// from inside its bind. The depth rows in `lang_let_group_depth` cannot see
/// this property: a recursive walk with frames this small also passes them.
#[test]
fn a_group_elaborates_every_value_at_one_stack_position() {
    on_the_stated_stack(
        "a_group_elaborates_every_value_at_one_stack_position",
        every_value_is_elaborated_at_one_position,
    );
}

fn every_value_is_elaborated_at_one_position() {
    let group = (0..BINDINGS)
        .map(|i| match i {
            0 => "v0 : Nat = x".to_owned(),
            _ => format!("v{i} : Nat = v{}", i - 1),
        })
        .collect::<Vec<_>>()
        .join("; ");
    let last = BINDINGS - 1;
    for (mode, source) in [
        ("checked", format!("fn deep (x : Nat) : Nat = let {group} in v{last}")),
        (
            "inferred",
            format!(
                "fn same (n : Nat) : Nat = n\n\
                 fn deep (x : Nat) : Nat = (let {group} in same) x"
            ),
        ),
    ] {
        let mut env = ElabEnv::new().expect("prelude");
        let positions = stack_probe::record(|| {
            env.elaborate_file(&source).expect("the group elaborates");
        });
        assert_eq!(positions.len(), BINDINGS, "{mode}: one visit per value");
        assert!(
            positions.iter().all(|position| *position == positions[0]),
            "{mode}: the stack position moved between bindings: {positions:x?}"
        );
    }
}

/// `DEEP` nested `let`s. `site(local, ordinal)` supplies three subterms, in
/// traversal order: the innermost type, the innermost value, and the body.
fn deep_group(site: impl Fn(usize, usize) -> Term) -> Term {
    let mut bindings = vec![(Term::var(0), Term::var(0)); DEEP - 1];
    bindings.push((site(DEEP - 1, 0), site(DEEP - 1, 1)));
    let_group::bind_all(bindings, site(DEEP, 2))
}

/// Declare an indexed family, and build its eliminator with `method`, applied
/// to `argument` as the evidence for its one index.
fn embedded_elim(env: &mut ElabEnv) -> impl Fn(Term, Term) -> Term {
    env.elaborate_file("data Row : Nat -> Type where { Cell : Row Zero }")
        .expect("the family is declared");
    let fam = env.globals["Row"];
    move |method, argument| {
        Term::app(
            Term::Elim {
                fam,
                level_args: vec![],
                params: vec![],
                motive: Box::new(Term::var(0)),
                methods: vec![method],
                indices: vec![Term::var(0)],
                scrut: Box::new(Term::var(0)),
            },
            argument,
        )
    }
}

/// Promise class: durable, bounded resource invariant.
/// MEASURED: below 415 and 416 `let`s the walk installs each planned method
/// companion, weakened by the binders above it, on a 2 MiB thread.
/// CLAIMED: the walk spends no native frame set per binding.
/// THE GAP: the walk is called directly, without its callers' frames on the
/// stack. Every program measured that brings a group this deep to it overflows
/// in the kernel first, so no module row can show the property.
#[test]
fn method_companions_are_installed_below_a_deep_group() {
    on_the_stated_stack("method_companions_are_installed_below_a_deep_group", || {
        let mut env = ElabEnv::new().expect("prelude");
        let elim = embedded_elim(&mut env);
        let plan: Vec<_> = (0..3)
            .map(|elim_ordinal| {
                EmbeddedConvoyCompanion::Method(EmbeddedMethodConvoy {
                    sentinel_region: 0,
                    elim_ordinal,
                    method_ordinal: 0,
                    ambient_value: Term::var(0),
                    ambient_ty: Term::var(0),
                    motive_ty: Term::var(0),
                })
            })
            .collect();
        let cx = ElabCtx::new(
            &mut env.env,
            &env.globals,
            &mut env.num_values,
            &env.numeric_env,
            &env.refinement_facts,
            "method companions",
        );
        let group = deep_group(|_, _| elim(Term::var(0), Term::var(0)));
        let installed =
            install_embedded_method_sentinels(&cx, &Context::new(), &group, &plan, &[], 0, None)
                .expect("every planned method is reached");
        let expected = deep_group(|local, ordinal| {
            let companion = weaken(&index_refinement_sentinel(0, ordinal), local as i64);
            elim(companion, Term::var(0))
        });
        assert!(installed == expected, "a companion is missing or misplaced");
    });
}

/// Promise class: durable, bounded resource invariant.
/// MEASURED: below 415 and 416 `let`s the walk installs each planned index
/// equation, weakened by the binders above it, on a 2 MiB thread.
/// CLAIMED, THE GAP: as for
/// `method_companions_are_installed_below_a_deep_group`.
#[test]
fn index_equations_are_installed_below_a_deep_group() {
    on_the_stated_stack("index_equations_are_installed_below_a_deep_group", || {
        let mut env = ElabEnv::new().expect("prelude");
        let elim = embedded_elim(&mut env);
        let Term::App(head, _) = elim(Term::var(0), Term::var(0)) else {
            unreachable!("the fixture is an application")
        };
        let mut snapshots = Vec::new();
        collect_outer_embedded_elims(&head, &mut snapshots);
        let plan: Vec<_> = (0..3)
            .map(|elim_ordinal| {
                EmbeddedConvoyCompanion::IndexEquation(EmbeddedIndexEquationConvoy {
                    sentinel_region: 0,
                    elim_ordinal,
                    premise_ordinal: 0,
                    ambient_value: Term::var(0),
                    ambient_elim: snapshots[0].clone(),
                    ambient_depth: 0,
                })
            })
            .collect();
        let group = deep_group(|_, _| elim(Term::var(0), Term::var(0)));
        let installed = install_embedded_index_equation_companions(&group, &plan, 0, 0, None)
            .expect("every planned equation is reached");
        let expected = deep_group(|local, ordinal| {
            let mut moved = elim(
                weaken(&Term::var(0), local as i64),
                weaken(&index_refinement_sentinel(0, ordinal), local as i64),
            );
            if let Term::App(head, _) = &mut moved {
                if let Term::Elim { motive, .. } = &mut **head {
                    **motive = weaken(&Term::var(0), local as i64);
                }
            }
            moved
        });
        assert!(installed == expected, "an equation is missing or misplaced");
    });
}

/// Promise class: durable, bounded resource invariant.
/// MEASURED: below 415 and 416 `let`s the walk replaces each embedded
/// eliminator's generated evidence on a 2 MiB thread.
/// CLAIMED, THE GAP: as for
/// `method_companions_are_installed_below_a_deep_group`.
#[test]
fn index_evidence_is_refreshed_below_a_deep_group() {
    on_the_stated_stack("index_evidence_is_refreshed_below_a_deep_group", || {
        let mut env = ElabEnv::new().expect("prelude");
        let elim = embedded_elim(&mut env);
        let mut ctx = Context::new();
        ctx.push(Term::indformer(env.globals["Nat"], vec![]));
        let stale = deep_group(|_, _| elim(Term::var(0), Term::var(0)));
        let refreshed =
            refresh_embedded_elim_evidence(&env.env, &ctx, &stale, &Span::zero())
                .expect("each premise is reflexive");
        let evidence = Term::Refl(Box::new(Term::var(0)));
        let expected = deep_group(|_, _| elim(Term::var(0), evidence.clone()));
        assert!(refreshed == expected, "an eliminator kept its stale evidence");
    });
}

/// Promise class: durable, bounded resource invariant.
/// MEASURED: below 415 and 416 `let`s the walk replaces a solved level
/// variable on a 2 MiB thread.
/// CLAIMED, THE GAP: as for
/// `method_companions_are_installed_below_a_deep_group`.
#[test]
fn level_variables_are_solved_below_a_deep_group() {
    on_the_stated_stack("level_variables_are_solved_below_a_deep_group", || {
        let mut metas = MetaCtx::default();
        let unsolved = metas.fresh();
        metas.solve(0, level_from_nat(1));
        let solved = metas.zonk_term(&deep_group(|_, _| Term::ty(unsolved.clone())));
        let expected = deep_group(|_, _| Term::ty(level_from_nat(1)));
        assert!(solved == expected, "a level variable was left unsolved");
    });
}

/// Promise class: durable, bounded resource invariant.
/// MEASURED: below 415 and 416 `let`s the walk resolves each premise sentinel
/// to its premise's binder on a 2 MiB thread.
/// CLAIMED, THE GAP: as for
/// `method_companions_are_installed_below_a_deep_group`.
#[test]
fn premise_sentinels_are_resolved_below_a_deep_group() {
    on_the_stated_stack("premise_sentinels_are_resolved_below_a_deep_group", || {
        let escaped = Cell::new(false);
        let open = deep_group(|local, ordinal| {
            weaken(&index_refinement_sentinel(1, ordinal), local as i64)
        });
        // The plain subterms of the group name the branch's own variable 0,
        // which the three premises move up where no `let` binds it.
        let resolved = finalize_refined_body(&open, 0, 3, 1, &escaped);
        let mut expected = deep_group(|local, ordinal| Term::var(local + 2 - ordinal));
        let Term::Let { ty, val, .. } = &mut expected else {
            unreachable!("the fixture is a `let`")
        };
        (**ty, **val) = (Term::var(3), Term::var(3));
        assert!(!escaped.get() && resolved == expected, "a sentinel is misplaced");
    });
}
