# `printf`: write arguments under a FORMAT

`printf FORMAT [ARGUMENT]...` writes its arguments as FORMAT says, as GNU
`printf` 9.7 does with `LC_ALL=C`, except that it has no floating-point
conversions:

```sh
ken run examples/printf/printf.ken.md -- FORMAT [ARGUMENT]...
```

FORMAT holds text, backslash escapes and directives such as `%s` or `%-5d`.
It is used again while arguments remain, so `printf '%s-%s\n' a b c` writes
`a-b` and then `c-`.

## Contents

1. [The entry point](#the-entry-point)
2. [Repeating the FORMAT](#repeating-the-format)
3. [One pass](#one-pass)
4. [Finding an argument](#finding-an-argument)
5. [Width and precision](#width-and-precision)
6. [Conversions](#conversions)
7. [Messages](#messages)
8. [Writing](#writing)
9. [Exit codes](#exit-codes)
10. [Divergences from GNU](#divergences-from-gnu)
11. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS APartial`, as the other
coreutils examples do, and never uses the filesystem. It runs in the
interpreter only, because `ken native-build`
[refuses it](#authoring-findings). A pure function lists everything the run
writes, in order, and `emit` then writes it.

The tool has no options. One `--` before FORMAT is dropped, and anything else
in that place is the FORMAT, so `printf -x` writes `-x`.

```ken
program capabilities FS APartial

import Capability.Console.Text (flush, write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.ErrorText
  (LostOutput, NoneLost, after_message, after_write, write_error_text)

import Data.Collections.Derived (list_append, take)

import Data.Collections.List (length)

import Data.Numeric.Binary
  (BinNat, BinOf, BinZero, PosOne, bin_leq, bin_of_digits, bin_of_nat, bin_sub, nat_of_bin)

import Data.Numeric.Nat.Order (max)

import Data.Text.BackslashEscape
  (EscapeEnd,
    EscapeError,
    EscapeResult,
    Exhausted,
    InvalidUniversalCharacter,
    Malformed,
    MissingHexadecimal,
    MkEscapeResult,
    PrintfArgumentEscapes,
    PrintfFormatEscapes,
    Stopped,
    decode_backslash_escapes)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.PrintfFormat
  (MkPrintfDirective,
    MkPrintfFieldSpec,
    MkPrintfRead,
    PrintfAmount,
    PrintfApply,
    PrintfArgument,
    PrintfB,
    PrintfBad,
    PrintfByteField,
    PrintfC,
    PrintfCharacterTail,
    PrintfConversion,
    PrintfD,
    PrintfDecimal,
    PrintfDirective,
    PrintfExpectedNumeric,
    PrintfFieldValue,
    PrintfFixed,
    PrintfFormatError,
    PrintfI,
    PrintfInteger,
    PrintfIntegerNotice,
    PrintfIntegerOK,
    PrintfInvalidConversion,
    PrintfLowerHex,
    PrintfMinusOnly,
    PrintfNegative,
    PrintfNonNegative,
    PrintfNumericRange,
    PrintfO,
    PrintfOctal,
    PrintfPartialNumeric,
    PrintfPercent,
    PrintfPiece,
    PrintfPlusSign,
    PrintfQ,
    PrintfS,
    PrintfSignStyle,
    PrintfSignedField,
    PrintfSpaceSign,
    PrintfText,
    PrintfTextField,
    PrintfU,
    PrintfUnsignedField,
    PrintfUnsignedStyle,
    PrintfUnsupportedFloating,
    PrintfUpperHex,
    PrintfUpperX,
    PrintfX,
    read_printf_signed,
    read_printf_unsigned,
    render_printf_field,
    scan_printf_format)

import Data.Text.ShellEscape (shell_escape_operand_bytes)

import Data.Text.Translate (byte_member)

proc main
      (input : ProcessInput) (_caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [Console] =
  match input {
    MkProcessInput argv _ _ ↦ emit (events argv)
  }

-- One thing the run writes: output, a warning, or a message that makes the
-- exit code 1.
data Event = Output Bytes | Warning Bytes | Failure Bytes

fn events (argv : List Bytes) : List Event =
  match argv {
    Nil ↦ missing_operand;
    Cons first rest ↦
      match is_double_dash (bytes_to_list first) {
        False ↦ formatted first rest;
        True ↦
          match rest {
            Nil ↦ missing_operand;
            Cons format arguments ↦ formatted format arguments
          }
      }
  }

const missing_operand : List Event =
  only (Failure (t "printf: missing operand\nTry 'printf --help' for more information.\n"))

fn is_double_dash (argument : List UInt8) : Bool =
  match argument {
    Nil ↦ False;
    Cons first more ↦
      match more {
        Nil ↦ False;
        Cons second rest ↦
          match rest {
            Cons _ _ ↦ False;
            Nil ↦
              match is_dash first {
                False ↦ False;
                True ↦ is_dash second
              }
          }
      }
  }

fn is_dash (octet : UInt8) : Bool = eq_int (uint8_to_int octet) (45 : Int)

fn only (event : Event) : List Event = Cons Event event (Nil Event)

fn t (text : String) : Bytes = bytes_encode text
```

## Repeating the FORMAT

`scan_printf_format` from `Data.Text.PrintfFormat` cuts FORMAT into text and
directives. Only then are the escapes in each text decoded. The order
matters: `\045` stands for `%`, and `printf '\045s\n' a` writes `%s`, because
an escape never makes a directive.

`steps` does both once, before the first pass. A step keeps how its text
ended, so a malformed escape is reported only if the run gets that far.

```ken
data Step = Literal Bytes EscapeEnd | Convert PrintfDirective | Refuse Bytes PrintfFormatError

fn formatted (format : Bytes) (arguments : List Bytes) : List Event =
  passes arguments (steps (scan_printf_format format)) arguments

fn steps (pieces : List PrintfPiece) : List Step =
  match pieces {
    Nil ↦ Nil Step;
    Cons piece more ↦ Cons Step (step_of piece) (steps more)
  }

fn step_of (piece : PrintfPiece) : Step =
  match piece {
    PrintfText text ↦
      literal (decode_backslash_escapes PrintfFormatEscapes (list_to_bytes text));
    PrintfPercent ↦ Literal (t "%") Exhausted;
    PrintfApply directive ↦ Convert directive;
    PrintfBad spelling error ↦ Refuse (list_to_bytes spelling) error
  }

fn literal (decoded : EscapeResult) : Step =
  match decoded {
    MkEscapeResult text end ↦ Literal text end
  }
```

A pass uses up the arguments as far as the last one it read, whether a
directive took the next argument or named one by position. The next pass
starts after that one. A pass that read no argument would never use any up,
so GNU stops there and warns if arguments remain.

```ken
-- `rounds` only bounds the recursion. Each pass but the last uses up an
-- argument, so as many rounds as arguments are enough.
fn passes (rounds : List Bytes) (format : List Step) (arguments : List Bytes) : List Event =
  match pass format (MkCursor arguments arguments Zero Zero) {
    MkDone written end ↦
      list_append
        Event
        written
        (match end {
          None ↦ Nil Event;
          Some cursor ↦
            match cursor {
              MkCursor _ _ _ furthest ↦
                match drop furthest arguments {
                  Nil ↦ Nil Event;
                  Cons first more ↦
                    match furthest {
                      Zero ↦ only (excess first);
                      Suc _ ↦
                        match rounds {
                          Nil ↦ Nil Event;
                          Cons _ fewer ↦ passes fewer format (Cons Bytes first more)
                        }
                    }
                }
            }
        })
  }

fn drop (count : Nat) (arguments : List Bytes) : List Bytes =
  match count {
    Zero ↦ arguments;
    Suc fewer ↦
      match arguments {
        Nil ↦ Nil Bytes;
        Cons _ rest ↦ drop fewer rest
      }
  }

fn excess (argument : Bytes) : Event =
  Warning
    (message
      (bytes_concat
        (t "warning: ignoring excess arguments, starting with ")
        (quote_operand_bytes argument)))
```

## One pass

`Done` is what a step or a pass wrote, and where the arguments stand after
it. `None` there means that the whole run ends: at `\c`, at a malformed
escape or at a directive the tool cannot follow. What was written before that
point stays, so `printf 'a%y'` writes `a` before it reports `%y`.

```ken
data Done = MkDone (List Event) (Option Cursor)

fn pass (todo : List Step) (cursor : Cursor) : Done =
  match todo {
    Nil ↦ MkDone (Nil Event) (Some Cursor cursor);
    Cons step more ↦
      match one_step step cursor {
        MkDone written end ↦
          match end {
            None ↦ MkDone written (None Cursor);
            Some next ↦ after written (pass more next)
          }
      }
  }

fn after (earlier : List Event) (done : Done) : Done =
  match done {
    MkDone later end ↦ MkDone (list_append Event earlier later) end
  }

fn one_step (step : Step) (cursor : Cursor) : Done =
  match step {
    Literal text end ↦ decoded_text text end cursor;
    Convert directive ↦ convert directive cursor;
    Refuse spelling error ↦ stop (refusal spelling error)
  }

fn decoded_text (text : Bytes) (end : EscapeEnd) (cursor : Cursor) : Done =
  match end {
    Exhausted ↦ MkDone (only (Output text)) (Some Cursor cursor);
    Stopped ↦ MkDone (only (Output text)) (None Cursor);
    Malformed error ↦ after (only (Output text)) (stop (escape_problem error))
  }

fn stop (problem : Bytes) : Done = MkDone (only (Failure (message problem))) (None Cursor)
```

## Finding an argument

A pass starts with all the arguments that are left. `next` holds those that
no directive has taken in order yet, and `taken` counts those that were.
`furthest` is the count up to the last argument read in either way. A
position does not move `next`: `%2$s %s` reads the second argument and then
the first.

An argument that is not there is `None`. It stands for empty text or zero.
A position can have any number of digits, so it stays a `BinNat`, and the
search ends with the arguments.

```ken
-- All, next, taken and furthest.
data Cursor = MkCursor (List Bytes) (List Bytes) Nat Nat

data Fetched = MkFetched (Option Bytes) Cursor

fn fetch (position : Option (List UInt8)) (cursor : Cursor) : Fetched =
  match cursor {
    MkCursor arguments next taken furthest ↦
      match position {
        Some digits ↦
          match found_at (bin_of_digits digits) arguments Zero {
            MkFound argument count ↦
              MkFetched argument (MkCursor arguments next taken (max furthest count))
          };
        None ↦
          match next {
            Nil ↦ MkFetched (None Bytes) cursor;
            Cons argument rest ↦
              MkFetched
                (Some Bytes argument)
                (MkCursor arguments rest (Suc taken) (max furthest (Suc taken)))
          }
      }
  }

-- The argument at a position, and how many arguments there are up to it.
data Found = MkFound (Option Bytes) Nat

fn found_at (position : BinNat) (arguments : List Bytes) (passed : Nat) : Found =
  match arguments {
    Nil ↦ MkFound (None Bytes) passed;
    Cons argument rest ↦
      match bin_leq position (BinOf PosOne) {
        True ↦ MkFound (Some Bytes argument) (Suc passed);
        False ↦ found_at (bin_sub position (BinOf PosOne)) rest (Suc passed)
      }
  }
```

## Width and precision

A width or a precision is absent, written in FORMAT, or read from an argument
for a `*`. One that is read is a signed integer with the same messages as
`%d`. A negative width means its size with `-`, and a negative precision
means none.

`render_printf_field` takes both as a `Nat`, which costs memory in proportion
to its value, so a number is compared as a `BinNat` before it becomes one.
The tool refuses a width above `field_limit`, and an integer's precision above
it, with GNU's message for a number too large for it.

A text's precision needs no such limit, because one at least as long as the
text changes nothing. GNU still refuses one above 2147483647 if an argument
gave it, and takes it if FORMAT did.

```ken
data Amount = Absent | Written (List UInt8) BinNat | Given Bytes PrintfInteger

data Asked = MkAsked (List Event) Amount Cursor

fn ask (amount : Option PrintfAmount) (cursor : Cursor) : Asked =
  match amount {
    None ↦ MkAsked (Nil Event) Absent cursor;
    Some source ↦
      match source {
        PrintfFixed digits ↦ MkAsked (Nil Event) (Written digits (bin_of_digits digits)) cursor;
        PrintfArgument position ↦
          match fetch position cursor {
            MkFetched argument next ↦
              match argument {
                None ↦ MkAsked (Nil Event) (Given (t "") (PrintfNonNegative BinZero)) next;
                Some operand ↦
                  match read_printf_signed operand {
                    MkPrintfRead value notice ↦
                      MkAsked (notices operand notice) (Given operand value) next
                  }
              }
          }
      }
  }

const field_limit : BinNat = bin_of_digits (bytes_to_list b"65535")

const argument_limit : BinNat = bin_of_digits (bytes_to_list b"2147483647")

-- The columns, and whether a negative number asked for left alignment. The
-- error is the text of the refused number.
data Width = MkWidth Nat Bool

fn width_from (amount : Amount) : Result Bytes Width =
  match amount {
    Absent ↦ Ok Bytes Width (MkWidth Zero False);
    Written digits n ↦ width_within (list_to_bytes digits) n False;
    Given operand value ↦
      match value {
        PrintfNonNegative n ↦ width_within operand n False;
        PrintfNegative p ↦ width_within operand (BinOf p) True
      }
  }

fn width_within (text : Bytes) (n : BinNat) (left : Bool) : Result Bytes Width =
  match bin_leq n field_limit {
    True ↦ Ok Bytes Width (MkWidth (nat_of_bin n) left);
    False ↦ Err Bytes Width text
  }

fn precision_from (kind : PrintfConversion) (amount : Amount) : Result Bytes (Option BinNat) =
  match amount {
    Absent ↦ Ok Bytes (Option BinNat) (None BinNat);
    Written digits n ↦
      match is_integer kind {
        False ↦ Ok Bytes (Option BinNat) (Some BinNat n);
        True ↦ precision_within (list_to_bytes digits) n field_limit
      };
    Given operand value ↦
      match value {
        PrintfNegative _ ↦ Ok Bytes (Option BinNat) (None BinNat);
        PrintfNonNegative n ↦
          match is_integer kind {
            True ↦ precision_within operand n field_limit;
            False ↦ precision_within operand n argument_limit
          }
      }
  }

fn precision_within (text : Bytes) (n limit : BinNat) : Result Bytes (Option BinNat) =
  match bin_leq n limit {
    True ↦ Ok Bytes (Option BinNat) (Some BinNat n);
    False ↦ Err Bytes (Option BinNat) text
  }

fn is_integer (kind : PrintfConversion) : Bool =
  match kind {
    PrintfD ↦ True;
    PrintfI ↦ True;
    PrintfU ↦ True;
    PrintfO ↦ True;
    PrintfX ↦ True;
    PrintfUpperX ↦ True;
    PrintfC ↦ False;
    PrintfS ↦ False;
    PrintfB ↦ False;
    PrintfQ ↦ False
  }
```

## Conversions

A directive reads its width, then its precision, then its value, and each
takes the next argument unless a position names one. An invalid number is
reported and the value read so far is used. A refused width or precision
ends the run before the value is read.

```ken
fn convert (directive : PrintfDirective) (cursor : Cursor) : Done =
  match directive {
    MkPrintfDirective position flags width precision _ kind ↦
      match ask width cursor {
        MkAsked width_notices width_amount after_width ↦
          after
            width_notices
            (match width_from width_amount {
              Err text ↦
                stop (bytes_concat (t "invalid field width: ") (quote_operand_bytes text));
              Ok columns ↦
                match ask precision after_width {
                  MkAsked precision_notices precision_amount after_precision ↦
                    after
                      precision_notices
                      (match precision_from kind precision_amount {
                        Err text ↦
                          stop
                            (bytes_concat (t "invalid precision: ") (quote_operand_bytes text));
                        Ok digits ↦
                          match fetch position after_precision {
                            MkFetched argument next ↦
                              value_done kind flags columns digits argument next
                          }
                      })
                }
            })
      }
  }

fn value_done
      (kind : PrintfConversion)
      (flags : List UInt8)
      (columns : Width)
      (precision : Option BinNat)
      (argument : Option Bytes)
      (cursor : Cursor)
    : Done =
  match kind {
    PrintfD ↦ signed_done flags columns precision argument cursor;
    PrintfI ↦ signed_done flags columns precision argument cursor;
    PrintfU ↦ unsigned_done PrintfDecimal flags columns precision argument cursor;
    PrintfO ↦ unsigned_done PrintfOctal flags columns precision argument cursor;
    PrintfX ↦ unsigned_done PrintfLowerHex flags columns precision argument cursor;
    PrintfUpperX ↦ unsigned_done PrintfUpperHex flags columns precision argument cursor;
    PrintfC ↦
      going (field flags columns (None BinNat) (PrintfByteField (first_octet argument))) cursor;
    PrintfS ↦
      let octets : List UInt8 =
        bytes_to_list (or_empty argument)
      in
        going
          (field flags columns (None BinNat) (PrintfTextField (cut precision octets)))
          cursor;
    PrintfB ↦
      match decode_backslash_escapes PrintfArgumentEscapes (or_empty argument) {
        MkEscapeResult text end ↦ decoded_text text end cursor
      };
    PrintfQ ↦
      match argument {
        None ↦ MkDone (Nil Event) (Some Cursor cursor);
        Some operand ↦ going (shell_escape_operand_bytes operand) cursor
      }
  }

fn going (text : Bytes) (cursor : Cursor) : Done =
  MkDone (only (Output text)) (Some Cursor cursor)

fn signed_done
      (flags : List UInt8)
      (columns : Width)
      (precision : Option BinNat)
      (argument : Option Bytes)
      (cursor : Cursor)
    : Done =
  match argument {
    None ↦
      going
        (field flags columns precision (PrintfSignedField (PrintfNonNegative BinZero)))
        cursor;
    Some operand ↦
      match read_printf_signed operand {
        MkPrintfRead value notice ↦
          after
            (notices operand notice)
            (going (field flags columns precision (PrintfSignedField value)) cursor)
      }
  }

fn unsigned_done
      (style : PrintfUnsignedStyle)
      (flags : List UInt8)
      (columns : Width)
      (precision : Option BinNat)
      (argument : Option Bytes)
      (cursor : Cursor)
    : Done =
  match argument {
    None ↦ going (field flags columns precision (PrintfUnsignedField style BinZero)) cursor;
    Some operand ↦
      match read_printf_unsigned operand {
        MkPrintfRead value notice ↦
          after
            (notices operand notice)
            (going (field flags columns precision (PrintfUnsignedField style value)) cursor)
      }
  }

fn or_empty (argument : Option Bytes) : Bytes =
  match argument {
    None ↦ t "";
    Some operand ↦ operand
  }

fn first_octet (argument : Option Bytes) : UInt8 =
  match bytes_to_list (or_empty argument) {
    Nil ↦ (0 : UInt8);
    Cons first _ ↦ first
  }

-- A precision at least as long as the text never becomes a Nat.
fn cut (precision : Option BinNat) (octets : List UInt8) : List UInt8 =
  match precision {
    None ↦ octets;
    Some most ↦
      match bin_leq (bin_of_nat (length UInt8 octets)) most {
        True ↦ octets;
        False ↦ take UInt8 (nat_of_bin most) octets
      }
  }
```

`field` hands the resolved numbers and the flags to `render_printf_field`.
`+` wins over a space, and `-` over `0`. The other flags, `'` and `I`, change
nothing with `LC_ALL=C`.

```ken
fn field
      (flags : List UInt8)
      (columns : Width)
      (precision : Option BinNat)
      (value : PrintfFieldValue)
    : Bytes =
  match columns {
    MkWidth width negative ↦
      list_to_bytes
        (render_printf_field
          (MkPrintfFieldSpec
            width
            (match precision {
              None ↦ None Nat;
              Some n ↦ Some Nat (nat_of_bin n)
            })
            (match negative {
              True ↦ True;
              False ↦ byte_member flags (45 : UInt8)
            })
            (byte_member flags (48 : UInt8))
            (byte_member flags (35 : UInt8))
            (sign_style flags))
          value)
  }

fn sign_style (flags : List UInt8) : PrintfSignStyle =
  match byte_member flags (43 : UInt8) {
    True ↦ PrintfPlusSign;
    False ↦
      match byte_member flags (32 : UInt8) {
        True ↦ PrintfSpaceSign;
        False ↦ PrintfMinusOnly
      }
  }
```

## Messages

A number that is not all digits, or is out of range, is a failure: the run
goes on, and its exit code is 1. Text after a character constant such as
`'A` is only a warning, and GNU writes that text as it is, without quotes.

```ken
fn notices (operand : Bytes) (notice : PrintfIntegerNotice) : List Event =
  match notice {
    PrintfIntegerOK ↦ Nil Event;
    PrintfExpectedNumeric ↦ bad_number operand (t ": expected a numeric value");
    PrintfPartialNumeric ↦ bad_number operand (t ": value not completely converted");
    PrintfNumericRange ↦ bad_number operand (t ": Numerical result out of range");
    PrintfCharacterTail tail ↦
      only
        (Warning
          (message
            (bytes_concat
              (t "warning: ")
              (bytes_concat
                (list_to_bytes tail)
                (t ": character(s) following character constant have been ignored")))))
  }

fn bad_number (operand : Bytes) (problem : Bytes) : List Event =
  only (Failure (message (bytes_concat (quote_operand_bytes operand) problem)))

fn refusal (spelling : Bytes) (error : PrintfFormatError) : Bytes =
  bytes_concat
    spelling
    (match error {
      PrintfInvalidConversion ↦ t ": invalid conversion specification";
      PrintfUnsupportedFloating ↦ t ": floating-point conversions are not supported"
    })

fn escape_problem (error : EscapeError) : Bytes =
  match error {
    MissingHexadecimal ↦ t "missing hexadecimal number in escape";
    InvalidUniversalCharacter name ↦ bytes_concat (t "invalid universal character name ") name
  }

fn message (problem : Bytes) : Bytes =
  bytes_concat (t "printf: ") (bytes_concat problem (t "\n"))
```

## Writing

`sorted_events` puts output and messages apart and notes whether there was a
failure. Each stream then gets one write. `all_of` joins neighbours in pairs,
round after round, so an octet is copied once in each round and not once for
every piece after it.

```ken
-- Standard output, standard error, and whether a message was a failure.
data Report = MkReport (List Bytes) (List Bytes) Bool

fn sorted_events (all : List Event) : Report =
  match all {
    Nil ↦ MkReport (Nil Bytes) (Nil Bytes) False;
    Cons event more ↦ reported event (sorted_events more)
  }

fn reported (event : Event) (later : Report) : Report =
  match later {
    MkReport output messages failed ↦
      match event {
        Output text ↦ MkReport (Cons Bytes text output) messages failed;
        Warning text ↦ MkReport output (Cons Bytes text messages) failed;
        Failure text ↦ MkReport output (Cons Bytes text messages) True
      }
  }

fn all_of (parts : List Bytes) : Bytes =
  match parts {
    Nil ↦ t "";
    Cons first more ↦ joined more (Cons Bytes first more)
  }

-- `rounds` only bounds the recursion. It has one element fewer than `parts`,
-- which is never too few.
fn joined (rounds : List Bytes) (parts : List Bytes) : Bytes =
  match parts {
    Nil ↦ t "";
    Cons first more ↦
      match more {
        Nil ↦ first;
        Cons _ _ ↦
          match rounds {
            Nil ↦ first;
            Cons _ fewer ↦ joined fewer (paired parts)
          }
      }
  }

fn paired (parts : List Bytes) : List Bytes =
  match parts {
    Nil ↦ Nil Bytes;
    Cons first more ↦
      match more {
        Nil ↦ parts;
        Cons second rest ↦ Cons Bytes (bytes_concat first second) (paired rest)
      }
  }
```

The flush after the write finds an error that the host's buffer would
otherwise keep to itself. A message that cannot be written is dropped.

If the write fails, all output is lost. The error has a reason only if no message
came after the last output, in the order of the events. `Capability.System.ErrorText`
holds that rule, and `lost_output` applies it to one event after another.

```ken
proc emit (all : List Event) : HostIO APartial ExitCode visits [Console] =
  match sorted_events all {
    MkReport output messages failed ↦
      host_bind
        APartial
        (Result IOError Unit)
        ExitCode
        (write_output (all_of output))
        (λwritten.
          match written {
            Ok _ ↦ finish (all_of messages) failed;
            Err _ ↦
              finish
                (bytes_concat
                  (all_of messages)
                  (match write_error_text (lost_output written all NoneLost) {
                    Some problem ↦ message problem;
                    None ↦ t ""
                  }))
                True
          })
  }

fn lost_output
      (written : Result IOError Unit) (all : List Event) (output : LostOutput)
    : LostOutput =
  match all {
    Nil ↦ output;
    Cons event more ↦
      lost_output
        written
        more
        (match event {
          Output text ↦
            match eq_int (bytes_length text) 0 {
              True ↦ output;
              False ↦ after_write written output
            };
          Warning _ ↦ after_message output;
          Failure _ ↦ after_message output
        })
  }

proc write_output (text : Bytes) : HostIO APartial (Result IOError Unit) visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    (Result IOError Unit)
    (host_console APartial (Result IOError Unit) (write ConsoleStream.Stdout text))
    (λwritten.
      match written {
        Err cause ↦ host_pure APartial (Result IOError Unit) (Err IOError Unit cause);
        Ok _ ↦ host_console APartial (Result IOError Unit) (flush ConsoleStream.Stdout)
      })

proc finish (messages : Bytes) (failed : Bool) : HostIO APartial ExitCode visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    ExitCode
    (host_console APartial (Result IOError Unit) (write ConsoleStream.Stderr messages))
    (λ_.
      host_pure
        APartial
        ExitCode
        (match failed {
          True ↦ ExitCode.Failure 1;
          False ↦ ExitCode.Success
        }))
```

## Exit codes

- **0:** The output was written, with or without warnings.
- **1:** FORMAT is missing, a number was invalid or out of range, the run
  ended at an escape or a directive the tool cannot follow, or standard output
  could not be written. A message on stderr says which.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`:

- **Floating-point conversions** (`%a`, `%e`, `%f`, `%g` and their capitals)
  are refused by name, after the output before them. GNU converts the number.
- **A width above 65535**, or an integer's precision above it, is refused with
  `invalid field width` or `invalid precision`. GNU does that only above
  2147483647, and only for a number from an argument. It writes the columns or
  the digits otherwise, or fails with a write error if they are too many.
- **`\u` and `\U`** write the character's UTF-8 octets. GNU writes `\u00E9`
  for `\u00e9`, because the C locale has no such character.
- **`--help` and `--version`** as the only argument are a FORMAT like any
  other. GNU prints its help or its version there. With a second argument they
  are a FORMAT for GNU too.
- **`*` in a directive that is refused.** GNU reads the argument first, so
  `printf '%*y' x` complains about `x` and then about `%*y`. The tool only
  names the directive. The exit code is the same.
- **Order between the streams.** Output is written first and messages after
  it. GNU writes each message where it occurs, which shows if both streams go
  to the same place.
- **`POSIXLY_CORRECT`** is not read. When it is set, GNU leaves out the
  warning about text after a character constant.
- **A reader that goes away.** GNU dies of SIGPIPE. Ken ignores that signal,
  so the tool prints `printf: write error: Broken pipe` and exits 1.
- **A closed standard output** takes every write, and the exit is 0. GNU
  prints `printf: write error: Bad file descriptor` and exits 1.

## Authoring findings

- **There is no native program.** `ken native-build` worked for about 13
  minutes of processor time and then refused `passes`, a pure function:

  ```text
  error[E0079]: ken native-build: unsupported checked-core expression
  lowering for decl:native-program::passes [host_computation_argument]: the
  call argument at checked path [1, 1, 0, 11, 2] performs a HostIO
  computation when the call is made; native code cannot defer it to where
  the callee uses it
  ```

- **A refused directive keeps only its spelling.** `PrintfBad` in
  `Data.Text.PrintfFormat` does not say which `*` the directive had, so a
  client cannot read those arguments first, as GNU does.
- **A precision for text needs care.** `render_printf_field` takes it as a
  `Nat`, so `%.99999999999s` would cost memory for a number that changes
  nothing. `cut` compares it with the length of the text first.
- **The checking dominates.** A run took about 20 s of processor time, nearly
  all of it before `main` starts. Writing 1,000 numbers with `%d` added about
  15 s.
