# Capability.System.OperandModel

What a program that reads an operand comes to, as a plain function of a model of
the host: the pieces join to the whole input, and both handles are closed.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

`feedOperand` of [`Capability.System.Operand`](Operand.ken.md) opens an operand,
hands its octets to a step piece by piece, and closes it. A theorem about a tool
wants to speak about the whole input and about the output, and not about reads,
buffers and closings. The laws here lead from the one to the other, once for all
tools. They use the [host model](HostModel.ken.md), and stand apart from
`Operand` so that no tool loads that model unless it proves something with it.

## Definition

### What a run comes to

Each function with `told` in its name says what an action comes to, as a plain
function of what the model says. `feed_told` is the loop of `feed`, from what
`source` and `step` come to. `fed_input` and `fed_file` are that loop on
standard input and on an open file, as `feedOperand` reads them: a whole piece
each time.

```ken
export MkOutputs, MkFeeding, AtTheEnd, AtFailure, AtTheBound, MkArrived

import Capability.Process.Exit (host_bind, host_pure)

import Capability.System.Buffer (BufferHandle)

import Capability.System.HostModel
  (AllGranted,
    AskBuffer,
    AskClose,
    AskConsole,
    AskOpen,
    Chance,
    Finds,
    FindsEnd,
    FindsError,
    HostReply,
    HostRequest,
    InputStep,
    MkModelFile,
    MkModelInput,
    MkWindow,
    Moves,
    ModelFile,
    ModelHost,
    ModelOutput,
    NeverRefuses,
    Reading,
    Refuses,
    ReadsPiece,
    ReadsWell,
    Window,
    Within,
    World,
    after,
    after_buffer,
    after_of,
    after_open,
    asked,
    bracket_answer,
    bracket_told,
    buffer_asked,
    buffer_chances,
    buffer_spent,
    buffer_told,
    cap_number_of,
    chunk_from,
    converting,
    empty_window,
    first_chance,
    first_granted,
    found_at,
    input_answer,
    input_chunk,
    input_left,
    input_read,
    last_buffer_closes,
    last_file_closes,
    later,
    later_granted,
    later_never_refuses,
    next_buffer,
    next_chunk_read,
    next_chunk_told,
    next_file,
    number_of,
    open_asked,
    open_buffer,
    open_buffers,
    open_file,
    open_files,
    read_chances,
    read_leaves_within,
    read_spent,
    read_window,
    reading,
    reads_piece,
    reads_well,
    release_answer,
    release_chances,
    release_spent,
    room_of,
    run_converted,
    run_host_read_next_up_to,
    run_host_read_stdin_up_to,
    run_host_repeat_turns,
    run_in_buffer,
    run_in_file,
    run_next,
    run_on,
    run_then,
    says,
    says_of,
    settled,
    standard_error,
    standard_output,
    turns_told,
    turns_told_on,
    with_chances,
    with_error,
    with_input,
    with_output,
    with_result,
    with_world)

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
    repeat_turns,
    turns)

import Capability.System.Operand
  (repeat_growing,
    Fed,
    FedToEnd,
    FedToFailure,
    FedUntil,
    NamedFile,
    NoFile,
    OperandAnswer,
    OperandKind,
    OperandRead,
    OperandUnclosed,
    OperandUnopened,
    StandardInput,
    feed,
    feedOperand,
    feed_blocks,
    feed_levels,
    operand_kind,
    piece_length,
    too_many_pieces,
    withOperand)

import Capability.System.Resource
  (ResourceBodyErr,
    ResourceBodyResult,
    ResourceBracketResult,
    ResourceEnd,
    ResourceNoValue,
    ResourceReleased,
    ResourceUnreleased,
    resource_as_error,
    resource_bracket_end,
    withBuffer,
    withResource)

import Core.Logic.Conjunction (And)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived (list_append)

import Data.Collections.List (list_concat)

import Data.Numeric.Nat.Arithmetic (add, half, two_to)

pub fn feed_told
      (s : Type)
      (r : Type)
      (w : Type)
      (source : s → w → Prod InputChunk w)
      (step : s → Bytes → w → Prod (Turn s r) w)
      (turns : Nat)
      (state : s)
      (world : w)
    : Prod (Fed s r) w =
  with_result
    (Turn s (Fed s r))
    (Fed s r)
    w
    (fed_at_last s r)
    (in_a_row s (Fed s r) w (piece_told s r w source step) turns state world)

-- One turn.
fn piece_told
      (s : Type)
      (r : Type)
      (w : Type)
      (source : s → w → Prod InputChunk w)
      (step : s → Bytes → w → Prod (Turn s r) w)
      (state : s)
      (world : w)
    : Prod (Turn s (Fed s r)) w =
  chunk_taken s r w step state (source state world)

fn chunk_taken
      (s : Type)
      (r : Type)
      (w : Type)
      (step : s → Bytes → w → Prod (Turn s r) w)
      (state : s)
      (arrived : Prod InputChunk w)
    : Prod (Turn s (Fed s r)) w =
  match arrived {
    MkProd chunk world ↦
      match chunk {
        InputEnd ↦ MkProd (Turn s (Fed s r)) w (Done s (Fed s r) (FedToEnd s r state)) world;
        InputFailed error ↦
          MkProd (Turn s (Fed s r)) w (Done s (Fed s r) (FedToFailure s r state error)) world;
        InputOctets octets ↦
          with_result (Turn s r) (Turn s (Fed s r)) w (fed_turn s r) (step state octets world)
      }
  }

fn fed_turn (s : Type) (r : Type) (turn : Turn s r) : Turn s (Fed s r) =
  match turn {
    Again next ↦ Again s (Fed s r) next;
    Done value ↦ Done s (Fed s r) (FedUntil s r value)
  }

fn fed_at_last (s : Type) (r : Type) (turn : Turn s (Fed s r)) : Fed s r =
  match turn {
    Done fed ↦ fed;
    Again reached ↦ FedToFailure s r reached too_many_pieces
  }

-- One read, by what a model says.

pub fn piece_of_file
      (s : Type)
      (w : Type)
      (after : w → HostRequest → w)
      (says : w → (q : HostRequest) → HostReply q)
      (file : Nat)
      (buffer : Nat)
      (_ : s)
      (at : w)
    : Prod InputChunk w =
  next_chunk_told
    w
    after
    says
    file
    buffer
    at
    (Ok ResourceError (Option Int) (Some Int piece_length))

pub fn piece_of_input
      (s : Type)
      (w : Type)
      (after : w → HostRequest → w)
      (says : w → (q : HostRequest) → HostReply q)
      (_ : s)
      (at : w)
    : Prod InputChunk w =
  with_result
    (Result IOError ReadResult)
    InputChunk
    w
    input_chunk
    (asked w after says at (AskConsole (ConsoleOp.Read ConsoleStream.Stdin piece_length)))

pub fn fed_input
      (s : Type)
      (r : Type)
      (w : Type)
      (after : w → HostRequest → w)
      (says : w → (q : HostRequest) → HostReply q)
      (told : s → Bytes → w → Prod (Turn s r) w)
      (state : s)
    : w → Prod (Fed s r) w =
  feed_told s r w (piece_of_input s w after says) told most_turns state

pub fn fed_file
      (s : Type)
      (r : Type)
      (w : Type)
      (after : w → HostRequest → w)
      (says : w → (q : HostRequest) → HostReply q)
      (told : s → Bytes → w → Prod (Turn s r) w)
      (state : s)
      (file : Nat)
      (buffer : Nat)
    : w → Prod (Fed s r) w =
  feed_told s r w (piece_of_file s w after says file buffer) told most_turns state
```

`operand_told` is `withOperand` for a file. If the opening is refused, the
answer is `OperandUnopened` with that reason and the body does not run.
Otherwise a buffer is made, the body runs, and each of the two handles is
released with one request, whatever the body came to. The answer holds the
body's value even if a release fails, and it is `OperandUnclosed` exactly if one
does. A release that says `Closed` does not count as a failure: the body may
have released the handle itself.

```ken
pub fn operand_told
      (r : Type)
      (w : Type)
      (after : w → HostRequest → w)
      (says : w → (q : HostRequest) → HostReply q)
      (cap : Nat)
      (name : Bytes)
      (body : Nat → Nat → w → Prod r w)
      (world : w)
    : Prod (OperandAnswer r) w =
  after_opening
    r
    w
    after
    says
    body
    (asked w after says world (AskOpen cap name ResourceOpenMode.ResourceRead))

pub fn after_opening
      (r : Type)
      (w : Type)
      (after : w → HostRequest → w)
      (says : w → (q : HostRequest) → HostReply q)
      (body : Nat → Nat → w → Prod r w)
      (opened : Prod (Result FileError Nat) w)
    : Prod (OperandAnswer r) w =
  match opened {
    MkProd said world ↦
      match said {
        Err error ↦ MkProd (OperandAnswer r) w (unopened r error) world;
        Ok file ↦
          then_released
            r
            w
            after
            says
            ResourceKind.FsHandle
            file
            (after_allocating
              r
              w
              after
              says
              (body file)
              (asked w after says world (AskBuffer piece_length)))
      }
  }

pub fn after_allocating
      (r : Type)
      (w : Type)
      (after : w → HostRequest → w)
      (says : w → (q : HostRequest) → HostReply q)
      (body : Nat → w → Prod r w)
      (allocated : Prod (Result ResourceError Nat) w)
    : Prod (OperandAnswer r) w =
  match allocated {
    MkProd said world ↦
      match said {
        Err error ↦ MkProd (OperandAnswer r) w (OperandUnopened r error) world;
        Ok buffer ↦
          then_released
            r
            w
            after
            says
            ResourceKind.Buffer
            buffer
            (with_result r (OperandAnswer r) w (OperandRead r) (body buffer world))
      }
  }

-- One request for the release, whatever the answer was so far.

pub fn then_released
      (r : Type)
      (w : Type)
      (after : w → HostRequest → w)
      (says : w → (q : HostRequest) → HostReply q)
      (kind : ResourceKind)
      (number : Nat)
      (ended : Prod (OperandAnswer r) w)
    : Prod (OperandAnswer r) w =
  match ended {
    MkProd answer world ↦
      with_result
        (Result ResourceError Unit)
        (OperandAnswer r)
        w
        (released_answer r answer)
        (asked w after says world (AskClose kind number))
  }

pub fn released_answer
      (r : Type) (answer : OperandAnswer r) (said : Result ResourceError Unit)
    : OperandAnswer r =
  match release_failure said {
    None ↦ answer;
    Some error ↦ with_failure r answer error
  }

-- Why a release failed. A handle that is closed already needs no release.

pub fn release_failure (said : Result ResourceError Unit) : Option ResourceError =
  match said {
    Ok _ ↦ None ResourceError;
    Err error ↦
      match error {
        ResourceError.ResourceHostIO _ ↦ Some ResourceError error;
        ResourceError.Closed ↦ None ResourceError;
        ResourceError.MalformedResource ↦ Some ResourceError error;
        ResourceError.RightNotHeld _ _ ↦ Some ResourceError error;
        ResourceError.ReleaseFailed _ _ _ ↦ Some ResourceError error;
        ResourceError.ResourceKindMismatch _ _ ↦ Some ResourceError error;
        ResourceError.BufferLimit ↦ Some ResourceError error;
        ResourceError.AllocationFailed ↦ Some ResourceError error;
        ResourceError.InvalidOffset ↦ Some ResourceError error;
        ResourceError.InvalidBounds ↦ Some ResourceError error;
        ResourceError.NoProgress ↦ Some ResourceError error;
        ResourceError.MappingLimit ↦ Some ResourceError error
      }
  }

pub fn with_failure
      (r : Type) (answer : OperandAnswer r) (error : ResourceError)
    : OperandAnswer r =
  match answer {
    OperandRead value ↦ OperandUnclosed r value error;
    OperandUnclosed value earlier ↦ OperandUnclosed r value earlier;
    OperandUnopened earlier ↦ OperandUnopened r earlier
  }

fn unopened (r : Type) (error : FileError) : OperandAnswer r =
  match error {
    MkFileError _ _ cause ↦ OperandUnopened r (ResourceError.ResourceHostIO cause)
  }

-- The same for every name: `-` is standard input, and no file has an empty name.

pub fn any_operand_told
      (r : Type)
      (w : Type)
      (after : w → HostRequest → w)
      (says : w → (q : HostRequest) → HostReply q)
      (cap : Nat)
      (name : Bytes)
      (input : w → Prod r w)
      (body : Nat → Nat → w → Prod r w)
      (world : w)
    : Prod (OperandAnswer r) w =
  told_of_kind r w after says cap name input body world (operand_kind name)

pub fn told_of_kind
      (r : Type)
      (w : Type)
      (after : w → HostRequest → w)
      (says : w → (q : HostRequest) → HostReply q)
      (cap : Nat)
      (name : Bytes)
      (input : w → Prod r w)
      (body : Nat → Nat → w → Prod r w)
      (world : w)
      (kind : OperandKind)
    : Prod (OperandAnswer r) w =
  match kind {
    StandardInput ↦ with_result r (OperandAnswer r) w (OperandRead r) (input world);
    NoFile ↦
      MkProd
        (OperandAnswer r)
        w
        (OperandUnopened r (ResourceError.ResourceHostIO IOError.NotFound))
        world;
    NamedFile ↦ operand_told r w after says cap name body world
  }
```

### The pieces of an input

`arrivals` is what at most `reads` reads give of some octets: the pieces, how
the reads ended, and the octets that are left. Each read takes the next chance.
`fed_pieces` is the step over pieces, one after another, and then the end.

```ken
pub data ReadsEnd e = AtTheEnd | AtFailure e | AtTheBound

-- The pieces, how the reads ended, and what is left.

pub data Arrived e = MkArrived (List (List UInt8)) (ReadsEnd e) (List UInt8)

pub fn arrivals
      (e : Type)
      (end : Option e)
      (room : Nat)
      (reads : Nat)
      (chances : List (Chance e))
      (octets : List UInt8)
    : Arrived e =
  match reads {
    Zero ↦ MkArrived e (Nil (List UInt8)) (AtTheBound e) octets;
    Suc fewer ↦
      arrivals_onward e end room fewer chances octets (reading e octets end room chances)
  }

fn arrivals_onward
      (e : Type)
      (end : Option e)
      (room : Nat)
      (reads : Nat)
      (chances : List (Chance e))
      (octets : List UInt8)
      (found : Reading e)
    : Arrived e =
  match found {
    FindsEnd ↦ MkArrived e (Nil (List UInt8)) (AtTheEnd e) octets;
    FindsError error ↦ MkArrived e (Nil (List UInt8)) (AtFailure e error) octets;
    Finds x taken left ↦
      piece_first
        e
        (Cons UInt8 x taken)
        (arrivals e end room reads (later (Chance e) chances) left)
  }

fn piece_first (e : Type) (piece : List UInt8) (arrived : Arrived e) : Arrived e =
  match arrived {
    MkArrived pieces ended left ↦ MkArrived e (Cons (List UInt8) piece pieces) ended left
  }

pub fn octets_of_arrived (e : Type) (arrived : Arrived e) : List UInt8 =
  match arrived {
    MkArrived pieces _ left ↦ list_append UInt8 (list_concat UInt8 pieces) left
  }

pub fn pieces_of (e : Type) (arrived : Arrived e) : List (List UInt8) =
  match arrived {
    MkArrived pieces _ _ ↦ pieces
  }

-- The pieces of an input without an error behind it.

pub fn whole_pieces
      (e : Type) (room : Nat) (turns : Nat) (reads : List (Chance e)) (left : List UInt8)
    : List (List UInt8) =
  pieces_of e (arrivals e (None e) room turns reads left)

pub fn fed_arrived
      (s : Type)
      (r : Type)
      (w : Type)
      (e : Type)
      (reason : e → ResourceError)
      (step : s → Bytes → w → Prod (Turn s r) w)
      (arrived : Arrived e)
      (state : s)
      (world : w)
    : Prod (Fed s r) w =
  match arrived {
    MkArrived pieces ended _ ↦ fed_pieces s r w e reason step ended pieces state world
  }

-- The step over the pieces, one after another.

pub fn fed_pieces
      (s : Type)
      (r : Type)
      (w : Type)
      (e : Type)
      (reason : e → ResourceError)
      (step : s → Bytes → w → Prod (Turn s r) w)
      (ended : ReadsEnd e)
      (pieces : List (List UInt8))
      (state : s)
      (world : w)
    : Prod (Fed s r) w =
  match pieces {
    Nil ↦ MkProd (Fed s r) w (fed_to_the_end s r e reason ended state) world;
    Cons piece others ↦
      fed_onward s r w e reason step ended others (step state (list_to_bytes piece) world)
  }

pub fn fed_onward
      (s : Type)
      (r : Type)
      (w : Type)
      (e : Type)
      (reason : e → ResourceError)
      (step : s → Bytes → w → Prod (Turn s r) w)
      (ended : ReadsEnd e)
      (others : List (List UInt8))
      (given : Prod (Turn s r) w)
    : Prod (Fed s r) w =
  match given {
    MkProd turn world ↦
      match turn {
        Done value ↦ MkProd (Fed s r) w (FedUntil s r value) world;
        Again state ↦ fed_pieces s r w e reason step ended others state world
      }
  }

pub fn fed_to_the_end
      (s : Type)
      (r : Type)
      (e : Type)
      (reason : e → ResourceError)
      (ended : ReadsEnd e)
      (state : s)
    : Fed s r =
  match ended {
    AtTheEnd ↦ FedToEnd s r state;
    AtFailure error ↦ FedToFailure s r state (reason error);
    AtTheBound ↦ FedToFailure s r state too_many_pieces
  }
```

### The world meanwhile

A step may change the two output streams. Besides them, only the input and the
buffer change while it is read. `Feeding` holds these parts. `file_world` and
`input_world` are the whole world for given parts, and `feeding_told` is the
loop on the parts alone.

