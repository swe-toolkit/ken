//! APP-COREUTILS-MKDIR: the literate `examples/mkdir/mkdir.ken.md` on a
//! real host, through `ken run`.
//!
//! Each run starts in a fresh directory holding one regular file, `file`,
//! plus any directories the row makes first. A row compares the exit code,
//! stdout, stderr and the directory tree left behind. The expected values
//! were recorded from GNU coreutils 9.7 `mkdir` with `LC_ALL=C` on the same
//! argv and starting tree, not computed from the tool.
#![cfg(target_os = "linux")]

use std::ffi::OsStr;
use std::fs::File;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// A run took about 10 s locally, checking included. The watchdog is many
// times that, to absorb a shared CI runner.
const RUN: Duration = Duration::from_secs(240);

const TRY: &[u8] = b"Try 'mkdir --help' for more information.\n";

fn source() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/mkdir/mkdir.ken.md")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    tree: Vec<Vec<u8>>,
}

/// Every entry below `root`, relative to it, sorted. A directory ends in
/// `/`.
fn tree(root: &Path) -> Vec<Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let mut name = path
                .strip_prefix(root)
                .unwrap()
                .as_os_str()
                .as_bytes()
                .to_vec();
            if std::fs::symlink_metadata(&path).unwrap().is_dir() {
                name.push(b'/');
                out.push(name);
                walk(root, &path, out);
            } else {
                out.push(name);
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

#[derive(Clone, Copy, Debug)]
enum Out {
    Kept,
    /// `/dev/full`, which refuses every write.
    Full,
    /// A pipe that nobody reads.
    Gone,
    /// No descriptor 1 at all.
    Closed,
}

/// Runs the tool with `args` in a fresh directory holding `file` and the
/// directories `pre`.
fn run_with(pre: &[&str], args: &[&[u8]], out: Out) -> Ran {
    let outer = tempfile::tempdir_in("/tmp").unwrap();
    let dir = tempfile::tempdir_in(outer.path()).unwrap();
    let root = dir.path().join("root");
    std::fs::create_dir(&root).unwrap();
    std::fs::write(root.join("file"), b"x").unwrap();
    for made in pre {
        std::fs::create_dir_all(root.join(made)).unwrap();
    }
    let stdout = match out {
        Out::Kept | Out::Closed => Stdio::from(File::create(dir.path().join("stdout")).unwrap()),
        Out::Full => Stdio::from(File::options().write(true).open("/dev/full").unwrap()),
        Out::Gone => Stdio::from(std::io::pipe().unwrap().1),
    };
    let mut ken = Command::new(env!("CARGO_BIN_EXE_ken"));
    if let Out::Closed = out {
        // SAFETY: `close` may be called between fork and exec.
        unsafe {
            ken.pre_exec(|| match libc::close(1) {
                0 => Ok(()),
                _ => Err(std::io::Error::last_os_error()),
            });
        }
    }
    let started = Instant::now();
    let mut child = ken
        .arg("run")
        .arg(source())
        .arg("--")
        .args(args.iter().map(|arg| OsStr::from_bytes(arg)))
        .current_dir(&root)
        .env("LC_ALL", "C")
        .env_remove("POSIXLY_CORRECT")
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(File::create(dir.path().join("stderr")).unwrap())
        .spawn()
        .expect("spawn ken run");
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
    eprintln!("mkdir {args:?}: {:?} (watchdog {RUN:?})", started.elapsed());
    Ran {
        code: status.code().expect("the tool exited with a code"),
        stdout: std::fs::read(dir.path().join("stdout")).unwrap_or_default(),
        stderr: std::fs::read(dir.path().join("stderr")).unwrap(),
        tree: tree(&root),
    }
}

/// Asserts the exit code, stdout, stderr and resulting tree of one run.
fn runs(pre: &[&str], args: &[&[u8]], code: i32, stdout: &[u8], stderr: &[u8], after: &[&[u8]]) {
    let ran = run_with(pre, args, Out::Kept);
    let shown = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    assert_eq!(ran.code, code, "mkdir {args:?}: {:?}", shown(&ran.stderr));
    assert_eq!(
        ran.stdout,
        stdout,
        "mkdir {args:?}: {:?}",
        shown(&ran.stdout)
    );
    assert_eq!(
        ran.stderr,
        stderr,
        "mkdir {args:?}: {:?}",
        shown(&ran.stderr)
    );
    let mut after: Vec<Vec<u8>> = after.iter().map(|entry| entry.to_vec()).collect();
    after.sort();
    assert_eq!(
        ran.tree,
        after,
        "mkdir {args:?}: {:?}",
        ran.tree
            .iter()
            .map(|entry| shown(entry))
            .collect::<Vec<_>>()
    );
}

#[test]
fn a_new_directory_is_made_silently_and_an_existing_one_refused() {
    runs(&[], &[b"a"], 0, b"", b"", &[b"a/", b"file"]);
    runs(
        &["a"],
        &[b"a"],
        1,
        b"",
        b"mkdir: cannot create directory 'a': File exists\n",
        &[b"a/", b"file"],
    );
}

#[test]
fn without_p_a_missing_or_file_parent_is_refused() {
    runs(
        &[],
        &[b"x/y"],
        1,
        b"",
        b"mkdir: cannot create directory 'x/y': No such file or directory\n",
        &[b"file"],
    );
    runs(
        &[],
        &[b"file/z"],
        1,
        b"",
        b"mkdir: cannot create directory 'file/z': Not a directory\n",
        &[b"file"],
    );
}

#[test]
fn p_makes_the_missing_parents_and_accepts_existing_ones() {
    runs(
        &[],
        &[b"-p", b"x/y"],
        0,
        b"",
        b"",
        &[b"file", b"x/", b"x/y/"],
    );
    runs(
        &["x/y"],
        &[b"-p", b"x/y"],
        0,
        b"",
        b"",
        &[b"file", b"x/", b"x/y/"],
    );
}

/// APP-COREUTILS-ABSOLUTE-PATHS, AC-1. Promise class: normative compatibility vector.
///
/// MEASURED: the exit code, stderr and the names in `d` for an operand that is, or passes
/// through, a link, and for operands that end in `.` or `..`. CLAIMED: a link to a directory
/// counts as one on the way and under `-p`, and as an entry that is there without it, as with
/// GNU. THE GAP: a link that is put there while the tool runs.
#[test]
fn links_and_dots_match_gnu() {
    let outer = tempfile::tempdir_in("/tmp").unwrap();
    let missing = "No such file or directory";
    for (args, message, made) in [
        (
            &["link"][..],
            "create directory 'link': File exists",
            &[][..],
        ),
        (&["-p", "link"], "", &[]),
        (&["-p", "link/x/y"], "", &["x"]),
        (&["link/x"], "", &["x"]),
        (
            &["-p", "dangling/x"],
            "create directory 'dangling': File exists",
            &[],
        ),
        (
            &["-p", "loop"],
            "stat 'loop': Too many levels of symbolic links",
            &[],
        ),
        (
            &["-p", "loop/x"],
            "create directory 'loop': Too many levels of symbolic links",
            &[],
        ),
        (&["d/../link/./x"], "", &["x"]),
        (&["d/.."], "create directory 'd/..': File exists", &[]),
        (
            &["none/."],
            &format!("create directory 'none/.': {missing}"),
            &[],
        ),
        (&["-p", "link/x/..", "d/."], "", &["x"]),
    ] {
        let dir = tempfile::tempdir_in(outer.path()).unwrap();
        let root = dir.path().join("root");
        std::fs::create_dir_all(root.join("d")).unwrap();
        for (to, name) in [("d", "link"), ("none", "dangling"), ("loop", "loop")] {
            std::os::unix::fs::symlink(to, root.join(name)).unwrap();
        }
        let ran = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("run")
            .arg(source())
            .arg("--")
            .args(args)
            .current_dir(&root)
            .env("LC_ALL", "C")
            .env_remove("RUST_MIN_STACK")
            .stdin(Stdio::null())
            .output()
            .expect("run mkdir");
        let expected = match message {
            "" => String::new(),
            _ => format!("mkdir: cannot {message}\n"),
        };
        assert_eq!(
            String::from_utf8(ran.stderr).unwrap(),
            expected,
            "mkdir {args:?}"
        );
        let code = i32::from(!message.is_empty());
        assert_eq!(ran.status.code(), Some(code), "mkdir {args:?}");
        let entries = std::fs::read_dir(root.join("d")).unwrap();
        let names: Vec<_> = entries.map(|entry| entry.unwrap().file_name()).collect();
        assert_eq!(names, made, "mkdir {args:?}");
    }
}

/// AC-2: the walk names the prefix that failed. A tool that reports the
/// whole operand prints `'file/z'`.
#[test]
fn p_names_the_prefix_that_is_not_a_directory() {
    runs(
        &[],
        &[b"-p", b"file/z"],
        1,
        b"",
        b"mkdir: cannot create directory 'file': Not a directory\n",
        &[b"file"],
    );
}

/// AC-2: a failed operand does not stop the later ones. A tool that stops
/// at the first failure leaves `b` and `c` unmade.
#[test]
fn a_failed_operand_does_not_stop_the_later_ones() {
    runs(
        &["a"],
        &[b"a", b"b", b"c"],
        1,
        b"",
        b"mkdir: cannot create directory 'a': File exists\n",
        &[b"a/", b"b/", b"c/", b"file"],
    );
}

#[test]
fn pv_announces_each_directory_made() {
    runs(
        &[],
        &[b"-pv", b"p/q/r"],
        0,
        b"mkdir: created directory 'p'\n\
          mkdir: created directory 'p/q'\n\
          mkdir: created directory 'p/q/r'\n",
        b"",
        &[b"file", b"p/", b"p/q/", b"p/q/r/"],
    );
}

#[test]
fn p_walks_dot_and_dot_dot_components_and_trailing_slashes() {
    runs(
        &[],
        &[b"-p", b"a/./b/../c"],
        0,
        b"",
        b"",
        &[b"a/", b"a/b/", b"a/c/", b"file"],
    );
    runs(
        &[],
        &[b"-pv", b"a/./b/../c"],
        0,
        b"mkdir: created directory 'a'\n\
          mkdir: created directory 'a/./b'\n\
          mkdir: created directory 'a/./b/../c'\n",
        b"",
        &[b"a/", b"a/b/", b"a/c/", b"file"],
    );
    runs(&[], &[b"-p", b"x/"], 0, b"", b"", &[b"file", b"x/"]);
    runs(&[], &[b"y//"], 0, b"", b"", &[b"file", b"y/"]);
}

/// A name of 255 bytes, the usual NAME_MAX, and a 248-byte `-p` path with
/// `.` and `..` components. Parsing a path once cost time exponential in
/// its length, and a 35-byte operand outran the watchdog, so this row fails
/// by timeout if that returns.
#[test]
fn long_operands_are_made_within_the_watchdog() {
    let run = |byte: u8, len: usize| vec![byte; len];
    let (a, b, c, d) = (run(b'a', 60), run(b'b', 60), run(b'c', 60), run(b'd', 60));
    let name = run(b'n', 255);
    let join = |parts: &[&[u8]]| parts.concat();
    let deep = join(&[&a, b"/./", &b, b"/../", &c, b"/", &d]);
    let announced = |path: &[u8]| join(&[b"mkdir: created directory '", path, b"'\n"]);
    let stdout = join(&[
        &announced(&name),
        &announced(&a),
        &announced(&join(&[&a, b"/./", &b])),
        &announced(&join(&[&a, b"/./", &b, b"/../", &c])),
        &announced(&deep),
    ]);
    let tree = [
        join(&[&a, b"/"]),
        join(&[&a, b"/", &b, b"/"]),
        join(&[&a, b"/", &c, b"/"]),
        join(&[&a, b"/", &c, b"/", &d, b"/"]),
        b"file".to_vec(),
        join(&[&name, b"/"]),
    ];
    let after: Vec<&[u8]> = tree.iter().map(Vec::as_slice).collect();
    runs(&[], &[b"-pv", &name, &deep], 0, &stdout, b"", &after);
}

#[test]
fn the_empty_name_the_working_directory_and_the_root_are_refused() {
    runs(
        &[],
        &[b""],
        1,
        b"",
        b"mkdir: cannot create directory '': No such file or directory\n",
        &[b"file"],
    );
    runs(
        &[],
        &[b"."],
        1,
        b"",
        b"mkdir: cannot create directory '.': File exists\n",
        &[b"file"],
    );
    runs(
        &[],
        &[b"/"],
        1,
        b"",
        b"mkdir: cannot create directory '/': File exists\n",
        &[b"file"],
    );
}

#[test]
fn no_operand_and_an_unknown_option_exit_1_with_the_try_line() {
    let missing = [b"mkdir: missing operand\n".as_slice(), TRY].concat();
    runs(&[], &[], 1, b"", &missing, &[b"file"]);
    let invalid = [b"mkdir: invalid option -- 'x'\n".as_slice(), TRY].concat();
    runs(&[], &[b"-x"], 1, b"", &invalid, &[b"file"]);
    // An unknown option after an operand still ends the run before any
    // directory is made.
    let invalid = [b"mkdir: invalid option -- 'x'\n".as_slice(), TRY].concat();
    runs(&[], &[b"a", b"-vx"], 1, b"", &invalid, &[b"file"]);
}

/// Promise class: normative compatibility vector, recorded from GNU 9.7.
#[test]
fn long_options_match_gnu() {
    let made = b"mkdir: created directory 'x'\nmkdir: created directory 'x/y'\n";
    let after: [&[u8]; 3] = [b"file", b"x/", b"x/y/"];
    runs(&[], &[b"--parents", b"x/y"], 0, b"", b"", &after);
    runs(&[], &[b"x/y", b"--p", b"--verb"], 0, made, b"", &after);
    for (option, problem) in [
        (
            "--parents=1",
            "option '--parents' doesn't allow an argument",
        ),
        (
            "--v",
            "option '--v' is ambiguous; possibilities: '--verbose' '--version'",
        ),
        ("--foo", "unrecognized option '--foo'"),
    ] {
        let refused = [b"mkdir: ", problem.as_bytes(), b"\n", TRY].concat();
        runs(
            &[],
            &[b"a", option.as_bytes()],
            1,
            b"",
            &refused,
            &[b"file"],
        );
    }
}

/// Promise class: normative compatibility vector, recorded from GNU 9.7. The
/// first DIR ends the options then.
#[test]
fn posixly_correct_ends_the_options_at_the_first_operand() {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let root = dir.path().join("root");
    std::fs::create_dir(&root).unwrap();
    let ran = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(source())
        .args(["--", "-v", "a", "-p"])
        .current_dir(&root)
        .env("POSIXLY_CORRECT", "")
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null())
        .output()
        .expect("run mkdir");
    let made = "mkdir: created directory 'a'\nmkdir: created directory '-p'\n";
    assert_eq!(String::from_utf8_lossy(&ran.stderr), "");
    assert_eq!(String::from_utf8_lossy(&ran.stdout), made);
    assert_eq!(ran.status.code(), Some(0));
    assert_eq!(tree(&root), [b"-p/".to_vec(), b"a/".to_vec()]);
}

