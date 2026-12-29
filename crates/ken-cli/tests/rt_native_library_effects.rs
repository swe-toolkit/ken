//! LANG-NATIVE-LIBRARY-EFFECTFUL-EXPORTS: a compiled library exports functions that do
//! input or output, and a program that calls them learns their effects.
//!
//! **Source.** `spec/40-runtime/49-library-artifact-contract.md` sections 2.2, 2.3, 4.1, 6
//! and 7.2, and `spec/30-surface/36-effects.md` sections 1.4, 2.4 and 2.5.
//!
//! **Promise classes.** That a program does the same, or is refused with the same words,
//! with a library and with the library's source, and that a declaration table which says
//! less than the checked bodies show is refused before anything is linked, are durable
//! invariants. The octets of that table are a normative compatibility vector, which the
//! support module writes from the text of section 2.2 alone.
//!
//! **MEASURED:** output, exit status and files of the linked program and of the build from
//! source; the text of each refusal. **CLAIMED:** a compiled library changes neither what
//! a program performs nor what it must state. **GAP:** the listed programs. An effect that
//! stands only in a written function type is in no checked body, so a companion without it
//! is not refused; section 6 says so.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

#[path = "support/native_library.rs"]
mod native_library;

use std::process::Output;

use native_library::*;

/// `hello` acts through a function that has no export. `Inner` is a private record.
const LIBRARY: &str = r#"
import Capability.Process.Exit (host_bind, host_console, host_pure)
import Capability.Console.Text (write)
import Capability.System.IO
  (foldFile, FileFold, FileFolded, FileUnopenable, FileUnreadable, FileExceeded)

export MkJob, MkF, MkH, MkTag

proc line (a : Auth) (text : String) (n : Int) : HostIO a Int visits [Console] =
  host_bind a (Result IOError Unit) Int
    (host_console a (Result IOError Unit) (write ConsoleStream.Stdout (bytes_encode text)))
    (λ_. host_pure a Int n)
pub proc hello (a : Auth) (n : Int) : HostIO a Int visits [Console] =
  line a "hello\n" (add_int n 1)

pub proc size (a : Auth) (cap : Cap a) (path : Bytes) : HostIO a Int visits [FS] =
  host_bind a (FileFold Int) Int
    (foldFile a Int cap path (0 : Int) (λsum block. add_int sum (bytes_length block)))
    (λfolded. host_pure a Int (match folded {
      FileFolded n ↦ n; FileUnopenable _ ↦ 91; FileUnreadable _ _ ↦ 92; FileExceeded _ ↦ 93 }))

pub proc twice (a : Auth) (k : Int →[Console] HostIO a Int) (n : Int) : HostIO a Int
    visits [Console] =
  host_bind a Int Int (k n) k

pub proc wide (a : Auth) (n : Int) : HostIO a Int visits [Console, FS] = hello a n

pub proc greet (n : Int) : Int visits [Console] =
  let _ = write ConsoleStream.Stdout (bytes_encode "greet\n") in add_int n 2

pub proc ping (a : Auth) (n : Nat) : HostIO a Int visits [Console] =
  match n { Zero ↦ host_pure a Int 3; Suc less ↦ pong a less }
proc pong (a : Auth) (n : Nat) : HostIO a Int visits [Console] =
  match n { Zero ↦ line a "pong\n" 4; Suc less ↦ ping a less }

pub data Job = MkJob Int (Int →[Console] HostIO AFull Int)
pub proc act (job : Job) : HostIO AFull Int visits [Console] = match job { MkJob n k ↦ k n }
pub record Ops { op : Int →[Console] HostIO AFull Int, start : Int }
pub proc operate (o : Ops) : HostIO AFull Int visits [Console] = o.op o.start
record Inner { go : Int →[Console] HostIO AFull Int, spare : Int }
proc with_line (n : Int) : Inner visits [Console] = { go = line AFull "inner\n", spare = n }
pub proc inner (n : Int) : HostIO AFull Inner visits [Console] =
  let made = with_line n in host_pure AFull Inner made
pub fn still (n : Int) : Inner = { go = λm. host_pure AFull Int m, spare = n }

