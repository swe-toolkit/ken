# Capability.System.Host

Ask the system what it is, how many processors this process may use, as which
user it runs, how much it gives way to other programs, and which name belongs
to the number of a user or a group.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

A tool that prints the machine's name, a program that divides its work among
processors, and a check that a program does not run as root each need a fact
that only the system has. So does a list of files that shows who owns them: a
file has the number of its owner, and only the system knows the name. Each
operation here asks for one kind of fact, and one reader names each part of the
answer.

## Definition

```ken
export system_names,
  system_processors,
  process_identity,
  user_by_number,
  user_by_name,
  group_by_number,
  group_by_name,
  user_groups,
  niceness
```

The nine checked prelude identities have these shapes:

```text
proc system_names (a : Auth)
  : HostIO a (Result IOError SystemNames) visits [System]
proc system_processors (a : Auth)
  : HostIO a (Result IOError SystemProcessors) visits [System]
proc process_identity (a : Auth)
  : HostIO a (Result IOError ProcessIdentity) visits [System]
proc user_by_number (a : Auth) (number : Int)
  : HostIO a (Result IOError (Option UserAccount)) visits [System]
proc user_by_name (a : Auth) (name : Bytes)
  : HostIO a (Result IOError (Option UserAccount)) visits [System]
proc group_by_number (a : Auth) (number : Int)
  : HostIO a (Result IOError (Option GroupAccount)) visits [System]
proc group_by_name (a : Auth) (name : Bytes)
  : HostIO a (Result IOError (Option GroupAccount)) visits [System]
proc user_groups (a : Auth) (name : Bytes)
  : HostIO a (Result IOError (Option (List Int))) visits [System]
proc niceness (a : Auth)
  : HostIO a (Result IOError Int) visits [System]
```

There is one reader for each part, in the order of the record.

| Reader | Part |
| --- | --- |
| `names_system` | name of the operating system, `Linux` for one |
| `names_node` | name of this machine in its network |
| `names_release` | release of the kernel |
| `names_version` | version of the kernel, with its build |
| `names_machine` | kind of the hardware |
| `processors_usable` | processors that this process may run on |
| `processors_installed` | processors that the system has |
| `identity_real_user` | number of the user who started the process |
| `identity_effective_user` | number of the user whose rights it has |
| `identity_real_group`, `identity_effective_group` | the same for its group |
| `identity_groups` | numbers of its further groups |
| `user_name` | name of a user |
| `user_number` | number of a user |
| `user_group` | number of the user's own group |
| `group_name` | name of a group |
| `group_number` | number of a group |

