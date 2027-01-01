# `tr`: translate, delete and squeeze octets

`tr [OPTION]... SET1 [SET2]` copies standard input to standard output and
changes it octet by octet, as GNU `tr` 9.7 does with `LC_ALL=C`. It takes no
file name.

```sh
ken run examples/tr/tr.ken.md -- [OPTION]... SET1 [SET2]
```

| Command | Effect |
|---|---|
| `tr SET1 SET2` | an octet of SET1 becomes the one at the same place in SET2 |
| `tr -d SET1` | the octets of SET1 are deleted |
| `tr -s SET1` | a run of one octet of SET1 is written once |
| `tr -s SET1 SET2` | translate, then write a run of one octet of SET2 once |
| `tr -ds SET1 SET2` | delete SET1, then write a run of one octet of SET2 once |

| Option | Effect |
|---|---|
| `-c`, `-C`, `--complement` | SET1 is all the octets that it does not name, in ascending order |
| `-d`, `--delete` | delete |
| `-s`, `--squeeze-repeats` | squeeze |
| `-t`, `--truncate-set1` | cut SET1 to the length of SET2 |
| `--help`, `--version` | print this tool's text and exit |

A set is octets and these forms:

| Form | Octets |
|---|---|
| `\NNN`, `\\`, `\a`, `\b`, `\f`, `\n`, `\r`, `\t`, `\v` | one octet; NNN are one to three octal digits |
| `A-Z` | from A through Z |
| `[A*N]`, `[A*]` | A, N times; in SET2 without N, as often as makes SET2 as long as SET1 |
| `[:alnum:]` and the other classes | the octets of the class, in ascending order |
| `[=A=]` | A |

