---
id: LANG-PURE-FUNCTION-TAKES-EFFECT-BY-NAME
title: "A program that defines its own pure function called write or release cannot call it from another pure function: the effect check looks the call up by name and finds the host operation's row. Look it up by the declaration"
status: ready
owner: language
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "ergo-implementer evt_4mxrtbe2682wk, found while writing head. Reproduced by the Steward 2026-12-25 on 72dba250f."
---

# A call has the effects of the function it calls

## Objective

A pure function is pure under every name that the language lets a program give it.

## Fixed inputs

`/workspaces/ken/tmp/stw-name.RaCi/run.sh KEN` checks twelve programs. No program
here imports the operation whose name it uses.

| Program | `ken check` |
|---|---|
| `a`: `fn release` on `Int`, called by a `fn` | refused: `EffectEscapes in 'use_it': FS` |
| `c`, `j`: the same with `write`, called by a `fn` and by a `const` | refused: `Console` |
| `i`: the caller stands before the definition | refused: `FS` |
| `l`: `release` over the program's own data type | refused: `FS` |
| `b`: the function of `a` under another name | accepted |
| `d`: `release` as a parameter's name | accepted |
| `k`: a `proc` that visits `Console` calls the pure `write` | accepted |
| `e` to `h`: the program's own effectful `release` | right in all four |

- **Likely cause, read and not tested.** `register_effect_row` (`modules.rs`) stores
  a row only for a declaration that has one. For a pure function nothing is stored,
  so the entry under that name, made for the host operation, is still there when
  a call is checked.
- `type_carried_rows` and `type_charged_args` are filled beside it in the same way.
- An effectful function does not lose its effect here, so only refusals are known.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Which lookups go by the declaration's
  identity, and what a name-keyed entry is still for, forward references included.
- **AC-1.** All twelve programs give the right answer: `e` and `g` stay refused, and
  the others are accepted.
- **AC-2.** The same pair of rows for a type: a program's own data type with the
  name of a catalog type that carries an effect. If a source program cannot
  reach it, say why.
- **AC-3.** A pure function that calls an effectful one is still refused, with the
  callee in another module and with a forward call. Undoing the repair reddens
  `a`; ignoring every row reddens this one. CI is green.

## Stop

- The repair would accept any program whose real effect is not declared.

Checks: 10 fired: the lookup is by spelling, and the renamed twin `b` is accepted.
3 fired: `docs/program/issues/` was searched for the effect rows and for the two
names; `LANG-EFFECT-ROW-AMBIENT-LABEL-IDENTITY` covers labels, not callees. 9 fired:
the opposite direction, a hidden effect, was tried in `e` to `h`.
