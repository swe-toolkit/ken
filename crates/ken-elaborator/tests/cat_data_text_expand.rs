//! Checked clients for `spec/50-stdlib/80-tab-expansion.md`, the fixed-stop
//! tab expansion of `Data.Text.Expand`.
//!
//! The seed `conformance/stdlib/text/seed-text-expand.md` is run as written:
//! its one Ken fence is elaborated after the package and its value rows are
//! evaluated. Value rows are evaluated with the interpreter: the byte views
//! and `uint8_to_int` are opaque to kernel conversion, so a closed `Refl` over
//! a literal view would test that opacity instead of the rows. The mutation
//! controls derive every mutant from the shipped package source through the
//! parser's declaration spans.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::Duration;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{extract_ken_md, Decl as SourceDecl, ElabEnv, ElabError, NumericLitVal};
use ken_interp::eval::{eval_checked, EvalStore, EvalVal, ListCharIds};
use ken_kernel::{Decl, GlobalId, Term};

const MODULE: &str = "Data.Text.Expand";
const PACKAGE: &str = include_str!("../../../catalog/packages/Data/Text/Expand.ken.md");
const SEED: &str = include_str!("../../../conformance/stdlib/text/seed-text-expand.md");

/// The public operations and laws of §80 that are checked definitions.
const PUBLIC_DEFINITIONS: [&str; 23] = [
    "expand_start",
    "expand_column",
    "expand_leading",
    "expand_on_stop",
    "expand_width",
    "coherent",
    "expand_sp",
    "is_tab",
    "is_backspace",
    "expand_byte",
    "expand_step",
    "expand_list",
    "expand_bytes",
    "expand_newline",
    "expand_backspace",
    "expand_other",
    "expand_stops",
    "expand_no_tab",
    "expand_chunked",
    "expand_start_coherent",
    "expand_preserves_coherence",
    "expand_on_stop_divides",
    "expand_divides_on_stop",
];

/// The laws whose proofs read the tab rule's gap: the stops, the HT-free
/// emissions, and the coherence of the tab rule's returned distance.
const GAP_READERS: [&str; 3] = [
    "expand_stops",
    "expand_no_tab",
    "expand_preserves_coherence",
];

/// The ten laws, with the operations the mutation units keep.
const LAWS: [&str; 10] = [
    "expand_newline",
    "expand_backspace",
    "expand_other",
    "expand_stops",
    "expand_no_tab",
    "expand_chunked",
    "expand_start_coherent",
    "expand_preserves_coherence",
    "expand_on_stop_divides",
    "expand_divides_on_stop",
];
const OPERATIONS: [&str; 5] = [
    "expand_start",
    "expand_byte",
    "expand_step",
    "expand_list",
    "expand_bytes",
];

/// Further rows of §80.1 and §80.2, elaborated after the package.
const ROWS: &str = r#"
import Data.Text.Expand (expand_list, expand_bytes, is_tab, is_backspace)

const four : Nat = Suc (Suc (Suc (Suc Zero)))

const row_bs_from_zero : List UInt8 = expand_list False four (bytes_to_list b"\x08\tx")

const row_bs_from_four : List UInt8 = expand_list False four (bytes_to_list b"abcd\x08\tx")

const row_on_stop : List UInt8 = expand_list False four (bytes_to_list b"abcd\tx")

const row_off_stop : List UInt8 = expand_list False four (bytes_to_list b"a\tx")

const row_zero_spacing : List UInt8 = expand_list False Zero (bytes_to_list b"a\t\tb")

const row_lf_restarts : List UInt8 = expand_list False four (bytes_to_list b"ab\n\tc")

const row_leading_blanks : List UInt8 = expand_list True four (bytes_to_list b" \t\ta\t")

const row_leading_after_bs : List UInt8 = expand_list True four (bytes_to_list b"\x08\ta")

const row_next_line : List UInt8 = expand_list True four (bytes_to_list b"a\t\n\tb")

const row_ff_vt_high : List UInt8 = expand_list False four (bytes_to_list b"\x0C\x0B\xFF\tz")

const row_empty : List UInt8 = expand_list False four (bytes_to_list b"")

const row_bytes : Bytes = expand_bytes False four b"ab\tc"

const row_ht : Bool = is_tab (9 : UInt8)

const row_sp_not_tab : Bool = is_tab (32 : UInt8)

const row_bs : Bool = is_backspace (8 : UInt8)

const row_del_not_bs : Bool = is_backspace (127 : UInt8)
"#;

/// Rows over the operations alone, for the proof-free mutation units.
const UNIT_ROWS: &str = r#"
const unit_four : Nat = Suc (Suc (Suc (Suc Zero)))

