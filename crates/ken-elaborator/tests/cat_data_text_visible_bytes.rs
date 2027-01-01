//! Checked clients for `spec/50-stdlib/85-visible-bytes.md`, the caret,
//! per-byte and stream rendering of `Data.Text.Visible`.
//!
//! This file holds the trust pin, the clients of the thirteen §85 Completion
//! laws, an outside client of the pointwise corollary that imports Derived's
//! `concat_map_append`, the conformance seed's rendering and CR-stream rows
//! read from the seed, the seed's caret and step observations, the 256-byte
//! sweep in all eight modes, and the mutation controls. Each mutant is
//! derived from the shipped package source through the parser's declaration
//! spans.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{extract_ken_md, Decl as SourceDecl, ElabEnv, ElabError, NumericLitVal};
use ken_interp::eval::{eval_checked, EvalStore, EvalVal, ListCharIds};
use ken_kernel::{Decl, GlobalId, Term};

const MODULE: &str = "Data.Text.Visible";
const PACKAGE: &str = include_str!("../../../catalog/packages/Data/Text/Visible.ken.md");
const SEED: &str = include_str!("../../../conformance/stdlib/text/seed-visible-bytes.md");
const RENDERING_HEADING: &str = "stdlib/text/visible-bytes-rendering";
const CR_HEADING: &str = "stdlib/text/visible-bytes-cr-stream";

/// The roots the proof-free computation units keep.
const OPERATIONS: [&str; 7] = [
    "caret_byte",
    "visible_byte",
    "visible_start",
    "visible_step",
    "visible_finish",
    "visible_list",
    "visible_bytes",
];

/// The names a row unit uses, imported from the package.
const IMPORT: &str = "import Data.Text.Visible
  (VisibleMode, MkVisibleMode, VisibleState, MkVisibleState, VisibleStep, MkVisibleStep,
   caret_byte, visible_byte, visible_start, visible_step, visible_finish, visible_list,
   visible_bytes)

import Data.Collections.Derived (list_append, map)
";

/// Row helpers: the emitted bytes and the held bit of a step.
const STEP_VIEWS: &str = r#"
fn row_emitted (s : VisibleStep) : Bytes =
  match s {
    MkVisibleStep emitted state ↦ list_to_bytes emitted
  }

fn row_held (s : VisibleStep) : Bool =
  match s {
    MkVisibleStep emitted state ↦
      match state {
        MkVisibleState held ↦ held
      }
  }
"#;

/// The public operations and proved laws of §85 the package owns.
const PUBLIC_DEFINITIONS: [&str; 21] = [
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
    "is_visible",
    "visible_under_v",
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

theorem client_under_v
      (tab : Bool) (ends : Bool) (xs : List UInt8) (octets : IsTrue (all_octets is_octet xs))
    : IsTrue (all_octets (is_visible tab) (visible_list (MkVisibleMode True tab ends) xs)) =
  visible_under_v tab ends xs octets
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
        "Data.Binary.EveryOctet",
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

/// Private helpers a client outside the package must not reach: a law
/// helper, a shared mark constant and a stream helper.
const PRIVATE_CONTROLS: [&str; 3] = ["visible_and_left", "visible_caret_mark", "visible_feed"];

/// Source: §85.4.1 (the operations and laws are public) and the frame's
/// deliverable. Promise class: durable invariant.
/// MEASURED: after the real roots load, a unit outside the package
/// selectively imports each public definition, data type and constructor
/// under a fresh alias; the same import of each private control, which the
/// package does own, is refused with `UnboundName` for its qualified name.
/// CLAIMED: every §85 operation, law and type is on the package's public
/// surface, and the import check can tell a public name from a private one.
/// THE GAP: this is an inclusion check over the listed names; it does not
/// claim that no other name is public.
#[test]
fn public_surface_imports_from_outside() {
    let mut env = loaded();
    let constructors = ["MkVisibleMode", "MkVisibleState", "MkVisibleStep"];
    let names = PUBLIC_DEFINITIONS
        .iter()
        .chain(PUBLIC_TYPES.iter())
        .chain(constructors.iter());
    for (index, name) in names.enumerate() {
        let alias = format!("outside_public_{index}");
        env.elaborate_file(&format!("import {MODULE} ({name} as {alias})"))
            .unwrap_or_else(|error| panic!("{name} must import from outside: {error:?}"));
    }
    for name in PRIVATE_CONTROLS {
        owned(&env, name);
        match env.elaborate_file(&format!("import {MODULE} ({name})")) {
            Err(ElabError::UnboundName { name: refused, .. }) => {
                assert_eq!(refused, format!("{MODULE}.{name}"));
            }
            Err(other) => panic!("private {name} refused for the wrong reason: {other:?}"),
            Ok(_) => panic!("private {name} was unexpectedly published"),
        }
    }
}

/// Source: §85.3 and the frame's AC-1. Promise class: durable invariant.
/// MEASURED: thirteen clients whose types restate the §85.3 statements of the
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
        ("client_under_v", "visible_under_v"),
    ] {
        cites(&env, client, env.globals[law], law);
    }
}

/// The pointwise corollary over an appended input, stated outside both
/// packages. It imports `concat_map_append` from Derived.
const POINTWISE_APPEND_CLIENT: &str = r#"
import Data.Text.Visible (VisibleMode, MkVisibleMode, visible_byte, visible_list, visible_pointwise)
import Data.Collections.Derived (concat_map, concat_map_append, list_append)
import Core.Logic.Transport (cong, sym, trans)

const client_cat_v : VisibleMode = MkVisibleMode True False False

