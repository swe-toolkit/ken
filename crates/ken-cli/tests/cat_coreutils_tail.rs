//! APP-COREUTILS-TAIL-DROP-IN: `examples/tail/tail.ken.md`, checked and run.
//!
//! `fixtures/coreutils_tail/gnu.txt` has the files, the arguments and what GNU coreutils
//! 9.7 `tail` gave for them with `LC_ALL=C`. No test runs a `tail` program. The tests
//! named `*_as_stated` pin the tool's own answers and say what GNU does.
//!
//! A `ken run` of this tool spends most of its time checking it. So a row test checks the
//! tool once, forks, and runs the checked program in one child for each row, on the real
//! host, with the library function behind `ken run`.
#![cfg(target_os = "linux")]

use std::alloc::{GlobalAlloc, Layout, System};
use std::ffi::{CString, OsStr};
use std::fs::File;
use std::io::{self, Seek, SeekFrom, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

use ken_elaborator::capabilities;
use ken_elaborator::modules::{discover_source_path, SourcePathKind};
use ken_elaborator::{ElabEnv, ElabResult};
use ken_interp::eval::{
    CapabilityDenied, ConsoleStream, FsOpKind, FsTarget, HostCreatePolicy, HostFileMetadata,
    HostHandler, HostRead, PosixHost, Resolution, ResolveError,
};
use num_bigint::BigInt;

// Counts the memory that this process holds, so that a row can tell what its run held
// at most. Resident memory also counts what the allocator keeps for later use.
struct Counting;

static HELD: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call goes to the system's allocator unchanged. The provided
// `alloc_zeroed` calls `alloc`.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let held = HELD.fetch_add(layout.size(), Relaxed) + layout.size();
        MOST.fetch_max(held, Relaxed);
        // SAFETY: the caller's promise about `layout` is handed on.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        HELD.fetch_sub(layout.size(), Relaxed);
        // SAFETY: `at` came from this allocator, with this layout.
        unsafe { System.dealloc(at, layout) }
    }

    unsafe fn realloc(&self, at: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        HELD.fetch_sub(layout.size(), Relaxed);
        let held = HELD.fetch_add(size, Relaxed) + size;
        MOST.fetch_max(held, Relaxed);
        // SAFETY: `at` came from this allocator, with this layout, and the caller's
        // promise about `size` is handed on.
        unsafe { System.realloc(at, layout, size) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

// One run of `ken run`. Checking the tool alone takes about 15 s of processor time.
const RUN: Duration = Duration::from_secs(600);

// One row in a forked child, without the checking.
const ROW: Duration = Duration::from_secs(120);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these rows run
// on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

/// What the tool asks for in one read, `block_size` in its text.
const BLOCK: usize = 4096;

const ROWS: &str = include_str!("fixtures/coreutils_tail/gnu.txt");

/// The same for a `tail` that follows, in GNU's way of looking at the files in turn.
const FOLLOW_ROWS: &str = include_str!("fixtures/coreutils_tail/follow.txt");

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/tail/tail.ken.md")
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stdout {
    Kept,
    /// `/dev/full`, which refuses every write.
    Full,
    /// A file that takes so many octets and refuses the rest.
    Room(u64),
    /// `/dev/null`, open for reading only.
    ReadOnly,
    /// A pipe that nobody reads.
    Gone,
}

#[derive(Clone, Debug)]
enum Stdin {
    Closed,
    /// The folder in which the row runs.
    Folder,
    /// A regular file, read from an offset on.
    File(Vec<u8>, u64),
    Pipe(Vec<u8>),
    /// Each read gets one of these texts, and then the end of the input.
    Pieces(Vec<Vec<u8>>),
    /// The same, but the input does not end: a read after the last text waits for ever.
    Endless(Vec<Vec<u8>>),
}

#[derive(Clone, Debug)]
struct Row {
    group: &'static str,
    args: Vec<Vec<u8>>,
    posix: Option<Vec<u8>>,
    version: Option<Vec<u8>>,
    stdin: Stdin,
    stdout: Stdout,
    /// Where the row runs, if not in the folder of its table.
    folder: Option<PathBuf>,
    /// What makes the files of a row that runs in a new folder.
    setup: Option<String>,
    /// What is done while the tool follows.
    steps: Vec<String>,
    after_the_name: Option<String>,
    turns: Option<(usize, bool)>,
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
            posix: None,
            version: None,
            stdin: Stdin::File(Vec::new(), 0),
            stdout: Stdout::Kept,
            folder: None,
            setup: None,
            steps: Vec::new(),
            after_the_name: None,
            turns: None,
            output: Vec::new(),
            errors: Vec::new(),
            exit: 0,
        }
    }

    /// The row fails with these lines on stderr, each after the tool's name.
    fn fails(mut self, lines: &[&str]) -> Row {
        for line in lines {
            self.errors
                .extend([b"tail: ", line.as_bytes(), b"\n"].concat());
        }
        self.exit = 1;
        self
    }

    fn gives(mut self, output: &[u8]) -> Row {
        self.output = output.to_vec();
        self
    }

    fn reads(mut self, stdin: Stdin) -> Row {
        self.stdin = stdin;
        self
    }

    /// The row runs in a new folder that `setup` fills, and `steps` are made while it runs.
    fn with(mut self, setup: &str, steps: &[&str]) -> Row {
        self.setup = Some(setup.to_owned());
        self.steps = steps.iter().map(|step| step.to_string()).collect();
        self
    }

    /// Lines on stderr that do not end the run.
    fn says(mut self, lines: &[&str]) -> Row {
        self = self.fails(lines);
        self.exit = RUNS;
        self
    }

    fn into(mut self, stdout: Stdout) -> Row {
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

/// The numbers from the first to the second of `bounds`, one on each line.
fn counted(bounds: &str) -> Vec<u8> {
    let (first, last) = bounds.split_once(' ').unwrap();
    numbers(first.parse().unwrap(), last.parse().unwrap())
}

fn numbers(first: u32, last: u32) -> Vec<u8> {
    (first..=last)
        .flat_map(|n| format!("{n}\n").into_bytes())
        .collect()
}

/// `is TEXT`, or `count N` for the numbers from 1 to N.
fn contents(form: &str) -> Vec<u8> {
    let (form, text) = form.split_once(' ').unwrap_or((form, ""));
    match form {
        "count" => numbers(1, text.parse().unwrap()),
        "is" => unescaped(text),
        other => panic!("form {other}"),
    }
}

/// `stdin HOW OFFSET CONTENTS`.
fn stdin_of(text: &str) -> Stdin {
    let mut words = text.splitn(3, ' ');
    let (how, offset) = (words.next().unwrap(), words.next().unwrap());
    let text = contents(words.next().unwrap_or("is"));
    match how {
        "file" => Stdin::File(text, offset.parse().unwrap()),
        "pipe" => Stdin::Pipe(text),
        "folder" => Stdin::Folder,
        other => panic!("stdin {other}"),
    }
}

/// The rows of the fixture, in order. Below a line `$ ARGUMENTS` come what differs from
/// the usual surroundings, the output and the exit code. In the output `| TEXT` is a
/// line, `|- TEXT` one without its newline, and `# A B` are the numbers from A to B.
/// `! TEXT` is a line on stderr. `+ SETUP` and `> STEP` are for `sh`, and `runs` means that
/// the tool did not end.
fn gnu_rows(text: &'static str) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    let mut group = "";
    for line in text.lines() {
        let (mark, text) = line.split_once(' ').unwrap_or((line, ""));
        match mark {
            "" | "file" | "link" => continue,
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
        // The comment at the top has the mark of `# A B`, but stands before any row.
        let Some(row) = rows.last_mut() else { continue };
        match mark {
            "posix" => row.posix = Some(Vec::new()),
            "version" => row.version = Some(unescaped(text)),
            "stdin" => row.stdin = stdin_of(text),
            "in" => row.folder = Some(text.into()),
            "full" => row.stdout = Stdout::Full,
            "|" => row.output.extend([&unescaped(text)[..], b"\n"].concat()),
            "|-" => row.output.extend(unescaped(text)),
            "#" => row.output.extend(counted(text)),
            "!" => row.errors.extend([&unescaped(text)[..], b"\n"].concat()),
            "+" => row.setup = Some(text.to_owned()),
            ">" => row.steps.push(text.to_owned()),
            "exit" => row.exit = text.parse().unwrap(),
            "runs" => row.exit = RUNS,
            other => panic!("mark {other}"),
        }
    }
    rows
}

/// A folder with the files of the fixture and its links, the folder `d`, and no right to
/// read `w`.
fn folder() -> tempfile::TempDir {
    let made = tempfile::tempdir_in("/tmp").unwrap();
    let at = |name: &str| made.path().join(OsStr::from_bytes(&unescaped(name)));
    for line in ROWS.lines() {
        if let Some((name, form)) = line.strip_prefix("file ").and_then(|l| l.split_once(' ')) {
            std::fs::write(at(name), contents(form)).unwrap();
        }
        if let Some((link, to)) = line.strip_prefix("link ").and_then(|l| l.split_once(' ')) {
            std::os::unix::fs::symlink(to, at(link)).unwrap();
        }
    }
    std::fs::set_permissions(at("w"), PermissionsExt::from_mode(0)).unwrap();
    std::fs::create_dir(at("d")).unwrap();
    made
}

type Program = (ElabEnv, Vec<ElabResult>);

/// The text of the tool and the catalog that `ken run` finds for it.
fn source_and_roots() -> (String, Vec<PathBuf>) {
    let found = discover_source_path(&tool()).expect("the tool exists");
    let source = std::fs::read_to_string(&found.canonical).expect("read the tool");
    let SourcePathKind::Isolated(root) = found.kind else {
        panic!("the tool is not a catalog package");
    };
    (source, root.into_iter().collect())
}

/// Checks the tool the way `ken run` does.
fn checked_tool() -> Program {
    let (source, roots) = source_and_roots();
    let mut env = ElabEnv::new().expect("elaborator starts");
    let results = env
        .elaborate_isolated_ken_md_file_strict_v1(&roots, &source)
        .unwrap_or_else(|error| panic!("the tool does not check: {error:?}"));
    (env, results)
}

/// The host of a row that follows. It does not sleep. When the tool wants to, the row's
/// next step is made, and so the tool looks again right after it. After each step the tool
/// gets `LOOKS` looks, so that it also looks when nothing has changed. After the last
/// step's looks the row is over.
struct ScriptedHost {
    posix: PosixHost,
    steps: std::vec::IntoIter<String>,
    /// A step to make in the same look as the first of `steps`, after the tool has asked
    /// what the name leads to.
    after_the_name: Option<String>,
    stepped: bool,
    sleeps: usize,
    now: BigInt,
    /// Where the row leaves what it found, for the parent.
    kept: PathBuf,
    /// Look this often instead of making steps, and whether to add a line to `f` each time.
    turns: Option<(usize, bool)>,
    least: [usize; 2],
}

const LOOKS: usize = 3;

/// The exit code of a row whose tool still ran after its last step. The host ends it.
const RUNS: i32 = -1;

/// Runs a step of a row, which this file or the fixture spells out. It names files in the
/// row's own folder only.
fn shell(step: &str, folder: Option<&Path>) {
    let mut command = Command::new("sh");
    command.args(["-c", step]).stdin(Stdio::null());
    command.stdout(Stdio::null());
    if let Some(folder) = folder {
        command.current_dir(folder);
    }
    assert!(command.status().expect("run sh").success(), "{step}");
}

impl ScriptedHost {
    fn new(row: &Row, kept: PathBuf) -> ScriptedHost {
        ScriptedHost {
            posix: PosixHost::new(),
            steps: row.steps.clone().into_iter(),
            after_the_name: row.after_the_name.clone(),
            stepped: false,
            sleeps: 0,
            now: BigInt::from(0),
            kept,
            turns: row.turns,
            least: [usize::MAX; 2],
        }
    }

    fn end(&self) -> ! {
        std::fs::write(self.kept.join("code"), RUNS.to_string()).unwrap();
        // SAFETY: this is a forked child, which `_exit` ends at once. What the tool wrote
        // and did not get out is lost, as it is for a tool that a signal ends.
        unsafe { libc::_exit(0) }
    }

    /// Takes the least memory held in the looks up to a tenth of all, and in the last half.
    fn take_turn(&mut self, turns: usize, grows: bool) {
        for (window, last) in [turns / 10, turns].into_iter().enumerate() {
            if self.sleeps > last / 2 && self.sleeps <= last {
                self.least[window] = self.least[window].min(HELD.load(Relaxed));
            }
        }
        if self.sleeps == turns {
            let [early, late] = self.least;
            std::fs::write(self.kept.join("least"), format!("{early} {late}")).unwrap();
            self.end();
        }
        if grows {
            let mut file = File::options().append(true).open("f").unwrap();
            file.write_all(b"a line of thirty-two octets, ok\n")
                .unwrap();
        }
    }
}

impl HostHandler for ScriptedHost {
    type Handle = <PosixHost as HostHandler>::Handle;

    fn clock_monotonic_now(&mut self) -> BigInt {
        self.now = self.posix.clock_monotonic_now();
        self.now.clone()
    }

    fn clock_sleep_until(&mut self, deadline: BigInt) {
        self.sleeps += 1;
        if let Some((turns, grows)) = self.turns {
            return self.take_turn(turns, grows);
        }
        if self.sleeps == 1 {
            let interval = &deadline - &self.now;
            std::fs::write(self.kept.join("interval"), format!("{interval} {deadline}")).unwrap();
        }
        if self.sleeps % LOOKS == 1 {
            match self.steps.next() {
                Some(step) => shell(&step, None),
                None => self.end(),
            }
            self.stepped = true;
        }
    }

    fn mint_fs_cap(&self, authority: capabilities::Authority) -> capabilities::Cap {
        self.posix.mint_fs_cap(authority)
    }

    fn mint_fs_cap_for_root(
        &self,
        authority: capabilities::Authority,
        root: &capabilities::FsRootSpec,
        symlink: capabilities::SymlinkPolicy,
        effective_uid: ken_host::EffectiveUidSnapshotV1,
    ) -> io::Result<capabilities::Cap> {
        self.posix
            .mint_fs_cap_for_root(authority, root, symlink, effective_uid)
    }

    fn console_read(&mut self, stream: ConsoleStream, limit: usize) -> io::Result<HostRead> {
        self.posix.console_read(stream, limit)
    }

    fn console_write(&mut self, stream: ConsoleStream, bytes: &[u8]) -> io::Result<()> {
        self.posix.console_write(stream, bytes)
    }

    fn console_finish_line(&mut self, stream: ConsoleStream) -> io::Result<()> {
        self.posix.console_finish_line(stream)
    }

    fn console_flush(&mut self, stream: ConsoleStream) -> io::Result<()> {
        self.posix.console_flush(stream)
    }

    fn console_is_terminal(&mut self, stream: ConsoleStream) -> bool {
        self.posix.console_is_terminal(stream)
    }

    fn clock_wall_now(&mut self) -> BigInt {
        self.posix.clock_wall_now()
    }

    fn entropy_random_bytes(&mut self, count: u64) -> io::Result<Vec<u8>> {
        self.posix.entropy_random_bytes(count)
    }

    fn fs_denied(&mut self, denial: CapabilityDenied) {
        self.posix.fs_denied(denial)
    }

    fn fs_after_resolve(&mut self) {
        self.posix.fs_after_resolve()
    }

    fn fs_resolve(
        &mut self,
        root: &capabilities::FsHandle,
        target: &FsTarget,
        op: FsOpKind,
        last: ken_host::LastLinkV1,
        symlink: capabilities::SymlinkPolicy,
    ) -> Result<Resolution<Self::Handle>, ResolveError> {
        self.posix.fs_resolve(root, target, op, last, symlink)
    }

    fn fs_read_at(&mut self, handle: &Self::Handle) -> io::Result<Vec<u8>> {
        self.posix.fs_read_at(handle)
    }

    fn fs_write_at(
        &mut self,
        handle: &Self::Handle,
        policy: HostCreatePolicy,
        bytes: &[u8],
    ) -> io::Result<()> {
        self.posix.fs_write_at(handle, policy, bytes)
    }

    fn fs_create_file_at(
        &mut self,
        parent: &Self::Handle,
        leaf: &[u8],
        policy: HostCreatePolicy,
        bytes: &[u8],
    ) -> io::Result<()> {
        self.posix.fs_create_file_at(parent, leaf, policy, bytes)
    }

    fn fs_append_at(&mut self, handle: &Self::Handle, bytes: &[u8]) -> io::Result<()> {
        self.posix.fs_append_at(handle, bytes)
    }

    fn fs_create_append_at(
        &mut self,
        parent: &Self::Handle,
        leaf: &[u8],
        bytes: &[u8],
    ) -> io::Result<()> {
        self.posix.fs_create_append_at(parent, leaf, bytes)
    }

    fn fs_metadata_at(&mut self, handle: &Self::Handle) -> io::Result<HostFileMetadata> {
        let seen = self.posix.fs_metadata_at(handle);
        if let Some(step) = self.after_the_name.take_if(|_| self.stepped) {
            shell(&step, None);
        }
        seen
    }

    fn fs_create_directory_at(
        &mut self,
        parent: &Self::Handle,
        leaf: &[u8],
        private: bool,
    ) -> io::Result<()> {
        self.posix.fs_create_directory_at(parent, leaf, private)
    }

    fn fs_remove_file_at(&mut self, parent: &Self::Handle, leaf: &[u8]) -> io::Result<()> {
        self.posix.fs_remove_file_at(parent, leaf)
    }

    fn fs_remove_directory_at(
        &mut self,
        parent: &Self::Handle,
        leaf: &[u8],
        recursive: bool,
    ) -> io::Result<()> {
        self.posix.fs_remove_directory_at(parent, leaf, recursive)
    }

    fn fs_rename_at(
        &mut self,
        from_parent: &Self::Handle,
        from_leaf: &[u8],
        to_parent: &Self::Handle,
        to_leaf: &[u8],
    ) -> io::Result<()> {
        self.posix
            .fs_rename_at(from_parent, from_leaf, to_parent, to_leaf)
    }

    fn fs_read_link_at(&mut self, parent: &Self::Handle, leaf: &[u8]) -> io::Result<Vec<u8>> {
        self.posix.fs_read_link_at(parent, leaf)
    }

    fn fs_create_symbolic_link_at(
        &mut self,
        text: &[u8],
        parent: &Self::Handle,
        leaf: &[u8],
        directory_leaf: bool,
    ) -> io::Result<()> {
        self.posix
            .fs_create_symbolic_link_at(text, parent, leaf, directory_leaf)
    }

    fn fs_create_hard_link_at(
        &mut self,
        from_parent: &Self::Handle,
        from_leaf: &[u8],
        to_parent: &Self::Handle,
        to_leaf: &[u8],
        directory_leaf: bool,
    ) -> io::Result<()> {
        self.posix.fs_create_hard_link_at(
            from_parent,
            from_leaf,
            to_parent,
            to_leaf,
            directory_leaf,
        )
    }

    fn fs_set_times_at(
        &mut self,
        handle: &Self::Handle,
        accessed: ken_host::FileTimeV1,
        modified: ken_host::FileTimeV1,
    ) -> io::Result<()> {
        self.posix.fs_set_times_at(handle, accessed, modified)
    }

    fn fs_change_owner_at(
        &mut self,
        handle: &Self::Handle,
        owner: ken_host::OwnerNumberV1,
        group: ken_host::OwnerNumberV1,
    ) -> io::Result<()> {
        self.posix.fs_change_owner_at(handle, owner, group)
    }

    fn fs_change_mode_at(&mut self, handle: &Self::Handle, mode: u16) -> io::Result<()> {
        self.posix.fs_change_mode_at(handle, mode)
    }

    fn fs_probe_directory_at(&mut self, parent: &Self::Handle, leaf: &[u8]) -> io::Result<()> {
        self.posix.fs_probe_directory_at(parent, leaf)
    }
}

/// Runs `main` of the checked program in this forked child, in `dir`, with `streams`
/// for its standard streams.
///
/// Gives the exit code, and how much of what the run held was its record of every read
/// and write. Only the function that runs a row here keeps one, not `ken run`.
fn run_row(
    program: Program,
    row: &Row,
    dir: &Path,
    streams: [File; 3],
    kept: &Path,
) -> Result<(i32, usize), String> {
    let (env, results) = program;
    std::env::set_current_dir(dir).map_err(|error| error.to_string())?;
    for (file, stream) in streams.iter().zip(0..) {
        // SAFETY: both descriptors are open, and this process is a forked child whose
        // standard streams nothing else uses.
        if unsafe { libc::dup2(file.as_raw_fd(), stream) } != stream {
            return Err(std::io::Error::last_os_error().to_string());
        }
    }
    drop(streams);
    if matches!(row.stdin, Stdin::Closed) {
        // SAFETY: nothing in this child uses descriptor 0 but the program.
        unsafe { libc::close(0) };
    }
    let entry = |name: &[u8], value: &Option<Vec<u8>>| Some((name.to_vec(), value.clone()?));
    let environment: Vec<(Vec<u8>, Vec<u8>)> = [
        entry(b"POSIXLY_CORRECT", &row.posix),
        entry(b"_POSIX2_VERSION", &row.version),
    ]
    .into_iter()
    .flatten()
    .collect();
    let mut host = ScriptedHost::new(row, kept.to_owned());
    if row.turns.is_some() {
        // Without a record of what is done, which would grow with the turns.
        drop((env, results));
        let (source, roots) = source_and_roots();
        let ran = ken_cli::run_program(
            &source,
            ken_cli::SourceFormat::LiterateKen,
            &roots,
            &row.args,
            &environment,
            dir.as_os_str().as_bytes(),
            &mut host,
        );
        return Err(format!(
            "the run ended: {:?}",
            ran.map(|end| end.exit_status)
        ));
    }
    let seen = ken_cli::run_elaborated_program_effect_observation(
        env,
        results,
        &row.args,
        &environment,
        dir.as_os_str().as_bytes(),
        &mut host,
    )
    .map_err(|error| format!("run error: {error:?}"))?;
    if let Some(error) = &seen.terminal_error {
        return Err(format!("terminal error: {error:?}"));
    }
    // As the exit of `ken run` does.
    let _ = std::io::stdout().flush();
    let (exit, with_record) = (seen.exit_status, HELD.load(Relaxed));
    drop(seen);
    Ok((exit, with_record - HELD.load(Relaxed)))
}

/// From here on, no file of this process and of what it starts can grow past so many octets: a
/// write beyond that fails with EFBIG.
fn limit_files_to(octets: u64) {
    let limit = libc::rlimit {
        rlim_cur: octets,
        rlim_max: octets,
    };
    // SAFETY: `limit` is valid for the call, and both calls bind only this forked child.
    unsafe {
        assert_ne!(libc::signal(libc::SIGXFSZ, libc::SIG_IGN), libc::SIG_ERR);
        assert_eq!(libc::setrlimit(libc::RLIMIT_FSIZE, &limit), 0);
    }
}

/// The memory of one run, as octets asked of the allocator.
#[derive(Debug)]
struct Memory {
    /// How much the run held at most, beyond what the checked tool takes and without
    /// the record.
    most: usize,
    record: usize,
}

/// What came of one run.
#[derive(Debug)]
struct Seen {
    exit: Option<i32>,
    output: Vec<u8>,
    errors: Vec<u8>,
    /// Why there is no exit code of the program's, if that is so.
    failure: String,
    /// What the child measured, if it did.
    memory: Option<Memory>,
    /// The nanoseconds to the first deadline, and the deadline.
    interval: String,
    /// The least memory held in the looks up to a tenth of all, and in the last half.
    least: Option<(usize, usize)>,
}

/// Calls `body` on a thread with the stack of `ken run`.
fn on_a_large_stack<T: Send>(body: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(STACK)
            .spawn_scoped(scope, body)
            .unwrap()
            .join()
            .expect("the row runner finished")
    })
}

/// Checks the tool once, runs every row in its own child process, in `dir`, and fails
/// with all the rows that differ.
fn check_rows(name: &str, dir: &Path, rows: &[Row]) {
    check_tables(name, &[(dir, rows)]);
}

/// Several folders, each with its rows.
fn check_tables(name: &str, tables: &[(&Path, &[Row])]) {
    let count: usize = tables.iter().map(|(_, rows)| rows.len()).sum();
    assert!(count > 0, "{name}: no rows");
    let failures = on_a_large_stack(|| {
        let started = Instant::now();
        let mut program = Some(checked_tool());
        eprintln!("{name}: checked: {:?}", started.elapsed());
        let mut failures = Vec::new();
        for (dir, rows) in tables {
            for row in *rows {
                failures.extend(difference(row, &run_in_place(&mut program, row, dir)));
            }
        }
        eprintln!("{name}: {count} rows: {:?}", started.elapsed());
        failures
    });
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

/// Runs a row in its own folder if it has one, and else in `dir`.
fn run_in_place(program: &mut Option<Program>, row: &Row, dir: &Path) -> Seen {
    let Some(setup) = &row.setup else {
        return run_in_child(program, row, row.folder.as_deref().unwrap_or(dir));
    };
    let made = tempfile::tempdir_in("/tmp").unwrap();
    shell(setup, Some(made.path()));
    run_in_child(program, row, made.path())
}

/// The rows of some groups of the fixture for a `tail` that follows.
fn check_following(name: &str, groups: &[&str]) {
    let rows: Vec<Row> = gnu_rows(FOLLOW_ROWS)
        .into_iter()
        .filter(|row| groups.contains(&row.group))
        .collect();
    check_rows(name, Path::new("/"), &rows);
}

/// The rows of some groups of the fixture.
fn check_groups(name: &str, groups: &[&str]) {
    let rows: Vec<Row> = gnu_rows(ROWS)
        .into_iter()
        .filter(|row| groups.contains(&row.group))
        .collect();
    check_rows(name, folder().path(), &rows);
}

/// Both ends of a packet socket. A read takes one packet at most, so the texts sent with
/// `send` are the pieces in which the input arrives.
fn packets() -> (File, File) {
    let mut ends = [0; 2];
    // SAFETY: `ends` has room for the two descriptors, and each then has one owner.
    unsafe {
        let made = libc::socketpair(libc::AF_UNIX, libc::SOCK_SEQPACKET, 0, ends.as_mut_ptr());
        assert_eq!(made, 0, "{}", std::io::Error::last_os_error());
        let own = |end| File::from(OwnedFd::from_raw_fd(end));
        (own(ends[0]), own(ends[1]))
    }
}

/// Sends `texts` to a child that runs already, since a socket has room for few packets.
/// A child that ended without reading them all, or that reads no more, is no fault here:
/// its row shows it.
fn send(mut writer: &File, texts: &[Vec<u8>]) {
    use std::io::ErrorKind::{BrokenPipe, ConnectionReset, WouldBlock};
    let limit = libc::timeval {
        tv_sec: ROW.as_secs() as libc::time_t,
        tv_usec: 0,
    };
    // SAFETY: the descriptor is open, and `limit` is a value of the size given.
    let set = unsafe {
        libc::setsockopt(
            writer.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_SNDTIMEO,
            (&raw const limit).cast(),
            std::mem::size_of_val(&limit) as libc::socklen_t,
        )
    };
    assert_eq!(set, 0, "{}", std::io::Error::last_os_error());
    for text in texts {
        assert!(!text.is_empty() && text.len() <= BLOCK);
        match writer.write(text) {
            Ok(count) => assert_eq!(count, text.len()),
            Err(error) if matches!(error.kind(), BrokenPipe | ConnectionReset | WouldBlock) => {
                return
            }
            Err(error) => panic!("{error}"),
        }
    }
}

fn run_in_child(program: &mut Option<Program>, row: &Row, dir: &Path) -> Seen {
    let kept = tempfile::tempdir_in("/tmp").unwrap();
    let at = |name: &str| kept.path().join(name);
    // The child writes through its copy of this process's standard streams. Holding both
    // locks across the fork, with nothing buffered, means that no other thread holds one
    // in the child, which has only this thread and may take them again. The input is made
    // under them too, so that no other child gets a copy of its ends.
    let mut out_lock = std::io::stdout().lock();
    let err_lock = std::io::stderr().lock();
    let mut other_end = None;
    let stdin = match &row.stdin {
        Stdin::Closed => File::open("/dev/null").unwrap(),
        Stdin::Folder => File::open(dir).unwrap(),
        Stdin::File(text, offset) => {
            std::fs::write(at("stdin"), text).unwrap();
            let mut file = File::open(at("stdin")).unwrap();
            file.seek(SeekFrom::Start(*offset)).unwrap();
            file
        }
        Stdin::Pipe(text) => {
            let (reader, mut writer) = std::io::pipe().unwrap();
            // A pipe has room for 64 KiB.
            assert!(text.len() <= 64 * 1024);
            writer.write_all(text).unwrap();
            File::from(OwnedFd::from(reader))
        }
        Stdin::Pieces(_) | Stdin::Endless(_) => {
            let (reader, writer) = packets();
            other_end = Some(writer);
            reader
        }
    };
    let stdout = match row.stdout {
        Stdout::Kept | Stdout::Room(_) => File::create(at("stdout")).unwrap(),
        Stdout::Full => File::options().write(true).open("/dev/full").unwrap(),
        Stdout::ReadOnly => File::open("/dev/null").unwrap(),
        // The reader is dropped here.
        Stdout::Gone => File::from(OwnedFd::from(std::io::pipe().unwrap().1)),
    };
    let streams = [stdin, stdout, File::create(at("stderr")).unwrap()];
    out_lock.flush().unwrap();
    // SAFETY: the child runs only the interpreter, which starts no thread and takes no
    // lock of the harness's but the two held here. It leaves through `_exit`, so it never
    // returns into the harness. glibc keeps the allocator usable in a forked child.
    let child = unsafe { libc::fork() };
    assert!(child >= 0, "fork: {}", std::io::Error::last_os_error());
    if child == 0 {
        let program = program.take().expect("the checked program");
        let held = HELD.load(Relaxed);
        MOST.store(held, Relaxed);
        let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if let Stdout::Room(octets) = row.stdout {
                limit_files_to(octets);
            }
            run_row(program, row, dir, streams, kept.path())
        }));
        let most = MOST.load(Relaxed);
        let (name, text) = match ran {
            Ok(Ok((code, record))) => {
                if let Some(most) = most.checked_sub(held + record) {
                    let _ = std::fs::write(at("memory"), format!("{most} {record}"));
                }
                ("code", code.to_string())
            }
            Ok(Err(error)) => ("failure", error),
            Err(_) => ("failure", "panic".to_owned()),
        };
        let _ = std::fs::write(at(name), text);
        // SAFETY: `_exit` ends the child at once, without unwinding.
        unsafe { libc::_exit(0) };
    }
    drop(streams);
    drop((out_lock, err_lock));
    match (&row.stdin, &other_end) {
        (Stdin::Pieces(texts), Some(writer)) => {
            send(writer, texts);
            // The input ends here, also if another child has a copy of this end.
            // SAFETY: the descriptor is open.
            assert_eq!(
                unsafe { libc::shutdown(writer.as_raw_fd(), libc::SHUT_WR) },
                0
            );
        }
        (Stdin::Endless(texts), Some(writer)) => send(writer, texts),
        _ => {}
    }
    // The run of many looks checks the tool too.
    let limit = if row.turns.is_some() { RUN } else { ROW };
    wait_for(child, limit);
    drop(other_end);
    let read = |name: &str| std::fs::read(at(name)).unwrap_or_default();
    let memory = || {
        let text = String::from_utf8(read("memory")).ok()?;
        let (most, record) = text.split_once(' ')?;
        Some(Memory {
            most: most.parse().ok()?,
            record: record.parse().ok()?,
        })
    };
    Seen {
        exit: String::from_utf8(read("code")).unwrap().parse().ok(),
        output: read("stdout"),
        errors: read("stderr"),
        failure: String::from_utf8_lossy(&read("failure")).into_owned(),
        memory: memory(),
        interval: String::from_utf8(read("interval")).unwrap(),
        least: String::from_utf8(read("least"))
            .unwrap()
            .split_once(' ')
            .and_then(|(early, late)| Some((early.parse().ok()?, late.parse().ok()?))),
    }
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

