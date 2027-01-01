# Capability.System.HostModel

Run an action in a theorem against a model of files and streams, and say what
it asks, what it is answered, and how it ends.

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
handle or to an operation. With these words the package states a model: a world of
files, a buffer, standard input and two output streams, and the laws that turn the
run of a program into a plain function on that world. Then a theorem such as "this
program writes the whole file" is a theorem about that function.

## Definition

### Requests and answers

```ken
import Capability.Console.Text (read, write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Buffer (BufferHandle, MkBufferWindow)

import Capability.System.IO
  (Again,
    Done,
    InputChunk,
    InputEnd,
    InputFailed,
    InputOctets,
    Turn,
    readNext,
    readNextChunk,
    readNextUpTo,
    readStdinUpTo,
    repeat_turns,
    repeat_turns_on,
    spanBytes)

import Capability.System.Resource
  (ResourceBodyErr,
    ResourceBodyOk,
    ResourceBodyResult,
    ResourceBracketBodyAndReleaseError,
    ResourceBracketBodyError,
    ResourceBracketOk,
    ResourceBracketReleaseError,
    ResourceBracketResult,
    withBuffer,
    withResource)

import Core.Classes.LawfulClasses (bool_and, bool_or, leq_nat)

import Core.Logic.Conjunction (And)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.List (length as list_length, list_append)

import Data.Numeric.Binary (int_to_bin, nat_of_bin)

import Data.Numeric.Nat.Arithmetic (add, mul, two_to)

import Data.Numeric.Nat.Order
  (leq_nat_add_left_bound, leq_nat_add_right_bound, leq_nat_weaken_right, lt_nat, min, sub)

import Data.Sums.Combinators (is_some)
```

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

### The world

A `World` has ten parts, in this order:

| Part | Read with |
|---|---|
| what stands under each name, for a capability, a path and a mode | `names_of`, `found_at` |
| the open files | `open_files` |
| the buffers | `open_buffers` |
| how the next reads from files go | `read_chances` |
| how the next allocations go | `buffer_chances` |
| how the next releases go | `release_chances` |
| standard input | `standard_input` |
| standard output | `standard_output` |
| standard error | `standard_error` |
| whether something was visited that the model does not describe | `other_visited` |

**Chances** are what a theorem about short reads and short writes ranges over. Each
transfer uses up the next one: `Moves n` lets it take `n + 1` octets, or as many as
it asks for if that is less, and `Refuses error` ends it. A list that has run out
means "as many as asked for". For an allocation or a release, `None` grants it and
`Some error` refuses it. Every list is allowed, so a theorem needs no premise that a
world makes sense.

**A file** is its octets, and optionally an error that a read finds after the last
one. A file with a bad sector has a prefix and an error. A folder that is opened to
be read has no octets, and the error `IsDirectory`.

```ken
-- How one transfer goes: it takes one octet more than the number, or it is refused.

pub data Chance e = Moves Nat | Refuses e

-- A file: its octets, the error that a read finds after the last one, if any, and its
-- metadata.

pub data ModelFile =
  MkModelFile (List UInt8) (Option ResourceError) (Result ResourceError FileMetadata)

-- An open file: its number, and the file with the octets that are not read yet.

pub data OpenFile = MkOpenFile Nat ModelFile

-- What a buffer holds: where it starts, and the octets.

pub data Window = MkWindow Int (List UInt8)

-- A buffer: its number, its capacity and what it holds.

pub data OpenBuffer = MkOpenBuffer Nat Int Window

-- Standard input: the octets that are not read yet, what follows them, and the chances.

pub data ModelInput = MkModelInput (List UInt8) (Option IOError) (List (Chance IOError))

-- An output stream: whether it can be written, the octets accepted so far, and the chances.

pub data ModelOutput = MkModelOutput Bool (List UInt8) (List (Chance IOError))

pub data World =
  MkWorld
    (Nat → Bytes → ResourceOpenMode → Result FileError ModelFile)
    (List OpenFile)
    (List OpenBuffer)
    (List (Chance ResourceError))
    (List (Option ResourceError))
    (List (Option ResourceError))
    ModelInput ModelOutput ModelOutput Bool

export Moves,
  Refuses,
  MkModelFile,
  MkOpenFile,
  MkWindow,
  MkOpenBuffer,
  MkModelInput,
  MkModelOutput,
  MkWorld

-- The parts of a world. Each change below is made from them, so that a proof about any
-- world computes what stays.

pub fn names_of (world : World) : Nat → Bytes → ResourceOpenMode → Result FileError ModelFile =
  match world {
    MkWorld names _ _ _ _ _ _ _ _ _ ↦ names
  }

pub fn found_at
      (world : World) (cap : Nat) (path : Bytes) (mode : ResourceOpenMode)
    : Result FileError ModelFile =
  names_of world cap path mode

pub fn open_files (world : World) : List OpenFile =
  match world {
    MkWorld _ files _ _ _ _ _ _ _ _ ↦ files
  }

pub fn open_buffers (world : World) : List OpenBuffer =
  match world {
    MkWorld _ _ buffers _ _ _ _ _ _ _ ↦ buffers
  }

pub fn read_chances (world : World) : List (Chance ResourceError) =
  match world {
    MkWorld _ _ _ reads _ _ _ _ _ _ ↦ reads
  }

pub fn buffer_chances (world : World) : List (Option ResourceError) =
  match world {
    MkWorld _ _ _ _ allocations _ _ _ _ _ ↦ allocations
  }

pub fn release_chances (world : World) : List (Option ResourceError) =
  match world {
    MkWorld _ _ _ _ _ releases _ _ _ _ ↦ releases
  }

pub fn standard_input (world : World) : ModelInput =
  match world {
    MkWorld _ _ _ _ _ _ input _ _ _ ↦ input
  }

pub fn standard_output (world : World) : ModelOutput =
  match world {
    MkWorld _ _ _ _ _ _ _ out _ _ ↦ out
  }

pub fn standard_error (world : World) : ModelOutput =
  match world {
    MkWorld _ _ _ _ _ _ _ _ err _ ↦ err
  }

-- Whether an operation was visited that the model does not describe, or a file was opened in a
-- mode that can create or empty it.

pub fn other_visited (world : World) : Bool =
  match world {
    MkWorld _ _ _ _ _ _ _ _ _ other ↦ other
  }

pub fn accepted (output : ModelOutput) : List UInt8 =
  match output {
    MkModelOutput _ octets _ ↦ octets
  }

pub fn is_open (output : ModelOutput) : Bool =
  match output {
    MkModelOutput open _ _ ↦ open
  }

pub fn with_files (world : World) (files : List OpenFile) : World =
  MkWorld
    (names_of world)
    files
    (open_buffers world)
    (read_chances world)
    (buffer_chances world)
    (release_chances world)
    (standard_input world)
    (standard_output world)
    (standard_error world)
    (other_visited world)

pub fn with_buffers (world : World) (buffers : List OpenBuffer) : World =
  MkWorld
    (names_of world)
    (open_files world)
    buffers
    (read_chances world)
    (buffer_chances world)
    (release_chances world)
    (standard_input world)
    (standard_output world)
    (standard_error world)
    (other_visited world)

-- The chances of the reads, of the allocations and of the releases.

pub fn with_chances
      (world : World)
      (reads : List (Chance ResourceError))
      (allocations : List (Option ResourceError))
      (releases : List (Option ResourceError))
    : World =
  MkWorld
    (names_of world)
    (open_files world)
    (open_buffers world)
    reads
    allocations
    releases
    (standard_input world)
    (standard_output world)
    (standard_error world)
    (other_visited world)

pub fn with_input (world : World) (input : ModelInput) : World =
  MkWorld
    (names_of world)
    (open_files world)
    (open_buffers world)
    (read_chances world)
    (buffer_chances world)
    (release_chances world)
    input
    (standard_output world)
    (standard_error world)
    (other_visited world)

pub fn with_output (world : World) (out : ModelOutput) : World =
  MkWorld
    (names_of world)
    (open_files world)
    (open_buffers world)
    (read_chances world)
    (buffer_chances world)
    (release_chances world)
    (standard_input world)
    out
    (standard_error world)
    (other_visited world)

pub fn with_error (world : World) (err : ModelOutput) : World =
  MkWorld
    (names_of world)
    (open_files world)
    (open_buffers world)
    (read_chances world)
    (buffer_chances world)
    (release_chances world)
    (standard_input world)
    (standard_output world)
    err
    (other_visited world)

pub fn with_other (world : World) : World =
  MkWorld
    (names_of world)
    (open_files world)
    (open_buffers world)
    (read_chances world)
    (buffer_chances world)
    (release_chances world)
    (standard_input world)
    (standard_output world)
    (standard_error world)
    True

-- Whether an opening in this mode can create or empty a file, before anything is written.
-- `ResourceWriteExisting` does neither. What is written later is an operation of its own.

pub fn opening_changes (mode : ResourceOpenMode) : Bool =
  match mode {
    ResourceOpenMode.ResourceRead ↦ False;
    ResourceOpenMode.ResourceMetadata ↦ False;
    ResourceOpenMode.ResourceWriteExisting ↦ False;
    ResourceOpenMode.ResourceWriteCreate _ ↦ True
  }

-- The world in which an opening in this mode takes place. The files of the model do not change,
-- so the world records that they may have changed on the host.

pub fn opened_in (mode : ResourceOpenMode) (world : World) : World =
  with_change (opening_changes mode) world

fn with_change (changed : Bool) (world : World) : World =
  match changed {
    True ↦ with_other world;
    False ↦ world
  }

pub fn first_chance (e : Type) (chances : List (Option e)) : Option e =
  match chances {
    Nil ↦ None e;
    Cons first _ ↦ first
  }

pub fn later (a : Type) (chances : List a) : List a =
  match chances {
    Nil ↦ Nil a;
    Cons _ rest ↦ rest
  }

pub fn read_spent (world : World) : World =
  with_chances
    world
    (later (Chance ResourceError) (read_chances world))
    (buffer_chances world)
    (release_chances world)

pub fn buffer_spent (world : World) : World =
  with_chances
    world
    (read_chances world)
    (later (Option ResourceError) (buffer_chances world))
    (release_chances world)

pub fn release_spent (world : World) : World =
  with_chances
    world
    (read_chances world)
    (buffer_chances world)
    (later (Option ResourceError) (release_chances world))
```

### The model

```ken
pub fn says (world : World) (q : HostRequest) : HostReply q =
  match q {
    AskOpen cap path mode ↦ opened (open_files world) (found_at world cap path mode);
    AskBuffer _ ↦
      allocated (open_buffers world) (first_chance ResourceError (buffer_chances world));
    AskReadNext file buffer start length ↦
      read_answer buffer start length (read_by world file buffer length);
    AskFreeze buffer start length origin ↦
      frozen (buffer_at (open_buffers world) buffer) buffer start length origin;
    AskMetadata file ↦ metadata_answer (file_at (open_files world) file);
    AskClose kind number ↦
      released (is_live world kind number) (first_chance ResourceError (release_chances world));
    AskConsole op ↦ console_says world op;
    AskOther ↦ MkUnit
  }

pub fn after (world : World) (q : HostRequest) : World =
  match q {
    AskOpen cap path mode ↦ after_opening (opened_in mode world) (found_at world cap path mode);
    AskBuffer capacity ↦
      after_allocating
        (buffer_spent world)
        capacity
        (first_chance ResourceError (buffer_chances world));
    AskReadNext file buffer start length ↦
      after_reading (read_spent world) file buffer start (read_by world file buffer length);
    AskFreeze _ _ _ _ ↦ world;
    AskMetadata _ ↦ world;
    AskClose kind number ↦
      after_release (is_live world kind number) (without world kind number);
    AskConsole op ↦ after_console world op;
    AskOther ↦ with_other world
  }
```

### Handles

A new handle gets a number that no live handle of its kind has. `open_file` and
`open_buffer` put one in front of the others.

```ken
-- The number of the next handle: larger than every live number of its kind.

pub fn next_file (files : List OpenFile) : Nat =
  match files {
    Nil ↦ Zero;
    Cons first rest ↦
      match first {
        MkOpenFile number _ ↦ Suc (add number (next_file rest))
      }
  }

pub fn next_buffer (buffers : List OpenBuffer) : Nat =
  match buffers {
    Nil ↦ Zero;
    Cons first rest ↦
      match first {
        MkOpenBuffer number _ _ ↦ Suc (add number (next_buffer rest))
      }
  }

pub fn open_file (world : World) (file : ModelFile) : World =
  with_files
    world
    (Cons OpenFile (MkOpenFile (next_file (open_files world)) file) (open_files world))

pub fn open_buffer (world : World) (capacity : Int) (window : Window) : World =
  with_buffers
    world
    (Cons
      OpenBuffer
      (MkOpenBuffer (next_buffer (open_buffers world)) capacity window)
      (open_buffers world))

pub const empty_window : Window = MkWindow 0 (Nil UInt8)

fn when (a : Type) (given : Bool) (yes : a) (no : a) : a =
  match given {
    True ↦ yes;
    False ↦ no
  }

fn same_number (m : Nat) (n : Nat) : Bool =
  match m {
    Zero ↦
      match n {
        Zero ↦ True;
        Suc _ ↦ False
      };
    Suc m2 ↦
      match n {
        Zero ↦ False;
        Suc n2 ↦ same_number m2 n2
      }
  }

pub fn file_at (files : List OpenFile) (number : Nat) : Option ModelFile =
  match files {
    Nil ↦ None ModelFile;
    Cons first rest ↦
      match first {
        MkOpenFile n file ↦
          when
            (Option ModelFile)
            (same_number n number)
            (Some ModelFile file)
            (file_at rest number)
      }
  }

fn set_file (files : List OpenFile) (number : Nat) (file : ModelFile) : List OpenFile =
  match files {
    Nil ↦ Nil OpenFile;
    Cons first rest ↦
      match first {
        MkOpenFile n was ↦
          when
            (List OpenFile)
            (same_number n number)
            (Cons OpenFile (MkOpenFile n file) rest)
            (Cons OpenFile (MkOpenFile n was) (set_file rest number file))
      }
  }

fn drop_file (files : List OpenFile) (number : Nat) : List OpenFile =
  match files {
    Nil ↦ Nil OpenFile;
    Cons first rest ↦
      match first {
        MkOpenFile n was ↦
          when
            (List OpenFile)
            (same_number n number)
            rest
            (Cons OpenFile (MkOpenFile n was) (drop_file rest number))
      }
  }

pub fn buffer_at (buffers : List OpenBuffer) (number : Nat) : Option Window =
  match buffers {
    Nil ↦ None Window;
    Cons first rest ↦
      match first {
        MkOpenBuffer n _ window ↦
          when
            (Option Window)
            (same_number n number)
            (Some Window window)
            (buffer_at rest number)
      }
  }

fn set_buffer (buffers : List OpenBuffer) (number : Nat) (window : Window) : List OpenBuffer =
  match buffers {
    Nil ↦ Nil OpenBuffer;
    Cons first rest ↦
      match first {
        MkOpenBuffer n capacity was ↦
          when
            (List OpenBuffer)
            (same_number n number)
            (Cons OpenBuffer (MkOpenBuffer n capacity window) rest)
            (Cons OpenBuffer (MkOpenBuffer n capacity was) (set_buffer rest number window))
      }
  }

fn drop_buffer (buffers : List OpenBuffer) (number : Nat) : List OpenBuffer =
  match buffers {
    Nil ↦ Nil OpenBuffer;
    Cons first rest ↦
      match first {
        MkOpenBuffer n capacity was ↦
          when
            (List OpenBuffer)
            (same_number n number)
            rest
            (Cons OpenBuffer (MkOpenBuffer n capacity was) (drop_buffer rest number))
      }
  }
```

