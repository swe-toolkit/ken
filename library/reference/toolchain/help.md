# `ken help`

> **Availability:** partial. **Authority:** derived reference.

## Accepted forms

```text
ken help
ken --help
ken -h
```

All three forms print usage and exit 0. The current help lists `run`,
`check`, `native-build`, `fmt`, `repl`, `version`, and `help`. The native
build entries are:

```text
native-build <file> <output-dir> <resource-profile.json>
  --import-library <companion> <companion_hash>, before <file>, for each
native-build --library <export>... <file> <output-dir>
```

The first form also accepts leading `--import-library` pairs. The resource
profile is required for a program build, including when the default stack
size is used. See the [`native-build` reference](native-build.md) for the
profile fields and output files.

**Why partial:** help text documents `fmt [--check]` but omits accepted
global option spellings `--version`, `-V`, `--help`, and `-h`. Those aliases
are documented in this reference, and the help omission is a toolchain
finding rather than a feature this page can repair.
