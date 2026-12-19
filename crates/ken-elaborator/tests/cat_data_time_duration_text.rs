//! Checked clients for `spec/50-stdlib/86-duration-text.md`, the duration
//! operand reader of `Data.Time.DurationText`.
//!
//! The seed `conformance/stdlib/time-and-events/seed-duration-text.md` is run
//! as written: each case is selected by its heading, each row's operand and
//! expected result are read from the case, and the operand is parsed by the
//! interpreter. The mutation controls derive every mutant from the shipped
//! package source through the parser's declaration spans.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{extract_ken_md, Decl as SourceDecl, ElabEnv, ElabError, NumericLitVal};
use ken_interp::eval::{eval_checked, EvalStore, EvalVal, ListCharIds, NatVal};
use ken_kernel::{Decl, GlobalId, Term};

const MODULE: &str = "Data.Time.DurationText";
const PACKAGE: &str = include_str!("../../../catalog/packages/Data/Time/DurationText.ken.md");
const SEED: &str =
    include_str!("../../../conformance/stdlib/time-and-events/seed-duration-text.md");

/// The public operation and laws of §86 that are checked definitions.
const PUBLIC_DEFINITIONS: [&str; 5] = [
    "parse_duration",
    "duration_default_seconds",
    "duration_suffix_scale",
    "duration_decimal_value",
    "duration_refuses_outside_grammar",
];

/// The operation the proof-free mutation units keep.
const OPERATIONS: [&str; 1] = ["parse_duration"];

/// Four clients, one per §86.3 law. Each type restates the law statement over
/// the package's own private helpers and is closed by the owned law. Each
/// client checks only if the law's type is the stated one up to conversion.
const LAW_CLIENTS: &str = r#"
theorem client_default_seconds (t : List UInt8)
  (number : IsTrue (is_number_text t))
  : Equal (Option DecimalSeconds)
      (parse_duration (duration_append_byte t duration_s))
      (parse_duration t) =
  duration_default_seconds t number

theorem client_suffix_scale
  (t : List UInt8) (c : Int) (k : Nat)
  (number : IsTrue (is_number_text t))
  (seconds : Equal (Option DecimalSeconds)
    (parse_duration t) (Some DecimalSeconds (MkDecimalSeconds c k)))
  : And
      (Equal (Option DecimalSeconds)
        (parse_duration (duration_append_byte t duration_m))
        (Some DecimalSeconds (MkDecimalSeconds (mul_int duration_minute_scale c) k)))
      (And
        (Equal (Option DecimalSeconds)
          (parse_duration (duration_append_byte t duration_h))
          (Some DecimalSeconds (MkDecimalSeconds (mul_int duration_hour_scale c) k)))
        (Equal (Option DecimalSeconds)
          (parse_duration (duration_append_byte t duration_d))
          (Some DecimalSeconds (MkDecimalSeconds (mul_int duration_day_scale c) k)))) =
  duration_suffix_scale t c k number seconds

theorem client_decimal_value
  : And
      ((a : List UInt8) → (b : List UInt8) →
        list_all UInt8 duration_is_digit a → list_all UInt8 duration_is_digit b →
        duration_nonempty (list_append UInt8 a b) →
        Equal (Option DecimalSeconds)
          (parse_duration (list_append UInt8 (duration_append_byte a duration_dot) b))
          (Some DecimalSeconds
            (MkDecimalSeconds (digits_value (list_append UInt8 a b)) (length UInt8 b))))
      ((a : List UInt8) → list_all UInt8 duration_is_digit a → duration_nonempty a →
        Equal (Option DecimalSeconds)
          (parse_duration a) (Some DecimalSeconds (MkDecimalSeconds (digits_value a) Zero))) =
  duration_decimal_value

theorem client_refuses_outside_grammar (t : List UInt8)
  : Equal Bool (is_some DecimalSeconds (parse_duration t)) (is_duration_text t) =
  duration_refuses_outside_grammar t
"#;

/// Rows over the operation alone, for the proof-free mutation units.
const UNIT_ROWS: &str = r#"
const unit_plus_zero : Option DecimalSeconds = parse_duration (bytes_to_list b"+0")

