//! RT-NATIVE-LIBRARY-EMIT, RT-NATIVE-LIBRARY-SAVED-EXPORTS,
//! RT-NATIVE-LIBRARY-FUNCTION-ARGUMENT-IN-A-RECURSION and
//! RT-NATIVE-LARGE-INTEGERS-SEARCHED-ONE-BY-ONE: `ken native-build --library`
//! makes a static library that another program links and calls, with the files from
//! which that program's kernel can check each export again.
//!
//! **Source.** `spec/40-runtime/49-library-artifact-contract.md` sections 2 to 5 for
//! the companion, the native name, the carriers and the archive,
//! `spec/40-runtime/46-checked-core-package.md` section 1.3 for the saved exports, and
//! `docs/program/issues/RT-NATIVE-LIBRARY-EMIT.md` for the exported function and its
//! numbers. The consumer's half of `conformance/runtime/seed-native-library-contract.md`
//! is in `rt_native_library_import.rs`.
//!
//! **Promise classes.** The octets of the companion and of the preimage of a name are
//! a normative compatibility vector of the contract, so this file writes them out
//! itself. All else is a durable invariant.
//!
//! **MEASURED:** the files of the command, their symbols, and what the adapters write
//! when a C program calls them in one activation. **CLAIMED:** a library's archive
//! holds nothing but its exports' adapters, an adapter answers what the checked
//! function means, and the companion binds the file of each export. **GAP:** the meaning of the large integers is read from the arena
//! by this file's own C, and no optimizing linker is tried.

#![cfg(target_os = "linux")]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use ken_elaborator::checked_core::{StableSymbol, SymbolNamespace};
use ken_elaborator::saved_export::read_saved_export;
use num_bigint::{BigInt, Sign};
use object::read::archive::ArchiveFile;
use object::{Object, ObjectSection, ObjectSymbol};
use sha2::{Digest, Sha256};

const CALLER: &str = include_str!("fixtures/rt_native_library_emit/caller.c");
const PROFILE: &str = "ken-library-static-v1";
const IMPORTS: [&str; 8] = [
    "free",
    "ken_activation_v1_cstack_pop",
    "ken_activation_v1_cstack_push",
    "ken_activation_v1_cstack_top",
    "ken_activation_v1_loop_head",
    "ken_activation_v1_record_region_capacity",
    "ken_text_v1_nfc",
    "malloc",
];

/// Nodes of the invocation's arena that every row but one has more than enough of.
const NODES: u64 = 65_536;

const SUCCESSOR: &str = "pub fn f (x : Int) : Int = add_int x (1 : Int)\n";

/// Exports of every shape and every form of an answer.
const MANY: &str = "
data Labelled = MkLabelled Int Bool
data Numbers = NoNumber | Number Int Numbers

fn counted (left : Nat) (n : Int) : Numbers = match left {
  Zero ↦ NoNumber;
  Suc less ↦ Number n (counted less (add_int n (1 : Int))) }
fn total (numbers : Numbers) : Int = match numbers {
  NoNumber ↦ (0 : Int);
  Number n rest ↦ add_int n (total rest) }
fn all_positive (numbers : Numbers) : Bool = match numbers {
  NoNumber ↦ True;
  Number n rest ↦ match leq_int (1 : Int) n { True ↦ all_positive rest; False ↦ False } }

pub fn less (a : Int) (b : Int) : Int = sub_int a b
pub fn signed (keep : Bool) (n : Int) : Int = match keep { True ↦ n; False ↦ sub_int (0 : Int) n }
pub fn compared (n : Int) : Bool = leq_int n (0 : Int)
pub fn literal (n : Int) : Bool = True
pub fn field (n : Int) : Bool = match MkLabelled n (leq_int n (0 : Int)) { MkLabelled _ small ↦ small }
pub fn negated (b : Bool) : Bool = match b { True ↦ False; False ↦ True }
pub fn walked (n : Int) : Bool = all_positive (counted (Suc (Suc (Suc Zero))) n)
pub fn chosen (b : Bool) : Int → Int = match b { True ↦ λn. add_int n (1 : Int); False ↦ λn. mul_int n (2 : Int) }
pub fn summed (n : Int) : Int = total (counted (Suc (Suc (Suc (Suc Zero)))) n)
pub fn squared (n : Int) : Int = mul_int n n
";

struct Library {
    directory: tempfile::TempDir,
}

#[derive(Clone, Copy, PartialEq)]
enum Scalar {
    Int,
    Bool,
}
use Scalar::{Bool, Int};

