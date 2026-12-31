//! Builds a library and programs that call it, for the rows of
//! `rt_native_library_import` and `rt_native_library_data_values`, and reads and writes
//! companions by the text of `spec/40-runtime/49-library-artifact-contract.md` alone.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use object::read::archive::ArchiveFile;
use object::{Object, ObjectSymbol};
use sha2::{Digest, Sha256};

pub const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";

/// Reads integers of any size and prints `answer` of them, one to a line, or `none`
/// without an argument.
const INTEGERS: &str = r#"
fn number (digits : List UInt8) (sum : Int) : Int = match digits {
  Nil ↦ sum;
  Cons digit rest ↦
    number rest (add_int (mul_int sum (10 : Int)) (sub_int (uint8_to_int digit) (48 : Int))) }

fn digit (n : Int) : UInt8 = int_to_uint8_raw (add_int n (48 : Int))

fn digits (left : Nat) (n : Int) (done : List UInt8) : List UInt8 = match left {
  Zero ↦ done;
  Suc less ↦ match leq_int n (9 : Int) {
    True ↦ Cons UInt8 (digit n) done;
    False ↦ digits less (div_int n (10 : Int)) (Cons UInt8 (digit (mod_int n (10 : Int))) done) } }

fn plus (a : Nat) (b : Nat) : Nat = match a { Zero ↦ b; Suc less ↦ Suc (plus less b) }
fn twice (n : Nat) : Nat = plus n n
const eighty : Nat = twice (twice (twice (twice (Suc (Suc (Suc (Suc (Suc Zero))))))))

fn text (n : Int) : Bytes = match leq_int (0 : Int) n {
  True ↦ list_to_bytes (digits eighty n (Cons UInt8 (int_to_uint8_raw (10 : Int)) (Nil UInt8)));
  False ↦ bytes_concat b"-" (list_to_bytes
    (digits eighty (sub_int (0 : Int) n) (Cons UInt8 (int_to_uint8_raw (10 : Int)) (Nil UInt8)))) }

fn texts (words : List Bytes) : Bytes = match words {
  Nil ↦ b"";
  Cons word rest ↦ bytes_concat (text (answer (number (bytes_to_list word) (0 : Int)))) (texts rest) }

fn output (words : List Bytes) : Bytes = texts words
"#;

/// Prints `output` of the program's arguments.
const MAIN: &str = r#"
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  match input { MkProcessInput words _ _ ↦
    host_bind FullAccess (Result IOError Unit) ExitCode
      (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout (output words)))
      (λ_. host_pure FullAccess ExitCode ExitCode.Success) }
"#;

const HEAD: &str = "program capabilities FS FullAccess, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

";

/// The source of a program from its import line and the definition of `answer`, or of
/// `output` or `main` instead.
pub fn whole_program(program: &str) -> String {
    let own = |name: &str| program.contains(&format!("{name} "));
    let integers = if own("fn output") || own("proc main") {
        ""
    } else {
        INTEGERS
    };
    let main = if own("proc main") { "" } else { MAIN };
    format!("{HEAD}{program}\n{integers}{main}")
}

/// A folder with a catalog of its own: the two modules that `MAIN` needs, and
/// `modules`.
pub struct Folder(pub tempfile::TempDir);

impl Folder {
    pub fn new(modules: &[(&str, &str)]) -> Self {
        let folder = Self(tempfile::tempdir().unwrap());
        let real = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
        for module in [
            "Capability/Console/Text.ken.md",
            "Capability/Process/Exit.ken.md",
        ] {
            let text = std::fs::read_to_string(real.join(module)).unwrap();
            folder.write(&format!("catalog/packages/{module}"), &text);
        }
        for (module, text) in modules {
            folder.write(&format!("catalog/packages/{module}.ken"), text);
        }
        folder
    }

