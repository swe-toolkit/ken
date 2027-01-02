# `shuf`: write lines in random order

`shuf [-n COUNT] [-r] [-z] [-o FILE] [FILE]` writes the lines of FILE in random
order, as GNU `shuf` 9.7 does with `LC_ALL=C`. With no FILE, or where FILE is
`-`, it reads standard input. `shuf -e [ARG]...` takes the arguments as the
lines, and `shuf -i LO-HI` the numbers from LO to HI. Run it from the directory
that holds the files:

```sh
ken run examples/shuf/shuf.ken.md -- [OPTION]... [FILE | ARG...]
```

| Option | Effect |
|---|---|
| `-e`, `--echo` | the operands are the lines |
| `-i LO-HI`, `--input-range=LO-HI` | the numbers from LO to HI are the lines |
| `-n COUNT`, `--head-count=COUNT` | write at most COUNT lines |
| `-o FILE`, `--output=FILE` | write to FILE instead of standard output |
| `-r`, `--repeat` | draw each line anew, so that lines can repeat |
| `-z`, `--zero-terminated` | end lines with NUL instead of LF |
| `--help`, `--version` | print this tool's text and exit |

The random numbers are drawn first. A pure step then takes them as an argument
and reorders the lines. [That step only reorders](#nothing-is-lost-or-added), and
that is proved here for any numbers.

## Contents

1. [The entry point](#the-entry-point)
2. [Options and operands](#options-and-operands)
3. [Numbers](#numbers)
4. [The order](#the-order)
5. [Nothing is lost or added](#nothing-is-lost-or-added)
6. [Drawing](#drawing)
7. [A few numbers from a large range](#a-few-numbers-from-a-large-range)
8. [Repeating](#repeating)
9. [Reading](#reading)
10. [Writing](#writing)
11. [Messages](#messages)
12. [Exit codes](#exit-codes)
13. [Divergences from GNU](#divergences-from-gnu)
14. [Time and memory](#time-and-memory)
15. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS FullAccess "/" FollowWithinScope`: it
reads FILE and creates or empties the file of `-o`, wherever its user may, and
it follows every symbolic link. `RootExecution Allow` lets root run it. If
`POSIXLY_CORRECT` is in the environment, even empty, the first operand ends the
options.

FILE is read before the output is opened, so `shuf f -o f` works. With `-n 0`
nothing is read, not even opened, but the output is.

```ken
program capabilities FS FullAccess "/" FollowWithinScope, RootExecution Allow

import Algorithm.Sorting.Dedup (dedup)

import Algorithm.Sorting.MergeSort (merge, merge_sort, merge_sort_agrees)

import Capability.Console.Text (write)

import Capability.Parsing.Numeric (render_decimal)

import Capability.Process.Exit (host_bind, host_console, host_entropy, host_pure)

import Capability.Process.Options
  (Chosen,
    ChosenOperand,
    ChosenOption,
    Described,
    Ending,
    OwnText,
    Refusal,
    ValueMustFollow,
    Valueless,
    first_operand_ends,
    letter_and_name,
    misuse,
    only_name,
    options_help,
    read_described,
    refused_name)

import Capability.Process.Report (failure, finish_early, stop)

import Capability.System.Buffer (BufferHandle)

import Capability.System.Entropy (random_bytes)

import Capability.System.ErrorText (io_error_text, is_broken_pipe, resource_io_error)

import Capability.System.IO
  (FileExceeded,
    FileFold,
    FileFolded,
    FileUnopenable,
    FileUnreadable,
    foldFile,
    foldStdin,
    loop_doublings,
    writeNextBytes)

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

import Core.Classes.LawfulClasses (bytes_deceq_eq, bytes_ord_leq)

import Core.Logic.Transport (cong, sym, trans)

import Data.Binary.BytesJoin (around, bytes_join, one_octet)

import Data.Collections.Derived (count, count_cons, map, Perm, reverse, sort)

import Data.Collections.List (reverse_onto)

import Data.Numeric.Nat.Arithmetic (add, mul)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.ShellEscape (shell_escape_bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Entropy] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env _ ↦
          match settled (read_options (first_operand_ends env) argv) {
            Err ending ↦ finish_early FullAccess b"shuf" ending;
            Ok job ↦ run_job cap job
          }
      }
  }

proc run_job
      (cap : Cap FullAccess) (job : Job)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Entropy] =
  match job {
    MkJob source wanted repeated ending output ↦
      host_bind
        FullAccess
        Gathered
        ExitCode
        (match none_wanted wanted {
          True ↦ host_pure FullAccess Gathered (Found (Lines (Nil Bytes)));
          False ↦ gather cap (line_end ending) source
        })
        (λgathered.
          match gathered {
            NotRead problem ↦ stop FullAccess b"shuf" problem;
            Found items ↦
              to_output
                cap
                output
                (λwriter.
                  match none_wanted wanted {
                    True ↦ host_pure FullAccess Outcome Written;
                    False ↦
                      match repeated {
                        True ↦ write_repeated writer (one_octet (line_end ending)) wanted items;
                        False ↦ write_once writer (one_octet (line_end ending)) wanted items
                      }
                  })
          })
  }

fn none_wanted (wanted : Option Int) : Bool =
  match wanted {
    None ↦ False;
    Some most ↦ leq_int most 0
  }
```

## Options and operands

Options may come before, between or after the operands, until `--`. The arguments
are read in order, and the first one that is refused ends the run.

`Capability.Process.Options` does this, and makes the text of `--help` from
`options`. They stand in the order in which GNU lists the names if a start fits
several. `--random-source` is in the list only to be refused.

Of several counts the smallest holds. `-o` may be repeated only with the same
name, and `-i` not at all.

```ken
-- The first number of a range, and how many there are.
data Range = MkRange Int Int

-- -e, the range of -i, the count of -n, -r, -z, the file of -o, and the
-- operands, newest first.
data Settings =
  MkSettings Bool (Option Range) (Option Int) Bool Bool (Option Bytes) (List Bytes)

const no_settings : Settings =
  MkSettings False (None Range) (None Int) False False (None Bytes) (Nil Bytes)

data Valued = RangeOption | CountOption | OutputOption

data Flag = EchoFlag | RepeatFlag | NulFlag

-- The tool's own name for each option.
data Meaning = Sets Flag | Takes Valued | PrintsHelp | PrintsVersion

const options : List (Described Meaning) =
  Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'e'
      Proved
      b"--echo"
      Valueless
      b"take each operand as a line"
      (Sets EchoFlag))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'i'
      Proved
      b"--input-range"
      (ValueMustFollow b"LO-HI")
      b"take each number from LO to HI as a line"
      (Takes RangeOption))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'n'
      Proved
      b"--head-count"
      (ValueMustFollow b"COUNT")
      b"write at most COUNT lines"
      (Takes CountOption))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'o'
      Proved
      b"--output"
      (ValueMustFollow b"FILE")
      b"write to FILE, not to standard output"
      (Takes OutputOption))
  (Cons (Described Meaning) (refused_name Meaning b"--random-source" (ValueMustFollow b""))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'r'
      Proved
      b"--repeat"
      Valueless
      b"let a line come more than once"
      (Sets RepeatFlag))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'z'
      Proved
      b"--zero-terminated"
      Valueless
      b"end lines with NUL instead of LF"
      (Sets NulFlag))
  (Cons
    (Described Meaning)
    (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
  (Nil (Described Meaning))))))))))

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: shuf [OPTION]... [FILE]\n"
    (Cons Bytes b"       shuf -e [OPTION]... [LINE]...\n"
    (Cons Bytes b"       shuf -i LO-HI [OPTION]...\n"
    (Cons Bytes b"Write the lines of FILE, or of standard input, in a random order.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning options)
    (Nil Bytes)))))))

