# Saved modules preserve source checking

Format: `../../README.md`.
Spec: `33 §3.2.2`; kernel admission is `18 §4`.

These are black-box expectations for `ken check`; no official conformance
runner result is claimed. The cases are authored contract expectations, not
reports of execution. The cache encoding, saved-file
names, cache-hit count, retention period, and timing are not observable
contract: saved units may be absent or deleted at any time. Each case compares
the result with source checking and does not require a cache hit.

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

## Cache controls

### surface/modules/saved-check-cache-setting-and-resolution-report

- promise class: normative compatibility vector.
- spec: `33 §3.2.2`; `spec/50-stdlib/70-diagnostic-codes.md`.
- given: run a valid source check with `KEN_MODULE_CACHE=off` and with an
  absolute cache path. Also try an empty value, `on`, and a relative path.
  With the variable unset, use a controlled `XDG_CACHE_HOME`, then a
  controlled `HOME` with `XDG_CACHE_HOME` unset. Run `off` with the controlled
  default-cache tree pre-existing and record its contents before and after.
  Finally, use the changed `Far.ken` signature from the preceding case with an
  absolute cache path and a new resolution-report destination.
- expect: `off` and the absolute path give the source result; an `off` run
  creates or changes no file in the controlled default-cache tree. Each other
  explicit value is refused with `cli.check_module_cache`. If a saved unit is
  retained, the default locations are `XDG_CACHE_HOME/ken/modules` or
  `HOME/.cache/ken/modules`, respectively; no file count or retention is
  required. The resolution-report run gives the same refusal as source
  checking for the changed `Far.ken`, even when a cache path is configured.
  Do not pin report field spelling here.
- control: the valid absolute path and `off` runs use identical source and
  executable inputs. The report arm uses the same source as its source-check
  control.
- why: the variable selects only `off` or an absolute path; a report is
  explicitly sourced, and the spec leaves cache contents and eviction open.

### surface/modules/saved-check-unusable-cache-is-no-cache

- promise class: durable invariant.
- spec: `33 §3.2.2`.
- given: compare a source check with `KEN_MODULE_CACHE=off` to checks naming
  an absolute path that is a regular file and an initially empty, user-owned
  directory writable by other users. Record the latter directory tree before
  and after the check.
- expect: each check gives the source result without a cache-related failure.
  The unsafe directory stays empty. A private, usable directory is the control;
  no cache-hit or retention count is pinned.
- control: all runs use identical source and executable inputs; only the
  cache path's usability differs.
- why: unavailable or untrusted cache storage is equivalent to having no
  saved units, not a new program result or a reason to trust shared files.

## Evidence boundary

The expected outcomes follow `/spec`. No reference implementation or
`local/refs/` material was consulted. These cases do not specify cache file
format, which executable bytes are hashed, or whether a cache hit occurs; they
pin the externally observable source-equivalence and refusal boundaries. The
spec exposes no cache-read witness, so an answer-equivalent cache read cannot
be distinguished from a miss by this black-box suite.