```ken
pub fn names_system (names : SystemNames) : Bytes =
  match names {
    SystemNames.MkSystemNames system _ _ _ _ ↦ system
  }

pub fn names_node (names : SystemNames) : Bytes =
  match names {
    SystemNames.MkSystemNames _ node _ _ _ ↦ node
  }

pub fn names_release (names : SystemNames) : Bytes =
  match names {
    SystemNames.MkSystemNames _ _ release _ _ ↦ release
  }

pub fn names_version (names : SystemNames) : Bytes =
  match names {
    SystemNames.MkSystemNames _ _ _ version _ ↦ version
  }

pub fn names_machine (names : SystemNames) : Bytes =
  match names {
    SystemNames.MkSystemNames _ _ _ _ machine ↦ machine
  }

pub fn processors_usable (processors : SystemProcessors) : Int =
  match processors {
    SystemProcessors.MkSystemProcessors usable _ ↦ usable
  }

pub fn processors_installed (processors : SystemProcessors) : Int =
  match processors {
    SystemProcessors.MkSystemProcessors _ installed ↦ installed
  }

pub fn identity_real_user (identity : ProcessIdentity) : Int =
  match identity {
    ProcessIdentity.MkProcessIdentity real_user _ _ _ _ ↦ real_user
  }

pub fn identity_effective_user (identity : ProcessIdentity) : Int =
  match identity {
    ProcessIdentity.MkProcessIdentity _ effective_user _ _ _ ↦ effective_user
  }

pub fn identity_real_group (identity : ProcessIdentity) : Int =
  match identity {
    ProcessIdentity.MkProcessIdentity _ _ real_group _ _ ↦ real_group
  }

pub fn identity_effective_group (identity : ProcessIdentity) : Int =
  match identity {
    ProcessIdentity.MkProcessIdentity _ _ _ effective_group _ ↦ effective_group
  }

pub fn identity_groups (identity : ProcessIdentity) : List Int =
  match identity {
    ProcessIdentity.MkProcessIdentity _ _ _ _ groups ↦ groups
  }

pub fn user_name (user : UserAccount) : Bytes =
  match user {
    UserAccount.MkUserAccount name _ _ ↦ name
  }

pub fn user_number (user : UserAccount) : Int =
  match user {
    UserAccount.MkUserAccount _ number _ ↦ number
  }

pub fn user_group (user : UserAccount) : Int =
  match user {
    UserAccount.MkUserAccount _ _ group ↦ group
  }

pub fn group_name (group : GroupAccount) : Bytes =
  match group {
    GroupAccount.MkGroupAccount name _ ↦ name
  }

pub fn group_number (group : GroupAccount) : Int =
  match group {
    GroupAccount.MkGroupAccount _ number ↦ number
  }
```

## Using it

A program needs no capability for these facts, and its header declares
nothing for them. Its type shows that it asks: such a function has `System`
in its row, and a function without that label cannot ask. The label does not
say what the program does with the answer.

```ken example
import Capability.Process.Exit (host_bind, host_pure)

proc worker_count : HostIO NoAccess Int visits [System] =
  host_bind
    NoAccess
    (Result IOError SystemProcessors)
    Int
    (system_processors NoAccess)
    (λanswer.
      match answer {
        Ok processors ↦ host_pure NoAccess Int (processors_usable processors);
        Err _ ↦ host_pure NoAccess Int (1 : Int)
      })
```

The five names are octets. The system does not promise text, so a program that
prints one writes it as it is, and one that needs a `String` decodes it.

The system is asked at every call. The name of the machine and the processors
that a process may use can change while a program runs, so two answers can
differ. `processors_usable` can be smaller than `processors_installed`, for
example under `taskset`.

`identity_groups` keeps the order of the system. It need not hold the
effective group, and it can hold a number twice.

A system can refuse such a call. The answer is then `Err` with the error of
the system, never a made-up name or number. `Err Unsupported` stands for a
number of installed processors that the system does not know.

### How much the program gives way

`niceness` gives a number from -20 to 19. Among programs that all want to
compute, one with a higher number gets less of the processors: it is nicer to
the others. Most programs run at 0. A child begins with the number of the
program that starts it.

```ken example
import Capability.Process.Exit (host_bind, host_pure)

proc gives_way : HostIO NoAccess Bool visits [System] =
  host_bind
    NoAccess
    (Result IOError Int)
    Bool
    (niceness NoAccess)
    (λanswer.
      match answer {
        Err _ ↦ host_pure NoAccess Bool False;
        Ok number ↦ host_pure NoAccess Bool (leq_int (1 : Int) number)
      })
```

Reading the number needs no right, and changing it does: that is
`change_niceness` in [Capability.Process.Child](../Process/Child.ken.md).

Linux keeps a number for each thread. The answer is that of the thread which
runs the program and starts its children. Under `ken run` that is not the first
thread of the process, so `ps` can show another number.

### Names of users and groups

A user or a group that the system does not know is no error. The answer is
`Ok None`, and it is common: the files of a removed user keep a number without
a name. A program that shows an owner writes the number in that case.

