//! Promise class: normative compatibility vector, 38 §1.9. A checked
//! file-backed mapping reads the real file through both engines, then the
//! inner ResourceBracketOk consumer turns the result into exit 60. Changing
//! the consumer's success arm to a body-Ok must instead produce exit 0.

#![cfg(target_os = "linux")]

const SOURCE: &str = include_str!("fixtures/abi_s6_mapping_file_backed.ken");

fn differential(
    source: &str,
) -> Result<
    (
        ken_runtime::EffectObservation,
        ken_runtime::EffectObservation,
    ),
    String,
> {
    let build = tempfile::tempdir().map_err(|error| format!("build root: {error}"))?;
    let native_root = tempfile::tempdir().map_err(|error| format!("native root: {error}"))?;
    let interpreted_root =
        tempfile::tempdir().map_err(|error| format!("interpreter root: {error}"))?;
    for root in [native_root.path(), interpreted_root.path()] {
        std::fs::write(root.join("mapped.bin"), b"KENFILE!")
            .map_err(|error| format!("seed mapping file: {error}"))?;
    }
    let built = ken_cli::build_native_program_with_roots(
        source,
        ken_cli::SourceFormat::Ken,
        &checked_catalog_roots(),
        "abi_s6_mapping_file_backed",
        build.path(),
        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
    )
    .map_err(|error| format!("native build: {error:?}"))?;
    let native = ken_runtime::run_bound_process_effect_observation(
        &built.artifact,
        &ken_runtime::NativeEffectRunOptionsV1 {
            arguments: Vec::new(),
            environment: Vec::new(),
            cwd: native_root.path().to_owned(),
            plan_hash: built.plan_transport_hash,
        },
    )
    .map_err(|error| format!("native execution: {error:?}"))?;
    let mut host = ken_interp::PosixHost::new_at(interpreted_root.path());
    let interpreted = ken_cli::run_program_effect_observation(
        source,
        ken_cli::SourceFormat::Ken,
        &checked_catalog_roots(),
        &[],
        &[],
        interpreted_root.path().as_os_str().as_encoded_bytes(),
        &mut host,
    )
    .map_err(|error| format!("interpreter execution: {error:?}"))?;
    Ok((interpreted, native))
}

#[test]
fn file_backed_mapping_executes_its_inner_result_consumer_on_both_engines() {
    let (interpreted, native) = differential(SOURCE).expect("file-backed differential");
    assert_eq!(interpreted.exit_status, 60);
    assert_eq!(native.exit_status, 60);
    assert_eq!(interpreted.terminal_error, None);
    assert_eq!(native.terminal_error, None);
    assert_eq!(interpreted.effect_trace, native.effect_trace);
    assert_eq!(interpreted.filesystem_delta, native.filesystem_delta);
    assert_eq!(
        native
            .effect_trace
            .iter()
            .map(|event| event.operation)
            .collect::<Vec<_>>(),
        vec![
            ken_runtime::HostOpV1::FsOpen,
            ken_runtime::HostOpV1::MappingAcquireFile,
            ken_runtime::HostOpV1::MappingReadView,
            ken_runtime::HostOpV1::ResourceRelease,
            ken_runtime::HostOpV1::ResourceRelease,
        ],
    );
    assert!(native.filesystem_delta.is_empty());
    assert!(matches!(
        &native.effect_trace[2].outcome,
        ken_runtime::CanonicalOutcomeV1::Success(ken_runtime::CanonicalReplyV1::Bytes(bytes))
            if bytes.as_slice() == b"NFIL"
    ));
}

/// LANG-AUTHORITY-LEVELS-SAY-WHAT-THEY-ALLOW, AC-2. Promise class: normative compatibility
/// vector. MEASURED: exit and effects of a program that declares the authority to read only and
/// maps a file with the protection of the same name, in both engines. CLAIMED: the bare name is
/// the authority and the qualified one the protection. THE GAP: one program; that the checker
/// keeps the two apart is in `lang_strict_isolated_routes_inc2`.
#[test]
fn a_program_that_only_reads_maps_a_file_that_is_only_read() {
    let source = SOURCE.replace("FullAccess", "ReadOnly");
    let (interpreted, native) = differential(&source).expect("read-only differential");
    assert_eq!((interpreted.exit_status, native.exit_status), (60, 60));
    assert_eq!(interpreted.effect_trace, native.effect_trace);
    let requests = native.effect_trace.iter().filter_map(|event| match &event.request {
        ken_runtime::CanonicalRequestV1::MappingAcquireFile { protection, .. } => Some(*protection),
        _ => None,
    });
    let read_only = ken_host::MappingProtectionV1::ReadOnly;
    assert_eq!(requests.collect::<Vec<_>>(), [read_only]);
}

#[test]
fn inner_resource_bracket_ok_arm_is_not_skipped_or_reapplied() {
    let mutated = SOURCE.replace(
        "ResourceBracketOk _ |-> body_err_io 60",
        "ResourceBracketOk _ |-> body_ok_io",
    );
    let (interpreted, native) = differential(&mutated).expect("consumer-arm mutation differential");
    assert_eq!(interpreted.exit_status, 0);
    assert_eq!(native.exit_status, 0);
    assert_eq!(interpreted.effect_trace, native.effect_trace);
}

fn checked_catalog_roots() -> [std::path::PathBuf; 1] {
    [std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../catalog/packages")]
}
