//! `Capability.System.IO.foldFile` and `foldStdin` on a real host, through
//! `ken run`.
//!
//! The fixture folds the file named by its argument, or standard input without
//! one, into `Bytes`, appending each chunk, and prints `folded ` and the octets,
//! `unopenable ` and the open's `IOError`, `unreadable `, the reason's
//! `ResourceError` constructor (with the `IOError` a host error carries) and the
//! octets before the failure, or `exceeded `. It exits 0 on every outcome, so
//! each row reads the program's own report: a load or elaboration failure fails
//! the run's status check instead of producing any of these lines.
//!
//! A non-`Bytes` state is witnessed by `examples/wc`, whose `cat_coreutils_wc`
//! rows fold each input into that tool's own tally through the same calls.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// Each `ken run` of this fixture took under 5 s locally, checking included.
// Twelve times that, rounded up to a minute, absorbs a shared CI runner.
const RUN: Duration = Duration::from_secs(60);

// What `foldFile` and `foldStdin` ask for at a time, in octets. A file one octet longer than two
// buffers is read in three chunks.
const CHUNK: usize = 4096;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fold_file_bytes.ken")
}

/// Runs the fixture on `operand` from the grant root `root`; asserts it
/// exits 0 within the watchdog and returns its stdout.
fn fold(root: &Path, operand: &str) -> Vec<u8> {
    run(root, &[operand], Stdio::null(), None)
}

/// Runs the fixture with these arguments, this standard input and, if there is
/// one, this library preloaded.
fn run(root: &Path, args: &[&str], stdin: Stdio, preload: Option<&Path>) -> Vec<u8> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    if let Some(library) = preload {
        command.env("LD_PRELOAD", library);
    }
    let mut child = command
        .arg("run")
        .arg(fixture())
        .arg("--")
        .args(args)
        .current_dir(root)
        .env_remove("RUST_MIN_STACK")
        .stdin(stdin)
        .stdout(File::create(root.join("stdout")).unwrap())
        .stderr(File::create(root.join("stderr")).unwrap())
        .spawn()
        .expect("spawn ken run");
    let started = Instant::now();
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
        "fold_file_bytes {args:?}: {:?} (watchdog {RUN:?})",
        started.elapsed()
    );
    let stderr = std::fs::read_to_string(root.join("stderr")).unwrap();
    assert!(status.success(), "ken run failed: {status:?}; {stderr}");
    std::fs::read(root.join("stdout")).unwrap()
}

fn folded(contents: &[u8]) -> Vec<u8> {
    [b"folded ".as_slice(), contents, b"\n"].concat()
}

fn grant_root() -> tempfile::TempDir {
    tempfile::tempdir_in("/tmp").unwrap()
}

/// Promise class: normative compatibility vector; the reasons are the host's
/// errno for each failure, as `FileUnopenable` and
/// `ResourceError.ResourceHostIO` carry it.
/// MEASURED: a missing path prints `unopenable NotFound`, and a directory
/// `unreadable ResourceHostIO IsDirectory`. On Linux the missing path fails at
/// `withResource`'s open, and the directory opens and fails at the first
/// read: with the body wired to `FileExceeded`, the directory printed
/// `exceeded` and the missing path still `unopenable`. CLAIMED: an open
/// failure fails closed as `FileUnopenable` and a read failure as
/// `FileUnreadable`, never as `FileFolded` with empty contents, and each
/// carries the host's reason. THE GAP: which arm refuses the directory is the
/// host's choice; another host that refuses it at open fails this row's
/// directory line.
#[test]
fn a_missing_path_is_unopenable_and_a_directory_unreadable() {
    let root = grant_root();
    std::fs::create_dir(root.path().join("dir")).unwrap();
    assert_eq!(fold(root.path(), "missing"), b"unopenable NotFound\n");
    assert_eq!(
        fold(root.path(), "dir"),
        b"unreadable ResourceHostIO IsDirectory \n"
    );
}

/// Promise class: durable invariant.
/// MEASURED: a small file with an LF, a NUL, an 0xFF octet and no final LF
/// prints `folded ` and exactly its octets; an empty file prints `folded `
/// and nothing. CLAIMED: `FileFolded` carries the fold over every octet before
/// end of file. THE GAP: one chunk each; the next row covers several.
#[test]
fn a_small_file_folds_to_its_exact_octets() {
    let root = grant_root();
    let small: &[u8] = b"a\nb\x00\xffc";
    std::fs::write(root.path().join("small"), small).unwrap();
    std::fs::write(root.path().join("empty"), b"").unwrap();
    assert_eq!(fold(root.path(), "small"), folded(small));
    assert_eq!(fold(root.path(), "empty"), folded(b""));
}

