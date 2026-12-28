//! RT-CONSOLE-READ-TAKES-NO-MORE-THAN-IT-RETURNS: a read of standard input takes from the
//! system the octets that it returns, and no more.
//!
//! `spec/30-surface/36-effects.md` section 2.1 states the rule. One Ken program,
//! `fixtures/console_reads.ken`, reads as `ken run` and as a native artifact. Every input is
//! a real descriptor, shared with another reader or longer than 8192 octets: a shorter one
//! that nobody shares looks the same if a reader takes too much.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::io::Write;
use std::os::fd::OwnedFd;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

const RESOURCE_PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

const LANES: [&str; 2] = ["interpreted", "native"];

fn program() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/console_reads.ken")
}

/// The program in one of the lanes, built once.
fn lane(name: &str) -> Command {
    static BUILT: OnceLock<PathBuf> = OnceLock::new();
    let artifact = BUILT.get_or_init(|| {
        let build = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR"))
            .unwrap()
            .keep();
        let profile = build.join("profile.json");
        std::fs::write(&profile, RESOURCE_PROFILE).unwrap();
        let built = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("native-build")
            .args([&program(), &build.join("native"), &profile])
            .output()
            .unwrap();
        let errors = String::from_utf8_lossy(&built.stderr);
        assert!(built.status.success(), "{errors}");
        PathBuf::from(String::from_utf8(built.stdout).unwrap().trim())
    });
    if name == "native" {
        return Command::new(artifact);
    }
    let mut interpreted = Command::new(env!("CARGO_BIN_EXE_ken"));
    interpreted.arg("run").arg(program()).arg("--");
    interpreted
}

/// What the program writes when it reads once for each of `limits`, and then starts a
/// child that copies the rest if `child` is set.
fn reads(lane_name: &str, input: Stdio, limits: &[usize], child: bool) -> String {
    run(lane(lane_name).stdin(input), limits, child)
}

fn run(command: &mut Command, limits: &[usize], child: bool) -> String {
    let limits = limits.iter().map(|limit| "x".repeat(*limit));
    let output = command
        .arg(if child { "cc" } else { "c" })
        .args(limits)
        .output()
        .unwrap();
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{:?} {errors}", output.status);
    String::from_utf8(output.stdout).unwrap()
}

/// 35,000 octets, all lines different.
fn text() -> String {
    (0..5000).map(|n| format!("{n:06}\n")).collect()
}

/// The text as a file and as a pipe without a writer. A copy of either shares its place.
fn inputs() -> [(&'static str, File); 2] {
    let mut file = tempfile::tempfile().unwrap();
    file.write_all(text().as_bytes()).unwrap();
    std::io::Seek::rewind(&mut file).unwrap();
    let (reader, mut writer) = std::io::pipe().unwrap();
    // A pipe has room for 64 KiB.
    writer.write_all(text().as_bytes()).unwrap();
    [("file", file), ("pipe", File::from(OwnedFd::from(reader)))]
}

fn copy(input: &File) -> Stdio {
    Stdio::from(input.try_clone().unwrap())
}

/// The parts of the text with these lengths, as the program writes them.
fn parts(lengths: &[usize]) -> String {
    let text = text();
    let mut rest = &text[..];
    let mut written = String::new();
    for length in lengths {
        let (part, more) = rest.split_at(*length);
        written += &format!("{part}|");
        rest = more;
    }
    written
}

/// Promise class: compatibility vector (Linux).
///
/// MEASURED: in both lanes, two runs that share a file or a pipe and read 7 octets each.
/// CLAIMED: the second gets what follows what the first got. THE GAP: the language allows a
/// read to give fewer octets. The counts hold because all of the input is there before a
/// program starts, and Linux then gives as many as were asked for. The runs follow each
/// other; no two read at the same time.
#[test]
fn a_program_leaves_the_next_one_what_it_did_not_read() {
    for name in LANES {
        for (kind, input) in inputs() {
            let two = [(); 2].map(|()| reads(name, copy(&input), &[7], false));
            assert_eq!(two.concat(), parts(&[7, 7]), "{name}, {kind}");
        }
    }
}

/// Promise class: compatibility vector (Linux).
///
/// MEASURED: in both lanes, a program that reads 3 and 7 octets of a file or a pipe and then
/// starts `cat` with the same input. CLAIMED: the child gets all the rest. THE GAP: the
/// language allows a read to give fewer octets. The counts hold because all of the input is
/// there before the program starts. One kind of child.
#[test]
fn a_child_reads_on_where_the_program_stopped() {
    for name in LANES {
        for (kind, input) in inputs() {
            let given = reads(name, copy(&input), &[3, 7], true);
            let wanted = parts(&[3, 7]) + &text()[10..];
            assert!(given == wanted, "{name}, {kind}: {} octets", given.len());
        }
    }
}

/// Promise class: compatibility vector (Linux).
///
/// MEASURED: in both lanes, reads of 3000 octets over octet 8192 of a file and of a full
/// pipe, and one of 40,000 of what is left. CLAIMED: on Linux a read is short only where the
/// system has no more. THE GAP: the language allows a read to give fewer octets, so a reader
/// that stops at octet 8192 keeps its rules, and only these counts show it. They hold because
/// all of the input is there before the program starts.
#[test]
fn a_read_is_not_cut_at_a_buffer() {
    let limits = [3000, 3000, 3000, 3000, 40_000, 5];
    let wanted = parts(&[3000, 3000, 3000, 3000, 23_000]) + "end|";
    for name in LANES {
        for (kind, input) in inputs() {
            let given = reads(name, copy(&input), &limits, false);
            let lengths: Vec<usize> = given.split('|').map(str::len).collect();
            assert!(given == wanted, "{name}, {kind}: {lengths:?}");
        }
    }
}

/// Promise class: durable invariant.
///
/// MEASURED: in both lanes, a read of 2 octets, one of 0 and one of 2, where standard input
/// is closed, open for writing only, at its end, and a folder. CLAIMED: the first three read
/// as empty, a folder answers an error, and a read of 0 octets gives none. THE GAP: both
/// lanes open `/dev/null` in place of a closed descriptor when they start, so no read
/// here meets a closed one. The one open for writing only gives the host the same error.
#[test]
fn an_input_that_gives_nothing_answers_as_through_the_library() {
    let open = |path| Stdio::from(File::open(path).unwrap());
    for name in LANES {
        let mut closed = lane(name);
        // SAFETY: `close` may be called between fork and exec.
        unsafe {
            closed
                .stdin(Stdio::null())
                .pre_exec(|| match libc::close(0) {
                    0 => Ok(()),
                    _ => Err(std::io::Error::last_os_error()),
                });
        }
        let write_only = File::options().write(true).open("/dev/null").unwrap();
        let limits = [2, 0, 2];
        let given = [
            run(&mut closed, &limits, false),
            reads(name, Stdio::from(write_only), &limits, false),
            reads(name, open("/dev/null"), &limits, false),
            reads(name, open("/"), &limits, false),
        ];
        let wanted = ["end||end|", "end||end|", "end||end|", "error||error|"];
        assert_eq!(given, wanted, "{name}");
    }
}
