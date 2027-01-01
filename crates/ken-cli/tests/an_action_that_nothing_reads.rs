//! LANG-ACTION-BEHIND-A-PLAIN-ARROW-IS-LOST: a `let` that names an action which nothing reads
//! is refused, because the program would go on without the action.
//!
//! **Source.** `spec/30-surface/36-effects.md` section 2.4, the paragraph on the name of an
//! action that is not performed, and section 1.1, the one on a plain arrow.
//!
//! **Promise classes.** Durable invariants.
//!
//! **MEASURED:** what `ken check` says to each form in which a `let` names an unread action,
//! and what each of its twins writes under `ken run`: with the effect on the arrow, with
//! `host_bind`, and with the name read. **CLAIMED:** an action that a `let` names is performed,
//! read, or refused; it is never left out without a word. **GAP:** the listed forms. An action
//! that is an argument, a part of a data value or of an unknown type is a value and may go
//! unread, which a row says.

#![cfg(target_os = "linux")]

use std::process::{Command, Output};

const KEN: &str = env!("CARGO_BIN_EXE_ken");

const SHARED: &str = "program capabilities FS ReadOnly

import Capability.Console.Text (print_line)
import Capability.Process.Exit (host_bind, host_console, host_pure)

def Act = HostIO ReadOnly Unit
data Box = MkBox (Int → HostIO ReadOnly Unit)
data Loud = MkLoud (Int →[Console] HostIO ReadOnly Unit)
proc say (t : String) : HostIO ReadOnly Unit visits [Console] =
  host_console ReadOnly Unit (print_line t)
proc acts (n : Int) : HostIO ReadOnly Unit visits [Console] = say \"one\"
proc adds (n : Int) (m : Int) : HostIO ReadOnly Unit visits [Console] = say \"one\"
proc takes (t : HostIO ReadOnly Unit) (n : Int) : HostIO ReadOnly Unit visits [Console] =
  say \"two\"
fn told (v : HostIO ReadOnly Unit) : Type = Unit
";

