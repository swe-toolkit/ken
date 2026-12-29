//! CAT-DERIVED-PUB-EXPORT acceptance controls.
//!
//! Promise class: durable invariants. The structural collection operations
//! retain their checked identities: length, foldl, list_append, list_concat
//! and reverse_onto come from `Data.Collections.List` through Derived's
//! re-export; the remaining operations are Derived-owned.
//! The two `nth` bound
//! proofs, five `list_append` attached proofs (the three monoid laws,
//! `list_append::length`, and `list_append::count`), the `map::{id, fusion, append}`
//! proofs, and the checked `reverse::{append, cons, involutive, perm}` proofs
//! are published beside
//! their subjects.
//! Generic `Perm`, `insert`, `sort`, public `take`, and `zip`, with their
//! attached proofs where applicable, are exported; proof helpers and the
//! `List Bool` carrier remain private.
//! Generic Ω-list membership and its nine checked lift/transport laws are
//! public beside their Derived-owned providers, including filter soundness
//! and completeness. Structural `is_sorted` is Derived-owned and public.
//! List concatenation and Ω-valued
//! all-elements membership are public for finite-word language evidence.

use std::collections::BTreeSet;
use std::path::PathBuf;

#[path = "support/catalog_or.rs"]
mod catalog_or;
#[path = "support/checked_is_true.rs"]
mod checked_is_true;

use ken_elaborator::{parser, Decl, ElabEnv, ElabError, ExportForm};
use ken_kernel::{GlobalId, Term};

const DERIVED: &str = "Data.Collections.Derived";
const DERIVED_KEN_MD: &str =
    include_str!("../../../catalog/packages/Data/Collections/Derived.ken.md");

fn catalog_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("catalog/packages")
}

fn load_derived() -> ElabEnv {
    let mut env = ElabEnv::new().expect("base environment");
    env.elaborate_module_from_roots(&[catalog_root()], DERIVED)
        .expect("Derived must elaborate through the real roots loader");
    env
}

fn term_mentions(term: &Term, target: GlobalId) -> bool {
    match term {
        Term::Const { id, .. } | Term::IndFormer { id, .. } | Term::Constructor { id, .. }
            if *id == target =>
        {
            true
        }
        Term::Elim { fam, .. } if *fam == target => true,
        _ => term
            .children()
            .into_iter()
            .any(|child| term_mentions(child, target)),
    }
}

fn assert_transparent_body_mentions(env: &ElabEnv, wrapper: &str, provider: GlobalId) {
    let wrapper = env.globals[wrapper];
    let (_, body) = env
        .env
        .transparent_body(wrapper)
        .expect("consumer wrapper must remain transparent");
    assert!(
        term_mentions(&body, provider),
        "consumer wrapper must retain the selected Derived provider GlobalId"
    );
}

