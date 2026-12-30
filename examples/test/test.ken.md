# `test`: answer a question about files, text or numbers

`test EXPRESSION` prints nothing and answers with its exit code, as GNU `test`
9.7 does with `LC_ALL=C`: 0 for yes, 1 for no, and 2 with a message on stderr if
the question makes no sense.

```sh
ken run examples/test/test.ken.md -- EXPRESSION
```

**It never exits 1 for a question that it could not ask.** A script reads 1 as
"no". So where the host does not say, the tool exits 2 with a message.

| question | yes if |
|---|---|
| `TEXT`, `-n TEXT` | the text is not empty |
| `-z TEXT` | the text is empty |
| `A = B`, `A == B`, `A != B`, `A < B`, `A > B` | the texts compare so, octet by octet |
| `A -eq B`, `-ne`, `-lt`, `-le`, `-gt`, `-ge` | the numbers compare so |
| `-e FILE` | the file is there |
| `-f`, `-d`, `-p`, `-S`, `-b`, `-c` | it is a regular file, a directory, a FIFO, a socket, a block device, a character device |
| `-h`, `-L` | it is a symbolic link |
| `-s FILE` | it is not empty |
| `-u`, `-g`, `-k` | its set-user-ID, set-group-ID or sticky bit is set |
| `-N FILE` | it was changed after it was last read |
| `A -nt B`, `A -ot B` | A was changed later, earlier; a file that is not there is older than any other |
| `A -ef B` | both names lead to one file |
| `-t N` | file descriptor N is a terminal |
| `! E`, `E1 -a E2`, `E1 -o E2`, `( E )` | not, and, or, and grouping |

Numbers may have any size, and `-l TEXT` in the place of a number is the length
of the text. Every file check but `-h` and `-L` follows symbolic links.

## Contents