### Transfers

`reading` is one read: a first octet and those after it, or the end, or an error. So
a successful read has at least one octet. `delivery` is one write. The host goes on
after a short step until all is accepted, or one step is refused. Then the octets
before that are accepted, and the rest is never delivered.

```ken
-- The octets that a transfer takes, and those that it leaves.

pub data Split = MkSplit (List UInt8) (List UInt8)

export MkSplit, Finds, FindsEnd, FindsError, MkDelivery

pub fn split_after (count : Nat) (octets : List UInt8) : Split =
  match count {
    Zero ↦ MkSplit (Nil UInt8) octets;
    Suc fewer ↦
      match octets {
        Nil ↦ MkSplit (Nil UInt8) (Nil UInt8);
        Cons x rest ↦ split_onto x (split_after fewer rest)
      }
  }

fn split_onto (x : UInt8) (split : Split) : Split =
  match split {
    MkSplit taken left ↦ MkSplit (Cons UInt8 x taken) left
  }

-- What a read finds: a first octet, those after it and those that it leaves, or the end, or an
-- error.

pub data Reading e = Finds UInt8 (List UInt8) (List UInt8) | FindsEnd | FindsError e

-- `room` is one less than the octets that were asked for. A chance cannot give more.

pub fn reading
      (e : Type) (octets : List UInt8) (end : Option e) (room : Nat) (chances : List (Chance e))
    : Reading e =
  match chances {
    Nil ↦ reading_at_most e octets end room;
    Cons chance _ ↦
      match chance {
        Refuses error ↦ FindsError e error;
        Moves count ↦ reading_at_most e octets end (min count room)
      }
  }

fn reading_at_most (e : Type) (octets : List UInt8) (end : Option e) (more : Nat) : Reading e =
  match octets {
    Nil ↦
      match end {
        None ↦ FindsEnd e;
        Some error ↦ FindsError e error
      };
    Cons x rest ↦ reading_split e x (split_after more rest)
  }

fn reading_split (e : Type) (x : UInt8) (split : Split) : Reading e =
  match split {
    MkSplit taken left ↦ Finds e x taken left
  }

-- One less than a length. No length is refused for being too large, so one above 2^63 counts as
-- 2^63 octets.

pub fn room_of (length : Int) : Nat =
  match nat_of_bin (int_to_bin length_bits (at_most_longest length)) {
    Zero ↦ Zero;
    Suc more ↦ more
  }

fn at_most_longest (length : Int) : Int =
  match leq_int length longest {
    True ↦ length;
    False ↦ longest
  }

const longest : Int = 9223372036854775808

const length_bits : Nat =
  let eight : Nat = Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero))))))) in mul eight eight

-- What a write comes to: the answer, the octets accepted, and the chances that are left.

pub data Delivery = MkDelivery (Result IOError Unit) (List UInt8) (List (Chance IOError))

pub fn delivery (chances : List (Chance IOError)) (octets : List UInt8) : Delivery =
  match chances {
    Nil ↦ MkDelivery (Ok IOError Unit MkUnit) octets (Nil (Chance IOError));
    Cons chance rest ↦
      match octets {
        Nil ↦
          MkDelivery (Ok IOError Unit MkUnit) (Nil UInt8) (Cons (Chance IOError) chance rest);
        Cons x more ↦
          match chance {
            Refuses error ↦ MkDelivery (Err IOError Unit error) (Nil UInt8) rest;
            Moves count ↦ delivery_split x (delivery rest) (split_after count more)
          }
      }
  }

fn delivery_split (x : UInt8) (next : List UInt8 → Delivery) (split : Split) : Delivery =
  match split {
    MkSplit taken left ↦ delivery_onto x taken (next left)
  }

fn delivery_onto (x : UInt8) (taken : List UInt8) (next : Delivery) : Delivery =
  match next {
    MkDelivery answer got chances ↦
      MkDelivery answer (Cons UInt8 x (list_append UInt8 taken got)) chances
  }

-- A stream that is not open for writing takes a write without an error and drops it.

pub fn written_answer (output : ModelOutput) (octets : List UInt8) : Result IOError Unit =
  match output {
    MkModelOutput open _ chances ↦
      when
        (Result IOError Unit)
        open
        (delivery_answer (delivery chances octets))
        (Ok IOError Unit MkUnit)
  }

pub fn delivery_answer (given : Delivery) : Result IOError Unit =
  match given {
    MkDelivery answer _ _ ↦ answer
  }

pub fn written_output (output : ModelOutput) (octets : List UInt8) : ModelOutput =
  match output {
    MkModelOutput open before chances ↦
      when
        ModelOutput
        open
        (delivered before (delivery chances octets))
        (MkModelOutput False before chances)
  }

pub fn delivered (before : List UInt8) (given : Delivery) : ModelOutput =
  match given {
    MkDelivery _ got chances ↦ MkModelOutput True (list_append UInt8 before got) chances
  }
```

### Answers and changes

`says` and `after` are made from these. A request with a number that is not live is
answered with `Closed`.

```ken
-- Opening and allocating.
fn opened (files : List OpenFile) (found : Result FileError ModelFile) : Result FileError Nat =
  match found {
    Err error ↦ Err FileError Nat error;
    Ok _ ↦ Ok FileError Nat (next_file files)
  }

fn after_opening (world : World) (found : Result FileError ModelFile) : World =
  match found {
    Err _ ↦ world;
    Ok file ↦ open_file world file
  }

fn allocated
      (buffers : List OpenBuffer) (refused : Option ResourceError)
    : Result ResourceError Nat =
  match refused {
    Some error ↦ Err ResourceError Nat error;
    None ↦ Ok ResourceError Nat (next_buffer buffers)
  }

fn after_allocating (world : World) (capacity : Int) (refused : Option ResourceError) : World =
  match refused {
    Some _ ↦ world;
    None ↦ open_buffer world capacity empty_window
  }

-- Reading. The read empties the buffer first, as the host does.
fn read_from
      (file : Option ModelFile)
      (window : Option Window)
      (reads : List (Chance ResourceError))
      (length : Int)
    : Reading ResourceError =
  match file {
    None ↦ FindsError ResourceError ResourceError.Closed;
    Some found ↦
      match window {
        None ↦ FindsError ResourceError ResourceError.Closed;
        Some _ ↦
          match found {
            MkModelFile octets end _ ↦ reading ResourceError octets end (room_of length) reads
          }
      }
  }

fn read_by (world : World) (file : Nat) (buffer : Nat) (length : Int) : Reading ResourceError =
  read_from
    (file_at (open_files world) file)
    (buffer_at (open_buffers world) buffer)
    (read_chances world)
    length

fn read_answer
      (buffer : Nat) (start : Int) (length : Int) (found : Reading ResourceError)
    : Result ResourceError ReadTold =
  match found {
    FindsError error ↦ Err ResourceError ReadTold error;
    FindsEnd ↦ Ok ResourceError ReadTold ReadToldEof;
    Finds _ taken _ ↦
      let more : Nat =
        list_length UInt8 taken
      in
        Ok
          ResourceError
          ReadTold
          (ReadToldSome (MkSpanTold buffer start (Suc more)) more (sub (room_of length) more))
  }

fn after_reading
      (world : World) (file : Nat) (buffer : Nat) (start : Int) (found : Reading ResourceError)
    : World =
  with_buffers
    (with_files world (files_read (open_files world) file found))
    (buffers_read (open_buffers world) buffer start found)

fn files_read
      (files : List OpenFile) (file : Nat) (found : Reading ResourceError)
    : List OpenFile =
  match found {
    FindsError _ ↦ files;
    FindsEnd ↦ files;
    Finds _ _ left ↦ file_moved files file left (file_at files file)
  }

fn file_moved
      (files : List OpenFile) (number : Nat) (left : List UInt8) (found : Option ModelFile)
    : List OpenFile =
  match found {
    None ↦ files;
    Some file ↦
      match file {
        MkModelFile _ end metadata ↦ set_file files number (MkModelFile left end metadata)
      }
  }

fn buffers_read
      (buffers : List OpenBuffer) (buffer : Nat) (start : Int) (found : Reading ResourceError)
    : List OpenBuffer =
  match found {
    FindsError _ ↦ set_buffer buffers buffer empty_window;
    FindsEnd ↦ set_buffer buffers buffer empty_window;
    Finds x taken _ ↦ set_buffer buffers buffer (MkWindow start (Cons UInt8 x taken))
  }

-- Freezing a span. A span of all that the buffer holds gives exactly those octets.
fn frozen
      (found : Option Window) (buffer : Nat) (start : Int) (length : Int) (origin : Nat)
    : Result ResourceError Bytes =
  match found {
    None ↦ Err ResourceError Bytes ResourceError.Closed;
    Some window ↦
      when
        (Result ResourceError Bytes)
        (same_number buffer origin)
        (frozen_part window start length)
        (Err ResourceError Bytes ResourceError.InvalidBounds)
  }

fn frozen_part (window : Window) (start : Int) (length : Int) : Result ResourceError Bytes =
  match window {
    MkWindow held octets ↦
      when
        (Result ResourceError Bytes)
        (bool_and
          (eq_int start held)
          (eq_int length (told_length (list_length UInt8 octets) 0)))
        (Ok ResourceError Bytes (list_to_bytes octets))
        (slice_answer (bytes_slice (list_to_bytes octets) (sub_int start held) length))
  }

fn slice_answer (part : Option Bytes) : Result ResourceError Bytes =
  match part {
    None ↦ Err ResourceError Bytes ResourceError.InvalidBounds;
    Some octets ↦ Ok ResourceError Bytes octets
  }

fn metadata_answer (found : Option ModelFile) : Result ResourceError FileMetadata =
  match found {
    None ↦ Err ResourceError FileMetadata ResourceError.Closed;
    Some file ↦
      match file {
        MkModelFile _ _ metadata ↦ metadata
      }
  }

-- Releasing. The model has no live resource of another kind.
fn by_kind (a : Type) (kind : ResourceKind) (file : a) (buffer : a) (neither : a) : a =
  match kind {
    ResourceKind.FsHandle ↦ file;
    ResourceKind.Buffer ↦ buffer;
    ResourceKind.Mapping ↦ neither;
    ResourceKind.SpawnPlan ↦ neither;
    ResourceKind.ChildProcess ↦ neither;
    ResourceKind.PipeRead ↦ neither;
    ResourceKind.PipeWrite ↦ neither;
    ResourceKind.SocketListener ↦ neither;
    ResourceKind.SocketStream ↦ neither;
    ResourceKind.SocketDatagram ↦ neither;
    ResourceKind.ReadinessSet ↦ neither;
    ResourceKind.EventCounter ↦ neither;
    ResourceKind.MonotonicTimer ↦ neither;
    ResourceKind.SignalClaim ↦ neither
  }

fn is_live (world : World) (kind : ResourceKind) (number : Nat) : Bool =
  by_kind
    Bool
    kind
    (is_some ModelFile (file_at (open_files world) number))
    (is_some Window (buffer_at (open_buffers world) number))
    False

pub fn release_answer (refused : Option ResourceError) : Result ResourceError Unit =
  match refused {
    None ↦ Ok ResourceError Unit MkUnit;
    Some error ↦ Err ResourceError Unit error
  }

fn released (live : Bool) (refused : Option ResourceError) : Result ResourceError Unit =
  match live {
    False ↦ Err ResourceError Unit ResourceError.Closed;
    True ↦ release_answer refused
  }

fn without (world : World) (kind : ResourceKind) (number : Nat) : World =
  by_kind
    World
    kind
    (with_files world (drop_file (open_files world) number))
    (with_buffers world (drop_buffer (open_buffers world) number))
    world

fn after_release (live : Bool) (world : World) : World =
  match live {
    False ↦ world;
    True ↦ release_spent world
  }

-- The console.

pub data InputStep = MkInputStep (Result IOError ReadResult) ModelInput

export MkInputStep

pub fn input_step (input : ModelInput) (limit : Int) : InputStep =
  match leq_int 1 limit {
    False ↦
      MkInputStep
        (match eq_int limit 0 {
          True ↦ Ok IOError ReadResult (ReadResult.Chunk (list_to_bytes (Nil UInt8)));
          False ↦ Err IOError ReadResult IOError.InvalidInput
        })
        input;
    True ↦
      match input {
        MkModelInput octets end chances ↦
          input_read
            octets
            end
            (later (Chance IOError) chances)
            (reading IOError octets end (room_of limit) chances)
      }
  }

pub fn input_read
      (octets : List UInt8)
      (end : Option IOError)
      (chances : List (Chance IOError))
      (found : Reading IOError)
    : InputStep =
  match found {
    FindsError error ↦
      MkInputStep (Err IOError ReadResult error) (MkModelInput octets end chances);
    FindsEnd ↦
      MkInputStep (Ok IOError ReadResult ReadResult.Eof) (MkModelInput octets end chances);
    Finds x taken left ↦
      MkInputStep
        (Ok IOError ReadResult (ReadResult.Chunk (list_to_bytes (Cons UInt8 x taken))))
        (MkModelInput left end chances)
  }

pub fn input_answer (step : InputStep) : Result IOError ReadResult =
  match step {
    MkInputStep answer _ ↦ answer
  }

pub fn input_left (step : InputStep) : ModelInput =
  match step {
    MkInputStep _ left ↦ left
  }

-- A negative size is refused before the stream is looked at.
fn read_says
      (world : World) (stream : ConsoleStream) (limit : Int)
    : Result IOError ReadResult =
  match leq_int 0 limit {
    False ↦ Err IOError ReadResult IOError.InvalidInput;
    True ↦ read_by_stream world stream limit
  }

fn read_by_stream
      (world : World) (stream : ConsoleStream) (limit : Int)
    : Result IOError ReadResult =
  match stream {
    ConsoleStream.Stdin ↦ input_answer (input_step (standard_input world) limit);
    ConsoleStream.Stdout ↦ Err IOError ReadResult IOError.Unsupported;
    ConsoleStream.Stderr ↦ Err IOError ReadResult IOError.Unsupported
  }

fn write_says
      (world : World) (stream : ConsoleStream) (octets : List UInt8)
    : Result IOError Unit =
  match stream {
    ConsoleStream.Stdin ↦ Err IOError Unit IOError.Unsupported;
    ConsoleStream.Stdout ↦ written_answer (standard_output world) octets;
    ConsoleStream.Stderr ↦ written_answer (standard_error world) octets
  }

fn after_read (world : World) (stream : ConsoleStream) (limit : Int) : World =
  match stream {
    ConsoleStream.Stdin ↦
      with_input world (input_left (input_step (standard_input world) limit));
    ConsoleStream.Stdout ↦ world;
    ConsoleStream.Stderr ↦ world
  }

fn after_write (world : World) (stream : ConsoleStream) (octets : List UInt8) : World =
  match stream {
    ConsoleStream.Stdin ↦ world;
    ConsoleStream.Stdout ↦ with_output world (written_output (standard_output world) octets);
    ConsoleStream.Stderr ↦ with_error world (written_output (standard_error world) octets)
  }

-- The model describes no flush and no question about a terminal, so these two answers never
-- count.
fn console_says (world : World) (op : ConsoleOp) : console_resp op =
  match op {
    ConsoleOp.Read stream limit ↦ read_says world stream limit;
    ConsoleOp.Write stream octets ↦ write_says world stream (bytes_to_list octets);
    ConsoleOp.Flush _ ↦ Ok IOError Unit MkUnit;
    ConsoleOp.IsTerminal _ ↦ False
  }

fn after_console (world : World) (op : ConsoleOp) : World =
  match op {
    ConsoleOp.Read stream limit ↦ after_read world stream limit;
    ConsoleOp.Write stream octets ↦ after_write world stream (bytes_to_list octets);
    ConsoleOp.Flush _ ↦ world;
    ConsoleOp.IsTerminal _ ↦ world
  }
```

