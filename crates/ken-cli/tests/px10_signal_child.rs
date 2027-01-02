//! PX10-PIDFD-CHILD-SIGNAL public source, interpreter/native differential.
//! Promise classes: normative compatibility values for Linux signal numbers
//! and ESRCH; durable invariants for resource authority and typed outcomes.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

// Baseline provision for the three native signal differential tests below,
// not a stack-depth assertion. On 7a37c3e3e, each fresh 16 MiB pthread
// reached 2_375_400 bytes (2.265 MiB): a disposable canary painted its
// unused stack below the entry SP minus 128 KiB, then located the deepest
// overwritten byte after the checked interpreter/native case. Independent
// page-residency measurements rounded each peak to 2_375_680 bytes.
// The 16 MiB provision leaves 14_401_816 bytes (13.735 MiB) of measured
// headroom, or 7.06 times the observed peak in total. QA's 2 MiB mutation
// overflowed, so a stated 2 MiB provision is inadequate here.
// Builder::stack_size fixes this test's thread stack independently of the
// machine's ambient default or RUST_MIN_STACK. This local measurement is not
// a claim that future builds cannot exceed the measured peak.
const NATIVE_SIGNAL_STACK_BYTES: usize = 16 * 1024 * 1024;

/// Room for a program that makes its steps from its command line.
const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":4194304,"words":33554432,"data_bytes":16777216,"native_int_limbs":65536},"persistent":{"nodes":4194304,"words":33554432,"data_bytes":16777216,"native_int_limbs":65536}}"#;

const TEMPLATE: &str = include_str!("fixtures/px10_signal_child.ken");
const SIGNAL_BODY: &str = r#"
  host_bind FullAccess (Result ResourceError Unit) (ResourceBodyResult Unit Unit)
    (signal_child FullAccess child __SIGNAL__)
    (\sent. match sent {
      Ok _ |->
        host_bind FullAccess (Result ResourceError ChildExit) (ResourceBodyResult Unit Unit)
          (wait_child FullAccess child)
          (\waited. match waited {
            Ok (ChildExit.Signaled _) |->
              host_pure FullAccess (ResourceBodyResult Unit Unit)
                (ResourceBodyOk Unit Unit MkUnit);
            Ok _ |-> host_pure FullAccess (ResourceBodyResult Unit Unit)
              (ResourceBodyErr Unit Unit MkUnit);
            Err _ |-> host_pure FullAccess (ResourceBodyResult Unit Unit)
              (ResourceBodyErr Unit Unit MkUnit)
          });
      Err _ |-> host_pure FullAccess (ResourceBodyResult Unit Unit)
        (ResourceBodyErr Unit Unit MkUnit)
    })
"#;
const WAITED_BODY: &str = r#"
  host_bind FullAccess (Result ResourceError ChildExit) (ResourceBodyResult Unit Unit)
    (wait_child FullAccess child)
    (\waited. match waited {
      Ok (ChildExit.Exited _) |->
        host_bind FullAccess (Result ResourceError Unit) (ResourceBodyResult Unit Unit)
          (signal_child FullAccess child SignalKill)
          (\sent. match sent {
            Err (ResourceError.ResourceHostIO (IOError.Other code)) |->
              match eq_int code 3 {
                True |-> host_pure FullAccess (ResourceBodyResult Unit Unit)
                  (ResourceBodyOk Unit Unit MkUnit);
                False |-> host_pure FullAccess (ResourceBodyResult Unit Unit)
                  (ResourceBodyErr Unit Unit MkUnit)
              };
            Ok _ |-> host_pure FullAccess (ResourceBodyResult Unit Unit)
              (ResourceBodyErr Unit Unit MkUnit);
            Err _ |-> host_pure FullAccess (ResourceBodyResult Unit Unit)
              (ResourceBodyErr Unit Unit MkUnit)
          });
      Ok _ |-> host_pure FullAccess (ResourceBodyResult Unit Unit)
        (ResourceBodyErr Unit Unit MkUnit);
      Err _ |-> host_pure FullAccess (ResourceBodyResult Unit Unit)
        (ResourceBodyErr Unit Unit MkUnit)
    })
