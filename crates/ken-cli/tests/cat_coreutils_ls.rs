//! APP-COREUTILS-LS: the literate `examples/ls/ls.ken.md` on a real host,
//! through `ken run`.
//!
//! Each row runs the tool in a fresh directory holding the fixture `lsd`
//! (`A`, `b`, `.h` and a directory `d` holding `x`) and an empty directory
//! `e`. The stdout and stderr constants are recorded from GNU coreutils 9.7
//! `ls` with `LC_ALL=C`, stdout not a terminal, on the same fixture and
//! argv, not computed from the tool, with two exceptions, each the tool's
//! own and a divergence `ls.ken.md` states. Options exit 2 with the usage
//! line, where GNU accepts them. A failed write prints
//! `ls: write error` without GNU's reason. The multi-batch listing is built
//! in Rust; it is the sorted names, as GNU prints them.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// One run took about 8 s locally, checking included, and the 1100-entry
// listing about 27 s. A shared CI runner gets four times that.
const RUN: Duration = Duration::from_secs(120);

const USAGE: &[u8] = b"usage: ls [FILE]...\n";

fn source() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/ls/ls.ken.md")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Builds `lsd` and `e` under `root`.
fn fixture(root: &Path) {
    let lsd = root.join("lsd");
    std::fs::create_dir_all(lsd.join("d")).unwrap();
    std::fs::create_dir(root.join("e")).unwrap();
    for name in ["A", "b", ".h", "d/x"] {
        File::create(lsd.join(name)).unwrap();
    }
}

