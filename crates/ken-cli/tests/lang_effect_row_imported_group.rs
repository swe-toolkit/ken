//! A procedure of a group that calls itself in a circle keeps its row for the
//! program that imports it.
//!
//! SOURCE: `docs/program/issues/LANG-EFFECT-ROW-OF-AN-IMPORTED-MUTUAL-PROC.md`;
//! `spec/30-surface/36-effects.md` §§1.2, 1.4 and 2.4.
//!
//! Durable invariant. MEASURED: `ken run` of a program and a module of its own,
//! from source, when the module is saved and when it is loaded. The run that loads
//! finds the saved form of another module in the file, so what it shows came from
//! there. CLAIMED: whether a `let` performs, and whether a caller must state an
//! effect, does not depend on where the procedure stands or on whether it is in a
//! group. THE GAP: groups of two.
#![cfg(target_os = "linux")]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use ken_elaborator::modules::{ModuleKey, Program, Sources};

const MODULES: [&str; 2] = ["Capability/Process/Exit", "Capability/Console/Text"];

const PROCEDURES: &str = r#"
pub proc ping (a : Auth) (n : Nat) : HostIO a Int visits [Console] = match n {
  Zero ↦ host_pure a Int 0;
  Suc less ↦ host_bind a (Result IOError Unit) Int
    (host_console a (Result IOError Unit) (write ConsoleStream.Stdout (bytes_encode "ping\n")))
    (λ_. pong a less) }
pub proc pong (a : Auth) (n : Nat) : HostIO a Int visits [Console] = match n {
  Zero ↦ host_pure a Int 0;
  Suc less ↦ ping a less }
"#;

const FUNCTIONS: &str = r#"
pub fn even (n : Nat) : Bool = match n { Zero ↦ True; Suc less ↦ odd less }
pub fn odd (n : Nat) : Bool = match n { Zero ↦ False; Suc less ↦ even less }
"#;

const IMPORTS: &str = "import Capability.Process.Exit (host_bind, host_console, host_pure)
import Capability.Console.Text (write)
";

const THREE: &str = "(Suc (Suc (Suc Zero)))";

/// The status, output and messages of a program.
type Seen = (Option<i32>, String, String);

struct Place {
    folder: tempfile::TempDir,
    program: String,
}

impl Place {
    /// A program that imports `name` of the module `Group`, with `own` before `main`.
    fn new(name: &str, own: &str, main: &str) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let packages = folder.path().join("catalog/packages");
        let real = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
        for module in MODULES {
            let copy = packages.join(format!("{module}.ken.md"));
            std::fs::create_dir_all(copy.parent().unwrap()).unwrap();
            std::fs::copy(real.join(format!("{module}.ken.md")), copy).unwrap();
        }
        let program = format!(
            "program capabilities FS FullAccess\nimport Group ({name})\n{IMPORTS}{own}
proc main (_input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =\n  {main}\n"
        );
        std::fs::write(folder.path().join("main.ken"), &program).unwrap();
        Self { folder, program }
    }

    /// Writes the module, and gives the key of its saved form.
    fn module(&self, group: &str) -> ModuleKey {
        let packages = self.folder.path().join("catalog/packages");
        std::fs::write(packages.join("Group.ken"), format!("{IMPORTS}{group}")).unwrap();
        let program = Program::Isolated {
            text: &self.program,
            literate: false,
        };
        Sources::read(&[packages], program).keys()["Group"]
    }

    fn run(&self, cache: &Path) -> Seen {
        let output = Command::new(env!("CARGO_BIN_EXE_ken"))
            .args(["run", "main.ken"])
            .current_dir(self.folder.path())
            .env("KEN_MODULE_CACHE", cache)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let text = |octets| String::from_utf8(octets).unwrap();
        (
            output.status.code(),
            text(output.stdout),
            text(output.stderr),
        )
    }

    /// The program with `group` from source, and with a saved module that has the key of
    /// `group` and the content of `other`.
    fn from_source_and_loaded(&self, group: &str, other: &str) -> [Seen; 2] {
        let caches = ["cache", "other"].map(|name| self.folder.path().join(name));
        let key_of_other = self.module(other);
        self.run(&caches[1]);
        let key = self.module(group);
        let source = self.run(Path::new("off"));
        assert_eq!(self.run(&caches[0]), source, "saving");

        let saved = &files_below(&caches[1])[&key_of_other.hex()];
        let content = key_of_other.open(&std::fs::read(saved).unwrap()).unwrap();
        let file = &files_below(&caches[0])[&key.hex()];
        std::fs::write(file, key.seal(&content)).unwrap();
        [source, self.run(&caches[0])]
    }
}

/// The files below `folder` by their names.
fn files_below(folder: &Path) -> BTreeMap<String, PathBuf> {
    let mut files = BTreeMap::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(files_below(&path));
        } else {
            let name = path.file_name().unwrap().to_str().unwrap();
            files.insert(name.to_string(), path);
        }
    }
    files
}

/// `PROCEDURES` with another text and one effect more.
fn other_procedures() -> String {
    let other = PROCEDURES.replace(r"ping\n", r"loaded\n");
    other.replace("visits [Console]", "visits [Console, FS]")
}

#[test]
fn a_let_performs_an_imported_procedure_of_a_group() {
    // `ping` prints at three and at one, `pong` calls it with two.
    for (name, lines) in [("ping", 2), ("pong", 1)] {
        let main =
            format!("let _ = {name} FullAccess {THREE} in host_pure FullAccess ExitCode ExitCode.Success");
        let place = Place::new(name, "", &main);
        let seen = place.from_source_and_loaded(PROCEDURES, &other_procedures());
        let expected =
            ["ping\n", "loaded\n"].map(|line| (Some(0), line.repeat(lines), String::new()));
        assert_eq!(seen, expected, "{name}");
    }
}

#[test]
fn a_caller_states_the_effect_of_an_imported_procedure_of_a_group() {
    for name in ["ping", "pong"] {
        let quiet = format!("fn quiet (n : Nat) : HostIO FullAccess Int = {name} FullAccess n\n");
        let main = "let _ = quiet Zero in host_pure FullAccess ExitCode ExitCode.Success";
        let place = Place::new(name, &quiet, main);
        let seen = place.from_source_and_loaded(PROCEDURES, &other_procedures());
        for ((status, output, message), has_fs) in seen.into_iter().zip([false, true]) {
            assert_eq!(
                (status, output.as_str()),
                (Some(1), ""),
                "{name}: {message}"
            );
            assert!(message.starts_with("error[E0038]"), "{message}");
            assert!(message.contains("escape in `quiet`"), "{message}");
            assert!(message.contains("Console"), "{message}");
            assert_eq!(message.contains("FS"), has_fs, "{message}");
        }
    }
}

#[test]
fn a_function_of_a_pure_group_stays_pure() {
    let own = "fn quiet (n : Nat) : Bool = even n\n";
    let main = format!(
        "host_pure FullAccess ExitCode
    (match quiet {THREE} {{ True ↦ ExitCode.Failure 1; False ↦ ExitCode.Success }})"
    );
    let other = FUNCTIONS
        .replace("Zero ↦ True", "Zero ↦ Other")
        .replace("Zero ↦ False", "Zero ↦ True")
        .replace("Other", "False");
    let seen = Place::new("even", own, &main).from_source_and_loaded(FUNCTIONS, &other);
    assert_eq!(
        seen,
        [0, 1].map(|code| (Some(code), String::new(), String::new()))
    );
}