const unit_bs_from_four : List UInt8 = expand_list False unit_four (bytes_to_list b"abcd\x08\tx")

const unit_bs_from_zero : List UInt8 = expand_list False unit_four (bytes_to_list b"\x08\tx")

const unit_cr : List UInt8 = expand_list False unit_four (bytes_to_list b"ab\rc\td")

const unit_on_stop : List UInt8 = expand_list False unit_four (bytes_to_list b"\ta")

const unit_off_stop : List UInt8 = expand_list False unit_four (bytes_to_list b"a\tb")
"#;

/// Ten clients, one per §80.3 law. Each type restates the law statement over
/// the package's own private helpers and is closed by the owned law. Each
/// client checks only if the law's type is the stated one up to conversion.
const LAW_CLIENTS: &str = r#"
theorem client_newline (initial : Bool) (tab_size : Nat) (s : ExpandState) (b : UInt8)
      (newline : IsTrue (is_newline b))
      (not_backspace : IsTrue (bool_not (is_backspace b)))
      (not_tab : IsTrue (bool_not (is_tab b)))
    : Equal ExpandStep (expand_byte initial tab_size s b)
        (MkExpandStep (Cons UInt8 b (Nil UInt8)) expand_start) =
  expand_newline initial tab_size s b newline not_backspace not_tab

theorem client_backspace (initial : Bool) (tab_size : Nat) (c : Nat) (t : Nat) (l : Bool)
      (b : UInt8)
      (backspace : IsTrue (is_backspace b))
      (not_newline : IsTrue (bool_not (is_newline b)))
      (not_tab : IsTrue (bool_not (is_tab b)))
    : Equal ExpandStep (expand_byte initial tab_size (MkExpandState c t l) b)
        (MkExpandStep (Cons UInt8 b (Nil UInt8))
          (MkExpandState (sub c (Suc Zero)) (back_stop (last_offset tab_size) c t) False)) =
  expand_backspace initial tab_size c t l b backspace not_newline not_tab

theorem client_other (initial : Bool) (tab_size : Nat) (c : Nat) (t : Nat) (l : Bool)
      (b : UInt8)
      (not_newline : IsTrue (bool_not (is_newline b)))
      (not_backspace : IsTrue (bool_not (is_backspace b)))
      (not_converted : IsTrue (bool_not (bool_and (is_tab b) (converts initial l))))
    : Equal ExpandStep (expand_byte initial tab_size (MkExpandState c t l) b)
        (MkExpandStep (Cons UInt8 b (Nil UInt8))
          (MkExpandState (Suc c) (forward_one (last_offset tab_size) t)
            (bool_and l (is_blank b)))) =
  expand_other initial tab_size c t l b not_newline not_backspace not_converted

fn client_stops (initial : Bool) (tab_size : Nat) (c : Nat) (t : Nat) (l : Bool) (b : UInt8)
      (valid : coherent tab_size (MkExpandState c t l))
      (positive : IsTrue (lt_nat Zero tab_size))
      (tab : IsTrue (is_tab b))
      (converted : IsTrue (converts initial l))
      (not_newline : IsTrue (bool_not (is_newline b)))
      (not_backspace : IsTrue (bool_not (is_backspace b)))
    : (spaces : list_all UInt8 is_expand_sp
        (emissions (expand_byte initial tab_size (MkExpandState c t l) b))) ×
      (at_least_one : IsTrue (lt_nat Zero
        (length UInt8 (emissions (expand_byte initial tab_size (MkExpandState c t l) b))))) ×
      (at_most_n : IsTrue (leq_nat
        (length UInt8 (emissions (expand_byte initial tab_size (MkExpandState c t l) b)))
        tab_size)) ×
      (on_stop : Divides tab_size
        (add c (length UInt8 (emissions (expand_byte initial tab_size (MkExpandState c t l) b))))) ×
      Equal ExpandState (next (expand_byte initial tab_size (MkExpandState c t l) b))
        (MkExpandState
          (add c (length UInt8 (emissions (expand_byte initial tab_size (MkExpandState c t l) b))))
          Zero l) =
  expand_stops initial tab_size c t l b valid positive tab converted not_newline not_backspace

theorem client_no_tab (tab_size : Nat) (s : ExpandState) (xs : List UInt8)
    : list_all UInt8 sp_or_not_tab (emissions (expand_step False tab_size s xs)) =
  expand_no_tab tab_size s xs

