# Build and use a library

> **Availability:** current. **Authority:** how-to.

A Ken static library separates a reusable function's compiled code from the
checked declarations a program uses to admit it. The provider's source is not
needed when building the consumer. This is Ken-to-Ken static linkage for the
bound Linux target, not a shared library or a C interface
([§1](../../spec/40-runtime/49-library-artifact-contract.md#1-boundary)).

## Build the library

A library source exposes selected declarations with `pub`. Select each
export by name after `--library`, then give the source and output directory.
This small module exports `whole`, which computes three times its first
argument plus its second:

```ken
pub fn whole (a : Int) (b : Int) : Int = add_int (mul_int a 3) b
```

Save it as `L.ken`, then build the library:

```console
$ ken native-build --library whole L.ken build/library
build/library/libL.a
build/library/L.kenlib
build/library/L.whole.kenexport
companion_hash 2a3bd09b484ecb452feb782ec000ce9877cd6ba8996eb63b2ad0f805ebde3d60
```

The archive contains native code for eligible fixed-type functions. The
`.kenlib` companion describes the checked exports and binds the archive and
saved-export files. Keep the companion hash with the library files. It is the
value the consumer supplies to pin the companion. The hash is not a signature
or proof about the archive's behavior
([§2.1](../../spec/40-runtime/49-library-artifact-contract.md#21-computed-digests)).

## Build a program with the library

Import the module and call its function in a program. For example, a program
can use `whole 4 2` as its exit status:

```ken
program capabilities FS FullAccess

import Capability.Process.Exit (host_pure)
import L (whole)

proc main (input : ProcessInput) (_c : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw (whole 4 2)))
```

Save this as `main.ken`. Create `resource-profile.json` with the required
limits and optional stack size:

```json
{
  "runtime": {"invocation_epochs": 18446744073709551615},
  "call_events": {
    "event_generations": 18446744073709551615,
    "live_pending_slots": 256
  },
  "invocation": {
    "nodes": 1572864,
    "words": 6291456,
    "data_bytes": 25165824,
    "native_int_limbs": 1572864
  },
  "persistent": {
    "nodes": 1572864,
    "words": 6291456,
    "data_bytes": 25165824,
    "native_int_limbs": 1572864
  },
  "stack": {"bytes": 8388608}
}
```

List each dependency before the program source with `--import-library`,
giving its companion and the recorded hash. The resource profile is the
final positional argument:

```console
$ ken native-build --import-library build/library/L.kenlib 2a3bd09b484ecb452feb782ec000ce9877cd6ba8996eb63b2ad0f805ebde3d60 main.ken build/program resource-profile.json
build/program/ken-starter
$ build/program/ken-starter
$ echo $?
14
```

The profile supplies runtime, call-event, invocation, and persistent resource
limits. It may also set the stack size with a `stack` object containing only
`bytes`. The accepted range is 65,536 through 2^46 bytes. Omitting `stack`
uses the runtime's 1 GiB default. The resource profile must be present even
when no custom stack size is needed. The program build links the supplied
libraries with the program and runtime support
([§1](../../spec/40-runtime/49-library-artifact-contract.md#1-boundary)).

A library can itself use libraries. Put each `--import-library <companion>
<companion_hash>` before `--library`. The final program build must supply the
libraries in dependency order as well. A library's archive does not bundle its
dependency archives
([§1](../../spec/40-runtime/49-library-artifact-contract.md#1-boundary)).

## What the library saves

The archive links an export when its checked callable shape meets the first
table's admission rules. Those rules exclude type parameters and proof
arguments, and require admitted argument and result types. In particular, a
function-valued argument or result is not admitted. An eligible value that
does not meet those rules is placed in the second table. A consuming program
compiles a used non-type export from its re-admitted checked body, and no
value crosses a call to that export
([§4.1](../../spec/40-runtime/49-library-artifact-contract.md#41-admitted-types)).

An effect row is checked separately against effects reached by the export's
body. The presence of a stated row does not by itself change the callable
shape or add host dispatch to the archive ABI. If the body reaches an effect,
the row must state it
([§4.1](../../spec/40-runtime/49-library-artifact-contract.md#41-admitted-types)).

The consumer checks the companion, saved exports, and archive before linking.
Linking does not check a theorem and does not establish that native code
matches its checked definition
([§1](../../spec/40-runtime/49-library-artifact-contract.md#1-boundary)).

For the complete command forms, see
[`native-build`](../reference/toolchain/native-build.md).
