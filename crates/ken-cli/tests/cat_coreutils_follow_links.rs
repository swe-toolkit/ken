//! APP-COREUTILS-FOLLOW-LINKS: the coreutils tools on symbolic links, one table
//! for all of them.
//!
//! Each row names its tool. What a tool prints, how it exits and which files it
//! changes is what GNU coreutils 9.7 did with `LC_ALL=C` for the same arguments
//! and files, recorded as constants; no test runs a GNU program. Two things are
//! the tools' own: every tool but `cat` refuses a link that leaves the working
//! directory, where GNU follows it, and some tools report every file that they
//! cannot open as `cannot read file: NAME`.
//!
//! A tool is checked once. Then a forked child runs each of its rows on the real
//! host, with the library function behind `ken run`.
#![cfg(target_os = "linux")]

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ken_elaborator::modules::{discover_source_path, SourcePathKind};
use ken_elaborator::{ElabEnv, ElabResult};

// One row in a forked child, without the checking. After a row that is killed the
// later ones do not run. The longest took 41 s, for `sha256sum` on a loaded
// machine; most take 2 s.
const ROW: Duration = Duration::from_secs(240);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these
// rows run on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

/// A tool, its arguments, the exit code, stdout, stderr, and what has changed:
/// `NAME TEXT` for a file that is new or has another text, and `-NAME` for a name
/// that has gone.
type Row = (
    &'static str,
    &'static str,
    i32,
    &'static str,
    &'static str,
    &'static [&'static str],
);

