# Giving files to another owner or group

`Capability.Filesystem.OwnerChange` is what `chown` and `chgrp` have in common:
the options, the change of an entry or of a whole tree, and the lines of `-v`,
as in GNU coreutils 9.7.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

`chgrp staff f` and `chown :staff f` make the same system call. The two tools
have the same options, and differ in how they read their first operand and in a
few words of their messages. So the rest stands here once, and each tool gives
its name, its help and its way to read an owner.

## Definition

A `Tool` has the name that begins its messages, the text of `--help`, and what
its first operand is: an owner with a group, or a group alone.

```ken
import Capability.Filesystem.Authority (FS, change_entry_owner, change_owner)

import Capability.Filesystem.TreeWalk
  (AllLinks,
    Entering,
    Finished,
    Follows,
    GoIn,
    KeepOut,
    Meeting,
    Met,
    MetLeadingNowhere,
    MkPlace,
    NoLinks,
    NotEntered,
    NotRead,
    NotSeen,
    OperandLinks,
    Place,
    TakeAsEntry,
    Walked,
    Unfinished,
    begins_with_slash,
    entry_metadata,
    file_error_cause,
    is_link,
    is_same_file,
    names_what_is_there,
    target_metadata,
    walk_tree)

import Capability.Process.Exit (host_bind, host_fs, host_pure)

import Capability.Process.Options
  (Ending,
    Given,
    GivenLetter,
    GivenLong,
    GivenOperand,
    MkReading,
    MkValuedName,
    MustTake,
    NoValue,
    OwnText,
    Refusal,
    Takes,
    ValuedName,
    first_operand_ends,
    invalid_letter,
    misuse,
    read_up_to_ending)

import Capability.Process.Report
  (Report, complain, finish, finish_early, no_report, put_text, report_failure, warn)

import Capability.System.ErrorText (errno_text, io_error_text)

import Capability.System.OwnerWords
  (BothShown,
    GroupShown,
    MkNewOwner,
    NewOwner,
    NoOwner,
    NoneShown,
    OwnerIs,
    ReadOwner,
    Shown,
    UserShown,
    group_like,
    nobody_new,
    owner_like,
    owner_shown,
    read_group,
    read_owner)

import Core.Classes.LawfulClasses (bool_and, bool_not, bool_or)

import Core.Logic.Transport (cong)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived (reverse)

import Data.Filesystem.Metadata (metadata_group, metadata_owner)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.ShellEscape (shell_escape_always_bytes)

pub data FirstOperand = OwnerWord | GroupWord

pub data Tool = MkTool Bytes Bytes FirstOperand

export OwnerWord, GroupWord, MkTool
```

### The run

`change_owners` is the whole tool: it reads the arguments, and changes one file
after the other.

The owner of `--from` is looked up where it stands among the arguments. So its
warning comes even if a later argument ends the run, and its error comes before
that of a later argument.

The owner that the files get is known before the first of them is changed.

