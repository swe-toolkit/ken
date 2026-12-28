//! APP-COREUTILS-REALPATH: `examples/realpath/realpath.ken.md`, checked and run.
//!
//! `fixtures/coreutils_realpath/gnu.txt` has a tree of names, the operands, and what GNU
//! coreutils 9.7 `realpath` gave for them in that tree with `LC_ALL=C`. No test runs a
//! `realpath` program. The test named `*_as_stated` pins the tool's own answers and says
//! what GNU does.
//!
//! A `ken run` of this tool spends most of its time checking it. So a row test checks the
//! tool once, forks, and runs the checked program in one child for each row, on the real
//! host, with the library function behind `ken run`.
#![cfg(target_os = "linux")]

use std::fs::{File, Permissions};
use std::io::Write;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ken_elaborator::modules::{discover_source_path, SourcePathKind};
use ken_elaborator::{ElabEnv, ElabResult};

// One run of `ken run`. Checking the tool alone takes about 15 s of processor time.
const RUN: Duration = Duration::from_secs(300);

// One row in a forked child, without the checking.
const ROW: Duration = Duration::from_secs(120);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these rows run
// on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

const FIXTURE: &str = include_str!("fixtures/coreutils_realpath/gnu.txt");

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/realpath/realpath.ken.md")
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Out {
    Kept,
    /// `/dev/full`, which refuses every write.
    Full,
    /// A pipe that nobody reads.
    Gone,
    Closed,
}

/// Operands and what must come of them. `<W>` is the folder in which the row runs, `<B>`
/// the one two above it, and `<w>` is `<W>` without its first slash.
#[derive(Clone, Debug)]
struct Row {
    group: &'static str,
    args: Vec<Vec<u8>>,
    posix: bool,
    /// Whether `<B>/top`, the folder that holds `<W>`, may not be searched during the run.
    closed_above: bool,
    stdout: Out,
    output: Vec<u8>,
    errors: Vec<u8>,
    exit: i32,
}

impl Row {
    fn new(group: &'static str, args: &str) -> Row {
        let args = args.split(' ').filter(|arg| !arg.is_empty());
        let octets = |arg: &str| match arg {
            "\"\"" => Vec::new(),
            _ => unescaped(arg),
        };
        Row {
            group,
            args: args.map(octets).collect(),
            posix: false,
            closed_above: false,
            stdout: Out::Kept,
            output: Vec::new(),
            errors: Vec::new(),
            exit: 0,
        }
    }

    /// Exit 1, with this line on stderr after the tool's name.
    fn fails(mut self, line: &str) -> Row {
        self.errors.extend(format!("realpath: {line}\n").bytes());
        self.exit = 1;
        self
    }

    /// Refuses this path, which leads to a name that the tool cannot look at.
    fn refuses(self, path: &str) -> Row {
        self.fails(&format!(
            "{path}: leads outside the working directory, where this tool cannot look"
        ))
    }

    fn prints(mut self, line: &str) -> Row {
        self.output.extend(format!("{line}\n").bytes());
        self
    }

    fn below_a_closed_folder(mut self) -> Row {
        self.closed_above = true;
        self
    }

    fn into(mut self, stdout: Out) -> Row {
        self.stdout = stdout;
        self
    }
}

/// Undoes the escapes of the fixture: `\\`, `\n`, `\t`, `\s` for a space, `\x..`.
fn unescaped(text: &str) -> Vec<u8> {
    let mut octets = Vec::new();
    let mut rest = text.bytes();
    while let Some(octet) = rest.next() {
        if octet != b'\\' {
            octets.push(octet);
            continue;
        }
        octets.push(match rest.next().expect("an escape") {
            b'n' => b'\n',
            b't' => b'\t',
            b's' => b' ',
            b'\\' => b'\\',
            b'x' => {
                let digits = [rest.next().unwrap(), rest.next().unwrap()];
                u8::from_str_radix(std::str::from_utf8(&digits).unwrap(), 16).unwrap()
            }
            other => panic!("escape {other}"),
        });
    }
    octets
}

