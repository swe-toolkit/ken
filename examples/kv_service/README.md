# In-memory versioned key-value service

From the repository root, run the interpreter with an unused absolute Unix
socket path beneath the current directory:

```sh
ken run examples/kv_service/kv_service.ken -- "$PWD/kv.sock"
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
  whitespace is allowed, but other trailing bytes, missing or duplicate
  members, a negative `replace` (including `-0`), and a `replace` with a
  fraction or exponent (such as `1.0` or `1e0`) return 400 with `{}`.
  These application errors do not close the connection.

The program uses `Protocol.Http1.Message` for HTTP framing and responses and
`Data.Serialization.JsonText` for JSON. The head allowance is 128 bytes and
the body allowance is 1024 bytes. An HTTP framing refusal
returns 400 for malformed input, 431 for an oversized head, or 413 for an
oversized body; then it closes only that client connection. Complete requests
on the same stream are answered in order, including when pipelined. Reply
length is emitted by `render_response`, not supplied by the service.

As in [line_service](../line_service/README.md), a shared host buffer is used
for frozen reads and short-write-complete replies. Each read takes up to 128
bytes; an incomplete HTTP request stays with its own peer. The backing buffer
is 2048 bytes so a read-back reply has room for the version and HTTP headers.
The service stops on SIGTERM, SIGINT, or after 128 readiness
iterations. Use a short run; there is no idle timeout. State lives in that
process only. This is not a persistence or load benchmark.

The association list compares keys with `Core.Logic.Compare.list_eq`. The
acceptance cases exercise one stored key and a distinct absent lookup; they
show no measured need for a map. Linear lookup and replacement are deliberate
limits of this slice.
