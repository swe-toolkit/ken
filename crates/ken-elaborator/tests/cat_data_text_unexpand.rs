//! Checked clients for `spec/50-stdlib/81-tab-unexpansion.md`, the fixed-stop
//! blank-to-tab conversion of `Data.Text.Unexpand`.
//!
//! The §81.4 rows are evaluated whole and split at a chunk boundary inside a
//! held run of SPs. Value rows are evaluated with the interpreter: the byte views and `uint8_to_int` are
//! opaque to kernel conversion, so a closed `Refl` over a literal view would
//! test that opacity instead of the rows. The mutation controls derive every
//! mutant from the shipped package source through the parser's declaration
//! spans.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::Duration;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{extract_ken_md, Decl as SourceDecl, ElabEnv, ElabError, NumericLitVal};
use ken_interp::eval::{eval_checked, EvalStore, EvalVal, ListCharIds};
use ken_kernel::{Decl, GlobalId, Term};

const MODULE: &str = "Data.Text.Unexpand";
const PACKAGE: &str = include_str!("../../../catalog/packages/Data/Text/Unexpand.ken.md");

/// The public operations and laws of §81 that are checked definitions.
const PUBLIC_DEFINITIONS: [&str; 15] = [
    "unexpand_ht",
    "unexpand_start",
    "unexpand_byte",
    "unexpand_step",
    "unexpand_finish",
    "unexpand_list",
    "unexpand_bytes",
    "unexpand_round_trip",
    "unexpand_column_agreement",
    "unexpand_chunked",
    "unexpand_bounded",
    "unexpand_single_blank",
    "unexpand_converts",
    "unexpand_tab_absorbs",
    "unexpand_leading_scope",
];

/// The operations the mutation units keep.
const OPERATIONS: [&str; 6] = [
    "unexpand_start",
    "unexpand_byte",
    "unexpand_step",
    "unexpand_finish",
    "unexpand_list",
    "unexpand_bytes",
];

/// The §81.4 rows of the frame, each whole and split at a chunk boundary
/// inside a held run, elaborated after the package. `split_run` steps the
/// first chunk from `unexpand_start`, passes the returned state to the second
/// chunk, and finishes once after it.
const ROWS: &str = r#"
import Data.Collections.Derived (list_append)
import Data.Text.Unexpand
  (UnexpandStep, MkUnexpandStep, unexpand_start, unexpand_step, unexpand_finish, unexpand_list,
    unexpand_bytes)

const one : Nat = Suc Zero

const four : Nat = Suc (Suc (Suc (Suc Zero)))

const eight : Nat = Suc (Suc (Suc (Suc four)))

fn finished (step : UnexpandStep) : List UInt8 =
  match step {
    MkUnexpandStep emitted s ↦ list_append UInt8 emitted (unexpand_finish s)
  }

fn split_run (all : Bool) (tab_size : Nat) (a : Bytes) (b : Bytes) : List UInt8 =
  match unexpand_step all tab_size unexpand_start (bytes_to_list a) {
    MkUnexpandStep first s ↦
      list_append UInt8 first (finished (unexpand_step all tab_size s (bytes_to_list b)))
  }

const whole_default_run : List UInt8 = unexpand_list False eight (bytes_to_list b"         x\n")

const split_default_run : List UInt8 = split_run False eight b"    " b"     x\n"

const whole_held_single : List UInt8 = unexpand_list True four (bytes_to_list b"abc  x")

const split_held_single : List UInt8 = split_run True four b"abc " b" x"

const whole_single_then_tab : List UInt8 = unexpand_list True four (bytes_to_list b"abc \tx")

const split_single_then_tab : List UInt8 = split_run True four b"abc " b"\tx"

const whole_after_bs : List UInt8 = unexpand_list True four (bytes_to_list b"abcd\x08     x")

const split_after_bs : List UInt8 = split_run True four b"abcd\x08  " b"   x"

const whole_width_one : List UInt8 = unexpand_list True one (bytes_to_list b"  x")

const split_width_one : List UInt8 = split_run True one b" " b" x"

const whole_after_cr : List UInt8 = unexpand_list True eight (bytes_to_list b"a\rb      c")

const split_after_cr : List UInt8 = split_run True eight b"a\rb   " b"   c"

const whole_held_width_one : List UInt8 = unexpand_list True one (bytes_to_list b"a  x")

const split_held_width_one : List UInt8 = split_run True one b"a " b" x"

const line_start_width_one : List UInt8 = unexpand_list True one (bytes_to_list b" x")

const line_start_leading_only : List UInt8 = unexpand_list False one (bytes_to_list b" x")

const after_lf_width_one : List UInt8 = unexpand_list True one (bytes_to_list b"\n ")

const after_bs_width_one : List UInt8 = unexpand_list True one (bytes_to_list b"a\x08 x")

