# Host model contract — seed cases

Format: `../../README.md`.
Spec: `spec/50-stdlib/99-host-model.md` at exact tip
`ce3693f42d3859d790444917ae1fba88aa322647`.
Frames: `docs/program/issues/SPEC-HOST-MODEL.md`,
`docs/program/issues/APP-COREUTILS-CAT-IS-PROVED.md`, and
`docs/program/issues/CAT-HOST-MODEL-OPENING-THAT-CHANGES-A-FILE.md`.
Architect rulings: `evt_147vpgqwvd`, `evt_2a1s44p854gxs`,
`evt_5xwbezm69n2xp`, and `evt_6fmez36ecq23k`.
Steward directions: `evt_4crf0edep0zb5` and `evt_4z853pz062p5b`.
CV routing: `evt_3thqpzbcp36qt`.

Scope: the first `Capability.System.HostModel` contract, §§1–5. These are
structured behavior expectations for model transitions and whole-program
observations. Laws comparing actual answers with `says` require `HostAgrees`;
the fold itself does not. The two §5 theorems do not claim Linux agreement,
process termination, blocking, signal behavior, or GNU equivalence.

The cases use `promise class: durable invariant` except the three fixed
`cat` observations, which are `normative compatibility vector` cases. Each paired
negative changes only the named property and retains its positive control.

## World and short transfers

### stdlib/host-model/world-keeps-file-and-stream-observations-separate

- spec: §1, §3.5 and §5.
- promise class: durable invariant.
- given: start with no open handles and `other_visited` false. The world has
  `file` containing `b"A"`, standard input `b"B"`, prior stdout `b"prior:"`
  and prior stderr `b"old-error"`. Reads, allocations and releases succeed;
  writes are delivered. Run the checked `cat` action on `file`, `file`, `-`,
  and `-`.
- expect: each file open starts at position zero; the two `-` operands share
  standard input, so only the first consumes `b"B"`. Final stdout is
  `b"prior:AAB"`, and final stderr remains `b"old-error"`. No file or buffer
  remains open, `other_visited` remains false, and stream writes do not
  change the file.
- why: the world keeps path lookup, live acquisition state, stdin position,
  stdout and stderr as distinct observations. A world that aliases output
  with a read file is outside this model and cannot satisfy this theorem.

### stdlib/host-model/resource-numbers-identify-live-acquisitions

- spec: §§1–2 and §3.
- promise class: durable invariant.
- given: acquire two resources of one kind while the first remains live;
  reopen the same file path after closing the first acquisition.
- expect: the two live resources have distinct numbers. Reopening starts a
  new acquisition at position zero; settlement applies to that acquisition,
  not every open of the path. The theorem compares supplied numbers, not
  opaque handles or capabilities.
- why: the number of a successful acquisition is not live in the world where
  it is requested, so two live resources of one kind do not share a number.

### stdlib/host-model/read-choices-stay-within-positive-progress

- spec: §§2, 3.1 and 3.4.
- promise class: durable invariant.
- given: a requested read window larger than the buffer tail, with bytes
  available, plus worlds whose stored choices are zero and greater than the
  bytes left. Include two consecutive reads with different positive prefix
  sizes, EOF, and a refused transfer.
- expect: the effective request is capped at the buffer tail. Every
  `ReadSome` count is positive and within both that request and available
  bytes; exactly those returned bytes are placed in the buffer span, and the
  remaining budget agrees with the count. A refusal leaves file position
  unchanged. Zero-effective and invalid windows make no request; zero
  effective returns `ReadEof`. Every `World` is admitted without another
  premise: `says` maps stored choices into allowed outcomes.
- why: a positive read is a nonempty prefix, and its count cannot claim
  bytes that were not available or requested. Different consecutive prefix
  sizes distinguish per-request choices from a fixed chunk assumption.

### stdlib/host-model/console-write-records-accepted-prefix

- spec: §§2 and 4, `run_host_console_write`.
- promise class: durable invariant.
- given: a write delivered by successive short acceptances ending in `Ok`;
  a second write whose stream accepts a prefix and then returns `Err`; a
  same-error control with a different accepted prefix; and a closed or
  nonwritable stream with the specified silent `Ok`.
- expect: the world records each accepted prefix in order. A writable-stream
  `Ok` means all bytes were accepted. After `Err`, no later request delivers
  the unwritten suffix. The closed or nonwritable stream may return silent
  `Ok` without appending bytes. One short acceptance is not a successful
  short reply and is not retried by the program. Writing to stdin is
  unsupported.
