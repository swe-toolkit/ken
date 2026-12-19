//! Checked clients for `spec/50-stdlib/79-byte-folding.md`, the byte-width
//! folding of `Data.Text.Fold`.
//!
//! The seed `conformance/stdlib/text/seed-text-fold.md` is run as written:
//! its one Ken fence, shared by its three cases, is selected by the heading
//! of the section that holds it, never by position in the file. Value rows
//! are evaluated with the interpreter: the byte views and `uint8_to_int` are
//! opaque to kernel conversion, so a closed `Refl` over a literal view would
//! test that opacity instead of the rows.
//! The mutation controls derive every mutant from the shipped package source
//! through the parser's declaration spans.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{extract_ken_md, Decl as SourceDecl, ElabEnv, ElabError, NumericLitVal};
use ken_interp::eval::{eval_checked, EvalStore, EvalVal, ListCharIds};
use ken_kernel::{Decl, GlobalId, Term};

const MODULE: &str = "Data.Text.Fold";
const PACKAGE: &str = include_str!("../../../catalog/packages/Data/Text/Fold.ken.md");

/// The public operations and laws of §79 that are checked definitions.
const PUBLIC_DEFINITIONS: [&str; 13] = [
    "fold_start",
    "fold_step",
    "fold_finish",
    "is_blank",
    "fold_line",
    "fold_list",
    "fold_bytes",
    "fold_erase",
    "fold_fits",
    "fold_maximal",
    "fold_chunked",
    "fold_stream",
    "fold_bounded",
];

/// The six laws, with the operations the mutation units keep.
const LAWS: [&str; 6] = [
    "fold_erase",
    "fold_fits",
    "fold_maximal",
    "fold_chunked",
    "fold_stream",
    "fold_bounded",
];
const OPERATIONS: [&str; 6] = [
    "fold_step",
    "fold_finish",
    "fold_line",
    "fold_list",
    "fold_cut",
    "fold_start",
];

const SEED: &str = include_str!("../../../conformance/stdlib/text/seed-text-fold.md");

/// The heading of the seed section that holds the seed's one Ken fence. The
/// fence follows the last case and serves all three.
const SEED_FENCE_HEADING: &str = "stdlib/text/fold-leading-blank";

/// Rows elaborated after the package. They pin the rules of §79.1 and §79.2
/// that the six laws leave open.
const ROWS: &str = r#"
import Data.Text.Fold (fold_bytes, fold_line, fold_list, is_blank)

const two : Nat = Suc (Suc Zero)

const four : Nat = Suc (Suc two)

const five : Nat = Suc four

const row_last_blank : List UInt8 = fold_list True five (bytes_to_list b"a b cdef")

const row_exact : List UInt8 = fold_list True four (bytes_to_list b"abcd\nab")

const row_exact_eof : List UInt8 = fold_list False four (bytes_to_list b"abcd")

const row_hard : List UInt8 = fold_list False four (bytes_to_list b"ab cdefgh")

const row_unterminated : List UInt8 = fold_list True four (bytes_to_list b"abcdef")

const row_empty_lines : List UInt8 = fold_list True four (bytes_to_list b"\n\nab\n")

const row_empty : List UInt8 = fold_list True four (bytes_to_list b"")

const row_zero : List UInt8 = fold_list True Zero (bytes_to_list b"a b\n")

const row_line_lf : List (List UInt8) = fold_line False two (bytes_to_list b"a\nbc")

const row_line_empty_blanks : List (List UInt8) = fold_line True four (Nil UInt8)

const row_line_empty_hard : List (List UInt8) = fold_line False four (Nil UInt8)

const row_bytes : Bytes = fold_bytes True four b"ab cdef"

const row_ht : Bool = is_blank (9 : UInt8)

const row_sp : Bool = is_blank (32 : UInt8)

const row_vt : Bool = is_blank (11 : UInt8)

const row_lf : Bool = is_blank (10 : UInt8)
"#;

/// Rows evaluated in a proof-free unit cut from the package source, honest
/// or mutant. The names are in scope through the unit itself, so no import
/// can bring back the shipped package.
const UNIT_ROWS: &str = r#"
const unit_four : Nat = Suc (Suc (Suc (Suc Zero)))

const unit_five : Nat = Suc unit_four

