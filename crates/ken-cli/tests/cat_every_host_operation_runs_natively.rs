//! LINUX-ABI-EXIT-SERVICE-SUPERVISOR: every host operation is performed by a
//! native program that the interpreter agrees with, and an operation cannot be
//! added without one.
//!
//! [`performed_by`] gives each operation a program, in a `match` without a `_`
//! arm: a new operation does not compile until it has one. A program without a
//! test cannot be written, because one macro makes both. The test takes the
//! operations from the record that the host writes while the native program
//! runs, so an operation given to a program that does not perform it is red.
//!
//! **MEASURED:** for each program, exit status, stdout and stderr of `ken run`
//! and of the native executable, each in a folder of its own; and the operations
//! that the native run recorded as answered with success. "Would block" is
//! recorded as a success too, but it does not count: nothing was done. Every
//! program ends with 0 only if each answer it got was right. **CLAIMED:** each
//! operation of `HostOpV1::ALL` runs natively and agrees with the interpreter.
//! **GAP:** one success of each operation; its refusals, and its answers one by
//! one, are the rows of the operation's own files. Of a file's metadata only
//! size, kind and permission bits are looked at, and four programs do not look at
//! the number of octets moved. A sync that reached the disk cannot be told from
//! one that did not.
//!
//! **Promise class:** durable invariant. A new operation is meant to break it.
//! Architect `evt_6eeqzgwm2qsbx`, `evt_5d1m3wpja47fc`.

#![cfg(target_os = "linux")]

use std::ffi::OsStr;
use std::net::{Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use ken_host::{CanonicalOutcomeV1, CanonicalReplyV1, EffectEvent, HostOpV1};

const KEN: &str = env!("CARGO_BIN_EXE_ken");
const PROFILE: &str = include_str!("fixtures/rt_native_result_join_phase/profile.json");

/// What every program finds on its standard input.
const INPUT: &[u8] = b"hello\n";

/// The deadlines in seconds. `timeout` ends a run that waits for ever.
const BUILD_DEADLINE: u64 = 600;
const RUN_DEADLINE: u64 = 120;

/// Each program with the test that runs it, so that no program goes unrun.
macro_rules! programs {
    ($($program:ident => $test:ident),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        enum Program { $($program),+ }

        $(
            #[test]
            fn $test() {
                a_native_run_performs(Program::$program);
            }
        )+
    };
}

programs! {
    ConsoleAndClock => console_clock_and_entropy_operations,
    Paths => operations_on_paths,
    OpenFiles => operations_on_open_files_and_buffers,
    Release => a_release_before_the_next_operation,
    Mappings => mapping_operations,
    ChildPipes => a_child_and_its_pipes,
    SignalledChild => a_signal_to_a_child,
    Streams => stream_socket_operations,
    StreamOptions => stream_options,
    StreamsWithoutWaiting => stream_operations_that_do_not_wait,
    Datagrams => datagram_operations,
    NameAndListener => a_name_lookup_and_a_reusable_listener,
    Readiness => readiness_operations,
    Counter => event_counter_operations,
    Timer => monotonic_timer_operations,
    SignalClaim => signal_claim_operations,
    System => facts_of_the_system,
    Accounts => account_look_ups,
    Niceness => the_niceness_of_the_program,
}

/// The program whose native run performs `operation`. There is no `_` arm, so
/// a new operation does not compile until it has a program.
fn performed_by(operation: HostOpV1) -> Program {
    match operation {
        HostOpV1::ConsoleRead
        | HostOpV1::ConsoleWrite
        | HostOpV1::ConsoleFlush
        | HostOpV1::ConsoleIsTerminal
        | HostOpV1::ClockWallNow
        | HostOpV1::ClockMonotonicNow
        | HostOpV1::ClockSleepUntil
        | HostOpV1::EntropyRandomBytes => Program::ConsoleAndClock,
        HostOpV1::FsReadFile
        | HostOpV1::FsWriteFile
        | HostOpV1::FsAppendFile
        | HostOpV1::FsMetadata
        | HostOpV1::FsCreateDirectory
        | HostOpV1::FsRemoveFile
        | HostOpV1::FsRemoveDirectory
        | HostOpV1::FsRename
        | HostOpV1::FsChangeMode
        | HostOpV1::FsReadLink
        | HostOpV1::FsCreateSymbolicLink
        | HostOpV1::FsCreateHardLink
        | HostOpV1::FsSetTimes
        | HostOpV1::FsChangeOwner
        | HostOpV1::FsEnterDirectory => Program::Paths,
        HostOpV1::FsOpen
        | HostOpV1::FsOpenStandardStream
        | HostOpV1::FsHandleMetadata
        | HostOpV1::FsReadAt
        | HostOpV1::FsWriteAt
        | HostOpV1::FsReadNext
        | HostOpV1::FsWriteNext
        | HostOpV1::FsSetLength
        | HostOpV1::FsSync
        | HostOpV1::FsOpenDirectory
        | HostOpV1::FsReadDirectoryBatch
        | HostOpV1::BufferAllocate
        | HostOpV1::BufferFreeze
        | HostOpV1::BufferThaw => Program::OpenFiles,
        HostOpV1::ResourceRelease => Program::Release,
        HostOpV1::MappingAllocate
        | HostOpV1::MappingReadView
        | HostOpV1::MappingWriteView
        | HostOpV1::MappingAcquireFile => Program::Mappings,
        HostOpV1::ProcessPlanOpen
        | HostOpV1::ProcessPlanPush
        | HostOpV1::ProcessSpawn
        | HostOpV1::ProcessTakePipe
        | HostOpV1::ProcessWait
        | HostOpV1::ResourceStreamRead
        | HostOpV1::ResourceStreamWrite => Program::ChildPipes,
        HostOpV1::ProcessSignal => Program::SignalledChild,
        HostOpV1::NetListen
        | HostOpV1::NetAccept
        | HostOpV1::NetConnect
        | HostOpV1::NetReceive
        | HostOpV1::NetSend
        | HostOpV1::NetShutdown
        | HostOpV1::NetLocalAddress => Program::Streams,
        HostOpV1::NetStreamOptionSet | HostOpV1::NetStreamOptionGet => Program::StreamOptions,
        HostOpV1::NetAcceptNonblocking
        | HostOpV1::NetReceiveNonblocking
        | HostOpV1::NetSendNonblocking => Program::StreamsWithoutWaiting,
        HostOpV1::NetDatagramBind
        | HostOpV1::NetDatagramSendTo
        | HostOpV1::NetDatagramReceiveFrom
        | HostOpV1::NetDatagramLocalAddress
        | HostOpV1::NetDatagramSendToNonblocking
        | HostOpV1::NetDatagramReceiveFromNonblocking => Program::Datagrams,
        HostOpV1::ResolveName | HostOpV1::NetListenReusable => Program::NameAndListener,
        HostOpV1::ReadinessOpen
        | HostOpV1::ReadinessRegister
        | HostOpV1::ReadinessDeregister
        | HostOpV1::ReadinessWait
        | HostOpV1::ReadinessRearm => Program::Readiness,
        HostOpV1::EventCounterOpen | HostOpV1::EventCounterAdd | HostOpV1::EventCounterTake => {
            Program::Counter
        }
        HostOpV1::MonotonicTimerOpen
        | HostOpV1::MonotonicTimerArm
        | HostOpV1::MonotonicTimerDisarm
        | HostOpV1::MonotonicTimerTake => Program::Timer,
        HostOpV1::SignalClaimOpen | HostOpV1::SignalClaimTake => Program::SignalClaim,
        HostOpV1::SystemNames | HostOpV1::SystemProcessors | HostOpV1::SystemIdentity => {
            Program::System
        }
        HostOpV1::SystemUser | HostOpV1::SystemGroup | HostOpV1::SystemUserGroups => {
            Program::Accounts
        }
        HostOpV1::SystemNiceness | HostOpV1::ProcessChangeNiceness => Program::Niceness,
    }
}

/// A program's source below `tests/fixtures`, the files and the symbolic links
/// (name, text) it finds in its folder, and its arguments. `%` in an argument stands for that folder, and `#` for
/// the port, in five digits, at which the test listens on 127.0.0.1.
struct Case {
    source: &'static str,
    files: &'static [(&'static str, &'static [u8])],
    links: &'static [(&'static str, &'static str)],
    arguments: &'static [&'static str],
}