/// How a run differs from what `row` expects, if it does.
fn difference(row: &Row, seen: &Seen) -> Option<String> {
    let same = seen.exit == Some(row.exit)
        && seen.output == row.output
        && seen.errors == row.errors
        && seen.failure.is_empty();
    let args: Vec<_> = row.args.iter().map(|arg| arg.escape_ascii()).collect();
    let args: Vec<_> = args.into_iter().map(|arg| arg.to_string()).collect();
    let at = seen
        .output
        .iter()
        .zip(&row.output)
        .take_while(|(a, b)| a == b);
    let at = at.count();
    let from = |octets: &[u8]| {
        let start = at.saturating_sub(20).min(octets.len());
        octets[start..octets.len().min(at + 60)]
            .escape_ascii()
            .to_string()
    };
    (!same).then(|| {
        format!(
            "{args:?} posix {:?} version {:?} {:?} {}\n  gave     exit {:?}, from {at}: \"{}\", stderr \"{}\"\n  expected exit {}, from {at}: \"{}\", stderr \"{}\"",
            row.posix, row.version, row.stdout, seen.failure,
            seen.exit, from(&seen.output), seen.errors.escape_ascii(),
            row.exit, from(&row.output), row.errors.escape_ascii(),
        )
    })
}

/// AC-1. Promise class: normative compatibility vector. The commands of the script behind
/// the frame, without those that follow a file, and files that the system makes up, whose
/// size is 0.
#[test]
fn the_commands_of_the_frame_match_gnu() {
    check_groups(
        "the_commands_of_the_frame_match_gnu",
        &["frame", "frame lost", "proc"],
    );
}

