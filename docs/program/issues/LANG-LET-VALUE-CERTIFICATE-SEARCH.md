---
id: LANG-LET-VALUE-CERTIFICATE-SEARCH
title: "Certificate search does not look through a let value, so a valid program that names its type or value in a let is refused at a refined result"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-LET-VALUE-LOST-IN-OBLIGATION-GOAL]
blocks: []
github: null
origin: "Architect evt_4x5q4dz2jfscn, split from LANG-LET-VALUE-LOST-IN-OBLIGATION-GOAL (ruling evt_7fdjc15jdady0). Steward-framed 2026-12-22. No catalog source needs it, so it ranks after the lane's other work."
---

# Certificate search sees a let's value

## Objective

`let I : Type 0 = Int; n : I = 5 in n` checks at the result type
`{r | r = 5}`, as it does with the `let` written out.

## Fixed inputs

- The predecessor repairs an obligation's goal and its equations. It does not
  change the search for a certificate, so this program stays refused.
- The refusal is incomplete, not unsound.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect).** How the search uses a `let` value, and what bounds it.
- **AC-1.** The program is accepted with the same obligations as its
  written-out twin. A twin with a wrong value stays refused.
- **AC-2.** Dropping the value from the search alone reddens AC-1. CI is green.

## Stop

Hand back if the repair needs a kernel change, or if a certificate found today
changes.

Checks: 3 fired: the Architect searched the issue files and found no frame for
it.