/// A file, a path through a link to a folder, a link that leads nowhere, one that
/// leads to itself, and one that leaves the working directory.
const READING: &[Row] = &[
    ("base32", "l", 0, "MEQGECQ=\n", "", &[]),
    ("base32", "ld/f", 0, "MEQGECQ=\n", "", &[]),
    (
        "base32",
        "dl",
        1,
        "",
        "base32: dl: No such file or directory\n",
        &[],
    ),
    (
        "base32",
        "loop",
        1,
        "",
        "base32: loop: Too many levels of symbolic links\n",
        &[],
    ),
    (
        "base32",
        "away",
        1,
        "",
        "base32: away: Capability denied\n",
        &[],
    ),
    ("base64", "l", 0, "YSBiCg==\n", "", &[]),
    ("base64", "ld/f", 0, "YSBiCg==\n", "", &[]),
    (
        "base64",
        "dl",
        1,
        "",
        "base64: dl: No such file or directory\n",
        &[],
    ),
    (
        "base64",
        "loop",
        1,
        "",
        "base64: loop: Too many levels of symbolic links\n",
        &[],
    ),
    (
        "base64",
        "away",
        1,
        "",
        "base64: away: Capability denied\n",
        &[],
    ),
    ("cat", "l", 0, "a b\n", "", &[]),
    ("cat", "ld/f", 0, "a b\n", "", &[]),
    (
        "cat",
        "dl",
        1,
        "",
        "cat: dl: No such file or directory\n",
        &[],
    ),
    (
        "cat",
        "loop",
        1,
        "",
        "cat: loop: Too many levels of symbolic links\n",
        &[],
    ),
    // `cat` may open any file, so it follows this link as GNU does.
    ("cat", "away", 0, "outside\n", "", &[]),
    ("cksum", "-a crc32b l", 0, "764275105 4 l\n", "", &[]),
    ("cksum", "-a crc32b ld/f", 0, "764275105 4 ld/f\n", "", &[]),
    (
        "cksum",
        "-a crc32b dl",
        1,
        "",
        "cannot read file: dl\n",
        &[],
    ),
    (
        "cksum",
        "-a crc32b loop",
        1,
        "",
        "cannot read file: loop\n",
        &[],
    ),
    (
        "cksum",
        "-a crc32b away",
        1,
        "",
        "cannot read file: away\n",
        &[],
    ),
    ("comm", "l g", 0, "\t\ta b\n", "", &[]),
    ("comm", "ld/f g", 0, "\t\ta b\n", "", &[]),
    ("comm", "dl g", 1, "", "cannot read file: dl\n", &[]),
    ("comm", "loop g", 1, "", "cannot read file: loop\n", &[]),
    ("comm", "away g", 1, "", "cannot read file: away\n", &[]),
    ("csplit", "l 1", 0, "0\n4\n", "", &["xx00 ", "xx01 a b\n"]),
    (
        "csplit",
        "ld/f 1",
        0,
        "0\n4\n",
        "",
        &["xx00 ", "xx01 a b\n"],
    ),
    (
        "csplit",
        "dl 1",
        1,
        "",
        "csplit: cannot open 'dl' for reading: No such file or directory\n",
        &[],
    ),
    (
        "csplit",
        "loop 1",
        1,
        "",
        "csplit: cannot open 'loop' for reading: Too many levels of symbolic links\n",
        &[],
    ),
    (
        "csplit",
        "away 1",
        1,
        "",
        "csplit: cannot open 'away' for reading: Capability denied\n",
        &[],
    ),
    ("cut", "-f 1 l", 0, "a b\n", "", &[]),
    ("cut", "-f 1 ld/f", 0, "a b\n", "", &[]),
    (
        "cut",
        "-f 1 dl",
        1,
        "",
        "cut: dl: No such file or directory\n",
        &[],
    ),
    (
        "cut",
        "-f 1 loop",
        1,
        "",
        "cut: loop: Too many levels of symbolic links\n",
        &[],
    ),
    (
        "cut",
        "-f 1 away",
        1,
        "",
        "cut: away: Capability denied\n",
        &[],
    ),
    ("expand", "l", 0, "a b\n", "", &[]),
    ("expand", "ld/f", 0, "a b\n", "", &[]),
    (
        "expand",
        "dl",
        1,
        "",
        "expand: dl: No such file or directory\n",
        &[],
    ),
    (
        "expand",
        "loop",
        1,
        "",
        "expand: loop: Too many levels of symbolic links\n",
        &[],
    ),
    (
        "expand",
        "away",
        1,
        "",
        "expand: away: Capability denied\n",
        &[],
    ),
    ("fold", "-b -w 2 l", 0, "a \nb\n", "", &[]),
    ("fold", "-b -w 2 ld/f", 0, "a \nb\n", "", &[]),
    ("fold", "-b -w 2 dl", 1, "", "cannot read file: dl\n", &[]),
    (
        "fold",
        "-b -w 2 loop",
        1,
        "",
        "cannot read file: loop\n",
        &[],
    ),
    (
        "fold",
        "-b -w 2 away",
        1,
        "",
        "cannot read file: away\n",
        &[],
    ),
    ("join", "l g", 0, "a b b\n", "", &[]),
    ("join", "ld/f g", 0, "a b b\n", "", &[]),
    ("join", "dl g", 1, "", "cannot read file: dl\n", &[]),
    ("join", "loop g", 1, "", "cannot read file: loop\n", &[]),
    ("join", "away g", 1, "", "cannot read file: away\n", &[]),
    ("nl", "l", 0, "     1\ta b\n", "", &[]),
    ("nl", "ld/f", 0, "     1\ta b\n", "", &[]),
    ("nl", "dl", 1, "", "cannot read file: dl\n", &[]),
    ("nl", "loop", 1, "", "cannot read file: loop\n", &[]),
    ("nl", "away", 1, "", "cannot read file: away\n", &[]),
    (
        "od",
        "-t x1 l",
        0,
        "0000000 61 20 62 0a\n0000004\n",
        "",
        &[],
    ),
    (
        "od",
        "-t x1 ld/f",
        0,
        "0000000 61 20 62 0a\n0000004\n",
        "",
        &[],
    ),
    ("od", "-t x1 dl", 1, "", "cannot read file: dl\n", &[]),
    ("od", "-t x1 loop", 1, "", "cannot read file: loop\n", &[]),
    ("od", "-t x1 away", 1, "", "cannot read file: away\n", &[]),
    ("paste", "l g", 0, "a b\ta b\n", "", &[]),
    ("paste", "ld/f g", 0, "a b\ta b\n", "", &[]),
    ("paste", "dl g", 1, "", "cannot read file: dl\n", &[]),
    ("paste", "loop g", 1, "", "cannot read file: loop\n", &[]),
    ("paste", "away g", 1, "", "cannot read file: away\n", &[]),
    (
        "sha256sum",
        "l",
        0,
        "01186fcf04b4b447f393e552964c08c7b419c1ad7a25c342a0b631b1967d3a27  l\n",
        "",
        &[],
    ),
    (
        "sha256sum",
        "ld/f",
        0,
        "01186fcf04b4b447f393e552964c08c7b419c1ad7a25c342a0b631b1967d3a27  ld/f\n",
        "",
        &[],
    ),
    (
        "sha256sum",
        "dl",
        1,
        "",
        "sha256sum: dl: No such file or directory\n",
        &[],
    ),
    (
        "sha256sum",
        "loop",
        1,
        "",
        "sha256sum: loop: Too many levels of symbolic links\n",
        &[],
    ),
    (
        "sha256sum",
        "away",
        1,
        "",
        "sha256sum: away: Capability denied\n",
        &[],
    ),
    ("shuf", "-n 9 l", 0, "a b\n", "", &[]),
    ("shuf", "-n 9 ld/f", 0, "a b\n", "", &[]),
    (
        "shuf",
        "-n 9 dl",
        1,
        "",
        "shuf: dl: No such file or directory\n",
        &[],
    ),
    (
        "shuf",
        "-n 9 loop",
        1,
        "",
        "shuf: loop: Too many levels of symbolic links\n",
        &[],
    ),
    (
        "shuf",
        "-n 9 away",
        1,
        "",
        "shuf: away: Capability denied\n",
        &[],
    ),
    ("sort", "l", 0, "a b\n", "", &[]),
    ("sort", "ld/f", 0, "a b\n", "", &[]),
    (
        "sort",
        "dl",
        2,
        "",
        "sort: cannot read: dl: No such file or directory\n",
        &[],
    ),
    (
        "sort",
        "loop",
        2,
        "",
        "sort: cannot read: loop: Too many levels of symbolic links\n",
        &[],
    ),
    (
        "sort",
        "away",
        2,
        "",
        "sort: cannot read: away: Capability denied\n",
        &[],
    ),
    ("split", "-l 1 l", 0, "", "", &["xaa a b\n"]),
    ("split", "-l 1 ld/f", 0, "", "", &["xaa a b\n"]),
    (
        "split",
        "-l 1 dl",
        1,
        "",
        "split: cannot open 'dl' for reading: No such file or directory\n",
        &[],
    ),
    (
        "split",
        "-l 1 loop",
        1,
        "",
        "split: cannot open 'loop' for reading: Too many levels of symbolic links\n",
        &[],
    ),
    (
        "split",
        "-l 1 away",
        1,
        "",
        "split: cannot open 'away' for reading: Capability denied\n",
        &[],
    ),
    ("sum", "l", 0, "08271     1 l\n", "", &[]),
    ("sum", "ld/f", 0, "08271     1 ld/f\n", "", &[]),
    (
        "sum",
        "dl",
        1,
        "",
        "sum: dl: No such file or directory\n",
        &[],
    ),
    (
        "sum",
        "loop",
        1,
        "",
        "sum: loop: Too many levels of symbolic links\n",
        &[],
    ),
    ("sum", "away", 1, "", "sum: away: Capability denied\n", &[]),
    ("tac", "l", 0, "a b\n", "", &[]),
    ("tac", "ld/f", 0, "a b\n", "", &[]),
    (
        "tac",
        "dl",
        1,
        "",
        "tac: failed to open 'dl' for reading: No such file or directory\n",
        &[],
    ),
    (
        "tac",
        "loop",
        1,
        "",
        "tac: failed to open 'loop' for reading: Too many levels of symbolic links\n",
        &[],
    ),
    (
        "tac",
        "away",
        1,
        "",
        "tac: failed to open 'away' for reading: Capability denied\n",
        &[],
    ),
    ("tail", "-n 1 l", 0, "a b\n", "", &[]),
    ("tail", "-n 1 ld/f", 0, "a b\n", "", &[]),
    (
        "tail",
        "-n 1 dl",
        1,
        "",
        "tail: cannot open 'dl' for reading: No such file or directory\n",
        &[],
    ),
    (
        "tail",
        "-n 1 loop",
        1,
        "",
        "tail: cannot open 'loop' for reading: Too many levels of symbolic links\n",
        &[],
    ),
    (
        "tail",
        "-n 1 away",
        1,
        "",
        "tail: cannot open 'away' for reading: Capability denied\n",
        &[],
    ),
    ("tsort", "l", 0, "a\nb\n", "", &[]),
    ("tsort", "ld/f", 0, "a\nb\n", "", &[]),
    (
        "tsort",
        "dl",
        1,
        "",
        "tsort: dl: No such file or directory\n",
        &[],
    ),
    (
        "tsort",
        "loop",
        1,
        "",
        "tsort: loop: Too many levels of symbolic links\n",
        &[],
    ),
    (
        "tsort",
        "away",
        1,
        "",
        "tsort: away: Capability denied\n",
        &[],
    ),
    ("unexpand", "l", 0, "a b\n", "", &[]),
    ("unexpand", "ld/f", 0, "a b\n", "", &[]),
    (
        "unexpand",
        "dl",
        1,
        "",
        "unexpand: dl: No such file or directory\n",
        &[],
    ),
    (
        "unexpand",
        "loop",
        1,
        "",
        "unexpand: loop: Too many levels of symbolic links\n",
        &[],
    ),
    (
        "unexpand",
        "away",
        1,
        "",
        "unexpand: away: Capability denied\n",
        &[],
    ),
    ("uniq", "l", 0, "a b\n", "", &[]),
    ("uniq", "ld/f", 0, "a b\n", "", &[]),
    (
        "uniq",
        "dl",
        1,
        "",
        "uniq: dl: No such file or directory\n",
        &[],
    ),
    (
        "uniq",
        "loop",
        1,
        "",
        "uniq: loop: Too many levels of symbolic links\n",
        &[],
    ),
    (
        "uniq",
        "away",
        1,
        "",
        "uniq: away: Capability denied\n",
        &[],
    ),
    ("ls", "l", 0, "l\n", "", &[]),
    ("ls", "ld/f", 0, "ld/f\n", "", &[]),
    ("ls", "dl", 0, "dl\n", "", &[]),
    ("ls", "loop", 0, "loop\n", "", &[]),
    (
        "ls",
        "away",
        2,
        "",
        "ls: cannot access 'away': Capability denied\n",
        &[],
    ),
    ("ls", "ld", 0, "f\ns\n", "", &[]),
    ("ls", "ld/s", 0, "x\n", "", &[]),
    (
        "ls",
        "awayd",
        2,
        "",
        "ls: cannot access 'awayd': Capability denied\n",
        &[],
    ),
    (
        "ls",
        "dl/",
        2,
        "",
        "ls: cannot access 'dl/': No such file or directory\n",
        &[],
    ),
    // A link that leads through a file, and a link to such a link.
    (
        "ls",
        "lk",
        2,
        "",
        "ls: cannot access 'lk': Not a directory\n",
        &[],
    ),
    (
        "ls",
        "lx",
        2,
        "",
        "ls: cannot access 'lx': Not a directory\n",
        &[],
    ),
    (
        "ls",
        "llk",
        2,
        "",
        "ls: cannot access 'llk': Not a directory\n",
        &[],
    ),
    (
        "ls",
        "lx f lk ld dl loop",
        2,
        "dl\nf\nloop\n\nld:\nf\ns\n",
        "ls: cannot access 'lx': Not a directory\nls: cannot access 'lk': Not a directory\n",
        &[],
    ),
    (
        "ls",
        "dl loop f ld",
        0,
        "dl\nf\nloop\n\nld:\nf\ns\n",
        "",
        &[],
    ),
];

