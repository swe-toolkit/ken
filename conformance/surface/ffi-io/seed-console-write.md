# Console write outcomes

Format: `../../README.md`. Spec: `spec/30-surface/36-effects.md` §2.1.

Run the `/dev/full`, no-replay, partial-prefix and read-only cases for both
standard output and standard error in the checked interpreter and a native
artifact on Linux. Actual closed-descriptor subcases are exercised only in
native artifacts; `ken run` substitutes `/dev/null` for a closed descriptor.
Use `Capability.Console.Text.write` and observe its `Result IOError Unit` on
a channel other than the target stream, not only by delivery. The pipe cases
set the selected target stream to a nonblocking pipe and use known filler
distinct from the program payload. For rows 2 and 3, the program reports each
operation result on the other stream and waits for one byte from standard
input; the harness waits for the first report, drains and accounts for the
target pipe, then sends the two gate bytes. This orders later operations after
the drain. Later response values are not asserted. A timeout or missing report
is a harness failure, not an expected `Err`.

### surface/ffi-io/console-write-full-device-returns-error

- promise class: durable host-behavior invariant.
- spec: §2.1; `Capability.Console.Text`.
- given: in separate runs, attach standard output and standard error to
  `/dev/full`; issue `write ConsoleStream.Stdout b"x"` or
  `write ConsoleStream.Stderr b"x"` and observe the returned variant on the
  other stream.
- expect: both writes return `Err IOError cause` for some `cause`. No
  particular error payload is asserted.
- controls: `/dev/full` is open for writing but cannot accept the byte, so
  the closed or non-writable output-stream exception does not apply.
- why: `Ok` means that every byte was accepted, apart from the explicit
  closed/non-writable descriptor exception.

### surface/ffi-io/console-write-error-is-not-replayed

- promise class: durable host-behavior invariant.
- spec: §2.1; `Capability.Console.Text`.
- given: for each output stream separately, fill its nonblocking pipe to
  `EAGAIN` with known filler. The program writes `b"x"` to that stream,
  reports the result on the other stream, and waits for the input gate. After
  the harness drains and accounts for the target pipe, it releases the
  program. The program then flushes that stream and writes `b"y\n"` to it.
- expect: each first write returns `Err IOError cause`. After draining the
  filler and allowing the flush and later write to complete, the target pipe
  contains exactly `b"y\n"`. No `b"x"` from a failed write is delivered by
  the flush or the later write. The response variants of those later
  operations are not constrained.
- controls: the full pipe makes the first write fail; the observed `b"y\n"`
  is the positive control after space is freed. Each result report is on the
  other stream, not inferred from process status.
- why: a later operation, including `ConsoleOp.Flush`, must not deliver the
  unwritten suffix of the failed write.

### surface/ffi-io/console-write-partial-prefix-drops-the-suffix

- promise class: durable host-behavior invariant.
- spec: §2.1; `Capability.Console.Text`.
- given: for each output stream separately, fill its nonblocking pipe to
  `EAGAIN` with known filler, then drain 4096 filler octets. The program writes
  9000 octets to that stream: 4096 `x` bytes followed by 4904 `z` bytes. It
  reports the result on the other stream and waits for the input gate. After
  the harness drains and records the target pipe, it releases the program. The
  program flushes and writes `b"y\n"` to the target stream.
- expect: each first write returns `Err IOError cause` after the ruled
  4096-byte `x` prefix. No `z` from an unwritten suffix is present before the
  gate release. After the flush, no `z` appears and `b"y\n"` is observed on
  the target stream. The response variants of the flush and later write are
  not constrained.
- controls: observing exactly the 4096 `x` prefix proves the configured
  Linux fixture reached a partial write. A different count is a fixture
  failure, not a passing witness. Returning `Ok` after this prefix violates
  the all-bytes success rule.
- why: the `x` prefix may already have been accepted, but the unwritten `z`
  suffix must never be delivered by a later operation.
- gap: the 4096-byte prefix is a controlled Linux fixture, not a portable
  partial-write count promised by §2.1.

### surface/ffi-io/console-write-nonwritable-output-returns-ok

- promise class: durable host-behavior invariant.
- spec: §2.1; `Capability.Console.Text`.
- given: in both lanes, set descriptor 1 to a file opened read-only and write
  to `ConsoleStream.Stdout`; in separate runs, set descriptor 2 read-only and
  write to `ConsoleStream.Stderr`. In separate native runs, close descriptor 1
  itself while descriptor 2 stays open, then close descriptor 2 while
  descriptor 1 stays open. Observe each returned result on the other stream.
- expect: `Ok` in every run. No run claims that a byte is delivered to the
  target stream.
- controls: the same one-byte request to `/dev/full` on either output stream
  returns `Err`; an open but full descriptor is not the read-only/closed
  exception.
- why: §2.1 preserves `Ok` for closed or non-writable standard output and
  standard error without promising delivery.

### surface/ffi-io/console-stdin-write-and-flush-return-unsupported

- promise class: durable host-behavior invariant.
- spec: §2.1; `Capability.Console.Text`.
- given: run the same client with `ken run` and as a native artifact, with
  ordinary readable standard input and open, writable standard output and
  standard error. For each of `ConsoleStream.Stdin`, `ConsoleStream.Stdout`,
  and `ConsoleStream.Stderr`, use `Capability.Console.Text` to write
  `b"x\n"`, write `b""`, and flush that stream.
- measured: record each `Result IOError Unit`, labeled by stream and
  operation, separately from the payload bytes. Compare the actual result
  variant and, for `Err`, the cause; do not infer either from exit status.
- expect: in each lane, all three operations on `ConsoleStream.Stdin`
  return `Err IOError.Unsupported`. With the writable output fixtures, all
  three operations on each of `ConsoleStream.Stdout` and
  `ConsoleStream.Stderr` return `Ok`.
- controls: the six output-stream results distinguish the stdin rule from
  unconditional rejection. Both writes to stdin are checked independently,
  so an empty write cannot bypass the rule by returning `Ok`.
- why: the answer depends on the stream, even for an empty write or a
  flush. `Ok` and `Err IOError.InvalidInput` are both wrong for stdin.
- clean-room record: §2.1 and the settled rule in `evt_51wztf97yw4ah`;
  no reference implementations consulted. This case has not been run.
