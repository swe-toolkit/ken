//! APP-COREUTILS-RM: `examples/rm/rm.ken.md`, checked and run.
//!
//! The expected streams, exit codes and removals are what GNU coreutils 9.7
//! `rm` gave with `LC_ALL=C` for the same arguments and files, recorded as
//! constants. No test runs an `rm` program. `each_divergence_is_as_stated` pins
//! the tool's own answers and says what GNU does.
//!
//! Every row runs in `root`, beside a folder `out`. It
//! compares both folders before and after: each name's inode, kind and
//! contents. So every row also says that nothing outside the tree was lost. The
//! rows on links that may not be read run in `/proc` instead.
//!
//! A row test checks the tool once, forks, and runs the checked program in one
//! child for each row, on the real host, with the library function behind
//! `ken run`, as `cat_coreutils_mv.rs` does. The last tests go through `ken run`
//! itself.
//!
//! Some rows change the tree while the tool works. A seccomp filter holds the
//! child at the system call that the row names, and the test makes the change
//! before it lets the call go on. So no row depends on time. It uses no `ptrace`,
//! because CI runs the tests under `strace`, and a process has only one tracer.
#![cfg(target_os = "linux")]

#[path = "support/stated_root.rs"]
mod stated_root;

use std::collections::BTreeMap;
use std::fs::{File, Permissions};
use std::io::Write;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{symlink, FileExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ken_elaborator::modules::{discover_source_path, SourcePathKind};
use ken_elaborator::{ElabEnv, ElabResult};

use Output::{Full, Gone, Kept};
use Setup::{Dir, Fifo, Link, Mode};

// A whole `ken run` of this tool took 48 s on a busy shared machine, 13 s of it
// its own. The watchdog leaves room for a shared CI runner.
const RUN: Duration = Duration::from_secs(600);

// One row in a forked child, without the checking. An entry costs about 0.1 s,
// and a directory 0.25 s.
const ROW: Duration = Duration::from_secs(120);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these
// rows run on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

const HELP: &str = "Try 'rm --help' for more information.\n";

/// One thing that a row's folder has besides `FIXTURE`, made in order. A `Mode`
/// comes last, after the folder has been read.
#[derive(Clone, Copy)]
enum Setup {
    Dir(&'static str),
    /// A name and its contents.
    File(&'static str, &'static str),
    Mode(&'static str, u32),
    /// Where the link leads, and its name.
    Link(&'static str, &'static str),
    Fifo(&'static str),
}

/// What every row has, by names relative to `root`.
const FIXTURE: [Setup; 11] = [
    Dir("e"),
    Dir("d/sub"),
    Setup::File("f", "F"),
    Setup::File("g", "G"),
    Setup::File("d/a", "DA"),
    Setup::File("d/sub/b", "DSB"),
    Link("f", "l"),
    Link("d", "ld"),
    Link("none", "dl"),
    Dir("../out/sub"),
    Setup::File("../out/keep", "KEEP"),
];

/// Standard output: a file, `/dev/full`, which refuses every write, or a pipe
/// that nobody reads.
#[derive(Clone, Copy, PartialEq)]
enum Output {
    Kept,
    Full,
    Gone,
}

/// The directory that a row's `Change` is about.
const CHANGED: &str = "w/x";

/// What the tool is about to do with `CHANGED`.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Call {
    /// Look it up, by an open that only holds it. The tool does so once to see
    /// what it is, and again on its way to `Open`.
    LookUp,
    /// Open it, to read its entries. For `w/x/.` the host does so through the
    /// directory that it holds.
    Open,
    Read,
    Remove,
}

/// What another program puts in the place of `CHANGED`, which is empty.
#[derive(Clone, Copy)]
enum Change {
    Nothing,
    AFile,
    ALink,
    AFullDirectory,
}

impl Change {
    fn make(self, root: &Path) {
        std::fs::remove_dir(root.join(CHANGED)).unwrap();
        match self {
            Change::Nothing => {}
            Change::AFile => make(root, &Setup::File(CHANGED, "")),
            Change::ALink => make(root, &Link("../e", CHANGED)),
            Change::AFullDirectory => {
                make(root, &Dir(CHANGED));
                make(root, &Setup::File("w/x/new", ""));
            }
        }
    }
}

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rm/rm.ken.md")
}

/// One run, and what it must print, return and remove.
struct Row {
    args: Vec<String>,
    setup: Vec<Setup>,
    output: Output,
    terminal: bool,
    /// Where the row runs, if not in its own folder.
    at: Option<&'static str>,
    /// The value of `POSIXLY_CORRECT`, if it is set.
    posix: Option<&'static str>,
    /// What happens to `CHANGED` just before the tool's first such call, or its
    /// second `LookUp`.
    change: Option<(Call, Change)>,
    walks: bool,
    code: i32,
    stdout: String,
    stderr: String,
    removes: Vec<&'static str>,
}

/// A row that ends with exit code 0, prints nothing and removes nothing until
/// it is told otherwise.
fn row(args: &[&str]) -> Row {
    Row {
        args: args.iter().map(|arg| (*arg).to_owned()).collect(),
        setup: FIXTURE.to_vec(),
        output: Kept,
        terminal: false,
        at: None,
        posix: None,
        change: None,
        walks: false,
        code: 0,
        stdout: String::new(),
        stderr: String::new(),
        removes: Vec::new(),
    }
}

impl Row {
    fn given(mut self, more: &[Setup]) -> Row {
        self.setup.extend(more);
        self
    }

    fn into(mut self, output: Output) -> Row {
        self.output = output;
        self
    }

    /// Standard input is a terminal.
    fn at_a_terminal(mut self) -> Row {
        self.terminal = true;
        self
    }

    /// Runs in `/proc`, and removes nothing.
    fn in_proc(mut self) -> Row {
        self.at = Some("/proc");
        self
    }

    fn posix(mut self, value: &'static str) -> Row {
        self.posix = Some(value);
        self
    }

    /// Has the empty directory `CHANGED`, and `change` just before `call`.
    fn before(mut self, call: Call, change: Change) -> Row {
        self.setup.push(Dir(CHANGED));
        self.change = Some((call, change));
        self
    }

    /// These names go, each with everything below it. In a row with a `Change`,
    /// the names that go after it.
    fn removes(mut self, names: &[&'static str]) -> Row {
        self.removes = names.to_vec();
        self
    }

    fn prints(mut self, lines: &[&str]) -> Row {
        self.stdout = lines.iter().map(|line| format!("{line}\n")).collect();
        self
    }

    /// As `prints`, for a walk through a directory. Its entries come in the
    /// host's order, so the lines of each stream are compared as a set, and
    /// each directory has to come after what was in it.
    fn walks(mut self, lines: &[&str]) -> Row {
        self.walks = true;
        self.prints(lines)
    }

    /// Exit 1, with `rm: ` and each of these messages.
    fn fails(mut self, messages: &[&str]) -> Row {
        self.code = 1;
        self.stderr = messages
            .iter()
            .map(|text| format!("rm: {text}\n"))
            .collect();
        self
    }

    /// Exit 1, with `rm: `, this message and GNU's `Try` line.
    fn misused(mut self, message: &str) -> Row {
        self.code = 1;
        self.stderr = format!("rm: {message}\n{HELP}");
        self
    }
}

fn make(root: &Path, setup: &Setup) {
    match *setup {
        Dir(name) => std::fs::create_dir_all(root.join(name)),
        Setup::File(name, contents) => std::fs::write(root.join(name), contents),
        Mode(name, mode) => std::fs::set_permissions(root.join(name), Permissions::from_mode(mode)),
        Link(target, name) => symlink(target, root.join(name)),
        Fifo(name) => {
            let made = Command::new("mkfifo").arg(root.join(name)).status();
            assert!(made.unwrap().success(), "mkfifo");
            Ok(())
        }
    }
    .unwrap();
}

/// Every name below the folder, with its inode number and what it holds.
type Tree = BTreeMap<String, (u64, String)>;

/// Reads the folder, after giving itself the right to read each entry.
fn tree(root: &Path) -> Tree {
    let mut found = Tree::new();
    let mut pending = vec![root.to_owned()];
    while let Some(path) = pending.pop() {
        let metadata = std::fs::symlink_metadata(&path).unwrap();
        let grant = |bits: u32| {
            let mode = Permissions::from_mode(metadata.mode() | bits);
            std::fs::set_permissions(&path, mode).unwrap();
        };
        let kind = metadata.file_type();
        let held = if kind.is_dir() {
            grant(0o700);
            let entries = std::fs::read_dir(&path).unwrap();
            pending.extend(entries.map(|entry| entry.unwrap().path()));
            "a directory".to_owned()
        } else if kind.is_symlink() {
            format!("a link to {}", std::fs::read_link(&path).unwrap().display())
        } else if kind.is_file() {
            grant(0o600);
            format!("a file with {:?}", std::fs::read_to_string(&path).unwrap())
        } else {
            "a FIFO".to_owned()
        };
        let name = path.strip_prefix(root).unwrap().to_str().unwrap();
        if !name.is_empty() {
            found.insert(name.to_owned(), (metadata.ino(), held));
        }
    }
    found
}

/// The tree without these names of `root` and everything below them.
fn after_removal(mut tree: Tree, removed: &[&str]) -> Tree {
    for name in removed {
        let top = format!("root/{name}");
        let below = |entry: &str| {
            entry
                .strip_prefix(&top)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        };
        assert!(tree.contains_key(&top), "no {name} to remove");
        tree.retain(|entry, _| !below(entry));
    }
    tree
}

fn sorted_lines(text: &str) -> String {
    let mut lines: Vec<&str> = text.split_inclusive('\n').collect();
    lines.sort_unstable();
    lines.concat()
}

/// A line on something inside a directory that a line before it says is gone.
fn too_late(stdout: &str) -> Option<&str> {
    let mut gone: Vec<String> = Vec::new();
    for line in stdout.lines() {
        if gone.iter().any(|inside| line.contains(inside.as_str())) {
            return Some(line);
        }
        if let Some(name) = line.strip_prefix("removed directory '") {
            let name = name.trim_end_matches('\'').trim_end_matches('/');
            gone.push(format!("'{name}/"));
        }
    }
    None
}

/// The names that differ, with what each tree has there.
fn differences(seen: &Tree, expected: &Tree) -> String {
    let mut names: Vec<&String> = seen.keys().chain(expected.keys()).collect();
    names.sort();
    names.dedup();
    names.retain(|name| seen.get(*name) != expected.get(*name));
    let shown = |name: &&String| {
        let (seen, expected) = (seen.get(*name), expected.get(*name));
        format!("{name}: {seen:?}, expected {expected:?}")
    };
    names.iter().map(shown).collect::<Vec<_>>().join("\n  ")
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

/// Both ends of a new terminal, or of a new pipe.
fn pair(terminal: bool) -> std::io::Result<(OwnedFd, OwnedFd)> {
    let mut ends = [0; 2];
    // SAFETY: both calls write two descriptors to `ends`, and `openpty` takes
    // null for the name, the attributes and the size.
    let made = unsafe {
        if terminal {
            let (first, second) = (&mut ends[0] as *mut _, &mut ends[1] as *mut _);
            let none = std::ptr::null_mut();
            libc::openpty(first, second, none, none.cast(), none.cast())
        } else {
            libc::pipe(ends.as_mut_ptr())
        }
    };
    if made != 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: both descriptors are new and owned by nothing else.
    Ok(unsafe { (OwnedFd::from_raw_fd(ends[0]), OwnedFd::from_raw_fd(ends[1])) })
}

/// Runs `main` of the checked program for `row` in this forked child, whose
/// standard streams and working directory it replaces.
fn run_row(
    program: Program,
    row: &Row,
    root: &Path,
    out: &Path,
    test: OwnedFd,
) -> Result<i32, String> {
    let (env, results) = program;
    let text = |error: std::io::Error| error.to_string();
    let (_keyboard, screen) = pair(true).map_err(text)?;
    let stdin = if row.terminal {
        screen
    } else {
        File::open("/dev/null").map_err(text)?.into()
    };
    let stdout: OwnedFd = match row.output {
        Kept => File::create(out.join("stdout")).map_err(text)?.into(),
        Full => {
            let full = File::options().write(true).open("/dev/full");
            full.map_err(text)?.into()
        }
        // The reading end closes here.
        Gone => pair(false).map_err(text)?.1,
    };
    let stderr: OwnedFd = File::create(out.join("stderr")).map_err(text)?.into();
    for (file, stream) in [(&stdin, 0), (&stdout, 1), (&stderr, 2)] {
        // SAFETY: both descriptors are open, and this process is a forked
        // child whose standard streams nothing else uses.
        if unsafe { libc::dup2(file.as_raw_fd(), stream) } != stream {
            return Err(text(std::io::Error::last_os_error()));
        }
    }
    let root = row.at.map_or(root, Path::new);
    std::env::set_current_dir(root).map_err(text)?;
    let mut environment = vec![(b"LC_ALL".to_vec(), b"C".to_vec())];
    if let Some(value) = row.posix {
        environment.push((b"POSIXLY_CORRECT".to_vec(), value.into()));
    }
    let arguments: Vec<Vec<u8>> = row.args.iter().map(|arg| arg.clone().into()).collect();
    if row.change.is_some() {
        stop_at_calls(&test).map_err(text)?;
    }
    drop(test);
    let seen = ken_cli::run_elaborated_program_effect_observation(
        env,
        results,
        &arguments,
        &environment,
        root.as_os_str().as_bytes(),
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

/// Holds this process at each system call that `Call` may be about, until `test`,
/// which gets the listener of the filter, lets the call go on.
fn stop_at_calls(test: &OwnedFd) -> std::io::Result<()> {
    let step = |code: u32, k: u32, jt: u8| libc::sock_filter {
        code: code as u16,
        jt,
        jf: 0,
        k,
    };
    let equal = |call: libc::c_long, jt: u8| {
        step(libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K, call as u32, jt)
    };
    let load = libc::BPF_LD | libc::BPF_W | libc::BPF_ABS;
    let answer = libc::BPF_RET | libc::BPF_K;
    let mut filter = [
        step(load, std::mem::offset_of!(libc::seccomp_data, nr) as u32, 0),
        equal(libc::SYS_openat, 3),
        equal(libc::SYS_getdents64, 2),
        equal(libc::SYS_unlinkat, 1),
        step(answer, libc::SECCOMP_RET_ALLOW, 0),
        step(answer, libc::SECCOMP_RET_USER_NOTIF, 0),
    ];
    let program = libc::sock_fprog {
        len: filter.len() as u16,
        filter: filter.as_mut_ptr(),
    };
    let (none, one): (libc::c_ulong, libc::c_ulong) = (0, 1);
    // SAFETY: the kernel copies the filter, which outlives the call, and gives a
    // new descriptor, which nothing else owns.
    let listener = unsafe {
        if libc::prctl(libc::PR_SET_NO_NEW_PRIVS, one, none, none, none) != 0 {
            return Err(std::io::Error::last_os_error());
        }
        let listener = libc::syscall(
            libc::SYS_seccomp,
            libc::SECCOMP_SET_MODE_FILTER,
            libc::SECCOMP_FILTER_FLAG_NEW_LISTENER,
            &raw const program,
        );
        if listener < 0 {
            return Err(std::io::Error::last_os_error());
        }
        OwnedFd::from_raw_fd(listener as i32)
    };
    // This process keeps no copy. When the test has gone, a held call fails then,
    // and nothing waits for ever.
    pass_descriptor(test, Some(&listener)).map(drop)
}

/// Sends a descriptor over a socket, or takes one from it without waiting.
fn pass_descriptor(socket: &OwnedFd, sent: Option<&OwnedFd>) -> std::io::Result<Option<OwnedFd>> {
    const SIZE: u32 = std::mem::size_of::<libc::c_int>() as u32;
    let mut octet = [0u8];
    let mut part = libc::iovec {
        iov_base: octet.as_mut_ptr().cast(),
        iov_len: 1,
    };
    // Room for the one control message, aligned as its header must be.
    let mut control = [0u64; 8];
    // SAFETY: zeros are a valid `msghdr`. Its pointers are to live values of the
    // lengths given. The header that `CMSG_FIRSTHDR` finds lies in `control`, which
    // has room for a header and one descriptor. A descriptor received is new.
    unsafe {
        let mut message: libc::msghdr = std::mem::zeroed();
        message.msg_iov = &raw mut part;
        message.msg_iovlen = 1;
        message.msg_control = control.as_mut_ptr().cast();
        message.msg_controllen = libc::CMSG_SPACE(SIZE) as _;
        let Some(sent) = sent else {
            if libc::recvmsg(socket.as_raw_fd(), &raw mut message, libc::MSG_DONTWAIT) < 0 {
                let error = std::io::Error::last_os_error();
                let nothing_yet = error.kind() == std::io::ErrorKind::WouldBlock;
                return if nothing_yet { Ok(None) } else { Err(error) };
            }
            let header = libc::CMSG_FIRSTHDR(&raw const message);
            let received = !header.is_null() && (*header).cmsg_type == libc::SCM_RIGHTS;
            return Ok(received.then(|| {
                OwnedFd::from_raw_fd(libc::CMSG_DATA(header).cast::<i32>().read_unaligned())
            }));
        };
        let header = libc::CMSG_FIRSTHDR(&raw const message);
        (*header).cmsg_level = libc::SOL_SOCKET;
        (*header).cmsg_type = libc::SCM_RIGHTS;
        (*header).cmsg_len = libc::CMSG_LEN(SIZE) as _;
        let place = libc::CMSG_DATA(header).cast::<i32>();
        place.write_unaligned(sent.as_raw_fd());
        if libc::sendmsg(socket.as_raw_fd(), &raw const message, 0) < 0 {
            return Err(std::io::Error::last_os_error());
        }
    }
    Ok(None)
}

/// Which call on `CHANGED` the child is held at, if it is one.
fn held_call(child: libc::pid_t, held: &libc::seccomp_data) -> Option<Call> {
    let name = Path::new(CHANGED).file_name().unwrap();
    let path_is = |path: &[u8]| {
        let mut text = vec![0; path.len() + 1];
        let memory = File::open(format!("/proc/{child}/mem")).unwrap();
        let read = memory.read_exact_at(&mut text, held.args[1]);
        read.is_ok() && text.strip_suffix(b"\0") == Some(path)
    };
    let names_it = || path_is(name.as_bytes());
    let descriptor_is_it = || {
        let opened = format!("/proc/{child}/fd/{}", held.args[0] as libc::c_int);
        std::fs::read_link(opened).is_ok_and(|path| path.ends_with(CHANGED))
    };
    let flags = held.args[2] as libc::c_int;
    match libc::c_long::from(held.nr) {
        libc::SYS_openat => {
            if flags & libc::O_PATH != 0 {
                names_it().then_some(Call::LookUp)
            } else {
                (names_it() || path_is(b".") && descriptor_is_it()).then_some(Call::Open)
            }
        }
        libc::SYS_getdents64 => descriptor_is_it().then_some(Call::Read),
        _ => (flags & libc::AT_REMOVEDIR != 0 && names_it()).then_some(Call::Remove),
    }
}

/// Waits a moment for the child to be held at a call. Lets it go on then, after
/// `at_call` if the call is one on `CHANGED`.
fn go_on(child: libc::pid_t, listener: &OwnedFd, at_call: &mut impl FnMut(Call)) {
    const TAKE: libc::Ioctl = libc::_IOWR::<libc::seccomp_notif>(b'!' as u32, 0);
    const GIVE: libc::Ioctl = libc::_IOWR::<libc::seccomp_notif_resp>(b'!' as u32, 1);
    let mut ready = libc::pollfd {
        fd: listener.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: `ready` is one valid structure.
    if unsafe { libc::poll(&raw mut ready, 1, 5) } < 1 || ready.revents & libc::POLLIN == 0 {
        return;
    }
    // SAFETY: both structures are plain data, for which zeros are valid, and the
    // requests carry their sizes.
    unsafe {
        let mut held: libc::seccomp_notif = std::mem::zeroed();
        if libc::ioctl(listener.as_raw_fd(), TAKE, &raw mut held) != 0 {
            // The child was killed meanwhile.
            return;
        }
        if let Some(call) = held_call(child, &held.data) {
            at_call(call);
        }
        let mut answer: libc::seccomp_notif_resp = std::mem::zeroed();
        answer.id = held.id;
        answer.flags = libc::SECCOMP_USER_NOTIF_FLAG_CONTINUE as u32;
        let gone = libc::ioctl(listener.as_raw_fd(), GIVE, &raw mut answer) != 0;
        let error = std::io::Error::last_os_error();
        assert!(
            !gone || error.raw_os_error() == Some(libc::ENOENT),
            "{error}"
        );
    }
}

/// Checks the tool once, runs every row in its own child process, and fails
/// with all the rows that differ.
fn check_rows(name: &'static str, rows: Vec<Row>) {
    let worker = std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || differing_rows(name, &rows))
        .unwrap();
    let failures = worker.join().expect("the row runner finished");
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

fn differing_rows(name: &str, rows: &[Row]) -> Vec<String> {
    let started = Instant::now();
    let program = checked_tool();
    eprintln!("{name}: checked: {:?}", started.elapsed());
    let mut failures = Vec::new();
    let mut longest = Duration::ZERO;
    for row in rows {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let out = tempfile::tempdir_in("/tmp").unwrap();
        let (modes, others): (Vec<Setup>, Vec<Setup>) = row
            .setup
            .iter()
            .partition(|setup| matches!(setup, Mode(..)));
        let root = dir.path().join("root");
        std::fs::create_dir(&root).unwrap();
        others.iter().for_each(|setup| make(&root, setup));
        let after = |removed: &[&str]| after_removal(tree(dir.path()), removed);
        // A row with a `Change` has its own answer as soon as that is made.
        let mut expected_tree = after(match row.change {
            Some(_) => &[],
            None => &row.removes,
        });
        let mut to_come = row.change;
        let mut looked = false;
        modes.iter().for_each(|setup| make(&root, setup));
        let begun = Instant::now();
        // The child writes through its copy of this process's standard
        // streams. Holding both locks across the fork, with nothing buffered,
        // means that no other thread holds one in the child, which has only
        // this thread and may take them again.
        let mut stdout = std::io::stdout().lock();
        let stderr = std::io::stderr().lock();
        stdout.flush().unwrap();
        // SAFETY: the child runs only the interpreter, which starts no thread
        // and takes no lock of the harness's but the two held here. It leaves
        // through `_exit`, so it never returns into the harness. glibc keeps
        // the allocator usable in a forked child.
        let (here, there) = std::os::unix::net::UnixDatagram::pair().unwrap();
        let child = unsafe { libc::fork() };
        assert!(child >= 0, "fork: {}", std::io::Error::last_os_error());
        if child == 0 {
            let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                run_row(program, row, &root, out.path(), there.into())
            }));
            let (name, text) = match ran {
                Ok(Ok(code)) => ("code", code.to_string()),
                Ok(Err(error)) => ("error", error),
                Err(_) => ("error", "panic".to_owned()),
            };
            let _ = std::fs::write(out.path().join(name), text);
            // SAFETY: `_exit` ends the child at once, without unwinding.
            unsafe { libc::_exit(0) };
        }
        drop((stdout, stderr));
        let ended = wait_for(child, &here.into(), |call| {
            if call == Call::LookUp && !std::mem::replace(&mut looked, true) {
                return;
            }
            if let Some((_, change)) = to_come.take_if(|(before, _)| *before == call) {
                change.make(&root);
                expected_tree = after(&row.removes);
            }
        });
        longest = longest.max(begun.elapsed());
        // Read first, so that the folder can be removed whatever the row left.
        let seen_tree = tree(dir.path());
        let read = |name: &str| {
            std::fs::read(out.path().join(name))
                .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                .unwrap_or_default()
        };
        let args = &row.args;
        if ended != Some(0) || !read("error").is_empty() {
            failures.push(format!("{args:?}: {ended:?}: {}", read("error")));
            continue;
        }
        if let Some((call, _)) = to_come {
            failures.push(format!("{args:?}: no {call:?} of {CHANGED}"));
        }
        let expected = (row.code.to_string(), row.stdout.clone(), row.stderr.clone());
        let (mut stdout, mut stderr) = (read("stdout"), read("stderr"));
        let expected = if row.walks {
            if let Some(line) = too_late(&stdout) {
                failures.push(format!("{args:?}\n  {line:?} comes after its directory"));
            }
            (stdout, stderr) = (sorted_lines(&stdout), sorted_lines(&stderr));
            (
                expected.0,
                sorted_lines(&expected.1),
                sorted_lines(&expected.2),
            )
        } else {
            expected
        };
        let seen = (read("code"), stdout, stderr);
        if seen != expected {
            failures.push(format!(
                "{args:?}\n  gave     {seen:?}\n  expected {expected:?}"
            ));
        }
        if seen_tree != expected_tree {
            let differences = differences(&seen_tree, &expected_tree);
            failures.push(format!("{args:?}\n  {differences}"));
        }
    }
    eprintln!(
        "{name}: {} rows: {:?}, the longest {longest:?} (watchdog {ROW:?})",
        rows.len(),
        started.elapsed()
    );
    failures
}

/// The child's exit code, or None if it was killed, by this watchdog or
/// otherwise. A child that called `stop_at_calls`, with the other end of `socket`,
/// stands still during `at_call`.
fn wait_for(child: libc::pid_t, socket: &OwnedFd, mut at_call: impl FnMut(Call)) -> Option<i32> {
    let started = Instant::now();
    let mut listener = None;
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
        match &listener {
            Some(listener) => go_on(child, listener, &mut at_call),
            None => {
                listener = pass_descriptor(socket, None).unwrap();
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }
}

/// AC-1. Promise class: normative compatibility vector (GNU's messages, exit
/// codes and what is left for operands that are files, links or missing).
#[test]
fn files_and_links_match_gnu() {
    let no_file = "cannot remove 'no': No such file or directory";
    let no_f = "cannot remove 'f': No such file or directory";
    check_rows(
        "files",
        vec![
            row(&["f"]).removes(&["f"]),
            row(&["f", "no", "g"])
                .removes(&["f", "g"])
                .fails(&[no_file]),
            row(&["f", "f"]).removes(&["f"]).fails(&[no_f]),
            row(&["-v", "f", "l", "dl"])
                .removes(&["f", "l", "dl"])
                .prints(&["removed 'f'", "removed 'l'", "removed 'dl'"]),
            row(&["-v", "p"])
                .given(&[Fifo("p")])
                .removes(&["p"])
                .prints(&["removed 'p'"]),
            row(&["f"]).given(&[Mode("f", 0o444)]).removes(&["f"]),
            row(&["f/"]).fails(&["cannot remove 'f/': Not a directory"]),
            row(&["f//"]).fails(&["cannot remove 'f/': Not a directory"]),
            row(&["f/x"]).fails(&["cannot remove 'f/x': Not a directory"]),
            row(&["-r", "f/x"]).fails(&["cannot remove 'f/x': Not a directory"]),
            row(&["l/"]).fails(&["cannot remove 'l/': Not a directory"]),
            row(&["-r", "dl/"]).fails(&["cannot remove 'dl/': Not a directory"]),
            row(&["no//"]).fails(&["cannot remove 'no/': No such file or directory"]),
            row(&["no/x"]).fails(&["cannot remove 'no/x': No such file or directory"]),
            row(&[""]).fails(&["cannot remove '': No such file or directory"]),
            row(&["-r", ""]).fails(&["cannot remove '': No such file or directory"]),
            row(&["-d", ""]).fails(&["cannot remove '': No such file or directory"]),
            row(&["-rf", ""]),
            row(&["-f", ""]),
            row(&["-f", "no", "f/x"]),
            row(&["-f", "no/x", "f/"]),
            row(&["-vf", "f", "no"])
                .removes(&["f"])
                .prints(&["removed 'f'"]),
            row(&["-f", "d/a"])
                .given(&[Mode("d", 0o000)])
                .fails(&["cannot remove 'd/a': Permission denied"]),
            row(&["d/a"])
                .given(&[Mode("d", 0o555)])
                .fails(&["cannot remove 'd/a': Permission denied"]),
            row(&["f", "e"]).given(&[Mode(".", 0o555)]).fails(&[
                "cannot remove 'f': Permission denied",
                "cannot remove 'e': Is a directory",
            ]),
        ],
    );
}

/// RT-FS-LINK-READ-REFUSAL-LOST. Promise class: normative compatibility vector.
///
/// MEASURED: what the tool says and returns for a name behind a link that the
/// user may not read, for a missing one, and for one below a file. CLAIMED:
/// `-f` keeps quiet only about what is not there, and never about a refusal.
/// THE GAP: the native lane is in `rt_fs_follow_within_scope`.
///
/// NEEDS: an ordinary user, and a process 1 that belongs to another user. A
/// host without that fails here and does not pass.
#[test]
fn a_link_that_may_not_be_read_matches_gnu() {
    for link in ["/proc/1/cwd", "/proc/1/exe"] {
        let read = std::fs::read_link(link).map_err(|error| error.kind());
        assert_eq!(
            read,
            Err(std::io::ErrorKind::PermissionDenied),
            "this row needs an ordinary user who may not read {link}"
        );
    }
    // No system has these names, so no fault here can remove anything.
    let refused = "cannot remove '1/cwd/ken-row-names-nothing': Permission denied";
    check_rows(
        "refused links",
        vec![
            row(&["-f", "1/cwd/ken-row-names-nothing"])
                .in_proc()
                .fails(&[refused]),
            row(&["1/cwd/ken-row-names-nothing"])
                .in_proc()
                .fails(&[refused]),
            row(&["-f", "1/exe/ken-row-names-nothing"])
                .in_proc()
                .fails(&["cannot remove '1/exe/ken-row-names-nothing': Permission denied"]),
            row(&[
                "-f",
                "ken-row-names-nothing",
                "version/ken-row-names-nothing",
            ])
            .in_proc(),
        ],
    );
}

/// AC-1. Promise class: normative compatibility vector (which directories GNU
/// removes under which option, and how it names them).
#[test]
fn directories_match_gnu() {
    let not_empty = "cannot remove 'd': Directory not empty";
    let walked = [
        "removed 'd/a'",
        "removed 'd/sub/b'",
        "removed directory 'd/sub'",
    ];
    let with = |last: &'static str| [&walked[..], &[last]].concat();
    check_rows(
        "directories",
        vec![
            row(&["e"]).fails(&["cannot remove 'e': Is a directory"]),
            row(&["e//"]).fails(&["cannot remove 'e/': Is a directory"]),
            row(&["d"])
                .given(&[Mode("d", 0o000)])
                .fails(&["cannot remove 'd': Is a directory"]),
            row(&["-d", "e", "d"]).removes(&["e"]).fails(&[not_empty]),
            row(&["-dv", "e"])
                .removes(&["e"])
                .prints(&["removed directory 'e'"]),
            row(&["-dv", "e//"])
                .removes(&["e"])
                .prints(&["removed directory 'e/'"]),
            row(&["-dv", "f", "l"])
                .removes(&["f", "l"])
                .prints(&["removed 'f'", "removed 'l'"]),
            row(&["-r", "d"]).removes(&["d"]),
            row(&["-R", "d"]).removes(&["d"]),
            row(&["-rv", "d", "f"])
                .removes(&["d", "f"])
                .walks(&[&with("removed directory 'd'")[..], &["removed 'f'"]].concat()),
            row(&["-rv", "d//"])
                .removes(&["d"])
                .walks(&with("removed directory 'd/'")),
            row(&["-rdv", "d", "d"])
                .removes(&["d"])
                .walks(&with("removed directory 'd'"))
                .fails(&["cannot remove 'd': No such file or directory"]),
            row(&["-rv", "./d//sub"])
                .removes(&["d/sub"])
                .walks(&["removed './d//sub/b'", "removed directory './d//sub'"]),
            row(&["-r", "d/a", "d", "e", "f", "l"]).removes(&["d", "e", "f", "l"]),
            row(&["f", "-r", "d"]).removes(&["f", "d"]),
            row(&["-rf", "d", "no", "f"]).removes(&["d", "f"]),
            row(&["-rv", "..."])
                .given(&[Dir(".../.h"), Setup::File(".../.h/-f", "x")])
                .removes(&["..."])
                .walks(&[
                    "removed '.../.h/-f'",
                    "removed directory '.../.h'",
                    "removed directory '...'",
                ]),
        ],
    );
}

/// AC-1. Promise class: normative compatibility vector (GNU never removes a
/// directory by a name that ends in `.` or `..`).
#[test]
fn dot_operands_match_gnu() {
    let mut rows = vec![
        row(&["."]).fails(&["cannot remove '.': Is a directory"]),
        row(&["-r", "."]).fails(&["refusing to remove '.' or '..' directory: skipping '.'"]),
        row(&["-f", "./"]).fails(&["cannot remove './': Is a directory"]),
        row(&[".."]).fails(&["cannot remove '..': Is a directory"]),
        row(&["d/.."]).fails(&["cannot remove 'd/..': Is a directory"]),
        row(&["-d", "."]).fails(&["cannot remove '.': Directory not empty"]),
        row(&["-d", ".."]).fails(&["cannot remove '..': Directory not empty"]),
        row(&["-d", "d/."]).fails(&["cannot remove 'd/.': Directory not empty"]),
        row(&["-d", "e/."]).fails(&["refusing to remove '.' or '..' directory: skipping 'e/.'"]),
        row(&["-r", "no/."]).fails(&["cannot remove 'no/.': No such file or directory"]),
        row(&["-r", "no/.."]).fails(&["cannot remove 'no/..': No such file or directory"]),
        row(&["-r", "f/."]).fails(&["cannot remove 'f/.': Not a directory"]),
        row(&["-r", "f/.."]).fails(&["cannot remove 'f/..': Not a directory"]),
        row(&["-r", "d/..", "e"])
            .removes(&["e"])
            .fails(&["refusing to remove '.' or '..' directory: skipping 'd/..'"]),
    ];
    // The name goes through `d`, which may not be searched here.
    for (option, mode) in [
        ("-r", 0o000),
        ("-rf", 0o000),
        ("-v", 0o000),
        ("-r", 0o444),
        ("-d", 0o444),
    ] {
        rows.push(
            row(&[option, "d/."])
                .given(&[Mode("d", mode)])
                .fails(&["cannot remove 'd/.': Permission denied"]),
        );
    }
    // `d/..` too, although it names the folder that holds `d`.
    for (option, name, mode) in [
        ("-rf", "d/..", 0o000),
        ("-v", "d/..", 0o000),
        ("-v", "d/..", 0o444),
    ] {
        rows.push(
            row(&[option, name])
                .given(&[Mode("d", mode)])
                .fails(&[&format!("cannot remove '{name}': Permission denied")]),
        );
    }
    let skipping =
        |name: &str| format!("refusing to remove '.' or '..' directory: skipping '{name}'");
    rows.push(
        row(&["-d", "d/."])
            .given(&[Mode("d", 0o111)])
            .fails(&[&skipping("d/.")]),
    );
    for name in [
        ".",
        "./",
        "..",
        "../",
        "d/.",
        "d/./",
        "d/sub/..",
        "e/.",
        "ld/.",
        "ld/..",
        "../out/..",
    ] {
        rows.push(row(&["-rf", name]).fails(&[&skipping(name)]));
    }
    check_rows("dots", rows);
}

/// APP-COREUTILS-ABSOLUTE-PATHS. Promise class: normative compatibility vector (what GNU
/// removes where a link or a `..` is on the way to an operand).
///
/// MEASURED: both streams, the exit code, and every entry in `root` and `out`. CLAIMED: the
/// link on the way is followed, and the entry itself never is. THE GAP: a link that is put
/// there after the tool has looked is refused by the host, which no row plays.
#[test]
fn ways_to_operands_match_gnu() {
    let far = [
        Link("../out", "away"),
        Link("../out/keep", "awayf"),
        Link("loop", "loop"),
    ];
    let of = |args: &[&str]| row(args).given(&far);
    let no = |name: &str, why: &str| format!("cannot remove '{name}': {why}");
    check_rows(
        "ways",
        vec![
            of(&["-v", "ld/a"])
                .removes(&["d/a"])
                .prints(&["removed 'ld/a'"]),
            of(&["-r", "ld/sub"]).removes(&["d/sub"]),
            of(&["-v", "d/../f"])
                .removes(&["f"])
                .prints(&["removed 'd/../f'"]),
            of(&["-r", "ld/sub/../../e"]).removes(&["e"]),
            of(&["-rv", "../root/e"])
                .removes(&["e"])
                .prints(&["removed directory '../root/e'"]),
            of(&["-r", "away"]).removes(&["away"]),
            of(&["awayf", "away/../root/g"]).removes(&["awayf", "g"]),
            of(&["ld/no"]).fails(&[&no("ld/no", "No such file or directory")]),
            of(&["-f", "ld/no", "dl/x", "l/x"]),
            of(&["dl/x"]).fails(&[&no("dl/x", "No such file or directory")]),
            of(&["l/x"]).fails(&[&no("l/x", "Not a directory")]),
            of(&["-f", "loop/x"]).fails(&[&no("loop/x", "Too many levels of symbolic links")]),
            of(&["-r", "loop/.."]).fails(&[&no("loop/..", "Too many levels of symbolic links")]),
            of(&["ld/sub"]).fails(&[&no("ld/sub", "Is a directory")]),
            of(&["-d", "ld/sub"]).fails(&[&no("ld/sub", "Directory not empty")]),
        ],
    );
}

/// AC-1. Promise class: normative compatibility vector (GNU's option errors, and
/// its advice about a file whose name looks like one).
#[test]
fn options_match_gnu() {
    let advice = |option: &str, shown: &str, quoted: &str| {
        format!("{option}\nTry 'rm ./{shown}' to remove the file {quoted}.")
    };
    let invalid = |letter: char| format!("invalid option -- '{letter}'");
    let x = advice(&invalid('x'), "-x", "'-x'");
    check_rows(
        "options",
        vec![
            row(&[]).misused("missing operand"),
            row(&["-v", "--"]).misused("missing operand"),
            row(&["-f"]),
            row(&["-f", "--"]),
            row(&["-x", "f"]).misused(&invalid('x')),
            row(&["f", "-rfz"]).misused(&invalid('z')),
            row(&["f", "--x=1"]).misused("unrecognized option '--x=1'"),
            row(&["--", "-f"]).fails(&["cannot remove '-f': No such file or directory"]),
            row(&["-"]).fails(&["cannot remove '-': No such file or directory"]),
            row(&["-v", "--", "f", "-v"])
                .removes(&["f"])
                .prints(&["removed 'f'"])
                .fails(&["cannot remove '-v': No such file or directory"]),
            row(&["--", "-v"])
                .given(&[Setup::File("-v", ""), Setup::File("--", "")])
                .removes(&["-v"]),
            row(&["f", "-x"])
                .given(&[Setup::File("-x", "")])
                .misused(&x),
            row(&["-x"]).given(&[Link("none", "-x")]).misused(&x),
            row(&["-rx", "-x"]).given(&[Dir("-x")]).misused(&x),
            row(&["-f", "-x"])
                .given(&[Setup::File("-f", ""), Setup::File("-x", "")])
                .misused(&advice(&invalid('x'), "-f", "'-f'")),
            row(&["-x", "--", "-y"])
                .given(&[Setup::File("-y", "")])
                .misused(&advice(&invalid('x'), "-y", "'-y'")),
            row(&["-x", "--"])
                .given(&[Setup::File("--", "")])
                .misused(&advice(&invalid('x'), "--", "'--'")),
            row(&["-x", "-"])
                .given(&[Setup::File("-", "")])
                .misused(&invalid('x')),
            row(&["--bad"])
                .given(&[Setup::File("--bad", "")])
                .misused(&advice("unrecognized option '--bad'", "--bad", "'--bad'")),
            row(&["-z", "-a b"])
                .given(&[Setup::File("-a b", "")])
                .misused(&advice(&invalid('z'), "'-a b'", "'-a b'")),
            row(&["--recursive", "d"]).removes(&["d"]),
            row(&["--r", "-v", "e"]).removes(&["e"]).prints(&["removed directory 'e'"]),
            row(&["--force", "no"]),
            row(&["--f"]),
            row(&["--dir", "e"]).removes(&["e"]),
            row(&["--verb", "--", "f"]).removes(&["f"]).prints(&["removed 'f'"]),
            row(&["f", "--rec", "d"]).removes(&["f", "d"]),
            row(&["--v", "f"]).misused("option '--v' is ambiguous; possibilities: '--verbose' '--version'"),
            row(&["--=x", "f"]).misused("option '--=x' is ambiguous; possibilities: '--force' '--interactive' '--one-file-system' '--no-preserve-root' '--preserve-root' '---presume-input-tty' '--recursive' '--dir' '--verbose' '--help' '--version'"),
            row(&["--rec=1", "f"]).misused("option '--recursive' doesn't allow an argument"),
            row(&["--force=1", "f"])
                .given(&[Setup::File("--force=1", "")])
                .misused(&advice("option '--force' doesn't allow an argument", "'--force=1'", "'--force=1'")),
        ],
    );
}

/// Promise class: normative compatibility vector (how GNU quotes a name).
#[test]
fn quoted_names_match_gnu() {
    check_rows(
        "names",
        vec![
            row(&["it's"]).fails(&["cannot remove \"it's\": No such file or directory"]),
            row(&["-v", "it's", "a b"])
                .given(&[Setup::File("it's", ""), Setup::File("a b", "")])
                .removes(&["it's", "a b"])
                .prints(&["removed \"it's\"", "removed 'a b'"]),
            row(&["-rv", "e"])
                .given(&[
                    Setup::File("e/n\nl", ""),
                    Setup::File("e/it's*", ""),
                    Setup::File("e/ s", ""),
                ])
                .removes(&["e"])
                .walks(&[
                    "removed 'e/n'$'\\n''l'",
                    "removed 'e/it'\\''s*'",
                    "removed 'e/ s'",
                    "removed directory 'e'",
                ]),
        ],
    );
}

/// AC-2. Promise class: durable invariant. No link is followed, as an operand
/// or inside a tree, so what it leads to stays whole; every row compares `out`.
#[test]
fn nothing_behind_a_link_is_removed() {
    let links = [
        Link("../../out", "d/lo"),
        Link("../../out/keep", "d/lk"),
        Link("../e", "d/up"),
        Link("../../../out/sub", "d/sub/deep"),
        Link("../out", "lo"),
        Link("../out/keep", "lk"),
    ];
    check_rows(
        "links",
        vec![
            row(&["-rv", "d"]).given(&links).removes(&["d"]).walks(&[
                "removed 'd/a'",
                "removed 'd/lo'",
                "removed 'd/lk'",
                "removed 'd/up'",
                "removed 'd/sub/b'",
                "removed 'd/sub/deep'",
                "removed directory 'd/sub'",
                "removed directory 'd'",
            ]),
            row(&["-rv", "lo", "lk", "ld", "dl"])
                .given(&links)
                .removes(&["lo", "lk", "ld", "dl"])
                .prints(&[
                    "removed 'lo'",
                    "removed 'lk'",
                    "removed 'ld'",
                    "removed 'dl'",
                ]),
            row(&["ld"]).removes(&["ld"]),
            row(&["-r", "ld"]).removes(&["ld"]),
        ],
    );
}

/// AC-3. Promise class: normative compatibility vector (what GNU reports and
/// leaves when an entry of a tree cannot be removed).
#[test]
fn a_tree_that_cannot_all_go_matches_gnu() {
    let read_only = [Mode("d", 0o555)];
    let kept = [
        "cannot remove 'd/a': Permission denied",
        "cannot remove 'd/sub': Permission denied",
    ];
    let unread = "cannot remove 'd': Permission denied";
    check_rows(
        "failures",
        vec![
            row(&["-r", "d"])
                .given(&read_only)
                .removes(&["d/sub/b"])
                .walks(&[])
                .fails(&kept),
            row(&["-r", "d", "f"])
                .given(&read_only)
                .removes(&["d/sub/b", "f"])
                .walks(&[])
                .fails(&kept),
            row(&["-rf", "d"])
                .given(&read_only)
                .removes(&["d/sub/b"])
                .walks(&[])
                .fails(&kept),
            row(&["-rv", "d"])
                .given(&[
                    Dir("d/z/y"),
                    Setup::File("d/z/y/w", ""),
                    Setup::File("d/z/k", ""),
                    Mode("d/z/y", 0o555),
                ])
                .removes(&["d/a", "d/sub", "d/z/k"])
                .walks(&[
                    "removed 'd/a'",
                    "removed 'd/sub/b'",
                    "removed directory 'd/sub'",
                    "removed 'd/z/k'",
                ])
                .fails(&["cannot remove 'd/z/y/w': Permission denied"]),
            row(&["-rv", "d"])
                .given(&[Mode("d/sub", 0o000)])
                .removes(&["d/a"])
                .walks(&["removed 'd/a'"])
                .fails(&["cannot remove 'd/sub': Permission denied"]),
            row(&["-r", "d"])
                .given(&[Mode("d", 0o000)])
                .fails(&[unread]),
            row(&["-d", "d"])
                .given(&[Mode("d", 0o000)])
                .fails(&[unread]),
            row(&["-r", "d"])
                .given(&[Mode("d", 0o444)])
                .walks(&[])
                .fails(&kept),
            row(&["-rv", "e"])
                .given(&[Mode("e", 0o000)])
                .removes(&["e"])
                .prints(&["removed directory 'e'"]),
            row(&["-rd", "e"])
                .given(&[Mode("e", 0o000), Mode(".", 0o555)])
                .fails(&["cannot remove 'e': Permission denied"]),
            row(&["-d", "e", "d"]).given(&[Mode(".", 0o555)]).fails(&[
                "cannot remove 'e': Permission denied",
                "cannot remove 'd': Directory not empty",
            ]),
            row(&["-r", "e", "d"])
                .given(&[Mode(".", 0o555)])
                .removes(&["d/a", "d/sub"])
                .fails(&["cannot remove 'e': Permission denied", unread]),
        ],
    );
}

/// AC-1. Promise class: normative compatibility vector (what GNU says and leaves
/// when another program takes a directory away, or puts something in its place).
///
/// MEASURED: the tool's answers when the change comes after it has looked at the
/// directory: just before it looks it up again, opens it, reads it or removes
/// it. CLAIMED: `-f` keeps quiet about a directory that has gone, and never about
/// one that is there. THE GAP: a change at any other moment.
#[test]
fn a_directory_that_changes_meanwhile_matches_gnu() {
    use Change::{AFile, AFullDirectory, ALink, Nothing};
    let unreadable = [Mode(CHANGED, 0o000)];
    let missing = "cannot remove 'w/x': No such file or directory";
    let no_directory = "cannot remove 'w/x': Not a directory";
    let refilled = "cannot remove 'w/x': Directory not empty";
    let kept = "cannot remove 'w': Directory not empty";
    let unread = "cannot remove 'w/x': Permission denied";
    let dot = "refusing to remove '.' or '..' directory: skipping 'w/x/.'";
    let mut rows = vec![
        row(&["-rfv", "w/x", "e"])
            .before(Call::Open, Nothing)
            .removes(&["e"])
            .prints(&["removed directory 'e'"]),
        row(&["-d", "w/x"])
            .before(Call::Open, Nothing)
            .fails(&[missing]),
        row(&["-df", "w/x"]).before(Call::Open, Nothing),
        // Under `-f` GNU says nothing about the file that it leaves here.
        row(&["-rf", "w/x"]).before(Call::Open, AFile),
        // The directory may not be read, and goes before it can be removed.
        row(&["-rv", "w"])
            .before(Call::Remove, Nothing)
            .given(&unreadable)
            .fails(&[missing]),
        row(&["-rfv", "w"])
            .before(Call::Remove, Nothing)
            .given(&unreadable)
            .removes(&["w"])
            .prints(&["removed directory 'w'"]),
        row(&["-rv", "w"])
            .before(Call::Remove, AFile)
            .given(&unreadable)
            .fails(&[unread]),
        row(&["-rfv", "w"])
            .before(Call::Remove, AFile)
            .given(&unreadable)
            .fails(&[kept]),
        // Nothing changes, and `-f` does not hide what may not be read.
        row(&["-rfv", "w"])
            .given(&[Dir(CHANGED), Setup::File("w/x/y", "")])
            .given(&unreadable)
            .fails(&[unread]),
        row(&["-d", "w/x/."])
            .before(Call::Open, Nothing)
            .fails(&[dot]),
        row(&["-df", "w/x/."])
            .before(Call::Open, AFile)
            .fails(&[dot]),
    ];
    for call in [Call::LookUp, Call::Open, Call::Read, Call::Remove] {
        rows.push(row(&["-rv", "w"]).before(call, Nothing).fails(&[missing]));
        rows.push(
            row(&["-rfv", "w"])
                .before(call, Nothing)
                .removes(&["w"])
                .prints(&["removed directory 'w'"]),
        );
    }
    for (call, change) in [
        (Call::LookUp, AFile),
        (Call::LookUp, ALink),
        (Call::Open, AFile),
        (Call::Open, ALink),
    ] {
        let before = |options: &str| row(&[options, "w"]).before(call, change);
        rows.push(before("-rv").fails(&[no_directory]));
        rows.push(before("-rfv").fails(&[kept]));
    }
    for options in ["-rv", "-rfv"] {
        let changed = row(&[options, "w"]).before(Call::Read, AFullDirectory);
        rows.push(changed.fails(&[refilled]));
    }
    check_rows("changes", rows);
}

/// AC-3. Promise class: normative compatibility vector (with `POSIXLY_CORRECT`,
/// even empty, GNU takes every argument after the first operand as an operand).
#[test]
fn the_first_operand_ends_the_options_as_in_gnu() {
    let is_directory = "cannot remove 'd': Is a directory";
    let no = |name: &str| format!("cannot remove '{name}': No such file or directory");
    let mut rows = vec![
        row(&["d", "--", "-r"]).fails(&[is_directory, &no("-r")]),
        row(&["-r", "f", "-x", "e"])
            .posix("")
            .removes(&["f", "e"])
            .fails(&[&no("-x")]),
        row(&["f", "-r"])
            .posix("")
            .given(&[Setup::File("-r", "")])
            .removes(&["f", "-r"]),
        // The advice still looks at every argument.
        row(&["-x", "f", "-y"])
            .posix("")
            .given(&[Setup::File("-y", "")])
            .misused("invalid option -- 'x'\nTry 'rm ./-y' to remove the file '-y'."),
    ];
    for value in ["", "1"] {
        rows.push(
            row(&["d", "-r"])
                .posix(value)
                .fails(&[is_directory, &no("-r")]),
        );
        rows.push(row(&["-r", "d"]).posix(value).removes(&["d"]));
        rows.push(row(&["d", "--", "-r"]).posix(value).fails(&[
            is_directory,
            &no("--"),
            &no("-r"),
        ]));
    }
    check_rows("the first operand", rows);
}

/// Promise class: normative compatibility vector (GNU removes everything, and
/// knows why a write failed only if no message followed the last lost line).
#[test]
fn a_lost_line_is_reported_as_gnu_does() {
    let no_file = "cannot remove 'no': No such file or directory";
    let why = "write error: No space left on device";
    check_rows(
        "lost lines",
        vec![
            row(&["-v", "f"]).into(Full).removes(&["f"]).fails(&[why]),
            row(&["-rv", "d", "f"])
                .into(Full)
                .removes(&["d", "f"])
                .fails(&[why]),
            row(&["-v", "no", "f"])
                .into(Full)
                .removes(&["f"])
                .fails(&[no_file, why]),
            row(&["-v", "f", "no"])
                .into(Full)
                .removes(&["f"])
                .fails(&[no_file, "write error"]),
            row(&["-v", "f", "no", "g"])
                .into(Full)
                .removes(&["f", "g"])
                .fails(&[no_file, why]),
            row(&["-vf", "f", "no"])
                .into(Full)
                .removes(&["f"])
                .fails(&[why]),
            row(&["-v"]).into(Full).misused("missing operand"),
        ],
    );
}

/// The accepted divergences. Promise class: normative compatibility vector for
/// the tool's own answers. The comments say what GNU does.
#[test]
fn each_divergence_is_as_stated() {
    let mut rows = vec![
        // GNU empties `d` before it reports this. Under -f it reports nothing.
        row(&["-r", "ld/"]).fails(&["cannot remove 'ld/': Not a directory"]),
        row(&["-rf", "ld//"]).fails(&["cannot remove 'ld/': Not a directory"]),
        // GNU removes nothing here, and says `Is a directory` for the first,
        // `Directory not empty` for the second, and nothing for the third.
        row(&["-f", "ld/"]).fails(&["cannot remove 'ld/': Not a directory"]),
        row(&["-d", "ld/"]).fails(&["cannot remove 'ld/': Not a directory"]),
        row(&["-f", "l/"]).fails(&["cannot remove 'l/': Not a directory"]),
        // GNU asks first: `rm: remove write-protected regular file 'f'?`.
        row(&["-v", "f"])
            .given(&[Mode("f", 0o444)])
            .at_a_terminal()
            .removes(&["f"])
            .prints(&["removed 'f'"]),
        // GNU is ended by SIGPIPE at its next message, or at the end, and keeps
        // `g` in the second row. Where the signal is ignored, it does and says
        // what the tool does.
        row(&["-v", "f", "g"])
            .into(Gone)
            .removes(&["f", "g"])
            .fails(&[]),
        row(&["-v", "f", "no", "g"])
            .into(Gone)
            .removes(&["f", "g"])
            .fails(&["cannot remove 'no': No such file or directory"]),
        row(&["--help", "--nope"]).prints(&[
            "usage: rm [OPTION]... FILE...",
            "Remove each FILE. A link is removed itself, and never followed.",
            "",
            "  -f, --force          say nothing of a FILE that is not there",
            "  -r, -R, --recursive  remove directories with everything in them",
            "  -d, --dir            remove empty directories",
            "  -v, --verbose        print each thing that is removed",
            "      --help           print this text",
            "      --version        print the tool's name",
        ]),
        row(&["f", "--vers"]).prints(&["rm (Ken examples)"]),
    ];
    // GNU obeys all of these.
    for (option, name) in [
        ("-i", "-i"),
        ("-rI", "-I"),
        ("--interactive", "--interactive"),
        ("--inter=never", "--interactive"),
        ("--one-file-system", "--one-file-system"),
        ("--preserve-root", "--preserve-root"),
        ("--no", "--no-preserve-root"),
    ] {
        rows.push(row(&["f", option]).fails(&[&format!("unsupported option '{name}'")]));
    }
    // The file is there, and the tool has no advice for an option that GNU knows.
    rows.push(
        row(&["-i", "f"])
            .given(&[Setup::File("-i", "")])
            .fails(&["unsupported option '-i'"]),
    );
    check_rows("divergences", rows);
}

/// Runs the tool through `ken run` in `dir`, through a shell that adds this
/// redirection, and returns its exit code and streams.
fn ken_run(dir: &Path, redirection: &str, args: &[&str]) -> (Option<i32>, String, String) {
    ken_run_with(dir, redirection, args, &[])
}

/// The same with more variables in the environment.
fn ken_run_with(
    dir: &Path,
    redirection: &str,
    args: &[&str],
    environment: &[(&str, &Path)],
) -> (Option<i32>, String, String) {
    let out = tempfile::tempdir_in("/tmp").unwrap();
    let create = |name: &str| File::create(out.path().join(name)).unwrap();
    let started = Instant::now();
    let mut child = Command::new("/bin/sh")
        .args(["-c", &format!("exec \"$@\" {redirection}"), "sh"])
        .arg(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(tool())
        .arg("--")
        .args(args)
        .current_dir(dir)
        .envs(environment.iter().copied())
        .env_remove("RUST_MIN_STACK")
        .env_remove("POSIXLY_CORRECT")
        .stdin(Stdio::null())
        .stdout(create("stdout"))
        .stderr(create("stderr"))
        .spawn()
        .expect("spawn ken run");
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > RUN {
            let _ = child.kill();
            let _ = child.wait();
            panic!("ken run: exceeded {RUN:?}");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    eprintln!("ken run: {:?} (watchdog {RUN:?})", started.elapsed());
    let read = |name: &str| std::fs::read_to_string(out.path().join(name)).unwrap();
    (status.code(), read("stdout"), read("stderr"))
}

/// `root` with `FIXTURE` beside `out`.
fn planted() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let root = dir.path().join("root");
    std::fs::create_dir(&root).unwrap();
    FIXTURE.iter().for_each(|setup| make(&root, setup));
    (dir, root)
}

/// AC-1 and AC-2, through `ken run`. Promise class: normative compatibility
/// vector.
#[test]
fn ken_run_removes_a_tree_and_not_what_its_link_leads_to() {
    let (dir, root) = planted();
    make(&root, &Link("../../out", "d/sub/lo"));
    let expected = after_removal(tree(dir.path()), &["d"]);
    let ran = ken_run(&root, "", &["-r", "no", "d"]);
    let missing = "rm: cannot remove 'no': No such file or directory\n";
    assert_eq!(ran, (Some(1), String::new(), missing.into()));
    assert_eq!(tree(dir.path()), expected);
}

/// A divergence. Promise class: normative compatibility vector for the tool's
/// own answer. Standard output is closed. GNU removes the file too, but prints
/// `rm: write error: Bad file descriptor` and exits 1.
#[test]
fn ken_run_does_not_see_a_closed_standard_output() {
    let (dir, root) = planted();
    let expected = after_removal(tree(dir.path()), &["f"]);
    let ran = ken_run(&root, ">&-", &["-v", "f"]);
    assert_eq!(ran, (Some(0), String::new(), String::new()));
    assert_eq!(tree(dir.path()), expected);
}

/// AC-3 of APP-COREUTILS-ABSOLUTE-PATHS. Promise class: normative compatibility vector (GNU's
/// words, recorded where `/` was that folder too).
///
/// MEASURED: with a library that gives the folder `d` as `/`, the exit code, both streams and
/// the whole tree. CLAIMED: `-r` removes nothing of the root, by whatever name, and goes on with
/// the other operands. THE GAP: the operand `/` itself has no row, since no test may name it.
#[test]
fn ken_run_keeps_the_root() {
    let built = tempfile::tempdir_in("/tmp").unwrap();
    let library = stated_root::library(built.path());
    let kept = |name: &str| {
        format!(
            "rm: it is dangerous to operate recursively on '{name}' (same as '/')\n\
             rm: use --no-preserve-root to override this failsafe\n"
        )
    };
    for (args, gone, stderr) in [
        (&["-r", "d"][..], &[][..], kept("d")),
        (&["-rf", "./d//", "f"], &["f"], kept("./d/")),
        (&["-rd", "../root/ld/../d"], &[], kept("../root/ld/../d")),
        (&["-r", "d/sub"], &["d/sub"], String::new()),
        // Without `-r` it is a directory like any other.
        (
            &["-f", "d"],
            &[],
            "rm: cannot remove 'd': Is a directory\n".into(),
        ),
    ] {
        let (dir, root) = planted();
        let expected = after_removal(tree(dir.path()), gone);
        let environment = [("LD_PRELOAD", &*library), ("STATED_ROOT", &root.join("d"))];
        let (code, stdout, seen) = ken_run_with(&root, "", args, &environment);
        assert_eq!(seen, stderr, "{args:?}");
        assert_eq!(
            (code, stdout),
            (Some(i32::from(!stderr.is_empty())), String::new())
        );
        assert_eq!(tree(dir.path()), expected, "{args:?}");
    }
}
