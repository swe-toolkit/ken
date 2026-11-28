//! RT-NATIVE-NONROOT-HOSTIO-EFFECT-ANSWER. A native root that calls a
//! non-root recursive `HostIO` helper performs every effect in the helper's
//! answer and exits with the interpreter's status, or the build refuses the
//! shape with a typed cause. A run-time trap with the effect dropped is never
//! the outcome.
//!
//! A full-arity call to an admitted recursive member in HostIO-answer
//! position lowers to a call of the member's own emission
//! (`lower_emitted_member_call`), never to an inlined first unfolding whose
//! `Vis` would be data with no static response owner.
//!
//! Every row runs through the `ken` binary. The native artifact is built
//! with the PX11 parity profile and run with argv0 set to `ARGV0`, and the
//! interpreter runs `ken run <fixture> -- ARGV0`, so both lanes take the
//! `Cons argv0` arm on the same bytes; `a1` and `a2` exit with argv0's
//! length, so a lane that saw other bytes disagrees. Rows:
//! - **Fixed rows** (`e0`, `a1_argv_len_zero`, `v1_single_zero`, `s1`, `v5`,
//!   `v6`): the first unfolding's taken arm performs. `e0` is the
//!   two-parameter walk at `Zero`, `a1` the same walk answering argv0's
//!   length, `v1` a one-parameter walk, `s1` performs in the `Suc` arm
//!   before recursing, `v5` reaches the walk through a non-root caller, and
//!   `v6` computes the fuel through a function.
//! - **Controls** (`e1`, `e2`, `a2_argv_len_suc`, `v1_single_suc`, `w`, `d`,
//!   `k`, `be`, `bw`): the walk at `Suc` fuel, effect-free walks, a
//!   non-recursive effectful proc, a root-level `host_bind`, and `host_bind`
//!   inspecting an effectful (`be`) or `ITree.Ret`-wrapped (`bw`) helper
//!   answer.
//! - **Refusal rows** (`o1`): an over-applied member, refused at build time
//!   with the existing E0074 arity cause and no artifact.
//!
//! MEASURED: each row's native and interpreter exit status and stdout, and
//! for `o1` the build's status, cause and output directory. CLAIMED: a
//! full-arity HostIO-answer call to an admitted recursive member performs its
//! answer's effects natively and exits as the interpreter does; shapes the
//! routing does not admit keep their existing lowering or typed refusal.
//! THE GAP: the population is these 30 programs (9 fixed rows, 19 controls,
//! 2 refusals), one recursive group each, over literal and
//! function-computed fuel, arity one and two, an effect in either arm, a
//! root or non-root caller and a `host_bind` consumer. An answer that is a
//! partial application, a closure value, or a call to a member of a mutually
//! recursive group is not pinned here; the Architect's D0 measured all three
//! at parity with the routing and trapping without it. Other shapes outside
//! a direct application spine remain unclaimed.

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The argv0 both lanes receive. Four bytes, so a length-dependent row
/// exits 4, distinct from the trap's status 1 and from `Failure 0`'s 1.
const ARGV0: &str = "abcd";

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

const ARITY_REFUSAL: &str = "target closure is missing required complete checked recursive \
                             invocation arity metadata for decl:native-program::walko";

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/rt_native_nonroot_hostio_effect_answer")
        .join(format!("{name}.ken"))
}

fn interpret(name: &str, cwd: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ken"))
        .current_dir(cwd)
        .arg("run")
        .arg(fixture(name))
        .arg("--")
        .arg(ARGV0)
        .output()
        .expect("run checked Ken source")
}

fn native_build(name: &str, work: &Path) -> (Output, PathBuf) {
    let build_dir = work.join("native");
    std::fs::create_dir(&build_dir).expect("private native output directory");
    let profile = work.join("nonroot-profile.json");
    std::fs::write(&profile, PROFILE).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .arg(fixture(name))
        .arg(&build_dir)
        .arg(profile)
        .output()
        .expect("run ken native-build");
    (output, build_dir)
}

