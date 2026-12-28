//! A checked export is saved, read back in a process that has not seen its
//! source, and admitted by the kernel again. Changed files are refused.
//!
//! SOURCE: `spec/10-kernel/18-judgments.md` §4.2 (admission, and who owes
//! well-formed terms) and §5 (what is assumed is visible),
//! `spec/40-runtime/46-checked-core-package.md` §3.2 (names and canonical
//! octets), `spec/40-runtime/49-library-artifact-contract.md` §6 step 3 (the
//! consumer's kernel checks an imported export's closure).
//!
//! Durable invariant for every row here, but for the version and the limit of
//! depth, which are normative compatibility vectors of version 0. MEASURED:
//! what the reader gives back, or the step at which it refuses. CLAIMED: no
//! octets give an accepted declaration whose type and assumptions the answer
//! does not show. THE GAP: the changes are the listed ones and single octets of
//! one small file, not every file; no export is run after it is read.

use std::path::PathBuf;
use std::process::Command;

use ken_elaborator::checked_core::{canonical_symbol_bytes, StableSymbol, SymbolNamespace};
use ken_elaborator::saved_export::{
    assumptions_reached, read_saved_export, saved_export_digest, write_saved_export, Assumption,
    ReadExport, SavedExportError, MAX_SAVED_DEPTH,
};
use ken_elaborator::{ElabEnv, NumericLitVal};
use ken_kernel::{declare_postulate, Level, Term};

/// The stack that `read_saved_export` asks for, and that the `ken` tool gives
/// its elaboration. Stated, because the rows on depth depend on it.
const STACK_BYTES: usize = 256 * 1024 * 1024;

fn on_stated_stack(body: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(STACK_BYTES)
        .spawn(body)
        .unwrap()
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
}

// --- sources ----------------------------------------------------------------

const FLAGS: &str = "
data Flag = Up | Down

fn flip (f : Flag) : Flag = match f { Up ↦ Down; Down ↦ Up }

const up : Flag = Up

def Sign = Flag

fn same (s : Sign) : Sign = s

theorem flip_twice (f : Flag) : Equal Flag (flip (flip f)) f =
  match f { Up ↦ Proved; Down ↦ Proved }

theorem flip_moves (f : Flag) : Equal Flag f (flip f) → Bottom =
  match f { Up ↦ λe. e; Down ↦ λe. e }

data Chain = End | Link Chain

fn even (c : Chain) : Bool = match c { End ↦ True; Link rest ↦ odd rest }

fn odd (c : Chain) : Bool = match c { End ↦ False; Link rest ↦ even rest }
";

const LITERALS: &str = r#"
data All = MkAll String String Bytes Float Float32 Decimal Int64

const all : All = MkAll "é" "é" b"\x00a" 0.5 1.5f32 0.1d 9007199254740993
"#;

fn elaborated(source: &str) -> ElabEnv {
    let mut env = ElabEnv::new().expect("prelude");
    env.elaborate_file(source)
        .expect("the source of a row is lawful Ken");
    env
}

fn loaded(module: &str) -> ElabEnv {
    let catalog = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    let mut env = ElabEnv::new().expect("prelude");
    env.elaborate_module_from_roots(&[catalog], module)
        .unwrap_or_else(|error| panic!("{module}: {error:?}"));
    env
}

fn saved(env: &ElabEnv, name: &str) -> Vec<u8> {
    write_saved_export(env, env.globals[name]).unwrap_or_else(|error| panic!("{name}: {error}"))
}

thread_local! {
    /// The reader's prelude, one for each row: a refusal must not change it.
    static PRELUDE: ElabEnv = ElabEnv::new().expect("prelude");
}

fn read_as(octets: &[u8], expected: [u8; 32]) -> Result<ReadExport, SavedExportError> {
    PRELUDE.with(|prelude| read_saved_export(prelude, octets, expected))
}

fn read(octets: &[u8]) -> Result<ReadExport, SavedExportError> {
    read_as(octets, saved_export_digest(octets))
}

fn refusal(octets: &[u8]) -> SavedExportError {
    match read(octets) {
        Err(error) => error,
        Ok(export) => panic!("accepted, with the assumptions {:?}", export.assumptions),
    }
}

// --- the form of a file, apart from the code under test ---------------------

fn number(value: usize) -> Vec<u8> {
    (value as u64).to_be_bytes().to_vec()
}

