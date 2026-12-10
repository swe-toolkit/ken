# 76. Application stream-service lifecycle

> **Status: DRAFT v0 (SPEC-APPLICATION-STREAM-SERVICE-LIFECYCLE).** The
> §1.5 completion laws are requirements, not shipped proofs, except the
> scratch-checked results bounded in §1.6.

## 1. Stream services

`Application.Service.Connection` provides pure framing and reply ordering.
`Application.Service.Lifecycle` owns the peer table, readiness loop and
resource lifetime. Both modules are under
`catalog/packages/Application/Service/`. The application supplies the reader,
handler, refusal reply and starting handler state. The shell does not define
routing, HTTP reply policy or storage.

`kv_service` supplies its `Store` and lifts its pure answer into `HostIO`.
`file_service` supplies `Unit` state and reads files in its handler using
read-only authority under its own root. Both use HTTP/1.1 framing (§75) through
the adapter below. `line_service` is not a client of this contract.

### 1.1 Connection: public types and operations

`Octet` is from `Protocol.Encoding.Varint` (§73.1). `Wire` is definitionally
`List Octet`; it does not add a representation. `q` is the framed item type
and `r` is the framing refusal type.

```ken
pub const Wire : Type = List Octet

pub data Frame (q : Type) (r : Type) : Type where {
  Framed : (item : q) → (rest : List Octet) → Frame q r;
  Partial : Frame q r;
  Refused : (reason : r) → Frame q r
}

pub data Ending (r : Type) : Type where {
  Hold : (kept : List Octet) → Ending r;
  Close : (reason : Option r) → Ending r
}

pub data Drained (q : Type) (r : Type) : Type where {
  MkDrained : (items : List q) → (ending : Ending r) → Drained q r
}

export Framed, Partial, Refused
export Hold, Close
export MkDrained

pub fn drain
      (q : Type) (r : Type) (reader : List Octet → Frame q r)
      (fuel : Nat) (input : List Octet)
    : Drained q r

pub fn step
      (q : Type) (r : Type) (reader : List Octet → Frame q r)
      (buffered : List Octet) (read : List Octet)
    : Drained q r

pub fn resume
      (q : Type) (r : Type) (reader : List Octet → Frame q r)
      (fuel : Nat) (first : Drained q r) (next : List Octet)
    : Drained q r

pub fn http1_reader (allowance : Allowance) (input : List Octet)
    : Frame Request Refusal

pub fn answer_all
      (s : Type) (q : Type) (answer : s → q → Pair s (List Octet))
      (state : s) (items : List q)
    : Pair s (List (List Octet))

pub fn from_host (bytes : List UInt8) : Wire
pub fn to_host (wire : Wire) : Option (List UInt8)
pub fn octet_of_code (number : Int) : Octet
pub fn visible (text : String) : Bool
pub fn visible_text (text : String) (ok : IsTrue (visible text)) : Wire
```

`visible text` is `True` exactly when every character `c` in `text`
has `32 ≤ charToInt c ≤ 126`. This is visible ASCII including space;
the empty string satisfies it. A tab, DEL, or any non-ASCII character
makes the predicate `False`, even among otherwise visible characters.

With `ok` proving `IsTrue (visible text)`, `visible_text text ok` yields
one octet of code `charToInt c` for each character `c`, in the original
order, with no added octets. Thus the empty string yields `Nil Octet`
and `" A~"` yields codes `[32, 65, 126]`. This precondition checks only
the character range, not a protocol's token or field grammar.
`IsTrue` and `charToInt` are from `Core.Classes.LawfulClasses`.

The other public names are the three predicates and the theorems in §1.4 and
§1.5. `prepend`, `drain_on`, `drain_after`, `http1_decision`, `remainder` and
the proof helpers are private.

### 1.2 Connection: framing, reply fold and byte bridge

`drain` accumulates items in framing order. At zero fuel it stops without
querying the reader and ends in `Close (None r)`. With `Suc more` fuel, it
queries the reader on the current input:

- `Framed item rest`: emit `item`. If `rest` is empty, end in `Hold (Nil Octet)`
  without another reader call, even if `more` is zero. Otherwise continue on
  `rest` with `more` fuel.
