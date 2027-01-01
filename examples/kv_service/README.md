# Durable versioned key-value service

From the repository root, pass an unused Unix socket path and a log path
relative to the current directory (the default filesystem root):

```sh
ken run examples/kv_service/kv_service.ken -- "$PWD/kv.sock" kv.log
```

The log is created if absent. Reuse the log path on restart; do not share
one log between concurrently running services. Choose a fresh socket path,
or remove the old socket pathname after the previous process has stopped.

The service also builds as a native program, which takes the same arguments.
The build takes some minutes; the profile beside the source states how much
storage the program may use:

```sh
mkdir kv_native
ken native-build examples/kv_service/kv_service.ken kv_native examples/kv_service/native_profile.json
kv_native/ken-starter "$PWD/kv.sock" kv.log
```

Wait for `serving`, then connect a Unix-stream client. A key is the nonempty
path after `/kv/`, compared as raw bytes (no percent decoding). Query and
fragment suffixes are not accepted. For example, `/kv/a` names key `a`.

- `GET /kv/a` returns 200 with `{"version":1,"value":...}` for an existing
  key, or 404 with `{}` if the key is absent.
- `PUT /kv/a` takes a JSON object with exactly two members: `replace`, a
  nonnegative integral version, and `value`, any value supported by
  `JsonText`, including a fractional or exponent number such as `2.5`, which
  is stored and returned with its exact spelling. Member order does not
  matter. The absent version is 0. If the
  version matches, the service replaces the value and returns 200 with the
  next version, e.g. `{"version":1}`. A stale replacement returns 409 with
  the current version and changes nothing.
- A PUT body must be one whole JSON value of that shape. Trailing JSON
  whitespace is allowed, but other trailing bytes, missing, duplicate or
  extra members, a negative `replace` (including `-0`), and a `replace`
  with a fraction or exponent (such as `1.0` or `1e0`) return 400 with
  `{}`. `Data.Serialization.JsonMembers` decodes the body and names each
  refusal; the service answers all of them with 400. These application
  errors do not close the connection.
- Any other method on a valid key returns 400 with `{}`. A path outside
  `/kv/`, or a key that is empty or carries a query or fragment, returns 404
  with `{}` whatever the method, except that a latched service (G4 below)
  answers every PUT with 500.

The program uses `Protocol.Http1.Message` for HTTP framing and responses,
`Protocol.Http1.Route` to dispatch GET and PUT under `/kv/`,
`Data.Serialization.JsonMembers` to decode PUT bodies and to encode every
response body from one declaration list (an optional natural `version`, then
an optional `value`), and `Data.Serialization.JsonText` for JSON. The head
allowance is 128 bytes and the body allowance is 1024 bytes. An HTTP framing
refusal returns 400 for malformed input, 431 for an oversized head, or 413 for an
oversized body; then it closes only that client connection. Complete requests
on the same stream are answered in order, including when pipelined. Each
reply, refusals included, comes from the shared `status_reply` in
`Protocol.Http1.Message`; the service names the status and supplies the JSON
body, and the reply length is computed from that body.

As in [line_service](../line_service/README.md), a shared host buffer is used
for frozen reads and short-write-complete replies. Each read takes up to 128
bytes; an incomplete HTTP request stays with its own peer. The backing buffer
is 2048 bytes so a read-back reply has room for the version and HTTP headers.
The service stops on SIGTERM, SIGINT, or after 128 readiness
iterations. A peer with no new request octets for two seconds is closed
without a reply unless it is reported ready at that wait boundary. An idle
expiry uses one readiness iteration but does not itself stop the service.
This example is not a load benchmark.

## Recovery contract

The log uses `Protocol.Encoding.RecordLog`. Each record contains a framed
raw key followed by the canonical rendering of its `JsonText` value. No
version is stored: replay assigns versions in log order using the same
update as a live PUT.

- **G1.** A write answered 200 survives restart at the acknowledged version.
  The service sends 200 only after `writeAll` and `sync` succeed.
- **G2.** A write not answered 200 is indeterminate: after restart it is
  either fully applied at the version it would have received live, or
  absent, never partially applied. This includes a crash after `sync` but
  before reply, and a `sync` error after a complete record was written.
- **G3.** A pre-log refusal (409, 400, or a route miss) never applies. A
  record too large for the log write buffer returns 500 without writing
  or changing memory.
- **G4.** A `writeAll` or `sync` error returns 500, keeps memory unchanged,
  and latches the service read-only. Later PUTs return 500 without writing;
  GETs still serve memory. Only restart clears the latch. Startup reads to
  EOF, recovers and replays the longest valid prefix, cuts the log to that
  prefix, and syncs before listening. The next PUT starts at that offset.

A well-framed, checksummed record that does not decode as a key and exactly
one JSON value fails startup, rather than being skipped. A startup I/O
failure also exits with code 2 before listening. The contract assumes the
same log on restart and a filesystem that honors successful `sync` calls;
it does not cover external log changes or loss of the log file itself.

## The table

The service keeps its entries in a `Data.Collections.OrderedTable`. A look-up or
a write compares the key with one key for each level of the table, and the
number of levels grows with the logarithm of the number of keys, also when the
keys arrive in order.

The table holds each key turned round, so its keys stand in the order of their
octets read from the last to the first. Keys often begin alike, as `item-000123`
and `item-000124` do, and a comparison ends at the first octet that differs.
Nothing lists the keys; a client that wants them in order sorts them. Two laws
in the source say that this changes no answer: `written_is_found`, that a write
is found under its key, one version later; and `others_are_kept`, that it leaves
every other key as it was.

The service keeps the recovered log in memory during startup, and it replays
the whole log. Both are deliberate limits: the time of a start grows with the
length of the log, not only with the number of keys. A native start with the
profile above, from 16,000 records of 18 octets, took 2.7 s of processor time
and 440 MiB on a busy machine. Half of that time went into finding the records
and comparing their checksums, and a third into the table. A start from 64,000
such records took 1.6 GiB. The stack that the profile states is a limit, not a
cost: these starts used 44 MiB and 176 MiB of it. A native program that needs
more storage than its profile states names the limit on standard error and ends
by SIGABRT.