fn block(octets: &[u8]) -> Vec<u8> {
    [number(octets.len()), octets.to_vec()].concat()
}

fn text(value: &str) -> Vec<u8> {
    block(value.as_bytes())
}

fn list(entries: &[Vec<u8>]) -> Vec<u8> {
    [number(entries.len()), entries.concat()].concat()
}

fn symbol(namespace: SymbolNamespace, parts: &[&str]) -> StableSymbol {
    StableSymbol::new(namespace, parts.iter().map(|part| part.to_string()))
}

fn source(name: &str) -> StableSymbol {
    symbol(SymbolNamespace::Declaration, &["source", name])
}

/// A term `tag` that refers to `name` without level arguments.
fn reference(tag: &str, name: &StableSymbol) -> Vec<u8> {
    [text(tag), canonical_symbol_bytes(name), number(0)].concat()
}

struct Cut<'a>(&'a [u8]);

impl<'a> Cut<'a> {
    fn take(&mut self, len: usize) -> &'a [u8] {
        let (first, rest) = self.0.split_at(len);
        self.0 = rest;
        first
    }

    fn number(&mut self) -> usize {
        u64::from_be_bytes(self.take(8).try_into().unwrap()) as usize
    }

    fn block(&mut self) -> &'a [u8] {
        let len = self.number();
        self.take(len)
    }

    fn text(&mut self) -> &'a str {
        std::str::from_utf8(self.block()).unwrap()
    }

    fn named(&mut self) -> StableSymbol {
        assert_eq!(self.text(), "symbol");
        let namespace = match self.text() {
            "decl" => SymbolNamespace::Declaration,
            "ctor" => SymbolNamespace::Constructor,
            "prim" => SymbolNamespace::Primitive,
            other => panic!("{other}"),
        };
        let parts: Vec<&str> = (0..self.number()).map(|_| self.text()).collect();
        symbol(namespace, &parts)
    }

    /// The octets of a name.
    fn symbol(&mut self) -> Vec<u8> {
        canonical_symbol_bytes(&self.named())
    }
}

/// A file in its parts. A group is its kind and lists of declarations; a list
/// of support families also holds the parameter and sort of each.
#[derive(Clone)]
struct Parts {
    root: Vec<u8>,
    prelude: Vec<(Vec<u8>, Vec<u8>)>,
    literals: Vec<(Vec<u8>, String, Vec<u8>)>,
    groups: Vec<Vec<u8>>,
}

impl Parts {
    fn of(octets: &[u8]) -> Self {
        let mut cut = Cut(octets);
        assert_eq!((cut.text(), cut.number()), ("KenSavedExport", 0));
        let root = cut.symbol();
        assert_eq!(cut.text(), "prelude");
        let prelude = (0..cut.number()).map(|_| (cut.symbol(), cut.block().to_vec()));
        let prelude = prelude.collect();
        assert_eq!(cut.text(), "literals");
        let literals = (0..cut.number())
            .map(|_| (cut.symbol(), cut.text().to_string(), cut.block().to_vec()))
            .collect();
        assert_eq!(cut.text(), "groups");
        let groups = (0..cut.number())
            .map(|_| {
                let before = cut.0;
                match cut.text() {
                    "data" => {
                        cut.block();
                        for _ in 0..cut.number() {
                            cut.number();
                            cut.text();
                            cut.block();
                        }
                    }
                    "postulate" => {
                        cut.block();
                    }
                    "definitions" => {
                        for _ in 0..2 {
                            for _ in 0..cut.number() {
                                cut.block();
                            }
                        }
                    }
                    other => panic!("{other}"),
                }
                before[..before.len() - cut.0.len()].to_vec()
            })
            .collect();
        assert!(cut.0.is_empty());
        Self {
            root,
            prelude,
            literals,
            groups,
        }
    }

    fn octets(&self) -> Vec<u8> {
        let prelude = self.prelude.iter();
        let prelude = prelude.map(|(name, digest)| [name.clone(), block(digest)].concat());
        let literals = self.literals.iter();
        let literals =
            literals.map(|(ty, kind, value)| [ty.clone(), text(kind), block(value)].concat());
        [
            text("KenSavedExport"),
            number(0),
            self.root.clone(),
            text("prelude"),
            list(&prelude.collect::<Vec<_>>()),
            text("literals"),
            list(&literals.collect::<Vec<_>>()),
            text("groups"),
            list(&self.groups),
        ]
        .concat()
    }

