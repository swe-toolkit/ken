# `expr`: evaluate the expression in the operands

`expr` reads its operands as one expression, prints the value and tells in its
exit code whether the value is empty or zero, as GNU `expr` 9.7 does with
`LC_ALL=C`:

```sh
ken run examples/expr/expr.ken.md -- EXPRESSION
```

Every operator, parenthesis and value is an operand of its own, so
`expr 3 + 4 '*' 2` prints 11 and `expr 3+4` prints `3+4`.

A value is text. It is a number where one is wanted, if it is decimal digits
with or without a `-` before them. Numbers may have any size. The operators,
from the loosest to the tightest, are:

| operators | value |
|---|---|
| `A \| B` | A, unless it is empty or zero; then B, or `0` if B is too |
| `A & B` | A, or `0` if A or B is empty or zero |
| `<` `<=` `=` `==` `!=` `>=` `>` | `1` or `0`, for two numbers, else for octets |
| `+` `-` | the sum or the difference |
| `*` `/` `%` | the product, the quotient toward zero or the remainder |
| `TEXT : PATTERN` | how many octets the pattern matches at the start |

All of them group to the left. A call takes the values right after its name,
and they bind tighter than any operator:

| call | value |
|---|---|
| `match TEXT PATTERN` | the same as `TEXT : PATTERN` |
| `substr TEXT START COUNT` | COUNT octets from START, which is 1 for the first |
| `index TEXT OCTETS` | where the first of any of OCTETS is, or `0` |
| `length TEXT` | how many octets |
| `+ TOKEN` | TOKEN as text, even if it is `match` or `(` |
| `( EXPRESSION )` | the value of the expression |

## Contents

