//! Checked clients for `spec/50-stdlib/57-collections-and-views.md` §3.11,
//! the sorted-input merge-join walk in `Algorithm.Sorting.MergeJoin`.
//!
//! The release-shape case and its one-for-one twin restate the contract's
//! worked input: `a b b c` against `b b d`, here `0 1 1 2` against `1 1 3`.
//! The seed `conformance/stdlib/collections/seed-merge-join.md` is run as
//! written: each case's Ken fence is selected by the case's own heading,
//! never by position in the file.
//! The mutation controls derive every mutant from the shipped package source
//! through the parser's declaration spans.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{extract_ken_md, Decl as SourceDecl, ElabEnv, ElabError};
use ken_kernel::{Decl, KernelError, Term};

const MODULE: &str = "Algorithm.Sorting.MergeJoin";
const PACKAGE: &str = include_str!("../../../catalog/packages/Algorithm/Sorting/MergeJoin.ken.md");
const SEED: &str = include_str!("../../../conformance/stdlib/collections/seed-merge-join.md");
const PUBLIC: [&str; 8] = [
    "merge_join",
    "compared_first_only",
    "compared_second_only",
    "compared_keys_agree",
    "no_equivalent_in",
    "merge_join_sound",
    "merge_join_count",
    "merge_join_unpaired",
];

/// The three Completion laws at the §3.11 statement types, each closed by
/// the owned law. The bodies apply the law, so a client checks only if the
/// law's type is the stated one up to conversion.
const LAW_CLIENTS: &str = r#"
import Algorithm.Sorting.MergeJoin
  (merge_join,
    compared_first_only,
    compared_second_only,
    compared_keys_agree,
    no_equivalent_in,
    merge_join_sound,
    merge_join_count,
    merge_join_unpaired)

import Algorithm.Sorting.SortedCompare (Compared, compared_common)

import Core.Logic.Conjunction (And)

import Data.Collections.Derived (count, eq_from_ord, filter, is_sorted)

import Data.Numeric.Nat.Arithmetic (mul)

theorem open_sound
      (a : Type)
      (le : a → a → Bool)
      (xs : List a)
      (ys : List a)
    : Equal (List (Compared a))
        (filter (Compared a) (compared_keys_agree a le) (merge_join a le xs ys))
        (merge_join a le xs ys) =
  merge_join_sound a le xs ys

theorem open_count
      (a : Type)
      (le : a → a → Bool)
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal Bool (le x y) True
        → Equal Bool (le y z) True
        → Equal Bool (le x z) True)
      (xs : List a)
      (ys : List a)
      (sx : is_sorted a le xs)
      (sy : is_sorted a le ys)
      (v : a)
    : Equal Nat
        (count a (eq_from_ord a le) v (compared_common a (merge_join a le xs ys)))
        (mul (count a (eq_from_ord a le) v xs) (count a (eq_from_ord a le) v ys)) =
  merge_join_count a le transitive xs ys sx sy v

theorem open_unpaired
      (a : Type)
      (le : a → a → Bool)
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal Bool (le x y) True
        → Equal Bool (le y z) True
        → Equal Bool (le x z) True)
      (xs : List a)
      (ys : List a)
      (sx : is_sorted a le xs)
      (sy : is_sorted a le ys)
    : And
        (Equal (List a) (compared_first_only a (merge_join a le xs ys))
          (filter a (no_equivalent_in a le ys) xs))
        (Equal (List a) (compared_second_only a (merge_join a le xs ys))
          (filter a (no_equivalent_in a le xs) ys)) =
  merge_join_unpaired a le transitive xs ys sx sy
"#;

/// The contract's worked input under `leq_nat`: `0 1 1 2` against `1 1 3`,
/// where `1` occurs twice in each input. The rows and both unpaired columns
/// are closed by `Refl`; the joined count is compared as singleton lists so
/// that a wrong count is refused at the closing `Refl` rather than
/// collapsing as a closed `Nat` equation first.
const SHAPE_IMPORTS: &str = r#"
import Algorithm.Sorting.MergeJoin (merge_join, compared_first_only, compared_second_only)

import Algorithm.Sorting.SortedCompare (Compared, FirstOnly, SecondOnly, InBoth, compared_common)

import Core.Classes.LawfulClasses (leq_nat)

