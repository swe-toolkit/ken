//! Spec 62 §27: reachability of the constant never and always targets.
//! Promise class: durable invariant. Exercises the AC-2 seed programs as
//! standalone fixtures, not as an official conformance-runner execution.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::{ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const GRAPH: &str = "Algorithm.Graphs.Dependency";
const NEVER: &str = "Algorithm.Graphs.Dependency.target_never";
const ALWAYS: &str = "Algorithm.Graphs.Dependency.target_always";
const NEVER_LAW: &str = "Algorithm.Graphs.Dependency.graph_reachable_target_never";
const ALWAYS_LAW: &str = "Algorithm.Graphs.Dependency.graph_reachable_target_always";

const GENERIC_CLIENT: &str = r#"import Data.Finite.Finite (Finite)
import Algorithm.Graphs.Dependency
  (Graph, graph_reachable, target_never, target_always,
   graph_reachable_target_never, graph_reachable_target_always)

theorem generic_never
      (q : Type) (fq : Finite q) (g : Graph q) (s : q)
    : Equal Bool (graph_reachable q fq g s (target_never q)) False =
  graph_reachable_target_never q fq g s

theorem generic_always
      (q : Type) (fq : Finite q) (g : Graph q) (s : q)
    : Equal Bool (graph_reachable q fq g s (target_always q)) True =
  graph_reachable_target_always q fq g s
"#;

// The four Ken fences from seed-reachability-constant-targets.md. Keep the
// input here so the named test can run on the independent Foundation child.
const ACCEPTED: &str = r#"import Data.Finite.Finite (Finite, unit_finite)

import Algorithm.Graphs.Dependency
  (Graph, MkGraph, graph_reachable, target_never, target_always,
   graph_reachable_target_never, graph_reachable_target_always)

const loop_graph : Graph Unit = MkGraph Unit (λu. λv. True)

theorem loop_misses_never
    : Equal Bool (graph_reachable Unit unit_finite loop_graph MkUnit (target_never Unit)) False =
  Proved

theorem loop_reaches_always
    : Equal Bool (graph_reachable Unit unit_finite loop_graph MkUnit (target_always Unit)) True =
  Proved

theorem never_open (q : Type) (fq : Finite q) (g : Graph q) (s : q)
    : Equal Bool (graph_reachable q fq g s (target_never q)) False =
  graph_reachable_target_never q fq g s

theorem always_open (q : Type) (fq : Finite q) (g : Graph q) (s : q)
    : Equal Bool (graph_reachable q fq g s (target_always q)) True =
  graph_reachable_target_always q fq g s
"#;

const R1: &str = r#"theorem r1_never_open_refl (q : Type) (fq : Finite q) (g : Graph q) (s : q)
    : Equal Bool (graph_reachable q fq g s (target_never q)) False =
  Refl
"#;

const R2: &str = r#"theorem r2_always_unreachable
    : Equal Bool
        (graph_reachable Unit unit_finite loop_graph MkUnit (target_always Unit))
        False =
  graph_reachable_target_never Unit unit_finite loop_graph MkUnit
"#;

const R3: &str = r#"theorem r3_never_reachable
    : Equal Bool
        (graph_reachable Unit unit_finite loop_graph MkUnit (target_never Unit))
        True =
  graph_reachable_target_always Unit unit_finite loop_graph MkUnit
"#;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn roots() -> [PathBuf; 1] {
    [repo().join("catalog/packages")]
}

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn load_graph(env: &mut ElabEnv) -> Vec<GlobalId> {
    env.elaborate_module_from_roots(&roots(), GRAPH)
        .expect("Dependency root-loads with both checked constant-target laws")
}

fn graph_env() -> ElabEnv {
    let mut env = ElabEnv::new().expect("compiler base");
    load_graph(&mut env);
    env
}

fn cites(env: &ElabEnv, declaration: GlobalId, dependency: GlobalId) -> bool {
    let Some(Decl::Transparent { body, .. }) = env.env.lookup(declaration) else {
        panic!("{declaration:?} must have a checked Transparent body");
    };
    let mut pending = vec![body];
    while let Some(term) = pending.pop() {
        if matches!(term, Term::Const { id, .. } if *id == dependency) {
            return true;
        }
        pending.extend(term.children());
    }
    false
}

fn fresh_prefix() -> ElabEnv {
    let mut env = graph_env();
    env.elaborate_file(ACCEPTED)
        .expect("fresh accepted seed prefix checks");
    env
}

fn assert_kernel_refusal(theorem: &str, label: &str) {
    match fresh_prefix().elaborate_file(theorem) {
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span,
        }) if span.start < span.end && span.end <= theorem.trim_end().len() => {
            eprintln!("{label}: KernelRejected(TypeMismatch) at {span:?}");
        }
        other => panic!("{label} must reject inside its theorem: {other:?}"),
    }
}