    /// The place of the group that starts with the declaration of `name`.
    fn group(&self, name: &str) -> usize {
        let name = canonical_symbol_bytes(&source(name));
        let found = self.groups.iter().position(|group| {
            let mut cut = Cut(group);
            if cut.text() == "definitions" {
                while cut.number() == 0 {}
                cut = Cut(cut.0);
            }
            let mut declaration = Cut(cut.block());
            declaration.text();
            declaration.symbol() == name
        });
        found.expect("the file has this group")
    }

    /// The octets of the only declaration in the group of `name`.
    fn declaration(&self, name: &str) -> Vec<u8> {
        let mut cut = Cut(&self.groups[self.group(name)]);
        if cut.text() == "definitions" {
            assert_eq!((cut.number(), cut.number()), (0, 1));
        }
        cut.block().to_vec()
    }
}

fn definition(declaration: &[u8]) -> Vec<u8> {
    [
        text("definitions"),
        number(0),
        number(1),
        block(declaration),
    ]
    .concat()
}

fn transparent(name: &str, ty: &[u8], body: &[u8]) -> Vec<u8> {
    let name = canonical_symbol_bytes(&source(name));
    [
        text("transparent"),
        name,
        text("level_params"),
        number(0),
        ty.to_vec(),
        body.to_vec(),
    ]
    .concat()
}

fn postulate(name: &str, ty: &[u8]) -> Vec<u8> {
    let symbol = canonical_symbol_bytes(&source(name));
    let head = [
        text("opaque"),
        symbol,
        text(name),
        text("level_params"),
        number(0),
    ]
    .concat();
    [text("postulate"), block(&[head, ty.to_vec()].concat())].concat()
}

fn replaced(octets: &[u8], old: &[u8], new: &[u8]) -> Vec<u8> {
    let at = octets.windows(old.len()).position(|window| window == old);
    let at = at.expect("the octets to change are there");
    [&octets[..at], new, &octets[at + old.len()..]].concat()
}

// --- AC-1 and AC-2: another process -----------------------------------------

fn hex(octets: &[u8]) -> String {
    octets.iter().map(|octet| format!("{octet:02x}")).collect()
}

fn lines(assumptions: &[Assumption]) -> Vec<String> {
    let line = |a: &Assumption| format!("assumes {} {:?} {}", a.symbol, a.kind, hex(&a.statement));
    assumptions.iter().map(line).collect()
}

/// The bits of a float, so that equal lines mean equal values.
fn value(value: &NumericLitVal) -> String {
    match value {
        NumericLitVal::Float(value) => format!("Float {:016x}", value.to_bits()),
        NumericLitVal::Float32(value) => format!("Float32 {:08x}", value.to_bits()),
        other => format!("{other:?}"),
    }
}

/// Started by [`given_back`] in an empty folder, with only the file and its
/// digest.
#[test]
#[ignore = "the child of the rows on another process"]
fn child_reads_one_file() {
    on_stated_stack(|| {
        let octets = std::fs::read("export").unwrap();
        let expected = std::env::var("SAVED_EXPORT_DIGEST").unwrap();
        let expected: Vec<u8> = (0..32)
            .map(|at| u8::from_str_radix(&expected[2 * at..2 * at + 2], 16).unwrap())
            .collect();
        let prelude = ElabEnv::new().expect("prelude");
        let export =
            read_saved_export(&prelude, &octets, expected.try_into().unwrap()).expect("accepted");
        assert_eq!(export.write().unwrap(), octets, "written again");
        let mut out = lines(&export.assumptions);
        for symbol in export.names.keys() {
            if let Some(octets) = export.declaration_octets(symbol) {
                out.push(format!("declares {symbol} {}", hex(&octets)));
            }
        }
        for literal in export.literals.values() {
            out.push(format!("value {}", value(literal)));
        }
        std::fs::write("answer", out.join("\n")).unwrap();
    });
}

fn given_back(octets: &[u8]) -> Vec<String> {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("export"), octets).unwrap();
    let child = Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "child_reads_one_file"])
        .current_dir(folder.path())
        .env("SAVED_EXPORT_DIGEST", hex(&saved_export_digest(octets)))
        .env_remove("RUST_MIN_STACK")
        .output()
        .unwrap();
    assert!(child.status.success(), "{child:?}");
    let answer = std::fs::read_to_string(folder.path().join("answer")).unwrap();
    answer.lines().map(String::from).collect()
}

