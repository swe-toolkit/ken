//! RT-NATIVE-NONROOT-HOSTIO-EFFECT-ANSWER. A native root that calls a
//! non-root recursive `HostIO` helper performs every effect in the helper's
//! answer and exits with the interpreter's status, or the build refuses the
//! shape with a typed cause. A run-time trap with the effect dropped is never
//! the outcome.
//!
//! A full-arity call to an admitted recursive member in HostIO-answer
//! position lowers to a call of the member's own emission, not to an inlined
//! first unfolding whose `Vis` has no static response owner. Once performing
//! members have been classified, R1 refuses arguments that would perform
//! while being evaluated, including a performing call in an applied closure.
//! R2 refuses a non-performing member on the HostIO answer route when its
//! declared answer type has a direct HostIO head; value answers keep their
//! calls.
//!
//! Every row runs through the `ken` binary. The native artifact is built
//! with the PX11 parity profile and run with `FIRST_ARGUMENT`, also passed
//! after `--` to `ken run`. Both lanes take the `Cons argv0` fixture arm on
//! the same first argument bytes; `a1` and `a2` exit with that argument's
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
//!   answer. `j5` ignores a pure HostIO argument; `i1` uses its tree twice.
//! - **Deferred HostIO arguments**: a HostIO argument of a recursive member
//!   is passed as a zero-param closure and runs only where the member forces
//!   it. `h1`–`h3` force it once after zero or one `r`, `t2` forces it twice
//!   through a pass-through self call, `h6` forces a pure tree once. `j1` and
//!   `l1` never force it, so it never runs: native code passes an inert
//!   placeholder at those dead positions. A thunk body is lowered as its own
//!   lifted declaration, called from a closure that captures the builder's
//!   frame: `r5a` holds a computational match in a pure argument of the
//!   deferred call, and `r5b` the same match under a lambda.
//! - **Partial application**: `recursive_hof_accepts_partial_recursive_argument`
//!   exercises a pure recursive closure passed to a recursive higher-order helper.
//! - **Refusal rows**: `o1` pins N0001 for the residual where the recursive
//!   callee's emission arity is smaller than its checked arity. Hand-eta `o1e`
//!   reaches the same refusal: no recursive callee is first-unfolded, so the
//!   eta spelling does not change the call in `main`. `e0_three` is the
//!   two-parameter emission-arity control. `x1` stores the deferred formal
//!   in a constructor field and pins E0079 `[host_thunk_formal_escape]`.
//!   `p6` defers an enclosing frame's structural result and pins E0079
//!   `[host_thunk_body_enclosing_ih]`.
//!
//! MEASURED: exact exit status and stdout for each interpreter run and each
//! successful native run; refusal rows also check build exit status, code,
//! cause, empty stdout and absence of artifacts. CLAIMED: parity or the
//! specified typed refusal for these shapes, not complete HostIO lowering.
//! THE GAP: these rows cover literal and computed fuel, arity one and two,
//! an effect in either arm, root and non-root callers, and `host_bind`
//! consumers. The partial-application row covers a pure unary residual
//! closure; closure-valued answers and mutually recursive groups are unpinned.
//! R1 has witnesses for emitted-member arguments and recursive invocation
//! (S1/S2), not computational-IH calls or nonrecursive inline routing
//! (S3/S4). The erasure unit test covers application directly, through a
//! projection, and through a let, with unapplied controls at IR level only.
//! A closure bound outside the classified argument and applied inside it is
//! opaque to R1 as a `Var`; no checked-source witness for that IR gap was
//! found in the measured flows. Calls through a pure emission that itself
//! performs and HostIO `Ret` payload evaluation are unclaimed. R1 can refuse
//! a working call when a pending application reaches an unselected field
//! or arm (`j3` illustrates the static match-arm cost). It can also refuse
//! a `host_bind` over a non-performing member earlier than N0001 when its
//! argument trips R1; the underlying boundary is unchanged.
//! R2 does not resolve aliases or type-variable answer heads. It cannot
//! distinguish a runtime `Ret` that works at the root (`h5`) from a `Vis`
//! that traps (`h6`) at the same declared type; both are refused when the
//! member does not perform. `h6`'s `rep` now performs, because it forces its
//! deferred HostIO formal, so `h6` is a parity row.
//! The deferred-argument rows cover zero, one and two forces, a pass-through
//! self call, a replaced self argument and a pure or effectful argument, all
//! through one Nat-fuel recursion. A thunk body whose own nested-inductive
//! match uses a computational IH is lifted with its frames (an erasure unit
//! test), but its native emission stops at the backend's lifted-host seating,
//! so it has no row here. Mutual recursion through a live position and a live formal
//! passed to another member are refused before lowering and have no row
//! here.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The first program argument is four bytes, so a length-dependent row
/// exits 4, distinct from the trap's status 1 and from `Failure 0`'s 1.
const FIRST_ARGUMENT: &str = "abcd";

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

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
        .arg(FIRST_ARGUMENT)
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
        .arg(FIRST_ARGUMENT)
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