theorem client_pointwise_append (xs : List UInt8) (ys : List UInt8)
    : Equal (List UInt8)
        (visible_list client_cat_v (list_append UInt8 xs ys))
        (list_append UInt8 (visible_list client_cat_v xs) (visible_list client_cat_v ys)) =
  let
    whole = list_append UInt8 xs ys;
    mapped_whole = concat_map UInt8 UInt8 (visible_byte client_cat_v) whole;
    mapped_xs = concat_map UInt8 UInt8 (visible_byte client_cat_v) xs;
    mapped_ys = concat_map UInt8 UInt8 (visible_byte client_cat_v) ys;
    shown_xs = visible_list client_cat_v xs;
    shown_ys = visible_list client_cat_v ys
  in
    trans (List UInt8)
      (visible_list client_cat_v whole)
      mapped_whole
      (list_append UInt8 shown_xs shown_ys)
      (visible_pointwise client_cat_v whole Proved)
      (trans (List UInt8)
        mapped_whole
        (list_append UInt8 mapped_xs mapped_ys)
        (list_append UInt8 shown_xs shown_ys)
        (concat_map_append UInt8 UInt8 (visible_byte client_cat_v) xs ys)
        (trans (List UInt8)
          (list_append UInt8 mapped_xs mapped_ys)
          (list_append UInt8 shown_xs mapped_ys)
          (list_append UInt8 shown_xs shown_ys)
          (cong (List UInt8) (List UInt8) mapped_xs shown_xs
            (λw. list_append UInt8 w mapped_ys)
            (sym (List UInt8) shown_xs mapped_xs (visible_pointwise client_cat_v xs Proved)))
          (cong (List UInt8) (List UInt8) mapped_ys shown_ys
            (λw. list_append UInt8 shown_xs w)
            (sym (List UInt8) shown_ys mapped_ys (visible_pointwise client_cat_v ys Proved)))))
"#;

/// Source: the frame's deliverable (Derived's `concat_map_append` made public
/// for `visible_pointwise`'s corollary, with a row that imports it from
/// outside Derived). Promise class: durable invariant.
/// MEASURED: after the real roots-loaded packages, a unit outside both
/// imports `concat_map_append` from Derived and proves that `cat -v` output
/// of an appended input is the appended outputs; the client body cites
/// Derived's law Const and Visible's `visible_pointwise` Const.
/// CLAIMED: the law is importable outside Derived and composes with
/// `visible_pointwise` without a local copy.
/// THE GAP: one pointwise mode is shown; the general hypothesis names
/// package-local predicates a client cannot spell.
#[test]
fn pointwise_append_corollary_imports_concat_map_append() {
    let mut env = loaded();
    env.elaborate_file(POINTWISE_APPEND_CLIENT)
        .expect("the outside corollary client elaborates");
    let law = env.globals["Data.Collections.Derived.concat_map_append"];
    cites(&env, "client_pointwise_append", law, "concat_map_append");
    let pointwise = owned(&env, "visible_pointwise");
    cites(
        &env,
        "client_pointwise_append",
        pointwise,
        "visible_pointwise",
    );
}

// ---------------------------------------------------------------------
// Evaluation.

fn loaded() -> ElabEnv {
    let mut env = providers();
    env.elaborate_module_from_roots(&[root()], MODULE)
        .expect("Visible roots-loads");
    env
}

fn lit_to_eval(value: &NumericLitVal, mkdecimalpair_id: GlobalId) -> EvalVal {
    match value {
        NumericLitVal::Int(n) => EvalVal::from(n.clone()),
        NumericLitVal::Float(f) => EvalVal::Float(*f),
        NumericLitVal::Float32(f) => EvalVal::Float32(*f),
        NumericLitVal::Decimal { coeff, exp } => {
            ken_interp::decimal_value(mkdecimalpair_id, coeff.clone(), *exp)
        }
        NumericLitVal::Str(s) => EvalVal::Str(s.clone()),
        NumericLitVal::Bytes(b) => EvalVal::Bytes(b.clone()),
    }
}

fn make_store(env: &ElabEnv) -> EvalStore {
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    let mkdecimalpair_id = env.prelude_env.mkdecimalpair_id;
    for (id, value) in &env.num_values {
        store
            .num_values
            .insert(*id, lit_to_eval(value, mkdecimalpair_id));
    }
    store.list_char_ids = Some(ListCharIds {
        nil_id: env.prelude_env.nil_id,
        cons_id: env.prelude_env.cons_id,
    });
    store
}

fn evaluate(env: &ElabEnv, store: &mut EvalStore, name: &str) -> EvalVal {
    let id = *env
        .globals
        .get(name)
        .unwrap_or_else(|| panic!("value `{name}` is defined"));
    match env.env.lookup(id) {
        Some(Decl::Transparent { body, ty, .. }) => {
            eval_checked(body, ty, &env.env, store).expect("checked body erases")
        }
        other => panic!("`{name}` must be transparent, got {other:?}"),
    }
}

/// A Bytes value.
fn bytes_value(value: &EvalVal, name: &str) -> Vec<u8> {
    match value {
        EvalVal::Bytes(bytes) => bytes.clone(),
        other => panic!("`{name}` evaluates to Bytes, got {other:?}"),
    }
}

/// A `List Bytes` value, element by element.
fn bytes_list(env: &ElabEnv, value: &EvalVal, name: &str) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut at = value;
    loop {
        match at {
            EvalVal::Ctor { id, args } if *id == env.prelude_env.nil_id => {
                assert!(
                    args.iter().all(|arg| !matches!(arg, EvalVal::Bytes(_))),
                    "`{name}` Nil carries no element"
                );
                return out;
            }
            EvalVal::Ctor { id, args } if *id == env.prelude_env.cons_id => {
                let mut fields = args.iter().filter(|arg| {
                    matches!(arg, EvalVal::Bytes(_))
                        || matches!(arg, EvalVal::Ctor { id, .. }
                            if *id == env.prelude_env.nil_id || *id == env.prelude_env.cons_id)
                });
                let head = fields
                    .next()
                    .unwrap_or_else(|| panic!("`{name}` Cons head"));
                let tail = fields
                    .next()
                    .unwrap_or_else(|| panic!("`{name}` Cons tail"));
                out.push(bytes_value(head, name));
                at = tail;
            }
            other => panic!("`{name}` is a List Bytes, got {other:?}"),
        }
    }
}

/// Evaluate each `(name, expected)` Bytes row and report every disagreement
/// at once.
fn assert_rows(env: &ElabEnv, rows: &[(String, Vec<u8>)]) {
    let mut store = make_store(env);
    let mut mismatches = Vec::new();
    for (name, expected) in rows {
        let got = bytes_value(&evaluate(env, &mut store, name), name);
        if &got != expected {
            mismatches.push(format!(
                "{name}: {:?}\n  expected {:?}",
                String::from_utf8_lossy(&got),
                String::from_utf8_lossy(expected)
            ));
        }
    }
    assert!(
        mismatches.is_empty(),
        "rows disagree:\n{}",
        mismatches.join("\n")
    );
}

