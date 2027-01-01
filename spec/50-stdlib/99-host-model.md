# A pure model of host answers

`Capability.System.HostModel` lets a proof run a `HostIO` action against a
model of files and streams. It does not perform I/O. The host is a parameter
of the proof: it supplies the real, typed answers that the continuations of
the action expect. The model describes those answers and says how the world
changes. A theorem about that run is conditional on `HostAgrees`; neither
this package nor the theorem proves that Linux agrees. That correspondence,
including what bytes a host write delivers, remains a test obligation.

## 1. The world

The first world is for tools that read and report, not a model of path walking
or of Linux. It contains the following ordinary Ken data:

- For a capability number and a byte path, the file seen there or the error
  opening it. Keep the open mode: opening to read and opening for metadata
  need not have the same result. A file supplies its octets, metadata (needed
  by `wc`), and the modeled failures of reading or obtaining metadata. A
  successful open for reading starts at position zero. Reopening a path does
  not reuse the earlier position.
- Live acquisitions keyed by resource kind and number: the file and its
  position or the buffer and its capacity and contents. Allocation and release
  have their own outcomes. A release settles the named acquisition, not all
  openings of its path. Buffer contents are only used where the model has
  supplied them; a successful read puts bytes in precisely its returned span.
- The unread standard input and its next read outcomes. The `-` operands of
  one invocation share this input; opening a named file does not reset it.
- The bytes accepted on standard output and on standard error, separately and
  in order, and the next outcomes of writing to each. Record if any
  undescribed operation was visited, even if it returned no useful value.
  The streams are separate from the files: a write to one changes no file.
  A host on which standard output is one of the files being read does not
  agree with this model, and a theorem says nothing about that run.

The two functions of the model are pure. Both use the **same input world** and
request. The world passed to the continuation is the second function's
result; it is not the world used to compute the first function's answer.

```ken
pub fn says (world : World) (q : HostRequest) : HostReply q
pub fn after (world : World) (q : HostRequest) : World
```

The state representation need not be public. Its observations distinguish
positions, buffer bytes and each stream's accepted bytes. A law that counts
visits or distinguishes their order can instantiate `after` with a world
that also records the sequence of public requests.
Folders, live changes to files and additional operations belong in a later
model: add descriptions for the new requests and preserve the old answers
and transitions on the old world and request domain. A theorem confined to
that domain need not mention the additional state. There is no general
confinement claim about operations outside it.

## 2. Short transfers and errors

The world includes the choices of transfer size and errors, not just a file's
bytes. A read can consume any nonempty prefix of the still-available bytes up
to the effective request, including one octet when more are available. It
advances only by the number returned; unreturned bytes stay available. EOF
and refusal are separate from a successful short read. A positive file read
uses the window capped at the buffer's tail and reports the span, count and
remaining effective budget of `38 §1.7`. A refused transfer does not advance
the position. A window refused by the checked wrapper makes no request; a
zero effective window returns `ReadEof` without a request or an advance.
The finite-input world does not model a terminal's later production after
EOF.

A console write has no public progress count. Model it by successive
acceptances of nonempty prefixes of the unwritten suffix, up to its length.
A choice may be short at any of these steps. On a writable stream, `Ok`
means all the bytes were accepted. An `Err` can leave any already accepted
prefix; no later request delivers the rest of that write. Model the closed or
nonwritable stream's silent `Ok` separately (`36 §2.1`), without appending
bytes for it. A write to standard input is unsupported. Do not turn one
short acceptance into a successful short `ConsoleOp.Write` reply or ask the
program to retry it. The count-returning file-write operations and file
mutation are outside this initial world.

The choices may differ at each request, including on consecutive reads of
the same file. A theorem ranges over all admissible choices in the initial
world, not only fixed-size chunks or complete writes. It may prove that an
observation is independent of some choices; it must not assume this when the
choice can affect the result, for example an error after a written prefix.