const whole_eof : List UInt8 = unexpand_list True four (bytes_to_list b"abc ")

const split_eof : List UInt8 = split_run True four b"abc " b""

const row_bytes : Bytes = unexpand_bytes True four b"abc  x"
"#;

/// Rows over the operations alone, for the proof-free mutation units.
const UNIT_ROWS: &str = r#"
const unit_one : Nat = Suc Zero

const unit_four : Nat = Suc (Suc (Suc (Suc Zero)))

fn unit_finished (step : UnexpandStep) : List UInt8 =
  match step {
    MkUnexpandStep emitted s ↦ list_append UInt8 emitted (unexpand_finish s)
  }

fn unit_split (all : Bool) (tab_size : Nat) (a : Bytes) (b : Bytes) : List UInt8 =
  match unexpand_step all tab_size unexpand_start (bytes_to_list a) {
    MkUnexpandStep first s ↦
      list_append UInt8 first (unit_finished (unexpand_step all tab_size s (bytes_to_list b)))
  }

fn unit_emitted (step : UnexpandStep) : List UInt8 =
  match step {
    MkUnexpandStep emitted s ↦ emitted
  }

fn unit_state (step : UnexpandStep) : UnexpandState =
  match step {
    MkUnexpandStep emitted s ↦ s
  }

const unit_whole_abc_d : List UInt8 = unexpand_list True unit_four (bytes_to_list b"abc d")

const unit_split_abc_d : List UInt8 = unit_split True unit_four b"abc " b"d"

const unit_width_one : List UInt8 = unexpand_list True unit_one (bytes_to_list b"  x")

const unit_held_width_one : List UInt8 = unexpand_list True unit_one (bytes_to_list b"a  x")

const unit_second_sp : List UInt8 =
  unit_emitted
    (unexpand_byte
      True
      unit_one
      (unit_state (unexpand_step True unit_one unexpand_start (bytes_to_list b"a ")))
      (32 : UInt8))

const unit_eight_blanks : List UInt8 =
  unexpand_list False (Suc (Suc (Suc (Suc unit_four)))) (bytes_to_list b"        x\n")
"#;

/// Eight clients, one per §81.3 law. Each type restates the law statement
/// over the package's own private helpers and is closed by the owned law.
/// Each client checks only if the law's type is the stated one up to
/// conversion.
const LAW_CLIENTS: &str = r#"
theorem client_round_trip (all : Bool) (tab_size : Nat) (xs : List UInt8)
      (ht_tab : IsTrue (is_tab unexpand_ht))
      (ht_not_newline : IsTrue (bool_not (is_newline unexpand_ht)))
      (ht_not_backspace : IsTrue (bool_not (is_backspace unexpand_ht)))
      (sp_not_newline : IsTrue (bool_not (is_newline expand_sp)))
      (sp_not_backspace : IsTrue (bool_not (is_backspace expand_sp)))
      (sp_not_tab : IsTrue (bool_not (is_tab expand_sp)))
      (sp_blank : IsTrue (is_blank expand_sp))
    : Equal (List UInt8)
        (expand_list False tab_size (unexpand_list all tab_size xs))
        (expand_list False tab_size xs) =
  unexpand_round_trip all tab_size xs ht_tab ht_not_newline ht_not_backspace sp_not_newline
    sp_not_backspace sp_not_tab sp_blank

theorem client_column_agreement (all : Bool) (tab_size : Nat)
      (e : ExpandState) (h : Nat) (p : Bool) (xs : List UInt8)
    : Equal ExpandState
        (unexpand_column_state (unexpand_step all tab_size (MkUnexpandState e h p) xs))
        (next_expand (expand_step False tab_size e xs)) =
  unexpand_column_agreement all tab_size e h p xs

theorem client_chunked (all : Bool) (tab_size : Nat) (s : UnexpandState)
      (a : List UInt8) (b : List UInt8)
    : Equal UnexpandStep (unexpand_step all tab_size s (list_append UInt8 a b))
        (unexpand_join_steps all tab_size s a b) =
  unexpand_chunked all tab_size s a b

theorem client_bounded (all : Bool) (tab_size : Nat) (xs : List UInt8)
    : IsTrue (leq_nat
        (unexpand_held (unexpand_step all tab_size unexpand_start xs))
        (expand_width tab_size)) =
  unexpand_bounded all tab_size xs