- why: equal error variants do not determine equal output; the accepted
  prefix is part of the observation. The prefix-different pair catches a
  model that records only attempted writes or treats `Err` as zero progress.

### stdlib/host-model/initial-requests-cover-cat-wc-and-head

- spec: §3.1 and §3.5.
- promise class: durable invariant.
- given: the copying paths for `cat` and `head`, and the metadata path for
  `wc`, with their required opens, reads, freezes, metadata query, console
  operations, and bracket settlements.
- expect: read-mode open, buffer allocation, in-order read, freeze, close,
  console `Read` and `Write`, and metadata-mode open plus `AskMetadata` are
  described by their table rows. `AskClose` is bracket settlement. The
  listed paths need no directory walk, file change, or standard stream
  acquired as an `FS` handle. `Flush`, `IsTerminal`, and unlisted clock,
  entropy, and `FS` operations use `AskOther`.
- why: the request set is the least described set for these tools; an
  unlisted operation is not silently treated as an identity transition.

## Request and answer descriptions

### stdlib/host-model/reply-type-is-determined-by-request

- spec: §3.2.
- promise class: durable invariant.
- given: a model with a valid `AskOpen` answer and a valid `AskReadNext`
  answer. In the negative arm, replace only the open branch with the
  well-typed read reply.
- expect: the valid model type-checks. The replacement is rejected at the
  open branch because its reply must have type `HostReply` for `AskOpen`,
  namely `Result FileError Nat`; rejection occurs before any agreement
  theorem is assumed.
- why: the positive arm rules out a broken fixture or missing request
  binding. The negative changes only the dependent reply type, so another
  unrelated error is not the promised discriminator.

### stdlib/host-model/descriptions-preserve-request-and-answer-data

- spec: §3.1 and §3.3.
- promise class: durable invariant.
- given: one path opened in read and metadata modes with distinct answers;
  distinct capability numbers; open, read, metadata, allocation, freeze and
  close errors; a positive short read with nonzero start, origin, count and
  remaining budget; and a freeze whose buffer number differs from its span
  origin number.
- expect: `says` and `after` use the same input world and request. Each
  request preserves its constructor and arguments, and each reply preserves
  its alternative and payload. The read description retains the returned
  span's origin, start and budget, positive count and remaining budget.
  Freeze retains its two buffer numbers independently. All `FileError` and
  `ResourceError` payloads, including `Closed`, remain unchanged. Console
  replies retain their operation's dependent type. `AskOther` alone describes
  its answer as `Unit`.
- why: replacing only handle and capability identity with supplied numbers
  must not lose other information. The non-equal freeze numbers and short
  count catch a description that infers fields from one number or the
  effective length.

### stdlib/host-model/freeze-length-is-the-described-budget

- spec: §3.3, `told_length`.
- promise class: durable invariant.
- given: a real span whose description is an origin, a start and a budget.
  The origin, the start and the budget are parameters of the theorem. Beside
  it stand the closed budgets zero and three, and the two wrong lengths of
  the successor of the span's budget and of no octets for the budget three.
- expect: a client proves, from the equality between `span_told` and that
  description alone, that the length for which a freeze of the span asks is
  `told_length` of the budget, added to zero. For the closed budgets
  `told_length` is zero and three. Each of the two wrong lengths is refused.
- why: the request of a freeze holds an `Int` and the description of a read
  holds a `Nat`. A law that leaves the span's own length in the request also
  holds where nothing joins the two. The wrong lengths catch a conversion
  that is off by one or that forgets the budget.

### stdlib/host-model/agreement-witness-covers-every-model

- spec: §§3.4 and 3.5.
- promise class: durable invariant.
- given: the elaborator unit test is parameterized over every world type
  `w` and every `says : w → (q : HostRequest) → HostReply q`. It receives
  `hold` and a proof that `number k (hold k n) = n` for every kind and
  number, plus `other : HostAnswers a w` for undescribed operations.
  Instantiate it with a model that exercises successful open and buffer
  allocation, a positive short read, freeze, and settlement.
- expect: the test constructs a host privately and proves `HostAgrees` for
  every world and actual operation, not just the selected run or a model
  chosen for the test. Modeled errors are returned unchanged; successful
  acquisitions use `hold`; positive read spans and counts are built in the
  test's private scope from the described origin, bounds and count. The
  description of every `other` answer is `Unit`.