Every value of `World` is admissible, so that a theorem needs no further
premise about it: `says` brings a stored choice into the range that this
section allows, for example a transfer size of zero or one beyond the
octets that are left. The number of a successful acquisition is not live
in the world in which it was asked for, so that two live resources of one
kind never share a number.

## 3. The one-way description of an action

The prelude supplies ordinary checked definitions and proofs, exported
through this one package, not additional floor identities. The world and its
rules are defined in the catalog, not in the prelude. `HostRequest` is public
data, and `HostReply` is a type family on those data. Neither is the operation
or the response signature of `HostIO` itself. A `HostRequest` cannot be
inserted as a private visit into a `HostIO` action.

The host parameter `HostAnswers a w` takes a world of type `w` and an actual
operation, returning the answer at that operation's actual response type.
The operation and its response family stay private. `HostAgrees` says: for
every world and every actual operation, describe the operation as `q` and
describe the host's actual answer at `HostReply q`; the latter equals
`says world q`. This is a proposition, not a mechanism for getting the actual
answer back from `says`.

The description uses two supplied functions:
`number : (k : ResourceKind) → Resource k → Nat` and
`cap_number : Cap a → Nat`. Theorems quantify over them. Numerical agreement
does not imply equality of handles or capabilities. `span_told` gives a
span's origin number, start and budget; `buffer_told` gives the buffer number
and capacity. Neither returns a raw resource. No description or world lookup
constructs a handle, projects a raw span origin, exposes a private operation
for matching, or grants authority. In particular there is no public inverse
from a number or a request to the private value described.

`run_host` is an ordinary structural fold of the existing interaction tree
(`36 §2.1`, with the state-passing motive of `36 §4.2`). Its public signature
and the agreement premise have the following form:

```ken
pub fn run_host
      (a : Auth) (w : Type) (r : Type)
      (number : (k : ResourceKind) → Resource k → Nat)
      (cap_number : Cap a → Nat) (host : HostAnswers a w)
      (after : w → HostRequest → w)
      (world : w) (action : HostIO a r) : Prod r w

pub fn HostAgrees
      (a : Auth) (w : Type)
      (number : (k : ResourceKind) → Resource k → Nat)
      (cap_number : Cap a → Nat) (host : HostAnswers a w)
      (says : w → (q : HostRequest) → HostReply q) : Prop
```

A return pairs its value with the current world. At a visit, ask the host
at the current world, pass the **actual** answer to the continuation, and
run that subtree at `after world q`. In the eliminator the child at that
answer has the recursive result; there is no fuel, timeout, or default
result for running out of steps. The fold does not call the real host and
does not need a proof of `HostAgrees` to compute. Such a proof is needed to
reason using `says`. This fold is separate from the bounded `repeat_turns`
that a program may use to build an action.

### 3.1 Initial request set

The table specifies which actual requests are described for `cat`, `wc`
and `head`, and the information retained. Constructor names are interface
names, not the private operation names; the displayed arguments give their
order. All counts and error payloads survive the description without loss.

| Public request and arguments | Dependent public reply |
|---|---|
| `AskOpen` capability number, `Bytes` path, `ResourceOpenMode` | `Result FileError Nat` |
| `AskBuffer` requested capacity (`Int`) | `Result ResourceError Nat` |
| `AskReadNext` file number, buffer number, start (`Int`), effective length (`Int`) | `Result ResourceError` of described read progress |
| `AskFreeze` buffer number, start (`Int`), length (`Int`), span origin number | `Result ResourceError Bytes` |
| `AskMetadata` file number | `Result ResourceError FileMetadata` |
| `AskClose` `ResourceKind`, resource number (bracket settlement) | `Result ResourceError Unit` |
| `AskConsole` `ConsoleOp` | `console_resp op` for that operation |
| `AskOther` | `Unit` |

