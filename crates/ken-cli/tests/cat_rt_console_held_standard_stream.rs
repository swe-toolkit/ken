//! RT-CONSOLE-STANDARD-INPUT-METADATA: a program holds a standard stream as the
//! open file that it stands for (spec 38 §1.18), and `ken run` and the native
//! program answer alike.
//!
//! The program takes pairs of an act and a stream, performs each through a bracket
//! of its own, and writes what it found as one line to standard error. It has the
//! authority `ANone`. `take` and `say` are the ordinary read of standard input, two
//! octets at a time, and the ordinary write of `more` to standard output.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::io::{Read, Seek, Write};
use std::os::fd::{FromRawFd, OwnedFd};
use std::os::linux::fs::MetadataExt;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

const KEN: &str = env!("CARGO_BIN_EXE_ken");
const PROFILE: &str = include_str!("fixtures/rt_native_result_join_phase/profile.json");
const LETTERS: &str = "abcdefghijkl";

/// The deadlines. `timeout` ends a run that waits for ever.
const BUILD_DEADLINE: &str = "600s";
const RUN_DEADLINE: &str = "120s";
/// The same for a program that a test starts itself.
const CLOSED_DEADLINE: Duration = Duration::from_secs(120);

/// A program in both lanes. The native one is built once.
struct Program {
    source: PathBuf,
    native: PathBuf,
    _work: tempfile::TempDir,
}

fn bounded(program: &Path, deadline: &str) -> Command {
    let mut command = Command::new("timeout");
    command
        .args(["--kill-after=5s", deadline])
        .arg(program)
        .env_remove("RUST_MIN_STACK");
    command
}

impl Program {
    fn build(fixture: &str) -> Self {
        let source = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(fixture);
        let work = tempfile::tempdir().unwrap();
        let (artifact, profile) = (
            work.path().join("artifact"),
            work.path().join("profile.json"),
        );
        std::fs::write(&profile, PROFILE).unwrap();
        std::fs::create_dir(&artifact).unwrap();
        let built = bounded(Path::new(KEN), BUILD_DEADLINE)
            .arg("native-build")
            .args([&source, &artifact, &profile])
            .output()
            .unwrap();
        assert!(built.status.success(), "{built:?}");
        let native = PathBuf::from(String::from_utf8(built.stdout).unwrap().trim());
        Self {
            source,
            native,
            _work: work,
        }
    }

    /// Both lanes, each ready to take the arguments of the program.
    fn lanes(&self) -> [(&'static str, Command); 2] {
        let mut interpreter = bounded(Path::new(KEN), RUN_DEADLINE);
        interpreter.arg("run").arg(&self.source).arg("--");
        [
            ("run", interpreter),
            ("native", bounded(&self.native, RUN_DEADLINE)),
        ]
    }
}

/// The program that performs acts.
fn acting() -> &'static Program {
    static BUILT: OnceLock<Program> = OnceLock::new();
    BUILT.get_or_init(|| Program::build("held_standard_stream.ken"))
}

/// What the program says in each lane. `streams` makes new standard input and
/// output for each run; standard error is a pipe.
fn both<S: Into<Stdio>, T: Into<Stdio>>(acts: &str, streams: impl Fn() -> (S, T)) -> String {
    let said = acting().lanes().map(|(lane, mut command)| {
        let (input, output) = streams();
        let ran = command
            .args(acts.split(' '))
            .stdin(input)
            .stdout(output)
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
            .wait_with_output()
            .unwrap();
        assert_eq!(ran.status.code(), Some(0), "{lane}, {acts}: {ran:?}");
        String::from_utf8(ran.stderr).unwrap()
    });
    assert_eq!(said[0], said[1], "`ken run` and the native program differ");
    said.into_iter().next().unwrap()
}

/// A file with `LETTERS` in a folder of its own.
fn letters() -> (tempfile::TempDir, PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("letters");
    std::fs::write(&path, LETTERS).unwrap();
    (folder, path)
}

fn opened(path: &Path) -> File {
    File::open(path).unwrap()
}

/// The kind that the program must name, the size, and the device and inode, as the
/// system tells this test.
fn described(kind: &str, file: &File) -> String {
    let found = file.metadata().unwrap();
    let device = found.st_dev();
    format!(
        "{kind} {} {}:{}:{}",
        found.st_size(),
        libc::major(device),
        libc::minor(device),
        found.st_ino()
    )
}

