//! APP-COREUTILS-BASENAME-DIRNAME: `examples/basename/basename.ken` and
//! `examples/dirname/dirname.ken` on a real host, through `ken run`.
//!
//! The stdout of every row GNU accepts, and the empty stdout and first
//! stderr line of every argv GNU also rejects, are constants recorded from
//! GNU coreutils 9.7 `basename` and `dirname` with `LC_ALL=C` on the same
//! argv, not computed from the Ken package the tools call. Two rows are
//! documented divergences and not GNU vectors: GNU accepts
//! `basename --help` and `dirname --zero a`, printing usage and `.` NUL,
//! while the tools refuse them, so the empty stdout and the stderr line
//! expected there are the tools' own. The exit codes follow the tac scheme.
//! `invalid_invocations_exit_2_and_name_the_problem` keeps the two
//! populations apart. The operands are those of the three tables in spec
//! §83 §4.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// One run of either tool took about 6 s locally, checking included. Twenty
// times that absorbs a shared CI runner.
const RUN: Duration = Duration::from_secs(120);

#[derive(Clone, Copy, Debug)]
enum Tool {
    Basename,
    Dirname,
}

fn source(tool: Tool) -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    match tool {
        Tool::Basename => dir.join("../../examples/basename/basename.ken"),
        Tool::Dirname => dir.join("../../examples/dirname/dirname.ken"),
    }
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Runs `tool` with `args` in a fresh empty directory. `full_stdout` sends
/// stdout to `/dev/full`, so every write to it fails.
fn run(tool: Tool, args: &[&str], full_stdout: bool) -> Ran {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let stdout = if full_stdout {
        File::options().write(true).open("/dev/full").unwrap()
    } else {
        File::create(dir.path().join("stdout")).unwrap()
    };
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command
        .arg("run")
        .arg(source(tool))
        .arg("--")
        .args(args)
        .current_dir(dir.path())
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null())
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
    eprintln!(
        "{tool:?} {args:?}: {:?} (watchdog {RUN:?})",
        started.elapsed()
    );
    Ran {
        code: status.code().expect("the tool exited with a code"),
        stdout: if full_stdout {
            Vec::new()
        } else {
            std::fs::read(dir.path().join("stdout")).unwrap()
        },
        stderr: std::fs::read(dir.path().join("stderr")).unwrap(),
    }
}

/// Runs one row and asserts a successful exit, exactly `expected` on stdout,
/// and nothing on stderr.
fn prints(tool: Tool, args: &[&str], expected: &[u8]) {
    let ran = run(tool, args, false);
    assert_eq!(
        ran.code,
        0,
        "{tool:?} {args:?}: {:?}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(
        ran.stdout,
        expected,
        "{tool:?} {args:?}: {:?}",
        String::from_utf8_lossy(&ran.stdout)
    );
    assert!(ran.stderr.is_empty(), "{tool:?} {args:?}");
}

/// The first table of spec §83 §4, one operand per row: the operand, GNU
/// `basename` of it and GNU `dirname` of it, without the final LF. The
/// operands of the third table (`//usr/lib`, `a//b`, `/a`) are rows here;
/// its suffix row is in SUFFIX_ROWS.
const NAME_ROWS: [(&str, &str, &str); 24] = [
    ("", "", "."),
    ("/", "/", "/"),
    ("//", "/", "/"),
    ("///", "/", "/"),
    ("a", "a", "."),
    ("a/", "a", "."),
    ("a//", "a", "."),
    ("/a", "a", "/"),
    ("/a/", "a", "/"),
    ("//a", "a", "/"),
    ("///a", "a", "/"),
    ("a/b", "b", "a"),
    ("a/b/", "b", "a"),
    ("/a/b//", "b", "/a"),
    ("a/b/c", "c", "a/b"),
    ("a//b/c", "c", "a//b"),
    ("//usr/lib", "lib", "//usr"),
    ("//usr//lib//", "lib", "//usr"),
    (".", ".", "."),
    ("..", "..", "."),
    ("a/.", ".", "a"),
    ("x/..", "..", "x"),
    ("a//b", "b", "a"),
    ("a///b//c///", "c", "a///b"),
];

/// The second table of spec §83 §4 and the suffix row of the third: the
/// operand, the suffix operand, and GNU `basename NAME SUFFIX`.
const SUFFIX_ROWS: [(&str, &str, &str); 5] = [
    ("a.txt", ".txt", "a"),
    (".txt", ".txt", ".txt"),
    ("/x/y.c/", ".c", "y"),
    ("x.c", "", "x.c"),
    ("/", "/", "/"),
];

