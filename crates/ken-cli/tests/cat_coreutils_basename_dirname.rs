//! APP-COREUTILS-BASENAME-DIRNAME: `examples/basename/basename.ken.md` and
//! `examples/dirname/dirname.ken.md` on a real host, through `ken run`.
//!
//! Stdout, stderr and the exit code of every row are constants recorded from
//! GNU coreutils 9.7 `basename` and `dirname` with `LC_ALL=C` on the same
//! argv, not computed from the Ken package the tools call. Only
//! `each_divergence_is_as_stated` has the tools' own answers, and says what
//! GNU does. The operands are those of the three tables in spec §83 §4.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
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
        Tool::Basename => dir.join("../../examples/basename/basename.ken.md"),
        Tool::Dirname => dir.join("../../examples/dirname/dirname.ken.md"),
    }
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Out {
    Kept,
    /// `/dev/full`, which refuses every write.
    Full,
    /// A pipe that nobody reads.
    Gone,
    /// No descriptor 1 at all.
    Closed,
}

/// Runs `tool` with `args` in a fresh empty directory. `posix`: whether
/// `POSIXLY_CORRECT` is set.
fn run(tool: Tool, args: &[&str], out: Out, posix: bool) -> Ran {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let kept = dir.path().join("stdout");
    let stdout = match out {
        Out::Kept | Out::Closed => Stdio::from(File::create(&kept).unwrap()),
        Out::Full => Stdio::from(File::options().write(true).open("/dev/full").unwrap()),
        Out::Gone => Stdio::from(std::io::pipe().unwrap().1),
    };
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    if out == Out::Closed {
        // SAFETY: `close` may be called between fork and exec.
        unsafe {
            command.pre_exec(|| match libc::close(1) {
                0 => Ok(()),
                _ => Err(std::io::Error::last_os_error()),
            });
        }
    }
    match posix {
        true => command.env("POSIXLY_CORRECT", ""),
        false => command.env_remove("POSIXLY_CORRECT"),
    };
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
        stdout: std::fs::read(&kept).unwrap_or_default(),
        stderr: std::fs::read(dir.path().join("stderr")).unwrap(),
    }
}

/// Runs one row and asserts a successful exit, exactly `expected` on stdout,
/// and nothing on stderr.
fn prints(tool: Tool, args: &[&str], expected: &[u8]) {
    ends(tool, args, Out::Kept, false, 0, expected, "");
}

/// Runs one row and asserts its exit code, stdout and stderr.
fn ends(tool: Tool, args: &[&str], out: Out, posix: bool, code: i32, stdout: &[u8], stderr: &str) {
    let ran = run(tool, args, out, posix);
    let text = |octets: &[u8]| octets.escape_ascii().to_string();
    assert_eq!(
        (ran.code, text(&ran.stdout), text(&ran.stderr)),
        (code, text(stdout), text(stderr.as_bytes())),
        "{tool:?} {args:?} {out:?}, POSIXLY_CORRECT: {posix}"
    );
}

/// Runs one row and asserts that it exits 1 with no output, and with `problem`
/// and GNU's hint on stderr.
fn refuses(tool: Tool, args: &[&str], problem: &str) {
    let name = match tool {
        Tool::Basename => "basename",
        Tool::Dirname => "dirname",
    };
    let hint = format!("Try '{name} --help' for more information.");
    let stderr = format!("{name}: {problem}\n{hint}\n");
    ends(tool, args, Out::Kept, false, 1, b"", &stderr);
}

/// Calls `check` for every row, for two at a time: each of them runs a tool.
fn for_each<T: Sync>(rows: &[T], check: impl Fn(&T) + Sync) {
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| {
                while let Some(row) = rows.get(next.fetch_add(1, Ordering::Relaxed)) {
                    check(row);
                }
            });
        }
    });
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
    for_each(&SUFFIX_ROWS, |(name, suffix, result)| {
        for (flags, terminator) in [(&[][..], b'\n'), (&["-z"][..], 0)] {
            let mut args = flags.to_vec();
            args.extend([*name, *suffix]);
            let expected = joined([*result].into_iter(), terminator);
            prints(Tool::Basename, &args, &expected);
        }
    });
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
    let rows: [(&[&str], &[u8]); 18] = [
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
        (&["--multiple", "x/y", "/z"], b"y\nz\n"),
        (&["--suffix=.c", "a.c", "b.c"], b"a\nb\n"),
        (&["--s", ".c", "--z", "a.c"], b"a\0"),
        (&["-s", ".c", "-s", ".d", "a.c", "a.d"], b"a.c\na\n"),
        (&["a--help", "--help"], b"a\n"),
    ];
    for_each(&rows, |(args, expected)| {
        prints(Tool::Basename, args, expected)
    });
}