import Data.Collections.Derived (count, eq_from_ord)
"#;
const SHAPE_ACCEPTED: &str = r#"
const shape_first : List Nat =
  Cons Nat Zero (Cons Nat (Suc Zero) (Cons Nat (Suc Zero) (Cons Nat (Suc (Suc Zero)) (Nil Nat))))

const shape_second : List Nat =
  Cons Nat (Suc Zero) (Cons Nat (Suc Zero) (Cons Nat (Suc (Suc (Suc Zero))) (Nil Nat)))

const shape_rows : List (Compared Nat) = merge_join Nat leq_nat shape_first shape_second

theorem shape_rows_exact
    : Equal
        (List (Compared Nat))
        shape_rows
        (Cons (Compared Nat) (FirstOnly Nat Zero)
          (Cons (Compared Nat) (InBoth Nat (Suc Zero) (Suc Zero))
            (Cons (Compared Nat) (InBoth Nat (Suc Zero) (Suc Zero))
              (Cons (Compared Nat) (InBoth Nat (Suc Zero) (Suc Zero))
                (Cons (Compared Nat) (InBoth Nat (Suc Zero) (Suc Zero))
                  (Cons (Compared Nat) (FirstOnly Nat (Suc (Suc Zero)))
                    (Cons (Compared Nat) (SecondOnly Nat (Suc (Suc (Suc Zero))))
                      (Nil (Compared Nat))))))))) =
  Refl

theorem shape_first_unpaired
    : Equal (List Nat) (compared_first_only Nat shape_rows)
        (Cons Nat Zero (Cons Nat (Suc (Suc Zero)) (Nil Nat))) =
  Refl

theorem shape_second_unpaired
    : Equal (List Nat) (compared_second_only Nat shape_rows)
        (Cons Nat (Suc (Suc (Suc Zero))) (Nil Nat)) =
  Refl

theorem shape_joined_count
    : Equal
        (List Nat)
        (Cons Nat (count Nat (eq_from_ord Nat leq_nat) (Suc Zero) (compared_common Nat shape_rows))
          (Nil Nat))
        (Cons Nat (Suc (Suc (Suc (Suc Zero)))) (Nil Nat)) =
  Refl
"#;
/// The refused twin: a one-for-one pairing of the two `1` runs would give
/// two joined rows, not four.
const SHAPE_ONE_FOR_ONE_TWIN: &str = r#"
theorem shape_one_for_one_count
    : Equal
        (List Nat)
        (Cons Nat (count Nat (eq_from_ord Nat leq_nat) (Suc Zero) (compared_common Nat shape_rows))
          (Nil Nat))
        (Cons Nat (Suc (Suc Zero)) (Nil Nat)) =
  Refl
"#;

/// Closed oracle inputs for the mutation controls, elaborated against a
/// proof-free unit cut from the package source. `leq_nat`, `count`,
/// `eq_from_ord`, `filter`, `mul` and `compared_common` are in scope through
/// the package's own imports, which every unit keeps.
const ORACLE_INPUTS: &str = r#"
const oracle_first : List Nat =
  Cons Nat Zero (Cons Nat (Suc Zero) (Cons Nat (Suc Zero) (Cons Nat (Suc (Suc Zero)) (Nil Nat))))

const oracle_second : List Nat =
  Cons Nat (Suc Zero) (Cons Nat (Suc Zero) (Cons Nat (Suc (Suc (Suc Zero))) (Nil Nat)))
"#;
/// The count law instantiated at `v = 1` on the oracle input.
const ORACLE_COUNT: &str = r#"
theorem oracle_count
    : Equal
        (List Nat)
        (Cons
          Nat
          (count
            Nat
            (eq_from_ord Nat leq_nat)
            (Suc Zero)
            (compared_common Nat (merge_join Nat leq_nat oracle_first oracle_second)))
          (Nil Nat))
        (Cons
          Nat
          (mul
            (count Nat (eq_from_ord Nat leq_nat) (Suc Zero) oracle_first)
            (count Nat (eq_from_ord Nat leq_nat) (Suc Zero) oracle_second))
          (Nil Nat)) =
  Refl
"#;
/// The first half of the unpaired law instantiated on the oracle input.
const ORACLE_UNPAIRED_FIRST: &str = r#"
theorem oracle_unpaired_first
    : Equal
        (List Nat)
        (compared_first_only Nat (merge_join Nat leq_nat oracle_first oracle_second))
        (filter Nat (no_equivalent_in Nat leq_nat oracle_second) oracle_first) =
  Refl
