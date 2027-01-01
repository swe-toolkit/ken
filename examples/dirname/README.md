# Print a path without its last component

```sh
ken run examples/dirname/dirname.ken -- [-z] NAME...
```

`dirname` prints each `NAME` without its last component, as GNU `dirname`
does with `LC_ALL=C`. It works on the operand's bytes and never reads the
filesystem, so a `NAME` need not exist. The result is `dir_name` from
`Capability.Filesystem.Path.Name`: trailing slashes are discarded, then the
last component and the whole slash run before it are removed. The prefix
that remains is printed byte for byte, so `//usr/lib` prints `//usr` and
`a///b//c///` prints `a///b`. A name with no slash before it prints `.`, a
name attached only to leading slashes prints `/`, an empty operand prints
`.`, and an operand made only of slashes prints `/`. `.` and `..` are
ordinary components, so `x/..` prints `x`.

The output is fixed by the package's laws. `name_bare` gives `.` for a name
with no slash before it, `name_root` gives `/` for a name attached to the
leading slashes, and `name_split` gives the exact prefix before the slash
run that precedes the last component. `trailing_slash_inert` says a
trailing slash does not change the result, so the three laws cover every
operand that holds a byte other than slash. The empty and all-slash
operands are fixed by the definition instead. The package's fifth law,
`suffix_strip`, is about `basename`'s suffix and is not used here.

Each result is followed by LF, or by NUL under `-z`, and all the results are
written to stdout at once, after the invocation has been checked. Every
operand is printed, in order.

As with GNU `dirname`, `-z` may come before, between or after the operands,
and `--` ends the options, so `dirname a -z` prints `.` and NUL, and
`dirname -- -z` prints `.` and LF. `-zz` is accepted. A lone dash and an
empty argument are operands.

- **0:** Every result was printed.
- **2:** Invalid invocation: no operand, or an unknown option. Stderr names
  the problem. For an invocation GNU also rejects, the line is GNU's first
  error line, for example `dirname: missing operand`. A long option is
  refused with this tool's own line,
  `dirname: unrecognized option '--zero'`, in the form GNU uses for a long
  option it does not know; GNU accepts `--zero` and the other long
  spellings below.
- **3:** A console write failed.

The entrypoint declares `program capabilities FS ReadOnly`, as the other
examples do, but `main` visits only `Console` and never uses the capability.
`RootExecution Allow` lets root run it. The tool runs on the interpreter and
makes no native parity claim.

**Divergences from GNU `dirname`.**

- GNU exits 1 for a missing operand and an unknown option. This tool exits
  2, as `tac` does.
- GNU follows its error line with a line pointing to `--help`. This tool
  prints only the error line.
- `--help`, `--version` and the long spelling `--zero` are not supported.
  An argument that starts with `--` and has more after it is refused as an
  unrecognized option.
