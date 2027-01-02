# Data.Time.CivilDate

Pure proleptic Gregorian UTC conversion and rendering for [§92][spec].

## Motivation

A date utility needs a reliable mapping between whole Unix seconds and
readable UTC fields. This package keeps clock reads, fractional operand
parsing and formatting languages outside that mapping. It refuses times
outside years 0000–9999 instead of emitting an extended year.

## Public types and operations

The UTC entry points accept whole Unix seconds or validated civil fields.
`CivilFields` exposes the binary year and one-based month and day. Its
successor reads only the divisibility rule and the twelve month lengths.
The calendar ordinal starts at 0000-01-01.

```ken
import Capability.Parsing.Numeric (render_decimal)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived (length, list_append, nth)

import Core.Classes.LawfulClasses (IsTrue, bool_and, leq_nat)

import Core.Logic.Transport (cong, sym, trans)

import Data.Numeric.Nat.Arithmetic (add, add_cancel_r, mul, mul_add_distrib_r, nat_to_int)

import Data.Numeric.Nat.Order
  (lt_nat, leq_nat_add_left_bound, leq_nat_add_right_bound, leq_nat_mul_right_mono)

import Data.Numeric.Binary
  (BinNat,
    BinZero,
    BinOf,
    BinPos,
    PosOne,
    PosBit,
    bin_add,
    bin_mul,
    bin_divmod,
    bin_leq,
    bin_of_nat,
    bin_sub,
    bin_to_int,
    int_to_bin,
    nat_of_bin)

data CivilDay = EraDay BinNat Position

data CivilClock = ClockFields BinNat BinNat BinNat

data UtcDateTime = UtcFields CivilDay CivilClock Weekday

pub data UtcRangeError = BeforeCivilRange | AfterCivilRange

pub data CivilFields = CivilYmd BinNat Nat Nat

pub data Weekday = Saturday | Sunday | Monday | Tuesday | Wednesday | Thursday | Friday

export CivilDay

export CivilClock

export UtcDateTime

export BeforeCivilRange, AfterCivilRange

export CivilYmd

export Saturday, Sunday, Monday, Tuesday, Wednesday, Thursday, Friday

pub fn utc_from_unix (seconds : Int) : Result UtcRangeError UtcDateTime =
  match leq_int (sub_int 0 epoch_shift) seconds {
    False ↦ Err UtcRangeError UtcDateTime BeforeCivilRange;
    True ↦
      match leq_int seconds last_unix_second {
        False ↦ Err UtcRangeError UtcDateTime AfterCivilRange;
        True ↦
          Ok
            UtcRangeError
            UtcDateTime
            (utc_of_shifted (int_to_bin thirty_nine (add_int seconds epoch_shift)))
      }
  }

pub fn utc_to_unix (utc : UtcDateTime) : Int =
  let all_seconds : BinNat =
    join_parts seconds_per_day (civil_day_number (utc_date utc)) (second_of_day (utc_clock utc))
  in
    sub_int (bin_to_int all_seconds) epoch_shift

pub fn utc_from_fields
      (year : Int) (month : Int) (day : Int) (hour : Int) (minute : Int) (second : Int)
    : Option UtcDateTime =
  match fields_in_range year month day hour minute second {
    False ↦ None UtcDateTime;
    True ↦
      let
        era : BinNat = int_to_bin thirty_nine (div_int year 400);
        month_in_era : Int = add_int (mul_int (mod_int year 400) 12) (sub_int month 1);
        slot : Nat = nat_of_bin (int_to_bin thirty_nine month_in_era);
        date : CivilDay =
          EraDay era (At slot (nat_of_bin (int_to_bin thirty_nine (sub_int day 1))));
        clock : CivilClock =
          ClockFields
            (int_to_bin thirty_nine hour)
            (int_to_bin thirty_nine minute)
            (int_to_bin thirty_nine second)
      in
        match civil_day_valid date {
          False ↦ None UtcDateTime;
          True ↦
            Some UtcDateTime (UtcFields date clock (weekday_of_day (civil_day_number date)))
        }
  }

pub fn render_utc_default (utc : UtcDateTime) : Bytes =
  let d : CivilDay =
    utc_date utc
  in
    bytes_join
      (Cons Bytes (weekday_abbrev (utc_weekday utc))
      (Cons Bytes (b" ")
      (Cons Bytes (month_abbrev d)
      (Cons Bytes (b" ")
      (Cons Bytes (space_day (nat_to_int (civil_month_day d)))
      (Cons Bytes (b" ")
      (Cons Bytes (utc_clock_text (utc_clock utc))
      (Cons Bytes (b" UTC ")
      (Cons Bytes (pad4 (civil_year d))
      (Nil Bytes))))))))))

pub fn render_utc_iso_seconds (utc : UtcDateTime) : Bytes =
  bytes_join
    (Cons Bytes (utc_date_text (utc_date utc))
    (Cons Bytes (b"T")
    (Cons Bytes (utc_clock_text (utc_clock utc))
    (Cons Bytes (b"+00:00")
    (Nil Bytes)))))

pub fn render_utc_rfc_email (utc : UtcDateTime) : Bytes =
  let d : CivilDay =
    utc_date utc
  in
    bytes_join
      (Cons Bytes (weekday_abbrev (utc_weekday utc))
      (Cons Bytes (b", ")
      (Cons Bytes (pad2 (nat_to_int (civil_month_day d)))
      (Cons Bytes (b" ")
      (Cons Bytes (month_abbrev d)
      (Cons Bytes (b" ")
      (Cons Bytes (pad4 (civil_year d))
      (Cons Bytes (b" ")
      (Cons Bytes (utc_clock_text (utc_clock utc))
      (Cons Bytes (b" +0000")
      (Nil Bytes)))))))))))

pub fn utc_date (utc : UtcDateTime) : CivilDay =
  match utc {
    UtcFields d c w ↦ d
  }

pub fn utc_clock (utc : UtcDateTime) : CivilClock =
  match utc {
    UtcFields d c w ↦ c
  }

pub fn utc_weekday (utc : UtcDateTime) : Weekday =
  match utc {
    UtcFields d c w ↦ w
  }

pub fn utc_date_text (date : CivilDay) : Bytes =
  bytes_join
    (Cons Bytes (pad4 (civil_year date))
    (Cons Bytes (b"-")
    (Cons Bytes (pad2 (nat_to_int (civil_month date)))
    (Cons Bytes (b"-")
    (Cons Bytes (pad2 (nat_to_int (civil_month_day date)))
    (Nil Bytes))))))

pub fn utc_clock_text (clock : CivilClock) : Bytes =
  bytes_join
    (Cons Bytes (pad2 (bin_to_int (civil_hour clock)))
    (Cons Bytes (b":")
    (Cons Bytes (pad2 (bin_to_int (civil_minute clock)))
    (Cons Bytes (b":")
    (Cons Bytes (pad2 (bin_to_int (civil_second clock)))
    (Nil Bytes))))))

pub fn civil_fields (date : CivilDay) : CivilFields =
  match date {
    EraDay era pos ↦ fields_from_parts era (month_parts date) (civil_month_day date)
  }

pub fn civil_year (date : CivilDay) : Int = bin_to_int (civil_field_year (civil_fields date))

pub fn civil_month (date : CivilDay) : Nat = Suc (civil_month_offset date)

pub fn civil_month_day (date : CivilDay) : Nat =
  match date {
    EraDay era pos ↦
      match pos {
        At slot day ↦ Suc day;
        Past over ↦ Suc Zero
      }
  }

pub fn civil_month_length (date : CivilDay) : Nat =
  match date {
    EraDay era pos ↦
      match pos {
        At slot day ↦ width_at era_widths slot;
        Past over ↦ Zero
      }
  }

pub fn civil_ordinal_day (date : CivilDay) : Nat =
  span_rank
    (list_widths (year_layout (civil_leap_year (civil_year date))))
    (civil_month_offset date)
    (civil_month_day date)

pub fn civil_leap (year : BinNat) : Bool =
  match divides_year four_years_count year {
    False ↦ False;
    True ↦
      match divides_year century_year_count year {
        False ↦ True;
        True ↦ divides_year era_year_count year
      }
  }

pub fn civil_leap_year (year : Int) : Bool =
  match eq_int (mod_int year 4) 0 {
    False ↦ False;
    True ↦
      match eq_int (mod_int year 100) 0 {
        False ↦ True;
        True ↦ eq_int (mod_int year 400) 0
      }
  }

pub fn month_days (leap : Bool) (month : Nat) : Nat =
  match month {
    Zero ↦ Zero;
    Suc i ↦
      match nth Nat i (gregorian_months leap) {
        None ↦ Zero;
        Some days ↦ days
      }
  }

pub const civil_month_count : Nat = nat_of_bin (BinOf months_in_year)

pub fn civil_fields_next (fields : CivilFields) : CivilFields =
  match fields {
    CivilYmd y m d ↦
      match leq_nat (Suc d) (month_days (civil_leap y) m) {
        True ↦ CivilYmd y m (Suc d);
        False ↦ month_roll y m
      }
  }

pub fn date_of_day (n : BinNat) : CivilDay = calendar_read era_widths cycle_days n

pub fn civil_day_number (date : CivilDay) : BinNat = rank_binary era_widths cycle_days date

pub fn civil_day_next (date : CivilDay) : CivilDay = successor_date era_widths date

pub fn civil_day_valid (date : CivilDay) : Bool = date_valid_in era_widths date

pub fn weekday_of_day (n : BinNat) : Weekday =
  week_turn (nat_of_bin (rem (bin_divmod n seven_days)))

pub fn weekday_next (w : Weekday) : Weekday =
  match w {
    Saturday ↦ Sunday;
    Sunday ↦ Monday;
    Monday ↦ Tuesday;
    Tuesday ↦ Wednesday;
    Wednesday ↦ Thursday;
    Thursday ↦ Friday;
    Friday ↦ Saturday
  }

pub fn weekday_abbrev (w : Weekday) : Bytes =
  match w {
    Saturday ↦ b"Sat";
    Sunday ↦ b"Sun";
    Monday ↦ b"Mon";
    Tuesday ↦ b"Tue";
    Wednesday ↦ b"Wed";
    Thursday ↦ b"Thu";
    Friday ↦ b"Fri"
  }

pub fn clock_of_second_of_day (n : BinNat) : CivilClock =
  clock_from_hours (bin_divmod n seconds_per_hour)

pub fn second_of_day (clock : CivilClock) : BinNat =
  match clock {
    ClockFields h m s ↦ join_parts seconds_per_hour h (join_parts seconds_per_minute m s)
  }

pub fn clock_second_in_range (seconds : BinNat) : Bool = bin_small seconds seconds_per_day

pub fn civil_clock_valid (clock : CivilClock) : Bool =
  match clock {
    ClockFields h m s ↦
      bool_and
        (bin_small h hours_per_day)
        (bool_and (bin_small m seconds_per_minute) (bin_small s seconds_per_minute))
  }

pub fn civil_hour (clock : CivilClock) : BinNat =
  match clock {
    ClockFields h m s ↦ h
  }

pub fn civil_minute (clock : CivilClock) : BinNat =
  match clock {
    ClockFields h m s ↦ m
  }

pub fn civil_second (clock : CivilClock) : BinNat =
  match clock {
    ClockFields h m s ↦ s
  }
```

## Completion laws

The zero ordinal has fields 0000-01-01, and advancing the ordinal by one
advances those fields by the independent Gregorian rule. These laws hold
for every binary ordinal; the signed entry points admit four-digit years.
The bounds and arithmetic laws do not claim signed-`Int` or rendering
proofs. The [seed] tests that boundary.

```ken
pub theorem civil_fields_zero
    : Equal CivilFields
        (civil_fields (date_of_day BinZero))
        (CivilYmd BinZero (Suc Zero) (Suc Zero)) =
  Refl

pub theorem civil_fields_step
      (n : BinNat)
    : Equal CivilFields
        (civil_fields (date_of_day (bin_add n (BinOf PosOne))))
        (civil_fields_next (civil_fields (date_of_day n))) =
  let
    now : CivilDay = date_of_day n;
    later : CivilDay = date_of_day (bin_next n);
    next : CivilDay = civil_day_next now
  in
    trans
      CivilFields
      (civil_fields later)
      (civil_fields next)
      (civil_fields_next (civil_fields now))
      (cong CivilDay CivilFields later next civil_fields (civil_day_step n))
      (fields_rule_step now (civil_date_valid n))

pub theorem civil_day_rank (n : BinNat) : Equal BinNat (civil_day_number (date_of_day n)) n =
  let
    date : CivilDay = date_of_day n;
    ordinal : BinNat = civil_day_number date
  in
    bin_from_value
      ordinal
      n
      (trans
        Nat
        (nat_of_bin ordinal)
        (day_number date)
        (nat_of_bin n)
        (rank_binary_value era_widths cycle_days date)
        (civil_day_inverse n))

pub theorem civil_day_step
      (n : BinNat)
    : Equal CivilDay (date_of_day (bin_add n (BinOf PosOne))) (civil_day_next (date_of_day n)) =
  calendar_step
    era_widths
    cycle_days
    n
    (rooted_cycle_size after_first_january m31)
    (rooted_cycle_nonempty after_first_january m31 Proved)

pub theorem civil_date_valid (n : BinNat) : IsTrue (civil_day_valid (date_of_day n)) =
  date_validity era_widths cycle_days n (rooted_cycle_size after_first_january m31)

pub theorem civil_month_in_year
      (date : CivilDay)
    : IsTrue (leq_nat (civil_month date) civil_month_count) =
  match date {
    EraDay era pos ↦ civil_month_bound_at era pos
  }

pub theorem civil_day_in_month
      (n : BinNat)
    : IsTrue (leq_nat (civil_month_day (date_of_day n)) (civil_month_length (date_of_day n))) =
  month_day_bound (date_of_day n) (civil_date_valid n)

pub theorem civil_clock_bounds
      (seconds : BinNat) (inside : IsTrue (clock_second_in_range seconds))
    : IsTrue (civil_clock_valid (clock_of_second_of_day seconds)) =
  let
    hm : (q : BinNat) × BinNat = bin_divmod seconds seconds_per_hour;
    rm : BinNat = rem hm;
    ms : (q : BinNat) × BinNat = bin_divmod rm seconds_per_minute;
    facts_h : division seconds seconds_per_hour hm =
      (proof division_view for bin_divmod) seconds seconds_per_hour;
    facts_m : division rm seconds_per_minute ms =
      (proof division_view for bin_divmod) rm seconds_per_minute;
    hours : IsTrue (bin_small (quo hm) hours_per_day) =
      parts_under
        seconds
        seconds_per_hour
        hm
        seconds_per_day
        hours_per_day
        (pred_small (nat_of_bin (BinOf seconds_per_hour)))
        Proved
        (product_size seconds_per_hour hours_per_day seconds_per_day hours_partition)
        facts_h
        inside;
    minutes : IsTrue (bin_small (quo ms) seconds_per_minute) =
      parts_under
        rm
        seconds_per_minute
        ms
        seconds_per_hour
        seconds_per_minute
        (pred_small (nat_of_bin (BinOf seconds_per_minute)))
        Proved
        (product_size seconds_per_minute seconds_per_minute seconds_per_hour minutes_partition)
        facts_m
        facts_h.2
  in
    (proof intro for bool_and)
      (bin_small (quo hm) hours_per_day)
      (bool_and (bin_small (quo ms) seconds_per_minute) (bin_small (rem ms) seconds_per_minute))
      hours
      ((proof intro for bool_and)
        (bin_small (quo ms) seconds_per_minute)
        (bin_small (rem ms) seconds_per_minute)
        minutes
        facts_m.2)

pub theorem civil_clock_recompose
      (seconds : BinNat)
    : Equal BinNat (second_of_day (clock_of_second_of_day seconds)) seconds =
  let
    hm : (q : BinNat) × BinNat = bin_divmod seconds seconds_per_hour;
    h : BinNat = quo hm;
    remainder : BinNat = rem hm;
    ms : (q : BinNat) × BinNat = bin_divmod remainder seconds_per_minute;
    rest : BinNat = join_parts seconds_per_minute (quo ms) (rem ms);
    min_spec : division remainder seconds_per_minute ms =
      (proof division_view for bin_divmod) remainder seconds_per_minute;
    hour_spec : division seconds seconds_per_hour hm =
      (proof division_view for bin_divmod) seconds seconds_per_hour
  in
    trans
      BinNat
      (join_parts seconds_per_hour h rest)
      (join_parts seconds_per_hour h remainder)
      seconds
      (cong
        BinNat
        BinNat
        rest
        remainder
        (join_parts seconds_per_hour h)
        (join_matches_division remainder seconds_per_minute ms min_spec))
      (join_matches_division seconds seconds_per_hour hm hour_spec)

pub theorem civil_weekday_step
      (n : BinNat)
    : Equal Weekday
        (weekday_of_day (bin_add n (BinOf PosOne)))
        (weekday_next (weekday_of_day n)) =
  weekday_step_case
    n
    (lt_nat (Suc (nat_of_bin (rem (bin_divmod n seven_days)))) (nat_of_bin (BinOf seven_days)))
    Refl
```

## Calendar arithmetic and proofs

Binary division selects an era and a bounded day offset. The scan uses
month widths from the fixed layout, and the rank sums the preceding
widths. This structural step is not the Gregorian step law on its own.

