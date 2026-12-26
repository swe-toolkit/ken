---
id: RT-NATIVE-CLOSURE-NEST-WITH-A-DIRECT-HOST-CALL
title: "A recursive function with a function parameter opens one resource inside another, and the inner body makes its host call directly: the native build is refused. Keep the certificate of the answer's constructor"
status: active
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-CLOSURE-ARGUMENT-NESTED-BRACKET-PLACEMENT]
blocks: [LANG-PRELUDE-BOOL-OPERATIONS-DERIVED]
github: null
origin: "CI red of #6467 (nine rows of rt_native_closure_argument_nested_bracket), traced by runtime-implementer (evt_1bgz9bp7dyh88). Steward-framed 2026-12-26; anchor evt_58n47n8ypsmjy."
---

# A nested resource whose inner body starts with a host call

## Objective

A recursive function with a static function parameter that opens one resource inside
another builds natively and equals `ken run`, also when the inner body makes its one
host call with no choice around it.

## Fixed inputs

- With a console write in the inner body, `main` refuses today: "the finished
  generated-Result proof graph is not closed", with a `ConstructorIdentity` missing.
- With a read at a literal `0` it builds only because `and_bool` leaves a choice in
  front of the read. `LANG-PRELUDE-BOOL-OPERATIONS-DERIVED` removes that choice, so
  it needs this repair first.
- The same programs without the function parameter, or with an offset known only at
  run time, build and are equal.
- **Where it is lost** (`evt_6ctzn90c5e172`): with a function parameter, the code
  after the inner call is a capturing worker. A worker is never among the staged
  bodies, so the closing check has no fact about the constructor that it returns.
- Programs: `/workspaces/ken/tmp/union9` and `/workspaces/ken/tmp/stw-red6467.n5h6`.

## Acceptance

- **AC-1.** Rows against `ken run`: a console write, another host call in the same
  place, and two specializations. Each is refused before the repair.
- **AC-2.** `rt_native_closure_argument_nested_bracket` is green on the tip, and on
  the tip with the Boolean commits replayed on it.
- **AC-3.** Without the repair the rows of AC-1 are red with the text above. A
  certificate that is really missing is still refused, by a row.

## Stop

- The repair would weaken the closing check, or let an answer through without its
  certificate.

Checks: 4 fired: the shape is a source program that `main` refuses. 8 fired: making
the offset a run-time value would turn the rows green and hide the defect, so it is
no repair.
