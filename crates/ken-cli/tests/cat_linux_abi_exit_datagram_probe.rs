//! Subprocess R5 and R5b on the actual CLI interpreter path.
#![cfg(target_os = "linux")]

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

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