theorem client_chunked (initial : Bool) (tab_size : Nat) (s : ExpandState)
      (a : List UInt8) (b : List UInt8)
    : Equal ExpandStep
        (expand_step initial tab_size s (list_append UInt8 a b))
        (expand_join_steps initial tab_size s a b) =
  expand_chunked initial tab_size s a b

theorem client_start_coherent (tab_size : Nat) : coherent tab_size expand_start =
  expand_start_coherent tab_size

theorem client_preserves_coherence (initial : Bool) (tab_size : Nat) (s : ExpandState)
      (b : UInt8) (valid : coherent tab_size s)
    : coherent tab_size (next (expand_byte initial tab_size s b)) =
  expand_preserves_coherence initial tab_size s b valid

fn client_on_stop_divides (tab_size : Nat) (s : ExpandState) (valid : coherent tab_size s)
      (stop : IsTrue (expand_on_stop s))
    : Divides (expand_width tab_size) (expand_column s) =
  expand_on_stop_divides tab_size s valid stop

theorem client_divides_on_stop (tab_size : Nat) (s : ExpandState)
      (valid : coherent tab_size s)
      (divides : Divides (expand_width tab_size) (expand_column s))
    : IsTrue (expand_on_stop s) =
  expand_divides_on_stop tab_size s valid divides
"#;

/// The ordinary rule's returned state and the tab rule's distance, as the
/// shipped `byte_rule` and `tab_step` write them.
const OTHER_STATE: &str = "(MkExpandState (Suc c) (forward_one m t) (bool_and l (is_blank b)))";
const TAB_COLUMN: &str = "(MkExpandState (add c (tab_gap m t)) Zero l)";
const TAB_GAP: &str = "(tab_gap m t)";

/// The AC-1 modulo mutant: both forward moves store the column modulo the
/// spacing instead of the column itself. The cache is kept, so the residue
/// is read off it: zero on a stop, otherwise the width less the distance.
const MODULO_TAB_COLUMN: &str = "(MkExpandState Zero Zero l)";
const MODULO_OTHER_STATE: &str = "(MkExpandState
      (residue_of m (forward_one m t))
      (forward_one m t)
      (bool_and l (is_blank b)))";
const RESIDUE_OF: &str = "fn residue_of (m : Nat) (t : Nat) : Nat =
  match t {
    Zero ↦ Zero;
    Suc u ↦ sub m u
  }";

/// The AC-1 CR mutant: CR copies as before but returns to column zero, and
/// its distance is the distance from column zero.
const CR_OTHER_STATE: &str = "(cr_state m c t l b)";
const CR_STATE: &str = "fn cr_state (m : Nat) (c : Nat) (t : Nat) (l : Bool) (b : UInt8)
    : ExpandState =
  match eq_int (uint8_to_int b) (13 : Int) {
    True ↦ MkExpandState Zero Zero (bool_and l (is_blank b));
    False ↦ MkExpandState (Suc c) (forward_one m t) (bool_and l (is_blank b))
  }";

/// The AC-1 stop mutant: an HT already on a stop emits no SP.
const STOP_GAP_ZERO: &str = "(gap_or_zero m t)";
const GAP_OR_ZERO: &str = "fn gap_or_zero (m : Nat) (t : Nat) : Nat =
  match t {
    Zero ↦ Zero;
    Suc u ↦ t
  }";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
}

/// The modules `Expand` imports, loaded first so that the trust comparison
/// isolates what `Expand` itself adds.
fn providers() -> ElabEnv {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Algorithm.Numeric.Gcd",
        "Core.Classes.LawfulClasses",
        "Core.Logic.And",
        "Core.Logic.Or",
        "Core.Logic.Transport",
        "Data.Collections.Derived",
        "Data.Collections.List",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Numeric.Nat.Order",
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
        .expect("Expand roots-loads");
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
#[derive(Debug, PartialEq, Eq)]
enum Row {
    List(Vec<u8>),
    Bytes(Vec<u8>),
    Bool(bool),
}

struct Decoder<'a> {
    env: &'a ElabEnv,
}