- why: a witness for one convenient `says` does not establish that the
  catalog's model has a meaningful agreement premise. The test's positive
  acquisitions keep the witness from passing only on all-error worlds.

### stdlib/host-model/public-interface-does-not-yield-hostanswers

- spec: §§3 and 3.4.
- promise class: durable invariant.
- given: use the compiler's public client view of the package exports. A
  client has `hold`, its number proof, and `cap_number`, but no
  `HostAnswers`. The elaborator test also constructs the witness inside its
  private scope.
- expect: no public result type yields `HostAnswers`, directly or nested;
  `hold` yields handles only. A client cannot name a private operation or
  insert a `HostRequest` as a private `HostIO` visit. No public inverse maps a
  number or request back to a private value. The description helpers expose
  numbers and bounds, not raw handles, raw span origins, or authority.
  The private test can construct the checked witness from `hold` and
  `other`; neither construction path is a public function.
- why: `hold` supplies real handles, not a host. A public host maker would
  let a program run `readNext` without its supplied host.

### stdlib/host-model/agreement-witness-rejects-wrong-open-number

- spec: §3.4.
- promise class: durable invariant.
- given: use the same `w`, `says`, `hold`, and number proof as the accepted
  witness, with a successful open described as `Ok k`. In the negative arm,
  return a held file handle numbered `k2` where `k2` differs from `k`; keep
  all other answers unchanged.
- expect: the correct held file handle numbered `k` proves agreement. The
  wrong-number candidate cannot prove that same agreement because describing
  its actual handle yields `k2`, not the model's `k`.
- why: the controlled pair changes only the returned handle's number. This
  does not claim that no different host could agree with the model.

### stdlib/host-model/agreement-witness-rejects-effective-length-count

- spec: §3.4.
- promise class: durable invariant.
- given: an admitted read with effective length four whose model describes a
  positive short read of two octets. Compare the correct host count of two
  with a candidate that returns the effective length four; keep the span and
  all other answers fixed.
- expect: the correct witness proves the described answer. The effective-
  length candidate fails the same agreement proof because its actual count
  differs from the model's two.
- why: the pair isolates count preservation. It catches an implementation
  that substitutes the request length for the count actually returned.

### stdlib/host-model/positive-read-count-excludes-zero

- spec: §§3.1 and 3.4.
- promise class: durable invariant.
- given: attempt to describe a positive read whose count is zero, then use a
  positive count represented by `transfer_count_predecessor`.
- expect: no `HostReply` value represents a positive read of zero octets.
  The predecessor-based positive count is expressible and usable by the
  agreeing-host construction.
- why: if zero were expressible, the model could name a positive read for
  which no actual span and count exist; `HostAgrees` could then be vacuous.

### stdlib/host-model/ask-other-is-sticky-and-not-a-no-op

- spec: §§3.1, 3.5 and 5.
- promise class: durable invariant.
- given: start with `other_visited` false, make an undescribed operation
  (`Flush`, `IsTerminal`, or an unlisted `FS` operation), then make a
  described console write.
- expect: the undescribed operation is described by `AskOther` with `Unit`,
  and `after` sets the indicator. The later described request does not clear
  it. Equality of `Unit` replies does not establish that the operation had
  no effect. A tool theorem that promises no undescribed visit cannot pass
  for this run.
- why: the sticky indicator makes the absence claim observable. It is not a
  claim that the undescribed operation preserved files or streams.

### stdlib/host-model/an-opening-that-can-change-a-file-is-visible

- spec: §§1 and 3.5; `spec/30-surface/38-ffi-io.md` §1.3.1.
- promise class: durable invariant.
- given: a host satisfying `HostAgrees`, any world, and a program that opens
  one path with `withResource`, does nothing with the handle and returns.
  The mode is `ResourceWriteCreate` with each `CreatePolicy`, and in the
  control arm `ResourceRead`, `ResourceMetadata` or `ResourceWriteExisting`.
  The world answers the opening with a file in one arm and with a
  `FileError` in the other.
- expect: with `ResourceWriteCreate` the indicator is set in the last world,
  for every policy and for both answers. With each of the other three modes
  it is what it was in the initial world. The proof that the indicator
  stayed as it was checks for the control modes and is refused for
  `ResourceWriteCreate`.
- why: with `CreatePolicy.CreateOrTruncate` the opening alone empties an
  existing file, and with every policy it can create a missing one. A model
  that treats all modes alike proves of such a program that nothing outside
  the description was visited. The control arm keeps a model that sets the
  indicator at every opening from passing.