fn bool_of(env: &ElabEnv, name: &str) -> bool {
    let mut store = make_store(env);
    match evaluate(env, &mut store, name) {
        EvalVal::Ctor { id, .. } => {
            let names: BTreeMap<GlobalId, &String> =
                env.globals.iter().map(|(n, id)| (*id, n)).collect();
            match names.get(&id).map(|n| n.rsplit('.').next().unwrap_or("")) {
                Some("True") => true,
                Some("False") => false,
                other => panic!("`{name}` is a Bool, got constructor {other:?}"),
            }
        }
        other => panic!("`{name}` is a Bool, got {other:?}"),
    }
}

/// Elaborate `rows` after the loaded package.
fn loaded_rows(rows: &str) -> ElabEnv {
    let mut env = loaded();
    env.elaborate_file(&format!("{IMPORT}{STEP_VIEWS}{rows}"))
        .expect("the rows elaborate");
    env
}

// ---------------------------------------------------------------------
// Mutation units.

fn declaration_text<'a>(source: &'a str, name: &str) -> &'a str {
    let declarations = parse_decls(source).expect("package source parses");
    let declaration = declarations
        .iter()
        .find(|declaration| declaration.name() == name)
        .unwrap_or_else(|| panic!("package declares {name}"));
    let span = declaration.span();
    &source[span.start..span.end]
}

/// The package source with `field` of `name` replaced by `replacement`,
/// checked to be the one occurrence in that declaration, and `extra`
/// declarations appended.
fn mutant(source: &str, name: &str, field: &str, replacement: &str, extra: &str) -> String {
    let honest = declaration_text(source, name);
    assert_eq!(source.matches(honest).count(), 1, "{name} is declared once");
    assert_eq!(
        honest.matches(field).count(),
        1,
        "{name} writes {field} once"
    );
    let twin = honest.replace(field, replacement);
    format!("{}\n\n{extra}\n", source.replace(honest, &twin))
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

/// Every import, data and export declaration of `source`, plus the named
/// declarations reachable from `roots` by reference, in source order.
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

fn operation_names(source: &str) -> BTreeSet<String> {
    let unit = closure(source, &OPERATIONS);
    parse_decls(&unit)
        .expect("operations parse")
        .iter()
        .map(|declaration| declaration.name().to_owned())
        .collect()
}

fn declaration_at(source: &str, offset: usize) -> Option<String> {
    let declarations = parse_decls(source).expect("unit parses");
    declarations
        .iter()
        .find(|declaration| {
            let span = declaration.span();
            span.start <= offset && offset < span.end
        })
        .map(|declaration| declaration.name().to_owned())
}

/// Elaborate the closure of `root` from `source`; on refusal, name the
/// declaration that was refused, which must be a proof and not one of the
/// operations. Import, name and parse failures are not refusals.
fn closure_refusal(source: &str, root: &str) -> Option<String> {
    let unit = closure(source, &[root]);
    match strict_unit(&unit) {
        Ok(_) => None,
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
            let refused = declaration_at(&unit, span.start)
                .unwrap_or_else(|| panic!("{root} refusal span {span:?} lies in a declaration"));
            assert!(
                !operation_names(source).contains(&refused),
                "the refusal lies in a proof, not an operation: {refused}"
            );
            eprintln!("{root}: refused in {refused}");
            Some(refused)
        }
    }
}

/// The operations of `source` with no proof at all, plus `rows`. A mutant
/// operation reaches the rows here even though the package proofs that
/// mention it are refused.
fn computations(source: &str, rows: &str) -> ElabEnv {
    let operations = closure(source, &OPERATIONS);
    assert!(
        !operations.contains("theorem "),
        "the computation unit carries no proof"
    );
    strict_unit(&format!("{operations}\n{STEP_VIEWS}\n{rows}"))
        .expect("operations and rows elaborate")
}

// ---------------------------------------------------------------------
// The seed.

#[derive(Debug, PartialEq, Eq)]
enum Selection {
    Missing,
    Ambiguous(usize),
}

/// The body of the case whose `##` heading is exactly `heading`, up to the
/// next `##` heading. A missing or repeated heading is refused.
fn select_case<'s>(seed: &'s str, heading: &str) -> Result<&'s str, Selection> {
    let marker = format!("\n## {heading}\n");
    match seed.matches(marker.as_str()).count() {
        0 => return Err(Selection::Missing),
        1 => {}
        n => return Err(Selection::Ambiguous(n)),
    }
    let start = seed.find(marker.as_str()).expect("counted once") + marker.len();
    let rest = &seed[start..];
    let end = rest.find("\n## ").unwrap_or(rest.len());
    Ok(&rest[..end])
}

/// The cells of one GFM table row. One optional outer pipe is dropped at
/// each end; an escaped pipe is refused rather than split.
fn row_cells(line: &str) -> Vec<&str> {
    let line = line.trim();
    assert!(
        !line.contains("\\|"),
        "seed table row escapes no pipe: {line:?}"
    );
    let line = line.strip_prefix('|').unwrap_or(line);
    let line = line.strip_suffix('|').unwrap_or(line);
    line.split('|').map(str::trim).collect()
}

fn is_delimiter(cells: &[&str]) -> bool {
    cells.iter().all(|cell| {
        let inner = cell.strip_prefix(':').unwrap_or(cell);
        let inner = inner.strip_suffix(':').unwrap_or(inner);
        !inner.is_empty() && inner.chars().all(|c| c == '-')
    })
}

