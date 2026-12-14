//! APP-COREUTILS-TR: `examples/tr/tr.ken` on a real host, through `ken run`.
//!
//! Every expected output is a constant. Each was compared with GNU
//! coreutils 9.7 `LC_ALL=C tr` on the same input with the file as standard
//! input when the row was written; none is computed from the Ken package the
//! tool calls.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// The per-run wall bound. A run here took about 6 s to elaborate and at most
// 25 s in all locally.
const RUN: Duration = Duration::from_secs(120);

// The tool's buffer capacity, `chunk_capacity` in tr.ken.
const CHUNK: usize = 4096;

// The short-read cap for the second run of the squeeze row.
const SHORT: usize = 61;

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/tr/tr.ken")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Runs tr in a fresh directory holding `files`, with `args` as its
/// arguments. `prepare` may change the directory before the run.
/// `read_cap` caps every positioned read at that many octets;
/// `full_stdout` sends stdout to `/dev/full`, so every write to it fails.
fn run_in(
    files: &[(&str, &[u8])],
    prepare: impl FnOnce(&Path),
    args: &[&str],
    read_cap: Option<usize>,
    full_stdout: bool,
) -> Ran {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    for (name, bytes) in files {
        std::fs::write(dir.path().join(name), bytes).unwrap();
    }
    prepare(dir.path());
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
    if let Some(cap) = read_cap {
        command.env("LD_PRELOAD", short_pread_preload(dir.path(), cap));
    }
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
    eprintln!("tr {args:?}: {:?} (watchdog {RUN:?})", started.elapsed());
    Ran {
        code: status.code().expect("tr exited with a code"),
        stdout: if full_stdout {
            Vec::new()
        } else {
            std::fs::read(dir.path().join("stdout")).unwrap()
        },
        stderr: std::fs::read(dir.path().join("stderr")).unwrap(),
    }
}

fn run(files: &[(&str, &[u8])], args: &[&str]) -> Ran {
    run_in(files, |_| {}, args, None, false)
}

// A test-side cap on positioned reads: every `pread`/`pread64` transfers at
// most `cap` octets, so the host returns short chunks without any runtime
// change.
fn short_pread_preload(dir: &Path, cap: usize) -> PathBuf {
    let source = dir.join("short_pread.c");
    let library = dir.join("libshort_pread.so");
    std::fs::write(
        &source,
        r#"#define _GNU_SOURCE
#include <dlfcn.h>
#include <stddef.h>
#include <sys/types.h>
#include <unistd.h>

ssize_t pread(int fd, void *buf, size_t count, off_t offset) {
  static ssize_t (*next)(int, void *, size_t, off_t) = 0;
  if (!next) next = dlsym(RTLD_NEXT, "pread");
  return next(fd, buf, count > CAP ? CAP : count, offset);
}

ssize_t pread64(int fd, void *buf, size_t count, off64_t offset) {
  static ssize_t (*next)(int, void *, size_t, off64_t) = 0;
  if (!next) next = dlsym(RTLD_NEXT, "pread64");
  return next(fd, buf, count > CAP ? CAP : count, offset);
}
"#,
    )
    .unwrap();
    let status = Command::new("cc")
        .arg(format!("-DCAP={cap}"))
        .args(["-shared", "-fPIC", "-o"])
        .arg(&library)
        .arg(&source)
        .arg("-ldl")
        .status()
        .expect("compile the short-pread preload");
    assert!(status.success(), "short-pread preload compilation failed");
    library
}

// One line of the squeeze fixture and its `LC_ALL=C tr -s ab` output: the
// doubled `a` and the doubled `b` each squeeze, and `ab` and `ba`, adjacent
// bytes of the set that differ, stay.
const UNIT: &[u8] = b"xaab bba\n";
const UNIT_SQUEEZED: &[u8] = b"xab ba\n";

// Where the straddling run starts and how long it is. It covers offset 4096,
// the natural read boundary, and offset 4087, a multiple of `SHORT`.
const RUN_START: usize = 4080;
const RUN_LENGTH: usize = 24;