## Completion laws

### stdlib/host-model/package-laws-add-no-trusted-base-entries

- spec: §§3–4.
- promise class: durable invariant.
- given: the package's checked prelude definitions and all completion-law
  proofs, including the private-operation equations.
- expect: the equations kernel-check as ordinary definitions and proofs, with
  no new trusted-base entries and no new floor identities. Replacing one
  completion proof with an axiom changes the trusted-base delta and does not
  satisfy the contract.
- why: the model and its laws extend checked definitions, not the trusted
  base; the negative distinguishes proof from an assumed law.

### stdlib/host-model/run-host-fold-uses-answer-and-transition

- spec: §3.
- promise class: durable invariant.
- given: a finite action tree built inside the existing private-operation
  scope, whose first visit's actual host answer selects a continuation. Its
  next reply differs between the input world and the first visit's `after`
  world. Do not supply a proof of `HostAgrees`.
- expect: `run_host` uses the supplied host, passes its actual answer to the
  continuation, and runs that child at `after world q`; it does not call the
  real host. It finishes by structural recursion, with no fuel, timeout, or
  default result for an unfinished tree.
- why: the changed second reply distinguishes the required fold from one
  that ignores the actual answer or uses a stale world.

### stdlib/host-model/run-host-pure-preserves-world

- spec: §4, `run_host_pure`.
- promise class: durable invariant.
- given: `host_pure` applied to a value and an initially nontrivial world
  with distinct positions, buffer bytes, and stream contents.
- expect: the result contains the given value and the unchanged world; no
  host visit occurs.
- why: the nontrivial world distinguishes preserving the input state from
  resetting it to a default world.

### stdlib/host-model/run-host-bind-threads-the-world

- spec: §4, `run_host_bind`.
- promise class: durable invariant.
- given: a first action that changes a described stream in the world, then a
  continuation whose reply is different depending on whether it sees that
  change.
- expect: the continuation runs at the first action's final world and the
  final result and world match the sequential composition. A mutant that
  starts the continuation from the initial world yields the distinct
  control result.
- why: the continuation's response depends on the transition, so returning
  the same final value by coincidence cannot hide a stale-world bind.

### stdlib/host-model/first-answer-agrees-with-actual-visit

- spec: §4, `first_answer_agrees`.
- promise class: durable invariant.
- given: under `HostAgrees`, run a one-visit metadata or console wrapper
  whose actual request, host answer and transition are all observable.
- expect: a return has no first visit. At a visit, the wrapper's actual
  answer is described as `says world q`, and its continuation runs in
  `after world q`. The proof does not name a private operation or substitute
  an independent answer.
- why: the observable pair is the wrapper's actual answer and the model's
  described answer; a proof about a separately chosen value is not this
  bridge.

### stdlib/host-model/with-resource-law-covers-open-and-body

- spec: §4, `run_host_with_resource`.
- promise class: durable invariant.
- given: one open refusal and one successful open with a body that makes a
  visible world change. For success, quantify the body premise over every
  real file handle numbered by the successful reply.
- expect: refusal returns the outer `FileError` after the open transition,
  without running the body or closing. Success runs the body on the actual
  handle in the post-open world and settles that acquisition after the body.
- why: refused acquisition and successful acquisition differ at the point
  where a body and close become reachable; the control makes both branches
  observable.

### stdlib/host-model/with-buffer-law-covers-allocation-and-body

- spec: §4, `run_host_with_buffer`.
- promise class: durable invariant.
- given: one buffer allocation refusal and one successful allocation with a
  body that makes a visible world change. For success, quantify the body
  premise over every real buffer handle with the described number and
  requested capacity.
- expect: refusal returns the outer `ResourceError` without body or
  settlement. Success runs the body on the actual buffer in the post-
  allocation world and settles that acquisition after the body.
- why: the cases distinguish allocation failure from a body or release
  failure and do not assume that a number constructs a buffer.

### stdlib/host-model/settled-uses-body-world-and-preserves-outcomes

- spec: §4, both bracket laws and `settled`.
- promise class: durable invariant.
- given: a successful acquisition, a body error, and an `AskClose` answer
  chosen from the body's final world. Include successful settlement,
  release-error-only, and body-error-plus-release-error outcomes; use
  `Closed` as a close answer in one successful-settlement arm.
