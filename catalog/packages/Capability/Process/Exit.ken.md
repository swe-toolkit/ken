# Capability.Process.Exit

`Capability.Process.Exit` is the application-facing policy over the landed `ExitCode` ABI.
A program chooses its status explicitly before returning to the runner; the
host never inspects the shape of an application result.

## 1. Reporting a failure

`exit_with_message` writes `message` and a newline to standard error and
returns `code`. If the write fails, it returns `exit_failure 3` instead, so a
diagnostic that could not be written never reports the status of one that
was. It is generic over `Auth`, so a program under either authority uses the
same call.

```ken
import Capability.Console.Text (write)

pub proc exit_with_message
      (a : Auth) (message : Bytes) (code : ExitCode)
    : HostIO a ExitCode
    visits [Console] =
  host_bind
    a
    (Result IOError Unit)
    ExitCode
    (host_console
      a
      (Result IOError Unit)
      (write ConsoleStream.Stderr (bytes_concat message (bytes_encode "\n"))))
    (λwritten.
      host_pure
        a
        ExitCode
        (match written {
          Err _ ↦ exit_failure 3;
          Ok _ ↦ code
        }))
```

## 2. Exit values and policy

`exit_success` and `exit_failure` name both ABI choices. `exit_with` applies a
total policy supplied by the program, so every constructor of an
application-specific result is handled in ordinary Ken code.

```ken
export host_program,
  host_program_then,
  host_console,
  host_fs,
  host_pure,
  host_bind,
  host_clock,
  host_entropy

pub const exit_success : ExitCode = ExitCode.Success

pub fn exit_failure (code : UInt8) : ExitCode = ExitCode.Failure code

pub fn exit_with (a : Type) (policy : a → ExitCode) (outcome : a) : ExitCode = policy outcome

pub fn exit_from_result
      (error : Type) (value : Type) (on_error : error → UInt8) (outcome : Result error value)
    : ExitCode =
  match outcome {
    Err problem ↦ exit_failure (on_error problem);
    Ok answer ↦ exit_success
  }
```

## 3. Design notes

There is no ambient conversion and no default status hidden in the runner.
Applications may use `exit_with` for their own result carrier or
`exit_from_result` for the common `Result` shape. Failure codes remain the
landed `UInt8`, rather than widening to `Int` or introducing another ABI type.

## 4. Trust & derivation

All five declarations are transparent checked terms over the prelude's
`ExitCode`, `UInt8`, and `Result`; `exit_with_message` also uses `write` from
`Capability.Console.Text`, the package's one import. This package declares no
datatype, primitive, postulate, opaque constant, or `Axiom`; its
`trusted_base()` delta is zero.