## Using it

**One request.** A theorem takes the host and its agreement as parameters, in one
value, a `ModelHost`. This one says that `resourceMetadata` asks once, and that its
answer is what the model says. It holds for every model:

```ken example
import Capability.System.HostModel
  (AskMetadata,
    ModelHost,
    after_of,
    asked,
    asked_once,
    first_agrees,
    number_of,
    run_on,
    says_of)

import Capability.System.Resource (resourceMetadata)

theorem metadata_is_asked_once
      (a : Auth)
      (w : Type)
      (h : ModelHost a w)
      (world : w)
      (file : Resource ResourceKind.FsHandle)
    : Equal
        (Prod (Result ResourceError FileMetadata) w)
        (run_on a w (Result ResourceError FileMetadata) h world (resourceMetadata a file))
        (asked
          w
          (after_of a w h)
          (says_of a w h)
          world
          (AskMetadata (number_of a w h ResourceKind.FsHandle file))) =
  asked_once
    a
    w
    (Result ResourceError FileMetadata)
    h
    world
    (resourceMetadata a file)
    (says_of a w h world (AskMetadata (number_of a w h ResourceKind.FsHandle file)))
    (after_of a w h world (AskMetadata (number_of a w h ResourceKind.FsHandle file)))
    (first_agrees a w (Result ResourceError FileMetadata) h world (resourceMetadata a file))
```

**A whole program** is proved in two steps:

1. **The run is a function.** Write the function that the program comes to: each
   action by `asked` or by one of the functions ending in `_told`. Prove with the
   laws of the next section that the run is that function, for every world and every
   model. `run_then` and `run_converted` join two actions, `run_in_file` and
   `run_in_buffer` are for brackets, and `run_host_repeat_turns` is for loops.
2. **The function does the right thing.** Put `says` and `after` of this package in
   for the model. From here on no host occurs. `turns_in_part` cuts a loop down to the
   parts of the world that it changes, and `turns_hold` carries an invariant through
   it.

No proof unfolds the bound of a loop. State what a loop does for any number of
doublings, then use it for `loop_doublings`.

## Laws & proofs

### Hosts

```ken
-- A host with its numbering, the model that describes it, and the proof that it agrees. It is a
-- parameter of each law: this package makes none.

pub data ModelHost (a : Auth) (w : Type) : Type where {
  MkModelHost :
    (number : (k : ResourceKind) → Resource k → Nat)
    → (cap_number : Cap a → Nat)
    → (host : HostAnswers a w)
    → (after : w → HostRequest → w)
    → (says : w → (q : HostRequest) → HostReply q)
    → HostAgrees a w number cap_number host says
    → ModelHost a w
}

export MkModelHost

pub fn number_of
      (a : Auth) (w : Type) (h : ModelHost a w) (k : ResourceKind) (resource : Resource k)
    : Nat =
  match h {
    MkModelHost number _ _ _ _ _ ↦ number k resource
  }

pub fn cap_number_of (a : Auth) (w : Type) (h : ModelHost a w) (cap : Cap a) : Nat =
  match h {
    MkModelHost _ cap_number _ _ _ _ ↦ cap_number cap
  }

fn answers_of (a : Auth) (w : Type) (h : ModelHost a w) : HostAnswers a w =
  match h {
    MkModelHost _ _ host _ _ _ ↦ host
  }

pub fn after_of (a : Auth) (w : Type) (h : ModelHost a w) (world : w) (q : HostRequest) : w =
  match h {
    MkModelHost _ _ _ after _ _ ↦ after world q
  }

pub fn says_of
      (a : Auth) (w : Type) (h : ModelHost a w) (world : w) (q : HostRequest)
    : HostReply q =
  match h {
    MkModelHost _ _ _ _ says _ ↦ says world q
  }

theorem agrees_of
      (a : Auth) (w : Type) (h : ModelHost a w)
    : HostAgrees a w
        (number_of a w h)
        (cap_number_of a w h)
        (answers_of a w h)
        (says_of a w h) =
  match h {
    MkModelHost _ _ _ _ _ agrees ↦ agrees
  }

pub fn run_on
      (a : Auth) (w : Type) (r : Type) (h : ModelHost a w) (world : w) (action : HostIO a r)
    : Prod r w =
  run_host
    a
    w
    r
    (number_of a w h)
    (cap_number_of a w h)
    (answers_of a w h)
    (after_of a w h)
    world
    action

-- The answer of the model to one request, and the world after it.

pub fn asked
      (w : Type)
      (after : w → HostRequest → w)
      (says : w → (q : HostRequest) → HostReply q)
      (world : w)
      (q : HostRequest)
    : Prod (HostReply q) w =
  MkProd (HostReply q) w (says world q) (after world q)
```

### Actions one after another

```ken
pub fn run_next
      (a : Auth)
      (w : Type)
      (x : Type)
      (r : Type)
      (h : ModelHost a w)
      (next : x → HostIO a r)
      (ended : Prod x w)
    : Prod r w =
  match ended {
    MkProd value world ↦ run_on a w r h world (next value)
  }

pub theorem run_then
      (a : Auth)
      (w : Type)
      (x : Type)
      (r : Type)
      (h : ModelHost a w)
      (world : w)
      (action : HostIO a x)
      (next : x → HostIO a r)
      (known : Prod x w)
      (ends : Equal (Prod x w) (run_on a w x h world action) known)
    : Equal
        (Prod r w)
        (run_on a w r h world (host_bind a x r action next))
        (run_next a w x r h next known) =
  J
    (λlast _.
      Equal
        (Prod r w)
        (run_on a w r h world (host_bind a x r action next))
        (run_next a w x r h next last))
    (run_host_bind
      a
      w
      x
      r
      (number_of a w h)
      (cap_number_of a w h)
      (answers_of a w h)
      (after_of a w h)
      world
      action
      next)
    ends

-- The same for a claim: what holds after the first action is the premise of the second.

pub theorem then_holds
      (a : Auth)
      (w : Type)
      (x : Type)
      (r : Type)
      (h : ModelHost a w)
      (world : w)
      (action : HostIO a x)
      (next : x → HostIO a r)
      (between : Prod x w → Prop)
      (holds : Prod r w → Prop)
      (first : between (run_on a w x h world action))
      (rest : (value : x)
        → (at : w)
        → between
        (MkProd x w value at)
        → holds
        (run_on a w r h at (next value)))
    : holds (run_on a w r h world (host_bind a x r action next)) =
  J
    (λended _. holds ended)
    (next_holds a w x r h next between holds rest (run_on a w x h world action) first)
    (sym
      (Prod r w)
      (run_on a w r h world (host_bind a x r action next))
      (run_next a w x r h next (run_on a w x h world action))
      (run_then a w x r h world action next (run_on a w x h world action) Refl))

theorem next_holds
      (a : Auth)
      (w : Type)
      (x : Type)
      (r : Type)
      (h : ModelHost a w)
      (next : x → HostIO a r)
      (between : Prod x w → Prop)
      (holds : Prod r w → Prop)
      (rest : (value : x)
        → (at : w)
        → between
        (MkProd x w value at)
        → holds
        (run_on a w r h at (next value)))
      (ended : Prod x w)
    : between ended → holds (run_next a w x r h next ended) =
  match ended {
    MkProd value at ↦ λfirst. rest value at first
  }

-- A result that is only converted.

pub fn with_result
      (x : Type) (r : Type) (w : Type) (convert : x → r) (ended : Prod x w)
    : Prod r w =
  match ended {
    MkProd value world ↦ MkProd r w (convert value) world
  }

pub fn converting (a : Auth) (x : Type) (r : Type) (convert : x → r) (value : x) : HostIO a r =
  host_pure a r (convert value)

pub theorem run_converted
      (a : Auth)
      (w : Type)
      (x : Type)
      (r : Type)
      (h : ModelHost a w)
      (world : w)
      (action : HostIO a x)
      (convert : x → r)
      (known : Prod x w)
      (ends : Equal (Prod x w) (run_on a w x h world action) known)
    : Equal
        (Prod r w)
        (run_on a w r h world (host_bind a x r action (converting a x r convert)))
        (with_result x r w convert known) =
  J
    (λlast _.
      Equal
        (Prod r w)
        (run_on a w r h world (host_bind a x r action (converting a x r convert)))
        last)
    (run_then a w x r h world action (converting a x r convert) known ends)
    (converted_next a w x r h convert known)

theorem converted_next
      (a : Auth)
      (w : Type)
      (x : Type)
      (r : Type)
      (h : ModelHost a w)
      (convert : x → r)
      (ended : Prod x w)
    : Equal
        (Prod r w)
        (run_next a w x r h (converting a x r convert) ended)
        (with_result x r w convert ended) =
  match ended {
    MkProd _ _ ↦ Refl
  }

-- What the first request of an action is answered: `first_answer_agrees` for this host.

pub theorem first_agrees
      (a : Auth) (w : Type) (r : Type) (h : ModelHost a w) (world : w) (action : HostIO a r)
    : FirstAnswerAgrees a w r
        (number_of a w h)
        (cap_number_of a w h)
        (answers_of a w h)
        (after_of a w h)
        (says_of a w h)
        world action =
  first_answer_agrees
    a
    w
    r
    (number_of a w h)
    (cap_number_of a w h)
    (answers_of a w h)
    (after_of a w h)
    (says_of a w h)
    (agrees_of a w h)
    world
    action

-- The run of an action that asks once and answers what it is told. Its `first_agrees` is `one`.

pub theorem asked_once
      (a : Auth)
      (w : Type)
      (r : Type)
      (h : ModelHost a w)
      (world : w)
      (action : HostIO a r)
      (said : r)
      (reached : w)
      (one : And
        (Equal r (run_result r w (run_on a w r h world action)) said)
        (Equal
          (Prod r w)
          (run_on a w r h world action)
          (MkProd r w (run_result r w (run_on a w r h world action)) reached)))
    : Equal (Prod r w) (run_on a w r h world action) (MkProd r w said reached) =
  J
    (λanswer _. Equal (Prod r w) (run_on a w r h world action) (MkProd r w answer reached))
    (one.2)
    (one.1)
```

### One request

`run_host_console_write`, `run_host_console_read` and `run_host_span_bytes` say that
each of these wrappers asks exactly once, and that its result and the world after
it are what the model says.

```ken
pub theorem run_host_console_write
      (a : Auth)
      (w : Type)
      (h : ModelHost a w)
      (world : w)
      (stream : ConsoleStream)
      (octets : Bytes)
    : Equal
        (Prod (Result IOError Unit) w)
        (run_on
          a
          w
          (Result IOError Unit)
          h
          world
          (host_console a (Result IOError Unit) (write stream octets)))
        (asked
          w
          (after_of a w h)
          (says_of a w h)
          world
          (AskConsole (ConsoleOp.Write stream octets))) =
  asked_once
    a
    w
    (Result IOError Unit)
    h
    world
    (host_console a (Result IOError Unit) (write stream octets))
    (says_of a w h world (AskConsole (ConsoleOp.Write stream octets)))
    (after_of a w h world (AskConsole (ConsoleOp.Write stream octets)))
    (first_agrees
      a
      w
      (Result IOError Unit)
      h
      world
      (host_console a (Result IOError Unit) (write stream octets)))

pub theorem run_host_console_read
      (a : Auth)
      (w : Type)
      (h : ModelHost a w)
      (world : w)
      (stream : ConsoleStream)
      (limit : Int)
    : Equal
        (Prod (Result IOError ReadResult) w)
        (run_on
          a
          w
          (Result IOError ReadResult)
          h
          world
          (host_console a (Result IOError ReadResult) (read stream limit)))
        (asked
          w
          (after_of a w h)
          (says_of a w h)
          world
          (AskConsole (ConsoleOp.Read stream limit))) =
  asked_once
    a
    w
    (Result IOError ReadResult)
    h
    world
    (host_console a (Result IOError ReadResult) (read stream limit))
    (says_of a w h world (AskConsole (ConsoleOp.Read stream limit)))
    (after_of a w h world (AskConsole (ConsoleOp.Read stream limit)))
    (first_agrees
      a
      w
      (Result IOError ReadResult)
      h
      world
      (host_console a (Result IOError ReadResult) (read stream limit)))

pub fn input_chunk (observed : Result IOError ReadResult) : InputChunk =
  match observed {
    Err cause ↦ InputFailed (ResourceError.ResourceHostIO cause);
    Ok got ↦
      match got {
        ReadResult.Eof ↦ InputEnd;
        ReadResult.Chunk octets ↦ InputOctets octets
      }
  }

pub theorem run_host_read_stdin_up_to
      (a : Auth) (w : Type) (h : ModelHost a w) (world : w) (limit : Int)
    : Equal
        (Prod InputChunk w)
        (run_on a w InputChunk h world (readStdinUpTo a limit))
        (with_result
          (Result IOError ReadResult)
          InputChunk
          w
          input_chunk
          (asked
            w
            (after_of a w h)
            (says_of a w h)
            world
            (AskConsole (ConsoleOp.Read ConsoleStream.Stdin limit)))) =
  run_converted
    a
    w
    (Result IOError ReadResult)
    InputChunk
    h
    world
    (host_console a (Result IOError ReadResult) (read ConsoleStream.Stdin limit))
    input_chunk
    (asked
      w
      (after_of a w h)
      (says_of a w h)
      world
      (AskConsole (ConsoleOp.Read ConsoleStream.Stdin limit)))
    (run_host_console_read a w h world ConsoleStream.Stdin limit)
```

```ken
pub fn buffer_number (a : Auth) (w : Type) (h : ModelHost a w) (buffer : BufferHandle) : Nat =
  match buffer_told (number_of a w h) buffer {
    MkProd number _ ↦ number
  }

pub fn buffer_capacity (a : Auth) (w : Type) (h : ModelHost a w) (buffer : BufferHandle) : Int =
  match buffer_told (number_of a w h) buffer {
    MkProd _ capacity ↦ capacity
  }

const zero : Int = 0

-- The request that freezing a described span makes.

pub fn freeze_of (buffer : Nat) (span : SpanTold) : HostRequest =
  match span {
    MkSpanTold origin start budget ↦ AskFreeze buffer start (told_length budget zero) origin
  }

pub theorem run_host_span_bytes
      (a : Auth)
      (w : Type)
      (h : ModelHost a w)
      (world : w)
      (buffer : BufferHandle)
      (span : BufferSpan)
    : Equal
        (Prod (Result ResourceError Bytes) w)
        (run_on a w (Result ResourceError Bytes) h world (spanBytes a buffer span))
        (asked
          w
          (after_of a w h)
          (says_of a w h)
          world
          (freeze_of (buffer_number a w h buffer) (span_told (number_of a w h) span))) =
  asked_once
    a
    w
    (Result ResourceError Bytes)
    h
    world
    (spanBytes a buffer span)
    (says_of
      a
      w
      h
      world
      (freeze_of (buffer_number a w h buffer) (span_told (number_of a w h) span)))
    (after_of
      a
      w
      h
      world
      (freeze_of (buffer_number a w h buffer) (span_told (number_of a w h) span)))
    (first_agrees a w (Result ResourceError Bytes) h world (spanBytes a buffer span))
```

### Reading a chunk

`readNextUpTo` and `readNextChunk` read once and then copy out what was read.
Their result holds no handle, so their laws give it whole. A window that is
refused or empty asks nothing, and only octets that were read are frozen.

