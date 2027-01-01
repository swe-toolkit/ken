# `echo`: write the arguments

`echo [-neE]... [STRING]...` writes each STRING to standard output, with a
space between them and a newline after the last, as GNU `echo` 9.7 does with
`LC_ALL=C`. `-n` leaves out the newline, and `-e` replaces backslash escapes
by the octets they stand for:

```sh
ken run examples/echo/echo.ken.md -- [-neE]... [STRING]...
```

`echo` refuses no argument. One that is not an option is text, whatever it
looks like, so `echo -nx a` writes `-nx a`.

## Contents

1. [The entry point](#the-entry-point)
2. [Options](#options)
3. [Output](#output)
4. [Writing](#writing)
5. [Exit codes](#exit-codes)
6. [Divergences from GNU](#divergences-from-gnu)
7. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS ReadOnly`, as the other
coreutils examples do, and never uses the filesystem. `RootExecution
Allow` lets root run it. It runs in the interpreter and as a native
program.

```ken
program capabilities FS ReadOnly, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.ErrorText (io_error_text)

import Data.Binary.BytesJoin (bytes_join)

import Data.Text.BackslashEscape
  (EchoEscapes,
    EscapeResult,
    Exhausted,
    Malformed,
    MkEscapeResult,
    Stopped,
    decode_backslash_escapes)

proc main
      (input : ProcessInput) (_caps : ProgramCaps ReadOnly)
    : HostIO ReadOnly ExitCode
    visits [Console] =
  match input {
    MkProcessInput argv _ _ ↦ emit (output (MkSettings True False) argv)
  }
```

## Options

An argument is an option only if it is `-` followed by one or more of the
letters `n`, `e` and `E`, and nothing else. The first argument that is not an
option ends them, and it and everything after it are written. So `-`, `--`
and `--help` are text, and so is the `-n` in `echo a -n`.

`-E` turns escapes off again. The last of `-e` and `-E` wins, in one argument
or across several.

```ken
-- Whether to end with a newline, and whether to decode escapes.
data Settings = MkSettings Bool Bool

fn output (settings : Settings) (argv : List Bytes) : Bytes =
  match argv {
    Nil ↦ bytes_join (pieces settings (t "") argv);
    Cons first rest ↦
      match as_option settings first {
        Some changed ↦ output changed rest;
        None ↦ bytes_join (pieces settings (t "") argv)
      }
  }

-- The settings after an option, or None if the argument is text. Only an
-- argument that starts with a dash is split into octets.
fn as_option (settings : Settings) (argument : Bytes) : Option Settings =
  match bytes_at argument (0 : Int) {
    None ↦ None Settings;
    Some first ↦
      match is_byte (45 : Int) first {
        False ↦ None Settings;
        True ↦
          match bytes_to_list argument {
            Nil ↦ None Settings;
            Cons _ letters ↦
              match letters {
                Nil ↦ None Settings;
                Cons _ _ ↦ with_letters settings letters
              }
          }
      }
  }

fn with_letters (settings : Settings) (letters : List UInt8) : Option Settings =
  match letters {
    Nil ↦ Some Settings settings;
    Cons letter more ↦
      match settings {
        MkSettings newline escapes ↦
          match is_byte (110 : Int) letter {
            True ↦ with_letters (MkSettings False escapes) more;
            False ↦
              match is_byte (101 : Int) letter {
                True ↦ with_letters (MkSettings newline True) more;
                False ↦
                  match is_byte (69 : Int) letter {
                    True ↦ with_letters (MkSettings newline False) more;
                    False ↦ None Settings
                  }
              }
          }
      }
  }

fn is_byte (code : Int) (octet : UInt8) : Bool = eq_int (uint8_to_int octet) code
```

## Output

`pieces` lists what is written, in order. It puts `separator` before each
STRING: nothing before the first, and a space before the others. After the
last comes the newline, unless `-n` was given.

With `-e`, `decode_backslash_escapes EchoEscapes` from
`Data.Text.BackslashEscape` decodes each STRING. An escape cannot run from
one STRING into the next. `Stopped` means that the STRING held `\c`: what was
decoded before it is the end of the output, with no later STRING and no
newline. The `echo` dialect copies an escape it does not know and never
returns `Malformed`, so that arm only makes the match complete.

STRINGs are octets and need not be UTF-8.

```ken
fn pieces (settings : Settings) (separator : Bytes) (operands : List Bytes) : List Bytes =
  match settings {
    MkSettings newline escapes ↦
      match operands {
        Nil ↦
          match newline {
            True ↦ Cons Bytes (t "\n") (Nil Bytes);
            False ↦ Nil Bytes
          };
        Cons operand rest ↦
          match written_form escapes operand {
            MkEscapeResult octets end ↦
              Cons Bytes separator
              (Cons Bytes octets
              (match end {
                Stopped ↦ Nil Bytes;
                Exhausted ↦ pieces settings (t " ") rest;
                Malformed _ ↦ pieces settings (t " ") rest
              }))
          }
      }
  }

fn written_form (escapes : Bool) (operand : Bytes) : EscapeResult =
  match escapes {
    True ↦ decode_backslash_escapes EchoEscapes operand;
    False ↦ MkEscapeResult operand Exhausted
  }

fn t (text : String) : Bytes = bytes_encode text
```

## Writing

The whole output goes to one write. The reason in the message is
`io_error_text` from `Capability.System.ErrorText`. A message that cannot be
written is dropped.

```ken
proc emit (text : Bytes) : HostIO ReadOnly ExitCode visits [Console] =
  host_bind
    ReadOnly
    (Result IOError Unit)
    ExitCode
    (host_console ReadOnly (Result IOError Unit) (write ConsoleStream.Stdout text))
    (λwritten.
      match written {
        Err cause ↦ write_failed cause;
        Ok _ ↦ host_pure ReadOnly ExitCode ExitCode.Success
      })

proc write_failed (cause : IOError) : HostIO ReadOnly ExitCode visits [Console] =
  host_bind
    ReadOnly
    (Result IOError Unit)
    ExitCode
    (host_console
      ReadOnly
      (Result IOError Unit)
      (write
        ConsoleStream.Stderr
        (bytes_concat (t "echo: write error: ") (bytes_concat (io_error_text cause) (t "\n")))))
    (λ_. host_pure ReadOnly ExitCode (ExitCode.Failure 1))
```

## Exit codes

- **0:** Everything was written, or there was nothing to write.
- **1:** Standard output could not be written, and stderr says why.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`:

- **`--help` and `--version`** as the only argument are text like any other.
  GNU prints its help or its version there. With a second argument they are
  text for GNU too.
- **`POSIXLY_CORRECT`** is not read. When it is set, GNU decodes escapes
  without `-e` and takes most option arguments as text.
- **A reader that goes away.** GNU dies of SIGPIPE. Ken ignores that signal,
  so the tool prints `echo: write error: Broken pipe` and exits 1.
- **A closed standard output** takes every write, and the exit is 0. GNU
  prints `echo: write error: Bad file descriptor` and exits 1.
- **Many arguments in the native program.** Built with the resource profile of
  this tool's test, the program wrote 20,158 STRINGs, and 10,485 with `-e`. With
  one more it runs out of memory, names the limit on standard error and ends by
  SIGABRT. From about 22,600
  STRINGs without `-e` it overflows the 8 MiB stack that this profile states and
  dies of SIGSEGV.
- **Memory of the native program.** The resource profile given to
  `ken native-build` fixes it for the whole run. When it runs out, the
  program names the limit on standard error and ends by SIGABRT. The profile in
  this tool's test has room to decode about 32,000 octets. The interpreter has
  neither limit.

## Authoring findings

- **The checking dominates.** A run took about 12 s of processor time in the
  debug build, nearly all of it before `main` starts. `-e` added about 0.4 ms
  for each octet decoded.