const unit_zero : Option DecimalSeconds = parse_duration (bytes_to_list b"0")

const unit_lone_dot : Option DecimalSeconds = parse_duration (bytes_to_list b".")

const unit_half : Option DecimalSeconds = parse_duration (bytes_to_list b".5")
"#;

/// The AC-2 sign mutant: the reader drops one leading `+` before it starts.
const OPERAND_SCAN: &str = "(duration_scan duration_start operand)";
const PLUS_DROPPED_SCAN: &str = "(duration_scan duration_start (drop_plus operand))";
const DROP_PLUS: &str = "fn drop_plus (xs : List UInt8) : List UInt8 =
  match xs {
    Nil ↦ Nil UInt8;
    Cons b rest ↦
      match eq_int (uint8_to_int b) (43 : Int) {
        True ↦ rest;
        False ↦ Cons UInt8 b rest
      }
  }";

/// The AC-2 dot mutant: a fraction state finishes as a number whether or not
/// it has seen a digit.
const FRACTION_FINISH: &str = "FractionPart acc k seen ↦ number_result seen acc k";
const FRACTION_FINISH_ANY: &str = "FractionPart acc k seen ↦ number_result True acc k";

/// The five seed cases, by heading.
const SEED_CASES: [&str; 5] = [
    "stdlib/time-and-events/duration-text/measured-accepted-values",
    "stdlib/time-and-events/duration-text/default-and-suffix-controls",
    "stdlib/time-and-events/duration-text/measured-refusals",
    "stdlib/time-and-events/duration-text/rejects-gnu-accepted-forms",
    "stdlib/time-and-events/duration-text/rejects-non-ascii-byte",
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
}

/// The modules `DurationText` imports, loaded first so that the trust
/// comparison isolates what `DurationText` itself adds.
fn providers() -> ElabEnv {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Logic.And",
        "Core.Logic.Conjunction",
        "Core.Logic.Transport",
        "Data.Collections.Derived",
        "Data.Collections.List",
        "Data.Sums.Combinators",
    ] {
        env.elaborate_module_from_roots(&[root()], provider)
            .unwrap_or_else(|error| panic!("provider {provider} roots-loads: {error:?}"));
    }
    env
}

fn loaded() -> ElabEnv {
    let mut env = providers();
    env.elaborate_module_from_roots(&[root()], MODULE)
        .expect("DurationText roots-loads");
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

/// A decoded `Option DecimalSeconds`: the coefficient and the fraction count.
type Seconds = Option<(i64, u64)>;

struct Decoder<'a> {
    env: &'a ElabEnv,
}

impl Decoder<'_> {
    fn ctor<'v>(&self, value: &'v EvalVal, name: &str) -> Option<&'v [EvalVal]> {
        match value {
            EvalVal::Ctor { id, args } if self.env.globals.get(name) == Some(id) => Some(&args[..]),
            _ => None,
        }
    }

    fn int(&self, value: &EvalVal) -> i64 {
        match value {
            EvalVal::Int(n) => *n,
            other => panic!("expected a small Int, got {other:?}"),
        }
    }

    fn nat(&self, value: &EvalVal) -> u64 {
        match value {
            EvalVal::Nat(NatVal::Small(n)) => *n,
            other => {
                if self.ctor(other, "Zero").is_some() {
                    0
                } else if let Some(args) = self.ctor(other, "Suc") {
                    1 + self.nat(args.last().expect("Suc has a field"))
                } else {
                    panic!("expected a small Nat, got {other:?}")
                }
            }
        }
    }

    fn seconds(&self, value: &EvalVal) -> Seconds {
        if self.ctor(value, "None").is_some() {
            return None;
        }
        let some = self
            .ctor(value, "Some")
            .unwrap_or_else(|| panic!("expected Option, got {value:?}"));
        let pair = some.last().expect("Some has a field");
        let qualified = format!("{MODULE}.MkDecimalSeconds");
        let constructor = self
            .env
            .globals
            .get(&qualified)
            .or_else(|| self.env.globals.get("MkDecimalSeconds"))
            .expect("MkDecimalSeconds resolves");
        let fields = match pair {
            EvalVal::Ctor { id, args } if id == constructor => args,
            other => panic!("expected MkDecimalSeconds, got {other:?}"),
        };
        assert_eq!(fields.len(), 2, "MkDecimalSeconds has two fields");
        Some((self.int(&fields[0]), self.nat(&fields[1])))
    }
}

