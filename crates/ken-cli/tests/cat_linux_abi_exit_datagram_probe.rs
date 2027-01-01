//! Subprocess R5 and R5b on the actual CLI interpreter path, and the native build
//! beside the interpreter.
#![cfg(target_os = "linux")]

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

#[path = "support/stated_stack.rs"]
mod stated_stack;
#[path = "support/stopped_program.rs"]
mod stopped_program;
#[path = "support/waiting_service.rs"]
mod waiting_service;

const RESPONDER: [u8; 4] = [127, 0, 0, 3];
const START_LIMIT: Duration = Duration::from_secs(60);
const IO_LIMIT: Duration = Duration::from_secs(10);

fn app() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/datagram_probe/datagram_probe.ken")
}

struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn reserve_pair() -> SocketAddr {
    for _ in 0..32 {
        let udp = UdpSocket::bind((Ipv4Addr::from(RESPONDER), 0)).unwrap();
        let address = udp.local_addr().unwrap();
        if let Ok(tcp) = TcpListener::bind(address) {
            drop(tcp);
            drop(udp);
            return address;
        }
    }
    panic!("could not reserve a UDP/TCP address pair");
}

fn signal_row(signal: libc::c_int) {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("probe.hosts"), b"127.0.0.3 probe\n").unwrap();
    let address = reserve_pair();
    let port = address.port().to_string();
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command
        .arg("run")
        .arg(app())
        .args(["--", "responder", &port, "answer", "4096"])
        .current_dir(root.path())
        .env_remove("RUST_MIN_STACK")
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    // SAFETY: Before exec, use the same async-signal-safe default-disposition
    // and empty-mask setup as the existing network-service subprocess rows.
    unsafe {
        command.pre_exec(|| {
            for signal in [libc::SIGTERM, libc::SIGINT] {
                if libc::signal(signal, libc::SIG_DFL) == libc::SIG_ERR {
                    return Err(io::Error::last_os_error());
                }
            }
            let mut mask = std::mem::zeroed();
            if libc::sigemptyset(&mut mask) != 0
                || libc::sigprocmask(libc::SIG_SETMASK, &mask, std::ptr::null_mut()) != 0
            {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let mut responder = Running(command.spawn().unwrap());
    let pipe = responder.0.stdout.take().unwrap();
    let (line, stdout) = mpsc::channel();
    let reader = thread::spawn(move || {
        for text in BufReader::new(pipe).lines() {
            if line.send(text.unwrap()).is_err() {
                break;
            }
        }
    });
    assert_eq!(
        stdout
            .recv_timeout(START_LIMIT)
            .expect("missing listening line"),
        format!("listening {port}")
    );

    let mut stream = TcpStream::connect_timeout(&address, IO_LIMIT)
        .expect("no stream listener at the announced address");
    stream.set_read_timeout(Some(IO_LIMIT)).unwrap();
    stream.set_write_timeout(Some(IO_LIMIT)).unwrap();
    stream.write_all(b"Q1234").unwrap();
    stream.write_all(b"5678").unwrap();
    let mut stream_answer = [0; 9];
    stream
        .read_exact(&mut stream_answer)
        .expect("no stream answer");
    assert_eq!(&stream_answer, b"A12345678");
    drop(stream);

    let udp = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    udp.set_read_timeout(Some(IO_LIMIT)).unwrap();
    // An empty frame, wrong tag, wrong length, and truncated receive
    // precede the valid request. An erroneous reply would be first in FIFO.
    for bad in [&b""[..], &b"A23456789"[..], &b"Q23"[..], &[b'Q'; 65][..]] {
        assert_eq!(udp.send_to(bad, address).unwrap(), bad.len());
    }
    assert_eq!(udp.send_to(b"Q87654321", address).unwrap(), 9);
    let mut response = [0; 64];
    let (received, sender) = udp
        .recv_from(&mut response)
        .expect("no datagram answer on the sender's socket");
    assert_eq!(sender, address);
    assert_eq!(&response[..received], b"A87654321");

    // SAFETY: PID is the child we launched and have not reaped. Both frame
    // exchanges completed, so the live child has established signal claims.
    assert_eq!(
        unsafe { libc::kill(responder.0.id() as libc::pid_t, signal) },
        0
    );
    let end = Instant::now() + IO_LIMIT;
    let status = loop {
        if let Some(status) = responder.0.try_wait().unwrap() {
            break status;
        }
        assert!(
            Instant::now() < end,
            "responder did not exit after signal {signal}"
        );
        thread::yield_now();
    };
    assert_eq!(
        status.code(),
        Some(0),
        "responder signal wait status: {:?}",
        status.signal()
    );
    assert_eq!(
        stdout.recv_timeout(IO_LIMIT).expect("missing stop line"),
        "stopped"
    );
    reader.join().unwrap();
    assert!(stdout.try_recv().is_err(), "stop line must be last");
}

/// Durable invariant. MEASURED: stream and datagram replies, stdout and the
/// actual wait status observe a clean claimed termination. GAP: interpreter
/// subprocess, not native parity; one reserved loopback sender is exercised.
#[test]
fn datagram_probe_responder_stops_on_sigterm_r5() {
    signal_row(libc::SIGTERM);
}

/// Durable invariant: same subprocess and reply checks with Interrupt.
#[test]
fn datagram_probe_responder_stops_on_sigint_r5b() {
    signal_row(libc::SIGINT);
}
/// What runs one end of the probe.
#[derive(Clone, Copy, Debug)]
enum End<'a> {
    /// `ken run` on the example.
    Interpreted,
    /// The executable that `ken native-build` made.
    Native(&'a Path),
}

impl End<'_> {
    fn command(self, root: &Path) -> Command {
        let mut command = match self {
            End::Interpreted => {
                let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
                command.arg("run").arg(app()).arg("--");
                command
            }
            End::Native(executable) => Command::new(executable),
        };
        command
            .current_dir(root)
            .env_remove("RUST_MIN_STACK")
            .stdin(Stdio::null());
        command
    }
}

/// A directory with the one host the client may ask for.
fn hosts() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("probe.hosts"), b"127.0.0.3 probe\n").unwrap();
    root
}