/// The two ends of a pipe that holds `LETTERS` and has no writer any more.
fn filled_pipe() -> File {
    let (reader, mut writer) = std::io::pipe().unwrap();
    writer.write_all(LETTERS.as_bytes()).unwrap();
    File::from(OwnedFd::from(reader))
}

/// A terminal, and the end that controls it.
fn terminal() -> (File, File) {
    let mut ends = [0; 2];
    let [controller, device] = &mut ends;
    let none = std::ptr::null_mut::<libc::c_void>();
    // SAFETY: the call writes two descriptors and takes no name, mode or size. This
    // test then owns both.
    unsafe {
        let made = libc::openpty(controller, device, none.cast(), none.cast(), none.cast());
        assert_eq!(made, 0, "openpty: {}", std::io::Error::last_os_error());
        let [controller, device] = ends.map(|end| File::from(OwnedFd::from_raw_fd(end)));
        (controller, device)
    }
}

/// AC-2 and the table of spec 38 §1.18.
///
/// Promise class: compatibility vector (Linux). MEASURED: in both lanes, what
/// standard input is and what a read at offset 0 gives, for each kind of object in
/// the table, beside what `fstat` tells this test. CLAIMED: the program learns what
/// its input is, and only a file has offsets. THE GAP: a block device is not here.
#[test]
fn standard_input_says_what_it_is() {
    let (folder, path) = letters();
    let empty = folder.path().join("empty");
    File::create(&empty).unwrap();
    let (_controller, device) = terminal();
    let (socket, _other) = UnixStream::pair().unwrap();
    let pipe = filled_pipe();
    let write_only = || File::options().write(true).open(&path).unwrap();
    let of = |file: &File| file.try_clone().unwrap();
    let socket = File::from(OwnedFd::from(socket));
    for (kind, input, read) in [
        ("file", opened(&path), "abcdefgh"),
        ("file", opened(&empty), "end"),
        ("pipe", pipe, "error 29"),
        ("character device", device, "error 29"),
        ("socket", socket, "error 29"),
        ("character device", opened(Path::new("/dev/null")), "end"),
        ("directory", opened(folder.path()), "is a directory"),
        ("file", write_only(), "error 9"),
    ] {
        let said = both("describe in read in", || (of(&input), Stdio::null()));
        assert_eq!(said, format!("{}\n{read}\n", described(kind, &input)));
    }
}

