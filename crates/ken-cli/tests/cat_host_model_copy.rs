//! CAT-HOST-MODEL: a program that copies a file to standard output, with the proof that it does.
//!
//! `copy_file.ken` is the program, and `copy_file_proof.ken` is the rest of the same source: two
//! theorems about `main`, stated with `Capability.System.HostModel`. The same program runs here on
//! real files.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const PROGRAM: &str = include_str!("fixtures/host_model/copy_file.ken");
const PROOF: &str = include_str!("fixtures/host_model/copy_file_proof.ken");

// The longest command here took 32 s on a busy shared machine.
const LIMIT: Duration = Duration::from_secs(600);

const NATIVE_STACK_BYTES: usize = 8 * 1024 * 1024;

/// A folder of this test, with the catalog and a folder for checked modules, so that the imports
/// are checked once.
struct Place(tempfile::TempDir);

/// Standard output, standard error and the exit code.
type Ended = (Vec<u8>, String, Option<i32>);

impl Place {
    fn new() -> Self {
        let folder = tempfile::tempdir_in("/tmp").expect("a folder");
        let catalog = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog");
        symlink(
            catalog.canonicalize().expect("the catalog"),
            folder.path().join("catalog"),
        )
        .expect("the catalog is found");
        let modules = folder.path().join("modules");
        std::fs::create_dir(&modules).expect("a folder for modules");
        std::fs::set_permissions(&modules, PermissionsExt::from_mode(0o700)).expect("its mode");
        Self(folder)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn write(&self, name: &str, octets: impl AsRef<[u8]>) -> PathBuf {
        let path = self.path(name);
        std::fs::write(&path, octets).expect("write a file of the test");
        path
    }

    fn ken(&self, subcommand: &str) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
        command
            .arg(subcommand)
            .env("KEN_MODULE_CACHE", self.path("modules"));
        command
    }