fn native_build(directory: &Path) -> PathBuf {
    let started = Instant::now();
    let artifact = directory.join("artifact");
    std::fs::create_dir(&artifact).unwrap();
    let built = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .arg(app())
        .arg(&artifact)
        .arg(stated_stack::starter_profile(directory, NATIVE_STACK_BYTES))
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    eprintln!("datagram_probe: native-build took {:?}", started.elapsed());
    assert!(
        built.status.success(),
        "native build: {}",
        String::from_utf8_lossy(&built.stderr)
    );
    artifact.join("ken-starter")
}

/// The client's output with what differs from run to run taken out: each random
/// ID becomes its number in the order of appearance, and the two times a T.
fn masked(output: &[u8]) -> String {
    let mut ids: Vec<String> = Vec::new();
    let mut text = String::new();
    for line in String::from_utf8(output.to_vec()).unwrap().lines() {
        let words = line.split(' ').enumerate().map(|(index, word)| {
            let is_id = word.len() == 16
                && word
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase());
            if index == 1
                && (line.starts_with("wall_start_ns ") || line.starts_with("monotonic_elapsed_ns "))
            {
                assert!(word.parse::<u64>().is_ok(), "a time: {line}");
                "T".to_string()
            } else if is_id {
                let known = ids.iter().position(|id| id == word).unwrap_or_else(|| {
                    ids.push(word.to_string());
                    ids.len() - 1
                });
                format!("#{}", known + 1)
            } else {
                word.to_string()
            }
        });
        text += &words.collect::<Vec<_>>().join(" ");
        text.push('\n');
    }
    text
}

/// The stack of a native end, which its profile states: Linux's default limit.
const NATIVE_STACK_BYTES: usize = 8 * 1024 * 1024;

/// A responder that has printed its first line.
struct Listening {
    case: String,
    running: Running,
    stdout: BufReader<std::process::ChildStdout>,
    errors: PathBuf,
}

fn listen(responder: End<'_>, root: &Path, address: SocketAddr, mode: &str) -> Listening {
    let case = format!("{mode}: {responder:?}");
    let port = address.port().to_string();
    let errors = root.join("responder.stderr");
    let mut command = responder.command(root);
    command
        .args(["responder", &port, mode, "4096"])
        .process_group(0)
        .stdout(Stdio::piped())
        .stderr(std::fs::File::create(&errors).unwrap());
    // SAFETY: only async-signal-safe calls, as in `signal_row`.
    unsafe {
        command.pre_exec(|| {
            for signal in [libc::SIGTERM, libc::SIGINT] {
                if libc::signal(signal, libc::SIG_DFL) == libc::SIG_ERR {
                    return Err(io::Error::last_os_error());
                }
            }
            Ok(())
        });
    }
    let mut running = Running(command.spawn().unwrap());
    let mut stdout = BufReader::new(running.0.stdout.take().unwrap());
    let mut first = String::new();
    stdout.read_line(&mut first).unwrap();
    assert_eq!(first, format!("listening {port}\n"), "{case}");
    Listening {
        case,
        running,
        stdout,
        errors,
    }
}