```ken
-- Standard output and standard error.

pub data Outputs = MkOutputs ModelOutput ModelOutput

-- The chances of the reads, the octets that are left, what the last read put into the buffer,
-- and the output streams.

pub data Feeding e = MkFeeding (List (Chance e)) (List UInt8) Window Outputs

pub fn outputs_of (e : Type) (feeding : Feeding e) : Outputs =
  match feeding {
    MkFeeding _ _ _ outputs ↦ outputs
  }

-- The world as a function of the output streams alone.

pub fn outputs_in
      (e : Type)
      (whole : Feeding e → World)
      (reads : List (Chance e))
      (left : List UInt8)
      (window : Window)
      (outputs : Outputs)
    : World =
  whole (MkFeeding e reads left window outputs)

-- A program reads the file that it opened last, into the buffer that it allocated last. `world`
-- is the one without them.

pub fn file_world
      (world : World)
      (end : Option ResourceError)
      (metadata : Result ResourceError FileMetadata)
      (feeding : Feeding ResourceError)
    : World =
  match feeding {
    MkFeeding reads left window outputs ↦
      match outputs {
        MkOutputs out err ↦
          open_file
            (open_buffer
              (with_error
                (with_output
                  (with_chances world reads (buffer_chances world) (release_chances world))
                  out)
                err)
              piece_length
              window)
            (MkModelFile left end metadata)
      }
  }

-- A program reads standard input.

pub fn input_world (world : World) (end : Option IOError) (feeding : Feeding IOError) : World =
  match feeding {
    MkFeeding reads left _ outputs ↦
      match outputs {
        MkOutputs out err ↦
          with_error (with_output (with_input world (MkModelInput left end reads)) out) err
      }
  }

-- The world when the program has opened the file and made the buffer.

pub fn feeding_starts (world : World) (content : List UInt8) : Feeding ResourceError =
  MkFeeding
    ResourceError
    (read_chances world)
    content
    empty_window
    (MkOutputs (standard_output world) (standard_error world))

pub fn feeding_told
      (s : Type)
      (r : Type)
      (e : Type)
      (reason : e → ResourceError)
      (end : Option e)
      (room : Nat)
      (step : s → Bytes → Outputs → Prod (Turn s r) Outputs)
      (turns : Nat)
      (state : s)
      (feeding : Feeding e)
    : Prod (Fed s r) (Feeding e) =
  with_result
    (Turn s (Fed s r))
    (Fed s r)
    (Feeding e)
    (fed_at_last s r)
    (in_a_row
      s
      (Fed s r)
      (Feeding e)
      (feeding_piece s r e reason end room step)
      turns
      state
      feeding)

-- One turn on these parts.
fn feeding_piece
      (s : Type)
      (r : Type)
      (e : Type)
      (reason : e → ResourceError)
      (end : Option e)
      (room : Nat)
      (step : s → Bytes → Outputs → Prod (Turn s r) Outputs)
      (state : s)
      (feeding : Feeding e)
    : Prod (Turn s (Fed s r)) (Feeding e) =
  match feeding {
    MkFeeding reads left _ outputs ↦
      feeding_found
        s
        r
        e
        reason
        step
        state
        (later (Chance e) reads)
        left
        outputs
        (reading e left end room reads)
  }

fn feeding_found
      (s : Type)
      (r : Type)
      (e : Type)
      (reason : e → ResourceError)
      (step : s → Bytes → Outputs → Prod (Turn s r) Outputs)
      (state : s)
      (reads : List (Chance e))
      (left : List UInt8)
      (outputs : Outputs)
      (found : Reading e)
    : Prod (Turn s (Fed s r)) (Feeding e) =
  match found {
    FindsEnd ↦
      MkProd
        (Turn s (Fed s r))
        (Feeding e)
        (Done s (Fed s r) (FedToEnd s r state))
        (MkFeeding e reads left empty_window outputs);
    FindsError error ↦
      MkProd
        (Turn s (Fed s r))
        (Feeding e)
        (Done s (Fed s r) (FedToFailure s r state (reason error)))
        (MkFeeding e reads left empty_window outputs);
    Finds x taken rest ↦
      with_world
        (Turn s (Fed s r))
        Outputs
        (Feeding e)
        (MkFeeding e reads rest (MkWindow 0 (Cons UInt8 x taken)))
        (with_result
          (Turn s r)
          (Turn s (Fed s r))
          Outputs
          (fed_turn s r)
          (step state (list_to_bytes (Cons UInt8 x taken)) outputs))
  }

pub fn same_reason (error : ResourceError) : ResourceError = error

pub fn read_world (world : World) (feeding : Feeding ResourceError) : World =
  match feeding {
    MkFeeding reads _ _ outputs ↦
      match outputs {
        MkOutputs out err ↦
          with_error
            (with_output
              (with_chances world reads (buffer_chances world) (release_chances world))
              out)
            err
      }
  }

-- What is left of a file that was read: its chances are spent, and the output stands.

pub fn operand_left
      (r : Type) (world : World) (ended : Prod r (Feeding ResourceError))
    : Prod (OperandAnswer r) World =
  match ended {
    MkProd value feeding ↦
      MkProd
        (OperandAnswer r)
        World
        (OperandRead r value)
        (release_spent (release_spent (read_world world feeding)))
  }
```

## Using it

**First, the run is a function.** Say what the step comes to, and prove it for
every state, piece and world. `run_host_feed_operand` does the rest. This step
counts octets and asks the host nothing:

```ken example
import Capability.Process.Exit (host_pure)

import Capability.System.HostModel (ModelHost, after_of, cap_number_of, run_on, says_of)

import Capability.System.IO (Again, Turn)

import Capability.System.Operand (Fed, OperandAnswer, feedOperand)

import Capability.System.OperandModel
  (any_operand_told, fed_file, fed_input, run_host_feed_operand)

const none_seen : Int = 0

fn more_octets (seen : Int) (piece : Bytes) : Turn Int Unit =
  Again Int Unit (add_int seen (bytes_length piece))

fn count (a : Auth) (seen : Int) (piece : Bytes) : HostIO a (Turn Int Unit) =
  host_pure a (Turn Int Unit) (more_octets seen piece)

fn count_told (w : Type) (seen : Int) (piece : Bytes) (world : w) : Prod (Turn Int Unit) w =
  MkProd (Turn Int Unit) w (more_octets seen piece) world

theorem counting_is_a_function
      (a : Auth) (w : Type) (h : ModelHost a w) (cap : Cap a) (name : Bytes) (world : w)
    : Equal
        (Prod (OperandAnswer (Fed Int Unit)) w)
        (run_on
          a
          w
          (OperandAnswer (Fed Int Unit))
          h
          world
          (feedOperand a Int Unit cap name (count a) none_seen))
        (any_operand_told
          (Fed Int Unit)
          w
          (after_of a w h)
          (says_of a w h)
          (cap_number_of a w h cap)
          name
          (fed_input Int Unit w (after_of a w h) (says_of a w h) (count_told w) none_seen)
          (fed_file Int Unit w (after_of a w h) (says_of a w h) (count_told w) none_seen)
          world) =
  run_host_feed_operand
    a
    w
    Int
    Unit
    h
    cap
    name
    (count a)
    (count_told w)
    (λ_ _ _. Refl)
    none_seen
    world
```

**Then, in the world of the host model:**

1. `operand_is_read` takes the opening, the buffer and both releases away, if
   nothing is refused.
2. `feed_reads_the_file` leaves only the parts that change.
3. `feed_takes_the_whole_input` turns the loop into `fed_pieces` over pieces
   that join to the whole file.
4. If the step writes what a `pass` of
   [`Data.Collections.StepThrough`](../../Data/Collections/StepThrough.ken.md)
   gives, `pieces_do_not_show` makes one pass over the whole file of it.

**For a claim about any world,** where reads, the buffer and releases may be
refused, or the file ends with an error, take `operand_ends` and
`operand_is_refused` in place of step 1, and `feed_folds_the_pieces` in place of
step 3. `pieces_are_the_octets`, `reads_to_the_end` and `reads_it_all` say which
octets came and how the reads ended, and `feed_leaves` what the next operand
finds. `examples/cat/cat_proof.ken.md` uses them for a whole tool.

`crates/ken-elaborator/tests/fixtures/operand_model/squeeze.ken` is such a proof
from end to end. Its program writes a run of the same octet once.

No proof unfolds the bound. State what holds for any number of turns, and use it
for `most_turns`.

## Laws & proofs

### The run is a function

These hold for every model and every world, and ask nothing of the bound.

```ken
pub theorem run_host_feed_operand
      (a : Auth)
      (w : Type)
      (s : Type)
      (r : Type)
      (h : ModelHost a w)
      (cap : Cap a)
      (name : Bytes)
      (step : s → Bytes → HostIO a (Turn s r))
      (told : s → Bytes → w → Prod (Turn s r) w)
      (each : (state : s)
        → (octets : Bytes)
        → (world : w)
        → Equal
        (Prod (Turn s r) w)
        (run_on a w (Turn s r) h world (step state octets))
        (told state octets world))
      (state : s)
      (world : w)
    : Equal
        (Prod (OperandAnswer (Fed s r)) w)
        (run_on a w (OperandAnswer (Fed s r)) h world (feedOperand a s r cap name step state))
        (any_operand_told
          (Fed s r)
          w
          (after_of a w h)
          (says_of a w h)
          (cap_number_of a w h cap)
          name
          (fed_input s r w (after_of a w h) (says_of a w h) told state)
          (fed_file s r w (after_of a w h) (says_of a w h) told state)
          world) =
  run_host_with_operand
    a
    w
    (Fed s r)
    h
    cap
    name
    (feed_from a s r step state)
    (fed_input s r w (after_of a w h) (says_of a w h) told state)
    (fed_file s r w (after_of a w h) (says_of a w h) told state)
    (λat.
      run_host_feed
        a
        w
        s
        r
        h
        (always a s (readStdinUpTo a piece_length))
        step
        (piece_of_input s w (after_of a w h) (says_of a w h))
        told
        (λ_ there. run_host_read_stdin_up_to a w h there piece_length)
        each
        state
        at)
    (λfile buffer n same at.
      run_host_feed
        a
        w
        s
        r
        h
        (always a s (readNextUpTo a file buffer piece_length))
        step
        (piece_of_file
          s
          w
          (after_of a w h)
          (says_of a w h)
          (number_of a w h ResourceKind.FsHandle file)
          n)
        told
        (λ_ there. run_piece_of_file a w h file buffer n same there)
        each
        state
        at)
    world

pub theorem run_host_feed
      (a : Auth)
      (w : Type)
      (s : Type)
      (r : Type)
      (h : ModelHost a w)
      (source : s → HostIO a InputChunk)
      (step : s → Bytes → HostIO a (Turn s r))
      (source_told : s → w → Prod InputChunk w)
      (step_told : s → Bytes → w → Prod (Turn s r) w)
      (each_source : (state : s)
        → (world : w)
        → Equal
        (Prod InputChunk w)
        (run_on a w InputChunk h world (source state))
        (source_told state world))
      (each_step : (state : s)
        → (octets : Bytes)
        → (world : w)
        → Equal
        (Prod (Turn s r) w)
        (run_on a w (Turn s r) h world (step state octets))
        (step_told state octets world))
      (state : s)
      (world : w)
    : Equal
        (Prod (Fed s r) w)
        (run_on a w (Fed s r) h world (feed a s r source step state))
        (feed_told s r w source_told step_told most_turns state world) =
  run_converted
    a
    w
    (Turn s (Fed s r))
    (Fed s r)
    h
    world
    (repeat_growing
      a
      s
      (Fed s r)
      (fed_piece a s r source step)
      feed_levels
      feed_blocks
      Zero
      state)
    (fed_at_last s r)
    (in_a_row s (Fed s r) w (piece_told s r w source_told step_told) most_turns state world)
    (run_host_repeat_growing
      a
      w
      s
      (Fed s r)
      h
      (fed_piece a s r source step)
      (piece_told s r w source_told step_told)
      (run_fed_piece a w s r h source step source_told step_told each_source each_step)
      feed_levels
      feed_blocks
      Zero
      state
      world)

pub theorem run_host_with_operand
      (a : Auth)
      (w : Type)
      (r : Type)
      (h : ModelHost a w)
      (cap : Cap a)
      (name : Bytes)
      (body : (Int → HostIO a InputChunk) → HostIO a r)
      (input_body : w → Prod r w)
      (file_body : Nat → Nat → w → Prod r w)
      (each_input : (at : w)
        → Equal
        (Prod r w)
        (run_on a w r h at (body (readStdinUpTo a)))
        (input_body at))
      (each_file : (file : Resource ResourceKind.FsHandle)
        → (buffer : BufferHandle)
        → (n : Nat)
        → Equal
        (Prod Nat Int)
        (buffer_told (number_of a w h) buffer)
        (MkProd Nat Int n piece_length)
        → (at : w)
        → Equal
        (Prod r w)
        (run_on a w r h at (body (readNextUpTo a file buffer)))
        (file_body (number_of a w h ResourceKind.FsHandle file) n at))
      (world : w)
    : Equal
        (Prod (OperandAnswer r) w)
        (run_on a w (OperandAnswer r) h world (withOperand a r cap name body))
        (any_operand_told
          r
          w
          (after_of a w h)
          (says_of a w h)
          (cap_number_of a w h cap)
          name
          input_body
          file_body
          world) =
  run_of_kind
    a
    w
    r
    h
    cap
    name
    body
    input_body
    file_body
    each_input
    each_file
    world
    (operand_kind name)
```

The proofs follow the two procedures. First `feed`: one turn, then the loop.

