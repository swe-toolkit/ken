# `PercentTemplate` — lossless percent template scanning

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

`stat -c` and `date +FORMAT` both read directives beginning with `%`,
but they disagree on what the directive can take. The scanner accepts
the dialect as data and retains the exact spelling of each segment,
without deciding what any directive prints.

## Definition

```ken
import Core.Classes.LawfulClasses
  (IsTrue, bool_and, bool_not, uint8_deceq_eq, uint8_deceq_sound)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived (list_append)

import Data.Collections.List (length)

import Data.Numeric.Nat.Arithmetic (add)

import Data.Text.Translate (byte_member)

pub data ModifierRule = MkModifierRule (List UInt8) Bool (Option (List UInt8))

pub data PercentDialect = MkPercentDialect (List UInt8) Bool (List ModifierRule) Bool

pub data PercentPrefix =
  MkPercentPrefix (List UInt8) (List UInt8) (Option (List UInt8)) (List UInt8)

pub data PercentSegment =
  PercentLiteral (List UInt8)
  | PercentDirective PercentPrefix UInt8
  | PercentUnfinished PercentPrefix

export MkModifierRule,
  MkPercentDialect,
  MkPercentPrefix,
  PercentLiteral,
  PercentDirective,
  PercentUnfinished

pub const stat_percent_dialect : PercentDialect =
  MkPercentDialect
    (bytes_to_list b"-+ #0'I")
    True
    (Cons
      ModifierRule
      (MkModifierRule (bytes_to_list b"HL") False (Some (List UInt8) (bytes_to_list b"dr")))
      (Nil ModifierRule))
    False

pub const date_percent_dialect : PercentDialect =
  MkPercentDialect
    (bytes_to_list b"-_0^#+")
    False
    (Cons ModifierRule (MkModifierRule (bytes_to_list b"EO") False (None (List UInt8)))
    (Cons
      ModifierRule
      (MkModifierRule (bytes_to_list b":") True (Some (List UInt8) (bytes_to_list b"z")))
    (Nil ModifierRule)))
    True

pub fn scan_percent_template (d : PercentDialect) (input : Bytes) : List PercentSegment =
  scan_from d Zero (bytes_to_list input)

pub fn percent_segment_octets (s : PercentSegment) : List UInt8 =
  match s {
    PercentLiteral xs ↦ xs;
    PercentDirective p f ↦
      Cons UInt8 percent_byte (list_append UInt8 (prefix_octets p) (Cons UInt8 f (Nil UInt8)));
    PercentUnfinished p ↦ Cons UInt8 percent_byte (prefix_octets p)
  }

pub fn percent_segments_octets (ss : List PercentSegment) : List UInt8 =
  match ss {
    Nil ↦ Nil UInt8;
    Cons s rest ↦ list_append UInt8 (percent_segment_octets s) (percent_segments_octets rest)
  }

fn scan_from (d : PercentDialect) (skip : Nat) (xs : List UInt8) : List PercentSegment =
  match xs {
    Nil ↦ Nil PercentSegment;
    Cons b rest ↦
      match skip {
        Suc k ↦ scan_from d k rest;
        Zero ↦
          let s : PercentSegment =
            segment_at d b rest
          in
            Cons
              PercentSegment
              s
              (scan_from d (count (tail_of (percent_segment_octets s))) rest)
      }
  }

fn segment_at (d : PercentDialect) (b : UInt8) (rest : List UInt8) : PercentSegment =
  segment_choice d b rest (is_percent b)

fn directive_at (d : PercentDialect) (xs : List UInt8) : PercentSegment =
  match d {
    MkPercentDialect flags precise rules restart ↦
      let p : PercentPrefix =
        parsed_prefix flags precise rules xs
      in
        finish restart p (after (prefix_octets p) xs)
  }

fn finish (restart : Bool) (prefix : PercentPrefix) (xs : List UInt8) : PercentSegment =
  match xs {
    Nil ↦ PercentUnfinished prefix;
    Cons f _ ↦ finish_choice prefix f (can_restart restart prefix f)
  }

fn precision_at (precise : Bool) (xs : List UInt8) : Option (List UInt8) =
  match precise {
    False ↦ None (List UInt8);
    True ↦
      match xs {
        Nil ↦ None (List UInt8);
        Cons c rest ↦ precision_step (is_dot c) rest
      }
  }

fn modifiers_at (rules : List ModifierRule) (xs : List UInt8) : List UInt8 =
  match rules {
    Nil ↦ Nil UInt8;
    Cons r more ↦
      let m : List UInt8 =
        modifier_at r xs
      in
        list_append UInt8 m (modifiers_at more (after m xs))
  }

fn modifier_at (r : ModifierRule) (xs : List UInt8) : List UInt8 =
  match r {
    MkModifierRule set repeats before ↦ filter_follower before (modifier_run set repeats xs) xs
  }

fn first_in (set : List UInt8) (xs : List UInt8) : List UInt8 =
  match xs {
    Nil ↦ Nil UInt8;
    Cons c _ ↦
      match byte_member set c {
        True ↦ Cons UInt8 c (Nil UInt8);
        False ↦ Nil UInt8
      }
  }

fn starts_in (set : List UInt8) (xs : List UInt8) : Bool =
  match xs {
    Nil ↦ False;
    Cons c _ ↦ byte_member set c
  }

fn prefix_octets (p : PercentPrefix) : List UInt8 =
  match p {
    MkPercentPrefix fs w pr m ↦
      list_append UInt8 fs (list_append UInt8 w (list_append UInt8 (precision_octets pr) m))
  }

fn precision_octets (p : Option (List UInt8)) : List UInt8 =
  match p {
    None ↦ Nil UInt8;
    Some ds ↦ Cons UInt8 (46 : UInt8) ds
  }

fn span (accept : UInt8 → Bool) (xs : List UInt8) : List UInt8 =
  match xs {
    Nil ↦ Nil UInt8;
    Cons c rest ↦
      match accept c {
        True ↦ Cons UInt8 c (span accept rest);
        False ↦ Nil UInt8
      }
  }

fn after (taken : List UInt8) (xs : List UInt8) : List UInt8 =
  match taken {
    Nil ↦ xs;
    Cons _ more ↦
      match xs {
        Nil ↦ Nil UInt8;
        Cons _ rest ↦ after more rest
      }
  }

fn tail_of (xs : List UInt8) : List UInt8 =
  match xs {
    Nil ↦ Nil UInt8;
    Cons _ rest ↦ rest
  }

fn count (xs : List UInt8) : Nat = length UInt8 xs

fn empty (xs : List UInt8) : Bool =
  match xs {
    Nil ↦ True;
    Cons _ _ ↦ False
  }

fn is_percent (c : UInt8) : Bool = uint8_deceq_eq c percent_byte

fn is_digit (c : UInt8) : Bool =
  bool_and (leq_int (48 : Int) (uint8_to_int c)) (leq_int (uint8_to_int c) (57 : Int))

-- The checker reads a claimed run and the byte after it. It does not
-- find the run by applying span to the original input.
fn no_head (accept : UInt8 → Bool) (xs : List UInt8) : Bool =
  match xs {
    Nil ↦ True;
    Cons b _ ↦ bool_not (accept b)
  }

fn bytes_all (accept : UInt8 → Bool) (xs : List UInt8) : Bool =
  match xs {
    Nil ↦ True;
    Cons b rest ↦ bool_and (accept b) (bytes_all accept rest)
  }

fn span_boundary (accept : UInt8 → Bool) (taken : List UInt8) (remaining : List UInt8) : Bool =
  bool_and (bytes_all accept taken) (no_head accept remaining)

fn fits (taken : List UInt8) (input : List UInt8) : Omega =
  Equal (List UInt8) (list_append UInt8 taken (after taken input)) input

fn first_octets (xs : List UInt8) : List UInt8 =
  match xs {
    Nil ↦ Nil UInt8;
    Cons c _ ↦ Cons UInt8 c (Nil UInt8)
  }

fn keep_if (p : Bool) (xs : List UInt8) : List UInt8 =
  match p {
    True ↦ xs;
    False ↦ Nil UInt8
  }

const dot_byte : UInt8 = (46 : UInt8)

fn is_dot (c : UInt8) : Bool = uint8_deceq_eq c dot_byte

fn precision_step (flag : Bool) (rest : List UInt8) : Option (List UInt8) =
  match flag {
    True ↦ Some (List UInt8) (span is_digit rest);
    False ↦ None (List UInt8)
  }

fn modifier_run (set : List UInt8) (repeats : Bool) (xs : List UInt8) : List UInt8 =
  match repeats {
    True ↦ span (byte_member set) xs;
    False ↦ first_in set xs
  }

fn parsed_prefix
      (flags : List UInt8) (precise : Bool) (rules : List ModifierRule) (xs : List UInt8)
    : PercentPrefix =
  let
    fs : List UInt8 = span (byte_member flags) xs;
    r1 : List UInt8 = after fs xs;
    w : List UInt8 = span is_digit r1;
    r2 : List UInt8 = after w r1;
    p : Option (List UInt8) = precision_at precise r2;
    r3 : List UInt8 = after (precision_octets p) r2
  in
    MkPercentPrefix fs w p (modifiers_at rules r3)

fn finish_choice (prefix : PercentPrefix) (c : UInt8) (stop : Bool) : PercentSegment =
  match stop {
    True ↦ PercentUnfinished prefix;
    False ↦ PercentDirective prefix c
  }

fn segment_choice
      (d : PercentDialect) (c : UInt8) (rest : List UInt8) (percent : Bool)
    : PercentSegment =
  match percent {
    True ↦ directive_at d rest;
    False ↦ PercentLiteral (Cons UInt8 c (span (λb. bool_not (is_percent b)) rest))
  }

fn skip_bytes (n : Nat) (xs : List UInt8) : List UInt8 =
  match xs {
    Nil ↦ Nil UInt8;
    Cons c rest ↦
      match n {
        Zero ↦ Cons UInt8 c rest;
        Suc k ↦ skip_bytes k rest
      }
  }

fn segment_has_head (s : PercentSegment) : Bool = bool_not (empty (percent_segment_octets s))

const percent_byte : UInt8 = (37 : UInt8)

fn valid_segments
      (check : PercentSegment → List UInt8 → Bool) (ss : List PercentSegment)
    : Bool =
  match ss {
    Nil ↦ True;
    Cons s more ↦ bool_and (check s (percent_segments_octets more)) (valid_segments check more)
  }

fn literal_octet (c : UInt8) : Bool = bool_not (is_percent c)

fn literal_valid_after (s : PercentSegment) (left : List UInt8) : Bool =
  match s {
    PercentLiteral xs ↦ bool_and (bool_not (empty xs)) (span_boundary literal_octet xs left);
    PercentDirective _ _ ↦ True;
    PercentUnfinished _ ↦ True
  }

-- If there is a byte after a valid literal it is `%`. Consequently no
-- two literals can be adjacent in a list accepted by this checker.

pub fn percent_literals_valid (ss : List PercentSegment) : Bool =
  valid_segments literal_valid_after ss

-- An independent rule observer counts accepted bytes. It never obtains
-- the scanner's modifier list and never calls the rule picker.
data RuleCount = MkRuleCount Nat (List UInt8)

fn count_of (r : RuleCount) : Nat =
  match r {
    MkRuleCount n _ ↦ n
  }

fn left_of (r : RuleCount) : List UInt8 =
  match r {
    MkRuleCount _ xs ↦ xs
  }

fn advance_count (r : RuleCount) : RuleCount =
  match r {
    MkRuleCount n xs ↦ MkRuleCount (Suc n) xs
  }

fn inspect_run (set : List UInt8) (repeats : Bool) (xs : List UInt8) : RuleCount =
  match xs {
    Nil ↦ MkRuleCount Zero (Nil UInt8);
    Cons c rest ↦
      match byte_member set c {
        False ↦ MkRuleCount Zero (Cons UInt8 c rest);
        True ↦
          match repeats {
            False ↦ MkRuleCount (Suc Zero) rest;
            True ↦ advance_count (inspect_run set repeats rest)
          }
      }
  }

fn inspect_rule (rule : ModifierRule) (xs : List UInt8) : RuleCount =
  match rule {
    MkModifierRule set repeats before ↦ project_rule before xs (inspect_run set repeats xs)
  }

fn inspect_rules (rules : List ModifierRule) (xs : List UInt8) : Nat =
  match rules {
    Nil ↦ Zero;
    Cons rule rest ↦
      let seen : RuleCount =
        inspect_rule rule xs
      in
        add (count_of seen) (inspect_rules rest (left_of seen))
  }

fn modifiers_valid
      (rules : List ModifierRule) (m : List UInt8) (remaining : List UInt8)
    : Bool =
  eq_nat (count m) (inspect_rules rules (list_append UInt8 m remaining))

fn run_cons_case
      (set : List UInt8) (repeats : Bool) (c : UInt8) (rest : List UInt8) (yes : Bool)
    : List UInt8 =
  match repeats {
    True ↦ span_step (byte_member set) c rest yes;
    False ↦ keep_if yes (Cons UInt8 c (Nil UInt8))
  }

fn count_cons_case
      (set : List UInt8) (repeats : Bool) (c : UInt8) (rest : List UInt8) (yes : Bool)
    : RuleCount =
  match yes {
    False ↦ MkRuleCount Zero (Cons UInt8 c rest);
    True ↦
      match repeats {
        False ↦ MkRuleCount (Suc Zero) rest;
        True ↦ advance_count (inspect_run set repeats rest)
      }
  }

fn project_rule
      (before : Option (List UInt8)) (xs : List UInt8) (seen : RuleCount)
    : RuleCount =
  match before {
    None ↦ seen;
    Some next ↦
      match starts_in next (left_of seen) {
        True ↦ seen;
        False ↦ MkRuleCount Zero xs
      }
  }

fn filter_follower
      (before : Option (List UInt8)) (run : List UInt8) (xs : List UInt8)
    : List UInt8 =
  match before {
    None ↦ run;
    Some next ↦ keep_if (starts_in next (after run xs)) run
  }

fn follower_count (xs : List UInt8) (run : List UInt8) (yes : Bool) : RuleCount =
  match yes {
    True ↦ MkRuleCount (count run) (after run xs);
    False ↦ MkRuleCount Zero xs
  }

fn eq_nat (n : Nat) (m : Nat) : Bool =
  match n {
    Zero ↦
      match m {
        Zero ↦ True;
        Suc _ ↦ False
      };
    Suc k ↦
      match m {
        Zero ↦ False;
        Suc j ↦ eq_nat k j
      }
  }

fn precision_valid (on : Bool) (p : Option (List UInt8)) (remaining : List UInt8) : Bool =
  match p {
    None ↦
      match on {
        False ↦ True;
        True ↦ no_head is_dot remaining
      };
    Some ds ↦ bool_and on (span_boundary is_digit ds remaining)
  }

fn prefix_valid
      (flags : List UInt8)
      (on : Bool)
      (rules : List ModifierRule)
      (p : PercentPrefix)
      (remaining : List UInt8)
    : Bool =
  match p {
    MkPercentPrefix fs w pr m ↦
      let
        mr : List UInt8 = list_append UInt8 m remaining;
        pmr : List UInt8 = list_append UInt8 (precision_octets pr) mr;
        wpmr : List UInt8 = list_append UInt8 w pmr
      in
        bool_and
          (span_boundary (byte_member flags) fs wpmr)
          (bool_and
            (span_boundary is_digit w pmr)
            (bool_and (precision_valid on pr mr) (modifiers_valid rules m remaining)))
  }

fn can_restart (restart : Bool) (p : PercentPrefix) (c : UInt8) : Bool =
  bool_and restart (bool_and (is_percent c) (bool_not (empty (prefix_octets p))))

fn unfinished_valid (restart : Bool) (p : PercentPrefix) (remaining : List UInt8) : Bool =
  match remaining {
    Nil ↦ True;
    Cons c _ ↦ can_restart restart p c
  }

fn directive_valid_after
      (d : PercentDialect) (s : PercentSegment) (remaining : List UInt8)
    : Bool =
  match d {
    MkPercentDialect flags on rules restart ↦
      match s {
        PercentLiteral _ ↦ True;
        PercentDirective p c ↦
          bool_and
            (prefix_valid flags on rules p (Cons UInt8 c remaining))
            (bool_not (can_restart restart p c));
        PercentUnfinished p ↦
          bool_and
            (prefix_valid flags on rules p remaining)
            (unfinished_valid restart p remaining)
      }
  }

pub fn percent_directives_valid (d : PercentDialect) (ss : List PercentSegment) : Bool =
  valid_segments (directive_valid_after d) ss
```