```ken
fn quo (parts : (q : BinNat) × BinNat) : BinNat = parts.1

fn rem (parts : (q : BinNat) × BinNat) : BinNat = parts.2

fn division (n : BinNat) (d : BinPos) (qr : (q : BinNat) × BinNat) : Omega =
  (bond : Equal
    Nat
    (nat_of_bin n)
    (add (mul (nat_of_bin (BinOf d)) (nat_of_bin (quo qr))) (nat_of_bin (rem qr))))
    × IsTrue (lt_nat (nat_of_bin (rem qr)) (nat_of_bin (BinOf d)))

proof division_view for bin_divmod (n : BinNat) (d : BinPos) : division n d (bin_divmod n d) =
  let
    qr : (q : BinNat) × BinNat = bin_divmod n d;
    z : Nat = nat_of_bin (rem qr);
    q : Nat = nat_of_bin (quo qr);
    k : Nat = nat_of_bin (BinOf d);
    facts : (bond : Equal Nat (nat_of_bin n) (add (mul q k) z)) × IsTrue (lt_nat z k) =
      (proof value for bin_divmod) n d
  in
    (trans
      Nat
      (nat_of_bin n)
      (add (mul q k) z)
      (add (mul k q) z)
      facts.1
      (cong Nat Nat (mul q k) (mul k q) (λx.add x z) ((proof comm for mul) q k)),
      facts.2)

theorem add_exchange
      (x : Nat) (a : Nat) (b : Nat)
    : Equal Nat (add (add x a) b) (add (add x b) a) =
  trans
    Nat
    (add (add x a) b)
    (add x (add a b))
    (add (add x b) a)
    (sym Nat (add x (add a b)) (add (add x a) b) ((proof assoc for add) x a b))
    (trans
      Nat
      (add x (add a b))
      (add x (add b a))
      (add (add x b) a)
      (cong Nat Nat (add a b) (add b a) (add x) ((proof comm for add) a b))
      ((proof assoc for add) x b a))

theorem residue_lt_block_sum
      (d : Nat) (r : Nat) (x : Nat) (s : Nat) (inside : IsTrue (lt_nat r d))
    : IsTrue (lt_nat r (add (add x d) s)) =
  let
    a : Nat = add (add x d) s;
    b : Nat = add (add d x) s;
    ap : Equal Nat a b =
      cong Nat Nat (add x d) (add d x) (λv. add v s) ((proof comm for add) x d);
    le : IsTrue (leq_nat d b) =
      (proof trans for leq_nat)
        d
        (add d x)
        b
        (leq_nat_add_left_bound d x)
        (leq_nat_add_left_bound (add d x) s);
    between : IsTrue (leq_nat (Suc r) b) =
      (proof trans for leq_nat) (Suc r) d b ((proof to_leq_suc for lt_nat) r d inside) le;
    strict : IsTrue (lt_nat r b) = (proof from_leq_suc for lt_nat) r b between
  in
    trans Bool (lt_nat r a) (lt_nat r b) True (cong Nat Bool a b (lt_nat r) ap) strict

theorem empty_block_conflict
      (d : Nat)
      (r : Nat)
      (p : Nat)
      (s : Nat)
      (inside : IsTrue (lt_nat r d))
      (same : Equal Nat (add Zero r) (add (add (mul d p) d) s))
    : Bottom =
  let
    right : Nat = add (add (mul d p) d) s;
    e : Equal Nat r right =
      trans Nat r (add Zero r) right (sym Nat (add Zero r) r ((proof zero_l for add) r)) same;
    strict : IsTrue (lt_nat r right) = residue_lt_block_sum d r (mul d p) s inside;
    reflexive : IsTrue (leq_nat r r) = (proof refl for leq_nat) r;
    diagonal : IsTrue (lt_nat r r) =
      trans Bool (lt_nat r r) (lt_nat r right) True (cong Nat Bool r right (lt_nat r) e) strict
  in
    absurd
      (trans
        Bool
        False
        (lt_nat r r)
        True
        (sym Bool (lt_nat r r) False ((proof leq_not_lt for lt_nat) r r reflexive))
        diagonal)

theorem unique_pair
      (d : Nat) (q : Nat)
    : (p : Nat)
      → (r : Nat)
      → (s : Nat)
      → IsTrue (lt_nat r d)
      → IsTrue (lt_nat s d)
      → Equal Nat (add (mul d q) r) (add (mul d p) s)
      → ((quotients : Equal Nat q p) × Equal Nat r s) =
  match q {
    Zero ↦
      λp.
        match p {
          Zero ↦
            λr s small_r small_s same.
              (Proved,
                trans
                  Nat
                  r
                  (add Zero r)
                  s
                  (sym Nat (add Zero r) r ((proof zero_l for add) r))
                  (trans Nat (add Zero r) (add Zero s) s same ((proof zero_l for add) s)));
          Suc p0 ↦
            λr s small_r small_s same. absurd (empty_block_conflict d r p0 s small_r same)
        };
    Suc q0 ↦
      λp.
        match p {
          Zero ↦
            λr s small_r small_s same.
              absurd
                (empty_block_conflict
                  d
                  s
                  q0
                  r
                  small_s
                  (sym Nat (add (add (mul d q0) d) r) (add Zero s) same));
          Suc p0 ↦
            λr s small_r small_s same.
              let
                x : Nat = mul d q0;
                y : Nat = mul d p0;
                lhs : Nat = add (add x r) d;
                rhs : Nat = add (add y s) d;
                eq_outer : Equal Nat lhs rhs =
                  trans
                    Nat
                    lhs
                    (add (add x d) r)
                    rhs
                    (add_exchange x r d)
                    (trans
                      Nat
                      (add (add x d) r)
                      (add (add y d) s)
                      rhs
                      same
                      (add_exchange y d s));
                eq_inner : Equal Nat (add x r) (add y s) =
                  add_cancel_r (add x r) (add y s) d eq_outer;
                prior : (quotients : Equal Nat q0 p0) × Equal Nat r s =
                  unique_pair d q0 p0 r s small_r small_s eq_inner
              in
                (cong Nat Nat q0 p0 Suc prior.1, prior.2)
        }
  }

const one_bin : BinNat = BinOf PosOne

fn bin_next (x : BinNat) : BinNat = bin_add x one_bin

theorem bin_next_value (x : BinNat) : Equal Nat (nat_of_bin (bin_next x)) (Suc (nat_of_bin x)) =
  (proof value for bin_add) x one_bin

theorem bin_from_value
      (x : BinNat) (y : BinNat) (e : Equal Nat (nat_of_bin x) (nat_of_bin y))
    : Equal BinNat x y =
  trans
    BinNat
    x
    (bin_of_nat (nat_of_bin x))
    y
    (sym BinNat (bin_of_nat (nat_of_bin x)) x ((proof value for nat_of_bin) x))
    (trans
      BinNat
      (bin_of_nat (nat_of_bin x))
      (bin_of_nat (nat_of_bin y))
      y
      (cong Nat BinNat (nat_of_bin x) (nat_of_bin y) bin_of_nat e)
      ((proof value for nat_of_bin) y))

fn day_parts (q : BinNat) (r : BinNat) : (quot : BinNat) × BinNat = (q, r)

theorem division_certifies
      (n : BinNat)
      (d : BinPos)
      (q : BinNat)
      (r : BinNat)
      (bounds : division n d (day_parts q r))
    : (quotient : Equal BinNat (quo (bin_divmod n d)) q)
      × Equal BinNat (rem (bin_divmod n d)) r =
  let
    observed : (x : BinNat) × BinNat = bin_divmod n d;
    n0 : Nat = nat_of_bin n;
    d0 : Nat = nat_of_bin (BinOf d);
    u : BinNat = quo observed;
    v : BinNat = rem observed;
    actual : division n d observed = (proof division_view for bin_divmod) n d;
    l : Nat = add (mul d0 (nat_of_bin u)) (nat_of_bin v);
    k : Nat = add (mul d0 (nat_of_bin q)) (nat_of_bin r);
    unique : (qq : Equal Nat (nat_of_bin u) (nat_of_bin q))
      × Equal Nat (nat_of_bin v) (nat_of_bin r) =
      unique_pair
        d0
        (nat_of_bin u)
        (nat_of_bin q)
        (nat_of_bin v)
        (nat_of_bin r)
        actual.2
        bounds.2
        (trans Nat l n0 k (sym Nat n0 l actual.1) bounds.1)
  in
    (bin_from_value u q unique.1, bin_from_value v r unique.2)

fn inside_parts (parts : (q : BinNat) × BinNat) : (q : BinNat) × BinNat =
  day_parts (quo parts) (bin_next (rem parts))

fn carried_parts (parts : (q : BinNat) × BinNat) : (q : BinNat) × BinNat =
  day_parts (bin_next (quo parts)) BinZero

theorem stay_spec
      (n : BinNat)
      (d : BinPos)
      (parts : (q : BinNat) × BinNat)
      (prior : division n d parts)
      (still : IsTrue (lt_nat (Suc (nat_of_bin (rem parts))) (nat_of_bin (BinOf d))))
    : division (bin_next n) d (inside_parts parts) =
  let
    n0 : Nat = nat_of_bin n;
    next : Nat = nat_of_bin (bin_next n);
    r : Nat = nat_of_bin (rem parts);
    r2 : Nat = nat_of_bin (bin_next (rem parts));
    blocks : Nat = mul (nat_of_bin (BinOf d)) (nat_of_bin (quo parts));
    residual : Equal Nat r2 (Suc r) = bin_next_value (rem parts);
    size : Nat = nat_of_bin (BinOf d)
  in
    (trans
      Nat
      next
      (Suc n0)
      (add blocks r2)
      (bin_next_value n)
      (trans
        Nat
        (Suc n0)
        (add blocks (Suc r))
        (add blocks r2)
        (cong Nat Nat n0 (add blocks r) Suc prior.1)
        (cong Nat Nat (Suc r) r2 (add blocks) (sym Nat r2 (Suc r) residual))),
      trans
        Bool
        (lt_nat r2 size)
        (lt_nat (Suc r) size)
        True
        (cong Nat Bool r2 (Suc r) (λv.lt_nat v size) residual)
        still)

theorem right_at_width
      (r : Nat)
      (d : Nat)
      (was : IsTrue (lt_nat r d))
      (fills : Equal Bool (lt_nat (Suc r) d) False)
    : Equal Nat (Suc r) d =
  (proof antisym for leq_nat)
    (Suc r)
    d
    ((proof to_leq_suc for lt_nat) r d was)
    ((proof false_reverse_leq for lt_nat) (Suc r) d fills)

theorem carry_spec
      (n : BinNat)
      (d : BinPos)
      (parts : (q : BinNat) × BinNat)
      (prior : division n d parts)
      (fills : Equal Bool (lt_nat (Suc (nat_of_bin (rem parts))) (nat_of_bin (BinOf d))) False)
      (positive : IsTrue (lt_nat Zero (nat_of_bin (BinOf d))))
    : division (bin_next n) d (carried_parts parts) =
  let
    n0 : Nat = nat_of_bin n;
    next : Nat = nat_of_bin (bin_next n);
    q : Nat = nat_of_bin (quo parts);
    q2 : Nat = nat_of_bin (bin_next (quo parts));
    r : Nat = nat_of_bin (rem parts);
    size : Nat = nat_of_bin (BinOf d);
    blocks : Nat = mul size q;
    step : Equal Nat (Suc n0) (add blocks (Suc r)) = cong Nat Nat n0 (add blocks r) Suc prior.1;
    reaches_end : Equal Nat (Suc r) size = right_at_width r size prior.2 fills;
    advances_q : Equal Nat q2 (Suc q) = bin_next_value (quo parts)
  in
    (trans
      Nat
      next
      (Suc n0)
      (mul size q2)
      (bin_next_value n)
      (trans
        Nat
        (Suc n0)
        (add blocks (Suc r))
        (mul size q2)
        step
        (trans
          Nat
          (add blocks (Suc r))
          (mul size (Suc q))
          (mul size q2)
          (cong Nat Nat (Suc r) size (add blocks) reaches_end)
          (cong Nat Nat (Suc q) q2 (mul size) (sym Nat q2 (Suc q) advances_q)))),
      positive)

data Cut = Here Nat | After Nat

fn advance_here (c : Cut) : Cut =
  match c {
    Here r ↦ Here (Suc r);
    After r ↦ After r
  }

fn cut (width : Nat) (n : Nat) : Cut =
  match width {
    Zero ↦ After n;
    Suc tail ↦
      match n {
        Zero ↦ Here Zero;
        Suc n0 ↦ advance_here (cut tail n0)
      }
  }

fn cut_meaning (width : Nat) (n : Nat) (part : Cut) : Omega =
  match part {
    Here r ↦ (in_range : IsTrue (lt_nat r width)) × Equal Nat n r;
    After r ↦ Equal Nat n (add r width)
  }

theorem cut_advance
      (width : Nat) (n : Nat) (part : Cut)
    : cut_meaning width n part → cut_meaning (Suc width) (Suc n) (advance_here part) =
  match part {
    Here r ↦ λfacts. (facts.1, cong Nat Nat n r Suc facts.2);
    After r ↦ λeq. cong Nat Nat n (add r width) Suc eq
  }

theorem cut_value (width : Nat) : (n : Nat) → cut_meaning width n (cut width n) =
  match width {
    Zero ↦ λn. Refl;
    Suc w0 ↦
      λn.
        match n {
          Zero ↦ (Proved, Proved);
          Suc n0 ↦ cut_advance w0 n0 (cut w0 n0) (cut_value w0 n0)
        }
  }

theorem cut_here
      (width : Nat)
    : (n : Nat) → IsTrue (lt_nat n width) → Equal Cut (cut width n) (Here n) =
  match width {
    Zero ↦ λn small. absurd ((proof zero_right_absurd for lt_nat) n small);
    Suc w0 ↦
      λn.
        match n {
          Zero ↦ λsmall. Proved;
          Suc n0 ↦
            λsmall. cong Cut Cut (cut w0 n0) (Here n0) advance_here (cut_here w0 n0 small)
        }
  }

theorem cut_after (width : Nat) (r : Nat) : Equal Cut (cut width (add r width)) (After r) =
  match width {
    Zero ↦ Refl;
    Suc w0 ↦ cong Cut Cut (cut w0 (add r w0)) (After r) advance_here (cut_after w0 r)
  }

data Position = At Nat Nat | Past Nat

fn following_span (found : Position) : Position =
  match found {
    At j k ↦ At (Suc j) k;
    Past k ↦ Past k
  }

fn locate (widths : List Nat) (n : Nat) : Position =
  match widths {
    Nil ↦ Past n;
    Cons w ws ↦ locate_cut ws (cut w n)
  }

fn locate_cut (ws : List Nat) (part : Cut) : Position =
  match part {
    Here r ↦ At Zero r;
    After r ↦ following_span (locate ws r)
  }

fn burden (widths : List Nat) : Nat =
  match widths {
    Nil ↦ Zero;
    Cons w ws ↦ add (burden ws) w
  }

fn width_at (widths : List Nat) (i : Nat) : Nat =
  match widths {
    Nil ↦ Zero;
    Cons w ws ↦
      match i {
        Zero ↦ w;
        Suc j ↦ width_at ws j
      }
  }

fn span_rank (widths : List Nat) (i : Nat) (j : Nat) : Nat =
  match widths {
    Nil ↦ j;
    Cons w ws ↦
      match i {
        Zero ↦ j;
        Suc tail ↦ add (span_rank ws tail j) w
      }
  }

fn locate_meaning (widths : List Nat) (n : Nat) (pos : Position) : Omega =
  match pos {
    At i j ↦
      (in_range : IsTrue (lt_nat j (width_at widths i))) × Equal Nat n (span_rank widths i j);
    Past r ↦ Equal Nat n (add r (burden widths))
  }

theorem rank_past
      (r : Nat) (w : Nat) (z : Nat)
    : Equal Nat (add (add r z) w) (add r (add z w)) =
  sym Nat (add r (add z w)) (add (add r z) w) ((proof assoc for add) r z w)

theorem skip_span
      (w : Nat)
      (ws : List Nat)
      (n : Nat)
      (r : Nat)
      (pos : Position)
      (eq : Equal Nat n (add r w))
    : locate_meaning ws r pos → locate_meaning (Cons Nat w ws) n (following_span pos) =
  match pos {
    At i j ↦
      λprior.
        (prior.1,
          trans
            Nat
            n
            (add r w)
            (add (span_rank ws i j) w)
            eq
            (cong Nat Nat r (span_rank ws i j) (λx.add x w) prior.2));
    Past k ↦
      λprior.
        trans
          Nat
          n
          (add r w)
          (add k (add (burden ws) w))
          eq
          (trans
            Nat
            (add r w)
            (add (add k (burden ws)) w)
            (add k (add (burden ws) w))
            (cong Nat Nat r (add k (burden ws)) (λx. add x w) prior)
            (rank_past k w (burden ws)))
  }

theorem locate_value (widths : List Nat) (n : Nat) : locate_meaning widths n (locate widths n) =
  match widths {
    Nil ↦ Refl;
    Cons w ws ↦ locate_cut_value w ws n (cut w n) (cut_value w n)
  }

theorem locate_cut_value
      (w : Nat) (ws : List Nat) (n : Nat) (part : Cut)
    : cut_meaning w n part → locate_meaning (Cons Nat w ws) n (locate_cut ws part) =
  match part {
    Here r ↦ λfacts. facts;
    After r ↦ λeq. skip_span w ws n r (locate ws r) eq (locate_value ws r)
  }

fn first_span (widths : List Nat) : Position =
  match widths {
    Nil ↦ Past Zero;
    Cons w ws ↦ first_span_head w ws
  }

fn first_span_head (w : Nat) (ws : List Nat) : Position =
  match w {
    Zero ↦ following_span (first_span ws);
    Suc size ↦ At Zero Zero
  }

fn within_successor (ws : List Nat) (j : Nat) (fits : Bool) : Position =
  match fits {
    True ↦ At Zero j;
    False ↦ following_span (first_span ws)
  }

fn span_successor (widths : List Nat) (i : Nat) (j : Nat) : Position =
  match widths {
    Nil ↦ Past (Suc j);
    Cons w ws ↦
      match i {
        Zero ↦ within_successor ws (Suc j) (lt_nat (Suc j) w);
        Suc i0 ↦ following_span (span_successor ws i0 j)
      }
  }

fn position_successor (widths : List Nat) (pos : Position) : Position =
  match pos {
    At i j ↦ span_successor widths i j;
    Past n ↦ Past (Suc n)
  }

theorem locate_first
      (widths : List Nat)
    : Equal Position (locate widths Zero) (first_span widths) =
  match widths {
    Nil ↦ Proved;
    Cons w ws ↦ locate_first_head ws w
  }

theorem locate_first_head
      (ws : List Nat) (w : Nat)
    : Equal Position (locate_cut ws (cut w Zero)) (first_span_head w ws) =
  match w {
    Zero ↦
      cong Position Position (locate ws Zero) (first_span ws) following_span (locate_first ws);
    Suc w0 ↦ Refl
  }

theorem bump_in_span
      (w : Nat) (j : Nat) (ws : List Nat) (choice : Bool)
    : Equal Bool (lt_nat (Suc j) w) choice
      → IsTrue (lt_nat j w)
      → Equal Position (locate_cut ws (cut w (Suc j))) (within_successor ws (Suc j) choice) =
  match choice {
    True ↦
      λfits was_in.
        cong
          Cut
          Position
          (cut w (Suc j))
          (Here (Suc j))
          (locate_cut ws)
          (cut_here w (Suc j) fits);
    False ↦
      λfits was_in.
        let
          next : Nat = Suc j;
          end_lower : IsTrue (leq_nat next w) = (proof to_leq_suc for lt_nat) j w was_in;
          end_upper : IsTrue (leq_nat w next) =
            (proof false_reverse_leq for lt_nat) next w fits;
          at_end : Equal Nat next w = (proof antisym for leq_nat) next w end_lower end_upper;
          from_zero : Equal Nat next (add Zero w) =
            trans
              Nat
              next
              w
              (add Zero w)
              at_end
              (sym Nat (add Zero w) w ((proof zero_l for add) w));
          drops : Equal Cut (cut w next) (After Zero) =
            trans
              Cut
              (cut w next)
              (cut w (add Zero w))
              (After Zero)
              (cong Nat Cut next (add Zero w) (cut w) from_zero)
              (cut_after w Zero)
        in
          trans
            Position
            (locate_cut ws (cut w next))
            (following_span (locate ws Zero))
            (following_span (first_span ws))
            (cong Cut Position (cut w next) (After Zero) (locate_cut ws) drops)
            (cong
              Position
              Position
              (locate ws Zero)
              (first_span ws)
              following_span
              (locate_first ws))
  }

theorem next_inside
      (w : Nat) (ws : List Nat) (n : Nat) (j : Nat) (facts : cut_meaning w n (Here j))
    : Equal Position (locate (Cons Nat w ws) (Suc n)) (span_successor (Cons Nat w ws) Zero j) =
  trans
    Position
    (locate_cut ws (cut w (Suc n)))
    (locate_cut ws (cut w (Suc j)))
    (within_successor ws (Suc j) (lt_nat (Suc j) w))
    (cong Nat Position n j (λv. locate_cut ws (cut w (Suc v))) facts.2)
    (bump_in_span w j ws (lt_nat (Suc j) w) Refl facts.1)

theorem next_over
      (w : Nat)
      (ws : List Nat)
      (n : Nat)
      (j : Nat)
      (prior : Position)
      (meaning : cut_meaning w n (After j))
      (step : Equal Position (locate ws (Suc j)) (position_successor ws prior))
    : Equal Position
        (locate (Cons Nat w ws) (Suc n))
        (following_span (position_successor ws prior)) =
  let
    at_next : Equal Nat (Suc n) (add (Suc j) w) =
      trans
        Nat
        (Suc n)
        (Suc (add j w))
        (add (Suc j) w)
        (cong Nat Nat n (add j w) Suc meaning)
        (sym Nat (add (Suc j) w) (Suc (add j w)) ((proof suc_l for add) j w));
    after_w : Equal Cut (cut w (Suc n)) (After (Suc j)) =
      trans
        Cut
        (cut w (Suc n))
        (cut w (add (Suc j) w))
        (After (Suc j))
        (cong Nat Cut (Suc n) (add (Suc j) w) (cut w) at_next)
        (cut_after w (Suc j))
  in
    trans
      Position
      (locate_cut ws (cut w (Suc n)))
      (following_span (locate ws (Suc j)))
      (following_span (position_successor ws prior))
      (cong Cut Position (cut w (Suc n)) (After (Suc j)) (locate_cut ws) after_w)
      (cong
        Position
        Position
        (locate ws (Suc j))
        (position_successor ws prior)
        following_span
        step)

theorem following_successor
      (w : Nat) (ws : List Nat) (pos : Position)
    : Equal Position
        (following_span (position_successor ws pos))
        (position_successor (Cons Nat w ws) (following_span pos)) =
  match pos {
    At i j ↦ Refl;
    Past n ↦ Refl
  }

theorem locate_step
      (widths : List Nat) (n : Nat)
    : Equal Position (locate widths (Suc n)) (position_successor widths (locate widths n)) =
  match widths {
    Nil ↦ Refl;
    Cons w ws ↦ locate_cut_step w ws n (cut w n) (cut_value w n)
  }

theorem locate_cut_step
      (w : Nat) (ws : List Nat) (n : Nat) (part : Cut)
    : cut_meaning w n part
      → Equal Position
        (locate (Cons Nat w ws) (Suc n))
        (position_successor (Cons Nat w ws) (locate_cut ws part)) =
  match part {
    Here j ↦ λfacts. next_inside w ws n j facts;
    After j ↦
      λfacts.
        trans
          Position
          (locate (Cons Nat w ws) (Suc n))
          (following_span (position_successor ws (locate ws j)))
          (position_successor (Cons Nat w ws) (following_span (locate ws j)))
          (next_over w ws n j (locate ws j) facts (locate_step ws j))
          (following_successor w ws (locate ws j))
  }

fn day_at (ws : List Nat) (parts : (q : BinNat) × BinNat) : CivilDay =
  EraDay (quo parts) (locate ws (nat_of_bin (rem parts)))

fn calendar_read (ws : List Nat) (width : BinPos) (n : BinNat) : CivilDay =
  day_at ws (bin_divmod n width)

fn prefix_rank (ws : List Nat) (p : Position) : Nat =
  match p {
    At i j ↦ span_rank ws i j;
    Past r ↦ add r (burden ws)
  }

fn calendar_rank (ws : List Nat) (width : BinPos) (date : CivilDay) : Nat =
  match date {
    EraDay era pos ↦ add (mul (nat_of_bin (BinOf width)) (nat_of_bin era)) (prefix_rank ws pos)
  }

theorem found_rank
      (ws : List Nat) (r : Nat) (p : Position)
    : locate_meaning ws r p → Equal Nat r (prefix_rank ws p) =
  match p {
    At i j ↦ λfacts. facts.2;
    Past over ↦ λfacts. facts
  }

theorem calendar_inverse
      (ws : List Nat) (d : BinPos) (n : BinNat)
    : Equal Nat (calendar_rank ws d (calendar_read ws d n)) (nat_of_bin n) =
  let
    parts : (q : BinNat) × BinNat = bin_divmod n d;
    r : Nat = nat_of_bin (rem parts);
    p : Position = locate ws r;
    start : Nat = mul (nat_of_bin (BinOf d)) (nat_of_bin (quo parts));
    facts : division n d parts = (proof division_view for bin_divmod) n d
  in
    sym
      Nat
      (nat_of_bin n)
      (add start (prefix_rank ws p))
      (trans
        Nat
        (nat_of_bin n)
        (add start r)
        (add start (prefix_rank ws p))
        facts.1
        (cong Nat Nat r (prefix_rank ws p) (add start) (found_rank ws r p (locate_value ws r))))

fn carry_date (ws : List Nat) (era : BinNat) (p : Position) : CivilDay =
  match p {
    At i j ↦ EraDay era (At i j);
    Past over ↦ EraDay (bin_next era) (first_span ws)
  }

fn successor_date (ws : List Nat) (date : CivilDay) : CivilDay =
  match date {
    EraDay era p ↦ carry_date ws era (position_successor ws p)
  }

theorem past_not_inside
      (ws : List Nat)
      (r : Nat)
      (over : Nat)
      (size : Equal Nat r (add over (burden ws)))
      (inside : IsTrue (lt_nat r (burden ws)))
    : Bottom =
  let
    d : Nat = burden ws;
    end : Nat = add over d;
    lower : IsTrue (leq_nat d r) =
      trans
        Bool
        (leq_nat d r)
        (leq_nat d end)
        True
        (cong Nat Bool r end (leq_nat d) size)
        (leq_nat_add_right_bound over d);
    no : Equal Bool (lt_nat r d) False = (proof leq_not_lt for lt_nat) d r lower
  in
    absurd (trans Bool False (lt_nat r d) True (sym Bool (lt_nat r d) False no) inside)

theorem carry_inside
      (ws : List Nat)
      (era : BinNat)
      (r : Nat)
      (p : Position)
      (inside : IsTrue (lt_nat r (burden ws)))
    : locate_meaning ws r p → Equal CivilDay (carry_date ws era p) (EraDay era p) =
  match p {
    At i j ↦ λfacts. Refl;
    Past over ↦ λfacts. absurd (past_not_inside ws r over facts inside)
  }

theorem locate_end
      (ws : List Nat) (r : Nat)
    : Equal Position (locate ws (add r (burden ws))) (Past r) =
  match ws {
    Nil ↦ Refl;
    Cons w rest ↦
      let
        z : Nat = add r (burden rest);
        full : Nat = add r (add (burden rest) w);
        shape : Equal Nat full (add z w) = (proof assoc for add) r (burden rest) w
      in
        trans
          Position
          (locate_cut rest (cut w full))
          (following_span (locate rest z))
          (Past r)
          (trans
            Position
            (locate_cut rest (cut w full))
            (locate_cut rest (cut w (add z w)))
            (following_span (locate rest z))
            (cong Nat Position full (add z w) (λv. locate_cut rest (cut w v)) shape)
            (cong Cut Position (cut w (add z w)) (After z) (locate_cut rest) (cut_after w z)))
          (cong Position Position (locate rest z) (Past r) following_span (locate_end rest r))
  }

theorem exhausted
      (ws : List Nat) (n : Nat) (at_end : Equal Nat n (burden ws))
    : Equal Position (locate ws n) (Past Zero) =
  let
    d : Nat = burden ws;
    eq : Equal Nat n (add Zero d) =
      trans Nat n d (add Zero d) at_end (sym Nat (add Zero d) d ((proof zero_l for add) d))
  in
    trans
      Position
      (locate ws n)
      (locate ws (add Zero d))
      (Past Zero)
      (cong Nat Position n (add Zero d) (locate ws) eq)
      (locate_end ws Zero)

fn show_day (ws : List Nat) (era : BinNat) (r : Nat) : CivilDay = EraDay era (locate ws r)

theorem look_equal
      (ws : List Nat)
      (p : (q : BinNat) × BinNat)
      (q0 : BinNat)
      (r : BinNat)
      (eqs : (q_eq : Equal BinNat (quo p) q0) × Equal BinNat (rem p) r)
    : Equal CivilDay (day_at ws p) (show_day ws q0 (nat_of_bin r)) =
  let
    c : BinNat = quo p;
    x : BinNat = rem p
  in
    trans
      CivilDay
      (show_day ws c (nat_of_bin x))
      (show_day ws q0 (nat_of_bin x))
      (show_day ws q0 (nat_of_bin r))
      (cong BinNat CivilDay c q0 (λt. show_day ws t (nat_of_bin x)) eqs.1)
      (cong BinNat CivilDay x r (λt. show_day ws q0 (nat_of_bin t)) eqs.2)

theorem successor_locate
      (ws : List Nat) (era : BinNat) (r : Nat)
    : Equal CivilDay
        (carry_date ws era (locate ws (Suc r)))
        (successor_date ws (show_day ws era r)) =
  cong
    Position
    CivilDay
    (locate ws (Suc r))
    (position_successor ws (locate ws r))
    (carry_date ws era)
    (locate_step ws r)

theorem same_era
      (ws : List Nat)
      (era : BinNat)
      (rem0 : BinNat)
      (fits : IsTrue (lt_nat (Suc (nat_of_bin rem0)) (burden ws)))
    : Equal CivilDay
        (show_day ws era (nat_of_bin (bin_next rem0)))
        (successor_date ws (show_day ws era (nat_of_bin rem0))) =
  let
    r : Nat = nat_of_bin rem0;
    r2 : Nat = nat_of_bin (bin_next rem0);
    p : Position = locate ws (Suc r);
    prefix : CivilDay = show_day ws era (Suc r);
    lifted : CivilDay = carry_date ws era p
  in
    trans
      CivilDay
      (show_day ws era r2)
      prefix
      (successor_date ws (show_day ws era r))
      (cong Nat CivilDay r2 (Suc r) (show_day ws era) (bin_next_value rem0))
      (trans
        CivilDay
        prefix
        lifted
        (successor_date ws (show_day ws era r))
        (sym
          CivilDay
          lifted
          prefix
          (carry_inside ws era (Suc r) p fits (locate_value ws (Suc r))))
        (successor_locate ws era r))

theorem entered_era
      (ws : List Nat) (era : BinNat) (r : Nat) (ends : Equal Nat (Suc r) (burden ws))
    : Equal CivilDay (show_day ws (bin_next era) Zero) (successor_date ws (show_day ws era r)) =
  let
    a : CivilDay = show_day ws (bin_next era) Zero;
    b : CivilDay = EraDay (bin_next era) (first_span ws);
    c : CivilDay = carry_date ws era (locate ws (Suc r));
    e : Equal Position (locate ws (Suc r)) (Past Zero) = exhausted ws (Suc r) ends
  in
    trans
      CivilDay
      a
      b
      (successor_date ws (show_day ws era r))
      (cong
        Position
        CivilDay
        (locate ws Zero)
        (first_span ws)
        (EraDay (bin_next era))
        (locate_first ws))
      (trans
        CivilDay
        b
        c
        (successor_date ws (show_day ws era r))
        (sym
          CivilDay
          c
          b
          (cong Position CivilDay (locate ws (Suc r)) (Past Zero) (carry_date ws era) e))
        (successor_locate ws era r))

theorem calendar_step_case
      (ws : List Nat)
      (d : BinPos)
      (n : BinNat)
      (layout_ok : Equal Nat (nat_of_bin (BinOf d)) (burden ws))
      (positive : IsTrue (lt_nat Zero (nat_of_bin (BinOf d))))
      (fits : Bool)
    : Equal Bool (lt_nat (Suc (nat_of_bin (rem (bin_divmod n d)))) (nat_of_bin (BinOf d))) fits
      → Equal CivilDay
        (calendar_read ws d (bin_next n))
        (successor_date ws (calendar_read ws d n)) =
  let
    parts : (q : BinNat) × BinNat = bin_divmod n d;
    next : BinNat = bin_next n;
    observed : (q : BinNat) × BinNat = bin_divmod next d;
    era : BinNat = quo parts;
    offset : BinNat = rem parts;
    r : Nat = nat_of_bin offset;
    size : Nat = nat_of_bin (BinOf d);
    prior : division n d parts = (proof division_view for bin_divmod) n d;
    goal : CivilDay = successor_date ws (show_day ws era r)
  in
    match fits {
      True ↦
        λfits_width.
          let
            smaller : IsTrue (lt_nat (Suc r) (burden ws)) =
              trans
                Bool
                (lt_nat (Suc r) (burden ws))
                (lt_nat (Suc r) size)
                True
                (cong
                  Nat
                  Bool
                  (burden ws)
                  size
                  (lt_nat (Suc r))
                  (sym Nat size (burden ws) layout_ok))
                fits_width;
            spec : division next d (inside_parts parts) = stay_spec n d parts prior fits_width
          in
            trans
              CivilDay
              (day_at ws observed)
              (show_day ws era (nat_of_bin (bin_next offset)))
              goal
              (look_equal
                ws
                observed
                era
                (bin_next offset)
                (division_certifies next d era (bin_next offset) spec))
              (same_era ws era offset smaller);
      False ↦
        λfills_width.
          let
            ended : Equal Nat (Suc r) (burden ws) =
              trans
                Nat
                (Suc r)
                size
                (burden ws)
                (right_at_width r size prior.2 fills_width)
                layout_ok;
            spec : division next d (carried_parts parts) =
              carry_spec n d parts prior fills_width positive
          in
            trans
              CivilDay
              (day_at ws observed)
              (show_day ws (bin_next era) Zero)
              goal
              (look_equal
                ws
                observed
                (bin_next era)
                BinZero
                (division_certifies next d (bin_next era) BinZero spec))
              (entered_era ws era r ended)
    }

theorem calendar_step
      (ws : List Nat)
      (d : BinPos)
      (n : BinNat)
      (layout_ok : Equal Nat (nat_of_bin (BinOf d)) (burden ws))
      (positive : IsTrue (lt_nat Zero (nat_of_bin (BinOf d))))
    : Equal CivilDay
        (calendar_read ws d (bin_next n))
        (successor_date ws (calendar_read ws d n)) =
  calendar_step_case
    ws
    d
    n
    layout_ok
    positive
    (lt_nat (Suc (nat_of_bin (rem (bin_divmod n d)))) (nat_of_bin (BinOf d)))
    Refl

data CalendarLayout =
  MonthDays BinPos
  | CalendarJoin CalendarLayout CalendarLayout
  | CalendarRepeat Nat CalendarLayout

fn repeat_widths (n : Nat) (ws : List Nat) : List Nat =
  match n {
    Zero ↦ Nil Nat;
    Suc k ↦ list_append Nat ws (repeat_widths k ws)
  }

fn list_widths (layout : CalendarLayout) : List Nat =
  match layout {
    MonthDays d ↦ Cons Nat (nat_of_bin (BinOf d)) (Nil Nat);
    CalendarJoin left right ↦ list_append Nat (list_widths left) (list_widths right);
    CalendarRepeat n block ↦ repeat_widths n (list_widths block)
  }

fn layout_days (layout : CalendarLayout) : BinNat =
  match layout {
    MonthDays d ↦ BinOf d;
    CalendarJoin left right ↦ bin_add (layout_days right) (layout_days left);
    CalendarRepeat n block ↦ bin_mul (layout_days block) (bin_of_nat n)
  }

theorem burden_append
      (left : List Nat) (right : List Nat)
    : Equal Nat (burden (list_append Nat left right)) (add (burden right) (burden left)) =
  match left {
    Nil ↦ Refl;
    Cons w ws ↦
      let
        l : Nat = burden ws;
        r : Nat = burden right;
        whole : Nat = burden (list_append Nat ws right)
      in
        trans
          Nat
          (add whole w)
          (add (add r l) w)
          (add r (add l w))
          (cong Nat Nat whole (add r l) (λv. add v w) (burden_append ws right))
          (sym Nat (add r (add l w)) (add (add r l) w) ((proof assoc for add) r l w))
  }

theorem burden_repeat
      (n : Nat) (ws : List Nat)
    : Equal Nat (burden (repeat_widths n ws)) (mul (burden ws) n) =
  match n {
    Zero ↦ Proved;
    Suc k ↦
      let
        u : Nat = burden ws;
        prior : List Nat = repeat_widths k ws
      in
        trans
          Nat
          (burden (list_append Nat ws prior))
          (add (burden prior) u)
          (add (mul u k) u)
          (burden_append ws prior)
          (cong Nat Nat (burden prior) (mul u k) (λv. add v u) (burden_repeat k ws))
  }

theorem layout_days_value
      (layout : CalendarLayout)
    : Equal Nat (nat_of_bin (layout_days layout)) (burden (list_widths layout)) =
  match layout {
    MonthDays p ↦
      sym
        Nat
        (add Zero (nat_of_bin (BinOf p)))
        (nat_of_bin (BinOf p))
        ((proof zero_l for add) (nat_of_bin (BinOf p)));
    CalendarJoin left right ↦
      join_days_value left right (layout_days_value left) (layout_days_value right);
    CalendarRepeat n block ↦ repeat_days_value n block (layout_days_value block)
  }

theorem join_days_value
      (left : CalendarLayout)
      (right : CalendarLayout)
      (eq_l : Equal Nat (nat_of_bin (layout_days left)) (burden (list_widths left)))
      (eq_r : Equal Nat (nat_of_bin (layout_days right)) (burden (list_widths right)))
    : Equal Nat
        (nat_of_bin (bin_add (layout_days right) (layout_days left)))
        (burden (list_append Nat (list_widths left) (list_widths right))) =
  let
    l : Nat = nat_of_bin (layout_days left);
    r : Nat = nat_of_bin (layout_days right);
    l1 : Nat = burden (list_widths left);
    r1 : Nat = burden (list_widths right);
    exact : Nat = burden (list_append Nat (list_widths left) (list_widths right));
    sums : Equal Nat (add r l) (add r1 l1) =
      trans
        Nat
        (add r l)
        (add r1 l)
        (add r1 l1)
        (cong Nat Nat r r1 (λv. add v l) eq_r)
        (cong Nat Nat l l1 (add r1) eq_l)
  in
    trans
      Nat
      (nat_of_bin (bin_add (layout_days right) (layout_days left)))
      (add r l)
      exact
      ((proof value for bin_add) (layout_days right) (layout_days left))
      (trans
        Nat
        (add r l)
        (add r1 l1)
        exact
        sums
        (sym Nat exact (add r1 l1) (burden_append (list_widths left) (list_widths right))))

theorem repeat_days_value
      (n : Nat)
      (block : CalendarLayout)
      (eq_block : Equal Nat (nat_of_bin (layout_days block)) (burden (list_widths block)))
    : Equal Nat
        (nat_of_bin (bin_mul (layout_days block) (bin_of_nat n)))
        (burden (repeat_widths n (list_widths block))) =
  let
    b : Nat = nat_of_bin (layout_days block);
    c : Nat = nat_of_bin (bin_of_nat n);
    d : Nat = burden (list_widths block);
    exact : Nat = burden (repeat_widths n (list_widths block));
    equal : Equal Nat (mul b c) (mul d n) =
      trans
        Nat
        (mul b c)
        (mul b n)
        (mul d n)
        (cong Nat Nat c n (mul b) ((proof value for bin_of_nat) n))
        (cong Nat Nat b d (λv. mul v n) eq_block)
  in
    trans
      Nat
      (nat_of_bin (bin_mul (layout_days block) (bin_of_nat n)))
      (mul b c)
      exact
      ((proof value for bin_mul) (layout_days block) (bin_of_nat n))
      (trans
        Nat
        (mul b c)
        (mul d n)
        exact
        equal
        (sym Nat exact (mul d n) (burden_repeat n (list_widths block))))

const m28 : BinPos = (PosBit False (PosBit False (PosBit True (PosBit True PosOne))))

const m29 : BinPos = (PosBit True (PosBit False (PosBit True (PosBit True PosOne))))

const m30 : BinPos = (PosBit False (PosBit True (PosBit True (PosBit True PosOne))))

const m31 : BinPos = (PosBit True (PosBit True (PosBit True (PosBit True PosOne))))

const months_in_year : BinPos = (PosBit False (PosBit False (PosBit True PosOne)))

const three : Nat = Suc (Suc (Suc Zero))

const twenty_four : Nat = six_more (six_more (six_more (six_more Zero)))

fn six_more (n : Nat) : Nat = Suc (Suc (Suc (Suc (Suc (Suc n)))))

fn after_january (leap : Bool) : CalendarLayout =
  let feb : BinPos =
    match leap {
      True ↦ m29;
      False ↦ m28
    }
  in
    CalendarJoin (MonthDays feb)
    (CalendarJoin (MonthDays m31)
    (CalendarJoin (MonthDays m30)
    (CalendarJoin (MonthDays m31)
    (CalendarJoin (MonthDays m30)
    (CalendarJoin (MonthDays m31)
    (CalendarJoin (MonthDays m31)
    (CalendarJoin (MonthDays m30)
    (CalendarJoin (MonthDays m31)
    (CalendarJoin (MonthDays m30)
    (MonthDays m31))))))))))

fn year_layout (leap : Bool) : CalendarLayout =
  CalendarJoin (MonthDays m31) (after_january leap)

fn four_year_layout (lead_leap : Bool) : CalendarLayout =
  CalendarJoin (year_layout lead_leap) (CalendarRepeat three (year_layout False))

fn century_layout (lead_leap : Bool) : CalendarLayout =
  CalendarJoin (four_year_layout lead_leap) (CalendarRepeat twenty_four (four_year_layout True))

const after_first_january : CalendarLayout =
  CalendarJoin (after_january True)
  (CalendarJoin (CalendarRepeat three (year_layout False))
  (CalendarJoin (CalendarRepeat twenty_four (four_year_layout True))
  (CalendarRepeat three (century_layout False))))

const era_layout : CalendarLayout = CalendarJoin (MonthDays m31) after_first_january

const era_widths : List Nat = list_widths era_layout

fn as_positive (b : BinNat) : BinPos =
  match b {
    BinZero ↦ PosOne;
    BinOf p ↦ p
  }

fn total_positive (other : BinNat) (first : BinPos) : BinPos =
  as_positive (bin_add other (BinOf first))

theorem width_identity
      (other : BinNat) (first : BinPos)
    : Equal BinNat (BinOf (total_positive other first)) (bin_add other (BinOf first)) =
  match other {
    BinZero ↦ Refl;
    BinOf x ↦ Refl
  }

const cycle_days : BinPos = total_positive (layout_days after_first_january) m31

theorem rooted_cycle_size
      (rest : CalendarLayout) (head : BinPos)
    : Equal Nat
        (nat_of_bin (BinOf (total_positive (layout_days rest) head)))
        (burden (list_widths (CalendarJoin (MonthDays head) rest))) =
  let
    width : BinNat = BinOf (total_positive (layout_days rest) head);
    raw : BinNat = layout_days (CalendarJoin (MonthDays head) rest)
  in
    trans
      Nat
      (nat_of_bin width)
      (nat_of_bin raw)
      (burden (list_widths (CalendarJoin (MonthDays head) rest)))
      (cong BinNat Nat width raw nat_of_bin (width_identity (layout_days rest) head))
      (layout_days_value (CalendarJoin (MonthDays head) rest))

theorem rooted_cycle_nonempty
      (rest : CalendarLayout)
      (head : BinPos)
      (start : IsTrue (lt_nat Zero (nat_of_bin (BinOf head))))
    : IsTrue (lt_nat Zero (nat_of_bin (BinOf (total_positive (layout_days rest) head)))) =
  let
    a : BinNat = layout_days rest;
    b : BinNat = BinOf head;
    exact : BinNat = BinOf (total_positive a head);
    x : Nat = nat_of_bin a;
    y : Nat = nat_of_bin b;
    s : Nat = nat_of_bin exact;
    v : Nat = add x y;
    size : Equal Nat s v =
      trans
        Nat
        s
        (nat_of_bin (bin_add a b))
        v
        (cong BinNat Nat exact (bin_add a b) nat_of_bin (width_identity a head))
        ((proof value for bin_add) a b);
    less : IsTrue (lt_nat Zero v) =
      (proof from_leq_suc for lt_nat)
        Zero
        v
        ((proof trans for leq_nat)
          (Suc Zero)
          y
          v
          ((proof to_leq_suc for lt_nat) Zero y start)
          (leq_nat_add_right_bound x y))
  in
    trans Bool (lt_nat Zero s) (lt_nat Zero v) True (cong Nat Bool s v (lt_nat Zero) size) less
```