/// The rows of the fixture, in order. Below a line `$ OPERANDS` come what differs from the
/// usual surroundings, the output, the lines on stderr after `!`, and the exit code.
fn gnu_rows() -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    let mut group = "";
    for line in FIXTURE.lines() {
        let (mark, text) = line.split_once(' ').unwrap_or((line, ""));
        match mark {
            "#" | "+" => continue,
            "==" => {
                group = text;
                continue;
            }
            "$" => {
                rows.push(Row::new(group, text));
                continue;
            }
            _ => {}
        }
        let row = rows.last_mut().expect("a row before its lines");
        match mark {
            "posix" => row.posix = true,
            "full" => row.stdout = Out::Full,
            "out" => row.output = unescaped(text),
            "!" => row.errors.extend([&unescaped(text)[..], b"\n"].concat()),
            "exit" => row.exit = text.parse().unwrap(),
            other => panic!("mark {other}"),
        }
    }
    rows
}

/// A new folder `<B>` with the folder `<W>` in it, which has the tree of the fixture.
struct Place {
    outer: tempfile::TempDir,
    inner: PathBuf,
    /// Where the rows run, if not in `<W>`.
    deeper: Option<PathBuf>,
}

impl Place {
    fn new() -> Place {
        let outer = tempfile::tempdir_in("/tmp").unwrap();
        let inner = outer.path().canonicalize().unwrap().join("top/w");
        std::fs::create_dir_all(&inner).unwrap();
        let place = Place {
            outer,
            inner,
            deeper: None,
        };
        for line in FIXTURE.lines().filter_map(|line| line.strip_prefix("+ ")) {
            place.make(line);
        }
        place
    }

    /// `dir NAME`, `file NAME`, `link NAME TEXT` or `mode NAME OCTAL`.
    fn make(&self, line: &str) {
        let words: Vec<&str> = line.split(' ').collect();
        let path = |name: &str| {
            let octets = self.filled(&unescaped(name));
            self.inner.join(std::ffi::OsStr::from_bytes(&octets))
        };
        match words[..] {
            ["dir", name] => std::fs::create_dir(path(name)).unwrap(),
            ["file", name] => std::fs::write(path(name), "").unwrap(),
            // `join` gives an absolute text as it is.
            ["link", name, text] if text.starts_with('<') => {
                symlink(path(text), path(name)).unwrap()
            }
            ["link", name, text] => {
                symlink(std::ffi::OsStr::from_bytes(&unescaped(text)), path(name)).unwrap()
            }
            ["mode", name, mode] => self.mode(name, u32::from_str_radix(mode, 8).unwrap()),
            _ => panic!("tree: {line}"),
        }
    }

    /// `name` is seen from `<W>`, or is `..` for the folder above it.
    fn mode(&self, name: &str, mode: u32) {
        let path = match name {
            ".." => self.outer.path().join("top"),
            _ => self.inner.join(name),
        };
        std::fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
    }

    fn start(&self) -> &Path {
        self.deeper.as_ref().unwrap_or(&self.inner)
    }

    /// The text with the folders in the place of their marks.
    fn filled(&self, text: &[u8]) -> Vec<u8> {
        let inner = self.inner.to_str().unwrap();
        let outer = inner.strip_suffix("/top/w").unwrap();
        let marks = [("<W>", inner), ("<w>", &inner[1..]), ("<B>", outer)];
        let mut octets = Vec::new();
        let mut rest = text;
        while let Some(first) = rest.first() {
            match marks
                .iter()
                .find(|(mark, _)| rest.starts_with(mark.as_bytes()))
            {
                Some((mark, path)) => {
                    octets.extend(path.bytes());
                    rest = &rest[mark.len()..];
                }
                None => {
                    octets.push(*first);
                    rest = &rest[1..];
                }
            }
        }
        octets
    }
}

impl Drop for Place {
    /// So that the folder can be removed.
    fn drop(&mut self) {
        for closed in ["..", "shut", "noread"] {
            self.mode(closed, 0o700);
        }
    }
}

type Program = (ElabEnv, Vec<ElabResult>);

