//! APP-COREUTILS-CP-AND-INSTALL-READ-PIPES-AND-DEVICES: when `examples/cp/cp.ken.md` and
//! `examples/install/install.ken.md` wait for the other end of a pipe, what they do when another
//! file takes the name of the pipe, and that they write as they read.
//!
//! What comes of a copy is in the recorded rows: `fixtures/coreutils_cp/pipes.txt` for
//! `cat_coreutils_cp_links.rs`, and `fixtures/coreutils_install/pipes.txt` for
//! `cat_coreutils_install.rs`. No test here runs a `cp` or an `install` program.
//!
//! No test waits for a fixed time and then takes something for done. A library notes in a file
//! when the tool opens the pipe, and the test goes on from there.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{symlink, FileTypeExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

#[path = "support/name_swap.rs"]
mod name_swap;

/// A watchdog and not a budget.
const LIMIT: Duration = Duration::from_secs(150);

/// Notes in the file `tried` that the tool is about to open the pipe `p`, for the time COUNT.
const NOTES: &str = r#"
    static int times_tried;
    if (opens("p", ACCESS) && ++times_tried == COUNT)
      syscall(SYS_close, syscall(SYS_openat, AT_FDCWD, "tried", O_WRONLY | O_CREAT, 0600, 0L,
                                 (long)OURS));"#;

fn notes(access: &str, count: u32) -> String {
    let text = NOTES.replace("ACCESS", access);
    text.replace("COUNT", &count.to_string())
}

/// A new folder with the pipe `p`, the file `f` with this text, `other`, and `z`, a link to it.
struct Place(tempfile::TempDir);

impl Place {
    fn new(text: &[u8]) -> Place {
        let place = Place(tempfile::tempdir_in("/tmp").unwrap());
        let made = Command::new("mkfifo").arg(place.at("p")).status();
        assert!(made.unwrap().success(), "mkfifo");
        for (name, text) in [("f", text), ("other", b"O")] {
            std::fs::write(place.at(name), text).unwrap();
        }
        for name in ["p", "f", "other"] {
            std::fs::set_permissions(place.at(name), PermissionsExt::from_mode(0o644)).unwrap();
        }
        symlink("other", place.at("z")).unwrap();
        place
    }

    fn at(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn text(&self, name: &str) -> Vec<u8> {
        std::fs::read(self.at(name)).unwrap()
    }

    fn is_pipe(&self, name: &str) -> bool {
        let seen = std::fs::symlink_metadata(self.at(name));
        seen.is_ok_and(|seen| seen.file_type().is_fifo())
    }

    /// The end of the pipe that reads. Neither the open nor a read waits.
    fn reader(&self) -> File {
        let mut options = File::options();
        options.read(true).custom_flags(libc::O_NONBLOCK);
        options.open(self.at("p")).unwrap()
    }

    /// The other end, as soon as the tool reads the pipe. If the tool has ended, the test ends
    /// too, and does not wait for ever. The writes wait for room.
    fn writer(&self, run: &mut Run) -> File {
        let mut options = File::options();
        options.write(true).custom_flags(libc::O_NONBLOCK);
        let mut writer = None;
        run.until("it reads the pipe", || {
            writer = options.open(self.at("p")).ok();
            writer.is_some()
        });
        let writer = writer.unwrap();
        // SAFETY: the descriptor is open.
        let set = unsafe { libc::fcntl(writer.as_raw_fd(), libc::F_SETFL, 0) };
        assert_eq!(set, 0);
        writer
    }

    fn is_there(&self, name: &str) -> bool {
        std::fs::symlink_metadata(self.at(name)).is_ok()
    }

    /// The tool as `ken run` starts it in this folder.
    fn command(&self, tool: &str, args: &[&str], stdout: Stdio) -> Command {
        let page = format!("../../examples/{tool}/{tool}.ken.md");
        let mut command = Command::new("/bin/sh");
        command
            .args(["-c", "umask 022; exec \"$@\"", "sh"])
            .arg(env!("CARGO_BIN_EXE_ken"))
            .arg("run")
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(page))
            .arg("--")
            .args(args)
            .current_dir(self.0.path())
            .env_remove("RUST_MIN_STACK")
            .env_remove("POSIXLY_CORRECT")
            .stdin(Stdio::null())
            .stdout(stdout)
            .stderr(File::create(self.at("errors")).unwrap());
        command
    }

