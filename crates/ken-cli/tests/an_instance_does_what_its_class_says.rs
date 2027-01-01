//! LANG-EFFECT-ROW-AN-INSTANCE-HEAD-HIDES-ITS-EFFECT: an instance that does more than its
//! class writes is refused, also where the head of the instance names the effect.
//!
//! **Source.** `spec/30-surface/33-declarations.md` section 5.2, the paragraph "An instance
//! may not do more than its class says"; Architect `evt_3agrmpg2frsz9`.
//!
//! **Promise classes.** Durable invariants. The text of the refusal is a normative
//! compatibility vector: the ruling gives it.
//!
//! **MEASURED:** what `ken check` says to an instance for each kind of head, with a value that
//! acts and with one that does not; and what programs write under `ken run` whose class writes
//! the effect, for each place that the class value can come from. **CLAIMED:** whoever reads a
//! class value sees in the class what the read may do. **GAP:** the listed heads and places; a
//! head with two parameters is not among them.

#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::{Command, Output};

const IMPORTS: &str = "import Capability.Console.Text (print_line)
import Capability.Process.Exit (host_bind, host_console, host_pure)
";

/// What the rows share. `D`, `R` and `Box` can hold an action.
const SHARED: &str = "pub def Act = HostIO ReadOnly Unit
pub def Deed = Int →[Console] HostIO ReadOnly Unit
pub def Calm = Int → HostIO ReadOnly Unit
pub proc say (t : String) : Act visits [Console] = host_console ReadOnly Unit (print_line t)
pub proc acts (n : Int) : Act visits [Console] = say \"class\"
pub fn rests (n : Int) : Act = host_pure ReadOnly Unit MkUnit
pub data D = MkD (Int →[Console] HostIO ReadOnly Unit)
pub data Box a = MkBox a
pub record R { f : Int →[Console] HostIO ReadOnly Unit , z : Int }
pub class Runs a { act : a ; rz : Int }
pub class Joins a { op : a → a → a ; sz : Int }
pub class Works b { deed : Int →[Console] b ; wz : Int }
instance Works (HostIO ReadOnly Unit) { deed = acts ; wz = 1 }
";

/// A program that runs `h 1`.
fn program(shared: &str, own: &str) -> String {
    format!(
        "program capabilities FS ReadOnly
{IMPORTS}{shared}{own}
proc main (input : ProcessInput) (_caps : ProgramCaps ReadOnly) :
    HostIO ReadOnly ExitCode visits [FS, Console] =
  host_bind ReadOnly Unit ExitCode (h 1) (λ_. host_pure ReadOnly ExitCode (ExitCode.Failure (int_to_uint8_raw 7)))
"
    )
}

const QUIET: &str = "proc h (n : Int) : Act visits [Console] = say \"two\"\n";

fn ken(subcommand: &str, file: &Path, cache: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg(subcommand)
        .arg(file)
        .env("KEN_MODULE_CACHE", cache)
        .output()
        .unwrap()
}

/// `subcommand` for a program of one file.
fn alone(subcommand: &str, own: &str) -> Output {
    // Under the workspace, so that the program finds `catalog/packages` above it.
    let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let file = folder.path().join("program.ken");
    std::fs::write(&file, program(SHARED, own)).unwrap();
    ken(subcommand, &file, "off")
}

#[track_caller]
fn refuses(output: &Output, what: &str, reasons: &[&str]) {
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success()
            && error.contains("error[E0038]")
            && reasons.iter().all(|reason| error.contains(reason)),
        "{what}: {output:?}"
    );
}

/// The program writes `lines` and ends with 7.
#[track_caller]
fn writes(output: &Output, what: &str, lines: &[&str]) {
    let written = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.code() == Some(7) && output.stderr.is_empty(),
        "{what}: {output:?}"
    );
    assert_eq!(written.lines().collect::<Vec<_>>(), lines, "{what}");
}

/// The start of the refusal and its end.
const MORE: [&str; 2] = [
    "the instance does more than the type of class field `Runs.act` says: EffectEscapes in 'Runs.act': Console",
    ". Write the effect in the class, as in `act : Int →[Console] b`; an effect in the head of the instance does not count (33 §5.2)\"",
];

/// Each head with the value of its instance, in which `V` is a function that acts or rests.
const HEADS: [(&str, &str); 7] = [
    ("(Int →[Console] HostIO ReadOnly Unit)", "V"),
    ("Deed", "V"),
    ("(Int → HostIO ReadOnly Unit)", "V"),
    ("D", "MkD V"),
    ("R", "{ f = V, z = 1 }"),
    (
        "(Box (Int →[Console] HostIO ReadOnly Unit))",
        "MkBox Calm V",
    ),
    ("(List D)", "Cons D (MkD V) (Nil D)"),
];

fn instance(head: &str, value: &str, function: &str) -> String {
    let value = value.replace('V', function);
    format!("instance Runs {head} {{ act = {value} ; rz = 1 }}\n{QUIET}")
}

/// AC-1. The class says `act : a` only.
#[test]
fn an_effect_in_the_head_of_an_instance_does_not_count() {
    for (head, value) in HEADS {
        refuses(&alone("check", &instance(head, value, "acts")), head, &MORE);
    }
}

