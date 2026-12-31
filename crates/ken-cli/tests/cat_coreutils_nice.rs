//! APP-COREUTILS-NICE: `examples/nice/nice.ken.md`, checked and run.
//!
//! `fixtures/coreutils_nice/gnu.txt` has commands and what GNU coreutils 9.7 `nice` gave for them
//! with `LC_ALL=C`. No test runs a `nice` program, and the commands that the tool starts are
//! scripts of the fixture, `/bin/sh`, or the tool again. The tests named `*_as_stated` pin the
//! tool's own answers and say what GNU does.
//!
//! The rows count from the niceness at which they start. That is 4 more than the test's own, as
//! far as there is room, so that a number that is set can be told from one that is added. No row
//! can lower it: the limit for that is set to zero. The niceness of no other process is changed.
//!
//! `support/recorded_rows.rs` runs the rows and says what is compared.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

#[path = "support/exact_environment.rs"]
mod exact_environment;
#[path = "support/recorded_rows.rs"]
mod recorded_rows;
#[path = "support/refused_start.rs"]
mod refused_start;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, MutexGuard, PoisonError};

use recorded_rows::{check_rows, gnu_rows, lines, Place, Row};

const TOOL: &str = "nice";

const IN_ORDER: bool = true;

const FIXTURES: [&str; 1] = [include_str!("fixtures/coreutils_nice/gnu.txt")];

const PRIORITIES: &str = include_str!("fixtures/coreutils_nice/priorities.c");

/// These rows need the library, which has to stand before the C library from the start.
const STATED: &str = "stated answers";

/// Held by each test. A script that is still open for writing cannot be started, and a process
/// that another thread starts at that moment has it open for a while.
static ALONE: Mutex<()> = Mutex::new(());

/// Moves this thread to the niceness at which the rows start, and gives that. Linux keeps the
/// niceness for each thread, and a new thread or process begins with that of its maker.
fn start() -> (MutexGuard<'static, ()>, i32) {
    let alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let none = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
    // SAFETY: the calls take numbers, and a limit that lives until they return.
    let start = unsafe {
        let start = (libc::getpriority(libc::PRIO_PROCESS, 0) + 4).min(19);
        assert_eq!(libc::setrlimit(libc::RLIMIT_NICE, &none), 0);
        assert_eq!(libc::setpriority(libc::PRIO_PROCESS, 0, start), 0);
        start
    };
    (alone, start)
}

/// The line of a row that starts here: `+5` is a niceness, and `{x*3}` is `xxx`.
fn from_here(line: &str, start: i32) -> String {
    if let Some(Ok(more)) = line.strip_prefix('+').map(str::parse::<i32>) {
        return (start + more).min(19).to_string();
    }
    match line.contains("*300}") {
        true => line.replace("{x*300}", &"x".repeat(300)),
        false => line.to_owned(),
    }
}

/// The rows of a group of the fixture for a start at this niceness.
fn rows(group: &str, start: i32) -> Vec<Row> {
    let mut rows = gnu_rows();
    rows.retain(|row| row.group == group);
    for row in &mut rows {
        match row.environment.get("PATH").map(Vec::as_slice) {
            None => drop(row.environment.insert("PATH", b"bin:/bin".to_vec())),
            Some(b"-") => drop(row.environment.remove("PATH")),
            Some(_) => {}
        }
        let answer = row.answer();
        for line in answer.output.iter_mut().chain(&mut answer.errors) {
            *line = from_here(line, start);
        }
    }
    rows
}

fn check(test: &str, group: &str) {
    let (_alone, start) = start();
    check_rows(test, &rows(group, start));
}

/// AC-1, AC-2. Promise class: normative compatibility vector. MEASURED: what the tool prints
/// without a command, and what a command says of itself. CLAIMED: the number is added to the
/// niceness that the tool has, the sum is cut at 19, and the command begins with it; a refusal
/// is told, and the command runs. THE GAP: from a start at 9 or more the sums above 19 of the
/// rows that add 10 are equal; the other rows still tell them apart, up to a start at 18.
#[test]
fn the_niceness_matches_gnu() {
    check("the_niceness_matches_gnu", "the niceness");
}

/// AC-1. Promise class: normative compatibility vector.
#[test]
fn numbers_match_gnu() {
    check("numbers_match_gnu", "numbers");
}

