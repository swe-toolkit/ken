//! LANG-NATIVE-LIBRARY-CHECKED-IMPORT and LANG-NATIVE-LIBRARY-OPERATOR-FIXITY: a
//! program calls a separately compiled library.
//!
//! **Source.** `spec/40-runtime/49-library-artifact-contract.md` sections 4, 6 and 7,
//! and `42-evaluation.md` section 2 for what is computed once and what can fault.
//!
//! **Promise classes.** That a program answers the same with a library as with the
//! library's source, and that each changed file is refused, are durable invariants.
//! The octets of a companion are a normative compatibility vector, so this file
//! writes them itself.
//!
//! **MEASURED:** exit status and standard output of a program linked with a library,
//! beside the same program compiled together with the library's source; its object's
//! symbols; and the refusal of each changed file. **CLAIMED:** a call reaches the code
//! in the archive, and that code can only be what the pinned companion names. **GAP:**
//! the two builds are compared with each other on the listed inputs, and a library
//! that calls another library does not exist.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use object::read::archive::ArchiveFile;
use object::{Object, ObjectSymbol};
use sha2::{Digest, Sha256};

const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";

const SUCCESSOR: &str = "pub fn f (x : Int) : Int = add_int x (1 : Int)\n";

/// A `main` that reads integers of any size and prints `answer` of them, one to a
/// line, or `none` without an argument.
const MAIN: &str = r#"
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

proc main (input : ProcessInput) (_caps : ProgramCaps AFull)
    : HostIO AFull ExitCode visits [FS, Console] =
  match input { MkProcessInput words _ _ ↦
    host_bind AFull (Result IOError Unit) ExitCode
      (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout (texts words)))
      (λ_. host_pure AFull ExitCode ExitCode.Success) }
"#;

const HEAD: &str = "program capabilities FS AFull, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

";

/// A folder with a catalog of its own: the two modules that `MAIN` needs, and
/// `modules`.
struct Folder(tempfile::TempDir);

