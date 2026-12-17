//! Checked clients for `spec/50-stdlib/84-byte-dump.md`, the rows, repeat
//! entries, address numerals and rendering of `Data.Text.ByteDump`.
//!
//! The seed's rendering, row, expansion and digit tables are read from the
//! conformance seed, translated to Ken terms, and evaluated with the
//! interpreter. Structured results are compared as constructor trees with
//! their type arguments dropped, so the comparison is about values, not about
//! how a type argument happens to be represented at run time. The mutation
//! controls derive every mutant from the shipped package source through the
//! parser's declaration spans.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{extract_ken_md, Decl as SourceDecl, ElabEnv, ElabError, NumericLitVal};
use ken_interp::eval::{eval_checked, EvalStore, EvalVal, ListCharIds, NatVal};
use ken_kernel::{Decl, GlobalId, Term};

const MODULE: &str = "Data.Text.ByteDump";
const PACKAGE: &str = include_str!("../../../catalog/packages/Data/Text/ByteDump.ken.md");
const SEED: &str = include_str!("../../../conformance/stdlib/text/seed-byte-dump.md");
const RENDERING_HEADING: &str = "stdlib/text/byte-dump-rendering";
const ROWS_HEADING: &str = "stdlib/text/byte-dump-rows-and-repeats";
const EXPAND_HEADING: &str = "stdlib/text/byte-dump-expand-boundaries";
const DIGITS_HEADING: &str = "stdlib/text/byte-dump-digits";

/// The display suffix `Z` of the seed's rendering notation.
const Z: &[u8] = b" 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n";

/// The public operations and laws of §84.
const PUBLIC_DEFINITIONS: [&str; 14] = [
    "dump_rows",
    "dump_end",
    "dump_entries",
    "dump_expand",
    "byte_hex",
    "dump_address_digits",
    "dump_read_address",
    "byte_dump_list",
    "byte_dump",
    "dump_rows_concat",
    "dump_verbose_shape",
    "squeeze_expand",
    "squeeze_canonical",
    "address_roundtrip",
];

/// The public data types of §84.
const PUBLIC_TYPES: [&str; 3] = ["DumpRow", "DumpEntry", "DumpRadix"];

/// The roots the proof-free mutation units keep: the public operations, and
/// the private finisher, glyphs, increment and constants the counter-state
/// rows name.
const OPERATIONS: [&str; 13] = [
    "dump_rows",
    "dump_end",
    "dump_entries",
    "dump_expand",
    "byte_hex",
    "dump_address_digits",
    "dump_read_address",
    "byte_dump",
    "dump_finish",
    "dump_glyphs",
    "dump_increment",
    "dump_width",
    "dump_eight",
];

/// The amended address-growth rows: the finisher on the counter state just
/// below each radix's width growth, and on its increment, drawn by the
/// shared glyphs; and companion rows through `dump_address_digits` on real
/// offsets. The states are little-endian, as the counter holds them.
const GROWTH_ROWS: [(&str, &str, &[u8]); 8] = [
    (
        "growth_octal_top",
        "dump_glyphs (dump_finish DumpOctal growth_octal_state)",
        b"7777777",
    ),
    (
        "growth_octal_next",
        "dump_glyphs (dump_finish DumpOctal (dump_increment dump_eight growth_octal_state))",
        b"10000000",
    ),
    (
        "growth_hex_top",
        "dump_glyphs (dump_finish DumpHexadecimal growth_hex_state)",
        b"ffffff",
    ),
    (
        "growth_hex_next",
        "dump_glyphs (dump_finish DumpHexadecimal (dump_increment dump_width growth_hex_state))",
        b"1000000",
    ),
    (
        "growth_octal_63",
        "dump_glyphs (dump_address_digits DumpOctal NAT63)",
        b"0000077",
    ),
    (
        "growth_octal_64",
        "dump_glyphs (dump_address_digits DumpOctal NAT64)",
        b"0000100",
    ),
    (
        "growth_hex_255",
        "dump_glyphs (dump_address_digits DumpHexadecimal NAT255)",
        b"0000ff",
    ),
    (
        "growth_hex_256",
        "dump_glyphs (dump_address_digits DumpHexadecimal NAT256)",
        b"000100",
    ),
];

/// Five clients, one per §84.3 law. Each type restates the law statement
/// over the package's §3 vocabulary and is closed by the owned law, so each
/// client checks only if the law's type is the stated one up to conversion.
const LAW_CLIENTS: &str = r#"
theorem client_rows (xs : List UInt8)
    : And
        (Equal (List UInt8)
          (list_concat UInt8 (map DumpRow (List UInt8) dump_payload (dump_rows xs)))
          xs)
        (dump_widths (dump_rows xs)) =
  dump_rows_concat xs

theorem client_verbose (xs : List UInt8)
    : And
        (dump_offsets_from Zero (dump_rows xs))
        (And
          (Equal (List DumpEntry)
            (dump_entries True xs)
            (map DumpRow DumpEntry DumpData (dump_rows xs)))
          (Equal Nat (dump_end xs) (length UInt8 xs))) =
  dump_verbose_shape xs

theorem client_expand (xs : List UInt8)
    : Equal (Option (List DumpRow))
        (dump_expand (dump_entries False xs))
        (Some (List DumpRow) (dump_rows xs)) =
  squeeze_expand xs

theorem client_canonical (xs : List UInt8) : dump_canonical (dump_entries False xs) =
  squeeze_canonical xs

theorem client_address (radix : DumpRadix) (offset : Nat)
    : Equal (Option Nat)
        (dump_read_address radix (dump_address_digits radix offset))
        (Some Nat offset) =
  address_roundtrip radix offset
"#;

/// The squeeze's first-row arm, and the twin that suppresses any full payload
/// seen earlier in the dump.
const SQUEEZE_LAST: &str =
    "Cons row rest ↦ Cons DumpEntry (DumpData row) (dump_after row Zero rest)";
const SQUEEZE_ANY: &str = "Cons row rest ↦
      Cons DumpEntry (DumpData row) (dump_seen_after (Cons (List UInt8) (dump_payload row) (Nil (List UInt8))) Zero rest)";
const SEEN_ANYWHERE: &str = r#"
fn dump_seen (seen : List (List UInt8)) (payload : List UInt8) : Bool =
  match seen {
    Nil ↦ False;
    Cons earlier rest ↦
      match list_eq UInt8 uint8_deceq_eq earlier payload {
        True ↦ dump_full_length (length UInt8 payload);
        False ↦ dump_seen rest payload
      }
  }

fn dump_seen_after (seen : List (List UInt8)) (omitted : Nat) (rows : List DumpRow) : List DumpEntry =
  match rows {
    Nil ↦ dump_marker omitted (Nil DumpEntry);
    Cons row rest ↦
      match dump_seen seen (dump_payload row) {
        True ↦ dump_seen_after seen (Suc omitted) rest;
        False ↦
          dump_marker
            omitted
            (Cons DumpEntry (DumpData row) (dump_seen_after (Cons (List UInt8) (dump_payload row) seen) Zero rest))
      }
  }
"#;

/// The squeeze's comparison, and the twin that reads a row equal to a prefix
/// of the kept row as a repeat.
const SAME_PAYLOAD: &str =
    "(list_eq UInt8 uint8_deceq_eq (dump_payload previous) (dump_payload row))";
