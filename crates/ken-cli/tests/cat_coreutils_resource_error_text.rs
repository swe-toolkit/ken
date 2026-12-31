//! The words the file tools print for a resource failure that carries no host
//! error, through `ken run` on a real host.
//!
//! Each tool finds the host error with
//! `Capability.System.ErrorText.resource_io_error` and has its own words for
//! `None`. These rows pin those words. They are the tool's own, so they are
//! not compared with GNU: GNU has no such failure.
//!
//! `du` has no row. Its only resource operations are a directory batch and
//! the release of the directory, and the host gives both failures an errno.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

// A run took 16 to 66 s in the other tools' tests on a busy shared machine,
// checking included. The watchdog leaves room for a shared CI runner.
const RUN: Duration = Duration::from_secs(240);

/// Promise class: normative compatibility vector. The words are each tool's
/// documented text for a failure without a cause.
/// MEASURED: the exit code, stdout and stderr of one run in which every
/// read of `f` reports one octet more than was asked for, or, for
/// `tee`, every positioned write to `f` reports none. CLAIMED: the tool
/// prints its own words when `resource_io_error` gives `None`. THE GAP: the
/// host turns the two reports into `InvalidBounds` and `NoProgress`. The
/// other eight causeless failures reach `None` in the catalog function, whose
/// own test has a row for each.
fn causeless(source: &str, args: &[&str], code: i32, stdout: &str, stderr: &str) {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let at = |name: &str| dir.path().join(name);
    std::fs::write(at("f"), "x\n").unwrap();
    std::fs::write(at("stdin"), "x\n").unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(source))
        .arg("--")
        .args(args)
        .current_dir(dir.path())
        .env_remove("RUST_MIN_STACK")
        .env("LD_PRELOAD", miscount_preload(dir.path()))
        .env("KEN_TEST_MISCOUNT", at("f"))
        .stdin(File::open(at("stdin")).unwrap())
        .stdout(File::create(at("stdout")).unwrap())
        .stderr(File::create(at("stderr")).unwrap())
        .spawn()
        .expect("spawn ken run");
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if start.elapsed() > RUN {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("{source} did not finish in {RUN:?}");
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let read = |name: &str| String::from_utf8(std::fs::read(at(name)).unwrap()).unwrap();
    assert_eq!(
        (
            status.code(),
            read("stdout").as_str(),
            read("stderr").as_str()
        ),
        (Some(code), stdout, stderr),
        "{source} {args:?}"
    );
}

// An LD_PRELOAD library that miscounts transfers on the file named by
// KEN_TEST_MISCOUNT, at an offset or in order: a read moves nothing and reports one
// octet more than was asked for, and a write moves nothing and reports that.
fn miscount_preload(dir: &Path) -> PathBuf {
    let source = dir.join("miscount.c");
    let library = dir.join("libmiscount.so");
    std::fs::write(
        &source,
        r#"#define _GNU_SOURCE
#include <dlfcn.h>
#include <stddef.h>
#include <stdlib.h>
#include <sys/stat.h>
#include <sys/types.h>
#include <unistd.h>

static int is_target(int fd) {
  const char *path = getenv("KEN_TEST_MISCOUNT");
  struct stat have, want;
  return path && fstat(fd, &have) == 0 && stat(path, &want) == 0 &&
         have.st_dev == want.st_dev && have.st_ino == want.st_ino;
}

ssize_t read(int fd, void *buf, size_t count) {
  static ssize_t (*next)(int, void *, size_t) = 0;
  if (is_target(fd)) return (ssize_t)count + 1;
  if (!next) next = dlsym(RTLD_NEXT, "read");
  return next(fd, buf, count);
}

ssize_t write(int fd, const void *buf, size_t count) {
  static ssize_t (*next)(int, const void *, size_t) = 0;
  if (is_target(fd)) return 0;
  if (!next) next = dlsym(RTLD_NEXT, "write");
  return next(fd, buf, count);
}

ssize_t pread64(int fd, void *buf, size_t count, off64_t offset) {
  static ssize_t (*next)(int, void *, size_t, off64_t) = 0;
  if (is_target(fd)) return (ssize_t)count + 1;
  if (!next) next = dlsym(RTLD_NEXT, "pread64");
  return next(fd, buf, count, offset);
}

ssize_t pwrite64(int fd, const void *buf, size_t count, off64_t offset) {
  static ssize_t (*next)(int, const void *, size_t, off64_t) = 0;
  if (is_target(fd)) return 0;
  if (!next) next = dlsym(RTLD_NEXT, "pwrite64");
  return next(fd, buf, count, offset);
}
"#,
    )
    .unwrap();
    let status = Command::new("cc")
        .args(["-shared", "-fPIC", "-o"])
        .arg(&library)
        .arg(&source)
        .arg("-ldl")
        .status()
        .expect("compile the miscount preload");
    assert!(status.success(), "miscount preload compilation failed");
    library
}

#[test]
fn base32_words_a_causeless_failure() {
    let words = "base32: read error: Unrecognized error\n";
    causeless("../../examples/base32/base32.ken.md", &["f"], 1, "", words);
}

#[test]
fn base64_words_a_causeless_failure() {
    let words = "base64: read error: Unrecognized error\n";
    causeless("../../examples/base64/base64.ken.md", &["f"], 1, "", words);
}

#[test]
fn cat_words_a_causeless_failure() {
    let words = "cat: f: Unrecognized error\n";
    causeless("../../examples/cat/cat.ken.md", &["f"], 1, "", words);
}

#[test]
fn expand_words_a_causeless_failure() {
    let words = "expand: f: Unrecognized error\n";
    causeless("../../examples/expand/expand.ken.md", &["f"], 1, "", words);
}

#[test]
fn sha256sum_words_a_causeless_failure() {
    let words = "sha256sum: f: Unrecognized error\n";
    causeless(
        "../../examples/sha256sum/sha256sum.ken.md",
        &["f"],
        1,
        "",
        words,
    );
}

#[test]
fn sort_words_a_causeless_failure() {
    let words = "sort: read failed: f: Unrecognized error\n";
    causeless("../../examples/sort/sort.ken.md", &["f"], 2, "", words);
}

#[test]
fn sum_words_a_causeless_failure() {
    let words = "sum: f: cannot read file\n";
    causeless("../../examples/sum/sum.ken", &["f"], 1, "", words);
}

#[test]
fn tac_words_a_causeless_failure() {
    let words = "tac: f: read error: Unrecognized error\n";
    causeless("../../examples/tac/tac.ken", &["f"], 1, "", words);
}

#[test]
fn tee_words_a_causeless_failure() {
    let words = "tee: f: Unrecognized error\n";
    causeless("../../examples/tee/tee.ken.md", &["f"], 1, "x\n", words);
}

#[test]
fn unexpand_words_a_causeless_failure() {
    let words = "unexpand: f: Unrecognized error\n";
    causeless(
        "../../examples/unexpand/unexpand.ken.md",
        &["f"],
        1,
        "",
        words,
    );
}

#[test]
fn wc_words_a_causeless_failure() {
    let words = "wc: f: Unrecognized error\n";
    causeless("../../examples/wc/wc.ken.md", &["f"], 1, "0 0 0 f\n", words);
}