fn read_options (first_ends : Bool) (argv : List Bytes) : Result Ending Settings =
  read_described Meaning Settings b"shuf" options first_ends after_argument no_settings argv

fn after_argument (seen : Settings) (chosen : Chosen Meaning) : Result Ending Settings =
  match chosen {
    ChosenOperand operand ↦ Ok Ending Settings (with_operand seen operand);
    ChosenOption meaning value ↦
      match meaning {
        Sets flag ↦ Ok Ending Settings (with_flag flag seen);
        Takes option ↦
          match with_value option seen (or_empty value) {
            Err problem ↦ Err Ending Settings (Refusal problem);
            Ok changed ↦ Ok Ending Settings changed
          };
        PrintsHelp ↦ Err Ending Settings (OwnText help_text);
        PrintsVersion ↦ Err Ending Settings (OwnText b"shuf (Ken examples)\n")
      }
  }

-- -i, -n and -o come with a value, by their rule.
fn or_empty (value : Option Bytes) : Bytes =
  match value {
    None ↦ b"";
    Some given ↦ given
  }

fn with_operand (seen : Settings) (operand : Bytes) : Settings =
  match seen {
    MkSettings echo range wanted repeated nul output operands ↦
      MkSettings echo range wanted repeated nul output (Cons Bytes operand operands)
  }

fn with_flag (flag : Flag) (seen : Settings) : Settings =
  match seen {
    MkSettings echo range wanted repeated nul output operands ↦
      match flag {
        EchoFlag ↦ MkSettings True range wanted repeated nul output operands;
        RepeatFlag ↦ MkSettings echo range wanted True nul output operands;
        NulFlag ↦ MkSettings echo range wanted repeated True output operands
      }
  }

fn with_value (option : Valued) (seen : Settings) (value : Bytes) : Result Bytes Settings =
  match seen {
    MkSettings echo range wanted repeated nul output operands ↦
      match option {
        RangeOption ↦
          match range {
            Some _ ↦ Err Bytes Settings b"multiple -i options specified";
            None ↦
              match range_of value {
                Err problem ↦ Err Bytes Settings problem;
                Ok given ↦
                  Ok
                    Bytes
                    Settings
                    (MkSettings echo (Some Range given) wanted repeated nul output operands)
              }
          };
        CountOption ↦
          match count_of value {
            None ↦
              Err
                Bytes
                Settings
                (bytes_concat b"invalid line count: " (quote_operand_bytes value));
            Some most ↦
              Ok
                Bytes
                Settings
                (MkSettings
                  echo
                  range
                  (Some
                    Int
                    (match wanted {
                      None ↦ most;
                      Some before ↦ smaller before most
                    }))
                  repeated
                  nul
                  output
                  operands)
          };
        OutputOption ↦
          match same_or_new value output {
            False ↦ Err Bytes Settings b"multiple output files specified";
            True ↦
              Ok
                Bytes
                Settings
                (MkSettings echo range wanted repeated nul (Some Bytes value) operands)
          }
      }
  }

fn same_or_new (value : Bytes) (output : Option Bytes) : Bool =
  match output {
    None ↦ True;
    Some before ↦ bytes_deceq_eq value before
  }

fn smaller (a : Int) (b : Int) : Int =
  match leq_int a b {
    True ↦ a;
    False ↦ b
  }
```

After the options, the operands are counted. `-e` takes any number of them, `-i`
none, and otherwise there is one FILE at most.

```ken
data Source = Given (List Bytes) | Contents Bytes | Between Range

data LineEnd = Newline | Nul

-- The lines, the most to write, whether they repeat, their end, and the output.
data Job = MkJob Source (Option Int) Bool LineEnd (Option Bytes)

fn settled (chosen : Result Ending Settings) : Result Ending Job =
  match chosen {
    Err ending ↦ Err Ending Job ending;
    Ok settings ↦
      match settings {
        MkSettings echo range wanted repeated nul output newest_first ↦
          match source_of echo range (reverse Bytes newest_first) {
            Err ending ↦ Err Ending Job ending;
            Ok source ↦ Ok Ending Job (MkJob source wanted repeated (ending_of nul) output)
          }
      }
  }

fn ending_of (nul : Bool) : LineEnd =
  match nul {
    True ↦ Nul;
    False ↦ Newline
  }

fn source_of
      (echo : Bool) (range : Option Range) (operands : List Bytes)
    : Result Ending Source =
  match range {
    Some given ↦
      match echo {
        True ↦ Err Ending Source (misuse b"shuf" b"cannot combine -e and -i options");
        False ↦
          match operands {
            Nil ↦ Ok Ending Source (Between given);
            Cons first _ ↦ Err Ending Source (extra_operand first)
          }
      };
    None ↦
      match echo {
        True ↦ Ok Ending Source (Given operands);
        False ↦
          match operands {
            Nil ↦ Ok Ending Source (Contents b"-");
            Cons name rest ↦
              match rest {
                Nil ↦ Ok Ending Source (Contents name);
                Cons second _ ↦ Err Ending Source (extra_operand second)
              }
          }
      }
  }

