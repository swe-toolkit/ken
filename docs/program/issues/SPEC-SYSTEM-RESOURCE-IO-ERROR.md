---
id: SPEC-SYSTEM-RESOURCE-IO-ERROR
title: "Eleven tools carry the same twelve-arm match from a ResourceError to its host error. Add it to Capability.System.ErrorText once"
status: merged
owner: spec
size: S
tier: T2
gate: architect
depends_on: [SPEC-SYSTEM-IO-ERROR-TEXT]
blocks: []
github: null
origin: "Architect evt_7dahx9zmgh56d, reviewing APP-COREUTILS-ERROR-TEXT-ADOPTION; operator 2026-07-11: an idiom seen twice belongs in the language. Steward-framed 2026-12-23."
---

# The host error inside a resource error

## Objective

`Capability.System.ErrorText` exports one total function that returns the host
error a `ResourceError` carries, if it carries one.

```ken
pub fn resource_io_error (e : ResourceError) : Option IOError
```

## Fixed inputs (APP-COREUTILS-ERROR-TEXT-ADOPTION at `1884a1fd2`)

- `ResourceHostIO cause` and `ReleaseFailed _ _ cause` carry one. The other
  ten constructors do not.
- `sum` has exactly this function, named `resource_reason`. `base32`,
  `base64`, `du`, `expand`, `sha256sum`, `sort`, `tac`, `tee`, `unexpand` and
  `wc` have the same match with the text already applied and `Unrecognized
  error` in the other ten arms.
- **Why it returns an `Option`:** each tool keeps its own words for `None`.
- `ResourceError` is in the prelude, so the package needs no new import.

If a fixed input is false on the landed base, stop and report the mismatch.

## Scope

Chapter 95, `catalog/packages/Capability/System/ErrorText.ken.md`,
`conformance/stdlib/system/seed-error-text.md` and the package's test. The
tools are out: Ergo adopts it in a package of its own, after this lands.
RT-HOST-EPERM-IDENTITY also edits chapter 95, in its section 2; keep this in a
section of its own.

## Acceptance

- **AC-1.** The chapter states the function and gives its two cases. The match
  names every constructor, with no catch-all arm, so that a new constructor
  fails to compile here.
- **AC-2.** The seed and the test have one row for each of the twelve
  constructors. Two mutants, each red on a named row and then restored:
  `ReleaseFailed` gives `None`, and `Closed` gives a cause.
- **AC-3.** CV and Architect review; CI is green. A law is not asked for: it
  would restate the match.

## Stop

Hand back if the function needs a new primitive or import.

Checks: 3 fired: searched `examples/` and `catalog/`; eleven tools and no
package have the match. 8 fired: a row for each constructor separates the two
that carry a cause from the ten that do not.
