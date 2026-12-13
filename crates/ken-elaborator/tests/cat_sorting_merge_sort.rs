//! Checked clients for `spec/50-stdlib/57-collections-and-views.md` §3.8,
//! the stable merge sort in `Algorithm.Sorting.MergeSort`.
//!
//! The seed `conformance/stdlib/collections/seed-merge-sort.md` is run as
//! written: each case's Ken fences are selected by the case's own heading,
//! never by position in the file.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::{ElabEnv, ElabError};
use ken_kernel::{Decl, Term};

const MODULE: &str = "Algorithm.Sorting.MergeSort";
const SEED: &str = include_str!("../../../conformance/stdlib/collections/seed-merge-sort.md");
const PREFIX_HEADING: &str = "Shared prefix for the closed cases";
const PUBLIC: [&str; 5] = [
    "merge",
    "merge_sort",
    "merge_sorted",
    "merge_perm",
    "merge_sort_agrees",
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
}

/// The modules `MergeSort` imports, loaded first so that the trust
/// comparison isolates what `MergeSort` itself adds.
fn providers() -> ElabEnv {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Logic.Transport",
        "Data.Collections.List",
        "Data.Numeric.Nat.Arithmetic",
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
        .expect("MergeSort roots-loads");
    env
}

/// The Ken fences of the seed section whose `##` heading is `heading`.
fn fences(heading: &str) -> Vec<&'static str> {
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
    assert!(!blocks.is_empty(), "`{heading}` carries a Ken fence");
    blocks
}

fn case(name: &str) -> &'static str {
    let blocks = fences(&format!("stdlib/collections/{name}"));
    assert_eq!(blocks.len(), 1, "case {name} carries one Ken fence");
    blocks[0]
}

fn seed_prefix() -> ElabEnv {
    let mut env = loaded();
    let prefix = fences(PREFIX_HEADING);
    assert_eq!(prefix.len(), 1, "one shared prefix fence");
    env.elaborate_file(prefix[0])
        .expect("shared prefix and its four closed checks elaborate");
    env
}

fn cites(env: &ElabEnv, client: &str, law: &str) {
    let (_, body) = env
        .env
        .transparent_body(env.globals[client])
        .expect("checked client body");
    let owner = env.globals[&format!("{MODULE}.{law}")];
    let mut pending = vec![&body];
    while let Some(term) = pending.pop() {
        if matches!(term, Term::Const { id, .. } if *id == owner) {
            return;
        }
        pending.extend(term.children());
    }
    panic!("{client} must cite the owned {law} Const");
}

fn refuses_closing_refl(env: &mut ElabEnv, source: &str, label: &str) {
    let refl = source.rfind("Refl").expect("closing proof token");
    match env.elaborate_file(source) {
        Err(ElabError::TypeMismatch { span, reason })
            if span.start == refl
                && span.end == refl + "Refl".len()
                && reason == "Refl expects an `Eq`-shaped goal" =>
        {
            eprintln!("{label}: {reason} at {span:?}");
        }
        other => panic!("{label} must refuse at its closing Refl: {other:?}"),
    }
}

/// Source: §3.8's Completion laws and the frame's AC-1/AC-3.
/// Promise class: durable invariant.
/// MEASURED: loading MergeSort after its import closure leaves the
/// `trusted_base()` identity set equal, and each of the five public names
/// is a Transparent declaration owned by the loaded module.
/// CLAIMED: the operations and the three laws are checked definitions that
/// add no trusted identity.
/// THE GAP: this fixes neither the inherited provider trust nor an export
/// count; extra checked private helpers or proof refactors stay green. A new
/// trusted identity, a postulated law, or a missing public name is breaking.
#[test]
fn exact_trust_and_owned_public_api() {
    let mut env = providers();
    let before = env.env.trusted_base().into_iter().collect::<BTreeSet<_>>();
    assert!(!before.is_empty(), "providers inherit a nonempty trust set");
    let owned = env
        .elaborate_module_from_roots(&[root()], MODULE)
        .expect("MergeSort roots-loads");
    let after = env.env.trusted_base().into_iter().collect::<BTreeSet<_>>();
    eprintln!(
        "MergeSort trusted GlobalIds: {} -> {}",
        before.len(),
        after.len()
    );
    assert_eq!(before, after, "MergeSort adds no trusted GlobalIds");
    for name in PUBLIC {
        let id = env.globals[&format!("{MODULE}.{name}")];
        assert!(owned.contains(&id), "MergeSort owns {name}");
        assert!(
            matches!(env.env.lookup(id), Some(Decl::Transparent { .. })),
            "{name} is a checked Transparent declaration"
        );
    }
}