/// MEASURED: real selective imports accept the public collection operations, and
/// each consumer wrapper retains its checked provider identity, including
/// the five that the base List package owns. CLAIMED: visibility
/// changes only the interface, never identity or computation. THE GAP: existing
/// package tests own the operations' behavior.
#[test]
fn derived_exports_all_authorized_operation_identities() {
    let mut env = load_derived();
    let providers = [
        ("map", "cat_derived_pub_map"),
        ("map::id", "cat_derived_pub_map_id"),
        ("map::fusion", "cat_derived_pub_map_fusion"),
        ("map::append", "cat_derived_pub_map_append"),
        ("filter", "cat_derived_pub_filter"),
        ("is_sorted", "cat_derived_pub_is_sorted"),
        ("list_append", "cat_derived_pub_list_append"),
        ("list_concat", "cat_derived_pub_list_concat"),
        ("list_all", "cat_derived_pub_list_all"),
        ("nth", "cat_derived_pub_nth"),
        ("take", "cat_derived_pub_take"),
        ("length", "cat_derived_pub_length"),
        ("foldl", "cat_derived_pub_foldl"),
        ("reverse", "cat_derived_pub_reverse"),
        ("reverse_onto", "cat_derived_pub_reverse_onto"),
        ("concat_map", "cat_derived_pub_concat_map"),
        ("eq_from_ord", "cat_derived_pub_eq_from_ord"),
        ("contains", "cat_derived_pub_contains"),
        ("count", "cat_derived_pub_count"),
        ("Perm", "cat_derived_pub_perm"),
        ("insert", "cat_derived_pub_insert"),
        ("sort", "cat_derived_pub_sort"),
        ("bytes_nat_length", "cat_derived_pub_bytes_nat_length"),
    ]
    .map(|(name, wrapper)| {
        let qualified = if matches!(
            name,
            "length" | "foldl" | "list_append" | "list_concat" | "reverse_onto"
        ) {
            format!("Data.Collections.List.{name}")
        } else {
            format!("{DERIVED}.{name}")
        };
        let id = env.globals[&qualified];
        assert!(
            env.env.transparent_body(id).is_some(),
            "{qualified} must retain its transparent provider artifact"
        );
        (id, wrapper)
    });

    let prelude_sorted = env.globals["is_sorted"];
    assert_ne!(
        prelude_sorted,
        env.globals["Data.Collections.Derived.is_sorted"]
    );
    env.elaborate_file(
        "import Data.Collections.Derived \
           (map, filter, is_sorted as catalog_is_sorted, list_append, list_concat, list_all, nth, take, length, foldl, reverse, reverse_onto, concat_map, contains, eq_from_ord, count, Perm, insert, sort, bytes_nat_length)\n\
         import Core.Classes.LawfulClasses (DecEq)\n\
         import Core.Function.Combinators (comp, idf)\n\
         fn cat_derived_pub_map (xs : List Bool) : List Bool = \
           map Bool Bool (\\x. x) xs\n\
         theorem cat_derived_pub_map_id (a : Type) (xs : List a) : \
           Equal (List a) (map a a (idf a) xs) xs = map::id a xs\n\
         theorem cat_derived_pub_map_fusion \
           (a : Type) (b : Type) (c : Type) (g : b → c) (h : a → b) (xs : List a) : \
           Equal (List c) (map a c (comp a b c g h) xs) (map b c g (map a b h xs)) = \
           map::fusion a b c g h xs\n\
         theorem cat_derived_pub_map_append \
           (a : Type) (b : Type) (f : a → b) (xs : List a) (ys : List a) : \
           Equal (List b) \
             (map a b f (list_append a xs ys)) \
             (list_append b (map a b f xs) (map a b f ys)) = \
           map::append a b f xs ys\n\
         fn cat_derived_pub_filter (xs : List Bool) : List Bool = \
           filter Bool (\\x. x) xs\n\
         fn cat_derived_pub_is_sorted (xs : List Bool) : Omega = \
           catalog_is_sorted Bool (\\x y. True) xs\n\
         fn cat_derived_pub_list_append (xs : List Bool) (ys : List Bool) : List Bool = \
           list_append Bool xs ys\n\
         fn cat_derived_pub_list_concat (xs : List (List Bool)) : List Bool = \
           list_concat Bool xs\n\
         fn cat_derived_pub_list_all (p : Bool → Omega) (xs : List Bool) : Omega = \
           list_all Bool p xs\n\
         fn cat_derived_pub_nth (n : Nat) (xs : List Bool) : Option Bool = nth Bool n xs\n\
         fn cat_derived_pub_take (n : Nat) (xs : List Bool) : List Bool = take Bool n xs\n\
         fn cat_derived_pub_length (xs : List Bool) : Nat = length Bool xs\n\
         fn cat_derived_pub_foldl (xs : List Bool) : Bool = \
           foldl Bool Bool (\\seen x. x) True xs\n\
         fn cat_derived_pub_reverse (xs : List Bool) : List Bool = reverse Bool xs\n\
         fn cat_derived_pub_reverse_onto (xs : List Bool) (ys : List Bool) : List Bool = \
           reverse_onto Bool xs ys\n\
         fn cat_derived_pub_singleton (x : Bool) : List Bool = Cons Bool x (Nil Bool)\n\
         fn cat_derived_pub_concat_map (xs : List Bool) : List Bool = \
           concat_map Bool Bool cat_derived_pub_singleton xs\n\
         fn cat_derived_pub_leq (x : Bool) (y : Bool) : Bool = True\n\
         fn cat_derived_pub_eq (x : Bool) (y : Bool) : Bool = True\n\
         fn cat_derived_pub_eq_from_ord (x : Bool) (y : Bool) : Bool = \
           eq_from_ord Bool cat_derived_pub_leq x y\n\
         fn cat_derived_pub_contains (d : DecEq Bool) (xs : List Bool) : Bool = \
           contains Bool d True xs\n\
         fn cat_derived_pub_count (x : Bool) (xs : List Bool) : Nat = \
           count Bool cat_derived_pub_eq x xs\n\
         fn cat_derived_pub_perm (xs : List Bool) (ys : List Bool) : Prop = \
           Perm Bool cat_derived_pub_eq xs ys\n\
         fn cat_derived_pub_insert (xs : List Bool) : List Bool = \
           insert Bool cat_derived_pub_leq True xs\n\
         fn cat_derived_pub_sort (xs : List Bool) : List Bool = \
           sort Bool cat_derived_pub_leq xs\n\
         fn cat_derived_pub_bytes_nat_length (bs : Bytes) : Nat = bytes_nat_length bs",
    )
    .expect("all authorized Derived operations must be selectively importable together");

    for (provider, wrapper) in providers {
        assert_transparent_body_mentions(&env, wrapper, provider);
    }
    catalog_or::list_length_via_derived_reexport(&mut env);
}