fn ken(directory: &Path, exports: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ken"))
        .args(["native-build", "--library"])
        .args(exports)
        .args(["small.ken", "out"].map(|name| directory.join(name)))
        // A library needs neither the support archive nor a C compiler.
        .env("KEN_RUNTIME_SUPPORT_STATICLIB", "/nowhere")
        .env("PATH", "")
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

/// `text` in a folder that finds no catalog above it.
fn source(text: &str) -> tempfile::TempDir {
    source_in(tempfile::tempdir().unwrap(), text)
}

fn source_in(directory: tempfile::TempDir, text: &str) -> tempfile::TempDir {
    std::fs::write(directory.path().join("small.ken"), text).unwrap();
    directory
}

impl Library {
    #[track_caller]
    fn new(text: &str, exports: &[&str]) -> Self {
        let directory = source(text);
        let built = ken(directory.path(), exports);
        assert!(built.status.success(), "{built:?}");
        let library = Self { directory };
        let files = String::from_utf8(built.stdout).unwrap();
        let mut paths = ["libsmall.a", "small.kenlib"]
            .map(|name| library.path(name))
            .to_vec();
        for export in &library.companion().exports {
            paths.push(library.path(&format!("small.{}.kenexport", export.name())));
        }
        let octets = std::fs::read(library.path("small.kenlib")).unwrap();
        let hash = Sha256::digest(&octets[..octets.len() - 32]);
        let hash = hash.iter().map(|octet| format!("{octet:02x}"));
        let mut lines = paths
            .iter()
            .map(|path| path.display().to_string())
            .collect::<Vec<_>>();
        lines.push(format!("companion_hash {}", hash.collect::<String>()));
        assert!(files.lines().eq(&lines), "{files}");
        library
    }

    /// Every file of the library by its name.
    fn files(&self) -> BTreeMap<String, Vec<u8>> {
        std::fs::read_dir(self.path(""))
            .unwrap()
            .map(|entry| {
                let entry = entry.unwrap();
                let name = entry.file_name().into_string().unwrap();
                (name, std::fs::read(entry.path()).unwrap())
            })
            .collect()
    }

    fn path(&self, name: &str) -> PathBuf {
        self.directory.path().join("out").join(name)
    }

    fn archive(&self) -> Vec<u8> {
        std::fs::read(self.path("libsmall.a")).unwrap()
    }

    fn companion(&self) -> Companion {
        Companion::read(&std::fs::read(self.path("small.kenlib")).unwrap())
    }

    /// Links the archive with the runtime support and `CALLER`, and runs `calls`.
    #[track_caller]
    fn call(&self, nodes: u64, calls: &[String]) -> Output {
        let companion = self.companion();
        let mut text = String::from("#include <stddef.h>\n#include <stdint.h>\n");
        for export in &companion.exports {
            text += &format!(
                "extern uint64_t {}(const void *, const void *, void *);\n",
                export.native_name
            );
        }
        text += "static const struct { const char *name; int answers_int; uint64_t (*call)(const void *, const void *, void *); } EXPORTS[] = {\n";
        for export in &companion.exports {
            text += &format!(
                "  {{\"{}\", {}, {}}},\n",
                export.name(),
                i32::from(export.result() == "Int"),
                export.native_name
            );
        }
        let all = u64::MAX;
        text += &format!(
            "}};\nstatic const uint64_t PROFILE[13] = {{3, 104, {all}u, {all}u, 256, \
             {nodes}, 262144, 1048576, 65536, 65536, 262144, 1048576, 65536}};\n{CALLER}"
        );
        let stub = self.path("caller.c");
        std::fs::write(&stub, text).unwrap();
        let program = self.path("caller");
        let linked = Command::new("cc")
            .args(["-Wall", "-Werror", "-Wno-unused-parameter"])
            .arg(&stub)
            .arg(self.path("libsmall.a"))
            .arg(support_archive())
            .args(["-ldl", "-lpthread", "-lm", "-o"])
            .arg(&program)
            .output()
            .unwrap();
        assert!(
            linked.status.success(),
            "{}",
            String::from_utf8_lossy(&linked.stderr)
        );
        let run = Command::new(program)
            .args(calls)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert!(run.status.success(), "{run:?}");
        run
    }

    /// The answers of `calls`, all made in one activation.
    #[track_caller]
    fn answers(&self, calls: &[String]) -> Vec<Answer> {
        let run = self.call(NODES, calls);
        assert!(run.stderr.is_empty(), "{run:?}");
        String::from_utf8(run.stdout)
            .unwrap()
            .lines()
            .map(Answer::read)
            .collect()
    }
}

fn support_archive() -> PathBuf {
    std::env::var_os("KEN_RUNTIME_SUPPORT_STATICLIB")
        .map(PathBuf::from)
        .expect("scripts/ken-cargo and CI name the support archive")
}

#[derive(Clone, Debug, PartialEq)]
enum Answer {
    Trap,
    /// The two words, and the integer for which a large tag stands.
    Words(u64, i64, Option<BigInt>),
}

impl Answer {
    fn read(line: &str) -> Self {
        if line == "trap" {
            return Self::Trap;
        }
        let words = line.split(' ').collect::<Vec<_>>();
        let large = (words.len() > 2).then(|| {
            let sign = if words[2] == "1" {
                Sign::Minus
            } else {
                Sign::Plus
            };
            let limbs = words[3..]
                .iter()
                .map(|limb| u64::from_str_radix(limb, 16).unwrap());
            BigInt::from_biguint(
                sign,
                limbs
                    .rev()
                    .fold(0u8.into(), |sum: num_bigint::BigUint, limb| {
                        (sum << 64) + limb
                    }),
            )
        });
        Self::Words(words[0].parse().unwrap(), words[1].parse().unwrap(), large)
    }

    /// The canonical carrier of an integer: small if it fits 64 bits.
    #[track_caller]
    fn is_int(&self, expected: &BigInt) {
        match (self, i64::try_from(expected)) {
            (Self::Words(0, value, None), Ok(small)) => assert_eq!(*value, small),
            (Self::Words(1, _, Some(value)), Err(_)) => assert_eq!(value, expected),
            _ => panic!("{self:?} is not the carrier of {expected}"),
        }
    }
}

fn truth(value: bool) -> Answer {
    Answer::Words(u64::from(value), 0, None)
}

fn number(text: &str) -> BigInt {
    text.parse().unwrap()
}

/// The carrier of an integer in the notation of `CALLER`.
fn carrier(value: &BigInt) -> String {
    match i64::try_from(value) {
        Ok(small) => format!("s{small}"),
        Err(_) => {
            let (sign, limbs) = value.to_u64_digits();
            let limbs = limbs
                .iter()
                .map(|limb| format!(",{limb:x}"))
                .collect::<String>();
            format!("b{}{limbs}", u8::from(sign == Sign::Minus))
        }
    }
}

struct Export {
    /// Octets of the canonical stable symbol.
    symbol: Vec<u8>,
    components: Vec<String>,
    shape: Vec<String>,
    native_name: String,
    saved_export_digest: [u8; 32],
    fixity: (String, u64),
}

impl Export {
    fn name(&self) -> &str {
        self.components.last().unwrap()
    }

    fn result(&self) -> &str {
        self.shape.last().unwrap()
    }
}

/// The companion file, read by the text of section 2.2 alone.
struct Companion {
    provider: Vec<u8>,
    package: Vec<String>,
    semantic_hash: u64,
    exports: Vec<Export>,
    /// The names of the exports without a native name.
    checked: Vec<String>,
    /// The public names of section 2.3 with the components of their saved symbols.
    types: Vec<(String, Vec<String>)>,
    /// The digest of the table as it is encoded.
    field_table: Vec<u8>,
    archive_digest: Vec<u8>,
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn raw(&mut self, count: usize) -> &'a [u8] {
        let (taken, rest) = self.0.split_at(count);
        self.0 = rest;
        taken
    }

    fn number(&mut self) -> u64 {
        u64::from_be_bytes(self.raw(8).try_into().unwrap())
    }

    fn text(&mut self) -> String {
        let count = self.number() as usize;
        String::from_utf8(self.raw(count).to_vec()).unwrap()
    }

    fn symbol(&mut self, namespace: &str) -> (Vec<u8>, Vec<String>) {
        let start = self.0;
        assert_eq!(
            (self.text().as_str(), self.text().as_str()),
            ("symbol", namespace)
        );
        let components = (0..self.number()).map(|_| self.text()).collect();
        (start[..start.len() - self.0.len()].to_vec(), components)
    }
}