fn extra_operand (operand : Bytes) : Ending =
  misuse b"shuf" (bytes_concat b"extra operand " (quote_operand_bytes operand))
```

## Numbers

COUNT, LO and HI are decimal digits, with blanks and one `+` allowed before
them. COUNT may be of any size. LO and HI are below 2^64, and the message for a
larger one gives the reason, unless something is wrong after HI. HI may be one
less than LO, which gives no numbers. All 2^64 numbers together are refused.

```ken
fn count_of (text : Bytes) : Option Int =
  match leading_number (bytes_to_list text) {
    None ↦ None Int;
    Some number ↦
      match number {
        MkNumber value rest ↦
          match rest {
            Nil ↦ Some Int value;
            Cons _ _ ↦ None Int
          }
      }
  }

-- A number, and the octets after it.
data Number = MkNumber Int (List UInt8)

fn leading_number (octets : List UInt8) : Option Number =
  match octets {
    Nil ↦ None Number;
    Cons first rest ↦
      match is_blank first {
        True ↦ leading_number rest;
        False ↦
          match first {
            43 ↦ first_digit rest;
            _ ↦ first_digit octets
          }
      }
  }

fn first_digit (octets : List UInt8) : Option Number =
  match octets {
    Nil ↦ None Number;
    Cons first rest ↦
      match digit_of first {
        None ↦ None Number;
        Some digit ↦ Some Number (more_digits digit rest)
      }
  }

fn more_digits (value : Int) (octets : List UInt8) : Number =
  match octets {
    Nil ↦ MkNumber value octets;
    Cons first rest ↦
      match digit_of first {
        None ↦ MkNumber value octets;
        Some digit ↦ more_digits (add_int (mul_int value 10) digit) rest
      }
  }

fn digit_of (octet : UInt8) : Option Int =
  let digit : Int =
    sub_int (uint8_to_int octet) 48
  in
    match leq_int 0 digit {
      False ↦ None Int;
      True ↦
        match leq_int digit 9 {
          False ↦ None Int;
          True ↦ Some Int digit
        }
    }

-- A space, or one of the octets from HT to CR.
fn is_blank (octet : UInt8) : Bool =
  match octet {
    32 ↦ True;
    9 ↦ True;
    10 ↦ True;
    11 ↦ True;
    12 ↦ True;
    13 ↦ True;
    _ ↦ False
  }

const two_to_64 : Int = 18446744073709551616

fn range_of (text : Bytes) : Result Bytes Range =
  match leading_number (bytes_to_list text) {
    None ↦ bad_range text b"";
    Some number ↦
      match number {
        MkNumber low rest ↦
          match leq_int two_to_64 low {
            True ↦ bad_range text too_large_reason;
            False ↦
              match rest {
                Nil ↦ bad_range text b"";
                Cons mark after ↦
                  match mark {
                    45 ↦ range_from text low (leading_number after);
                    _ ↦ bad_range text b""
                  }
              }
          }
      }
  }

fn range_from (text : Bytes) (low : Int) (number : Option Number) : Result Bytes Range =
  match number {
    None ↦ bad_range text b"";
    Some given ↦
      match given {
        MkNumber high rest ↦
          match rest {
            Cons _ _ ↦ bad_range text b"";
            Nil ↦
              match leq_int two_to_64 high {
                True ↦ bad_range text too_large_reason;
                False ↦
                  let size : Int =
                    add_int (sub_int high low) 1
                  in
                    match leq_int 0 size {
                      False ↦ bad_range text b"";
                      True ↦
                        match leq_int two_to_64 size {
                          True ↦ bad_range text b"";
                          False ↦ Ok Bytes Range (MkRange low size)
                        }
                    }
              }
          }
      }
  }

fn bad_range (text : Bytes) (reason : Bytes) : Result Bytes Range =
  Err
    Bytes
    Range
    (bytes_concat (bytes_concat b"invalid input range: " (quote_operand_bytes text)) reason)

const too_large_reason : Bytes = b": Value too large for defined data type"

fn decimal (value : Int) : Bytes = bytes_encode (list_char_to_string (render_decimal value))
```

## The order

Each item gets a draw of 16 random octets. The items are then sorted by their
draws with the catalog's `merge_sort`, and the draws are dropped. If no two draws
are equal, each order of the items comes from equally many lists of draws, so
every order is equally likely. No remainder of a draw is taken.

Two equal draws would leave their items in the order in which they came. That is
the only bias. For `n` items the chance that any two draws are equal is below
`n² / 2^129`: for a million items, less than one in 10^26.

```ken
const draw_width : Int = 16

const no_draw : Bytes = b""

-- The items with a draw each. An item without a draw gets an empty one.
fn drawn (a : Type) (draws : List Bytes) (items : List a) : List (Pair Bytes a) =
  match items {
    Nil ↦ Nil (Pair Bytes a);
    Cons item rest ↦
      match draws {
        Nil ↦ Cons (Pair Bytes a) (mk_pair Bytes a no_draw item) (drawn a (Nil Bytes) rest);
        Cons draw more ↦ Cons (Pair Bytes a) (mk_pair Bytes a draw item) (drawn a more rest)
      }
  }

fn by_draw (a : Type) (x : Pair Bytes a) (y : Pair Bytes a) : Bool =
  bytes_ord_leq (pair_fst Bytes a x) (pair_fst Bytes a y)

-- The pure step.
fn shuffled (a : Type) (draws : List Bytes) (items : List a) : List a =
  map
    (Pair Bytes a)
    a
    (pair_snd Bytes a)
    (merge_sort (Pair Bytes a) (by_draw a) (drawn a draws items))
```

`-n` takes the first lines of that order. Any choice of lines is then as likely
as any other, and so is their order.

```ken
fn first_items (a : Type) (most : Int) (items : List a) : List a =
  match items {
    Nil ↦ Nil a;
    Cons item rest ↦
      match leq_int most 0 {
        True ↦ Nil a;
        False ↦ Cons a item (first_items a (sub_int most 1) rest)
      }
  }