/// Promise class: normative compatibility vector, for what the tool itself says. The
/// page states each of these differences from GNU, which has the options of the
/// mode, names them where a short start fits several, and has texts of its own.
/// It is ended by SIGPIPE where the reader has gone, and reports `Bad file
/// descriptor`, with exit 1, where stdout is closed.
#[test]
fn each_divergence_is_as_stated() {
    for (option, problem) in [
        ("-m", "invalid option -- 'm'"),
        ("-Z", "invalid option -- 'Z'"),
        ("--mode=755", "unrecognized option '--mode=755'"),
        ("--context", "unrecognized option '--context'"),
        (
            "--=",
            "option '--=' is ambiguous; possibilities: \
             '--parents' '--verbose' '--help' '--version'",
        ),
    ] {
        let refused = [b"mkdir: ", problem.as_bytes(), b"\n", TRY].concat();
        runs(
            &[],
            &[option.as_bytes(), b"a"],
            1,
            b"",
            &refused,
            &[b"file"],
        );
    }
    let help: &[u8] = b"usage: mkdir [OPTION]... DIR...
Make each DIR, which must not be there yet.

  -p, --parents  make missing parents too, accept an existing directory
  -v, --verbose  print a line for each directory that was made
      --help     print this text
      --version  print the tool's name
";
    runs(&[], &[b"a", b"--help"], 0, help, b"", &[b"file"]);
    runs(
        &[],
        &[b"--vers"],
        0,
        b"mkdir (Ken examples)\n",
        b"",
        &[b"file"],
    );
    for (out, code) in [(Out::Gone, 1), (Out::Closed, 0)] {
        let ran = run_with(&[], &[b"-v", b"a", b"b"], out);
        assert_eq!(ran.code, code, "{out:?}");
        assert_eq!(String::from_utf8_lossy(&ran.stderr), "", "{out:?}");
        let after = [b"a/".to_vec(), b"b/".to_vec(), b"file".to_vec()];
        assert_eq!(ran.tree, after, "{out:?}");
    }
}