impl Companion {
    #[track_caller]
    fn read(file: &[u8]) -> Self {
        let (fields, hash) = file.split_at(file.len() - 32);
        assert_eq!(hash, &Sha256::digest(fields)[..], "companion_hash");
        let mut reader = Reader(fields);
        assert_eq!(
            (reader.text().as_str(), reader.number()),
            ("KenNativeLibraryCompanion", 5)
        );
        reader.text();
        assert_eq!(
            reader.text(),
            "spec/40-runtime/49-library-artifact-contract.md"
        );
        let (provider, package) = reader.symbol("module");
        let (semantic_hash, _artifact_hash) = (reader.number(), reader.number());
        assert_eq!(reader.text(), PROFILE);
        let exports = (0..reader.number())
            .map(|_| {
                let (symbol, components) = reader.symbol("decl");
                let shape = (0..=reader.number()).map(|_| reader.text()).collect();
                Export {
                    symbol,
                    components,
                    shape,
                    native_name: reader.text(),
                    saved_export_digest: reader.raw(32).try_into().unwrap(),
                    fixity: (reader.text(), reader.number()),
                }
            })
            .collect::<Vec<_>>();
        assert!(exports.windows(2).all(|two| two[0].symbol < two[1].symbol));
        let checked = (0..reader.number())
            .map(|_| {
                let (_, components) = reader.symbol("decl");
                (reader.raw(32), reader.text(), reader.number());
                components.last().unwrap().clone()
            })
            .collect();
        let types = (0..reader.number())
            .map(|_| {
                let name = reader.text();
                // A data type's symbol, or that of a constructor.
                let mut ahead = Reader(reader.0);
                let namespace = (ahead.text(), ahead.text()).1;
                (name, reader.symbol(&namespace).1)
            })
            .collect::<Vec<_>>();
        assert!(types.windows(2).all(|two| two[0].0 < two[1].0));
        let before = reader.0;
        let records = (0..reader.number())
            .map(|_| {
                let symbol = reader.symbol("decl");
                (0..reader.number()).for_each(|_| drop(reader.text()));
                symbol
            })
            .collect::<Vec<_>>();
        assert!(records.windows(2).all(|two| two[0] < two[1]));
        let field_table = Sha256::digest(&before[..before.len() - reader.0.len()]);
        let archive_digest = reader.raw(32).to_vec();
        let support = reader.text();
        let digest = support.strip_prefix("ken-runtime-support-abi-v0:").unwrap();
        assert!(
            digest.len() == 64
                && digest
                    .bytes()
                    .all(|octet| b"0123456789abcdef".contains(&octet))
        );
        assert_eq!(reader.raw(32), ken_host::TARGET_ABI_MANIFEST_HASH);
        let imports = (0..reader.number())
            .map(|_| reader.text())
            .collect::<Vec<_>>();
        assert_eq!(imports, IMPORTS);
        assert_eq!(reader.number(), 0, "annotations");
        assert!(reader.0.is_empty());
        Self {
            provider,
            package,
            semantic_hash,
            exports,
            checked,
            types,
            field_table: field_table.to_vec(),
            archive_digest,
        }
    }

    /// The names of section 3, from this companion's fields.
    fn derived_names(&self) -> Vec<String> {
        let text = |out: &mut Vec<u8>, text: &str| {
            out.extend((text.len() as u64).to_be_bytes());
            out.extend(text.as_bytes());
        };
        self.exports
            .iter()
            .map(|export| {
                let mut octets = Vec::new();
                text(&mut octets, "KenNativeLibraryExportName");
                octets.extend(2u64.to_be_bytes());
                text(&mut octets, PROFILE);
                octets.extend(&self.provider);
                octets.extend(self.semantic_hash.to_be_bytes());
                octets.extend(&export.symbol);
                octets.extend((export.shape.len() as u64 - 1).to_be_bytes());
                export
                    .shape
                    .iter()
                    .for_each(|scalar| text(&mut octets, scalar));
                octets.extend(&self.field_table);
                let digest = Sha256::digest(octets);
                format!(
                    "ken_lib_v1_{}",
                    digest
                        .iter()
                        .map(|octet| format!("{octet:02x}"))
                        .collect::<String>()
                )
            })
            .collect()
    }
}