/// AC-1. Promise class: normative compatibility vector. The commands of that script on
/// standard input, a file and a pipe, also when a part of it was read before.
#[test]
fn standard_input_matches_gnu() {
    check_groups("standard_input_matches_gnu", &["frame stdin"]);
}

/// AC-1. Promise class: normative compatibility vector.
#[test]
fn the_old_form_matches_gnu() {
    check_groups("the_old_form_matches_gnu", &["old"]);
}

/// AC-1. Promise class: normative compatibility vector.
#[test]
fn numbers_match_gnu() {
    check_groups("numbers_match_gnu", &["numbers"]);
}

/// APP-COREUTILS-TAIL-PLUS-STAYS, AC-1. Promise class: normative compatibility vector.
/// Several amounts, one of them with a `+`.
#[test]
fn an_amount_after_a_plus_matches_gnu() {
    check_groups("an_amount_after_a_plus_matches_gnu", &["plus"]);
}

/// APP-COREUTILS-TAIL-PLUS-STAYS, AC-1. Promise class: normative compatibility vector. The
/// first arguments that are read in the old way or not, by `_POSIX2_VERSION`.
#[test]
fn old_forms_by_version_match_gnu() {
    check_groups("old_forms_by_version_match_gnu", &["version"]);
}

/// AC-1. Promise class: normative compatibility vector. Warnings, the values of the
/// options for following, and every option that is refused.
#[test]
fn options_for_following_match_gnu() {
    check_groups("options_for_following_match_gnu", &["follow"]);
}

