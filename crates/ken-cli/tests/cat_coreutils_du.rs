//! `examples/du/du.ken.md` on a real host, through `ken run`.
//!
//! Every size, message and exit code is a constant. Each was recorded from
//! GNU `du` 9.7 with `LC_ALL=C` on the same fixture and arguments, except in
//! the test that pins the tool's own usage line. None is computed from the
//! Ken packages the tool calls. The order of a directory's children is the
//! filesystem's, so it is read from the fixture with `std::fs::read_dir`,
//! never from a `du`.
#![cfg(target_os = "linux")]

use std::fs::{File, Permissions};
use std::os::fd::OwnedFd;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// A run spends about 20 s of processor time before it walks anything, and
// took up to 90 s on a busy shared machine. The watchdog leaves room for a
// shared CI runner.
const RUN: Duration = Duration::from_secs(240);

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/du/du.ken.md")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Where the tool's output goes: two files, one file for both streams,
/// `/dev/full`, where every write fails, or a pipe that nobody reads. Or
/// standard output is closed.
enum Output {
    Apart,
    Together,
    Full,
    Gone,
    Closed,
}

/// A tree in a fresh directory:
///
/// ```text
/// a/sym -> f5   a/f5 (5)   a/b/g1500 (1500)
/// c/hard5       another name for a/f5
/// d/d4 (4)      d/link1500, another name for a/b/g1500
/// h/s3 (3)      h/k2000 (2000)
/// u/f (3)       u/p, a directory without permissions
/// r/w (2)       r, a directory that can be read but not searched
/// empty/        ff, a FIFO   dang -> nowhere   nr (11), an unreadable file
/// ```
struct Fixture {
    dir: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Fixture {
        let fixture = Fixture {
            dir: tempfile::tempdir_in("/tmp").unwrap(),
        };
        let root = fixture.root();
        for name in ["a/b", "c", "d", "h", "u/p", "r", "empty"] {
            std::fs::create_dir_all(root.join(name)).unwrap();
        }
        for (name, size) in [
            ("a/f5", 5),
            ("a/b/g1500", 1500),
            ("d/d4", 4),
            ("h/s3", 3),
            ("h/k2000", 2000),
            ("u/f", 3),
            ("r/w", 2),
            ("nr", 11),
        ] {
            std::fs::write(root.join(name), vec![b'x'; size]).unwrap();
        }
        symlink("f5", root.join("a/sym")).unwrap();
        symlink("nowhere", root.join("dang")).unwrap();
        std::fs::hard_link(root.join("a/f5"), root.join("c/hard5")).unwrap();
        std::fs::hard_link(root.join("a/b/g1500"), root.join("d/link1500")).unwrap();
        let made = Command::new("mkfifo").arg(root.join("ff")).status();
        assert!(made.unwrap().success(), "mkfifo");
        for (name, mode) in [("u/p", 0), ("r", 0o444), ("nr", 0)] {
            fixture.set_mode(name, mode);
        }
        assert!(
            File::open(root.join("nr")).is_err(),
            "this test cannot run as root"
        );
        fixture
    }

    /// An empty directory on `/dev/shm`, whose tmpfs holds sparse files of
    /// any size. An ext4 `/tmp` stops at 16 TiB.
    fn empty_on_tmpfs() -> Fixture {
        let fixture = Fixture {
            dir: tempfile::tempdir_in("/dev/shm").unwrap(),
        };
        std::fs::create_dir(fixture.root()).unwrap();
        fixture
    }

    fn root(&self) -> PathBuf {
        self.dir.path().join("root")
    }

    fn set_mode(&self, name: &str, mode: u32) {
        std::fs::set_permissions(self.root().join(name), Permissions::from_mode(mode)).unwrap();
    }

    fn run(&self, args: &[&str]) -> Ran {
        self.run_in("", args, Output::Apart)
    }

    /// Runs the tool in the directory `below` the root.
    fn run_in(&self, below: &str, args: &[&str], output: Output) -> Ran {
        self.run_with(&[], below, args, output)
    }