/// The same for a name to write to, which may also be new in a linked folder.
/// `split` and `csplit` add `aa` and `0` to it. The last rows lead back to the
/// tool's own input, or fail after a link was written through.
const WRITING: &[Row] = &[
    ("tee", "l", 0, "in\n", "", &["f in\n"]),
    ("tee", "ld/f", 0, "in\n", "", &["d/f in\n"]),
    ("tee", "ld/n", 0, "in\n", "", &["d/n in\n"]),
    ("tee", "dl", 0, "in\n", "", &["none in\n"]),
    (
        "tee",
        "loop",
        1,
        "in\n",
        "tee: loop: Too many levels of symbolic links\n",
        &[],
    ),
    (
        "tee",
        "away",
        1,
        "in\n",
        "tee: away: Capability denied\n",
        &[],
    ),
    (
        "tee",
        "awayd/f",
        1,
        "in\n",
        "tee: awayd/f: Capability denied\n",
        &[],
    ),
    ("tee", "-a l", 0, "in\n", "", &["f a b\nin\n"]),
    ("tee", "-a ld/f", 0, "in\n", "", &["d/f a b\nin\n"]),
    ("tee", "-a ld/n", 0, "in\n", "", &["d/n in\n"]),
    ("tee", "-a dl", 0, "in\n", "", &["none in\n"]),
    (
        "tee",
        "-a loop",
        1,
        "in\n",
        "tee: loop: Too many levels of symbolic links\n",
        &[],
    ),
    (
        "tee",
        "-a away",
        1,
        "in\n",
        "tee: away: Capability denied\n",
        &[],
    ),
    (
        "tee",
        "-a awayd/f",
        1,
        "in\n",
        "tee: awayd/f: Capability denied\n",
        &[],
    ),
    ("shuf", "-o l one", 0, "", "", &["f one\n"]),
    ("shuf", "-o ld/f one", 0, "", "", &["d/f one\n"]),
    ("shuf", "-o ld/n one", 0, "", "", &["d/n one\n"]),
    ("shuf", "-o dl one", 0, "", "", &["none one\n"]),
    (
        "shuf",
        "-o loop one",
        1,
        "",
        "shuf: loop: Too many levels of symbolic links\n",
        &[],
    ),
    (
        "shuf",
        "-o away one",
        1,
        "",
        "shuf: away: Capability denied\n",
        &[],
    ),
    (
        "shuf",
        "-o awayd/f one",
        1,
        "",
        "shuf: awayd/f: Capability denied\n",
        &[],
    ),
    ("uniq", "one l", 0, "", "", &["f one\n"]),
    ("uniq", "one ld/f", 0, "", "", &["d/f one\n"]),
    ("uniq", "one ld/n", 0, "", "", &["d/n one\n"]),
    ("uniq", "one dl", 0, "", "", &["none one\n"]),
    (
        "uniq",
        "one loop",
        1,
        "",
        "uniq: loop: Too many levels of symbolic links\n",
        &[],
    ),
    (
        "uniq",
        "one away",
        1,
        "",
        "uniq: away: Capability denied\n",
        &[],
    ),
    (
        "uniq",
        "one awayd/f",
        1,
        "",
        "uniq: awayd/f: Capability denied\n",
        &[],
    ),
    ("split", "-l 9 one l", 0, "", "", &["f one\n"]),
    ("split", "-l 9 one ld/f", 0, "", "", &["d/faa one\n"]),
    ("split", "-l 9 one ld/n", 0, "", "", &["d/naa one\n"]),
    ("split", "-l 9 one dl", 0, "", "", &["none one\n"]),
    (
        "split",
        "-l 9 one loop",
        1,
        "",
        "split: loopaa: Too many levels of symbolic links\n",
        &[],
    ),
    (
        "split",
        "-l 9 one away",
        1,
        "",
        "split: awayaa: Capability denied\n",
        &[],
    ),
    (
        "split",
        "-l 9 one awayd/f",
        1,
        "",
        "split: awayd/faa: Capability denied\n",
        &[],
    ),
    (
        "csplit",
        "-s -n 1 -f l one 1",
        0,
        "",
        "",
        &["f ", "l1 one\n"],
    ),
    (
        "csplit",
        "-s -n 1 -f ld/f one 1",
        0,
        "",
        "",
        &["d/f0 ", "d/f1 one\n"],
    ),
    (
        "csplit",
        "-s -n 1 -f ld/n one 1",
        0,
        "",
        "",
        &["d/n0 ", "d/n1 one\n"],
    ),
    (
        "csplit",
        "-s -n 1 -f dl one 1",
        0,
        "",
        "",
        &["dl1 one\n", "none "],
    ),
    (
        "csplit",
        "-s -n 1 -f loop one 1",
        1,
        "",
        "csplit: loop0: Too many levels of symbolic links\n",
        &[],
    ),
    (
        "csplit",
        "-s -n 1 -f away one 1",
        1,
        "",
        "csplit: away0: Capability denied\n",
        &[],
    ),
    (
        "csplit",
        "-s -n 1 -f awayd/f one 1",
        1,
        "",
        "csplit: awayd/f0: Capability denied\n",
        &[],
    ),
    (
        "split",
        "-b 3 f l",
        1,
        "",
        "split: 'laa' would overwrite input; aborting\n",
        &[],
    ),
    (
        "split",
        "-b 3 l l",
        1,
        "",
        "split: 'laa' would overwrite input; aborting\n",
        &[],
    ),
    ("split", "-l 1 l f", 0, "", "", &["faa a b\n"]),
    (
        "csplit",
        "-s -n 1 -f l one 1 9",
        1,
        "",
        "csplit: '9': line number out of range\n",
        &["-l0", "f "],
    ),
];