impl Listening {
    /// The responder must stop on `signal` with "stopped" as its last line, exit
    /// 0 and have written nothing to stderr.
    fn stop(mut self, signal: libc::c_int) {
        let case = &self.case;
        // SAFETY: the PID is the child of `listen`, which is not reaped yet.
        assert_eq!(
            unsafe { libc::kill(self.running.0.id() as libc::pid_t, signal) },
            0
        );
        let mut rest = String::new();
        self.stdout.read_to_string(&mut rest).unwrap();
        assert_eq!(rest, "stopped\n", "{case}");
        assert_eq!(self.running.0.wait().unwrap().code(), Some(0), "{case}");
        assert_eq!(std::fs::read_to_string(&self.errors).unwrap(), "", "{case}");
    }

    /// The most stack the responder has used so far, in KiB: what the mapping of
    /// the stated size holds. A page of it that was used once stays.
    fn peak_stack(&self) -> u64 {
        let maps = format!("/proc/{}/smaps", self.running.0.id());
        let maps = std::fs::read_to_string(maps).unwrap();
        let mut held = Vec::new();
        let mut is_the_stack = false;
        for line in maps.lines() {
            let mut words = line.split_whitespace();
            let (name, value) = (words.next().unwrap(), words.next());
            let kib = || value.unwrap().parse::<u64>().unwrap();
            match name {
                "Size:" => is_the_stack = kib() == NATIVE_STACK_BYTES as u64 / 1024,
                "Rss:" if is_the_stack => held.push(kib()),
                "Swap:" if is_the_stack => *held.last_mut().unwrap() += kib(),
                _ => {}
            }
        }
        let [held] = held[..] else {
            panic!("one mapping of the stated size: {held:?}")
        };
        held
    }
}

/// Runs a client against a responder in `mode` and returns the client's masked
/// output. Both must exit 0 and write nothing to stderr, and the responder must
/// stop on `signal`.
fn exchange(
    responder: End<'_>,
    client: End<'_>,
    mode: &str,
    arguments: [&str; 4],
    signal: libc::c_int,
) -> String {
    let root = hosts();
    let address = reserve_pair();
    let listening = listen(responder, root.path(), address, mode);
    let case = format!("{} asked by {client:?}", listening.case);
    let asked = client
        .command(root.path())
        .args(["client", "probe", &address.port().to_string()])
        .args(arguments)
        .output()
        .unwrap();
    assert_eq!(asked.status.code(), Some(0), "{case}: {asked:?}");
    assert!(asked.stderr.is_empty(), "{case}: {asked:?}");
    listening.stop(signal);
    masked(&asked.stdout)
}

/// Stops the responder before a client asks it, and the client while it waits for an answer
/// that does not come, as the responder drops its first two questions. Returns the client's
/// masked output.
fn stopped_exchange(responder: End<'_>, client: End<'_>) -> String {
    let root = hosts();
    let address = reserve_pair();
    let listening = listen(responder, root.path(), address, "drop 2");
    let case = format!("{} asked by {client:?}", listening.case);
    let stop = |leader| {
        stopped_program::stop_the_waiting(leader);
        stopped_program::go_on(leader);
    };
    stop(listening.running.0.id());
    let asks = client
        .command(root.path())
        .args(["client", "probe", &address.port().to_string()])
        .args(["1", "4", "3000", "10"])
        .process_group(0)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut asks = Running(asks);
    let mut stdout = BufReader::new(asks.0.stdout.take().unwrap());
    let mut output = String::new();
    stdout.read_line(&mut output).unwrap();
    stop(asks.0.id());
    stdout.read_to_string(&mut output).unwrap();
    assert_eq!(asks.0.wait().unwrap().code(), Some(0), "{case}: {output}");
    listening.stop(libc::SIGTERM);
    masked(output.as_bytes())
}

const STOPPED_EXCHANGE: &str = "send 1 1 #1\nsend 1 2 #2\nsend 1 3 #3\naccept 1 datagram 3 #3\n\
                                wall_start_ns T\nmonotonic_elapsed_ns T\n";

/// CAT-SERVICE-GOES-ON-AFTER-A-STOP. Durable invariant. MEASURED: the client's output and both
/// ends' exit, if each end is stopped once while it waits. CLAIMED: both waits of the probe go
/// on after Ctrl-Z and `fg`. GAP: under `ken run`. The native build below runs the same.
#[test]
fn a_stopped_probe_goes_on() {
    assert_eq!(
        stopped_exchange(End::Interpreted, End::Interpreted),
        STOPPED_EXCHANGE
    );
}