/// Each result followed by `terminator`, in order.
fn joined<'a>(results: impl Iterator<Item = &'a str>, terminator: u8) -> Vec<u8> {
    let mut out = Vec::new();
    for result in results {
        out.extend(result.as_bytes());
        out.push(terminator);
    }
    out
}

/// AC-1, the names. Promise class: normative compatibility vector; every
/// constant is GNU `basename -a` on the same operands. MEASURED: stdout of
/// one `basename -a` run over every NAME_ROWS operand, and of the same run
/// under `-z`. CLAIMED: each operand's output is its last component, after
/// trailing slashes, followed by LF or by NUL under `-z`. THE GAP: the
/// operands share one run, so a result that depended on its neighbours would
/// show only as a mismatch here; the single-operand form is the `''` and
/// `-z a/b` rows of `basename_option_rows_match_gnu`.
#[test]
fn basename_prints_the_last_component_of_every_table_operand() {
    for (flags, terminator) in [(&["-a"][..], b'\n'), (&["-a", "-z"][..], 0)] {
        let mut args = flags.to_vec();
        args.extend(NAME_ROWS.iter().map(|row| row.0));
        let expected = joined(NAME_ROWS.iter().map(|row| row.1), terminator);
        prints(Tool::Basename, &args, &expected);
    }
}

/// AC-1, the parents. Promise class: normative compatibility vector; every
/// constant is GNU `dirname` on the same operands. MEASURED: stdout of one
/// `dirname` run over every NAME_ROWS operand, and of the same run under
/// `-z`. CLAIMED: each operand's output is its parent prefix, byte for byte,
/// followed by LF or by NUL under `-z`. THE GAP: a tool that rendered a
/// parsed parent would print `/usr` for `//usr/lib` and `a/` or `a` for
/// `a//b`; both are rows here.
#[test]
fn dirname_prints_the_parent_prefix_of_every_table_operand() {
    for (flags, terminator) in [(&[][..], b'\n'), (&["-z"][..], 0)] {
        let mut args = flags.to_vec();
        args.extend(NAME_ROWS.iter().map(|row| row.0));
        let expected = joined(NAME_ROWS.iter().map(|row| row.2), terminator);
        prints(Tool::Dirname, &args, &expected);
    }
}

/// AC-1, the suffixes, and AC-3's first mutation. Promise class: normative
/// compatibility vector; every constant is GNU `basename NAME SUFFIX`.
/// MEASURED: stdout of `basename NAME SUFFIX` and `basename -z NAME SUFFIX`
/// for every SUFFIX_ROWS row. CLAIMED: the suffix is removed from the last
/// component, after its trailing slashes, only when something remains. THE
/// GAP: a tool that removed the suffix before taking the component prints
/// `y.c` for `/x/y.c/`, and one that removed a whole name prints an empty
/// line for `.txt`.
#[test]
fn basename_removes_a_suffix_from_the_last_component() {
    for (name, suffix, result) in SUFFIX_ROWS {
        for (flags, terminator) in [(&[][..], b'\n'), (&["-z"][..], 0)] {
            let mut args = flags.to_vec();
            args.extend([name, suffix]);
            prints(
                Tool::Basename,
                &args,
                &joined([result].into_iter(), terminator),
            );
        }
    }
}

/// AC-1, the frame's option rows, and AC-3's second and third mutations.
/// Promise class: normative compatibility vector; every constant is GNU
/// `basename` on the same argv. MEASURED: stdout per row. CLAIMED: a second
/// operand is the suffix; `-s` takes a suffix and implies `-a`; `-a` makes
/// every operand a name; `-z` ends each result in NUL; options stop at `--`
/// and at the first operand; an option cluster may carry the suffix. THE
/// GAP: a tool that dropped the suffix under `-a` prints `a.c` for
/// `-s .c a.c /x/b.c`, and one that wrote LF under `-z` prints `b` LF for
/// `-z a/b`.
#[test]
fn basename_option_rows_match_gnu() {
    let rows: [(&[&str], &[u8]); 13] = [
        (&["/a/b.txt", ".txt"], b"b\n"),
        (&[".txt", ".txt"], b".txt\n"),
        (&["-s", ".c", "a.c", "/x/b.c"], b"a\nb\n"),
        (&["-a", "x/y", "/z"], b"y\nz\n"),
        (&["-s", "", "a.c"], b"a.c\n"),
        (&[""], b"\n"),
        (&["--", "-a"], b"-a\n"),
        (&["-z", "a/b"], b"b\0"),
        (&["-zs", ".c", "a.c"], b"a\0"),
        (&["-asx", "a.cx", "b"], b"a.c\nb\n"),
        (&["a", "--"], b"a\n"),
        (&["-a", "--", "-z"], b"-z\n"),
        (&["-"], b"-\n"),
    ];
    for (args, expected) in rows {
        prints(Tool::Basename, args, expected);
    }
}

