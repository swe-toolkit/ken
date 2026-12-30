# Print the last component of a path

```sh
ken run examples/basename/basename.ken -- NAME [SUFFIX]
ken run examples/basename/basename.ken -- [-a] [-s SUFFIX] [-z] NAME...
```

`basename` prints the last component of each `NAME`, as GNU `basename` does
with `LC_ALL=C`. It works on the operand's bytes and never reads the
filesystem, so a `NAME` need not exist. The component is `base_name` from
`Capability.Filesystem.Path.Name`: trailing slashes are discarded, and the
last run of bytes other than slash is printed. `a/b/` prints `b`, `/` and
`//` print `/`, and an empty operand prints an empty line. `.` and `..` are
ordinary components, so `x/..` prints `..`.

A suffix is removed by `strip_suffix`, applied to the result of `base_name`,
so the trailing slashes are gone before the suffix is compared:
`/x/y.c/` with suffix `.c` prints `y`. The suffix is removed only if
something remains, so `.txt` with suffix `.txt` prints `.txt`, and an empty
suffix removes nothing.

The output is fixed by the package's laws. `name_bare`, `name_root` and
`name_split` give the last component of a name with no slash before it, a
name attached to the leading slashes, and a name after a parent prefix.
`trailing_slash_inert` says a trailing slash does not change it, so the
three laws cover every operand that holds a byte other than slash. The
empty and all-slash operands are fixed by the definition instead.
`suffix_strip` gives the result of removing a suffix in both of its cases.

Each result is followed by LF, or by NUL under `-z`, and all the results are
written to stdout at once, after the invocation has been checked.

- **Without `-a` or `-s`**, there is one `NAME` and an optional `SUFFIX`
  operand. A third operand is an error.
- **`-a`** makes every operand a `NAME`.
- **`-s SUFFIX`** removes `SUFFIX` from every result and implies `-a`.
- **`-z`** ends each result with NUL instead of LF.

Options come before the operands. As with GNU `basename`, the first operand
or `--` ends them, so `basename a -s .c` has three operands and is an
error. Short options can be grouped, and `s` takes the rest of the group as
its suffix if anything follows it there: `-zs .c` and `-as.c` are both
accepted. A lone dash and an empty argument are operands.

- **0:** Every result was printed.
- **2:** Invalid invocation: no operand, an extra operand, an unknown
  option, or `-s` with no suffix. Stderr names the problem. For an
  invocation GNU also rejects, the line is GNU's first error line, for
  example `basename: extra operand 'z'`. A long option is refused with this
  tool's own line, `basename: unrecognized option '--help'`, in the form
  GNU uses for a long option it does not know; GNU accepts `--help` and the
  long spellings below.
- **3:** A console write failed.

The entrypoint declares `program capabilities FS APartial`, as the other
examples do, but `main` visits only `Console` and never uses the capability.
`RootExecution Allow` lets root run it. The tool runs on the interpreter and
makes no native parity claim.

**Divergences from GNU `basename`.**

- GNU exits 1 for a missing operand, an extra operand and an unknown
  option. This tool exits 2, as `tac` does.
- GNU follows its error line with a line pointing to `--help`. This tool
  prints only the error line.
- `--help`, `--version` and the long spellings `--multiple`, `--suffix=`
  and `--zero` are not supported. An argument that starts with `--` and has
  more after it is refused as an unrecognized option.
- An operand in an error line is put between single quotes as it is. GNU
  escapes a quote or control byte in it, so the two lines differ for such
  an operand.
