//! Checked clients for spec §3.9 of `spec/50-stdlib/57-collections-and-views.md`,
//! the adjacent-duplicate removal package `Algorithm.Sorting.Dedup`.
//!
//! The seed `conformance/stdlib/collections/seed-dedup-adjacent.md` is run as
//! written: each section's Ken fence is selected by the section's own heading,
//! never by position in the file. Its closed rows are kernel `Refl` checks
//! over constructor-built lists, which the kernel computes.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, Term};

const MODULE: &str = "Algorithm.Sorting.Dedup";
const SEED: &str = include_str!("../../../conformance/stdlib/collections/seed-dedup-adjacent.md");
const RUNS_HEADING: &str = "stdlib/collections/dedup-adjacent-runs";
const GLOBAL_HEADING: &str = "stdlib/collections/dedup-refuses-global-removal";
const LAST_PAYLOAD_HEADING: &str = "stdlib/collections/dedup-refuses-last-payload";
const CLIENTS_HEADING: &str = "stdlib/collections/dedup-completion-law-clients";
const LAST_KEPT_HEADING: &str = "stdlib/collections/dedup-compares-with-last-kept";

/// The public operation and the four Completion laws of §3.9.
const PUBLIC_DEFINITIONS: [&str; 5] = [
    "dedup",
    "dedup_sublist",
    "dedup_no_adjacent",
    "dedup_covers",
    "dedup_sorted_distinct",
];

/// A previous-input scan's output on the last-kept input: it compares `B`
/// with `C`, finds them unrelated, and keeps `C`. Authored here as the
/// discriminator for the seed's last-kept row; the seed states it in prose.
const PREVIOUS_INPUT_TWIN: &str = r#"const previous_input_output : List Token = Cons Token A (Cons Token C (Nil Token))

theorem previous_input_scan : Equal (List Token) (dedup Token near input) previous_input_output =
  Refl
"#;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
}

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

/// The modules `Dedup` imports, loaded first so that the trust comparison
/// isolates what `Dedup` itself adds.
fn providers() -> ElabEnv {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Logic.Conjunction",
        "Core.Logic.Or",
        "Core.Logic.Transport",
        "Data.Collections.Derived",
    ] {
        env.elaborate_module_from_roots(&[root()], provider)
            .unwrap_or_else(|error| panic!("provider {provider} roots-loads: {error:?}"));
    }
    env
}

fn loaded() -> ElabEnv {
    let mut env = providers();
    env.elaborate_module_from_roots(&[root()], MODULE)
        .expect("Dedup roots-loads");
    env
}

/// The single Ken fence of the seed section whose `##` heading is `heading`.
fn fence(heading: &str) -> &'static str {
    let marker = format!("\n## {heading}\n");
    let start = SEED
        .find(&marker)
        .unwrap_or_else(|| panic!("seed has a `{heading}` section"))
        + marker.len();
    let section = match SEED[start..].find("\n## ") {
        Some(end) => &SEED[start..start + end],
        None => &SEED[start..],
    };
    let blocks: Vec<&'static str> = section
        .split("\n```ken\n")
        .skip(1)
        .map(|part| {
            part.split_once("\n```")
                .expect("Ken fence has closing delimiter")
                .0
        })
        .collect();
    assert_eq!(blocks.len(), 1, "`{heading}` carries one Ken fence");
    blocks[0]
}

fn owned(env: &ElabEnv, name: &str) -> GlobalId {
    env.globals[&format!("{MODULE}.{name}")]
}

fn cites(env: &ElabEnv, client: &str, law: &str) -> bool {
    let (_, body) = env
        .env
        .transparent_body(env.globals[client])
        .expect("checked client body");
    let owner = owned(env, law);
    let mut pending = vec![&body];
    while let Some(term) = pending.pop() {
        if matches!(term, Term::Const { id, .. } if *id == owner) {
            return true;
        }
        pending.extend(term.children());
    }
    false
}

