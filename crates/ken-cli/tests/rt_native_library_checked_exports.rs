//! LANG-NATIVE-LIBRARY-GENERIC-AND-HIGHER-ORDER-EXPORTS: a compiled library exports
//! functions with a type parameter, functions that take a function, constants and
//! theorems. A program compiles these itself, from the checked bodies in the library's
//! saved exports.
//!
//! **Source.** `spec/40-runtime/49-library-artifact-contract.md` sections 2.2, 2.3, 4.1, 6
//! and 7, and the Architect's ruling `evt_76dsgfq2q9f9b`.
//!
//! **Promise classes.** That a program answers the same with a library and with the
//! library's source, that an export whose values can cross is taken from the archive and
//! from nowhere else, and that a table which breaks a rule of section 6 is refused before
//! anything is linked, are durable invariants. The octets of the second table are a
//! normative compatibility vector, which the support module writes from the text of
//! section 2.2 alone.
//!
//! **MEASURED:** standard output of the linked program and of the build from source; the
//! same with another adapter in the archive's place; the tables of a companion; the lines
//! of the builder and of the trust report. **CLAIMED:** an export without a native name
//! means in the program what it means in its source. **GAP:** the listed programs.
//! The refusals of the builder are rows of `rt_native_library_emit`.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

#[path = "support/native_library.rs"]
mod native_library;

use native_library::*;
use sha2::{Digest, Sha256};

const GENERIC: &str = "pub fn second (a : Type) (n : Int) (x : a) (y : a) : a = y
pub fn count (a : Type) (xs : List a) : Int =
  match xs { Nil ↦ (0 : Int); Cons _ rest ↦ add_int 1 (count a rest) }
pub fn twice (f : Int → Int) (n : Int) : Int = f (f n)
pub fn inc (n : Int) : Int = add_int n (1 : Int)
pub fn over (a : Type) (f : a → Int) (x : a) : Int = inc (f x)
";

const PLACE: &str = "fn place (left : Int) (a : Int) : Int = add_int (mul_int left (10 : Int)) a\n";

fn symbol(components: &[&str]) -> Vec<u8> {
    let mut out = Vec::new();
    ["symbol", "decl"].map(|part| put(&mut out, part));
    out.extend((components.len() as u64).to_be_bytes());
    components.iter().for_each(|part| put(&mut out, part));
    out
}