/// Every member's Global and undefined symbols, and its sections that a program
/// could write to or that run by themselves.
fn members(archive: &[u8]) -> Vec<(Vec<String>, Vec<String>, Vec<String>)> {
    ArchiveFile::parse(archive)
        .unwrap()
        .members()
        .map(|member| {
            let object = object::File::parse(member.unwrap().data(archive).unwrap()).unwrap();
            let names = |keep: &dyn Fn(&object::Symbol<'_, '_>) -> bool| {
                object
                    .symbols()
                    .filter(|symbol| keep(symbol))
                    .map(|symbol| symbol.name().unwrap().to_string())
                    .filter(|name| !name.is_empty())
                    .collect::<Vec<_>>()
            };
            let sections = object.sections().filter(|section| {
                let object::SectionFlags::Elf { sh_flags } = section.flags() else {
                    unreachable!()
                };
                let writable =
                    sh_flags & u64::from(object::elf::SHF_WRITE | object::elf::SHF_TLS) != 0;
                let name = section.name().unwrap();
                (writable && section.size() != 0) || name.contains("init") || name.contains("tors")
            });
            (
                names(&|symbol| !symbol.is_undefined() && symbol.is_global()),
                names(&|symbol| symbol.is_undefined()),
                sections
                    .map(|section| section.name().unwrap().to_string())
                    .collect(),
            )
        })
        .collect()
}

#[test]
fn a_library_holds_the_adapter_of_its_export_and_nothing_else() {
    let library = Library::new(SUCCESSOR, &["f"]);
    let (archive, companion) = (library.archive(), library.companion());
    assert_eq!(companion.archive_digest, &Sha256::digest(&archive)[..]);
    let [export] = &companion.exports[..] else {
        panic!("one export")
    };
    assert_eq!(companion.package, ["small"]);
    assert_eq!(export.components, ["small", "f"]);
    assert_eq!(export.shape, ["Int", "Int"]);
    assert_eq!([export.native_name.clone()], companion.derived_names()[..]);
    assert_eq!(export.fixity, ("infixl".to_string(), 9));
    let [(global, undefined, sections)] = &members(&archive)[..] else {
        panic!("one member")
    };
    assert_eq!(global, &[export.native_name.clone()]);
    assert!(
        undefined
            .iter()
            .all(|name| IMPORTS.contains(&name.as_str())),
        "{undefined:?}"
    );
    assert!(sections.is_empty(), "{sections:?}");
}

const HELPED: &str = "
fn step (n : Int) : Int = add_int n (1 : Int)
pub fn f (n : Int) : Int = step n
pub fn g (n : Int) : Bool = leq_int n (0 : Int)
";

/// Calls `body` on the stack that `read_saved_export` asks for
/// (`46-checked-core-package.md` section 1.3).
fn on_the_readers_stack(body: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(256 * 1024 * 1024)
        .spawn(body)
        .unwrap()
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
}

/// The kernel of a program that has only the library's files admits each export and
/// what it calls. The digest is the one that the companion holds.
#[test]
fn each_export_is_checked_again_from_its_file() {
    let library = Library::new(HELPED, &["g", "f"]);
    let (companion, files) = (library.companion(), library.files());
    let expected = [
        "libsmall.a",
        "small.f.kenexport",
        "small.g.kenexport",
        "small.kenlib",
    ];
    assert!(files.keys().eq(expected), "{:?}", files.keys());
    let exports = companion.exports.into_iter().map(|export| {
        let octets = files[&format!("small.{}.kenexport", export.name())].clone();
        (export, octets)
    });
    let exports = exports.collect::<Vec<_>>();
    on_the_readers_stack(move || {
        let prelude = ken_elaborator::ElabEnv::new().unwrap();
        for ((export, octets), calls_step) in exports.iter().zip([true, false]) {
            let read = read_saved_export(&prelude, octets, export.saved_export_digest).unwrap();
            // Section 6: the entry's symbol with `source` as its package.
            let source = |name: &str| {
                let components = ["source", name].map(String::from);
                StableSymbol::new(SymbolNamespace::Declaration, components)
            };
            assert_eq!(export.components, ["small", export.name()]);
            assert_eq!(read.names.get(&source(export.name())), Some(&read.root));
            assert_eq!(read.names.contains_key(&source("step")), calls_step);
        }
    });
}

/// One entry of the export table, put together from the text of section 2.2, stands
/// in the companion, and `companion_hash` covers its last field.
#[test]
fn the_companion_binds_the_file_of_an_export() {
    let library = Library::new(HELPED, &["f"]);
    let files = library.files();
    let digest = Sha256::digest(&files["small.f.kenexport"]);
    let mut entry = Vec::new();
    let number = |entry: &mut Vec<u8>, number: u64| entry.extend(number.to_be_bytes());
    let text = |entry: &mut Vec<u8>, text: &str| {
        entry.extend((text.len() as u64).to_be_bytes());
        entry.extend(text.as_bytes());
    };
    // The stable symbol.
    text(&mut entry, "symbol");
    text(&mut entry, "decl");
    number(&mut entry, 2);
    text(&mut entry, "small");
    text(&mut entry, "f");
    // The shape: the number of arguments, and the types.
    number(&mut entry, 1);
    text(&mut entry, "Int");
    text(&mut entry, "Int");
    text(&mut entry, &library.companion().derived_names()[0]);
    entry.extend(&digest);

    let (fields, hash) = files["small.kenlib"].split_at(files["small.kenlib"].len() - 32);
    let at = fields
        .windows(entry.len())
        .position(|octets| octets == entry)
        .expect("the entry stands in the companion");
    // The fixity in force stands last: `f` has no declaration of one.
    let mut fixity = Vec::new();
    text(&mut fixity, "infixl");
    number(&mut fixity, 9);
    assert!(fields[at + entry.len()..].starts_with(&fixity));
    assert_eq!(hash, &Sha256::digest(fields)[..]);
    let mut changed = fields.to_vec();
    changed[at + entry.len() - 1] ^= 1;
    assert_ne!(hash, &Sha256::digest(changed)[..]);
}

/// The names are given in another order, and the folders have other names.
#[test]
fn the_same_source_gives_the_same_octets_in_every_file() {
    let of = |exports: &[&str]| Library::new(HELPED, exports).files();
    let files = of(&["f", "g"]);
    assert_eq!(files.len(), 4);
    assert!(files == of(&["f", "g"]));
    assert!(files == of(&["g", "f"]));
}

