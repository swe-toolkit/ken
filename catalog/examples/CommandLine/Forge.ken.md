# A tool with subcommands: `forge`

`forge [-v] build [-o FILE] INPUT` and `forge [-v] inspect [-f NAME] [-q]
ARTIFACT` are made up, to show how a tool with subcommands describes its options
with `Capability.Process.Options`. This page has the reading of the command line
and the texts of `--help`, and does not build or inspect anything.

```ken
import Capability.Process.Options
  (Chosen,
    ChosenOperand,
    ChosenOption,
    Described,
    Ending,
    MkSubcommand,
    OwnText,
    Subcommand,
    ValueMustFollow,
    Valueless,
    letter_and_name,
    letters_once,
    misuse,
    only_name,
    options_help,
    read_described,
    read_subcommand,
    subcommands_help)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived (reverse)
```

## The descriptions

The tool has options of its own, and each subcommand has others. So there is one
list for each, and one for the subcommands.

```ken
data Own = Verbose | OwnHelp

data ForBuild = Output | BuildHelp

data ForInspect = Format | Quiet | InspectHelp

data Command = Build | Inspect

const own_options : List (Described Own) =
  Cons
    (Described Own)
    (letter_and_name Own 'v' Proved b"--verbose" Valueless b"show each step" Verbose)
  (Cons (Described Own) (only_name Own b"--help" Valueless b"print this text" OwnHelp)
  (Nil (Described Own)))

const build_options : List (Described ForBuild) =
  Cons
    (Described ForBuild)
    (letter_and_name
      ForBuild
      'o'
      Proved
      b"--output"
      (ValueMustFollow b"FILE")
      b"write to FILE"
      Output)
  (Cons
    (Described ForBuild)
    (only_name ForBuild b"--help" Valueless b"print this text" BuildHelp)
  (Nil (Described ForBuild)))

const inspect_options : List (Described ForInspect) =
  Cons
    (Described ForInspect)
    (letter_and_name
      ForInspect
      'f'
      Proved
      b"--format"
      (ValueMustFollow b"NAME")
      b"the form of the report"
      Format)
  (Cons
    (Described ForInspect)
    (letter_and_name ForInspect 'q' Proved b"--quiet" Valueless b"leave out the headings" Quiet)
  (Cons
    (Described ForInspect)
    (only_name ForInspect b"--help" Valueless b"print this text" InspectHelp)
  (Nil (Described ForInspect))))

const commands : List (Subcommand Command) =
  Cons
    (Subcommand Command)
    (MkSubcommand Command b"build" (Cons Bytes b"build one input" (Nil Bytes)) Build)
  (Cons
    (Subcommand Command)
    (MkSubcommand Command b"inspect" (Cons Bytes b"report on one artifact" (Nil Bytes)) Inspect)
  (Nil (Subcommand Command)))

theorem own_letters_once : Equal Bool (letters_once Own own_options) True = Proved

theorem build_letters_once : Equal Bool (letters_once ForBuild build_options) True = Proved

theorem inspect_letters_once : Equal Bool (letters_once ForInspect inspect_options) True =
  Proved
```

## The reading

The first operand ends the options of the tool, because it names the subcommand.
What follows is read with the options of that subcommand, and a refusal names it:
`Try 'forge build --help' for more information.`