/// The declarations that a file holds, as the writer took them from the kernel
/// environment of the source.
fn held(octets: &[u8]) -> Vec<String> {
    let mut held = Vec::new();
    for group in Parts::of(octets).groups {
        let mut cut = Cut(&group);
        let kind = cut.text().to_string();
        let mut add = |declaration: &[u8]| {
            held.push(hex(declaration));
        };
        match kind.as_str() {
            "definitions" => {
                for _ in 0..2 {
                    for _ in 0..cut.number() {
                        add(cut.block());
                    }
                }
            }
            "data" => {
                add(cut.block());
                for _ in 0..cut.number() {
                    cut.number();
                    cut.text();
                    add(cut.block());
                }
            }
            _ => add(cut.block()),
        }
    }
    held
}

/// Returns the declarations from source and the assumptions that `name` has.
fn comes_back(env: &ElabEnv, name: &str) -> (usize, Vec<Assumption>) {
    let octets = saved(env, name);
    let answer = given_back(&octets);
    let assumed = assumptions_reached(env, env.globals[name]).unwrap();
    let assumes = answer.iter().filter(|line| line.starts_with("assumes "));
    assert_eq!(
        assumes.cloned().collect::<Vec<_>>(),
        lines(&assumed),
        "{name}"
    );
    let held = held(&octets);
    for declaration in &held {
        let given = answer.iter().filter(|line| {
            line.starts_with("declares ") && line.split(' ').next_back() == Some(declaration)
        });
        assert_eq!(given.count(), 1, "{name}: {declaration}");
    }
    (held.len(), assumed)
}

fn assumed_from_source(assumed: &[Assumption]) -> Vec<String> {
    let source = assumed
        .iter()
        .filter(|a| a.symbol.components[0] == "source");
    source.map(|a| a.symbol.components.join(".")).collect()
}

#[test]
fn an_export_with_its_own_data_type_and_one_with_a_proof_come_back() {
    on_stated_stack(|| {
        let env = loaded("Data.Finite.Finite");
        let (declarations, assumed) = comes_back(&env, "Data.Finite.Finite.pair_finite");
        assert!(declarations > 2);
        assert_eq!(assumed, []);
        let (declarations, assumed) = comes_back(&env, "Data.Finite.Finite.fin_elements_cover");
        assert!(declarations > 2);
        assert_eq!(assumed, []);
    });
}

#[test]
fn an_export_that_depends_on_a_postulate_comes_back() {
    on_stated_stack(|| {
        let env = loaded("Data.Text.StringBijection");
        let name = "Data.Text.StringBijection.string_to_list_char_injective";
        let (_, assumed) = comes_back(&env, name);
        assert_eq!(
            assumed_from_source(&assumed),
            ["source.Data.Text.StringBijection.string_to_list_char_retraction#0"]
        );
    });
}

#[test]
fn a_data_type_with_support_families_comes_back() {
    on_stated_stack(|| {
        let env = loaded("Data.Collections.Map");
        let name = "Data.Collections.Map.size";
        let tree = env.globals["Data.Collections.Map.Tree"];
        assert!(!env.env.all_supports_for(tree).is_empty());
        let (declarations, _) = comes_back(&env, name);
        // `size`, `Tree`, and the families that the kernel made for `Tree`.
        assert!(declarations >= 2 + env.env.all_supports_for(tree).len());
    });
}

#[test]
fn mutual_recursion_comes_back() {
    on_stated_stack(|| {
        let (declarations, assumed) = comes_back(&elaborated(FLAGS), "even");
        assert_eq!((declarations, assumed.len()), (3, 0));
    });
}

#[test]
fn a_literal_of_each_kind_comes_back_with_its_value() {
    on_stated_stack(|| {
        let env = elaborated(LITERALS);
        comes_back(&env, "all");
        let octets = saved(&env, "all");
        let answer = given_back(&octets);
        let values: std::collections::BTreeSet<&str> = answer
            .iter()
            .filter_map(|line| line.strip_prefix("value "))
            .collect();
        // The two equal strings are one literal.
        assert_eq!(
            answer
                .iter()
                .filter(|line| line.starts_with("value "))
                .count(),
            6
        );
        for expected in [
            "Str(NfcString(\"é\"))",
            "Bytes([0, 97])",
            "Float 3fe0000000000000",
            "Float32 3fc00000",
            "Decimal { coeff: 1, exp: -1 }",
            "Int(9007199254740993)",
        ] {
            assert!(values.contains(expected), "{expected}: {values:?}");
        }
    });
}

