//! List combinator acceptance: structural `map`, `filter`, and Pair-valued
//! `zip` are checked Derived exports; `length` is re-exported there from the
//! trust-free `Data.Collections.List` provider (`37 §4.1`, §9).

use std::path::PathBuf;

use ken_elaborator::ElabEnv;
use ken_interp::eval::{eval, EvalStore};
use ken_kernel::{whnf, Context, Decl, GlobalId, Term};

#[path = "support/catalog_or.rs"]
mod catalog_or;

fn with_derived_combinators() -> ElabEnv {
    let mut env = ElabEnv::new().expect("base env");
    for name in ["map", "filter", "length"] {
        assert!(
            !env.globals.contains_key(name),
            "{name} must not be prelude-owned"
        );
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("catalog/packages");
    env.elaborate_module_from_roots(&[root], "Data.Collections.Derived")
        .expect("Derived must roots-load with real provider imports");
    for name in ["map", "filter", "length"] {
        let qualified = if name == "length" {
            "Data.Collections.List.length".to_owned()
        } else {
            format!("Data.Collections.Derived.{name}")
        };
        let id = env.globals[&qualified];
        assert!(
            env.env.transparent_body(id).is_some(),
            "{name} must be checked"
        );
        assert!(
            !env.env.trusted_base().contains(&id),
            "{name} adds no trust"
        );
        assert!(
            !env.globals.contains_key(name),
            "{name} must not gain a flat fixture alias"
        );
    }
    env.elaborate_file("import Data.Collections.Derived (map, filter, length)")
        .expect("public Derived operations must import into the client session");
    env
}

/// Promise class: durable prelude-surface invariant.
/// MEASURED: a fresh prelude has no fold binding and still provides a checked,
/// zero-trust zip. CLAIMED: the removed list fold is not registered at the
/// prelude boundary. THE GAP: this probes a fresh ElabEnv, not future imports;
/// provider ownership is checked separately by the Map fixture.
#[test]
fn prelude_registers_zip_without_a_list_fold() {
    let env = ElabEnv::new().expect("base env");
    assert!(
        !env.globals.contains_key("fold"),
        "the prelude must not register the removed list fold"
    );
    let zip = env.globals["zip"];
    assert!(
        matches!(env.env.lookup(zip), Some(Decl::Transparent { .. })),
        "zip remains a checked transparent prelude operation"
    );
    assert!(
        !env.env.trusted_base().contains(&zip),
        "zip adds no trusted-base assumption"
    );
}

/// Promise class: durable checked integration.
/// MEASURED: a Strict client imports Derived's Pair-valued zip with
/// map/filter/length and evaluates their composition to one on singleton
/// inputs. CLAIMED: clients can compose the public structural operations
/// with an explicit provider. THE GAP: the observed singleton length is
/// independent of the pre-source zip's distinct Prod-valued identity.
#[test]
fn list_combinators_compose_with_checked_derived_providers() {
    let mut env = ElabEnv::new().expect("base env");
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    let checked = env
        .elaborate_isolated_file_strict_v1(
            &[root],
            "import Data.Collections.Derived (map, filter, length, zip)\n\
             const uses_all_four_combinators : Nat = \
             length Nat \
               (filter Nat (\\n. match n { Zero |-> True ; Suc m |-> False }) \
                 (map (Pair Nat Nat) Nat (\\p. pair_fst Nat Nat p) \
                   (zip Nat Nat (Cons Nat Zero (Nil Nat)) (Cons Nat Zero (Nil Nat)))))",
        )
        .expect("Strict imported Pair-valued zip composes with Derived operations");
    let id = checked.last().expect("client declaration").def_id;
    let body = match env.env.lookup(id) {
        Some(Decl::Transparent { body, .. }) => body,
        other => panic!("composition must be checked and transparent: {other:?}"),
    };
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    let value = eval(&[], body, &env.env, &mut store);
    let ids = ken_interp::eval::CheckedNatIds::from_prelude(&env.prelude_env);
    match ken_interp::eval::ctor_view(&value, Some(&ids)) {
        Some((id, args)) if id == env.prelude_env.suc_id && args.len() == 1 => {
            assert!(
                matches!(ken_interp::eval::ctor_view(&args[0], Some(&ids)), Some((id, args))
                    if id == env.prelude_env.zero_id && args.is_empty()),
                "singleton composition must count exactly one; got {args:?}"
            );
        }
        other => panic!("singleton composition must count exactly one; got {other:?}"),
    }
}

/// Peel a fully-applied `App` spine to its head `GlobalId` (constructor or
/// const) and its arguments in application order -- mirrors
/// `l3a_acceptance.rs::peel_app_head`, extended to also collect args so the
/// concrete `List` structure below can be walked and compared.
fn peel_app(term: &Term) -> (Option<GlobalId>, Vec<Term>) {
    let mut cur = term;
    let mut args = Vec::new();
    loop {
        match cur {
            Term::App(f, a) => {
                args.push((**a).clone());
                cur = f;
            }
            Term::Constructor { id, .. } | Term::Const { id, .. } => {
                args.reverse();
                return (Some(*id), args);
            }
            _ => {
                args.reverse();
                return (None, args);
            }
        }
    }
}

/// Walk a `List Nat` value (already reduced to whnf) all the way down its
/// `Cons`/`Nil` spine, whnf-reducing each successive tail, and return the
/// `Nat`-typed head terms in order. Panics if the spine is not a `List Nat`
/// shape (only `Cons`/`Nil` heads, each `Cons` applied to exactly the type
/// arg + head + tail).
fn whnf_list_elements(
    env: &ElabEnv,
    nil_id: GlobalId,
    cons_id: GlobalId,
    term: &Term,
) -> Vec<Term> {
    let mut elements = Vec::new();
    let mut cur = whnf(&env.env, &Context::new(), term);
    loop {
        let (head, args) = peel_app(&cur);
        match head {
            Some(id) if id == nil_id => return elements,
            Some(id) if id == cons_id => {
                assert_eq!(
                    args.len(),
                    3,
                    "Cons must be applied to exactly (type, head, tail); got {args:?}"
                );
                elements.push(args[1].clone());
                cur = whnf(&env.env, &Context::new(), &args[2]);
            }
            other => panic!("expected a List Nat spine of Cons/Nil, got head {other:?} in {cur:?}"),
        }
    }
}

/// AC-2 -- Derived's `filter` computes, not merely elaborates. `is_zero` rejects two of
/// the three elements of `[Zero, Suc Zero, Suc (Suc Zero)]`, so a `filter`
/// that type-checked but silently returned its input unchanged (the failure
/// this AC exists to catch) would produce a 3-element list here, not the
/// 1-element `[Zero]` this test asserts.
#[test]
fn ac2_filter_computes_and_rejects_at_least_one_element() {
    let mut env = with_derived_combinators();
    env.elaborate_file("import Data.Collections.Derived")
        .expect("standalone selects the checked filter module");
    let nil_id = env.globals["Nil"];
    let cons_id = env.globals["Cons"];
    let zero_id = env.globals["Zero"];

    let (term, _ty) = env
        .elaborate_expr(
            "ac2_filter_computes_and_rejects_at_least_one_element",
            "Data.Collections.Derived.filter Nat (\\n. match n { Zero |-> True ; Suc m |-> False }) \
             (Cons Nat Zero (Cons Nat (Suc Zero) (Cons Nat (Suc (Suc Zero)) (Nil Nat))))",
        )
        .expect("filter application over a concrete Nat list elaborates");

    let elements = whnf_list_elements(&env, nil_id, cons_id, &term);
    assert_eq!(
        elements.len(),
        1,
        "filter over [Zero, Suc Zero, Suc (Suc Zero)] with is_zero must keep only Zero; got {elements:?}"
    );
    let (kept_head, kept_args) = peel_app(&whnf(&env.env, &Context::new(), &elements[0]));
    assert_eq!(
        kept_head,
        Some(zero_id),
        "the single surviving element must be Zero; got {kept_head:?} {kept_args:?}"
    );
    assert!(
        kept_args.is_empty(),
        "Zero takes no arguments; got {kept_args:?}"
    );
}

/// Promise class: durable trust invariant.
/// MEASURED: prelude zip, qualified Derived.map/filter and base List.length identities
/// are transparent and absent from `trusted_base()`. CLAIMED: using these
/// checked combinators adds no assumptions. THE GAP: this per-name check cannot
/// detect a separately named assumption; the full bare-env trust enumeration below
/// guards inherited membership, and the Derived package gate checks its delta.
#[test]
fn ac5_new_combinators_add_zero_trusted_base_entries() {
    let mut env = with_derived_combinators();
    let trusted = env.env.trusted_base();
    for name in [
        "zip",
        "Data.Collections.Derived.map",
        "Data.Collections.Derived.filter",
        "Data.Collections.List.length",
    ] {
        let id = env.globals[name];
        assert!(
            !trusted.contains(&id),
            "{name} must be a transparent definition, not a trusted-base postulate"
        );
    }
    catalog_or::list_length_via_derived_reexport(&mut env);
}

/// Every `trusted_base()` entry's label, tagged with its `ken_kernel::Decl`
/// kind (LANG-TRUSTED-BASE-LABEL-KIND-TAG D1): `Opaque(name)` for an opaque
/// declaration's own kernel-recorded `name` (`ken_kernel::Decl::Opaque`'s
/// audit label -- what `declare_postulate` was actually called with, which
/// is what `prover.rs`'s "prover unknown goal" and `bytes.rs`'s
/// "BytesRoundTripLaw" both show can diverge from the declaration that
/// raised the obligation), or `Primitive(name)` for a primitive, where
/// `name` is the elaborator's public surface name if one resolves and the
/// literal `"<unregistered>"` otherwise -- some entries are deliberately
/// removed from the public name map after use (`conversions.rs`'s unchecked
/// ABI-scalar narrowing primitives, "not a public API"), so they have no
/// surface name at all, by design rather than by omission, and must still
/// be visible in the enumeration (D2). Tagging by kind is what makes a
/// postulate quietly becoming a primitive under the same spelling visible:
/// before this WP, `Opaque(add_int)` and a same-spelled `Primitive(add_int)`
/// rendered identically as the untagged `"add_int"`. `trusted_base()`'s own
/// filter (`env.rs`) admits only `Opaque` and non-literal `Primitive`
/// declarations, so `Transparent`/`Inductive` are enumerated declarations
/// that can never actually reach this `match`; the arm panics rather than
/// silently mislabeling them, so a regression in that filter reds here
/// instead of producing a wrong tag.
///
/// `env.globals` is a name-to-id map and can alias a checked identity. D3
/// permits exactly the Legacy `bind` / `itree_bind` alias at the captured
/// bind ID and refuses any other alias in the bare prelude. MEASURED: the
/// closed alias inventory and sorted first-spelling inversion; CLAIMED:
/// trust labels are independent of hash iteration order. THE GAP: this is
/// the bare prelude, not a source environment with additional declarations.
fn trusted_base_labels(env: &ElabEnv) -> Vec<String> {
    use ken_kernel::Decl;
    let mut names_by_id: std::collections::BTreeMap<u32, Vec<&String>> = Default::default();
    for (name, id) in &env.globals {
        names_by_id.entry(id.0).or_default().push(name);
    }
    for names in names_by_id.values_mut() {
        names.sort();
    }
    let aliased: Vec<(u32, Vec<&str>)> = names_by_id
        .iter()
        .filter(|(_, names)| names.len() > 1)
        .map(|(id, names)| (*id, names.iter().map(|name| name.as_str()).collect()))
        .collect();
    let bind = env.globals["bind"].0;
    assert_eq!(
        aliased,
        vec![(bind, vec!["bind", "itree_bind"])],
        "the bare environment's only alias is the Legacy itree_bind spelling of bind"
    );
    let by_global_name: std::collections::HashMap<u32, &String> = names_by_id
        .iter()
        .map(|(id, names)| (*id, names[0]))
        .collect();
    let mut labels: Vec<String> = env
        .env
        .trusted_base()
        .iter()
        .map(|id| {
            let decl = env
                .env
                .declarations()
                .iter()
                .find(|d| d.id() == *id)
                .expect("every trusted_base id must resolve to a declaration");
            let surface_name = || {
                by_global_name
                    .get(&id.0)
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| "<unregistered>".to_string())
            };
            match decl {
                Decl::Opaque { name, .. } => format!("Opaque({name})"),
                Decl::Primitive { .. } => format!("Primitive({})", surface_name()),
                Decl::Transparent { .. } | Decl::Inductive(_) => panic!(
                    "trusted_base() yielded a {decl:?} entry; its own filter admits \
                     only Opaque and non-literal Primitive declarations"
                ),
            }
        })
        .collect();
    labels.sort();
    labels
}