/// AC-1. Promise class: normative compatibility vector. The old forms, which number counts, and
/// what is refused first.
#[test]
fn options_match_gnu() {
    check("options_match_gnu", "options");
}

/// AC-1. Promise class: normative compatibility vector. Exit codes, streams and arguments of a
/// command, and commands that cannot be started. A command that a signal has ended is compared
/// by the code that a shell shows: GNU `nice` is that command, and Ken's has waited for it.
#[test]
fn commands_match_gnu() {
    check("commands_match_gnu", "commands");
}

/// AC-1. Promise class: normative compatibility vector. How `PATH` is searched.
#[test]
fn the_search_matches_gnu() {
    check("the_search_matches_gnu", "the search");
}

/// Promise class: durable invariant. A group without a test would never run.
#[test]
fn every_recorded_row_belongs_to_a_test() {
    let known = ["the niceness", "numbers", "options", "commands", "the search", STATED];
    assert!(gnu_rows().iter().all(|row| known.contains(&row.group)));
}

/// The arguments for `ken` that run the tool.
fn tool() -> [PathBuf; 3] {
    ["run".into(), recorded_rows::tool(), "--".into()]
}

/// A `ken run` of the tool in `place`, by a shell, which gets it as its arguments. The
/// environment has nothing else than the `PATH` of the rows.
fn ken_run(place: &Place, script: &str) -> Command {
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", script])
        .arg(env!("CARGO_BIN_EXE_ken"))
        .args(tool())
        .current_dir(&place.inner)
        .env_clear()
        .env("PATH", "bin:/bin")
        .stdin(Stdio::null());
    command
}

/// The exit code and the lines of standard output and of standard error.
fn told(command: &mut Command) -> (i32, Vec<String>, Vec<String>) {
    let ran = command.output().unwrap();
    let code = ran.status.code().expect("an exit code");
    (code, lines(&ran.stdout), lines(&ran.stderr))
}

/// Promise class: normative compatibility vector. MEASURED: what `ken run` of the tool gives if a
/// library answers for the system. CLAIMED: a niceness below zero is printed with its sign; the
/// command runs after a refusal for lack of permission, which has two numbers, and after no other
/// failure. THE GAP: the numbers are the library's; `cat_host_niceness` has the real ones.
#[test]
fn stated_answers_match_gnu() {
    let (_alone, start) = start();
    let place = Place::new(&[]);
    let source = place.outer.path().join("priorities.c");
    let library = source.with_extension("so");
    std::fs::write(&source, PRIORITIES).unwrap();
    let mut cc = Command::new("cc");
    cc.args(["-shared", "-fPIC", "-o"]).args([&library, &source]);
    assert!(cc.status().unwrap().success(), "compile priorities.c");
    for row in rows(STATED, start) {
        let mut command = ken_run(&place, "exec \"$0\" \"$@\"");
        command.args(row.args.iter().map(|arg| std::str::from_utf8(arg).unwrap()));
        for name in ["GET", "SET"] {
            command.env(name, std::str::from_utf8(&row.environment[name]).unwrap());
        }
        let seen = told(command.env("LD_PRELOAD", &library));
        let answer = &row.answers[0];
        let expected = (answer.exit, answer.output.clone(), answer.errors.clone());
        assert_eq!(seen, expected, "{row:?}");
    }
}

/// AC-2. Promise class: normative compatibility vector. MEASURED: what a command says of itself if
/// `ken run` of the tool runs it, and if the tool runs `ken run` of the tool. CLAIMED: the real
/// command changes the niceness that its command has, and the changes add up, as for
/// `nice -n 3 nice -n 4 nice` of GNU. THE GAP: from a start at 16 or more the sums are 19.
#[test]
fn the_tool_can_run_the_tool() {
    let (_alone, start) = start();
    let place = Place::new(&[]);
    let sum = |more: i32| vec![(start + more).min(19).to_string()];
    let mut one = ken_run(&place, "exec \"$0\" \"$@\"");
    assert_eq!(told(one.args(["-n", "3", "own"])), (0, sum(3), Vec::new()));
    let refused = vec!["nice: cannot set niceness: Permission denied".to_owned()];
    for (second, said, errors) in [("4", sum(7), Vec::new()), ("-1", sum(3), refused)] {
        let mut two = ken_run(&place, "exec \"$0\" \"$@\"");
        two.args(["-n", "3", env!("CARGO_BIN_EXE_ken")]).args(tool());
        assert_eq!(told(two.args(["-n", second, "own"])), (0, said, errors), "{second}");
    }
}

