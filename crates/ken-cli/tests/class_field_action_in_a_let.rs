//! LANG-EFFECT-ROW-A-CLASS-HIDES-ITS-EFFECT: a `let` whose value takes an action out of a class
//! value performs it before its body, as it does for a procedure.
//!
//! **Source.** `spec/30-surface/36-effects.md` sections 1.2 and 2.4, and
//! `spec/30-surface/33-declarations.md` section 5.2.
//!
//! **Promise classes.** Durable invariants, except for the one row that says it is a
//! transition sentinel.
//!
//! **MEASURED:** what a program writes under `ken run`, for each form twice: with the action
//! of a class value, and with a procedure that does the same. A few forms natively too.
//! **CLAIMED:** an action is performed where a `let` takes it, whatever it was read from, or
//! the program is refused; it is never left out without a word. **GAP:** the listed forms.

#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::{Command, Output};

const KEN: &str = env!("CARGO_BIN_EXE_ken");

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

const SHARED: &str = "program capabilities FS ReadOnly

import Capability.Console.Text (print_line)
import Capability.Process.Exit (host_bind, host_console, host_pure)

def Act = HostIO ReadOnly Unit
proc say (t : String) : HostIO ReadOnly Unit visits [Console] =
  host_console ReadOnly Unit (print_line t)
proc acts (n : Int) : HostIO ReadOnly Unit visits [Console] = say \"class\"
proc after (u : Unit) : HostIO ReadOnly Unit visits [Console] = say \"after\"
fn rests (n : Int) : HostIO ReadOnly Unit = host_pure ReadOnly Unit MkUnit
fn same (x : HostIO ReadOnly Unit) : HostIO ReadOnly Unit = x
class Says a { proc say_it : Int →[Console] HostIO ReadOnly Unit ; size : Int }
class Bare a { told : Int →[Console] HostIO ReadOnly Unit ; quiet : Int → HostIO ReadOnly Unit }
class Solo a { proc go : Int →[Console] HostIO ReadOnly Unit }
instance Says Bool { say_it = acts ; size = 1 }
instance Bare Bool { told = acts ; quiet = rests }
instance Solo Bool { go = acts }
data May a = Gone | Here a
record Rec { f : Int →[Console] HostIO ReadOnly Unit , z : Int }
";

