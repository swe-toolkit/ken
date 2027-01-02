//! APP-COREUTILS-ENV: the literate `examples/env/env.ken.md` on a real
//! host, through `ken run`.
//!
//! Each row runs the tool in a fresh directory holding `exit7`, an
//! executable script that exits 7, `here`, an executable script that prints
//! `here` and its arguments, `lsd/b`, a file without execute permission, and
//! `bin/hello` and `bin/nox`, scripts with and without execute permission. The stdout, stderr and exit constants are recorded
//! from GNU coreutils 9.7 `env` with `LC_ALL=C` on the same argv and files,
//! not computed from the tool, with three exceptions, each the tool's own
//! and a divergence `env.ken.md` states: a child killed by a signal makes
//! the tool exit 128 + N where GNU, which execs in place, dies of the
//! signal; the options that it lacks are refused by name; and `--help` and
//! `--version` have a text of their own. The PATH rows put the fixture's
//! absolute `bin` directory in PATH, so their argv is built
//! at run time.
#![cfg(target_os = "linux")]

#[path = "support/exact_environment.rs"]
mod exact_environment;
#[path = "support/refused_start.rs"]
mod refused_start;

use std::fs::File;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// One run took about 8 s locally, checking included. Fifteen times that
// absorbs a shared CI runner.
const RUN: Duration = Duration::from_secs(120);

const HELP: &[u8] = b"\
usage: env [OPTION]... [-] [NAME=VALUE]... [COMMAND [ARG]...]
Set each NAME to VALUE and run COMMAND, or print the environment if there is
none. A lone - is the same as -i.

  -i, --ignore-environment  start with an empty environment
  -u, --unset=NAME          remove NAME from the environment
      --help                print this text
      --version             print the tool's name
";

fn source() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/env/env.ken.md")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

