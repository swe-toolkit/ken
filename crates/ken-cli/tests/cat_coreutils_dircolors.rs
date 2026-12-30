//! APP-COREUTILS-DIRCOLORS: `examples/dircolors/dircolors.ken.md`, checked and run.
//!
//! `fixtures/coreutils_dircolors/gnu.txt` has databases, commands, and what GNU coreutils 9.7
//! `dircolors` gave for them with `LC_ALL=C`. No test runs a `dircolors` program. The tests
//! named `*_as_stated` pin the tool's own answers and say what GNU does.
//!
//! `support/recorded_rows.rs` runs the rows and says what is compared.
#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::{Command, Stdio};

#[path = "support/recorded_rows.rs"]
mod recorded_rows;

use recorded_rows::{check_group, check_rows, checked_tool, lines, run};
use recorded_rows::{escaped, Place, Program, Row, STACK};

const TOOL: &str = "dircolors";

const IN_ORDER: bool = true;

const FIXTURES: [&str; 1] = [include_str!("fixtures/coreutils_dircolors/gnu.txt")];

/// What GNU's own database sets, line by line.
const SETTINGS: &str = include_str!("fixtures/coreutils_dircolors/settings.txt");

/// AC-1. Promise class: normative compatibility vector. Which shell the text is for, and the
/// text with colours.
#[test]
fn shells_match_gnu() {
    check_group("shells_match_gnu", "shells");
}

/// AC-1. Promise class: normative compatibility vector. Keywords, spaces, comments, octets
/// that are no text, and lines that are wrong.
#[test]
fn lines_match_gnu() {
    check_group("lines_match_gnu", "lines");
}

/// AC-1. Promise class: normative compatibility vector. Quotes, `:`, `=`, `\` and `^`.
#[test]
fn the_text_for_the_shell_matches_gnu() {
    check_group("the_text_for_the_shell_matches_gnu", "text for the shell");
}

/// AC-1. Promise class: normative compatibility vector. `TERM` and `COLORTERM`, in the database
/// and in the environment.
#[test]
fn groups_for_terminals_match_gnu() {
    check_group("groups_for_terminals_match_gnu", "groups for terminals");
}

/// AC-1. Promise class: normative compatibility vector. The patterns of the shell.
#[test]
fn patterns_match_gnu() {
    check_group("patterns_match_gnu", "patterns");
}

/// AC-1. Promise class: normative compatibility vector. Options, operands, standard input, and
/// files that cannot be read.
#[test]
fn options_and_files_match_gnu() {
    check_group("options_and_files_match_gnu", "options and files");
}

/// AC-1. Promise class: normative compatibility vector. The colours without a FILE.
#[test]
fn the_colours_of_the_tool_match_gnu() {
    check_group("the_colours_of_the_tool_match_gnu", "own database");
}

fn row(args: &str) -> Row {
    Row::new("", args)
}

/// Gives the checked program to `work`, on a thread with the stack of `ken run`.
fn with_program(work: impl FnOnce(&mut Option<Program>) + Send) {
    std::thread::scope(|scope| {
        let worker = std::thread::Builder::new().stack_size(STACK);
        let worker = worker.spawn_scoped(scope, || work(&mut Some(checked_tool())));
        if let Err(panic) = worker.unwrap().join() {
            std::panic::resume_unwind(panic);
        }
    });
}

/// AC-2. Promise class: durable invariant for the way back, normative compatibility vector for
/// the settings. MEASURED: the database that `-p` prints without its comments, and what the
/// tool writes with that database as FILE and without a FILE, for a terminal that shows colours
/// and for one that does not. CLAIMED: the printed database is the one that counts, and sets
/// what GNU's does in the same order. THE GAP: the comments are not compared, since they are
/// the tool's own.
#[test]
fn the_printed_database_is_the_one_that_counts() {
    with_program(|program| {
        let place = Place::new(&["bare".to_owned()]);
        let mut output = |line: &str, terminal: &str| {
            let mut row = row(line);
            row.environment.insert("TERM", terminal.into());
            let seen = run(program, &row, &place);
            assert_eq!((seen.exit, &seen.errors[..]), (Ok(0), &b""[..]), "{line}");
            seen.output
        };
        let printed = output("-p", "xterm");
        std::fs::write(place.path("printed"), &printed).unwrap();
        for (terminal, has_colours) in [("xterm", true), ("dumb", false)] {
            let own = output("-b", terminal);
            assert_eq!(output("-b printed", terminal), own, "{terminal}");
            assert_eq!(own.len() > 100, has_colours, "{terminal}");
        }

        let text = String::from_utf8(printed).unwrap();
        let without_comment = |line: &'static str| line.split(" #").next().unwrap();
        let sets = |text: &'static str| -> Vec<&str> {
            let lines = text.lines().filter(|line| !line.starts_with('#'));
            let lines = lines.map(without_comment);
            lines.filter(|line| !line.is_empty()).collect()
        };
        assert_eq!(sets(String::leak(text)), sets(SETTINGS));
    });
}

/// The colours for this terminal from a database of a `TERM` line and `DIR 1`.
fn for_terminal(terminal: &str, line: &str, colours: &str) -> Row {
    let mut row = row("-b -").answers(&format!("{line}\nDIR 1\n"));
    row.environment.insert("TERM", terminal.into());
    row.prints(&format!("LS_COLORS='{colours}';"))
        .prints("export LS_COLORS")
}