theorem client_single_blank (all : Bool) (tab_size : Nat) (e : ExpandState)
      (b : UInt8) (following : UInt8)
      (sp_input : IsTrue (uint8_deceq_eq b expand_sp))
      (eligible : IsTrue (bool_or all (expand_leading e)))
      (stop : IsTrue (expand_on_stop (next_expand (expand_byte False tab_size e b))))
    : And
        ((nonblank : IsTrue (bool_not (input_blank following))) →
          Equal (List UInt8) (l5_emissions all tab_size e b following)
            (Cons UInt8 expand_sp (Cons UInt8 following (Nil UInt8))))
        ((blank : IsTrue (input_blank following)) →
          (kept : Equal Bool
            (expand_leading (next_expand (expand_byte False tab_size e b)))
            (expand_leading e)) →
          starts_with_unexpand_ht (l5_emissions all tab_size e b following)) =
  unexpand_single_blank all tab_size e b following sp_input eligible stop

theorem client_converts (all : Bool) (tab_size : Nat) (e : ExpandState)
      (h : Nat) (b : UInt8)
      (sp_input : IsTrue (input_sp b))
      (eligible : IsTrue (bool_or all (expand_leading e)))
      (stop : IsTrue (expand_on_stop (next_expand (expand_byte False tab_size e b))))
    : And
        (Equal (List UInt8)
          (unexpand_emissions (unexpand_byte all tab_size (MkUnexpandState e h True) b))
          (l6_emissions (held_single tab_size e h)))
        (Equal Nat
          (unexpand_held (unexpand_byte all tab_size (MkUnexpandState e h True) b))
          Zero) =
  unexpand_converts all tab_size e h b sp_input eligible stop

theorem client_tab_absorbs (all : Bool) (tab_size : Nat) (e : ExpandState)
      (h : Nat) (p : Bool) (b : UInt8)
      (not_sp : IsTrue (bool_not (input_sp b)))
      (tab : IsTrue (is_tab b))
      (eligible : IsTrue (bool_or all (expand_leading e)))
      (not_single : IsTrue (bool_not (held_single tab_size e h)))
    : And
        (Equal (List UInt8)
          (unexpand_emissions (unexpand_byte all tab_size (MkUnexpandState e h p) b))
          (Cons UInt8 b (Nil UInt8)))
        (Equal Nat
          (unexpand_held (unexpand_byte all tab_size (MkUnexpandState e h p) b))
          Zero) =
  unexpand_tab_absorbs all tab_size e h p b not_sp tab eligible not_single

theorem client_leading_scope (tab_size : Nat) (e : ExpandState)
      (h : Nat) (p : Bool) (b : UInt8)
      (not_leading : Equal Bool (expand_leading e) False)
      (blank : IsTrue (input_blank b))
    : Equal (List UInt8)
        (unexpand_emissions (unexpand_byte False tab_size (MkUnexpandState e h p) b))
        (Cons UInt8 b (Nil UInt8)) =
  unexpand_leading_scope tab_size e h p b not_leading blank
"#;

/// The end-of-chunk arm of `unexpand_step`, as the shipped source writes it,
/// and the `drop_held_at_split` mutant, which clears only the held count when
/// a chunk ends.
const CHUNK_END: &str = "Nil ↦ MkUnexpandStep (Nil UInt8) s;";
const DROP_HELD_CHUNK_END: &str = "Nil ↦ MkUnexpandStep (Nil UInt8) (drop_held s);";
const DROP_HELD: &str = "fn drop_held (s : UnexpandState) : UnexpandState =
  match s {
    MkUnexpandState e h p ↦ MkUnexpandState e Zero p
  }";

/// The arm of `space_rule` for an SP that reaches a stop after a nonblank,
/// and the `convert_single_before_nonblank` mutant, which converts it at once
/// instead of holding it.
const HOLD_SINGLE: &str =
    "False ↦ MkUnexpandStep (Nil UInt8) (MkUnexpandState next (Suc Zero) True)";
const CONVERT_SINGLE: &str =
    "False ↦ MkUnexpandStep (Cons UInt8 unexpand_ht (Nil UInt8)) (MkUnexpandState next Zero True)";

/// The body of `with_ht`, and the `omit_held_single_ht` mutant, which drops
/// the HT for a held single.
const HELD_SINGLE_HT: &str = "MkUnexpandStep (Cons UInt8 unexpand_ht emitted) s";
const OMIT_HELD_SINGLE_HT: &str = "MkUnexpandStep emitted s";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
}

/// The modules `Unexpand` imports, loaded first so that the trust comparison
/// isolates what `Unexpand` itself adds.
fn providers() -> ElabEnv {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Algorithm.Numeric.Gcd",
        "Core.Classes.LawfulClasses",
        "Core.Logic.And",
        "Core.Logic.Conjunction",
        "Core.Logic.Transport",
        "Data.Collections.Derived",
        "Data.Collections.List",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Numeric.Nat.Order",
        "Data.Text.Expand",
        "Data.Text.Fold",
        "Data.Text.Lines",
    ] {
        env.elaborate_module_from_roots(&[root()], provider)
            .unwrap_or_else(|error| panic!("provider {provider} roots-loads: {error:?}"));
    }
    env
}