```ken
-- So many turns `feed` makes at most: 64 * (2^49 - 1), which is 2^55 - 64.

pub const most_turns : Nat = turns_in feed_levels feed_blocks Zero

fn turns_in (levels : Nat) (blocks : Nat) (doublings : Nat) : Nat =
  match blocks {
    Suc fewer ↦ add (turns_in levels fewer doublings) (two_to doublings);
    Zero ↦
      match levels {
        Zero ↦ Zero;
        Suc lower ↦ turns_in lower feed_blocks (Suc doublings)
      }
  }

theorem run_host_repeat_growing
      (a : Auth)
      (w : Type)
      (s : Type)
      (r : Type)
      (h : ModelHost a w)
      (step : s → HostIO a (Turn s r))
      (told : s → w → Prod (Turn s r) w)
      (each : (state : s)
        → (world : w)
        → Equal
        (Prod (Turn s r) w)
        (run_on a w (Turn s r) h world (step state))
        (told state world))
      (levels : Nat)
      (blocks : Nat)
      (doublings : Nat)
      (state : s)
      (world : w)
    : Equal
        (Prod (Turn s r) w)
        (run_on
          a
          w
          (Turn s r)
          h
          world
          (repeat_growing a s r step levels blocks doublings state))
        (in_a_row s r w told (turns_in levels blocks doublings) state world) =
  match blocks {
    Zero ↦
      match levels {
        Zero ↦ Refl;
        Suc lower ↦
          run_host_repeat_growing
            a
            w
            s
            r
            h
            step
            told
            each
            lower
            feed_blocks
            (Suc doublings)
            state
            world
      };
    Suc fewer ↦
      let block : Prod (Turn s r) w =
        in_a_row s r w told (two_to doublings) state world
      in
        trans
          (Prod (Turn s r) w)
          (run_on
            a
            w
            (Turn s r)
            h
            world
            (repeat_growing a s r step levels (Suc fewer) doublings state))
          (run_next
            a
            w
            (Turn s r)
            (Turn s r)
            h
            (turns_after a s r step levels fewer doublings)
            block)
          (in_a_row s r w told (turns_in levels (Suc fewer) doublings) state world)
          (run_then
            a
            w
            (Turn s r)
            (Turn s r)
            h
            world
            (repeat_turns a s r step doublings state)
            (turns_after a s r step levels fewer doublings)
            block
            (trans
              (Prod (Turn s r) w)
              (run_on a w (Turn s r) h world (repeat_turns a s r step doublings state))
              (turns_told s r w told doublings state world)
              block
              (run_host_repeat_turns a w s r h step told each doublings state world)
              (turns_are_a_row s r w told doublings state world)))
          (trans
            (Prod (Turn s r) w)
            (run_next
              a
              w
              (Turn s r)
              (Turn s r)
              h
              (turns_after a s r step levels fewer doublings)
              block)
            (row_onward s r w told (turns_in levels fewer doublings) block)
            (in_a_row s r w told (turns_in levels (Suc fewer) doublings) state world)
            (run_turns_after
              a
              w
              s
              r
              h
              step
              told
              levels
              fewer
              doublings
              (run_host_repeat_growing a w s r h step told each levels fewer doublings)
              block)
            (two_rows
              s
              r
              w
              told
              (turns_in levels fewer doublings)
              (two_to doublings)
              state
              world))
  }

theorem run_turns_after
      (a : Auth)
      (w : Type)
      (s : Type)
      (r : Type)
      (h : ModelHost a w)
      (step : s → HostIO a (Turn s r))
      (told : s → w → Prod (Turn s r) w)
      (levels : Nat)
      (blocks : Nat)
      (doublings : Nat)
      (same : (state : s)
        → (world : w)
        → Equal
        (Prod (Turn s r) w)
        (run_on
          a
          w
          (Turn s r)
          h
          world
          (repeat_growing a s r step levels blocks doublings state))
        (in_a_row s r w told (turns_in levels blocks doublings) state world))
      (ended : Prod (Turn s r) w)
    : Equal
        (Prod (Turn s r) w)
        (run_next
          a
          w
          (Turn s r)
          (Turn s r)
          h
          (turns_after a s r step levels blocks doublings)
          ended)
        (row_onward s r w told (turns_in levels blocks doublings) ended) =
  match ended {
    MkProd turn world ↦
      match turn {
        Done _ ↦ Refl;
        Again reached ↦ same reached world
      }
  }

fn turns_after
      (a : Auth)
      (s : Type)
      (r : Type)
      (step : s → HostIO a (Turn s r))
      (levels : Nat)
      (blocks : Nat)
      (doublings : Nat)
      (turn : Turn s r)
    : HostIO a (Turn s r) =
  match turn {
    Done value ↦ host_pure a (Turn s r) (Done s r value);
    Again reached ↦ repeat_growing a s r step levels blocks doublings reached
  }

theorem run_fed_piece
      (a : Auth)
      (w : Type)
      (s : Type)
      (r : Type)
      (h : ModelHost a w)
      (source : s → HostIO a InputChunk)
      (step : s → Bytes → HostIO a (Turn s r))
      (source_told : s → w → Prod InputChunk w)
      (step_told : s → Bytes → w → Prod (Turn s r) w)
      (each_source : (state : s)
        → (world : w)
        → Equal
        (Prod InputChunk w)
        (run_on a w InputChunk h world (source state))
        (source_told state world))
      (each_step : (state : s)
        → (octets : Bytes)
        → (world : w)
        → Equal
        (Prod (Turn s r) w)
        (run_on a w (Turn s r) h world (step state octets))
        (step_told state octets world))
      (state : s)
      (world : w)
    : Equal
        (Prod (Turn s (Fed s r)) w)
        (run_on a w (Turn s (Fed s r)) h world (fed_piece a s r source step state))
        (piece_told s r w source_told step_told state world) =
  trans
    (Prod (Turn s (Fed s r)) w)
    (run_on a w (Turn s (Fed s r)) h world (fed_piece a s r source step state))
    (run_next
      a
      w
      InputChunk
      (Turn s (Fed s r))
      h
      (take_chunk a s r step state)
      (source_told state world))
    (piece_told s r w source_told step_told state world)
    (run_then
      a
      w
      InputChunk
      (Turn s (Fed s r))
      h
      world
      (source state)
      (take_chunk a s r step state)
      (source_told state world)
      (each_source state world))
    (run_take_chunk a w s r h step step_told each_step state (source_told state world))

theorem run_take_chunk
      (a : Auth)
      (w : Type)
      (s : Type)
      (r : Type)
      (h : ModelHost a w)
      (step : s → Bytes → HostIO a (Turn s r))
      (step_told : s → Bytes → w → Prod (Turn s r) w)
      (each_step : (state : s)
        → (octets : Bytes)
        → (world : w)
        → Equal
        (Prod (Turn s r) w)
        (run_on a w (Turn s r) h world (step state octets))
        (step_told state octets world))
      (state : s)
      (arrived : Prod InputChunk w)
    : Equal
        (Prod (Turn s (Fed s r)) w)
        (run_next a w InputChunk (Turn s (Fed s r)) h (take_chunk a s r step state) arrived)
        (chunk_taken s r w step_told state arrived) =
  match arrived {
    MkProd chunk world ↦
      match chunk {
        InputEnd ↦ Refl;
        InputFailed _ ↦ Refl;
        InputOctets octets ↦
          run_converted
            a
            w
            (Turn s r)
            (Turn s (Fed s r))
            h
            world
            (step state octets)
            (fed_turn s r)
            (step_told state octets world)
            (each_step state octets world)
      }
  }

-- One turn of `feed`. Its own functions for that are private, and so are those of `withOperand`
-- below. These here are the same, so the checker takes the one for the other.
fn fed_piece
      (a : Auth)
      (s : Type)
      (r : Type)
      (source : s → HostIO a InputChunk)
      (step : s → Bytes → HostIO a (Turn s r))
      (state : s)
    : HostIO a (Turn s (Fed s r)) =
  host_bind a InputChunk (Turn s (Fed s r)) (source state) (take_chunk a s r step state)

fn take_chunk
      (a : Auth)
      (s : Type)
      (r : Type)
      (step : s → Bytes → HostIO a (Turn s r))
      (state : s)
      (chunk : InputChunk)
    : HostIO a (Turn s (Fed s r)) =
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
        (converting a (Turn s r) (Turn s (Fed s r)) (fed_turn s r))
  }

-- The body that `feedOperand` hands to `withOperand`.
fn feed_from
      (a : Auth)
      (s : Type)
      (r : Type)
      (step : s → Bytes → HostIO a (Turn s r))
      (state : s)
      (source : Int → HostIO a InputChunk)
    : HostIO a (Fed s r) =
  feed a s r (always a s (source piece_length)) step state

fn always (a : Auth) (s : Type) (action : HostIO a InputChunk) (_ : s) : HostIO a InputChunk =
  action

theorem run_piece_of_file
      (a : Auth)
      (w : Type)
      (h : ModelHost a w)
      (file : Resource ResourceKind.FsHandle)
      (buffer : BufferHandle)
      (n : Nat)
      (same : Equal
        (Prod Nat Int)
        (buffer_told (number_of a w h) buffer)
        (MkProd Nat Int n piece_length))
      (at : w)
    : Equal
        (Prod InputChunk w)
        (run_on a w InputChunk h at (readNextUpTo a file buffer piece_length))
        (next_chunk_told
          w
          (after_of a w h)
          (says_of a w h)
          (number_of a w h ResourceKind.FsHandle file)
          n
          at
          (Ok ResourceError (Option Int) (Some Int piece_length))) =
  J
    (λtold _.
      Equal
        (Prod InputChunk w)
        (run_on a w InputChunk h at (readNextUpTo a file buffer piece_length))
        (chunk_through a w h file at told))
    (run_host_read_next_up_to a w h file buffer piece_length at)
    same

-- One read through a buffer with this number and this capacity.
fn chunk_through
      (a : Auth)
      (w : Type)
      (h : ModelHost a w)
      (file : Resource ResourceKind.FsHandle)
      (at : w)
      (told : Prod Nat Int)
    : Prod InputChunk w =
  next_chunk_told
    w
    (after_of a w h)
    (says_of a w h)
    (number_of a w h ResourceKind.FsHandle file)
    (number_in told)
    at
    (read_window 0 piece_length (capacity_in told))

fn number_in (told : Prod Nat Int) : Nat =
  match told {
    MkProd number _ ↦ number
  }

fn capacity_in (told : Prod Nat Int) : Int =
  match told {
    MkProd _ capacity ↦ capacity
  }
```

Then `withOperand`: the two brackets, from the inside out.

```ken
-- `withOperand` and its plain function, by the kind of the name.
proc operand_of_kind
      (a : Auth)
      (r : Type)
      (cap : Cap a)
      (name : Bytes)
      (body : (Int → HostIO a InputChunk) → HostIO a r)
      (kind : OperandKind)
    : HostIO a (OperandAnswer r)
    visits [FS, Console] =
  match kind {
    StandardInput ↦
      host_bind
        a
        r
        (OperandAnswer r)
        (body (readStdinUpTo a))
        (converting a r (OperandAnswer r) (OperandRead r));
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
          (file_as_error a r body))
        (converting
          a
          (Result FileError (ResourceBracketResult (OperandAnswer r) (OperandAnswer r)))
          (OperandAnswer r)
          (opened_answer r))
  }

theorem run_of_kind
      (a : Auth)
      (w : Type)
      (r : Type)
      (h : ModelHost a w)
      (cap : Cap a)
      (name : Bytes)
      (body : (Int → HostIO a InputChunk) → HostIO a r)
      (input_body : w → Prod r w)
      (file_body : Nat → Nat → w → Prod r w)
      (each_input : (at : w)
        → Equal
        (Prod r w)
        (run_on a w r h at (body (readStdinUpTo a)))
        (input_body at))
      (each_file : (file : Resource ResourceKind.FsHandle)
        → (buffer : BufferHandle)
        → (n : Nat)
        → Equal
        (Prod Nat Int)
        (buffer_told (number_of a w h) buffer)
        (MkProd Nat Int n piece_length)
        → (at : w)
        → Equal
        (Prod r w)
        (run_on a w r h at (body (readNextUpTo a file buffer)))
        (file_body (number_of a w h ResourceKind.FsHandle file) n at))
      (world : w)
      (kind : OperandKind)
    : Equal
        (Prod (OperandAnswer r) w)
        (run_on a w (OperandAnswer r) h world (operand_of_kind a r cap name body kind))
        (told_of_kind
          r
          w
          (after_of a w h)
          (says_of a w h)
          (cap_number_of a w h cap)
          name
          input_body
          file_body
          world
          kind) =
  match kind {
    StandardInput ↦
      run_converted
        a
        w
        r
        (OperandAnswer r)
        h
        world
        (body (readStdinUpTo a))
        (OperandRead r)
        (input_body world)
        (each_input world);
    NoFile ↦ Refl;
    NamedFile ↦ run_operand a w r h cap name body file_body each_file world
  }

theorem run_operand
      (a : Auth)
      (w : Type)
      (r : Type)
      (h : ModelHost a w)
      (cap : Cap a)
      (name : Bytes)
      (body : (Int → HostIO a InputChunk) → HostIO a r)
      (told : Nat → Nat → w → Prod r w)
      (each : (file : Resource ResourceKind.FsHandle)
        → (buffer : BufferHandle)
        → (n : Nat)
        → Equal
        (Prod Nat Int)
        (buffer_told (number_of a w h) buffer)
        (MkProd Nat Int n piece_length)
        → (at : w)
        → Equal
        (Prod r w)
        (run_on a w r h at (body (readNextUpTo a file buffer)))
        (told (number_of a w h ResourceKind.FsHandle file) n at))
      (world : w)
    : Equal
        (Prod (OperandAnswer r) w)
        (run_on
          a
          w
          (OperandAnswer r)
          h
          world
          (host_bind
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
              (file_as_error a r body))
            (converting
              a
              (Result FileError (ResourceBracketResult (OperandAnswer r) (OperandAnswer r)))
              (OperandAnswer r)
              (opened_answer r))))
        (operand_told
          r
          w
          (after_of a w h)
          (says_of a w h)
          (cap_number_of a w h cap)
          name
          told
          world) =
  let opened : Prod (Result FileError Nat) w =
    asked
      w
      (after_of a w h)
      (says_of a w h)
      world
      (AskOpen (cap_number_of a w h cap) name ResourceOpenMode.ResourceRead)
  in
    trans
      (Prod (OperandAnswer r) w)
      (run_on
        a
        w
        (OperandAnswer r)
        h
        world
        (host_bind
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
            (file_as_error a r body))
          (converting
            a
            (Result FileError (ResourceBracketResult (OperandAnswer r) (OperandAnswer r)))
            (OperandAnswer r)
            (opened_answer r))))
      (with_result
        (Result FileError (ResourceBracketResult (OperandAnswer r) (OperandAnswer r)))
        (OperandAnswer r)
        w
        (opened_answer r)
        (bracket_told
          FileError
          (OperandAnswer r)
          (OperandAnswer r)
          w
          (after_of a w h)
          (says_of a w h)
          ResourceKind.FsHandle
          (file_told r w (after_of a w h) (says_of a w h) told)
          opened))
      (after_opening r w (after_of a w h) (says_of a w h) told opened)
      (run_converted
        a
        w
        (Result FileError (ResourceBracketResult (OperandAnswer r) (OperandAnswer r)))
        (OperandAnswer r)
        h
        world
        (withResource
          a
          (OperandAnswer r)
          (OperandAnswer r)
          cap
          name
          ResourceOpenMode.ResourceRead
          (file_as_error a r body))
        (opened_answer r)
        (bracket_told
          FileError
          (OperandAnswer r)
          (OperandAnswer r)
          w
          (after_of a w h)
          (says_of a w h)
          ResourceKind.FsHandle
          (file_told r w (after_of a w h) (says_of a w h) told)
          opened)
        (run_in_file
          a
          w
          (OperandAnswer r)
          (OperandAnswer r)
          h
          cap
          name
          ResourceOpenMode.ResourceRead
          (file_as_error a r body)
          (file_told r w (after_of a w h) (says_of a w h) told)
          (λn file same at. run_file_as_error a w r h body told each n file same at)
          world))
      (bracket_is_opening r w (after_of a w h) (says_of a w h) told opened)

proc file_as_error
      (a : Auth)
      (r : Type)
      (body : (Int → HostIO a InputChunk) → HostIO a r)
      (file : Resource ResourceKind.FsHandle)
    : HostIO a (ResourceBodyResult (OperandAnswer r) (OperandAnswer r))
    visits [FS, Console] =
  resource_as_error a (OperandAnswer r) (body_in_file a r body file)

fn file_told
      (r : Type)
      (w : Type)
      (after : w → HostRequest → w)
      (says : w → (q : HostRequest) → HostReply q)
      (told : Nat → Nat → w → Prod r w)
      (file : Nat)
      (at : w)
    : Prod (ResourceBodyResult (OperandAnswer r) (OperandAnswer r)) w =
  with_result
    (OperandAnswer r)
    (ResourceBodyResult (OperandAnswer r) (OperandAnswer r))
    w
    (ResourceBodyErr (OperandAnswer r) (OperandAnswer r))
    (after_allocating
      r
      w
      after
      says
      (told file)
      (asked w after says at (AskBuffer piece_length)))

theorem run_file_as_error
      (a : Auth)
      (w : Type)
      (r : Type)
      (h : ModelHost a w)
      (body : (Int → HostIO a InputChunk) → HostIO a r)
      (told : Nat → Nat → w → Prod r w)
      (each : (file : Resource ResourceKind.FsHandle)
        → (buffer : BufferHandle)
        → (n : Nat)
        → Equal
        (Prod Nat Int)
        (buffer_told (number_of a w h) buffer)
        (MkProd Nat Int n piece_length)
        → (at : w)
        → Equal
        (Prod r w)
        (run_on a w r h at (body (readNextUpTo a file buffer)))
        (told (number_of a w h ResourceKind.FsHandle file) n at))
      (n : Nat)
      (file : Resource ResourceKind.FsHandle)
      (same : Equal Nat (number_of a w h ResourceKind.FsHandle file) n)
      (at : w)
    : Equal
        (Prod (ResourceBodyResult (OperandAnswer r) (OperandAnswer r)) w)
        (run_on
          a
          w
          (ResourceBodyResult (OperandAnswer r) (OperandAnswer r))
          h
          at
          (file_as_error a r body file))
        (file_told r w (after_of a w h) (says_of a w h) told n at) =
  J
    (λnumber _.
      Equal
        (Prod (ResourceBodyResult (OperandAnswer r) (OperandAnswer r)) w)
        (run_on
          a
          w
          (ResourceBodyResult (OperandAnswer r) (OperandAnswer r))
          h
          at
          (file_as_error a r body file))
        (file_told r w (after_of a w h) (says_of a w h) told number at))
    (run_converted
      a
      w
      (OperandAnswer r)
      (ResourceBodyResult (OperandAnswer r) (OperandAnswer r))
      h
      at
      (body_in_file a r body file)
      (ResourceBodyErr (OperandAnswer r) (OperandAnswer r))
      (after_allocating
        r
        w
        (after_of a w h)
        (says_of a w h)
        (told (number_of a w h ResourceKind.FsHandle file))
        (asked w (after_of a w h) (says_of a w h) at (AskBuffer piece_length)))
      (run_body_in_file
        a
        w
        r
        h
        body
        file
        (told (number_of a w h ResourceKind.FsHandle file))
        (each file)
        at))
    same

proc body_in_file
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
    (withBuffer a r r piece_length (body_with_buffer a r body file))
    (converting
      a
      (Result ResourceError (ResourceBracketResult r r))
      (OperandAnswer r)
      (allocated_answer r))

theorem run_body_in_file
      (a : Auth)
      (w : Type)
      (r : Type)
      (h : ModelHost a w)
      (body : (Int → HostIO a InputChunk) → HostIO a r)
      (file : Resource ResourceKind.FsHandle)
      (told : Nat → w → Prod r w)
      (each : (buffer : BufferHandle)
        → (n : Nat)
        → Equal
        (Prod Nat Int)
        (buffer_told (number_of a w h) buffer)
        (MkProd Nat Int n piece_length)
        → (at : w)
        → Equal
        (Prod r w)
        (run_on a w r h at (body (readNextUpTo a file buffer)))
        (told n at))
      (at : w)
    : Equal
        (Prod (OperandAnswer r) w)
        (run_on a w (OperandAnswer r) h at (body_in_file a r body file))
        (after_allocating
          r
          w
          (after_of a w h)
          (says_of a w h)
          told
          (asked w (after_of a w h) (says_of a w h) at (AskBuffer piece_length))) =
  let allocated : Prod (Result ResourceError Nat) w =
    asked w (after_of a w h) (says_of a w h) at (AskBuffer piece_length)
  in
    trans
      (Prod (OperandAnswer r) w)
      (run_on a w (OperandAnswer r) h at (body_in_file a r body file))
      (with_result
        (Result ResourceError (ResourceBracketResult r r))
        (OperandAnswer r)
        w
        (allocated_answer r)
        (bracket_told
          ResourceError
          r
          r
          w
          (after_of a w h)
          (says_of a w h)
          ResourceKind.Buffer
          (buffer_body_told r w told)
          allocated))
      (after_allocating r w (after_of a w h) (says_of a w h) told allocated)
      (run_converted
        a
        w
        (Result ResourceError (ResourceBracketResult r r))
        (OperandAnswer r)
        h
        at
        (withBuffer a r r piece_length (body_with_buffer a r body file))
        (allocated_answer r)
        (bracket_told
          ResourceError
          r
          r
          w
          (after_of a w h)
          (says_of a w h)
          ResourceKind.Buffer
          (buffer_body_told r w told)
          allocated)
        (run_in_buffer
          a
          w
          r
          r
          h
          piece_length
          (body_with_buffer a r body file)
          (buffer_body_told r w told)
          (λn buffer same there.
            run_converted
              a
              w
              r
              (ResourceBodyResult r r)
              h
              there
              (body (readNextUpTo a file buffer))
              (ResourceBodyErr r r)
              (told n there)
              (each buffer n same there))
          at))
      (bracket_is_allocating r w (after_of a w h) (says_of a w h) told allocated)

proc body_with_buffer
      (a : Auth)
      (r : Type)
      (body : (Int → HostIO a InputChunk) → HostIO a r)
      (file : Resource ResourceKind.FsHandle)
      (buffer : BufferHandle)
    : HostIO a (ResourceBodyResult r r)
    visits [FS, Console] =
  resource_as_error a r (body (readNextUpTo a file buffer))

fn buffer_body_told
      (r : Type) (w : Type) (told : Nat → w → Prod r w) (buffer : Nat) (at : w)
    : Prod (ResourceBodyResult r r) w =
  with_result r (ResourceBodyResult r r) w (ResourceBodyErr r r) (told buffer at)

theorem bracket_is_opening
      (r : Type)
      (w : Type)
      (after : w → HostRequest → w)
      (says : w → (q : HostRequest) → HostReply q)
      (told : Nat → Nat → w → Prod r w)
      (opened : Prod (Result FileError Nat) w)
    : Equal
        (Prod (OperandAnswer r) w)
        (with_result
          (Result FileError (ResourceBracketResult (OperandAnswer r) (OperandAnswer r)))
          (OperandAnswer r)
          w
          (opened_answer r)
          (bracket_told
            FileError
            (OperandAnswer r)
            (OperandAnswer r)
            w
            after
            says
            ResourceKind.FsHandle
            (file_told r w after says told)
            opened))
        (after_opening r w after says told opened) =
  match opened {
    MkProd said world ↦
      match said {
        Err error ↦
          match error {
            MkFileError _ _ _ ↦ Refl
          };
        Ok file ↦
          file_releases
            r
            w
            after
            says
            file
            (after_allocating
              r
              w
              after
              says
              (told file)
              (asked w after says world (AskBuffer piece_length)))
      }
  }

theorem file_releases
      (r : Type)
      (w : Type)
      (after : w → HostRequest → w)
      (says : w → (q : HostRequest) → HostReply q)
      (file : Nat)
      (ended : Prod (OperandAnswer r) w)
    : Equal
        (Prod (OperandAnswer r) w)
        (with_result
          (Result FileError (ResourceBracketResult (OperandAnswer r) (OperandAnswer r)))
          (OperandAnswer r)
          w
          (opened_answer r)
          (settled
            FileError
            (OperandAnswer r)
            (OperandAnswer r)
            w
            says
            after
            ResourceKind.FsHandle
            file
            (with_result
              (OperandAnswer r)
              (ResourceBodyResult (OperandAnswer r) (OperandAnswer r))
              w
              (ResourceBodyErr (OperandAnswer r) (OperandAnswer r))
              ended)))
        (then_released r w after says ResourceKind.FsHandle file ended) =
  match ended {
    MkProd answer at ↦
      cong
        (OperandAnswer r)
        (Prod (OperandAnswer r) w)
        (opened_answer
          r
          (bracket_answer
            FileError
            (OperandAnswer r)
            (OperandAnswer r)
            (ResourceBodyErr (OperandAnswer r) (OperandAnswer r) answer)
            (says at (AskClose ResourceKind.FsHandle file))))
        (released_answer r answer (says at (AskClose ResourceKind.FsHandle file)))
        (λgiven.
          MkProd (OperandAnswer r) w given (after at (AskClose ResourceKind.FsHandle file)))
        (file_release_answer r answer (says at (AskClose ResourceKind.FsHandle file)))
  }

theorem file_release_answer
      (r : Type) (answer : OperandAnswer r) (said : Result ResourceError Unit)
    : Equal
        (OperandAnswer r)
        (opened_answer
          r
          (bracket_answer
            FileError
            (OperandAnswer r)
            (OperandAnswer r)
            (ResourceBodyErr (OperandAnswer r) (OperandAnswer r) answer)
            said))
        (released_answer r answer said) =
  match said {
    Ok done ↦
      match done {
        MkUnit ↦ Refl
      };
    Err error ↦
      match error {
        ResourceError.ResourceHostIO cause ↦
          file_unreleased r answer (ResourceError.ResourceHostIO cause);
        ResourceError.Closed ↦ Refl;
        ResourceError.MalformedResource ↦
          file_unreleased r answer ResourceError.MalformedResource;
        ResourceError.RightNotHeld held wanted ↦
          file_unreleased r answer (ResourceError.RightNotHeld held wanted);
        ResourceError.ReleaseFailed kind identity cause ↦
          file_unreleased r answer (ResourceError.ReleaseFailed kind identity cause);
        ResourceError.ResourceKindMismatch one other ↦
          file_unreleased r answer (ResourceError.ResourceKindMismatch one other);
        ResourceError.BufferLimit ↦ file_unreleased r answer ResourceError.BufferLimit;
        ResourceError.AllocationFailed ↦
          file_unreleased r answer ResourceError.AllocationFailed;
        ResourceError.InvalidOffset ↦ file_unreleased r answer ResourceError.InvalidOffset;
        ResourceError.InvalidBounds ↦ file_unreleased r answer ResourceError.InvalidBounds;
        ResourceError.NoProgress ↦ file_unreleased r answer ResourceError.NoProgress;
        ResourceError.MappingLimit ↦ file_unreleased r answer ResourceError.MappingLimit
      }
  }

theorem file_unreleased
      (r : Type) (answer : OperandAnswer r) (error : ResourceError)
    : Equal
        (OperandAnswer r)
        (file_answer r (ResourceUnreleased (OperandAnswer r) answer error))
        (with_failure r answer error) =
  match answer {
    OperandRead _ ↦ Refl;
    OperandUnclosed _ _ ↦ Refl;
    OperandUnopened _ ↦ Refl
  }

theorem bracket_is_allocating
      (r : Type)
      (w : Type)
      (after : w → HostRequest → w)
      (says : w → (q : HostRequest) → HostReply q)
      (told : Nat → w → Prod r w)
      (allocated : Prod (Result ResourceError Nat) w)
    : Equal
        (Prod (OperandAnswer r) w)
        (with_result
          (Result ResourceError (ResourceBracketResult r r))
          (OperandAnswer r)
          w
          (allocated_answer r)
          (bracket_told
            ResourceError
            r
            r
            w
            after
            says
            ResourceKind.Buffer
            (buffer_body_told r w told)
            allocated))
        (after_allocating r w after says told allocated) =
  match allocated {
    MkProd said world ↦
      match said {
        Err _ ↦ Refl;
        Ok buffer ↦ buffer_releases r w after says buffer (told buffer world)
      }
  }

theorem buffer_releases
      (r : Type)
      (w : Type)
      (after : w → HostRequest → w)
      (says : w → (q : HostRequest) → HostReply q)
      (buffer : Nat)
      (ended : Prod r w)
    : Equal
        (Prod (OperandAnswer r) w)
        (with_result
          (Result ResourceError (ResourceBracketResult r r))
          (OperandAnswer r)
          w
          (allocated_answer r)
          (settled
            ResourceError
            r
            r
            w
            says
            after
            ResourceKind.Buffer
            buffer
            (with_result r (ResourceBodyResult r r) w (ResourceBodyErr r r) ended)))
        (then_released
          r
          w
          after
          says
          ResourceKind.Buffer
          buffer
          (with_result r (OperandAnswer r) w (OperandRead r) ended)) =
  match ended {
    MkProd value at ↦
      cong
        (OperandAnswer r)
        (Prod (OperandAnswer r) w)
        (allocated_answer
          r
          (bracket_answer
            ResourceError
            r
            r
            (ResourceBodyErr r r value)
            (says at (AskClose ResourceKind.Buffer buffer))))
        (released_answer
          r
          (OperandRead r value)
          (says at (AskClose ResourceKind.Buffer buffer)))
        (λgiven.
          MkProd (OperandAnswer r) w given (after at (AskClose ResourceKind.Buffer buffer)))
        (buffer_release_answer r value (says at (AskClose ResourceKind.Buffer buffer)))
  }

theorem buffer_release_answer
      (r : Type) (value : r) (said : Result ResourceError Unit)
    : Equal
        (OperandAnswer r)
        (allocated_answer r (bracket_answer ResourceError r r (ResourceBodyErr r r value) said))
        (released_answer r (OperandRead r value) said) =
  match said {
    Ok done ↦
      match done {
        MkUnit ↦ Refl
      };
    Err error ↦
      match error {
        ResourceError.ResourceHostIO cause ↦ Refl;
        ResourceError.Closed ↦ Refl;
        ResourceError.MalformedResource ↦ Refl;
        ResourceError.RightNotHeld held wanted ↦ Refl;
        ResourceError.ReleaseFailed kind identity cause ↦ Refl;
        ResourceError.ResourceKindMismatch one other ↦ Refl;
        ResourceError.BufferLimit ↦ Refl;
        ResourceError.AllocationFailed ↦ Refl;
        ResourceError.InvalidOffset ↦ Refl;
        ResourceError.InvalidBounds ↦ Refl;
        ResourceError.NoProgress ↦ Refl;
        ResourceError.MappingLimit ↦ Refl
      }
  }

fn opened_answer
      (r : Type)
      (done : Result FileError (ResourceBracketResult (OperandAnswer r) (OperandAnswer r)))
    : OperandAnswer r =
  match done {
    Err (MkFileError _ _ cause) ↦ OperandUnopened r (ResourceError.ResourceHostIO cause);
    Ok bracket ↦ file_answer r (resource_bracket_end (OperandAnswer r) bracket)
  }

fn file_answer (r : Type) (ended : ResourceEnd (OperandAnswer r)) : OperandAnswer r =
  match ended {
    ResourceReleased answer ↦ answer;
    ResourceNoValue error ↦ OperandUnopened r error;
    ResourceUnreleased answer error ↦
      match answer {
        OperandRead value ↦ OperandUnclosed r value error;
        OperandUnclosed value earlier ↦ OperandUnclosed r value earlier;
        OperandUnopened earlier ↦ OperandUnopened r earlier
      }
  }

fn allocated_answer
      (r : Type) (done : Result ResourceError (ResourceBracketResult r r))
    : OperandAnswer r =
  match done {
    Err error ↦ OperandUnopened r error;
    Ok bracket ↦ buffer_answer r (resource_bracket_end r bracket)
  }

fn buffer_answer (r : Type) (ended : ResourceEnd r) : OperandAnswer r =
  match ended {
    ResourceReleased value ↦ OperandRead r value;
    ResourceUnreleased value error ↦ OperandUnclosed r value error;
    ResourceNoValue error ↦ OperandUnopened r error
  }
```

