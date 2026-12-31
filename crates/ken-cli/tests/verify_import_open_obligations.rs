//! The commands name the open claims of the modules that a program imports, and
//! no claim that the kernel has a proof of.
//!
//! SOURCE: `docs/program/issues/VERIFY-IMPORT-HIDES-AN-OPEN-OBLIGATION.md`,
//! AC-1a to AC-4, and the ruling `evt_5hpgt44c0jr19`;
//! `spec/20-verification/21-spec-syntax.md` §5.1 and §5.4;
//! `spec/30-surface/33-declarations.md` §3.2.2.
//!
//! Durable invariants. MEASURED: the lines on standard error, the exit status and
//! the standard output of the commands and of the REPL. CLAIMED: a claim is named
//! wherever it stands, once, if and only if the kernel has no proof of it. THE
//! GAP: small modules made here; the count over the catalog and the examples is
//! in the handoff.
#![cfg(target_os = "linux")]

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// `wrap` calls a function without the proof that it asks for. `blank` is a
/// character by a proof that the kernel has, and no program here names it.
const FAR: &str = "pub fn need (x : Int) : Int requires Equal Int x (5 : Int) = x
pub fn wrap (x : Int) : Int = need x
pub const blank : Char = (32 : Int)
";
/// No character has this number.
const NEAR: &str = "import Far (wrap)
pub fn near (x : Int) : Int = wrap x
pub const surrogate : Char = (55296 : Int)
";
/// Only claims that are proved.
const PROVED: &str = "def Small = { n : Int | Equal Bool (leq_int n (9 : Int)) True }
pub const blank : Char = (32 : Int)
pub const three : Small = (3 : Int)
pub fn low (n : Small) : Int ensures Equal Bool (leq_int result (9 : Int)) True = n
pub fn need (x : Int) : Int requires Equal Int x x = x
pub fn met (x : Int) (h : Equal Int x x) : Int = need x
pub fn near (x : Int) : Int = add_int x three
";
/// The same claims, and none of them is proved.
const OPEN: &str = "def Small = { n : Int | Equal Bool (leq_int n (9 : Int)) True }
pub const blank : Char = (55296 : Int)
pub const three : Small = (13 : Int)
pub fn low (n : Int) : Int ensures Equal Bool (leq_int result (9 : Int)) True = n
pub fn need (x : Int) : Int requires Equal Int x (5 : Int) = x
pub fn met (x : Int) : Int = need x
pub fn near (x : Int) : Int = add_int x three
";
const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":64},"invocation":{"nodes":64,"words":256,"data_bytes":512,"native_int_limbs":64},"persistent":{"nodes":64,"words":256,"data_bytes":512,"native_int_limbs":64}}"#;

