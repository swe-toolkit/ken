//! KERNEL-UINT8-INT-LITERAL-COMPUTATION AC-2: every UInt8 literal is the
//! canonical `int_to_uint8_raw (IntLit n)`, and the surface sees the kernel
//! computation through it.
//!
//! Source: spec `16 §2.2` ("All `UInt8` literal emitters use this form;
//! there is no mixed model of canonical and freshly minted opaque byte
//! literals"), Architect AC-0 `evt_7sspwfcgexbc7` §3 and §6 (the census
//! row), and the Architect's ruling `evt_5mdx5jqdysnhn` with spec 55 §3.2
//! (R2-R4: a closed literal equality reduces to `Top` and closes by
//! `Proved`). The K1 let row is kernel-level
//! (`ken-kernel/tests/literal_computation.rs`,
//! `defined_operands_reach_the_arms`); a surface `let` binds an assumption,
//! not a definition, and is outside this WP.
//!
//! Promise class: durable invariant. The census is a relation over the
//! checked environment (no `Primitive{Literal}` at the UInt8 carrier, and a
//! nonzero count of canonical byte literals), not a count of source text.
//! The terminal rows are relations between a goal and the elaborator's
//! verdict.
//!
//! MEASURED: the declarations of the production prelude, and of one
//! environment that loads every catalog unit whose source names `UInt8`;
//! and the elaborator's `Proved` and `Refl` verdicts on closed literal
//! goals at UInt8 and Int, an unequal byte goal, and an open byte goal.
//! CLAIMED: no UInt8 literal emitter mints an opaque constant, and a closed
//! byte equality computes to `Top` as the Int one does. GAP: a catalog unit
//! that never names `UInt8` but elaborates a byte literal through inference
//! is outside the loaded population; the emitter itself has one UInt8
//! branch (`elab_num_lit_checked`), which the prelude and the terminal
//! rows exercise directly.
//!
//! Placement: the census reads all of `catalog/packages`, and the language
//! lane checks out only the language layer of it
//! (`scripts/ci-strip-catalog.py`), so this binary carries the `cat_` prefix
//! and runs in the catalog lane.

use std::path::{Path, PathBuf};

use ken_elaborator::{ElabEnv, ElabError};
use ken_kernel::{declare_primitive, Decl, PrimReduction, Term};

fn catalog_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
}