/// A saved export holds no term deeper than 512
/// (`46-checked-core-package.md` section 1.3). The other export alone builds.
#[test]
fn an_export_that_cannot_be_saved_refuses_the_library() {
    let deep = format!(
        "pub fn g (n : Int) : Int = n\npub fn f (n : Int) : Int = {}n{}\n",
        "add_int (".repeat(600),
        ") n".repeat(600)
    );
    let directory = source(&deep);
    let built = ken(directory.path(), &["g", "f"]);
    let error = String::from_utf8(built.stderr).unwrap();
    assert_eq!(built.status.code(), Some(1), "{error}");
    for part in ["E0092", "library export f: it cannot be saved"] {
        assert!(error.contains(part), "{error}");
    }
    assert!(!directory.path().join("out").exists());
    Library::new(&deep, &["g"]);
}

/// `f` adds one to a number of any size, on both sides of each change of carrier:
/// 56 bits fit an immediate word, 64 bits a small integer.
#[test]
fn the_adapter_answers_what_the_function_means() {
    let library = Library::new(SUCCESSOR, &["f"]);
    let given = [
        "41",
        "9223372036854775808",
        "1152921504606846976",
        "36028797018963967",
        "9223372036854775807",
        "-1",
        "-9223372036854775809",
        "-340282366920938463463374607431768211457",
    ]
    .map(number);
    // One activation: a later call must neither release nor write over an answer.
    let calls = given
        .iter()
        .map(|n| format!("f {}", carrier(n)))
        .collect::<Vec<_>>();
    let answers = library.answers(&calls);
    assert_eq!(answers.len(), given.len());
    for (answer, n) in answers.iter().zip(&given) {
        answer.is_int(&(n + 1));
    }
    answers[0].is_int(&number("42"));
    answers[1].is_int(&number("9223372036854775809"));
}

#[test]
fn arguments_and_answers_of_every_shape_cross_the_boundary() {
    let shapes: [(&str, &[Scalar]); 10] = [
        ("less", &[Int, Int, Int]),
        ("signed", &[Bool, Int, Int]),
        ("compared", &[Int, Bool]),
        ("literal", &[Int, Bool]),
        ("field", &[Int, Bool]),
        ("negated", &[Bool, Bool]),
        ("walked", &[Int, Bool]),
        ("chosen", &[Bool, Int, Int]),
        ("summed", &[Int, Int]),
        ("squared", &[Int, Int]),
    ];
    let library = Library::new(MANY, &shapes.map(|(name, _)| name));
    let companion = library.companion();
    for (name, shape) in shapes {
        let export = companion
            .exports
            .iter()
            .find(|export| export.name() == name)
            .unwrap();
        let spelled = shape
            .iter()
            .map(|scalar| if *scalar == Int { "Int" } else { "Bool" });
        assert!(
            export.shape.iter().map(String::as_str).eq(spelled),
            "{name}"
        );
    }
    let mut global = members(&library.archive())
        .into_iter()
        .flat_map(|member| member.0)
        .collect::<Vec<_>>();
    let mut derived = companion.derived_names();
    global.sort();
    derived.sort();
    assert_eq!(global, derived);

    let large = number("100000000000000000000000");
    let (l, both) = (carrier(&large), "r1,0");
    let numbers = [
        ("less s50 s8".to_string(), number("42")),
        (format!("less s8 {l}"), 8 - &large),
        (format!("less {l} s8"), &large - 8),
        (format!("signed {both} {l}"), large.clone()),
        (format!("signed r0,0 {l}"), -&large),
        (
            "signed r0,0 s-9223372036854775808".to_string(),
            number("9223372036854775808"),
        ),
        (format!("chosen {both} s41"), number("42")),
        (format!("chosen r0,0 {l}"), 2 * &large),
        ("summed s10".to_string(), number("46")),
        (format!("squared {l}"), &large * &large),
        // The answer is written where the first argument stood.
        (format!("=less {l} s1"), &large - 1),
        ("=less s50 s8".to_string(), number("42")),
        (format!("=signed r0,0 {l}"), -&large),
    ];
    let calls = numbers
        .iter()
        .map(|(call, _)| call.clone())
        .collect::<Vec<_>>();
    for (answer, (_, expected)) in library.answers(&calls).iter().zip(&numbers) {
        answer.is_int(expected);
    }
    let truths = [
        ("compared s0", true),
        ("compared s1", false),
        ("literal s0", true),
        ("field s0", true),
        ("field s1", false),
        ("negated r1,0", false),
        ("negated r0,0", true),
        ("=negated r0,0", true),
        ("walked s1", true),
        ("walked s-1", false),
    ];
    let answers = library.answers(&truths.map(|(call, _)| call.to_string()));
    assert_eq!(answers, truths.map(|(_, expected)| truth(expected)));
}

#[test]
fn a_carrier_that_the_contract_does_not_know_traps() {
    let library = Library::new(MANY, &["squared", "negated", "signed"]);
    let calls = [
        "squared r2,0",
        "squared r1,9",
        "negated r2,0",
        "negated r1,1",
        "signed r0,1 s1",
        "squared s3",
    ];
    let answers = library.answers(&calls.map(String::from));
    assert_eq!(answers[..5], [const { Answer::Trap }; 5]);
    answers[5].is_int(&number("9"));
}

/// A fault of the function itself. The activation goes on after it.
#[test]
fn a_division_by_zero_in_an_export_traps() {
    let quotient = "pub fn quotient (a : Int) (b : Int) : Int = div_int a b\n";
    let library = Library::new(quotient, &["quotient"]);
    let answers = library.answers(&["quotient s7 s0", "quotient s7 s2"].map(String::from));
    assert_eq!(answers[0], Answer::Trap);
    answers[1].is_int(&number("3"));
}

/// Functions that are given a function and pass it on to themselves.
const PASSED_ON: &str = "
fn upto (k : Nat) (n : Int) : List Int = match k {
  Zero ↦ Nil Int;
  Suc less ↦ Cons Int n (upto less (add_int n (1 : Int))) }
