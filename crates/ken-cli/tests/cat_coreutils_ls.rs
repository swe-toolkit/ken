//! APP-COREUTILS-LS: the literate `examples/ls/ls.ken.md` on a real host,
//! through `ken run`.
//!
//! Each row runs the tool in a fresh directory holding the fixture `lsd`
//! (`A`, `b`, `.h` and a directory `d` holding `x`) and an empty directory
//! `e`. The stdout and stderr constants are recorded from GNU coreutils 9.7
//! `ls` with `LC_ALL=C`, stdout not a terminal, on the same fixture and
//! argv, not computed from the tool. The multi-batch listing is built in Rust;
//! it is the sorted names, as GNU prints them. The rows for the options are in
//! `cat_coreutils_ls_options.rs`.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// One run took about 8 s locally, checking included, and the 1100-entry
// listing about 27 s. A shared CI runner gets four times that.
const RUN: Duration = Duration::from_secs(120);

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
    for closed in ["sl", "shut", "shut2", "blind"].map(|name| root.join(name)) {
        if closed.exists() {
            // So that the fixture can be removed.
            std::fs::set_permissions(&closed, PermissionsExt::from_mode(0o700)).unwrap();
        }
    }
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

/// Runs `ls -- NAME` on a name that does not exist and asserts GNU 9.7's
/// line for it, `NAME` spelled `quoted`.
fn missing(name: &str, quoted: &[u8]) {
    let mut stderr = b"ls: cannot access ".to_vec();
    stderr.extend_from_slice(quoted);
    stderr.extend_from_slice(b": No such file or directory\n");
    let args = ["--", name];
    check(&run(&args), &args, 2, b"", &stderr);
}

// APP-COREUTILS-DIAGNOSTICS-ONTO-SHELL-ESCAPE AC-1. Promise class for each
// `missing_*` row below: normative compatibility vector. The spelling is
// what GNU coreutils 9.7 `ls -- NAME` printed with `LC_ALL=C`, and GNU's
// spelling is the contract. ls always quotes, so a name `sha256sum` prints
// bare still gets quotes here. A change to the quoting rule turns a row red;
// a change elsewhere in the tool does not.

#[test]
fn missing_abc_is_single_quoted() {
    missing("abc", b"'abc'");
}

#[test]
fn missing_a_hash_is_single_quoted() {
    missing("a#", b"'a#'");
}

#[test]
fn missing_a_colon_b_is_single_quoted() {
    missing("a:b", b"'a:b'");
}

#[test]
fn missing_its_is_double_quoted() {
    missing("it's", b"\"it's\"");
}

/// `(` is not safe inside double quotes, so the single quote is escaped
/// inside single quotes instead.
#[test]
fn missing_x_quote_paren_escapes_the_quote_in_single_quotes() {
    missing("x'(", b"'x'\\''('");
}

/// A control octet is written as a `$'...'` run, as GNU writes it.
/// Promise class: normative compatibility vector; the spelling is GNU
/// coreutils 9.7 `ls -- NAME` output with `LC_ALL=C`.
#[test]
fn missing_name_with_a_newline_writes_a_dollar_run() {
    missing("a\nb", b"'a'$'\\n''b'");
}

/// `sl` may not be read, and nothing below `shut` may be looked at. The operand
/// that cannot be reached is reported first, and the directory that cannot be
/// opened in its place among the listings. `cannot open directory` quotes with
/// the same rule as `cannot access`: `sl` is a name `sha256sum` would print bare.
/// Promise class: normative compatibility vector (GNU coreutils 9.7).
#[test]
fn a_closed_directory_differs_from_one_that_cannot_be_reached() {
    let args = ["sl", "shut/x", "lsd/d", "lsd/b"];
    let ran = run_in(
        &args,
        |root| {
            for (name, mode) in [("sl", 0o300), ("shut", 0o600)] {
                std::fs::create_dir(root.join(name)).unwrap();
                File::create(root.join(name).join("x")).unwrap();
                std::fs::set_permissions(root.join(name), PermissionsExt::from_mode(mode)).unwrap();
            }
        },
        false,
    );
    check(
        &ran,
        &args,
        2,
        b"lsd/b\n\nlsd/d:\nx\n",
        b"ls: cannot access 'shut/x': Permission denied\n\
          ls: cannot open directory 'sl': Permission denied\n",
    );
}

/// `shut` may be read and not searched, and `blind` neither. A last `/.` looks into
/// the directory, so neither can be reached by such a name.
/// Promise class: normative compatibility vector (GNU coreutils 9.7).
#[test]
fn a_dot_below_a_closed_directory_cannot_be_reached() {
    let setup = |root: &Path| {
        for (name, mode) in [("shut", 0o600), ("blind", 0o200)] {
            std::fs::create_dir(root.join(name)).unwrap();
            File::create(root.join(name).join("x")).unwrap();
            std::fs::set_permissions(root.join(name), PermissionsExt::from_mode(mode)).unwrap();
        }
    };
    let args = ["shut", "blind"];
    check(
        &run_in(&args, setup, false),
        &args,
        2,
        b"shut:\nx\n",
        b"ls: cannot open directory 'blind': Permission denied\n",
    );
    let args = ["shut/.", "blind/."];
    check(
        &run_in(&args, setup, false),
        &args,
        2,
        b"",
        b"ls: cannot access 'shut/.': Permission denied\n\
          ls: cannot access 'blind/.': Permission denied\n",
    );
}