/// AC-1. Each function at `Int` above `2^63`, at a text and at a record of the program,
/// and `second` at a function type, where no compiled body for all types could stand.
#[test]
fn a_program_uses_generic_and_higher_order_exports() {
    let program = format!(
        "import L

record Mine {{ m : Int, s : String }}
fn mine (n : Int) : Mine = {{ m = n, s = \"z\" }}
fn size (s : String) : Int = bytes_length (bytes_encode s)
fn kept (n : Int) : Int = let k : Int = add_int n (4 : Int) in L.twice (λx. add_int x k) n
{PLACE}fn answer (n : Int) : Int = add_int (mul_int (kept n) (10000000 : Int))
  (place (place (place (place (place (place
  (sub_int (L.second Int n (1 : Int) n) (sub_int n (6 : Int)))
  (size (L.second String n \"a\" \"bcd\")))
  (L.second Mine n (mine (1 : Int)) (mine (4 : Int))).m)
  (L.count Int (Cons Int n (Nil Int))))
  (L.count String (Cons String \"a\" (Cons String \"b\" (Nil String)))))
  (L.count Mine (Cons Mine (mine n) (Nil Mine))))
  (sub_int (L.second (Int → Int) n (λx. x) (λx. add_int x n) (2 : Int)) n))
"
    );
    both_answer(
        &[("L", GENERIC, &["second", "count", "twice"])],
        &[],
        &program,
        &[(
            &["5", "9223372036854775808"],
            "236341212\n276701161105643274326341212\n",
        )],
    );
}

/// LANG-NATIVE-LIBRARY-EXPORT-TYPE-NAMED-AS-A-FUNCTION. The answer or the whole type is a
/// name for a function type that answers a record or a pair, where the program compiles
/// the export: with a type parameter outside the name, in it, and bound by it; and for a
/// function that takes one.
#[test]
fn a_program_compiles_an_export_whose_type_is_a_name_for_a_function_type() {
    let library = "pub record M { a : Int, b : Int }
pub def Handler = Int → M
pub const To (a : Type) : Type = Int → a
pub const Double : Type 1 = (a : Type) → a → ((_ : a) × a)
pub def Taker = (Int → Int) → M

pub fn hide (n : Int) : M = { a = n, b = (2 : Int) }
pub fn outside (a : Type) (x : a) : Handler = λn. hide n
pub fn beside (a : Type) (x : a) : To ((_ : a) × Int) = λn. (x, n)
pub const double : Double = λa x. (x, x)
pub const taken : Taker = λf. { a = f (3 : Int), b = f (4 : Int) }
";
    let exports = ["outside", "beside", "double", "taken"];
    let program = "import L (outside, beside, double, taken)

record M { b : Int, a : Int }
fn own (n : Int) : M = { b = (6 : Int), a = n }
fn two (left : Int) (right : Int) : Int = add_int (mul_int left (10 : Int)) right
fn more (left : Int) (right : Int) : Int = add_int (mul_int left (100 : Int)) right
fn plus_n (n : Int) (k : Int) : Int = add_int k n
fn answer (n : Int) : Int = more (more (more (more
  (two (own n).a (own n).b)
  (two (outside String \"x\" n).a (outside String \"x\" n).b))
  (two (beside Int n (7 : Int)).1 (beside Int n (7 : Int)).2))
  (two (double Int n).1 (double Int n).2))
  (two (taken (plus_n n)).a (taken (plus_n n)).b)
";
    let rows: &[(&[&str], &str)] = &[(&["5"], "5652575589\n"), (&["1"], "1612171145\n")];
    let (_, built) = both_answer(&[("L", library, &exports)], &[], program, rows);
    let companion = built[0].companion();
    assert!(companion.exports.is_empty());
    assert_eq!(companion.checked.len(), exports.len());
}

/// AC-2 and section 7.1. The plain export stays in the archive, also for a generic one that
/// calls it: with another adapter in its place both answers move.
#[test]
fn a_plain_export_beside_a_generic_one_comes_from_the_archive() {
    let program = "import L (inc, over)

fn answer (n : Int) : Int = add_int (mul_int (inc n) (1000 : Int)) (over Int (λx. x) n)
";
    let (separate, libraries) = both_answer(
        &[("L", GENERIC, &["over", "inc"])],
        &[],
        program,
        &[(&["5"], "6006\n")],
    );
    let companion = libraries[0].companion();
    let checked = companion.checked.iter().map(|export| &export.symbol);
    assert!(checked.eq([&symbol(&["L", "over"])]));
    let [inc] = &companion.exports[..] else {
        panic!("one plain export");
    };
    let (defined, undefined) = symbols(&std::fs::read(object_of(&separate)).unwrap());
    let ours = |names: &[String]| {
        let names = names.iter().filter(|name| name.starts_with("ken_lib_v1_"));
        names.cloned().collect::<Vec<_>>()
    };
    assert_eq!(ours(&undefined), [inc.native_name.clone()]);
    assert!(ours(&defined).is_empty());

    let two_more = "pub fn inc (n : Int) : Int = add_int n (2 : Int)\n";
    let other = Library::new("L", two_more, &["inc"], &[]);
    let its_name = &other.companion().exports[0].native_name;
    let control = linked_with(
        &separate,
        &inc.native_name,
        &format!("uint64_t {its_name}(const void *, const uint64_t *, uint64_t *);"),
        &format!("return {its_name}(services, args, result);"),
        Some(other.archive_path()),
    );
    assert_eq!(run(&control, &["5"]).stdout, b"7007\n");
}

/// The kinds that need nothing of their own: a constant, a theorem in a proof of the
/// program, a proof as an argument, a function on types, a predicate, a data type and a
/// record that hold a function, a pair behind a name with arguments, a type that has no
/// form at the boundary, and an operator with its fixity.
#[test]
fn a_program_uses_every_other_kind_of_export_without_a_native_name() {
    let library = "pub const limit : Int = (9 : Int)
pub const known : List Int = Cons Int (4 : Int) (Nil Int)
pub theorem same (a : Type) (x : a) : Equal a x x = Refl
pub fn sure (a : Type) (x : a) (y : a) (_p : Equal a x y) (n : Int) : Int = n
pub fn wrap (f : Type → Type) (g : (a : Type) → a → f a) (n : Int) : f Int = g Int n
pub fn holds (P : Int → Prop) (n : Int) (_p : P n) : Int = n
pub data Machine a = MkMachine (Int → a → Int) Int
export MkMachine
pub fn drive (a : Type) (m : Machine a) (x : a) : Int = match m { MkMachine step start ↦ step start x }
pub record Ops { op : Int → Int, k : Int }
pub fn apply (o : Ops) : Int = o.op o.k
pub const Two (a : Type) : Type = (_ : a) × a
pub fn left (a : Type) (p : Two a) : a = p.1
pub fn of_float (n : Int) (_x : Float) : Int = n
infixr 5 <->
pub fn <-> (f : Int → Int) (n : Int) : Int = f n
";
    let exports = [
        "limit", "known", "same", "sure", "wrap", "holds", "drive", "apply", "left", "of_float",
        "<->",
    ];
    let program = format!(
        "import L (limit, known, same, sure, wrap, holds, Machine, MkMachine, drive, Ops, apply,
  left, of_float, <->)

fn head (xs : List Int) : Int = match xs {{ Nil ↦ (0 : Int); Cons x _ ↦ x }}
theorem mine (n : Int) : Equal Int n n = same Int n
{PLACE}fn answer (n : Int) : Int =
  place (place (place (place (place (place (place (place (place
  limit
  (head known))
  (sure Int n n (mine n) (3 : Int)))
  (head (wrap List (λa. λx. Cons a x (Nil a)) (2 : Int))))
  (sub_int (holds (λm. Equal Int m m) n Refl) (sub_int n (6 : Int))))
  (drive Int (MkMachine Int (λs. λx. sub_int s (add_int x n)) (add_int n (8 : Int))) (1 : Int)))
  (apply ({{ op = λx. sub_int x n, k = add_int n (5 : Int) }} : Ops)))
  (left Int ((1 : Int), n)))
  (of_float (8 : Int) 1.5))
  ((λx. add_int x (1 : Int)) <-> (λx. mul_int x (2 : Int)) <-> (3 : Int))
"
    );
    let rows: &[(&[&str], &str)] = &[(&["5", "9223372036854775808"], "9432675187\n9432675187\n")];
    let (_, libraries) = both_answer(&[("L", library, &exports)], &[], &program, rows);
    let companion = libraries[0].companion();
    assert_eq!(
        (companion.exports.len(), companion.checked.len()),
        (0, exports.len())
    );
}

/// Two libraries and the program each have a module `Util` of their own: another number,
/// another start of the recursion, and a data type of one name whose constructors stand in
/// another order. Each keeps its own, though the program compiles all three.
#[test]
fn a_helper_module_of_both_sides_stays_that_of_each() {
    let util = |step: &str, constructors: &str| {
        format!(
            "pub fn step (n : Int) : Int = add_int n ({step} : Int)
pub fn each (a : Type) (f : a → Int) (xs : List a) : Int =
  match xs {{ Nil ↦ ({step} : Int); Cons h t ↦ add_int (f h) (each a f t) }}
pub data Mark = {constructors}
export MkA, MkB
pub fn mark (n : Int) : Mark = match leq_int n (3 : Int) {{ True ↦ MkA; False ↦ MkB }}
"
        )
    };
    let text = "import Util (each, step, mark, Mark, MkA, MkB)
pub fn total (a : Type) (f : a → Int) (xs : List a) : Int = step (each a f xs)
pub fn told (a : Type) (_x : a) (n : Int) : Int = match mark n { MkA ↦ (1 : Int); MkB ↦ (2 : Int) }
";
    let exports = ["total", "told"];
    let first = Library::new("L", text, &exports, &[("Util", &util("1", "MkA | MkB"))]);
    let second = Library::new("M", text, &exports, &[("Util", &util("10", "MkB | MkA"))]);
    let program = "import L
import M
import Util (each, step, mark, Mark, MkA, MkB)

fn place (left : Int) (a : Int) : Int = add_int (mul_int left (1000 : Int)) a
fn answer (n : Int) : Int = place (place (place (place (place
  (L.total Int (λx. x) (Cons Int n (Nil Int)))
  (M.total Int (λx. x) (Cons Int n (Nil Int))))
  (step (each Int (λx. x) (Cons Int n (Nil Int)))))
  (L.told Int n n))
  (M.told Int n n))
  (match mark n { MkA ↦ (3 : Int); MkB ↦ (4 : Int) })
";
    let own = Folder::new(&[("Util", &util("100", "MkB | MkA"))]);
    let output = own.build(program, &[first.pinned(), second.pinned()]);
    assert!(output.status.success(), "{output:?}");
    let run = own.run(&["5", "2"]);
    assert_eq!(
        String::from_utf8(run.stdout).unwrap(),
        "7025205002002004\n4022202001001003\n"
    );
}

/// Section 2.3: a record that only an export of the second table reaches has its name and
/// the names of its fields in the program.
#[test]
fn a_record_of_a_generic_export_has_its_names() {
    let library = "pub record Point { x : Int, y : Int }
pub fn pick (a : Type) (f : Point → a) (n : Int) : a = f { x = n, y = (2 : Int) }
";
    let program = "import L (Point, pick)

fn differ (p : Point) : Int = sub_int p.x p.y
fn answer (n : Int) : Int = add_int
  (mul_int (pick Int (λp. differ p) n) (100 : Int)) (differ ({ y = (1 : Int), x = n } : Point))
";
    let rows: &[(&[&str], &str)] = &[(&["7"], "506\n")];
    let (_, libraries) = both_answer(&[("L", library, &["pick"])], &[], program, rows);
    let companion = libraries[0].companion();
    let point = symbol(&["source", "Point"]);
    assert_eq!(companion.types, [("Point".to_string(), point.clone())]);
    let fields = ["x", "y"].map(String::from).to_vec();
    assert_eq!(companion.records, [(point, fields)]);
}

/// Section 7.3 and the lines of the builder: which exports the archive defines, and which
/// ones the program compiles.
#[test]
fn both_builds_say_which_exports_a_program_compiles() {
    let folder = Folder::new(&[]);
    folder.write("L.ken", GENERIC);
    let built = folder
        .ken()
        .args(["--library", "second", "inc", "twice"])
        .args(["L.ken", "lib"].map(|name| folder.path(name)))
        .output()
        .unwrap();
    assert!(built.status.success(), "{built:?}");
    let stderr = String::from_utf8(built.stderr).unwrap();
    let notes = stderr.lines().filter(|line| line.starts_with("note: "));
    assert!(
        notes.eq([
            "note: a program that uses L.twice compiles it: argument 1 is a function",
            "note: a program that uses L.second compiles it: \
             it is polymorphic: argument 1 is a type",
        ]),
        "{stderr}"
    );

    let library = Library::new("L", GENERIC, &["second", "inc", "twice"], &[]);
    let program = "import L (inc)\n\nfn answer (n : Int) : Int = inc n\n";
    let output = folder.build(program, &[library.pinned()]);
    assert!(output.status.success(), "{output:?}");
    let report = std::fs::read_to_string(folder.path("out/library-trust.txt")).unwrap();
    let after = |start: &str, end: &str| {
        let from = report.find(start).expect(start) + start.len();
        let text = &report[from..];
        text[..text.find(end).expect(end)].to_string()
    };
    let checked = after("checked package facts\n", "tested native behavior\n");
    let tested = after("tested native behavior\n", "unavailable\n");
    for (name, is_linked) in [("inc", true), ("twice", false), ("second", false)] {
        let compiled = format!(
            "  decl:L::{name}: admitted again by this kernel with its closure\n    \
             compiled here from its checked body\n"
        );
        assert_eq!(checked.contains(&compiled), !is_linked, "{report}");
        let linked = format!("  decl:L::{name}: linked from the library\n");
        assert_eq!(tested.contains(&linked), is_linked, "{report}");
    }
}

/// Sections 2.2 and 6. Except in the last row every companion is expected by the request
/// and has its own hash, and all else in it is true.
#[test]
fn a_second_table_that_breaks_a_rule_is_refused() {
    let text = "pub fn inc (n : Int) : Int = add_int n (1 : Int)
pub fn zz (a : Type) (n : Int) (_x : a) : Int = n
pub fn aaa (f : Int → Int) (n : Int) : Int = f n
";
    let mut library = Library::new("L", text, &["aaa", "inc", "zz"], &[]);
    let (built, its_hash) = (library.companion(), library.hash.clone());
    // By octets the length of a name is before its letters.
    let [zz, aaa] = &built.checked[..] else {
        panic!("two exports without a native name");
    };
    assert_eq!(
        [&zz.symbol, &aaa.symbol],
        [&symbol(&["L", "zz"]), &symbol(&["L", "aaa"])]
    );
    library.rewrite(&built);
    assert_eq!(library.hash, its_hash);

    // Saved exports of `zz` that are not what a library lists there.
    let folder = Folder::new(&[]);
    let mut saved = |text: &str| {
        folder.write("save.ken", text);
        let octets = saved_export(&folder.path("save.ken"), "zz");
        (Sha256::digest(&octets).to_vec(), octets)
    };
    let gives_a_type = saved("pub fn zz (a : Type) (n : Int) : Type = List a\n");
    let is_plain = saved("pub fn zz (n : Int) : Int = n\n");
    let its_own = std::fs::read(library.path("L.zz.kenexport")).unwrap();

    let inc = &built.exports[0];
    let of_both = CheckedExport {
        symbol: inc.symbol.clone(),
        saved_export_digest: inc.saved_export_digest.clone(),
        fixity: inc.fixity.clone().unwrap(),
    };
    let with_digest = |digest: &[u8]| {
        let digest = digest.to_vec();
        let changed = CheckedExport {
            saved_export_digest: digest,
            ..zz.clone()
        };
        vec![changed, aaa.clone()]
    };
    let shape = "unsupported export shape";
    let refusals: [(&str, Vec<CheckedExport>, &[u8], [&str; 2]); 6] = [
        (
            "by letters",
            vec![aaa.clone(), zz.clone()],
            &its_own,
            ["invalid companion", "not in ascending order"],
        ),
        (
            "an entry twice",
            vec![zz.clone(), zz.clone(), aaa.clone()],
            &its_own,
            ["invalid companion", "not in ascending order"],
        ),
        (
            "an export of both tables",
            vec![zz.clone(), aaa.clone(), of_both],
            &its_own,
            ["invalid companion", "two exports have one name"],
        ),
        (
            "another file",
            with_digest(&is_plain.0),
            &its_own,
            ["saved export refused", "L::zz"],
        ),
        (
            "a plain function",
            with_digest(&is_plain.0),
            &is_plain.1,
            [shape, "it has no native name, and its type crosses"],
        ),
        (
            "a function that gives a type",
            with_digest(&gives_a_type.0),
            &gives_a_type.1,
            [shape, "it does not have the exported type zz"],
        ),
    ];
    for (what, checked, zz_file, parts) in refusals {
        std::fs::write(library.path("L.zz.kenexport"), zz_file).unwrap();
        let mut companion = built.clone();
        companion.checked = checked;
        library.rewrite(&companion);
        eprintln!("{what}");
        refused(&library, &parts);
    }

    std::fs::write(library.path("L.zz.kenexport"), &its_own).unwrap();

    // A generic function among the exports with a native name.
    let mut companion = built.clone();
    let zz = companion.checked.remove(0);
    companion.exports.insert(
        0,
        Export {
            symbol: zz.symbol,
            shape: ["Int", "Int", "Int", "Int"].map(String::from).to_vec(),
            native_name: built.exports[0].native_name.clone(),
            saved_export_digest: zz.saved_export_digest,
            fixity: Some(zz.fixity),
        },
    );
    library.rewrite(&companion);
    refused(
        &library,
        &[shape, "it is polymorphic: argument 1 is a type"],
    );

    // The table is under the hash.
    let mut companion = built.clone();
    companion.checked[0].fixity = ("infixr".to_string(), 3);
    let octets = companion.octets();
    let file = library.companion_path();
    let own = built.octets();
    let changed = [&octets[..octets.len() - 32], &own[own.len() - 32..]].concat();
    std::fs::write(file, changed).unwrap();
    library.hash = its_hash;
    refused(&library, &["invalid companion", "companion_hash"]);
}

/// The stack on which the test below elaborates and saves its function. Measured peak: between
/// 1,488 KiB, where it overflows, and 1,504 KiB, where it passes (unoptimized test build,
/// x86_64). 8 MiB is 5.4 times that. Stated, so that the test does not depend on the stack that
/// the harness or `RUST_MIN_STACK` gives a thread.
const BY_HAND_STACK: usize = 8 * 1024 * 1024;

/// Section 6, step 4. No source gives a function a level parameter, so both files are made
/// by hand, from one function of the kernel: only the list of its level parameters differs.
#[test]
fn a_function_with_a_level_parameter_is_no_export_of_the_second_table() {
    let text = "pub fn inc (n : Int) : Int = add_int n (1 : Int)
pub fn zz (a : Type) (n : Int) (_x : a) : Int = n
";
    let saved = |level_params: Vec<ken_kernel::LevelVar>| {
        let made = move || {
            let mut env = ken_elaborator::ElabEnv::new().unwrap();
            env.elaborate_file("pub fn held (a : Type) (n : Int) (_x : a) : Int = n\n")
                .unwrap();
            let held = env.env.lookup(env.globals["held"]).cloned();
            let Some(ken_kernel::Decl::Transparent { ty, body, .. }) = held else {
                panic!("a function with a body");
            };
            let id = ken_kernel::declare_def(&mut env.env, level_params, ty, body).unwrap();
            env.globals.insert("zz".to_string(), id);
            ken_elaborator::saved_export::write_saved_export(&env, id).unwrap()
        };
        let thread = std::thread::Builder::new().stack_size(BY_HAND_STACK);
        thread.spawn(made).unwrap().join().unwrap()
    };
    let mut library = Library::new("L", text, &["inc", "zz"], &[]);
    let built = library.companion();
    for (level_params, is_admitted) in [(vec![], true), (vec![ken_kernel::LevelVar(0)], false)] {
        let octets = saved(level_params);
        std::fs::write(library.path("L.zz.kenexport"), &octets).unwrap();
        let mut companion = built.clone();
        companion.checked[0].saved_export_digest = Sha256::digest(&octets).to_vec();
        library.rewrite(&companion);
        if is_admitted {
            let program = "import L (inc, zz)\n\nfn answer (n : Int) : Int = zz Int (inc n) n\n";
            let folder = Folder::new(&[]);
            let output = folder.build(program, &[library.pinned()]);
            assert!(output.status.success(), "{output:?}");
            assert_eq!(folder.run(&["5"]).stdout, b"6\n");
        } else {
            refused(&library, &["unsupported export shape", "it is polymorphic"]);
        }
    }
}
