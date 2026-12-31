//! Public application runner shared by the ken binary and deterministic tests.

mod diagnostic_codes;

/// Selects the source front end used by run_program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceFormat {
    Ken,
    LiterateKen,
}

/// The ordinary process outcome returned after the host tree is fully driven.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProgramOutcome {
    pub exit_status: i32,
}

/// Build one checked Program I source into a linked native process artifact.
/// All process observations remain supplied by the linked artifact at call
/// time; this library operation reads no ambient argv, environment, or cwd.
pub fn build_native_program(
    source: &str,
    format: SourceFormat,
    package_name: &str,
    output_dir: impl AsRef<std::path::Path>,
    profile: impl Into<ken_runtime::ProgramResourcesV1>,
) -> Result<
    ken_elaborator::compiler_driver::NativeProgramBuildOutput,
    ken_elaborator::compiler_driver::NativeProgramBuildError,
> {
    build_native_program_with_roots(source, format, &[], package_name, output_dir, profile)
}

/// Path-bearing callers supply the root discovered from the source file;
/// pathless callers supply their chosen catalog roots explicitly.
pub fn build_native_program_with_roots(
    source: &str,
    format: SourceFormat,
    roots: &[std::path::PathBuf],
    package_name: &str,
    output_dir: impl AsRef<std::path::Path>,
    profile: impl Into<ken_runtime::ProgramResourcesV1>,
) -> Result<
    ken_elaborator::compiler_driver::NativeProgramBuildOutput,
    ken_elaborator::compiler_driver::NativeProgramBuildError,
> {
    let name = match format {
        SourceFormat::Ken => "src/main.ken",
        SourceFormat::LiterateKen => "src/main.ken.md",
    };
    ken_elaborator::compiler_driver::compile_native_program_sources(
        package_name,
        vec![
            ken_elaborator::compiler_driver::CompilerSource::new(name, source)
                .with_roots(roots.to_vec()),
        ],
        output_dir,
        profile,
    )
}

/// The answer of an elaboration, beside the environment that it was made in. An
/// error is one of the prelude.
pub type Elaborated<T = Vec<ken_elaborator::ElabResult>, E = ken_elaborator::ElabError> =
    Result<(ken_elaborator::ElabEnv, Result<T, E>), ken_elaborator::ElabError>;

/// Elaborates a program in the environment that it is given.
pub type Elaborate<'e, T = Vec<ken_elaborator::ElabResult>, E = ken_elaborator::ElabError> =
    dyn Fn(&mut ken_elaborator::ElabEnv) -> Result<T, E> + 'e;

/// Elaborate a program and everything that it imports from source.
pub fn elaborate_from_source<T, E>(elaborate: &Elaborate<'_, T, E>) -> Elaborated<T, E> {
    let mut env = ken_elaborator::ElabEnv::new()?;
    let results = elaborate(&mut env);
    Ok((env, results))
}

