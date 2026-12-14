//! Checked clients for `spec/50-stdlib/57-collections-and-views.md` §3.10,
//! the two-input sorted walk in `Algorithm.Sorting.SortedCompare`.
//!
//! The seed `conformance/stdlib/collections/seed-sorted-compare.md` is run as
//! written: each case's Ken fence is selected by the case's own heading,
//! never by position in the file. The mutation controls derive every mutant
//! from the shipped package source through the parser's declaration spans.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{extract_ken_md, Decl as SourceDecl, ElabEnv, ElabError};
use ken_kernel::{Decl, Term};

const MODULE: &str = "Algorithm.Sorting.SortedCompare";
const PACKAGE: &str =
    include_str!("../../../catalog/packages/Algorithm/Sorting/SortedCompare.ken.md");
const SEED: &str = include_str!("../../../conformance/stdlib/collections/seed-sorted-compare.md");
const PUBLIC: [&str; 8] = [
    "sorted_compare",
    "compared_first",
    "compared_second",
    "compared_common",
    "compared_value",
    "sorted_compare_recovers",
    "sorted_compare_common_count",
    "sorted_compare_sorted",
];
const CONSTRUCTORS: [&str; 3] = ["FirstOnly", "SecondOnly", "InBoth"];

/// The three Completion laws at the §3.10 statement types, each closed by
/// the owned law. The bodies apply the law, so a client checks only if the
/// law's type is the stated one up to conversion.
const LAW_CLIENTS: &str = r#"
import Algorithm.Sorting.SortedCompare
  (Compared,
    sorted_compare,
    compared_first,
    compared_second,
    compared_common,
    compared_value,
    sorted_compare_recovers,
    sorted_compare_common_count,
    sorted_compare_sorted)

import Core.Classes.LawfulClasses (IsTrue, bool_or)

import Core.Logic.Conjunction (And)

import Data.Collections.Derived (count, eq_from_ord, is_sorted, map)

import Data.Numeric.Nat.Order (min)

theorem open_recovers
      (a : Type)
      (le : a → a → Bool)
      (xs : List a)
      (ys : List a)
    : And
        (Equal (List a) (compared_first a (sorted_compare a le xs ys)) xs)
        (Equal (List a) (compared_second a (sorted_compare a le xs ys)) ys) =
  sorted_compare_recovers a le xs ys

theorem open_common_count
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
        (count a (eq_from_ord a le) v (compared_common a (sorted_compare a le xs ys)))
        (min (count a (eq_from_ord a le) v xs) (count a (eq_from_ord a le) v ys)) =
  sorted_compare_common_count a le transitive xs ys sx sy v

theorem open_sorted
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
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
    : is_sorted a le (map (Compared a) a (compared_value a) (sorted_compare a le xs ys)) =
  sorted_compare_sorted a le total transitive xs ys sx sy
"#;

/// Closed inputs for the value oracle: `0 1 1 2` against `1 2 3` under
/// `leq_nat`, where `1` occurs twice in the first input and once in the
/// second.
const ORACLE_IMPORT: &str = "import Core.Classes.LawfulClasses (leq_nat)\n\n";
const ORACLE_INPUTS: &str = r#"
const oracle_first : List Nat =
  Cons Nat Zero (Cons Nat (Suc Zero) (Cons Nat (Suc Zero) (Cons Nat (Suc (Suc Zero)) (Nil Nat))))

const oracle_second : List Nat =
  Cons Nat (Suc Zero) (Cons Nat (Suc (Suc Zero)) (Cons Nat (Suc (Suc (Suc Zero))) (Nil Nat)))
"#;
const ORACLE_RECOVERS: &str = r#"
theorem oracle_recovers_second
    : Equal
        (List Nat)
        (compared_second Nat (sorted_compare Nat leq_nat oracle_first oracle_second))
        oracle_second =
  Refl
"#;
/// The count equation is compared as singleton lists: a closed `Nat`
/// equation collapses under observational reduction before `Refl` is
/// reached, while the list form keeps the refusal at the closing `Refl`.
const ORACLE_COMMON_COUNT: &str = r#"
theorem oracle_common_count
    : Equal
        (List Nat)
        (Cons
          Nat
          (count
            Nat
            (eq_from_ord Nat leq_nat)
            (Suc Zero)
            (compared_common Nat (sorted_compare Nat leq_nat oracle_first oracle_second)))
          (Nil Nat))
        (Cons
          Nat
          (min
            (count Nat (eq_from_ord Nat leq_nat) (Suc Zero) oracle_first)
            (count Nat (eq_from_ord Nat leq_nat) (Suc Zero) oracle_second))
          (Nil Nat)) =
  Refl
