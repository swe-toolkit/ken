# `ken native-build`

> **Availability:** current. **Authority:** derived reference.

## Forms

Build a program without a compiled-library import:

```text
ken native-build <file> <output-dir> <resource-profile.json>
```

Build a program with zero or more compiled-library imports:

```text
ken native-build [--import-library <companion> <companion_hash>]... <file> <output-dir> <resource-profile.json>
```

Build a static library, optionally using earlier libraries:

```text
ken native-build [--import-library <companion> <companion_hash>]... --library <export>... <file> <output-dir>
```

Each `--import-library` takes one companion path and its 64-digit hash.
Pairs precede the source file or `--library`. For a program build, the
profile path is required and follows the output directory. For a library
build, list one or more public export names after `--library`. There is no
resource profile. A library archive does not bundle the archives it imports.
Supply dependencies explicitly to the final program build. See
[§1](../../../spec/40-runtime/49-library-artifact-contract.md#1-boundary).

## Resource profile

The profile is a JSON object with exactly these required top-level fields:
`runtime`, `call_events`, `invocation`, and `persistent`. Each resource region
has `nodes`, `words`, `data_bytes`, and `native_int_limbs`. `runtime` has
`invocation_epochs`; `call_events` has `event_generations` and
`live_pending_slots`. Each field is a nonnegative integer.

The optional `stack` field is an object containing exactly `bytes`. Its value
must be an integer from 65,536 through 2^46. When omitted, the program uses
the default stack size of 1 GiB. No other top-level profile fields are
accepted. The profile reader is implemented in
[`main.rs`](../../../crates/ken-cli/src/main.rs).

## Runtime support

`KEN_RUNTIME_SUPPORT_STATICLIB` may name the static runtime-support archive
explicitly. If set, it must name a file. If unset, the linker searches the
Cargo target directories beside the running compiler for a runtime-support
archive. If neither route finds an archive, the build fails. The executable
produced by a successful program build is the path printed on stdout.

## Output and status

A library build prints the archive path, companion path, each saved-export
path, and a `companion_hash` value, in that order. Keep the hash with the
companion and provide it when importing that library. A program build prints
the executable path. Observe the program's exit status by running that
executable.

For a complete build-and-use procedure, see
[Build and use a library](../../how-to/build-and-use-a-library.md). For the
library format and admission boundary, see the
[§49](../../../spec/40-runtime/49-library-artifact-contract.md).