fn five (n : Int) : List Int = upto (Suc (Suc (Suc (Suc (Suc Zero))))) n
fn times (k : Nat) (g : Int → Int) (x : Int) : Int = match k {
  Zero ↦ x;
  Suc less ↦ times less g (g x) }
fn mapped (g : Int → Int) (l : List Int) : List Int = match l {
  Nil ↦ Nil Int;
  Cons x r ↦ Cons Int (g x) (mapped g r) }
fn sum (g : Int → Int) (l : List Int) : Int = match l {
  Nil ↦ (0 : Int);
  Cons x r ↦ add_int (g x) (sum g r) }
fn total (l : List Int) : Int = match l { Nil ↦ (0 : Int); Cons x r ↦ add_int x (total r) }
fn all (p : Int → Bool) (l : List Int) : Bool = match l {
  Nil ↦ True;
  Cons x r ↦ match p x { True ↦ all p r; False ↦ False } }
fn turned (k : Nat) (g : Bool → Bool) (b : Bool) : Bool = match k {
  Zero ↦ b;
  Suc less ↦ turned less g (g b) }
fn grown (k : Nat) (g : Int → Int) (x : Int) : Int = match k {
  Zero ↦ g x;
  Suc less ↦ grown less (λy. g (add_int y (1 : Int))) x }
";

/// The answers of `f`, defined by `export` beside `PASSED_ON`, for small and large
/// integers.
#[track_caller]
fn answers_of_f(export: &str) -> Vec<(BigInt, Answer)> {
    let library = Library::new(&format!("{PASSED_ON}{export}\n"), &["f"]);
    let given = [
        "0",
        "3",
        "4",
        "-7",
        "36028797018963967",
        "9223372036854775807",
        "-100000000000000000000000000000",
    ]
    .map(number);
    let answers = library.answers(
        &given
            .iter()
            .map(|n| format!("f {}", carrier(n)))
            .collect::<Vec<_>>(),
    );
    assert_eq!(answers.len(), given.len());
    given.into_iter().zip(answers).collect()
}

fn sum_of_squares(n: &BigInt) -> BigInt {
    (0..5).map(|k| (n + k) * (n + k)).sum()
}

#[test]
fn a_recursion_applies_the_function_it_is_given() {
    let export = "pub fn f (n : Int) : Int = times (Suc (Suc Zero)) (λx. add_int x (1 : Int)) n";
    for (n, answer) in answers_of_f(export) {
        answer.is_int(&(n + 2));
    }
}

#[test]
fn a_library_maps_a_function_over_a_list() {
    let export = "pub fn f (n : Int) : Int = total (mapped (λx. mul_int x x) (five n))";
    for (n, answer) in answers_of_f(export) {
        answer.is_int(&sum_of_squares(&n));
    }
}

#[test]
fn a_library_folds_a_list_with_a_function() {
    let export = "pub fn f (n : Int) : Int = sum (λx. mul_int x x) (five n)";
    for (n, answer) in answers_of_f(export) {
        answer.is_int(&sum_of_squares(&n));
    }
}

#[test]
fn a_library_tests_every_element_with_a_function() {
    let export = "pub fn f (n : Int) : Bool = all (λx. leq_int x (7 : Int)) (five n)";
    for (n, answer) in answers_of_f(export) {
        assert_eq!(answer, truth(n <= 3.into()));
    }
}

#[test]
fn a_function_passed_to_a_recursion_keeps_what_it_captured() {
    let export = "pub fn f (n : Int) : Int = sum (λx. mul_int x n) (five n)";
    for (n, answer) in answers_of_f(export) {
        answer.is_int(&(&n * (5 * &n + 10)));
    }
}

#[test]
fn a_recursion_applies_a_function_of_truth_values() {
    let export = "pub fn f (b : Bool) : Bool =
  turned (Suc (Suc (Suc Zero))) (λx. match x { True ↦ False; False ↦ True }) b";
    let library = Library::new(&format!("{PASSED_ON}{export}\n"), &["f"]);
    let answers = library.answers(&["f r1,0", "f r0,0"].map(String::from));
    assert_eq!(answers, [false, true].map(truth));
}

/// The fault is in the passed function: in its first call for 0, in its second for
/// 200. The activation goes on after it.
#[test]
fn a_division_by_zero_in_a_passed_function_traps() {
    let export = "pub fn f (n : Int) : Int = times (Suc (Suc Zero)) (λx. div_int (100 : Int) x) n";
    let library = Library::new(&format!("{PASSED_ON}{export}\n"), &["f"]);
    let answers = library.answers(&["f s0", "f s200", "f s7"].map(String::from));
    assert_eq!(answers[..2], [const { Answer::Trap }; 2]);
    answers[2].is_int(&number("7"));
}

/// Here `grown` is given one of two functions, and a label says at run time which
/// one it is. This is the control of the rows above, whose calls have one target
/// each: a library could always make this choice, so the row stays green without
/// the change that the others need.
#[test]
fn a_library_chooses_a_passed_function_at_run_time() {
    let export =
        "pub fn f (n : Int) : Int = grown (Suc (Suc (Suc Zero))) (λx. mul_int x (2 : Int)) n";
    for (n, answer) in answers_of_f(export) {
        answer.is_int(&(2 * (n + 3)));
    }
}

/// The caller gives every large argument a slot of its own, so here two arguments
/// that are equal come in two slots. The library interns both before it compares
/// them; the comparison itself has a row for two slots in `ken-runtime`
/// (`a_comparison_of_two_slots_reads_the_integers_in_them`).
#[test]
fn equal_integers_in_two_slots_are_equal() {
    let exports = "pub fn same (a : Int) (b : Int) : Bool = eq_int a b
pub fn ordered (a : Int) (b : Int) : Bool = leq_int a b
pub fn follows (a : Int) (b : Int) : Bool = eq_int (add_int a (1 : Int)) b
";
    let library = Library::new(exports, &["same", "ordered", "follows"]);
    let large = number("100000000000000000000000000000");
    let (l, next) = (carrier(&large), carrier(&(&large + 1)));
    let (minus, before) = (carrier(&-&large), carrier(&(-&large - 1)));
    let rows = [
        (format!("same {l} {l}"), true),
        (format!("same {l} {next}"), false),
        (format!("same {l} {minus}"), false),
        (format!("same {minus} {minus}"), true),
        (format!("ordered {l} {l}"), true),
        (format!("ordered {next} {l}"), false),
        (format!("ordered {before} {minus}"), true),
        (format!("follows {l} {next}"), true),
        (format!("follows {before} {minus}"), true),
        (format!("follows {l} {l}"), false),
    ];
    let answers = library.answers(&rows.clone().map(|(call, _)| call));
    assert_eq!(answers, rows.map(|(_, expected)| truth(expected)));
}