impl Decoder<'_> {
    fn bool(&self, value: &EvalVal) -> bool {
        match value {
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

/// The seed's one Ken fence. It is shared by every case of the seed.
fn seed_block() -> &'static str {
    let open = "```ken\n";
    assert_eq!(SEED.matches(open).count(), 1, "seed has one Ken fence");
    let start = SEED.find(open).expect("seed has a Ken fence") + open.len();
    let length = SEED[start..].find("```").expect("seed's Ken fence closes");
    &SEED[start..start + length]
}

/// Why a case could not be selected from a seed.
#[derive(Debug, PartialEq, Eq)]
enum Selection {
    Missing,
    Ambiguous(usize),
}

/// The body of the case whose `##` heading is exactly `heading`: the text
/// after the heading line, up to the next `##` heading or Ken fence. A
/// missing or repeated heading is refused.
fn select_case<'s>(seed: &'s str, heading: &str) -> Result<&'s str, Selection> {
    let marker = format!("\n## {heading}\n");
    match seed.matches(marker.as_str()).count() {
        0 => return Err(Selection::Missing),
        1 => {}
        n => return Err(Selection::Ambiguous(n)),
    }
    let start = seed.find(marker.as_str()).expect("counted once") + marker.len();
    let rest = &seed[start..];
    let end = [rest.find("\n## "), rest.find("\n```")]
        .into_iter()
        .flatten()
        .min()
        .unwrap_or(rest.len());
    Ok(&rest[..end])
}

/// The text of the bullet `- key:` of a case body, with its continuation
/// lines. The case must state it exactly once.
fn bullet<'s>(case: &'s str, key: &str) -> Option<&'s str> {
    let marker = format!("\n- {key}:");
    let text = format!("\n{case}");
    match text.matches(marker.as_str()).count() {
        0 => return None,
        1 => {}
        n => panic!("case states `{key}` {n} times"),
    }
    let start = text.find(marker.as_str()).expect("counted once") + marker.len() - 1;
    let rest = &case[start..];
    let end = [rest.find("\n- "), rest.find("\n\n")]
        .into_iter()
        .flatten()
        .min()
        .unwrap_or(rest.len());
    Some(&rest[..end])
}

/// The byte strings written as Ken `b"..."` literals in `text`, in order.
fn byte_literals(text: &str) -> Vec<Vec<u8>> {
    let mut literals = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find("b\"") {
        let mut bytes = Vec::new();
        let mut chars = rest[open + 2..].char_indices();
        let close = loop {
            let (at, c) = chars.next().expect("byte literal closes");
            match c {
                '"' => break at,
                '\\' => match chars.next().expect("escape continues").1 {
                    'x' => {
                        let high = chars.next().expect("hex digit").1;
                        let low = chars.next().expect("hex digit").1;
                        let code = format!("{high}{low}");
                        bytes.push(u8::from_str_radix(&code, 16).expect("hex escape"));
                    }
                    'r' => bytes.push(b'\r'),
                    't' => bytes.push(b'\t'),
                    'n' => bytes.push(b'\n'),
                    other => bytes.push(u8::try_from(other).expect("ASCII escape")),
                },
                other => bytes.push(u8::try_from(other).expect("ASCII byte")),
            }
        };
        literals.push(bytes);
        rest = &rest[open + 2 + close + 1..];
    }
    literals
}

/// The seed table's rows: the value names of each row and the first byte
/// string of its expected observation.
fn seed_table() -> Vec<(Vec<String>, Vec<u8>)> {
    SEED.lines()
        .filter(|line| line.starts_with("| `"))
        .map(|line| {
            let cells: Vec<&str> = line.split(" | ").collect();
            let names = cells[0]
                .split('`')
                .skip(1)
                .step_by(2)
                .map(str::to_owned)
                .collect();
            let observation = byte_literals(cells[1])
                .into_iter()
                .next()
                .expect("table row names an observation");
            (names, observation)
        })
        .collect()
}

/// The seed values whose table observation is `bytes`.
fn values_observing(table: &[(Vec<String>, Vec<u8>)], bytes: &[u8]) -> Vec<String> {
    table
        .iter()
        .filter(|(_, observation)| observation == bytes)
        .flat_map(|(names, _)| names.clone())
        .collect()
}