fn loaded() -> ElabEnv {
    let mut env = providers();
    env.elaborate_module_from_roots(&[root()], MODULE)
        .expect("Unexpand roots-loads");
    env
}

fn owned(env: &ElabEnv, name: &str) -> GlobalId {
    env.globals[&format!("{MODULE}.{name}")]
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

/// A decoded value of one row.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Row {
    List(Vec<u8>),
    Bytes(Vec<u8>),
}

struct Decoder<'a> {
    env: &'a ElabEnv,
}

impl Decoder<'_> {
    fn byte(&self, value: &EvalVal) -> u8 {
        match value {
            EvalVal::Int(n) => u8::try_from(*n).expect("UInt8 value in range"),
            other => panic!("expected UInt8, got {other:?}"),
        }
    }

    /// The elements of a built-in `List`, whatever parameters the constructor
    /// carries: `Cons` ends with its head and tail.
    fn list<'v>(&self, value: &'v EvalVal) -> Vec<&'v EvalVal> {
        let prelude = &self.env.prelude_env;
        let mut items = Vec::new();
        let mut cursor = value;
        loop {
            match cursor {
                EvalVal::Ctor { id, .. } if *id == prelude.nil_id => return items,
                EvalVal::Ctor { id, args } if *id == prelude.cons_id && args.len() >= 2 => {
                    items.push(&args[args.len() - 2]);
                    cursor = &args[args.len() - 1];
                }
                other => panic!("expected List, got {other:?}"),
            }
        }
    }

    fn decode(&self, value: &EvalVal, shape: &Row) -> Row {
        match shape {
            Row::List(_) => Row::List(
                self.list(value)
                    .into_iter()
                    .map(|item| self.byte(item))
                    .collect(),
            ),
            Row::Bytes(_) => match value {
                EvalVal::Bytes(bytes) => Row::Bytes(bytes.clone()),
                other => panic!("expected Bytes, got {other:?}"),
            },
        }
    }
}

fn evaluate(env: &ElabEnv, store: &mut EvalStore, name: &str, shape: &Row) -> Row {
    let id = *env
        .globals
        .get(name)
        .unwrap_or_else(|| panic!("value `{name}` is defined"));
    let value = match env.env.lookup(id) {
        Some(Decl::Transparent { body, ty, .. }) => {
            eval_checked(body, ty, &env.env, store).expect("checked body erases")
        }
        other => panic!("`{name}` must be transparent, got {other:?}"),
    };
    Decoder { env }.decode(&value, shape)
}

fn list(bytes: &[u8]) -> Row {
    Row::List(bytes.to_vec())
}