/// The rows of the one GFM table in the seed case `heading`: each row's ID
/// and its `arity - 1` value cells. The case must hold exactly one table,
/// with an `arity`-column header and delimiter row; every nonblank line from
/// there to the table's end is a data row whose ID is `prefix` followed by
/// two or more digits, and no line outside the table carries a pipe.
fn table_rows(heading: &str, prefix: char, arity: usize) -> Vec<(String, Vec<String>)> {
    let case = select_case(SEED, heading)
        .unwrap_or_else(|why| panic!("seed case {heading} selects: {why:?}"));
    let lines: Vec<&str> = case.lines().collect();
    let header = lines
        .iter()
        .position(|line| line.contains('|'))
        .unwrap_or_else(|| panic!("{heading}: the case holds a table"));
    assert_eq!(
        row_cells(lines[header]).len(),
        arity,
        "{heading}: header has {arity} columns"
    );
    let delimiter = row_cells(lines.get(header + 1).copied().unwrap_or(""));
    assert!(
        delimiter.len() == arity && is_delimiter(&delimiter),
        "{heading}: delimiter row follows the header"
    );
    let end = (header + 2..lines.len())
        .find(|&at| lines[at].trim().is_empty())
        .unwrap_or(lines.len());
    for line in lines[..header].iter().chain(&lines[end..]) {
        assert!(
            !line.contains('|'),
            "{heading}: one table and no stray row: {line:?}"
        );
    }
    let mut rows = Vec::new();
    for line in &lines[header + 2..end] {
        let cells = row_cells(line);
        assert_eq!(
            cells.len(),
            arity,
            "{heading}: row {line:?} has {arity} cells"
        );
        let id = cells[0];
        let digits = id.strip_prefix(prefix).unwrap_or("");
        assert!(
            digits.len() >= 2 && digits.chars().all(|c| c.is_ascii_digit()),
            "{heading}: row ID {id:?} is {prefix} and digits"
        );
        rows.push((
            id.to_owned(),
            cells[1..].iter().map(|cell| (*cell).to_owned()).collect(),
        ));
    }
    let mut seen = BTreeSet::new();
    for (id, _) in &rows {
        assert!(seen.insert(id.clone()), "{heading}: row {id} is unique");
    }
    rows
}

fn assert_holds_rows(table: &[(String, Vec<String>)], prefix: char, first: usize, last: usize) {
    for n in first..=last {
        let id = format!("{prefix}{n:02}");
        assert!(
            table.iter().any(|(row, _)| *row == id),
            "the table holds {id}"
        );
    }
}

/// The code spans of a cell and the plain text between and after them.
fn cell_spans(id: &str, cell: &str) -> (Vec<String>, Vec<String>) {
    let mut spans = Vec::new();
    let mut texts = Vec::new();
    let mut rest = cell;
    loop {
        match rest.find('`') {
            None => {
                texts.push(rest.trim().to_owned());
                break;
            }
            Some(open) => {
                texts.push(rest[..open].trim().to_owned());
                let after = &rest[open + 1..];
                let close = after
                    .find('`')
                    .unwrap_or_else(|| panic!("{id}: code span closes in {cell:?}"));
                spans.push(after[..close].to_owned());
                rest = &after[close + 1..];
            }
        }
    }
    texts.retain(|text| !text.is_empty());
    (spans, texts)
}

/// A seed byte literal `b"..."`, with the escapes `\t`, `\n`, `\r`, `\\`,
/// `\"` and `\xHH`. Anything else is refused.
fn seed_bytes(id: &str, text: &str) -> Vec<u8> {
    let inner = text
        .strip_prefix("b\"")
        .and_then(|rest| rest.strip_suffix('"'))
        .unwrap_or_else(|| panic!("{id}: {text:?} is a b\"...\" literal"));
    let mut out = Vec::new();
    let bytes = inner.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        let byte = bytes[at];
        if byte != b'\\' {
            assert!(byte != b'"', "{id}: unescaped quote in {text:?}");
            out.push(byte);
            at += 1;
            continue;
        }
        let escape = *bytes
            .get(at + 1)
            .unwrap_or_else(|| panic!("{id}: escape completes in {text:?}"));
        match escape {
            b't' => out.push(b'\t'),
            b'n' => out.push(b'\n'),
            b'r' => out.push(b'\r'),
            b'\\' => out.push(b'\\'),
            b'"' => out.push(b'"'),
            b'x' => {
                let hex = inner
                    .get(at + 2..at + 4)
                    .unwrap_or_else(|| panic!("{id}: \\x takes two digits in {text:?}"));
                out.push(
                    u8::from_str_radix(hex, 16)
                        .unwrap_or_else(|_| panic!("{id}: \\x{hex} is hex in {text:?}")),
                );
                at += 2;
            }
            other => panic!("{id}: unknown escape \\{} in {text:?}", char::from(other)),
        }
        at += 2;
    }
    out
}

/// The rendering case's named input `P`, read from its `expect` text.
fn named_input_p() -> Vec<u8> {
    let case = select_case(SEED, RENDERING_HEADING).expect("rendering case selects");
    let marker = "`P` is `";
    assert_eq!(case.matches(marker).count(), 1, "the case names P once");
    let start = case.find(marker).expect("counted") + marker.len();
    let end = case[start..].find('`').expect("P's span closes") + start;
    seed_bytes("P", &case[start..end])
}

/// A mode as `(v, t, e)`.
type Mode = (bool, bool, bool);

const ALL_MODES: [Mode; 8] = [
    (false, false, false),
    (true, false, false),
    (false, true, false),
    (false, false, true),
    (true, true, false),
    (true, false, true),
    (false, true, true),
    (true, true, true),
];

/// The modes a mode cell names: `plain`, a `-` followed by a set of the
/// letters `v`, `T`, `E`, or the plain text `every mode`.
fn seed_modes(id: &str, cell: &str) -> Vec<Mode> {
    let (spans, texts) = cell_spans(id, cell);
    match (spans.as_slice(), texts.as_slice()) {
        ([], [text]) if text == "every mode" => ALL_MODES.to_vec(),
        ([span], []) if span == "plain" => vec![(false, false, false)],
        ([span], []) => {
            let letters = span
                .strip_prefix('-')
                .unwrap_or_else(|| panic!("{id}: mode {span:?} starts with -"));
            let mut mode = (false, false, false);
            for letter in letters.chars() {
                let flag = match letter {
                    'v' => &mut mode.0,
                    'T' => &mut mode.1,
                    'E' => &mut mode.2,
                    other => panic!("{id}: mode letter {other:?}"),
                };
                assert!(!*flag, "{id}: mode letter {letter} once");
                *flag = true;
            }
            vec![mode]
        }
        _ => panic!("{id}: mode cell {cell:?}"),
    }
}

fn ken_mode(mode: Mode) -> String {
    let flag = |b: bool| if b { "True" } else { "False" };
    format!(
        "(MkVisibleMode {} {} {})",
        flag(mode.0),
        flag(mode.1),
        flag(mode.2)
    )
}

fn mode_tag(mode: Mode) -> String {
    format!(
        "{}{}{}",
        u8::from(mode.0),
        u8::from(mode.1),
        u8::from(mode.2)
    )
}