/// The package's checked source, as the literate extractor tangles it.
fn package_source() -> String {
    extract_ken_md(PACKAGE)
        .expect("Expand fences extract")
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

/// The package source with both forward moves storing the column modulo the
/// spacing.
fn modulo_mutant(source: &str) -> String {
    let step = rewrite(source, "tab_step", TAB_COLUMN, MODULO_TAB_COLUMN, "");
    rewrite(
        &step,
        "byte_rule",
        OTHER_STATE,
        MODULO_OTHER_STATE,
        RESIDUE_OF,
    )
}

/// The package source with CR returning column zero.
fn cr_mutant(source: &str) -> String {
    rewrite(source, "byte_rule", OTHER_STATE, CR_OTHER_STATE, CR_STATE)
}

/// The package source with an HT on a stop emitting no SP.
fn stop_mutant(source: &str) -> String {
    rewrite(source, "tab_step", TAB_GAP, STOP_GAP_ZERO, GAP_OR_ZERO)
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

/// Source: §80.3 and §80.4, and the frame's AC-1 and AC-3. Promise class:
/// durable invariant.
/// MEASURED: loading Expand after its import closure leaves the
/// `trusted_base()` identity set equal; every declaration the module owns is
/// Transparent or Inductive; each public operation and each of the ten laws
/// is an owned Transparent declaration; the two public data types are owned
/// and their constructors resolve under the module's name.
/// CLAIMED: the operations and the ten laws, `expand_stops` and the four
/// coherence laws included, are checked definitions that add no trusted identity and no
/// `Axiom`.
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
        .expect("Expand roots-loads");
    let after = env.env.trusted_base().into_iter().collect::<BTreeSet<_>>();
    eprintln!(
        "Expand trusted GlobalIds: {} -> {}; owned declarations: {}",
        before.len(),
        after.len(),
        loaded.len()
    );
    assert_eq!(before, after, "Expand adds no trusted GlobalIds");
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
        assert!(loaded.contains(&id), "Expand owns {name}");
        assert!(
            matches!(env.env.lookup(id), Some(Decl::Transparent { .. })),
            "{name} is a checked Transparent declaration"
        );
    }
    for name in ["ExpandState", "ExpandStep"] {
        assert!(loaded.contains(&owned(&env, name)), "Expand owns {name}");
    }
    for name in ["MkExpandState", "MkExpandStep"] {
        assert!(
            env.globals.contains_key(&format!("{MODULE}.{name}")),
            "Expand exports constructor {name}"
        );
    }
}

/// Source: §80.3 and the frame's AC-1. Promise class: durable invariant.
/// MEASURED: ten clients whose types restate the §80.3 law statements over
/// the package's own private helpers elaborate after the package source in
/// one Strict unit, and each body cites the owned law Const.
/// CLAIMED: each law is kernel-checked at its stated type and binder order,
/// including `expand_stops` in the `(x : P) × Q` form with its coherence
/// premise and `Divides` witness, and the four coherence laws that relate
/// the cached stop flag to divisibility of the column.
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
        ("client_newline", "expand_newline"),
        ("client_backspace", "expand_backspace"),
        ("client_other", "expand_other"),
        ("client_stops", "expand_stops"),
        ("client_no_tab", "expand_no_tab"),
        ("client_chunked", "expand_chunked"),
        ("client_start_coherent", "expand_start_coherent"),
        ("client_preserves_coherence", "expand_preserves_coherence"),
        ("client_on_stop_divides", "expand_on_stop_divides"),
        ("client_divides_on_stop", "expand_divides_on_stop"),
    ] {
        cites(&env, client, env.globals[law], law);
    }
}

/// The three seed cases, by heading, with the output and refused-twin bytes
/// this test expects each case to state.
const SEED_CASES: [(&str, &[u8], Option<&[u8]>); 3] = [
    (
        "stdlib/text/expand-carries-column",
        b"a\x08b   c",
        Some(b"a\x08b    c"),
    ),
    (
        "stdlib/text/expand-carriage-return-advances",
        b"ab\rc    d",
        Some(b"ab\rc   d"),
    ),
    ("stdlib/text/expand-initial-only", b"    a\tb", None),
];