/// Asks the native responder `ANSWERS` times. Each answer used to leave 87,472
/// bytes on its stack, and it died after 92.
fn native_responder_keeps_its_stack(native: End<'_>) {
    const EARLY: u32 = 20;
    const ANSWERS: u32 = 150;
    let root = hosts();
    let address = reserve_pair();
    let listening = listen(native, root.path(), address, "answer");
    let udp = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    udp.set_read_timeout(Some(IO_LIMIT)).unwrap();
    let mut early = 0;
    for number in 1..=ANSWERS {
        let id = format!("{number:08}");
        udp.send_to(format!("Q{id}").as_bytes(), address).unwrap();
        let mut answer = [0; 64];
        let received = udp
            .recv(&mut answer)
            .unwrap_or_else(|error| panic!("no answer to request {number} of {ANSWERS}: {error}"));
        assert_eq!(&answer[..received], format!("A{id}").as_bytes());
        if number == EARLY {
            early = listening.peak_stack();
        }
    }
    let late = listening.peak_stack();
    assert!(
        late < early + 85,
        "{early} KiB after {EARLY} answers, {late} KiB after {ANSWERS}: \
         no answer may leave its frames"
    );
    // Condition 1 of program section 6: between two requests the responder
    // waits for the next one, in one thread and without running.
    waiting_service::assert_waits_for_an_event(listening.running.0.id());
    listening.stop(libc::SIGTERM);
}

/// Durable invariant. MEASURED: for one native build of the example, a client's
/// output, with IDs and times masked, and both ends' exit, stderr and stop line,
/// in the four responder modes. Native and interpreted programs stand on each
/// end in turn. Four calls that cannot start give the same exit and output. On an
/// 8 MiB stack the native client makes 150 exchanges with the native responder,
/// and the responder's peak stack after 150 answers is what it was after 20, but
/// for less than one answer used to leave there.
/// CLAIMED: the probe builds natively and matches the interpreter on these
/// exchanges, over datagrams and over the stream, and serves on without growing.
/// GAP: one client at a time; the interpreter makes three exchanges at most. The
/// wake budget is not used up; effect traces and the nodes are not compared.
#[test]
fn datagram_probe_native_build_matches_the_interpreter() {
    let directory = tempfile::tempdir().unwrap();
    let executable = native_build(directory.path());
    let (native, interpreted) = (End::Native(&executable), End::Interpreted);
    let times = "wall_start_ns T\nmonotonic_elapsed_ns T\n";
    for (mode, arguments, exchanged) in [
        (
            "answer",
            ["2", "3", "3000", "10"],
            "send 1 1 #1\naccept 1 datagram 1 #1\nsend 2 1 #2\naccept 2 datagram 1 #2\n",
        ),
        (
            "drop 2",
            ["1", "4", "400", "10"],
            "send 1 1 #1\nsend 1 2 #2\nsend 1 3 #3\naccept 1 datagram 3 #3\n",
        ),
        (
            "replay",
            ["3", "3", "3000", "10"],
            "send 1 1 #1\naccept 1 datagram 1 #1\nsend 2 1 #2\ndrop #1\naccept 2 datagram 1 #2\n\
             send 3 1 #3\ndrop #2\naccept 3 datagram 1 #3\n",
        ),
        (
            "mute",
            ["1", "2", "300", "10"],
            "send 1 1 #1\nsend 1 2 #2\naccept 1 stream 2 #3\n",
        ),
    ] {
        for (responder, client, signal) in [
            (interpreted, interpreted, libc::SIGTERM),
            (native, native, libc::SIGTERM),
            (native, interpreted, libc::SIGINT),
            (interpreted, native, libc::SIGTERM),
        ] {
            assert_eq!(
                exchange(responder, client, mode, arguments, signal),
                format!("{exchanged}{times}"),
                "{mode}: {responder:?} asked by {client:?}"
            );
        }
    }
    let many = (1..=150)
        .map(|n| format!("send {n} 1 #{n}\naccept {n} datagram 1 #{n}\n"))
        .collect::<String>();
    let arguments = ["150", "3", "3000", "1"];
    assert_eq!(
        exchange(native, native, "answer", arguments, libc::SIGTERM),
        format!("{many}{times}")
    );
    assert_eq!(stopped_exchange(native, native), STOPPED_EXCHANGE);
    native_responder_keeps_its_stack(native);
    for (arguments, status) in [
        (&[][..], 2),
        (&["client"], 2),
        (&["responder", "x", "answer", "4"], 2),
        (&["client", "nobody", "47123", "1", "1", "10", "1"], 89),
    ] {
        for end in [interpreted, native] {
            let root = hosts();
            let done = end.command(root.path()).args(arguments).output().unwrap();
            assert_eq!(
                done.status.code(),
                Some(status),
                "{end:?} {arguments:?}: {done:?}"
            );
            assert!(
                done.stdout.is_empty() && done.stderr.is_empty(),
                "{end:?} {arguments:?}: {done:?}"
            );
        }
    }
}