### Finding a day in steps of years

`date_of_day` goes through the months one by one, and counts each day of each.
The laws are about that reading. `find_day` gives the same date and passes over
a whole century, four years, year or month at once: in the layout each part
knows its number of days, and the part is entered only if the day lies in it.

```ken
fn moved (months : Nat) (found : Position) : Position =
  match found {
    At i j ↦ At (add i months) j;
    Past r ↦ Past r
  }

-- What two parts of a layout give, one after the other. `beyond` says that the day does not
-- lie in the first, which has that many months and days.
fn in_either
      (first : BinNat → Position)
      (later : BinNat → Position)
      (months : Nat)
      (days : BinNat)
      (n : BinNat)
      (beyond : Bool)
    : Position =
  match beyond {
    False ↦ first n;
    True ↦ moved months (later (bin_sub n days))
  }

fn in_copies
      (copy : BinNat → Position) (months : Nat) (days : BinNat) (copies : Nat) (n : BinNat)
    : Position =
  match copies {
    Zero ↦ Past (nat_of_bin n);
    Suc fewer ↦ in_either copy (in_copies copy months days fewer) months days n (bin_leq days n)
  }

fn in_month (d : BinPos) (n : BinNat) (beyond : Bool) : Position =
  match beyond {
    False ↦ At Zero (nat_of_bin n);
    True ↦ Past (nat_of_bin (bin_sub n (BinOf d)))
  }

fn layout_months (layout : CalendarLayout) : Nat =
  match layout {
    MonthDays _ ↦ Suc Zero;
    CalendarJoin left right ↦ add (layout_months right) (layout_months left);
    CalendarRepeat n block ↦ mul (layout_months block) n
  }

fn seek (layout : CalendarLayout) (n : BinNat) : Position =
  match layout {
    MonthDays d ↦ in_month d n (bin_leq (BinOf d) n);
    CalendarJoin left right ↦
      in_either
        (λday. seek left day)
        (λday. seek right day)
        (layout_months left)
        (layout_days left)
        n
        (bin_leq (layout_days left) n);
    CalendarRepeat copies block ↦
      in_copies (λday. seek block day) (layout_months block) (layout_days block) copies n
  }

fn sought_day (parts : (q : BinNat) × BinNat) : CivilDay =
  EraDay (quo parts) (seek era_layout (rem parts))

pub fn find_day (n : BinNat) : CivilDay = sought_day (bin_divmod n cycle_days)
```

The proof is about two lists of widths, one after the other. If the day lies in
the first list, the second does not matter. If not, the first list is used up,
by `locate_end`, and the rest of the days are looked for in the second.

```ken
theorem months_in_layout
      (layout : CalendarLayout)
    : Equal Nat (layout_months layout) (length Nat (list_widths layout)) =
  match layout {
    MonthDays _ ↦ Proved;
    CalendarJoin left right ↦
      let
        l : List Nat = list_widths left;
        r : List Nat = list_widths right
      in
        trans
          Nat
          (add (layout_months right) (layout_months left))
          (add (length Nat r) (length Nat l))
          (length Nat (list_append Nat l r))
          (trans
            Nat
            (add (layout_months right) (layout_months left))
            (add (length Nat r) (layout_months left))
            (add (length Nat r) (length Nat l))
            (cong
              Nat
              Nat
              (layout_months right)
              (length Nat r)
              (λv. add v (layout_months left))
              (months_in_layout right))
            (cong
              Nat
              Nat
              (layout_months left)
              (length Nat l)
              (add (length Nat r))
              (months_in_layout left)))
          (sym
            Nat
            (length Nat (list_append Nat l r))
            (add (length Nat r) (length Nat l))
            (length_of_append l r));
    CalendarRepeat n block ↦
      trans
        Nat
        (mul (layout_months block) n)
        (mul (length Nat (list_widths block)) n)
        (length Nat (repeat_widths n (list_widths block)))
        (cong
          Nat
          Nat
          (layout_months block)
          (length Nat (list_widths block))
          (λv. mul v n)
          (months_in_layout block))
        (sym
          Nat
          (length Nat (repeat_widths n (list_widths block)))
          (mul (length Nat (list_widths block)) n)
          (length_of_repeat n (list_widths block)))
  }

-- What the second list gives if the first is used up.
fn go_on (ys : List Nat) (months : Nat) (found : Position) : Position =
  match found {
    At i j ↦ At i j;
    Past r ↦ moved months (locate ys r)
  }

theorem moved_by_none (found : Position) : Equal Position (moved Zero found) found =
  match found {
    At _ _ ↦ Refl;
    Past _ ↦ Refl
  }

theorem follow_moved
      (months : Nat) (found : Position)
    : Equal Position (following_span (moved months found)) (moved (Suc months) found) =
  match found {
    At _ _ ↦ Refl;
    Past _ ↦ Refl
  }

theorem follow_go_on
      (ys : List Nat) (months : Nat) (found : Position)
    : Equal Position
        (following_span (go_on ys months found))
        (go_on ys (Suc months) (following_span found)) =
  match found {
    At _ _ ↦ Refl;
    Past r ↦ follow_moved months (locate ys r)
  }

theorem locate_append
      (xs : List Nat) (ys : List Nat) (n : Nat)
    : Equal Position
        (locate (list_append Nat xs ys) n)
        (go_on ys (length Nat xs) (locate xs n)) =
  match xs {
    Nil ↦ sym Position (moved Zero (locate ys n)) (locate ys n) (moved_by_none (locate ys n));
    Cons w ws ↦ locate_append_cut ws ys (cut w n)
  }

theorem locate_append_cut
      (ws : List Nat) (ys : List Nat) (part : Cut)
    : Equal Position
        (locate_cut (list_append Nat ws ys) part)
        (go_on ys (Suc (length Nat ws)) (locate_cut ws part)) =
  match part {
    Here _ ↦ Refl;
    After r ↦
      trans
        Position
        (following_span (locate (list_append Nat ws ys) r))
        (following_span (go_on ys (length Nat ws) (locate ws r)))
        (go_on ys (Suc (length Nat ws)) (following_span (locate ws r)))
        (cong
          Position
          Position
          (locate (list_append Nat ws ys) r)
          (go_on ys (length Nat ws) (locate ws r))
          following_span
          (locate_append ws ys r))
        (follow_go_on ys (length Nat ws) (locate ws r))
  }

theorem stays_inside
      (xs : List Nat)
      (ys : List Nat)
      (months : Nat)
      (n : Nat)
      (inside : IsTrue (lt_nat n (burden xs)))
      (found : Position)
    : locate_meaning xs n found → Equal Position (go_on ys months found) found =
  match found {
    At _ _ ↦ λ_. Refl;
    Past over ↦ λfacts. absurd (past_not_inside xs n over facts inside)
  }

theorem found_in_either
      (xs : List Nat)
      (ys : List Nat)
      (first : BinNat → Position)
      (later : BinNat → Position)
      (months : Nat)
      (days : BinNat)
      (all_months : Equal Nat months (length Nat xs))
      (all_days : Equal Nat (nat_of_bin days) (burden xs))
      (first_finds : (m : BinNat) → Equal Position (first m) (locate xs (nat_of_bin m)))
      (later_finds : (m : BinNat) → Equal Position (later m) (locate ys (nat_of_bin m)))
      (n : BinNat)
      (beyond : Bool)
    : Equal Bool (bin_leq days n) beyond
      → Equal Position
        (in_either first later months days n beyond)
        (locate (list_append Nat xs ys) (nat_of_bin n)) =
  match beyond {
    False ↦
      λmeasured.
        let
          day : Nat = nat_of_bin n;
          inside : IsTrue (lt_nat day (burden xs)) = day_inside days n xs all_days measured
        in
          trans
            Position
            (first n)
            (locate xs day)
            (locate (list_append Nat xs ys) day)
            (first_finds n)
            (sym
              Position
              (locate (list_append Nat xs ys) day)
              (locate xs day)
              (trans
                Position
                (locate (list_append Nat xs ys) day)
                (go_on ys (length Nat xs) (locate xs day))
                (locate xs day)
                (locate_append xs ys day)
                (stays_inside
                  xs
                  ys
                  (length Nat xs)
                  day
                  inside
                  (locate xs day)
                  (locate_value xs day))));
    True ↦
      λmeasured.
        let
          rest : BinNat = bin_sub n days;
          left_over : Nat = nat_of_bin rest;
          day : Nat = nat_of_bin n;
          whole : Nat = add left_over (burden xs);
          size : Equal Nat whole day =
            trans
              Nat
              whole
              (add left_over (nat_of_bin days))
              day
              (cong
                Nat
                Nat
                (burden xs)
                (nat_of_bin days)
                (add left_over)
                (sym Nat (nat_of_bin days) (burden xs) all_days))
              ((proof value for bin_sub) n days (measured_in_days days n True measured))
        in
          trans
            Position
            (moved months (later rest))
            (go_on ys (length Nat xs) (locate xs day))
            (locate (list_append Nat xs ys) day)
            (trans
              Position
              (moved months (later rest))
              (moved (length Nat xs) (locate ys left_over))
              (go_on ys (length Nat xs) (locate xs day))
              (trans
                Position
                (moved months (later rest))
                (moved (length Nat xs) (later rest))
                (moved (length Nat xs) (locate ys left_over))
                (cong Nat Position months (length Nat xs) (λm. moved m (later rest)) all_months)
                (cong
                  Position
                  Position
                  (later rest)
                  (locate ys left_over)
                  (moved (length Nat xs))
                  (later_finds rest)))
              (sym
                Position
                (go_on ys (length Nat xs) (locate xs day))
                (moved (length Nat xs) (locate ys left_over))
                (cong
                  Position
                  Position
                  (locate xs day)
                  (Past left_over)
                  (go_on ys (length Nat xs))
                  (trans
                    Position
                    (locate xs day)
                    (locate xs whole)
                    (Past left_over)
                    (cong Nat Position day whole (locate xs) (sym Nat whole day size))
                    (locate_end xs left_over)))))
            (sym
              Position
              (locate (list_append Nat xs ys) day)
              (go_on ys (length Nat xs) (locate xs day))
              (locate_append xs ys day))
  }

theorem day_inside
      (days : BinNat)
      (n : BinNat)
      (xs : List Nat)
      (all_days : Equal Nat (nat_of_bin days) (burden xs))
      (measured : Equal Bool (bin_leq days n) False)
    : IsTrue (lt_nat (nat_of_bin n) (burden xs)) =
  let
    day : Nat = nat_of_bin n;
    size : Nat = nat_of_bin days
  in
    trans
      Bool
      (lt_nat day (burden xs))
      (lt_nat day size)
      True
      (cong Nat Bool (burden xs) size (lt_nat day) (sym Nat size (burden xs) all_days))
      (less_if_not_beyond size day (measured_in_days days n False measured))

theorem less_if_not_beyond
      (a : Nat) (b : Nat)
    : Equal Bool (leq_nat a b) False → IsTrue (lt_nat b a) =
  match a {
    Zero ↦ λimpossible. absurd impossible;
    Suc a0 ↦
      match b {
        Zero ↦ λ_. Proved;
        Suc b0 ↦ less_if_not_beyond a0 b0
      }
  }

theorem found_in_copies
      (xs : List Nat)
      (copy : BinNat → Position)
      (months : Nat)
      (days : BinNat)
      (all_months : Equal Nat months (length Nat xs))
      (all_days : Equal Nat (nat_of_bin days) (burden xs))
      (copy_finds : (m : BinNat) → Equal Position (copy m) (locate xs (nat_of_bin m)))
      (copies : Nat)
      (n : BinNat)
    : Equal Position
        (in_copies copy months days copies n)
        (locate (repeat_widths copies xs) (nat_of_bin n)) =
  match copies {
    Zero ↦ Refl;
    Suc fewer ↦
      found_in_either
        xs
        (repeat_widths fewer xs)
        copy
        (in_copies copy months days fewer)
        months
        days
        all_months
        all_days
        copy_finds
        (found_in_copies xs copy months days all_months all_days copy_finds fewer)
        n
        (bin_leq days n)
        Refl
  }

theorem found_in_layout
      (layout : CalendarLayout) (n : BinNat)
    : Equal Position (seek layout n) (locate (list_widths layout) (nat_of_bin n)) =
  match layout {
    MonthDays d ↦ found_in_month d n (bin_leq (BinOf d) n) Refl;
    CalendarJoin left right ↦
      found_in_either
        (list_widths left)
        (list_widths right)
        (λday. seek left day)
        (λday. seek right day)
        (layout_months left)
        (layout_days left)
        (months_in_layout left)
        (layout_days_value left)
        (found_in_layout left)
        (found_in_layout right)
        n
        (bin_leq (layout_days left) n)
        Refl;
    CalendarRepeat copies block ↦
      found_in_copies
        (list_widths block)
        (λday. seek block day)
        (layout_months block)
        (layout_days block)
        (months_in_layout block)
        (layout_days_value block)
        (found_in_layout block)
        copies
        n
  }

theorem found_in_month
      (d : BinPos) (n : BinNat) (beyond : Bool)
    : Equal Bool (bin_leq (BinOf d) n) beyond
      → Equal Position
        (in_month d n beyond)
        (locate (Cons Nat (nat_of_bin (BinOf d)) (Nil Nat)) (nat_of_bin n)) =
  let
    width : Nat = nat_of_bin (BinOf d);
    day : Nat = nat_of_bin n
  in
    match beyond {
      False ↦
        λmeasured.
          sym
            Position
            (locate_cut (Nil Nat) (cut width day))
            (At Zero day)
            (cong
              Cut
              Position
              (cut width day)
              (Here day)
              (locate_cut (Nil Nat))
              (cut_here
                width
                day
                (less_if_not_beyond width day (measured_in_days (BinOf d) n False measured))));
      True ↦
        λmeasured.
          let
            rest : Nat = nat_of_bin (bin_sub n (BinOf d));
            size : Equal Nat (add rest width) day =
              (proof value for bin_sub) n (BinOf d) (measured_in_days (BinOf d) n True measured)
          in
            sym
              Position
              (locate_cut (Nil Nat) (cut width day))
              (Past rest)
              (cong
                Cut
                Position
                (cut width day)
                (After rest)
                (locate_cut (Nil Nat))
                (trans
                  Cut
                  (cut width day)
                  (cut width (add rest width))
                  (After rest)
                  (cong
                    Nat
                    Cut
                    day
                    (add rest width)
                    (cut width)
                    (sym Nat (add rest width) day size))
                  (cut_after width rest)))
    }

theorem measured_in_days
      (days : BinNat)
      (n : BinNat)
      (beyond : Bool)
      (measured : Equal Bool (bin_leq days n) beyond)
    : Equal Bool (leq_nat (nat_of_bin days) (nat_of_bin n)) beyond =
  trans
    Bool
    (leq_nat (nat_of_bin days) (nat_of_bin n))
    (bin_leq days n)
    beyond
    (sym
      Bool
      (bin_leq days n)
      (leq_nat (nat_of_bin days) (nat_of_bin n))
      ((proof value for bin_leq) days n))
    measured

pub proof is_date_of_day for find_day
      (n : BinNat)
    : Equal CivilDay (find_day n) (date_of_day n) =
  let parts : (q : BinNat) × BinNat =
    bin_divmod n cycle_days
  in
    cong
      Position
      CivilDay
      (seek era_layout (rem parts))
      (locate era_widths (nat_of_bin (rem parts)))
      (EraDay (quo parts))
      (found_in_layout era_layout (rem parts))
```

