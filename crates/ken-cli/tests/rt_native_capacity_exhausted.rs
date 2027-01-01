//! RT-NATIVE-CAPACITY-EXHAUSTED-DIAGNOSTIC: a native program that runs out of a
//! declared resource says so, and ends so that its caller can tell it from the
//! program's own exit code.
//!
//! **Source.** `spec/40-runtime/44-capacity.md` section 2.
//!
//! **Promise classes.** That the line names the resource, its limit and the request,
//! and that the end is a signal, are durable invariants. The words of the line are a
//! normative compatibility vector, since people and scripts read them.
//!
//! **MEASURED:** how programs on a profile of 65,536 nodes end, and what they have
//! written by then: with little to do, with a right answer of `Failure 1`, and with too
//! much to do; observed, not observed, and with an observation that cannot be written;
//! with the fault in a library; refused before they start; and stopped because the
//! runtime refuses a call. **CLAIMED:** whatever limit a program reaches, its caller
//! learns it from the end and a person from the line. **GAP:** no program here reaches
//! the limits of octets, generations or slots; those use the same record. No generated
//! code hands over a ticket that is refused, so the row for that links a forged one.
//! That no core file is written is seen only where the system would write one.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

#[path = "support/native_library.rs"]
mod native_library;

use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use ken_host::{
    CapacityExhaustedV1, CapacityResourceV1, CapacityScopeV1, SelectedCallIntegrityFaultV1,
    TerminalErrorV1,
};
use native_library::{Folder, Library, PROFILE};

const SIGABRT: i32 = 6;

/// Writes a line to each output, and then adds up the octets of its argument: a sum
/// above 97 is a success, and a smaller one is the program's own `Failure 1`.
const SUMS: &str = r#"
fn total (octets : List UInt8) (sum : Int) : Int = match octets {
  Nil ↦ sum; Cons octet rest ↦ total rest (add_int sum (uint8_to_int octet)) }

fn judged (words : List Bytes) : ExitCode = match words {
  Nil ↦ ExitCode.Failure 74;
  Cons word _ ↦ match leq_int (total (bytes_to_list word) (0 : Int)) (97 : Int) {
    True ↦ ExitCode.Failure 1; False ↦ ExitCode.Success } }

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  match input { MkProcessInput words _ _ ↦
    host_bind FullAccess (Result IOError Unit) ExitCode
      (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout b"begun\n"))
      (λ_. host_bind FullAccess (Result IOError Unit) ExitCode
        (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stderr b"beside\n"))
        (λ_. host_pure FullAccess ExitCode (judged words))) }
"#;

fn profile() -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE)).unwrap()
}

/// `SUMS` built for a profile, in a folder of its own.
struct Program(Folder);

impl Program {
    fn on(profile: &str) -> Self {
        let folder = Folder::new(&[]);
        folder.write_program(SUMS);
        folder.write("profile.json", profile);
        let mut command = folder.ken();
        command.args(["main.ken", "out", "profile.json"].map(|name| folder.path(name)));
        let built = command.output().unwrap();
        assert!(built.status.success(), "{built:?}");
        Self(folder)
    }

    /// Links the program's object and starter with a C source that stands between
    /// them and `wrapped` of the runtime, in place of the program.
    fn wrap(&self, wrapped: &str, source: &str) {
        self.0.write("out/wrapper.c", source);
        let archive = std::env::var_os("KEN_RUNTIME_SUPPORT_STATICLIB")
            .expect("the test runner supplies the runtime support archive");
        let linked = Command::new("cc")
            .args(["-w", "-Wl,--gc-sections"])
            .arg(format!("-Wl,--wrap={wrapped}"))
            .args(
                ["ken-entrypoint.o", "ken-entrypoint-main.c", "wrapper.c"]
                    .map(|name| self.0.path("out").join(name)),
            )
            .arg(archive)
            .args(["-ldl", "-lpthread", "-lm", "-o"])
            .arg(self.starter())
            .output()
            .unwrap();
        assert!(linked.status.success(), "{linked:?}");
    }

