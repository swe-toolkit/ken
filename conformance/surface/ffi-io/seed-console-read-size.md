# Console read size

Format: `../../README.md`. Spec: `spec/30-surface/38-ffi-io.md` §1.12.
Architect AC-0: `evt_61f1xcxqf9b5j`.

Run each case in the checked interpreter and in a native artifact, on
standard input that is a regular file longer than 65536 octets. The named Rust
witness is `crates/ken-cli/tests/rt_console_read_size_limit_shared.rs`. The
claim that a refused size consumes no input is witnessed by `ken-verify`'s
`console_read_traces_the_size_asked_for_in_both_lanes`.

### surface/ffi-io/console-read-negative-size-is-invalid-input

- promise class: durable host-behavior invariant.
- spec: §1.12; `Capability.Console.Text`.
- given: `read ConsoleStream.Stdin (-1)` and `read ConsoleStream.Stdout (-1)`,
  each with the size as a literal, and the `Stdin` read again with the size
  parsed from a program argument.
- expect: `Err IOError.InvalidInput` in every case, in both lanes. No input is
  consumed: a later read of `ConsoleStream.Stdin` starts at the first octet.
- controls: size 0 on `ConsoleStream.Stdin` is an empty `Chunk`, so a lane that
  clamps a negative size to 0 fails. Size 0 on `ConsoleStream.Stdout` is
  `Err IOError.Unsupported`, so a lane that checks the stream first fails.
- why: an empty `Chunk` for a negative size would hide a mistake in the caller.

### surface/ffi-io/console-read-size-above-the-limit-is-a-short-read

- promise class: normative compatibility vector for the 65536-octet upper bound
  and for the absence of a too-large refusal.
- spec: §1.12; `Capability.Console.Text`.
- given: `read ConsoleStream.Stdin n` in a fresh process for each `n` of 65535,
  65536, 65537, 10^14, 2^64 - 1 and 2^64, as a literal and as a size parsed
  from a program argument.
- expect: `Ok (ReadResult.Chunk octets)` in both lanes, where `octets` is a
  nonempty prefix of the input of at most `min(n, 65536)` octets. A shorter
  prefix conforms even though more input remains. No size is an error, and none
  ends the process.
- controls: an answer of more than 65536 octets fails for every size above the
  limit. A short answer passes and does not show that the lane has a limit.
  2^64 fails in a lane that refuses a size its host word cannot hold, and 10^14
  fails in a lane that tries to allocate the size and ends.
- why: a console read may already return fewer octets than asked for, so a
  caller that reads until `Eof` is correct for every size.
