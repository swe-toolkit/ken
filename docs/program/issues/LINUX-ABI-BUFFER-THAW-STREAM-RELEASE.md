---
id: LINUX-ABI-BUFFER-THAW-STREAM-RELEASE
title: "No checked operation puts Bytes into a buffer, and every byte sink to a socket, pipe or file sends only from a BufferHandle plus a BufferSpan minted by a read, so a Ken program cannot send a reply it computed. Add the dual of spanBytes/freeze, which copies Bytes into a buffer and mints the span, and an early release of a stream connection, on the interpreter lane"
status: merged
owner: language
size: M
tier: T1
gate: architect
depends_on: []
blocks: [LINUX-ABI-EXIT-NETWORK-SERVICE]
github: null
origin: "Architect AC-0 stop on LINUX-ABI-EXIT-NETWORK-SERVICE, evt_39qx7a00cet09 §1 and §3 (MEASURED on daf83e973: no producer of a BufferSpan from Bytes; `release` is FsHandle-only). Steward recut evt_2k8h1vvrs3km6 takes option (ii). Operator: \"Order the linux ABI campaign as you see fit.\" Steward-filed per COORDINATION section 2."
---

# Send computed bytes, and close a connection early

## Objective

A Ken program can copy a `Bytes` value into a buffer it holds and receive a
span over exactly those bytes, then pass that span to `send_socket`,
`write_pipe`, `writeAt` or `writeAll`. It can also release an accepted or
connected stream inside its bracket body, so the descriptor is freed before
settlement. Both run on the checked interpreter. Spec 38 states both
contracts.

## Settled inputs (main `6674ea6de`)

- **Buffer views.** Spec 38 §1.7.1 (`38-ffi-io.md:485`). `BufferSpan`'s
  constructor is private (`:492`) and a span is bound to its exact
  acquisition (`:558`). `spanBytes`/`freeze` (`:534`, `:537`) copy a span
  out. A span is minted only by a read: `ReadProgress.ReadSome` (`:664`) and
  `DatagramReceipt.ReceivedDatagram` (`:1866`).
- **Host.** The Buffer request family is `BufferAllocate` and
  `BufferFreeze` (`crates/ken-host/src/abi_v1.rs:274`, `:279`; wire codes 20
  and 21 in `effect_wire.rs:1095`). There is no buffer write.
- **Release.** `release` is
  `PrivateResourceRelease a ResourceKind.FsHandle resource`
  (`crates/ken-elaborator/src/prelude.rs:3176`). The precedent for an early
  release of another kind is `close_pipe_write` and `close_pipe_read`
  (`prelude/process.rs:282`; spec 38 `:1274`, `:1314`): non-idempotent, a
  repeated close returns `Closed`, and the bracket still settles the
  resource. The Net bracket releases through `PrivateBracketRelease`
  (`prelude/net.rs:115`).
- **The shape, from the Architect (§3).** The spelling is the Spec seat's:

  ```ken
  proc thaw (a : Auth) (buffer : BufferHandle) (start : Int) (bytes : Bytes)
    : HostIO a (Result ResourceError BufferSpan) visits [FS]
  ```

  - The extent is the payload's length.
  - `InvalidBounds` before any host call when `start < 0`, the bytes are
    empty, or `start + len > capacity`. Never clamp.
  - Use after settlement returns `Closed`.
  - The effect copies into `[start, start + len)`, sets the live window to
    exactly that range, and returns a span bound to this acquisition with
    attempt budget `len`.
  - One new Buffer-family host operation, appended, with no change to
    existing codes or wire.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 38 text for both operations, the host operation, the prelude procs,
the interpreter lane, conformance rows and the status lines. `release` is
not widened: its consumers (`px7f_resource_native.rs`,
`px7f_system_resource.rs`, `rt_bracket_region_early_release.ken`) are
untouched. No kernel rule and no trust change.

## Acceptance

- **AC-0 (Architect, before code).** Rules:
  - both names, and the stream release's effect row and settlement
    semantics, following the pipe precedent unless there is a reason not to;
  - the first pin, measured on the base: whether the Net bracket's
    `PrivateBracketRelease` treats an already-released stream as settled;
  - the native lane for both: lowered, or represented-unavailable with its
    typed refusal row;
  - the conformance seed rows.
  Spec enclave writes the spec 38 text; CV reviews it.
- **AC-1.** `thaw` rows on the interpreter:
  - `spanBytes` of the minted span returns exactly the input bytes;
  - the same span used with a different acquisition is `InvalidBounds`;
  - each admission refusal (`start < 0`, empty, past capacity) is
    `InvalidBounds` with the buffer unchanged, and use after settlement is
    `Closed`;
  - a span from `thaw` sent by `send_socket` arrives at the peer as exactly
    those bytes.
  Each row has a twin that fails: a clamping admission, or a span left bound
  to no acquisition, must change the observed result.
- **AC-2.** Stream release rows on the interpreter:
  - after an early release, the peer reads EOF and the bracket settles
    with no error;
  - a repeated release returns `Closed`;
  - a send after release returns `Closed`;
  - the existing `release` rows pass unchanged by name.
- **AC-3.** The existing buffer, pipe and socket rows pass by name on the
  exact candidate. Full-workspace CI is green on it.

## Stop conditions

- An existing host operation code, wire layout or public type changes.
- The stream release needs a change to the Net bracket's settlement beyond
  what AC-0 rules.
- `thaw` needs to expose the backing region, or a kernel or trust change.
- A row depends on timing finer than the deadline contract.

Checks: 4 fired. I wrote the `thaw` declaration in the vocabulary on
`6674ea6de`: `BufferHandle`, `BufferSpan`, `ResourceError` and the `[FS]`
row exist as §1.7.1 states. I found the pipe early close as a working
precedent for a non-FsHandle `PrivateResourceRelease`. 3 fired. The
Architect grepped `release` consumers across catalog, crates/*/tests,
examples and conformance (3 sites, all FsHandle); the frame keeps them
untouched. 8 fired. The AC-1 round-trip row cannot pass with a clamp that
truncates, and the cross-acquisition row cannot pass with an unbound span.
