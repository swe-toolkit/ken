//! A direct self-recursive performed bind runs natively, also where the call is
//! the result of an arm and the action that the match chooses is bound.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

const P2: &str = include_str!("fixtures/px10_recursive_performed_p2.ken");
const P5: &str = include_str!("fixtures/px10_recursive_performed_p5.ken");
const P7: &str = include_str!("fixtures/px10_recursive_performed_p7.ken");
const P8: &str = include_str!("fixtures/px10_recursive_performed_p8.ken");
const P10: &str = include_str!("fixtures/px10_recursive_performed_p10.ken");
const VLET2: &str = include_str!("fixtures/px10_recursive_performed_vlet2.ken");
const VMATCH2: &str = include_str!("fixtures/px10_recursive_performed_vmatch2.ken");
const VMATCH_MIXED: &str = include_str!("fixtures/px10_recursive_performed_vmatch_mixed.ken");

fn with_native_grant(source: &str) -> String {
    let granted = source.replacen(
        "program capabilities FS ReadOnly\n",
        "program capabilities FS ReadOnly, RootExecution Allow\n",
        1,
    );
    assert_ne!(granted, source, "the fixture capability header moved");
    granted
}

fn roots() -> [std::path::PathBuf; 1] {
    [std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")]
}

#[test]
fn p10_direct_recursive_bind_keeps_native_parity() {
    assert_recursive_parity("p10", P10, Some(b"end\n"));
}

#[test]
fn p5_direct_recursive_bind_keeps_native_parity() {
    assert_recursive_parity("p5", P5, Some(b"count\nend\n"));
}

#[test]
fn p7_direct_recursive_bind_keeps_native_parity() {
    assert_recursive_parity("p7", P7, Some(b"count\ntick\ntick\nend\n"));
}

#[test]
fn vlet2_removed_let_direct_recursive_bind_keeps_native_parity() {
    // The unused Let disappears before erasure. This is a direct-call parity
    // row, not a witness of the Let arm, which remains unwitnessed.
    assert_recursive_parity("vlet2", VLET2, Some(b"end\n"));
}

/// The recursive call is the result of an arm, and the action that the match chooses is
/// bound. So the call is not the last step of its procedure, and what it answers is used.
#[test]
fn vmatch2_a_call_that_ends_each_arm_of_a_bound_match_keeps_native_parity() {
    assert_recursive_parity("vmatch2", VMATCH2, Some(b"end\n"));
}

#[test]
fn vmatch_mixed_a_pure_arm_beside_a_call_keeps_native_parity() {
    assert_recursive_parity("vmatch_mixed", VMATCH_MIXED, Some(b"end\n"));
}

/// Durable differential: compare the interpreter and native terminal result,
/// stdout and complete ordered canonical effect trace.
fn assert_recursive_parity(name: &'static str, raw: &'static str, stdout: Option<&'static [u8]>) {
    std::thread::Builder::new()
        .name(format!("px10-b2-c3-parity-{name}"))
        // Scratch 16 MiB workers measured 1564 KiB resident stack on p2/p8;
        // stated 4 MiB leaves 2532 KiB headroom, not an ambient-stack claim.
        .stack_size(4 * 1024 * 1024)
        .spawn(move || {
            let root = tempfile::tempdir().expect("isolated recursive parity root");
            let source = with_native_grant(raw);
            let mut host = ken_interp::PosixHost::new_at(root.path());
            let reference = ken_cli::run_program_effect_observation(
                &source,
                ken_cli::SourceFormat::Ken,
                &roots(),
                &[],
                &[],
                root.path().as_os_str().as_encoded_bytes(),
                &mut host,
            )
            .unwrap_or_else(|error| panic!("{name}: interpreter: {error:?}"));
            let built = ken_cli::build_native_program_with_roots(
                &source,
                ken_cli::SourceFormat::Ken,
                &roots(),
                name,
                root.path().join("native"),
                ken_runtime::boundary_resource_profile::starter_smoke_profile(),
            )
            .unwrap_or_else(|error| panic!("{name}: native build: {error:?}"));
            let native = ken_runtime::run_bound_process_effect_observation(
                &built.artifact,
                &ken_runtime::NativeEffectRunOptionsV1 {
                    arguments: Vec::new(),
                    environment: Vec::new(),
                    cwd: root.path().to_owned(),
                    plan_hash: built.plan_transport_hash,
                },
            )
            .unwrap_or_else(|error| panic!("{name}: native run: {error:?}"));
            assert_eq!(reference.exit_status, 0, "{name}: {reference:?}");
            assert_eq!(
                native.exit_status, reference.exit_status,
                "{name}: native exit"
            );
            assert!(
                reference.stdout.ends_with(b"end\n"),
                "{name}: {reference:?}"
            );
            if let Some(stdout) = stdout {
                assert_eq!(reference.stdout, stdout, "{name}: witness output");
            }
            assert_eq!(native.stdout, reference.stdout, "{name}: stdout");
            assert_eq!(native.terminal_exit, reference.terminal_exit);
            assert_eq!(native.terminal_error, reference.terminal_error);
            assert_eq!(
                native.effect_trace, reference.effect_trace,
                "{name}: effects"
            );
            assert!(!native.effect_trace.is_empty(), "{name}: an effect ran");
        })
        .expect("stated recursive parity worker")
        .join()
        .expect("recursive parity worker completed");
}

#[test]
fn p2_print_only_self_recursion_keeps_native_parity() {
    assert_recursive_parity("p2", P2, None);
}

#[test]
fn p8_other_performing_member_keeps_native_parity() {
    assert_recursive_parity("p8", P8, None);
}