/// What each link leads to, and its name.
const LINKS: [(&str, &str); 17] = [
    ("f", "l"),
    ("f", "laa"),
    ("f", "l0"),
    ("none", "dl"),
    ("none", "dlaa"),
    ("none", "dl0"),
    ("loop", "loop"),
    ("loopaa", "loopaa"),
    ("loop0", "loop0"),
    ("../out/f", "away"),
    ("../out/f", "awayaa"),
    ("../out/f", "away0"),
    ("d", "ld"),
    ("../out", "awayd"),
    ("f/", "lk"),
    ("f/x", "lx"),
    ("lk", "llk"),
];

/// Makes `base/in`, the working directory of a row, and `base/out` beside it.
fn fill(base: &Path) {
    std::fs::create_dir_all(base.join("in/d/s")).unwrap();
    std::fs::create_dir(base.join("out")).unwrap();
    for (name, text) in [
        ("in/f", "a b\n"),
        ("in/g", "a b\n"),
        ("in/d/f", "a b\n"),
        ("in/one", "one\n"),
        ("in/d/s/x", "x\n"),
        ("out/f", "outside\n"),
    ] {
        std::fs::write(base.join(name), text).unwrap();
    }
    for (to, link) in LINKS {
        std::os::unix::fs::symlink(to, base.join("in").join(link)).unwrap();
    }
}

