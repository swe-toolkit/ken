# Visible ASCII wire text — seed cases

Format: `../../README.md`.
Spec: `spec/50-stdlib/76-application-stream-service-lifecycle.md` §1.1.
Frame: APP-SERVICE-WIRE-TEXT-LITERAL, scope ruling `evt_74cebw6cb2hjp`.

These are authored expectations, not executed by the conformance validator.
The clients use the public `Application.Service.Connection` operations once
catalog delivery makes them available. Octet codes below are unsigned.

## stdlib/application-service/visible-text-output

- spec: §76.1.1.
- promise class: durable invariant.
- given: `visible` and `visible_text` on `""`, `" A~"`, and `"~A "`;
  give `Proved` to each conversion.
- expect: `visible` is `True` on all three. The wires are `Nil Octet`,
  `[32, 65, 126]`, and `[126, 65, 32]`, respectively.
- measured: the intended observations are the Boolean predicates and the
  exact structural octet lists, independently built from literal bits.
- claimed: empty input yields no octets; the result carries exactly one
  octet per character in input order.
- gap: these finite inputs do not prove the conversion for all strings.
- why: the two orders distinguish preserving input order from reversing
  it or sorting the same three characters. Space counts at either edge.

## stdlib/application-service/visible-text-range

- spec: §76.1.1.
- promise class: durable invariant.
- given: `visible` on `" "` (32), `"~"` (126), `"a\u{1F}b"` (31 in the
  middle), `"a\u{7F}b"` (DEL, 127), `"a\tb"` (tab, 9), and
  `"a\u{E9}b"` (é, 233).
- expect: `True`, `True`, `False`, `False`, `False`, and `False`, in that
  order. The escapes denote actual scalars, not literal backslashes.
- measured: the intended observation is the Boolean result for each input.
- claimed: the two bounds are inclusive, and an out-of-range character
  makes the whole text non-visible even when both neighbors are visible.
- gap: the controls sample the range; they do not enumerate Unicode.
- why: the 31/32 and 126/127 boundary pairs catch off-by-one checks, and
  the embedded controls catch skipping a middle character.

## stdlib/application-service/visible-text-not-token-grammar

- spec: §76.1.1; `spec/50-stdlib/75-http1-message-framing.md` §1.2.
- promise class: durable invariant.
- given: `visible "a b"` and `visible "GET /x"`.
- expect: both are `True`. `visible_text "a b" Proved` also checks.
- measured: the intended observations are the two Boolean results and
  acceptance of the conversion with its proof argument.
- claimed: visible ASCII is not an HTTP token check.
- gap: these calls do not test an HTTP parser or claim the strings are
  valid tokens or requests.
- why: space is in the visible range but is not a token character.

The following client is expected to check. The wire assertions use
structural `MkOctet` values with the least significant bit first.

```ken
import Application.Service.Connection (Wire, visible, visible_text)
import Protocol.Encoding.Varint (Octet, MkOctet)

const text_empty : String = ""
const text_forward : String = " A~"
const text_backward : String = "~A "
const text_space : String = " "
const text_tilde : String = "~"
const text_unit_sep : String = "a\u{1F}b"
const text_del : String = "a\u{7F}b"
const text_tab : String = "a\tb"
const text_e_acute : String = "a\u{E9}b"
const text_spaced : String = "a b"
const text_request : String = "GET /x"

theorem empty_is_visible : Equal Bool (visible text_empty) True = Proved
theorem leading_space_is_visible : Equal Bool (visible text_forward) True = Proved
theorem trailing_space_is_visible : Equal Bool (visible text_backward) True = Proved

theorem lower_edge_is_visible : Equal Bool (visible text_space) True = Proved
theorem upper_edge_is_visible : Equal Bool (visible text_tilde) True = Proved
theorem below_lower_edge : Equal Bool (visible text_unit_sep) False = Proved
theorem above_upper_edge : Equal Bool (visible text_del) False = Proved
theorem middle_tab : Equal Bool (visible text_tab) False = Proved
theorem middle_non_ascii : Equal Bool (visible text_e_acute) False = Proved

theorem spaced_text_is_visible : Equal Bool (visible text_spaced) True = Proved
theorem request_prefix_is_visible : Equal Bool (visible text_request) True = Proved
const spaced_wire : Wire = visible_text "a b" Proved

const x20 : Octet = MkOctet False False False False False True False False
const x41 : Octet = MkOctet True False False False False False True False
const x7e : Octet = MkOctet False True True True True True True False

theorem empty_wire : Equal Wire (visible_text text_empty Proved) (Nil Octet) = Proved
theorem wire_in_order
    : Equal (List Octet) (visible_text text_forward Proved)
        (Cons Octet x20 (Cons Octet x41 (Cons Octet x7e (Nil Octet)))) = Refl
theorem wire_other_order
    : Equal (List Octet) (visible_text text_backward Proved)
        (Cons Octet x7e (Cons Octet x41 (Cons Octet x20 (Nil Octet)))) = Refl
```

## stdlib/application-service/visible-text-proof-required

- spec: §76.1.1.
- promise class: durable invariant.
- given: `visible_text "a\tb" Proved`, with an embedded tab.
- expect: rejected at check time at the proof argument; no particular
  diagnostic code or wording is required.
- measured: the intended observation is refusal of the client below.
- claimed: the false range predicate cannot be bypassed with `Proved`.
- gap: this case does not test runtime handling or pin a compiler message.
- why: changing only the middle space of the accepted `spaced_wire` to
  a tab changes `IsTrue (visible text)` from provable to unprovable.

Check separately from the accepted client:

```ken
import Application.Service.Connection (Wire, visible_text)

const tab_wire : Wire = visible_text "a\tb" Proved
```

Provenance: first-party §76.1.1, the existing seed format and Architect
rulings `evt_51r3cbfem781w` and `evt_5ggr5871cs1jn`. No external references
were consulted. No Ken check, conformance execution, or CI is claimed.
