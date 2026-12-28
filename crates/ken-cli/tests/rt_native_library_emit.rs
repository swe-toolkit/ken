//! RT-NATIVE-LIBRARY-EMIT: `ken native-build --library` makes a static library that
//! another program links and calls.
//!
//! **Source.** `spec/40-runtime/49-library-artifact-contract.md` sections 2 to 5 for
//! the companion, the native name, the carriers and the archive, and
//! `docs/program/issues/RT-NATIVE-LIBRARY-EMIT.md` for the exported function and its
//! numbers. The consumer's half of `conformance/runtime/seed-native-library-contract.md`
//! is not here: no Ken program imports a library yet.
//!
//! **Promise classes.** The octets of the companion and of the preimage of a name are
//! a normative compatibility vector of the contract, so this file writes them out
//! itself. All else is a durable invariant.
//!
//! **MEASURED:** the files of the command, their symbols, and what the adapters write
//! when a C program calls them in one activation. **CLAIMED:** a library's archive
//! holds nothing but its exports' adapters, and an adapter answers what the checked
//! function means. **GAP:** the meaning of the large integers is read from the arena
//! by this file's own C, and no optimizing linker is tried.

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use num_bigint::{BigInt, Sign};
use object::read::archive::ArchiveFile;
use object::{Object, ObjectSection, ObjectSymbol};
use sha2::{Digest, Sha256};

const CALLER: &str = include_str!("fixtures/rt_native_library_emit/caller.c");
const PROFILE: &str = "ken-library-static-v0";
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
        let paths = ["libsmall.a", "small.kenlib"].map(|name| library.path(name));
        assert!(files
            .lines()
            .map(Path::new)
            .eq(paths.iter().map(PathBuf::as_path)));
        library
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
            ("KenNativeLibraryCompanion", 0)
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
                }
            })
            .collect::<Vec<_>>();
        assert!(exports.windows(2).all(|two| two[0].symbol < two[1].symbol));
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
                octets.extend(0u64.to_be_bytes());
                text(&mut octets, PROFILE);
                octets.extend(&self.provider);
                octets.extend(self.semantic_hash.to_be_bytes());
                octets.extend(&export.symbol);
                octets.extend((export.shape.len() as u64 - 1).to_be_bytes());
                export
                    .shape
                    .iter()
                    .for_each(|scalar| text(&mut octets, scalar));
                let digest = Sha256::digest(octets);
                format!(
                    "ken_lib_v0_{}",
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
    // The same source gives the same octets.
    assert_eq!(archive, Library::new(SUCCESSOR, &["f"]).archive());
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
    // The files under the names that `call` links.
    std::fs::rename(out.join("libSome.Counting.a"), out.join("libsmall.a")).unwrap();
    std::fs::rename(out.join("Some.Counting.kenlib"), out.join("small.kenlib")).unwrap();
    library.answers(&["f s41".to_string()])[0].is_int(&number("42"));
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
            "pub fn f (l : List Int) : Int = (0 : Int)",
            "argument 1 is neither an Int nor a Bool",
        ),
        (
            "pub fn f (n : Int) (s : String) : Int = n",
            "argument 2 is neither an Int nor a Bool",
        ),
        (
            "pub fn f (n : Int) : Nat = Zero",
            "its result is neither an Int nor a Bool",
        ),
        (
            "pub fn f (g : Int → Int) : Int = g (0 : Int)",
            "argument 1 is neither an Int nor a Bool",
        ),
        (
            "pub fn f (a : Type) (n : Int) : Int = n",
            "argument 1 is a type",
        ),
        ("pub const f : Int = (1 : Int)", "it takes no argument"),
        ("fn f (n : Int) : Int = n", "it is not declared `pub`"),
        (
            "pub fn g (n : Int) : Int = n",
            "the source does not declare it",
        ),
    ] {
        refused(text, &["f"], reason);
    }
    refused(
        "pub data F = MkF Int",
        &["F"],
        "it is not a function with a body",
    );
    refused(SUCCESSOR, &["f", "f"], "it is named twice");
    refused(
        "pub proc f (n : Int) : ITree ConsoleOp console_resp (Result IOError Unit) visits [Console] =
  ITree.Vis ConsoleOp console_resp (Result IOError Unit)
    (ConsoleOp.Write ConsoleStream.Stdout b\"x\")
    (λreply. ITree.Ret ConsoleOp console_resp (Result IOError Unit) reply)",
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
    // An alias is the type that it stands for.
    let alias = "def Count = Int\npub fn f (n : Count) : Count = n\n";
    assert_eq!(
        Library::new(alias, &["f"]).companion().exports[0].shape,
        ["Int", "Int"]
    );
}