### Nothing is lost, and nothing comes twice

For every list of chances, the pieces that came and what is left join to the
octets. So when a read fails, the step has had exactly the octets before that
read.

```ken
pub theorem pieces_are_the_octets
      (e : Type) (end : Option e) (room : Nat) (reads : Nat)
    : (chances : List (Chance e))
      → (octets : List UInt8)
      → Equal
        (List UInt8)
        (octets_of_arrived e (arrivals e end room reads chances octets))
        octets =
  match reads {
    Zero ↦ λchances octets. Refl;
    Suc fewer ↦
      λchances octets.
        piece_and_the_others
          e
          end
          room
          fewer
          chances
          octets
          (pieces_are_the_octets e end room fewer)
          (reading e octets end room chances)
          (reads_piece e octets end room chances)
  }

theorem piece_and_the_others
      (e : Type)
      (end : Option e)
      (room : Nat)
      (reads : Nat)
      (chances : List (Chance e))
      (octets : List UInt8)
      (same : (chances : List (Chance e))
        → (octets : List UInt8)
        → Equal
        (List UInt8)
        (octets_of_arrived e (arrivals e end room reads chances octets))
        octets)
      (found : Reading e)
    : ReadsPiece e octets end found
      → Equal
        (List UInt8)
        (octets_of_arrived e (arrivals_onward e end room reads chances octets found))
        octets =
  match found {
    FindsEnd ↦ λ_. Refl;
    FindsError _ ↦ λ_. Refl;
    Finds x taken left ↦
      λpiece.
        trans
          (List UInt8)
          (octets_of_arrived
            e
            (piece_first
              e
              (Cons UInt8 x taken)
              (arrivals e end room reads (later (Chance e) chances) left)))
          (list_append UInt8 (Cons UInt8 x taken) left)
          octets
          (trans
            (List UInt8)
            (octets_of_arrived
              e
              (piece_first
                e
                (Cons UInt8 x taken)
                (arrivals e end room reads (later (Chance e) chances) left)))
            (list_append
              UInt8
              (Cons UInt8 x taken)
              (octets_of_arrived e (arrivals e end room reads (later (Chance e) chances) left)))
            (list_append UInt8 (Cons UInt8 x taken) left)
            (octets_of_first
              e
              (Cons UInt8 x taken)
              (arrivals e end room reads (later (Chance e) chances) left))
            (cong
              (List UInt8)
              (List UInt8)
              (octets_of_arrived e (arrivals e end room reads (later (Chance e) chances) left))
              left
              (list_append UInt8 (Cons UInt8 x taken))
              (same (later (Chance e) chances) left)))
          piece
  }

theorem octets_of_first
      (e : Type) (piece : List UInt8) (arrived : Arrived e)
    : Equal
        (List UInt8)
        (octets_of_arrived e (piece_first e piece arrived))
        (list_append UInt8 piece (octets_of_arrived e arrived)) =
  match arrived {
    MkArrived pieces _ left ↦
      (proof assoc for list_append) UInt8 piece (list_concat UInt8 pieces) left
  }
```

If no chance refuses, and there are more reads than octets, all octets come, and
then the end.

```ken
theorem all_pieces_arrive
      (e : Type) (room : Nat) (reads : Nat)
    : (chances : List (Chance e))
      → (octets : List UInt8)
      → NeverRefuses e chances
      → Within octets reads
      → ArrivedWhole e (arrivals e (None e) room reads chances octets) =
  match reads {
    Zero ↦ λchances octets well no. absurd no;
    Suc fewer ↦
      λchances octets well held.
        others_arrive
          e
          room
          fewer
          chances
          octets
          (all_pieces_arrive e room fewer)
          (later_never_refuses e chances well)
          held
          (reading e octets (None e) room chances)
          (reads_well e octets room chances well)
          (reads_piece e octets (None e) room chances)
  }

-- All octets came, and then the end.
fn ArrivedWhole (e : Type) (arrived : Arrived e) : Prop =
  match arrived {
    MkArrived _ ended left ↦
      match ended {
        AtTheEnd ↦ Equal (List UInt8) left (Nil UInt8);
        AtFailure _ ↦ Bottom;
        AtTheBound ↦ Bottom
      }
  }

theorem others_arrive
      (e : Type)
      (room : Nat)
      (reads : Nat)
      (chances : List (Chance e))
      (octets : List UInt8)
      (each : (chances : List (Chance e))
        → (octets : List UInt8)
        → NeverRefuses
        e
        chances
        → Within
        octets
        reads
        → ArrivedWhole
        e
        (arrivals e (None e) room reads chances octets))
      (well : NeverRefuses e (later (Chance e) chances))
      (held : Within octets (Suc reads))
      (found : Reading e)
    : ReadsWell e found
      → ReadsPiece e octets (None e) found
      → ArrivedWhole e (arrivals_onward e (None e) room reads chances octets found) =
  match found {
    FindsError _ ↦ λno _. absurd no;
    FindsEnd ↦ λ_ piece. piece.1;
    Finds x taken left ↦
      λ_ piece.
        first_arrives
          e
          (Cons UInt8 x taken)
          (arrivals e (None e) room reads (later (Chance e) chances) left)
          (each
            (later (Chance e) chances)
            left
            well
            (read_leaves_within octets reads x taken left piece held))
  }

theorem first_arrives
      (e : Type) (piece : List UInt8) (arrived : Arrived e)
    : ArrivedWhole e arrived → ArrivedWhole e (piece_first e piece arrived) =
  match arrived {
    MkArrived _ ended _ ↦
      match ended {
        AtTheEnd ↦ λwhole. whole;
        AtFailure _ ↦ λno. absurd no;
        AtTheBound ↦ λno. absurd no
      }
  }
```

`reads_to_the_end` and `reads_it_all` say how the reads end. If they end at the
end, nothing is left and no error stands behind the octets, in every world. If no
read is refused and there are more reads than octets, they always arrive there, or
at the error that stands behind the last octet.

