//! RT-NATIVE-BUILD-LOADS-SAVED-MODULES: a native build with a folder of saved modules.
//!
//! **Source.** `spec/30-surface/33-declarations.md` §3.2.2,
//! `spec/40-runtime/49-library-artifact-contract.md` §6, and the ruling
//! `evt_55rtzva9cz43q`.
//!
//! **Promise class.** Durable invariants, with one transition sentinel: that the emission
//! refuses the last program of `a_program_is_refused_as_from_source`. What the row says of
//! a refusal is durable, and the program is only one that is refused today.
//!
//! **MEASURED:** the three files of a build from source and of one that loads its
//! modules, octet for octet, or the text of the refusal; which modules were loaded, and
//! what was left out. The rows on the command change a saved module and see whether the
//! program that is built changes with it. **CLAIMED:** a build writes the same whether
//! its modules were checked now or before, and uses a saved module only where `ken run`
//! does. **THE GAP:** small modules made here; `cat_rt_native_build_saved_modules` has
//! three programs of `examples`.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

#[path = "support/native_library.rs"]
mod native_library;
#[path = "support/native_saved_modules.rs"]
mod native_saved_modules;

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use ken_elaborator::modules::Way;
use native_library::*;
use native_saved_modules::*;
use sha2::{Digest, Sha256};

/// `program` in `folder` from source, and then with everything that this saved. All its
/// modules are loaded, but those of `libraries`.
#[track_caller]
fn both_ways(
    folder: &Folder,
    program: &str,
    libraries: &[(PathBuf, String)],
    ways: &[Way],
) -> Answer {
    folder.write_program(program);
    both_ways_of(&folder.path("main.ken"), libraries, ways)
}

#[track_caller]
fn files(answer: Answer) {
    if let Err(refusal) = answer {
        panic!("{refusal}");
    }
}

#[track_caller]
fn refused(answer: Answer, parts: &[&str]) {
    let refusal = answer.err().expect("a refusal");
    for part in parts {
        assert!(refusal.contains(part), "{part}: {refusal}");
    }
}

/// A class with an instance, a proof, and a record. The program names all but one
/// function.
#[test]
fn a_program_is_the_same_whose_module_has_an_instance_and_a_proof() {
    let module = "pub class Mark a { tag : a → Int }
pub data Color = Red | Green
instance Mark Color { tag = λc. match c { Red ↦ 1; Green ↦ 2 } }
pub fn marked (c : Color) : Int where Mark Color = d.tag c
pub theorem same (n : Nat) : Equal Nat n n = Refl
pub record Weights { left : Int, right : Int }
pub fn weigh (p : Weights) : Int = sub_int p.left p.right
pub fn spare (p : Weights) : Int = add_int p.left p.right
export Red, Green
";
    let program = "import Some.Marks (Color, Green, Red, Weights, marked, same, weigh)

theorem known (n : Nat) : Equal Nat n n = same n
fn answer (n : Int) : Int =
  add_int (marked (match leq_int n 5 { True ↦ Red; False ↦ Green }))
    (weigh { left = n, right = 2 })
";
    let folder = Folder::new(&[("Some/Marks", module)]);
    files(both_ways(&folder, program, &[], &[Way::Needed]));
}

/// The command loads such a program in a way of its own, and never from a file.
#[test]
fn a_program_that_is_a_module_of_the_catalog_is_the_same() {
    let module = "pub fn used (x : Int) : Int = add_int x 1\npub fn spare (x : Int) : Int = x\n";
    let program = "import Some.Module (used)\n\nfn answer (n : Int) : Int = used n\n";
    let folder = Folder::new(&[("Some/Module", module), ("Main", &whole_program(program))]);
    let main = folder.path("catalog/packages/Main.ken");
    files(both_ways_of(&main, &[], &[Way::Needed]));
}

/// Each group of recursive functions has a number in the package. The program needs the
/// last one of twelve, so its number changes, and `Scc2` stands after `Scc13`.
#[test]
fn a_program_is_the_same_whose_groups_of_functions_have_other_numbers() {
    let mut module = String::new();
    for at in 1..=12 {
        module += &format!(
            "pub fn sum{at} (n : Nat) (x : Int) : Int = match n {{ Zero ↦ x; \
             Suc less ↦ add_int {at} (sum{at} less x) }}\n"
        );
    }
    let program = "import Some.Sums (sum12)

fn long (n : Int) : Nat = match leq_int n 5 { True ↦ Suc (Suc Zero); False ↦ Suc Zero }
fn answer (n : Int) : Int = sum12 (long n) n
";
    let folder = Folder::new(&[("Some/Sums", &module)]);
    files(both_ways(&folder, program, &[], &[Way::Needed]));
}

