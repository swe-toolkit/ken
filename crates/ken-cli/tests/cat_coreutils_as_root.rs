//! APP-COREUTILS-RUN-AS-ROOT: root can run each coreutils tool of `examples/`, and no other
//! example.
//!
//! Each program is started with `ken run`, as a user starts it. A filter in the child process
//! lets the system call `geteuid` answer 0, and leaves all other calls alone. So no test needs
//! the rights of root, and none has them.
//!
//! What the tools do as root is in the tests of `chown`, `chgrp`, `cp` and `install`.
#![cfg(target_os = "linux")]

use std::collections::BTreeSet;
use std::io;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// The coreutils tools, in parts of about the same length, each with its test.
const TOOLS: [&[&str]; 8] = [
    &["base32", "base64"],
    &[
        "basename", "basenc", "cat", "chgrp", "chmod", "chown", "cksum", "comm", "cp", "csplit",
    ],
    &[
        "cut",
        "date",
        "dd",
        "dircolors",
        "dirname",
        "du",
        "echo",
        "env",
        "expand",
        "expr",
    ],
    &[
        "factor", "fold", "groups", "head", "id", "install", "join", "ln", "ls",
    ],
    &[
        "mkdir", "mktemp", "mv", "nice", "nl", "nproc", "numfmt", "od", "paste", "pr", "printenv",
    ],
    &[
        "printf",
        "pwd",
        "readlink",
        "realpath",
        "rm",
        "rmdir",
        "seq",
        "sha256sum",
        "shuf",
        "sleep",
        "sort",
    ],
    &[
        "split", "stat", "sum", "tac", "tail", "tee", "test", "timeout", "touch",
    ],
    &[
        "tr", "truncate", "tsort", "uname", "unexpand", "uniq", "wc", "whoami", "yes",
    ],
];

/// The other folders of examples. Each file in them is a program.
const SERVICES: [&str; 4] = [
    "datagram_probe",
    "file_service",
    "kv_service",
    "line_service",
];
const OTHERS: [&str; 4] = ["rosetta", "supervisor", "tree_mirror", "tree_verify"];

fn examples() -> PathBuf {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    examples.canonicalize().unwrap()
}

/// From here on `geteuid` answers 0 in this process and in the program that it becomes.
fn be_told_that_it_is_root() -> io::Result<()> {
    let step = |code: u32, no: u8, value: u32| libc::sock_filter {
        code: code as u16,
        jt: 0,
        jf: no,
        k: value,
    };
    let geteuid = u32::try_from(libc::SYS_geteuid).unwrap();
    let mut filter = [
        step(libc::BPF_LD | libc::BPF_W | libc::BPF_ABS, 0, 0),
        step(libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K, 1, geteuid),
        // The error 0 is the answer 0.
        step(libc::BPF_RET | libc::BPF_K, 0, libc::SECCOMP_RET_ERRNO),
        step(libc::BPF_RET | libc::BPF_K, 0, libc::SECCOMP_RET_ALLOW),
    ];
    let program = libc::sock_fprog {
        len: filter.len() as u16,
        filter: filter.as_mut_ptr(),
    };
    // SAFETY: `program` points to `filter`, which lives until the kernel has copied it.
    let done = unsafe {
        libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) == 0
            && libc::prctl(libc::PR_SET_SECCOMP, libc::SECCOMP_MODE_FILTER, &program) == 0
    };
    match done {
        true => Ok(()),
        false => Err(io::Error::last_os_error()),
    }
}

/// `ken run PROGRAM -- --version` in an empty folder, told that it runs as root.
fn run_as_root(program: &Path) -> Output {
    let place = tempfile::tempdir().unwrap();
    let mut ken = Command::new(env!("CARGO_BIN_EXE_ken"));
    ken.arg("run").arg(program).args(["--", "--version"]);
    ken.current_dir(&place).stdin(Stdio::null());
    // SAFETY: the child only makes system calls between its start and the new program.
    unsafe { ken.pre_exec(be_told_that_it_is_root) };
    ken.output().unwrap()
}

/// The one program of a tool.
fn program(tool: &str) -> PathBuf {
    let folder = examples().join(tool);
    let pages = [format!("{tool}.ken"), format!("{tool}.ken.md")];
    let page = pages
        .iter()
        .map(|page| folder.join(page))
        .find(|page| page.exists());
    page.unwrap_or_else(|| panic!("{tool} has no program"))
}