    fn run_with(
        &self,
        environment: &[(&str, &str)],
        below: &str,
        args: &[&str],
        output: Output,
    ) -> Ran {
        let stdout = self.dir.path().join("stdout");
        let stderr = self.dir.path().join("stderr");
        let out = File::create(&stdout).unwrap();
        let err = File::create(&stderr).unwrap();
        let mut redirection = "";
        let (out, err) = match output {
            Output::Apart => (out, err),
            Output::Together => (out.try_clone().unwrap(), out),
            Output::Full => (File::options().write(true).open("/dev/full").unwrap(), err),
            Output::Gone => (File::from(OwnedFd::from(std::io::pipe().unwrap().1)), err),
            Output::Closed => {
                redirection = ">&-";
                (out, err)
            }
        };
        let mut command = Command::new("/bin/sh");
        command
            .args(["-c", &format!("exec \"$@\" {redirection}"), "sh"])
            .arg(env!("CARGO_BIN_EXE_ken"))
            .arg("run")
            .arg(tool())
            .arg("--")
            .args(args)
            .current_dir(self.root().join(below))
            .env("LC_ALL", "C")
            .env_remove("RUST_MIN_STACK")
            .env_remove("POSIXLY_CORRECT")
            .envs(environment.iter().copied())
            .stdin(Stdio::null())
            .stdout(out)
            .stderr(err);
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
        eprintln!("du {args:?}: {:?} (watchdog {RUN:?})", started.elapsed());
        Ran {
            code: status.code().expect("du exited with a code"),
            stdout: std::fs::read(stdout).unwrap(),
            stderr: std::fs::read(stderr).unwrap(),
        }
    }

    /// The `recorded` lines, given as labels and sizes, in the order a walk
    /// of `operand` meets them: a directory after its children, and the
    /// children as `read_dir` lists them.
    fn walked(&self, operand: &str, recorded: &[(&str, &str)]) -> String {
        let mut labels = Vec::new();
        postorder(&self.root(), operand, &mut labels);
        let lines: Vec<String> = labels
            .iter()
            .filter_map(|label| recorded.iter().find(|(name, _)| name == label))
            .map(|(name, size)| format!("{size}\t{name}\n"))
            .collect();
        assert_eq!(lines.len(), recorded.len(), "{operand}: {labels:?}");
        lines.concat()
    }
}

impl Drop for Fixture {
    /// Lets the temporary directory remove the closed directories.
    fn drop(&mut self) {
        for name in ["u/p", "r"] {
            let _ = std::fs::set_permissions(self.root().join(name), Permissions::from_mode(0o700));
        }
    }
}

fn postorder(root: &Path, label: &str, labels: &mut Vec<String>) {
    let path = root.join(label);
    if std::fs::symlink_metadata(&path).unwrap().is_dir() {
        let slash = if label.ends_with('/') { "" } else { "/" };
        for entry in std::fs::read_dir(&path).unwrap() {
            let name = entry.unwrap().file_name().into_string().unwrap();
            postorder(root, &format!("{label}{slash}{name}"), labels);
        }
    }
    labels.push(label.to_string());
}

fn assert_ran(ran: &Ran, code: i32, stdout: &str, stderr: &str) {
    assert_eq!(String::from_utf8_lossy(&ran.stderr), stderr, "stderr");
    assert_eq!(String::from_utf8_lossy(&ran.stdout), stdout, "stdout");
    assert_eq!(ran.code, code, "exit code");
}

/// Promise class: normative compatibility vector. A directory's line has
/// the sizes of the files under it and nothing for the directories
/// themselves. `c/hard5` was counted as `a/f5`, so `c` holds nothing.
#[test]
fn a_directory_totals_the_files_below_it() {
    let fx = Fixture::new();
    // Options stand before and after operands, and `--` ends them.
    let ran = fx.run(&["a", "-b", "--", "c"]);
    assert_ran(&ran, 0, "1500\ta/b\n1507\ta\n0\tc\n", "");
}

/// Promise class: normative compatibility vector. The second name of a file
/// has no line and adds nothing, wherever it is met.
#[test]
fn a_hard_link_counts_once() {
    let fx = Fixture::new();
    let files = fx.run(&["--bytes", "a/f5", "c/hard5"]);
    assert_ran(&files, 0, "5\ta/f5\n", "");
    let trees = fx.run(&["-b", "d", "a", "c"]);
    assert_ran(&trees, 0, "1504\td\n0\ta/b\n7\ta\n0\tc\n", "");
}

/// Promise class: normative compatibility vector. A directory met again is
/// left out with everything below it.
#[test]
fn a_directory_met_again_is_left_out() {
    let fx = Fixture::new();
    let child_first = fx.run(&["-b", "a/b", "a"]);
    assert_ran(&child_first, 0, "1500\ta/b\n7\ta\n", "");
    let twice = fx.run(&["-sbc", "a", "a"]);
    assert_ran(&twice, 0, "1507\ta\n1507\ttotal\n", "");
}