fn unit_finish (step : FoldStep) : List UInt8 =
  match step {
    MkFoldStep emitted state ↦ list_append UInt8 emitted (fold_finish state)
  }

fn unit_head (segments : List (List UInt8)) : List UInt8 =
  match segments {
    Nil ↦ Nil UInt8;
    Cons first rest ↦ first
  }

const unit_whole : List UInt8 =
  unit_finish (fold_step True unit_four fold_start (bytes_to_list b"ab  cdefgh"))

const unit_split : List UInt8 =
  match fold_step True unit_four fold_start (bytes_to_list b"ab  c") {
    MkFoldStep first_bytes state ↦
      list_append
        UInt8
        first_bytes
        (unit_finish (fold_step True unit_four state (bytes_to_list b"defgh")))
  }

const unit_last_blank : List UInt8 = fold_list True unit_five (bytes_to_list b"a b cdef")

const unit_line_head : List UInt8 = unit_head (fold_line True unit_five (bytes_to_list b"a b cdef"))

const unit_cut_head : List UInt8 =
  take
    UInt8
    (fold_cut True unit_five (bytes_to_list b"a b cdef"))
    (bytes_to_list b"a b cdef")

const unit_ht : List UInt8 = fold_list True unit_four (bytes_to_list b"ab\tcdefgh")

const unit_vt : List UInt8 = fold_list True unit_four (bytes_to_list b"ab\x0Bcdefgh")
"#;

/// The six laws at the §79.3 statement types, restated over the package's
/// own private helpers and closed by the owned law. Each client checks only
/// if the law's type is the stated one up to conversion.
const LAW_CLIENTS: &str = r#"
theorem client_erase (at_blanks : Bool) (width : Nat) (line : List UInt8)
    : Equal (List UInt8) (list_concat UInt8 (fold_line at_blanks width line)) line =
  fold_erase at_blanks width line

theorem client_fits (at_blanks : Bool) (width : Nat) (line : List UInt8)
      (positive : IsTrue (lt_nat Zero width))
      (nonempty : IsTrue (fold_nonempty line))
      (fits : IsTrue (leq_nat (length UInt8 line) width))
    : Equal (List (List UInt8))
        (fold_line at_blanks width line)
        (Cons (List UInt8) line (Nil (List UInt8))) =
  fold_fits at_blanks width line positive nonempty fits

theorem client_maximal (at_blanks : Bool) (width : Nat) (line : List UInt8)
      (positive : IsTrue (lt_nat Zero width))
      (wide : IsTrue (lt_nat width (length UInt8 line)))
    : Equal (List (List UInt8))
        (fold_line at_blanks width line)
        (Cons (List UInt8)
          (take UInt8 (fold_cut at_blanks width line) line)
          (fold_line at_blanks width (fold_drop (fold_cut at_blanks width line) line))) =
  fold_maximal at_blanks width line positive wide

theorem client_chunked (at_blanks : Bool) (width : Nat) (s : FoldState)
      (a : List UInt8) (b : List UInt8)
    : Equal FoldStep
        (fold_step at_blanks width s (list_append UInt8 a b))
        (fold_join_steps at_blanks width s a b) =
  fold_chunked at_blanks width s a b

theorem client_stream (at_blanks : Bool) (width : Nat) (xs : List UInt8)
    : Equal (List UInt8)
        (list_append UInt8
          (fold_emissions (fold_step at_blanks width fold_start xs))
          (fold_finish (fold_next (fold_step at_blanks width fold_start xs))))
        (fold_list at_blanks width xs) =
  fold_stream at_blanks width xs

theorem client_bounded (at_blanks : Bool) (width : Nat) (xs : List UInt8)
      (positive : IsTrue (lt_nat Zero width))
    : (held : IsTrue (leq_nat
        (length UInt8 (fold_pending (fold_next (fold_step at_blanks width fold_start xs))))
        width)) ×
      Equal (List UInt8)
        (filter UInt8 is_newline (fold_pending (fold_next (fold_step at_blanks width fold_start xs))))
        (Nil UInt8) =
  fold_bounded at_blanks width xs positive
"#;

/// The AC-1 chunk-boundary mutant: `fold_step` starts every chunk from an
/// empty pending list, so the bytes carried in the state are dropped.
const STEP_EMIT: &str = "(fold_emit at_blanks width pend xs)";
const STEP_FINAL: &str = "(fold_final at_blanks width pend xs)";

