//! RT-NATIVE-EFFECT-TRACE-KEPT-WITHOUT-OBSERVER: a native program records its
//! host calls only when `KEN_HOST_OBSERVATION_PATH` asks for the record.
//!
//! Each event of the record holds a copy of all that the call wrote or read. The
//! programs are in `fixtures/native_effect_trace`. The number of their arguments
//! says how long they run.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::io::Write;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};

use ken_host::{
    CanonicalOutcomeV1, CanonicalReplyV1, CanonicalRequestV1, ConsoleStreamV1, EffectEvent,
    HostOpV1, LinkedEffectTrace,
};

/// What a turn writes or reads.
const BLOCK: usize = 65_536;

const MIB: usize = 1024 * 1024;

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// Builds a program of `fixtures/native_effect_trace` in `dir`.
fn native_program(name: &str, dir: &Path) -> PathBuf {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/native_effect_trace")
        .join(format!("{name}.ken"));
    let profile = dir.join("profile.json");
    std::fs::write(&profile, PROFILE).unwrap();
    let built = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .arg(source)
        .arg(dir)
        .arg(profile)
        .env_remove("RUST_MIN_STACK")
        .output()
        .expect("invoke native-build");
    let errors = String::from_utf8_lossy(&built.stderr);
    assert!(built.status.success(), "{name}: {errors}");
    dir.join("ken-starter")
}

/// How a run ended, and the most memory it held at a time, in octets.
fn run(
    program: &Path,
    arguments: usize,
    stdin: File,
    observation: Option<&Path>,
) -> (ExitStatus, usize) {
    let mut command = Command::new(program);
    command
        .args(vec!["a"; arguments])
        .env_remove("KEN_HOST_OBSERVATION_PATH")
        .stdin(stdin)
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(path) = observation {
        command.env("KEN_HOST_OBSERVATION_PATH", path);
    }
    // A program that runs on is killed after a minute of processor time.
    let limit = libc::rlimit {
        rlim_cur: 60,
        rlim_max: 60,
    };
    // SAFETY: the forked child makes one system call, which is async-signal-safe.
    unsafe {
        command.pre_exec(move || match libc::setrlimit(libc::RLIMIT_CPU, &limit) {
            0 => Ok(()),
            _ => Err(std::io::Error::last_os_error()),
        });
    }
    let child = command.spawn().expect("start the native program");
    let id = libc::pid_t::try_from(child.id()).unwrap();
    let mut status = 0;
    // SAFETY: a `rusage` of zeros is valid. The child is this process's own and is
    // waited for only here, and both pointers are valid for the call.
    let (waited, usage) = unsafe {
        let mut usage: libc::rusage = std::mem::zeroed();
        (libc::wait4(id, &mut status, 0, &mut usage), usage)
    };
    assert_eq!(waited, id, "wait4: {}", std::io::Error::last_os_error());
    let most = usize::try_from(usage.ru_maxrss).unwrap() * 1024;
    (ExitStatus::from_raw(status), most)
}

fn nothing() -> File {
    File::open("/dev/null").unwrap()
}

/// A file of so many blocks, each of one octet: its number. It is written a block
/// at a time, since the most memory of a child counts what this process held when
/// it forked.
fn blocks(dir: &Path, count: usize) -> File {
    let path = dir.join("input");
    let mut file = File::create(&path).unwrap();
    for n in 0..count {
        file.write_all(&block_of(n as u8)).unwrap();
    }
    File::open(path).unwrap()
}

fn block_of(octet: u8) -> Vec<u8> {
    vec![octet; BLOCK]
}

/// AC-1. Promise class: durable invariant.
///
/// MEASURED: the most memory that a run of 64 turns and one of 512 hold, without an
/// observation. CLAIMED: a run does not grow by what it writes. A run that keeps
/// each write takes 28 MiB more. THE GAP: less than 18 KiB for each turn would pass.
#[test]
fn a_run_does_not_grow_by_what_it_writes() {
    let dir = tempfile::tempdir().unwrap();
    let program = native_program("writes", dir.path());
    let most = [6, 9].map(|arguments| {
        let (status, most) = run(&program, arguments, nothing(), None);
        assert_eq!(status.code(), Some(0), "{status:?}");
        most
    });
    eprintln!("64 and 512 turns: {most:?}");
    assert!(most[1] < most[0] + 8 * MIB, "{most:?}");
}

