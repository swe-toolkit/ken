# Capability.System.Host

Ask the system what it is, how many processors this process may use, and as
which user it runs.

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
that only the system has. Each operation here asks for one kind of fact, and
one reader names each part of the answer.

## Definition

```ken
export system_names, system_processors, process_identity
```

The three checked prelude identities have these shapes:

```text
proc system_names (a : Auth)
  : HostIO a (Result IOError SystemNames) visits [System]
proc system_processors (a : Auth)
  : HostIO a (Result IOError SystemProcessors) visits [System]
proc process_identity (a : Auth)
  : HostIO a (Result IOError ProcessIdentity) visits [System]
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
```

## Using it

A program needs no capability for these facts, and its header declares
nothing for them. Its type shows that it asks: such a function has `System`
in its row, and a function without that label cannot ask. The label does not
say what the program does with the answer.

```ken example
import Capability.Process.Exit (host_bind, host_pure)

proc worker_count : HostIO ANone Int visits [System] =
  host_bind
    ANone
    (Result IOError SystemProcessors)
    Int
    (system_processors ANone)
    (λanswer.
      match answer {
        Ok processors ↦ host_pure ANone Int (processors_usable processors);
        Err _ ↦ host_pure ANone Int (1 : Int)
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
```

## Design notes

The three operations fail for different reasons, and a program that divides its
work has no need to read the user as well. So they are three, and not one that
answers everything.

They need no right. They change nothing and name no object, so there is no
scope that a right could narrow. A program already gets its environment and its
working directory without one, and those usually say more about the user.

Names of users and groups are not here. They come from the system's own look-up,
which reads files and can ask a server.

## References

- [Ken FFI and I/O specification](../../../../spec/30-surface/38-ffi-io.md)
  describes the host-operation boundary.
- [Process exit and HostIO helpers](../Process/Exit.ken.md) provides
  `host_bind` and `host_pure`.
- [uname(2)](https://man7.org/linux/man-pages/man2/uname.2.html),
  [sched_getaffinity(2)](https://man7.org/linux/man-pages/man2/sched_setaffinity.2.html)
  and [getresuid(2)](https://man7.org/linux/man-pages/man2/getresuid.2.html),
  the Linux man-pages project: the system calls that supply the facts.

## Trust & derivation

The three exports keep their checked prelude identities. Each reader is one
match on a prelude constructor, and each law is `Refl`. The package adds no
postulate and no primitive, so its `trusted_base()` delta is empty. That an
answer is what the system reported is a property of the host and outside these
laws.