```

## Nothing is lost or added

`shuffled_permutes` says that the pure step returns a permutation of its items,
whatever the draws are: too few, too many or all equal. `Perm` is the catalog's:
every item occurs as often in the one list as in the other, for any test of
equality. The theorem says nothing about how likely an order is.

The proof goes through the pairs. Dropping the draws from `drawn` gives the items
back. `merge_sort` returns what the catalog's reference sort returns, which is a
permutation of the pairs under any test, so also under one that looks only at the
items. Counting an item among the pairs under that test is counting it in the
list without draws.

```ken
theorem drawn_items
      (a : Type) (items : List a)
    : (draws : List Bytes)
      → Equal (List a) items (map (Pair Bytes a) a (pair_snd Bytes a) (drawn a draws items)) =
  match items {
    Nil ↦ λdraws. Proved;
    Cons item rest ↦
      λdraws.
        match draws {
          Nil ↦
            cong
              (List a)
              (List a)
              rest
              (map (Pair Bytes a) a (pair_snd Bytes a) (drawn a (Nil Bytes) rest))
              (λlater. Cons a item later)
              (drawn_items a rest (Nil Bytes));
          Cons draw more ↦
            cong
              (List a)
              (List a)
              rest
              (map (Pair Bytes a) a (pair_snd Bytes a) (drawn a more rest))
              (λlater. Cons a item later)
              (drawn_items a rest more)
        }
  }

fn same_item (a : Type) (eqf : a → a → Bool) (x : Pair Bytes a) (y : Pair Bytes a) : Bool =
  eqf (pair_snd Bytes a x) (pair_snd Bytes a y)

theorem count_items
      (a : Type) (eqf : a → a → Bool) (x : a) (pairs : List (Pair Bytes a))
    : Equal Nat
        (count a eqf x (map (Pair Bytes a) a (pair_snd Bytes a) pairs))
        (count (Pair Bytes a) (same_item a eqf) (mk_pair Bytes a no_draw x) pairs) =
  match pairs {
    Nil ↦ Proved;
    Cons pair rest ↦
      let
        item = pair_snd Bytes a pair;
        plain = map (Pair Bytes a) a (pair_snd Bytes a) rest;
        probe = mk_pair Bytes a no_draw x;
        single = count a eqf x (Cons a item (Nil a));
        n = count a eqf x plain;
        m = count (Pair Bytes a) (same_item a eqf) probe rest
      in
        trans
          Nat
          (count a eqf x (Cons a item plain))
          (add n single)
          (count (Pair Bytes a) (same_item a eqf) probe (Cons (Pair Bytes a) pair rest))
          (count_cons a eqf x item plain)
          (trans
            Nat
            (add n single)
            (add m single)
            (count (Pair Bytes a) (same_item a eqf) probe (Cons (Pair Bytes a) pair rest))
            (cong Nat Nat n m (λk. add k single) (count_items a eqf x rest))
            (sym
              Nat
              (count (Pair Bytes a) (same_item a eqf) probe (Cons (Pair Bytes a) pair rest))
              (add m single)
              (count_cons (Pair Bytes a) (same_item a eqf) probe pair rest)))
  }

theorem shuffled_permutes
      (a : Type) (eqf : a → a → Bool) (draws : List Bytes) (items : List a)
    : Perm a eqf items (shuffled a draws items) =
  λx.
    let
      tagged = drawn a draws items;
      plain = map (Pair Bytes a) a (pair_snd Bytes a);
      n = count a eqf x;
      m = count (Pair Bytes a) (same_item a eqf) (mk_pair Bytes a no_draw x);
      reference = sort (Pair Bytes a) (by_draw a) tagged;
      merged = merge_sort (Pair Bytes a) (by_draw a) tagged
    in
      trans
        Nat
        (n items)
        (n (plain tagged))
        (n (plain merged))
        (cong (List a) Nat items (plain tagged) n (drawn_items a items draws))
        (trans
          Nat
          (n (plain tagged))
          (m tagged)
          (n (plain merged))
          (count_items a eqf x tagged)
          (trans
            Nat
            (m tagged)
            (m reference)
            (n (plain merged))
            ((proof perm for sort)
              (Pair Bytes a)
              (by_draw a)
              tagged
              (same_item a eqf)
              (mk_pair Bytes a no_draw x))
            (trans
              Nat
              (m reference)
              (m merged)
              (n (plain merged))
              (cong
                (List (Pair Bytes a))
                Nat
                reference
                merged
                m
                (sym
                  (List (Pair Bytes a))
                  merged
                  reference
                  (merge_sort_agrees
                    (Pair Bytes a)
                    (by_draw a)
                    (λp.
                      λq.
                        (proof total for bytes_ord_leq)
                          (pair_fst Bytes a p)
                          (pair_fst Bytes a q))
                    (λp.
                      λq.
                        λr.
                          (proof trans for bytes_ord_leq)
                            (pair_fst Bytes a p)
                            (pair_fst Bytes a q)
                            (pair_fst Bytes a r))
                    tagged)))
              (sym Nat (n (plain merged)) (m merged) (count_items a eqf x merged)))))
```

## Drawing

One call gives at most 1024 octets, so many draws take several calls. `draw` is
structural recursion on a closed depth, as in `Capability.System.IO.readRange`:
each level runs the level below it twice, so 54 levels make at most 2^54 calls.
It ends as soon as there are enough draws.

```ken
data Drawn = Drew (List Bytes) | NotDrawn Bytes

-- `left` more draws of `width` octets each.
proc draw (width : Int) (left : Int) : HostIO FullAccess Drawn visits [Entropy] =
  draw_more
    width
    loop_doublings
    left
    (Nil Bytes)
    (λ_ _. host_pure FullAccess Drawn (NotDrawn (no_numbers b"File too large")))

proc draw_more
      (width : Int)
      (depth : Nat)
      (left : Int)
      (found : List Bytes)
      (next : Int → List Bytes → HostIO FullAccess Drawn)
    : HostIO FullAccess Drawn
    visits [Entropy] =
  match depth {
    Suc half ↦
      draw_more width half left found (λstill more. draw_more width half still more next);
    Zero ↦
      match leq_int left 0 {
        True ↦ host_pure FullAccess Drawn (Drew found);
        False ↦
          let now : Int =
            smaller left (div_int most_octets width)
          in
            host_bind
              FullAccess
              (Result IOError Bytes)
              Drawn
              (host_entropy
                FullAccess
                (Result IOError Bytes)
                (random_bytes (mul_int now width)))
              (λgiven.
                match given {
                  Err cause ↦
                    host_pure FullAccess Drawn (NotDrawn (no_numbers (io_error_text cause)));
                  Ok octets ↦ next (sub_int left now) (pieces width octets now found)
                })
      }
  }