```ken
pub proc change_owners
      (a : Auth) (cap : Cap a) (tool : Tool) (input : ProcessInput)
    : HostIO a ExitCode
    visits [FS, System, Console] =
  match tool {
    MkTool name help first_operand ↦
      match input {
        MkProcessInput argv environment folder ↦
          match read_up_to_ending Choice Settings name
            (long_names help)
            no_letter_takes
            (first_operand_ends environment)
            (after_argument name)
            no_settings argv {
            MkReading settings ending ↦
              match settings {
                MkSettings switches owners reference operands ↦
                  with_from
                    a
                    name
                    (reverse Bytes owners)
                    nobody_new
                    no_report
                    (λfrom report.
                      match ending {
                        Some early ↦ finish_early a name early;
                        None ↦
                          with_operands
                            a
                            cap
                            name
                            first_operand
                            (is_root folder)
                            switches
                            from
                            reference
                            (reverse Bytes operands)
                            report
                      })
              }
          }
      }
  }

-- What stays the same for all operands: the name of the tool, the switches, whether links are
-- followed for the change, the owner of `--from`, and the new one.
data Job = MkJob Bytes Switches Bool NewOwner NewOwner

fn is_root (folder : Bytes) : Bool =
  match folder {
    b"/" ↦ True;
    _ ↦ False
  }

-- What all these owners ask for together. Of two users or two groups the later one counts.
proc with_from
      (a : Auth)
      (name : Bytes)
      (owners : List Bytes)
      (so_far : NewOwner)
      (report : Report)
      (go_on : NewOwner → Report → HostIO a ExitCode)
    : HostIO a ExitCode
    visits [System, Console] =
  match owners {
    Nil ↦ go_on so_far report;
    Cons word rest ↦
      host_bind
        a
        ReadOwner
        ExitCode
        (read_owner a word)
        (λanswer.
          with_owner
            a
            name
            answer
            report
            (λowner later. with_from a name rest (added so_far owner) later go_on))
  }

fn added (earlier : NewOwner) (later : NewOwner) : NewOwner =
  match earlier {
    MkNewOwner earlier_user earlier_group _ ↦
      match later {
        MkNewOwner user group shown ↦
          MkNewOwner (or_earlier user earlier_user) (or_earlier group earlier_group) shown
      }
  }

fn or_earlier (later : Option Int) (earlier : Option Int) : Option Int =
  match later {
    None ↦ earlier;
    Some _ ↦ later
  }

proc with_owner
      (a : Auth)
      (name : Bytes)
      (answer : ReadOwner)
      (report : Report)
      (go_on : NewOwner → Report → HostIO a ExitCode)
    : HostIO a ExitCode
    visits [Console] =
  match answer {
    NoOwner problem ↦ finish_early a name (Refusal problem);
    OwnerIs warning owner ↦
      match warning {
        None ↦ go_on owner report;
        Some text ↦
          host_bind a Report ExitCode (warn a name text report) (λlater. go_on owner later)
      }
  }

proc with_operands
      (a : Auth)
      (cap : Cap a)
      (name : Bytes)
      (first_operand : FirstOperand)
      (in_root : Bool)
      (switches : Switches)
      (from : NewOwner)
      (reference : Option Bytes)
      (operands : List Bytes)
      (report : Report)
    : HostIO a ExitCode
    visits [FS, System, Console] =
  match follows_for_change switches {
    None ↦ finish_early a name (Refusal b"-R --dereference requires either -H or -L");
    Some followed ↦
      let on_files : List Bytes → NewOwner → Report → HostIO a ExitCode =
        λfiles owner now.
          change_files a cap (MkJob name switches followed from owner) in_root files now
      in
        match operands {
          Nil ↦ finish_early a name (misuse name b"missing operand");
          Cons first rest ↦
            match reference {
              Some file ↦
                host_bind
                  a
                  (Result Bytes NewOwner)
                  ExitCode
                  (owner_of_reference a cap first_operand file)
                  (λfound.
                    match found {
                      Err problem ↦ finish_early a name (Refusal problem);
                      Ok owner ↦ on_files operands owner report
                    });
              None ↦
                match rest {
                  Nil ↦
                    finish_early
                      a
                      name
                      (misuse
                        name
                        (bytes_concat b"missing operand after " (quote_operand_bytes first)));
                  Cons _ _ ↦
                    host_bind
                      a
                      ReadOwner
                      ExitCode
                      (match first_operand {
                        OwnerWord ↦ read_owner a first;
                        GroupWord ↦ read_group a first
                      })
                      (λanswer. with_owner a name answer report (on_files rest))
                }
            }
        }
  }

-- `None` if the options contradict each other.
fn follows_for_change (switches : Switches) : Option Bool =
  match switches {
    MkSwitches walk follows links _ _ _ ↦
      let changes_links : Bool =
        bool_and walk (is_no_links follows)
      in
        match links {
          None ↦ Some Bool (bool_not changes_links);
          Some followed ↦
            match bool_and followed changes_links {
              True ↦ None Bool;
              False ↦ Some Bool followed
            }
        }
  }

fn is_no_links (follows : Follows) : Bool =
  match follows {
    NoLinks ↦ True;
    OperandLinks ↦ False;
    AllLinks ↦ False
  }

proc owner_of_reference
      (a : Auth) (cap : Cap a) (first_operand : FirstOperand) (file : Bytes)
    : HostIO a (Result Bytes NewOwner)
    visits [FS, System] =
  host_bind
    a
    (Result IOError FileMetadata)
    (Result Bytes NewOwner)
    (target_metadata a cap file)
    (λfound.
      match numbers_of found {
        Err cause ↦
          host_pure
            a
            (Result Bytes NewOwner)
            (Err
              Bytes
              NewOwner
              (because b"failed to get attributes of " file (io_error_text cause)));
        Ok numbers ↦
          match numbers {
            MkNumbers user group ↦
              host_bind
                a
                NewOwner
                (Result Bytes NewOwner)
                (match first_operand {
                  OwnerWord ↦ owner_like a user group;
                  GroupWord ↦ group_like a group
                })
                (λowner. host_pure a (Result Bytes NewOwner) (Ok Bytes NewOwner owner))
          }
      })

-- The user and the group that have a file.
data Numbers = MkNumbers Int Int

-- A host that does not tell them leaves nothing to compare or to show.
fn numbers_in (metadata : FileMetadata) : Result IOError Numbers =
  match metadata_owner metadata {
    None ↦ Err IOError Numbers IOError.Unsupported;
    Some user ↦
      match metadata_group metadata {
        None ↦ Err IOError Numbers IOError.Unsupported;
        Some group ↦ Ok IOError Numbers (MkNumbers user group)
      }
  }

fn numbers_of (found : Result IOError FileMetadata) : Result IOError Numbers =
  match found {
    Err cause ↦ Err IOError Numbers cause;
    Ok metadata ↦ numbers_in metadata
  }
```

### Options

| Option | Effect |
|---|---|
| `-R`, `--recursive` | change folders with all that is in them |
| `-P` | follow no link on the way, with `-R`; this is the default |
| `-H` | follow a link that is an operand, with `-R` |
| `-L` | follow every link, with `-R` |
| `-h`, `--no-dereference` | change a link itself |
| `--dereference` | change what a link leads to; the default without `-R -P` |
| `-v`, `--verbose` | print a line for each entry |
| `-c`, `--changes` | print a line for each entry that changes |
| `-f`, `--silent`, `--quiet` | leave out most messages |
| `--from=OWNER` | change only entries of this owner and group |
| `--reference=FILE` | take the owner and the group of FILE |
| `--preserve-root`, `--no-preserve-root` | whether `-R` refuses `/` |
| `--help`, `--version` | print a text about the tool |