/// The same instances with a function that does nothing.
#[test]
fn a_head_may_name_an_effect_that_the_instance_does_not_have() {
    for (head, value) in HEADS {
        let output = alone("run", &instance(head, value, "rests"));
        writes(&output, head, &["two"]);
    }
}

/// Where a class value comes from: what stands before `h`, its constraint and its body.
const READS: [(&str, &str, &str); 6] = [
    ("", "where Works Act", "let u = d.deed 1 in say \"two\""),
    (
        "",
        "where Works (HostIO ReadOnly Unit)",
        "let u = d.deed 1 in say \"two\"",
    ),
    (
        "",
        "where Works Act",
        "match d { (g, _) ↦ let u = g 1 in say \"two\" }",
    ),
    (
        "fn mk (n : Int) : Works Act where Works Act = d\n",
        "",
        "let u = (mk 1).deed 1 in say \"two\"",
    ),
    (
        "record Kept { s : Works Act , y : Int }
fn mk (n : Int) : Kept where Works Act = { s = d, y = 1 }\n",
        "",
        "let u = ((mk 1).s).deed 1 in say \"two\"",
    ),
    (
        "",
        "",
        "let u = (Works_instance_HostIO).deed 1 in say \"two\"",
    ),
];

/// AC-2. The class writes the effect, and every read performs it.
#[test]
fn an_effect_that_the_class_writes_is_seen_by_every_read() {
    for (before, constraint, body) in READS {
        let own =
            format!("{before}proc h (n : Int) : Act {constraint} visits [Console] = {body}\n");
        writes(&alone("run", &own), &own, &["class", "two"]);
    }
}

const PURE: &str = "fn h (n : Int) : Act where Works Act = d.deed 1\n";

/// AC-2. A function that performs it without saying so.
#[test]
fn a_pure_function_may_not_perform_what_the_class_writes() {
    refuses(
        &alone("check", PURE),
        PURE,
        &["EffectEscapes in 'h': Console"],
    );
    let says = PURE
        .replace("fn h", "proc h")
        .replace("Act =", "Act visits [Console] =");
    writes(&alone("run", &says), &says, &["class"]);
}

/// AC-3. What comes in through the arguments of a field is paid for by who gives them.
#[test]
fn an_instance_may_join_two_actions_into_one() {
    const JOINED: &str = "λn. host_bind ReadOnly Unit Unit (F n) (λ_. G n)";
    let joined = |f: &str, g: &str| JOINED.replace('F', f).replace('G', g);
    for (head, op, body) in [
        (
            "D",
            format!(
                "λa. λb. match a {{ MkD f ↦ match b {{ MkD g ↦ MkD ({}) }} }}",
                joined("f", "g")
            ),
            "match d.op (MkD acts) (MkD acts) { MkD f ↦ let u = f 1 in say \"two\" }",
        ),
        (
            "R",
            format!("λa. λb. {{ f = {}, z = 1 }}", joined("a.f", "b.f")),
            "let u = (d.op ({ f = acts, z = 1 } : R) ({ f = acts, z = 1 } : R)).f 1 in say \"two\"",
        ),
        (
            "Deed",
            format!("λf. λg. {}", joined("f", "g")),
            "host_bind ReadOnly Unit Unit (d.op acts acts 1) (λ_. say \"two\")",
        ),
    ] {
        let own = format!(
            "instance Joins {head} {{ op = {op} ; sz = 1 }}
proc h (n : Int) : Act where Joins {head} visits [Console] = {body}\n"
        );
        writes(&alone("run", &own), &own, &["class", "class", "two"]);
    }
}

/// AC-5. The classes stand in a module, which is read from its source, saved, and loaded.
#[test]
fn a_saved_class_says_the_same() {
    let folder = tempfile::tempdir().unwrap();
    let packages = folder.path().join("catalog/packages");
    let real = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    for module in ["Capability/Process/Exit", "Capability/Console/Text"] {
        let copy = packages.join(format!("{module}.ken.md"));
        std::fs::create_dir_all(copy.parent().unwrap()).unwrap();
        std::fs::copy(real.join(format!("{module}.ken.md")), copy).unwrap();
    }
    std::fs::write(packages.join("Shared.ken"), format!("{IMPORTS}{SHARED}")).unwrap();
    let (file, cache) = (
        folder.path().join("program.ken"),
        folder.path().join("cache"),
    );
    let (before, constraint, body) = READS[0];
    let reads = format!("{before}proc h (n : Int) : Act {constraint} visits [Console] = {body}\n");
    // The type is the program's own: an instance stands with its class or with its type.
    let own = format!(
        "data Own = MkOwn (Int →[Console] HostIO ReadOnly Unit)\n{}",
        instance("Own", "MkOwn V", "acts")
    );
    let whole = |own: &str| {
        program("import Shared (Act, Runs, Works, acts, say)\n", own)
            .replace("program capabilities", "program admits Shared capabilities")
    };
    let start = MORE[0].replace("Runs.act", "Shared.Runs.act");
    let more = [start.as_str(), MORE[1]];
    for cache in ["off", cache.to_str().unwrap(), cache.to_str().unwrap()] {
        std::fs::write(&file, whole(&own)).unwrap();
        refuses(&ken("check", &file, cache), cache, &more);
        std::fs::write(&file, whole(&reads)).unwrap();
        writes(&ken("run", &file, cache), cache, &["class", "two"]);
    }
    assert!(cache.exists(), "nothing was saved");
}