    fn starter(&self) -> PathBuf {
        self.0.path("out/ken-starter")
    }

    /// Runs the program from a shell that does `before` first.
    fn after(&self, before: &str, argument: &str, observation: Option<&Path>) -> Output {
        let mut command = Command::new("/bin/sh");
        command
            .arg("-c")
            .arg(format!("{before}\nexec \"$0\" \"$1\""))
            .arg(self.starter())
            .arg(argument)
            .current_dir(self.0 .0.path())
            .env_clear()
            .stdin(Stdio::null());
        if let Some(path) = observation {
            command.env("KEN_HOST_OBSERVATION_PATH", path);
        }
        command.output().unwrap()
    }

    fn run(&self, argument: &str) -> Output {
        self.after("", argument, None)
    }
}

/// How the program ends when it says `line`, and that it lost nothing it had written.
#[track_caller]
fn ran_out(run: &Output, stdout: &str, stderr: &str) {
    assert_eq!(run.status.code(), None, "{run:?}");
    assert_eq!(run.status.signal(), Some(SIGABRT), "{run:?}");
    assert!(!run.status.core_dumped(), "{run:?}");
    assert_eq!(String::from_utf8_lossy(&run.stdout), stdout);
    assert_eq!(String::from_utf8_lossy(&run.stderr), stderr);
}

/// AC-1, AC-2, and the rows of `evt_269kz4yr84sqf` on the signal and the record.
#[test]
fn a_program_that_runs_out_says_so_and_ends_by_a_signal() {
    let program = Program::on(&profile());
    // 100,000 octets make more than 65,536 nodes.
    let long = "b".repeat(100_000);
    for (argument, code) in [("b", 0), ("!", 1)] {
        let run = program.run(argument);
        assert_eq!(run.status.code(), Some(code), "{argument}: {run:?}");
        assert_eq!(run.stdout, b"begun\n", "{argument}: {run:?}");
        assert_eq!(run.stderr, b"beside\n", "{argument}: {run:?}");
    }
    let interpreted = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(program.0.path("main.ken"))
        .args(["--", &long])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(interpreted.status.success(), "{interpreted:?}");

    let full = CapacityExhaustedV1 {
        scope: CapacityScopeV1::Persistent,
        resource: CapacityResourceV1::Nodes,
        limit: 65_536,
        requested: 65_537,
    };
    let stderr = "beside\n\
        ken native trap: capacity exhausted: persistent nodes: limit 65536, requested 65537\n";
    ran_out(&program.run(&long), "begun\n", stderr);

    let observation = program.0.path("observation");
    ran_out(
        &program.after("", &long, Some(&observation)),
        "begun\n",
        stderr,
    );
    let trace = std::fs::read(&observation).unwrap();
    let trace = ken_host::decode_linked_effect_trace(&trace).unwrap();
    assert_eq!(trace.terminal_value, ken_host::CAPACITY_EXHAUSTED_STATUS_V1);
    assert_eq!(
        trace.terminal_error,
        Some(TerminalErrorV1::CapacityExhausted(full))
    );
    assert_eq!(trace.effect_trace.len(), 2, "{trace:?}");

    // `/dev/full` opens, and takes nothing.
    let refused = Path::new("/dev/full");
    ran_out(&program.after("", &long, Some(refused)), "begun\n", stderr);
    // A shell hands an ignored signal on to what it starts.
    ran_out(
        &program.after("trap '' ABRT", &long, None),
        "begun\n",
        stderr,
    );
    ran_out(
        &program.after("ulimit -c unlimited 2> /dev/null", &long, None),
        "begun\n",
        stderr,
    );
}