const PREFIX_PAYLOAD: &str = "(dump_prefix_of (dump_payload row) (dump_payload previous))";
const PREFIX_OF: &str = r#"
fn dump_prefix_of (short : List UInt8) (long : List UInt8) : Bool =
  match short {
    Nil ↦ True;
    Cons x xs ↦
      match long {
        Nil ↦ False;
        Cons y ys ↦
          match uint8_deceq_eq x y {
            True ↦ dump_prefix_of xs ys;
            False ↦ False
          }
      }
  }
"#;

/// The next row's offset in `dump_fill`, and the twin that stores the row
/// number.
const NEXT_OFFSET: &str = "(dump_fill (add offset dump_width) dump_last_slot (Nil UInt8) rest)";
const NEXT_NUMBER: &str = "(dump_fill (Suc offset) dump_last_slot (Nil UInt8) rest)";

/// The non-verbose arm of `dump_entries`, and the twin that uses the verbose
/// entries.
const SQUEEZED: &str = "False ↦ dump_squeeze (dump_rows xs)";
const IDENTITY: &str = "False ↦ map DumpRow DumpEntry DumpData (dump_rows xs)";

/// The finisher's body, and the twin that truncates to the minimum width.
const FINISH_BODY: &str = "reverse Nat (dump_pad (dump_min_width radix) acc)";
const FINISH_TRUNCATED: &str =
    "reverse Nat (dump_take (dump_min_width radix) (dump_pad (dump_min_width radix) acc))";
const TAKE: &str = r#"
fn dump_take (n : Nat) (digits : List Nat) : List Nat =
  match n {
    Zero ↦ Nil Nat;
    Suc m ↦
      match digits {
        Nil ↦ Nil Nat;
        Cons digit rest ↦ Cons Nat digit (dump_take m rest)
      }
  }
"#;

/// The carry arm of `dump_bump`, and the twin that drops a carry out of the
/// most significant digit.
const CARRY: &str = "False ↦ Cons Nat Zero (dump_increment base rest)";
const CARRY_DROPPED: &str = "False ↦ Cons Nat Zero (dump_carry base rest)";
const DROP_CARRY: &str = r#"
fn dump_carry (base : Nat) (rest : List Nat) : List Nat =
  match rest {
    Nil ↦ Nil Nat;
    Cons _ _ ↦ dump_increment base rest
  }
"#;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
}

/// The modules `ByteDump` imports, loaded first so that the trust comparison
/// isolates what `ByteDump` itself adds.
fn providers() -> ElabEnv {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Logic.Compare",
        "Core.Logic.Conjunction",
        "Core.Logic.Transport",
        "Data.Collections.Derived",
        "Data.Collections.List",
        "Data.Numeric.Nat.Arithmetic",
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
        .expect("ByteDump roots-loads");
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

/// A run-time value as a constructor tree: each constructor by the last
/// segment of its name, with its type arguments dropped, and each Nat and
/// Int as a number.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Tree {
    Node(String, Vec<Tree>),
    Number(i128),
    Bytes(Vec<u8>),
}

fn tree(names: &BTreeMap<GlobalId, String>, value: &EvalVal) -> Option<Tree> {
    match value {
        EvalVal::Nat(NatVal::Small(n)) => Some(Tree::Number(i128::from(*n))),
        EvalVal::Nat(other) => panic!("Nat {other:?} fits in u64"),
        EvalVal::Int(n) => Some(Tree::Number(i128::from(*n))),
        EvalVal::Bool(b) => Some(Tree::Node(b.to_string(), Vec::new())),
        EvalVal::Bytes(bytes) => Some(Tree::Bytes(bytes.clone())),
        EvalVal::Ctor { id, args } => {
            let name = names
                .get(id)
                .unwrap_or_else(|| panic!("constructor {id:?} has a name"));
            let name = name.rsplit('.').next().expect("name segment").to_owned();
            let children: Vec<Tree> = args.iter().filter_map(|arg| tree(names, arg)).collect();
            Some(match (name.as_str(), children.as_slice()) {
                ("Zero", []) => Tree::Number(0),
                ("Suc", [Tree::Number(n)]) => Tree::Number(n + 1),
                _ => Tree::Node(name, children),
            })
        }
        _ => None,
    }
}

fn names(env: &ElabEnv) -> BTreeMap<GlobalId, String> {
    let mut names: BTreeMap<GlobalId, String> = env
        .globals
        .iter()
        .map(|(name, id)| (*id, name.clone()))
        .collect();
    names.insert(env.prelude_env.nil_id, "Nil".to_owned());
    names.insert(env.prelude_env.cons_id, "Cons".to_owned());
    names
}

/// Evaluate each `(actual, expected)` pair of constants and report every
/// disagreement at once.
fn assert_pairs(env: &ElabEnv, pairs: &[(String, String)]) {
    let names = names(env);
    let mut store = make_store(env);
    let mut mismatches = Vec::new();
    for (actual, expected) in pairs {
        let got = tree(&names, &evaluate(env, &mut store, actual)).expect("a data value");
        let want = tree(&names, &evaluate(env, &mut store, expected)).expect("a data value");
        if got != want {
            mismatches.push(format!("{actual}: {got:?}\n  expected {want:?}"));
        }
    }
    assert!(
        mismatches.is_empty(),
        "rows disagree:\n{}",
        mismatches.join("\n")
    );
}

fn value_of(env: &ElabEnv, name: &str) -> Tree {
    let mut store = make_store(env);
    tree(&names(env), &evaluate(env, &mut store, name)).expect("a data value")
}

