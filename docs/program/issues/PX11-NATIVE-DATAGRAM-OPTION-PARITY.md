---
id: PX11-NATIVE-DATAGRAM-OPTION-PARITY
title: "PX11's datagram and socket-option slices run only on the interpreter: the four datagram operations and the three option operations are RepresentedUnavailable, executor_admits names them as an interpreter-only exception, and a native build of any program using them refuses with N0001, so under the campaign bar (an operation counts only with native parity) those slices deliver no value yet. Lower the seven natively with interpreter parity, promote them to NativeTested and shrink the exception to what remains"
status: merged
owner: runtime
size: L
tier: T1
gate: architect
depends_on: [PX11-NATIVE-STREAM-SOCKET-PARITY]
blocks: [PX11]
github: null
origin: "docs/program/10-linux-abi-completion.md §4 PX11 and its native-parity bar. L1 lane order (steward/lanes.md): after the stream-socket parity node, native parity for L1b's datagrams, option families and resolver. Datagrams merged 83bfb18a4, option families merged f68605014. Steward-filed per COORDINATION section 2."
---

# Datagram and socket-option programs run natively

## Objective

A Ken program that binds, sends to, receives from and reads the local
address of a datagram socket, or opens a reusable listener and sets and
reads a stream option, builds natively and behaves exactly as it does on
the interpreter. The seven operations are `NativeTested`, and
`executor_admits` no longer names them.

## Settled inputs (main `0c933914e`; anchors re-checked at release)

- **The seven.** `NetDatagramBind` to `NetDatagramLocalAddress`
  (`0x0708`-`0x070B`) and `NetListenReusable`, `NetStreamOptionSet`,
  `NetStreamOptionGet` (`0x070C`-`0x070E`) are `RepresentedUnavailable`
  (`crates/ken-host/src/effect_v1.rs` ~`:297`-`:307`). `executor_admits`
  (`:314`) admits exactly them besides `NativeTested`, pinned by
  `executor_admits_exactly_native_tested_plus_px11_interpreter_set`
  (`:6718`).
- **The refusal rows.** `px11_datagram_programs_refuse_native_build_by_typed_cause`
  (`crates/ken-cli/tests/px11_datagram_socket.rs:296`, three fixtures) and
  `px11_option_programs_refuse_native_build_by_typed_cause`
  (`px11_socket_options.rs:289`) assert N0001 "represented unavailable
  lane" and no artifact. They are replaced by positive parity rows.
- **The interpreter contract is fixed.** The datagram rows (IPv4, IPv6 and
  Unix exchange, truncation, root scope, grant refusal, released sender)
  and the option rows (readback, Unix refusal, reuse) in those two
  targets, the host backend in `net_v1.rs`, and spec 38 §1.13.1 and
  §1.13.2 as landed. The native build must match them.
- **The stream precedent.** `PX11-NATIVE-STREAM-SOCKET-PARITY` promoted
  the first seven `Net` operations: host ABI plane, lowering plane, grant
  transport as one `NetScopeV1` bit set, and the ResourceKind closure C1
  (one host-owned population read by every native consumer). The new
  operations add the `SocketDatagram` kind (wire tag 9,
  `abi_v1.rs:1677`), which C1 should already carry.
- **Argv shape.** Stream Inc2's CI red (its inventory entry 19a): native
  `ProcessInput.arguments` includes argv[0] and `ken run` does not. A
  parity fixture that reads its arguments must account for that, or AC-0
  routes the argv-shape spec clarification first.
- **Concurrent L1b work.** `PX11-INJECTED-RESOLVER` adds `ResolveName` to
  the same availability match and `executor_admits` roster, and
  `PX11-DATAGRAM-RELEASED-NAME-COST` changes the datagram released-name
  record in `net_v1.rs`. Rebase onto whichever has landed before the
  Decision.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Native lowering and the native host leaf for the seven operations, their
availability labels, and the removal of their `executor_admits` entries.
No change to the interpreter's behaviour, the `0x07xx` request and reply
wire, the spec 38 contract or the `Net` grant classes. The resolver's
native lowering is a successor.

## Acceptance

- **AC-0 (D0, Architect, before code).** Rule:
  - the native lowering of the seven, and what the stream planes already
    carry (decode, reply arms, grant transport, ResourceKind population);
  - the native form of the datagram receive result (bytes, fit and
    sender) and of the option value;
  - the split into increments, if any. Datagrams and options may land
    separately, but an operation is promoted only with its parity rows;
  - whether the argv-shape clarification must precede the rows.
- **AC-1 (parity).** Each datagram exchange (IPv4, IPv6, Unix), the
  truncation row, the out-of-root and wrong-grant refusals, and each
  option row (readback on IPv4 and IPv6, the Unix refusal, reuse on both
  sides) builds natively. Output, exit status and the `System.Error`
  value equal a fresh interpreter run.
- **AC-2 (QA mutation).** `executor_admits` admits exactly the
  `NativeTested` set plus what remains interpreter-only, and its pin names
  that set. A mutant that returns one promoted operation to
  `RepresentedUnavailable` reddens the parity row that uses it, and no
  other row passes in its place. Restore it byte-identically.
- **AC-3.** Every touched test target passes on the exact candidate with
  no name filter, and QA re-runs it there. Full-workspace CI is green on
  the exact candidate.

## Stop conditions

- Parity needs a change to the interpreter's behaviour, the `0x07xx`
  wire, spec 38's contract or the grant classes.
- Any trust growth or kernel change. These are operator stops.
- A native row differs from the interpreter on output, exit status or
  the `System.Error` value.

Checks: 4 fired. I read the availability match, `executor_admits`, its pin
and both refusal rows on `0c933914e`; the seven are the whole remaining
interpreter-only Net set. 8 fired. AC-2's mutant reddens a parity row,
which a build that silently fell back to refusal could not pass. 9 fired.
The datagram fixture builds its Unix address from a `Vec`, which native
lowering admits since `RT-NATIVE-INDEXED-FAMILY-LOWERING`, and the argv
shape is the one fact stream parity found late.

## Symptom inventory

1. Inc B's native lowering repeats the continuation after each runtime
   match in a value position once per arm, so the datagram program's
   largest function passes 2^24 instructions (Architect
   `evt_3sexdz0zsvhqj`). Keyed on control shape: the arm count of a runtime
   match in a value position, compounding over sequential matches. The
   join closure is `RT-NATIVE-CONTINUATION-DUPLICATION-BUDGET`; Inc B stays
   held until it lands.