/// The build asks about each claim of a module whether it is still open, also of one
/// that the program does not need. The report of its names (70 §1.4) is the same too.
#[test]
fn a_build_names_the_same_open_claims_and_reports_the_same() {
    let claims = "pub fn used (x : Int) : Int = x
pub fn unsettled (x : Int) : Char = (55296 : Int)
";
    let program = "import Some.Claims (used)\n\nfn answer (n : Int) : Int = used n\n";
    let folder = Folder::new(&[("Some/Claims", claims)]);
    let cache = Cache::new();
    let built = |cache: &Path| {
        let path = folder.path("report");
        let mut option = std::ffi::OsString::from("--resolution-report=");
        option.push(&path);
        let ken = Path::new(env!("CARGO_BIN_EXE_ken"));
        let built = command_build(ken, &[option], &folder, program, cache);
        assert!(built.status.success(), "{built:?}");
        let report = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        // A compiler with test support prints a record of its planner too.
        let said = String::from_utf8(built.stderr).unwrap();
        let claims = said.lines().filter(|line| line.starts_with("unknown "));
        (claims.map(str::to_string).collect::<Vec<_>>(), report)
    };
    let source = built(Path::new("off"));
    let (claims, report) = &source;
    let [claim] = &claims[..] else {
        panic!("one claim is open: {claims:?}")
    };
    assert!(
        claim.starts_with("unknown Some.Claims.unsettled.refinement."),
        "{claim}"
    );
    assert!(report.contains("Some.Claims"), "{report}");
    assert_eq!(built(&cache.path()), source, "saving");
    assert_eq!(built(&cache.path()), source, "loading");
    files(both_ways(&folder, program, &[], &[Way::Needed]));
}

const KIND: &str = "pub data Kind = One Int | Two Int
export One, Two
pub fn next (x : Int) : Int = add_int x 1
";

/// It brings `Kind` of the module, which the program does not name.
const LIBRARY: &str = "import Some.Kind (Kind, One, Two)
pub fn make (n : Int) : Kind = match leq_int n (5 : Int) { True ↦ One n; False ↦ Two n }
pub fn good (k : Kind) : Int = match k { One n ↦ n; Two n ↦ mul_int n (10 : Int) }
";

const WITH_LIBRARY: &str = "import T (good, make)
import Some.Kind (next)

fn answer (n : Int) : Int = next (good (make n))
";

/// Nothing is left out beside a library, because the library is compared with what is
/// there. So `Kind` is, although nothing names it.
#[test]
fn a_program_with_a_library_is_the_same_and_has_the_whole_of_its_modules() {
    let library = Library::new("T", LIBRARY, &["make", "good"], &[("Some/Kind", KIND)]);
    let folder = Folder::new(&[("Some/Kind", KIND)]);
    files(both_ways(
        &folder,
        WITH_LIBRARY,
        &[library.pinned()],
        &[Way::Whole],
    ));

    // The library's own module and one that imports it also stand in this catalog. What
    // was saved of them is about their sources, so it is passed over, not refused.
    let user = "import T (good, make)\npub fn both (n : Int) : Int = good (make n)\n";
    let modules = [("Some/Kind", KIND), ("T", LIBRARY), ("Some/User", user)];
    let program = "import T (good, make)
import Some.User (both)
import Some.Kind (next)

fn answer (n : Int) : Int = next (both n)
";
    let folder = Folder::new(&modules);
    folder.write_program(program);
    let (main, mut store) = (folder.path("main.ken"), Store::default());
    let mut built = |libraries: &[_], way| both_ways_in(&mut store, &main, libraries, &[way]);
    let of_sources = built(&[], Way::Needed).unwrap();
    let with_library = built(&[library.pinned()], Way::Whole).unwrap();
    assert!(
        of_sources != with_library,
        "the library's code is in its archive"
    );
}

