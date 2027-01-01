---
id: RT-NATIVE-CAPACITY-EXHAUSTED-DIAGNOSTIC
title: "A native program that runs out of a declared resource exits 1 and prints nothing, exactly like one that chose ExitCode.Failure 1. Name the resource, its limit and the request on stderr"
status: merged
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-DIVISION-BY-ZERO-DIAGNOSTIC]
blocks: [RT-NATIVE-START-AND-END-FAILURES-ARE-SILENT]
github: null
origin: "Adversary evt_3jvp4kve1yqtm, finding 1, on landing 9b631d1ce; the behaviour is older than that landing. Spec 44 §2. Steward-framed 2026-12-22."
---

# Running out of a resource says so

## Objective

When a native program exhausts a declared resource, its stderr names the
resource, the limit and the amount requested, and it exits nonzero. Today a
caller cannot tell it from a program that answered "no" with exit 1.

## Fixed inputs (main `e60f526ca`)

- **Contract.** Spec 44 §2: exhaustion "MUST fail loudly", and "the failure
  reports the declared profile and limit sufficiently to diagnose the
  refusal".
- **Measured by the Adversary.** A program that sums its argument's bytes and
  exits 0 for a large sum was built on the 65,536-node profile of
  `rt_native_result_join_phase`. Given `b` 100,000 times it exits 1 with an
  empty stderr; `ken run` exits 0. The source is in `evt_3jvp4kve1yqtm`.
- **Cause, read by the Steward.** In the C starter
  (`object_linker_packaging.rs`), `if (ticket_status != 0) return 1;` returns
  before `ken_report_process_status(value)`. The typed fault reaches only the
  observation trace, and only when that is switched on
  (`ken_host_invocation_v1_finish_with_capacity`, `abi_v1.rs:1622`).
- **Siblings, read.** A capacity refusal in `ken_activation_v1_begin` (status
  -7) and a selected-call integrity fault (-8) also return without a line.
- **An exit program gives a wrong answer this way** (`evt_580srd0v6gs4x`).
  `tree_mirror` given a chain of 37 directories makes two of them and then exits
  1 without a message. In its own table exit 1 means that it mirrored what it
  could. `datagram_probe`'s client does the same after 200 exchanges.
- **Tools that now build do it too** (Adversary `evt_4271eejrzryab`, on
  UNION-81; `run.sh KEN PAGE [NATIVE]` in
  `/workspaces/ken/tmp/adversary-scratch/native-tail-loses-a-long-end/`). With
  65,536 nodes, `seq 5000 | tail -n 4000` ends with 1, no output and no message;
  `ken run` and GNU answer it. `tail` keeps about 16,000 octets of standard
  input, at four nodes each. `base32` stops at 7,000 octets, `base64` at 8,000,
  `unexpand` at 4,096. With a larger profile `tail` and `unexpand` are right.
- **`basenc` builds too** (`RT-NATIVE-BYTES-AT-COMPUTED-INDEX`): `--z85` of 30,725
  octets ends with 1 and prints nothing on 65,536 nodes. With 1,048,576 it is
  right (`evt_2841v6pk43ytc`).

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Deliverable

One stderr line for a capacity failure, before and after the entry call, with
the resource, limit and request taken from the typed failure; and one line for
a selected-call integrity fault. The typed trace stays as it is. **The program
no longer ends with exit 1,** which its own code may choose: the Architect names
how it ends, so that a caller can tell the two apart. The build follows
`RT-NATIVE-DIVISION-BY-ZERO-DIAGNOSTIC`, which edits the same reporting
function.

## Acceptance

- **AC-1.** The program above, with the long argument, prints a line naming
  the persistent nodes, 65536 and 65537, and ends in the new way. With `!`,
  where `Failure 1` is the right answer, it exits 1 with an empty stderr.
- **AC-2.** The line appears with the observation trace on and off, and the
  trace's typed fault is unchanged.
- **AC-3.** A refusal in `ken_activation_v1_begin` prints its own line.
- **AC-4.** `tree_mirror` on a tree that is too large for the profile prints the
  line and ends in the new way. Its README names both.
- **AC-5.** `seq 5000 | tail -n 4000`, native, prints the line and ends in the new
  way. The pages of `tail`, `base32`, `base64`, `unexpand` and `basenc` say under
  which profile they were built and how much they hold with it. The page of
  `basenc` no longer says that its native build does not finish.
- **AC-6.** CI is green.

## Stop

- The line needs a new host operation, or a change to the typed failure's
  record. Stop to the Architect.

Checks: 2 fired: the starter's returns after activation begins were read; the
three above drop a typed failure. 8 fired: the `!` row has the failing
program's old exit code, so only the line separates them.
