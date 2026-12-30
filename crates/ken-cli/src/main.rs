//! The `ken` command-line driver.

mod cli_errors;
#[cfg(target_os = "linux")]
mod module_folder;
mod repl;
mod resolution_report;
#[cfg(unix)]
mod worker_process;

use cli_errors::{emit_cli_error, emit_coded_error, CliError};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

// The Architect ruled 256 MiB for the CLI's elaboration/checking worker,
// independent of the caller's stack. The Unix process boundary below turns
// exhaustion past it into C0023.
const CLI_ELABORATION_STACK_BYTES: usize = 256 * 1024 * 1024;

/// Debug builds only: a test may LOWER the worker stack so that a walker the
/// D0 census names overflows within a test's time and memory. Release builds
/// have no such input.
fn elaboration_stack_bytes() -> usize {
    #[cfg(debug_assertions)]
    if let Some(kib) = std::env::var("KEN_CLI_DEBUG_WORKER_STACK_KIB")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
    {
        return kib.saturating_mul(1024).min(CLI_ELABORATION_STACK_BYTES);
    }
    CLI_ELABORATION_STACK_BYTES
}

fn main() {
    // `RT-MATCH-RECURSOR-CONSUMERS` 4a.1. The census scope wraps the whole
    // dispatch, and `dispatch` RETURNS its exit code instead of taking the exit
    // itself, so the envelope is written after the compilation attempt and
    // before this process converts that result to an exit -- on the refusing
    // path as well as the succeeding one. A refused compile is precisely the
    // case `AC-1` cares about, so losing its rows to an early `exit` would
    // hollow out the census.
    //
    // Keep the census scope on the same thread as dispatch: its rows are
    // thread-local. Every Ken-source-parsing subcommand owns its whole CLI
    // path on the stated stack; check/run/native-build also kernel re-check.
    // The Unix child boundary encloses this invocation without changing its
    // parsing path. Version/help retain their original thread.
    let subcommand = std::env::args_os().nth(1);
    #[cfg(unix)]
    let relay_run_signals = subcommand.as_deref() == Some(OsStr::new("run"));
    let needs_source_parser_stack = subcommand.is_some_and(|arg| {
        matches!(
            arg.to_str(),
            Some("check" | "run" | "native-build" | "repl" | "fmt")
        )
    });
    #[cfg(unix)]
    if needs_source_parser_stack {
        match worker_process::role() {
            worker_process::Role::Child {
                fault,
                lifeline,
                fence,
                ack,
            } => {
                if let Err(error) =
                    worker_process::enter_child(fault, lifeline, fence, ack, relay_run_signals)
                {
                    emit_cli_error(CliError::ElaborationWorkerSpawn(error));
                    std::process::exit(1);
                }
            }
            worker_process::Role::Parent => {
                let exit_code = worker_process::run_parent(relay_run_signals);
                if exit_code != 0 {
                    std::process::exit(exit_code);
                }
                return;
            }
            worker_process::Role::ProtocolFault => {
                emit_cli_error(CliError::ElaborationWorkerSpawn(std::io::Error::other(
                    "the worker marker names no pipe from this process's parent",
                )));
                std::process::exit(1);
            }
        }
    }
    let exit_code = if needs_source_parser_stack {
        let worker = std::thread::Builder::new()
            .name("ken-elaboration".into())
            .stack_size(elaboration_stack_bytes())
            .spawn(|| {
                #[cfg(unix)]
                if let Err(error) = worker_process::enter_program_thread() {
                    emit_cli_error(CliError::ElaborationWorkerSpawn(error));
                    return 1;
                }
                ken_runtime::with_child_match_recursor_census(dispatch)
            })
            .unwrap_or_else(|error| {
                emit_cli_error(CliError::ElaborationWorkerSpawn(error));
                std::process::exit(1);
            });
        match worker.join() {
            Ok(exit_code) => exit_code,
            // The worker's panic hook already printed the failure. Propagating
            // without invoking the hook again keeps its one diagnostic.
            Err(payload) => std::panic::resume_unwind(payload),
        }
    } else {
        ken_runtime::with_child_match_recursor_census(dispatch)
    };
    if exit_code != 0 {
        std::process::exit(exit_code);
    }
}

fn dispatch() -> i32 {
    let args: Vec<OsString> = std::env::args_os().collect();
    let subcommand = match args.get(1) {
        None => "help",
        Some(arg) => match arg.to_str() {
            Some(arg) if !arg.is_empty() => arg,
            _ => {
                emit_cli_error(CliError::UnknownSubcommand(
                    arg.to_string_lossy().into_owned(),
                ));
                return 1;
            }
        },
    };
    // No subcommand is help, so there may be no positional slice at index 2.
    let command_args = args.get(2..).unwrap_or(&[]);
    let (report_path, positional) = if matches!(subcommand, "check" | "run" | "native-build") {
        resolution_report::strip_first(command_args)
    } else {
        (None, command_args)
    };
    let report = match report_path.as_deref().map(resolution_report::ReportFile::create) {
        Some(Ok(report)) => Some(report),
        Some(Err(error)) => {
            emit_cli_error(error);
            return 1;
        }
        None => None,
    };
    match subcommand {
        "repl" => {
            repl::run();
            0
        }
        "run" => match parse_run_invocation(positional) {
            Ok(invocation) => {
                run_file(invocation.path.as_os_str(), &invocation.arguments, report);
                0
            }
            Err(RunArgumentError::MissingPath) => {
                emit_cli_error(CliError::RunMissingFile);
                eprintln!("Usage: ken run <file.ken> [-- <arguments>...]");
                1
            }
            Err(RunArgumentError::UnexpectedBeforeSeparator(argument)) => {
                emit_cli_error(CliError::RunUnexpectedBeforeSeparator(argument));
                1
            }
        },
        "check" => {
            check_file(positional.first().map(OsString::as_os_str), report);
            0
        }
        "native-build" => match library_imports(positional) {
            Ok((imports, [option, positional @ ..])) if option == "--library" => {
                native_build_library(&imports, positional, report)
            }
            Ok((imports, positional)) => native_build_file(
                &imports,
                positional.first().map(OsString::as_os_str),
                positional.get(1).map(OsString::as_os_str),
                positional.get(2).map(OsString::as_os_str),
                positional.get(3).is_some(),
                report,
            ),
            Err(error) => {
                emit_cli_error(error);
                1
            }
        },
        "fmt" => {
            format_files(&args[2..]);
            0
        }
        "version" | "--version" | "-V" => {
            println!(
                "ken {} — verified topos-oriented language",
                env!("CARGO_PKG_VERSION")
            );
            println!("kernel {}", ken_kernel::version());
            println!("{}", ken_interp::describe());
            0
        }
        "--help" | "-h" | "help" => {
            print_help();
            0
        }
        unknown => {
            emit_cli_error(CliError::UnknownSubcommand(unknown.to_owned()));
            1
        }
    }
}