/// `bytes` as a Ken byte literal, escaping every byte outside printable ASCII.
fn ken_bytes(bytes: &[u8]) -> String {
    let mut text = String::from("b\"");
    for &byte in bytes {
        if (0x20..0x7F).contains(&byte) && byte != b'"' && byte != b'\\' {
            text.push(char::from(byte));
        } else {
            text.push_str(&format!("\\x{byte:02X}"));
        }
    }
    text.push('"');
    text
}

/// A byte value cell: one code span, either a `b"..."` literal or `P`.
fn value_cell(id: &str, cell: &str, p: &[u8]) -> Vec<u8> {
    let (spans, texts) = cell_spans(id, cell);
    assert!(texts.is_empty(), "{id}: value cell {cell:?} is one span");
    match spans.as_slice() {
        [span] if span == "P" => p.to_vec(),
        [span] => seed_bytes(id, span),
        _ => panic!("{id}: value cell {cell:?} is one span"),
    }
}

// ---------------------------------------------------------------------
// The §85.1 oracle, written independently of the package.

fn oracle_caret(b: u8) -> Vec<u8> {
    let low = |x: u8| -> Vec<u8> {
        match x {
            0x00..=0x1f => vec![b'^', x + 0x40],
            0x7f => vec![b'^', b'?'],
            _ => vec![x],
        }
    };
    if b >= 0x80 {
        let mut out = vec![b'M', b'-'];
        out.extend(low(b - 0x80));
        out
    } else {
        low(b)
    }
}

fn oracle_byte(mode: Mode, b: u8) -> Vec<u8> {
    let (v, t, e) = mode;
    match b {
        0x09 if t => oracle_caret(b),
        0x09 => vec![b],
        0x0a if e => vec![b'$', b],
        0x0a => vec![b],
        _ if v => oracle_caret(b),
        _ => vec![b],
    }
}

/// The printable bound of §85 §5 for one output byte under `-v`.
fn printable_under_v(mode: Mode, byte: u8) -> bool {
    (0x20..=0x7e).contains(&byte) || byte == 0x0a || (byte == 0x09 && !mode.1)
}

// ---------------------------------------------------------------------
// Rows.

/// Ken constants for every rendering row and mode: the list operation over
/// `bytes_to_list`, and the Bytes wrapper, each with its expected bytes.
fn rendering_rows() -> (String, Vec<(String, Vec<u8>)>) {
    let table = table_rows(RENDERING_HEADING, 'R', 4);
    assert_holds_rows(&table, 'R', 1, 17);
    let p = named_input_p();
    let mut source = String::new();
    let mut expected = Vec::new();
    for (id, cells) in &table {
        let modes = seed_modes(id, &cells[0]);
        let input = value_cell(id, &cells[1], &p);
        let output = value_cell(id, &cells[2], &p);
        for mode in modes {
            let tag = format!("{}_{}", id.to_lowercase(), mode_tag(mode));
            let (m, i) = (ken_mode(mode), ken_bytes(&input));
            source.push_str(&format!(
                "const row_{tag} : Bytes = list_to_bytes (visible_list {m} (bytes_to_list {i}))\n\n\
                 const wrap_{tag} : Bytes = visible_bytes {m} {i}\n\n"
            ));
            expected.push((format!("row_{tag}"), output.clone()));
            expected.push((format!("wrap_{tag}"), output.clone()));
        }
    }
    (source, expected)
}

/// Ken constants for the CR-stream rows under `-E` alone. A row with two
/// inputs is checked whole, on the concatenation, and stepped across the
/// boundary with the state carried and one finish at the end.
fn cr_rows() -> (String, Vec<(String, Vec<u8>)>) {
    let table = table_rows(CR_HEADING, 'C', 3);
    assert_holds_rows(&table, 'C', 1, 6);
    let m = ken_mode((false, false, true));
    let mut source = String::new();
    let mut expected = Vec::new();
    for (id, cells) in &table {
        let (spans, texts) = cell_spans(id, &cells[0]);
        let output = value_cell(id, &cells[1], &[]);
        let tag = id.to_lowercase();
        match (spans.as_slice(), texts.as_slice()) {
            ([one], rest) if rest.is_empty() || rest == ["(EOF)"] => {
                let i = ken_bytes(&seed_bytes(id, one));
                source.push_str(&format!(
                    "const cr_{tag} : Bytes = list_to_bytes (visible_list {m} (bytes_to_list {i}))\n\n"
                ));
                expected.push((format!("cr_{tag}"), output));
            }
            ([first, second], [then]) if then == "then" => {
                let (a, b) = (seed_bytes(id, first), seed_bytes(id, second));
                let joined = ken_bytes(&[a.clone(), b.clone()].concat());
                let (a, b) = (ken_bytes(&a), ken_bytes(&b));
                source.push_str(&format!(
                    "const cr_{tag} : Bytes = list_to_bytes (visible_list {m} (bytes_to_list {joined}))\n\n\
                     const cr_{tag}_stepped : Bytes =\n  \
                       match visible_step {m} visible_start (bytes_to_list {a}) {{\n    \
                         MkVisibleStep first held ↦\n      \
                           match visible_step {m} held (bytes_to_list {b}) {{\n        \
                             MkVisibleStep second state ↦\n          \
                               list_to_bytes (list_append UInt8 first (list_append UInt8 second (visible_finish state)))\n      \
                           }}\n  \
                       }}\n\n"
                ));
                expected.push((format!("cr_{tag}"), output.clone()));
                expected.push((format!("cr_{tag}_stepped"), output));
            }
            _ => panic!("{id}: input cell {:?}", cells[0]),
        }
    }
    (source, expected)
}

fn sweep_source() -> String {
    let all: Vec<u8> = (0..=255).collect();
    let all = ken_bytes(&all);
    let mut source = String::new();
    for mode in ALL_MODES {
        let (m, tag) = (ken_mode(mode), mode_tag(mode));
        source.push_str(&format!(
            "const sweep_byte_{tag} : List Bytes =\n  \
               map UInt8 Bytes (λb. list_to_bytes (visible_byte {m} b)) (bytes_to_list {all})\n\n\
             const sweep_list_{tag} : List Bytes =\n  \
               map UInt8 Bytes (λb. list_to_bytes (visible_list {m} (Cons UInt8 b (Nil UInt8))))\n    \
                 (bytes_to_list {all})\n\n"
        ));
    }
    source
}