struct PublicationQuery {
    surface: String,
    source: String,
    unpublished_names: BTreeSet<String>,
}

fn top_level_publication_queries() -> Vec<PublicationQuery> {
    let extracted = ken_elaborator::literate::extract_ken_md(DERIVED_KEN_MD)
        .expect("Derived literate source must extract");
    let declarations =
        parser::parse_decls(&extracted.source).expect("Derived extracted source must parse");
    let mut queries = Vec::new();

    for declaration in declarations {
        let declaration = declaration.unwrap_pub();
        if let Decl::ExportDecl { form, .. } = declaration {
            let items = match form {
                ExportForm::Facade { items, .. } | ExportForm::InScope { items } => items,
            };
            for item in items {
                let name = item.rename.as_deref().unwrap_or(&item.name);
                queries.push(PublicationQuery {
                    surface: name.to_owned(),
                    source: format!("import {DERIVED} ({name})"),
                    unpublished_names: BTreeSet::from([format!("{DERIVED}.{name}")]),
                });
            }
            continue;
        }
        let direct_name = match declaration {
            Decl::ViewDecl { .. }
            | Decl::LetDecl { .. }
            | Decl::PropDecl { .. }
            | Decl::TheoremDecl { .. }
            | Decl::AxiomDecl { .. }
            | Decl::DataDecl { .. }
            | Decl::ExplicitDataDecl { .. }
            | Decl::TypeAlias { .. }
            | Decl::ClassDecl { .. } => Some(declaration.name()),
            _ => None,
        };
        if let Some(name) = direct_name {
            queries.push(PublicationQuery {
                surface: name.to_owned(),
                source: if name == "is_sorted" {
                    format!("import {DERIVED} (is_sorted as catalog_is_sorted)")
                } else {
                    format!("import {DERIVED} ({name})")
                },
                unpublished_names: BTreeSet::from([format!("{DERIVED}.{name}")]),
            });
            continue;
        }

        let Decl::AttachedProofDecl {
            proof_name,
            subject,
            params,
            theorem,
            body,
            ..
        } = declaration
        else {
            continue;
        };
        let binders = params
            .iter()
            .map(|binder| &extracted.source[binder.span.start..binder.span.end])
            .collect::<Vec<_>>()
            .join(" ");
        let arguments = params
            .iter()
            .flat_map(|binder| binder.names.iter())
            .cloned()
            .collect::<Vec<_>>()
            .join(" ");
        let theorem_and_separator = &extracted.source[theorem.span().start..body.span().start];
        let separator = theorem_and_separator
            .rfind('=')
            .expect("attached proof signature must end at its body separator");
        let theorem = theorem_and_separator[..separator].trim_end();
        let probe = format!("cat_derived_export_probe_{}", queries.len());
        let attached = format!("{subject}::{proof_name}");
        let theorem = if matches!(
            attached.as_str(),
            "insert::sorted" | "sort::sorted" | "sort::sorted_fixed" | "take::sorted"
        ) || subject == "is_sorted"
        {
            catalog_or::rename_sorted_token(theorem, false)
        } else {
            theorem.to_owned()
        };
        let subject_import = if subject == "is_sorted" {
            "is_sorted as catalog_is_sorted"
        } else {
            subject.as_str()
        };
        let proof_reference = if subject == "is_sorted" {
            catalog_or::rename_sorted_token(&attached, false)
        } else {
            attached.clone()
        };
        let signature_imports = match attached.as_str() {
            "list_append::length" => {
                "import Data.Collections.Derived (length)\n\
                 import Data.Numeric.Nat.Arithmetic (add)\n"
            }
            "list_append::count" => {
                "import Data.Collections.Derived (count)\n\
                 import Data.Numeric.Nat.Arithmetic (add)\n"
            }
            "filter::append" | "reverse::append" | "reverse::cons" => {
                "import Data.Collections.Derived (list_append)\n"
            }
            "filter::length" => "import Data.Collections.Derived (length)\n",
            "insert::count" => "import Data.Collections.Derived (count)\n",
            "sort::perm" => "import Data.Collections.Derived (Perm)\n",
            "take::length" => {
                "import Data.Collections.Derived (length)\n\
                 import Data.Numeric.Nat.Order (min)\n"
            }
            "take::member"
            | "insert::member"
            | "sort::member"
            | "sort::member_complete"
            | "filter::empty_if_none" => "import Data.Collections.Derived (list_elem)\n",
            "take::filter_prefix" => "import Data.Collections.Derived (filter, length)\n",
            "take::prefix" => "import Core.Classes.LawfulClasses (leq_nat)\n",
            "take::saturated" => {
                "import Core.Classes.LawfulClasses (leq_nat)\n\
                 import Data.Collections.Derived (length)\n"
            }
            "insert::length" | "sort::length" => "import Data.Collections.Derived (length)\n",
            "insert::stable_class" | "sort::stable_class" => {
                "import Data.Collections.Derived (filter, eq_from_ord)\n\
                 import Core.Classes.LawfulClasses (bool_or)\n"
            }
            "insert::map" | "sort::map" | "take::map" => "import Data.Collections.Derived (map)\n",
            "sort::take_append" => {
                "import Data.Collections.Derived (list_append, take)\n\
                 import Core.Classes.LawfulClasses (bool_or)\n"
            }
            "sort::sorted_fixed" => {
                "import Data.Collections.Derived (is_sorted as catalog_is_sorted)\n"
            }
            "insert::sorted" | "sort::sorted" | "take::sorted" => {
                "import Data.Collections.Derived (is_sorted as catalog_is_sorted)\n\
                 import Core.Classes.LawfulClasses (bool_or)\n"
            }
            _ => "",
        };
        queries.push(PublicationQuery {
            surface: attached.clone(),
            source: format!(
                "import {DERIVED} ({subject_import})\n\
                 {signature_imports}theorem {probe} {binders} : {theorem} = {proof_reference} {arguments}"
            ),
            unpublished_names: BTreeSet::from([
                format!("{DERIVED}.{subject}"),
                format!("{DERIVED}.{attached}"),
            ]),
        });
    }

    queries.sort_by(|left, right| left.surface.cmp(&right.surface));
    queries
}