Of two options that exclude each other the later one counts, and so does the
later one of two values. Several `--from` add up: `--from=ann --from=:staff` is
`--from=ann:staff`.

```ken
data Says = Nothing | Changes | Everything

data Choice =
  Recursive
  | Follow Follows
  | Dereference Bool
  | Say Says
  | Quietly
  | KeepRoot Bool
  | From
  | Reference
  | Show Bytes
  | Version

-- With -R; which links the walk follows; whether links are followed for the change, if an
-- option says so; what is printed; with -f; and with --preserve-root.
data Switches = MkSwitches Bool Follows (Option Bool) Says Bool Bool

-- The switches, the owners of `--from`, the file of `--reference`, and the operands. Both
-- lists have the last one first.
data Settings = MkSettings Switches (List Bytes) (Option Bytes) (List Bytes)

const no_settings : Settings =
  MkSettings
    (MkSwitches False NoLinks (None Bool) Nothing False False)
    (Nil Bytes)
    (None Bytes)
    (Nil Bytes)

fn letter_choice (letter : UInt8) : Option Choice =
  match letter {
    72 ↦ Some Choice (Follow OperandLinks);
    76 ↦ Some Choice (Follow AllLinks);
    80 ↦ Some Choice (Follow NoLinks);
    82 ↦ Some Choice Recursive;
    99 ↦ Some Choice (Say Changes);
    102 ↦ Some Choice Quietly;
    104 ↦ Some Choice (Dereference False);
    118 ↦ Some Choice (Say Everything);
    _ ↦ None Choice
  }

fn no_letter_takes (_letter : UInt8) : Takes = NoValue

fn long_names (help : Bytes) : List (ValuedName Choice) =
  Cons (ValuedName Choice) (MkValuedName Choice b"--recursive" NoValue Recursive)
  (Cons (ValuedName Choice) (MkValuedName Choice b"--changes" NoValue (Say Changes))
  (Cons (ValuedName Choice) (MkValuedName Choice b"--dereference" NoValue (Dereference True))
  (Cons (ValuedName Choice) (MkValuedName Choice b"--from" MustTake From)
  (Cons
    (ValuedName Choice)
    (MkValuedName Choice b"--no-dereference" NoValue (Dereference False))
  (Cons (ValuedName Choice) (MkValuedName Choice b"--no-preserve-root" NoValue (KeepRoot False))
  (Cons (ValuedName Choice) (MkValuedName Choice b"--preserve-root" NoValue (KeepRoot True))
  (Cons (ValuedName Choice) (MkValuedName Choice b"--quiet" NoValue Quietly)
  (Cons (ValuedName Choice) (MkValuedName Choice b"--silent" NoValue Quietly)
  (Cons (ValuedName Choice) (MkValuedName Choice b"--reference" MustTake Reference)
  (Cons (ValuedName Choice) (MkValuedName Choice b"--verbose" NoValue (Say Everything))
  (Cons (ValuedName Choice) (MkValuedName Choice b"--help" NoValue (Show help))
  (Cons (ValuedName Choice) (MkValuedName Choice b"--version" NoValue Version)
  (Nil (ValuedName Choice))))))))))))))

fn after_argument
      (name : Bytes) (seen : Settings) (given : Given Choice)
    : Result Ending Settings =
  match given {
    GivenLetter letter _ ↦
      match letter_choice letter {
        None ↦ Err Ending Settings (misuse name (invalid_letter letter));
        Some choice ↦ after_choice name seen choice b""
      };
    GivenLong choice value ↦
      after_choice
        name
        seen
        choice
        (match value {
          None ↦ b"";
          Some text ↦ text
        });
    GivenOperand operand ↦
      match seen {
        MkSettings switches owners reference operands ↦
          Ok
            Ending
            Settings
            (MkSettings switches owners reference (Cons Bytes operand operands))
      }
  }

fn after_choice
      (name : Bytes) (seen : Settings) (choice : Choice) (value : Bytes)
    : Result Ending Settings =
  match seen {
    MkSettings switches owners reference operands ↦
      match switches {
        MkSwitches walk follows links says quiet root ↦
          let switched : Switches → Result Ending Settings =
            λnow. Ok Ending Settings (MkSettings now owners reference operands)
          in
            match choice {
              Recursive ↦ switched (MkSwitches True follows links says quiet root);
              Follow now ↦ switched (MkSwitches walk now links says quiet root);
              Dereference yes ↦
                switched (MkSwitches walk follows (Some Bool yes) says quiet root);
              Say now ↦ switched (MkSwitches walk follows links now quiet root);
              Quietly ↦ switched (MkSwitches walk follows links says True root);
              KeepRoot yes ↦ switched (MkSwitches walk follows links says quiet yes);
              From ↦
                Ok
                  Ending
                  Settings
                  (MkSettings switches (Cons Bytes value owners) reference operands);
              Reference ↦
                Ok Ending Settings (MkSettings switches owners (Some Bytes value) operands);
              Show help ↦ Err Ending Settings (OwnText help);
              Version ↦ Err Ending Settings (OwnText (bytes_concat name b" (Ken examples)\n"))
            }
      }
  }
```