    /// With the packages of the real catalog that are more than two modules.
    pub fn with_catalog(modules: &[(&str, &str)]) -> Self {
        let folder = Self(tempfile::tempdir().unwrap());
        let real = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
        std::fs::create_dir_all(folder.path("catalog/packages")).unwrap();
        for part in ["Capability", "Core", "Data"] {
            let link = folder.path("catalog/packages").join(part);
            std::os::unix::fs::symlink(real.join(part), link).unwrap();
        }
        for (module, text) in modules {
            folder.write(&format!("catalog/packages/{module}.ken"), text);
        }
        folder
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    pub fn write(&self, name: &str, text: &str) {
        let path = self.path(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    pub fn ken(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
        command.arg("native-build").stdin(Stdio::null());
        command
    }

    pub fn write_program(&self, program: &str) {
        self.write("main.ken", &whole_program(program));
    }

    /// Builds `program` with the companions and hashes of `libraries`.
    pub fn build(&self, program: &str, libraries: &[(PathBuf, String)]) -> Output {
        self.write_program(program);
        let mut command = self.ken();
        for (companion, hash) in libraries {
            command.arg("--import-library").arg(companion).arg(hash);
        }
        command
            .args(["main.ken", "out"].map(|name| self.path(name)))
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
            .output()
            .unwrap()
    }

    pub fn run(&self, arguments: &[&str]) -> Output {
        run(&self.path("out/ken-starter"), arguments)
    }
}

/// One more variable stands in the environment of every program.
pub const VARIABLE: (&str, &str) = ("KEN_LIBRARY_ROW", "is set");

pub fn run(program: &Path, arguments: &[&str]) -> Output {
    Command::new(program)
        .args(arguments)
        .env(VARIABLE.0, VARIABLE.1)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

/// A library built in a folder that no program sees.
pub struct Library {
    pub folder: Folder,
    pub module: String,
    pub hash: String,
}

impl Library {
    #[track_caller]
    pub fn new(module: &str, text: &str, exports: &[&str], modules: &[(&str, &str)]) -> Self {
        Self::in_folder(Folder::new(modules), module, text, exports)
    }

    #[track_caller]
    pub fn in_folder(folder: Folder, module: &str, text: &str, exports: &[&str]) -> Self {
        Self::on(folder, module, text, exports, &[])
    }

    /// Built with `libraries`.
    #[track_caller]
    pub fn on(
        folder: Folder,
        module: &str,
        text: &str,
        exports: &[&str],
        libraries: &[(PathBuf, String)],
    ) -> Self {
        let built = Self::attempt(&folder, module, text, exports, libraries);
        assert!(built.status.success(), "{built:?}");
        // The files, and what the author of a program copies.
        let lines = String::from_utf8(built.stdout).unwrap();
        let hash = lines.lines().last().unwrap();
        let hash = hash.strip_prefix("companion_hash ").unwrap().to_string();
        Self {
            folder,
            module: module.to_string(),
            hash,
        }
    }

    /// What the builder says of the library. One with a path is a module of the catalog.
    pub fn attempt(
        folder: &Folder,
        module: &str,
        text: &str,
        exports: &[&str],
        libraries: &[(PathBuf, String)],
    ) -> Output {
        let source = match module.contains('.') {
            true => format!("catalog/packages/{}.ken", module.replace('.', "/")),
            false => format!("{module}.ken"),
        };
        folder.write(&source, text);
        let mut command = folder.ken();
        for (companion, hash) in libraries {
            command.arg("--import-library").arg(companion).arg(hash);
        }
        let paths = [&source, "lib"].map(|name| folder.path(name));
        let command = command.arg("--library").args(exports).args(paths);
        command.output().unwrap()
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.folder.path("lib").join(name)
    }

    pub fn companion_path(&self) -> PathBuf {
        self.path(&format!("{}.kenlib", self.module))
    }

    pub fn archive_path(&self) -> PathBuf {
        self.path(&format!("lib{}.a", self.module))
    }

    pub fn pinned(&self) -> (PathBuf, String) {
        (self.companion_path(), self.hash.clone())
    }

    pub fn companion(&self) -> Companion {
        Companion::read(&std::fs::read(self.companion_path()).unwrap())
    }

    /// Replaces the companion, and what the request expects with it.
    pub fn rewrite(&mut self, companion: &Companion) {
        let octets = companion.octets();
        std::fs::write(self.companion_path(), &octets).unwrap();
        self.hash = hexadecimal(&Sha256::digest(&octets[..octets.len() - 32]));
    }
}

pub fn hexadecimal(octets: &[u8]) -> String {
    octets.iter().map(|octet| format!("{octet:02x}")).collect()
}

/// The program linked with its libraries and the program compiled with their
/// sources answer `expected`, one line for each argument.
#[track_caller]
pub fn both_answer(
    libraries: &[(&str, &str, &[&str])],
    modules: &[(&str, &str)],
    program: &str,
    rows: &[(&[&str], &str)],
) -> (Folder, Vec<Library>) {
    let built = libraries
        .iter()
        .map(|(module, text, exports)| Library::new(module, text, exports, modules))
        .collect::<Vec<_>>();
    let pins = built.iter().map(Library::pinned).collect::<Vec<_>>();
    // The program's catalog does not have the libraries.
    let separate = Folder::new(modules);
    let output = separate.build(program, &pins);
    assert!(output.status.success(), "separate: {output:?}");

    let mut sources = modules.to_vec();
    sources.extend(libraries.iter().map(|(module, text, _)| (*module, *text)));
    let single = Folder::new(&sources);
    let output = single.build(program, &[]);
    assert!(output.status.success(), "single graph: {output:?}");

    for (arguments, expected) in rows {
        for (name, folder) in [("separate", &separate), ("single graph", &single)] {
            let run = folder.run(arguments);
            assert!(run.status.success(), "{name}, {arguments:?}: {run:?}");
            let answers = String::from_utf8(run.stdout).unwrap();
            assert_eq!(&answers, expected, "{name}, {arguments:?}");
        }
    }
    (separate, built)
}

/// The names that an object defines and those that it leaves undefined.
pub fn symbols(octets: &[u8]) -> (Vec<String>, Vec<String>) {
    let object = object::File::parse(octets).unwrap();
    let names = |undefined: bool| {
        object
            .symbols()
            .filter(|symbol| symbol.is_undefined() == undefined)
            .map(|symbol| symbol.name().unwrap().to_string())
            .collect()
    };
    (names(false), names(true))
}

pub fn object_of(folder: &Folder) -> PathBuf {
    let mut objects = std::fs::read_dir(folder.path("out"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|end| end == "o"));
    let object = objects.next().unwrap();
    assert!(objects.next().is_none(), "one object");
    object
}

pub fn support_archive() -> PathBuf {
    std::env::var_os("KEN_RUNTIME_SUPPORT_STATICLIB")
        .map(PathBuf::from)
        .expect("scripts/ken-cargo and CI name the support archive")
}

/// The program's object linked again, with a C function in place of the library:
/// `declarations`, and a body that answers through `result`. `archive` may define
/// what they name.
pub fn linked_with(
    folder: &Folder,
    native_name: &str,
    declarations: &str,
    body: &str,
    archive: Option<PathBuf>,
) -> PathBuf {
    let stub = std::fs::read_dir(folder.path("out"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.extension().is_some_and(|end| end == "c"))
        .unwrap();
    let source = folder.path("control.c");
    std::fs::write(
        &source,
        format!(
            "#include <stdint.h>\n#include <unistd.h>\n{declarations}\n\
             uint64_t {native_name}(const void *services, const uint64_t *args, uint64_t *result) \
             {{\n{body}\n}}\n"
        ),
    )
    .unwrap();
    let program = folder.path("control");
    let linked = Command::new("cc")
        .arg("-Wl,--gc-sections")
        .args([object_of(folder), stub, source])
        .args(archive)
        .arg(support_archive())
        .args(["-ldl", "-lpthread", "-lm", "-o"])
        .arg(&program)
        .output()
        .unwrap();
    assert!(linked.status.success(), "{linked:?}");
    program
}

/// The companion file by the text of section 2.2 alone, so that a row can change one
/// field and nothing else.
#[derive(Clone)]
pub struct Companion {
    /// Everything before the export table.
    pub head: Vec<u8>,
    pub exports: Vec<Export>,
    /// The exports without a native name.
    pub checked: Vec<CheckedExport>,
    /// The type table: a public name and a symbol.
    pub types: Vec<(String, Vec<u8>)>,
    /// The field table: a record's symbol and the names of its fields.
    pub records: Vec<(Vec<u8>, Vec<String>)>,
    /// The declaration table.
    pub declarations: Vec<Declaration>,
    pub archive_digest: Vec<u8>,
    pub runtime_support_abi: String,
    pub target_abi: Vec<u8>,
    pub imports: Vec<String>,
    /// Everything after the import set.
    pub tail: Vec<u8>,
}

#[derive(Clone)]
pub struct Export {
    pub symbol: Vec<u8>,
    pub shape: Vec<String>,
    pub native_name: String,
    pub saved_export_digest: Vec<u8>,
    /// `None` leaves the field out.
    pub fixity: Option<(String, u64)>,
}

#[derive(Clone)]
pub struct CheckedExport {
    pub symbol: Vec<u8>,
    pub saved_export_digest: Vec<u8>,
    pub fixity: (String, u64),
}

/// An entry of the declaration table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Declaration {
    pub symbol: Vec<u8>,
    pub kind: String,
    pub content: Vec<u8>,
}

/// The content of an entry of the kind `effects`: the own row, the carried row and the
/// charged positions.
pub fn effects(own: &[&str], carried: &[&str], charged: Option<&[bool]>) -> Vec<u8> {
    let mut out = Vec::new();
    for labels in [own, carried] {
        out.extend((labels.len() as u64).to_be_bytes());
        labels.iter().for_each(|label| put(&mut out, label));
    }
    out.extend(u64::from(charged.is_some()).to_be_bytes());
    if let Some(charged) = charged {
        out.extend((charged.len() as u64).to_be_bytes());
        let flags = charged.iter().map(|charged| u64::from(*charged));
        flags.for_each(|flag| out.extend(flag.to_be_bytes()));
    }
    out
}

pub struct Reader<'a>(pub &'a [u8]);

impl<'a> Reader<'a> {
    pub fn raw(&mut self, count: usize) -> &'a [u8] {
        let (taken, rest) = self.0.split_at(count);
        self.0 = rest;
        taken
    }

    pub fn number(&mut self) -> usize {
        u64::from_be_bytes(self.raw(8).try_into().unwrap()) as usize
    }

    pub fn text(&mut self) -> String {
        let count = self.number();
        String::from_utf8(self.raw(count).to_vec()).unwrap()
    }

    /// The octets that `read` goes over.
    pub fn over(&mut self, read: impl FnOnce(&mut Self)) -> Vec<u8> {
        let start = self.0;
        read(self);
        start[..start.len() - self.0.len()].to_vec()
    }

    pub fn symbol(&mut self) -> Vec<u8> {
        self.over(|reader| {
            (reader.text(), reader.text());
            (0..reader.number()).for_each(|_| drop(reader.text()));
        })
    }
}

pub fn put(out: &mut Vec<u8>, text: &str) {
    out.extend((text.len() as u64).to_be_bytes());
    out.extend(text.as_bytes());
}

impl Companion {
    pub fn read(file: &[u8]) -> Self {
        let mut reader = Reader(&file[..file.len() - 32]);
        let head = reader.over(|reader| {
            (reader.text(), reader.number(), reader.text(), reader.text());
            reader.symbol();
            (reader.number(), reader.number(), reader.text());
        });
        let exports = (0..reader.number())
            .map(|_| Export {
                symbol: reader.symbol(),
                shape: (0..=reader.number()).map(|_| reader.text()).collect(),
                native_name: reader.text(),
                saved_export_digest: reader.raw(32).to_vec(),
                fixity: Some((reader.text(), reader.number() as u64)),
            })
            .collect();
        Self {
            head,
            exports,
            checked: (0..reader.number())
                .map(|_| CheckedExport {
                    symbol: reader.symbol(),
                    saved_export_digest: reader.raw(32).to_vec(),
                    fixity: (reader.text(), reader.number() as u64),
                })
                .collect(),
            types: (0..reader.number())
                .map(|_| (reader.text(), reader.symbol()))
                .collect(),
            records: (0..reader.number())
                .map(|_| {
                    let symbol = reader.symbol();
                    let fields = (0..reader.number()).map(|_| reader.text());
                    (symbol, fields.collect())
                })
                .collect(),
            declarations: (0..reader.number())
                .map(|_| {
                    let (symbol, kind) = (reader.symbol(), reader.text());
                    let count = reader.number();
                    let content = reader.raw(count).to_vec();
                    Declaration {
                        symbol,
                        kind,
                        content,
                    }
                })
                .collect(),
            archive_digest: reader.raw(32).to_vec(),
            runtime_support_abi: reader.text(),
            target_abi: reader.raw(32).to_vec(),
            imports: (0..reader.number()).map(|_| reader.text()).collect(),
            tail: reader.0.to_vec(),
        }
    }

    pub fn octets(&self) -> Vec<u8> {
        let mut out = self.head.clone();
        out.extend((self.exports.len() as u64).to_be_bytes());
        for export in &self.exports {
            out.extend(&export.symbol);
            out.extend((export.shape.len() as u64 - 1).to_be_bytes());
            export.shape.iter().for_each(|ty| put(&mut out, ty));
            put(&mut out, &export.native_name);
            out.extend(&export.saved_export_digest);
            if let Some((word, precedence)) = &export.fixity {
                put(&mut out, word);
                out.extend(precedence.to_be_bytes());
            }
        }
        out.extend((self.checked.len() as u64).to_be_bytes());
        for export in &self.checked {
            out.extend(&export.symbol);
            out.extend(&export.saved_export_digest);
            put(&mut out, &export.fixity.0);
            out.extend(export.fixity.1.to_be_bytes());
        }
        out.extend((self.types.len() as u64).to_be_bytes());
        for (name, symbol) in &self.types {
            put(&mut out, name);
            out.extend(symbol);
        }
        out.extend(self.field_table());
        out.extend((self.declarations.len() as u64).to_be_bytes());
        for declaration in &self.declarations {
            out.extend(&declaration.symbol);
            put(&mut out, &declaration.kind);
            out.extend((declaration.content.len() as u64).to_be_bytes());
            out.extend(&declaration.content);
        }
        out.extend(&self.archive_digest);
        put(&mut out, &self.runtime_support_abi);
        out.extend(&self.target_abi);
        out.extend((self.imports.len() as u64).to_be_bytes());
        self.imports.iter().for_each(|name| put(&mut out, name));
        out.extend(&self.tail);
        let hash = Sha256::digest(&out);
        out.extend(hash);
        out
    }

    fn field_table(&self) -> Vec<u8> {
        let mut out = (self.records.len() as u64).to_be_bytes().to_vec();
        for (symbol, fields) in &self.records {
            out.extend(symbol);
            out.extend((fields.len() as u64).to_be_bytes());
            fields.iter().for_each(|field| put(&mut out, field));
        }
        out
    }

    /// Gives each export the native name that section 3 derives from these fields.
    pub fn derive_native_names(&mut self) {
        let mut head = Reader(&self.head);
        (head.text(), head.number(), head.text(), head.text());
        let provider = head.symbol();
        let semantic_hash = head.raw(8).to_vec();
        head.number();
        let profile = head.text();
        let field_table = Sha256::digest(self.field_table());
        for export in &mut self.exports {
            let mut out = Vec::new();
            put(&mut out, "KenNativeLibraryExportName");
            out.extend(2u64.to_be_bytes());
            put(&mut out, &profile);
            out.extend(&provider);
            out.extend(&semantic_hash);
            out.extend(&export.symbol);
            out.extend((export.shape.len() as u64 - 1).to_be_bytes());
            export.shape.iter().for_each(|ty| put(&mut out, ty));
            out.extend(field_table);
            export.native_name = format!("ken_lib_v1_{}", hexadecimal(&Sha256::digest(&out)));
        }
    }
}

pub const CALLS_F: &str = "import L (f)\n\nfn answer (n : Int) : Int = f n\n";

/// A program that calls `f` of `library` is refused with every one of `parts`, before
/// anything is linked.
#[track_caller]
pub fn refused(library: &Library, parts: &[&str]) {
    let folder = Folder::new(&[]);
    let output = folder.build(CALLS_F, &[library.pinned()]);
    let error = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(1), "{error}");
    for part in ["E0093"].iter().chain(parts) {
        assert!(error.contains(part), "{part}: {error}");
    }
    assert!(!folder.path("out").exists());
}

pub fn saved_export(source: &Path, name: &str) -> Vec<u8> {
    let text = std::fs::read_to_string(source).unwrap();
    let name = name.to_string();
    // The stack that the `ken` tool elaborates on.
    std::thread::Builder::new()
        .stack_size(256 * 1024 * 1024)
        .spawn(move || {
            let mut env = ken_elaborator::ElabEnv::new().unwrap();
            env.elaborate_file(&text).unwrap();
            ken_elaborator::saved_export::write_saved_export(&env, env.globals[&name]).unwrap()
        })
        .unwrap()
        .join()
        .unwrap()
}