/// Source: §85.1–§85.4, the seed case `stdlib/text/visible-bytes-rendering`,
/// and the frame's AC-2. Promise class: normative compatibility vector: each
/// expected byte string is the reference rendering of its input.
/// MEASURED: the seed's rendering table holds R01 to R17, each ID once; added
/// rows are evaluated too. Every row must parse: its mode is `plain`, a `-`
/// with a set of `v`, `T`, `E`, or `every mode`, and its input and expected
/// cells are one code span each, a byte literal or `P`. In each named mode,
/// `list_to_bytes` of `visible_list` over the input's byte list and the
/// `visible_bytes` wrapper both equal the expected bytes.
/// CLAIMED: the renderer agrees with the reference on the low HT and LF
/// exceptions, high bytes, controls, DEL, raw mode, and the `-E`, `-T` and
/// `-ET` modes without `-v` on `P`.
/// THE GAP: finite rows; the sweep covers every single byte in every mode.
/// A row that differs, a missing named row, or a table that no longer
/// selects is breaking.
#[test]
fn rendering_rows_evaluate() {
    let (source, expected) = rendering_rows();
    let env = loaded_rows(&source);
    assert_rows(&env, &expected);
}

/// Source: §85.2–§85.4.2, the seed case `stdlib/text/visible-bytes-cr-stream`,
/// and the frame's AC-2. Promise class: normative compatibility vector.
/// MEASURED: the CR table holds C01 to C06, each ID once. Under `-E` alone,
/// `visible_list` of each input equals its expected bytes; for the row given
/// as two inputs, the whole call on the concatenation and the two steps with
/// the state carried and one finish both equal the expected bytes.
/// CLAIMED: only a CR directly before LF is replaced, a CR at the end is
/// emitted raw, and the lookahead crosses a chunk boundary.
/// THE GAP: finite rows; L9, L10 and L12 are the general statements.
#[test]
fn cr_stream_rows_evaluate() {
    let (source, expected) = cr_rows();
    let env = loaded_rows(&source);
    assert_rows(&env, &expected);
}

/// The seed's direct caret and per-byte observations, and its step facts.
const OBSERVATIONS: &str = r#"
const obs_caret_ht : Bytes = list_to_bytes (caret_byte (int_to_uint8_raw (9 : Int)))
const obs_caret_lf : Bytes = list_to_bytes (caret_byte (int_to_uint8_raw (10 : Int)))
const obs_caret_del : Bytes = list_to_bytes (caret_byte (int_to_uint8_raw (127 : Int)))
const obs_caret_89 : Bytes = list_to_bytes (caret_byte (int_to_uint8_raw (137 : Int)))
const obs_caret_8a : Bytes = list_to_bytes (caret_byte (int_to_uint8_raw (138 : Int)))
const obs_caret_a0 : Bytes = list_to_bytes (caret_byte (int_to_uint8_raw (160 : Int)))
const obs_caret_ff : Bytes = list_to_bytes (caret_byte (int_to_uint8_raw (255 : Int)))
const obs_caret_01 : Bytes = list_to_bytes (caret_byte (int_to_uint8_raw (1 : Int)))
const obs_v_ht : Bytes = list_to_bytes (visible_byte (MkVisibleMode True False False) (int_to_uint8_raw (9 : Int)))
const obs_v_lf : Bytes = list_to_bytes (visible_byte (MkVisibleMode True False False) (int_to_uint8_raw (10 : Int)))

const step_c05_first : VisibleStep = visible_step (MkVisibleMode False False True) visible_start (bytes_to_list b"a\x0D")
const step_c05_second : VisibleStep =
  visible_step (MkVisibleMode False False True) (MkVisibleState True) (bytes_to_list b"\x0Ab\x0A")
const step_c05_joined : VisibleStep =
  visible_step (MkVisibleMode False False True) visible_start (bytes_to_list b"a\x0D\x0Ab\x0A")
const obs_c05_first : Bytes = row_emitted step_c05_first
const obs_c05_second : Bytes = row_emitted step_c05_second
const obs_c05_joined : Bytes = row_emitted step_c05_joined
const held_c05_first : Bool = row_held step_c05_first
const held_c05_second : Bool = row_held step_c05_second
const held_c05_joined : Bool = row_held step_c05_joined
const obs_c05_finish : Bytes = list_to_bytes (visible_finish (MkVisibleState False))
const obs_c05_reset : Bytes =
  list_to_bytes
    (list_append
      UInt8
      (visible_list (MkVisibleMode False False True) (bytes_to_list b"a\x0D"))
      (visible_list (MkVisibleMode False False True) (bytes_to_list b"\x0Ab\x0A")))

const step_c03 : VisibleStep = visible_step (MkVisibleMode False False True) visible_start (bytes_to_list b"a\x0D")
const obs_c03 : Bytes = row_emitted step_c03
const held_c03 : Bool = row_held step_c03
const obs_c03_finish : Bytes = list_to_bytes (visible_finish (MkVisibleState True))

const step_empty_clear : VisibleStep = visible_step (MkVisibleMode False False True) visible_start (Nil UInt8)
const step_empty_held : VisibleStep = visible_step (MkVisibleMode False False True) (MkVisibleState True) (Nil UInt8)
const obs_empty_clear : Bytes = row_emitted step_empty_clear
const obs_empty_held : Bytes = row_emitted step_empty_held
const held_empty_clear : Bool = row_held step_empty_clear
const held_empty_held : Bool = row_held step_empty_held

const step_c06_first : VisibleStep = visible_step (MkVisibleMode False False True) (MkVisibleState True) (bytes_to_list b"\x0D")
const step_c06_second : VisibleStep = visible_step (MkVisibleMode False False True) (MkVisibleState True) (bytes_to_list b"\x0A")
const step_c06_joined : VisibleStep = visible_step (MkVisibleMode False False True) (MkVisibleState True) (bytes_to_list b"\x0D\x0A")
const obs_c06_first : Bytes = row_emitted step_c06_first
const obs_c06_second : Bytes = row_emitted step_c06_second
const obs_c06_joined : Bytes = row_emitted step_c06_joined
const held_c06_first : Bool = row_held step_c06_first
const held_c06_second : Bool = row_held step_c06_second
const held_c06_joined : Bool = row_held step_c06_joined

