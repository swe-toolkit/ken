//! LANG-NATIVE-LIBRARY-USES-ANOTHER-LIBRARY: a library that is built from its own source
//! and other compiled libraries.
//!
//! **Source.** `spec/40-runtime/49-library-artifact-contract.md` sections 2.2, 2.3, 5, 6
//! and 7, `spec/40-runtime/46-checked-core-package.md` section 1.3, and the cases of
//! `conformance/runtime/seed-native-library-uses-another-library.md`.
//!
//! **Promise classes.** That a program answers the same with the libraries and with their
//! sources, that the code of an export which a library's archive defines is once in the
//! program, and that a program without the very libraries with which another one was built
//! is refused before anything is linked, are durable invariants. The octets of an entry of
//! the kind `library` are a normative compatibility vector, which the support module
//! writes from the text of section 2.2 alone.
//!
//! **MEASURED:** standard output of the linked program and of the build from source; the
//! symbols of an archive; the answer when another function stands in the place of the first
//! library's; the text of each refusal; the trust report. **CLAIMED:** a library names what
//! it takes from another one and does not hold it, and the program has one of each.
//! **GAP:** the listed programs, and three libraries in one another at most.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

#[path = "support/native_library.rs"]
mod native_library;

use std::path::PathBuf;
use std::process::Output;

use native_library::*;

const PLAN: &str = "pub fn plan (n : Int) : Int = add_int (mul_int n (2 : Int)) (1 : Int)\n";
const TWO: &str = "import L (plan)\npub fn two (n : Int) : Int = plan (plan n)\n";