A described read progress is EOF, or a span description with the count and
the remaining budget. The count is given by its predecessor
(`transfer_count_predecessor`), so that a read of zero octets cannot be
written down. The description does not contain a `BufferSpan` or manufacture
a `TransferCount` for the program. The successful freeze describes the bytes
in the returned span, not the entire buffer. The described open or
allocation retains the error or the number of the returned resource. A
close retains its complete error, if any. In particular `Closed` is not
rewritten to success in a description; the bracket does its own settlement.

Only `ConsoleOp.Read` and `ConsoleOp.Write` are described by `AskConsole`
in this first set. `Flush` and `IsTerminal` are described by `AskOther`,
as are all operations of the clock, of entropy and of `FS` that the table
does not list.

Console input and writes, a read-mode open, buffer allocation, one in-order
read, freeze and bracket settlement account for the copying paths. `wc`
also opens in metadata mode, obtains metadata on the resulting handle,
and settles that bracket; file length does not have to be guessed from a
read. No directory walk, file change, or acquisition of a standard stream
as an FS handle is needed by these tool paths. `AskClose` describes the
actual bracket settlement, not an explicit release with a different rule.

### 3.2 Request determines the reply type

The reply has type `HostReply q` at the request in hand. An open answer
must be a `Result FileError Nat`, not a write-progress answer or a bare
count. The same model that returns a numbered success for open and data for
read must type-check; replacing only the open branch by the well-typed
reply of a read must fail at that branch, before any theorem assumes
agreement. A number inside `Ok` still has to be realizable as a resource
number; dependent reply typing alone cannot prove that.

### 3.3 Descriptions preserve the answer

For a described operation, preserve its constructor, arguments, response
alternative and all payload information, replacing opaque handles and
capabilities by their numbers. Preserve the two buffer numbers on freeze
independently, even when they differ. Preserve the difference between a
short positive read, EOF and refusal, and between all error payloads.
The returned span's origin, start and budget and the count's remaining
budget are part of the reply, not facts inferred from an untrusted
integer. The length that a freeze asks for is the span's budget as an
`Int` (`told_length`), and a client can prove that from the span's
description. `AskOther` is the explicit exception below.

### 3.4 Agreement has a witness

Agreement must be shown to be satisfiable for **every** model, not only for
one chosen in a test: the model that a tool's theorem uses is defined in the
catalog, where the private operations cannot be named. An elaborator unit
test therefore constructs a host and proves that it agrees, for every world
type `w` and every `says : w → (q : HostRequest) → HostReply q`, from these
inputs:

- `hold : (k : ResourceKind) → Nat → Resource k`, with a proof that
  `number k (hold k n)` equals `n` for every `k` and `n`;
- `other : HostAnswers a w`, which answers the undescribed operations.
  Their description is `Unit` regardless of those answers.

The host returns a modeled error as it is, `hold` of the number for a
successful open or allocation, and for a positive read a span and a count
built, inside the test's private scope, from the described origin, bounds
and count. This is a checked construction from input values, not a new
trusted primitive, an axiom, or a public inverse to the description. It
covers every world and every operation.

The construction is possible only if every value of `HostReply q` describes
some actual answer. A reply type that can hold a value which no actual
answer has, such as a positive read of zero octets, is wrong: a model that
used the value would have no agreeing host, and every theorem about it
would hold without saying anything.

A host that returns, for a successful open, a held handle with a
**different** number must fail the same proof. So must one that returns the
effective length as the count of a read for which the model says a smaller
one.

The host stays in the test. No public definition of this package yields a
`HostAnswers`, also not from `hold`: with one, a program could run
`readNext` without the host and keep a `BufferSpan` for octets that nobody
read. The inputs are premises; there is no claim that every numbering has
a `hold`.

### 3.5 Undescribed operations are visible as such

`AskOther` says nothing about the actual answer or effect, not even that
files or streams were unchanged. Its `Unit` reply is only a placeholder.
`after` records that it occurred; the indicator is not cleared by any later
request. A tool theorem starts with no such visit recorded and proves that
none was recorded at the end. A proof of equality of the placeholder
replies is not evidence of no visit, or permission to interpret an
undescribed request as a no-op. At the boundary to a real execution, any
claim about an operation not described here needs a separate contract.