/// Checks the tool the way `ken run` does.
fn checked_tool() -> Program {
    let found = discover_source_path(&tool()).expect("the tool exists");
    let source = std::fs::read_to_string(&found.canonical).expect("read the tool");
    let SourcePathKind::Isolated(root) = found.kind else {
        panic!("the tool is not a catalog package");
    };
    let roots: Vec<PathBuf> = root.into_iter().collect();
    let mut env = ElabEnv::new().expect("elaborator starts");
    let results = env
        .elaborate_isolated_ken_md_file_strict_v1(&roots, &source)
        .unwrap_or_else(|error| panic!("the tool does not check: {error:?}"));
    (env, results)
}

/// Runs `main` of the checked program in this forked child, in `place`, with `streams` for
/// its standard streams.
fn run_row(
    (env, results): Program,
    row: &Row,
    place: &Place,
    streams: [File; 3],
) -> Result<i32, String> {
    std::env::set_current_dir(place.start()).map_err(|error| error.to_string())?;
    for (file, stream) in streams.iter().zip(0..) {
        // SAFETY: both descriptors are open, and this process is a forked child whose
        // standard streams nothing else uses.
        if unsafe { libc::dup2(file.as_raw_fd(), stream) } != stream {
            return Err(std::io::Error::last_os_error().to_string());
        }
    }
    drop(streams);
    if row.stdout == Out::Closed {
        // SAFETY: nothing in this child uses descriptor 1 but the program.
        unsafe { libc::close(1) };
    }
    if row.closed_above {
        place.mode("..", 0);
    }
    let environment: Vec<(Vec<u8>, Vec<u8>)> = match row.posix {
        true => vec![(b"POSIXLY_CORRECT".to_vec(), b"1".to_vec())],
        false => Vec::new(),
    };
    let args: Vec<Vec<u8>> = row.args.iter().map(|arg| place.filled(arg)).collect();
    let seen = ken_cli::run_elaborated_program_effect_observation(
        env,
        results,
        &args,
        &environment,
        place.start().as_os_str().as_bytes(),
        &mut ken_interp::PosixHost::new(),
    )
    .map_err(|error| format!("run error: {error:?}"))?;
    if let Some(error) = &seen.terminal_error {
        return Err(format!("terminal error: {error:?}"));
    }
    // As the exit of `ken run` does.
    let _ = std::io::stdout().flush();
    Ok(seen.exit_status)
}

/// Checks the tool once, runs every row in its own child process, and fails with all the
/// rows that differ.
fn check_rows(name: &str, place: &Place, rows: &[Row]) {
    assert!(!rows.is_empty(), "{name}: no rows");
    let failures = std::thread::scope(|scope| {
        let work = || {
            let started = Instant::now();
            let mut program = Some(checked_tool());
            eprintln!("{name}: checked: {:?}", started.elapsed());
            let run = |row| difference(&mut program, place, row);
            let failures: Vec<String> = rows.iter().filter_map(run).collect();
            eprintln!("{name}: {} rows: {:?}", rows.len(), started.elapsed());
            failures
        };
        let worker = std::thread::Builder::new().stack_size(STACK);
        let worker = worker.spawn_scoped(scope, work).unwrap();
        worker.join().expect("the row runner finished")
    });
    assert!(
        failures.is_empty(),
        "\n{} of {} differ\n{}",
        failures.len(),
        rows.len(),
        failures.join("\n")
    );
}

/// The rows of these groups of the fixture.
fn rows_of(groups: &[&str]) -> Vec<Row> {
    let rows = gnu_rows().into_iter();
    let rows: Vec<Row> = rows.filter(|row| groups.contains(&row.group)).collect();
    for group in groups {
        assert!(rows.iter().any(|row| row.group == *group), "no {group}");
    }
    rows
}

fn check_groups(name: &str, groups: &[&str]) {
    check_rows(name, &Place::new(), &rows_of(groups));
}