/// Every name below `base` with its text, or with what it leads to. Names in the
/// working directory stand without `in/`.
fn left(base: &Path) -> BTreeMap<String, String> {
    fn walk(base: &Path, below: &str, found: &mut BTreeMap<String, String>) {
        for entry in std::fs::read_dir(base.join(below)).unwrap() {
            let name = format!("{below}{}", entry.unwrap().file_name().to_str().unwrap());
            let path = base.join(&name);
            let kind = std::fs::symlink_metadata(&path).unwrap().file_type();
            let what = if kind.is_symlink() {
                format!("-> {}", std::fs::read_link(&path).unwrap().display())
            } else if kind.is_dir() {
                walk(base, &format!("{name}/"), found);
                "/".into()
            } else {
                std::fs::read_to_string(&path).unwrap()
            };
            found.insert(name.strip_prefix("in/").unwrap_or(&name).into(), what);
        }
    }
    let mut found = BTreeMap::new();
    walk(base, "", &mut found);
    found
}

fn changes(before: &BTreeMap<String, String>, after: &BTreeMap<String, String>) -> Vec<String> {
    let gone = before.keys().filter(|name| !after.contains_key(*name));
    let new = after
        .iter()
        .filter(|(name, what)| before.get(*name) != Some(*what));
    let mut all: Vec<String> = gone.map(|name| format!("-{name}")).collect();
    all.extend(new.map(|(name, what)| format!("{name} {what}")));
    all.sort();
    all
}

