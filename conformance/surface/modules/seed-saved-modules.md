# Saved modules preserve source behavior

Format: `../../README.md`.
Spec: `33 §3.2.2` at exact tip
`59cf7fea7c14fa4675cf2d76714e617379db797e`; kernel admission is `18 §4`.
Architect ruling: `evt_55rtzva9cz43q`.

These are black-box expectations for `ken check`, `ken run`, and
`ken native-build`; no official conformance runner result is claimed. The
cases are authored contract expectations, not reports of execution. The cache
encoding, saved-file names, cache-hit count, retention period, and timing are
not observable contract: saved units may be absent or deleted at any time.
Where the spec requires source-equivalent behavior, compare each command with
the same command run using `KEN_MODULE_CACHE=off`; no case requires a cache
hit.

## Source-equivalent checking

### surface/modules/saved-check-answer-matches-source

- promise class: durable invariant.
- spec: `33 §3.2.2`.
- given: create one valid `program.ken` that imports `Near`, and `Near.ken`
  that imports `Far`. Include an imported axiom and a program proof that stays
  open. Capture exit status, stdout, and stderr from `ken check` with
  `KEN_MODULE_CACHE=off`, with an absolute user-owned cache directory, and
  from a repeated check using that directory.
- expect: all three results agree exactly. The cache setting cannot turn the
  open proof into a proved result or otherwise change the answer.
- control: the source, executable, root, and command-line file are identical;
  only the cache setting differs.
- why: a cache-enabled run is correct only when it gives the answer of a run
  that elaborates every unit from source. This case does not require that a
  saved unit remain present or that a later run use one.

## Source-equivalent execution

### surface/modules/saved-run-effects-match-source

- promise class: durable invariant.
- spec: `33 §3.2.2`; effect ordering and faults are `42 §2`.
- given: create `program.ken` importing `Near`, which imports `Far`. The
  imported units provide a value and a function body used by the program. Its
  entry writes a marker to stdout and a file before calling imported code that
  either returns normally or divides by zero, depending on the input. Compare
  each input with `KEN_MODULE_CACHE=off` and with a private absolute
  user-owned cache path; repeat the cache-configured run. After that run,
  change only a reached value in `Far.ken` and compare the cache-configured run
  with a fresh source-only run of the changed input. Finally, add a source-level
  type error to only the command-line `program.ken` and compare both cache
  settings. Capture status, stdout, stderr, and all program-visible file
  effects outside the module-cache directory.
- expect: for accepted inputs, status, stdout, stderr, and file effects agree
  with the source-only run. The normal input completes; the faulting input
  retains exactly the effects preceding the fault. After the `Far.ken` change,
  both paths reflect the changed source rather than a prior saved declaration.
  The root type error refuses under both settings before any program effect.
  Do not pin a cache hit or an exit-code value.
- control: the source-only normal input completes and writes its marker; the
  source-only fault input reaches the fault after that marker; the changed
  `Far.ken` changes the source-only result; the root type error produces no
  marker. Each comparison uses identical source and capabilities; only the
  cache setting differs.
- why: `ken run` may use saved modules, but a cache or a pre-start recheck
  cannot alter program results or duplicate, lose, or reorder its effects.

## Reached-unit identity

### surface/modules/saved-check-command-line-file-is-source

- promise class: durable invariant.
- spec: `33 §3.2.2`.
- given: after checking a valid program with a cache path configured, change
  only `program.ken` so it has a source-level type error. Run the changed file
  with the same cache path and with `KEN_MODULE_CACHE=off`.
- expect: both runs refuse the changed program with the same observable
  result. Cached imported declarations do not replace the command-line file's
  source in the current run. Do not pin diagnostic wording.
- control: the original valid command-line source accepts with both settings.
- why: the command-line file is elaborated from source in every run, even
  when imported units may be loaded from saved modules.

### surface/modules/saved-check-revalidates-source-and-file-kind

- promise class: durable invariant.
- spec: `33 §3.2.2`; literate source interpretation is `31`.
- given: use a three-unit chain: `program.ken` imports `Near`, `Near.ken`
  imports `Far`, and `Far.ken` declares `far : Int → Int`. The program checks
  when all three files are present. Run it with a private absolute cache path
  and with `KEN_MODULE_CACHE=off`. Keeping `Near.ken` and `program.ken`
  unchanged, change `Far.ken` to `pub fn far (x : Int) : Bool = True`; compare
  both runs.
  Restore the original bytes, then rename `Far.ken` to `Far.ken.md` without
  changing its bytes or adding a literate code fence; compare both runs again.
  Restore `Far.ken` and compare once more.
- expect: at each state, the cache-enabled result equals the source result.
  The original and restored `.ken` states accept. The changed-signature state
  refuses because `Near` still uses `far` as an `Int`; the unfenced `.ken.md`
  state refuses because it declares no `far`. A prior saved declaration must
  not make either changed source state accept. Do not pin diagnostic wording.