- `Partial`: end in `Hold input`, retaining the entire input to that reader
  call, and emit no item for that call.
- `Refused reason`: end in `Close (Some r reason)` and emit no item for that
  call. Do not frame any more octets.

Each ending keeps the items already emitted. `step` concatenates `buffered`
then `read` using `list_append Octet`; it drains the result `input` with
`Suc (length Octet input)` fuel. The empty-remainder shortcut applies after a
`Framed`, not to the initial input of a positive-fuel `drain`. It avoids needing
`read_request` on `Nil` to reduce under a symbolic HTTP allowance.

`resume` leaves a `Close` result unchanged. For `Hold kept`, it drains
`kept` followed by `next` at the supplied fuel, then places the earlier items
before the new items and uses the new ending.

`http1_reader` applies `read_request` with the given `Allowance`. It maps
`ReadRequest request rest` to `Framed request rest`, `ReadIncomplete` to
`Partial`, and `ReadRefused reason` to `Refused reason`. It changes neither
the request nor the remainder, refusal reason or allowance.

`answer_all` takes only the framed items, not the ending. It visits the items
from first to last; each call to `answer` takes the state from the preceding
call and returns a new state and one reply. The result pairs the last state
with the list of separate replies in that same order. For no items it returns
the input state and an empty reply list. It does not evaluate a refusal reply
or perform I/O.

The bridge preserves the conversion behavior of the original `kv_service`
adapter. `Connection` imports `octet_value` from `Protocol.Encoding.Varint`
(chapter 73 §1.1) for the unsigned value of all eight bits.

`octet_of_code n` returns the octet whose bits encode `n` when
`0 ≤ n ≤ 255`: bit `i` is `True` exactly when `floor(n / 2^i)` is odd.
Outside that range the conversion saturates, not wraps: inputs below 0
return all `False` bits, and inputs above 255 return all `True` bits.
In particular, `octet_of_code 256` returns the octet with code 255, not 0.

`from_host` replaces each `UInt8` value `b` by the octet with code
`uint8_to_int b`, preserving list length and order. `to_host` replaces each
octet `o` by the `UInt8` value of `octet_value o`, preserving length and order,
and wraps the result in `Some`. An empty list converts to an empty list in
both directions (`Some` of an empty list for `to_host`).
Every octet code is in `0..255`, so the checked `intToUInt8` conversion
(§35.5) succeeds for each element and `to_host` never returns `None` on a
`Wire` value. The `Option` result type is unchanged.

This discharges the placement deferral in §73. The conversion behavior
above is not a checked bridge law; no round-trip theorem or trusted fact
is added.

### 1.3 Lifecycle: service loop and peer close

`serve` is the only public shell entry point. There is no configuration record.
The peer table, drive, send, receive, accept, readiness dispatch, loop and
resource brackets are private.

```ken
pub proc serve
      (a : Auth) (s : Type) (q : Type) (r : Type)
      (reader : List Octet → Frame q r)
      (handler : s → q → HostIO a (Pair s Wire))
      (refuse : r → Wire)
      (start : s)
      (budget : Nat)
      (idle_allowance : Int)
      (cap : Cap a) (address : SocketAddress)
    : HostIO a ExitCode
    visits [FS, Net, Clock, Console]
```

`serve` is parametric in the authority index. It uses authority-parametric
socket, buffer, readiness, signal, clock and console operations and adds
no authority. The program's declaration fixes `a`: `kv_service` instantiates
`AFull` (its Unix listener requires `FS AFull`), and `file_service`
instantiates `APartial` with `Net Loopback`. Reading the monotonic clock
requires no additional program capability.

The caller supplies a nonnegative `idle_allowance` in nanoseconds. Each
peer deadline `d`, its receipt instant plus `idle_allowance`, must satisfy
`0 ≤ d < 2^64`, the readiness deadline domain (chapter 38 §1.16.3).

Each application keeps argument parsing and usage exit 2 in its own `main`.
`serve` prints `serving` once, after the listener has been registered. It
starts the handler state at `start`. This state threads through the shell;
individual peers keep separate pending octets, initially empty. The budget
counts readiness loop events, not reads, requests or replies. `kv_service`
uses its existing `n128` event budget.

