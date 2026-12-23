# `sort`: order the lines of files

`sort [-nru] [FILE...]` writes the lines of every FILE, sorted together, to
stdout, as GNU `sort` 9.7 does with `LC_ALL=C`. Lines are ordered by their
bytes, or by the number they begin with under `-n`. `-r` reverses the order,
and `-u` keeps one line of each group that compares equal. With no FILE, or
where FILE is `-`, it reads standard input. Run it from the filesystem grant
root:

```sh
ken run examples/sort/sort.ken.md -- [-nru] [FILE...]
```

The sort is the catalog's `merge_sort` from `Algorithm.Sorting.MergeSort`,
and `-u` is `dedup` from `Algorithm.Sorting.Dedup`. This file reads the
options and the files, defines the orders and proves them fit for that sort,
and writes the result.

## Contents

1. [The program header](#the-program-header)
2. [The numeric order](#the-numeric-order)
3. [Reading a number](#reading-a-number)
4. [Sorting the lines](#sorting-the-lines)
5. [The entry point](#the-entry-point)
6. [Options and operands](#options-and-operands)
7. [Reading the files](#reading-the-files)
8. [Output and messages](#output-and-messages)
9. [Exit codes](#exit-codes)
10. [Divergences from GNU](#divergences-from-gnu)
11. [Time and memory](#time-and-memory)
12. [Authoring findings](#authoring-findings)

## The program header

The program declares `program capabilities FS APartial`: it opens files for
reading under the working directory and cannot write files. It uses the
interpreter and makes no native parity claim.

```ken
program capabilities FS APartial

import Algorithm.Sorting.Dedup (dedup)

import Algorithm.Sorting.MergeSort (merge_sort, merge_sort_agrees)

import Capability.Console.Text (read, write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Buffer (BufferHandle, freeze)

import Capability.System.ErrorText (errno_text, io_error_errno, io_error_text)

import Capability.System.IO
  (ReadRangeComplete,
    ReadRangeEnd,
    ReadRangeEof,
    ReadRangeError,
    ReadRangeFailed,
    ReadRangeShort,
    ReadRangeStepFailed,
    readRange)

import Capability.System.Resource
  (ResourceBodyOk,
    ResourceBodyResult,
    ResourceBracketBodyAndReleaseError,
    ResourceBracketBodyError,
    ResourceBracketOk,
    ResourceBracketReleaseError,
    ResourceBracketResult,
    withBuffer,
    withResource)

import Core.Classes.LawfulClasses
  (IsTrue, Ord, Ord_instance_Bytes, Ord_instance_Int, Ord_instance_Pair, bool_or, bytes_ord_leq)

import Core.Logic.Transport (cong)

import Data.Collections.Derived (eq_from_ord, list_append, map, sort)

import Data.Numeric.Nat.Arithmetic (mul)

import Data.Text.Lines (is_newline, lines)

import Data.Text.ShellEscape (shell_escape_bytes)
```

## The numeric order

`merge_sort` returns the same list as the catalog's reference sort when its
comparator is total and transitive. To keep those proofs short, a number is
first read into a key, and the order of keys is built from the catalog's
orders for `Int`, `Bytes` and `Pair`, whose laws are already proved.

The size of a number is a pair. The first part counts the digits before the
point, without leading zeros. The second holds those digits and then the
ones after the point, without trailing zeros. More digits before the point
make a larger number. When the counts agree the points line up, so the digit
text orders the two as byte strings. Numbers of equal value have equal
pairs, and zero is the pair of `0` and the empty text. No machine number is
involved, so the length of a number is not bounded.

`number_leq` puts every negative number below every other, and reverses the
order of sizes between two negative ones. `-0` is read as zero, which is not
negative.

```ken
data Number = Negative (Pair Int Bytes) | NonNegative (Pair Int Bytes)

fn size_leq (x : Pair Int Bytes) (y : Pair Int Bytes) : Bool =
  (Ord_instance_Pair Int Bytes Ord_instance_Int Ord_instance_Bytes).leq x y

fn number_leq (x : Number) (y : Number) : Bool =
  match x {
    Negative m ↦
      match y {
        Negative n ↦ size_leq n m;
        NonNegative _ ↦ True
      };
    NonNegative m ↦
      match y {
        Negative _ ↦ False;
        NonNegative n ↦ size_leq m n
      }
  }
```

The laws follow by cases on the two signs. Two numbers of one sign take the
law from the pair's order, with the arguments swapped when both are
negative.

```ken
theorem number_refl (x : Number) : IsTrue (number_leq x x) =
  match x {
    Negative m ↦ (Ord_instance_Pair Int Bytes Ord_instance_Int Ord_instance_Bytes).refl m;
    NonNegative m ↦ (Ord_instance_Pair Int Bytes Ord_instance_Int Ord_instance_Bytes).refl m
  }

theorem number_antisym
      (x : Number)
    : (y : Number) → IsTrue (number_leq x y) → IsTrue (number_leq y x) → Equal Number x y =
  match x {
    Negative m ↦
      λy.
        match y {
          Negative n ↦
            λp.
              λq.
                cong
                  (Pair Int Bytes)
                  Number
                  m
                  n
                  (λk. Negative k)
                  ((Ord_instance_Pair Int Bytes Ord_instance_Int Ord_instance_Bytes).antisym
                    m
                    n
                    q
                    p);
          NonNegative _ ↦ λp. λq. absurd q
        };
    NonNegative m ↦
      λy.
        match y {
          Negative _ ↦ λp. λq. absurd p;
          NonNegative n ↦
            λp.
              λq.
                cong
                  (Pair Int Bytes)
                  Number
                  m
                  n
                  (λk. NonNegative k)
                  ((Ord_instance_Pair Int Bytes Ord_instance_Int Ord_instance_Bytes).antisym
                    m
                    n
                    p
                    q)
        }
  }

theorem number_trans
      (x : Number)
    : (y : Number)
      → (z : Number)
      → IsTrue (number_leq x y)
      → IsTrue (number_leq y z)
      → IsTrue (number_leq x z) =
  match x {
    Negative m ↦
      λy.
        match y {
          Negative n ↦
            λz.
              match z {
                Negative k ↦
                  λp.
                    λq.
                      (Ord_instance_Pair Int Bytes Ord_instance_Int Ord_instance_Bytes).trans
                        k
                        n
                        m
                        q
                        p;
                NonNegative _ ↦ λp. λq. Proved
              };
          NonNegative n ↦
            λz.
              match z {
                Negative _ ↦ λp. λq. absurd q;
                NonNegative _ ↦ λp. λq. Proved
              }
        };
    NonNegative m ↦
      λy.
        match y {
          Negative _ ↦ λz. λp. λq. absurd p;
          NonNegative n ↦
            λz.
              match z {
                Negative _ ↦ λp. λq. absurd q;
                NonNegative k ↦
                  λp.
                    λq.
                      (Ord_instance_Pair Int Bytes Ord_instance_Int Ord_instance_Bytes).trans
                        m
                        n
                        k
                        p
                        q
              }
        }
  }

theorem number_total
      (x : Number)
    : (y : Number) → IsTrue (bool_or (number_leq x y) (number_leq y x)) =
  match x {
    Negative m ↦
      λy.
        match y {
          Negative n ↦
            (Ord_instance_Pair Int Bytes Ord_instance_Int Ord_instance_Bytes).total n m;
          NonNegative _ ↦ Proved
        };
    NonNegative m ↦
      λy.
        match y {
          Negative _ ↦ Proved;
          NonNegative n ↦
            (Ord_instance_Pair Int Bytes Ord_instance_Int Ord_instance_Bytes).total m n
        }
  }

instance Ord Number {
  leq = number_leq;
  refl = number_refl;
  antisym = number_antisym;
  trans = number_trans;
  total = number_total
}
```

Under `-n` a line is sorted as the pair of its number and its bytes. Without
`-u`, lines with equal numbers are ordered by their bytes, which is the
pair's own order. With `-u` only the numbers are compared, so all lines with
equal numbers form one group.

```ken
fn numeric_leq (unique : Bool) (x : Pair Number Bytes) (y : Pair Number Bytes) : Bool =
  match unique {
    False ↦ (Ord_instance_Pair Number Bytes Ord_instance_Number Ord_instance_Bytes).leq x y;
    True ↦ number_leq (pair_fst Number Bytes x) (pair_fst Number Bytes y)
  }

theorem numeric_total
      (unique : Bool)
    : (x : Pair Number Bytes)
      → (y : Pair Number Bytes)
      → IsTrue (bool_or (numeric_leq unique x y) (numeric_leq unique y x)) =
  match unique {
    False ↦ (Ord_instance_Pair Number Bytes Ord_instance_Number Ord_instance_Bytes).total;
    True ↦ λx. λy. number_total (pair_fst Number Bytes x) (pair_fst Number Bytes y)
  }

theorem numeric_trans
      (unique : Bool)
    : (x : Pair Number Bytes)
      → (y : Pair Number Bytes)
      → (z : Pair Number Bytes)
      → IsTrue (numeric_leq unique x y)
      → IsTrue (numeric_leq unique y z)
      → IsTrue (numeric_leq unique x z) =
  match unique {
    False ↦ (Ord_instance_Pair Number Bytes Ord_instance_Number Ord_instance_Bytes).trans;
    True ↦
      λx.
        λy.
          λz.
            number_trans
              (pair_fst Number Bytes x)
              (pair_fst Number Bytes y)
              (pair_fst Number Bytes z)
  }
```

`-r` swaps the arguments of the whole comparison, the comparison of bytes
included. A swapped order is total and transitive when the order is.

```ken
fn oriented (a : Type) (le : a → a → Bool) (reverse : Bool) (x : a) (y : a) : Bool =
  match reverse {
    False ↦ le x y;
    True ↦ le y x
  }

theorem oriented_total
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
      (reverse : Bool)
    : (x : a)
      → (y : a)
      → IsTrue (bool_or (oriented a le reverse x y) (oriented a le reverse y x)) =
  match reverse {
    False ↦ total;
    True ↦ λx. λy. total y x
  }

theorem oriented_trans
      (a : Type)
      (le : a → a → Bool)
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → IsTrue
        (le x y)
        → IsTrue
        (le y z)
        → IsTrue
        (le x z))
      (reverse : Bool)
    : (x : a)
      → (y : a)
      → (z : a)
      → IsTrue (oriented a le reverse x y)
      → IsTrue (oriented a le reverse y z)
      → IsTrue (oriented a le reverse x z) =
  match reverse {
    False ↦ transitive;
    True ↦ λx. λy. λz. λp. λq. transitive z y x q p
  }
```

## Reading a number

The number of a line follows any spaces and tabs at its start: an optional
`-`, digits, and an optional `.` with more digits. It ends at the first
character that does not fit, so `1,000` and `1e2` are one, and a line with
no number, such as `abc`, `+4` or an empty line, is zero.

```ken
fn keyed (line : Bytes) : Pair Number Bytes =
  mk_pair Number Bytes (number_of (without_blanks (bytes_to_list line))) line

fn number_of (text : List UInt8) : Number =
  match text {
    Nil ↦ NonNegative (size_of text);
    Cons c rest ↦
      match is_byte (45 : Int) c {
        False ↦ NonNegative (size_of text);
        True ↦ negated (size_of rest)
      }
  }

-- A size without digits is zero, and zero has no sign.
fn negated (size : Pair Int Bytes) : Number =
  match eq_int (bytes_length (pair_snd Int Bytes size)) (0 : Int) {
    True ↦ NonNegative size;
    False ↦ Negative size
  }

fn size_of (text : List UInt8) : Pair Int Bytes =
  let
    digits = without_zeros text;
    whole = list_to_bytes (leading_digits digits)
  in
    mk_pair
      Int
      Bytes
      (bytes_length whole)
      (bytes_concat whole (list_to_bytes (fraction (after_digits digits))))

-- The digits after a leading `.`, without trailing zeros.
fn fraction (text : List UInt8) : List UInt8 =
  match text {
    Nil ↦ Nil UInt8;
    Cons c rest ↦
      match is_byte (46 : Int) c {
        False ↦ Nil UInt8;
        True ↦ without_trailing_zeros (leading_digits rest)
      }
  }

fn without_blanks (text : List UInt8) : List UInt8 =
  match text {
    Nil ↦ Nil UInt8;
    Cons c rest ↦
      match bool_or (is_byte (32 : Int) c) (is_byte (9 : Int) c) {
        True ↦ without_blanks rest;
        False ↦ text
      }
  }

fn without_zeros (text : List UInt8) : List UInt8 =
  match text {
    Nil ↦ Nil UInt8;
    Cons c rest ↦
      match is_byte (48 : Int) c {
        True ↦ without_zeros rest;
        False ↦ text
      }
  }

fn without_trailing_zeros (digits : List UInt8) : List UInt8 =
  match digits {
    Nil ↦ Nil UInt8;
    Cons d rest ↦
      match without_trailing_zeros rest {
        Cons e more ↦ Cons UInt8 d (Cons UInt8 e more);
        Nil ↦
          match is_byte (48 : Int) d {
            True ↦ Nil UInt8;
            False ↦ Cons UInt8 d (Nil UInt8)
          }
      }
  }

fn leading_digits (text : List UInt8) : List UInt8 =
  match text {
    Nil ↦ Nil UInt8;
    Cons c rest ↦
      match is_digit c {
        True ↦ Cons UInt8 c (leading_digits rest);
        False ↦ Nil UInt8
      }
  }

fn after_digits (text : List UInt8) : List UInt8 =
  match text {
    Nil ↦ Nil UInt8;
    Cons c rest ↦
      match is_digit c {
        True ↦ after_digits rest;
        False ↦ text
      }
  }

fn is_digit (c : UInt8) : Bool =
  match leq_int (48 : Int) (uint8_to_int c) {
    False ↦ False;
    True ↦ leq_int (uint8_to_int c) (57 : Int)
  }

fn is_byte (code : Int) (c : UInt8) : Bool = eq_int (uint8_to_int c) code
```

## Sorting the lines

`arranged` sorts with `merge_sort` and, under `-u`, keeps the first element
of each group with `dedup`, whose test is that each of two elements may
precede the other. `merge_sort` keeps such elements in their input order, so
the one kept is the first in the input. That holds under `-r` too, since the
swapped order has the same groups.

```ken
fn arranged
      (a : Type) (le : a → a → Bool) (reverse : Bool) (unique : Bool) (xs : List a)
    : List a =
  kept a (oriented a le reverse) unique (merge_sort a (oriented a le reverse) xs)

fn kept (a : Type) (le : a → a → Bool) (unique : Bool) (xs : List a) : List a =
  match unique {
    False ↦ xs;
    True ↦ dedup a (eq_from_ord a le) xs
  }

fn sorted_lines
      (numeric : Bool) (reverse : Bool) (unique : Bool) (found : List Bytes)
    : List Bytes =
  match numeric {
    False ↦ arranged Bytes bytes_ord_leq reverse unique found;
    True ↦
      map
        (Pair Number Bytes)
        Bytes
        (pair_snd Number Bytes)
        (arranged
          (Pair Number Bytes)
          (numeric_leq unique)
          reverse
          unique
          (map Bytes (Pair Number Bytes) keyed found))
  }
```

`sorted_lines_agree` states the tool's result through `merge_sort_agrees`:
whatever the options, `sorted_lines` returns what the same steps return with
the catalog's reference `sort` in place of `merge_sort`. So the laws of that
sort in `Data.Collections.Derived` hold of the sorted list, before `-u` drops
anything from it. `sort::sorted` says it is in order, and
`sort::stable_class` that each group keeps its input order.
The theorem does not say that `keyed` reads the number GNU reads. The test
checks that against recorded GNU output.

```ken
fn arranged_reference
      (a : Type) (le : a → a → Bool) (reverse : Bool) (unique : Bool) (xs : List a)
    : List a =
  kept a (oriented a le reverse) unique (sort a (oriented a le reverse) xs)

theorem arranged_agrees
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → IsTrue
        (le x y)
        → IsTrue
        (le y z)
        → IsTrue
        (le x z))
      (reverse : Bool)
      (unique : Bool)
      (xs : List a)
    : Equal
        (List a)
        (arranged a le reverse unique xs)
        (arranged_reference a le reverse unique xs) =
  cong
    (List a)
    (List a)
    (merge_sort a (oriented a le reverse) xs)
    (sort a (oriented a le reverse) xs)
    (kept a (oriented a le reverse) unique)
    (merge_sort_agrees
      a
      (oriented a le reverse)
      (oriented_total a le total reverse)
      (oriented_trans a le transitive reverse)
      xs)

fn reference_lines
      (numeric : Bool) (reverse : Bool) (unique : Bool) (found : List Bytes)
    : List Bytes =
  match numeric {
    False ↦ arranged_reference Bytes bytes_ord_leq reverse unique found;
    True ↦
      map
        (Pair Number Bytes)
        Bytes
        (pair_snd Number Bytes)
        (arranged_reference
          (Pair Number Bytes)
          (numeric_leq unique)
          reverse
          unique
          (map Bytes (Pair Number Bytes) keyed found))
  }

theorem sorted_lines_agree
      (numeric : Bool) (reverse : Bool) (unique : Bool) (found : List Bytes)
    : Equal
        (List Bytes)
        (sorted_lines numeric reverse unique found)
        (reference_lines numeric reverse unique found) =
  match numeric {
    False ↦
      arranged_agrees
        Bytes
        bytes_ord_leq
        (proof total for bytes_ord_leq)
        (proof trans for bytes_ord_leq)
        reverse
        unique
        found;
    True ↦
      cong
        (List (Pair Number Bytes))
        (List Bytes)
        (arranged
          (Pair Number Bytes)
          (numeric_leq unique)
          reverse
          unique
          (map Bytes (Pair Number Bytes) keyed found))
        (arranged_reference
          (Pair Number Bytes)
          (numeric_leq unique)
          reverse
          unique
          (map Bytes (Pair Number Bytes) keyed found))
        (map (Pair Number Bytes) Bytes (pair_snd Number Bytes))
        (arranged_agrees
          (Pair Number Bytes)
          (numeric_leq unique)
          (numeric_total unique)
          (numeric_trans unique)
          reverse
          unique
          (map Bytes (Pair Number Bytes) keyed found))
  }
```

## The entry point

`main` reads the options, then every input, and writes nothing until all of
them have been read.

```ken
proc main
      (input : ProcessInput) (caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv _ _ ↦
          match invocation argv {
            Usage ↦ complain (t "usage: sort [-nru] [FILE...]") (ExitCode.Failure 2);
            Run numeric reverse unique operands ↦
              host_bind
                APartial
                Reading
                ExitCode
                (read_all cap (or_stdin operands))
                (λreading.
                  match reading {
                    CannotRead message ↦ complain message (ExitCode.Failure 2);
                    ReadFailed message ↦ complain message (ExitCode.Failure 2);
                    Records found ↦ emit (sorted_lines numeric reverse unique found)
                  })
          }
      }
  }

fn or_stdin (operands : List Bytes) : List Bytes =
  match operands {
    Nil ↦ Cons Bytes (t "-") (Nil Bytes);
    Cons _ _ ↦ operands
  }
```

## Options and operands

The options are `-n`, `-r` and `-u`, alone or in one cluster such as `-nru`.
They may come before or after the operands and may repeat. After `--` every
argument is an operand, and a lone `-` is one anywhere. Any other argument
that begins with `-` is refused with the usage line.

```ken
-- Run holds -n, -r, -u and the operands.
data Invocation = Usage | Run Bool Bool Bool (List Bytes)

fn invocation (argv : List Bytes) : Invocation =
  match argv {
    Nil ↦ Run False False False (Nil Bytes);
    Cons first rest ↦
      match bytes_to_list first {
        Nil ↦ with_operand first (invocation rest);
        Cons dash letters ↦
          match is_byte (45 : Int) dash {
            False ↦ with_operand first (invocation rest);
            True ↦
              match letters {
                Nil ↦ with_operand first (invocation rest);
                Cons letter more ↦
                  match is_byte (45 : Int) letter {
                    False ↦ with_letters letters (invocation rest);
                    True ↦
                      match more {
                        Nil ↦ Run False False False rest;
                        Cons _ _ ↦ Usage
                      }
                  }
              }
          }
      }
  }

fn with_operand (operand : Bytes) (later : Invocation) : Invocation =
  match later {
    Usage ↦ Usage;
    Run numeric reverse unique operands ↦
      Run numeric reverse unique (Cons Bytes operand operands)
  }

fn with_letters (letters : List UInt8) (later : Invocation) : Invocation =
  match letters {
    Nil ↦ later;
    Cons letter more ↦ with_letter letter (with_letters more later)
  }

fn with_letter (letter : UInt8) (later : Invocation) : Invocation =
  match later {
    Usage ↦ Usage;
    Run numeric reverse unique operands ↦
      match is_byte (110 : Int) letter {
        True ↦ Run True reverse unique operands;
        False ↦
          match is_byte (114 : Int) letter {
            True ↦ Run numeric True unique operands;
            False ↦
              match is_byte (117 : Int) letter {
                True ↦ Run numeric reverse True operands;
                False ↦ Usage
              }
          }
      }
  }
```

## Reading the files

The operands are read in order, and their lines are sorted as one list. The
lines are `Data.Text.Lines.lines` of each whole input, each without its LF.
An unterminated tail is the last line of its input, so it never joins the
first line of the next one.

The first operand that cannot be opened ends the run, even when an earlier
one was opened and could not be read, since GNU checks that it can open every
operand before it reads any. A read failure is reported when every operand
could be opened, and the first one is the one reported.

```ken
-- CannotRead and ReadFailed hold the message to print.
data Reading = Records (List Bytes) | CannotRead Bytes | ReadFailed Bytes

proc read_all
      (cap : Cap APartial) (operands : List Bytes)
    : HostIO APartial Reading
    visits [FS, Console] =
  match operands {
    Nil ↦ host_pure APartial Reading (Records (Nil Bytes));
    Cons operand rest ↦
      host_bind
        APartial
        Reading
        Reading
        (read_operand cap operand)
        (λfirst.
          match first {
            CannotRead message ↦ host_pure APartial Reading (CannotRead message);
            ReadFailed message ↦ followed (ReadFailed message) (read_all cap rest);
            Records found ↦ followed (Records found) (read_all cap rest)
          })
  }

proc followed
      (first : Reading) (rest : HostIO APartial Reading)
    : HostIO APartial Reading
    visits [FS, Console] =
  host_bind
    APartial
    Reading
    Reading
    rest
    (λlater. host_pure APartial Reading (joined first later))

fn joined (first : Reading) (later : Reading) : Reading =
  match later {
    CannotRead message ↦ CannotRead message;
    ReadFailed message ↦
      match first {
        Records _ ↦ ReadFailed message;
        CannotRead earlier ↦ CannotRead earlier;
        ReadFailed earlier ↦ ReadFailed earlier
      };
    Records more ↦
      match first {
        Records found ↦ Records (list_append Bytes found more);
        CannotRead earlier ↦ CannotRead earlier;
        ReadFailed earlier ↦ ReadFailed earlier
      }
  }

proc read_operand
      (cap : Cap APartial) (operand : Bytes)
    : HostIO APartial Reading
    visits [FS, Console] =
  match is_dash (bytes_to_list operand) {
    True ↦ read_stdin read_doublings (t "") too_long;
    False ↦ read_file cap operand
  }

fn is_dash (operand : List UInt8) : Bool =
  match operand {
    Nil ↦ False;
    Cons c rest ↦
      match rest {
        Nil ↦ is_byte (45 : Int) c;
        Cons _ _ ↦ False
      }
  }

fn records (contents : Bytes) : List Bytes = map (List UInt8) Bytes record_of (lines contents)

fn record_of (entry : List UInt8) : Bytes = list_to_bytes (without_newline entry)

fn without_newline (entry : List UInt8) : List UInt8 =
  match entry {
    Nil ↦ Nil UInt8;
    Cons x rest ↦
      match rest {
        Nil ↦
          match is_newline x {
            True ↦ Nil UInt8;
            False ↦ Cons UInt8 x (Nil UInt8)
          };
        Cons _ _ ↦ Cons UInt8 x (without_newline rest)
      }
  }
```

Standard input is read up to 4096 octets at a time until it ends. The loop
is structural recursion on a closed depth, as in
`Capability.System.IO.readRange`: each level runs the level below it twice,
so 54 levels make at most `2^54` reads. Each read returns at least one octet
before the end, so input shorter than `2^54` octets is always read whole. A
second `-` finds standard input at its end and adds no lines.

```ken
proc read_stdin
      (depth : Nat) (seen : Bytes) (next : Bytes → HostIO APartial Reading)
    : HostIO APartial Reading
    visits [Console] =
  match depth {
    Zero ↦
      host_bind
        APartial
        (Result IOError ReadResult)
        Reading
        (host_console
          APartial
          (Result IOError ReadResult)
          (read ConsoleStream.Stdin (4096 : Int)))
        (λobserved.
          match observed {
            Err cause ↦ host_pure APartial Reading (read_failed (t "-") (io_error_text cause));
            Ok ReadResult.Eof ↦ host_pure APartial Reading (Records (records seen));
            Ok (ReadResult.Chunk chunk) ↦ next (bytes_concat seen chunk)
          });
    Suc half ↦ read_stdin half seen (λmore. read_stdin half more next)
  }

-- Reached only after 2^54 reads.
proc too_long (_seen : Bytes) : HostIO APartial Reading visits [Console] =
  host_pure APartial Reading (read_failed (t "-") file_too_large)

const read_doublings : Nat = mul six (Suc (Suc (Suc six)))

const six : Nat = Suc (Suc (Suc (Suc (Suc (Suc Zero)))))
```

A file is read with `readRange` from offset 0 through a 4096-octet buffer,
and each chunk is appended to the octets read before it. The lines are cut
once the whole file is read, so a line that spans two reads is one line.

```ken
-- What was read, or the reason a read failed after the open.
data Contents = Whole Bytes | Unreadable Bytes

-- The client buffer's capacity in octets.
const chunk_capacity : Int = 4096

-- 2^53, below readRange's bound of 2^54 reads. A file this long is refused.
const range_length : Int = 9007199254740992

proc read_file (cap : Cap APartial) (path : Bytes) : HostIO APartial Reading visits [FS] =
  host_bind
    APartial
    (Result FileError (ResourceBracketResult Unit Contents))
    Reading
    (withResource APartial Unit Contents cap path ResourceOpenMode.ResourceRead read_open)
    (λopened.
      host_pure
        APartial
        Reading
        (match opened {
          Err (MkFileError _ _ cause) ↦ cannot_read path (io_error_text cause);
          Ok bracket ↦
            match bracket_contents bracket {
              Whole contents ↦ Records (records contents);
              Unreadable why ↦ read_failed path why
            }
        }))

proc read_open
      (file : Resource ResourceKind.FsHandle)
    : HostIO APartial (ResourceBodyResult Unit Contents)
    visits [FS] =
  host_bind
    APartial
    (Result ResourceError (ResourceBracketResult Unit Contents))
    (ResourceBodyResult Unit Contents)
    (withBuffer APartial Unit Contents chunk_capacity (read_whole file))
    (λbuffered.
      host_pure
        APartial
        (ResourceBodyResult Unit Contents)
        (ResourceBodyOk
          Unit
          Contents
          (match buffered {
            Err e ↦ Unreadable (resource_reason e);
            Ok bracket ↦ bracket_contents bracket
          })))

proc read_whole
      (file : Resource ResourceKind.FsHandle) (buffer : BufferHandle)
    : HostIO APartial (ResourceBodyResult Unit Contents)
    visits [FS] =
  host_bind
    APartial
    (Result (ReadRangeError Bytes ResourceError) (ReadRangeEnd Bytes))
    (ResourceBodyResult Unit Contents)
    (readRange
      APartial
      ResourceError
      Bytes
      file
      buffer
      (0 : Int)
      range_length
      (t "")
      (read_chunk buffer))
    (λended.
      host_pure
        APartial
        (ResourceBodyResult Unit Contents)
        (ResourceBodyOk Unit Contents (ended_contents ended)))

-- One readRange step: append this chunk to the octets read so far.
proc read_chunk
      (buffer : BufferHandle) (offset : Int) (seen : Bytes) (span : BufferSpan)
    : HostIO APartial (Result ResourceError Bytes)
    visits [FS] =
  host_bind
    APartial
    (Result ResourceError Bytes)
    (Result ResourceError Bytes)
    (freeze APartial buffer span)
    (λfrozen.
      host_pure
        APartial
        (Result ResourceError Bytes)
        (match frozen {
          Err e ↦ Err ResourceError Bytes e;
          Ok octets ↦ Ok ResourceError Bytes (bytes_concat seen octets)
        }))

-- End of file is the only success. Complete or Short would mean the file has
-- 2^53 octets or more; neither is reachable below that size, and both fail
-- closed.
fn ended_contents
      (ended : Result (ReadRangeError Bytes ResourceError) (ReadRangeEnd Bytes))
    : Contents =
  match ended {
    Ok (ReadRangeEof _ contents) ↦ Whole contents;
    Ok (ReadRangeComplete _) ↦ Unreadable file_too_large;
    Ok (ReadRangeShort _ _) ↦ Unreadable file_too_large;
    Err (ReadRangeFailed _ _ e) ↦ Unreadable (resource_reason e);
    Err (ReadRangeStepFailed e) ↦ Unreadable (resource_reason e)
  }

fn bracket_contents (bracket : ResourceBracketResult Unit Contents) : Contents =
  match bracket {
    ResourceBracketOk contents ↦ contents;
    ResourceBracketBodyError _ ↦ Unreadable (t "Unrecognized error");
    ResourceBracketReleaseError e ↦ Unreadable (resource_reason e);
    ResourceBracketBodyAndReleaseError _ e ↦ Unreadable (resource_reason e)
  }
```

## Output and messages

Each line is written to stdout with one LF, the last one included. The first
write that fails ends the run and prints two lines, with the reason. They are
the lines GNU prints when its output is larger than its 4096-octet buffer:

    sort: write failed: 'standard output': No space left on device
    sort: write error

A file that cannot be opened prints `sort: cannot read: NAME: REASON`, and
one that fails after the open, as a directory does, prints
`sort: read failed: NAME: REASON`. Both are GNU's messages. REASON is the C
library's text for the error the host gave. NAME is quoted by
`shell_escape_bytes` from `Data.Text.ShellEscape`, as GNU quotes a name in
its messages: bare when it needs no quotes, so `nope` stays `nope` and `a b`
becomes `'a b'`.

```ken
proc emit (sorted : List Bytes) : HostIO APartial ExitCode visits [Console] =
  match sorted {
    Nil ↦ host_pure APartial ExitCode ExitCode.Success;
    Cons first rest ↦
      host_bind
        APartial
        (Result IOError Unit)
        ExitCode
        (host_console
          APartial
          (Result IOError Unit)
          (write ConsoleStream.Stdout (bytes_concat first (t "\n"))))
        (λwritten.
          match written {
            Err cause ↦ write_failed cause;
            Ok _ ↦ emit rest
          })
  }

-- A reader that has gone away ends the run without a message, as it ends GNU
-- `sort`, which the signal SIGPIPE stops.
proc write_failed (cause : IOError) : HostIO APartial ExitCode visits [Console] =
  match is_broken_pipe cause {
    True ↦ host_pure APartial ExitCode (ExitCode.Failure 3);
    False ↦
      complain
        (bytes_concat
          (t "sort: write failed: 'standard output': ")
          (bytes_concat (io_error_text cause) (t "\nsort: write error")))
        (ExitCode.Failure 3)
  }

fn is_broken_pipe (cause : IOError) : Bool =
  match io_error_errno cause {
    None ↦ False;
    Some errno ↦ eq_int errno (32 : Int)
  }

fn cannot_read (name : Bytes) (why : Bytes) : Reading =
  CannotRead (message (t "sort: cannot read: ") name why)

fn read_failed (name : Bytes) (why : Bytes) : Reading =
  ReadFailed (message (t "sort: read failed: ") name why)

fn message (what : Bytes) (name : Bytes) (why : Bytes) : Bytes =
  bytes_concat what (bytes_concat (shell_escape_bytes name) (bytes_concat (t ": ") why))

-- Writes one line to stderr and exits with `code`, or with 3 if the write
-- fails.
proc complain (line : Bytes) (code : ExitCode) : HostIO APartial ExitCode visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    ExitCode
    (host_console
      APartial
      (Result IOError Unit)
      (write ConsoleStream.Stderr (bytes_concat line (t "\n"))))
    (λwritten.
      host_pure
        APartial
        ExitCode
        (match written {
          Err _ ↦ ExitCode.Failure 3;
          Ok _ ↦ code
        }))

-- A host error and a failed release carry the host's IOError; every other
-- resource failure is the tool's own and has no errno.
fn resource_reason (failure : ResourceError) : Bytes =
  match failure {
    ResourceError.ResourceHostIO cause ↦ io_error_text cause;
    ResourceError.Closed ↦ t "Unrecognized error";
    ResourceError.MalformedResource ↦ t "Unrecognized error";
    ResourceError.RightNotHeld _ _ ↦ t "Unrecognized error";
    ResourceError.ReleaseFailed _ _ cause ↦ io_error_text cause;
    ResourceError.ResourceKindMismatch _ _ ↦ t "Unrecognized error";
    ResourceError.BufferLimit ↦ t "Unrecognized error";
    ResourceError.AllocationFailed ↦ t "Unrecognized error";
    ResourceError.InvalidOffset ↦ t "Unrecognized error";
    ResourceError.InvalidBounds ↦ t "Unrecognized error";
    ResourceError.NoProgress ↦ t "Unrecognized error";
    ResourceError.MappingLimit ↦ t "Unrecognized error"
  }

const file_too_large : Bytes = errno_text 27

fn t (text : String) : Bytes = bytes_encode text
```

## Exit codes

- **0:** Every line was written.
- **2:** An option was refused, or an input could not be opened or read.
  Stderr says which, and nothing is printed on stdout.
- **3:** A console write failed. For stdout, stderr says why, unless the
  reader had gone away; then it is empty.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`:

- **Options.** Every option but `-n`, `-r`, `-u` and `--` is refused with
  the usage line, among them `-k`, `-t`, `-o` and the long names such as
  `--reverse`. GNU prints `sort: invalid option -- 'x'` for one it does not
  know, and also exits 2.
- **Paths outside the grant.** The host refuses an absolute path, one that
  goes through `..` and one that is or goes through a symbolic link, and the
  tool prints `sort: cannot read: /tmp: Capability denied`. GNU opens such a
  path, or gives the error it meets on the way. The refusal has no errno,
  so the text is Ken's own.
- **An empty name** names the working directory to the host, so the tool
  prints `sort: read failed: '': Is a directory`. GNU prints
  `sort: cannot read: '': No such file or directory`.
- **The order of the checks.** GNU checks that it can open every operand
  before it reads any. The tool reads each operand as it opens it, so it
  reads `-` to its end before it reports a later file as missing. The
  message and the exit code are the same.
- **A failed write to stdout** exits 3, where GNU exits 2. GNU's first line
  says `fflush failed` instead of `write failed` when all the output fitted
  in its buffer. When the reader has gone away, GNU is stopped by SIGPIPE;
  the tool exits 3 without a message.
- **A failed close** of a file or of the read buffer prints
  `sort: read failed: NAME: REASON` and exits 2. This was not measured
  against GNU, and no row of the test makes a close fail.
- **Closed standard input** reads as empty. GNU reports a failed `stat` and
  exits 2.

## Time and memory

Both grow with the input, which is held whole. The table gives single runs
of the debug build of `ken` on a shared, busy machine. The outputs equalled
those of GNU `sort`. The larger file holds 1989 lines that begin with a
decimal number, and the smaller one is its first half.

| input | options | time | peak memory |
| --- | --- | --- | --- |
| empty | none | 18 s | 78 MiB |
| 32 KiB | none | 93 s | 525 MiB |
| 32 KiB | `-n` | 135 s | 526 MiB |
| 64 KiB | none | 158 s | 965 MiB |
| 64 KiB | `-n` | 265 s | 966 MiB |
| 64 KiB | `-nu` | 255 s | 966 MiB |

The memory does not depend on the options. An earlier measurement of this
tool put it in `Data.Text.Lines.lines`, at about 13 KiB for each input byte,
so a file of 1 MiB would need about 14 GiB. That is an extrapolation and was
not run. `-n` adds the time to read each number and to compare pairs instead
of bytes. The fix for the memory belongs to the package or the runtime, not
to this tool. A file of 2^53 octets or more is refused with
`File too large`.

## Authoring findings

- **An `instance` splits the file.** Functions may refer to ones defined
  later, but not to ones on the far side of an `instance` declaration. So
  `instance Ord Number` and everything it needs come first, and `main`
  follows the sort instead of opening the file.
- **Laws of an instance without parameters.** The laws of the `Pair` order
  are fields of `Ord_instance_Pair`, but `Ord_instance_Bytes.total` does
  not resolve from another file. The tool names the attached proofs, as in
  `proof total for bytes_ord_leq`.