const most_octets : Int = 1024

fn no_numbers (why : Bytes) : Bytes = bytes_concat b"cannot get random numbers: " why

fn pieces (width : Int) (octets : Bytes) (how_many : Int) (later : List Bytes) : List Bytes =
  counted Bytes sixty_four (λplace. part octets (mul_int place width) width) 0 how_many later

-- `make` of each number from `start` on, `how_many` of them. The list is halved
-- at each level, so 64 levels are enough for 2^64 numbers.
fn counted
      (a : Type) (depth : Nat) (make : Int → a) (start : Int) (how_many : Int) (later : List a)
    : List a =
  match leq_int how_many 1 {
    True ↦
      match leq_int how_many 0 {
        True ↦ later;
        False ↦ Cons a (make start) later
      };
    False ↦
      match depth {
        Zero ↦ later;
        Suc less ↦
          let half : Int =
            div_int how_many 2
          in
            counted
              a
              less
              make
              start
              half
              (counted a less make (add_int start half) (sub_int how_many half) later)
      }
  }

const sixty_four : Nat = mul four (mul four four)

const four : Nat = Suc (Suc (Suc (Suc Zero)))
```

What is to be shuffled is a list of lines, or a range. A range is made into a
list only if more than half of it is to be written.

```ken
data Items = Lines (List Bytes) | Numbers Range

proc write_once
      (writer : Writer) (ending : Bytes) (wanted : Option Int) (items : Items)
    : HostIO FullAccess Outcome
    visits [FS, Console, Entropy] =
  match items {
    Lines lines ↦ write_shuffled Bytes writer ending (λline. line) wanted lines;
    Numbers range ↦
      match range {
        MkRange low size ↦
          let most : Int =
            match wanted {
              None ↦ size;
              Some given ↦ smaller given size
            }
          in
            match leq_int too_many most {
              True ↦ host_pure FullAccess Outcome (Trouble b"memory exhausted");
              False ↦
                match is_short_choice most size {
                  False ↦
                    write_shuffled
                      Int
                      writer
                      ending
                      decimal
                      wanted
                      (counted Int sixty_four (λnumber. number) low size (Nil Int));
                  True ↦
                    host_bind
                      FullAccess
                      Choice
                      Outcome
                      (choose size most)
                      (λchosen.
                        match chosen {
                          NotChosen problem ↦ host_pure FullAccess Outcome (Trouble problem);
                          Chose places ↦
                            write_shuffled
                              Int
                              writer
                              ending
                              (λplace. decimal (add_int low place))
                              (None Int)
                              places
                        })
                }
            }
      }
  }

-- Whether to choose from the range without making a list of it. An empty range
-- has no share to choose by, so it goes the way of a list.
fn is_short_choice (most : Int) (size : Int) : Bool =
  match leq_int most 0 {
    True ↦ False;
    False ↦ leq_int (mul_int most 2) size
  }

-- 2^60. No machine holds a list of so many.
const too_many : Int = 1152921504606846976

proc write_shuffled
      (a : Type)
      (writer : Writer)
      (ending : Bytes)
      (text_of : a → Bytes)
      (wanted : Option Int)
      (items : List a)
    : HostIO FullAccess Outcome
    visits [FS, Console, Entropy] =
  host_bind
    FullAccess
    Drawn
    Outcome
    (draw draw_width (how_many a 0 items))
    (λanswer.
      match answer {
        NotDrawn problem ↦ host_pure FullAccess Outcome (Trouble problem);
        Drew draws ↦
          write_lines
            a
            writer
            ending
            text_of
            (match wanted {
              None ↦ shuffled a draws items;
              Some most ↦ first_items a most (shuffled a draws items)
            })
            b""
      })

fn how_many (a : Type) (before : Int) (items : List a) : Int =
  match items {
    Nil ↦ before;
    Cons _ rest ↦ how_many a (add_int before 1) rest
  }
```

## A few numbers from a large range

`-i 1-1000000000000 -n 3` does not make a list of the range. `choose` draws
places in the range until it has as many different ones as are wanted, and those
are then shuffled as above.

A place comes from a draw of 8 octets, a number below 2^64. The numbers below
2^64 are cut into shares of equal size, one for each place. The place is the
share that the number falls into, and a number past the last share is dropped.
So every place is equally likely. More than half of the numbers fall into a
share, since the range has fewer than 2^64 places.

`choose` draws as many places as are still missing, drops those that it has, and
goes on. It treats all places alike, so every set of the wanted size is equally
likely.

```ken
data Choice = Chose (List Int) | NotChosen Bytes

proc choose (size : Int) (wanted : Int) : HostIO FullAccess Choice visits [Entropy] =
  choose_more
    size
    (div_int two_to_64 size)
    wanted
    rounds
    (Nil Int)
    (λ_. host_pure FullAccess Choice (NotChosen b"the random numbers keep repeating"))

-- `seen` holds the different places so far, in increasing order.
proc choose_more
      (size : Int)
      (share : Int)
      (wanted : Int)
      (depth : Nat)
      (seen : List Int)
      (next : List Int → HostIO FullAccess Choice)
    : HostIO FullAccess Choice
    visits [Entropy] =
  match depth {
    Suc half ↦
      choose_more
        size
        share
        wanted
        half
        seen
        (λmore. choose_more size share wanted half more next);
    Zero ↦
      let missing : Int =
        sub_int wanted (how_many Int 0 seen)
      in
        match leq_int missing 0 {
          True ↦ host_pure FullAccess Choice (Chose seen);
          False ↦
            host_bind
              FullAccess
              Drawn
              Choice
              (draw 8 missing)
              (λanswer.
                match answer {
                  NotDrawn problem ↦ host_pure FullAccess Choice (NotChosen problem);
                  Drew draws ↦
                    next
                      (dedup
                        Int
                        eq_int
                        (merge
                          Int
                          leq_int
                          seen
                          (merge_sort Int leq_int (places size share draws))))
                })
        }
  }

fn places (size : Int) (share : Int) (draws : List Bytes) : List Int =
  match draws {
    Nil ↦ Nil Int;
    Cons draw rest ↦
      let place : Int =
        div_int (number_in 0 (bytes_to_list draw)) share
      in
        match leq_int size place {
          True ↦ places size share rest;
          False ↦ Cons Int place (places size share rest)
        }
  }