fn evaluate(env: &ElabEnv, store: &mut EvalStore, name: &str) -> Seconds {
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
    Decoder { env }.seconds(&value)
}

/// Evaluate every row and report all disagreements at once.
fn assert_rows(env: &ElabEnv, rows: &[(&str, Seconds)]) {
    let mut store = make_store(env);
    let mut mismatches = Vec::new();
    for (name, expected) in rows {
        let actual = evaluate(env, &mut store, name);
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

/// Why a case could not be selected from a seed.
#[derive(Debug, PartialEq, Eq)]
enum Selection {
    Missing,
    Ambiguous(usize),
}

/// The body of the case whose `##` heading is exactly `heading`: the text
/// after the heading line, up to the next `##` heading. A missing or repeated
/// heading is refused.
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

/// The bullets of a case body, each with its continuation lines joined by a
/// space.
fn bullets(case: &str) -> Vec<String> {
    let mut items: Vec<String> = Vec::new();
    for line in case.lines() {
        if let Some(text) = line.strip_prefix("- ") {
            items.push(text.to_owned());
        } else if let Some(text) = line.strip_prefix("  ") {
            if let Some(last) = items.last_mut() {
                last.push(' ');
                last.push_str(text.trim());
            }
        } else if line.trim().is_empty() {
            items.push(String::new());
        }
    }
    items.retain(|item| !item.is_empty());
    items
}

/// The bytes of the first `ascii("...")` operand in `text`, if any. The seed
/// writes no escapes inside these operands, so a backslash is refused.
fn ascii_operand(text: &str) -> Option<Vec<u8>> {
    let open = "ascii(\"";
    let start = text.find(open)? + open.len();
    let length = text[start..].find("\")").expect("ascii operand closes");
    let operand = &text[start..start + length];
    assert!(
        !operand.contains('\\'),
        "seed operand {operand:?} has no escape"
    );
    Some(operand.as_bytes().to_vec())
}

/// The bytes of the first `[0xHH, ...]` operand in `text`, if any.
fn hex_operand(text: &str) -> Option<Vec<u8>> {
    let start = text.find("`[0x")? + 2;
    let length = text[start..].find(']').expect("byte operand closes");
    Some(
        text[start..start + length]
            .split(',')
            .map(|code| {
                let code = code.trim().strip_prefix("0x").expect("hex byte code");
                u8::from_str_radix(code, 16).expect("hex byte")
            })
            .collect(),
    )
}

/// The result written as Ken in `text`: `None DecimalSeconds`, or
/// `Some DecimalSeconds (MkDecimalSeconds c k)`.
fn written_result(text: &str) -> Seconds {
    let text = text.trim();
    if text == "None DecimalSeconds" {
        return None;
    }
    let inner = text
        .strip_prefix("Some DecimalSeconds (MkDecimalSeconds ")
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap_or_else(|| panic!("seed result {text:?} is a DecimalSeconds option"));
    let fields: Vec<&str> = inner.split_whitespace().collect();
    assert_eq!(fields.len(), 2, "seed result {text:?} has two fields");
    Some((
        fields[0].parse().expect("coefficient"),
        fields[1].parse().expect("fraction count"),
    ))
}

/// The first backquoted text after `marker` in `text`.
fn quoted_after<'t>(text: &'t str, marker: &str) -> Option<&'t str> {
    let start = text.find(marker)? + marker.len();
    let open = text[start..].find('`')? + start + 1;
    let length = text[open..].find('`').expect("backquote closes");
    Some(&text[open..open + length])
}