```ken
pub fn frozen_chunk (got : Result ResourceError Bytes) : InputChunk =
  match got {
    Err error ↦ InputFailed error;
    Ok octets ↦ InputOctets octets
  }

-- What a chunk comes to, once the model has said what the read did. Only octets are frozen.

pub fn chunk_told
      (w : Type)
      (after : w → HostRequest → w)
      (says : w → (q : HostRequest) → HostReply q)
      (buffer : Nat)
      (read_told : Prod (Result ResourceError ReadTold) w)
    : Prod InputChunk w =
  match read_told {
    MkProd told world ↦
      match told {
        Err error ↦ MkProd InputChunk w (InputFailed error) world;
        Ok progress ↦
          match progress {
            ReadToldEof ↦ MkProd InputChunk w InputEnd world;
            ReadToldSome span _ _ ↦
              match span {
                MkSpanTold origin start budget ↦
                  with_result
                    (Result ResourceError Bytes)
                    InputChunk
                    w
                    frozen_chunk
                    (asked
                      w
                      after
                      says
                      world
                      (AskFreeze buffer start (told_length budget zero) origin))
              }
          }
      }
  }

-- A window that is refused or empty asks nothing.

pub fn next_chunk_told
      (w : Type)
      (after : w → HostRequest → w)
      (says : w → (q : HostRequest) → HostReply q)
      (file : Nat)
      (buffer : Nat)
      (world : w)
      (window : Result ResourceError (Option Int))
    : Prod InputChunk w =
  match window {
    Err error ↦ MkProd InputChunk w (InputFailed error) world;
    Ok length ↦
      match length {
        None ↦ MkProd InputChunk w InputEnd world;
        Some positive ↦
          chunk_told
            w
            after
            says
            buffer
            (asked w after says world (AskReadNext file buffer zero positive))
      }
  }

pub theorem run_host_read_next_up_to
      (a : Auth)
      (w : Type)
      (h : ModelHost a w)
      (file : Resource ResourceKind.FsHandle)
      (buffer : BufferHandle)
      (limit : Int)
      (world : w)
    : Equal
        (Prod InputChunk w)
        (run_on a w InputChunk h world (readNextUpTo a file buffer limit))
        (next_chunk_told
          w
          (after_of a w h)
          (says_of a w h)
          (number_of a w h ResourceKind.FsHandle file)
          (buffer_number a w h buffer)
          world
          (read_window zero limit (buffer_capacity a w h buffer))) =
  trans
    (Prod InputChunk w)
    (run_on a w InputChunk h world (readNextUpTo a file buffer limit))
    (run_next
      a
      w
      (Result ResourceError ReadProgress)
      InputChunk
      h
      (chunk_read a buffer)
      (run_on
        a
        w
        (Result ResourceError ReadProgress)
        h
        world
        (readNext a file buffer (MkBufferWindow zero limit))))
    (next_chunk_told
      w
      (after_of a w h)
      (says_of a w h)
      (number_of a w h ResourceKind.FsHandle file)
      (buffer_number a w h buffer)
      world
      (read_window zero limit (buffer_capacity a w h buffer)))
    (run_then
      a
      w
      (Result ResourceError ReadProgress)
      InputChunk
      h
      world
      (readNext a file buffer (MkBufferWindow zero limit))
      (chunk_read a buffer)
      (run_on
        a
        w
        (Result ResourceError ReadProgress)
        h
        world
        (readNext a file buffer (MkBufferWindow zero limit)))
      Refl)
    (chunk_after_window
      a
      w
      h
      file
      buffer
      world
      (run_on
        a
        w
        (Result ResourceError ReadProgress)
        h
        world
        (readNext a file buffer (MkBufferWindow zero limit)))
      (read_window zero limit (buffer_capacity a w h buffer))
      (run_host_read_next
        a
        w
        (number_of a w h)
        (cap_number_of a w h)
        (answers_of a w h)
        (after_of a w h)
        (says_of a w h)
        (agrees_of a w h)
        file
        buffer
        zero
        limit
        world))

-- `readNextChunk` asks for as much as any buffer holds.

pub const whole_buffer : Int = 9007199254740992

pub theorem run_host_read_next_chunk
      (a : Auth)
      (w : Type)
      (h : ModelHost a w)
      (file : Resource ResourceKind.FsHandle)
      (buffer : BufferHandle)
      (world : w)
    : Equal
        (Prod InputChunk w)
        (run_on a w InputChunk h world (readNextChunk a file buffer))
        (next_chunk_told
          w
          (after_of a w h)
          (says_of a w h)
          (number_of a w h ResourceKind.FsHandle file)
          (buffer_number a w h buffer)
          world
          (read_window zero whole_buffer (buffer_capacity a w h buffer))) =
  run_host_read_next_up_to a w h file buffer whole_buffer world

-- What `readNextUpTo` does after its read.
proc chunk_read
      (a : Auth) (buffer : BufferHandle) (observed : Result ResourceError ReadProgress)
    : HostIO a InputChunk
    visits [FS] =
  match observed {
    Err error ↦ host_pure a InputChunk (InputFailed error);
    Ok progress ↦
      match progress {
        ReadProgress.ReadEof ↦ host_pure a InputChunk InputEnd;
        ReadProgress.ReadSome span _ ↦
          host_bind
            a
            (Result ResourceError Bytes)
            InputChunk
            (spanBytes a buffer span)
            (converting a (Result ResourceError Bytes) InputChunk frozen_chunk)
      }
  }

theorem chunk_after_read
      (a : Auth)
      (w : Type)
      (h : ModelHost a w)
      (buffer : BufferHandle)
      (world : w)
      (got : Result ResourceError ReadProgress)
    : Equal
        (Prod InputChunk w)
        (run_on a w InputChunk h world (chunk_read a buffer got))
        (chunk_told
          w
          (after_of a w h)
          (says_of a w h)
          (buffer_number a w h buffer)
          (MkProd
            (Result ResourceError ReadTold)
            w
            (answer_told ResourceError ReadProgress ReadTold (read_told (number_of a w h)) got)
            world)) =
  match got {
    Err _ ↦ Refl;
    Ok progress ↦
      match progress {
        ReadProgress.ReadEof ↦ Refl;
        ReadProgress.ReadSome span count ↦
          run_converted
            a
            w
            (Result ResourceError Bytes)
            InputChunk
            h
            world
            (spanBytes a buffer span)
            frozen_chunk
            (asked
              w
              (after_of a w h)
              (says_of a w h)
              world
              (freeze_of (buffer_number a w h buffer) (span_told (number_of a w h) span)))
            (run_host_span_bytes a w h world buffer span)
      }
  }

theorem chunk_after_window
      (a : Auth)
      (w : Type)
      (h : ModelHost a w)
      (file : Resource ResourceKind.FsHandle)
      (buffer : BufferHandle)
      (world : w)
      (ended : Prod (Result ResourceError ReadProgress) w)
      (window : Result ResourceError (Option Int))
    : ReadNextRun a w
        (number_of a w h)
        (after_of a w h)
        (says_of a w h)
        file buffer zero world window ended
      → Equal
        (Prod InputChunk w)
        (run_next
          a
          w
          (Result ResourceError ReadProgress)
          InputChunk
          h
          (chunk_read a buffer)
          ended)
        (next_chunk_told
          w
          (after_of a w h)
          (says_of a w h)
          (number_of a w h ResourceKind.FsHandle file)
          (buffer_number a w h buffer)
          world
          window) =
  match window {
    Err error ↦
      λends.
        cong
          (Prod (Result ResourceError ReadProgress) w)
          (Prod InputChunk w)
          ended
          (MkProd
            (Result ResourceError ReadProgress)
            w
            (Err ResourceError ReadProgress error)
            world)
          (run_next a w (Result ResourceError ReadProgress) InputChunk h (chunk_read a buffer))
          ends;
    Ok length ↦
      match length {
        None ↦
          λends.
            cong
              (Prod (Result ResourceError ReadProgress) w)
              (Prod InputChunk w)
              ended
              (MkProd
                (Result ResourceError ReadProgress)
                w
                (Ok ResourceError ReadProgress ReadProgress.ReadEof)
                world)
              (run_next
                a
                w
                (Result ResourceError ReadProgress)
                InputChunk
                h
                (chunk_read a buffer))
              ends;
        Some positive ↦
          λends.
            chunk_after_request
              a
              w
              h
              buffer
              ended
              (says_of
                a
                w
                h
                world
                (AskReadNext
                  (number_of a w h ResourceKind.FsHandle file)
                  (buffer_number a w h buffer)
                  zero
                  positive))
              (after_of
                a
                w
                h
                world
                (AskReadNext
                  (number_of a w h ResourceKind.FsHandle file)
                  (buffer_number a w h buffer)
                  zero
                  positive))
              ends
      }
  }

theorem chunk_after_request
      (a : Auth)
      (w : Type)
      (h : ModelHost a w)
      (buffer : BufferHandle)
      (ended : Prod (Result ResourceError ReadProgress) w)
      (said : Result ResourceError ReadTold)
      (reached : w)
      (one : And
        (Equal
          (Result ResourceError ReadTold)
          (answer_told
            ResourceError
            ReadProgress
            ReadTold
            (read_told (number_of a w h))
            (run_result (Result ResourceError ReadProgress) w ended))
          said)
        (Equal
          (Prod (Result ResourceError ReadProgress) w)
          ended
          (MkProd
            (Result ResourceError ReadProgress)
            w
            (run_result (Result ResourceError ReadProgress) w ended)
            reached)))
    : Equal
        (Prod InputChunk w)
        (run_next
          a
          w
          (Result ResourceError ReadProgress)
          InputChunk
          h
          (chunk_read a buffer)
          ended)
        (chunk_told
          w
          (after_of a w h)
          (says_of a w h)
          (buffer_number a w h buffer)
          (MkProd (Result ResourceError ReadTold) w said reached)) =
  J
    (λtold _.
      Equal
        (Prod InputChunk w)
        (run_next
          a
          w
          (Result ResourceError ReadProgress)
          InputChunk
          h
          (chunk_read a buffer)
          ended)
        (chunk_told
          w
          (after_of a w h)
          (says_of a w h)
          (buffer_number a w h buffer)
          (MkProd (Result ResourceError ReadTold) w told reached)))
    (trans
      (Prod InputChunk w)
      (run_next
        a
        w
        (Result ResourceError ReadProgress)
        InputChunk
        h
        (chunk_read a buffer)
        ended)
      (run_on
        a
        w
        InputChunk
        h
        reached
        (chunk_read a buffer (run_result (Result ResourceError ReadProgress) w ended)))
      (chunk_told
        w
        (after_of a w h)
        (says_of a w h)
        (buffer_number a w h buffer)
        (MkProd
          (Result ResourceError ReadTold)
          w
          (answer_told
            ResourceError
            ReadProgress
            ReadTold
            (read_told (number_of a w h))
            (run_result (Result ResourceError ReadProgress) w ended))
          reached))
      (cong
        (Prod (Result ResourceError ReadProgress) w)
        (Prod InputChunk w)
        ended
        (MkProd
          (Result ResourceError ReadProgress)
          w
          (run_result (Result ResourceError ReadProgress) w ended)
          reached)
        (run_next a w (Result ResourceError ReadProgress) InputChunk h (chunk_read a buffer))
        (one.2))
      (chunk_after_read
        a
        w
        h
        buffer
        reached
        (run_result (Result ResourceError ReadProgress) w ended)))
    (one.1)
```

### Brackets

`run_in_file` and `run_in_buffer` need to know what the body comes to for every
handle with the number that the model gave, since a number does not determine a
handle.

```ken
-- A bracket, by what the model says of its acquisition: no body if it refuses, otherwise the
-- body with that number, and the release in the world in which the body ended.

pub fn bracket_told
      (o : Type)
      (e : Type)
      (r : Type)
      (w : Type)
      (after : w → HostRequest → w)
      (says : w → (q : HostRequest) → HostReply q)
      (kind : ResourceKind)
      (told : Nat → w → Prod (ResourceBodyResult e r) w)
      (acquired : Prod (Result o Nat) w)
    : Prod (Result o (ResourceBracketResult e r)) w =
  match acquired {
    MkProd said world ↦
      match said {
        Err error ↦
          MkProd
            (Result o (ResourceBracketResult e r))
            w
            (Err o (ResourceBracketResult e r) error)
            world;
        Ok n ↦ settled o e r w says after kind n (told n world)
      }
  }

pub theorem run_in_file
      (a : Auth)
      (w : Type)
      (e : Type)
      (r : Type)
      (h : ModelHost a w)
      (cap : Cap a)
      (path : Bytes)
      (mode : ResourceOpenMode)
      (body : Resource ResourceKind.FsHandle → HostIO a (ResourceBodyResult e r))
      (told : Nat → w → Prod (ResourceBodyResult e r) w)
      (each : (n : Nat)
        → (handle : Resource ResourceKind.FsHandle)
        → Equal
        Nat
        (number_of a w h ResourceKind.FsHandle handle)
        n
        → (at : w)
        → Equal
        (Prod (ResourceBodyResult e r) w)
        (run_on a w (ResourceBodyResult e r) h at (body handle))
        (told n at))
      (world : w)
    : Equal
        (Prod (Result FileError (ResourceBracketResult e r)) w)
        (run_on
          a
          w
          (Result FileError (ResourceBracketResult e r))
          h
          world
          (withResource a e r cap path mode body))
        (bracket_told
          FileError
          e
          r
          w
          (after_of a w h)
          (says_of a w h)
          ResourceKind.FsHandle
          told
          (asked
            w
            (after_of a w h)
            (says_of a w h)
            world
            (AskOpen (cap_number_of a w h cap) path mode))) =
  run_host_with_resource
    a
    w
    e
    r
    (number_of a w h)
    (cap_number_of a w h)
    (answers_of a w h)
    (after_of a w h)
    (says_of a w h)
    (agrees_of a w h)
    cap
    path
    mode
    body
    world
    (bracket_told
      FileError
      e
      r
      w
      (after_of a w h)
      (says_of a w h)
      ResourceKind.FsHandle
      told
      (asked
        w
        (after_of a w h)
        (says_of a w h)
        world
        (AskOpen (cap_number_of a w h cap) path mode)))
    (run_in_file_in
      a
      w
      e
      r
      h
      body
      told
      each
      (after_of a w h world (AskOpen (cap_number_of a w h cap) path mode))
      (says_of a w h world (AskOpen (cap_number_of a w h cap) path mode)))

theorem run_in_file_in
      (a : Auth)
      (w : Type)
      (e : Type)
      (r : Type)
      (h : ModelHost a w)
      (body : Resource ResourceKind.FsHandle → HostIO a (ResourceBodyResult e r))
      (told : Nat → w → Prod (ResourceBodyResult e r) w)
      (each : (n : Nat)
        → (handle : Resource ResourceKind.FsHandle)
        → Equal
        Nat
        (number_of a w h ResourceKind.FsHandle handle)
        n
        → (at : w)
        → Equal
        (Prod (ResourceBodyResult e r) w)
        (run_on a w (ResourceBodyResult e r) h at (body handle))
        (told n at))
      (world : w)
      (said : Result FileError Nat)
    : ResourceRun a w e r
        (number_of a w h)
        (cap_number_of a w h)
        (answers_of a w h)
        (after_of a w h)
        (says_of a w h)
        body world
        (bracket_told
          FileError
          e
          r
          w
          (after_of a w h)
          (says_of a w h)
          ResourceKind.FsHandle
          told
          (MkProd (Result FileError Nat) w said world))
        said =
  match said {
    Err _ ↦ Refl;
    Ok n ↦
      λhandle same.
        cong
          (Prod (ResourceBodyResult e r) w)
          (Prod (Result FileError (ResourceBracketResult e r)) w)
          (run_on a w (ResourceBodyResult e r) h world (body handle))
          (told n world)
          (settled FileError e r w (says_of a w h) (after_of a w h) ResourceKind.FsHandle n)
          (each n handle same world)
  }

pub theorem run_in_buffer
      (a : Auth)
      (w : Type)
      (e : Type)
      (r : Type)
      (h : ModelHost a w)
      (capacity : Int)
      (body : BufferHandle → HostIO a (ResourceBodyResult e r))
      (told : Nat → w → Prod (ResourceBodyResult e r) w)
      (each : (n : Nat)
        → (handle : BufferHandle)
        → Equal
        (Prod Nat Int)
        (buffer_told (number_of a w h) handle)
        (MkProd Nat Int n capacity)
        → (at : w)
        → Equal
        (Prod (ResourceBodyResult e r) w)
        (run_on a w (ResourceBodyResult e r) h at (body handle))
        (told n at))
      (world : w)
    : Equal
        (Prod (Result ResourceError (ResourceBracketResult e r)) w)
        (run_on
          a
          w
          (Result ResourceError (ResourceBracketResult e r))
          h
          world
          (withBuffer a e r capacity body))
        (bracket_told
          ResourceError
          e
          r
          w
          (after_of a w h)
          (says_of a w h)
          ResourceKind.Buffer
          told
          (asked w (after_of a w h) (says_of a w h) world (AskBuffer capacity))) =
  run_host_with_buffer
    a
    w
    e
    r
    (number_of a w h)
    (cap_number_of a w h)
    (answers_of a w h)
    (after_of a w h)
    (says_of a w h)
    (agrees_of a w h)
    capacity
    body
    world
    (bracket_told
      ResourceError
      e
      r
      w
      (after_of a w h)
      (says_of a w h)
      ResourceKind.Buffer
      told
      (asked w (after_of a w h) (says_of a w h) world (AskBuffer capacity)))
    (run_in_buffer_in
      a
      w
      e
      r
      h
      capacity
      body
      told
      each
      (after_of a w h world (AskBuffer capacity))
      (says_of a w h world (AskBuffer capacity)))

theorem run_in_buffer_in
      (a : Auth)
      (w : Type)
      (e : Type)
      (r : Type)
      (h : ModelHost a w)
      (capacity : Int)
      (body : BufferHandle → HostIO a (ResourceBodyResult e r))
      (told : Nat → w → Prod (ResourceBodyResult e r) w)
      (each : (n : Nat)
        → (handle : BufferHandle)
        → Equal
        (Prod Nat Int)
        (buffer_told (number_of a w h) handle)
        (MkProd Nat Int n capacity)
        → (at : w)
        → Equal
        (Prod (ResourceBodyResult e r) w)
        (run_on a w (ResourceBodyResult e r) h at (body handle))
        (told n at))
      (world : w)
      (said : Result ResourceError Nat)
    : BufferRun a w e r
        (number_of a w h)
        (cap_number_of a w h)
        (answers_of a w h)
        (after_of a w h)
        (says_of a w h)
        capacity body world
        (bracket_told
          ResourceError
          e
          r
          w
          (after_of a w h)
          (says_of a w h)
          ResourceKind.Buffer
          told
          (MkProd (Result ResourceError Nat) w said world))
        said =
  match said {
    Err _ ↦ Refl;
    Ok n ↦
      λhandle same.
        cong
          (Prod (ResourceBodyResult e r) w)
          (Prod (Result ResourceError (ResourceBracketResult e r)) w)
          (run_on a w (ResourceBodyResult e r) h world (body handle))
          (told n world)
          (settled ResourceError e r w (says_of a w h) (after_of a w h) ResourceKind.Buffer n)
          (each n handle same world)
  }
```