"#;

fn checked_catalog_roots() -> [std::path::PathBuf; 1] {
    [std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")]
}

fn case_source(case: &str) -> String {
    const SLEEP_PLAN: &str = "spawn_plan (bytes_encode \"/bin/sleep\") \
             (Cons Bytes (bytes_encode \"caller-zero\") \
             (Cons Bytes (bytes_encode \"30\") (Nil Bytes)))";
    let (program, body) = if case == "waited" {
        (
            "spawn_plan (bytes_encode \"/bin/true\") \
             (Cons Bytes (bytes_encode \"caller-zero\") (Nil Bytes))",
            WAITED_BODY.to_owned(),
        )
    } else {
        let constructor = match case {
            "hangup" => "SignalHangup",
            "interrupt" => "SignalInterrupt",
            "quit" => "SignalQuit",
            "kill" => "SignalKill",
            "user1" => "SignalUser1",
            "user2" => "SignalUser2",
            "terminate" => "SignalTerminate",
            _ => unreachable!("closed case inventory"),
        };
        (SLEEP_PLAN, SIGNAL_BODY.replace("__SIGNAL__", constructor))
    };
    TEMPLATE
        .replace("__PROCESS_PLAN__", program)
        .replace("__CHILD_BODY__", &body)
        .replacen(
            "program capabilities FS FullAccess, Process\n",
            "program capabilities FS FullAccess, Process, RootExecution Allow\n",
            1,
        )
}

fn check_signal_case(
    case: &str,
    expected: ken_host::CanonicalOutcomeV1,
    wait: ken_host::ChildExitV1,
) {
    let root = tempfile::tempdir().expect("isolated child signal root");
    let source = case_source(case);
    let mut host = ken_interp::PosixHost::new_at(root.path());
    let interpreted = ken_cli::run_program_effect_observation(
        &source,
        ken_cli::SourceFormat::Ken,
        &checked_catalog_roots(),
        &[],
        &[],
        root.path().as_os_str().as_encoded_bytes(),
        &mut host,
    )
    .expect("checked signal program runs in the interpreter");
    assert_eq!(
        interpreted.exit_status, 0,
        "interpreter: {:?}",
        interpreted.effect_trace
    );
    let built = ken_cli::build_native_program_with_roots(
        &source,
        ken_cli::SourceFormat::Ken,
        &checked_catalog_roots(),
        &format!("px10_signal_{case}"),
        root.path().join("native"),
        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
    )
    .expect("checked signal program builds natively");
    let native = ken_runtime::run_bound_process_effect_observation(
        &built.artifact,
        &ken_runtime::NativeEffectRunOptionsV1 {
            arguments: Vec::new(),
            environment: Vec::new(),
            cwd: root.path().to_owned(),
            plan_hash: built.plan_transport_hash,
        },
    )
    .expect("checked signal program executes natively");
    assert_eq!(native.exit_status, 0, "native: {:?}", native.effect_trace);
    assert_eq!(native.terminal_error, interpreted.terminal_error);
    assert_eq!(native.terminal_exit, interpreted.terminal_exit);
    assert_eq!(native.effect_trace, interpreted.effect_trace);
    let signal = native
        .effect_trace
        .iter()
        .filter(|event| event.operation == ken_host::HostOpV1::ProcessSignal)
        .collect::<Vec<_>>();
    let waited = native
        .effect_trace
        .iter()
        .filter(|event| event.operation == ken_host::HostOpV1::ProcessWait)
        .collect::<Vec<_>>();
    assert_eq!(
        signal.len(),
        1,
        "one source signal: {:?}",
        native.effect_trace
    );
    assert_eq!(
        waited.len(),
        1,
        "one source wait: {:?}",
        native.effect_trace
    );
    assert_eq!(signal[0].outcome, expected);
    assert_eq!(
        waited[0].outcome,
        ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::ChildExit(wait))
    );
}

