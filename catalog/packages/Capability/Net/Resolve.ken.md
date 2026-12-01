# Capability.Net.Resolve

This checked surface holds the injected name resolver. A program turns a host
name into socket addresses only through a resolver its manifest declares, and
the declaration names where the answers come from. Clients import
`SocketAddress` and its smart constructors from `Capability.Net.Stream`; this
package re-exports nothing.

## Definition

```ken
export resolve_name
```

The checked prelude identity this package publishes has this shape:

```text
proc resolve_name (a : Auth) (cap : Cap a) (name : Bytes) (port : UInt16)
  : HostIO a (Result ResourceError (List SocketAddress)) visits [Resolve]
```

## Using it

The resolver is a grant on the program's `Cap`, declared in the program
header with its trust source. `Table` is the only source:

```text
program capabilities FS APartial, Net Loopback, Resolve Table "./hosts.table"
```

The path takes the FS-root forms: absolute, `./` or `~/`. `Resolve` needs no
`Net` class and no particular FS authority, because the runner reads the
table and the program never does. A program whose row performs `Resolve`
without declaring it is refused at admission, before `main`. Resolution
carries its own row label, so a function that resolves shows
`visits [Resolve]` apart from the socket operations in `[Net]`.

The runner reads the table once, when it mints the capability, and fixes its
contents or its load failure for the run. Later changes to the file are not
seen. Pointing the table at a host's hosts file gives a snapshot of that file,
not a system resolver.

The table is at most 65536 bytes, split into lines on LF. A `#` starts a
comment that runs to the end of its line, fields are separated by spaces or
tabs, and a line with no fields is skipped. Every other line is an IPv4
dotted quad with no leading zeros, or an IPv6 address in RFC 4291 text form
without a zone or prefix, followed by one or more names. A name is 1 to 253
ASCII letters, digits, `.`, `-` and `_`. Any other line fails the whole
table.

Names compare ASCII case-insensitively, with no other normalisation. The
answer lists, in file order, the address of every line that carries the
name, once per line, each with the requested port. No answer is a Unix
address. These are checked in order:

1. A revoked originating grant is `ResourceHostIO IOError.Revoked`.
2. A capability without a resolver grant is
   `ResourceHostIO IOError.CapabilityDenied`.
3. A name outside the name rule is `ResourceHostIO IOError.InvalidInput`.
4. A table that failed to load gives its fixed failure: the read's I/O
   identity, such as `NotFound` for a missing file, or `InvalidInput` for a
   malformed or oversized file.
5. A name the table does not carry is `ResourceHostIO IOError.NotFound`.
6. Otherwise the result is the non-empty list.

Resolution creates no socket and makes no network request. The answers are
ordinary `SocketAddress` values, which the stream and datagram operations
admit against the program's `Net` classes as usual. In
`Capability.System.Error`, the operation is `SocketOp ResolveName` with
`SocketResource None`.

## Laws & proofs

None. Table contents and lookup are runtime behavior rather than kernel
proofs introduced by this package.

## Trust & derivation

This package adds no trusted primitive and no host facility. Its operation is
a checked prelude identity carried on the existing FSOp under the `Resolve`
row label, and the host answers it from the grant's parsed table without a
syscall. A system resolver, a host resolver library or a live name server is
not a source in this slice. The native starter loads the declared table at
grant time, and resolution uses the same table and error rules on both lanes.
