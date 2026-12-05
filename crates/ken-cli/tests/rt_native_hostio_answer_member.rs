//! Direct-style HostIO answers from static callbacks in admitted members.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

fn row(name: &str, exit: i32, stdout: &[u8], refusal: Option<&str>) {
    row_with_inputs(name, &[("abc", exit, stdout)], refusal);
}

fn row_with_inputs(name: &str, inputs: &[(&str, i32, &[u8])], refusal: Option<&str>) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/native_hostio_answer_member")
        .join(format!("{name}.ken"));
    let root = tempfile::tempdir().unwrap();
    let profile = root.path().join("profile.json");
    fs::write(&profile, PROFILE).unwrap();
    let artifacts = tempfile::tempdir_in(root.path()).unwrap();
    let ken = || {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_ken"));
        cmd.current_dir(root.path());
        cmd
    };
    let interpreted: Vec<_> = inputs
        .iter()
        .map(|&(arg, exit, stdout)| {
            let output = ken()
                .arg("run")
                .arg(&source)
                .args(["--", arg])
                .output()
                .unwrap();
            assert_eq!(
                output.status.code(),
                Some(exit),
                "{name} {arg:?}: {output:?}"
            );
            assert_eq!(output.stdout, stdout, "{name} {arg:?}: interpreter stdout");
            assert!(output.stderr.is_empty(), "{name} {arg:?}: {output:?}");
            output
        })
        .collect();
    let built = ken()
        .arg("native-build")
        .arg(&source)
        .arg(artifacts.path())
        .arg(profile)
        .output()
        .unwrap();
    let stderr = String::from_utf8(built.stderr).unwrap();
    if let Some(refusal) = refusal {
        assert_eq!(built.status.code(), Some(1), "{name}: {stderr}");
        let first = stderr.lines().find(|line| line.starts_with("error["));
        assert!(
            first.is_some_and(|line| line.starts_with("error[E0079]") && line.contains(refusal)),
            "{name}: {stderr}"
        );
        assert!(built.stdout.is_empty());
        assert_eq!(fs::read_dir(artifacts.path()).unwrap().count(), 0);
        return;
    }
    assert!(built.status.success(), "{name}: {stderr}");
    let executable = PathBuf::from(String::from_utf8(built.stdout).unwrap().trim());
    assert!(
        executable.starts_with(artifacts.path()) && executable.is_file(),
        "{name}: {executable:?}"
    );
    for ((arg, _, _), interpreted) in inputs.iter().zip(interpreted) {
        let native = Command::new(&executable)
            .current_dir(root.path())
            .arg(arg)
            .output()
            .unwrap();
        assert_eq!(
            native.status.code(),
            interpreted.status.code(),
            "{name} {arg:?}: {native:?}"
        );
        assert_eq!(
            native.stdout, interpreted.stdout,
            "{name} {arg:?}: native stdout"
        );
        assert_eq!(
            native.stderr, interpreted.stderr,
            "{name} {arg:?}: native stderr"
        );
    }
}

// Durable parity. MEASURED: native and interpreter status and streams
// agree on the same checked source and input, with discriminating effects
// and exit values. CLAIMED: the admitted callback paths preserve answers
// and order. GAP: these are finite witnesses, not all HostIO call shapes.
macro_rules! parity {
    ($($name:ident: $code:literal, $stdout:literal;)*) => {$ (
        #[test]
        fn $name() { row(stringify!($name), $code, $stdout, None); }
    )*};
}

parity! {
    c1_k1: 3, b"";
    c2_k2: 4, b"";
    c2p_k2perf: 4, b"k";
    c2p_alias: 4, b"k";
    c2p_alias2: 4, b"k";
    c3_kperf: 3, b"ggk";
    c3b_twosites: 4, b"gaggb";
    c4_loop: 5, b"ll";
    c7_kvis: 3, b"z";
    c8_pure: 4, b"";
    c8b_pure2: 4, b"";
    v1_nobracket: 0, b"action\n";
    v2_onebracket: 0, b"action\n";
    v3_onebinder: 0, b"action\n";
    v0_wrap3: 0, b"action\n";
    multileaf0: 84, b"";
    t2_carry: 7, b"";
}

#[test]
fn bracket_body_recursion_after_bind_keeps_parity() {
    row("line-wrap-control", 0, b"action\n", None);
}

// Transition sentinels: the carried spine does not certify a direct
// application outside the host fallback scrutinee. These are rule-2 shapes.
macro_rules! outside_fallback_refusal {
    ($($name:ident: $stdout:literal;)*) => {$ (
        #[test]
        fn $name() {
            row(stringify!($name), 0, $stdout, Some(concat!(
                "decl:native-program::main [host_answer_member_not_performed]: ",
                "decl:native-program::run_actions requires a host-lowered closure at formal parameter 6"
            )));
        }
    )*};
}

outside_fallback_refusal! {
    v4_matchbody: b"piped\n";
    v5_onecall: b"terminal\n";
    v6_register: b"action\n";
}

// Refusal sentinel. MEASURED: native build refuses at go's fourth formal,
// with no artifacts; the interpreter runs both the carried-tree and callback
// branches. CLAIMED: no direct-style certificate reaches this data-lane call.
// GAP: a tree-returning callback for this mixed member is not yet supported.
#[test]
fn c10_match_scrutinee() {
    row_with_inputs(
        "c10_match_scrutinee",
        &[("abc", 7, b""), ("", 1, b"k")],
        Some(concat!(
            "decl:native-program::main [host_answer_member_not_performed]: ",
            "decl:native-program::go requires a host-lowered closure at formal parameter 4"
        )),
    );
}

// Transition sentinel, until a checked producer route carries a direct-style
// callback through aggregate fields. MEASURED: the interpreter executes but
// erasure refuses the uncertified formal before artifacts exist. CLAIMED:
// the direct-style path does not treat a matched field as certified. GAP:
// this exercises the non-Lambda route, not every failed Lambda probe.
#[test]
fn g1_boxed_closure() {
    row(
        "g1_boxed_closure",
        5,
        b"l",
        Some(
            "[host_answer_member_not_performed]: decl:native-program::go requires a host-lowered closure at formal parameter 3",
        ),
    );
}