/// RT-NATIVE-STACK-OF-A-STATED-SIZE. Promise class: durable invariant. MEASURED: what a command
/// says of itself if it stands in the last of 33 entries of a `PATH` of 120,000 octets, for `ken
/// run` of the tool and for the tool as a native program, from a shell with 8 MiB of stack.
/// CLAIMED: the search takes a stack frame for each octet, and the native program has room for
/// them. THE GAP: one length; Linux takes no text of 131,072 octets or more.
#[test]
fn a_long_path_is_searched_to_its_end_in_both_lanes() {
    const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":4194304,"words":33554432,"data_bytes":16777216,"native_int_limbs":65536},"persistent":{"nodes":4194304,"words":33554432,"data_bytes":16777216,"native_int_limbs":65536}}"#;
    let (_alone, start) = start();
    let place = Place::new(&[]);
    let profile = place.outer.path().join("profile.json");
    let artifact = place.outer.path().join("artifact");
    std::fs::write(&profile, PROFILE).unwrap();
    std::fs::create_dir(&artifact).unwrap();
    let mut build = Command::new(env!("CARGO_BIN_EXE_ken"));
    build.arg("native-build").args([&recorded_rows::tool(), &artifact, &profile]);
    let built = build.output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));

    let path = "/n".repeat(1_875) + ":";
    let path = path.repeat(32) + "bin";
    assert!(path.len() > 120_000);
    let mut native = Command::new("/bin/sh");
    native
        .args(["-c", "ulimit -s 8192; exec \"$0\" \"$@\""])
        .arg(artifact.join("ken-starter"))
        .current_dir(&place.inner)
        .env_clear()
        .stdin(Stdio::null());
    let interpreted = ken_run(&place, "exec \"$0\" \"$@\"");
    let expected = (0, vec![(start + 3).min(19).to_string()], Vec::new());
    for (lane, mut command) in [("ken run", interpreted), ("native", native)] {
        command.env("PATH", &path).args(["-n", "3", "own"]);
        assert_eq!(told(&mut command), expected, "{lane}");
    }
}

/// Promise class: normative compatibility vector. MEASURED: what `ken run` of the tool gives if a
/// library refuses to start a path. CLAIMED: after each of the three errors of a folder that is
/// not there any more, the search goes on, and an error after which nothing is found is told.
/// THE GAP: GNU's answers were recorded with the same errors for its own call, `execve`.
#[test]
fn a_folder_that_is_gone_is_passed_over_as_by_gnu() {
    let (_alone, _) = start();
    let place = Place::new(&[]);
    let run = |path: &str, name: &str, refused: &str, error: i32| {
        let mut command = ken_run(&place, "exec \"$0\" \"$@\"");
        command.env("PATH", path).arg(name);
        refused_start::refuse_start(&mut command, place.outer.path(), refused, error);
        told(&mut command)
    };
    let script = vec!["script bin/script".to_owned()];
    for error in [libc::ESTALE, libc::ENODEV, libc::ETIMEDOUT] {
        let seen = run("gone:bin", "script", "gone/script", error);
        assert_eq!(seen, (0, script.clone(), Vec::new()), "error {error}");
    }
    let last = vec!["nice: 'nosuch': Stale file handle".to_owned()];
    let seen = run("bin:gone", "nosuch", "gone/nosuch", libc::ESTALE);
    assert_eq!(seen, (126, Vec::new(), last));
    let ends = vec!["nice: 'script': Input/output error".to_owned()];
    let seen = run("gone:bin", "script", "gone/script", libc::EIO);
    assert_eq!(seen, (126, Vec::new(), ends));
}