1. [The entry point](#the-entry-point)
2. [Counting the arguments](#counting-the-arguments)
3. [Expressions](#expressions)
4. [Values that wait](#values-that-wait)
5. [Questions](#questions)
6. [Relations](#relations)
7. [Numbers](#numbers)
8. [Asking the host](#asking-the-host)
9. [File answers](#file-answers)
10. [Messages](#messages)
11. [The exit code](#the-exit-code)
12. [Divergences from GNU](#divergences-from-gnu)
13. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS APartial FollowWithinScope`. It
opens a file only to describe it, which needs no permission to read it, and it
follows a symbolic link that stays below the working directory. `RootExecution
Allow` lets root run it.

The arguments are read once, from left to right, and each question is asked as
soon as it is read. So the first problem from the left is the one that is
reported, whether it is a number, a file or the grammar. As in GNU, both sides
of `-a` and `-o` are always asked: `test a -o x -eq 1` exits 2.

```ken
program capabilities FS APartial FollowWithinScope, RootExecution Allow

import Capability.Console.Text (is_terminal, write)

import Capability.Filesystem.Authority (file_metadata)

import Capability.Parsing.Numeric (numeric_argument_origin, parse_int)

import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)

import Capability.System.ErrorText (io_error_text, resource_io_error)

import Capability.System.Resource
  (ResourceBodyErr,
    ResourceBodyResult,
    ResourceBracketBodyAndReleaseError,
    ResourceBracketBodyError,
    ResourceBracketOk,
    ResourceBracketReleaseError,
    ResourceBracketResult,
    resourceMetadata,
    withResource)

import Core.Classes.LawfulClasses
  (bool_and, bool_not, bool_or, bytes_deceq_eq, bytes_ord_leq, uint8_deceq_eq)

import Core.Logic.Transport (cong)

import Data.Filesystem.Metadata
  (metadata_accessed,
    metadata_device_major,
    metadata_device_minor,
    metadata_inode,
    metadata_kind,
    metadata_mode,
    metadata_modified,
    metadata_size)

import Data.Text.Lines (is_ascii_space)

import Data.Text.OperandQuote (quote_operand_bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv _ _ ↦
          host_bind APartial Verdict ExitCode (evaluate cap argv) (λverdict. finish verdict)
      }
  }

data Verdict = Affirmed | Denied | Problem Bytes

proc finish (verdict : Verdict) : HostIO APartial ExitCode visits [Console] =
  match verdict {
    Affirmed ↦ host_pure APartial ExitCode (exit_code verdict);
    Denied ↦ host_pure APartial ExitCode (exit_code verdict);
    Problem text ↦
      host_bind
        APartial
        (Result IOError Unit)
        ExitCode
        (host_console
          APartial
          (Result IOError Unit)
          (write ConsoleStream.Stderr (around b"test: " text b"\n")))
        (λ_. host_pure APartial ExitCode (exit_code verdict))
  }

proc evaluate
      (cap : Cap APartial) (arguments : List Bytes)
    : HostIO APartial Verdict
    visits [FS, Console] =
  match arguments {
    Nil ↦ host_pure APartial Verdict Denied;
    Cons first more ↦ region cap (last_of first more) (Nil Frame) (how_many arguments) arguments
  }

fn last_of (first : Bytes) (more : List Bytes) : Bytes =
  match more {
    Nil ↦ first;
    Cons next rest ↦ last_of next rest
  }
```

## Counting the arguments

What the arguments mean depends first on how many there are. This is why
`test -f` is true: one argument is a text. `region` reads all the arguments, or
those inside a pair of parentheses, by their number:

- **One** is a text.
- **Two** are `!` and a text, or a flag and its operand.
- **Three** are a relation if the middle one names one; else `!` and two
  arguments; else a text in parentheses; else an expression if the middle one is
  `-a` or `-o`.
- **Four** are `!` and three arguments, or two in parentheses, or else an
  expression.
- **More** are an expression.

Inside parentheses, the arguments up to the next `)` count, and at least one. So
`( a -a ( b ) )` counts four and is an expression, which goes on past that `)`.
But `( ( a ) -o b )` counts two, `(` and `a`, and is refused, as in GNU.

A message about a missing argument names the last one on the command line.

`region` counts the list that it then takes apart. So the arms for a list that
is too short are never reached; they refuse.

```ken
proc region
      (cap : Cap APartial)
      (last : Bytes)
      (stack : List Frame)
      (count : Int)
      (arguments : List Bytes)
    : HostIO APartial Verdict
    visits [FS, Console] =
  match count {
    1 ↦
      match arguments {
        Nil ↦ stop (missing_argument last);
        Cons x rest ↦ close cap last stack rest (is_text x)
      };
    2 ↦
      match arguments {
        Nil ↦ stop (missing_argument last);
        Cons x more ↦
          match more {
            Nil ↦ stop (missing_argument last);
            Cons y rest ↦ decide cap last Alone stack rest (pair_of last x y)
          }
      };
    3 ↦ region_of_three cap last stack arguments;
    4 ↦ region_of_four cap last stack arguments;
    _ ↦ term cap last stack arguments
  }

proc region_of_three
      (cap : Cap APartial) (last : Bytes) (stack : List Frame) (arguments : List Bytes)
    : HostIO APartial Verdict
    visits [FS, Console] =
  match arguments {
    Nil ↦ stop (missing_argument last);
    Cons x more ↦
      match more {
        Nil ↦ stop (missing_argument last);
        Cons y others ↦
          match others {
            Nil ↦ stop (missing_argument last);
            Cons z rest ↦
              match relation_named y {
                Some relation ↦ compare cap last Alone stack False x y relation z rest;
                None ↦
                  match x {
                    b"!" ↦
                      decide cap last Alone (Cons Frame Whole stack) rest (pair_of last y z);
                    _ ↦
                      match bool_and (bytes_deceq_eq x b"(") (bytes_deceq_eq z b")") {
                        True ↦ close cap last stack rest (is_text y);
                        False ↦
                          match y {
                            b"-a" ↦ term cap last stack arguments;
                            b"-o" ↦ term cap last stack arguments;
                            _ ↦
                              stop
                                (bytes_concat
                                  (quote_operand_bytes y)
                                  b": binary operator expected")
                          }
                      }
                  }
              }
          }
      }
  }

proc region_of_four
      (cap : Cap APartial) (last : Bytes) (stack : List Frame) (arguments : List Bytes)
    : HostIO APartial Verdict
    visits [FS, Console] =
  match arguments {
    Nil ↦ stop (missing_argument last);
    Cons x more ↦
      match x {
        b"!" ↦ region_of_three cap last (Cons Frame Whole stack) more;
        b"(" ↦
          match more {
            Nil ↦ term cap last stack arguments;
            Cons y after_y ↦
              match after_y {
                Nil ↦ term cap last stack arguments;
                Cons z after_z ↦
                  match after_z {
                    Nil ↦ term cap last stack arguments;
                    Cons closing rest ↦
                      match closing {
                        b")" ↦ decide cap last Alone stack rest (pair_of last y z);
                        _ ↦ term cap last stack arguments
                      }
                  }
              }
          };
        _ ↦ term cap last stack arguments
      }
  }

fn pair_of (last : Bytes) (x : Bytes) (y : Bytes) : Judged =
  match x {
    b"!" ↦ Settled (bool_not (is_text y));
    _ ↦
      match is_flag x {
        False ↦ Refused (missing_argument last);
        True ↦
          match flag_named x {
            None ↦ Refused (unary_expected x);
            Some flag ↦ question flag x y
          }
      }
  }

fn how_many (arguments : List Bytes) : Int =
  match arguments {
    Nil ↦ 0;
    Cons _ more ↦ add_int 1 (how_many more)
  }

-- How many arguments the parentheses hold. The first one counts in any case.
fn held (arguments : List Bytes) : Int =
  match arguments {
    Nil ↦ 0;
    Cons _ more ↦ add_int 1 (before_closing more)
  }

fn before_closing (arguments : List Bytes) : Int =
  match arguments {
    Nil ↦ 0;
    Cons x more ↦
      match x {
        b")" ↦ 0;
        _ ↦ add_int 1 (before_closing more)
      }
  }
```

## Expressions

In an expression, `!` binds tightest, then the questions, then `-a`, then `-o`.
A term looks ahead: with a relation in second place it is a comparison, even if
it starts with a flag, so `-f = -f` compares two texts. `-l` before either side
of a comparison takes the length.

```ken
proc term
      (cap : Cap APartial) (last : Bytes) (stack : List Frame) (arguments : List Bytes)
    : HostIO APartial Verdict
    visits [FS, Console] =
  match arguments {
    Nil ↦ stop (missing_argument last);
    Cons x more ↦
      match x {
        b"!" ↦ term cap last (Cons Frame Flipped stack) more;
        b"(" ↦ region cap last (Cons Frame Opened stack) (held more) more;
        _ ↦
          match more {
            Nil ↦ single cap last stack x more;
            Cons y others ↦
              match others {
                Nil ↦ single cap last stack x more;
                Cons z rest ↦
                  match length_relation x z rest {
                    Some relation ↦
                      match rest {
                        Nil ↦ stop (missing_argument last);
                        Cons b later ↦ compare cap last Within stack True y z relation b later
                      };
                    None ↦
                      match relation_named y {
                        Some relation ↦ compare cap last Within stack False x y relation z rest;
                        None ↦ single cap last stack x more
                      }
                  }
              }
          }
      }
  }

fn length_relation (x : Bytes) (z : Bytes) (rest : List Bytes) : Option Relation =
  match x {
    b"-l" ↦
      match rest {
        Nil ↦ None Relation;
        Cons _ _ ↦ relation_named z
      };
    _ ↦ None Relation
  }

proc single
      (cap : Cap APartial) (last : Bytes) (stack : List Frame) (x : Bytes) (more : List Bytes)
    : HostIO APartial Verdict
    visits [FS, Console] =
  match is_flag x {
    False ↦ after cap last stack more (is_text x);
    True ↦
      match flag_named x {
        None ↦ stop (unary_expected x);
        Some flag ↦
          match more {
            Nil ↦ stop (missing_argument last);
            Cons operand rest ↦ decide cap last Within stack rest (question flag x operand)
          }
      }
  }

proc compare
      (cap : Cap APartial)
      (last : Bytes)
      (place : Place)
      (stack : List Frame)
      (left_length : Bool)
      (a : Bytes)
      (name : Bytes)
      (relation : Relation)
      (b : Bytes)
      (rest : List Bytes)
    : HostIO APartial Verdict
    visits [FS, Console] =
  match rest {
    Nil ↦ decide cap last place stack rest (related left_length False a name relation b);
    Cons c later ↦
      match b {
        b"-l" ↦ decide cap last place stack later (related left_length True a name relation c);
        _ ↦ decide cap last place stack rest (related left_length False a name relation b)
      }
  }

data Place = Within | Alone

proc decide
      (cap : Cap APartial)
      (last : Bytes)
      (place : Place)
      (stack : List Frame)
      (rest : List Bytes)
      (judged : Judged)
    : HostIO APartial Verdict
    visits [FS, Console] =
  match judged {
    Settled value ↦ go_on cap last place stack rest value;
    Refused text ↦ stop text;
    Asked asked ↦
      host_bind
        APartial
        (Result Bytes Bool)
        Verdict
        (ask cap asked)
        (λanswer.
          match answer {
            Err text ↦ stop text;
            Ok value ↦ go_on cap last place stack rest value
          })
  }

proc go_on
      (cap : Cap APartial)
      (last : Bytes)
      (place : Place)
      (stack : List Frame)
      (rest : List Bytes)
      (value : Bool)
    : HostIO APartial Verdict
    visits [FS, Console] =
  match place {
    Within ↦ after cap last stack rest value;
    Alone ↦ close cap last stack rest value
  }
```

## Values that wait

`Frame` is what waits for the value now being read, the last first. `Opened` is
a parenthesis. `Whole` is a `!` that negates all of the three arguments after
it, so `! a -a b` is not (a and b), while a `Flipped` one negates only its term.
`Both` and `Either` hold the left side of `-a` and `-o`.

`after` has the value of a term, which `-a` or `-o` may follow. `close` has the
value of a whole region, which only a `)` or the end may follow. Every call goes
on with fewer arguments, or with as many and a shorter stack, so reading always
ends.

```ken
-- What waits for a value, the last first.
data Frame = Opened | Whole | Flipped | Both Bool | Either Bool

proc after
      (cap : Cap APartial)
      (last : Bytes)
      (stack : List Frame)
      (rest : List Bytes)
      (value : Bool)
    : HostIO APartial Verdict
    visits [FS, Console] =
  match rest {
    Nil ↦ close cap last stack rest value;
    Cons x more ↦
      match x {
        b"-a" ↦ term cap last (waiting Both (applied False stack value)) more;
        b"-o" ↦ term cap last (waiting Either (applied True stack value)) more;
        _ ↦ close cap last stack rest value
      }
  }

data Applied = MkApplied (List Frame) Bool

fn waiting (frame : Bool → Frame) (done : Applied) : List Frame =
  match done {
    MkApplied stack value ↦ Cons Frame (frame value) stack
  }

fn applied (with_either : Bool) (stack : List Frame) (value : Bool) : Applied =
  match stack {
    Nil ↦ MkApplied stack value;
    Cons frame outer ↦
      match frame {
        Opened ↦ MkApplied stack value;
        Whole ↦ MkApplied stack value;
        Flipped ↦ applied with_either outer (bool_not value);
        Both left ↦ applied with_either outer (bool_and left value);
        Either left ↦
          match with_either {
            False ↦ MkApplied stack value;
            True ↦ applied with_either outer (bool_or left value)
          }
      }
  }

proc close
      (cap : Cap APartial)
      (last : Bytes)
      (stack : List Frame)
      (rest : List Bytes)
      (value : Bool)
    : HostIO APartial Verdict
    visits [FS, Console] =
  match stack {
    Nil ↦
      match rest {
        Nil ↦ host_pure APartial Verdict (verdict_of value);
        Cons x _ ↦ stop (bytes_concat b"extra argument " (quote_operand_bytes x))
      };
    Cons frame outer ↦
      match frame {
        Flipped ↦ close cap last outer rest (bool_not value);
        Whole ↦ close cap last outer rest (bool_not value);
        Both left ↦ close cap last outer rest (bool_and left value);
        Either left ↦ close cap last outer rest (bool_or left value);
        Opened ↦
          match rest {
            Nil ↦ stop b"')' expected";
            Cons x more ↦
              match x {
                b")" ↦ after cap last outer more value;
                _ ↦ stop (bytes_concat b"')' expected, found " (quote_operand_bytes x))
              }
          }
      }
  }

fn verdict_of (value : Bool) : Verdict =
  match value {
    True ↦ Affirmed;
    False ↦ Denied
  }

fn stop (text : Bytes) : HostIO APartial Verdict = host_pure APartial Verdict (Problem text)
```

## Questions

A flag is any two octets that start with `-`. One that has no meaning is refused
even where a text would do, so `test ! -q f` exits 2.

The host does not say what the user may read, write or execute, or who the user
is. The mode bits alone do not answer that, so `-r`, `-w`, `-x`, `-O` and `-G`
are refused. The host tells of the first three descriptors whether they are a
terminal. A number that no descriptor can have is a plain no.

```ken
data Judged = Settled Bool | Asked Question | Refused Bytes

data Question = OfFile Check Bytes | OfFiles FileRelation Bytes Bytes | OfTerminal ConsoleStream

data Flag = IsText | IsEmpty | IsTerminal | IsFile Check | NotAnswered

data Check = Exists | HasKind FileKind | IsLink | HasSize | HasBit Int | ChangedSinceRead

fn is_flag (x : Bytes) : Bool =
  match bytes_to_list x {
    Nil ↦ False;
    Cons dash letters ↦
      match letters {
        Nil ↦ False;
        Cons _ more ↦
          match more {
            Nil ↦ eq_int (uint8_to_int dash) 45;
            Cons _ _ ↦ False
          }
      }
  }

fn flag_named (x : Bytes) : Option Flag =
  match x {
    b"-n" ↦ Some Flag IsText;
    b"-z" ↦ Some Flag IsEmpty;
    b"-t" ↦ Some Flag IsTerminal;
    b"-e" ↦ Some Flag (IsFile Exists);
    b"-f" ↦ Some Flag (IsFile (HasKind FileKind.KFile));
    b"-d" ↦ Some Flag (IsFile (HasKind FileKind.KDirectory));
    b"-p" ↦ Some Flag (IsFile (HasKind FileKind.KFifo));
    b"-S" ↦ Some Flag (IsFile (HasKind FileKind.KSocket));
    b"-b" ↦ Some Flag (IsFile (HasKind FileKind.KBlockDevice));
    b"-c" ↦ Some Flag (IsFile (HasKind FileKind.KCharDevice));
    b"-h" ↦ Some Flag (IsFile IsLink);
    b"-L" ↦ Some Flag (IsFile IsLink);
    b"-s" ↦ Some Flag (IsFile HasSize);
    b"-u" ↦ Some Flag (IsFile (HasBit 2048));
    b"-g" ↦ Some Flag (IsFile (HasBit 1024));
    b"-k" ↦ Some Flag (IsFile (HasBit 512));
    b"-N" ↦ Some Flag (IsFile ChangedSinceRead);
    b"-r" ↦ Some Flag NotAnswered;
    b"-w" ↦ Some Flag NotAnswered;
    b"-x" ↦ Some Flag NotAnswered;
    b"-O" ↦ Some Flag NotAnswered;
    b"-G" ↦ Some Flag NotAnswered;
    _ ↦ None Flag
  }

fn question (flag : Flag) (name : Bytes) (operand : Bytes) : Judged =
  match flag {
    IsText ↦ Settled (is_text operand);
    IsEmpty ↦ Settled (bool_not (is_text operand));
    IsFile check ↦ Asked (OfFile check operand);
    NotAnswered ↦ Refused (cannot_check operand (bytes_concat name b" is not supported"));
    IsTerminal ↦
      match number operand {
        Err text ↦ Refused text;
        Ok descriptor ↦
          match descriptor {
            0 ↦ Asked (OfTerminal ConsoleStream.Stdin);
            1 ↦ Asked (OfTerminal ConsoleStream.Stdout);
            2 ↦ Asked (OfTerminal ConsoleStream.Stderr);
            _ ↦
              match bool_and (leq_int 0 descriptor) (leq_int descriptor 2147483647) {
                True ↦ Refused (cannot_check operand (io_error_text IOError.Unsupported));
                False ↦ Settled False
              }
          }
      }
  }
```

## Relations

A comparison of texts uses the order of the C locale. That order is total, so
two questions decide all relations, for texts and for numbers.

`A = -l B` is an oddity of GNU's that this tool keeps: it compares the text `=`
with B, and A plays no part. The other text relations do the same.

```ken
data Relation = Texts Order | Numbers Order | Files FileRelation

data Order = Same | Different | Below | AtMost | AtLeast | Above

data FileRelation = Newer | Older | OneFile

fn relation_named (x : Bytes) : Option Relation =
  match x {
    b"=" ↦ Some Relation (Texts Same);
    b"==" ↦ Some Relation (Texts Same);
    b"!=" ↦ Some Relation (Texts Different);
    b"<" ↦ Some Relation (Texts Below);
    b">" ↦ Some Relation (Texts Above);
    b"-eq" ↦ Some Relation (Numbers Same);
    b"-ne" ↦ Some Relation (Numbers Different);
    b"-lt" ↦ Some Relation (Numbers Below);
    b"-le" ↦ Some Relation (Numbers AtMost);
    b"-gt" ↦ Some Relation (Numbers Above);
    b"-ge" ↦ Some Relation (Numbers AtLeast);
    b"-nt" ↦ Some Relation (Files Newer);
    b"-ot" ↦ Some Relation (Files Older);
    b"-ef" ↦ Some Relation (Files OneFile);
    _ ↦ None Relation
  }

fn related
      (left_length : Bool)
      (right_length : Bool)
      (a : Bytes)
      (name : Bytes)
      (relation : Relation)
      (b : Bytes)
    : Judged =
  match relation {
    Files files ↦
      match bool_or left_length right_length {
        True ↦ Refused (bytes_concat name b" does not accept -l");
        False ↦ Asked (OfFiles files a b)
      };
    Texts order ↦
      let left : Bytes =
        (match right_length {
          True ↦ name;
          False ↦ a
        })
      in
        Settled (ordered order (bytes_ord_leq left b) (bytes_ord_leq b left));
    Numbers order ↦
      match measured left_length a {
        Err text ↦ Refused text;
        Ok left ↦
          match measured right_length b {
            Err text ↦ Refused text;
            Ok right ↦ Settled (ordered order (leq_int left right) (leq_int right left))
          }
      }
  }

fn ordered (order : Order) (at_most : Bool) (at_least : Bool) : Bool =
  match order {
    Same ↦ bool_and at_most at_least;
    Different ↦ bool_not (bool_and at_most at_least);
    Below ↦ bool_not at_least;
    AtMost ↦ at_most;
    AtLeast ↦ at_least;
    Above ↦ bool_not at_most
  }
```

## Numbers

A number is decimal digits with a `+` or `-` in front if wanted, and blanks
around it. Blanks are the white space of the C locale.

```ken
fn measured (length : Bool) (text : Bytes) : Result Bytes Int =
  match length {
    True ↦ Ok Bytes Int (bytes_length text);
    False ↦ number text
  }

fn number (text : Bytes) : Result Bytes Int =
  let refused : Result Bytes Int =
    Err Bytes Int (bytes_concat b"invalid integer " (quote_operand_bytes text))
  in
    match unsigned (without_end_blanks (without_blanks (bytes_to_list text))) {
      None ↦ refused;
      Some digits ↦
        match bytes_decode (list_to_bytes digits) {
          Err _ ↦ refused;
          Ok characters ↦
            match parse_int (numeric_argument_origin Zero) characters {
              Err _ ↦ refused;
              Ok value ↦ Ok Bytes Int value
            }
        }
    }

-- Without a `+` in front, which a `-` may not follow.
fn unsigned (octets : List UInt8) : Option (List UInt8) =
  match octets {
    Nil ↦ Some (List UInt8) octets;
    Cons sign digits ↦
      match sign {
        43 ↦
          match digits {
            Nil ↦ None (List UInt8);
            Cons first _ ↦
              match first {
                45 ↦ None (List UInt8);
                _ ↦ Some (List UInt8) digits
              }
          };
        _ ↦ Some (List UInt8) octets
      }
  }

fn without_blanks (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ octets;
    Cons octet more ↦
      match is_ascii_space octet {
        True ↦ without_blanks more;
        False ↦ octets
      }
  }

fn without_end_blanks (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ octets;
    Cons octet more ↦
      let kept : List UInt8 =
        without_end_blanks more
      in
        match kept {
          Cons _ _ ↦ Cons UInt8 octet kept;
          Nil ↦
            match is_ascii_space octet {
              True ↦ kept;
              False ↦ Cons UInt8 octet kept
            }
        }
  }
```

## Asking the host

`file_metadata` describes a symbolic link itself. To learn about its target, the
tool opens the path with `ResourceOpenMode.ResourceMetadata`. Under
`FollowWithinScope` that open follows the link, and `resourceMetadata` describes
what it leads to (`spec/30-surface/38-ffi-io.md`).

An open that fails has three meanings:

- **The file is not there.** These are the reasons `No such file or directory`,
  `Not a directory`, `Permission denied`, `File name too long` and `Too many
  levels of symbolic links`. GNU treats each of them as "no".
- **The host refuses the path,** with `Capability denied`. Then the tool does
  not know, and says so.
- **Anything else** is treated in the same way.

The host reads an empty path as the working directory. For GNU nothing has that
name, so the tool does not ask.

```ken
proc ask
      (cap : Cap APartial) (asked : Question)
    : HostIO APartial (Result Bytes Bool)
    visits [FS, Console] =
  match asked {
    OfTerminal stream ↦
      host_bind
        APartial
        Bool
        (Result Bytes Bool)
        (host_console APartial Bool (is_terminal stream))
        (λanswer. host_pure APartial (Result Bytes Bool) (Ok Bytes Bool answer));
    OfFile check path ↦
      host_bind
        APartial
        Seen
        (Result Bytes Bool)
        (look cap (follows check) path)
        (λseen. host_pure APartial (Result Bytes Bool) (checked check path seen));
    OfFiles relation a b ↦
      host_bind
        APartial
        Seen
        (Result Bytes Bool)
        (look cap True a)
        (λfirst.
          host_bind
            APartial
            Seen
            (Result Bytes Bool)
            (look cap True b)
            (λsecond.
              host_pure APartial (Result Bytes Bool) (files_related relation a first b second)))
  }

-- What the host says about a path.
data Seen = Described FileMetadata | Absent | NotTold IOError

fn follows (check : Check) : Bool =
  match check {
    IsLink ↦ False;
    Exists ↦ True;
    HasKind _ ↦ True;
    HasSize ↦ True;
    HasBit _ ↦ True;
    ChangedSinceRead ↦ True
  }

proc look
      (cap : Cap APartial) (follow : Bool) (path : Bytes)
    : HostIO APartial Seen
    visits [FS] =
  match is_text path {
    False ↦ host_pure APartial Seen Absent;
    True ↦
      match follow {
        False ↦
          host_bind
            APartial
            (Result FileError FileMetadata)
            Seen
            (host_fs APartial (Result FileError FileMetadata) (file_metadata APartial cap path))
            (λfound.
              host_pure
                APartial
                Seen
                (match found {
                  Err problem ↦ not_described (cause problem);
                  Ok metadata ↦ Described metadata
                }));
        True ↦
          host_bind
            APartial
            (Result FileError (ResourceBracketResult Seen Seen))
            Seen
            (withResource
              APartial
              Seen
              Seen
              cap
              path
              ResourceOpenMode.ResourceMetadata
              describe)
            (λfound.
              host_pure
                APartial
                Seen
                (match found {
                  Err problem ↦ not_described (cause problem);
                  Ok bracket ↦
                    match bracket {
                      ResourceBracketOk seen ↦ seen;
                      ResourceBracketBodyError seen ↦ seen;
                      ResourceBracketReleaseError problem ↦ NotTold (resource_cause problem);
                      ResourceBracketBodyAndReleaseError seen _ ↦ seen
                    }
                }))
      }
  }

proc describe
      (file : Resource ResourceKind.FsHandle)
    : HostIO APartial (ResourceBodyResult Seen Seen)
    visits [FS] =
  host_bind
    APartial
    (Result ResourceError FileMetadata)
    (ResourceBodyResult Seen Seen)
    (resourceMetadata APartial file)
    (λfound.
      host_pure
        APartial
        (ResourceBodyResult Seen Seen)
        (ResourceBodyErr
          Seen
          Seen
          (match found {
            Err problem ↦ NotTold (resource_cause problem);
            Ok metadata ↦ Described metadata
          })))

fn not_described (reason : IOError) : Seen =
  match reason {
    IOError.NotFound ↦ Absent;
    IOError.NotDirectory ↦ Absent;
    IOError.PermissionDenied ↦ Absent;
    IOError.Other code ↦
      match code {
        36 ↦ Absent;
        40 ↦ Absent;
        _ ↦ NotTold reason
      };
    IOError.CapabilityDenied ↦ NotTold reason;
    IOError.BrokenPipe ↦ NotTold reason;
    IOError.Interrupted ↦ NotTold reason;
    IOError.AlreadyExists ↦ NotTold reason;
    IOError.InvalidInput ↦ NotTold reason;
    IOError.IsDirectory ↦ NotTold reason;
    IOError.NotEmpty ↦ NotTold reason;
    IOError.Unsupported ↦ NotTold reason;
    IOError.Revoked ↦ NotTold reason
  }

fn cause (problem : FileError) : IOError =
  match problem {
    MkFileError _ _ reason ↦ reason
  }

fn resource_cause (problem : ResourceError) : IOError =
  match resource_io_error problem {
    Some reason ↦ reason;
    None ↦ IOError.Unsupported
  }
```

## File answers

A field that the host leaves out is a question without an answer, and ends in a
message.

```ken
fn checked (check : Check) (path : Bytes) (seen : Seen) : Result Bytes Bool =
  match seen {
    Absent ↦ Ok Bytes Bool False;
    NotTold reason ↦ Err Bytes Bool (cannot_check path (io_error_text reason));
    Described metadata ↦
      match check {
        Exists ↦ Ok Bytes Bool True;
        HasKind kind ↦ Ok Bytes Bool (same_kind kind (metadata_kind metadata));
        IsLink ↦ Ok Bytes Bool (same_kind FileKind.KSymlink (metadata_kind metadata));
        HasSize ↦ Ok Bytes Bool (leq_int 1 (metadata_size metadata));
        HasBit bit ↦
          told
            Int
            path
            (metadata_mode metadata)
            (λmode. eq_int (mod_int (div_int mode bit) 2) 1);
        ChangedSinceRead ↦
          match metadata_modified metadata {
            None ↦ Err Bytes Bool (not_told path);
            Some modified ↦
              told
                Instant
                path
                (metadata_accessed metadata)
                (λaccessed. later modified accessed)
          }
      }
  }

fn told (a : Type) (path : Bytes) (field : Option a) (holds : a → Bool) : Result Bytes Bool =
  match field {
    None ↦ Err Bytes Bool (not_told path);
    Some value ↦ Ok Bytes Bool (holds value)
  }

fn files_related
      (relation : FileRelation) (a : Bytes) (first : Seen) (b : Bytes) (second : Seen)
    : Result Bytes Bool =
  match first {
    NotTold reason ↦ Err Bytes Bool (cannot_check a (io_error_text reason));
    Absent ↦
      match second {
        NotTold reason ↦ Err Bytes Bool (cannot_check b (io_error_text reason));
        Absent ↦ Ok Bytes Bool False;
        Described _ ↦ Ok Bytes Bool (is_older relation)
      };
    Described left ↦
      match second {
        NotTold reason ↦ Err Bytes Bool (cannot_check b (io_error_text reason));
        Absent ↦ Ok Bytes Bool (is_newer relation);
        Described right ↦
          match relation {
            OneFile ↦ one_file a left b right;
            Newer ↦ times_related a left b right (λx. λy. later x y);
            Older ↦ times_related a left b right (λx. λy. later y x)
          }
      }
  }

fn is_newer (relation : FileRelation) : Bool =
  match relation {
    Newer ↦ True;
    Older ↦ False;
    OneFile ↦ False
  }

fn is_older (relation : FileRelation) : Bool =
  match relation {
    Newer ↦ False;
    Older ↦ True;
    OneFile ↦ False
  }

fn one_device (left : FileMetadata) (right : FileMetadata) : Bool =
  bool_and
    (eq_int (metadata_device_major left) (metadata_device_major right))
    (eq_int (metadata_device_minor left) (metadata_device_minor right))

fn one_file
      (a : Bytes) (left : FileMetadata) (b : Bytes) (right : FileMetadata)
    : Result Bytes Bool =
  match metadata_inode left {
    None ↦ Err Bytes Bool (not_told a);
    Some first ↦
      told
        Int
        b
        (metadata_inode right)
        (λsecond. bool_and (one_device left right) (eq_int first second))
  }

fn times_related
      (a : Bytes)
      (left : FileMetadata)
      (b : Bytes)
      (right : FileMetadata)
      (holds : Instant → Instant → Bool)
    : Result Bytes Bool =
  match metadata_modified left {
    None ↦ Err Bytes Bool (not_told a);
    Some first ↦ told Instant b (metadata_modified right) (λsecond. holds first second)
  }

fn later (a : Instant) (b : Instant) : Bool =
  match a {
    Instant.MkInstant x ↦
      match b {
        Instant.MkInstant y ↦ bool_not (leq_int x y)
      }
  }

fn same_kind (a : FileKind) (b : FileKind) : Bool = eq_int (kind_code a) (kind_code b)

fn kind_code (kind : FileKind) : Int =
  match kind {
    FileKind.KFile ↦ 0;
    FileKind.KDirectory ↦ 1;
    FileKind.KSymlink ↦ 2;
    FileKind.KOther ↦ 3;
    FileKind.KFifo ↦ 4;
    FileKind.KSocket ↦ 5;
    FileKind.KBlockDevice ↦ 6;
    FileKind.KCharDevice ↦ 7
  }
```

## Messages

GNU's messages quote an argument with `quote_operand_bytes`. The tool's own
start with `cannot check`:

    test: missing argument after 'b'
    test: cannot check 'f': -r is not supported
    test: cannot check '/dev/null': Capability denied

```ken
fn missing_argument (last : Bytes) : Bytes =
  bytes_concat b"missing argument after " (quote_operand_bytes last)

fn unary_expected (x : Bytes) : Bytes =
  bytes_concat (quote_operand_bytes x) b": unary operator expected"

fn not_told (path : Bytes) : Bytes = cannot_check path (io_error_text IOError.Unsupported)

fn cannot_check (operand : Bytes) (reason : Bytes) : Bytes =
  around b"cannot check " (quote_operand_bytes operand) (bytes_concat b": " reason)

fn around (before : Bytes) (text : Bytes) (after_it : Bytes) : Bytes =
  bytes_concat before (bytes_concat text after_it)

fn is_text (text : Bytes) : Bool = leq_int 1 (bytes_length text)
```

## The exit code

- **0:** The answer is yes.
- **1:** The answer is no.
- **2:** There is no answer, and stderr says why.

`exits_1_only_if_denied` says that 1 stands for a "no" and for nothing else.
That a `Problem` stays one under `!`, `-a` and `-o` follows from the types: a
`Frame` holds a `Bool`, and `stop` ends the reading.

```ken
fn exit_code (verdict : Verdict) : ExitCode =
  match verdict {
    Affirmed ↦ ExitCode.Success;
    Denied ↦ no;
    Problem _ ↦ ExitCode.Failure 2
  }

const no : ExitCode = ExitCode.Failure 1

theorem exits_1_only_if_denied
      (verdict : Verdict)
    : Equal ExitCode (exit_code verdict) no → Equal Verdict verdict Denied =
  match verdict {
    Affirmed ↦ λsame_code. absurd (cong ExitCode Bool ExitCode.Success no is_no same_code);
    Denied ↦ λ_. Proved;
    Problem _ ↦ λsame_code. absurd (cong ExitCode Bool (ExitCode.Failure 2) no is_no same_code)
  }

fn is_no (code : ExitCode) : Bool =
  match code {
    ExitCode.Success ↦ False;
    ExitCode.Failure n ↦ uint8_deceq_eq n 1
  }
```

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row, and each
exits 2 with a message, also under `!` and beside `-a` and `-o`.

- **`-r`, `-w`, `-x`, `-O`, `-G`** are not answered.
- **Paths outside the working directory.** An absolute path, and one with a
  `..`, fails with `Capability denied`. GNU answers.
- **Links that lead out.** So does a link whose target is absolute, even below
  the working directory, or leaves it with `..`. `-h` and `-L` still answer.
- **`-t N`** for a descriptor from 3 up is not answered.

Three things have no row: the first two need another user, and the third needs a
working directory under `/proc`.

- **A block device** is told by its kind like the others.
- **Somebody else's link in a sticky directory** that all may write, such as
  `/tmp`. The host refuses to follow it, with `Permission denied`. Linux does the
  same for every program unless `fs.protected_symlinks` is 0. Where it is 0, GNU
  follows the link and this tool answers "no".
- **Under `/proc`,** a link that stands for an open pipe, socket or namespace has
  a text that names no file. GNU follows it and this tool answers "no".

## Authoring findings

- **The grammar was found by comparison.** A model of it agreed with GNU in
  84,313 comparisons, among them all lists of up to three arguments out of
  fifteen.
- **No access check.** A host operation that asks whether the user may read,
  write or execute a file would settle `-r`, `-w` and `-x`; one that names the
  effective user and group would settle `-O` and `-G`.
- **No equality on `FileKind`** is in the catalog, so `kind_code` is written
  here.
- **Copied code.** The numbers are read as in `examples/expr`, and `cause` and
  the matching of a bracket's result are in most tools that open files.