const step_off_held : VisibleStep = visible_step (MkVisibleMode False False False) (MkVisibleState True) (bytes_to_list b"\x0A")
const step_off_clear : VisibleStep = visible_step (MkVisibleMode False False False) visible_start (bytes_to_list b"\x0A")
const obs_off_held : Bytes = row_emitted step_off_held
const obs_off_clear : Bytes = row_emitted step_off_clear
const held_off_held : Bool = row_held step_off_held
"#;

/// Source: the seed cases `stdlib/text/visible-bytes-caret-and-byte` and
/// `stdlib/text/visible-bytes-cr-stream` (the step text after the table),
/// §85.1–§85.4. Promise class: normative compatibility vector for the bytes;
/// durable invariant for the held bits.
/// MEASURED: `caret_byte` of HT, LF, DEL, 0x89, 0x8a, 0xa0, 0xff and 0x01,
/// and `visible_byte` under `-v` of HT and LF, give the seed's bytes; the C05
/// steps emit `a` holding, then `^M$\nb$\n` cleared, the joined step emits
/// their concatenation cleared, finish emits nothing, and finishing at the
/// boundary instead gives `a\r$\nb$\n`; C03 emits `a` holding and finish
/// emits one raw CR; an empty chunk keeps either state and emits nothing; C06
/// split from a held state emits raw CR still held, then `^M$\n` cleared,
/// and joined `\r^M$\n` cleared; with all flags off a held LF emits `^M\n`
/// cleared, and a cleared one `\n`.
/// CLAIMED: the transition rules hold as the seed states them.
/// THE GAP: finite cases; L9, L10 and L12 are the general statements.
#[test]
fn caret_and_step_observations() {
    let env = loaded_rows(OBSERVATIONS);
    let rows: Vec<(String, Vec<u8>)> = [
        ("obs_caret_ht", &b"^I"[..]),
        ("obs_caret_lf", b"^J"),
        ("obs_caret_del", b"^?"),
        ("obs_caret_89", b"M-^I"),
        ("obs_caret_8a", b"M-^J"),
        ("obs_caret_a0", b"M- "),
        ("obs_caret_ff", b"M-^?"),
        ("obs_caret_01", b"^A"),
        ("obs_v_ht", b"\t"),
        ("obs_v_lf", b"\n"),
        ("obs_c05_first", b"a"),
        ("obs_c05_second", b"^M$\nb$\n"),
        ("obs_c05_joined", b"a^M$\nb$\n"),
        ("obs_c05_finish", b""),
        ("obs_c05_reset", b"a\r$\nb$\n"),
        ("obs_c03", b"a"),
        ("obs_c03_finish", b"\r"),
        ("obs_empty_clear", b""),
        ("obs_empty_held", b""),
        ("obs_c06_first", b"\r"),
        ("obs_c06_second", b"^M$\n"),
        ("obs_c06_joined", b"\r^M$\n"),
        ("obs_off_held", b"^M\n"),
        ("obs_off_clear", b"\n"),
    ]
    .iter()
    .map(|(name, bytes)| ((*name).to_owned(), bytes.to_vec()))
    .collect();
    assert_rows(&env, &rows);
    for (name, held) in [
        ("held_c05_first", true),
        ("held_c05_second", false),
        ("held_c05_joined", false),
        ("held_c03", true),
        ("held_empty_clear", false),
        ("held_empty_held", true),
        ("held_c06_first", true),
        ("held_c06_second", false),
        ("held_c06_joined", false),
        ("held_off_held", false),
    ] {
        assert_eq!(bool_of(&env, name), held, "{name}");
    }
}

/// Source: §85.1, §85 §5 and the seed case
/// `stdlib/text/visible-bytes-caret-and-byte`. Promise class: durable
/// invariant: the expected bytes come from an oracle of §85.1 written in this
/// file, not from the package.
/// MEASURED: for all 256 byte values in all eight modes, `visible_byte` and
/// `visible_list` of the singleton list each equal the oracle's bytes, one
/// byte at a time; with `-v` on, every output byte is printable ASCII, LF, or
/// HT with `-T` off.
/// CLAIMED: the per-byte rendering matches §85.1 everywhere, and the
/// printable-output bound holds on this population.
/// THE GAP: singletons only; adjacency is the CR rows' and L9–L12's. The
/// bound is evaluated, not proved for arbitrary lists.
#[test]
fn sweep_all_bytes_all_modes() {
    let env = loaded_rows(&sweep_source());
    let mut store = make_store(&env);
    let mut mismatches = Vec::new();
    for mode in ALL_MODES {
        let tag = mode_tag(mode);
        for kind in ["byte", "list"] {
            let name = format!("sweep_{kind}_{tag}");
            let outputs = bytes_list(&env, &evaluate(&env, &mut store, &name), &name);
            assert_eq!(
                outputs.len(),
                usize::from(u8::MAX) + 1,
                "{name} covers every byte"
            );
            for (b, got) in outputs.iter().enumerate() {
                let b = u8::try_from(b).expect("a byte");
                let want = oracle_byte(mode, b);
                if *got != want {
                    mismatches.push(format!("{name} {b:#04x}: {got:?}, expected {want:?}"));
                }
                if mode.0 {
                    for &out in got {
                        if !printable_under_v(mode, out) {
                            mismatches.push(format!(
                                "{name} {b:#04x}: output byte {out:#04x} breaks the bound"
                            ));
                        }
                    }
                }
            }
        }
    }
    assert!(
        mismatches.is_empty(),
        "sweep disagrees:\n{}",
        mismatches.join("\n")
    );
}

// ---------------------------------------------------------------------
// Mutation controls.

/// The rows each twin reads, evaluated on a proof-free computation unit.
const TWIN_ROWS: &str = r#"
const twin_caret_89 : Bytes = list_to_bytes (caret_byte (int_to_uint8_raw (137 : Int)))
const twin_v_89 : Bytes = visible_bytes (MkVisibleMode True False False) b"\x89"
const twin_caret_01 : Bytes = list_to_bytes (caret_byte (int_to_uint8_raw (1 : Int)))
const twin_r10 : Bytes = visible_bytes (MkVisibleMode True False False) b"\x01"
const twin_c06 : Bytes = visible_bytes (MkVisibleMode False False True) b"\x0D\x0A"
const twin_c03 : Bytes = visible_bytes (MkVisibleMode False False True) b"a\x0D"
"#;

fn twin_rows(source: &str) -> ElabEnv {
    computations(source, TWIN_ROWS)
}