/// All programs below a folder.
fn programs(folder: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(folder).unwrap();
    let paths = entries.map(|entry| entry.unwrap().path());
    let found = paths.flat_map(|path| match path.is_dir() {
        true => programs(&path),
        false => {
            let name = path.to_string_lossy();
            let is_program = name.ends_with(".ken") || name.ends_with(".ken.md");
            Vec::from_iter(is_program.then_some(path.clone()))
        }
    });
    found.collect()
}

/// Whether `ken` itself ended the run before `main`. A word like `error[H0001]` comes from `ken`,
/// and not from a program.
fn is_ended_by_ken(output: &Output) -> bool {
    let told = String::from_utf8_lossy(&output.stderr);
    output.status.code() == Some(1) && output.stdout.is_empty() && told.starts_with("error[")
}

fn root_runs(tools: &[&str]) {
    let mut wrong = Vec::new();
    for tool in tools {
        let output = run_as_root(&program(tool));
        if output.status.code().is_none() || is_ended_by_ken(&output) {
            let told = String::from_utf8_lossy(&output.stderr);
            wrong.push(format!("{tool}: {}, {told}", output.status));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// AC-1. Promise class: durable invariant. MEASURED: `ken run TOOL -- --version` reaches the
/// tool when the effective user is 0. CLAIMED: root can run the tool. THE GAP: the process has
/// no other right of root.
#[test]
fn root_runs_the_first_part() {
    root_runs(TOOLS[0]);
}

/// AC-1, as the first part.
#[test]
fn root_runs_the_second_part() {
    root_runs(TOOLS[1]);
}

/// AC-1, as the first part.
#[test]
fn root_runs_the_third_part() {
    root_runs(TOOLS[2]);
}

/// AC-1, as the first part.
#[test]
fn root_runs_the_fourth_part() {
    root_runs(TOOLS[3]);
}

/// AC-1, as the first part.
#[test]
fn root_runs_the_fifth_part() {
    root_runs(TOOLS[4]);
}

/// AC-1, as the first part.
#[test]
fn root_runs_the_sixth_part() {
    root_runs(TOOLS[5]);
}

/// AC-1, as the first part.
#[test]
fn root_runs_the_seventh_part() {
    root_runs(TOOLS[6]);
}

/// AC-1, as the first part.
#[test]
fn root_runs_the_eighth_part() {
    root_runs(TOOLS[7]);
}

/// AC-1. Promise class: durable invariant. A new example would else be run by no test here. If
/// it is a coreutils tool, it belongs to `TOOLS` and root can run it.
#[test]
fn every_example_is_known() {
    let entries = std::fs::read_dir(examples()).unwrap();
    let folders = entries
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_dir());
    let name = |path: PathBuf| path.file_name().unwrap().to_string_lossy().into_owned();
    let there: BTreeSet<String> = folders.map(name).collect();
    let known = TOOLS
        .iter()
        .copied()
        .flatten()
        .chain(&SERVICES)
        .chain(&OTHERS);
    let known: BTreeSet<String> = known.map(|name| name.to_string()).collect();
    assert_eq!(there, known);
}

fn root_runs_none_of(folders: &[&str]) {
    for folder in folders {
        let mut denied = 0;
        for program in programs(&examples().join(folder)) {
            let output = run_as_root(&program);
            let told = String::from_utf8_lossy(&output.stderr);
            assert!(is_ended_by_ken(&output), "{}: {told}", program.display());
            denied += usize::from(told.contains("root execution denied"));
        }
        assert!(denied > 0, "{folder}");
    }
}

/// AC-2. Promise class: durable invariant. MEASURED: `ken` ends each other program before its
/// `main`, with exit 1 and without output, and one or more in each folder because root runs it.
/// CLAIMED: only the coreutils tools let root run them. THE GAP: some programs of `rosetta` do
/// not check on their own, so nobody can run them, and the test does not see their headers.
#[test]
fn root_runs_no_other_example() {
    root_runs_none_of(&OTHERS);
}

/// AC-2, as the other examples.
#[test]
fn root_runs_no_service() {
    root_runs_none_of(&SERVICES);
}