/// The kernel admits a definition whose type names a companion of its group.
/// No library export needs such a group, so the row puts two groups together.
#[test]
fn a_group_with_a_companion_is_admitted() {
    on_stated_stack(|| {
        let mut parts = Parts::of(&saved(&elaborated(FLAGS), "same"));
        let (sign, same) = (parts.declaration("Sign"), parts.declaration("same"));
        let (at, last) = (parts.group("Sign"), parts.group("same"));
        parts.groups[at] = [
            text("definitions"),
            list(&[block(&sign)]),
            list(&[block(&same)]),
        ]
        .concat();
        parts.groups.remove(last);
        let export = read(&parts.octets()).expect("accepted");
        assert_eq!(export.declaration_octets(&source("same")), Some(same));
    });
}

// --- AC-3: changed files ----------------------------------------------------

#[test]
fn a_file_cut_short_is_refused_at_every_length() {
    on_stated_stack(|| {
        let octets = saved(&elaborated(FLAGS), "flip");
        for len in 0..octets.len() {
            let error = refusal(&octets[..len]);
            assert!(
                matches!(error, SavedExportError::Structure(_)),
                "{len}: {error}"
            );
        }
    });
}

#[test]
fn an_unknown_version_and_another_kind_are_named() {
    on_stated_stack(|| {
        let octets = saved(&elaborated(FLAGS), "flip");
        let version = [text("KenSavedExport"), number(0)].concat();
        let changed = [text("KenSavedExport"), number(1)].concat();
        let error = refusal(&replaced(&octets, &version, &changed));
        assert_eq!(error, SavedExportError::Version { found: 1 });
        let error = refusal(&replaced(
            &octets,
            &text("KenSavedExport"),
            &text("KenOther"),
        ));
        assert_eq!(
            error,
            SavedExportError::Kind {
                found: "KenOther".into()
            }
        );
    });
}

#[test]
fn one_changed_octet_is_refused_by_the_digest() {
    on_stated_stack(|| {
        let octets = saved(&elaborated(FLAGS), "flip");
        let mut changed = octets.clone();
        *changed.last_mut().unwrap() ^= 1;
        let error = read_as(&changed, saved_export_digest(&octets));
        assert!(
            matches!(error, Err(SavedExportError::Digest { .. })),
            "{error:?}"
        );
    });
}

/// Both files are lawful. Only the digest tells which theorem was asked for.
#[test]
fn the_file_of_another_theorem_needs_its_own_digest() {
    on_stated_stack(|| {
        let env = elaborated(FLAGS);
        let (twice, moves) = (saved(&env, "flip_twice"), saved(&env, "flip_moves"));
        let error = read_as(&moves, saved_export_digest(&twice));
        assert!(
            matches!(error, Err(SavedExportError::Digest { .. })),
            "{error:?}"
        );
        let export = read(&moves).expect("accepted under its own digest");
        assert_eq!(export.names[&source("flip_moves")], export.root);
        assert!(!export.names.contains_key(&source("flip_twice")));
    });
}

fn refused_by_kernel(parts: &Parts, name: &str) {
    match refusal(&parts.octets()) {
        SavedExportError::Kernel { symbol, .. } => assert_eq!(symbol, source(name)),
        other => panic!("{other}"),
    }
}

#[test]
fn a_term_that_does_not_have_its_type_is_refused_by_the_kernel() {
    on_stated_stack(|| {
        let flags = elaborated(FLAGS);
        let mut parts = Parts::of(&saved(&flags, "flip_twice"));
        // `flip` with a flag for its body.
        let mut cut = Cut(&parts.declaration("flip"));
        let ty = [
            reference("ind_former", &source("Flag")),
            reference("ind_former", &source("Flag")),
        ];
        let ty = [text("pi"), ty.concat()].concat();
        cut.text();
        let up = symbol(SymbolNamespace::Constructor, &["source", "Flag", "Up"]);
        let at = parts.group("flip");
        parts.groups[at] = definition(&transparent(
            "flip",
            &ty,
            &reference("constructor_ref", &up),
        ));
        refused_by_kernel(&parts, "flip");
    });
}