/// Promise class: normative compatibility vector. With `-l` every meeting
/// counts, in the lines and in the total.
#[test]
fn count_links_counts_every_meeting() {
    let ran = Fixture::new().run(&["-lbc", "a", "a"]);
    let once = "1500\ta/b\n1507\ta\n";
    assert_ran(&ran, 0, &format!("{once}{once}3014\ttotal\n"), "");
}

/// Promise class: normative compatibility vector. The total is that of the
/// operands' lines, not of every line.
#[test]
fn the_total_line_adds_the_operands() {
    let ran = Fixture::new().run(&["-bc", "a", "c"]);
    assert_ran(&ran, 0, "1500\ta/b\n1507\ta\n0\tc\n1507\ttotal\n", "");
}

/// Promise class: normative compatibility vector. With `-a` every entry has
/// a line, and a symbolic link counts its own length.
#[test]
fn all_prints_a_line_for_every_entry() {
    let fx = Fixture::new();
    let expected = fx.walked(
        "a",
        &[
            ("a/sym", "2"),
            ("a/f5", "5"),
            ("a/b/g1500", "1500"),
            ("a/b", "1500"),
            ("a", "1507"),
        ],
    );
    assert_ran(&fx.run(&["-ab", "a"]), 0, &expected, "");
}

/// Promise class: normative compatibility vector. With no operand the
/// operand is `.`, and children are labelled `./NAME`.
#[test]
fn no_operand_reports_the_working_directory() {
    let ran = Fixture::new().run_in("a", &["-b"], Output::Apart);
    assert_ran(&ran, 0, "1500\t./b\n1507\t.\n", "");
}

/// Promise class: normative compatibility vector. Slashes at the end of an
/// operand are written as one, and are not doubled before a child's name.
#[test]
fn slashes_at_the_end_are_written_as_one() {
    let ran = Fixture::new().run(&["-lb", "a/", "a/b//"]);
    assert_ran(&ran, 0, "1500\ta/b\n1507\ta/\n1500\ta/b/\n", "");
}

/// Promise class: normative compatibility vector. The later of `-b` and
/// `-h` sets the unit, and `-h` alone does not ask for apparent sizes.
#[test]
fn the_later_unit_option_wins() {
    let fx = Fixture::new();
    let powers = fx.run(&["-bh", "a/b/g1500"]);
    assert_ran(&powers, 0, "1.5K\ta/b/g1500\n", "");
    let bytes = fx.run(&["-hb", "a/b/g1500"]);
    assert_ran(&bytes, 0, "1500\ta/b/g1500\n", "");
    let total = fx.run(&["-hc", "--apparent-size", "h/s3", "h/k2000"]);
    assert_ran(&total, 0, "3\th/s3\n2.0K\th/k2000\n2.0K\ttotal\n", "");
}

/// Promise class: normative compatibility vector. Naming a FIFO does not
/// wait for a writer, an unreadable file has its size, and a dangling link
/// has its own length.
#[test]
fn entries_are_examined_without_being_read() {
    let ran = Fixture::new().run(&["-b", "ff", "nr", "dang", "empty"]);
    assert_ran(&ran, 0, "0\tff\n11\tnr\n7\tdang\n0\tempty\n", "");
}

/// Promise class: normative compatibility vector. Each operand that cannot
/// be examined is named in its place, the others are reported, and the exit
/// is 1. The second run sends both streams to one file.
#[test]
fn operands_that_cannot_be_examined_are_named() {
    let fx = Fixture::new();
    let apart = fx.run(&["-bc", "", "nope//", "c", "a/f5/x", "-", ""]);
    assert_ran(
        &apart,
        1,
        "5\tc\n5\ttotal\n",
        "du: invalid zero-length file name\n\
         du: cannot access 'nope/': No such file or directory\n\
         du: cannot access 'a/f5/x': Not a directory\n\
         du: cannot access '-': No such file or directory\n\
         du: invalid zero-length file name\n",
    );
    let together = fx.run_in("", &["-b", "a/b", "nope", "c"], Output::Together);
    assert_ran(
        &together,
        1,
        "1500\ta/b\ndu: cannot access 'nope': No such file or directory\n5\tc\n",
        "",
    );
}

/// Promise class: normative compatibility vector. Names in messages are
/// quoted as GNU quotes them, and are written as they are in lines.
#[test]
fn names_are_quoted_in_messages_only() {
    let fx = Fixture::new();
    std::fs::write(fx.root().join("it's a\nb"), b"four").unwrap();
    let ran = fx.run(&["-b", "it's", "a'b\"c", "n\nl", "it's a\nb"]);
    assert_ran(
        &ran,
        1,
        "4\tit's a\nb\n",
        "du: cannot access \"it's\": No such file or directory\n\
         du: cannot access 'a'\\''b\"c': No such file or directory\n\
         du: cannot access 'n'$'\\n''l': No such file or directory\n",
    );
}