/// Returns the squeeze fixture and its expected `LC_ALL=C tr -s ab` output.
/// 450 units, `x` padding to `RUN_START`, a run of `a` straddling the read
/// boundaries, then 100 more units and a trailing run of `a` at end of file.
fn squeeze_fixture() -> (Vec<u8>, Vec<u8>) {
    let mut input = UNIT.repeat(450);
    let mut expected = UNIT_SQUEEZED.repeat(450);
    let padding = RUN_START - input.len();
    input.extend(std::iter::repeat_n(b'x', padding));
    expected.extend(std::iter::repeat_n(b'x', padding));
    input.extend(std::iter::repeat_n(b'a', RUN_LENGTH));
    expected.push(b'a');
    input.push(b'\n');
    expected.push(b'\n');
    input.extend(UNIT.repeat(100));
    expected.extend(UNIT_SQUEEZED.repeat(100));
    input.extend_from_slice(b"aaa");
    expected.push(b'a');
    (input, expected)
}

/// AC-1. Promise class: normative compatibility vector; the expected bytes
/// are `LC_ALL=C tr -s ab` of the fixture. A run of `a` straddles the first
/// read boundary, at the natural 4096-octet reads and at 61-octet ones.
/// MEASURED: stdout bytes against the expected constant. CLAIMED: the squeeze
/// state carried from one read to the next makes the boundaries invisible.
/// THE GAP: the natural run relies on the host transferring each 4096-octet
/// request in full, which a regular file does, and the capped run on the
/// preload capping every read at 61 octets. A client that reset the state at
/// each read prints a second `a` where the run crosses a boundary.
#[test]
fn squeeze_carries_its_state_across_reads() {
    let (input, expected) = squeeze_fixture();
    assert!(input.len() > CHUNK + UNIT.len());
    let run_bytes = RUN_START..RUN_START + RUN_LENGTH;
    assert!(run_bytes.contains(&CHUNK) && run_bytes.contains(&(SHORT * (CHUNK / SHORT))));
    for cap in [None, Some(SHORT)] {
        let ran = run_in(
            &[("input", &input)],
            |_| {},
            &["-s", "ab", "input"],
            cap,
            false,
        );
        assert_eq!(ran.code, 0, "{:?}", String::from_utf8_lossy(&ran.stderr));
        assert!(ran.stdout == expected, "read cap {cap:?}: stdout differs");
        assert!(ran.stderr.is_empty());
    }
}

/// AC-2. Promise class: normative compatibility vector; each expected output
/// is `LC_ALL=C tr` on the same input. A SET2 shorter than SET1 is extended
/// by its last byte. With `a` repeated in SET1 the last occurrence decides,
/// and its position lies past SET2, so `a` becomes the fill byte `z`. The
/// escape `\n` names LF for deletion. `-s` with two sets translates, then
/// squeezes the bytes of SET2.
#[test]
fn translate_delete_and_translate_squeeze_match_tr() {
    let letters = b"abcabd aab\n";
    let rows: [(&[&str], &[u8], &[u8]); 4] = [
        (&["a-c", "xy"], letters, b"xyyxyd xxy\n"),
        (&["a-ca", "xyz"], letters, b"zyzzyd zzy\n"),
        (&["-d", "\\n"], b"one\ntwo\r\nthree\n", b"onetwo\rthree"),
        (&["-s", "a-c", "xy"], b"aabbccddcc\n", b"xyddy\n"),
    ];
    for (sets, input, expected) in rows {
        let mut args = sets.to_vec();
        args.push("input");
        let ran = run(&[("input", input)], &args);
        assert_eq!(
            ran.code,
            0,
            "{sets:?}: {:?}",
            String::from_utf8_lossy(&ran.stderr)
        );
        assert_eq!(ran.stdout, expected, "{sets:?}");
        assert!(ran.stderr.is_empty(), "{sets:?}");
    }
}