/// Promise class: normative compatibility vector. A message that cannot be written makes the exit
/// code 125, and after a refusal the command then does not run. So does a number that cannot be
/// written. GNU answers the same.
#[test]
fn a_full_device_is_reported_as_by_gnu() {
    let (_alone, _) = start();
    let place = Place::new(&[]);
    let lost = "nice: write error: No space left on device".to_owned();
    for (to, arguments, errors) in [
        (">/dev/full", &[][..], vec![lost]),
        ("2>/dev/full", &["nosuch"], Vec::new()),
        ("2>/dev/full", &["-n", "-1", "./here"], Vec::new()),
    ] {
        let mut command = ken_run(&place, &format!("exec \"$0\" \"$@\" {to}"));
        let seen = told(command.args(arguments));
        assert_eq!(seen, (125, Vec::new(), errors), "{arguments:?} {to}");
    }
}

/// Promise class: normative compatibility vector for what the tool itself says, and transition
/// sentinel for the streams. The page states each of these differences from GNU.
#[test]
fn each_divergence_is_as_stated() {
    let (_alone, _) = start();
    // GNU runs `here` in the working directory if another entry follows the long one.
    let mut long = Row::new("", "here").fails("'here': No such file or directory");
    long.environment.insert("PATH", [&b"/n".repeat(2048)[..], b":bin"].concat());
    long.answer().exit = 127;
    check_rows("each_divergence_is_as_stated", &[long]);

    let place = Place::new(&[]);
    let plain = "exec \"$0\" \"$@\"";
    // GNU is ended by a signal, without a word. The reader is dropped here.
    let unread = std::io::pipe().unwrap().1;
    let ran = ken_run(&place, plain).stdout(unread).stderr(Stdio::piped()).output().unwrap();
    let broken = vec!["nice: write error: Broken pipe".to_owned()];
    assert_eq!((ran.status.code(), lines(&ran.stderr)), (Some(125), broken));

    let version = vec!["nice (Ken examples)".to_owned()];
    for (script, arguments, expected) in [
        (plain, &["--vers", "-x"][..], (0, version, Vec::new())),
        // GNU exits with 125 for both. It says `write error: Bad file descriptor` for the first,
        // and does not run the command of the second.
        ("exec \"$0\" \"$@\" >&-", &[], (0, Vec::new(), Vec::new())),
        ("exec \"$0\" \"$@\" 2>&-", &["-n", "-1", "sh", "-c", "exit 3"], (3, vec![], vec![])),
    ] {
        let seen = told(ken_run(&place, script).args(arguments));
        assert_eq!(seen, expected, "{script} {arguments:?}");
    }

    // GNU runs the command, which then has all the entries. The shell leaves out what ends them.
    let environment = "read -r all </proc/$$/environ; echo \"$all\"";
    let refused = vec!["nice: 'sh': Invalid argument".to_owned()];
    for (entry, expected) in [
        (&b"=x"[..], (126, Vec::new(), refused)),
        (b"NOEQ", (0, vec!["PATH=/binA=1".to_owned()], Vec::new())),
    ] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
        command.args(tool()).args(["sh", "-c", environment]);
        exact_environment::set_exact_environment(&mut command, &[entry, b"PATH=/bin", b"A=1"]);
        assert_eq!(told(&mut command), expected);
    }
}

/// Promise class: durable invariant. MEASURED: the text of `--help`, and what the tool says if
/// each long option in it is given. CLAIMED: the help comes before what follows, and names no
/// option that the tool does not have. THE GAP: the words of the help are the tool's own.
#[test]
fn every_option_of_the_help_is_one() {
    let (_alone, _) = start();
    let place = Place::new(&[]);
    let plain = "exec \"$0\" \"$@\"";
    let (code, help, _) = told(ken_run(&place, plain).args(["--help", "-x"]));
    assert_eq!(code, 0, "{help:?}");
    assert!(help[0].starts_with("usage: nice "), "{help:?}");
    // Every option of the help is one.
    let options = help.iter().filter(|line| line.starts_with(' '));
    let words = options.flat_map(|line| line.split([' ', ',', '=']));
    let options: Vec<&str> = words.filter(|word| word.starts_with("--")).collect();
    assert_eq!(options.len(), 3, "{help:?}");
    for option in options {
        let (_, _, errors) = told(ken_run(&place, plain).args([option, "--nosuch"]));
        // `--adjustment` takes the next argument, and the others end the run.
        assert!(errors.iter().all(|line| !line.contains("unrecognized")), "{option}: {errors:?}");
    }
}
