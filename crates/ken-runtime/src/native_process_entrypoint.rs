//! Tested native process-entrypoint shell.
//!
//! This module stages byte-accurate process data for the Cranelift entrypoint,
//! maps the returned `ExitCode` through the same fail-closed function used by
//! the interpreter runner, and owns runtime diagnostic init/teardown. These
//! properties are tested and validated; successful native execution is never
//! promoted to a Ken proof.

use std::io::{self, Write};

use crate::{
    run_process_expr_with_cranelift, ConstructorDigests, NativeSeedEnvironment, RuntimeExpr, RuntimeGroundValue,
    RuntimeObservation, RuntimeSymbol, RuntimeTrap, RuntimeValue,
};

pub const PROCESS_INPUT_CONSTRUCTOR: &str = "ctor:prelude::ProcessInput::MkProcessInput";
pub const LIST_NIL_CONSTRUCTOR: &str = "ctor:prelude::List::Nil";
pub const LIST_CONS_CONSTRUCTOR: &str = "ctor:prelude::List::Cons";
pub const PROD_CONSTRUCTOR: &str = "ctor:prelude::Prod::MkProd";
pub const EXIT_SUCCESS_CONSTRUCTOR: &str = "ctor:prelude::ExitCode::Success";
pub const EXIT_FAILURE_CONSTRUCTOR: &str = "ctor:prelude::ExitCode::Failure";

/// Resolved constructor identities for one checked program package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeProcessSymbols {
    /// From which the constructors get their numbers. `None` if no driver gave them;
    /// [`crate::cranelift_backend`] makes no object of a program or a library then.
    pub constructor_digests: Option<ConstructorDigests>,
    pub process_input: RuntimeSymbol,
    pub list_nil: RuntimeSymbol,
    pub list_cons: RuntimeSymbol,
    pub prod: RuntimeSymbol,
    pub exit_success: RuntimeSymbol,
    pub exit_failure: RuntimeSymbol,
    pub result_err: RuntimeSymbol,
    pub result_ok: RuntimeSymbol,
    /// Checked program-constructed spine roles; not host-producible responses.
    pub itree_ret: RuntimeSymbol,
    pub itree_vis: RuntimeSymbol,
    pub coproduct_in_l: RuntimeSymbol,
    pub option_some: RuntimeSymbol,
    pub option_none: RuntimeSymbol,
    pub file_error: RuntimeSymbol,
    pub file_operation_read: RuntimeSymbol,
    pub file_operation_write: RuntimeSymbol,
    pub file_operation_change_mode: RuntimeSymbol,
    pub io_errors: Vec<RuntimeSymbol>,
    pub resource_host_io: RuntimeSymbol,
    pub resource_closed: RuntimeSymbol,
    pub resource_malformed: RuntimeSymbol,
    pub resource_right_not_held: RuntimeSymbol,
    pub resource_release_failed: RuntimeSymbol,
    pub resource_kind_mismatch: RuntimeSymbol,
    pub resource_buffer_limit: RuntimeSymbol,
    pub resource_allocation_failed: RuntimeSymbol,
    pub resource_invalid_offset: RuntimeSymbol,
    pub resource_invalid_bounds: RuntimeSymbol,
    pub resource_no_progress: RuntimeSymbol,
    pub resource_trace_identity: RuntimeSymbol,
    pub nat_zero: RuntimeSymbol,
    pub nat_suc: RuntimeSymbol,
    pub private_buffer_span: RuntimeSymbol,
    pub private_transfer_count: RuntimeSymbol,
    pub read_some: RuntimeSymbol,
    pub read_eof: RuntimeSymbol,
    pub wrote: RuntimeSymbol,
    pub mk_instant: RuntimeSymbol,
    pub mk_monotonic_instant: RuntimeSymbol,
    pub mk_deadline: RuntimeSymbol,
    pub read_chunk: RuntimeSymbol,
    pub read_result_eof: RuntimeSymbol,
    pub unit: RuntimeSymbol,
    pub bool_false: RuntimeSymbol,
    pub bool_true: RuntimeSymbol,
    pub file_operation_append: RuntimeSymbol,
    pub file_operation_metadata: RuntimeSymbol,
    pub file_metadata: RuntimeSymbol,
    pub file_kind_file: RuntimeSymbol,
    pub file_kind_directory: RuntimeSymbol,
    pub file_kind_symlink: RuntimeSymbol,
    pub file_kind_other: RuntimeSymbol,
    pub file_kind_fifo: RuntimeSymbol,
    pub file_kind_socket: RuntimeSymbol,
    pub file_kind_block_device: RuntimeSymbol,
    pub file_kind_char_device: RuntimeSymbol,
    pub file_operation_rename: RuntimeSymbol,
    pub file_operation_read_directory: RuntimeSymbol,
    pub file_operation_create_directory: RuntimeSymbol,
    pub file_operation_remove_file: RuntimeSymbol,
    pub file_operation_remove_directory: RuntimeSymbol,
    pub dir_entry: RuntimeSymbol,
    pub directory_entries: RuntimeSymbol,
    pub directory_end: RuntimeSymbol,
    pub resource_mapping_limit: RuntimeSymbol,
    pub px10_exit_symbols: [RuntimeSymbol; 2],
    pub resource_kind_symbols: [RuntimeSymbol; ken_host::RESOURCE_KIND_COUNT_V1],
    pub px11_address_symbols: [RuntimeSymbol; 3],
    pub px11_datagram_symbols: [RuntimeSymbol; 4],
    pub px12_readiness_symbols: [RuntimeSymbol; 11],
    pub px12_nonblocking_symbols: [RuntimeSymbol; 2],
    pub px12_signal_symbols: [RuntimeSymbol; 5],
    /// The error `bytes_decode` returns.
    pub utf8_invalid: RuntimeSymbol,
    pub file_operation_read_link: RuntimeSymbol,
    /// The answers of the first three `System` operations (spec 38 §1.17).
    pub system_names: RuntimeSymbol,
    pub system_processors: RuntimeSymbol,
    pub process_identity: RuntimeSymbol,
    pub file_operation_create_symbolic_link: RuntimeSymbol,
    pub file_operation_create_hard_link: RuntimeSymbol,
    pub file_operation_set_times: RuntimeSymbol,
    pub file_operation_change_owner: RuntimeSymbol,
    pub user_account: RuntimeSymbol,
    pub group_account: RuntimeSymbol,
    pub private_directory_grant: RuntimeSymbol,
}