/// AC-1, the frame's dirname rows. Promise class: normative compatibility
/// vector; every constant is GNU `dirname` on the same argv. MEASURED:
/// stdout per row. CLAIMED: every operand is printed in order; `-z` may
/// come before, between or after the operands until `--`. THE GAP: a tool
/// that stopped reading options at the first operand would print `-z` as
/// an operand's parent `.` LF in the `a -z` row.
#[test]
fn dirname_option_rows_match_gnu() {
    let rows: [(&[&str], &[u8]); 10] = [
        (&["a/b", "/c/d", "e"], b"a\n/c\n.\n"),
        (&[""], b".\n"),
        (&["-z", "a/b"], b"a\0"),
        (&["a", "-z"], b".\0"),
        (&["-zz", "a"], b".\0"),
        (&["--", "-z"], b".\n"),
        (&["a", "--", "b"], b".\n.\n"),
        (&["-"], b".\n"),
        (&["--zero", "a"], b".\0"),
        (&["/a/b", "--z"], b"/a\0"),
    ];
    for_each(&rows, |(args, expected)| {
        prints(Tool::Dirname, args, expected)
    });
    // The first operand ends the options.
    let posix = |args: &[&str], stdout: &[u8]| {
        ends(Tool::Dirname, args, Out::Kept, true, 0, stdout, "");
    };
    posix(&["a", "-z"], b".\n.\n");
    posix(&["-z", "a/b", "--help"], b"a\0.\0");
}

/// AC-2, invalid invocations. Promise class: normative compatibility
/// vector; every constant is GNU's stderr on the same argv, with exit 1 and no
/// output. MEASURED: exit code, stdout and stderr per row. CLAIMED: an invalid
/// invocation prints nothing to stdout, names the problem on stderr and exits
/// 1. THE GAP: the order of two problems in one command line, of which the
/// first counts, has rows in `cat_coreutils_uname` and `cat_coreutils_yes`,
/// whose options the same package reads.
#[test]
fn invalid_invocations_are_refused_as_by_gnu() {
    let basename: [(&[&str], &str); 11] = [
        (&[], "missing operand"),
        (&["-a"], "missing operand"),
        (&["x", "y", "z"], "extra operand 'z'"),
        (&["x", "y", "it's\n"], r"extra operand 'it\'s\n'"),
        (&["a", "-s", ".c", "b.c"], "extra operand '.c'"),
        (&["-q", "a"], "invalid option -- 'q'"),
        (&["-s"], "option requires an argument -- 's'"),
        (&["--suf"], "option '--suffix' requires an argument"),
        (&["--foo"], "unrecognized option '--foo'"),
        (
            &["--zero=1", "a"],
            "option '--zero' doesn't allow an argument",
        ),
        (
            &["--=1"],
            "option '--=1' is ambiguous; possibilities: \
             '--multiple' '--suffix' '--zero' '--help' '--version'",
        ),
    ];
    for_each(&basename, |(args, problem)| {
        refuses(Tool::Basename, args, problem)
    });
    let dirname: [(&[&str], &str); 5] = [
        (&[], "missing operand"),
        (&["-z"], "missing operand"),
        (&["-a", "a"], "invalid option -- 'a'"),
        (&["a", "--foo"], "unrecognized option '--foo'"),
        (
            &["--zero=1", "a"],
            "option '--zero' doesn't allow an argument",
        ),
    ];
    for_each(&dirname, |(args, problem)| {
        refuses(Tool::Dirname, args, problem)
    });
}

/// AC-1b, a failed write. Promise class: normative compatibility vector.
/// MEASURED: the exit code and stderr of each tool with stdout on `/dev/full`,
/// for results and for the help. CLAIMED: a lost output is reported with GNU's
/// message and exit 1. THE GAP: other reasons of the system.
#[test]
fn a_failed_write_is_reported_as_by_gnu() {
    let lost = [
        (
            Tool::Basename,
            "basename: write error: No space left on device\n",
        ),
        (
            Tool::Dirname,
            "dirname: write error: No space left on device\n",
        ),
    ];
    for (tool, message) in lost {
        for args in [&["a/b"][..], &["--help"]] {
            ends(tool, args, Out::Full, false, 1, b"", message);
        }
    }
}

/// Promise class: normative compatibility vector; the tools' own answers, each
/// a stated divergence. GNU has texts of its own for its help and version. It
/// ends by SIGPIPE where the reader has gone. Where stdout is closed it reports
/// `write error: Bad file descriptor` and exits 1.
#[test]
fn each_divergence_is_as_stated() {
    let basename: &[u8] = b"usage: basename NAME [SUFFIX]
   or: basename OPTION... NAME...
Print the last component of each NAME, without the SUFFIX.

  -a, --multiple       take every operand as a NAME
  -s, --suffix=SUFFIX  remove SUFFIX from each result; implies -a
  -z, --zero           end each result with a NUL, not a newline
      --help           print this text
      --version        print the tool's name
";
    let dirname: &[u8] = b"usage: dirname [OPTION]... NAME...
Print each NAME without its last component, or . if it has only one.

  -z, --zero     end each result with a NUL, not a newline
      --help     print this text
      --version  print the tool's name
";
    prints(Tool::Basename, &["--help"], basename);
    prints(
        Tool::Basename,
        &["-a", "--vers", "-q"],
        b"basename (Ken examples)\n",
    );
    prints(Tool::Dirname, &["a", "--h"], dirname);
    prints(Tool::Dirname, &["--version"], b"dirname (Ken examples)\n");
    for tool in [Tool::Basename, Tool::Dirname] {
        ends(tool, &["a/b"], Out::Gone, false, 1, b"", "");
        ends(tool, &["a/b"], Out::Closed, false, 0, b"", "");
    }
}