"#;

/// The honest common-row step of the walk, and the two mutants AC-1 names.
const COMMON_ROW: &str = "(InBoth a x y) (rest yt)";
const CURSOR_STAY: &str = "(InBoth a x y) (rest (Cons a y yt))";
const COMMON_AS_FIRST: &str = "(FirstOnly a x) (rest (Cons a y yt))";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
}

/// The modules `SortedCompare` imports, loaded first so that the trust
/// comparison isolates what `SortedCompare` itself adds.
fn providers() -> ElabEnv {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Logic.Conjunction",
        "Core.Logic.Transport",
        "Data.Collections.Derived",
        "Data.Numeric.Nat.Order",
    ] {
        env.elaborate_module_from_roots(&[root()], provider)
            .unwrap_or_else(|error| panic!("provider {provider} roots-loads: {error:?}"));
    }
    env
}

fn loaded() -> ElabEnv {
    let mut env = providers();
    env.elaborate_module_from_roots(&[root()], MODULE)
        .expect("SortedCompare roots-loads");
    env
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

/// The package's checked source with `mutant` in place of the honest common
/// row step. The honest step must occur exactly once, so a reshaped walk
/// fails here instead of silently testing an unmutated package.
fn package_source(mutant: Option<&str>) -> String {
    let source = extract_ken_md(PACKAGE)
        .expect("SortedCompare fences extract")
        .source;
    assert_eq!(
        source.matches(COMMON_ROW).count(),
        1,
        "the walk has one honest common-row step to mutate"
    );
    match mutant {
        Some(replacement) => source.replacen(COMMON_ROW, replacement, 1),
        None => source,
    }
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

/// Elaborate `law`'s closure from `source`; on refusal, name the theorem
/// that was refused. Import, name and parse failures are not refusals.
fn law_closure_refusal(source: &str, law: &str) -> Option<String> {
    let unit = closure(source, &[law]);
    match elaborate_unit(&unit) {
        Ok(()) => None,
        Err(error @ (ElabError::ParseError { .. } | ElabError::UnboundName { .. })) => {
            panic!("{law} closure must reach checking, not fail on names: {error:?}")
        }
        Err(error) => {
            let span = match &error {
                ElabError::KernelRejected { span, .. } | ElabError::TypeMismatch { span, .. } => {
                    span.clone()
                }
                other => panic!("{law} closure refusal is a type refusal: {other:?}"),
            };
            let theorem = is_theorem_at(&unit, span.start)
                .unwrap_or_else(|| panic!("{law} refusal span {span:?} lies in a declaration"));
            eprintln!("{law}: refused in {theorem}");
            Some(theorem)
        }
    }
}

/// The walk and projections of `source` with no proof at all, plus the
/// closed oracle inputs. A mutant walk reaches the value oracle here even
/// though every package proof that mentions it is refused.
fn computations(source: &str) -> ElabEnv {
    let walk = closure(
        source,
        &[
            "sorted_compare",
            "compared_first",
            "compared_second",
            "compared_common",
            "compared_value",
        ],
    );
    assert!(
        !walk.contains("theorem "),
        "the computation unit carries no proof"
    );
    let mut env = ElabEnv::new().expect("Strict computation environment");
    env.elaborate_isolated_file_strict_v1(
        &[root()],
        &format!("{ORACLE_IMPORT}{walk}{ORACLE_INPUTS}"),
    )
    .expect("walk, projections and oracle inputs elaborate");
    env
}

/// Source: §3.10's Completion laws and the frame's AC-1/AC-3.
/// Promise class: durable invariant.
/// MEASURED: loading SortedCompare after its import closure leaves the
/// `trusted_base()` identity set equal; every declaration the module owns is
/// Transparent or Inductive; the five operations and three laws are owned
/// Transparent declarations; the three constructors resolve.
/// CLAIMED: the walk and the three laws are checked definitions that add no
/// trusted identity and no `Axiom`.
/// THE GAP: inherited provider trust is not fixed here, and neither is an
/// export count; extra checked private helpers stay green. A new trusted
/// identity, an owned Opaque or Primitive declaration, or a missing public
/// name is breaking.
#[test]
fn exact_trust_and_owned_public_api() {
    let mut env = providers();
    let before = env.env.trusted_base().into_iter().collect::<BTreeSet<_>>();
    assert!(!before.is_empty(), "providers inherit a nonempty trust set");
    let owned = env
        .elaborate_module_from_roots(&[root()], MODULE)
        .expect("SortedCompare roots-loads");
    let after = env.env.trusted_base().into_iter().collect::<BTreeSet<_>>();
    eprintln!(
        "SortedCompare trusted GlobalIds: {} -> {}; owned declarations: {}",
        before.len(),
        after.len(),
        owned.len()
    );
    assert_eq!(before, after, "SortedCompare adds no trusted GlobalIds");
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
        assert!(owned.contains(&id), "SortedCompare owns {name}");
        assert!(
            matches!(env.env.lookup(id), Some(Decl::Transparent { .. })),
            "{name} is a checked Transparent declaration"
        );
    }
    let mut constructors = loaded();
    constructors
        .elaborate_file(&format!(
            "import {MODULE} (Compared, {})\n\nconst rows : List (Compared Nat) = \
             Cons (Compared Nat) (FirstOnly Nat Zero) (Cons (Compared Nat) \
             (SecondOnly Nat Zero) (Cons (Compared Nat) (InBoth Nat Zero Zero) \
             (Nil (Compared Nat))))",
            CONSTRUCTORS.join(", ")
        ))
        .expect("the three exported constructors build rows");
}

/// Source: §3.10 Completion laws and the frame's AC-1.
/// Promise class: durable invariant.
/// MEASURED: three open clients whose types are the §3.10 law statements,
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
    cites(&env, "open_recovers", "sorted_compare_recovers");
    cites(&env, "open_common_count", "sorted_compare_common_count");
    cites(&env, "open_sorted", "sorted_compare_sorted");
}