/// Standard input that is closed at the start. The test starts the program itself,
/// since a `timeout` that is written in Rust would open the stream first.
///
/// Promise class: durable invariant. MEASURED: its description and both kinds of
/// read, in both lanes. CLAIMED: it is `/dev/null`, and never a file that the
/// program or its host opened. THE GAP: the start itself is tested in
/// `rt_native_closed_standard_streams`.
#[test]
fn a_closed_input_is_the_null_device() {
    let null = described("character device", &opened(Path::new("/dev/null")));
    let Program { source, native, .. } = acting();
    let mut interpreter = Command::new(KEN);
    interpreter.arg("run").arg(source).arg("--");
    for (lane, mut command) in [("run", interpreter), ("native", Command::new(native))] {
        command
            .args("describe in read in take in".split(' '))
            .env_remove("RUST_MIN_STACK")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        // SAFETY: `close` may be called between fork and exec.
        unsafe {
            command.pre_exec(|| match libc::close(0) {
                0 => Ok(()),
                _ => Err(std::io::Error::last_os_error()),
            });
        }
        let mut child = command.spawn().unwrap();
        let since = Instant::now();
        while child.try_wait().unwrap().is_none() {
            if since.elapsed() > CLOSED_DEADLINE {
                child.kill().unwrap();
                panic!("{lane}: no end in {CLOSED_DEADLINE:?}");
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        // The three lines fit into the pipe.
        let ran = child.wait_with_output().unwrap();
        assert_eq!(ran.status.code(), Some(0), "{lane}: {ran:?}");
        let said = String::from_utf8(ran.stderr).unwrap();
        assert_eq!(said, format!("{null}\nend\nend\n"), "{lane}");
    }
}

/// AC-3.
///
/// Promise class: durable invariant. MEASURED: in both lanes, ordinary reads before
/// and after a read at offset 0, each after a bracket has ended, where this test has
/// read three octets already, and the position that is left. CLAIMED: a read at an
/// offset does not move the position, counts from the start of the file, and the end
/// of a bracket does not close the stream. THE GAP: one read at an offset.
#[test]
fn a_read_at_an_offset_leaves_the_position_alone() {
    let (_folder, path) = letters();
    let mut inputs = Vec::new();
    for _ in 0..2 {
        let mut input = opened(&path);
        input.read_exact(&mut [0; 3]).unwrap();
        inputs.push(input);
    }
    let next = std::cell::Cell::new(0);
    let said = both("take in read in take in describe in take in", || {
        let input = inputs[next.replace(next.get() + 1)].try_clone().unwrap();
        (input, Stdio::null())
    });
    let file = described("file", &opened(&path));
    assert_eq!(said, format!("de\nabcdefgh\nfg\n{file}\nhi\n"));
    let left: Vec<u64> = inputs
        .into_iter()
        .map(|mut input| input.stream_position().unwrap())
        .collect();
    assert_eq!(
        left,
        [9, 9],
        "three octets by this test and six by the program"
    );
}

/// AC-2, the size before and after the file grows, and what `cat f >> f` needs.
///
/// Promise class: durable invariant. MEASURED: in both lanes, the descriptions of
/// input and output for one file and for two, and that of the input after the
/// program has added four octets to it. CLAIMED: each description is of the moment,
/// and device and inode tell one file from two. THE GAP: no other process writes.
#[test]
fn a_description_tells_one_file_from_two_and_follows_its_size() {
    let (folder, path) = letters();
    let appending = |path: &Path| File::options().append(true).open(path).unwrap();
    let said = both("describe in describe out say out describe in", || {
        std::fs::write(&path, LETTERS).unwrap();
        (opened(&path), appending(&path))
    });
    let grown = described("file", &opened(&path));
    let before = grown.replacen("file 16 ", "file 12 ", 1);
    assert_ne!(before, grown);
    assert_eq!(said, format!("{before}\n{before}\nsaid\n{grown}\n"));

    let other = folder.path().join("other");
    std::fs::write(&other, LETTERS).unwrap();
    let said = both("describe in describe out", || {
        (opened(&path), appending(&other))
    });
    let output = described("file", &opened(&other));
    assert_ne!(output, before);
    assert_eq!(said, format!("{grown}\n{output}\n"));
}

/// The object and the rights of each of the three streams (spec 38 §1.18).
///
/// Promise class: normative compatibility vector. MEASURED: in both lanes, with a
/// file of its own behind each stream, the description of each beside what the
/// system tells this test; then a write to held standard input and a read of held
/// standard output and error, each on a descriptor that itself allows both, and the
/// files afterwards. CLAIMED: the program holds the stream it chose, with the rights
/// of that stream, whatever the descriptor allows. THE GAP: `setLength`, `sync` and
/// a listing ask for rights that are absent here too, and are not called.
#[test]
fn each_held_stream_is_the_chosen_one_with_its_own_rights() {
    const BEGUN: &str = "begun\n";
    for (lane, mut command) in acting().lanes() {
        let (folder, input) = letters();
        let [output, errors] = ["output", "errors"].map(|name| folder.path().join(name));
        std::fs::write(&output, "text for output\n").unwrap();
        std::fs::write(&errors, BEGUN).unwrap();
        // The program says what it finds on standard error, so it adds to that file.
        let open = |path: &Path| File::options().read(true).append(true).open(path).unwrap();
        let [is_errors, is_input, is_output] =
            [&errors, &input, &output].map(|path| described("file", &open(path)));
        let ran = command
            .args("describe err describe in describe out write in read out read err".split(' '))
            .stdin(open(&input))
            .stdout(open(&output))
            .stderr(open(&errors))
            .status()
            .unwrap();
        let text = |path: &Path| std::fs::read_to_string(path).unwrap();
        // READ is 1, WRITE is 2 and METADATA is 32.
        let refused = "needs right 2, holds 33\nneeds right 1, holds 32\nneeds right 1, holds 32\n";
        assert_eq!(
            text(&errors),
            format!("{BEGUN}{is_errors}\n{is_input}\n{is_output}\n{refused}"),
            "{lane}"
        );
        assert_eq!(ran.code(), Some(0), "{lane}");
        assert_eq!(text(&input), LETTERS, "{lane}");
        assert_eq!(text(&output), "text for output\n", "{lane}");
    }
}

/// A mapping of held standard input, which has no grant behind it.
///
/// Promise class: durable invariant. MEASURED: in both lanes, four octets of the
/// file in memory, read only, then writable with two of them changed, and the file.
/// CLAIMED: the mapping needs the read right alone for both protections, and its
/// changes stay in memory. THE GAP: one length.
#[test]
fn held_input_can_be_mapped_and_the_file_stays() {
    let (_folder, path) = letters();
    let said = both("view in map in", || (opened(&path), Stdio::null()));
    assert_eq!(said, "abcd\na--d\n");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), LETTERS);
}

