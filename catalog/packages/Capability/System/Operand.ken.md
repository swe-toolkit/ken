# Capability.System.Operand

An operand of a command as a source of octets: `-` is standard input, and every
other name is a file, which is opened, read piece by piece through one buffer,
and closed.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

Many tools do the same with each of their operands: they take `-` for standard
input, open a file, make a buffer, read until the end, and close both again.
What differs is what they do with a piece, and how they report what went wrong.
Here a tool hands over the first as a step and gets the second back as data. The
messages stay in the tool.

## Definition

### The answer

`OperandRead` holds what came of reading. `OperandUnopened` says that nothing
was read, and why: the file could not be opened, or there was no room for a
buffer. With `OperandUnclosed` the reading ended as its value says, and then a
release failed. So nothing that was read is lost over a failed closing.

```ken
export StandardInput,
  NoFile,
  NamedFile,
  OperandRead,
  OperandUnopened,
  OperandUnclosed,
  FedToEnd,
  FedUntil,
  FedToFailure

import Capability.Process.Exit (host_bind, host_pure)

import Capability.System.IO
  (Again,
    Done,
    InputChunk,
    InputEnd,
    InputFailed,
    InputOctets,
    Turn,
    readNextUpTo,
    readStdinUpTo,
    repeat_turns)

import Capability.System.Resource
  (ResourceBracketResult,
    ResourceEnd,
    ResourceNoValue,
    ResourceReleased,
    ResourceUnreleased,
    resource_as_error,
    resource_bracket_end,
    withBuffer,
    withResource)

import Data.Numeric.Nat.Arithmetic (mul)

pub data OperandKind = StandardInput | NoFile | NamedFile

pub fn operand_kind (name : Bytes) : OperandKind =
  match name {
    b"-" ↦ StandardInput;
    b"" ↦ NoFile;
    _ ↦ NamedFile
  }

pub data OperandAnswer r =
  OperandRead r
  | OperandUnopened ResourceError
  | OperandUnclosed r ResourceError
```

### Opening

`withOperand` runs `body` with a source. `source limit` reads the next octets,
at most `limit` of them, and `limit` must be at least 1. For a file it gives no
more than `piece_length` octets at a time, whatever the limit is. Standard input
can give more.

```ken
pub proc withOperand
      (a : Auth)
      (r : Type)
      (cap : Cap a)
      (name : Bytes)
      (body : (Int → HostIO a InputChunk) → HostIO a r)
    : HostIO a (OperandAnswer r)
    visits [FS, Console] =
  match operand_kind name {
    StandardInput ↦
      host_bind
        a
        r
        (OperandAnswer r)
        (body (readStdinUpTo a))
        (λvalue. host_pure a (OperandAnswer r) (OperandRead r value));
    NoFile ↦
      host_pure
        a
        (OperandAnswer r)
        (OperandUnopened r (ResourceError.ResourceHostIO IOError.NotFound));
    NamedFile ↦
      host_bind
        a
        (Result FileError (ResourceBracketResult (OperandAnswer r) (OperandAnswer r)))
        (OperandAnswer r)
        (withResource
          a
          (OperandAnswer r)
          (OperandAnswer r)
          cap
          name
          ResourceOpenMode.ResourceRead
          (λfile. resource_as_error a (OperandAnswer r) (opened_operand a r body file)))
        (λdone.
          host_pure
            a
            (OperandAnswer r)
            (match done {
              Err (MkFileError _ _ cause) ↦
                OperandUnopened r (ResourceError.ResourceHostIO cause);
              Ok bracket ↦ file_closed r (resource_bracket_end (OperandAnswer r) bracket)
            }))
  }

pub const piece_length : Int = 4096

proc opened_operand
      (a : Auth)
      (r : Type)
      (body : (Int → HostIO a InputChunk) → HostIO a r)
      (file : Resource ResourceKind.FsHandle)
    : HostIO a (OperandAnswer r)
    visits [FS, Console] =
  host_bind
    a
    (Result ResourceError (ResourceBracketResult r r))
    (OperandAnswer r)
    (withBuffer
      a
      r
      r
      piece_length
      (λbuffer. resource_as_error a r (body (readNextUpTo a file buffer))))
    (λdone.
      host_pure
        a
        (OperandAnswer r)
        (match done {
          Err error ↦ OperandUnopened r error;
          Ok bracket ↦ buffer_released r (resource_bracket_end r bracket)
        }))

fn buffer_released (r : Type) (ended : ResourceEnd r) : OperandAnswer r =
  match ended {
    ResourceReleased value ↦ OperandRead r value;
    ResourceUnreleased value error ↦ OperandUnclosed r value error;
    -- Not reached: `opened_operand` runs the body with `resource_as_error`.
    ResourceNoValue error ↦ OperandUnopened r error
  }

fn file_closed (r : Type) (ended : ResourceEnd (OperandAnswer r)) : OperandAnswer r =
  match ended {
    ResourceReleased answer ↦ answer;
    -- Not reached: `withOperand` runs its body with `resource_as_error`.
    ResourceNoValue error ↦ OperandUnopened r error;
    ResourceUnreleased answer error ↦
      match answer {
        OperandRead value ↦ OperandUnclosed r value error;
        OperandUnclosed value earlier ↦ OperandUnclosed r value earlier;
        OperandUnopened earlier ↦ OperandUnopened r earlier
      }
  }
```