### The operands

**`--preserve-root` matters only in one place.** A program has no right outside
its working directory, so the host refuses `/` as an operand. But if the working
directory is `/`, then `.` is the root, and so is a link that leads to it. The
tool compares each folder with that one before it goes in.

```ken
proc change_files
      (a : Auth)
      (cap : Cap a)
      (job : Job)
      (in_root : Bool)
      (files : List Bytes)
      (report : Report)
    : HostIO a ExitCode
    visits [FS, System, Console] =
  match job {
    MkJob name switches _ _ _ ↦
      match switches {
        MkSwitches walk _ _ _ _ keep_root ↦
          match bool_and walk (bool_and keep_root in_root) {
            False ↦ change_and_finish a cap job (enters walk) files report;
            True ↦
              host_bind
                a
                (Result IOError FileMetadata)
                ExitCode
                (entry_metadata a cap b".")
                (λfound.
                  match found {
                    Err cause ↦
                      finish_early
                        a
                        name
                        (Refusal
                          (because b"failed to get attributes of " b"/" (io_error_text cause)));
                    Ok root ↦ change_and_finish a cap job (enters_all_but root) files report
                  })
          }
      }
  }

fn enters (walk : Bool) (_folder : FileMetadata) : Entering =
  match walk {
    True ↦ GoIn;
    False ↦ TakeAsEntry
  }

fn enters_all_but (root : FileMetadata) (folder : FileMetadata) : Entering =
  match is_same_file root folder {
    True ↦ KeepOut;
    False ↦ GoIn
  }

proc change_and_finish
      (a : Auth)
      (cap : Cap a)
      (job : Job)
      (entering : FileMetadata → Entering)
      (files : List Bytes)
      (report : Report)
    : HostIO a ExitCode
    visits [FS, System, Console] =
  match job {
    MkJob name _ _ _ _ ↦
      host_bind a Report ExitCode (change_all a cap job entering files report) (finish a name)
  }

proc change_all
      (a : Auth)
      (cap : Cap a)
      (job : Job)
      (entering : FileMetadata → Entering)
      (files : List Bytes)
      (report : Report)
    : HostIO a Report
    visits [FS, System, Console] =
  match files {
    Nil ↦ host_pure a Report report;
    Cons file rest ↦
      host_bind
        a
        Report
        Report
        (change_tree a cap job entering file report)
        (λlater. change_all a cap job entering rest later)
  }

proc change_tree
      (a : Auth)
      (cap : Cap a)
      (job : Job)
      (entering : FileMetadata → Entering)
      (file : Bytes)
      (report : Report)
    : HostIO a Report
    visits [FS, System, Console] =
  match job {
    MkJob name switches _ _ _ ↦
      host_bind
        a
        (Walked Report)
        Report
        (walk_tree
          a
          Report
          cap
          (walk_follows switches)
          entering
          (on_meeting a cap job)
          (one_last_slash file)
          report)
        (λwalked.
          match walked {
            Finished later ↦ host_pure a Report later;
            Unfinished later ↦
              complain a name (because b"cannot finish " file (errno_text 27)) later
          })
  }

-- Without -R the options -H and -L say nothing. The link itself is met then.
fn walk_follows (switches : Switches) : Follows =
  match switches {
    MkSwitches walk follows _ _ _ _ ↦
      match walk {
        True ↦ follows;
        False ↦ NoLinks
      }
  }

-- Slashes at the end of an operand become one, as in GNU's messages.
fn one_last_slash (name : Bytes) : Bytes =
  let backwards : List UInt8 =
    reverse UInt8 (bytes_to_list name)
  in
    match begins_with_slash backwards {
      False ↦ name;
      True ↦ bytes_concat (list_to_bytes (reverse UInt8 (without_slashes backwards))) b"/"
    }

fn without_slashes (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ octets;
    Cons octet rest ↦
      match eq_int (uint8_to_int octet) 47 {
        True ↦ without_slashes rest;
        False ↦ octets
      }
  }
```

### An entry

What the walk meets is mostly an entry to change, at the place that comes with
it. Without `-L` that place is in the open folder of the operand. So nobody can
lead the change to a file outside the tree by putting a link in the place of a
folder.

Two links are changed by their names from the working folder, as in GNU:

- **A link in the tree, with `-RH` and without `-h`.** Its target gets the owner,
  and the tool looks at the target first. Whoever owns the tree can let that
  link lead anywhere.
- **A link as the operand, with `-RH -h`.** The link itself gets the owner, and
  not the folder that the walk went into.

The owner before the change is the one that the walk saw. For a folder that was
before its contents.