/// No descriptor is left.
///
/// Promise class: durable invariant. MEASURED: in both lanes, a program that holds
/// standard input again and again, each time inside the last, until the system
/// refuses, and then reads it. CLAIMED: the refusal is an answer, the brackets
/// around it end as usual, and standard input still works. THE GAP: how many fit
/// differs between the lanes and is not compared.
#[test]
fn the_program_goes_on_when_no_descriptor_is_left() {
    // Checking a program needs fewer than this at once.
    const DESCRIPTORS: libc::rlim_t = 32;
    let (_folder, path) = letters();
    let program = Program::build("held_standard_stream_at_the_limit.ken");
    for (lane, mut command) in program.lanes() {
        let limit = libc::rlimit {
            rlim_cur: DESCRIPTORS,
            rlim_max: DESCRIPTORS,
        };
        // SAFETY: the forked process alone gets the limit, through one call.
        unsafe {
            command.pre_exec(move || match libc::setrlimit(libc::RLIMIT_NOFILE, &limit) {
                0 => Ok(()),
                _ => Err(std::io::Error::last_os_error()),
            });
        }
        let ran = command
            .args(vec!["again"; DESCRIPTORS as usize])
            .stdin(opened(&path))
            .output()
            .unwrap();
        assert_eq!(ran.status.code(), Some(0), "{lane}: {ran:?}");
        let said = String::from_utf8(ran.stdout).unwrap();
        let (first, held) = said.split_once('\n').unwrap();
        assert_eq!(first, "no descriptor", "{lane}: {said}");
        let held: Vec<&str> = held.lines().collect();
        assert!(!held.is_empty(), "{lane}: nothing was held");
        assert!(held.iter().all(|line| *line == "held"), "{lane}: {said}");
    }
}

/// The row of the bracket (spec 36 §2.1).
///
/// Promise class: durable invariant. MEASURED: `ken check` of a caller that declares
/// both labels, and of the same caller with either label alone. CLAIMED: a reader of
/// a program's row sees that it looks at a standard stream. THE GAP: one caller.
#[test]
fn a_caller_names_both_effects() {
    // Inside the checkout, so the caller resolves the catalog.
    let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    for (row, accepted) in [("Console, FS", true), ("FS", false), ("Console", false)] {
        let source = folder.path().join("caller.ken");
        let text = format!(
            "program capabilities FS ANone\n\n\
             import Capability.Process.Exit (host_bind, host_pure)\n\n\
             import Capability.System.Resource\n  \
             (ResourceBodyOk, ResourceBodyResult, ResourceBracketResult, withStandardStream)\n\n\
             const Held : Type = Result IOError (ResourceBracketResult Unit Unit)\n\n\
             proc caller : HostIO ANone Held visits [{row}] =\n  \
             withStandardStream ANone Unit Unit ConsoleStream.Stdin\n    \
             (λ_. host_pure ANone (ResourceBodyResult Unit Unit)\n      \
             (ResourceBodyOk Unit Unit MkUnit))\n\n\
             proc main (_input : ProcessInput) (_caps : ProgramCaps ANone)\n  \
             : HostIO ANone ExitCode visits [Console, FS] =\n  \
             host_bind ANone Held ExitCode caller\n    \
             (λ_. host_pure ANone ExitCode ExitCode.Success)\n"
        );
        std::fs::write(&source, text).unwrap();
        let checked = bounded(Path::new(KEN), RUN_DEADLINE)
            .arg("check")
            .arg(&source)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&checked.stderr);
        assert_eq!(checked.status.success(), accepted, "[{row}]: {said}");
        let escapes = said.contains("EffectEscapes in 'caller'");
        assert_eq!(escapes, !accepted, "[{row}]: {said}");
    }
}