/// AC-1. Promise class: normative compatibility vector. Links, folders and starts far
/// after the end.
#[test]
fn files_and_folders_match_gnu() {
    check_groups("files_and_folders_match_gnu", &["files"]);
}

/// AC-1. Promise class: normative compatibility vector. Files and input of more than one
/// block.
#[test]
fn large_inputs_match_gnu() {
    check_groups("large_inputs_match_gnu", &["large"]);
}

/// AC-1. Promise class: normative compatibility vector.
#[test]
fn lost_output_matches_gnu() {
    check_groups("lost_output_matches_gnu", &["lost"]);
}

/// What the last `count` items of `text` are, by counting the ends of lines from the
/// start. This is not how the tool does it.
fn last_lines(text: &[u8], count: usize) -> &[u8] {
    let ends = text
        .iter()
        .enumerate()
        .filter(|(_, octet)| **octet == b'\n');
    let mut starts: Vec<usize> = [0].into_iter().chain(ends.map(|(at, _)| at + 1)).collect();
    starts.retain(|start| *start < text.len());
    let skipped = starts.len().saturating_sub(count);
    starts.get(skipped).map_or(&[], |start| &text[*start..])
}

/// AC-2. Promise class: durable invariant.
///
/// MEASURED: short inputs that arrive cut at each place and one octet at a time, for `-n`,
/// `-c` and `+N`. CLAIMED: where a read ends changes nothing. THE GAP: the laws in the
/// tool are about what is chosen from the pieces, and these rows about the reading around
/// it. More than 16 pieces make the tool trim what it holds, which the last forms do.
#[test]
fn where_a_read_ends_does_not_show() {
    const TEXT: &str = "ab\n\ncd\ne";
    let mut rows = Vec::new();
    for (args, out) in [
        ("-n 1", "e"),
        ("-n 2", "cd\ne"),
        ("-n 3", "\ncd\ne"),
        ("-n 4", TEXT),
        ("-n 9", TEXT),
        ("-c 3", "d\ne"),
        ("-c 5", "\ncd\ne"),
        ("-n +2", "\ncd\ne"),
        ("-n +3", "cd\ne"),
        ("-n +5", ""),
        ("-c +3", "\n\ncd\ne"),
        ("-c +8", "e"),
    ] {
        let row = |pieces| {
            let row = Row::new("", args).gives(out.as_bytes());
            row.reads(Stdin::Pieces(pieces))
        };
        rows.push(row(TEXT.bytes().map(|octet| vec![octet]).collect()));
        for at in 1..TEXT.len() {
            let (first, second) = TEXT.as_bytes().split_at(at);
            rows.push(row(vec![first.into(), second.into()]));
        }
    }
    // 64 pieces of 3 octets, and 70. Some are lines, and some hold two ends or none.
    // The tool drops what it no longer needs after every 16 pieces, so with 64 it does so
    // just before the input ends.
    let long = b"ab\ncdefg\n\nhi\n\n".repeat(15);
    for long in [&long[..192], &long[..]] {
        let pieces: Vec<Vec<u8>> = long.chunks(3).map(<[u8]>::to_vec).collect();
        for count in [1, 2, 5, 30, 44, 60, 74, 75, 76, 200] {
            let row = Row::new("", &format!("-n {count}")).gives(last_lines(long, count));
            rows.push(row.reads(Stdin::Pieces(pieces.clone())));
            let from = long.len().saturating_sub(count);
            let row = Row::new("", &format!("-c {count}")).gives(&long[from..]);
            rows.push(row.reads(Stdin::Pieces(pieces.clone())));
        }
    }
    check_rows("where_a_read_ends_does_not_show", folder().path(), &rows);
}