fn script(path: &Path, body: &str, executable: bool) {
    std::fs::write(path, body).unwrap();
    let mode = if executable { 0o755 } else { 0o644 };
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// Builds the fixture files under `root`.
fn fixture(root: &Path) {
    std::fs::create_dir(root.join("lsd")).unwrap();
    std::fs::create_dir(root.join("bin")).unwrap();
    script(&root.join("exit7"), "#!/bin/sh\nexit 7\n", true);
    script(&root.join("here"), "#!/bin/sh\necho here \"$@\"\n", true);
    script(&root.join("lsd/b"), "", false);
    script(
        &root.join("bin/hello"),
        "#!/bin/sh\necho found \"$@\"\n",
        true,
    );
    script(&root.join("bin/nox"), "#!/bin/sh\necho noexec\n", false);
}

/// Runs the tool with the arguments `args` builds from the fixture root,
/// in that root. With `environment`, the tool's environment is exactly those
/// pairs; otherwise it inherits the test's. `full_stdout` sends stdout to
/// `/dev/full`, so every write to it fails. Standard input is empty.
fn run_with(
    args: impl Fn(&Path) -> Vec<String>,
    environment: Option<&[(&str, &str)]>,
    full_stdout: bool,
) -> (Vec<String>, Ran) {
    run_fed(args, environment, full_stdout, None)
}

/// As `run_with`, with `stdin`, when given, as the tool's standard input.
fn run_fed(
    args: impl Fn(&Path) -> Vec<String>,
    environment: Option<&[(&str, &str)]>,
    full_stdout: bool,
    stdin: Option<&[u8]>,
) -> (Vec<String>, Ran) {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let root = dir.path().join("root");
    std::fs::create_dir(&root).unwrap();
    fixture(&root);
    let args = args(&root);
    let stdout = if full_stdout {
        File::options().write(true).open("/dev/full").unwrap()
    } else {
        File::create(dir.path().join("stdout")).unwrap()
    };
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command
        .arg("run")
        .arg(source())
        .arg("--")
        .args(&args)
        .current_dir(&root)
        .env("LC_ALL", "C")
        .env_remove("RUST_MIN_STACK");
    if let Some(pairs) = environment {
        command.env_clear();
        for (key, value) in pairs {
            command.env(key, value);
        }
    }
    let input = match stdin {
        Some(bytes) => {
            std::fs::write(dir.path().join("stdin"), bytes).unwrap();
            Stdio::from(File::open(dir.path().join("stdin")).unwrap())
        }
        None => Stdio::null(),
    };
    command
        .stdin(input)
        .stdout(stdout)
        .stderr(File::create(dir.path().join("stderr")).unwrap());
    let started = Instant::now();
    let mut child = command.spawn().expect("spawn ken run");
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > RUN {
            let _ = child.kill();
            let _ = child.wait();
            panic!("ken run exceeded {RUN:?}");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    eprintln!("env {args:?}: {:?} (watchdog {RUN:?})", started.elapsed());
    let ran = Ran {
        code: status.code().expect("the tool exited with a code"),
        stdout: if full_stdout {
            Vec::new()
        } else {
            std::fs::read(dir.path().join("stdout")).unwrap()
        },
        stderr: std::fs::read(dir.path().join("stderr")).unwrap(),
    };
    (args, ran)
}

fn fixed<'a>(args: &'a [&'a str]) -> impl Fn(&Path) -> Vec<String> + 'a {
    move |_| shown(args)
}

fn shown(args: &[&str]) -> Vec<String> {
    args.iter().map(|arg| arg.to_string()).collect()
}

/// Asserts the exit code, stdout and stderr of one run.
fn check(args: &[String], ran: &Ran, code: i32, stdout: &[u8], stderr: &[u8]) {
    assert_eq!(
        ran.code,
        code,
        "env {args:?}: {:?}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(
        ran.stdout,
        stdout,
        "env {args:?}: {:?}",
        String::from_utf8_lossy(&ran.stdout)
    );
    assert_eq!(
        ran.stderr,
        stderr,
        "env {args:?}: {:?}",
        String::from_utf8_lossy(&ran.stderr)
    );
}

fn runs(args: &[&str], code: i32, stdout: &[u8], stderr: &[u8]) {
    let (args, ran) = run_with(fixed(args), None, false);
    check(&args, &ran, code, stdout, stderr);
}

/// A run started with exactly `entries` as its environment.
fn run_from(entries: &[&[u8]], args: &[&str]) -> Ran {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command.arg("run").arg(source()).arg("--").args(args);
    exact_environment::set_exact_environment(&mut command, entries);
    let output = command.output().unwrap();
    Ran {
        code: output.status.code().unwrap(),
        stdout: output.stdout,
        stderr: output.stderr,
    }
}

/// The fixture's `bin` directory as a PATH value.
fn bin(root: &Path) -> String {
    format!("PATH={}", root.join("bin").display())
}

#[test]
fn assignments_print_in_order() {
    runs(&["-i", "A=1", "B=2"], 0, b"A=1\nB=2\n", b"");
}

/// Promise class: normative compatibility vector. The starting environment
/// keeps its order, and a name that stands twice keeps both entries. The
/// environment of a COMMAND is the same list, and GNU `env` prints it here.
#[test]
fn the_starting_environment_keeps_its_order_and_repeated_names() {
    for args in [&[][..], &["/usr/bin/env"]] {
        let ran = run_from(&[b"Z=1", b"A=2", b"B=", b"A=3"], args);
        check(&shown(args), &ran, 0, b"Z=1\nA=2\nB=\nA=3\n", b"");
    }
}

/// Promise class: normative compatibility vector. GNU prints the entry `=x` of
/// the starting environment, an assignment `=y` replaces it, and one without `=`
/// is only in GNU's output. The refusal with a COMMAND is the tool's own answer,
/// a stated divergence: GNU starts it, and it gets `=x`.
#[test]
fn an_entry_with_an_empty_name_is_printed_and_refused_for_a_command() {
    let refused = b"env: '/usr/bin/env': Invalid argument\n";
    let rows: [(&[&str], i32, &[u8], &[u8]); 3] = [
        (&[], 0, b"=x\nA=1\n", b""),
        (&["=y"], 0, b"=y\nA=1\n", b""),
        (&["/usr/bin/env"], 126, b"", refused),
    ];
    for (args, code, stdout, stderr) in rows {
        let ran = run_from(&[b"=x", b"NOEQ", b"A=1"], args);
        check(&shown(args), &ran, code, stdout, stderr);
    }
}

/// `-u` removes a name from the starting environment before the
/// assignments are made: GNU `env -i A=1 B=2 env -u A` prints `B=2`, and
/// `env -i -u A A=1 B=2` prints both.
#[test]
fn unset_removes_a_name_before_the_assignments() {
    let (args, ran) = run_with(fixed(&["-u", "A"]), Some(&[("A", "1"), ("B", "2")]), false);
    check(&args, &ran, 0, b"B=2\n", b"");
    runs(&["-i", "-u", "A", "A=1", "B=2"], 0, b"A=1\nB=2\n", b"");
}

/// GNU `env` refuses to unset an empty name or one holding `=`: the first
/// such name in argument order ends the run with exit 125, the name quoted
/// as GNU `env` quotes it. With `-i` nothing is unset, so nothing is refused.
#[test]
fn a_name_unsetenv_refuses_exits_125() {
    runs(
        &["-u", "A", "-u", "B=1", "-u", "C=2", "true"],
        125,
        b"",
        b"env: cannot unset 'B=1': Invalid argument\n",
    );
    runs(
        &["-u", "", "true"],
        125,
        b"",
        b"env: cannot unset '': Invalid argument\n",
    );
    runs(
        &["-u", "it's=", "true"],
        125,
        b"",
        b"env: cannot unset 'it\\'s=': Invalid argument\n",
    );
    runs(&["-i", "-u", "A=B"], 0, b"", b"");
    runs(&["-u", "B=1", "-i"], 0, b"", b"");
}

#[test]
fn the_last_assignment_to_a_name_wins_in_its_place() {
    runs(&["-i", "A=1", "A=2"], 0, b"A=2\n", b"");
    runs(&["-i", "A=1", "B=2", "A=3"], 0, b"A=3\nB=2\n", b"");
}

/// An assignment splits at its first `=`; the value may hold more. A split at
/// a later `=` would make `A=x=y` assign `y` to `A=x`, which prints the same
/// line but leaves `A` unset and is not replaced by `A=z`.
#[test]
fn an_assignment_splits_at_its_first_equals_sign() {
    runs(&["-i", "A=x=y", "B==1"], 0, b"A=x=y\nB==1\n", b"");
    runs(&["-i", "A=x=y", "A=z"], 0, b"A=z\n", b"");
    runs(
        &["-i", "A=x=y", "/bin/sh", "-c", "printf %s \"$A\""],
        0,
        b"x=y",
        b"",
    );
}

/// The child's environment is exactly the new one: GNU `env` run as the
/// command prints it.
#[test]
fn the_command_gets_exactly_the_new_environment() {
    runs(&["-i", "A=1", "B=2", "/usr/bin/env"], 0, b"A=1\nB=2\n", b"");
}

#[test]
fn the_child_status_becomes_the_exit_status() {
    runs(&["-i", "./exit7"], 7, b"", b"");
}

#[test]
fn a_missing_command_exits_127() {
    runs(
        &["-i", "nosuchcmd"],
        127,
        b"",
        b"env: 'nosuchcmd': No such file or directory\n",
    );
    // The search passes a PATH entry that is not a directory and ends on one
    // that does not exist; the last error decides.
    runs(
        &["-i", "PATH=/etc/passwd:/nonexist", "foo"],
        127,
        b"",
        b"env: 'foo': No such file or directory\n",
    );
}

/// A path with a prefix that is not a directory fails with ENOTDIR. The C
/// library's search moves past it as past a missing file and, with no
/// permission refusal, reports the last path's error, so a search ending on
/// ENOTDIR exits 126 with `Not a directory`. A permission refusal anywhere
/// in the search wins over the last error.
#[test]
fn a_path_through_a_file_exits_126_not_a_directory() {
    runs(
        &["-i", "PATH=/etc/passwd", "foo"],
        126,
        b"",
        b"env: 'foo': Not a directory\n",
    );
    runs(
        &["-i", "./lsd/b/c"],
        126,
        b"",
        b"env: './lsd/b/c': Not a directory\n",
    );
    runs(
        &["/etc/passwd/x"],
        126,
        b"",
        b"env: '/etc/passwd/x': Not a directory\n",
    );
    runs(
        &["-i", "PATH=/nonexist:/etc/passwd", "foo"],
        126,
        b"",
        b"env: 'foo': Not a directory\n",
    );
    for path in ["{lsd}:/etc/passwd", "/etc/passwd:{lsd}"] {
        let (args, ran) = run_with(
            |root| {
                let lsd = root.join("lsd").display().to_string();
                vec![
                    "-i".into(),
                    format!("PATH={}", path.replace("{lsd}", &lsd)),
                    "b".into(),
                ]
            },
            None,
            false,
        );
        check(&args, &ran, 126, b"", b"env: 'b': Permission denied\n");
    }
}

#[test]
fn a_command_that_cannot_run_exits_126() {
    runs(
        &["-i", "./lsd/b"],
        126,
        b"",
        b"env: './lsd/b': Permission denied\n",
    );
}

/// Promise class: normative compatibility vector. A COMMAND that is a
/// symbolic link to itself gives ELOOP, which `IOError` does not name.
#[test]
fn a_command_that_is_a_link_to_itself_exits_126() {
    let (args, ran) = run_with(
        |root| {
            std::os::unix::fs::symlink("loop", root.join("loop")).unwrap();
            vec!["-i".into(), "./loop".into()]
        },
        None,
        false,
    );
    check(
        &args,
        &ran,
        126,
        b"",
        b"env: './loop': Too many levels of symbolic links\n",
    );
}

/// GNU `env` quotes a name in C-locale style, unlike `ls`.
#[test]
fn a_missing_name_is_quoted_as_gnu_env_quotes_it() {
    runs(
        &["-i", "it's"],
        127,
        b"",
        b"env: 'it\\'s': No such file or directory\n",
    );
    runs(
        &["-i", "a\\b\x01"],
        127,
        b"",
        b"env: 'a\\\\b\\001': No such file or directory\n",
    );
}

/// A bare command is looked for in the new environment's PATH. A file
/// found there without execute permission exits 126.
#[test]
fn a_bare_command_is_found_through_path() {
    let (args, ran) = run_with(
        |root| {
            vec![
                "-i".into(),
                bin(root),
                "hello".into(),
                "x".into(),
                "y".into(),
            ]
        },
        None,
        false,
    );
    check(&args, &ran, 0, b"found x y\n", b"");
    let (args, ran) = run_with(
        |root| vec!["-i".into(), bin(root), "nox".into()],
        None,
        false,
    );
    check(&args, &ran, 126, b"", b"env: 'nox': Permission denied\n");
}

/// With no PATH in the new environment the search uses `/bin:/usr/bin`,
/// where this host's `env` is.
#[test]
fn a_bare_command_is_found_through_the_default_path() {
    runs(&["-i", "A=1", "env"], 0, b"A=1\n", b"");
}

/// An empty PATH entry means the working directory, which holds `here`. Each
/// PATH below has exactly one empty entry, so each position decides its own
/// row: the whole value, leading, between two others, and trailing. The
/// other entries name a missing directory and `bin`, which has no `here`.
#[test]
fn an_empty_path_entry_means_the_working_directory() {
    runs(&["-i", "PATH=", "here", "a"], 0, b"here a\n", b"");
    for path in [":{none}", "{none}::{bin}", "{none}:"] {
        let (args, ran) = run_with(
            |root| {
                let entry = |name: &str| root.join(name).display().to_string();
                let path = path
                    .replace("{none}", &entry("none"))
                    .replace("{bin}", &entry("bin"));
                vec!["-i".into(), format!("PATH={path}"), "here".into()]
            },
            None,
            false,
        );
        check(&args, &ran, 0, b"here\n", b"");
    }
}

/// Promise class: normative compatibility vector. A file without a first line such as
/// `#!/bin/sh` is no program for the system. GNU `env` gives it to `/bin/sh`, with the path at
/// which it was found.
#[test]
fn a_script_without_a_first_line_runs_in_the_shell() {
    let (args, ran) = run_with(
        |root| {
            std::fs::create_dir(root.join("own")).unwrap();
            script(&root.join("own/plain"), "echo plain \"$0\" \"$@\"\n", true);
            ["-i", "PATH=/nonexist:own", "plain", "x", "y z"]
                .map(str::to_owned)
                .to_vec()
        },
        None,
        false,
    );
    check(&args, &ran, 0, b"plain own/plain x y z\n", b"");
}

/// Promise class: normative compatibility vector. GNU goes on to the next
/// directory if a file server has the file no more.
#[test]
fn a_directory_that_is_gone_is_passed_over() {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    fixture(dir.path());
    let args = ["-i", "PATH=gone:bin", "hello", "x"];
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command
        .arg("run")
        .arg(source())
        .arg("--")
        .args(args)
        .current_dir(dir.path());
    refused_start::refuse_start(&mut command, dir.path(), "gone/hello", libc::ESTALE);
    let output = command.output().unwrap();
    let ran = Ran {
        code: output.status.code().unwrap(),
        stdout: output.stdout,
        stderr: output.stderr,
    };
    check(&shown(&args), &ran, 0, b"found x\n", b"");
}

/// The child reads the tool's standard input and writes to its standard
/// output and error.
#[test]
fn the_command_inherits_the_standard_streams() {
    let (args, ran) = run_fed(
        fixed(&["-i", "/bin/cat"]),
        None,
        false,
        Some(b"stream-probe\n"),
    );
    check(&args, &ran, 0, b"stream-probe\n", b"");
    runs(
        &["-i", "/bin/sh", "-c", "echo out; echo child-stderr >&2"],
        0,
        b"out\n",
        b"child-stderr\n",
    );
}

/// The tool's own row: GNU execs in place and dies of the signal, which a
/// shell reports as 143; the tool waits and exits 128 + 15.
#[test]
fn a_child_killed_by_a_signal_exits_128_plus_n() {
    runs(&["-i", "/bin/sh", "-c", "kill -TERM $$"], 143, b"", b"");
}

#[test]
fn option_spellings_match_gnu() {
    runs(&["-", "A=1"], 0, b"A=1\n", b"");
    runs(&["-i", "--", "A=1"], 0, b"A=1\n", b"");
    runs(&["-i", "-uA", "B=1"], 0, b"B=1\n", b"");
    runs(
        &["-i", "A=1", "-u", "A"],
        127,
        b"",
        b"env: '-u': No such file or directory\n",
    );
}

/// A lone `-` ends the options as an operand does. After the options, one
/// lone `-` in the next position empties the environment and is consumed;
/// the options reach that position by ending at a `-` or at `--`. Each row
/// that runs a command searches the default PATH, as `-i` or `-` leaves no
/// PATH, so no row depends on the test's own PATH.
#[test]
fn a_lone_dash_ends_the_options_and_empties_the_environment() {
    runs(
        &["-", "-i"],
        127,
        b"",
        b"env: '-i': No such file or directory\n",
    );
    runs(
        &["-", "-"],
        127,
        b"",
        b"env: '-': No such file or directory\n",
    );
    runs(
        &["-", "-u", "PATH"],
        127,
        b"",
        b"env: '-u': No such file or directory\n",
    );
    runs(&["--", "-"], 0, b"", b"");
    runs(&["-i", "--", "-"], 0, b"", b"");
    runs(
        &["--", "-", "-"],
        127,
        b"",
        b"env: '-': No such file or directory\n",
    );
    runs(
        &["-i", "--", "-i"],
        127,
        b"",
        b"env: '-i': No such file or directory\n",
    );
}

/// Promise class: normative compatibility vector; the messages and exit codes are GNU's.
/// MEASURED: long, shortened and joined options, and what is wrong with one. CLAIMED: options
/// are read as GNU reads them. THE GAP: the options that the tool refuses, which are in the next
/// test.
#[test]
fn long_and_wrong_options_match_gnu() {
    for args in [
        &["--ignore-environment", "A=1"][..],
        &["--ignore-e", "--uns", "B", "A=1"],
        &["--u=B", "-iu", "C", "A=1"],
        &["-i", "--unset=x=y", "A=1"],
    ] {
        runs(args, 0, b"A=1\n", b"");
    }
    let wrong = |args: &[&str], problem: &str| {
        let message = format!("env: {problem}\nTry 'env --help' for more information.\n");
        runs(args, 125, b"", message.as_bytes());
    };
    wrong(
        &["--i", "A=1"],
        "option '--i' is ambiguous; possibilities: '--ignore-environment' '--ignore-signal'",
    );
    wrong(
        &["--=x"],
        "option '--=x' is ambiguous; possibilities: '--argv0' '--ignore-environment' '--null' \
         '--unset' '--chdir' '--default-signal' '--ignore-signal' '--block-signal' \
         '--list-signal-handling' '--debug' '--split-string' '--help' '--version'",
    );
    wrong(&["-i", "-x"], "invalid option -- 'x'");
    wrong(&["-i=x"], "invalid option -- '='");
    wrong(&["-i", "-u"], "option requires an argument -- 'u'");
    wrong(&["--unset"], "option '--unset' requires an argument");
    wrong(&["-i", "--nope"], "unrecognized option '--nope'");
    // A wrong option comes before a name that cannot be removed.
    wrong(
        &["-u", "X=Y", "--help=1"],
        "option '--help' doesn't allow an argument",
    );
}

/// Promise class: normative compatibility vector for the tool's own answers. GNU does what each
/// option asks for, and has texts of its own.
#[test]
fn other_options_are_refused() {
    for (given, option) in [
        ("-0", "-0"),
        ("-C/", "-C"),
        ("-Strue", "-S"),
        ("--ignore-s", "--ignore-signal"),
    ] {
        let refused = format!("env: unsupported option '{option}'\n");
        runs(&["-i", given, "A=1"], 125, b"", refused.as_bytes());
    }
    runs(&["-i", "--vers", "-x"], 0, b"env (Ken examples)\n", b"");
    runs(&["--hel"], 0, HELP, b"");
}

/// Promise class: normative compatibility vector for the tool's own exit code. GNU is ended by
/// SIGPIPE if the reader has gone, and prints nothing either.
#[test]
fn an_output_without_a_reader_exits_125() {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command.arg("run").arg(source()).args(["--", "-i", "A=1"]);
    let output = command
        .stdin(Stdio::null())
        .stdout(writer)
        .stderr(Stdio::piped())
        .output();
    let output = output.unwrap();
    assert_eq!(
        (output.status.code(), output.stderr),
        (Some(125), Vec::new())
    );
}

/// Promise class: normative compatibility vector; the message and the exit code are GNU's.
#[test]
fn a_failed_write_exits_125() {
    let (args, ran) = run_with(fixed(&["-i", "A=1"]), None, true);
    assert_eq!(ran.code, 125, "env {args:?}");
    let message = "env: write error: No space left on device\n";
    assert_eq!(ran.stderr, message.as_bytes(), "env {args:?}");
    // Nothing is written, so nothing is lost.
    let (args, ran) = run_with(fixed(&["-i"]), None, true);
    check(&args, &ran, 0, b"", b"");
}