```ken
proc on_meeting
      (a : Auth)
      (cap : Cap a)
      (job : Job)
      (place : Place a)
      (meeting : Meeting)
      (report : Report)
    : HostIO a Report
    visits [FS, System, Console] =
  match job {
    MkJob tool switches followed from _ ↦
      match meeting {
        Met name metadata ↦
          match bool_and followed (is_link metadata) {
            False ↦
              host_bind
                a
                (Place a)
                Report
                (place_to_change a cap job place name)
                (λto_change. change_seen a to_change job name metadata report);
            True ↦ change_target a cap job name metadata report
          };
        MetLeadingNowhere name link ↦
          match followed {
            False ↦ change_seen a place job name link report;
            True ↦ not_dereferenced a job name IOError.NotFound (None FileMetadata) report
          };
        NotSeen name kind cause ↦
          fail
            a
            job
            name
            (None Numbers)
            (match needs_no_look job kind {
              True ↦ failed_change job name cause;
              False ↦ because b"cannot access " name (io_error_text cause)
            })
            report;
        NotRead name cause ↦
          fail
            a
            job
            name
            (None Numbers)
            (because b"cannot read directory " name (io_error_text cause))
            report;
        NotEntered name ↦
          complain
            a
            tool
            (bytes_join
              (Cons Bytes b"it is dangerous to operate recursively on "
              (Cons Bytes (shell_escape_always_bytes name)
              (Cons Bytes b" (same as '/')\n"
              (Cons Bytes tool
              (Cons Bytes b": use --no-preserve-root to override this failsafe"
              (Nil Bytes)))))))
            report
      }
  }

-- `.` is the operand after its contents. If the walk went in through a link that is itself to
-- be changed, the link has to be named.
proc place_to_change
      (a : Auth) (cap : Cap a) (job : Job) (place : Place a) (name : Bytes)
    : HostIO a (Place a)
    visits [FS] =
  match place {
    MkPlace _ asked ↦
      match job {
        MkJob _ switches followed _ _ ↦
          match bool_or followed (is_not_operand asked) {
            True ↦ host_pure a (Place a) place;
            False ↦
              match walk_follows switches {
                NoLinks ↦ host_pure a (Place a) place;
                AllLinks ↦ host_pure a (Place a) place;
                OperandLinks ↦
                  host_bind
                    a
                    (Result IOError FileMetadata)
                    (Place a)
                    (entry_metadata a cap name)
                    (λfound.
                      host_pure
                        a
                        (Place a)
                        (match found {
                          Err _ ↦ place;
                          Ok there ↦
                            match is_link there {
                              True ↦ MkPlace a cap name;
                              False ↦ place
                            }
                        }))
              }
          }
      }
  }

fn is_not_operand (asked : Bytes) : Bool =
  match asked {
    b"." ↦ False;
    _ ↦ True
  }

-- GNU does not look at an entry of a folder if nothing depends on what it is. Then it is the
-- change that fails. With -L it looks at what each link leads to.
fn needs_no_look (job : Job) (kind : Option FileKind) : Bool =
  match job {
    MkJob _ switches followed from _ ↦
      match switches {
        MkSwitches _ follows _ says _ _ ↦
          bool_and
            (bool_and (says_nothing says) (bool_not followed))
            (bool_and
              (bool_and (asks_for_nobody from) (is_no_folder kind))
              (bool_not (bool_and (follows_all follows) (is_link_kind kind))))
      }
  }

fn follows_all (follows : Follows) : Bool =
  match follows {
    NoLinks ↦ False;
    OperandLinks ↦ False;
    AllLinks ↦ True
  }

fn asks_for_nobody (owner : NewOwner) : Bool =
  match owner {
    MkNewOwner user group _ ↦
      match user {
        Some _ ↦ False;
        None ↦
          match group {
            Some _ ↦ False;
            None ↦ True
          }
      }
  }

fn says_nothing (says : Says) : Bool =
  match says {
    Nothing ↦ True;
    Changes ↦ False;
    Everything ↦ False
  }

fn is_link_kind (kind : Option FileKind) : Bool =
  match kind {
    None ↦ False;
    Some known ↦
      match known {
        FileKind.KDirectory ↦ False;
        FileKind.KFile ↦ False;
        FileKind.KSymlink ↦ True;
        FileKind.KOther ↦ False;
        FileKind.KFifo ↦ False;
        FileKind.KSocket ↦ False;
        FileKind.KBlockDevice ↦ False;
        FileKind.KCharDevice ↦ False
      }
  }

fn is_no_folder (kind : Option FileKind) : Bool =
  match kind {
    None ↦ False;
    Some known ↦
      match known {
        FileKind.KDirectory ↦ False;
        FileKind.KFile ↦ True;
        FileKind.KSymlink ↦ True;
        FileKind.KOther ↦ False;
        FileKind.KFifo ↦ True;
        FileKind.KSocket ↦ True;
        FileKind.KBlockDevice ↦ True;
        FileKind.KCharDevice ↦ True
      }
  }

proc change_target
      (a : Auth)
      (cap : Cap a)
      (job : Job)
      (name : Bytes)
      (link : FileMetadata)
      (report : Report)
    : HostIO a Report
    visits [FS, System, Console] =
  host_bind
    a
    (Result IOError FileMetadata)
    Report
    (target_metadata a cap name)
    (λfound.
      match found {
        Ok target ↦ change_seen a (MkPlace a cap name) job name target report;
        Err cause ↦ not_dereferenced a job name cause (Some FileMetadata link) report
      })

-- With -R the line of -v has the owner of the link.
proc not_dereferenced
      (a : Auth)
      (job : Job)
      (name : Bytes)
      (cause : IOError)
      (link : Option FileMetadata)
      (report : Report)
    : HostIO a Report
    visits [System, Console] =
  match job {
    MkJob _ switches _ _ _ ↦
      match switches {
        MkSwitches walk _ _ _ _ _ ↦
          fail
            a
            job
            name
            (match walk {
              False ↦ None Numbers;
              True ↦
                match link {
                  None ↦ None Numbers;
                  Some metadata ↦ known (numbers_in metadata)
                }
            })
            (because b"cannot dereference " name (io_error_text cause))
            report
      }
  }

fn known (numbers : Result IOError Numbers) : Option Numbers =
  match numbers {
    Ok found ↦ Some Numbers found;
    Err _ ↦ None Numbers
  }

proc change_seen
      (a : Auth)
      (place : Place a)
      (job : Job)
      (name : Bytes)
      (metadata : FileMetadata)
      (report : Report)
    : HostIO a Report
    visits [FS, System, Console] =
  match job {
    MkJob _ _ followed from owner ↦
      match numbers_in metadata {
        Err cause ↦
          fail
            a
            job
            name
            (None Numbers)
            (because b"cannot access " name (io_error_text cause))
            report;
        Ok numbers ↦
          match numbers {
            MkNumbers user group ↦
              host_bind
                a
                Outcome
                Report
                (match place {
                  MkPlace cap asked ↦ change_if_from a cap from user group followed asked owner
                })
                (λoutcome. tell a job name numbers outcome report)
          }
      }
  }
```