/// The AC-1 first-blank mutant: a blank cuts at itself even when a later
/// byte of the pending list is also a blank.
const FIRST_BLANK_CONS: &str =
    "fn blank_cons (x : UInt8) (rest : List UInt8) (later : FoldCut) (blank : Bool) : FoldCut =
  match blank {
    True ↦ CutAt x (Nil UInt8) rest;
    False ↦
      match later {
        CutNone ↦ CutNone;
        CutAt first more suffix ↦ CutAt x (Cons UInt8 first more) suffix
      }
  }";

/// The AC-1 VT mutant: VT (`0B`) also counts as a blank. A declaration's
/// span starts after its `pub` marker, so the replacement does too.
const VT_BLANK: &str = "fn is_blank (b : UInt8) : Bool =
  bool_or
    (eq_int (uint8_to_int b) (9 : Int))
    (bool_or (eq_int (uint8_to_int b) (11 : Int)) (eq_int (uint8_to_int b) (32 : Int)))";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
}

/// The modules `Fold` imports, loaded first so that the trust comparison
/// isolates what `Fold` itself adds.
fn providers() -> ElabEnv {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Logic.Transport",
        "Data.Collections.Derived",
        "Data.Collections.List",
        "Data.Numeric.Nat.Order",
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
        .expect("Fold roots-loads");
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
#[derive(Debug, PartialEq, Eq)]
enum Row {
    List(Vec<u8>),
    Segments(Vec<Vec<u8>>),
    Bytes(Vec<u8>),
    Bool(bool),
}

struct Decoder<'a> {
    env: &'a ElabEnv,
}

impl Decoder<'_> {
    fn bool(&self, value: &EvalVal) -> bool {
        match value {
            EvalVal::Bool(value) => *value,
            EvalVal::Ctor { id, args } if *id == self.env.globals["True"] && args.is_empty() => {
                true
            }
            EvalVal::Ctor { id, args } if *id == self.env.globals["False"] && args.is_empty() => {
                false
            }
            other => panic!("expected Bool, got {other:?}"),
        }
    }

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

    fn bytes_of(&self, value: &EvalVal) -> Vec<u8> {
        self.list(value)
            .into_iter()
            .map(|item| self.byte(item))
            .collect()
    }

    fn decode(&self, value: &EvalVal, shape: &Row) -> Row {
        match shape {
            Row::List(_) => Row::List(self.bytes_of(value)),
            Row::Segments(_) => Row::Segments(
                self.list(value)
                    .into_iter()
                    .map(|segment| self.bytes_of(segment))
                    .collect(),
            ),
            Row::Bytes(_) => match value {
                EvalVal::Bytes(bytes) => Row::Bytes(bytes.clone()),
                other => panic!("expected Bytes, got {other:?}"),
            },
            Row::Bool(_) => Row::Bool(self.bool(value)),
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
    extract_ken_md(PACKAGE).expect("Fold fences extract").source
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

/// `source` with the declaration `name` replaced by `replacement`.
fn replace_declaration(source: &str, name: &str, replacement: &str) -> String {
    let honest = declaration_text(source, name);
    assert_eq!(source.matches(honest).count(), 1, "{name} is declared once");
    source.replace(honest, replacement)
}

/// The package source with `fold_step` reading every chunk from an empty
/// pending list instead of the carried one.
fn boundary_mutant(source: &str) -> String {
    let step = declaration_text(source, "fold_step");
    let mut mutant_step = step.to_owned();
    for (field, dropped) in [
        (STEP_EMIT, "(fold_emit at_blanks width (Nil UInt8) xs)"),
        (STEP_FINAL, "(fold_final at_blanks width (Nil UInt8) xs)"),
    ] {
        assert_eq!(step.matches(field).count(), 1, "fold_step reads {field}");
        mutant_step = mutant_step.replace(field, dropped);
    }
    replace_declaration(source, "fold_step", &mutant_step)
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
                "the refusal lies in a proof, not an operation: {}",
                declaration.name()
            );
            declaration.name().to_owned()
        })
}

fn strict_unit(unit: &str) -> Result<ElabEnv, ElabError> {
    let mut env = ElabEnv::new().expect("Strict unit environment");
    env.elaborate_isolated_file_strict_v1(&[root()], unit)
        .map(|_| env)
}

