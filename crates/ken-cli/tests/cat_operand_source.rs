//! CAT-SYSTEM-IO-OPERAND-SOURCE: `Capability.System.Operand` on real files, in `ken run` and in a
//! native program.
//!
//! `count.ken` says what comes of each of its arguments as an operand. With `hold` it keeps the
//! newest 200 pieces of standard input.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const PROGRAM: &str = include_str!("fixtures/operand/count.ken");

/// The starter profile. It lets a program keep 1 MiB of octets.
const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// What the package asks for in one read, `piece_length` in its text.
const PIECE: usize = 4096;

/// A folder of this test with the catalog, the program and the files that it reads.
struct Place(tempfile::TempDir);

impl Place {
    fn new() -> Self {
        let folder = tempfile::tempdir_in("/tmp").expect("a folder");
        let place = Self(folder);
        let catalog = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog");
        symlink(
            catalog.canonicalize().expect("the catalog"),
            place.path("catalog"),
        )
        .expect("the catalog is found");
        let modules = place.path("modules");
        std::fs::create_dir(&modules).expect("a folder for modules");
        std::fs::set_permissions(&modules, PermissionsExt::from_mode(0o700)).expect("its mode");
        for (name, octets) in [
            ("program.ken", PROGRAM.as_bytes().to_vec()),
            ("profile.json", PROFILE.as_bytes().to_vec()),
            ("empty", Vec::new()),
            ("piece", vec![b'a'; PIECE]),
            ("more", vec![b'a'; PIECE + 1]),
            ("stop", b"!after this nothing is read".to_vec()),
        ] {
            std::fs::write(place.path(name), octets).expect("write a file of the test");
        }
        std::fs::create_dir(place.path("folder")).expect("a folder to read");
        place
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn ken(&self, subcommand: &str) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
        command
            .arg(subcommand)
            .arg(self.path("program.ken"))
            .env("KEN_MODULE_CACHE", self.path("modules"));
        command
    }

    fn native(&self) -> PathBuf {
        let folder = self.path("native");
        std::fs::create_dir(&folder).expect("a folder for the build");
        let mut build = self.ken("native-build");
        build.arg(&folder).arg(self.path("profile.json"));
        let built = self.end(build, Stdio::null());
        assert!(built.status.success(), "{}", text(&built.stderr));
        folder.join("ken-starter")
    }

    fn end(&self, mut command: Command, input: impl Into<Stdio>) -> Output {
        command
            .current_dir(self.0.path())
            .env_remove("RUST_MIN_STACK")
            .stdin(input)
            .output()
            .expect("the command runs")
    }
}

fn text(octets: &[u8]) -> String {
    String::from_utf8_lossy(octets).into_owned()
}

/// AC-1. Promise class: durable invariant.
///
/// MEASURED: a program with ten operands prints what each comes to, the same in `ken run` and
/// natively: files of no octet, of one piece and of one octet more, a step that stops, `-`, a
/// file that is missing, the empty name, a folder and a name under a file. CLAIMED: the answer
/// says apart what was read to the end, what the step stopped, what could not be opened and
/// what failed while it was read, and after each of them the next operand is read. THE GAP:
/// no real file here fails to close, so that arm is covered by the laws of
/// `Capability.System.OperandModel` only.
///
/// Promise class of the last line: durable invariant. MEASURED: the native program keeps the newest
/// 200 of 320 pieces with the starter profile. CLAIMED: the loop of `feed` gives up old
/// states: together with the pieces of a state from 64 turns ago they would pass the limit.
/// THE GAP: how many turns back a state is kept grows slowly with the length of the run.
#[test]
fn each_operand_has_its_answer() {
    let place = Place::new();
    let operands = [
        "empty", "piece", "more", "stop", "-", "missing", "", "folder", "piece/x", "piece",
    ];
    let expected = "end 0
end 4096
end 4097
stopped
end 2
unopened: No such file or directory
unopened: No such file or directory
failure after 0: Is a directory
unopened: Not a directory
end 4096
";
    std::fs::write(place.path("input"), b"ab").expect("the input");
    let input = || File::open(place.path("input")).expect("the input");

    let mut run = place.ken("run");
    run.arg("--").args(operands);
    let interpreted = place.end(run, input());
    assert_eq!(text(&interpreted.stdout), expected, "ken run");
    assert!(interpreted.status.success());

    let native = place.native();
    let mut counts = Command::new(&native);
    counts.args(operands);
    let counted = place.end(counts, input());
    assert_eq!(text(&counted.stdout), expected, "native");
    assert!(counted.status.success());

    std::fs::write(place.path("long"), vec![b'a'; 320 * PIECE]).expect("the long input");
    let mut holds = Command::new(&native);
    holds.arg("hold");
    let held = place.end(holds, File::open(place.path("long")).expect("it opens"));
    assert_eq!(
        (text(&held.stdout).as_str(), held.status.code()),
        ("holds 200\n", Some(0)),
        "{}",
        text(&held.stderr)
    );
}