/// Texts whose lines cross the blocks of a read, or are longer than two of them.
fn texts_over_blocks() -> Vec<Vec<u8>> {
    let line = |length: usize| [vec![b'x'; length], b"\n".to_vec()].concat();
    vec![
        // The last line starts one octet after the start of the last block, on it, and one
        // octet before it. Then the block before starts with the end of a line.
        [line(4500), line(BLOCK - 2)].concat(),
        [line(4500), line(BLOCK - 1)].concat(),
        [line(4500), line(BLOCK)].concat(),
        // A line of more than two blocks, in the middle and at the end.
        [line(10), line(3 * BLOCK), line(20)].concat(),
        [line(10), line(20), line(2 * BLOCK + 100)].concat(),
        // No newline at the end.
        [line(4500), line(30), b"end".to_vec()].concat(),
        [line(10), vec![b'x'; 2 * BLOCK + 1]].concat(),
        // Only empty lines, and none.
        vec![b'\n'; 2 * BLOCK + 3],
        vec![b'x'; 2 * BLOCK + 3],
        // Just larger than what is held, and just not.
        [line(5), vec![b'y'; BLOCK - 5]].concat(),
        [line(5), vec![b'y'; BLOCK - 6]].concat(),
    ]
}

/// AC-2. Promise class: durable invariant.
///
/// MEASURED: files whose lines cross the blocks that are read from the end, one with a
/// line of more than two blocks. CLAIMED: the last lines are whole. THE GAP: the sizes are
/// chosen around one and two blocks, and no file changes while it is read.
#[test]
fn lines_that_cross_blocks_are_whole() {
    let dir = folder();
    let mut rows = Vec::new();
    for (at, text) in texts_over_blocks().iter().enumerate() {
        let name = format!("t{at}");
        std::fs::write(dir.path().join(&name), text).unwrap();
        for count in [1, 2, 3, 4097] {
            let row = Row::new("", &format!("-n {count} {name}"));
            rows.push(row.gives(last_lines(text, count)));
        }
    }
    check_rows("lines_that_cross_blocks_are_whole", dir.path(), &rows);
}

/// AC-2. Promise class: durable invariant.
///
/// MEASURED: the same texts, read from the start: from a pipe, and `+2` of a file.
/// CLAIMED: the lines are whole there too. THE GAP: as for the files.
#[test]
fn lines_that_cross_reads_are_whole() {
    let dir = folder();
    let mut rows = Vec::new();
    for (at, text) in texts_over_blocks().iter().enumerate() {
        for count in [1, 2, 3, 4097] {
            let row = Row::new("", &format!("-n {count}")).gives(last_lines(text, count));
            rows.push(row.reads(Stdin::Pipe(text.clone())));
        }
        let name = format!("t{at}");
        std::fs::write(dir.path().join(&name), text).unwrap();
        let end = text.iter().position(|octet| *octet == b'\n');
        let rest = end.map_or(&[][..], |end| &text[end + 1..]);
        rows.push(Row::new("", &format!("-n +2 {name}")).gives(rest));
    }
    check_rows("lines_that_cross_reads_are_whole", dir.path(), &rows);
}

/// AC-3. Promise class: durable invariant.
///
/// MEASURED: the last lines and the last octets of a file of 2^36 octets of which only the
/// last 34 were ever written, and `+N` on an input that does not end, into a pipe that
/// nobody reads. CLAIMED: a large file is read from its end, and `+N` writes what it has
/// before it reads on. THE GAP: the tool could read more than one block from the end, as
/// long as it does so in the time of a row; the memory test counts what is read.
#[test]
fn only_the_end_of_a_large_file_is_read() {
    let dir = folder();
    let end = b"\na line of\nthirty-four octets, ok\n\n";
    let mut sparse = File::create(dir.path().join("sparse")).unwrap();
    sparse.set_len(1 << 36).unwrap();
    sparse.seek(SeekFrom::End(0)).unwrap();
    sparse.write_all(end).unwrap();
    let endless = |text: &[u8]| Stdin::Endless(vec![text.to_vec()]);
    let rows = [
        Row::new("", "-n 3 sparse").gives(&end[1..]),
        Row::new("", "-c 8 sparse").gives(b"ts, ok\n\n"),
        Row::new("", "-c +68719476760 sparse").gives(b"octets, ok\n\n"),
        Row::new("", "-n +2")
            .reads(endless(b"a\nb\n"))
            .into(Stdout::Gone)
            .fails(&[]),
        Row::new("", "-c +2")
            .reads(endless(b"ab"))
            .into(Stdout::Gone)
            .fails(&[]),
    ];
    check_rows("only_the_end_of_a_large_file_is_read", dir.path(), &rows);
}

/// A folder of the test's own in which a file can have the largest size, 2^63 - 1. ext4 stops
/// at 2^44 octets, and tmpfs does not.
fn folder_for_the_largest_file() -> tempfile::TempDir {
    for place in ["/tmp", "/dev/shm"] {
        let Ok(made) = tempfile::tempdir_in(place) else {
            continue;
        };
        let file = File::create(made.path().join("top")).unwrap();
        if file.set_len(i64::MAX as u64).is_ok() {
            return made;
        }
    }
    panic!("neither /tmp nor /dev/shm holds a file of 2^63 - 1 octets, so nothing is measured");
}