- control: each mutation changes one reached source fact while the importing
  `Near` and command-line program remain unchanged. Restoring the original
  `.ken` bytes is the positive control for the same cache setting.
- why: the changed bytes exercise source identity; the unchanged bytes with a
  changed suffix exercise the `.ken`/`.ken.md` distinction. `Far` is two
  imports away from the command-line file, so the case also observes that a
  changed imported identity reaches its importer.

### surface/modules/saved-check-reads-imports-from-current-source

- promise class: durable invariant.
- spec: `33 §3.2.2`.
- given: after checking a program whose source imports `Near`, remove or rename
  the source file for `Near` while leaving the cache directory in place. Run
  the same command with the cache setting and with `KEN_MODULE_CACHE=off`.
- expect: both runs give the same source-resolution refusal. A saved unit does
  not supply an import that the current source graph cannot resolve. Do not
  pin diagnostic wording.
- control: the same source graph with `Near.ken` present is the accepted
  source-check control.
- why: imports are read from source in every run, not recovered from a saved
  unit.

## Current program admission

### surface/modules/saved-check-rechecks-importer-admission

- promise class: durable invariant.
- spec: `33 §3.2.2`; admission is `33 §5.5.1`.
- availability: red until N4 Lane B, like the admission cases in
  `seed-modules.md`.
- given: use the `P` provider and `Render PItem` instance from
  `seed-modules.md` case `two-explicit-admits-resolve-ambient-with-provenance`.
  Put an ordinary unit `Near` between the program root and the instance use:
  `Near` imports the names it needs from `P` and has a declaration whose
  checked body dispatches `Render PItem`; the program imports `Near` and
  starts with `admits P`. Run `ken check` with `KEN_MODULE_CACHE=off`, then
  with a private cache path and again with that path. Leave `Near` and the
  cache unchanged; remove only `P` from the program's `admits` line and repeat
  both settings. Restore `admits P` and check once more.
- expect: the original and restored program accept under both settings. With
  `P` removed, both source-only and cache-configured checks refuse with
  `UnadmittedInstance` naming `P` and the selected instance. No cache-specific
  diagnostic appears. Do not require a cache hit or retained file.
- control: restoring only `admits P` accepts with the same source graph and
  cached unit. The source-only refusal is the comparator for the cache path.
- why: the importing program's current admission set is not in a saved unit's
  identity; each instance use that unit records must be checked again at the
  current program boundary.

## Cache controls

### surface/modules/saved-check-cache-setting-and-resolution-report

- promise class: normative compatibility vector.
- spec: `33 §3.2.2`; `70 §1.2` and `70 §1.4`.
- given: run a valid program through both `ken check` and `ken run` with
  `KEN_MODULE_CACHE=off` and a private absolute user-owned cache path. Also try
  an empty value, `on`, and a relative path for both commands. With the
  variable unset, use a controlled `XDG_CACHE_HOME`, then a controlled `HOME`
  with `XDG_CACHE_HOME` unset. Run `off` with the controlled default-cache tree
  pre-existing and record its contents before and after. Finally, use the
  changed `Far.ken` signature from the preceding case with `KEN_MODULE_CACHE`
  set to `off` and an absolute cache path, each with a fresh resolution-report
  destination.
- expect: for both commands, `off` and the absolute path give the source result;
  an `off` run creates or changes no file in the controlled default-cache tree.
  Each other explicit value is refused with `cli.check_module_cache`; an
  invalid `ken run` setting starts no program effect. If a saved unit is
  retained, the default locations are `XDG_CACHE_HOME/ken/modules` or
  `HOME/.cache/ken/modules`, respectively; no file count or retention is
  required. The two `ken check` report runs for changed `Far.ken` have the same
  stdout, stderr, and exit status. Neither leaves a report file after the
  controlled type refusal.
- control: the source-only program succeeds under both commands; the `ken run`
  positive control is the normal input in `saved-run-effects-match-source`.
  The report arm uses the same changed source in both cache settings.
- why: only `off` or an absolute path is accepted, and neither a cache
  setting nor saved declarations may change a command's source result or report.

### surface/modules/saved-resolution-report-matches-source

- promise class: durable invariant.
- spec: `33 §3.2.2`; report behavior is `70 §1.4`.
- given: create `Far` with a value and public data constructor, and `Near`
  that imports them. The valid root imports both `Near` and `Far` and uses an
  imported declaration and constructor. Its entry has no filesystem
  authority and cannot write the report destination. Run it with both
  `ken check` and `ken run`, placing
  `--resolution-report=<new-path>` immediately after each subcommand. For each
  route, compare `KEN_MODULE_CACHE=off` with a private absolute user-owned
  cache path and repeat the cache-configured invocation. Use identical source,
  executable, and root with a fresh report destination per invocation. Capture
  stdout, stderr, status, and report bytes.
- expect: for each route, the cache-configured output, status, and complete
  report bytes match the source-only invocation; the program's effects also
  match for `ken run`. Each source-only report is present and complete, with
  an imported reference from the fixture. Do not restate the report schema,
  field spellings, or ordering pinned by `seed-modules.md`; do not require a
  cache hit.