"#;

/// The walk's honest run step, and its AC-1 mutant: each first record pairs
/// with one second record and both cursors advance.
const RUN_ROWS: &str = "join_run a le x (Cons a y yt) (rest (join_next a le x xt (Cons a y yt)))";
const ONE_FOR_ONE: &str = "Cons (Compared a) (InBoth a x y) (rest yt)";
/// The walk's honest first-only step, and its AC-1 mutant: the first-only
/// row is dropped and the walk continues as before.
const FIRST_ONLY_ROW: &str = "Cons (Compared a) (FirstOnly a x) (rest (Cons a y yt))";
const DROP_FIRST_ONLY: &str = "rest (Cons a y yt)";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
}

/// The modules `MergeJoin` imports, loaded first so that the trust
/// comparison isolates what `MergeJoin` itself adds.
fn providers() -> ElabEnv {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Algorithm.Sorting.SortedCompare",
        "Core.Classes.LawfulClasses",
        "Core.Logic.Conjunction",
        "Core.Logic.Transport",
        "Data.Collections.Derived",
        "Data.Numeric.Nat.Arithmetic",
    ] {
        env.elaborate_module_from_roots(&[root()], provider)
            .unwrap_or_else(|error| panic!("provider {provider} roots-loads: {error:?}"));
    }
    env
}

fn loaded() -> ElabEnv {
    let mut env = providers();
    env.elaborate_module_from_roots(&[root()], MODULE)
        .expect("MergeJoin roots-loads");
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

/// The single Ken fence of the seed case whose heading is `name`.
fn case(name: &str) -> &'static str {
    let marker = format!("\n## stdlib/collections/{name}\n");
    let start = SEED
        .find(&marker)
        .unwrap_or_else(|| panic!("seed has a `{name}` case"))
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
    assert_eq!(blocks.len(), 1, "case {name} carries one Ken fence");
    blocks[0]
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

/// The package's checked source with every copy of `honest` replaced by
/// `mutant`. The walk `join_into` must hold the honest step exactly once, so
/// a reshaped walk fails here instead of silently testing an unmutated
/// package. The other copies are the case split's statement of that step;
/// replacing them too keeps the case split in step with the mutated walk, so
/// a refusal lands in a law's proof rather than in the case split.
fn package_source(mutation: Option<(&str, &str)>) -> String {
    let source = extract_ken_md(PACKAGE)
        .expect("MergeJoin fences extract")
        .source;
    match mutation {
        None => source,
        Some((honest, mutant)) => {
            let walk = declaration_text(&source, "join_into");
            assert_eq!(
                walk.matches(honest).count(),
                1,
                "the walk has one honest step to mutate: {honest}"
            );
            source.replace(honest, mutant)
        }
    }
}

fn declaration_text<'a>(source: &'a str, name: &str) -> &'a str {
    let declarations = parse_decls(source).expect("package source parses");
    let declaration = declarations
        .iter()
        .find(|declaration| declaration.name() == name)
        .unwrap_or_else(|| panic!("package declares {name}"));
    let span = declaration.span();
    &source[span.start..span.end]
}

/// Every import, data and export declaration of `source`, plus the named
/// declarations reachable from `roots` by reference, in source order. The
/// result is a self-contained unit holding one law's dependency closure and
/// none of the other laws' proofs.
fn closure(source: &str, roots: &[&str]) -> String {
    let declarations = parse_decls(source).expect("package source parses");
    let named: BTreeMap<&str, &str> = declarations
        .iter()
        .filter(|declaration| !always_kept(declaration))
        .map(|declaration| {
            let span = declaration.span();
            (declaration.name(), &source[span.start..span.end])
        })
        .collect();
    let mut kept: BTreeSet<&str> = BTreeSet::new();
    let mut pending: Vec<&str> = roots.to_vec();
    while let Some(name) = pending.pop() {
        let text = named
            .get(name)
            .unwrap_or_else(|| panic!("closure root or reference {name} is declared"));
        if !kept.insert(name) {
            continue;
        }
        for word in text.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
            if named.contains_key(word) && !kept.contains(word) {
                pending.push(word);
            }
        }
    }
    let mut unit = String::new();
    for declaration in &declarations {
        if always_kept(declaration) || kept.contains(declaration.name()) {
            let span = declaration.span();
            unit.push_str(&source[span.start..span.end]);
            unit.push_str("\n\n");
        }
    }
    unit
}