type Program = (ElabEnv, Vec<ElabResult>);

/// Checks the tool in this file, literate or not, the way `ken run` does.
fn checked(tool: &str) -> Program {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(tool);
    let literate = tool.ends_with(".md");
    let found = discover_source_path(&path);
    let found = found.expect("the tool exists");
    let source = std::fs::read_to_string(&found.canonical).expect("read the tool");
    let SourcePathKind::Isolated(root) = found.kind else {
        panic!("{tool} is not a catalog package");
    };
    let roots: Vec<PathBuf> = root.into_iter().collect();
    let mut env = ElabEnv::new().expect("elaborator starts");
    let results = match literate {
        true => env.elaborate_isolated_ken_md_file_strict_v1(&roots, &source),
        false => env.elaborate_isolated_file_strict_v1(&roots, &source),
    };
    let results = results.unwrap_or_else(|error| panic!("{tool} does not check: {error:?}"));
    (env, results)
}

/// Runs `main` of the checked program in this forked child, whose standard
/// streams and working directory it replaces.
fn run_row(program: Program, args: &str, dir: &Path, streams: [File; 3]) -> Result<i32, String> {
    let (env, results) = program;
    for (file, stream) in streams.iter().zip(0..) {
        // SAFETY: both descriptors are open, and this process is a forked
        // child whose standard streams nothing else uses.
        if unsafe { libc::dup2(file.as_raw_fd(), stream) } != stream {
            return Err(std::io::Error::last_os_error().to_string());
        }
    }
    drop(streams);
    std::env::set_current_dir(dir).map_err(|error| error.to_string())?;
    let args: Vec<Vec<u8>> = args.split(' ').map(|arg| arg.into()).collect();
    let seen = ken_cli::run_elaborated_program_effect_observation(
        env,
        results,
        &args,
        &[(b"LC_ALL".into(), b"C".into())],
        dir.as_os_str().as_bytes(),
        &mut ken_interp::PosixHost::new(),
    )
    .map_err(|error| format!("run error: {error:?}"))?;
    if let Some(error) = seen.terminal_error {
        return Err(format!("terminal error: {error:?}"));
    }
    // As the exit of `ken run` does.
    let _ = std::io::stdout().flush();
    Ok(seen.exit_status)
}