    /// Starts the tool, with the C functions of `library`.
    fn start(&self, tool: &str, args: &[&str], library: Option<&str>, stdout: Stdio) -> Run {
        let mut command = self.command(tool, args, stdout);
        let library = library.map(|functions| {
            let kept = tempfile::tempdir_in("/tmp").unwrap();
            let (source, built) = (kept.path().join("lib.c"), kept.path().join("lib.so"));
            let start = "#define _GNU_SOURCE\n#include <errno.h>\n#include <fcntl.h>\n\
                         #include <stdio.h>\n#include <sys/stat.h>\n#include <unistd.h>\n";
            std::fs::write(&source, format!("{start}{functions}")).unwrap();
            let mut cc = Command::new("cc");
            cc.args(["-shared", "-fPIC", "-o"]).arg(&built).arg(&source);
            assert!(cc.status().unwrap().success(), "compile lib.c");
            command.env("LD_PRELOAD", built);
            kept
        });
        Run::of(format!("{tool} {}", args.join(" ")), command, library)
    }
}

struct Run {
    what: String,
    child: Child,
    started: Instant,
    _library: Option<tempfile::TempDir>,
}

impl Run {
    fn of(what: String, mut command: Command, library: Option<tempfile::TempDir>) -> Run {
        Run {
            what,
            child: command.spawn().unwrap(),
            started: Instant::now(),
            _library: library,
        }
    }

    /// Looks again and again until `done`. The tool must be running all the while.
    fn until(&mut self, why: &str, mut done: impl FnMut() -> bool) {
        while !done() {
            let ended = self.child.try_wait().unwrap();
            assert!(ended.is_none(), "{}: ended before {why}", self.what);
            self.in_time(why);
        }
    }

    fn in_time(&mut self, why: &str) {
        if self.started.elapsed() > LIMIT {
            let _ = self.child.kill();
            panic!("{}: {why}: not in {LIMIT:?}", self.what);
        }
        std::thread::sleep(Duration::from_millis(2));
    }

    fn is_running(&mut self) -> bool {
        self.child.try_wait().unwrap().is_none()
    }

    /// The exit code and what is on standard error.
    fn end(mut self, place: &Place) -> (Option<i32>, String) {
        let status = loop {
            match self.child.try_wait().unwrap() {
                Some(status) => break status,
                None => self.in_time("the end"),
            }
        };
        eprintln!(
            "{}: {:?} (limit {LIMIT:?})",
            self.what,
            self.started.elapsed()
        );
        let errors = String::from_utf8(place.text("errors")).unwrap();
        (status.code(), errors)
    }
}

/// A test that fails must not leave a tool behind that waits for ever.
impl Drop for Run {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// One run in which `z` and the pipe `p` change places, and what must come of it.
struct Swap {
    tool: &'static str,
    args: &'static [&'static str],
    /// The link `z` leads there. Without it `z` is another name of the file `other`.
    leads_to: Option<&'static str>,
    /// C statements right before and right after a system call of the host.
    before: String,
    after: String,
    has_reader: bool,
    message: String,
}

/// The two change places before the `count`th look at `p` that the host has been asked for. The
/// last of them belongs to the opening itself: the host finds out there where a link leads.
fn before_look(count: u32) -> String {
    format!(
        r#"static int looks;
        if (call == SYS_openat && (flags & O_PATH) && !strcmp(path, "p") && ++looks == {count})
          swap("p", "z");"#
    )
}

fn replaced(tool: &str) -> String {
    format!("{tool}: skipping file 'p', as it was replaced while being copied\n")
}

