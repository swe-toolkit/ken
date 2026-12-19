//! APP-COREUTILS-SHA256SUM: the literate
//! `examples/sha256sum/sha256sum.ken.md` on a real host, through `ken run`.
//!
//! Each row runs the tool in a fresh directory holding `abc` (the octets
//! `abc`), `empty`, `a56` (56 octets `a`, two blocks once padded), `dir`, a
//! directory, and two files holding `x` whose names need escaping:
//! `new<LF>line` and `b\s<CR>c<LF>d`. Every file is at most two blocks, since
//! the interpreter spends seconds on each. The stdout, stderr and exit
//! constants are recorded from GNU coreutils 9.7 `sha256sum` with
//! `LC_ALL=C` on the same argv and files, not computed from the tool, with
//! one exception, the tool's own and a divergence `sha256sum.ken.md`
//! states: options and a missing FILE exit 1 with the usage line.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// A two-block run took about 48 s locally, checking included. The watchdog
// is over twelve times that, to absorb a shared CI runner.
const RUN: Duration = Duration::from_secs(600);

const USAGE: &[u8] = b"usage: sha256sum [--] FILE...\n";

const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
const EMPTY: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
const X: &str = "2d711642b726b04401627ca9fbac32f5c8530fb1903cc4db02258717921a4881";
const A56: &str = "b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a";

fn source() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/sha256sum/sha256sum.ken.md")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Builds the fixture files under `root`.
fn fixture(root: &Path) {
    std::fs::write(root.join("abc"), b"abc").unwrap();
    std::fs::write(root.join("empty"), b"").unwrap();
    std::fs::write(root.join("a56"), [b'a'; 56]).unwrap();
    std::fs::create_dir(root.join("dir")).unwrap();
    std::fs::write(root.join("new\nline"), b"x").unwrap();
    std::fs::write(root.join("b\\s\rc\nd"), b"x").unwrap();
}

/// Runs the tool with `args` in a fresh fixture directory. `full_stdout`
/// sends stdout to `/dev/full`, so every write to it fails.
fn run_with(args: &[&str], full_stdout: bool) -> Ran {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let root = dir.path().join("root");
    std::fs::create_dir(&root).unwrap();
    fixture(&root);
    let stdout = if full_stdout {
        File::options().write(true).open("/dev/full").unwrap()
    } else {
        File::create(dir.path().join("stdout")).unwrap()
    };
    let started = Instant::now();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(source())
        .arg("--")
        .args(args)
        .current_dir(&root)
        .env("LC_ALL", "C")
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
    eprintln!(
        "sha256sum {args:?}: {:?} (watchdog {RUN:?})",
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

/// Asserts the exit code, stdout and stderr of one run.
fn runs(args: &[&str], code: i32, stdout: &[u8], stderr: &[u8]) {
    let ran = run_with(args, false);
    assert_eq!(
        ran.code,
        code,
        "sha256sum {args:?}: {:?}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(
        ran.stdout,
        stdout,
        "sha256sum {args:?}: {:?}",
        String::from_utf8_lossy(&ran.stdout)
    );
    assert_eq!(
        ran.stderr,
        stderr,
        "sha256sum {args:?}: {:?}",
        String::from_utf8_lossy(&ran.stderr)
    );
}

fn line(digest: &str, name: &str) -> String {
    format!("{digest}  {name}\n")
}

#[test]
fn each_file_prints_its_lowercase_digest_two_spaces_and_its_name() {
    let expected = line(ABC, "abc") + &line(EMPTY, "empty");
    runs(&["abc", "empty"], 0, expected.as_bytes(), b"");
}

/// A missing file is named on stderr; the file after it is still digested,
/// and the exit is 1.
#[test]
fn a_missing_file_is_reported_and_the_later_files_digested() {
    runs(
        &["nosuch", "abc"],
        1,
        line(ABC, "abc").as_bytes(),
        b"sha256sum: nosuch: No such file or directory\n",
    );
}

/// 56 octets pad to two blocks: the length field no longer fits in the
/// first.
#[test]
fn a_two_block_file_digests_as_gnu_does() {
    runs(&["a56"], 0, line(A56, "a56").as_bytes(), b"");
}

/// A name holding a backslash, a newline or a carriage return is escaped,
/// and its line begins with a backslash.
#[test]
fn a_name_with_a_newline_or_backslash_is_escaped() {
    let expected =
        format!("\\{}", line(X, "new\\nline")) + &format!("\\{}", line(X, "b\\\\s\\rc\\nd"));
    runs(&["new\nline", "b\\s\rc\nd"], 0, expected.as_bytes(), b"");
}

/// Unreadable names are quoted as GNU quotes them in messages: bare when
/// every octet is safe, in single or double quotes otherwise, and with
/// control octets as `$'...'` runs.
#[test]
fn unreadable_files_are_named_as_gnu_quotes_them() {
    runs(
        &["dir", "no such", "no'such", "a\nb'c", "~x", "#y", "a~"],
        1,
        b"",
        b"sha256sum: dir: Is a directory\n\
          sha256sum: 'no such': No such file or directory\n\
          sha256sum: \"no'such\": No such file or directory\n\
          sha256sum: 'a'$'\\n''b'\\''c': No such file or directory\n\
          sha256sum: '~x': No such file or directory\n\
          sha256sum: '#y': No such file or directory\n\
          sha256sum: a~: No such file or directory\n",
    );
}

/// GNU accepts `--` before the FILEs; `-x` after it is a FILE.
#[test]
fn a_double_dash_ends_the_options() {
    runs(
        &["--", "-x", "abc"],
        1,
        line(ABC, "abc").as_bytes(),
        b"sha256sum: -x: No such file or directory\n",
    );
}

/// The tool's own rows: GNU reads standard input for no FILE or `-`, and
/// supports these options.
#[test]
fn options_and_no_file_exit_1_with_usage() {
    for args in [
        &[][..],
        &["-"],
        &["-b", "abc"],
        &["--tag", "abc"],
        &["abc", "-c"],
    ] {
        runs(args, 1, b"", USAGE);
    }
}

/// With one FILE, GNU 9.7 also prints `sha256sum: write error` and exits 1.
#[test]
fn a_failed_write_exits_1() {
    let ran = run_with(&["abc"], true);
    assert_eq!(ran.code, 1);
    assert_eq!(ran.stderr, b"sha256sum: write error\n");
}