#[test]
fn the_proof_of_another_theorem_is_refused_by_the_kernel() {
    on_stated_stack(|| {
        let env = elaborated(FLAGS);
        let mut parts = Parts::of(&saved(&env, "flip_twice"));
        let moves = Parts::of(&saved(&env, "flip_moves"));
        let body = |declaration: Vec<u8>| {
            let mut cut = Cut(&declaration);
            cut.text();
            cut.symbol();
            assert_eq!((cut.text(), cut.number()), ("level_params", 0));
            let (ty, body) = cut.0.split_at(term(cut.0));
            (ty.to_vec(), body.to_vec())
        };
        let (ty, _) = body(parts.declaration("flip_twice"));
        let (_, other) = body(moves.declaration("flip_moves"));
        let at = parts.group("flip_twice");
        parts.groups[at] = definition(&transparent("flip_twice", &ty, &other));
        parts.prelude = moves.prelude;
        refused_by_kernel(&parts, "flip_twice");
    });
}

/// The length of the first term in `octets`, for the terms of [`FLAGS`].
fn term(octets: &[u8]) -> usize {
    fn skip(cut: &mut Cut<'_>) {
        let terms = |cut: &mut Cut<'_>| (0..cut.number()).for_each(|_| skip(cut));
        match cut.text() {
            "var" => {
                cut.number();
            }
            "const" | "ind_former" | "constructor_ref" => {
                cut.symbol();
                assert_eq!(cut.number(), 0);
            }
            "elim" => {
                cut.symbol();
                assert_eq!(cut.number(), 0);
                terms(cut);
                skip(cut);
                terms(cut);
                terms(cut);
                skip(cut);
            }
            "pi" | "lam" | "app" | "ascript" => (0..2).for_each(|_| skip(cut)),
            "eq" => (0..3).for_each(|_| skip(cut)),
            "refl" => skip(cut),
            other => panic!("{other}"),
        }
    }
    let mut cut = Cut(octets);
    skip(&mut cut);
    octets.len() - cut.0.len()
}

#[test]
fn a_dependency_left_out_is_refused_by_its_name() {
    on_stated_stack(|| {
        let mut parts = Parts::of(&saved(&elaborated(FLAGS), "flip_twice"));
        let at = parts.group("flip");
        parts.groups.remove(at);
        let error = refusal(&parts.octets());
        let unknown = SavedExportError::UnknownName {
            owner: source("flip_twice"),
            name: source("flip"),
        };
        assert_eq!(error, unknown);
    });
}

/// The kernel would admit this literal and report nothing. The file then holds a
/// proof of `Bottom` without an assumption.
#[test]
fn a_literal_at_an_empty_type_is_refused() {
    on_stated_stack(|| {
        let mut parts = Parts::of(&saved(&elaborated(FLAGS), "flip_moves"));
        parts
            .prelude
            .retain(|(name, _)| hex(name).contains(&hex(b"Bottom")));
        assert_eq!(parts.prelude.len(), 1);
        let bottom = Cut(&parts.prelude[0].0).named();
        parts.root = canonical_symbol_bytes(&source("absurd"));
        let kinds = ["bytes", "string", "float", "float32", "decimal", "integer"];
        for (kind, len) in kinds.into_iter().zip([8, 8, 8, 4, 8, 1]) {
            let value = vec![0; len];
            let literal = symbol(
                SymbolNamespace::Primitive,
                &["literal", &bottom.to_string(), &hex(&value)],
            );
            parts.literals = vec![(canonical_symbol_bytes(&bottom), kind.into(), value)];
            let ty = reference("const", &bottom);
            let proof = transparent("absurd", &ty, &reference("const", &literal));
            parts.groups = vec![definition(&proof)];
            let error = refusal(&parts.octets());
            assert!(
                matches!(&error, SavedExportError::Literal { symbol, .. } if *symbol == literal),
                "{kind}: {error}"
            );
        }
    });
}

#[test]
fn a_literal_that_the_elaborator_does_not_make_is_refused() {
    on_stated_stack(|| {
        let parts = Parts::of(&saved(&elaborated(LITERALS), "all"));
        let rows: [(&str, &[u8]); 6] = [
            ("string", "e\u{301}".as_bytes()),
            ("string", &[0xff]),
            // Out of the range of `Int64`, and in it with an octet too many.
            ("integer", &[1, 0, 0, 0, 0, 0, 0, 0, 0]),
            ("integer", &[0, 1]),
            ("float", &[0; 4]),
            ("decimal", &[0; 3]),
        ];
        for (kind, octets) in rows {
            let mut changed = parts.clone();
            let entry = changed.literals.iter_mut().find(|entry| entry.1 == kind);
            entry.unwrap().2 = octets.to_vec();
            let error = refusal(&changed.octets());
            assert!(
                matches!(error, SavedExportError::Literal { .. }),
                "{kind} {octets:?}: {error}"
            );
        }
    });
}