/// Source: §3.10 projection rules and `compared_value`. Promise class:
/// durable invariant.
/// MEASURED: under a comparator that makes every pair equivalent, `0`
/// against `1` yields the single row `InBoth 0 1`; the first column is `0`,
/// the second `1`, the common column `0`, and the row values `0`.
/// CLAIMED: a common row keeps both payloads, and the common column and the
/// row value take the first-input payload, as the contract states.
/// THE GAP: every seed input pairs identical values, so only distinct
/// equivalent payloads can tell the two payloads apart. Taking the
/// second-input payload in either place, or dropping one, is breaking.
#[test]
fn common_rows_keep_both_payloads() {
    let mut env = loaded();
    env.elaborate_file(&format!(
        r#"
import {MODULE} (Compared, InBoth, sorted_compare, compared_first, compared_second, compared_common, compared_value)

import Data.Collections.Derived (map)

fn payload_tie (x : Nat) (y : Nat) : Bool = True

const payload_first : List Nat = Cons Nat Zero (Nil Nat)

const payload_second : List Nat = Cons Nat (Suc Zero) (Nil Nat)

const payload_rows : List (Compared Nat) =
  sorted_compare Nat payload_tie payload_first payload_second

theorem payload_one_common_row
    : Equal
        (List (Compared Nat))
        payload_rows
        (Cons (Compared Nat) (InBoth Nat Zero (Suc Zero)) (Nil (Compared Nat))) =
  Refl

theorem payload_first_column : Equal (List Nat) (compared_first Nat payload_rows) payload_first =
  Refl

theorem payload_second_column
    : Equal (List Nat) (compared_second Nat payload_rows) payload_second =
  Refl

theorem payload_common_column
    : Equal (List Nat) (compared_common Nat payload_rows) payload_first =
  Refl

theorem payload_row_values
    : Equal (List Nat) (map (Compared Nat) Nat (compared_value Nat) payload_rows) payload_first =
  Refl
"#
    ))
    .expect("common-row payload checks elaborate");
}

/// Source: seed case `sorted-compare-recovers`. Promise class: durable
/// invariant.
/// MEASURED: the case's fence elaborates as written after the module loads,
/// closing its exact row list, both projections, the honest resume and the
/// cursor-stay controls.
/// CLAIMED: on this input the common rows pair one occurrence from each side
/// and both inputs are recovered exactly.
/// THE GAP: closed conversion on one input does not establish the general
/// laws; the open clients and mutation controls check those. A collapsed
/// duplicate or a lost occurrence is breaking.
#[test]
fn seed_recovers_case_accepts() {
    let mut env = loaded();
    env.elaborate_file(case("sorted-compare-recovers"))
        .expect("seed accepted case elaborates as written");
    for check in [
        "ordered_tags",
        "first_recovers",
        "second_recovers",
        "correct_resume",
        "cursor_stay_first",
        "cursor_stay_second",
    ] {
        assert!(env.globals.contains_key(check), "{check} is checked");
    }
}