impl NativeProcessSymbols {
    /// The checked floor ITree family is closed with exactly Ret and Vis.
    /// Recognize it by its resolved constructor identities, not a symbol suffix.
    pub(crate) fn is_itree_constructor(&self, constructor: &RuntimeSymbol) -> bool {
        constructor == &self.itree_ret || constructor == &self.itree_vis
    }

    pub(crate) fn legacy_prelude() -> Self {
        Self {
            constructor_digests: None,
            process_input: PROCESS_INPUT_CONSTRUCTOR.to_string(),
            list_nil: LIST_NIL_CONSTRUCTOR.to_string(),
            list_cons: LIST_CONS_CONSTRUCTOR.to_string(),
            prod: PROD_CONSTRUCTOR.to_string(),
            exit_success: EXIT_SUCCESS_CONSTRUCTOR.to_string(),
            exit_failure: EXIT_FAILURE_CONSTRUCTOR.to_string(),
            result_err: "ctor:prelude::Result::Err".to_string(),
            result_ok: "ctor:prelude::Result::Ok".to_string(),
            itree_ret: "ctor:prelude::ITree::Ret".to_string(),
            itree_vis: "ctor:prelude::ITree::Vis".to_string(),
            coproduct_in_l: "ctor:prelude::Coproduct::InL".to_string(),
            option_some: "ctor:prelude::Option::Some".to_string(),
            option_none: "ctor:prelude::Option::None".to_string(),
            file_error: "ctor:prelude::FileError::MkFileError".to_string(),
            file_operation_read: "ctor:prelude::FileOperation::OpReadFile".to_string(),
            file_operation_write: "ctor:prelude::FileOperation::OpWriteFile".to_string(),
            file_operation_change_mode: "ctor:prelude::FileOperation::OpChangeMode".to_string(),
            io_errors: [
                "NotFound",
                "PermissionDenied",
                "CapabilityDenied",
                "BrokenPipe",
                "Interrupted",
                "AlreadyExists",
                "InvalidInput",
                "IsDirectory",
                "NotDirectory",
                "NotEmpty",
                "Unsupported",
                "Revoked",
                "Other",
            ]
            .into_iter()
            .map(|name| format!("ctor:prelude::IOError::{name}"))
            .collect(),
            resource_host_io: "ctor:prelude::ResourceError::ResourceHostIO".to_string(),
            resource_closed: "ctor:prelude::ResourceError::Closed".to_string(),
            resource_malformed: "ctor:prelude::ResourceError::MalformedResource".to_string(),
            resource_right_not_held: "ctor:prelude::ResourceError::RightNotHeld".to_string(),
            resource_release_failed: "ctor:prelude::ResourceError::ReleaseFailed".to_string(),
            resource_kind_mismatch: "ctor:prelude::ResourceError::ResourceKindMismatch".to_string(),
            resource_buffer_limit: "ctor:prelude::ResourceError::BufferLimit".to_string(),
            resource_allocation_failed:
                "ctor:prelude::ResourceError::AllocationFailed".to_string(),
            resource_invalid_offset: "ctor:prelude::ResourceError::InvalidOffset".to_string(),
            resource_invalid_bounds: "ctor:prelude::ResourceError::InvalidBounds".to_string(),
            resource_no_progress: "ctor:prelude::ResourceError::NoProgress".to_string(),
            resource_trace_identity:
                "ctor:prelude::ResourceTraceIdentity::PrivateResourceTraceIdentity".to_string(),
            nat_zero: "ctor:prelude::Nat::Zero".to_string(),
            nat_suc: "ctor:prelude::Nat::Suc".to_string(),
            private_buffer_span: "ctor:prelude::BufferSpan::PrivateBufferSpan".to_string(),
            private_transfer_count: "ctor:prelude::TransferCount::PrivateTransferCount".to_string(),
            read_some: "ctor:prelude::ReadProgress::ReadSome".to_string(),
            read_eof: "ctor:prelude::ReadProgress::ReadEof".to_string(),
            wrote: "ctor:prelude::WriteProgress::Wrote".to_string(),
            mk_instant: "ctor:prelude::Instant::MkInstant".to_string(),
            mk_monotonic_instant: "ctor:prelude::MonotonicInstant::MkMonotonicInstant".to_string(),
            mk_deadline: "ctor:prelude::Deadline::MkDeadline".to_string(),
            read_chunk: "ctor:prelude::ReadResult::Chunk".to_string(),
            read_result_eof: "ctor:prelude::ReadResult::Eof".to_string(),
            unit: "ctor:prelude::Unit::MkUnit".to_string(),
            bool_false: "ctor:prelude::Bool::False".to_string(),
            bool_true: "ctor:prelude::Bool::True".to_string(),
            file_operation_append:
                "ctor:prelude::FileOperation::OpAppendFile".to_string(),
            file_operation_metadata:
                "ctor:prelude::FileOperation::OpMetadata".to_string(),
            file_metadata: "ctor:prelude::FileMetadata::MkFileMetadata".to_string(),
            file_kind_file: "ctor:prelude::FileKind::KFile".to_string(),
            file_kind_directory: "ctor:prelude::FileKind::KDirectory".to_string(),
            file_kind_symlink: "ctor:prelude::FileKind::KSymlink".to_string(),
            file_kind_other: "ctor:prelude::FileKind::KOther".to_string(),
            file_kind_fifo: "ctor:prelude::FileKind::KFifo".to_string(),
            file_kind_socket: "ctor:prelude::FileKind::KSocket".to_string(),
            file_kind_block_device: "ctor:prelude::FileKind::KBlockDevice".to_string(),
            file_kind_char_device: "ctor:prelude::FileKind::KCharDevice".to_string(),
            file_operation_rename:
                "ctor:prelude::FileOperation::OpRename".to_string(),
            file_operation_read_directory:
                "ctor:prelude::FileOperation::OpReadDirectory".to_string(),
            file_operation_create_directory:
                "ctor:prelude::FileOperation::OpCreateDirectory".to_string(),
            file_operation_remove_file:
                "ctor:prelude::FileOperation::OpRemoveFile".to_string(),
            file_operation_remove_directory:
                "ctor:prelude::FileOperation::OpRemoveDirectory".to_string(),
            dir_entry: "ctor:prelude::DirEntry::MkDirEntry".to_string(),
            directory_entries: "ctor:prelude::DirectoryProgress::DirectoryEntries".to_string(),
            directory_end: "ctor:prelude::DirectoryProgress::DirectoryEnd".to_string(),
            resource_mapping_limit: "ctor:prelude::ResourceError::MappingLimit".to_string(),
            px10_exit_symbols: ["Exited", "Signaled"]
                .map(|name| format!("ctor:prelude::ChildExit::{name}")),
            resource_kind_symbols: ken_host::resource_kind_population_v1().unwrap()
                .map(|(kind, _)| format!("ctor:prelude::ResourceKind::{kind:?}")),
            px11_address_symbols: ["PrivateSocketIPv4", "PrivateSocketIPv6", "PrivateSocketUnix"]
                .map(|name| format!("ctor:prelude::SocketAddress::{name}")),
            px11_datagram_symbols: [("DatagramFit", "WholeDatagram"), ("DatagramFit", "TruncatedDatagram"), ("DatagramReceipt", "EmptyDatagram"), ("DatagramReceipt", "ReceivedDatagram")]
                .map(|(owner, name)| format!("ctor:prelude::{owner}::{name}")),
            px12_readiness_symbols: [
                ("ReadinessOutcome", "ReadinessReady"),
                ("ReadinessOutcome", "ReadinessExpired"),
                ("ReadinessEvent", "MemberReady"),
                ("ReadinessEvent", "MemberReleased"),
                ("ReadinessInterest", "ReadableInterest"),
                ("ReadinessInterest", "WritableInterest"),
                ("ReadinessInterest", "PeerClosedInterest"),
                ("ReadinessInterest", "ChildExitedInterest"),
                ("ReadinessMode", "LevelTriggered"),
                ("ReadinessMode", "EdgeTriggered"),
                ("ReadinessMode", "OneShot"),
            ]
                .map(|(owner, name)| format!("ctor:prelude::{owner}::{name}")),
            px12_nonblocking_symbols: ["Completed", "WouldBlock"]
                .map(|name| format!("ctor:prelude::Nonblocking::{name}")),
            px12_signal_symbols: ["Hangup", "Interrupt", "User1", "User2", "Terminate"]
                .map(|name| format!("ctor:prelude::Signal::{name}")),
            utf8_invalid: "ctor:prelude::Utf8Error::InvalidUtf8".to_string(),
            file_operation_read_link: "ctor:prelude::FileOperation::OpReadLink".to_string(),
            system_names: "ctor:prelude::SystemNames::MkSystemNames".to_string(),
            system_processors: "ctor:prelude::SystemProcessors::MkSystemProcessors".to_string(),
            process_identity: "ctor:prelude::ProcessIdentity::MkProcessIdentity".to_string(),
            file_operation_create_symbolic_link:
                "ctor:prelude::FileOperation::OpCreateSymbolicLink".to_string(),
            file_operation_create_hard_link: "ctor:prelude::FileOperation::OpCreateHardLink"
                .to_string(),
            file_operation_set_times: "ctor:prelude::FileOperation::OpSetTimes".to_string(),
            file_operation_change_owner: "ctor:prelude::FileOperation::OpChangeOwner".to_string(),
            user_account: "ctor:prelude::UserAccount::MkUserAccount".to_string(),
            group_account: "ctor:prelude::GroupAccount::MkGroupAccount".to_string(),
            private_directory_grant: "ctor:prelude::DirectoryGrant::PrivateDirectoryGrant"
                .to_string(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeProcessInput {
    pub arguments: Vec<Vec<u8>>,
    pub environment: Vec<(Vec<u8>, Vec<u8>)>,
    pub working_directory: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProcessExitCode {
    Success,
    Failure(i64),
    MalformedFailure,
    Malformed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcessExitMapping {
    pub status: i32,
    pub trap_report: Option<&'static str>,
}

/// The single interpreter/native `ExitCode -> i32` mapping.
///
/// Every malformed or absent result fails closed to status 1 and names the
/// malformed boundary in a trap report. `Failure 0` also fails closed to 1.
pub fn process_exit_status(exit_code: ProcessExitCode) -> ProcessExitMapping {
    match exit_code {
        ProcessExitCode::Success => ProcessExitMapping {
            status: 0,
            trap_report: None,
        },
        ProcessExitCode::Failure(0) => ProcessExitMapping {
            status: 1,
            trap_report: None,
        },
        ProcessExitCode::Failure(code @ 1..=255) => ProcessExitMapping {
            status: code as i32,
            trap_report: None,
        },
        ProcessExitCode::Failure(_) | ProcessExitCode::MalformedFailure => ProcessExitMapping {
            status: 1,
            trap_report: Some("malformed ExitCode::Failure payload"),
        },
        ProcessExitCode::Malformed => ProcessExitMapping {
            status: 1,
            trap_report: Some("entrypoint returned a malformed ExitCode"),
        },
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeProcessOutcome {
    pub exit_status: i32,
    pub observation: Option<RuntimeObservation>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeProcessRuntimeSupportFact {
    Available,
}

#[derive(Debug)]
pub struct NativeProcessRuntime {
    pub staged_process_input: RuntimeValue,
    pub trap_reporting: NativeProcessRuntimeSupportFact,
}

/// Initialize the native process runtime before the entrypoint is lowered.
pub fn initialize_native_process_runtime(input: &NativeProcessInput) -> NativeProcessRuntime {
    NativeProcessRuntime {
        staged_process_input: native_process_input_value(input),
        trap_reporting: NativeProcessRuntimeSupportFact::Available,
    }
}

/// Tear down the native process runtime by flushing its diagnostic streams.
pub fn teardown_native_process_runtime(stderr: &mut impl Write) {
    flush_diagnostics(stderr);
}

/// Construct the post-erasure runtime value corresponding to
/// `MkProcessInput (List Bytes) (List (Prod Bytes Bytes)) Bytes`.
pub fn native_process_input_value(input: &NativeProcessInput) -> RuntimeValue {
    let arguments = list_value(input.arguments.iter().cloned().map(RuntimeValue::Bytes));
    let environment = list_value(input.environment.iter().cloned().map(|(key, value)| {
        RuntimeValue::Constructor {
            constructor: PROD_CONSTRUCTOR.to_string(),
            args: vec![RuntimeValue::Bytes(key), RuntimeValue::Bytes(value)],
        }
    }));
    RuntimeValue::Constructor {
        constructor: PROCESS_INPUT_CONSTRUCTOR.to_string(),
        args: vec![
            arguments,
            environment,
            RuntimeValue::Bytes(input.working_directory.clone()),
        ],
    }
}

fn list_value(values: impl IntoIterator<Item = RuntimeValue>) -> RuntimeValue {
    values
        .into_iter()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .fold(
            RuntimeValue::Constructor {
                constructor: LIST_NIL_CONSTRUCTOR.to_string(),
                args: vec![],
            },
            |tail, head| RuntimeValue::Constructor {
                constructor: LIST_CONS_CONSTRUCTOR.to_string(),
                args: vec![head, tail],
            },
        )
}

/// Initialize, execute, report, and tear down one native process entrypoint.
///
/// `entrypoint` consumes the staged `ProcessInput` as `RuntimeExpr::Var(0)`.
/// This is the runtime-init staging route: the unchanged entry expression is
/// lowered against the current invocation's value, and raw process bytes are
/// never coerced through UTF-8.
pub fn run_native_process_entrypoint(
    input: &NativeProcessInput,
    entrypoint: &RuntimeExpr,
    profile: crate::boundary_resource_profile::BoundaryResourceProfileV3,
) -> NativeProcessOutcome {
    let stderr = io::stderr();
    run_native_process_entrypoint_with_stderr(input, entrypoint, profile, &mut stderr.lock())
}

pub fn run_native_process_entrypoint_with_stderr<W>(
    input: &NativeProcessInput,
    entrypoint: &RuntimeExpr,
    profile: crate::boundary_resource_profile::BoundaryResourceProfileV3,
    stderr: &mut W,
) -> NativeProcessOutcome
where
    W: Write,
{
    let runtime = initialize_native_process_runtime(input);

    let report = match run_process_expr_with_cranelift(
        entrypoint,
        &NativeSeedEnvironment::empty(profile),
        &runtime.staged_process_input,
    ) {
        Ok(report) => report,
        Err(error) => {
            report_trap(stderr, &format!("native entrypoint failed: {error}"));
            teardown_native_process_runtime(stderr);
            return NativeProcessOutcome {
                exit_status: 1,
                observation: None,
            };
        }
    };

    let mapping = match &report.observation {
        RuntimeObservation::Returned(value) => process_exit_status(runtime_exit_code(value)),
        RuntimeObservation::Trapped(trap) => {
            report_runtime_trap(stderr, trap);
            ProcessExitMapping {
                status: 1,
                trap_report: None,
            }
        }
    };
    if let Some(message) = mapping.trap_report {
        report_trap(stderr, message);
    }
    teardown_native_process_runtime(stderr);
    NativeProcessOutcome {
        exit_status: mapping.status,
        observation: Some(report.observation),
    }
}

fn runtime_exit_code(value: &RuntimeGroundValue) -> ProcessExitCode {
    match value {
        RuntimeGroundValue::Constructor { constructor, .. }
            if constructor == EXIT_SUCCESS_CONSTRUCTOR =>
        {
            ProcessExitCode::Success
        }
        RuntimeGroundValue::Constructor { constructor, args }
            if constructor == EXIT_FAILURE_CONSTRUCTOR =>
        {
            match args.as_slice() {
                [RuntimeGroundValue::Int(crate::RuntimeIntV1::Small(code))] => {
                    ProcessExitCode::Failure(*code)
                }
                _ => ProcessExitCode::MalformedFailure,
            }
        }
        _ => ProcessExitCode::Malformed,
    }
}

fn report_runtime_trap(stderr: &mut impl Write, trap: &RuntimeTrap) {
    report_trap(stderr, &format!("{:?}: {}", trap.code, trap.message));
}

fn report_trap(stderr: &mut impl Write, message: &str) {
    let _ = writeln!(stderr, "ken native trap: {message}");
}

fn flush_diagnostics(stderr: &mut impl Write) {
    let _ = io::stdout().flush();
    let _ = stderr.flush();
}

#[cfg(test)]
mod tests {

    /// ⛔ **Closure-free structural comparison for test assertions.**
    ///
    /// `RuntimeValue` no longer implements `PartialEq` (`D2`): a blanket derive
    /// would have granted ordinary-closure structural equality, which
    /// `spec/40-runtime/41-values.md §2.1` denies. These assertions only ever
    /// compare closure-free process-input values, so they compare the
    /// **ground projection** — which keeps its derives precisely because it has
    /// no closure arm.
    ///
    /// ⚠ Fail-closed: a `ClosureRef` anywhere in either operand yields `None`
    /// and the assertion fails, rather than being silently skipped or answered.
    fn ground_eq(a: &RuntimeValue, b: &RuntimeValue) -> bool {
        fn ground(v: &RuntimeValue) -> Option<RuntimeGroundValue> {
            Some(match v {
                RuntimeValue::Bool(x) => RuntimeGroundValue::Bool(*x),
                RuntimeValue::Int(x) => RuntimeGroundValue::Int(x.clone()),
                RuntimeValue::Bytes(x) => RuntimeGroundValue::Bytes(x.clone()),
                RuntimeValue::String(x) => RuntimeGroundValue::String(x.clone()),
                RuntimeValue::Constructor { constructor, args } => {
                    RuntimeGroundValue::Constructor {
                        constructor: constructor.clone(),
                        args: args.iter().map(ground).collect::<Option<Vec<_>>>()?,
                    }
                }
                RuntimeValue::Record { fields } => RuntimeGroundValue::Record {
                    fields: fields
                        .iter()
                        .map(|(n, v)| Some((n.clone(), ground(v)?)))
                        .collect::<Option<Vec<_>>>()?,
                },
                // ⛔ A closure has no ground image and therefore no equality.
                RuntimeValue::ClosureRef { .. } | RuntimeValue::Unknown => return None,
            })
        }
        match (ground(a), ground(b)) {
            (Some(x), Some(y)) => x == y,
            _ => false,
        }
    }
    use super::*;
    use crate::{RuntimeTrapCode, RuntimeValue};

    fn failure(code: i64) -> RuntimeExpr {
        failure_expr(RuntimeExpr::Value(RuntimeValue::Int((code).into())))
    }

    fn failure_expr(code: RuntimeExpr) -> RuntimeExpr {
        RuntimeExpr::Construct {
            constructor: EXIT_FAILURE_CONSTRUCTOR.to_string(),
            args: vec![code],
        }
    }

    fn success() -> RuntimeExpr {
        RuntimeExpr::Construct {
            constructor: EXIT_SUCCESS_CONSTRUCTOR.to_string(),
            args: vec![],
        }
    }

    fn process_entry(body: RuntimeExpr) -> RuntimeExpr {
        RuntimeExpr::Match {
            scrutinee: Box::new(RuntimeExpr::Var(0)),
            cases: vec![crate::RuntimeMatchCase {
                constructor: PROCESS_INPUT_CONSTRUCTOR.to_string(),
                binders: 3,
                body,
            }],
            default: RuntimeTrap {
                code: RuntimeTrapCode::PatternMatchFailure,
                message: "native process input is malformed".to_string(),
            },
            borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
        }
    }

    fn argc_entrypoint() -> RuntimeExpr {
        process_entry(RuntimeExpr::Match {
            scrutinee: Box::new(RuntimeExpr::Var(0)),
            cases: vec![crate::RuntimeMatchCase {
                constructor: LIST_CONS_CONSTRUCTOR.to_string(),
                binders: 2,
                body: RuntimeExpr::Match {
                    scrutinee: Box::new(RuntimeExpr::Var(1)),
                    cases: vec![
                        crate::RuntimeMatchCase {
                            constructor: LIST_NIL_CONSTRUCTOR.to_string(),
                            binders: 0,
                            body: failure(1),
                        },
                        crate::RuntimeMatchCase {
                            constructor: LIST_CONS_CONSTRUCTOR.to_string(),
                            binders: 2,
                            body: failure(3),
                        },
                    ],
                    default: RuntimeTrap {
                        code: RuntimeTrapCode::PatternMatchFailure,
                        message: "native argv tail is malformed".to_string(),
                    },
                    borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
                },
            }],
            default: RuntimeTrap {
                code: RuntimeTrapCode::PatternMatchFailure,
                message: "native argv is empty or malformed".to_string(),
            },
            borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
        })
    }

    fn environment_key_length_entrypoint() -> RuntimeExpr {
        process_entry(RuntimeExpr::Match {
            scrutinee: Box::new(RuntimeExpr::Var(1)),
            cases: vec![crate::RuntimeMatchCase {
                constructor: LIST_CONS_CONSTRUCTOR.to_string(),
                binders: 2,
                body: RuntimeExpr::Match {
                    scrutinee: Box::new(RuntimeExpr::Var(0)),
                    cases: vec![crate::RuntimeMatchCase {
                        constructor: PROD_CONSTRUCTOR.to_string(),
                        binders: 2,
                        body: failure_expr(RuntimeExpr::PrimitiveCall {
                            primitive: crate::RuntimePrimitive {
                                symbol: "bytes_length".to_string(),
                                partiality: crate::RuntimePartiality::Total,
                            },
                            args: vec![RuntimeExpr::Var(0)],
                        }),
                    }],
                    default: RuntimeTrap {
                        code: RuntimeTrapCode::PatternMatchFailure,
                        message: "native environment pair is malformed".to_string(),
                    },
                    borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
                },
            }],
            default: RuntimeTrap {
                code: RuntimeTrapCode::PatternMatchFailure,
                message: "native environment is empty or malformed".to_string(),
            },
            borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
        })
    }

    fn list_len(value: &RuntimeValue) -> usize {
        match value {
            RuntimeValue::Constructor { constructor, args }
                if constructor == LIST_NIL_CONSTRUCTOR && args.is_empty() =>
            {
                0
            }
            RuntimeValue::Constructor { constructor, args }
                if constructor == LIST_CONS_CONSTRUCTOR && args.len() == 2 =>
            {
                1 + list_len(&args[1])
            }
            other => panic!("malformed staged list: {other:?}"),
        }
    }

    fn process_parts(value: &RuntimeValue) -> (&RuntimeValue, &RuntimeValue, &[u8]) {
        let RuntimeValue::Constructor { constructor, args } = value else {
            panic!("ProcessInput is not a constructor")
        };
        assert_eq!(constructor, PROCESS_INPUT_CONSTRUCTOR);
        let [arguments, environment, RuntimeValue::Bytes(cwd)] = args.as_slice() else {
            panic!("ProcessInput has the wrong field shape")
        };
        (arguments, environment, cwd)
    }

    #[test]
    fn two_distinct_argv_vectors_reach_the_native_entry() {
        let entrypoint = argc_entrypoint();
        for (arguments, expected) in [
            (vec![b"ken".to_vec()], 1),
            (vec![b"ken".to_vec(), b"one".to_vec(), vec![0xff, 0x00]], 3),
        ] {
            let input = NativeProcessInput {
                arguments,
                environment: vec![],
                working_directory: b"/tmp".to_vec(),
            };
            let mut stderr = Vec::new();
            let outcome =
                run_native_process_entrypoint_with_stderr(&input, &entrypoint, crate::boundary_resource_profile::starter_smoke_profile(), &mut stderr);
            assert_eq!(outcome.exit_status, expected);
            assert!(stderr.is_empty());
        }
    }

    #[test]
    fn argv_environment_and_cwd_are_byte_accurate_and_field_ordered() {
        let input = NativeProcessInput {
            arguments: vec![vec![0xff, b'a'], vec![0x00]],
            environment: vec![(vec![0xfe], vec![0xfd, 0x00])],
            working_directory: vec![b'/', 0xfc],
        };
        let staged = native_process_input_value(&input);
        let (arguments, environment, cwd) = process_parts(&staged);
        assert_eq!(list_len(arguments), 2);
        assert_eq!(list_len(environment), 1);
        assert_eq!(cwd, &[b'/', 0xfc]);

        let RuntimeValue::Constructor { args, .. } = arguments else {
            unreachable!()
        };
        assert!(ground_eq(&args[0], &RuntimeValue::Bytes(vec![0xff, b'a'])));
        let RuntimeValue::Constructor { args, .. } = environment else {
            unreachable!()
        };
        let RuntimeValue::Constructor {
            constructor,
            args: pair,
        } = &args[0]
        else {
            panic!("environment head is not Prod")
        };
        assert_eq!(constructor, PROD_CONSTRUCTOR);
        assert!(ground_eq(&pair[0], &RuntimeValue::Bytes(vec![0xfe])));
        assert!(ground_eq(&pair[1], &RuntimeValue::Bytes(vec![0xfd, 0x00])));
    }

    #[test]
    fn byte_environment_reaches_the_native_entry() {
        let input = NativeProcessInput {
            arguments: vec![b"ken".to_vec()],
            environment: vec![(vec![0xff, b'K'], vec![0x00, 0xfe])],
            working_directory: vec![],
        };
        let mut stderr = Vec::new();
        let entrypoint = environment_key_length_entrypoint();
        let outcome = run_native_process_entrypoint_with_stderr(&input, &entrypoint, crate::boundary_resource_profile::starter_smoke_profile(), &mut stderr);
        assert_eq!(outcome.exit_status, 2);
        assert!(stderr.is_empty());
    }

    #[test]
    fn runtime_init_makes_trap_reporting_available_before_entry() {
        let input = NativeProcessInput {
            arguments: vec![b"ken".to_vec()],
            environment: vec![],
            working_directory: b"/tmp".to_vec(),
        };
        let runtime = initialize_native_process_runtime(&input);
        assert_eq!(
            runtime.trap_reporting,
            NativeProcessRuntimeSupportFact::Available
        );
        assert!(ground_eq(
            &runtime.staged_process_input,
            &native_process_input_value(&input)
        ));
    }

    #[test]
    fn exit_status_mapping_is_shared_and_fails_closed() {
        assert_eq!(process_exit_status(ProcessExitCode::Success).status, 0);
        assert_eq!(process_exit_status(ProcessExitCode::Failure(0)).status, 1);
        assert_eq!(
            process_exit_status(ProcessExitCode::Failure(255)).status,
            255
        );

        let input = NativeProcessInput {
            arguments: vec![],
            environment: vec![],
            working_directory: vec![],
        };
        let mut stderr = Vec::new();
        let malformed_entrypoint = RuntimeExpr::Value(RuntimeValue::Int((0).into()));
        let malformed =
            run_native_process_entrypoint_with_stderr(&input, &malformed_entrypoint, crate::boundary_resource_profile::starter_smoke_profile(), &mut stderr);
        assert_eq!(malformed.exit_status, 1);
        assert!(String::from_utf8(stderr)
            .unwrap()
            .contains("entrypoint returned a malformed ExitCode"));

        let mut malformed_failure_stderr = Vec::new();
        let malformed_failure_entrypoint = RuntimeExpr::Value(RuntimeValue::Constructor {
            constructor: EXIT_FAILURE_CONSTRUCTOR.to_string(),
            args: vec![],
        });
        let malformed_failure = run_native_process_entrypoint_with_stderr(
            &input,
            &malformed_failure_entrypoint,
            crate::boundary_resource_profile::starter_smoke_profile(),
            &mut malformed_failure_stderr,
        );
        assert_eq!(malformed_failure.exit_status, 1);
        assert!(String::from_utf8(malformed_failure_stderr)
            .unwrap()
            .contains("malformed ExitCode::Failure payload"));
    }

    #[test]
    fn trap_reports_to_runtime_stderr_and_clean_run_does_not() {
        let input = NativeProcessInput {
            arguments: vec![],
            environment: vec![],
            working_directory: vec![],
        };
        let mut clean_stderr = Vec::new();
        let clean =
            run_native_process_entrypoint_with_stderr(&input, &success(), crate::boundary_resource_profile::starter_smoke_profile(), &mut clean_stderr);
        assert_eq!(clean.exit_status, 0);
        assert!(clean_stderr.is_empty());

        let mut trap_stderr = Vec::new();
        let trap_entrypoint = RuntimeExpr::Trap(RuntimeTrap {
            code: RuntimeTrapCode::ExplicitTrap,
            message: "fixture trap".to_string(),
        });
        let trapped =
            run_native_process_entrypoint_with_stderr(&input, &trap_entrypoint, crate::boundary_resource_profile::starter_smoke_profile(), &mut trap_stderr);
        assert_eq!(trapped.exit_status, 1);
        let report = String::from_utf8(trap_stderr).unwrap();
        assert!(report.contains("ken native trap"));
        assert!(report.contains("ExplicitTrap: fixture trap"));
    }

    #[test]
    fn host_effect_execution_remains_a_named_unavailable_lane() {
        let input = NativeProcessInput {
            arguments: vec![],
            environment: vec![],
            working_directory: vec![],
        };
        let mut stderr = Vec::new();
        let effect_entrypoint = RuntimeExpr::Effect {
            bracket_acquire: None,
            family: "Console".to_string(),
            operation: ken_host::HostOpV1::ConsoleRead,
            capability: None,
            args: vec![],
        };
        let outcome =
            run_native_process_entrypoint_with_stderr(&input, &effect_entrypoint, crate::boundary_resource_profile::starter_smoke_profile(), &mut stderr);
        assert_eq!(outcome.exit_status, 1);
        let report = String::from_utf8(stderr).unwrap();
        assert!(report.contains("unsupported runtime-IR lowering: Effect"));
        assert!(report.contains("Console.257"));
    }
}