### Loops

`run_host_repeat_turns` turns the loop over actions into `turns_told`, a loop over
worlds. At no doublings it is one step. One doubling more is the loop, and then the
loop again from the state and the world that it reached, unless it is done.

```ken
-- The loop of `repeat_turns`, on a step that is a plain function of the state and the world.

pub fn turns_told
      (s : Type)
      (r : Type)
      (w : Type)
      (step : s → w → Prod (Turn s r) w)
      (doublings : Nat)
      (state : s)
      (world : w)
    : Prod (Turn s r) w =
  match doublings {
    Zero ↦ step state world;
    Suc half ↦ turns_told_on s r w step half (turns_told s r w step half state world)
  }

pub fn turns_told_on
      (s : Type)
      (r : Type)
      (w : Type)
      (step : s → w → Prod (Turn s r) w)
      (half : Nat)
      (ended : Prod (Turn s r) w)
    : Prod (Turn s r) w =
  match ended {
    MkProd turn world ↦
      match turn {
        Done value ↦ MkProd (Turn s r) w (Done s r value) world;
        Again reached ↦ turns_told s r w step half reached world
      }
  }

pub theorem run_host_repeat_turns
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
      (doublings : Nat)
      (state : s)
      (world : w)
    : Equal
        (Prod (Turn s r) w)
        (run_on a w (Turn s r) h world (repeat_turns a s r step doublings state))
        (turns_told s r w told doublings state world) =
  match doublings {
    Zero ↦ each state world;
    Suc half ↦
      trans
        (Prod (Turn s r) w)
        (run_on a w (Turn s r) h world (repeat_turns a s r step (Suc half) state))
        (run_next
          a
          w
          (Turn s r)
          (Turn s r)
          h
          (repeat_turns_on a s r step half)
          (turns_told s r w told half state world))
        (turns_told_on s r w told half (turns_told s r w told half state world))
        (run_then
          a
          w
          (Turn s r)
          (Turn s r)
          h
          world
          (repeat_turns a s r step half state)
          (repeat_turns_on a s r step half)
          (turns_told s r w told half state world)
          (run_host_repeat_turns a w s r h step told each half state world))
        (repeat_turns_after
          a
          w
          s
          r
          h
          step
          told
          each
          half
          (turns_told s r w told half state world))
  }

theorem repeat_turns_after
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
      (half : Nat)
      (ended : Prod (Turn s r) w)
    : Equal
        (Prod (Turn s r) w)
        (run_next a w (Turn s r) (Turn s r) h (repeat_turns_on a s r step half) ended)
        (turns_told_on s r w told half ended) =
  match ended {
    MkProd turn world ↦
      match turn {
        Done _ ↦ Refl;
        Again reached ↦ run_host_repeat_turns a w s r h step told each half reached world
      }
  }

-- What a loop keeps. `during n` speaks of a state with at most `n` turns to go, so
-- a proof about a bound counts `n` down; other proofs ignore it.

pub fn TurnHolds
      (s : Type)
      (r : Type)
      (w : Type)
      (during : Nat → s → w → Prop)
      (finally : r → w → Prop)
      (n : Nat)
      (ended : Prod (Turn s r) w)
    : Prop =
  match ended {
    MkProd turn world ↦
      match turn {
        Done value ↦ finally value world;
        Again reached ↦ during n reached world
      }
  }

pub theorem turns_hold
      (s : Type)
      (r : Type)
      (w : Type)
      (during : Nat → s → w → Prop)
      (finally : r → w → Prop)
      (step : s → w → Prod (Turn s r) w)
      (each : (n : Nat)
        → (state : s)
        → (world : w)
        → during
        (Suc n)
        state
        world
        → TurnHolds
        s
        r
        w
        during
        finally
        n
        (step state world))
      (doublings : Nat)
      (n : Nat)
      (state : s)
      (world : w)
    : during (add n (two_to doublings)) state world
      → TurnHolds s r w during finally n (turns_told s r w step doublings state world) =
  match doublings {
    Zero ↦ λheld. each n state world held;
    Suc half ↦
      λheld.
        turns_hold_after
          s
          r
          w
          during
          finally
          step
          each
          half
          n
          (turns_told s r w step half state world)
          (turns_hold
            s
            r
            w
            during
            finally
            step
            each
            half
            (add n (two_to half))
            state
            world
            (J
              (λturns _. during turns state world)
              held
              ((proof assoc for add) n (two_to half) (two_to half))))
  }

theorem turns_hold_after
      (s : Type)
      (r : Type)
      (w : Type)
      (during : Nat → s → w → Prop)
      (finally : r → w → Prop)
      (step : s → w → Prod (Turn s r) w)
      (each : (n : Nat)
        → (state : s)
        → (world : w)
        → during
        (Suc n)
        state
        world
        → TurnHolds
        s
        r
        w
        during
        finally
        n
        (step state world))
      (half : Nat)
      (n : Nat)
      (ended : Prod (Turn s r) w)
    : TurnHolds s r w during finally (add n (two_to half)) ended
      → TurnHolds s r w during finally n (turns_told_on s r w step half ended) =
  match ended {
    MkProd turn world ↦
      match turn {
        Done _ ↦ λheld. held;
        Again reached ↦
          λheld. turns_hold s r w during finally step each half n reached world held
      }
  }

-- The same, for a loop that must end within its bound.

pub theorem turns_end
      (s : Type)
      (r : Type)
      (w : Type)
      (during : Nat → s → w → Prop)
      (finally : r → w → Prop)
      (step : s → w → Prod (Turn s r) w)
      (each : (n : Nat)
        → (state : s)
        → (world : w)
        → during
        (Suc n)
        state
        world
        → TurnHolds
        s
        r
        w
        during
        finally
        n
        (step state world))
      (doublings : Nat)
      (state : s)
      (world : w)
      (held : during (two_to doublings) state world)
    : TurnHolds s r w during finally Zero (turns_told s r w step doublings state world) =
  turns_hold
    s
    r
    w
    during
    finally
    step
    each
    doublings
    Zero
    state
    world
    (J
      (λturns _. during turns state world)
      held
      (sym
        Nat
        (add Zero (two_to doublings))
        (two_to doublings)
        ((proof zero_l for add) (two_to doublings))))

-- A step that changes only a small part of the world: the loop on that part is the whole loop.

pub theorem turns_in_part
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
      (doublings : Nat)
      (state : s)
      (part : v)
    : Equal
        (Prod (Turn s r) w)
        (turns_told s r w step doublings state (whole part))
        (with_world (Turn s r) v w whole (turns_told s r v small doublings state part)) =
  match doublings {
    Zero ↦ each state part;
    Suc half ↦
      J
        (λended _.
          Equal
            (Prod (Turn s r) w)
            (turns_told_on s r w step half ended)
            (with_world
              (Turn s r)
              v
              w
              whole
              (turns_told_on s r v small half (turns_told s r v small half state part))))
        (turns_in_part_after
          s
          r
          v
          w
          whole
          small
          step
          each
          half
          (turns_told s r v small half state part))
        (sym
          (Prod (Turn s r) w)
          (turns_told s r w step half state (whole part))
          (with_world (Turn s r) v w whole (turns_told s r v small half state part))
          (turns_in_part s r v w whole small step each half state part))
  }

theorem turns_in_part_after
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
      (half : Nat)
      (ended : Prod (Turn s r) v)
    : Equal
        (Prod (Turn s r) w)
        (turns_told_on s r w step half (with_world (Turn s r) v w whole ended))
        (with_world (Turn s r) v w whole (turns_told_on s r v small half ended)) =
  match ended {
    MkProd turn part ↦
      match turn {
        Done _ ↦ Refl;
        Again reached ↦ turns_in_part s r v w whole small step each half reached part
      }
  }

pub fn with_world
      (r : Type) (v : Type) (w : Type) (whole : v → w) (ended : Prod r v)
    : Prod r w =
  match ended {
    MkProd value part ↦ MkProd r w value (whole part)
  }
```

### Acquiring

```ken
-- What the model answers to an opening, and the world after it.

pub fn after_open
      (world : World) (found : Result FileError ModelFile)
    : Prod (Result FileError Nat) World =
  match found {
    Err error ↦ MkProd (Result FileError Nat) World (Err FileError Nat error) world;
    Ok file ↦
      MkProd
        (Result FileError Nat)
        World
        (Ok FileError Nat (next_file (open_files world)))
        (open_file world file)
  }

pub theorem open_asked
      (world : World) (cap : Nat) (path : Bytes) (mode : ResourceOpenMode)
    : Equal
        (Prod (Result FileError Nat) World)
        (asked World after says world (AskOpen cap path mode))
        (after_open (opened_in mode world) (found_at world cap path mode)) =
  open_answered world (opening_changes mode) (found_at world cap path mode)

theorem open_answered
      (world : World) (changes : Bool) (found : Result FileError ModelFile)
    : Equal
        (Prod (Result FileError Nat) World)
        (MkProd
          (Result FileError Nat)
          World
          (opened (open_files world) found)
          (after_opening (with_change changes world) found))
        (after_open (with_change changes world) found) =
  match found {
    Err _ ↦ Refl;
    Ok _ ↦
      match changes {
        True ↦ Refl;
        False ↦ Refl
      }
  }

-- An opening that can create or empty a file shows in the world, whatever the host answers. Any
-- other opening leaves `other_visited` as it was.

pub theorem opening_shows
      (world : World) (cap : Nat) (path : Bytes) (mode : ResourceOpenMode)
    : Equal Bool
        (other_visited (after world (AskOpen cap path mode)))
        (bool_or (opening_changes mode) (other_visited world)) =
  change_shows world (opening_changes mode) (found_at world cap path mode)

theorem change_shows
      (world : World) (changes : Bool) (found : Result FileError ModelFile)
    : Equal Bool
        (other_visited (after_opening (with_change changes world) found))
        (bool_or changes (other_visited world)) =
  match found {
    Err _ ↦
      match changes {
        True ↦ Proved;
        False ↦ Refl
      };
    Ok _ ↦
      match changes {
        True ↦ Proved;
        False ↦ Refl
      }
  }

pub fn after_buffer
      (world : World) (capacity : Int) (refused : Option ResourceError)
    : Prod (Result ResourceError Nat) World =
  match refused {
    Some error ↦ MkProd (Result ResourceError Nat) World (Err ResourceError Nat error) world;
    None ↦
      MkProd
        (Result ResourceError Nat)
        World
        (Ok ResourceError Nat (next_buffer (open_buffers world)))
        (open_buffer world capacity empty_window)
  }

pub theorem buffer_asked
      (world : World) (capacity : Int)
    : Equal
        (Prod (Result ResourceError Nat) World)
        (asked World after says world (AskBuffer capacity))
        (after_buffer
          (buffer_spent world)
          capacity
          (first_chance ResourceError (buffer_chances world))) =
  buffer_answered world capacity (first_chance ResourceError (buffer_chances world))

theorem buffer_answered
      (world : World) (capacity : Int) (refused : Option ResourceError)
    : Equal
        (Prod (Result ResourceError Nat) World)
        (MkProd
          (Result ResourceError Nat)
          World
          (allocated (open_buffers world) refused)
          (after_allocating (buffer_spent world) capacity refused))
        (after_buffer (buffer_spent world) capacity refused) =
  match refused {
    Some _ ↦ Refl;
    None ↦ Refl
  }
```

### Numbers of handles

