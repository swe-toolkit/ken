//! APP-COREUTILS-TSORT: `examples/tsort/tsort.ken` on a real host, through
//! `ken run`.
//!
//! Every expected output is a constant. Each was compared with GNU
//! coreutils 9.7 `LC_ALL=C tsort` on the same input when the row was
//! written; none is computed from the Ken package the tool calls.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// The per-run wall bound. Run alone with the debug build, a small row took
// about 11 s, nearly all of it checking the program, and the 40-edge chain
// took 43 s. The bound leaves room for parallel test threads and slower CI
// runners.
const RUN: Duration = Duration::from_secs(300);

// The input file's name in every row, as GNU's messages quote it.
const FILE: &str = "pairs";

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/tsort/tsort.ken")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Runs tsort in a fresh directory holding `files`, with `args` as its
/// arguments. A name ending in `/` is created as a directory instead.
/// `full_stdout` sends stdout to `/dev/full`, so every write to it fails.
fn run_with(files: &[(&str, &[u8])], args: &[&str], full_stdout: bool) -> Ran {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    for (name, bytes) in files {
        match name.strip_suffix('/') {
            Some(directory) => std::fs::create_dir(dir.path().join(directory)).unwrap(),
            None => std::fs::write(dir.path().join(name), bytes).unwrap(),
        }
    }
    let stdout = if full_stdout {
        File::options().write(true).open("/dev/full").unwrap()
    } else {
        File::create(dir.path().join("stdout")).unwrap()
    };
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command
        .arg("run")
        .arg(tool())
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
    eprintln!("tsort {args:?}: {:?} (watchdog {RUN:?})", started.elapsed());
    Ran {
        code: status.code().expect("tsort exited with a code"),
        stdout: if full_stdout {
            Vec::new()
        } else {
            std::fs::read(dir.path().join("stdout")).unwrap()
        },
        stderr: std::fs::read(dir.path().join("stderr")).unwrap(),
    }
}

/// Runs `tsort pairs` with `input` as the file `pairs`.
fn tsort(input: &[u8]) -> Ran {
    run_with(&[(FILE, input)], &[FILE], false)
}

fn assert_ran(ran: &Ran, code: i32, stdout: &[u8], stderr: &[u8], row: &str) {
    assert_eq!(
        String::from_utf8_lossy(&ran.stderr),
        String::from_utf8_lossy(stderr),
        "{row}: stderr"
    );
    assert_eq!(
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(stdout),
        "{row}: stdout"
    );
    assert!(ran.stdout == stdout, "{row}: stdout bytes differ");
    assert!(ran.stderr == stderr, "{row}: stderr bytes differ");
    assert_eq!(ran.code, code, "{row}: exit code");
}

/// GNU's loop report: one block per loop, each member on its own line.
fn loops(blocks: &[&[&str]]) -> Vec<u8> {
    let mut report = Vec::new();
    for block in blocks {
        report.extend_from_slice(format!("tsort: {FILE}: input contains a loop:\n").as_bytes());
        for member in *block {
            report.extend_from_slice(format!("tsort: {member}\n").as_bytes());
        }
    }
    report
}

/// AC-1. Promise class: normative compatibility vector; each expected output
/// is `LC_ALL=C tsort` on the same input. The queue starts in byte order
/// (`c d`, `a b`, `b d` prints `a` before `c`) and a printed token's
/// successors are visited in reverse input order (`b a`, `b c` prints `c`
/// before `a`). A pair `x x` names x and adds no edge. Space, tab and LF
/// separate tokens, and runs of them count once.
#[test]
fn frame_rows_match_gnu() {
    let rows: [(&str, &[u8], &[u8]); 5] = [
        ("chain", b"a b\nb c\n", b"a\nb\nc\n"),
        ("byte-ordered start", b"c d\na b\nb d\n", b"a\nc\nb\nd\n"),
        ("reverse visit", b"b a\nb c\nd d\n", b"b\nd\nc\na\n"),
        ("blanks", b"\t a  b\n\nc\td\n", b"a\nc\nb\nd\n"),
        ("empty", b"", b""),
    ];
    for (row, input, expected) in rows {
        assert_ran(&tsort(input), 0, expected, b"", row);
    }
}