#[test]
fn a_double_dash_ends_the_options() {
    runs(&[], &[b"-p", b"--", b"-v"], 0, b"", b"", &[b"-v/", b"file"]);
}

/// AC-3: a failure quotes the name in the locale style. Shell-escape
/// quoting, as `sha256sum` uses, writes `"it's/q"` and `'n'$'\n''l/q'`.
#[test]
fn failures_quote_the_name_in_the_locale_style() {
    runs(
        &[],
        &[
            b"it's/q",
            b"n\nl/q",
            b"a\\b/q",
            b"\xc3\xa9/q",
            b"\x01/q",
            b"a b\"$?/q",
        ],
        1,
        b"",
        b"mkdir: cannot create directory 'it\\'s/q': No such file or directory\n\
          mkdir: cannot create directory 'n\\nl/q': No such file or directory\n\
          mkdir: cannot create directory 'a\\\\b/q': No such file or directory\n\
          mkdir: cannot create directory '\\303\\251/q': No such file or directory\n\
          mkdir: cannot create directory '\\001/q': No such file or directory\n\
          mkdir: cannot create directory 'a b\"$?/q': No such file or directory\n",
        &[b"file"],
    );
}

/// A `-v` line quotes the name as a shell word, unlike a failure.
#[test]
fn v_lines_quote_the_name_as_a_shell_word() {
    runs(
        &[],
        &[b"-v", b"n\nl", b"it's", b"\x01'x", b"a'b\"c", b"a"],
        0,
        b"mkdir: created directory 'n'$'\\n''l'\n\
          mkdir: created directory \"it's\"\n\
          mkdir: created directory ''$'\\001'\\''x'\n\
          mkdir: created directory 'a'\\''b\"c'\n\
          mkdir: created directory 'a'\n",
        b"",
        &[b"\x01'x/", b"a/", b"a'b\"c/", b"file", b"it's/", b"n\nl/"],
    );
}