/// How a run differs from what `row` expects, if it does.
fn difference(program: &mut Option<Program>, place: &Place, row: &Row) -> Option<String> {
    let kept = tempfile::tempdir_in("/tmp").unwrap();
    let at = |name: &str| kept.path().join(name);
    // The child writes through its copy of this process's standard streams. Holding both
    // locks across the fork, with nothing buffered, means that no other thread holds one
    // in the child, which has only this thread and may take them again.
    let mut out_lock = std::io::stdout().lock();
    let err_lock = std::io::stderr().lock();
    let streams = [
        File::open("/dev/null").unwrap(),
        match row.stdout {
            Out::Kept => File::create(at("stdout")).unwrap(),
            Out::Full => File::options().write(true).open("/dev/full").unwrap(),
            // The reader is dropped here.
            Out::Gone => File::from(OwnedFd::from(std::io::pipe().unwrap().1)),
            // The child closes it.
            Out::Closed => File::options().write(true).open("/dev/null").unwrap(),
        },
        File::create(at("stderr")).unwrap(),
    ];
    out_lock.flush().unwrap();
    // SAFETY: the child runs only the interpreter, which starts no thread and takes no
    // lock of the harness's but the two held here. It leaves through `_exit`, so it never
    // returns into the harness. glibc keeps the allocator usable in a forked child.
    let child = unsafe { libc::fork() };
    assert!(child >= 0, "fork: {}", std::io::Error::last_os_error());
    if child == 0 {
        let program = program.take().expect("the checked program");
        let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run_row(program, row, place, streams)
        }));
        let (name, text) = match ran {
            Ok(Ok(code)) => ("code", code.to_string()),
            Ok(Err(error)) => ("failure", error),
            Err(_) => ("failure", "panic".to_owned()),
        };
        let _ = std::fs::write(at(name), text);
        // SAFETY: `_exit` ends the child at once, without unwinding.
        unsafe { libc::_exit(0) };
    }
    drop(streams);
    drop((out_lock, err_lock));
    wait_for(child, ROW);
    place.mode("..", 0o755);
    let read = |name: &str| std::fs::read(at(name)).unwrap_or_default();
    let exit: Option<i32> = String::from_utf8(read("code")).unwrap().parse().ok();
    let (output, errors) = (place.filled(&row.output), place.filled(&row.errors));
    let (gave, said) = (read("stdout"), read("stderr"));
    if exit == Some(row.exit) && gave == output && said == errors {
        return None;
    }
    let short = |octets: &[u8]| octets[..octets.len().min(300)].escape_ascii().to_string();
    let args = row.args.iter().map(|arg| short(arg));
    Some(format!(
        "[{}] {:?} {}\n  gave     exit {exit:?}, \"{}\", stderr \"{}\"\n  expected exit {}, \"{}\", stderr \"{}\"",
        row.group,
        args.collect::<Vec<_>>(),
        String::from_utf8_lossy(&read("failure")),
        short(&gave),
        short(&said),
        row.exit,
        short(&output),
        short(&errors),
    ))
}

