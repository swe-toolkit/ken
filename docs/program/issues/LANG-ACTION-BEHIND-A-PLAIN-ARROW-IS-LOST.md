---
id: LANG-ACTION-BEHIND-A-PLAIN-ARROW-IS-LOST
title: "A procedure handed to a parameter whose type writes no effect loses its action in a let: the program goes on without it and without an error"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-EFFECT-ROW-A-CLASS-HIDES-ITS-EFFECT]
blocks: [LANG-EFFECT-ROW-AN-INSTANCE-HEAD-HIDES-ITS-EFFECT]
github: null
origin: "language-implementer 2027-01-01, evt_7qr193k8sqvz1, beside LANG-EFFECT-ROW-A-CLASS-HIDES-ITS-EFFECT. Reproduced by the Steward in six more forms, natively too, and framed the same day. L1b."
---

# An action that is written is performed, or the program is refused

## Objective

No program loses an action because it went through a type that writes no effect.

## Fixed inputs

```ken
proc acts (n : Int) : HostIO ReadOnly Unit visits [Console] = say "one"
proc runs (f : Int → HostIO ReadOnly Unit) : HostIO ReadOnly Unit visits [Console] =
  let u = f 1 in say "two"
```

- **`runs acts` prints only `two`,** under `ken run` and natively. With
  `f : Int →[Console] HostIO ReadOnly Unit` both lines come.
- **The programs** are in `/workspaces/ken/tmp/stw-plainarrow.pLlu/`
  (`gen.py`; compiler built for UNION-83):

| What comes | Programs |
|---|---|
| `two` alone | `param`, `lam` (a `λ` handed on), `curried`, `data` (from a constructor), `generic_arg` (`f : Int → b`), `value` (the parameter is the action itself) |
| both lines | `param_ok`, `direct_ok`, `annlet` (a `let` with the plain type), `generic` (`app` with `f : a → b`) |
| E0038, rightly | `give` (a function that answers `acts`), `pure_fn` and `proc_norow` (the caller does not state `Console`) |

- **The effect itself is not hidden:** the caller must state `Console`, since it
  names `acts`. Only the `let` takes `f 1` for a value.
- **The rule** (Architect `evt_25vvzxzjsfhwj`, AC-0): if the name that a `let` binds
  has the type of an action, the name must occur in a later binding of the group or
  in the body. Otherwise E0038, with the text given there. A `let` in a proof is
  exempt, and `_` never occurs.
- **The parameter is not at fault:** handing `acts` to a plain arrow is right, as the
  continuation of `host_bind` shows. Inside `runs`, `f 1` is an action that is not
  yet performed.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** The first row of the ruling's table is refused with its text: `param`,
  `lam`, `curried`, `data`, `value`, `x_mid`, `x_choice`, `x_bind`, `x_inner`,
  `y_annt`, and one `let _ = f 1`.
- **AC-2.** The other rows of that table stay as they are. So does `generic_arg`: a
  function that drops a value of an unknown type is right.
- **AC-2b.** The ruling's sentences stand in `36 §1.1` and `§2.4`, as a commit of
  their own.
- **AC-3.** The 264 files of the class package check as before. A page that loses
  an action is repaired here; any other refusal is a hard stop, with its name.
- **Mutations,** each red on a named row: the question left out in `open_binders`
  (`param`) and at the performed `let` (`x_inner`); the exemption for proofs left
  out. CI is green.

## Stop

- The rule refuses `host_bind` with an ordinary continuation.

Checks: 4 fired: 14 programs were run before the frame was written, three of them
natively. 6 fired: the table is what was tried; a record field was not, since the
program for it does not check.
