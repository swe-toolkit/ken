---
id: DOC-COMPILED-LIBRARIES-AND-NATIVE-BUILD
title: "The product documentation says nothing about compiled libraries or saved checks, and its native-build command no longer works. Document building and importing a library, the resource profile with its stack line, and saved modules"
status: active
owner: doc
size: S
tier: T2
gate: librarian
depends_on: [RT-NATIVE-BUILD-LOADS-SAVED-MODULES, LANG-NATIVE-LIBRARY-EFFECTFUL-EXPORTS]
blocks: []
github: null
origin: "Operator 2026-12-31: \"yes, do the hidden-effects fault next, and write the documentation.\" Steward-framed the same day. L1."
---

# Compiled libraries in the documentation

## Objective

A reader who has a Ken module can build it as a library, build a program with it, and
know what the library saves them, from `library/` alone.

## Fixed inputs

- **The command today,** from `print_help` in `crates/ken-cli/src/main.rs`:

```text
native-build <file> <output-dir> <resource-profile.json>
  --import-library <companion> <companion_hash>, before <file>, for each library
native-build --library <export>... <file> <output-dir>
```

- **Outdated:** `library/reference/toolchain/native-build.md` and
  `library/how-to/build-a-native-artifact.md` give no resource profile, so their
  commands fail. `help.md` quotes an old help text.
- **The contract** is `spec/40-runtime/49`: §1 what a library is, §2 what an importer
  checks, §4.1 which exports are linked and which each program compiles.
- **Saved modules:** the head of `crates/ken-cli/src/module_folder.rs`
  (`KEN_MODULE_CACHE`: a folder or `off`; who may write to it).
- **The profile** and its optional line `"stack": {"bytes": N}`: the reader is in
  `crates/ken-cli/src/`; the default is 1 GiB of address space.
- **A compiler to run the commands with:** `/workspaces/ken/tmp/unread/cb/ken`, with
  `KEN_RUNTIME_SUPPORT_STATICLIB=/workspaces/ken/tmp/unread/cb/s.a`; an example
  profile is `/workspaces/ken/tmp/answers/h1.json`. A working library with a program:
  `/workspaces/ken/tmp/stw-between.Cxqa/go.py`. Don't build the compiler for this.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

1. **A how-to,** `library/how-to/build-and-use-a-library.md`: one small module, the
   library build, the program that imports it, the run.
2. **The reference page of `native-build`** with all three forms, the profile, the
   `stack` line and `KEN_RUNTIME_SUPPORT_STATICLIB`; `help.md` and the older how-to
   corrected; saved modules in `check.md` and `run.md`.
3. **What a library saves, said plainly:** functions of fixed plain types are linked.
   Generic functions, functions with effects, and functions that take or answer
   functions work, but each program compiles them again.
4. **What there is not:** shared libraries, and calls of a Ken library from C.

## Acceptance

- **AC-1.** Every command on these pages was run as written, and its output is quoted
  from that run.
- **AC-2.** The Librarian checks each claim against the spec section or the source
  line, and repeats the how-to from the page alone.
- **AC-3.** No text says "proved" of the archive: linking checks no theorem
  (49 §1).
- **AC-4.** The manifest and the checks of `library/` pass, as for any new page.

## Stop

- A command fails that this frame says works. Report it with its output.

## Not in scope

- The other pages of `library/` that need an update, and new attestation rows.
- `LANG-NATIVE-LIBRARY-FUNCTION-COMPUTES-BETWEEN-ITS-ARGUMENTS` is being repaired:
  give no example that hands a library function only some of its arguments.

Checks: 4 fired: the three forms were read in `print_help` and used in `go.py`.
3 fired: `--library`, `--import-library` and `KEN_MODULE_CACHE` appear on no page of
`library/`.