fn case(program: Program) -> Case {
    let alone = |source| Case {
        source,
        files: &[],
        links: &[],
        arguments: &[],
    };
    match program {
        Program::ConsoleAndClock => alone("every_host_operation/console_and_clock.ken"),
        Program::Paths => Case {
            links: &[("link", "no/such file")],
            ..alone("every_host_operation/paths.ken")
        },
        Program::OpenFiles => alone("every_host_operation/open_files.ken"),
        Program::Release => alone("every_host_operation/release.ken"),
        Program::Mappings => Case {
            files: &[("mapped.bin", b"KENFILE!")],
            ..alone("every_host_operation/mappings.ken")
        },
        Program::ChildPipes => alone("lang_process_child_pipe_write_home.ken"),
        Program::SignalledChild => alone("every_host_operation/signalled_child.ken"),
        Program::Streams => Case {
            files: &[("px11-payload.bin", b"PX11ok!")],
            arguments: &["4", "unused"],
            ..alone("px11_stream_exchange.ken")
        },
        Program::StreamOptions => Case {
            arguments: &["4", "unused"],
            ..alone("px11_option_inline.ken")
        },
        Program::StreamsWithoutWaiting => Case {
            files: &[("payload", b"x")],
            ..alone("px12_nonblocking_stream.ken")
        },
        Program::Datagrams => alone("every_host_operation/datagrams.ken"),
        Program::NameAndListener => Case {
            files: &[("hosts.table", b"127.0.0.1 here\n")],
            arguments: &["#"],
            ..alone("every_host_operation/name_and_listener.ken")
        },
        Program::Readiness => Case {
            arguments: &["%/mode.sock"],
            ..alone("px12_readiness_modes.ken")
        },
        Program::Counter => alone("px12_event_counter_sum.ken"),
        Program::Timer => alone("every_host_operation/timer.ken"),
        Program::SignalClaim => alone("every_host_operation/signal.ken"),
        Program::System => alone("every_host_operation/system.ken"),
        Program::Accounts => Case {
            arguments: &["user-number", "0", "group-name", "root", "groups", "root"],
            ..alone("system_accounts.ken")
        },
        Program::Niceness => alone("every_host_operation/niceness.ken"),
    }
}