/// AC-1. Promise class: durable invariant.
///
/// MEASURED: the most memory that a run holds that reads 64 blocks and one that
/// reads 512, without an observation. CLAIMED: a run keeps no second copy of what it
/// reads. The answer itself is kept until the run ends (ADR 0018), which is 28 MiB
/// here. THE GAP: that first copy, and less than 18 KiB more for each turn.
#[test]
fn a_run_keeps_no_second_copy_of_what_it_reads() {
    let dir = tempfile::tempdir().unwrap();
    let program = native_program("reads", dir.path());
    let most = [64, 512].map(|count| {
        let (status, most) = run(&program, 10, blocks(dir.path(), count), None);
        assert_eq!(status.code(), Some(0), "{status:?}");
        most
    });
    eprintln!("64 and 512 blocks: {most:?}");
    let one_copy = (512 - 64) * BLOCK;
    assert!(most[1] < most[0] + one_copy + 8 * MIB, "{most:?}");
}

/// Runs a program with an observation, and gives how it ended and the record.
fn observed(name: &str, arguments: usize, blocks_read: usize) -> (ExitStatus, LinkedEffectTrace) {
    let dir = tempfile::tempdir().unwrap();
    let program = native_program(name, dir.path());
    let path = dir.path().join("observation");
    let input = blocks(dir.path(), blocks_read);
    let (status, _) = run(&program, arguments, input, Some(&path));
    let record = std::fs::read(&path).expect("the observation was written");
    let trace = ken_host::decode_linked_effect_trace(&record).expect("the observation decodes");
    (status, trace)
}

/// AC-2. Promise class: durable invariant. The record has every write and every
/// read, in order, with all the octets.
#[test]
fn an_observation_has_every_write() {
    let (status, trace) = observed("writes", 2, 0);
    assert_eq!(status.code(), Some(0));
    let written: Vec<&CanonicalRequestV1> = trace.effect_trace.iter().map(|e| &e.request).collect();
    let write = CanonicalRequestV1::ConsoleWrite {
        stream: ConsoleStreamV1::Stdout,
        bytes: block_of(b'y'),
    };
    assert!(written == [&write; 4], "{} calls", written.len());
}

/// AC-2. Promise class: durable invariant.
#[test]
fn an_observation_has_every_answer() {
    let (status, trace) = observed("reads", 2, 3);
    assert_eq!(status.code(), Some(0));
    let answers: Vec<&CanonicalOutcomeV1> = trace.effect_trace.iter().map(|e| &e.outcome).collect();
    let mut expected: Vec<CanonicalOutcomeV1> = (0..3)
        .map(|n| CanonicalOutcomeV1::Success(CanonicalReplyV1::ReadChunk(block_of(n))))
        .collect();
    expected.push(CanonicalOutcomeV1::Success(CanonicalReplyV1::ReadEof));
    assert!(
        answers.iter().copied().eq(&expected),
        "{} calls",
        answers.len()
    );
}

/// AC-2. Promise class: durable invariant. The program runs out of memory while its
/// buffer is open, so the host releases the buffer at the end of the run, and the
/// record has that as its last event.
#[test]
fn an_observation_has_the_releases_at_the_end_of_the_run() {
    let (status, trace) = observed("stops", 40, 0);
    assert_eq!(status.signal(), Some(libc::SIGABRT), "the run was stopped");
    assert!(trace.terminal_value < 0, "{}", trace.terminal_value);
    let calls = &trace.effect_trace;
    let operations: Vec<HostOpV1> = calls.iter().map(|event| event.operation).collect();
    assert_eq!(
        operations,
        [HostOpV1::BufferAllocate, HostOpV1::ResourceRelease]
    );
    let bound = |event: &EffectEvent| event.resource_bindings.first().map(|bound| bound.1);
    assert_eq!(bound(&calls[1]), bound(&calls[0]), "the same buffer");
}