fn number_in (before : Int) (octets : List UInt8) : Int =
  match octets {
    Nil ↦ before;
    Cons octet rest ↦ number_in (add_int (mul_int before 256) (uint8_to_int octet)) rest
  }
```

A round finds each missing place with a chance above one in four: the number
falls into a share more than half of the time, and at most half of the places are
taken. After 1024 rounds the run ends with a message. For fewer than 2^60 numbers
the chance of that is below one in 10^100, unless the host's random numbers are
broken.

```ken
-- 2^10 rounds.
const rounds : Nat = mul (Suc four) (Suc (Suc Zero))
```

## Repeating

With `-r` each line is drawn anew, by its place, as above. Without `-n` the run
ends only when the output fails. For lines, the places lead into a tree, so that
a late line takes no longer to find than an early one.

```ken
proc write_repeated
      (writer : Writer) (ending : Bytes) (wanted : Option Int) (items : Items)
    : HostIO FullAccess Outcome
    visits [FS, Console, Entropy] =
  match items {
    Lines lines ↦
      let size : Int =
        how_many Bytes 0 lines
      in
        match planted sixty_four size lines {
          MkPlanted tree _ ↦ repeat_places writer ending wanted size (line_at tree)
        };
    Numbers range ↦
      match range {
        MkRange low size ↦
          repeat_places writer ending wanted size (λplace. decimal (add_int low place))
      }
  }

proc repeat_places
      (writer : Writer)
      (ending : Bytes)
      (wanted : Option Int)
      (size : Int)
      (text_at : Int → Bytes)
    : HostIO FullAccess Outcome
    visits [FS, Console, Entropy] =
  match leq_int size 0 {
    True ↦ host_pure FullAccess Outcome (Trouble b"no lines to repeat");
    False ↦
      repeat_more
        writer
        (λplace. bytes_concat (text_at place) ending)
        size
        (div_int two_to_64 size)
        loop_doublings
        wanted
        (λ_. host_pure FullAccess Outcome (Trouble (write_error b"File too large")))
  }

-- Writes up to 128 lines, whose draws fill one call.
proc repeat_more
      (writer : Writer)
      (line_of : Int → Bytes)
      (size : Int)
      (share : Int)
      (depth : Nat)
      (left : Option Int)
      (next : Option Int → HostIO FullAccess Outcome)
    : HostIO FullAccess Outcome
    visits [FS, Console, Entropy] =
  match depth {
    Suc half ↦
      repeat_more
        writer
        line_of
        size
        share
        half
        left
        (λstill. repeat_more writer line_of size share half still next);
    Zero ↦
      match none_wanted left {
        True ↦ host_pure FullAccess Outcome Written;
        False ↦
          host_bind
            FullAccess
            Drawn
            Outcome
            (draw
              8
              (match left {
                None ↦ 128;
                Some most ↦ smaller most 128
              }))
            (λanswer.
              match answer {
                NotDrawn problem ↦ host_pure FullAccess Outcome (Trouble problem);
                Drew draws ↦
                  let
                    now : List Int = places size share draws;
                    text : Bytes = texts_at line_of now b""
                  in
                    host_bind
                      FullAccess
                      (Option Outcome)
                      Outcome
                      (writer text)
                      (λfailed.
                        match failed {
                          Some outcome ↦ host_pure FullAccess Outcome outcome;
                          None ↦
                            next
                              (match left {
                                None ↦ None Int;
                                Some most ↦ Some Int (sub_int most (how_many Int 0 now))
                              })
                        })
              })
      }
  }

fn texts_at (line_of : Int → Bytes) (now : List Int) (before : Bytes) : Bytes =
  match now {
    Nil ↦ before;
    Cons place rest ↦ texts_at line_of rest (bytes_concat before (line_of place))
  }

-- A fork holds how many lines are in its first half.
data Tree = Bare | Leaf Bytes | Fork Int Tree Tree

-- A tree, and the lines after those in it.
data Planted = MkPlanted Tree (List Bytes)

-- The first `size` lines as a tree. As in `counted`, 64 levels are enough.
fn planted (depth : Nat) (size : Int) (lines : List Bytes) : Planted =
  match leq_int size 1 {
    True ↦
      match lines {
        Nil ↦ MkPlanted Bare lines;
        Cons line rest ↦ MkPlanted (Leaf line) rest
      };
    False ↦
      match depth {
        Zero ↦ MkPlanted Bare lines;
        Suc less ↦
          let half : Int =
            div_int size 2
          in
            match planted less half lines {
              MkPlanted first others ↦
                match planted less (sub_int size half) others {
                  MkPlanted second rest ↦ MkPlanted (Fork half first second) rest
                }
            }
      }
  }

fn line_at (tree : Tree) (place : Int) : Bytes =
  match tree {
    Bare ↦ b"";
    Leaf line ↦ line;
    Fork half first second ↦
      match leq_int half place {
        True ↦ line_at second (sub_int place half);
        False ↦ line_at first place
      }
  }
```

## Reading

FILE is read whole, 4096 octets at a time, and cut into lines. A last line
without an end counts as a line, and gets one when it is written. The host takes
an empty name for the working directory, so the tool answers for one itself.

```ken
data Gathered = Found Items | NotRead Bytes

proc gather
      (cap : Cap FullAccess) (end : UInt8) (source : Source)
    : HostIO FullAccess Gathered
    visits [FS, Console] =
  match source {
    Given lines ↦ host_pure FullAccess Gathered (Found (Lines lines));
    Between range ↦ host_pure FullAccess Gathered (Found (Numbers range));
    Contents name ↦
      match name {
        b"-" ↦
          host_bind
            FullAccess
            (FileFold Text)
            Gathered
            (foldStdin FullAccess Text nothing_read (with_chunk end))
            (λended. host_pure FullAccess Gathered (gathered name ended));
        b"" ↦
          host_pure FullAccess Gathered (NotRead (about name (io_error_text IOError.NotFound)));
        _ ↦
          host_bind
            FullAccess
            (FileFold Text)
            Gathered
            (foldFile FullAccess Text cap name nothing_read (with_chunk end))
            (λended. host_pure FullAccess Gathered (gathered name ended))
      }
  }