/// What a profile may state for the stack of a native program: from room for the
/// start of one to more than a process has addresses for.
const STACK_BYTES: std::ops::RangeInclusive<u64> = 65_536..=1 << 46;

/// Returns the process exit code rather than taking the exit, so that 4a.1's
/// envelope is written while this result is still a value. See `main`.
fn parse_native_resource_profile(
    bytes: &[u8],
) -> Result<ken_runtime::ProgramResourcesV1, String> {
    use ken_runtime::boundary_resource_profile::{
        BoundaryRegionLimitsV1, BoundaryResourceProfileV3, InvocationCallLimitsV3,
        RuntimeResourceLimitsV2,
    };
    let value: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let object = value.as_object().ok_or("profile must be a JSON object")?;
    let keys = ["runtime", "call_events", "invocation", "persistent"];
    let named = object.keys().filter(|key| *key != "stack").count();
    if named != keys.len() || keys.iter().any(|key| !object.contains_key(*key)) {
        return Err(
            "profile must name exactly runtime, call_events, invocation, persistent, and may name stack"
                .into(),
        );
    }
    // The one line that may be missing: the starter then maps its usual stack.
    let stack_bytes = match object.get("stack") {
        None => ken_runtime::PROGRAM_STACK_BYTES,
        Some(stack) => {
            let stack = stack.as_object().ok_or("stack must be an object")?;
            if stack.len() != 1 || !stack.contains_key("bytes") {
                return Err("stack must name exactly bytes".into());
            }
            stack["bytes"]
                .as_u64()
                .filter(|bytes| STACK_BYTES.contains(bytes))
                .and_then(|bytes| usize::try_from(bytes).ok())
                .ok_or(format!(
                    "stack.bytes must be an integer from {} to {}",
                    STACK_BYTES.start(),
                    STACK_BYTES.end()
                ))?
        }
    };
    let region = |name: &str| -> Result<BoundaryRegionLimitsV1, String> {
        let fields = object[name]
            .as_object()
            .ok_or(format!("{name} must be an object"))?;
        let names = ["nodes", "words", "data_bytes", "native_int_limbs"];
        if fields.len() != names.len() || names.iter().any(|key| !fields.contains_key(*key)) {
            return Err(format!(
                "{name} must name exactly nodes, words, data_bytes, native_int_limbs"
            ));
        }
        let get = |field: &str| -> Result<usize, String> {
            let n = fields[field]
                .as_u64()
                .ok_or(format!("{name}.{field} must be a nonnegative integer"))?;
            usize::try_from(n).map_err(|_| format!("{name}.{field} exceeds the host address space"))
        };
        Ok(BoundaryRegionLimitsV1 {
            nodes: get("nodes")?,
            words: get("words")?,
            data_bytes: get("data_bytes")?,
            native_int_limbs: get("native_int_limbs")?,
        })
    };
    let runtime = object["runtime"]
        .as_object()
        .ok_or("runtime must be an object")?;
    if runtime.len() != 1 || !runtime.contains_key("invocation_epochs") {
        return Err("runtime must name exactly invocation_epochs".into());
    }
    let invocation_epochs = runtime["invocation_epochs"]
        .as_u64()
        .ok_or("runtime.invocation_epochs must be a nonnegative integer")?;
    let calls = object["call_events"].as_object().ok_or("call_events must be an object")?;
    if calls.len() != 2 || !calls.contains_key("event_generations") || !calls.contains_key("live_pending_slots") {
        return Err("call_events must name exactly event_generations, live_pending_slots".into());
    }
    let event_generations = calls["event_generations"].as_u64()
        .ok_or("call_events.event_generations must be a nonnegative integer")?;
    let live_pending_slots = calls["live_pending_slots"].as_u64()
        .ok_or("call_events.live_pending_slots must be a nonnegative integer")?;
    let live_pending_slots = usize::try_from(live_pending_slots)
        .map_err(|_| "call_events.live_pending_slots exceeds the host address space")?;
    let boundary = BoundaryResourceProfileV3 {
        runtime: RuntimeResourceLimitsV2 { invocation_epochs },
        call_events: InvocationCallLimitsV3 { event_generations, live_pending_slots },
        invocation: region("invocation")?,
        persistent: region("persistent")?,
    };
    Ok(ken_runtime::ProgramResourcesV1 { boundary, stack_bytes })
}

#[cfg(test)]
mod capacity_profile_tests {
    use super::*;

    #[test]
    fn native_profile_requires_all_eleven_explicit_numbers_and_admits_zero() {
        let valid = br#"{"runtime":{"invocation_epochs":0},"call_events":{"event_generations":0,"live_pending_slots":0},"invocation":{"nodes":1,"words":2,"data_bytes":3,"native_int_limbs":4},"persistent":{"nodes":5,"words":6,"data_bytes":7,"native_int_limbs":8}}"#;
        let resources = parse_native_resource_profile(valid).expect("zero is explicit, not absent");
        assert_eq!(resources.stack_bytes, ken_runtime::PROGRAM_STACK_BYTES);
        let profile = resources.boundary;
        assert_eq!(profile.runtime.invocation_epochs, 0);
        assert_eq!(profile.call_events.event_generations, 0);
        assert_eq!(profile.call_events.live_pending_slots, 0);
        assert_eq!(profile.invocation.nodes, 1);
        assert_eq!(profile.persistent.native_int_limbs, 8);
        let missing = br#"{"runtime":{},"call_events":{"event_generations":0,"live_pending_slots":0},"invocation":{"nodes":1,"words":2,"data_bytes":3,"native_int_limbs":4},"persistent":{"nodes":5,"words":6,"data_bytes":7,"native_int_limbs":8}}"#;
        assert!(parse_native_resource_profile(missing).unwrap_err().contains("invocation_epochs"));
        let extra = br#"{"runtime":{"invocation_epochs":0,"pending_slots":1},"call_events":{"event_generations":0,"live_pending_slots":0},"invocation":{"nodes":1,"words":2,"data_bytes":3,"native_int_limbs":4},"persistent":{"nodes":5,"words":6,"data_bytes":7,"native_int_limbs":8}}"#;
        let missing_calls = br#"{"runtime":{"invocation_epochs":0},"call_events":{"live_pending_slots":0},"invocation":{"nodes":1,"words":2,"data_bytes":3,"native_int_limbs":4},"persistent":{"nodes":5,"words":6,"data_bytes":7,"native_int_limbs":8}}"#;
        assert!(parse_native_resource_profile(missing_calls).unwrap_err().contains("event_generations"));
        assert!(parse_native_resource_profile(extra).unwrap_err().contains("runtime"));
    }