/// Every catalog unit whose source names `UInt8`, as a module path.
fn byte_units(root: &Path) -> Vec<String> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("catalog directory") {
            let path = entry.expect("catalog entry").path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.to_string_lossy().ends_with(".ken.md") {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    walk(root, &mut files);
    let mut modules: Vec<String> = files
        .into_iter()
        .filter(|path| {
            std::fs::read_to_string(path)
                .expect("catalog source")
                .contains("UInt8")
        })
        .map(|path| {
            let rel = path.strip_prefix(root).expect("under the root");
            rel.to_string_lossy()
                .trim_end_matches(".ken.md")
                .replace(std::path::MAIN_SEPARATOR, ".")
        })
        .collect();
    modules.sort();
    modules
}

/// (opaque UInt8 literal constants, canonical byte literal occurrences).
fn census(env: &ElabEnv) -> (Vec<ken_kernel::GlobalId>, usize) {
    let carrier = env
        .env
        .uint8_literal_carrier()
        .expect("the prelude registers the UInt8 literal carrier");
    let uint8 = Term::const_(carrier.uint8, vec![]);
    let narrow = Term::const_(carrier.narrow, vec![]);
    let mut opaque = Vec::new();
    let mut canonical = 0usize;
    let mut stack: Vec<&Term> = Vec::new();
    for decl in env.env.declarations() {
        match decl {
            Decl::Primitive {
                id,
                reduction: PrimReduction::Literal,
                ty,
                ..
            } if *ty == uint8 => opaque.push(*id),
            Decl::Transparent { ty, body, .. } => stack.extend([ty, body]),
            Decl::Opaque { ty, .. } | Decl::Primitive { ty, .. } => stack.push(ty),
            Decl::Inductive(_) => {}
        }
    }
    while let Some(t) = stack.pop() {
        if let Term::App(head, arg) = t {
            if **head == narrow && matches!(**arg, Term::IntLit(_)) {
                canonical += 1;
            }
        }
        stack.extend(t.children());
    }
    (opaque, canonical)
}

#[test]
fn prelude_and_byte_catalog_units_mint_no_opaque_byte_literal() {
    let root = catalog_root();
    let units = byte_units(&root);
    assert!(
        units.len() >= 20,
        "the byte population is the catalog's UInt8 users: {units:?}"
    );
    let mut env = ElabEnv::new().expect("production prelude");
    let (prelude_opaque, _) = census(&env);
    assert_eq!(prelude_opaque, vec![], "prelude");
    let (_, before) = census(&env);
    for module in &units {
        env.elaborate_module_from_roots(&[root.clone()], module)
            .unwrap_or_else(|e| panic!("catalog unit {module} loads: {e:?}"));
    }
    let (opaque, canonical) = census(&env);
    assert_eq!(
        opaque,
        vec![],
        "no opaque UInt8 literal after loading {units:?}"
    );
    assert!(
        canonical > before,
        "the loaded units elaborate canonical byte literals ({before} before, {canonical} after)"
    );
    // Positive control on the same loaded environment: the census must see
    // an opaque UInt8 literal when one is present, so the empty result above
    // is a finding and not a blind collector.
    let minted = mint_opaque_byte_literal(&mut env);
    let (opaque, _) = census(&env);
    assert_eq!(
        opaque,
        vec![minted],
        "the census finds an opaque UInt8 literal after loading {units:?}"
    );
}

/// Admit `Primitive{Literal}` at the UInt8 carrier: the opaque byte literal
/// shape the census must report. Returns its GlobalId.
fn mint_opaque_byte_literal(env: &mut ElabEnv) -> ken_kernel::GlobalId {
    let carrier = env
        .env
        .uint8_literal_carrier()
        .expect("the prelude registers the UInt8 literal carrier");
    let uint8 = Term::const_(carrier.uint8, vec![]);
    declare_primitive(&mut env.env, vec![], uint8, PrimReduction::Literal)
        .expect("an opaque UInt8 literal is a well-typed kernel declaration")
}

// The census detector's own controls, on the prelude alone: it reports an
// opaque literal at the UInt8 carrier by GlobalId, and only at that carrier.
#[test]
fn census_reports_an_opaque_byte_literal_and_only_at_the_byte_carrier() {
    let mut env = ElabEnv::new().expect("production prelude");
    let int = env
        .env
        .int_lit_type()
        .expect("the prelude registers the Int literal type");
    declare_primitive(&mut env.env, vec![], Term::const_(int, vec![]), PrimReduction::Literal)
        .expect("an opaque Int literal is a well-typed kernel declaration");
    let (opaque, _) = census(&env);
    assert_eq!(opaque, vec![], "a literal at Int is not a byte literal");
    let first = mint_opaque_byte_literal(&mut env);
    let second = mint_opaque_byte_literal(&mut env);
    let (opaque, _) = census(&env);
    assert_eq!(opaque, vec![first, second]);
}

/// Elaborate `decl`, require it refused with the exact Refl shape error,
/// and require that the refusal admits nothing.
fn refused_as_not_eq_shaped(env: &mut ElabEnv, decl: &str) {
    let before = env.env.next_global_id();
    match env.elaborate_decl(decl) {
        Err(ElabError::TypeMismatch { reason, .. }) => {
            assert_eq!(reason, "Refl expects an `Eq`-shaped goal", "{decl}")
        }
        other => panic!("{decl} must refuse Refl at a Top goal, got {other:?}"),
    }
    assert_eq!(env.env.next_global_id(), before, "{decl} admits nothing");
}

/// Elaborate `decl` and require that it is refused and admits nothing.
fn refused(env: &mut ElabEnv, decl: &str) {
    let before = env.env.next_global_id();
    assert!(env.elaborate_decl(decl).is_err(), "{decl} must be refused");
    assert_eq!(env.env.next_global_id(), before, "{decl} admits nothing");
}

// The surface type grammar takes no bare numeric literal argument
// (`ds6c_intlit_elaborator_emission.rs`), so each literal is named by a
// const and the theorems refer to the names.
fn literal_env() -> ElabEnv {
    let mut env = ElabEnv::new().expect("production prelude");
    for decl in [
        "const b1 : UInt8 = 1",
        "const b1_again : UInt8 = 1",
        "const b2 : UInt8 = 2",
        "const b44 : UInt8 = 44",
        "const b100 : UInt8 = 100",
        "const b200 : UInt8 = 200",
        "const i1 : Int = 1",
        "const i1_again : Int = 1",
        "const i200 : Int = 200",
    ] {
        env.elaborate_decl(decl).expect(decl);
    }
    env
}

// Architect ruling `evt_5mdx5jqdysnhn` (spec 55 §3.2, 16 §8.1): a closed
// literal equality reduces to `Top` and closes by `Proved`, not `Refl`.

// R4(a): two separately elaborated occurrences of byte 1 are equal by
// computation, and the closed byte operations compute.
#[test]
fn closed_byte_equality_closes_by_proved() {
    let mut env = literal_env();
    env.elaborate_decl("theorem r4a : Equal UInt8 b1 b1_again = Proved")
        .expect("R4(a): Equal UInt8 1 1 closes by Proved");
    env.elaborate_decl(
        "theorem byte_sum : Equal UInt8 (wrapping_add_uint8 b200 b100) b44 = Proved",
    )
    .expect("closed wrapping byte addition computes");
    env.elaborate_decl("theorem byte_wide : Equal Int (uint8_to_int b200) i200 = Proved")
        .expect("closed byte widening computes");
    let (opaque, _) = census(&env);
    assert_eq!(opaque, vec![]);
}

// R4(b): the Refl form of the same goal is refused; its whnf is `Top`.
#[test]
fn closed_byte_equality_refuses_refl() {
    let mut env = literal_env();
    refused_as_not_eq_shaped(&mut env, "theorem r4b : Equal UInt8 b1 b1_again = Refl");
}

// R4(c): an open byte equality is unchanged and closes by Refl.
#[test]
fn open_byte_equality_closes_by_refl() {
    let mut env = literal_env();
    env.elaborate_decl("theorem r4c (x : UInt8) : Equal UInt8 x x = Refl")
        .expect("R4(c): an open byte equality closes by Refl");
}

// R2: the same discipline at Int, which already computed at base.
#[test]
fn closed_int_equality_closes_by_proved_and_refuses_refl() {
    let mut env = literal_env();
    env.elaborate_decl("theorem r2 : Equal Int i1 i1_again = Proved")
        .expect("R2: Equal Int 1 1 closes by Proved");
    refused_as_not_eq_shaped(&mut env, "theorem r2_refl : Equal Int i1 i1_again = Refl");
}

// R3: distinct byte literals reduce to `Bottom`; neither terminal closes it.
#[test]
fn unequal_byte_literals_refuse_both_terminals() {
    let mut env = literal_env();
    refused(&mut env, "theorem r3 : Equal UInt8 b1 b2 = Refl");
    refused(&mut env, "theorem r3_proved : Equal UInt8 b1 b2 = Proved");
}