/// Promise class: normative compatibility vector; each expected output is
/// `LC_ALL=C tr` on the same input. A `-` that ends a set is a literal byte,
/// and `\\` and `\t` name backslash and TAB.
#[test]
fn set_syntax_matches_tr() {
    let input = b"a-b\\c\td\n";
    let rows: [(&[&str], &[u8]); 2] = [
        (&["a-", "X_"], b"X_b\\c\td\n"),
        (&["\\\\\\t", "/ "], b"a-b/c d\n"),
    ];
    for (sets, expected) in rows {
        let mut args = sets.to_vec();
        args.push("input");
        let ran = run(&[("input", input)], &args);
        assert_eq!(
            ran.code,
            0,
            "{sets:?}: {:?}",
            String::from_utf8_lossy(&ran.stderr)
        );
        assert_eq!(ran.stdout, expected, "{sets:?}");
    }
}

/// AC-3. Promise class: durable invariant. An empty file prints nothing in
/// every mode, and exits 0.
#[test]
fn empty_file_prints_nothing() {
    for args in [
        &["ab", "xy", "empty"][..],
        &["-d", "ab", "empty"],
        &["-s", "ab", "empty"],
        &["-s", "ab", "xy", "empty"],
    ] {
        let ran = run(&[("empty", b"")], args);
        assert_eq!(
            ran.code,
            0,
            "{args:?}: {:?}",
            String::from_utf8_lossy(&ran.stderr)
        );
        assert!(ran.stdout.is_empty() && ran.stderr.is_empty(), "{args:?}");
    }
}

/// AC-3. Promise class: normative compatibility vector; the exit codes and
/// messages are head's scheme. 2 for an invalid invocation, with the usage
/// line, an invalid set named as given, or an empty SET2 when translating; 1
/// for a missing file or one that opens but cannot be read; 3 when stdout
/// fails.
#[test]
fn exit_codes_follow_the_head_scheme() {
    let files: &[(&str, &[u8])] = &[("a", b"abc\n")];
    for args in [
        &[][..],
        &["ab"],
        &["ab", "a"],
        &["ab", "xy", "a", "b"],
        &["-d", "a"],
        &["-d", "ab", "xy", "a"],
        &["-s", "a"],
        &["-s", "ab", "xy", "a", "b"],
        &["-c", "ab", "a"],
        &["-ds", "ab", "a"],
    ] {
        let ran = run(files, args);
        assert_eq!(ran.code, 2, "{args:?}");
        assert!(ran.stdout.is_empty(), "{args:?}");
        assert_eq!(
            ran.stderr, b"usage: tr [-d | -s] SET1 [SET2] FILE\n",
            "{args:?}"
        );
    }
    for (args, message) in [
        (&["z-a", "x", "a"][..], &b"invalid set: z-a\n"[..]),
        (&["a", "c-b", "a"], b"invalid set: c-b\n"),
        (&["-d", "\\q", "a"], b"invalid set: \\q\n"),
        (&["-s", "a\\", "a"], b"invalid set: a\\\n"),
        (&["ab", "", "a"], b"empty SET2\n"),
        (&["-s", "ab", "", "a"], b"empty SET2\n"),
    ] {
        let ran = run(files, args);
        assert_eq!(ran.code, 2, "{args:?}");
        assert!(ran.stdout.is_empty(), "{args:?}");
        assert_eq!(ran.stderr, message, "{args:?}");
    }
    let missing = run(&[], &["-s", "ab", "missing"]);
    assert_eq!(missing.code, 1);
    assert!(missing.stdout.is_empty());
    assert_eq!(missing.stderr, b"cannot read file: missing\n");

    let make_dir = |dir: &Path| std::fs::create_dir(dir.join("d")).unwrap();
    let directory = run_in(&[], make_dir, &["ab", "xy", "d"], None, false);
    assert_eq!(directory.code, 1);
    assert!(directory.stdout.is_empty());
    assert_eq!(directory.stderr, b"cannot read file: d\n");

    let full = run_in(files, |_| {}, &["ab", "xy", "a"], None, true);
    assert_eq!(full.code, 3, "{:?}", String::from_utf8_lossy(&full.stderr));
}
