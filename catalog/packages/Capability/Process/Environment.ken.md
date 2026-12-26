# Capability.Process.Environment

`Capability.Process.Environment` is the pure, byte-preserving view of the environment
field in the landed `ProcessInput` ABI. Keys and values remain `Bytes`; decoding
is an explicit choice made by a caller. `environment_value` says what a name
stands for in a list of entries.

## 1. Raw process environment

The environment is captured once by the runner and stored as an ordered list of
raw key/value pairs. Projection and replacement preserve argv and the working
directory unchanged.

An entry of the process's environment is split at its first `=`, also when that
is its first octet: `=x=y` is the empty key with the value `x=y`. An entry
without `=` gives no pair. So a key never holds `=`, and a program that prints
key, `=` and value prints every entry that has an `=` as it was given. The rule
is the runner's, the same under `ken run` and in a native program; each of the
two also keeps back the one name that it uses itself.

```ken
fn process_environment (input : ProcessInput) : List (Prod Bytes Bytes) =
  match input {
    MkProcessInput arguments environment working_directory ↦ environment
  }

fn replace_process_environment
      (environment : List (Prod Bytes Bytes)) (input : ProcessInput)
    : ProcessInput =
  match input {
    MkProcessInput arguments previous working_directory ↦
      MkProcessInput arguments environment working_directory
  }

proof round_trip for process_environment
      (environment : List (Prod Bytes Bytes)) (input : ProcessInput)
    : Equal
        (List (Prod Bytes Bytes))
        (process_environment (replace_process_environment environment input))
        environment =
  match input {
    MkProcessInput arguments previous working_directory ↦ Refl
  }

export process_environment
```

## 2. The value of a name

`environment_value name environment` is the value of the first entry whose key is
`name`, octet for octet, or `None` if there is no such entry. The entries are a
list, so a name may stand in it more than once, as it may in the environment that
a process gets. The first entry counts then, as for the C library's `getenv`. A
name with an empty value is there: the answer is `Some` of no octets. A program
that needs every entry of a name, as `printenv` does, does not use this function.

```ken
import Core.Classes.LawfulClasses (IsTrue, bytes_deceq_eq)

import Core.Logic.Transport (cong)

pub fn environment_value (name : Bytes) (environment : List (Prod Bytes Bytes)) : Option Bytes =
  match environment {
    Nil ↦ None Bytes;
    Cons entry rest ↦
      match entry {
        MkProd key value ↦
          match bytes_deceq_eq key name {
            True ↦ Some Bytes value;
            False ↦ environment_value name rest
          }
      }
  }
```

Three laws say all of it. No entries give nothing. A first entry with the name
gives its value, whatever follows. A first entry with another name gives the
answer of the rest.

```ken
pub proof no_entries for environment_value
      (name : Bytes)
    : Equal (Option Bytes) (environment_value name (Nil (Prod Bytes Bytes))) (None Bytes) =
  Proved

pub proof first_has_name for environment_value
      (name : Bytes) (value : Bytes) (rest : List (Prod Bytes Bytes))
    : Equal
        (Option Bytes)
        (environment_value name (Cons (Prod Bytes Bytes) (MkProd Bytes Bytes name value) rest))
        (Some Bytes value) =
  cong
    Bool
    (Option Bytes)
    (bytes_deceq_eq name name)
    True
    (λsame. first_or_rest same value (environment_value name rest))
    ((proof complete for bytes_deceq_eq) name name Refl)

pub proof first_has_another_name for environment_value
      (name : Bytes)
      (key : Bytes)
      (value : Bytes)
      (rest : List (Prod Bytes Bytes))
      (differs : Equal Bytes key name → Bottom)
    : Equal
        (Option Bytes)
        (environment_value name (Cons (Prod Bytes Bytes) (MkProd Bytes Bytes key value) rest))
        (environment_value name rest) =
  rest_when_different
    (bytes_deceq_eq key name)
    value
    (environment_value name rest)
    (λsame. differs ((proof sound for bytes_deceq_eq) key name same))

fn first_or_rest (same : Bool) (value : Bytes) (later : Option Bytes) : Option Bytes =
  match same {
    True ↦ Some Bytes value;
    False ↦ later
  }

theorem rest_when_different
      (same : Bool) (value : Bytes) (later : Option Bytes)
    : (IsTrue same → Bottom) → Equal (Option Bytes) (first_or_rest same value later) later =
  match same {
    True ↦ λdiffers. absurd (differs Proved);
    False ↦ λdiffers. Refl
  }
```

## 3. Trust & derivation

All declarations are transparent checked terms over landed `ProcessInput`,
`List`, `Prod`, and `Bytes`, and over the byte equality of
`Core.Classes.LawfulClasses` with its two laws. The package declares no
primitive, postulate, opaque constant, or `Axiom`; its `trusted_base()` delta is
zero.