```ken
-- What the user asks for. The first field says whether to show each step.
data Job = BuildJob Bool (Option Bytes) Bytes | InspectJob Bool (Option Bytes) Bool Bytes

-- The settings of a list, and the operands so far, the last one first.
data Seen a = MkSeen a (List Bytes)

data Report = MkReport (Option Bytes) Bool

fn read_forge (argv : List Bytes) : Result Ending Job =
  match read_described Own
    (Seen Bool) b"forge" own_options True own_step
    (MkSeen Bool False (Nil Bytes))
    argv {
    Err ending ↦ Err Ending Job ending;
    Ok seen ↦
      match seen {
        MkSeen verbose words ↦
          with_command verbose (read_subcommand Command b"forge" commands (reverse Bytes words))
      }
  }

fn own_step (seen : Seen Bool) (chosen : Chosen Own) : Result Ending (Seen Bool) =
  match seen {
    MkSeen verbose words ↦
      match chosen {
        ChosenOperand word ↦
          Ok Ending (Seen Bool) (MkSeen Bool verbose (Cons Bytes word words));
        ChosenOption option _ ↦
          match option {
            Verbose ↦ Ok Ending (Seen Bool) (MkSeen Bool True words);
            OwnHelp ↦ Err Ending (Seen Bool) (OwnText forge_help)
          }
      }
  }

fn with_command
      (verbose : Bool) (named : Result Ending (Prod Command (List Bytes)))
    : Result Ending Job =
  match named {
    Err ending ↦ Err Ending Job ending;
    Ok pair ↦
      match pair {
        MkProd command rest ↦
          match command {
            Build ↦
              build_job
                verbose
                (read_described
                  ForBuild
                  (Seen (Option Bytes))
                  b"forge build"
                  build_options
                  False
                  build_step
                  (MkSeen (Option Bytes) (None Bytes) (Nil Bytes))
                  rest);
            Inspect ↦
              inspect_job
                verbose
                (read_described
                  ForInspect
                  (Seen Report)
                  b"forge inspect"
                  inspect_options
                  False
                  inspect_step
                  (MkSeen Report (MkReport (None Bytes) False) (Nil Bytes))
                  rest)
          }
      }
  }

fn build_step
      (seen : Seen (Option Bytes)) (chosen : Chosen ForBuild)
    : Result Ending (Seen (Option Bytes)) =
  match seen {
    MkSeen output words ↦
      match chosen {
        ChosenOperand word ↦
          Ok
            Ending
            (Seen (Option Bytes))
            (MkSeen (Option Bytes) output (Cons Bytes word words));
        ChosenOption option value ↦
          match option {
            Output ↦ Ok Ending (Seen (Option Bytes)) (MkSeen (Option Bytes) value words);
            BuildHelp ↦ Err Ending (Seen (Option Bytes)) (OwnText build_help)
          }
      }
  }

fn inspect_step
      (seen : Seen Report) (chosen : Chosen ForInspect)
    : Result Ending (Seen Report) =
  match seen {
    MkSeen report words ↦
      match report {
        MkReport format quiet ↦
          match chosen {
            ChosenOperand word ↦
              Ok Ending (Seen Report) (MkSeen Report report (Cons Bytes word words));
            ChosenOption option value ↦
              match option {
                Format ↦ Ok Ending (Seen Report) (MkSeen Report (MkReport value quiet) words);
                Quiet ↦ Ok Ending (Seen Report) (MkSeen Report (MkReport format True) words);
                InspectHelp ↦ Err Ending (Seen Report) (OwnText inspect_help)
              }
          }
      }
  }

fn build_job (verbose : Bool) (read : Result Ending (Seen (Option Bytes))) : Result Ending Job =
  match read {
    Err ending ↦ Err Ending Job ending;
    Ok seen ↦
      match seen {
        MkSeen output words ↦ for_one_operand b"forge build" (BuildJob verbose output) words
      }
  }

fn inspect_job (verbose : Bool) (read : Result Ending (Seen Report)) : Result Ending Job =
  match read {
    Err ending ↦ Err Ending Job ending;
    Ok seen ↦
      match seen {
        MkSeen report words ↦
          match report {
            MkReport format quiet ↦
              for_one_operand b"forge inspect" (InspectJob verbose format quiet) words
          }
      }
  }

fn for_one_operand (tool : Bytes) (job : Bytes → Job) (words : List Bytes) : Result Ending Job =
  match words {
    Nil ↦ Err Ending Job (misuse tool b"missing operand");
    Cons last more ↦
      match more {
        Nil ↦ Ok Ending Job (job last);
        Cons _ _ ↦ Err Ending Job (misuse tool b"more than one operand")
      }
  }
```

## The texts of `--help`

Each text is made from the lists above. A new option is a new entry in its list
and an arm in its step, and stands in the help without more.

```ken
const forge_help : Bytes =
  bytes_join
    (Cons Bytes b"usage: forge [OPTION]... COMMAND [ARGUMENT]...\n\n"
    (Cons Bytes (subcommands_help Command commands)
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Own own_options)
    (Nil Bytes)))))

const build_help : Bytes =
  bytes_concat b"usage: forge build [OPTION]... INPUT\n\n" (options_help ForBuild build_options)

const inspect_help : Bytes =
  bytes_concat
    b"usage: forge inspect [OPTION]... ARTIFACT\n\n"
    (options_help ForInspect inspect_options)
```