/// AC-1. Promise class: durable invariant.
///
/// MEASURED: files of 2^62 + 100 and of 2^63 - 1 octets, of which only the last few were
/// ever written, from an octet after 2^62, from and at the end, and from their last octets
/// and line. GNU 9.7 gives the same, but for the last two rows: it asks for a whole buffer
/// there, which Linux refuses, and reports an invalid argument. CLAIMED: `-c +N` starts at
/// the octet N wherever a file has one. THE GAP: this needs a file system that holds such
/// a file. On a machine that has none the test fails, and says so.
#[test]
fn the_largest_files_are_read_to_their_end() {
    let dir = folder_for_the_largest_file();
    let end = b"\nline\nEND";
    let write = |name: &str, size: u64| {
        let mut file = File::create(dir.path().join(name)).unwrap();
        file.set_len(size).unwrap();
        file.seek(SeekFrom::Start(size - end.len() as u64)).unwrap();
        file.write_all(end).unwrap();
    };
    write("beyond", (1 << 62) + 100);
    write("top", i64::MAX as u64);
    let last_fifty = [&[0; 50 - 9][..], end].concat();
    let rows = [
        Row::new("", "-c +4611686018427387955 beyond").gives(&last_fifty),
        Row::new("", "-c +4611686018427388004 beyond").gives(b"D"),
        Row::new("", "-c +4611686018427388005 beyond"),
        Row::new("", "-c 50 beyond").gives(&last_fifty),
        Row::new("", "-n 2 beyond").gives(&end[1..]),
        Row::new("", "-c 50 top").gives(&last_fifty),
        Row::new("", "-c 5000 top").gives(&[&[0; 5000 - 9][..], end].concat()),
        Row::new("", "-n 2 top").gives(&end[1..]),
        Row::new("", "-c +9223372036854775803 top").gives(&end[4..]),
        Row::new("", "-c +9223372036854775808 top"),
    ];
    check_rows("the_largest_files_are_read_to_their_end", dir.path(), &rows);
}

/// AC-3. Promise class: durable invariant.
///
/// MEASURED: the most memory that a run takes at a time, as octets asked of the allocator,
/// and the record that the function behind a row keeps of all that is read and written,
/// which `ken run` does not keep. CLAIMED: `-n 10` of 1 MiB reads and holds no more than of
/// 64 KiB, `-n +2` holds no more of 256 KiB than of 64 KiB, and the last lines of a pipe do
/// not hold all that came. THE GAP: resident memory and time are not measured here. The
/// tool's text has them.
#[test]
fn the_input_is_not_held() {
    let dir = folder();
    let line = b"a line of thirty-two octets, ok\n";
    let text = |kib: usize| line.repeat(kib * 1024 / line.len());
    for kib in [64, 256, 1024] {
        std::fs::write(dir.path().join(format!("k{kib}")), text(kib)).unwrap();
    }
    let piped = |kib: usize| {
        let pieces = text(kib).chunks(BLOCK).map(<[u8]>::to_vec).collect();
        let row = Row::new("", "-n 10").gives(&line.repeat(10));
        row.reads(Stdin::Pieces(pieces))
    };
    let rows = [
        Row::new("", "-n 10 k64").gives(&line.repeat(10)),
        Row::new("", "-n 10 k1024").gives(&line.repeat(10)),
        Row::new("", "-n +2 k64").gives(&text(64)[line.len()..]),
        Row::new("", "-n +2 k256").gives(&text(256)[line.len()..]),
        // The tool drops what it no longer needs after every 64 KiB, so both do that often.
        piped(256),
        piped(1024),
    ];
    let seen = on_a_large_stack(|| {
        let mut program = Some(checked_tool());
        rows.map(|row| {
            let seen = run_in_child(&mut program, &row, dir.path());
            let why = difference(&row, &seen);
            assert!(why.is_none(), "{}", why.unwrap_or_default());
            let memory = seen.memory.expect("the run measured its memory");
            eprintln!("{:?}: {memory:?}", row.args.len());
            // The run holds a block at least. A count below that was not taken.
            assert!(memory.most >= BLOCK && memory.record >= BLOCK, "{memory:?}");
            memory
        })
    });
    let [short, long, skip, skip_long, pipe, pipe_long] = seen;
    let kib = 1024;
    // What the two files differ by is 960, 192 and 768 KiB.
    assert!(long.record < short.record + kib, "{long:?} {short:?}");
    assert!(long.most < short.most + 16 * kib, "{long:?} {short:?}");
    assert!(
        skip_long.most < skip.most + 64 * kib,
        "{skip_long:?} {skip:?}"
    );
    assert!(
        pipe_long.most < pipe.most + 64 * kib,
        "{pipe_long:?} {pipe:?}"
    );
}

const HELP: &str = "\
usage: tail [OPTION]... [FILE]...\n\
Write the last 10 lines of each FILE, or of standard input for - or no FILE.\n\
With more than one FILE, a header with its name comes before each.\n\
\n\
\x20 -c, --bytes=[+]N        write the last N bytes; with +, from byte N on\n\
\x20 -f                      go on writing what is added to each FILE\n\
\x20     --follow[=HOW]      the same; HOW is descriptor, the default, or\n\
\x20                         name, for the file that FILE names at the time\n\
\x20 -F                      --follow=name --retry\n\
\x20 -n, --lines=[+]N        write the last N lines; with +, from line N on\n\
\x20     --max-unchanged-stats=N\n\
\x20                         read and ignored\n\
\x20     --pid=PID           read; following with a PID is refused\n\
\x20 -q, --quiet             write no headers\n\
\x20     --retry             look for a FILE again that cannot be opened\n\
\x20     --silent            the same as --quiet\n\
\x20 -s, --sleep-interval=N  wait N seconds between two looks, 1 if not given\n\
\x20 -v, --verbose           always write headers\n\
\x20 -z, --zero-terminated   lines end in NUL, not in a newline\n\
\x20     --help              print this text\n\
\x20     --version           print the tool's name\n\
\n\
N may end in b (512), K (1024), KB (1000), M, MB, and so on for G T P E Z Y R Q.\n\
";

/// AC-1. Promise class: normative compatibility vector, as the next ones. `-f`.
#[test]
fn following_by_descriptor_matches_gnu() {
    check_following(
        "following_by_descriptor_matches_gnu",
        &["follow descriptor"],
    );
}

/// AC-1. `-F`.
#[test]
fn following_by_name_and_retry_matches_gnu() {
    check_following(
        "following_by_name_and_retry_matches_gnu",
        &["follow name-and-retry"],
    );
}

/// AC-1. `--follow=name`.
#[test]
fn following_by_name_matches_gnu() {
    check_following("following_by_name_matches_gnu", &["follow name"]);
}

/// AC-1. `--follow=descriptor --retry`.
#[test]
fn following_with_retry_matches_gnu() {
    check_following(
        "following_with_retry_matches_gnu",
        &["follow descriptor-and-retry"],
    );
}

/// AC-1. The ways to ask for it, and what the second script measured.
#[test]
fn ways_to_follow_match_gnu() {
    check_following(
        "ways_to_follow_match_gnu",
        &["follow more", "follow both scripts", "follow lost"],
    );
}

/// AC-1. Promise class: normative compatibility vector; GNU's output, message and exit code.
/// MEASURED: a first look that writes 6,021 octets, and two octets after it that are lost.
/// CLAIMED: what earlier looks wrote does not count for a later loss, which would end the run
/// with the message for a large one. THE GAP: one size.
#[test]
fn a_small_loss_after_a_large_look_matches_gnu() {
    let part = format!("{}\n", "x".repeat(2999));
    let output = format!("==> f <==\n{part}\n==> g <==\n{part}");
    let setup = format!("printf '{}\\n' >f; cp f g", "x".repeat(2999));
    let row = Row::new("", "-n +1 -f f g")
        .into(Stdout::Room(output.len() as u64))
        .gives(output.as_bytes())
        .fails(&["write error: File too large"])
        .with(&setup, &["echo c >>g"]);
    check_rows(
        "a_small_loss_after_a_large_look_matches_gnu",
        folder().path(),
        &[row],
    );
}

/// AC-1. Names that come, go, or lead to another kind of file.
#[test]
fn names_that_change_match_gnu() {
    check_following("names_that_change_match_gnu", &["follow names"]);
}

/// AC-1. The first part that is written, and the headers.
#[test]
fn first_parts_and_headers_match_gnu() {
    check_following(
        "first_parts_and_headers_match_gnu",
        &["follow parts", "follow headers"],
    );
}

const TWO_FILES: &str = "printf 'a\\nb\\n' >f; printf 'x\\n' >g; ln f k";

/// AC-2. Promise class: durable invariant.
///
/// MEASURED: a file is appended to, another file is moved over its name, and the old file
/// is appended to through another link, all between two looks. In the second row that
/// happens once more after the tool has seen where the name leads, and in the third row
/// only then. In the last two rows a second file is rotated in the same look, and in the
/// next one. CLAIMED: every octet of an old file comes out, and before any of the new one.
/// THE GAP: what is written to the old file after its last read is lost, as with GNU.
#[test]
fn a_rotated_file_loses_nothing() {
    let rotate = "echo o1 >>f; echo n1 >h; mv h f; echo o2 >>k";
    let mut late = Row::new("", "-F f")
        .gives(b"a\nb\no1\no2\no3\nn1\n")
        .says(&["'f' has been replaced;  following new file"])
        .with(TWO_FILES, &[rotate]);
    late.after_the_name = Some("echo o3 >>k".to_owned());
    let mut only_late = Row::new("", "-F f")
        .gives(b"a\nb\no3\nn1\n")
        .says(&["'f' has been replaced;  following new file"])
        .with(TWO_FILES, &["echo n1 >h; mv h f"]);
    only_late.after_the_name = late.after_the_name.clone();
    let both = [
        "'f' has been replaced;  following new file",
        "'g' has been replaced;  following new file",
    ];
    let files = format!("{TWO_FILES}; ln g m");
    let second = "echo p1 >>g; echo q1 >i; mv i g; echo p2 >>m";
    let rows = [
        Row::new("", "-F f")
            .gives(b"a\nb\no1\no2\nn1\n")
            .says(&both[..1])
            .with(TWO_FILES, &[rotate]),
        late,
        only_late,
        Row::new("", "-F -q f g")
            .gives(b"a\nb\nx\no1\no2\nn1\np1\np2\nq1\nend\n")
            .says(&both)
            .with(&files, &[&format!("{rotate}; {second}"), "echo end >>f"]),
        Row::new("", "-F -q f g")
            .gives(b"a\nb\nx\no1\no2\nn1\np1\np2\nq1\nend\n")
            .says(&both)
            .with(&files, &[rotate, second, "echo end >>f"]),
    ];
    check_rows("a_rotated_file_loses_nothing", Path::new("/"), &rows);
}