fn gathered (name : Bytes) (ended : FileFold Text) : Gathered =
  match ended {
    FileFolded text ↦ Found (Lines (all_lines text));
    FileUnopenable cause ↦ NotRead (about name (io_error_text cause));
    FileUnreadable _ e ↦ NotRead (read_error (resource_reason e));
    FileExceeded _ ↦ too_long
  }

const too_long : Gathered = NotRead (read_error b"File too large")

fn line_end (ending : LineEnd) : UInt8 =
  match ending {
    Newline ↦ 10;
    Nul ↦ 0
  }

-- The lines that have ended, newest first, and the text of the next one.
data Text = MkText (List Bytes) Bytes

const nothing_read : Text = MkText (Nil Bytes) b""

fn with_chunk (end : UInt8) (text : Text) (chunk : Bytes) : Text =
  match text {
    MkText lines before ↦ cut_lines end lines before chunk 0 0 (bytes_to_list chunk)
  }

-- `before` and the chunk from `start` are the current line; `at` is the place of
-- the first octet of `octets` in the chunk.
fn cut_lines
      (end : UInt8)
      (lines : List Bytes)
      (before : Bytes)
      (chunk : Bytes)
      (start : Int)
      (at : Int)
      (octets : List UInt8)
    : Text =
  match octets {
    Nil ↦ MkText lines (bytes_concat before (part chunk start (sub_int at start)));
    Cons octet rest ↦
      match eq_int (uint8_to_int octet) (uint8_to_int end) {
        False ↦ cut_lines end lines before chunk start (add_int at 1) rest;
        True ↦
          cut_lines
            end
            (Cons Bytes (bytes_concat before (part chunk start (sub_int at start))) lines)
            b""
            chunk
            (add_int at 1)
            (add_int at 1)
            rest
      }
  }

fn all_lines (text : Text) : List Bytes =
  match text {
    MkText lines before ↦
      match eq_int (bytes_length before) 0 {
        True ↦ reverse Bytes lines;
        False ↦ reverse_onto Bytes lines (Cons Bytes before (Nil Bytes))
      }
  }

-- The size of the buffer for `-o`.
const chunk_capacity : Int = 4096
```

## Writing

The lines are written in texts of about 4096 octets. The writing is a function,
so a file and standard output share the code above. A `withResource` or
`withBuffer` whose release fails keeps the body's error but not its value, so
every body here returns its result as an error.

```ken
-- None if all was written, or else how the run ends.
const Writer : Type = Bytes → HostIO FullAccess (Option Outcome)

-- Trouble holds the message. `Unread`: nobody reads the pipe that the output goes to.
data Outcome = Written | Trouble Bytes | Unread

proc write_lines
      (a : Type)
      (writer : Writer)
      (ending : Bytes)
      (text_of : a → Bytes)
      (items : List a)
      (text : Bytes)
    : HostIO FullAccess Outcome
    visits [FS, Console] =
  match items {
    Nil ↦
      match eq_int (bytes_length text) 0 {
        True ↦ host_pure FullAccess Outcome Written;
        False ↦ write_then writer text (host_pure FullAccess Outcome Written)
      };
    Cons item rest ↦
      let more : Bytes =
        bytes_concat text (bytes_concat (text_of item) ending)
      in
        match leq_int chunk_capacity (bytes_length more) {
          False ↦ write_lines a writer ending text_of rest more;
          True ↦ write_then writer more (write_lines a writer ending text_of rest b"")
        }
  }

proc write_then
      (writer : Writer) (text : Bytes) (later : HostIO FullAccess Outcome)
    : HostIO FullAccess Outcome
    visits [FS, Console] =
  host_bind
    FullAccess
    (Option Outcome)
    Outcome
    (writer text)
    (λfailed.
      match failed {
        None ↦ later;
        Some outcome ↦ host_pure FullAccess Outcome outcome
      })

proc to_output
      (cap : Cap FullAccess) (output : Option Bytes) (body : Writer → HostIO FullAccess Outcome)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Entropy] =
  match output {
    None ↦ host_bind FullAccess Outcome ExitCode (body put) end_with;
    Some name ↦
      match name {
        b"" ↦ stop FullAccess b"shuf" (about name (io_error_text IOError.NotFound));
        _ ↦
          host_bind
            FullAccess
            (Result FileError (ResourceBracketResult Outcome Outcome))
            ExitCode
            (withResource
              FullAccess
              Outcome
              Outcome
              cap
              name
              (ResourceOpenMode.ResourceWriteCreate CreatePolicy.CreateOrTruncate)
              (λfile.
                resource_as_error
                  FullAccess
                  Outcome
                  (with_buffer (λbuffer. body (write_file file buffer)))))
            (λdone.
              match done {
                Err (MkFileError _ _ cause) ↦
                  stop FullAccess b"shuf" (about name (io_error_text cause));
                Ok bracket ↦ end_with (closed (resource_bracket_end Outcome bracket))
              })
      }
  }

proc with_buffer
      (body : BufferHandle → HostIO FullAccess Outcome)
    : HostIO FullAccess Outcome
    visits [FS, Console, Entropy] =
  host_bind
    FullAccess
    (Result ResourceError (ResourceBracketResult Outcome Outcome))
    Outcome
    (withBuffer
      FullAccess
      Outcome
      Outcome
      chunk_capacity
      (λbuffer. resource_as_error FullAccess Outcome (body buffer)))
    (λdone.
      host_pure
        FullAccess
        Outcome
        (match done {
          Err e ↦ Trouble (write_error (resource_reason e));
          Ok bracket ↦ closed (resource_bracket_end Outcome bracket)
        }))

-- A failed close is a failed write, unless something failed before it.
fn closed (ended : ResourceEnd Outcome) : Outcome =
  match ended {
    ResourceReleased outcome ↦ outcome;
    ResourceNoValue e ↦ Trouble (write_error (resource_reason e));
    ResourceUnreleased outcome e ↦
      match outcome {
        Written ↦ Trouble (write_error (resource_reason e));
        Trouble problem ↦ Trouble problem;
        Unread ↦ Unread
      }
  }

proc put (text : Bytes) : HostIO FullAccess (Option Outcome) visits [Console] =
  host_bind
    FullAccess
    (Result IOError Unit)
    (Option Outcome)
    (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout text))
    (λwritten.
      host_pure
        FullAccess
        (Option Outcome)
        (match written {
          Ok _ ↦ None Outcome;
          Err cause ↦
            match is_broken_pipe cause {
              True ↦ Some Outcome Unread;
              False ↦ Some Outcome (Trouble (write_error (io_error_text cause)))
            }
        }))