impl Folder {
    fn new(modules: &[(&str, &str)]) -> Self {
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

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn write(&self, name: &str, text: &str) {
        let path = self.path(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn ken(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
        command.arg("native-build").stdin(Stdio::null());
        command
    }

    /// Builds `program` (an import line and the definition of `answer`) with the
    /// companions and hashes of `libraries`.
    fn build(&self, program: &str, libraries: &[(PathBuf, String)]) -> Output {
        self.write("main.ken", &format!("{HEAD}{program}\n{MAIN}"));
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

    fn run(&self, arguments: &[&str]) -> Output {
        run(&self.path("out/ken-starter"), arguments)
    }
}

fn run(program: &Path, arguments: &[&str]) -> Output {
    Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

/// A library built in a folder that no program sees.
struct Library {
    folder: Folder,
    module: String,
    hash: String,
}

impl Library {
    #[track_caller]
    fn new(module: &str, text: &str, exports: &[&str], modules: &[(&str, &str)]) -> Self {
        let folder = Folder::new(modules);
        folder.write(&format!("{module}.ken"), text);
        let built = folder
            .ken()
            .arg("--library")
            .args(exports)
            .args([format!("{module}.ken"), "lib".into()].map(|name| folder.path(&name)))
            .output()
            .unwrap();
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

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path("lib").join(name)
    }

    fn companion_path(&self) -> PathBuf {
        self.path(&format!("{}.kenlib", self.module))
    }

    fn archive_path(&self) -> PathBuf {
        self.path(&format!("lib{}.a", self.module))
    }

    fn pinned(&self) -> (PathBuf, String) {
        (self.companion_path(), self.hash.clone())
    }

    fn companion(&self) -> Companion {
        Companion::read(&std::fs::read(self.companion_path()).unwrap())
    }

    /// Replaces the companion, and what the request expects with it.
    fn rewrite(&mut self, companion: &Companion) {
        let octets = companion.octets();
        std::fs::write(self.companion_path(), &octets).unwrap();
        self.hash = hexadecimal(&Sha256::digest(&octets[..octets.len() - 32]));
    }
}

fn hexadecimal(octets: &[u8]) -> String {
    octets.iter().map(|octet| format!("{octet:02x}")).collect()
}

/// The program linked with its libraries and the program compiled with their
/// sources answer `expected`, one line for each argument.
#[track_caller]
fn both_answer(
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
fn symbols(octets: &[u8]) -> (Vec<String>, Vec<String>) {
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

fn object_of(folder: &Folder) -> PathBuf {
    let mut objects = std::fs::read_dir(folder.path("out"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|end| end == "o"));
    let object = objects.next().unwrap();
    assert!(objects.next().is_none(), "one object");
    object
}

fn support_archive() -> PathBuf {
    std::env::var_os("KEN_RUNTIME_SUPPORT_STATICLIB")
        .map(PathBuf::from)
        .expect("scripts/ken-cargo and CI name the support archive")
}

/// The program's object linked again, with a C function in place of the library:
/// `declarations`, and a body that answers through `result`. `archive` may define
/// what they name.
fn linked_with(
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

/// AC-1. `f` stands only in the archive, and its answer is what the program returns.
#[test]
fn a_program_returns_what_the_adapter_in_the_archive_answers() {
    let program = "import L (f)\n\nfn answer (n : Int) : Int = f n\n";
    let (separate, libraries) = both_answer(
        &[("L", SUCCESSOR, &["f"])],
        &[],
        program,
        &[
            (&["41"], "42\n"),
            (&["9223372036854775808"], "9223372036854775809\n"),
        ],
    );
    let native_name = &libraries[0].companion().exports[0].native_name;
    let (defined, undefined) = symbols(&std::fs::read(object_of(&separate)).unwrap());
    assert!(undefined.contains(native_name));
    assert!(!defined.contains(native_name));
    let archive = std::fs::read(libraries[0].archive_path()).unwrap();
    let members = ArchiveFile::parse(&archive[..]).unwrap().members();
    let holders = members.filter(|member| {
        let member = member.as_ref().unwrap().data(&archive[..]).unwrap();
        symbols(member).0.contains(native_name)
    });
    assert_eq!(holders.count(), 1);

    // Two more instead of one more: the control passes its call on to another
    // library, so it knows large integers too.
    let other = Library::new(
        "L",
        "pub fn f (x : Int) : Int = add_int x (2 : Int)\n",
        &["f"],
        &[],
    );
    let its_name = &other.companion().exports[0].native_name;
    assert_ne!(its_name, native_name);
    let control = linked_with(
        &separate,
        native_name,
        &format!("uint64_t {its_name}(const void *, const uint64_t *, uint64_t *);"),
        &format!("return {its_name}(services, args, result);"),
        Some(other.archive_path()),
    );
    assert_eq!(
        run(&control, &["41", "9223372036854775808"]).stdout,
        b"43\n9223372036854775810\n"
    );
}

/// What `f` calls is a unit of the single graph. The program that is linked with the
/// library has as many units as one that calls nothing.
#[test]
fn a_program_holds_no_code_of_an_export() {
    let library = "fn count (left : Nat) (sum : Int) : Int = match left {
  Zero ↦ sum; Suc less ↦ count less (add_int sum (1 : Int)) }
pub fn f (n : Int) : Int = count (Suc (Suc Zero)) n
";
    let program = "import L (f)\n\nfn answer (n : Int) : Int = f n\n";
    let rows: &[(&[&str], &str)] = &[(&["40"], "42\n")];
    let (separate, _libraries) = both_answer(&[("L", library, &["f"])], &[], program, rows);
    let single = Folder::new(&[("L", library)]);
    assert!(single.build(program, &[]).status.success());
    let alone = Folder::new(&[]);
    let built = alone.build("fn answer (n : Int) : Int = add_int n (2 : Int)\n", &[]);
    assert!(built.status.success(), "{built:?}");
    let units = |folder: &Folder| {
        let (defined, _) = symbols(&std::fs::read(object_of(folder)).unwrap());
        let units = defined.iter().filter(|name| name.starts_with("ken_unit_"));
        units.count()
    };
    assert_eq!(units(&separate), units(&alone));
    assert_eq!(units(&single), units(&alone) + 1);
}

/// The library allocates in the arenas of the program while a loop of the program
/// releases them.
#[test]
fn a_loop_calls_a_library_on_large_integers() {
    let program = "import L (f)

fn count (left : Nat) (n : Int) : Int = match left { Zero ↦ n; Suc less ↦ count less (f n) }

fn answer (n : Int) : Int = count (twice (twice (twice (twice (twice (twice eighty)))))) n
";
    both_answer(
        &[("L", SUCCESSOR, &["f"])],
        &[],
        program,
        &[(
            &[
                "7",
                "9223372036854775807",
                "340282366920938463463374607431768211456",
            ],
            "5127\n9223372036854780927\n340282366920938463463374607431768216576\n",
        )],
    );
}

/// A function that is passed on, one with some of its arguments, and one that is
/// given the answer of another call.
#[test]
fn an_export_is_a_value_like_any_function() {
    let library = "pub fn add (a : Int) (b : Int) : Int = add_int a b
pub fn less (a : Int) (b : Bool) : Bool = match b { True ↦ leq_int a (9 : Int); False ↦ False }
";
    let program = "import L (add, less)

fn map (f : Int → Int) (xs : List Int) : List Int = match xs {
  Nil ↦ Nil Int; Cons x rest ↦ Cons Int (f x) (map f rest) }
fn fold (f : Int → Int → Int) (sum : Int) (xs : List Int) : Int = match xs {
  Nil ↦ sum; Cons x rest ↦ fold f (f sum x) rest }

fn answer (n : Int) : Int =
  let xs = Cons Int n (Cons Int (2 : Int) (Nil Int)) in
  match less n (leq_int (0 : Int) n) {
    True ↦ fold add (0 : Int) (map (add (add n (100 : Int))) xs);
    False ↦ fold add (0 : Int) xs }
";
    both_answer(
        &[("L", library, &["add", "less"])],
        &[],
        program,
        &[(&["5", "10"], "217\n12\n")],
    );
}

/// One call in the source is one call at run time. The control writes an octet for
/// each.
#[test]
fn an_answer_that_is_used_twice_is_asked_for_once() {
    let program = "import L (f)\n\nfn answer (n : Int) : Int = let x = f n in add_int x x\n";
    let (separate, libraries) = both_answer(
        &[("L", SUCCESSOR, &["f"])],
        &[],
        program,
        &[(&["20"], "42\n")],
    );
    let native_name = &libraries[0].companion().exports[0].native_name;
    let body = "(void)services; result[0] = args[0]; result[1] = args[1] + 1;
return write(2, \"!\", 1) != 1;";
    let run = run(
        &linked_with(&separate, native_name, "", body, None),
        &["20", "3"],
    );
    assert_eq!(
        (&run.stdout[..], &run.stderr[..]),
        (&b"42\n8\n"[..], &b"!!"[..])
    );
}

/// The given argument of a function that is passed on is computed once, not at each
/// call.
#[test]
fn a_given_argument_is_computed_once() {
    let library = "pub fn heavy (n : Int) : Int = mul_int n (2 : Int)
pub fn add (a : Int) (b : Int) : Int = add_int a b
";
    let program = "import L (heavy, add)

fn map (f : Int → Int) (xs : List Int) : List Int = match xs {
  Nil ↦ Nil Int; Cons x rest ↦ Cons Int (f x) (map f rest) }
fn total (xs : List Int) : Int = match xs { Nil ↦ (0 : Int); Cons x rest ↦ add_int x (total rest) }

fn answer (n : Int) : Int =
  total (map (add (heavy n)) (Cons Int n (Cons Int (2 : Int) (Cons Int (3 : Int) (Nil Int)))))
";
    let (separate, libraries) = both_answer(
        &[("L", library, &["heavy", "add"])],
        &[],
        program,
        &[(&["5"], "40\n")],
    );
    let companion = libraries[0].companion();
    let mut exports = companion.exports.iter();
    let heavy = exports.find(|export| export.shape.len() == 2).unwrap();
    let body = "(void)services; result[0] = args[0]; result[1] = args[1] * 2;
return write(2, \"!\", 1) != 1;";
    // `add` still comes from the library.
    let archive = Some(libraries[0].archive_path());
    let control = linked_with(&separate, &heavy.native_name, "", body, archive);
    let run = run(&control, &["5"]);
    assert_eq!(
        (&run.stdout[..], &run.stderr[..]),
        (&b"40\n"[..], &b"!"[..])
    );
}

/// An export that the program does not call has no part in it: the refusal of this
/// program stands with and without `quotient`, and in one graph.
#[test]
fn an_export_that_is_not_called_changes_nothing() {
    let add = "pub fn add (a : Int) (b : Int) : Int = add_int a b\n";
    let both = format!("{add}pub fn quotient (a : Int) (b : Int) : Int = div_int a b\n");
    let program = "import L (add)

fn go (f : Int → Int) (xs : List Int) : Int = match xs {
  Nil ↦ (5 : Int); Cons x rest ↦ let y = f x in go f rest }

fn answer (n : Int) : Int = go (add n) (Cons Int n (Cons Int (2 : Int) (Nil Int)))
";
    let folder = Folder::new(&[]);
    let outcome = |output: Output| {
        let error = String::from_utf8(output.stderr).unwrap();
        let last = error.lines().last().unwrap_or_default().to_string();
        (output.status.code(), last)
    };
    let one = Library::new("L", add, &["add"], &[]);
    let two = Library::new("L", &both, &["add", "quotient"], &[]);
    let expected = outcome(folder.build(program, &[one.pinned()]));
    assert_eq!(expected.0, Some(1), "{expected:?}");
    assert_eq!(outcome(folder.build(program, &[two.pinned()])), expected);
    let single = Folder::new(&[("L", &both)]);
    assert_eq!(outcome(single.build(program, &[])), expected);
}

/// A fault in the library ends the program where the same fault in one graph does,
/// and nowhere else.
#[test]
fn a_fault_in_an_export_is_a_fault_of_the_call() {
    a_fault_stays_in_its_place("pub fn quotient (a : Int) (b : Int) : Int = div_int a b\n");
}

/// The same with the fault in a recursive function that the export calls.
#[test]
fn a_fault_behind_an_export_is_a_fault_of_the_call() {
    a_fault_stays_in_its_place(
        "fn shares (left : Nat) (a : Int) (b : Int) : Int = match left {
  Zero ↦ a; Suc less ↦ shares less (div_int a b) b }
pub fn quotient (a : Int) (b : Int) : Int = shares (Suc (Suc Zero)) a b
",
    );
}

fn a_fault_stays_in_its_place(library: &str) {
    let body = |answer: &str| {
        format!(
            "import L (quotient)

fn map (f : Int → Int) (xs : List Int) : List Int = match xs {{
  Nil ↦ Nil Int; Cons x rest ↦ Cons Int (f x) (map f rest) }}
fn length (xs : List Int) : Int = match xs {{
  Nil ↦ (0 : Int); Cons _ rest ↦ add_int (length rest) (1 : Int) }}

fn answer (n : Int) : Int = {answer}
"
        )
    };
    for (answer, faults) in [
        ("quotient (100 : Int) n", true),
        ("let x = quotient (100 : Int) n in (5 : Int)", true),
        (
            "match leq_int n (0 : Int) { True ↦ (5 : Int); False ↦ quotient (100 : Int) n }",
            false,
        ),
        (
            "add_int (quotient (100 : Int) n) (div_int (7 : Int) n)",
            true,
        ),
        // The given argument of a function that is never called.
        (
            "length (map (quotient (div_int (7 : Int) n)) (Nil Int))",
            true,
        ),
    ] {
        let built = Library::new("L", library, &["quotient"], &[]);
        let separate = Folder::new(&[]);
        let single = Folder::new(&[("L", library)]);
        let output = separate.build(&body(answer), &[built.pinned()]);
        assert!(output.status.success(), "{answer}: {output:?}");
        let output = single.build(&body(answer), &[]);
        assert!(output.status.success(), "{answer}: {output:?}");
        for arguments in [["7"], ["0"]] {
            let [separate, single] = [&separate, &single].map(|folder| folder.run(&arguments));
            assert_eq!(separate.status, single.status, "{answer}, {arguments:?}");
            assert_eq!(separate.stdout, single.stdout, "{answer}, {arguments:?}");
            assert_eq!(
                single.status.success(),
                !faults || arguments != ["0"],
                "{answer}, {arguments:?}: {single:?}"
            );
        }
    }
}

/// `g` calls `f`, so the file of each holds `f`. Both libraries hold a module of the
/// catalog, which the program imports too.
#[test]
fn exports_and_libraries_may_share_what_they_use() {
    let shared = (
        "Some/Step",
        "pub fn step (n : Int) : Int = add_int n (1 : Int)\n",
    );
    let first = "import Some.Step (step)
data Chain = End | Link Chain
fn length (chain : Chain) : Int = match chain { End ↦ (0 : Int); Link rest ↦ add_int (length rest) (1 : Int) }
pub fn f (n : Int) : Int = add_int (step n) (length (Link (Link End)))
pub fn g (n : Int) : Int = f (f n)
";
    let second =
        "import Some.Step (step)\n\npub fn f (n : Int) : Int = mul_int (step n) (2 : Int)\n";
    let program = "import L (f, g)

import M

import Some.Step (step)

fn answer (n : Int) : Int = step (add_int (add_int (f n) (g n)) (M.f n))
";
    both_answer(
        &[("L", first, &["f", "g"]), ("M", second, &["f"])],
        &[shared],
        program,
        &[(&["10"], "52\n")],
    );
}

/// An export stands in the program's kernel with its definition: this proof only
/// holds because `f` and what `f` calls unfold. The other one does not.
#[test]
fn a_program_can_prove_what_an_export_does() {
    let library =
        "fn helper (n : Int) : Int = add_int n (1 : Int)\npub fn f (n : Int) : Int = helper n\n";
    let program = |step: &str| {
        format!(
            "import L (f)

const by : Int = {step}
theorem f_adds (n : Int) : Equal Int (f n) (add_int n by) = Refl

fn answer (n : Int) : Int = f n
"
        )
    };
    let built = Library::new("L", library, &["f"], &[]);
    let folder = Folder::new(&[]);
    let output = folder.build(&program("(1 : Int)"), &[built.pinned()]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(folder.run(&["41"]).stdout, b"42\n");
    let output = folder.build(&program("(2 : Int)"), &[built.pinned()]);
    assert!(!output.status.success());
}

/// The report of what each name stands for knows an export as one of its library, and
/// is made for a program in a catalog too.
#[test]
fn an_export_is_a_name_of_its_library_in_the_resolution_report() {
    let built = Library::new("L", SUCCESSOR, &["f"], &[]);
    let (companion, hash) = built.pinned();
    let folder = Folder::new(&[]);
    let text = format!("{HEAD}{CALLS_F}\n{MAIN}");
    for program in ["main.ken", "catalog/packages/Some/Main.ken"] {
        folder.write(program, &text);
        let report = folder.path(&format!("{}.json", program.replace('/', "-")));
        let output = folder
            .ken()
            .arg(format!("--resolution-report={}", report.display()))
            .arg("--import-library")
            .args([companion.as_os_str(), hash.as_ref()])
            .args([program, "out"].map(|name| folder.path(name)))
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
            .output()
            .unwrap();
        assert!(output.status.success(), "{program}: {output:?}");
        assert_eq!(folder.run(&["41"]).stdout, b"42\n", "{program}");
        let report = std::fs::read_to_string(report).unwrap();
        let reference = "{\"class\":\"imported\",\"module\":\"L\",\"declaration\":\"f\"}";
        assert!(report.contains(reference), "{program}: {report}");
    }
}

/// A source that finds no catalog above it can import a library, and prove what an
/// export does. What a `main` answers has its names in the catalog, so none can be
/// written there: that is the only thing that is missing.
#[test]
fn a_source_outside_a_catalog_can_import_a_library() {
    let built = Library::new("L", SUCCESSOR, &["f"], &[]);
    let folder = Folder(tempfile::tempdir().unwrap());
    folder.write(
        "main.ken",
        "program capabilities FS AFull, RootExecution Allow

import L (f)

const one : Int = (1 : Int)
theorem f_adds (n : Int) : Equal Int (f n) (add_int n one) = Refl
",
    );
    for (libraries, refusal) in [
        (vec![], "UnboundName { name: \"L\""),
        (vec![built.pinned()], "E0078"),
    ] {
        let mut command = folder.ken();
        for (companion, hash) in &libraries {
            command.arg("--import-library").arg(companion).arg(hash);
        }
        let output = command
            .args(["main.ken", "out"].map(|name| folder.path(name)))
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
            .output()
            .unwrap();
        let error = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(1), "{error}");
        assert!(error.contains(refusal), "{error}");
    }
}

/// AC-3: three lanes, and no other.
#[test]
fn the_trust_report_keeps_the_lanes_apart() {
    let built = Library::new("L", SUCCESSOR, &["f"], &[]);
    let folder = Folder::new(&[]);
    let program = "import L (f)\n\nfn answer (n : Int) : Int = f n\n";
    let output = folder.build(program, &[built.pinned()]);
    assert!(output.status.success(), "{output:?}");
    let report = std::fs::read_to_string(folder.path("out/library-trust.txt")).unwrap();
    let lanes = report.lines().filter(|line| !line.starts_with(' '));
    assert!(
        lanes.eq([
            "checked package facts",
            "tested native behavior",
            "unavailable"
        ]),
        "{report}"
    );
    let assumed = report
        .lines()
        .filter_map(|line| line.trim().strip_prefix("assumes "));
    assert!(
        assumed.eq(["decl:prelude::Int", "decl:prelude::add_int"]),
        "{report}"
    );
    // A program without a library has no such report.
    let single = Folder::new(&[("L", SUCCESSOR)]);
    assert!(single.build(program, &[]).status.success());
    assert!(!single.path("out/library-trust.txt").exists());
}

/// The companion file by the text of section 2.2 alone, so that a row can change one
/// field and nothing else.
#[derive(Clone)]
struct Companion {
    /// Everything before the export table.
    head: Vec<u8>,
    exports: Vec<Export>,
    archive_digest: Vec<u8>,
    runtime_support_abi: String,
    target_abi: Vec<u8>,
    imports: Vec<String>,
    /// Everything after the import set.
    tail: Vec<u8>,
}

#[derive(Clone)]
struct Export {
    symbol: Vec<u8>,
    shape: Vec<String>,
    native_name: String,
    saved_export_digest: Vec<u8>,
    /// `None` leaves the field out.
    fixity: Option<(String, u64)>,
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn raw(&mut self, count: usize) -> &'a [u8] {
        let (taken, rest) = self.0.split_at(count);
        self.0 = rest;
        taken
    }

    fn number(&mut self) -> usize {
        u64::from_be_bytes(self.raw(8).try_into().unwrap()) as usize
    }

    fn text(&mut self) -> String {
        let count = self.number();
        String::from_utf8(self.raw(count).to_vec()).unwrap()
    }

    /// The octets that `read` goes over.
    fn over(&mut self, read: impl FnOnce(&mut Self)) -> Vec<u8> {
        let start = self.0;
        read(self);
        start[..start.len() - self.0.len()].to_vec()
    }

    fn symbol(&mut self) -> Vec<u8> {
        self.over(|reader| {
            (reader.text(), reader.text());
            (0..reader.number()).for_each(|_| drop(reader.text()));
        })
    }
}

fn put(out: &mut Vec<u8>, text: &str) {
    out.extend((text.len() as u64).to_be_bytes());
    out.extend(text.as_bytes());
}

impl Companion {
    fn read(file: &[u8]) -> Self {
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
            archive_digest: reader.raw(32).to_vec(),
            runtime_support_abi: reader.text(),
            target_abi: reader.raw(32).to_vec(),
            imports: (0..reader.number()).map(|_| reader.text()).collect(),
            tail: reader.0.to_vec(),
        }
    }

    fn octets(&self) -> Vec<u8> {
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
}

const CALLS_F: &str = "import L (f)\n\nfn answer (n : Int) : Int = f n\n";

/// A program that calls `f` of `library` is refused with every one of `parts`, before
/// anything is linked.
#[track_caller]
fn refused(library: &Library, parts: &[&str]) {
    let folder = Folder::new(&[]);
    let output = folder.build(CALLS_F, &[library.pinned()]);
    let error = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(1), "{error}");
    for part in ["E0093"].iter().chain(parts) {
        assert!(error.contains(part), "{part}: {error}");
    }
    assert!(!folder.path("out").exists());
}

fn library() -> Library {
    Library::new("L", SUCCESSOR, &["f"], &[])
}

/// The octets with `new` in every place of `old`, which is as long.
fn with_name(mut octets: Vec<u8>, old: &str, new: &str) -> Vec<u8> {
    assert_eq!(old.len(), new.len());
    let places = octets.windows(old.len()).enumerate();
    let places = places.filter(|(_, part)| *part == old.as_bytes());
    let places = places.map(|(at, _)| at).collect::<Vec<_>>();
    assert!(!places.is_empty());
    for at in places {
        octets[at..at + new.len()].copy_from_slice(new.as_bytes());
    }
    octets
}

/// AC-2, rows 1 to 3, and files that are not there or not companions.
#[test]
fn a_changed_file_is_refused_by_the_check_that_is_for_it() {
    // The writer of this file and that of the emitter agree.
    let mut own = library();
    let hash = own.hash.clone();
    own.rewrite(&own.companion());
    assert_eq!(own.hash, hash);

    // Another archive under L's true names, with a companion written for it.
    let other = Library::new(
        "L",
        "pub fn f (x : Int) : Int = add_int x (2 : Int)\n",
        &["f"],
        &[],
    );
    let mut foreign = library();
    std::fs::copy(other.archive_path(), foreign.archive_path()).unwrap();
    let mut companion = foreign.companion();
    let its_name = other.companion().exports[0].native_name.clone();
    let archive = std::fs::read(foreign.archive_path()).unwrap();
    let archive = with_name(archive, &its_name, &companion.exports[0].native_name);
    std::fs::write(foreign.archive_path(), archive).unwrap();
    companion.archive_digest =
        Sha256::digest(std::fs::read(foreign.archive_path()).unwrap()).to_vec();
    let expected = foreign.hash.clone();
    foreign.rewrite(&companion);
    foreign.hash = expected;
    refused(&foreign, &["companion mismatch"]);

    // Another valid saved export for the same root.
    let changed = library();
    let file = "L.f.kenexport";
    std::fs::copy(other.path(file), changed.path(file)).unwrap();
    refused(&changed, &["saved export refused", "not the expected one"]);

    // One octet of the archive, the time in its first header: a linker takes it.
    let changed = library();
    let mut archive = std::fs::read(changed.archive_path()).unwrap();
    assert_eq!(archive[24], b'0');
    archive[24] = b'1';
    std::fs::write(changed.archive_path(), archive).unwrap();
    refused(&changed, &["archive digest mismatch"]);

    for (name, class) in [
        ("L.kenlib", "invalid companion"),
        (file, "saved export refused"),
        ("libL.a", "archive digest mismatch"),
    ] {
        let changed = library();
        std::fs::remove_file(changed.path(name)).unwrap();
        refused(&changed, &[class, "No such file"]);
    }

    // One octet of the companion: its own hash does not fit any more.
    let changed = library();
    let mut octets = std::fs::read(changed.companion_path()).unwrap();
    let middle = octets.len() / 2;
    octets[middle] ^= 1;
    std::fs::write(changed.companion_path(), octets).unwrap();
    refused(&changed, &["invalid companion"]);
}

/// AC-2, rows 4 and 5, and a name, each under a companion that the request expects.
#[test]
fn an_export_that_the_profile_does_not_admit_is_refused() {
    let assuming = "const two : Int = (2 : Int)
theorem trusted : Equal Int (add_int two two) two = Axiom
fn kept (n : Int) (_same : Equal Int (add_int two two) two) : Int = n
pub fn f (n : Int) : Int = kept n trusted
";
    refused(
        &Library::new("L", assuming, &["f"], &[]),
        &[
            "assumption refused",
            "decl:source::trusted",
            "Equal",
            "decl:prelude::add_int",
        ],
    );

    // The file of a function that a conforming build does not export.
    let mut listed = library();
    let folder = Folder::new(&[]);
    folder.write("save.ken", "pub fn f (xs : List Int) : Int = (0 : Int)\n");
    let saved = saved_export(&folder.path("save.ken"), "f");
    std::fs::write(listed.path("L.f.kenexport"), &saved).unwrap();
    let mut companion = listed.companion();
    companion.exports[0].saved_export_digest = Sha256::digest(&saved).to_vec();
    companion.exports[0].shape = ["List Int", "Int"].map(String::from).to_vec();
    listed.rewrite(&companion);
    refused(
        &listed,
        &["unsupported export shape", "neither an Int nor a Bool"],
    );

    // The right function under another shape and under another name.
    let mut other = library();
    let mut companion = other.companion();
    companion.exports[0].shape = ["Bool", "Int"].map(String::from).to_vec();
    other.rewrite(&companion);
    refused(&other, &["shape mismatch", "another shape"]);
    let mut other = library();
    let mut companion = other.companion();
    companion.exports[0].native_name = format!("ken_lib_v0_{}", "0".repeat(64));
    other.rewrite(&companion);
    refused(&other, &["export binding"]);
}

/// Step 6 of section 6 for the three fields that say what the library was built for.
/// Each companion is well formed, the request expects it, and all else in it is true.
#[test]
fn a_library_built_for_something_else_is_refused() {
    let built = library();
    let built_for = |reason: &str, change: &dyn Fn(&mut Companion)| {
        let mut other = library();
        assert_eq!(other.hash, built.hash);
        let mut companion = other.companion();
        change(&mut companion);
        other.rewrite(&companion);
        assert_ne!(other.hash, built.hash);
        refused(&other, &["export binding", reason]);
    };
    built_for("the library is for another target", &|companion| {
        companion.target_abi[31] ^= 1;
    });
    built_for("the library is for another runtime support", &|companion| {
        let digest = companion.runtime_support_abi.pop().unwrap();
        companion
            .runtime_support_abi
            .push(if digest == '0' { '1' } else { '0' });
    });
    let imports = "the import set is not that of the profile";
    // The archive's symbols are compared with the profile and not with this field.
    built_for(imports, &|companion| {
        let at = companion.imports.iter().position(|name| name == "malloc");
        companion.imports.remove(at.unwrap());
    });
    built_for(imports, &|companion| {
        let name = "ken_host_dispatch_v1".to_string();
        let at = companion.imports.binary_search(&name).unwrap_err();
        companion.imports.insert(at, name);
    });
}

/// Operators whose grouping an answer shows. `<->` groups to the right, `<%>` as an
/// operator without a declaration does, at 9, and `<:>` stands at the other end.
const OPERATORS: &str = "infixl 6 <+>
infixl 7 <*>
infixr 5 <->
infix 4 <|>
infixl 0 <:>
pub fn <+> (a : Int) (b : Int) : Int = add_int a b
pub fn <*> (a : Int) (b : Int) : Int = mul_int a b
pub fn <-> (a : Int) (b : Int) : Int = sub_int a b
pub fn <%> (a : Int) (b : Int) : Int = sub_int a b
pub fn <|> (a : Int) (b : Int) : Int = sub_int a b
pub fn <:> (a : Int) (b : Int) : Int = sub_int a b
";
const OPERATOR_NAMES: [&str; 6] = ["<+>", "<*>", "<->", "<%>", "<|>", "<:>"];

/// LANG-NATIVE-LIBRARY-OPERATOR-FIXITY, AC-1 and AC-2: a program groups the operators
/// of a library as it does those of the same source (`33 §6`).
///
/// `<+>` and `<*>` come through a module that gives them on. Each part of the sum has
/// decimal places of its own in the answer: 16, 8, 2, 1 and 4.
#[test]
fn an_operator_of_a_library_groups_as_it_is_declared() {
    let program = "import P (<->, <%>, <|>, <:>)
import Onward (<+>, <*>)

fn place (left : Int) (a : Int) : Int = add_int (mul_int left (10 : Int)) a
fn sum (a : Int) (b : Int) (c : Int) (d : Int) (e : Int) : Int = place (place (place (place a b) c) d) e
fn answer (n : Int) : Int = sum
  (n <+> (2 : Int) <*> (3 : Int))
  (n <-> (5 : Int) <-> (3 : Int))
  (n <%> (5 : Int) <%> (3 : Int))
  (n <|> (9 : Int))
  (n <:> (2 : Int) <*> (3 : Int))
";
    let onward = ("Onward", "export P (<+>, <*>)\n");
    both_answer(
        &[("P", OPERATORS, &OPERATOR_NAMES)],
        &[onward],
        program,
        &[(&["10"], "168214\n")],
    );
}

/// AC-2: `infix` gives no order to a chain, and the message is the same as from source.
#[test]
fn a_chain_of_a_librarys_infix_operator_is_refused_as_from_source() {
    let library = Library::new("P", OPERATORS, &OPERATOR_NAMES, &[]);
    let program = "import P (<|>)

fn answer (n : Int) : Int = n <|> (5 : Int) <|> (3 : Int)
";
    let message = |folder: Folder, libraries: &[(PathBuf, String)]| {
        let output = folder.build(program, libraries);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let error = String::from_utf8(output.stderr).unwrap();
        error.replace(&folder.path("").display().to_string(), "")
    };
    let from_source = message(Folder::new(&[("P", OPERATORS)]), &[]);
    assert!(from_source.contains("<|>"), "{from_source}");
    assert_eq!(message(Folder::new(&[]), &[library.pinned()]), from_source);
}

/// AC-3. In each file `companion_hash` is right, so only the check that is named can
/// refuse it. The last file is accepted: a program believes the companion that it
/// expects, and not the name of the operator or a default.
#[test]
fn a_program_takes_the_fixity_from_the_companion_that_it_expects() {
    let text = "infixr 5 <->\npub fn <-> (a : Int) (b : Int) : Int = sub_int a b\n";
    let program = "import P (<->)

fn answer (n : Int) : Int = n <-> (5 : Int) <-> (3 : Int)
";
    let mut library = Library::new("P", text, &["<->"], &[]);
    let (built, its_hash) = (library.companion(), library.hash.clone());
    assert_eq!(built.exports[0].fixity, Some(("infixr".to_string(), 5)));
    let end_of_version = 8 + "KenNativeLibraryCompanion".len() + 8;
    assert_eq!(built.head[end_of_version - 1], 1);

    let mut with = |version: u8, fixity: Option<(&str, u64)>, expects_the_old: bool| {
        let mut companion = built.clone();
        companion.head[end_of_version - 1] = version;
        companion.exports[0].fixity = fixity.map(|(word, at)| (word.to_string(), at));
        library.rewrite(&companion);
        if expects_the_old {
            library.hash = its_hash.clone();
        }
        let folder = Folder::new(&[]);
        let output = folder.build(program, &[library.pinned()]);
        (folder, output)
    };
    for (version, fixity, expects_the_old, class) in [
        // As every library before this field was written.
        (0, None, false, "invalid companion"),
        (0, Some(("infixr", 5)), false, "invalid companion"),
        (1, None, false, "invalid companion"),
        (1, Some(("infixr", 10)), false, "invalid companion"),
        (1, Some(("infixx", 5)), false, "invalid companion"),
        (1, Some(("infixl", 5)), true, "companion mismatch"),
    ] {
        let (folder, output) = with(version, fixity, expects_the_old);
        let error = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(1), "{error}");
        assert!(error.contains("E0093") && error.contains(class), "{fixity:?}: {error}");
        assert!(!folder.path("out").exists());
    }

    for (fixity, answer) in [(("infixr", 5), "8\n"), (("infixl", 5), "2\n")] {
        let (folder, output) = with(1, Some(fixity), false);
        assert!(output.status.success(), "{output:?}");
        assert_eq!(folder.run(&["10"]).stdout, answer.as_bytes(), "{fixity:?}");
    }
}

fn saved_export(source: &Path, name: &str) -> Vec<u8> {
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

#[test]
fn a_request_that_is_not_complete_is_refused() {
    let library = library();
    let (companion, hash) = library.pinned();
    let folder = Folder::new(&[]);
    for bad in [
        "",
        "00",
        &hash[1..],
        &format!("{hash}0"),
        &hash.replace(&hash[..1], "x"),
    ] {
        let output = folder.build(CALLS_F, &[(companion.clone(), bad.to_string())]);
        let error = String::from_utf8(output.stderr).unwrap();
        assert!(error.contains("C0027"), "{bad:?}: {error}");
    }
    // The same library twice.
    let output = folder.build(CALLS_F, &[library.pinned(), library.pinned()]);
    assert!(String::from_utf8(output.stderr).unwrap().contains("E0093"));
    // Without the option there is no library, and no source either.
    let output = folder.build(CALLS_F, &[]);
    assert!(!output.status.success());
    // A library that imports a library.
    folder.write("M.ken", SUCCESSOR);
    for order in [0, 1] {
        let mut command = folder.ken();
        let import = |command: &mut Command| {
            command.arg("--import-library").arg(&companion).arg(&hash);
        };
        if order == 0 {
            import(&mut command);
        }
        command.args(["--library", "f"]);
        if order == 1 {
            import(&mut command);
        }
        let output = command
            .args(["M.ken", "out"].map(|name| folder.path(name)))
            .output()
            .unwrap();
        assert!(String::from_utf8(output.stderr).unwrap().contains("C0028"));
    }
}