/// The runtime's own check of a call stops a program in the same way. Where the program
/// runs out, the wrapper hands the runtime a ticket that it never issued.
#[test]
fn a_program_whose_call_is_refused_says_so_and_ends_by_a_signal() {
    let program = Program::on(&profile());
    program.wrap(
        "ken_activation_v1_record_region_capacity",
        "#include <stdint.h>
long long ken_selected_call_v1_consume(const void *, const void *, uint64_t, uint64_t);
long long __wrap_ken_activation_v1_record_region_capacity(
    const void *services, uint64_t tag, uint64_t table, uint64_t need) {
    static const uint64_t never_issued[8];
    return ken_selected_call_v1_consume(services, never_issued, 0, 0);
}
",
    );
    let run = program.run("b");
    assert!(run.status.success(), "{run:?}");
    let observation = program.0.path("observation");
    let run = program.after("", &"b".repeat(100_000), Some(&observation));
    ran_out(
        &run,
        "begun\n",
        "beside\nken native trap: selected call refused: wrong activation\n",
    );
    let trace = std::fs::read(&observation).unwrap();
    let trace = ken_host::decode_linked_effect_trace(&trace).unwrap();
    assert_eq!(
        trace.terminal_error,
        Some(TerminalErrorV1::SelectedCallIntegrity(
            SelectedCallIntegrityFaultV1::WrongActivation
        ))
    );
}

/// A library hands each failure of its own on as one number, and the record of what
/// ran out is beside it. So the end is the one of the same program in one graph.
#[test]
fn a_library_that_runs_out_ends_the_program_in_the_same_way() {
    let library = "fn twice (left : Nat) (out : Nat) : Nat = match left {
  Zero ↦ out; Suc less ↦ twice less (Suc (Suc out)) }
fn levels (left : Nat) (out : Nat) : Nat = match left {
  Zero ↦ out; Suc less ↦ levels less (twice out Zero) }
fn many (n : Int) : Nat = match leq_int n (0 : Int) {
  True ↦ Zero;
  False ↦ Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero)))))))) }
fn count (left : Nat) (sum : Int) : Int = match left {
  Zero ↦ sum; Suc less ↦ count less (add_int sum (1 : Int)) }
pub fn f (n : Int) : Int = count (levels (many n) (levels (many n) (Suc Zero))) n
";
    let program = "import L (f)\n\nfn answer (n : Int) : Int = add_int (f n) (1 : Int)\n";
    let built = Library::new("L", library, &["f"], &[]);
    let separate = Folder::new(&[]);
    let single = Folder::new(&[("L", library)]);
    for (folder, pins) in [(&separate, vec![built.pinned()]), (&single, vec![])] {
        let output = folder.build(program, &pins);
        assert!(output.status.success(), "{output:?}");
        // One number, doubled no time.
        let run = folder.run(&["0"]);
        assert!(run.status.success(), "{run:?}");
        assert_eq!(run.stdout, b"2\n");
        // Doubled 18 times, which makes 262,144.
        ran_out(
            &folder.run(&["1"]),
            "",
            "ken native trap: capacity exhausted: invocation nodes: \
             limit 65536, requested 65537\n",
        );
    }
}

/// AC-3. The store and the activation refuse before any part of the program runs.
#[test]
fn a_program_that_is_refused_at_its_start_says_so() {
    let epochs = r#""invocation_epochs":18446744073709551615"#;
    let (before, persistent) = {
        let text = profile();
        let at = text.find(r#""persistent""#).unwrap();
        (text[..at].to_string(), text[at..].to_string())
    };
    assert!(before.contains(epochs));
    let words = r#""words":262144"#;
    assert!(persistent.contains(words));
    for (profile, line) in [
        (
            format!("{before}{persistent}").replace(epochs, r#""invocation_epochs":0"#),
            "runtime invocation epochs: limit 0, requested 1".to_string(),
        ),
        (
            format!(
                "{before}{}",
                persistent.replace(words, r#""words":18446744073709551615"#)
            ),
            format!(
                "persistent words: limit {}, requested {}",
                isize::MAX as usize / 8,
                usize::MAX
            ),
        ),
    ] {
        let line = format!("ken native trap: capacity exhausted: {line}\n");
        ran_out(&Program::on(&profile).run("b"), "", &line);
    }
}