/// Source: seed case `sorted-compare-refuses-cursor-stay`. Promise class:
/// durable invariant.
/// MEASURED: after the accepted case elaborates, the refused twin is refused
/// by the elaborator at its own closing `Refl` with the pinned reason.
/// CLAIMED: a walk that keeps the second cursor on a common row cannot
/// recover the second input; the refusal is about rows, not import,
/// parsing, evaluation or termination.
/// THE GAP: the refusal is located by span and reason, so a failure in the
/// accepted block or an unrelated error does not satisfy it. Accepting the
/// twin is breaking.
#[test]
fn seed_cursor_stay_twin_refuses_at_closing_refl() {
    let mut env = loaded();
    env.elaborate_file(case("sorted-compare-recovers"))
        .expect("accepted case elaborates before the twin");
    refuses_closing_refl(
        &mut env,
        case("sorted-compare-refuses-cursor-stay"),
        "cursor-stay twin",
    );
}

/// Source: the frame's AC-1, first mutation. Promise class: durable
/// invariant.
/// MEASURED: the recovery law's dependency closure, cut from the shipped
/// source, elaborates; with only the common row's second cursor held in
/// place it is refused in a theorem, not in the walk. On the closed oracle
/// input the honest walk closes the recovery equation with `Refl` and the
/// mutant walk is refused at that `Refl`.
/// CLAIMED: the recovery law is checked against the walk's actual common
/// step, and the cursor-stay mutant falsifies it, so no proof could check.
/// THE GAP: the mutant is a textual replacement of the one honest step; a
/// reshaped walk fails the exactly-once precondition rather than passing.
/// Accepting the mutant's closure or its oracle equation is breaking.
#[test]
fn cursor_stay_mutant_leaves_recovery_refused() {
    let honest = package_source(None);
    let mutant = package_source(Some(CURSOR_STAY));
    assert_eq!(
        law_closure_refusal(&honest, "sorted_compare_recovers"),
        None,
        "honest recovery closure checks"
    );
    assert!(
        law_closure_refusal(&mutant, "sorted_compare_recovers").is_some(),
        "cursor-stay mutant leaves the recovery law refused"
    );
    computations(&honest)
        .elaborate_file(ORACLE_RECOVERS)
        .expect("honest walk recovers the oracle's second input");
    refuses_closing_refl(
        &mut computations(&mutant),
        ORACLE_RECOVERS,
        "cursor-stay oracle",
    );
}

/// Source: the frame's AC-1, second mutation. Promise class: durable
/// invariant.
/// MEASURED: the common-count law's dependency closure elaborates; with the
/// common row emitted as a first-only row it is refused in a theorem, not
/// in the walk. On the closed oracle input the honest walk closes the
/// common-count equation with `Refl`, the mutant is refused at that `Refl`,
/// and the mutant still closes the recovery equation.
/// CLAIMED: the common-count law is checked against the walk's actual common
/// step, and this mutant falsifies it while keeping recovery true, so the
/// refusal belongs to the count law.
/// THE GAP: as for the cursor-stay control, the mutant is a checked textual
/// replacement. Accepting the mutant's count closure or its count oracle is
/// breaking.
#[test]
fn common_as_first_mutant_leaves_common_count_refused() {
    let honest = package_source(None);
    let mutant = package_source(Some(COMMON_AS_FIRST));
    assert_eq!(
        law_closure_refusal(&honest, "sorted_compare_common_count"),
        None,
        "honest common-count closure checks"
    );
    assert!(
        law_closure_refusal(&mutant, "sorted_compare_common_count").is_some(),
        "common-as-first mutant leaves the common-count law refused"
    );
    computations(&honest)
        .elaborate_file(ORACLE_COMMON_COUNT)
        .expect("honest walk pairs the oracle's common occurrence");
    let mut mutant_walk = computations(&mutant);
    mutant_walk
        .elaborate_file(ORACLE_RECOVERS)
        .expect("common-as-first mutant still recovers the second input");
    refuses_closing_refl(
        &mut mutant_walk,
        ORACLE_COMMON_COUNT,
        "common-as-first oracle",
    );
}
