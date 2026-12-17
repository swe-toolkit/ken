//! Checked clients for `spec/50-stdlib/85-visible-bytes.md`, the caret,
//! per-byte and stream rendering of `Data.Text.Visible`.
//!
//! This file holds the trust pin and the clients of the twelve §85
//! Completion laws.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::{extract_ken_md, ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, Term};

const MODULE: &str = "Data.Text.Visible";
const PACKAGE: &str = include_str!("../../../catalog/packages/Data/Text/Visible.ken.md");

/// The public operations and proved laws of §85 the package owns.
const PUBLIC_DEFINITIONS: [&str; 19] = [
    "caret_byte",
    "visible_byte",
    "visible_start",
    "visible_step",
    "visible_finish",
    "visible_list",
    "visible_bytes",
    "caret_printable",
    "caret_control",
    "caret_delete",
    "caret_high",
    "visible_tab",
    "visible_newline",
    "visible_other",
    "visible_pointwise",
    "visible_crlf",
    "visible_unpaired",
    "visible_empty",
    "visible_chunked",
];

/// The public data types of §85.
const PUBLIC_TYPES: [&str; 3] = ["VisibleMode", "VisibleState", "VisibleStep"];

/// One client per proved law. Each type restates the §85 law statement over
/// the package's vocabulary and is closed by the owned law, so each client
/// checks only if the law's type is the stated one up to conversion.
const LAW_CLIENTS: &str = r#"
theorem client_printable (b : UInt8) (fits : IsTrue (visible_ascii_printable b))
    : Equal (List UInt8) (caret_byte b) (Cons UInt8 b (Nil UInt8)) =
  caret_printable b fits

theorem client_control (b : UInt8) (low : IsTrue (caret_is_control b))
    : Equal (List UInt8) (caret_byte b) (caret_control_form b) =
  caret_control b low

theorem client_delete (b : UInt8) (del : IsTrue (visible_code b caret_del_code))
    : Equal (List UInt8) (caret_byte b) caret_delete_form =
  caret_delete b del

theorem client_high
      (b : UInt8)
      (high : IsTrue (caret_is_high b))
      (low : IsTrue (bool_not (caret_is_high (caret_low b))))
    : Equal (List UInt8) (caret_byte b)
        (list_append UInt8 caret_meta_prefix (caret_byte (caret_low b))) =
  caret_high b high low

theorem client_tab (m : VisibleMode) (b : UInt8) (ht : IsTrue (visible_code b visible_ht_code))
    : Equal (List UInt8) (visible_byte m b) (visible_tab_form (visible_is_t m) b) =
  visible_tab m b ht

theorem client_newline (m : VisibleMode) (b : UInt8) (lf : IsTrue (visible_code b visible_lf_code))
    : Equal (List UInt8) (visible_byte m b) (visible_newline_form (visible_is_e m) b) =
  visible_newline m b lf

theorem client_other
      (m : VisibleMode) (b : UInt8)
      (not_ht : IsTrue (bool_not (visible_code b visible_ht_code)))
      (not_lf : IsTrue (bool_not (visible_code b visible_lf_code)))
    : Equal (List UInt8) (visible_byte m b) (visible_other_form (visible_is_v m) b) =
  visible_other m b not_ht not_lf

theorem client_crlf
      (m : VisibleMode) (c : UInt8) (l : UInt8) (rest : List UInt8)
      (cr_mode : IsTrue (visible_cr_mode m))
      (cr : IsTrue (visible_code c visible_cr_code))
      (lf : IsTrue (visible_code l visible_lf_code))
    : Equal (List UInt8)
        (visible_list m (Cons UInt8 c (Cons UInt8 l rest)))
        (list_append UInt8 (visible_crlf_form l) (visible_list m rest)) =
  visible_crlf m c l rest cr_mode cr lf

theorem client_unpaired
      (m : VisibleMode) (x : UInt8) (rest : List UInt8)
      (cr_mode : IsTrue (visible_cr_mode m))
      (unpaired : IsTrue (bool_not (bool_and (visible_code x visible_cr_code) (visible_starts_lf rest))))
    : Equal (List UInt8) (visible_list m (Cons UInt8 x rest))
        (list_append UInt8 (visible_byte m x) (visible_list m rest)) =
  visible_unpaired m x rest cr_mode unpaired

theorem client_pointwise
      (m : VisibleMode) (xs : List UInt8)
      (pointwise : IsTrue (bool_or (visible_is_v m) (bool_not (visible_is_e m))))
    : Equal (List UInt8) (visible_list m xs) (concat_map UInt8 UInt8 (visible_byte m) xs) =
  visible_pointwise m xs pointwise

theorem client_empty (m : VisibleMode)
    : Equal (List UInt8) (visible_list m (Nil UInt8)) (Nil UInt8) =
  visible_empty m