/// AC-1, the frame's dirname rows. Promise class: normative compatibility
/// vector; every constant is GNU `dirname` on the same argv. MEASURED:
/// stdout per row. CLAIMED: every operand is printed in order; `-z` may
/// come before, between or after the operands until `--`. THE GAP: a tool
/// that stopped reading options at the first operand would print `-z` as
/// an operand's parent `.` LF in the `a -z` row.
#[test]
fn dirname_option_rows_match_gnu() {
    let rows: [(&[&str], &[u8]); 8] = [
        (&["a/b", "/c/d", "e"], b"a\n/c\n.\n"),
        (&[""], b".\n"),
        (&["-z", "a/b"], b"a\0"),
        (&["a", "-z"], b".\0"),
        (&["-zz", "a"], b".\0"),
        (&["--", "-z"], b".\n"),
        (&["a", "--", "b"], b".\n.\n"),
        (&["-"], b".\n"),
    ];
    for (args, expected) in rows {
        prints(Tool::Dirname, args, expected);
    }
}

/// AC-2, invalid invocations. Promise class: normative compatibility
/// vector, in two populations. `gnu_rejects` holds argv that GNU 9.7 also
/// rejects: GNU's stdout is empty there, each stderr constant is GNU's first
/// error line on the same argv, and the exit is the tac scheme's 2 where GNU
/// exits 1 (a documented divergence). `ken_refuses` holds argv that GNU
/// accepts: `basename --help` prints usage on stdout and exits 0, and
/// `dirname --zero a` prints `.` NUL and exits 0. The tools refuse them, a
/// documented divergence, so the empty stdout and the stderr constant of
/// each are the tool's own, not GNU vectors. That stderr line takes the
/// form of GNU's line for a long option GNU does not know, such as
/// `basename: unrecognized option '--foo'`. MEASURED: exit code, stdout and
/// stderr per row. CLAIMED: an invalid invocation prints nothing to stdout,
/// names the problem on stderr and exits 2.
#[test]
fn invalid_invocations_exit_2_and_name_the_problem() {
    let gnu_rejects: [(Tool, &[&str], &[u8]); 9] = [
        (Tool::Basename, &[], b"basename: missing operand\n"),
        (Tool::Basename, &["-a"], b"basename: missing operand\n"),
        (
            Tool::Basename,
            &["x", "y", "z"],
            b"basename: extra operand 'z'\n",
        ),
        (
            Tool::Basename,
            &["a", "-s", ".c", "b.c"],
            b"basename: extra operand '.c'\n",
        ),
        (
            Tool::Basename,
            &["-q", "a"],
            b"basename: invalid option -- 'q'\n",
        ),
        (
            Tool::Basename,
            &["-s"],
            b"basename: option requires an argument -- 's'\n",
        ),
        (Tool::Dirname, &[], b"dirname: missing operand\n"),
        (Tool::Dirname, &["-z"], b"dirname: missing operand\n"),
        (
            Tool::Dirname,
            &["-a", "a"],
            b"dirname: invalid option -- 'a'\n",
        ),
    ];
    let ken_refuses: [(Tool, &[&str], &[u8]); 2] = [
        (
            Tool::Basename,
            &["--help"],
            b"basename: unrecognized option '--help'\n",
        ),
        (
            Tool::Dirname,
            &["--zero", "a"],
            b"dirname: unrecognized option '--zero'\n",
        ),
    ];
    for (tool, args, message) in gnu_rejects.into_iter().chain(ken_refuses) {
        let ran = run(tool, args, false);
        assert_eq!(ran.code, 2, "{tool:?} {args:?}");
        assert!(ran.stdout.is_empty(), "{tool:?} {args:?}");
        assert_eq!(
            ran.stderr,
            message,
            "{tool:?} {args:?}: {:?}",
            String::from_utf8_lossy(&ran.stderr)
        );
    }
}

/// AC-2, a failed write. Promise class: normative compatibility vector; 3
/// is the tac scheme's code for a failed console write. MEASURED: the exit
/// code of each tool with stdout on `/dev/full`. CLAIMED: a failed write is
/// reported by exit code 3, not 0.
#[test]
fn a_failed_write_exits_3() {
    for tool in [Tool::Basename, Tool::Dirname] {
        let ran = run(tool, &["a/b"], true);
        assert_eq!(
            ran.code,
            3,
            "{tool:?}: {:?}",
            String::from_utf8_lossy(&ran.stderr)
        );
    }
}