/// Source: the seed `conformance/stdlib/text/seed-text-expand.md` (§80.5)
/// and the frame's AC-2. Promise class: normative compatibility vector: each
/// expected byte string is the selected seed case's answer for its input.
/// MEASURED: each of the three cases is selected by its exact `##` heading,
/// which occurs once. Its `expect:` bullet's first byte literal, and its
/// `refused twin:` bullet's first byte literal where it has one, equal the
/// bytes this test expects for that heading. The seed's one Ken fence
/// elaborates as written after the package loads. Every seed value whose
/// table observation is the case's expected output evaluates to it, and
/// every value whose observation is the case's twin bytes evaluates to them;
/// each case binds at least one value, and each twin is unequal to its
/// case's output. The three cases together bind every value in the table.
/// CLAIMED: the true column crosses a chunk boundary, including one at a CR;
/// CR advances the column; `-i` expands only the leading HT.
/// THE GAP: finite rows, not the laws; the kernel checks the laws in the
/// package. The twins must elaborate and evaluate, so an import or evaluation
/// failure panics instead of counting as the expected disagreement. A
/// renamed heading, a changed expectation, or a table value no case binds is
/// breaking.
#[test]
fn seed_cases_selected_by_heading_evaluate() {
    let mut env = loaded();
    env.elaborate_file(seed_block())
        .expect("the seed's Ken fence elaborates");
    let table = seed_table();
    let mut bound = BTreeSet::new();
    for (heading, output, twin) in SEED_CASES {
        let case = select_case(SEED, heading)
            .unwrap_or_else(|refusal| panic!("seed case {heading}: {refusal:?}"));
        let expect = bullet(case, "expect").unwrap_or_else(|| panic!("{heading} states expect"));
        assert_eq!(
            byte_literals(expect).first().map(Vec::as_slice),
            Some(output),
            "{heading} expects the output this test checks"
        );
        let stated_twin = bullet(case, "refused twin")
            .map(|text| byte_literals(text).into_iter().next().expect("twin bytes"));
        assert_eq!(
            stated_twin.as_deref(),
            twin,
            "{heading} states the twin this test checks"
        );
        let mut expected: Vec<(String, &[u8])> = Vec::new();
        let positive = values_observing(&table, output);
        assert!(!positive.is_empty(), "{heading} binds a seed value");
        expected.extend(positive.into_iter().map(|name| (name, output)));
        if let Some(twin) = twin {
            assert_ne!(twin, output, "{heading}'s twin disagrees with its output");
            let twins = values_observing(&table, twin);
            assert!(!twins.is_empty(), "{heading} binds its twin value");
            expected.extend(twins.into_iter().map(|name| (name, twin)));
        }
        bound.extend(expected.iter().map(|(name, _)| name.clone()));
        let rows: Vec<(&str, Row)> = expected
            .iter()
            .map(|(name, bytes)| (name.as_str(), list(bytes)))
            .collect();
        assert_rows(&env, &rows);
    }
    let tabled: BTreeSet<String> = table.into_iter().flat_map(|(names, _)| names).collect();
    assert_eq!(bound, tabled, "the selected cases bind every table value");
}

/// Source: the frame's AC-2 seed read. Promise class: durable invariant.
/// MEASURED: on planted seed texts, a heading that is absent is refused as
/// missing, a heading that occurs twice is refused as ambiguous, a heading
/// that is a prefix of another is not selected by it, and a selected case
/// ends at the next heading.
/// CLAIMED: the seed read cannot silently fall back to another case or to
/// the whole file.
/// THE GAP: the fixtures are planted text, not the landed seed; the landed
/// seed's selection is measured in `seed_cases_selected_by_heading_evaluate`.
#[test]
fn seed_case_selection_fails_closed() {
    let planted = "# Seed\n\n## case-a\n\n- expect: b\"x\"\n\n## case-ab\n\n- expect: b\"y\"\n";
    assert_eq!(select_case(planted, "case-b"), Err(Selection::Missing));
    assert_eq!(select_case(planted, "case"), Err(Selection::Missing));
    let selected = select_case(planted, "case-a").expect("case-a is selected");
    assert_eq!(byte_literals(selected), vec![b"x".to_vec()]);
    let doubled = format!("{planted}\n## case-a\n\n- expect: b\"z\"\n");
    assert_eq!(
        select_case(&doubled, "case-a"),
        Err(Selection::Ambiguous(2))
    );
}

/// Source: §80.1 and §80.2. Promise class: normative compatibility vector:
/// each expected value is the contract's answer for its input.
/// MEASURED: every row in `ROWS`, elaborated after the package and evaluated
/// by the interpreter, equals its expected value.
/// CLAIMED: BS then HT emits four SPs from column zero and one from column
/// four; an HT on a stop emits a full spacing of SPs; spacing zero behaves as
/// spacing one; LF returns to column zero; under `-i` SP and HT keep the
/// leading flag, a BS clears it, a later HT is copied, and LF restores it;
/// FF, VT and a byte above 127 each advance one column; empty input stays
/// empty; `expand_bytes` is `expand_list` through the byte views; the two
/// classifiers accept only HT and BS.
/// THE GAP: finite rows, not the rules over every input. A residue column, a
/// zero-SP tab on a stop, a column reset other than at LF, or a leading flag
/// kept after BS is breaking.
#[test]
fn expansion_rows() {
    let mut env = loaded();
    env.elaborate_file(ROWS).expect("the rows elaborate");
    assert_rows(
        &env,
        &[
            ("row_bs_from_zero", list(b"\x08    x")),
            ("row_bs_from_four", list(b"abcd\x08 x")),
            ("row_on_stop", list(b"abcd    x")),
            ("row_off_stop", list(b"a   x")),
            ("row_zero_spacing", list(b"a  b")),
            ("row_lf_restarts", list(b"ab\n    c")),
            ("row_leading_blanks", list(b"        a\t")),
            ("row_leading_after_bs", list(b"\x08\ta")),
            ("row_next_line", list(b"a\t\n    b")),
            ("row_ff_vt_high", list(b"\x0C\x0B\xFF z")),
            ("row_empty", list(b"")),
            ("row_bytes", Row::Bytes(b"ab  c".to_vec())),
            ("row_ht", Row::Bool(true)),
            ("row_sp_not_tab", Row::Bool(false)),
            ("row_bs", Row::Bool(true)),
            ("row_del_not_bs", Row::Bool(false)),
        ],
    );
}