/// Evaluate each Bytes-valued constant and compare it with its bytes.
fn assert_bytes(env: &ElabEnv, rows: &[(&str, &[u8])]) {
    let mut mismatches = Vec::new();
    for (name, expected) in rows {
        match value_of(env, name) {
            Tree::Bytes(actual) if actual == *expected => {}
            other => mismatches.push(format!(
                "{name}: {other:?}, expected {:?}",
                String::from_utf8_lossy(expected)
            )),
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
        .expect("ByteDump fences extract")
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

/// The operations of `source` with no proof at all, plus `rows`. A mutant
/// operation reaches the rows here even though the package proofs that
/// mention it are refused.
fn computations(source: &str, rows: &str) -> ElabEnv {
    let operations = closure(source, &OPERATIONS);
    assert!(
        !operations.contains("theorem "),
        "the computation unit carries no proof"
    );
    strict_unit(&format!("{operations}\n{rows}")).expect("operations and rows elaborate")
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

/// Whether `cells` form a GFM delimiter row: dashes, each optionally
/// colon-aligned.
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
/// there to the table's end is a data row whose ID is one of `prefixes`
/// followed by two or more digits, and no line outside the table carries a
/// pipe. Nothing is skipped.
fn table_rows(heading: &str, prefixes: &[char], arity: usize) -> Vec<(String, Vec<String>)> {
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
        let mut chars = id.chars();
        let prefix = chars.next().unwrap_or(' ');
        let digits = chars.as_str();
        assert!(
            prefixes.contains(&prefix)
                && digits.len() >= 2
                && digits.chars().all(|c| c.is_ascii_digit()),
            "{heading}: row ID {id:?} is one of {prefixes:?} and digits"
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

/// The table holds at least the IDs `prefix` `first` to `last` that the
/// frame names. Rows the seed adds, or a new row order, still reach
/// evaluation.
fn assert_holds_rows(table: &[(String, Vec<String>)], prefix: char, first: usize, last: usize) {
    for n in first..=last {
        let id = format!("{prefix}{n:02}");
        assert!(
            table.iter().any(|(row, _)| *row == id),
            "the table holds {id}"
        );
    }
}

/// The code spans of a cell, each with the plain text that follows it up to
/// the next `;` separator. Text before the first span, or a span that does
/// not close, is refused.
fn cell_parts(id: &str, cell: &str) -> Vec<(String, String)> {
    let mut parts = Vec::new();
    let mut rest = cell.trim();
    loop {
        let Some(open) = rest.strip_prefix('`') else {
            panic!("{id}: cell part {rest:?} starts with a code span");
        };
        let close = open
            .find('`')
            .unwrap_or_else(|| panic!("{id}: code span in {cell:?} closes"));
        let code = open[..close].to_owned();
        let after = &open[close + 1..];
        let (text, next) = match after.find("; `") {
            Some(at) => (&after[..at], Some(&after[at + 2..])),
            None => (after, None),
        };
        parts.push((code, text.trim().to_owned()));
        match next {
            Some(next) => rest = next,
            None => return parts,
        }
    }
}

/// A cell part that must be a code span alone, or one followed only by a
/// parenthetical remark.
fn plain_part(id: &str, part: &(String, String), remark_allowed: bool) -> String {
    let (code, text) = part;
    let remark = remark_allowed && text.starts_with('(') && text.ends_with(')');
    assert!(
        text.is_empty() || remark,
        "{id}: unexpected text {text:?} after `{code}`"
    );
    code.clone()
}

/// A token of the seed's value and call notation.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Token {
    Word(String),
    Number(u64),
    Literal(Vec<u8>),
    Punct(char),
}

fn tokens(id: &str, text: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        if c.is_whitespace() {
            at += 1;
        } else if "[](),+".contains(c) {
            out.push(Token::Punct(c));
            at += 1;
        } else if c == 'b' && chars.get(at + 1) == Some(&'"') {
            let (bytes, next) = byte_literal(id, &chars, at + 2);
            out.push(Token::Literal(bytes));
            at = next;
        } else if c.is_ascii_digit() {
            let start = at;
            while at < chars.len() && chars[at].is_ascii_alphanumeric() {
                at += 1;
            }
            let word: String = chars[start..at].iter().collect();
            let value = match word.strip_prefix("0x") {
                Some(hex) => u64::from_str_radix(hex, 16),
                None => word.parse(),
            }
            .unwrap_or_else(|_| panic!("{id}: number {word:?}"));
            out.push(Token::Number(value));
        } else if c.is_ascii_alphabetic() || c == '_' {
            let start = at;
            while at < chars.len() && (chars[at].is_ascii_alphanumeric() || chars[at] == '_') {
                at += 1;
            }
            out.push(Token::Word(chars[start..at].iter().collect()));
        } else {
            panic!("{id}: unexpected character {c:?} in {text:?}");
        }
    }
    out
}

/// The bytes of a byte literal whose body starts at `at`, and the index after
/// its closing quote. An unknown escape is refused.
fn byte_literal(id: &str, chars: &[char], mut at: usize) -> (Vec<u8>, usize) {
    let mut bytes = Vec::new();
    loop {
        let c = *chars
            .get(at)
            .unwrap_or_else(|| panic!("{id}: byte literal closes"));
        at += 1;
        match c {
            '"' => return (bytes, at),
            '\\' => {
                let escape = chars.get(at).copied();
                at += 1;
                match escape {
                    Some('x') => {
                        let hex: String = chars[at..at + 2].iter().collect();
                        bytes.push(
                            u8::from_str_radix(&hex, 16)
                                .unwrap_or_else(|_| panic!("{id}: escape \\x{hex}")),
                        );
                        at += 2;
                    }
                    Some('n') => bytes.push(b'\n'),
                    Some('\\') => bytes.push(b'\\'),
                    Some('"') => bytes.push(b'"'),
                    other => panic!("{id}: unknown escape {other:?}"),
                }
            }
            c if c.is_ascii() && !c.is_ascii_control() => bytes.push(c as u8),
            other => panic!("{id}: byte literal character {other:?}"),
        }
    }
}

/// A cursor over the tokens of one code span.
struct Reader<'t> {
    id: String,
    tokens: &'t [Token],
    at: usize,
}

impl<'t> Reader<'t> {
    fn new(id: &str, tokens: &'t [Token]) -> Self {
        Reader {
            id: id.to_owned(),
            tokens,
            at: 0,
        }
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    fn next(&mut self) -> Token {
        let token = self
            .tokens
            .get(self.at)
            .cloned()
            .unwrap_or_else(|| panic!("{}: notation ends early", self.id));
        self.at += 1;
        token
    }

    fn punct(&mut self, c: char) {
        let token = self.next();
        assert_eq!(token, Token::Punct(c), "{}: expected {c:?}", self.id);
    }

    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(&Token::Punct(c)) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn word(&mut self) -> String {
        match self.next() {
            Token::Word(word) => word,
            other => panic!("{}: expected a word, got {other:?}", self.id),
        }
    }

    fn number(&mut self) -> u64 {
        match self.next() {
            Token::Number(n) => n,
            other => panic!("{}: expected a number, got {other:?}", self.id),
        }
    }

    fn done(&self) {
        assert_eq!(self.at, self.tokens.len(), "{}: trailing notation", self.id);
    }

    /// A byte string: terms joined by `+`. A term is `zero(N)`, `A`, `B`,
    /// `C`, `Z` when `display` allows it, a byte literal, or a parenthesized
    /// byte string.
    fn bytes(&mut self, display: bool) -> Vec<u8> {
        let mut out = self.byte_term(display);
        while self.eat('+') {
            out.extend(self.byte_term(display));
        }
        out
    }

    fn byte_term(&mut self, display: bool) -> Vec<u8> {
        match self.next() {
            Token::Literal(bytes) => bytes,
            Token::Punct('(') => {
                let inner = self.bytes(display);
                self.punct(')');
                inner
            }
            Token::Word(word) => match word.as_str() {
                "zero" => {
                    self.punct('(');
                    let n = self.number();
                    self.punct(')');
                    vec![0; usize::try_from(n).expect("small count")]
                }
                "A" => vec![0; 16],
                "B" => vec![0xff; 16],
                "C" => {
                    let mut c = vec![b'A'];
                    c.extend([0; 15]);
                    c
                }
                "Z" if display => Z.to_vec(),
                other => panic!("{}: unknown byte term {other:?}", self.id),
            },
            other => panic!("{}: unexpected {other:?} in a byte string", self.id),
        }
    }

    fn list<F: FnMut(&mut Self) -> String>(&mut self, ty: &str, mut item: F) -> String {
        self.punct('[');
        let mut items = Vec::new();
        if !self.eat(']') {
            loop {
                items.push(item(self));
                if self.eat(']') {
                    break;
                }
                self.punct(',');
            }
        }
        let mut out = format!("(Nil {ty})");
        for item in items.iter().rev() {
            out = format!("(Cons {ty} {item} {out})");
        }
        out
    }

    /// `row(i,p)` as a Ken `DumpRow`.
    fn row(&mut self) -> String {
        let word = self.word();
        assert_eq!(word, "row", "{}: expected row(...)", self.id);
        self.row_args()
    }

    fn row_args(&mut self) -> String {
        self.punct('(');
        let offset = self.number();
        self.punct(',');
        let payload = self.bytes(false);
        self.punct(')');
        format!(
            "(MkDumpRow {} (bytes_to_list {}))",
            ken_nat(offset),
            ken_bytes(&payload)
        )
    }

    /// `data(i,p)` or `rep(k)` as a Ken `DumpEntry`.
    fn entry(&mut self) -> String {
        match self.word().as_str() {
            "data" => format!("(DumpData {})", self.row_args()),
            "rep" => {
                self.punct('(');
                let more = self.number();
                self.punct(')');
                format!("(DumpRepeat {})", ken_nat(more))
            }
            other => panic!("{}: unknown entry {other:?}", self.id),
        }
    }

    /// A value of the result type `ty` as a Ken term.
    fn value(&mut self, ty: Ty) -> String {
        match ty {
            Ty::Rows => self.list("DumpRow", Reader::row),
            Ty::Entries => self.list("DumpEntry", Reader::entry),
            Ty::Nat => ken_nat(self.number()),
            Ty::Digits => self.list("Nat", |reader| ken_nat(reader.number())),
            Ty::Bytes => ken_bytes(&self.bytes(false)),
            Ty::MaybeRows | Ty::MaybeNat => {
                let (inner, inner_ty) = match ty {
                    Ty::MaybeRows => (Ty::Rows, "(List DumpRow)"),
                    _ => (Ty::Nat, "Nat"),
                };
                match self.word().as_str() {
                    "None" => format!("(None {inner_ty})"),
                    "Some" => format!("(Some {inner_ty} {})", self.value(inner)),
                    other => panic!("{}: expected Some or None, got {other:?}", self.id),
                }
            }
        }
    }
}

/// The result types of the seed's calls.
#[derive(Clone, Copy, Debug)]
enum Ty {
    Rows,
    Entries,
    MaybeRows,
    Nat,
    Digits,
    MaybeNat,
    Bytes,
}

impl Ty {
    fn ken(self) -> &'static str {
        match self {
            Ty::Rows => "List DumpRow",
            Ty::Entries => "List DumpEntry",
            Ty::MaybeRows => "Option (List DumpRow)",
            Ty::Nat => "Nat",
            Ty::Digits => "List Nat",
            Ty::MaybeNat => "Option Nat",
            Ty::Bytes => "Bytes",
        }
    }
}

/// One parsed call: its Ken term, result type, and byte input if any.
struct Call {
    term: String,
    ty: Ty,
    input: Option<Vec<u8>>,
}

fn radix(reader: &mut Reader) -> &'static str {
    match reader.word().as_str() {
        "o" => "DumpOctal",
        "x" => "DumpHexadecimal",
        other => panic!("{}: radix {other:?}", reader.id),
    }
}

/// A call of the rows or digits tables. `dump_end` with the text `of that
/// input` and no operand takes the previous call's input.
fn call(id: &str, part: &(String, String), previous: Option<&Vec<u8>>) -> Call {
    let (code, text) = part;
    let tokens = tokens(id, code);
    let mut reader = Reader::new(id, &tokens);
    let name = reader.word();
    if name == "dump_end" && reader.peek().is_none() {
        assert_eq!(text, "of that input", "{id}: bare dump_end names its input");
        let input = previous
            .unwrap_or_else(|| panic!("{id}: a previous input"))
            .clone();
        return Call {
            term: format!("dump_end (bytes_to_list {})", ken_bytes(&input)),
            ty: Ty::Nat,
            input: Some(input),
        };
    }
    assert!(text.is_empty(), "{id}: unexpected text {text:?}");
    let call = match name.as_str() {
        "dump_rows" | "dump_end" => {
            let input = reader.bytes(false);
            Call {
                term: format!("{name} (bytes_to_list {})", ken_bytes(&input)),
                ty: if name == "dump_rows" {
                    Ty::Rows
                } else {
                    Ty::Nat
                },
                input: Some(input),
            }
        }
        "dump_entries" => {
            let verbose = reader.word();
            assert!(
                verbose == "True" || verbose == "False",
                "{id}: verbose flag"
            );
            let input = reader.bytes(false);
            Call {
                term: format!(
                    "dump_entries {verbose} (bytes_to_list {})",
                    ken_bytes(&input)
                ),
                ty: Ty::Entries,
                input: Some(input),
            }
        }
        "byte_hex" => {
            let byte = reader.number();
            assert!(byte <= 0xff, "{id}: a byte");
            Call {
                term: format!("list_to_bytes (byte_hex ({byte} : UInt8))"),
                ty: Ty::Bytes,
                input: None,
            }
        }
        "dump_address_digits" => {
            let radix = radix(&mut reader);
            let offset = reader.number();
            Call {
                term: format!("dump_address_digits {radix} {}", ken_nat(offset)),
                ty: Ty::Digits,
                input: None,
            }
        }
        "dump_read_address" => {
            let radix = radix(&mut reader);
            let digits = reader.value(Ty::Digits);
            Call {
                term: format!("dump_read_address {radix} {digits}"),
                ty: Ty::MaybeNat,
                input: None,
            }
        }
        other => panic!("{id}: unknown call {other:?}"),
    };
    reader.done();
    call
}

fn expected(id: &str, code: &str, ty: Ty) -> String {
    let tokens = tokens(id, code);
    let mut reader = Reader::new(id, &tokens);
    let value = reader.value(ty);
    reader.done();
    value
}

/// A Nat as a Ken term: unary below sixteen, and otherwise in base sixteen
/// through `add` and `mul`, so that no term nests deeply.
fn ken_nat(n: u64) -> String {
    if n < 16 {
        let mut out = String::from("Zero");
        for _ in 0..n {
            out = format!("(Suc {out})");
        }
        out
    } else {
        let sixteen = ken_nat(15);
        format!(
            "(add (mul {} (Suc {sixteen})) {})",
            ken_nat(n / 16),
            ken_nat(n % 16)
        )
    }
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

const IMPORT: &str = "import Data.Text.ByteDump
  (DumpRow, MkDumpRow, DumpEntry, DumpData, DumpRepeat, DumpRadix, DumpOctal, DumpHexadecimal,
   dump_rows, dump_end, dump_entries, dump_expand, byte_hex, dump_address_digits,
   dump_read_address, byte_dump_list, byte_dump)

import Data.Numeric.Nat.Arithmetic (add, mul)
";

/// Elaborate `source` after the package and compare each pair.
fn assert_loaded_pairs(source: &str, pairs: &[(String, String)]) {
    let mut env = loaded();
    env.elaborate_file(&format!("{IMPORT}{source}"))
        .expect("the seed rows elaborate");
    assert_pairs(&env, pairs);
}

/// Source: §84 §1–§3 and the frame's AC-4. Promise class: durable invariant.
/// MEASURED: loading ByteDump after its import closure leaves the
/// `trusted_base()` identity set equal; every declaration the module owns is
/// Transparent or Inductive; each public operation and law is an owned
/// Transparent declaration, and each public type an owned Inductive one.
/// CLAIMED: the operations and the five laws are checked definitions that
/// add no trusted identity and no `Axiom`; `byte_hex` uses only prelude
/// operations already in the identity set.
/// THE GAP: inherited provider trust is not fixed here, and neither is a
/// declaration count. A new trusted identity, an owned Opaque or Primitive
/// declaration, or a missing public name is breaking.
#[test]
fn exact_trust_and_owned_public_api() {
    let mut env = providers();
    let before = env.env.trusted_base().into_iter().collect::<BTreeSet<_>>();
    assert!(!before.is_empty(), "providers inherit a nonempty trust set");
    let loaded = env
        .elaborate_module_from_roots(&[root()], MODULE)
        .expect("ByteDump roots-loads");
    let after = env.env.trusted_base().into_iter().collect::<BTreeSet<_>>();
    eprintln!(
        "ByteDump trusted GlobalIds: {} -> {}; owned declarations: {}",
        before.len(),
        after.len(),
        loaded.len()
    );
    assert_eq!(before, after, "ByteDump adds no trusted GlobalIds");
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
        assert!(loaded.contains(&id), "ByteDump owns {name}");
        assert!(
            matches!(env.env.lookup(id), Some(Decl::Transparent { .. })),
            "{name} is a checked Transparent declaration"
        );
    }
    for name in PUBLIC_TYPES {
        let id = owned(&env, name);
        assert!(loaded.contains(&id), "ByteDump owns {name}");
        assert!(
            matches!(env.env.lookup(id), Some(Decl::Inductive(_))),
            "{name} is an Inductive declaration"
        );
    }
}

/// Source: §84.3 and the frame's AC-1. Promise class: durable invariant.
/// MEASURED: five clients whose types restate the §84.3 law statements over
/// the package's §3 vocabulary elaborate after the package source in one
/// Strict unit, and each body cites the owned law Const.
/// CLAIMED: each law is kernel-checked at its stated type and binder order.
/// THE GAP: the vocabulary is the package's own, so this pins the statements,
/// not the vocabulary's definitions, which are §3's verbatim; the rows and
/// mutation controls pin the operations. A changed premise, binder order or
/// result type is breaking.
#[test]
fn laws_check_at_stated_types() {
    let source = package_source();
    let env = strict_unit(&format!("{source}\n{LAW_CLIENTS}"))
        .expect("package and law clients elaborate");
    for (client, law) in [
        ("client_rows", "dump_rows_concat"),
        ("client_verbose", "dump_verbose_shape"),
        ("client_expand", "squeeze_expand"),
        ("client_canonical", "squeeze_canonical"),
        ("client_address", "address_roundtrip"),
    ] {
        cites(&env, client, env.globals[law], law);
    }
}

/// Source: §84.2 and §84.4, the seed case `stdlib/text/byte-dump-rendering`,
/// and the frame's AC-2. Promise class: normative compatibility vector: each
/// expected byte string is the reference rendering of its input.
/// MEASURED: the seed's rendering table holds rows R01 to R18, each ID once;
/// added rows are evaluated too. Every data row must parse: its address is
/// `o`, `x` or `n`, its flag `True` or `False`, and its input and expected
/// cells one code span each in the seed's byte notation. For each row,
/// `byte_dump` of the input and `list_to_bytes` of `byte_dump_list` over the
/// input's byte list, evaluated by the interpreter, both equal the expected
/// bytes.
/// CLAIMED: the renderer agrees with the reference on empty input, row
/// boundaries, short last rows, the repeat marker, verbose mode, the end
/// address and address omission, in both radixes.
/// THE GAP: finite rows below the width growth; the growth rows below cover
/// the numeral at that boundary. A row that differs from the seed, a missing
/// named row, or a table that no longer selects is breaking.
#[test]
fn rendering_rows_evaluate() {
    let table = table_rows(RENDERING_HEADING, &['R'], 5);
    assert_holds_rows(&table, 'R', 1, 18);
    let mut source = String::new();
    let mut rows: Vec<(String, Vec<u8>)> = Vec::new();
    for (id, cells) in &table {
        let [address, verbose, input, output] = cells.as_slice() else {
            panic!("{id}: address, flag, input and expected");
        };
        let address = match address.as_str() {
            "o" => "(Some DumpRadix DumpOctal)",
            "x" => "(Some DumpRadix DumpHexadecimal)",
            "n" => "(None DumpRadix)",
            other => panic!("{id}: address {other:?}"),
        };
        assert!(
            verbose == "True" || verbose == "False",
            "{id}: flag {verbose:?}"
        );
        let [input]: [(String, String); 1] =
            cell_parts(id, input).try_into().expect("one input span");
        let [output]: [(String, String); 1] =
            cell_parts(id, output).try_into().expect("one output span");
        let read = |part: &(String, String), display: bool| {
            let code = plain_part(id, part, false);
            let tokens = tokens(id, &code);
            let mut reader = Reader::new(id, &tokens);
            let bytes = reader.bytes(display);
            reader.done();
            bytes
        };
        let input = ken_bytes(&read(&input, false));
        let output = read(&output, true);
        let row = id.to_lowercase();
        source.push_str(&format!(
            "\nconst {row}_bytes : Bytes = byte_dump {address} {verbose} {input}\n\nconst {row}_list : Bytes = list_to_bytes (byte_dump_list {address} {verbose} (bytes_to_list {input}))\n"
        ));
        rows.push((format!("{row}_bytes"), output.clone()));
        rows.push((format!("{row}_list"), output));
    }
    let mut env = loaded();
    env.elaborate_file(&format!("{IMPORT}{source}"))
        .expect("the rendering rows elaborate");
    let rows: Vec<(&str, &[u8])> = rows
        .iter()
        .map(|(name, bytes)| (name.as_str(), bytes.as_slice()))
        .collect();
    assert_bytes(&env, &rows);
}

/// Source: §84.1 and §84.3 L1–L4, the seed case
/// `stdlib/text/byte-dump-rows-and-repeats`, and the frame's AC-2. Promise
/// class: normative compatibility vector: each expected value is §84's
/// structured result for its input.
/// MEASURED: the table holds P01 to P05, S00 to S05 and V01 to V02, each ID
/// once; added rows are evaluated too. Each call and expected value is read
/// from the seed's notation, and every part of a cell must parse. Each call,
/// evaluated after the package, equals its expected value as a constructor
/// tree. For each S row, `dump_expand` of the actual entries and of the
/// expected entries both equal `Some` of the input's `dump_rows`.
/// CLAIMED: rows are cut at sixteen bytes from offset zero with a short last
/// row, the end is the input length, a repeat's count is one less than the
/// rows it omits, and verbose entries are the rows in order.
/// THE GAP: finite rows; the kernel checks the laws in the package. A value
/// that differs from the seed or a missing named row is breaking.
#[test]
fn rows_and_repeats_evaluate() {
    let table = table_rows(ROWS_HEADING, &['P', 'S', 'V'], 3);
    assert_holds_rows(&table, 'P', 1, 5);
    assert_holds_rows(&table, 'S', 0, 5);
    assert_holds_rows(&table, 'V', 1, 2);
    let mut source = String::new();
    let mut pairs = Vec::new();
    for (id, cells) in &table {
        let [calls, values] = cells.as_slice() else {
            panic!("{id}: call and expected");
        };
        let calls = cell_parts(id, calls);
        let values = cell_parts(id, values);
        assert_eq!(calls.len(), values.len(), "{id}: one value per call");
        let mut previous: Option<Vec<u8>> = None;
        for (n, (part, value)) in calls.iter().zip(&values).enumerate() {
            let call = call(id, part, previous.as_ref());
            let value = expected(id, &plain_part(id, value, false), call.ty);
            let name = format!("{}_{n}", id.to_lowercase());
            let ty = call.ty.ken();
            source.push_str(&format!(
                "\nconst {name} : {ty} = {}\n\nconst {name}_expected : {ty} = {value}\n",
                call.term
            ));
            pairs.push((name.clone(), format!("{name}_expected")));
            if id.starts_with('S') {
                let input = ken_bytes(call.input.as_ref().expect("an input"));
                source.push_str(&format!(
                    "\nconst {name}_expanded : Option (List DumpRow) = dump_expand {name}\n\nconst {name}_expanded_expected : Option (List DumpRow) = dump_expand {name}_expected\n\nconst {name}_rows : Option (List DumpRow) = Some (List DumpRow) (dump_rows (bytes_to_list {input}))\n"
                ));
                pairs.push((format!("{name}_expanded"), format!("{name}_rows")));
                pairs.push((format!("{name}_expanded_expected"), format!("{name}_rows")));
            }
            previous = call.input;
        }
    }
    assert_loaded_pairs(&source, &pairs);
}

/// Source: §84.1 and §84.3 L3–L4, the seed case
/// `stdlib/text/byte-dump-expand-boundaries`, and the frame's AC-2. Promise
/// class: normative compatibility vector.
/// MEASURED: the table holds E01 to E09, each ID once; added rows are
/// evaluated too. `dump_expand` of each entry list, evaluated after the
/// package, equals the expected `Option` value as a constructor tree; an
/// expected cell may carry one parenthetical remark after its span.
/// CLAIMED: a repeat needs an immediately preceding data row of exactly
/// sixteen bytes, copies advance from that row's offset, and expansion does
/// not test canonicality.
/// THE GAP: finite rows. A value that differs from the seed or a missing
/// named row is breaking.
#[test]
fn expand_boundaries_evaluate() {
    let table = table_rows(EXPAND_HEADING, &['E'], 3);
    assert_holds_rows(&table, 'E', 1, 9);
    let mut source = String::new();
    let mut pairs = Vec::new();
    for (id, cells) in &table {
        let [entries, value] = cells.as_slice() else {
            panic!("{id}: entries and expected");
        };
        let [entries]: [(String, String); 1] =
            cell_parts(id, entries).try_into().expect("one entry span");
        let [value]: [(String, String); 1] =
            cell_parts(id, value).try_into().expect("one value span");
        let entries = expected(id, &plain_part(id, &entries, false), Ty::Entries);
        let value = expected(id, &plain_part(id, &value, true), Ty::MaybeRows);
        let name = id.to_lowercase();
        source.push_str(&format!(
            "\nconst {name} : Option (List DumpRow) = dump_expand {entries}\n\nconst {name}_expected : Option (List DumpRow) = {value}\n"
        ));
        pairs.push((name.clone(), format!("{name}_expected")));
    }
    assert_loaded_pairs(&source, &pairs);
}

/// Source: §84.2 and §84.3 L5, the seed case `stdlib/text/byte-dump-digits`,
/// and the frame's AC-2 as amended. Promise class: normative compatibility
/// vector.
/// MEASURED: the table holds D01 to D09, each ID once; added rows are
/// evaluated too, except D04 and D05, whose offsets 2097151 to 16777216 the
/// amendment replaces with the counter-state rows of
/// `address_growth_on_counter_states`. Each call, evaluated after the
/// package, equals its expected value as a constructor tree, and
/// `dump_read_address` of every address-digit result gives `Some` of the
/// offset.
/// CLAIMED: `byte_hex` writes two lowercase digits, numerals have the minimum
/// width, and reading refuses the empty list and an out-of-range digit.
/// THE GAP: finite rows; `address_roundtrip` is the law. A value that
/// differs from the seed or a missing named row is breaking.
#[test]
fn digit_rows_evaluate() {
    let table = table_rows(DIGITS_HEADING, &['D'], 3);
    assert_holds_rows(&table, 'D', 1, 9);
    let mut source = String::new();
    let mut pairs = Vec::new();
    for (id, cells) in &table {
        if id == "D04" || id == "D05" {
            continue;
        }
        let [calls, values] = cells.as_slice() else {
            panic!("{id}: call and expected");
        };
        let calls = cell_parts(id, calls);
        let values = cell_parts(id, values);
        assert_eq!(calls.len(), values.len(), "{id}: one value per call");
        for (n, (part, value)) in calls.iter().zip(&values).enumerate() {
            let call = call(id, part, None);
            let value = expected(id, &plain_part(id, value, false), call.ty);
            let name = format!("{}_{n}", id.to_lowercase());
            let ty = call.ty.ken();
            source.push_str(&format!(
                "\nconst {name} : {ty} = {}\n\nconst {name}_expected : {ty} = {value}\n",
                call.term
            ));
            pairs.push((name.clone(), format!("{name}_expected")));
            if let Some(rest) = call.term.strip_prefix("dump_address_digits ") {
                let (radix, offset) = rest.split_once(' ').expect("radix and offset");
                source.push_str(&format!(
                    "\nconst {name}_read : Option Nat = dump_read_address {radix} {name}\n\nconst {name}_offset : Option Nat = Some Nat {offset}\n"
                ));
                pairs.push((format!("{name}_read"), format!("{name}_offset")));
            }
        }
    }
    assert_loaded_pairs(&source, &pairs);
}

/// The counter-state rows, as Ken constants over the package's private
/// finisher, glyphs and increment.
fn growth_rows() -> String {
    let mut rows = String::new();
    rows.push_str(&format!(
        "\nconst growth_octal_state : List Nat = {}\n",
        expected("growth", "[7,7,7,7,7,7,7]", Ty::Digits)
    ));
    rows.push_str(&format!(
        "\nconst growth_hex_state : List Nat = {}\n",
        expected("growth", "[15,15,15,15,15,15]", Ty::Digits)
    ));
    for (name, term, _) in GROWTH_ROWS {
        let term = term
            .replace("NAT63", &ken_nat(63))
            .replace("NAT64", &ken_nat(64))
            .replace("NAT255", &ken_nat(255))
            .replace("NAT256", &ken_nat(256));
        rows.push_str(&format!(
            "\nconst {name} : Bytes = list_to_bytes ({term})\n"
        ));
    }
    rows
}

/// Source: the frame's AC-2 as amended, §84.2 and §84.3 L5. Promise class:
/// normative compatibility vector: each expected numeral is the reference
/// spelling at its offset.
/// MEASURED: in a proof-free unit of the shipped operations, the finisher
/// draws the little-endian octal state `[7,7,7,7,7,7,7]` as `7777777` and
/// its increment as `10000000`, and the hexadecimal state of six 15s as
/// `ffffff` and its increment as `1000000`; `dump_address_digits` drawn by
/// the same glyphs gives `0000077` and `0000100` at octal 63 and 64, and
/// `0000ff` and `000100` at hexadecimal 255 and 256.
/// CLAIMED: numerals grow past the minimum width with no wrap or
/// truncation, and the carry out of the top digit is kept.
/// THE GAP: the counter is not run up to 2^21 or 2^24; that these states are
/// the counts at those offsets rests on `address_roundtrip`, the increment
/// lemma it uses, and the companion rows. A changed spelling is breaking.
#[test]
fn address_growth_on_counter_states() {
    let env = computations(&package_source(), &growth_rows());
    let rows: Vec<(&str, &[u8])> = GROWTH_ROWS
        .iter()
        .map(|(name, _, bytes)| (*name, *bytes))
        .collect();
    assert_bytes(&env, &rows);
}

/// The hexadecimal overflow row, and what a fault at the width growth draws
/// there instead.
fn assert_overflow_twin(twin: &str) {
    let honest = package_source();
    assert_eq!(
        closure_refusal(&honest, "address_roundtrip"),
        None,
        "honest numeral closure checks"
    );
    closure_refusal(twin, "address_roundtrip").expect("the twin leaves address_roundtrip refused");
    assert_bytes(
        &computations(&honest, &growth_rows()),
        &[("growth_hex_next", b"1000000")],
    );
    assert_bytes(
        &computations(twin, &growth_rows()),
        &[("growth_hex_next", b"000000")],
    );
}

/// Source: the frame's AC-2 amendment, discriminator for a fixed-width
/// finisher. Promise class: durable invariant.
/// MEASURED: with `dump_finish` truncating the padded count to the minimum
/// width, the `address_roundtrip` closure is refused in a proof, and in a
/// proof-free unit the hexadecimal overflow state draws `000000` where the
/// honest finisher draws `1000000`.
/// CLAIMED: the overflow row tells a growing numeral from a fixed-width one.
/// THE GAP: the twin rewrites the body of `dump_finish` found by name and
/// text. A twin row equal to the honest one is breaking.
#[test]
fn truncating_finisher_reddens_hex_overflow() {
    let twin = mutant(
        &package_source(),
        "dump_finish",
        FINISH_BODY,
        FINISH_TRUNCATED,
        TAKE,
    );
    assert_overflow_twin(&twin);
}

/// Source: the frame's AC-2 amendment, discriminator for a lost final carry.
/// Promise class: durable invariant.
/// MEASURED: with `dump_bump` dropping a carry out of the most significant
/// digit, the `address_roundtrip` closure is refused in a proof, and in a
/// proof-free unit the hexadecimal overflow state draws `000000` where the
/// honest increment gives `1000000`.
/// CLAIMED: the increment keeps the carry that widens the numeral.
/// THE GAP: the twin rewrites the carry arm of `dump_bump` found by name and
/// text. A twin row equal to the honest one is breaking.
#[test]
fn lost_carry_reddens_hex_overflow() {
    let twin = mutant(
        &package_source(),
        "dump_bump",
        CARRY,
        CARRY_DROPPED,
        DROP_CARRY,
    );
    assert_overflow_twin(&twin);
}

/// Rows for the squeeze twins: the entries, their expansion, and the rows of
/// each named input.
fn twin_rows() -> String {
    let mut rows = String::new();
    for (name, input, verbose) in [
        (
            "earlier",
            [0u8; 32]
                .iter()
                .chain(b"A")
                .chain(&[0u8; 32])
                .copied()
                .collect::<Vec<u8>>(),
            "False",
        ),
        ("prefix", vec![0u8; 17], "False"),
        ("numbered", vec![0u8; 17], "True"),
        ("identity", vec![0u8; 48], "False"),
    ] {
        let input = ken_bytes(&input);
        rows.push_str(&format!(
            "\nconst twin_{name}_entries : List DumpEntry = dump_entries {verbose} (bytes_to_list {input})\n\nconst twin_{name}_expanded : Option (List DumpRow) = dump_expand twin_{name}_entries\n\nconst twin_{name}_rows : Option (List DumpRow) = Some (List DumpRow) (dump_rows (bytes_to_list {input}))\n\nconst twin_{name}_end : Nat = dump_end (bytes_to_list {input})\n"
        ));
    }
    rows
}

/// The value of `notation` at type `ty`, evaluated in a unit of the honest
/// operations.
fn notation_value(notation: &str, ty: Ty) -> Tree {
    let term = expected("twin", notation, ty);
    let env = computations(
        &package_source(),
        &format!("\nconst twin_notation : {} = {term}\n", ty.ken()),
    );
    value_of(&env, "twin_notation")
}

/// The first adjacent pair of full data rows with equal payloads, which
/// §84.3 L4 forbids, read from evaluated entries.
fn equal_full_successor(entries: &Tree) -> Option<usize> {
    let mut items = Vec::new();
    let mut cursor = entries;
    while let Tree::Node(name, children) = cursor {
        match (name.as_str(), children.as_slice()) {
            ("Nil", []) => break,
            ("Cons", [head, tail]) => {
                items.push(head.clone());
                cursor = tail;
            }
            _ => panic!("an entry list, got {cursor:?}"),
        }
    }
    let mut previous: Option<Tree> = None;
    for (at, item) in items.iter().enumerate() {
        match item {
            Tree::Node(name, children) if name == "DumpData" => {
                let [Tree::Node(_, fields)] = children.as_slice() else {
                    panic!("a data row, got {item:?}");
                };
                let payload = fields[1].clone();
                let full = list_length(&payload) == 16;
                if full && previous.as_ref() == Some(&payload) {
                    return Some(at);
                }
                previous = Some(payload);
            }
            _ => {}
        }
    }
    None
}

fn list_length(list: &Tree) -> usize {
    match list {
        Tree::Node(name, children) if name == "Cons" => 1 + list_length(&children[1]),
        _ => 0,
    }
}

/// Source: the seed's twin T01, §84.3 L3, and the frame's AC-3. Promise
/// class: durable invariant.
/// MEASURED: the `squeeze_expand` closure of the shipped source elaborates;
/// with the squeeze suppressing a full payload seen anywhere earlier, it is
/// refused in a proof. In proof-free units, on zero(32) + `A` + zero(32), the
/// honest entries are S03's and expand to the rows, while the twin's entries
/// replace `data(48,A)` with `rep(0)` and expand with `row(48,C)`.
/// CLAIMED: the squeeze compares with the row kept last, not with any
/// earlier payload.
/// THE GAP: the twin rewrites the first-row arm of `dump_squeeze` found by
/// name and text. A twin expansion equal to the rows is breaking.
#[test]
fn any_earlier_twin_reddens_row_48() {
    let honest = package_source();
    let twin = mutant(
        &honest,
        "dump_squeeze",
        SQUEEZE_LAST,
        SQUEEZE_ANY,
        SEEN_ANYWHERE,
    );
    assert_eq!(
        closure_refusal(&honest, "squeeze_expand"),
        None,
        "honest closure checks"
    );
    closure_refusal(&twin, "squeeze_expand").expect("the twin leaves squeeze_expand refused");
    let good = computations(&honest, &twin_rows());
    let bad = computations(&twin, &twin_rows());
    assert_eq!(
        value_of(&good, "twin_earlier_entries"),
        notation_value(
            "[data(0,A), rep(0), data(32,C), data(48,A), data(64,zero(1))]",
            Ty::Entries
        )
    );
    assert_eq!(
        value_of(&good, "twin_earlier_expanded"),
        value_of(&good, "twin_earlier_rows")
    );
    assert_eq!(
        value_of(&bad, "twin_earlier_entries"),
        notation_value(
            "[data(0,A), rep(0), data(32,C), rep(0), data(64,zero(1))]",
            Ty::Entries
        )
    );
    assert_eq!(
        value_of(&bad, "twin_earlier_expanded"),
        notation_value(
            "Some [row(0,A), row(16,A), row(32,C), row(48,C), row(64,zero(1))]",
            Ty::MaybeRows
        )
    );
}

/// Source: the seed's twin T02, §84.3 L3, and the frame's AC-3. Promise
/// class: durable invariant.
/// MEASURED: with the squeeze reading a row equal to a prefix of the kept
/// row as a repeat, the `squeeze_expand` closure is refused in a proof. In
/// proof-free units, on zero(17) without `-v`, the honest entries are S05's
/// and expand to the rows, while the twin's entries end in `rep(0)` and
/// expand with `row(16,A)`.
/// CLAIMED: a short final row is never a repeat of a full one.
/// THE GAP: the twin rewrites the comparison in `dump_after` found by name
/// and text. A twin expansion equal to the rows is breaking.
#[test]
fn short_prefix_twin_reddens_zero_17() {
    let honest = package_source();
    let twin = mutant(
        &honest,
        "dump_after",
        SAME_PAYLOAD,
        PREFIX_PAYLOAD,
        PREFIX_OF,
    );
    assert_eq!(
        closure_refusal(&honest, "squeeze_expand"),
        None,
        "honest closure checks"
    );
    closure_refusal(&twin, "squeeze_expand").expect("the twin leaves squeeze_expand refused");
    let good = computations(&honest, &twin_rows());
    let bad = computations(&twin, &twin_rows());
    assert_eq!(
        value_of(&good, "twin_prefix_entries"),
        notation_value("[data(0,A), data(16,zero(1))]", Ty::Entries)
    );
    assert_eq!(
        value_of(&good, "twin_prefix_expanded"),
        value_of(&good, "twin_prefix_rows")
    );
    assert_eq!(
        value_of(&bad, "twin_prefix_entries"),
        notation_value("[data(0,A), rep(0)]", Ty::Entries)
    );
    assert_eq!(
        value_of(&bad, "twin_prefix_expanded"),
        notation_value("Some [row(0,A), row(16,A)]", Ty::MaybeRows)
    );
}

/// Source: the seed's twin T03, §84.3 L2, and the frame's AC-3. Promise
/// class: durable invariant.
/// MEASURED: with `dump_fill` advancing the stored offset by one row instead
/// of sixteen bytes, the `dump_verbose_shape` closure is refused in a proof.
/// In proof-free units, on zero(17) with `-v`, the honest entries are V02's,
/// while the twin's second row has offset 1; the end stays 17 in both.
/// CLAIMED: rows carry byte offsets, not row numbers.
/// THE GAP: the renderer draws addresses from its own count, so this twin
/// does not change the rendering; the offset assertion of L2 and the
/// structured row are what it reddens. The twin rewrites the next-row call in
/// `dump_fill` found by name and text. A twin offset of 16 is breaking.
#[test]
fn row_number_twin_reddens_zero_17_verbose() {
    let honest = package_source();
    let twin = mutant(&honest, "dump_fill", NEXT_OFFSET, NEXT_NUMBER, "");
    assert_eq!(
        closure_refusal(&honest, "dump_verbose_shape"),
        None,
        "honest closure checks"
    );
    closure_refusal(&twin, "dump_verbose_shape")
        .expect("the twin leaves dump_verbose_shape refused");
    let good = computations(&honest, &twin_rows());
    let bad = computations(&twin, &twin_rows());
    assert_eq!(
        value_of(&good, "twin_numbered_entries"),
        notation_value("[data(0,A), data(16,zero(1))]", Ty::Entries)
    );
    assert_eq!(
        value_of(&bad, "twin_numbered_entries"),
        notation_value("[data(0,A), data(1,zero(1))]", Ty::Entries)
    );
    for env in [&good, &bad] {
        assert_eq!(value_of(env, "twin_numbered_end"), Tree::Number(17));
    }
}

/// Source: the seed's twin T04, §84.3 L4, and the frame's AC-3. Promise
/// class: durable invariant.
/// MEASURED: with the non-verbose entries replaced by the verbose ones, the
/// `squeeze_canonical` closure is refused in a proof. In proof-free units,
/// on zero(48) without `-v`, the honest entries are S02's with no equal full
/// successor, while the twin's are V01's, whose second full data row equals
/// the payload before it; both expand to the rows, so L3 alone cannot tell
/// them apart.
/// CLAIMED: identity is not a non-verbose squeeze.
/// THE GAP: the twin rewrites the non-verbose arm of `dump_entries` found by
/// name and text. A twin without an equal full successor is breaking.
#[test]
fn identity_twin_reddens_zero_48() {
    let honest = package_source();
    let twin = mutant(&honest, "dump_entries", SQUEEZED, IDENTITY, "");
    assert_eq!(
        closure_refusal(&honest, "squeeze_canonical"),
        None,
        "honest closure checks"
    );
    closure_refusal(&twin, "squeeze_canonical").expect("the twin leaves squeeze_canonical refused");
    let good = computations(&honest, &twin_rows());
    let bad = computations(&twin, &twin_rows());
    let good_entries = value_of(&good, "twin_identity_entries");
    let bad_entries = value_of(&bad, "twin_identity_entries");
    assert_eq!(
        good_entries,
        notation_value("[data(0,A), rep(1)]", Ty::Entries)
    );
    assert_eq!(
        bad_entries,
        notation_value("[data(0,A), data(16,A), data(32,A)]", Ty::Entries)
    );
    assert_eq!(equal_full_successor(&good_entries), None);
    assert_eq!(equal_full_successor(&bad_entries), Some(1));
    for env in [&good, &bad] {
        assert_eq!(
            value_of(env, "twin_identity_expanded"),
            value_of(env, "twin_identity_rows")
        );
    }
}

/// Source: the package's `Using it` example. Promise class: durable
/// invariant.
/// MEASURED: after the roots load, executing the entry's checked fences
/// succeeds, so the recovery example kernel-checks.
/// CLAIMED: the documented client reading of `squeeze_expand` holds.
/// THE GAP: the roots loader records but never executes `ken example`
/// fences; without this test the example is checked only by a manual
/// `ken check`. A stale example is breaking.
#[test]
fn using_it_example_checks() {
    let mut env = loaded();
    env.execute_loaded_entry_checked_fences(MODULE)
        .expect("ByteDump checked fences execute");
}