/// A form: the parameters of a procedure, its body, and the arguments that it is given.
struct Form(&'static str, &'static str, &'static str);

const PLAIN: &str = "(f : Int → HostIO ReadOnly Unit)";
const WRITTEN: &str = "(f : Int →[Console] HostIO ReadOnly Unit)";
const CHOICE: &str = "(f : Int → HostIO ReadOnly Unit) (c : Bool)";

/// A program that runs each form, after a line with its number.
fn program(forms: &[Form]) -> String {
    let mut text = SHARED.to_owned();
    let mut main = "host_pure ReadOnly ExitCode (ExitCode.Failure (int_to_uint8_raw 7))".to_owned();
    for (at, Form(parameters, body, arguments)) in forms.iter().enumerate().rev() {
        text += &format!(
            "proc h{at} {parameters} : HostIO ReadOnly Unit visits [Console] =\n  {body}\n"
        );
        main = format!(
            "host_bind ReadOnly Unit ExitCode (say \"{at}\") (λ_.
  host_bind ReadOnly Unit ExitCode (h{at} {arguments}) (λ_.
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

fn ken(subcommand: &str, text: &str) -> Output {
    // Under the workspace, so that the program finds `catalog/packages` above it.
    let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let path = folder.path().join("program.ken");
    std::fs::write(&path, text).unwrap();
    Command::new(KEN)
        .arg(subcommand)
        .arg(path)
        .output()
        .unwrap()
}

/// Each form is refused, and the message names `name` and the type `HostIO ReadOnly Unit`.
#[track_caller]
fn refused(name: &str, forms: &[Form]) {
    for form in forms {
        refuses(
            name,
            "HostIO ReadOnly Unit",
            form.1,
            &program(std::slice::from_ref(form)),
        );
    }
}

#[track_caller]
fn refuses(name: &str, ty: &str, form: &str, text: &str) {
    let output = ken("check", text);
    let error = String::from_utf8_lossy(&output.stderr);
    let wanted = format!("`{name}` names an action (`{ty}`) that nothing reads");
    assert!(
        !output.status.success() && error.contains("error[E0038]") && error.contains(&wanted),
        "{form}: {error}"
    );
}

/// Each form writes its lines.
#[track_caller]
fn writes(forms: &[(Form, &[&str])]) {
    let programs: Vec<Form> = forms
        .iter()
        .map(|(Form(parameters, body, arguments), _)| Form(parameters, body, arguments))
        .collect();
    let output = ken("run", &program(&programs));
    assert!(
        output.status.code() == Some(7) && output.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let expected: Vec<String> = forms
        .iter()
        .enumerate()
        .flat_map(|(at, (_, lines))| {
            std::iter::once(at.to_string()).chain(lines.iter().map(|line| line.to_string()))
        })
        .collect();
    let written = String::from_utf8(output.stdout).unwrap();
    assert_eq!(written.lines().collect::<Vec<_>>(), expected);
}

/// The function that is handed over acts, and the parameter that gives the action says no
/// effect: a procedure, a `λ`, one of two arguments, one out of a data value, and the action
/// itself.
#[test]
fn an_action_of_a_parameter_that_nothing_reads_is_refused() {
    refused(
        "u",
        &[
            Form(PLAIN, "let u = f 1 in say \"two\"", "acts"),
            Form(PLAIN, "let u = f 1 in say \"two\"", "(λn. say \"one\")"),
            Form(
                "(f : Int → Int → HostIO ReadOnly Unit)",
                "let u = f 1 2 in say \"two\"",
                "adds",
            ),
            Form(
                "(b : Box)",
                "match b { MkBox f ↦ let u = f 1 in say \"two\" }",
                "(MkBox acts)",
            ),
            Form(
                "(v : HostIO ReadOnly Unit)",
                "let u = v in say \"two\"",
                "(say \"one\")",
            ),
        ],
    );
}

/// What gives the action can be a choice, a sequence or a call; the `let` stands in a branch,
/// in a continuation or in the value of another `let`.
#[test]
fn an_unread_action_is_refused_wherever_it_comes_from() {
    refused(
        "u",
        &[
            Form(
                CHOICE,
                "let u = if c then f 1 else f 2 in say \"two\"",
                "acts True",
            ),
            Form(
                PLAIN,
                "let u = host_bind ReadOnly Unit Unit (host_pure ReadOnly Unit MkUnit) (λ_. f 1) in say \"two\"",
                "acts",
            ),
            Form(
                CHOICE,
                "if c then (let u = f 1 in say \"two\") else say \"three\"",
                "acts True",
            ),
            Form(
                PLAIN,
                "host_bind ReadOnly Unit Unit (say \"zero\") (λ_. let u = f 1 in say \"two\")",
                "acts",
            ),
            Form(PLAIN, "let n = (let u = f 1 in 3) in say \"two\"", "acts"),
        ],
    );
}

/// The `let` performs its value, and the result is a further action.
#[test]
fn an_unread_action_that_a_performed_value_gives_is_refused() {
    refused(
        "u",
        &[
            Form(
                PLAIN,
                "let u = (let w = say \"zero\" in f 1) in say \"two\"",
                "acts",
            ),
            // The same where the type of the `let` is not known beforehand.
            Form(
                PLAIN,
                "let v = (let u = (let w = say \"zero\" in f 1) in 3) in say \"two\"",
                "acts",
            ),
        ],
    );
}

/// A name that is read by one which is not, `_`, and a name that only its twin reads.
#[test]
fn a_name_counts_as_read_only_where_it_occurs() {
    refused(
        "w",
        &[Form(PLAIN, "let u = f 1; w = u in say \"two\"", "acts")],
    );
    refused("_", &[Form(PLAIN, "let _ = f 1 in say \"two\"", "acts")]);
    refused(
        "u",
        &[
            Form(
                PLAIN,
                "let u = f 1; c = True in if c then say \"two\" else say \"three\"",
                "acts",
            ),
            Form(
                PLAIN,
                "let u = f 1 in host_bind ReadOnly Unit Unit (say \"two\") (λu. host_pure ReadOnly Unit u)",
                "acts",
            ),
            Form(
                PLAIN,
                "let u = f 1 in match Some Int 3 { Some u ↦ takes (say \"one\") u; None ↦ say \"three\" }",
                "acts",
            ),
        ],
    );
}

/// The type of the action is written out or refined, or has a name of its own: of a definition
/// or of an enclosing `let`.
#[test]
fn an_unread_action_whose_type_has_another_name_is_refused() {
    refused(
        "u",
        &[
            Form(
                PLAIN,
                "let u : HostIO ReadOnly Unit = f 1 in say \"two\"",
                "acts",
            ),
            Form(
                "(f : Int → { v : HostIO ReadOnly Unit | Equal Int 1 1 })",
                "let u = f 1 in say \"two\"",
                "(λn. acts n)",
            ),
        ],
    );
    for (ty, form) in [
        (
            "Act",
            Form("(f : Int → Act)", "let u = f 1 in say \"two\"", "acts"),
        ),
        // `T` is a name of the procedure alone, so the message says what it stands for.
        (
            "HostIO ReadOnly Unit",
            Form(
                PLAIN,
                "let T : Type = HostIO ReadOnly Unit in let u : T = f 1 in say \"two\"",
                "acts",
            ),
        ),
        (
            "HostIO _ (Option Unit)",
            Form(
                "(a : Auth) (f : Int → HostIO a (Option Unit))",
                "let u = f 1 in say \"two\"",
                "FullAccess (λn. host_pure FullAccess (Option Unit) (None Unit))",
            ),
        ),
    ] {
        refuses("u", ty, form.1, &program(std::slice::from_ref(&form)));
    }
}

/// What the message advises: with the effect on the arrow the `let` performs the action, and
/// `host_bind` performs the one that the name holds.
#[test]
fn a_written_effect_or_host_bind_performs_the_action() {
    const BOTH: &[&str] = &["one", "two"];
    writes(&[
        (Form(WRITTEN, "let u = f 1 in say \"two\"", "acts"), BOTH),
        (Form(WRITTEN, "let u = f 1 in say \"two\"", "(λn. say \"one\")"), BOTH),
        (
            Form(
                "(b : Loud)",
                "match b { MkLoud f ↦ let u = f 1 in say \"two\" }",
                "(MkLoud acts)",
            ),
            BOTH,
        ),
        (
            Form(
                PLAIN,
                "let u = f 1 in host_bind ReadOnly Unit Unit u (λ_. say \"two\")",
                "acts",
            ),
            BOTH,
        ),
        (
            Form(
                "(f : Int → { v : HostIO ReadOnly Unit | Equal Int 1 1 })",
                "let u = f 1 in host_bind ReadOnly Unit Unit u (λ_. say \"two\")",
                "(λn. acts n)",
            ),
            BOTH,
        ),
        (
            Form(
                "(b : Box)",
                "match b { MkBox f ↦ let u = f 1 in host_bind ReadOnly Unit Unit u (λ_. say \"two\") }",
                "(MkBox acts)",
            ),
            BOTH,
        ),
        (
            Form(
                PLAIN,
                "let u = (let w = say \"zero\" in f 1) in host_bind ReadOnly Unit Unit u (λ_. say \"two\")",
                "acts",
            ),
            &["zero", "one", "two"],
        ),
    ]);
}

/// A name that occurs is read: in a later binding, in a branch, under a `λ`, and in a type.
/// The program says then itself what becomes of the action.
#[test]
fn an_action_whose_name_occurs_is_accepted() {
    writes(&[
        (Form(PLAIN, "let u = f 1 in u", "acts"), &["one"]),
        (Form(PLAIN, "let u = f 1; w = u in w", "acts"), &["one"]),
        (
            Form(PLAIN, "let u = f 1 in let u = u in u", "acts"),
            &["one"],
        ),
        (
            Form(
                CHOICE,
                "let u = f 1 in match c { True ↦ u; False ↦ say \"two\" }",
                "acts True",
            ),
            &["one"],
        ),
        (
            Form(
                PLAIN,
                "let u = f 1 in host_bind ReadOnly Unit Unit (say \"zero\") (λ_. u)",
                "acts",
            ),
            &["zero", "one"],
        ),
        (
            Form(
                PLAIN,
                "let u = f 1 in let w : told u = MkUnit in say \"two\"",
                "acts",
            ),
            &["two"],
        ),
    ]);
}

/// Values that may go unread: an action as an argument or a part of a data value, a function
/// that would give one, and a value whose type is not known to be an action.
#[test]
fn what_only_holds_an_action_may_go_unread() {
    const TWO: &[&str] = &["two"];
    writes(&[
        (Form(PLAIN, "takes (f 1) 1", "acts"), TWO),
        (Form(PLAIN, "let p = (f 1, 2) in say \"two\"", "acts"), TWO),
        (
            Form(
                PLAIN,
                "let u = Some (HostIO ReadOnly Unit) (f 1) in say \"two\"",
                "acts",
            ),
            TWO,
        ),
        (Form(PLAIN, "let g = f in say \"two\"", "acts"), TWO),
        (
            Form(
                "(b : Type) (f : Int → b)",
                "let u = f 1 in say \"two\"",
                "(HostIO ReadOnly Unit) acts",
            ),
            TWO,
        ),
    ]);
}

/// A proof, a proposition and a type never run, so a `let` over them may leave an action
/// unread. The same `let` over a number is refused.
#[test]
fn a_let_over_what_never_runs_may_leave_an_action_unread() {
    let with = |declaration: &str| format!("{}\n{declaration}\n", program(&[]));
    let output = ken(
        "check",
        &with(
            "theorem same (v : HostIO ReadOnly Unit) (n : Int) : Equal Int n n = let u = v in Refl
fn refined (v : HostIO ReadOnly Unit) (n : { k : Int | let u = v in Equal Int k k }) : Int = 3
fn asks (v : HostIO ReadOnly Unit) (n : Int) : Int requires (let u = v in Equal Int n n) = n
fn says (v : HostIO ReadOnly Unit) (n : Int) : Prop = let u = v in Equal Int n n
fn kind (v : HostIO ReadOnly Unit) : Type = let u = v in Int",
        ),
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    refuses(
        "u",
        "HostIO ReadOnly Unit",
        "a function",
        &with("fn three (v : HostIO ReadOnly Unit) : Int = let u = v in 3"),
    );
}