1. [The entry point](#the-entry-point)
2. [Evaluation](#evaluation)
3. [Finished operands](#finished-operands)
4. [Operators](#operators)
5. [Calls](#calls)
6. [Numbers](#numbers)
7. [Empty or zero](#empty-or-zero)
8. [The exit code](#the-exit-code)
9. [Divergences from GNU](#divergences-from-gnu)
10. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS APartial`, as the other coreutils
examples do, and never uses the filesystem. `main` prints the outcome of
`evaluate` and exits with `exit_code`, which are both pure.

The patterns are read and matched by `Data.Text.BasicRegex`, whose match is
proved to be the longest one at the start of the text. The numbers are read by
`Capability.Parsing.Numeric`. This file has no matching code and no reader of
numbers of its own.

```ken
program capabilities FS APartial

import Capability.Console.Text (flush, write)

import Capability.Parsing.Numeric (numeric_argument_origin, parse_int, render_decimal)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.ErrorText (io_error_text)

import Core.Classes.LawfulClasses
  (IsTrue,
    and_cases,
    bool_and,
    bool_not,
    bool_or,
    bytes_ord_leq,
    or_left,
    or_right,
    uint8_deceq_eq,
    uint8_deceq_sound)

import Core.Logic.Transport (cong, trans)

import Data.Numeric.Nat.Arithmetic (nat_to_int)

import Data.Text.BasicRegex
  (ByteSpan,
    at_line_start,
    basic_regex,
    basic_regex_error_text,
    basic_regex_has_group,
    basic_regex_match_span)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.Translate (byte_member)

proc main
      (input : ProcessInput) (_caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [Console] =
  match input {
    MkProcessInput argv _ _ ↦ finish (evaluate argv)
  }

proc finish (outcome : Outcome) : HostIO APartial ExitCode visits [Console] =
  match outcome {
    Refusal problem ↦
      host_bind
        APartial
        (Result IOError Unit)
        ExitCode
        (report problem)
        (λ_. host_pure APartial ExitCode (exit_code outcome (None IOError)));
    Answer text ↦
      host_bind
        APartial
        (Option IOError)
        ExitCode
        (print (bytes_concat text b"\n"))
        (λunwritten.
          match unwritten {
            None ↦ host_pure APartial ExitCode (exit_code outcome unwritten);
            Some cause ↦
              host_bind
                APartial
                (Result IOError Unit)
                ExitCode
                (report (bytes_concat b"write error: " (io_error_text cause)))
                (λ_. host_pure APartial ExitCode (exit_code outcome unwritten))
          })
  }

-- Why the text could not be written, if it could not. The flush finds an error
-- that the host's buffer would otherwise keep to itself.
proc print (text : Bytes) : HostIO APartial (Option IOError) visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    (Option IOError)
    (host_console APartial (Result IOError Unit) (write ConsoleStream.Stdout text))
    (λwritten.
      match written {
        Err cause ↦ host_pure APartial (Option IOError) (Some IOError cause);
        Ok _ ↦
          host_bind
            APartial
            (Result IOError Unit)
            (Option IOError)
            (host_console APartial (Result IOError Unit) (flush ConsoleStream.Stdout))
            (λflushed.
              host_pure
                APartial
                (Option IOError)
                (match flushed {
                  Err cause ↦ Some IOError cause;
                  Ok _ ↦ None IOError
                }))
      })

proc report (problem : Bytes) : HostIO APartial (Result IOError Unit) visits [Console] =
  host_console
    APartial
    (Result IOError Unit)
    (write ConsoleStream.Stderr (bytes_concat b"expr: " (bytes_concat problem b"\n")))
```

## Evaluation

`evaluate` goes through the operands once, from left to right, and keeps what
it cannot finish yet on a stack. `walk` calls itself only on the operands that
are left, so evaluation is a total function on the operand list, with nothing
else to bound it.

At any moment the next operand is either the start of a value (`Wanting`), or
text because a `+` came before it (`Quoting`), or it must follow a value that
is complete (`Holding`). An operator that groups at least as tightly as the one
that comes next is applied before the next operand is read. So a division by
zero is reported before a syntax error to the right of it, as in GNU.

The right side of `|` and `&` is always read, and it must be well formed, but
it is evaluated only if it counts. `Decided` holds the answer that the left side
has already given. While `evaluated` is `False`, no value is used, and nothing
but the syntax can fail.

```ken
data Outcome = Answer Bytes | Refusal Bytes

data State =
  Wanting Bool (List Pending)
  | Quoting Bool (List Pending)
  | Holding Bool Bytes (List Pending)

-- What waits for a value, the last first.
data Pending =
  Parenthesis
  | Applied Operator Bytes
  | Decided Operator Bytes
  | LengthOf
  | MatchText
  | MatchPattern Bytes
  | IndexText
  | IndexOctets Bytes
  | SubstrText
  | SubstrStart Bytes
  | SubstrCount Bytes Bytes

fn evaluate (operands : List Bytes) : Outcome =
  match operands {
    Nil ↦ missing_operand;
    Cons first more ↦
      match first {
        b"--" ↦
          match more {
            Nil ↦ missing_operand;
            Cons _ _ ↦ walk at_the_start first more
          };
        _ ↦ walk at_the_start first operands
      }
  }

const at_the_start : State = Wanting True (Nil Pending)

const missing_operand : Outcome =
  Refusal b"missing operand\nTry 'expr --help' for more information."

-- `previous` is the operand before the first of `operands`.
fn walk (state : State) (previous : Bytes) (operands : List Bytes) : Outcome =
  match operands {
    Nil ↦ outcome_of (at_the_end state previous);
    Cons operand more ↦
      match step state previous operand {
        Err problem ↦ Refusal problem;
        Ok next ↦ walk next operand more
      }
  }

fn outcome_of (last : Result Bytes Bytes) : Outcome =
  match last {
    Err problem ↦ Refusal problem;
    Ok text ↦ Answer text
  }

fn step (state : State) (previous : Bytes) (operand : Bytes) : Result Bytes State =
  match state {
    Wanting evaluated stack ↦ start_value evaluated stack operand;
    Quoting evaluated stack ↦ supply evaluated operand stack;
    Holding evaluated value stack ↦
      match operator_named operand {
        Some operator ↦
          and_then
            Reduced
            State
            (reduce (tightness operator) evaluated value stack)
            (λreduced. Ok Bytes State (with_operator operator reduced));
        None ↦
          and_then
            Reduced
            State
            (reduce loosest evaluated value stack)
            (λreduced. after_value operand reduced)
      }
  }

fn at_the_end (state : State) (previous : Bytes) : Result Bytes Bytes =
  match state {
    Wanting _ _ ↦ Err Bytes Bytes (missing_argument previous);
    Quoting _ _ ↦ Err Bytes Bytes (missing_argument previous);
    Holding evaluated value stack ↦
      and_then
        Reduced
        Bytes
        (reduce loosest evaluated value stack)
        (λreduced.
          match reduced {
            MkReduced _ answer open ↦
              match open {
                Nil ↦ Ok Bytes Bytes answer;
                Cons _ _ ↦ Err Bytes Bytes (syntax_error b"expecting ')' after " previous)
              }
          })
  }

fn start_value
      (evaluated : Bool) (stack : List Pending) (operand : Bytes)
    : Result Bytes State =
  let waiting : Pending → Result Bytes State =
    λpending. Ok Bytes State (Wanting evaluated (Cons Pending pending stack))
  in
    match operand {
      b"+" ↦ Ok Bytes State (Quoting evaluated stack);
      b"(" ↦ waiting Parenthesis;
      b")" ↦ Err Bytes State (syntax_error b"unexpected " operand);
      b"length" ↦ waiting LengthOf;
      b"match" ↦ waiting MatchText;
      b"index" ↦ waiting IndexText;
      b"substr" ↦ waiting SubstrText;
      _ ↦ supply evaluated operand stack
    }

-- An operand that is no operator, after a value that nothing more can extend.
fn after_value (operand : Bytes) (reduced : Reduced) : Result Bytes State =
  match reduced {
    MkReduced evaluated value stack ↦
      match stack {
        Nil ↦ Err Bytes State (syntax_error b"unexpected argument " operand);
        Cons _ outside ↦
          match operand {
            b")" ↦ supply evaluated value outside;
            _ ↦ Err Bytes State (syntax_error b"expecting ')' instead of " operand)
          }
      }
  }

fn missing_argument (previous : Bytes) : Bytes =
  syntax_error b"missing argument after " previous

fn syntax_error (problem : Bytes) (operand : Bytes) : Bytes =
  bytes_concat b"syntax error: " (bytes_concat problem (quote_operand_bytes operand))

fn and_then
      (a : Type) (b : Type) (attempt : Result Bytes a) (next : a → Result Bytes b)
    : Result Bytes b =
  match attempt {
    Err problem ↦ Err Bytes b problem;
    Ok value ↦ next value
  }
```

## Finished operands

`supply` gives a complete value to the call that waits for it. A call that then
has all its values is itself a complete value, which the call around it may be
waiting for.

`reduce` applies the operators on top of the stack that group at least as
tightly as `level`. Operators of the same level are applied too, so they group
to the left. It stops at a parenthesis. No call can be on top there, because
`supply` has taken it.

```ken
data Reduced = MkReduced Bool Bytes (List Pending)

fn supply (evaluated : Bool) (value : Bytes) (stack : List Pending) : Result Bytes State =
  let holding : Result Bytes State =
    Ok Bytes State (Holding evaluated value stack)
  in
    match stack {
      Nil ↦ holding;
      Cons pending rest ↦
        let waiting : Pending → Result Bytes State =
          λnext. Ok Bytes State (Wanting evaluated (Cons Pending next rest))
        in
          match pending {
            Parenthesis ↦ holding;
            Applied _ _ ↦ holding;
            Decided _ _ ↦ holding;
            MatchText ↦ waiting (MatchPattern value);
            IndexText ↦ waiting (IndexOctets value);
            SubstrText ↦ waiting (SubstrStart value);
            SubstrStart text ↦ waiting (SubstrCount text value);
            LengthOf ↦ supply evaluated (when evaluated (length_of value)) rest;
            IndexOctets text ↦ supply evaluated (when evaluated (index_of text value)) rest;
            SubstrCount text start ↦
              supply evaluated (when evaluated (substring text start value)) rest;
            MatchPattern text ↦
              match matched evaluated text value {
                Err problem ↦ Err Bytes State problem;
                Ok answer ↦ supply evaluated answer rest
              }
          }
    }

fn when (evaluated : Bool) (value : Bytes) : Bytes =
  match evaluated {
    True ↦ value;
    False ↦ b""
  }

fn reduce
      (level : Int) (evaluated : Bool) (value : Bytes) (stack : List Pending)
    : Result Bytes Reduced =
  let stopped : Result Bytes Reduced =
    Ok Bytes Reduced (MkReduced evaluated value stack)
  in
    match stack {
      Nil ↦ stopped;
      Cons pending rest ↦
        match pending {
          Applied operator left ↦
            match leq_int level (tightness operator) {
              False ↦ stopped;
              True ↦
                match apply evaluated operator left value {
                  Err problem ↦ Err Bytes Reduced problem;
                  Ok answer ↦ reduce level evaluated answer rest
                }
            };
          Decided operator answer ↦
            match leq_int level (tightness operator) {
              False ↦ stopped;
              True ↦ reduce level True answer rest
            };
          Parenthesis ↦ stopped;
          LengthOf ↦ stopped;
          MatchText ↦ stopped;
          MatchPattern _ ↦ stopped;
          IndexText ↦ stopped;
          IndexOctets _ ↦ stopped;
          SubstrText ↦ stopped;
          SubstrStart _ ↦ stopped;
          SubstrCount _ _ ↦ stopped
        }
    }
```

## Operators

```ken
data Operator = OrElse | AndAlso | Compared Relation | Calculated Calculation | Matching

data Relation = Below | AtMost | Same | Different | AtLeast | Above

data Calculation = Sum | Difference | Product | Quotient | Remainder

fn operator_named (operand : Bytes) : Option Operator =
  match operand {
    b"|" ↦ Some Operator OrElse;
    b"&" ↦ Some Operator AndAlso;
    b"<" ↦ Some Operator (Compared Below);
    b"<=" ↦ Some Operator (Compared AtMost);
    b"=" ↦ Some Operator (Compared Same);
    b"==" ↦ Some Operator (Compared Same);
    b"!=" ↦ Some Operator (Compared Different);
    b">=" ↦ Some Operator (Compared AtLeast);
    b">" ↦ Some Operator (Compared Above);
    b"+" ↦ Some Operator (Calculated Sum);
    b"-" ↦ Some Operator (Calculated Difference);
    b"*" ↦ Some Operator (Calculated Product);
    b"/" ↦ Some Operator (Calculated Quotient);
    b"%" ↦ Some Operator (Calculated Remainder);
    b":" ↦ Some Operator Matching;
    _ ↦ None Operator
  }

const loosest : Int = 0

fn tightness (operator : Operator) : Int =
  match operator {
    OrElse ↦ loosest;
    AndAlso ↦ 1;
    Compared _ ↦ 2;
    Calculated calculation ↦
      match calculation {
        Sum ↦ 3;
        Difference ↦ 3;
        Product ↦ 4;
        Quotient ↦ 4;
        Remainder ↦ 4
      };
    Matching ↦ 5
  }

-- Puts an operator on the stack, with its left side or with the answer.
fn with_operator (operator : Operator) (reduced : Reduced) : State =
  match reduced {
    MkReduced evaluated left stack ↦
      let undecided : State =
        Wanting evaluated (Cons Pending (Applied operator left) stack)
      in
        match evaluated {
          False ↦ undecided;
          True ↦
            match decision operator left {
              None ↦ undecided;
              Some answer ↦ Wanting False (Cons Pending (Decided operator answer) stack)
            }
        }
  }

-- The answer, if the left side gives it alone.
fn decision (operator : Operator) (left : Bytes) : Option Bytes =
  match operator {
    OrElse ↦
      match is_null left {
        True ↦ None Bytes;
        False ↦ Some Bytes left
      };
    AndAlso ↦
      match is_null left {
        True ↦ Some Bytes b"0";
        False ↦ None Bytes
      };
    Compared _ ↦ None Bytes;
    Calculated _ ↦ None Bytes;
    Matching ↦ None Bytes
  }

fn apply
      (evaluated : Bool) (operator : Operator) (left : Bytes) (right : Bytes)
    : Result Bytes Bytes =
  match evaluated {
    False ↦ Ok Bytes Bytes b"";
    True ↦
      match operator {
        OrElse ↦ Ok Bytes Bytes (unless_null right right);
        AndAlso ↦ Ok Bytes Bytes (unless_null right left);
        Compared relation ↦ Ok Bytes Bytes (truth (related relation left right));
        Calculated calculation ↦ calculated calculation left right;
        Matching ↦ matched evaluated left right
      }
  }

fn unless_null (tested : Bytes) (value : Bytes) : Bytes =
  match is_null tested {
    True ↦ b"0";
    False ↦ value
  }

fn truth (holds : Bool) : Bytes =
  match holds {
    True ↦ b"1";
    False ↦ b"0"
  }
```

Two numbers are compared as numbers, so `5 = 05`. Anything else is compared
octet by octet, which is the order of the C locale. Either order is total, so
two questions decide all six relations.

```ken
fn related (relation : Relation) (left : Bytes) (right : Bytes) : Bool =
  match number left {
    None ↦ ordered relation (bytes_ord_leq left right) (bytes_ord_leq right left);
    Some a ↦
      match number right {
        None ↦ ordered relation (bytes_ord_leq left right) (bytes_ord_leq right left);
        Some b ↦ ordered relation (leq_int a b) (leq_int b a)
      }
  }

fn ordered (relation : Relation) (at_most : Bool) (at_least : Bool) : Bool =
  match relation {
    Below ↦ bool_not at_least;
    AtMost ↦ at_most;
    Same ↦ bool_and at_most at_least;
    Different ↦ bool_not (bool_and at_most at_least);
    AtLeast ↦ at_least;
    Above ↦ bool_not at_most
  }

fn calculated (calculation : Calculation) (left : Bytes) (right : Bytes) : Result Bytes Bytes =
  match number left {
    None ↦ Err Bytes Bytes not_a_number;
    Some a ↦
      match number right {
        None ↦ Err Bytes Bytes not_a_number;
        Some b ↦
          let answer : Int → Result Bytes Bytes =
            λvalue. Ok Bytes Bytes (decimal (bytes_concat left right) value)
          in
            match calculation {
              Sum ↦ answer (add_int a b);
              Difference ↦ answer (sub_int a b);
              Product ↦ answer (mul_int a b);
              Quotient ↦
                match b {
                  0 ↦ Err Bytes Bytes b"division by zero";
                  _ ↦ answer (div_int a b)
                };
              Remainder ↦
                match b {
                  0 ↦ Err Bytes Bytes b"division by zero";
                  _ ↦ answer (mod_int a b)
                }
            }
      }
  }

const not_a_number : Bytes = b"non-integer argument"
```

## Calls

Lengths and places count octets. `substr` gives nothing if START or COUNT is not
a number above zero, or if START is past the end.

A pattern is read first, so that a bad one keeps its own reason, and then
refused if it holds a group. For `\(` GNU prints the text that the group
matched, and `Data.Text.BasicRegex` gives only where the whole match is.

```ken
fn matched (evaluated : Bool) (text : Bytes) (pattern : Bytes) : Result Bytes Bytes =
  match evaluated {
    False ↦ Ok Bytes Bytes b"";
    True ↦
      let octets : List UInt8 =
        bytes_to_list pattern
      in
        match basic_regex octets {
          Err reason ↦ Err Bytes Bytes (basic_regex_error_text reason);
          Ok expression ↦
            match basic_regex_has_group octets {
              True ↦ Err Bytes Bytes b"Groups are not supported";
              False ↦
                match basic_regex_match_span (at_line_start expression) (bytes_to_list text) {
                  None ↦ Ok Bytes Bytes b"0";
                  Some span ↦
                    match span {
                      ByteSpan _ length ↦ Ok Bytes Bytes (small (nat_to_int length))
                    }
                }
            }
        }
  }

fn length_of (text : Bytes) : Bytes = small (bytes_length text)

fn index_of (text : Bytes) (wanted : Bytes) : Bytes =
  small (first_place (bytes_to_list wanted) 1 (bytes_to_list text))

-- `place` is where the first of `octets` is.
fn first_place (wanted : List UInt8) (place : Int) (octets : List UInt8) : Int =
  match octets {
    Nil ↦ 0;
    Cons octet more ↦
      match byte_member wanted octet {
        True ↦ place;
        False ↦ first_place wanted (add_int place 1) more
      }
  }

fn substring (text : Bytes) (start : Bytes) (count : Bytes) : Bytes =
  let
    from : Int = sub_int (above_zero start) 1;
    left : Int = sub_int (bytes_length text) from
  in
    match bool_and (leq_int 0 from) (leq_int 1 left) {
      False ↦ b"";
      True ↦ part text from (least (above_zero count) left)
    }

-- The number, or 0 if the text is not a number above zero.
fn above_zero (text : Bytes) : Int =
  match number text {
    None ↦ 0;
    Some value ↦
      match leq_int 0 value {
        True ↦ value;
        False ↦ 0
      }
  }

fn least (a : Int) (b : Int) : Int =
  match leq_int a b {
    True ↦ a;
    False ↦ b
  }

fn part (octets : Bytes) (start : Int) (length : Int) : Bytes =
  match bytes_slice octets start length {
    None ↦ octets;
    Some found ↦ found
  }
```

## Numbers

`parse_int` takes what GNU takes: decimal digits, at least one, with or without
one `-` before them. A `+` or a blank before them makes the text no number, and
so do octets that are not UTF-8.

`render_decimal` prints numbers below 10^16. A larger one is printed in parts of
sixteen digits, the last part first. `room` bounds how many parts there are, one
for each octet. Of two numbers with *m* and *n* digits, no sum, difference,
product, quotient or remainder has more than *m* + *n* digits, so the two
operands together are more room than any answer needs.

```ken
fn number (text : Bytes) : Option Int =
  match bytes_decode text {
    Err _ ↦ None Int;
    Ok characters ↦
      match parse_int (numeric_argument_origin Zero) characters {
        Err _ ↦ None Int;
        Ok value ↦ Some Int value
      }
  }

fn decimal (room : Bytes) (value : Int) : Bytes =
  match leq_int 0 value {
    True ↦ digits (bytes_to_list room) value b"";
    False ↦ bytes_concat b"-" (digits (bytes_to_list room) (sub_int 0 value) b"")
  }

fn digits (room : List UInt8) (value : Int) (later : Bytes) : Bytes =
  match leq_int rendered_below value {
    False ↦ bytes_concat (rendered value) later;
    True ↦
      match room {
        Nil ↦ bytes_concat (rendered value) later;
        Cons _ less ↦
          digits
            less
            (div_int value rendered_below)
            (bytes_concat (sixteen_digits (mod_int value rendered_below)) later)
      }
  }

-- A length or a place in an operand, which is always below 10^16.
fn small (value : Int) : Bytes = rendered value

-- 10^16, the first number that `render_decimal` does not print.
const rendered_below : Int = 10000000000000000

fn rendered (value : Int) : Bytes = bytes_encode (list_char_to_string (render_decimal value))

fn sixteen_digits (value : Int) : Bytes =
  let shown : Bytes =
    rendered value
  in
    bytes_concat (part b"0000000000000000" 0 (sub_int 16 (bytes_length shown))) shown
```

## Empty or zero

A value counts as false if it is empty, or one or more zeros, with or without a
`-` before them. `NullText` says this without a program, `is_null` decides it,
and the two theorems say that they agree. So `00` and `-0` are false, although
they are printed as they are, and `-` alone is true.

```ken
data NullText (octets : List UInt8) : Type where {
  NoOctets : Equal (List UInt8) octets (Nil UInt8) → NullText octets;
  OnlyZeros : (n : Nat) → Equal (List UInt8) octets (zeros (Suc n)) → NullText octets;
  MinusZeros :
    (n : Nat)
    → Equal (List UInt8) octets (Cons UInt8 minus_sign (zeros (Suc n)))
    → NullText octets
}

const minus_sign : UInt8 = 45

const zero_digit : UInt8 = 48

-- The digit 0, this many times.
fn zeros (n : Nat) : List UInt8 =
  match n {
    Zero ↦ Nil UInt8;
    Suc fewer ↦ Cons UInt8 zero_digit (zeros fewer)
  }

fn is_null (text : Bytes) : Bool = null_octets (bytes_to_list text)

fn null_octets (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ True;
    Cons first more ↦
      bool_or
        (zero_run (Cons UInt8 first more))
        (bool_and (uint8_deceq_eq first minus_sign) (zero_run more))
  }

-- Zeros, and at least one.
fn zero_run (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons first more ↦ bool_and (uint8_deceq_eq first zero_digit) (all_zeros more)
  }

fn all_zeros (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ True;
    Cons first more ↦ bool_and (uint8_deceq_eq first zero_digit) (all_zeros more)
  }
```

The proofs follow the three tests octet by octet. `uint8_deceq_sound` turns each
passed test into an equality, and `one_more` puts the octets together again.

```ken
theorem null_octets_sound
      (octets : List UInt8)
    : IsTrue (null_octets octets) → ‖ NullText octets ‖ =
  match octets {
    Nil ↦ λ_. trunc_intro (NoOctets (Nil UInt8) Proved);
    Cons first more ↦
      λholds.
        either_way
          (zero_run (Cons UInt8 first more))
          (bool_and (uint8_deceq_eq first minus_sign) (zero_run more))
          ‖ NullText (Cons UInt8 first more) ‖
          (λrun.
            elim_trunc
              ‖ NullText (Cons UInt8 first more) ‖
              (λfound.
                match found {
                  MkZeroRun n same ↦ trunc_intro (OnlyZeros (Cons UInt8 first more) n same)
                })
              (zero_run_sound (Cons UInt8 first more) run))
          (λrun.
            and_cases
              (uint8_deceq_eq first minus_sign)
              (zero_run more)
              ‖ NullText (Cons UInt8 first more) ‖
              run
              (λminus.
                λafter.
                  elim_trunc
                    ‖ NullText (Cons UInt8 first more) ‖
                    (λfound.
                      match found {
                        MkZeroRun n same ↦
                          trunc_intro
                            (MinusZeros
                              (Cons UInt8 first more)
                              n
                              (one_more
                                first
                                minus_sign
                                more
                                (zeros (Suc n))
                                (uint8_deceq_sound first minus_sign minus)
                                same))
                      })
                    (zero_run_sound more after)))
          holds
  }

theorem null_octets_complete
      (octets : List UInt8) (null : NullText octets)
    : IsTrue (null_octets octets) =
  match null {
    NoOctets same ↦ null_like octets (Nil UInt8) same Proved;
    OnlyZeros n same ↦
      null_like
        octets
        (zeros (Suc n))
        same
        (or_left
          (zero_run (zeros (Suc n)))
          (bool_and (uint8_deceq_eq zero_digit minus_sign) (zero_run (zeros n)))
          (zeros_are_zeros n));
    MinusZeros n same ↦
      null_like
        octets
        (Cons UInt8 minus_sign (zeros (Suc n)))
        same
        (or_right
          (zero_run (Cons UInt8 minus_sign (zeros (Suc n))))
          (bool_and (uint8_deceq_eq minus_sign minus_sign) (zero_run (zeros (Suc n))))
          (zeros_are_zeros n))
  }

theorem null_like
      (a : List UInt8) (b : List UInt8) (same : Equal (List UInt8) a b)
    : IsTrue (null_octets b) → IsTrue (null_octets a) =
  λholds.
    trans
      Bool
      (null_octets a)
      (null_octets b)
      True
      (cong (List UInt8) Bool a b null_octets same)
      holds

theorem zeros_are_zeros (n : Nat) : IsTrue (all_zeros (zeros n)) =
  match n {
    Zero ↦ Proved;
    Suc fewer ↦ zeros_are_zeros fewer
  }

data Zeros (octets : List UInt8) : Type where {
  MkZeros : (n : Nat) → Equal (List UInt8) octets (zeros n) → Zeros octets
}

data ZeroRun (octets : List UInt8) : Type where {
  MkZeroRun : (n : Nat) → Equal (List UInt8) octets (zeros (Suc n)) → ZeroRun octets
}

theorem zero_run_sound (octets : List UInt8) : IsTrue (zero_run octets) → ‖ ZeroRun octets ‖ =
  match octets {
    Nil ↦ λholds. absurd holds;
    Cons first more ↦
      λholds.
        and_cases
          (uint8_deceq_eq first zero_digit)
          (all_zeros more)
          ‖ ZeroRun (Cons UInt8 first more) ‖
          holds
          (λzero.
            λafter.
              elim_trunc
                ‖ ZeroRun (Cons UInt8 first more) ‖
                (λfound.
                  match found {
                    MkZeros n same ↦
                      trunc_intro
                        (MkZeroRun
                          (Cons UInt8 first more)
                          n
                          (one_more
                            first
                            zero_digit
                            more
                            (zeros n)
                            (uint8_deceq_sound first zero_digit zero)
                            same))
                  })
                (all_zeros_sound more after))
  }

theorem all_zeros_sound (octets : List UInt8) : IsTrue (all_zeros octets) → ‖ Zeros octets ‖ =
  match octets {
    Nil ↦ λ_. trunc_intro (MkZeros (Nil UInt8) Zero Proved);
    Cons first more ↦
      λholds.
        and_cases
          (uint8_deceq_eq first zero_digit)
          (all_zeros more)
          ‖ Zeros (Cons UInt8 first more) ‖
          holds
          (λzero.
            λafter.
              elim_trunc
                ‖ Zeros (Cons UInt8 first more) ‖
                (λfound.
                  match found {
                    MkZeros n same ↦
                      trunc_intro
                        (MkZeros
                          (Cons UInt8 first more)
                          (Suc n)
                          (one_more
                            first
                            zero_digit
                            more
                            (zeros n)
                            (uint8_deceq_sound first zero_digit zero)
                            same))
                  })
                (all_zeros_sound more after))
  }

theorem one_more
      (a : UInt8)
      (b : UInt8)
      (u : List UInt8)
      (v : List UInt8)
      (first : Equal UInt8 a b)
      (rest : Equal (List UInt8) u v)
    : Equal (List UInt8) (Cons UInt8 a u) (Cons UInt8 b v) =
  trans
    (List UInt8)
    (Cons UInt8 a u)
    (Cons UInt8 b u)
    (Cons UInt8 b v)
    (cong UInt8 (List UInt8) a b (λx. Cons UInt8 x u) first)
    (cong (List UInt8) (List UInt8) u v (λw. Cons UInt8 b w) rest)

theorem either_way
      (a : Bool) (b : Bool) (goal : Omega)
    : (IsTrue a → goal) → (IsTrue b → goal) → IsTrue (bool_or a b) → goal =
  match a {
    True ↦ λleft. λ_. λ_. left Proved;
    False ↦ λ_. λright. λholds. right holds
  }
```

## The exit code

- **0:** The value is neither empty nor zero.
- **1:** The value is empty or zero.
- **2:** The expression is refused, and stderr says why.
- **3:** The value could not be written, and stderr says why.

These are GNU's codes. `unwritten` is why standard output refused the value, if
it did.

Two theorems say when the code is 1, for every list of operands.
`exits_1_only_if_null` says that then `evaluate` gave an answer, and the answer
is a `NullText`. So no refusal and no failed write ends with 1.
`exits_1_if_null` says that such an answer, once written, always does.

```ken
fn exit_code (outcome : Outcome) (unwritten : Option IOError) : ExitCode =
  match outcome {
    Refusal _ ↦ ExitCode.Failure 2;
    Answer text ↦
      match unwritten {
        Some _ ↦ ExitCode.Failure 3;
        None ↦ answer_code (is_null text)
      }
  }

fn answer_code (null : Bool) : ExitCode =
  match null {
    True ↦ empty_or_zero;
    False ↦ ExitCode.Success
  }

const empty_or_zero : ExitCode = ExitCode.Failure 1

data NullAnswer (outcome : Outcome) : Type where {
  MkNullAnswer :
    (text : Bytes)
    → Equal Outcome outcome (Answer text)
    → NullText (bytes_to_list text)
    → NullAnswer outcome
}

theorem exits_1_only_if_null
      (operands : List Bytes) (unwritten : Option IOError)
    : Equal ExitCode (exit_code (evaluate operands) unwritten) empty_or_zero
      → ‖ NullAnswer (evaluate operands) ‖ =
  one_is_null (evaluate operands) unwritten

theorem exits_1_if_null
      (operands : List Bytes) (null : NullAnswer (evaluate operands))
    : Equal ExitCode (exit_code (evaluate operands) (None IOError)) empty_or_zero =
  null_is_one (evaluate operands) null

theorem one_is_null
      (outcome : Outcome) (unwritten : Option IOError)
    : Equal ExitCode (exit_code outcome unwritten) empty_or_zero → ‖ NullAnswer outcome ‖ =
  match outcome {
    Refusal _ ↦
      λsame.
        absurd (cong ExitCode Bool (ExitCode.Failure 2) empty_or_zero is_empty_or_zero same);
    Answer text ↦
      match unwritten {
        Some _ ↦
          λsame.
            absurd
              (cong ExitCode Bool (ExitCode.Failure 3) empty_or_zero is_empty_or_zero same);
        None ↦
          λsame.
            elim_trunc
              ‖ NullAnswer (Answer text) ‖
              (λnull. trunc_intro (MkNullAnswer (Answer text) text Refl null))
              (null_octets_sound (bytes_to_list text) (one_is_true (is_null text) same))
      }
  }

fn is_empty_or_zero (code : ExitCode) : Bool =
  match code {
    ExitCode.Success ↦ False;
    ExitCode.Failure n ↦ uint8_deceq_eq n 1
  }

theorem one_is_true
      (null : Bool)
    : Equal ExitCode (answer_code null) empty_or_zero → IsTrue null =
  match null {
    True ↦ λ_. Proved;
    False ↦
      λsame. absurd (cong ExitCode Bool ExitCode.Success empty_or_zero is_empty_or_zero same)
  }

theorem null_is_one
      (outcome : Outcome) (null : NullAnswer outcome)
    : Equal ExitCode (exit_code outcome (None IOError)) empty_or_zero =
  match null {
    MkNullAnswer text same octets ↦
      trans
        ExitCode
        (exit_code outcome (None IOError))
        (answer_code (is_null text))
        empty_or_zero
        (cong Outcome ExitCode outcome (Answer text) (λo. exit_code o (None IOError)) same)
        (cong
          Bool
          ExitCode
          (is_null text)
          True
          answer_code
          (null_octets_complete (bytes_to_list text) octets))
  }
```

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row:

- **A pattern with a group** is refused with `Groups are not supported`, whether
  or not it matches. GNU prints the text that the first group matched, so
  `abc : 'a\(.\)c'` gives `b`. The package gives only where the match is.
- **A back-reference** such as `\1` is refused with `Back-references are not
  supported`. GNU matches it, or reports `Invalid back reference` if there is no
  such group.
- **Large repeat counts in a pattern**, such as `a\{256\}`, are refused with
  `Regular expression too big`. The package stops at 255, and GNU at 32767.
- **`--help` and `--version`**, and shortened forms such as `--h`, are text like
  any other operand. As the only operand GNU takes them as options. With a
  second operand they are text for GNU too.
- **A pipe whose reader has gone.** The tool reports `write error: Broken pipe`
  and exits 3. GNU is ended by SIGPIPE.
- **A closed standard output** takes the value, and the exit code is that of the
  value. GNU reports `write error: Bad file descriptor` and exits 3.

## Authoring findings

- **The stack makes evaluation total.** With a function for each level, as the
  grammar suggests, every call would need a bound, because it returns the
  operands that are left. With the stack in the state there is one recursion on
  the operand list, one on the stack in `supply` and one in `reduce`. The checker
  accepts all three as they are.
- **Numbers of any size need a printer.** `render_decimal` stops at 10^16 and
  prints a wrong number above it without a complaint. The catalog has no printer
  of an `Int` of any size, so `decimal` prints it in parts. `csplit` does the
  same for two parts.
- **`and_then` is private.** `Data.Sums.Combinators` defines it for `Result`,
  with its laws, but exports only `is_some`. So the tool has a copy.
- **No number literal in a type.** A constructor's signature and a theorem's
  statement take a name but not `45` or `ExitCode.Failure 1`. That is why
  `minus_sign`, `zero_digit` and `empty_or_zero` exist.
- **`result` cannot name a parameter.** The checker says `UnboundName`, and not
  that the word is taken.
- **What it costs in `ken run`.** With a debug build, `1 + 1` took 18 s of
  processor time, nearly all of it for checking the packages. A sum of 1001
  numbers took 7 s more, a text of 3000 octets matched with `a*b*` 15 s more, and
  the product of two numbers of 20000 digits 17 s more.
- **There is no native program.** `ken native-build` stopped after 564 s with
  `E0079`: it says that an argument in `cells` of `Data.Text.BasicRegex` performs
  a host computation. That function is pure. The tool makes no native claim.