/// Runs the tool with `args` in a fresh directory holding the fixture, after
/// `setup` adds to it. The tool's stdout and stderr files sit beside the
/// fixture. `full_stdout` sends stdout to `/dev/full`, so every write to it
/// fails.
fn run_in(args: &[&str], setup: impl Fn(&Path), full_stdout: bool) -> Ran {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let root = dir.path().join("root");
    std::fs::create_dir(&root).unwrap();
    fixture(&root);
    setup(&root);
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
        .args(args)
        .current_dir(&root)
        .env("LC_ALL", "C")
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
    eprintln!("ls {args:?}: {:?} (watchdog {RUN:?})", started.elapsed());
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

fn run(args: &[&str]) -> Ran {
    run_in(args, |_| {}, false)
}

/// Asserts the exit code, stdout and stderr of one run.
fn check(ran: &Ran, args: &[&str], code: i32, stdout: &[u8], stderr: &[u8]) {
    assert_eq!(
        ran.code,
        code,
        "ls {args:?}: {:?}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(
        ran.stdout,
        stdout,
        "ls {args:?}: {:?}",
        String::from_utf8_lossy(&ran.stdout)
    );
    assert_eq!(
        ran.stderr,
        stderr,
        "ls {args:?}: {:?}",
        String::from_utf8_lossy(&ran.stderr)
    );
}

/// Runs one row and asserts exit 0, exactly `expected` on stdout, and
/// nothing on stderr.
fn lists(args: &[&str], expected: &[u8]) {
    check(&run(args), args, 0, expected, b"");
}

#[test]
fn a_directory_lists_its_names_in_byte_order_without_dot_entries() {
    lists(&["lsd"], b"A\nb\nd\n");
}

#[test]
fn file_operands_come_before_the_directory_sections() {
    lists(
        &["lsd/b", "lsd", "lsd/d"],
        b"lsd/b\n\nlsd:\nA\nb\nd\n\nlsd/d:\nx\n",
    );
    lists(&["lsd/d", "lsd/b", "lsd/A"], b"lsd/A\nlsd/b\n\nlsd/d:\nx\n");
}

#[test]
fn an_empty_directory_prints_nothing_or_its_header() {
    lists(&["e"], b"");
    lists(&["e", "lsd/d"], b"e:\n\nlsd/d:\nx\n");
}

/// A `getdents64` fill holds at most 32768 bytes of records, and a record
/// for an 8-byte name takes 32 bytes, so 1100 entries (35200 bytes) need at
/// least two `readDirectoryBatch` calls.
#[test]
fn a_directory_of_1100_entries_needs_a_second_batch() {
    let names: Vec<String> = (1..=1100).map(|i| format!("f{i:07}")).collect();
    let made = names.clone();
    let ran = run_in(
        &["big"],
        move |root| {
            let big = root.join("big");
            std::fs::create_dir(&big).unwrap();
            for name in &made {
                File::create(big.join(name)).unwrap();
            }
            File::create(big.join(".hidden")).unwrap();
        },
        false,
    );
    let mut expected = Vec::new();
    for name in &names {
        expected.extend_from_slice(name.as_bytes());
        expected.push(b'\n');
    }
    check(&ran, &["big"], 0, &expected, b"");
}

/// AC-2: the missing operand's stderr line, the other operand's listing
/// under its header, and exit 2.
#[test]
fn a_missing_operand_is_reported_and_the_others_listed() {
    let args = ["lsd/nope", "lsd"];
    check(
        &run(&args),
        &args,
        2,
        b"lsd:\nA\nb\nd\n",
        b"ls: cannot access 'lsd/nope': No such file or directory\n",
    );
}

/// `lsd/b` is a file, so `lsd/b/x` does not exist either, and GNU names the
/// cause the kernel gives.
#[test]
fn a_path_through_a_file_is_not_a_directory() {
    let args = ["lsd/b/x"];
    check(
        &run(&args),
        &args,
        2,
        b"",
        b"ls: cannot access 'lsd/b/x': Not a directory\n",
    );
}

#[test]
fn missing_names_are_quoted_as_gnu_quotes_them() {
    for (name, quoted) in [
        ("a b", &b"'a b'"[..]),
        ("it's", &b"\"it's\""[..]),
        ("a'b\"c", &b"'a'\\''b\"c'"[..]),
    ] {
        let mut stderr = b"ls: cannot access ".to_vec();
        stderr.extend_from_slice(quoted);
        stderr.extend_from_slice(b": No such file or directory\n");
        check(&run(&[name]), &[name], 2, b"", &stderr);
    }
}

/// RT-FS-AUTHORITY-ROOT-OPEN AC-4 row 1: with no operand the tool lists
/// the working directory, which holds `e` and `lsd`.
#[test]
fn no_operand_lists_the_working_directory() {
    lists(&[], b"e\nlsd\n");
}

/// RT-FS-AUTHORITY-ROOT-OPEN AC-4 row 2, GNU parity: an empty operand
/// names no file. The capability takes the empty path as the working
/// directory itself, so the tool refuses it before opening anything.
#[test]
fn an_empty_operand_is_reported_as_missing() {
    check(
        &run(&[""]),
        &[""],
        2,
        b"",
        b"ls: cannot access '': No such file or directory\n",
    );
}

/// RT-FS-METADATA-WITHOUT-READ-OPEN AC-2: a FIFO operand is a file operand,
/// and naming it does not wait for a writer.
#[test]
fn a_fifo_operand_prints_its_name_without_waiting_for_a_writer() {
    let args = ["p", "lsd/d"];
    let ran = run_in(
        &args,
        |root| {
            let made = Command::new("mkfifo").arg(root.join("p")).status().unwrap();
            assert!(made.success(), "mkfifo");
        },
        false,
    );
    check(&ran, &args, 0, b"p\n\nlsd/d:\nx\n", b"");
}

#[test]
fn option_spellings_match_gnu() {
    lists(&["--", "lsd/d"], b"x\n");
    let args = ["-"];
    check(
        &run(&args),
        &args,
        2,
        b"",
        b"ls: cannot access '-': No such file or directory\n",
    );
}

/// The tool's own rows: GNU accepts these options.
#[test]
fn options_exit_2_with_usage() {
    for args in [&["-a"][..], &["lsd", "-l"], &["-1", "lsd"], &["--all"]] {
        check(&run(args), args, 2, b"", USAGE);
    }
}

#[test]
fn a_failed_write_exits_2() {
    let ran = run_in(&["lsd"], |_| {}, true);
    assert_eq!(ran.code, 2);
    assert_eq!(ran.stderr, b"ls: write error\n");
}