/// Runs the rows of the tools in these files, and fails with all that differ.
/// Every tool must have rows.
fn check(files: &'static [&'static str]) {
    let worker = std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            let mut failures = Vec::new();
            for file in files {
                let tool = file.split('/').nth(1).unwrap();
                let rows = READING.iter().chain(WRITING);
                let rows: Vec<&Row> = rows.filter(|row| row.0 == tool).collect();
                assert!(!rows.is_empty(), "{tool} has no row");
                failures.extend(differing_rows(tool, file, &rows));
            }
            failures
        })
        .unwrap();
    let failures = worker.join().expect("the row runner finished");
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

fn differing_rows(tool: &str, file: &str, rows: &[&Row]) -> Vec<String> {
    let started = Instant::now();
    let program = checked(file);
    let checked = started.elapsed();
    let mut failures = Vec::new();
    let mut longest = Duration::ZERO;
    for (_, args, code, stdout, stderr, changed) in rows {
        let begun = Instant::now();
        let base = tempfile::tempdir_in("/tmp").unwrap();
        let out = tempfile::tempdir_in("/tmp").unwrap();
        fill(base.path());
        let before = left(base.path());
        let at = |name: &str| out.path().join(name);
        std::fs::write(at("stdin"), "in\n").unwrap();
        let streams = [
            File::open(at("stdin")).unwrap(),
            File::create(at("stdout")).unwrap(),
            File::create(at("stderr")).unwrap(),
        ];
        // The child writes through its copy of this process's standard
        // streams. Holding both locks across the fork, with nothing buffered,
        // means that no other thread holds one in the child, which has only
        // this thread and may take them again.
        let mut harness_stdout = std::io::stdout().lock();
        let harness_stderr = std::io::stderr().lock();
        harness_stdout.flush().unwrap();
        // SAFETY: the child runs only the interpreter, which starts no thread
        // and takes no lock of the harness's but the two held here. It leaves
        // through `_exit`, so it never returns into the harness. glibc keeps
        // the allocator usable in a forked child.
        let child = unsafe { libc::fork() };
        assert!(child >= 0, "fork: {}", std::io::Error::last_os_error());
        if child == 0 {
            let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                run_row(program, args, &base.path().join("in"), streams)
            }));
            let (name, text) = match ran {
                Ok(Ok(code)) => ("code", code.to_string()),
                Ok(Err(error)) => ("error", error),
                Err(_) => ("error", "panic".to_owned()),
            };
            let _ = std::fs::write(at(name), text);
            // SAFETY: `_exit` ends the child at once, without unwinding.
            unsafe { libc::_exit(0) };
        }
        drop((harness_stdout, harness_stderr));
        let ended = wait_for(child);
        longest = longest.max(begun.elapsed());
        let read = |name: &str| std::fs::read_to_string(at(name)).unwrap_or_default();
        if ended != Some(0) || !read("error").is_empty() {
            failures.push(format!("{tool} {args}: {ended:?}: {}", read("error")));
            if ended.is_none() {
                break;
            }
            continue;
        }
        let mut expected: Vec<String> = changed.iter().map(|&change| change.into()).collect();
        expected.sort();
        let seen = changes(&before, &left(base.path()));
        for (what, seen, expected) in [
            ("exit", read("code"), code.to_string()),
            ("stdout", read("stdout"), (*stdout).into()),
            ("stderr", read("stderr"), (*stderr).into()),
            ("changes", format!("{seen:?}"), format!("{expected:?}")),
        ] {
            if seen != expected {
                failures.push(format!(
                    "{tool} {args}: {what} {seen:?}\n  expected {expected:?}"
                ));
            }
        }
    }
    eprintln!(
        "{tool}: checked in {checked:?}, {} rows: {:?}, the longest {longest:?} (watchdog {ROW:?})",
        rows.len(),
        started.elapsed()
    );
    failures
}

