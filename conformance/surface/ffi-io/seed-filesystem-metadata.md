# FIFO metadata conformance — RT-FS-METADATA-WITHOUT-READ-OPEN

Format: `../../README.md`.
Spec: `spec/30-surface/38-ffi-io.md` §1.12.

## surface/ffi-io/filesystem-metadata-fifo-kind

- promise class: durable invariant.
- spec: §1.12.
- given: Place a FIFO with mode `000` under an `FS AFull` root. No process
  opens it for reading or writing. In separate observations, call
  `file_metadata` on the path and call `resourceMetadata` inside a
  `withResource` bracket opened in `ResourceOpenMode.ResourceMetadata` mode.
  Bound each observation by a finite deadline.
- expect: Both operations complete before their bounds with a successful
  `FileMetadata` result whose `kind` is exactly `FileKind.KOther`. No other
  metadata field is constrained.
- why: This pins the FIFO-to-`KOther` mapping through both metadata entry
  points without relying on FIFO reader or writer state.

The expected kind follows the explicit `STATX_TYPE` mapping in §1.12.

## Provenance and evidence boundary

The expectation is grounded in §1.12 and first principles. No reference
implementations were consulted; there was no reference contact. This is an
authored structured expectation. No test, build, or official conformance-runner
execution is claimed.