/// D5b/AC-6 -- the full `trusted_base()` enumeration from a bare env, by
/// name, not a count. It is not itself a live differential, but precisely:
/// an *env-level* differential over the whole trusted base is impossible,
/// because `ElabEnv::new()` has no "before" env to diff against. A
/// *block-level* bracket over a sub-range of registration is a different
/// and available instrument -- `LANG-PRELUDE-COMBINATOR-BLOCK-DELTA D2`
/// brackets exactly the two prelude `List` combinator `elaborate_decl` calls in
/// `prelude.rs`, following the established `conversions.rs:303/364` idiom,
/// and asserts their contribution to the trusted base is empty.
/// 109 entries: large enough to be a finding about the shape of the
/// trusted base in its own right (per D5b, that finding is reported rather
/// than a reason to fall back to the per-name check AC-5 already is) --
/// nearly all of it is the numeric-tower floor (`numbers.rs`/
/// `conversions.rs`), not user-authored postulates. `LANG-TRUSTED-BASE-
/// LABEL-KIND-TAG D1`/`D4` retagged every entry with its `Decl` kind without
/// changing membership: the count stays 107. Three entries are
/// `"Primitive(<unregistered>)"`: `conversions.rs`'s
/// `int_to_{usize,isize,cint}_raw`, each deliberately dropped from
/// `env.globals` after its safe wrapper and retract postulate are built
/// (`conversions.rs` ~L359, "unchecked narrowing is not a public API") --
/// present in the trusted base with no public surface name, which is the
/// exact shape this enumeration exists to make visible rather than let a
/// per-name check silently miss. That visibility has a real edge: three
/// collided entries make the *count* of unnamed members visible (three, not
/// two or four), but the tagged label cannot distinguish one unnamed entry
/// being replaced by a different unnamed one -- both render as the same
/// `"Primitive(<unregistered>)"` string, so a substitution among the three
/// is invisible here even though growth or shrinkage of the unnamed
/// population is not. What the kind tag newly makes visible is the
/// orthogonal movement: an entry changing from `Opaque(x)` to
/// `Primitive(x)` (or the reverse) under the same spelling `x`, which the
/// untagged `Vec<String>` this enumeration replaced could not see at all.
///
/// `LANG-PRELUDE-COMBINATOR-BLOCK-DELTA D3` -- this enumeration and the
/// block delta above are not redundant, and neither retires the other: the
/// block delta is `GlobalId`-keyed and covers only zip's contribution,
/// while this enumeration is label-keyed and covers the
/// *whole* 111-entry trusted base, carrying census value the block delta
/// does not (the shape-of-the-trusted-base finding two paragraphs up is a
/// property of this list specifically). Seeing an id-keyed delta land next
/// to this label-keyed census is not a reason to retire the census.
#[test]
fn d5b_trusted_base_full_enumeration_from_bare_env() {
    let env = ElabEnv::new().expect("base env");
    let labels = trusted_base_labels(&env);
    let mut expected: Vec<&str> = vec![
        "Opaque(BytesRoundTripLaw)",
        "Opaque(NoOvfAddInt16)",
        "Opaque(NoOvfAddInt32)",
        "Opaque(NoOvfAddInt64)",
        "Opaque(NoOvfAddInt8)",
        "Opaque(NoOvfAddUInt16)",
        "Opaque(NoOvfAddUInt32)",
        "Opaque(NoOvfAddUInt64)",
        "Opaque(NoOvfAddUInt8)",
        "Opaque(RecordNil)",
        "Opaque(bytes_list_roundtrip)",
        "Opaque(cint_int_retract)",
        "Opaque(decidable equality complete)",
        "Opaque(decidable equality sound)",
        "Opaque(decimalPow10Unbounded)",
        "Opaque(isize_int_retract)",
        "Opaque(list_bytes_roundtrip)",
        "Opaque(record_nil_val)",
        "Opaque(uint8_int_retract)",
        "Opaque(usize_int_retract)",
        "Primitive(<unregistered>)",
        "Primitive(<unregistered>)",
        "Primitive(<unregistered>)",
        "Primitive(Bytes)",
        "Primitive(CInt)",
        "Primitive(Cap)",
        "Primitive(Float)",
        "Primitive(Float32)",
        "Primitive(ISize)",
        "Primitive(Int)",
        "Primitive(Int16)",
        "Primitive(Int32)",
        "Primitive(Int64)",
        "Primitive(Int8)",
        "Primitive(Resource)",
        "Primitive(String)",
        "Primitive(UInt16)",
        "Primitive(UInt32)",
        "Primitive(UInt64)",
        "Primitive(UInt8)",
        "Primitive(USize)",
        "Primitive(add_float)",
        "Primitive(add_float32)",
        "Primitive(add_int)",
        "Primitive(add_int16)",
        "Primitive(add_int32)",
        "Primitive(add_int64)",
        "Primitive(add_int8)",
        "Primitive(add_uint16)",
        "Primitive(add_uint32)",
        "Primitive(add_uint64)",
        "Primitive(add_uint8)",
        "Primitive(and_bool)",
        "Primitive(byte_length)",
        "Primitive(bytes_at)",
        "Primitive(bytes_concat)",
        "Primitive(bytes_decode)",
        "Primitive(bytes_encode)",
        "Primitive(bytes_length)",
        "Primitive(bytes_slice)",
        "Primitive(bytes_to_list)",
        "Primitive(char_length)",
        "Primitive(cint_to_int)",
        "Primitive(div_float)",
        "Primitive(div_int)",
        "Primitive(eq_float)",
        "Primitive(eq_float32)",
        "Primitive(eq_int)",
        // SPEC-JSON-FLOAT-NUMBERS A: the registry's `Float.toString` and
        // `String.toFloat` (18a §5.7.1), realized as ambient primitives.
        "Primitive(float_to_string)",
        "Primitive(int16_to_int)",
        "Primitive(int32_to_int)",
        "Primitive(int64_to_int)",
        "Primitive(int8_to_int)",
        "Primitive(int_to_int16_raw)",
        "Primitive(int_to_int32_raw)",
        "Primitive(int_to_int64_raw)",
        "Primitive(int_to_int8_raw)",
        "Primitive(int_to_uint16_raw)",
        "Primitive(int_to_uint32_raw)",
        "Primitive(int_to_uint64_raw)",
        "Primitive(int_to_uint8_raw)",
        "Primitive(isize_to_int)",
        "Primitive(leq_int)",
        "Primitive(list_char_to_string)",
        "Primitive(list_to_bytes)",
        "Primitive(mod_int)",
        "Primitive(mul_float)",
        "Primitive(mul_int)",
        "Primitive(neg_int16)",
        "Primitive(neg_int32)",
        "Primitive(neg_int64)",
        "Primitive(neg_int8)",
        "Primitive(not_bool)",
        "Primitive(or_bool)",
        "Primitive(string_to_float)",
        "Primitive(string_to_list_char)",
        "Primitive(sub_float)",
        "Primitive(sub_int)",
        "Primitive(uint16_to_int)",
        "Primitive(uint32_to_int)",
        "Primitive(uint64_to_int)",
        "Primitive(uint8_to_int)",
        "Primitive(usize_to_int)",
        "Primitive(wrapping_add_int16)",
        "Primitive(wrapping_add_int32)",
        "Primitive(wrapping_add_int64)",
        "Primitive(wrapping_add_int8)",
        "Primitive(wrapping_add_uint16)",
        "Primitive(wrapping_add_uint32)",
        "Primitive(wrapping_add_uint64)",
        "Primitive(wrapping_add_uint8)",
    ];
    expected.sort();
    assert_eq!(
        labels, expected,
        "bare ElabEnv::new()'s trusted_base() enumeration changed -- if this \
         is an intended new postulate/primitive, name it in this list; if \
         not, something newly failed to discharge as a transparent \
         definition"
    );
}