```ken example
import Capability.Process.Exit (host_bind, host_pure)

import Capability.Parsing.Numeric (render_decimal)

fn number_text (number : Int) : Bytes =
  bytes_encode (list_char_to_string (render_decimal number))

proc owner_text (owner : Int) : HostIO NoAccess Bytes visits [System] =
  host_bind
    NoAccess
    (Result IOError (Option UserAccount))
    Bytes
    (user_by_number NoAccess owner)
    (λanswer.
      match answer {
        Err _ ↦ host_pure NoAccess Bytes (number_text owner);
        Ok found ↦
          match found {
            None ↦ host_pure NoAccess Bytes (number_text owner);
            Some user ↦ host_pure NoAccess Bytes (user_name user)
          }
      })
```

`Err` says that the look-up itself failed. `Err IOError.NotFound` is a system
without the files or the service that it should ask, and not a missing user.

A record can spell the name in another way than the one that was asked for, on
systems where capital letters do not count. `user_name` gives the spelling of
the system. Several users can share one number, and then the system chooses
which of them it answers with.

`user_groups` gives all groups of a user, the user's own one among them, and
can give a number twice. The groups that this process has are something else:
they were set when the user logged in, and `identity_groups` gives those.

A name says who someone is, not what a program may do. The system decides by
numbers, by the file, and by rules that no name shows. A program that wants to
know whether it may open a file opens it and looks at the answer.

## Laws & proofs

Each law builds a record from variables and states which of them the reader
returns. Neighbouring parts have the same type, so the types alone would
accept two exchanged readers. The laws do not: each holds by computation, and
for exchanged parts the two sides are different variables.

```ken
pub proof reads for names_system
      (system : Bytes) (node : Bytes) (release : Bytes) (version : Bytes) (machine : Bytes)
    : Equal Bytes
        (names_system (SystemNames.MkSystemNames system node release version machine))
        system =
  Refl

pub proof reads for names_node
      (system : Bytes) (node : Bytes) (release : Bytes) (version : Bytes) (machine : Bytes)
    : Equal Bytes
        (names_node (SystemNames.MkSystemNames system node release version machine))
        node =
  Refl

pub proof reads for names_release
      (system : Bytes) (node : Bytes) (release : Bytes) (version : Bytes) (machine : Bytes)
    : Equal Bytes
        (names_release (SystemNames.MkSystemNames system node release version machine))
        release =
  Refl

pub proof reads for names_version
      (system : Bytes) (node : Bytes) (release : Bytes) (version : Bytes) (machine : Bytes)
    : Equal Bytes
        (names_version (SystemNames.MkSystemNames system node release version machine))
        version =
  Refl

pub proof reads for names_machine
      (system : Bytes) (node : Bytes) (release : Bytes) (version : Bytes) (machine : Bytes)
    : Equal Bytes
        (names_machine (SystemNames.MkSystemNames system node release version machine))
        machine =
  Refl

pub proof reads for processors_usable
      (usable : Int) (installed : Int)
    : Equal Int
        (processors_usable (SystemProcessors.MkSystemProcessors usable installed))
        usable =
  Refl

pub proof reads for processors_installed
      (usable : Int) (installed : Int)
    : Equal Int
        (processors_installed (SystemProcessors.MkSystemProcessors usable installed))
        installed =
  Refl

pub proof reads for identity_real_user
      (real_user : Int)
      (effective_user : Int)
      (real_group : Int)
      (effective_group : Int)
      (groups : List Int)
    : Equal Int
        (identity_real_user
          (ProcessIdentity.MkProcessIdentity
            real_user
            effective_user
            real_group
            effective_group
            groups))
        real_user =
  Refl

pub proof reads for identity_effective_user
      (real_user : Int)
      (effective_user : Int)
      (real_group : Int)
      (effective_group : Int)
      (groups : List Int)
    : Equal Int
        (identity_effective_user
          (ProcessIdentity.MkProcessIdentity
            real_user
            effective_user
            real_group
            effective_group
            groups))
        effective_user =
  Refl

pub proof reads for identity_real_group
      (real_user : Int)
      (effective_user : Int)
      (real_group : Int)
      (effective_group : Int)
      (groups : List Int)
    : Equal Int
        (identity_real_group
          (ProcessIdentity.MkProcessIdentity
            real_user
            effective_user
            real_group
            effective_group
            groups))
        real_group =
  Refl

pub proof reads for identity_effective_group
      (real_user : Int)
      (effective_user : Int)
      (real_group : Int)
      (effective_group : Int)
      (groups : List Int)
    : Equal Int
        (identity_effective_group
          (ProcessIdentity.MkProcessIdentity
            real_user
            effective_user
            real_group
            effective_group
            groups))
        effective_group =
  Refl

pub proof reads for identity_groups
      (real_user : Int)
      (effective_user : Int)
      (real_group : Int)
      (effective_group : Int)
      (groups : List Int)
    : Equal
        (List Int)
        (identity_groups
          (ProcessIdentity.MkProcessIdentity
            real_user
            effective_user
            real_group
            effective_group
            groups))
        groups =
  Refl

pub proof reads for user_name
      (name : Bytes) (number : Int) (group : Int)
    : Equal Bytes (user_name (UserAccount.MkUserAccount name number group)) name =
  Refl

pub proof reads for user_number
      (name : Bytes) (number : Int) (group : Int)
    : Equal Int (user_number (UserAccount.MkUserAccount name number group)) number =
  Refl

pub proof reads for user_group
      (name : Bytes) (number : Int) (group : Int)
    : Equal Int (user_group (UserAccount.MkUserAccount name number group)) group =
  Refl

pub proof reads for group_name
      (name : Bytes) (number : Int)
    : Equal Bytes (group_name (GroupAccount.MkGroupAccount name number)) name =
  Refl

pub proof reads for group_number
      (name : Bytes) (number : Int)
    : Equal Int (group_number (GroupAccount.MkGroupAccount name number)) number =
  Refl
```