/// Source: the frame's AC-1, first mutation, and §80.1. Promise class:
/// durable invariant.
/// MEASURED: the `expand_other` closure, cut from the shipped source,
/// elaborates. With both forward moves storing the column modulo the
/// spacing, it is refused in a proof, while the `expand_chunked` closure
/// still checks. In proof-free units the honest operation expands
/// `abcd\x08\tx` at spacing four to `abcd\x08 x`, and the mutant to
/// `abcd\x08    x`; both expand `\x08\tx` to `\x08    x`.
/// CLAIMED: a residue column agrees with the true column except after a step
/// back across a stop, and the BS-then-HT row from column four is the row
/// that tells them apart.
/// THE GAP: the mutant rewrites the two moves found by name and text; a
/// reshaped `tab_step` or `byte_rule` fails that precondition rather than
/// passing. A mutant row equal to the honest one is breaking.
#[test]
fn modulo_column_mutant_reddens_bs_then_ht_row() {
    let honest = package_source();
    let mutant = modulo_mutant(&honest);
    assert_eq!(
        closure_refusal(&honest, "expand_other"),
        None,
        "honest other closure checks"
    );
    closure_refusal(&mutant, "expand_other").expect("modulo mutant leaves expand_other refused");
    assert_eq!(
        closure_refusal(&mutant, "expand_chunked"),
        None,
        "chunking holds for any byte rule"
    );
    assert_rows(
        &computations(&honest),
        &[
            ("unit_bs_from_four", list(b"abcd\x08 x")),
            ("unit_bs_from_zero", list(b"\x08    x")),
        ],
    );
    assert_rows(
        &computations(&mutant),
        &[
            ("unit_bs_from_four", list(b"abcd\x08    x")),
            ("unit_bs_from_zero", list(b"\x08    x")),
        ],
    );
}

/// Source: the frame's AC-1, second mutation, and §80.1 rule 4. Promise
/// class: durable invariant.
/// MEASURED: with CR returning column zero, the `expand_other` closure is
/// refused in a proof and the `expand_chunked` closure still checks. In
/// proof-free units the honest operation expands `ab\rc\td` at spacing four
/// to `ab\rc    d`, and the mutant to `ab\rc   d`.
/// CLAIMED: CR advances the column like any other copied byte; a CR reset
/// is a different operation, and the CR row reddens.
/// THE GAP: the mutant rewrites the ordinary move found by name and text; a
/// reshaped `byte_rule` fails that precondition rather than passing. A
/// mutant row equal to the honest one is breaking.
#[test]
fn cr_reset_mutant_reddens_cr_row() {
    let honest = package_source();
    let mutant = cr_mutant(&honest);
    closure_refusal(&mutant, "expand_other").expect("CR mutant leaves expand_other refused");
    assert_eq!(
        closure_refusal(&mutant, "expand_chunked"),
        None,
        "chunking holds for any byte rule"
    );
    assert_rows(&computations(&honest), &[("unit_cr", list(b"ab\rc    d"))]);
    assert_rows(&computations(&mutant), &[("unit_cr", list(b"ab\rc   d"))]);
}

/// Source: the frame's AC-1, third mutation, and §80.1 rule 2. Promise
/// class: durable invariant.
/// MEASURED: the `expand_stops` closure, cut from the shipped source,
/// elaborates. With an HT on a stop emitting no SP, it is refused in a proof,
/// while the closures of every law outside `GAP_READERS` still check: the
/// three byte laws, `expand_chunked`, and the three coherence laws that do not
/// step a byte. In proof-free units the honest operation expands `\ta` at spacing
/// four to `    a` and the mutant to `a`; both expand `a\tb` to `a   b`.
/// CLAIMED: `expand_stops` fixes at least one SP, so a tab already on a stop
/// moves to the next stop.
/// THE GAP: the mutant rewrites the gap that `tab_step` reads, found by name
/// and text. Accepting the mutant's `expand_stops` closure is breaking.
#[test]
fn zero_at_stop_mutant_leaves_stops_refused() {
    let honest = package_source();
    let mutant = stop_mutant(&honest);
    assert_eq!(
        closure_refusal(&honest, "expand_stops"),
        None,
        "honest stops closure checks"
    );
    closure_refusal(&mutant, "expand_stops").expect("stop mutant leaves expand_stops refused");
    for law in LAWS {
        if !GAP_READERS.contains(&law) {
            assert_eq!(
                closure_refusal(&mutant, law),
                None,
                "{law} does not read the gap"
            );
        }
    }
    assert_rows(
        &computations(&honest),
        &[
            ("unit_on_stop", list(b"    a")),
            ("unit_off_stop", list(b"a   b")),
        ],
    );
    assert_rows(
        &computations(&mutant),
        &[
            ("unit_on_stop", list(b"a")),
            ("unit_off_stop", list(b"a   b")),
        ],
    );
}