```ken
-- The next number is free: no live handle of the kind has it, nor any larger one.

pub theorem next_file_is_free
      (files : List OpenFile) (number : Nat)
    : Equal Bool (leq_nat (next_file files) number) True
      → Equal (Option ModelFile) (file_at files number) (None ModelFile) =
  match files {
    Nil ↦ λ_. Proved;
    Cons first rest ↦
      match first {
        MkOpenFile n file ↦
          λleast.
            trans
              (Option ModelFile)
              (file_at (Cons OpenFile (MkOpenFile n file) rest) number)
              (file_at rest number)
              (None ModelFile)
              (not_at
                (Option ModelFile)
                n
                number
                (Some ModelFile file)
                (file_at rest number)
                ((proof trans for leq_nat)
                  (Suc n)
                  (Suc (add n (next_file rest)))
                  number
                  (leq_nat_add_left_bound n (next_file rest))
                  least))
              (next_file_is_free
                rest
                number
                ((proof trans for leq_nat)
                  (next_file rest)
                  (Suc (add n (next_file rest)))
                  number
                  (smaller_sum
                    n
                    (next_file rest)
                    (next_file rest)
                    ((proof refl for leq_nat) (next_file rest)))
                  least))
      }
  }

pub theorem next_buffer_is_free
      (buffers : List OpenBuffer) (number : Nat)
    : Equal Bool (leq_nat (next_buffer buffers) number) True
      → Equal (Option Window) (buffer_at buffers number) (None Window) =
  match buffers {
    Nil ↦ λ_. Proved;
    Cons first rest ↦
      match first {
        MkOpenBuffer n capacity window ↦
          λleast.
            trans
              (Option Window)
              (buffer_at (Cons OpenBuffer (MkOpenBuffer n capacity window) rest) number)
              (buffer_at rest number)
              (None Window)
              (not_at
                (Option Window)
                n
                number
                (Some Window window)
                (buffer_at rest number)
                ((proof trans for leq_nat)
                  (Suc n)
                  (Suc (add n (next_buffer rest)))
                  number
                  (leq_nat_add_left_bound n (next_buffer rest))
                  least))
              (next_buffer_is_free
                rest
                number
                ((proof trans for leq_nat)
                  (next_buffer rest)
                  (Suc (add n (next_buffer rest)))
                  number
                  (smaller_sum
                    n
                    (next_buffer rest)
                    (next_buffer rest)
                    ((proof refl for leq_nat) (next_buffer rest)))
                  least))
      }
  }

theorem same_number_itself (n : Nat) : Equal Bool (same_number n n) True =
  match n {
    Zero ↦ Proved;
    Suc m ↦ same_number_itself m
  }

theorem same_given
      (a : Type) (n : Nat) (yes : a) (no : a)
    : Equal a (when a (same_number n n) yes no) yes =
  cong Bool a (same_number n n) True (λsame. when a same yes no) (same_number_itself n)

theorem smaller_differs
      (m : Nat) (n : Nat)
    : Equal Bool (leq_nat (Suc m) n) True → Equal Bool (same_number m n) False =
  match m {
    Zero ↦
      match n {
        Zero ↦ λno. absurd no;
        Suc _ ↦ λ_. Proved
      };
    Suc m2 ↦
      match n {
        Zero ↦ λno. absurd no;
        Suc n2 ↦ smaller_differs m2 n2
      }
  }

theorem smaller_sum
      (m : Nat) (k : Nat) (n : Nat) (least : Equal Bool (leq_nat k n) True)
    : Equal Bool (leq_nat k (Suc (add m n))) True =
  leq_nat_weaken_right
    k
    (add m n)
    ((proof trans for leq_nat) k n (add m n) least (leq_nat_add_right_bound m n))

theorem not_at
      (a : Type)
      (m : Nat)
      (n : Nat)
      (yes : a)
      (no : a)
      (less : Equal Bool (leq_nat (Suc m) n) True)
    : Equal a (when a (same_number m n) yes no) no =
  cong Bool a (same_number m n) False (λsame. when a same yes no) (smaller_differs m n less)
```

### Releasing

```ken
-- The handle that was acquired last, closed.

pub theorem last_file_closes
      (world : World) (file : ModelFile)
    : Equal
        (Prod (Result ResourceError Unit) World)
        (asked
          World
          after
          says
          (open_file world file)
          (AskClose ResourceKind.FsHandle (next_file (open_files world))))
        (MkProd
          (Result ResourceError Unit)
          World
          (release_answer (first_chance ResourceError (release_chances world)))
          (release_spent world)) =
  J
    (λlive _.
      Equal
        (Prod (Result ResourceError Unit) World)
        (release_at
          (is_some ModelFile live)
          (release_chances world)
          (with_files
            (open_file world file)
            (drop_file
              (Cons
                OpenFile
                (MkOpenFile (next_file (open_files world)) file)
                (open_files world))
              (next_file (open_files world)))))
        (MkProd
          (Result ResourceError Unit)
          World
          (release_answer (first_chance ResourceError (release_chances world)))
          (release_spent world)))
    (cong
      (List OpenFile)
      (Prod (Result ResourceError Unit) World)
      (drop_file
        (Cons OpenFile (MkOpenFile (next_file (open_files world)) file) (open_files world))
        (next_file (open_files world)))
      (open_files world)
      (λkept.
        MkProd
          (Result ResourceError Unit)
          World
          (release_answer (first_chance ResourceError (release_chances world)))
          (release_spent (with_files world kept)))
      (same_given
        (List OpenFile)
        (next_file (open_files world))
        (open_files world)
        (Cons
          OpenFile
          (MkOpenFile (next_file (open_files world)) file)
          (drop_file (open_files world) (next_file (open_files world))))))
    (sym
      (Option ModelFile)
      (file_at
        (Cons OpenFile (MkOpenFile (next_file (open_files world)) file) (open_files world))
        (next_file (open_files world)))
      (Some ModelFile file)
      (same_given
        (Option ModelFile)
        (next_file (open_files world))
        (Some ModelFile file)
        (file_at (open_files world) (next_file (open_files world)))))

pub theorem last_buffer_closes
      (world : World) (capacity : Int) (window : Window)
    : Equal
        (Prod (Result ResourceError Unit) World)
        (asked
          World
          after
          says
          (open_buffer world capacity window)
          (AskClose ResourceKind.Buffer (next_buffer (open_buffers world))))
        (MkProd
          (Result ResourceError Unit)
          World
          (release_answer (first_chance ResourceError (release_chances world)))
          (release_spent world)) =
  J
    (λlive _.
      Equal
        (Prod (Result ResourceError Unit) World)
        (release_at
          (is_some Window live)
          (release_chances world)
          (with_buffers
            (open_buffer world capacity window)
            (drop_buffer
              (Cons
                OpenBuffer
                (MkOpenBuffer (next_buffer (open_buffers world)) capacity window)
                (open_buffers world))
              (next_buffer (open_buffers world)))))
        (MkProd
          (Result ResourceError Unit)
          World
          (release_answer (first_chance ResourceError (release_chances world)))
          (release_spent world)))
    (cong
      (List OpenBuffer)
      (Prod (Result ResourceError Unit) World)
      (drop_buffer
        (Cons
          OpenBuffer
          (MkOpenBuffer (next_buffer (open_buffers world)) capacity window)
          (open_buffers world))
        (next_buffer (open_buffers world)))
      (open_buffers world)
      (λkept.
        MkProd
          (Result ResourceError Unit)
          World
          (release_answer (first_chance ResourceError (release_chances world)))
          (release_spent (with_buffers world kept)))
      (same_given
        (List OpenBuffer)
        (next_buffer (open_buffers world))
        (open_buffers world)
        (Cons
          OpenBuffer
          (MkOpenBuffer (next_buffer (open_buffers world)) capacity window)
          (drop_buffer (open_buffers world) (next_buffer (open_buffers world))))))
    (sym
      (Option Window)
      (buffer_at
        (Cons
          OpenBuffer
          (MkOpenBuffer (next_buffer (open_buffers world)) capacity window)
          (open_buffers world))
        (next_buffer (open_buffers world)))
      (Some Window window)
      (same_given
        (Option Window)
        (next_buffer (open_buffers world))
        (Some Window window)
        (buffer_at (open_buffers world) (next_buffer (open_buffers world)))))

fn release_at
      (live : Bool) (chances : List (Option ResourceError)) (world : World)
    : Prod (Result ResourceError Unit) World =
  MkProd
    (Result ResourceError Unit)
    World
    (released live (first_chance ResourceError chances))
    (after_release live world)

-- A release changes neither the streams nor whether anything else was visited.

pub theorem release_keeps_output
      (world : World) (kind : ResourceKind) (number : Nat)
    : Equal ModelOutput
        (standard_output (after world (AskClose kind number)))
        (standard_output world) =
  release_keeps ModelOutput standard_output world kind number (λ_. Refl) (λ_. Refl) (λ_. Refl)

pub theorem release_keeps_error
      (world : World) (kind : ResourceKind) (number : Nat)
    : Equal ModelOutput
        (standard_error (after world (AskClose kind number)))
        (standard_error world) =
  release_keeps ModelOutput standard_error world kind number (λ_. Refl) (λ_. Refl) (λ_. Refl)

pub theorem release_visits_no_other
      (world : World) (kind : ResourceKind) (number : Nat)
    : Equal Bool (other_visited (after world (AskClose kind number))) (other_visited world) =
  release_keeps Bool other_visited world kind number (λ_. Refl) (λ_. Refl) (λ_. Refl)

theorem release_keeps
      (a : Type)
      (part : World → a)
      (world : World)
      (kind : ResourceKind)
      (number : Nat)
      (of_files : (files : List OpenFile)
        → Equal
        a
        (part (with_files world files))
        (part world))
      (of_buffers : (buffers : List OpenBuffer)
        → Equal
        a
        (part (with_buffers world buffers))
        (part world))
      (of_chances : (then_world : World)
        → Equal
        a
        (part (release_spent then_world))
        (part then_world))
    : Equal a (part (after world (AskClose kind number))) (part world) =
  trans
    a
    (part (after world (AskClose kind number)))
    (part (without world kind number))
    (part world)
    (spent_keeps a part (without world kind number) (is_live world kind number) of_chances)
    (without_keeps a part world kind number of_files of_buffers)

theorem spent_keeps
      (a : Type)
      (part : World → a)
      (world : World)
      (live : Bool)
      (of_chances : (then_world : World)
        → Equal
        a
        (part (release_spent then_world))
        (part then_world))
    : Equal a (part (after_release live world)) (part world) =
  match live {
    False ↦ Refl;
    True ↦ of_chances world
  }

theorem without_keeps
      (a : Type)
      (part : World → a)
      (world : World)
      (kind : ResourceKind)
      (number : Nat)
      (of_files : (files : List OpenFile)
        → Equal
        a
        (part (with_files world files))
        (part world))
      (of_buffers : (buffers : List OpenBuffer)
        → Equal
        a
        (part (with_buffers world buffers))
        (part world))
    : Equal a (part (without world kind number)) (part world) =
  match kind {
    ResourceKind.FsHandle ↦ of_files (drop_file (open_files world) number);
    ResourceKind.Buffer ↦ of_buffers (drop_buffer (open_buffers world) number);
    ResourceKind.Mapping ↦ Refl;
    ResourceKind.SpawnPlan ↦ Refl;
    ResourceKind.ChildProcess ↦ Refl;
    ResourceKind.PipeRead ↦ Refl;
    ResourceKind.PipeWrite ↦ Refl;
    ResourceKind.SocketListener ↦ Refl;
    ResourceKind.SocketStream ↦ Refl;
    ResourceKind.SocketDatagram ↦ Refl;
    ResourceKind.ReadinessSet ↦ Refl;
    ResourceKind.EventCounter ↦ Refl;
    ResourceKind.MonotonicTimer ↦ Refl;
    ResourceKind.SignalClaim ↦ Refl
  }
```

### Reading from the world

`next_chunk_read` is the law for a program that reads the file that it opened last
into the buffer that it allocated last.