/// Waits for the child, and kills it after `limit`.
fn wait_for(child: libc::pid_t, limit: Duration) {
    let started = Instant::now();
    let mut status: libc::c_int = 0;
    loop {
        // SAFETY: `child` is this process's own child and is waited for only here;
        // `status` is a valid out-pointer.
        let waited = unsafe { libc::waitpid(child, &mut status, libc::WNOHANG) };
        if waited == child {
            return;
        }
        let error = std::io::Error::last_os_error();
        assert!(
            waited == 0 || error.kind() == std::io::ErrorKind::Interrupted,
            "waitpid: {error}"
        );
        if started.elapsed() > limit {
            // SAFETY: the child has not been reaped, so the id is still its own.
            unsafe { libc::kill(child, libc::SIGKILL) };
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// AC-1. Promise class: normative compatibility vector. Paths without an option, and
/// several in one run.
#[test]
fn paths_match_gnu() {
    check_groups("paths_match_gnu", &["paths"]);
}

/// AC-1. Promise class: normative compatibility vector. Links are followed where they
/// stand, and only the last name may be missing.
#[test]
fn followed_links_match_gnu() {
    check_groups("followed_links_match_gnu", &["physical"]);
}

/// AC-1. Promise class: normative compatibility vector. The same with `-e` and with `-m`.
#[test]
fn followed_links_with_a_rule_for_missing_names_match_gnu() {
    let groups = ["existing", "missing"];
    check_groups(
        "followed_links_with_a_rule_for_missing_names_match_gnu",
        &groups,
    );
}

/// AC-1. Promise class: normative compatibility vector. `-s`, for which GNU still asks the
/// system about each name.
#[test]
fn kept_links_match_gnu() {
    check_groups("kept_links_match_gnu", &["kept"]);
}

/// AC-1. Promise class: normative compatibility vector. The same with `-e` and with `-m`.
#[test]
fn kept_links_with_a_rule_for_missing_names_match_gnu() {
    let groups = ["kept existing", "kept missing"];
    check_groups(
        "kept_links_with_a_rule_for_missing_names_match_gnu",
        &groups,
    );
}

/// AC-1. Promise class: normative compatibility vector. `-L`, which takes `..` first.
#[test]
fn links_after_dots_match_gnu() {
    check_groups("links_after_dots_match_gnu", &["logical"]);
}

/// AC-1. Promise class: normative compatibility vector. The same with `-e` and with `-m`.
#[test]
fn links_after_dots_with_a_rule_for_missing_names_match_gnu() {
    let groups = ["logical existing", "logical missing"];
    check_groups(
        "links_after_dots_with_a_rule_for_missing_names_match_gnu",
        &groups,
    );
}

/// AC-1. Promise class: normative compatibility vector. Under `-m` GNU takes one link of a
/// loop as it stands. Which one depends on how many links came before. A chain that ends
/// is followed at any length, but with `-L` or `-s` no more than 40 links.
#[test]
fn loops_and_long_chains_match_gnu() {
    check_groups("loops_and_long_chains_match_gnu", &["loops", "chains"]);
}

/// AC-1. Promise class: normative compatibility vector. `--relative-to` and
/// `--relative-base`.
#[test]
fn relative_paths_match_gnu() {
    let place = Place::new();
    let mut rows = rows_of(&["relative"]);
    // To the root it takes as many `..` as the folder has names.
    let ups = place.inner.join("d").components().count() - 1;
    let row = Row::new("", "--relative-to=d /").prints(&vec![".."; ups].join("/"));
    rows.push(row);
    check_rows("relative_paths_match_gnu", &place, &rows);
}

/// AC-1. Promise class: normative compatibility vector. Options, the last of several
/// that exclude each other, quoted names, and a standard output that is full.
#[test]
fn options_and_messages_match_gnu() {
    let groups = ["options", "order", "messages"];
    check_groups("options_and_messages_match_gnu", &groups);
}

/// AC-1. Promise class: normative compatibility vector. Whole paths of 4,095 octets, the
/// most that the system takes, and more. The rows run in a deep folder, so the operands
/// are short. GNU was measured in a folder of its own with these same lengths.
#[test]
fn long_paths_match_gnu() {
    let mut place = Place::new();
    let mut start = place.inner.clone();
    while start.as_os_str().len() < 3900 {
        start.push("n".repeat(100));
    }
    let last = "m".repeat(4095 - start.as_os_str().len() - 1);
    std::fs::create_dir_all(start.join(&last)).unwrap();
    let whole = start.to_str().unwrap().to_owned();
    place.deeper = Some(start);
    let row = |args: &str| Row::new("", &args.replace('M', &last));
    let mut rows = Vec::new();
    for option in ["-P", "-s"] {
        rows.push(row(&format!("{option} M")).prints(&format!("{whole}/{last}")));
        let long = ["M/", "M/..", "M/x"];
        let mut failing = row(&format!("{option} {}", long.join(" ")));
        for path in long {
            let path = path.replace('M', &last);
            failing = failing.fails(&format!("{path}: File name too long"));
        }
        rows.push(failing);
    }
    let deep = format!("{whole}/{last}");
    rows.push(
        row("-m M/ M/.. M/x")
            .prints(&deep)
            .prints(&whole)
            .prints(&format!("{deep}/x")),
    );
    check_rows("long_paths_match_gnu", &place, &rows);
}

/// Promise class: normative compatibility vector, for what the tool itself says. The page
/// states each of these differences from GNU.
#[test]
fn each_divergence_is_as_stated() {
    let row = |args: &str| Row::new("", args);
    let endless = "Too many levels of symbolic links";
    let place = Place::new();
    for line in [
        "link grow grow/x",
        "link turns turns/",
        "link wa wb/x",
        "link wb wa",
        "link away /usr",
        "link beside ../other",
    ] {
        place.make(line);
    }
    let mut rows = vec![
        // GNU looks at each of these names.
        row("/usr").refuses("/usr"),
        row("///d").refuses("///d"),
        row("/usr/bin/.. d").refuses("/usr/bin/..").prints("<W>/d"),
        row("d ../other ld")
            .refuses("../other")
            .prints("<W>/d")
            .prints("<W>/d"),
        row("away").refuses("away"),
        row("beside").refuses("beside"),
        row("root/usr").refuses("root/usr"),
        row("updir/other").refuses("updir/other"),
        row("-e /usr").refuses("/usr"),
        row("-m /usr/x").refuses("/usr/x"),
        row("-m beside/..").refuses("beside/.."),
        row("-s /usr").refuses("/usr"),
        row("-s away").refuses("away"),
        row("-L away/..").refuses("away/.."),
        row("-q /usr").refuses("/usr"),
        row("--relative-to=/usr d").refuses("/usr"),
        row("--relative-base=../other d").refuses("../other"),
        // No name is looked at here, so nothing is refused.
        row("-ms ///d").prints("/d"),
        row("-ms /usr/../lib/x away")
            .prints("/lib/x")
            .prints("<W>/away"),
        // GNU says `Permission denied` for all of these but the one with `-m`.
        row("d").prints("<W>/d").below_a_closed_folder(),
        row("-e ld/a").prints("<W>/d/a").below_a_closed_folder(),
        row("-s ld").prints("<W>/ld").below_a_closed_folder(),
        row("-m ld").prints("<W>/d").below_a_closed_folder(),
        row("--version").prints("realpath (Ken examples)"),
        // GNU is ended by SIGPIPE.
        row("d").into(Out::Gone).fails("write error: Broken pipe"),
        // GNU reports `Bad file descriptor` and exits 1.
        row("d").into(Out::Closed),
    ];
    // GNU never ends for these.
    for option in ["-P", "-e", "-m", "-Lm"] {
        let mut row = row(&format!("{option} grow turns wa wb ld"));
        for link in ["grow", "turns", "wa", "wb"] {
            row = row.fails(&format!("{link}: {endless}"));
        }
        rows.push(row.prints("<W>/d"));
    }
    check_rows("each_divergence_is_as_stated", &place, &rows);
}

/// `ken run` itself, in `<W>` of `place`: exit code, output and messages.
fn ken_run(place: &Place, args: &[&str]) -> (Option<i32>, String, String) {
    let kept = tempfile::tempdir_in("/tmp").unwrap();
    let at = |name: &str| kept.path().join(name);
    let mut run = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(tool().canonicalize().unwrap())
        .arg("--")
        .args(args)
        .env("LC_ALL", "C")
        .current_dir(&place.inner)
        .stdin(Stdio::null())
        .stdout(File::create(at("stdout")).unwrap())
        .stderr(File::create(at("stderr")).unwrap())
        .spawn()
        .unwrap();
    let started = Instant::now();
    let status = loop {
        if let Some(status) = run.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > RUN {
            let _ = run.kill();
            panic!("ken run took more than {RUN:?}");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let read = |name: &str| std::fs::read_to_string(at(name)).unwrap();
    (status.code(), read("stdout"), read("stderr"))
}

/// Promise class: durable invariant. `ken run` gives what the row tests compare, and
/// `--help` ends a run before any path is printed.
#[test]
fn ken_run_gives_the_same() {
    let place = Place::new();
    let seen = ken_run(&place, &["--relative-to=d", "d/up", "nosuch/x", "abs"]);
    let missing = "realpath: nosuch/x: No such file or directory\n";
    let expected = (Some(1), "../x\na\n".to_owned(), missing.to_owned());
    assert_eq!(seen, expected);
    let (exit, help, errors) = ken_run(&place, &["d", "--help", "--nosuch"]);
    assert!(help.starts_with("usage: realpath "), "{help}");
    assert_eq!((exit, errors.as_str()), (Some(0), ""));
}
