# `ken run`

> **Availability:** current. **Authority:** derived reference.

## Synopsis

```text
ken run <file> [-- <program-arguments...>]
```

`run` elaborates an executable Ken source, drives its Console IO, writes the
program's output to the process streams, and returns the program's exit status.

## Saved modules

On Linux, `run` can reuse checked module results saved by the same compiler
executable. `KEN_MODULE_CACHE` sets the cache folder to an absolute path, or
to `off` to disable it. When unset, Ken uses `ken/modules` under
`XDG_CACHE_HOME`, or `$HOME/.cache/ken/modules` if `XDG_CACHE_HOME` is
unset. The cache is an optimization; the compiler checks saved module data
before using it. The cache has a separate directory for each compiler
executable and stores modules by module key. Its total size is capped at
1 GiB, with older compiler directories removed first when trimming is needed.
A cache folder or file that fails the ownership and permission checks is
ignored.

## Inputs and output

- `<file>` is a Ken source or literate `.ken.md` source with one admitted
  `main` entrypoint.
- Arguments after `--` become program arguments rather than CLI arguments.
- Successful program output is written directly to stdout and stderr.

## Observed statuses

```console
$ target/debug/ken run library/guide/decomposition-abstraction.ken.md
decomposition guide ok
```

This exits 0. A probe program returning `Failure 37` prints nothing and makes
`ken run` exit 37, establishing program-status propagation. A source without a
`main` exits 1:

```console
$ target/debug/ken run catalog/packages/Core/Logic/Transport.ken.md
ken run: missing entrypoint 'main' in 'catalog/packages/Core/Logic/Transport.ken.md'
```

For the executable-file procedure and remedy, see
[Run a Ken program](../../how-to/run-a-program.md).