pub data F (a : Type) (x : a) : Type where { MkF : Int → F a x }
pub data H (a : Type) (x : a) : Type where { MkH : a → H a x }
pub data Tag a = MkTag Int
pub fn number (f : F Bool True) (h : H Bool True) (t : Tag Int) : Int =
  match f { MkF n ↦ match h { MkH _ ↦ match t { MkTag k ↦ add_int n k } } }
"#;

const EXPORTS: [&str; 11] = [
    "hello", "size", "twice", "wide", "greet", "ping", "act", "operate", "inner", "still", "number",
];

const NAMES: &str = "import E (hello, size, twice, wide, greet, ping, act, operate, inner, still, number,
  Job, MkJob, Ops, F, MkF, H, MkH, Tag, MkTag)
import Capability.Process.Exit (host_bind, host_console, host_pure)
import Capability.Console.Text (write)

proc say (n : Int) : HostIO AFull Int visits [Console] =
  host_bind AFull (Result IOError Unit) Int
    (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout (bytes_encode \"say\\n\")))
    (λ_. host_pure AFull Int (add_int n 1))
";

const NOTHING: &str = "
proc main (input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode visits [FS, Console] = host_pure AFull ExitCode ExitCode.Success
";

fn library() -> Library {
    Library::in_folder(Folder::with_catalog(&[]), "E", LIBRARY, &EXPORTS)
}

fn program(own: &str) -> String {
    format!("program capabilities FS AFull, RootExecution Allow\n{NAMES}{own}")
}

fn build(folder: &Folder, text: &str, libraries: &[(std::path::PathBuf, String)]) -> Output {
    folder.write("main.ken", text);
    let mut command = folder.ken();
    for (companion, hash) in libraries {
        command.arg("--import-library").arg(companion).arg(hash);
    }
    let profile = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE);
    let paths = ["main.ken", "out"].map(|name| folder.path(name));
    command.args(paths).arg(profile).output().unwrap()
}

/// The folder of a build with the library alone, and of one with its source.
fn both(library: &Library, text: &str) -> [(Folder, Output); 2] {
    let separate = Folder::with_catalog(&[]);
    let linked = build(&separate, text, &[library.pinned()]);
    let single = Folder::with_catalog(&[("E", LIBRARY)]);
    let from_source = build(&single, text, &[]);
    [(separate, linked), (single, from_source)]
}

fn error(folder: &Folder, output: &Output) -> String {
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(!folder.path("out").exists());
    let error = String::from_utf8(output.stderr.clone()).unwrap();
    error.replace(&folder.path("").display().to_string(), "")
}

/// The program in its own folder, which is the root of its files.
fn run_in(folder: &Folder, arguments: &[&str]) -> Output {
    let mut program = std::process::Command::new(folder.path("out/ken-starter"));
    program.args(arguments).current_dir(folder.path(""));
    program.stdin(std::process::Stdio::null()).output().unwrap()
}

/// AC-1. Two of the effects stand only in the type of a field. `first = k n` performs
/// since the program knows the row that `Job` carries, and `kept = pure.go 4` since it
/// knows that of `Inner`, which it cannot name. Without that row `kept` is an action and
/// no number.
#[test]
fn a_program_performs_what_the_functions_of_a_library_do() {
    let text = program(
        "
const one : F Bool True = MkF Bool True 1
const two : Tag Int = MkTag Int 2
const some : H Bool True = MkH Bool True False
proc ops (n : Int) : Ops visits [Console] = { op = say, start = n }
proc both_of (job : Job) : HostIO AFull Int visits [Console] =
  match job { MkJob n k ↦ let first = k n; second = act job in host_pure AFull Int n }

proc main (input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode visits [FS, Console] =
  match input { MkProcessInput words _ _ ↦ match words {
    Nil ↦ host_pure AFull ExitCode (ExitCode.Failure 90);
    Cons path _ ↦ match caps { ProgramCaps.MkProgramCaps cap ↦
      let greeting = hello AFull 0;
          bytes = size AFull cap path;
          said = twice AFull say 3;
          broad = wide AFull 4;
          greeted = greet 5;
          answer = ping AFull (Suc Zero);
          job = both_of (MkJob 7 say);
          own = ops 8;
          run = operate own;
          made = inner 6;
          gone = made.go 6;
          pure = still 5;
          kept = pure.go 4
      in host_pure AFull ExitCode (ExitCode.Failure (int_to_uint8_raw
        (add_int kept (add_int bytes (add_int said (add_int broad (add_int greeted (add_int job
          (add_int run (add_int made.spare (number one some two))))))))))) } } }
",
    );
    let lines = [
        "hello", "say", "say", "hello", "greet", "pong", "say", "say", "say", "inner",
    ];
    for (folder, built) in both(&library(), &text) {
        assert!(built.status.success(), "{built:?}");
        std::fs::write(folder.path("hundred"), [7; 100]).unwrap();
        let run = run_in(&folder, &["hundred"]);
        let output = String::from_utf8(run.stdout.clone()).unwrap();
        assert_eq!(output.lines().collect::<Vec<_>>(), lines, "{run:?}");
        // 4 + 100 + 5 + 5 + 7 + 7 + 9 + 6 + 3.
        assert_eq!(run.status.code(), Some(146), "{run:?}");
    }
}

/// AC-2. With the library and with its source the same message, that of the effect.
#[test]
fn a_caller_states_the_effects_of_a_library() {
    let library = library();
    for own in [
        "fn quiet (n : Int) : HostIO AFull Int = hello AFull n",
        "proc quiet (n : Int) : HostIO AFull Int visits [FS] = hello AFull n",
        "proc quiet (n : Int) : HostIO AFull Int visits [Console] = wide AFull n",
        "proc quiet (n : Int) : HostIO AFull Int visits [FS] =
  twice AFull (λm. host_pure AFull Int m) n",
        "fn quiet (n : Nat) : HostIO AFull Int = ping AFull n",
        "fn quiet (job : Job) : HostIO AFull Int = match job { MkJob n k ↦ k n }",
        "fn quiet (o : Ops) : HostIO AFull Int = o.op 1",
        "const plain : Job = MkJob 1 (λn. host_pure AFull Int n)
fn quiet (f : F Job plain) : Int = match f { MkF n ↦ n }",
    ] {
        let text = program(&format!("{own}\n{NOTHING}"));
        let [linked, single] = both(&library, &text).map(|(folder, built)| error(&folder, &built));
        assert!(
            linked.contains("E0038") && linked.contains("escape in `quiet`"),
            "{linked}"
        );
        assert_eq!(linked, single, "{own}");
    }
    // No field of `Tag` holds what its parameter is.
    let own = "fn quiet (t : Tag Job) : Int = match t { MkTag n ↦ n }";
    for (_, built) in both(&library, &program(&format!("{own}\n{NOTHING}"))) {
        assert!(built.status.success(), "{built:?}");
    }
}

/// The place of the entry for `name` in the module `E`.
fn entry(companion: &Companion, name: &str) -> usize {
    let mut last = (name.len() as u64).to_be_bytes().to_vec();
    last.extend(name.as_bytes());
    let mut entries = companion.declarations.iter();
    entries
        .position(|entry| entry.symbol.ends_with(&last))
        .unwrap()
}

/// The octets of section 2.2, by the declarations of `LIBRARY`.
#[test]
fn the_declaration_table_states_the_effects_of_what_a_program_can_meet() {
    let companion = library().companion();
    let table = &companion.declarations;
    assert!(table.is_sorted_by(|a, b| a.symbol < b.symbol));
    let console = ["Console"];
    for (name, content) in [
        ("hello", effects(&console, &[], None)),
        ("wide", effects(&["Console", "FS"], &[], None)),
        ("ping", effects(&console, &[], None)),
        ("number", effects(&[], &[], None)),
        ("Job", effects(&[], &console, Some(&[]))),
        ("Inner", effects(&[], &console, None)),
        ("F", effects(&[], &[], Some(&[true, false]))),
        ("H", effects(&[], &[], Some(&[true, false]))),
        ("Tag", effects(&[], &[], Some(&[false]))),
    ] {
        let entry = &table[entry(&companion, name)];
        assert_eq!(
            (entry.kind.as_str(), &entry.content),
            ("effects", &content),
            "{name}"
        );
    }
    // What no type of an export has is not there.
    let symbols = table
        .iter()
        .map(|entry| String::from_utf8_lossy(&entry.symbol).into_owned());
    assert!(!symbols.collect::<String>().contains("pong"));
}

/// AC-3. Each companion has its own hash as the pin.
#[test]
fn a_table_that_says_less_than_the_bodies_is_refused() {
    let shape = "unsupported export shape or shape mismatch";
    let says = |name: &'static str, content: Vec<u8>| {
        move |companion: &mut Companion| {
            let entry = entry(companion, name);
            companion.declarations[entry].content = content.clone();
        }
    };
    let without = |name: &'static str| {
        move |companion: &mut Companion| {
            companion.declarations.remove(entry(companion, name));
        }
    };
    type Change = Box<dyn Fn(&mut Companion)>;
    let changes: Vec<(Change, [&str; 2])> = vec![
        (
            Box::new(says("hello", effects(&[], &[], None))),
            [
                shape,
                "its body reaches the effect Console, which its row does not state",
            ],
        ),
        (
            Box::new(says("wide", effects(&["FS"], &[], None))),
            [
                shape,
                "its body reaches the effect Console, which its row does not state",
            ],
        ),
        (Box::new(without("act")), [shape, "act: it has no entry"]),
        (
            Box::new(without("Inner")),
            [shape, "Inner: it has no entry"],
        ),
        (
            Box::new(|companion| {
                let at = entry(companion, "number");
                let mut more = companion.declarations[at].clone();
                more.symbol.pop();
                more.symbol.push(b's');
                companion.declarations.insert(at + 1, more);
            }),
            [shape, "numbes: no export is it or has it in its type"],
        ),
        (
            Box::new(says("H", effects(&[], &[], Some(&[false, false])))),
            [
                shape,
                "a parameter that its fields name is said not to count",
            ],
        ),
        (
            Box::new(says("Job", effects(&[], &["Console"], Some(&[true])))),
            [shape, "it has another number of parameters and indices"],
        ),
        (
            Box::new(says("Ops", effects(&[], &["Console"], Some(&[])))),
            [shape, "it is no data type and has parameters"],
        ),
        (
            Box::new(|companion| companion.declarations[0].kind = "premises".into()),
            ["invalid companion", "unknown kind \"premises\""],
        ),
        (
            Box::new(|companion| companion.declarations[0].content.push(0)),
            [
                "invalid companion",
                "1 octets follow the content of an entry",
            ],
        ),
        (
            Box::new(says("wide", effects(&["FS", "Console"], &[], None))),
            [
                "invalid companion",
                "the effects are not in ascending order",
            ],
        ),
        (
            Box::new(|companion| companion.declarations.swap(0, 1)),
            [
                "invalid companion",
                "the declarations are not in ascending order",
            ],
        ),
    ];
    let mut library = library();
    let whole = library.companion();
    let text = program(NOTHING);
    for (change, parts) in changes {
        let mut changed = whole.clone();
        change(&mut changed);
        library.rewrite(&changed);
        let folder = Folder::with_catalog(&[]);
        let built = build(&folder, &text, &[library.pinned()]);
        let error = error(&folder, &built);
        for part in ["E0093"].iter().chain(&parts) {
            assert!(error.contains(part), "{part}: {error}");
        }
    }
    // A row that states more is no less honest than one in a source.
    let mut changed = whole.clone();
    says("hello", effects(&["Console", "FS"], &[], None))(&mut changed);
    library.rewrite(&changed);
    let folder = Folder::with_catalog(&[]);
    let built = build(&folder, &text, &[library.pinned()]);
    assert!(built.status.success(), "{built:?}");
}

/// Section 4.1. `big` uses only the number of an instance that also acts. Its body names
/// the whole instance, so the library cannot show that `big` is pure.
#[test]
fn a_function_that_reaches_an_effect_without_stating_it_is_no_export() {
    let folder = Folder::with_catalog(&[]);
    folder.write(
        "L.ken",
        "import Capability.Console.Text (write)
import Capability.Process.Exit (host_console)
class Acts a { proc go : Int →[Console] HostIO AFull (Result IOError Unit); size : Int }
proc say (n : Int) : HostIO AFull (Result IOError Unit) visits [Console] =
  host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout b\"say\")
instance Acts Bool { go = say; size = 7 }
fn size_of (a : Type) (d : Acts a) : Int = d.size
pub fn big (n : Int) : Int = add_int n (size_of Bool Acts_instance_Bool)
",
    );
    let paths = ["L.ken", "out"].map(|name| folder.path(name));
    let built = folder
        .ken()
        .args(["--library", "big"])
        .args(paths)
        .output()
        .unwrap();
    let error = error(&folder, &built);
    let reason = "library export big: its body reaches the effect Console, which its row does \
                  not state";
    assert!(error.contains("E0092") && error.contains(reason), "{error}");
}

/// AC-4. Every public function of the module but one, whose result is a type. The names
/// that it passes on from the prelude are no declarations of it.
#[test]
fn a_program_copies_a_file_with_the_compiled_input_output_module() {
    let folder = Folder::with_catalog(&[]);
    let module = "catalog/packages/Capability/System/IO.ken.md";
    let text = std::fs::read_to_string(folder.path(module)).unwrap();
    let mut exports = Vec::new();
    for line in text.lines() {
        let mut words = line.split(' ');
        let kind = words
            .next()
            .filter(|word| *word == "pub")
            .and_then(|_| words.next());
        if matches!(kind, Some("fn" | "proc" | "const" | "theorem")) {
            exports.extend(words.next());
        }
    }
    exports.retain(|name| *name != "write_all_count_fits");
    let built = folder
        .ken()
        .arg("--library")
        .args(&exports)
        .args([module, "lib"].map(|name| folder.path(name)))
        .output()
        .unwrap();
    assert!(built.status.success(), "{built:?}");
    let lines = String::from_utf8(built.stdout).unwrap();
    let hash = lines.lines().last().unwrap();
    let hash = hash.strip_prefix("companion_hash ").unwrap().to_string();

    let copy = "program capabilities FS AFull, RootExecution Allow
import Capability.System.IO
  (foldFile, FileFold, FileFolded, FileUnopenable, FileUnreadable, FileExceeded)
import Capability.Filesystem.Authority (write_file)
import Capability.Process.Exit (host_bind, host_fs, host_pure)

proc copy (cap : Cap AFull) (from : Bytes) (to : Bytes) : HostIO AFull ExitCode visits [FS] =
  let read = foldFile AFull Bytes cap from b\"\" (λsum block. bytes_concat sum block) in
  match read {
    FileFolded octets ↦ host_bind AFull (Result FileError Unit) ExitCode
      (host_fs AFull (Result FileError Unit)
        (write_file AFull cap to CreatePolicy.CreateOrTruncate octets))
      (λdone. host_pure AFull ExitCode
        (match done { Ok _ ↦ ExitCode.Success; Err _ ↦ ExitCode.Failure 3 }));
    FileUnopenable _ ↦ host_pure AFull ExitCode (ExitCode.Failure 1);
    FileUnreadable _ _ ↦ host_pure AFull ExitCode (ExitCode.Failure 2);
    FileExceeded _ ↦ host_pure AFull ExitCode (ExitCode.Failure 2) }

proc main (input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode visits [FS] =
  match caps { ProgramCaps.MkProgramCaps cap ↦ match input { MkProcessInput words _ _ ↦
    match words {
      Cons from rest ↦ match rest {
        Cons to _ ↦ copy cap from to;
        Nil ↦ host_pure AFull ExitCode (ExitCode.Failure 4) };
      Nil ↦ host_pure AFull ExitCode (ExitCode.Failure 4) } } }
";
    let companion = folder.path("lib/Capability.System.IO.kenlib");
    let built = build(&folder, copy, &[(companion, hash)]);
    assert!(built.status.success(), "{built:?}");
    let octets = (0..100_000u32)
        .map(|at| (at % 251) as u8)
        .collect::<Vec<_>>();
    std::fs::write(folder.path("from"), &octets).unwrap();
    let run = run_in(&folder, &["from", "to"]);
    assert_eq!(run.status.code(), Some(0), "{run:?}");
    assert!(std::fs::read(folder.path("to")).unwrap() == octets);
    let missing = run_in(&folder, &["nowhere", "to"]);
    assert_eq!(missing.status.code(), Some(1), "{missing:?}");
}