```ken
-- A chunk of the file that was opened last, into the buffer that was allocated last: what the
-- caller gets, and what is left.

pub fn chunk_from
      (world : World)
      (capacity : Int)
      (left : List UInt8)
      (end : Option ResourceError)
      (metadata : Result ResourceError FileMetadata)
      (found : Reading ResourceError)
    : Prod InputChunk World =
  match found {
    FindsError error ↦
      MkProd
        InputChunk
        World
        (InputFailed error)
        (open_file (open_buffer world capacity empty_window) (MkModelFile left end metadata));
    FindsEnd ↦
      MkProd
        InputChunk
        World
        InputEnd
        (open_file (open_buffer world capacity empty_window) (MkModelFile left end metadata));
    Finds x taken rest ↦
      MkProd
        InputChunk
        World
        (InputOctets (list_to_bytes (Cons UInt8 x taken)))
        (open_file
          (open_buffer world capacity (MkWindow zero (Cons UInt8 x taken)))
          (MkModelFile rest end metadata))
  }

pub theorem next_chunk_read
      (world : World)
      (capacity : Int)
      (window : Window)
      (left : List UInt8)
      (end : Option ResourceError)
      (metadata : Result ResourceError FileMetadata)
      (length : Int)
    : Equal
        (Prod InputChunk World)
        (next_chunk_told
          World
          after
          says
          (next_file (open_files world))
          (next_buffer (open_buffers world))
          (open_file (open_buffer world capacity window) (MkModelFile left end metadata))
          (Ok ResourceError (Option Int) (Some Int length)))
        (chunk_from
          (read_spent world)
          capacity
          left
          end
          metadata
          (reading ResourceError left end (room_of length) (read_chances world))) =
  J
    (λfound _.
      Equal
        (Prod InputChunk World)
        (chunk_told
          World
          after
          says
          (next_buffer (open_buffers world))
          (MkProd
            (Result ResourceError ReadTold)
            World
            (read_answer (next_buffer (open_buffers world)) zero length found)
            (with_buffers
              (with_files
                (read_spent
                  (open_file
                    (open_buffer world capacity window)
                    (MkModelFile left end metadata)))
                (files_read
                  (open_files
                    (open_file
                      (open_buffer world capacity window)
                      (MkModelFile left end metadata)))
                  (next_file (open_files world))
                  found))
              (buffers_read
                (open_buffers
                  (open_file
                    (open_buffer world capacity window)
                    (MkModelFile left end metadata)))
                (next_buffer (open_buffers world))
                zero
                found))))
        (chunk_from
          (read_spent world)
          capacity
          left
          end
          metadata
          (reading ResourceError left end (room_of length) (read_chances world))))
    (chunk_found
      world
      capacity
      window
      left
      end
      metadata
      length
      (reading ResourceError left end (room_of length) (read_chances world)))
    (sym
      (Reading ResourceError)
      (read_by
        (open_file (open_buffer world capacity window) (MkModelFile left end metadata))
        (next_file (open_files world))
        (next_buffer (open_buffers world))
        length)
      (reading ResourceError left end (room_of length) (read_chances world))
      (last_file_read world capacity window left end metadata length))

theorem last_file_found
      (world : World) (file : ModelFile)
    : Equal
        (Option ModelFile)
        (file_at (open_files (open_file world file)) (next_file (open_files world)))
        (Some ModelFile file) =
  same_given
    (Option ModelFile)
    (next_file (open_files world))
    (Some ModelFile file)
    (file_at (open_files world) (next_file (open_files world)))

theorem last_buffer_found
      (world : World) (capacity : Int) (window : Window)
    : Equal
        (Option Window)
        (buffer_at
          (open_buffers (open_buffer world capacity window))
          (next_buffer (open_buffers world)))
        (Some Window window) =
  same_given
    (Option Window)
    (next_buffer (open_buffers world))
    (Some Window window)
    (buffer_at (open_buffers world) (next_buffer (open_buffers world)))

theorem last_file_read
      (world : World)
      (capacity : Int)
      (window : Window)
      (left : List UInt8)
      (end : Option ResourceError)
      (metadata : Result ResourceError FileMetadata)
      (length : Int)
    : Equal
        (Reading ResourceError)
        (read_by
          (open_file (open_buffer world capacity window) (MkModelFile left end metadata))
          (next_file (open_files world))
          (next_buffer (open_buffers world))
          length)
        (reading ResourceError left end (room_of length) (read_chances world)) =
  trans
    (Reading ResourceError)
    (read_by
      (open_file (open_buffer world capacity window) (MkModelFile left end metadata))
      (next_file (open_files world))
      (next_buffer (open_buffers world))
      length)
    (read_from
      (Some ModelFile (MkModelFile left end metadata))
      (buffer_at
        (open_buffers
          (open_file (open_buffer world capacity window) (MkModelFile left end metadata)))
        (next_buffer (open_buffers world)))
      (read_chances world)
      length)
    (reading ResourceError left end (room_of length) (read_chances world))
    (cong
      (Option ModelFile)
      (Reading ResourceError)
      (file_at
        (open_files
          (open_file (open_buffer world capacity window) (MkModelFile left end metadata)))
        (next_file (open_files world)))
      (Some ModelFile (MkModelFile left end metadata))
      (λfile.
        read_from
          file
          (buffer_at
            (open_buffers
              (open_file (open_buffer world capacity window) (MkModelFile left end metadata)))
            (next_buffer (open_buffers world)))
          (read_chances world)
          length)
      (last_file_found (open_buffer world capacity window) (MkModelFile left end metadata)))
    (cong
      (Option Window)
      (Reading ResourceError)
      (buffer_at
        (open_buffers
          (open_file (open_buffer world capacity window) (MkModelFile left end metadata)))
        (next_buffer (open_buffers world)))
      (Some Window window)
      (λheld.
        read_from
          (Some ModelFile (MkModelFile left end metadata))
          held
          (read_chances world)
          length)
      (last_buffer_found world capacity window))

theorem last_buffer_set
      (world : World) (capacity : Int) (window : Window) (now : Window)
    : Equal
        (List OpenBuffer)
        (set_buffer
          (open_buffers (open_buffer world capacity window))
          (next_buffer (open_buffers world))
          now)
        (open_buffers (open_buffer world capacity now)) =
  same_given
    (List OpenBuffer)
    (next_buffer (open_buffers world))
    (open_buffers (open_buffer world capacity now))
    (Cons
      OpenBuffer
      (MkOpenBuffer (next_buffer (open_buffers world)) capacity window)
      (set_buffer (open_buffers world) (next_buffer (open_buffers world)) now))

theorem last_file_moved
      (world : World)
      (left : List UInt8)
      (end : Option ResourceError)
      (metadata : Result ResourceError FileMetadata)
      (rest : List UInt8)
    : Equal
        (List OpenFile)
        (file_moved
          (open_files (open_file world (MkModelFile left end metadata)))
          (next_file (open_files world))
          rest
          (file_at
            (open_files (open_file world (MkModelFile left end metadata)))
            (next_file (open_files world))))
        (open_files (open_file world (MkModelFile rest end metadata))) =
  trans
    (List OpenFile)
    (file_moved
      (open_files (open_file world (MkModelFile left end metadata)))
      (next_file (open_files world))
      rest
      (file_at
        (open_files (open_file world (MkModelFile left end metadata)))
        (next_file (open_files world))))
    (set_file
      (open_files (open_file world (MkModelFile left end metadata)))
      (next_file (open_files world))
      (MkModelFile rest end metadata))
    (open_files (open_file world (MkModelFile rest end metadata)))
    (cong
      (Option ModelFile)
      (List OpenFile)
      (file_at
        (open_files (open_file world (MkModelFile left end metadata)))
        (next_file (open_files world)))
      (Some ModelFile (MkModelFile left end metadata))
      (file_moved
        (open_files (open_file world (MkModelFile left end metadata)))
        (next_file (open_files world))
        rest)
      (last_file_found world (MkModelFile left end metadata)))
    (same_given
      (List OpenFile)
      (next_file (open_files world))
      (open_files (open_file world (MkModelFile rest end metadata)))
      (Cons
        OpenFile
        (MkOpenFile (next_file (open_files world)) (MkModelFile left end metadata))
        (set_file
          (open_files world)
          (next_file (open_files world))
          (MkModelFile rest end metadata))))

theorem int_itself (n : Int) : Equal Bool (eq_int n n) True = int_eq_complete n n Refl

-- A freeze of all that was read gives exactly that.
theorem last_read_frozen
      (world : World) (capacity : Int) (start : Int) (octets : List UInt8)
    : Equal
        (Result ResourceError Bytes)
        (frozen
          (buffer_at
            (open_buffers (open_buffer world capacity (MkWindow start octets)))
            (next_buffer (open_buffers world)))
          (next_buffer (open_buffers world))
          start
          (told_length (list_length UInt8 octets) zero)
          (next_buffer (open_buffers world)))
        (Ok ResourceError Bytes (list_to_bytes octets)) =
  trans
    (Result ResourceError Bytes)
    (frozen
      (buffer_at
        (open_buffers (open_buffer world capacity (MkWindow start octets)))
        (next_buffer (open_buffers world)))
      (next_buffer (open_buffers world))
      start
      (told_length (list_length UInt8 octets) zero)
      (next_buffer (open_buffers world)))
    (frozen
      (Some Window (MkWindow start octets))
      (next_buffer (open_buffers world))
      start
      (told_length (list_length UInt8 octets) zero)
      (next_buffer (open_buffers world)))
    (Ok ResourceError Bytes (list_to_bytes octets))
    (cong
      (Option Window)
      (Result ResourceError Bytes)
      (buffer_at
        (open_buffers (open_buffer world capacity (MkWindow start octets)))
        (next_buffer (open_buffers world)))
      (Some Window (MkWindow start octets))
      (λheld.
        frozen
          held
          (next_buffer (open_buffers world))
          start
          (told_length (list_length UInt8 octets) zero)
          (next_buffer (open_buffers world)))
      (last_buffer_found world capacity (MkWindow start octets)))
    (trans
      (Result ResourceError Bytes)
      (frozen
        (Some Window (MkWindow start octets))
        (next_buffer (open_buffers world))
        start
        (told_length (list_length UInt8 octets) zero)
        (next_buffer (open_buffers world)))
      (frozen_part (MkWindow start octets) start (told_length (list_length UInt8 octets) zero))
      (Ok ResourceError Bytes (list_to_bytes octets))
      (same_given
        (Result ResourceError Bytes)
        (next_buffer (open_buffers world))
        (frozen_part
          (MkWindow start octets)
          start
          (told_length (list_length UInt8 octets) zero))
        (Err ResourceError Bytes ResourceError.InvalidBounds))
      (all_frozen start octets (told_length (list_length UInt8 octets) zero) Refl))

theorem all_frozen
      (start : Int)
      (octets : List UInt8)
      (length : Int)
      (all : Equal Int length (told_length (list_length UInt8 octets) zero))
    : Equal
        (Result ResourceError Bytes)
        (frozen_part (MkWindow start octets) start length)
        (Ok ResourceError Bytes (list_to_bytes octets)) =
  J
    (λsame _.
      Equal
        (Result ResourceError Bytes)
        (when
          (Result ResourceError Bytes)
          (bool_and same (eq_int length (told_length (list_length UInt8 octets) zero)))
          (Ok ResourceError Bytes (list_to_bytes octets))
          (slice_answer (bytes_slice (list_to_bytes octets) (sub_int start start) length)))
        (Ok ResourceError Bytes (list_to_bytes octets)))
    (cong
      Bool
      (Result ResourceError Bytes)
      (eq_int length (told_length (list_length UInt8 octets) zero))
      True
      (λsame.
        when
          (Result ResourceError Bytes)
          same
          (Ok ResourceError Bytes (list_to_bytes octets))
          (slice_answer (bytes_slice (list_to_bytes octets) (sub_int start start) length)))
      (int_eq_complete length (told_length (list_length UInt8 octets) zero) all))
    (sym Bool (eq_int start start) True (int_itself start))

theorem chunk_found
      (world : World)
      (capacity : Int)
      (window : Window)
      (left : List UInt8)
      (end : Option ResourceError)
      (metadata : Result ResourceError FileMetadata)
      (length : Int)
      (found : Reading ResourceError)
    : Equal
        (Prod InputChunk World)
        (chunk_told
          World
          after
          says
          (next_buffer (open_buffers world))
          (MkProd
            (Result ResourceError ReadTold)
            World
            (read_answer (next_buffer (open_buffers world)) zero length found)
            (with_buffers
              (with_files
                (read_spent
                  (open_file
                    (open_buffer world capacity window)
                    (MkModelFile left end metadata)))
                (files_read
                  (open_files
                    (open_file
                      (open_buffer world capacity window)
                      (MkModelFile left end metadata)))
                  (next_file (open_files world))
                  found))
              (buffers_read
                (open_buffers
                  (open_file
                    (open_buffer world capacity window)
                    (MkModelFile left end metadata)))
                (next_buffer (open_buffers world))
                zero
                found))))
        (chunk_from (read_spent world) capacity left end metadata found) =
  match found {
    FindsError error ↦
      cong
        (List OpenBuffer)
        (Prod InputChunk World)
        (set_buffer
          (open_buffers (open_buffer world capacity window))
          (next_buffer (open_buffers world))
          empty_window)
        (open_buffers (open_buffer world capacity empty_window))
        (λnow.
          MkProd
            InputChunk
            World
            (InputFailed error)
            (with_buffers
              (read_spent
                (open_file (open_buffer world capacity window) (MkModelFile left end metadata)))
              now))
        (last_buffer_set world capacity window empty_window);
    FindsEnd ↦
      cong
        (List OpenBuffer)
        (Prod InputChunk World)
        (set_buffer
          (open_buffers (open_buffer world capacity window))
          (next_buffer (open_buffers world))
          empty_window)
        (open_buffers (open_buffer world capacity empty_window))
        (λnow.
          MkProd
            InputChunk
            World
            InputEnd
            (with_buffers
              (read_spent
                (open_file (open_buffer world capacity window) (MkModelFile left end metadata)))
              now))
        (last_buffer_set world capacity window empty_window);
    Finds x taken rest ↦
      J
        (λfiles _.
          Equal
            (Prod InputChunk World)
            (chunk_told
              World
              after
              says
              (next_buffer (open_buffers world))
              (MkProd
                (Result ResourceError ReadTold)
                World
                (read_answer
                  (next_buffer (open_buffers world))
                  zero
                  length
                  (Finds ResourceError x taken rest))
                (with_buffers
                  (with_files
                    (read_spent
                      (open_file
                        (open_buffer world capacity window)
                        (MkModelFile left end metadata)))
                    files)
                  (buffers_read
                    (open_buffers
                      (open_file
                        (open_buffer world capacity window)
                        (MkModelFile left end metadata)))
                    (next_buffer (open_buffers world))
                    zero
                    (Finds ResourceError x taken rest)))))
            (chunk_from
              (read_spent world)
              capacity
              left
              end
              metadata
              (Finds ResourceError x taken rest)))
        (J
          (λbuffers _.
            Equal
              (Prod InputChunk World)
              (chunk_told
                World
                after
                says
                (next_buffer (open_buffers world))
                (MkProd
                  (Result ResourceError ReadTold)
                  World
                  (read_answer
                    (next_buffer (open_buffers world))
                    zero
                    length
                    (Finds ResourceError x taken rest))
                  (with_buffers
                    (with_files
                      (read_spent
                        (open_file
                          (open_buffer world capacity window)
                          (MkModelFile left end metadata)))
                      (open_files (open_file world (MkModelFile rest end metadata))))
                    buffers)))
              (chunk_from
                (read_spent world)
                capacity
                left
                end
                metadata
                (Finds ResourceError x taken rest)))
          (cong
            (Result ResourceError Bytes)
            (Prod InputChunk World)
            (frozen
              (buffer_at
                (open_buffers (open_buffer world capacity (MkWindow zero (Cons UInt8 x taken))))
                (next_buffer (open_buffers world)))
              (next_buffer (open_buffers world))
              zero
              (told_length (list_length UInt8 (Cons UInt8 x taken)) zero)
              (next_buffer (open_buffers world)))
            (Ok ResourceError Bytes (list_to_bytes (Cons UInt8 x taken)))
            (λgot.
              MkProd
                InputChunk
                World
                (frozen_chunk got)
                (open_file
                  (open_buffer (read_spent world) capacity (MkWindow zero (Cons UInt8 x taken)))
                  (MkModelFile rest end metadata)))
            (last_read_frozen world capacity zero (Cons UInt8 x taken)))
          (sym
            (List OpenBuffer)
            (set_buffer
              (open_buffers (open_buffer world capacity window))
              (next_buffer (open_buffers world))
              (MkWindow zero (Cons UInt8 x taken)))
            (open_buffers (open_buffer world capacity (MkWindow zero (Cons UInt8 x taken))))
            (last_buffer_set world capacity window (MkWindow zero (Cons UInt8 x taken)))))
        (sym
          (List OpenFile)
          (file_moved
            (open_files (open_file world (MkModelFile left end metadata)))
            (next_file (open_files world))
            rest
            (file_at
              (open_files (open_file world (MkModelFile left end metadata)))
              (next_file (open_files world))))
          (open_files (open_file world (MkModelFile rest end metadata)))
          (last_file_moved world left end metadata rest))
  }
```

### Short reads and short writes

A read gives a first piece of what is left, and leaves the rest (`reads_piece`). A
write that says `Ok` has delivered everything (`delivers_all`). Both hold for every
list of chances. If no chance refuses, a read finds octets or the end, and a write
says `Ok` (`reads_well`, `delivers_well`).