/// The consumer owns the store, and a full one is a trap that names what is full.
#[test]
fn a_store_that_is_too_small_is_a_trap_with_a_report() {
    let library = Library::new(MANY, &["summed"]);
    let run = library.call(1, &["summed s10".to_string()]);
    assert_eq!(run.stdout, b"trap\n");
    let trace = ken_host::decode_linked_effect_trace(&run.stderr).unwrap();
    let Some(ken_host::TerminalErrorV1::CapacityExhausted(full)) = trace.terminal_error else {
        panic!("{trace:?}")
    };
    assert_eq!(
        (full.scope, full.resource, full.limit),
        (
            ken_host::CapacityScopeV1::Invocation,
            ken_host::CapacityResourceV1::Nodes,
            1,
        )
    );
}

/// The identity is that of the source, not of what is exported from it; the name of
/// an export follows everything that it calls.
#[test]
fn a_native_name_follows_the_meaning_and_not_the_selection() {
    let text = |step: &str| {
        format!("fn step (n : Int) : Int = {step}\npub fn f (n : Int) : Int = step n\npub fn g (n : Int) : Int = n\n")
    };
    let of = |text: &str, exports: &[&str]| {
        let companion = Library::new(text, exports).companion();
        let f = companion
            .exports
            .iter()
            .find(|export| export.name() == "f")
            .unwrap();
        (companion.semantic_hash, f.native_name.clone())
    };
    let one = text("add_int n (1 : Int)");
    let alone = of(&one, &["f"]);
    assert_eq!(alone, of(&one, &["g", "f"]));
    let two = of(&text("add_int n (2 : Int)"), &["f"]);
    assert_ne!(alone.0, two.0);
    assert_ne!(alone.1, two.1);
}

/// A module of a catalog gives its library the module's name, and may keep what it
/// needs from another module.
#[test]
fn a_library_of_a_catalog_module_has_the_name_of_the_module() {
    let directory = tempfile::tempdir().unwrap();
    let packages = directory.path().join("catalog/packages/Some");
    std::fs::create_dir_all(&packages).unwrap();
    std::fs::write(
        packages.join("Step.ken"),
        "pub const step : Int = (1 : Int)\n",
    )
    .unwrap();
    let text = "import Some.Step (step)\n\npub fn f (x : Int) : Int = add_int x step\n";
    std::fs::write(packages.join("Counting.ken"), text).unwrap();
    let library = Library { directory };
    let out = library.path("");
    let built = Command::new(env!("CARGO_BIN_EXE_ken"))
        .args(["native-build", "--library", "f"])
        .args([packages.join("Counting.ken"), out.clone()])
        .output()
        .unwrap();
    assert!(built.status.success(), "{built:?}");
    let companion = Companion::read(&std::fs::read(out.join("Some.Counting.kenlib")).unwrap());
    assert_eq!(companion.package, ["Some.Counting"]);
    assert_eq!(
        companion.exports[0].components,
        ["Some.Counting", "Some", "Counting", "f"]
    );
    let saved = std::fs::read(out.join("Some.Counting.f.kenexport")).unwrap();
    assert_eq!(
        companion.exports[0].saved_export_digest,
        &Sha256::digest(saved)[..]
    );
    // The files under the names that `call` links.
    std::fs::rename(out.join("libSome.Counting.a"), out.join("libsmall.a")).unwrap();
    std::fs::rename(out.join("Some.Counting.kenlib"), out.join("small.kenlib")).unwrap();
    library.answers(&["f s41".to_string()])[0].is_int(&number("42"));
}

/// Section 4.1: an export of any other type has no native name and no adapter, and the
/// build says why.
#[test]
fn an_export_whose_values_do_not_cross_is_listed_without_a_native_name() {
    for (text, reason) in [
        (
            "pub fn f (n : Int) (x : Float) : Int = n",
            "argument 2 is of type Float, which does not cross the boundary of a library",
        ),
        (
            "pub fn f (g : Int → Int) : Int = g (0 : Int)",
            "argument 1 is a function",
        ),
        (
            "data F = MkF Int (Int → Int)\npub fn f (n : Int) : F = MkF n (λx. x)",
            "its result is of F, whose MkF has a field 2 that is a function",
        ),
        (
            "data T = End | More (List (Option T)) Float\npub fn f (x : List T) : Int = (0 : Int)",
            "is of T, whose More has a field 2 that is of type Float",
        ),
        // The kernel sees through any name, the native build through a bare one.
        (
            "const Two (a : Type) : Type = (_ : a) × a\npub fn f (n : Int) : Two Int = (n, n)",
            "its result is a pair behind a name with arguments",
        ),
        (
            "const Two (a : Type) : Type = (_ : a) × a\ndef Mine = Two Int\npub fn f (p : Mine) : Int = p.1",
            "argument 1 is a pair behind a name with arguments",
        ),
        (
            "const Two (a : Type) : Type = (_ : a) × a\npub fn f (l : List (Two Int)) : Int = (0 : Int)",
            "argument 1 is of List, a parameter of which is a pair behind a name with arguments",
        ),
        (
            "pub fn f (n : Int) : ExitCode = ExitCode.Success",
            "its result is the exit code of a program",
        ),
        (
            "pub fn f (n : Int) (same : Equal Int n n) : Int = n",
            "argument 2 is a proof",
        ),
        (
            "pub fn f (n : Int) (x : Int64) : Int = n",
            "argument 2 is of type Int64, which does not cross the boundary of a library",
        ),
        (
            "pub fn f (a : Type) (n : Int) : Int = n",
            "argument 1 is a type",
        ),
        ("pub const f : Int = (1 : Int)", "it takes no argument"),
        // A class in the body alone, or in that of a function in an index, is no part of the
        // type.
        (
            "class C a { one : a; two : a }\ninstance C Int { one = 1; two = 2 }
fn one_of (n : Int) : Int where (c : C Int) = c.one
data At : Int → Type where { MkAt : (n : Int) → At n }
pub fn f (a : Type) (n : Int) (x : At (one_of n)) : Int = one_of n",
            "argument 1 is a type",
        ),
    ] {
        let directory = source(text);
        let built = ken(directory.path(), &["f"]);
        let error = String::from_utf8(built.stderr).unwrap();
        assert!(built.status.success(), "{text}: {error}");
        let note = error
            .lines()
            .find_map(|line| line.strip_prefix("note: a program that uses small.f compiles it: "));
        assert!(note.is_some_and(|note| note.contains(reason)), "{text}: {error}");
        let library = Library { directory };
        let companion = library.companion();
        assert!(companion.exports.is_empty(), "{text}");
        assert_eq!(companion.checked, ["f"], "{text}");
        assert!(members(&library.archive()).is_empty(), "{text}");
    }
}