/// AC-1. Promise class: normative compatibility vector. GNU's queue on a
/// wider graph: `n` is enqueued only when its last predecessor `y` is
/// printed, after the byte-ordered start `a b e`; successors of `a` are
/// visited `x` then `m`.
#[test]
fn queue_order_matches_gnu() {
    assert_ran(
        &tsort(b"a m\ne m\na x\ny n\nb y\nm n\nx y\n"),
        0,
        b"a\nb\ne\nx\nm\ny\nn\n",
        b"",
        "queue",
    );
}

/// AC-1. Promise class: normative compatibility vector. The five loop rows
/// the Architect measured on GNU 9.7, each exit 1. The members on stderr are
/// GNU's, and the order on stdout follows GNU's removal of each loop's
/// last-to-first edge. The last two rows print two blocks; in the last, the
/// first edge removed is `c b`.
#[test]
fn loop_rows_match_gnu() {
    let rows: [(&str, &[u8], &[u8], &[&[&str]]); 5] = [
        (
            "two-loop and self pair",
            b"a b\nb a\nc c\n",
            b"c\na\nb\n",
            &[&["a", "b"]],
        ),
        (
            "three-loop",
            b"a b\nb c\nc a\n",
            b"a\nb\nc\n",
            &[&["a", "b", "c"]],
        ),
        (
            "loop after a head",
            b"x a\na b\nb c\nc a\n",
            b"x\na\nb\nc\n",
            &[&["a", "b", "c"]],
        ),
        (
            "two loops",
            b"a b\nb a\nc d\nd c\n",
            b"a\nb\nc\nd\n",
            &[&["a", "b"], &["c", "d"]],
        ),
        (
            "nested loops",
            b"a b\nb c\nc b\nc a\n",
            b"a\nb\nc\n",
            &[&["b", "c"], &["a", "b", "c"]],
        ),
    ];
    for (row, input, expected, blocks) in rows {
        assert_ran(&tsort(input), 1, expected, &loops(blocks), row);
    }
}

/// AC-1. Promise class: normative compatibility vector. How GNU picks a
/// loop's members and first member: the search starts at the first
/// unprinted token in byte order, so a token `a` that only hangs off the
/// loop moves the reported start. Each expected block is GNU's.
#[test]
fn loop_members_follow_gnu_search() {
    let rows: [(&str, &[u8], &[u8], &[&[&str]]); 4] = [
        (
            "start on the loop",
            b"b c\nc d\nd b\n",
            b"b\nc\nd\n",
            &[&["b", "c", "d"]],
        ),
        (
            "sink off b",
            b"b c\nc d\nd b\nb a\n",
            b"c\nd\nb\na\n",
            &[&["c", "d", "b"]],
        ),
        (
            "sink off c",
            b"b c\nc d\nd b\nc a\n",
            b"d\nb\nc\na\n",
            &[&["d", "b", "c"]],
        ),
        (
            "two loops through a",
            b"a b\nb a\na c\nc a\n",
            b"a\nc\nb\n",
            &[&["a", "b"], &["a", "c"]],
        ),
    ];
    for (row, input, expected, blocks) in rows {
        assert_ran(&tsort(input), 1, expected, &loops(blocks), row);
    }
}