/// Evaluate every row and report all disagreements at once.
fn assert_rows(env: &ElabEnv, rows: &[(&str, Row)]) {
    let mut store = make_store(env);
    let mut mismatches = Vec::new();
    for (name, expected) in rows {
        let actual = evaluate(env, &mut store, name, expected);
        if &actual != expected {
            mismatches.push(format!("{name}: {actual:?}, expected {expected:?}"));
        }
    }
    assert!(
        mismatches.is_empty(),
        "rows disagree:\n{}",
        mismatches.join("\n")
    );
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
        .expect("Unexpand fences extract")
        .source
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

/// `source` with the field `field` of declaration `name` replaced by
/// `replacement`, and `extra` declarations appended.
fn rewrite(source: &str, name: &str, field: &str, replacement: &str, extra: &str) -> String {
    let honest = declaration_text(source, name);
    assert_eq!(source.matches(honest).count(), 1, "{name} is declared once");
    assert!(honest.contains(field), "{name} writes {field}");
    let mutant = honest.replace(field, replacement);
    format!("{}\n\n{extra}\n", source.replace(honest, &mutant))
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

fn always_kept(declaration: &SourceDecl) -> bool {
    matches!(
        declaration.unwrap_pub(),
        SourceDecl::ImportDecl { .. }
            | SourceDecl::DataDecl { .. }
            | SourceDecl::ExplicitDataDecl { .. }
            | SourceDecl::ExportDecl { .. }
    )
}

/// The names of the declarations the operations reach, which carry no proof.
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

fn strict_unit(unit: &str) -> Result<ElabEnv, ElabError> {
    let mut env = ElabEnv::new().expect("Strict unit environment");
    env.elaborate_isolated_file_strict_v1(&[root()], unit)
        .map(|_| env)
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

/// The operations of `source` with no proof at all, plus `UNIT_ROWS`. A
/// mutant operation reaches the rows here even though the package proofs
/// that mention it are refused.
fn computations(source: &str) -> ElabEnv {
    let operations = closure(source, &OPERATIONS);
    assert!(
        !operations.contains("theorem "),
        "the computation unit carries no proof"
    );
    strict_unit(&format!("{operations}{UNIT_ROWS}")).expect("operations and rows elaborate")
}

/// The package source with `field` of `name` replaced by `replacement`,
/// checked to be the one occurrence in that declaration.
fn mutant(source: &str, name: &str, field: &str, replacement: &str, extra: &str) -> String {
    let honest = declaration_text(source, name);
    assert_eq!(
        honest.matches(field).count(),
        1,
        "{name} writes {field} once"
    );
    rewrite(source, name, field, replacement, extra)
}

/// Source: §81.3 and §81.5, and the frame's AC-4. Promise class: durable
/// invariant.
/// MEASURED: loading Unexpand after its import closure leaves the
/// `trusted_base()` identity set equal; every declaration the module owns is
/// Transparent or Inductive; each public operation and each of the eight laws
/// is an owned Transparent declaration; the two public data types are owned
/// and their constructors resolve under the module's name.
/// CLAIMED: the operations and the eight Completion laws are checked
/// definitions that add no trusted identity and no `Axiom`.
/// THE GAP: inherited provider trust is not fixed here, and neither is a
/// declaration count; extra checked private helpers stay green. A new
/// trusted identity, an owned Opaque or Primitive declaration, or a missing
/// public name is breaking.
#[test]
fn exact_trust_and_owned_public_api() {
    let mut env = providers();
    let before = env.env.trusted_base().into_iter().collect::<BTreeSet<_>>();
    assert!(!before.is_empty(), "providers inherit a nonempty trust set");
    let loaded = env
        .elaborate_module_from_roots(&[root()], MODULE)
        .expect("Unexpand roots-loads");
    let after = env.env.trusted_base().into_iter().collect::<BTreeSet<_>>();
    eprintln!(
        "Unexpand trusted GlobalIds: {} -> {}; owned declarations: {}",
        before.len(),
        after.len(),
        loaded.len()
    );
    assert_eq!(before, after, "Unexpand adds no trusted GlobalIds");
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
        assert!(loaded.contains(&id), "Unexpand owns {name}");
        assert!(
            matches!(env.env.lookup(id), Some(Decl::Transparent { .. })),
            "{name} is a checked Transparent declaration"
        );
    }
    for name in ["UnexpandState", "UnexpandStep"] {
        assert!(loaded.contains(&owned(&env, name)), "Unexpand owns {name}");
    }
    for name in ["MkUnexpandState", "MkUnexpandStep"] {
        assert!(
            env.globals.contains_key(&format!("{MODULE}.{name}")),
            "Unexpand exports constructor {name}"
        );
    }
}

/// Source: §81.3 and the frame's AC-1. Promise class: durable invariant.
/// MEASURED: eight clients whose types restate the §81.3 law statements over
/// the package's own private helpers elaborate after the package source in
/// one Strict unit, and each body cites the owned law Const.
/// CLAIMED: each law is kernel-checked at its stated type and binder order,
/// including the seven classifier premises of the round trip and the two
/// arms of the single-blank law.
/// THE GAP: a client that checked by unfolding rather than applying the law
/// would not cite it, so the citation is asserted. The private helpers are
/// the package's own, so this pins the statements, not the helpers'
/// definitions; the rows and mutation controls pin those. A changed premise,
/// binder order or result type is breaking.
#[test]
fn completion_laws_check_at_stated_types() {
    let source = package_source();
    let env = strict_unit(&format!("{source}\n{LAW_CLIENTS}"))
        .expect("package and law clients elaborate");
    for (client, law) in [
        ("client_round_trip", "unexpand_round_trip"),
        ("client_column_agreement", "unexpand_column_agreement"),
        ("client_chunked", "unexpand_chunked"),
        ("client_bounded", "unexpand_bounded"),
        ("client_single_blank", "unexpand_single_blank"),
        ("client_converts", "unexpand_converts"),
        ("client_tab_absorbs", "unexpand_tab_absorbs"),
        ("client_leading_scope", "unexpand_leading_scope"),
    ] {
        cites(&env, client, env.globals[law], law);
    }
}

/// Source: §81.4's worked rows and the frame's AC-2. Promise class:
/// normative compatibility vector: each expected byte string is §81.4's
/// output for its input and options.
/// MEASURED: every row in `ROWS`, elaborated after the package and evaluated
/// by the interpreter, equals its expected value. Each row is evaluated whole
/// and split into two chunks, the split falling inside a held run of SPs:
/// after four of nine leading SPs; after the SP held single at stop four in
/// `abc  x` and `abc \tx`; after the second SP following BS in
/// `abcd\x08     x`; after the first SP at width one, from the line start
/// and after `a`; after three SPs following CR; and, for `abc `, before an
/// empty last chunk. The four line-start rows at width one are evaluated
/// whole: ` x` in both modes, `\n ` and `a\x08 x`.
/// CLAIMED: in default mode a run converts at stop eight and the remainder is
/// flushed at a nonblank; at `-t 4` a single SP at a stop is held, converted
/// by a following blank and kept by EOF; BS and CR move the column as
/// expansion does; at width one an SP at the start of a line, or after LF,
/// converts on its own in both modes, as GNU does, while an SP after a
/// nonblank is held, also after BS returns to column zero, and the next SP
/// emits two HTs; and the held count crosses a chunk boundary intact.
/// THE GAP: finite rows, not the rules over every input; the kernel checks
/// the laws in the package. A split row that differs from its whole row, or
/// a row that differs from §81.4, is breaking.
#[test]
fn worked_rows_whole_and_split_in_held_run() {
    let mut env = loaded();
    env.elaborate_file(ROWS).expect("the rows elaborate");
    let mut rows = Vec::new();
    for (row, expected) in [
        ("default_run", &b"\t x\n"[..]),
        ("held_single", b"abc\t x"),
        ("single_then_tab", b"abc\t\tx"),
        ("after_bs", b"abcd\x08\t\tx"),
        ("width_one", b"\t\tx"),
        ("held_width_one", b"a\t\tx"),
        ("after_cr", b"a\rb\t c"),
        ("eof", b"abc "),
    ] {
        rows.push((format!("whole_{row}"), list(expected)));
        rows.push((format!("split_{row}"), list(expected)));
    }
    for (row, expected) in [
        ("line_start_width_one", &b"\tx"[..]),
        ("line_start_leading_only", b"\tx"),
        ("after_lf_width_one", b"\n\t"),
        ("after_bs_width_one", b"a\x08 x"),
    ] {
        rows.push((row.to_owned(), list(expected)));
    }
    rows.push(("row_bytes".to_owned(), Row::Bytes(b"abc\t x".to_vec())));
    let rows: Vec<(&str, Row)> = rows
        .iter()
        .map(|(name, row)| (name.as_str(), row.clone()))
        .collect();
    assert_rows(&env, &rows);
}

/// Source: the frame's AC-3, `drop_held_at_split`, and §81.2. Promise class:
/// durable invariant.
/// MEASURED: the `unexpand_chunked` closure, cut from the shipped source,
/// elaborates. With the end-of-chunk arm clearing only the held count, it is
/// refused in a proof. In proof-free units the honest operation gives
/// `abc d` at `-t 4` both whole and split as `abc ` then `d`; the mutant
/// gives `abc d` whole and `abcd` split.
/// CLAIMED: the held SP crosses the chunk boundary, and the split row is the
/// row that tells a dropped count from a carried one.
/// THE GAP: the mutant rewrites the arm found by name and text; a reshaped
/// `unexpand_step` fails that precondition rather than passing. A mutant
/// split row equal to the honest one is breaking.
#[test]
fn drop_held_at_split_reddens_split_row() {
    let honest = package_source();
    let mutant = mutant(
        &honest,
        "unexpand_step",
        CHUNK_END,
        DROP_HELD_CHUNK_END,
        DROP_HELD,
    );
    assert_eq!(
        closure_refusal(&honest, "unexpand_chunked"),
        None,
        "honest chunked closure checks"
    );
    closure_refusal(&mutant, "unexpand_chunked")
        .expect("dropped-held mutant leaves unexpand_chunked refused");
    assert_rows(
        &computations(&honest),
        &[
            ("unit_whole_abc_d", list(b"abc d")),
            ("unit_split_abc_d", list(b"abc d")),
        ],
    );
    assert_rows(
        &computations(&mutant),
        &[
            ("unit_whole_abc_d", list(b"abc d")),
            ("unit_split_abc_d", list(b"abcd")),
        ],
    );
}

/// Source: the frame's AC-3, `convert_single_before_nonblank`, and §81.1
/// rule (b). Promise class: durable invariant.
/// MEASURED: the `unexpand_single_blank` closure, cut from the shipped
/// source, elaborates. With an SP that reaches a stop after a nonblank
/// converted at once, it is refused in a proof, while the `unexpand_chunked`
/// closure still checks. In proof-free units the honest operation gives
/// `abc d` at `-t 4` and the mutant `abc\td`; both give `\tx\n` for eight
/// leading SPs before `x` in default mode.
/// CLAIMED: a single SP at a stop before a nonblank stays SP, and the `abc d`
/// row tells the two apart while a run after a blank still converts.
/// THE GAP: the mutant rewrites the arm of `space_rule` found by name and
/// text. A mutant `abc d` row equal to the honest one is breaking.
#[test]
fn convert_single_before_nonblank_reddens_abc_d_row() {
    let honest = package_source();
    let mutant = mutant(&honest, "space_rule", HOLD_SINGLE, CONVERT_SINGLE, "");
    assert_eq!(
        closure_refusal(&honest, "unexpand_single_blank"),
        None,
        "honest single-blank closure checks"
    );
    closure_refusal(&mutant, "unexpand_single_blank")
        .expect("convert-single mutant leaves unexpand_single_blank refused");
    assert_eq!(
        closure_refusal(&mutant, "unexpand_chunked"),
        None,
        "chunking holds for any byte rule"
    );
    assert_rows(
        &computations(&honest),
        &[
            ("unit_whole_abc_d", list(b"abc d")),
            ("unit_eight_blanks", list(b"\tx\n")),
        ],
    );
    assert_rows(
        &computations(&mutant),
        &[
            ("unit_whole_abc_d", list(b"abc\td")),
            ("unit_eight_blanks", list(b"\tx\n")),
        ],
    );
}

/// Source: the frame's AC-3, `omit_held_single_ht`, and §81.1 rule (a).
/// Promise class: durable invariant.
/// MEASURED: the `unexpand_converts` closure, cut from the shipped source,
/// elaborates. With `with_ht` emitting nothing for a held single, it is
/// refused in a proof, while the `unexpand_chunked` closure still checks. In
/// proof-free units, at width one the honest step over the second SP of
/// `a  x` emits two HTs and the mutant one, and the whole rows are `a\t\tx`
/// and `a\tx`. Both give `\t\tx` for `  x`, where no SP is held.
/// CLAIMED: the step after a held single emits the HT for the held SP
/// before the HT for its own run. At the start of a line no single is held,
/// so that row cannot tell the two apart and the held row after `a` does.
/// THE GAP: the mutant rewrites the body of `with_ht` found by name and
/// text. A mutant step equal to the honest one is breaking.
#[test]
fn omit_held_single_ht_reddens_width_one_step() {
    let honest = package_source();
    let mutant = mutant(&honest, "with_ht", HELD_SINGLE_HT, OMIT_HELD_SINGLE_HT, "");
    assert_eq!(
        closure_refusal(&honest, "unexpand_converts"),
        None,
        "honest converts closure checks"
    );
    closure_refusal(&mutant, "unexpand_converts")
        .expect("omitted-HT mutant leaves unexpand_converts refused");
    assert_eq!(
        closure_refusal(&mutant, "unexpand_chunked"),
        None,
        "chunking holds for any byte rule"
    );
    assert_rows(
        &computations(&honest),
        &[
            ("unit_second_sp", list(b"\t\t")),
            ("unit_held_width_one", list(b"a\t\tx")),
            ("unit_width_one", list(b"\t\tx")),
        ],
    );
    assert_rows(
        &computations(&mutant),
        &[
            ("unit_second_sp", list(b"\t")),
            ("unit_held_width_one", list(b"a\tx")),
            ("unit_width_one", list(b"\t\tx")),
        ],
    );
}

/// Source: the package's `Using it` example. Promise class: durable
/// invariant.
/// MEASURED: after the roots load, executing the entry's checked fences
/// succeeds, so the finish-once example kernel-checks.
/// CLAIMED: the documented client reading of `unexpand_chunked` holds.
/// THE GAP: the roots loader records but never executes `ken example`
/// fences; without this test the example is checked only by a manual
/// `ken check`. A stale example is breaking.
#[test]
fn using_it_example_checks() {
    let mut env = loaded();
    env.execute_loaded_entry_checked_fences(MODULE)
        .expect("Unexpand checked fences execute");
}

/// The pin's input sizes: `k` SP bytes and `2k` SP bytes on one line.
const PIN_K: usize = 200;

/// Rounds of the pin: at least the first, and more only while the ratio is too
/// high, up to the second.
const PIN_ROUNDS: (usize, usize) = (3, 9);

/// The pin's limit on the ratio of the two times.
const PIN_RATIO: f64 = 3.0;

/// The pin's values, elaborated after the package and before any clock
/// starts: `k` and `2k` SP bytes on one line at spacing four. A tab-free line
/// exposes a stop test whose cost grows with the column.
fn pin_rows() -> String {
    let spaces = |count: usize| " ".repeat(count);
    format!(
        "import Data.Text.Unexpand (unexpand_list)\n\n\
         const pin_four : Nat = Suc (Suc (Suc (Suc Zero)))\n\n\
         const pin_short : List UInt8 = unexpand_list False pin_four (bytes_to_list b\"{}\")\n\n\
         const pin_long : List UInt8 = unexpand_list False pin_four (bytes_to_list b\"{}\")\n",
        spaces(PIN_K),
        spaces(2 * PIN_K)
    )
}

/// The processor time that this thread has used. Time in which another process
/// has the processor does not count, as it would on a wall clock.
fn thread_time() -> Duration {
    #[repr(C)]
    struct Timespec {
        seconds: i64,
        nanoseconds: std::ffi::c_long,
    }
    extern "C" {
        fn clock_gettime(clock: i32, time: *mut Timespec) -> i32;
    }
    /// The number of this clock on Linux.
    const CLOCK_THREAD_CPUTIME_ID: i32 = 3;
    let mut time = Timespec {
        seconds: 0,
        nanoseconds: 0,
    };
    // SAFETY: `time` is writable and has the layout of the C library's `timespec`
    // on a 64-bit Linux.
    let status = unsafe { clock_gettime(CLOCK_THREAD_CPUTIME_ID, &mut time) };
    assert_eq!(status, 0, "the clock of this thread can be read");
    Duration::new(
        u64::try_from(time.seconds).expect("a thread's time is not negative"),
        u32::try_from(time.nanoseconds).expect("a part of a second fits"),
    )
}

/// The time of one evaluation of `name`, from a fresh store built before the
/// clock starts. The output is checked after the clock stops, so the timed work
/// is the evaluation that produced it.
fn evaluation(env: &ElabEnv, name: &str, expected: &Row) -> Duration {
    let id = env.globals[name];
    let (body, ty) = match env.env.lookup(id) {
        Some(Decl::Transparent { body, ty, .. }) => (body.clone(), ty.clone()),
        other => panic!("`{name}` must be transparent, got {other:?}"),
    };
    let mut store = make_store(env);
    let start = thread_time();
    let value = eval_checked(&body, &ty, &env.env, &mut store).expect("checked body erases");
    let elapsed = thread_time() - start;
    assert_eq!(
        &Decoder { env }.decode(&value, expected),
        expected,
        "{name} evaluates to its conversion"
    );
    elapsed
}

/// The fastest evaluation of `pin_long` over the fastest of `pin_short`. The two
/// are evaluated in turn, so that a busy period of the machine meets both. The
/// rounds end when the ratio is under the limit, but not before the least number:
/// one slow run of `pin_short` must not hide a cost that grows too fast.
fn cost_ratio(env: &ElabEnv, short: &Row, long: &Row) -> f64 {
    let (least, most) = PIN_ROUNDS;
    let (mut fastest_short, mut fastest_long) = (Duration::MAX, Duration::MAX);
    let mut round = 0;
    loop {
        round += 1;
        fastest_short = fastest_short.min(evaluation(env, "pin_short", short));
        fastest_long = fastest_long.min(evaluation(env, "pin_long", long));
        let ratio = fastest_long.as_secs_f64() / fastest_short.as_secs_f64();
        eprintln!(
            "unexpand pin: round {round}, k={PIN_K} {fastest_short:?}, 2k {fastest_long:?}, \
             ratio {ratio:.3}"
        );
        if round == most || (round >= least && ratio < PIN_RATIO) {
            return ratio;
        }
    }
}

/// Source: the frame's AC-2 and §81's cost requirement that the dispatch
/// costs constant work apart from the §80 step and emitting bytes. Promise
/// class: durable invariant: any conversion whose per-byte cost does not grow
/// with the column keeps it green.
/// MEASURED: in one process, after the package and the two pin values are
/// loaded and elaborated, every interpreter evaluation of `k = 200` SP bytes on
/// one line at spacing four in leading mode, and of `2k`, gives `k / 4` and
/// `2k / 4` HTs, and the fastest of the second takes less than three times the
/// processor time of the fastest of the first. The two are evaluated in turn,
/// three rounds at least and nine at most.
/// CLAIMED: converting a line of SPs costs time linear in its length, so
/// neither stop test walks the column. Linear cost gives a ratio near two. If one
/// of the two stop tests recounts the distance from the column, the ratio is 3.2
/// at this size, and 3.5 if both do: the linear work around them keeps it from
/// four.
/// THE GAP: a ratio of processor times at one pair of sizes, not a step count.
/// Machine speed cancels, and waiting for the processor does not count, but other
/// work can still slow a run through the caches and the shared core; more rounds
/// damp that. A cost that grows more slowly than the column stays under three.
/// Load and elaboration happen before either clock starts, so a fixed cost cannot
/// dilute the ratio. A ratio of three or more after nine rounds is breaking.
#[test]
fn conversion_cost_doubles_with_space_count() {
    let mut env = loaded();
    env.elaborate_file(&pin_rows())
        .expect("the pin values elaborate");
    let ratio = cost_ratio(
        &env,
        &Row::List(vec![b'\t'; PIN_K / 4]),
        &Row::List(vec![b'\t'; PIN_K / 2]),
    );
    assert!(
        ratio < PIN_RATIO,
        "doubling the SP count multiplied the time by {ratio:.3}, not under {PIN_RATIO}"
    );
}