/// Promise class: normative compatibility vector. The five constructor
/// scalars that no native row here covers remain distinct and map
/// to the exact Linux wait result in a checked interpreter program.
/// `SignalContinue` ends no child, and has the rows at the end.
#[test]
fn other_five_signal_constructors_map_to_exact_numbers_in_interpreter() {
    // The child of this test is started by its own process, and QUIT would leave a core file.
    let none = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: setrlimit only reads the value.
    assert_eq!(unsafe { libc::setrlimit(libc::RLIMIT_CORE, &none) }, 0);
    for (case, number) in [
        ("hangup", 1),
        ("interrupt", 2),
        ("quit", 3),
        ("user1", 10),
        ("user2", 12),
    ] {
        let root = tempfile::tempdir().expect("isolated child signal root");
        let source = case_source(case);
        let mut host = ken_interp::PosixHost::new_at(root.path());
        let observed = ken_cli::run_program_effect_observation(
            &source,
            ken_cli::SourceFormat::Ken,
            &checked_catalog_roots(),
            &[],
            &[],
            root.path().as_os_str().as_encoded_bytes(),
            &mut host,
        )
        .expect("checked signal source executes");
        assert_eq!(
            observed.exit_status, 0,
            "{case}: {:?}",
            observed.effect_trace
        );
        let signal = observed
            .effect_trace
            .iter()
            .filter(|event| event.operation == ken_host::HostOpV1::ProcessSignal)
            .collect::<Vec<_>>();
        let waited = observed
            .effect_trace
            .iter()
            .filter(|event| event.operation == ken_host::HostOpV1::ProcessWait)
            .collect::<Vec<_>>();
        assert_eq!(signal.len(), 1, "{case} source signal");
        assert_eq!(waited.len(), 1, "{case} source wait");
        assert_eq!(
            signal[0].outcome,
            ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::Unit)
        );
        assert_eq!(
            waited[0].outcome,
            ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::ChildExit(
                ken_host::ChildExitV1::Signaled(number)
            ))
        );
    }
}

/// Promise class: durable invariant with normative Linux number 15. A Ken
/// `SignalTerminate` returns Ok Unit and wait returns Signaled 15 in both
/// executors with identical canonical effect sequences.
#[test]
fn signal_terminate_then_wait_matches_interpreter_and_native() {
    std::thread::Builder::new()
        .name("px10-signal-terminate".to_owned())
        .stack_size(NATIVE_SIGNAL_STACK_BYTES)
        .spawn(|| {
            check_signal_case(
                "terminate",
                ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::Unit),
                ken_host::ChildExitV1::Signaled(15),
            )
        })
        .unwrap()
        .join()
        .unwrap();
}

/// Promise class: durable invariant with normative Linux number 9.
#[test]
fn signal_kill_then_wait_matches_interpreter_and_native() {
    std::thread::Builder::new()
        .name("px10-signal-kill".to_owned())
        .stack_size(NATIVE_SIGNAL_STACK_BYTES)
        .spawn(|| {
            check_signal_case(
                "kill",
                ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::Unit),
                ken_host::ChildExitV1::Signaled(9),
            )
        })
        .unwrap()
        .join()
        .unwrap();
}

/// Promise class: durable invariant. A waited child remains a typed resource
/// but cannot be signaled; both engines return Other 3, never Ok Unit.
#[test]
fn signal_after_wait_returns_esrch_on_both_executors() {
    std::thread::Builder::new()
        .name("px10-signal-after-wait".to_owned())
        .stack_size(NATIVE_SIGNAL_STACK_BYTES)
        .spawn(|| {
            check_signal_case(
                "waited",
                ken_host::CanonicalOutcomeV1::Error(ken_host::SemanticErrorV1::Io(
                    ken_host::IoErrorIdentityV1::Other(libc::ESRCH),
                )),
                ken_host::ChildExitV1::Exited(0),
            )
        })
        .unwrap()
        .join()
        .unwrap();
}