The read window is 128 octets. Freeze the received bytes before reusing the
host buffer. The send buffer is 2048 octets; send the reply in consecutive
chunks no larger than the buffer, applying the short-write rule to each
chunk. A successful send writes the whole reply, continuing from the
unwritten suffix on a short write.

On a read, the shell computes `step` on the peer's pending octets and the new
octets. For each emitted item, in order, it runs `handler` with the current
state, retains the returned state, and sends the returned reply. If that send
fails, close only this peer immediately, drop its pending octets and keep the
updated state. Do not run another handler for this read or act on its ending.

After all item replies have been sent (including when there were none):

- `Hold kept` leaves this peer open with exactly `kept` pending.
- `Close (Some r reason)` attempts one send of `refuse reason` after the item
  replies. Close this peer and discard its pending octets whether or not the
  refusal send succeeds.
- `Close (None r)` closes this peer and discards its pending octets without a
  refusal reply. This is a fuel fail-safe; a reader satisfying `progress`
  does not exhaust the fuel of `step`.

Receive EOF, a receive error or a freeze error closes only that peer and drops
its pending octets, with no reply. An accept failure is skipped. A peer close
removes the peer's readiness registration; it does not close other peers.

The readiness wait uses the earliest peer deadline, or `forever` when
there are no peers. `forever` is the monotonic deadline at `2^63 - 1`
nanoseconds. After any successful wait, read `monotonic_now` once for the
sweep and use that reading as the receipt instant of a peer accepted in
that iteration. If a read returns one or more octets and the peer stays
open, read `monotonic_now` again after dispatch completes and all replies
for that read have been sent. Use that reading as the peer's new receipt
instant.

Before dispatch, close every peer whose deadline is at or before the clock
reading, except peers with a `MemberReady` event anywhere in this outcome,
including in the tail. Drop the closed peers' pending octets without a
reply, leaving the other peers and handler state unchanged by the sweep.
For `ReadinessReady`, dispatch only the head event as before. For
`ReadinessExpired`, no peer is exempt: perform the sweep only, then
continue the loop. Expiry consumes one budget event like any other wait
outcome.

On signal (SIGTERM or SIGINT) or budget exhaustion, the shell shuts down.
Shutdown closes the listener and every peer and drops all
pending octets. The result is `ExitCode.Success` after the brackets settle on
such a stop, or `ExitCode.Failure 70` if a bracket fails to establish or settle
or the `UInt16` peer tag space runs out.

### 1.4 Reader premises

`framed_stable` says that extending the input after a framed item preserves
that item and appends the same extension to the remainder. `refused_stable`
says that an extension cannot undo a refusal or change its reason. `progress`
says that each framed result has a strictly shorter remainder. There is no
stability premise for `Partial`. These predicates are obligations a caller may
prove for a reader, not checks that `step` performs.

```ken
pub fn framed_stable
      (q : Type) (r : Type) (reader : List Octet → Frame q r) : Prop =
  (input : List Octet) → (more : List Octet) → (item : q) → (rest : List Octet) →
    Equal (Frame q r) (reader input) (Framed q r item rest) →
    Equal (Frame q r)
      (reader (list_append Octet input more))
      (Framed q r item (list_append Octet rest more))

pub fn refused_stable
      (q : Type) (r : Type) (reader : List Octet → Frame q r) : Prop =
  (input : List Octet) → (more : List Octet) → (reason : r) →
    Equal (Frame q r) (reader input) (Refused q r reason) →
    Equal (Frame q r) (reader (list_append Octet input more)) (Refused q r reason)

pub fn progress
      (q : Type) (r : Type) (reader : List Octet → Frame q r) : Prop =
  (input : List Octet) → (item : q) → (rest : List Octet) →
    Equal (Frame q r) (reader input) (Framed q r item rest) →
    Equal Bool (leq_nat (Suc (length Octet rest)) (length Octet input)) True
```

### 1.5 Completion laws