/// A program that uses `near` of `declarations`, and ends with status 42.
fn program(declarations: &str) -> String {
    format!(
        "program capabilities FS FullAccess, RootExecution Allow
import Capability.Process.Exit (host_pure)
{declarations}
proc main (_input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  host_pure FullAccess ExitCode
    (match leq_int (near (7 : Int)) (6 : Int) {{
      True ↦ ExitCode.Success ; False ↦ ExitCode.Failure 42 }})
"
    )
}

/// A program and its modules, below a catalog root of their own.
struct Place(tempfile::TempDir);

impl Place {
    fn new(modules: &[(&str, &str)], declarations: &str) -> Self {
        let place = Self(tempfile::tempdir().expect("a folder"));
        let catalog = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
        for file in ["Process/Exit", "Filesystem/Authority", "Console/Text"] {
            let file = format!("Capability/{file}.ken.md");
            let text = std::fs::read_to_string(catalog.join(&file)).expect("a module");
            place.write(&format!("catalog/packages/{file}"), &text);
        }
        for (module, text) in modules {
            place.write(&format!("catalog/packages/{module}.ken"), text);
        }
        place.write("program.ken", &program(declarations));
        place.write("profile.json", PROFILE);
        place
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn write(&self, name: &str, text: &str) {
        let path = self.path(name);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
        std::fs::write(path, text).expect("a file");
    }

    fn ken(&self, arguments: &[&str], cache: &Path) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
        command.args(arguments).current_dir(self.0.path());
        command.env("KEN_MODULE_CACHE", cache);
        command.output().expect("the command")
    }

    /// What `check` and `run` of the program name: from source, then when they save
    /// the modules, then when they load them. The octets are the same each time.
    fn named_three_times(&self, route: &str, status: i32) -> Vec<String> {
        let folder = tempfile::tempdir().expect("a folder");
        let cache = folder.path().join("cache");
        let source = self.ken(&[route, "program.ken"], Path::new("off"));
        assert_eq!(source.status.code(), Some(status), "{source:?}");
        assert!(source.stdout.is_empty(), "{source:?}");
        for way in ["saving", "loading"] {
            let again = self.ken(&[route, "program.ken"], &cache);
            assert_eq!(again, source, "{route}, {way}");
            assert!(cache.is_dir(), "{route} saves nothing");
        }
        if route == "check" {
            assert_counted(&source);
        }
        named(&source.stderr)
    }

    fn named_by_native_build(&self) -> Vec<String> {
        let out = self.path("out");
        let arguments = ["native-build", "program.ken", "out", "profile.json"];
        let built = self.ken(&arguments, Path::new("off"));
        assert_eq!(built.status.code(), Some(0), "{built:?}");
        assert_eq!(built.stdout, b"out/ken-starter\n", "{built:?}");
        assert!(out.join("ken-starter").is_file());
        named(&built.stderr)
    }

    /// What the three commands name, which is the same.
    fn named(&self) -> Vec<String> {
        let check = self.named_three_times("check", 0);
        assert_eq!(self.named_three_times("run", 42), check);
        assert_eq!(self.named_by_native_build(), check);
        check
    }
}

/// The claims of the `unknown` lines, without the number of the claim in its
/// declaration: `Far.wrap.requires`.
fn named(stderr: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(stderr);
    let lines = text
        .lines()
        .filter_map(|line| line.strip_prefix("unknown "));
    lines
        .map(|line| {
            let claim = line.split(' ').next().expect("a claim");
            let (claim, number) = claim.rsplit_once('.').expect("a number");
            assert!(number.parse::<u32>().is_ok(), "{line}");
            claim.to_owned()
        })
        .collect()
}

/// `check` ends with the number of its lines, or prints nothing at all.
fn assert_counted(check: &Output) {
    let lines = named(&check.stderr).len();
    let text = String::from_utf8_lossy(&check.stderr);
    match lines {
        0 => assert_eq!(text, ""),
        _ => assert!(
            text.ends_with(&format!(
                "ken check: {lines} open obligation(s), status unknown\n"
            )),
            "{text}"
        ),
    }
}

/// AC-1a. The two sources declare the same names in the same order, with claims of
/// the same kinds, so a report cannot tell them apart by any of these.
#[test]
fn a_claim_is_named_only_without_a_proof() {
    let proved = Place::new(&[], PROVED);
    assert_eq!(proved.named(), [""; 0]);
    let quiet = proved.ken(&["run", "program.ken"], Path::new("off"));
    assert!(quiet.stderr.is_empty(), "{quiet:?}");

    let open = Place::new(&[], OPEN);
    let expected = [
        "blank.refinement",
        "three.refinement",
        "low.ensures",
        "met.requires",
    ];
    assert_eq!(open.named(), expected);
}

/// AC-1 and AC-2. `Far` is imported by `Near` alone. Its proved claim is in none of
/// the lines, also when a saved `Far` is loaded and the program needs little of it.
#[test]
fn the_commands_name_the_open_claims_of_every_loaded_module() {
    let own = "import Near (near)
fn own (x : Int) : Int requires Equal Int x (5 : Int) = x
const seven : Int = own (7 : Int)";
    let place = Place::new(&[("Far", FAR), ("Near", NEAR)], own);
    let expected = [
        "Far.wrap.requires",
        "Near.surrogate.refinement",
        "seven.requires",
    ];
    assert_eq!(place.named(), expected);

    // A module that both the program and another module import is loaded once.
    let both = format!("import Far (wrap)\n{own}");
    let place = Place::new(&[("Far", FAR), ("Near", NEAR)], &both);
    assert_eq!(place.named_three_times("check", 0), expected);

    // `ken check` of the module that is imported says the same of it.
    let near = place.ken(&["check", "catalog/packages/Near.ken"], Path::new("off"));
    assert_eq!(near.status.code(), Some(0), "{near:?}");
    assert_eq!(named(&near.stderr), expected[..2]);
    assert_counted(&near);
}

/// AC-3.
#[test]
fn imported_modules_without_open_claims_add_nothing() {
    let place = Place::new(&[("Proved", PROVED)], "import Proved (near)");
    assert_eq!(place.named(), [""; 0]);
    let quiet = place.ken(&["run", "program.ken"], Path::new("off"));
    assert!(quiet.stderr.is_empty(), "{quiet:?}");
}

/// A library names them as a program does. `twice` rests on none of them.
#[test]
fn a_library_names_the_open_claims_of_its_imports() {
    let place = Place::new(&[("Far", FAR), ("Near", NEAR)], "import Near (near)");
    let library = "import Near (near)\npub fn twice (x : Int) : Int = add_int x x\n";
    place.write("Lib.ken", library);
    let arguments = ["native-build", "--library", "twice", "Lib.ken", "out"];
    let built = place.ken(&arguments, Path::new("off"));
    assert_eq!(built.status.code(), Some(0), "{built:?}");
    let expected = ["Far.wrap.requires", "Near.surrogate.refinement"];
    assert_eq!(named(&built.stderr), expected);
}

/// AC-4: an `import` in the REPL loads modules by another path than a file does. It
/// names their open claims once in a session, and so does a declaration its own.
#[test]
fn a_session_names_each_open_claim_once() {
    let place = Place::new(&[("Far", FAR), ("Near", NEAR)], "import Near (near)");
    let script = "\
:def import Near (near)
:def const one : Int = near 1
:def const wrong : Char = (55297 : Int)
:def const right : Char = (33 : Int)
:def import Far (wrap)
:def const two : Int = wrap 2
:quit
";
    let mut session = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("repl")
        .current_dir(place.0.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("the REPL");
    let mut input = session.stdin.take().expect("its input");
    input.write_all(script.as_bytes()).expect("the script");
    drop(input);
    let output = session.wait_with_output().expect("the REPL ends");
    let text = String::from_utf8(output.stdout).expect("UTF-8");
    assert!(!text.contains("error"), "{text}");
    let expected = [
        "Far.wrap.requires",
        "Near.surrogate.refinement",
        "wrong.refinement",
    ];
    let lines = text.lines().map(|line| line.trim_start_matches("ken> "));
    let lines: Vec<&str> = lines.collect();
    assert_eq!(named(lines.join("\n").as_bytes()), expected, "{text}");
    let at = |start: &str| lines.iter().position(|line| line.trim().starts_with(start));
    assert!(
        at("imported: import Near") < at("unknown Far.wrap"),
        "{text}"
    );
    assert!(at("unknown Near.surrogate") < at("defined: one"), "{text}");
}