```ken
-- What a read finds is a first piece of the octets; it finds the end only when nothing is
-- left and no error stands there.

pub fn ReadsPiece (e : Type) (octets : List UInt8) (end : Option e) (found : Reading e) : Prop =
  match found {
    FindsError _ ↦ Top;
    FindsEnd ↦ And (Equal (List UInt8) octets (Nil UInt8)) (Equal (Option e) end (None e));
    Finds x taken left ↦ Equal (List UInt8) (Cons UInt8 x (list_append UInt8 taken left)) octets
  }

pub theorem reads_piece
      (e : Type) (octets : List UInt8) (end : Option e) (room : Nat) (chances : List (Chance e))
    : ReadsPiece e octets end (reading e octets end room chances) =
  match chances {
    Nil ↦ reads_at_most e octets end room;
    Cons chance _ ↦
      match chance {
        Refuses _ ↦ Proved;
        Moves count ↦ reads_at_most e octets end (min count room)
      }
  }

fn split_whole (split : Split) : List UInt8 =
  match split {
    MkSplit taken left ↦ (list_append UInt8 taken left)
  }

theorem split_keeps
      (count : Nat) (octets : List UInt8)
    : Equal (List UInt8) (split_whole (split_after count octets)) octets =
  match count {
    Zero ↦ Refl;
    Suc fewer ↦
      match octets {
        Nil ↦ Proved;
        Cons x rest ↦ split_keeps_onto x (split_after fewer rest) rest (split_keeps fewer rest)
      }
  }

theorem split_keeps_onto
      (x : UInt8) (split : Split) (rest : List UInt8)
    : Equal (List UInt8) (split_whole split) rest
      → Equal (List UInt8) (split_whole (split_onto x split)) (Cons UInt8 x rest) =
  match split {
    MkSplit taken left ↦
      λkept.
        cong
          (List UInt8)
          (List UInt8)
          (list_append UInt8 taken left)
          rest
          (λmore. Cons UInt8 x more)
          kept
  }

theorem reads_at_most
      (e : Type) (octets : List UInt8) (end : Option e) (more : Nat)
    : ReadsPiece e octets end (reading_at_most e octets end more) =
  match octets {
    Nil ↦
      match end {
        None ↦ (Proved, Proved);
        Some _ ↦ Proved
      };
    Cons x rest ↦ reads_split e x rest end (split_after more rest) (split_keeps more rest)
  }

theorem reads_split
      (e : Type) (x : UInt8) (rest : List UInt8) (end : Option e) (split : Split)
    : Equal (List UInt8) (split_whole split) rest
      → ReadsPiece e (Cons UInt8 x rest) end (reading_split e x split) =
  match split {
    MkSplit taken left ↦
      λkept.
        cong
          (List UInt8)
          (List UInt8)
          (list_append UInt8 taken left)
          rest
          (λmore. Cons UInt8 x more)
          kept
  }

-- No chance refuses. How many octets each transfer takes stays open.

pub fn NeverRefuses (e : Type) (chances : List (Chance e)) : Prop =
  match chances {
    Nil ↦ Top;
    Cons chance rest ↦
      match chance {
        Refuses _ ↦ Bottom;
        Moves _ ↦ NeverRefuses e rest
      }
  }

pub theorem later_never_refuses
      (e : Type) (chances : List (Chance e))
    : NeverRefuses e chances → NeverRefuses e (later (Chance e) chances) =
  match chances {
    Nil ↦ λ_. Proved;
    Cons chance rest ↦
      match chance {
        Refuses _ ↦ λno. absurd no;
        Moves _ ↦ λwell. well
      }
  }

pub fn ReadsWell (e : Type) (found : Reading e) : Prop =
  match found {
    FindsError _ ↦ Bottom;
    FindsEnd ↦ Top;
    Finds _ _ _ ↦ Top
  }

pub theorem reads_well
      (e : Type) (octets : List UInt8) (room : Nat) (chances : List (Chance e))
    : NeverRefuses e chances → ReadsWell e (reading e octets (None e) room chances) =
  match chances {
    Nil ↦ λ_. reads_well_at_most e octets room;
    Cons chance _ ↦
      match chance {
        Refuses _ ↦ λno. absurd no;
        Moves count ↦ λ_. reads_well_at_most e octets (min count room)
      }
  }

theorem reads_well_at_most
      (e : Type) (octets : List UInt8) (more : Nat)
    : ReadsWell e (reading_at_most e octets (None e) more) =
  match octets {
    Nil ↦ Proved;
    Cons x rest ↦ reads_well_split e x (split_after more rest)
  }

theorem reads_well_split
      (e : Type) (x : UInt8) (split : Split)
    : ReadsWell e (reading_split e x split) =
  match split {
    MkSplit _ _ ↦ Proved
  }
```

```ken
-- A write that says `Ok` has delivered all its octets, however short its steps were.

pub fn DeliversAll (octets : List UInt8) (given : Delivery) : Prop =
  match given {
    MkDelivery answer got _ ↦
      match answer {
        Err _ ↦ Top;
        Ok _ ↦ Equal (List UInt8) got octets
      }
  }

pub theorem delivers_all
      (chances : List (Chance IOError)) (octets : List UInt8)
    : DeliversAll octets (delivery chances octets) =
  match chances {
    Nil ↦ Refl;
    Cons chance rest ↦
      match octets {
        Nil ↦ Proved;
        Cons x more ↦
          match chance {
            Refuses _ ↦ Proved;
            Moves count ↦
              delivers_split
                x
                more
                (split_after count more)
                (delivery rest)
                (delivers_all rest)
                (split_keeps count more)
          }
      }
  }

theorem delivers_split
      (x : UInt8)
      (more : List UInt8)
      (split : Split)
      (next : (List UInt8) → Delivery)
      (each : (octets : List UInt8) → DeliversAll octets (next octets))
    : Equal (List UInt8) (split_whole split) more
      → DeliversAll (Cons UInt8 x more) (delivery_split x next split) =
  match split {
    MkSplit taken left ↦
      λkept.
        J
          (λwhole _. DeliversAll (Cons UInt8 x whole) (delivery_onto x taken (next left)))
          (delivers_onto x taken left (next left) (each left))
          kept
  }

theorem delivers_onto
      (x : UInt8) (taken : List UInt8) (left : List UInt8) (given : Delivery)
    : DeliversAll left given
      → DeliversAll
        (Cons UInt8 x (list_append UInt8 taken left))
        (delivery_onto x taken given) =
  match given {
    MkDelivery answer got _ ↦
      match answer {
        Err _ ↦ λ_. Proved;
        Ok _ ↦
          λsame.
            cong
              (List UInt8)
              (List UInt8)
              got
              left
              (λend. Cons UInt8 x (list_append UInt8 taken end))
              same
      }
  }

-- If no chance refuses, the write says `Ok`, and none refuses later.

pub fn DeliversWell (given : Delivery) : Prop =
  match given {
    MkDelivery answer _ chances ↦
      match answer {
        Err _ ↦ Bottom;
        Ok _ ↦ NeverRefuses IOError chances
      }
  }

pub theorem delivers_well
      (chances : List (Chance IOError)) (octets : List UInt8)
    : NeverRefuses IOError chances → DeliversWell (delivery chances octets) =
  match chances {
    Nil ↦ λ_. Proved;
    Cons chance rest ↦
      match octets {
        Nil ↦ λwell. well;
        Cons x more ↦
          match chance {
            Refuses _ ↦ λno. absurd no;
            Moves count ↦
              λwell.
                delivers_well_split
                  x
                  (split_after count more)
                  (delivery rest)
                  (λleft. delivers_well rest left well)
          }
      }
  }

theorem delivers_well_split
      (x : UInt8)
      (split : Split)
      (next : (List UInt8) → Delivery)
      (each : (octets : List UInt8) → DeliversWell (next octets))
    : DeliversWell (delivery_split x next split) =
  match split {
    MkSplit taken left ↦ delivers_well_onto x taken (next left) (each left)
  }

theorem delivers_well_onto
      (x : UInt8) (taken : List UInt8) (given : Delivery)
    : DeliversWell given → DeliversWell (delivery_onto x taken given) =
  match given {
    MkDelivery answer _ _ ↦
      match answer {
        Err _ ↦ λno. absurd no;
        Ok _ ↦ λwell. well
      }
  }
```

### Worlds in which nothing is refused

```ken
pub fn AllGranted (chances : List (Option ResourceError)) : Prop =
  match chances {
    Nil ↦ Top;
    Cons chance rest ↦
      match chance {
        Some _ ↦ Bottom;
        None ↦ AllGranted rest
      }
  }

pub theorem first_granted
      (chances : List (Option ResourceError))
    : AllGranted chances
      → Equal (Option ResourceError) (first_chance ResourceError chances) (None ResourceError) =
  match chances {
    Nil ↦ λ_. Proved;
    Cons chance rest ↦
      match chance {
        Some _ ↦ λno. absurd no;
        None ↦ λ_. Proved
      }
  }

pub theorem later_granted
      (chances : List (Option ResourceError))
    : AllGranted chances → AllGranted (later (Option ResourceError) chances) =
  match chances {
    Nil ↦ λ_. Proved;
    Cons chance rest ↦
      match chance {
        Some _ ↦ λno. absurd no;
        None ↦ λwell. well
      }
  }
```

### Loops that end within their bound

```ken
-- There are fewer octets than turns.

pub fn Within (octets : List UInt8) (turns : Nat) : Prop =
  match turns {
    Zero ↦ Bottom;
    Suc fewer ↦
      match octets {
        Nil ↦ Top;
        Cons _ rest ↦ Within rest fewer
      }
  }

pub theorem within_bound
      (octets : List UInt8) (turns : Nat)
    : Equal Bool (lt_nat (list_length UInt8 octets) turns) True → Within octets turns =
  match turns {
    Zero ↦ λno. absurd no;
    Suc fewer ↦
      match octets {
        Nil ↦ λ_. Proved;
        Cons _ rest ↦ within_bound rest fewer
      }
  }

theorem within_more
      (octets : List UInt8) (turns : Nat)
    : Within octets turns → Within octets (Suc turns) =
  match turns {
    Zero ↦ λno. absurd no;
    Suc fewer ↦
      match octets {
        Nil ↦ λ_. Proved;
        Cons _ rest ↦ within_more rest fewer
      }
  }

theorem within_part
      (taken : List UInt8) (rest : List UInt8) (turns : Nat)
    : Within (list_append UInt8 taken rest) turns → Within rest turns =
  match taken {
    Nil ↦ λheld. held;
    Cons _ more ↦
      match turns {
        Zero ↦ λno. absurd no;
        Suc fewer ↦ λheld. within_more rest fewer (within_part more rest fewer held)
      }
  }

-- A turn that reads leaves fewer octets.

pub theorem read_leaves_within
      (octets : List UInt8)
      (turns : Nat)
      (x : UInt8)
      (taken : List UInt8)
      (left : List UInt8)
      (piece : Equal (List UInt8) (Cons UInt8 x (list_append UInt8 taken left)) octets)
      (held : Within octets (Suc turns))
    : Within left turns =
  within_part
    taken
    left
    turns
    (J
      (λall _. Within all (Suc turns))
      held
      (sym (List UInt8) (Cons UInt8 x (list_append UInt8 taken left)) octets piece))
```

### What a bracket answers

```ken
-- The answer of a bracket, from the end of its body and the answer to its release. The
-- function itself is private; `settled` computes it.

pub fn bracket_answer
      (o : Type)
      (e : Type)
      (r : Type)
      (body : ResourceBodyResult e r)
      (said : Result ResourceError Unit)
    : Result o (ResourceBracketResult e r) =
  run_result
    (Result o (ResourceBracketResult e r))
    (Result ResourceError Unit)
    (settled
      o
      e
      r
      (Result ResourceError Unit)
      release_says
      release_stays
      ResourceKind.Buffer
      Zero
      (MkProd (ResourceBodyResult e r) (Result ResourceError Unit) body said))

fn release_says (said : Result ResourceError Unit) (q : HostRequest) : HostReply q =
  match q {
    AskOpen _ _ _ ↦ Ok FileError Nat Zero;
    AskBuffer _ ↦ Ok ResourceError Nat Zero;
    AskReadNext _ _ _ _ ↦ Ok ResourceError ReadTold ReadToldEof;
    AskFreeze _ _ _ _ ↦ Err ResourceError Bytes ResourceError.Closed;
    AskMetadata _ ↦ Err ResourceError FileMetadata ResourceError.Closed;
    AskClose _ _ ↦ said;
    AskConsole op ↦ no_console op;
    AskOther ↦ MkUnit
  }

fn no_console (op : ConsoleOp) : console_resp op =
  match op {
    ConsoleOp.Read _ _ ↦ Ok IOError ReadResult ReadResult.Eof;
    ConsoleOp.Write _ _ ↦ Ok IOError Unit MkUnit;
    ConsoleOp.Flush _ ↦ Ok IOError Unit MkUnit;
    ConsoleOp.IsTerminal _ ↦ False
  }

fn release_stays
      (said : Result ResourceError Unit) (_ : HostRequest)
    : Result ResourceError Unit =
  said

-- The release of a bracket, when the answer of the model is known.

pub fn settled_by
      (o : Type)
      (e : Type)
      (r : Type)
      (w : Type)
      (body : ResourceBodyResult e r)
      (released_as : Prod (Result ResourceError Unit) w)
    : Prod (Result o (ResourceBracketResult e r)) w =
  match released_as {
    MkProd said world ↦
      MkProd (Result o (ResourceBracketResult e r)) w (bracket_answer o e r body said) world
  }

pub theorem settles_by
      (o : Type)
      (e : Type)
      (r : Type)
      (w : Type)
      (after : w → HostRequest → w)
      (says : w → (q : HostRequest) → HostReply q)
      (kind : ResourceKind)
      (n : Nat)
      (body : ResourceBodyResult e r)
      (world : w)
      (released_as : Prod (Result ResourceError Unit) w)
      (known : Equal
        (Prod (Result ResourceError Unit) w)
        (asked w after says world (AskClose kind n))
        released_as)
    : Equal
        (Prod (Result o (ResourceBracketResult e r)) w)
        (settled o e r w says after kind n (MkProd (ResourceBodyResult e r) w body world))
        (settled_by o e r w body released_as) =
  J
    (λlast _.
      Equal
        (Prod (Result o (ResourceBracketResult e r)) w)
        (settled o e r w says after kind n (MkProd (ResourceBodyResult e r) w body world))
        (settled_by o e r w body last))
    Refl
    known
```

### Laws of the prelude

The prelude proves these, because their proofs name private operations:

- `run_host_pure`: a result without a request leaves the world as it is.
- `run_host_bind`: the second action runs in the world that the first one left.
  `run_host_next` names that second run.
- `first_answer_agrees`: at the first request of an action the host's answer is
  what the model says, and the rest runs in the world after that request.
  `FirstAnswerAgrees` computes to this statement as soon as the action is known.
- `run_host_with_resource` and `run_host_with_buffer`: what the run of a bracket
  ends in. `ResourceRun` and `BufferRun` ask for a proof in each of two cases.
  If the model refuses the acquisition, the bracket ends with that error. If it
  answers a number, the proof speaks about every handle with this number.
  `settled` is the release: one request for it in the world in which the body
  ended, also after an error of the body.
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
does. That Linux does is for the tests to show. In particular:

- The model has no limit for the size of a buffer. Where the host refuses one, the
  world has to say so.
- Files do not change while they are open, and standard output is none of them.
  A program that reads the file to which its output goes is outside the model.
- A stream that is closed or not open for writing takes every write with `Ok` and
  drops it, as the host does. So a theorem about output needs the premise that the
  stream is open.
- A read through a closed handle empties the buffer in the model. The host refuses it
  before it touches the buffer, so a span that was read earlier can still be frozen.
- A file that was opened only for its metadata cannot be read: the host answers
  `RightNotHeld`. The model reads whatever `names_of` gives for that mode, so the
  world has to say so.
- The host's console read takes at most 65,536 octets. In the model a read that no
  chance shortens takes all that was asked for. So a theorem about a larger console
  read has to allow a shorter answer.
- No file of the model changes or comes into being. An opening with
  `ResourceWriteCreate` can create or empty a file, so it sets `other_visited`,
  with every `CreatePolicy` and whatever the host answers (`opening_shows`).
  An opening with `ResourceRead`, `ResourceMetadata` or `ResourceWriteExisting`
  changes no file and leaves `other_visited` as it was.
- Other operations change nothing in the model except `other_visited`. That
  includes each operation that writes to a file. A theorem that uses the model
  shows that `other_visited` stays as it was.

**Why chances and not a size.** A fixed size of each read would prove too little: a
pipe gives what it has. A list ranges over every sequence of sizes and errors, and
it stays plain data, over which a proof can go by induction.

**Why a freeze compares.** A freeze of exactly what was read gives those octets by
computation. A freeze of another range is cut with `bytes_slice`. That is the right
answer, but the kernel computes no operation on `Bytes`, so a proof learns nothing
from it.

## References

[The contract of the host model](../../../../spec/50-stdlib/99-host-model.md),
[buffers and transfers](../../../../spec/30-surface/38-ffi-io.md), and
[interaction trees](../../../../spec/30-surface/36-effects.md).

## Trust & derivation

The names of the first section are checked prelude definitions and theorems with
their original identities. Everything else is defined and proved here. The module
adds no postulate, primitive or trusted-base entry of its own. It uses
`int_eq_complete`, the kernel's certificate that equal integers compare as equal.
The octets of a file are `List UInt8`, so a client that compares them with the
`Bytes` of a chunk uses `list_bytes_roundtrip`.