#[test]
fn an_export_of_another_shape_is_refused_and_nothing_is_written() {
    let refused_in = |directory: tempfile::TempDir, exports: &[&str], reason: &str| {
        let text = std::fs::read_to_string(directory.path().join("small.ken")).unwrap();
        let built = ken(directory.path(), exports);
        let error = String::from_utf8(built.stderr).unwrap();
        assert_eq!(built.status.code(), Some(1), "{text}: {error}");
        assert!(
            error.contains("E0092") && error.contains(reason),
            "{text}: {error}"
        );
        assert!(!directory.path().join("out").exists(), "{text}");
    };
    let refused =
        |text: &str, exports: &[&str], reason: &str| refused_in(source(text), exports, reason);
    for (text, reason) in [
        (
            "class C a { one : a; two : a }\npub fn f (c : C Int) : Int = c.one",
            "argument 1 is or holds a class",
        ),
        (
            "class C a { one : a; two : a }\ndef D = C Int\npub fn f (n : Int) (c : D) : Int = n",
            "argument 2 is or holds a class",
        ),
        (
            "class C a { one : a; two : a }\npub fn f (c : (_ : Int) × C Int) : Int = c.1",
            "argument 1 is or holds a class",
        ),
        (
            "class C a { one : a; two : a }\ndata Box = MkBox Int (C Int)
data Two = MkTwo (List Box)\npub fn f (a : Type) (n : Int) (x : Two) : Int = n",
            "argument 3 is or holds a class",
        ),
        (
            "class C a { one : a; two : a }\ninstance C Int { one = 1; two = 2 }
fn made (n : Int) : C Int = C_instance_Int\npub fn f (a : Type) (n : Int) : C Int = made n",
            "its result is or holds a class",
        ),
        (
            "pub fn f (x : Int) : Int requires Equal Int x 5 = x",
            "it has a `requires` clause",
        ),
        ("pub fn f (a : Type) (n : Int) : Type = List a", "its result is a type"),
        ("pub const f : Type = Int", "its result is a type"),
        (
            "pub fn f (a : Type) (x : a) (y : a) : Omega = Equal a x y",
            "its result is a type",
        ),
        ("fn f (n : Int) : Int = n", "it is not declared `pub`"),
        (
            "pub fn g (n : Int) : Int = n",
            "the source does not declare it",
        ),
    ] {
        refused(text, &["f"], reason);
    }
    refused("pub data F = MkF Int", &["F"], "it has no body");
    refused(SUCCESSOR, &["f", "f"], "it is named twice");
    refused(
        "pub proc f (n : Int) : ITree ConsoleOp console_resp (Result IOError Unit) visits [Console] =
  ITree.Vis ConsoleOp console_resp (Result IOError Unit)
    (ConsoleOp.Write ConsoleStream.Stdout b\"x\")
    (λreply. ITree.Ret ConsoleOp console_resp (Result IOError Unit) reply)",
        &["f"],
        "it has effects",
    );
    // The row of a member of a group.
    refused(
        "pub proc f (n : Nat) (tree : ITree ConsoleOp console_resp Unit)
    : ITree ConsoleOp console_resp Unit visits [Console] =
  match n { Zero ↦ tree; Suc less ↦ g less tree }
proc g (n : Nat) (tree : ITree ConsoleOp console_resp Unit)
    : ITree ConsoleOp console_resp Unit visits [Console] =
  match n { Zero ↦ tree; Suc less ↦ f less tree }",
        &["f"],
        "it has effects",
    );
    // Under the workspace, so that the program finds the catalog.
    let program = source_in(
        tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap(),
        "program capabilities FS AFull

import Capability.Process.Exit (host_pure)

pub fn f (n : Int) : Int = n
proc main (_input : ProcessInput) (_caps : ProgramCaps AFull) : HostIO AFull ExitCode visits [FS] =
  host_pure AFull ExitCode ExitCode.Success
",
    );
    refused_in(program, &["f"], "its source is a program, not a library");
    // A name is the type that it stands for, with arguments too if that is no pair, or a
    // pair with a proof, which is its first part.
    for (name, own) in [
        ("def Count = Int", "Count"),
        ("const Same (a : Type) : Type = a", "Same Int"),
        ("const Same (a : Type) : Type = (x : a) × Equal a x x", "Same Int"),
    ] {
        let text = format!("{name}\npub fn f (n : {own}) : {own} = n\n");
        assert_eq!(
            Library::new(&text, &["f"]).companion().exports[0].shape,
            ["Int", "Int"],
            "{name}"
        );
    }
}