/// Promise class: normative compatibility vector. An unreadable directory
/// keeps its line, and its message comes once although it is met twice. A
/// directory that cannot be searched has a message for each child.
#[test]
fn directories_that_cannot_be_walked_keep_their_lines() {
    let fx = Fixture::new();
    let unreadable = fx.run(&["-b", "u/p", "u"]);
    assert_ran(
        &unreadable,
        1,
        "0\tu/p\n3\tu\n",
        "du: cannot read directory 'u/p': Permission denied\n",
    );
    let unsearchable = fx.run(&["-ab", "r"]);
    assert_ran(
        &unsearchable,
        1,
        "0\tr\n",
        "du: cannot access 'r/w': Permission denied\n",
    );
}

/// Promise class: normative compatibility vector. Sizes of sixteen to eighteen
/// digits, with zeros after the first digit that a printer working in parts
/// could drop.
#[test]
fn sizes_beyond_ten_to_the_sixteenth_are_exact() {
    let fx = Fixture::empty_on_tmpfs();
    for (name, size) in [
        ("below", 9999999999999999),
        ("at", 10000000000000000),
        ("above", 10000000000000005),
        ("beyond", 100000000000000005),
    ] {
        let file = File::create(fx.root().join(name)).unwrap();
        file.set_len(size).unwrap();
    }
    let ran = fx.run(&["-bc", "below", "at", "above", "beyond"]);
    assert_ran(
        &ran,
        0,
        "9999999999999999\tbelow\n\
         10000000000000000\tat\n\
         10000000000000005\tabove\n\
         100000000000000005\tbeyond\n\
         130000000000000009\ttotal\n",
        "",
    );
}

/// Promise class: normative compatibility vector. A record for a 255-byte
/// name takes 280 bytes of the 32768 one `getdents64` fill holds, so 120
/// entries need a second `readDirectoryBatch`.
#[test]
fn a_directory_of_two_batches_is_reported_whole() {
    let fx = Fixture::new();
    std::fs::create_dir(fx.root().join("big")).unwrap();
    let labels: Vec<String> = (0..120).map(|i| format!("big/{i:0255}")).collect();
    for label in &labels {
        std::fs::write(fx.root().join(label), b"abc").unwrap();
    }
    let mut recorded: Vec<(&str, &str)> = labels.iter().map(|l| (l.as_str(), "3")).collect();
    recorded.push(("big", "360"));
    let expected = fx.walked("big", &recorded);
    assert_ran(&fx.run(&["-ab", "big"]), 0, &expected, "");
}

/// Promise class: normative compatibility vector; GNU's message and exit
/// code, and nothing is walked.
#[test]
fn summary_and_all_conflict() {
    let ran = Fixture::new().run(&["-asb", "a"]);
    assert_ran(
        &ran,
        1,
        "",
        "du: cannot both summarize and show all entries\n\
         Try 'du --help' for more information.\n",
    );
}

/// Promise class: normative compatibility vector; the tool's own messages
/// for what it does not support, each a stated divergence. A run has to ask
/// for apparent sizes and name a unit.
#[test]
fn other_uses_are_refused() {
    let fx = Fixture::new();
    let sizes = "du: only apparent sizes are supported, with -b or with -h --apparent-size\n";
    for args in [&["-h", "a"][..], &["--apparent-size", "a"]] {
        assert_ran(&fx.run(args), 1, "", sizes);
    }
    for (args, name) in [
        (&["-bx", "a"][..], "-x"),
        (&["-b", "a", "--max-depth=1"], "--max-depth"),
        (&["-bd1", "a"], "-d"),
        (&["--si", "a"], "--si"),
    ] {
        let refused = format!("du: unsupported option '{name}'\n");
        assert_ran(&fx.run(args), 1, "", &refused);
    }
    // GNU goes on and names `-Q` as well, before the same last line and with the same exit.
    let first = "du: option '--total' doesn't allow an argument\n\
                 Try 'du --help' for more information.\n";
    let two_wrong = fx.run(&["-b", "--total=1", "-Q", "a"]);
    assert_ran(&two_wrong, 1, "", first);
    let version = fx.run(&["--vers", "-Q"]);
    assert_ran(&version, 0, "du (Ken examples)\n", "");
    let help = "\
usage: du -b [OPTION]... [FILE]...
       du -h --apparent-size [OPTION]... [FILE]...
Print how large the files in each FILE are together, or in the working directory.

  -a, --all             print a line for every entry
      --apparent-size   the sizes of the files, not of their blocks
  -b, --bytes           apparent sizes in bytes
  -l, --count-links     count an entry again each time
  -h, --human-readable  sizes such as 1.5K, in powers of 1024
  -s, --summarize       print lines for the FILEs only
  -c, --total           print a total
      --help            print this text
      --version         print the tool's name
";
    assert_ran(&fx.run(&["-b", "--he", "a"]), 0, help, "");
}

