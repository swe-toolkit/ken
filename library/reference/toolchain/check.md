# `ken check`

> **Availability:** current. **Authority:** derived reference.

## Synopsis

```text
ken check <file>
```

`check` elaborates a Ken source and verifies its literate fences without
driving IO.

## Saved modules

On Linux, `check` can reuse checked module results saved by the same
compiler executable. `KEN_MODULE_CACHE` sets the cache folder to an absolute
path, or to `off` to disable it. When unset, Ken uses `ken/modules` under
`XDG_CACHE_HOME`, or `$HOME/.cache/ken/modules` if `XDG_CACHE_HOME` is
unset. The cache is an optimization; the compiler checks saved module data
before using it. The cache has a separate directory for each compiler
executable and stores modules by module key. Its total size is capped at
1 GiB, with older compiler directories removed first when trimming is needed.
A cache folder or file that fails the ownership and permission checks is
ignored.

## Output and status

A successful check exits 0 with no output:

```console
$ target/debug/ken check library/guide/decomposition-abstraction.ken.md
```

A path that cannot be read exits 1 and names the path:

```console
$ target/debug/ken check target/doc-w4-toolchain/does-not-exist.ken
ken check: cannot read 'target/doc-w4-toolchain/does-not-exist.ken': No such file or directory (os error 2)
```

For the checking procedure and remedy, see
[Check a Ken source file](../../how-to/check-a-source.md).