Three facts are proved here. Each octet is [looked up
once](#one-octet-at-a-time) in a table, and this gives [what deleting,
translating and squeezing in turn give](#the-same-as-three-steps). And [where
the reads split the input does not show](#where-the-reads-split-does-not-show).

## Contents

1. [The program](#the-program)
2. [Options and operands](#options-and-operands)
3. [Long options](#long-options)
4. [Escapes](#escapes)
5. [Forms](#forms)
6. [Classes](#classes)
7. [What the sets ask for](#what-the-sets-ask-for)
8. [Which octet becomes which](#which-octet-becomes-which)
9. [What a pair of sets may not hold](#what-a-pair-of-sets-may-not-hold)
10. [One octet at a time](#one-octet-at-a-time)
11. [The same as three steps](#the-same-as-three-steps)
12. [Where the reads split does not show](#where-the-reads-split-does-not-show)
13. [Reading](#reading)
14. [Output and messages](#output-and-messages)
15. [Exit codes](#exit-codes)
16. [Divergences from GNU](#divergences-from-gnu)
17. [Time and memory](#time-and-memory)
18. [Authoring findings](#authoring-findings)

## The program

The options are read first, then both sets. The warnings about the sets are
printed before a refusal or any output.

The tool opens no file, so it declares no right to any. Nothing it does is
dangerous as root, and `RootExecution Allow` lets root run it.

```ken
program capabilities FS NoAccess, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.ErrorText
  (LostOutput,
    NoneLost,
    after_write,
    io_error_errno,
    io_error_text,
    resource_io_error,
    write_error_text)

import Capability.System.IO
  (Again,
    Done,
    InputChunk,
    InputEnd,
    InputFailed,
    InputOctets,
    Turn,
    loop_doublings,
    readStdinChunk,
    repeat_turns)

import Core.Classes.LawfulClasses (bool_and, bool_not, bool_or, bytes_deceq_eq, uint8_deceq_eq)

import Core.Logic.Transport (cong, sym, trans)

import Data.Binary.BytesJoin (bytes_join)

import Data.Binary.OctetTable (OctetTable, octet_table, octet_value)

import Data.Collections.Derived (filter, list_append, map)

import Data.Collections.List (length)

import Data.Text.OperandQuote (quote_operand_byte, quote_operand_bytes)

import Data.Text.Translate
  (MkSqueezeState,
    MkSqueezeStep,
    SqueezeState,
    SqueezeStep,
    byte_member,
    delete_list,
    squeeze_start,
    squeeze_step,
    translate_byte,
    translate_list)

proc main
      (input : ProcessInput) (_caps : ProgramCaps NoAccess)
    : HostIO NoAccess ExitCode
    visits [FS, Console] =
  match input {
    MkProcessInput argv _ _ ↦
      match read_options no_options argv {
        Err ending ↦ finish_early ending;
        Ok command ↦
          match job_of command {
            MkWarned warnings read ↦
              host_bind
                NoAccess
                Unit
                ExitCode
                (warn_each warnings)
                (λ_.
                  match read {
                    Err problem ↦ complain problem;
                    Ok job ↦ rewrite_input job
                  })
          }
      }
  }
```

## Options and operands

The first argument that is no option ends the options, whether or not
`POSIXLY_CORRECT` is set, and so does `--`. So `-d` in `tr a -d` is SET2. A lone
`-` is no option. Letters may share an argument. The arguments are read in
order, and the first `--help`, `--version` or refused option ends the run.

Translating and `-ds` need both sets. `-d` alone takes only the first.

```ken
-- -c, -d, -s and -t.
data Options = MkOptions Bool Bool Bool Bool

const no_options : Options = MkOptions False False False False

data Flag = Complement | Delete | Squeeze | Truncate

fn with_flag (flag : Flag) (seen : Options) : Options =
  match seen {
    MkOptions complement delete squeeze truncate ↦
      match flag {
        Complement ↦ MkOptions True delete squeeze truncate;
        Delete ↦ MkOptions complement True squeeze truncate;
        Squeeze ↦ MkOptions complement delete True truncate;
        Truncate ↦ MkOptions complement delete squeeze True
      }
  }

-- The options, SET1 and SET2.
data Command = MkCommand Options Bytes (Option Bytes)

-- Why the options ended the run: a refusal for stderr or a text for stdout.
data Ending = Refusal Bytes | OwnText Bytes

fn read_options (seen : Options) (argv : List Bytes) : Result Ending Command =
  match argv {
    Nil ↦ command_of seen argv;
    Cons first rest ↦
      match argument_kind first {
        Operand ↦ command_of seen argv;
        EndOfOptions ↦ command_of seen rest;
        ShortOptions letters ↦
          match read_letters seen letters {
            Err ending ↦ Err Ending Command ending;
            Ok next ↦ read_options next rest
          };
        LongOption name ↦
          match read_long seen first (split_value name) {
            Err ending ↦ Err Ending Command ending;
            Ok next ↦ read_options next rest
          }
      }
  }

data Argument = Operand | EndOfOptions | LongOption (List UInt8) | ShortOptions (List UInt8)

fn argument_kind (argument : Bytes) : Argument =
  match bytes_to_list argument {
    Nil ↦ Operand;
    Cons first rest ↦
      match first {
        45 ↦
          match rest {
            Nil ↦ Operand;
            Cons second name ↦
              match second {
                45 ↦
                  match name {
                    Nil ↦ EndOfOptions;
                    Cons _ _ ↦ LongOption name
                  };
                _ ↦ ShortOptions rest
              }
          };
        _ ↦ Operand
      }
  }

fn read_letters (seen : Options) (letters : List UInt8) : Result Ending Options =
  match letters {
    Nil ↦ Ok Ending Options seen;
    Cons letter more ↦
      match letter {
        67 ↦ read_letters (with_flag Complement seen) more;
        99 ↦ read_letters (with_flag Complement seen) more;
        100 ↦ read_letters (with_flag Delete seen) more;
        115 ↦ read_letters (with_flag Squeeze seen) more;
        116 ↦ read_letters (with_flag Truncate seen) more;
        _ ↦
          Err
            Ending
            Options
            (misuse
              (around
                b"invalid option -- '"
                (list_to_bytes (Cons UInt8 letter (Nil UInt8)))
                b"'"))
      }
  }

fn command_of (options : Options) (operands : List Bytes) : Result Ending Command =
  match operands {
    Nil ↦ Err Ending Command (misuse b"missing operand");
    Cons first more ↦
      match more {
        Nil ↦
          match second_wanted options {
            None ↦ Ok Ending Command (MkCommand options first (None Bytes));
            Some reason ↦
              Err
                Ending
                Command
                (misuse
                  (bytes_concat
                    (bytes_concat b"missing operand after " (quote_operand_bytes first))
                    reason))
          };
        Cons second others ↦
          match deletes_only options {
            True ↦
              Err
                Ending
                Command
                (extra_operand
                  second
                  (match others {
                    Nil ↦
                      b"\nOnly one string may be given when deleting without squeezing repeats.";
                    Cons _ _ ↦ b""
                  }));
            False ↦
              match others {
                Nil ↦ Ok Ending Command (MkCommand options first (Some Bytes second));
                Cons third _ ↦ Err Ending Command (extra_operand third b"")
              }
          }
      }
  }

fn extra_operand (operand : Bytes) (reason : Bytes) : Ending =
  misuse (bytes_concat (bytes_concat b"extra operand " (quote_operand_bytes operand)) reason)

fn deletes_only (options : Options) : Bool =
  match options {
    MkOptions _ delete squeeze _ ↦ bool_and delete (bool_not squeeze)
  }

-- Why there must be a second set, if there must.
fn second_wanted (options : Options) : Option Bytes =
  match options {
    MkOptions _ delete squeeze _ ↦
      match delete {
        True ↦
          match squeeze {
            True ↦
              Some
                Bytes
                b"\nTwo strings must be given when both deleting and squeezing repeats.";
            False ↦ None Bytes
          };
        False ↦
          match squeeze {
            True ↦ None Bytes;
            False ↦ Some Bytes b"\nTwo strings must be given when translating."
          }
      }
  }

fn misuse (problem : Bytes) : Ending =
  Refusal (bytes_concat problem b"\nTry 'tr --help' for more information.")

fn around (before : Bytes) (text : Bytes) (after_it : Bytes) : Bytes =
  bytes_concat before (bytes_concat text after_it)
```

## Long options

A long option may be shortened to any start that fits one name only. The table
is in the order in which GNU lists the names if a start fits several.

```ken
data LongKind = LongFlag Flag | LongText Bytes

data LongName = MkLongName Bytes LongKind

const long_names : List LongName =
  Cons
    LongName
    (MkLongName b"--complement" (LongFlag Complement))
    (Cons LongName (MkLongName b"--delete" (LongFlag Delete))
    (Cons LongName (MkLongName b"--squeeze-repeats" (LongFlag Squeeze))
    (Cons LongName (MkLongName b"--truncate-set1" (LongFlag Truncate))
    (Cons LongName (MkLongName b"--help" (LongText help_text))
    (Cons LongName (MkLongName b"--version" (LongText b"tr (Ken examples)\n"))
    (Nil LongName))))))

-- A long option's name without its dashes, and whether a `=` follows.
data Long = MkLong (List UInt8) Bool

fn split_value (octets : List UInt8) : Long =
  match octets {
    Nil ↦ MkLong (Nil UInt8) False;
    Cons first rest ↦
      match first {
        61 ↦ MkLong (Nil UInt8) True;
        _ ↦
          match split_value rest {
            MkLong name value ↦ MkLong (Cons UInt8 first name) value
          }
      }
  }

-- No name starts with another, so a full name fits itself only.
fn read_long (seen : Options) (argument : Bytes) (long : Long) : Result Ending Options =
  match long {
    MkLong octets value ↦
      match filter LongName
        (long_starts_with (bytes_concat b"--" (list_to_bytes octets)))
        long_names {
        Nil ↦ Err Ending Options (misuse (around b"unrecognized option '" argument b"'"));
        Cons only more ↦
          match more {
            Nil ↦ chosen seen only value;
            Cons _ _ ↦
              Err
                Ending
                Options
                (misuse
                  (bytes_concat
                    (around b"option '" argument b"' is ambiguous; possibilities:")
                    (possibilities (Cons LongName only more))))
          }
      }
  }

fn long_starts_with (start : Bytes) (entry : LongName) : Bool =
  match entry {
    MkLongName name _ ↦
      match bytes_slice name 0 (bytes_length start) {
        None ↦ False;
        Some found ↦ bytes_deceq_eq found start
      }
  }

fn possibilities (names : List LongName) : Bytes =
  match names {
    Nil ↦ b"";
    Cons entry more ↦
      match entry {
        MkLongName name _ ↦ bytes_concat (around b" '" name b"'") (possibilities more)
      }
  }

fn chosen (seen : Options) (found : LongName) (value : Bool) : Result Ending Options =
  match found {
    MkLongName name kind ↦
      match value {
        True ↦
          Err Ending Options (misuse (around b"option '" name b"' doesn't allow an argument"));
        False ↦
          match kind {
            LongFlag flag ↦ Ok Ending Options (with_flag flag seen);
            LongText text ↦ Err Ending Options (OwnText text)
          }
      }
  }

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: tr [OPTION]... SET1 [SET2]\n"
    (Cons Bytes b"Copy standard input to standard output, with each byte of SET1 replaced by\n"
    (Cons Bytes b"the byte at the same place in SET2, deleted or squeezed.\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"  -c, -C, --complement   take the bytes that are not in SET1\n"
    (Cons Bytes b"  -d, --delete           delete the bytes of SET1\n"
    (Cons Bytes b"  -s, --squeeze-repeats  write a run of one byte of the last set once\n"
    (Cons Bytes b"  -t, --truncate-set1    cut SET1 to the length of SET2\n"
    (Cons Bytes b"      --help             print this text\n"
    (Cons Bytes b"      --version          print the tool's name\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"A set is bytes, with these forms:\n"
    (Cons Bytes b"  \\NNN \\\\ \\a \\b \\f \\n \\r \\t \\v  one byte\n"
    (Cons Bytes b"  A-Z                             the bytes from A through Z\n"
    (Cons Bytes b"  [A*N], [A*]                     in SET2, A N times, or as often as needed\n"
    (Cons Bytes b"  [:alnum:] and the like          the bytes of a class\n"
    (Cons Bytes b"  [=A=]                           A\n"
    (Nil Bytes))))))))))))))))))
```

## Escapes

A set is read in two steps. The first undoes the backslashes. It keeps for each
octet whether a backslash stood before it, because an escaped octet is never a
sign: `a\-c` is three octets and no range. A backslash before any other octet
than those of the table above gives that octet.

Three octal digits can be more than 255. Then only two of them count, and GNU's
warning says so. A backslash at the end is itself, with a warning.

```ken
-- An octet of a set, and whether it stands for itself without a backslash.
data Mark = MkMark UInt8 Bool

-- A value, and the warnings that came before it.
data Warned (t : Type) : Type where {
  MkWarned : List Bytes → t → Warned t
}

fn with_mark (octet : UInt8) (plain : Bool) (later : Warned (List Mark)) : Warned (List Mark) =
  match later {
    MkWarned warnings marks ↦
      MkWarned (List Mark) warnings (Cons Mark (MkMark octet plain) marks)
  }

fn marks_of (text : List UInt8) : Warned (List Mark) =
  match text {
    Nil ↦ MkWarned (List Mark) (Nil Bytes) (Nil Mark);
    Cons first rest ↦
      match first {
        92 ↦
          match rest {
            Nil ↦
              MkWarned
                (List Mark)
                (Cons
                  Bytes
                  b"warning: an unescaped backslash at end of string is not portable"
                  (Nil Bytes))
                (Cons Mark (MkMark first True) (Nil Mark));
            Cons second after_two ↦
              match octal_digit second {
                None ↦ with_mark (escaped second) False (marks_of after_two);
                Some high ↦
                  match after_two {
                    Nil ↦ with_mark (int_to_uint8_raw high) False (marks_of after_two);
                    Cons third after_three ↦
                      match octal_digit third {
                        None ↦ with_mark (int_to_uint8_raw high) False (marks_of after_two);
                        Some middle ↦
                          let two : Int =
                            add_int (mul_int high 8) middle
                          in
                            match after_three {
                              Nil ↦
                                with_mark (int_to_uint8_raw two) False (marks_of after_three);
                              Cons fourth after_four ↦
                                match octal_digit fourth {
                                  None ↦
                                    with_mark
                                      (int_to_uint8_raw two)
                                      False
                                      (marks_of after_three);
                                  Some low ↦
                                    match leq_int (add_int (mul_int two 8) low) 255 {
                                      True ↦
                                        with_mark
                                          (int_to_uint8_raw (add_int (mul_int two 8) low))
                                          False
                                          (marks_of after_four);
                                      False ↦
                                        with_warning
                                          (ambiguous second third fourth)
                                          (with_mark
                                            (int_to_uint8_raw two)
                                            False
                                            (marks_of after_three))
                                    }
                                }
                            }
                      }
                  }
              }
          };
        _ ↦ with_mark first True (marks_of rest)
      }
  }

fn with_warning (warning : Bytes) (later : Warned (List Mark)) : Warned (List Mark) =
  match later {
    MkWarned warnings marks ↦ MkWarned (List Mark) (Cons Bytes warning warnings) marks
  }

fn ambiguous (high : UInt8) (middle : UInt8) (low : UInt8) : Bytes =
  let
    two : Bytes = list_to_bytes (Cons UInt8 high (Cons UInt8 middle (Nil UInt8)));
    one : Bytes = list_to_bytes (Cons UInt8 low (Nil UInt8))
  in
    bytes_join
      (Cons Bytes b"warning: the ambiguous octal escape \\"
      (Cons Bytes two
      (Cons Bytes one
      (Cons Bytes b" is being\n\tinterpreted as the 2-byte sequence \\0"
      (Cons Bytes two
      (Cons Bytes b", "
      (Cons Bytes one
      (Nil Bytes))))))))

fn octal_digit (octet : UInt8) : Option Int = digit_below 8 octet

fn digit_below (base : Int) (octet : UInt8) : Option Int =
  let digit : Int =
    sub_int (uint8_to_int octet) 48
  in
    match bool_and (leq_int 0 digit) (leq_int (add_int digit 1) base) {
      True ↦ Some Int digit;
      False ↦ None Int
    }

fn escaped (letter : UInt8) : UInt8 =
  match letter {
    97 ↦ 7;
    98 ↦ 8;
    102 ↦ 12;
    110 ↦ 10;
    114 ↦ 13;
    116 ↦ 9;
    118 ↦ 11;
    _ ↦ letter
  }
```

## Forms

The second step finds the forms. From the left, at each octet that no earlier
form has taken:

- `[:` or `[=` begins a class or `[=c=]`, if a `:]` or `=]` follows somewhere.
  But if `*`, digits and `]` follow at once, it is a repeat: `[:*2]` is two
  colons.
- `[c*` begins a repeat, if a `]` follows and no escaped octet stands before it.
- `c-d` is a range.
- Any other octet is itself. So `[:alpha` is seven octets.

The number of a repeat is decimal. If it starts with 0 it is octal, and if it is
0 or missing the repeat is as long as needed.

```ken
data Case = Upper | Lower

-- One octet; a range; the octets of a class, and which case it is of; `[=c=]`; `[c*n]`;
-- `[c*]`.
data Item =
  Single UInt8
  | Span UInt8 UInt8
  | OfClass (Option Case) (List UInt8)
  | Alike UInt8
  | Repeated UInt8 Int
  | Filling UInt8

-- An item, and how many marks it takes beside the first.
data Form = MkForm Item Nat

-- `taken` marks belong to the item before.
fn items_of (taken : Nat) (marks : List Mark) : Result Bytes (List Item) =
  match marks {
    Nil ↦ Ok Bytes (List Item) (Nil Item);
    Cons first rest ↦
      match taken {
        Suc fewer ↦ items_of fewer rest;
        Zero ↦
          match form_at first rest {
            Err problem ↦ Err Bytes (List Item) problem;
            Ok (MkForm item further) ↦
              match items_of further rest {
                Err problem ↦ Err Bytes (List Item) problem;
                Ok later ↦ Ok Bytes (List Item) (Cons Item item later)
              }
          }
      }
  }

fn is_plain (octet : UInt8) (mark : Mark) : Bool =
  match mark {
    MkMark held plain ↦ bool_and plain (uint8_deceq_eq held octet)
  }

fn octet_of (mark : Mark) : UInt8 =
  match mark {
    MkMark octet _ ↦ octet
  }

fn form_at (first : Mark) (rest : List Mark) : Result Bytes Form =
  match is_plain 91 first {
    False ↦ range_or_single first rest;
    True ↦
      match rest {
        Nil ↦ range_or_single first rest;
        Cons second after_two ↦
          match named_form second after_two {
            Some form ↦ form;
            None ↦
              match repeat_form second after_two {
                Some form ↦ form;
                None ↦ range_or_single first rest
              }
          }
      }
  }

fn range_or_single (first : Mark) (rest : List Mark) : Result Bytes Form =
  match range_end rest {
    None ↦ Ok Bytes Form (MkForm (Single (octet_of first)) Zero);
    Some high ↦
      match leq_int (uint8_to_int (octet_of first)) (uint8_to_int high) {
        True ↦ Ok Bytes Form (MkForm (Span (octet_of first) high) (Suc (Suc Zero)));
        False ↦
          Err
            Bytes
            Form
            (bytes_concat
              (around b"range-endpoints of '" (shown (octet_of first)) b"-")
              (bytes_concat (shown high) b"' are in reverse collating sequence order"))
      }
  }

fn range_end (rest : List Mark) : Option UInt8 =
  match rest {
    Nil ↦ None UInt8;
    Cons dash more ↦
      match is_plain 45 dash {
        False ↦ None UInt8;
        True ↦
          match more {
            Nil ↦ None UInt8;
            Cons high _ ↦ Some UInt8 (octet_of high)
          }
      }
  }

-- `[:NAME:]` and `[=c=]`, if there is an end and no `[c*n]` stands there.
fn named_form (second : Mark) (rest : List Mark) : Option (Result Bytes Form) =
  match bool_or (is_plain 58 second) (is_plain 61 second) {
    False ↦ None (Result Bytes Form);
    True ↦
      match is_count rest {
        True ↦ None (Result Bytes Form);
        False ↦
          match before_close (octet_of second) rest {
            None ↦ None (Result Bytes Form);
            Some name ↦
              Some
                (Result Bytes Form)
                (match is_plain 58 second {
                  True ↦ class_form name;
                  False ↦ alike_form name
                })
          }
      }
  }

-- The octets before `:]` or `=]`.
fn before_close (sign : UInt8) (marks : List Mark) : Option (List UInt8) =
  match marks {
    Nil ↦ None (List UInt8);
    Cons first rest ↦
      match rest {
        Nil ↦ None (List UInt8);
        Cons next _ ↦
          match bool_and (is_plain sign first) (is_plain 93 next) {
            True ↦ Some (List UInt8) (Nil UInt8);
            False ↦ and_octet (octet_of first) (before_close sign rest)
          }
      }
  }

fn and_octet (octet : UInt8) (later : Option (List UInt8)) : Option (List UInt8) =
  match later {
    None ↦ None (List UInt8);
    Some octets ↦ Some (List UInt8) (Cons UInt8 octet octets)
  }

-- Both signs around the name.
fn form_length (inside : List UInt8) : Nat = Suc (Suc (Suc (length UInt8 inside)))

fn class_form (name : List UInt8) : Result Bytes Form =
  match name {
    Nil ↦ Err Bytes Form b"missing character class name '[::]'";
    Cons _ _ ↦
      match class_named (list_to_bytes name) classes {
        None ↦ Err Bytes Form (bytes_concat b"invalid character class " (quoted name));
        Some item ↦ Ok Bytes Form (MkForm item (form_length name))
      }
  }

fn alike_form (name : List UInt8) : Result Bytes Form =
  match name {
    Nil ↦ Err Bytes Form b"missing equivalence class character '[==]'";
    Cons octet more ↦
      match more {
        Nil ↦ Ok Bytes Form (MkForm (Alike octet) (form_length name));
        Cons _ _ ↦
          Err
            Bytes
            Form
            (bytes_concat
              (list_to_bytes (shown_text name))
              b": equivalence class operand must be a single character")
      }
  }

-- `*`, decimal digits and `]`.
fn is_count (marks : List Mark) : Bool =
  match marks {
    Nil ↦ False;
    Cons star rest ↦ bool_and (is_plain 42 star) (are_digits_to_close rest)
  }

fn are_digits_to_close (marks : List Mark) : Bool =
  match marks {
    Nil ↦ False;
    Cons first rest ↦
      match is_plain 93 first {
        True ↦ True;
        False ↦
          match first {
            MkMark octet plain ↦
              match plain {
                False ↦ False;
                True ↦
                  match digit_below 10 octet {
                    None ↦ False;
                    Some _ ↦ are_digits_to_close rest
                  }
              }
          }
      }
  }

fn repeat_form (second : Mark) (rest : List Mark) : Option (Result Bytes Form) =
  match rest {
    Nil ↦ None (Result Bytes Form);
    Cons star more ↦
      match is_plain 42 star {
        False ↦ None (Result Bytes Form);
        True ↦
          match count_text more {
            None ↦ None (Result Bytes Form);
            Some text ↦
              Some
                (Result Bytes Form)
                (match count_of text {
                  None ↦
                    Err
                      Bytes
                      Form
                      (around b"invalid repeat count " (quoted text) b" in [c*n] construct");
                  Some count ↦
                    Ok
                      Bytes
                      Form
                      (MkForm
                        (match leq_int count 0 {
                          True ↦ Filling (octet_of second);
                          False ↦ Repeated (octet_of second) count
                        })
                        (form_length text))
                })
          }
      }
  }

-- The octets before `]`, if none of them has a backslash.
fn count_text (marks : List Mark) : Option (List UInt8) =
  match marks {
    Nil ↦ None (List UInt8);
    Cons first rest ↦
      match first {
        MkMark octet plain ↦
          match plain {
            False ↦ None (List UInt8);
            True ↦
              match octet {
                93 ↦ Some (List UInt8) (Nil UInt8);
                _ ↦ and_octet octet (count_text rest)
              }
          }
      }
  }

const largest : Int = 18446744073709551614

-- An empty count is 0. One that starts with 0 is octal.
fn count_of (text : List UInt8) : Option Int =
  match text {
    Nil ↦ Some Int 0;
    Cons first _ ↦
      match first {
        48 ↦ at_most_largest (whole_number 8 text);
        _ ↦ at_most_largest (whole_number 10 (after_plus (without_blanks text)))
      }
  }

fn at_most_largest (count : Option Int) : Option Int =
  match count {
    None ↦ None Int;
    Some number ↦
      match leq_int number largest {
        True ↦ count;
        False ↦ None Int
      }
  }

fn without_blanks (text : List UInt8) : List UInt8 =
  match text {
    Nil ↦ text;
    Cons first rest ↦
      match byte_member (bytes_to_list b" \t\n\x0b\x0c\r") first {
        True ↦ without_blanks rest;
        False ↦ text
      }
  }

fn after_plus (text : List UInt8) : List UInt8 =
  match text {
    Nil ↦ text;
    Cons first rest ↦
      match first {
        43 ↦ rest;
        _ ↦ text
      }
  }

fn whole_number (base : Int) (text : List UInt8) : Option Int =
  match text {
    Nil ↦ None Int;
    Cons _ _ ↦ more_digits base 0 text
  }

fn more_digits (base : Int) (number : Int) (text : List UInt8) : Option Int =
  match text {
    Nil ↦ Some Int number;
    Cons first rest ↦
      match digit_below base first {
        None ↦ None Int;
        Some digit ↦ more_digits base (add_int (mul_int number base) digit) rest
      }
  }

-- An octet in a message: itself if it can be printed, or its octal number.
fn shown (octet : UInt8) : Bytes =
  match bool_and (leq_int 32 (uint8_to_int octet)) (leq_int (uint8_to_int octet) 126) {
    True ↦ list_to_bytes (Cons UInt8 octet (Nil UInt8));
    False ↦
      list_to_bytes
        (Cons UInt8 92
        (Cons UInt8 (octal_at 64 octet)
        (Cons UInt8 (octal_at 8 octet)
        (Cons UInt8 (octal_at 1 octet)
        (Nil UInt8)))))
  }

fn octal_at (place : Int) (octet : UInt8) : UInt8 =
  int_to_uint8_raw (add_int 48 (mod_int (div_int (uint8_to_int octet) place) 8))

-- A text in a message: as `shown`, but with the letters that a backslash gives.
fn shown_text (text : List UInt8) : List UInt8 =
  match text {
    Nil ↦ Nil UInt8;
    Cons octet rest ↦
      match octet {
        39 ↦ Cons UInt8 octet (shown_text rest);
        92 ↦ Cons UInt8 octet (shown_text rest);
        _ ↦ list_append UInt8 (quote_operand_byte octet) (shown_text rest)
      }
  }

fn quoted (text : List UInt8) : Bytes = quote_operand_bytes (list_to_bytes (shown_text text))
```

## Classes

A class is given by ranges, here each written as its first and its last octet.
The two that translation treats in a special way say which case they are.

```ken
-- Its name, its case if it is one, and its ranges, each as its first and last octet.
data ClassEntry = MkClassEntry Bytes (Option Case) (List UInt8)

fn entry (name : Bytes) (ranges : Bytes) : ClassEntry =
  MkClassEntry name (None Case) (bytes_to_list ranges)

const classes : List ClassEntry =
  Cons ClassEntry (entry b"alnum" b"09AZaz")
  (Cons ClassEntry (entry b"alpha" b"AZaz")
  (Cons ClassEntry (entry b"blank" b"\t\t  ")
  (Cons ClassEntry (entry b"cntrl" b"\x00\x1f\x7f\x7f")
  (Cons ClassEntry (entry b"digit" b"09")
  (Cons ClassEntry (entry b"graph" b"!~")
  (Cons ClassEntry (MkClassEntry b"lower" (Some Case Lower) (bytes_to_list b"az"))
  (Cons ClassEntry (entry b"print" b" ~")
  (Cons ClassEntry (entry b"punct" b"!/:@[`{~")
  (Cons ClassEntry (entry b"space" b"\t\r  ")
  (Cons ClassEntry (MkClassEntry b"upper" (Some Case Upper) (bytes_to_list b"AZ"))
  (Cons ClassEntry (entry b"xdigit" b"09AFaf")
  (Nil ClassEntry))))))))))))

fn class_named (name : Bytes) (entries : List ClassEntry) : Option Item =
  match entries {
    Nil ↦ None Item;
    Cons first rest ↦
      match first {
        MkClassEntry held of_case ranges ↦
          match bytes_deceq_eq held name {
            True ↦ Some Item (OfClass of_case (in_ranges ranges all_octets));
            False ↦ class_named name rest
          }
      }
  }

fn in_ranges (ranges : List UInt8) (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ octets;
    Cons first rest ↦
      match is_in_range ranges first {
        True ↦ Cons UInt8 first (in_ranges ranges rest);
        False ↦ in_ranges ranges rest
      }
  }

fn is_in_range (ranges : List UInt8) (octet : UInt8) : Bool =
  match ranges {
    Nil ↦ False;
    Cons low more ↦
      match more {
        Nil ↦ False;
        Cons high rest ↦
          match is_between low high octet {
            True ↦ True;
            False ↦ is_in_range rest octet
          }
      }
  }

fn is_between (low : UInt8) (high : UInt8) (octet : UInt8) : Bool =
  bool_and
    (leq_int (uint8_to_int low) (uint8_to_int octet))
    (leq_int (uint8_to_int octet) (uint8_to_int high))

const halves : List Int =
  Cons Int 128
  (Cons Int 64
  (Cons Int 32
  (Cons Int 16
  (Cons Int 8
  (Cons Int 4
  (Cons Int 2
  (Cons Int 1
  (Nil Int))))))))

const all_octets : List UInt8 = octets_from halves 0

fn octets_from (halves : List Int) (low : Int) : List UInt8 =
  match halves {
    Nil ↦ Cons UInt8 (int_to_uint8_raw low) (Nil UInt8);
    Cons half finer ↦
      list_append UInt8 (octets_from finer low) (octets_from finer (add_int low half))
  }
```

## What the sets ask for

Whatever the options, what the tool does is four lists: the octets to delete,
the octets to change and what each becomes, and the octets of which a run is
written once. A list that a command has no use for is empty.

The sets are read in order, and the first fault gives the message. After both, a
set of more than 2^64 - 2 places is refused, as in GNU.

```ken
-- The octets to delete, those to change and what each becomes, and those of which a run is
-- written once.
data Job = MkJob (List UInt8) (List UInt8) (List UInt8) (List UInt8)

fn job_of (command : Command) : Warned (Result Bytes Job) =
  match command {
    MkCommand options first second ↦
      match marks_of (bytes_to_list first) {
        MkWarned early marks ↦
          match items_of Zero marks {
            Err problem ↦ MkWarned (Result Bytes Job) early (Err Bytes Job problem);
            Ok one ↦
              match second {
                None ↦ MkWarned (Result Bytes Job) early (job_of_one options one);
                Some text ↦
                  match marks_of (bytes_to_list text) {
                    MkWarned late others ↦
                      MkWarned
                        (Result Bytes Job)
                        (list_append Bytes early late)
                        (match items_of Zero others {
                          Err problem ↦ Err Bytes Job problem;
                          Ok two ↦ job_of_two options one two
                        })
                  }
              }
          }
      }
  }

fn job_of_one (options : Options) (one : List Item) : Result Bytes Job =
  match problem_of_one one {
    Some problem ↦ Err Bytes Job problem;
    None ↦
      match options {
        MkOptions complement delete _ _ ↦
          let set : List UInt8 =
            taken_octets complement one
          in
            Ok
              Bytes
              Job
              (match delete {
                True ↦ MkJob set (Nil UInt8) (Nil UInt8) (Nil UInt8);
                False ↦ MkJob (Nil UInt8) (Nil UInt8) (Nil UInt8) set
              })
      }
  }

fn job_of_two (options : Options) (one : List Item) (two : List Item) : Result Bytes Job =
  match problem_of_one one {
    Some problem ↦ Err Bytes Job problem;
    None ↦
      match problem_of_two two {
        Some problem ↦ Err Bytes Job problem;
        None ↦
          match options {
            MkOptions complement delete squeeze truncate ↦
              match delete {
                True ↦
                  match leq_int 1 (fillings two) {
                    True ↦
                      Err
                        Bytes
                        Job
                        b"the [c*] construct may appear in string2 only when translating";
                    False ↦
                      Ok
                        Bytes
                        Job
                        (MkJob
                          (taken_octets complement one)
                          (Nil UInt8)
                          (Nil UInt8)
                          (octets_in (stretches 0 two)))
                  };
                False ↦ translating complement squeeze truncate one two
              }
          }
      }
  }

fn first_problem (first : Option Bytes) (second : Option Bytes) : Option Bytes =
  match first {
    Some _ ↦ first;
    None ↦ second
  }

fn problem_of_one (one : List Item) : Option Bytes =
  first_problem
    (too_many one)
    (match leq_int 1 (fillings one) {
      True ↦ Some Bytes b"the [c*] repeat construct may not appear in string1";
      False ↦ None Bytes
    })

fn problem_of_two (two : List Item) : Option Bytes =
  first_problem
    (too_many two)
    (match leq_int 2 (fillings two) {
      True ↦ Some Bytes b"only one [c*] repeat construct may appear in string2";
      False ↦ None Bytes
    })

fn too_many (items : List Item) : Option Bytes =
  match leq_int (places_in 0 items) largest {
    True ↦ None Bytes;
    False ↦ Some Bytes b"too many characters in set"
  }

fn fillings (items : List Item) : Int =
  match items {
    Nil ↦ 0;
    Cons first rest ↦
      match first {
        Filling _ ↦ add_int 1 (fillings rest);
        Single _ ↦ fillings rest;
        Span _ _ ↦ fillings rest;
        OfClass _ _ ↦ fillings rest;
        Alike _ ↦ fillings rest;
        Repeated _ _ ↦ fillings rest
      }
  }

-- The number of places, where `[c*]` takes `fill`.
fn places_in (fill : Int) (items : List Item) : Int =
  match items {
    Nil ↦ 0;
    Cons first rest ↦ add_int (places_of fill first) (places_in fill rest)
  }

fn places_of (fill : Int) (item : Item) : Int =
  match item {
    Single _ ↦ 1;
    Span low high ↦ add_int 1 (sub_int (uint8_to_int high) (uint8_to_int low));
    OfClass _ octets ↦ count_octets octets;
    Alike _ ↦ 1;
    Repeated _ count ↦ count;
    Filling _ ↦ fill
  }

fn count_octets (octets : List UInt8) : Int =
  match octets {
    Nil ↦ 0;
    Cons _ rest ↦ add_int 1 (count_octets rest)
  }

-- SET1, or the octets that are not in it in ascending order.
fn taken_octets (complement : Bool) (one : List Item) : List UInt8 =
  let set : List UInt8 =
    octets_in (stretches 0 one)
  in
    match complement {
      False ↦ set;
      True ↦ delete_list set all_octets
    }
```

## Which octet becomes which

A place in a set can be repeated 2^64 - 2 times, so the places are not written
out. A `Stretch` is one octet at some places in a row, and `changes` walks the
stretches of both sets together. Of one stretch in SET1 only the last place
counts, because the last place of an octet decides. So a long repeat costs
nothing.

Behind the end of SET2 its last octet stands. With `-t` SET1 ends there.

**The same class in both sets.** `tr 'ab[:lower:]' 'xy[:lower:]'` leaves `a`
alone and turns `b` into `y`. The last place of `b` is in the class, where it
would stay `b`. GNU passes over a class that stands beside itself, but for its
first octet, and so does `mapped_stretches`.

```ken
-- An octet, or none, at so many places in a row.
data Stretch = MkStretch (Option UInt8) Int

fn stretches (fill : Int) (items : List Item) : List Stretch =
  match items {
    Nil ↦ Nil Stretch;
    Cons first rest ↦ list_append Stretch (stretches_of fill first) (stretches fill rest)
  }

fn once (octet : UInt8) : Stretch = MkStretch (Some UInt8 octet) 1

fn stretches_of (fill : Int) (item : Item) : List Stretch =
  match item {
    Single octet ↦ Cons Stretch (once octet) (Nil Stretch);
    Span low high ↦
      map
        UInt8
        Stretch
        once
        (in_ranges (Cons UInt8 low (Cons UInt8 high (Nil UInt8))) all_octets);
    OfClass _ octets ↦ map UInt8 Stretch once octets;
    Alike octet ↦ Cons Stretch (once octet) (Nil Stretch);
    Repeated octet count ↦ Cons Stretch (MkStretch (Some UInt8 octet) count) (Nil Stretch);
    Filling octet ↦
      match leq_int 1 fill {
        True ↦ Cons Stretch (MkStretch (Some UInt8 octet) fill) (Nil Stretch);
        False ↦ Nil Stretch
      }
  }

fn octets_in (set : List Stretch) : List UInt8 =
  match set {
    Nil ↦ Nil UInt8;
    Cons first rest ↦
      match first {
        MkStretch octet _ ↦
          match octet {
            None ↦ octets_in rest;
            Some held ↦ Cons UInt8 held (octets_in rest)
          }
      }
  }

-- Where a class of one case starts.
data CasePlace = MkCasePlace Int Case

fn case_places (fill : Int) (place : Int) (items : List Item) : List CasePlace =
  match items {
    Nil ↦ Nil CasePlace;
    Cons first rest ↦
      let later : List CasePlace =
        case_places fill (add_int place (places_of fill first)) rest
      in
        match class_in first {
          NoClass ↦ later;
          AClass of_case ↦
            match of_case {
              None ↦ later;
              Some held ↦ Cons CasePlace (MkCasePlace place held) later
            }
        }
  }

fn case_at (place : Int) (places : List CasePlace) : Option Case =
  match places {
    Nil ↦ None Case;
    Cons first rest ↦
      match first {
        MkCasePlace held of_case ↦
          match eq_int held place {
            True ↦ Some Case of_case;
            False ↦ case_at place rest
          }
      }
  }

fn translating
      (complement : Bool) (squeeze : Bool) (truncate : Bool) (one : List Item) (two : List Item)
    : Result Bytes Job =
  let
    from : Int = places_taken complement one;
    fill : Int = at_least_zero (sub_int from (places_in 0 two))
  in
    match problem_of_pair complement truncate from fill one two {
      Some problem ↦ Err Bytes Job problem;
      None ↦
        Ok
          Bytes
          Job
          (job_of_changes
            (changes
              truncate
              (taken_stretches complement (case_places fill 0 two) one)
              (stretches fill two)
              (last_octet (stretches fill two)))
            (match squeeze {
              False ↦ Nil UInt8;
              True ↦ octets_in (stretches fill two)
            }))
    }

fn job_of_changes (pairs : List Change) (once : List UInt8) : Job =
  MkJob (Nil UInt8) (map Change UInt8 changed pairs) (map Change UInt8 changed_to pairs) once

fn places_taken (complement : Bool) (one : List Item) : Int =
  match complement {
    False ↦ places_in 0 one;
    True ↦ count_octets (taken_octets True one)
  }

fn taken_stretches
      (complement : Bool) (other : List CasePlace) (one : List Item)
    : List Stretch =
  match complement {
    True ↦ map UInt8 Stretch once (taken_octets True one);
    False ↦ mapped_stretches 0 other one
  }

fn problem_of_pair
      (complement : Bool)
      (truncate : Bool)
      (from : Int)
      (fill : Int)
      (one : List Item)
      (two : List Item)
    : Option Bytes =
  first_problem
    (problem_of_items two)
    (first_problem
      (problem_of_cases complement from fill one two)
      (first_problem
        (problem_of_length truncate from (places_in fill two) two)
        (problem_of_complement complement truncate from fill one two)))

-- As `stretches`, but where the same class stands in SET2, only its first octet counts.
fn mapped_stretches (place : Int) (other : List CasePlace) (one : List Item) : List Stretch =
  match one {
    Nil ↦ Nil Stretch;
    Cons first rest ↦
      let later : List Stretch =
        mapped_stretches (add_int place (places_of 0 first)) other rest
      in
        list_append
          Stretch
          (match is_same_class first (case_at place other) {
            False ↦ stretches_of 0 first;
            True ↦ first_only (stretches_of 0 first)
          })
          later
  }

fn is_same_class (item : Item) (other : Option Case) : Bool =
  match class_in item {
    NoClass ↦ False;
    AClass of_case ↦
      match of_case {
        None ↦ False;
        Some one ↦
          match other {
            None ↦ False;
            Some two ↦ same_case one two
          }
      }
  }

fn same_case (one : Case) (two : Case) : Bool =
  match one {
    Upper ↦
      match two {
        Upper ↦ True;
        Lower ↦ False
      };
    Lower ↦
      match two {
        Upper ↦ False;
        Lower ↦ True
      }
  }

fn first_only (set : List Stretch) : List Stretch =
  match set {
    Nil ↦ Nil Stretch;
    Cons first rest ↦
      Cons Stretch first
      (Cons Stretch (MkStretch (None UInt8) (count_octets (octets_in rest)))
      (Nil Stretch))
  }

-- An octet of SET1 and what it becomes.
data Change = MkChange UInt8 UInt8

fn changed (change : Change) : UInt8 =
  match change {
    MkChange octet _ ↦ octet
  }

fn changed_to (change : Change) : UInt8 =
  match change {
    MkChange _ octet ↦ octet
  }

fn last_octet (set : List Stretch) : UInt8 =
  match set {
    Nil ↦ 0;
    Cons first rest ↦
      match rest {
        Nil ↦ octet_or 0 first;
        Cons _ _ ↦ last_octet rest
      }
  }

fn octet_or (other : UInt8) (stretch : Stretch) : UInt8 =
  match stretch {
    MkStretch octet _ ↦
      match octet {
        None ↦ other;
        Some held ↦ held
      }
  }

-- Walks both sets together. Of a stretch in SET1 only the last place counts. Behind the
-- end of SET2 its last octet stands, unless SET1 is cut there.
fn changes
      (truncate : Bool) (one : List Stretch) (two : List Stretch) (last : UInt8)
    : List Change =
  match one {
    Nil ↦ Nil Change;
    Cons first rest ↦
      match bool_and truncate (is_empty two) {
        True ↦ Nil Change;
        False ↦
          match first {
            MkStretch octet count ↦
              let
                there : List Stretch = without_places (sub_int count 1) two;
                later : List Change = changes truncate rest (without_places 1 there) last
              in
                match octet {
                  None ↦ later;
                  Some held ↦ Cons Change (MkChange held (first_or last there)) later
                }
          }
      }
  }

fn is_empty (set : List Stretch) : Bool =
  match set {
    Nil ↦ True;
    Cons _ _ ↦ False
  }

fn first_or (last : UInt8) (set : List Stretch) : UInt8 =
  match set {
    Nil ↦ last;
    Cons first _ ↦ octet_or last first
  }

fn without_places (count : Int) (set : List Stretch) : List Stretch =
  match set {
    Nil ↦ set;
    Cons first rest ↦
      match first {
        MkStretch octet places ↦
          match leq_int places count {
            True ↦ without_places (sub_int count places) rest;
            False ↦ Cons Stretch (MkStretch octet (sub_int places count)) rest
          }
      }
  }
```

## What a pair of sets may not hold

These rules hold when translating, and their order decides which message comes.

- SET2 has no `[=c=]`, and no class but `[:lower:]` and `[:upper:]`. Each of
  these must stand where one of the two starts in SET1, unless that is behind
  the end of SET1.
- Without `-t`, a shorter SET2 is not empty and does not end in a class.
- With `-c` and a class in SET1, SET2 gives the same octet for every place.

```ken
fn problem_of_items (two : List Item) : Option Bytes =
  match any_item is_alike two {
    True ↦ Some Bytes b"[=c=] expressions may not appear in string2 when translating";
    False ↦
      match any_item is_other_class two {
        True ↦
          Some
            Bytes
            (bytes_concat
              b"when translating, the only character classes that may appear in\n"
              b"string2 are 'upper' and 'lower'");
        False ↦ None Bytes
      }
  }

fn any_item (test : Item → Bool) (items : List Item) : Bool =
  match items {
    Nil ↦ False;
    Cons first rest ↦
      match test first {
        True ↦ True;
        False ↦ any_item test rest
      }
  }

fn is_alike (item : Item) : Bool =
  match item {
    Alike _ ↦ True;
    Single _ ↦ False;
    Span _ _ ↦ False;
    OfClass _ _ ↦ False;
    Repeated _ _ ↦ False;
    Filling _ ↦ False
  }

-- Whether an item is a class, and which case it is of.
data ClassOf = NoClass | AClass (Option Case)

fn class_in (item : Item) : ClassOf =
  match item {
    OfClass of_case _ ↦ AClass of_case;
    Single _ ↦ NoClass;
    Span _ _ ↦ NoClass;
    Alike _ ↦ NoClass;
    Repeated _ _ ↦ NoClass;
    Filling _ ↦ NoClass
  }

fn is_other_class (item : Item) : Bool =
  match class_in item {
    NoClass ↦ False;
    AClass of_case ↦
      match of_case {
        None ↦ True;
        Some _ ↦ False
      }
  }

fn is_class (item : Item) : Bool =
  match class_in item {
    NoClass ↦ False;
    AClass _ ↦ True
  }

fn problem_of_cases
      (complement : Bool) (from : Int) (fill : Int) (one : List Item) (two : List Item)
    : Option Bytes =
  match complement {
    True ↦ None Bytes;
    False ↦
      match are_aligned from (case_places 0 0 one) (case_places fill 0 two) {
        True ↦ None Bytes;
        False ↦ Some Bytes b"misaligned [:upper:] and/or [:lower:] construct"
      }
  }

fn problem_of_length
      (truncate : Bool) (from : Int) (there : Int) (two : List Item)
    : Option Bytes =
  match bool_or truncate (leq_int from there) {
    True ↦ None Bytes;
    False ↦
      match leq_int there 0 {
        True ↦ Some Bytes b"when not truncating set1, string2 must be non-empty";
        False ↦
          match ends_in_class two {
            False ↦ None Bytes;
            True ↦
              Some
                Bytes
                (bytes_concat
                  b"when translating with string1 longer than string2,\n"
                  b"the latter string must not end with a character class")
          }
      }
  }

fn problem_of_complement
      (complement : Bool)
      (truncate : Bool)
      (from : Int)
      (fill : Int)
      (one : List Item)
      (two : List Item)
    : Option Bytes =
  match bool_and complement (any_item is_class one) {
    False ↦ None Bytes;
    True ↦
      match bool_and
        (fits truncate from (places_in fill two))
        (are_one_octet (octets_in (stretches fill two))) {
        True ↦ None Bytes;
        False ↦
          Some
            Bytes
            (bytes_concat
              b"when translating with complemented character classes,\n"
              b"string2 must map all characters in the domain to one")
      }
  }

-- Whether SET2 is as long as SET1, once it is made longer where that is done.
fn fits (truncate : Bool) (from : Int) (there : Int) : Bool =
  match truncate {
    True ↦ eq_int there from;
    False ↦ leq_int there from
  }

fn at_least_zero (number : Int) : Int =
  match leq_int 0 number {
    True ↦ number;
    False ↦ 0
  }

-- Each class of one case in SET2 stands where one starts in SET1, unless it stands behind
-- the end of SET1.
fn are_aligned (end : Int) (one : List CasePlace) (two : List CasePlace) : Bool =
  match two {
    Nil ↦ True;
    Cons first rest ↦
      match first {
        MkCasePlace place _ ↦
          match leq_int place end {
            False ↦ are_aligned end one rest;
            True ↦
              match case_at place one {
                None ↦ False;
                Some _ ↦ are_aligned end one rest
              }
          }
      }
  }

fn ends_in_class (items : List Item) : Bool =
  match items {
    Nil ↦ False;
    Cons first rest ↦
      match rest {
        Nil ↦ is_class first;
        Cons _ _ ↦ ends_in_class rest
      }
  }

fn are_one_octet (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ True;
    Cons first rest ↦
      match rest {
        Nil ↦ True;
        Cons next _ ↦
          match uint8_deceq_eq first next {
            True ↦ are_one_octet rest;
            False ↦ False
          }
      }
  }
```

## One octet at a time

A `Fate` says what becomes of an octet: it is dropped, or an octet is written.
The second says too whether a run of it is written once. `fate_of` asks the
lists, and that takes longer the longer they are. So the tool asks it once for
each of the 256 octets and keeps the answers in a table of
`Data.Binary.OctetTable`.

`pass` goes over a text with some `fates`. It carries the last octet written,
which is all that squeezing needs.

```ken
data Fate = Dropped | Written UInt8 Bool

fn fate_of
      (gone : List UInt8)
      (from : List UInt8)
      (to : List UInt8)
      (once : List UInt8)
      (octet : UInt8)
    : Fate =
  fate (byte_member gone octet) once (translate_byte from to octet)

fn fate (is_gone : Bool) (once : List UInt8) (octet : UInt8) : Fate =
  match is_gone {
    True ↦ Dropped;
    False ↦ Written octet (byte_member once octet)
  }

fn repeats (last : SqueezeState) (octet : UInt8) (once : Bool) : Bool =
  match last {
    MkSqueezeState before ↦
      match before {
        None ↦ False;
        Some y ↦
          match eq_int (uint8_to_int y) (uint8_to_int octet) {
            True ↦ once;
            False ↦ False
          }
      }
  }

fn pass (fates : UInt8 → Fate) (last : SqueezeState) (xs : List UInt8) : SqueezeStep =
  match xs {
    Nil ↦ MkSqueezeStep (Nil UInt8) last;
    Cons x rest ↦
      match fates x {
        Dropped ↦ pass fates last rest;
        Written y once ↦
          match repeats last y once {
            True ↦ pass fates last rest;
            False ↦ with_octet y (pass fates (MkSqueezeState (Some UInt8 y)) rest)
          }
      }
  }

fn with_octet (y : UInt8) (later : SqueezeStep) : SqueezeStep =
  match later {
    MkSqueezeStep octets last ↦ MkSqueezeStep (Cons UInt8 y octets) last
  }
```

## The same as three steps

`the_table_does_it` says that one pass with the table writes what the functions
of `Data.Text.Translate` give in turn: `delete_list`, then `translate_list`,
then `squeeze_step`. It also leaves the same last octet. The laws of that
package therefore hold for what this tool writes.

The proof goes octet by octet. Each lemma gets the answer of one test as an
argument and looks at both its values.

```ken
fn wanted
      (gone : List UInt8)
      (from : List UInt8)
      (to : List UInt8)
      (once : List UInt8)
      (last : SqueezeState)
      (xs : List UInt8)
    : SqueezeStep =
  squeeze_step once last (translate_list from to (delete_list gone xs))

fn after_fate
      (fates : UInt8 → Fate) (last : SqueezeState) (rest : List UInt8) (f : Fate)
    : SqueezeStep =
  match f {
    Dropped ↦ pass fates last rest;
    Written y once ↦ after_test fates last rest y (repeats last y once)
  }

fn after_test
      (fates : UInt8 → Fate)
      (last : SqueezeState)
      (rest : List UInt8)
      (y : UInt8)
      (again : Bool)
    : SqueezeStep =
  match again {
    True ↦ pass fates last rest;
    False ↦ with_octet y (pass fates (MkSqueezeState (Some UInt8 y)) rest)
  }

theorem pass_is_the_three_steps
      (gone : List UInt8)
      (from : List UInt8)
      (to : List UInt8)
      (once : List UInt8)
      (fates : UInt8 → Fate)
      (agree : (o : UInt8) → Equal Fate (fates o) (fate_of gone from to once o))
      (last : SqueezeState)
      (xs : List UInt8)
    : Equal SqueezeStep (pass fates last xs) (wanted gone from to once last xs) =
  match xs {
    Nil ↦ Refl;
    Cons x rest ↦
      trans
        SqueezeStep
        (after_fate fates last rest (fates x))
        (after_fate fates last rest (fate_of gone from to once x))
        (wanted gone from to once last (Cons UInt8 x rest))
        (cong
          Fate
          SqueezeStep
          (fates x)
          (fate_of gone from to once x)
          (after_fate fates last rest)
          (agree x))
        (by_gone
          gone
          from
          to
          once
          fates
          agree
          last
          x
          rest
          (byte_member gone x)
          (λl. pass_is_the_three_steps gone from to once fates agree l rest))
  }

fn kept (gone : Bool) (x : UInt8) (later : List UInt8) : List UInt8 =
  match gone {
    True ↦ later;
    False ↦ Cons UInt8 x later
  }

fn kept_if (stays : Bool) (x : UInt8) (later : List UInt8) : List UInt8 =
  match stays {
    True ↦ Cons UInt8 x later;
    False ↦ later
  }

theorem by_gone
      (gone : List UInt8)
      (from : List UInt8)
      (to : List UInt8)
      (once : List UInt8)
      (fates : UInt8 → Fate)
      (agree : (o : UInt8) → Equal Fate (fates o) (fate_of gone from to once o))
      (last : SqueezeState)
      (x : UInt8)
      (rest : List UInt8)
      (is_gone : Bool)
      (smaller : (l : SqueezeState)
        → Equal
        SqueezeStep
        (pass fates l rest)
        (wanted gone from to once l rest))
    : Equal SqueezeStep
        (after_fate fates last rest (fate is_gone once (translate_byte from to x)))
        (squeeze_step
          once
          last
          (translate_list from to (kept_if (bool_not is_gone) x (delete_list gone rest)))) =
  match is_gone {
    True ↦ smaller last;
    False ↦
      by_repeat
        once
        (translate_list from to (delete_list gone rest))
        fates
        last
        rest
        (translate_byte from to x)
        smaller
  }

fn step_after
      (once : List UInt8) (last : SqueezeState) (y : UInt8) (later : List UInt8) (again : Bool)
    : SqueezeStep =
  match again {
    True ↦ squeeze_step once last later;
    False ↦ with_octet y (squeeze_step once (MkSqueezeState (Some UInt8 y)) later)
  }

theorem by_repeat
      (once : List UInt8)
      (later : List UInt8)
      (fates : UInt8 → Fate)
      (last : SqueezeState)
      (rest : List UInt8)
      (y : UInt8)
      (smaller : (l : SqueezeState)
        → Equal
        SqueezeStep
        (pass fates l rest)
        (squeeze_step once l later))
    : Equal SqueezeStep
        (after_test fates last rest y (repeats last y (byte_member once y)))
        (squeeze_step once last (Cons UInt8 y later)) =
  trans
    SqueezeStep
    (after_test fates last rest y (repeats last y (byte_member once y)))
    (step_after once last y later (repeats last y (byte_member once y)))
    (squeeze_step once last (Cons UInt8 y later))
    (by_test once later fates last rest y smaller (repeats last y (byte_member once y)))
    (one_more once last y later)

theorem by_test
      (once : List UInt8)
      (later : List UInt8)
      (fates : UInt8 → Fate)
      (last : SqueezeState)
      (rest : List UInt8)
      (y : UInt8)
      (smaller : (l : SqueezeState)
        → Equal
        SqueezeStep
        (pass fates l rest)
        (squeeze_step once l later))
      (again : Bool)
    : Equal SqueezeStep
        (after_test fates last rest y again)
        (step_after once last y later again) =
  match again {
    True ↦ smaller last;
    False ↦
      cong
        SqueezeStep
        SqueezeStep
        (pass fates (MkSqueezeState (Some UInt8 y)) rest)
        (squeeze_step once (MkSqueezeState (Some UInt8 y)) later)
        (with_octet y)
        (smaller (MkSqueezeState (Some UInt8 y)))
  }

fn octets_of (step : SqueezeStep) : List UInt8 =
  match step {
    MkSqueezeStep octets _ ↦ octets
  }

fn last_of (step : SqueezeStep) : SqueezeState =
  match step {
    MkSqueezeStep _ last ↦ last
  }

fn state_after (again : Bool) (last : SqueezeState) (y : UInt8) : SqueezeState =
  match again {
    True ↦ last;
    False ↦ MkSqueezeState (Some UInt8 y)
  }

-- The catalog's step for one more octet, by what its test gives.
fn as_the_catalog
      (once : List UInt8) (last : SqueezeState) (y : UInt8) (later : List UInt8) (again : Bool)
    : SqueezeStep =
  MkSqueezeStep
    (kept again y (octets_of (squeeze_step once (state_after again last y) later)))
    (last_of (squeeze_step once (state_after again last y) later))

theorem same_by_test
      (once : List UInt8) (last : SqueezeState) (y : UInt8) (later : List UInt8) (again : Bool)
    : Equal SqueezeStep
        (step_after once last y later again)
        (as_the_catalog once last y later again) =
  match again {
    True ↦ Refl;
    False ↦ Refl
  }

theorem one_more
      (once : List UInt8) (last : SqueezeState) (y : UInt8) (later : List UInt8)
    : Equal SqueezeStep
        (step_after once last y later (repeats last y (byte_member once y)))
        (squeeze_step once last (Cons UInt8 y later)) =
  same_by_test once last y later (repeats last y (byte_member once y))

theorem the_table_does_it
      (gone : List UInt8)
      (from : List UInt8)
      (to : List UInt8)
      (once : List UInt8)
      (last : SqueezeState)
      (xs : List UInt8)
    : Equal SqueezeStep
        (pass
          (octet_value
            Fate
            (fate_of gone from to once)
            (octet_table Fate (fate_of gone from to once)))
          last
          xs)
        (squeeze_step once last (translate_list from to (delete_list gone xs))) =
  pass_is_the_three_steps
    gone
    from
    to
    once
    (octet_value
      Fate
      (fate_of gone from to once)
      (octet_table Fate (fate_of gone from to once)))
    ((proof agrees for octet_value) Fate (fate_of gone from to once))
    last
    xs
```

## Where the reads split does not show

`reads_do_not_show` is about any number of reads. The tool passes over chunk
after chunk and hands the last octet written from one to the next. That writes
what one pass over the whole input gives, for any fates and from any state.

```ken
-- What the chunks give in turn.
fn written_by_chunks
      (fates : UInt8 → Fate) (last : SqueezeState) (chunks : List (List UInt8))
    : List UInt8 =
  match chunks {
    Nil ↦ Nil UInt8;
    Cons chunk later ↦
      list_append
        UInt8
        (octets_of (pass fates last chunk))
        (written_by_chunks fates (last_of (pass fates last chunk)) later)
  }

fn all_of (chunks : List (List UInt8)) : List UInt8 =
  match chunks {
    Nil ↦ Nil UInt8;
    Cons chunk later ↦ list_append UInt8 chunk (all_of later)
  }

theorem reads_do_not_show
      (fates : UInt8 → Fate) (last : SqueezeState) (chunks : List (List UInt8))
    : Equal
        (List UInt8)
        (written_by_chunks fates last chunks)
        (octets_of (pass fates last (all_of chunks))) =
  match chunks {
    Nil ↦ Proved;
    Cons chunk later ↦
      trans
        (List UInt8)
        (list_append
          UInt8
          (octets_of (pass fates last chunk))
          (written_by_chunks fates (last_of (pass fates last chunk)) later))
        (list_append
          UInt8
          (octets_of (pass fates last chunk))
          (octets_of (pass fates (last_of (pass fates last chunk)) (all_of later))))
        (octets_of (pass fates last (list_append UInt8 chunk (all_of later))))
        (cong
          (List UInt8)
          (List UInt8)
          (written_by_chunks fates (last_of (pass fates last chunk)) later)
          (octets_of (pass fates (last_of (pass fates last chunk)) (all_of later)))
          (list_append UInt8 (octets_of (pass fates last chunk)))
          (reads_do_not_show fates (last_of (pass fates last chunk)) later))
        (two_passes fates chunk (all_of later) last)
  }

-- What one pass and a second one behind it write.
fn both_written (fates : UInt8 → Fate) (first : SqueezeStep) (text : List UInt8) : List UInt8 =
  list_append UInt8 (octets_of first) (octets_of (pass fates (last_of first) text))

theorem two_passes
      (fates : UInt8 → Fate) (a : List UInt8) (b : List UInt8) (last : SqueezeState)
    : Equal
        (List UInt8)
        (both_written fates (pass fates last a) b)
        (octets_of (pass fates last (list_append UInt8 a b))) =
  match a {
    Nil ↦ Refl;
    Cons octet rest ↦
      after_any_fate fates last rest b (λnext. two_passes fates rest b next) (fates octet)
  }

theorem after_any_fate
      (fates : UInt8 → Fate)
      (last : SqueezeState)
      (rest : List UInt8)
      (b : List UInt8)
      (later : (next : SqueezeState)
        → Equal
        (List UInt8)
        (both_written fates (pass fates next rest) b)
        (octets_of (pass fates next (list_append UInt8 rest b))))
      (fate : Fate)
    : Equal
        (List UInt8)
        (both_written fates (after_fate fates last rest fate) b)
        (octets_of (after_fate fates last (list_append UInt8 rest b) fate)) =
  match fate {
    Dropped ↦ later last;
    Written octet once ↦ after_any_test fates last rest b later octet (repeats last octet once)
  }

theorem after_any_test
      (fates : UInt8 → Fate)
      (last : SqueezeState)
      (rest : List UInt8)
      (b : List UInt8)
      (later : (next : SqueezeState)
        → Equal
        (List UInt8)
        (both_written fates (pass fates next rest) b)
        (octets_of (pass fates next (list_append UInt8 rest b))))
      (octet : UInt8)
      (again : Bool)
    : Equal
        (List UInt8)
        (both_written fates (after_test fates last rest octet again) b)
        (octets_of (after_test fates last (list_append UInt8 rest b) octet again)) =
  match again {
    True ↦ later last;
    False ↦
      trans
        (List UInt8)
        (both_written
          fates
          (with_octet octet (pass fates (MkSqueezeState (Some UInt8 octet)) rest))
          b)
        (Cons
          UInt8
          octet
          (octets_of
            (pass fates (MkSqueezeState (Some UInt8 octet)) (list_append UInt8 rest b))))
        (octets_of
          (with_octet
            octet
            (pass fates (MkSqueezeState (Some UInt8 octet)) (list_append UInt8 rest b))))
        (trans
          (List UInt8)
          (both_written
            fates
            (with_octet octet (pass fates (MkSqueezeState (Some UInt8 octet)) rest))
            b)
          (Cons
            UInt8
            octet
            (both_written fates (pass fates (MkSqueezeState (Some UInt8 octet)) rest) b))
          (Cons
            UInt8
            octet
            (octets_of
              (pass fates (MkSqueezeState (Some UInt8 octet)) (list_append UInt8 rest b))))
          (octet_before_both
            fates
            octet
            (pass fates (MkSqueezeState (Some UInt8 octet)) rest)
            b)
          (cong
            (List UInt8)
            (List UInt8)
            (both_written fates (pass fates (MkSqueezeState (Some UInt8 octet)) rest) b)
            (octets_of
              (pass fates (MkSqueezeState (Some UInt8 octet)) (list_append UInt8 rest b)))
            (Cons UInt8 octet)
            (later (MkSqueezeState (Some UInt8 octet)))))
        (octet_before
          octet
          (pass fates (MkSqueezeState (Some UInt8 octet)) (list_append UInt8 rest b)))
  }

theorem octet_before
      (octet : UInt8) (step : SqueezeStep)
    : Equal
        (List UInt8)
        (Cons UInt8 octet (octets_of step))
        (octets_of (with_octet octet step)) =
  match step {
    MkSqueezeStep _ _ ↦ Refl
  }

theorem octet_before_both
      (fates : UInt8 → Fate) (octet : UInt8) (step : SqueezeStep) (b : List UInt8)
    : Equal
        (List UInt8)
        (both_written fates (with_octet octet step) b)
        (Cons UInt8 octet (both_written fates step b)) =
  match step {
    MkSqueezeStep _ _ ↦ Refl
  }
```

## Reading

A chunk is at most 4096 octets. What it gives is written before the next is
read, so `tr` answers while its input is still open. `copy_turn` is one round,
and `repeat_turns` of `Capability.System.IO` repeats it up to 2^54 times.

```ken
-- The last octet written, and the record of standard output.
data Copying = MkCopying SqueezeState Output

-- How the copying ended: with the input, with a read that failed, or with standard output.
data Copied = AllCopied Output | ReadFailed Bytes | CopyHalted Halt

proc rewrite_input (job : Job) : HostIO NoAccess ExitCode visits [FS, Console] =
  match job {
    MkJob gone from to once ↦
      copy_all gone from to once (octet_table Fate (fate_of gone from to once))
  }

proc copy_all
      (gone : List UInt8)
      (from : List UInt8)
      (to : List UInt8)
      (once : List UInt8)
      (table : OctetTable Fate)
    : HostIO NoAccess ExitCode
    visits [FS, Console] =
  host_bind
    NoAccess
    (Turn Copying Copied)
    ExitCode
    (repeat_turns
      NoAccess
      Copying
      Copied
      (copy_turn gone from to once table)
      loop_doublings
      (MkCopying squeeze_start nothing_written))
    (λturn.
      match turn {
        Again _ ↦ complain b"read error: File too large";
        Done copied ↦
          match copied {
            AllCopied output ↦ finish output;
            ReadFailed reason ↦ complain (bytes_concat b"read error: " reason);
            CopyHalted halt ↦ give_up halt
          }
      })

proc copy_turn
      (gone : List UInt8)
      (from : List UInt8)
      (to : List UInt8)
      (once : List UInt8)
      (table : OctetTable Fate)
      (copying : Copying)
    : HostIO NoAccess (Turn Copying Copied)
    visits [FS, Console] =
  match copying {
    MkCopying state output ↦
      host_bind
        NoAccess
        InputChunk
        (Turn Copying Copied)
        (readStdinChunk NoAccess)
        (λobserved.
          match observed {
            InputEnd ↦
              host_pure NoAccess (Turn Copying Copied) (Done Copying Copied (AllCopied output));
            InputFailed e ↦
              host_pure
                NoAccess
                (Turn Copying Copied)
                (Done Copying Copied (ReadFailed (resource_reason e)));
            InputOctets chunk ↦
              match pass
                (octet_value Fate (fate_of gone from to once) table)
                state
                (bytes_to_list chunk) {
                MkSqueezeStep octets next ↦
                  host_bind
                    NoAccess
                    (Result Halt Output)
                    (Turn Copying Copied)
                    (put (list_to_bytes octets) output)
                    (λsent.
                      host_pure
                        NoAccess
                        (Turn Copying Copied)
                        (match sent {
                          Err halt ↦ Done Copying Copied (CopyHalted halt);
                          Ok last ↦ Again Copying Copied (MkCopying next last)
                        }))
              }
          })
  }

-- A host error has the C library's text. Every other failure is the tool's own.
fn resource_reason (failure : ResourceError) : Bytes =
  match resource_io_error failure {
    Some cause ↦ io_error_text cause;
    None ↦ b"Unrecognized error"
  }
```

## Output and messages

Text that standard output refuses is recorded as in
`Capability.System.ErrorText`, and the run goes on. The end of the run reports
the loss as `tr: write error`. GNU collects its output in 4096 octets. When more
than that is lost at once, it reports the loss and ends the run there, so the
record also counts the octets written. If the reader of a pipe has gone, the run
ends at once and nothing is printed.

```ken
data Output = MkOutput Int LostOutput

const nothing_written : Output = MkOutput 0 NoneLost

-- Why standard output ends the run.
data Halt = ReaderGone | Refused IOError

proc put
      (text : Bytes) (output : Output)
    : HostIO NoAccess (Result Halt Output)
    visits [Console] =
  match text {
    b"" ↦ host_pure NoAccess (Result Halt Output) (Ok Halt Output output);
    _ ↦
      host_bind
        NoAccess
        (Result IOError Unit)
        (Result Halt Output)
        (host_console NoAccess (Result IOError Unit) (write ConsoleStream.Stdout text))
        (λsent.
          host_pure
            NoAccess
            (Result Halt Output)
            (match output {
              MkOutput before lost ↦
                recorded (add_int before (bytes_length text)) sent (after_write sent lost)
            }))
  }

fn recorded
      (total : Int) (sent : Result IOError Unit) (lost : LostOutput)
    : Result Halt Output =
  match sent {
    Ok _ ↦ Ok Halt Output (MkOutput total lost);
    Err cause ↦
      match is_broken_pipe cause {
        True ↦ Err Halt Output ReaderGone;
        False ↦
          match leq_int total 4096 {
            True ↦ Ok Halt Output (MkOutput total lost);
            False ↦ Err Halt Output (Refused cause)
          }
      }
  }

fn is_broken_pipe (cause : IOError) : Bool =
  match io_error_errno cause {
    None ↦ False;
    Some errno ↦ eq_int errno 32
  }

proc finish (output : Output) : HostIO NoAccess ExitCode visits [Console] =
  match output {
    MkOutput _ lost ↦
      match write_error_text lost {
        Some problem ↦ complain problem;
        None ↦ host_pure NoAccess ExitCode ExitCode.Success
      }
  }

proc give_up (halt : Halt) : HostIO NoAccess ExitCode visits [Console] =
  match halt {
    ReaderGone ↦ host_pure NoAccess ExitCode (ExitCode.Failure 1);
    Refused cause ↦ complain (bytes_concat b"write error: " (io_error_text cause))
  }

proc finish_early (ending : Ending) : HostIO NoAccess ExitCode visits [Console] =
  match ending {
    Refusal problem ↦ complain problem;
    OwnText text ↦
      host_bind
        NoAccess
        (Result Halt Output)
        ExitCode
        (put text nothing_written)
        (λsent.
          match sent {
            Err halt ↦ give_up halt;
            Ok output ↦ finish output
          })
  }

proc warn_each (warnings : List Bytes) : HostIO NoAccess Unit visits [Console] =
  match warnings {
    Nil ↦ host_pure NoAccess Unit MkUnit;
    Cons first rest ↦
      host_bind NoAccess (Result IOError Unit) Unit (report first) (λ_. warn_each rest)
  }

proc report (message : Bytes) : HostIO NoAccess (Result IOError Unit) visits [Console] =
  host_console
    NoAccess
    (Result IOError Unit)
    (write ConsoleStream.Stderr (around b"tr: " message b"\n"))

proc complain (message : Bytes) : HostIO NoAccess ExitCode visits [Console] =
  host_bind
    NoAccess
    (Result IOError Unit)
    ExitCode
    (report message)
    (λ_. host_pure NoAccess ExitCode (ExitCode.Failure 1))
```

## Exit codes

- **0:** The whole input was read and all its output was written, or `--help` or
  `--version` was printed. A warning does not change this.
- **1:** An option or a set was refused, or standard input or output failed.
  Stderr says which.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. All but the last have test rows:

- **`--help` and `--version`** print this tool's own text.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool exits 1. Neither prints anything.
- **Closed standard streams.** A closed standard input is empty and a closed
  standard output takes everything, with exit 0. GNU prints
  `Bad file descriptor` and exits 1.
- **Input out of reach.** After 2^54 reads the tool prints
  `read error: File too large` and exits 1. Even if each read gives a single
  octet, that is far away: such a read took 10 ms under `ken run` and 0.012 ms
  in the native program, which makes 5 million and 6000 years. That is why this
  one has no row.

## Time and memory

Processor time of one run each with a debug build of `ken`, on a busy machine,
of 64 KiB of English text. About 12 s of each run is checking the program. Every
output equalled GNU's. The last column is the README of the tool before this
one, which walked the sets for every octet.

| Run | Time | Before |
|---|---|---|
| `tr a b` | 73 s | |
| `tr a-z A-Z` | 75 s | 486 s |
| `tr -s a-z` | 75 s | 385 s |
| `tr -d abc` | 74 s | 32 s |

An octet costs about 1 ms, whatever the sets hold. The table takes eight
comparisons, so with a set of very few octets the old way was faster: `-d abc`
took it 26 s on this machine and this text.

Making the table takes longer for longer sets, once for each run. It is hardly
seen for three octets, takes about 1 s for `a-z A-Z` and 11 s for `-c a-z X`,
where SET1 has 230 octets.

The tool holds one chunk and the table. A run on 80 KiB takes 41 KB more memory
than one on 24 KiB, as the test measures it: the reading loop keeps an old state
for each doubling of the number of reads that is not finished.

The native program that the debug build makes takes 3.6 s for `a-z A-Z` on 1 MB.

## Authoring findings

- **The tool builds natively,** in about 2.5 minutes with a debug build of `ken`
  on a busy machine. That program equals GNU in all 436 recorded rows and in
  2995 random command lines. The test's rows run it under `ken run` only.
- **A type that names a function does not build natively.** With
  `OctetTable t f` in the place of `OctetTable t`, the build stops at
  `a closure cannot cross the boundary`, also if no constructor uses `f`.
- **Eight comparisons and one doubt.** The leaf of the table is compared with
  the octet once more, and the function would be asked if they differed. That
  case never comes, and it replaces arithmetic on `Int`, for which the catalog
  has order laws only.
- **A `match` in the scrutinee of a `match`** is formatted by `ken fmt` to a
  text that does not parse, and `ken fmt` refuses to write it. The checks are
  therefore functions with names.
- **Copied code.** The option loop and the record of output follow
  `examples/cut`. No catalog package holds an option parser.