/// Source: seed case `merge-sort-stable`. Promise class: durable invariant.
/// MEASURED: the shared prefix elaborates, closing its four checks with
/// `Refl`: ascending order with a retained duplicate, stable payload order,
/// the reference sort's identical order, and a left-first singleton tie.
/// CLAIMED: on these inputs the sort is ascending, stable and
/// duplicate-preserving, and `merge` takes the left head on a tie.
/// THE GAP: closed conversion on four inputs does not establish the generic
/// laws; the open-client test checks those. A right-wins tie or a dropped
/// duplicate is breaking.
#[test]
fn seed_stable_rows_accept() {
    let env = seed_prefix();
    for check in [
        "ascending_with_duplicate",
        "stable_payload_order",
        "reference_has_same_payload_order",
        "left_tie_first",
    ] {
        assert!(env.globals.contains_key(check), "{check} is checked");
    }
}

/// Source: seed cases `merge-sort-refuses-swapped-tie` and
/// `merge-sort-refuses-dropped-duplicate`. Promise class: durable invariant.
/// MEASURED: each twin, appended to a fresh prefix, is refused by the
/// elaborator at its own closing `Refl` with the pinned reason.
/// CLAIMED: the accepted stable row is not satisfied by a result that only
/// keeps keys ordered (swapped payloads) or only keeps sortedness (a lost
/// occurrence).
/// THE GAP: the refusal is located by span and reason, so a failure in the
/// prefix or an unrelated error does not satisfy it. Accepting either twin
/// is breaking.
#[test]
fn seed_twins_refuse_at_closing_refl() {
    for (name, label) in [
        ("merge-sort-refuses-swapped-tie", "swapped tie"),
        ("merge-sort-refuses-dropped-duplicate", "dropped duplicate"),
    ] {
        refuses_closing_refl(&mut seed_prefix(), case(name), label);
    }
}

/// Source: seed case `merge-and-sort-boundaries`. Promise class: durable
/// invariant.
/// MEASURED: the six boundary rows elaborate after a fresh prefix: either
/// empty side returns the unordered other side, a populated merge takes the
/// smaller right head without repairing, sorted runs interleave, and the
/// empty and singleton sorts return their inputs.
/// CLAIMED: `merge` neither sorts nor repairs its inputs, and the sort's base
/// cases are identities.
/// THE GAP: these rows check outputs, not which fuel branch computes them.
/// Sorting an empty-side input, repairing, or appending is breaking.
#[test]
fn seed_boundary_rows_accept() {
    let mut env = seed_prefix();
    env.elaborate_file(case("merge-and-sort-boundaries"))
        .expect("boundary rows elaborate");
    for check in [
        "merge_empty_left",
        "merge_empty_right",
        "merge_does_not_repair",
        "merge_interleaves",
        "merge_sort_empty",
        "merge_sort_singleton",
    ] {
        assert!(env.globals.contains_key(check), "{check} is checked");
    }
}

/// Source: seed cases `merge-sort-agreement-law` and
/// `merge-completion-law-clients`. Promise class: durable invariant.
/// MEASURED: each open client elaborates in a fresh environment, and its
/// body cites the exact owned law Const.
/// CLAIMED: the three laws are usable at the §3.8 types and binder orders
/// without a closed computation.
/// THE GAP: a client that type-checks by unfolding instead of applying the
/// law would not cite it, so the citation is asserted. A change of premise,
/// binder order or result type is breaking.
#[test]
fn seed_open_law_clients_cite_owned_laws() {
    let mut agreement = loaded();
    agreement
        .elaborate_file(case("merge-sort-agreement-law"))
        .expect("agreement client elaborates");
    cites(&agreement, "open_sort_agrees", "merge_sort_agrees");

    let mut completion = loaded();
    completion
        .elaborate_file(case("merge-completion-law-clients"))
        .expect("merge law clients elaborate");
    cites(&completion, "open_merge_sorted", "merge_sorted");
    cites(&completion, "open_merge_perm", "merge_perm");
}