/// One seed row: an operand, its written result, and the operand of its
/// positive control, if the row names one.
#[derive(Debug, Clone, PartialEq, Eq)]
struct SeedRow {
    operand: Vec<u8>,
    expected: Seconds,
    control: Option<Vec<u8>>,
}

/// The rows of one case. A row bullet starts with an operand and gives its
/// result after `→`. A case with no row bullets states its operand under
/// `given:` and its result under `expect:`. A case-level `control:` applies
/// to every row of the case.
fn case_rows(case: &str) -> Vec<SeedRow> {
    let items = bullets(case);
    let case_control = items
        .iter()
        .find_map(|item| item.strip_prefix("control:").and_then(ascii_operand));
    let mut rows: Vec<SeedRow> = items
        .iter()
        .filter(|item| item.starts_with("`ascii(\""))
        .map(|item| SeedRow {
            operand: ascii_operand(item).expect("row operand"),
            expected: written_result(quoted_after(item, "→").expect("row result")),
            control: item
                .split_once("control:")
                .and_then(|(_, control)| ascii_operand(control))
                .or_else(|| case_control.clone()),
        })
        .collect();
    if rows.is_empty() {
        let given = items
            .iter()
            .find_map(|item| item.strip_prefix("given:"))
            .expect("a case without row bullets states given");
        let expect = items
            .iter()
            .find_map(|item| item.strip_prefix("expect:"))
            .expect("a case without row bullets states expect");
        rows.push(SeedRow {
            operand: hex_operand(given)
                .or_else(|| ascii_operand(given))
                .expect("given operand"),
            expected: written_result(quoted_after(expect, "").expect("expected result")),
            control: case_control,
        });
    }
    rows
}

fn byte_literal(bytes: &[u8]) -> String {
    let escaped: String = bytes.iter().map(|byte| format!("\\x{byte:02X}")).collect();
    format!("b\"{escaped}\"")
}

/// Ken constants parsing each operand of each group, named
/// `<prefix>_<index>`.
fn parse_rows(groups: &[(&str, &[Vec<u8>])]) -> String {
    let mut source = String::from(
        "import Data.Time.DurationText (DecimalSeconds, MkDecimalSeconds, parse_duration)\n",
    );
    for (prefix, operands) in groups {
        for (index, operand) in operands.iter().enumerate() {
            source.push_str(&format!(
                "\nconst {prefix}_{index} : Option DecimalSeconds = \
                 parse_duration (bytes_to_list {})\n",
                byte_literal(operand)
            ));
        }
    }
    source
}

/// The package's checked source, as the literate extractor tangles it.
fn package_source() -> String {
    extract_ken_md(PACKAGE)
        .expect("DurationText fences extract")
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
    assert_eq!(
        honest.matches(field).count(),
        1,
        "{name} writes {field} once"
    );
    let mutant = honest.replace(field, replacement);
    format!("{}\n\n{extra}\n", source.replace(honest, &mutant))
}

/// The package source with the reader dropping one leading `+`.
fn plus_mutant(source: &str) -> String {
    rewrite(
        source,
        "parse_duration",
        OPERAND_SCAN,
        PLUS_DROPPED_SCAN,
        DROP_PLUS,
    )
}

/// The package source with a digitless fraction finishing as a number.
fn dot_mutant(source: &str) -> String {
    rewrite(
        source,
        "duration_finish",
        FRACTION_FINISH,
        FRACTION_FINISH_ANY,
        "",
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

fn always_kept(declaration: &SourceDecl) -> bool {
    matches!(
        declaration.unwrap_pub(),
        SourceDecl::ImportDecl { .. }
            | SourceDecl::DataDecl { .. }
            | SourceDecl::ExplicitDataDecl { .. }
            | SourceDecl::ExportDecl { .. }
    )
}

/// The names of the declarations the operation reaches, which carry no proof.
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
/// declaration that was refused, which must be a proof and not part of the
/// operation. Import, name and parse failures are not refusals.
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
                "the refusal lies in a proof, not the operation: {refused}"
            );
            eprintln!("{root}: refused in {refused}");
            Some(refused)
        }
    }
}