```ken
fn day_number (date : CivilDay) : Nat = calendar_rank era_widths cycle_days date

theorem civil_day_inverse (n : BinNat) : Equal Nat (day_number (date_of_day n)) (nat_of_bin n) =
  calendar_inverse era_widths cycle_days n

fn span_rank_binary (ws : List Nat) (i : Nat) (j : Nat) : BinNat =
  match ws {
    Nil ↦ bin_of_nat j;
    Cons w rest ↦
      match i {
        Zero ↦ bin_of_nat j;
        Suc k ↦ bin_add (span_rank_binary rest k j) (bin_of_nat w)
      }
  }

theorem add_values
      (a : BinNat)
      (b : BinNat)
      (x : Nat)
      (y : Nat)
      (ex : Equal Nat (nat_of_bin a) x)
      (ey : Equal Nat (nat_of_bin b) y)
    : Equal Nat (nat_of_bin (bin_add a b)) (add x y) =
  let
    u : Nat = nat_of_bin a;
    v : Nat = nat_of_bin b
  in
    trans
      Nat
      (nat_of_bin (bin_add a b))
      (add u v)
      (add x y)
      ((proof value for bin_add) a b)
      (trans
        Nat
        (add u v)
        (add x v)
        (add x y)
        (cong Nat Nat u x (λa0. add a0 v) ex)
        (cong Nat Nat v y (add x) ey))

theorem span_rank_value
      (ws : List Nat)
    : (i : Nat)
      → (j : Nat)
      → Equal Nat (nat_of_bin (span_rank_binary ws i j)) (span_rank ws i j) =
  match ws {
    Nil ↦ λi j. (proof value for bin_of_nat) j;
    Cons w rest ↦
      λi.
        match i {
          Zero ↦ λj. (proof value for bin_of_nat) j;
          Suc k ↦
            λj.
              add_values
                (span_rank_binary rest k j)
                (bin_of_nat w)
                (span_rank rest k j)
                w
                (span_rank_value rest k j)
                ((proof value for bin_of_nat) w)
        }
  }

fn local_binary (ws : List Nat) (pos : Position) : BinNat =
  match pos {
    At i j ↦ span_rank_binary ws i j;
    Past over ↦ bin_of_nat (add over (burden ws))
  }

theorem local_binary_value
      (ws : List Nat) (pos : Position)
    : Equal Nat (nat_of_bin (local_binary ws pos)) (prefix_rank ws pos) =
  match pos {
    At i j ↦ span_rank_value ws i j;
    Past over ↦ (proof value for bin_of_nat) (add over (burden ws))
  }

fn rank_binary (ws : List Nat) (width : BinPos) (date : CivilDay) : BinNat =
  match date {
    EraDay era pos ↦ bin_add (bin_mul (BinOf width) era) (local_binary ws pos)
  }

theorem rank_binary_value
      (ws : List Nat) (width : BinPos) (date : CivilDay)
    : Equal Nat (nat_of_bin (rank_binary ws width date)) (calendar_rank ws width date) =
  match date {
    EraDay era pos ↦
      add_values
        (bin_mul (BinOf width) era)
        (local_binary ws pos)
        (mul (nat_of_bin (BinOf width)) (nat_of_bin era))
        (prefix_rank ws pos)
        ((proof value for bin_mul) (BinOf width) era)
        (local_binary_value ws pos)
  }

fn valid_position (ws : List Nat) (p : Position) : Bool =
  match p {
    At i j ↦ lt_nat j (width_at ws i);
    Past over ↦ False
  }

theorem position_valid
      (ws : List Nat) (off : Nat) (p : Position) (inside : IsTrue (lt_nat off (burden ws)))
    : locate_meaning ws off p → IsTrue (valid_position ws p) =
  match p {
    At i j ↦ λfacts. facts.1;
    Past over ↦ λfacts. absurd (past_not_inside ws off over facts inside)
  }

fn date_valid_in (ws : List Nat) (date : CivilDay) : Bool =
  match date {
    EraDay era pos ↦ valid_position ws pos
  }

theorem date_validity
      (ws : List Nat)
      (d : BinPos)
      (n : BinNat)
      (layout_ok : Equal Nat (nat_of_bin (BinOf d)) (burden ws))
    : IsTrue (date_valid_in ws (calendar_read ws d n)) =
  let
    parts : (q : BinNat) × BinNat = bin_divmod n d;
    r : Nat = nat_of_bin (rem parts);
    pos : Position = locate ws r;
    facts : division n d parts = (proof division_view for bin_divmod) n d;
    d0 : Nat = nat_of_bin (BinOf d);
    d1 : Nat = burden ws;
    under : IsTrue (lt_nat r d1) =
      trans
        Bool
        (lt_nat r d1)
        (lt_nat r d0)
        True
        (cong Nat Bool d1 d0 (lt_nat r) (sym Nat d0 d1 layout_ok))
        facts.2
  in
    position_valid ws r pos under (locate_value ws r)

fn week_turn (days : Nat) : Weekday =
  match days {
    Zero ↦ Saturday;
    Suc prior ↦ weekday_next (week_turn prior)
  }

const seven_days : BinPos = PosBit True (PosBit True PosOne)

theorem weekday_stay
      (n : BinNat)
      (fits : IsTrue
        (lt_nat
          (Suc (nat_of_bin (rem (bin_divmod n seven_days))))
          (nat_of_bin (BinOf seven_days))))
    : Equal Weekday
        (weekday_of_day (bin_add n (BinOf PosOne)))
        (weekday_next (weekday_of_day n)) =
  let
    part : (q : BinNat) × BinNat = bin_divmod n seven_days;
    prior : division n seven_days part = (proof division_view for bin_divmod) n seven_days;
    now : BinNat = bin_next n;
    q : BinNat = quo part;
    r : BinNat = rem part;
    actual : BinNat = rem (bin_divmod now seven_days);
    correct : division now seven_days (inside_parts part) =
      stay_spec n seven_days part prior fits;
    equal : (qq : Equal BinNat (quo (bin_divmod now seven_days)) q)
      × Equal BinNat actual (bin_next r) =
      division_certifies now seven_days q (bin_next r) correct
  in
    trans
      Weekday
      (week_turn (nat_of_bin actual))
      (week_turn (nat_of_bin (bin_next r)))
      (week_turn (Suc (nat_of_bin r)))
      (cong BinNat Weekday actual (bin_next r) (λx. week_turn (nat_of_bin x)) equal.2)
      (cong
        Nat
        Weekday
        (nat_of_bin (bin_next r))
        (Suc (nat_of_bin r))
        week_turn
        (bin_next_value r))

theorem week_cycle : Equal Weekday (week_turn (nat_of_bin (BinOf seven_days))) Saturday = Proved

theorem weekday_carry
      (n : BinNat)
      (fills : Equal
        Bool
        (lt_nat
          (Suc (nat_of_bin (rem (bin_divmod n seven_days))))
          (nat_of_bin (BinOf seven_days)))
        False)
    : Equal Weekday
        (weekday_of_day (bin_add n (BinOf PosOne)))
        (weekday_next (weekday_of_day n)) =
  let
    part : (q : BinNat) × BinNat = bin_divmod n seven_days;
    prior : division n seven_days part = (proof division_view for bin_divmod) n seven_days;
    now : BinNat = bin_next n;
    q : BinNat = bin_next (quo part);
    r : Nat = nat_of_bin (rem part);
    actual : BinNat = rem (bin_divmod now seven_days);
    d : Nat = nat_of_bin (BinOf seven_days);
    end : Equal Nat (Suc r) d = right_at_width r d prior.2 fills;
    correct : division now seven_days (carried_parts part) =
      carry_spec n seven_days part prior fills Proved;
    equal : (qq : Equal BinNat (quo (bin_divmod now seven_days)) q)
      × Equal BinNat actual BinZero =
      division_certifies now seven_days q BinZero correct
  in
    trans
      Weekday
      (week_turn (nat_of_bin actual))
      Saturday
      (week_turn (Suc r))
      (cong BinNat Weekday actual BinZero (λx. week_turn (nat_of_bin x)) equal.2)
      (sym
        Weekday
        (week_turn (Suc r))
        Saturday
        (trans
          Weekday
          (week_turn (Suc r))
          (week_turn d)
          Saturday
          (cong Nat Weekday (Suc r) d week_turn end)
          week_cycle))

theorem weekday_step_case
      (n : BinNat) (fits : Bool)
    : Equal Bool
        (lt_nat
          (Suc (nat_of_bin (rem (bin_divmod n seven_days))))
          (nat_of_bin (BinOf seven_days)))
        fits
      → Equal Weekday
        (weekday_of_day (bin_add n (BinOf PosOne)))
        (weekday_next (weekday_of_day n)) =
  match fits {
    True ↦ weekday_stay n;
    False ↦ weekday_carry n
  }

const seconds_per_day : BinPos =
  (PosBit False
  (PosBit False
  (PosBit False
  (PosBit False
  (PosBit False
  (PosBit False
  (PosBit False
  (PosBit True
  (PosBit True
  (PosBit False
  (PosBit False
  (PosBit False
  (PosBit True
  (PosBit False
  (PosBit True
  (PosBit False
  PosOne))))))))))))))))

const seconds_per_hour : BinPos =
  (PosBit False
  (PosBit False
  (PosBit False
  (PosBit False
  (PosBit True
  (PosBit False
  (PosBit False
  (PosBit False
  (PosBit False
  (PosBit True
  (PosBit True
  PosOne)))))))))))

const seconds_per_minute : BinPos =
  (PosBit False (PosBit False (PosBit True (PosBit True (PosBit True PosOne)))))

const hours_per_day : BinPos = PosBit False (PosBit False (PosBit False (PosBit True PosOne)))

fn clock_from_parts (h : BinNat) (ms : (q : BinNat) × BinNat) : CivilClock =
  ClockFields h (quo ms) (rem ms)

fn clock_from_hours (hm : (q : BinNat) × BinNat) : CivilClock =
  clock_from_parts (quo hm) (bin_divmod (rem hm) seconds_per_minute)

fn join_parts (d : BinPos) (q : BinNat) (r : BinNat) : BinNat = bin_add (bin_mul (BinOf d) q) r

theorem join_matches_division
      (n : BinNat) (d : BinPos) (parts : (q : BinNat) × BinNat) (spec : division n d parts)
    : Equal BinNat (join_parts d (quo parts) (rem parts)) n =
  let
    r : BinNat = rem parts;
    q : BinNat = quo parts;
    left : BinNat = join_parts d q r;
    product : BinNat = bin_mul (BinOf d) q;
    size : Nat = mul (nat_of_bin (BinOf d)) (nat_of_bin q);
    n0 : Nat = nat_of_bin n;
    means : Equal Nat (nat_of_bin left) (add size (nat_of_bin r)) =
      add_values product r size (nat_of_bin r) ((proof value for bin_mul) (BinOf d) q) Refl
  in
    bin_from_value
      left
      n
      (trans
        Nat
        (nat_of_bin left)
        (add size (nat_of_bin r))
        n0
        means
        (sym Nat n0 (add size (nat_of_bin r)) spec.1))

fn bin_small (x : BinNat) (width : BinPos) : Bool =
  lt_nat (nat_of_bin x) (nat_of_bin (BinOf width))

theorem under_product
      (n : Nat)
      (base : Nat)
      (q : Nat)
      (r : Nat)
      (cap : Nat)
      (k : Nat)
      (eq : Equal Nat n (add (mul (Suc k) q) r))
      (cap_shape : Equal Nat base (mul (Suc k) cap))
      (fits : IsTrue (lt_nat n base))
      (test : Bool)
    : Equal Bool (lt_nat q cap) test → IsTrue (lt_nat q cap) =
  match test {
    True ↦ λh. h;
    False ↦
      λh.
        let
          d : Nat = Suc k;
          left : Nat = mul d cap;
          right : Nat = mul d q;
          summed : Nat = add right r;
          ordered : IsTrue (leq_nat cap q) = (proof false_reverse_leq for lt_nat) q cap h;
          scaled : IsTrue (leq_nat (mul cap d) (mul q d)) =
            leq_nat_mul_right_mono cap q k ordered;
          left_comm : Equal Nat left (mul cap d) = (proof comm for mul) d cap;
          right_comm : Equal Nat (mul q d) right = (proof comm for mul) q d;
          ordered_product : IsTrue (leq_nat left right) =
            trans
              Bool
              (leq_nat left right)
              (leq_nat (mul cap d) (mul q d))
              True
              (trans
                Bool
                (leq_nat left right)
                (leq_nat (mul cap d) right)
                (leq_nat (mul cap d) (mul q d))
                (cong Nat Bool left (mul cap d) (λv. leq_nat v right) left_comm)
                (cong
                  Nat
                  Bool
                  right
                  (mul q d)
                  (leq_nat (mul cap d))
                  (sym Nat (mul q d) right right_comm)))
              scaled;
          bounded_sum : IsTrue (leq_nat left summed) =
            (proof trans for leq_nat)
              left
              right
              summed
              ordered_product
              (leq_nat_add_left_bound right r);
          reverse : IsTrue (leq_nat base n) =
            trans
              Bool
              (leq_nat base n)
              (leq_nat left summed)
              True
              (trans
                Bool
                (leq_nat base n)
                (leq_nat left n)
                (leq_nat left summed)
                (cong Nat Bool base left (λv. leq_nat v n) cap_shape)
                (cong Nat Bool n summed (leq_nat left) eq))
              bounded_sum;
          no : Equal Bool (lt_nat n base) False = (proof leq_not_lt for lt_nat) base n reverse
        in
          absurd
            (trans Bool False (lt_nat n base) True (sym Bool (lt_nat n base) False no) fits)
  }

theorem parts_under
      (n : BinNat)
      (d : BinPos)
      (parts : (q : BinNat) × BinNat)
      (limit : BinPos)
      (cap : BinPos)
      (k : Nat)
      (divisor : Equal Nat (nat_of_bin (BinOf d)) (Suc k))
      (limit_shape : Equal
        Nat
        (nat_of_bin (BinOf limit))
        (mul (nat_of_bin (BinOf d)) (nat_of_bin (BinOf cap))))
      (spec : division n d parts)
      (inside : IsTrue (bin_small n limit))
    : IsTrue (bin_small (quo parts) cap) =
  let
    d0 : Nat = nat_of_bin (BinOf d);
    q : Nat = nat_of_bin (quo parts);
    r : Nat = nat_of_bin (rem parts);
    cap0 : Nat = nat_of_bin (BinOf cap);
    edge : Nat = nat_of_bin (BinOf limit);
    p : Equal Nat (nat_of_bin n) (add (mul (Suc k) q) r) =
      trans
        Nat
        (nat_of_bin n)
        (add (mul d0 q) r)
        (add (mul (Suc k) q) r)
        spec.1
        (cong Nat Nat d0 (Suc k) (λv. add (mul v q) r) divisor);
    bound : Equal Nat edge (mul (Suc k) cap0) =
      trans
        Nat
        edge
        (mul d0 cap0)
        (mul (Suc k) cap0)
        limit_shape
        (cong Nat Nat d0 (Suc k) (λv. mul v cap0) divisor)
  in
    under_product (nat_of_bin n) edge q r cap0 k p bound inside (lt_nat q cap0) Refl

fn pred_small (n : Nat) : Nat =
  match n {
    Zero ↦ Zero;
    Suc k ↦ k
  }

theorem product_size
      (d : BinPos)
      (k : BinPos)
      (target : BinPos)
      (e : Equal BinNat (BinOf target) (bin_mul (BinOf d) (BinOf k)))
    : Equal Nat
        (nat_of_bin (BinOf target))
        (mul (nat_of_bin (BinOf d)) (nat_of_bin (BinOf k))) =
  trans
    Nat
    (nat_of_bin (BinOf target))
    (nat_of_bin (bin_mul (BinOf d) (BinOf k)))
    (mul (nat_of_bin (BinOf d)) (nat_of_bin (BinOf k)))
    (cong BinNat Nat (BinOf target) (bin_mul (BinOf d) (BinOf k)) nat_of_bin e)
    ((proof value for bin_mul) (BinOf d) (BinOf k))

theorem hours_partition
    : Equal BinNat
        (BinOf seconds_per_day)
        (bin_mul (BinOf seconds_per_hour) (BinOf hours_per_day)) =
  Refl

theorem minutes_partition
    : Equal BinNat
        (BinOf seconds_per_hour)
        (bin_mul (BinOf seconds_per_minute) (BinOf seconds_per_minute)) =
  Refl

const thirty_nine : Nat =
  nat_of_bin
    (BinOf (PosBit True (PosBit True (PosBit True (PosBit False (PosBit False PosOne))))))

fn month_slot (pos : Position) : Nat =
  match pos {
    At slot day ↦ slot;
    Past over ↦ Zero
  }

fn month_parts (date : CivilDay) : (q : BinNat) × BinNat =
  match date {
    EraDay era pos ↦ bin_divmod (bin_of_nat (month_slot pos)) months_in_year
  }

fn civil_month_offset (date : CivilDay) : Nat = nat_of_bin (rem (month_parts date))

theorem month_day_bound
      (date : CivilDay)
    : IsTrue (civil_day_valid date)
      → IsTrue (leq_nat (civil_month_day date) (civil_month_length date)) =
  match date {
    EraDay era pos ↦ month_day_bound_at era pos
  }

theorem month_day_bound_at
      (era : BinNat) (pos : Position)
    : IsTrue (civil_day_valid (EraDay era pos))
      → IsTrue
        (leq_nat (civil_month_day (EraDay era pos)) (civil_month_length (EraDay era pos))) =
  match pos {
    At slot day ↦ λfits. (proof to_leq_suc for lt_nat) day (width_at era_widths slot) fits;
    Past over ↦ λfits. absurd fits
  }

theorem civil_month_bound_at
      (era : BinNat) (pos : Position)
    : IsTrue (leq_nat (civil_month (EraDay era pos)) (nat_of_bin (BinOf months_in_year))) =
  let
    n : BinNat = bin_of_nat (month_slot pos);
    parts : (q : BinNat) × BinNat = bin_divmod n months_in_year;
    facts : division n months_in_year parts =
      (proof division_view for bin_divmod) n months_in_year
  in
    (proof to_leq_suc for lt_nat)
      (nat_of_bin (rem parts))
      (nat_of_bin (BinOf months_in_year))
      facts.2

const epoch_shift : Int = 62167219200

const last_unix_second : Int = 253402300799

fn from_day_clock (ordinal : BinNat) (offset : BinNat) : UtcDateTime =
  UtcFields (find_day ordinal) (clock_of_second_of_day offset) (weekday_of_day ordinal)

fn utc_of_shifted (seconds : BinNat) : UtcDateTime =
  let parts : (q : BinNat) × BinNat =
    bin_divmod seconds seconds_per_day
  in
    from_day_clock (quo parts) (rem parts)

fn int_in_range (lo : Int) (value : Int) (hi : Int) : Bool =
  bool_and (leq_int lo value) (leq_int value hi)

fn fields_in_range
      (year : Int) (month : Int) (day : Int) (hour : Int) (minute : Int) (second : Int)
    : Bool =
  bool_and
    (int_in_range 0 year 9999)
    (bool_and
      (int_in_range 1 month 12)
      (bool_and
        (int_in_range 1 day 31)
        (bool_and
          (int_in_range 0 hour 23)
          (bool_and (int_in_range 0 minute 59) (int_in_range 0 second 59)))))

fn decimal_bytes (n : Int) : Bytes = bytes_encode (list_char_to_string (render_decimal n))

fn pad2 (n : Int) : Bytes =
  let s : Bytes =
    decimal_bytes n
  in
    match leq_int n 9 {
      True ↦ bytes_concat b"0" s;
      False ↦ s
    }

fn pad3 (n : Int) : Bytes =
  match leq_int n 99 {
    True ↦ bytes_concat b"0" (pad2 n);
    False ↦ pad2 n
  }

fn pad4 (n : Int) : Bytes =
  match leq_int n 999 {
    True ↦ bytes_concat b"0" (pad3 n);
    False ↦ pad3 n
  }

fn space_day (n : Int) : Bytes =
  let s : Bytes =
    decimal_bytes n
  in
    match leq_int n 9 {
      True ↦ bytes_concat b" " s;
      False ↦ s
    }

fn month_abbrev (date : CivilDay) : Bytes =
  match nth Bytes (civil_month_offset date) month_names {
    None ↦ b"";
    Some name ↦ name
  }

const month_names : List Bytes =
  (Cons Bytes (b"Jan")
  (Cons Bytes (b"Feb")
  (Cons Bytes (b"Mar")
  (Cons Bytes (b"Apr")
  (Cons Bytes (b"May")
  (Cons Bytes (b"Jun")
  (Cons Bytes (b"Jul")
  (Cons Bytes (b"Aug")
  (Cons Bytes (b"Sep")
  (Cons Bytes (b"Oct")
  (Cons Bytes (b"Nov")
  (Cons Bytes (b"Dec")
  (Nil Bytes)))))))))))))
```

## Gregorian certificate

The certificate checks the layout rather than generating it from the
rule. It covers every slot by splitting joins and repeats, checking one
year at a time, and transporting the three divisibility tests across
400-year offsets. A separate slot-count argument checks the year carry.

The checker compares two closed numbers by computing both, so a few proofs
here keep large numbers behind variables of a general lemma:

- `layout_slots` adds the first part of a join before the rest, because
  `bin_add` reads its first argument twice when the second is one, and the
  other order takes about 2000 additions for eleven months. `quarter_slots`
  and `century_slots` compute their counts through it.
- `one_century_size` goes through `size_from_count`, because the two sides of
  its equality written out in the proof itself are compared as lists of 1200
  months at each step.
- `project_by_boundary` goes through `slot_date_at_equal`, because the same
  transport written with the number 4800 in place of `edge` makes the checker
  divide 4800 by 12, digit by digit, twice.