/// MEASURED: the real roots loader is asked whether every mechanically parsed,
/// publishable top-level definition and every `export` re-export item is visible,
/// including attached proofs via their imported subjects; the successful set is
/// compared with an independent literal contract set. CLAIMED: Derived's
/// complete loader-visible export surface is exactly the authorized
/// collection operations (including list_concat, list_all and the re-exported
/// foldl and reverse_onto), two `nth`
/// bound proofs, five `list_append` attached
/// proofs, three `map` proofs, `reverse::{append, cons, involutive, perm}`,
/// the `reverse_length` theorem and the `concat_map_append` theorem,
/// three generic sort operations (`Perm`, `insert`, `sort`), the attached
/// insert laws and ten attached sort proofs, structural `is_sorted`, public
/// `take` and its seven attached laws, public `zip`, and Ω-list membership with checked
/// lemmas.
/// THE GAP: none
/// within the loader's publication forms represented by Derived's parsed
/// declarations.
#[test]
fn derived_loader_publishes_exactly_its_authorized_export_surface() {
    let mut env = load_derived();
    // Attached-proof probes restate the provider theorem outside Derived's
    // namespace. Select checked IsTrue with an alias once for every query.
    env.elaborate_file(
        "import Core.Classes.LawfulClasses (IsTrue as CatalogIsTrue, leq_nat, bool_leq)\nimport Core.Function.Combinators (comp, idf)",
    )
    .expect("Derived proof dependencies must elaborate for publication queries");
    let published = top_level_publication_queries()
        .into_iter()
        .filter(|query| {
            // `zip` is an R-home rather than a pre-source alias: the Legacy
            // loader retains the unrelated old prelude zip and reports an
            // ambiguity. Ask Strict resolution to select Derived's checked
            // export, and verify removing that selection refuses zip itself.
            if query.surface == "zip" {
                let consumer = "fn cat_derived_imported_zip (xs : List Bool) (ys : List Bool) \
                    : List (Pair Bool Bool) = zip Bool Bool xs ys\n";
                let mut strict = ElabEnv::new().expect("Strict zip publication environment");
                strict
                    .elaborate_isolated_file_strict_v1(
                        &[catalog_root()],
                        &format!("{}\n{consumer}", query.source),
                    )
                    .expect("Derived zip must have a Strict publication route");
                let provider = strict.globals["Data.Collections.Derived.zip"];
                assert_transparent_body_mentions(&strict, "cat_derived_imported_zip", provider);
                let mut absent = ElabEnv::new().expect("Strict zip absent-import environment");
                match absent.elaborate_isolated_file_strict_v1(&[catalog_root()], consumer) {
                    Err(ElabError::UnboundName { name, .. }) => assert_eq!(name, "zip"),
                    Err(error) => panic!("zip absent-import refusal: {error:?}"),
                    Ok(_) => panic!("zip resolved without the Derived import"),
                }
                return true;
            }
            match env.elaborate_file(&checked_is_true::selected_source(&query.source)) {
                Ok(_) => true,
                Err(ElabError::UnboundName { name: rejected, .. }) => {
                    assert!(
                        query.unpublished_names.contains(&rejected),
                        "publication query for {} failed at unrelated name {rejected}",
                        query.surface
                    );
                    false
                }
                Err(other) => panic!(
                    "loader publication query for {} failed: {other:?}\n{}",
                    query.surface, query.source
                ),
            }
        })
        .map(|query| query.surface)
        .collect::<BTreeSet<_>>();

    assert_eq!(
        published,
        BTreeSet::from([
            "bytes_nat_length".to_owned(),
            "concat_map".to_owned(),
            "contains".to_owned(),
            "count".to_owned(),
            "count_cons".to_owned(),
            "count_left_first".to_owned(),
            "count_right_first".to_owned(),
            "eq_from_ord".to_owned(),
            "filter".to_owned(),
            "filter::append".to_owned(),
            "filter::length".to_owned(),
            "filter::empty_if_none".to_owned(),
            "filter_sorted".to_owned(),
            "filter_starts_after".to_owned(),
            "foldl".to_owned(),
            "length".to_owned(),
            "list_append".to_owned(),
            "list_concat".to_owned(),
            "list_all".to_owned(),
            "list_append::assoc".to_owned(),
            "list_append::count".to_owned(),
            "list_append::left_unit".to_owned(),
            "list_append::length".to_owned(),
            "list_append::right_unit".to_owned(),
            "list_elem".to_owned(),
            "list_elem_append_left".to_owned(),
            "list_elem_append_right".to_owned(),
            "list_elem_concat_map".to_owned(),
            "list_elem_filter_complete".to_owned(),
            "list_elem_filter_sound".to_owned(),
            "list_elem_head".to_owned(),
            "list_elem_later".to_owned(),
            "list_elem_map".to_owned(),
            "list_elem_transport".to_owned(),
            "map".to_owned(),
            "map::append".to_owned(),
            "map::fusion".to_owned(),
            "map::id".to_owned(),
            "nth".to_owned(),
            "nth::at_or_beyond_is_none".to_owned(),
            "nth::some_below_length".to_owned(),
            "Perm".to_owned(),
            "insert".to_owned(),
            "insert::count".to_owned(),
            "insert::sorted".to_owned(),
            "insert::member".to_owned(),
            "insert::length".to_owned(),
            "insert::stable_class".to_owned(),
            "insert::comparator_cong".to_owned(),
            "insert::map".to_owned(),
            "is_sorted".to_owned(),
            "sort".to_owned(),
            "sort::perm".to_owned(),
            "sort::sorted".to_owned(),
            "sort::sorted_fixed".to_owned(),
            "sort::length".to_owned(),
            "sort::member".to_owned(),
            "sort::member_complete".to_owned(),
            "sort::stable_class".to_owned(),
            "sort::comparator_cong".to_owned(),
            "sort::take_append".to_owned(),
            "sort::map".to_owned(),
            "take".to_owned(),
            "take::length".to_owned(),
            "take::member".to_owned(),
            "take::sorted".to_owned(),
            "take::filter_prefix".to_owned(),
            "take::prefix".to_owned(),
            "take::saturated".to_owned(),
            "take::map".to_owned(),
            "zip".to_owned(),
            "list_sorted_cons".to_owned(),
            "list_sorted_head".to_owned(),
            "list_sorted_head_bounded".to_owned(),
            "list_sorted_tail".to_owned(),
            "starts_after".to_owned(),
            "reverse".to_owned(),
            "reverse::append".to_owned(),
            "reverse::cons".to_owned(),
            "reverse::involutive".to_owned(),
            "reverse::perm".to_owned(),
            "reverse_length".to_owned(),
            "reverse_onto".to_owned(),
            "concat_map_append".to_owned(),
        ]),
        "the roots loader must publish exactly Derived's authorized export surface: \
         collection operations, attached proofs, sort/prefix laws and membership names"
    );
}
