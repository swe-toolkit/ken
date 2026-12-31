# Effective-root startup admission

These cases pin `spec/30-surface/32-grammar.md` §1,
`spec/30-surface/33-declarations.md` §3.2.1, and
`spec/30-surface/38-ffi-io.md` §1.10.1. They describe behavior; none claims
that these Markdown cases were executed by the conformance runner.

## surface/ffi-io/root-execution-header-marker-is-final-only

- promise class: normative compatibility vector.
- spec: `spec/30-surface/32-grammar.md` §1.
- given: Parse these `program` headers:
  - `program capabilities FS FullAccess`
  - `program capabilities FS FullAccess, RootExecution Allow`
  - `program capabilities FS FullAccess, RootExecution Deny`
  - `program capabilities RootExecution Allow, FS FullAccess`
  - `program capabilities RootExecution Allow`
  - `program capabilities FS FullAccess, RootExecution Allow, RootExecution Allow`
- expect: the first header is accepted without root allowance; the second is
  accepted with allowance. The third is a syntax error whose diagnostic
  expects `Allow` after `RootExecution`. The fourth and fifth reject with
  `E0007` for the first-position unknown capability family. The sixth rejects
  as a syntax error; the spec does not lock its diagnostic payload.
- existing-test evidence: `only_an_fs_declaration_asks_to_follow_links` in
  `i4d_boundary_header_parser.rs` parses the exact first form but does not
  assert its allowance bit.
  `boundary_keywords_are_reserved_and_four_program_shapes_are_independent`
  checks the omitted-marker bit with `FS ReadOnly`. The same parser file's
  `root_execution_marker_is_checked_header_metadata` parses the exact second
  and third forms, but checks only the `expected 'Allow'` diagnostic
  substring. No existing test found for the fourth, fifth, or sixth forms.
- why: the marker is a final program-header marker, not a capability family;
  its position and constructor are load-bearing grammar boundaries.

## surface/ffi-io/root-execution-admission-truth-table

- promise class: durable invariant.
- spec: `spec/30-surface/38-ffi-io.md` §1.10.1.
- given: Keep one checked program and its fixture fixed. Its `main` performs a
  single read of a known file under its separately declared `FS FullAccess`
  authority, returns success only when the bytes match, and writes no output
  or files. Run it through interpreter and native startup with each pair:
  effective UID zero / marker omitted; effective UID zero / marker present;
  effective UID nonzero / marker omitted; effective UID nonzero / marker
  present. Supply the UID only through a harness-controlled host-observer seam,
  not program input.
- expect: at UID zero without the marker, both lanes stop before `main` with
  `TerminalErrorV1::RootExecutionDenied`, exit status 1, empty stdout, empty
  stderr, empty effect trace, empty filesystem delta, and the fixture
  unchanged. In each other pair, both lanes admit the same
  program, return status 0 with no terminal error, empty stdout and stderr,
  and the fixture remains unchanged. Each admitted run has the read effect;
  only denied runs have no effects. No lane treats the marker as an effect or
  as a substitute for the declared FS authority.
- existing-test evidence:
  `root_admission_precedes_host_leaves_and_marker_flips_the_same_program`
  in `ken-cli/src/lib.rs` exercises the interpreter's UID-zero pair, including
  the denial observation and empty file delta.
  `non_root_proceeds_and_process_input_cannot_forge_the_marker` in the same
  file exercises non-root without the marker and checks one attempted
  argument/environment override while root without the marker remains denied.
  `pre_program_root_denial_reports_h_code_and_status_one` checks a runner
  diagnostic, not program stderr in the canonical observation.
  `full_native_init_uses_only_the_scripted_observer_seam` in
  `ken-host/src/abi_v1.rs` exercises native
  startup denial and allowance before a context is returned, but not a whole
  program's output, file state, or read effect. No existing test found for the
  full four-pair, interpreter/native corpus case described here.
- why: euid zero is the only denied cell; nonzero passes either marker value.
  The shared input makes each boundary flip observable. Read-only work shows
  admission without weakening the no-file-change assertion.

## surface/ffi-io/root-execution-marker-does-not-add-authority

- promise class: durable invariant.
- spec: `spec/30-surface/33-declarations.md` §3.2.1;
  `spec/30-surface/38-ffi-io.md` §1.10.1.
- given: Compare the same checked program with and without the marker, keeping
  the `ProgramCaps` type and all capability declarations fixed. Include a
  program with `FS ReadOnly "./scope"` that attempts to read `../outside`.
  Separately invoke a program without the marker as effective UID
  zero while supplying an argument `--allow-root` and environment entry
  `KEN_ALLOW_ROOT_EXECUTION=1`.
- expect: with the marker, the outside-root read still returns the specified
  `ScopeEscape` refusal; the marker does not widen the filesystem grant. The
  argument and environment entry do not permit the root run;
  it is denied with `RootExecutionDenied` before an effect. These are examples
  of external inputs, not a claim that the two spellings enumerate every
  possible argument or environment name.
- existing-test evidence:
  `checked_admission_projects_root_marker_without_changing_program_caps`
  in `ken-cli/src/lib.rs` compares the checked `ProgramCaps` types.
  `non_root_proceeds_and_process_input_cannot_forge_the_marker` checks the
  stated argument/environment pair and denied root outcome. No
  existing test found for the marker-present, undeclared-FS operation.
- why: declaration metadata permits continuing after admission; it does not
  grant authority or provide an external opt-in path.

Evidence note: test names above were checked in the exact base tree
`479ce4ff1cf655bbc9ae9acabf6793e080c7519a`; they are evidence of existing
test coverage, not claims that this CV session reran them. No tests or builds
were run. No external references were consulted.