```ken
pub fn ReadsToTheEnd (e : Type) (end : Option e) (arrived : Arrived e) : Prop =
  match arrived {
    MkArrived _ ended left ↦
      match ended {
        AtTheEnd ↦ And (Equal (List UInt8) left (Nil UInt8)) (Equal (Option e) end (None e));
        AtFailure _ ↦ Top;
        AtTheBound ↦ Top
      }
  }

pub fn ReadsItAll (e : Type) (end : Option e) (arrived : Arrived e) : Prop =
  match arrived {
    MkArrived _ ended left ↦
      match ended {
        AtTheEnd ↦ And (Equal (List UInt8) left (Nil UInt8)) (Equal (Option e) end (None e));
        AtFailure error ↦
          And (Equal (List UInt8) left (Nil UInt8)) (Equal (Option e) end (Some e error));
        AtTheBound ↦ Bottom
      }
  }

pub theorem reads_to_the_end
      (e : Type) (end : Option e) (room : Nat) (reads : Nat)
    : (chances : List (Chance e))
      → (octets : List UInt8)
      → ReadsToTheEnd e end (arrivals e end room reads chances octets) =
  match reads {
    Zero ↦ λ_ _. Proved;
    Suc fewer ↦
      λchances octets.
        onward_to_the_end
          e
          end
          room
          fewer
          (reads_to_the_end e end room fewer)
          chances
          octets
          (reading e octets end room chances)
          (reads_piece e octets end room chances)
  }

theorem onward_to_the_end
      (e : Type)
      (end : Option e)
      (room : Nat)
      (fewer : Nat)
      (rest : (chances : List (Chance e))
        → (octets : List UInt8)
        → ReadsToTheEnd
        e
        end
        (arrivals e end room fewer chances octets))
      (chances : List (Chance e))
      (octets : List UInt8)
      (found : Reading e)
    : ReadsPiece e octets end found
      → ReadsToTheEnd e end (arrivals_onward e end room fewer chances octets found) =
  match found {
    FindsEnd ↦ λended. ended;
    FindsError _ ↦ λ_. Proved;
    Finds x taken left ↦
      λ_.
        first_to_the_end
          e
          end
          (Cons UInt8 x taken)
          (arrivals e end room fewer (later (Chance e) chances) left)
          (rest (later (Chance e) chances) left)
  }

theorem first_to_the_end
      (e : Type) (end : Option e) (piece : List UInt8) (arrived : Arrived e)
    : ReadsToTheEnd e end arrived → ReadsToTheEnd e end (piece_first e piece arrived) =
  match arrived {
    MkArrived _ _ _ ↦ λheld. held
  }

pub theorem reads_it_all
      (e : Type) (end : Option e) (room : Nat) (reads : Nat)
    : (chances : List (Chance e))
      → (octets : List UInt8)
      → NeverRefuses e chances
      → Within octets reads
      → ReadsItAll e end (arrivals e end room reads chances octets) =
  match reads {
    Zero ↦ λ_ _ _ within. absurd within;
    Suc fewer ↦
      λchances octets calm within.
        onward_all
          e
          end
          room
          fewer
          (reads_it_all e end room fewer)
          chances
          octets
          calm
          within
          (reading e octets end room chances)
          (reads_piece e octets end room chances)
          (reads_calmly e octets end room chances calm)
  }

theorem onward_all
      (e : Type)
      (end : Option e)
      (room : Nat)
      (fewer : Nat)
      (rest : (chances : List (Chance e))
        → (octets : List UInt8)
        → NeverRefuses
        e
        chances
        → Within
        octets
        fewer
        → ReadsItAll
        e
        end
        (arrivals e end room fewer chances octets))
      (chances : List (Chance e))
      (octets : List UInt8)
      (calm : NeverRefuses e chances)
      (within : Within octets (Suc fewer))
      (found : Reading e)
    : ReadsPiece e octets end found
      → CalmRead e octets end found
      → ReadsItAll e end (arrivals_onward e end room fewer chances octets found) =
  match found {
    FindsEnd ↦ λended _. ended;
    FindsError _ ↦ λ_ at_end. at_end;
    Finds x taken left ↦
      λpiece _.
        first_all
          e
          end
          (Cons UInt8 x taken)
          (arrivals e end room fewer (later (Chance e) chances) left)
          (rest
            (later (Chance e) chances)
            left
            (later_never_refuses e chances calm)
            (read_leaves_within octets fewer x taken left piece within))
  }

theorem first_all
      (e : Type) (end : Option e) (piece : List UInt8) (arrived : Arrived e)
    : ReadsItAll e end arrived → ReadsItAll e end (piece_first e piece arrived) =
  match arrived {
    MkArrived _ _ _ ↦ λheld. held
  }

-- A host that refuses nothing gives an error only behind the last octet.
fn CalmRead (e : Type) (octets : List UInt8) (end : Option e) (found : Reading e) : Prop =
  match found {
    FindsError error ↦
      And (Equal (List UInt8) octets (Nil UInt8)) (Equal (Option e) end (Some e error));
    FindsEnd ↦ Top;
    Finds _ _ _ ↦ Top
  }

theorem reads_calmly
      (e : Type) (octets : List UInt8) (end : Option e) (room : Nat) (chances : List (Chance e))
    : NeverRefuses e chances → CalmRead e octets end (reading e octets end room chances) =
  match chances {
    Nil ↦
      match octets {
        Nil ↦
          match end {
            None ↦ λ_. Proved;
            Some _ ↦ λ_. (Proved, Refl)
          };
        Cons x rest ↦
          λcalm.
            well_is_calm
              e
              (Cons UInt8 x rest)
              end
              (reading e (Cons UInt8 x rest) (None e) room (Nil (Chance e)))
              (reads_well e (Cons UInt8 x rest) room (Nil (Chance e)) calm)
      };
    Cons chance more ↦
      match chance {
        Refuses _ ↦ λno. absurd no;
        Moves count ↦
          match octets {
            Nil ↦
              match end {
                None ↦ λ_. Proved;
                Some _ ↦ λ_. (Proved, Refl)
              };
            Cons x rest ↦
              λcalm.
                well_is_calm
                  e
                  (Cons UInt8 x rest)
                  end
                  (reading
                    e
                    (Cons UInt8 x rest)
                    (None e)
                    room
                    (Cons (Chance e) (Moves e count) more))
                  (reads_well
                    e
                    (Cons UInt8 x rest)
                    room
                    (Cons (Chance e) (Moves e count) more)
                    calm)
          }
      }
  }

theorem well_is_calm
      (e : Type) (octets : List UInt8) (end : Option e) (found : Reading e)
    : ReadsWell e found → CalmRead e octets end found =
  match found {
    FindsError _ ↦ λno. absurd no;
    FindsEnd ↦ λ_. Proved;
    Finds _ _ _ ↦ λ_. Proved
  }
```

### A run in the world

`feed_reads_the_file` and `feed_reads_standard_input`: if the step changes only
the output streams, the run changes only the parts in `Feeding`.

```ken
pub theorem feed_reads_the_file
      (s : Type)
      (r : Type)
      (world : World)
      (end : Option ResourceError)
      (metadata : Result ResourceError FileMetadata)
      (step : s → Bytes → World → Prod (Turn s r) World)
      (small : s → Bytes → Outputs → Prod (Turn s r) Outputs)
      (each : (state : s)
        → (octets : Bytes)
        → (reads : List (Chance ResourceError))
        → (left : List UInt8)
        → (window : Window)
        → (outputs : Outputs)
        → Equal
        (Prod (Turn s r) World)
        (step
          state
          octets
          (file_world world end metadata (MkFeeding ResourceError reads left window outputs)))
        (with_world
          (Turn s r)
          Outputs
          World
          (outputs_in ResourceError (file_world world end metadata) reads left window)
          (small state octets outputs)))
      (turns : Nat)
      (state : s)
      (feeding : Feeding ResourceError)
    : Equal
        (Prod (Fed s r) World)
        (feed_told
          s
          r
          World
          (piece_of_file
            s
            World
            after
            says
            (next_file (open_files world))
            (next_buffer (open_buffers world)))
          step
          turns
          state
          (file_world world end metadata feeding))
        (with_world
          (Fed s r)
          (Feeding ResourceError)
          World
          (file_world world end metadata)
          (feeding_told
            s
            r
            ResourceError
            same_reason
            end
            (room_of piece_length)
            small
            turns
            state
            feeding)) =
  fed_in_part
    s
    r
    ResourceError
    same_reason
    end
    (room_of piece_length)
    (file_world world end metadata)
    (file_source s world)
    step
    small
    (λstate feeding. file_turn s r world end metadata step small each state feeding)
    turns
    state
    feeding

pub theorem feed_reads_standard_input
      (s : Type)
      (r : Type)
      (world : World)
      (end : Option IOError)
      (step : s → Bytes → World → Prod (Turn s r) World)
      (small : s → Bytes → Outputs → Prod (Turn s r) Outputs)
      (each : (state : s)
        → (octets : Bytes)
        → (reads : List (Chance IOError))
        → (left : List UInt8)
        → (window : Window)
        → (outputs : Outputs)
        → Equal
        (Prod (Turn s r) World)
        (step
          state
          octets
          (input_world world end (MkFeeding IOError reads left window outputs)))
        (with_world
          (Turn s r)
          Outputs
          World
          (outputs_in IOError (input_world world end) reads left window)
          (small state octets outputs)))
      (turns : Nat)
      (state : s)
      (feeding : Feeding IOError)
    : Equal
        (Prod (Fed s r) World)
        (feed_told
          s
          r
          World
          (piece_of_input s World after says)
          step
          turns
          state
          (input_world world end feeding))
        (with_world
          (Fed s r)
          (Feeding IOError)
          World
          (input_world world end)
          (feeding_told
            s
            r
            IOError
            ResourceError.ResourceHostIO
            end
            (room_of piece_length)
            small
            turns
            state
            feeding)) =
  fed_in_part
    s
    r
    IOError
    ResourceError.ResourceHostIO
    end
    (room_of piece_length)
    (input_world world end)
    (input_source s)
    step
    small
    (λstate feeding. input_turn s r world end step small each state feeding)
    turns
    state
    feeding
```

```ken
fn file_source (s : Type) (world : World) : s → World → Prod InputChunk World =
  piece_of_file
    s
    World
    after
    says
    (next_file (open_files world))
    (next_buffer (open_buffers world))

theorem file_turn
      (s : Type)
      (r : Type)
      (world : World)
      (end : Option ResourceError)
      (metadata : Result ResourceError FileMetadata)
      (step : s → Bytes → World → Prod (Turn s r) World)
      (small : s → Bytes → Outputs → Prod (Turn s r) Outputs)
      (each : (state : s)
        → (octets : Bytes)
        → (reads : List (Chance ResourceError))
        → (left : List UInt8)
        → (window : Window)
        → (outputs : Outputs)
        → Equal
        (Prod (Turn s r) World)
        (step
          state
          octets
          (file_world world end metadata (MkFeeding ResourceError reads left window outputs)))
        (with_world
          (Turn s r)
          Outputs
          World
          (outputs_in ResourceError (file_world world end metadata) reads left window)
          (small state octets outputs)))
      (state : s)
      (feeding : Feeding ResourceError)
    : Equal
        (Prod (Turn s (Fed s r)) World)
        (piece_told
          s
          r
          World
          (file_source s world)
          step
          state
          (file_world world end metadata feeding))
        (with_world
          (Turn s (Fed s r))
          (Feeding ResourceError)
          World
          (file_world world end metadata)
          (feeding_piece
            s
            r
            ResourceError
            same_reason
            end
            (room_of piece_length)
            small
            state
            feeding)) =
  match feeding {
    MkFeeding reads left window outputs ↦
      match outputs {
        MkOutputs out err ↦
          let meanwhile : World =
            with_error
              (with_output
                (with_chances world reads (buffer_chances world) (release_chances world))
                out)
              err
          in
            trans
              (Prod (Turn s (Fed s r)) World)
              (chunk_taken
                s
                r
                World
                step
                state
                (file_source
                  s
                  world
                  state
                  (open_file
                    (open_buffer meanwhile piece_length window)
                    (MkModelFile left end metadata))))
              (chunk_taken
                s
                r
                World
                step
                state
                (chunk_from
                  (read_spent meanwhile)
                  piece_length
                  left
                  end
                  metadata
                  (reading ResourceError left end (room_of piece_length) reads)))
              (with_world
                (Turn s (Fed s r))
                (Feeding ResourceError)
                World
                (file_world world end metadata)
                (feeding_found
                  s
                  r
                  ResourceError
                  same_reason
                  small
                  state
                  (later (Chance ResourceError) reads)
                  left
                  (MkOutputs out err)
                  (reading ResourceError left end (room_of piece_length) reads)))
              (cong
                (Prod InputChunk World)
                (Prod (Turn s (Fed s r)) World)
                (file_source
                  s
                  world
                  state
                  (open_file
                    (open_buffer meanwhile piece_length window)
                    (MkModelFile left end metadata)))
                (chunk_from
                  (read_spent meanwhile)
                  piece_length
                  left
                  end
                  metadata
                  (reading ResourceError left end (room_of piece_length) reads))
                (chunk_taken s r World step state)
                (next_chunk_read meanwhile piece_length window left end metadata piece_length))
              (file_found
                s
                r
                world
                end
                metadata
                step
                small
                each
                state
                (later (Chance ResourceError) reads)
                left
                out
                err
                (reading ResourceError left end (room_of piece_length) reads))
      }
  }

theorem file_found
      (s : Type)
      (r : Type)
      (world : World)
      (end : Option ResourceError)
      (metadata : Result ResourceError FileMetadata)
      (step : s → Bytes → World → Prod (Turn s r) World)
      (small : s → Bytes → Outputs → Prod (Turn s r) Outputs)
      (each : (state : s)
        → (octets : Bytes)
        → (reads : List (Chance ResourceError))
        → (left : List UInt8)
        → (window : Window)
        → (outputs : Outputs)
        → Equal
        (Prod (Turn s r) World)
        (step
          state
          octets
          (file_world world end metadata (MkFeeding ResourceError reads left window outputs)))
        (with_world
          (Turn s r)
          Outputs
          World
          (outputs_in ResourceError (file_world world end metadata) reads left window)
          (small state octets outputs)))
      (state : s)
      (reads : List (Chance ResourceError))
      (left : List UInt8)
      (out : ModelOutput)
      (err : ModelOutput)
      (found : Reading ResourceError)
    : Equal
        (Prod (Turn s (Fed s r)) World)
        (chunk_taken
          s
          r
          World
          step
          state
          (chunk_from
            (with_error
              (with_output
                (with_chances world reads (buffer_chances world) (release_chances world))
                out)
              err)
            piece_length
            left
            end
            metadata
            found))
        (with_world
          (Turn s (Fed s r))
          (Feeding ResourceError)
          World
          (file_world world end metadata)
          (feeding_found
            s
            r
            ResourceError
            same_reason
            small
            state
            reads
            left
            (MkOutputs out err)
            found)) =
  match found {
    FindsEnd ↦ Refl;
    FindsError _ ↦ Refl;
    Finds x taken rest ↦
      let
        octets : Bytes = list_to_bytes (Cons UInt8 x taken);
        window : Window = MkWindow 0 (Cons UInt8 x taken)
      in
        stepped_in_part
          s
          r
          ResourceError
          (file_world world end metadata)
          reads
          rest
          window
          (step
            state
            octets
            (file_world
              world
              end
              metadata
              (MkFeeding ResourceError reads rest window (MkOutputs out err))))
          (small state octets (MkOutputs out err))
          (each state octets reads rest window (MkOutputs out err))
  }

fn input_source (s : Type) (state : s) (at : World) : Prod InputChunk World =
  piece_of_input s World after says state at

theorem input_turn
      (s : Type)
      (r : Type)
      (world : World)
      (end : Option IOError)
      (step : s → Bytes → World → Prod (Turn s r) World)
      (small : s → Bytes → Outputs → Prod (Turn s r) Outputs)
      (each : (state : s)
        → (octets : Bytes)
        → (reads : List (Chance IOError))
        → (left : List UInt8)
        → (window : Window)
        → (outputs : Outputs)
        → Equal
        (Prod (Turn s r) World)
        (step
          state
          octets
          (input_world world end (MkFeeding IOError reads left window outputs)))
        (with_world
          (Turn s r)
          Outputs
          World
          (outputs_in IOError (input_world world end) reads left window)
          (small state octets outputs)))
      (state : s)
      (feeding : Feeding IOError)
    : Equal
        (Prod (Turn s (Fed s r)) World)
        (piece_told s r World (input_source s) step state (input_world world end feeding))
        (with_world
          (Turn s (Fed s r))
          (Feeding IOError)
          World
          (input_world world end)
          (feeding_piece
            s
            r
            IOError
            ResourceError.ResourceHostIO
            end
            (room_of piece_length)
            small
            state
            feeding)) =
  match feeding {
    MkFeeding reads left window outputs ↦
      match outputs {
        MkOutputs out err ↦
          input_found
            s
            r
            world
            end
            step
            small
            each
            state
            (later (Chance IOError) reads)
            left
            reads
            out
            err
            (reading IOError left end (room_of piece_length) reads)
      }
  }

-- The world after a read of standard input that came to this.
fn input_taken
      (world : World)
      (end : Option IOError)
      (reads : List (Chance IOError))
      (left : List UInt8)
      (before : List (Chance IOError))
      (out : ModelOutput)
      (err : ModelOutput)
      (found : Reading IOError)
    : Prod InputChunk World =
  let read : InputStep =
    input_read left end reads found
  in
    MkProd
      InputChunk
      World
      (input_chunk (input_answer read))
      (with_input
        (with_error (with_output (with_input world (MkModelInput left end before)) out) err)
        (input_left read))

theorem input_found
      (s : Type)
      (r : Type)
      (world : World)
      (end : Option IOError)
      (step : s → Bytes → World → Prod (Turn s r) World)
      (small : s → Bytes → Outputs → Prod (Turn s r) Outputs)
      (each : (state : s)
        → (octets : Bytes)
        → (reads : List (Chance IOError))
        → (left : List UInt8)
        → (window : Window)
        → (outputs : Outputs)
        → Equal
        (Prod (Turn s r) World)
        (step
          state
          octets
          (input_world world end (MkFeeding IOError reads left window outputs)))
        (with_world
          (Turn s r)
          Outputs
          World
          (outputs_in IOError (input_world world end) reads left window)
          (small state octets outputs)))
      (state : s)
      (reads : List (Chance IOError))
      (left : List UInt8)
      (before : List (Chance IOError))
      (out : ModelOutput)
      (err : ModelOutput)
      (found : Reading IOError)
    : Equal
        (Prod (Turn s (Fed s r)) World)
        (chunk_taken
          s
          r
          World
          step
          state
          (input_taken world end reads left before out err found))
        (with_world
          (Turn s (Fed s r))
          (Feeding IOError)
          World
          (input_world world end)
          (feeding_found
            s
            r
            IOError
            ResourceError.ResourceHostIO
            small
            state
            reads
            left
            (MkOutputs out err)
            found)) =
  match found {
    FindsEnd ↦ Refl;
    FindsError _ ↦ Refl;
    Finds x taken rest ↦
      let
        octets : Bytes = list_to_bytes (Cons UInt8 x taken);
        window : Window = MkWindow 0 (Cons UInt8 x taken)
      in
        stepped_in_part
          s
          r
          IOError
          (input_world world end)
          reads
          rest
          window
          (step
            state
            octets
            (input_world world end (MkFeeding IOError reads rest window (MkOutputs out err))))
          (small state octets (MkOutputs out err))
          (each state octets reads rest window (MkOutputs out err))
  }

-- A whole run in the world is the run on the parts, if each turn is.
theorem fed_in_part
      (s : Type)
      (r : Type)
      (e : Type)
      (reason : e → ResourceError)
      (end : Option e)
      (room : Nat)
      (whole : Feeding e → World)
      (source : s → World → Prod InputChunk World)
      (step : s → Bytes → World → Prod (Turn s r) World)
      (small : s → Bytes → Outputs → Prod (Turn s r) Outputs)
      (each : (state : s)
        → (feeding : Feeding e)
        → Equal
        (Prod (Turn s (Fed s r)) World)
        (piece_told s r World source step state (whole feeding))
        (with_world
          (Turn s (Fed s r))
          (Feeding e)
          World
          whole
          (feeding_piece s r e reason end room small state feeding)))
      (turns : Nat)
      (state : s)
      (feeding : Feeding e)
    : Equal
        (Prod (Fed s r) World)
        (feed_told s r World source step turns state (whole feeding))
        (with_world
          (Fed s r)
          (Feeding e)
          World
          whole
          (feeding_told s r e reason end room small turns state feeding)) =
  trans
    (Prod (Fed s r) World)
    (feed_told s r World source step turns state (whole feeding))
    (with_result
      (Turn s (Fed s r))
      (Fed s r)
      World
      (fed_at_last s r)
      (with_world
        (Turn s (Fed s r))
        (Feeding e)
        World
        whole
        (in_a_row
          s
          (Fed s r)
          (Feeding e)
          (feeding_piece s r e reason end room small)
          turns
          state
          feeding)))
    (with_world
      (Fed s r)
      (Feeding e)
      World
      whole
      (feeding_told s r e reason end room small turns state feeding))
    (cong
      (Prod (Turn s (Fed s r)) World)
      (Prod (Fed s r) World)
      (in_a_row
        s
        (Fed s r)
        World
        (piece_told s r World source step)
        turns
        state
        (whole feeding))
      (with_world
        (Turn s (Fed s r))
        (Feeding e)
        World
        whole
        (in_a_row
          s
          (Fed s r)
          (Feeding e)
          (feeding_piece s r e reason end room small)
          turns
          state
          feeding))
      (with_result (Turn s (Fed s r)) (Fed s r) World (fed_at_last s r))
      (row_in_part
        s
        (Fed s r)
        (Feeding e)
        World
        whole
        (feeding_piece s r e reason end room small)
        (piece_told s r World source step)
        each
        turns
        state
        feeding))
    (result_then_world
      (Turn s (Fed s r))
      (Fed s r)
      (Feeding e)
      World
      (fed_at_last s r)
      whole
      (in_a_row
        s
        (Fed s r)
        (Feeding e)
        (feeding_piece s r e reason end room small)
        turns
        state
        feeding))

theorem result_then_world
      (x : Type)
      (r : Type)
      (v : Type)
      (w : Type)
      (convert : x → r)
      (whole : v → w)
      (ended : Prod x v)
    : Equal
        (Prod r w)
        (with_result x r w convert (with_world x v w whole ended))
        (with_world r v w whole (with_result x r v convert ended)) =
  match ended {
    MkProd _ _ ↦ Refl
  }

theorem stepped_in_part
      (s : Type)
      (r : Type)
      (e : Type)
      (whole : Feeding e → World)
      (reads : List (Chance e))
      (left : List UInt8)
      (window : Window)
      (stepped : Prod (Turn s r) World)
      (small : Prod (Turn s r) Outputs)
      (same : Equal
        (Prod (Turn s r) World)
        stepped
        (with_world (Turn s r) Outputs World (outputs_in e whole reads left window) small))
    : Equal
        (Prod (Turn s (Fed s r)) World)
        (with_result (Turn s r) (Turn s (Fed s r)) World (fed_turn s r) stepped)
        (with_world
          (Turn s (Fed s r))
          (Feeding e)
          World
          whole
          (with_world
            (Turn s (Fed s r))
            Outputs
            (Feeding e)
            (MkFeeding e reads left window)
            (with_result (Turn s r) (Turn s (Fed s r)) Outputs (fed_turn s r) small))) =
  trans
    (Prod (Turn s (Fed s r)) World)
    (with_result (Turn s r) (Turn s (Fed s r)) World (fed_turn s r) stepped)
    (with_result
      (Turn s r)
      (Turn s (Fed s r))
      World
      (fed_turn s r)
      (with_world (Turn s r) Outputs World (outputs_in e whole reads left window) small))
    (with_world
      (Turn s (Fed s r))
      (Feeding e)
      World
      whole
      (with_world
        (Turn s (Fed s r))
        Outputs
        (Feeding e)
        (MkFeeding e reads left window)
        (with_result (Turn s r) (Turn s (Fed s r)) Outputs (fed_turn s r) small)))
    (cong
      (Prod (Turn s r) World)
      (Prod (Turn s (Fed s r)) World)
      stepped
      (with_world (Turn s r) Outputs World (outputs_in e whole reads left window) small)
      (with_result (Turn s r) (Turn s (Fed s r)) World (fed_turn s r))
      same)
    (small_in_whole s r e whole reads left window small)

theorem small_in_whole
      (s : Type)
      (r : Type)
      (e : Type)
      (whole : Feeding e → World)
      (reads : List (Chance e))
      (left : List UInt8)
      (window : Window)
      (small : Prod (Turn s r) Outputs)
    : Equal
        (Prod (Turn s (Fed s r)) World)
        (with_result
          (Turn s r)
          (Turn s (Fed s r))
          World
          (fed_turn s r)
          (with_world (Turn s r) Outputs World (outputs_in e whole reads left window) small))
        (with_world
          (Turn s (Fed s r))
          (Feeding e)
          World
          whole
          (with_world
            (Turn s (Fed s r))
            Outputs
            (Feeding e)
            (MkFeeding e reads left window)
            (with_result (Turn s r) (Turn s (Fed s r)) Outputs (fed_turn s r) small))) =
  match small {
    MkProd _ _ ↦ Refl
  }
```