/// A run of `fixtures/px10_signal_continue/client.ken`: it starts a helper and takes steps with
/// it. What it says is in a file, and a line to its standard input lets it past `go`.
struct Stepped {
    client: std::process::Child,
    dir: tempfile::TempDir,
}

const PATIENCE: std::time::Duration = std::time::Duration::from_secs(150);

/// The fields of `/proc/PID/stat` behind the name: the state and the parent come first.
fn fields_of(process: u32) -> Option<Vec<String>> {
    let stat = std::fs::read_to_string(format!("/proc/{process}/stat")).ok()?;
    let (_, fields) = stat.rsplit_once(") ")?;
    Some(fields.split(' ').map(str::to_owned).collect())
}

fn eventually<T>(what: &str, mut seen: impl FnMut() -> Option<T>) -> T {
    let started = std::time::Instant::now();
    loop {
        if let Some(found) = seen() {
            return found;
        }
        assert!(started.elapsed() < PATIENCE, "not seen: {what}");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

impl Stepped {
    fn new(mut client: std::process::Command, helper: (&str, &str), steps: &[&str]) -> Stepped {
        let (name, source) = helper;
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join(name);
        std::fs::write(dir.path().join("helper.c"), source).unwrap();
        let mut cc = std::process::Command::new("cc");
        cc.arg("-o").args([&program, &dir.path().join("helper.c")]);
        assert!(cc.status().unwrap().success(), "compile {name}");
        client.arg(&program).args(steps);
        client.stdin(std::process::Stdio::piped());
        client.stdout(std::fs::File::create(dir.path().join("said")).unwrap());
        Stepped {
            client: client.spawn().unwrap(),
            dir,
        }
    }

    fn said(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("said")).unwrap()
    }

    fn until(&self, text: &str) {
        eventually(text, || (self.said() == text).then_some(()));
    }

    /// The processes below the client. `ken run` works in a process of its own, so the helper
    /// may be a child of a child.
    fn descendants(&self) -> Vec<u32> {
        let numbers = std::fs::read_dir("/proc").unwrap().flatten();
        numbers
            .filter_map(|entry| entry.file_name().to_str()?.parse().ok())
            .filter(|&process| is_below(process, self.client.id()))
            .collect()
    }

    /// The helper, once it is stopped. A tracer, as in CI, makes the letter a small one.
    fn stopped_helper(&self) -> u32 {
        eventually("the helper is stopped", || {
            let below = self.descendants();
            below.into_iter().find(|&process| is_stopped(process))
        })
    }

    fn may_go(&mut self) {
        use std::io::Write;
        let input = self.client.stdin.as_mut().unwrap();
        input.write_all(b"go\n").unwrap();
    }

    /// What the client has said when it has ended.
    fn told(&mut self) -> String {
        let client = &mut self.client;
        let status = eventually("the client ends", || client.try_wait().unwrap());
        assert!(status.success(), "{status:?}: {:?}", self.said());
        self.said()
    }
}

impl Drop for Stepped {
    fn drop(&mut self) {
        // A helper that is still stopped after a failed row would stay for ever. Once the client
        // has been waited for, its number may belong to another process.
        if matches!(self.client.try_wait(), Ok(None)) {
            for process in self.descendants() {
                // SAFETY: the client, which has not been waited for, is above this process.
                unsafe { libc::kill(process as i32, libc::SIGKILL) };
            }
        }
        let _ = self.client.kill();
        let _ = self.client.wait();
    }
}

/// Whether `process` was started by `above`, or by a process that is below it.
fn is_below(process: u32, above: u32) -> bool {
    let parent = |process| fields_of(process)?[1].parse().ok();
    std::iter::successors(parent(process), |&next| parent(next)).any(|next| next == above)
}

fn is_stopped(process: u32) -> bool {
    fields_of(process).is_some_and(|fields| matches!(fields[0].as_str(), "T" | "t"))
}

const SELF_STOP: (&str, &str) = (
    "px10-self-stop-then-exit",
    include_str!("fixtures/px10_signal_continue/self_stop.c"),
);
const OBSERVER: (&str, &str) = (
    "px10-running-continue-observer",
    include_str!("fixtures/px10_signal_continue/observer.c"),
);

fn continue_client() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/px10_signal_continue/client.ken")
}