/// Runs each row with exit 1 and its message, and then nothing is read, written or made but
/// the pipe itself.
fn check_swaps(rows: Vec<Swap>) {
    for row in rows {
        let place = Place::new(b"text");
        std::fs::remove_file(place.at("z")).unwrap();
        match row.leads_to {
            Some(name) => symlink(name, place.at("z")).unwrap(),
            None => std::fs::hard_link(place.at("other"), place.at("z")).unwrap(),
        }
        let reader = row.has_reader.then(|| place.reader());
        let library = name_swap::functions(&row.before, &row.after);
        let run = place.start(row.tool, row.args, Some(&library), Stdio::null());
        let what = format!("{} {:?} {:?}", row.tool, row.args, row.leads_to);
        assert_eq!(run.end(&place), (Some(1), row.message), "{what}");
        assert_eq!(place.text("other"), b"O", "{what}");
        assert_eq!(place.text("f"), b"text", "{what}");
        let made = ["n", "none"].map(|name| place.is_there(name));
        assert_eq!(made, [false, false], "{what}");
        // A link stays where it has come. This also says that the swap has taken place.
        assert_eq!(place.is_pipe("p"), row.leads_to.is_none(), "{what}");
        if let Some(mut reader) = reader {
            let mut got = Vec::new();
            reader.read_to_end(&mut got).unwrap();
            assert_eq!(got, b"", "{what}");
        }
    }
}

/// AC-2, for SOURCE. Promise class: durable invariant.
///
/// MEASURED: the message, the exit code and the contents of all files, when a link takes the
/// name of the pipe after the tool has looked at it and before the host opens it. The swap is
/// made at a system call of the host, so no row depends on time. CLAIMED: the tool copies only
/// from the pipe that it looked at, and `install` has not removed anything by then. THE GAP: the
/// open itself goes through the link, so a device behind it sees that it is opened.
#[test]
fn a_link_in_the_place_of_the_source_pipe_is_not_read() {
    let row = |tool, args| Swap {
        tool,
        args,
        leads_to: Some("other"),
        before: before_look(2),
        after: String::new(),
        has_reader: false,
        message: replaced(tool),
    };
    check_swaps(vec![
        row("cp", &["p", "n"]),
        row("install", &["p", "n"]),
        row("install", &["p", "f"]),
    ]);
}

/// AC-2, for DEST. Promise class: durable invariant.
///
/// MEASURED: as for SOURCE, with `cp` alone, since `install` never writes into what is there. In
/// two rows nobody reads the pipe, so that the first open fails, and the link comes before the
/// second one. Two links lead nowhere. CLAIMED: what the link leads to is not written, not
/// emptied and not made. THE GAP: as for SOURCE.
#[test]
fn a_link_in_the_place_of_the_pipe_that_is_the_copy_is_not_written() {
    let row = |args, looks, leads_to, message: &str| Swap {
        tool: "cp",
        args,
        leads_to: Some(leads_to),
        before: before_look(looks),
        after: String::new(),
        has_reader: looks == 3,
        message: message.to_owned(),
    };
    let dangling = "cp: not writing through dangling symlink 'p'\n";
    check_swaps(vec![
        row(&["f", "p"], 3, "other", &replaced("cp")),
        row(&["-pf", "f", "p"], 3, "other", &replaced("cp")),
        row(&["f", "p"], 4, "other", &replaced("cp")),
        row(&["f", "p"], 3, "none", dangling),
        row(&["f", "p"], 4, "none", dangling),
    ]);
}