fn assert_build_refuses(name: &str, code: &str, cause: &str, status: i32, stdout: &str) {
    let work = tempfile::tempdir().unwrap();
    let (build, build_dir) = native_build(name, work.path());
    let stderr = String::from_utf8_lossy(&build.stderr);
    assert_eq!(build.status.code(), Some(1), "{name}: {stderr}");
    assert!(
        stderr.contains(&format!("error[{code}]")) && stderr.contains(cause),
        "{name}: expected {code} `{cause}`, got: {stderr}"
    );
    assert!(build.stdout.is_empty(), "{name}: {:?}", build.stdout);
    let written: Vec<_> = std::fs::read_dir(&build_dir).unwrap().collect();
    assert!(written.is_empty(), "{name}: artifact written: {written:?}");
    let interp = interpret(name, work.path());
    assert_eq!(
        (interp.status.code(), interp.stdout.as_slice()),
        (Some(status), stdout.as_bytes()),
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
    /// `Failure |argv0|`, so both lanes exit 4 on `FIRST_ARGUMENT`.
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
    /// Promise class: durable invariant. Ignoring a pure HostIO tree does not
    /// perform it or change the answer.
    j5_ign_suc_pure => (5, "");
    /// Promise class: durable invariant. A tree used twice performs twice.
    i1_twice_walk_zero => (3, "ww");

    /// Promise class: durable invariant. `rep` forces its HostIO formal once
    /// after one `r`: the argument runs after `r`, not at the call.
    h1_rep_suc_walk_suc => (3, "rw");
    /// Promise class: durable invariant. `rep` at `Zero` forces the walk at
    /// `Zero` once.
    h2_rep_zero_walk_zero => (3, "w");
    /// Promise class: durable invariant. `rep` at `Zero` forces the walk at
    /// `Suc Zero` once; the walk performs in its emission.
    h3_rep_zero_walk_suc => (3, "w");
    /// Promise class: durable invariant. `ign` never forces its HostIO formal,
    /// so the walk never runs and no `w` is written.
    j1_ign_suc_walk_suc => (5, "");
    /// Promise class: durable invariant. `ign2` replaces its HostIO formal
    /// with a fresh walk at each self call and never forces either.
    l1_ign2_recursive_argument => (5, "");
    /// Promise class: durable invariant. `rep` forces a pure HostIO tree
    /// after one `r`.
    h6_rep_suc_pure => (7, "r");
    /// Promise class: durable invariant. `rep2` passes its HostIO formal
    /// unchanged through two self calls, then forces it twice in sequence:
    /// two `r`, then the walk twice.
    t2_rep2_twice_walk_zero => (3, "rrww");
    /// Promise class: durable invariant. The deferred argument is a recursive
    /// call whose pure `Box` argument is a computational match; the thunk
    /// body, match included, runs as its own lifted declaration, and the box
    /// reaches 2.
    r5a_hoist_record_projection => (12, "rr");
    /// Promise class: durable invariant. The same match under a lambda inside
    /// the deferred argument runs inside the lifted declaration too.
    r5b_match_under_lambda => (12, "rr");
    /// Promise class: durable invariant. `go a b` recurses on `a` and, at
    /// `Zero`, defers a non-performing body that reads both of its frame's
    /// captures: the lift has two parameters, and only `a = Zero` with
    /// `b = Suc (Suc Zero)` selects 5 (read swapped, the body gives 2).
    /// Evaluator disclosure, not asserted: the runtime-IR evaluator binds
    /// `Var(0)` to the first argument, the reverse of native declaration
    /// binding. On the lift called with the arguments the closure issues it
    /// gives `Failure 2`, and with them reversed `Failure 5`; on the whole
    /// path through `go` it refuses at `rep`'s match on `Var(1)`, which it
    /// binds to the closure. A pre-existing evaluator convention defect.
    r6e_lift_reads_two_captures => (5, "");
}

macro_rules! hostio_refusal_rows {
    ($($(#[$doc:meta])* $name:ident => ($lane:literal, $status:expr, $stdout:expr);)*) => {
        $($(#[$doc])* #[test] fn $name() {
            assert_build_refuses(
                stringify!($name), "E0079", concat!("[", $lane, "]"), $status, $stdout,
            );
        })*
    };
}

hostio_refusal_rows! {
    /// Promise class: durable invariant. A HostIO thunk formal stored in a
    /// constructor field escapes the force convention and is refused.
    x1_rept_box_field_escape => ("host_thunk_formal_escape", 3, "rw");
    /// Promise class: durable invariant. The deferred argument is the
    /// structural result of an enclosing nested-inductive match; a lifted
    /// thunk body cannot reach the builder's frame, so it is refused at
    /// erasure, never lifted. Base 8c894a83 also refuses this program.
    p6_enclosing_ih_thunk => ("host_thunk_body_enclosing_ih", 3, "rw");
}

/// Promise class: durable invariant. The recursive helper keeps the partial
/// application in the normalized checked body; a nonrecursive helper can
/// unfold it away before native lowering. Both lanes must answer 14.
#[test]
fn recursive_hof_accepts_partial_recursive_argument() {
    assert_parity("recursive_hof_accepts_partial_recursive_argument", 14, "");
}

/// Promise class: durable invariant. Explicit eta spelling of the p2 row
/// gives the same interpreter and native exit status, 14.
#[test]
fn p2e_hand_eta_control() {
    assert_parity("p2e_hand_eta_control", 14, "");
}

/// Promise class: transition sentinel, retired when native lowering supports
/// the residual where the callee emits fewer parameters than its checked type
/// declares. Ordinary erasure sees `walko smaller` as emission-saturated; it
/// does not eta-expand the missing type-level argument.
#[test]
fn o1_overapplied_zero() {
    assert_build_refuses("o1_overapplied_zero", "N0001", "Call: callee is not a closure", 3, "w");
}

/// Promise class: transition sentinel, with the same residual as
/// `o1_overapplied_zero` at `Suc` fuel.
#[test]
fn o1_overapplied_suc() {
    assert_build_refuses("o1_overapplied_suc", "N0001", "Call: callee is not a closure", 3, "w");
}

/// Promise class: transition sentinel, retired by native over-application
/// of an emission-saturated call. No recursive callee is first-unfolded, so
/// the eta spelling leaves the call in `main` unchanged and reaches o1's
/// refusal. `e0_three` is the emission-arity control, not the N0001 text.
#[test]
fn o1e_hand_eta_control() {
    assert_build_refuses("o1e_hand_eta_control", "N0001", "Call: callee is not a closure", 3, "w");
}