fn always_kept(declaration: &SourceDecl) -> bool {
    matches!(
        declaration.unwrap_pub(),
        SourceDecl::ImportDecl { .. }
            | SourceDecl::DataDecl { .. }
            | SourceDecl::ExplicitDataDecl { .. }
            | SourceDecl::ExportDecl { .. }
    )
}

fn is_theorem_at(source: &str, offset: usize) -> Option<String> {
    let declarations = parse_decls(source).expect("unit parses");
    declarations
        .iter()
        .find(|declaration| {
            let span = declaration.span();
            span.start <= offset && offset < span.end
        })
        .map(|declaration| {
            let span = declaration.span();
            let text = &source[span.start..span.end];
            let keyword = text.trim_start().trim_start_matches("pub ").trim_start();
            assert!(
                keyword.starts_with("theorem "),
                "the refusal lies in a proof, not the walk: {}",
                declaration.name()
            );
            declaration.name().to_owned()
        })
}

fn elaborate_unit(unit: &str) -> Result<(), ElabError> {
    let mut env = ElabEnv::new().expect("Strict unit environment");
    env.elaborate_isolated_file_strict_v1(&[root()], unit)
        .map(|_| ())
}

/// Elaborate the closure of `root` from `source`; on refusal, name the
/// theorem that was refused. Import, name and parse failures are not
/// refusals.
fn closure_refusal(source: &str, root: &str) -> Option<String> {
    let unit = closure(source, &[root]);
    match elaborate_unit(&unit) {
        Ok(()) => None,
        Err(error @ (ElabError::ParseError { .. } | ElabError::UnboundName { .. })) => {
            panic!("{root} closure must reach checking, not fail on names: {error:?}")
        }
        Err(error) => {
            let span = match &error {
                ElabError::KernelRejected { span, .. } | ElabError::TypeMismatch { span, .. } => {
                    span.clone()
                }
                other => panic!("{root} closure refusal is a type refusal: {other:?}"),
            };
            let theorem = is_theorem_at(&unit, span.start)
                .unwrap_or_else(|| panic!("{root} refusal span {span:?} lies in a declaration"));
            eprintln!("{root}: refused in {theorem}");
            Some(theorem)
        }
    }
}

/// The walk, projections and predicates of `source` with no proof at all,
/// plus the closed oracle inputs. A mutant walk reaches the value oracles
/// here even though every package proof that mentions it is refused.
fn computations(source: &str) -> ElabEnv {
    let walk = closure(
        source,
        &[
            "merge_join",
            "compared_first_only",
            "compared_second_only",
            "compared_keys_agree",
            "no_equivalent_in",
        ],
    );
    assert!(
        !walk.contains("theorem "),
        "the computation unit carries no proof"
    );
    let mut env = ElabEnv::new().expect("Strict computation environment");
    env.elaborate_isolated_file_strict_v1(&[root()], &format!("{walk}{ORACLE_INPUTS}"))
        .expect("walk, projections and oracle inputs elaborate");
    env
}

/// Source: §3.11's Completion laws and the frame's AC-1/AC-3.
/// Promise class: durable invariant.
/// MEASURED: loading MergeJoin after its import closure leaves the
/// `trusted_base()` identity set equal; every declaration the module owns is
/// Transparent or Inductive; the five operations and three laws are owned
/// Transparent declarations.
/// CLAIMED: the walk and the three laws are checked definitions that add no
/// trusted identity and no `Axiom`.
/// THE GAP: inherited provider trust is not fixed here, and neither is a
/// declaration count; extra checked private helpers stay green. A new
/// trusted identity, an owned Opaque or Primitive declaration, or a missing
/// public name is breaking.
#[test]
fn exact_trust_and_owned_public_api() {
    let mut env = providers();
    let before = env.env.trusted_base().into_iter().collect::<BTreeSet<_>>();
    assert!(!before.is_empty(), "providers inherit a nonempty trust set");
    let owned = env
        .elaborate_module_from_roots(&[root()], MODULE)
        .expect("MergeJoin roots-loads");
    let after = env.env.trusted_base().into_iter().collect::<BTreeSet<_>>();
    eprintln!(
        "MergeJoin trusted GlobalIds: {} -> {}; owned declarations: {}",
        before.len(),
        after.len(),
        owned.len()
    );
    assert_eq!(before, after, "MergeJoin adds no trusted GlobalIds");
    for id in &owned {
        assert!(
            matches!(
                env.env.lookup(*id),
                Some(Decl::Transparent { .. } | Decl::Inductive(_))
            ),
            "owned declaration {id:?} is checked, not postulated"
        );
    }
    for name in PUBLIC {
        let id = env.globals[&format!("{MODULE}.{name}")];
        assert!(owned.contains(&id), "MergeJoin owns {name}");
        assert!(
            matches!(env.env.lookup(id), Some(Decl::Transparent { .. })),
            "{name} is a checked Transparent declaration"
        );
    }
}