## 4. Completion laws

The package is complete when the following equations have kernel-checked
proofs with no new trusted-base entries, with the private-operation proofs
provided by the checked prelude and exported by the package. These are
observations of `run_host` (a result **and** a final world), not tests about
the spelling of wrapper bodies. Private constructors are used only where
the prelude already knows them. The public laws accept real resources and
proofs about their descriptions, never request a way to mint them.

Prelude laws:

- `run_host_pure`: `host_pure` returns the given value and the input world,
  with no visit. A caller can introduce a pure result without accounting for
  an extra host step.
- `run_host_bind`: run the first action, then run the continuation of the
  first result at the world it left. A caller can compose two actions even
  when the second request's answer depends on the first transition.
- `first_answer_agrees`: under `HostAgrees`, a return has no first visit;
  at the first visit the described answer is `says world q` and the
  continuation is taken in `after world q`. The public specialization to a
  one-visit wrapper must not require the caller to name the private
  operation or its response family. It relates the wrapper's actual visit
  and answer to their descriptions, not an independent value chosen for
  the proof. This is the bridge for the catalog wrapper laws below.
- `run_host_with_resource`: in the open-error case, return that outer
  `FileError` and the world after the open, without running the body or
  settling a handle. If `says world q` is `Ok k`, the body runs on the
  actual file handle in `after world q`. To conclude equality with a
  proposed final pair, prove that pair for every file handle numbered `k`,
  after settling its body's result. The law does not pick a representative
  handle by number or demand the body agree on distinct numbers.
- `run_host_with_buffer`: the same two cases for `AskBuffer`, with an outer
  `ResourceError`. The success premise ranges over the real buffer handles
  described by `k` and the requested capacity. A client can scope a buffer
  around the whole copy, regardless of how many reads it contains.
- `run_host_read_next`: an admitted **positive** in-order read visits
  `AskReadNext` exactly once. Its described result equals `says` there and
  the world is `after` there. The invalid and zero-effective window arms
  leave the world alone. This law lets a client distinguish a short positive
  read from EOF without assuming the full request was met. It is a
  prelude law because the decision about the window stands in the private
  body of `readNext`. `read_window` is that decision in public words.

For both brackets, the public calculation `settled` uses `AskClose` of the
bracket's kind and number in the **body's final world**. It consults `says`
there and returns the world from `after` there. The body outcome and that
reply give the existing `ResourceBracketResult` distinction (`38 §1.11.2`
and `§1.13`): keep the successful value or body error on successful
settlement (including `Closed`); distinguish
release error alone from a body error with release error. A successful
acquisition always makes the settlement visit after the body returns, even
when the body returned an error. Refusal to acquire cannot make that visit.

Catalog laws, using those equations and the checked definitions of the
wrappers:

- `run_host_span_bytes`: `spanBytes` visits `AskFreeze` once with the actual
  buffer/span descriptions, returns its reply, and leaves the specified
  world. `readNextChunk` uses this visit only on `ReadSome`: EOF or a read
  refusal does not freeze. A client can therefore prove which octets a
  copy step was given, also when the freeze fails.
- `run_host_console_write`: an explicit console write visits
  `AskConsole (ConsoleOp.Write stream bytes)` once. It returns the exact
  typed reply and state from that step, including the accepted prefix on
  a failure. A caller that skips an empty write using `host_pure` emits no
  request. The analogous equation for `ConsoleOp.Read` gives the one
  `readStdinUpTo` input reply and its consumed prefix on a positive request.
- `run_host_repeat_turns`: at zero doublings run one step. At `Suc half`,
  run the loop for `half`, and then, only on `Again`, run it for `half` with
  both the returned program state and the reached world. `Done` returns
  immediately and no extra visit is made. If all turns say `Again`, the
  result is `Again` with the state after exactly `2^doublings` turns. A
  step can visit zero, one or many times; the law does not equate a turn
  with a visit. It lets a fold consume a sequence of modeled replies in
  order and prove the final world without unfolding the entire loop.

