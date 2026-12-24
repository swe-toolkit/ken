# Console write outcomes

Format: `../../README.md`. Spec: `spec/30-surface/36-effects.md` §2.1.

Run the `/dev/full`, no-replay, partial-prefix and read-only cases in the
checked interpreter and a native artifact on Linux. Closed-descriptor subcases
run only in native artifacts; `ken run` substitutes `/dev/null` for closed
stdout. Use `Capability.Console.Text.write` and observe its `Result IOError
Unit` on a channel other than the target stream, not only by delivery. The pipe
cases set standard output to a nonblocking pipe and use known filler distinct
from the program payload. For rows 2 and 3, the program reports the first write
result on standard error and waits for one byte from standard input; the
harness waits for that report, drains and accounts for standard output, then
sends the byte. This orders the later operations after the drain. A timeout or
missing report is a harness failure, not an expected `Err`.

### surface/ffi-io/console-write-full-device-returns-error

- promise class: durable host-behavior invariant.
- spec: §2.1; `Capability.Console.Text`.
- given: attach standard output to `/dev/full`; issue one
  `write ConsoleStream.Stdout b"x"` and observe the returned variant.
- expect: `Err IOError cause` for some `cause`. No particular error payload is
  asserted.
- controls: `/dev/full` is open for writing but cannot accept the byte, so
  the closed or non-writable standard-output exception does not apply.
- why: `Ok` means that every byte was accepted, apart from the explicit
  closed/non-writable descriptor exception.

### surface/ffi-io/console-write-error-is-not-replayed

- promise class: durable host-behavior invariant.
- spec: §2.1; `Capability.Console.Text`.
- given: fill a nonblocking standard-output pipe to `EAGAIN` with known
  filler. The program writes `b"x"`, observes the result, reports it on
  standard error, and waits for the input gate. After the harness drains and
  accounts for the filler, it releases the program. The program then performs
  `flush ConsoleStream.Stdout` and writes `b"y\n"`.
- expect: the first write returns `Err IOError cause` and the later write
  returns `Ok`. After the harness drains the known filler, the only program
  output is exactly `b"y\n"`. No `b"x"` from the failed write is delivered
  by the flush or the later write.
- controls: the full pipe makes the first write fail; the later `b"y\n"`
  write is the positive control after space is freed. The result report is on
  standard error, not inferred from process status.
- why: a later operation, including `ConsoleOp.Flush`, must not deliver the
  unwritten suffix of the failed write.

### surface/ffi-io/console-write-partial-prefix-drops-the-suffix

- promise class: durable host-behavior invariant.
- spec: §2.1; `Capability.Console.Text`.
- given: fill a nonblocking standard-output pipe to `EAGAIN` with known
  filler, then drain 4096 filler octets. The program writes 9000 octets: 4096
  `x` bytes followed by 4904 `z` bytes. It reports the result on standard
  error and waits for the input gate. After the harness drains and records the
  bytes currently in the pipe, it releases the program. The program flushes
  and writes `b"y\n"`.
- expect: the first write returns `Err IOError cause` after the ruled
  4096-byte `x` prefix; the later write returns `Ok`. No `z` from its
  unwritten suffix is present before the gate release. After the flush, no
  `z` appears and the later `b"y\n"` is observed.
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
- controls: the same one-byte request to `/dev/full` on standard output
  returns `Err`; an open but full descriptor is not the read-only/closed
  exception.
- why: §2.1 preserves `Ok` for closed or non-writable standard output and
  standard error without promising delivery.