## Design notes

The operations fail for different reasons, and a program that divides its work
has no need to read the user as well. So there is one for each question, and
not one that answers everything.

They need no right. They change nothing and name no object, so there is no
scope that a right could narrow. A program already gets its environment and its
working directory without one, and those usually say more about the user.

Names come from the system's own look-up, as every other program on the machine
gets them. The person who runs the machine chooses whom it asks. That can be a
server, which then learns the name or the number, and the answer can take its
time. A program does not choose this, and the label `System` shows only that it
asks.

A user and a group have only the parts that programs here have needed. The home
folder is left out, since a program gets a right to it through its header and
not through a path.

## References

- [Ken FFI and I/O specification](../../../../spec/30-surface/38-ffi-io.md)
  describes the host-operation boundary.
- [Process exit and HostIO helpers](../Process/Exit.ken.md) provides
  `host_bind` and `host_pure`.
- [uname(2)](https://man7.org/linux/man-pages/man2/uname.2.html),
  [sched_getaffinity(2)](https://man7.org/linux/man-pages/man2/sched_setaffinity.2.html)
  and [getresuid(2)](https://man7.org/linux/man-pages/man2/getresuid.2.html),
  the Linux man-pages project: the system calls that supply the facts.
- [getpwnam(3)](https://man7.org/linux/man-pages/man3/getpwnam.3.html),
  [getgrnam(3)](https://man7.org/linux/man-pages/man3/getgrnam.3.html) and
  [getgrouplist(3)](https://man7.org/linux/man-pages/man3/getgrouplist.3.html),
  the same project: the look-ups of users and groups.
- [getpriority(2)](https://man7.org/linux/man-pages/man2/getpriority.2.html),
  the same project: the niceness.

## Trust & derivation

The nine exports keep their checked prelude identities. Each reader is one
match on a prelude constructor, and each law is `Refl`. The package adds no
postulate and no primitive, so its `trusted_base()` delta is empty. That an
answer is what the system reported is a property of the host and outside these
laws.