/// The child's exit code, or None if it was killed, by this watchdog or
/// otherwise.
fn wait_for(child: libc::pid_t) -> Option<i32> {
    let started = Instant::now();
    let mut status: libc::c_int = 0;
    loop {
        // SAFETY: `child` is this process's own child and is waited for only
        // here; `status` is a valid out-pointer.
        let waited = unsafe { libc::waitpid(child, &mut status, libc::WNOHANG) };
        if waited == child {
            return libc::WIFEXITED(status).then(|| libc::WEXITSTATUS(status));
        }
        let error = std::io::Error::last_os_error();
        assert!(
            waited == 0 || error.kind() == std::io::ErrorKind::Interrupted,
            "waitpid: {error}"
        );
        if started.elapsed() > ROW {
            // SAFETY: the child has not been reaped, so the id is still its own.
            unsafe { libc::kill(child, libc::SIGKILL) };
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// AC-1. Promise class: normative compatibility vector (what GNU does with a link
/// that stays in the working directory). The rows for `away` are a transition
/// sentinel for the stated divergence; they retire when a program may open files
/// outside its directory.
#[test]
fn encoders_and_sums_follow_links() {
    check(&[
        "examples/base32/base32.ken.md",
        "examples/base64/base64.ken.md",
        "examples/cksum/cksum.ken",
        "examples/sha256sum/sha256sum.ken.md",
        "examples/sum/sum.ken",
    ]);
}

/// AC-1. Promise class: as for `encoders_and_sums_follow_links`.
#[test]
fn line_tools_follow_links() {
    check(&[
        "examples/cat/cat.ken.md",
        "examples/fold/fold.ken",
        "examples/nl/nl.ken",
        "examples/tac/tac.ken",
        "examples/tail/tail.ken.md",
    ]);
}

/// AC-1. Promise class: as for `encoders_and_sums_follow_links`.
#[test]
fn column_tools_follow_links() {
    check(&[
        "examples/cut/cut.ken.md",
        "examples/expand/expand.ken.md",
        "examples/od/od.ken",
        "examples/paste/paste.ken",
        "examples/unexpand/unexpand.ken.md",
    ]);
}

/// AC-1. Promise class: as for `encoders_and_sums_follow_links`. GNU `ls` prints
/// the name of a link that leads nowhere or to itself, and reports one that leads
/// through a file (APP-COREUTILS-LS-HEAD-SPLIT-DIFFERENCES AC-1).
#[test]
fn sorted_inputs_and_folders_follow_links() {
    check(&[
        "examples/comm/comm.ken",
        "examples/join/join.ken",
        "examples/ls/ls.ken.md",
        "examples/sort/sort.ken.md",
        "examples/tsort/tsort.ken",
    ]);
}

/// AC-1 and AC-2. Promise class: as for `encoders_and_sums_follow_links`.
///
/// MEASURED: for a name to write to that is a link or lies behind one, the exit
/// code, both streams, and every name in and beside the working directory, a link
/// with what it leads to. CLAIMED: the text goes into the file that the link leads
/// to, the link stays, nothing outside the working directory changes, and `split`
/// does not overwrite its own input through a link. THE GAP: `csplit` removes the
/// link when it cleans up after a failure, as GNU does.
#[test]
fn outputs_go_through_links() {
    check(&[
        "examples/csplit/csplit.ken.md",
        "examples/shuf/shuf.ken.md",
        "examples/split/split.ken.md",
        "examples/tee/tee.ken.md",
        "examples/uniq/uniq.ken.md",
    ]);
}