/// Source: the package's `Using it` example. Promise class: durable
/// invariant.
/// MEASURED: after the roots load, executing the entry's checked fences
/// succeeds, so the line-restart example kernel-checks.
/// CLAIMED: the documented client reading of `expand_newline` holds.
/// THE GAP: the roots loader records but never executes `ken example`
/// fences; without this test the example is checked only by a manual
/// `ken check`. A stale example is breaking.
#[test]
fn using_it_example_checks() {
    let mut env = loaded();
    env.execute_loaded_entry_checked_fences(MODULE)
        .expect("Expand checked fences execute");
}

/// The pin's input sizes: `k` HT bytes and `2k` HT bytes on one line.
const PIN_K: usize = 200;

/// Rounds of the pin: at least the first, and more only while the ratio is too
/// high, up to the second.
const PIN_ROUNDS: (usize, usize) = (3, 9);

/// The pin's limit on the ratio of the two times.
const PIN_RATIO: f64 = 3.0;

/// The pin's values, elaborated after the package and before any clock
/// starts: `k` and `2k` HT bytes on one line at spacing four.
fn pin_rows() -> String {
    let tabs = |count: usize| "\\t".repeat(count);
    format!(
        "import Data.Text.Expand (expand_list)\n\n\
         const pin_four : Nat = Suc (Suc (Suc (Suc Zero)))\n\n\
         const pin_short : List UInt8 = expand_list False pin_four (bytes_to_list b\"{}\")\n\n\
         const pin_long : List UInt8 = expand_list False pin_four (bytes_to_list b\"{}\")\n",
        tabs(PIN_K),
        tabs(2 * PIN_K)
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
        "{name} evaluates to its expansion"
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
            "expand pin: round {round}, k={PIN_K} {fastest_short:?}, 2k {fastest_long:?}, \
             ratio {ratio:.3}"
        );
        if round == most || (round >= least && ratio < PIN_RATIO) {
            return ratio;
        }
    }
}

/// Source: the frame's AC-2 and §80's cost requirement that a byte step
/// costs constant work apart from emitting bytes. Promise class: durable
/// invariant: any expansion whose per-byte cost does not grow with the column
/// keeps it green.
/// MEASURED: in one process, after the package and the two pin values are
/// loaded and elaborated, every interpreter evaluation of `k = 200` HT bytes on
/// one line at spacing four, and of `2k`, gives `4k` and `8k` SPs, and the
/// fastest of the second takes less than three times the processor time of the
/// fastest of the first. The two are evaluated in turn, three rounds at least and
/// nine at most.
/// CLAIMED: expanding a line of HTs costs time linear in its length, so an
/// HT's cost does not grow with its column. Linear cost gives a ratio near
/// two and the quadratic recount of the stop distance near four.
/// THE GAP: a ratio of processor times at one pair of sizes, not a step count.
/// Machine speed cancels, and waiting for the processor does not count, but other
/// work can still slow a run through the caches and the shared core; more rounds
/// damp that. A cost that grows more slowly than the column, such as
/// logarithmically, stays under three. Load and elaboration happen before either
/// clock starts, so a fixed cost cannot dilute the ratio. A ratio of three or more
/// after nine rounds is breaking.
#[test]
fn expansion_cost_doubles_with_tab_count() {
    let mut env = loaded();
    env.elaborate_file(&pin_rows())
        .expect("the pin values elaborate");
    let ratio = cost_ratio(
        &env,
        &Row::List(vec![b' '; 4 * PIN_K]),
        &Row::List(vec![b' '; 8 * PIN_K]),
    );
    assert!(
        ratio < PIN_RATIO,
        "doubling the HT count multiplied the time by {ratio:.3}, not under {PIN_RATIO}"
    );
}
