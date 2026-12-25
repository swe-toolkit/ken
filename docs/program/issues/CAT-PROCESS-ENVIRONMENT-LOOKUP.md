---
id: CAT-PROCESS-ENVIRONMENT-LOOKUP
title: "Six tools each look a name up in the environment with their own function, and the catalog's one sits in the configuration decoder. Move it to Capability.Process.Environment with its laws, and use it everywhere"
status: ready
owner: foundation
size: S
tier: T2
gate: architect
depends_on: [CAT-SYSTEM-IO-FOLD-STDIN]
blocks: []
github: null
origin: "Architect evt_6dxactvzn667z, follow-up (b) of CAT-SYSTEM-IO-FOLD-STDIN. Steward-framed 2026-12-25."
---

# One look-up of a name in the environment

## Objective

`Capability.Process.Environment` says what a name stands for in a list of
environment entries, and every program asks it.

## Fixed inputs

- `Application.Configuration.Decoder` has the function already: the public
  `env_config_lookup`. Its type is the one that the tools need.
- `env`, `split` and `timeout` have a copy that returns the value. `wc`, `head` and
  `shuf` have one that says only whether the name is there
  (`evt_41yx054b3g2yz`).
- The text of `Capability.Process.Environment` says today that the package
  "compares no keys".

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

- The function moves to `Capability.Process.Environment` under a neutral name. The
  old name goes; `Decoder` imports the new one.
- Three laws: no entries give nothing; a first entry with the name gives its value;
  a first entry with another name gives the answer of the rest.
- The six tools use it, and their copies go.

## Acceptance

- **AC-1.** `ken check` passes on both packages, on every module that imports them
  and on the six tools. No trusted identity is added.
- **AC-2.** The rows of the six tools and of `Decoder` pass unchanged. One row each
  covers a name that stands twice, an empty value, and a name that is the beginning
  of another one.
- **AC-3.** Mutation: take the last entry with the name instead of the first; a law
  refuses it. CI is green.

## Stop

- A tool answers differently from the shared function for some environment. Report
  the case; GNU's answer decides, not the present copy.

Checks: 3 fired: `env_config_lookup` was found by a search of the catalog; the six
copies are foundation-implementer's sweep.
