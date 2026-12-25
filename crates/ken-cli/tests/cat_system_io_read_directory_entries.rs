//! `Capability.System.IO.readDirectoryEntries` on a real host, in both lanes.
//!
//! The fixture prints how the read ended, then each entry's name in the order
//! it was given. Its second argument has one octet for each doubling of the
//! bound, so `""` allows one read, `"x"` two and `"xx"` four.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

// Locally `ken run` of the fixture took 2 to 5 s, checking included, and the
// native build 77 s. A shared CI runner is slower.
const RUN: Duration = Duration::from_secs(120);

const RESOURCE_PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

const KEN: &str = env!("CARGO_BIN_EXE_ken");

/// How many entries the large directory has. A kernel record for an 8-octet
/// name takes 32 octets and one read returns at most 32768 octets of records
/// (`spec/30-surface/38-ffi-io.md` section 1.14.2), so 1100 entries take at
/// least two reads.
const MANY: usize = 1100;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/read_directory_entries.ken")
}

/// The fixture's native program, in `directory`.
fn native(directory: &Path) -> PathBuf {
    let profile = directory.join("profile.json");
    std::fs::write(&profile, RESOURCE_PROFILE).unwrap();
    let built = Command::new(KEN)
        .arg("native-build")
        .args([&fixture(), &directory.join("native"), &profile])
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    PathBuf::from(String::from_utf8(built.stdout).unwrap().trim())
}

/// How the read ended, and the names, in the order printed.
fn read(lane: &str, artifact: &Path, root: &Path, args: &[&str]) -> (String, Vec<String>) {
    let mut command = if lane == "native" {
        Command::new(artifact)
    } else {
        let mut command = Command::new(KEN);
        command.arg("run").arg(fixture()).arg("--");
        command
    };
    let out = tempfile::tempdir_in("/tmp").unwrap();
    let started = Instant::now();
    let mut child = command
        .args(args)
        .current_dir(root)
        .stdout(File::create(out.path().join("stdout")).unwrap())
        .stderr(File::create(out.path().join("stderr")).unwrap())
        .spawn()
        .unwrap();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > RUN {
            let _ = child.kill();
            let _ = child.wait();
            panic!("{lane} {args:?} exceeded {RUN:?}");
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let stdout = std::fs::read_to_string(out.path().join("stdout")).unwrap();
    let stderr = std::fs::read_to_string(out.path().join("stderr")).unwrap();
    assert!(status.success(), "{lane} {args:?}: {status:?}; {stderr}");
    let mut lines = stdout.lines().map(str::to_owned);
    let ending = lines.next().expect("the first line says how it ended");
    (ending, lines.collect())
}

/// The names in `directory` in the host's order, which `read_dir` keeps.
fn host_order(directory: &Path) -> Vec<String> {
    std::fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect()
}

/// Promise class: durable invariant (the package's contract).
///
/// MEASURED: in both lanes, the ending and the names printed for a directory
/// that takes at least two kernel reads, under bounds of one, two, four and
/// 65536 reads; for a small and an empty directory; and for a directory that
/// has been closed. CLAIMED: only a read that reaches the end is `listed`, and
/// it has every name once, in the host's order. A bound that runs out is
/// `exceeded` with the names read so far, also when all have been read but the
/// host has not yet reported the end. A failed read is `unreadable` with its
/// error. THE GAP: on this host the failure is that of the first read, so it
/// has no names before it; the test file of the same name in `ken-interp`
/// answers the reads by hand, and fails a later one.
#[test]
fn only_a_read_to_the_end_is_listed() {
    // Inside the checkout, so the program resolves the catalog.
    let build = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let artifact = native(build.path());
    let root = tempfile::tempdir_in("/tmp").unwrap();
    for directory in ["many", "few", "none"] {
        std::fs::create_dir(root.path().join(directory)).unwrap();
    }
    for i in 0..MANY {
        File::create(root.path().join(format!("many/f{i:07}"))).unwrap();
    }
    for name in ["a", ".b"] {
        File::create(root.path().join("few").join(name)).unwrap();
    }
    let many = host_order(&root.path().join("many"));
    assert_eq!(many.len(), MANY);
    let few = host_order(&root.path().join("few"));
    let rows: [(&[&str], &str, &[String]); 6] = [
        (&["many", "x"], "exceeded", &many),
        (&["many", "xx"], "listed", &many),
        (&["many", "xxxxxxxxxxxxxxxx"], "listed", &many),
        (&["few", "x"], "listed", &few),
        (&["none", ""], "listed", &[]),
        (&["few", "x", "closed"], "unreadable Closed", &[]),
    ];
    let mut wrong = Vec::new();
    for lane in ["interpreted", "native"] {
        for (args, ending, names) in &rows {
            let found = read(lane, &artifact, root.path(), args);
            if (found.0.as_str(), found.1.as_slice()) != (*ending, *names) {
                let count = found.1.len();
                wrong.push(format!("{lane} {args:?}: {} with {count} names", found.0));
            }
        }
        // One read returns some of the names, and how many is the host's choice.
        let (ending, names) = read(lane, &artifact, root.path(), &["many", ""]);
        let count = names.len();
        if ending != "exceeded" || count == 0 || count == MANY || !many.starts_with(&names) {
            wrong.push(format!("{lane} one read: {ending} with {count} names"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