## Using it

Scan `b"%E:z"` with `date_percent_dialect` to get one directive with
modifier bytes `E:` and final byte `z`. With `stat_percent_dialect`, it
is a directive with final byte `E` followed by a literal `:z`. Either
client can obtain the original spelling with `percent_segment_octets`.

## Laws & proofs

Each span splits its byte list without changing either half. The scanner's
skip-count invariant then identifies its reconstructed suffix with the
unconsumed input. The literal proof checks the bytes of each run and the
byte after it. For directives, the checker validates flag, digit and
precision boundaries directly. It counts the bytes accepted by the
modifier rules on the reconstructed suffix and checks that count against
the claimed modifier field. It does not obtain the scanner's chosen
list or call its picker. The proofs connect each of those observations to
the corresponding phase and to the actual suffix at the next segment.

```ken
theorem span_merge
      (accept : UInt8 → Bool) (xs : List UInt8)
    : Equal (List UInt8) (list_append UInt8 (span accept xs) (after (span accept xs) xs)) xs =
  match xs {
    Nil ↦ Proved;
    Cons c rest ↦ span_merge_case accept c rest (accept c) (span_merge accept rest)
  }

-- Name the actual tested Boolean; the theorem's branches specialize its
-- exact occurrences rather than relying on conversion to refine a term.
fn span_step (accept : UInt8 → Bool) (c : UInt8) (rest : List UInt8) (yes : Bool) : List UInt8 =
  match yes {
    True ↦ Cons UInt8 c (span accept rest);
    False ↦ Nil UInt8
  }

theorem span_merge_case
      (accept : UInt8 → Bool)
      (c : UInt8)
      (rest : List UInt8)
      (yes : Bool)
      (ih : Equal
        (List UInt8)
        (list_append UInt8 (span accept rest) (after (span accept rest) rest))
        rest)
    : Equal
        (List UInt8)
        (list_append
          UInt8
          (span_step accept c rest yes)
          (after (span_step accept c rest yes) (Cons UInt8 c rest)))
        (Cons UInt8 c rest) =
  match yes {
    True ↦
      cong
        (List UInt8)
        (List UInt8)
        (list_append UInt8 (span accept rest) (after (span accept rest) rest))
        rest
        (Cons UInt8 c)
        ih;
    False ↦ Refl
  }

theorem span_boundary_sound
      (accept : UInt8 → Bool) (xs : List UInt8)
    : IsTrue (span_boundary accept (span accept xs) (after (span accept xs) xs)) =
  match xs {
    Nil ↦ Proved;
    Cons c rest ↦
      span_boundary_case accept c rest (accept c) (span_boundary_sound accept rest) Refl
  }

theorem span_boundary_case
      (accept : UInt8 → Bool)
      (c : UInt8)
      (rest : List UInt8)
      (yes : Bool)
      (ih : IsTrue (span_boundary accept (span accept rest) (after (span accept rest) rest)))
    : Equal Bool (accept c) yes
      → IsTrue
        (span_boundary
          accept
          (span_step accept c rest yes)
          (after (span_step accept c rest yes) (Cons UInt8 c rest))) =
  match yes {
    True ↦
      λdecision.
        let inverse : Equal Bool True (accept c) =
          sym Bool (accept c) True decision
        in
          J
            (λd _.
              IsTrue
                (bool_and
                  (bool_and d (bytes_all accept (span accept rest)))
                  (no_head accept (after (span accept rest) rest))))
            ih
            inverse;
    False ↦
      λdecision.
        let inverse : Equal Bool False (accept c) =
          sym Bool (accept c) False decision
        in
          J (λd _. IsTrue (bool_not d)) Proved inverse
  }

theorem after_append
      (p : List UInt8) (q : List UInt8) (input : List UInt8)
    : Equal (List UInt8) (after (list_append UInt8 p q) input) (after q (after p input)) =
  match p {
    Nil ↦ Refl;
    Cons b ps ↦
      match input {
        Nil ↦ sym (List UInt8) (after q (Nil UInt8)) (Nil UInt8) (after_nil q);
        Cons c xs ↦ after_append ps q xs
      }
  }

theorem after_nil
      (taken : List UInt8)
    : Equal (List UInt8) (after taken (Nil UInt8)) (Nil UInt8) =
  match taken {
    Nil ↦ Proved;
    Cons _ _ ↦ Proved
  }

theorem fits_join
      (p : List UInt8)
      (q : List UInt8)
      (input : List UInt8)
      (a : fits p input)
      (b : fits q (after p input))
    : fits (list_append UInt8 p q) input =
  let
    r : List UInt8 = after (list_append UInt8 p q) input;
    s : List UInt8 = after q (after p input);
    e : Equal
      (List UInt8)
      (list_append UInt8 (list_append UInt8 p q) r)
      (list_append UInt8 p (list_append UInt8 q s)) =
      trans
        (List UInt8)
        (list_append UInt8 (list_append UInt8 p q) r)
        (list_append UInt8 p (list_append UInt8 q r))
        (list_append UInt8 p (list_append UInt8 q s))
        ((proof assoc for list_append) UInt8 p q r)
        (cong
          (List UInt8)
          (List UInt8)
          r
          s
          (λxs. list_append UInt8 p (list_append UInt8 q xs))
          (after_append p q input));
    same : Equal (List UInt8) (list_append UInt8 p (list_append UInt8 q s)) input =
      trans
        (List UInt8)
        (list_append UInt8 p (list_append UInt8 q s))
        (list_append UInt8 p (after p input))
        input
        (cong
          (List UInt8)
          (List UInt8)
          (list_append UInt8 q s)
          (after p input)
          (list_append UInt8 p)
          b)
        a
  in
    trans
      (List UInt8)
      (list_append UInt8 (list_append UInt8 p q) r)
      (list_append UInt8 p (list_append UInt8 q s))
      input
      e
      same

theorem fits_first (xs : List UInt8) : fits (first_octets xs) xs =
  match xs {
    Nil ↦ Proved;
    Cons c tail ↦ Refl
  }

theorem fits_keep_if
      (decide : Bool) (taken : List UInt8) (input : List UInt8) (fit : fits taken input)
    : fits (keep_if decide taken) input =
  match decide {
    True ↦ fit;
    False ↦ Refl
  }

theorem precision_step_fits
      (c : UInt8) (rest : List UInt8) (flag : Bool)
    : Equal Bool (is_dot c) flag
      → fits (precision_octets (precision_step flag rest)) (Cons UInt8 c rest) =
  match flag {
    True ↦
      λok.
        let
          a : List UInt8 = span is_digit rest;
          cut : Equal (List UInt8) (list_append UInt8 a (after a rest)) rest =
            span_merge is_digit rest;
          rebuilt : Equal
            (List UInt8)
            (Cons UInt8 dot_byte (list_append UInt8 a (after a rest)))
            (Cons UInt8 dot_byte rest) =
            cong
              (List UInt8)
              (List UInt8)
              (list_append UInt8 a (after a rest))
              rest
              (Cons UInt8 dot_byte)
              cut;
          same : Equal UInt8 c dot_byte = uint8_deceq_sound c dot_byte ok
        in
          J
            (λx _.
              Equal
                (List UInt8)
                (Cons UInt8 dot_byte (list_append UInt8 a (after a rest)))
                (Cons UInt8 x rest))
            rebuilt
            (sym UInt8 c dot_byte same);
    False ↦ λ_. Refl
  }

theorem precision_fits
      (precise : Bool) (xs : List UInt8)
    : fits (precision_octets (precision_at precise xs)) xs =
  match precise {
    False ↦ Refl;
    True ↦
      match xs {
        Nil ↦ Proved;
        Cons c rest ↦ precision_step_fits c rest (is_dot c) Refl
      }
  }

theorem first_in_fits (set : List UInt8) (xs : List UInt8) : fits (first_in set xs) xs =
  match xs {
    Nil ↦ Proved;
    Cons c rest ↦
      fits_keep_if (byte_member set c) (Cons UInt8 c (Nil UInt8)) (Cons UInt8 c rest) Refl
  }

theorem modifier_run_fits
      (set : List UInt8) (repeats : Bool) (xs : List UInt8)
    : fits (modifier_run set repeats xs) xs =
  match repeats {
    True ↦ span_merge (byte_member set) xs;
    False ↦ first_in_fits set xs
  }

theorem modifier_fits (rule : ModifierRule) (xs : List UInt8) : fits (modifier_at rule xs) xs =
  match rule {
    MkModifierRule set repeats before ↦
      let
        run : List UInt8 = modifier_run set repeats xs;
        good : fits run xs = modifier_run_fits set repeats xs
      in
        match before {
          None ↦ good;
          Some next ↦ fits_keep_if (starts_in next (after run xs)) run xs good
        }
  }

theorem modifiers_fit
      (rules : List ModifierRule) (xs : List UInt8)
    : fits (modifiers_at rules xs) xs =
  match rules {
    Nil ↦ Refl;
    Cons rule more ↦
      let
        taken : List UInt8 = modifier_at rule xs;
        tail : List UInt8 = after taken xs
      in
        fits_join
          taken
          (modifiers_at more tail)
          xs
          (modifier_fits rule xs)
          (modifiers_fit more tail)
  }

theorem prefix_fits
      (flags : List UInt8) (precise : Bool) (rules : List ModifierRule) (xs : List UInt8)
    : fits (prefix_octets (parsed_prefix flags precise rules xs)) xs =
  let
    fs : List UInt8 = span (byte_member flags) xs;
    r1 : List UInt8 = after fs xs;
    w : List UInt8 = span is_digit r1;
    r2 : List UInt8 = after w r1;
    p : List UInt8 = precision_octets (precision_at precise r2);
    r3 : List UInt8 = after p r2;
    m : List UInt8 = modifiers_at rules r3;
    precision_and_mods : fits (list_append UInt8 p m) r2 =
      fits_join p m r2 (precision_fits precise r2) (modifiers_fit rules r3);
    rest_fit : fits (list_append UInt8 w (list_append UInt8 p m)) r1 =
      fits_join w (list_append UInt8 p m) r1 (span_merge is_digit r1) precision_and_mods
  in
    fits_join
      fs
      (list_append UInt8 w (list_append UInt8 p m))
      xs
      (span_merge (byte_member flags) xs)
      rest_fit

theorem finish_cons_fits
      (prefix : PercentPrefix)
      (c : UInt8)
      (tail : List UInt8)
      (xs : List UInt8)
      (stop : Bool)
      (fit : fits (prefix_octets prefix) xs)
      (next : Equal (List UInt8) (Cons UInt8 c tail) (after (prefix_octets prefix) xs))
    : fits (tail_of (percent_segment_octets (finish_choice prefix c stop))) xs =
  match stop {
    True ↦ fit;
    False ↦
      let
        first : List UInt8 = Cons UInt8 c (Nil UInt8);
        take_next : fits first (after (prefix_octets prefix) xs) =
          J (λr _. fits first r) (fits_first (Cons UInt8 c tail)) next
      in
        fits_join (prefix_octets prefix) first xs fit take_next
  }

theorem finish_fits
      (restart : Bool)
      (prefix : PercentPrefix)
      (xs : List UInt8)
      (left : List UInt8)
      (fit : fits (prefix_octets prefix) xs)
    : Equal (List UInt8) left (after (prefix_octets prefix) xs)
      → fits (tail_of (percent_segment_octets (finish restart prefix left))) xs =
  match left {
    Nil ↦ λ_. fit;
    Cons c tail ↦
      λe.
        finish_cons_fits
          prefix
          c
          tail
          xs
          (bool_and restart (bool_and (is_percent c) (bool_not (empty (prefix_octets prefix)))))
          fit
          e
  }

theorem directive_fits
      (d : PercentDialect) (xs : List UInt8)
    : fits (tail_of (percent_segment_octets (directive_at d xs))) xs =
  match d {
    MkPercentDialect flags precise rules restart ↦
      let p : PercentPrefix =
        parsed_prefix flags precise rules xs
      in
        finish_fits
          restart
          p
          xs
          (after (prefix_octets p) xs)
          (prefix_fits flags precise rules xs)
          Refl
  }

theorem directive_leading
      (restart : Bool) (prefix : PercentPrefix) (xs : List UInt8)
    : Equal
        (List UInt8)
        (percent_segment_octets (finish restart prefix xs))
        (Cons
          UInt8
          percent_byte
          (tail_of (percent_segment_octets (finish restart prefix xs)))) =
  match xs {
    Nil ↦ Refl;
    Cons c tail ↦
      finish_choice_leading
        prefix
        c
        (bool_and restart (bool_and (is_percent c) (bool_not (empty (prefix_octets prefix)))))
  }

theorem finish_choice_leading
      (prefix : PercentPrefix) (c : UInt8) (stop : Bool)
    : Equal
        (List UInt8)
        (percent_segment_octets (finish_choice prefix c stop))
        (Cons
          UInt8
          percent_byte
          (tail_of (percent_segment_octets (finish_choice prefix c stop)))) =
  match stop {
    True ↦ Refl;
    False ↦ Refl
  }

theorem segment_fits_case
      (d : PercentDialect) (c : UInt8) (rest : List UInt8) (percent : Bool)
    : Equal Bool (is_percent c) percent
      → fits (percent_segment_octets (segment_choice d c rest percent)) (Cons UInt8 c rest) =
  match percent {
    True ↦ λh. full_directive_fits d c rest (uint8_deceq_sound c percent_byte h);
    False ↦
      λ_.
        let
          accept : UInt8 → Bool = λb. bool_not (is_percent b);
          run : List UInt8 = span accept rest
        in
          cong
            (List UInt8)
            (List UInt8)
            (list_append UInt8 run (after run rest))
            rest
            (Cons UInt8 c)
            (span_merge accept rest)
  }

theorem full_directive_fits
      (d : PercentDialect) (c : UInt8) (rest : List UInt8) (e : Equal UInt8 c percent_byte)
    : fits (percent_segment_octets (directive_at d rest)) (Cons UInt8 c rest) =
  match d {
    MkPercentDialect flags precise rules restart ↦
      let
        dial : PercentDialect = MkPercentDialect flags precise rules restart;
        p : PercentPrefix = parsed_prefix flags precise rules rest;
        s : PercentSegment = directive_at dial rest;
        t : List UInt8 = tail_of (percent_segment_octets s);
        fit : fits t rest = directive_fits dial rest;
        split : Equal (List UInt8) (percent_segment_octets s) (Cons UInt8 percent_byte t) =
          directive_leading restart p (after (prefix_octets p) rest);
        cap : fits (Cons UInt8 percent_byte t) (Cons UInt8 percent_byte rest) =
          cong
            (List UInt8)
            (List UInt8)
            (list_append UInt8 t (after t rest))
            rest
            (Cons UInt8 percent_byte)
            fit;
        eq_src : Equal UInt8 percent_byte c = sym UInt8 c percent_byte e;
        ready : fits (Cons UInt8 percent_byte t) (Cons UInt8 c rest) =
          J (λx _. fits (Cons UInt8 percent_byte t) (Cons UInt8 x rest)) cap eq_src;
        eq_split : Equal (List UInt8) (Cons UInt8 percent_byte t) (percent_segment_octets s) =
          sym (List UInt8) (percent_segment_octets s) (Cons UInt8 percent_byte t) split
      in
        J (λrun _. fits run (Cons UInt8 c rest)) ready eq_split
  }

theorem after_is_skip
      (taken : List UInt8) (xs : List UInt8)
    : Equal (List UInt8) (after taken xs) (skip_bytes (count taken) xs) =
  match xs {
    Nil ↦ after_nil taken;
    Cons c rest ↦
      match taken {
        Nil ↦ Refl;
        Cons d more ↦ after_is_skip more rest
      }
  }

theorem scan_from_octets
      (d : PercentDialect) (k : Nat) (xs : List UInt8)
    : Equal (List UInt8) (percent_segments_octets (scan_from d k xs)) (skip_bytes k xs) =
  match xs {
    Nil ↦ Proved;
    Cons c rest ↦
      match k {
        Suc left ↦ scan_from_octets d left rest;
        Zero ↦
          let
            s : PercentSegment = segment_at d c rest;
            t : List UInt8 = tail_of (percent_segment_octets s)
          in
            scan_link_octets
              d
              c
              rest
              s
              (segment_fits_case d c rest (is_percent c) Refl)
              (segment_nonempty d c rest (is_percent c))
              (scan_from_octets d (count t) rest)
      }
  }

theorem segment_nonempty
      (d : PercentDialect) (c : UInt8) (rest : List UInt8) (percent : Bool)
    : IsTrue (segment_has_head (segment_choice d c rest percent)) =
  match percent {
    True ↦ directive_has_head d rest;
    False ↦ Proved
  }

theorem directive_has_head
      (d : PercentDialect) (rest : List UInt8)
    : IsTrue (segment_has_head (directive_at d rest)) =
  match d {
    MkPercentDialect flags precise rules restart ↦
      let
        p : PercentPrefix = parsed_prefix flags precise rules rest;
        left : List UInt8 = after (prefix_octets p) rest;
        first : Equal
          (List UInt8)
          (percent_segment_octets (finish restart p left))
          (Cons UInt8 percent_byte (tail_of (percent_segment_octets (finish restart p left)))) =
          directive_leading restart p left;
        other : Equal
          (List UInt8)
          (Cons UInt8 percent_byte (tail_of (percent_segment_octets (finish restart p left))))
          (percent_segment_octets (finish restart p left)) =
          sym
            (List UInt8)
            (percent_segment_octets (finish restart p left))
            (Cons UInt8 percent_byte (tail_of (percent_segment_octets (finish restart p left))))
            first
      in
        J (λxs _. IsTrue (bool_not (empty xs))) Proved other
  }

theorem scan_link_octets
      (d : PercentDialect)
      (c : UInt8)
      (rest : List UInt8)
      (s : PercentSegment)
      (fit : fits (percent_segment_octets s) (Cons UInt8 c rest))
      (has_head : IsTrue (segment_has_head s))
      (ih : Equal
        (List UInt8)
        (percent_segments_octets
          (scan_from d (count (tail_of (percent_segment_octets s))) rest))
        (skip_bytes (count (tail_of (percent_segment_octets s))) rest))
    : Equal
        (List UInt8)
        (percent_segments_octets
          (Cons
            PercentSegment
            s
            (scan_from d (count (tail_of (percent_segment_octets s))) rest)))
        (Cons UInt8 c rest) =
  scan_link_octets_view d c rest (percent_segment_octets s) fit has_head ih

theorem scan_link_octets_view
      (d : PercentDialect) (c : UInt8) (rest : List UInt8) (spelling : List UInt8)
    : fits spelling (Cons UInt8 c rest)
      → IsTrue (bool_not (empty spelling))
      → Equal
        (List UInt8)
        (percent_segments_octets (scan_from d (count (tail_of spelling)) rest))
        (skip_bytes (count (tail_of spelling)) rest)
      → Equal
        (List UInt8)
        (list_append
          UInt8
          spelling
          (percent_segments_octets (scan_from d (count (tail_of spelling)) rest)))
        (Cons UInt8 c rest) =
  match spelling {
    Nil ↦ λ_ no _. absurd no;
    Cons h t ↦
      λfit _ ih.
        let
          rebuilt : List UInt8 = percent_segments_octets (scan_from d (count t) rest);
          skipped : List UInt8 = skip_bytes (count t) rest;
          left : List UInt8 = after t rest;
          with_skip : Equal (List UInt8) rebuilt left =
            trans
              (List UInt8)
              rebuilt
              skipped
              left
              ih
              (sym (List UInt8) left skipped (after_is_skip t rest))
        in
          trans
            (List UInt8)
            (list_append UInt8 (Cons UInt8 h t) rebuilt)
            (list_append UInt8 (Cons UInt8 h t) left)
            (Cons UInt8 c rest)
            (cong
              (List UInt8)
              (List UInt8)
              rebuilt
              left
              (list_append UInt8 (Cons UInt8 h t))
              with_skip)
            fit
  }

pub theorem percent_scan_lossless
      (d : PercentDialect) (input : Bytes)
    : Equal Bytes
        (list_to_bytes (percent_segments_octets (scan_percent_template d input)))
        input =
  let
    octets : List UInt8 = bytes_to_list input;
    rebuilt : List UInt8 = percent_segments_octets (scan_percent_template d input);
    first : Equal Bytes (list_to_bytes rebuilt) (list_to_bytes octets) =
      cong (List UInt8) Bytes rebuilt octets list_to_bytes (scan_zero_octets d octets)
  in
    trans
      Bytes
      (list_to_bytes rebuilt)
      (list_to_bytes octets)
      input
      first
      (bytes_list_roundtrip input)

theorem scan_zero_octets
      (d : PercentDialect) (xs : List UInt8)
    : Equal (List UInt8) (percent_segments_octets (scan_from d Zero xs)) xs =
  match xs {
    Nil ↦ Proved;
    Cons c rest ↦ scan_from_octets d Zero (Cons UInt8 c rest)
  }

theorem both_true (a : Bool) (b : Bool) : IsTrue a → IsTrue b → IsTrue (bool_and a b) =
  match a {
    True ↦ λ_ yes. yes;
    False ↦ λno _. absurd no
  }

theorem scan_suffix
      (d : PercentDialect) (rest : List UInt8) (taken : List UInt8)
    : Equal
        (List UInt8)
        (after taken rest)
        (percent_segments_octets (scan_from d (count taken) rest)) =
  let
    left : List UInt8 = after taken rest;
    dropped : List UInt8 = skip_bytes (count taken) rest;
    spelled : List UInt8 = percent_segments_octets (scan_from d (count taken) rest)
  in
    trans
      (List UInt8)
      left
      dropped
      spelled
      (after_is_skip taken rest)
      (sym (List UInt8) spelled dropped (scan_from_octets d (count taken) rest))

theorem scan_valid
      (d : PercentDialect)
      (check : PercentSegment → List UInt8 → Bool)
      (locally_valid : (c : UInt8)
        → (rest : List UInt8)
        → IsTrue
        (check
          (segment_at d c rest)
          (after (tail_of (percent_segment_octets (segment_at d c rest))) rest)))
      (k : Nat)
      (xs : List UInt8)
    : IsTrue (valid_segments check (scan_from d k xs)) =
  match xs {
    Nil ↦ Proved;
    Cons c rest ↦
      match k {
        Suc left ↦ scan_valid d check locally_valid left rest;
        Zero ↦
          let
            s : PercentSegment = segment_at d c rest;
            p : List UInt8 = tail_of (percent_segment_octets s);
            more : List PercentSegment = scan_from d (count p) rest;
            next : IsTrue (check s (percent_segments_octets more)) =
              J
                (λremaining _. IsTrue (check s remaining))
                (locally_valid c rest)
                (scan_suffix d rest p)
          in
            both_true
              (check s (percent_segments_octets more))
              (valid_segments check more)
              next
              (scan_valid d check locally_valid (count p) rest)
      }
  }

theorem literal_case_valid
      (d : PercentDialect) (c : UInt8) (rest : List UInt8) (yes : Bool)
    : Equal Bool (is_percent c) yes
      → IsTrue
        (literal_valid_after
          (segment_choice d c rest yes)
          (after (tail_of (percent_segment_octets (segment_choice d c rest yes))) rest)) =
  match yes {
    False ↦
      λe.
        let
          tail : List UInt8 = span literal_octet rest;
          left : List UInt8 = after tail rest;
          flip : Equal Bool False (is_percent c) = sym Bool (is_percent c) False e
        in
          J
            (λflag _.
              IsTrue
                (bool_and
                  (bool_and (bool_not flag) (bytes_all literal_octet tail))
                  (no_head literal_octet left)))
            (span_boundary_sound literal_octet rest)
            flip;
    True ↦ λ_. directive_not_literal d rest
  }

theorem directive_not_literal
      (d : PercentDialect) (xs : List UInt8)
    : IsTrue
        (literal_valid_after
          (directive_at d xs)
          (after (tail_of (percent_segment_octets (directive_at d xs))) xs)) =
  match d {
    MkPercentDialect flags precise rules restart ↦
      let p : PercentPrefix =
        parsed_prefix flags precise rules xs
      in
        finish_not_literal restart p xs (after (prefix_octets p) xs)
  }

theorem finish_not_literal
      (restart : Bool) (p : PercentPrefix) (xs : List UInt8) (left : List UInt8)
    : IsTrue
        (literal_valid_after
          (finish restart p left)
          (after (tail_of (percent_segment_octets (finish restart p left))) xs)) =
  match left {
    Nil ↦ Proved;
    Cons c tail ↦
      finish_choice_not_literal
        p
        xs
        c
        (bool_and restart (bool_and (is_percent c) (bool_not (empty (prefix_octets p)))))
  }

theorem finish_choice_not_literal
      (p : PercentPrefix) (xs : List UInt8) (c : UInt8) (stop : Bool)
    : IsTrue
        (literal_valid_after
          (finish_choice p c stop)
          (after (tail_of (percent_segment_octets (finish_choice p c stop))) xs)) =
  match stop {
    True ↦ Proved;
    False ↦ Proved
  }

pub theorem percent_scan_literals
      (d : PercentDialect) (input : Bytes)
    : IsTrue (percent_literals_valid (scan_percent_template d input)) =
  scan_valid
    d
    literal_valid_after
    (λc rest. literal_case_valid d c rest (is_percent c) Refl)
    Zero
    (bytes_to_list input)

theorem counted_run
      (set : List UInt8) (repeats : Bool) (xs : List UInt8)
    : Equal RuleCount
        (inspect_run set repeats xs)
        (MkRuleCount
          (count (modifier_run set repeats xs))
          (after (modifier_run set repeats xs) xs)) =
  match xs {
    Nil ↦ counted_empty_run set repeats;
    Cons c rest ↦
      counted_run_case set repeats c rest (byte_member set c) (counted_run set repeats rest)
  }

theorem counted_empty_run
      (set : List UInt8) (repeats : Bool)
    : Equal RuleCount
        (inspect_run set repeats (Nil UInt8))
        (MkRuleCount
          (count (modifier_run set repeats (Nil UInt8)))
          (after (modifier_run set repeats (Nil UInt8)) (Nil UInt8))) =
  match repeats {
    True ↦ Refl;
    False ↦ Refl
  }

theorem counted_run_case
      (set : List UInt8) (repeats : Bool) (c : UInt8) (rest : List UInt8) (yes : Bool)
    : Equal RuleCount
        (inspect_run set repeats rest)
        (MkRuleCount
          (count (modifier_run set repeats rest))
          (after (modifier_run set repeats rest) rest))
      → Equal RuleCount
        (count_cons_case set repeats c rest yes)
        (MkRuleCount
          (count (run_cons_case set repeats c rest yes))
          (after (run_cons_case set repeats c rest yes) (Cons UInt8 c rest))) =
  match repeats {
    False ↦
      match yes {
        False ↦ λ_. Refl;
        True ↦ λ_. Refl
      };
    True ↦
      match yes {
        False ↦ λ_. Refl;
        True ↦
          λih.
            let
              selected : List UInt8 = span (byte_member set) rest;
              seen_run : RuleCount = MkRuleCount (count selected) (after selected rest)
            in
              cong RuleCount RuleCount (inspect_run set True rest) seen_run advance_count ih
      }
  }

theorem counted_rule
      (rule : ModifierRule) (xs : List UInt8)
    : Equal RuleCount
        (inspect_rule rule xs)
        (MkRuleCount (count (modifier_at rule xs)) (after (modifier_at rule xs) xs)) =
  match rule {
    MkModifierRule set repeats before ↦
      let
        selected : List UInt8 = modifier_run set repeats xs;
        actual : RuleCount = inspect_run set repeats xs;
        expected : RuleCount = MkRuleCount (count selected) (after selected xs);
        taken : List UInt8 = modifier_at (MkModifierRule set repeats before) xs
      in
        trans
          RuleCount
          (project_rule before xs actual)
          (project_rule before xs expected)
          (MkRuleCount (count taken) (after taken xs))
          (cong
            RuleCount
            RuleCount
            actual
            expected
            (project_rule before xs)
            (counted_run set repeats xs))
          (follower_projection before xs selected)
  }

theorem follower_projection
      (before : Option (List UInt8)) (xs : List UInt8) (run : List UInt8)
    : Equal RuleCount
        (project_rule before xs (MkRuleCount (count run) (after run xs)))
        (MkRuleCount
          (count (filter_follower before run xs))
          (after (filter_follower before run xs) xs)) =
  match before {
    None ↦ Refl;
    Some next ↦ follower_projection_case xs run (starts_in next (after run xs))
  }

theorem follower_projection_case
      (xs : List UInt8) (run : List UInt8) (yes : Bool)
    : Equal RuleCount
        (follower_count xs run yes)
        (MkRuleCount (count (keep_if yes run)) (after (keep_if yes run) xs)) =
  match yes {
    True ↦ Refl;
    False ↦ Refl
  }

theorem count_append
      (p : List UInt8) (q : List UInt8)
    : Equal Nat (add (count p) (count q)) (count (list_append UInt8 p q)) =
  sym
    Nat
    (count (list_append UInt8 p q))
    (add (count p) (count q))
    ((proof length for list_append) UInt8 p q)

theorem counted_rules
      (rules : List ModifierRule) (xs : List UInt8)
    : Equal Nat (inspect_rules rules xs) (count (modifiers_at rules xs)) =
  match rules {
    Nil ↦ Proved;
    Cons rule more ↦
      let
        got : RuleCount = inspect_rule rule xs;
        run : List UInt8 = modifier_at rule xs;
        left : List UInt8 = after run xs;
        expected : RuleCount = MkRuleCount (count run) left;
        use_count : RuleCount → Nat = λr. add (count_of r) (inspect_rules more (left_of r));
        first : Equal Nat (use_count got) (use_count expected) =
          cong RuleCount Nat got expected use_count (counted_rule rule xs);
        second : Equal Nat
          (use_count expected)
          (add (count run) (count (modifiers_at more left))) =
          cong
            Nat
            Nat
            (inspect_rules more left)
            (count (modifiers_at more left))
            (add (count run))
            (counted_rules more left)
      in
        trans
          Nat
          (use_count got)
          (use_count expected)
          (count (modifiers_at (Cons ModifierRule rule more) xs))
          first
          (trans
            Nat
            (use_count expected)
            (add (count run) (count (modifiers_at more left)))
            (count (modifiers_at (Cons ModifierRule rule more) xs))
            second
            (count_append run (modifiers_at more left)))
  }

theorem valid_modifier_count
      (rules : List ModifierRule) (xs : List UInt8)
    : IsTrue
        (modifiers_valid rules (modifiers_at rules xs) (after (modifiers_at rules xs) xs)) =
  let
    run : List UInt8 = modifiers_at rules xs;
    whole : List UInt8 = list_append UInt8 run (after run xs);
    rebuilt : Equal (List UInt8) xs whole = sym (List UInt8) whole xs (modifiers_fit rules xs);
    answer : Equal Nat (count run) (inspect_rules rules xs) =
      sym Nat (inspect_rules rules xs) (count run) (counted_rules rules xs);
    at_input : IsTrue (eq_nat (count run) (inspect_rules rules xs)) =
      J (λn _. IsTrue (eq_nat (count run) n)) (count_eq_reflexive (count run)) answer
  in
    J (λys _. IsTrue (eq_nat (count run) (inspect_rules rules ys))) at_input rebuilt

theorem count_eq_reflexive (n : Nat) : IsTrue (eq_nat n n) =
  match n {
    Zero ↦ Proved;
    Suc k ↦ count_eq_reflexive k
  }

theorem precision_valid_step
      (c : UInt8) (rest : List UInt8) (yes : Bool)
    : Equal Bool (is_dot c) yes
      → IsTrue
        (precision_valid
          True
          (precision_step yes rest)
          (after (precision_octets (precision_step yes rest)) (Cons UInt8 c rest))) =
  match yes {
    True ↦ λ_. span_boundary_sound is_digit rest;
    False ↦
      λe.
        let flip : Equal Bool False (is_dot c) =
          sym Bool (is_dot c) False e
        in
          J (λb _. IsTrue (bool_not b)) Proved flip
  }

theorem precision_valid_here
      (on : Bool) (xs : List UInt8)
    : IsTrue
        (precision_valid
          on
          (precision_at on xs)
          (after (precision_octets (precision_at on xs)) xs)) =
  match on {
    False ↦ Proved;
    True ↦
      match xs {
        Nil ↦ Proved;
        Cons c rest ↦ precision_valid_step c rest (is_dot c) Refl
      }
  }

theorem append_cut
      (p : List UInt8)
      (xs : List UInt8)
      (tail : List UInt8)
      (cut : fits p xs)
      (same : Equal (List UInt8) tail (after p xs))
    : Equal (List UInt8) (list_append UInt8 p tail) xs =
  trans
    (List UInt8)
    (list_append UInt8 p tail)
    (list_append UInt8 p (after p xs))
    xs
    (cong (List UInt8) (List UInt8) tail (after p xs) (list_append UInt8 p) same)
    cut

theorem prefix_valid_at
      (flags : List UInt8) (on : Bool) (rules : List ModifierRule) (xs : List UInt8)
    : IsTrue
        (prefix_valid
          flags
          on
          rules
          (parsed_prefix flags on rules xs)
          (after (prefix_octets (parsed_prefix flags on rules xs)) xs)) =
  let
    fs : List UInt8 = span (byte_member flags) xs;
    r1 : List UInt8 = after fs xs;
    w : List UInt8 = span is_digit r1;
    r2 : List UInt8 = after w r1;
    pr : Option (List UInt8) = precision_at on r2;
    pr_bytes : List UInt8 = precision_octets pr;
    r3 : List UInt8 = after pr_bytes r2;
    m : List UInt8 = modifiers_at rules r3;
    r4 : List UInt8 = after m r3;
    p : PercentPrefix = MkPercentPrefix fs w pr m;
    inner : List UInt8 = list_append UInt8 pr_bytes m;
    rest : List UInt8 = list_append UInt8 w inner;
    outer : List UInt8 = after (prefix_octets p) xs;
    first_cut : Equal (List UInt8) outer (after rest r1) = after_append fs rest xs;
    second_cut : Equal (List UInt8) (after rest r1) (after inner r2) = after_append w inner r1;
    third_cut : Equal (List UInt8) (after inner r2) r4 = after_append pr_bytes m r2;
    last_cut : Equal (List UInt8) outer r4 =
      trans
        (List UInt8)
        outer
        (after rest r1)
        r4
        first_cut
        (trans (List UInt8) (after rest r1) (after inner r2) r4 second_cut third_cut);
    mr : List UInt8 = list_append UInt8 m r4;
    pmr : List UInt8 = list_append UInt8 pr_bytes mr;
    wpmr : List UInt8 = list_append UInt8 w pmr;
    in_flags : UInt8 → Bool = byte_member flags;
    m_back : Equal (List UInt8) mr r3 = modifiers_fit rules r3;
    p_back : Equal (List UInt8) pmr r2 =
      append_cut pr_bytes r2 mr (precision_fits on r2) m_back;
    w_back : Equal (List UInt8) wpmr r1 = append_cut w r1 pmr (span_merge is_digit r1) p_back;
    flags_rebuilt : IsTrue (span_boundary in_flags fs wpmr) =
      J
        (λa _. IsTrue (span_boundary in_flags fs a))
        (span_boundary_sound in_flags xs)
        (sym (List UInt8) wpmr r1 w_back);
    width_rebuilt : IsTrue (span_boundary is_digit w pmr) =
      J
        (λa _. IsTrue (span_boundary is_digit w a))
        (span_boundary_sound is_digit r1)
        (sym (List UInt8) pmr r2 p_back);
    precision_rebuilt : IsTrue (precision_valid on pr mr) =
      J
        (λa _. IsTrue (precision_valid on pr a))
        (precision_valid_here on r2)
        (sym (List UInt8) mr r3 m_back);
    mpr_ok : IsTrue (bool_and (precision_valid on pr mr) (modifiers_valid rules m r4)) =
      both_true
        (precision_valid on pr mr)
        (modifiers_valid rules m r4)
        precision_rebuilt
        (valid_modifier_count rules r3);
    width_mpr_ok : IsTrue
      (bool_and
        (span_boundary is_digit w pmr)
        (bool_and (precision_valid on pr mr) (modifiers_valid rules m r4))) =
      both_true
        (span_boundary is_digit w pmr)
        (bool_and (precision_valid on pr mr) (modifiers_valid rules m r4))
        width_rebuilt
        mpr_ok;
    checked : IsTrue (prefix_valid flags on rules p r4) =
      both_true
        (span_boundary in_flags fs wpmr)
        (bool_and
          (span_boundary is_digit w pmr)
          (bool_and (precision_valid on pr mr) (modifiers_valid rules m r4)))
        flags_rebuilt
        width_mpr_ok;
    inverse : Equal (List UInt8) r4 outer = sym (List UInt8) outer r4 last_cut
  in
    J (λleft _. IsTrue (prefix_valid flags on rules p left)) checked inverse

theorem completed_remaining
      (p : PercentPrefix)
      (c : UInt8)
      (xs : List UInt8)
      (tail : List UInt8)
      (left : Equal (List UInt8) (after (prefix_octets p) xs) (Cons UInt8 c tail))
    : Equal
        (List UInt8)
        (after (tail_of (percent_segment_octets (PercentDirective p c))) xs)
        tail =
  let
    once : List UInt8 = Cons UInt8 c (Nil UInt8);
    before : List UInt8 = after (list_append UInt8 (prefix_octets p) once) xs;
    after_prefix : List UInt8 = after (prefix_octets p) xs
  in
    trans
      (List UInt8)
      before
      (after once after_prefix)
      tail
      (after_append (prefix_octets p) once xs)
      (cong (List UInt8) (List UInt8) after_prefix (Cons UInt8 c tail) (after once) left)

theorem finish_cons_valid
      (flags : List UInt8)
      (on : Bool)
      (rules : List ModifierRule)
      (restart : Bool)
      (p : PercentPrefix)
      (xs : List UInt8)
      (c : UInt8)
      (tail : List UInt8)
      (stop : Bool)
      (left : Equal (List UInt8) (after (prefix_octets p) xs) (Cons UInt8 c tail))
      (prefix_ok : IsTrue (prefix_valid flags on rules p (after (prefix_octets p) xs)))
    : Equal Bool (can_restart restart p c) stop
      → IsTrue
        (directive_valid_after
          (MkPercentDialect flags on rules restart)
          (finish_choice p c stop)
          (after (tail_of (percent_segment_octets (finish_choice p c stop))) xs)) =
  match stop {
    True ↦
      λyes.
        let
          undo : Equal (List UInt8) (Cons UInt8 c tail) (after (prefix_octets p) xs) =
            sym (List UInt8) (after (prefix_octets p) xs) (Cons UInt8 c tail) left;
          end_ok : IsTrue (unfinished_valid restart p (after (prefix_octets p) xs)) =
            J (λa _. IsTrue (unfinished_valid restart p a)) yes undo
        in
          both_true
            (prefix_valid flags on rules p (after (prefix_octets p) xs))
            (unfinished_valid restart p (after (prefix_octets p) xs))
            prefix_ok
            end_ok;
    False ↦
      λno.
        let
          leftover : List UInt8 =
            after (tail_of (percent_segment_octets (PercentDirective p c))) xs;
          prefix_at_tail : IsTrue (prefix_valid flags on rules p (Cons UInt8 c tail)) =
            J (λa _. IsTrue (prefix_valid flags on rules p a)) prefix_ok left;
          inverse : Equal (List UInt8) tail leftover =
            sym (List UInt8) leftover tail (completed_remaining p c xs tail left);
          prefix_here : IsTrue (prefix_valid flags on rules p (Cons UInt8 c leftover)) =
            J
              (λa _. IsTrue (prefix_valid flags on rules p (Cons UInt8 c a)))
              prefix_at_tail
              inverse;
          nope : Equal Bool False (can_restart restart p c) =
            sym Bool (can_restart restart p c) False no;
          end_ok : IsTrue (bool_not (can_restart restart p c)) =
            J (λa _. IsTrue (bool_not a)) Proved nope
        in
          both_true
            (prefix_valid flags on rules p (Cons UInt8 c leftover))
            (bool_not (can_restart restart p c))
            prefix_here
            end_ok
  }

theorem finish_is_valid
      (flags : List UInt8)
      (on : Bool)
      (rules : List ModifierRule)
      (restart : Bool)
      (p : PercentPrefix)
      (xs : List UInt8)
      (remaining : List UInt8)
      (prefix_ok : IsTrue (prefix_valid flags on rules p (after (prefix_octets p) xs)))
    : Equal (List UInt8) (after (prefix_octets p) xs) remaining
      → IsTrue
        (directive_valid_after
          (MkPercentDialect flags on rules restart)
          (finish restart p remaining)
          (after (tail_of (percent_segment_octets (finish restart p remaining))) xs)) =
  match remaining {
    Nil ↦
      λat_end.
        let
          left : List UInt8 = after (prefix_octets p) xs;
          no_more : Equal (List UInt8) (Nil UInt8) left =
            sym (List UInt8) left (Nil UInt8) at_end;
          ends_here : IsTrue (unfinished_valid restart p left) =
            J (λa _. IsTrue (unfinished_valid restart p a)) Proved no_more
        in
          both_true
            (prefix_valid flags on rules p left)
            (unfinished_valid restart p left)
            prefix_ok
            ends_here;
    Cons c tail ↦
      λleft.
        finish_cons_valid
          flags
          on
          rules
          restart
          p
          xs
          c
          tail
          (can_restart restart p c)
          left
          prefix_ok
          Refl
  }

theorem directive_is_valid
      (d : PercentDialect) (xs : List UInt8)
    : IsTrue
        (directive_valid_after
          d
          (directive_at d xs)
          (after (tail_of (percent_segment_octets (directive_at d xs))) xs)) =
  match d {
    MkPercentDialect flags on rules restart ↦
      let p : PercentPrefix =
        parsed_prefix flags on rules xs
      in
        finish_is_valid
          flags
          on
          rules
          restart
          p
          xs
          (after (prefix_octets p) xs)
          (prefix_valid_at flags on rules xs)
          Refl
  }

theorem literal_not_directive
      (d : PercentDialect) (xs : List UInt8) (remaining : List UInt8)
    : IsTrue (directive_valid_after d (PercentLiteral xs) remaining) =
  match d {
    MkPercentDialect _ _ _ _ ↦ Proved
  }

theorem segment_ok
      (d : PercentDialect) (c : UInt8) (rest : List UInt8) (percent : Bool)
    : IsTrue
        (directive_valid_after
          d
          (segment_choice d c rest percent)
          (after (tail_of (percent_segment_octets (segment_choice d c rest percent))) rest)) =
  match percent {
    True ↦ directive_is_valid d rest;
    False ↦
      literal_not_directive
        d
        (Cons UInt8 c (span literal_octet rest))
        (after (span literal_octet rest) rest)
  }

pub theorem percent_scan_directives
      (d : PercentDialect) (input : Bytes)
    : IsTrue (percent_directives_valid d (scan_percent_template d input)) =
  scan_valid
    d
    (directive_valid_after d)
    (λc rest. segment_ok d c rest (is_percent c))
    Zero
    (bytes_to_list input)
```

## Design notes

The scanner advances by the number of input bytes in the last segment,
not the numeric value of a written width or precision. It reads modifier
rules in order, testing a candidate run's follower before accepting it.
The shipped dialects differ by rules, not by a branch selecting a tool.

## References

- [Percent templates](../../../../spec/50-stdlib/94-percent-template.md)
- [Conformance vectors](../../../../conformance/stdlib/text/seed-percent-template.md)

## Trust & derivation

The phase rules are described in the chapter. GNU coreutils 9.7 binary
observations supplied compatibility vectors; no GNU source was used.
The scanner follows the first-party prototype ruled by the Architect.
This package declares no new trust. Its byte-level lossless law uses
`bytes_list_roundtrip`; reflection for the `%` and dot predicates uses
`uint8_deceq_sound` from `Core.Classes.LawfulClasses`, which inherits
integer equality reflection and the `UInt8` conversion retract.
The other proof steps use induction, case analysis, and transport.
