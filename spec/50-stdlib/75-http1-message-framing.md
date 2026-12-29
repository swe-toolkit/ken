# HTTP/1.1 message framing

> **Status: DRAFT v0.** Section 1 (SPEC-PROTOCOL-HTTP1-MESSAGE-FRAMING)
> records reduced framing evidence in §1.6. Section 2
> (SPEC-PROTOCOL-HTTP1-ROUTING) records a separate checked lookup
> development in §2.3. Scratch evidence does not establish catalog delivery
> or executed conformance for the specified increments.

## 1. Requests and responses

`Protocol.Http1.Message` lives at
`catalog/packages/Protocol/Http1/Message.ken.md`. It frames one request
from the input already accumulated by a caller and renders a response for
an ordinary HTTP/1.1 exchange. It opens no socket and keeps no connection
state. The first `kv_service` slice uses it independently of the record log.

Use `List Octet` throughout. Import the structural `Octet` and `MkOctet`
from `Protocol.Encoding.Varint` (chapter 73 §1.1); do not define another
byte type. Comparing structural octets needs no new trusted fact about
opaque `UInt8`. The client owns the unchecked `UInt8`-to-`Octet` adapter
next to its `bytes_to_list` call; none of the laws specifies that bridge.
The catalog child depends on `SPEC-ENCODING-VARINT-FRAMING`. There is no
kernel, surface, primitive, `LineService` or `Net.Stream` change.

### 1.1 Public types and operations

```ken
pub data Field : Type where {
  MkField : (name : List Octet) → (value : List Octet) → Field
}

export MkField

pub data Request : Type where {
  MkRequest :
    (method : List Octet)
    → (target : List Octet)
    → (fields : List Field)
    → (body : List Octet)
    → Request
}

export MkRequest

pub data Allowance : Type where {
  MkAllowance : (head : Nat) → (body : Nat) → Allowance
}

export MkAllowance

pub data Refusal : Type where {
  RefusedMalformed : Refusal;
  RefusedHeadTooLarge : Refusal;
  RefusedBodyTooLarge : Refusal
}

export RefusedMalformed, RefusedHeadTooLarge, RefusedBodyTooLarge

pub data ReadOutcome : Type where {
  ReadRequest : (request : Request) → (rest : List Octet) → ReadOutcome;
  ReadIncomplete : ReadOutcome;
  ReadRefused : (reason : Refusal) → ReadOutcome
}

export ReadRequest, ReadIncomplete, ReadRefused

pub data LengthDecl : Type where {
  LengthNone : LengthDecl;
  LengthIs : (n : Nat) → LengthDecl;
  LengthBad : LengthDecl
}

export LengthNone, LengthIs, LengthBad

pub data Response : Type where {
  MkResponse :
    (status : Nat)
    → (reason : List Octet)
    → (fields : List Field)
    → (body : List Octet)
    → Response
}

export MkResponse

pub fn read_request (allowance : Allowance) (input : List Octet) : ReadOutcome
pub fn render_request (r : Request) : List Octet
pub fn render_head (r : Request) : List Octet
pub fn declared_length (fields : List Field) : LengthDecl
pub fn token (xs : List Octet) : Prop
pub fn target_ok (xs : List Octet) : Prop
pub fn value_ok (xs : List Octet) : Prop
pub fn request_ok (r : Request) : Prop
pub fn response_ok (r : Response) : Prop
pub fn render_response (r : Response) (ok : response_ok r) : List Octet
pub fn declared_response_length (wire : List Octet) : LengthDecl

pub data ReplyStatus : Type where {
  StatusOk : ReplyStatus;
  StatusBadRequest : ReplyStatus;
  StatusNotFound : ReplyStatus;
  StatusConflict : ReplyStatus;
  StatusContentTooLarge : ReplyStatus;
  StatusHeaderFieldsTooLarge : ReplyStatus;
  StatusInternalError : ReplyStatus
}

export StatusOk, StatusBadRequest, StatusNotFound, StatusConflict,
  StatusContentTooLarge, StatusHeaderFieldsTooLarge, StatusInternalError

pub fn status_code (s : ReplyStatus) : Nat
pub fn refusal_status (why : Refusal) : ReplyStatus
pub fn reply_fields_ok (fs : List Field) : Prop
pub const json_fields : List Field
pub theorem json_fields_ok : reply_fields_ok json_fields
pub fn status_reply
      (s : ReplyStatus) (fs : List Field) (ok : reply_fields_ok fs)
      (body : List Octet) : List Octet
```