### Reading to the end

`feed` hands piece after piece to `step`, with the state so far. The step
answers as in `repeat_turns`: `Again` with the next state, or `Done` to stop.
`source` gets the state too, so a tool can ask for less than a whole piece, give
back octets that it has kept, or end without another read by answering
`InputEnd`.

- `FedToEnd state`: the input has ended.
- `FedUntil value`: the step stopped with `value`.
- `FedToFailure state reason`: a read failed. `state` is what the pieces before
  it came to.

```ken
pub data Fed s r = FedToEnd s | FedUntil r | FedToFailure s ResourceError

pub fn feed
      (a : Auth)
      (s : Type)
      (r : Type)
      (source : s → HostIO a InputChunk)
      (step : s → Bytes → HostIO a (Turn s r))
      (state : s)
    : HostIO a (Fed s r) =
  host_bind
    a
    (Turn s (Fed s r))
    (Fed s r)
    (repeat_growing
      a
      s
      (Fed s r)
      (feed_piece a s r source step)
      feed_levels
      feed_blocks
      Zero
      state)
    (λturn.
      host_pure
        a
        (Fed s r)
        (match turn {
          Done fed ↦ fed;
          Again reached ↦ FedToFailure s r reached too_many_pieces
        }))

fn feed_piece
      (a : Auth)
      (s : Type)
      (r : Type)
      (source : s → HostIO a InputChunk)
      (step : s → Bytes → HostIO a (Turn s r))
      (state : s)
    : HostIO a (Turn s (Fed s r)) =
  host_bind
    a
    InputChunk
    (Turn s (Fed s r))
    (source state)
    (λchunk.
      match chunk {
        InputEnd ↦ host_pure a (Turn s (Fed s r)) (Done s (Fed s r) (FedToEnd s r state));
        InputFailed error ↦
          host_pure a (Turn s (Fed s r)) (Done s (Fed s r) (FedToFailure s r state error));
        InputOctets octets ↦
          host_bind
            a
            (Turn s r)
            (Turn s (Fed s r))
            (step state octets)
            (λturn.
              host_pure
                a
                (Turn s (Fed s r))
                (match turn {
                  Again next ↦ Again s (Fed s r) next;
                  Done value ↦ Done s (Fed s r) (FedUntil s r value)
                }))
      })

-- The loop's own bound, as `File too large`. No host said this.

pub const too_many_pieces : ResourceError = ResourceError.ResourceHostIO (IOError.Other 27)
```

**The loop.** `repeat_turns` keeps the state from the start of each half that is
not finished, so at worst one from half the run ago. That costs memory when
states are large, as in a tool that holds the last megabyte of its input.
`repeat_growing` makes 64 blocks of one turn, then 64 of two turns, and so on.
So a state is given up after a small part of the run at most, and a short run
has few levels around its steps.

```ken
-- `blocks` blocks of 2 to the power `doublings` turns, and then `levels` times `feed_blocks`
-- blocks that are twice as long as the ones before.

pub fn repeat_growing
      (a : Auth)
      (s : Type)
      (r : Type)
      (step : s → HostIO a (Turn s r))
      (levels : Nat)
      (blocks : Nat)
      (doublings : Nat)
      (state : s)
    : HostIO a (Turn s r) =
  match blocks {
    Suc fewer ↦
      host_bind
        a
        (Turn s r)
        (Turn s r)
        (repeat_turns a s r step doublings state)
        (λturn.
          match turn {
            Done value ↦ host_pure a (Turn s r) (Done s r value);
            Again reached ↦ repeat_growing a s r step levels fewer doublings reached
          });
    Zero ↦
      match levels {
        Zero ↦ host_pure a (Turn s r) (Again s r state);
        Suc lower ↦ repeat_growing a s r step lower feed_blocks (Suc doublings) state
      }
  }

pub const feed_levels : Nat =
  let four : Nat = Suc (Suc (Suc (Suc Zero))) in mul four (mul four (Suc (Suc (Suc Zero))))

pub const feed_blocks : Nat =
  let four : Nat = Suc (Suc (Suc (Suc Zero))) in mul four (mul four four)
```