/// A failure before an ordinary Ken ProgramOutcome can be produced.
#[derive(Debug)]
pub enum RunError {
    Initialization(ken_elaborator::ElabError),
    Elaboration(ken_elaborator::ElabError),
    DuplicateEntrypoint,
    MissingEntrypoint,
    EntrypointAbiUnavailable,
    MissingCapability { effect: String },
    InvalidEntrypoint { authority: &'static str },
    ConsoleAbiUnavailable,
    RootExecutionObservationUnavailable,
    CapabilityRoot(std::io::Error),
    Io(ken_interp::RunIoError),
}

/// Elaborates and runs one Ken application using only injected process data and
/// the supplied host.
///
/// The host mints declaration-bounded capabilities rooted in its own identity;
/// the program's effects are then driven by the interpreter's real run_io path.
pub fn run_program<H: ken_interp::HostHandler>(
    source: &str,
    format: SourceFormat,
    roots: &[std::path::PathBuf],
    arguments: &[Vec<u8>],
    environment: &[(Vec<u8>, Vec<u8>)],
    cwd: &[u8],
    host: &mut H,
) -> Result<ProgramOutcome, RunError> {
    run_program_with_obligations(
        source,
        format,
        roots,
        arguments,
        environment,
        cwd,
        host,
        |_| {},
    )
}

/// Elaborate and run one Ken application, delivering open-obligation reports
/// after elaboration and before admission or execution.
pub fn run_program_with_obligations<H, F>(
    source: &str,
    format: SourceFormat,
    roots: &[std::path::PathBuf],
    arguments: &[Vec<u8>],
    environment: &[(Vec<u8>, Vec<u8>)],
    cwd: &[u8],
    host: &mut H,
    report_obligations: F,
) -> Result<ProgramOutcome, RunError>
where
    H: ken_interp::HostHandler,
    F: FnMut(&[String]),
{
    let effective_uid = ken_runtime::observe_effective_uid_v1()
        .map_err(|_| RunError::RootExecutionObservationUnavailable)?;
    run_program_inner(
        elaborate_from_source,
        source,
        format,
        roots,
        arguments,
        environment,
        cwd,
        host,
        false,
        effective_uid,
        report_obligations,
        |line| eprintln!("{line}"),
        |_, _| Ok(()),
    )
    .map(|(outcome, _)| outcome)
}

/// The ordinary runner, with one optional observation at the same checked
/// admission seam, before the program's host tree is driven. `environment_for`
/// elaborates the program in an environment of its choice
/// (`elaborate_from_source`).
pub fn run_program_with_resolution_report<E, H, F, R>(
    environment_for: E,
    source: &str,
    format: SourceFormat,
    roots: &[std::path::PathBuf],
    arguments: &[Vec<u8>],
    environment: &[(Vec<u8>, Vec<u8>)],
    cwd: &[u8],
    host: &mut H,
    report_obligations: F,
    report_resolution: R,
) -> Result<ProgramOutcome, RunError>
where
    E: FnOnce(&Elaborate<'_>) -> Elaborated,
    H: ken_interp::HostHandler,
    F: FnMut(&[String]),
    R: FnMut(&ken_elaborator::ElabEnv, &[ken_elaborator::ElabResult]) -> Result<(), RunError>,
{
    let effective_uid = ken_runtime::observe_effective_uid_v1()
        .map_err(|_| RunError::RootExecutionObservationUnavailable)?;
    run_program_inner(
        environment_for,
        source,
        format,
        roots,
        arguments,
        environment,
        cwd,
        host,
        false,
        effective_uid,
        report_obligations,
        |line| eprintln!("{line}"),
        report_resolution,
    )
    .map(|(outcome, _)| outcome)
}

/// Elaborate and run one Ken application while producing the interpreter's
/// canonical host-effect observation from the real dispatch seam.
///
/// The returned filesystem delta is empty because the descriptor-only
/// interpreter host interface exposes no root snapshot. A differential harness
/// may fill that field from its independently captured before/after root state.
pub fn run_program_effect_observation<H: ken_interp::HostHandler>(
    source: &str,
    format: SourceFormat,
    roots: &[std::path::PathBuf],
    arguments: &[Vec<u8>],
    environment: &[(Vec<u8>, Vec<u8>)],
    cwd: &[u8],
    host: &mut H,
) -> Result<ken_runtime::EffectObservation, RunError> {
    let effective_uid = ken_runtime::observe_effective_uid_v1()
        .map_err(|_| RunError::RootExecutionObservationUnavailable)?;
    run_program_inner(
        elaborate_from_source,
        source,
        format,
        roots,
        arguments,
        environment,
        cwd,
        host,
        true,
        effective_uid,
        |_| {},
        |_| {},
        |_, _| Ok(()),
    )
    .map(|(_, observation)| observation.expect("observation requested"))
}

/// Drive a previously elaborated program through the ordinary checked-main
/// admission and host-effect observation path. The relay fixture supplies
/// kernel-checked terms for private compiler identities (spec 30 §4, I row).
#[doc(hidden)]
pub fn run_elaborated_program_effect_observation<H: ken_interp::HostHandler>(
    elab_env: ken_elaborator::ElabEnv,
    results: Vec<ken_elaborator::ElabResult>,
    arguments: &[Vec<u8>],
    environment: &[(Vec<u8>, Vec<u8>)],
    cwd: &[u8],
    host: &mut H,
) -> Result<ken_runtime::EffectObservation, RunError> {
    let effective_uid = ken_runtime::observe_effective_uid_v1()
        .map_err(|_| RunError::RootExecutionObservationUnavailable)?;
    run_elaborated_inner(
        elab_env,
        results,
        ken_elaborator::program_admission::MainSelection::Isolated,
        arguments,
        environment,
        cwd,
        host,
        true,
        effective_uid,
        |_| {},
        |_| {},
        |_, _| Ok(()),
    )
    .map(|(_, observation)| observation.expect("observation requested"))
}

/// Load a catalog entry once and run the checked main owned by that entry.
/// Dependency main declarations cannot become the selected entrypoint.
pub fn run_loaded_catalog_unit_with_resolution_report<E, H, F, R>(
    environment_for: E,
    unit: &ken_elaborator::modules::CatalogModulePath,
    arguments: &[Vec<u8>],
    environment: &[(Vec<u8>, Vec<u8>)],
    cwd: &[u8],
    host: &mut H,
    report_obligations: F,
    report_resolution: R,
) -> Result<ProgramOutcome, RunError>
where
    E: FnOnce(&Elaborate<'_>) -> Elaborated,
    H: ken_interp::HostHandler,
    F: FnMut(&[String]),
    R: FnMut(&ken_elaborator::ElabEnv, &[ken_elaborator::ElabResult]) -> Result<(), RunError>,
{
    let effective_uid = ken_runtime::observe_effective_uid_v1()
        .map_err(|_| RunError::RootExecutionObservationUnavailable)?;
    let (env, results) = environment_for(&|env| {
        env.elaborate_module_from_roots_v1(&[unit.root.clone()], &unit.entry)
    })
    .map_err(RunError::Initialization)?;
    results.map_err(|error| match error {
        ken_elaborator::ElabError::DuplicateDefinition { ref name, .. }
            if name == &format!("{}.main", unit.entry) =>
        {
            RunError::DuplicateEntrypoint
        }
        other => RunError::Elaboration(other),
    })?;
    let results = env
        .module_state
        .root_results_for_report(&unit.entry)
        .ok_or(RunError::MissingEntrypoint)?
        .to_vec();
    run_elaborated_inner(
        env,
        results,
        ken_elaborator::program_admission::MainSelection::LoadedUnit(&unit.entry),
        arguments,
        environment,
        cwd,
        host,
        false,
        effective_uid,
        report_obligations,
        |line| eprintln!("{line}"),
        report_resolution,
    )
    .map(|(outcome, _)| outcome)
}

fn run_program_inner<E, H, F, G, R>(
    environment_for: E,
    source: &str,
    format: SourceFormat,
    roots: &[std::path::PathBuf],
    arguments: &[Vec<u8>],
    environment: &[(Vec<u8>, Vec<u8>)],
    cwd: &[u8],
    host: &mut H,
    observe_effects: bool,
    effective_uid: ken_runtime::EffectiveUidSnapshotV1,
    report_obligations: F,
    report_terminal_error: G,
    report_resolution: R,
) -> Result<(ProgramOutcome, Option<ken_runtime::EffectObservation>), RunError>
where
    E: FnOnce(&Elaborate<'_>) -> Elaborated,
    H: ken_interp::HostHandler,
    F: FnMut(&[String]),
    G: FnMut(&str),
    R: FnMut(&ken_elaborator::ElabEnv, &[ken_elaborator::ElabResult]) -> Result<(), RunError>,
{
    let (elab_env, results) = environment_for(&|elab_env| match format {
        SourceFormat::Ken => elab_env.elaborate_isolated_file_strict_v1(roots, source),
        SourceFormat::LiterateKen => {
            elab_env.elaborate_isolated_ken_md_file_strict_v1(roots, source)
        }
    })
    .map_err(RunError::Initialization)?;
    let results = match results {
        Ok(results) => results,
        Err(error) => {
            return match error {
                ken_elaborator::ElabError::DuplicateDefinition { ref name, .. }
                    if name == "main" =>
                {
                    Err(RunError::DuplicateEntrypoint)
                }
                other => Err(RunError::Elaboration(other)),
            };
        }
    };
    run_elaborated_inner(
        elab_env,
        results,
        ken_elaborator::program_admission::MainSelection::Isolated,
        arguments,
        environment,
        cwd,
        host,
        observe_effects,
        effective_uid,
        report_obligations,
        report_terminal_error,
        report_resolution,
    )
}

fn run_elaborated_inner<H, F, G, R>(
    elab_env: ken_elaborator::ElabEnv,
    results: Vec<ken_elaborator::ElabResult>,
    selection: ken_elaborator::program_admission::MainSelection<'_>,
    arguments: &[Vec<u8>],
    environment: &[(Vec<u8>, Vec<u8>)],
    cwd: &[u8],
    host: &mut H,
    observe_effects: bool,
    effective_uid: ken_runtime::EffectiveUidSnapshotV1,
    mut report_obligations: F,
    mut report_terminal_error: G,
    mut report_resolution: R,
) -> Result<(ProgramOutcome, Option<ken_runtime::EffectObservation>), RunError>
where
    H: ken_interp::HostHandler,
    F: FnMut(&[String]),
    G: FnMut(&str),
    R: FnMut(&ken_elaborator::ElabEnv, &[ken_elaborator::ElabResult]) -> Result<(), RunError>,
{
    let reports = ken_elaborator::render_open_obligations_of_run(&elab_env, &results);
    report_obligations(&reports);

    let admitted = ken_elaborator::program_admission::admit_selected_main(&elab_env, selection)
        .map_err(map_program_admission_error)?;
    if ken_runtime::admit_root_execution(effective_uid, admitted.allow_root_execution).is_err() {
        let terminal_error = ken_runtime::TerminalErrorV1::RootExecutionDenied;
        if !observe_effects {
            report_terminal_error(&diagnostic_codes::terminal_error_line(
                &terminal_error,
                "ken run: root execution denied",
            ));
        }
        let exit_status =
            ken_runtime::process_exit_status(ken_runtime::ProcessExitCode::Failure(0)).status;
        return Ok((
            ProgramOutcome { exit_status },
            observe_effects.then_some(ken_runtime::EffectObservation {
                stdout: Vec::new(),
                stderr: Vec::new(),
                filesystem_delta: Vec::new(),
                terminal_error: Some(terminal_error),
                effect_trace: Vec::new(),
                terminal_exit: ken_runtime::TerminalExitClass::ControlledTrap,
                exit_status,
            }),
        ));
    }
    report_resolution(&elab_env, &results)?;
    let main_id = admitted.main;
    let declared_fs = DeclaredFsAuthority {
        name: match admitted.authority_name.as_str() {
            "NoAccess" => "NoAccess",
            "ReadOnly" => "ReadOnly",
            "FullAccess" => "FullAccess",
            _ => unreachable!("admission returned an unknown authority"),
        },
        authority: admitted.authority,
        constructor_id: admitted.authority_constructor,
    };

    let console_ids = ken_interp::ConsoleIds::from_elab(&elab_env.prelude_env)
        .ok_or(RunError::ConsoleAbiUnavailable)?;
    let fs_ids = ken_interp::FSIds::from_elab(&elab_env.prelude_env);
    let clock_ids = ken_interp::ClockIds::from_elab(&elab_env.prelude_env);
    let cap = match host.mint_fs_cap_for_root(
        declared_fs.authority,
        &admitted.fs_root_spec,
        admitted.symlink,
        effective_uid,
    ) {
        Ok(cap) => {
            let cap = if admitted.process_declared {
                cap.with_declared_process_grant()
            } else {
                cap
            };
            let cap = cap.with_declared_net_grant(&admitted.net_classes);
            // Spec 38 §1.13.3: the declared table is read once, here, and
            // its parsed contents or load failure are fixed for the run.
            let cap = match &admitted.resolve_table {
                Some(table) => cap.with_declared_resolver(ken_runtime::load_resolver_table_v1(
                    table,
                    effective_uid,
                )),
                None => cap,
            };
            ken_interp::EvalVal::Cap(cap)
        }
        Err(error) => {
            let Some(failure) = error
                .get_ref()
                .and_then(|source| {
                    source.downcast_ref::<ken_runtime::HomeRootResolutionFailureV1>()
                })
                .cloned()
            else {
                return Err(RunError::CapabilityRoot(error));
            };
            let terminal_error = ken_runtime::TerminalErrorV1::HomeRootResolutionFailed(failure);
            if !observe_effects {
                report_terminal_error(&diagnostic_codes::terminal_error_line(
                    &terminal_error,
                    &format!("ken run: filesystem capability home root unavailable: {error}"),
                ));
            }
            let exit_status =
                ken_runtime::process_exit_status(ken_runtime::ProcessExitCode::Failure(0)).status;
            return Ok((
                ProgramOutcome { exit_status },
                observe_effects.then_some(ken_runtime::EffectObservation {
                    stdout: Vec::new(),
                    stderr: Vec::new(),
                    filesystem_delta: Vec::new(),
                    terminal_error: Some(terminal_error),
                    effect_trace: Vec::new(),
                    terminal_exit: ken_runtime::TerminalExitClass::ControlledTrap,
                    exit_status,
                }),
            ));
        }
    };
    let mut store = build_eval_store(&elab_env);
    let coproduct_ids = ken_interp::CoproductIds {
        inl_id: elab_env.prelude_env.inl_id,
        inr_id: elab_env.prelude_env.inr_id,
    };
    let success_id = elab_env.prelude_env.runtime_roles.exit_success;
    let failure_id = elab_env.prelude_env.runtime_roles.exit_failure;
    // One scope for the whole run, so a constant is evaluated once however many
    // host operations use it.
    ken_interp::with_program_scope(&elab_env.env, &mut store, |store| {
        let tree = apply_entrypoint(
            &elab_env,
            main_id,
            arguments,
            environment,
            cwd,
            declared_fs,
            cap,
            store,
        );
        if observe_effects {
            let observation = ken_interp::run_io_effect_observation(
                tree,
                host,
                &console_ids,
                fs_ids.as_ref(),
                clock_ids.as_ref(),
                Some(&coproduct_ids),
                &elab_env.env,
                store,
                success_id,
                failure_id,
            );
            return Ok((
                ProgramOutcome {
                    exit_status: observation.exit_status,
                },
                Some(observation),
            ));
        }
        let final_value = match ken_interp::run_io(
            tree,
            host,
            &console_ids,
            fs_ids.as_ref(),
            clock_ids.as_ref(),
            Some(&coproduct_ids),
            &elab_env.env,
            store,
        ) {
            Ok(value) => value,
            Err(error) => {
                let _ = host.console_finish_line(ken_interp::ConsoleStream::Stderr);
                return Err(RunError::Io(error));
            }
        };
        Ok((
            ProgramOutcome {
                exit_status: exit_status_with_reporter(
                    &final_value,
                    success_id,
                    failure_id,
                    |line| {
                        let _ = host.console_finish_line(ken_interp::ConsoleStream::Stderr);
                        report_terminal_error(line)
                    },
                ),
            },
            None,
        ))
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DeclaredFsAuthority {
    name: &'static str,
    authority: ken_elaborator::capabilities::Authority,
    constructor_id: ken_kernel::GlobalId,
}

fn map_program_admission_error(
    error: ken_elaborator::program_admission::ProgramAdmissionError,
) -> RunError {
    use ken_elaborator::program_admission::ProgramAdmissionError;
    match error {
        ProgramAdmissionError::MissingMain => RunError::MissingEntrypoint,
        ProgramAdmissionError::MissingProgramBoundary => RunError::EntrypointAbiUnavailable,
        ProgramAdmissionError::MissingCapability { effect }
        | ProgramAdmissionError::DuplicateCapability { effect } => RunError::MissingCapability {
            effect: effect.to_string(),
        },
        ProgramAdmissionError::ProcessRequiresFullFs
        | ProgramAdmissionError::NetUnixRequiresFullFs
        | ProgramAdmissionError::UnsupportedEffectRow => RunError::InvalidEntrypoint {
            authority: "declared",
        },
        ProgramAdmissionError::InvalidMainAbi { authority } => RunError::InvalidEntrypoint {
            authority: match authority.as_str() {
                "NoAccess" => "NoAccess",
                "ReadOnly" => "ReadOnly",
                "FullAccess" => "FullAccess",
                _ => "declared",
            },
        },
    }
}

fn constructor_value(
    id: ken_kernel::GlobalId,
    args: Vec<ken_interp::EvalVal>,
) -> ken_interp::EvalVal {
    ken_interp::EvalVal::Ctor {
        id,
        args: ken_interp::Fields::new(args),
    }
}

fn apply_entrypoint(
    elab_env: &ken_elaborator::ElabEnv,
    main_id: ken_kernel::GlobalId,
    arguments: &[Vec<u8>],
    environment: &[(Vec<u8>, Vec<u8>)],
    cwd: &[u8],
    declared_fs: DeclaredFsAuthority,
    cap: ken_interp::EvalVal,
    store: &mut ken_interp::EvalStore,
) -> ken_interp::EvalVal {
    let mut tree = ken_interp::eval(
        &[],
        &ken_kernel::Term::const_(main_id, vec![]),
        &elab_env.env,
        store,
    );
    let input = process_input_value(elab_env, arguments, environment, cwd, store);
    tree = ken_interp::apply(tree, input, &elab_env.env, store);

    // SECURITY: the FS authority comes only from the parsed root declaration.
    // FullAccess remains coarse and is not path-confined until CA4/I-5. Console is
    // ambient process context (stdio), so ProgramCaps deliberately has no
    // Console field and the runner mints no Console capability.
    let mut caps = ken_interp::eval(
        &[],
        &ken_kernel::Term::constructor(
            elab_env.prelude_env.runtime_roles.program_caps_constructor,
            vec![],
        ),
        &elab_env.env,
        store,
    );
    caps = ken_interp::apply(
        caps,
        constructor_value(declared_fs.constructor_id, vec![]),
        &elab_env.env,
        store,
    );
    caps = ken_interp::apply(caps, cap, &elab_env.env, store);
    ken_interp::apply(tree, caps, &elab_env.env, store)
}

fn list_value(
    nil_id: ken_kernel::GlobalId,
    cons_id: ken_kernel::GlobalId,
    elem: ken_interp::EvalVal,
    values: impl IntoIterator<Item = ken_interp::EvalVal>,
) -> ken_interp::EvalVal {
    let values: Vec<_> = values.into_iter().collect();
    values.into_iter().rev().fold(
        constructor_value(nil_id, vec![elem.clone()]),
        |tail, head| constructor_value(cons_id, vec![elem.clone(), head, tail]),
    )
}

fn process_input_value(
    elab_env: &ken_elaborator::ElabEnv,
    arguments: &[Vec<u8>],
    environment: &[(Vec<u8>, Vec<u8>)],
    cwd: &[u8],
    store: &mut ken_interp::EvalStore,
) -> ken_interp::EvalVal {
    use ken_interp::eval::{checked_type_value, type_value_slots};
    use ken_interp::EvalVal;

    let env = &elab_env.env;
    let roles = &elab_env.prelude_env;
    let fields = env
        .constructor(roles.runtime_roles.process_input)
        .and_then(|(decl, index)| decl.constructors.get(index))
        .map(|ctor| ctor.args.as_slice());
    let list_family = env.constructor(roles.nil_id).map(|(decl, _)| decl.id);
    let list_elem = |field: Option<&ken_kernel::Term>, store: &mut ken_interp::EvalStore| {
        field
            .zip(list_family)
            .and_then(|(field, family)| {
                type_value_slots(&checked_type_value(field, env, store), family, env)
            })
            .filter(|slots| slots.len() == 1)
            .and_then(|mut slots| slots.pop())
            .unwrap_or(EvalVal::Unknown)
    };
    let arg_elem = list_elem(fields.and_then(|fields| fields.first()), store);
    let env_elem = list_elem(fields.and_then(|fields| fields.get(1)), store);
    let prod_slots = env
        .constructor(roles.mkprod_id)
        .and_then(|(decl, _)| type_value_slots(&env_elem, decl.id, env))
        .filter(|slots| slots.len() == 2)
        .unwrap_or_else(|| vec![EvalVal::Unknown, EvalVal::Unknown]);
    let arguments = list_value(
        elab_env.prelude_env.nil_id,
        elab_env.prelude_env.cons_id,
        arg_elem,
        arguments.iter().cloned().map(ken_interp::EvalVal::Bytes),
    );
    let environment = environment.iter().cloned().map(|(key, value)| {
        constructor_value(
            elab_env.prelude_env.mkprod_id,
            vec![
                prod_slots[0].clone(),
                prod_slots[1].clone(),
                ken_interp::EvalVal::Bytes(key),
                ken_interp::EvalVal::Bytes(value),
            ],
        )
    });
    let environment = list_value(
        elab_env.prelude_env.nil_id,
        elab_env.prelude_env.cons_id,
        env_elem,
        environment,
    );
    constructor_value(
        elab_env.prelude_env.runtime_roles.process_input,
        vec![
            arguments,
            environment,
            ken_interp::EvalVal::Bytes(cwd.to_vec()),
        ],
    )
}

#[cfg(test)]
fn exit_status(
    value: &ken_interp::EvalVal,
    success_id: ken_kernel::GlobalId,
    failure_id: ken_kernel::GlobalId,
) -> i32 {
    exit_status_with_reporter(value, success_id, failure_id, |line| eprintln!("{line}"))
}

fn exit_status_with_reporter(
    value: &ken_interp::EvalVal,
    success_id: ken_kernel::GlobalId,
    failure_id: ken_kernel::GlobalId,
    mut report_terminal_error: impl FnMut(&str),
) -> i32 {
    let exit_code = match value {
        ken_interp::EvalVal::Ctor { id, .. } if *id == success_id => {
            ken_runtime::ProcessExitCode::Success
        }
        ken_interp::EvalVal::Ctor { id, args, .. } if *id == failure_id => match args.first() {
            Some(ken_interp::EvalVal::Int(code)) => ken_runtime::ProcessExitCode::Failure(*code),
            _ => ken_runtime::ProcessExitCode::MalformedFailure,
        },
        _ => ken_runtime::ProcessExitCode::Malformed,
    };
    let mapped = ken_runtime::process_exit_status(exit_code);
    if let Some(report) = mapped.trap_report {
        let terminal_error = ken_runtime::TerminalErrorV1::MalformedHostAbiField;
        report_terminal_error(&diagnostic_codes::terminal_error_line(
            &terminal_error,
            &format!("ken run: {report}"),
        ));
    }
    mapped.status
}

fn lit_to_eval(
    v: &ken_elaborator::NumericLitVal,
    mkdecimalpair_id: ken_kernel::GlobalId,
) -> ken_interp::EvalVal {
    use ken_elaborator::NumericLitVal;
    match v {
        NumericLitVal::Int(n) => ken_interp::EvalVal::from(n.clone()),
        NumericLitVal::Float(f) => ken_interp::EvalVal::Float(*f),
        NumericLitVal::Float32(f) => ken_interp::EvalVal::Float32(*f),
        NumericLitVal::Decimal { coeff, exp } => {
            ken_interp::decimal_value(mkdecimalpair_id, coeff.clone(), *exp)
        }
        NumericLitVal::Str(s) => ken_interp::EvalVal::Str(s.clone()),
        NumericLitVal::Bytes(b) => ken_interp::EvalVal::Bytes(b.clone()),
    }
}

/// Build an `EvalStore` pre-wired with everything `ken-interp` needs beyond
/// the eliminator/reduction machinery itself: the elaborator's numeric-
/// literal map and the prelude's List-constructor ids
/// (`string_to_list_char`/`list_char_to_string`). Every acceptance test wires
/// these fields by hand; a production entry point (`run_file`, the REPL's
/// `Session`) that forgets one doesn't crash — the affected op just degrades
/// to `Neutral` (`ken-interp`'s "never silently wrong" default) — so the gap
/// is easy to miss. This is the second such gap VAL2 surfaced (`console_ids`
/// → console-harvest-fix; now `list_char_ids` → this WP); one shared builder
/// for every production call site means a third forgotten field can't recur
/// (subsume-don't-proliferate, `docs/PRINCIPLES.md`). Console IDs are
/// deliberately NOT included here — they're `run_file`-specific harvested
/// state with their own "Language layer pending" failure mode, not a plain
/// store field every caller needs.
#[doc(hidden)]
pub fn build_eval_store(elab_env: &ken_elaborator::ElabEnv) -> ken_interp::EvalStore {
    let mut store = ken_interp::EvalStore::for_prelude(&elab_env.prelude_env);
    let mkdecimalpair_id = elab_env.prelude_env.mkdecimalpair_id;
    for (id, lit) in &elab_env.num_values {
        let val = lit_to_eval(lit, mkdecimalpair_id);
        store.num_values.insert(*id, val);
    }
    store.list_char_ids = Some(ken_interp::eval::ListCharIds {
        nil_id: elab_env.prelude_env.nil_id,
        cons_id: elab_env.prelude_env.cons_id,
    });
    store
}

#[cfg(test)]
#[path = "process_input_type_slot_tests.rs"]
mod process_input_type_slot_tests;

#[cfg(test)]
mod entrypoint_tests {
    use super::*;

    fn elaborate_program(source: &str) -> ken_elaborator::ElabEnv {
        let mut env = ken_elaborator::ElabEnv::new().expect("prelude");
        env.set_catalog_roots_v1(&strict_roots())
            .expect("checked catalog root");
        env.elaborate_file(source).expect("program elaborates");
        env
    }

    fn coproduct_ids(env: &ken_elaborator::ElabEnv) -> ken_interp::CoproductIds {
        ken_interp::CoproductIds {
            inl_id: env.prelude_env.inl_id,
            inr_id: env.prelude_env.inr_id,
        }
    }

    #[test]
    fn declared_afull_mints_runner_caps_and_writes_through_capture_host() {
        let env = elaborate_program(
            r#"program capabilities FS FullAccess
import Capability.Process.Exit (host_bind, host_fs, host_pure)
import Capability.Filesystem.Authority (writeFile)
proc main (_input : ProcessInput) (caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS] =
  match caps {
    ProgramCaps.MkProgramCaps cap |->
      host_bind FullAccess (Result FileError Unit) ExitCode
        (host_fs FullAccess (Result FileError Unit)
          (writeFile cap (bytes_encode "root/out") CreatePolicy.CreateNew (bytes_encode "lit")))
        (\_. host_pure FullAccess ExitCode ExitCode.Success)
  }"#,
        );
        let admitted = ken_elaborator::program_admission::admit_checked_main(&env)
            .expect("checked main admitted");
        let declared = DeclaredFsAuthority {
            name: "FullAccess",
            authority: admitted.authority,
            constructor_id: admitted.authority_constructor,
        };
        let main_id = *env.globals.get("main").expect("main");
        assert_eq!(admitted.main, main_id);

        let console = ken_interp::ConsoleIds::from_elab(&env.prelude_env).expect("Console ABI");
        let fs = ken_interp::FSIds::from_elab(&env.prelude_env).expect("FS ABI");
        let mut host = ken_interp::CaptureHost::new(Vec::new());
        host.insert_directory(b"root".to_vec());
        let cap = ken_interp::EvalVal::Cap(host.mint_fs_cap(declared.authority));
        let mut store = build_eval_store(&env);
        let tree = apply_entrypoint(&env, main_id, &[], &[], b"", declared, cap, &mut store);
        let result = ken_interp::run_io(
            tree,
            &mut host,
            &console,
            Some(&fs),
            None,
            Some(&coproduct_ids(&env)),
            &env.env,
            &mut store,
        )
        .expect("declared FullAccess write runs");
        assert!(matches!(
            result,
            ken_interp::EvalVal::Ctor { id, .. }
                if id == *env.globals.get("ExitCode.Success").expect("ExitCode.Success")
        ));
        assert_eq!(
            host.fs_trace(),
            &[ken_interp::FsTrace::WriteFile {
                path: b"root/out".to_vec(),
                policy: ken_interp::HostCreatePolicy::CreateNew,
                bytes: b"lit".to_vec(),
            }]
        );
    }

    #[test]
    fn fs_effect_without_declared_family_is_named_static_rejection() {
        let source = r#"program
import Capability.Process.Exit (host_bind, host_fs, host_pure)
import Capability.Filesystem.Authority (readFile)
proc main (_input : ProcessInput) (caps : ProgramCaps ReadOnly)
  : HostIO ReadOnly ExitCode visits [FS] =
  match caps {
    ProgramCaps.MkProgramCaps cap |->
      host_bind ReadOnly (Result FileError Bytes) ExitCode
        (host_fs ReadOnly (Result FileError Bytes)
          (readFile ReadOnly cap (bytes_encode "missing")))
        (\_. host_pure ReadOnly ExitCode ExitCode.Success)
  }"#;
        let mut env = ken_elaborator::ElabEnv::new().expect("prelude");
        env.set_catalog_roots_v1(&strict_roots())
            .expect("checked catalog root");
        let error = env
            .elaborate_file(source)
            .expect_err("an FS effect requires a declared FS capability");
        match error {
            ken_elaborator::ElabError::MissingCapability { effect, .. } => {
                assert_eq!(effect, "FS")
            }
            other => panic!("expected MissingCapability {{ effect = FS }}, got {other:?}"),
        }

        // The same imported source must reach the capability gate under Strict.
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../catalog/packages")
            .canonicalize()
            .expect("catalog root");
        let mut strict = ken_elaborator::ElabEnv::new().expect("prelude");
        match strict.elaborate_isolated_file_strict_v1(&[root], source) {
            Err(ken_elaborator::ElabError::MissingCapability { effect, .. }) => {
                assert_eq!(effect, "FS")
            }
            Err(other) => panic!("Strict changed the refusal: {other:?}"),
            Ok(_) => panic!("Strict admitted an undeclared FS capability"),
        }
    }

    #[test]
    fn runner_has_no_implicit_fs_authority_default() {
        let env = elaborate_program("program\n");
        assert!(env
            .boundary_header()
            .and_then(|header| header.capabilities.as_ref())
            .is_none_or(|caps| caps.iter().all(|cap| cap.family != "FS")));
    }

    #[test]
    fn apartial_write_returns_named_denial_before_capture_host_syscall() {
        let env = elaborate_program("program capabilities FS ReadOnly\n");
        let console = ken_interp::ConsoleIds::from_elab(&env.prelude_env).expect("Console ABI");
        let fs = ken_interp::FSIds::from_elab(&env.prelude_env).expect("FS ABI");
        let mut host = ken_interp::CaptureHost::new(Vec::new());
        host.insert_directory(b"root".to_vec());
        let cap =
            ken_interp::EvalVal::Cap(host.mint_fs_cap(ken_elaborator::capabilities::AUTH_READ_ONLY));
        let mut store = build_eval_store(&env);
        let mut tree = ken_interp::eval(
            &[],
            &ken_kernel::Term::const_(
                *env.globals.get("write_file").expect("raw I-3 producer"),
                vec![],
            ),
            &env.env,
            &mut store,
        );
        for argument in [
            constructor_value(env.globals["ReadOnly"], vec![]),
            cap,
            ken_interp::EvalVal::Bytes(b"root/denied".to_vec()),
            constructor_value(fs.create_new_id, vec![]),
            ken_interp::EvalVal::Bytes(b"no".to_vec()),
        ] {
            tree = ken_interp::apply(tree, argument, &env.env, &mut store);
        }
        let result = ken_interp::run_io(
            tree,
            &mut host,
            &console,
            Some(&fs),
            None,
            None,
            &env.env,
            &mut store,
        )
        .expect("denial is a total FileError result");
        let kind = match result {
            ken_interp::EvalVal::Ctor { id, args, .. } if id == console.err_id => {
                match args.get(2) {
                    Some(ken_interp::EvalVal::Ctor { id, args, .. })
                        if *id == fs.mk_file_error_id =>
                    {
                        match args.get(2) {
                            Some(ken_interp::EvalVal::Ctor { id, .. }) => *id,
                            other => panic!("FileError kind missing: {other:?}"),
                        }
                    }
                    other => panic!("expected FileError payload: {other:?}"),
                }
            }
            other => panic!("expected Err(FileError): {other:?}"),
        };
        assert_eq!(kind, console.capabilitydenied_id);
        assert!(host.fs_trace().is_empty(), "denial must precede syscall");
        assert!(!host.fs_nodes().contains_key(b"root/denied".as_slice()));
    }

    #[test]
    fn anone_readfile_reaches_named_denial_before_capture_host_syscall() {
        let env = elaborate_program("program capabilities FS NoAccess\n");
        let console = ken_interp::ConsoleIds::from_elab(&env.prelude_env).expect("Console ABI");
        let fs = ken_interp::FSIds::from_elab(&env.prelude_env).expect("FS ABI");
        let mut host = ken_interp::CaptureHost::new(Vec::new());
        host.insert_directory(b"root".to_vec());
        host.insert_file(b"root/input".to_vec(), b"secret".to_vec());
        let cap =
            ken_interp::EvalVal::Cap(host.mint_fs_cap(ken_elaborator::capabilities::AUTH_NO_ACCESS));
        let mut store = build_eval_store(&env);
        let mut tree = ken_interp::eval(
            &[],
            &ken_kernel::Term::const_(
                *env.globals.get("readFile").expect("typed read wrapper"),
                vec![],
            ),
            &env.env,
            &mut store,
        );
        for argument in [
            constructor_value(env.globals["NoAccess"], vec![]),
            cap,
            ken_interp::EvalVal::Bytes(b"root/input".to_vec()),
        ] {
            tree = ken_interp::apply(tree, argument, &env.env, &mut store);
        }
        let result = ken_interp::run_io(
            tree,
            &mut host,
            &console,
            Some(&fs),
            None,
            None,
            &env.env,
            &mut store,
        )
        .expect("NoAccess denial is a total FileError result");
        let kind = match result {
            ken_interp::EvalVal::Ctor { id, args, .. } if id == console.err_id => {
                match args.get(2) {
                    Some(ken_interp::EvalVal::Ctor { id, args, .. })
                        if *id == fs.mk_file_error_id =>
                    {
                        match args.get(2) {
                            Some(ken_interp::EvalVal::Ctor { id, .. }) => *id,
                            other => panic!("FileError kind missing: {other:?}"),
                        }
                    }
                    other => panic!("expected FileError payload: {other:?}"),
                }
            }
            other => panic!("expected Err(FileError): {other:?}"),
        };
        assert_eq!(kind, console.capabilitydenied_id);
        assert!(host.fs_trace().is_empty(), "denial must precede syscall");
    }

    #[test]
    fn apartial_cannot_apply_afull_writefile_wrapper() {
        let mut env = ken_elaborator::ElabEnv::new().expect("prelude");
        env.set_catalog_roots_v1(&strict_roots())
            .expect("checked catalog root");
        let error = env
            .elaborate_file(
                r#"import Capability.Filesystem.Authority (FS, writeFile)
proc rejected (cap : Cap ReadOnly)
  : FS FullAccess (Result FileError Unit) visits [FS] =
  writeFile cap (bytes_encode "out") CreatePolicy.CreateNew (bytes_encode "no")"#,
            )
            .expect_err("ReadOnly must not satisfy writeFile's FullAccess argument");
        assert!(matches!(
            error,
            ken_elaborator::ElabError::KernelRejected {
                error: ken_kernel::KernelError::TypeMismatch { .. },
                ..
            }
        ));
    }

    #[test]
    fn exit_code_mapping_is_total_and_failure_zero_fails_closed() {
        let success = ken_kernel::GlobalId(1);
        let failure = ken_kernel::GlobalId(2);
        assert_eq!(
            exit_status(&constructor_value(success, vec![]), success, failure),
            0
        );
        for (payload, expected) in [(3, 3), (255, 255), (0, 1)] {
            assert_eq!(
                exit_status(
                    &constructor_value(failure, vec![ken_interp::EvalVal::Int(payload)]),
                    success,
                    failure,
                ),
                expected
            );
        }
    }

    fn root_program(allow_root: bool) -> String {
        let marker = if allow_root {
            ", RootExecution Allow"
        } else {
            ""
        };
        format!(
            r#"program capabilities FS ReadOnly{marker}
proc main (_input : ProcessInput) (_caps : ProgramCaps ReadOnly)
  : HostIO ReadOnly ExitCode visits [Console] =
  host_bind ReadOnly (Result IOError Unit) ExitCode
       (host_console ReadOnly (Result IOError Unit)
         (write ConsoleStream.Stdout (bytes_encode "admitted")))
       (\_ . host_pure ReadOnly ExitCode ExitCode.Success)
"#
        )
    }

    fn strict_root_program(allow_root: bool) -> String {
        root_program(allow_root).replacen(
            "\nproc main",
            "\nimport Capability.Console.Text (write)\n\
             import Capability.Process.Exit (host_bind, host_console, host_pure)\nproc main",
            1,
        )
    }

    fn strict_roots() -> [std::path::PathBuf; 1] {
        [std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")]
    }

    fn run_with_scripted_uid(
        effective_uid: u32,
        allow_root: bool,
        arguments: &[Vec<u8>],
        environment: &[(Vec<u8>, Vec<u8>)],
    ) -> (ken_runtime::EffectObservation, ken_interp::CaptureHost) {
        let mut host = ken_interp::CaptureHost::new(Vec::new());
        let (_, observation) = run_program_inner(
            elaborate_from_source,
            &strict_root_program(allow_root),
            SourceFormat::Ken,
            &strict_roots(),
            arguments,
            environment,
            b".",
            &mut host,
            true,
            ken_runtime::EffectiveUidSnapshotV1::scripted(effective_uid),
            |_| {},
            |_| {},
            |_, _| Ok(()),
        )
        .expect("checked program reaches the real interpreter runner");
        (observation.expect("observation requested"), host)
    }

    #[test]
    fn root_admission_precedes_host_leaves_and_marker_flips_the_same_program() {
        let (denied, denied_host) = run_with_scripted_uid(0, false, &[], &[]);
        assert_eq!(denied.exit_status, 1);
        assert_eq!(
            denied.terminal_error,
            Some(ken_runtime::TerminalErrorV1::RootExecutionDenied)
        );
        assert!(denied.stdout.is_empty());
        assert!(denied.stderr.is_empty());
        assert!(denied.filesystem_delta.is_empty());
        assert!(denied.effect_trace.is_empty());
        assert!(denied_host.trace().is_empty());
        assert!(denied_host.fs_trace().is_empty());
        assert!(denied_host.clock_trace().is_empty());

        let (allowed, allowed_host) = run_with_scripted_uid(0, true, &[], &[]);
        assert_eq!(allowed.exit_status, 0);
        assert_eq!(allowed.terminal_error, None);
        assert_eq!(allowed.stdout, b"admitted");
        assert_eq!(allowed.effect_trace.len(), 1);
        assert_eq!(allowed_host.trace().len(), 1);
    }

    #[test]
    fn pre_program_root_denial_reports_h_code_and_status_one() {
        let mut host = ken_interp::CaptureHost::new(Vec::new());
        let mut lines = Vec::new();
        let (outcome, observation) = run_program_inner(
            elaborate_from_source,
            &strict_root_program(false),
            SourceFormat::Ken,
            &strict_roots(),
            &[],
            &[],
            b".",
            &mut host,
            false,
            ken_runtime::EffectiveUidSnapshotV1::scripted(0),
            |_| {},
            |line| lines.push(line.to_owned()),
            |_, _| Ok(()),
        )
        .expect("root denial is a controlled host failure");
        assert_eq!(outcome.exit_status, 1);
        assert!(observation.is_none());
        assert_eq!(lines.len(), 1);
        assert!(lines[0].starts_with("error[H0001]: "), "{lines:?}");
        assert!(host.trace().is_empty());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn missing_effective_user_home_reports_h_code_and_status_one() {
        let source = strict_root_program(false).replacen(
            "program capabilities FS ReadOnly",
            "program capabilities FS ReadOnly \"~/unavailable\"",
            1,
        );
        let mut host = ken_interp::PosixHost::new();
        let mut lines = Vec::new();
        let (outcome, observation) = run_program_inner(
            elaborate_from_source,
            &source,
            SourceFormat::Ken,
            &strict_roots(),
            &[],
            &[],
            b".",
            &mut host,
            false,
            ken_runtime::EffectiveUidSnapshotV1::scripted(u32::MAX),
            |_| {},
            |line| lines.push(line.to_owned()),
            |_, _| Ok(()),
        )
        .expect("missing home account is a controlled host failure");
        assert_eq!(outcome.exit_status, 1);
        assert!(observation.is_none());
        assert_eq!(lines.len(), 1);
        assert!(lines[0].starts_with("error[H0002]: "), "{lines:?}");
    }

    #[test]
    fn malformed_exit_result_reports_a_distinct_host_code() {
        let success = ken_kernel::GlobalId(1);
        let failure = ken_kernel::GlobalId(2);
        // The live fallback has a host-carried code for malformed values;
        // checked source can reach it when a Failure payload stays stuck.
        for value in [
            ken_interp::EvalVal::Int(7),
            constructor_value(failure, vec![ken_interp::EvalVal::Int(300)]),
        ] {
            let mut lines = Vec::new();
            assert_eq!(
                exit_status_with_reporter(&value, success, failure, |line| {
                    lines.push(line.to_owned())
                }),
                1
            );
            assert_eq!(lines.len(), 1);
            assert!(lines[0].starts_with("error[H0003]: "), "{lines:?}");
        }
    }

    #[test]
    fn non_root_proceeds_and_process_input_cannot_forge_the_marker() {
        let (non_root, non_root_host) = run_with_scripted_uid(1000, false, &[], &[]);
        assert_eq!(non_root.exit_status, 0);
        assert_eq!(non_root.stdout, b"admitted");
        assert_eq!(non_root_host.trace().len(), 1);

        let arguments = vec![b"--allow-root".to_vec()];
        let environment = vec![(b"KEN_ALLOW_ROOT_EXECUTION".to_vec(), b"1".to_vec())];
        let (denied, denied_host) = run_with_scripted_uid(0, false, &arguments, &environment);
        assert_eq!(
            denied.terminal_error,
            Some(ken_runtime::TerminalErrorV1::RootExecutionDenied)
        );
        assert!(denied.effect_trace.is_empty());
        assert!(denied_host.trace().is_empty());
    }

    #[test]
    fn checked_admission_projects_root_marker_without_changing_program_caps() {
        let denied = elaborate_program(&strict_root_program(false));
        let allowed = elaborate_program(&strict_root_program(true));
        assert!(
            !ken_elaborator::program_admission::admit_checked_main(&denied)
                .unwrap()
                .allow_root_execution
        );
        assert!(
            ken_elaborator::program_admission::admit_checked_main(&allowed)
                .unwrap()
                .allow_root_execution
        );
        assert_eq!(
            denied
                .env
                .lookup(*denied.globals.get("ProgramCaps").unwrap()),
            allowed
                .env
                .lookup(*allowed.globals.get("ProgramCaps").unwrap())
        );
    }

    #[test]
    fn missing_and_duplicate_main_have_distinct_specific_errors() {
        let env = ken_elaborator::ElabEnv::new().expect("env");
        assert!(matches!(
            ken_elaborator::program_admission::admit_checked_main(&env),
            Err(ken_elaborator::program_admission::ProgramAdmissionError::MissingMain)
        ));

        let mut env = ken_elaborator::ElabEnv::new().expect("env");
        let error = env
            .elaborate_file("const main : Nat = Zero\nconst main : Nat = Zero")
            .expect_err("duplicate main must fail");
        assert!(matches!(
            error,
            ken_elaborator::ElabError::DuplicateDefinition { ref name, .. }
                if name == "main"
        ));
    }
}
