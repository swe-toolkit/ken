//! Distinct provenance owners at one call execute with interpreter parity.
#![cfg(target_os = "linux")]

#[path = "support/rt_performing_mixed_owner_relay.rs"]
mod relay;

/// Promise class: durable invariant. MEASURED: native trace, release set,
/// exit status, and terminal equal the interpreter's for the distinct-
/// provenance stage. CLAIMED: W3's instance key admits this program because
/// the required consumer resolves at the worker boundary's selecting
/// ComputationalMatch continuation (Plane A); M-PLANEA restores the typed
/// PlannerInvariant refusal. THE GAP: this fixture has separate provenance
/// owners: at call 386, source 717 has provenance Pred4/emission Spec0 while
/// source 731 has Pred5/Pred5. One owner at one call, emitted under both
/// predeclared and specialization owners at two different source Vis, is in
/// `rt_native_arm_bracket_then_more_work`. One source Vis emitted under both
/// is refused, and no known program reaches that refusal.
/// The core term is built in Rust because its private representation has no
/// source route; its equality with the pre-deletion elaboration was measured
/// once at 15e57bf39 and is not re-checked here.
#[test]
fn distinct_provenance_stage_matches_interpreter_natively() {
    std::thread::Builder::new()
        .name("rt-performing-mixed-owner".to_owned())
        // The sibling branched-source baseline needed 2112 KiB; 16 MiB
        // supplies over sevenfold headroom for this semantic, not depth, test.
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            use std::os::unix::ffi::OsStrExt as _;
            let root = tempfile::tempdir().expect("temporary native-build root");
            std::fs::write(root.path().join("source"), b"0123456789abcdef")
                .expect("the fixture file is readable");
            let mut host = ken_interp::PosixHost::new_at(root.path());
            let (interpreter_env, interpreter_results) = relay::relay_program();
            let interpreted = ken_cli::run_elaborated_program_effect_observation(
                interpreter_env,
                interpreter_results,
                &[],
                &[],
                root.path().as_os_str().as_bytes(),
                &mut host,
            )
            .expect("the interpreter executes the mixed-owner source");
            assert_eq!(
                interpreted
                    .effect_trace
                    .iter()
                    .filter(|event| event.operation == ken_runtime::HostOpV1::FsReadFile)
                    .count(),
                2,
                "the interpreter must reach both source reads"
            );
            let (native_env, native_results) = relay::relay_program();
            let elaborated =
                ken_elaborator::compiler_driver::ElaboratedNativeProgramV1::from_elaborated_env(
                    native_env,
                    ken_elaborator::compiler_driver::CompilerSource::new(
                        "src/main.ken",
                        relay::RELAY_TEMPLATE_SOURCE,
                    ),
                    native_results,
                );
            let compiled =
                ken_elaborator::compiler_driver::prepare_native_program_from_elaborated_v1(
                    "rt_performing_mixed_owner",
                    elaborated,
                )
                .and_then(|preparation| {
                    ken_elaborator::compiler_driver::complete_native_program_preparation(
                        preparation,
                        root.path(),
                        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
                    )
                })
                .expect(
                    "the distinct-provenance stage resolves its consumer at the selecting continuation",
                );
            let native = ken_runtime::run_bound_process_effect_observation(
                &compiled.artifact,
                &ken_runtime::NativeEffectRunOptionsV1 {
                    arguments: Vec::new(),
                    environment: Vec::new(),
                    cwd: root.path().to_owned(),
                    plan_hash: compiled.plan_transport_hash,
                },
            )
            .expect("the native artifact executes to a recorded terminal");
            let non_release = |observation: &ken_runtime::EffectObservation| {
                observation
                    .effect_trace
                    .iter()
                    .filter(|event| event.operation != ken_runtime::HostOpV1::ResourceRelease)
                    .cloned()
                    .collect::<Vec<_>>()
            };
            let release_set = |observation: &ken_runtime::EffectObservation| {
                let mut events = observation
                    .effect_trace
                    .iter()
                    .filter(|event| event.operation == ken_runtime::HostOpV1::ResourceRelease)
                    .map(|event| {
                        format!(
                            "{:?}",
                            (&event.resource_bindings, &event.request, &event.outcome)
                        )
                    })
                    .collect::<Vec<_>>();
                events.sort();
                events
            };
            let interpreter_ops = non_release(&interpreted);
            assert_eq!(
                interpreter_ops
                    .iter()
                    .map(|event| event.operation)
                    .collect::<Vec<_>>(),
                vec![
                    ken_runtime::HostOpV1::FsOpen,
                    ken_runtime::HostOpV1::BufferAllocate,
                    ken_runtime::HostOpV1::FsReadFile,
                    ken_runtime::HostOpV1::FsReadFile,
                ],
                "the oracle really performs both source reads"
            );
            assert_eq!(
                interpreted.exit_status, 72,
                "fixture's distinct-provenance success branch"
            );
            assert_eq!(release_set(&native), release_set(&interpreted));
            let native_ops = non_release(&native);
            assert_eq!(
                native_ops, interpreter_ops,
                "the stage must perform both reads"
            );
            assert_eq!(native.exit_status, interpreted.exit_status);
            assert_eq!(native.terminal_exit, interpreted.terminal_exit);
            assert_eq!(native.terminal_error, interpreted.terminal_error);
        })
        .expect("spawn stated-stack mixed-owner fixture")
        .join()
        .expect("mixed-owner fixture thread");
}