- control: the source-only `ken check` and `ken run` each succeed and produce
  a complete report. The imported reference is the positive control that the
  report was not silently omitted.
- why: `33 §3.2.2` requires a resolution report to remain source-equivalent
  even when the route's checked environment contains saved declarations.

### surface/modules/saved-check-unusable-cache-is-no-cache

- promise class: durable invariant.
- spec: `33 §3.2.2`.
- given: compare both `ken check` and `ken run` with `KEN_MODULE_CACHE=off`
  to the same commands naming an absolute path that is a regular file and an
  initially empty, user-owned directory writable by other users. Record the
  latter directory tree before and after; capture `ken run` effects.
- expect: each check gives the source result, and each run gives the source
  result and effects, without a cache-related failure. The unsafe directory
  stays empty. A private, usable directory is the control; no cache-hit or
  retention count is pinned.
- control: all runs use identical source and executable inputs; only the
  cache path's usability differs.
- why: unavailable or untrusted cache storage is equivalent to having no
  saved units, not a new program result or a reason to trust shared files.

## Native-build source equivalence

### surface/modules/saved-native-build-artifacts-match-source

- promise class: durable invariant.
- spec: `33 §3.2.2`; report behavior is `70 §1.4`.
- given: Create a valid `program.ken` that imports `Near`, which imports
  `Far`, and whose entry calls an imported declaration. Use the same
  `ken` executable, source, working directory, resource profile,
  output-directory path, and report path. Invoke `ken native-build` with
  `--resolution-report=<path>` immediately after the subcommand, first
  with `KEN_MODULE_CACHE=off`, then with a private absolute user-owned
  cache path twice. Before each invocation, remove and recreate the
  output directory and remove the report. Snapshot every relative path
  and its bytes.
- expect: All invocations accept. Each output directory is nonempty and
  its relative file set and bytes match the source-only run. Each
  invocation's stdout, stderr, status, and report bytes also match.
  Do not require that either configured run hit a saved unit.
- control: The source-only run writes a nonempty output directory and a
  complete report. Keep all command inputs fixed; only the cache setting
  differs.
- why: A native build may use saved imported units, but its artifacts and
  command answer remain source-equivalent.

### surface/modules/saved-library-build-artifacts-match-source

- promise class: durable invariant.
- spec: `33 §3.2.2`; library-build arguments are `49 §6`.
- given: Create a valid library root that imports `Near`, which imports
  `Far`. Using the same executable, source tree, working directory,
  explicit resource profile, and output-directory path, build it with
  `ken native-build` and `--library <name>` in the position of §49 §6,
  first with `KEN_MODULE_CACHE=off`, then with a private absolute
  user-owned cache path twice. Remove and recreate the output directory
  between invocations. Snapshot the full relative file set and bytes.
- expect: Every invocation accepts and writes a nonempty library output.
  The relative file set and bytes, stdout, stderr, and status match the
  source-only build. Do not require that a configured run hit a saved
  unit.
- control: The source-only library build produces the output used as the
  comparator. All inputs and output paths remain fixed; only the cache
  setting differs.
- why: A library's files go to other users, so cache configuration cannot
  change the files it publishes.

## Native builds with imported libraries

### surface/modules/native-build-with-library-keeps-shared-module-complete

- promise class: discriminating.
- spec: `33 §3.2.2`; library comparison is `49 §6`.
- given: Build a valid, pinned library `L` from a source version of file
  module `Shared` whose public declaration `used` is reached by an export
  of `L`. The program source also imports `Shared` and uses an export of
  `L`, but its own dependency closure does not use `Shared.used`. Supply
  the fixed library and request pin with `--import-library`. Run the native
  build with
  `KEN_MODULE_CACHE=off` and with a private absolute cache path. Repeat
  the pair after changing only the body of `Shared.used` in the program's
  source, preserving its type, name, and module path while leaving `L`
  fixed. Keep the resource profile and other inputs fixed.
- expect: With the matching `Shared` source, both builds accept and
  produce identical output files. With the changed body, both builds
  refuse with identical status, stdout, and stderr; do not pin diagnostic
  wording.
- control: The matching source version is the positive control for the
  changed-declaration refusal. Keep the library and every other source
  declaration fixed; only `Shared.used`'s body changes.
- why: If the native build leaves out a shared declaration used by `L`,
  it can miss a library/source disagreement that a build from source
  must refuse.

## Evidence boundary

The expected outcomes follow `/spec` and the first-party Architect ruling.
No reference implementation or `local/refs/` material was consulted. These
cases do not specify cache file format, which executable bytes are hashed,
or whether a cache hit occurs; they pin externally observable output,
report, and refusal behavior. The spec exposes no cache-read witness, so a
result-equivalent cache read cannot be distinguished from a miss by this
black-box suite. The `--library` row checks observable output, not the
internal source-elaboration route.