/// Builds natively, runs both lanes, and asserts they agree on exit status
/// and stdout, and that the interpreter gives `expected` and `stdout`.
fn assert_parity(name: &str, expected: i32, stdout: &str) {
    let work = tempfile::tempdir().unwrap();
    let (build, build_dir) = native_build(name, work.path());
    assert_eq!(
        build.status.code(),
        Some(0),
        "{name}: native-build: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    let artifact = PathBuf::from(String::from_utf8(build.stdout).unwrap().trim());
    assert!(
        artifact.starts_with(&build_dir) && artifact.is_file(),
        "{name}: {artifact:?}"
    );
    let native = Command::new(&artifact)
        .arg0(ARGV0)
        .current_dir(work.path())
        .output()
        .unwrap();
    let interp = interpret(name, work.path());
    assert_eq!(
        native.status.code(),
        interp.status.code(),
        "{name}: native={native:?}, interp={interp:?}"
    );
    assert_eq!(native.stdout, interp.stdout, "{name}: stdout");
    assert_eq!(
        (interp.status.code(), interp.stdout.as_slice()),
        (Some(expected), stdout.as_bytes()),
        "{name}: interpreter stderr={}",
        String::from_utf8_lossy(&interp.stderr)
    );
}

/// The native build refuses with E0074 and the arity cause and writes no
/// artifact, while the interpreter runs the same program to 3 and `w`.
fn assert_refuses(name: &str) {
    let work = tempfile::tempdir().unwrap();
    let (build, build_dir) = native_build(name, work.path());
    let stderr = String::from_utf8_lossy(&build.stderr);
    assert_eq!(build.status.code(), Some(1), "{name}: {stderr}");
    assert!(
        stderr.contains("error[E0074]") && stderr.contains(ARITY_REFUSAL),
        "{name}: expected E0074 `{ARITY_REFUSAL}`, got: {stderr}"
    );
    assert!(build.stdout.is_empty(), "{name}: {:?}", build.stdout);
    let written: Vec<_> = std::fs::read_dir(&build_dir).unwrap().collect();
    assert!(written.is_empty(), "{name}: artifact written: {written:?}");
    let interp = interpret(name, work.path());
    assert_eq!(
        (interp.status.code(), interp.stdout.as_slice()),
        (Some(3), b"w".as_slice()),
        "{name}: interpreter: {interp:?}"
    );
}

macro_rules! parity_rows {
    ($($(#[$doc:meta])* $name:ident => ($expected:expr, $stdout:expr);)*) => {
        $($(#[$doc])* #[test] fn $name() {
            assert_parity(stringify!($name), $expected, $stdout);
        })*
    };
}

parity_rows! {
    /// Promise class: durable invariant. The Adversary's walk at `Zero`: its
    /// first unfolding performs, prints `w` and answers `Failure 3`.
    e0_three => (3, "w");
    /// Promise class: durable invariant. As `e0_three`, answering `Failure 5`.
    e0_five => (5, "w");
    /// Promise class: durable invariant. As `e0_three`, answering `Failure 0`,
    /// which both lanes report as status 1.
    e0_zero => (1, "w");
    /// Promise class: durable invariant. As `e0_zero`, answering
    /// `Failure |argv0|`, so both lanes exit 4 only if both saw `ARGV0`.
    a1_argv_len_zero => (4, "w");
    /// Promise class: durable invariant. A one-parameter walk at `Zero`.
    v1_single_zero => (3, "w");
    /// Promise class: durable invariant. The effect is in the `Suc` arm, so
    /// fuel `Suc Zero` performs once in the first unfolding, then recurses.
    s1_effect_then_recurse_suc1 => (3, "w");
    /// Promise class: durable invariant. As `s1_effect_then_recurse_suc1` at
    /// fuel `Suc (Suc Zero)`: once in the first unfolding, once in the
    /// member's emission.
    s1_effect_then_recurse_suc2 => (3, "ww");
    /// Promise class: durable invariant. A non-recursive proc `say` calls the
    /// walk at `Zero`; `main` calls `say`.
    v5_via_say_zero => (3, "w");
    /// Promise class: durable invariant. The fuel is computed by a function
    /// of `argv0` that returns `Zero`.
    v6_fn_seed_zero => (3, "w");

    /// Promise class: durable invariant. Control: the walk at `Suc Zero`,
    /// whose first unfolding recurses into the member's emission.
    e1_three => (3, "w");
    /// Promise class: durable invariant. Control, as `e1_three`.
    e1_five => (5, "w");
    /// Promise class: durable invariant. Control, as `e1_three`.
    e1_zero => (1, "w");
    /// Promise class: durable invariant. Control: the walk at
    /// `Suc (Suc Zero)`.
    e2_three => (3, "w");
    /// Promise class: durable invariant. Control, as `e2_three`.
    e2_five => (5, "w");
    /// Promise class: durable invariant. Control, as `e2_three`.
    e2_zero => (1, "w");
    /// Promise class: durable invariant. Control: `a1_argv_len_zero` at
    /// `Suc Zero`, exiting with argv0's length.
    a2_argv_len_suc => (4, "w");
    /// Promise class: durable invariant. Control: the one-parameter walk at
    /// `Suc Zero`.
    v1_single_suc => (3, "w");
    /// Promise class: durable invariant. Control: an effect-free walk at
    /// fuel 0.
    w0_three => (3, "");
    /// Promise class: durable invariant. Control: the effect-free walk at
    /// fuel 1.
    w1_three => (3, "");
    /// Promise class: durable invariant. Control: the effect-free walk at
    /// fuel 2.
    w2_three => (3, "");
    /// Promise class: durable invariant. Control: a non-recursive effectful
    /// proc called directly.
    d_three => (3, "w");
    /// Promise class: durable invariant. Control: a root-level `host_bind`.
    k_three => (3, "w");
    /// Promise class: durable invariant. Control: `main` binds the effectful
    /// walk's answer at fuel 0 and maps `Failure` to `Failure 11`.
    be0_three => (11, "w");
    /// Promise class: durable invariant. Control, as `be0_three` at fuel 1.
    be1_three => (11, "w");
    /// Promise class: durable invariant. Control, as `be0_three` at fuel 2.
    be2_three => (11, "w");
    /// Promise class: durable invariant. Control: `main` binds the
    /// effect-free walk's `ITree.Ret`-wrapped answer at fuel 0.
    bw0_three => (11, "");
    /// Promise class: durable invariant. Control, as `bw0_three` at fuel 1.
    bw1_three => (11, "");
    /// Promise class: durable invariant. Control, as `bw0_three` at fuel 2.
    bw2_three => (11, "");
}

/// Promise class: normative compatibility vector for the E0074 cause text.
/// `walko` takes one leading lambda and is applied to two arguments, so the
/// routing does not admit it and the existing arity refusal stands.
#[test]
fn o1_overapplied_zero() {
    assert_refuses("o1_overapplied_zero");
}

/// Promise class: normative compatibility vector for the E0074 cause text.
/// As `o1_overapplied_zero`, at `Suc` fuel.
#[test]
fn o1_overapplied_suc() {
    assert_refuses("o1_overapplied_suc");
}