#[test]
fn an_index_out_of_scope_in_a_constructor_is_refused() {
    on_stated_stack(|| {
        let mut parts = Parts::of(&saved(&elaborated(FLAGS), "even"));
        let link = symbol(SymbolNamespace::Constructor, &["source", "Chain", "Link"]);
        let head = [
            text("constructor"),
            canonical_symbol_bytes(&link),
            number(1),
        ]
        .concat();
        let chain = [head.clone(), reference("ind_former", &source("Chain"))].concat();
        for index in [i64::MAX as usize, i64::MAX as usize - 1, usize::MAX, 1] {
            let far = [head.clone(), text("var"), number(index)].concat();
            let mut changed = parts.clone();
            let at = parts.group("Chain");
            let declaration = replaced(&parts.declaration("Chain"), &chain, &far);
            changed.groups[at] = [text("data"), block(&declaration), number(0)].concat();
            let error = refusal(&changed.octets());
            assert!(
                matches!(error, SavedExportError::Scope { .. }),
                "{index}: {error}"
            );
        }
        parts.groups.clear();
    });
}

#[test]
fn a_changed_recursive_position_is_refused_by_the_comparison() {
    on_stated_stack(|| {
        let mut parts = Parts::of(&saved(&elaborated(FLAGS), "even"));
        let declaration = parts.declaration("Chain");
        // The list of positions of `Link` ends the declaration.
        let tag = text("recursive_positions");
        let at = declaration
            .windows(tag.len())
            .rposition(|window| window == tag)
            .unwrap();
        let (before, positions) = declaration.split_at(at + tag.len());
        let positions = Cut(positions).number();
        let changed = [before.to_vec(), list(&vec![number(7); positions + 1])].concat();
        let at = parts.group("Chain");
        parts.groups[at] = [text("data"), block(&changed), number(0)].concat();
        let error = refusal(&parts.octets());
        assert_eq!(
            error,
            SavedExportError::Compare {
                symbol: source("Chain")
            }
        );
    });
}

#[test]
fn another_prelude_is_refused() {
    on_stated_stack(|| {
        let parts = Parts::of(&saved(&elaborated(FLAGS), "even"));
        for at in 0..parts.prelude.len() {
            let mut changed = parts.clone();
            changed.prelude[at].1[0] ^= 1;
            let error = refusal(&changed.octets());
            assert!(matches!(error, SavedExportError::Prelude { .. }), "{error}");
        }
        assert!(!parts.prelude.is_empty());
    });
}

#[test]
fn an_assumption_that_nothing_uses_is_refused() {
    on_stated_stack(|| {
        let mut parts = Parts::of(&saved(&elaborated(FLAGS), "flip"));
        parts.groups.push(postulate(
            "extra",
            &reference("ind_former", &source("Flag")),
        ));
        let error = refusal(&parts.octets());
        let unused = SavedExportError::Reach {
            symbol: source("extra"),
            listed: true,
        };
        assert_eq!(error, unused);
    });
}

/// A file may assume anything; the answer then says what, not only the name.
#[test]
fn a_changed_assumption_is_reported_with_its_statement() {
    on_stated_stack(|| {
        let flags = Parts::of(&saved(&elaborated(FLAGS), "flip"));
        let flag = reference("ind_former", &source("Flag"));
        let pi = [text("pi"), flag.clone(), flag.clone()].concat();
        let statement = |ty: &[u8]| {
            let mut parts = flags.clone();
            let flip = parts.group("flip");
            parts.groups[flip] = postulate("claim", ty);
            parts.root = canonical_symbol_bytes(&source("claim"));
            let export = read(&parts.octets()).expect("an assumption may be anything");
            assert_eq!(export.assumptions.len(), 1);
            assert_eq!(export.assumptions[0].symbol, source("claim"));
            export.assumptions[0].statement.clone()
        };
        assert_eq!(statement(&flag), flag);
        assert_eq!(statement(&pi), pi);
    });
}