**`--from` decides before the call.** `change_if_from` is the only place that
changes an owner. The system is asked for the change even if the file has the
owner already, since the system does something then too: it takes the set-user
bit from a program, and the set-group bit.

**The owner is compared twice where links are followed.** The walk may have seen
a folder long ago, before its contents were changed. In the meantime the file
can have got another owner, from another process or through another link of the
same tree. So with `--from` the tool looks at the target again right before the
change. Without following, one look is all, as with GNU.

```ken
-- `Overtaken` has the user and the group that the file has got since the first look.

pub data Outcome = LeftAlone | Changed | Overtaken Int Int | NotChanged IOError

export LeftAlone, Changed, Overtaken, NotChanged

pub proc change_if_from
      (a : Auth)
      (cap : Cap a)
      (from : NewOwner)
      (user : Int)
      (group : Int)
      (followed : Bool)
      (name : Bytes)
      (owner : NewOwner)
    : HostIO a Outcome
    visits [FS] =
  change_if a cap (is_from from user group) from followed name owner

pub fn is_from (from : NewOwner) (user : Int) (group : Int) : Bool =
  match from {
    MkNewOwner wanted_user wanted_group _ ↦
      bool_and (stays wanted_user user) (stays wanted_group group)
  }

-- Whether nothing else is asked for than what is there.
fn stays (wanted : Option Int) (there : Int) : Bool =
  match wanted {
    None ↦ True;
    Some number ↦ eq_int number there
  }

proc change_if
      (a : Auth)
      (cap : Cap a)
      (wanted : Bool)
      (from : NewOwner)
      (followed : Bool)
      (name : Bytes)
      (owner : NewOwner)
    : HostIO a Outcome
    visits [FS] =
  match wanted {
    False ↦ host_pure a Outcome LeftAlone;
    True ↦
      match bool_and followed (bool_not (asks_for_nobody from)) {
        False ↦ change a cap followed name owner;
        True ↦
          host_bind
            a
            (Result IOError FileMetadata)
            Outcome
            (target_metadata a cap name)
            (λfound.
              match numbers_of found {
                Err cause ↦ host_pure a Outcome (NotChanged cause);
                Ok now ↦
                  match now {
                    MkNumbers user group ↦
                      change_if_still_from a cap from user group followed name owner
                  }
              })
      }
  }

pub proc change_if_still_from
      (a : Auth)
      (cap : Cap a)
      (from : NewOwner)
      (user : Int)
      (group : Int)
      (followed : Bool)
      (name : Bytes)
      (owner : NewOwner)
    : HostIO a Outcome
    visits [FS] =
  change_if_still a cap (is_from from user group) user group followed name owner

proc change_if_still
      (a : Auth)
      (cap : Cap a)
      (wanted : Bool)
      (user : Int)
      (group : Int)
      (followed : Bool)
      (name : Bytes)
      (owner : NewOwner)
    : HostIO a Outcome
    visits [FS] =
  match wanted {
    False ↦ host_pure a Outcome (Overtaken user group);
    True ↦ change a cap followed name owner
  }

proc change
      (a : Auth) (cap : Cap a) (followed : Bool) (name : Bytes) (owner : NewOwner)
    : HostIO a Outcome
    visits [FS] =
  match owner {
    MkNewOwner user group _ ↦
      host_bind
        a
        (Result FileError Unit)
        Outcome
        (host_fs
          a
          (Result FileError Unit)
          (match bool_or followed (names_what_is_there name) {
            True ↦ change_owner a cap name user group;
            False ↦ change_entry_owner a cap name user group
          }))
        (λdone.
          host_pure
            a
            Outcome
            (match done {
              Ok _ ↦ Changed;
              Err problem ↦ NotChanged (file_error_cause problem)
            }))
  }
```