/// MEASURED: eleven-provider trusted GlobalId sets are exactly equal;
/// Dependency owns all four Transparent declarations; generic clients cite
/// the appropriate checked laws; `require_some` remains private.
/// CLAIMED: both public laws are available at arbitrary finite carriers with
/// no premise and no new trusted identity. THE GAP: provider trust is
/// inherited, and these clients do not establish official seed execution.
#[test]
fn generic_constant_target_laws_are_owned_checked_and_trust_free() {
    let roots = roots();
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Logic.Conjunction",
        "Data.Finite.Finite",
        "Core.Logic.Transport",
        "Core.Classes.LawfulClasses",
        "Data.Collections.Derived",
        "Core.Logic.Or",
        "Data.Collections.List",
        "Data.Numeric.Nat.Order",
        "Data.Sums.Combinators",
        "Algorithm.FormalLanguages.Dfa",
        "Algorithm.FormalLanguages.Reachability",
    ] {
        env.elaborate_module_from_roots(&roots, provider)
            .unwrap_or_else(|error| panic!("{provider} roots-loads: {error:?}"));
    }
    let before = trusted(&env);
    assert!(!before.is_empty(), "provider trusted baseline is nonempty");
    let owned = load_graph(&mut env);
    let after = trusted(&env);
    eprintln!(
        "Dependency trusted GlobalIds: {} → {}",
        before.len(),
        after.len()
    );
    assert_eq!(
        after, before,
        "Dependency adds no trusted GlobalId identity"
    );

    for name in [NEVER, NEVER_LAW, ALWAYS, ALWAYS_LAW] {
        let id = env.globals[name];
        assert!(owned.contains(&id), "{name} belongs to Dependency");
        assert!(
            matches!(env.env.lookup(id), Some(Decl::Transparent { .. })),
            "{name} is Transparent"
        );
    }
    let never_law = env.globals[NEVER_LAW];
    for dependency in [
        "Algorithm.Graphs.Dependency.target_never",
        "Algorithm.Graphs.Dependency.graph_find_walk_some",
        "Algorithm.Graphs.Dependency.require_some",
        "Core.Classes.LawfulClasses.bool_eq_from_iff",
    ] {
        assert!(
            cites(&env, never_law, env.globals[dependency]),
            "{NEVER_LAW} cites {dependency}"
        );
    }
    let always_law = env.globals[ALWAYS_LAW];
    for dependency in [
        "Algorithm.Graphs.Dependency.target_always",
        "Algorithm.Graphs.Dependency.graph_reachable_complete",
    ] {
        assert!(
            cites(&env, always_law, env.globals[dependency]),
            "{ALWAYS_LAW} cites {dependency}"
        );
    }

    let rows = env
        .elaborate_file(GENERIC_CLIENT)
        .expect("generic selective-import clients check");
    for (client_name, law_name) in [("generic_never", NEVER_LAW), ("generic_always", ALWAYS_LAW)] {
        let client = env.globals[client_name];
        assert!(
            rows.contains(&client),
            "generic client {client_name} checks"
        );
        assert!(cites(&env, client, env.globals[law_name]));
    }
    assert_eq!(
        trusted(&env),
        before,
        "generic clients add no trusted identity"
    );

    match env.elaborate_file(&format!("import {GRAPH} (require_some)")) {
        Err(ElabError::UnboundName { name, .. }) => {
            assert_eq!(name, format!("{GRAPH}.require_some"));
        }
        other => panic!("private require_some must refuse selective import: {other:?}"),
    }
}

/// MEASURED: the seed's complete accepted client checks, the open law rows
/// cite their owners, and the independent loop controls cite neither law.
/// CLAIMED: each law has a usable generic client without local trust growth.
/// THE GAP: closed controls are fixture evidence, not the universal proof.
#[test]
fn accepted_seed_clients_check_and_keep_controls_independent() {
    let mut env = graph_env();
    let before = trusted(&env);
    let rows = env
        .elaborate_file(ACCEPTED)
        .expect("complete accepted seed client checks");
    for (name, law) in [
        ("never_open", NEVER_LAW),
        ("always_open", ALWAYS_LAW),
        ("loop_misses_never", ""),
        ("loop_reaches_always", ""),
    ] {
        let id = env.globals[name];
        assert!(rows.contains(&id), "accepted seed declares {name}");
        if law.is_empty() {
            assert!(
                !cites(&env, id, env.globals[NEVER_LAW])
                    && !cites(&env, id, env.globals[ALWAYS_LAW]),
                "closed control {name} cites neither new law"
            );
        } else {
            assert!(cites(&env, id, env.globals[law]), "{name} cites {law}");
        }
    }
    assert_eq!(
        trusted(&env),
        before,
        "accepted seed adds no trusted identity"
    );
}

/// MEASURED: amended AC-2's r1 refuses at its Refl token after a fresh
/// accepted prefix; the swapped-constant r2/r3 twins kernel-refuse inside
/// their own theorems, each after a fresh accepted prefix.
/// CLAIMED: the only computation discriminator is the generic never row;
/// the two closed twin claims are false for independent loop controls.
/// THE GAP: these fixture checks do not promise any always-side computation
/// outcome or official conformance-runner execution.
#[test]
fn amended_seed_refusals_are_isolated_on_fresh_prefixes() {
    let token = R1.rfind("Refl").expect("r1 has a Refl token");
    match fresh_prefix().elaborate_file(R1) {
        Err(ElabError::TypeMismatch { span, .. })
            if span.start == token && span.end == token + "Refl".len() =>
        {
            eprintln!("r1: TypeMismatch at the Refl token {span:?}");
        }
        other => panic!("r1 must refuse at its Refl token: {other:?}"),
    }

    assert_kernel_refusal(R2, "r2 swapped always/never claim");
    assert_kernel_refusal(R3, "r3 swapped never/always claim");
}