/// The operation of `source` with no proof at all, plus `UNIT_ROWS`. A
/// mutant operation reaches the rows here even though the package proofs
/// that mention it are refused.
fn computations(source: &str) -> ElabEnv {
    let operations = closure(source, &OPERATIONS);
    assert!(
        !operations.contains("theorem "),
        "the computation unit carries no proof"
    );
    strict_unit(&format!("{operations}{UNIT_ROWS}")).expect("operation and rows elaborate")
}

/// Source: §86.1 and §86.3, and the frame's Deliverable. Promise class:
/// durable invariant.
/// MEASURED: loading DurationText after its import closure leaves the
/// `trusted_base()` identity set equal; every declaration the module owns is
/// Transparent or Inductive; the public operation and each of the four laws
/// is an owned Transparent declaration; `DecimalSeconds` is owned and its
/// constructor resolves under the module's name.
/// CLAIMED: the operation and the four Completion laws are checked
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
        .expect("DurationText roots-loads");
    let after = env.env.trusted_base().into_iter().collect::<BTreeSet<_>>();
    eprintln!(
        "DurationText trusted GlobalIds: {} -> {}; owned declarations: {}",
        before.len(),
        after.len(),
        loaded.len()
    );
    assert_eq!(before, after, "DurationText adds no trusted GlobalIds");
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
        assert!(loaded.contains(&id), "DurationText owns {name}");
        assert!(
            matches!(env.env.lookup(id), Some(Decl::Transparent { .. })),
            "{name} is a checked Transparent declaration"
        );
    }
    assert!(
        loaded.contains(&owned(&env, "DecimalSeconds")),
        "DurationText owns DecimalSeconds"
    );
    assert!(
        env.globals
            .contains_key(&format!("{MODULE}.MkDecimalSeconds")),
        "DurationText exports constructor MkDecimalSeconds"
    );
}

/// Source: §86.3 and the frame's AC-1. Promise class: durable invariant.
/// MEASURED: four clients whose types restate the §86.3 law statements over
/// the package's own private helpers elaborate after the package source in
/// one Strict unit, and each body cites the owned law Const.
/// CLAIMED: each law is kernel-checked at its stated type and binder order,
/// including the nested `And` of `duration_suffix_scale` and the two
/// quantified halves of `duration_decimal_value`.
/// THE GAP: a client that checked by unfolding rather than applying the law
/// would not cite it, so the citation is asserted. The private helpers are
/// the package's own, so this pins the statements, not the helpers'
/// definitions; the seed rows and mutation controls pin those. A changed
/// premise, binder order or result type is breaking.
#[test]
fn completion_laws_check_at_stated_types() {
    let source = package_source();
    let env = strict_unit(&format!("{source}\n{LAW_CLIENTS}"))
        .expect("package and law clients elaborate");
    for (client, law) in [
        ("client_default_seconds", "duration_default_seconds"),
        ("client_suffix_scale", "duration_suffix_scale"),
        ("client_decimal_value", "duration_decimal_value"),
        (
            "client_refuses_outside_grammar",
            "duration_refuses_outside_grammar",
        ),
    ] {
        cites(&env, client, env.globals[law], law);
    }
}