/// Runs the tool beside a file `f`, a directory `dir` that holds `x`, and the
/// directories `shut` and `shut2`, which may not be read. Exit 2.
fn beside_closed_directories(args: &[&str], stdout: &[u8], stderr: &[&str]) {
    let setup = |root: &Path| {
        File::create(root.join("f")).unwrap();
        std::fs::create_dir(root.join("dir")).unwrap();
        File::create(root.join("dir/x")).unwrap();
        for name in ["shut", "shut2"] {
            let path = root.join(name);
            std::fs::create_dir(&path).unwrap();
            std::fs::set_permissions(&path, PermissionsExt::from_mode(0o000)).unwrap();
        }
    };
    let stderr: String = stderr.iter().map(|line| format!("ls: {line}\n")).collect();
    check(
        &run_in(args, setup, false),
        args,
        2,
        stdout,
        stderr.as_bytes(),
    );
}

const SHUT: &str = "cannot open directory 'shut': Permission denied";
const SHUT2: &str = "cannot open directory 'shut2': Permission denied";
const NOPE: &str = "cannot access 'nope': No such file or directory";

/// Promise class: normative compatibility vector. The blank line after the files comes
/// if an operand is a directory, also if none of the directories can be opened.
#[test]
fn a_closed_directory_brings_the_blank_line_after_the_files() {
    let row = beside_closed_directories;
    row(&["f", "shut"], b"f\n\n", &[SHUT]);
    row(&["shut", "f"], b"f\n\n", &[SHUT]);
    row(&["f", "shut", "shut2"], b"f\n\n", &[SHUT, SHUT2]);
    row(&["f", "shut", "dir"], b"f\n\ndir:\nx\n", &[SHUT]);
    row(&["f", "nope"], b"f\n", &[NOPE]);
}

/// Promise class: normative compatibility vector. Without a file, a closed directory
/// brings no blank line.
#[test]
fn a_closed_directory_brings_no_blank_line_without_files() {
    let row = beside_closed_directories;
    row(&["shut", "dir"], b"dir:\nx\n", &[SHUT]);
    row(&["dir", "shut"], b"dir:\nx\n", &[SHUT]);
    row(&["shut", "shut2"], b"", &[SHUT, SHUT2]);
    row(&["nope", "shut"], b"", &[NOPE, SHUT]);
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

/// The rows of `cat_coreutils_ls_options.rs` state what the system says of a file. Here the
/// real system says it. Promise class: durable invariant. MEASURED: one line of `ls -lnis` with
/// the time in seconds, and the total, against the attributes that `std::fs` reads. CLAIMED:
/// each column shows the attribute of its name.
#[test]
fn a_long_listing_describes_the_real_files() {
    let expected = std::cell::RefCell::new(String::new());
    let args = ["-lnis", "--time-style=+%s", "one"];
    let ran = run_in(
        &args,
        |root| {
            let folder = root.join("one");
            std::fs::create_dir(&folder).unwrap();
            let path = folder.join("f");
            std::fs::write(&path, vec![b'x'; 12345]).unwrap();
            std::fs::hard_link(&path, root.join("another_name")).unwrap();
            std::fs::set_permissions(&path, PermissionsExt::from_mode(0o4751)).unwrap();
            let seen = path.metadata().unwrap();
            let blocks = seen.blocks().div_ceil(2);
            *expected.borrow_mut() = format!(
                "total {blocks}\n{} {blocks} -rwsr-x--x 2 {} {} 12345 {} f\n",
                seen.ino(),
                seen.uid(),
                seen.gid(),
                seen.mtime(),
            );
        },
        false,
    );
    check(&ran, &args, 0, expected.borrow().as_bytes(), b"");
}

/// Promise class: normative compatibility vector; GNU's message and exit
/// code, with the C library's reason.
#[test]
fn a_failed_write_exits_2() {
    let ran = run_in(&["lsd"], |_| {}, true);
    assert_eq!(ran.code, 2);
    assert_eq!(
        String::from_utf8_lossy(&ran.stderr),
        "ls: write error: No space left on device\n"
    );
}

/// Promise class: normative compatibility vector (GNU coreutils 9.7). A name of
/// 256 octets gives ENAMETOOLONG, which `IOError` does not name, so a tool
/// with its own table of the named causes has no text for it.
#[test]
fn an_errno_without_a_name_has_the_c_librarys_reason() {
    let long = "n".repeat(256);
    check(
        &run(&[&long]),
        &[&long],
        2,
        b"",
        format!("ls: cannot access '{long}': File name too long\n").as_bytes(),
    );
}
