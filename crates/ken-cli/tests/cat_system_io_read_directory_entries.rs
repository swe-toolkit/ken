//! `Capability.System.IO.readDirectoryEntries` on a real host, in both lanes,
//! and `readDirectoryBatch` of a directory that is removed while it is open.
//!
//! The first fixture prints how the read ended, then each entry's name in the
//! order it was given. Its second argument has one octet for each doubling of
//! the bound, so `""` allows one read, `"x"` two and `"xx"` four.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

// Locally `ken run` of the first fixture took 2 to 5 s, checking included, and the
// native build 77 s. A shared CI runner is slower.
const RUN: Duration = Duration::from_secs(120);

const RESOURCE_PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

const KEN: &str = env!("CARGO_BIN_EXE_ken");

/// How many entries the large directory has. A kernel record for an 8-octet
/// name takes 32 octets and one read returns at most 32768 octets of records
/// (`spec/30-surface/38-ffi-io.md` section 1.14.2), so 1100 entries take at
/// least two reads.
const MANY: usize = 1100;

const ENTRIES: &str = "tests/fixtures/read_directory_entries.ken";
const REMOVED: &str = "tests/fixtures/read_removed_directory.ken";

fn source(fixture: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(fixture)
}

/// The fixture's native program, in `directory`.
fn native(fixture: &str, directory: &Path) -> PathBuf {
    let profile = directory.join("profile.json");
    std::fs::write(&profile, RESOURCE_PROFILE).unwrap();
    let built = Command::new(KEN)
        .arg("native-build")
        .args([&source(fixture), &directory.join("native"), &profile])
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    PathBuf::from(String::from_utf8(built.stdout).unwrap().trim())
}

fn command(fixture: &str, lane: &str, artifact: &Path) -> Command {
    if lane == "native" {
        Command::new(artifact)
    } else {
        let mut command = Command::new(KEN);
        command.arg("run").arg(source(fixture)).arg("--");
        command
    }
}

/// Waits until `done` gives an answer, and kills the program if it takes too
/// long.
fn wait<T>(child: &mut Child, what: &str, mut done: impl FnMut(&mut Child) -> Option<T>) -> T {
    let started = Instant::now();
    loop {
        if let Some(answer) = done(child) {
            return answer;
        }
        if started.elapsed() > RUN {
            let _ = child.kill();
            let _ = child.wait();
            panic!("{what} exceeded {RUN:?}");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// How the read ended, and the names, in the order printed.
fn read(lane: &str, artifact: &Path, root: &Path, args: &[&str]) -> (String, Vec<String>) {
    let out = tempfile::tempdir_in("/tmp").unwrap();
    let mut child = command(ENTRIES, lane, artifact)
        .args(args)
        .current_dir(root)
        .stdout(File::create(out.path().join("stdout")).unwrap())
        .stderr(File::create(out.path().join("stderr")).unwrap())
        .spawn()
        .unwrap();
    let status = wait(&mut child, &format!("{lane} {args:?}"), |child| {
        child.try_wait().unwrap()
    });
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
    let artifact = native(ENTRIES, build.path());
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

/// What the second fixture says about `path` when it is started in `directory`
/// and `meanwhile` runs before it opens anything.
fn read_twice(
    lane: &str,
    artifact: &Path,
    directory: &Path,
    path: &str,
    meanwhile: impl FnOnce(),
) -> String {
    let out = tempfile::tempdir_in("/tmp").unwrap();
    let stdout = out.path().join("stdout");
    let mut child = command(REMOVED, lane, artifact)
        .arg(path)
        .current_dir(directory)
        .stdin(Stdio::piped())
        .stdout(File::create(&stdout).unwrap())
        .spawn()
        .unwrap();
    let said = || std::fs::read_to_string(&stdout).unwrap();
    let ready = wait(&mut child, lane, |child| {
        let ended = child.try_wait().unwrap().is_some();
        (ended || said() == "ready\n").then_some(!ended)
    });
    assert!(ready, "{lane}: ended before it was ready: {}", said());
    meanwhile();
    child.stdin.take().unwrap().write_all(b"\n").unwrap();
    let status = wait(&mut child, lane, |child| child.try_wait().unwrap());
    let said = said();
    assert!(status.success(), "{lane} {path}: {status:?}; {said}");
    said["ready\n".len()..].to_owned()
}

/// Promise class: durable invariant (spec 38 §1.14.2).
///
/// MEASURED: in both lanes, two reads of the directory that the program was
/// started in and holds, after it and its file were removed, and without that;
/// and an open of a name that is not there. CLAIMED: a held directory is at its
/// end once it has been removed, and an open of a missing one is still
/// refused. THE GAP: the program opens it again through the handle that it has
/// held from its start; the rows in `ken-host` remove a directory after the
/// open that is read from, and after a first batch.
#[test]
fn a_directory_removed_while_held_is_at_its_end() {
    let build = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let artifact = native(REMOVED, build.path());
    let mut wrong = Vec::new();
    for lane in ["interpreted", "native"] {
        for (path, removed, expected) in [
            (".", false, "opened; entries; end\n"),
            (".", true, "opened; end; end\n"),
            ("gone", false, "refused NotFound\n"),
        ] {
            let root = tempfile::tempdir_in("/tmp").unwrap();
            let directory = root.path().join("d");
            std::fs::create_dir(&directory).unwrap();
            File::create(directory.join("f")).unwrap();
            let found = read_twice(lane, &artifact, &directory, path, || {
                if removed {
                    std::fs::remove_dir_all(&directory).unwrap();
                }
            });
            if found != expected {
                wrong.push(format!("{lane} {path}, removed {removed}: {found}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
