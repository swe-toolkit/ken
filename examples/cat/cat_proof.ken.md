# The proofs for `cat`

This file is the rest of the source of [`cat.ken.md`](cat.ken.md). It proves the
claims that stand there under [The theorems](cat.ken.md#the-theorems), and uses
the definitions of that page. So it cannot be checked by itself: the test of the
tool joins the two files and checks them.

## Contents

1. [The theorems about the output](#the-theorems-about-the-output)
2. [One octet more](#one-octet-more)
3. [From octets to lines](#from-octets-to-lines)
4. [From pieces to the input](#from-pieces-to-the-input)
5. [Numbers and blank lines](#numbers-and-blank-lines)
6. [Octets that can be seen](#octets-that-can-be-seen)
7. [What is still to be printed](#what-is-still-to-be-printed)
8. [The pieces of one operand](#the-pieces-of-one-operand)
9. [One whole operand](#one-whole-operand)
10. [One operand in the world](#one-operand-in-the-world)
11. [A failure stays](#a-failure-stays)
12. [How a run ends](#how-a-run-ends)
13. [All operands](#all-operands)
14. [The theorems about the program](#the-theorems-about-the-program)
15. [The premises can be met](#the-premises-can-be-met)

A step that replaces something in an equation is written with `J`: what the
equation says about `w`, a proof for the one side, and the proof that the other
side is equal.

## The theorems about the output

```ken
import Capability.System.HostModel
  (AskConsole,
    Chance,
    DeliversAll,
    DeliversWell,
    Delivery,
    MkDelivery,
    MkModelHost,
    MkWorld,
    ModelHost,
    Window,
    Within,
    buffer_spent,
    delivered,
    delivers_all,
    delivers_well,
    delivery,
    delivery_answer,
    empty_window,
    first_chance,
    first_granted,
    found_at,
    later,
    later_granted,
    release_answer,
    release_spent,
    room_of,
    run_converted,
    run_host_console_write,
    run_next,
    run_on,
    run_then,
    then_holds,
    with_error,
    with_output,
    with_result,
    with_world,
    within_bound,
    written_answer,
    written_output)

import Capability.System.Operand (piece_length, too_many_pieces)

import Capability.System.OperandModel
  (Arrived,
    AtFailure,
    AtTheBound,
    AtTheEnd,
    Feeding,
    Leaves,
    LeftSo,
    MkArrived,
    MkFeeding,
    MkOutputs,
    Outputs,
    ReadsEnd,
    ReadsItAll,
    ReadsToTheEnd,
    arrivals,
    both_released,
    fed_arrived,
    fed_file,
    fed_input,
    fed_onward,
    fed_pieces,
    feed_folds_the_pieces,
    feed_leaves,
    feed_reads_standard_input,
    feed_reads_the_file,
    feeding_starts,
    feeding_told,
    file_world,
    first_release,
    input_world,
    left_of,
    octets_of_arrived as arrived_octets,
    operand_ended,
    operand_ends,
    operand_is_refused,
    operand_told,
    outputs_in,
    outputs_of,
    pieces_are_the_octets,
    read_world,
    reads_it_all,
    reads_to_the_end,
    released_answer,
    run_host_feed_operand,
    same_reason,
    told_of_kind,
    with_failure)

import Core.Classes.LawfulClasses (Ord_instance_Int, and_true, or_left)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.List (list_concat)

import Data.Text.Digits (all_digits, is_digit)

import Data.Text.Lines (lines_concat)

import Data.Text.Visible
  (VisibleStep,
    visible_all_off,
    visible_chunked,
    visible_kept,
    visible_line_feed,
    visible_under_v)
```

```ken
theorem prints_line_by_line : PrintsLineByLine =
  λoptions pieces.
    match options {
      MkOptions numbering squeeze mode ↦
        match squeeze {
          True ↦
            by_octets
              (MkOptions numbering True mode)
              pieces
              (through_render (MkOptions numbering True mode));
          False ↦
            match numbering {
              EveryLine ↦
                by_octets
                  (MkOptions EveryLine False mode)
                  pieces
                  (through_render (MkOptions EveryLine False mode));
              NonblankLines ↦
                by_octets
                  (MkOptions NonblankLines False mode)
                  pieces
                  (through_render (MkOptions NonblankLines False mode));
              Unnumbered ↦ by_visible mode pieces
            }
        }
    }

theorem is_printed
      (options : Options) (pieces : List Bytes)
    : Equal Octets
        (line_by_line options (split_lines (input_of pieces)))
        (printed options pieces) =
  sym
    Octets
    (printed options pieces)
    (line_by_line options (split_lines (input_of pieces)))
    (prints_line_by_line options pieces)

theorem copies_the_input : CopiesTheInput = plain_copies

theorem plain_copies
      (pieces : List Bytes)
    : Equal Octets (printed plain pieces) (input_of pieces) =
  match pieces {
    Nil ↦ Proved;
    Cons piece more ↦
      cong
        Octets
        Octets
        (printed plain more)
        (input_of more)
        (list_append UInt8 (bytes_to_list piece))
        (plain_copies more)
  }

theorem cuts_do_not_show : CutsDoNotShow =
  λoptions some others same_input.
    J
      (λoutput _. Equal Octets (printed options some) output)
      (J
        (λinput _.
          Equal Octets (printed options some) (line_by_line options (split_lines input)))
        (prints_line_by_line options some)
        same_input)
      (is_printed options others)

theorem numbers_go_up_by_one : NumbersGoUpByOne =
  λmode pieces.
    J
      (λlines _. Equal Octets (printed (MkOptions EveryLine False mode) pieces) lines)
      (prints_line_by_line (MkOptions EveryLine False mode) pieces)
      (every_line_counts mode (split_lines (input_of pieces)) first_number False)

theorem squeezed_lines_have_no_blank_pair : SqueezedLinesHaveNoBlankPair =
  λlines. kept_apart lines False

theorem squeezed_output_has_no_blank_pair : SqueezedOutputHasNoBlankPair =
  λpieces.
    J
      (λlines _. IsTrue (no_blank_pair False lines))
      (squeezed_lines_have_no_blank_pair (split_lines (input_of pieces)))
      (kept_lines_come_back pieces)

theorem prints_only_visible_octets : PrintsOnlyVisibleOctets =
  λnumbering squeeze tab_shown ends pieces octets.
    J
      (λoutput _. IsTrue (all_octets (is_visible False) output))
      (lines_visible
        (MkOptions numbering squeeze (MkVisibleMode True tab_shown ends))
        (line_visible tab_shown ends)
        (split_lines (input_of pieces))
        first_number
        False
        (known_lines (input_of pieces) octets))
      (is_printed (MkOptions numbering squeeze (MkVisibleMode True tab_shown ends)) pieces)
```

## One octet more

`shown_from` is what is written for the octets from a cursor on. Each octet
gives its own output and the next cursor, and the rest follows from there.
`one_octet_then` and `render_in_parts` are all that the other proofs need to
know about `render`.

```ken
fn shown_from (options : Options) (cursor : Cursor) (octets : Octets) : Octets =
  after_step (render options cursor octets)

fn after_step (step : Step) : Octets =
  match step {
    MkStep emitted next ↦ list_append UInt8 emitted (held_back next)
  }

fn then_shown (options : Options) (step : Step) (rest : Octets) : Octets =
  match step {
    MkStep emitted next ↦ list_append UInt8 emitted (shown_from options next rest)
  }

theorem one_octet_then
      (options : Options) (cursor : Cursor) (x : UInt8) (rest : Octets)
    : Equal Octets
        (then_shown options (render_octet options cursor x) rest)
        (shown_from options cursor (Cons UInt8 x rest)) =
  step_then options (render_octet options cursor x) rest

theorem step_then
      (options : Options) (step : Step) (rest : Octets)
    : Equal Octets (then_shown options step rest) (after_step (render_on options step rest)) =
  match step {
    MkStep emitted next ↦ steps_then emitted (render options next rest)
  }

theorem steps_then
      (emitted : Octets) (later : Step)
    : Equal Octets
        (list_append UInt8 emitted (after_step later))
        (after_step (joined_step emitted later)) =
  match later {
    MkStep more last ↦ in_front emitted more (held_back last)
  }

fn render_on (options : Options) (step : Step) (rest : Octets) : Step =
  match step {
    MkStep emitted next ↦ joined_step emitted (render options next rest)
  }

fn joined_step (emitted : Octets) (later : Step) : Step =
  match later {
    MkStep more last ↦ MkStep (list_append UInt8 emitted more) last
  }

theorem in_front
      (a : Octets) (b : Octets) (c : Octets)
    : Equal Octets
        (list_append UInt8 a (list_append UInt8 b c))
        (list_append UInt8 (list_append UInt8 a b) c) =
  sym
    Octets
    (list_append UInt8 (list_append UInt8 a b) c)
    (list_append UInt8 a (list_append UInt8 b c))
    ((proof assoc for list_append) UInt8 a b c)

theorem render_in_parts
      (options : Options) (some : Octets) (others : Octets)
    : (cursor : Cursor)
      → Equal Octets
        (then_shown options (render options cursor some) others)
        (shown_from options cursor (list_append UInt8 some others)) =
  match some {
    Nil ↦ λcursor. Refl;
    Cons x rest ↦
      λcursor.
        J
          (λwhole _.
            Equal
              Octets
              (then_shown options (render options cursor (Cons UInt8 x rest)) others)
              whole)
          (parts_after
            options
            (render_octet options cursor x)
            rest
            others
            (render_in_parts options rest others))
          (one_octet_then options cursor x (list_append UInt8 rest others))
  }

theorem parts_after
      (options : Options)
      (step : Step)
      (rest : Octets)
      (others : Octets)
      (later : (cursor : Cursor)
        → Equal
        Octets
        (then_shown options (render options cursor rest) others)
        (shown_from options cursor (list_append UInt8 rest others)))
    : Equal Octets
        (then_shown options (render_on options step rest) others)
        (then_shown options step (list_append UInt8 rest others)) =
  match step {
    MkStep emitted next ↦
      J
        (λwhole _.
          Equal
            Octets
            (then_shown options (joined_step emitted (render options next rest)) others)
            (list_append UInt8 emitted whole))
        (joined_then options emitted (render options next rest) others)
        (later next)
  }

theorem joined_then
      (options : Options) (emitted : Octets) (later : Step) (others : Octets)
    : Equal Octets
        (then_shown options (joined_step emitted later) others)
        (list_append UInt8 emitted (then_shown options later others)) =
  match later {
    MkStep more last ↦
      (proof assoc for list_append) UInt8 emitted more (shown_from options last others)
  }
```

The same holds for `visible_step`, by the law `visible_chunked`. `line_from` is
what it gives for a line from any state, with the end of the line.

```ken
fn line_from (mode : VisibleMode) (held : VisibleState) (line : Octets) : Octets =
  closed (visible_step mode held line)

fn closed (step : VisibleStep) : Octets =
  match step {
    MkVisibleStep emitted next ↦ list_append UInt8 emitted (visible_finish next)
  }

fn then_line (mode : VisibleMode) (step : VisibleStep) (line : Octets) : Octets =
  match step {
    MkVisibleStep emitted next ↦ list_append UInt8 emitted (line_from mode next line)
  }

theorem line_in_parts
      (mode : VisibleMode) (held : VisibleState) (some : Octets) (others : Octets)
    : Equal Octets
        (then_line mode (visible_step mode held some) others)
        (line_from mode held (list_append UInt8 some others)) =
  J
    (λstep _. Equal Octets (then_line mode (visible_step mode held some) others) (closed step))
    (step_then_line mode (visible_step mode held some) others)
    (sym
      VisibleStep
      (visible_step mode held (list_append UInt8 some others))
      (two_steps mode (visible_step mode held some) others)
      (visible_chunked mode held some others))

fn two_steps (mode : VisibleMode) (step : VisibleStep) (line : Octets) : VisibleStep =
  match step {
    MkVisibleStep emitted next ↦ joined_visible emitted (visible_step mode next line)
  }

fn joined_visible (emitted : Octets) (later : VisibleStep) : VisibleStep =
  match later {
    MkVisibleStep more last ↦ MkVisibleStep (list_append UInt8 emitted more) last
  }

theorem step_then_line
      (mode : VisibleMode) (step : VisibleStep) (line : Octets)
    : Equal Octets (then_line mode step line) (closed (two_steps mode step line)) =
  match step {
    MkVisibleStep emitted next ↦ closed_joined emitted (visible_step mode next line)
  }

theorem closed_joined
      (emitted : Octets) (later : VisibleStep)
    : Equal Octets
        (list_append UInt8 emitted (closed later))
        (closed (joined_visible emitted later)) =
  match later {
    MkVisibleStep more last ↦ in_front emitted more (visible_finish last)
  }
```

An LF leaves nothing held, by the law `visible_line_feed`. So a line always
begins with a clear state.

```ken
theorem after_newline
      (mode : VisibleMode) (held : VisibleState) (x : UInt8) (newline : IsTrue (is_newline x))
    : Equal VisibleStep
        (MkVisibleStep (line_from mode held (one x)) visible_start)
        (visible_step mode held (one x)) =
  nothing_held (visible_step mode held (one x)) (visible_line_feed mode held x newline)

theorem nothing_held
      (step : VisibleStep)
    : Equal VisibleState (visible_kept step) visible_start
      → Equal VisibleStep (MkVisibleStep (closed step) visible_start) step =
  match step {
    MkVisibleStep emitted next ↦
      λclear.
        J
          (λstate _.
            Equal
              VisibleStep
              (MkVisibleStep (list_append UInt8 emitted (visible_finish state)) visible_start)
              (MkVisibleStep emitted state))
          (J
            (λkept _.
              Equal
                VisibleStep
                (MkVisibleStep (list_append UInt8 emitted (Nil UInt8)) visible_start)
                (MkVisibleStep kept visible_start))
            Refl
            ((proof right_unit for list_append) UInt8 emitted))
          (sym VisibleState next visible_start clear)
  }

fn one (x : UInt8) : Octets = Cons UInt8 x (Nil UInt8)
```

## From octets to lines

The proof goes through the input octet by octet. `Spot` says where the rest
begins: at the start of a line, or inside of one with a CR held or not.
`rest_printed` is what the plain description has for the rest. `Rest` says that
the program agrees with it, for every number and every spot.

```ken
fn Rest (options : Options) (rest : Octets) : Omega =
  (number : Int)
    → (spot : Spot)
    → Equal Octets
    (shown_from options (cursor_at number spot) rest)
    (rest_printed options number spot (split_lines rest))

data Spot = Begins Bool | Inside VisibleState

fn cursor_at (number : Int) (spot : Spot) : Cursor =
  match spot {
    Begins after_blank ↦ MkCursor number (LineStart after_blank) visible_start;
    Inside held ↦ MkCursor number MidLine held
  }

fn rest_printed
      (options : Options) (number : Int) (spot : Spot) (lines : List Octets)
    : Octets =
  match spot {
    Begins after_blank ↦ lines_printed options number after_blank lines;
    Inside held ↦ line_goes_on options number held lines
  }

fn lines_printed
      (options : Options) (number : Int) (after_blank : Bool) (lines : List Octets)
    : Octets =
  match options {
    MkOptions numbering squeeze mode ↦
      numbered_lines numbering mode number (kept_lines squeeze after_blank lines)
  }

fn line_goes_on
      (options : Options) (number : Int) (held : VisibleState) (lines : List Octets)
    : Octets =
  match lines {
    Nil ↦ visible_finish held;
    Cons line more ↦
      list_append
        UInt8
        (line_from (mode_of options) held line)
        (lines_printed options number False more)
  }

fn mode_of (options : Options) : VisibleMode =
  match options {
    MkOptions _ _ mode ↦ mode
  }
```

An octet can end a line or stay in it. `joined_line` is what `split_lines` does
with one octet before the rest.

```ken
fn joined_line (newline : Bool) (x : UInt8) (lines : List Octets) : List Octets =
  match newline {
    True ↦ Cons Octets (one x) lines;
    False ↦
      match lines {
        Nil ↦ Cons Octets (one x) (Nil Octets);
        Cons line more ↦ Cons Octets (Cons UInt8 x line) more
      }
  }

fn moved (number : Int) (place : Place) (step : VisibleStep) : Step =
  match step {
    MkVisibleStep emitted next ↦ MkStep emitted (MkCursor number place next)
  }

theorem ends_line
      (options : Options)
      (rest : Octets)
      (later : Rest options rest)
      (number : Int)
      (blank : Bool)
      (held : VisibleState)
      (x : UInt8)
      (newline : IsTrue (is_newline x))
    : Equal Octets
        (then_shown
          options
          (moved number (LineStart blank) (visible_step (mode_of options) held (one x)))
          rest)
        (list_append
          UInt8
          (line_from (mode_of options) held (one x))
          (lines_printed options number blank (split_lines rest))) =
  let line : Octets =
    line_from (mode_of options) held (one x)
  in
    J
      (λstep _.
        Equal
          Octets
          (then_shown options (moved number (LineStart blank) step) rest)
          (list_append UInt8 line (lines_printed options number blank (split_lines rest))))
      (J
        (λprinted _.
          Equal
            Octets
            (list_append UInt8 line (shown_from options (cursor_at number (Begins blank)) rest))
            (list_append UInt8 line printed))
        Refl
        (later number (Begins blank)))
      (after_newline (mode_of options) held x newline)

theorem stays_in_line
      (options : Options)
      (rest : Octets)
      (later : Rest options rest)
      (number : Int)
      (held : VisibleState)
      (x : UInt8)
    : Equal Octets
        (then_shown
          options
          (moved number MidLine (visible_step (mode_of options) held (one x)))
          rest)
        (line_goes_on options number held (joined_line False x (split_lines rest))) =
  J
    (λprinted _.
      Equal
        Octets
        (then_shown
          options
          (moved number MidLine (visible_step (mode_of options) held (one x)))
          rest)
        printed)
    (step_in_line options rest later number (visible_step (mode_of options) held (one x)))
    (octet_in_line options number held x (split_lines rest))

fn then_lines
      (options : Options) (number : Int) (step : VisibleStep) (lines : List Octets)
    : Octets =
  match lines {
    Nil ↦ closed step;
    Cons line more ↦
      list_append
        UInt8
        (then_line (mode_of options) step line)
        (lines_printed options number False more)
  }

theorem step_in_line
      (options : Options)
      (rest : Octets)
      (later : Rest options rest)
      (number : Int)
      (step : VisibleStep)
    : Equal Octets
        (then_shown options (moved number MidLine step) rest)
        (then_lines options number step (split_lines rest)) =
  match step {
    MkVisibleStep emitted next ↦
      J
        (λprinted _.
          Equal
            Octets
            (list_append
              UInt8
              emitted
              (shown_from options (cursor_at number (Inside next)) rest))
            printed)
        (J
          (λprinted _.
            Equal
              Octets
              (list_append
                UInt8
                emitted
                (shown_from options (cursor_at number (Inside next)) rest))
              (list_append UInt8 emitted printed))
          Refl
          (later number (Inside next)))
        (in_front_of_lines options number emitted next (split_lines rest))
  }

theorem in_front_of_lines
      (options : Options)
      (number : Int)
      (emitted : Octets)
      (next : VisibleState)
      (lines : List Octets)
    : Equal Octets
        (list_append UInt8 emitted (line_goes_on options number next lines))
        (then_lines options number (MkVisibleStep emitted next) lines) =
  match lines {
    Nil ↦ Refl;
    Cons line more ↦
      in_front
        emitted
        (line_from (mode_of options) next line)
        (lines_printed options number False more)
  }

theorem octet_in_line
      (options : Options) (number : Int) (held : VisibleState) (x : UInt8) (lines : List Octets)
    : Equal Octets
        (then_lines options number (visible_step (mode_of options) held (one x)) lines)
        (line_goes_on options number held (joined_line False x lines)) =
  match lines {
    Nil ↦ no_more_lines options number (line_from (mode_of options) held (one x));
    Cons line more ↦
      J
        (λprinted _.
          Equal
            Octets
            (then_lines
              options
              number
              (visible_step (mode_of options) held (one x))
              (Cons Octets line more))
            (list_append UInt8 printed (lines_printed options number False more)))
        Refl
        (line_in_parts (mode_of options) held (one x) line)
  }

theorem no_more_lines
      (options : Options) (number : Int) (octets : Octets)
    : Equal Octets octets
        (list_append UInt8 octets (lines_printed options number False (Nil Octets))) =
  match options {
    MkOptions _ _ _ ↦ nothing_behind octets
  }

theorem nothing_behind
      (octets : Octets)
    : Equal Octets octets (list_append UInt8 octets (Nil UInt8)) =
  sym
    Octets
    (list_append UInt8 octets (Nil UInt8))
    octets
    ((proof right_unit for list_append) UInt8 octets)
```

The first octet of a line may have a number before it. The line gets the same
number.

```ken
fn if_numbered (counted : Bool) (number : Int) (printed : Int → Octets) : Octets =
  match counted {
    False ↦ printed number;
    True ↦ list_append UInt8 (label number) (printed (add_int number (1 : Int)))
  }

fn if_labelled (counted : Bool) (number : Int) (step : Int → Step) : Step =
  match counted {
    False ↦ step number;
    True ↦ labelled number (step (add_int number (1 : Int)))
  }

theorem number_first
      (options : Options)
      (rest : Octets)
      (counted : Bool)
      (number : Int)
      (step : Int → Step)
      (printed : Int → Octets)
      (each : (n : Int) → Equal Octets (then_shown options (step n) rest) (printed n))
    : Equal Octets
        (then_shown options (if_labelled counted number step) rest)
        (if_numbered counted number printed) =
  match counted {
    False ↦ each number;
    True ↦
      J
        (λlater _.
          Equal
            Octets
            (then_shown options (labelled number (step (add_int number (1 : Int)))) rest)
            (list_append UInt8 (label number) later))
        (label_then options number (step (add_int number (1 : Int))) rest)
        (each (add_int number (1 : Int)))
  }

theorem label_then
      (options : Options) (number : Int) (step : Step) (rest : Octets)
    : Equal Octets
        (then_shown options (labelled number step) rest)
        (list_append UInt8 (label number) (then_shown options step rest)) =
  match step {
    MkStep emitted next ↦
      (proof assoc for list_append) UInt8 (label number) emitted (shown_from options next rest)
  }
```

At the start of a line an LF is a blank line, which is dropped or written.

```ken
fn drops (options : Options) (after_blank : Bool) (blank : Bool) : Bool =
  match options {
    MkOptions _ squeeze _ ↦ bool_and squeeze (bool_and after_blank blank)
  }

fn dropped_or_printed
      (options : Options)
      (number : Int)
      (dropped : Bool)
      (blank : Bool)
      (line : Octets)
      (more : List Octets)
    : Octets =
  match dropped {
    True ↦ lines_printed options number True more;
    False ↦
      if_numbered
        (gets_number (numbering_of options) blank)
        number
        (λn.
          list_append
            UInt8
            (visible_list (mode_of options) line)
            (lines_printed options n blank more))
  }

fn numbering_of (options : Options) : Numbering =
  match options {
    MkOptions numbering _ _ ↦ numbering
  }

theorem first_line
      (options : Options)
      (number : Int)
      (after_blank : Bool)
      (line : Octets)
      (more : List Octets)
    : Equal Octets
        (dropped_or_printed
          options
          number
          (drops options after_blank (is_blank line))
          (is_blank line)
          line
          more)
        (lines_printed options number after_blank (Cons Octets line more)) =
  match options {
    MkOptions numbering squeeze mode ↦
      first_kept
        numbering
        squeeze
        mode
        number
        (bool_and squeeze (bool_and after_blank (is_blank line)))
        line
        more
  }

theorem first_kept
      (numbering : Numbering)
      (squeeze : Bool)
      (mode : VisibleMode)
      (number : Int)
      (dropped : Bool)
      (line : Octets)
      (more : List Octets)
    : Equal Octets
        (dropped_or_printed
          (MkOptions numbering squeeze mode)
          number
          dropped
          (is_blank line)
          line
          more)
        (numbered_lines numbering mode number (kept_first squeeze dropped line more)) =
  match dropped {
    True ↦ Refl;
    False ↦ Refl
  }

fn kept_first
      (squeeze : Bool) (dropped : Bool) (line : Octets) (more : List Octets)
    : List Octets =
  match dropped {
    True ↦ kept_lines squeeze True more;
    False ↦ Cons Octets line (kept_lines squeeze (is_blank line) more)
  }

theorem blank_at_start
      (options : Options)
      (rest : Octets)
      (later : Rest options rest)
      (number : Int)
      (after_blank : Bool)
      (x : UInt8)
      (newline : IsTrue (is_newline x))
    : Equal Octets
        (then_shown options (start_octet options number after_blank visible_start x True) rest)
        (lines_printed options number after_blank (Cons Octets (one x) (split_lines rest))) =
  J
    (λprinted _.
      Equal
        Octets
        (then_shown options (start_octet options number after_blank visible_start x True) rest)
        printed)
    (J
      (λblank _.
        Equal
          Octets
          (then_shown
            options
            (start_octet options number after_blank visible_start x True)
            rest)
          (dropped_or_printed
            options
            number
            (drops options after_blank blank)
            blank
            (one x)
            (split_lines rest)))
      (blank_line_is options rest number after_blank x newline later)
      (sym Bool (is_newline x) True newline))
    (first_line options number after_blank (one x) (split_lines rest))

fn start_octet
      (options : Options)
      (number : Int)
      (after_blank : Bool)
      (held : VisibleState)
      (x : UInt8)
      (newline : Bool)
    : Step =
  match options {
    MkOptions numbering squeeze mode ↦
      match newline {
        False ↦ numbered (counts_text numbering) mode number held x;
        True ↦
          match bool_and squeeze after_blank {
            True ↦ MkStep (Nil UInt8) (MkCursor number (LineStart after_blank) held);
            False ↦ blank_line (counts_blank numbering) mode number held x
          }
      }
  }

theorem blank_line_is
      (options : Options)
      (rest : Octets)
      (number : Int)
      (after_blank : Bool)
      (x : UInt8)
      (newline : IsTrue (is_newline x))
    : Rest options rest
      → Equal Octets
        (then_shown options (start_octet options number after_blank visible_start x True) rest)
        (dropped_or_printed
          options
          number
          (drops options after_blank True)
          True
          (one x)
          (split_lines rest)) =
  match options {
    MkOptions numbering squeeze mode ↦
      match squeeze {
        False ↦ λlater. blank_printed numbering False mode rest later number x newline;
        True ↦
          match after_blank {
            True ↦ λlater. later number (Begins True);
            False ↦ λlater. blank_printed numbering True mode rest later number x newline
          }
      }
  }

theorem blank_printed
      (numbering : Numbering)
      (squeeze : Bool)
      (mode : VisibleMode)
      (rest : Octets)
      (later : Rest (MkOptions numbering squeeze mode) rest)
      (number : Int)
      (x : UInt8)
      (newline : IsTrue (is_newline x))
    : Equal Octets
        (then_shown
          (MkOptions numbering squeeze mode)
          (blank_line (counts_blank numbering) mode number visible_start x)
          rest)
        (dropped_or_printed
          (MkOptions numbering squeeze mode)
          number
          False
          True
          (one x)
          (split_lines rest)) =
  number_first
    (MkOptions numbering squeeze mode)
    rest
    (counts_blank numbering)
    number
    (λn. shown mode n (LineStart True) visible_start x)
    (λn.
      list_append
        UInt8
        (visible_list mode (one x))
        (lines_printed (MkOptions numbering squeeze mode) n True (split_lines rest)))
    (λn. ends_line (MkOptions numbering squeeze mode) rest later n True visible_start x newline)
```

Any other octet begins a line that is always written.

```ken
theorem text_at_start
      (options : Options)
      (rest : Octets)
      (number : Int)
      (after_blank : Bool)
      (x : UInt8)
      (text : Equal Bool False (is_newline x))
    : Rest options rest
      → Equal Octets
        (then_shown options (start_octet options number after_blank visible_start x False) rest)
        (lines_printed options number after_blank (joined_line False x (split_lines rest))) =
  λlater.
    J
      (λprinted _.
        Equal
          Octets
          (then_shown
            options
            (start_octet options number after_blank visible_start x False)
            rest)
          printed)
      (text_line_is options rest number after_blank x later)
      (text_lines options number after_blank x (split_lines rest) text)

fn text_printed (options : Options) (number : Int) (lines : List Octets) : Octets =
  if_numbered
    (counts_text (numbering_of options))
    number
    (λn. line_goes_on options n visible_start lines)

theorem text_line_is
      (options : Options) (rest : Octets) (number : Int) (after_blank : Bool) (x : UInt8)
    : Rest options rest
      → Equal Octets
        (then_shown options (start_octet options number after_blank visible_start x False) rest)
        (text_printed options number (joined_line False x (split_lines rest))) =
  match options {
    MkOptions numbering squeeze mode ↦
      λlater.
        number_first
          (MkOptions numbering squeeze mode)
          rest
          (counts_text numbering)
          number
          (λn. shown mode n MidLine visible_start x)
          (λn.
            line_goes_on
              (MkOptions numbering squeeze mode)
              n
              visible_start
              (joined_line False x (split_lines rest)))
          (λn. stays_in_line (MkOptions numbering squeeze mode) rest later n visible_start x)
  }

theorem text_lines
      (options : Options)
      (number : Int)
      (after_blank : Bool)
      (x : UInt8)
      (lines : List Octets)
      (text : Equal Bool False (is_newline x))
    : Equal Octets
        (text_printed options number (joined_line False x lines))
        (lines_printed options number after_blank (joined_line False x lines)) =
  match lines {
    Nil ↦ text_line options number after_blank (one x) (Nil Octets) text;
    Cons line more ↦ text_line options number after_blank (Cons UInt8 x line) more text
  }

theorem text_line
      (options : Options)
      (number : Int)
      (after_blank : Bool)
      (line : Octets)
      (more : List Octets)
      (text : Equal Bool False (is_blank line))
    : Equal Octets
        (text_printed options number (Cons Octets line more))
        (lines_printed options number after_blank (Cons Octets line more)) =
  J
    (λprinted _. Equal Octets (text_printed options number (Cons Octets line more)) printed)
    (J
      (λblank _.
        Equal
          Octets
          (text_printed options number (Cons Octets line more))
          (dropped_or_printed options number (drops options after_blank blank) blank line more))
      (text_kept options number after_blank line more)
      text)
    (first_line options number after_blank line more)

theorem text_kept
      (options : Options)
      (number : Int)
      (after_blank : Bool)
      (line : Octets)
      (more : List Octets)
    : Equal Octets
        (text_printed options number (Cons Octets line more))
        (dropped_or_printed options number (drops options after_blank False) False line more) =
  match options {
    MkOptions _ squeeze _ ↦
      match squeeze {
        False ↦ Refl;
        True ↦
          match after_blank {
            True ↦ Refl;
            False ↦ Refl
          }
      }
  }
```

Together they give the step for any octet, and by induction the whole input.

```ken
theorem render_line_by_line
      (options : Options) (octets : Octets)
    : Equal Octets
        (shown_from options beginning octets)
        (line_by_line options (split_lines octets)) =
  match options {
    MkOptions numbering squeeze mode ↦
      rest_is_printed (MkOptions numbering squeeze mode) octets (1 : Int) (Begins False)
  }

theorem rest_is_printed (options : Options) (octets : Octets) : Rest options octets =
  match octets {
    Nil ↦ nothing_left options;
    Cons x rest ↦
      λnumber spot.
        J
          (λshown _.
            Equal
              Octets
              shown
              (rest_printed options number spot (split_lines (Cons UInt8 x rest))))
          (any_octet options rest number spot x (rest_is_printed options rest))
          (one_octet_then options (cursor_at number spot) x rest)
  }

theorem nothing_left
      (options : Options) (number : Int) (spot : Spot)
    : Equal Octets
        (shown_from options (cursor_at number spot) (Nil UInt8))
        (rest_printed options number spot (split_lines (Nil UInt8))) =
  match options {
    MkOptions _ _ _ ↦
      match spot {
        Begins _ ↦ Proved;
        Inside _ ↦ Refl
      }
  }

theorem any_octet
      (options : Options) (rest : Octets) (number : Int) (spot : Spot) (x : UInt8)
    : Rest options rest
      → Equal Octets
        (then_shown options (render_octet options (cursor_at number spot) x) rest)
        (rest_printed options number spot (split_lines (Cons UInt8 x rest))) =
  match options {
    MkOptions numbering squeeze mode ↦
      match spot {
        Begins after_blank ↦
          λlater.
            octet_at_start
              (MkOptions numbering squeeze mode)
              rest
              later
              number
              after_blank
              x
              (is_newline x)
              Refl;
        Inside held ↦
          λlater.
            octet_inside
              (MkOptions numbering squeeze mode)
              rest
              later
              number
              held
              x
              (is_newline x)
              Refl
      }
  }

theorem octet_at_start
      (options : Options)
      (rest : Octets)
      (later : Rest options rest)
      (number : Int)
      (after_blank : Bool)
      (x : UInt8)
      (newline : Bool)
    : Equal Bool newline (is_newline x)
      → Equal Octets
        (then_shown
          options
          (start_octet options number after_blank visible_start x newline)
          rest)
        (lines_printed options number after_blank (joined_line newline x (split_lines rest))) =
  match newline {
    True ↦
      λis_so.
        blank_at_start
          options
          rest
          later
          number
          after_blank
          x
          (sym Bool True (is_newline x) is_so);
    False ↦ λis_so. text_at_start options rest number after_blank x is_so later
  }

theorem octet_inside
      (options : Options)
      (rest : Octets)
      (later : Rest options rest)
      (number : Int)
      (held : VisibleState)
      (x : UInt8)
      (newline : Bool)
    : Equal Bool newline (is_newline x)
      → Equal Octets
        (then_shown
          options
          (moved number (place_after newline) (visible_step (mode_of options) held (one x)))
          rest)
        (line_goes_on options number held (joined_line newline x (split_lines rest))) =
  match newline {
    True ↦
      λis_so.
        ends_line options rest later number False held x (sym Bool True (is_newline x) is_so);
    False ↦ λ_. stays_in_line options rest later number held x
  }

fn place_after (newline : Bool) : Place =
  match newline {
    True ↦ LineStart False;
    False ↦ MidLine
  }
```

## From pieces to the input

`pieces_give` is the step from the pieces to the input, for anything that is
given by the cursor and the rest: it has to agree at the end, and for one piece
before any rest. The two lemmas behind it are this step for `render` and for
`visible_step`.

```ken
theorem pieces_give
      (options : Options)
      (given : Cursor → Octets → Octets)
      (at_end : (cursor : Cursor) → Equal Octets (held_back cursor) (given cursor (Nil UInt8)))
      (at_piece : (cursor : Cursor)
        → (piece : Bytes)
        → (rest : Octets)
        → Equal
        Octets
        (then_given given (chunk_rendered options cursor piece) rest)
        (given cursor (list_append UInt8 (bytes_to_list piece) rest)))
      (pieces : List Bytes)
    : (cursor : Cursor)
      → Equal Octets (printed_from options cursor pieces) (given cursor (input_of pieces)) =
  match pieces {
    Nil ↦ at_end;
    Cons piece more ↦
      λcursor.
        J
          (λwhole _.
            Equal Octets (then_pieces options (chunk_rendered options cursor piece) more) whole)
          (piece_then
            options
            given
            (chunk_rendered options cursor piece)
            more
            (pieces_give options given at_end at_piece more))
          (at_piece cursor piece (input_of more))
  }

fn then_given
      (given : Cursor → Octets → Octets) (rendered : Rendered) (rest : Octets)
    : Octets =
  match rendered {
    MkRendered output next ↦ list_append UInt8 (bytes_to_list output) (given next rest)
  }

fn then_pieces (options : Options) (rendered : Rendered) (more : List Bytes) : Octets =
  match rendered {
    MkRendered output next ↦
      list_append UInt8 (bytes_to_list output) (printed_from options next more)
  }

theorem piece_then
      (options : Options)
      (given : Cursor → Octets → Octets)
      (rendered : Rendered)
      (more : List Bytes)
      (later : (cursor : Cursor)
        → Equal
        Octets
        (printed_from options cursor more)
        (given cursor (input_of more)))
    : Equal Octets
        (then_pieces options rendered more)
        (then_given given rendered (input_of more)) =
  match rendered {
    MkRendered output next ↦
      J
        (λrest _.
          Equal
            Octets
            (list_append UInt8 (bytes_to_list output) (printed_from options next more))
            (list_append UInt8 (bytes_to_list output) rest))
        Refl
        (later next)
  }

theorem through_render
      (options : Options) (cursor : Cursor) (piece : Bytes) (rest : Octets)
    : Equal Octets
        (then_given
          (shown_from options)
          (as_rendered (render options cursor (bytes_to_list piece)))
          rest)
        (shown_from options cursor (list_append UInt8 (bytes_to_list piece) rest)) =
  J
    (λwhole _.
      Equal
        Octets
        (then_given
          (shown_from options)
          (as_rendered (render options cursor (bytes_to_list piece)))
          rest)
        whole)
    (rendered_then options (render options cursor (bytes_to_list piece)) rest)
    (render_in_parts options (bytes_to_list piece) rest cursor)

fn as_rendered (step : Step) : Rendered =
  match step {
    MkStep emitted next ↦ MkRendered (list_to_bytes emitted) next
  }

theorem rendered_then
      (options : Options) (step : Step) (rest : Octets)
    : Equal Octets
        (then_given (shown_from options) (as_rendered step) rest)
        (then_shown options step rest) =
  match step {
    MkStep emitted next ↦ as_bytes emitted (shown_from options next rest)
  }

theorem as_bytes
      (emitted : Octets) (rest : Octets)
    : Equal Octets
        (list_append UInt8 (bytes_to_list (list_to_bytes emitted)) rest)
        (list_append UInt8 emitted rest) =
  J
    (λoctets _.
      Equal
        Octets
        (list_append UInt8 (bytes_to_list (list_to_bytes emitted)) rest)
        (list_append UInt8 octets rest))
    Refl
    (list_bytes_roundtrip emitted)

fn line_at (mode : VisibleMode) (cursor : Cursor) (octets : Octets) : Octets =
  match cursor {
    MkCursor _ _ held ↦ line_from mode held octets
  }

theorem through_visible
      (mode : VisibleMode) (cursor : Cursor) (piece : Bytes) (rest : Octets)
    : Equal Octets
        (then_given (line_at mode) (without_lines mode cursor (bytes_to_list piece)) rest)
        (line_at mode cursor (list_append UInt8 (bytes_to_list piece) rest)) =
  match cursor {
    MkCursor number place held ↦
      J
        (λwhole _.
          Equal
            Octets
            (then_given
              (line_at mode)
              (as_visible number place (visible_step mode held (bytes_to_list piece)))
              rest)
            whole)
        (visible_then mode number place (visible_step mode held (bytes_to_list piece)) rest)
        (line_in_parts mode held (bytes_to_list piece) rest)
  }

fn as_visible (number : Int) (place : Place) (step : VisibleStep) : Rendered =
  match step {
    MkVisibleStep emitted next ↦ MkRendered (list_to_bytes emitted) (MkCursor number place next)
  }

theorem visible_then
      (mode : VisibleMode) (number : Int) (place : Place) (step : VisibleStep) (rest : Octets)
    : Equal Octets
        (then_given (line_at mode) (as_visible number place step) rest)
        (then_line mode step rest) =
  match step {
    MkVisibleStep emitted next ↦ as_bytes emitted (line_from mode next rest)
  }

theorem end_of_line
      (mode : VisibleMode) (cursor : Cursor)
    : Equal Octets (held_back cursor) (line_at mode cursor (Nil UInt8)) =
  match cursor {
    MkCursor _ _ _ ↦ Refl
  }
```

Without a line option a chunk goes through one `visible_step`, or is written as
it is. `render` would give the same.

```ken
theorem by_octets
      (options : Options)
      (pieces : List Bytes)
      (at_piece : (cursor : Cursor)
        → (piece : Bytes)
        → (rest : Octets)
        → Equal
        Octets
        (then_given (shown_from options) (chunk_rendered options cursor piece) rest)
        (shown_from options cursor (list_append UInt8 (bytes_to_list piece) rest)))
    : Equal Octets
        (printed options pieces)
        (line_by_line options (split_lines (input_of pieces))) =
  J
    (λlines _. Equal Octets (printed options pieces) lines)
    (pieces_give options (shown_from options) (λcursor. Refl) at_piece pieces beginning)
    (render_line_by_line options (input_of pieces))

theorem by_visible
      (mode : VisibleMode) (pieces : List Bytes)
    : Equal Octets
        (printed (unnumbered mode) pieces)
        (line_by_line (unnumbered mode) (split_lines (input_of pieces))) =
  J
    (λlines _. Equal Octets (printed (unnumbered mode) pieces) lines)
    (J
      (λshown _. Equal Octets (printed (unnumbered mode) pieces) shown)
      (any_mode mode pieces)
      (visible_is_render mode (input_of pieces) beginning))
    (render_line_by_line (unnumbered mode) (input_of pieces))

theorem any_mode
      (mode : VisibleMode) (pieces : List Bytes)
    : Equal Octets (printed (unnumbered mode) pieces) (visible_list mode (input_of pieces)) =
  match mode {
    MkVisibleMode v tab ends ↦
      match v {
        True ↦
          by_line
            (MkVisibleMode True tab ends)
            pieces
            (through_visible (MkVisibleMode True tab ends));
        False ↦
          match tab {
            True ↦
              by_line
                (MkVisibleMode False True ends)
                pieces
                (through_visible (MkVisibleMode False True ends));
            False ↦
              match ends {
                True ↦
                  by_line
                    (MkVisibleMode False False True)
                    pieces
                    (through_visible (MkVisibleMode False False True));
                False ↦ without_marks pieces
              }
          }
      }
  }

theorem by_line
      (mode : VisibleMode)
      (pieces : List Bytes)
      (at_piece : (cursor : Cursor)
        → (piece : Bytes)
        → (rest : Octets)
        → Equal
        Octets
        (then_given (line_at mode) (chunk_rendered (unnumbered mode) cursor piece) rest)
        (line_at mode cursor (list_append UInt8 (bytes_to_list piece) rest)))
    : Equal Octets (printed (unnumbered mode) pieces) (visible_list mode (input_of pieces)) =
  pieces_give (unnumbered mode) (line_at mode) (end_of_line mode) at_piece pieces beginning

theorem without_marks
      (pieces : List Bytes)
    : Equal Octets (printed plain pieces) (visible_list visible_off (input_of pieces)) =
  trans
    Octets
    (printed plain pieces)
    (input_of pieces)
    (visible_list visible_off (input_of pieces))
    (plain_copies pieces)
    (sym
      Octets
      (visible_list visible_off (input_of pieces))
      (input_of pieces)
      (visible_all_off (input_of pieces)))

theorem visible_is_render
      (mode : VisibleMode) (octets : Octets)
    : (cursor : Cursor)
      → Equal Octets (line_at mode cursor octets) (shown_from (unnumbered mode) cursor octets) =
  match octets {
    Nil ↦ end_either_way mode;
    Cons x rest ↦
      λcursor.
        J
          (λshown _. Equal Octets (line_at mode cursor (Cons UInt8 x rest)) shown)
          (octet_either_way mode rest (visible_is_render mode rest) cursor x)
          (one_octet_then (unnumbered mode) cursor x rest)
  }

theorem end_either_way
      (mode : VisibleMode) (cursor : Cursor)
    : Equal Octets
        (line_at mode cursor (Nil UInt8))
        (shown_from (unnumbered mode) cursor (Nil UInt8)) =
  match cursor {
    MkCursor _ _ _ ↦ Refl
  }

fn Either (mode : VisibleMode) (rest : Octets) : Omega =
  (cursor : Cursor)
    → Equal Octets
    (line_at mode cursor rest)
    (shown_from (unnumbered mode) cursor rest)

theorem octet_either_way
      (mode : VisibleMode)
      (rest : Octets)
      (later : Either mode rest)
      (cursor : Cursor)
      (x : UInt8)
    : Equal Octets
        (line_at mode cursor (Cons UInt8 x rest))
        (then_shown (unnumbered mode) (render_octet (unnumbered mode) cursor x) rest) =
  match cursor {
    MkCursor number place held ↦
      J
        (λline _.
          Equal
            Octets
            line
            (then_shown
              (unnumbered mode)
              (render_octet (unnumbered mode) (MkCursor number place held) x)
              rest))
        (place_either_way mode rest later number place held x (is_newline x) Refl)
        (line_in_parts mode held (one x) rest)
  }

theorem place_either_way
      (mode : VisibleMode)
      (rest : Octets)
      (later : Either mode rest)
      (number : Int)
      (place : Place)
      (held : VisibleState)
      (x : UInt8)
      (newline : Bool)
    : Equal Bool newline (is_newline x)
      → Equal Octets
        (then_line mode (visible_step mode held (one x)) rest)
        (then_shown
          (unnumbered mode)
          (render_octet (unnumbered mode) (MkCursor number place held) x)
          rest) =
  match place {
    MidLine ↦
      λ_.
        moved_either_way
          mode
          rest
          later
          number
          (after_octet x)
          (visible_step mode held (one x));
    LineStart after_blank ↦
      λis_so.
        J
          (λfound _.
            Equal
              Octets
              (then_line mode (visible_step mode held (one x)) rest)
              (then_shown
                (unnumbered mode)
                (start_octet (unnumbered mode) number after_blank held x found)
                rest))
          (start_either_way mode rest later number after_blank held x newline)
          is_so
  }

theorem start_either_way
      (mode : VisibleMode)
      (rest : Octets)
      (later : Either mode rest)
      (number : Int)
      (after_blank : Bool)
      (held : VisibleState)
      (x : UInt8)
      (newline : Bool)
    : Equal Octets
        (then_line mode (visible_step mode held (one x)) rest)
        (then_shown
          (unnumbered mode)
          (start_octet (unnumbered mode) number after_blank held x newline)
          rest) =
  match newline {
    True ↦
      moved_either_way mode rest later number (LineStart True) (visible_step mode held (one x));
    False ↦ moved_either_way mode rest later number MidLine (visible_step mode held (one x))
  }

theorem moved_either_way
      (mode : VisibleMode)
      (rest : Octets)
      (later : Either mode rest)
      (number : Int)
      (place : Place)
      (step : VisibleStep)
    : Equal Octets
        (then_line mode step rest)
        (then_shown (unnumbered mode) (moved number place step) rest) =
  match step {
    MkVisibleStep emitted next ↦
      J
        (λshown _.
          Equal
            Octets
            (list_append UInt8 emitted (line_from mode next rest))
            (list_append UInt8 emitted shown))
        Refl
        (later (MkCursor number place next))
  }

fn unnumbered (mode : VisibleMode) : Options = MkOptions Unnumbered False mode
```

## Numbers and blank lines

With `-n` every line counts, blank or not. After `-s` a blank line is never
followed by another.

```ken
theorem every_line_counts
      (mode : VisibleMode) (lines : List Octets)
    : (number : Int)
      → (after_blank : Bool)
      → Equal Octets
        (lines_printed (MkOptions EveryLine False mode) number after_blank lines)
        (with_numbers number (map Octets Octets (visible_list mode) lines)) =
  match lines {
    Nil ↦ λnumber after_blank. Proved;
    Cons line more ↦
      λnumber after_blank.
        cong
          Octets
          Octets
          (lines_printed
            (MkOptions EveryLine False mode)
            (add_int number (1 : Int))
            (is_blank line)
            more)
          (with_numbers (add_int number (1 : Int)) (map Octets Octets (visible_list mode) more))
          (λrest.
            list_append UInt8 (label number) (list_append UInt8 (visible_list mode line) rest))
          (every_line_counts mode more (add_int number (1 : Int)) (is_blank line))
  }

theorem kept_apart
      (lines : List Octets)
    : (after_blank : Bool)
      → IsTrue (no_blank_pair after_blank (kept_lines True after_blank lines)) =
  match lines {
    Nil ↦ λafter_blank. Proved;
    Cons line more ↦
      λafter_blank.
        match after_blank {
          False ↦ kept_apart more (is_blank line);
          True ↦ apart_from_blank line more (is_blank line) Refl (kept_apart more)
        }
  }

theorem apart_from_blank
      (line : Octets) (more : List Octets) (blank : Bool)
    : Equal Bool blank (is_blank line)
      → ((after_blank : Bool)
          → IsTrue
          (no_blank_pair after_blank (kept_lines True after_blank more)))
      → IsTrue (no_blank_pair True (kept_first True (is_blank line) line more)) =
  match blank {
    True ↦
      λis_so later.
        J
          (λdropped _. IsTrue (no_blank_pair True (kept_first True dropped line more)))
          (later True)
          is_so;
    False ↦
      λis_so later.
        J
          (λdropped _. IsTrue (no_blank_pair True (kept_first True dropped line more)))
          (J (λfound _. IsTrue (no_second_blank found more)) (later False) is_so)
          is_so
  }

fn no_second_blank (blank : Bool) (more : List Octets) : Bool =
  match blank {
    True ↦ False;
    False ↦ no_blank_pair blank (kept_lines True blank more)
  }
```

The lines that `-s` keeps are found again when its output is split. That is so
for a whole list of lines, and for a first line before such a list. Each needs
the other.

```ken
theorem kept_lines_come_back
      (pieces : List Bytes)
    : Equal
        (List Octets)
        (kept_lines True False (split_lines (input_of pieces)))
        (split_lines (printed squeezes pieces)) =
  J
    (λoutput _.
      Equal
        (List Octets)
        (kept_lines True False (split_lines (input_of pieces)))
        (split_lines output))
    (split_again (input_of pieces) WholeList False)
  (J (λoutput _. Equal Octets output (printed squeezes pieces)) (is_printed squeezes pieces)
  (plain_lines first_number (kept_lines True False (split_lines (input_of pieces)))))

theorem plain_lines
      (number : Int) (lines : List Octets)
    : Equal Octets
        (numbered_lines Unnumbered visible_off number lines)
        (list_concat UInt8 lines) =
  match lines {
    Nil ↦ Proved;
    Cons line more ↦
      J
        (λrest _.
          Equal
            Octets
            (numbered_lines Unnumbered visible_off number (Cons Octets line more))
            (list_append UInt8 line rest))
        (J
          (λshown_line _.
            Equal
              Octets
              (numbered_lines Unnumbered visible_off number (Cons Octets line more))
              (list_append
                UInt8
                shown_line
                (numbered_lines Unnumbered visible_off number more)))
          Refl
          (visible_all_off line))
        (plain_lines number more)
  }

data Part = WholeList | FirstLine

fn SplitAgain (part : Part) (lines : List Octets) : Omega =
  match part {
    WholeList ↦ (after_blank : Bool) → ComesBack (kept_lines True after_blank lines);
    FirstLine ↦
      match lines {
        Nil ↦ Top;
        Cons line more ↦
          (after_blank : Bool) → ComesBack (Cons Octets line (kept_lines True after_blank more))
      }
  }

fn ComesBack (lines : List Octets) : Omega =
  Equal (List Octets) lines (split_lines (list_concat UInt8 lines))

theorem split_again (octets : Octets) : (part : Part) → SplitAgain part (split_lines octets) =
  match octets {
    Nil ↦ nothing_to_split;
    Cons x rest ↦ split_one_more x (is_newline x) (split_lines rest) Refl (split_again rest)
  }

theorem nothing_to_split (part : Part) : SplitAgain part (Nil Octets) =
  match part {
    WholeList ↦ λafter_blank. Proved;
    FirstLine ↦ Proved
  }

theorem split_one_more
      (x : UInt8)
      (newline : Bool)
      (lines : List Octets)
      (is_so : Equal Bool newline (is_newline x))
      (later : (part : Part) → SplitAgain part lines)
      (part : Part)
    : SplitAgain part (joined_line newline x lines) =
  match part {
    FirstLine ↦ first_again x newline lines is_so later;
    WholeList ↦
      whole_again x newline lines is_so later (first_again x newline lines is_so later)
  }

theorem split_first
      (x : UInt8) (newline : Bool) (is_so : Equal Bool newline (is_newline x)) (octets : Octets)
    : Equal
        (List Octets)
        (joined_line newline x (split_lines octets))
        (split_lines (Cons UInt8 x octets)) =
  J
    (λfound _.
      Equal
        (List Octets)
        (joined_line newline x (split_lines octets))
        (joined_line found x (split_lines octets)))
    Refl
    is_so

theorem first_again
      (x : UInt8) (newline : Bool) (lines : List Octets)
    : Equal Bool newline (is_newline x)
      → ((part : Part) → SplitAgain part lines)
      → SplitAgain FirstLine (joined_line newline x lines) =
  match newline {
    True ↦
      λis_so later after_blank.
        J
          (λoctets _.
            Equal
              (List Octets)
              (Cons Octets (one x) (kept_lines True after_blank lines))
              octets)
          (J
            (λagain _.
              Equal
                (List Octets)
                (Cons Octets (one x) (kept_lines True after_blank lines))
                (Cons Octets (one x) again))
            Refl
            (later WholeList after_blank))
          (split_first x True is_so (list_concat UInt8 (kept_lines True after_blank lines)));
    False ↦
      match lines {
        Nil ↦ λis_so later after_blank. split_first x False is_so (Nil UInt8);
        Cons line more ↦
          λis_so later after_blank.
            J
              (λoctets _.
                Equal
                  (List Octets)
                  (joined_line False x (Cons Octets line (kept_lines True after_blank more)))
                  octets)
              (J
                (λagain _.
                  Equal
                    (List Octets)
                    (joined_line False x (Cons Octets line (kept_lines True after_blank more)))
                    (joined_line False x again))
                Refl
                (later FirstLine after_blank))
              (split_first
                x
                False
                is_so
                (list_concat UInt8 (Cons Octets line (kept_lines True after_blank more))))
      }
  }

theorem whole_again
      (x : UInt8) (newline : Bool) (lines : List Octets)
    : Equal Bool newline (is_newline x)
      → ((part : Part) → SplitAgain part lines)
      → SplitAgain FirstLine (joined_line newline x lines)
      → SplitAgain WholeList (joined_line newline x lines) =
  match newline {
    True ↦
      λis_so later first after_blank.
        whole_or_rest
          (one x)
          lines
          first
          (later WholeList True)
          (bool_and after_blank (is_blank (one x)));
    False ↦
      match lines {
        Nil ↦
          λis_so later first after_blank.
            J
              (λblank _.
                ComesBack (kept_first True (bool_and after_blank blank) (one x) (Nil Octets)))
              (not_dropped after_blank (one x) (Nil Octets) (first (is_blank (one x))))
              is_so;
        Cons line more ↦
          λis_so later first after_blank.
            J
              (λblank _.
                ComesBack
                  (kept_first True (bool_and after_blank blank) (Cons UInt8 x line) more))
              (not_dropped
                after_blank
                (Cons UInt8 x line)
                more
                (first (is_blank (Cons UInt8 x line))))
              is_so
      }
  }

theorem whole_or_rest
      (line : Octets)
      (more : List Octets)
      (first : (after_blank : Bool)
        → ComesBack
        (Cons Octets line (kept_lines True after_blank more)))
      (rest : ComesBack (kept_lines True True more))
      (dropped : Bool)
    : ComesBack (kept_first True dropped line more) =
  match dropped {
    True ↦ rest;
    False ↦ first (is_blank line)
  }

theorem not_dropped
      (after_blank : Bool)
      (line : Octets)
      (more : List Octets)
      (whole : ComesBack (kept_first True False line more))
    : ComesBack (kept_first True (bool_and after_blank False) line more) =
  match after_blank {
    True ↦ whole;
    False ↦ whole
  }
```

## Octets that can be seen

A line is shown by `visible_under_v`. A number consists of spaces, digits and a
TAB.

```ken
theorem lines_visible
      (options : Options)
      (each : (line : Octets)
        → IsTrue
        (all_octets is_octet line)
        → IsTrue
        (all_octets (is_visible False) (visible_list (mode_of options) line)))
      (lines : List Octets)
    : (number : Int)
      → (after_blank : Bool)
      → IsTrue (all_lines is_octet lines)
      → IsTrue
        (all_octets (is_visible False) (lines_printed options number after_blank lines)) =
  match lines {
    Nil ↦ λnumber after_blank _. no_line_visible options number after_blank;
    Cons line more ↦
      λnumber after_blank known.
        J
          (λoutput _. IsTrue (all_octets (is_visible False) output))
          (first_visible
            options
            number
            (drops options after_blank (is_blank line))
            (is_blank line)
            line
            more
            (each
              line
              ((proof left for bool_and)
                (all_octets is_octet line)
                (all_lines is_octet more)
                known))
            (λnext blank.
              lines_visible
                options
                each
                more
                next
                blank
                ((proof right for bool_and)
                  (all_octets is_octet line)
                  (all_lines is_octet more)
                  known)))
          (first_line options number after_blank line more)
  }

theorem no_line_visible
      (options : Options) (number : Int) (after_blank : Bool)
    : IsTrue
        (all_octets
          (is_visible False)
          (lines_printed options number after_blank (Nil Octets))) =
  match options {
    MkOptions _ _ _ ↦ Proved
  }

theorem first_visible
      (options : Options)
      (number : Int)
      (dropped : Bool)
      (blank : Bool)
      (line : Octets)
      (more : List Octets)
      (this : IsTrue (all_octets (is_visible False) (visible_list (mode_of options) line)))
      (later : (next : Int)
        → (blank : Bool)
        → IsTrue
        (all_octets (is_visible False) (lines_printed options next blank more)))
    : IsTrue
        (all_octets
          (is_visible False)
          (dropped_or_printed options number dropped blank line more)) =
  match dropped {
    True ↦ later number True;
    False ↦
      number_visible
        (gets_number (numbering_of options) blank)
        number
        (λn.
          list_append
            UInt8
            (visible_list (mode_of options) line)
            (lines_printed options n blank more))
        (λn.
          (proof joined for all_octets)
            (is_visible False)
            (visible_list (mode_of options) line)
            (lines_printed options n blank more)
            this
            (later n blank))
  }

theorem number_visible
      (counted : Bool)
      (number : Int)
      (output : Int → Octets)
      (each : (n : Int) → IsTrue (all_octets (is_visible False) (output n)))
    : IsTrue (all_octets (is_visible False) (if_numbered counted number output)) =
  match counted {
    False ↦ each number;
    True ↦
      (proof joined for all_octets)
        (is_visible False)
        (label number)
        (output (add_int number (1 : Int)))
        (label_visible number)
        (each (add_int number (1 : Int)))
  }

theorem label_visible (number : Int) : IsTrue (all_octets (is_visible False) (label number)) =
  (proof joined for all_octets)
    (is_visible False)
    (spaces_before six_spaces (decimal_octets number))
    (list_append UInt8 (decimal_octets number) (one tab))
    (spaces_visible six_spaces (decimal_octets number) Proved)
    ((proof joined for all_octets)
      (is_visible False)
      (decimal_octets number)
      (one tab)
      (digits_visible (decimal_octets number) ((proof only_digits for decimal_octets) number))
      Proved)

theorem spaces_visible
      (spaces : Octets) (digits : Octets)
    : IsTrue (all_octets (is_visible False) spaces)
      → IsTrue (all_octets (is_visible False) (spaces_before spaces digits)) =
  match digits {
    Nil ↦ λall. all;
    Cons _ more ↦
      match spaces {
        Nil ↦ λ_. Proved;
        Cons first fewer ↦
          λall.
            spaces_visible
              fewer
              more
              ((proof right for bool_and)
                (is_visible False first)
                (all_octets (is_visible False) fewer)
                all)
      }
  }

theorem digits_visible
      (digits : Octets)
    : IsTrue (all_digits digits) → IsTrue (all_octets (is_visible False) digits) =
  match digits {
    Nil ↦ λ_. Proved;
    Cons x rest ↦
      λall.
        and_true
          (is_visible False x)
          (all_octets (is_visible False) rest)
          (digit_visible x ((proof left for bool_and) (is_digit x) (all_digits rest) all))
          (digits_visible rest ((proof right for bool_and) (is_digit x) (all_digits rest) all))
  }

fn is_byte (b : UInt8) (code : Int) : Bool = eq_int (uint8_to_int b) code

theorem digit_visible (x : UInt8) (digit : IsTrue (is_digit x)) : IsTrue (is_visible False x) =
  let code : Int =
    uint8_to_int x
  in
    or_left
      (bool_and (leq_int 32 code) (leq_int code 126))
      (bool_or (is_newline x) (is_byte x 9))
      (and_true
        (leq_int 32 code)
        (leq_int code 126)
        ((Ord_instance_Int).trans
          32
          48
          code
          Proved
          ((proof left for bool_and) (leq_int 48 code) (leq_int code 57) digit))
        ((Ord_instance_Int).trans
          code
          57
          126
          ((proof right for bool_and) (leq_int 48 code) (leq_int code 57) digit)
          Proved))

theorem line_visible
      (tab_shown : Bool)
      (ends : Bool)
      (line : Octets)
      (known : IsTrue (all_octets is_octet line))
    : IsTrue
        (all_octets
          (is_visible False)
          (visible_list (MkVisibleMode True tab_shown ends) line)) =
  (proof wider for all_octets)
    (is_visible tab_shown)
    (is_visible False)
    (tab_or_not tab_shown)
    (visible_list (MkVisibleMode True tab_shown ends) line)
    (visible_under_v tab_shown ends line known)

theorem tab_or_not
      (tab_shown : Bool) (x : UInt8)
    : IsTrue (is_visible tab_shown x) → IsTrue (is_visible False x) =
  match tab_shown {
    False ↦ λvisible. visible;
    True ↦
      tab_as_well
        (bool_and (leq_int 32 (uint8_to_int x)) (leq_int (uint8_to_int x) 126))
        (is_newline x)
        (is_byte x 9)
  }

theorem tab_as_well
      (printable : Bool) (newline : Bool) (is_tab : Bool)
    : IsTrue (bool_or printable (bool_or newline False))
      → IsTrue (bool_or printable (bool_or newline is_tab)) =
  match printable {
    True ↦ λ_. Proved;
    False ↦
      match newline {
        True ↦ λ_. Proved;
        False ↦ λnone. absurd none
      }
  }

theorem known_lines
      (octets : Octets) (known : IsTrue (all_octets is_octet octets))
    : IsTrue (all_lines is_octet (split_lines octets)) =
  lines_of_all
    is_octet
    (split_lines octets)
    (J
      (λinput _. IsTrue (all_octets is_octet input))
      known
      (sym Octets (list_concat UInt8 (split_lines octets)) octets (lines_concat octets)))

fn all_lines (fits : UInt8 → Bool) (lines : List Octets) : Bool =
  match lines {
    Nil ↦ True;
    Cons line more ↦ bool_and (all_octets fits line) (all_lines fits more)
  }

theorem lines_of_all
      (fits : UInt8 → Bool) (lines : List Octets)
    : IsTrue (all_octets fits (list_concat UInt8 lines)) → IsTrue (all_lines fits lines) =
  match lines {
    Nil ↦ λ_. Proved;
    Cons line more ↦
      λall.
        let parts =
          (proof parts for all_octets) fits line (list_concat UInt8 more) all
        in
          and_true
            (all_octets fits line)
            (all_lines fits more)
            ((proof left for bool_and)
              (all_octets fits line)
              (all_octets fits (list_concat UInt8 more))
              parts)
            (lines_of_all
              fits
              more
              ((proof right for bool_and)
                (all_octets fits line)
                (all_octets fits (list_concat UInt8 more))
                parts))
  }
```

## What is still to be printed

`still_printed` is what has yet to be printed from a cursor on, for the octets
that are left. It follows the three ways of `chunk_rendered`. A piece and then
the rest print what the whole prints, from any cursor and for all options. So a
loop keeps this: what stands on standard output, with what is still to be
printed, stays the same.

```ken
-- What is still to be printed from a cursor on, for the octets that are left, in the three ways
-- of `chunk_rendered`.
fn still_printed (options : Options) (cursor : Cursor) (octets : Octets) : Octets =
  match options {
    MkOptions numbering squeeze mode ↦
      match bool_or squeeze (counts_text numbering) {
        True ↦ shown_from options cursor octets;
        False ↦ as_one_line (changes_octets mode) mode cursor octets
      }
  }

fn as_one_line
      (marks : Bool) (mode : VisibleMode) (cursor : Cursor) (octets : Octets)
    : Octets =
  match marks {
    True ↦ line_at mode cursor octets;
    False ↦ list_append UInt8 octets (held_back cursor)
  }

theorem nothing_left_to_print
      (options : Options) (cursor : Cursor)
    : Equal Octets (held_back cursor) (still_printed options cursor (Nil UInt8)) =
  match options {
    MkOptions numbering squeeze mode ↦
      match squeeze {
        True ↦ Refl;
        False ↦
          match numbering {
            EveryLine ↦ Refl;
            NonblankLines ↦ Refl;
            Unnumbered ↦ no_lines_left mode cursor (changes_octets mode)
          }
      }
  }

theorem no_lines_left
      (mode : VisibleMode) (cursor : Cursor) (marks : Bool)
    : Equal Octets (held_back cursor) (as_one_line marks mode cursor (Nil UInt8)) =
  match marks {
    True ↦ end_of_line mode cursor;
    False ↦ Refl
  }

-- A chunk and then the rest print what the whole prints.
theorem chunk_then_rest
      (options : Options) (cursor : Cursor) (piece : Bytes) (rest : Octets)
    : Equal Octets
        (then_given (still_printed options) (chunk_rendered options cursor piece) rest)
        (still_printed options cursor (list_append UInt8 (bytes_to_list piece) rest)) =
  match options {
    MkOptions numbering squeeze mode ↦
      match squeeze {
        True ↦ through_render (MkOptions numbering True mode) cursor piece rest;
        False ↦
          match numbering {
            EveryLine ↦ through_render (MkOptions EveryLine False mode) cursor piece rest;
            NonblankLines ↦
              through_render (MkOptions NonblankLines False mode) cursor piece rest;
            Unnumbered ↦ chunk_without_lines mode cursor piece rest
          }
      }
  }

theorem chunk_without_lines
      (mode : VisibleMode) (cursor : Cursor) (piece : Bytes) (rest : Octets)
    : Equal Octets
        (then_given
          (still_printed (unnumbered mode))
          (chunk_rendered (unnumbered mode) cursor piece)
          rest)
        (still_printed
          (unnumbered mode)
          cursor
          (list_append UInt8 (bytes_to_list piece) rest)) =
  match mode {
    MkVisibleMode v tab ends ↦
      match v {
        True ↦ through_visible (MkVisibleMode True tab ends) cursor piece rest;
        False ↦
          match tab {
            True ↦ through_visible (MkVisibleMode False True ends) cursor piece rest;
            False ↦
              match ends {
                True ↦ through_visible (MkVisibleMode False False True) cursor piece rest;
                False ↦ in_front (bytes_to_list piece) rest (held_back cursor)
              }
          }
      }
  }

theorem printed_is_still_printed
      (options : Options) (pieces : List Bytes)
    : Equal Octets
        (printed options pieces)
        (still_printed options beginning (input_of pieces)) =
  pieces_give
    options
    (still_printed options)
    (nothing_left_to_print options)
    (chunk_then_rest options)
    pieces
    beginning
```

## The pieces of one operand

`FeedsOn` is what the step keeps over the pieces. Both theorems about the
program use it. `calm` says for which: with `True` the host refuses nothing, so
the run has to end well. With `False` nothing is claimed after a failure, since
the exit code is then not 0.

```ken
-- The chunk is a list in the model, and the program renders `Bytes`.
theorem list_then_rest
      (options : Options) (cursor : Cursor) (chunk : Octets) (rest : Octets)
    : Equal Octets
        (then_given
          (still_printed options)
          (chunk_rendered options cursor (list_to_bytes chunk))
          rest)
        (still_printed options cursor (list_append UInt8 chunk rest)) =
  J
    (λoctets _.
      Equal
        Octets
        (then_given
          (still_printed options)
          (chunk_rendered options cursor (list_to_bytes chunk))
          rest)
        (still_printed options cursor (list_append UInt8 octets rest)))
    (chunk_then_rest options cursor (list_to_bytes chunk) rest)
    (list_bytes_roundtrip chunk)

-- What `write_piece` does to the two output streams.
fn piece_written
      (options : Options) (cursor : Cursor) (piece : Bytes) (outputs : Outputs)
    : Prod (Turn Cursor IOError) Outputs =
  match outputs {
    MkOutputs out err ↦ rendered_written (chunk_rendered options cursor piece) out err
  }

fn rendered_written
      (rendered : Rendered) (out : ModelOutput) (err : ModelOutput)
    : Prod (Turn Cursor IOError) Outputs =
  match rendered {
    MkRendered output next ↦
      MkProd
        (Turn Cursor IOError)
        Outputs
        (written_turn next (written_answer out (bytes_to_list output)))
        (MkOutputs (written_output out (bytes_to_list output)) err)
  }

-- What holds only for a host that refuses nothing.
fn IfCalm (calm : Bool) (claim : Prop) : Prop =
  match calm {
    True ↦ claim;
    False ↦ Top
  }

theorem if_calm
      (calm : Bool) (some : Prop) (other : Prop) (step : some → other)
    : IfCalm calm some → IfCalm calm other =
  match calm {
    True ↦ step;
    False ↦ λ_. Proved
  }

-- Standard output is open, and what it has, with what is still to be printed, is `total`.
fn Keeps
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (cursor : Cursor)
      (octets : Octets)
      (out : ModelOutput)
    : Prop =
  match out {
    MkModelOutput open before writes ↦
      match open {
        False ↦ Bottom;
        True ↦
          And
            (Equal
              Octets
              (list_append UInt8 before (still_printed options cursor octets))
              total)
            (IfCalm calm (NeverRefuses IOError writes))
      }
  }

fn ending_failure
      (e : Type) (reason : e → ResourceError) (ended : ReadsEnd e)
    : Option ResourceError =
  match ended {
    AtTheEnd ↦ None ResourceError;
    AtFailure error ↦ Some ResourceError (reason error);
    AtTheBound ↦ Some ResourceError too_many_pieces
  }

-- After one operand, with `behind` the octets of those after it.
fn FedWell
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (behind : Octets)
      (err : ModelOutput)
      (failure : Option ResourceError)
      (ended : Prod (Fed Cursor IOError) Outputs)
    : Prop =
  match ended {
    MkProd fed outputs ↦
      match outputs {
        MkOutputs out last ↦
          And (Equal ModelOutput last err) (FedKeeps options calm total behind failure out fed)
      }
  }

fn FedKeeps
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (behind : Octets)
      (failure : Option ResourceError)
      (out : ModelOutput)
      (fed : Fed Cursor IOError)
    : Prop =
  match fed {
    FedToEnd next ↦
      And
        (Equal (Option ResourceError) failure (None ResourceError))
        (Keeps options calm total next behind out);
    FedToFailure next why ↦
      And
        (Equal (Option ResourceError) failure (Some ResourceError why))
        (Keeps options calm total next behind out);
    FedUntil _ ↦ IfCalm calm Bottom
  }

fn FeedsOn
      (e : Type)
      (reason : e → ResourceError)
      (ended : ReadsEnd e)
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (behind : Octets)
      (err : ModelOutput)
      (pieces : List Octets)
    : Prop =
  (cursor : Cursor)
    → (out : ModelOutput)
    → Keeps options calm total cursor
    (list_append UInt8 (list_concat UInt8 pieces) behind)
    out → FedWell options calm total behind err
    (ending_failure e reason ended)
    (fed_pieces
      Cursor
      IOError
      Outputs
      e
      reason
      (piece_written options)
      ended
      pieces
      cursor
      (MkOutputs out err))

theorem pieces_feed
      (e : Type)
      (reason : e → ResourceError)
      (ended : ReadsEnd e)
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (behind : Octets)
      (err : ModelOutput)
      (pieces : List Octets)
    : FeedsOn e reason ended options calm total behind err pieces =
  match pieces {
    Nil ↦
      match ended {
        AtTheEnd ↦ λ_ _ kept. (Refl, (Proved, kept));
        AtFailure _ ↦ λ_ _ kept. (Refl, (Refl, kept));
        AtTheBound ↦ λ_ _ kept. (Refl, (Proved, kept))
      };
    Cons piece others ↦
      λcursor out.
        match out {
          MkModelOutput open before writes ↦
            match open {
              False ↦ λno. absurd no;
              True ↦
                λkept.
                  rendered_feeds
                    e
                    reason
                    ended
                    options
                    calm
                    total
                    behind
                    err
                    others
                    (pieces_feed e reason ended options calm total behind err others)
                    before
                    writes
                    (kept.2)
                    (chunk_rendered options cursor (list_to_bytes piece))
                    (chunk_keeps
                      options
                      total
                      cursor
                      before
                      piece
                      (list_concat UInt8 others)
                      behind
                      (kept.1))
            }
        }
  }

theorem chunk_keeps
      (options : Options)
      (total : Octets)
      (cursor : Cursor)
      (before : Octets)
      (piece : Octets)
      (rest : Octets)
      (behind : Octets)
      (kept : Equal
        Octets
        (list_append
          UInt8
          before
          (still_printed
            options
            cursor
            (list_append UInt8 (list_append UInt8 piece rest) behind)))
        total)
    : Equal Octets
        (list_append
          UInt8
          before
          (then_given
            (still_printed options)
            (chunk_rendered options cursor (list_to_bytes piece))
            (list_append UInt8 rest behind)))
        total =
  J
    (λwhole _.
      Equal
        Octets
        (list_append
          UInt8
          before
          (then_given
            (still_printed options)
            (chunk_rendered options cursor (list_to_bytes piece))
            (list_append UInt8 rest behind)))
        whole)
    (cong
      Octets
      Octets
      (then_given
        (still_printed options)
        (chunk_rendered options cursor (list_to_bytes piece))
        (list_append UInt8 rest behind))
      (still_printed options cursor (list_append UInt8 (list_append UInt8 piece rest) behind))
      (list_append UInt8 before)
      (J
        (λall _.
          Equal
            Octets
            (then_given
              (still_printed options)
              (chunk_rendered options cursor (list_to_bytes piece))
              (list_append UInt8 rest behind))
            (still_printed options cursor all))
        (list_then_rest options cursor piece (list_append UInt8 rest behind))
        (in_front piece rest behind)))
    kept

theorem rendered_feeds
      (e : Type)
      (reason : e → ResourceError)
      (ended : ReadsEnd e)
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (behind : Octets)
      (err : ModelOutput)
      (others : List Octets)
      (later : FeedsOn e reason ended options calm total behind err others)
      (before : Octets)
      (writes : List (Chance IOError))
      (writes_on : IfCalm calm (NeverRefuses IOError writes))
      (rendered : Rendered)
    : Equal Octets
        (list_append
          UInt8
          before
          (then_given
            (still_printed options)
            rendered
            (list_append UInt8 (list_concat UInt8 others) behind)))
        total
      → FedWell options calm total behind err
        (ending_failure e reason ended)
        (fed_onward
          Cursor
          IOError
          Outputs
          e
          reason
          (piece_written options)
          ended
          others
          (rendered_written rendered (MkModelOutput True before writes) err)) =
  match rendered {
    MkRendered output next ↦
      delivery_feeds
        e
        reason
        ended
        options
        calm
        total
        behind
        err
        others
        later
        before
        (bytes_to_list output)
        next
        (delivery writes (bytes_to_list output))
        (delivers_all writes (bytes_to_list output))
        (if_calm
          calm
          (NeverRefuses IOError writes)
          (DeliversWell (delivery writes (bytes_to_list output)))
          (delivers_well writes (bytes_to_list output))
          writes_on)
  }

theorem delivery_feeds
      (e : Type)
      (reason : e → ResourceError)
      (ended : ReadsEnd e)
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (behind : Octets)
      (err : ModelOutput)
      (others : List Octets)
      (later : FeedsOn e reason ended options calm total behind err others)
      (before : Octets)
      (output : Octets)
      (next : Cursor)
      (given : Delivery)
    : DeliversAll output given
      → IfCalm calm (DeliversWell given)
      → Equal Octets
        (list_append
          UInt8
          before
          (list_append
            UInt8
            output
            (still_printed options next (list_append UInt8 (list_concat UInt8 others) behind))))
        total
      → FedWell options calm total behind err
        (ending_failure e reason ended)
        (fed_onward
          Cursor
          IOError
          Outputs
          e
          reason
          (piece_written options)
          ended
          others
          (MkProd
            (Turn Cursor IOError)
            Outputs
            (written_turn next (delivery_answer given))
            (MkOutputs (delivered before given) err))) =
  match given {
    MkDelivery answer got more ↦
      match answer {
        Err _ ↦ λ_ refused _. (Refl, refused);
        Ok _ ↦
          λsame well kept.
            later
              next
              (MkModelOutput True (list_append UInt8 before got) more)
              (delivered_keeps
                before
                output
                got
                (still_printed
                  options
                  next
                  (list_append UInt8 (list_concat UInt8 others) behind))
                total
                same
                kept,
                well)
      }
  }

theorem delivered_keeps
      (before : Octets)
      (output : Octets)
      (got : Octets)
      (rest : Octets)
      (total : Octets)
      (same : Equal Octets got output)
      (kept : Equal Octets (list_append UInt8 before (list_append UInt8 output rest)) total)
    : Equal Octets (list_append UInt8 (list_append UInt8 before got) rest) total =
  J
    (λwhole _. Equal Octets (list_append UInt8 (list_append UInt8 before got) rest) whole)
    (J
      (λpart _.
        Equal
          Octets
          (list_append UInt8 (list_append UInt8 before got) rest)
          (list_append UInt8 before (list_append UInt8 part rest)))
      ((proof assoc for list_append) UInt8 before got rest)
      same)
    kept
```

## One whole operand

The laws of `Capability.System.OperandModel` turn the loop over an open file or
over standard input into the step over its pieces. They also say how the reads
end and what they leave.

```ken
-- One whole input, from a file or from standard input.
fn reason_behind
      (e : Type) (reason : e → ResourceError) (end : Option e)
    : Option ResourceError =
  match end {
    None ↦ None ResourceError;
    Some error ↦ Some ResourceError (reason error)
  }

fn arrived_end (e : Type) (arrived : Arrived e) : ReadsEnd e =
  match arrived {
    MkArrived _ ended _ ↦ ended
  }

theorem arrived_feeds
      (e : Type)
      (reason : e → ResourceError)
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (behind : Octets)
      (content : Octets)
      (cursor : Cursor)
      (out : ModelOutput)
      (err : ModelOutput)
      (kept : Keeps options calm total cursor (list_append UInt8 content behind) out)
      (arrived : Arrived e)
    : Equal Octets (arrived_octets e arrived) content
      → FedWell options calm total
        (list_append UInt8 (left_of e arrived) behind)
        err
        (ending_failure e reason (arrived_end e arrived))
        (fed_arrived
          Cursor
          IOError
          Outputs
          e
          reason
          (piece_written options)
          arrived
          cursor
          (MkOutputs out err)) =
  match arrived {
    MkArrived pieces ended left ↦
      λsame.
        pieces_feed
          e
          reason
          ended
          options
          calm
          total
          (list_append UInt8 left behind)
          err
          pieces
          cursor
          out
          (J
            (λoctets _. Keeps options calm total cursor octets out)
            (J
              (λoctets _. Keeps options calm total cursor (list_append UInt8 octets behind) out)
              kept
              (sym Octets (list_append UInt8 (list_concat UInt8 pieces) left) content same))
            ((proof assoc for list_append) UInt8 (list_concat UInt8 pieces) left behind))
  }

-- After one input: standard error stands, the chances are still good, and the octets are
-- printed.
fn ReadWell
      (e : Type)
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (behind : Octets)
      (err : ModelOutput)
      (failure : Option ResourceError)
      (ended : Prod (Fed Cursor IOError) (Feeding e))
    : Prop =
  match ended {
    MkProd fed feeding ↦
      match feeding {
        MkFeeding others left _ outputs ↦
          match outputs {
            MkOutputs out last ↦
              And (Equal ModelOutput last err)
              (And (IfCalm calm (NeverRefuses e others))
              (FedSo options calm total behind failure left out fed))
          }
      }
  }

fn FedSo
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (behind : Octets)
      (failure : Option ResourceError)
      (left : Octets)
      (out : ModelOutput)
      (fed : Fed Cursor IOError)
    : Prop =
  match fed {
    FedToEnd next ↦
      And (Equal (Option ResourceError) failure (None ResourceError))
      (And (Equal Octets left (Nil UInt8))
      (Keeps options calm total next behind out));
    FedToFailure next why ↦
      IfCalm
        calm
        (And (Equal (Option ResourceError) failure (Some ResourceError why))
        (And (Equal Octets left (Nil UInt8))
        (Keeps options calm total next behind out)));
    FedUntil _ ↦ IfCalm calm Bottom
  }

theorem fed_to_its_end
      (e : Type) (reason : e → ResourceError) (end : Option e) (arrived : Arrived e)
    : ReadsToTheEnd e end arrived
      → Equal
        (Option ResourceError)
        (ending_failure e reason (arrived_end e arrived))
        (None ResourceError)
      → And
        (Equal (Option ResourceError) (reason_behind e reason end) (None ResourceError))
        (Equal Octets (left_of e arrived) (Nil UInt8)) =
  match arrived {
    MkArrived _ ended left ↦
      match ended {
        AtTheEnd ↦
          λheld _.
            (cong
              (Option e)
              (Option ResourceError)
              end
              (None e)
              (reason_behind e reason)
              (held.2),
              held.1);
        AtFailure _ ↦ λ_ no. absurd no;
        AtTheBound ↦ λ_ no. absurd no
      }
  }

theorem fed_to_its_failure
      (e : Type)
      (reason : e → ResourceError)
      (end : Option e)
      (why : ResourceError)
      (arrived : Arrived e)
    : ReadsItAll e end arrived
      → Equal
        (Option ResourceError)
        (ending_failure e reason (arrived_end e arrived))
        (Some ResourceError why)
      → And
        (Equal (Option ResourceError) (reason_behind e reason end) (Some ResourceError why))
        (Equal Octets (left_of e arrived) (Nil UInt8)) =
  match arrived {
    MkArrived _ ended left ↦
      match ended {
        AtTheEnd ↦ λ_ no. absurd no;
        AtFailure error ↦
          λheld same.
            (trans
              (Option ResourceError)
              (reason_behind e reason end)
              (Some ResourceError (reason error))
              (Some ResourceError why)
              (cong
                (Option e)
                (Option ResourceError)
                end
                (Some e error)
                (reason_behind e reason)
                (held.2))
              same,
              held.1);
        AtTheBound ↦ λno _. absurd no
      }
  }

theorem reads_well_so
      (e : Type)
      (reason : e → ResourceError)
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (behind : Octets)
      (err : ModelOutput)
      (end : Option e)
      (reads : List (Chance e))
      (reads_on : IfCalm calm (NeverRefuses e reads))
      (arrived : Arrived e)
      (to_the_end : ReadsToTheEnd e end arrived)
      (all_read : IfCalm calm (ReadsItAll e end arrived))
      (ended : Prod (Fed Cursor IOError) (Feeding e))
    : Leaves Cursor IOError e reads arrived ended
      → FedWell options calm total
        (list_append UInt8 (left_of e arrived) behind)
        err
        (ending_failure e reason (arrived_end e arrived))
        (with_world (Fed Cursor IOError) (Feeding e) Outputs (outputs_of e) ended)
      → ReadWell e options calm total behind err (reason_behind e reason end) ended =
  match ended {
    MkProd fed feeding ↦
      match feeding {
        MkFeeding others left _ outputs ↦
          match outputs {
            MkOutputs out last ↦
              λleaves fed_well.
                (fed_well.1,
                  (if_calm
                    calm
                    (NeverRefuses e reads)
                    (NeverRefuses e others)
                    (leaves.1)
                    reads_on,
                    fed_so
                      e
                      reason
                      options
                      calm
                      total
                      behind
                      end
                      arrived
                      to_the_end
                      all_read
                      left
                      out
                      fed
                      (leaves.2)
                      (fed_well.2)))
          }
      }
  }

theorem fed_so
      (e : Type)
      (reason : e → ResourceError)
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (behind : Octets)
      (end : Option e)
      (arrived : Arrived e)
      (to_the_end : ReadsToTheEnd e end arrived)
      (all_read : IfCalm calm (ReadsItAll e end arrived))
      (left : Octets)
      (out : ModelOutput)
      (fed : Fed Cursor IOError)
    : LeftSo Cursor IOError fed (Equal Octets left (left_of e arrived))
      → FedKeeps options calm total
        (list_append UInt8 (left_of e arrived) behind)
        (ending_failure e reason (arrived_end e arrived))
        out fed
      → FedSo options calm total behind (reason_behind e reason end) left out fed =
  match fed {
    FedToEnd next ↦
      λsame held.
        nothing_is_left
          options
          calm
          total
          behind
          next
          out
          (Equal (Option ResourceError) (reason_behind e reason end) (None ResourceError))
          left
          (left_of e arrived)
          same
          (held.2)
          (fed_to_its_end e reason end arrived to_the_end (held.1));
    FedToFailure next why ↦
      λsame held.
        if_calm
          calm
          (ReadsItAll e end arrived)
          (And
            (Equal (Option ResourceError) (reason_behind e reason end) (Some ResourceError why))
          (And (Equal Octets left (Nil UInt8))
          (Keeps options calm total next behind out)))
          (λall.
            nothing_is_left
              options
              calm
              total
              behind
              next
              out
              (Equal
                (Option ResourceError)
                (reason_behind e reason end)
                (Some ResourceError why))
              left
              (left_of e arrived)
              same
              (held.2)
              (fed_to_its_failure e reason end why arrived all (held.1)))
          all_read;
    FedUntil _ ↦ λ_ held. held
  }

theorem nothing_is_left
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (behind : Octets)
      (next : Cursor)
      (out : ModelOutput)
      (failed_so : Prop)
      (left : Octets)
      (arrived_left : Octets)
      (same : Equal Octets left arrived_left)
      (kept : Keeps options calm total next (list_append UInt8 arrived_left behind) out)
      (known : And failed_so (Equal Octets arrived_left (Nil UInt8)))
    : And failed_so
      (And (Equal Octets left (Nil UInt8))
      (Keeps options calm total next behind out)) =
  (known.1,
    (trans Octets left arrived_left (Nil UInt8) same (known.2),
      J
        (λoctets _.Keeps options calm total next (list_append UInt8 octets behind) out)
        kept
        (known.2)))

-- The run of the loop over one whole input.
theorem input_is_printed
      (e : Type)
      (reason : e → ResourceError)
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (behind : Octets)
      (content : Octets)
      (end : Option e)
      (turns : Nat)
      (cursor : Cursor)
      (reads : List (Chance e))
      (window : Window)
      (out : ModelOutput)
      (err : ModelOutput)
      (kept : Keeps options calm total cursor (list_append UInt8 content behind) out)
      (reads_on : IfCalm calm (NeverRefuses e reads))
      (short : IfCalm calm (Within content turns))
    : ReadWell e options calm total behind err
        (reason_behind e reason end)
        (feeding_told
          Cursor
          IOError
          e
          reason
          end
          (room_of piece_length)
          (piece_written options)
          turns
          cursor
          (MkFeeding e reads content window (MkOutputs out err))) =
  let arrived : Arrived e =
    arrivals e end (room_of piece_length) turns reads content
  in
    reads_well_so
      e
      reason
      options
      calm
      total
      behind
      err
      end
      reads
      reads_on
      arrived
      (reads_to_the_end e end (room_of piece_length) turns reads content)
      (calm_reads e calm end (room_of piece_length) turns reads content reads_on short)
      (feeding_told
        Cursor
        IOError
        e
        reason
        end
        (room_of piece_length)
        (piece_written options)
        turns
        cursor
        (MkFeeding e reads content window (MkOutputs out err)))
      (feed_leaves
        Cursor
        IOError
        e
        reason
        end
        (room_of piece_length)
        (piece_written options)
        turns
        cursor
        reads
        content
        window
        (MkOutputs out err))
      (J
        (λended _.
          FedWell
            options
            calm
            total
            (list_append UInt8 (left_of e arrived) behind)
            err
            (ending_failure e reason (arrived_end e arrived))
            ended)
        (arrived_feeds
          e
          reason
          options
          calm
          total
          behind
          content
          cursor
          out
          err
          kept
          arrived
          (pieces_are_the_octets e end (room_of piece_length) turns reads content))
        (sym
          (Prod (Fed Cursor IOError) Outputs)
          (with_world
            (Fed Cursor IOError)
            (Feeding e)
            Outputs
            (outputs_of e)
            (feeding_told
              Cursor
              IOError
              e
              reason
              end
              (room_of piece_length)
              (piece_written options)
              turns
              cursor
              (MkFeeding e reads content window (MkOutputs out err))))
          (fed_arrived
            Cursor
            IOError
            Outputs
            e
            reason
            (piece_written options)
            arrived
            cursor
            (MkOutputs out err))
          (feed_folds_the_pieces
            Cursor
            IOError
            e
            reason
            end
            (room_of piece_length)
            (piece_written options)
            turns
            cursor
            reads
            content
            window
            (MkOutputs out err))))

theorem calm_reads
      (e : Type)
      (calm : Bool)
      (end : Option e)
      (room : Nat)
      (turns : Nat)
      (reads : List (Chance e))
      (content : Octets)
    : IfCalm calm (NeverRefuses e reads)
      → IfCalm calm (Within content turns)
      → IfCalm calm (ReadsItAll e end (arrivals e end room turns reads content)) =
  match calm {
    True ↦ λreads_on short. reads_it_all e end room turns reads content reads_on short;
    False ↦ λ_ _. Proved
  }
```

## One operand in the world

Here the opening, the buffer and the releases come in. `GoesOn` is what the next
operand finds: the output as it should be, the same names, handles and standard
error, and what is left of standard input. A release that fails makes the
operand fail.

```ken
-- What `write_piece` comes to in the world.
fn piece_told
      (options : Options) (cursor : Cursor) (piece : Bytes) (world : World)
    : Prod (Turn Cursor IOError) World =
  rendered_told (chunk_rendered options cursor piece) world

fn rendered_told (rendered : Rendered) (world : World) : Prod (Turn Cursor IOError) World =
  match rendered {
    MkRendered output next ↦
      with_result
        (Result IOError Unit)
        (Turn Cursor IOError)
        World
        (written_turn next)
        (asked
          World
          after
          says
          world
          (AskConsole (ConsoleOp.Write ConsoleStream.Stdout output)))
  }

theorem rendered_in_file
      (world : World)
      (end : Option ResourceError)
      (metadata : Result ResourceError FileMetadata)
      (reads : List (Chance ResourceError))
      (left : Octets)
      (window : Window)
      (out : ModelOutput)
      (err : ModelOutput)
      (rendered : Rendered)
    : Equal
        (Prod (Turn Cursor IOError) World)
        (rendered_told
          rendered
          (file_world
            world
            end
            metadata
            (MkFeeding ResourceError reads left window (MkOutputs out err))))
        (with_world
          (Turn Cursor IOError)
          Outputs
          World
          (outputs_in ResourceError (file_world world end metadata) reads left window)
          (rendered_written rendered out err)) =
  match rendered {
    MkRendered _ _ ↦ Refl
  }

theorem rendered_in_input
      (world : World)
      (end : Option IOError)
      (reads : List (Chance IOError))
      (left : Octets)
      (window : Window)
      (out : ModelOutput)
      (err : ModelOutput)
      (rendered : Rendered)
    : Equal
        (Prod (Turn Cursor IOError) World)
        (rendered_told
          rendered
          (input_world world end (MkFeeding IOError reads left window (MkOutputs out err))))
        (with_world
          (Turn Cursor IOError)
          Outputs
          World
          (outputs_in IOError (input_world world end) reads left window)
          (rendered_written rendered out err)) =
  match rendered {
    MkRendered _ _ ↦ Refl
  }

-- What no operand changes.
fn Same (start : World) (at : World) : Prop =
  And
    (Equal
      (Nat → Bytes → ResourceOpenMode → Result FileError ModelFile)
      (names_of at)
      (names_of start))
  (And (Equal ModelOutput (standard_error at) (standard_error start))
  (And (Equal (List OpenFile) (open_files at) (open_files start))
  (And (Equal (List OpenBuffer) (open_buffers at) (open_buffers start))
  (Equal Bool (other_visited at) (other_visited start)))))

fn InputIs (octets : Octets) (end : Option IOError) (input : ModelInput) : Prop =
  match input {
    MkModelInput left behind _ ↦
      And (Equal Octets left octets) (Equal (Option IOError) behind end)
  }

fn Grants (world : World) : Prop =
  And
    (NeverRefuses ResourceError (read_chances world))
    (And (AllGranted (buffer_chances world))
    (And (AllGranted (release_chances world))
    (ReadsOn (standard_input world))))

-- The next operand can begin in the world `at`.
fn GoesOn
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (behind : Octets)
      (start : World)
      (octets : Octets)
      (end : Option IOError)
      (at : World)
      (next : Cursor)
    : Prop =
  And
    (Keeps options calm total next behind (standard_output at))
    (And (Same start at)
    (And (InputIs octets end (standard_input at))
    (IfCalm calm (Grants at))))

-- After an operand that gave `failure`.
fn OutcomeWell
      (calm : Bool) (failure : Option ResourceError) (goes_on : Cursor → Prop) (ended : Outcome)
    : Prop =
  match ended {
    WriteFailed _ ↦ IfCalm calm Bottom;
    Copied next problem ↦
      match problem {
        None ↦ And (Equal (Option ResourceError) failure (None ResourceError)) (goes_on next);
        Some why ↦
          IfCalm
            calm
            (And (Equal (Option ResourceError) failure (Some ResourceError why)) (goes_on next))
      }
  }

theorem not_calm (calm : Bool) (claim : Prop) : Equal Bool calm False → IfCalm calm claim =
  match calm {
    True ↦ λno. absurd no;
    False ↦ λ_. Proved
  }

-- With a failed release the program ends with 1, so without calm nothing is claimed.
theorem failure_is_well
      (calm : Bool)
      (failure : Option ResourceError)
      (goes_on : Cursor → Prop)
      (cursor : Cursor)
      (no : Equal Bool calm False)
      (error : ResourceError)
      (answer : OperandAnswer (Fed Cursor IOError))
    : OutcomeWell calm failure goes_on
        (outcome cursor (with_failure (Fed Cursor IOError) answer error)) =
  match answer {
    OperandUnopened why ↦
      not_calm
        calm
        (And (Equal (Option ResourceError) failure (Some ResourceError why)) (goes_on cursor))
        no;
    OperandRead fed ↦ fed_failure_is_well calm failure goes_on no error fed;
    OperandUnclosed fed why ↦ fed_failure_is_well calm failure goes_on no why fed
  }

theorem fed_failure_is_well
      (calm : Bool)
      (failure : Option ResourceError)
      (goes_on : Cursor → Prop)
      (no : Equal Bool calm False)
      (error : ResourceError)
      (fed : Fed Cursor IOError)
    : OutcomeWell calm failure goes_on (fed_outcome fed (Some ResourceError error)) =
  match fed {
    FedToEnd next ↦
      not_calm
        calm
        (And (Equal (Option ResourceError) failure (Some ResourceError error)) (goes_on next))
        no;
    FedToFailure next why ↦
      not_calm
        calm
        (And (Equal (Option ResourceError) failure (Some ResourceError why)) (goes_on next))
        no;
    FedUntil _ ↦ not_calm calm Bottom no
  }

theorem released_is_well
      (calm : Bool)
      (failure : Option ResourceError)
      (goes_on : Cursor → Prop)
      (cursor : Cursor)
      (answer : OperandAnswer (Fed Cursor IOError))
      (chance : Option ResourceError)
      (granted : IfCalm calm (Equal (Option ResourceError) chance (None ResourceError)))
      (well : OutcomeWell calm failure goes_on (outcome cursor answer))
    : OutcomeWell calm failure goes_on
        (outcome cursor (released_answer (Fed Cursor IOError) answer (release_answer chance))) =
  released_by_calm
    failure
    goes_on
    cursor
    answer
    chance
    calm
    granted
    well
    (failure_is_well calm failure goes_on cursor)

theorem released_by_calm
      (failure : Option ResourceError)
      (goes_on : Cursor → Prop)
      (cursor : Cursor)
      (answer : OperandAnswer (Fed Cursor IOError))
      (chance : Option ResourceError)
      (calm : Bool)
    : IfCalm calm (Equal (Option ResourceError) chance (None ResourceError))
      → OutcomeWell calm failure goes_on (outcome cursor answer)
      → ((no : Equal Bool calm False)
          → (error : ResourceError)
          → (given : OperandAnswer (Fed Cursor IOError))
          → OutcomeWell
          calm
          failure
          goes_on
          (outcome cursor (with_failure (Fed Cursor IOError) given error)))
      → OutcomeWell calm failure goes_on
        (outcome cursor (released_answer (Fed Cursor IOError) answer (release_answer chance))) =
  match calm {
    True ↦
      λgranted well _.
        J
          (λgiven _.
            OutcomeWell
              True
              failure
              goes_on
              (outcome
                cursor
                (released_answer (Fed Cursor IOError) answer (release_answer given))))
          well
          (sym (Option ResourceError) chance (None ResourceError) granted);
    False ↦
      λ_ well failed.
        released_either
          failure
          goes_on
          cursor
          answer
          (release_answer chance)
          well
          (λerror. failed Proved error answer)
  }

theorem released_either
      (failure : Option ResourceError)
      (goes_on : Cursor → Prop)
      (cursor : Cursor)
      (answer : OperandAnswer (Fed Cursor IOError))
      (said : Result ResourceError Unit)
      (well : OutcomeWell False failure goes_on (outcome cursor answer))
      (failed : (error : ResourceError)
        → OutcomeWell
        False
        failure
        goes_on
        (outcome cursor (with_failure (Fed Cursor IOError) answer error)))
    : OutcomeWell False failure goes_on
        (outcome cursor (released_answer (Fed Cursor IOError) answer said)) =
  match said {
    Ok _ ↦ well;
    Err error ↦
      match error {
        ResourceError.ResourceHostIO a ↦ failed (ResourceError.ResourceHostIO a);
        ResourceError.Closed ↦ well;
        ResourceError.MalformedResource ↦ failed ResourceError.MalformedResource;
        ResourceError.RightNotHeld a b ↦ failed (ResourceError.RightNotHeld a b);
        ResourceError.ReleaseFailed a b c ↦ failed (ResourceError.ReleaseFailed a b c);
        ResourceError.ResourceKindMismatch a b ↦
          failed (ResourceError.ResourceKindMismatch a b);
        ResourceError.BufferLimit ↦ failed ResourceError.BufferLimit;
        ResourceError.AllocationFailed ↦ failed ResourceError.AllocationFailed;
        ResourceError.InvalidOffset ↦ failed ResourceError.InvalidOffset;
        ResourceError.InvalidBounds ↦ failed ResourceError.InvalidBounds;
        ResourceError.NoProgress ↦ failed ResourceError.NoProgress;
        ResourceError.MappingLimit ↦ failed ResourceError.MappingLimit
      }
  }
```

```ken
fn AnswerWell
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (behind : Octets)
      (start : World)
      (octets : Octets)
      (end : Option IOError)
      (failure : Option ResourceError)
      (cursor : Cursor)
      (ended : Prod (OperandAnswer (Fed Cursor IOError)) World)
    : Prop =
  match ended {
    MkProd answer at ↦
      OutcomeWell
        calm
        failure
        (GoesOn options calm total behind start octets end at)
        (outcome cursor answer)
  }

fn AllElse
      (calm : Bool) (start : World) (octets : Octets) (end : Option IOError) (at : World)
    : Prop =
  And (Same start at) (And (InputIs octets end (standard_input at)) (IfCalm calm (Grants at)))

theorem fed_is_well
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (behind : Octets)
      (start : World)
      (octets : Octets)
      (end : Option IOError)
      (failure : Option ResourceError)
      (at : World)
      (left : Octets)
      (rest : Equal Octets left (Nil UInt8) → AllElse calm start octets end at)
      (fed : Fed Cursor IOError)
    : FedSo options calm total behind failure left (standard_output at) fed
      → OutcomeWell calm failure
        (GoesOn options calm total behind start octets end at)
        (fed_outcome fed (None ResourceError)) =
  match fed {
    FedToEnd _ ↦ λheld. (held.1, (held.2.2, rest (held.2.1)));
    FedToFailure next why ↦
      if_calm
        calm
        (And (Equal (Option ResourceError) failure (Some ResourceError why))
        (And (Equal Octets left (Nil UInt8))
        (Keeps options calm total next behind (standard_output at))))
        (And
          (Equal (Option ResourceError) failure (Some ResourceError why))
          (GoesOn options calm total behind start octets end at next))
        (λheld. (held.1, (held.2.2, rest (held.2.1))));
    FedUntil _ ↦ λheld. held
  }

-- An operand that gives nothing.
theorem unopened_is_well
      (options : Options)
      (total : Octets)
      (behind : Octets)
      (world : World)
      (octets : Octets)
      (end : Option IOError)
      (why : ResourceError)
      (cursor : Cursor)
      (calm : Bool)
    : Keeps options calm total cursor behind (standard_output world)
      → InputIs octets end (standard_input world)
      → IfCalm calm (Grants world)
      → AnswerWell options calm total behind world octets end
        (Some ResourceError why)
        cursor
        (MkProd
          (OperandAnswer (Fed Cursor IOError))
          World
          (OperandUnopened (Fed Cursor IOError) why)
          world) =
  match calm {
    True ↦ λkept input grants. (Refl, (kept, (same_itself world, (input, grants))));
    False ↦ λ_ _ _. Proved
  }

theorem same_itself (world : World) : Same world world =
  (λ_ _ _.Refl, (Refl, (Refl, (Refl, Refl))))

theorem file_done_is_well
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (behind : Octets)
      (world : World)
      (octets : Octets)
      (end : Option IOError)
      (failure : Option ResourceError)
      (cursor : Cursor)
      (input : InputIs octets end (standard_input world))
      (grants : IfCalm calm (Grants world))
      (ended : Prod (Fed Cursor IOError) (Feeding ResourceError))
    : ReadWell ResourceError options calm total behind (standard_error world) failure ended
      → AnswerWell options calm total behind world octets end failure cursor
        (both_released (Fed Cursor IOError) (buffer_spent world) ended) =
  match ended {
    MkProd fed feeding ↦
      match feeding {
        MkFeeding others left window outputs ↦
          match outputs {
            MkOutputs out last ↦
              λwell.
                let
                  at : World =
                    release_spent
                      (release_spent
                        (read_world
                          (buffer_spent world)
                          (MkFeeding ResourceError others left window (MkOutputs out last))));
                  first : Option ResourceError = first_release (buffer_spent world);
                  second : Option ResourceError =
                    first_release (release_spent (buffer_spent world))
                in
                  released_is_well
                    calm
                    failure
                    (GoesOn options calm total behind world octets end at)
                    cursor
                    (released_answer
                      (Fed Cursor IOError)
                      (OperandRead (Fed Cursor IOError) fed)
                      (release_answer first))
                    second
                    (if_calm
                      calm
                      (Grants world)
                      (Equal (Option ResourceError) second (None ResourceError))
                      (λall.
                        first_granted
                          (later (Option ResourceError) (release_chances world))
                          (later_granted (release_chances world) (all.2.2.1)))
                      grants)
                    (released_is_well
                      calm
                      failure
                      (GoesOn options calm total behind world octets end at)
                      cursor
                      (OperandRead (Fed Cursor IOError) fed)
                      first
                      (if_calm
                        calm
                        (Grants world)
                        (Equal (Option ResourceError) first (None ResourceError))
                        (λall. first_granted (release_chances world) (all.2.2.1))
                        grants)
                      (fed_is_well
                        options
                        calm
                        total
                        behind
                        world
                        octets
                        end
                        failure
                        at
                        left
                        (λ_.
                          ((λ_ _ _.Refl, (well.1, (Refl, (Refl, Refl)))),
                            (input,
                              both_grant
                                calm
                                (NeverRefuses ResourceError others)
                                (Grants world)
                                (Grants at)
                                (λreads_on
                                  all.(reads_on,
                                    (later_granted (buffer_chances world) (all.2.1),
                                      (later_granted
                                        (later (Option ResourceError) (release_chances world))
                                        (later_granted (release_chances world) (all.2.2.1)),
                                        all.2.2.2))))
                                (well.2.1)
                                grants)))
                        fed
                        (well.2.2)))
          }
      }
  }

theorem both_grant
      (calm : Bool) (some : Prop) (other : Prop) (claim : Prop) (step : some → other → claim)
    : IfCalm calm some → IfCalm calm other → IfCalm calm claim =
  match calm {
    True ↦ step;
    False ↦ λ_ _. Proved
  }
```

```ken
theorem same_reason_behind
      (end : Option ResourceError)
    : Equal (Option ResourceError) (reason_behind ResourceError same_reason end) end =
  match end {
    None ↦ Proved;
    Some _ ↦ Refl
  }

-- A file, with its opening, its buffer and both releases.
theorem file_ended_is_well
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (behind : Octets)
      (world : World)
      (octets : Octets)
      (end : Option IOError)
      (failure : Option ResourceError)
      (cursor : Cursor)
      (input : InputIs octets end (standard_input world))
      (grants : IfCalm calm (Grants world))
      (ended : Prod (Fed Cursor IOError) (Feeding ResourceError))
      (well : ReadWell
        ResourceError
        options
        calm
        total
        behind
        (standard_error world)
        failure
        ended)
      (refused : Option ResourceError)
    : IfCalm calm (Equal (Option ResourceError) refused (None ResourceError))
      → AnswerWell options calm total behind world octets end failure cursor
        (operand_ended (Fed Cursor IOError) (buffer_spent world) refused ended) =
  match refused {
    None ↦
      λ_.
        file_done_is_well
          options
          calm
          total
          behind
          world
          octets
          end
          failure
          cursor
          input
          grants
          ended
          well;
    Some error ↦
      λgranted.
        released_is_well
          calm
          failure
          (GoesOn
            options
            calm
            total
            behind
            world
            octets
            end
            (release_spent (buffer_spent world)))
          cursor
          (OperandUnopened (Fed Cursor IOError) error)
          (first_release (buffer_spent world))
          (if_calm
            calm
            (Grants world)
            (Equal
              (Option ResourceError)
              (first_release (buffer_spent world))
              (None ResourceError))
            (λall. first_granted (release_chances world) (all.2.2.1))
            grants)
          (if_calm
            calm
            (Equal (Option ResourceError) (Some ResourceError error) (None ResourceError))
            (And
              (Equal (Option ResourceError) failure (Some ResourceError error))
              (GoesOn
                options
                calm
                total
                behind
                world
                octets
                end
                (release_spent (buffer_spent world))
                cursor))
            (λno. absurd no)
            granted)
  }

fn file_told
      (options : Options) (cursor : Cursor) (cap : Nat) (name : Bytes) (world : World)
    : Prod (OperandAnswer (Fed Cursor IOError)) World =
  operand_told
    (Fed Cursor IOError)
    World
    after
    says
    cap
    name
    (fed_file Cursor IOError World after says (piece_told options) cursor)
    world

theorem file_is_well
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (behind : Octets)
      (world : World)
      (octets : Octets)
      (end : Option IOError)
      (cursor : Cursor)
      (cap : Nat)
      (name : Bytes)
      (content : Octets)
      (error : Option ResourceError)
      (metadata : Result ResourceError FileMetadata)
      (kept : Keeps
        options
        calm
        total
        cursor
        (list_append UInt8 content behind)
        (standard_output world))
      (input : InputIs octets end (standard_input world))
      (grants : IfCalm calm (Grants world))
      (short : IfCalm calm (Within content most_turns))
      (found : Equal
        (Result FileError ModelFile)
        (found_at world cap name ResourceOpenMode.ResourceRead)
        (Ok FileError ModelFile (MkModelFile content error metadata)))
    : AnswerWell options calm total behind world octets end error cursor
        (file_told options cursor cap name world) =
  let ended : Prod (Fed Cursor IOError) (Feeding ResourceError) =
    feeding_told
      Cursor
      IOError
      ResourceError
      same_reason
      error
      (room_of piece_length)
      (piece_written options)
      most_turns
      cursor
      (feeding_starts world content)
  in
    J
      (λanswered _. AnswerWell options calm total behind world octets end error cursor answered)
      (file_ended_is_well
        options
        calm
        total
        behind
        world
        octets
        end
        error
        cursor
        input
        grants
        ended
        (J
          (λfailure _.
            ReadWell
              ResourceError
              options
              calm
              total
              behind
              (standard_error world)
              failure
              ended)
          (input_is_printed
            ResourceError
            same_reason
            options
            calm
            total
            behind
            content
            error
            most_turns
            cursor
            (read_chances world)
            empty_window
            (standard_output world)
            (standard_error world)
            kept
            (if_calm
              calm
              (Grants world)
              (NeverRefuses ResourceError (read_chances world))
              (λall. all.1)
              grants)
            short)
          (same_reason_behind error))
        (first_chance ResourceError (buffer_chances world))
        (if_calm
          calm
          (Grants world)
          (Equal
            (Option ResourceError)
            (first_chance ResourceError (buffer_chances world))
            (None ResourceError))
          (λall. first_granted (buffer_chances world) (all.2.1))
          grants))
      (sym
        (Prod (OperandAnswer (Fed Cursor IOError)) World)
        (file_told options cursor cap name world)
        (operand_ended
          (Fed Cursor IOError)
          (buffer_spent world)
          (first_chance ResourceError (buffer_chances world))
          ended)
        (operand_ends
          (Fed Cursor IOError)
          world
          cap
          name
          content
          error
          metadata
          (fed_file Cursor IOError World after says (piece_told options) cursor)
          ended
          found
          (feed_reads_the_file
            Cursor
            IOError
            (buffer_spent world)
            error
            metadata
            (piece_told options)
            (piece_written options)
            (file_pieces options (buffer_spent world) error metadata)
            most_turns
            cursor
            (feeding_starts world content))))

theorem file_pieces
      (options : Options)
      (world : World)
      (end : Option ResourceError)
      (metadata : Result ResourceError FileMetadata)
      (cursor : Cursor)
      (piece : Bytes)
      (reads : List (Chance ResourceError))
      (left : Octets)
      (window : Window)
      (outputs : Outputs)
    : Equal
        (Prod (Turn Cursor IOError) World)
        (piece_told
          options
          cursor
          piece
          (file_world world end metadata (MkFeeding ResourceError reads left window outputs)))
        (with_world
          (Turn Cursor IOError)
          Outputs
          World
          (outputs_in ResourceError (file_world world end metadata) reads left window)
          (piece_written options cursor piece outputs)) =
  match outputs {
    MkOutputs out err ↦
      rendered_in_file
        world
        end
        metadata
        reads
        left
        window
        out
        err
        (chunk_rendered options cursor piece)
  }
```

```ken
-- Standard input.
fn input_told
      (options : Options) (cursor : Cursor) (world : World)
    : Prod (OperandAnswer (Fed Cursor IOError)) World =
  with_result
    (Fed Cursor IOError)
    (OperandAnswer (Fed Cursor IOError))
    World
    (OperandRead (Fed Cursor IOError))
    (fed_input Cursor IOError World after says (piece_told options) cursor world)

theorem input_done_is_well
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (behind : Octets)
      (world : World)
      (end : Option IOError)
      (failure : Option ResourceError)
      (cursor : Cursor)
      (grants : IfCalm calm (Grants world))
      (ended : Prod (Fed Cursor IOError) (Feeding IOError))
    : ReadWell IOError options calm total behind (standard_error world) failure ended
      → AnswerWell options calm total behind world
        (Nil UInt8)
        end failure cursor
        (with_result
          (Fed Cursor IOError)
          (OperandAnswer (Fed Cursor IOError))
          World
          (OperandRead (Fed Cursor IOError))
          (with_world
            (Fed Cursor IOError)
            (Feeding IOError)
            World
            (input_world world end)
            ended)) =
  match ended {
    MkProd fed feeding ↦
      match feeding {
        MkFeeding others left window outputs ↦
          match outputs {
            MkOutputs out last ↦
              λwell.
                let at : World =
                  input_world
                    world
                    end
                    (MkFeeding IOError others left window (MkOutputs out last))
                in
                  fed_is_well
                    options
                    calm
                    total
                    behind
                    world
                    (Nil UInt8)
                    end
                    failure
                    at
                    left
                    (λnone.
                      ((λ_ _ _.Refl, (well.1, (Refl, (Refl, Refl)))),
                        (input_at_its_end left end others none,
                          both_grant
                            calm
                            (NeverRefuses IOError others)
                            (Grants world)
                            (Grants at)
                            (λreads_on all.(all.1, (all.2.1, (all.2.2.1, reads_on))))
                            (well.2.1)
                            grants)))
                    fed
                    (well.2.2)
          }
      }
  }

theorem input_at_its_end
      (left : Octets)
      (end : Option IOError)
      (chances : List (Chance IOError))
      (none : Equal Octets left (Nil UInt8))
    : InputIs (Nil UInt8) end (MkModelInput left end chances) =
  (none, Refl)

theorem input_pieces
      (options : Options)
      (world : World)
      (end : Option IOError)
      (cursor : Cursor)
      (piece : Bytes)
      (reads : List (Chance IOError))
      (left : Octets)
      (window : Window)
      (outputs : Outputs)
    : Equal
        (Prod (Turn Cursor IOError) World)
        (piece_told
          options
          cursor
          piece
          (input_world world end (MkFeeding IOError reads left window outputs)))
        (with_world
          (Turn Cursor IOError)
          Outputs
          World
          (outputs_in IOError (input_world world end) reads left window)
          (piece_written options cursor piece outputs)) =
  match outputs {
    MkOutputs out err ↦
      rendered_in_input
        world
        end
        reads
        left
        window
        out
        err
        (chunk_rendered options cursor piece)
  }

theorem input_is_well
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (behind : Octets)
      (octets : Octets)
      (end : Option IOError)
      (cursor : Cursor)
      (world : World)
    : Keeps options calm total cursor (list_append UInt8 octets behind) (standard_output world)
      → InputIs octets end (standard_input world)
      → IfCalm calm (Grants world)
      → IfCalm calm (Within octets most_turns)
      → AnswerWell options calm total behind world
        (Nil UInt8)
        end
        (host_failure end)
        cursor
        (input_told options cursor world) =
  match world {
    MkWorld names files buffers reads allocations releases input out err other ↦
      match input {
        MkModelInput left last chances ↦
          λkept is_input grants short.
            J
              (λlast_end _.
                AnswerWell
                  options
                  calm
                  total
                  behind
                  (MkWorld
                    names
                    files
                    buffers
                    reads
                    allocations
                    releases
                    (MkModelInput left last chances)
                    out
                    err
                    other)
                  (Nil UInt8)
                  last_end
                  (host_failure last_end)
                  cursor
                  (input_told
                    options
                    cursor
                    (MkWorld
                      names
                      files
                      buffers
                      reads
                      allocations
                      releases
                      (MkModelInput left last chances)
                      out
                      err
                      other)))
              (input_feeds
                options
                calm
                total
                behind
                left
                last
                chances
                cursor
                (MkWorld
                  names
                  files
                  buffers
                  reads
                  allocations
                  releases
                  (MkModelInput left last chances)
                  out
                  err
                  other)
                out
                err
                (J
                  (λgiven _.
                    Keeps options calm total cursor (list_append UInt8 given behind) out)
                  kept
                  (sym Octets left octets (is_input.1)))
                grants
                (J
                  (λgiven _. IfCalm calm (Within given most_turns))
                  short
                  (sym Octets left octets (is_input.1))))
              (is_input.2)
      }
  }

-- `world` is the one that `input_world` gives back before the first read.
theorem input_feeds
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (behind : Octets)
      (left : Octets)
      (end : Option IOError)
      (chances : List (Chance IOError))
      (cursor : Cursor)
      (world : World)
      (out : ModelOutput)
      (err : ModelOutput)
      (kept : Keeps options calm total cursor (list_append UInt8 left behind) out)
      (grants : IfCalm
        calm
        (Grants
          (input_world
            world
            end
            (MkFeeding IOError chances left empty_window (MkOutputs out err)))))
      (short : IfCalm calm (Within left most_turns))
    : AnswerWell options calm total behind
        (input_world
          world
          end
          (MkFeeding IOError chances left empty_window (MkOutputs out err)))
        (Nil UInt8)
        end
        (host_failure end)
        cursor
        (input_told
          options
          cursor
          (input_world
            world
            end
            (MkFeeding IOError chances left empty_window (MkOutputs out err)))) =
  let
    feeding : Feeding IOError = MkFeeding IOError chances left empty_window (MkOutputs out err);
    begun : World = input_world world end feeding;
    ended : Prod (Fed Cursor IOError) (Feeding IOError) =
      feeding_told
        Cursor
        IOError
        IOError
        ResourceError.ResourceHostIO
        end
        (room_of piece_length)
        (piece_written options)
        most_turns
        cursor
        feeding
  in
    J
      (λread _.
        AnswerWell
          options
          calm
          total
          behind
          begun
          (Nil UInt8)
          end
          (host_failure end)
          cursor
          (with_result
            (Fed Cursor IOError)
            (OperandAnswer (Fed Cursor IOError))
            World
            (OperandRead (Fed Cursor IOError))
            read))
      (input_done_is_well
        options
        calm
        total
        behind
        begun
        end
        (host_failure end)
        cursor
        grants
        ended
        (input_is_printed
          IOError
          ResourceError.ResourceHostIO
          options
          calm
          total
          behind
          left
          end
          most_turns
          cursor
          chances
          empty_window
          out
          err
          kept
          (if_calm calm (Grants begun) (NeverRefuses IOError chances) (λall. all.2.2.2) grants)
          short))
      (sym
        (Prod (Fed Cursor IOError) World)
        (fed_input Cursor IOError World after says (piece_told options) cursor begun)
        (with_world (Fed Cursor IOError) (Feeding IOError) World (input_world begun end) ended)
        (feed_reads_standard_input
          Cursor
          IOError
          begun
          end
          (piece_told options)
          (piece_written options)
          (input_pieces options begun end)
          most_turns
          cursor
          feeding))

fn octets_of (given : Given) : Octets =
  match given {
    MkGiven _ octets _ ↦ octets
  }

fn failure_of (given : Given) : Option ResourceError =
  match given {
    MkGiven _ _ failure ↦ failure
  }

theorem named_is_well
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (behind : Octets)
      (world : World)
      (octets : Octets)
      (end : Option IOError)
      (cursor : Cursor)
      (cap : Nat)
      (name : Bytes)
      (found : Result FileError ModelFile)
    : Equal
        (Result FileError ModelFile)
        (found_at world cap name ResourceOpenMode.ResourceRead)
        found
      → Keeps options calm total cursor
        (list_append UInt8 (octets_of (file_gives name found)) behind)
        (standard_output world)
      → InputIs octets end (standard_input world)
      → IfCalm calm (Grants world)
      → IfCalm calm (Within (octets_of (file_gives name found)) most_turns)
      → AnswerWell options calm total behind world octets end
        (failure_of (file_gives name found))
        cursor
        (file_told options cursor cap name world) =
  match found {
    Ok file ↦
      match file {
        MkModelFile content error metadata ↦
          λis_found kept input grants short.
            file_is_well
              options
              calm
              total
              behind
              world
              octets
              end
              cursor
              cap
              name
              content
              error
              metadata
              kept
              input
              grants
              short
              is_found
      };
    Err refusal ↦
      match refusal {
        MkFileError operation resource cause ↦
          λis_found kept input grants _.
            J
              (λanswered _.
                AnswerWell
                  options
                  calm
                  total
                  behind
                  world
                  octets
                  end
                  (Some ResourceError (ResourceError.ResourceHostIO cause))
                  cursor
                  answered)
              (unopened_is_well
                options
                total
                behind
                world
                octets
                end
                (ResourceError.ResourceHostIO cause)
                cursor
                calm
                kept
                input
                grants)
              (sym
                (Prod (OperandAnswer (Fed Cursor IOError)) World)
                (file_told options cursor cap name world)
                (MkProd
                  (OperandAnswer (Fed Cursor IOError))
                  World
                  (OperandUnopened (Fed Cursor IOError) (ResourceError.ResourceHostIO cause))
                  world)
                (operand_is_refused
                  (Fed Cursor IOError)
                  world
                  cap
                  name
                  operation
                  resource
                  cause
                  (fed_file Cursor IOError World after says (piece_told options) cursor)
                  is_found))
      }
  }

-- Any operand.
fn operand_told_as
      (options : Options)
      (cursor : Cursor)
      (cap : Nat)
      (name : Bytes)
      (world : World)
      (kind : OperandKind)
    : Prod (OperandAnswer (Fed Cursor IOError)) World =
  told_of_kind
    (Fed Cursor IOError)
    World
    after
    says
    cap
    name
    (fed_input Cursor IOError World after says (piece_told options) cursor)
    (fed_file Cursor IOError World after says (piece_told options) cursor)
    world
    kind

theorem operand_is_well
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (behind : Octets)
      (world : World)
      (octets : Octets)
      (end : Option IOError)
      (cursor : Cursor)
      (cap : Nat)
      (name : Bytes)
      (kind : OperandKind)
    : Keeps options calm total cursor
        (list_append
          UInt8
          (octets_of (one_given (names_of world cap) octets end name kind))
          behind)
        (standard_output world)
      → InputIs octets end (standard_input world)
      → IfCalm calm (Grants world)
      → IfCalm calm
        (Within (octets_of (one_given (names_of world cap) octets end name kind)) most_turns)
      → AnswerWell options calm total behind world
        (input_after octets kind)
        end
        (failure_of (one_given (names_of world cap) octets end name kind))
        cursor
        (operand_told_as options cursor cap name world kind) =
  match kind {
    StandardInput ↦ input_is_well options calm total behind octets end cursor world;
    NoFile ↦
      λkept input grants _.
        unopened_is_well
          options
          total
          behind
          world
          octets
          end
          (ResourceError.ResourceHostIO IOError.NotFound)
          cursor
          calm
          kept
          input
          grants;
    NamedFile ↦
      named_is_well
        options
        calm
        total
        behind
        world
        octets
        end
        cursor
        cap
        name
        (found_at world cap name ResourceOpenMode.ResourceRead)
        Refl
  }
```

## A failure stays

Once an operand has failed, the program does not end with 0, whatever comes.

```ken
-- The host with the model of `Capability.System.HostModel`.
fn on_host
      (number : (k : ResourceKind) → Resource k → Nat)
      (cap_number : Cap ReadOnly → Nat)
      (host : HostAnswers ReadOnly World)
      (agrees : HostAgrees ReadOnly World number cap_number host says)
    : ModelHost ReadOnly World =
  MkModelHost ReadOnly World number cap_number host after says agrees

theorem run_rendered
      (number : (k : ResourceKind) → Resource k → Nat)
      (cap_number : Cap ReadOnly → Nat)
      (host : HostAnswers ReadOnly World)
      (agrees : HostAgrees ReadOnly World number cap_number host says)
      (world : World)
      (rendered : Rendered)
    : Equal
        (Prod (Turn Cursor IOError) World)
        (run_on
          ReadOnly
          World
          (Turn Cursor IOError)
          (on_host number cap_number host agrees)
          world
          (write_rendered rendered))
        (rendered_told rendered world) =
  match rendered {
    MkRendered output next ↦
      run_converted
        ReadOnly
        World
        (Result IOError Unit)
        (Turn Cursor IOError)
        (on_host number cap_number host agrees)
        world
        (put output)
        (written_turn next)
        (asked
          World
          after
          says
          world
          (AskConsole (ConsoleOp.Write ConsoleStream.Stdout output)))
        (run_host_console_write
          ReadOnly
          World
          (on_host number cap_number host agrees)
          world
          ConsoleStream.Stdout
          output)
  }

theorem run_operand
      (number : (k : ResourceKind) → Resource k → Nat)
      (cap_number : Cap ReadOnly → Nat)
      (host : HostAnswers ReadOnly World)
      (agrees : HostAgrees ReadOnly World number cap_number host says)
      (cap : Cap ReadOnly)
      (options : Options)
      (cursor : Cursor)
      (name : Bytes)
      (world : World)
    : Equal
        (Prod (OperandAnswer (Fed Cursor IOError)) World)
        (run_on
          ReadOnly
          World
          (OperandAnswer (Fed Cursor IOError))
          (on_host number cap_number host agrees)
          world
          (feedOperand ReadOnly Cursor IOError cap name (write_piece options) cursor))
        (operand_told_as options cursor (cap_number cap) name world (operand_kind name)) =
  run_host_feed_operand
    ReadOnly
    World
    Cursor
    IOError
    (on_host number cap_number host agrees)
    cap
    name
    (write_piece options)
    (piece_told options)
    (λstate piece at.
      run_rendered number cap_number host agrees at (chunk_rendered options state piece))
    cursor
    world

-- For a step of which nothing has to be known.
fn Anything (r : Type) (_ : Prod r World) : Prop = Top

-- A program that has failed once does not end with 0.
fn Fails (code : ExitCode) : Prop =
  match code {
    ExitCode.Success ↦ Bottom;
    ExitCode.Failure _ ↦ Top
  }

fn EndsFailed (ended : Prod ExitCode World) : Prop =
  match ended {
    MkProd code _ ↦ Fails code
  }

theorem complaint_fails
      (number : (k : ResourceKind) → Resource k → Nat)
      (cap_number : Cap ReadOnly → Nat)
      (host : HostAnswers ReadOnly World)
      (agrees : HostAgrees ReadOnly World number cap_number host says)
      (world : World)
      (message : Bytes)
      (silent : Bool)
    : EndsFailed
        (run_on
          ReadOnly
          World
          ExitCode
          (on_host number cap_number host agrees)
          world
          (fail_unless_silent silent message)) =
  match silent {
    True ↦ Proved;
    False ↦
      then_holds
        ReadOnly
        World
        (Result IOError Unit)
        ExitCode
        (on_host number cap_number host agrees)
        world
        (report message)
        (λ_. host_pure ReadOnly ExitCode (ExitCode.Failure 1))
        (Anything (Result IOError Unit))
        EndsFailed
        Proved
        (λ_ _ _. Proved)
  }

theorem failed_write_fails
      (number : (k : ResourceKind) → Resource k → Nat)
      (cap_number : Cap ReadOnly → Nat)
      (host : HostAnswers ReadOnly World)
      (agrees : HostAgrees ReadOnly World number cap_number host says)
      (world : World)
      (cause : IOError)
    : EndsFailed
        (run_on
          ReadOnly
          World
          ExitCode
          (on_host number cap_number host agrees)
          world
          (write_failed cause)) =
  complaint_fails
    number
    cap_number
    host
    agrees
    world
    (write_problem cause)
    (is_broken_pipe cause)

theorem stays_failed
      (number : (k : ResourceKind) → Resource k → Nat)
      (cap_number : Cap ReadOnly → Nat)
      (host : HostAnswers ReadOnly World)
      (agrees : HostAgrees ReadOnly World number cap_number host says)
      (cap : Cap ReadOnly)
      (options : Options)
      (names : List Bytes)
    : (cursor : Cursor)
      → (code : ExitCode)
      → (world : World)
      → Fails code
      → EndsFailed
        (run_on
          ReadOnly
          World
          ExitCode
          (on_host number cap_number host agrees)
          world
          (cat_each cap options cursor code names)) =
  match names {
    Nil ↦
      λcursor code world failed.
        then_holds
          ReadOnly
          World
          (Result IOError Unit)
          ExitCode
          (on_host number cap_number host agrees)
          world
          (put (list_to_bytes (held_back cursor)))
          (end_after code)
          (Anything (Result IOError Unit))
          EndsFailed
          Proved
          (λwritten at _. ended_fails number cap_number host agrees code at failed written);
    Cons name rest ↦
      λcursor code world failed.
        then_holds
          ReadOnly
          World
          (OperandAnswer (Fed Cursor IOError))
          ExitCode
          (on_host number cap_number host agrees)
          world
          (feedOperand ReadOnly Cursor IOError cap name (write_piece options) cursor)
          (λanswer. cat_after cap options name code rest (outcome cursor answer))
          (Anything (OperandAnswer (Fed Cursor IOError)))
          EndsFailed
          Proved
          (λanswer at _.
            outcome_fails
              number
              cap_number
              host
              agrees
              cap
              options
              name
              code
              rest
              (stays_failed number cap_number host agrees cap options rest)
              at
              failed
              (outcome cursor answer))
  }

theorem ended_fails
      (number : (k : ResourceKind) → Resource k → Nat)
      (cap_number : Cap ReadOnly → Nat)
      (host : HostAnswers ReadOnly World)
      (agrees : HostAgrees ReadOnly World number cap_number host says)
      (code : ExitCode)
      (at : World)
      (failed : Fails code)
      (written : Result IOError Unit)
    : EndsFailed
        (run_on
          ReadOnly
          World
          ExitCode
          (on_host number cap_number host agrees)
          at
          (end_after code written)) =
  match written {
    Err cause ↦ failed_write_fails number cap_number host agrees at cause;
    Ok _ ↦ failed
  }

theorem outcome_fails
      (number : (k : ResourceKind) → Resource k → Nat)
      (cap_number : Cap ReadOnly → Nat)
      (host : HostAnswers ReadOnly World)
      (agrees : HostAgrees ReadOnly World number cap_number host says)
      (cap : Cap ReadOnly)
      (options : Options)
      (name : Bytes)
      (code : ExitCode)
      (rest : List Bytes)
      (later_fails : (cursor : Cursor)
        → (code : ExitCode)
        → (world : World)
        → Fails
        code
        → EndsFailed
        (run_on
          ReadOnly
          World
          ExitCode
          (on_host number cap_number host agrees)
          world
          (cat_each cap options cursor code rest)))
      (at : World)
      (failed : Fails code)
      (ended : Outcome)
    : EndsFailed
        (run_on
          ReadOnly
          World
          ExitCode
          (on_host number cap_number host agrees)
          at
          (cat_after cap options name code rest ended)) =
  match ended {
    WriteFailed cause ↦ failed_write_fails number cap_number host agrees at cause;
    Copied next problem ↦
      match problem {
        None ↦ later_fails next code at failed;
        Some why ↦
          then_holds
            ReadOnly
            World
            (Result IOError Unit)
            ExitCode
            (on_host number cap_number host agrees)
            at
            (report (about name why))
            (λ_. cat_each cap options next (ExitCode.Failure 1) rest)
            (Anything (Result IOError Unit))
            EndsFailed
            Proved
            (λ_ world _. later_fails next (ExitCode.Failure 1) world Proved)
      }
  }
```

## How a run ends

`RunEnds` says what the two theorems claim at the end, one for each value of
`calm`. After the last operand a CR that is still held is written.

```ken
-- How the run ends, from a world `start`, with `code` so far. `well` says that no operand
-- fails.
fn RunEnds
      (calm : Bool)
      (code : ExitCode)
      (well : Bool)
      (total : Octets)
      (errors : Octets)
      (start : World)
      (ended : Prod ExitCode World)
    : Prop =
  match ended {
    MkProd last_code last ↦
      match calm {
        True ↦
          And (Equal ExitCode last_code (code_after code well))
          (And (Equal Octets (accepted (standard_output last)) total)
          (And (Equal Octets (accepted (standard_error last)) errors)
          (And (Equal (List OpenFile) (open_files last) (open_files start))
          (And (Equal (List OpenBuffer) (open_buffers last) (open_buffers start))
          (Equal Bool (other_visited last) (other_visited start))))));
        False ↦
          match last_code {
            ExitCode.Failure _ ↦ Top;
            ExitCode.Success ↦
              And (IsTrue well)
              (And (Equal Octets (accepted (standard_output last)) total)
              (Equal ModelOutput (standard_error last) (standard_error start)))
          }
      }
  }

fn code_after (code : ExitCode) (well : Bool) : ExitCode =
  match well {
    True ↦ code;
    False ↦ ExitCode.Failure 1
  }

theorem failed_end
      (code : ExitCode)
      (well : Bool)
      (total : Octets)
      (errors : Octets)
      (start : World)
      (calm : Bool)
      (ended : Prod ExitCode World)
    : IfCalm calm Bottom → EndsFailed ended → RunEnds calm code well total errors start ended =
  match ended {
    MkProd last_code _ ↦
      match calm {
        True ↦ λno _. absurd no;
        False ↦
          match last_code {
            ExitCode.Success ↦ λ_ no. absurd no;
            ExitCode.Failure _ ↦ λ_ _. Proved
          }
      }
  }

theorem ended_so
      (total : Octets)
      (errors : Octets)
      (start : World)
      (last : World)
      (out : Equal Octets (accepted (standard_output last)) total)
      (err : Equal ModelOutput (standard_error last) (standard_error start))
      (no_more : Equal Octets (accepted (standard_error last)) errors)
      (handles : And (Equal (List OpenFile) (open_files last) (open_files start))
        (And (Equal (List OpenBuffer) (open_buffers last) (open_buffers start))
        (Equal Bool (other_visited last) (other_visited start))))
      (calm : Bool)
      (code : ExitCode)
    : RunEnds calm code True total errors start (MkProd ExitCode World code last) =
  match calm {
    True ↦ (same_code code, (out, (no_more, handles)));
    False ↦
      match code {
        ExitCode.Success ↦ (Proved, (out, err));
        ExitCode.Failure _ ↦ Proved
      }
  }

theorem same_code (code : ExitCode) : Equal ExitCode code code =
  match code {
    ExitCode.Success ↦ Proved;
    ExitCode.Failure _ ↦ Refl
  }

-- After the last operand: a held CR is written.
theorem end_runs
      (number : (k : ResourceKind) → Resource k → Nat)
      (cap_number : Cap ReadOnly → Nat)
      (host : HostAnswers ReadOnly World)
      (agrees : HostAgrees ReadOnly World number cap_number host says)
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (cursor : Cursor)
      (code : ExitCode)
      (world : World)
      (kept : Keeps options calm total cursor (Nil UInt8) (standard_output world))
    : RunEnds calm code True total
        (list_append UInt8 (accepted (standard_error world)) (Nil UInt8))
        world
        (run_on
          ReadOnly
          World
          ExitCode
          (on_host number cap_number host agrees)
          world
          (cat_end cursor code)) =
  let octets : Octets =
    bytes_to_list (list_to_bytes (held_back cursor))
  in
    J
      (λended _.
        RunEnds
          calm
          code
          True
          total
          (list_append UInt8 (accepted (standard_error world)) (Nil UInt8))
          world
          ended)
      (end_written
        number
        cap_number
        host
        agrees
        options
        calm
        total
        cursor
        code
        world
        (standard_output world)
        kept)
      (sym
        (Prod ExitCode World)
        (run_on
          ReadOnly
          World
          ExitCode
          (on_host number cap_number host agrees)
          world
          (cat_end cursor code))
        (run_next
          ReadOnly
          World
          (Result IOError Unit)
          ExitCode
          (on_host number cap_number host agrees)
          (end_after code)
          (MkProd
            (Result IOError Unit)
            World
            (written_answer (standard_output world) octets)
            (with_output world (written_output (standard_output world) octets))))
        (run_then
          ReadOnly
          World
          (Result IOError Unit)
          ExitCode
          (on_host number cap_number host agrees)
          world
          (put (list_to_bytes (held_back cursor)))
          (end_after code)
          (MkProd
            (Result IOError Unit)
            World
            (written_answer (standard_output world) octets)
            (with_output world (written_output (standard_output world) octets)))
          (run_host_console_write
            ReadOnly
            World
            (on_host number cap_number host agrees)
            world
            ConsoleStream.Stdout
            (list_to_bytes (held_back cursor)))))

theorem end_written
      (number : (k : ResourceKind) → Resource k → Nat)
      (cap_number : Cap ReadOnly → Nat)
      (host : HostAnswers ReadOnly World)
      (agrees : HostAgrees ReadOnly World number cap_number host says)
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (cursor : Cursor)
      (code : ExitCode)
      (world : World)
      (out : ModelOutput)
    : Keeps options calm total cursor (Nil UInt8) out
      → RunEnds calm code True total
        (list_append UInt8 (accepted (standard_error world)) (Nil UInt8))
        world
        (run_next
          ReadOnly
          World
          (Result IOError Unit)
          ExitCode
          (on_host number cap_number host agrees)
          (end_after code)
          (MkProd
            (Result IOError Unit)
            World
            (written_answer out (bytes_to_list (list_to_bytes (held_back cursor))))
            (with_output
              world
              (written_output out (bytes_to_list (list_to_bytes (held_back cursor))))))) =
  match out {
    MkModelOutput open before writes ↦
      match open {
        False ↦ λno. absurd no;
        True ↦
          λkept.
            let octets : Octets =
              bytes_to_list (list_to_bytes (held_back cursor))
            in
              end_delivered
                number
                cap_number
                host
                agrees
                calm
                total
                code
                world
                before
                octets
                (J
                  (λwhole _. Equal Octets (list_append UInt8 before octets) whole)
                  (cong
                    Octets
                    Octets
                    octets
                    (still_printed options cursor (Nil UInt8))
                    (list_append UInt8 before)
                    (trans
                      Octets
                      octets
                      (held_back cursor)
                      (still_printed options cursor (Nil UInt8))
                      (list_bytes_roundtrip (held_back cursor))
                      (nothing_left_to_print options cursor)))
                  (kept.1))
                (delivery writes octets)
                (delivers_all writes octets)
                (if_calm
                  calm
                  (NeverRefuses IOError writes)
                  (DeliversWell (delivery writes octets))
                  (delivers_well writes octets)
                  (kept.2))
      }
  }

theorem end_delivered
      (number : (k : ResourceKind) → Resource k → Nat)
      (cap_number : Cap ReadOnly → Nat)
      (host : HostAnswers ReadOnly World)
      (agrees : HostAgrees ReadOnly World number cap_number host says)
      (calm : Bool)
      (total : Octets)
      (code : ExitCode)
      (world : World)
      (before : Octets)
      (octets : Octets)
      (kept : Equal Octets (list_append UInt8 before octets) total)
      (given : Delivery)
    : DeliversAll octets given
      → IfCalm calm (DeliversWell given)
      → RunEnds calm code True total
        (list_append UInt8 (accepted (standard_error world)) (Nil UInt8))
        world
        (run_next
          ReadOnly
          World
          (Result IOError Unit)
          ExitCode
          (on_host number cap_number host agrees)
          (end_after code)
          (MkProd
            (Result IOError Unit)
            World
            (delivery_answer given)
            (with_output world (delivered before given)))) =
  match given {
    MkDelivery answer got more ↦
      match answer {
        Err cause ↦
          λ_ refused.
            failed_end
              code
              True
              total
              (list_append UInt8 (accepted (standard_error world)) (Nil UInt8))
              world
              calm
              (run_on
                ReadOnly
                World
                ExitCode
                (on_host number cap_number host agrees)
                (with_output world (MkModelOutput True (list_append UInt8 before got) more))
                (write_failed cause))
              refused
              (failed_write_fails
                number
                cap_number
                host
                agrees
                (with_output world (MkModelOutput True (list_append UInt8 before got) more))
                cause);
        Ok _ ↦
          λsame _.
            ended_so
              total
              (list_append UInt8 (accepted (standard_error world)) (Nil UInt8))
              world
              (with_output world (MkModelOutput True (list_append UInt8 before got) more))
              (J
                (λwhole _. Equal Octets (list_append UInt8 before got) whole)
                (cong Octets Octets got octets (list_append UInt8 before) same)
                kept)
              Refl
              (sym
                Octets
                (list_append UInt8 (accepted (standard_error world)) (Nil UInt8))
                (accepted (standard_error world))
                ((proof right_unit for list_append) UInt8 (accepted (standard_error world))))
              (Refl, (Refl, Refl))
              calm
              code
      }
  }
```

```ken
fn all_of (all : List Given) : Octets =
  match all {
    Nil ↦ Nil UInt8;
    Cons given rest ↦ list_append UInt8 (octets_of given) (all_of rest)
  }

fn name_of (given : Given) : Bytes =
  match given {
    MkGiven name _ _ ↦ name
  }

theorem one_has_its_name
      (stands : Bytes → ResourceOpenMode → Result FileError ModelFile)
      (octets : Octets)
      (end : Option IOError)
      (name : Bytes)
      (kind : OperandKind)
    : Equal Bytes (name_of (one_given stands octets end name kind)) name =
  match kind {
    StandardInput ↦ Refl;
    NoFile ↦ Refl;
    NamedFile ↦ file_has_its_name name (stands name ResourceOpenMode.ResourceRead)
  }

theorem file_has_its_name
      (name : Bytes) (found : Result FileError ModelFile)
    : Equal Bytes (name_of (file_gives name found)) name =
  match found {
    Err error ↦
      match error {
        MkFileError _ _ _ ↦ Refl
      };
    Ok file ↦
      match file {
        MkModelFile _ _ _ ↦ Refl
      }
  }

theorem first_is_short
      (rest : List Given) (given : Given)
    : IsTrue (all_short (Cons Given given rest)) → Within (octets_of given) most_turns =
  match given {
    MkGiven _ octets _ ↦
      λshort.
        within_bound
          octets
          most_turns
          ((proof left for bool_and)
            (lt_nat (list_length UInt8 octets) most_turns)
            (all_short rest)
            short)
  }

theorem others_are_short
      (rest : List Given) (given : Given)
    : IsTrue (all_short (Cons Given given rest)) → IsTrue (all_short rest) =
  match given {
    MkGiven _ octets _ ↦
      λshort.
        (proof right for bool_and)
          (lt_nat (list_length UInt8 octets) most_turns)
          (all_short rest)
          short
  }

-- The end of a run, seen from the world before the last operand, which changed nothing else.
theorem seen_from_before
      (calm : Bool)
      (code : ExitCode)
      (well : Bool)
      (total : Octets)
      (more : Octets)
      (start : World)
      (at : World)
      (same : Same start at)
      (ended : Prod ExitCode World)
    : RunEnds calm code well total
        (list_append UInt8 (accepted (standard_error at)) more)
        at ended
      → RunEnds calm code well total
        (list_append UInt8 (accepted (standard_error start)) more)
        start ended =
  match ended {
    MkProd last_code last ↦
      match calm {
        True ↦
          λend.
            (end.1,
              (end.2.1,
                (J
                  (λerr
                    _.Equal
                    Octets
                    (accepted (standard_error last))
                    (list_append UInt8 (accepted err) more))
                  (end.2.2.1)
                  (same.2.1),
                  (trans
                    (List OpenFile)
                    (open_files last)
                    (open_files at)
                    (open_files start)
                    (end.2.2.2.1)
                    (same.2.2.1),
                    (trans
                      (List OpenBuffer)
                      (open_buffers last)
                      (open_buffers at)
                      (open_buffers start)
                      (end.2.2.2.2.1)
                      (same.2.2.2.1),
                      trans
                        Bool
                        (other_visited last)
                        (other_visited at)
                        (other_visited start)
                        (end.2.2.2.2.2)
                        (same.2.2.2.2))))));
        False ↦
          match last_code {
            ExitCode.Failure _ ↦ λ_. Proved;
            ExitCode.Success ↦
              λend.
                (end.1,
                  (end.2.1,
                    trans
                      ModelOutput
                      (standard_error last)
                      (standard_error at)
                      (standard_error start)
                      (end.2.2)
                      (same.2.1)))
          }
      }
  }

-- The same after an operand that failed, and whose message was written.
theorem seen_from_before_failure
      (code : ExitCode)
      (well : Bool)
      (total : Octets)
      (message : Octets)
      (more : Octets)
      (start : World)
      (at : World)
      (files : Equal (List OpenFile) (open_files at) (open_files start))
      (buffers : Equal (List OpenBuffer) (open_buffers at) (open_buffers start))
      (other : Equal Bool (other_visited at) (other_visited start))
      (written : Equal
        Octets
        (accepted (standard_error at))
        (list_append UInt8 (accepted (standard_error start)) message))
      (ended : Prod ExitCode World)
    : RunEnds True failed_code well total
        (list_append UInt8 (accepted (standard_error at)) more)
        at ended
      → RunEnds True code False total
        (list_append UInt8 (accepted (standard_error start)) (list_append UInt8 message more))
        start ended =
  match ended {
    MkProd last_code last ↦
      λend.
        (trans
          ExitCode
          last_code
          (code_after failed_code well)
          failed_code
          (end.1)
          (a_failure_stays well),
          (end.2.1,
            (trans
              Octets
              (accepted (standard_error last))
              (list_append UInt8 (accepted (standard_error at)) more)
              (list_append
                UInt8
                (accepted (standard_error start))
                (list_append UInt8 message more))
              (end.2.2.1)
              (trans
                Octets
                (list_append UInt8 (accepted (standard_error at)) more)
                (list_append
                  UInt8
                  (list_append UInt8 (accepted (standard_error start)) message)
                  more)
                (list_append
                  UInt8
                  (accepted (standard_error start))
                  (list_append UInt8 message more))
                (cong
                  Octets
                  Octets
                  (accepted (standard_error at))
                  (list_append UInt8 (accepted (standard_error start)) message)
                  (λerrors.list_append UInt8 errors more)
                  written)
                ((proof assoc for list_append)
                  UInt8
                  (accepted (standard_error start))
                  message
                  more)),
              (trans
                (List OpenFile)
                (open_files last)
                (open_files at)
                (open_files start)
                (end.2.2.2.1)
                files,
                (trans
                  (List OpenBuffer)
                  (open_buffers last)
                  (open_buffers at)
                  (open_buffers start)
                  (end.2.2.2.2.1)
                  buffers,
                  trans
                    Bool
                    (other_visited last)
                    (other_visited at)
                    (other_visited start)
                    (end.2.2.2.2.2)
                    other)))))
  }

const failed_code : ExitCode = ExitCode.Failure 1

theorem a_failure_stays
      (well : Bool)
    : Equal ExitCode (code_after failed_code well) failed_code =
  match well {
    True ↦ Proved;
    False ↦ Proved
  }

-- A message, if standard error refuses nothing.
theorem message_written
      (octets : Octets) (err : ModelOutput)
    : WritesOn err
      → And
        (WritesOn (written_output err octets))
        (Equal
          Octets
          (accepted (written_output err octets))
          (list_append UInt8 (accepted err) octets)) =
  match err {
    MkModelOutput open before writes ↦
      match open {
        False ↦ λno. absurd no;
        True ↦
          λcalm.
            message_delivered
              octets
              before
              (delivery writes octets)
              (delivers_all writes octets)
              (delivers_well writes octets calm)
      }
  }

theorem message_delivered
      (octets : Octets) (before : Octets) (given : Delivery)
    : DeliversAll octets given
      → DeliversWell given
      → And
        (WritesOn (delivered before given))
        (Equal Octets (accepted (delivered before given)) (list_append UInt8 before octets)) =
  match given {
    MkDelivery answer got more ↦
      match answer {
        Err _ ↦ λ_ no. absurd no;
        Ok _ ↦ λsame well. (well, cong Octets Octets got octets (list_append UInt8 before) same)
      }
  }
```

## All operands

`each_runs` is the induction over the names. The statement holds for every world
in which the names stand as they stood at the beginning, since each operand
changes the chances, the streams and standard input.

```ken
-- The names stand as they stood at the beginning.
theorem operand_is_well_there
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (behind : Octets)
      (world : World)
      (octets : Octets)
      (end : Option IOError)
      (cursor : Cursor)
      (cap : Nat)
      (name : Bytes)
      (kind : OperandKind)
      (there : Nat → Bytes → ResourceOpenMode → Result FileError ModelFile)
      (same : Equal
        (Nat → Bytes → ResourceOpenMode → Result FileError ModelFile)
        (names_of world)
        there)
    : Keeps options calm total cursor
        (list_append UInt8 (octets_of (one_given (there cap) octets end name kind)) behind)
        (standard_output world)
      → InputIs octets end (standard_input world)
      → IfCalm calm (Grants world)
      → IfCalm calm (Within (octets_of (one_given (there cap) octets end name kind)) most_turns)
      → AnswerWell options calm total behind world
        (input_after octets kind)
        end
        (failure_of (one_given (there cap) octets end name kind))
        cursor
        (operand_told_as options cursor cap name world kind) =
  J
    (λstands _.
      Keeps
        options
        calm
        total
        cursor
        (list_append UInt8 (octets_of (one_given (stands cap) octets end name kind)) behind)
        (standard_output world)
      → InputIs octets end (standard_input world)
      → IfCalm calm (Grants world)
      → IfCalm
        calm
        (Within (octets_of (one_given (stands cap) octets end name kind)) most_turns)
      → AnswerWell
        options
        calm
        total
        behind
        world
        (input_after octets kind)
        end
        (failure_of (one_given (stands cap) octets end name kind))
        cursor
        (operand_told_as options cursor cap name world kind))
    (operand_is_well options calm total behind world octets end cursor cap name kind)
    same

theorem message_then_fails
      (number : (k : ResourceKind) → Resource k → Nat)
      (cap_number : Cap ReadOnly → Nat)
      (host : HostAnswers ReadOnly World)
      (agrees : HostAgrees ReadOnly World number cap_number host says)
      (cap : Cap ReadOnly)
      (options : Options)
      (name : Bytes)
      (code : ExitCode)
      (rest : List Bytes)
      (at : World)
      (next : Cursor)
      (why : ResourceError)
    : EndsFailed
        (run_on
          ReadOnly
          World
          ExitCode
          (on_host number cap_number host agrees)
          at
          (cat_after cap options name code rest (Copied next (Some ResourceError why)))) =
  then_holds
    ReadOnly
    World
    (Result IOError Unit)
    ExitCode
    (on_host number cap_number host agrees)
    at
    (report (about name why))
    (λ_. cat_each cap options next failed_code rest)
    (Anything (Result IOError Unit))
    EndsFailed
    Proved
    (λ_ world _.
      stays_failed number cap_number host agrees cap options rest next failed_code world Proved)

-- An operand that failed: its message, and then the others.
theorem message_runs
      (number : (k : ResourceKind) → Resource k → Nat)
      (cap_number : Cap ReadOnly → Nat)
      (host : HostAnswers ReadOnly World)
      (agrees : HostAgrees ReadOnly World number cap_number host says)
      (cap : Cap ReadOnly)
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (end : Option IOError)
      (there : Nat → Bytes → ResourceOpenMode → Result FileError ModelFile)
      (name : Bytes)
      (rest : List Bytes)
      (later_runs : (cursor : Cursor)
        → (code : ExitCode)
        → (world : World)
        → (octets : Octets)
        → Equal
        (Nat → Bytes → ResourceOpenMode → Result FileError ModelFile)
        (names_of world)
        there
        → Keeps
        options
        calm
        total
        cursor
        (all_of (all_given (there (cap_number cap)) octets end rest))
        (standard_output world)
        → InputIs
        octets
        end
        (standard_input world)
        → IfCalm
        calm
        (Grants world)
        → IfCalm
        calm
        (WritesOn (standard_error world))
        → IfCalm
        calm
        (IsTrue (all_short (all_given (there (cap_number cap)) octets end rest)))
        → RunEnds
        calm
        code
        (nothing_failed (all_given (there (cap_number cap)) octets end rest))
        total
        (list_append
          UInt8
          (accepted (standard_error world))
          (messages (all_given (there (cap_number cap)) octets end rest)))
        world
        (run_on
          ReadOnly
          World
          ExitCode
          (on_host number cap_number host agrees)
          world
          (cat_each cap options cursor code rest)))
      (code : ExitCode)
      (world : World)
      (octets : Octets)
      (at : World)
      (next : Cursor)
      (why : ResourceError)
      (is_calm : Equal Bool calm True)
      (names_stand : Equal
        (Nat → Bytes → ResourceOpenMode → Result FileError ModelFile)
        (names_of world)
        there)
      (goes : GoesOn
        options
        calm
        total
        (all_of (all_given (there (cap_number cap)) octets end rest))
        world
        octets
        end
        at
        next)
      (errors_on : WritesOn (standard_error world))
      (short : IfCalm
        calm
        (IsTrue (all_short (all_given (there (cap_number cap)) octets end rest))))
    : RunEnds True code False total
        (list_append
          UInt8
          (accepted (standard_error world))
          (list_append
            UInt8
            (bytes_to_list (message_line (about name why)))
            (messages (all_given (there (cap_number cap)) octets end rest))))
        world
        (run_on
          ReadOnly
          World
          ExitCode
          (on_host number cap_number host agrees)
          at
          (cat_after cap options name code rest (Copied next (Some ResourceError why)))) =
  let
    h : ModelHost ReadOnly World = on_host number cap_number host agrees;
    message : Octets = bytes_to_list (message_line (about name why));
    told : World = with_error at (written_output (standard_error at) message);
    given : List Given = all_given (there (cap_number cap)) octets end rest;
    ended : Prod ExitCode World =
      run_on ReadOnly World ExitCode h told (cat_each cap options next failed_code rest);
    written : And
      (WritesOn (standard_error told))
      (Equal
        Octets
        (accepted (standard_error told))
        (list_append UInt8 (accepted (standard_error at)) message)) =
      message_written
        message
        (standard_error at)
        (J
          (λerr _. WritesOn err)
          errors_on
          (sym ModelOutput (standard_error at) (standard_error world) (goes.2.1.2.1)))
  in
    J
      (λlast _.
        RunEnds
          True
          code
          False
          total
          (list_append
            UInt8
            (accepted (standard_error world))
            (list_append UInt8 message (messages given)))
          world
          last)
      (seen_from_before_failure
        code
        (nothing_failed given)
        total
        message
        (messages given)
        world
        told
        (goes.2.1.2.2.1)
        (goes.2.1.2.2.2.1)
        (goes.2.1.2.2.2.2)
        (J
          (λerr _.
            Equal
              Octets
              (accepted (standard_error told))
              (list_append UInt8 (accepted err) message))
          (written.2)
          (goes.2.1.2.1))
        ended
        (J
          (λmood _.
            RunEnds
              mood
              failed_code
              (nothing_failed given)
              total
              (list_append UInt8 (accepted (standard_error told)) (messages given))
              told
              ended)
          (later_runs
            next
            failed_code
            told
            octets
            (trans
              (Nat → Bytes → ResourceOpenMode → Result FileError ModelFile)
              (names_of at)
              (names_of world)
              there
              (goes.2.1.1)
              names_stand)
            (goes.1)
            (goes.2.2.1)
            (goes.2.2.2)
            (always calm (WritesOn (standard_error told)) (written.1))
            short)
          is_calm))
      (sym
        (Prod ExitCode World)
        (run_on
          ReadOnly
          World
          ExitCode
          h
          at
          (cat_after cap options name code rest (Copied next (Some ResourceError why))))
        ended
        (run_then
          ReadOnly
          World
          (Result IOError Unit)
          ExitCode
          h
          at
          (report (about name why))
          (λ_. cat_each cap options next failed_code rest)
          (MkProd (Result IOError Unit) World (written_answer (standard_error at) message) told)
          (run_host_console_write
            ReadOnly
            World
            h
            at
            ConsoleStream.Stderr
            (message_line (about name why)))))

theorem always (calm : Bool) (claim : Prop) (held : claim) : IfCalm calm claim =
  match calm {
    True ↦ held;
    False ↦ Proved
  }
```

```ken
-- After one operand, whatever it came to.
theorem outcome_runs
      (number : (k : ResourceKind) → Resource k → Nat)
      (cap_number : Cap ReadOnly → Nat)
      (host : HostAnswers ReadOnly World)
      (agrees : HostAgrees ReadOnly World number cap_number host says)
      (cap : Cap ReadOnly)
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (end : Option IOError)
      (there : Nat → Bytes → ResourceOpenMode → Result FileError ModelFile)
      (name : Bytes)
      (rest : List Bytes)
      (later_runs : (cursor : Cursor)
        → (code : ExitCode)
        → (world : World)
        → (octets : Octets)
        → Equal
        (Nat → Bytes → ResourceOpenMode → Result FileError ModelFile)
        (names_of world)
        there
        → Keeps
        options
        calm
        total
        cursor
        (all_of (all_given (there (cap_number cap)) octets end rest))
        (standard_output world)
        → InputIs
        octets
        end
        (standard_input world)
        → IfCalm
        calm
        (Grants world)
        → IfCalm
        calm
        (WritesOn (standard_error world))
        → IfCalm
        calm
        (IsTrue (all_short (all_given (there (cap_number cap)) octets end rest)))
        → RunEnds
        calm
        code
        (nothing_failed (all_given (there (cap_number cap)) octets end rest))
        total
        (list_append
          UInt8
          (accepted (standard_error world))
          (messages (all_given (there (cap_number cap)) octets end rest)))
        world
        (run_on
          ReadOnly
          World
          ExitCode
          (on_host number cap_number host agrees)
          world
          (cat_each cap options cursor code rest)))
      (code : ExitCode)
      (world : World)
      (octets : Octets)
      (at : World)
      (names_stand : Equal
        (Nat → Bytes → ResourceOpenMode → Result FileError ModelFile)
        (names_of world)
        there)
      (errors_on : IfCalm calm (WritesOn (standard_error world)))
      (short : IfCalm
        calm
        (IsTrue (all_short (all_given (there (cap_number cap)) octets end rest))))
      (given : Given)
      (ended : Outcome)
    : Equal Bytes (name_of given) name
      → OutcomeWell calm
        (failure_of given)
        (GoesOn
          options
          calm
          total
          (all_of (all_given (there (cap_number cap)) octets end rest))
          world
          octets
          end
          at)
        ended
      → RunEnds calm code
        (nothing_failed (Cons Given given (all_given (there (cap_number cap)) octets end rest)))
        total
        (list_append
          UInt8
          (accepted (standard_error world))
          (messages (Cons Given given (all_given (there (cap_number cap)) octets end rest))))
        world
        (run_on
          ReadOnly
          World
          ExitCode
          (on_host number cap_number host agrees)
          at
          (cat_after cap options name code rest ended)) =
  match given {
    MkGiven given_name given_octets failure ↦
      match ended {
        WriteFailed cause ↦
          λ_ broken.
            failed_end
              code
              (nothing_failed
                (Cons
                  Given
                  (MkGiven given_name given_octets failure)
                  (all_given (there (cap_number cap)) octets end rest)))
              total
              (list_append
                UInt8
                (accepted (standard_error world))
                (messages
                  (Cons
                    Given
                    (MkGiven given_name given_octets failure)
                    (all_given (there (cap_number cap)) octets end rest))))
              world
              calm
              (run_on
                ReadOnly
                World
                ExitCode
                (on_host number cap_number host agrees)
                at
                (write_failed cause))
              broken
              (failed_write_fails number cap_number host agrees at cause);
        Copied next problem ↦
          match problem {
            None ↦
              λ_ held.
                J
                  (λfailed_so _.
                    RunEnds
                      calm
                      code
                      (nothing_failed
                        (Cons
                          Given
                          (MkGiven given_name given_octets failed_so)
                          (all_given (there (cap_number cap)) octets end rest)))
                      total
                      (list_append
                        UInt8
                        (accepted (standard_error world))
                        (messages
                          (Cons
                            Given
                            (MkGiven given_name given_octets failed_so)
                            (all_given (there (cap_number cap)) octets end rest))))
                      world
                      (run_on
                        ReadOnly
                        World
                        ExitCode
                        (on_host number cap_number host agrees)
                        at
                        (cat_each cap options next code rest)))
                  (seen_from_before
                    calm
                    code
                    (nothing_failed (all_given (there (cap_number cap)) octets end rest))
                    total
                    (messages (all_given (there (cap_number cap)) octets end rest))
                    world
                    at
                    (held.2.2.1)
                    (run_on
                      ReadOnly
                      World
                      ExitCode
                      (on_host number cap_number host agrees)
                      at
                      (cat_each cap options next code rest))
                    (later_runs
                      next
                      code
                      at
                      octets
                      (trans
                        (Nat → Bytes → ResourceOpenMode → Result FileError ModelFile)
                        (names_of at)
                        (names_of world)
                        there
                        (held.2.2.1.1)
                        names_stand)
                      (held.2.1)
                      (held.2.2.2.1)
                      (held.2.2.2.2)
                      (J
                        (λerr _. IfCalm calm (WritesOn err))
                        errors_on
                        (sym
                          ModelOutput
                          (standard_error at)
                          (standard_error world)
                          (held.2.2.1.2.1)))
                      short))
                  (sym (Option ResourceError) failure (None ResourceError) (held.1));
            Some why ↦
              problem_runs
                number
                cap_number
                host
                agrees
                cap
                options
                calm
                total
                end
                there
                name
                rest
                later_runs
                code
                world
                octets
                at
                names_stand
                errors_on
                short
                given_name
                given_octets
                failure
                next
                why
          }
      }
  }

theorem problem_runs
      (number : (k : ResourceKind) → Resource k → Nat)
      (cap_number : Cap ReadOnly → Nat)
      (host : HostAnswers ReadOnly World)
      (agrees : HostAgrees ReadOnly World number cap_number host says)
      (cap : Cap ReadOnly)
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (end : Option IOError)
      (there : Nat → Bytes → ResourceOpenMode → Result FileError ModelFile)
      (name : Bytes)
      (rest : List Bytes)
      (later_runs : (cursor : Cursor)
        → (code : ExitCode)
        → (world : World)
        → (octets : Octets)
        → Equal
        (Nat → Bytes → ResourceOpenMode → Result FileError ModelFile)
        (names_of world)
        there
        → Keeps
        options
        calm
        total
        cursor
        (all_of (all_given (there (cap_number cap)) octets end rest))
        (standard_output world)
        → InputIs
        octets
        end
        (standard_input world)
        → IfCalm
        calm
        (Grants world)
        → IfCalm
        calm
        (WritesOn (standard_error world))
        → IfCalm
        calm
        (IsTrue (all_short (all_given (there (cap_number cap)) octets end rest)))
        → RunEnds
        calm
        code
        (nothing_failed (all_given (there (cap_number cap)) octets end rest))
        total
        (list_append
          UInt8
          (accepted (standard_error world))
          (messages (all_given (there (cap_number cap)) octets end rest)))
        world
        (run_on
          ReadOnly
          World
          ExitCode
          (on_host number cap_number host agrees)
          world
          (cat_each cap options cursor code rest)))
      (code : ExitCode)
      (world : World)
      (octets : Octets)
      (at : World)
      (names_stand : Equal
        (Nat → Bytes → ResourceOpenMode → Result FileError ModelFile)
        (names_of world)
        there)
      (errors_on : IfCalm calm (WritesOn (standard_error world)))
      (short : IfCalm
        calm
        (IsTrue (all_short (all_given (there (cap_number cap)) octets end rest))))
      (given_name : Bytes)
      (given_octets : Octets)
      (failure : Option ResourceError)
      (next : Cursor)
      (why : ResourceError)
      (named : Equal Bytes given_name name)
      (held : IfCalm
        calm
        (And
          (Equal (Option ResourceError) failure (Some ResourceError why))
          (GoesOn
            options
            calm
            total
            (all_of (all_given (there (cap_number cap)) octets end rest))
            world
            octets
            end
            at
            next)))
    : RunEnds calm code
        (nothing_failed
          (Cons
            Given
            (MkGiven given_name given_octets failure)
            (all_given (there (cap_number cap)) octets end rest)))
        total
        (list_append
          UInt8
          (accepted (standard_error world))
          (messages
            (Cons
              Given
              (MkGiven given_name given_octets failure)
              (all_given (there (cap_number cap)) octets end rest))))
        world
        (run_on
          ReadOnly
          World
          ExitCode
          (on_host number cap_number host agrees)
          at
          (cat_after cap options name code rest (Copied next (Some ResourceError why)))) =
  by_mood
    (RunEnds
      calm
      code
      (nothing_failed
        (Cons
          Given
          (MkGiven given_name given_octets failure)
          (all_given (there (cap_number cap)) octets end rest)))
      total
      (list_append
        UInt8
        (accepted (standard_error world))
        (messages
          (Cons
            Given
            (MkGiven given_name given_octets failure)
            (all_given (there (cap_number cap)) octets end rest))))
      world
      (run_on
        ReadOnly
        World
        ExitCode
        (on_host number cap_number host agrees)
        at
        (cat_after cap options name code rest (Copied next (Some ResourceError why)))))
    calm
    (λis_calm.
      let known : And
        (Equal (Option ResourceError) failure (Some ResourceError why))
        (GoesOn
          options
          calm
          total
          (all_of (all_given (there (cap_number cap)) octets end rest))
          world
          octets
          end
          at
          next) =
        in_calm
          calm
          (And
            (Equal (Option ResourceError) failure (Some ResourceError why))
            (GoesOn
              options
              calm
              total
              (all_of (all_given (there (cap_number cap)) octets end rest))
              world
              octets
              end
              at
              next))
          is_calm
          held
      in
        J
          (λfailed_so _.
            RunEnds
              calm
              code
              (nothing_failed
                (Cons
                  Given
                  (MkGiven given_name given_octets failed_so)
                  (all_given (there (cap_number cap)) octets end rest)))
              total
              (list_append
                UInt8
                (accepted (standard_error world))
                (messages
                  (Cons
                    Given
                    (MkGiven given_name given_octets failed_so)
                    (all_given (there (cap_number cap)) octets end rest))))
              world
              (run_on
                ReadOnly
                World
                ExitCode
                (on_host number cap_number host agrees)
                at
                (cat_after cap options name code rest (Copied next (Some ResourceError why)))))
          (J
            (λspoken _.
              RunEnds
                calm
                code
                False
                total
                (list_append
                  UInt8
                  (accepted (standard_error world))
                  (list_append
                    UInt8
                    (bytes_to_list (message_line (about spoken why)))
                    (messages (all_given (there (cap_number cap)) octets end rest))))
                world
                (run_on
                  ReadOnly
                  World
                  ExitCode
                  (on_host number cap_number host agrees)
                  at
                  (cat_after
                    cap
                    options
                    name
                    code
                    rest
                    (Copied next (Some ResourceError why)))))
            (J
              (λmood _.
                RunEnds
                  mood
                  code
                  False
                  total
                  (list_append
                    UInt8
                    (accepted (standard_error world))
                    (list_append
                      UInt8
                      (bytes_to_list (message_line (about name why)))
                      (messages (all_given (there (cap_number cap)) octets end rest))))
                  world
                  (run_on
                    ReadOnly
                    World
                    ExitCode
                    (on_host number cap_number host agrees)
                    at
                    (cat_after
                      cap
                      options
                      name
                      code
                      rest
                      (Copied next (Some ResourceError why)))))
              (message_runs
                number
                cap_number
                host
                agrees
                cap
                options
                calm
                total
                end
                there
                name
                rest
                later_runs
                code
                world
                octets
                at
                next
                why
                is_calm
                names_stand
                (known.2)
                (in_calm calm (WritesOn (standard_error world)) is_calm errors_on)
                short)
              (sym Bool calm True is_calm))
            (sym Bytes given_name name named))
          (sym (Option ResourceError) failure (Some ResourceError why) (known.1)))
    (λno.
      failed_end
        code
        (nothing_failed
          (Cons
            Given
            (MkGiven given_name given_octets failure)
            (all_given (there (cap_number cap)) octets end rest)))
        total
        (list_append
          UInt8
          (accepted (standard_error world))
          (messages
            (Cons
              Given
              (MkGiven given_name given_octets failure)
              (all_given (there (cap_number cap)) octets end rest))))
        world
        calm
        (run_on
          ReadOnly
          World
          ExitCode
          (on_host number cap_number host agrees)
          at
          (cat_after cap options name code rest (Copied next (Some ResourceError why))))
        (not_calm calm Bottom no)
        (message_then_fails
          number
          cap_number
          host
          agrees
          cap
          options
          name
          code
          rest
          at
          next
          why))

theorem by_mood
      (claim : Prop) (calm : Bool)
    : (Equal Bool calm True → claim) → (Equal Bool calm False → claim) → claim =
  match calm {
    True ↦ λyes _. yes Proved;
    False ↦ λ_ no. no Proved
  }

theorem in_calm
      (calm : Bool) (claim : Prop)
    : Equal Bool calm True → IfCalm calm claim → claim =
  match calm {
    True ↦ λ_ held. held;
    False ↦ λno _. absurd no
  }

-- All operands.
theorem each_runs
      (number : (k : ResourceKind) → Resource k → Nat)
      (cap_number : Cap ReadOnly → Nat)
      (host : HostAnswers ReadOnly World)
      (agrees : HostAgrees ReadOnly World number cap_number host says)
      (cap : Cap ReadOnly)
      (options : Options)
      (calm : Bool)
      (total : Octets)
      (end : Option IOError)
      (there : Nat → Bytes → ResourceOpenMode → Result FileError ModelFile)
      (names : List Bytes)
    : (cursor : Cursor)
      → (code : ExitCode)
      → (world : World)
      → (octets : Octets)
      → Equal
        (Nat → Bytes → ResourceOpenMode → Result FileError ModelFile)
        (names_of world)
        there
      → Keeps options calm total cursor
        (all_of (all_given (there (cap_number cap)) octets end names))
        (standard_output world)
      → InputIs octets end (standard_input world)
      → IfCalm calm (Grants world)
      → IfCalm calm (WritesOn (standard_error world))
      → IfCalm calm (IsTrue (all_short (all_given (there (cap_number cap)) octets end names)))
      → RunEnds calm code
        (nothing_failed (all_given (there (cap_number cap)) octets end names))
        total
        (list_append
          UInt8
          (accepted (standard_error world))
          (messages (all_given (there (cap_number cap)) octets end names)))
        world
        (run_on
          ReadOnly
          World
          ExitCode
          (on_host number cap_number host agrees)
          world
          (cat_each cap options cursor code names)) =
  match names {
    Nil ↦
      λcursor code world octets _ kept _ _ _ _.
        end_runs number cap_number host agrees options calm total cursor code world kept;
    Cons name rest ↦
      λcursor code world octets names_stand kept input grants errors_on short.
        let
          given : Given =
            one_given (there (cap_number cap)) octets end name (operand_kind name);
          others : List Given =
            all_given (there (cap_number cap)) (input_after octets (operand_kind name)) end rest
        in
          then_holds
            ReadOnly
            World
            (OperandAnswer (Fed Cursor IOError))
            ExitCode
            (on_host number cap_number host agrees)
            world
            (feedOperand ReadOnly Cursor IOError cap name (write_piece options) cursor)
            (λanswer. cat_after cap options name code rest (outcome cursor answer))
            (AnswerWell
              options
              calm
              total
              (all_of others)
              world
              (input_after octets (operand_kind name))
              end
              (failure_of given)
              cursor)
            (RunEnds
              calm
              code
              (nothing_failed (Cons Given given others))
              total
              (list_append
                UInt8
                (accepted (standard_error world))
                (messages (Cons Given given others)))
              world)
            (J
              (λanswered _.
                AnswerWell
                  options
                  calm
                  total
                  (all_of others)
                  world
                  (input_after octets (operand_kind name))
                  end
                  (failure_of given)
                  cursor
                  answered)
              (operand_is_well_there
                options
                calm
                total
                (all_of others)
                world
                octets
                end
                cursor
                (cap_number cap)
                name
                (operand_kind name)
                there
                names_stand
                kept
                input
                grants
                (if_calm
                  calm
                  (IsTrue (all_short (Cons Given given others)))
                  (Within (octets_of given) most_turns)
                  (first_is_short others given)
                  short))
              (sym
                (Prod (OperandAnswer (Fed Cursor IOError)) World)
                (run_on
                  ReadOnly
                  World
                  (OperandAnswer (Fed Cursor IOError))
                  (on_host number cap_number host agrees)
                  world
                  (feedOperand ReadOnly Cursor IOError cap name (write_piece options) cursor))
                (operand_told_as options cursor (cap_number cap) name world (operand_kind name))
                (run_operand number cap_number host agrees cap options cursor name world)))
            (λanswer at well.
              outcome_runs
                number
                cap_number
                host
                agrees
                cap
                options
                calm
                total
                end
                there
                name
                rest
                (each_runs number cap_number host agrees cap options calm total end there rest)
                code
                world
                (input_after octets (operand_kind name))
                at
                names_stand
                errors_on
                (if_calm
                  calm
                  (IsTrue (all_short (Cons Given given others)))
                  (IsTrue (all_short others))
                  (others_are_short others given)
                  short)
                given
                (outcome cursor answer)
                (one_has_its_name (there (cap_number cap)) octets end name (operand_kind name))
                well)
  }
```

## The theorems about the program

```ken
theorem pieces_are_all
      (all : List Given)
    : Equal Octets (input_of (pieces_given all)) (all_of all) =
  match all {
    Nil ↦ Proved;
    Cons given rest ↦ first_piece given rest (pieces_are_all rest)
  }

theorem first_piece
      (given : Given)
      (rest : List Given)
      (same : Equal Octets (input_of (pieces_given rest)) (all_of rest))
    : Equal Octets
        (input_of (pieces_given (Cons Given given rest)))
        (all_of (Cons Given given rest)) =
  match given {
    MkGiven _ octets _ ↦
      J
        (λothers _.
          Equal
            Octets
            (list_append
              UInt8
              (bytes_to_list (list_to_bytes octets))
              (input_of (pieces_given rest)))
            (list_append UInt8 octets others))
        (as_bytes octets (input_of (pieces_given rest)))
        same
  }

-- What is to be printed at the beginning is all of it.
theorem all_is_still_printed
      (options : Options) (all : List Given)
    : Equal Octets
        (still_printed options beginning (all_of all))
        (printed options (pieces_given all)) =
  sym
    Octets
    (printed options (pieces_given all))
    (still_printed options beginning (all_of all))
    (J
      (λoctets _.
        Equal
          Octets
          (printed options (pieces_given all))
          (still_printed options beginning octets))
      (printed_is_still_printed options (pieces_given all))
      (pieces_are_all all))

theorem begins
      (options : Options) (calm : Bool) (octets : Octets) (out : ModelOutput)
    : Equal Bool (is_open out) True
      → IfCalm calm (WritesOn out)
      → Keeps options calm
        (list_append UInt8 (accepted out) (still_printed options beginning octets))
        beginning octets out =
  match out {
    MkModelOutput open _ _ ↦
      match open {
        False ↦ λno _. absurd no;
        True ↦ λ_ writes_on. (Refl, writes_on)
      }
  }

-- The run of `cat` on options and operands.
theorem asked_runs
      (number : (k : ResourceKind) → Resource k → Nat)
      (cap_number : Cap ReadOnly → Nat)
      (host : HostAnswers ReadOnly World)
      (agrees : HostAgrees ReadOnly World number cap_number host says)
      (cap : Cap ReadOnly)
      (options : Options)
      (calm : Bool)
      (world : World)
      (names : List Bytes)
      (open : Equal Bool (is_open (standard_output world)) True)
      (writes_on : IfCalm calm (WritesOn (standard_output world)))
      (grants : IfCalm calm (Grants world))
      (errors_on : IfCalm calm (WritesOn (standard_error world)))
      (input : ModelInput)
    : Equal ModelInput (standard_input world) input
      → IfCalm calm
        (IsTrue (all_short (given_from (names_of world (cap_number cap)) input names)))
      → RunEnds calm ExitCode.Success
        (nothing_failed (given_from (names_of world (cap_number cap)) input names))
        (list_append
          UInt8
          (accepted (standard_output world))
          (printed
            options
            (pieces_given (given_from (names_of world (cap_number cap)) input names))))
        (list_append
          UInt8
          (accepted (standard_error world))
          (messages (given_from (names_of world (cap_number cap)) input names)))
        world
        (run_on
          ReadOnly
          World
          ExitCode
          (on_host number cap_number host agrees)
          world
          (cat_each cap options beginning ExitCode.Success names)) =
  match input {
    MkModelInput octets end chances ↦
      λis_input short.
        let all : List Given =
          all_given (names_of world (cap_number cap)) octets end names
        in
          J
            (λwhole _.
              RunEnds
                calm
                ExitCode.Success
                (nothing_failed all)
                (list_append UInt8 (accepted (standard_output world)) whole)
                (list_append UInt8 (accepted (standard_error world)) (messages all))
                world
                (run_on
                  ReadOnly
                  World
                  ExitCode
                  (on_host number cap_number host agrees)
                  world
                  (cat_each cap options beginning ExitCode.Success names)))
            (each_runs
              number
              cap_number
              host
              agrees
              cap
              options
              calm
              (list_append
                UInt8
                (accepted (standard_output world))
                (still_printed options beginning (all_of all)))
              end
              (names_of world)
              names
              beginning
              ExitCode.Success
              world
              octets
              (λ_ _ _. Refl)
              (begins options calm (all_of all) (standard_output world) open writes_on)
              (J
                (λgiven _. InputIs octets end given)
                (Refl, Refl)
                (sym
                  ModelInput
                  (standard_input world)
                  (MkModelInput octets end chances)
                  is_input))
              grants
              errors_on
              short)
            (all_is_still_printed options all)
  }

theorem names_are_asked
      (operands : List Bytes)
    : Equal (List Bytes) (names_asked operands) (or_standard_input operands) =
  match operands {
    Nil ↦ Refl;
    Cons _ _ ↦ Refl
  }

-- `main` on arguments that ask for these options and operands.
theorem main_runs
      (number : (k : ResourceKind) → Resource k → Nat)
      (cap_number : Cap ReadOnly → Nat)
      (host : HostAnswers ReadOnly World)
      (agrees : HostAgrees ReadOnly World number cap_number host says)
      (cap : Cap ReadOnly)
      (arguments : List Bytes)
      (environment : List (Prod Bytes Bytes))
      (directory : Bytes)
      (world : World)
      (options : Options)
      (operands : List Bytes)
      (asks : Equal
        (Result Ending Asked)
        (read_command_line arguments)
        (Ok Ending Asked (MkAsked options operands)))
      (holds : Prod ExitCode World → Prop)
      (each : holds
        (run_on
          ReadOnly
          World
          ExitCode
          (on_host number cap_number host agrees)
          world
          (cat_each cap options beginning ExitCode.Success (names_asked operands))))
    : holds
        (run_on
          ReadOnly
          World
          ExitCode
          (on_host number cap_number host agrees)
          world
          (main
            (MkProcessInput arguments environment directory)
            (ProgramCaps.MkProgramCaps ReadOnly cap))) =
  let h : ModelHost ReadOnly World =
    on_host number cap_number host agrees
  in
    J
      (λread _. holds (run_on ReadOnly World ExitCode h world (cat cap read)))
      (J
        (λnames _.
          holds
            (run_on
              ReadOnly
              World
              ExitCode
              h
              world
              (cat_each cap options beginning ExitCode.Success names)))
        each
        (names_are_asked operands))
      (sym
        (Result Ending Asked)
        (read_command_line arguments)
        (Ok Ending Asked (MkAsked options operands))
        asks)

theorem writes_on_is_open (out : ModelOutput) : WritesOn out → Equal Bool (is_open out) True =
  match out {
    MkModelOutput open _ _ ↦
      match open {
        False ↦ λno. absurd no;
        True ↦ λ_. Proved
      }
  }

theorem end_is_seen
      (well : Bool)
      (total : Octets)
      (errors : Octets)
      (start : World)
      (ended : Prod ExitCode World)
    : RunEnds True ExitCode.Success well total errors start ended
      → Equal Seen
        (seen ended)
        (MkSeen
          (code_for well)
          total
          errors
          (open_files start)
          (open_buffers start)
          (other_visited start)) =
  match ended {
    MkProd code last ↦ λend. end
  }

theorem prints_every_operand : PrintsEveryOperand =
  λnumber
  cap_number
  host
  agrees
  cap
  arguments
  environment
  directory
  world
  options
  operands
  asks
  short
  calm.
    main_runs
      number
      cap_number
      host
      agrees
      cap
      arguments
      environment
      directory
      world
      options
      operands
      asks
      (λended.
        Equal
          Seen
          (seen ended)
          (all_printed world options (given_in world (cap_number cap) (names_asked operands))))
      (end_is_seen
        (nothing_failed (given_in world (cap_number cap) (names_asked operands)))
        (list_append
          UInt8
          (accepted (standard_output world))
          (printed
            options
            (pieces_given (given_in world (cap_number cap) (names_asked operands)))))
        (list_append
          UInt8
          (accepted (standard_error world))
          (messages (given_in world (cap_number cap) (names_asked operands))))
        world
        (run_on
          ReadOnly
          World
          ExitCode
          (on_host number cap_number host agrees)
          world
          (cat_each cap options beginning ExitCode.Success (names_asked operands)))
        (asked_runs
          number
          cap_number
          host
          agrees
          cap
          options
          True
          world
          (names_asked operands)
          (writes_on_is_open (standard_output world) (calm.2.2.2.2.1))
          (calm.2.2.2.2.1)
          (calm.1, (calm.2.1, (calm.2.2.1, calm.2.2.2.1)))
          (calm.2.2.2.2.2)
          (standard_input world)
          Refl
          short))

theorem end_means
      (options : Options)
      (all : List Given)
      (errors : Octets)
      (start : World)
      (ended : Prod ExitCode World)
    : RunEnds False ExitCode.Success
        (nothing_failed all)
        (list_append
          UInt8
          (accepted (standard_output start))
          (printed options (pieces_given all)))
        errors start ended
      → SuccessMeans start options all ended =
  match ended {
    MkProd code last ↦
      match code {
        ExitCode.Success ↦ λend. end;
        ExitCode.Failure _ ↦ λ_. Proved
      }
  }

theorem success_means_all_was_printed : SuccessMeansAllWasPrinted =
  λnumber
  cap_number
  host
  agrees
  cap
  arguments
  environment
  directory
  world
  options
  operands
  asks
  open.
    main_runs
      number
      cap_number
      host
      agrees
      cap
      arguments
      environment
      directory
      world
      options
      operands
      asks
      (SuccessMeans world options (given_in world (cap_number cap) (names_asked operands)))
      (end_means
        options
        (given_in world (cap_number cap) (names_asked operands))
        (list_append
          UInt8
          (accepted (standard_error world))
          (messages (given_in world (cap_number cap) (names_asked operands))))
        world
        (run_on
          ReadOnly
          World
          ExitCode
          (on_host number cap_number host agrees)
          world
          (cat_each cap options beginning ExitCode.Success (names_asked operands)))
        (asked_runs
          number
          cap_number
          host
          agrees
          cap
          options
          False
          world
          (names_asked operands)
          open
          Proved
          Proved
          Proved
          (standard_input world)
          Refl
          Proved))
```


## The premises can be met

`prints_every_operand` asks for a command line that is read, for operands that
are short enough, and for a host that refuses nothing. Here is a world with all
three: no arguments, and three octets on standard input.

```ken
const no_arguments : List Bytes = Nil Bytes

fn no_files (_ : Nat) (_ : Bytes) (_ : ResourceOpenMode) : Result FileError ModelFile =
  Err FileError ModelFile (MkFileError FileOperation.OpReadFile (None Bytes) IOError.NotFound)

const some_octets : Octets = Cons UInt8 104 (Cons UInt8 105 (Cons UInt8 10 (Nil UInt8)))

const silent : ModelOutput = MkModelOutput True (Nil UInt8) (Nil (Chance IOError))

const calm_world : World =
  MkWorld
    no_files
    (Nil OpenFile)
    (Nil OpenBuffer)
    (Nil (Chance ResourceError))
    (Nil (Option ResourceError))
    (Nil (Option ResourceError))
    (MkModelInput some_octets (None IOError) (Nil (Chance IOError)))
    silent
    silent
    False

theorem asks_nothing
    : Equal
        (Result Ending Asked)
        (read_command_line no_arguments)
        (Ok Ending Asked (MkAsked plain (Nil Bytes))) =
  Refl

theorem nothing_is_refused : NothingRefused calm_world =
  (Proved, (Proved, (Proved, (Proved, (Proved, Proved)))))

theorem all_is_short
      (cap : Nat)
    : IsTrue (all_short (given_in calm_world cap (names_asked (Nil Bytes)))) =
  one_is_short (operand_kind standard_input_name)

-- The kernel does not see that `-` is standard input. Whatever it is, it is short here.
theorem one_is_short
      (kind : OperandKind)
    : IsTrue
        (all_short
          (Cons
            Given
            (one_given (no_files Zero) some_octets (None IOError) standard_input_name kind)
            (Nil Given))) =
  match kind {
    StandardInput ↦ few_are_short;
    NoFile ↦ none_are_short;
    NamedFile ↦ none_are_short
  }

theorem few_are_short
    : IsTrue (bool_and (lt_nat (list_length UInt8 some_octets) most_turns) True) =
  Proved

theorem none_are_short
    : IsTrue (bool_and (lt_nat (list_length UInt8 (Nil UInt8)) most_turns) True) =
  Proved
```