/// Source: the seed `conformance/stdlib/time-and-events/seed-duration-text.md`
/// (§86.1 and §86.2) and the frame's AC-1. Promise class: normative
/// compatibility vector: each expected result is the selected seed case's
/// answer for its operand.
/// MEASURED: each of the five cases is selected by its exact `##` heading,
/// which occurs once, and yields at least one row. Every row's operand,
/// parsed by the interpreter after the package loads, gives the result the
/// row writes. Every refused row names a positive control, and each control
/// parses to a result. The rows include `1.5m` as `MkDecimalSeconds 900 1`
/// and `00.0010s` as `MkDecimalSeconds 10 4`.
/// CLAIMED: the parser keeps every fraction digit, scales the whole
/// coefficient by the suffix, and refuses the listed forms, including the GNU
/// accepted `+0`, ` 0`, `1e-9`, `0x0` and `inf`, while accepting their
/// controls.
/// THE GAP: finite rows, not the laws; the kernel checks the laws in the
/// package. A renamed heading, a changed expectation, or a row whose result
/// differs is breaking.
#[test]
fn seed_rows_evaluate_as_written() {
    let mut rows: Vec<SeedRow> = Vec::new();
    for heading in SEED_CASES {
        let case = select_case(SEED, heading)
            .unwrap_or_else(|refusal| panic!("seed case {heading}: {refusal:?}"));
        let case_rows = case_rows(case);
        assert!(!case_rows.is_empty(), "{heading} yields a row");
        for row in &case_rows {
            if row.expected.is_none() {
                assert!(
                    row.control.is_some(),
                    "{heading}: refused row {:?} names a control",
                    row.operand
                );
            }
        }
        rows.extend(case_rows);
    }
    let discriminators: [(&[u8], Seconds); 2] =
        [(b"1.5m", Some((900, 1))), (b"00.0010s", Some((10, 4)))];
    for (operand, expected) in discriminators {
        assert!(
            rows.iter()
                .any(|row| row.operand == operand && row.expected == expected),
            "the seed writes {:?} as {expected:?}",
            String::from_utf8_lossy(operand)
        );
    }
    let operands: Vec<Vec<u8>> = rows.iter().map(|row| row.operand.clone()).collect();
    let controls: Vec<Vec<u8>> = rows.iter().filter_map(|row| row.control.clone()).collect();
    let mut env = loaded();
    env.elaborate_file(&parse_rows(&[
        ("seed_row", &operands),
        ("seed_control", &controls),
    ]))
    .expect("the seed rows and controls elaborate");
    let row_names: Vec<String> = (0..rows.len()).map(|i| format!("seed_row_{i}")).collect();
    let expected: Vec<(&str, Seconds)> = row_names
        .iter()
        .zip(&rows)
        .map(|(name, row)| (name.as_str(), row.expected))
        .collect();
    assert_rows(&env, &expected);
    let mut store = make_store(&env);
    for (index, control) in controls.iter().enumerate() {
        let name = format!("seed_control_{index}");
        assert!(
            evaluate(&env, &mut store, &name).is_some(),
            "control {:?} parses",
            String::from_utf8_lossy(control)
        );
    }
}

/// Source: the frame's AC-1 seed read. Promise class: durable invariant.
/// MEASURED: on planted seed texts, a heading that is absent is refused as
/// missing, a heading that occurs twice is refused as ambiguous, a heading
/// that is a prefix of another is not selected by it, a selected case ends at
/// the next heading, and its rows carry their own or the case's control.
/// CLAIMED: the seed read cannot silently fall back to another case or to
/// the whole file.
/// THE GAP: the fixtures are planted text, not the landed seed; the landed
/// seed's selection is measured in `seed_rows_evaluate_as_written`.
#[test]
fn seed_case_selection_fails_closed() {
    let planted = "# Seed\n\n## case-a\n\n- `ascii(\"7\")` → `Some DecimalSeconds \
                   (MkDecimalSeconds 7 0)`.\n- `ascii(\"x\")` → `None DecimalSeconds`; \
                   control: `ascii(\"7\")`.\n\n## case-ab\n\n- given: the one-byte \
                   operand `[0xFE]`.\n- expect: `None DecimalSeconds`.\n- control: \
                   `ascii(\"1\")` is accepted.\n";
    assert_eq!(select_case(planted, "case-b"), Err(Selection::Missing));
    assert_eq!(select_case(planted, "case"), Err(Selection::Missing));
    let selected = select_case(planted, "case-a").expect("case-a is selected");
    assert_eq!(
        case_rows(selected),
        vec![
            SeedRow {
                operand: b"7".to_vec(),
                expected: Some((7, 0)),
                control: None,
            },
            SeedRow {
                operand: b"x".to_vec(),
                expected: None,
                control: Some(b"7".to_vec()),
            },
        ]
    );
    let given = select_case(planted, "case-ab").expect("case-ab is selected");
    assert_eq!(
        case_rows(given),
        vec![SeedRow {
            operand: vec![0xFE],
            expected: None,
            control: Some(b"1".to_vec()),
        }]
    );
    let doubled = format!("{planted}\n## case-a\n\n- expect: `None DecimalSeconds`\n");
    assert_eq!(
        select_case(&doubled, "case-a"),
        Err(Selection::Ambiguous(2))
    );
}

