//! RT-CONSOLE-STANDARD-INPUT-METADATA: a program holds a standard stream as the
//! open file that it stands for (spec 38 §1.18), and `ken run` and the native
//! program answer alike.
//!
//! The program takes pairs of an act and a stream, performs each through a bracket
//! of its own, and writes what it found as one line to standard error. It has the
//! authority `NoAccess`. `take` and `say` are the ordinary read of standard input, two
//! octets at a time, and the ordinary write of `more` to standard output.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::io::{Read, Seek, Write};
use std::os::fd::{FromRawFd, OwnedFd};
use std::os::linux::fs::MetadataExt;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

const KEN: &str = env!("CARGO_BIN_EXE_ken");
const PROFILE: &str = include_str!("fixtures/rt_native_result_join_phase/profile.json");
const LETTERS: &str = "abcdefghijkl";

/// The deadlines. `timeout` ends a run that waits for ever.
const BUILD_DEADLINE: &str = "600s";
const RUN_DEADLINE: &str = "120s";
/// The same for a program that a test starts itself.
const DEADLINE: Duration = Duration::from_secs(120);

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

/// `program` in both lanes, each started by the test itself: a `timeout` that is
/// written in Rust would open a closed stream first.
fn unbounded(program: &Program) -> [(&'static str, Command); 2] {
    let mut interpreter = Command::new(KEN);
    interpreter.arg("run").arg(&program.source).arg("--");
    let mut lanes = [
        ("run", interpreter),
        ("native", Command::new(&program.native)),
    ];
    for (_, command) in &mut lanes {
        command.env_remove("RUST_MIN_STACK");
    }
    lanes
}

/// Closes these streams in the child, just before the program starts.
fn closing(command: &mut Command, streams: &'static [i32]) {
    // SAFETY: `close` may be called between fork and exec, and nothing in the child
    // uses its standard streams before the program does.
    unsafe {
        command.pre_exec(move || {
            for stream in streams {
                if libc::close(*stream) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
            }
            Ok(())
        });
    }
}

/// A program that a test started. It does not outlive the test.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Asks again and again, until there is an answer.
fn in_time<T>(what: &str, mut ask: impl FnMut() -> Option<T>) -> T {
    let since = Instant::now();
    loop {
        if let Some(answer) = ask() {
            return answer;
        }
        assert!(
            since.elapsed() < DEADLINE,
            "{what}: no answer in {DEADLINE:?}"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Standard input that is closed at the start.
///
/// Promise class: durable invariant. MEASURED: its description and both kinds of
/// read, in both lanes. CLAIMED: it is `/dev/null`, and never a file that the
/// program or its host opened. THE GAP: the next row looks at the other streams.
#[test]
fn a_closed_input_is_the_null_device() {
    let null = described("character device", &opened(Path::new("/dev/null")));
    for (lane, mut command) in unbounded(acting()) {
        command
            .args("describe in read in take in".split(' '))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        closing(&mut command, &[0]);
        let mut running = Running(command.spawn().unwrap());
        let ended = in_time(lane, || running.0.try_wait().unwrap());
        // The three lines fit into the pipe.
        let mut said = String::new();
        let mut errors = running.0.stderr.take().unwrap();
        errors.read_to_string(&mut said).unwrap();
        assert_eq!(said, format!("{null}\nend\nend\n"), "{lane}");
        assert_eq!(ended.code(), Some(0), "{lane}");
    }
}

/// The program that holds its three streams, or, in `ken run`, the process that
/// `ken` runs it in.
fn holder(lane: &str, process: u32) -> Option<u32> {
    if lane == "native" {
        return Some(process);
    }
    let children = format!("/proc/{process}/task/{process}/children");
    let children = std::fs::read_to_string(children).ok()?;
    children.split_whitespace().next()?.parse().ok()
}

/// Each descriptor of the process: its number, what it stands for and its flags.
fn descriptors(process: u32) -> Option<Vec<(i32, PathBuf, i32)>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(format!("/proc/{process}/fd")).ok()? {
        let number = entry.ok()?.file_name().into_string().ok()?;
        // One that is closed in between is left out.
        let Ok(path) = std::fs::read_link(format!("/proc/{process}/fd/{number}")) else {
            continue;
        };
        let Ok(info) = std::fs::read_to_string(format!("/proc/{process}/fdinfo/{number}")) else {
            continue;
        };
        let flags = info.lines().find_map(|line| line.strip_prefix("flags:"))?;
        found.push((
            number.parse().ok()?,
            path,
            i32::from_str_radix(flags.trim(), 8).ok()?,
        ));
    }
    found.sort();
    Some(found)
}

/// Every stream, open or closed at the start, and the descriptor that holds it.
///
/// Promise class: durable invariant. MEASURED: in both lanes, with no stream closed,
/// with each of the three and with all of them, what the descriptors 0 to 2 of a
/// program stand for while it holds its three streams, how a replaced one is open,
/// and the descriptors from 3 on that stand for the same objects. CLAIMED: a closed
/// stream is `/dev/null`, open for reading and writing, an open one stays what it
/// was, and each is held through a close-on-exec descriptor of its own. THE GAP: the
/// objects are seen from outside; the program's own descriptions are in other rows.
#[test]
fn each_stream_is_held_through_a_descriptor_of_its_own() {
    static BUILT: OnceLock<Program> = OnceLock::new();
    let program = BUILT.get_or_init(|| Program::build("every_standard_stream_held.ken"));
    let ways: [&'static [i32]; 5] = [&[], &[0], &[1], &[2], &[0, 1, 2]];
    for (at, closed) in ways.into_iter().enumerate() {
        for lane_at in 0..2 {
            let [run, native] = unbounded(program);
            let (lane, mut command) = [run, native].into_iter().nth(lane_at).unwrap();
            let what = format!("{lane}, way {at}, closed: {closed:?}");
            let folder = tempfile::tempdir().unwrap();
            let own = ["input", "output", "errors"].map(|name| {
                let path = folder.path().join(name);
                std::fs::write(&path, LETTERS).unwrap();
                std::fs::canonicalize(path).unwrap()
            });
            let open = |path: &Path| File::options().read(true).append(true).open(path).unwrap();
            command
                .stdin(open(&own[0]))
                .stdout(open(&own[1]))
                .stderr(open(&own[2]));
            closing(&mut command, closed);
            let mut running = Running(command.spawn().unwrap());
            let expected: Vec<PathBuf> = (0..3)
                .map(|stream| match closed.contains(&stream) {
                    true => PathBuf::from("/dev/null"),
                    false => own[stream as usize].clone(),
                })
                .collect();
            let duplicates = |found: &[(i32, PathBuf, i32)]| -> Vec<(PathBuf, bool)> {
                let held = found.iter().filter(|(number, path, _)| {
                    *number > 2 && (path == Path::new("/dev/null") || own.contains(path))
                });
                let mut held: Vec<_> = held
                    .map(|(_, path, flags)| (path.clone(), flags & libc::O_CLOEXEC != 0))
                    .collect();
                held.sort();
                held
            };
            let found = in_time(&what, || {
                assert_eq!(running.0.try_wait().unwrap(), None, "{what}");
                let found = descriptors(holder(lane, running.0.id())?)?;
                (duplicates(&found).len() >= 3).then_some(found)
            });
            for stream in 0..3 {
                let (number, path, flags) = &found[stream];
                assert_eq!(*number, stream as i32, "{what}: {found:?}");
                assert_eq!(*path, expected[stream], "{what}: {found:?}");
                let access = flags & libc::O_ACCMODE;
                assert_eq!(access, libc::O_RDWR, "{what}: {found:?}");
            }
            let mut held: Vec<_> = expected.into_iter().map(|path| (path, true)).collect();
            held.sort();
            assert_eq!(duplicates(&found), held, "{what}: {found:?}");
        }
    }
}

/// AC-3.
///
/// Promise class: durable invariant. MEASURED: in both lanes, ordinary reads before
/// and after a read at offset 0 and a read of a range from there, each after a
/// bracket has ended, where this test has read three octets already, and the position
/// that is left. CLAIMED: a read at an offset does not move the position, counts from
/// the start of the file, and the end of a bracket does not close the stream. THE
/// GAP: one read of each kind.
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
    let said = both("take in read in take in range in take in", || {
        let input = inputs[next.replace(next.get() + 1)].try_clone().unwrap();
        (input, Stdio::null())
    });
    assert_eq!(said, "de\nabcdefgh\nfg\nabcdef\nhi\n");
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
/// system tells this test; then a read, a write, a new length and a sync of each, on
/// descriptors that themselves allow all four; then the streams used in the ordinary
/// way; and the files afterwards. CLAIMED: the program holds the stream it chose, with the rights of
/// that stream, whatever the descriptor allows, and the stream outlives the bracket.
/// THE GAP: a sync that is done leaves no trace, so only its refusal is seen.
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
            .args("describe err describe in describe out".split(' '))
            .args("read in write in cut in sync in".split(' '))
            .args("read out write out cut out sync out".split(' '))
            .args("read err write err cut err sync err".split(' '))
            .args("take in say out".split(' '))
            .stdin(open(&input))
            .stdout(open(&output))
            .stderr(open(&errors))
            .status()
            .unwrap();
        let text = |path: &Path| std::fs::read_to_string(path).unwrap();
        // READ is 1, WRITE is 2 and METADATA is 32.
        let of_input = "needs right 2, holds 33\n".repeat(3);
        let of_output = "needs right 2, holds 32\n".repeat(3);
        let of_output = format!("needs right 1, holds 32\n{of_output}");
        let transfers = format!("abcdefgh\n{of_input}{of_output}{of_output}");
        assert_eq!(
            text(&errors),
            format!("{BEGUN}{is_errors}\n{is_input}\n{is_output}\n{transfers}ab\nsaid\n"),
            "{lane}"
        );
        assert_eq!(ran.code(), Some(0), "{lane}");
        assert_eq!(text(&input), LETTERS, "{lane}");
        assert_eq!(text(&output), "text for output\nmore", "{lane}");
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

/// A held stream is no folder.
///
/// Promise class: durable invariant. MEASURED: `ken check` of a program whose body
/// asks for the entries of what it holds, and of the same program where the body
/// asks for a description. CLAIMED: a held stream cannot be passed where a folder is
/// needed, so no listing of one is ever asked for. THE GAP: the refusal is known by
/// its kind, a type mismatch, and not by its text.
#[test]
fn a_held_stream_is_no_folder() {
    // Inside the checkout, so the program resolves the catalog.
    let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    for (home, operation, answer, accepted) in [
        ("IO", "readDirectoryBatch", "DirectoryProgress", false),
        ("Resource", "resourceMetadata", "FileMetadata", true),
    ] {
        let source = folder.path().join("lists.ken");
        let text = format!(
            "program capabilities FS NoAccess\n\n\
             import Capability.Process.Exit (host_bind, host_pure)\n\n\
             import Capability.System.{home} ({operation})\n\n\
             import Capability.System.Resource\n  \
             (ResourceBodyOk, ResourceBodyResult, ResourceBracketResult, withStandardStream)\n\n\
             const Body : Type = ResourceBodyResult Unit Unit\n\n\
             const Held : Type = Result IOError (ResourceBracketResult Unit Unit)\n\n\
             proc asks (held : Resource ResourceKind.FsHandle)\n  \
             : HostIO NoAccess Body visits [FS] =\n  \
             host_bind NoAccess (Result ResourceError {answer}) Body\n    \
             ({operation} NoAccess held)\n    \
             (λ_. host_pure NoAccess Body (ResourceBodyOk Unit Unit MkUnit))\n\n\
             proc main (_input : ProcessInput) (_caps : ProgramCaps NoAccess)\n  \
             : HostIO NoAccess ExitCode visits [Console, FS] =\n  \
             host_bind NoAccess Held ExitCode\n    \
             (withStandardStream NoAccess Unit Unit ConsoleStream.Stdin asks)\n    \
             (λ_. host_pure NoAccess ExitCode ExitCode.Success)\n"
        );
        std::fs::write(&source, text).unwrap();
        let checked = bounded(Path::new(KEN), RUN_DEADLINE)
            .arg("check")
            .arg(&source)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&checked.stderr);
        assert_eq!(checked.status.success(), accepted, "{operation}: {said}");
        assert_eq!(
            said.contains("TypeMismatch"),
            !accepted,
            "{operation}: {said}"
        );
    }
}

/// The row of the bracket (spec 36 §2.1), and where its name comes from.
///
/// Promise class: durable invariant. MEASURED: `ken check` of a caller that declares
/// both labels, of the same caller with either label alone, and of the same without
/// the import of the bracket: which are refused, and what each refusal names. CLAIMED:
/// a reader of a program's row sees that it looks at a standard stream, and the
/// bracket is no name of the prelude. THE GAP: one caller.
#[test]
fn a_caller_names_both_effects() {
    // Inside the checkout, so the caller resolves the catalog.
    let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let bracket = ", withStandardStream";
    for (row, import, refusal) in [
        ("Console, FS", bracket, None),
        ("FS", bracket, Some("EffectEscapes in 'caller': Console ")),
        ("Console", bracket, Some("EffectEscapes in 'caller': FS ")),
        (
            "Console, FS",
            "",
            Some("UnboundName { name: \"withStandardStream\""),
        ),
    ] {
        let source = folder.path().join("caller.ken");
        let text = format!(
            "program capabilities FS NoAccess\n\n\
             import Capability.Process.Exit (host_bind, host_pure)\n\n\
             import Capability.System.Resource\n  \
             (ResourceBodyOk, ResourceBodyResult, ResourceBracketResult{import})\n\n\
             const Held : Type = Result IOError (ResourceBracketResult Unit Unit)\n\n\
             proc caller : HostIO NoAccess Held visits [{row}] =\n  \
             withStandardStream NoAccess Unit Unit ConsoleStream.Stdin\n    \
             (λ_. host_pure NoAccess (ResourceBodyResult Unit Unit)\n      \
             (ResourceBodyOk Unit Unit MkUnit))\n\n\
             proc main (_input : ProcessInput) (_caps : ProgramCaps NoAccess)\n  \
             : HostIO NoAccess ExitCode visits [Console, FS] =\n  \
             host_bind NoAccess Held ExitCode caller\n    \
             (λ_. host_pure NoAccess ExitCode ExitCode.Success)\n"
        );
        std::fs::write(&source, text).unwrap();
        let checked = bounded(Path::new(KEN), RUN_DEADLINE)
            .arg("check")
            .arg(&source)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&checked.stderr);
        let what = format!("[{row}]{import}: {said}");
        assert_eq!(checked.status.success(), refusal.is_none(), "{what}");
        assert!(said.contains(refusal.unwrap_or_default()), "{what}");
    }
}