/// Elaborate the closure of `root` from `source`; on refusal, name the
/// theorem that was refused. Import, name and parse failures are not
/// refusals.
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
            let theorem = is_theorem_at(&unit, span.start)
                .unwrap_or_else(|| panic!("{root} refusal span {span:?} lies in a declaration"));
            eprintln!("{root}: refused in {theorem}");
            Some(theorem)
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

/// Source: §79.3 and §79.4, and the frame's AC-1 and AC-3. Promise class:
/// durable invariant.
/// MEASURED: loading Fold after its import closure leaves the
/// `trusted_base()` identity set equal; every declaration the module owns is
/// Transparent or Inductive; each public operation and each of the six laws
/// is an owned Transparent declaration; the two public data types are owned
/// and their constructors resolve under the module's name.
/// CLAIMED: the operations and the six Completion laws are checked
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
        .expect("Fold roots-loads");
    let after = env.env.trusted_base().into_iter().collect::<BTreeSet<_>>();
    eprintln!(
        "Fold trusted GlobalIds: {} -> {}; owned declarations: {}",
        before.len(),
        after.len(),
        loaded.len()
    );
    assert_eq!(before, after, "Fold adds no trusted GlobalIds");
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
        assert!(loaded.contains(&id), "Fold owns {name}");
        assert!(
            matches!(env.env.lookup(id), Some(Decl::Transparent { .. })),
            "{name} is a checked Transparent declaration"
        );
    }
    for name in ["FoldState", "FoldStep"] {
        assert!(loaded.contains(&owned(&env, name)), "Fold owns {name}");
    }
    for name in ["MkFoldState", "MkFoldStep"] {
        assert!(
            env.globals.contains_key(&format!("{MODULE}.{name}")),
            "Fold exports constructor {name}"
        );
    }
}

/// Source: §79.3 and the frame's AC-1. Promise class: durable invariant.
/// MEASURED: six clients whose types restate the §79.3 law statements over
/// the package's own private helpers elaborate after the package source in
/// one Strict unit, and each body cites the owned law Const.
/// CLAIMED: each law is kernel-checked at its stated type and binder order,
/// including `fold_bounded` in the `(x : P) × Q` form.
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
        ("client_erase", "fold_erase"),
        ("client_fits", "fold_fits"),
        ("client_maximal", "fold_maximal"),
        ("client_chunked", "fold_chunked"),
        ("client_stream", "fold_stream"),
        ("client_bounded", "fold_bounded"),
    ] {
        cites(&env, client, env.globals[law], law);
    }
}

/// Source: the seed's Ken fence (§79.5), read from the seed file, and the
/// frame's AC-2.
/// Promise class: normative compatibility vector: each expected byte string
/// is the seed's answer for its input.
/// MEASURED: the block elaborates as written after the package loads; the
/// whole feed, the split feed `ab  c` + `defgh` and the record operation all
/// evaluate to `ab  \ncdef\ngh` at width four; the HT row gives
/// `ab\t\ncdef\ngh`, the VT row `ab\x0Bc\ndefg\nh`, and the leading-blank row
/// at width five ` \nabcde\nfg`. The twin `dropped_pending_fold` evaluates to
/// `ab  \ndefg\nh`, unequal to the positive rows.
/// CLAIMED: pending bytes cross a chunk boundary; HT is a blank and VT is
/// not; a blank at offset zero is a one-byte cut.
/// THE GAP: finite rows, not the laws; the kernel checks the laws in the
/// package. The twin must elaborate and evaluate, so an import or evaluation
/// failure panics instead of counting as the expected disagreement.
#[test]
fn seed_rows_evaluate_and_dropped_pending_twin_disagrees() {
    let mut env = loaded();
    env.elaborate_file(fence(SEED_FENCE_HEADING))
        .expect("the seed block elaborates");
    let positive = list(b"ab  \ncdef\ngh");
    assert_rows(
        &env,
        &[
            ("whole_fold", list(b"ab  \ncdef\ngh")),
            ("split_fold", list(b"ab  \ncdef\ngh")),
            ("record_fold", list(b"ab  \ncdef\ngh")),
            ("dropped_pending_fold", list(b"ab  \ndefg\nh")),
            ("ht_fold", list(b"ab\t\ncdef\ngh")),
            ("vt_fold", list(b"ab\x0Bc\ndefg\nh")),
            ("leading_blank_fold", list(b" \nabcde\nfg")),
        ],
    );
    assert_ne!(
        list(b"ab  \ndefg\nh"),
        positive,
        "the twin fails the byte comparison"
    );
}

