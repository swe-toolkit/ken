//! A procedure of a group that calls itself in a circle keeps its row for the
//! program that imports it.
//!
//! SOURCE: `docs/program/issues/LANG-EFFECT-ROW-OF-AN-IMPORTED-MUTUAL-PROC.md`;
//! `spec/30-surface/36-effects.md` §§1.2, 1.4 and 2.4.
//!
//! Durable invariant. MEASURED: `ken run` of a program and a module of its own,
//! from source, when the module is saved and when it is loaded. CLAIMED: whether a
//! `let` performs, and whether a caller must state an effect, does not depend on
//! where the procedure stands or on whether it is in a group. THE GAP: groups of
//! two, with one effect.
#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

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

/// The status, output and messages of `main`, which is `let _ = <first> in` success,
/// with `own` before it.
fn seen(group: &str, name: &str, own: &str, first: &str) -> (Option<i32>, String, String) {
    let folder = tempfile::tempdir().unwrap();
    let packages = folder.path().join("catalog/packages");
    let real = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    for module in MODULES {
        let copy = packages.join(format!("{module}.ken.md"));
        std::fs::create_dir_all(copy.parent().unwrap()).unwrap();
        std::fs::copy(real.join(format!("{module}.ken.md")), copy).unwrap();
    }
    std::fs::write(packages.join("Group.ken"), format!("{IMPORTS}{group}")).unwrap();
    let program = format!(
        "program capabilities FS AFull\nimport Group ({name})\n{IMPORTS}{own}
proc main (_input : ProcessInput) (_caps : ProgramCaps AFull)
    : HostIO AFull ExitCode visits [FS, Console] =
  let _ = {first} in host_pure AFull ExitCode ExitCode.Success\n"
    );
    std::fs::write(folder.path().join("main.ken"), program).unwrap();

    let run = |cache: &Path| {
        let output = Command::new(env!("CARGO_BIN_EXE_ken"))
            .args(["run", "main.ken"])
            .current_dir(folder.path())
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
    };
    let cache = folder.path().join("cache");
    let source = run(Path::new("off"));
    assert_eq!(run(&cache), source, "saving");
    // Without a saved `Group` the last run would show nothing new.
    assert_eq!(files_below(&cache).len(), MODULES.len() + 1);
    assert_eq!(run(&cache), source, "loading");
    source
}

fn files_below(folder: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(folder).into_iter().flatten();
    let paths = entries.map(|entry| entry.unwrap().path());
    paths
        .flat_map(|path| {
            if path.is_dir() {
                files_below(&path)
            } else {
                vec![path]
            }
        })
        .collect()
}

#[test]
fn a_let_performs_an_imported_procedure_of_a_group() {
    // `pong` calls `ping` once from three, and `ping` prints twice.
    for (name, output) in [("ping", "ping\nping\n"), ("pong", "ping\n")] {
        let seen = seen(PROCEDURES, name, "", &format!("{name} AFull {THREE}"));
        assert_eq!(seen, (Some(0), output.to_string(), String::new()), "{name}");
    }
}

#[test]
fn a_caller_states_the_effect_of_an_imported_procedure_of_a_group() {
    for name in ["ping", "pong"] {
        let quiet = format!("fn quiet (n : Nat) : HostIO AFull Int = {name} AFull n\n");
        let (status, output, message) = seen(PROCEDURES, name, &quiet, "quiet Zero");
        assert_eq!(
            (status, output.as_str()),
            (Some(1), ""),
            "{name}: {message}"
        );
        assert!(message.starts_with("error[E0038]"), "{message}");
        assert!(
            message.contains("escape in `quiet`") && message.contains("Console"),
            "{message}"
        );
    }
}

#[test]
fn a_function_of_a_pure_group_stays_pure() {
    let own = "fn quiet (n : Nat) : Bool = even n\n";
    let seen = seen(FUNCTIONS, "even", own, &format!("quiet {THREE}"));
    assert_eq!(seen, (Some(0), String::new(), String::new()));
}