    fn end(&self, mut command: Command, output: Option<&str>) -> Ended {
        let (out, err) = (self.path("out"), self.path("err"));
        let stdout = match output {
            Some(device) => File::options().write(true).open(device),
            None => File::create(&out),
        };
        command
            .current_dir(self.0.path())
            .env_remove("RUST_MIN_STACK")
            .stdin(Stdio::null())
            .stdout(stdout.expect("standard output"))
            .stderr(File::create(&err).expect("standard error"));
        let started = Instant::now();
        let mut child = command.spawn().expect("the command starts");
        let status = loop {
            if let Some(status) = child.try_wait().expect("its state") {
                break status;
            }
            if started.elapsed() > LIMIT {
                let _ = child.kill();
                let _ = child.wait();
                panic!("{command:?} exceeded {LIMIT:?}");
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        eprintln!("{:?} (watchdog {LIMIT:?})", started.elapsed());
        let written = match output {
            Some(_) => Vec::new(),
            None => std::fs::read(&out).expect("what it wrote"),
        };
        let messages = std::fs::read(&err).expect("its messages");
        let messages = String::from_utf8_lossy(&messages).into_owned();
        (written, messages, status.code())
    }

    fn check(&self, source: &str) -> Ended {
        let mut command = self.ken("check");
        command.arg(self.write("program.ken", source));
        self.end(command, None)
    }

    /// The files that a native build of `source` leaves.
    fn build(&self, name: &str, source: &str) -> Vec<(String, Vec<u8>)> {
        let region = serde_json::json!({
            "nodes": 131072, "words": 262144, "data_bytes": 1048576,
            "native_int_limbs": 65536,
        });
        let profile = serde_json::json!({
            "stack": { "bytes": NATIVE_STACK_BYTES },
            "runtime": { "invocation_epochs": u64::MAX },
            "call_events": { "event_generations": u64::MAX, "live_pending_slots": 64 },
            "invocation": region,
            "persistent": region,
        });
        let profile = self.write("profile.json", profile.to_string());
        // The same file name for both programs, so that nothing else can differ.
        let source = self.write("program.ken", source);
        let folder = self.path(name);
        std::fs::create_dir(&folder).expect("a folder for the build");
        let mut command = self.ken("native-build");
        command.arg(source).arg(&folder).arg(profile);
        let (_, messages, code) = self.end(command, None);
        assert_eq!(code, Some(0), "{messages}");
        let mut files: Vec<_> = std::fs::read_dir(&folder)
            .expect("the build")
            .map(|entry| {
                let entry = entry.expect("a file of the build");
                let octets = std::fs::read(entry.path()).expect("its octets");
                (entry.file_name().into_string().expect("its name"), octets)
            })
            .collect();
        files.sort();
        files
    }
}

fn proved() -> String {
    format!("{PROGRAM}\n{PROOF}")
}

/// Nothing, less than one read, exactly one, one octet more, and several. The program reads at most
/// 4096 octets at once.
fn files() -> [(&'static str, Vec<u8>); 5] {
    let octets = |count: usize| (0..count).map(|at| (at * 31 % 256) as u8).collect();
    [
        ("empty", Vec::new()),
        ("line", b"one line\n".to_vec()),
        ("piece", octets(4096)),
        ("more", octets(4097)),
        ("pieces", octets(20_000)),
    ]
}

/// Each file is copied whole, and a missing one, a folder and a full device give the code 1.
fn assert_rows(place: &Place, program: &dyn Fn() -> Command) {
    let run = |operand: &str, output: Option<&str>| {
        let mut command = program();
        command.arg(operand);
        place.end(command, output)
    };
    for (name, octets) in files() {
        place.write(name, &octets);
        let (written, messages, code) = run(name, None);
        assert!(written == octets, "{name}: {} octets", written.len());
        assert_eq!((messages.as_str(), code), ("", Some(0)), "{name}");
    }
    std::fs::create_dir_all(place.path("folder")).expect("a folder");
    for (name, output) in [
        ("missing", None),
        ("folder", None),
        ("pieces", Some("/dev/full")),
    ] {
        let (written, messages, code) = run(name, output);
        assert_eq!(
            (written.as_slice(), messages.as_str(), code),
            (&[][..], "", Some(1)),
            "{name}"
        );
    }
}

/// AC-2. Promise class: durable invariant.
///
/// MEASURED: `ken check` takes the program with its proof. CLAIMED: for every content, and however
/// many octets each read and each write takes, `main` writes the whole file if the host refuses
/// nothing, and it never reports success for less. THE GAP: the theorems speak of a host that
/// answers as the model does; that this one does is in the rows on real files.
#[test]
fn the_program_is_proved() {
    let (_, messages, code) = Place::new().check(&proved());
    assert_eq!((messages.as_str(), code), ("", Some(0)));
}

/// AC-2, mutation. Promise class: durable invariant.
///
/// MEASURED: three programs with one fault each, and the proof unchanged, are refused by the
/// kernel. CLAIMED: the theorems notice a piece that is written twice, a failed write that is taken
/// for a good one, and a bound that is taken for the end. THE GAP: a program cannot leave out a
/// close, because only a bracket opens a file; that a bracket closes is a law of the
/// prelude.
#[test]
fn a_program_with_a_fault_is_not_proved() {
    let place = Place::new();
    let write = "(host_console ReadOnly (Result IOError Unit) (write ConsoleStream.Stdout octets))";
    let twice = format!(
        "(host_bind ReadOnly (Result IOError Unit) (Result IOError Unit) {write} (λ_. {write}))"
    );
    for (fault, from, to) in [
        ("a piece is written twice", write, twice.as_str()),
        (
            "a failed write is taken for a good one",
            "Err _ ↦ Done Unit Bool False;",
            "Err _ ↦ Again Unit Bool MkUnit;",
        ),
        (
            "the bound is taken for the end",
            "Again _ ↦ ResourceBodyOk Unit Bool False",
            "Again _ ↦ ResourceBodyOk Unit Bool True",
        ),
    ] {
        assert_eq!(PROGRAM.matches(from).count(), 1, "{fault}: its place");
        let program = PROGRAM.replace(from, to);
        let (_, messages, code) = place.check(&program);
        assert_eq!((messages.as_str(), code), ("", Some(0)), "{fault}: alone");
        let (_, messages, code) = place.check(&format!("{program}\n{PROOF}"));
        assert_eq!(code, Some(1), "{fault}: {messages}");
        assert!(
            messages.contains("KernelRejected { error: TypeMismatch"),
            "{fault}: {messages}"
        );
    }
}

/// AC-3. Promise class: durable invariant.
///
/// MEASURED: `ken run` of the program on five real files, one of them empty, on a missing one and a
/// folder, and with a full device as standard output. CLAIMED: it does what the model
/// says for these worlds. THE GAP: how many octets a read takes here is the host's choice.
#[test]
fn the_program_copies_real_files() {
    let place = Place::new();
    let source = place.write("program.ken", PROGRAM);
    assert_rows(&place, &|| {
        let mut command = place.ken("run");
        command.arg(&source).arg("--");
        command
    });
}

/// AC-4. Promise class: durable invariant.
///
/// MEASURED: the files of a native build, with the proof in the source and without it, and the
/// rows on real files with the built program. CLAIMED: the package leaves nothing in a native
/// program. THE GAP: one program; what it imports for running is the same in both.
#[test]
fn the_proof_leaves_nothing_in_the_native_program() {
    let place = Place::new();
    let bare = place.build("bare", PROGRAM);
    let with_proof = place.build("proved", &proved());
    let names = |files: &[(String, Vec<u8>)]| -> Vec<String> {
        files.iter().map(|(name, _)| name.clone()).collect()
    };
    assert_eq!(names(&bare), names(&with_proof));
    for ((name, without), (_, with)) in bare.iter().zip(&with_proof) {
        assert!(without == with, "{name} differs");
    }
    let program = place.path("proved").join("ken-starter");
    assert_rows(&place, &|| {
        let mut command = Command::new(&program);
        command.env_remove("KEN_HOST_OBSERVATION_PATH");
        command
    });
}