/// The library was built with another `Kind`.
#[test]
fn a_library_that_does_not_fit_a_saved_module_is_refused_as_from_source() {
    let other = KIND.replace("One Int | Two Int", "Two Int | One Int");
    let library = Library::new("T", LIBRARY, &["make", "good"], &[("Some/Kind", &other)]);
    let folder = Folder::new(&[("Some/Kind", KIND)]);
    let answer = both_ways(&folder, WITH_LIBRARY, &[library.pinned()], &[Way::Whole]);
    refused(answer, &["Kind"]);
}

const STEPS: &str = "pub fn step (x : Int) : Int = add_int x 1\npub fn spare (x : Int) : Int = x\n";

/// Three refusals: of the elaboration, of the preparation, and of the emission, which
/// asks the environment nothing and so is not repeated.
#[test]
fn a_program_is_refused_as_from_source() {
    let folder = Folder::new(&[("Some/Steps", STEPS)]);
    let twice = [Way::Needed, Way::Whole];
    let import = "import Some.Steps (step)\n";
    let wrong = format!("{import}\nfn answer (n : Int) : Int = step True\n");
    refused(
        both_ways(&folder, &wrong, &[], &twice),
        &["elaboration failed"],
    );

    // An entry that is there and is not `main`.
    let other = format!("{import}\nfn answer (n : Int) : Int = step n\n");
    folder.write(
        "main.ken",
        &whole_program(&other).replace("proc main", "proc other"),
    );
    let answer = both_ways_of(&folder.path("main.ken"), &[], &twice);
    refused(answer, &["MissingMain"]);

    let float = format!(
        "{import}
fn output (words : List Bytes) : Bytes =
  match eq_float (add_float 1.5 (match words {{ Nil ↦ 1.0; Cons _ _ ↦ 2.0 }})) 2.5 {{
    True ↦ b\"a\";
    False ↦ match leq_int (step 1) 2 {{ True ↦ b\"b\"; False ↦ b\"c\" }} }}
"
    );
    refused(
        both_ways(&folder, &float, &[], &twice),
        &["normalized native closure"],
    );

    // Transition sentinel. Boundary: each function of the second list uses one of the first,
    // which has its own type, and native code has no form for that. Retired by the package that
    // retires `still_refused::a_function_that_uses_one_of_its_own_type` in
    // `rt_native_functions_in_a_list`, and owed by it: the row then needs another program that
    // the emission refuses.
    let list = list_of_steps(
        "
fn twice (steps : List (Int → Int)) : List (Int → Int) = match steps {
  Nil ↦ Nil (Int → Int);
  Cons one rest ↦ Cons (Int → Int) (λx. one (one x)) (twice rest) }",
        "twice (plan words)",
    );
    refused(
        both_ways(&folder, &list, &[], &[Way::Needed]),
        &["ObjectEmission"],
    );
}

/// A program that runs the functions in `steps`, a list, which may be made of `plan words`. Each
/// function in that calls `step`, which the program takes from a module.
fn list_of_steps(functions: &str, steps: &str) -> String {
    format!(
        "import Some.Steps (step)

fn through (steps : List (Int → Int)) (x : Int) : Int = match steps {{
  Nil ↦ x;
  Cons one rest ↦ through rest (one x) }}
fn plan (words : List Bytes) : List (Int → Int) = match words {{
  Nil ↦ Nil (Int → Int);
  Cons word rest ↦ Cons (Int → Int) (λx. add_int (step x) (bytes_length word)) (plan rest) }}{functions}
fn output (words : List Bytes) : Bytes =
  match leq_int (through ({steps}) 0) 3 {{ True ↦ b\"a\"; False ↦ b\"b\" }}
"
    )
}

/// LANG-NATIVE-FUNCTIONS-IN-A-LIST-MADE-AT-RUN-TIME. Native code is made of another form of
/// the program, in which the functions of the list are data. That form is the same too.
#[test]
fn a_program_is_the_same_that_stores_functions() {
    let folder = Folder::new(&[("Some/Steps", STEPS)]);
    let program = list_of_steps("", "plan words");
    files(both_ways(&folder, &program, &[], &[Way::Needed]));
}

// --- the command --------------------------------------------------------------

/// A fold that hands a function on to its next turn, over a tree whose first leaf is `leaf`.
fn handing_on(leaf: &str, read: &str) -> String {
    format!(
        "pub data T = Leaf Int | Node (List T) (List T)
export Leaf, Node
pub fn row (n : Nat) : List T = match n {{ Zero ↦ Nil T; Suc m ↦ Cons T (Leaf 5) (row m) }}
pub fn sum (f : Int → Int) (t : T) : Int = match t {{ Leaf k ↦ {leaf}; Node c d ↦ match c {{
  Nil ↦ 1; Cons p _ ↦ match d {{ Nil ↦ (recursive result for p);
    Cons q r ↦ f (recursive result for {read}) }} }} }}
pub fn spare (x : Int) : Int = x
"
    )
}

/// LANG-NATIVE-A-REFUSED-FORM-HAS-A-WAY-BACK. A program that lowering refuses in its first
/// form is built in another one, and one that it refuses in every form stays refused, for
/// the same reason. Each is elaborated once: that a form is refused is no reason to repeat
/// the run.
#[test]
fn another_form_is_tried_without_another_elaboration() {
    let program = |chosen: &str| {
        format!(
            "import Some.Trees (Leaf, Node, T, row, sum)

fn count (words : List Bytes) : Nat = match words {{ Nil ↦ Zero; Cons _ r ↦ Suc (count r) }}
fn chosen (n : Nat) : Int → Int = match n {{ Zero ↦ λx. add_int x 1; Suc _ ↦ λx. {chosen} }}
fn answer_of (n : Nat) : Int = sum (chosen n) (Node (Cons T (Leaf 2) (Nil T)) (row n))
fn output (words : List Bytes) : Bytes = match leq_int (answer_of (count words)) 9 {{
  True ↦ b\"a\"; False ↦ b\"b\" }}
"
        )
    };
    let folder = Folder::new(&[("Some/Trees", &handing_on("k", "r"))]);
    let once = [Way::Needed];
    files(both_ways(&folder, &program("mul_int x 2"), &[], &once));
    let folder = Folder::new(&[("Some/Trees", &handing_on("f k", "q"))]);
    refused(
        both_ways(&folder, &program("div_int 60 x"), &[], &once),
        &["a closure cannot cross the boundary"],
    );
}

const SAYS: &str = "pub const said : String = \"good day\"\n";
const SAYING: &str = "import Some.Saying (said)

fn output (_words : List Bytes) : Bytes = bytes_encode said
";

/// A folder that a command may use for saved modules.
struct Cache(tempfile::TempDir);

impl Cache {
    fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }

    /// The command makes it, for this user alone.
    fn path(&self) -> PathBuf {
        self.0.path().join("cache")
    }

    fn files(&self) -> Vec<PathBuf> {
        let (mut files, mut pending) = (Vec::new(), vec![self.path()]);
        while let Some(path) = pending.pop() {
            match path.is_dir() {
                true => pending.extend(
                    std::fs::read_dir(&path)
                        .unwrap()
                        .map(|entry| entry.unwrap().path()),
                ),
                false => files.push(path),
            }
        }
        files
    }

    /// The saved module that says "good day" says "good dog" from now on, as only this
    /// user's own compiler can write it: with the right digest (33 §3.2.2).
    fn forge(&self) -> PathBuf {
        let (from, to) = (b"good day", b"good dog");
        let files = self.files().into_iter();
        let holds = |path: &PathBuf| {
            let octets = std::fs::read(path).unwrap();
            octets.windows(from.len()).any(|part| part == from)
        };
        let [path] = &files.filter(holds).collect::<Vec<_>>()[..] else {
            panic!("one module says it");
        };
        let file = std::fs::read(path).unwrap();
        let (key, mut octets) = (file[..32].to_vec(), file[64..].to_vec());
        let digest = |octets: &[u8]| Sha256::digest([&key[..], octets].concat());
        assert_eq!(file[32..64], digest(&octets)[..]);
        let places = octets.windows(from.len()).enumerate();
        let places = places.filter(|(_, part)| part == from).map(|(at, _)| at);
        for at in places.collect::<Vec<_>>() {
            octets[at..at + to.len()].copy_from_slice(to);
        }
        let file = [&key[..], &digest(&octets), &octets].concat();
        std::fs::write(path, file).unwrap();
        path.clone()
    }
}

fn cache_build(folder: &Folder, program: &str, cache: &Path) -> std::process::Output {
    command_build(
        Path::new(env!("CARGO_BIN_EXE_ken")),
        &[],
        folder,
        program,
        cache,
    )
}

fn command_build(
    ken: &Path,
    options: &[std::ffi::OsString],
    folder: &Folder,
    program: &str,
    cache: &Path,
) -> std::process::Output {
    folder.write_program(program);
    Command::new(ken)
        .arg("native-build")
        .args(options)
        .args(["main.ken", "out"].map(|name| folder.path(name)))
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
        .env("KEN_MODULE_CACHE", cache)
        .output()
        .unwrap()
}

/// What the program says that `ken` builds with `cache`.
#[track_caller]
fn said(ken: &Path, folder: &Folder, cache: &Path) -> String {
    let built = command_build(ken, &[], folder, SAYING, cache);
    assert!(built.status.success(), "{built:?}");
    let run = folder.run(&[]);
    assert!(run.status.success(), "{run:?}");
    String::from_utf8(run.stdout).unwrap()
}

/// The program that is built says what the saved module says, so the command does load
/// it; and it says what the source says wherever the file may not be used.
#[test]
fn the_command_uses_a_saved_module_only_where_ken_run_does() {
    let ken = Path::new(env!("CARGO_BIN_EXE_ken"));
    let folder = Folder::new(&[("Some/Saying", SAYS)]);
    let cache = Cache::new();
    assert_eq!(said(ken, &folder, &cache.path()), "good day");
    let forged = cache.forge();
    assert_eq!(
        said(ken, &folder, &cache.path()),
        "good dog",
        "it is loaded"
    );

    assert_eq!(said(ken, &folder, Path::new("off")), "good day");

    // Another compiler has files of its own. The loader of the system does not read what
    // follows the program.
    let other = folder.path("ken");
    std::fs::copy(ken, &other).unwrap();
    let file = std::fs::OpenOptions::new().append(true).open(&other);
    file.unwrap().write_all(b"another").unwrap();
    assert_eq!(said(&other, &folder, &cache.path()), "good day");

    // A changed module has another key.
    folder.write(
        "catalog/packages/Some/Saying.ken",
        &SAYS.replace("day", "eve"),
    );
    assert_eq!(said(ken, &folder, &cache.path()), "good eve");
    folder.write("catalog/packages/Some/Saying.ken", SAYS);
    assert_eq!(said(ken, &folder, &cache.path()), "good dog");

    // Others can write to it.
    std::fs::set_permissions(&forged, std::fs::Permissions::from_mode(0o622)).unwrap();
    assert_eq!(said(ken, &folder, &cache.path()), "good day");

    let bad = cache_build(&folder, SAYING, Path::new("cache"));
    assert_eq!(bad.status.code(), Some(1));
    let error = String::from_utf8(bad.stderr).unwrap();
    assert!(error.contains("KEN_MODULE_CACHE"), "{error}");
}

/// What the command saves of a program is there for its next build, also when the
/// program is refused after its modules were checked.
#[test]
fn a_refused_build_leaves_its_modules() {
    let folder = Folder::new(&[("Some/Saying", SAYS)]);
    let cache = Cache::new();
    let wrong = SAYING.replace("bytes_encode said", "said");
    let refused = cache_build(&folder, &wrong, &cache.path());
    assert_eq!(refused.status.code(), Some(1), "{refused:?}");
    cache.forge();
    let ken = Path::new(env!("CARGO_BIN_EXE_ken"));
    assert_eq!(said(ken, &folder, &cache.path()), "good dog");
}

/// Its files go to other users, and a saved module is for one user. SOURCE: the frame,
/// deliverable 3.
#[test]
fn a_library_is_built_from_source() {
    let folder = Folder::new(&[("Some/Saying", SAYS)]);
    let cache = Cache::new();
    let ken = Path::new(env!("CARGO_BIN_EXE_ken"));
    assert_eq!(said(ken, &folder, &cache.path()), "good day");
    cache.forge();
    folder.write(
        "T.ken",
        "import Some.Saying (said)\npub fn good (_x : Int) : Bytes = bytes_encode said\n",
    );
    let built = |out: &str, cache: &Path| {
        let mut command = folder.ken();
        command.env("KEN_MODULE_CACHE", cache);
        command.args(["--library", "good"]);
        let built = command
            .args(["T.ken", out].map(|name| folder.path(name)))
            .output();
        let built = built.unwrap();
        assert!(built.status.success(), "{built:?}");
        std::fs::read(folder.path(out).join("libT.a")).unwrap()
    };
    let with_folder = built("with", &cache.path());
    assert!(with_folder == built("without", Path::new("off")));
}