/// A form: the body of a procedure of `t : Says Bool`, `b : Bare Bool` and `s : Solo Bool`, and
/// the lines that it writes. In the body `T_`, `B_`, `S_` and the other names with `_` stand for
/// actions of these.
struct Form(&'static str, &'static [&'static str]);

const BOTH: &[&str] = &["class", "two"];

/// A program that runs each form, after a line with its number.
fn program(forms: &[Form], more: &str, names: &[(&str, &str)]) -> String {
    let mut text = format!("{SHARED}{more}");
    let mut main = "host_pure ReadOnly ExitCode (ExitCode.Failure (int_to_uint8_raw 7))".to_owned();
    for (at, Form(body, _)) in forms.iter().enumerate().rev() {
        let body = names.iter().fold(body.to_string(), |body, (name, value)| {
            body.replace(name, value)
        });
        text += &format!(
            "proc h{at} (t : Says Bool) (b : Bare Bool) (s : Solo Bool) :
    HostIO ReadOnly Unit visits [Console] =
  {body}
"
        );
        main = format!(
            "host_bind ReadOnly Unit ExitCode (say \"{at}\") (λ_.
  host_bind ReadOnly Unit ExitCode (h{at} Says_instance_Bool Bare_instance_Bool Solo_instance_Bool) (λ_.
  {main}))"
        );
    }
    format!(
        "{text}proc main (input : ProcessInput) (_caps : ProgramCaps ReadOnly) :
    HostIO ReadOnly ExitCode visits [FS, Console] =
  {main}
"
    )
}

/// The actions of the class values, and the same ones of a procedure.
const OF_A_CLASS: &[(&str, &str)] = &[
    ("T_", "t.say_it"),
    ("B_", "b.told"),
    ("S_", "s"),
    ("P_", "t.1"),
    ("NAMED_", "(Says_instance_Bool).say_it"),
    ("SOLO_", "Solo_instance_Bool"),
];
const OF_A_PROCEDURE: &[(&str, &str)] = &[
    ("T_", "acts"),
    ("B_", "acts"),
    ("S_", "acts"),
    ("P_", "acts"),
    ("NAMED_", "acts"),
    ("SOLO_", "acts"),
];

/// A folder under the workspace, so that the program finds `catalog/packages` above it.
fn folder_with(text: &str) -> tempfile::TempDir {
    let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    std::fs::write(folder.path().join("program.ken"), text).unwrap();
    folder
}

fn ken(subcommand: &str, text: &str) -> Output {
    let folder = folder_with(text);
    Command::new(KEN)
        .arg(subcommand)
        .arg(folder.path().join("program.ken"))
        .output()
        .unwrap()
}

/// The lines that `output` has for each form, or what it says instead.
#[track_caller]
fn written(output: &Output, forms: usize) -> Vec<Vec<String>> {
    assert!(
        output.status.code() == Some(7) && output.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout.clone()).unwrap();
    let mut lines = text.lines();
    let mut written = vec![Vec::new(); forms];
    let mut at = None;
    for line in &mut lines {
        match line.parse::<usize>() {
            Ok(number) => at = Some(number),
            Err(_) => written[at.expect("a number comes first")].push(line.to_owned()),
        }
    }
    written
}

#[track_caller]
fn writes_the_same(forms: &[Form], more: &str) {
    let expected: Vec<Vec<String>> = forms
        .iter()
        .map(|Form(_, lines)| lines.iter().map(|line| line.to_string()).collect())
        .collect();
    for (what, names) in [("a procedure", OF_A_PROCEDURE), ("a class", OF_A_CLASS)] {
        let output = ken("run", &program(forms, more, names));
        let written = written(&output, forms.len());
        for (at, Form(body, _)) in forms.iter().enumerate() {
            assert_eq!(written[at], expected[at], "{what}: {body}");
        }
    }
}

const READS: &[Form] = &[
    Form("let u = T_ 1 in say \"two\"", BOTH),
    // A field without a keyword, and a named instance.
    Form("let u = B_ 1 in say \"two\"", BOTH),
    Form("let u = NAMED_ 1 in say \"two\"", BOTH),
    Form("let k = 1 in let u = T_ k in say \"two\"", BOTH),
    Form("let u = T_ 1 in host_pure ReadOnly Unit MkUnit", &["class"]),
    Form(
        "let u = T_ 1 in let v = T_ 2 in say \"two\"",
        &["class", "class", "two"],
    ),
];

#[test]
fn a_let_performs_what_a_field_does() {
    writes_the_same(READS, "");
}

/// The type that is written says what the action answers, or what the value is.
#[test]
fn a_let_with_a_written_type_performs_it_too() {
    writes_the_same(
        &[
            Form("let u : Unit = T_ 1 in say \"two\"", BOTH),
            Form(
                "let g : Int →[Console] HostIO ReadOnly Unit = T_ in let u : Unit = g 1 in say \"two\"",
                BOTH,
            ),
            Form("let m : Int = t.size in let u : Unit = T_ m in say \"two\"", BOTH),
            Form(
                "let v : Unit = (let u : Unit = T_ 1 in T_ 2) in say \"two\"",
                &["class", "class", "two"],
            ),
        ],
        "",
    );
}

#[test]
fn a_let_performs_an_action_that_stands_inside_its_value() {
    writes_the_same(
        &[
            Form("let u = same (T_ 1) in say \"two\"", BOTH),
            Form(
                "let u = (if leq_int t.size 3 then T_ 1 else T_ 2) in say \"two\"",
                BOTH,
            ),
            Form(
                "let u = (match True { True ↦ T_ 1; False ↦ T_ 2 }) in say \"two\"",
                BOTH,
            ),
            // The value is a `let` itself.
            Form(
                "let v = (let u = say \"one\" in T_ 2) in say \"two\"",
                &["one", "class", "two"],
            ),
            Form(
                "let v = (let u = T_ 1 in let w = T_ 2 in say \"one\") in say \"two\"",
                &["class", "class", "one", "two"],
            ),
        ],
        "",
    );
}

/// `s` is a value of a class with one field, and stands for that field. `P_` is a read by
/// position.
#[test]
fn a_let_performs_what_the_value_does_as_its_first_field() {
    writes_the_same(
        &[
            Form("let u = S_ 1 in say \"two\"", BOTH),
            Form("let u = SOLO_ 1 in say \"two\"", BOTH),
            Form("let u = P_ 1 in say \"two\"", BOTH),
            Form(
                "let f : Int → HostIO ReadOnly Unit = S_ in let u = f 1 in say \"two\"",
                BOTH,
            ),
            Form(
                "let f : Int → HostIO ReadOnly Unit = SOLO_ in let u = f 1 in say \"two\"",
                BOTH,
            ),
            Form(
                "let f = (S_ : Int → HostIO ReadOnly Unit) in let u = f 1 in say \"two\"",
                BOTH,
            ),
        ],
        "",
    );
}

#[test]
fn a_name_for_the_field_performs_where_it_is_applied() {
    writes_the_same(
        &[
            Form("let f = T_ in let u = f 1 in say \"two\"", BOTH),
            Form(
                "let f : Int →[Console] HostIO ReadOnly Unit = T_ in let u = f 1 in say \"two\"",
                BOTH,
            ),
            Form(
                "let f : Int → HostIO ReadOnly Unit = λn. T_ n in let u = f 1 in say \"two\"",
                BOTH,
            ),
            Form("let p = (T_, 1) in let u = p.1 1 in say \"two\"", BOTH),
        ],
        "",
    );
}

/// Forms that a procedure has no twin for.
#[track_caller]
fn writes(forms: &[Form], more: &str) {
    let written = written(&ken("run", &program(forms, more, OF_A_CLASS)), forms.len());
    for (at, Form(body, lines)) in forms.iter().enumerate() {
        assert_eq!(written[at], *lines, "{body}");
    }
}

/// The name of a part of a class value acts like the field itself.
#[test]
fn a_name_from_a_pattern_performs_where_it_is_applied() {
    writes(
        &[
            Form("match t { (f, k) ↦ let u = f 1 in say \"two\" }", BOTH),
            Form(
                "match t { { say_it = f } ↦ let u = f 1 in say \"two\" }",
                BOTH,
            ),
            Form(
                "match Here (Says Bool) t { Gone ↦ say \"no\"; Here (f, k) ↦ let u = f 1 in say \"two\" }",
                BOTH,
            ),
            Form(
                "match Here (Says Bool) t { Gone ↦ say \"no\"; Here v ↦ let u = v.say_it 1 in say \"two\" }",
                BOTH,
            ),
            // The other part is a number, which a `let` only holds.
            Form(
                "match t { (f, k) ↦ let m = k in let u = f m in say \"two\" }",
                BOTH,
            ),
        ],
        "",
    );
}

/// The scrutinee is made of the field, so the names for its parts act like the field.
#[test]
fn a_name_from_a_match_on_what_holds_the_field_performs_where_it_is_applied() {
    writes_the_same(
        &[
            Form("match (T_, 1) { (f, k) ↦ let u = f 1 in say \"two\" }", BOTH),
            Form("match (P_, 1) { (f, k) ↦ let u = f 1 in say \"two\" }", BOTH),
            Form(
                "match ((S_ : Int → HostIO ReadOnly Unit), 1) { (f, k) ↦ let u = f 1 in say \"two\" }",
                BOTH,
            ),
            // Inside data, with a name for the whole, and with two patterns in an arm.
            Form(
                "match Here (Int → HostIO ReadOnly Unit) T_ { Gone ↦ say \"no\"; Here f ↦ let u = f 1 in say \"two\" }",
                BOTH,
            ),
            Form(
                "match Here (Int → HostIO ReadOnly Unit) T_ { Gone ↦ say \"no\"; (Here f) as w ↦ let u = f 1 in say \"two\" }",
                BOTH,
            ),
            Form(
                "match Here (Int → HostIO ReadOnly Unit) T_ { Here f | Here f ↦ let u = f 1 in say \"two\"; Gone ↦ say \"no\" }",
                BOTH,
            ),
            // With a number in a pattern, in a record, behind a `let`, and in a second match.
            Form(
                "match (T_, 1) { (f, 1) ↦ let u = f 1 in say \"two\"; (f, k) ↦ say \"no\" }",
                BOTH,
            ),
            Form(
                "match ({ g = T_, y = 1 } : Plain) { { g = f } ↦ let u = f 1 in say \"two\" }",
                BOTH,
            ),
            Form(
                "match (let f = T_ in (f, 1)) { (g, k) ↦ let u = g 1 in say \"two\" }",
                BOTH,
            ),
            Form(
                "match (T_, 1) { (f, k) ↦ match (f, 2) { (g, m) ↦ let u = g 1 in say \"two\" } }",
                BOTH,
            ),
            // The match is the value of a `let`, and the body of a function.
            Form(
                "let v = (match (T_, 1) { (f, k) ↦ let u = f 1 in say \"one\" }) in say \"two\"",
                &["class", "one", "two"],
            ),
            Form(
                "let g : Unit → HostIO ReadOnly Unit = λx. (match (T_, 1) { (f, k) ↦ let u = f 1 in say \"one\" }) in g MkUnit",
                &["class", "one"],
            ),
        ],
        "record Plain { g : Int → HostIO ReadOnly Unit , y : Int }\n",
    );
}

/// A class value stands for its one field, which holds the action itself.
#[test]
fn a_match_on_a_class_value_that_is_its_field_performs_what_it_holds() {
    writes(
        &[
            Form(
                "match Cell_instance_Bool { Gone ↦ say \"no\"; Here f ↦ let u = f 1 in say \"two\" }",
                BOTH,
            ),
            Form(
                "match Cell_instance_Bool { Here f | Here f ↦ let u = f 1 in say \"two\"; Gone ↦ say \"no\" }",
                BOTH,
            ),
        ],
        "def Deed = Int →[Console] HostIO ReadOnly Unit
class Cell a { held : May Deed }
instance Cell Bool { held = Here Deed acts }
",
    );
}

/// The dictionary of a constraint, in a procedure, in the field of another instance and in
/// procedures that call each other.
#[test]
fn a_let_performs_what_the_dictionary_of_a_constraint_does() {
    writes(
        &[
            Form("one_of 1", BOTH),
            Form("(Wraps_instance_May Bool Says_instance_Bool).both 1", BOTH),
            Form("even t (Suc Zero)", &["class", "class", "two"]),
        ],
        "proc one_of (n : Int) : HostIO ReadOnly Unit where Says Bool visits [Console] =
  let u = d.say_it n in say \"two\"
class Wraps a { proc both : Int →[Console] HostIO ReadOnly Unit ; more : Int }
instance Wraps (May a) where Says a { both = λn. let u = d.say_it n in say \"two\" ; more = 1 }
proc even (t : Says Bool) (n : Nat) : HostIO ReadOnly Unit visits [Console] =
  let u = t.say_it 1 in match n { Zero ↦ say \"two\"; Suc m ↦ odd t m }
proc odd (t : Says Bool) (n : Nat) : HostIO ReadOnly Unit visits [Console] =
  let u = t.say_it 1 in match n { Zero ↦ say \"two\"; Suc m ↦ even t m }
",
    );
}

/// What a `let` only holds is not performed: an action of a field whose type writes no effect,
/// and a field that is put in a record. The same holds for an action inside a pair, as for
/// that of a procedure.
#[test]
fn a_let_holds_what_does_not_act_there() {
    writes(
        &[
            Form(
                "let u = b.quiet 1 in host_bind ReadOnly Unit Unit u (λ_. say \"two\")",
                &["two"],
            ),
            Form(
                "let r : Rec = { f = t.say_it, z = 1 } in let u = r.f 1 in say \"two\"",
                BOTH,
            ),
            // The same inside a value that is elaborated twice.
            Form(
                "let v = (let r : Rec = { f = t.say_it, z = 1 } in let u = t.say_it 3 in r.f 1) in say \"two\"",
                &["class", "class", "two"],
            ),
            Form("let p = (t.say_it 1, 3) in say \"two\"", &["two"]),
        ],
        "",
    );
}

/// The same forms natively. SOURCE for the values: what `ken run` writes, which the rows
/// above compare with the text of the program.
#[test]
fn a_native_program_performs_the_same() {
    let text = program(
        &[
            Form("let u = t.say_it 1 in say \"two\"", BOTH),
            Form("let u = same (b.told 1) in say \"two\"", BOTH),
            Form("let u = s 1 in say \"two\"", BOTH),
            Form("match t { (f, k) ↦ let u = f 1 in say \"two\" }", BOTH),
        ],
        "",
        &[],
    );
    let folder = folder_with(&text);
    let path = |name: &str| folder.path().join(name);
    std::fs::write(path("profile.json"), PROFILE).unwrap();
    std::fs::create_dir(path("artifact")).unwrap();
    let built = Command::new(KEN)
        .arg("native-build")
        .args(["program.ken", "artifact", "profile.json"].map(path))
        .output()
        .unwrap();
    assert!(built.status.success(), "{built:?}");
    let executable = String::from_utf8(built.stdout).unwrap();
    let native = Command::new(Path::new(executable.trim())).output().unwrap();
    assert_eq!(written(&native, 4), vec![BOTH.to_vec(); 4]);
}

/// Where the action cannot run before the rest, the program is refused.
#[test]
fn a_let_that_has_no_place_for_the_action_is_refused() {
    let text = format!(
        "{SHARED}proc h (t : Says Bool) : Int → Int visits [Console] = let u = t.say_it 1 in λn. n\n"
    );
    let output = ken("check", &text);
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success() && error.contains("so the action cannot be sequenced (36 §2.4)"),
        "{error}"
    );
}

/// Transition sentinel. Outside a `let`, the elaborator learns only from the finished
/// expression that a field of a class value acts. So a match on the result of the action and
/// a function of it are refused for their types, though a procedure may stand there. Once
/// they ask again as a `let` does, this row moves to the ones that write.
#[test]
fn a_result_that_is_wanted_outside_a_let_is_refused() {
    for body in [
        "match t.say_it 1 { MkUnit ↦ say \"two\" }",
        "after (t.say_it 1)",
        "let u = (match t.say_it 1 { MkUnit ↦ say \"one\" }) in say \"two\"",
        "let u = after (t.say_it 1) in say \"two\"",
    ] {
        let text = program(&[Form(body, &[])], "", OF_A_CLASS);
        let output = ken("check", &text);
        assert!(!output.status.success(), "{body}");
        let twin = text.replace("t.say_it", "acts");
        let output = ken("check", &twin);
        assert!(output.status.success(), "{body}: {output:?}");
    }
}