/// A file with the postulate `deep` of the type `ty`, and `Flag` if it needs it.
fn deep(flags: &Parts, ty: &[u8]) -> Vec<u8> {
    let mut parts = flags.clone();
    let flip = parts.group("flip");
    parts.groups[flip] = postulate("deep", ty);
    if !hex(ty).contains(&hex(b"Flag")) {
        parts.groups.remove(parts.group("Flag"));
    }
    parts.root = canonical_symbol_bytes(&source("deep"));
    parts.octets()
}

/// The refusal at one more than the limit says something only because the limit
/// itself does not overflow.
#[test]
fn the_deepest_term_and_level_are_read_and_one_more_is_refused() {
    on_stated_stack(|| {
        let flags = Parts::of(&saved(&elaborated(FLAGS), "flip"));
        let flag = reference("ind_former", &source("Flag"));
        let function = |depth: usize| {
            let step = [text("pi"), flag.clone()].concat();
            [step.repeat(depth - 1), flag.clone()].concat()
        };
        let level = |depth: usize| {
            [
                text("type"),
                text("level_suc").repeat(depth - 1),
                text("level_zero"),
            ]
            .concat()
        };
        let shapes: [&dyn Fn(usize) -> Vec<u8>; 2] = [&function, &level];
        for shape in shapes {
            let octets = deep(&flags, &shape(MAX_SAVED_DEPTH));
            let export = read(&octets).expect("the limit itself is accepted");
            assert_eq!(export.write().unwrap(), octets);
            let error = refusal(&deep(&flags, &shape(MAX_SAVED_DEPTH + 1)));
            assert!(matches!(error, SavedExportError::Structure(_)), "{error}");
        }
    });
}

/// Definitions reach other parts of the kernel than types do.
#[test]
fn the_deepest_definition_is_read() {
    on_stated_stack(|| {
        let mut parts = Parts::of(&saved(&elaborated(FLAGS), "flip"));
        let up = symbol(SymbolNamespace::Constructor, &["source", "Flag", "Up"]);
        let step = [text("app"), reference("const", &source("flip"))].concat();
        let body = [
            step.repeat(MAX_SAVED_DEPTH - 1),
            reference("constructor_ref", &up),
        ]
        .concat();
        let flag = reference("ind_former", &source("Flag"));
        parts
            .groups
            .push(definition(&transparent("deep", &flag, &body)));
        parts.root = canonical_symbol_bytes(&source("deep"));
        let octets = parts.octets();
        assert_eq!(read(&octets).expect("accepted").write().unwrap(), octets);
    });
}

/// Each octet of a small file changed in turn, with a new digest.
#[test]
fn no_changed_octet_is_accepted_as_something_else() {
    on_stated_stack(|| {
        let octets = saved(&elaborated(FLAGS), "flip");
        let (mut accepted, mut refused) = (0, 0);
        for at in 0..octets.len() {
            let mut changed = octets.clone();
            changed[at] ^= 1;
            match read(&changed) {
                Err(_) => refused += 1,
                Ok(export) => {
                    accepted += 1;
                    assert_eq!(export.write().unwrap(), changed, "octet {at}");
                }
            }
        }
        // A constructor that nothing else names may have another name.
        assert_eq!(accepted + refused, octets.len());
        assert!(refused > accepted, "{accepted} accepted, {refused} refused");
    });
}

/// SOURCE: AC-5 of `LANG-CHECK-LOADS-SAVED-MODULES`. The reader compares names,
/// so an environment with a declaration that has none is no prelude to it, and
/// the writer has nothing to call such a declaration.
#[test]
fn a_declaration_without_a_name_is_refused_as_such() {
    on_stated_stack(|| {
        let octets = saved(&elaborated(FLAGS), "flip");
        let mut env = ElabEnv::new().expect("prelude");
        let ty = Term::ty(Level::zero());
        let nameless = declare_postulate(&mut env.env, "it".into(), Vec::new(), ty)
            .expect("a postulate of the kernel");
        for error in [
            read_saved_export(&env, &octets, saved_export_digest(&octets)).err(),
            write_saved_export(&env, nameless).err(),
        ] {
            assert!(
                matches!(error, Some(SavedExportError::Names(_))),
                "{error:?}"
            );
        }
    });
}

#[test]
fn an_environment_with_a_program_in_it_is_no_prelude() {
    on_stated_stack(|| {
        let env = elaborated(FLAGS);
        let octets = saved(&env, "flip");
        let error = read_saved_export(&env, &octets, saved_export_digest(&octets));
        assert!(
            matches!(error, Err(SavedExportError::NotAPrelude { .. })),
            "{error:?}"
        );
    });
}