/// Promise class: normative compatibility vector for the tool's own answers. GNU is ended by
/// SIGPIPE if the reader has gone. It reports `Bad file descriptor` for a closed output.
#[test]
fn an_output_that_cannot_be_used_is_as_stated() {
    let fx = Fixture::new();
    let gone = fx.run_in("", &["-b", "a", "none"], Output::Gone);
    assert_ran(&gone, 1, "", "");
    let closed = fx.run_in("", &["-b", "a"], Output::Closed);
    assert_ran(&closed, 0, "", "");
}

/// Promise class: normative compatibility vector. Long names, whole and shortened.
#[test]
fn long_names_match_gnu() {
    let fx = Fixture::new();
    let total = fx.run(&["-b", "a", "--total"]);
    assert_ran(&total, 0, "1500\ta/b\n1507\ta\n1507\ttotal\n", "");
    let twice = fx.run(&["--byt", "--count-links", "--summ", "a", "a"]);
    assert_ran(&twice, 0, "1507\ta\n1507\ta\n", "");
    let powers = fx.run(&["--app", "--human-readable", "a/b/g1500"]);
    assert_ran(&powers, 0, "1.5K\ta/b/g1500\n", "");
    let every = fx.run(&["--all", "--bytes", "a/b"]);
    assert_ran(&every, 0, "1500\ta/b/g1500\n1500\ta/b\n", "");
    for (args, problem) in [
        (
            &["--al", "--sum", "-b", "a"][..],
            "cannot both summarize and show all entries",
        ),
        (
            &["-b", "--total=1", "a"],
            "option '--total' doesn't allow an argument",
        ),
        (&["-b", "--nope", "a"], "unrecognized option '--nope'"),
        (&["-bQ", "a"], "invalid option -- 'Q'"),
        (
            &["-b", "--max-depth"],
            "option '--max-depth' requires an argument",
        ),
        (
            &["--s", "a"],
            "option '--s' is ambiguous; possibilities: '--si' '--separate-dirs' '--summarize'",
        ),
        (
            &["--=x"],
            "option '--=x' is ambiguous; possibilities: '--all' '--apparent-size' \
             '--block-size' '--bytes' '--count-links' '--dereference' \
             '--dereference-args' '--exclude' '--exclude-from' '--files0-from' \
             '--human-readable' '--inodes' '--si' '--max-depth' '--null' \
             '--no-dereference' '--one-file-system' '--separate-dirs' '--summarize' \
             '--total' '--threshold' '--time' '--time-style' '--help' '--version'",
        ),
    ] {
        let misuse = format!("du: {problem}\nTry 'du --help' for more information.\n");
        assert_ran(&fx.run(args), 1, "", &misuse);
    }
}

/// Promise class: normative compatibility vector. With `POSIXLY_CORRECT`, also empty, the
/// first operand ends the options.
#[test]
fn the_first_operand_ends_the_options_as_in_gnu() {
    let fx = Fixture::new();
    let environment = [("POSIXLY_CORRECT", "")];
    let ran = fx.run_with(&environment, "", &["-b", "c", "-c"], Output::Apart);
    let missing = "du: cannot access '-c': No such file or directory\n";
    assert_ran(&ran, 1, "5\tc\n", missing);
}

/// Promise class: normative compatibility vector; GNU's message and exit
/// code when standard output cannot be written.
#[test]
fn a_failed_write_exits_1() {
    let fx = Fixture::new();
    let ran = fx.run_in("", &["-b", "a"], Output::Full);
    assert_ran(&ran, 1, "", "du: write error\n");
    // The walk's messages still come, and a loss after the last of them is reported too.
    let between = fx.run_in("", &["-b", "a", "none", "c"], Output::Full);
    let messages = "du: cannot access 'none': No such file or directory\ndu: write error\n";
    assert_ran(&between, 1, "", messages);
    let help = fx.run_in("", &["--help"], Output::Full);
    assert_ran(&help, 1, "", "du: write error: No space left on device\n");
}