/// Elaborates `refused` after `env`'s declarations and requires the refusal
/// to be the elaborator's `Refl` mismatch at the body of theorem `name`.
fn refused_at_own_refl(env: &mut ElabEnv, refused: &str, name: &str) {
    let parsed = parse_decls(refused).expect("refused block parses");
    let (claim, proof) = parsed
        .iter()
        .find_map(|decl| match decl {
            SourceDecl::TheoremDecl {
                name: found,
                span,
                body,
                ..
            } if found == name => Some((span.clone(), body.span().clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("refused block declares theorem {name}"));
    assert_eq!(&refused[proof.start..proof.end], "Refl", "{name} body");
    assert!(claim.start <= proof.start && proof.end <= claim.end);
    match env.elaborate_file(refused) {
        Err(ElabError::TypeMismatch { reason, span })
            if span == proof && reason.contains("Refl expects an `Eq`-shaped goal") =>
        {
            eprintln!("{name}: {reason} at {span:?}");
        }
        other => panic!("{name} must refuse at its own Refl: {other:?}"),
    }
}

/// Source: §3.9 and the frame's AC-3. Promise class: durable invariant.
/// MEASURED: loading Dedup after its import closure leaves the
/// `trusted_base()` identity set equal, and `dedup` and the four laws are
/// Transparent declarations owned by the loaded module.
/// CLAIMED: the operation and the four laws are checked definitions that add
/// no trusted identity; loading the module kernel-checks every law body.
/// THE GAP: this fixes neither the inherited provider trust nor an export
/// count; extra private helpers or proof refactors stay green. A new trusted
/// identity, a postulated law, or a missing public name is breaking.
#[test]
fn exact_trust_and_owned_public_api() {
    let mut env = providers();
    let before = trusted(&env);
    assert!(!before.is_empty(), "providers inherit a nonempty trust set");
    let loaded = env
        .elaborate_module_from_roots(&[root()], MODULE)
        .expect("Dedup roots-loads");
    let after = trusted(&env);
    eprintln!(
        "Dedup trusted GlobalIds: {} -> {}",
        before.len(),
        after.len()
    );
    assert_eq!(before, after, "Dedup adds no trusted GlobalIds");
    for name in PUBLIC_DEFINITIONS {
        let id = owned(&env, name);
        assert!(loaded.contains(&id), "Dedup owns {name}");
        assert!(
            matches!(env.env.lookup(id), Some(Decl::Transparent { .. })),
            "{name} is a checked Transparent declaration"
        );
    }
}

/// Source: seed case `dedup-adjacent-runs`. Promise class: durable
/// invariant.
/// MEASURED: the seed's shared prefix elaborates against the package, so the
/// kernel accepts `Refl` for `[1,1,2,1] ↦ [1,2,1]`, `[1,1,2,3,3] ↦ [1,2,3]`
/// and the keyed `[A1,B1,C2,D3,E3] ↦ [A1,C2,D3]`, each declared by the
/// prefix with the body `Refl`.
/// CLAIMED: equal adjacent elements collapse, separated equal elements
/// survive, and the whole first element of each run is kept.
/// THE GAP: finite rows check outputs, not the generic laws, which the
/// kernel checks in the package. Removing across runs, keeping a later
/// payload, or reordering is breaking; the two twins below discriminate the
/// first two.
#[test]
fn seed_runs_accept() {
    let mut env = loaded();
    let checked = env
        .elaborate_file(fence(RUNS_HEADING))
        .expect("the seed's accepted rows check");
    for row in [
        "separated_equal_value_survives",
        "sorted_runs_collapse",
        "first_payload_survives",
    ] {
        assert!(
            checked.contains(&env.globals[row]),
            "the prefix declares row {row}"
        );
    }
}

/// Source: seed cases `dedup-refuses-global-removal` and
/// `dedup-refuses-last-payload`. Promise class: durable invariant.
/// MEASURED: each twin, elaborated alone after the shared prefix, is refused
/// with the elaborator's `TypeMismatch` "Refl expects an `Eq`-shaped goal"
/// at the span of its own final `Refl`, and nowhere earlier.
/// CLAIMED: `dedup` keeps the separated final `1` and the first payload of
/// each repeated-key run, so the false outputs `[1,2]` and `[B1,C2,E3]` are
/// not its values.
/// THE GAP: a refusal elsewhere, such as an unbound name in the twin, is not
/// accepted as this refusal. Each twin states a different value for an input
/// whose prefix row states the true one, so a `dedup` that removed globally
/// or kept the last payload would already fail the prefix here, before the
/// twin; the twin itself pins the kind and place of the refusal.
#[test]
fn seed_twins_refused_at_their_refl() {
    for (heading, name) in [
        (GLOBAL_HEADING, "global_removal"),
        (LAST_PAYLOAD_HEADING, "last_payload"),
    ] {
        let mut env = loaded();
        env.elaborate_file(fence(RUNS_HEADING))
            .expect("the shared prefix checks");
        refused_at_own_refl(&mut env, fence(heading), name);
    }
}

/// Source: seed case `dedup-compares-with-last-kept`. Promise class: durable
/// invariant.
/// MEASURED: the seed's independent block elaborates, so the kernel accepts
/// `dedup Token near [A,B,C] = [A]`; in the same environment a twin stating
/// the previous-input output `[A,C]` is refused at its own `Refl`.
/// CLAIMED: a discarded element never becomes the comparison point, even for
/// a non-transitive comparator.
/// THE GAP: one input with one comparator; the generic consequence is
/// `dedup_no_adjacent`, which the kernel checks in the package. A scan that
/// compared with the previous input element would accept the twin and refuse
/// the seed row, which is breaking.
#[test]
fn seed_compares_with_last_kept() {
    let mut env = loaded();
    env.elaborate_file(fence(LAST_KEPT_HEADING))
        .expect("the last-kept row checks");
    refused_at_own_refl(&mut env, PREVIOUS_INPUT_TWIN, "previous_input_scan");
}

/// Source: seed case `dedup-completion-law-clients`. Promise class: durable
/// invariant.
/// MEASURED: the client fence elaborates against the package, and each of
/// its four clients' bodies cites the exact owned law Const.
/// CLAIMED: the four laws are usable at the §3.9 types and binder orders with
/// open arguments.
/// THE GAP: a client that type-checks by unfolding instead of applying the
/// law would not cite it, so the citation is asserted. A change of premise,
/// binder order or result type is breaking.
#[test]
fn seed_law_clients_cite_owned_laws() {
    let mut env = loaded();
    env.elaborate_file(fence(CLIENTS_HEADING))
        .expect("law clients elaborate");
    for (client, law) in [
        ("use_dedup_sublist", "dedup_sublist"),
        ("use_dedup_no_adjacent", "dedup_no_adjacent"),
        ("use_dedup_covers", "dedup_covers"),
        ("use_dedup_sorted_distinct", "dedup_sorted_distinct"),
    ] {
        assert!(cites(&env, client, law), "{client} must cite owned {law}");
    }
}