/// Promise class: durable invariant.
/// MEASURED: a file of two buffers and one octet, every octet distinct from
/// its neighbours across each chunk boundary, prints exactly its octets.
/// CLAIMED: `fold` sees every chunk once, in the file's order. THE GAP: a fold
/// that dropped, repeated or reordered a chunk changes these octets; one that
/// is called with the right chunks but discards them is the small-file row's
/// to catch.
#[test]
fn a_file_of_several_chunks_folds_in_order() {
    let root = grant_root();
    let contents: Vec<u8> = (0..2 * CHUNK + 1).map(|i| (i % 251) as u8).collect();
    assert_ne!(contents[CHUNK - 1], contents[CHUNK]);
    assert_ne!(contents[2 * CHUNK - 1], contents[2 * CHUNK]);
    std::fs::write(root.path().join("chunks"), &contents).unwrap();
    assert_eq!(fold(root.path(), "chunks"), folded(&contents));
}

/// A library in `root` in which `body` stands for the host's reads of `file`, with
/// `next` for the real one and `offset` for where the read begins.
fn changed_reads(root: &Path, body: &str) -> PathBuf {
    let (source, library) = (root.join("reads.c"), root.join("reads.so"));
    let text = format!(
        "#define _GNU_SOURCE\n#include <dlfcn.h>\n#include <errno.h>\n#include <sys/stat.h>\n\
         #include <unistd.h>\n\
         ssize_t read(int fd, void *buf, size_t count) {{\n\
         static ssize_t (*next)(int, void *, size_t) = 0;\n\
         if (!next) next = dlsym(RTLD_NEXT, \"read\");\n\
         struct stat opened, named;\n\
         if (fstat(fd, &opened) || stat(\"file\", &named) || opened.st_ino != named.st_ino ||\n\
         opened.st_dev != named.st_dev) return next(fd, buf, count);\n\
         off_t offset = lseek(fd, 0, SEEK_CUR);\n(void)offset;\n{body}\n}}\n"
    );
    std::fs::write(&source, text).unwrap();
    let status = Command::new("cc")
        .args(["-shared", "-fPIC", "-o"])
        .args([&library, &source])
        .arg("-ldl")
        .status()
        .expect("compile the preload");
    assert!(status.success(), "the preload does not compile");
    library
}

/// Promise class: durable invariant.
/// MEASURED: a file read at most 61 octets at a time folds to exactly its
/// octets, and one whose read at offset 61 fails prints `unreadable`, the
/// reason and the first 61 octets. CLAIMED: a short read is not the end of the
/// input, the next one goes on where it ended, and a failure keeps the state
/// reached. THE GAP: the reads are made short and made to fail by a preload.
#[test]
fn short_reads_fold_whole_and_a_later_failure_keeps_the_state() {
    let root = grant_root();
    let contents: Vec<u8> = (0..200).map(|i| b'a' + i % 26).collect();
    std::fs::write(root.path().join("file"), &contents).unwrap();
    let short = "return next(fd, buf, count > 61 ? 61 : count);";
    let library = changed_reads(root.path(), short);
    let found = run(root.path(), &["file"], Stdio::null(), Some(&library));
    assert_eq!(found, folded(&contents));

    let failing = format!("if (offset == 61) {{ errno = EACCES; return -1; }}\n{short}");
    let library = changed_reads(root.path(), &failing);
    let found = run(root.path(), &["file"], Stdio::null(), Some(&library));
    let expected = [
        b"unreadable ResourceHostIO PermissionDenied ",
        &contents[..61],
        b"\n",
    ]
    .concat();
    assert_eq!(found, expected);
}

/// Promise class: durable invariant.
/// MEASURED: `foldStdin` over an empty input, over a pipe that gives its octets
/// in pieces of different sizes, and over a directory. CLAIMED: it folds every
/// octet once and in order, and a read that fails gives the reason and the
/// state, here the initial one. THE GAP: a failure after some octets is
/// answered by hand in `ken-interp`'s `cat_system_io_fold_stdin`.
#[test]
fn standard_input_folds_to_its_exact_octets() {
    let root = grant_root();
    assert_eq!(run(root.path(), &[], Stdio::null(), None), folded(b""));

    let contents: Vec<u8> = (0..2 * CHUNK + 1).map(|i| (i % 251) as u8).collect();
    let (reader, mut writer) = std::io::pipe().unwrap();
    let pieces = contents.clone();
    let writing = std::thread::spawn(move || {
        for piece in [&pieces[..1], &pieces[1..62], &pieces[62..]] {
            writer.write_all(piece).unwrap();
            writer.flush().unwrap();
            std::thread::sleep(Duration::from_millis(50));
        }
    });
    let found = run(root.path(), &[], reader.into(), None);
    writing.join().unwrap();
    assert_eq!(found, folded(&contents));

    let directory = File::open(root.path()).unwrap();
    assert_eq!(
        run(root.path(), &[], directory.into(), None),
        b"unreadable ResourceHostIO IsDirectory \n"
    );
}