### Both together

```ken
pub proc feedOperand
      (a : Auth)
      (s : Type)
      (r : Type)
      (cap : Cap a)
      (name : Bytes)
      (step : s → Bytes → HostIO a (Turn s r))
      (state : s)
    : HostIO a (OperandAnswer (Fed s r))
    visits [FS, Console] =
  withOperand a (Fed s r) cap name (λsource. feed a s r (λ_. source piece_length) step state)
```

## Using it

This counts the octets of an operand:

```ken example
import Capability.Process.Exit (host_bind, host_pure)

import Capability.System.IO (Again, Turn)

import Capability.System.Operand
  (Fed,
    FedToEnd,
    FedToFailure,
    FedUntil,
    OperandAnswer,
    OperandRead,
    OperandUnclosed,
    OperandUnopened,
    feedOperand)

proc count_octets
      (cap : Cap ReadOnly) (name : Bytes)
    : HostIO ReadOnly (Option Int)
    visits [FS, Console] =
  host_bind
    ReadOnly
    (OperandAnswer (Fed Int Unit))
    (Option Int)
    (feedOperand ReadOnly Int Unit cap name count_piece 0)
    (λanswer. host_pure ReadOnly (Option Int) (octets_in answer))

fn count_piece (seen : Int) (piece : Bytes) : HostIO ReadOnly (Turn Int Unit) =
  host_pure ReadOnly (Turn Int Unit) (Again Int Unit (add_int seen (bytes_length piece)))

fn octets_in (answer : OperandAnswer (Fed Int Unit)) : Option Int =
  match answer {
    OperandUnopened _ ↦ None Int;
    OperandUnclosed _ _ ↦ None Int;
    OperandRead fed ↦
      match fed {
        FedToEnd seen ↦ Some Int seen;
        FedUntil _ ↦ None Int;
        FedToFailure _ _ ↦ None Int
      }
  }
```

**Say first what came of it, then act.** A tool often has to write what is left
and to report one or two failures. Let a pure function turn the answer into the
text and the failures, and let one action write and report them, as
`examples/cut` does. If each arm of the answer writes for itself, the native
program has that code once for every place where an answer can arise. `cut` was
70 percent larger that way.

**Which one to take:**

- A tool that does something between the opening and the first read, such as the
  header of `head`, uses `withOperand` and calls `feed` in its body.
- A tool without operands, such as `tr`, uses `feed` with `readStdinUpTo`.
- A tool that needs the open file itself, for its metadata or to move in it,
  such as `tail`, uses `withResource` and `feed`.
- For a step without effects there is `foldFile` in
  [`System.IO`](IO.ken.md#folding-a-whole-input). It takes `-` for the name of a
  file.

## Laws & proofs

They stand in [`Capability.System.OperandModel`](OperandModel.ken.md), since
they need the model of the host, and a tool should not load that to read a file.
They say that the pieces join to the whole input, that the step has had exactly
the octets before a read that failed, and that both handles are released.

Where the reads cut the input must not show in what a tool writes.
[`Data.Collections.StepThrough`](../../Data/Collections/StepThrough.ken.md) has
the law for that.

## Design notes

**The bound.** `feed` makes at most `64 * (2^49 - 1)` turns, which is `2^55 - 64`:
64 blocks of one turn before the first of the 48 levels is used up, and 64 blocks
for each level, the last of `2^48` turns. Running out counts as a failed read
with errno 27, `File too large`. No host says that: it is the loop's own.
`copyToEnd` of `System.IO` says `NoProgress` there.

**A buffer for each file.** One buffer could serve all operands of a run, but
then each tool would have to make it and to handle its failures. Making one
takes about five microseconds in a native program.

**An empty name** is no file. The answer is the one of a file that does not
exist, and the host is not asked.

## References

[Reading in chunks and repeating a step](IO.ken.md),
[brackets](Resource.ken.md), and [buffers and
transfers](../../../../spec/30-surface/38-ffi-io.md).

## Trust & derivation

Everything here is ordinary Ken over `withResource`, `withBuffer` and the
readers of `System.IO`. The module adds no postulate, primitive or trusted-base
entry.