/// Promise class: durable invariant.
///
/// MEASURED: three files, each replaced again and again in turn, more often than there may
/// be levels of open files, and one of them appended to in between. CLAIMED: the tool gets
/// back to few levels without printing or losing anything. THE GAP: how many levels there
/// are is not seen here; the time of a look on the page is.
#[test]
fn many_replacements_match() {
    let (mut steps, mut output, mut says) = (Vec::new(), b"a\nx\ny\n".to_vec(), Vec::new());
    for turn in 0..12 {
        let name = ["f", "g", "h"][turn % 3];
        steps.push(format!(
            "echo {turn} >i; mv i {name}; echo k{turn} >>{name}"
        ));
        output.extend(format!("{turn}\nk{turn}\n").bytes());
        says.push(format!("'{name}' has been replaced;  following new file"));
    }
    let steps: Vec<&str> = steps.iter().map(String::as_str).collect();
    let says: Vec<&str> = says.iter().map(String::as_str).collect();
    // All three in one step, which leaves no quiet look in between.
    let at_once = steps.join("; ");
    let last = "'f' 'g' 'h'"
        .split(' ')
        .map(|name| format!("{name} has been replaced;  following new file"));
    let last: Vec<String> = last.collect();
    let last: Vec<&str> = last.iter().map(String::as_str).collect();
    let setup = "echo a >f; echo x >g; echo y >h";
    let rows = [
        Row::new("", "-F -q f g h")
            .gives(&output)
            .says(&says)
            .with(setup, &steps),
        Row::new("", "-F -q f g h")
            .gives(b"a\nx\ny\n9\nk9\n10\nk10\n11\nk11\n")
            .says(&last)
            .with(setup, &[&at_once]),
    ];
    check_rows("many_replacements_match", Path::new("/"), &rows);
}

const MANY: usize = 2000;

/// How much more memory a run holds after many looks than after few, as octets asked of the
/// allocator, and how much it wrote. It is the least that it holds in looks 1,001 to 2,000
/// less the least in looks 101 to 200. The least, since the loop holds more or less by its
/// place among its levels. `f` gets a line after each look, or does not change.
fn grown_while_looking(way: &str, grows: bool) -> (usize, usize) {
    let started = Instant::now();
    let mut row = Row::new("", &format!("{way} -s 0 f")).with("echo a >f", &[]);
    row.turns = Some((MANY, grows));
    // The run checks the tool itself, so the program that is handed over is not used.
    let mut program = Some((ElabEnv::new().expect("elaborator starts"), Vec::new()));
    let seen = on_a_large_stack(|| run_in_place(&mut program, &row, Path::new("/")));
    assert_eq!(seen.exit, Some(RUNS), "{}", seen.failure);
    let (early, late) = seen.least.expect("the looks were made");
    eprintln!("{way} {grows}: {:?}: {early} {late}", started.elapsed());
    (late.saturating_sub(early), seen.output.len())
}

/// The loop doubles its turns with each level, so ten times as many looks need at most four
/// levels more. It has 54 at most. A level takes 13.5 KiB, and 16 are allowed. What is kept
/// for each look, over the 800 looks at least between the two that are compared, would come
/// to more than this if it took 82 octets.
const LEVELS: usize = 4 * 16 * 1024;

/// AC-3. Promise class: durable invariant.
///
/// MEASURED: `grown_while_looking` for a file that is followed by its descriptor and does
/// not change. CLAIMED: looking takes no more memory after 2,000 looks than after 200. THE
/// GAP: the time of a look is on the tool's page, not here.
#[test]
fn looking_does_not_add_up() {
    let (grown, written) = grown_while_looking("-f", false);
    assert_eq!(written, 2);
    assert!(grown < LEVELS, "{grown}");
}

/// AC-3. Promise class: durable invariant.
///
/// MEASURED: the same for a file that has grown at each look. CLAIMED: what was written is
/// not held. THE GAP: as above.
#[test]
fn what_was_written_does_not_add_up() {
    let (grown, written) = grown_while_looking("-f", true);
    // Each look but the last is followed by a line of 32 octets.
    assert_eq!(written, 2 + 32 * (MANY - 1));
    assert!(grown < LEVELS, "{grown}");
}

/// AC-3. Promise class: durable invariant.
///
/// MEASURED: the same for a file that is followed by name and does not change. CLAIMED:
/// neither the tool nor the interpreter keeps anything for a look at a name, which makes
/// two operations that carry the capability. THE GAP: as above.
#[test]
fn looking_at_a_name_does_not_add_up() {
    let (grown, written) = grown_while_looking("-F", false);
    assert_eq!(written, 2);
    assert!(grown < LEVELS, "{grown}");
}

/// Promise class: normative compatibility vector. The time to the first deadline.
#[test]
fn the_time_between_looks_is_as_asked() {
    // 2^64 - 1, the last moment of the clock.
    let last = "18446744073709551615";
    // Every digit after the point is worth 4 binary ones, so these come to 2^18.
    let long = format!("-s 0x1000.{} -f f", "0".repeat(1 << 16));
    let rows = [
        ("-f f", "1000000000"),
        ("-s 0 -f f", "0"),
        ("-s .5 -f f", "500000000"),
        ("-s 1.25e1 -f f", "12500000000"),
        ("-s 0x1.8p-4 -f f", "93750000"),
        ("-s 1e-400 -f f", "1"),
        ("-s 0.0000000011 -f f", "2"),
        ("-s 1e-999999999999 -f f", "1"),
        ("-s 0e999999999999 -f f", "0"),
        ("-s 1e5000 -f f", last),
        ("-s inf -f f", last),
        ("-s 2 -s 3 -f f", "3000000000"),
        (long.as_str(), "4096000000000"),
    ];
    let failures: Vec<String> = on_a_large_stack(|| {
        let mut program = Some(checked_tool());
        let run = |(args, wanted): &(&str, &str)| {
            let row = Row::new("", args).with("echo a >f", &[]);
            let seen = run_in_place(&mut program, &row, Path::new("/"));
            let (interval, deadline) = seen.interval.split_once(' ').unwrap_or_default();
            let given = if *wanted == last { deadline } else { interval };
            (given != *wanted).then(|| format!("{args:.40}: {:?} {}", seen.interval, seen.failure))
        };
        rows.iter().filter_map(run).collect()
    });
    assert!(failures.is_empty(), "{failures:#?}");
}