- expect: settlement asks for the bracket's kind and number in the body's
  final world, then applies the specified `ResourceBracketResult` cases.
  Successful settlement preserves the body result, including the `Closed`
  case. A release error alone differs from a body error combined with a
  release error. A successful acquisition settles even after body error;
  refused acquisition does not settle.
- why: this pair distinguishes the body's result from the release result
  and catches a close computed from the initial or post-acquire world.

### stdlib/host-model/read-next-is-one-positive-request

- spec: §4 prelude laws, `run_host_read_next`.
- promise class: durable invariant.
- given: an admitted positive in-order window, an invalid window, and a
  zero-effective window, each with distinguishable next world observations.
- expect: the positive read makes exactly one `AskReadNext`, returns its
  described short-read result, and leaves `after world q`. The invalid and
  zero-effective arms make no request and leave the world unchanged; the
  zero-effective arm returns `ReadEof`.
- why: the observation counts requests and checks world transition, not only
  the returned result. A duplicated read or a request on a rejected window
  changes the same input's world.

### stdlib/host-model/span-bytes-freezes-only-the-returned-span

- spec: §4, `run_host_span_bytes`.
- promise class: durable invariant.
- given: `readNextChunk` on a positive short read, EOF, and read refusal.
  In the positive arm use distinct buffer and span-origin numbers; include
  a freeze refusal control.
- expect: `spanBytes` makes one `AskFreeze` with the actual descriptions
  and returns its exact reply and world. `readNextChunk` freezes only after
  `ReadSome`; EOF and read refusal make no freeze. A successful freeze
  exposes only bytes in the returned span, not the whole buffer.
- why: the positive short-read and EOF pair catches a freeze triggered by
  the wrong read result; distinct numbers catch a collapsed buffer/origin.

### stdlib/host-model/console-read-and-write-laws

- spec: §4, `run_host_console_write` and the analogous `ConsoleOp.Read`
  equation.
- promise class: durable invariant.
- given: a nonempty output write, an empty write skipped with `host_pure`,
  and a positive stdin read with a consumed prefix.
- expect: an explicit write makes one typed `AskConsole (ConsoleOp.Write)`
  visit and returns its exact reply and transition. A skipped empty write
  makes no request. A positive `readStdinUpTo` makes one
  `ConsoleOp.Read` visit and consumes exactly the described prefix.
- why: the same input distinguishes explicit requests from pure skips and
  checks both output and input response families.

### stdlib/host-model/repeat-turns-follows-state-and-bound

- spec: §4, `run_host_repeat_turns`.
- promise class: durable invariant.
- given: at zero doublings, a step returns once; another run returns `Done`
  before its bound while a distinct reply is available afterward. A control
  run returns `Again` for every turn at the same bound. Steps may make zero,
  one, or multiple host visits.
- expect: zero doublings runs one step. `Done` returns immediately without
  consuming the waiting reply. The all-`Again` run returns `Again` with the
  state after exactly `2^doublings` turns. Each recursive half starts from
  the prior half's returned state and world; a turn is not one visit.
- why: the queued reply makes an extra turn observable, while the all-Again
  control distinguishes early return from an incorrect short bound.

## Whole-program observations

The two theorem cases cover a successful run and an open error. The
broken-pipe case is a separate fixed observation of one run; §5 makes no
general theorem claim after a refused write. Host-level accepted-prefix
semantics remain covered by `console-write-records-accepted-prefix`.

### stdlib/host-model/cat-copy-observes-accepted-output

- spec: §5 `prints_every_operand` and `success_means_all_was_printed`, with
  §§1–4.
- promise class: normative compatibility vector.
- given: a host satisfying `HostAgrees` and an initial world with no open
  handles, stdout `b"prior-out"`, stderr `b"prior-err"`, and
  `other_visited` false. Plain `cat` reads a named file containing `b"abc"`
  in positive short prefixes,
  settles resources successfully, and all output writes are delivered.
- expect: final stdout is `b"prior-outabc"`; final stderr is
  `b"prior-err"`; the exit is `ExitCode.Success`; no file or buffer remains
  open; and `other_visited` remains false. These are final-world
  observations, including the prior stream contents.
- why: the case observes the checked `main` result and final world, not a
  log of attempted writes or a second execution of the program.

### stdlib/host-model/cat-open-error-observes-diagnostic

- spec: §5 `prints_every_operand`, §3.5,
  `spec/50-stdlib/95-error-text.md` §2, and
  `spec/50-stdlib/87-shell-escape-quoting.md` §2.