/// Source: the frame's AC-2, first mutation, and §86.2. Promise class:
/// durable invariant.
/// MEASURED: the `duration_refuses_outside_grammar` closure, cut from the
/// shipped source, elaborates. With the reader dropping one leading `+`, it
/// is refused in a proof. In proof-free units the honest operation parses
/// `+0` to `None` and the mutant to `MkDecimalSeconds 0 0`; both parse `0`
/// to `MkDecimalSeconds 0 0`.
/// CLAIMED: the refusal law rules out a leading sign, and the `+0` row is
/// the row that tells the readers apart.
/// THE GAP: the mutant rewrites the scan that `parse_duration` reads, found
/// by name and text; a reshaped `parse_duration` fails that precondition
/// rather than passing. Accepting the mutant's refusal law is breaking.
#[test]
fn leading_plus_mutant_reddens_refusal_law_and_row() {
    let honest = package_source();
    let mutant = plus_mutant(&honest);
    assert_eq!(
        closure_refusal(&honest, "duration_refuses_outside_grammar"),
        None,
        "honest refusal closure checks"
    );
    closure_refusal(&mutant, "duration_refuses_outside_grammar")
        .expect("plus mutant leaves duration_refuses_outside_grammar refused");
    assert_rows(
        &computations(&honest),
        &[("unit_plus_zero", None), ("unit_zero", Some((0, 0)))],
    );
    assert_rows(
        &computations(&mutant),
        &[
            ("unit_plus_zero", Some((0, 0))),
            ("unit_zero", Some((0, 0))),
        ],
    );
}

/// Source: the frame's AC-2, second mutation, and §86.2. Promise class:
/// durable invariant.
/// MEASURED: with a digitless fraction finishing as a number, the
/// `duration_refuses_outside_grammar` closure is refused in a proof, while
/// the `duration_decimal_value` closure still checks. In proof-free units the
/// honest operation parses `.` to `None` and the mutant to
/// `MkDecimalSeconds 0 0`; both parse `.5` to `MkDecimalSeconds 5 1`.
/// CLAIMED: a dotted number needs a digit, the refusal law is the law that
/// says so, and the lone `.` row reddens.
/// THE GAP: the mutant rewrites the fraction arm of `duration_finish`, found
/// by name and text; a reshaped `duration_finish` fails that precondition
/// rather than passing. A mutant row equal to the honest one is breaking.
#[test]
fn lone_dot_mutant_reddens_dot_row() {
    let honest = package_source();
    let mutant = dot_mutant(&honest);
    closure_refusal(&mutant, "duration_refuses_outside_grammar")
        .expect("dot mutant leaves duration_refuses_outside_grammar refused");
    assert_eq!(
        closure_refusal(&mutant, "duration_decimal_value"),
        None,
        "the decimal values do not read the digitless fraction"
    );
    assert_rows(
        &computations(&honest),
        &[("unit_lone_dot", None), ("unit_half", Some((5, 1)))],
    );
    assert_rows(
        &computations(&mutant),
        &[("unit_lone_dot", Some((0, 0))), ("unit_half", Some((5, 1)))],
    );
}

/// Source: the package's `Using it` example. Promise class: durable
/// invariant.
/// MEASURED: after the roots load, executing the entry's checked fences
/// succeeds, so the minutes example kernel-checks.
/// CLAIMED: the documented composition of `duration_decimal_value` and
/// `duration_suffix_scale` holds.
/// THE GAP: the roots loader records but never executes `ken example`
/// fences; without this test the example is checked only by a manual
/// `ken check`. A stale example is breaking.
#[test]
fn using_it_example_checks() {
    let mut env = loaded();
    env.execute_loaded_entry_checked_fences(MODULE)
        .expect("DurationText checked fences execute");
}