/// Promise class: normative compatibility vector, for what the tool itself says. The page
/// states each of these differences from GNU.
#[test]
fn each_divergence_is_as_stated() {
    let rows = [
        row("--version").prints("dircolors (Ken examples)"),
        row("--vers -x").prints("dircolors (Ken examples)"),
        // GNU reads all of these.
        row("-b dir/../plain").fails("dir/../plain: Capability denied"),
        row("-b /dev/null").fails("/dev/null: Capability denied"),
        row("-b out")
            .given("link out ../else/f 100.000000000")
            .fails("out: Capability denied"),
    ];
    check_rows("each_divergence_is_as_stated", &rows);
}

/// Promise class: normative compatibility vector, for what the package itself says.
///
/// MEASURED: whether a database with one pattern sets colours for one terminal. CLAIMED: each
/// line of the table in `Data.Text.ShellPattern` gives the first answer here, and GNU coreutils
/// 9.7 `dircolors` with GNU C library 2.41 gave the second. THE GAP: one example stands for each
/// line, and GNU's answer is recorded and not run again.
#[test]
fn lists_with_another_answer_than_in_c_are_as_stated() {
    let recorded = [
        ("[a-", "[a-", true, false),
        ("[[=", "[[=", false, true),
        ("[a[=]", "a", true, false),
        ("[a[=]", "=", true, true),
        ("[[.a.]-]", "a", true, false),
        ("[[.a.]-]", "-", true, true),
        ("[a[:foo:]]", "a", false, true),
        ("[a[.foo.]]", "a", false, true),
        ("[a!-[:space:]]", "a", false, true),
        ("[a!-[:space:]]", "a]", true, false),
        ("[a!-[:space:]]", "-]", true, true),
    ];
    for (pattern, ..) in recorded {
        let same = |row: &(&str, &str, bool, bool)| row.0 != pattern || row.2 == row.3;
        assert!(!recorded.iter().all(same), "{pattern}");
    }
    let rows = recorded.map(|(pattern, terminal, here, _gnu)| {
        let colours = if here { "di=1:" } else { "" };
        for_terminal(terminal, &format!("TERM {pattern}"), colours)
    });
    check_rows("lists_with_another_answer_than_in_c_are_as_stated", &rows);
}

/// Runs the tool with `ken run` in `dir`. A shell applies `redirection`. Gives the exit code and
/// the lines of both streams.
fn ken_run(dir: &Path, stdout: Stdio, script: &str, args: &[&str]) -> (i32, Vec<String>) {
    let page = format!("../../examples/{TOOL}/{TOOL}.ken.md");
    let ran = Command::new("sh")
        .args(["-c", script])
        .arg(env!("CARGO_BIN_EXE_ken"))
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(page))
        .arg("--")
        .args(args)
        .current_dir(dir)
        .env("LC_ALL", "C")
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
        .wait_with_output()
        .unwrap();
    let told = [lines(&ran.stdout), lines(&ran.stderr)].concat();
    (ran.status.code().expect("an exit code"), told)
}

/// Promise class: normative compatibility vector for a full device and for the help, and
/// transition sentinel for the others.
#[test]
fn streams_and_pipes_are_as_stated() {
    let place = tempfile::tempdir_in("/tmp").unwrap();
    std::fs::write(place.path().join("f"), "DIR 1\n").unwrap();
    let full = std::fs::File::options()
        .write(true)
        .open("/dev/full")
        .unwrap();
    // The reader is dropped here.
    let unread = std::io::pipe().unwrap().1;
    let plain = "exec \"$0\" run \"$@\"";
    let closed_output = format!("{plain} >&-");
    let closed_input = format!("{plain} <&-");
    // The writer ends by itself if the tool never opens the pipe.
    let from_a_pipe = "mkfifo p && { timeout 60 cp f p & exec \"$0\" run \"$@\"; }";
    let lost = |why| vec![format!("dircolors: write error: {why}")];
    let empty = ["LS_COLORS='';", "export LS_COLORS"].map(str::to_owned);
    let refused = "dircolors: p: read error: Illegal seek".to_owned();
    for (stdout, script, operand, code, told) in [
        (full.into(), plain, "f", 1, lost("No space left on device")),
        // GNU is ended by a signal, without a word.
        (unread.into(), plain, "f", 1, lost("Broken pipe")),
        // GNU says `Bad file descriptor` and exits with 1.
        (Stdio::null(), &closed_output, "f", 0, Vec::new()),
        (Stdio::piped(), &closed_input, "-", 0, empty.to_vec()),
        // GNU reads it.
        (Stdio::piped(), from_a_pipe, "p", 1, vec![refused]),
    ] {
        let seen = ken_run(place.path(), stdout, script, &["-b", operand]);
        assert_eq!(seen, (code, told), "{script} {operand}");
    }

    let (code, help) = ken_run(place.path(), Stdio::piped(), plain, &["--help", "-x"]);
    assert_eq!(code, 0, "{help:?}");
    assert!(help[0].starts_with("usage: dircolors "), "{help:?}");
    // Every option of the help is one.
    let options = help.iter().filter(|line| line.starts_with(' '));
    let options = options.flat_map(|line| line.split([' ', ',']));
    let options: Vec<&str> = options.filter(|word| word.starts_with("--")).collect();
    assert!(options.len() > 5, "{help:?}");
    let refusal = |option: &&str| {
        let asked = [*option, "--nosuch"];
        let told = ken_run(place.path(), Stdio::piped(), plain, &asked).1;
        told[0].contains(&escaped(option.as_bytes()))
    };
    let refused: Vec<&str> = options.into_iter().filter(refusal).collect();
    assert_eq!(refused, [""; 0]);
}