### The step over the pieces

`feed_folds_the_pieces`: what the step ends with, and the output, are those of
the step over the pieces. That holds also if a read fails or the bound is
reached. `feed_takes_the_whole_input`: if no read is refused, those pieces join
to the whole input, and the run ends with its end.

```ken
pub theorem feed_folds_the_pieces
      (s : Type)
      (r : Type)
      (e : Type)
      (reason : e → ResourceError)
      (end : Option e)
      (room : Nat)
      (step : s → Bytes → Outputs → Prod (Turn s r) Outputs)
      (turns : Nat)
      (state : s)
      (reads : List (Chance e))
      (left : List UInt8)
      (window : Window)
      (outputs : Outputs)
    : Equal
        (Prod (Fed s r) Outputs)
        (with_world
          (Fed s r)
          (Feeding e)
          Outputs
          (outputs_of e)
          (feeding_told
            s
            r
            e
            reason
            end
            room
            step
            turns
            state
            (MkFeeding e reads left window outputs)))
        (fed_arrived
          s
          r
          Outputs
          e
          reason
          step
          (arrivals e end room turns reads left)
          state
          outputs) =
  row_folds_the_pieces s r e reason end room step turns state reads left window outputs

pub theorem feed_takes_the_whole_input
      (s : Type)
      (r : Type)
      (e : Type)
      (reason : e → ResourceError)
      (room : Nat)
      (step : s → Bytes → Outputs → Prod (Turn s r) Outputs)
      (turns : Nat)
      (state : s)
      (reads : List (Chance e))
      (left : List UInt8)
      (window : Window)
      (outputs : Outputs)
      (well : NeverRefuses e reads)
      (held : Within left turns)
    : And
        (Equal
          (Prod (Fed s r) Outputs)
          (with_world
            (Fed s r)
            (Feeding e)
            Outputs
            (outputs_of e)
            (feeding_told
              s
              r
              e
              reason
              (None e)
              room
              step
              turns
              state
              (MkFeeding e reads left window outputs)))
          (fed_pieces
            s
            r
            Outputs
            e
            reason
            step
            (AtTheEnd e)
            (whole_pieces e room turns reads left)
            state
            outputs))
        (Equal (List UInt8) (list_concat UInt8 (whole_pieces e room turns reads left)) left) =
  let
    arrived : Arrived e = arrivals e (None e) room turns reads left;
    known : And
      (Equal
        (Prod (Fed s r) Outputs)
        (fed_arrived s r Outputs e reason step arrived state outputs)
        (fed_pieces s r Outputs e reason step (AtTheEnd e) (pieces_of e arrived) state outputs))
      (Equal (List UInt8) (list_concat UInt8 (pieces_of e arrived)) left) =
      arrived_whole
        s
        r
        Outputs
        e
        reason
        step
        state
        outputs
        left
        arrived
        (all_pieces_arrive e room turns reads left well held)
        (pieces_are_the_octets e (None e) room turns reads left)
  in
    (trans
      (Prod (Fed s r) Outputs)
      (with_world
        (Fed s r)
        (Feeding e)
        Outputs
        (outputs_of e)
        (feeding_told
          s
          r
          e
          reason
          (None e)
          room
          step
          turns
          state
          (MkFeeding e reads left window outputs)))
      (fed_arrived s r Outputs e reason step arrived state outputs)
      (fed_pieces s r Outputs e reason step (AtTheEnd e) (pieces_of e arrived) state outputs)
      (feed_folds_the_pieces
        s
        r
        e
        reason
        (None e)
        room
        step
        turns
        state
        reads
        left
        window
        outputs)
      (known.1),
      known.2)
```

```ken
theorem arrived_whole
      (s : Type)
      (r : Type)
      (w : Type)
      (e : Type)
      (reason : e → ResourceError)
      (step : s → Bytes → w → Prod (Turn s r) w)
      (state : s)
      (world : w)
      (octets : List UInt8)
      (arrived : Arrived e)
    : ArrivedWhole e arrived
      → Equal (List UInt8) (octets_of_arrived e arrived) octets
      → And
        (Equal
          (Prod (Fed s r) w)
          (fed_arrived s r w e reason step arrived state world)
          (fed_pieces s r w e reason step (AtTheEnd e) (pieces_of e arrived) state world))
        (Equal (List UInt8) (list_concat UInt8 (pieces_of e arrived)) octets) =
  match arrived {
    MkArrived pieces ended left ↦
      match ended {
        AtFailure _ ↦ λno _. absurd no;
        AtTheBound ↦ λno _. absurd no;
        AtTheEnd ↦
          λempty same.
            (Refl,
              trans
                (List UInt8)
                (list_concat UInt8 pieces)
                (list_append UInt8 (list_concat UInt8 pieces) left)
                octets
                (sym
                  (List UInt8)
                  (list_append UInt8 (list_concat UInt8 pieces) left)
                  (list_concat UInt8 pieces)
                  (trans
                    (List UInt8)
                    (list_append UInt8 (list_concat UInt8 pieces) left)
                    (list_append UInt8 (list_concat UInt8 pieces) (Nil UInt8))
                    (list_concat UInt8 pieces)
                    (cong
                      (List UInt8)
                      (List UInt8)
                      left
                      (Nil UInt8)
                      (list_append UInt8 (list_concat UInt8 pieces))
                      empty)
                    ((proof right_unit for list_append) UInt8 (list_concat UInt8 pieces))))
                same)
      }
  }

fn output_of_run
      (s : Type) (r : Type) (e : Type) (ended : Prod (Turn s (Fed s r)) (Feeding e))
    : Prod (Fed s r) Outputs =
  with_world
    (Fed s r)
    (Feeding e)
    Outputs
    (outputs_of e)
    (with_result (Turn s (Fed s r)) (Fed s r) (Feeding e) (fed_at_last s r) ended)

theorem row_folds_the_pieces
      (s : Type)
      (r : Type)
      (e : Type)
      (reason : e → ResourceError)
      (end : Option e)
      (room : Nat)
      (step : s → Bytes → Outputs → Prod (Turn s r) Outputs)
      (turns : Nat)
    : (state : s)
      → (reads : List (Chance e))
      → (left : List UInt8)
      → (window : Window)
      → (outputs : Outputs)
      → Equal
        (Prod (Fed s r) Outputs)
        (output_of_run
          s
          r
          e
          (in_a_row
            s
            (Fed s r)
            (Feeding e)
            (feeding_piece s r e reason end room step)
            turns
            state
            (MkFeeding e reads left window outputs)))
        (fed_arrived
          s
          r
          Outputs
          e
          reason
          step
          (arrivals e end room turns reads left)
          state
          outputs) =
  match turns {
    Zero ↦ λstate reads left window outputs. Refl;
    Suc fewer ↦
      λstate reads left window outputs.
        found_folds_the_pieces
          s
          r
          e
          reason
          end
          room
          step
          fewer
          (row_folds_the_pieces s r e reason end room step fewer)
          state
          reads
          left
          outputs
          (reading e left end room reads)
  }

theorem found_folds_the_pieces
      (s : Type)
      (r : Type)
      (e : Type)
      (reason : e → ResourceError)
      (end : Option e)
      (room : Nat)
      (step : s → Bytes → Outputs → Prod (Turn s r) Outputs)
      (turns : Nat)
      (same : (state : s)
        → (reads : List (Chance e))
        → (left : List UInt8)
        → (window : Window)
        → (outputs : Outputs)
        → Equal
        (Prod (Fed s r) Outputs)
        (output_of_run
          s
          r
          e
          (in_a_row
            s
            (Fed s r)
            (Feeding e)
            (feeding_piece s r e reason end room step)
            turns
            state
            (MkFeeding e reads left window outputs)))
        (fed_arrived
          s
          r
          Outputs
          e
          reason
          step
          (arrivals e end room turns reads left)
          state
          outputs))
      (state : s)
      (reads : List (Chance e))
      (left : List UInt8)
      (outputs : Outputs)
      (found : Reading e)
    : Equal
        (Prod (Fed s r) Outputs)
        (output_of_run
          s
          r
          e
          (row_onward
            s
            (Fed s r)
            (Feeding e)
            (feeding_piece s r e reason end room step)
            turns
            (feeding_found
              s
              r
              e
              reason
              step
              state
              (later (Chance e) reads)
              left
              outputs
              found)))
        (fed_arrived
          s
          r
          Outputs
          e
          reason
          step
          (arrivals_onward e end room turns reads left found)
          state
          outputs) =
  match found {
    FindsEnd ↦ Refl;
    FindsError _ ↦ Refl;
    Finds x taken rest ↦
      let
        arrived : Arrived e = arrivals e end room turns (later (Chance e) reads) rest;
        window : Window = MkWindow 0 (Cons UInt8 x taken);
        given : Prod (Turn s r) Outputs =
          step state (list_to_bytes (Cons UInt8 x taken)) outputs
      in
        trans
          (Prod (Fed s r) Outputs)
          (output_of_run
            s
            r
            e
            (row_onward
              s
              (Fed s r)
              (Feeding e)
              (feeding_piece s r e reason end room step)
              turns
              (with_world
                (Turn s (Fed s r))
                Outputs
                (Feeding e)
                (MkFeeding e (later (Chance e) reads) rest window)
                (with_result (Turn s r) (Turn s (Fed s r)) Outputs (fed_turn s r) given))))
          (fed_then s r Outputs e reason step arrived given)
          (fed_arrived
            s
            r
            Outputs
            e
            reason
            step
            (piece_first e (Cons UInt8 x taken) arrived)
            state
            outputs)
          (stepped_folds_the_pieces
            s
            r
            e
            reason
            end
            room
            step
            turns
            same
            (later (Chance e) reads)
            rest
            window
            given)
          (fed_first s r Outputs e reason step (Cons UInt8 x taken) arrived state outputs)
  }

theorem stepped_folds_the_pieces
      (s : Type)
      (r : Type)
      (e : Type)
      (reason : e → ResourceError)
      (end : Option e)
      (room : Nat)
      (step : s → Bytes → Outputs → Prod (Turn s r) Outputs)
      (turns : Nat)
      (same : (state : s)
        → (reads : List (Chance e))
        → (left : List UInt8)
        → (window : Window)
        → (outputs : Outputs)
        → Equal
        (Prod (Fed s r) Outputs)
        (output_of_run
          s
          r
          e
          (in_a_row
            s
            (Fed s r)
            (Feeding e)
            (feeding_piece s r e reason end room step)
            turns
            state
            (MkFeeding e reads left window outputs)))
        (fed_arrived
          s
          r
          Outputs
          e
          reason
          step
          (arrivals e end room turns reads left)
          state
          outputs))
      (reads : List (Chance e))
      (left : List UInt8)
      (window : Window)
      (given : Prod (Turn s r) Outputs)
    : Equal
        (Prod (Fed s r) Outputs)
        (output_of_run
          s
          r
          e
          (row_onward
            s
            (Fed s r)
            (Feeding e)
            (feeding_piece s r e reason end room step)
            turns
            (with_world
              (Turn s (Fed s r))
              Outputs
              (Feeding e)
              (MkFeeding e reads left window)
              (with_result (Turn s r) (Turn s (Fed s r)) Outputs (fed_turn s r) given))))
        (fed_then s r Outputs e reason step (arrivals e end room turns reads left) given) =
  match given {
    MkProd turn outputs ↦
      match turn {
        Done _ ↦ Refl;
        Again state ↦ same state reads left window outputs
      }
  }

fn fed_then
      (s : Type)
      (r : Type)
      (w : Type)
      (e : Type)
      (reason : e → ResourceError)
      (step : s → Bytes → w → Prod (Turn s r) w)
      (arrived : Arrived e)
      (given : Prod (Turn s r) w)
    : Prod (Fed s r) w =
  match given {
    MkProd turn world ↦
      match turn {
        Done value ↦ MkProd (Fed s r) w (FedUntil s r value) world;
        Again state ↦ fed_arrived s r w e reason step arrived state world
      }
  }

theorem fed_first
      (s : Type)
      (r : Type)
      (w : Type)
      (e : Type)
      (reason : e → ResourceError)
      (step : s → Bytes → w → Prod (Turn s r) w)
      (piece : List UInt8)
      (arrived : Arrived e)
      (state : s)
      (world : w)
    : Equal
        (Prod (Fed s r) w)
        (fed_then s r w e reason step arrived (step state (list_to_bytes piece) world))
        (fed_arrived s r w e reason step (piece_first e piece arrived) state world) =
  match arrived {
    MkArrived _ _ _ ↦ Refl
  }
```

`feed_leaves` says what is left behind: the octets that the reads left, unless the
step stopped the run, and chances that refuse nothing if none did before.