```ken
theorem fields_rule_step
      (date : CivilDay)
    : IsTrue (civil_day_valid date)
      → Equal CivilFields
        (civil_fields (civil_day_next date))
        (civil_fields_next (civil_fields date)) =
  match date {
    EraDay era p ↦ fields_rule_step_here era p
  }

theorem fields_rule_step_here
      (era : BinNat) (p : Position)
    : IsTrue (valid_position era_widths p)
      → Equal CivilFields
        (civil_fields (civil_day_next (EraDay era p)))
        (civil_fields_next (civil_fields (EraDay era p))) =
  step_for
    era_layout
    era
    p
    (bin_add
      one_bin
      (bin_add
        n11
        (bin_add
          (bin_mul (BinOf months_in_year) (bin_of_nat three))
          (bin_add (bin_mul n48 (bin_of_nat twenty_four)) (bin_mul n1200 (bin_of_nat three))))))
    (join_slot_counts
      (MonthDays m31)
      after_first_january
      one_bin
      (bin_add
        n11
        (bin_add
          (bin_mul (BinOf months_in_year) (bin_of_nat three))
          (bin_add (bin_mul n48 (bin_of_nat twenty_four)) (bin_mul n1200 (bin_of_nat three)))))
      Proved
      (join_slot_counts
        (after_january True)
        (CalendarJoin (CalendarRepeat three (year_layout False))
        (CalendarJoin (CalendarRepeat twenty_four (four_year_layout True))
        (CalendarRepeat three (century_layout False))))
        n11
        (bin_add
          (bin_mul (BinOf months_in_year) (bin_of_nat three))
          (bin_add (bin_mul n48 (bin_of_nat twenty_four)) (bin_mul n1200 (bin_of_nat three))))
        (january_rest_slots True)
        (join_slot_counts
          (CalendarRepeat three (year_layout False))
          (CalendarJoin
            (CalendarRepeat twenty_four (four_year_layout True))
            (CalendarRepeat three (century_layout False)))
          (bin_mul (BinOf months_in_year) (bin_of_nat three))
          (bin_add (bin_mul n48 (bin_of_nat twenty_four)) (bin_mul n1200 (bin_of_nat three)))
          (repeat_slot_counts
            three
            (year_layout False)
            (BinOf months_in_year)
            (year_slots False))
          (join_slot_counts
            (CalendarRepeat twenty_four (four_year_layout True))
            (CalendarRepeat three (century_layout False))
            (bin_mul n48 (bin_of_nat twenty_four))
            (bin_mul n1200 (bin_of_nat three))
            (repeat_slot_counts twenty_four (four_year_layout True) n48 (quarter_slots True))
            (repeat_slot_counts three (century_layout False) n1200 (century_slots False))))))
    Refl
    (project_by_boundary
      era
      (bin_add
        one_bin
        (bin_add
          n11
          (bin_add
            (bin_mul (BinOf months_in_year) (bin_of_nat three))
            (bin_add
              (bin_mul n48 (bin_of_nat twenty_four))
              (bin_mul n1200 (bin_of_nat three))))))
      Refl)
    (λi small.
      era_width_from_sound
        (rule_width era)
        era_layout
        i
        small
        (initial_month_rule
          era
          after_first_january
          (after_first_month_rule
            era
            (CalendarJoin (CalendarRepeat three (year_layout False))
            (CalendarJoin (CalendarRepeat twenty_four (four_year_layout True))
            (CalendarRepeat three (century_layout False))))
            (after_year_zero
              era
              (CalendarJoin
                (CalendarRepeat twenty_four (four_year_layout True))
                (CalendarRepeat three (century_layout False)))
              (tail_after_first_four
                era
                (CalendarRepeat three (century_layout False))
                (rest_centuries_rule era))))))

const four_years_count : BinPos = (PosBit False (PosBit False PosOne))

const century_year_count : BinPos =
  (PosBit False (PosBit False (PosBit True (PosBit False (PosBit False (PosBit True PosOne))))))

const era_year_count : BinPos =
  (PosBit False
  (PosBit False
  (PosBit False
  (PosBit False
  (PosBit True
  (PosBit False
  (PosBit False
  (PosBit True
  PosOne))))))))

fn fields_from_parts (era : BinNat) (parts : (q : BinNat) × BinNat) (day : Nat) : CivilFields =
  CivilYmd
    (bin_add (bin_mul (BinOf era_year_count) era) (quo parts))
    (Suc (nat_of_bin (rem parts)))
    day

fn civil_field_year (date : CivilFields) : BinNat =
  match date {
    CivilYmd y m d ↦ y
  }

fn divides_year (divisor : BinPos) (y : BinNat) : Bool =
  match rem (bin_divmod y divisor) {
    BinZero ↦ True;
    BinOf positive ↦ False
  }

fn month_roll (year : BinNat) (month : Nat) : CivilFields =
  month_roll_branch year month (lt_nat month civil_month_count)

fn month_roll_branch (year : BinNat) (month : Nat) (fits : Bool) : CivilFields =
  match fits {
    True ↦ CivilYmd year (Suc month) (Suc Zero);
    False ↦ CivilYmd (bin_next year) (Suc Zero) (Suc Zero)
  }

fn gregorian_months (leap : Bool) : List Nat =
  let feb : BinPos =
    match leap {
      True ↦ m29;
      False ↦ m28
    }
  in
    Cons Nat (nat_of_bin (BinOf m31))
    (Cons Nat (nat_of_bin (BinOf feb))
    (Cons Nat (nat_of_bin (BinOf m31))
    (Cons Nat (nat_of_bin (BinOf m30))
    (Cons Nat (nat_of_bin (BinOf m31))
    (Cons Nat (nat_of_bin (BinOf m30))
    (Cons Nat (nat_of_bin (BinOf m31))
    (Cons Nat (nat_of_bin (BinOf m31))
    (Cons Nat (nat_of_bin (BinOf m30))
    (Cons Nat (nat_of_bin (BinOf m31))
    (Cons Nat (nat_of_bin (BinOf m30))
    (Cons Nat (nat_of_bin (BinOf m31))
    (Nil Nat))))))))))))

fn shifted (n : BinNat) (d : BinPos) (groups : BinNat) : BinNat =
  bin_add (bin_mul (BinOf d) groups) n

theorem add_same_right
      (a : Nat) (b : Nat) (k : Nat) (h : Equal Nat a b)
    : Equal Nat (add a k) (add b k) =
  cong Nat Nat a b (λv. add v k) h

theorem mul_same_left
      (d : Nat) (a : Nat) (b : Nat) (h : Equal Nat a b)
    : Equal Nat (mul d a) (mul d b) =
  cong Nat Nat a b (mul d) h

theorem width_shift_value
      (d : Nat) (a : Nat) (b : Nat) (r : Nat) (n : Nat) (given : Equal Nat n (add (mul d b) r))
    : Equal Nat (add (mul d a) n) (add (mul d (add a b)) r) =
  let
    base : Nat = mul d a;
    rest : Nat = mul d b;
    all : Nat = mul d (add a b)
  in
    trans
      Nat
      (add base n)
      (add base (add rest r))
      (add all r)
      (cong Nat Nat n (add rest r) (add base) given)
      (trans
        Nat
        (add base (add rest r))
        (add (add base rest) r)
        (add all r)
        ((proof assoc for add) base rest r)
        (add_same_right
          (add base rest)
          all
          r
          (sym Nat all (add base rest) (mul_add_distrib_r d a b))))

theorem shifted_parts
      (d : BinPos)
      (n : BinNat)
      (blocks : BinNat)
      (parts : (q : BinNat) × BinNat)
      (facts : division n d parts)
    : division (shifted n d blocks) d (day_parts (bin_add blocks (quo parts)) (rem parts)) =
  let
    db : BinNat = BinOf d;
    d0 : Nat = nat_of_bin db;
    n0 : Nat = nat_of_bin n;
    b : Nat = nat_of_bin blocks;
    q : Nat = nat_of_bin (quo parts);
    r : Nat = nat_of_bin (rem parts);
    combined : Nat = nat_of_bin (bin_add blocks (quo parts));
    value : Nat = nat_of_bin (shifted n d blocks);
    join_value : Equal Nat value (add (mul d0 b) n0) =
      trans
        Nat
        value
        (add (nat_of_bin (bin_mul db blocks)) n0)
        (add (mul d0 b) n0)
        ((proof value for bin_add) (bin_mul db blocks) n)
        (add_same_right
          (nat_of_bin (bin_mul db blocks))
          (mul d0 b)
          n0
          ((proof value for bin_mul) db blocks));
    product : Equal Nat (mul d0 (add b q)) (mul d0 combined) =
      mul_same_left
        d0
        (add b q)
        combined
        (sym Nat combined (add b q) ((proof value for bin_add) blocks (quo parts)))
  in
    (trans
      Nat
      value
      (add (mul d0 b) n0)
      (add (mul d0 combined) r)
      join_value
      (trans
        Nat
        (add (mul d0 b) n0)
        (add (mul d0 (add b q)) r)
        (add (mul d0 combined) r)
        (width_shift_value d0 b q r n0 facts.1)
        (add_same_right (mul d0 (add b q)) (mul d0 combined) r product)),
      facts.2)

theorem rem_under_shift
      (d : BinPos) (n : BinNat) (groups : BinNat)
    : Equal BinNat (rem (bin_divmod (shifted n d groups) d)) (rem (bin_divmod n d)) =
  let
    p : (q : BinNat) × BinNat = bin_divmod n d;
    q : BinNat = bin_add groups (quo p);
    r : BinNat = rem p;
    moved : BinNat = shifted n d groups;
    prior : division n d p = (proof division_view for bin_divmod) n d;
    eq : (quotients : Equal BinNat (quo (bin_divmod moved d)) q)
      × Equal BinNat (rem (bin_divmod moved d)) r =
      division_certifies moved d q r (shifted_parts d n groups p prior)
  in
    eq.2

fn leap_from_divisibility (by_four : Bool) (by_hundred : Bool) (by_era : Bool) : Bool =
  match by_four {
    False ↦ False;
    True ↦
      match by_hundred {
        False ↦ True;
        True ↦ by_era
      }
  }

fn binary_zero (n : BinNat) : Bool =
  match n {
    BinZero ↦ True;
    BinOf q ↦ False
  }

fn abs_year (era : BinNat) (local : BinNat) : BinNat = shifted local era_year_count era

theorem bin_mul_assoc_right
      (a : BinNat) (b : BinNat) (c : BinNat)
    : Equal BinNat (bin_mul (bin_mul a b) c) (bin_mul a (bin_mul b c)) =
  let
    x : Nat = nat_of_bin a;
    y : Nat = nat_of_bin b;
    z : Nat = nat_of_bin c;
    ab : BinNat = bin_mul a b;
    bc : BinNat = bin_mul b c;
    l : BinNat = bin_mul ab c;
    r : BinNat = bin_mul a bc;
    ml : Nat = mul (mul x y) z;
    mr : Nat = mul x (mul y z);
    left : Equal Nat (nat_of_bin l) ml =
      trans
        Nat
        (nat_of_bin l)
        (mul (nat_of_bin ab) z)
        ml
        ((proof value for bin_mul) ab c)
        (cong Nat Nat (nat_of_bin ab) (mul x y) (λn. mul n z) ((proof value for bin_mul) a b));
    right : Equal Nat (nat_of_bin r) mr =
      trans
        Nat
        (nat_of_bin r)
        (mul x (nat_of_bin bc))
        mr
        ((proof value for bin_mul) a bc)
        (mul_same_left x (nat_of_bin bc) (mul y z) ((proof value for bin_mul) b c));
    assoc : Equal Nat ml mr = sym Nat mr ml ((proof assoc for mul) x y z)
  in
    bin_from_value
      l
      r
      (trans
        Nat
        (nat_of_bin l)
        ml
        (nat_of_bin r)
        left
        (trans Nat ml mr (nat_of_bin r) assoc (sym Nat (nat_of_bin r) mr right)))

theorem eras_divisible_by_four
    : Equal BinNat
        (BinOf era_year_count)
        (bin_mul (BinOf four_years_count) (BinOf century_year_count)) =
  Refl

theorem eras_divisible_by_century
    : Equal BinNat
        (BinOf era_year_count)
        (bin_mul (BinOf century_year_count) (BinOf four_years_count)) =
  Refl

theorem scaled_era_multiple
      (era : BinNat)
      (d : BinPos)
      (factor : BinPos)
      (cycle : Equal BinNat (BinOf era_year_count) (bin_mul (BinOf d) (BinOf factor)))
    : Equal BinNat
        (bin_mul (BinOf era_year_count) era)
        (bin_mul (BinOf d) (bin_mul (BinOf factor) era)) =
  let
    count : BinNat = BinOf era_year_count;
    other : BinNat = bin_mul (BinOf d) (BinOf factor)
  in
    trans
      BinNat
      (bin_mul count era)
      (bin_mul other era)
      (bin_mul (BinOf d) (bin_mul (BinOf factor) era))
      (cong BinNat BinNat count other (λn. bin_mul n era) cycle)
      (bin_mul_assoc_right (BinOf d) (BinOf factor) era)

theorem shift_divisible
      (d : BinPos) (n : BinNat) (groups : BinNat)
    : Equal Bool (divides_year d (shifted n d groups)) (divides_year d n) =
  cong
    BinNat
    Bool
    (rem (bin_divmod (shifted n d groups) d))
    (rem (bin_divmod n d))
    binary_zero
    (rem_under_shift d n groups)

theorem divisor_under_era
      (era : BinNat)
      (local : BinNat)
      (d : BinPos)
      (factor : BinPos)
      (cycle : Equal BinNat (BinOf era_year_count) (bin_mul (BinOf d) (BinOf factor)))
    : Equal Bool (divides_year d (abs_year era local)) (divides_year d local) =
  let
    start : BinNat = bin_mul (BinOf era_year_count) era;
    count : BinNat = bin_mul (BinOf factor) era;
    scaled : BinNat = bin_mul (BinOf d) count
  in
    trans
      Bool
      (divides_year d (bin_add start local))
      (divides_year d (bin_add scaled local))
      (divides_year d local)
      (cong
        BinNat
        Bool
        start
        scaled
        (λn. divides_year d (bin_add n local))
        (scaled_era_multiple era d factor cycle))
      (shift_divisible d local count)

theorem leap_transport
      (a4 : Bool)
      (a100 : Bool)
      (a400 : Bool)
      (b4 : Bool)
      (b100 : Bool)
      (b400 : Bool)
      (div_four : Equal Bool a4 b4)
      (div_century : Equal Bool a100 b100)
      (div_era : Equal Bool a400 b400)
    : Equal Bool (leap_from_divisibility a4 a100 a400) (leap_from_divisibility b4 b100 b400) =
  trans
    Bool
    (leap_from_divisibility a4 a100 a400)
    (leap_from_divisibility b4 a100 a400)
    (leap_from_divisibility b4 b100 b400)
    (cong Bool Bool a4 b4 (λb. leap_from_divisibility b a100 a400) div_four)
    (trans
      Bool
      (leap_from_divisibility b4 a100 a400)
      (leap_from_divisibility b4 b100 a400)
      (leap_from_divisibility b4 b100 b400)
      (cong Bool Bool a100 b100 (λb. leap_from_divisibility b4 b a400) div_century)
      (cong Bool Bool a400 b400 (leap_from_divisibility b4 b100) div_era))

theorem era_preserves_civil_leap
      (era : BinNat) (local : BinNat)
    : Equal Bool (civil_leap (abs_year era local)) (civil_leap local) =
  let year : BinNat =
    abs_year era local
  in
    leap_transport
      (divides_year four_years_count year)
      (divides_year century_year_count year)
      (divides_year era_year_count year)
      (divides_year four_years_count local)
      (divides_year century_year_count local)
      (divides_year era_year_count local)
      (divisor_under_era era local four_years_count century_year_count eras_divisible_by_four)
      (divisor_under_era
        era
        local
        century_year_count
        four_years_count
        eras_divisible_by_century)
      (shift_divisible era_year_count local era)

theorem increment_under_offset
      (n : BinNat) (offset : BinNat)
    : Equal BinNat (bin_add offset (bin_next n)) (bin_next (bin_add offset n)) =
  let
    k : Nat = nat_of_bin offset;
    x : Nat = nat_of_bin n;
    l : BinNat = bin_add offset (bin_next n);
    r : BinNat = bin_next (bin_add offset n);
    a : Nat = add k (nat_of_bin (bin_next n));
    b : Nat = Suc (add k x);
    c : Nat = Suc (nat_of_bin (bin_add offset n))
  in
    bin_from_value
      l
      r
      (trans
        Nat
        (nat_of_bin l)
        a
        (nat_of_bin r)
        ((proof value for bin_add) offset (bin_next n))
        (trans
          Nat
          a
          b
          (nat_of_bin r)
          (cong Nat Nat (nat_of_bin (bin_next n)) (Suc x) (add k) (bin_next_value n))
          (trans
            Nat
            b
            c
            (nat_of_bin r)
            (cong
              Nat
              Nat
              (add k x)
              (nat_of_bin (bin_add offset n))
              Suc
              (sym
                Nat
                (nat_of_bin (bin_add offset n))
                (add k x)
                ((proof value for bin_add) offset n)))
            (sym Nat (nat_of_bin r) c (bin_next_value (bin_add offset n))))))

theorem year_in_era_step
      (era : BinNat) (local : BinNat)
    : Equal BinNat (abs_year era (bin_next local)) (bin_next (abs_year era local)) =
  increment_under_offset local (bin_mul (BinOf era_year_count) era)

theorem year_era_carry
      (era : BinNat)
    : Equal BinNat (abs_year (bin_next era) BinZero) (abs_year era (BinOf era_year_count)) =
  let
    cycle : BinNat = BinOf era_year_count;
    l : BinNat = abs_year (bin_next era) BinZero;
    r : BinNat = abs_year era cycle;
    w : Nat = nat_of_bin cycle;
    e : Nat = nat_of_bin era;
    start : BinNat = bin_mul cycle era;
    end : BinNat = bin_mul cycle (bin_next era);
    point : Nat = add (mul w e) w;
    val_end : Equal Nat (nat_of_bin end) point =
      trans
        Nat
        (nat_of_bin end)
        (mul w (nat_of_bin (bin_next era)))
        point
        ((proof value for bin_mul) cycle (bin_next era))
        (mul_same_left w (nat_of_bin (bin_next era)) (Suc e) (bin_next_value era));
    val_start : Equal Nat (nat_of_bin start) (mul w e) = (proof value for bin_mul) cycle era
  in
    bin_from_value
      l
      r
      (trans
        Nat
        (nat_of_bin l)
        (nat_of_bin end)
        (nat_of_bin r)
        ((proof value for bin_add) end BinZero)
        (trans
          Nat
          (nat_of_bin end)
          point
          (nat_of_bin r)
          val_end
          (trans
            Nat
            point
            (add (nat_of_bin start) w)
            (nat_of_bin r)
            (add_same_right
              (mul w e)
              (nat_of_bin start)
              w
              (sym Nat (nat_of_bin start) (mul w e) val_start))
            (sym
              Nat
              (nat_of_bin r)
              (add (nat_of_bin start) w)
              ((proof value for bin_add) start cycle)))))

fn first_of_month (year : BinNat) (month : Nat) : CivilFields = CivilYmd year month (Suc Zero)

fn slot_month (p : (q : BinNat) × BinNat) : Nat = Suc (nat_of_bin (rem p))

fn slot_date (era : BinNat) (i : BinNat) (d : Nat) : CivilFields =
  fields_from_parts era (bin_divmod i months_in_year) d

theorem slot_certifies
      (i : BinNat)
      (q : BinNat)
      (r : BinNat)
      (d : Nat)
      (era : BinNat)
      (correct : division i months_in_year (day_parts q r))
    : Equal CivilFields (slot_date era i d) (CivilYmd (abs_year era q) (Suc (nat_of_bin r)) d) =
  let
    parts : (q : BinNat) × BinNat = bin_divmod i months_in_year;
    has : (year : Equal BinNat (quo parts) q) × Equal BinNat (rem parts) r =
      division_certifies i months_in_year q r correct;
    actual_y : BinNat = quo parts;
    actual_r : BinNat = rem parts;
    built : CivilFields = CivilYmd (abs_year era q) (Suc (nat_of_bin actual_r)) d
  in
    trans
      CivilFields
      (slot_date era i d)
      built
      (CivilYmd (abs_year era q) (Suc (nat_of_bin r)) d)
      (cong
        BinNat
        CivilFields
        actual_y
        q
        (λy. CivilYmd (abs_year era y) (Suc (nat_of_bin actual_r)) d)
        has.1)
      (cong
        BinNat
        CivilFields
        actual_r
        r
        (λm. CivilYmd (abs_year era q) (Suc (nat_of_bin m)) d)
        has.2)

theorem slot_next_matches
      (era : BinNat) (i : BinNat)
    : Equal CivilFields
        (slot_date era (bin_next i) (Suc Zero))
        (month_roll
          (abs_year era (quo (bin_divmod i months_in_year)))
          (slot_month (bin_divmod i months_in_year))) =
  let
    parts : (q : BinNat) × BinNat = bin_divmod i months_in_year;
    valid : division i months_in_year parts =
      (proof division_view for bin_divmod) i months_in_year
  in
    slot_next_at era i parts (lt_nat (slot_month parts) civil_month_count) valid Refl

theorem slot_next_at
      (era : BinNat) (i : BinNat) (p : (q : BinNat) × BinNat) (choice : Bool)
    : division i months_in_year p
      → Equal Bool (lt_nat (slot_month p) civil_month_count) choice
      → Equal CivilFields
        (slot_date era (bin_next i) (Suc Zero))
        (month_roll (abs_year era (quo p)) (slot_month p)) =
  match choice {
    True ↦ λfacts stays. slot_next_inside era i p facts stays;
    False ↦ λfacts rolls. slot_next_on_year era i p facts rolls
  }

theorem slot_next_inside
      (era : BinNat)
      (i : BinNat)
      (p : (q : BinNat) × BinNat)
      (facts : division i months_in_year p)
      (fits : IsTrue (lt_nat (slot_month p) civil_month_count))
    : Equal CivilFields
        (slot_date era (bin_next i) (Suc Zero))
        (month_roll (abs_year era (quo p)) (slot_month p)) =
  let
    year : BinNat = abs_year era (quo p);
    r : BinNat = rem p;
    m : Nat = slot_month p;
    a : CivilFields = CivilYmd year (Suc (nat_of_bin (bin_next r))) (Suc Zero);
    b : CivilFields = first_of_month year (Suc m);
    mj : Bool = lt_nat m civil_month_count
  in
    trans
      CivilFields
      (slot_date era (bin_next i) (Suc Zero))
      a
      (month_roll year m)
      (slot_certifies
        (bin_next i)
        (quo p)
        (bin_next r)
        (Suc Zero)
        era
        (stay_spec i months_in_year p facts fits))
      (trans
        CivilFields
        a
        b
        (month_roll year m)
        (cong
          Nat
          CivilFields
          (nat_of_bin (bin_next r))
          (Suc (nat_of_bin r))
          (λv. first_of_month year (Suc v))
          (bin_next_value r))
        (cong Bool CivilFields True mj (month_roll_branch year m) (sym Bool mj True fits)))

theorem slot_next_on_year
      (era : BinNat)
      (i : BinNat)
      (p : (q : BinNat) × BinNat)
      (facts : division i months_in_year p)
      (rolls : Equal Bool (lt_nat (slot_month p) civil_month_count) False)
    : Equal CivilFields
        (slot_date era (bin_next i) (Suc Zero))
        (month_roll (abs_year era (quo p)) (slot_month p)) =
  let
    y : BinNat = quo p;
    year : BinNat = abs_year era y;
    m : Nat = slot_month p;
    a : CivilFields = first_of_month (abs_year era (bin_next y)) (Suc Zero);
    b : CivilFields = first_of_month (bin_next year) (Suc Zero)
  in
    trans
      CivilFields
      (slot_date era (bin_next i) (Suc Zero))
      a
      (month_roll year m)
      (slot_certifies
        (bin_next i)
        (bin_next y)
        BinZero
        (Suc Zero)
        era
        (carry_spec i months_in_year p facts rolls Proved))
      (trans
        CivilFields
        a
        b
        (month_roll year m)
        (cong
          BinNat
          CivilFields
          (abs_year era (bin_next y))
          (bin_next year)
          (λv. first_of_month v (Suc Zero))
          (year_in_era_step era y))
        (cong
          Bool
          CivilFields
          False
          (lt_nat m civil_month_count)
          (month_roll_branch year m)
          (sym Bool (lt_nat m civil_month_count) False rolls)))

theorem before_first_division
      (d : BinPos) (n : BinNat)
    : IsTrue (lt_nat (nat_of_bin n) (nat_of_bin (BinOf d)))
      → division n d (day_parts BinZero n) =
  λsmall.
    (sym Nat (add Zero (nat_of_bin n)) (nat_of_bin n) ((proof zero_l for add) (nat_of_bin n)),
      small)

theorem small_residue
      (d : BinPos) (n : BinNat) (small : IsTrue (lt_nat (nat_of_bin n) (nat_of_bin (BinOf d))))
    : Equal BinNat (rem (bin_divmod n d)) n =
  let both : (q : Equal BinNat (quo (bin_divmod n d)) BinZero)
    × Equal BinNat (rem (bin_divmod n d)) n =
    division_certifies n d BinZero n (before_first_division d n small)
  in
    both.2

theorem small_nonzero_not_divisible
      (d : BinPos)
      (n : BinPos)
      (small : IsTrue (lt_nat (nat_of_bin (BinOf n)) (nat_of_bin (BinOf d))))
    : Equal Bool (divides_year d (BinOf n)) False =
  cong
    BinNat
    Bool
    (rem (bin_divmod (BinOf n) d))
    (BinOf n)
    binary_zero
    (small_residue d (BinOf n) small)

theorem shifted_leap_from_divisibility
      (n : BinNat)
      (four : Bool)
      (century : Bool)
      (cycle : Bool)
      (a : Equal Bool (divides_year four_years_count n) four)
      (b : Equal Bool (divides_year century_year_count n) century)
      (c : Equal Bool (divides_year era_year_count n) cycle)
    : Equal Bool (civil_leap n) (leap_from_divisibility four century cycle) =
  leap_transport
    (divides_year four_years_count n)
    (divides_year century_year_count n)
    (divides_year era_year_count n)
    four
    century
    cycle
    a
    b
    c

theorem from_mod_four_nonzero
      (n : BinNat) (not_four : Equal Bool (divides_year four_years_count n) False)
    : Equal Bool (civil_leap n) False =
  shifted_leap_from_divisibility
    n
    False
    (divides_year century_year_count n)
    (divides_year era_year_count n)
    not_four
    Refl
    Refl

theorem from_regular_fourth
      (n : BinNat)
      (by_four : Equal Bool (divides_year four_years_count n) True)
      (not_century : Equal Bool (divides_year century_year_count n) False)
    : Equal Bool (civil_leap n) True =
  shifted_leap_from_divisibility
    n
    True
    False
    (divides_year era_year_count n)
    by_four
    not_century
    Refl

fn all_positive (ws : List Nat) : Omega =
  match ws {
    Nil ↦ Equal Nat Zero Zero;
    Cons w rest ↦ (head : IsTrue (lt_nat Zero w)) × all_positive rest
  }

theorem first_nonempty
      (w : Nat) (ws : List Nat)
    : IsTrue (lt_nat Zero w) → Equal Position (first_span (Cons Nat w ws)) (At Zero Zero) =
  match w {
    Zero ↦ λno. absurd no;
    Suc x ↦ λyes. Refl
  }

fn exit_month (i : Nat) (has_next : Bool) : Position =
  match has_next {
    True ↦ At (Suc i) Zero;
    False ↦ Past Zero
  }

fn expected_span_next (i : Nat) (j : Nat) (fits : Bool) (has_next : Bool) : Position =
  match fits {
    True ↦ At i (Suc j);
    False ↦ exit_month i has_next
  }

theorem span_head_change
      (ws : List Nat) (j : Nat) (fits : Bool)
    : all_positive ws
      → Equal Position
        (within_successor ws (Suc j) fits)
        (expected_span_next Zero j fits (lt_nat Zero (length Nat ws))) =
  match fits {
    True ↦ λpositive. Refl;
    False ↦ span_head_roll ws
  }

theorem span_head_roll
      (ws : List Nat)
    : all_positive ws
      → Equal Position
        (following_span (first_span ws))
        (exit_month Zero (lt_nat Zero (length Nat ws))) =
  match ws {
    Nil ↦ empty_span_roll;
    Cons w rest ↦
      λpositive.
        cong
          Position
          Position
          (first_span (Cons Nat w rest))
          (At Zero Zero)
          following_span
          (first_nonempty w rest positive.1)
  }

theorem empty_span_roll
      (positive : all_positive (Nil Nat))
    : Equal Position
        (following_span (first_span (Nil Nat)))
        (exit_month Zero (lt_nat Zero (length Nat (Nil Nat)))) =
  Proved

theorem span_next_lift
      (i : Nat) (j : Nat) (fits : Bool) (has_next : Bool)
    : Equal Position
        (following_span (expected_span_next i j fits has_next))
        (expected_span_next (Suc i) j fits has_next) =
  match fits {
    True ↦ Refl;
    False ↦
      match has_next {
        True ↦ Refl;
        False ↦ Proved
      }
  }

theorem span_next_from_width
      (ws : List Nat) (i : Nat) (j : Nat)
    : all_positive ws
      → IsTrue (lt_nat j (width_at ws i))
      → Equal Position
        (span_successor ws i j)
        (expected_span_next
          i
          j
          (lt_nat (Suc j) (width_at ws i))
          (lt_nat (Suc i) (length Nat ws))) =
  match ws {
    Nil ↦ λpositive. no_zero_width i j;
    Cons w rest ↦ span_next_from_head w rest i j
  }

theorem no_zero_width
      (i : Nat) (j : Nat)
    : IsTrue (lt_nat j Zero)
      → Equal Position
        (Past (Suc j))
        (expected_span_next i j (lt_nat (Suc j) Zero) (lt_nat (Suc i) Zero)) =
  match j {
    Zero ↦ λno. absurd no;
    Suc j0 ↦ λno. absurd no
  }

theorem span_next_from_head
      (w : Nat) (rest : List Nat) (i : Nat) (j : Nat)
    : all_positive (Cons Nat w rest)
      → IsTrue (lt_nat j (width_at (Cons Nat w rest) i))
      → Equal Position
        (span_successor (Cons Nat w rest) i j)
        (expected_span_next
          i
          j
          (lt_nat (Suc j) (width_at (Cons Nat w rest) i))
          (lt_nat (Suc i) (length Nat (Cons Nat w rest)))) =
  match i {
    Zero ↦ λpositive was_in. span_head_change rest j (lt_nat (Suc j) w) positive.2;
    Suc t ↦
      λpositive was_in.
        let
          fits : Bool = lt_nat (Suc j) (width_at rest t);
          has : Bool = lt_nat (Suc t) (length Nat rest);
          raw : Position = span_successor rest t j;
          simple : Position = expected_span_next t j fits has
        in
          trans
            Position
            (following_span raw)
            (following_span simple)
            (expected_span_next (Suc t) j fits has)
            (cong
              Position
              Position
              raw
              simple
              following_span
              (span_next_from_width rest t j positive.2 was_in))
            (span_next_lift t j fits has)
  }

theorem span_index_in_bounds
      (ws : List Nat) (i : Nat) (j : Nat)
    : IsTrue (lt_nat j (width_at ws i)) → IsTrue (lt_nat i (length Nat ws)) =
  match ws {
    Nil ↦ λwas_in. absurd ((proof zero_right_absurd for lt_nat) j was_in);
    Cons w rest ↦
      match i {
        Zero ↦ λwas_in. Proved;
        Suc t ↦ λwas_in. span_index_in_bounds rest t j was_in
      }
  }

const january : Nat = Suc Zero

fn field_step_branch (y : BinNat) (m : Nat) (d : Nat) (fits : Bool) : CivilFields =
  match fits {
    True ↦ CivilYmd y m (Suc d);
    False ↦ month_roll y m
  }

fn rule_width (era : BinNat) (i : Nat) : Nat =
  let p : (q : BinNat) × BinNat =
    bin_divmod (bin_of_nat i) months_in_year
  in
    month_days (civil_leap (abs_year era (quo p))) (slot_month p)

fn slots_fields (era : BinNat) (i : Nat) (j : Nat) : CivilFields =
  slot_date era (bin_of_nat i) (Suc j)

theorem nat_bin_increment
      (i : Nat)
    : Equal BinNat (bin_of_nat (Suc i)) (bin_next (bin_of_nat i)) =
  let
    base : BinNat = bin_of_nat i;
    l : BinNat = bin_of_nat (Suc i);
    r : BinNat = bin_next base
  in
    bin_from_value
      l
      r
      (trans
        Nat
        (nat_of_bin l)
        (Suc i)
        (nat_of_bin r)
        ((proof value for bin_of_nat) (Suc i))
        (sym
          Nat
          (nat_of_bin r)
          (Suc i)
          (trans
            Nat
            (nat_of_bin r)
            (Suc (nat_of_bin base))
            (Suc i)
            (bin_next_value base)
            (cong Nat Nat (nat_of_bin base) i Suc ((proof value for bin_of_nat) i)))))

theorem next_slot_roll
      (era : BinNat) (i : Nat)
    : Equal CivilFields
        (slot_date era (bin_of_nat (Suc i)) january)
        (month_roll
          (abs_year era (quo (bin_divmod (bin_of_nat i) months_in_year)))
          (slot_month (bin_divmod (bin_of_nat i) months_in_year))) =
  let
    l : BinNat = bin_of_nat (Suc i);
    base : BinNat = bin_of_nat i;
    r : BinNat = bin_next base;
    parts : (q : BinNat) × BinNat = bin_divmod base months_in_year
  in
    trans
      CivilFields
      (slot_date era l january)
      (slot_date era r january)
      (month_roll (abs_year era (quo parts)) (slot_month parts))
      (cong BinNat CivilFields l r (λn. slot_date era n january) (nat_bin_increment i))
      (slot_next_matches era base)

theorem slot_january_value
      (era : BinNat)
    : Equal CivilFields
        (slot_date era BinZero january)
        (first_of_month (abs_year era BinZero) january) =
  Refl

theorem slot_overflow_value
      (era : BinNat)
    : Equal CivilFields
        (slot_date era (bin_mul (BinOf months_in_year) (BinOf era_year_count)) january)
        (first_of_month (abs_year era (BinOf era_year_count)) january) =
  slot_certifies
    (bin_mul (BinOf months_in_year) (BinOf era_year_count))
    (BinOf era_year_count)
    BinZero
    january
    era
    ((proof value for bin_mul) (BinOf months_in_year) (BinOf era_year_count), Proved)

theorem bin_recovers_slot
      (i : Nat) (boundary : BinNat) (at_end : Equal Nat (Suc i) (nat_of_bin boundary))
    : Equal BinNat (bin_of_nat (Suc i)) boundary =
  let
    x : BinNat = bin_of_nat (Suc i);
    y : BinNat = bin_of_nat (nat_of_bin boundary)
  in
    trans
      BinNat
      x
      y
      boundary
      (cong Nat BinNat (Suc i) (nat_of_bin boundary) bin_of_nat at_end)
      ((proof value for nat_of_bin) boundary)

theorem slot_substitute
      (era : BinNat)
      (i : Nat)
      (boundary : BinNat)
      (at_end : Equal Nat (Suc i) (nat_of_bin boundary))
    : Equal CivilFields
        (slot_date era boundary january)
        (slot_date era (bin_of_nat (Suc i)) january) =
  cong
    BinNat
    CivilFields
    boundary
    (bin_of_nat (Suc i))
    (λn. slot_date era n january)
    (sym BinNat (bin_of_nat (Suc i)) boundary (bin_recovers_slot i boundary at_end))

theorem start_of_next_era
      (era : BinNat)
      (boundary : BinNat)
      (projected : Equal
        CivilFields
        (slot_date era boundary january)
        (first_of_month (abs_year era (BinOf era_year_count)) january))
    : Equal CivilFields
        (slot_date (bin_next era) BinZero january)
        (slot_date era boundary january) =
  let
    future : BinNat = abs_year (bin_next era) BinZero;
    juncture : BinNat = abs_year era (BinOf era_year_count);
    lhs : CivilFields = slot_date (bin_next era) BinZero january;
    rhs : CivilFields = slot_date era boundary january;
    a : CivilFields = first_of_month future january;
    b : CivilFields = first_of_month juncture january
  in
    trans
      CivilFields
      lhs
      a
      rhs
      (slot_january_value (bin_next era))
      (trans
        CivilFields
        a
        b
        rhs
        (cong
          BinNat
          CivilFields
          future
          juncture
          (λy. first_of_month y january)
          (year_era_carry era))
        (sym CivilFields rhs b projected))

fn projected_at (era : BinNat) (pos : Position) : CivilFields = civil_fields (EraDay era pos)

theorem rule_fit_agrees
      (w : Nat) (rule : Nat) (j : Nat) (width : Equal Nat w rule)
    : Equal Bool (lt_nat (Suc j) w) (leq_nat (Suc (Suc j)) rule) =
  trans
    Bool
    (lt_nat (Suc j) w)
    (lt_nat (Suc j) rule)
    (leq_nat (Suc (Suc j)) rule)
    (cong Nat Bool w rule (lt_nat (Suc j)) width)
    ((proof leq_suc for lt_nat) (Suc j) rule)

theorem projection_step_choice
      (ws : List Nat)
      (era : BinNat)
      (i : Nat)
      (j : Nat)
      (has_next : Bool)
      (fits : Bool)
      (boundary : BinNat)
      (first : Equal Position (first_span ws) (At Zero Zero))
      (known_end : Equal Nat (length Nat ws) (nat_of_bin boundary))
      (next_era : Equal
        CivilFields
        (slot_date (bin_next era) BinZero january)
        (slot_date era boundary january))
    : IsTrue (lt_nat i (length Nat ws))
      → Equal Bool (lt_nat (Suc i) (length Nat ws)) has_next
      → Equal CivilFields
        (project_carry ws era (expected_span_next i j fits has_next))
        (field_step_branch
          (abs_year era (quo (slot_parts i)))
          (slot_month (slot_parts i))
          (Suc j)
          fits) =
  match fits {
    True ↦ λvalid same. Refl;
    False ↦ projection_roll_choice ws era i has_next boundary first known_end next_era
  }

fn slot_parts (i : Nat) : (q : BinNat) × BinNat = bin_divmod (bin_of_nat i) months_in_year

fn project_carry (ws : List Nat) (era : BinNat) (pos : Position) : CivilFields =
  civil_fields (carry_date ws era pos)

theorem projection_roll_choice
      (ws : List Nat)
      (era : BinNat)
      (i : Nat)
      (has_next : Bool)
      (boundary : BinNat)
      (first : Equal Position (first_span ws) (At Zero Zero))
      (known_end : Equal Nat (length Nat ws) (nat_of_bin boundary))
      (next_era : Equal
        CivilFields
        (slot_date (bin_next era) BinZero january)
        (slot_date era boundary january))
    : IsTrue (lt_nat i (length Nat ws))
      → Equal Bool (lt_nat (Suc i) (length Nat ws)) has_next
      → Equal CivilFields
        (project_carry ws era (exit_month i has_next))
        (month_roll (abs_year era (quo (slot_parts i))) (slot_month (slot_parts i))) =
  match has_next {
    True ↦ λvalid same. next_slot_roll era i;
    False ↦
      λvalid ended. projection_roll_era ws era i boundary first known_end next_era valid ended
  }

theorem projection_roll_era
      (ws : List Nat)
      (era : BinNat)
      (i : Nat)
      (boundary : BinNat)
      (first : Equal Position (first_span ws) (At Zero Zero))
      (known_end : Equal Nat (length Nat ws) (nat_of_bin boundary))
      (next_era : Equal
        CivilFields
        (slot_date (bin_next era) BinZero january)
        (slot_date era boundary january))
      (valid : IsTrue (lt_nat i (length Nat ws)))
      (ended : Equal Bool (lt_nat (Suc i) (length Nat ws)) False)
    : Equal CivilFields
        (project_carry ws era (Past Zero))
        (month_roll (abs_year era (quo (slot_parts i))) (slot_month (slot_parts i))) =
  let
    end_at : Equal Nat (Suc i) (nat_of_bin boundary) =
      trans
        Nat
        (Suc i)
        (length Nat ws)
        (nat_of_bin boundary)
        (right_at_width i (length Nat ws) valid ended)
        known_end;
    begin : CivilFields = slot_date (bin_next era) BinZero january;
    moved : CivilFields = slot_date era (bin_of_nat (Suc i)) january;
    expected : CivilFields =
      month_roll (abs_year era (quo (slot_parts i))) (slot_month (slot_parts i))
  in
    trans
      CivilFields
      (project_carry ws era (Past Zero))
      begin
      expected
      (cong
        Position
        CivilFields
        (first_span ws)
        (At Zero Zero)
        (projected_at (bin_next era))
        first)
      (trans
        CivilFields
        begin
        moved
        expected
        (trans
          CivilFields
          begin
          (slot_date era boundary january)
          moved
          next_era
          (slot_substitute era i boundary end_at))
        (next_slot_roll era i))

theorem fields_span_step
      (ws : List Nat)
      (era : BinNat)
      (i : Nat)
      (j : Nat)
      (boundary : BinNat)
      (positive : all_positive ws)
      (first : Equal Position (first_span ws) (At Zero Zero))
      (known_end : Equal Nat (length Nat ws) (nat_of_bin boundary))
      (next_era : Equal
        CivilFields
        (slot_date (bin_next era) BinZero january)
        (slot_date era boundary january))
      (valid : IsTrue (lt_nat j (width_at ws i)))
      (agrees : Equal Nat (width_at ws i) (rule_width era i))
    : Equal CivilFields
        (civil_fields (successor_date ws (EraDay era (At i j))))
        (civil_fields_next (slots_fields era i j)) =
  let
    raw : Position = span_successor ws i j;
    fits : Bool = lt_nat (Suc j) (width_at ws i);
    has : Bool = lt_nat (Suc i) (length Nat ws);
    simple : Position = expected_span_next i j fits has;
    year : BinNat = abs_year era (quo (slot_parts i));
    month : Nat = slot_month (slot_parts i);
    d : Nat = Suc j;
    mid : CivilFields = field_step_branch year month d fits;
    good : Bool = leq_nat (Suc d) (rule_width era i)
  in
    trans
      CivilFields
      (project_carry ws era raw)
      mid
      (field_step_branch year month d good)
      (trans
        CivilFields
        (project_carry ws era raw)
        (project_carry ws era simple)
        mid
        (cong
          Position
          CivilFields
          raw
          simple
          (project_carry ws era)
          (span_next_from_width ws i j positive valid))
        (projection_step_choice
          ws
          era
          i
          j
          has
          fits
          boundary
          first
          known_end
          next_era
          (span_index_in_bounds ws i j valid)
          (same_bool has)))
      (cong
        Bool
        CivilFields
        fits
        good
        (field_step_branch year month d)
        (rule_fit_agrees (width_at ws i) (rule_width era i) j agrees))

theorem fields_position_step
      (ws : List Nat)
      (era : BinNat)
      (p : Position)
      (boundary : BinNat)
      (positive : all_positive ws)
      (first : Equal Position (first_span ws) (At Zero Zero))
      (known_end : Equal Nat (length Nat ws) (nat_of_bin boundary))
      (next_era : Equal
        CivilFields
        (slot_date (bin_next era) BinZero january)
        (slot_date era boundary january))
      (agree : (i : Nat)
        → IsTrue
        (lt_nat i (length Nat ws))
        → Equal
        Nat
        (width_at ws i)
        (rule_width era i))
    : IsTrue (valid_position ws p)
      → Equal CivilFields
        (civil_fields (successor_date ws (EraDay era p)))
        (civil_fields_next (civil_fields (EraDay era p))) =
  match p {
    At i j ↦
      λvalid.
        fields_span_step
          ws
          era
          i
          j
          boundary
          positive
          first
          known_end
          next_era
          valid
          (agree i (span_index_in_bounds ws i j valid));
    Past r ↦ λimpossible. absurd impossible
  }

theorem same_bool (b : Bool) : Equal Bool b b = Refl

theorem every_width_positive (shape : CalendarLayout) : all_positive (list_widths shape) =
  match shape {
    MonthDays days ↦ positive_month days;
    CalendarJoin a b ↦
      positive_append
        (list_widths a)
        (list_widths b)
        (every_width_positive a)
        (every_width_positive b);
    CalendarRepeat n block ↦ positive_repeat n (list_widths block) (every_width_positive block)
  }

theorem pos_has_value (p : BinPos) : IsTrue (lt_nat Zero (nat_of_bin (BinOf p))) =
  let zero_div : division BinZero p (bin_divmod BinZero p) =
    (proof division_view for bin_divmod) BinZero p
  in
    zero_div.2

theorem positive_month (p : BinPos) : all_positive (list_widths (MonthDays p)) =
  (pos_has_value p, Proved)

theorem positive_append
      (a : List Nat) (b : List Nat)
    : all_positive a → all_positive b → all_positive (list_append Nat a b) =
  match a {
    Nil ↦ λx y. y;
    Cons w rest ↦ λx y. (x.1, positive_append rest b x.2 y)
  }

theorem positive_repeat
      (n : Nat) (ws : List Nat)
    : all_positive ws → all_positive (repeat_widths n ws) =
  match n {
    Zero ↦ λpositive. Proved;
    Suc k ↦
      λpositive.
        positive_append ws (repeat_widths k ws) positive (positive_repeat k ws positive)
  }

fn layout_slots (shape : CalendarLayout) : BinNat =
  match shape {
    MonthDays days ↦ one_bin;
    CalendarJoin a b ↦ bin_add (layout_slots a) (layout_slots b);
    CalendarRepeat n block ↦ bin_mul (layout_slots block) (bin_of_nat n)
  }

theorem length_of_append
      (a : List Nat) (b : List Nat)
    : Equal Nat (length Nat (list_append Nat a b)) (add (length Nat b) (length Nat a)) =
  trans
    Nat
    (length Nat (list_append Nat a b))
    (add (length Nat a) (length Nat b))
    (add (length Nat b) (length Nat a))
    ((proof length for list_append) Nat a b)
    ((proof comm for add) (length Nat a) (length Nat b))

theorem length_of_repeat
      (n : Nat) (ws : List Nat)
    : Equal Nat (length Nat (repeat_widths n ws)) (mul (length Nat ws) n) =
  match n {
    Zero ↦ Proved;
    Suc k ↦
      let
        rest : List Nat = repeat_widths k ws;
        a : Nat = length Nat rest;
        b : Nat = length Nat ws;
        prior : Nat = mul b k
      in
        trans
          Nat
          (length Nat (list_append Nat ws rest))
          (add a b)
          (add prior b)
          (length_of_append ws rest)
          (add_same_right a prior b (length_of_repeat k ws))
  }

theorem layout_slot_value
      (shape : CalendarLayout)
    : Equal Nat (nat_of_bin (layout_slots shape)) (length Nat (list_widths shape)) =
  match shape {
    MonthDays p ↦ Proved;
    CalendarJoin a b ↦ count_join a b (layout_slot_value a) (layout_slot_value b);
    CalendarRepeat n row ↦ count_repeat n row (layout_slot_value row)
  }

theorem count_join
      (a : CalendarLayout)
      (b : CalendarLayout)
      (ha : Equal Nat (nat_of_bin (layout_slots a)) (length Nat (list_widths a)))
      (hb : Equal Nat (nat_of_bin (layout_slots b)) (length Nat (list_widths b)))
    : Equal Nat
        (nat_of_bin (bin_add (layout_slots a) (layout_slots b)))
        (length Nat (list_append Nat (list_widths a) (list_widths b))) =
  let
    x : BinNat = layout_slots a;
    y : BinNat = layout_slots b;
    n : Nat = length Nat (list_widths a);
    m : Nat = length Nat (list_widths b);
    s : Nat = length Nat (list_append Nat (list_widths a) (list_widths b));
    na : Nat = nat_of_bin x;
    nb : Nat = nat_of_bin y
  in
    trans
      Nat
      (nat_of_bin (bin_add x y))
      (add na nb)
      s
      ((proof value for bin_add) x y)
      (trans
        Nat
        (add na nb)
        (add n nb)
        s
        (add_same_right na n nb ha)
        (trans
          Nat
          (add n nb)
          (add n m)
          s
          (cong Nat Nat nb m (add n) hb)
          (sym
            Nat
            s
            (add n m)
            ((proof length for list_append) Nat (list_widths a) (list_widths b)))))

theorem count_repeat
      (n : Nat)
      (row : CalendarLayout)
      (h : Equal Nat (nat_of_bin (layout_slots row)) (length Nat (list_widths row)))
    : Equal Nat
        (nat_of_bin (bin_mul (layout_slots row) (bin_of_nat n)))
        (length Nat (repeat_widths n (list_widths row))) =
  let
    r : BinNat = layout_slots row;
    k : BinNat = bin_of_nat n;
    a : Nat = nat_of_bin r;
    b : Nat = nat_of_bin k;
    ws : List Nat = list_widths row;
    w : Nat = length Nat ws;
    s : Nat = length Nat (repeat_widths n ws)
  in
    trans
      Nat
      (nat_of_bin (bin_mul r k))
      (mul a b)
      s
      ((proof value for bin_mul) r k)
      (trans
        Nat
        (mul a b)
        (mul a n)
        s
        (mul_same_left a b n ((proof value for bin_of_nat) n))
        (trans
          Nat
          (mul a n)
          (mul w n)
          s
          (cong Nat Nat a w (λv. mul v n) h)
          (sym Nat s (mul w n) (length_of_repeat n ws))))

theorem width_in_left
      (ws : List Nat) (rest : List Nat) (i : Nat)
    : IsTrue (lt_nat i (length Nat ws))
      → Equal Nat (width_at (list_append Nat ws rest) i) (width_at ws i) =
  match ws {
    Nil ↦ λbad. absurd ((proof zero_right_absurd for lt_nat) i bad);
    Cons w more ↦ width_in_left_head w more rest i
  }

theorem width_in_left_head
      (w : Nat) (ws : List Nat) (rest : List Nat) (i : Nat)
    : IsTrue (lt_nat i (length Nat (Cons Nat w ws)))
      → Equal Nat
        (width_at (list_append Nat (Cons Nat w ws) rest) i)
        (width_at (Cons Nat w ws) i) =
  match i {
    Zero ↦ λinside. Refl;
    Suc j ↦ width_in_left ws rest j
  }

theorem width_after_left
      (ws : List Nat) (rest : List Nat) (i : Nat)
    : Equal Nat (width_at (list_append Nat ws rest) (add i (length Nat ws))) (width_at rest i) =
  match ws {
    Nil ↦ Refl;
    Cons w more ↦ width_after_left more rest i
  }

fn slots (shape : CalendarLayout) : Nat = length Nat (list_widths shape)

fn follows (f : Nat → Nat) (start : Nat) (shape : CalendarLayout) : Omega =
  match shape {
    MonthDays d ↦ Equal Nat (nat_of_bin (BinOf d)) (f start);
    CalendarJoin a b ↦ (left : follows f start a) × follows f (add start (slots a)) b;
    CalendarRepeat n block ↦
      (k : Nat) → IsTrue (lt_nat k n) → follows f (add start (mul (slots block) k)) block
  }

theorem follow_rebase
      (f : Nat → Nat)
      (shape : CalendarLayout)
      (x : Nat)
      (y : Nat)
      (same : Equal Nat x y)
      (before : follows f x shape)
    : follows f y shape =
  J (λs _. follows f s shape) before same

theorem width_rule_sound
      (f : Nat → Nat) (shape : CalendarLayout) (start : Nat) (i : Nat)
    : follows f start shape
      → IsTrue (lt_nat i (slots shape))
      → Equal Nat (width_at (list_widths shape) i) (f (add start i)) =
  match shape {
    MonthDays d ↦ single_width_sound f d start i;
    CalendarJoin a b ↦
      λknown small.
        sound_append
          f
          (list_widths a)
          (list_widths b)
          start
          i
          (cut (slots a) i)
          (cut_value (slots a) i)
          small
          (λk. width_rule_sound f a start k known.1)
          (λk. width_rule_sound f b (add start (slots a)) k known.2);
    CalendarRepeat n block ↦
      λknown small.
        sound_repeat
          f
          (list_widths block)
          n
          start
          i
          small
          (λk at. λj. width_rule_sound f block (add start (mul (slots block) k)) j (known k at))
  }

theorem single_width_sound
      (f : Nat → Nat) (d : BinPos) (start : Nat) (i : Nat)
    : follows f start (MonthDays d)
      → IsTrue (lt_nat i (Suc Zero))
      → Equal Nat (width_at (list_widths (MonthDays d)) i) (f (add start i)) =
  match i {
    Zero ↦ λknown small. known;
    Suc k ↦ λknown bad. absurd ((proof zero_right_absurd for lt_nat) k bad)
  }

theorem right_offset
      (start : Nat) (r : Nat) (left : Nat)
    : Equal Nat (add (add start left) r) (add start (add r left)) =
  trans
    Nat
    (add (add start left) r)
    (add start (add left r))
    (add start (add r left))
    (sym
      Nat
      (add start (add left r))
      (add (add start left) r)
      ((proof assoc for add) start left r))
    (cong Nat Nat (add left r) (add r left) (add start) ((proof comm for add) left r))

theorem less_in_right
      (r : Nat) (l : Nat) (t : Nat) (small : IsTrue (lt_nat (add r l) (add t l)))
    : IsTrue (lt_nat r t) =
  trans
    Bool
    (lt_nat r t)
    (lt_nat (add r l) (add t l))
    True
    (sym Bool (lt_nat (add r l) (add t l)) (lt_nat r t) ((proof add_cancel_r for lt_nat) r t l))
    small

theorem sound_append
      (f : Nat → Nat) (ws : List Nat) (rest : List Nat) (start : Nat) (i : Nat) (where_at : Cut)
    : cut_meaning (length Nat ws) i where_at
      → IsTrue (lt_nat i (length Nat (list_append Nat ws rest)))
      → ((x : Nat)
          → IsTrue
          (lt_nat x (length Nat ws))
          → Equal
          Nat
          (width_at ws x)
          (f (add start x)))
      → ((x : Nat)
          → IsTrue
          (lt_nat x (length Nat rest))
          → Equal
          Nat
          (width_at rest x)
          (f (add (add start (length Nat ws)) x)))
      → Equal Nat (width_at (list_append Nat ws rest) i) (f (add start i)) =
  match where_at {
    Here j ↦
      λinfo small left right.
        lookup_transports
          f
          (list_append Nat ws rest)
          start
          i
          j
          info.2
          (trans
            Nat
            (width_at (list_append Nat ws rest) j)
            (width_at ws j)
            (f (add start j))
            (width_in_left ws rest j info.1)
            (left j info.1));
    After j ↦
      λoffset small left right. sound_appended_right f ws rest start i j offset small right
  }

theorem lookup_transports
      (f : Nat → Nat)
      (ws : List Nat)
      (start : Nat)
      (i : Nat)
      (j : Nat)
      (index : Equal Nat i j)
      (proved : Equal Nat (width_at ws j) (f (add start j)))
    : Equal Nat (width_at ws i) (f (add start i)) =
  trans
    Nat
    (width_at ws i)
    (width_at ws j)
    (f (add start i))
    (cong Nat Nat i j (width_at ws) index)
    (trans
      Nat
      (width_at ws j)
      (f (add start j))
      (f (add start i))
      proved
      (cong Nat Nat j i (λk. f (add start k)) (sym Nat i j index)))

theorem sound_appended_right
      (f : Nat → Nat)
      (ws : List Nat)
      (rest : List Nat)
      (start : Nat)
      (i : Nat)
      (r : Nat)
      (offset : Equal Nat i (add r (length Nat ws)))
      (small : IsTrue (lt_nat i (length Nat (list_append Nat ws rest))))
      (right : (x : Nat)
        → IsTrue
        (lt_nat x (length Nat rest))
        → Equal
        Nat
        (width_at rest x)
        (f (add (add start (length Nat ws)) x)))
    : Equal Nat (width_at (list_append Nat ws rest) i) (f (add start i)) =
  let
    left : Nat = length Nat ws;
    t : Nat = length Nat rest;
    whole : List Nat = list_append Nat ws rest;
    k : Nat = add r left;
    size : Nat = length Nat whole;
    actual : IsTrue (lt_nat k (add t left)) =
      trans
        Bool
        (lt_nat k (add t left))
        (lt_nat k size)
        True
        (cong
          Nat
          Bool
          (add t left)
          size
          (lt_nat k)
          (sym Nat size (add t left) (length_of_append ws rest)))
        (trans
          Bool
          (lt_nat k size)
          (lt_nat i size)
          True
          (cong Nat Bool k i (λn. lt_nat n size) (sym Nat i k offset))
          small);
    at_right : Equal Nat (width_at rest r) (f (add (add start left) r)) =
      right r (less_in_right r left t actual)
  in
    lookup_transports
      f
      whole
      start
      i
      k
      offset
      (trans
        Nat
        (width_at whole k)
        (width_at rest r)
        (f (add start k))
        (width_after_left ws rest r)
        (trans
          Nat
          (width_at rest r)
          (f (add (add start left) r))
          (f (add start k))
          at_right
          (cong Nat Nat (add (add start left) r) (add start k) f (right_offset start r left))))

theorem sound_repeat
      (f : Nat → Nat) (ws : List Nat) (n : Nat) (start : Nat) (i : Nat)
    : IsTrue (lt_nat i (length Nat (repeat_widths n ws)))
      → ((k : Nat)
          → IsTrue
          (lt_nat k n)
          → (j : Nat)
          → IsTrue
          (lt_nat j (length Nat ws))
          → Equal
          Nat
          (width_at ws j)
          (f (add (add start (mul (length Nat ws) k)) j)))
      → Equal Nat (width_at (repeat_widths n ws) i) (f (add start i)) =
  match n {
    Zero ↦ λbad known. absurd ((proof zero_right_absurd for lt_nat) i bad);
    Suc m ↦ repeat_append_sound f ws m start i
  }

theorem repeat_append_sound
      (f : Nat → Nat)
      (ws : List Nat)
      (m : Nat)
      (start : Nat)
      (i : Nat)
      (small : IsTrue (lt_nat i (length Nat (repeat_widths (Suc m) ws))))
      (known : (k : Nat)
        → IsTrue
        (lt_nat k (Suc m))
        → (j : Nat)
        → IsTrue
        (lt_nat j (length Nat ws))
        → Equal
        Nat
        (width_at ws j)
        (f (add (add start (mul (length Nat ws) k)) j)))
    : Equal Nat (width_at (repeat_widths (Suc m) ws) i) (f (add start i)) =
  let w : Nat =
    length Nat ws
  in
    sound_append
      f
      ws
      (repeat_widths m ws)
      start
      i
      (cut w i)
      (cut_value w i)
      small
      (known Zero Proved)
      (λk small_k.
        sound_repeat
          f
          ws
          m
          (add start w)
          k
          small_k
          (λb good j width.
            trans
              Nat
              (width_at ws j)
              (f (add (add start (mul w (Suc b))) j))
              (f (add (add (add start w) (mul w b)) j))
              (known (Suc b) good j width)
              (cong
                Nat
                Nat
                (add (add start (mul w (Suc b))) j)
                (add (add (add start w) (mul w b)) j)
                f
                (sym
                  Nat
                  (add (add (add start w) (mul w b)) j)
                  (add (add start (mul w (Suc b))) j)
                  (add_same_right
                    (add (add start w) (mul w b))
                    (add start (mul w (Suc b)))
                    j
                    (right_offset start (mul w b) w))))))

const twelve : Nat = nat_of_bin (BinOf months_in_year)

fn month_index (year : BinNat) (month : BinNat) : Nat =
  add (mul twelve (nat_of_bin year)) (nat_of_bin month)

theorem month_index_decodes
      (era : BinNat)
      (year : BinNat)
      (month : BinNat)
      (small : IsTrue (lt_nat (nat_of_bin month) twelve))
    : Equal Nat
        (rule_width era (month_index year month))
        (month_days (civil_leap (abs_year era year)) (Suc (nat_of_bin month))) =
  let
    i : Nat = month_index year month;
    j : BinNat = bin_of_nat i;
    p : (q : BinNat) × BinNat = bin_divmod j months_in_year;
    facts : division j months_in_year (day_parts year month) =
      (((proof value for bin_of_nat) i), small);
    cert : (q : Equal BinNat (quo p) year) × Equal BinNat (rem p) month =
      division_certifies j months_in_year year month facts;
    y : BinNat = quo p;
    r : BinNat = rem p;
    w : Nat = Suc (nat_of_bin r);
    m : Nat = Suc (nat_of_bin month);
    a : Bool = civil_leap (abs_year era y);
    b : Bool = civil_leap (abs_year era year)
  in
    trans
      Nat
      (month_days a w)
      (month_days b w)
      (month_days b m)
      (cong BinNat Nat y year (λx. month_days (civil_leap (abs_year era x)) w) cert.1)
      (cong BinNat Nat r month (λx. month_days b (Suc (nat_of_bin x))) cert.2)

theorem month_matches
      (era : BinNat)
      (year : BinNat)
      (month : BinNat)
      (leap : Bool)
      (d : BinPos)
      (small : IsTrue (lt_nat (nat_of_bin month) twelve))
      (leaps : Equal Bool (civil_leap year) leap)
      (width : Equal Nat (nat_of_bin (BinOf d)) (month_days leap (Suc (nat_of_bin month))))
    : follows (rule_width era) (month_index year month) (MonthDays d) =
  let
    w : Nat = nat_of_bin (BinOf d);
    m : Nat = Suc (nat_of_bin month);
    a : Bool = civil_leap (abs_year era year);
    b : Bool = civil_leap year;
    x : Nat = rule_width era (month_index year month)
  in
    trans
      Nat
      w
      (month_days leap m)
      x
      width
      (trans
        Nat
        (month_days leap m)
        (month_days a m)
        x
        (cong
          Bool
          Nat
          leap
          a
          (λc. month_days c m)
          (sym Bool a leap (trans Bool a b leap (era_preserves_civil_leap era year) leaps)))
        (sym Nat x (month_days a m) (month_index_decodes era year month small)))

theorem jan_tail_true
      (era : BinNat) (year : BinNat) (flag : Equal Bool (civil_leap year) True)
    : follows (rule_width era) (month_index year one_bin) (after_january True) =
  ((month_matches era year (BinOf PosOne) True m29 Proved flag Proved),
    ((month_matches era year (BinOf (PosBit False PosOne)) True m31 Proved flag Proved),
      ((month_matches era year (BinOf (PosBit True PosOne)) True m30 Proved flag Proved),
        ((month_matches
          era
          year
          (BinOf (PosBit False (PosBit False PosOne)))
          True
          m31
          Proved
          flag
          Proved),
          ((month_matches
            era
            year
            (BinOf (PosBit True (PosBit False PosOne)))
            True
            m30
            Proved
            flag
            Proved),
            ((month_matches
              era
              year
              (BinOf (PosBit False (PosBit True PosOne)))
              True
              m31
              Proved
              flag
              Proved),
              ((month_matches
                era
                year
                (BinOf (PosBit True (PosBit True PosOne)))
                True
                m31
                Proved
                flag
                Proved),
                ((month_matches
                  era
                  year
                  (BinOf (PosBit False (PosBit False (PosBit False PosOne))))
                  True
                  m30
                  Proved
                  flag
                  Proved),
                  ((month_matches
                    era
                    year
                    (BinOf (PosBit True (PosBit False (PosBit False PosOne))))
                    True
                    m31
                    Proved
                    flag
                    Proved),
                    ((month_matches
                      era
                      year
                      (BinOf (PosBit False (PosBit True (PosBit False PosOne))))
                      True
                      m30
                      Proved
                      flag
                      Proved),
                      (month_matches
                        era
                        year
                        (BinOf (PosBit True (PosBit True (PosBit False PosOne))))
                        True
                        m31
                        Proved
                        flag
                        Proved)))))))))))

theorem jan_tail_false
      (era : BinNat) (year : BinNat) (flag : Equal Bool (civil_leap year) False)
    : follows (rule_width era) (month_index year one_bin) (after_january False) =
  ((month_matches era year (BinOf PosOne) False m28 Proved flag Proved),
    ((month_matches era year (BinOf (PosBit False PosOne)) False m31 Proved flag Proved),
      ((month_matches era year (BinOf (PosBit True PosOne)) False m30 Proved flag Proved),
        ((month_matches
          era
          year
          (BinOf (PosBit False (PosBit False PosOne)))
          False
          m31
          Proved
          flag
          Proved),
          ((month_matches
            era
            year
            (BinOf (PosBit True (PosBit False PosOne)))
            False
            m30
            Proved
            flag
            Proved),
            ((month_matches
              era
              year
              (BinOf (PosBit False (PosBit True PosOne)))
              False
              m31
              Proved
              flag
              Proved),
              ((month_matches
                era
                year
                (BinOf (PosBit True (PosBit True PosOne)))
                False
                m31
                Proved
                flag
                Proved),
                ((month_matches
                  era
                  year
                  (BinOf (PosBit False (PosBit False (PosBit False PosOne))))
                  False
                  m30
                  Proved
                  flag
                  Proved),
                  ((month_matches
                    era
                    year
                    (BinOf (PosBit True (PosBit False (PosBit False PosOne))))
                    False
                    m31
                    Proved
                    flag
                    Proved),
                    ((month_matches
                      era
                      year
                      (BinOf (PosBit False (PosBit True (PosBit False PosOne))))
                      False
                      m30
                      Proved
                      flag
                      Proved),
                      (month_matches
                        era
                        year
                        (BinOf (PosBit True (PosBit True (PosBit False PosOne))))
                        False
                        m31
                        Proved
                        flag
                        Proved)))))))))))

theorem jan_tail_rule
      (era : BinNat) (year : BinNat) (leap : Bool)
    : Equal Bool (civil_leap year) leap
      → follows (rule_width era) (month_index year one_bin) (after_january leap) =
  match leap {
    True ↦ jan_tail_true era year;
    False ↦ jan_tail_false era year
  }

theorem full_year_rule
      (era : BinNat) (year : BinNat) (leap : Bool) (flag : Equal Bool (civil_leap year) leap)
    : follows (rule_width era) (month_index year BinZero) (year_layout leap) =
  (january_rule era year leap flag, jan_tail_rule era year leap flag)

theorem january_rule
      (era : BinNat) (year : BinNat) (leap : Bool)
    : Equal Bool (civil_leap year) leap
      → follows (rule_width era) (month_index year BinZero) (MonthDays m31) =
  match leap {
    True ↦ λflag. month_matches era year BinZero True m31 Proved flag Proved;
    False ↦ λflag. month_matches era year BinZero False m31 Proved flag Proved
  }

theorem span_of
      (shape : CalendarLayout)
      (boundary : BinNat)
      (known : Equal BinNat (layout_slots shape) boundary)
    : Equal Nat (length Nat (list_widths shape)) (nat_of_bin boundary) =
  let
    n : BinNat = layout_slots shape;
    k : Nat = length Nat (list_widths shape)
  in
    trans
      Nat
      k
      (nat_of_bin n)
      (nat_of_bin boundary)
      (sym Nat (nat_of_bin n) k (layout_slot_value shape))
      (cong BinNat Nat n boundary nat_of_bin known)

fn year_index (year : Nat) : Nat = mul twelve year

fn follows_yearwise (era : BinNat) (year : Nat) (shape : CalendarLayout) : Omega =
  follows (rule_width era) (year_index year) shape

theorem month_index_of_year
      (n : Nat)
    : Equal Nat (month_index (bin_of_nat n) BinZero) (year_index n) =
  cong Nat Nat (nat_of_bin (bin_of_nat n)) n year_index ((proof value for bin_of_nat) n)

theorem one_year_at
      (era : BinNat)
      (year : Nat)
      (leap : Bool)
      (flag : Equal Bool (civil_leap (bin_of_nat year)) leap)
    : follows_yearwise era year (year_layout leap) =
  follow_rebase
    (rule_width era)
    (year_layout leap)
    (month_index (bin_of_nat year) BinZero)
    (year_index year)
    (month_index_of_year year)
    (full_year_rule era (bin_of_nat year) leap flag)

theorem slots_to_years
      (shape : CalendarLayout)
      (years : Nat)
      (known : Equal
        BinNat
        (layout_slots shape)
        (bin_mul (BinOf months_in_year) (bin_of_nat years)))
    : Equal Nat (slots shape) (year_index years) =
  let
    q : BinNat = bin_mul (BinOf months_in_year) (bin_of_nat years);
    n : Nat = nat_of_bin (bin_of_nat years)
  in
    trans
      Nat
      (slots shape)
      (nat_of_bin q)
      (year_index years)
      (span_of shape q known)
      (trans
        Nat
        (nat_of_bin q)
        (mul twelve n)
        (year_index years)
        ((proof value for bin_mul) (BinOf months_in_year) (bin_of_nat years))
        (cong Nat Nat n years year_index ((proof value for bin_of_nat) years)))

theorem append_at_year
      (era : BinNat)
      (year : Nat)
      (n : Nat)
      (a : CalendarLayout)
      (b : CalendarLayout)
      (size : Equal Nat (slots a) (year_index n))
      (left : follows_yearwise era year a)
      (right : follows_yearwise era (add year n) b)
    : follows_yearwise era year (CalendarJoin a b) =
  let
    start : Nat = year_index year;
    w : Nat = slots a;
    end : Nat = add start w
  in
    (left,
      follow_rebase
        (rule_width era)
        b
        (year_index (add year n))
        end
        (trans
          Nat
          (year_index (add year n))
          (add start (year_index n))
          end
          (mul_add_distrib_r twelve year n)
          (cong Nat Nat (year_index n) w (add start) (sym Nat w (year_index n) size)))
        right)

theorem repeat_at_year
      (era : BinNat)
      (year : Nat)
      (years : Nat)
      (n : Nat)
      (shape : CalendarLayout)
      (size : Equal Nat (slots shape) (year_index years))
      (each : (k : Nat)
        → IsTrue
        (lt_nat k n)
        → follows_yearwise
        era
        (add year (mul years k))
        shape)
    : follows_yearwise era year (CalendarRepeat n shape) =
  λk in_range. repeat_year_at_k era year years shape size k (each k in_range)

theorem repeat_year_at_k
      (era : BinNat)
      (year : Nat)
      (years : Nat)
      (shape : CalendarLayout)
      (size : Equal Nat (slots shape) (year_index years))
      (k : Nat)
      (known : follows_yearwise era (add year (mul years k)) shape)
    : follows (rule_width era) (add (year_index year) (mul (slots shape) k)) shape =
  let
    start : Nat = year_index year;
    d : Nat = mul years k;
    u : Nat = year_index (add year d);
    v : Nat = year_index d;
    w : Nat = mul (year_index years) k;
    x : Nat = mul (slots shape) k;
    aligned : Equal Nat u (add start x) =
      trans
        Nat
        u
        (add start v)
        (add start x)
        (mul_add_distrib_r twelve year d)
        (cong
          Nat
          Nat
          v
          x
          (add start)
          (trans
            Nat
            v
            w
            x
            ((proof assoc for mul) twelve years k)
            (cong
              Nat
              Nat
              (year_index years)
              (slots shape)
              (λz. mul z k)
              (sym Nat (slots shape) (year_index years) size))))
  in
    follow_rebase (rule_width era) shape u (add start x) aligned known

theorem year_rebase
      (era : BinNat)
      (x : Nat)
      (y : Nat)
      (shape : CalendarLayout)
      (aligned : Equal Nat x y)
      (known : follows_yearwise era x shape)
    : follows_yearwise era y shape =
  follow_rebase
    (rule_width era)
    shape
    (year_index x)
    (year_index y)
    (cong Nat Nat x y year_index aligned)
    known

const four : Nat = nat_of_bin (BinOf four_years_count)

const hundred : Nat = nat_of_bin (BinOf century_year_count)

const twenty_five : Nat = Suc twenty_four

fn leap_at (year : Nat) : Bool = civil_leap (bin_of_nat year)

fn nat_divides (d : BinPos) (year : Nat) : Bool = divides_year d (bin_of_nat year)

theorem nat_shift_value
      (d : BinPos) (r : Nat) (k : Nat)
    : Equal BinNat
        (bin_of_nat (add (mul (nat_of_bin (BinOf d)) k) r))
        (shifted (bin_of_nat r) d (bin_of_nat k)) =
  let
    u : BinNat = BinOf d;
    b : BinNat = bin_of_nat k;
    c : BinNat = bin_of_nat r;
    a : BinNat = bin_mul u b;
    lhs : BinNat = bin_of_nat (add (mul (nat_of_bin u) k) r);
    rhs : BinNat = shifted c d b;
    w : Nat = nat_of_bin u;
    x : Nat = nat_of_bin a;
    y : Nat = nat_of_bin b;
    z : Nat = nat_of_bin c;
    want : Nat = add (mul w k) r;
    moved : Equal Nat (nat_of_bin rhs) want =
      trans
        Nat
        (nat_of_bin rhs)
        (add x z)
        want
        ((proof value for bin_add) a c)
        (trans
          Nat
          (add x z)
          (add (mul w y) z)
          want
          (add_same_right x (mul w y) z ((proof value for bin_mul) u b))
          (trans
            Nat
            (add (mul w y) z)
            (add (mul w k) z)
            want
            (add_same_right
              (mul w y)
              (mul w k)
              z
              (mul_same_left w y k ((proof value for bin_of_nat) k)))
            (cong Nat Nat z r (add (mul w k)) ((proof value for bin_of_nat) r))))
  in
    bin_from_value
      lhs
      rhs
      (trans
        Nat
        (nat_of_bin lhs)
        want
        (nat_of_bin rhs)
        ((proof value for bin_of_nat) want)
        (sym Nat (nat_of_bin rhs) want moved))

theorem nat_shift_preserves_division
      (d : BinPos) (r : Nat) (k : Nat)
    : Equal Bool (nat_divides d (add (mul (nat_of_bin (BinOf d)) k) r)) (nat_divides d r) =
  let
    n : Nat = add (mul (nat_of_bin (BinOf d)) k) r;
    moved : BinNat = shifted (bin_of_nat r) d (bin_of_nat k)
  in
    trans
      Bool
      (nat_divides d n)
      (divides_year d moved)
      (nat_divides d r)
      (cong BinNat Bool (bin_of_nat n) moved (divides_year d) (nat_shift_value d r k))
      (shift_divisible d (bin_of_nat r) (bin_of_nat k))

theorem nat_small_nonmultiple
      (d : BinPos) (r : Nat) (small : IsTrue (lt_nat (Suc r) (nat_of_bin (BinOf d))))
    : Equal Bool (nat_divides d (Suc r)) False =
  nonmultiple_positive_residue
    d
    (bin_of_nat (Suc r))
    r
    ((proof value for bin_of_nat) (Suc r))
    small

theorem nonmultiple_positive_residue
      (d : BinPos) (n : BinNat) (r : Nat)
    : Equal Nat (nat_of_bin n) (Suc r)
      → IsTrue (lt_nat (Suc r) (nat_of_bin (BinOf d)))
      → Equal Bool (divides_year d n) False =
  match n {
    BinZero ↦ λabsent small. absurd (lt_has_no_successor_zero r absent);
    BinOf p ↦
      λeq small.
        small_nonzero_not_divisible
          d
          p
          (trans
            Bool
            (lt_nat (nat_of_bin (BinOf p)) (nat_of_bin (BinOf d)))
            (lt_nat (Suc r) (nat_of_bin (BinOf d)))
            True
            (cong
              Nat
              Bool
              (nat_of_bin (BinOf p))
              (Suc r)
              (λm. lt_nat m (nat_of_bin (BinOf d)))
              eq)
            small)
  }

theorem lt_has_no_successor_zero (r : Nat) (eq : Equal Nat Zero (Suc r)) : Bottom = eq

theorem common_in_four
      (q : Nat) (k : Nat) (small : IsTrue (lt_nat (Suc k) four))
    : Equal Bool (leap_at (add (mul four q) (Suc k))) False =
  let n : Nat =
    add (mul four q) (Suc k)
  in
    from_mod_four_nonzero
      (bin_of_nat n)
      (trans
        Bool
        (nat_divides four_years_count n)
        (nat_divides four_years_count (Suc k))
        False
        (nat_shift_preserves_division four_years_count (Suc k) q)
        (nat_small_nonmultiple four_years_count k small))

theorem divisible_by_four_at
      (q : Nat)
    : Equal Bool (nat_divides four_years_count (mul four q)) True =
  nat_shift_preserves_division four_years_count Zero q

theorem mul_preserves_lt_from_right
      (a : Nat) (b : Nat) (k : Nat) (strict : IsTrue (lt_nat a b))
    : IsTrue (lt_nat (mul (Suc k) a) (mul (Suc k) b)) =
  let
    d : Nat = Suc k;
    l : Nat = mul d a;
    r : Nat = mul d b;
    c : Nat = mul a d;
    t : Nat = mul b d;
    after : Nat = mul (Suc a) d;
    sum : Nat = add c d;
    eq : Equal Nat after sum = mul_succ_left_on_right a k;
    le1 : IsTrue (leq_nat (Suc c) sum) = leq_nat_add_left_bound c k;
    le2 : IsTrue (leq_nat sum t) =
      trans
        Bool
        (leq_nat sum t)
        (leq_nat after t)
        True
        (cong Nat Bool sum after (λx. leq_nat x t) (sym Nat after sum eq))
        (leq_nat_mul_right_mono (Suc a) b k ((proof to_leq_suc for lt_nat) a b strict));
    st : IsTrue (lt_nat c t) =
      (proof from_leq_suc for lt_nat) c t ((proof trans for leq_nat) (Suc c) sum t le1 le2)
  in
    trans
      Bool
      (lt_nat l r)
      (lt_nat c r)
      True
      (cong Nat Bool l c (λx. lt_nat x r) ((proof comm for mul) d a))
      (trans
        Bool
        (lt_nat c r)
        (lt_nat c t)
        True
        (cong Nat Bool r t (lt_nat c) ((proof comm for mul) d b))
        st)

theorem mul_succ_left_on_right
      (a : Nat) (k : Nat)
    : Equal Nat (mul (Suc a) (Suc k)) (add (mul a (Suc k)) (Suc k)) =
  let d : Nat =
    Suc k
  in
    trans
      Nat
      (mul (Suc a) d)
      (mul d (Suc a))
      (add (mul a d) d)
      ((proof comm for mul) (Suc a) d)
      (add_same_right (mul d a) (mul a d) d ((proof comm for mul) d a))

theorem not_divisible_for_positive
      (d : BinPos)
      (r : Nat)
      (positive : IsTrue (lt_nat Zero r))
      (small : IsTrue (lt_nat r (nat_of_bin (BinOf d))))
    : Equal Bool (nat_divides d r) False =
  nat_nonmultiple_at d r positive small

theorem nat_nonmultiple_at
      (d : BinPos) (r : Nat)
    : IsTrue (lt_nat Zero r)
      → IsTrue (lt_nat r (nat_of_bin (BinOf d)))
      → Equal Bool (nat_divides d r) False =
  match r {
    Zero ↦ λbad small. absurd bad;
    Suc k ↦ λyes small. nat_small_nonmultiple d k small
  }

theorem noncentury_in_four
      (c : Nat) (k : Nat) (small : IsTrue (lt_nat k twenty_four))
    : Equal Bool (leap_at (add (mul hundred c) (mul four (Suc k)))) True =
  let
    rem_year : Nat = mul four (Suc k);
    n : Nat = add (mul hundred c) rem_year;
    q : Nat = add (mul twenty_five c) (Suc k);
    decomposed : Equal Nat n (mul four q) = century_plus_quarter c (Suc k);
    by4 : IsTrue (nat_divides four_years_count n) =
      trans
        Bool
        (nat_divides four_years_count n)
        (nat_divides four_years_count (mul four q))
        True
        (cong Nat Bool n (mul four q) (nat_divides four_years_count) decomposed)
        (divisible_by_four_at q);
    by100 : Equal Bool (nat_divides century_year_count n) False =
      trans
        Bool
        (nat_divides century_year_count n)
        (nat_divides century_year_count rem_year)
        False
        (nat_shift_preserves_division century_year_count rem_year c)
        (not_divisible_for_positive
          century_year_count
          rem_year
          Proved
          (mul_preserves_lt_from_right (Suc k) twenty_five three small))
  in
    from_regular_fourth (bin_of_nat n) by4 by100

theorem century_plus_quarter
      (c : Nat) (q : Nat)
    : Equal Nat (add (mul hundred c) (mul four q)) (mul four (add (mul twenty_five c) q)) =
  let
    g : Nat = mul twenty_five c;
    h : Nat = mul four q
  in
    trans
      Nat
      (add (mul hundred c) h)
      (add (mul four g) h)
      (mul four (add g q))
      (add_same_right
        (mul hundred c)
        (mul four g)
        h
        (sym Nat (mul four g) (mul hundred c) ((proof assoc for mul) four twenty_five c)))
      (sym Nat (mul four (add g q)) (add (mul four g) h) (mul_add_distrib_r four g q))

const n11 : BinNat = BinOf (PosBit True (PosBit True (PosBit False PosOne)))

const n48 : BinNat =
  BinOf (PosBit False (PosBit False (PosBit False (PosBit False (PosBit True PosOne)))))

const n1200 : BinNat = bin_mul (BinOf months_in_year) (BinOf century_year_count)

theorem january_rest_slots
      (leap : Bool)
    : Equal BinNat (layout_slots (after_january leap)) n11 =
  match leap {
    True ↦ Refl;
    False ↦ Refl
  }

theorem join_slot_counts
      (a : CalendarLayout)
      (b : CalendarLayout)
      (x : BinNat)
      (y : BinNat)
      (ha : Equal BinNat (layout_slots a) x)
      (hb : Equal BinNat (layout_slots b) y)
    : Equal BinNat (layout_slots (CalendarJoin a b)) (bin_add x y) =
  let
    u : BinNat = layout_slots a;
    v : BinNat = layout_slots b
  in
    trans
      BinNat
      (bin_add u v)
      (bin_add x v)
      (bin_add x y)
      (cong BinNat BinNat u x (λn. bin_add n v) ha)
      (cong BinNat BinNat v y (bin_add x) hb)

theorem repeat_slot_counts
      (n : Nat)
      (shape : CalendarLayout)
      (count : BinNat)
      (agree : Equal BinNat (layout_slots shape) count)
    : Equal BinNat (layout_slots (CalendarRepeat n shape)) (bin_mul count (bin_of_nat n)) =
  cong BinNat BinNat (layout_slots shape) count (λv. bin_mul v (bin_of_nat n)) agree

theorem year_slots
      (leap : Bool)
    : Equal BinNat (layout_slots (year_layout leap)) (BinOf months_in_year) =
  join_slot_counts
    (MonthDays m31)
    (after_january leap)
    one_bin
    n11
    Proved
    (january_rest_slots leap)

theorem quarter_slots (leap : Bool) : Equal BinNat (layout_slots (four_year_layout leap)) n48 =
  let
    n12 : BinNat = BinOf months_in_year;
    y : CalendarLayout = year_layout False;
    more : CalendarLayout = CalendarRepeat three y;
    size : BinNat = bin_mul n12 (bin_of_nat three)
  in
    join_slot_counts
      (year_layout leap)
      more
      n12
      size
      (year_slots leap)
      (repeat_slot_counts three y n12 (year_slots False))

theorem century_slots (leap : Bool) : Equal BinNat (layout_slots (century_layout leap)) n1200 =
  let
    block : CalendarLayout = four_year_layout True;
    more : CalendarLayout = CalendarRepeat twenty_four block;
    size : BinNat = bin_mul n48 (bin_of_nat twenty_four)
  in
    join_slot_counts
      (four_year_layout leap)
      more
      n48
      size
      (quarter_slots leap)
      (repeat_slot_counts twenty_four block n48 (quarter_slots True))

theorem one_year_size
      (leap : Bool)
    : Equal Nat (slots (year_layout leap)) (year_index (Suc Zero)) =
  slots_to_years (year_layout leap) (Suc Zero) (year_slots leap)

theorem one_quarter_size
      (leap : Bool)
    : Equal Nat (slots (four_year_layout leap)) (year_index four) =
  slots_to_years (four_year_layout leap) four (quarter_slots leap)

theorem size_from_count
      (shape : CalendarLayout)
      (count : BinNat)
      (years : Nat)
      (known : Equal BinNat (layout_slots shape) count)
      (worth : Equal Nat (nat_of_bin count) (year_index years))
    : Equal Nat (slots shape) (year_index years) =
  trans
    Nat
    (slots shape)
    (nat_of_bin count)
    (year_index years)
    (span_of shape count known)
    worth

theorem one_century_size
      (leap : Bool)
    : Equal Nat (slots (century_layout leap)) (year_index hundred) =
  size_from_count (century_layout leap) n1200 hundred (century_slots leap) century_months

theorem century_months : Equal Nat (nat_of_bin n1200) (year_index hundred) =
  (proof value for bin_mul) (BinOf months_in_year) (BinOf century_year_count)

theorem common_three
      (era : BinNat) (q : Nat)
    : follows_yearwise era (Suc (mul four q)) (CalendarRepeat three (year_layout False)) =
  repeat_at_year
    era
    (Suc (mul four q))
    (Suc Zero)
    three
    (year_layout False)
    (one_year_size False)
    (λk fits. common_quarter_tail era q k fits)

theorem common_quarter_tail
      (era : BinNat) (q : Nat) (k : Nat) (fits : IsTrue (lt_nat k three))
    : follows_yearwise era (add (Suc (mul four q)) (mul (Suc Zero) k)) (year_layout False) =
  let
    t : Nat = mul four q;
    real : Nat = add t (Suc k);
    slot : Nat = add (Suc t) (mul (Suc Zero) k);
    aligned : Equal Nat real slot =
      trans
        Nat
        real
        (add (Suc t) k)
        slot
        (sym Nat (add (Suc t) k) real ((proof suc_l for add) t k))
        (cong
          Nat
          Nat
          k
          (mul (Suc Zero) k)
          (add (Suc t))
          (sym Nat (mul (Suc Zero) k) k ((proof one_l for mul) k)))
  in
    year_rebase
      era
      real
      slot
      (year_layout False)
      aligned
      (one_year_at era real False (common_in_four q k fits))

theorem four_at
      (era : BinNat) (q : Nat) (leap : Bool) (flag : Equal Bool (leap_at (mul four q)) leap)
    : follows_yearwise era (mul four q) (four_year_layout leap) =
  append_at_year
    era
    (mul four q)
    (Suc Zero)
    (year_layout leap)
    (CalendarRepeat three (year_layout False))
    (one_year_size leap)
    (one_year_at era (mul four q) leap flag)
    (common_three era q)

theorem four_at_offset
      (era : BinNat) (c : Nat) (k : Nat) (small : IsTrue (lt_nat k twenty_four))
    : follows_yearwise era
        (add (add (mul hundred c) four) (mul four k))
        (four_year_layout True) =
  let
    q : Nat = add (mul twenty_five c) (Suc k);
    location : Nat = add (mul hundred c) (mul four (Suc k));
    eq : Equal Nat location (mul four q) = century_plus_quarter c (Suc k);
    proof_at_q : IsTrue (leap_at (mul four q)) =
      trans
        Bool
        (leap_at (mul four q))
        (leap_at location)
        True
        (cong Nat Bool (mul four q) location leap_at (sym Nat location (mul four q) eq))
        (noncentury_in_four c k small);
    requested : Nat = add (add (mul hundred c) four) (mul four k)
  in
    year_rebase
      era
      (mul four q)
      requested
      (four_year_layout True)
      (trans
        Nat
        (mul four q)
        location
        requested
        (sym Nat location (mul four q) eq)
        (sym Nat requested location (right_offset (mul hundred c) (mul four k) four)))
      (four_at era q True proof_at_q)

theorem century_quarters
      (era : BinNat) (c : Nat)
    : follows_yearwise era
        (add (mul hundred c) four)
        (CalendarRepeat twenty_four (four_year_layout True)) =
  repeat_at_year
    era
    (add (mul hundred c) four)
    four
    twenty_four
    (four_year_layout True)
    (one_quarter_size True)
    (four_at_offset era c)

theorem century_head
      (era : BinNat) (c : Nat) (leap : Bool) (flag : Equal Bool (leap_at (mul hundred c)) leap)
    : follows_yearwise era (mul hundred c) (four_year_layout leap) =
  let
    q : Nat = mul twenty_five c;
    start : Nat = mul hundred c;
    as_four : Nat = mul four q;
    same : Equal Nat start as_four = century_plus_quarter c Zero
  in
    year_rebase
      era
      as_four
      start
      (four_year_layout leap)
      (sym Nat start as_four same)
      (four_at
        era
        q
        leap
        (trans
          Bool
          (leap_at as_four)
          (leap_at start)
          leap
          (cong Nat Bool as_four start leap_at (sym Nat start as_four same))
          flag))

theorem century_at
      (era : BinNat) (c : Nat) (leap : Bool) (flag : Equal Bool (leap_at (mul hundred c)) leap)
    : follows_yearwise era (mul hundred c) (century_layout leap) =
  append_at_year
    era
    (mul hundred c)
    four
    (four_year_layout leap)
    (CalendarRepeat twenty_four (four_year_layout True))
    (one_quarter_size leap)
    (century_head era c leap flag)
    (century_quarters era c)

theorem common_century
      (c : Nat)
      (positive : IsTrue (lt_nat Zero (mul hundred c)))
      (small : IsTrue (lt_nat c four))
    : Equal Bool (leap_at (mul hundred c)) False =
  shifted_leap_from_divisibility
    (bin_of_nat (mul hundred c))
    True
    True
    False
    (century_by4 c)
    (century_by100 c)
    (century_not400 c positive (century_below_era c small))

theorem century_by4 (c : Nat) : Equal Bool (nat_divides four_years_count (mul hundred c)) True =
  let
    y : Nat = mul hundred c;
    groups4 : Nat = mul twenty_five c;
    as4 : Nat = mul four groups4
  in
    trans
      Bool
      (nat_divides four_years_count y)
      (nat_divides four_years_count as4)
      True
      (cong Nat Bool y as4 (nat_divides four_years_count) (century_plus_quarter c Zero))
      (divisible_by_four_at groups4)

theorem century_by100
      (c : Nat)
    : Equal Bool (nat_divides century_year_count (mul hundred c)) True =
  nat_shift_preserves_division century_year_count Zero c

theorem century_not400
      (c : Nat)
      (positive : IsTrue (lt_nat Zero (mul hundred c)))
      (below : IsTrue (lt_nat (mul hundred c) (nat_of_bin (BinOf era_year_count))))
    : Equal Bool (nat_divides era_year_count (mul hundred c)) False =
  not_divisible_for_positive era_year_count (mul hundred c) positive below

theorem four_centuries : Equal Nat (mul hundred four) (nat_of_bin (BinOf era_year_count)) =
  sym
    Nat
    (nat_of_bin (bin_mul (BinOf century_year_count) (BinOf four_years_count)))
    (mul hundred four)
    ((proof value for bin_mul) (BinOf century_year_count) (BinOf four_years_count))

theorem hundred_scales
      (h : Nat)
      (p : Nat)
      (same : Equal Nat (Suc p) h)
      (a : Nat)
      (b : Nat)
      (strict : IsTrue (lt_nat a b))
    : IsTrue (lt_nat (mul h a) (mul h b)) =
  J (λv _. IsTrue (lt_nat (mul v a) (mul v b))) (mul_preserves_lt_from_right a b p strict) same

theorem century_below_era
      (c : Nat) (small : IsTrue (lt_nat c four))
    : IsTrue (lt_nat (mul hundred c) (nat_of_bin (BinOf era_year_count))) =
  J
    (λv _. IsTrue (lt_nat (mul hundred c) v))
    (hundred_scales hundred (pred_small hundred) Proved c four small)
    four_centuries

theorem later_century_from
      (era : BinNat)
      (c : Nat)
      (start : Nat)
      (aligned : Equal Nat (mul hundred c) start)
      (positive : IsTrue (lt_nat Zero (mul hundred c)))
      (small : IsTrue (lt_nat c four))
    : follows_yearwise era start (century_layout False) =
  year_rebase
    era
    (mul hundred c)
    start
    (century_layout False)
    aligned
    (century_at era c False (common_century c positive small))

theorem later_century_at
      (era : BinNat) (k : Nat) (small : IsTrue (lt_nat k three))
    : follows_yearwise era (add hundred (mul hundred k)) (century_layout False) =
  later_century_from
    era
    (Suc k)
    (add hundred (mul hundred k))
    ((proof comm for add) (mul hundred k) hundred)
    Proved
    small

theorem rest_centuries_rule
      (era : BinNat)
    : follows_yearwise era hundred (CalendarRepeat three (century_layout False)) =
  repeat_at_year
    era
    hundred
    hundred
    three
    (century_layout False)
    (one_century_size False)
    (later_century_at era)

theorem tail_after_first_four
      (era : BinNat)
      (next_centuries : CalendarLayout)
      (known : follows_yearwise era hundred next_centuries)
    : follows_yearwise era four
        (CalendarJoin (CalendarRepeat twenty_four (four_year_layout True)) next_centuries) =
  append_at_year
    era
    four
    (mul four twenty_four)
    (CalendarRepeat twenty_four (four_year_layout True))
    next_centuries
    (repeat_span_years True twenty_four)
    (century_quarters era Zero)
    known

theorem repeat_span_years
      (leap : Bool) (n : Nat)
    : Equal Nat (slots (CalendarRepeat n (four_year_layout leap))) (year_index (mul four n)) =
  let
    s : CalendarLayout = four_year_layout leap;
    ws : List Nat = list_widths s;
    w : Nat = slots s;
    y : Nat = year_index four
  in
    trans
      Nat
      (slots (CalendarRepeat n s))
      (mul w n)
      (year_index (mul four n))
      (length_of_repeat n ws)
      (trans
        Nat
        (mul w n)
        (mul y n)
        (year_index (mul four n))
        (cong Nat Nat w y (λv. mul v n) (one_quarter_size leap))
        (sym Nat (year_index (mul four n)) (mul y n) ((proof assoc for mul) twelve four n)))

theorem three_year_span
      (leap : Bool) (n : Nat)
    : Equal Nat (slots (CalendarRepeat n (year_layout leap))) (year_index n) =
  let
    s : CalendarLayout = year_layout leap;
    ws : List Nat = list_widths s;
    w : Nat = slots s
  in
    trans
      Nat
      (slots (CalendarRepeat n s))
      (mul w n)
      (year_index n)
      (length_of_repeat n ws)
      (cong Nat Nat w twelve (λv. mul v n) (year_slots_value leap))

theorem year_slots_value (leap : Bool) : Equal Nat (slots (year_layout leap)) twelve =
  span_of (year_layout leap) (BinOf months_in_year) (year_slots leap)

theorem after_year_zero
      (era : BinNat)
      (remaining : CalendarLayout)
      (tail_rule : follows_yearwise era four remaining)
    : follows_yearwise era
        (Suc Zero)
        (CalendarJoin (CalendarRepeat three (year_layout False)) remaining) =
  append_at_year
    era
    (Suc Zero)
    three
    (CalendarRepeat three (year_layout False))
    remaining
    (three_year_span False three)
    (common_three era Zero)
    tail_rule

theorem after_first_month_rule
      (era : BinNat)
      (remaining : CalendarLayout)
      (tail_rule : follows_yearwise era (Suc Zero) remaining)
    : follows (rule_width era) (Suc Zero) (CalendarJoin (after_january True) remaining) =
  (jan_tail_true era BinZero Proved, tail_rule)

theorem initial_month_rule
      (era : BinNat)
      (remaining : CalendarLayout)
      (rule : follows (rule_width era) (Suc Zero) remaining)
    : follows (rule_width era) Zero (CalendarJoin (MonthDays m31) remaining) =
  (january_rule era BinZero True Proved, rule)

theorem slot_date_at_equal
      (era : BinNat)
      (slot : BinNat)
      (edge : BinNat)
      (start : CivilFields)
      (same : Equal BinNat slot edge)
      (at_edge : Equal CivilFields (slot_date era edge january) start)
    : Equal CivilFields (slot_date era slot january) start =
  trans
    CivilFields
    (slot_date era slot january)
    (slot_date era edge january)
    start
    (cong BinNat CivilFields slot edge (λs. slot_date era s january) same)
    at_edge

theorem project_by_boundary
      (era : BinNat)
      (boundary : BinNat)
      (same : Equal BinNat boundary (bin_mul (BinOf months_in_year) (BinOf era_year_count)))
    : Equal CivilFields
        (slot_date era boundary january)
        (first_of_month (abs_year era (BinOf era_year_count)) january) =
  slot_date_at_equal
    era
    boundary
    (bin_mul (BinOf months_in_year) (BinOf era_year_count))
    (first_of_month (abs_year era (BinOf era_year_count)) january)
    same
    (slot_overflow_value era)

theorem step_for
      (shape : CalendarLayout)
      (era : BinNat)
      (p : Position)
      (boundary : BinNat)
      (known : Equal BinNat (layout_slots shape) boundary)
      (first : Equal Position (first_span (list_widths shape)) (At Zero Zero))
      (projected : Equal
        CivilFields
        (slot_date era boundary january)
        (first_of_month (abs_year era (BinOf era_year_count)) january))
      (agree : (i : Nat)
        → IsTrue
        (lt_nat i (length Nat (list_widths shape)))
        → Equal
        Nat
        (width_at (list_widths shape) i)
        (rule_width era i))
    : IsTrue (valid_position (list_widths shape) p)
      → Equal CivilFields
        (civil_fields (successor_date (list_widths shape) (EraDay era p)))
        (civil_fields_next (civil_fields (EraDay era p))) =
  fields_position_step
    (list_widths shape)
    era
    p
    boundary
    (every_width_positive shape)
    first
    (span_of shape boundary known)
    (start_of_next_era era boundary projected)
    agree

theorem era_width_from_sound
      (f : Nat → Nat)
      (shape : CalendarLayout)
      (i : Nat)
      (small : IsTrue (lt_nat i (slots shape)))
      (known : follows f Zero shape)
    : Equal Nat (width_at (list_widths shape) i) (f i) =
  trans
    Nat
    (width_at (list_widths shape) i)
    (f (add Zero i))
    (f i)
    (width_rule_sound f shape Zero i known small)
    (cong Nat Nat (add Zero i) i f ((proof zero_l for add) i))
```

