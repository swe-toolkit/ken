//! Checked clients for `spec/50-stdlib/83-path-names.md`, the raw-byte last
//! component, parent prefix and suffix removal of
//! `Capability.Filesystem.Path.Name`.
//!
//! The path and suffix rows are read from the conformance seed and evaluated
//! with the interpreter: the byte views are opaque to kernel conversion, so a
//! closed `Refl` over a literal would test that opacity instead of the rows.
//! The mutation controls derive every mutant from the shipped package source
//! through the parser's declaration spans.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{extract_ken_md, Decl as SourceDecl, ElabEnv, ElabError, NumericLitVal};
use ken_interp::eval::{eval_checked, EvalStore, EvalVal, ListCharIds};
use ken_kernel::{Decl, GlobalId, Term};

const MODULE: &str = "Capability.Filesystem.Path.Name";
const POSIX: &str = "Capability.Filesystem.Path.Posix";
const PACKAGE: &str =
    include_str!("../../../catalog/packages/Capability/Filesystem/Path/Name.ken.md");
const SEED: &str = include_str!("../../../conformance/stdlib/filesystem/seed-path-names.md");
const PATH_HEADING: &str = "stdlib/filesystem/path-name-vectors";
const SUFFIX_HEADING: &str = "stdlib/filesystem/path-name-suffix-vectors";

/// The public operations and laws of §83.
const PUBLIC_DEFINITIONS: [&str; 8] = [
    "base_name",
    "dir_name",
    "strip_suffix",
    "name_split",
    "name_bare",
    "name_root",
    "trailing_slash_inert",
    "suffix_strip",
];

/// The operations the mutation units keep.
const OPERATIONS: [&str; 3] = ["base_name", "dir_name", "strip_suffix"];

/// Rows over the operations alone, for the proof-free mutation units: the
/// named row of each refused twin and its positive control.
const UNIT_ROWS: &str = r#"
const unit_usr_lib : Bytes = dir_name b"//usr/lib"

const unit_a_slash_b : Bytes = dir_name b"a/b"

const unit_a_slashes_b : Bytes = dir_name b"a//b"

const unit_root_a : Bytes = dir_name b"/a"

const unit_root_two_a : Bytes = dir_name b"//a"

const unit_whole_txt : Bytes = strip_suffix b".txt" b".txt"

const unit_a_txt : Bytes = strip_suffix b".txt" b"a.txt"
"#;

/// Five clients, one per §83.3 law. Each type restates the law statement
/// over the package's §2 vocabulary and is closed by the owned law, so each
/// client checks only if the law's type is the stated one up to conversion.
const LAW_CLIENTS: &str = r#"
theorem client_split
      (d : Bytes) (s : Bytes) (b : Bytes)
      (d_end : name_last_non_slash (bytes_to_list d))
      (s_nonempty : name_nonempty s) (s_slashes : name_all_slash s)
      (b_nonempty : name_nonempty b) (b_no_slash : name_no_slash b)
    : And
        (Equal Bytes (base_name (bytes_concat (bytes_concat d s) b)) b)
        (Equal Bytes (dir_name (bytes_concat (bytes_concat d s) b)) d) =
  name_split d s b d_end s_nonempty s_slashes b_nonempty b_no_slash

theorem client_bare (b : Bytes) (b_nonempty : name_nonempty b) (b_no_slash : name_no_slash b)
    : And (Equal Bytes (base_name b) b) (Equal Bytes (dir_name b) name_dot) =
  name_bare b b_nonempty b_no_slash

theorem client_root
      (s : Bytes) (b : Bytes)
      (s_nonempty : name_nonempty s) (s_slashes : name_all_slash s)
      (b_nonempty : name_nonempty b) (b_no_slash : name_no_slash b)
    : And
        (Equal Bytes (base_name (bytes_concat s b)) b)
        (Equal Bytes (dir_name (bytes_concat s b)) name_slash) =
  name_root s b s_nonempty s_slashes b_nonempty b_no_slash