The catalog must supply checked bodies for the following public theorems at
zero new trust, with the exact `trusted_base()` identity set unchanged by
loading the package. The generic framing laws are conditional on the stated
premises, not unconditional claims about arbitrary readers. The equations are
about pure framing results and the pure reply fold, not about transport or
effectful handler equivalence in the presence of I/O failures.

**Fuel adequacy and law 1 (chunking).** `drain_fuel_adequate` lets a caller
compare an explicitly fueled drain to the budget used by `step`. `chunking`
lets a caller combine the results of two reads as if the octets arrived in
one read, without losing a partial item across the split.

```ken
pub theorem drain_fuel_adequate
      (q : Type) (r : Type) (reader : List Octet → Frame q r)
      (p : progress q r reader) (f : Nat) (input : List Octet)
    : Equal Bool (leq_nat (Suc (length Octet input)) f) True →
      Equal (Drained q r)
        (drain q r reader f input)
        (drain q r reader (Suc (length Octet input)) input)

pub theorem chunking
      (q : Type) (r : Type) (reader : List Octet → Frame q r)
      (fs : framed_stable q r reader) (rs : refused_stable q r reader)
      (p : progress q r reader) (xs : List Octet) (ys : List Octet)
    : Equal (Drained q r)
        (resume q r reader (Suc (length Octet (list_append Octet xs ys)))
          (step q r reader (Nil Octet) xs) ys)
        (step q r reader (Nil Octet) (list_append Octet xs ys))
```

**Law 2 (pipelining and reply order).** `pipelining` lets a caller concatenate
already framed items with the next batch when the first read left nothing
pending and did not close. The second batch supplies the ending, including
any held suffix. `replies_append` lets a pure handler process batches in order
with the same final state and ordered replies as processing the joined list.

```ken
pub theorem pipelining
      (q : Type) (r : Type) (reader : List Octet → Frame q r)
      (fs : framed_stable q r reader) (rs : refused_stable q r reader)
      (p : progress q r reader) (xs : List Octet) (ys : List Octet)
      (items : List q) (more : List q) (ending : Ending r)
    : Equal (Drained q r)
        (step q r reader (Nil Octet) xs)
        (MkDrained q r items (Hold r (Nil Octet))) →
      Equal (Drained q r)
        (step q r reader (Nil Octet) ys) (MkDrained q r more ending) →
      Equal (Drained q r)
        (step q r reader (Nil Octet) (list_append Octet xs ys))
        (MkDrained q r (list_append q items more) ending)

pub theorem replies_append
      (s : Type) (q : Type) (answer : s → q → Pair s (List Octet))
      (state : s) (xs : List q) (ys : List q)
    : Equal (Pair s (List (List Octet)))
        (answer_all s q answer state (list_append q xs ys))
        (mk_pair s (List (List Octet))
          (pair_fst s (List (List Octet))
            (answer_all s q answer
              (pair_fst s (List (List Octet)) (answer_all s q answer state xs))
              ys))
          (list_append (List Octet)
            (pair_snd s (List (List Octet)) (answer_all s q answer state xs))
            (pair_snd s (List (List Octet))
              (answer_all s q answer
                (pair_fst s (List (List Octet)) (answer_all s q answer state xs))
                ys))))
```

**Law 3 (refusal closes).** `refusal_closes` lets a caller discard all bytes
after a refusal: appending them cannot add items, change earlier items or
change the refusal. The shell sends only the replies for the preceding items
and the one refusal reply, subject to the send-failure rule in §1.3.

```ken
pub theorem refusal_closes
      (q : Type) (r : Type) (reader : List Octet → Frame q r)
      (fs : framed_stable q r reader) (rs : refused_stable q r reader)
      (p : progress q r reader) (xs : List Octet) (ys : List Octet)
      (items : List q) (reason : r)
    : Equal (Drained q r)
        (step q r reader (Nil Octet) xs)
        (MkDrained q r items (Close r (Some r reason))) →
      Equal (Drained q r)
        (step q r reader (Nil Octet) (list_append Octet xs ys))
        (MkDrained q r items (Close r (Some r reason)))
```