### The lines of `-v`

    changed ownership of 'f' from ann:staff to bob:staff
    ownership of 'f' retained as bob:staff
    failed to change group of 'g' from staff to root
    failed to change group of 'nope' to staff

The text after `to` is what the user asked for, and the others show as much of
the owner as that has. A failure has a line only with `-v`, and a message on
standard error unless there is `-f`.

```ken
proc tell
      (a : Auth)
      (job : Job)
      (name : Bytes)
      (before : Numbers)
      (outcome : Outcome)
      (report : Report)
    : HostIO a Report
    visits [System, Console] =
  match job {
    MkJob _ switches _ _ owner ↦
      match switches {
        MkSwitches _ _ _ says _ _ ↦
          match outcome {
            NotChanged cause ↦
              fail a job name (Some Numbers before) (failed_change job name cause) report;
            Overtaken user group ↦
              let now : Numbers =
                MkNumbers user group
              in
                match is_new owner now {
                  False ↦ tell_changed a says owner name before report;
                  True ↦ print_if a (says_all says) (retained_line a owner name now) report
                };
            LeftAlone ↦ print_if a (says_all says) (retained_line a owner name before) report;
            Changed ↦
              match is_new owner before {
                False ↦ print_if a (says_all says) (retained_line a owner name before) report;
                True ↦ tell_changed a says owner name before report
              }
          }
      }
  }

proc tell_changed
      (a : Auth)
      (says : Says)
      (owner : NewOwner)
      (name : Bytes)
      (before : Numbers)
      (report : Report)
    : HostIO a Report
    visits [System, Console] =
  print_if
    a
    (bool_not (says_nothing says))
    (from_to_line a b"changed " owner name (Some Numbers before))
    report

fn says_all (says : Says) : Bool =
  match says {
    Everything ↦ True;
    Changes ↦ False;
    Nothing ↦ False
  }

-- Whether a file with these numbers gets another one.
fn is_new (owner : NewOwner) (before : Numbers) : Bool =
  match owner {
    MkNewOwner new_user new_group _ ↦
      match before {
        MkNumbers user group ↦ bool_not (bool_and (stays new_user user) (stays new_group group))
      }
  }

-- Names are looked up only for a line that is printed.
proc print_if
      (a : Auth) (wanted : Bool) (line : HostIO a Bytes) (report : Report)
    : HostIO a Report
    visits [Console] =
  match wanted {
    False ↦ host_pure a Report report;
    True ↦ host_bind a Bytes Report line (λtext. put_text a text report)
  }

proc retained_line
      (a : Auth) (owner : NewOwner) (name : Bytes) (before : Numbers)
    : HostIO a Bytes
    visits [System] =
  host_bind
    a
    (Option Bytes)
    Bytes
    (old_owner a owner (Some Numbers before))
    (λhad.
      host_pure
        a
        Bytes
        (bytes_join
          (Cons Bytes (subject owner)
          (Cons Bytes (shell_escape_always_bytes name)
          (Cons Bytes b" retained"
          (Cons Bytes (after b" as " had)
          (Cons Bytes b"\n"
          (Nil Bytes))))))))

proc from_to_line
      (a : Auth) (verb : Bytes) (owner : NewOwner) (name : Bytes) (before : Option Numbers)
    : HostIO a Bytes
    visits [System] =
  host_bind
    a
    (Option Bytes)
    Bytes
    (old_owner a owner before)
    (λhad.
      host_pure
        a
        Bytes
        (bytes_join
          (Cons Bytes verb
          (Cons Bytes (subject owner)
          (Cons Bytes (shell_escape_always_bytes name)
          (Cons Bytes (after b" from " had)
          (Cons Bytes (after b" to " (asked_for owner))
          (Cons Bytes b"\n"
          (Nil Bytes)))))))))

fn after (words : Bytes) (text : Option Bytes) : Bytes =
  match text {
    None ↦ b"";
    Some known_text ↦ bytes_concat words known_text
  }

proc old_owner
      (a : Auth) (owner : NewOwner) (before : Option Numbers)
    : HostIO a (Option Bytes)
    visits [System] =
  match before {
    None ↦ host_pure a (Option Bytes) (None Bytes);
    Some numbers ↦
      match numbers {
        MkNumbers user group ↦ owner_shown a (shown_of owner) user group
      }
  }

fn shown_of (owner : NewOwner) : Shown =
  match owner {
    MkNewOwner _ _ shown ↦ shown
  }

fn asked_for (owner : NewOwner) : Option Bytes =
  match shown_of owner {
    NoneShown ↦ None Bytes;
    GroupShown text ↦ Some Bytes text;
    UserShown text ↦ Some Bytes text;
    BothShown text ↦ Some Bytes text
  }

fn subject (owner : NewOwner) : Bytes =
  match shown_of owner {
    GroupShown _ ↦ b"group of ";
    NoneShown ↦ b"ownership of ";
    UserShown _ ↦ b"ownership of ";
    BothShown _ ↦ b"ownership of "
  }

fn failed_change (job : Job) (name : Bytes) (cause : IOError) : Bytes =
  match job {
    MkJob _ _ _ _ owner ↦
      match owner {
        MkNewOwner user _ _ ↦
          because
            (match user {
              None ↦ b"changing group of ";
              Some _ ↦ b"changing ownership of "
            })
            name
            (io_error_text cause)
      }
  }

-- A failure: the message, the line of -v, and the exit code.
proc fail
      (a : Auth)
      (job : Job)
      (name : Bytes)
      (before : Option Numbers)
      (message : Bytes)
      (report : Report)
    : HostIO a Report
    visits [System, Console] =
  match job {
    MkJob tool switches _ _ owner ↦
      match switches {
        MkSwitches _ _ _ says quiet _ ↦
          host_bind
            a
            Report
            Report
            (match quiet {
              False ↦ complain a tool message report;
              True ↦ host_pure a Report (report_failure report)
            })
            (print_if a (says_all says) (from_to_line a b"failed to change " owner name before))
      }
  }

fn because (what : Bytes) (name : Bytes) (reason : Bytes) : Bytes =
  bytes_concat what (bytes_concat (shell_escape_always_bytes name) (bytes_concat b": " reason))
```