theorem client_trailing (p : Bytes) (has_non_slash : name_all_slash p → Bottom)
    : And
        (Equal Bytes (base_name (bytes_concat p name_slash)) (base_name p))
        (Equal Bytes (dir_name (bytes_concat p name_slash)) (dir_name p)) =
  trailing_slash_inert p has_non_slash

theorem client_suffix (s : Bytes) (n : Bytes)
    : And
        ((m : Bytes) → name_suffix_match s n m → Equal Bytes (strip_suffix s n) m)
        (((m : Bytes) → name_suffix_match s n m → Bottom) → Equal Bytes (strip_suffix s n) n) =
  suffix_strip s n
"#;

/// The Posix import as the shipped source writes it, and the import the
/// structured-parent twin needs.
const POSIX_IMPORT: &str =
    "import Capability.Filesystem.Path.Posix (path_byte_is_slash, path_slash_byte)";
const POSIX_PARENT_IMPORT: &str = "import Capability.Filesystem.Path.Posix
  (path_byte_is_slash, path_slash_byte, path_parse, path_parent, path_render)";

/// The body of `dir_name`, and the twin that renders the structured parent.
const DIR_NAME_BODY: &str = "name_dir
    (reverse UInt8 (bytes_to_list path))
    (name_drop_slashes (reverse UInt8 (bytes_to_list path)))";
const RENDERED_PARENT: &str = "path_render (path_parent (path_parse path))";

/// The arm of `name_strip` for a suffix that ends exactly at the start of the
/// name, and the twin that strips the whole name.
const WHOLE_KEEPS: &str = "Nil ↦ name;
        Cons byte rest ↦ list_to_bytes";
const WHOLE_EMPTIES: &str = "Nil ↦ name_empty;
        Cons byte rest ↦ list_to_bytes";

/// The separator arm of `name_parent`, and the twin that removes only the
/// last separator slash.
const WHOLE_RUN: &str = "Cons byte rest ↦ name_prefix (name_drop_slashes rest)";
const ONE_SLASH: &str = "Cons byte rest ↦ name_prefix rest";

/// The empty-prefix arm of `name_prefix`, and the twin that reads a
/// root-attached name as bare.
const ROOT_PREFIX: &str = "Nil ↦ name_slash;";
const BARE_PREFIX: &str = "Nil ↦ name_dot;";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
}

/// The modules `Name` imports, loaded first so that the trust comparison
/// isolates what `Name` itself adds.
fn providers() -> ElabEnv {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        POSIX,
        "Core.Classes.LawfulClasses",
        "Core.Logic.And",
        "Core.Logic.Conjunction",
        "Core.Logic.Transport",
        "Data.Binary.BytesPrimitiveContracts",
        "Data.Collections.Derived",
    ] {
        env.elaborate_module_from_roots(&[root()], provider)
            .unwrap_or_else(|error| panic!("provider {provider} roots-loads: {error:?}"));
    }
    env
}