    /// Durable invariant: the stack is the one line that a profile may leave out,
    /// and nothing else may stand beside the four that it must have.
    #[test]
    fn native_profile_may_state_the_stack_and_nothing_else() {
        let region = r#"{"nodes":1,"words":2,"data_bytes":3,"native_int_limbs":4}"#;
        let with = |more: &str| {
            let profile = format!(
                r#"{{"runtime":{{"invocation_epochs":0}},"call_events":{{"event_generations":0,"live_pending_slots":0}},"invocation":{region},"persistent":{region}{more}}}"#
            );
            parse_native_resource_profile(profile.as_bytes()).map(|resources| resources.stack_bytes)
        };
        assert_eq!(with(""), Ok(ken_runtime::PROGRAM_STACK_BYTES));
        for bytes in [65_536, 8 << 20, 1 << 46] {
            assert_eq!(with(&format!(r#","stack":{{"bytes":{bytes}}}"#)), Ok(bytes));
        }
        for (refused, reason) in [
            (r#","stack":{"bytes":65535}"#, "from 65536 to"),
            (r#","stack":{"bytes":70368744177665}"#, "from 65536 to"),
            (r#","stack":{"bytes":-1}"#, "from 65536 to"),
            (r#","stack":{"bytes":"65536"}"#, "from 65536 to"),
            (r#","stack":{}"#, "exactly bytes"),
            (r#","stack":{"bytes":65536,"guard":4096}"#, "exactly bytes"),
            (r#","stack":65536"#, "must be an object"),
            (r#","heap":{"bytes":65536}"#, "may name stack"),
            (r#","stack":{"bytes":65536},"heap":{}"#, "may name stack"),
        ] {
            let error = with(refused).unwrap_err();
            assert!(error.contains(reason), "{refused}: {error}");
        }
    }
}

/// The leading `--import-library <companion> <companion_hash>` of a native build, and
/// the other arguments.
fn library_imports(
    mut arguments: &[OsString],
) -> Result<(Vec<ken_elaborator::compiler_driver::LibraryImport>, &[OsString]), CliError> {
    let mut imports = Vec::new();
    while let Some((option, rest)) = arguments.split_first() {
        if option != "--import-library" {
            break;
        }
        let [companion, hash, rest @ ..] = rest else {
            return Err(CliError::NativeBuildImportLibrary);
        };
        imports.push(ken_elaborator::compiler_driver::LibraryImport {
            companion: PathBuf::from(companion),
            companion_hash: hash
                .to_str()
                .and_then(digest_of_hexadecimal)
                .ok_or(CliError::NativeBuildImportLibrary)?,
        });
        arguments = rest;
    }
    Ok((imports, arguments))
}

fn digest_of_hexadecimal(text: &str) -> Option<[u8; 32]> {
    let digits = text
        .chars()
        .map(|digit| digit.to_digit(16))
        .collect::<Option<Vec<_>>>()?;
    let octets = digits.chunks(2).map(|pair| match pair {
        [high, low] => Some((high * 16 + low) as u8),
        _ => None,
    });
    octets.collect::<Option<Vec<_>>>()?.try_into().ok()
}

/// A module of a catalog, elaborated after the libraries that it calls.
fn load_with_libraries(
    imports: &[ken_elaborator::compiler_driver::LibraryImport],
    root: &Path,
    entry: &str,
) -> Result<
    (
        ken_elaborator::ElabEnv,
        ken_elaborator::compiler_driver::ImportedLibraries,
    ),
    ken_elaborator::compiler_driver::NativeProgramBuildError,
> {
    use ken_elaborator::compiler_driver::{
        import_libraries, CompilerDriverError, ImportingProgram, NativeProgramBuildError,
    };

    let mut env = ken_elaborator::ElabEnv::new()
        .map_err(CompilerDriverError::Elaboration)
        .map_err(NativeProgramBuildError::Driver)?;
    let roots = [root.to_path_buf()];
    let program = ImportingProgram {
        roots: &roots,
        program: ken_elaborator::modules::Program::Unit(entry),
    };
    let libraries = import_libraries(&mut env, imports, &[program])?;
    let elaborated = env.elaborate_module_from_roots_v1(&roots, entry);
    elaborated.map_err(|error| libraries.explain(&env, error))?;
    Ok((env, libraries))
}

fn native_build_file(
    imports: &[ken_elaborator::compiler_driver::LibraryImport],
    path: Option<&OsStr>,
    output_dir: Option<&OsStr>,
    profile_path: Option<&OsStr>,
    extra_argument: bool,
    mut report: Option<resolution_report::ReportFile>,
) -> i32 {
    let Some(path) = path else {
        emit_cli_error(CliError::NativeBuildMissingFile);
        eprintln!("Usage: ken native-build [--import-library <companion> <companion_hash>]... <file.ken> <output-dir> <resource-profile.json>");
        if let Some(report) = &mut report {
            report.abort();
        }
        std::process::exit(1);
    };
    let Some(output_dir) = output_dir else {
        emit_cli_error(CliError::NativeBuildMissingOutputDir);
        eprintln!("Usage: ken native-build [--import-library <companion> <companion_hash>]... <file.ken> <output-dir> <resource-profile.json>");
        return 1;
    };
    let Some(profile_path) = profile_path else {
        emit_cli_error(CliError::NativeBuildMissingResourceProfile);
        return 1;
    };
    if extra_argument {
        emit_cli_error(CliError::NativeBuildUnexpectedArgument);
        return 1;
    }
    let profile_bytes = match std::fs::read(profile_path) {
        Ok(bytes) => bytes,
        Err(error) => {
            emit_cli_error(CliError::NativeBuildResourceProfileRead(error));
            return 1;
        }
    };
    let profile = match parse_native_resource_profile(&profile_bytes) {
        Ok(profile) => profile,
        Err(error) => {
            emit_cli_error(CliError::NativeBuildInvalidResourceProfile(error));
            return 1;
        }
    };
    let discovered =
        ken_elaborator::modules::discover_source_path(Path::new(path)).unwrap_or_else(|error| {
            emit_cli_error(CliError::NativeBuildSourceRead(PathBuf::from(path), error));
            if let Some(report) = &mut report {
                report.abort();
            }
            std::process::exit(1);
        });
    let source = std::fs::read_to_string(&discovered.canonical).unwrap_or_else(|error| {
        emit_cli_error(CliError::NativeBuildSourceRead(PathBuf::from(path), error));
        if let Some(report) = &mut report {
            report.abort();
        }
        std::process::exit(1);
    });
    let format = if discovered.canonical.to_string_lossy().ends_with(".ken.md") {
        ken_cli::SourceFormat::LiterateKen
    } else {
        ken_cli::SourceFormat::Ken
    };
    let output = match &discovered.kind {
        ken_elaborator::modules::SourcePathKind::CatalogUnit(unit) => {
            use ken_elaborator::compiler_driver::{
                self, CompilerDriverError, CompilerSource, ElaboratedNativeProgramV1,
                NativeProgramBuildError,
            };
            (|| {
                let (env, libraries) = load_with_libraries(imports, &unit.root, &unit.entry)?;
                let name = match format {
                    ken_cli::SourceFormat::Ken => "src/main.ken",
                    ken_cli::SourceFormat::LiterateKen => "src/main.ken.md",
                };
                let source = CompilerSource::new(name, &source);
                let carrier =
                    ElaboratedNativeProgramV1::from_loaded_unit(env, source, &unit.entry)?
                        .with_libraries(libraries);
                let preparation = compiler_driver::prepare_native_program_from_loaded_unit_v1(
                    "native-program",
                    carrier,
                    report.is_some(),
                )?;
                if let Some(report) = &mut report {
                    report.write(preparation.resolution_report().expect("report requested"));
                }
                compiler_driver::complete_native_program_preparation(
                    preparation,
                    PathBuf::from(output_dir),
                    profile,
                )
            })()
        }
        ken_elaborator::modules::SourcePathKind::Isolated(root) => {
            let roots: Vec<_> = root.iter().cloned().collect();
            if !imports.is_empty() {
                use ken_elaborator::compiler_driver::{self, CompilerSource};
                let name = match format {
                    ken_cli::SourceFormat::Ken => "src/main.ken",
                    ken_cli::SourceFormat::LiterateKen => "src/main.ken.md",
                };
                let source = CompilerSource::new(name, &source).with_roots(roots);
                compiler_driver::elaborate_native_program_with_libraries(vec![source], imports)
                    .and_then(|program| {
                        compiler_driver::prepare_native_program_from_loaded_unit_v1(
                            "native-program",
                            program,
                            report.is_some(),
                        )
                    })
                    .and_then(|preparation| {
                        if let Some(report) = &mut report {
                            report.write(preparation.resolution_report().expect("report requested"));
                        }
                        compiler_driver::complete_native_program_preparation(
                            preparation,
                            PathBuf::from(output_dir),
                            profile,
                        )
                    })
            } else if let Some(report) = &mut report {
                let name = match format {
                    ken_cli::SourceFormat::Ken => "src/main.ken",
                    ken_cli::SourceFormat::LiterateKen => "src/main.ken.md",
                };
                let preparation = ken_elaborator::compiler_driver::prepare_native_program_sources_with_resolution_report(
                    "native-program",
                    vec![ken_elaborator::compiler_driver::CompilerSource::new(name, &source)
                        .with_roots(roots.clone())],
                );
                preparation.and_then(|preparation| {
                    report.write(preparation.resolution_report().expect("report requested"));
                    ken_elaborator::compiler_driver::complete_native_program_preparation(
                        preparation,
                        PathBuf::from(output_dir),
                        profile,
                    )
                })
            } else {
                ken_cli::build_native_program_with_roots(
                    &source,
                    format,
                    &roots,
                    "native-program",
                    PathBuf::from(output_dir),
                    profile,
                )
            }
        }
    };
    match output {
        Ok(output) => {
            for report in &output.open_obligation_reports {
                eprintln!("{report}");
            }
            println!("{}", output.artifact.executable_path.display());
            0
        }
        Err(error) => {
            emit_coded_error(error.code(), format_args!("ken native-build: {error}"));
            1
        }
    }
}

/// `ken native-build --library <export>... <file.ken> <output-dir>`, after the libraries
/// that it is built with. There is no resource profile: the program that links the library
/// owns the store.
fn native_build_library(
    imports: &[ken_elaborator::compiler_driver::LibraryImport],
    args: &[OsString],
    mut report: Option<resolution_report::ReportFile>,
) -> i32 {
    use ken_elaborator::compiler_driver::{
        self, CompilerDriverError, CompilerSource, ElaboratedNativeProgramV1,
        NativeProgramBuildError,
    };
    use ken_elaborator::modules::SourcePathKind;

    if args.iter().any(|argument| argument == "--import-library") {
        return library_usage(CliError::NativeBuildLibraryWithImport);
    }
    let (exports, path, output_dir) = match args {
        [] => return library_usage(CliError::NativeBuildMissingFile),
        [_] => return library_usage(CliError::NativeBuildMissingOutputDir),
        [_, _] => return library_usage(CliError::NativeBuildMissingExport),
        [exports @ .., path, output_dir] => (exports, Path::new(path), Path::new(output_dir)),
    };
    let exports = exports
        .iter()
        .map(|export| export.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    let read = ken_elaborator::modules::discover_source_path(path).and_then(|discovered| {
        std::fs::read_to_string(&discovered.canonical).map(|text| (discovered, text))
    });
    let (discovered, text) = match read {
        Ok(read) => read,
        Err(error) => {
            emit_cli_error(CliError::NativeBuildSourceRead(path.to_path_buf(), error));
            return 1;
        }
    };
    let file = discovered.canonical.file_name().unwrap_or_default().to_string_lossy();
    let (extension, stem) = match file.strip_suffix(".ken.md") {
        Some(stem) => ("ken.md", stem),
        None => ("ken", file.strip_suffix(".ken").unwrap_or(&file)),
    };
    let source = CompilerSource::new(format!("src/library.{extension}"), text);
    let built = match &discovered.kind {
        SourcePathKind::CatalogUnit(unit) => (|| {
            let (env, libraries) = load_with_libraries(imports, &unit.root, &unit.entry)?;
            let library = ElaboratedNativeProgramV1::from_loaded_unit(env, source, &unit.entry)?;
            Ok((unit.entry.as_str(), library.with_libraries(libraries)))
        })(),
        SourcePathKind::Isolated(root) => {
            let source = source.with_roots(root.iter().cloned().collect());
            compiler_driver::elaborate_native_program_with_libraries(vec![source], imports)
                .map(|library| (stem, library))
        }
    }
    .and_then(|(name, library)| {
        compiler_driver::build_native_library(name, library, &exports, output_dir, report.is_some())
    });
    match built {
        Ok(output) => {
            if let (Some(report), Some(text)) = (&mut report, &output.resolution_report) {
                report.write(text);
            }
            for open in &output.open_obligation_reports {
                eprintln!("{open}");
            }
            let module = &output.companion.package_identity.components[0];
            for (name, reason) in &output.compiled_by_programs {
                eprintln!("note: a program that uses {module}.{name} compiles it: {reason}");
            }
            for ty in &output.unnamed_types {
                eprintln!("note: a program that imports {module} cannot name {ty}");
            }
            for library in output.companion.libraries().keys() {
                eprintln!(
                    "note: a program that uses {module} must name the library {library} before it"
                );
            }
            for name in &output.of_prelude {
                eprintln!("note: {module} passes {name} on, and every program has it already");
            }
            for introduction in &output.missing_introductions {
                let name = &introduction.name;
                match &introduction.module {
                    None => eprintln!("note: a program that imports {module} cannot use {name}"),
                    Some(declaring) => eprintln!(
                        "note: a program that imports {module} cannot use {name}; it can import \
                         {declaring}, which declares it"
                    ),
                }
            }
            for unfound in &output.unfound_instances {
                eprintln!(
                    "note: a program that imports {module} does not find {} with `where`, though \
                     it does from source: {}",
                    unfound.name, unfound.reason
                );
            }
            for missing in &output.missing_instances {
                eprintln!(
                    "note: a program that imports {module} does not find the instance {}, though \
                     it does from source: {}",
                    missing.name, missing.reason
                );
            }
            println!("{}", output.archive_path.display());
            println!("{}", output.companion_path.display());
            for path in &output.saved_export_paths {
                println!("{}", path.display());
            }
            let hash = output.companion.companion_hash();
            let hash = hash.map(|octet| format!("{octet:02x}")).concat();
            println!("companion_hash {hash}");
            0
        }
        Err(error) => {
            emit_coded_error(error.code(), format_args!("ken native-build: {error}"));
            1
        }
    }
}

fn library_usage(error: CliError) -> i32 {
    emit_cli_error(error);
    eprintln!("Usage: ken native-build [--import-library <companion> <companion_hash>]... --library <export>... <file.ken> <output-dir>");
    1
}

/// `ken fmt [--check] <paths...>` — the thin CLI over the landed formatter.
fn format_files(args: &[OsString]) {
    let mut check = false;
    let mut paths = Vec::new();
    for arg in args {
        let Some(arg) = arg.to_str() else {
            emit_cli_error(CliError::FmtPathNotUtf8(arg.clone()));
            std::process::exit(1);
        };
        if arg == "--check" {
            check = true;
        } else if arg.starts_with('-') {
            emit_cli_error(CliError::FmtUnknownOption(arg.to_owned()));
            std::process::exit(1);
        } else {
            paths.push(arg);
        }
    }
    if paths.is_empty() {
        emit_cli_error(CliError::FmtMissingPaths);
        eprintln!("Usage: ken fmt [--check] <paths...>");
        std::process::exit(1);
    }

    let mut failed = false;
    for path in paths {
        failed |= fmt_path(
            path,
            check,
            ken_elaborator::layout::format_ken,
            ken_elaborator::format_ken_md,
        );
    }

    if failed {
        std::process::exit(1);
    }
}

/// A formatter entry: unit source in, formatted source or a refusal out.
type FormatEntry = fn(&str) -> Result<String, ken_elaborator::ElabError>;

/// Format or check one `ken fmt` path, reporting any failure on stderr.
/// `format_unit` formats a `.ken` file and `format_literate` a `.ken.md`
/// file; a refusal writes nothing. Returns whether the path failed.
fn fmt_path(
    path: &str,
    check: bool,
    format_unit: FormatEntry,
    format_literate: FormatEntry,
) -> bool {
    let source = match std::fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) => {
            emit_cli_error(CliError::FmtPathRead(PathBuf::from(path), error));
            return true;
        }
    };
    let formatted = if path.ends_with(".ken.md") {
        format_literate(&source)
    } else if path.ends_with(".ken") {
        format_unit(&source)
    } else {
        emit_cli_error(CliError::FmtUnsupportedPath(PathBuf::from(path)));
        return true;
    };
    let formatted = match formatted {
        Ok(formatted) => formatted,
        Err(error) => {
            emit_coded_error(
                error.code(),
                format_args!("ken fmt: formatting error in '{path}': {error:?}"),
            );
            return true;
        }
    };

    let mut failed = false;
    if check {
        if formatted != source {
            emit_cli_error(CliError::FmtNonCanonical(PathBuf::from(path)));
            failed = true;
        }
    } else if formatted != source {
        if let Err(error) = std::fs::write(path, formatted) {
            emit_cli_error(CliError::FmtPathWrite(PathBuf::from(path), error));
            failed = true;
        }
    }
    failed
}

#[cfg(test)]
mod fmt_path_tests {
    use ken_elaborator::{ElabError, Span};

    use super::*;

    fn refuses(_: &str) -> Result<String, ElabError> {
        Err(ElabError::FormatterCommentLoss {
            comment: "{- n -}".to_owned(),
            span: Span::new(0, 7),
        })
    }

    fn rewrites(_: &str) -> Result<String, ElabError> {
        Ok("const a : T = b\n".to_owned())
    }

    /// A comment-guard refusal at either formatter entry fails the path and
    /// writes nothing.
    ///
    /// Promise class: durable invariant. MEASURED: with a formatter entry
    /// that returns `FormatterCommentLoss`, `fmt_path` returns failure for a
    /// `.ken` and a `.ken.md` file and both files keep their bytes; with an
    /// entry that returns a rewrite, the same files are written, so each
    /// entry is the one dispatched for its extension. CLAIMED: `ken fmt`
    /// never writes a refused unit. GAP: the refusal is injected through the
    /// entry parameters rather than produced by the formatter, and the
    /// subprocess's stderr line (code E0090) is not exercised; the E0090
    /// identity is pinned by the elaborator's code mapping.
    #[test]
    fn a_refused_unit_fails_the_path_and_writes_nothing_at_both_entries() {
        let dir = tempfile::tempdir().expect("tempdir");
        let original = "const a : T =\n  wrap (λx. {- n -} x)\n";
        let unit = dir.path().join("unit.ken");
        let literate = dir.path().join("doc.ken.md");
        let document = format!("Prose.\n\n```ken\n{original}```\n");
        for check in [false, true] {
            std::fs::write(&unit, original).expect("write unit");
            std::fs::write(&literate, &document).expect("write document");
            let unit_path = unit.to_str().expect("utf-8 path");
            let literate_path = literate.to_str().expect("utf-8 path");
            assert!(
                fmt_path(unit_path, check, refuses, rewrites),
                "unit refused, check {check}"
            );
            assert!(
                fmt_path(literate_path, check, rewrites, refuses),
                "document refused, check {check}"
            );
            assert_eq!(std::fs::read_to_string(&unit).expect("read"), original);
            assert_eq!(std::fs::read_to_string(&literate).expect("read"), document);
        }
        let unit_path = unit.to_str().expect("utf-8 path");
        let literate_path = literate.to_str().expect("utf-8 path");
        assert!(!fmt_path(unit_path, false, rewrites, refuses));
        assert!(!fmt_path(literate_path, false, refuses, rewrites));
        assert_eq!(
            std::fs::read_to_string(&unit).expect("read"),
            "const a : T = b\n"
        );
        assert_eq!(
            std::fs::read_to_string(&literate).expect("read"),
            "const a : T = b\n"
        );
    }
}

#[derive(Debug, PartialEq, Eq)]
enum RunArgumentError {
    MissingPath,
    UnexpectedBeforeSeparator(OsString),
}

struct RunInvocation {
    path: PathBuf,
    arguments: Vec<Vec<u8>>,
}

fn parse_run_invocation(args: &[OsString]) -> Result<RunInvocation, RunArgumentError> {
    let Some(path) = args.first() else {
        return Err(RunArgumentError::MissingPath);
    };
    let rest = &args[1..];
    let program_args = match rest.first() {
        None => &[][..],
        Some(separator) if separator == "--" => &rest[1..],
        Some(unexpected) => {
            return Err(RunArgumentError::UnexpectedBeforeSeparator(
                unexpected.clone(),
            ));
        }
    };
    Ok(RunInvocation {
        path: PathBuf::from(path),
        arguments: program_args.iter().map(|arg| os_bytes(arg)).collect(),
    })
}

#[cfg(unix)]
fn os_bytes(value: &OsStr) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    value.as_bytes().to_vec()
}

#[cfg(not(unix))]
fn os_bytes(value: &OsStr) -> Vec<u8> {
    value.to_string_lossy().into_owned().into_bytes()
}

/// Read `<file>` and elaborate it. A path with a derivable `catalog/packages`
/// module address uses the roots loader and then executes only that entry's
/// checked-fence roles; every other path retains the direct `.ken.md`/`.ken`
/// dispatch. Exits 1 on a missing argument, an unreadable file, elaborator init
/// failure, or an elaboration error. Its sole caller is `ken check`.
fn elaborate_cli_file(
    path: Option<&OsStr>,
    mut report: Option<&mut resolution_report::ReportFile>,
) -> (
    ken_elaborator::modules::SourcePathKind,
    ken_elaborator::ElabEnv,
    Vec<ken_elaborator::ElabResult>,
) {
    let path = match path {
        Some(p) => p,
        None => {
            emit_cli_error(CliError::CheckMissingFile);
            eprintln!("Usage: ken check <file.ken>");
            if let Some(report) = report.as_deref_mut() {
                report.abort();
            }
            std::process::exit(1);
        }
    };

    let discovered =
        ken_elaborator::modules::discover_source_path(Path::new(path)).unwrap_or_else(|error| {
            emit_cli_error(CliError::CheckSourceRead(PathBuf::from(path), error));
            if let Some(report) = report.as_deref_mut() {
                report.abort();
            }
            std::process::exit(1);
        });
    let src = std::fs::read_to_string(&discovered.canonical).unwrap_or_else(|error| {
        emit_cli_error(CliError::CheckSourceRead(PathBuf::from(path), error));
        if let Some(report) = report.as_deref_mut() {
            report.abort();
        }
        std::process::exit(1);
    });
    let literate = discovered.canonical.to_string_lossy().ends_with(".ken.md");

    // The elaboration of the program, in an environment that has the prelude.
    let elaborate = |elab_env: &mut ken_elaborator::ElabEnv| match &discovered.kind {
        ken_elaborator::modules::SourcePathKind::CatalogUnit(unit) => {
            let roots = [unit.root.clone()];
            elab_env
                .elaborate_module_from_roots_v1(&roots, &unit.entry)
                .and_then(|mut results| {
                    results.extend(elab_env.execute_loaded_entry_checked_fences_v1(&unit.entry)?);
                    Ok(results)
                })
        }
        ken_elaborator::modules::SourcePathKind::Isolated(root) => {
            let roots: Vec<_> = root.iter().cloned().collect();
            if literate {
                elab_env.elaborate_isolated_ken_md_file_strict_v1(&roots, &src)
            } else {
                elab_env.elaborate_isolated_file_strict_v1(&roots, &src)
            }
        }
    };
    let folder = module_folder(&mut report);
    let checked = elaborate_with_folder(folder, &discovered.kind, &src, literate, &elaborate);
    let (elab_env, results_result) = match checked {
        Ok(checked) => checked,
        Err(e) => {
            emit_coded_error(
                e.code(),
                format_args!("ken check: elaborator init failed: {e:?}"),
            );
            if let Some(report) = report.as_deref_mut() {
                report.abort();
            }
            std::process::exit(1);
        }
    };

    let results = match results_result {
        Ok(results) => results,
        Err(e) => {
            emit_coded_error(
                e.code(),
                format_args!(
                    "ken check: elaboration error in '{}': {e:?}",
                    path.to_string_lossy()
                ),
            );
            if let Some(report) = report.as_deref_mut() {
                report.abort();
            }
            std::process::exit(1);
        }
    };

    (discovered.kind, elab_env, results)
}

/// Where saved modules are, if this run may use them. Only Linux names the running
/// executable, which names the folder.
#[cfg(target_os = "linux")]
type Folder = PathBuf;
#[cfg(not(target_os = "linux"))]
type Folder = std::convert::Infallible;

/// The folder that the user chose. Exits 1 if the choice names none.
#[cfg(target_os = "linux")]
fn module_folder(report: &mut Option<&mut resolution_report::ReportFile>) -> Option<Folder> {
    module_folder::chosen().unwrap_or_else(|value| {
        emit_cli_error(CliError::CheckModuleCache(value));
        if let Some(report) = report {
            report.abort();
        }
        std::process::exit(1);
    })
}

#[cfg(not(target_os = "linux"))]
fn module_folder(_report: &mut Option<&mut resolution_report::ReportFile>) -> Option<Folder> {
    None
}

/// Elaborate the program `text` with the saved modules in `folder`, or without a
/// folder from source.
fn elaborate_with_folder(
    folder: Option<Folder>,
    kind: &ken_elaborator::modules::SourcePathKind,
    text: &str,
    literate: bool,
    elaborate: &ken_cli::Elaborate<'_>,
) -> ken_cli::Elaborated {
    match folder {
        None => ken_cli::elaborate_from_source(elaborate),
        #[cfg(target_os = "linux")]
        Some(path) => elaborate_with_saved_modules(&path, kind, text, literate, elaborate),
        #[cfg(not(target_os = "linux"))]
        Some(path) => match path {},
    }
}

/// Elaborate a program with the saved modules below `path`, and save the ones that
/// had to be checked from source.
///
/// An accepted program can be started from this answer. The kernel looked up every
/// declaration that the program reaches, and a run in which it asked for one that
/// was left out does not count.
#[cfg(target_os = "linux")]
fn elaborate_with_saved_modules(
    path: &Path,
    kind: &ken_elaborator::modules::SourcePathKind,
    text: &str,
    literate: bool,
    elaborate: &ken_cli::Elaborate<'_>,
) -> ken_cli::Elaborated {
    use ken_elaborator::modules::{self, SourcePathKind};
    let (root, program) = match kind {
        SourcePathKind::CatalogUnit(unit) => {
            (Some(&unit.root), modules::Program::Unit(&unit.entry))
        }
        SourcePathKind::Isolated(root) => {
            (root.as_ref(), modules::Program::Isolated { text, literate })
        }
    };
    let roots: Vec<PathBuf> = root.into_iter().cloned().collect();
    let sources = modules::Sources::read(&roots, program);
    let keys = sources.keys();
    // A program without imports has no use for the folder, and finding the name of
    // this compiler takes a while.
    let folder = Some(path).filter(|_| !keys.is_empty());
    let folder = folder.and_then(module_folder::ModuleFolder::open);
    let file = |key: &modules::ModuleKey| key.open(&folder.as_ref()?.read(&key.hex())?);
    let files = keys
        .iter()
        .filter_map(|(module, key)| Some((module.clone(), file(key)?)))
        .collect();
    let mut run = modules::check_with_saved_modules(sources, files, elaborate)?;
    // A program that runs has no use for them.
    let saved = run.elab.module_state.saved_modules.take();
    if let Some(folder) = &folder {
        let mut written = false;
        for (module, octets) in saved.iter().flat_map(|saved| saved.made_now()) {
            if let Some(key) = keys.get(module) {
                folder.write(&key.hex(), &key.seal(octets));
                written = true;
            }
        }
        if written {
            folder.trim();
        }
    }
    Ok((run.elab, run.results))
}

/// `ken check <file>` — FR-3 (`docs/program/wp/ds-1-findings-remediation.md`):
/// a library check-mode for pure-library catalog entries, which have no
/// natural IO `main` and so cannot satisfy `ken run`'s literal exit-0
/// contract. Catalog-addressed files load their import closure through the
/// roots API; other paths retain the direct isolated-file dispatch. The entry's
/// existing fence-role verdicts (`ken reject` must fail, `ken example` must
/// elaborate) run after roots loading; dependency document roles do not. Exits
/// 0 iff elaboration + every entry fence behaved and inherits the shared front
/// half's `Err -> exit 1` verbatim. Never drives IO, so a
/// runnable program's `main` is simply never executed here (`ken run` is
/// still how you run it) — `ken run` itself is unchanged, strict, and has no
/// auto-detect fallthrough to this mode.
fn check_file(path: Option<&OsStr>, mut report: Option<resolution_report::ReportFile>) {
    let (source_kind, env, results) = elaborate_cli_file(path, report.as_mut());
    if let Some(report) = &mut report {
        let module = match &source_kind {
            ken_elaborator::modules::SourcePathKind::CatalogUnit(unit) => Some(unit),
            ken_elaborator::modules::SourcePathKind::Isolated(_) => None,
        };
        let root_results = if let Some(module) = module {
            env.module_state
                .root_results_for_report(&module.entry)
                .unwrap_or_else(|| {
                    let error = ken_elaborator::ElabError::Internal(format!(
                        "resolution report: missing checked root {}",
                        module.entry
                    ));
                    emit_coded_error(error.code(), format_args!("ken check: {error:?}"));
                    report.abort();
                    std::process::exit(1);
                })
        } else {
            &results
        };
        let document = ken_elaborator::resolution_report::resolution_report(
            &env,
            root_results,
            "check",
            module.as_ref().map(|m| m.entry.as_str()),
        )
        .unwrap_or_else(|error| {
            emit_coded_error(error.code(), format_args!("ken check: {error:?}"));
            report.abort();
            std::process::exit(1);
        });
        report.write(&document);
    }
    let reports = ken_elaborator::render_open_obligations_of_run(&env, &results);
    if reports.is_empty() {
        return;
    }
    for report in &reports {
        eprintln!("{report}");
    }
    eprintln!(
        "ken check: {} open obligation(s), status unknown",
        reports.len()
    );
}

/// `ken run <file>` — elaborate, evaluate, and drive a Console IO program.
///
/// Elaborates every declaration in `<file>`, resolves the ABI-shaped `main` by
/// name, supplies process input and capabilities, and drives its host tree.
///
/// Console IDs are harvested from the elaboration environment (`ElabEnv::globals`).
fn run_file(
    path: &OsStr,
    arguments: &[Vec<u8>],
    mut report: Option<resolution_report::ReportFile>,
) {
    let discovered =
        ken_elaborator::modules::discover_source_path(Path::new(path)).unwrap_or_else(|error| {
            emit_cli_error(CliError::RunSourceRead(PathBuf::from(path), error));
            if let Some(report) = &mut report {
                report.abort();
            }
            std::process::exit(1);
        });
    let source = std::fs::read_to_string(&discovered.canonical).unwrap_or_else(|error| {
        emit_cli_error(CliError::RunSourceRead(PathBuf::from(path), error));
        if let Some(report) = &mut report {
            report.abort();
        }
        std::process::exit(1);
    });
    let format = if discovered.canonical.to_string_lossy().ends_with(".ken.md") {
        ken_cli::SourceFormat::LiterateKen
    } else {
        ken_cli::SourceFormat::Ken
    };
    let folder = module_folder(&mut report.as_mut());
    let literate = format == ken_cli::SourceFormat::LiterateKen;
    let environment_for = |elaborate: &ken_cli::Elaborate<'_>| {
        elaborate_with_folder(folder, &discovered.kind, &source, literate, elaborate)
    };
    // SAFETY: no thread of this process changes the environment. `role` and
    // `run_parent` do, both on the main thread before any other is started.
    let environment = unsafe { ken_interp::environment_pairs_v1() };
    let cwd = std::env::current_dir().unwrap_or_else(|error| {
        emit_cli_error(CliError::RunWorkingDirectoryRead(error));
        if let Some(report) = &mut report {
            report.abort();
        }
        std::process::exit(1);
    });
    let mut host = ken_interp::PosixHost::new();
    let mut report_obligations = |reports: &[String]| {
        for report in reports {
            eprintln!("{report}");
        }
    };
    let mut report_resolution =
        |env: &ken_elaborator::ElabEnv, results: &[ken_elaborator::ElabResult]| {
            if let Some(report) = &mut report {
                let document =
                    ken_elaborator::resolution_report::resolution_report(env, results, "run", None)
                        .map_err(ken_cli::RunError::Elaboration)?;
                report.write(&document);
            }
            Ok(())
        };
    let cwd_bytes = os_bytes(cwd.as_os_str());
    let result = match &discovered.kind {
        ken_elaborator::modules::SourcePathKind::CatalogUnit(unit) => {
            ken_cli::run_loaded_catalog_unit_with_resolution_report(
                environment_for,
                unit,
                arguments,
                &environment,
                &cwd_bytes,
                &mut host,
                &mut report_obligations,
                &mut report_resolution,
            )
        }
        ken_elaborator::modules::SourcePathKind::Isolated(root) => {
            let roots: Vec<_> = root.iter().cloned().collect();
            ken_cli::run_program_with_resolution_report(
                environment_for,
                &source,
                format,
                &roots,
                arguments,
                &environment,
                &cwd_bytes,
                &mut host,
                &mut report_obligations,
                &mut report_resolution,
            )
        }
    };
    match result {
        Ok(outcome) => {
            if let Some(report) = &mut report {
                report.abort();
            }
            std::process::exit(outcome.exit_status);
        }
        Err(error) => {
            let code = error.code();
            let message = match &error {
                ken_cli::RunError::DuplicateEntrypoint => {
                    "ken run: duplicate entrypoint 'main'".to_owned()
                }
                ken_cli::RunError::MissingEntrypoint => format!(
                    "ken run: missing entrypoint 'main' in '{}'",
                    path.to_string_lossy()
                ),
                ken_cli::RunError::EntrypointAbiUnavailable => {
                    "ken run: entrypoint ABI declarations are unavailable".to_owned()
                }
                ken_cli::RunError::MissingCapability { effect } => {
                    format!("ken run: MissingCapability {{ effect = {effect} }}")
                }
                ken_cli::RunError::InvalidEntrypoint { authority } => format!(
                    "ken run: invalid entrypoint 'main': expected ProcessInput -> \
                     ProgramCaps {authority} -> HostIO {authority} ExitCode"
                ),
                ken_cli::RunError::ConsoleAbiUnavailable => {
                    "ken run: Console ABI declarations are unavailable".to_owned()
                }
                ken_cli::RunError::RootExecutionObservationUnavailable => {
                    "ken run: effective-UID observation is unavailable".to_owned()
                }
                ken_cli::RunError::CapabilityRoot(source) => {
                    format!("ken run: filesystem capability root unavailable: {source}")
                }
                ken_cli::RunError::Initialization(source) => {
                    format!("ken run: elaborator init failed: {source:?}")
                }
                ken_cli::RunError::Elaboration(source) => format!(
                    "ken run: elaboration error in '{}': {source:?}",
                    path.to_string_lossy()
                ),
                ken_cli::RunError::Io(ken_interp::RunIoError::UnknownTree) => {
                    "ken run: program evaluated to an open hole (Unknown)".to_owned()
                }
                ken_cli::RunError::Io(ken_interp::RunIoError::UnknownEffect(value)) => {
                    format!("ken run: unhandled effect: {value:?}")
                }
                ken_cli::RunError::Io(ken_interp::RunIoError::NotAnIOTree(value)) => {
                    format!("ken run: entrypoint did not return an IO tree: {value:?}")
                }
            };
            emit_coded_error(code, message);
            if let Some(report) = &mut report {
                report.abort();
            }
            std::process::exit(1);
        }
    }
}

fn print_help() {
    println!(
        "ken {} — verified topos-oriented language",
        env!("CARGO_PKG_VERSION")
    );
    println!();
    println!("Usage: ken <subcommand>");
    println!();
    println!("Subcommands:");
    println!("  run <file>    Elaborate and run a Ken source file (Console IO)");
    println!("  check <file>  Elaborate a Ken source file and verify its fences,");
    println!("                without driving IO (for pure-library entries)");
    println!("  native-build <file> <output-dir> <resource-profile.json>");
    println!("                Build the checked Program I main as a native artifact");
    println!("    --import-library <companion> <companion_hash>, before <file>, for each");
    println!("                library that the program calls");
    println!("  native-build --library <export>... <file> <output-dir>");
    println!("                Build functions as a static library for Ken programs");
    println!("  fmt [--check] <paths...>");
    println!("                Canonicalize Ken source, or check without writing");
    println!("  repl          Start the interactive REPL (the Little Prover loop)");
    println!("  version       Print version and kernel information");
    println!("  help          Print this message");
}

#[cfg(test)]
mod run_argument_tests {
    use std::ffi::OsString;

    use super::*;

    #[test]
    fn unknown_argument_before_separator_is_a_specific_error() {
        let args = vec![OsString::from("app.ken"), OsString::from("--bad")];
        assert_eq!(
            parse_run_invocation(&args).map(|_| ()),
            Err(RunArgumentError::UnexpectedBeforeSeparator(OsString::from(
                "--bad"
            )))
        );
    }

    #[cfg(unix)]
    #[test]
    fn program_arguments_after_separator_preserve_non_utf8_bytes() {
        use std::os::unix::ffi::OsStringExt;

        let raw = vec![0xff, 0x00, b'a'];
        let args = vec![
            OsString::from("app.ken"),
            OsString::from("--"),
            OsString::from_vec(raw.clone()),
        ];
        let invocation = parse_run_invocation(&args).expect("valid invocation");
        assert_eq!(invocation.arguments, vec![raw]);
    }
}