/// The four arms of the case, with the client that `client` starts.
fn a_child_goes_on(client: impl Fn() -> std::process::Command) {
    // TERM waits in a stopped child, and so does the wait for its end.
    let mut run = Stepped::new(client(), SELF_STOP, &["read", "go", "term", "wait"]);
    run.until("stopped-ready\n");
    let helper = run.stopped_helper();
    run.may_go();
    run.until("stopped-ready\nok\nwait-entered\n");
    std::thread::sleep(std::time::Duration::from_secs(1));
    assert!(is_stopped(helper));
    assert_eq!(run.said(), "stopped-ready\nok\nwait-entered\n");
    // SAFETY: the helper is stopped, as just seen, so nobody has waited for its end.
    assert_eq!(unsafe { libc::kill(helper as i32, libc::SIGCONT) }, 0);
    let after_term = "wait-entered\nwait-result signaled 15\nsettled\n";
    assert_eq!(run.told(), format!("stopped-ready\nok\n{after_term}"));

    // CONT lets the waiting TERM end it.
    let mut run = Stepped::new(client(), SELF_STOP, &["read", "go", "term", "cont", "wait"]);
    run.until("stopped-ready\n");
    run.stopped_helper();
    run.may_go();
    assert_eq!(run.told(), format!("stopped-ready\nok\nok\n{after_term}"));

    // CONT alone ends nothing.
    let after_exit = "wait-entered\nwait-result exited 0\nsettled\n";
    let mut run = Stepped::new(client(), SELF_STOP, &["read", "go", "cont", "wait"]);
    run.until("stopped-ready\n");
    run.stopped_helper();
    run.may_go();
    assert_eq!(run.told(), format!("stopped-ready\nok\n{after_exit}"));

    // A child that runs and catches CONT sees it.
    let steps = ["read", "cont", "read", "close", "wait"];
    let mut run = Stepped::new(client(), OBSERVER, &steps);
    let seen = "continue-ready\nok\ncontinue-seen\nok\n";
    assert_eq!(run.told(), format!("{seen}{after_exit}"));
}

/// conformance `surface/ffi-io/process-signal-continue-releases-pending-termination`. Promise
/// class: normative compatibility vector. MEASURED: the answers of `signal_child` and
/// `wait_child` for a child that is stopped and one that runs, and the state of the stopped one
/// in `/proc`. CLAIMED: TERM alone leaves a stopped child and the wait as they are, and
/// `SignalContinue` lets the child go on, so that a waiting TERM ends it. THE GAP: under
/// `ken run`; the next row asks the native program.
#[test]
fn a_continued_child_ends_by_its_waiting_signal() {
    a_child_goes_on(|| {
        let mut ken = std::process::Command::new(env!("CARGO_BIN_EXE_ken"));
        ken.arg("run").arg(continue_client()).arg("--");
        ken
    });
}

/// As `a_continued_child_ends_by_its_waiting_signal`, for the native program.
#[test]
fn a_child_continued_natively_ends_by_its_waiting_signal() {
    let dir = tempfile::tempdir().unwrap();
    let (profile, artifact) = (dir.path().join("profile.json"), dir.path().join("artifact"));
    std::fs::write(&profile, PROFILE).unwrap();
    std::fs::create_dir(&artifact).unwrap();
    let mut build = std::process::Command::new(env!("CARGO_BIN_EXE_ken"));
    build
        .arg("native-build")
        .args([&continue_client(), &artifact, &profile]);
    let built = build.output().unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    a_child_goes_on(|| std::process::Command::new(artifact.join("ken-starter")));
}