/// An apostrophe alone does not put a name in double quotes: GNU allows
/// them only if every other byte is one of a fixed set. `*` and `(` are not
/// in it, and a space is.
///
/// Promise class: normative compatibility vector, recorded from GNU 9.7.
#[test]
fn v_lines_use_double_quotes_only_where_gnu_does() {
    runs(
        &[],
        &[b"-v", b"it's*", b"it's(b", b"it's a"],
        0,
        b"mkdir: created directory 'it'\\''s*'\n\
          mkdir: created directory 'it'\\''s(b'\n\
          mkdir: created directory \"it's a\"\n",
        b"",
        &[b"file", b"it's a/", b"it's(b/", b"it's*/"],
    );
}

/// A failed `-v` write is reported once, at the end, after every directory
/// is made, with the C library's reason, as GNU does.
#[test]
fn a_failed_v_write_exits_1_after_making_every_directory() {
    let ran = run_with(&[], &[b"-v", b"a", b"b"], Out::Full);
    assert_eq!(ran.code, 1);
    assert_eq!(
        String::from_utf8_lossy(&ran.stderr),
        "mkdir: write error: No space left on device\n"
    );
    assert_eq!(
        ran.tree,
        vec![b"a/".to_vec(), b"b/".to_vec(), b"file".to_vec()]
    );
}

/// GNU forgets why a write failed when a message on stderr follows the last
/// lost line, and then gives no reason.
///
/// Promise class: normative compatibility vector, recorded from GNU 9.7.
#[test]
fn a_message_after_the_last_lost_line_drops_the_reason() {
    let exists = "mkdir: cannot create directory 'a': File exists\n";
    let known = "mkdir: write error: No space left on device\n";
    let dropped = "mkdir: write error\n";
    let rows: [(&[&[u8]], &str); 3] = [
        (&[b"-v", b"b", b"a"], dropped),
        (&[b"-v", b"b", b"a", b"c"], known),
        (&[b"-v", b"a", b"b"], known),
    ];
    for (args, last) in rows {
        let ran = run_with(&["a"], args, Out::Full);
        assert_eq!(ran.code, 1, "mkdir {args:?}");
        assert_eq!(
            String::from_utf8_lossy(&ran.stderr),
            format!("{exists}{last}"),
            "mkdir {args:?}"
        );
        let made = |name: &[u8]| ran.tree.contains(&[name, b"/"].concat());
        assert!(args[1..].iter().all(|name| made(name)), "mkdir {args:?}");
    }
}