- promise class: normative compatibility vector.
- given: a host satisfying `HostAgrees`; operands are `b"missing"` then
  `b"good"`. Opening `missing` returns `FileError` with `IOError.NotFound`;
  `good` contains `b"ok"` and reads, allocations and releases succeed.
  Writes are delivered; the initial world has no open handles and streams
  `b"prior-out"` and `b"prior-err"`; `other_visited` is false.
- expect: final stdout is `b"prior-outok"`; final stderr is
  `b"prior-errcat: missing: No such file or directory\n"`; the exit is
  `ExitCode.Failure 1`; no file or buffer remains open; and
  `other_visited` is false. The failed open runs no body or settlement, and
  the later operand is still printed.
- why: `95 §2` supplies the reason bytes, and `87 §2` leaves `missing`
  unquoted. `cat` supplies the `cat: ` framing and LF; this vector also
  checks continuation after one operand fails.

### stdlib/host-model/cat-broken-pipe-observes-prefix-and-exit

- spec: §2, §3.5 and §5. This is one fixed run observation, not a §5 theorem
  claim about all refused writes.
- promise class: normative compatibility vector.
- given: a host satisfying `HostAgrees`, an initial world with no open
  handles and `other_visited` false; `cat` reads a named file containing
  `b"abc"`. Reads, allocations and releases
  succeed. Stdout starts with `b"prior-out"`, accepts the prefix `b"a"`,
  then returns the broken-pipe error; stderr starts with `b"prior-err"`.
- expect: final stdout is `b"prior-outa"`; final stderr remains
  `b"prior-err"`; the exit is `ExitCode.Failure 1`; and
  `other_visited` remains false. No later request delivers the unwritten
  `b"bc"`.
- why: §2 fixes the host's accepted-prefix behavior. This case records one
  checked `cat` run without deriving a general post-refusal theorem from it.

## Coverage map

- §1 world observations, file/stream separation and live resource numbers:
  `world-keeps-file-and-stream-observations-separate` and
  `resource-numbers-identify-live-acquisitions`.
- §2 read and write choices:
  `read-choices-stay-within-positive-progress` and
  `console-write-records-accepted-prefix`.
- §3.1 request set and read-count representation:
  `initial-requests-cover-cat-wc-and-head` and
  `positive-read-count-excludes-zero`.
- §3.2 wrong-reply-type control:
  `reply-type-is-determined-by-request`.
- §3.3 answer fidelity and the length of a freeze:
  `descriptions-preserve-request-and-answer-data` and
  `freeze-length-is-the-described-budget`.
- §3.4 universal witness and specified bad witnesses:
  `agreement-witness-covers-every-model`,
  `agreement-witness-rejects-wrong-open-number`, and
  `agreement-witness-rejects-effective-length-count`; the public boundary is
  `public-interface-does-not-yield-hostanswers`.
- §3.5 `AskOther` disclosure and openings that can change a file:
  `ask-other-is-sticky-and-not-a-no-op` and
  `an-opening-that-can-change-a-file-is-visible`.
- §§3–4 fold and trust boundary:
  `run-host-fold-uses-answer-and-transition` and
  `package-laws-add-no-trusted-base-entries`.
- §4 prelude laws: `run-host-pure-preserves-world`,
  `run-host-bind-threads-the-world`,
  `first-answer-agrees-with-actual-visit`,
  `with-resource-law-covers-open-and-body`,
  `with-buffer-law-covers-allocation-and-body`,
  `settled-uses-body-world-and-preserves-outcomes`, and
  `read-next-is-one-positive-request`.
- §4 catalog laws: `span-bytes-freezes-only-the-returned-span`,
  `console-read-and-write-laws`, and
  `repeat-turns-follows-state-and-bound`.
- §5 theorem observations and the separate refused-write vector:
  `cat-copy-observes-accepted-output`, `cat-open-error-observes-diagnostic`,
  and `cat-broken-pipe-observes-prefix-and-exit`.

## Provenance

Grounded in the first-party frames, Chapter 99 at the exact Spec tip above,
the Architect's `evt_147vpgqwvd`, `evt_2a1s44p854gxs` and `evt_6fmez36ecq23k`
rulings, and the Steward's directions in `evt_4crf0edep0zb5` and
`evt_4z853pz062p5b`. No external references, `local/refs`, or copyleft
material were consulted.
