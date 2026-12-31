//! APP-COREUTILS-DD: `examples/dd/dd.ken.md`, checked and run.
//!
//! `fixtures/coreutils_dd/gnu.txt` has the operands and what GNU coreutils 9.7 `dd` gave for
//! them with `LC_ALL=C`, and `rate.txt` its last lines for many amounts and times. No test
//! runs a `dd` program. The test named `*_as_stated` pins the tool's own answers and says
//! what GNU does.
//!
//! A `ken run` of this tool spends most of its time checking it. So a row test checks the
//! tool once, forks, and runs the checked program in one child for each row, on the real
//! host, with the library function behind `ken run`.
#![cfg(target_os = "linux")]

use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

use ken_elaborator::capabilities;
use ken_elaborator::modules::{discover_source_path, SourcePathKind};
use ken_elaborator::{ElabEnv, ElabResult, NumericLitVal};
use ken_interp::eval::{
    eval_checked, CapabilityDenied, ConsoleStream, EvalStore, EvalVal, FsOpKind, FsTarget,
    HostCreatePolicy, HostFileMetadata, HostHandler, HostRead, ListCharIds, PosixHost, Resolution,
    ResolveError,
};
use ken_kernel::Decl;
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

// One row in a forked child, without the checking. The longest takes about 45 s of
// processor time, and a loaded machine needs several times that.
const ROW: Duration = Duration::from_secs(300);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these rows run
// on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

const ROWS: &str = include_str!("fixtures/coreutils_dd/gnu.txt");

/// The octets, the nanoseconds and the last line of GNU for them.
const RATES: &str = include_str!("fixtures/coreutils_dd/rate.txt");

/// The files in the folder of every row. There are also the folder `d` and the link `s` to
/// `f`.
const FILES: [(&str, &[u8]); 7] = [
    ("f", b"abcdefghij"),
    ("g", b"XYZ"),
    ("l", b"ab\ncdef\n\nxyz12345\n"),
    ("u", b"AbC\xc3\xa9 z"),
    ("t", b"0123456789ABCDEFGHIJ"),
    ("z", b"a\0\0\0\0\0\0\0b"),
    ("e", b""),
];

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/dd/dd.ken.md")
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Out {
    Kept,
    /// `/dev/full`, which refuses every write.
    Full,
    /// `/dev/null`, open for reading only.
    ReadOnly,
    /// A pipe that nobody reads.
    Gone,
}

#[derive(Clone, Debug)]
enum Stdin {
    Closed,
    /// A regular file, read from an offset on.
    File(Vec<u8>, u64),
    /// A real pipe that holds this text, of 64 KiB at most, and has no writer any more.
    Pipe(Vec<u8>),
    /// What a pipe has at each moment. A read takes from one of these texts only, as a read
    /// of a pipe takes only what is there.
    Pieces(Vec<Vec<u8>>),
    /// The same, and then a read that fails.
    Fails(Vec<Vec<u8>>),
}

/// What a name in a row's folder leads to.
#[derive(Clone, PartialEq)]
enum Entry {
    File(u32, Vec<u8>),
    Folder(u32),
    Link(PathBuf),
    Other,
}

impl std::fmt::Debug for Entry {
    fn fmt(&self, out: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Entry::File(mode, text) => {
                let start = &text[..text.len().min(60)];
                let (start, length) = (start.escape_ascii(), text.len());
                write!(out, "{mode:o} \"{start}\" ({length})")
            }
            Entry::Folder(mode) => write!(out, "folder {mode:o}"),
            Entry::Link(to) => write!(out, "link {to:?}"),
            Entry::Other => write!(out, "other"),
        }
    }
}

type Files = BTreeMap<String, Entry>;

#[derive(Clone, Debug)]
struct Row {
    group: &'static str,
    args: Vec<Vec<u8>>,
    posix: bool,
    stdin: Stdin,
    stdout: Out,
    stderr: Out,
    /// What more there is in the folder of the row.
    setup: Option<String>,
    /// What another program does when the first piece of the input was read and written.
    meanwhile: Option<String>,
    /// How many octets a file may have, if there is a limit.
    limit: Option<u64>,
    /// Whether the row needs a file system that does not hold a file of 2^63 - 1 octets.
    small_files: bool,
    /// How many nanoseconds the clock moves on between two looks at it.
    clock: u64,
    output: Vec<u8>,
    errors: Vec<u8>,
    exit: i32,
    /// The files that the run makes or changes. All others must stay as they were.
    files: Files,
    /// A file that is gone after the run.
    lost: Option<String>,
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
            stdin: Stdin::File(Vec::new(), 0),
            stdout: Out::Kept,
            stderr: Out::Kept,
            setup: None,
            meanwhile: None,
            limit: None,
            small_files: false,
            clock: 1_000_000_000,
            output: Vec::new(),
            errors: Vec::new(),
            exit: 0,
            files: Files::new(),
            lost: None,
        }
    }

    /// The row fails with this line on stderr, after the tool's name.
    fn fails(mut self, line: &str) -> Row {
        self = self.says(&format!("dd: {line}\n"));
        self.exit = 1;
        self
    }

    fn says(mut self, errors: &str) -> Row {
        self.errors.extend(errors.as_bytes());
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

    /// The run makes this file, or leaves it so.
    fn makes(self, name: &str, text: &[u8]) -> Row {
        self.leaves(name, 0o644, text)
    }

    fn leaves(mut self, name: &str, mode: u32, text: &[u8]) -> Row {
        let entry = Entry::File(mode, text.to_vec());
        self.files.insert(name.to_owned(), entry);
        self
    }

    /// The file is gone after the run.
    fn loses(mut self, name: &str) -> Row {
        self.lost = Some(name.to_owned());
        self
    }

    fn with(mut self, setup: &str) -> Row {
        self.setup = Some(setup.to_owned());
        self
    }

    fn while_it_runs(mut self, step: &str) -> Row {
        self.meanwhile = Some(step.to_owned());
        self
    }

    fn where_files_are_small(mut self) -> Row {
        self.small_files = true;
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

/// `is TEXT`, or `zeros N` for so many null octets.
fn contents(form: &str) -> Vec<u8> {
    let (form, text) = form.split_once(' ').unwrap_or((form, ""));
    match form {
        "zeros" => vec![0; text.parse().unwrap()],
        "is" => unescaped(text),
        other => panic!("form {other}"),
    }
}

/// The rows of the fixture, in order. Below a line `$ OPERANDS` come what differs from the
/// usual surroundings, the output, the lines on stderr after `!`, the files that are new or
/// changed, and the exit code.
fn gnu_rows() -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    let mut group = "";
    for line in ROWS.lines() {
        let (mark, text) = line.split_once(' ').unwrap_or((line, ""));
        match mark {
            "#" => continue,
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
            "clock" => row.clock = text.parse().unwrap(),
            "limit" => row.limit = Some(text.parse().unwrap()),
            // A stated divergence: the tool cannot tell which it has.
            "pipe" => {}
            "meanwhile" => row.meanwhile = Some(text.to_owned()),
            "+" => row.setup = Some(text.to_owned()),
            "in" => match &mut row.stdin {
                Stdin::Pieces(pieces) => pieces.push(contents(text)),
                other => *other = Stdin::Pieces(vec![contents(text)]),
            },
            "full" => row.stdout = Out::Full,
            "out" => row.output = contents(text),
            "!" => row.errors.extend([&unescaped(text)[..], b"\n"].concat()),
            "file" => {
                let mut words = text.splitn(3, ' ');
                let (name, mode) = (words.next().unwrap(), words.next().unwrap());
                let mode = u32::from_str_radix(mode, 8).unwrap();
                let entry = Entry::File(mode, contents(words.next().unwrap()));
                let name = String::from_utf8(unescaped(name)).unwrap();
                row.files.insert(name, entry);
            }
            "exit" => row.exit = text.parse().unwrap(),
            other => panic!("mark {other}"),
        }
    }
    rows
}

/// Where a file cannot have 2^63 - 1 octets. tmpfs holds one, and ext4 stops at 2^44.
fn place_of_small_files() -> &'static str {
    let places = ["/tmp", env!("CARGO_TARGET_TMPDIR")];
    let small = |place: &&str| {
        let file = tempfile::tempfile_in(place).unwrap();
        file.set_len(i64::MAX as u64).is_err()
    };
    let found = places.into_iter().find(small);
    found.expect("a file system with a limit, or nothing is measured")
}