```ken
pub fn Leaves
      (s : Type)
      (r : Type)
      (e : Type)
      (reads : List (Chance e))
      (arrived : Arrived e)
      (ended : Prod (Fed s r) (Feeding e))
    : Prop =
  match ended {
    MkProd fed feeding ↦
      match feeding {
        MkFeeding others left _ _ ↦
          And
            (NeverRefuses e reads → NeverRefuses e others)
            (LeftSo s r fed (Equal (List UInt8) left (left_of e arrived)))
      }
  }

pub fn LeftSo (s : Type) (r : Type) (fed : Fed s r) (claim : Prop) : Prop =
  match fed {
    FedToEnd _ ↦ claim;
    FedToFailure _ _ ↦ claim;
    FedUntil _ ↦ Top
  }

pub fn left_of (e : Type) (arrived : Arrived e) : List UInt8 =
  match arrived {
    MkArrived _ _ left ↦ left
  }

pub theorem feed_leaves
      (s : Type)
      (r : Type)
      (e : Type)
      (reason : e → ResourceError)
      (end : Option e)
      (room : Nat)
      (step : s → Bytes → Outputs → Prod (Turn s r) Outputs)
      (turns : Nat)
    : (state : s)
      → (reads : List (Chance e))
      → (left : List UInt8)
      → (window : Window)
      → (outputs : Outputs)
      → Leaves s r e reads
        (arrivals e end room turns reads left)
        (feeding_told
          s
          r
          e
          reason
          end
          room
          step
          turns
          state
          (MkFeeding e reads left window outputs)) =
  match turns {
    Zero ↦ λ_ _ _ _ _. (λcalm.calm, Refl);
    Suc fewer ↦
      λstate reads left window outputs.
        found_leaves
          s
          r
          e
          reason
          end
          room
          step
          fewer
          (feed_leaves s r e reason end room step fewer)
          state
          reads
          left
          outputs
          (reading e left end room reads)
  }

theorem found_leaves
      (s : Type)
      (r : Type)
      (e : Type)
      (reason : e → ResourceError)
      (end : Option e)
      (room : Nat)
      (step : s → Bytes → Outputs → Prod (Turn s r) Outputs)
      (turns : Nat)
      (rest : (state : s)
        → (reads : List (Chance e))
        → (left : List UInt8)
        → (window : Window)
        → (outputs : Outputs)
        → Leaves
        s
        r
        e
        reads
        (arrivals e end room turns reads left)
        (feeding_told
          s
          r
          e
          reason
          end
          room
          step
          turns
          state
          (MkFeeding e reads left window outputs)))
      (state : s)
      (reads : List (Chance e))
      (left : List UInt8)
      (outputs : Outputs)
      (found : Reading e)
    : Leaves s r e reads
        (arrivals_onward e end room turns reads left found)
        (with_result
          (Turn s (Fed s r))
          (Fed s r)
          (Feeding e)
          (fed_at_last s r)
          (row_onward
            s
            (Fed s r)
            (Feeding e)
            (feeding_piece s r e reason end room step)
            turns
            (feeding_found
              s
              r
              e
              reason
              step
              state
              (later (Chance e) reads)
              left
              outputs
              found))) =
  match found {
    FindsEnd ↦ (later_never_refuses e reads, Refl);
    FindsError _ ↦ (later_never_refuses e reads, Refl);
    Finds x taken others ↦
      stepped_leaves
        s
        r
        e
        reason
        end
        room
        step
        turns
        rest
        reads
        others
        (Cons UInt8 x taken)
        (MkWindow 0 (Cons UInt8 x taken))
        (step state (list_to_bytes (Cons UInt8 x taken)) outputs)
  }

theorem stepped_leaves
      (s : Type)
      (r : Type)
      (e : Type)
      (reason : e → ResourceError)
      (end : Option e)
      (room : Nat)
      (step : s → Bytes → Outputs → Prod (Turn s r) Outputs)
      (turns : Nat)
      (rest : (state : s)
        → (reads : List (Chance e))
        → (left : List UInt8)
        → (window : Window)
        → (outputs : Outputs)
        → Leaves
        s
        r
        e
        reads
        (arrivals e end room turns reads left)
        (feeding_told
          s
          r
          e
          reason
          end
          room
          step
          turns
          state
          (MkFeeding e reads left window outputs)))
      (reads : List (Chance e))
      (left : List UInt8)
      (piece : List UInt8)
      (window : Window)
      (given : Prod (Turn s r) Outputs)
    : Leaves s r e reads
        (piece_first e piece (arrivals e end room turns (later (Chance e) reads) left))
        (with_result
          (Turn s (Fed s r))
          (Fed s r)
          (Feeding e)
          (fed_at_last s r)
          (row_onward
            s
            (Fed s r)
            (Feeding e)
            (feeding_piece s r e reason end room step)
            turns
            (with_world
              (Turn s (Fed s r))
              Outputs
              (Feeding e)
              (MkFeeding e (later (Chance e) reads) left window)
              (with_result (Turn s r) (Turn s (Fed s r)) Outputs (fed_turn s r) given)))) =
  match given {
    MkProd turn outputs ↦
      match turn {
        Done _ ↦ (later_never_refuses e reads, Proved);
        Again next ↦
          first_leaves
            s
            r
            e
            reads
            piece
            (arrivals e end room turns (later (Chance e) reads) left)
            (feeding_told
              s
              r
              e
              reason
              end
              room
              step
              turns
              next
              (MkFeeding e (later (Chance e) reads) left window outputs))
            (rest next (later (Chance e) reads) left window outputs)
      }
  }

theorem first_leaves
      (s : Type)
      (r : Type)
      (e : Type)
      (reads : List (Chance e))
      (piece : List UInt8)
      (arrived : Arrived e)
      (ended : Prod (Fed s r) (Feeding e))
    : Leaves s r e (later (Chance e) reads) arrived ended
      → Leaves s r e reads (piece_first e piece arrived) ended =
  match arrived {
    MkArrived _ _ _ ↦
      match ended {
        MkProd _ feeding ↦
          match feeding {
            MkFeeding _ _ _ _ ↦ λheld. (λcalm.held.1 (later_never_refuses e reads calm), held.2)
          }
      }
  }
```

### Turns in a row

`feed` repeats its step in blocks that grow, and `repeat_turns` doubles the
turns of a block. For a theorem both are turns in a row: `in_a_row` makes them
one after another.

```ken
-- A row of turns that change only a part of the world.
theorem row_in_part
      (s : Type)
      (r : Type)
      (v : Type)
      (w : Type)
      (whole : v → w)
      (small : s → v → Prod (Turn s r) v)
      (step : s → w → Prod (Turn s r) w)
      (each : (state : s)
        → (part : v)
        → Equal
        (Prod (Turn s r) w)
        (step state (whole part))
        (with_world (Turn s r) v w whole (small state part)))
      (turns : Nat)
    : (state : s)
      → (part : v)
      → Equal
        (Prod (Turn s r) w)
        (in_a_row s r w step turns state (whole part))
        (with_world (Turn s r) v w whole (in_a_row s r v small turns state part)) =
  match turns {
    Zero ↦ λstate part. Refl;
    Suc fewer ↦
      λstate part.
        trans
          (Prod (Turn s r) w)
          (row_onward s r w step fewer (step state (whole part)))
          (row_onward s r w step fewer (with_world (Turn s r) v w whole (small state part)))
          (with_world (Turn s r) v w whole (row_onward s r v small fewer (small state part)))
          (cong
            (Prod (Turn s r) w)
            (Prod (Turn s r) w)
            (step state (whole part))
            (with_world (Turn s r) v w whole (small state part))
            (row_onward s r w step fewer)
            (each state part))
          (row_onward_in_part
            s
            r
            v
            w
            whole
            small
            step
            fewer
            (row_in_part s r v w whole small step each fewer)
            (small state part))
  }

theorem row_onward_in_part
      (s : Type)
      (r : Type)
      (v : Type)
      (w : Type)
      (whole : v → w)
      (small : s → v → Prod (Turn s r) v)
      (step : s → w → Prod (Turn s r) w)
      (turns : Nat)
      (same : (state : s)
        → (part : v)
        → Equal
        (Prod (Turn s r) w)
        (in_a_row s r w step turns state (whole part))
        (with_world (Turn s r) v w whole (in_a_row s r v small turns state part)))
      (ended : Prod (Turn s r) v)
    : Equal
        (Prod (Turn s r) w)
        (row_onward s r w step turns (with_world (Turn s r) v w whole ended))
        (with_world (Turn s r) v w whole (row_onward s r v small turns ended)) =
  match ended {
    MkProd turn part ↦
      match turn {
        Done _ ↦ Refl;
        Again reached ↦ same reached part
      }
  }

fn in_a_row
      (s : Type)
      (r : Type)
      (w : Type)
      (step : s → w → Prod (Turn s r) w)
      (turns : Nat)
      (state : s)
      (world : w)
    : Prod (Turn s r) w =
  match turns {
    Zero ↦ MkProd (Turn s r) w (Again s r state) world;
    Suc fewer ↦ row_onward s r w step fewer (step state world)
  }

fn row_onward
      (s : Type)
      (r : Type)
      (w : Type)
      (step : s → w → Prod (Turn s r) w)
      (turns : Nat)
      (ended : Prod (Turn s r) w)
    : Prod (Turn s r) w =
  match ended {
    MkProd turn world ↦
      match turn {
        Done value ↦ MkProd (Turn s r) w (Done s r value) world;
        Again reached ↦ in_a_row s r w step turns reached world
      }
  }

theorem turns_are_a_row
      (s : Type) (r : Type) (w : Type) (step : s → w → Prod (Turn s r) w) (doublings : Nat)
    : (state : s)
      → (world : w)
      → Equal
        (Prod (Turn s r) w)
        (turns_told s r w step doublings state world)
        (in_a_row s r w step (two_to doublings) state world) =
  match doublings {
    Zero ↦ λstate world. one_in_a_row s r w (step state world) step;
    Suc half ↦
      λstate world.
        trans
          (Prod (Turn s r) w)
          (turns_told_on s r w step half (turns_told s r w step half state world))
          (row_onward s r w step (two_to half) (in_a_row s r w step (two_to half) state world))
          (in_a_row s r w step (add (two_to half) (two_to half)) state world)
          (trans
            (Prod (Turn s r) w)
            (turns_told_on s r w step half (turns_told s r w step half state world))
            (row_onward s r w step (two_to half) (turns_told s r w step half state world))
            (row_onward
              s
              r
              w
              step
              (two_to half)
              (in_a_row s r w step (two_to half) state world))
            (second_half_in_a_row
              s
              r
              w
              step
              half
              (turns_are_a_row s r w step half)
              (turns_told s r w step half state world))
            (cong
              (Prod (Turn s r) w)
              (Prod (Turn s r) w)
              (turns_told s r w step half state world)
              (in_a_row s r w step (two_to half) state world)
              (row_onward s r w step (two_to half))
              (turns_are_a_row s r w step half state world)))
          (two_rows s r w step (two_to half) (two_to half) state world)
  }

theorem one_in_a_row
      (s : Type) (r : Type) (w : Type) (ended : Prod (Turn s r) w)
    : (step : s → w → Prod (Turn s r) w)
      → Equal (Prod (Turn s r) w) ended (row_onward s r w step Zero ended) =
  match ended {
    MkProd turn world ↦
      match turn {
        Done _ ↦ λ_. Refl;
        Again _ ↦ λ_. Refl
      }
  }

theorem second_half_in_a_row
      (s : Type)
      (r : Type)
      (w : Type)
      (step : s → w → Prod (Turn s r) w)
      (half : Nat)
      (same : (state : s)
        → (world : w)
        → Equal
        (Prod (Turn s r) w)
        (turns_told s r w step half state world)
        (in_a_row s r w step (two_to half) state world))
      (ended : Prod (Turn s r) w)
    : Equal
        (Prod (Turn s r) w)
        (turns_told_on s r w step half ended)
        (row_onward s r w step (two_to half) ended) =
  match ended {
    MkProd turn world ↦
      match turn {
        Done _ ↦ Refl;
        Again reached ↦ same reached world
      }
  }

theorem two_rows
      (s : Type)
      (r : Type)
      (w : Type)
      (step : s → w → Prod (Turn s r) w)
      (more : Nat)
      (turns : Nat)
    : (state : s)
      → (world : w)
      → Equal
        (Prod (Turn s r) w)
        (row_onward s r w step more (in_a_row s r w step turns state world))
        (in_a_row s r w step (add more turns) state world) =
  match turns {
    Zero ↦ λstate world. Refl;
    Suc fewer ↦
      λstate world.
        two_rows_onward
          s
          r
          w
          step
          more
          fewer
          (two_rows s r w step more fewer)
          (step state world)
  }

theorem two_rows_onward
      (s : Type)
      (r : Type)
      (w : Type)
      (step : s → w → Prod (Turn s r) w)
      (more : Nat)
      (turns : Nat)
      (same : (state : s)
        → (world : w)
        → Equal
        (Prod (Turn s r) w)
        (row_onward s r w step more (in_a_row s r w step turns state world))
        (in_a_row s r w step (add more turns) state world))
      (ended : Prod (Turn s r) w)
    : Equal
        (Prod (Turn s r) w)
        (row_onward s r w step more (row_onward s r w step turns ended))
        (row_onward s r w step (add more turns) ended) =
  match ended {
    MkProd turn world ↦
      match turn {
        Done _ ↦ Refl;
        Again reached ↦ same reached world
      }
  }
```

### An operand in any world

`operand_ends` says the same without a premise about the host. A refused buffer
or a failed release shows in the answer, and the file is released in any case.
`operand_is_refused` is the case of a file that cannot be opened.

```ken
-- `world` is the one after the request for the buffer.

pub fn operand_ended
      (r : Type)
      (world : World)
      (refused : Option ResourceError)
      (ended : Prod r (Feeding ResourceError))
    : Prod (OperandAnswer r) World =
  match refused {
    Some error ↦
      MkProd
        (OperandAnswer r)
        World
        (released_answer r (OperandUnopened r error) (release_answer (first_release world)))
        (release_spent world);
    None ↦ both_released r world ended
  }

pub fn both_released
      (r : Type) (world : World) (ended : Prod r (Feeding ResourceError))
    : Prod (OperandAnswer r) World =
  match ended {
    MkProd value feeding ↦
      MkProd
        (OperandAnswer r)
        World
        (released_answer
          r
          (released_answer r (OperandRead r value) (release_answer (first_release world)))
          (release_answer (first_release (release_spent world))))
        (release_spent (release_spent (read_world world feeding)))
  }

pub fn first_release (world : World) : Option ResourceError =
  first_chance ResourceError (release_chances world)

pub theorem operand_is_refused
      (r : Type)
      (world : World)
      (cap : Nat)
      (path : Bytes)
      (operation : FileOperation)
      (resource : Option Bytes)
      (cause : IOError)
      (body : Nat → Nat → World → Prod r World)
      (found : Equal
        (Result FileError ModelFile)
        (found_at world cap path ResourceOpenMode.ResourceRead)
        (Err FileError ModelFile (MkFileError operation resource cause)))
    : Equal
        (Prod (OperandAnswer r) World)
        (operand_told r World after says cap path body world)
        (MkProd
          (OperandAnswer r)
          World
          (OperandUnopened r (ResourceError.ResourceHostIO cause))
          world) =
  J
    (λopened _.
      Equal
        (Prod (OperandAnswer r) World)
        (operand_told r World after says cap path body world)
        (after_opening r World after says body (after_open world opened)))
    (cong
      (Prod (Result FileError Nat) World)
      (Prod (OperandAnswer r) World)
      (asked World after says world (AskOpen cap path ResourceOpenMode.ResourceRead))
      (after_open world (found_at world cap path ResourceOpenMode.ResourceRead))
      (after_opening r World after says body)
      (open_asked world cap path ResourceOpenMode.ResourceRead))
    found

pub theorem operand_ends
      (r : Type)
      (world : World)
      (cap : Nat)
      (path : Bytes)
      (content : List UInt8)
      (end : Option ResourceError)
      (metadata : Result ResourceError FileMetadata)
      (body : Nat → Nat → World → Prod r World)
      (ended : Prod r (Feeding ResourceError))
      (found : Equal
        (Result FileError ModelFile)
        (found_at world cap path ResourceOpenMode.ResourceRead)
        (Ok FileError ModelFile (MkModelFile content end metadata)))
      (runs : Equal
        (Prod r World)
        (body
          (next_file (open_files world))
          (next_buffer (open_buffers world))
          (file_world (buffer_spent world) end metadata (feeding_starts world content)))
        (with_world
          r
          (Feeding ResourceError)
          World
          (file_world (buffer_spent world) end metadata)
          ended))
    : Equal
        (Prod (OperandAnswer r) World)
        (operand_told r World after says cap path body world)
        (operand_ended
          r
          (buffer_spent world)
          (first_chance ResourceError (buffer_chances world))
          ended) =
  trans
    (Prod (OperandAnswer r) World)
    (operand_told r World after says cap path body world)
    (after_opening
      r
      World
      after
      says
      body
      (after_open world (Ok FileError ModelFile (MkModelFile content end metadata))))
    (operand_ended
      r
      (buffer_spent world)
      (first_chance ResourceError (buffer_chances world))
      ended)
    (J
      (λopened _.
        Equal
          (Prod (OperandAnswer r) World)
          (operand_told r World after says cap path body world)
          (after_opening r World after says body (after_open world opened)))
      (cong
        (Prod (Result FileError Nat) World)
        (Prod (OperandAnswer r) World)
        (asked World after says world (AskOpen cap path ResourceOpenMode.ResourceRead))
        (after_open world (found_at world cap path ResourceOpenMode.ResourceRead))
        (after_opening r World after says body)
        (open_asked world cap path ResourceOpenMode.ResourceRead))
      found)
    (trans
      (Prod (OperandAnswer r) World)
      (opened_told
        r
        world
        content
        end
        metadata
        body
        (asked
          World
          after
          says
          (open_file world (MkModelFile content end metadata))
          (AskBuffer piece_length)))
      (opened_told
        r
        world
        content
        end
        metadata
        body
        (after_buffer
          (buffer_spent (open_file world (MkModelFile content end metadata)))
          piece_length
          (first_chance ResourceError (buffer_chances world))))
      (operand_ended
        r
        (buffer_spent world)
        (first_chance ResourceError (buffer_chances world))
        ended)
      (cong
        (Prod (Result ResourceError Nat) World)
        (Prod (OperandAnswer r) World)
        (asked
          World
          after
          says
          (open_file world (MkModelFile content end metadata))
          (AskBuffer piece_length))
        (after_buffer
          (buffer_spent (open_file world (MkModelFile content end metadata)))
          piece_length
          (first_chance ResourceError (buffer_chances world)))
        (opened_told r world content end metadata body)
        (buffer_asked (open_file world (MkModelFile content end metadata)) piece_length))
      (opened_ends
        r
        world
        content
        end
        metadata
        body
        ended
        runs
        (first_chance ResourceError (buffer_chances world))))

-- From the answer about the buffer on.
fn opened_told
      (r : Type)
      (world : World)
      (content : List UInt8)
      (end : Option ResourceError)
      (metadata : Result ResourceError FileMetadata)
      (body : Nat → Nat → World → Prod r World)
      (allocated : Prod (Result ResourceError Nat) World)
    : Prod (OperandAnswer r) World =
  then_released
    r
    World
    after
    says
    ResourceKind.FsHandle
    (next_file (open_files world))
    (after_allocating r World after says (body (next_file (open_files world))) allocated)

theorem opened_ends
      (r : Type)
      (world : World)
      (content : List UInt8)
      (end : Option ResourceError)
      (metadata : Result ResourceError FileMetadata)
      (body : Nat → Nat → World → Prod r World)
      (ended : Prod r (Feeding ResourceError))
      (runs : Equal
        (Prod r World)
        (body
          (next_file (open_files world))
          (next_buffer (open_buffers world))
          (file_world (buffer_spent world) end metadata (feeding_starts world content)))
        (with_world
          r
          (Feeding ResourceError)
          World
          (file_world (buffer_spent world) end metadata)
          ended))
      (refused : Option ResourceError)
    : Equal
        (Prod (OperandAnswer r) World)
        (opened_told
          r
          world
          content
          end
          metadata
          body
          (after_buffer
            (buffer_spent (open_file world (MkModelFile content end metadata)))
            piece_length
            refused))
        (operand_ended r (buffer_spent world) refused ended) =
  match refused {
    Some error ↦
      releases_so
        r
        (OperandUnopened r error)
        ResourceKind.FsHandle
        (next_file (open_files world))
        (buffer_spent (open_file world (MkModelFile content end metadata)))
        (release_spent (buffer_spent world))
        (first_release world)
        (last_file_closes (buffer_spent world) (MkModelFile content end metadata));
    None ↦
      trans
        (Prod (OperandAnswer r) World)
        (after_reading
          r
          world
          (body
            (next_file (open_files world))
            (next_buffer (open_buffers world))
            (file_world (buffer_spent world) end metadata (feeding_starts world content))))
        (after_reading
          r
          world
          (with_world
            r
            (Feeding ResourceError)
            World
            (file_world (buffer_spent world) end metadata)
            ended))
        (both_released r (buffer_spent world) ended)
        (cong
          (Prod r World)
          (Prod (OperandAnswer r) World)
          (body
            (next_file (open_files world))
            (next_buffer (open_buffers world))
            (file_world (buffer_spent world) end metadata (feeding_starts world content)))
          (with_world
            r
            (Feeding ResourceError)
            World
            (file_world (buffer_spent world) end metadata)
            ended)
          (after_reading r world)
          runs)
        (both_release r (buffer_spent world) end metadata ended)
  }

fn after_reading
      (r : Type) (world : World) (read : Prod r World)
    : Prod (OperandAnswer r) World =
  then_released
    r
    World
    after
    says
    ResourceKind.FsHandle
    (next_file (open_files world))
    (then_released
      r
      World
      after
      says
      ResourceKind.Buffer
      (next_buffer (open_buffers world))
      (with_result r (OperandAnswer r) World (OperandRead r) read))

theorem both_release
      (r : Type)
      (world : World)
      (end : Option ResourceError)
      (metadata : Result ResourceError FileMetadata)
      (ended : Prod r (Feeding ResourceError))
    : Equal
        (Prod (OperandAnswer r) World)
        (after_reading
          r
          world
          (with_world r (Feeding ResourceError) World (file_world world end metadata) ended))
        (both_released r world ended) =
  match ended {
    MkProd value feeding ↦
      match feeding {
        MkFeeding reads left window outputs ↦
          match outputs {
            MkOutputs out err ↦
              let
                read : World =
                  read_world
                    world
                    (MkFeeding ResourceError reads left window (MkOutputs out err));
                file : ModelFile = MkModelFile left end metadata;
                closing : Prod (OperandAnswer r) World → Prod (OperandAnswer r) World =
                  then_released
                    r
                    World
                    after
                    says
                    ResourceKind.FsHandle
                    (next_file (open_files world));
                answer : OperandAnswer r =
                  released_answer r (OperandRead r value) (release_answer (first_release world))
              in
                trans
                  (Prod (OperandAnswer r) World)
                  (closing
                    (then_released
                      r
                      World
                      after
                      says
                      ResourceKind.Buffer
                      (next_buffer (open_buffers world))
                      (MkProd
                        (OperandAnswer r)
                        World
                        (OperandRead r value)
                        (open_buffer (open_file read file) piece_length window))))
                  (closing
                    (MkProd
                      (OperandAnswer r)
                      World
                      answer
                      (open_file (release_spent read) file)))
                  (MkProd
                    (OperandAnswer r)
                    World
                    (released_answer
                      r
                      answer
                      (release_answer (first_release (release_spent world))))
                    (release_spent (release_spent read)))
                  (cong
                    (Prod (OperandAnswer r) World)
                    (Prod (OperandAnswer r) World)
                    (then_released
                      r
                      World
                      after
                      says
                      ResourceKind.Buffer
                      (next_buffer (open_buffers world))
                      (MkProd
                        (OperandAnswer r)
                        World
                        (OperandRead r value)
                        (open_buffer (open_file read file) piece_length window)))
                    (MkProd
                      (OperandAnswer r)
                      World
                      answer
                      (open_file (release_spent read) file))
                    closing
                    (releases_so
                      r
                      (OperandRead r value)
                      ResourceKind.Buffer
                      (next_buffer (open_buffers world))
                      (open_buffer (open_file read file) piece_length window)
                      (open_file (release_spent read) file)
                      (first_release world)
                      (last_buffer_closes (open_file read file) piece_length window)))
                  (releases_so
                    r
                    answer
                    ResourceKind.FsHandle
                    (next_file (open_files world))
                    (open_file (release_spent read) file)
                    (release_spent (release_spent read))
                    (first_release (release_spent world))
                    (last_file_closes (release_spent read) file))
          }
      }
  }

theorem releases_so
      (r : Type)
      (answer : OperandAnswer r)
      (kind : ResourceKind)
      (number : Nat)
      (world : World)
      (closed : World)
      (chance : Option ResourceError)
      (closes : Equal
        (Prod (Result ResourceError Unit) World)
        (asked World after says world (AskClose kind number))
        (MkProd (Result ResourceError Unit) World (release_answer chance) closed))
    : Equal
        (Prod (OperandAnswer r) World)
        (then_released
          r
          World
          after
          says
          kind
          number
          (MkProd (OperandAnswer r) World answer world))
        (MkProd
          (OperandAnswer r)
          World
          (released_answer r answer (release_answer chance))
          closed) =
  cong
    (Prod (Result ResourceError Unit) World)
    (Prod (OperandAnswer r) World)
    (asked World after says world (AskClose kind number))
    (MkProd (Result ResourceError Unit) World (release_answer chance) closed)
    (with_result (Result ResourceError Unit) (OperandAnswer r) World (released_answer r answer))
    closes
```