A changed equation must be observable on the same input. Use an initially
nontrivial world for purity; a second action whose reply depends on the
first action's state change for bind; distinguish a refused acquire from a
body error followed by a failed close; distinguish a short read from an
empty result and verify exactly the span frozen; distinguish two writes
with the same `Err` but different accepted prefixes. For `repeat_turns`,
use a `Done` before the bound with a distinct reply waiting afterward, and
an all-`Again` control at the same bound. An unexpected visit or wrong state
must be visible even when the return value alone would still agree.

## 5. The theorem for `cat`

The target is the action built by the checked `main` of `examples/cat`, not a
second action supplied by the proof's caller. `CatObservation` consists of
stdout octets, stderr octets, `ExitCode`, and the undescribed-visit indicator.
`cat_observe` takes these from the result and final world, not from a log of
attempted writes. Its stream fields are the accepted octets added by this
invocation, excluding any prior bytes in the initial world. `cat_expected`
is a **specified pure calculation**, not another invocation
of `main` or `run_host`, and sets the undescribed-visit indicator to false.
It uses the argument bytes in `input`, the authority as described by
`cap_number`, and the initial world with its choices. The following is the
required Ken statement; it is not an assumed theorem or a supplied proof:

```ken
pub theorem cat_agrees
      (number : (k : ResourceKind) → Resource k → Nat)
      (cap_number : Cap ReadOnly → Nat)
      (host : HostAnswers ReadOnly World)
      (agrees : HostAgrees ReadOnly World number cap_number host says)
      (input : ProcessInput) (caps : ProgramCaps ReadOnly)
      (initial : World) (clean : Equal Bool (other_visited initial) False)
  : Equal CatObservation
      (cat_observe
        initial
        (run_host ReadOnly World ExitCode number cap_number host after
          initial (main input caps)))
      (cat_expected input (cat_cap_number cap_number caps) initial)
```

Here `other_visited` is the world's indicator and `cat_cap_number` applies
`cap_number` to the capability inside `caps`; it does not resolve or mint a
capability. To calculate the expected observation:

1. Interpret the operands and options in order. An argument refusal gives
   its diagnostic and failure status without reading input; help and version
   take the text-output path. With no file operands the run uses standard
   input. Each `-` continues from its position; each named operand starts at
   the beginning of a separately opened file.
2. In the run case account for the buffer bracket. Take admitted input
   prefixes in order and pass them through the pure rendering rules, carrying
   the cursor across reads and operands (`85` for visible octets). Plain mode
   emits exactly the successful input bytes before errors. Finish any held
   rendering byte after the last operand if the program reaches that point.
   Account for the loop bound: `Again` at exhaustion reports `File too large`,
   not EOF or a successful copy.
3. Append only the bytes accepted for each output or report, following the
   world's write outcomes. An ordinary operand failure reports the quoted
   operand and cause and makes the final status a failure, without restarting
   the renderer. An output failure stops copying; broken pipe takes the
   failure exit without the usual write-error message. A report can itself
   be refused or partially accepted. File close failure is reported only
   when no earlier error for that file takes precedence; buffer allocation
   and settlement failures use their own diagnostics. `95` supplies the
   reason bytes; the program supplies the `cat: ` framing, operand quoting
   and LF. In a copying invocation that reaches EOF on each operand within
   the bound, with successful acquisition and settlement and all writes
   delivered, the observation has the rendered input, no new stderr bytes
   and `ExitCode.Success`.

This statement covers arbitrary operands, errors and admissible transfer
choices in the stated world. It is not a process termination, blocking or
signal theorem about Linux, nor a theorem of GNU equivalence. The checked
prelude description and fold belong to `LANG-HOST-ANSWERS-DESCRIBED`; the
world and catalog laws belong to `CAT-HOST-MODEL`. The statement here does
not claim that either implementation or the `cat` proof has landed.