## Using it

A tool is a page with a help text and this `main`:

```ken example
proc give_away
      (input : ProcessInput) (cap : Cap AFull)
    : HostIO AFull ExitCode
    visits [FS, System, Console] =
  change_owners AFull cap (MkTool b"give" b"usage: give OWNER FILE...\n" OwnerWord) input
```

The program needs a policy that follows links inside the working directory. With
one that denies links, a link given as an operand cannot be followed.

## Laws & proofs

**What `--from` leaves out is not touched.** If the owner of an entry is not the
one that was asked for, `change_if_from` is the answer `LeftAlone` and nothing
else. No call is in it.

```ken
pub proof no_call_if_left_out for change_if_from
      (a : Auth)
      (cap : Cap a)
      (from : NewOwner)
      (user : Int)
      (group : Int)
      (followed : Bool)
      (name : Bytes)
      (owner : NewOwner)
    : Equal Bool (is_from from user group) False
      → Equal
        (HostIO a Outcome)
        (change_if_from a cap from user group followed name owner)
        (host_pure a Outcome LeftAlone) =
  λleft_out.
    cong
      Bool
      (HostIO a Outcome)
      (is_from from user group)
      False
      (λwanted. change_if a cap wanted from followed name owner)
      left_out
```

The same holds for the second look: if the file has got another owner since,
there is no call.

```ken
pub proof no_call_if_overtaken for change_if_still_from
      (a : Auth)
      (cap : Cap a)
      (from : NewOwner)
      (user : Int)
      (group : Int)
      (followed : Bool)
      (name : Bytes)
      (owner : NewOwner)
    : Equal Bool (is_from from user group) False
      → Equal
        (HostIO a Outcome)
        (change_if_still_from a cap from user group followed name owner)
        (host_pure a Outcome (Overtaken user group)) =
  λleft_out.
    cong
      Bool
      (HostIO a Outcome)
      (is_from from user group)
      False
      (λwanted. change_if_still a cap wanted user group followed name owner)
      left_out
```

**Both numbers count.** With a user and a group in `--from`, an entry has to
have both.

```ken
pub proof needs_both for is_from
      (wanted_user : Int) (wanted_group : Int) (shown : Shown) (user : Int) (group : Int)
    : Equal Bool
        (is_from (MkNewOwner (Some Int wanted_user) (Some Int wanted_group) shown) user group)
        (bool_and (eq_int wanted_user user) (eq_int wanted_group group)) =
  Refl
```

## Design notes

**The tool does not judge the change.** Whether a user may give a file away, and
which bits of the mode go with the old owner, is for the system to decide. The
tool asks for the change in every case, and never puts a bit back.

**The look comes before the change.** Another process can change the owner
between the two. Then the line of `-v` has the owner before that, and `--from`
has compared it. A change that is conditional in the system itself is not to be
had.

**A link that takes the place of an entry** of a tree is changed itself, or the
change is refused. It leads nowhere else, since the capability of the open
folder follows no link. With `-L` a folder above the entry can still be
replaced by a link, and the change then goes through it.
[`Capability.Filesystem.TreeWalk`](TreeWalk.ken.md) says more about that.

## References

- [`chown`
  invocation](https://www.gnu.org/software/coreutils/manual/html_node/chown-invocation.html)
  and [`chgrp`
  invocation](https://www.gnu.org/software/coreutils/manual/html_node/chgrp-invocation.html):
  the GNU coreutils manual.
- [chown](https://pubs.opengroup.org/onlinepubs/9799919799/functions/chown.html):
  The Open Group, POSIX.1-2024; who may change what, and the bits that are
  cleared.
- [`Capability.System.OwnerWords`](../System/OwnerWords.ken.md) reads the owner.

## Trust & derivation

All declarations are transparent checked terms. `change_owners` visits `FS`,
`System` and `Console`. The package adds no postulate and no primitive, so its
`trusted_base()` delta is empty. The consumers are `examples/chown` and
`examples/chgrp`.