type Source<'a> = (&'a str, &'a str, &'a [&'a str]);

/// `sources` as libraries, each built with those before it, with `modules` in the catalog
/// of each.
#[track_caller]
fn chain(sources: &[Source], modules: &[(&str, &str)]) -> Vec<Library> {
    let mut built = Vec::<Library>::new();
    for (module, text, exports) in sources {
        let pins = built.iter().map(Library::pinned).collect::<Vec<_>>();
        built.push(Library::on(
            Folder::new(modules),
            module,
            text,
            exports,
            &pins,
        ));
    }
    built
}

/// The program linked with its libraries and the program compiled with their sources.
#[track_caller]
fn same(
    sources: &[Source],
    theirs: &[(&str, &str)],
    own: &[(&str, &str)],
    program: &str,
    expected: &str,
) -> (Folder, Vec<Library>) {
    let built = chain(sources, theirs);
    let pins = built.iter().map(Library::pinned).collect::<Vec<_>>();
    let folder = Folder::new(own);
    answers(&folder, program, &pins, expected);
    let mut modules = theirs.to_vec();
    modules.extend(sources.iter().map(|(module, text, _)| (*module, *text)));
    answers(&Folder::new(&modules), program, &[], expected);
    (folder, built)
}

#[track_caller]
fn answers(folder: &Folder, program: &str, libraries: &[(PathBuf, String)], expected: &str) {
    let output = folder.build(program, libraries);
    assert!(output.status.success(), "{program}: {output:?}");
    let run = folder.run(&["3", "8"]);
    assert_eq!(
        String::from_utf8_lossy(&run.stdout),
        expected,
        "{program}: {run:?}"
    );
}

#[track_caller]
fn refusal(program: &str, libraries: &[(PathBuf, String)]) -> String {
    let folder = Folder::new(&[]);
    let output = folder.build(program, libraries);
    assert_eq!(output.status.code(), Some(1), "{program}: {output:?}");
    assert!(!folder.path("out").exists());
    String::from_utf8(output.stderr).unwrap()
}

#[track_caller]
fn has(error: &str, parts: &[&str]) {
    for part in parts {
        assert!(error.contains(part), "{part}: {error}");
    }
}

/// AC-1, with the frame's program, and AC-2. The program that imports `U` alone and the one
/// that imports both. In place of `plan` a function that adds one more to it: the same
/// object of the program and the same archive of `U` then answer with it.
#[test]
fn a_library_calls_the_function_of_another_one() {
    let sources: &[Source] = &[("L", PLAN, &["plan"]), ("U", TWO, &["two"])];
    let both = "import U (two)\nimport L (plan)\n
fn answer (n : Int) : Int = add_int (mul_int (two n) (100 : Int)) (plan n)\n";
    same(sources, &[], &[], both, "1507\n3517\n");
    let alone = "import U (two)\n\nfn answer (n : Int) : Int = two n\n";
    let (folder, built) = same(sources, &[], &[], alone, "15\n35\n");

    let native = |library: &Library| library.companion().exports[0].native_name.clone();
    let (plan, two) = (native(&built[0]), native(&built[1]));
    let archive = std::fs::read(built[1].archive_path()).unwrap();
    let archive = object::read::archive::ArchiveFile::parse(&*archive).unwrap();
    let mut members = 0;
    for member in archive.members() {
        let octets = std::fs::read(built[1].archive_path()).unwrap();
        let (defined, undefined) = symbols(member.unwrap().data(&*octets).unwrap());
        assert!(defined.contains(&two) && !defined.contains(&plan));
        assert!(undefined.contains(&plan));
        members += 1;
    }
    assert_eq!(members, 1);

    let more = PLAN.replace("(1 : Int)", "(2 : Int)");
    let other = Library::new("L", &more, &["plan"], &[]);
    let its_name = native(&other);
    // The helper takes one archive, so a script of the linker names both.
    let both = [&built[1], &other].map(|library| library.archive_path());
    let both = both.map(|path| format!("\"{}\"", path.display())).join(" ");
    let script = folder.path("both.a");
    std::fs::write(&script, format!("GROUP ( {both} )\n")).unwrap();
    let program = linked_with(
        &folder,
        &plan,
        &format!("uint64_t {its_name}(const void *, const uint64_t *, uint64_t *);"),
        &format!("return {its_name}(services, args, result);"),
        Some(script),
    );
    // 2 (2 n + 2) + 2 in place of 2 (2 n + 1) + 1.
    assert_eq!(run(&program, &["3", "8"]).stdout, b"18\n38\n");
}

const TOKENS: &str = "export Mint, Burn
pub data Token = Mint Int | Burn Int
pub fn make (n : Int) : Token = match leq_int n (5 : Int) { True ↦ Mint n; False ↦ Burn n }
pub fn worth (t : Token) : Int = match t { Mint n ↦ n; Burn n ↦ mul_int n (10 : Int) }
";

const PASSES: &str = "import L (Token, Mint, Burn, make, worth)
export L (Token, Mint, Burn)
pub fn turned (t : Token) : Token = match t { Mint n ↦ Burn n; Burn n ↦ Mint n }
pub fn passed (t : Token) : Token = t
pub fn fresh (n : Int) : Token = Burn n
pub fn counted (t : Token) : Int = match t { Mint n ↦ (1 : Int); Burn n ↦ (2 : Int) }
";

/// AC-1. Both constructors go from one of the three to another, in every direction, and
/// each side tells them apart.
#[test]
fn a_type_of_the_first_library_goes_through_the_second_and_back() {
    let sources: &[Source] = &[
        ("L", TOKENS, &["make", "worth"]),
        ("U", PASSES, &["turned", "passed", "fresh", "counted"]),
    ];
    let program = "import L (make, worth)
import U (Token, Mint, Burn, turned, passed, fresh, counted)

fn own (t : Token) : Int = match t { Mint n ↦ (3 : Int); Burn n ↦ (4 : Int) }
fn place (left : Int) (a : Int) : Int = add_int (mul_int left (100 : Int)) a
fn answer (n : Int) : Int = place (place (place (place
  (worth (passed (make n)))
  (worth (turned (make n))))
  (counted (make n)))
  (own (fresh n)))
  (counted (Mint n))
";
    same(sources, &[], &[], program, "330010401\n8008020401\n");
}

/// AC-1. What the two make of the same type is one type in the program.
#[test]
fn two_libraries_on_one_library_share_its_type() {
    let first = "import L (Token, make)\npub fn one (n : Int) : Token = make n\n";
    let second = "import L (Token, worth)\npub fn seen (t : Token) : Int = worth t\n";
    let own = [("L", TOKENS, &["make", "worth"][..])];
    let base = chain(&own, &[]);
    let on = |module: &str, text: &str, export: &str| {
        let pins = [base[0].pinned()];
        Library::on(Folder::new(&[]), module, text, &[export], &pins)
    };
    let (one, two) = (on("U", first, "one"), on("V", second, "seen"));
    let program = "import U (one)\nimport V (seen)\n\nfn answer (n : Int) : Int = seen (one n)\n";
    let pins = [&base[0], &one, &two].map(Library::pinned);
    answers(&Folder::new(&[]), program, &pins, "3\n80\n");
    let modules = [("L", TOKENS), ("U", first), ("V", second)];
    answers(&Folder::new(&modules), program, &[], "3\n80\n");
}

/// The middle one takes a type and a function of the first one and gives them on.
#[test]
fn a_library_on_a_library_on_a_library() {
    let middle = "import K (Token, Mint, make)
pub data Held = Hold Token Int
export Hold
pub fn held (n : Int) : Held = Hold (make n) n\n";
    let last = "import K (worth)\nimport L (Held, Hold, held)
pub fn all (n : Int) : Int = match held n { Hold t k ↦ add_int (worth t) k }\n";
    let sources: &[Source] = &[
        ("K", TOKENS, &["make", "worth"]),
        ("L", middle, &["held"]),
        ("U", last, &["all"]),
    ];
    let program = "import U (all)\n\nfn answer (n : Int) : Int = all n\n";
    same(sources, &[], &[], program, "6\n88\n");
}

const KIND: (&str, &str) = (
    "Some/Kind",
    "export One, Two\npub data Kind = One Int | Two Int\n",
);

/// The type of a catalog module stands between two functions of the first library, in the
/// body of the second one alone. No export of the second has it in its type, and the
/// program has it from the first.
#[test]
fn a_type_of_a_module_behind_the_functions_of_a_library_stays_one() {
    let first = "import Some.Kind (Kind, One, Two)
pub fn make (n : Int) : Kind = match leq_int n (5 : Int) { True ↦ One n; False ↦ Two n }
pub fn good (k : Kind) : Int = match k { One n ↦ n; Two n ↦ mul_int n (10 : Int) }\n";
    let passes = "import L (make, good)\npub fn f (n : Int) : Int = good (make n)\n";
    let matches = "import L (make, good)\nimport Some.Kind (Kind, One, Two)
fn turned (k : Kind) : Kind = match k { One n ↦ Two n; Two n ↦ One n }
pub fn f (n : Int) : Int = good (turned (make n))\n";
    let alone = "import U (f)\n\nfn answer (n : Int) : Int = f n\n";
    let imports = "import Some.Kind (Kind, One, Two)\nimport U (f)
fn count (k : Kind) : Int = match k { One n ↦ n; Two n ↦ n }
fn answer (n : Int) : Int = add_int (f n) (count (Two n))\n";
    for (text, program, own, expected) in [
        (matches, alone, &[][..], "30\n8\n"),
        (matches, imports, &[KIND][..], "33\n16\n"),
        (passes, alone, &[][..], "3\n80\n"),
        (passes, imports, &[KIND][..], "6\n88\n"),
    ] {
        let sources: &[Source] = &[("L", first, &["make", "good"]), ("U", text, &["f"])];
        same(sources, &[KIND], own, program, expected);
    }
}

/// Two libraries that do not need each other may stand in another order than the builder of
/// a third one gave them. The other one then brings the module's type.
#[test]
fn two_libraries_that_do_not_need_each_other_stand_in_any_order() {
    let make = "import Some.Kind (Kind, One, Two)
pub fn make (n : Int) : Kind = match leq_int n (5 : Int) { True ↦ One n; False ↦ Two n }\n";
    let good = "import Some.Kind (Kind, One, Two)
pub fn good (k : Kind) : Int = match k { One n ↦ n; Two n ↦ mul_int n (10 : Int) }\n";
    let text = "import K (make)\nimport L (good)
pub fn f (n : Int) : Int = add_int (good (make n)) (good (make (7 : Int)))\n";
    let first = Library::new("K", make, &["make"], &[KIND]);
    let second = Library::new("L", good, &["good"], &[KIND]);
    let pins = [first.pinned(), second.pinned()];
    let third = Library::on(Folder::new(&[]), "U", text, &["f"], &pins);
    let program = "import U (f)\n\nfn answer (n : Int) : Int = f n\n";
    for order in [[&first, &second, &third], [&second, &first, &third]] {
        let pins = order.map(Library::pinned);
        answers(&Folder::new(&[]), program, &pins, "73\n150\n");
    }
}

/// A module of the catalog imports the first library, so the program loads it after that
/// one. The second library is built from the module, and its type holds the library's.
#[test]
fn a_module_on_a_library_is_shared_with_a_library_on_both() {
    let module = "import L (Token, make)
export MkBox
pub data Box = MkBox Token Int
pub fn boxed (n : Int) : Box = MkBox (make n) n\n";
    let second = "import L (Token, Mint, Burn)
import Some.Box (Box, MkBox)
pub fn weigh (b : Box) : Int = match b { MkBox t k ↦
  match t { Mint n ↦ add_int n k; Burn n ↦ mul_int n k } }\n";
    let program = "import Some.Box (boxed)
import U (weigh)

fn answer (n : Int) : Int = weigh (boxed n)
";
    let modules = [("Some/Box", module)];
    let sources: &[Source] = &[("L", TOKENS, &["make"]), ("U", second, &["weigh"])];
    same(sources, &modules, &modules, program, "6\n64\n");
}

/// The command loads such a library in a way of its own.
#[test]
fn a_library_that_is_a_module_of_the_catalog_uses_another_one() {
    let first = Library::new("L", PLAN, &["plan"], &[]);
    let folder = Folder::new(&[("Some/Two", TWO)]);
    let (companion, hash) = first.pinned();
    let paths = ["catalog/packages/Some/Two.ken", "lib"].map(|name| folder.path(name));
    let mut command = folder.ken();
    command.arg("--import-library").arg(companion).arg(hash);
    let built = command
        .args(["--library", "two"])
        .args(paths)
        .output()
        .unwrap();
    assert!(built.status.success(), "{built:?}");
    let lines = String::from_utf8(built.stdout).unwrap();
    let hash = lines.lines().last().unwrap();
    let hash = hash.strip_prefix("companion_hash ").unwrap().to_string();
    let second = (folder.path("lib/Some.Two.kenlib"), hash);
    let program = "import Some.Two (two)\n\nfn answer (n : Int) : Int = two n\n";
    answers(
        &Folder::new(&[]),
        program,
        &[first.pinned(), second],
        "15\n35\n",
    );
}

/// The names of the fields stand in the companion of the library that declares the record.
#[test]
fn a_field_of_the_first_librarys_record_is_read_by_its_name() {
    let first = "pub record Point { x : Int, y : Int }
pub fn point (n : Int) : Point = { x = n, y = (2 : Int) }\n";
    let second = "import L (Point, point)
pub fn moved (n : Int) : Point = let p = point n in { p | y = (7 : Int) }
pub fn differ (p : Point) : Int = sub_int p.x p.y\n";
    let sources: &[Source] = &[
        ("L", first, &["point"]),
        ("U", second, &["moved", "differ"]),
    ];
    let program = "import U (moved, differ)
import L (point)

fn answer (n : Int) : Int = add_int (mul_int (moved n).y (100 : Int))
  (add_int (mul_int (point n).x (10 : Int)) (differ (moved n)))
";
    let (_, built) = same(sources, &[], &[], program, "726\n781\n");
    assert_eq!(built[0].companion().records.len(), 1);
    assert!(built[1].companion().records.is_empty());
}

/// An export that acts has no native name. The program compiles it in both places.
#[test]
fn a_library_calls_a_function_that_writes() {
    let head = "import Capability.Process.Exit (host_bind, host_console, host_pure)
import Capability.Console.Text (write)\n";
    let first = format!(
        "{head}pub proc say (a : Auth) (n : Int) : HostIO a Int visits [Console] =
  host_bind a (Result IOError Unit) Int
    (host_console a (Result IOError Unit) (write ConsoleStream.Stdout (bytes_encode \"said\\n\")))
    (λ_. host_pure a Int (add_int n (1 : Int)))\n"
    );
    let second = "import Capability.Process.Exit (host_bind)\nimport L (say)
pub proc twice (a : Auth) (n : Int) : HostIO a Int visits [Console] =
  host_bind a Int Int (say a n) (say a)\n";
    let program = "import U (twice)

proc main (_input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess Int ExitCode (twice FullAccess (40 : Int))
    (λn. host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw n)))
";
    let sources: &[Source] = &[("L", &first, &["say"]), ("U", second, &["twice"])];
    let built = chain(sources, &[]);
    let pins = built.iter().map(Library::pinned).collect::<Vec<_>>();
    let single = Folder::new(&[("L", &first), ("U", second)]);
    for (folder, libraries) in [(Folder::new(&[]), &pins[..]), (single, &[])] {
        let output = folder.build(program, libraries);
        assert!(output.status.success(), "{output:?}");
        let run = folder.run(&[]);
        assert_eq!(
            (&run.stdout[..], run.status.code()),
            (&b"said\nsaid\n"[..], Some(42))
        );
    }
}

/// The second library passes the first one's function on, and gives it one of its two
/// arguments.
#[test]
fn a_library_passes_the_function_of_another_one_on() {
    let first = format!("{PLAN}pub fn times (a : Int) (b : Int) : Int = mul_int a b\n");
    let second = "import L (plan, times)
fn map (f : Int → Int) (xs : List Int) : List Int = match xs {
  Nil ↦ Nil Int; Cons x rest ↦ Cons Int (f x) (map f rest) }
fn total (xs : List Int) : Int = match xs {
  Nil ↦ (0 : Int);
  Cons x rest ↦ add_int x (total rest)
}
pub fn sum (n : Int) : Int =
  total (map plan (map (times n) (Cons Int n (Cons Int (2 : Int) (Nil Int)))))\n";
    let sources: &[Source] = &[("L", &first, &["plan", "times"]), ("U", second, &["sum"])];
    let program = "import U (sum)\n\nfn answer (n : Int) : Int = sum n\n";
    same(sources, &[], &[], program, "32\n162\n");
}

/// A proof is checked again and never run.
#[test]
fn a_theorem_uses_one_of_the_first_library() {
    let first = "pub fn plan (n : Int) : Int = n
theorem kept (n : Int) : Equal Int (plan n) n = Refl
pub fn given (n : Int) (_same : Equal Int (plan n) n) : Int = add_int n (1 : Int)
pub fn sure (n : Int) : Int = given n (kept n)
pub data Known (n : Int) : Type where { Know : Equal Int (plan n) n → Known n }
export Know
pub fn known (n : Int) : Known n = Know n (kept n)\n";
    let second = "import L (plan, Known, Know, known, sure)
theorem again (n : Int) : Equal Int (plan n) n = match known n { Know same ↦ same }
fn needs (n : Int) (_same : Equal Int (plan n) n) : Int = sure n
pub fn f (n : Int) : Int = needs n (again n)\n";
    let sources: &[Source] = &[
        ("L", first, &["plan", "known", "sure"]),
        ("U", second, &["f"]),
    ];
    let program = "import U (f)\n\nfn answer (n : Int) : Int = f n\n";
    same(sources, &[], &[], program, "4\n9\n");
}

const CALLS_TWO: &str = "import U (two)\n\nfn answer (n : Int) : Int = two n\n";

const PREMISE: &str = "pub fn small (n : Int) (x : Int) : Int
  requires Equal Bool (leq_int n x) True
  = n
";

/// Section 2.2, the kind `requires`. The second library proves the premise of the first in a
/// branch, and by a premise of its own, which the program leaves open as from source.
#[test]
fn a_library_calls_a_function_with_a_premise_of_another_one() {
    let calls = "import L (small)
pub fn proved (n : Int) : Int = match leq_int n 5 { True ↦ small n 5; False ↦ 0 }
pub fn asks (n : Int) : Int
  requires Equal Bool (leq_int n 9) True
  = small n 9
";
    let sources: &[Source] = &[
        ("L", PREMISE, &["small"]),
        ("U", calls, &["proved", "asks"]),
    ];
    let program = "import U (proved, asks)\n
fn answer (n : Int) : Int = add_int (mul_int (proved n) (100 : Int)) (asks n)\n";
    let (folder, built) = same(sources, &[], &[], program, "303\n8\n");
    let pins = built.iter().map(Library::pinned).collect::<Vec<_>>();
    let linked = folder.build(program, &pins);
    let source = Folder::new(&[("L", PREMISE), ("U", calls)]).build(program, &[]);
    for output in [linked, source] {
        assert_eq!(open(&output), 1, "{output:?}");
    }
}

/// Step 3 of section 6: a proof that the second library does not have is an assumption
/// which no program accepts. The control gives the proof.
#[test]
fn a_premise_that_a_library_leaves_open_stops_its_program() {
    let first = Library::new("L", PREMISE, &["small"], &[]);
    let program = "import U (f)\n\nfn answer (n : Int) : Int = f n\n";
    let build = |text: &str| {
        let of_first = [first.pinned()];
        let output = Library::attempt(&Folder::new(&[]), "U", text, &["f"], &of_first);
        let library = Library::on(Folder::new(&[]), "U", text, &["f"], &of_first);
        (open(&output), library)
    };
    let (left, second) = build("import L (small)\npub fn f (n : Int) : Int = small n 7\n");
    assert_eq!(left, 1);
    let pins = [first.pinned(), second.pinned()];
    has(
        &refusal(program, &pins),
        &["U::f rests on", "which nobody proved"],
    );
    let proves = "import L (small)
pub fn f (n : Int) : Int = match leq_int n 7 { True ↦ small n 7; False ↦ 0 }\n";
    let (left, second) = build(proves);
    assert_eq!(left, 0);
    let pins = [first.pinned(), second.pinned()];
    answers(&Folder::new(&[]), program, &pins, "3\n0\n");
}

/// How many obligations a build leaves open.
fn open(output: &Output) -> usize {
    let text = String::from_utf8_lossy(&output.stderr);
    let lines = text.lines();
    lines.filter(|line| line.starts_with("unknown ")).count()
}

/// AC-3. Step 2 of section 6: the program has the very build of each library with which
/// another one was built, and has named it before.
#[test]
fn a_program_without_the_library_of_a_library_is_refused() {
    let built = chain(&[("L", PLAN, &["plan"]), ("U", TWO, &["two"])], &[]);
    let [first, second] = &built[..] else {
        panic!("two libraries");
    };
    let more = PLAN.replace("(1 : Int)", "(2 : Int)");
    let other = Library::new("L", &more, &["plan"], &[]);

    let error = refusal(CALLS_TWO, &[other.pinned(), second.pinned()]);
    let reason = format!(
        "U was built with the library L of companion_hash {}; this build has the one of {}",
        first.hash, other.hash
    );
    has(&error, &["E0093", "U.kenlib: companion mismatch", &reason]);

    // Each of two libraries is right alone, and they do not go together.
    let text = "import L (plan)\npub fn three (n : Int) : Int = plan (plan (plan n))\n";
    let third = Library::on(Folder::new(&[]), "V", text, &["three"], &[other.pinned()]);
    let error = refusal(
        CALLS_TWO,
        &[first.pinned(), second.pinned(), third.pinned()],
    );
    has(
        &error,
        &[
            "V.kenlib: companion mismatch",
            "V was built with the library L of companion_hash",
        ],
    );

    let error = refusal(CALLS_TWO, &[second.pinned()]);
    let reason = format!(
        "U was built with the library L, companion_hash {}; name it before U",
        first.hash
    );
    has(
        &error,
        &["a library that it was built with is missing", &reason],
    );
    let error = refusal(CALLS_TWO, &[second.pinned(), first.pinned()]);
    has(
        &error,
        &[
            "libraries named in another order than they need",
            "name the library L before U",
        ],
    );
}

/// The entry of the kind `library`, by the text of section 2.2 alone.
fn entry(companion: &Companion) -> usize {
    let mut entries = companion.declarations.iter();
    entries.position(|entry| entry.kind == "library").unwrap()
}

/// Each companion has its own hash as the pin.
#[test]
fn a_companion_that_says_something_else_of_its_libraries_is_refused() {
    let mut built = chain(&[("L", PLAN, &["plan"]), ("U", TWO, &["two"])], &[]);
    let mut second = built.pop().unwrap();
    let first = built.pop().unwrap();
    let whole = second.companion();
    let listed = &whole.declarations[entry(&whole)];
    let mut key = Vec::new();
    ["symbol", "dep"].map(|word| put(&mut key, word));
    key.extend(1u64.to_be_bytes());
    put(&mut key, "L");
    assert_eq!(listed.symbol, key);
    assert_eq!(hexadecimal(&listed.content), first.hash);

    let mut refused = |change: &dyn Fn(&mut Companion), parts: &[&str]| {
        let mut changed = whole.clone();
        change(&mut changed);
        second.rewrite(&changed);
        let error = refusal(CALLS_TWO, &[first.pinned(), second.pinned()]);
        has(&error, &["E0093", "U.kenlib"]);
        has(&error, parts);
    };
    refused(
        &|companion| drop(companion.declarations.remove(entry(companion))),
        &[
            "saved export refused",
            "two: it holds plan of the library L, with which the companion does not say that it \
             was built",
        ],
    );
    refused(
        &|companion| {
            let at = entry(companion);
            companion.declarations[at].content.pop();
        },
        &["invalid companion", "does not have 32 octets"],
    );
    refused(
        &|companion| {
            let at = entry(companion);
            *companion.declarations[at].symbol.last_mut().unwrap() = b'U';
        },
        &["invalid companion", "it names itself"],
    );
    refused(
        &|companion| {
            let at = entry(companion);
            companion.declarations[at].kind = "module".to_string();
            companion.declarations[at].content = key[key.len() - 9..].to_vec();
        },
        &["invalid companion", "has no entry of this kind"],
    );

    // Built with another `plan`, but it says that it was this one.
    let more = PLAN.replace("(1 : Int)", "(2 : Int)");
    let other = Library::new("L", &more, &["plan"], &[]);
    let mut wrong = Library::on(Folder::new(&[]), "U", TWO, &["two"], &[other.pinned()]);
    let mut companion = wrong.companion();
    let at = entry(&companion);
    companion.declarations[at].content = listed.content.clone();
    wrong.rewrite(&companion);
    let error = refusal(CALLS_TWO, &[first.pinned(), wrong.pinned()]);
    has(
        &error,
        &[
            "saved export refused",
            "two: the library was built with another plan than the library L has",
        ],
    );
}

/// AC-4. The program names the first library in its request and not in its source.
#[test]
fn the_trust_report_has_what_the_library_of_a_library_assumes() {
    let sources: &[Source] = &[("L", PLAN, &["plan"]), ("U", TWO, &["two"])];
    let built = chain(sources, &[]);
    let pins = built.iter().map(Library::pinned).collect::<Vec<_>>();
    let folder = Folder::new(&[]);
    answers(&folder, CALLS_TWO, &pins, "15\n35\n");
    let report = std::fs::read_to_string(folder.path("out/library-trust.txt")).unwrap();
    let mut lines = report.lines();
    let of_plan = lines.by_ref().find(|line| line.contains("plan"));
    let admitted = "admitted again by this kernel with its closure";
    assert!(
        of_plan.is_some_and(|line| line.ends_with(admitted)),
        "{report}"
    );
    let assumes = lines.next().unwrap();
    assert!(
        assumes.trim().starts_with("assumes decl:prelude::"),
        "{report}"
    );
    let built_with = format!(
        "  U: built with the library L, companion_hash {}",
        built[0].hash
    );
    let (facts, _) = report.split_once("tested native behavior\n").unwrap();
    assert!(facts.lines().any(|line| line == built_with), "{report}");
}

/// What the builder says, and what it does not build.
#[test]
fn the_builder_names_the_libraries_that_a_program_needs() {
    let first = Library::new("L", PLAN, &["plan"], &[]);
    let folder = Folder::new(&[]);
    let attempt = |module: &str, text: &str, exports: &[&str]| {
        let output = Library::attempt(&folder, module, text, exports, &[first.pinned()]);
        (
            output.status.code(),
            String::from_utf8(output.stderr).unwrap(),
        )
    };
    let (code, notes) = attempt("U", TWO, &["two"]);
    assert_eq!(code, Some(0), "{notes}");
    has(
        &notes,
        &["note: a program that uses U must name the library L before it"],
    );
    let (code, error) = attempt("U", &format!("{TWO}export L (plan)\n"), &["two", "plan"]);
    assert_eq!(code, Some(1), "{error}");
    let reason =
        "library export plan: the library L declares it, from which a program can import it";
    has(&error, &["E0092", reason]);
    let (code, error) = attempt("L", "pub fn f (n : Int) : Int = n\n", &["f"]);
    assert_eq!(code, Some(1), "{error}");
    has(
        &error,
        &[
            "E0092",
            "a library of this name is among those that it is built with",
        ],
    );
}
