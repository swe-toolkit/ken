# Capability.System.HostModel

Say in a theorem what a program asks the host, what it is answered, and how it
ends.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

An action of type `HostIO a r` is data: a tree of requests, each with a
continuation for its answer. A theorem about a program that reads files needs to
speak about those requests. But the operations that open, read and close are
private, so that no program can make one, and a theorem cannot name them either.

This package describes each request and each answer in public words, one way
only. A handle appears as a number. From a description nobody gets back to a
handle or to an operation.

## Definition

```ken
export SpanTold,
  MkSpanTold,
  ReadTold,
  ReadToldSome,
  ReadToldEof,
  HostRequest,
  AskOpen,
  AskBuffer,
  AskReadNext,
  AskFreeze,
  AskMetadata,
  AskClose,
  AskConsole,
  AskOther,
  HostReply,
  answer_told,
  span_told,
  told_length,
  buffer_told,
  read_told,
  HostAnswers,
  HostAgrees,
  run_host,
  run_result,
  run_world,
  run_host_next,
  run_host_pure,
  run_host_bind,
  FirstAnswerAgrees,
  first_answer_agrees,
  settled,
  ResourceRun,
  run_host_with_resource,
  BufferRun,
  run_host_with_buffer,
  read_window,
  ReadNextRun,
  run_host_read_next
```

**What is asked and answered.** A `HostRequest` is one request, and
`HostReply q` is the type of the answers to the request `q`. So a model that
answers an opening with a count does not check.

| Request | Arguments | Reply |
|---|---|---|
| `AskOpen` | number of the capability, path, mode | `Result FileError Nat` |
| `AskBuffer` | capacity | `Result ResourceError Nat` |
| `AskReadNext` | file, buffer, start, length | `Result ResourceError ReadTold` |
| `AskFreeze` | buffer, start, length, buffer of the span | `Result ResourceError Bytes` |
| `AskMetadata` | file | `Result ResourceError FileMetadata` |
| `AskClose` | kind, number | `Result ResourceError Unit` |
| `AskConsole` | a `ConsoleOp.Read` or a `ConsoleOp.Write` | that of the operation |
| `AskOther` | none | `Unit` |

`AskOther` stands for every other operation. Its reply says nothing, also not
that nothing happened.

`span_told`, `buffer_told` and `read_told` describe a span, a buffer and a
read. `answer_told` describes the value of a successful answer and keeps an error
as it is. `told_length` is the budget of a described span as the length that
freezing it asks for.

**The run.** `run_host` takes a host, a rule `after` for how the world changes,
a world and an action. It answers the result and the last world, which
`run_result` and `run_world` take apart. It performs nothing.

**The premise.** `HostAgrees` says that the host answers as `says` does, at
every world and for every operation. The host is a parameter of each theorem.
No definition of this package gives one.

## Using it

A theorem takes the host and its agreement as parameters. This one says
that `resourceMetadata` asks once, and that its answer is what the model says:

```ken example
import Capability.System.HostModel
  (AskMetadata,
    HostAgrees,
    HostAnswers,
    HostReply,
    HostRequest,
    first_answer_agrees,
    run_host,
    run_result)

import Capability.System.Resource (resourceMetadata)

import Core.Logic.Conjunction (And)

theorem metadata_is_asked_once
      (a : Auth)
      (w : Type)
      (number : (k : ResourceKind) → Resource k → Nat)
      (cap_number : Cap a → Nat)
      (host : HostAnswers a w)
      (after : w → HostRequest → w)
      (says : w → (q : HostRequest) → HostReply q)
      (agrees : HostAgrees a w number cap_number host says)
      (world : w)
      (file : Resource ResourceKind.FsHandle)
    : And
        (Equal
          (HostReply (AskMetadata (number ResourceKind.FsHandle file)))
          (run_result
            (Result ResourceError FileMetadata)
            w
            (run_host
              a
              w
              (Result ResourceError FileMetadata)
              number
              cap_number
              host
              after
              world
              (resourceMetadata a file)))
          (says world (AskMetadata (number ResourceKind.FsHandle file))))
        (Equal
          (Prod (Result ResourceError FileMetadata) w)
          (run_host
            a
            w
            (Result ResourceError FileMetadata)
            number
            cap_number
            host
            after
            world
            (resourceMetadata a file))
          (MkProd
            (Result ResourceError FileMetadata)
            w
            (run_result
              (Result ResourceError FileMetadata)
              w
              (run_host
                a
                w
                (Result ResourceError FileMetadata)
                number
                cap_number
                host
                after
                world
                (resourceMetadata a file)))
            (after world (AskMetadata (number ResourceKind.FsHandle file))))) =
  first_answer_agrees
    a
    w
    (Result ResourceError FileMetadata)
    number
    cap_number
    host
    after
    says
    agrees
    world
    (resourceMetadata a file)
```

## Laws & proofs

- `run_host_pure`: a result without a request leaves the world as it is.
- `run_host_bind`: the second action runs in the world that the first one left.
  `run_host_next` names that second run.
- `first_answer_agrees`: at the first request of an action the host's answer is
  what the model says, and the rest runs in the world after that request.
  `FirstAnswerAgrees` computes to this statement as soon as the action is known.
- `run_host_with_resource` and `run_host_with_buffer`: what the run of a bracket
  ends in. `ResourceRun` and `BufferRun` ask for a proof in each of two cases.
  If the model refuses the acquisition, the bracket ends with that error. If it
  answers a number, the proof speaks about every handle with this number, since a
  number does not determine a handle. `settled` is the release: one request
  for it in the world in which the body ended, also after an error of the body.
- `run_host_read_next`: what `readNext` does with a window. `read_window` decides
  it from the start, the length and the capacity of the buffer: an error, no
  request at all, or one request for that length. `ReadNextRun` says how the run
  ends in each case.

## Design notes

**Why the host is a parameter.** A definition that made a host would let a
program run `readNext` without one, and keep a span of octets that nobody read.

**Can the premise be met?** Yes, for every model. The compiler's own tests
construct a host that agrees, from handles that carry their numbers.

**What a theorem does not say.** It holds for a host that answers as the model
does. That Linux does is for the tests to show.

**What stands elsewhere.** The world of files and streams, and the laws of the
catalog's own readers and writers, are not part of these definitions.

## References

[The contract of the host model](../../../../spec/50-stdlib/99-host-model.md),
and [interaction trees](../../../../spec/30-surface/36-effects.md).

## Trust & derivation

Every export is a checked prelude definition or theorem with its original
identity. This module adds no postulate, primitive or trusted-base entry.
