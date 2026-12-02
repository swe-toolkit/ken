//! Evidence-bearing confirmation gate over PX5's sealed catalog.

use ken_host::{EffectObservation, HostOpAvailabilityV1, HostOpV1};

use crate::{compare_canonical_exact, CanonicalDifferentialRun};

pub fn native_tested_lanes() -> Vec<HostOpV1> {
    HostOpV1::ALL
        .into_iter()
        .filter(|operation| operation.availability() == HostOpAvailabilityV1::NativeTested)
        .collect()
}

pub fn deferred_named_lanes() -> Vec<HostOpV1> {
    HostOpV1::ALL
        .into_iter()
        .filter(|operation| {
            operation.availability() == HostOpAvailabilityV1::RepresentedUnavailable
        })
        .collect()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NativeTestedEvidence {
    exact_artifact_executed: bool,
    canonical_observation_equal: bool,
    operation_observed_in_both_lanes: bool,
}

impl NativeTestedEvidence {
    pub fn from_run(operation: HostOpV1, run: &CanonicalDifferentialRun) -> Self {
        Self {
            exact_artifact_executed: run.exact_artifact_executed,
            canonical_observation_equal: run.compare_exact().is_ok(),
            operation_observed_in_both_lanes: [&run.interpreter, &run.native].into_iter().all(
                |observation| {
                    observation
                        .effect_trace
                        .iter()
                        .any(|event| event.operation == operation)
                },
            ),
        }
    }

    /// ClockWallNow is nondeterministic, so its promotion evidence uses the
    /// operation-specific symmetric projection rather than pretending two real
    /// instants should be byte-equal. The projection still compares the full
    /// external observation after erasing only the Instant field.
    pub fn from_clock_wall_now_run(run: &CanonicalDifferentialRun) -> Self {
        let operation = HostOpV1::ClockWallNow;
        Self {
            exact_artifact_executed: run.exact_artifact_executed,
            canonical_observation_equal: run.compare_clock_wall_now().is_ok(),
            operation_observed_in_both_lanes: [&run.interpreter, &run.native]
                .into_iter()
                .all(|observation| {
                    observation
                        .effect_trace
                        .iter()
                        .any(|event| event.operation == operation)
                }),
        }
    }

    pub fn from_monotonic_now_run(run: &CanonicalDifferentialRun) -> Self {
        Self::from_projected_run(HostOpV1::ClockMonotonicNow, run, run.compare_monotonic_now().is_ok())
    }

    pub fn from_sleep_until_run(run: &CanonicalDifferentialRun, duration: u64) -> Self {
        Self::from_projected_run(HostOpV1::ClockSleepUntil, run, run.compare_sleep_until(duration).is_ok())
    }

    pub fn from_random_bytes_run(run: &CanonicalDifferentialRun) -> Self {
        Self::from_projected_run(HostOpV1::EntropyRandomBytes, run, run.compare_random_bytes().is_ok())
    }

    fn from_projected_run(operation: HostOpV1, run: &CanonicalDifferentialRun, equal: bool) -> Self {
        Self {
            exact_artifact_executed: run.exact_artifact_executed,
            canonical_observation_equal: equal,
            operation_observed_in_both_lanes: [&run.interpreter, &run.native]
                .into_iter()
                .all(|lane| lane.effect_trace.iter().any(|event| event.operation == operation)),
        }
    }

    /// ConsoleRead evidence binds both lanes to the same finite stdin fixture
    /// and retains exact reply bytes after validating Chunk/EOF discipline.
    pub fn from_console_read_run(
        run: &CanonicalDifferentialRun,
        stdin: &[u8],
        limits: &[u64],
    ) -> Self {
        let operation = HostOpV1::ConsoleRead;
        Self {
            exact_artifact_executed: run.exact_artifact_executed,
            canonical_observation_equal: run
                .compare_console_read(stdin, limits)
                .is_ok(),
            operation_observed_in_both_lanes: [&run.interpreter, &run.native]
                .into_iter()
                .all(|observation| {
                    observation
                        .effect_trace
                        .iter()
                        .any(|event| event.operation == operation)
                }),
        }
    }

    /// FsAppendFile evidence first validates the exact request/Unit reply and
    /// before-plus-appended content/count relation on both real roots.
    pub fn from_fs_append_file_run(
        run: &CanonicalDifferentialRun,
        request_path: &[u8],
        filesystem_path: &[u8],
        before: &[u8],
        appended: &[u8],
    ) -> Self {
        let operation = HostOpV1::FsAppendFile;
        Self {
            exact_artifact_executed: run.exact_artifact_executed,
            canonical_observation_equal: run
                .compare_fs_append_file(
                    request_path,
                    filesystem_path,
                    before,
                    appended,
                )
                .is_ok(),
            operation_observed_in_both_lanes: [&run.interpreter, &run.native]
                .into_iter()
                .all(|observation| {
                    observation
                        .effect_trace
                        .iter()
                        .any(|event| event.operation == operation)
                }),
        }
    }

    /// Set-length evidence binds the requests to their WRITE acquisitions and
    /// verifies the intermediate reads and final bytes in both real roots.
    pub fn from_fs_set_length_run(
        run: &CanonicalDifferentialRun,
        path: &str,
        before: &[u8],
        lengths: [u64; 2],
    ) -> Self {
        let mut evidence = Self::from_run(HostOpV1::FsSetLength, run);
        evidence.canonical_observation_equal &= run.matches_fs_set_length(path, before, lengths);
        evidence
    }

    /// FsMetadata evidence binds both response fields to the corresponding
    /// regular-file and directory artifacts before requiring exact parity.
    pub fn from_fs_metadata_run(
        run: &CanonicalDifferentialRun,
        paths: &[(&[u8], &[u8])],
    ) -> Self {
        let operation = HostOpV1::FsMetadata;
        Self {
            exact_artifact_executed: run.exact_artifact_executed,
            canonical_observation_equal: run.compare_fs_metadata(paths).is_ok(),
            operation_observed_in_both_lanes: [&run.interpreter, &run.native]
                .into_iter()
                .all(|observation| {
                    observation
                        .effect_trace
                        .iter()
                        .any(|event| event.operation == operation)
                }),
        }
    }

    /// Compare the entries against an independent oracle without rewriting either trace.
    pub fn from_directory_stream_run(
        operation: HostOpV1,
        run: &CanonicalDifferentialRun,
        request_path: &[u8],
        expected_entries: &[ken_host::DirEntryV1],
    ) -> Self {
        assert!(matches!(operation, HostOpV1::FsOpenDirectory | HostOpV1::FsReadDirectoryBatch));
        Self {
            exact_artifact_executed: run.exact_artifact_executed,
            canonical_observation_equal: run
                .compare_directory_stream(request_path, expected_entries)
                .is_ok(),
            operation_observed_in_both_lanes: [&run.interpreter, &run.native]
                .into_iter()
                .all(|observation| {
                    observation
                        .effect_trace
                        .iter()
                        .any(|event| event.operation == operation)
                }),
        }
    }

    pub fn from_fs_create_directory_run(
        run: &CanonicalDifferentialRun,
        request_path: &[u8],
        filesystem_path: &[u8],
    ) -> Self {
        let operation = HostOpV1::FsCreateDirectory;
        Self {
            exact_artifact_executed: run.exact_artifact_executed,
            canonical_observation_equal: run
                .compare_fs_create_directory(request_path, filesystem_path, None)
                .is_ok(),
            operation_observed_in_both_lanes: [&run.interpreter, &run.native]
                .into_iter()
                .all(|observation| {
                    observation
                        .effect_trace
                        .iter()
                        .any(|event| event.operation == operation)
                }),
        }
    }

    pub fn from_fs_remove_file_run(
        run: &CanonicalDifferentialRun,
        request_path: &[u8],
        filesystem_path: &[u8],
    ) -> Self {
        let operation = HostOpV1::FsRemoveFile;
        Self {
            exact_artifact_executed: run.exact_artifact_executed,
            canonical_observation_equal: run
                .compare_fs_remove_file(request_path, filesystem_path, None)
                .is_ok(),
            operation_observed_in_both_lanes: [&run.interpreter, &run.native]
                .into_iter()
                .all(|observation| {
                    observation
                        .effect_trace
                        .iter()
                        .any(|event| event.operation == operation)
                }),
        }
    }

    pub fn from_fs_remove_directory_run(
        run: &CanonicalDifferentialRun,
        request_path: &[u8],
        filesystem_path: &[u8],
        recursive: bool,
    ) -> Self {
        let operation = HostOpV1::FsRemoveDirectory;
        Self {
            exact_artifact_executed: run.exact_artifact_executed,
            canonical_observation_equal: run
                .compare_fs_remove_directory(
                    request_path,
                    filesystem_path,
                    recursive,
                    None,
                )
                .is_ok(),
            operation_observed_in_both_lanes: [&run.interpreter, &run.native]
                .into_iter()
                .all(|observation| {
                    observation
                        .effect_trace
                        .iter()
                        .any(|event| event.operation == operation)
                }),
        }
    }

    /// FsRename evidence binds both lanes to the same exact before/after
    /// one-node move and Unit result classification.
    pub fn from_fs_rename_run(
        run: &CanonicalDifferentialRun,
        request_source: &[u8],
        request_destination: &[u8],
        filesystem_source: &[u8],
        filesystem_destination: &[u8],
        original: &[u8],
    ) -> Self {
        let operation = HostOpV1::FsRename;
        Self {
            exact_artifact_executed: run.exact_artifact_executed,
            canonical_observation_equal: run
                .compare_fs_rename(
                    request_source,
                    request_destination,
                    filesystem_source,
                    filesystem_destination,
                    original,
                )
                .is_ok(),
            operation_observed_in_both_lanes: [&run.interpreter, &run.native]
                .into_iter()
                .all(|observation| {
                    observation
                        .effect_trace
                        .iter()
                        .any(|event| event.operation == operation)
                }),
        }
    }

    /// CaptureHost and hand-fed observations can exercise comparator units but
    /// can never manufacture exact-artifact evidence.
    pub fn unit_or_negative_control(
        operation: HostOpV1,
        interpreter: &EffectObservation,
        subject: &EffectObservation,
    ) -> Self {
        Self {
            exact_artifact_executed: false,
            canonical_observation_equal: compare_canonical_exact(interpreter, subject).is_ok(),
            operation_observed_in_both_lanes: [interpreter, subject].into_iter().all(
                |observation| {
                    observation
                        .effect_trace
                        .iter()
                        .any(|event| event.operation == operation)
                },
            ),
        }
    }

    pub fn permits_confirmation(self) -> bool {
        self.exact_artifact_executed
            && self.canonical_observation_equal
            && self.operation_observed_in_both_lanes
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusTransitionError {
    OutsideNativeTestedSet(HostOpV1),
    MissingExactArtifactEvidence(HostOpV1),
    ExternalObservationMismatch(HostOpV1),
    OperationNotObserved(HostOpV1),
}

/// Confirm that PX5's catalog transition is backed by exact PX6 artifact
/// evidence. Deferred operations cannot be confirmed through this gate.
pub fn confirm_native_tested_transition(
    operation: HostOpV1,
    evidence: NativeTestedEvidence,
) -> Result<HostOpAvailabilityV1, StatusTransitionError> {
    if !ken_host::NATIVE_TESTED_TARGETS_V1.contains(&operation)
        || operation.availability() != HostOpAvailabilityV1::NativeTested
    {
        return Err(StatusTransitionError::OutsideNativeTestedSet(operation));
    }
    if !evidence.exact_artifact_executed {
        return Err(StatusTransitionError::MissingExactArtifactEvidence(
            operation,
        ));
    }
    if !evidence.canonical_observation_equal {
        return Err(StatusTransitionError::ExternalObservationMismatch(
            operation,
        ));
    }
    if !evidence.operation_observed_in_both_lanes {
        return Err(StatusTransitionError::OperationNotObserved(operation));
    }
    Ok(HostOpAvailabilityV1::NativeTested)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn imported_catalog_partition_is_exact_and_closed() {
        let all = HostOpV1::ALL.into_iter().collect::<BTreeSet<_>>();
        let native = native_tested_lanes().into_iter().collect::<BTreeSet<_>>();
        let expected_native = ken_host::NATIVE_TESTED_TARGETS_V1
            .into_iter()
            .collect::<BTreeSet<_>>();
        let unavailable = deferred_named_lanes().into_iter().collect::<BTreeSet<_>>();

        assert_eq!(native, expected_native);
        assert_eq!(native.len(), ken_host::NATIVE_TESTED_TARGETS_V1.len());
        assert_eq!(
            native.union(&unavailable).copied().collect::<BTreeSet<_>>(),
            all
        );
        assert!(native.is_disjoint(&unavailable));
        // Transition sentinel: ResolveName remains deferred until native parity.
        assert_eq!(
            unavailable,
            [
                HostOpV1::ResolveName,
                HostOpV1::ReadinessOpen,
                HostOpV1::ReadinessRegister,
                HostOpV1::ReadinessDeregister,
                HostOpV1::ReadinessWait,
                HostOpV1::ReadinessRearm,
                HostOpV1::EventCounterOpen,
                HostOpV1::EventCounterAdd,
                HostOpV1::EventCounterTake,
                HostOpV1::MonotonicTimerOpen,
                HostOpV1::MonotonicTimerArm,
                HostOpV1::MonotonicTimerDisarm,
                HostOpV1::MonotonicTimerTake,
                HostOpV1::SignalClaimOpen,
                HostOpV1::SignalClaimTake,
                HostOpV1::BufferThaw,
                HostOpV1::NetAcceptNonblocking,
                HostOpV1::NetReceiveNonblocking,
                HostOpV1::NetSendNonblocking,
                HostOpV1::NetDatagramSendToNonblocking,
                HostOpV1::NetDatagramReceiveFromNonblocking,
            ]
            .into_iter()
            .collect::<BTreeSet<_>>()
        );
        assert!(unavailable.into_iter().all(|operation| {
            operation.availability() == HostOpAvailabilityV1::RepresentedUnavailable
                && !native.contains(&operation)
        }));
    }

    #[test]
    fn confirmation_requires_real_artifact_equality_and_observed_operation() {
        let operation = HostOpV1::ConsoleFlush;
        let evidence =
            |exact_artifact_executed,
             canonical_observation_equal,
             operation_observed_in_both_lanes| NativeTestedEvidence {
                exact_artifact_executed,
                canonical_observation_equal,
                operation_observed_in_both_lanes,
            };
        assert_eq!(
            confirm_native_tested_transition(operation, evidence(false, true, true)),
            Err(StatusTransitionError::MissingExactArtifactEvidence(
                operation
            ))
        );
        assert_eq!(
            confirm_native_tested_transition(operation, evidence(true, false, true)),
            Err(StatusTransitionError::ExternalObservationMismatch(
                operation
            ))
        );
        assert_eq!(
            confirm_native_tested_transition(operation, evidence(true, true, false)),
            Err(StatusTransitionError::OperationNotObserved(operation))
        );
        assert_eq!(
            confirm_native_tested_transition(operation, evidence(true, true, true)),
            Ok(HostOpAvailabilityV1::NativeTested)
        );
    }
}