## Using it

A tool with a whole signed Unix second calls `utc_from_unix`. On `Ok`, it can
read the three parts with `utc_date`, `utc_clock`, and `utc_weekday`, or emit
one of the three byte renderings. On `Err`, it can report which end of the
admitted range was crossed. The package emits no line ending. After obtaining
a validated UTC value from `utc_from_fields` or `utc_from_unix`, call
`utc_to_unix` to recover the second.

## Design notes

`date_of_day` and the inverse walk at most one era, up to 4800 months. The scan
uses a unary residual only within that era (less than 146097 days); absolute
time, era sizes and the executable inverse use binary values. The layout is
built from repeated groups.

`find_day` gives the same date without the walk, and `utc_from_unix` uses it. It
passes over whole centuries, groups of four years, years and months, so a date
takes about the same time in 1999 as in 2026. The laws stay with `date_of_day`,
whose steps are the simpler ones to reason about, and reach `find_day` through
`find_day::is_date_of_day`. A program that asks for many dates should call
`find_day`.

The mathematical day API has no upper-year cutoff. The year limit belongs to
the Unix and civil-field entry points, keeping out-of-range input distinct
from a valid four-digit result. Neither `second_of_day` nor the ordinary day
ordinal includes leap seconds. The package does not read the clock, parse
an operand, round a fractional Unix timestamp, or apply a time-zone rule.

## References

- [§92: UTC civil dates and times][spec]
- [§90: Binary naturals][binary]
- [`date` 9.7 C-locale black-box observations][seed]

## Trust & derivation

The package adds no axiom, effect, primitive, or host operation. The proofs
use checked binary and natural arithmetic and equality transport. Boundary
arithmetic and rendering use existing `Int`, byte, and decimal operations;
the seed tests that layer rather than treating its execution as a proof.
The first intended caller is `examples/date`.

[spec]: ../../../../spec/50-stdlib/92-civil-date.md
[binary]: ../../../../spec/50-stdlib/90-binary-naturals.md
[seed]: ../../../../conformance/stdlib/time/seed-civil-date.md