/// Source: §79.1, §79.2 and the frame's Checks line. Promise class:
/// normative compatibility vector: each expected value is the contract's
/// answer for its input.
/// MEASURED: every row in `ROWS`, elaborated after the package and evaluated
/// by the interpreter, equals its expected value.
/// CLAIMED: the blank break takes the last blank (`a b cdef` at width five
/// is `a b \ncdef`); a line of exactly the width gets no LF before its input
/// LF or at EOF; without `at_blanks` the cut is at the width; an
/// unterminated last line gets no EOF LF; empty lines keep their LF and empty
/// input stays empty; width zero behaves as width one; a direct `fold_line`
/// counts LF as a nonblank content byte; `fold_line` gives no segments for
/// empty contents, with or without blanks; `fold_bytes` is `fold_list` through
/// the byte views; HT and SP are blanks and VT and LF are not.
/// THE GAP: finite rows, not the rules over every input. The six laws hold
/// for any blank classifier and any cut rule that `fold_cut` matches, so
/// these rows pin the classifier and the last-blank choice. A first-blank
/// cut (`a \nb cde\nf`), an extra LF at an exact width, VT as a blank, or
/// one empty segment for empty contents is breaking. `fold_list` joins
/// segments, which erases an empty one, so only the direct `fold_line` rows
/// see that last case.
#[test]
fn folding_rows() {
    let mut env = loaded();
    env.elaborate_file(ROWS).expect("the rows elaborate");
    assert_rows(
        &env,
        &[
            ("row_last_blank", list(b"a b \ncdef")),
            ("row_exact", list(b"abcd\nab")),
            ("row_exact_eof", list(b"abcd")),
            ("row_hard", list(b"ab c\ndefg\nh")),
            ("row_unterminated", list(b"abcd\nef")),
            ("row_empty_lines", list(b"\n\nab\n")),
            ("row_empty", list(b"")),
            ("row_zero", list(b"a\n \nb\n")),
            (
                "row_line_lf",
                Row::Segments(vec![b"a\n".to_vec(), b"bc".to_vec()]),
            ),
            ("row_line_empty_blanks", Row::Segments(Vec::new())),
            ("row_line_empty_hard", Row::Segments(Vec::new())),
            ("row_bytes", Row::Bytes(b"ab \ncdef".to_vec())),
            ("row_ht", Row::Bool(true)),
            ("row_sp", Row::Bool(true)),
            ("row_vt", Row::Bool(false)),
            ("row_lf", Row::Bool(false)),
        ],
    );
}

/// Source: the frame's AC-1, first mutation, and §79.5's refused twin.
/// Promise class: durable invariant.
/// MEASURED: the closures of `fold_chunked` and `fold_stream`, cut from the
/// shipped source, elaborate. With `fold_step` starting each chunk from an
/// empty pending list, the `fold_chunked` closure is refused in a proof
/// while the `fold_stream` closure still checks. In proof-free units the
/// honest and mutant whole feeds both give `ab  \ncdef\ngh`; the honest
/// split feed gives the same, and the mutant split feed gives `ab  \ndefg\nh`.
/// CLAIMED: `fold_chunked` is checked against the step's actual use of the
/// carried state, and a step that drops the pending bytes at a boundary
/// falsifies it while the single-feed law still holds.
/// THE GAP: the mutant rewrites the two fields of the declaration found by
/// name; a reshaped `fold_step` fails that precondition rather than passing.
/// Accepting the mutant's chunked closure, or a mutant split row equal to
/// the honest one, is breaking.
#[test]
fn boundary_mutant_leaves_chunked_refused() {
    let honest = package_source();
    let mutant = boundary_mutant(&honest);
    assert_eq!(
        closure_refusal(&honest, "fold_chunked"),
        None,
        "honest chunked closure checks"
    );
    assert_eq!(
        closure_refusal(&mutant, "fold_stream"),
        None,
        "a single feed from fold_start is unaffected"
    );
    closure_refusal(&mutant, "fold_chunked").expect("boundary mutant leaves fold_chunked refused");
    assert_rows(
        &computations(&honest),
        &[
            ("unit_whole", list(b"ab  \ncdef\ngh")),
            ("unit_split", list(b"ab  \ncdef\ngh")),
        ],
    );
    assert_rows(
        &computations(&mutant),
        &[
            ("unit_whole", list(b"ab  \ncdef\ngh")),
            ("unit_split", list(b"ab  \ndefg\nh")),
        ],
    );
}