/// One program run by both lanes, and what the host recorded in the native run.
struct Runs {
    interpreter: Output,
    native: Output,
    trace: Vec<EffectEvent>,
}

/// `program` under `timeout`, which ends it at the deadline with status 124.
fn bounded(program: impl AsRef<OsStr>, seconds: u64) -> Command {
    let mut command = Command::new("timeout");
    command
        .arg("--kill-after=5s")
        .arg(format!("{seconds}s"))
        .arg(program)
        .env_remove("RUST_MIN_STACK");
    command
}

/// A listener on 127.0.0.1 with a port of five digits.
fn listener() -> (TcpListener, String) {
    loop {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port().to_string();
        if port.len() == 5 {
            return (listener, port);
        }
    }
}

/// Runs one lane in a fresh folder. A Unix socket path must stay short.
fn run(mut command: Command, case: &Case) -> Output {
    let folder = tempfile::Builder::new()
        .prefix("ken-op-")
        .tempdir_in("/tmp")
        .unwrap();
    for (name, contents) in case.files {
        std::fs::write(folder.path().join(name), contents).unwrap();
    }
    for (name, text) in case.links {
        std::os::unix::fs::symlink(text, folder.path().join(name)).unwrap();
    }
    let input = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(input.path(), INPUT).unwrap();
    let here = folder.path().to_str().unwrap();
    let (_listener, port) = listener();
    command
        .args(
            case.arguments
                .iter()
                .map(|text| text.replace('%', here).replace('#', &port)),
        )
        .current_dir(folder.path())
        .stdin(Stdio::from(input.reopen().unwrap()))
        .output()
        .unwrap()
}

fn native_build(source: &Path, work: &Path) -> PathBuf {
    let (artifact, profile) = (work.join("artifact"), work.join("profile.json"));
    std::fs::create_dir(&artifact).unwrap();
    std::fs::write(&profile, PROFILE).unwrap();
    let built = bounded(KEN, BUILD_DEADLINE)
        .arg("native-build")
        .args([source, &artifact, &profile])
        .output()
        .unwrap();
    assert!(built.status.success(), "{source:?}: {built:?}");
    PathBuf::from(String::from_utf8(built.stdout).unwrap().trim())
}

fn run_both(program: Program) -> Runs {
    let case = case(program);
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(case.source);
    let work = tempfile::tempdir().unwrap();
    let mut interpreter = bounded(KEN, RUN_DEADLINE);
    interpreter.arg("run").arg(&source).arg("--");
    let interpreter = run(interpreter, &case);

    let record = work.path().join("record");
    let mut native = bounded(native_build(&source, work.path()), RUN_DEADLINE);
    native.env("KEN_HOST_OBSERVATION_PATH", &record);
    let native = run(native, &case);
    let record = std::fs::read(&record)
        .unwrap_or_else(|error| panic!("{program:?} left no record: {error}; {native:?}"));
    let trace = ken_runtime::decode_linked_effect_trace(&record)
        .unwrap_or_else(|error| panic!("{program:?}: the record does not decode: {error:?}"));
    Runs {
        interpreter,
        native,
        trace: trace.effect_trace,
    }
}

/// The part of a run in which `operation` counts as performed by the program.
/// The host records a release too when it closes what a program left open, so
/// one counts only before the program's last write.
fn within(trace: &[EffectEvent], operation: HostOpV1) -> &[EffectEvent] {
    if operation != HostOpV1::ResourceRelease {
        return trace;
    }
    let last_write = trace
        .iter()
        .rposition(|event| event.operation == HostOpV1::ConsoleWrite);
    &trace[..last_write.unwrap_or(0)]
}

fn a_native_run_performs(program: Program) {
    let runs = run_both(program);
    assert_eq!(
        runs.native.status.code(),
        Some(0),
        "{program:?}: {:?}",
        runs.native
    );
    assert_eq!(runs.native, runs.interpreter, "{program:?}");
    let missing: Vec<HostOpV1> = HostOpV1::ALL
        .into_iter()
        .filter(|operation| performed_by(*operation) == program)
        .filter(|operation| {
            !within(&runs.trace, *operation).iter().any(|event| {
                event.operation == *operation
                    && matches!(
                        &event.outcome,
                        CanonicalOutcomeV1::Success(reply) if *reply != CanonicalReplyV1::WouldBlock
                    )
            })
        })
        .collect();
    assert!(
        missing.is_empty(),
        "{program:?} did not perform {missing:?}"
    );
}