/// AC-2. Promise class: durable invariant.
///
/// MEASURED: as above, when a plain file has the name of the pipe only while it is opened.
/// CLAIMED: the tool asks the open file which one it is, and not the name. THE GAP: none known.
#[test]
fn a_file_that_has_the_name_of_the_pipe_for_a_moment_is_not_copied() {
    let row = |tool, args, access: &str| {
        let swap = format!(r#"if (opens("p", {access})) swap("p", "z");"#);
        Swap {
            tool,
            args,
            leads_to: None,
            before: swap.clone(),
            after: swap,
            has_reader: access == "O_WRONLY",
            message: replaced(tool),
        }
    };
    check_swaps(vec![
        row("cp", &["p", "n"], "O_RDONLY"),
        row("install", &["p", "f"], "O_RDONLY"),
        row("cp", &["f", "p"], "O_WRONLY"),
    ]);
}

/// Promise class: normative compatibility vector. GNU 9.7 `cp` waits for a reader too, with `-f`
/// as without, and then writes.
///
/// MEASURED: the tool has tried to open the pipe three times when a reader comes, is still
/// running, and has changed no name. Then the reader gets the text, and the exit is 0. CLAIMED:
/// the tool waits for a reader for as long as it takes. THE GAP: the length of the wait.
#[test]
fn cp_waits_for_a_reader() {
    for args in [&["f", "p"][..], &["-f", "f", "p"], &["-p", "f", "p"]] {
        let place = Place::new(b"text");
        let library = name_swap::functions(&notes("O_WRONLY", 3), "");
        let mut run = place.start("cp", args, Some(&library), Stdio::null());
        run.until("a third try", || place.is_there("tried"));
        assert!(run.is_running() && place.is_pipe("p"), "{args:?}");
        let mut reader = place.reader();
        assert_eq!(run.end(&place), (Some(0), String::new()), "{args:?}");
        let mut got = Vec::new();
        reader.read_to_end(&mut got).unwrap();
        assert_eq!(got, b"text", "{args:?}");
        assert!(place.is_pipe("p"), "{args:?}");
    }
}

/// AC-3. Promise class: normative compatibility vector for the names and contents, which GNU 9.7
/// leaves in the same states, but for the file that `install` replaces: GNU has removed it when it
/// waits for the writer.
///
/// MEASURED: nothing has changed while no writer is there. When the writer has written a part and
/// holds the pipe open, the copy has that part and nothing of the old text, and the tool is still
/// running. In the end the copy has all. CLAIMED: the tool waits for a writer, and writes what it
/// has read before it waits for more. THE GAP: the first part is one buffer of the tool at most.
#[test]
fn a_copy_is_written_while_the_pipe_is_read() {
    let old = vec![b'o'; 100_000];
    for (tool, name) in [("cp", "n"), ("cp", "f"), ("install", "n"), ("install", "f")] {
        let place = Place::new(&old);
        let library = name_swap::functions(&notes("O_RDONLY", 1), "");
        let mut run = place.start(tool, &["p", name], Some(&library), Stdio::null());
        run.until("the open", || place.is_there("tried"));
        assert!(run.is_running() && !place.is_there("n"), "{tool} {name}");
        assert_eq!(place.text("f"), old, "{tool} {name}");
        let mut writer = place.writer(&mut run);
        writer.write_all(b"first ").unwrap();
        let copy = || std::fs::read(place.at(name)).unwrap_or_default();
        run.until("the first part", || copy() == b"first ");
        assert!(run.is_running(), "{tool} {name}");
        writer.write_all(b"second").unwrap();
        drop(writer);
        assert_eq!(run.end(&place), (Some(0), String::new()), "{tool} {name}");
        assert_eq!(copy(), b"first second", "{tool} {name}");
    }
}

/// What the process `id` holds of its own, in memory or swapped out, and the pages of files that
/// are in its memory, both in KiB.
fn memory(id: &str) -> (i64, i64) {
    let status = std::fs::read_to_string(format!("/proc/{id}/status")).unwrap();
    let kib = |name: &str| -> i64 {
        let line = status.lines().find_map(|line| line.strip_prefix(name));
        let number = line.and_then(|line| line.split_whitespace().next());
        number.unwrap_or_else(|| panic!("{name}")).parse().unwrap()
    };
    (kib("RssAnon:") + kib("VmSwap:"), kib("RssFile:"))
}

/// Compares what one run of the tool holds after 1 MiB out of a pipe and after 4 MiB more.
///
/// The pipe stays open until both numbers are read, so they come from the same process, which has
/// copied all it was given and waits for more. Its own memory counts, and not the most memory that
/// `wait4` gives. That one has the pages of the `ken` file in it, and how many of those a run has
/// depends on what else the machine does: they fell by 4 MiB in the middle of a copy.
///
/// `ken run` passes the work to a child, which is the process to look at. What it needs depends on
/// the saved modules that it finds, and other tests fill their folder meanwhile, so the run uses
/// none.
///
/// Measured so, the 4 MiB took at most 0.2 MiB. A tool that kept what it had read took 4.2 MiB.
/// The limit is between the two.
fn check_memory(tool: &str) {
    let place = Place::new(b"");
    let mut command = place.command(tool, &["p", "n"], Stdio::null());
    command.env("KEN_MODULE_CACHE", "off");
    let mut run = Run::of(format!("{tool} p n"), command, None);
    let mut writer = place.writer(&mut run);
    let length = || std::fs::metadata(place.at("n")).map_or(0, |seen| seen.len());
    let mut held = |size: usize, all: u64| {
        writer.write_all(&vec![b'x'; size]).unwrap();
        run.until("all is copied", || length() == all);
        let id = run.child.id();
        let children = std::fs::read_to_string(format!("/proc/{id}/task/{id}/children")).unwrap();
        let children: Vec<&str> = children.split_whitespace().collect();
        assert_eq!(children.len(), 1, "{tool}: the child of `ken run`");
        memory(children[0])
    };
    let (early, early_files) = held(1 << 20, 1 << 20);
    let (late, late_files) = held(1 << 22, 5 << 20);
    drop(writer);
    assert_eq!(run.end(&place), (Some(0), String::new()), "{tool}");
    assert_eq!(length(), 5 << 20, "{tool}");
    let seen = format!(
        "{tool}: its own {early} KiB, then {late} KiB; of files {early_files} KiB, then \
         {late_files} KiB"
    );
    eprintln!("{seen}");
    assert!(late < early + 1536, "{seen}");
}

/// AC-3. Promise class: durable invariant.
///
/// MEASURED: what one run holds of its own after 1 MiB and after 4 MiB more. CLAIMED: the tool
/// does not keep what it has copied. THE GAP: 1.5 MiB of 4, and memory that it needs only between
/// the two looks.
#[test]
fn a_long_copy_from_a_pipe_needs_no_more_memory() {
    check_memory("cp");
}

/// AC-3. Promise class: durable invariant. The same for `install`.
#[test]
fn a_long_file_from_a_pipe_needs_no_more_memory_to_install() {
    check_memory("install");
}

/// Promise class: transition sentinel for two divergences in the text of `cp`. A row retires when
/// `ken run` leaves SIGPIPE to the system, or holds back standard output as the C library does.
#[test]
fn what_a_pipe_makes_different_is_as_stated() {
    // GNU is ended by SIGPIPE, without a word.
    let place = Place::new(&vec![b'x'; 1 << 20]);
    let mut run = place.start("cp", &["f", "p"], None, Stdio::null());
    let mut reader = place.reader();
    run.until("it writes", || {
        reader.read(&mut [0; 1000]).is_ok_and(|count| count > 0)
    });
    drop(reader);
    let broken = "cp: error writing 'p': Broken pipe\n".to_owned();
    assert_eq!(run.end(&place), (Some(1), broken));
    assert!(place.is_pipe("p"));

    // GNU's line is the last if standard output is no terminal: it is written at the end.
    let place = Place::new(b"text");
    let mut run = place.start("cp", &["-v", "f", "/dev/stdout"], None, Stdio::piped());
    let mut output = String::new();
    let mut stdout = run.child.stdout.take().unwrap();
    stdout.read_to_string(&mut output).unwrap();
    assert_eq!(run.end(&place), (Some(0), String::new()));
    assert_eq!(output, "'f' -> '/dev/stdout'\ntext");

    // GNU's line is then written over the start of the text.
    let place = Place::new(b"a text that is longer than the line");
    let output = File::create(place.at("g")).unwrap();
    let run = place.start("cp", &["-v", "f", "/dev/stdout"], None, output.into());
    assert_eq!(run.end(&place), (Some(0), String::new()));
    assert_eq!(place.text("g"), place.text("f"));
}