/// Source: §3.11 Completion laws and the frame's AC-1.
/// Promise class: durable invariant.
/// MEASURED: three open clients whose types are the §3.11 law statements,
/// each closed by applying the owned law, elaborate after the module loads,
/// and each body cites the owned law Const.
/// CLAIMED: each law is kernel-checked at its stated type and binder order.
/// THE GAP: a client that checked by unfolding rather than applying the law
/// would not cite it, so the citation is asserted. A changed premise, binder
/// order or result type is breaking.
#[test]
fn completion_laws_check_at_stated_types() {
    let mut env = loaded();
    env.elaborate_file(LAW_CLIENTS)
        .expect("the three law clients elaborate");
    cites(&env, "open_sound", "merge_join_sound");
    cites(&env, "open_count", "merge_join_count");
    cites(&env, "open_unpaired", "merge_join_unpaired");
}

/// Source: §3.11 row type and run rule. Promise class: durable invariant.
/// MEASURED: under a comparator that makes every pair equivalent, `0 5`
/// against `1 2` yields `InBoth 0 1`, `InBoth 0 2`, `InBoth 5 1`,
/// `InBoth 5 2` in that order; the joined first-input column is `0 0 5 5`,
/// and both unpaired columns are empty (closed empty-list equations collapse
/// under observational reduction, so they close with `Proved`).
/// CLAIMED: a joined row keeps both payloads, each first record pairs with
/// the whole run in second-input order before the next first record, and
/// the joined column takes the first-input payload.
/// THE GAP: the release-shape input pairs identical values, so only
/// distinct equivalent payloads can tell the two payloads apart, and only a
/// run of two distinct first records shows the cross-product order. A
/// swapped payload, a one-for-one pairing or a reordered run is breaking.
#[test]
fn joined_rows_keep_both_payloads_as_cross_product() {
    let mut env = loaded();
    env.elaborate_file(&format!(
        r#"
import {MODULE} (merge_join, compared_first_only, compared_second_only)

import Algorithm.Sorting.SortedCompare (Compared, InBoth, compared_common)

fn payload_tie (x : Nat) (y : Nat) : Bool = True

const payload_five : Nat = Suc (Suc (Suc (Suc (Suc Zero))))

const payload_first : List Nat = Cons Nat Zero (Cons Nat payload_five (Nil Nat))

const payload_second : List Nat = Cons Nat (Suc Zero) (Cons Nat (Suc (Suc Zero)) (Nil Nat))

const payload_rows : List (Compared Nat) =
  merge_join Nat payload_tie payload_first payload_second

theorem payload_cross_product
    : Equal
        (List (Compared Nat))
        payload_rows
        (Cons (Compared Nat) (InBoth Nat Zero (Suc Zero))
          (Cons (Compared Nat) (InBoth Nat Zero (Suc (Suc Zero)))
            (Cons (Compared Nat) (InBoth Nat payload_five (Suc Zero))
              (Cons (Compared Nat) (InBoth Nat payload_five (Suc (Suc Zero)))
                (Nil (Compared Nat)))))) =
  Refl

theorem payload_joined_column
    : Equal (List Nat) (compared_common Nat payload_rows)
        (Cons Nat Zero (Cons Nat Zero (Cons Nat payload_five (Cons Nat payload_five (Nil Nat))))) =
  Refl

theorem payload_no_first_only : Equal (List Nat) (compared_first_only Nat payload_rows) (Nil Nat) =
  Proved

theorem payload_no_second_only
    : Equal (List Nat) (compared_second_only Nat payload_rows) (Nil Nat) =
  Proved
"#
    ))
    .expect("joined-row payload checks elaborate");
}