/// Source: the frame's AC-1, second mutation, and its Checks line. Promise
/// class: durable invariant.
/// MEASURED: the `fold_maximal` closure elaborates. With the blank split
/// cutting at the first blank, it is refused in a proof. In proof-free units
/// the honest operation folds `a b cdef` at width five to `a b \ncdef`, and
/// its first segment equals `take (fold_cut ...)` of the line, `a b `; the
/// mutant folds it to `a \nb \ncdef`, whose first segment `a ` differs from
/// the unchanged `take (fold_cut ...)`.
/// CLAIMED: `fold_maximal` relates the operation to an independent
/// last-blank position, so a first-blank operation makes the law false on a
/// closed instance, not only its proof.
/// THE GAP: the mutant replaces the declaration found by name; a renamed
/// split fails the lookup rather than passing. Accepting the mutant's
/// closure, or a mutant first segment equal to the cut prefix, is breaking.
#[test]
fn first_blank_mutant_leaves_maximal_refused() {
    let honest = package_source();
    let mutant = replace_declaration(&honest, "blank_cons", FIRST_BLANK_CONS);
    assert_eq!(
        closure_refusal(&honest, "fold_maximal"),
        None,
        "honest maximal closure checks"
    );
    closure_refusal(&mutant, "fold_maximal")
        .expect("first-blank mutant leaves fold_maximal refused");
    assert_rows(
        &computations(&honest),
        &[
            ("unit_last_blank", list(b"a b \ncdef")),
            ("unit_line_head", list(b"a b ")),
            ("unit_cut_head", list(b"a b ")),
        ],
    );
    assert_rows(
        &computations(&mutant),
        &[
            ("unit_last_blank", list(b"a \nb \ncdef")),
            ("unit_line_head", list(b"a ")),
            ("unit_cut_head", list(b"a b ")),
        ],
    );
}

/// Source: the frame's AC-1, third mutation, and §79.1. Promise class:
/// durable invariant.
/// MEASURED: with `is_blank` also accepting VT, the closures of all six laws
/// still elaborate. In proof-free units the honest operation folds the HT
/// row to `ab\t\ncdef\ngh` and the VT row to `ab\x0Bc\ndefg\nh`; the mutant
/// leaves the HT row unchanged and folds the VT row to `ab\x0B\ncdef\ngh`.
/// CLAIMED: the laws are generic in the blank classifier, so the VT row is
/// what pins it, and it reddens when VT counts as a blank.
/// THE GAP: the mutant replaces the declaration found by name. A classifier
/// change that left the VT row equal to the honest one is breaking.
#[test]
fn vt_blank_mutant_reddens_vt_row() {
    let honest = package_source();
    let mutant = replace_declaration(&honest, "is_blank", VT_BLANK);
    for law in LAWS {
        assert_eq!(
            closure_refusal(&mutant, law),
            None,
            "{law} holds for any blank classifier"
        );
    }
    assert_rows(
        &computations(&honest),
        &[
            ("unit_ht", list(b"ab\t\ncdef\ngh")),
            ("unit_vt", list(b"ab\x0Bc\ndefg\nh")),
        ],
    );
    assert_rows(
        &computations(&mutant),
        &[
            ("unit_ht", list(b"ab\t\ncdef\ngh")),
            ("unit_vt", list(b"ab\x0B\ncdef\ngh")),
        ],
    );
}

/// Source: the package's `Using it` example. Promise class: durable
/// invariant.
/// MEASURED: after the roots load, executing the entry's checked fences
/// succeeds, so the two-read example (`fold_chunked` then `fold_stream`)
/// kernel-checks.
/// CLAIMED: the documented client reading of the two laws holds.
/// THE GAP: the roots loader records but never executes `ken example`
/// fences; without this test the example is checked only by a manual
/// `ken check`. A stale example is breaking.
#[test]
fn using_it_example_checks() {
    let mut env = loaded();
    env.execute_loaded_entry_checked_fences(MODULE)
        .expect("Fold checked fences execute");
}