fn bytes_of(env: &ElabEnv, name: &str) -> Vec<u8> {
    let mut store = make_store(env);
    bytes_value(&evaluate(env, &mut store, name), name)
}

/// The honest package gives each twin's control rows, so a twin's red is
/// about the twin.
fn assert_honest_controls() {
    let env = twin_rows(&package_source());
    for (name, want) in [
        ("twin_caret_89", &b"M-^I"[..]),
        ("twin_v_89", b"M-^I"),
        ("twin_caret_01", b"^A"),
        ("twin_r10", b"^A"),
        ("twin_c06", b"^M$\n"),
        ("twin_c03", b"a\r"),
    ] {
        assert_eq!(bytes_of(&env, name), want, "honest control {name}");
    }
}

/// Source: the seed case `stdlib/text/visible-bytes-refused-twins` T01 and
/// §85.4.1 L4. Promise class: durable invariant.
/// MEASURED: replacing the high branch's non-high analysis of the low byte
/// with one that keeps HT raw makes `caret_byte 0x89` and its `-v` rendering
/// exactly `M-\t`, against the honest `M-^I`, and `caret_high`'s closure is
/// refused in a proof.
/// CLAIMED: L4 and the rows reject a renderer that skips the caret form of HT
/// after `M-`, which the printable bound alone admits with `-T` off.
/// THE GAP: one spelling of the fault.
#[test]
fn twin_t01_preserve_ht_after_meta() {
    assert_honest_controls();
    let source = package_source();
    let twin = mutant(
        &source,
        "caret_split",
        "(caret_seven (caret_low b))",
        "(caret_twin_low (caret_low b))",
        "fn caret_twin_low (b : UInt8) : List UInt8 =\n  \
           match visible_code b visible_ht_code {\n    \
             True ↦ Cons UInt8 b (Nil UInt8);\n    \
             False ↦ caret_seven b\n  \
           }",
    );
    let env = twin_rows(&twin);
    assert_eq!(bytes_of(&env, "twin_caret_89"), b"M-\t");
    assert_eq!(bytes_of(&env, "twin_v_89"), b"M-\t");
    assert!(
        closure_refusal(&twin, "caret_high").is_some(),
        "caret_high refuses the T01 twin"
    );
}

/// Source: the seed case `stdlib/text/visible-bytes-refused-twins` T02 and
/// §85.4.1 L2. Promise class: durable invariant.
/// MEASURED: making the low-control emitter add 0x41 instead of 0x40 makes
/// `caret_byte 0x01` and R10's rendering exactly `^B`, against the honest
/// `^A`, and `caret_control`'s closure is refused in a proof.
/// CLAIMED: L2 and the rows reject a wrong low-control offset, which the
/// printable bound admits.
/// THE GAP: one wrong offset.
#[test]
fn twin_t02_low_control_offset() {
    assert_honest_controls();
    let source = package_source();
    let twin = mutant(
        &source,
        "caret_seven_case",
        "True ↦ caret_control_form b;",
        "True ↦ caret_twin_control b;",
        "fn caret_twin_control (b : UInt8) : List UInt8 =\n  \
           Cons UInt8 visible_caret_mark\n    \
             (Cons UInt8 (int_to_uint8_raw (add_int (uint8_to_int b) (65 : Int))) (Nil UInt8))",
    );
    let env = twin_rows(&twin);
    assert_eq!(bytes_of(&env, "twin_caret_01"), b"^B");
    assert_eq!(bytes_of(&env, "twin_r10"), b"^B");
    assert!(
        closure_refusal(&twin, "caret_control").is_some(),
        "caret_control refuses the T02 twin"
    );
}

/// Source: the seed case `stdlib/text/visible-bytes-refused-twins` T03 and
/// §85.4.2 L9. Promise class: durable invariant.
/// MEASURED: making the cleared state never hold a CR makes C06 under `-E`
/// exactly `\r$\n`, against the honest `^M$\n`, while C03 still renders
/// `a\r`, and `visible_crlf`'s closure is refused in a proof.
/// CLAIMED: L9 and the rows reject a renderer that skips the CR lookahead.
/// THE GAP: one spelling of the fault.
#[test]
fn twin_t03_skip_cr_lookahead() {
    assert_honest_controls();
    let source = package_source();
    let twin = mutant(
        &source,
        "visible_feed",
        "visible_feed_clear m x (bool_and (visible_cr_mode m) (visible_code x visible_cr_code))",
        "visible_feed_clear m x False",
        "",
    );
    let env = twin_rows(&twin);
    assert_eq!(bytes_of(&env, "twin_c06"), b"\r$\n");
    assert_eq!(bytes_of(&env, "twin_c03"), b"a\r");
    assert!(
        closure_refusal(&twin, "visible_crlf").is_some(),
        "visible_crlf refuses the T03 twin"
    );
}

/// Source: the Architect ruling on the shared mark constants and the frame's
/// AC-2, re-pinned by KERNEL-UINT8-INT-LITERAL-COMPUTATION. Promise class:
/// durable invariant.
/// MEASURED: the honest `visible_crlf` closure checks; writing the caret mark
/// back as the equal `(94 : UInt8)` literal at the one site in
/// `visible_crlf_form` still checks, and writing a different byte
/// `(95 : UInt8)` there refuses in a proof; the honest source is unchanged.
/// CLAIMED: L9 rests on the caret mark's byte value, because equal UInt8
/// literals are one canonical term (`16 §2.2`).
/// THE GAP: one site of one mark; the other marks follow the same rule.
#[test]
fn inlined_mark_literal_refuses_crlf() {
    let source = package_source();
    assert_eq!(
        closure_refusal(&source, "visible_crlf"),
        None,
        "the honest visible_crlf closure checks"
    );
    let equal_twin = mutant(
        &source,
        "visible_crlf_form",
        "visible_caret_mark",
        "(94 : UInt8)",
        "",
    );
    assert_eq!(
        closure_refusal(&equal_twin, "visible_crlf"),
        None,
        "inlining the caret mark's own byte keeps visible_crlf checking"
    );
    let other_twin = mutant(
        &source,
        "visible_crlf_form",
        "visible_caret_mark",
        "(95 : UInt8)",
        "",
    );
    assert_eq!(
        closure_refusal(&other_twin, "visible_crlf").as_deref(),
        Some("visible_crlf"),
        "a different byte at the caret site refuses visible_crlf"
    );
    assert_eq!(package_source(), source, "the honest source is unchanged");
}
