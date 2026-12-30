# System.Error

`retry_guidance` is the purpose of `System.Error`: retry advice comes only
from a transient error paired with an idempotent operation. The checked
[converse theorem](#classification-laws) proves the "only from" direction,
and the [revoked theorem](#classification-laws) proves that
`error_transience Revoked = Permanent`. The envelope wraps filesystem and
child-process, socket and readiness errors without changing the canonical `IOError`
identities.
Import this surface as `Capability.System.Error`, beside `Capability.System.IO`.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
  - [Data families](#data-families)
  - [Classification laws](#classification-laws)
  - [Additional classifiers](#additional-classifiers)
- [Using it](#using-it)
- [Laws and proofs](#laws-and-proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust and derivation](#trust-and-derivation)

## Motivation

A transient failure can still follow a non-idempotent operation. Retrying
solely because the error is transient can duplicate that operation. The
retry verdict therefore consumes both the error's transience and the
operation's idempotence. A revoked capability is permanently unavailable;
`Revoked` remains the same `IOError` constructor used at the host boundary.

## Definition

Only a transient error paired with an idempotent operation yields
`RetryAdvised`. The converse checks every constructor pair, including the
three combinations that must not advise retry. The second law holds the
existing `IOError.Revoked` identity fixed at `Permanent`. The checked
inductive declarations precede their uses in function signatures; the
retry rule and both laws are the entry's first operations.

### Data families

```ken
import Core.Logic.Conjunction (And, and_intro)

export Transience, Transient, Permanent

data Transience = Transient | Permanent

export Idempotence, Idempotent, NonIdempotent

data Idempotence = Idempotent | NonIdempotent

export RetryGuidance, RetryAdvised, RetryUnsafeNonIdempotent, DoNotRetryPermanent

data RetryGuidance = RetryAdvised | RetryUnsafeNonIdempotent | DoNotRetryPermanent

export ProcessOperation,
  SpawnChild,
  TakePipe,
  ReadPipe,
  WritePipe,
  ClosePipe,
  WaitChild,
  SignalChild

data ProcessOperation =
  SpawnChild
  | TakePipe
  | ReadPipe
  | WritePipe
  | ClosePipe
  | WaitChild
  | SignalChild

export SocketOperation,
  ListenSocket,
  AcceptSocket,
  ConnectSocket,
  ReceiveSocket,
  SendSocket,
  ShutdownSocket,
  LocalSocketAddress,
  CloseSocket,
  BindSocket,
  SetSocketOption,
  GetSocketOption,
  ResolveName

data SocketOperation =
  ListenSocket
  | AcceptSocket
  | ConnectSocket
  | ReceiveSocket
  | SendSocket
  | ShutdownSocket
  | LocalSocketAddress
  | CloseSocket
  | BindSocket
  | SetSocketOption
  | GetSocketOption
  | ResolveName

export ReadinessOperation,
  OpenReadinessSet,
  RegisterReadiness,
  DeregisterReadiness,
  WaitReadiness,
  RearmReadiness,
  OpenEventCounter,
  AddEventCounter,
  TakeEventCounter,
  OpenMonotonicTimer,
  ArmMonotonicTimer,
  DisarmMonotonicTimer,
  TakeMonotonicTimer,
  ClaimSignals,
  TakeSignal

data ReadinessOperation =
  OpenReadinessSet
  | RegisterReadiness
  | DeregisterReadiness
  | WaitReadiness
  | RearmReadiness
  | OpenEventCounter
  | AddEventCounter
  | TakeEventCounter
  | OpenMonotonicTimer
  | ArmMonotonicTimer
  | DisarmMonotonicTimer
  | TakeMonotonicTimer
  | ClaimSignals
  | TakeSignal

export Operation, FilesystemOp, ProcessOp, SocketOp, ReadinessOp

data Operation =
  FilesystemOp FileOperation
  | ProcessOp ProcessOperation
  | SocketOp SocketOperation
  | ReadinessOp ReadinessOperation

export ResourceRef,
  FilesystemResource,
  ProcessResource,
  SocketResource,
  ReadinessResource,
  EventCounterResource,
  MonotonicTimerResource,
  SignalClaimResource

data ResourceRef =
  FilesystemResource (Option Bytes)
  | ProcessResource (Option Bytes)
  | SocketResource (Option SocketAddress)
  | ReadinessResource
  | EventCounterResource
  | MonotonicTimerResource
  | SignalClaimResource

export SafeContext, NoSafeContext, RedactedSafeContext

data SafeContext = NoSafeContext | RedactedSafeContext

export SystemError, MkSystemError

data SystemError = MkSystemError Operation ResourceRef IOError SafeContext
```

### Classification laws

The rule is defined before its proofs. The converse analyzes both axes
independently: the positive pair introduces the conjunction; each negative
pair eliminates the contradictory advice premise.

```ken
pub fn retry_guidance (transience : Transience) (idempotence : Idempotence) : RetryGuidance =
  match transience {
    Transient ↦
      match idempotence {
        Idempotent ↦ RetryAdvised;
        NonIdempotent ↦ RetryUnsafeNonIdempotent
      };
    Permanent ↦
      match idempotence {
        Idempotent ↦ DoNotRetryPermanent;
        NonIdempotent ↦ DoNotRetryPermanent
      }
  }

pub theorem retry_advised_only_for_transient_idempotent
      (transience : Transience) (idempotence : Idempotence)
    : Equal RetryGuidance (retry_guidance transience idempotence) RetryAdvised
      → And (Equal Transience transience Transient) (Equal Idempotence idempotence Idempotent) =
  match transience {
    Transient ↦
      match idempotence {
        Idempotent ↦
          λevidence.
            and_intro
              (Equal Transience Transient Transient)
              (Equal Idempotence Idempotent Idempotent)
              Proved
              Proved;
        NonIdempotent ↦ λevidence. absurd evidence
      };
    Permanent ↦
      match idempotence {
        Idempotent ↦ λevidence. absurd evidence;
        NonIdempotent ↦ λevidence. absurd evidence
      }
  }

pub theorem error_transience_revoked_permanent
    : Equal Transience (error_transience IOError.Revoked) Permanent =
  Proved
```

### Additional classifiers

The remaining definitions preserve every filesystem operation and the
canonical `IOError` identity without making a retry decision themselves.

```ken
pub fn error_transience (identity : IOError) : Transience =
  match identity {
    IOError.NotFound ↦ Permanent;
    IOError.PermissionDenied ↦ Permanent;
    IOError.CapabilityDenied ↦ Permanent;
    IOError.BrokenPipe ↦ Permanent;
    IOError.Interrupted ↦ Transient;
    IOError.AlreadyExists ↦ Permanent;
    IOError.InvalidInput ↦ Permanent;
    IOError.IsDirectory ↦ Permanent;
    IOError.NotDirectory ↦ Permanent;
    IOError.NotEmpty ↦ Permanent;
    IOError.Unsupported ↦ Permanent;
    IOError.Revoked ↦ Permanent;
    IOError.Other _ ↦ Permanent
  }

pub fn operation_idempotence (operation : Operation) : Idempotence =
  match operation {
    FilesystemOp file_operation ↦
      match file_operation {
        FileOperation.OpReadFile ↦ Idempotent;
        FileOperation.OpWriteFile ↦ NonIdempotent;
        FileOperation.OpAppendFile ↦ NonIdempotent;
        FileOperation.OpMetadata ↦ Idempotent;
        FileOperation.OpReadDirectory ↦ Idempotent;
        FileOperation.OpCreateDirectory ↦ NonIdempotent;
        FileOperation.OpRemoveFile ↦ NonIdempotent;
        FileOperation.OpRemoveDirectory ↦ NonIdempotent;
        FileOperation.OpRename ↦ NonIdempotent;
        FileOperation.OpChangeMode ↦ Idempotent;
        FileOperation.OpReadLink ↦ Idempotent;
        FileOperation.OpCreateSymbolicLink ↦ NonIdempotent;
        FileOperation.OpCreateHardLink ↦ NonIdempotent;
        FileOperation.OpSetTimes ↦ NonIdempotent;
        FileOperation.OpChangeOwner ↦ Idempotent
      };
    ProcessOp process_operation ↦
      match process_operation {
        SpawnChild ↦ NonIdempotent;
        TakePipe ↦ NonIdempotent;
        ReadPipe ↦ NonIdempotent;
        WritePipe ↦ NonIdempotent;
        ClosePipe ↦ NonIdempotent;
        WaitChild ↦ Idempotent;
        SignalChild ↦ NonIdempotent
      };
    SocketOp socket_operation ↦
      match socket_operation {
        ListenSocket ↦ NonIdempotent;
        AcceptSocket ↦ NonIdempotent;
        ConnectSocket ↦ NonIdempotent;
        ReceiveSocket ↦ NonIdempotent;
        SendSocket ↦ NonIdempotent;
        ShutdownSocket ↦ NonIdempotent;
        LocalSocketAddress ↦ Idempotent;
        CloseSocket ↦ NonIdempotent;
        BindSocket ↦ NonIdempotent;
        SetSocketOption ↦ Idempotent;
        GetSocketOption ↦ Idempotent;
        ResolveName ↦ Idempotent
      };
    ReadinessOp readiness_operation ↦
      match readiness_operation {
        OpenReadinessSet ↦ NonIdempotent;
        RegisterReadiness ↦ NonIdempotent;
        DeregisterReadiness ↦ NonIdempotent;
        WaitReadiness ↦ NonIdempotent;
        RearmReadiness ↦ Idempotent;
        OpenEventCounter ↦ NonIdempotent;
        AddEventCounter ↦ NonIdempotent;
        TakeEventCounter ↦ NonIdempotent;
        OpenMonotonicTimer ↦ NonIdempotent;
        ArmMonotonicTimer ↦ NonIdempotent;
        DisarmMonotonicTimer ↦ Idempotent;
        TakeMonotonicTimer ↦ NonIdempotent;
        ClaimSignals ↦ NonIdempotent;
        TakeSignal ↦ NonIdempotent
      }
  }

pub fn file_error_to_system (error : FileError) : SystemError =
  match error {
    MkFileError operation resource identity ↦
      MkSystemError
        (FilesystemOp operation)
        (FilesystemResource resource)
        identity
        NoSafeContext
  }

pub fn process_error_to_system
      (operation : ProcessOperation) (program_bytes : Option Bytes) (cause : IOError)
    : SystemError =
  MkSystemError (ProcessOp operation) (ProcessResource program_bytes) cause NoSafeContext

pub fn socket_error_to_system
      (operation : SocketOperation) (address : Option SocketAddress) (cause : IOError)
    : SystemError =
  MkSystemError (SocketOp operation) (SocketResource address) cause NoSafeContext
```

## Using it

A readiness failure with a host I/O cause can be wrapped as
`MkSystemError (ReadinessOp operation) ReadinessResource cause NoSafeContext`.
This does not change the original `ResourceError` result. Re-arming is
idempotent. Opening a set, changing membership, and waiting are non-idempotent:
a wait can consume a release report.

For an event counter's `ResourceHostIO` cause, use
`MkSystemError (ReadinessOp operation) EventCounterResource cause NoSafeContext`.
The context includes neither the resource token nor its descriptor. Opening,
adding and taking are non-idempotent. `WouldBlock` is a successful outcome, not
an error to wrap or classify.

For a timer's `ResourceHostIO` cause, use
`MkSystemError (ReadinessOp operation) MonotonicTimerResource cause NoSafeContext`.
A signal claim uses the same shape with `SignalClaimResource` and either
`ClaimSignals` or `TakeSignal`. An empty take is `WouldBlock`, not an error.
Opening, arming and taking are non-idempotent. Disarm is idempotent. The context
carries neither the token nor the descriptor, and an empty take is not an error.

Classify the error and operation separately, then combine them. This example
uses the prelude's `IOError.Revoked` constructor without minting another
revocation identity.

```ken example
const revoked_retry : RetryGuidance =
  retry_guidance
    (error_transience IOError.Revoked)
    (operation_idempotence (FilesystemOp FileOperation.OpReadFile))

theorem revoked_retry_is_permanent : Equal RetryGuidance revoked_retry DoNotRetryPermanent =
  Proved
```

## Laws and proofs

The four finite-case lemmas pin every retry verdict. The first two also show
that a shared transient error changes its verdict when operation idempotence
changes. The converse in the definition is stronger: no other constructor
pair can produce `RetryAdvised`. The revoked law in the definition proves the
second normative classification property directly.

```ken
pub theorem retry_guidance_transient_idempotent
    : Equal RetryGuidance (retry_guidance Transient Idempotent) RetryAdvised =
  Proved

pub theorem retry_guidance_transient_nonidempotent
    : Equal RetryGuidance (retry_guidance Transient NonIdempotent) RetryUnsafeNonIdempotent =
  Proved

pub theorem retry_guidance_permanent_idempotent
    : Equal RetryGuidance (retry_guidance Permanent Idempotent) DoNotRetryPermanent =
  Proved

pub theorem retry_guidance_permanent_nonidempotent
    : Equal RetryGuidance (retry_guidance Permanent NonIdempotent) DoNotRetryPermanent =
  Proved

pub theorem retry_guidance_idempotence_flip
    : Equal
        (Prod RetryGuidance RetryGuidance)
        (MkProd
          RetryGuidance
          RetryGuidance
          (retry_guidance Transient Idempotent)
          (retry_guidance Transient NonIdempotent))
        (MkProd RetryGuidance RetryGuidance RetryAdvised RetryUnsafeNonIdempotent) =
  Refl
```

## Design notes

`SystemError` preserves an operation, a resource reference, the canonical
`IOError` identity, and a safe context. `ProcessResource` carries known program
bytes rather than a pid or descriptor; `None` preserves an unknown resource.
`file_error_to_system` wraps each `FileError` field without interpreting or
replacing its cause. A safe context
contains no authority-sensitive bytes; the current constructors carry no
payload. Classification is pure checked Ken, not a host retry policy.

## References

- [Ken error-classification contract](../../../../spec/30-surface/38-ffi-io.md#18-error-classification-honest-retry-and-the-single-revoked-identity-px9)
  — normative retry and revocation properties.
- [Filesystem error rendering](../Filesystem/Errors.ken.md) —
  separate presentation policy for the unchanged `FileError` and `IOError`.
- [Idempotence](https://en.wikipedia.org/wiki/Idempotence) — general
  orientation; the actual verdicts are the checked definitions above.

## Trust and derivation

The data families, classifier and bridge functions, and seven laws are
ordinary checked declarations. The package adds **zero** entries to
`trusted_base()`. It uses the prelude's existing `FileError`, `FileOperation`,
`IOError`, `Revoked`, `Equal`, `And` and `Proved` identities; it introduces no
postulate, primitive, foreign signature or new error identity. The seven
laws comprise the converse, the revoked classification, four case lemmas,
and the idempotence-flip law. The conformance seed under
`conformance/surface/ffi-io/` describes the negative behavioral cases;
roots-loaded package acceptance tests check the concrete proof identities,
constructor owners and zero-trust delta.