/// Source: §3.11's worked input, `a b b c` against `b b d`. Promise class:
/// durable invariant.
/// MEASURED: on `0 1 1 2` against `1 1 3` the walk's rows are exactly
/// first-only `0`, four joined `1` rows, first-only `2` and second-only
/// `3`; the unpaired columns are `0 2` and `3`; the joined count of `1` is
/// four.
/// CLAIMED: equal-key runs pair as a full cross product and unpaired records
/// keep their input order.
/// THE GAP: closed conversion on one input does not establish the general
/// laws; the open clients and mutation controls check those. A lost or
/// extra row is breaking.
#[test]
fn release_shape_joins_runs_as_cross_product() {
    let mut env = loaded();
    env.elaborate_file(&format!("{SHAPE_IMPORTS}{SHAPE_ACCEPTED}"))
        .expect("release-shape case elaborates");
    for check in [
        "shape_rows_exact",
        "shape_first_unpaired",
        "shape_second_unpaired",
        "shape_joined_count",
    ] {
        assert!(env.globals.contains_key(check), "{check} is checked");
    }
}

/// Source: §3.11's worked input, refused twin. Promise class: durable
/// invariant.
/// MEASURED: after the accepted case elaborates, a claim that the joined
/// count of `1` is two is refused by the elaborator at its own closing
/// `Refl` with the pinned reason.
/// CLAIMED: the walk does not pair the runs one for one; the disagreement is
/// on rows, not import, parsing, evaluation or termination.
/// THE GAP: the refusal is located by span and reason, so a failure in the
/// accepted block or an unrelated error does not satisfy it. Accepting the
/// twin is breaking.
#[test]
fn release_shape_one_for_one_twin_refuses_at_closing_refl() {
    let mut env = loaded();
    env.elaborate_file(&format!("{SHAPE_IMPORTS}{SHAPE_ACCEPTED}"))
        .expect("accepted case elaborates before the twin");
    refuses_closing_refl(&mut env, SHAPE_ONE_FOR_ONE_TWIN, "one-for-one twin");
}

/// Source: seed case `merge-join-cross-product`. Promise class: durable
/// invariant.
/// MEASURED: the case's fence elaborates as written after the module loads,
/// closing its exact seven-row list with `Refl`, the input product of four,
/// the joined count equal to that product, and the §3.10 walk's joined
/// count of two on the same inputs.
/// CLAIMED: equal-key runs join as the full cross product, ordered by first
/// record and then by second record, with both payloads kept; the one-for-one
/// walk on the same inputs differs in exactly that count.
/// THE GAP: closed conversion on one input does not establish the general
/// laws; the open clients and mutation controls check those. A reordered,
/// lost or extra row, or a wrong payload, is breaking.
#[test]
fn seed_cross_product_case_accepts() {
    let mut env = loaded();
    env.elaborate_file(case("merge-join-cross-product"))
        .expect("seed accepted case elaborates as written");
    for check in [
        "rows_in_order",
        "product_is_four",
        "join_has_input_product",
        "one_for_one_has_two",
    ] {
        assert!(env.globals.contains_key(check), "{check} is checked");
    }
}

/// Source: seed case `merge-join-refuses-one-for-one`. Promise class:
/// durable invariant.
/// MEASURED: the twin is appended to the shared block and elaborated in a
/// fresh environment, as the seed directs; the kernel rejects it with a type
/// mismatch whose span covers the twin's own closing `Proved` and lies
/// inside the twin's declaration.
/// CLAIMED: a one-for-one joined count of two cannot equal the input product
/// of four; the refusal is about rows, not import, parsing, evaluation or
/// termination.
/// THE GAP: the refusal is located by span and kind, and the span is past the
/// whole shared block, so a failure in the accepted block or in an import
/// does not satisfy it. Accepting the twin is breaking.
#[test]
fn seed_one_for_one_twin_refuses_at_closing_proved() {
    let shared = case("merge-join-cross-product");
    let twin = case("merge-join-refuses-one-for-one");
    let source = format!("{shared}\n\n{twin}");
    let claim = source.len() - twin.len();
    let proof = source.rfind("Proved").expect("twin's own proof term");
    assert!(claim < proof, "the closing Proved is the twin's");
    let mut env = loaded();
    match env
        .elaborate_file(&source)
        .expect_err("one-for-one twin must be refused")
    {
        ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span,
        } if claim <= span.start
            && span.start <= proof
            && proof + "Proved".len() <= span.end
            && span.end <= source.len() =>
        {
            eprintln!("one-for-one seed twin: kernel type mismatch at {span:?}");
        }
        other => panic!("one-for-one seed twin must refuse at its Proved: {other:?}"),
    }
}

