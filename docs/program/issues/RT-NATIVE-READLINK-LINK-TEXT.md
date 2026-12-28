---
id: RT-NATIVE-READLINK-LINK-TEXT
title: "`readlink` is refused natively, while `realpath`, which shares its module, builds: reading the text of a link is called a carried recursive hypothesis"
status: merged
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-HAND-WRITTEN-OPERATION-CONTINUATION, RT-NATIVE-PERFORMED-CALL-BESIDE-BRACKET-ARM, APP-COREUTILS-READLINK]
blocks: [RT-NATIVE-BIND-AROUND-A-PERFORMED-BIND]
github: null
origin: "runtime-implementer evt_77rkve3dwwq72; narrowed by the Steward, who framed it 2026-12-28."
---

# A step after a walk, chosen by two matches

## Objective

`examples/readlink/readlink.ken.md` builds natively and equals `ken run`. So does
the ordinary shape in it that is refused today.

## Fixed inputs

Measured with a compiler that holds LATER-STEP, ANSWERED-ACTION, ARM-BRACKET and
PERFORMED-CALL. The programs and logs are in
`/workspaces/ken/tmp/stw-realpath-n.6jYi/rl/`; `b.sh NAME` builds one.

| Program | What it is | Native build |
|---|---|---|
| `rp32` | `realpath` on the shared module | builds in 103 s |
| `readlink` | the page as approved | N0001 after 80 s |
| `v1` | `main` without its choice on a second operand | N0001, same text |
| `v3` | `outcome_for` reads the link only | N0001, same text |
| `v2` | `outcome_for` resolves the whole path only | no end in 540 s, stopped |

- The text is "a carried recursive hypothesis is an eliminated value, not a
  callable, so it takes no arguments, but the call provides 1".
- So `link_text` of `Capability.Filesystem.Path.Resolve` is enough for the refusal,
  and the choice in `main` is not needed. `link_text` calls `text_after`, which
  walks to the directory with `arrive` and then looks at the last name behind two
  more matches. Which part of this is needed is not known.
- `v2` does the same work as `realpath` does, and yet its build does not end.
  Whether it is refused later is not known.

If a fixed input is false on the landed base, stop and report the mismatch.

## AC-0, before any code

Report to the Architect:

- the smallest program that is refused with this text, and one near it that builds;
- the place in the compiler that decides it, and the change that you propose;
- where the time of `v2` goes: a build that ends late, or one that grows.

If `v2` has a cause of its own, say so. It then gets a package, and this one
covers the refusal only.

## Acceptance

- **AC-1.** The smallest program and its neighbours from AC-0 build and equal
  `ken run`, for each arm, with standard output normal and `/dev/full`.
- **AC-2.** `readlink` builds natively and equals `ken run` for a link, a file that
  is no link, a missing name, `-f` through two links, and `-v`. The build's time is
  stated. If the build does not end because of `v2`'s cause, `v3` takes its place
  here, and the page says what is measured.
- **AC-3.** The page of `readlink` says what the native build does.
- **Mutation.** Without the change the rows of AC-1 go red. CI is green.

## Stop

- The change would perform an operation twice, or in another order than `ken run`.
- The refusal would have to be relaxed for a value that is no callable. The refusal
  itself is right (`RT-CARRIED-RESIDUAL-IH-ARITY`, closed 2026-09-18).

Checks: 4 fired: `rp32` builds with the same compiler and module. 7 fired: `v1`
and `v3` keep the refusal, so the choice in `main` is not its cause.