```

`writeNextBytes` takes at most what the buffer holds. A long line makes a longer
text, so `write_file` cuts it into pieces, with a loop like the one in `draw`.

```ken
proc write_file
      (file : Resource ResourceKind.FsHandle) (buffer : BufferHandle) (text : Bytes)
    : HostIO FullAccess (Option Outcome)
    visits [FS] =
  write_pieces
    file
    buffer
    loop_doublings
    text
    (λ_.
      host_pure
        FullAccess
        (Option Outcome)
        (Some Outcome (Trouble (write_error b"File too large"))))

proc write_pieces
      (file : Resource ResourceKind.FsHandle)
      (buffer : BufferHandle)
      (depth : Nat)
      (text : Bytes)
      (next : Bytes → HostIO FullAccess (Option Outcome))
    : HostIO FullAccess (Option Outcome)
    visits [FS] =
  match depth {
    Suc half ↦
      write_pieces file buffer half text (λleft. write_pieces file buffer half left next);
    Zero ↦
      let left : Int =
        sub_int (bytes_length text) chunk_capacity
      in
        match leq_int left 0 {
          True ↦
            write_piece file buffer text (host_pure FullAccess (Option Outcome) (None Outcome));
          False ↦
            write_piece
              file
              buffer
              (part text 0 chunk_capacity)
              (next (part text chunk_capacity left))
        }
  }

proc write_piece
      (file : Resource ResourceKind.FsHandle)
      (buffer : BufferHandle)
      (piece : Bytes)
      (later : HostIO FullAccess (Option Outcome))
    : HostIO FullAccess (Option Outcome)
    visits [FS] =
  host_bind
    FullAccess
    (Result ResourceError Unit)
    (Option Outcome)
    (writeNextBytes FullAccess file buffer piece)
    (λwritten.
      match written {
        Err e ↦
          host_pure
            FullAccess
            (Option Outcome)
            (Some Outcome (Trouble (write_error (resource_reason e))));
        Ok _ ↦ later
      })
```

## Messages

A name is printed bare in a message unless it needs quotes. The reason is the C
library's text for the host's error.

```ken
proc end_with (outcome : Outcome) : HostIO FullAccess ExitCode visits [Console] =
  match outcome {
    Written ↦ host_pure FullAccess ExitCode ExitCode.Success;
    Trouble problem ↦ stop FullAccess b"shuf" problem;
    Unread ↦ host_pure FullAccess ExitCode failure
  }

fn about (name : Bytes) (why : Bytes) : Bytes = around (shell_escape_bytes name) b": " why

fn read_error (why : Bytes) : Bytes = bytes_concat b"read error: " why

fn write_error (why : Bytes) : Bytes = bytes_concat b"write error: " why

-- A part of the text. The callers ask only for what is there.
fn part (text : Bytes) (start : Int) (length : Int) : Bytes =
  match bytes_slice text start length {
    None ↦ b"";
    Some found ↦ found
  }

-- A host error has the C library's text. Every other resource failure is the
-- tool's own and has no errno.
fn resource_reason (failure : ResourceError) : Bytes =
  match resource_io_error failure {
    Some cause ↦ io_error_text cause;
    None ↦ b"Unrecognized error"
  }
```

## Exit codes

| Code | When |
|---|---|
| 0 | every line was written |
| 1 | the arguments were refused, a file failed, there was nothing to repeat, or there were no random numbers |

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row:

- **`--random-source`** ends the run with `shuf: unsupported option
  '--random-source'` and exit 1.
- **`--help` and `--version`** print this tool's own text.
- **Without random numbers** the tool prints
  `cannot get random numbers: Operation not supported`. If the host's random
  octets never change, a short choice from a range ends after 1024 rounds with
  `the random numbers keep repeating`. Both exit 1.
- **`-o new/`**, where `new` is not there, gives `No such file or directory`. GNU
  gives `Is a directory`.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool exits with 1. Neither prints anything about it.
- **Closed standard streams.** A closed standard input is empty and a closed
  standard output takes everything, with exit 0. GNU prints
  `Bad file descriptor` and exits 1.

One difference has no row. For a range of 2^60 numbers or more that has to be
held, the tool prints `memory exhausted`, as GNU does. GNU also prints it for any
smaller range that its memory cannot hold. This tool's run would then be ended by
the system.

Three loops are bounded by 2^54 steps: the reads, the calls for random octets and
the calls that repeat lines. Past the bound the run would end with a message that
says `File too large`, and exit 1. No real run gets there. A step of the last loop
writes 128 lines and took 0.27 seconds, so its bound is over 100 million years
away. The steps of the other two read 4096 octets, or draw up to 1024 octets, and
the results are held, so memory runs out first.

## Time and memory

Single runs with a debug build of `ken` on a shared, busy machine, in seconds of
processor time. About 14 of them go to checking the program and its proofs.

| Command | Time |
|---|---|
| `-i 1-1000 -n 3` | 14 |
| `-i 1-1000000000000 -n 3` | 14 |
| `-r -n 12800 -i 1-3` | 41 |
| 10,000 lines of 5 digits | 152 |
| the same file with `examples/sort` | 567 |

The run on 10,000 lines took 115 MiB at its peak. The lines are held, and so is a
draw for each.

**Memory of a native build.** The same holds there, and the build's profile sets
the limit. With 1,572,864 nodes, a file of 4,000 lines of 5 digits has room and
one of 4,100 does not: the program ends by SIGABRT, and it names the limit on
standard error. With four times every limit of that profile, the 10,000 lines
took 1.8 s and 604 MiB at the peak.

## Authoring findings

- **The tool builds natively.** `ken native-build` took 33 s of processor time
  with an optimised build of `ken`. The program equals `ken run` in 20 command
  lines and GNU in 1500 random ones: the exit status, the messages, and the lines
  put in order, or their number where only some are drawn. The test's rows run
  the tool under `ken run` only.
- **A zero divisor is a fault in Ken.** `ken run` then stops with
  `div_int has zero divisor` and exit code 101. An empty range led there in an
  early version, so `is_short_choice` asks for an empty one first.
- **Copied code.** The bounded loops of `draw` and `write_pieces` follow
  `examples/uniq`. No catalog package holds a write of more octets than a buffer
  holds.
- **`result` cannot name a parameter.** It gives `UnboundName`.