### 1.2 Octet grammar and framing declarations

`SP` is `0x20`, `HTAB` is `0x09`, and `CRLF` is `0x0d 0x0a`. Quoted
wire literals are ASCII octets. Methods and field names are nonempty
`token`s. An octet is a `tchar` exactly when it is an ASCII letter or
decimal digit, or is in this set:

```text
! # $ % & ' * + - . ^ _ ` | ~
```

Use the [RFC 9110 §5.6.2 token alphabet][tchar], not AC-0's broader
`Other` class. This keeps delimiters out of method and field-name tokens
and gives the same field-name boundaries to conforming readers. For
example, `X-Tag` is a name and `X(Tag` is not. `target_ok` requires one or
more octets in `0x21`–`0x7e`; it does not check URI syntax or routing.

`value_ok` holds for the empty list, or for a list whose first and last
octets are in `0x21`–`0x7e` or `0x80`–`0xff`, with only those octets,
SP or HTAB in between. The reader accepts the same alphabet with SP and
HTAB also at the edges, then trims both edges. A line of just optional
whitespace has the empty value. High octets in the head are admitted in
field values only. The body is opaque to this grammar.

The request head is a method, SP, target, SP, `HTTP/1.1`, and CRLF;
then zero or more field lines; then a blank CRLF. Each field line is a
name immediately followed by `:`, a value (possibly empty), and CRLF.
There is no whitespace before `:`, no folded continuation line, and no
bare LF or alternate HTTP version. The reader preserves the order and
spelling of names; matching names does not rewrite them.

`declared_length` classifies framing on the complete field list. Compare
whole names by folding ASCII `A`–`Z` to `a`–`z` and leaving every other
octet unchanged. Apply this comparison at every occurrence, including
repeated fields. The result is:

- `LengthBad` if any name is `transfer-encoding`, even if its value is
  empty. This reader implements no transfer coding and never falls back
  to length framing when a transfer coding is declared.
- Otherwise, `LengthNone` if no name is `content-length`.
- Otherwise, `LengthIs n` if every `content-length` value, after trimming
  SP and HTAB, is a nonempty sequence of ASCII decimal digits denoting the
  same `Nat` `n`. Leading zeros are accepted. Equal repeated declarations
  agree on the number; the fields themselves are not merged.
- `LengthBad` otherwise, including disagreement, an empty decimal, a sign,
  a comma-separated list, or any other nondigit. There is no machine-word
  overflow case in the decimal fold.

This specification observer checks framing declarations, not the general
syntax of an arbitrary `Field`. It may construct the full declared `Nat`.
`read_request` checks every field's grammar and uses the bounded decision
in §1.3 instead of calling this observer. The `LengthBad` rule for transfer
coding keeps such a field out of `read_render_one_field` without changing
its `LengthNone` premise.

[tchar]: https://www.rfc-editor.org/rfc/rfc9110.html#section-5.6.2

### 1.3 Request reading and rendering

`MkAllowance h b` gives two independent octet counts. In the head, count
from the first method octet through the LF of the blank CRLF, inclusive.
While still in the head, check the remaining head allowance **before**
looking at the next octet or noticing that input is empty:

1. Zero remaining allowance gives `ReadRefused RefusedHeadTooLarge`.
2. With allowance left, exhaustion at a still-possible head gives
   `ReadIncomplete`. A supplied octet that violates the grammar gives
   `ReadRefused RefusedMalformed`. Otherwise consume the octet and charge
   it to the head allowance.
3. Processing the LF that completes the head exits the head phase, even
   when it uses the last allowed octet. Classify framing as in §1.2, but
   do not evaluate `declared_length`. Check every decimal for syntax and
   compare repeated declarations structurally after removing leading
   zeros (all-zero values have the same normalized spelling). A malformed
   or conflicting declaration, or any transfer-coding declaration, gives
   `ReadRefused RefusedMalformed`, even if a valid declaration exceeds
   `b`. No declaration selects a zero-octet body.
4. For an agreed decimal, fold with the accumulator capped at `Suc b`.
   Each multiply-add must saturate without first constructing a larger
   `Nat`, including intermediate arithmetic. At the cap, remaining
   digits do not increase it; they still participate in syntax checks
   and declaration agreement. Equal capped results are not evidence of
   agreement. A capped result of `Suc b` gives
   `ReadRefused RefusedBodyTooLarge` without reading a body octet.
   Otherwise return `ReadIncomplete` if fewer than the selected number
   of octets are present, or `ReadRequest request rest` with exactly that
   many body octets. Leave all of `rest` untouched.

The framing decision must take work and space bounded by the head length
and `b`, independent of the number denoted by the declaration. In
particular no intermediate `Nat` for the declared body length exceeds
`Suc b`. The cap does not constrain unrelated quantities such as the head
allowance. The laws use `declared_length` extensionally; an equal result
alone does not establish this resource bound.

`render_head` writes the method, SP, target, SP, literal `HTTP/1.1` and
CRLF, then each field as name, `:`, SP, value, CRLF, then the blank CRLF.
`render_request` appends the body. These two constructors of octet lists
do not validate, trim, insert length fields, or escape anything. Their
canonical input domain is `request_ok (MkRequest m t fs body)`:
`token m`, `target_ok t`, `token` and `value_ok` for each field's name and
value respectively, and a framing declaration consistent with the body.
`LengthNone` requires an empty body; `LengthIs n` requires its length to
be `n`; `LengthBad` is excluded. Empty field values stay empty through the
round trip, including the SP written after `:`. Empty `Content-Length`
is nevertheless invalid by §1.2.

A reader result is only a framing verdict. It does not require `Host`,
recognize particular methods, assign target semantics, or authorize a
request. Connection policy, transfer coding, and routing are outside
this package.

### 1.4 Response rendering and length observation

`response_ok` admits body-bearing status codes from 200 through 599,
except 204, 205 and 304, and requires `value_ok` on the reason phrase and
on every field value, `token` on every field name, and no
`transfer-encoding` field. In the reason phrase only, exclude high
octets. An empty reason is allowed. This is the writer for ordinary
responses with a length for the actual body, including a zero-length
body. It does not write informational, no-content or not-modified
responses, replies to HEAD, or successful CONNECT tunnel responses.
The caller owns that request context; status alone does not identify it.

`render_response` takes evidence of `response_ok`, rather than emitting
unvalidated line fragments. It writes `HTTP/1.1`, SP, the three decimal
status digits, SP (even for an empty reason), the reason phrase, and
CRLF. Remove every supplied `content-length` field by the matching rule
of §1.2; preserve all other fields in order and spell them as in
`render_head`. Then write exactly one `Content-Length: ` line with the
length in octets of the actual body, in ASCII decimal (zero as `0`, no
leading zeros otherwise), and CRLF. Write the blank CRLF and the body
unchanged. The caller supplies no authoritative length. Use structural
`Nat` arithmetic and `Octet` digits, not an opaque `Int` or `String`
conversion.

`declared_response_length` observes the **serialized** head, not a
`Response` record or the renderer's intended fields. The status line is
exactly `HTTP/1.1`, SP, three ASCII decimal status digits, one SP, a
reason, and CRLF. Supported statuses are 200 through 599 except 204, 205
and 304, as in `response_ok`. The reason must satisfy `value_ok` with no
high octets. It can be empty after the required SP; extra leading or
trailing whitespace is not admitted. Then read the field grammar of
§1.2 and stop at the blank CRLF, ignoring all bytes after it. Neither
field order nor capitalization affects the length verdict.

An incomplete or malformed head, transfer coding, or more than one
length declaration gives `LengthBad`. A complete supported head without
a length gives `LengthNone`; a single valid decimal length gives
`LengthIs n`. Use the scalar decimal grammar of §1.2; the writer always
uses canonical spelling. This observer builds the declared `Nat` in full
and is not for untrusted peer input. On rendered output the number is the
actual body length: law 4 ties it to the body passed to the writer. The
observer neither reads the body nor checks whether it is present.

#### Shared status replies

`Protocol.Http1.Message` defines the closed `ReplyStatus` roster for
ordinary body-bearing replies. `status_code` gives the `Nat` shown for
each constructor. All seven codes satisfy `response_ok`'s status check;
adding a constructor requires a roster edit, not client-supplied evidence.

| Reply status | Code |
|---|---|
| `StatusOk` | 200 |
| `StatusBadRequest` | 400 |
| `StatusNotFound` | 404 |
| `StatusConflict` | 409 |
| `StatusContentTooLarge` | 413 |
| `StatusHeaderFieldsTooLarge` | 431 |
| `StatusInternalError` | 500 |

`refusal_status` maps request-framing refusals to this roster. It does
not select a response body or assign statuses to routing or domain outcomes.

| Request refusal | Reply status |
|---|---|
| `RefusedMalformed` | `StatusBadRequest` |
| `RefusedHeadTooLarge` | `StatusHeaderFieldsTooLarge` |
| `RefusedBodyTooLarge` | `StatusContentTooLarge` |

`reply_fields_ok fs` is the field part of `response_ok`: one proof that
all fields have `token` names and `value_ok` values, paired with one
proof that none has the name `transfer-encoding` under §1.2's comparison.
This is the conjunction of the two existing private field checks, not a
new runtime validation or a restriction on supplied `content-length`
fields. A caller may prove one closed field list with `(Proved, Proved)`
and reuse that proof for every status and body. The package supplies
the status and empty-reason proofs; it does not export those helpers.
`json_fields` is the one field `Content-Type: application/json`, and
`json_fields_ok` is its proof.

#### Status-reply completion law

A caller can use the shared reply without changing the bytes of an
ordinary response. For every `s`, `fs`, `ok` and `body` of the types in
§1.1, the following lists are equal:

```text
status_reply s fs ok body
  = render_response (MkResponse (status_code s) (Nil Octet) fs body) evidence
```

Here `evidence` denotes `response_ok` evidence for that exact response:
the package's status proof, its empty-reason proof, and the supplied
`ok` for `fs`. This is the defining equation of `status_reply`, not an
extra public theorem name. It requires no new trust. The caller chooses
`body` (including on refusal) and still owns the request context. The
renderer leaves the body unchanged and replaces any supplied length fields
with the single length for the actual body, as above.

For each roster row, empty fields and an empty body give exactly
`HTTP/1.1 <code> \r\nContent-Length: 0\r\n\r\n`, where `<code>` is
replaced by that row's three digits and the SP before the first CRLF is
required. Apply the same observation through `refusal_status` for each
refusal to distinguish the 400, 431 and 413 branches. In particular, a
413-to-414 change still uses an admitted code but changes the output.

With fields `X-Tag: v` then `content-length: 99`, `StatusOk` and body
`{}`, the exact reply is
`HTTP/1.1 200 \r\nX-Tag: v\r\nContent-Length: 2\r\n\r\n{}`.
Replacing the length field with `tRaNsFeR-EnCoDiNg` of the same value
makes the field evidence impossible, even though its grammar still
passes. Likewise, retaining the valid length field but changing the
first field name to `X(Tag` or adding a leading SP to its value fails
the grammar part of the evidence.

### 1.5 Completion laws

All public statements below need catalog-checked proofs with the exact
trusted `GlobalId` set unchanged by the package load. The existing
`add`, `leq_nat`, `lt_nat`, `length` and `list_append` are from
`Data.Numeric.Nat.Arithmetic`, `Core.Classes.LawfulClasses`,
`Data.Numeric.Nat.Order`, `Data.Collections.List` and
`Data.Collections.Derived`, respectively.

1. **Round trip.** A client can preserve every field and split pipelined
   input at exactly the end of a valid message. The required one-field
   specialization retains the ruled type and now admits an empty value
   through `value_ok`. The general statement also covers multiple
   fields and fixed-length bodies.

```ken
pub theorem read_render_one_field
      (s : Nat) (bb : Nat)
      (method : List Octet) (target : List Octet)
      (name : List Octet) (value : List Octet) (rest : List Octet)
      (pm : token method) (pt : target_ok target)
      (pn : token name) (pv : value_ok value)
      (pl : Equal LengthDecl
              (declared_length (Cons Field (MkField name value) (Nil Field)))
              LengthNone)
    : Equal ReadOutcome
        (read_request
          (MkAllowance
            (add s (length Octet (render_head (MkRequest method target (Cons Field (MkField name value) (Nil Field)) (Nil Octet)))))
            bb)
          (list_append Octet
            (render_request (MkRequest method target (Cons Field (MkField name value) (Nil Field)) (Nil Octet)))
            rest))
        (ReadRequest (MkRequest method target (Cons Field (MkField name value) (Nil Field)) (Nil Octet)) rest)

pub theorem read_render_request
      (s : Nat) (bb : Nat)
      (m : List Octet) (t : List Octet) (fs : List Field)
      (body : List Octet) (rest : List Octet)
      (ok : request_ok (MkRequest m t fs body))
      (fits : Equal Bool (leq_nat (length Octet body) bb) True)
    : Equal ReadOutcome
        (read_request
          (MkAllowance (add s (length Octet (render_head (MkRequest m t fs body)))) bb)
          (list_append Octet (render_request (MkRequest m t fs body)) rest))
        (ReadRequest (MkRequest m t fs body) rest)
```

2. **Strict prefix.** With room for the entire canonical message, a
   client can wait for more data at any strict prefix, whether the cut
   is in the head or the body. The nonempty suffix witnesses strictness.
   This does not promise incomplete for a budget-exhausted or malformed
   input.

```ken
pub theorem read_render_incomplete_prefix
      (s : Nat) (bb : Nat)
      (m : List Octet) (t : List Octet) (fs : List Field) (body : List Octet)
      (pre : List Octet) (o : Octet) (post : List Octet)
      (ok : request_ok (MkRequest m t fs body))
      (fits : Equal Bool (leq_nat (length Octet body) bb) True)
      (split : Equal (List Octet)
        (list_append Octet pre (Cons Octet o post))
        (render_request (MkRequest m t fs body)))
    : Equal ReadOutcome
        (read_request
          (MkAllowance (add s (length Octet (render_head (MkRequest m t fs body)))) bb)
          pre)
        ReadIncomplete
```

3. **Allowance refusal.** These two arms let the client stop
   accumulating input. Before the head delimiter, a canonical prefix
   that exhausts the head allowance gives head refusal regardless of
   later input (including no later input). A completed canonical head
   whose declared body does not fit gives body refusal regardless of how
   much of the body arrived. A malformed head may refuse before it
   reaches an allowance boundary; those inputs are not the theorem domain.

```ken
pub theorem read_head_over_allowance
      (bb : Nat) (r : Request)
      (pre : List Octet) (o : Octet) (post : List Octet) (rest : List Octet)
      (ok : request_ok r)
      (split : Equal (List Octet)
        (list_append Octet pre (Cons Octet o post)) (render_head r))
    : Equal ReadOutcome
        (read_request (MkAllowance (length Octet pre) bb)
          (list_append Octet pre rest))
        (ReadRefused RefusedHeadTooLarge)

pub theorem read_body_over_allowance
      (s : Nat) (bb : Nat)
      (m : List Octet) (t : List Octet) (fs : List Field) (body : List Octet)
      (rest : List Octet)
      (ok : request_ok (MkRequest m t fs body))
      (too_large : Equal Bool (lt_nat bb (length Octet body)) True)
    : Equal ReadOutcome
        (read_request
          (MkAllowance (add s (length Octet (render_head (MkRequest m t fs body)))) bb)
          (list_append Octet (render_head (MkRequest m t fs body)) rest))
        (ReadRefused RefusedBodyTooLarge)
```

4. **Response length.** A peer can frame the response using the actual
   serialized length, even when the supplied field list carried a
   different number. A missing or duplicate length line cannot satisfy
   this statement. A structural proof can induct on `Nat` using decimal
successor with carry, relating the digit sequence to the decimal fold.
The wire proof must additionally show that header rendering and reading
preserve the generated digits, with no supplied length surviving.

```ken
pub theorem render_response_content_length
      (status : Nat) (reason : List Octet) (fields : List Field)
      (body : List Octet) (ok : response_ok (MkResponse status reason fields body))
    : Equal LengthDecl
        (declared_response_length
          (render_response (MkResponse status reason fields body) ok))
        (LengthIs (length Octet body))
```

### 1.6 Boundary observations and evidence

At exact head and body allowances a valid request reads successfully.
With one head octet still needed and no head allowance left it refuses;
with one head octet still needed and allowance left it is incomplete. A
complete head declaring five octets at body allowance four refuses before
body input; at allowance five with only three body octets it is incomplete.
A valid decimal declaration far above body allowance 1024 must give
`ReadRefused RefusedBodyTooLarge` while respecting the §1.3 cap. A
nondigit after saturation or a different oversize duplicate must still
give `ReadRefused RefusedMalformed`. Check the bound as well as the
result: an uncapped fold can compute the same result eventually.
A field `X-Tag:` is admissible and its read value is empty; the otherwise
identical `X(Tag:` is malformed. For the response writer, an admitted
response with twelve body octets emits `Content-Length: 12`, including
when its supplied fields declare `content-length: 3`; checking the
observed length against three must fail. These are specification cases,
not a claim that a seed or catalog acceptance suite was run.

Historical AC-0 (`evt_4vaptqadnbtgg`) used scratch over candidate
`81f3035e1`. It checked `read_render_one_field` with a nonempty canonical
value and a broader token alphabet; the scratch trusted identity set was
unchanged (114 before the load, after it, and after the client rows). The
closed examples included mixed-case length, body truncation, head and
body allowance refusal, and preserved trailing input. They did not check
the strengthened or general round trip, open prefix or allowance laws,
or any response renderer or response-length law. No proof, official
conformance, or landed-base D0 recheck is claimed for this chapter.

## 2. Request routing

`Protocol.Http1.Route` lives at
`catalog/packages/Protocol/Http1/Route.ken.md`, beside `Protocol.Http1.Message`.
An application supplies an ordered list of routes over an application-defined
handler tag type. Lookup is pure; it reads only the method and target of a
`Request`. It neither runs a handler nor issues an HTTP response.

### 2.1 Public types and operations

```ken
pub data Route (t : Type) : Type where {
  MkRoute : (method : List Octet) → (prefix : List Octet) → (tag : t) → Route t
}

export MkRoute

pub data Lookup (t : Type) : Type where {
  Matched : (tag : t) → (rest : List Octet) → Lookup t;
  NotAllowed :
    (tag : t) → (rest : List Octet) → (allowed : List (List Octet)) → Lookup t;
  NoRoute : Lookup t
}

export Matched, NotAllowed, NoRoute

pub fn lookup (t : Type) (routes : List (Route t)) (request : Request)
  : Lookup t

pub fn lookup_at
      (t : Type) (routes : List (Route t))
      (method : List Octet) (target : List Octet)
    : Lookup t

pub fn allowed_methods
      (t : Type) (routes : List (Route t)) (target : List Octet)
    : List (List Octet)
```

`lookup` applies `lookup_at` to the request's method and target.
`allowed_methods` lists the methods of every route whose prefix matches the
supplied target, in table order, keeping duplicates.

A route's prefix matches when the target is exactly that prefix followed by a
suffix `rest`. An empty prefix matches every target; a prefix equal to the
whole target leaves an empty suffix. Method equality compares the whole list
of octets without folding case. Both comparisons use
`Protocol.Encoding.Varint.octet_eq` (chapter 73 §1.1). No equality on tags
is required.

- If a route matches both method and prefix, return `Matched tag rest` for
  the first such route in table order. A preceding prefix match for a
  different method does not win.
- Otherwise, if any prefix matches, return `NotAllowed tag rest allowed`. The
  tag and suffix come from the first prefix match in table order. `allowed`
  contains the method of every prefix-matching route in table order, retaining
  duplicates and excluding routes whose prefixes do not match.
- If no prefix matches, return `NoRoute`. This includes an empty table.

This is raw prefix matching, not longest-prefix or path-component matching.
The package does not decode, normalize, split off a query or fragment, or
check whether a suffix names a safe path. It returns the original suffix.
Route imports the shared `octet_eq`, `octet_eq_self`, and `octet_eq_sound`
from Varint rather than defining a private comparison.

The public law vocabulary uses `And` from `Core.Logic.Conjunction` and
`list_append` from `Data.Collections.Derived`. `route_miss` rules out a route
that matches both method and prefix. `prefix_miss` rules out a prefix match
regardless of method. `first_route` and `path_first` pin the tag and suffix
at the first hit and continue only on a miss. `all_miss` rules out a full
match anywhere in the table.

```ken
pub fn route_miss
      (rm : List Octet) (prefix : List Octet)
      (method : List Octet) (target : List Octet)
    : Omega =
  (r : List Octet)
    → Equal (List Octet) rm method
    → Equal (List Octet) target (list_append Octet prefix r)
    → Bottom

pub fn prefix_miss (prefix : List Octet) (target : List Octet) : Omega =
  (r : List Octet) → Equal (List Octet) target (list_append Octet prefix r) → Bottom

pub fn first_route
      (t : Type) (routes : List (Route t)) (method : List Octet)
      (target : List Octet) (tag : t) (rest : List Octet)
    : Omega =
  match routes {
    Nil ↦ Bottom;
    Cons route more ↦
      match route {
        MkRoute rm prefix rt ↦
          And
            ((r : List Octet)
              → Equal (List Octet) rm method
              → Equal (List Octet) target (list_append Octet prefix r)
              → And (Equal (List Octet) rest r) (Equal t rt tag))
            (route_miss rm prefix method target → first_route t more method target tag rest)
      }
  }

pub fn all_miss
      (t : Type) (routes : List (Route t)) (method : List Octet)
      (target : List Octet)
    : Omega =
  match routes {
    Nil ↦ Top;
    Cons route more ↦
      match route {
        MkRoute rm prefix _ ↦ And (route_miss rm prefix method target) (all_miss t more method target)
      }
  }

pub fn path_first
      (t : Type) (routes : List (Route t)) (target : List Octet)
      (tag : t) (rest : List Octet)
    : Omega =
  match routes {
    Nil ↦ Bottom;
    Cons route more ↦
      match route {
        MkRoute _ prefix rt ↦
          And
            ((r : List Octet)
              → Equal (List Octet) target (list_append Octet prefix r)
              → And (Equal (List Octet) rest r) (Equal t rt tag))
            (prefix_miss prefix target → path_first t more target tag rest)
      }
  }
```

### 2.2 Completion laws

These laws are stated over `lookup_at`, the method-and-target operation
used by `lookup`. The package is complete when all four theorem statements
have checked public bodies without changing the exact trusted identity set.

1. **Sound match.** `lookup_matched` lets a dispatcher rely on the returned
   tag and exact suffix belonging to a route with the supplied method and
   a leading prefix of the supplied target.
2. **First match.** The same theorem pins table priority through
   `first_route`. In the reverse direction, `matched_lookup` lets a client
   establish a dispatch result from a known first matching route.

```ken
pub theorem lookup_matched
      (t : Type) (routes : List (Route t)) (method : List Octet)
      (target : List Octet) (tag : t) (rest : List Octet)
    : Equal (Lookup t) (lookup_at t routes method target) (Matched t tag rest)
      → first_route t routes method target tag rest

pub theorem matched_lookup
      (t : Type) (routes : List (Route t)) (method : List Octet)
      (target : List Octet) (tag : t) (rest : List Octet)
    : first_route t routes method target tag rest
      → Equal (Lookup t) (lookup_at t routes method target) (Matched t tag rest)
```

3. **Method not allowed.** `lookup_not_allowed` and `not_allowed_lookup`
   let an application distinguish a known prefix from an absent route,
   keep its path checks on the returned suffix, and rely on the exact
   ordered list of allowed methods. The result requires a prefix match
   and no route matching both method and prefix.

```ken
pub theorem lookup_not_allowed
      (t : Type) (routes : List (Route t)) (method : List Octet)
      (target : List Octet) (tag : t) (rest : List Octet)
      (allowed : List (List Octet))
    : Equal (Lookup t) (lookup_at t routes method target) (NotAllowed t tag rest allowed)
      → And (all_miss t routes method target)
          (And (path_first t routes target tag rest)
               (Equal (List (List Octet)) allowed (allowed_methods t routes target)))

pub theorem not_allowed_lookup
      (t : Type) (routes : List (Route t)) (method : List Octet)
      (target : List Octet) (tag : t) (rest : List Octet)
    : all_miss t routes method target
      → path_first t routes target tag rest
      → Equal (Lookup t) (lookup_at t routes method target) (NotAllowed t tag rest (allowed_methods t routes target))
```

### 2.3 Boundary and evidence

`kv_service` lists GET and PUT for `/kv/`, with separate handler tags. It checks
that the suffix is nonempty and contains neither `?` nor `#` for both `Matched`
and `NotAllowed`. It answers `Missing` when the check refuses or lookup gives
`NoRoute`. With a valid suffix it dispatches `Matched` by tag and answers
`BadRequest` for `NotAllowed`, retaining its existing status policy. It does
not strip the prefix again or compare methods itself.

`file_service` lists GET for `/files/`. On `Matched` it converts the suffix
with `to_host` (§73.1) and applies its existing relative-path check. Other
lookup results and conversion or path-check refusals answer `BadRequest`.
It does not strip the prefix again. In particular, the router does not turn
a `?` in a file name into a query separator.

The following are conformance requirements, not executed results. Give
routes distinct tags within each fixture. Use literal octets and compare
applicable result arms, tags, suffixes, and allowed lists independently.

| Probe | Required distinction |
|---|---|
| Single GET route with an empty prefix; request `GET /a/b` | `Matched` with the route's tag and the complete target `/a/b` as the suffix. |
| Empty route table; request `GET /a/b` | `NoRoute`. |
| Routes `PUT /a/`, `GET /a/`, `GET /a/b`; request `GET /a/bc` | `Matched` with the second tag and `bc`, neither the first prefix hit nor the longest prefix. |
| Routes `PUT /a/`, `GET /a/b`, `PUT /a/`, `PATCH /z/`; request `DELETE /a/bc` | `NotAllowed` with the first tag, `bc`, and `[PUT, GET, PUT]` in that order. |
| Route `GET /a/`; requests `GET /a/` and `get /a/` | `Matched` with empty suffix for `GET`; `NotAllowed` with empty suffix and `[GET]` for `get`. |
| Route `GET /a/`; request `GET /z/` | `NoRoute`, not `NotAllowed`. |
| `DELETE /kv/a`, `DELETE /kv/`, `DELETE /kv/a?x`, `DELETE /kv/a#x` | The lookup gives `NotAllowed` in each case; the application answers `BadRequest` only for the first and `Missing` for the rest. |
| `GET /files/<name>`, `GET /files/../x`, `PUT /files/x` | A safe existing file is served; the traversal suffix matches but the application refuses it; the PUT reports `NotAllowed` at lookup and `BadRequest` at the application. |
| `octet_eq` on `0x01` against itself, then against `0x00`, `0x03`, `0x05`, `0x09`, `0x11`, `0x21`, `0x41`, and `0x81` | `True` for the identity case; `False` for each of the eight comparisons, which differ at exactly one bit position, from bit 0 to bit 7 respectively. |

Architect AC-0 (`evt_4pjrczga4q83b`) reports `ken check` rc 0 on
`2e7778ecf` for the scratch development at
`b5226d10a:architect-probes/route/route-d0.ken`. It checked all four
statements in §2.2 with proof bodies and used only landed imports, without
an axiom, postulate, primitive, or hole. This is evidence for the lookup
laws, not a check of the new public module, the shared-import migration,
or the applications. The catalog must preserve the exact trusted identity
set. Framing, RecordLog, and JsonText behavior must remain unchanged when
their private bit comparisons move to the shared Varint operation.