/// AC-1. Promise class: durable invariant.
///
/// MEASURED: `ken run` itself follows a file that grows and is then replaced, with a real
/// clock. Each step waits for the output that the step before makes. CLAIMED: the text
/// comes out while the tool runs. THE GAP: the time between two looks is not measured.
#[test]
fn ken_run_follows_a_file() {
    let (dir, kept) = (
        tempfile::tempdir_in("/tmp").unwrap(),
        tempfile::tempdir_in("/tmp").unwrap(),
    );
    let out = kept.path().join("stdout");
    shell("printf 'a\\nb' >f", Some(dir.path()));
    let mut child = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(tool().canonicalize().unwrap())
        .args(["--", "-s", "0.1", "-F", "f"])
        .current_dir(dir.path())
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null())
        .stdout(File::create(&out).unwrap())
        .stderr(File::create(kept.path().join("stderr")).unwrap())
        .spawn()
        .expect("spawn ken run");
    let started = Instant::now();
    let mut wait_for_output = |wanted: &[u8]| loop {
        let given = std::fs::read(&out).unwrap();
        let ended = child.try_wait().unwrap();
        if given == wanted && ended.is_none() {
            break;
        }
        if ended.is_some() || started.elapsed() > RUN || !wanted.starts_with(&given) {
            let _ = child.kill();
            let _ = child.wait();
            panic!("{ended:?} {:?}", given.escape_ascii().to_string());
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    wait_for_output(b"a\nb");
    shell("printf c >>f", Some(dir.path()));
    wait_for_output(b"a\nbc");
    shell("echo d >g; mv g f", Some(dir.path()));
    wait_for_output(b"a\nbcd\n");
    child.kill().unwrap();
    child.wait().unwrap();
    eprintln!("ken run: {:?} (watchdog {RUN:?})", started.elapsed());
    let errors = std::fs::read_to_string(kept.path().join("stderr")).unwrap();
    assert_eq!(errors, "tail: 'f' has been replaced;  following new file\n");
}

/// Promise class: normative compatibility vector. A name that is followed and then leads
/// out of the folder, and `/dev/null`, with which GNU waits until it is stopped.
#[test]
fn a_followed_name_may_lead_out_of_the_folder() {
    let outside = tempfile::tempdir_in("/tmp").unwrap();
    std::fs::write(outside.path().join("f"), "f\n").unwrap();
    let led_out = format!("ln -sfn {}/f f", outside.path().display());
    let waits = |args| Row::new("", args).says(&[]).with(":", &[":", ":"]);
    let rows = [
        Row::new("", "-F f")
            .gives(b"a\nb\nf\n")
            .says(&["'f' has been replaced;  following new file"])
            .with("printf 'a\\nb\\n' >f", &[&led_out]),
        waits("-f /dev/null"),
        waits("-n 3 -F /dev/null"),
        waits("-c +1 -f /dev/null"),
    ];
    check_rows(
        "a_followed_name_may_lead_out_of_the_folder",
        folder().path(),
        &rows,
    );
}

/// Promise class: normative compatibility vector; the tool's own answers while it follows,
/// each a stated divergence. The comments say what GNU does.
#[test]
fn each_divergence_in_following_is_as_stated() {
    let files = "printf 'a\\nb\\n' >f; printf 'x\\n' >g; ln f k";
    let stdin = "cannot follow standard input; giving up on this name";
    let left = "no files remaining";
    let ended = "following until a process ends is not supported";
    let rows = [
        // GNU ends with exit 0 and says nothing.
        Row::new("", "-f")
            .reads(Stdin::Pipe(b"1\n2\n".to_vec()))
            .gives(b"1\n2\n")
            .fails(&[stdin, left]),
        // GNU follows it.
        Row::new("", "-n 1 -f -")
            .reads(Stdin::File(b"1\n2\n".to_vec(), 0))
            .gives(b"2\n")
            .fails(&[stdin, left]),
        Row::new("", "-n 0 -f")
            .reads(Stdin::Pipe(b"1\n2\n".to_vec()))
            .fails(&[stdin, left]),
        Row::new("", "-f - f")
            .reads(Stdin::Pipe(b"1\n2\n".to_vec()))
            .gives(b"==> standard input <==\n1\n2\n\n==> f <==\na\nb\nc\n")
            .says(&[stdin])
            .with(files, &["echo c >>f"]),
        // GNU goes on until the process has ended.
        Row::new("", "-f --pid=1 f").fails(&[ended]),
        Row::new("", "-F --pid=1 --pid=2 f").fails(&[ended]),
        // GNU goes on after some lost writes.
        Row::new("", "-n 0 -f f")
            .into(Stdout::Full)
            .fails(&["write error: No space left on device"])
            .with(files, &["echo c >>f"]),
        // GNU ends as soon as nobody reads the pipe. This is seen only at the next write.
        Row::new("", "-n 0 -f f")
            .into(Stdout::Gone)
            .says(&[])
            .with(files, &[]),
        Row::new("", "-n 0 -F f")
            .into(Stdout::Gone)
            .fails(&[])
            .with(files, &["echo c >>f"]),
        // GNU looks at the name only after some looks without a change to the file. So it
        // writes `o3`, and what the name leads to later.
        Row::new("", "-F f")
            .gives(b"a\nb\no1\no2\nx\n")
            .says(&["'f' has been replaced;  following new file"])
            .with(files, &["echo o1 >>f; mv g f; echo o2 >>k", "echo o3 >>k"]),
        // The same, so GNU writes `g` before what has taken the name `f`.
        Row::new("", "-F -q f g")
            .gives(b"a\nb\nx\nn\ny\n")
            .says(&["'f' has been replaced;  following new file"])
            .with(files, &["echo n >h; mv h f; echo y >>g"]),
        // GNU without inotify writes `==> f <==` with nothing under it when `f` is emptied,
        // and so a header before `y`. With inotify it writes this.
        Row::new("", "-f f g")
            .gives(b"==> f <==\na\nb\n\n==> g <==\nx\ny\n")
            .says(&["f: file truncated"])
            .with(files, &[": >f", "echo y >>g"]),
        // GNU waits for what the next writer gives.
        Row::new("", "-f p")
            .gives(b"a\n")
            .fails(&[
                "p: cannot follow end of this type of file; giving up on this name",
                left,
            ])
            .with("mkfifo p; echo a >p &", &[]),
        // A named pipe is not opened. GNU follows it.
        Row::new("", "-F f")
            .gives(b"a\nb\n")
            .says(&["'f' has been replaced with an untailable file"])
            .with(files, &["mkfifo p; mv p f"]),
        // What is over before the next look is not seen, with GNU too.
        Row::new("", "-F f")
            .gives(b"a\nb\nc\n")
            .says(&[])
            .with(files, &["mv f z; mkdir f; rmdir f; mv z f; echo c >>f"]),
    ];
    check_rows(
        "each_divergence_in_following_is_as_stated",
        folder().path(),
        &rows,
    );
}

/// Promise class: normative compatibility vector; the tool's own answers, each a stated
/// divergence. The comments say what GNU does.
#[test]
fn each_divergence_is_as_stated() {
    let dir = folder();
    let rows = vec![
        // GNU prints its own texts.
        Row::new("", "--version").gives(b"tail (Ken examples)\n"),
        Row::new("", "--help").gives(HELP.as_bytes()),
        // GNU ends by SIGPIPE.
        Row::new("", "g").into(Stdout::Gone).fails(&[]),
        // GNU reports a bad file descriptor, with exit 1.
        Row::new("", "g").into(Stdout::ReadOnly),
        Row::new("", "").reads(Stdin::Closed),
        // GNU reports `write error` at the end: the header is among the 4096 octets.
        Row::new("", "-v -c 4084 big")
            .into(Stdout::Full)
            .fails(&["error writing 'standard output': No space left on device"]),
        // Where the file system has no such offset, GNU reports `g: cannot seek to relative
        // offset`, with exit 1.
        Row::new("", "-c +17T g"),
        Row::new("", "-c +9223372036854775808 g"),
        // GNU rounds the number to -0.
        Row::new("", "-s -1e-400 g").fails(&["invalid number of seconds: '-1e-400'"]),
    ];
    check_rows("each_divergence_is_as_stated", dir.path(), &rows);
}

/// A library that cuts every read at an offset to at most `cap` octets.
fn short_reads(dir: &Path, cap: usize) -> PathBuf {
    let (source, library) = (dir.join("short.c"), dir.join("libshort.so"));
    let text = r#"#define _GNU_SOURCE
#include <dlfcn.h>
#include <sys/types.h>
#define CUT(name, type)                                                     \
  ssize_t name(int fd, void *into, size_t count, type offset) {             \
    static ssize_t (*next)(int, void *, size_t, type) = 0;                  \
    if (!next) next = dlsym(RTLD_NEXT, #name);                              \
    return next(fd, into, count > CAP ? CAP : count, offset);               \
  }
CUT(pread, off_t)
CUT(pread64, off64_t)
"#;
    std::fs::write(&source, text).unwrap();
    let made = Command::new("cc")
        .arg(format!("-DCAP={cap}"))
        .args(["-shared", "-fPIC", "-o"])
        .args([&library, &source])
        .arg("-ldl")
        .status()
        .expect("run cc");
    assert!(made.success());
    library
}

/// AC-1 and AC-2. Promise class: durable invariant.
///
/// MEASURED: `ken run` itself, with a message, an exit code and an environment, where every
/// read of a file gives at most 1000 octets of the 4096 asked for. CLAIMED: a block that
/// comes back short does not change the output, and the command passes on arguments and
/// environment. THE GAP: the reads are cut the same way each time, and the file itself does
/// not shrink.
#[test]
fn ken_run_with_short_reads() {
    let (dir, kept) = (folder(), tempfile::tempdir_in("/tmp").unwrap());
    let (out, err) = (kept.path().join("stdout"), kept.path().join("stderr"));
    let started = Instant::now();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(tool().canonicalize().unwrap())
        .args(["--", "-n", "300", "big", "-q"])
        .current_dir(dir.path())
        .env_remove("RUST_MIN_STACK")
        .env("LD_PRELOAD", short_reads(kept.path(), 1000))
        .env("POSIXLY_CORRECT", "")
        .stdin(Stdio::null())
        .stdout(File::create(&out).unwrap())
        .stderr(File::create(&err).unwrap())
        .spawn()
        .expect("spawn ken run");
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
    eprintln!("ken run: {:?} (watchdog {RUN:?})", started.elapsed());
    let output = [b"==> big <==\n", &numbers(2701, 3000)[..]].concat();
    let missing = "tail: cannot open '-q' for reading: No such file or directory\n";
    assert_eq!(std::fs::read_to_string(&err).unwrap(), missing);
    assert!(std::fs::read(&out).unwrap() == output);
    assert_eq!(status.code(), Some(1));
}