fn loaded() -> ElabEnv {
    let mut env = providers();
    env.elaborate_module_from_roots(&[root()], MODULE)
        .expect("Name roots-loads");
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

fn evaluate(env: &ElabEnv, store: &mut EvalStore, name: &str) -> Vec<u8> {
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
    match value {
        EvalVal::Bytes(bytes) => bytes,
        other => panic!("`{name}` evaluates to Bytes, got {other:?}"),
    }
}

/// Evaluate every row and report all disagreements at once.
fn assert_rows(env: &ElabEnv, rows: &[(&str, &[u8])]) {
    let mut store = make_store(env);
    let mut mismatches = Vec::new();
    for (name, expected) in rows {
        let actual = evaluate(env, &mut store, name);
        if actual != *expected {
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
    extract_ken_md(PACKAGE).expect("Name fences extract").source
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

/// The bytes of a cell written as exactly one code span holding exactly one
/// Ken byte literal. Any other text in the cell, a second literal, or an
/// unknown escape is refused.
fn cell_bytes(id: &str, cell: &str) -> Vec<u8> {
    let refuse = || -> ! { panic!("{id}: cell {cell:?} is not one byte literal") };
    let Some(body) = cell
        .strip_prefix("`b\"")
        .and_then(|rest| rest.strip_suffix("\"`"))
    else {
        refuse()
    };
    let mut bytes = Vec::new();
    let mut chars = body.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' | '`' => refuse(),
            '\\' => match chars.next() {
                Some('x') => {
                    let mut digit = || chars.next().and_then(|d| d.to_digit(16));
                    let (Some(high), Some(low)) = (digit(), digit()) else {
                        refuse()
                    };
                    bytes.push(u8::try_from(high * 16 + low).expect("two hex digits"));
                }
                Some('n') => bytes.push(b'\n'),
                Some('r') => bytes.push(b'\r'),
                Some('t') => bytes.push(b'\t'),
                Some('\\') => bytes.push(b'\\'),
                Some('"') => bytes.push(b'"'),
                _ => refuse(),
            },
            c if c.is_ascii() && !c.is_ascii_control() => bytes.push(c as u8),
            _ => refuse(),
        }
    }
    bytes
}

/// The rows of the one GFM table in the seed case `heading`: each row's ID
/// and the bytes of its `arity - 1` value cells. The case must hold exactly
/// one table, with an `arity`-column header and delimiter row; every
/// nonblank line from there to the table's end is a data row and must parse,
/// and no line outside the table carries a pipe. Nothing is skipped.
fn table_rows(heading: &str, prefix: char, arity: usize) -> Vec<(String, Vec<Vec<u8>>)> {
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
        let numbered = id
            .strip_prefix(prefix)
            .is_some_and(|n| n.len() >= 2 && n.chars().all(|c| c.is_ascii_digit()));
        assert!(numbered, "{heading}: row ID {id:?} is {prefix} and digits");
        let values = cells[1..].iter().map(|cell| cell_bytes(id, cell)).collect();
        rows.push((id.to_owned(), values));
    }
    rows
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

/// Every row ID of `table` is unique and carries `prefix`, and the table
/// holds at least the IDs `prefix` 01 to `last` that the frame names. Rows
/// the seed adds, or a new row order, still reach evaluation.
fn assert_holds_rows(table: &[(String, Vec<Vec<u8>>)], prefix: char, last: usize, label: &str) {
    let mut seen = BTreeSet::new();
    for (id, _) in table {
        assert!(id.starts_with(prefix), "{label} row {id} carries {prefix}");
        assert!(seen.insert(id.clone()), "{label} row {id} is unique");
    }
    for n in 1..=last {
        let id = format!("{prefix}{n:02}");
        assert!(seen.contains(&id), "{label} table holds {id}");
    }
}

/// Source: §83 §2 and the frame's AC-4. Promise class: durable invariant.
/// MEASURED: loading Name after its import closure leaves the
/// `trusted_base()` identity set equal; every declaration the module owns is
/// Transparent or Inductive; each public operation and law is an owned
/// Transparent declaration.
/// CLAIMED: the operations and the five laws are checked definitions that
/// add no trusted identity and no `Axiom`.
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
        .expect("Name roots-loads");
    let after = env.env.trusted_base().into_iter().collect::<BTreeSet<_>>();
    eprintln!(
        "Name trusted GlobalIds: {} -> {}; owned declarations: {}",
        before.len(),
        after.len(),
        loaded.len()
    );
    assert_eq!(before, after, "Name adds no trusted GlobalIds");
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
        assert!(loaded.contains(&id), "Name owns {name}");
        assert!(
            matches!(env.env.lookup(id), Some(Decl::Transparent { .. })),
            "{name} is a checked Transparent declaration"
        );
    }
}

/// Source: §83 §2, "its byte classifier reuses the Posix slash test".
/// Promise class: durable invariant.
/// MEASURED: Posix exports `path_byte_is_slash` and `path_slash_byte`; the
/// checked body of each of Name's three scans cites the Posix test; Name's
/// `name_slash_byte` is the Posix constant itself.
/// CLAIMED: Name has one slash classifier, the Posix one, and the byte the
/// law types name is the byte that test compares against.
/// THE GAP: a second classifier in a helper the scans do not reach would not
/// show here; the rows and law clients pin what the scans compute. A scan
/// that stops citing the Posix test, or a slash constant with its own
/// literal, is breaking.
#[test]
fn slash_test_is_the_posix_test() {
    let env = loaded();
    let test = env.globals[&format!("{POSIX}.path_byte_is_slash")];
    let constant = env.globals[&format!("{POSIX}.path_slash_byte")];
    for scan in ["name_drop_slashes", "name_take_run", "name_drop_run"] {
        cites(
            &env,
            &format!("{MODULE}.{scan}"),
            test,
            "path_byte_is_slash",
        );
    }
    let (_, body) = env
        .env
        .transparent_body(owned(&env, "name_slash_byte"))
        .expect("checked slash constant");
    assert!(
        matches!(body, Term::Const { id, .. } if id == constant),
        "name_slash_byte is the Posix constant, got {body:?}"
    );
}

/// Source: §83.3 and the frame's AC-1. Promise class: durable invariant.
/// MEASURED: five clients whose types restate the §83.3 law statements over
/// the package's §2 vocabulary elaborate after the package source in one
/// Strict unit, and each body cites the owned law Const.
/// CLAIMED: each law is kernel-checked at its stated type and binder order.
/// THE GAP: the vocabulary is the package's own, so this pins the statements,
/// not the vocabulary's definitions, which are §2's verbatim; the rows and
/// mutation controls pin the operations. A changed premise, binder order or
/// result type is breaking.
#[test]
fn laws_check_at_stated_types() {
    let source = package_source();
    let env = strict_unit(&format!("{source}\n{LAW_CLIENTS}"))
        .expect("package and law clients elaborate");
    for (client, law) in [
        ("client_split", "name_split"),
        ("client_bare", "name_bare"),
        ("client_root", "name_root"),
        ("client_trailing", "trailing_slash_inert"),
        ("client_suffix", "suffix_strip"),
    ] {
        cites(&env, client, env.globals[law], law);
    }
}

/// Source: §83.4, the seed cases `stdlib/filesystem/path-name-vectors` and
/// `stdlib/filesystem/path-name-suffix-vectors`, and the frame's AC-2.
/// Promise class: normative compatibility vector: each expected byte string
/// is the seed's result for its operand.
/// MEASURED: the seed's path table holds rows P01 to P25 and its suffix
/// table S01 to S08, each ID once; added rows are evaluated too. Each case
/// is read as one GFM table, with or without outer pipes, and every data row
/// must parse: a malformed ID, a wrong cell count, a stray row outside the
/// table, or a cell other than one code span holding one byte literal is
/// refused, so no row is skipped. For each path row, `base_name` and `dir_name` of the operand,
/// elaborated after the package and evaluated by the interpreter, equal the
/// table's bytes; for each suffix row, `base_name` of the operand and
/// `strip_suffix` of the suffix on that result do.
/// CLAIMED: both operations agree with §83.4 on the empty and all-slash
/// operands, repeated and trailing separators, root-attached names, dot
/// components and non-UTF-8 bytes, and suffix removal follows trailing-slash
/// removal and keeps a whole-name or absent suffix.
/// THE GAP: finite rows, not the rules over every input; the kernel checks
/// the laws in the package. A row that differs from the seed, a missing
/// named row, or a seed table that no longer selects is breaking; a valid
/// added or reordered row is not.
#[test]
fn seed_rows_evaluate() {
    let paths = table_rows(PATH_HEADING, 'P', 4);
    let suffixes = table_rows(SUFFIX_HEADING, 'S', 5);
    assert_holds_rows(&paths, 'P', 25, "path");
    assert_holds_rows(&suffixes, 'S', 8, "suffix");
    let mut source = String::from(
        "import Capability.Filesystem.Path.Name (base_name, dir_name, strip_suffix)\n",
    );
    let mut rows: Vec<(String, Vec<u8>)> = Vec::new();
    for (id, cells) in &paths {
        let [operand, base, dir] = cells.as_slice() else {
            panic!("{id}: operand, base_name and dir_name");
        };
        let row = id.to_lowercase();
        let operand = ken_bytes(operand);
        source.push_str(&format!(
            "\nconst {row}_base : Bytes = base_name {operand}\n\nconst {row}_dir : Bytes = dir_name {operand}\n"
        ));
        rows.push((format!("{row}_base"), base.clone()));
        rows.push((format!("{row}_dir"), dir.clone()));
    }
    for (id, cells) in &suffixes {
        let [operand, suffix, base, stripped] = cells.as_slice() else {
            panic!("{id}: operand, suffix, base_name and stripped");
        };
        let row = id.to_lowercase();
        let (operand, suffix) = (ken_bytes(operand), ken_bytes(suffix));
        source.push_str(&format!(
            "\nconst {row}_base : Bytes = base_name {operand}\n\nconst {row}_stripped : Bytes = strip_suffix {suffix} (base_name {operand})\n"
        ));
        rows.push((format!("{row}_base"), base.clone()));
        rows.push((format!("{row}_stripped"), stripped.clone()));
    }
    let mut env = loaded();
    env.elaborate_file(&source)
        .expect("the seed rows elaborate");
    let rows: Vec<(&str, &[u8])> = rows
        .iter()
        .map(|(name, bytes)| (name.as_str(), bytes.as_slice()))
        .collect();
    assert_rows(&env, &rows);
}

/// Source: the seed case `stdlib/filesystem/path-name-path-parent-twin`,
/// §83.3 `name_split`, and the frame's AC-3. Promise class: durable
/// invariant.
/// MEASURED: the `name_split` closure, cut from the shipped source,
/// elaborates. With `dir_name` replaced by the rendered Posix parent of the
/// parsed path, it is refused in a proof. In proof-free units the honest
/// `dir_name` gives `//usr` for `//usr/lib` and the twin gives `/usr`.
/// CLAIMED: the parent keeps the operand's leading slashes, which a
/// structured `Path` forgets.
/// THE GAP: the twin rewrites the body of `dir_name` found by name and text;
/// a reshaped body fails that precondition rather than passing. A twin
/// result equal to the honest one is breaking.
#[test]
fn rendered_parent_twin_reddens_usr_lib() {
    let honest = package_source();
    assert_eq!(honest.matches(POSIX_IMPORT).count(), 1, "one Posix import");
    let with_parent = honest.replace(POSIX_IMPORT, POSIX_PARENT_IMPORT);
    let twin = mutant(&with_parent, "dir_name", DIR_NAME_BODY, RENDERED_PARENT, "");
    assert_eq!(
        closure_refusal(&honest, "name_split"),
        None,
        "honest split closure checks"
    );
    closure_refusal(&twin, "name_split").expect("rendered-parent twin leaves name_split refused");
    assert_rows(&computations(&honest), &[("unit_usr_lib", b"//usr")]);
    assert_rows(&computations(&twin), &[("unit_usr_lib", b"/usr")]);
}

/// Source: the seed case `stdlib/filesystem/path-name-whole-suffix-twin`,
/// §83.3 `suffix_strip`, and the frame's AC-3. Promise class: durable
/// invariant.
/// MEASURED: the `suffix_strip` closure, cut from the shipped source,
/// elaborates. With a suffix that ends exactly at the start of the name
/// stripping it to empty, it is refused in a proof. In proof-free units the
/// honest `strip_suffix` gives `.txt` for `.txt` / `.txt` and `a` for
/// `.txt` / `a.txt`; the twin gives empty and `a`.
/// CLAIMED: a suffix equal to the whole name is not removed, while one with a
/// nonempty remainder is.
/// THE GAP: the twin rewrites the arm of `name_strip` found by name and text.
/// A twin `.txt` row equal to the honest one is breaking.
#[test]
fn whole_name_suffix_twin_reddens_txt() {
    let honest = package_source();
    let twin = mutant(&honest, "name_strip", WHOLE_KEEPS, WHOLE_EMPTIES, "");
    assert_eq!(
        closure_refusal(&honest, "suffix_strip"),
        None,
        "honest suffix closure checks"
    );
    closure_refusal(&twin, "suffix_strip").expect("whole-suffix twin leaves suffix_strip refused");
    assert_rows(
        &computations(&honest),
        &[("unit_whole_txt", b".txt"), ("unit_a_txt", b"a")],
    );
    assert_rows(
        &computations(&twin),
        &[("unit_whole_txt", b""), ("unit_a_txt", b"a")],
    );
}

/// Source: the seed case `stdlib/filesystem/path-name-partial-separator-twin`,
/// §83.3 `name_split`, and the frame's AC-3. Promise class: durable
/// invariant.
/// MEASURED: with `name_parent` dropping only the slash in front of the
/// remaining prefix, the `name_split` closure is refused in a proof. In
/// proof-free units the honest `dir_name` gives `a` for both `a//b` and
/// `a/b`; the twin gives `a/` and `a`.
/// CLAIMED: the parent removes the whole separator run, and `a//b` tells that
/// from removing one slash.
/// THE GAP: the twin rewrites the arm of `name_parent` found by name and
/// text. A twin `a//b` row equal to the honest one is breaking.
#[test]
fn one_slash_parent_twin_reddens_a_slashes_b() {
    let honest = package_source();
    let twin = mutant(&honest, "name_parent", WHOLE_RUN, ONE_SLASH, "");
    closure_refusal(&twin, "name_split").expect("one-slash twin leaves name_split refused");
    assert_rows(
        &computations(&honest),
        &[("unit_a_slashes_b", b"a"), ("unit_a_slash_b", b"a")],
    );
    assert_rows(
        &computations(&twin),
        &[("unit_a_slashes_b", b"a/"), ("unit_a_slash_b", b"a")],
    );
}

/// Source: the seed case `stdlib/filesystem/path-name-root-as-bare-twin`,
/// §83.3 `name_root`, and the frame's AC-3. Promise class: durable invariant.
/// MEASURED: the `name_root` closure, cut from the shipped source,
/// elaborates. With an empty prefix before the separator run giving `.`, it
/// is refused in a proof. In proof-free units the honest `dir_name` gives `/`
/// for `/a` and `//a`; the twin gives `.` for both.
/// CLAIMED: a name attached to the root has parent `/`, not the bare-name
/// parent `.`.
/// THE GAP: the twin rewrites the arm of `name_prefix` found by name and
/// text. A twin `/a` row equal to the honest one is breaking.
#[test]
fn root_as_bare_twin_reddens_root_a() {
    let honest = package_source();
    let twin = mutant(&honest, "name_prefix", ROOT_PREFIX, BARE_PREFIX, "");
    assert_eq!(
        closure_refusal(&honest, "name_root"),
        None,
        "honest root closure checks"
    );
    closure_refusal(&twin, "name_root").expect("root-as-bare twin leaves name_root refused");
    assert_rows(
        &computations(&honest),
        &[("unit_root_a", b"/"), ("unit_root_two_a", b"/")],
    );
    assert_rows(
        &computations(&twin),
        &[("unit_root_a", b"."), ("unit_root_two_a", b".")],
    );
}

/// Source: the package's `Using it` example. Promise class: durable
/// invariant.
/// MEASURED: after the roots load, executing the entry's checked fences
/// succeeds, so the suffix example kernel-checks.
/// CLAIMED: the documented client reading of `suffix_strip` holds.
/// THE GAP: the roots loader records but never executes `ken example`
/// fences; without this test the example is checked only by a manual
/// `ken check`. A stale example is breaking.
#[test]
fn using_it_example_checks() {
    let mut env = loaded();
    env.execute_loaded_entry_checked_fences(MODULE)
        .expect("Name checked fences execute");
}