/// Source: the frame's AC-1, first mutation. Promise class: durable
/// invariant.
/// MEASURED: the count law's dependency closure, cut from the shipped
/// source, elaborates. With the run step paired one for one it is refused
/// in a theorem other than the case split, and the case split's own
/// closure still checks. On the closed oracle input the honest walk closes
/// the instantiated count equation with `Refl` and the mutant walk is
/// refused at that `Refl`.
/// CLAIMED: the count law is checked against the walk's actual run step,
/// and the one-for-one mutant falsifies it, so no proof could check.
/// THE GAP: the mutant is a textual replacement of the one honest run step
/// and its copies in the case split; a reshaped walk fails the exactly-once
/// precondition rather than passing. Accepting the mutant's closure or its
/// oracle equation is breaking.
#[test]
fn one_for_one_mutant_leaves_count_refused() {
    let honest = package_source(None);
    let mutant = package_source(Some((RUN_ROWS, ONE_FOR_ONE)));
    assert_eq!(
        closure_refusal(&honest, "merge_join_count"),
        None,
        "honest count closure checks"
    );
    assert_eq!(
        closure_refusal(&mutant, "into_cases"),
        None,
        "the case split follows the mutated walk"
    );
    let refused = closure_refusal(&mutant, "merge_join_count")
        .expect("one-for-one mutant leaves the count law refused");
    assert!(
        !refused.starts_with("into_cases"),
        "the refusal lies in the count proof, not the case split: {refused}"
    );
    computations(&honest)
        .elaborate_file(ORACLE_COUNT)
        .expect("honest walk joins the oracle's runs as a cross product");
    refuses_closing_refl(
        &mut computations(&mutant),
        ORACLE_COUNT,
        "one-for-one oracle",
    );
}

/// Source: the frame's AC-1, second mutation. Promise class: durable
/// invariant.
/// MEASURED: the unpaired law's dependency closure elaborates. With the
/// first-only row dropped it is refused in a theorem other than the case
/// split, while the count law's closure still checks. On the closed oracle
/// input the honest walk closes the instantiated first-unpaired equation
/// with `Refl`, the mutant is refused at that `Refl`, and the mutant still
/// closes the count equation.
/// CLAIMED: the unpaired law is checked against the walk's actual
/// first-only step, and this mutant falsifies it while keeping the count
/// law true, so the refusal belongs to the unpaired law.
/// THE GAP: as for the one-for-one control, the mutant is a checked textual
/// replacement. Accepting the mutant's unpaired closure or its oracle is
/// breaking.
#[test]
fn dropped_first_only_mutant_leaves_unpaired_refused() {
    let honest = package_source(None);
    let mutant = package_source(Some((FIRST_ONLY_ROW, DROP_FIRST_ONLY)));
    assert_eq!(
        closure_refusal(&honest, "merge_join_unpaired"),
        None,
        "honest unpaired closure checks"
    );
    assert_eq!(
        closure_refusal(&mutant, "merge_join_count"),
        None,
        "dropping a first-only row keeps the count law checked"
    );
    let refused = closure_refusal(&mutant, "merge_join_unpaired")
        .expect("dropped first-only mutant leaves the unpaired law refused");
    assert!(
        !refused.starts_with("into_cases"),
        "the refusal lies in the unpaired proof, not the case split: {refused}"
    );
    computations(&honest)
        .elaborate_file(ORACLE_UNPAIRED_FIRST)
        .expect("honest walk keeps the oracle's unpaired first records");
    let mut mutant_walk = computations(&mutant);
    mutant_walk
        .elaborate_file(ORACLE_COUNT)
        .expect("dropped first-only mutant still joins the runs");
    refuses_closing_refl(
        &mut mutant_walk,
        ORACLE_UNPAIRED_FIRST,
        "dropped first-only oracle",
    );
}