/// AC-1. Promise class: normative compatibility vector. GNU's error rows.
#[test]
fn error_rows_match_gnu() {
    assert_ran(
        &tsort(b"a b c\n"),
        1,
        b"",
        b"tsort: pairs: input contains an odd number of tokens\n",
        "odd",
    );
    assert_ran(
        &tsort(b"a\rb\n"),
        1,
        b"",
        b"tsort: pairs: input contains an odd number of tokens\n",
        "CR is part of a token",
    );
    assert_ran(
        &run_with(&[], &["absent"], false),
        1,
        b"",
        b"tsort: absent: No such file or directory\n",
        "missing",
    );
    assert_ran(
        &run_with(&[("pairs/", b"")], &[FILE], false),
        1,
        b"",
        b"tsort: pairs: read error: Is a directory\n",
        "directory",
    );
    let long = "n".repeat(256);
    assert_ran(
        &run_with(&[], &[&long], false),
        1,
        b"",
        format!("tsort: {long}: File name too long\n").as_bytes(),
        "an errno IOError does not name",
    );
}

// APP-COREUTILS-TSORT-DIAGNOSTICS-ONTO-SHELL-ESCAPE AC-1. Promise class for
// each row below: normative compatibility vector. Each expected output is
// GNU coreutils 9.7 `LC_ALL=C tsort FILE` on the same file, and GNU's
// spelling of FILE is the contract: bare when it needs no quotes, quoted
// otherwise. Loop members are printed raw. A change to the quoting rule
// turns a row red; a change elsewhere in the tool does not.

#[test]
fn a_missing_file_that_needs_quotes_is_single_quoted() {
    assert_ran(
        &run_with(&[], &["nope:x"], false),
        1,
        b"",
        b"tsort: 'nope:x': No such file or directory\n",
        "missing nope:x",
    );
}

#[test]
fn a_missing_file_that_needs_no_quotes_is_bare() {
    assert_ran(
        &run_with(&[], &["nope"], false),
        1,
        b"",
        b"tsort: nope: No such file or directory\n",
        "missing nope",
    );
}

#[test]
fn an_odd_token_count_double_quotes_a_file_with_a_single_quote() {
    assert_ran(
        &run_with(&[("it's", b"a b c")], &["it's"], false),
        1,
        b"",
        b"tsort: \"it's\": input contains an odd number of tokens\n",
        "odd it's",
    );
}

#[test]
fn a_loop_report_quotes_the_file_and_not_its_members() {
    assert_ran(
        &run_with(&[("a:b", b"a b\nb a\n")], &["a:b"], false),
        1,
        b"a\nb\n",
        b"tsort: 'a:b': input contains a loop:\ntsort: a\ntsort: b\n",
        "loop a:b",
    );
}

/// AC-1, the frame's long row, at the largest size kept (GAP). Promise
/// class: normative compatibility vector. The chain `i i+1` prints 1 to
/// CHAIN+1 in order. THE GAP: the frame's row has 1000 edges, and GNU prints
/// 1 to 1001. The tool's checks grow with the cube of the token count: run
/// alone, 40 edges took 43 s, 100 edges 454 s, and 300 edges did not finish
/// in 900 s. The README records the GAP.
#[test]
fn chain_prints_in_order() {
    const CHAIN: usize = 40;
    let input: String = (1..=CHAIN).map(|i| format!("{i} {}\n", i + 1)).collect();
    let expected: String = (1..=CHAIN + 1).map(|i| format!("{i}\n")).collect();
    assert_ran(
        &tsort(input.as_bytes()),
        0,
        expected.as_bytes(),
        b"",
        "chain",
    );
}

/// AC-2. Promise class: normative compatibility vector for the tool's exit
/// scheme, which differs from GNU's: usage is 2 and a failed write is 3.
#[test]
fn exit_codes_follow_the_head_scheme() {
    let usage = b"usage: tsort FILE\n";
    let rows: [&[&str]; 6] = [&[], &[FILE, FILE], &["-"], &["--"], &["-x"], &["--help"]];
    for args in rows {
        let ran = run_with(&[(FILE, b"a b\n")], args, false);
        assert_ran(&ran, 2, b"", usage, &format!("usage {args:?}"));
    }
    let full = run_with(&[(FILE, b"a b\n")], &[FILE], true);
    assert_eq!(
        full.code,
        3,
        "full stdout: {:?}",
        String::from_utf8_lossy(&full.stderr)
    );
}