/// A new folder with the files of every row.
fn folder(place: &str) -> tempfile::TempDir {
    let made = tempfile::tempdir_in(place).unwrap();
    let set = |name: &str, mode| {
        let at = made.path().join(name);
        std::fs::set_permissions(at, PermissionsExt::from_mode(mode)).unwrap();
    };
    for (name, text) in FILES {
        std::fs::write(made.path().join(name), text).unwrap();
        set(name, 0o644);
    }
    std::fs::create_dir(made.path().join("d")).unwrap();
    set("d", 0o755);
    std::os::unix::fs::symlink("f", made.path().join("s")).unwrap();
    made
}

/// What a folder holds. Files that may not be read are made readable for it.
fn files_of(dir: &Path) -> Files {
    let entry = |path: &Path| {
        let facts = path.symlink_metadata().unwrap();
        let mode = facts.permissions().mode() & 0o7777;
        if facts.is_symlink() {
            Entry::Link(path.read_link().unwrap())
        } else if facts.is_dir() {
            Entry::Folder(mode)
        } else if facts.is_file() {
            std::fs::set_permissions(path, PermissionsExt::from_mode(mode | 0o400)).unwrap();
            let text = std::fs::read(path).unwrap();
            std::fs::set_permissions(path, PermissionsExt::from_mode(mode)).unwrap();
            Entry::File(mode, text)
        } else {
            Entry::Other
        }
    };
    let found = std::fs::read_dir(dir).unwrap().map(|found| found.unwrap());
    let named = |found: std::fs::DirEntry| {
        let name = found.file_name().into_string().unwrap();
        (name, entry(&found.path()))
    };
    found.map(named).collect()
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

/// The host of a row: the real one, with the row's own clock and input.
struct RowHost {
    posix: PosixHost,
    now: BigInt,
    clock: u64,
    pieces: Option<std::collections::VecDeque<Vec<u8>>>,
    fails: bool,
    meanwhile: Option<String>,
    /// Whether the last read took the rest of a piece.
    at_a_break: bool,
}

/// Makes the files of a row, with a command that this file or the fixture spells out. It names files in the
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

impl HostHandler for RowHost {
    type Handle = <PosixHost as HostHandler>::Handle;

    fn clock_monotonic_now(&mut self) -> BigInt {
        let now = self.now.clone();
        self.now += self.clock;
        now
    }

    fn clock_sleep_until(&mut self, deadline: BigInt) {
        self.posix.clock_sleep_until(deadline)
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
        let Some(pieces) = &mut self.pieces else {
            return self.posix.console_read(stream, limit);
        };
        if self.at_a_break {
            if let Some(step) = self.meanwhile.take() {
                shell(&step, None);
            }
        }
        let Some(piece) = pieces.front_mut() else {
            return match self.fails {
                true => Err(io::Error::from_raw_os_error(libc::EIO)),
                false => Ok(HostRead::Eof),
            };
        };
        let taken: Vec<u8> = piece.drain(..limit.min(piece.len())).collect();
        self.at_a_break = piece.is_empty();
        if self.at_a_break {
            pieces.pop_front();
        }
        Ok(HostRead::Chunk(taken))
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
        self.posix.fs_metadata_at(handle)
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

/// Runs `main` of the checked program in this forked child, in `dir`, with `streams` for its
/// standard streams.
///
/// Gives the exit code, and how much of what the run held was its record of every read and
/// write. Only the function that runs a row here keeps one, not `ken run`.
fn run_row(
    (env, results): Program,
    row: &Row,
    dir: &Path,
    streams: [File; 3],
) -> Result<(i32, usize), String> {
    std::env::set_current_dir(dir).map_err(|error| error.to_string())?;
    // SAFETY: this process is a forked child of one thread.
    unsafe { libc::umask(0o022) };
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
    if let Some(limit) = row.limit {
        let both = libc::rlimit {
            rlim_cur: limit,
            rlim_max: limit,
        };
        // SAFETY: `both` is a valid value, and both calls touch only this forked child.
        unsafe {
            assert_eq!(libc::setrlimit(libc::RLIMIT_FSIZE, &both), 0);
            libc::signal(libc::SIGXFSZ, libc::SIG_IGN);
        }
    }
    let environment: Vec<(Vec<u8>, Vec<u8>)> = match row.posix {
        true => vec![(b"POSIXLY_CORRECT".to_vec(), b"1".to_vec())],
        false => Vec::new(),
    };
    let pieces = match &row.stdin {
        Stdin::Pieces(pieces) | Stdin::Fails(pieces) => Some(pieces),
        Stdin::Closed | Stdin::File(..) | Stdin::Pipe(_) => None,
    };
    let given = |pieces: &Vec<Vec<u8>>| {
        let given = pieces.iter().filter(|piece| !piece.is_empty());
        given.cloned().collect()
    };
    let mut host = RowHost {
        posix: PosixHost::new(),
        now: BigInt::from(5),
        clock: row.clock,
        pieces: pieces.map(given),
        fails: matches!(row.stdin, Stdin::Fails(_)),
        meanwhile: row.meanwhile.clone(),
        at_a_break: false,
    };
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

/// What came of one run.
#[derive(Debug)]
struct Seen {
    exit: Option<i32>,
    output: Vec<u8>,
    errors: Vec<u8>,
    /// Why there is no exit code of the program's, if that is so.
    failure: String,
    /// The octets that the run held at most, beyond what the checked tool takes and without
    /// the record.
    most: Option<usize>,
    before: Files,
    after: Files,
    /// Where a file that is standard input was left.
    input_at: u64,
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

/// Checks the tool once, runs every row in its own folder and child process, and fails with
/// all the rows that differ.
fn check_rows(name: &str, rows: &[Row]) {
    assert!(!rows.is_empty(), "{name}: no rows");
    let failures = on_a_large_stack(|| {
        let started = Instant::now();
        let mut program = Some(checked_tool());
        eprintln!("{name}: checked: {:?}", started.elapsed());
        let run = |row| difference(row, &run_in_child(&mut program, row));
        let failures: Vec<String> = rows.iter().filter_map(run).collect();
        eprintln!("{name}: {} rows: {:?}", rows.len(), started.elapsed());
        failures
    });
    assert!(
        failures.is_empty(),
        "\n{} differ\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// The rows of a group of the fixture.
fn check_group(name: &str, group: &str) {
    let rows: Vec<Row> = gnu_rows()
        .into_iter()
        .filter(|row| row.group == group)
        .collect();
    check_rows(name, &rows);
}

fn stream(kind: Out, kept: &Path) -> File {
    match kind {
        Out::Kept => File::create(kept).unwrap(),
        Out::Full => File::options().write(true).open("/dev/full").unwrap(),
        Out::ReadOnly => File::open("/dev/null").unwrap(),
        // The reader is dropped here.
        Out::Gone => File::from(OwnedFd::from(std::io::pipe().unwrap().1)),
    }
}

fn run_in_child(program: &mut Option<Program>, row: &Row) -> Seen {
    let place = match row.small_files {
        true => place_of_small_files(),
        false => "/tmp",
    };
    let (dir, kept) = (folder(place), tempfile::tempdir_in("/tmp").unwrap());
    if let Some(setup) = &row.setup {
        shell(setup, Some(dir.path()));
    }
    let before = files_of(dir.path());
    let at = |name: &str| kept.path().join(name);
    // The child writes through its copy of this process's standard streams. Holding both
    // locks across the fork, with nothing buffered, means that no other thread holds one
    // in the child, which has only this thread and may take them again.
    let mut out_lock = std::io::stdout().lock();
    let err_lock = std::io::stderr().lock();
    let stdin = match &row.stdin {
        Stdin::File(text, offset) => {
            std::fs::write(at("stdin"), text).unwrap();
            let mut file = File::open(at("stdin")).unwrap();
            file.seek(SeekFrom::Start(*offset)).unwrap();
            file
        }
        Stdin::Pipe(text) => {
            let (reader, mut writer) = std::io::pipe().unwrap();
            assert!(text.len() <= 64 * 1024);
            writer.write_all(text).unwrap();
            File::from(OwnedFd::from(reader))
        }
        // The host of the row gives the input, or the child closes it.
        Stdin::Closed | Stdin::Pieces(_) | Stdin::Fails(_) => File::open("/dev/null").unwrap(),
    };
    let mut same_input = stdin.try_clone().unwrap();
    let is_pipe = matches!(row.stdin, Stdin::Pipe(_));
    let streams = [
        stdin,
        stream(row.stdout, &at("stdout")),
        stream(row.stderr, &at("stderr")),
    ];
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
            run_row(program, row, dir.path(), streams)
        }));
        let most = MOST.load(Relaxed);
        let (name, text) = match ran {
            Ok(Ok((code, record))) => {
                if let Some(most) = most.checked_sub(held + record) {
                    let _ = std::fs::write(at("most"), most.to_string());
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
    wait_for(child, ROW);
    let read = |name: &str| std::fs::read(at(name)).unwrap_or_default();
    Seen {
        exit: String::from_utf8(read("code")).unwrap().parse().ok(),
        output: read("stdout"),
        errors: read("stderr"),
        failure: String::from_utf8_lossy(&read("failure")).into_owned(),
        most: String::from_utf8(read("most")).unwrap().parse().ok(),
        before,
        after: files_of(dir.path()),
        input_at: match is_pipe {
            true => 0,
            false => same_input.stream_position().unwrap(),
        },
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
    let mut files = seen.before.clone();
    files.extend(row.files.clone());
    files.retain(|name, _| row.lost.as_ref() != Some(name));
    let same = seen.exit == Some(row.exit)
        && seen.output == row.output
        && seen.errors == row.errors
        && seen.after == files
        && seen.failure.is_empty();
    if same {
        return None;
    }
    let args = row.args.iter().map(|arg| arg.escape_ascii().to_string());
    let args: Vec<_> = args.collect();
    let short = |octets: &[u8]| octets[..octets.len().min(200)].escape_ascii().to_string();
    let other = |a: &Files, b: &Files| -> Vec<String> {
        let differs = a.iter().filter(|(name, entry)| b.get(*name) != Some(entry));
        differs
            .map(|(name, entry)| format!("{name} {entry:?}"))
            .collect()
    };
    Some(format!(
        "{args:?} {:?} {}\n  gave     exit {:?}, \"{}\", stderr \"{}\", files {:?}\n  expected exit {}, \"{}\", stderr \"{}\", files {:?}",
        row.stdout, seen.failure,
        seen.exit, short(&seen.output), seen.errors.escape_ascii(), other(&seen.after, &files),
        row.exit, short(&row.output), row.errors.escape_ascii(), other(&files, &seen.after),
    ))
}

/// AC-1. Promise class: normative compatibility vector. The commands of the script behind
/// the frame.
#[test]
fn the_commands_of_the_frame_match_gnu() {
    check_group("the_commands_of_the_frame_match_gnu", "frame");
}

/// AC-1. Promise class: normative compatibility vector. Commands that read `/dev/zero` or
/// `/dev/null` or write to it, with a file in the folder in its place.
#[test]
fn commands_with_files_for_devices_match_gnu() {
    check_group(
        "commands_with_files_for_devices_match_gnu",
        "stands for a path outside",
    );
}

/// AC-1. Promise class: normative compatibility vector.
#[test]
fn operands_and_their_errors_match_gnu() {
    check_group("operands_and_their_errors_match_gnu", "operands");
}

/// AC-1. Promise class: normative compatibility vector. Sizes, counts and flags.
#[test]
fn blocks_match_gnu() {
    check_group("blocks_match_gnu", "blocks");
}

/// AC-1. Promise class: normative compatibility vector. `skip` and `seek`.
#[test]
fn skipped_blocks_match_gnu() {
    check_group("skipped_blocks_match_gnu", "places");
}

/// AC-1. Promise class: normative compatibility vector.
#[test]
fn conversions_match_gnu() {
    check_group("conversions_match_gnu", "conversions");
}

/// AC-1. Promise class: normative compatibility vector. `block` and `unblock`.
#[test]
fn records_match_gnu() {
    check_group("records_match_gnu", "records");
}

/// AC-1. Promise class: normative compatibility vector. A write that puts out only a part
/// of its block, because the file may not grow further.
#[test]
fn a_write_that_stops_in_a_block_matches_gnu() {
    check_group("a_write_that_stops_in_a_block_matches_gnu", "limit");
}

/// APP-COREUTILS-DD-APPEND-KEEPS-OTHER-WRITES, AC-1 and AC-3. Promise class: normative
/// compatibility vector.
///
/// MEASURED: `oflag=append` with and without `seek`, `notrunc`, `sparse` and a file that is
/// there, while another program appends to the file between two reads, or cuts it. CLAIMED:
/// every write goes to the end that the file has then. THE GAP: the other program works
/// between two writes. `two_that_append_lose_no_line` has two that write at the same time.
#[test]
fn what_others_append_stays_as_with_gnu() {
    check_group("what_others_append_stays_as_with_gnu", "append");
}

/// AC-1. Promise class: normative compatibility vector. Standard input whose read fails.
/// GNU's answers are from a run in which its Nth read gave this error.
#[test]
fn a_read_that_fails_matches_gnu() {
    let failed = "error reading 'standard input': Input/output error";
    let last = "copied, 1 s, ";
    let row = |args, given: &[u8], records: &str, end: &str| {
        let row = Row::new("", args).reads(Stdin::Fails(vec![given.to_vec()]));
        row.fails(failed).says(&format!("{records}{last}{end}"))
    };
    let six = "6 bytes ";
    let rows = [
        row(
            "bs=3",
            b"",
            "0+0 records in\n0+0 records out\n0 bytes ",
            "0 B/s\n",
        ),
        row(
            "bs=3",
            b"abcdef",
            &format!("2+0 records in\n2+0 records out\n{six}"),
            "6 B/s\n",
        )
        .gives(b"abcdef"),
        row(
            "ibs=3 obs=5",
            b"abcdef",
            &format!("2+0 records in\n1+1 records out\n{six}"),
            "6 B/s\n",
        )
        .gives(b"abcdef"),
        row(
            "ibs=3 obs=5 of=o",
            b"abcdef",
            &format!("2+0 records in\n1+1 records out\n{six}"),
            "6 B/s\n",
        )
        .makes("o", b"abcdef"),
        row(
            "ibs=3 of=o conv=swab",
            b"abcdef",
            &format!("2+0 records in\n0+1 records out\n{six}"),
            "6 B/s\n",
        )
        .makes("o", b"badcfe"),
        row(
            "ibs=3 of=o conv=block cbs=4",
            b"abcdef",
            "2+0 records in\n0+1 records out\n1 truncated record\n4 bytes ",
            "4 B/s\n",
        )
        .makes("o", b"abcd"),
        row(
            "bs=3 of=t conv=notrunc",
            b"abc",
            "1+0 records in\n1+0 records out\n3 bytes ",
            "3 B/s\n",
        )
        .makes("t", b"abc3456789ABCDEFGHIJ"),
    ];
    check_rows("a_read_that_fails_matches_gnu", &rows);
}

/// What `ken run` gives the evaluator of a checked program: its literals.
fn store(env: &ElabEnv) -> EvalStore {
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    for (id, literal) in &env.num_values {
        let value = match literal {
            NumericLitVal::Int(n) => EvalVal::from(n.clone()),
            NumericLitVal::Float(f) => EvalVal::Float(*f),
            NumericLitVal::Float32(f) => EvalVal::Float32(*f),
            NumericLitVal::Decimal { coeff, exp } => {
                ken_interp::decimal_value(env.prelude_env.mkdecimalpair_id, coeff.clone(), *exp)
            }
            NumericLitVal::Str(s) => EvalVal::Str(s.clone()),
            NumericLitVal::Bytes(b) => EvalVal::Bytes(b.clone()),
        };
        store.num_values.insert(*id, value);
    }
    store.list_char_ids = Some(ListCharIds {
        nil_id: env.prelude_env.nil_id,
        cons_id: env.prelude_env.cons_id,
    });
    store
}

/// AC-1. Promise class: normative compatibility vector.
///
/// MEASURED: the tool's `transfer_line`, evaluated on the octets and nanoseconds of every
/// line of the fixture. CLAIMED: the last line of the tool is GNU's for each amount and
/// time. THE GAP: the amounts and times of the fixture were chosen around the places where
/// the form changes.
#[test]
fn the_last_line_matches_gnu() {
    let lines: Vec<Vec<&str>> = RATES
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| line.split('\t').collect())
        .collect();
    let part = |at: usize, chunk: &[Vec<&str>]| {
        let ends = ")".repeat(2 * chunk.len());
        let calls = chunk.iter().map(|line| {
            let call = format!("transfer_line {} {}", line[0], line[1]);
            format!("(bytes_concat ({call}) (bytes_concat b\"\\n\" ")
        });
        let calls: String = calls.collect();
        format!("const part_{at} : Bytes = {calls}b\"\"{ends}\n")
    };
    let chunks = || lines.chunks(30).enumerate();
    let questions: String = chunks().map(|(at, chunk)| part(at, chunk)).collect();
    let given: String = on_a_large_stack(|| {
        let (mut env, _) = checked_tool();
        env.elaborate_file(&questions).expect("the questions check");
        let mut store = store(&env);
        let mut answer = |at: usize| {
            let name = format!("part_{at}");
            let Some(Decl::Transparent { body, ty, .. }) = env.env.lookup(env.globals[&name])
            else {
                panic!("{name} has no body");
            };
            match eval_checked(body, ty, &env.env, &mut store) {
                Ok(EvalVal::Bytes(answer)) => String::from_utf8(answer).unwrap(),
                other => panic!("{name}: {other:?}"),
            }
        };
        chunks().map(|(at, _)| answer(at)).collect()
    });
    let given: Vec<&str> = given.lines().collect();
    assert_eq!(given.len(), lines.len());
    let differ: Vec<String> = lines
        .iter()
        .zip(given)
        .filter(|(line, given)| line[2] != *given)
        .map(|(line, given)| format!("{line:?} {given}"))
        .collect();
    assert!(differ.is_empty(), "{differ:#?}");
}

const HELP: &str = "usage: dd [OPERAND]...\nCopy a file in blocks and convert it on the way.\n\n  if=FILE, of=FILE       read from FILE, write to FILE\n  ibs=N, obs=N           octets in a block that is read, or written; 512\n  bs=N                   both; each block is written as it was read\n  count=N                copy only N input blocks\n  skip=N, iseek=N        leave out N input blocks\n  seek=N, oseek=N        leave out N output blocks\n  cbs=N                  length of a record for block and unblock\n  conv=CONV[,CONV]...    lcase, ucase, swab, block, unblock, sync, notrunc,\n                         nocreat, excl, sparse, fsync, fdatasync\n  iflag=FLAG[,FLAG]...   fullblock, count_bytes, skip_bytes\n  oflag=FLAG[,FLAG]...   append, seek_bytes\n  status=LEVEL           noxfer: no last line; none: errors only\n      --help             print this text\n      --version          print the tool's name\n\nN may end in c (1), w (2), b (512), kB (1000), K (1024), MB, M, and so on for\nG T P E, and be a product as in 2x512. With a B in it, count, skip and seek\nare in octets.\n";

/// AC-1 and AC-3. Promise class: normative compatibility vector; the tool's own answers,
/// each a stated divergence. No row touches a file, except where it says what it makes. The
/// comments say what GNU does.
#[test]
fn each_divergence_is_as_stated() {
    let refused = |args: &str, operand: &str| {
        Row::new("", args).fails(&format!("{operand} is not supported"))
    };
    let unknown_ends = "ibs above 65536 on standard input needs iflag=fullblock with count, \
                        skip, conv=sync or conv=sparse";
    let done = |records: &str, octets: &str| {
        format!("{records} records in\n{records} records out\n{octets}")
    };
    let pieces = || Stdin::Pieces(vec![vec![b'a'; 50_000], vec![b'b'; 50_000]]);
    let (all, start) = (
        [vec![b'a'; 50_000], vec![b'b'; 50_000]].concat(),
        [vec![b'a'; 50_000], vec![b'b'; 20_000]].concat(),
    );
    let appends = |meanwhile| {
        Row::new("", "of=t oflag=append conv=notrunc bs=64")
            .reads(Stdin::Pieces(vec![b"one\n".to_vec(), b"two\n".to_vec()]))
            .while_it_runs(meanwhile)
    };
    let two = done("0+2", "8 bytes copied, 1 s, 8 B/s\n");
    let large = "100000 bytes (100 kB, 98 KiB) copied, 1 s, 100 kB/s\n";
    let mut rows = vec![
        // GNU prints its own texts.
        Row::new("", "--version").gives(b"dd (Ken examples)\n"),
        Row::new("", "--help").gives(HELP.as_bytes()),
        // GNU goes on where it stood in standard output.
        Row::new("", "if=f seek=1").fails("seek needs of=FILE"),
        Row::new("", "if=f oseek=3B").fails("seek needs of=FILE"),
        // GNU waits for the disk if standard output is a file, and else fails at the end.
        Row::new("", "if=f conv=fsync").fails("conv=fsync and conv=fdatasync need of=FILE"),
        Row::new("", "if=f conv=fdatasync").fails("conv=fsync and conv=fdatasync need of=FILE"),
        // GNU asks the system for the memory, and fails or not.
        Row::new("", "if=f of=t bs=1073741825")
            .fails("a block of more than 1073741824 bytes is not supported"),
        Row::new("", "if=f of=t obs=2G")
            .fails("a block of more than 1073741824 bytes is not supported"),
        Row::new("", "if=f of=o ibs=4G count=0")
            .says(&done("0+0", "0 bytes copied, 1 s, 0 B/s\n"))
            .makes("o", b""),
        // GNU reports `failed to open 'standard input'` or a bad file descriptor.
        Row::new("", "")
            .reads(Stdin::Closed)
            .says(&done("0+0", "0 bytes copied, 1 s, 0 B/s\n")),
        // GNU ends by SIGPIPE.
        {
            let mut row = Row::new("", "if=f").into(Out::Gone);
            row.exit = 1;
            row
        },
        // GNU reports a bad file descriptor.
        Row::new("", "if=f")
            .into(Out::ReadOnly)
            .says(&done("0+1", "10 bytes copied, 1 s, 10 B/s\n")),
        // GNU reads a whole block of a file, and what is there of a pipe. The tool cannot
        // tell which it has, and refuses where that changes the octets.
        Row::new("", "of=t bs=65537 count=1")
            .reads(pieces())
            .fails(unknown_ends),
        Row::new("", "of=t bs=65537 skip=1")
            .reads(pieces())
            .fails(unknown_ends),
        Row::new("", "of=t bs=65537 conv=sync")
            .reads(pieces())
            .fails(unknown_ends),
        Row::new("", "of=t bs=65537 conv=sparse")
            .reads(pieces())
            .fails(unknown_ends),
        // As GNU with `fullblock`.
        Row::new("", "of=o bs=70000 count=1 iflag=fullblock")
            .reads(pieces())
            .says(&done(
                "1+0",
                "70000 bytes (70 kB, 68 KiB) copied, 1 s, 70 kB/s\n",
            ))
            .makes("o", &start),
        // GNU gives the same octets, and other numbers of blocks for a file.
        Row::new("", "of=o bs=70000")
            .reads(pieces())
            .says(&done("0+2", large))
            .makes("o", &all),
        // GNU goes on with the file that it opened, and gives `two` to `w`.
        appends("mv t w; echo new >t")
            .says(&two)
            .makes("w", b"0123456789ABCDEFGHIJone\n")
            .makes("t", b"new\ntwo\n"),
        // GNU goes on with the removed file, so `two` is lost with it.
        appends("rm t").says(&two).makes("t", b"two\n"),
        // GNU goes on, since it has the file open.
        appends("chmod 444 t")
            .fails("error writing 't': Permission denied")
            .says("0+2 records in\n0+1 records out\n4 bytes copied, 1 s, 4 B/s\n")
            .leaves("t", 0o444, b"0123456789ABCDEFGHIJone\n"),
        // GNU has the file open and waits for the disk. The tool cannot find the file to wait
        // for: the last block went to the file that had the name.
        Row::new("", "of=t oflag=append conv=notrunc,fsync bs=64")
            .reads(Stdin::Pieces(vec![b"one\n".to_vec()]))
            .while_it_runs("mv t w")
            .fails("failed to open 't': No such file or directory")
            .says(&done("0+1", "4 bytes copied, 1 s, 4 B/s\n"))
            .makes("w", b"0123456789ABCDEFGHIJone\n")
            .loses("t"),
        // GNU warns `partial read (2 bytes); suggest iflag=fullblock` here, and not if a file
        // is standard input. The tool cannot tell which it has.
        Row::new("", "bs=5 skip=2 iflag=skip_bytes count=1")
            .reads(Stdin::Pieces(vec![b"abcdefghij".to_vec()]))
            .says(&done("1+0", "5 bytes copied, 1 s, 5 B/s\n"))
            .gives(b"cdefg"),
        // For a pipe GNU names the 2 octets that were left out, and not the short read after it.
        Row::new("", "bs=3 skip=2B count=2")
            .reads(Stdin::Pieces(vec![
                b"ab".to_vec(),
                b"c".to_vec(),
                b"defgh".to_vec(),
            ]))
            .says("dd: warning: partial read (1 byte); suggest iflag=fullblock\n")
            .says(&done("1+1", "4 bytes copied, 1 s, 4 B/s\n"))
            .gives(b"cdef"),
    ];
    // Offsets that the file system does not have; for ext4 those above 2^44 - 4096. GNU
    // moves there, reports that, and exits 1. The tool cannot ask for the limit.
    let nothing = done("0+0", "0 bytes copied, 1 s, 0 B/s\n");
    let too_far = "9223372036854775807";
    let cut = format!("failed to truncate to {too_far} bytes in output file 'o': File too large");
    rows.extend([
        // GNU reports `o: cannot seek: Invalid argument` and copies nothing.
        Row::new("", &format!("if=f of=o bs=1 seek={too_far} conv=notrunc"))
            .where_files_are_small()
            .fails("error writing 'o': Invalid argument")
            .says("1+0 records in\n0+0 records out\n0 bytes copied, 1 s, 0 B/s\n")
            .makes("o", b""),
        // GNU adds `o: cannot seek: Invalid argument`.
        Row::new("", &format!("if=f of=o bs=1 seek={too_far} count=0"))
            .where_files_are_small()
            .fails(&cut)
            .says(&nothing)
            .makes("o", b""),
        // GNU exits 0, since it can move there.
        {
            let mut row = Row::new("", "if=f of=o bs=300 seek=5 count=0");
            row.limit = Some(1024);
            row.fails("failed to truncate to 1500 bytes in output file 'o': File too large")
                .says(&nothing)
                .makes("o", b"")
        },
        // GNU reports `o: cannot seek: Invalid argument`.
        Row::new(
            "",
            &format!("if=f of=o bs=1 seek={too_far} count=0 conv=notrunc"),
        )
        .where_files_are_small()
        .says(&nothing)
        .makes("o", b""),
        // GNU reports `f: cannot skip: Invalid argument`.
        Row::new("", &format!("if=f of=o bs=1 skip={too_far}"))
            .where_files_are_small()
            .says(&format!(
                "dd: f: cannot skip to specified offset\n{nothing}"
            ))
            .makes("o", b""),
        // For a file as standard input, GNU reports `'standard input': cannot skip: Value too
        // large for defined data type` and exits 1. For a pipe it does this.
        Row::new("", "bs=3 skip=3074457345618258603")
            .reads(Stdin::File(b"abc".to_vec(), 0))
            .says(&format!(
                "dd: 'standard input': cannot skip to specified offset\n{nothing}"
            )),
    ]);
    // GNU converts, goes on after errors, or opens the file in another way.
    for word in ["ascii", "ebcdic", "ibm", "noerror"] {
        let operand = format!("conv={word}");
        rows.push(refused(&format!("if=f of=t {operand}"), &operand));
    }
    let both = |flag| ["iflag", "oflag"].map(|name| format!("{name}={flag}"));
    let one = [
        "iflag=append",
        "iflag=seek_bytes",
        "oflag=count_bytes",
        "oflag=skip_bytes",
    ];
    let flags = FLAGS.iter().flat_map(both);
    for operand in flags.chain(one.map(str::to_owned)) {
        rows.push(refused(&format!("if=f of=t {operand}"), &operand));
    }
    rows.push(refused("if=f of=t status=progress", "status=progress"));
    rows.push(refused("if=f of=n conv=ascii,lcase", "conv=ascii"));
    check_rows("each_divergence_is_as_stated", &rows);
}

/// The flags of GNU that this tool refuses, for the input and for the output.
const FLAGS: [&str; 9] = [
    "direct",
    "directory",
    "dsync",
    "noatime",
    "nocache",
    "noctty",
    "nofollow",
    "nonblock",
    "sync",
];

/// AC-1. Promise class: normative compatibility vector. The lines at the end cannot be
/// written.
#[test]
fn lost_lines_at_the_end_match_gnu() {
    let mut rows = vec![
        Row::new("", "if=f of=o"),
        Row::new("", "if=f of=o status=none"),
    ];
    rows[0].exit = 1;
    for row in &mut rows {
        row.stderr = Out::Full;
        *row = row.clone().makes("o", b"abcdefghij");
    }
    check_rows("lost_lines_at_the_end_match_gnu", &rows);
}

/// AC-1. Promise class: normative compatibility vector.
///
/// MEASURED: blocks of standard input as a real file and as a real pipe that is full, with
/// sizes that do not divide 8192. CLAIMED: a block is what one read of the system gives.
/// THE GAP: the pipe is full before the run starts; the rows with pieces have one that
/// fills in between.
#[test]
fn blocks_of_a_real_input_match_gnu() {
    let text: Vec<u8> = (0..5000)
        .flat_map(|n| format!("{n:06}\n").into_bytes())
        .collect();
    let copied = |blocks: &str, octets: &str| {
        format!("{blocks} records in\n{blocks} records out\n{octets} copied, 1 s, ")
    };
    let mut rows = Vec::new();
    for input in [Stdin::File(text.clone(), 0), Stdin::Pipe(text.clone())] {
        let row = |args| Row::new("", args).reads(input.clone());
        let nine = copied("3+0", "9000 bytes (9.0 kB, 8.8 KiB)");
        if matches!(input, Stdin::File(..)) {
            // GNU leaves out these octets without a warning; for a pipe it gives one.
            let five = copied("2+0", "10 bytes");
            rows.push(
                row("bs=5 skip=2 iflag=skip_bytes count=2")
                    .gives(&text[2..12])
                    .says(&format!("{five}10 B/s\n")),
            );
        }
        let three = copied("1+0", "3000 bytes (3.0 kB, 2.9 KiB)");
        rows.push(
            row("bs=3000 count=3")
                .gives(&text[..9000])
                .says(&format!("{nine}9.0 kB/s\n")),
        );
        rows.push(
            row("bs=3000 skip=3 count=1")
                .gives(&text[9000..12_000])
                .says(&format!("{three}3.0 kB/s\n")),
        );
        let all = copied("11+1", "35000 bytes (35 kB, 34 KiB)");
        rows.push(row("bs=3000").gives(&text).says(&format!("{all}35 kB/s\n")));
    }
    check_rows("blocks_of_a_real_input_match_gnu", &rows);
}

/// AC-1. Promise class: normative compatibility vector. What the tool leaves of a file that
/// is its standard input, for the command that comes next in `(dd ...; cat) <f`.
#[test]
fn the_rest_of_the_input_is_left_as_by_gnu() {
    let cases = [
        ("bs=3 count=1", 3, 6),
        ("bs=2 skip=1 count=2", 0, 6),
        ("ibs=4 obs=3 count=1", 1, 5),
        ("bs=4 count=5B iflag=fullblock", 0, 5),
        ("bs=3 count=0", 2, 2),
        ("bs=3", 0, 10),
    ];
    let left = on_a_large_stack(|| {
        let mut program = Some(checked_tool());
        cases.map(|(args, from, _)| {
            let input = Stdin::File(b"abcdefghij".to_vec(), from);
            let row = Row::new("", &format!("{args} status=none")).reads(input);
            let seen = run_in_child(&mut program, &row);
            assert_eq!((seen.exit, &*seen.failure), (Some(0), ""), "{args}");
            (args, from, seen.input_at)
        })
    });
    assert_eq!(left, cases);
}

/// Promise class: durable invariant.
///
/// MEASURED: the octets that the allocator holds at most in a run that copies a short file
/// and in one that copies a file four times as long, with the same blocks. CLAIMED: the memory does not depend on the
/// length of the file. THE GAP: one size of block for each way to copy.
#[test]
fn what_is_held_does_not_grow_with_the_file() {
    const SHORT: usize = 32 * 1024;
    const LONG: usize = 128 * 1024;
    let seen = on_a_large_stack(|| {
        let mut program = Some(checked_tool());
        let mut most = |args: &str, size: usize| {
            let row = Row::new("", &format!("if=Z of=o status=none {args}"));
            let seen = run_in_child(&mut program, &row.with(&format!("truncate -s {size} Z")));
            assert_eq!((seen.exit, &*seen.failure), (Some(0), ""), "{args}");
            let text = |name| match &seen.after[name] {
                Entry::File(_, text) => text,
                other => panic!("{name}: {other:?}"),
            };
            assert!(text("o") == text("Z"), "{args} {size}");
            seen.most.unwrap()
        };
        ["bs=1K", "ibs=1K obs=700", "bs=1K conv=swab"]
            .map(|args| (args, most(args, SHORT), most(args, LONG)))
    });
    eprintln!("what_is_held_does_not_grow_with_the_file: {seen:?}");
    for (args, short, long) in seen {
        // The loop has two more levels for the longer file, and each keeps a state that can
        // hold a block. A run that kept the file would hold 96 KiB more.
        assert!(long < short + (LONG - SHORT) / 2, "{args}: {short} {long}");
    }
}

/// Whether all that was written to this pipe has been read.
fn is_read_empty(input: &std::process::ChildStdin) -> bool {
    let mut left: libc::c_int = 0;
    // SAFETY: the descriptor is open, and `left` is a valid out-pointer.
    let asked = unsafe { libc::ioctl(input.as_raw_fd(), libc::FIONREAD, &mut left) };
    assert_eq!(asked, 0);
    left == 0
}

/// APP-COREUTILS-DD-APPEND-KEEPS-OTHER-WRITES, AC-1. Promise class: durable invariant.
///
/// MEASURED: two `ken run` with `oflag=append` on one file. Each has opened the file
/// and read its first line before either gets the rest, 40 lines, one in each block. CLAIMED: no line of either is
/// lost, and each keeps its order. THE GAP: how much of the two runs overlaps is up to the
/// machine; the first line of the later one is over the other's if it is written at a place
/// that was counted.
#[test]
fn two_that_append_lose_no_line() {
    let (dir, kept) = (folder("/tmp"), tempfile::tempdir_in("/tmp").unwrap());
    let log = dir.path().join("t");
    let started = Instant::now();
    let line = |who: &str, number: usize| format!("{who} writes {number:05}\n");
    let mut runs = ["one", "two"].map(|who| {
        let child = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("run")
            .arg(tool().canonicalize().unwrap())
            .args(["--", "bs=17", "of=t", "oflag=append", "conv=notrunc"])
            .args(["iflag=fullblock", "status=none"])
            .current_dir(dir.path())
            .env_remove("RUST_MIN_STACK")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(File::create(kept.path().join(who)).unwrap())
            .spawn()
            .expect("spawn ken run");
        (who, child)
    });
    for (who, child) in &mut runs {
        let input = child.stdin.as_mut().unwrap();
        input.write_all(line(who, 0).as_bytes()).unwrap();
    }
    while !runs
        .iter()
        .all(|(_, child)| is_read_empty(child.stdin.as_ref().unwrap()))
    {
        if started.elapsed() > RUN {
            runs.iter_mut().for_each(|(_, child)| child.kill().unwrap());
            panic!("the tool does not read");
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    for (who, child) in &mut runs {
        let rest: String = (1..=40).map(|number| line(who, number)).collect();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(rest.as_bytes())
            .unwrap();
    }
    for (who, child) in &mut runs {
        let errors = || std::fs::read_to_string(kept.path().join(&*who)).unwrap();
        assert_eq!(child.wait().unwrap().code(), Some(0), "{}", errors());
    }
    eprintln!("two runs: {:?} (watchdog {RUN:?})", started.elapsed());
    let all = String::from_utf8(std::fs::read(&log).unwrap()).unwrap();
    let lines = all
        .strip_prefix("0123456789ABCDEFGHIJ")
        .expect("the text that was there");
    for who in ["one", "two"] {
        let found: Vec<&str> = lines
            .split_inclusive('\n')
            .filter(|l| l.starts_with(who))
            .collect();
        let sent: Vec<String> = (0..=40).map(|number| line(who, number)).collect();
        assert_eq!(found, sent, "{all}");
    }
    let sent = 2 * 41 * line("one", 0).len();
    assert_eq!(lines.len(), sent, "{all}");
}

/// APP-COREUTILS-ABSOLUTE-PATHS, AC-1. Promise class: normative compatibility vector, and for
/// `seek` and `append` the tool's own answer, a stated divergence.
///
/// MEASURED: `ken run` with a named pipe and with a device: the exit code, stderr without the
/// time, and what came out. CLAIMED: a file without offsets is written and read in order, and
/// a block that is larger than one read of the host is read whole from a device. THE GAP:
/// terminals and sockets, which take the same way.
#[test]
fn pipes_and_devices_have_names() {
    let copied = |records: &str, octets| {
        format!("{records} records in\n{records} records out\n{octets} bytes")
    };
    let refused = "dd: error writing 'p': Illegal seek\n0+1 records in\n0+0 records out\n0 bytes";
    let large = "1+0 records in\n1+0 records out\n1048577 bytes";
    for (args, code, errors, through) in [
        (
            &["if=f", "of=p", "bs=4"][..],
            0,
            copied("2+1", 10),
            &b"abcdefghij"[..],
        ),
        (
            &["if=f", "of=p", "conv=notrunc"],
            0,
            copied("0+1", 10),
            b"abcdefghij",
        ),
        // GNU reads from the pipe what it is to skip.
        (
            &["if=f", "of=p", "bs=4", "seek=1"],
            0,
            copied("2+1", 10),
            b"abcdefghij",
        ),
        // GNU writes.
        (
            &["if=f", "of=p", "oflag=append", "conv=notrunc"],
            1,
            refused.into(),
            b"",
        ),
        (
            &["if=/dev/zero", "of=t", "bs=1048577", "count=1"],
            0,
            large.into(),
            b"",
        ),
    ] {
        let dir = folder("/tmp");
        let pipe = dir.path().join("p");
        shell("mkfifo p", Some(dir.path()));
        // Without another end the tool would wait for one when it opens the pipe.
        let mut both_ends = File::options();
        let mut both_ends = both_ends.read(true).write(true).open(&pipe).unwrap();
        let ran = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("run")
            .arg(tool().canonicalize().unwrap())
            .arg("--")
            .args(args)
            .current_dir(dir.path())
            .env_remove("RUST_MIN_STACK")
            .stdin(Stdio::null())
            .output()
            .expect("run ken");
        let seen = String::from_utf8(ran.stderr).unwrap();
        assert!(seen.starts_with(&errors), "{args:?}: {seen}");
        assert_eq!(
            (ran.status.code(), &ran.stdout[..]),
            (Some(code), &b""[..]),
            "{args:?}"
        );
        // One octet more, so that nothing waits if the pipe is empty.
        both_ends.write_all(b".").unwrap();
        let mut text = [0; 100];
        let length = both_ends.read(&mut text).unwrap();
        assert_eq!(text[..length], [through, b"."].concat(), "{args:?}");
        if args[1] == "of=t" {
            assert_eq!(
                std::fs::read(dir.path().join("t")).unwrap(),
                vec![0; 1_048_577]
            );
        }
    }
}

/// AC-1. Promise class: durable invariant.
///
/// MEASURED: `ken run` itself, with a real pipe, a real clock, its exit code and an
/// environment. CLAIMED: a read takes what a pipe has at that moment, and the command
/// passes on arguments and environment. THE GAP: the time in the last line is only read as
/// a number.
#[test]
fn ken_run_copies_a_pipe() {
    let (dir, kept) = (folder("/tmp"), tempfile::tempdir_in("/tmp").unwrap());
    let started = Instant::now();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(tool().canonicalize().unwrap())
        .args(["--", "bs=4", "conv=ucase", "of=o"])
        .current_dir(dir.path())
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(File::create(kept.path().join("stderr")).unwrap())
        .spawn()
        .expect("spawn ken run");
    let mut input = child.stdin.take().unwrap();
    input.write_all(b"abcdef").unwrap();
    // The tool has read the pipe empty before the second text is there.
    while !is_read_empty(&input) {
        assert!(started.elapsed() < RUN, "the tool does not read");
        std::thread::sleep(Duration::from_millis(5));
    }
    input.write_all(b"gh").unwrap();
    drop(input);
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
    let errors = std::fs::read_to_string(kept.path().join("stderr")).unwrap();
    let lines: Vec<&str> = errors.lines().collect();
    assert_eq!(status.code(), Some(0), "{errors}");
    assert_eq!(std::fs::read(dir.path().join("o")).unwrap(), b"ABCDEFGH");
    assert_eq!(
        lines[..2],
        ["1+2 records in", "2+0 records out"],
        "{errors}"
    );
    let time = lines[2].strip_prefix("8 bytes copied, ").unwrap();
    let seconds: f64 = time.split_once(" s, ").unwrap().0.parse().unwrap();
    assert!(seconds > 0.0 && seconds < RUN.as_secs_f64(), "{errors}");
}