theorem client_chunked
      (m : VisibleMode) (s : VisibleState) (a : List UInt8) (b : List UInt8)
    : Equal VisibleStep (visible_step m s (list_append UInt8 a b)) (visible_join_steps m s a b) =
  visible_chunked m s a b
"#;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
}

/// The modules `Visible` imports, loaded first so that the trust comparison
/// isolates what `Visible` itself adds.
fn providers() -> ElabEnv {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Logic.Transport",
        "Data.Collections.Derived",
    ] {
        env.elaborate_module_from_roots(&[root()], provider)
            .unwrap_or_else(|error| panic!("provider {provider} roots-loads: {error:?}"));
    }
    env
}

fn owned(env: &ElabEnv, name: &str) -> GlobalId {
    env.globals[&format!("{MODULE}.{name}")]
}

fn cites(env: &ElabEnv, client: &str, owner: GlobalId, law: &str) {
    let (_, body) = env
        .env
        .transparent_body(env.globals[client])
        .expect("checked client body");
    let mut pending = vec![&body];
    while let Some(term) = pending.pop() {
        if matches!(term, Term::Const { id, .. } if *id == owner) {
            return;
        }
        pending.extend(term.children());
    }
    panic!("{client} must cite the {law} Const");
}

/// The package's checked source, as the literate extractor tangles it.
fn package_source() -> String {
    extract_ken_md(PACKAGE)
        .expect("Visible fences extract")
        .source
}

fn strict_unit(unit: &str) -> Result<ElabEnv, ElabError> {
    let mut env = ElabEnv::new().expect("Strict unit environment");
    env.elaborate_isolated_file_strict_v1(&[root()], unit)
        .map(|_| env)
}

/// Source: §85 Trust & derivation and the frame's deliverable (no Axiom,
/// `trusted_base` unchanged). Promise class: durable invariant.
/// MEASURED: loading `Data.Text.Visible` after its providers leaves the
/// kernel's trusted base equal as a set, every owned declaration is
/// Transparent or Inductive, and the public names are owned with their kind.
/// CLAIMED: the package adds no trust.
/// THE GAP: the providers' own trust is inherited and not re-audited here.
#[test]
fn exact_trust_and_owned_public_api() {
    let mut env = providers();
    let before = env.env.trusted_base().into_iter().collect::<BTreeSet<_>>();
    assert!(!before.is_empty(), "providers inherit a nonempty trust set");
    let loaded = env
        .elaborate_module_from_roots(&[root()], MODULE)
        .expect("Visible roots-loads");
    let after = env.env.trusted_base().into_iter().collect::<BTreeSet<_>>();
    eprintln!(
        "Visible trusted GlobalIds: {} -> {}; owned declarations: {}",
        before.len(),
        after.len(),
        loaded.len()
    );
    assert_eq!(before, after, "Visible adds no trusted GlobalIds");
    for id in &loaded {
        assert!(
            matches!(
                env.env.lookup(*id),
                Some(Decl::Transparent { .. } | Decl::Inductive(_))
            ),
            "owned declaration {id:?} is checked, not postulated"
        );
    }
    for name in PUBLIC_DEFINITIONS {
        let id = owned(&env, name);
        assert!(loaded.contains(&id), "Visible owns {name}");
        assert!(
            matches!(env.env.lookup(id), Some(Decl::Transparent { .. })),
            "{name} is a checked Transparent declaration"
        );
    }
    for name in PUBLIC_TYPES {
        let id = owned(&env, name);
        assert!(loaded.contains(&id), "Visible owns {name}");
        assert!(
            matches!(env.env.lookup(id), Some(Decl::Inductive(_))),
            "{name} is an Inductive declaration"
        );
    }
}

/// Source: §85.3 and the frame's AC-1. Promise class: durable invariant.
/// MEASURED: twelve clients whose types restate the §85.3 statements of the
/// proved laws over the package's vocabulary elaborate after the package
/// source in one Strict unit, and each body cites the owned law Const.
/// CLAIMED: each proved law is kernel-checked at its stated type and binder
/// order.
/// THE GAP: the vocabulary is the package's own, so this pins the
/// statements, not the operations.
#[test]
fn laws_check_at_stated_types() {
    let source = package_source();
    let env = strict_unit(&format!("{source}\n{LAW_CLIENTS}"))
        .expect("package and law clients elaborate");
    for (client, law) in [
        ("client_printable", "caret_printable"),
        ("client_control", "caret_control"),
        ("client_delete", "caret_delete"),
        ("client_high", "caret_high"),
        ("client_tab", "visible_tab"),
        ("client_newline", "visible_newline"),
        ("client_other", "visible_other"),
        ("client_pointwise", "visible_pointwise"),
        ("client_crlf", "visible_crlf"),
        ("client_unpaired", "visible_unpaired"),
        ("client_empty", "visible_empty"),
        ("client_chunked", "visible_chunked"),
    ] {
        cites(&env, client, env.globals[law], law);
    }
}
