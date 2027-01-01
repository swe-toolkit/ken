//! LANG-NATIVE-TEMPORAL-DECLARATION-REFUSED AC-1: a source with a `temporal`
//! declaration builds natively, as a program and as a library, and behaves as the same
//! source without that line.
//!
//! SOURCE: `spec/40-runtime/46-checked-core-package.md` section 6 and
//! `spec/70-behavioral/72-temporal.md` section 4: the declaration is delegated, and it
//! has no effect on the meaning of the code.
//!
//! **Promise class.** Durable invariant: each row compares a source with itself, less
//! one line.
//!
//! **MEASURED:** exit status and output of `ken run` and of the built program, for a
//! file and for a unit of a catalog, what a program does that calls a library, and the
//! resolution report of three commands.
//! **CLAIMED:** the line changes nothing that a program does. **GAP:** one program and
//! one library; that the package lists the obligation is measured in
//! `ken-elaborator`, `compiler_driver/delegated_tests.rs`.
//!
//! **Control.** On the base, each build with the line fails with E0070, "missing
//! stable symbol for admitted global", and each build without it succeeds.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";
const TEMPORAL: &str = "temporal response { always wanted_event }\n";

const HEAD: &str = "program capabilities FS NoAccess, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

";

/// Writes a line and leaves with `status`.
const MAIN: &str = r#"
proc main (_input : ProcessInput) (_caps : ProgramCaps NoAccess)
    : HostIO NoAccess ExitCode visits [Console] =
  host_bind NoAccess (Result IOError Unit) ExitCode
    (host_console NoAccess (Result IOError Unit) (write ConsoleStream.Stdout b"wanted\n"))
    (λ_. host_pure NoAccess ExitCode (ExitCode.Failure (int_to_uint8_raw status)))
"#;

const LIBRARY: &str = "pub fn one (x : Int) : Int = add_int x (1 : Int)\n";

/// A folder with a catalog of its own, which holds the two modules that a program needs.
struct Folder(tempfile::TempDir);

impl Folder {
    fn new() -> Self {
        let folder = Self(tempfile::tempdir().unwrap());
        let real = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
        for module in [
            "Capability/Console/Text.ken.md",
            "Capability/Process/Exit.ken.md",
        ] {
            let text = std::fs::read_to_string(real.join(module)).unwrap();
            folder.write(&format!("catalog/packages/{module}"), &text);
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

    fn ken(&self, arguments: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_ken"))
            .args(arguments)
            .current_dir(self.0.path())
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }

    /// What the program in `file` does once it is built, with `options` of the build.
    #[track_caller]
    fn built(&self, options: &[&str], file: &str) -> (Option<i32>, String, String) {
        let profile = Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE);
        let mut arguments = vec!["native-build"];
        arguments.extend(options);
        arguments.extend([file, "out", profile.to_str().unwrap()]);
        let build = self.ken(&arguments);
        assert!(build.status.success(), "{file}: {build:?}");
        outcome(&Command::new(self.path("out/ken-starter")).output().unwrap())
    }
}

fn outcome(output: &Output) -> (Option<i32>, String, String) {
    let text = |octets: &[u8]| String::from_utf8(octets.to_vec()).unwrap();
    (
        output.status.code(),
        text(&output.stdout),
        text(&output.stderr),
    )
}

#[test]
fn a_program_with_a_temporal_declaration_does_the_same() {
    // As a file by itself, and as a unit of the catalog, whose names are qualified.
    for file in ["main.ken", "catalog/packages/Main.ken"] {
        for temporal in ["", TEMPORAL] {
            let folder = Folder::new();
            folder.write(
                file,
                &format!("{HEAD}const status : Int = 7\n{temporal}{MAIN}"),
            );
            let wanted = (Some(7), "wanted\n".to_string(), String::new());
            assert_eq!(
                outcome(&folder.ken(&["run", file])),
                wanted,
                "{file} {temporal}"
            );
            assert_eq!(folder.built(&[], file), wanted, "{file} {temporal}");
        }
    }
}

/// SOURCE: `spec/50-stdlib/70-diagnostic-codes.md` section 1.4: one item for each
/// declaration of the root, with the references of what the kernel checked. Nothing was
/// checked for this one.
#[test]
fn a_resolution_report_lists_a_temporal_declaration_without_references() {
    let folder = Folder::new();
    let with = format!("{HEAD}const status : Int = 7\n{TEMPORAL}{MAIN}");
    folder.write("main.ken", &with);
    folder.write("plain.ken", &with.replace(TEMPORAL, ""));
    let profile = Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE);
    let report = |route: &str, file: &str| {
        let report = format!("{route}-{file}.json");
        let option = format!("--resolution-report={report}");
        let mut arguments = vec![route, &option, file];
        if route == "native-build" {
            arguments.extend(["out", profile.to_str().unwrap()]);
        }
        let status = if route == "run" { 7 } else { 0 };
        let output = folder.ken(&arguments);
        assert_eq!(output.status.code(), Some(status), "{route}: {output:?}");
        std::fs::read_to_string(folder.path(&report)).unwrap()
    };
    let item = "{\"declaration\":\"response\",\"references\":[]},";
    for route in ["check", "run", "native-build"] {
        let with = report(route, "main.ken");
        assert_eq!(with.matches(item).count(), 1, "{route}: {with}");
        assert_eq!(
            with.replace(item, ""),
            report(route, "plain.ken"),
            "{route}"
        );
    }
}

#[test]
fn a_library_with_a_temporal_declaration_answers_the_same() {
    for temporal in ["", TEMPORAL] {
        let folder = Folder::new();
        folder.write("Small.ken", &format!("{temporal}{LIBRARY}"));
        let build = folder.ken(&["native-build", "--library", "one", "Small.ken", "lib"]);
        assert!(build.status.success(), "{temporal}: {build:?}");
        let lines = String::from_utf8(build.stdout).unwrap();
        let hash = lines.lines().last().unwrap();
        let hash = hash.strip_prefix("companion_hash ").unwrap();

        // The status is what the library answers.
        folder.write(
            "main.ken",
            &format!("{HEAD}import Small (one)\n\nconst status : Int = one (40 : Int)\n{MAIN}"),
        );
        assert_eq!(
            folder.built(&["--import-library", "lib/Small.kenlib", hash], "main.ken"),
            (Some(41), "wanted\n".to_string(), String::new()),
            "{temporal}"
        );
    }
}
