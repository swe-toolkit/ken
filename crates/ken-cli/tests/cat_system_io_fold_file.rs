//! `Capability.System.IO.foldFile` on a real host, through `ken run`.
//!
//! The fixture folds the file named by its argument into `Bytes`, appending
//! each chunk, and prints `folded ` and the octets, `unopenable ` and the
//! open's `IOError`, `unreadable ` and the reason's `ResourceError`
//! constructor (with the `IOError` a host error carries), or `exceeded`. It exits 0 on every outcome, so each row reads the program's
//! own report: a load or elaboration failure fails the run's status check
//! instead of producing any of these lines.
//!
//! A non-`Bytes` state is witnessed by `examples/wc`, whose `cat_coreutils_wc`
//! rows fold each file into `Data.Text.Lines.Counts` through the same call.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// Each `ken run` of this fixture took under 5 s locally, checking included.
// Twelve times that, rounded up to a minute, absorbs a shared CI runner.
const RUN: Duration = Duration::from_secs(60);

// `foldFile`'s client buffer, in octets. A file one octet longer than two
// buffers is read in three chunks.
const CHUNK: usize = 4096;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fold_file_bytes.ken")
}

/// Runs the fixture on `operand` from the grant root `root`; asserts it
/// exits 0 within the watchdog and returns its stdout.
fn fold(root: &Path, operand: &str) -> Vec<u8> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(fixture())
        .arg("--")
        .arg(operand)
        .current_dir(root)
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null())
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
        "fold_file_bytes {operand}: {:?} (watchdog {RUN:?})",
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
        b"unreadable ResourceHostIO IsDirectory\n"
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
/// CLAIMED: `fold` sees every chunk once, in offset order. THE GAP: a fold
/// that dropped, repeated or reordered a chunk changes these octets; one that
/// is called with the right chunks but discards them is the small-file row's
/// to catch.
#[test]
fn a_file_of_several_chunks_folds_in_offset_order() {
    let root = grant_root();
    let contents: Vec<u8> = (0..2 * CHUNK + 1).map(|i| (i % 251) as u8).collect();
    assert_ne!(contents[CHUNK - 1], contents[CHUNK]);
    assert_ne!(contents[2 * CHUNK - 1], contents[2 * CHUNK]);
    std::fs::write(root.path().join("chunks"), &contents).unwrap();
    assert_eq!(fold(root.path(), "chunks"), folded(&contents));
}
