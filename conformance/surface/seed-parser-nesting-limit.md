# Surface conformance — parser nesting limit

This case uses a generated source. `paren(n)` means `n` ASCII `(` characters,
then `x`, then `n` ASCII `)` characters, with no whitespace. The first `(` is
level 1. This notation describes fixture generation, not Ken syntax. These are
forward-contract expectations; they do not claim current `main` implements the
limit.

## surface/grammar/parenthesized-expression-nesting-limit
- spec: `spec/30-surface/32-grammar.md §3`
- status: **RED-UNTIL-LANG-PARSER-NESTED-EXPR-STACK-DEPTH**
- given: `paren(65536)` and `paren(65537)`; observe the parser result only.
- expect:
  - `paren(65536)` is accepted by the parser. This is parser-stage acceptance
    only; it makes no claim that elaboration, traversal, formatting, or
    destruction of the returned tree can handle that depth.
  - `paren(65537)` fails during parsing with structured diagnostic `E0001` and
    message exactly `expression nesting exceeds 65536 levels`. Its span
    covers the opening `(` of level 65537.
- why: the implementation limit applies to nesting entered by an opening `(`;
  the next level is refused at that opener. No limit for other nesting forms
  or guarantee about later processing is asserted.