**Law 4 (incomplete holds).** `incomplete_holds` lets a caller defer all work
for a not-yet-framed item and retry with every octet intact. If the reader
reports `Partial` on a strict prefix, there is no item or reply for that
prefix. The theorem needs no reader premise other than that decision.

```ken
pub theorem incomplete_holds
      (q : Type) (r : Type) (reader : List Octet → Frame q r) (input : List Octet)
      (e : Equal (Frame q r) (reader input) (Partial q r))
    : Equal (Drained q r)
        (step q r reader (Nil Octet) input)
        (MkDrained q r (Nil q) (Hold r input))
```

**Checked HTTP instance of law 1.** `split_two_pipelined` lets an HTTP client
recover both requests when one read contains a whole request and a nonempty
strict prefix of the second. Both requests are renderable and within the
same `Allowance`. The second read completes the second request; both sides
of the equation produce the two items in order with `Hold (Nil Octet)`.
The explicit fuel on each drain and on `resume` is `Suc (Suc (Suc f))`.

```ken
pub theorem split_two_pipelined
      (f : Nat) (h : Nat) (bb : Nat) (s1 : Nat) (s2 : Nat)
      (m1 : List Octet) (t1 : List Octet) (fs1 : List Field) (body1 : List Octet)
      (m2 : List Octet) (t2 : List Octet) (fs2 : List Field) (body2 : List Octet)
      (p : Octet) (pre : List Octet) (o : Octet) (post : List Octet)
      (ok1 : request_ok (MkRequest m1 t1 fs1 body1))
      (fits1 : Equal Bool (leq_nat (length Octet body1) bb) True)
      (eh1 : Equal Nat h
        (add s1 (length Octet (render_head (MkRequest m1 t1 fs1 body1)))))
      (ok2 : request_ok (MkRequest m2 t2 fs2 body2))
      (fits2 : Equal Bool (leq_nat (length Octet body2) bb) True)
      (eh2 : Equal Nat h
        (add s2 (length Octet (render_head (MkRequest m2 t2 fs2 body2)))))
      (split : Equal (List Octet)
        (list_append Octet (Cons Octet p pre) (Cons Octet o post))
        (render_request (MkRequest m2 t2 fs2 body2)))
    : Equal (Drained Request Refusal)
        (resume Request Refusal (http1_reader (MkAllowance h bb))
          (Suc (Suc (Suc f)))
          (drain Request Refusal (http1_reader (MkAllowance h bb))
            (Suc (Suc (Suc f)))
            (list_append Octet
              (render_request (MkRequest m1 t1 fs1 body1)) (Cons Octet p pre)))
          (Cons Octet o post))
        (drain Request Refusal (http1_reader (MkAllowance h bb))
          (Suc (Suc (Suc f)))
          (list_append Octet
            (list_append Octet
              (render_request (MkRequest m1 t1 fs1 body1)) (Cons Octet p pre))
            (Cons Octet o post)))
```

### 1.6 Evidence and limits

Architect AC-0 checked `split_two_pipelined` in scratch on `30d3e5d8` (`ken check`,
exit 0, unchanged trusted identities). Dropping the held octets in the
`resume` continuation made that proof fail. This covers one split strictly
inside the second of two pipelined requests at the stated explicit fuel, not
`step`'s fuel adequacy or chunking for arbitrary inputs. The AC-1 contract
probe separately checked the premise definitions and law statement shapes and
proved `incomplete_holds`; replacing its kept input by `Nil` failed to check.
Neither probe constitutes a catalog load, conformance run or endpoint test.
The catalog still owes the proofs of `drain_fuel_adequate`, `chunking`,
`pipelining`, `replies_append` and `refusal_closes`.

This chapter does not assert `framed_stable`, `refused_stable` or `progress`
for `http1_reader` over arbitrary input. The existing HTTP laws used for the
rendered-request boundary (`read_render_request`,
`read_render_incomplete_prefix`, `read_body_over_allowance` and
`read_head_over_allowance`) do not supply those premises for arbitrary octets.
Proving them for that adapter requires a separate HTTP contract. No change to
`Protocol.Http1.Message`, `Capability.Net.Stream` or
`Capability.System.Readiness`, and no new kernel rule, primitive or surface
form, is part of this contract.