### An operand that nothing refuses

```ken
-- The answer is what the body ends with, and both handles are closed.

pub theorem operand_is_read
      (r : Type)
      (world : World)
      (cap : Nat)
      (path : Bytes)
      (content : List UInt8)
      (end : Option ResourceError)
      (metadata : Result ResourceError FileMetadata)
      (body : Nat → Nat → World → Prod r World)
      (ended : Prod r (Feeding ResourceError))
      (found : Equal
        (Result FileError ModelFile)
        (found_at world cap path ResourceOpenMode.ResourceRead)
        (Ok FileError ModelFile (MkModelFile content end metadata)))
      (allocates : AllGranted (buffer_chances world))
      (releases : AllGranted (release_chances world))
      (runs : Equal
        (Prod r World)
        (body
          (next_file (open_files world))
          (next_buffer (open_buffers world))
          (file_world (buffer_spent world) end metadata (feeding_starts world content)))
        (with_world
          r
          (Feeding ResourceError)
          World
          (file_world (buffer_spent world) end metadata)
          ended))
    : Equal
        (Prod (OperandAnswer r) World)
        (operand_told r World after says cap path body world)
        (operand_left r (buffer_spent world) ended) =
  trans
    (Prod (OperandAnswer r) World)
    (operand_told r World after says cap path body world)
    (after_opening
      r
      World
      after
      says
      body
      (after_open world (Ok FileError ModelFile (MkModelFile content end metadata))))
    (operand_left r (buffer_spent world) ended)
    (cong
      (Prod (Result FileError Nat) World)
      (Prod (OperandAnswer r) World)
      (asked World after says world (AskOpen cap path ResourceOpenMode.ResourceRead))
      (after_open world (Ok FileError ModelFile (MkModelFile content end metadata)))
      (after_opening r World after says body)
      (trans
        (Prod (Result FileError Nat) World)
        (asked World after says world (AskOpen cap path ResourceOpenMode.ResourceRead))
        (after_open world (found_at world cap path ResourceOpenMode.ResourceRead))
        (after_open world (Ok FileError ModelFile (MkModelFile content end metadata)))
        (open_asked world cap path ResourceOpenMode.ResourceRead)
        (cong
          (Result FileError ModelFile)
          (Prod (Result FileError Nat) World)
          (found_at world cap path ResourceOpenMode.ResourceRead)
          (Ok FileError ModelFile (MkModelFile content end metadata))
          (after_open world)
          found)))
    (opened_is_read r world content end metadata body ended allocates releases runs)
```

```ken
theorem opened_is_read
      (r : Type)
      (world : World)
      (content : List UInt8)
      (end : Option ResourceError)
      (metadata : Result ResourceError FileMetadata)
      (body : Nat → Nat → World → Prod r World)
      (ended : Prod r (Feeding ResourceError))
      (allocates : AllGranted (buffer_chances world))
      (releases : AllGranted (release_chances world))
      (runs : Equal
        (Prod r World)
        (body
          (next_file (open_files world))
          (next_buffer (open_buffers world))
          (file_world (buffer_spent world) end metadata (feeding_starts world content)))
        (with_world
          r
          (Feeding ResourceError)
          World
          (file_world (buffer_spent world) end metadata)
          ended))
    : Equal
        (Prod (OperandAnswer r) World)
        (then_released
          r
          World
          after
          says
          ResourceKind.FsHandle
          (next_file (open_files world))
          (after_allocating
            r
            World
            after
            says
            (body (next_file (open_files world)))
            (asked
              World
              after
              says
              (open_file world (MkModelFile content end metadata))
              (AskBuffer piece_length))))
        (operand_left r (buffer_spent world) ended) =
  let
    opened : World = open_file world (MkModelFile content end metadata);
    closing : Prod (OperandAnswer r) World → Prod (OperandAnswer r) World =
      then_released r World after says ResourceKind.FsHandle (next_file (open_files world));
    allocating : Prod (Result ResourceError Nat) World → Prod (OperandAnswer r) World =
      after_allocating r World after says (body (next_file (open_files world)));
    reading_done : Prod r World → Prod (OperandAnswer r) World =
      λread.
        closing
          (then_released
            r
            World
            after
            says
            ResourceKind.Buffer
            (next_buffer (open_buffers world))
            (with_result r (OperandAnswer r) World (OperandRead r) read))
  in
    trans
      (Prod (OperandAnswer r) World)
      (closing (allocating (asked World after says opened (AskBuffer piece_length))))
      (closing
        (allocating (after_buffer (buffer_spent opened) piece_length (None ResourceError))))
      (operand_left r (buffer_spent world) ended)
      (cong
        (Prod (Result ResourceError Nat) World)
        (Prod (OperandAnswer r) World)
        (asked World after says opened (AskBuffer piece_length))
        (after_buffer (buffer_spent opened) piece_length (None ResourceError))
        (λgiven. closing (allocating given))
        (trans
          (Prod (Result ResourceError Nat) World)
          (asked World after says opened (AskBuffer piece_length))
          (after_buffer
            (buffer_spent opened)
            piece_length
            (first_chance ResourceError (buffer_chances world)))
          (after_buffer (buffer_spent opened) piece_length (None ResourceError))
          (buffer_asked opened piece_length)
          (cong
            (Option ResourceError)
            (Prod (Result ResourceError Nat) World)
            (first_chance ResourceError (buffer_chances world))
            (None ResourceError)
            (after_buffer (buffer_spent opened) piece_length)
            (first_granted (buffer_chances world) allocates))))
      (trans
        (Prod (OperandAnswer r) World)
        (reading_done
          (body
            (next_file (open_files world))
            (next_buffer (open_buffers world))
            (file_world (buffer_spent world) end metadata (feeding_starts world content))))
        (reading_done
          (with_world
            r
            (Feeding ResourceError)
            World
            (file_world (buffer_spent world) end metadata)
            ended))
        (operand_left r (buffer_spent world) ended)
        (cong
          (Prod r World)
          (Prod (OperandAnswer r) World)
          (body
            (next_file (open_files world))
            (next_buffer (open_buffers world))
            (file_world (buffer_spent world) end metadata (feeding_starts world content)))
          (with_world
            r
            (Feeding ResourceError)
            World
            (file_world (buffer_spent world) end metadata)
            ended)
          reading_done
          runs)
        (both_are_closed r (buffer_spent world) end metadata ended releases))

theorem both_are_closed
      (r : Type)
      (world : World)
      (end : Option ResourceError)
      (metadata : Result ResourceError FileMetadata)
      (ended : Prod r (Feeding ResourceError))
      (releases : AllGranted (release_chances world))
    : Equal
        (Prod (OperandAnswer r) World)
        (then_released
          r
          World
          after
          says
          ResourceKind.FsHandle
          (next_file (open_files world))
          (then_released
            r
            World
            after
            says
            ResourceKind.Buffer
            (next_buffer (open_buffers world))
            (with_result
              r
              (OperandAnswer r)
              World
              (OperandRead r)
              (with_world
                r
                (Feeding ResourceError)
                World
                (file_world world end metadata)
                ended))))
        (operand_left r world ended) =
  match ended {
    MkProd value feeding ↦
      match feeding {
        MkFeeding reads left window outputs ↦
          match outputs {
            MkOutputs out err ↦
              let
                read : World =
                  with_error
                    (with_output
                      (with_chances world reads (buffer_chances world) (release_chances world))
                      out)
                    err;
                file : ModelFile = MkModelFile left end metadata;
                closing : Prod (OperandAnswer r) World → Prod (OperandAnswer r) World =
                  then_released
                    r
                    World
                    after
                    says
                    ResourceKind.FsHandle
                    (next_file (open_files world))
              in
                trans
                  (Prod (OperandAnswer r) World)
                  (closing
                    (then_released
                      r
                      World
                      after
                      says
                      ResourceKind.Buffer
                      (next_buffer (open_buffers world))
                      (MkProd
                        (OperandAnswer r)
                        World
                        (OperandRead r value)
                        (open_buffer (open_file read file) piece_length window))))
                  (closing
                    (MkProd
                      (OperandAnswer r)
                      World
                      (OperandRead r value)
                      (open_file (release_spent read) file)))
                  (MkProd
                    (OperandAnswer r)
                    World
                    (OperandRead r value)
                    (release_spent (release_spent read)))
                  (cong
                    (Prod (OperandAnswer r) World)
                    (Prod (OperandAnswer r) World)
                    (then_released
                      r
                      World
                      after
                      says
                      ResourceKind.Buffer
                      (next_buffer (open_buffers world))
                      (MkProd
                        (OperandAnswer r)
                        World
                        (OperandRead r value)
                        (open_buffer (open_file read file) piece_length window)))
                    (MkProd
                      (OperandAnswer r)
                      World
                      (OperandRead r value)
                      (open_file (release_spent read) file))
                    closing
                    (releases_well
                      r
                      (OperandRead r value)
                      ResourceKind.Buffer
                      (next_buffer (open_buffers world))
                      (open_buffer (open_file read file) piece_length window)
                      (open_file (release_spent read) file)
                      (release_chances world)
                      (last_buffer_closes (open_file read file) piece_length window)
                      releases))
                  (releases_well
                    r
                    (OperandRead r value)
                    ResourceKind.FsHandle
                    (next_file (open_files world))
                    (open_file (release_spent read) file)
                    (release_spent (release_spent read))
                    (later (Option ResourceError) (release_chances world))
                    (last_file_closes (release_spent read) file)
                    (later_granted (release_chances world) releases))
          }
      }
  }

theorem releases_well
      (r : Type)
      (answer : OperandAnswer r)
      (kind : ResourceKind)
      (number : Nat)
      (world : World)
      (closed : World)
      (chances : List (Option ResourceError))
      (closes : Equal
        (Prod (Result ResourceError Unit) World)
        (asked World after says world (AskClose kind number))
        (MkProd
          (Result ResourceError Unit)
          World
          (release_answer (first_chance ResourceError chances))
          closed))
      (granted : AllGranted chances)
    : Equal
        (Prod (OperandAnswer r) World)
        (then_released
          r
          World
          after
          says
          kind
          number
          (MkProd (OperandAnswer r) World answer world))
        (MkProd (OperandAnswer r) World answer closed) =
  trans
    (Prod (OperandAnswer r) World)
    (with_result
      (Result ResourceError Unit)
      (OperandAnswer r)
      World
      (released_answer r answer)
      (asked World after says world (AskClose kind number)))
    (MkProd
      (OperandAnswer r)
      World
      (released_answer r answer (release_answer (first_chance ResourceError chances)))
      closed)
    (MkProd (OperandAnswer r) World answer closed)
    (cong
      (Prod (Result ResourceError Unit) World)
      (Prod (OperandAnswer r) World)
      (asked World after says world (AskClose kind number))
      (MkProd
        (Result ResourceError Unit)
        World
        (release_answer (first_chance ResourceError chances))
        closed)
      (with_result
        (Result ResourceError Unit)
        (OperandAnswer r)
        World
        (released_answer r answer))
      closes)
    (cong
      (Option ResourceError)
      (Prod (OperandAnswer r) World)
      (first_chance ResourceError chances)
      (None ResourceError)
      (λchance.
        MkProd
          (OperandAnswer r)
          World
          (released_answer r answer (release_answer chance))
          closed)
      (first_granted chances granted))
```

## Design notes

**Why the pieces are in the statements.** They depend on the chances, so on the
host. A law that only named the whole input would hide where a tool has to show
that the cut does not matter. With the pieces there, that is one use of
`pieces_do_not_show`.

**What is not said here.**

- `fed_file` and `fed_input` ask for a whole piece each time. A tool that asks
  for less, such as `head`, uses `run_host_feed` with what its own source comes
  to.
- The step may write to the two output streams. For one that opens files itself,
  `run_host_feed_operand` holds as it is, but not the laws about `Feeding`.
- The limits of the host model hold here as well. Its page lists them.

## References

[Operands as sources of octets](Operand.ken.md), [the host
model](HostModel.ken.md), [steps over a
list](../../Data/Collections/StepThrough.ken.md), and [the contract of the host
model](../../../../spec/50-stdlib/99-host-model.md).

## Trust & derivation

Everything here is defined and proved in Ken. The module adds no postulate,
primitive or trusted-base entry.
