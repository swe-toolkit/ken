//! RT-INTERP-DECEQ-LIST-CHECK-ALLOCATION AC-1. A `DecEq (Fin n)` record
//! literal whose `eq` field calls structurally recursive constants, and whose
//! `sound` and `complete` fields are axioms, is projected once through `.eq`
//! under `ken run`. Projecting a transparent constant erases its body for the
//! interpreter; the erasure classifier asks the kernel for the sort of each
//! field type, and the `sound` field's type carries the bare `eq` λ applied
//! to bound variables. Inference refuses that introduction form, and the
//! classifier's fallback used to normalize the open type in full, unfolding
//! `nat_same`/`fin_nat` under their stuck matches without bound (Architect
//! ruling evt_3f14pmyvps3mx). The fallback now first β-reduces the type,
//! which makes R1's field types inferable; the folding rung behind it is
//! pinned by `omega_erasure::tests` in `ken-elaborator`. This file pins the
//! end-to-end memory bound. The fixture is the standalone reproduction R1
//! (evt_1rkhgmc99qgft) in canonical `ken fmt` layout; formatting changed only
//! whitespace.

#![cfg(target_os = "linux")]

use std::fs::{self, File};
use std::io;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const FIXTURE: &str = "crates/ken-cli/tests/fixtures/rt_interp_deceq_record_recursive_eq.ken";

/// Address-space cap on `ken run` and its elaboration worker, in bytes.
/// MEASURED in a debug build: with the repair, `ken run` of the fixture prints
/// `T` under `ulimit -v` of 384 MiB and 512 MiB, at 51 MiB peak RSS, and
/// cannot spawn its elaboration worker under 256 MiB. Before the classifier
/// had a β rung, full normalization in its fallback aborted with "memory
/// allocation of 120 bytes failed" under this cap after 10.5 s, and under
/// 4 GiB at 3,441 MiB after 14.9 s; uncapped, the same mechanism reached
/// 16 GiB. 1 GiB is 2.7 times the smallest measured pass and a quarter of
/// the 4 GiB triage cap.
const ADDRESS_SPACE_CAP: libc::rlim_t = 1 << 30;

/// Wall-clock deadline for the whole run, module loading included. MEASURED:
/// 4.9 s with the repair in a debug build. The deadline only guards a hang;
/// the unrepaired run ends by abort inside the cap well before it.
const DEADLINE: Duration = Duration::from_secs(120);

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

struct Observation {
    /// `None` when the run was still going at the deadline and was killed.
    status: Option<ExitStatus>,
    stdout: String,
    stderr: String,
}

/// Runs `ken run` on the fixture under the address-space cap, with core dumps
/// off, in its own process group, and kills the group at the deadline.
fn observe() -> Observation {
    let dir = repository().join("target/rt-interp-deceq-record-recursive-eq");
    fs::create_dir_all(&dir).expect("create the output directory");
    let stdout_path = dir.join("run.stdout");
    let stderr_path = dir.join("run.stderr");
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command
        .arg("run")
        .arg(repository().join(FIXTURE))
        .current_dir(repository())
        .stdin(Stdio::null())
        .stdout(File::create(&stdout_path).expect("create stdout"))
        .stderr(File::create(&stderr_path).expect("create stderr"))
        .process_group(0);
    // SAFETY: the closure makes only async-signal-safe setrlimit calls in the
    // child.
    unsafe {
        command.pre_exec(|| {
            let none = libc::rlimit {
                rlim_cur: 0,
                rlim_max: 0,
            };
            let cap = libc::rlimit {
                rlim_cur: ADDRESS_SPACE_CAP,
                rlim_max: ADDRESS_SPACE_CAP,
            };
            if libc::setrlimit(libc::RLIMIT_CORE, &none) != 0
                || libc::setrlimit(libc::RLIMIT_AS, &cap) != 0
            {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let start = Instant::now();
    let mut child = command.spawn().expect("spawn `ken run`");
    let group = child.id() as libc::pid_t;
    let status = loop {
        if let Some(status) = child.try_wait().expect("poll `ken run`") {
            break Some(status);
        }
        if start.elapsed() >= DEADLINE {
            break None;
        }
        thread::sleep(Duration::from_millis(20));
    };
    // SAFETY: plain syscall; the group is ours and may already be gone.
    unsafe {
        libc::killpg(group, libc::SIGKILL);
    }
    child.wait().expect("reap `ken run`");
    let observation = Observation {
        status,
        stdout: fs::read_to_string(&stdout_path).expect("read stdout"),
        stderr: fs::read_to_string(&stderr_path).expect("read stderr"),
    };
    eprintln!(
        "status {:?} after {:?}; stdout {:?}",
        observation.status,
        start.elapsed(),
        observation.stdout
    );
    observation
}

/// SOURCE: spec 42 §2 and §3.2 (erased components have no runtime computation);
/// RT-INTERP-DECEQ-LIST-CHECK-ALLOCATION AC-1; Architect ruling
/// evt_3f14pmyvps3mx, pin 1.
/// PROMISE CLASS: durable invariant. Any interpreter or erasure strategy that
/// evaluates this program in bounded memory keeps it green; reintroducing an
/// unbounded classification of the record's field types turns it red.
/// MEASURED: `ken run` of R1 under a 1 GiB address-space cap exits 0, prints
/// `T` and writes nothing to stderr. Without the β rung or the folding rung,
/// the classifier fallback normalized R1's field types in full and the run
/// aborted on allocation failure inside the cap, which fails the exit
/// assertion. With the β rung alone, the run passes: β-reduction makes R1's
/// field types inferable before the folding rung.
/// CLAIMED: projecting a field of a record-literal dictionary whose `eq`
/// calls recursive constants costs memory comparable to a program without
/// the dictionary.
/// THE GAP: one program and one cap. It does not bound memory in general, and
/// it does not reach a recursive constant whose unfolding is canonical but
/// holds a stuck self-call, which the ruling leaves open.
#[test]
fn record_dictionary_with_recursive_eq_runs_under_memory_cap() {
    let observation = observe();
    let Some(status) = observation.status else {
        panic!(
            "`ken run` must finish within {DEADLINE:?}; stderr: {}",
            observation.stderr
        );
    };
    assert!(
        status.success(),
        "`ken run` must exit 0 under the {ADDRESS_SPACE_CAP}-byte cap, got {status:?}; stderr: {}",
        observation.stderr
    );
    assert_eq!(observation.stdout, "T\n");
    assert_eq!(observation.stderr, "");
}
