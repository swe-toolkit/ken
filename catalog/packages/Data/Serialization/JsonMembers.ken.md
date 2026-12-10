# `JsonMembers` — named members of a JSON object body

Decode a whole JSON body into the object members an endpoint declares, each
with a presence and a value shape, or say which member or which part of the
document is at fault. Encode a response body from the same declarations, with
a proof that it decodes back.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

An endpoint that takes a JSON object body writes the same checks every time:
read the document, make sure nothing but whitespace follows it, find each
expected member by comparing names, refuse a member it does not know, and
test each value's shape. Written by hand, those checks usually answer only
"bad request", so the application cannot say which member failed, and each
copy has to be trusted separately. `kv_service` had its own copy for PUT.

This package states the members as data and does the checks once.
`decode_body` returns one result per declaration, or the first refusal in a
fixed order that names the fault. Two checked laws tie each answer to the
document. The package chooses no HTTP status; the application maps a
refusal to its own.

## Definition

The package reads and renders documents with `Data.Serialization.JsonText`
and compares names with Varint's shared `octet_eq`. `is_white` is
JsonText's test for the four JSON whitespace octets, and `read_render` and
`text_well_formed` carry the encoder's round trip. The Boolean operations
and their eliminations come from the lawful classes, `list_eq` compares
names, `list_append`, `add` and `mul` build and read decimal spellings, and
`sym`, `cong` and `trans` carry the proofs.

```ken
import Core.Classes.LawfulClasses
  (IsTrue,
    bool_and,
    bool_not,
    bool_or,
    or_left,
    or_right,
    and_cases,
    and_true,
    bool_false_of_not_true)

import Core.Logic.Compare (list_eq)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived (list_append)

import Data.Numeric.Nat.Arithmetic (add, mul)

import Data.Serialization.JsonText
  (JsonText,
    TextError,
    TextNull,
    TextBool,
    TextNumber,
    TextString,
    TextArray,
    TextObject,
    TextIncomplete,
    TextUnexpected,
    read,
    number_has_marker,
    is_white,
    render,
    read_render,
    text_well_formed)

import Protocol.Encoding.Varint (Octet, MkOctet, octet_eq, octet_eq_self, octet_eq_sound)
```

### Declarations and results

`MkMemberSpec name presence shape` declares one member. `name` is the
member's decoded name octets. A required member must occur; an optional one
may be missing. `ShapeAny` accepts any value. `ShapeNumber`, `ShapeString`,
`ShapeBool`, `ShapeArray` and `ShapeObject` accept a value with that outer
constructor; they do not look inside it. `ShapeNatural` accepts a number
whose spelling has no sign, fraction or exponent, so `0` and `12` pass and
`-0`, `1.0` and `1e0` do not. No shape converts a number.

On success, the result has one `Decoded` per declaration, in declaration
order. `Present v` carries the member's value unchanged, and `Absent` is an
optional member that does not occur. A member whose value is `null` is
present.

```ken
pub data MemberPresence = MemberRequired | MemberOptional

export MemberRequired, MemberOptional

pub data MemberShape =
  ShapeAny
  | ShapeNatural
  | ShapeNumber
  | ShapeString
  | ShapeBool
  | ShapeArray
  | ShapeObject

export ShapeAny, ShapeNatural, ShapeNumber, ShapeString, ShapeBool, ShapeArray, ShapeObject

pub data MemberSpec = MkMemberSpec (List Octet) MemberPresence MemberShape

export MkMemberSpec

pub data Decoded = Present JsonText | Absent

export Present, Absent

pub data BodyRefusal =
  BodyMalformed TextError
  | BodyTrailing
  | BodyNotObject
  | MemberUndeclared (List Octet)
  | MemberDuplicate (List Octet)
  | MemberMissing (List Octet)
  | MemberWrongShape (List Octet)

export BodyMalformed,
  BodyTrailing,
  BodyNotObject,
  MemberUndeclared,
  MemberDuplicate,
  MemberMissing,
  MemberWrongShape

pub const Decoding : Type = Result BodyRefusal (List Decoded)
```

### Decoding a body

`decode_body` returns the first refusal that applies, in this order:

1. `BodyMalformed t` when `read` refuses the input with `t`.
2. `BodyTrailing` when anything but JSON whitespace follows the value. This
   comes before the value's shape is looked at, so `1 x` trails.
3. `BodyNotObject` when the value is not an object.
4. `MemberUndeclared k` for the first member, in document order, whose name
   `k` has no declaration.
5. Then each declaration in turn: `MemberMissing` for a required member
   that does not occur, `MemberDuplicate` for a member that occurs more
   than once, whatever its values, and `MemberWrongShape` for a single
   occurrence of the wrong shape.

Names compare as decoded octets, so `"a"` and `"a"` are the same name.
A duplicated name that has no declaration is refused as undeclared.

```ken
pub fn decode_body (specs : List MemberSpec) (input : List Octet) : Decoding =
  decode_read specs (read input)
```

### What the laws say

`json_blank` says that a remainder is empty or only JSON whitespace.
`all_declared` says that every member of an object has a declaration.
`agree` relates a member list, the declarations and a decoded list
position by position: a `Present v` needs exactly one member with the
declaration's name, whose value is `v` and passes the shape; an `Absent`
needs no such member and an optional declaration. The two lists must have
the same length.

`body_law specs input r` says what `r` may be, given what `read input`
gives. A malformed read, a nonblank remainder and a non-object each fix
`r` exactly. For an object, a success must satisfy `all_declared` and
`agree`, and a refusal must name a real fault: an undeclared name that
occurs, a declared name that occurs twice or more, a required name that
does not occur, or a declared name that occurs once with a value a
declaration for it rejects. A body-level refusal for a well-formed object
is ruled out.

```ken
const Member : Type = Pair (List Octet) JsonText

pub fn json_blank (rest : List Octet) : Bool =
  match rest {
    Nil ↦ True;
    Cons o tail ↦
      match is_white o {
        True ↦ json_blank tail;
        False ↦ False
      }
  }

pub fn all_declared (specs : List MemberSpec) (ms : List Member) : Omega =
  match ms {
    Nil ↦ Top;
    Cons m rest ↦ (x : IsTrue (declared (member_name m) specs)) × all_declared specs rest
  }

pub fn agree (ms : List Member) (specs : List MemberSpec) (ds : List Decoded) : Omega =
  match specs {
    Nil ↦
      match ds {
        Nil ↦ Top;
        Cons d dt ↦ Bottom
      };
    Cons s rest ↦
      match ds {
        Nil ↦ Bottom;
        Cons d dt ↦ (x : spec_agrees ms s d) × agree ms rest dt
      }
  }

pub fn body_law (specs : List MemberSpec) (input : List Octet) (r : Decoding) : Omega =
  read_law specs (read input) r
```

### The laws

`decode_body_sound` says that every answer satisfies `body_law`.
`decode_body_complete` runs the other way for success: a body that reads
as an object followed only by whitespace, whose members are all declared
and agree with a decoded list, decodes to exactly that list.

```ken
pub theorem decode_body_sound
      (specs : List MemberSpec) (input : List Octet)
    : body_law specs input (decode_body specs input) =
  read_sound specs (read input)

pub theorem decode_body_complete
      (specs : List MemberSpec)
      (input : List Octet)
      (ms : List Member)
      (rest : List Octet)
      (ds : List Decoded)
      (parsed : Equal
        (Result TextError (Pair JsonText (List Octet)))
        (read input)
        (Ok
          TextError
          (Pair JsonText (List Octet))
          (mk_pair JsonText (List Octet) (TextObject ms) rest)))
      (blank : IsTrue (json_blank rest))
      (a : all_declared specs ms)
      (g : agree ms specs ds)
    : Equal Decoding (decode_body specs input) (Ok BodyRefusal (List Decoded) ds) =
  J
    (λx _. Equal Decoding (decode_read specs x) (Ok BodyRefusal (List Decoded) ds))
    (J
      (λb _.
        Equal Decoding (decode_text specs b (TextObject ms)) (Ok BodyRefusal (List Decoded) ds))
      (object_complete specs ms ds a g)
      (sym Bool (json_blank rest) True blank))
    (sym
      (Result TextError (Pair JsonText (List Octet)))
      (read input)
      (Ok
        TextError
        (Pair JsonText (List Octet))
        (mk_pair JsonText (List Octet) (TextObject ms) rest))
      parsed)
```

### The decoder

Everything below is private. `decode_read`, `decode_text` and `decode_doc`
take the three body-level steps. `object_members` projects an object's
members as an `Option`, so the proofs match on the `Option` rather than on
`JsonText` itself. `decode_object` looks for the first undeclared name and
otherwise hands the declarations to `decode_members`, which decides each
one from `occurrence`: no member, one member with its value, or more than
one.

```ken
const Name : Type = List Octet

fn decode_read
      (specs : List MemberSpec) (parsed : Result TextError (Pair JsonText (List Octet)))
    : Decoding =
  match parsed {
    Err e ↦ Err BodyRefusal (List Decoded) (BodyMalformed e);
    Ok p ↦
      decode_text
        specs
        (json_blank (pair_snd JsonText (List Octet) p))
        (pair_fst JsonText (List Octet) p)
  }

fn decode_text (specs : List MemberSpec) (blank : Bool) (doc : JsonText) : Decoding =
  match blank {
    False ↦ Err BodyRefusal (List Decoded) BodyTrailing;
    True ↦ decode_doc specs (object_members doc)
  }

fn decode_doc (specs : List MemberSpec) (found : Option (List Member)) : Decoding =
  match found {
    Some ms ↦ decode_object specs ms;
    None ↦ Err BodyRefusal (List Decoded) BodyNotObject
  }

fn object_members (doc : JsonText) : Option (List Member) =
  match doc {
    TextObject ms ↦ Some (List Member) ms;
    TextNull ↦ None (List Member);
    TextBool b ↦ None (List Member);
    TextNumber ds ↦ None (List Member);
    TextString s ↦ None (List Member);
    TextArray xs ↦ None (List Member)
  }

fn decode_object (specs : List MemberSpec) (ms : List Member) : Decoding =
  decode_object_at specs ms (undeclared specs ms)

fn decode_object_at
      (specs : List MemberSpec) (ms : List Member) (found : Option Name)
    : Decoding =
  match found {
    Some k ↦ Err BodyRefusal (List Decoded) (MemberUndeclared k);
    None ↦ decode_members specs ms
  }

fn decode_members (specs : List MemberSpec) (ms : List Member) : Decoding =
  match specs {
    Nil ↦ Ok BodyRefusal (List Decoded) (Nil Decoded);
    Cons s rest ↦
      match s {
        MkMemberSpec name presence shape ↦
          decode_cons
            (decode_one name presence shape (occurrence name ms))
            (decode_members rest ms)
      }
  }

fn decode_cons (head : Result BodyRefusal Decoded) (tail : Decoding) : Decoding =
  match head {
    Err e ↦ Err BodyRefusal (List Decoded) e;
    Ok d ↦
      match tail {
        Err e ↦ Err BodyRefusal (List Decoded) e;
        Ok ds ↦ Ok BodyRefusal (List Decoded) (Cons Decoded d ds)
      }
  }

data Occurrence = NoMember | OneMember JsonText | ManyMembers

fn decode_one
      (name : Name) (presence : MemberPresence) (shape : MemberShape) (found : Occurrence)
    : Result BodyRefusal Decoded =
  match found {
    NoMember ↦
      match presence {
        MemberRequired ↦ Err BodyRefusal Decoded (MemberMissing name);
        MemberOptional ↦ Ok BodyRefusal Decoded Absent
      };
    OneMember v ↦ shape_check name v (shape_ok shape v);
    ManyMembers ↦ Err BodyRefusal Decoded (MemberDuplicate name)
  }

fn shape_check (name : Name) (v : JsonText) (fits : Bool) : Result BodyRefusal Decoded =
  match fits {
    True ↦ Ok BodyRefusal Decoded (Present v);
    False ↦ Err BodyRefusal Decoded (MemberWrongShape name)
  }

fn name_eq (a : Name) (b : Name) : Bool = list_eq Octet octet_eq a b

fn member_name (m : Member) : Name = pair_fst (List Octet) JsonText m

fn member_value (m : Member) : JsonText = pair_snd (List Octet) JsonText m

fn occurrence (name : Name) (ms : List Member) : Occurrence =
  match ms {
    Nil ↦ NoMember;
    Cons m rest ↦
      occurrence_step (name_eq (member_name m) name) (member_value m) (occurrence name rest)
  }

fn occurrence_step (hit : Bool) (v : JsonText) (later : Occurrence) : Occurrence =
  match hit {
    False ↦ later;
    True ↦
      match later {
        NoMember ↦ OneMember v;
        OneMember w ↦ ManyMembers;
        ManyMembers ↦ ManyMembers
      }
  }

fn spec_name (s : MemberSpec) : Name =
  match s {
    MkMemberSpec name presence shape ↦ name
  }

fn declared (k : Name) (specs : List MemberSpec) : Bool =
  match specs {
    Nil ↦ False;
    Cons s rest ↦ bool_or (name_eq k (spec_name s)) (declared k rest)
  }

fn undeclared (specs : List MemberSpec) (ms : List Member) : Option Name =
  match ms {
    Nil ↦ None Name;
    Cons m rest ↦
      undeclared_step (declared (member_name m) specs) (member_name m) (undeclared specs rest)
  }

fn undeclared_step (known : Bool) (k : Name) (later : Option Name) : Option Name =
  match known {
    True ↦ later;
    False ↦ Some Name k
  }
```

`shape_ok` is the shape test. `read` has already checked the number
grammar, so a spelling with no marker (`number_has_marker` is `False`) that
does not start with `-` is an unsigned integer. The empty spelling, which
`read` never produces, is refused.

```ken
const minus : Octet = MkOctet True False True True False True False False

fn natural_spelling (ds : List Octet) : Bool =
  match number_has_marker ds {
    True ↦ False;
    False ↦
      match ds {
        Nil ↦ False;
        Cons first rest ↦ bool_not (octet_eq first minus)
      }
  }

fn shape_ok (shape : MemberShape) (v : JsonText) : Bool =
  match shape {
    ShapeAny ↦ True;
    ShapeNatural ↦
      match v {
        TextNumber ds ↦ natural_spelling ds;
        TextNull ↦ False;
        TextBool b ↦ False;
        TextString s ↦ False;
        TextArray xs ↦ False;
        TextObject ms ↦ False
      };
    ShapeNumber ↦
      match v {
        TextNumber ds ↦ True;
        TextNull ↦ False;
        TextBool b ↦ False;
        TextString s ↦ False;
        TextArray xs ↦ False;
        TextObject ms ↦ False
      };
    ShapeString ↦
      match v {
        TextString s ↦ True;
        TextNull ↦ False;
        TextBool b ↦ False;
        TextNumber ds ↦ False;
        TextArray xs ↦ False;
        TextObject ms ↦ False
      };
    ShapeBool ↦
      match v {
        TextBool b ↦ True;
        TextNull ↦ False;
        TextString s ↦ False;
        TextNumber ds ↦ False;
        TextArray xs ↦ False;
        TextObject ms ↦ False
      };
    ShapeArray ↦
      match v {
        TextArray xs ↦ True;
        TextNull ↦ False;
        TextBool b ↦ False;
        TextString s ↦ False;
        TextNumber ds ↦ False;
        TextObject ms ↦ False
      };
    ShapeObject ↦
      match v {
        TextObject ms ↦ True;
        TextNull ↦ False;
        TextBool b ↦ False;
        TextString s ↦ False;
        TextNumber ds ↦ False;
        TextArray xs ↦ False
      }
  }
```

### Law vocabulary steps

The private predicates behind the public ones. `named_none`, `named_some`
and `named_many` say that a name occurs not at all, at least once and at
least twice; `sole_where name ms q` says that it occurs exactly once with a
value satisfying `q`. Each is written through a step function on the name
comparison, so a proof can split on that comparison. `occurrence_law` says
what an `Occurrence` claims about the members. `declared_required` and
`rejected` are the declaration-side facts the refusals name.

```ken
fn none_step (hit : Bool) (later : Omega) : Omega =
  match hit {
    True ↦ Bottom;
    False ↦ later
  }

fn named_none (name : Name) (ms : List Member) : Omega =
  match ms {
    Nil ↦ Top;
    Cons m rest ↦ none_step (name_eq (member_name m) name) (named_none name rest)
  }

fn sole_step (hit : Bool) (here : Omega) (none_later : Omega) (sole_later : Omega) : Omega =
  match hit {
    True ↦ (x : here) × none_later;
    False ↦ sole_later
  }

fn sole_where (name : Name) (ms : List Member) (q : JsonText → Omega) : Omega =
  match ms {
    Nil ↦ Bottom;
    Cons m rest ↦
      sole_step
        (name_eq (member_name m) name)
        (q (member_value m))
        (named_none name rest)
        (sole_where name rest q)
  }

fn value_is (v : JsonText) (w : JsonText) : Omega = Equal JsonText w v

fn sole (name : Name) (v : JsonText) (ms : List Member) : Omega =
  sole_where name ms (value_is v)

fn some_step (hit : Bool) (later : Omega) : Omega =
  match hit {
    True ↦ Top;
    False ↦ later
  }

fn named_some (name : Name) (ms : List Member) : Omega =
  match ms {
    Nil ↦ Bottom;
    Cons m rest ↦ some_step (name_eq (member_name m) name) (named_some name rest)
  }

fn many_step (hit : Bool) (some_later : Omega) (many_later : Omega) : Omega =
  match hit {
    True ↦ some_later;
    False ↦ many_later
  }

fn named_many (name : Name) (ms : List Member) : Omega =
  match ms {
    Nil ↦ Bottom;
    Cons m rest ↦
      many_step (name_eq (member_name m) name) (named_some name rest) (named_many name rest)
  }

fn occurrence_law (name : Name) (ms : List Member) (o : Occurrence) : Omega =
  match o {
    NoMember ↦ named_none name ms;
    OneMember w ↦ sole name w ms;
    ManyMembers ↦ named_many name ms
  }

fn occurrence_law_cons
      (hit : Bool) (v : JsonText) (name : Name) (rest : List Member) (o : Occurrence)
    : Omega =
  match o {
    NoMember ↦ none_step hit (named_none name rest);
    OneMember w ↦ sole_step hit (Equal JsonText v w) (named_none name rest) (sole name w rest);
    ManyMembers ↦ many_step hit (named_some name rest) (named_many name rest)
  }

fn spec_requires (k : Name) (s : MemberSpec) : Bool =
  match s {
    MkMemberSpec name presence shape ↦
      match presence {
        MemberRequired ↦ name_eq k name;
        MemberOptional ↦ False
      }
  }

fn declared_required (k : Name) (specs : List MemberSpec) : Bool =
  match specs {
    Nil ↦ False;
    Cons s rest ↦ bool_or (spec_requires k s) (declared_required k rest)
  }

fn rejects_step (fits : Bool) (named : Bool) : Bool =
  match fits {
    True ↦ False;
    False ↦ named
  }

fn spec_rejects (k : Name) (v : JsonText) (s : MemberSpec) : Bool =
  match s {
    MkMemberSpec name presence shape ↦ rejects_step (shape_ok shape v) (name_eq k name)
  }

fn rejected (k : Name) (v : JsonText) (specs : List MemberSpec) : Bool =
  match specs {
    Nil ↦ False;
    Cons s rest ↦ bool_or (spec_rejects k v s) (rejected k v rest)
  }

fn rejected_by (k : Name) (specs : List MemberSpec) (w : JsonText) : Omega =
  IsTrue (rejected k w specs)

fn spec_agrees (ms : List Member) (s : MemberSpec) (d : Decoded) : Omega =
  match s {
    MkMemberSpec name presence shape ↦
      match d {
        Present v ↦ (x : sole name v ms) × IsTrue (shape_ok shape v);
        Absent ↦ (x : named_none name ms) × Equal MemberPresence presence MemberOptional
      }
  }
```

`body_law` unfolds through `read_law`, `text_law` and `doc_law`, which
follow the decoder's three body-level steps, to `object_law` for an object.
`members_law` and `one_law` state the same thing for the declaration pass
and for one declaration, and `undeclared_law` for the undeclared-name scan.

```ken
fn read_law
      (specs : List MemberSpec)
      (parsed : Result TextError (Pair JsonText (List Octet)))
      (r : Decoding)
    : Omega =
  match parsed {
    Err t ↦ Equal Decoding r (Err BodyRefusal (List Decoded) (BodyMalformed t));
    Ok p ↦
      text_law
        specs
        (json_blank (pair_snd JsonText (List Octet) p))
        (pair_fst JsonText (List Octet) p)
        r
  }

fn text_law (specs : List MemberSpec) (blank : Bool) (doc : JsonText) (r : Decoding) : Omega =
  match blank {
    False ↦ Equal Decoding r (Err BodyRefusal (List Decoded) BodyTrailing);
    True ↦ doc_law specs (object_members doc) r
  }

fn doc_law (specs : List MemberSpec) (found : Option (List Member)) (r : Decoding) : Omega =
  match found {
    Some ms ↦ object_law specs ms r;
    None ↦ Equal Decoding r (Err BodyRefusal (List Decoded) BodyNotObject)
  }

fn object_law (specs : List MemberSpec) (ms : List Member) (r : Decoding) : Omega =
  match r {
    Ok ds ↦ (x : all_declared specs ms) × agree ms specs ds;
    Err e ↦ object_refusal specs ms e
  }

fn object_refusal (specs : List MemberSpec) (ms : List Member) (e : BodyRefusal) : Omega =
  match e {
    BodyMalformed t ↦ Bottom;
    BodyTrailing ↦ Bottom;
    BodyNotObject ↦ Bottom;
    MemberUndeclared k ↦ (x : named_some k ms) × Equal Bool (declared k specs) False;
    MemberDuplicate k ↦ members_refusal specs ms (MemberDuplicate k);
    MemberMissing k ↦ members_refusal specs ms (MemberMissing k);
    MemberWrongShape k ↦ members_refusal specs ms (MemberWrongShape k)
  }

fn members_refusal (specs : List MemberSpec) (ms : List Member) (e : BodyRefusal) : Omega =
  match e {
    BodyMalformed t ↦ Bottom;
    BodyTrailing ↦ Bottom;
    BodyNotObject ↦ Bottom;
    MemberUndeclared k ↦ Bottom;
    MemberDuplicate k ↦ (x : named_many k ms) × IsTrue (declared k specs);
    MemberMissing k ↦ (x : named_none k ms) × IsTrue (declared_required k specs);
    MemberWrongShape k ↦ sole_where k ms (rejected_by k specs)
  }

fn members_law (ms : List Member) (specs : List MemberSpec) (r : Decoding) : Omega =
  match r {
    Ok ds ↦ agree ms specs ds;
    Err e ↦ members_refusal specs ms e
  }

fn one_law
      (ms : List Member)
      (s : MemberSpec)
      (rest : List MemberSpec)
      (h : Result BodyRefusal Decoded)
    : Omega =
  match h {
    Ok d ↦ spec_agrees ms s d;
    Err e ↦ members_refusal (Cons MemberSpec s rest) ms e
  }

fn undeclared_law (specs : List MemberSpec) (ms : List Member) (found : Option Name) : Omega =
  match found {
    None ↦ all_declared specs ms;
    Some k ↦ (x : named_some k ms) × Equal Bool (declared k specs) False
  }
```

### Proof steps: soundness

`read_sound`, `text_sound` and `doc_sound` follow the decoder's body-level
steps; each step's answer is fixed by its law. For an object,
`object_sound` combines `undeclared_sound`, which shows that the scan
finds an undeclared name that occurs or proves `all_declared`, with
`members_sound`, which inducts on the declarations. At each declaration,
`occurrence_sound` shows that `occurrence` reports the members truly,
`one_sound` turns that report into the declaration's law, and
`cons_sound` combines it with the rest; `refusal_later` lifts a refusal
from a later declaration to the whole list.

`octets_eq_self` says that a name equals itself under `list_eq`. It rewrites
the head comparison with `J`, using Varint's `octet_eq_self`, because
`list_eq` matches on that comparison's result. RecordLog and Route keep
private copies of the same lemma.

```ken
theorem read_sound
      (specs : List MemberSpec) (parsed : Result TextError (Pair JsonText (List Octet)))
    : read_law specs parsed (decode_read specs parsed) =
  match parsed {
    Err t ↦ Refl;
    Ok p ↦
      text_sound
        specs
        (json_blank (pair_snd JsonText (List Octet) p))
        (pair_fst JsonText (List Octet) p)
  }

theorem text_sound
      (specs : List MemberSpec) (blank : Bool) (doc : JsonText)
    : text_law specs blank doc (decode_text specs blank doc) =
  match blank {
    False ↦ Proved;
    True ↦ doc_sound specs (object_members doc)
  }

theorem doc_sound
      (specs : List MemberSpec) (found : Option (List Member))
    : doc_law specs found (decode_doc specs found) =
  match found {
    Some ms ↦ object_sound specs ms;
    None ↦ Proved
  }

theorem object_sound
      (specs : List MemberSpec) (ms : List Member)
    : object_law specs ms (decode_object specs ms) =
  object_at_sound specs ms (undeclared specs ms) (undeclared_sound specs ms)

theorem object_at_sound
      (specs : List MemberSpec) (ms : List Member) (found : Option Name)
    : undeclared_law specs ms found → object_law specs ms (decode_object_at specs ms found) =
  match found {
    Some k ↦ λh. h;
    None ↦ λh. members_to_object specs ms h (decode_members specs ms) (members_sound ms specs)
  }

theorem members_to_object
      (specs : List MemberSpec) (ms : List Member) (a : all_declared specs ms) (r : Decoding)
    : members_law ms specs r → object_law specs ms r =
  match r {
    Ok ds ↦ λb. (a, b);
    Err e ↦
      match e {
        BodyMalformed t ↦ λb. b;
        BodyTrailing ↦ λb. b;
        BodyNotObject ↦ λb. b;
        MemberUndeclared k ↦ λb. absurd b;
        MemberDuplicate k ↦ λb. b;
        MemberMissing k ↦ λb. b;
        MemberWrongShape k ↦ λb. b
      }
  }

theorem undeclared_sound
      (specs : List MemberSpec) (ms : List Member)
    : undeclared_law specs ms (undeclared specs ms) =
  match ms {
    Nil ↦ Proved;
    Cons m rest ↦
      undeclared_cons
        specs
        m
        rest
        (declared (member_name m) specs)
        (undeclared specs rest)
        Refl
        (undeclared_sound specs rest)
  }

theorem undeclared_cons
      (specs : List MemberSpec)
      (m : Member)
      (rest : List Member)
      (known : Bool)
      (later : Option Name)
    : Equal Bool (declared (member_name m) specs) known
      → undeclared_law specs rest later
      → undeclared_law specs
        (Cons Member m rest)
        (undeclared_step known (member_name m) later) =
  match known {
    True ↦
      match later {
        None ↦ λe. λh. (e, h);
        Some k ↦ λe. λh. (some_later (name_eq (member_name m) k) (named_some k rest) h.1, h.2)
      };
    False ↦
      λe.
        λh.
          (some_here (name_eq (member_name m) (member_name m)) (named_some
            (member_name m)
            rest) (octets_eq_self (member_name m)),
            e)
  }

theorem members_sound
      (ms : List Member) (specs : List MemberSpec)
    : members_law ms specs (decode_members specs ms) =
  match specs {
    Nil ↦ Proved;
    Cons s rest ↦
      match s {
        MkMemberSpec name presence shape ↦
          cons_sound
            ms
            (MkMemberSpec name presence shape)
            rest
            (decode_one name presence shape (occurrence name ms))
            (decode_members rest ms)
            (one_sound
              ms
              name
              presence
              shape
              rest
              (occurrence name ms)
              (occurrence_sound name ms))
            (members_sound ms rest)
      }
  }

theorem cons_sound
      (ms : List Member)
      (s : MemberSpec)
      (rest : List MemberSpec)
      (h : Result BodyRefusal Decoded)
      (t : Decoding)
    : one_law ms s rest h
      → members_law ms rest t
      → members_law ms (Cons MemberSpec s rest) (decode_cons h t) =
  match h {
    Err e ↦ λa. λb. a;
    Ok d ↦
      match t {
        Err e ↦ λa. λb. refusal_later ms s rest e b;
        Ok ds ↦ λa. λb. (a, b)
      }
  }

theorem refusal_later
      (ms : List Member) (s : MemberSpec) (rest : List MemberSpec) (e : BodyRefusal)
    : members_refusal rest ms e → members_refusal (Cons MemberSpec s rest) ms e =
  match e {
    BodyMalformed t ↦ λh. h;
    BodyTrailing ↦ λh. h;
    BodyNotObject ↦ λh. h;
    MemberUndeclared k ↦ λh. h;
    MemberDuplicate k ↦ λh. (h.1, or_right (name_eq k (spec_name s)) (declared k rest) h.2);
    MemberMissing k ↦ λh. (h.1, or_right (spec_requires k s) (declared_required k rest) h.2);
    MemberWrongShape k ↦
      λh.
        sole_map
          k
          ms
          (rejected_by k rest)
          (rejected_by k (Cons MemberSpec s rest))
          (rejected_later k s rest)
          h
  }

theorem rejected_later
      (k : Name) (s : MemberSpec) (rest : List MemberSpec) (w : JsonText)
    : rejected_by k rest w → rejected_by k (Cons MemberSpec s rest) w =
  or_right (spec_rejects k w s) (rejected k w rest)

theorem one_sound
      (ms : List Member)
      (name : Name)
      (presence : MemberPresence)
      (shape : MemberShape)
      (rest : List MemberSpec)
      (o : Occurrence)
    : occurrence_law name ms o
      → one_law ms (MkMemberSpec name presence shape) rest (decode_one name presence shape o) =
  match o {
    NoMember ↦
      match presence {
        MemberRequired ↦
          λh.
            (h,
              or_left (name_eq name name) (declared_required name rest) (octets_eq_self name));
        MemberOptional ↦ λh. (h, Proved)
      };
    OneMember v ↦ λh. shape_sound ms name presence shape rest v (shape_ok shape v) Refl h;
    ManyMembers ↦
      λh. (h, or_left (name_eq name name) (declared name rest) (octets_eq_self name))
  }

theorem shape_sound
      (ms : List Member)
      (name : Name)
      (presence : MemberPresence)
      (shape : MemberShape)
      (rest : List MemberSpec)
      (v : JsonText)
      (fits : Bool)
    : Equal Bool (shape_ok shape v) fits
      → sole name v ms
      → one_law ms (MkMemberSpec name presence shape) rest (shape_check name v fits) =
  match fits {
    True ↦ λe. λh. (h, e);
    False ↦
      λe.
        λh.
          sole_map
            name
            ms
            (value_is v)
            (rejected_by name (Cons MemberSpec (MkMemberSpec name presence shape) rest))
            (λw.
              λsame.
                J
                  (λx _.
                    rejected_by
                      name
                      (Cons MemberSpec (MkMemberSpec name presence shape) rest)
                      x)
                  (or_left
                    (spec_rejects name v (MkMemberSpec name presence shape))
                    (rejected name v rest)
                    (J
                      (λb _. IsTrue (rejects_step b (name_eq name name)))
                      (octets_eq_self name)
                      (sym Bool (shape_ok shape v) False e)))
                  (sym JsonText w v same))
            h
  }

theorem occurrence_sound
      (name : Name) (ms : List Member)
    : occurrence_law name ms (occurrence name ms) =
  match ms {
    Nil ↦ Proved;
    Cons m rest ↦
      occurrence_unfold
        m
        name
        rest
        (occurrence name (Cons Member m rest))
        (occurrence_cons
          (name_eq (member_name m) name)
          (member_value m)
          name
          rest
          (occurrence name rest)
          (occurrence_sound name rest))
  }

theorem occurrence_unfold
      (m : Member) (name : Name) (rest : List Member) (o : Occurrence)
    : occurrence_law_cons (name_eq (member_name m) name) (member_value m) name rest o
      → occurrence_law name (Cons Member m rest) o =
  match o {
    NoMember ↦ λh. h;
    OneMember w ↦ λh. h;
    ManyMembers ↦ λh. h
  }

theorem occurrence_cons
      (hit : Bool) (v : JsonText) (name : Name) (rest : List Member) (later : Occurrence)
    : occurrence_law name rest later
      → occurrence_law_cons hit v name rest (occurrence_step hit v later) =
  match hit {
    False ↦
      match later {
        NoMember ↦ λih. ih;
        OneMember w ↦ λih. ih;
        ManyMembers ↦ λih. ih
      };
    True ↦
      match later {
        NoMember ↦ λih. (Refl, ih);
        OneMember w ↦ λih. sole_some name w rest ih;
        ManyMembers ↦ λih. many_some name rest ih
      }
  }

theorem sole_some
      (name : Name) (v : JsonText) (ms : List Member)
    : sole name v ms → named_some name ms =
  match ms {
    Nil ↦ λs. s;
    Cons m rest ↦
      sole_some_step
        (name_eq (member_name m) name)
        (Equal JsonText (member_value m) v)
        (named_none name rest)
        (sole name v rest)
        (named_some name rest)
        (sole_some name v rest)
  }

theorem sole_some_step
      (hit : Bool)
      (here : Omega)
      (none_later : Omega)
      (sole_later : Omega)
      (some_later : Omega)
      (ih : sole_later → some_later)
    : sole_step hit here none_later sole_later → some_step hit some_later =
  match hit {
    True ↦ λs. Proved;
    False ↦ λs. ih s
  }

theorem many_some (name : Name) (ms : List Member) : named_many name ms → named_some name ms =
  match ms {
    Nil ↦ λs. s;
    Cons m rest ↦
      many_some_step
        (name_eq (member_name m) name)
        (named_some name rest)
        (named_many name rest)
        (many_some name rest)
  }

theorem many_some_step
      (hit : Bool) (some_later : Omega) (many_later : Omega) (ih : many_later → some_later)
    : many_step hit some_later many_later → some_step hit some_later =
  match hit {
    True ↦ λs. Proved;
    False ↦ λs. ih s
  }

theorem sole_map
      (name : Name)
      (ms : List Member)
      (p : JsonText → Omega)
      (q : JsonText → Omega)
      (f : (w : JsonText) → p w → q w)
    : sole_where name ms p → sole_where name ms q =
  match ms {
    Nil ↦ λs. s;
    Cons m rest ↦
      sole_map_step
        (name_eq (member_name m) name)
        (p (member_value m))
        (q (member_value m))
        (named_none name rest)
        (sole_where name rest p)
        (sole_where name rest q)
        (f (member_value m))
        (sole_map name rest p q f)
  }

theorem sole_map_step
      (hit : Bool)
      (p_here : Omega)
      (q_here : Omega)
      (none_later : Omega)
      (p_later : Omega)
      (q_later : Omega)
      (f_here : p_here → q_here)
      (f_later : p_later → q_later)
    : sole_step hit p_here none_later p_later → sole_step hit q_here none_later q_later =
  match hit {
    True ↦ λs. (f_here s.1, s.2);
    False ↦ λs. f_later s
  }

theorem octets_eq_self (xs : List Octet) : Equal Bool (list_eq Octet octet_eq xs xs) True =
  match xs {
    Nil ↦ Proved;
    Cons x rest ↦
      J
        (λb _.
          Equal
            Bool
            (match b {
              True ↦ list_eq Octet octet_eq rest rest;
              False ↦ False
            })
            True)
        (octets_eq_self rest)
        (sym Bool (octet_eq x x) True (octet_eq_self x))
  }

theorem some_later (hit : Bool) (later : Omega) : later → some_step hit later =
  match hit {
    True ↦ λh. Proved;
    False ↦ λh. h
  }

theorem some_here (hit : Bool) (later : Omega) (h : IsTrue hit) : some_step hit later =
  J (λb _. some_step b later) Proved (sym Bool hit True h)
```

### Proof steps: completeness

`object_complete` rewrites the undeclared-name scan to `None` with
`all_declared_none` and then uses `members_complete`, which inducts on the
declarations and the decoded list together. At each declaration,
`one_complete` rewrites `occurrence` to the occurrence the agreement
demands, by `sole_occurrence` or `none_occurrence`, and `cons_complete`
puts the head and tail results together.

```ken
theorem object_complete
      (specs : List MemberSpec)
      (ms : List Member)
      (ds : List Decoded)
      (a : all_declared specs ms)
      (g : agree ms specs ds)
    : Equal Decoding (decode_object specs ms) (Ok BodyRefusal (List Decoded) ds) =
  J
    (λf _. Equal Decoding (decode_object_at specs ms f) (Ok BodyRefusal (List Decoded) ds))
    (members_complete ms specs ds g)
    (sym (Option Name) (undeclared specs ms) (None Name) (all_declared_none specs ms a))

theorem all_declared_none
      (specs : List MemberSpec) (ms : List Member)
    : all_declared specs ms → Equal (Option Name) (undeclared specs ms) (None Name) =
  match ms {
    Nil ↦ λa. Proved;
    Cons m rest ↦
      λa.
        J
          (λb _.
            Equal
              (Option Name)
              (undeclared_step b (member_name m) (undeclared specs rest))
              (None Name))
          (all_declared_none specs rest a.2)
          (sym Bool (declared (member_name m) specs) True a.1)
  }

theorem members_complete
      (ms : List Member) (specs : List MemberSpec) (ds : List Decoded)
    : agree ms specs ds
      → Equal Decoding (decode_members specs ms) (Ok BodyRefusal (List Decoded) ds) =
  match specs {
    Nil ↦
      match ds {
        Nil ↦ λa. Proved;
        Cons d dt ↦ λa. absurd a
      };
    Cons s rest ↦
      match ds {
        Nil ↦ λa. absurd a;
        Cons d dt ↦
          match s {
            MkMemberSpec name presence shape ↦
              λa.
                cons_complete
                  (decode_one name presence shape (occurrence name ms))
                  (decode_members rest ms)
                  d
                  dt
                  (one_complete ms name presence shape d a.1)
                  (members_complete ms rest dt a.2)
          }
      }
  }

theorem cons_complete
      (h : Result BodyRefusal Decoded) (t : Decoding) (d : Decoded) (ds : List Decoded)
    : Equal (Result BodyRefusal Decoded) h (Ok BodyRefusal Decoded d)
      → Equal Decoding t (Ok BodyRefusal (List Decoded) ds)
      → Equal Decoding (decode_cons h t) (Ok BodyRefusal (List Decoded) (Cons Decoded d ds)) =
  λeh.
    λet.
      J
        (λx _.
          Equal Decoding (decode_cons x t) (Ok BodyRefusal (List Decoded) (Cons Decoded d ds)))
        (J
          (λy _.
            Equal
              Decoding
              (decode_cons (Ok BodyRefusal Decoded d) y)
              (Ok BodyRefusal (List Decoded) (Cons Decoded d ds)))
          Refl
          (sym Decoding t (Ok BodyRefusal (List Decoded) ds) et))
        (sym (Result BodyRefusal Decoded) h (Ok BodyRefusal Decoded d) eh)

theorem one_complete
      (ms : List Member)
      (name : Name)
      (presence : MemberPresence)
      (shape : MemberShape)
      (d : Decoded)
    : spec_agrees ms (MkMemberSpec name presence shape) d
      → Equal
        (Result BodyRefusal Decoded)
        (decode_one name presence shape (occurrence name ms))
        (Ok BodyRefusal Decoded d) =
  match d {
    Present v ↦
      λa.
        J
          (λo _.
            Equal
              (Result BodyRefusal Decoded)
              (decode_one name presence shape o)
              (Ok BodyRefusal Decoded (Present v)))
          (J
            (λb _.
              Equal
                (Result BodyRefusal Decoded)
                (shape_check name v b)
                (Ok BodyRefusal Decoded (Present v)))
            Refl
            (sym Bool (shape_ok shape v) True a.2))
          (sym Occurrence (occurrence name ms) (OneMember v) (sole_occurrence name v ms a.1));
    Absent ↦
      λa.
        J
          (λo _.
            Equal
              (Result BodyRefusal Decoded)
              (decode_one name presence shape o)
              (Ok BodyRefusal Decoded Absent))
          (J
            (λp _.
              Equal
                (Result BodyRefusal Decoded)
                (decode_one name p shape NoMember)
                (Ok BodyRefusal Decoded Absent))
            Proved
            (sym MemberPresence presence MemberOptional a.2))
          (sym Occurrence (occurrence name ms) NoMember (none_occurrence name ms a.1))
  }

theorem none_occurrence
      (name : Name) (ms : List Member)
    : named_none name ms → Equal Occurrence (occurrence name ms) NoMember =
  match ms {
    Nil ↦ λh. Proved;
    Cons m rest ↦
      λh.
        none_occ_step
          (name_eq (member_name m) name)
          (member_value m)
          (occurrence name rest)
          (named_none name rest)
          h
          (none_occurrence name rest)
  }

theorem none_occ_step
      (hit : Bool) (val : JsonText) (later : Occurrence) (n : Omega)
    : none_step hit n
      → (n → Equal Occurrence later NoMember)
      → Equal Occurrence (occurrence_step hit val later) NoMember =
  match hit {
    True ↦ λh. λf. absurd h;
    False ↦ λh. λf. f h
  }

theorem sole_occurrence
      (name : Name) (v : JsonText) (ms : List Member)
    : sole name v ms → Equal Occurrence (occurrence name ms) (OneMember v) =
  match ms {
    Nil ↦ λh. absurd h;
    Cons m rest ↦
      λh.
        sole_occ_step
          (name_eq (member_name m) name)
          (member_value m)
          v
          (occurrence name rest)
          (named_none name rest)
          (sole name v rest)
          h
          (none_occurrence name rest)
          (sole_occurrence name v rest)
  }

theorem sole_occ_step
      (hit : Bool) (val : JsonText) (v : JsonText) (later : Occurrence) (n : Omega) (s : Omega)
    : sole_step hit (Equal JsonText val v) n s
      → (n → Equal Occurrence later NoMember)
      → (s → Equal Occurrence later (OneMember v))
      → Equal Occurrence (occurrence_step hit val later) (OneMember v) =
  match hit {
    True ↦
      match later {
        NoMember ↦
          λh. λnf. λsf. J (λx _. Equal Occurrence (OneMember val) (OneMember x)) Refl h.1;
        OneMember w ↦ λh. λnf. λsf. absurd (nf h.2);
        ManyMembers ↦ λh. λnf. λsf. absurd (nf h.2)
      };
    False ↦ λh. λnf. λsf. sf h
  }
```

### Witnesses

These closed rows are checked by the kernel when the package loads. Each
uses the declarations `a`, required with `ShapeNatural`, and `b`, optional
with `ShapeAny`, in that order. The first nine are one body per outcome; the
rest separate outcomes that a wrong refusal order, a wrong whitespace set or
a comparison of key spellings would confuse.

```ken
const backslash : Octet = MkOctet False False True True True False True False

const brace_close : Octet = MkOctet True False True True True True True False

const brace_open : Octet = MkOctet True True False True True True True False

const colon : Octet = MkOctet False True False True True True False False

const comma : Octet = MkOctet False False True True False True False False

const cr : Octet = MkOctet True False True True False False False False

const digit_one : Octet = MkOctet True False False False True True False False

const digit_six : Octet = MkOctet False True True False True True False False

const digit_two : Octet = MkOctet False True False False True True False False

const digit_zero : Octet = MkOctet False False False False True True False False

const dot : Octet = MkOctet False True True True False True False False

const letter_a : Octet = MkOctet True False False False False True True False

const letter_b : Octet = MkOctet False True False False False True True False

const letter_e : Octet = MkOctet True False True False False True True False

const letter_k : Octet = MkOctet True True False True False True True False

const letter_l : Octet = MkOctet False False True True False True True False

const letter_n : Octet = MkOctet False True True True False True True False

const letter_u : Octet = MkOctet True False True False True True True False

const letter_x : Octet = MkOctet False False False True True True True False

const letter_y : Octet = MkOctet True False False True True True True False

const lf : Octet = MkOctet False True False True False False False False

const quote : Octet = MkOctet False True False False False True False False

const space_octet : Octet = MkOctet False False False False False True False False

const tab : Octet = MkOctet True False False True False False False False

const vertical_tab : Octet = MkOctet True True False True False False False False

const name_a : Name = Cons Octet letter_a (Nil Octet)

const name_b : Name = Cons Octet letter_b (Nil Octet)

const witness_specs : List MemberSpec =
  Cons
    MemberSpec
    (MkMemberSpec name_a MemberRequired ShapeNatural)
    (Cons MemberSpec (MkMemberSpec name_b MemberOptional ShapeAny) (Nil MemberSpec))

-- {"a":1}
theorem witness_accepts
    : Equal Decoding
        (decode_body
          witness_specs
          (Cons
            Octet
            brace_open
            (Cons
              Octet
              quote
              (Cons
                Octet
                letter_a
                (Cons
                  Octet
                  quote
                  (Cons
                    Octet
                    colon
                    (Cons Octet digit_one (Cons Octet brace_close (Nil Octet)))))))))
        (Ok
          BodyRefusal
          (List Decoded)
          (Cons
            Decoded
            (Present (TextNumber (Cons Octet digit_one (Nil Octet))))
            (Cons Decoded Absent (Nil Decoded)))) =
  Refl

-- {"b":1,"a":1}
theorem witness_accepts_optional
    : Equal Decoding
        (decode_body
          witness_specs
          (Cons
            Octet
            brace_open
            (Cons
              Octet
              quote
              (Cons
                Octet
                letter_b
                (Cons
                  Octet
                  quote
                  (Cons
                    Octet
                    colon
                    (Cons
                      Octet
                      digit_one
                      (Cons
                        Octet
                        comma
                        (Cons
                          Octet
                          quote
                          (Cons
                            Octet
                            letter_a
                            (Cons
                              Octet
                              quote
                              (Cons
                                Octet
                                colon
                                (Cons
                                  Octet
                                  digit_one
                                  (Cons Octet brace_close (Nil Octet)))))))))))))))
        (Ok
          BodyRefusal
          (List Decoded)
          (Cons
            Decoded
            (Present (TextNumber (Cons Octet digit_one (Nil Octet))))
            (Cons
              Decoded
              (Present (TextNumber (Cons Octet digit_one (Nil Octet))))
              (Nil Decoded)))) =
  Refl

-- {"b":1}
theorem witness_refuses_missing
    : Equal Decoding
        (decode_body
          witness_specs
          (Cons
            Octet
            brace_open
            (Cons
              Octet
              quote
              (Cons
                Octet
                letter_b
                (Cons
                  Octet
                  quote
                  (Cons
                    Octet
                    colon
                    (Cons Octet digit_one (Cons Octet brace_close (Nil Octet)))))))))
        (Err BodyRefusal (List Decoded) (MemberMissing name_a)) =
  Refl

-- {"a":1,"a":1}
theorem witness_refuses_duplicate
    : Equal Decoding
        (decode_body
          witness_specs
          (Cons
            Octet
            brace_open
            (Cons
              Octet
              quote
              (Cons
                Octet
                letter_a
                (Cons
                  Octet
                  quote
                  (Cons
                    Octet
                    colon
                    (Cons
                      Octet
                      digit_one
                      (Cons
                        Octet
                        comma
                        (Cons
                          Octet
                          quote
                          (Cons
                            Octet
                            letter_a
                            (Cons
                              Octet
                              quote
                              (Cons
                                Octet
                                colon
                                (Cons
                                  Octet
                                  digit_one
                                  (Cons Octet brace_close (Nil Octet)))))))))))))))
        (Err BodyRefusal (List Decoded) (MemberDuplicate name_a)) =
  Refl

-- {"a":1,"x":1}
theorem witness_refuses_undeclared
    : Equal Decoding
        (decode_body
          witness_specs
          (Cons
            Octet
            brace_open
            (Cons
              Octet
              quote
              (Cons
                Octet
                letter_a
                (Cons
                  Octet
                  quote
                  (Cons
                    Octet
                    colon
                    (Cons
                      Octet
                      digit_one
                      (Cons
                        Octet
                        comma
                        (Cons
                          Octet
                          quote
                          (Cons
                            Octet
                            letter_x
                            (Cons
                              Octet
                              quote
                              (Cons
                                Octet
                                colon
                                (Cons
                                  Octet
                                  digit_one
                                  (Cons Octet brace_close (Nil Octet)))))))))))))))
        (Err BodyRefusal (List Decoded) (MemberUndeclared (Cons Octet letter_x (Nil Octet)))) =
  Refl

-- {"a":-1}
theorem witness_refuses_wrong_shape
    : Equal Decoding
        (decode_body
          witness_specs
          (Cons
            Octet
            brace_open
            (Cons
              Octet
              quote
              (Cons
                Octet
                letter_a
                (Cons
                  Octet
                  quote
                  (Cons
                    Octet
                    colon
                    (Cons
                      Octet
                      minus
                      (Cons Octet digit_one (Cons Octet brace_close (Nil Octet))))))))))
        (Err BodyRefusal (List Decoded) (MemberWrongShape name_a)) =
  Refl

-- {"a":1}x
theorem witness_refuses_trailing
    : Equal Decoding
        (decode_body
          witness_specs
          (Cons
            Octet
            brace_open
            (Cons
              Octet
              quote
              (Cons
                Octet
                letter_a
                (Cons
                  Octet
                  quote
                  (Cons
                    Octet
                    colon
                    (Cons
                      Octet
                      digit_one
                      (Cons Octet brace_close (Cons Octet letter_x (Nil Octet))))))))))
        (Err BodyRefusal (List Decoded) BodyTrailing) =
  Proved

-- 1
theorem witness_refuses_not_object
    : Equal Decoding
        (decode_body witness_specs (Cons Octet digit_one (Nil Octet)))
        (Err BodyRefusal (List Decoded) BodyNotObject) =
  Proved

-- {"a":
theorem witness_refuses_malformed
    : Equal Decoding
        (decode_body
          witness_specs
          (Cons
            Octet
            brace_open
            (Cons
              Octet
              quote
              (Cons Octet letter_a (Cons Octet quote (Cons Octet colon (Nil Octet)))))))
        (Err BodyRefusal (List Decoded) (BodyMalformed TextIncomplete)) =
  Proved

-- {k:1}
theorem witness_unexpected_octet
    : Equal Decoding
        (decode_body
          witness_specs
          (Cons
            Octet
            brace_open
            (Cons
              Octet
              letter_k
              (Cons Octet colon (Cons Octet digit_one (Cons Octet brace_close (Nil Octet)))))))
        (Err BodyRefusal (List Decoded) (BodyMalformed (TextUnexpected letter_k))) =
  Refl

-- {"b":null,"a":0} followed by SPACE, TAB, LF and CR
theorem witness_declaration_order
    : Equal Decoding
        (decode_body
          witness_specs
          (Cons
            Octet
            brace_open
            (Cons
              Octet
              quote
              (Cons
                Octet
                letter_b
                (Cons
                  Octet
                  quote
                  (Cons
                    Octet
                    colon
                    (Cons
                      Octet
                      letter_n
                      (Cons
                        Octet
                        letter_u
                        (Cons
                          Octet
                          letter_l
                          (Cons
                            Octet
                            letter_l
                            (Cons
                              Octet
                              comma
                              (Cons
                                Octet
                                quote
                                (Cons
                                  Octet
                                  letter_a
                                  (Cons
                                    Octet
                                    quote
                                    (Cons
                                      Octet
                                      colon
                                      (Cons
                                        Octet
                                        digit_zero
                                        (Cons
                                          Octet
                                          brace_close
                                          (Cons
                                            Octet
                                            space_octet
                                            (Cons
                                              Octet
                                              tab
                                              (Cons
                                                Octet
                                                lf
                                                (Cons Octet cr (Nil Octet))))))))))))))))))))))
        (Ok
          BodyRefusal
          (List Decoded)
          (Cons
            Decoded
            (Present (TextNumber (Cons Octet digit_zero (Nil Octet))))
            (Cons Decoded (Present TextNull) (Nil Decoded)))) =
  Refl

-- {"a":1} followed by a vertical tab (0x0B)
theorem witness_vertical_tab_trails
    : Equal Decoding
        (decode_body
          witness_specs
          (Cons
            Octet
            brace_open
            (Cons
              Octet
              quote
              (Cons
                Octet
                letter_a
                (Cons
                  Octet
                  quote
                  (Cons
                    Octet
                    colon
                    (Cons
                      Octet
                      digit_one
                      (Cons Octet brace_close (Cons Octet vertical_tab (Nil Octet))))))))))
        (Err BodyRefusal (List Decoded) BodyTrailing) =
  Proved

-- 1 x
theorem witness_trailing_before_shape
    : Equal Decoding
        (decode_body
          witness_specs
          (Cons Octet digit_one (Cons Octet space_octet (Cons Octet letter_x (Nil Octet)))))
        (Err BodyRefusal (List Decoded) BodyTrailing) =
  Proved

-- {"a":1,"\u0061":-1}
theorem witness_decoded_names_compare
    : Equal Decoding
        (decode_body
          witness_specs
          (Cons
            Octet
            brace_open
            (Cons
              Octet
              quote
              (Cons
                Octet
                letter_a
                (Cons
                  Octet
                  quote
                  (Cons
                    Octet
                    colon
                    (Cons
                      Octet
                      digit_one
                      (Cons
                        Octet
                        comma
                        (Cons
                          Octet
                          quote
                          (Cons
                            Octet
                            backslash
                            (Cons
                              Octet
                              letter_u
                              (Cons
                                Octet
                                digit_zero
                                (Cons
                                  Octet
                                  digit_zero
                                  (Cons
                                    Octet
                                    digit_six
                                    (Cons
                                      Octet
                                      digit_one
                                      (Cons
                                        Octet
                                        quote
                                        (Cons
                                          Octet
                                          colon
                                          (Cons
                                            Octet
                                            minus
                                            (Cons
                                              Octet
                                              digit_one
                                              (Cons
                                                Octet
                                                brace_close
                                                (Nil Octet)))))))))))))))))))))
        (Err BodyRefusal (List Decoded) (MemberDuplicate name_a)) =
  Refl

-- {"y":0,"x":1,"y":2}
theorem witness_first_undeclared
    : Equal Decoding
        (decode_body
          witness_specs
          (Cons
            Octet
            brace_open
            (Cons
              Octet
              quote
              (Cons
                Octet
                letter_y
                (Cons
                  Octet
                  quote
                  (Cons
                    Octet
                    colon
                    (Cons
                      Octet
                      digit_zero
                      (Cons
                        Octet
                        comma
                        (Cons
                          Octet
                          quote
                          (Cons
                            Octet
                            letter_x
                            (Cons
                              Octet
                              quote
                              (Cons
                                Octet
                                colon
                                (Cons
                                  Octet
                                  digit_one
                                  (Cons
                                    Octet
                                    comma
                                    (Cons
                                      Octet
                                      quote
                                      (Cons
                                        Octet
                                        letter_y
                                        (Cons
                                          Octet
                                          quote
                                          (Cons
                                            Octet
                                            colon
                                            (Cons
                                              Octet
                                              digit_two
                                              (Cons
                                                Octet
                                                brace_close
                                                (Nil Octet)))))))))))))))))))))
        (Err BodyRefusal (List Decoded) (MemberUndeclared (Cons Octet letter_y (Nil Octet)))) =
  Refl

-- {"b":1,"b":2}
theorem witness_declaration_order_refusal
    : Equal Decoding
        (decode_body
          witness_specs
          (Cons
            Octet
            brace_open
            (Cons
              Octet
              quote
              (Cons
                Octet
                letter_b
                (Cons
                  Octet
                  quote
                  (Cons
                    Octet
                    colon
                    (Cons
                      Octet
                      digit_one
                      (Cons
                        Octet
                        comma
                        (Cons
                          Octet
                          quote
                          (Cons
                            Octet
                            letter_b
                            (Cons
                              Octet
                              quote
                              (Cons
                                Octet
                                colon
                                (Cons
                                  Octet
                                  digit_two
                                  (Cons Octet brace_close (Nil Octet)))))))))))))))
        (Err BodyRefusal (List Decoded) (MemberMissing name_a)) =
  Refl

-- {"a":-0}
theorem witness_natural_refuses_negative_zero
    : Equal Decoding
        (decode_body
          witness_specs
          (Cons
            Octet
            brace_open
            (Cons
              Octet
              quote
              (Cons
                Octet
                letter_a
                (Cons
                  Octet
                  quote
                  (Cons
                    Octet
                    colon
                    (Cons
                      Octet
                      minus
                      (Cons Octet digit_zero (Cons Octet brace_close (Nil Octet))))))))))
        (Err BodyRefusal (List Decoded) (MemberWrongShape name_a)) =
  Refl

-- {"a":1.0}
theorem witness_natural_refuses_fraction
    : Equal Decoding
        (decode_body
          witness_specs
          (Cons
            Octet
            brace_open
            (Cons
              Octet
              quote
              (Cons
                Octet
                letter_a
                (Cons
                  Octet
                  quote
                  (Cons
                    Octet
                    colon
                    (Cons
                      Octet
                      digit_one
                      (Cons
                        Octet
                        dot
                        (Cons Octet digit_zero (Cons Octet brace_close (Nil Octet)))))))))))
        (Err BodyRefusal (List Decoded) (MemberWrongShape name_a)) =
  Refl

-- {"a":1e0}
theorem witness_natural_refuses_exponent
    : Equal Decoding
        (decode_body
          witness_specs
          (Cons
            Octet
            brace_open
            (Cons
              Octet
              quote
              (Cons
                Octet
                letter_a
                (Cons
                  Octet
                  quote
                  (Cons
                    Octet
                    colon
                    (Cons
                      Octet
                      digit_one
                      (Cons
                        Octet
                        letter_e
                        (Cons Octet digit_zero (Cons Octet brace_close (Nil Octet)))))))))))
        (Err BodyRefusal (List Decoded) (MemberWrongShape name_a)) =
  Refl
```

### Encoding a body

`encode_body specs values` renders one object member per `Present v`, in
declaration order, named by its declaration; an `Absent` writes nothing.
Encoding is total, as `render` is. Its round trip needs two facts about the
input, both decidable: `distinct_names specs` says no two declarations share
a name, and `fits specs values` says the lists have the same length, each
`Present v` is well formed and passes its declaration's shape
(`value_fits`), and each `Absent` stands at an optional declaration.

`natural_digits n` is the canonical decimal spelling of `n`: no sign, no
leading zero, no fraction or exponent. `natural_value n` wraps it as a JSON
number. `natural_fits` says it passes `ShapeNatural` and is well formed, and
`natural_digits_value` says that reading the spelling's ASCII digits back
gives `n`.

```ken
pub fn encode_body (specs : List MemberSpec) (values : List Decoded) : List Octet =
  render (TextObject (encode_members specs values))

pub fn value_fits (shape : MemberShape) (v : JsonText) : Bool =
  bool_and (text_well_formed v) (shape_ok shape v)

pub fn fits (specs : List MemberSpec) (values : List Decoded) : Bool =
  match specs {
    Nil ↦
      match values {
        Nil ↦ True;
        Cons d dt ↦ False
      };
    Cons s rest ↦
      match values {
        Nil ↦ False;
        Cons d dt ↦ bool_and (decoded_fits s d) (fits rest dt)
      }
  }

pub fn distinct_names (specs : List MemberSpec) : Bool =
  match specs {
    Nil ↦ True;
    Cons s rest ↦ bool_and (bool_not (declared (spec_name s) rest)) (distinct_names rest)
  }

pub theorem encode_body_round_trip
      (specs : List MemberSpec)
      (values : List Decoded)
      (distinct : IsTrue (distinct_names specs))
      (fitting : IsTrue (fits specs values))
    : Equal Decoding
        (decode_body specs (encode_body specs values))
        (Ok BodyRefusal (List Decoded) values) =
  decode_body_complete
    specs
    (encode_body specs values)
    (encode_members specs values)
    (Nil Octet)
    values
    (encoded_reads (encode_members specs values) (encoded_well_formed specs values fitting))
    Proved
    (encoded_declared specs values)
    (encoded_agree (Nil Member) specs values Proved distinct fitting)

pub fn natural_digits (n : Nat) : List Octet = spelling (decimal_of n)

pub fn natural_value (n : Nat) : JsonText = TextNumber (natural_digits n)

pub fn digits_value (ds : List Octet) : Nat =
  match ds {
    Nil ↦ Zero;
    Cons o rest ↦ digits_from (octet_digit o) rest
  }

pub theorem natural_fits (n : Nat) : IsTrue (value_fits ShapeNatural (natural_value n)) =
  spelling_fits (decimal_of n)

pub theorem natural_digits_value (n : Nat) : Equal Nat (digits_value (natural_digits n)) n =
  trans
    Nat
    (digits_value (spelling (decimal_of n)))
    (decimal_value (decimal_of n))
    n
    (spelling_value (decimal_of n))
    (decimal_of_value n)
```

The encoder's private parts. `encode_member` writes one declaration's
member, if any. `decoded_fits` is one position of `fits`.

```ken
fn encode_members (specs : List MemberSpec) (values : List Decoded) : List Member =
  match specs {
    Nil ↦ Nil Member;
    Cons s rest ↦
      match values {
        Nil ↦ Nil Member;
        Cons d dt ↦ encode_member (spec_name s) d (encode_members rest dt)
      }
  }

fn encode_member (name : Name) (d : Decoded) (later : List Member) : List Member =
  match d {
    Present v ↦ Cons Member (mk_pair (List Octet) JsonText name v) later;
    Absent ↦ later
  }

fn optional_ok (presence : MemberPresence) : Bool =
  match presence {
    MemberRequired ↦ False;
    MemberOptional ↦ True
  }

fn decoded_fits (s : MemberSpec) (d : Decoded) : Bool =
  match s {
    MkMemberSpec name presence shape ↦
      match d {
        Present v ↦ value_fits shape v;
        Absent ↦ optional_ok presence
      }
  }
```

The decimal spelling. A positive `Numeral` keeps its low digits least
significant first and its leading digit apart, so the leading digit is never
zero. `decimal_of` counts up from `DecZero` with `inc`; `bump` adds one to
the low digits and says whether it carried into the leading digit, and
`raise` takes the carry, growing the number by one digit after a `9`.
`spelling` writes the leading digit and then the low digits most significant
first. `digits_from` reads ASCII digits most significant first,
independently of the encoder's digit table, and `decimal_value` is the value
a `Numeral` denotes.

```ken
data NumDigit = D0 | D1 | D2 | D3 | D4 | D5 | D6 | D7 | D8 | D9

data NumLead = L1 | L2 | L3 | L4 | L5 | L6 | L7 | L8 | L9

data Numeral = DecZero | DecPos (List NumDigit) NumLead

data Bump = NoCarry (List NumDigit) | Carry (List NumDigit)

fn digit_octet (d : NumDigit) : Octet =
  match d {
    D0 ↦ MkOctet False False False False True True False False;
    D1 ↦ MkOctet True False False False True True False False;
    D2 ↦ MkOctet False True False False True True False False;
    D3 ↦ MkOctet True True False False True True False False;
    D4 ↦ MkOctet False False True False True True False False;
    D5 ↦ MkOctet True False True False True True False False;
    D6 ↦ MkOctet False True True False True True False False;
    D7 ↦ MkOctet True True True False True True False False;
    D8 ↦ MkOctet False False False True True True False False;
    D9 ↦ MkOctet True False False True True True False False
  }

fn lead_digit (l : NumLead) : NumDigit =
  match l {
    L1 ↦ D1;
    L2 ↦ D2;
    L3 ↦ D3;
    L4 ↦ D4;
    L5 ↦ D5;
    L6 ↦ D6;
    L7 ↦ D7;
    L8 ↦ D8;
    L9 ↦ D9
  }

fn lead_octet (l : NumLead) : Octet = digit_octet (lead_digit l)

fn shift (b : Bump) : Bump =
  match b {
    NoCarry r ↦ NoCarry (Cons NumDigit D0 r);
    Carry r ↦ Carry (Cons NumDigit D0 r)
  }

fn bump (lows : List NumDigit) : Bump =
  match lows {
    Nil ↦ Carry (Nil NumDigit);
    Cons d rest ↦
      match d {
        D0 ↦ NoCarry (Cons NumDigit D1 rest);
        D1 ↦ NoCarry (Cons NumDigit D2 rest);
        D2 ↦ NoCarry (Cons NumDigit D3 rest);
        D3 ↦ NoCarry (Cons NumDigit D4 rest);
        D4 ↦ NoCarry (Cons NumDigit D5 rest);
        D5 ↦ NoCarry (Cons NumDigit D6 rest);
        D6 ↦ NoCarry (Cons NumDigit D7 rest);
        D7 ↦ NoCarry (Cons NumDigit D8 rest);
        D8 ↦ NoCarry (Cons NumDigit D9 rest);
        D9 ↦ shift (bump rest)
      }
  }

fn raise (r : List NumDigit) (lead : NumLead) : Numeral =
  match lead {
    L1 ↦ DecPos r L2;
    L2 ↦ DecPos r L3;
    L3 ↦ DecPos r L4;
    L4 ↦ DecPos r L5;
    L5 ↦ DecPos r L6;
    L6 ↦ DecPos r L7;
    L7 ↦ DecPos r L8;
    L8 ↦ DecPos r L9;
    L9 ↦ DecPos (list_append NumDigit r (Cons NumDigit D0 (Nil NumDigit))) L1
  }

fn settle (b : Bump) (lead : NumLead) : Numeral =
  match b {
    NoCarry r ↦ DecPos r lead;
    Carry r ↦ raise r lead
  }

fn inc (x : Numeral) : Numeral =
  match x {
    DecZero ↦ DecPos (Nil NumDigit) L1;
    DecPos lows lead ↦ settle (bump lows) lead
  }

fn decimal_of (n : Nat) : Numeral =
  match n {
    Zero ↦ DecZero;
    Suc m ↦ inc (decimal_of m)
  }

fn digits_onto (lows : List NumDigit) (acc : List Octet) : List Octet =
  match lows {
    Nil ↦ acc;
    Cons d rest ↦ digits_onto rest (Cons Octet (digit_octet d) acc)
  }

fn spelling (x : Numeral) : List Octet =
  match x {
    DecZero ↦ Cons Octet (digit_octet D0) (Nil Octet);
    DecPos lows lead ↦ Cons Octet (lead_octet lead) (digits_onto lows (Nil Octet))
  }

const nat_one : Nat = Suc Zero

const nat_two : Nat = Suc nat_one

const nat_four : Nat = Suc (Suc nat_two)

const nat_eight : Nat = Suc (Suc (Suc (Suc nat_four)))

const nat_ten : Nat = Suc (Suc nat_eight)

fn bit_weight (b : Bool) (w : Nat) : Nat =
  match b {
    True ↦ w;
    False ↦ Zero
  }

fn octet_digit (o : Octet) : Nat =
  match o {
    MkOctet b0 b1 b2 b3 b4 b5 b6 b7 ↦
      add
        (bit_weight b0 nat_one)
        (add (bit_weight b1 nat_two) (add (bit_weight b2 nat_four) (bit_weight b3 nat_eight)))
  }

fn digits_from (acc : Nat) (ds : List Octet) : Nat =
  match ds {
    Nil ↦ acc;
    Cons o rest ↦ digits_from (add (mul nat_ten acc) (octet_digit o)) rest
  }

fn digit_nat (d : NumDigit) : Nat = octet_digit (digit_octet d)

fn lead_nat (l : NumLead) : Nat = octet_digit (lead_octet l)

fn value_from (lows : List NumDigit) (top : Nat) : Nat =
  match lows {
    Nil ↦ top;
    Cons d rest ↦ add (mul nat_ten (value_from rest top)) (digit_nat d)
  }

fn decimal_value (x : Numeral) : Nat =
  match x {
    DecZero ↦ Zero;
    DecPos lows lead ↦ value_from lows (lead_nat lead)
  }

fn carry_value (b : Bump) (top : Nat) : Nat =
  match b {
    NoCarry r ↦ value_from r top;
    Carry r ↦ value_from r (Suc top)
  }

fn natural_ok (ds : List Octet) : Bool = value_fits ShapeNatural (TextNumber ds)
```

### Proof steps: encoding

`encoded_agree` walks the declarations with the members already written,
`pre`, in hand; `clear pre specs` says none of them is named by a
declaration still to come. Its steps are `sole_after` and `none_after`,
which step over `pre`, `sole_head`, and `encoded_none`, which shows that the
members written after a declaration do not use its name. That last step
needs `name_eq` to be symmetric, which `names_eq_sound` gives through
Varint's `octet_eq_sound`.

```ken
theorem encoded_reads
      (ms : List Member) (wf : IsTrue (text_well_formed (TextObject ms)))
    : Equal
        (Result TextError (Pair JsonText (List Octet)))
        (read (render (TextObject ms)))
        (Ok
          TextError
          (Pair JsonText (List Octet))
          (mk_pair JsonText (List Octet) (TextObject ms) (Nil Octet))) =
  trans
    (Result TextError (Pair JsonText (List Octet)))
    (read (render (TextObject ms)))
    (read (list_append Octet (render (TextObject ms)) (Nil Octet)))
    (Ok
      TextError
      (Pair JsonText (List Octet))
      (mk_pair JsonText (List Octet) (TextObject ms) (Nil Octet)))
    (cong
      (List Octet)
      (Result TextError (Pair JsonText (List Octet)))
      (render (TextObject ms))
      (list_append Octet (render (TextObject ms)) (Nil Octet))
      read
      (sym
        (List Octet)
        (list_append Octet (render (TextObject ms)) (Nil Octet))
        (render (TextObject ms))
        ((proof right_unit for list_append) Octet (render (TextObject ms)))))
    (read_render (TextObject ms) (Nil Octet) wf Proved)

theorem encoded_well_formed
      (specs : List MemberSpec) (values : List Decoded)
    : IsTrue (fits specs values)
      → IsTrue (text_well_formed (TextObject (encode_members specs values))) =
  match specs {
    Nil ↦ λf. Proved;
    Cons s rest ↦
      match values {
        Nil ↦ λf. Proved;
        Cons d dt ↦
          match s {
            MkMemberSpec name presence shape ↦
              match d {
                Present v ↦
                  λf.
                    and_cases
                      (value_fits shape v)
                      (fits rest dt)
                      (IsTrue
                        (text_well_formed
                          (TextObject
                            (Cons
                              Member
                              (mk_pair (List Octet) JsonText name v)
                              (encode_members rest dt)))))
                      f
                      (λhv.
                        λht.
                          and_cases
                            (text_well_formed v)
                            (shape_ok shape v)
                            (IsTrue
                              (text_well_formed
                                (TextObject
                                  (Cons
                                    Member
                                    (mk_pair (List Octet) JsonText name v)
                                    (encode_members rest dt)))))
                            hv
                            (λhw.
                              λhs.
                                and_true
                                  (text_well_formed v)
                                  (text_well_formed (TextObject (encode_members rest dt)))
                                  hw
                                  (encoded_well_formed rest dt ht)));
                Absent ↦
                  λf.
                    encoded_well_formed
                      rest
                      dt
                      (and_cases
                        (optional_ok presence)
                        (fits rest dt)
                        (IsTrue (fits rest dt))
                        f
                        (λho. λht. ht))
              }
          }
      }
  }

theorem encoded_declared
      (specs : List MemberSpec) (values : List Decoded)
    : all_declared specs (encode_members specs values) =
  match specs {
    Nil ↦ Proved;
    Cons s rest ↦
      match values {
        Nil ↦ Proved;
        Cons d dt ↦
          match d {
            Present v ↦
              let
                n = spec_name s;
                here = or_left (name_eq n n) (declared n rest) (octets_eq_self n)
              in
                (here,
                  declared_later s rest (encode_members rest dt) (encoded_declared rest dt));
            Absent ↦ declared_later s rest (encode_members rest dt) (encoded_declared rest dt)
          }
      }
  }

theorem declared_later
      (s : MemberSpec) (rest : List MemberSpec) (ms : List Member)
    : all_declared rest ms → all_declared (Cons MemberSpec s rest) ms =
  match ms {
    Nil ↦ λa. Proved;
    Cons m tail ↦
      λa.
        (or_right (name_eq (member_name m) (spec_name s)) (declared (member_name m) rest) a.1,
          declared_later s rest tail a.2)
  }

fn clear (pre : List Member) (specs : List MemberSpec) : Omega =
  match pre {
    Nil ↦ Top;
    Cons p tail ↦ (x : Equal Bool (declared (member_name p) specs) False) × clear tail specs
  }

fn clear_of (name : Name) (pre : List Member) : Omega =
  match pre {
    Nil ↦ Top;
    Cons p tail ↦ (x : Equal Bool (name_eq (member_name p) name) False) × clear_of name tail
  }

theorem encoded_agree
      (pre : List Member) (specs : List MemberSpec) (values : List Decoded)
    : clear pre specs
      → IsTrue (distinct_names specs)
      → IsTrue (fits specs values)
      → agree (list_append Member pre (encode_members specs values)) specs values =
  match specs {
    Nil ↦
      match values {
        Nil ↦ λc. λdn. λf. Proved;
        Cons d dt ↦ λc. λdn. λf. absurd f
      };
    Cons s rest ↦
      match values {
        Nil ↦ λc. λdn. λf. absurd f;
        Cons d dt ↦
          match s {
            MkMemberSpec name presence shape ↦
              match d {
                Present v ↦
                  λc.
                    λdn.
                      λf.
                        let
                          m = mk_pair (List Octet) JsonText name v;
                          later = encode_members rest dt;
                          fresh = distinct_fresh name rest dn;
                          head_fits =
                            and_cases
                              (value_fits shape v)
                              (fits rest dt)
                              (IsTrue (value_fits shape v))
                              f
                              (λhv. λht. hv);
                          rest_fits =
                            and_cases
                              (value_fits shape v)
                              (fits rest dt)
                              (IsTrue (fits rest dt))
                              f
                              (λhv. λht. ht);
                          spec = MkMemberSpec name presence shape;
                          one = Cons Member m (Nil Member);
                          sole_here =
                            sole_after
                              name
                              v
                              pre
                              (Cons Member m later)
                              (clear_head pre spec rest c)
                              (sole_head name v later (encoded_none name rest dt fresh));
                          shape_here =
                            and_cases
                              (text_well_formed v)
                              (shape_ok shape v)
                              (IsTrue (shape_ok shape v))
                              head_fits
                              (λhw. λhs. hs);
                          rest_agree =
                            encoded_agree
                              (list_append Member pre one)
                              rest
                              dt
                              (clear_snoc pre m spec rest c fresh)
                              (distinct_later name presence shape rest dn)
                              rest_fits;
                          regroup = (proof assoc for list_append) Member pre one later
                        in
                          ((sole_here, shape_here),
                            J (λx _.agree x rest dt) rest_agree regroup);
                Absent ↦
                  λc.
                    λdn.
                      λf.
                        let
                          spec = MkMemberSpec name presence shape;
                          fresh = distinct_fresh name rest dn;
                          none_here =
                            none_after
                              name
                              pre
                              (encode_members rest dt)
                              (clear_head pre spec rest c)
                              (encoded_none name rest dt fresh);
                          head_ok =
                            and_cases
                              (optional_ok presence)
                              (fits rest dt)
                              (IsTrue (optional_ok presence))
                              f
                              (λho. λht. ho);
                          rest_fits =
                            and_cases
                              (optional_ok presence)
                              (fits rest dt)
                              (IsTrue (fits rest dt))
                              f
                              (λho. λht. ht);
                          rest_agree =
                            encoded_agree
                              pre
                              rest
                              dt
                              (clear_tail pre spec rest c)
                              (distinct_later name presence shape rest dn)
                              rest_fits
                        in
                          ((none_here, optional_is presence head_ok), rest_agree)
              }
          }
      }
  }

theorem distinct_fresh
      (name : Name) (rest : List MemberSpec)
    : IsTrue (bool_and (bool_not (declared name rest)) (distinct_names rest))
      → Equal Bool (declared name rest) False =
  λdn.
    bool_false_of_not_true
      (declared name rest)
      (λt. absurd (J (λb _. IsTrue (bool_and (bool_not b) (distinct_names rest))) dn t))

theorem distinct_later
      (name : Name) (presence : MemberPresence) (shape : MemberShape) (rest : List MemberSpec)
    : IsTrue (distinct_names (Cons MemberSpec (MkMemberSpec name presence shape) rest))
      → IsTrue (distinct_names rest) =
  λdn.
    and_cases
      (bool_not (declared name rest))
      (distinct_names rest)
      (IsTrue (distinct_names rest))
      dn
      (λhn. λhd. hd)

theorem optional_is
      (presence : MemberPresence)
    : IsTrue (optional_ok presence) → Equal MemberPresence presence MemberOptional =
  match presence {
    MemberRequired ↦ λh. absurd h;
    MemberOptional ↦ λh. Proved
  }

theorem or_false_left
      (a : Bool) (b : Bool) (h : Equal Bool (bool_or a b) False)
    : Equal Bool a False =
  bool_false_of_not_true
    a
    (λt.
      absurd
        (trans Bool True (bool_or a b) False (sym Bool (bool_or a b) True (or_left a b t)) h))

theorem or_false_right
      (a : Bool) (b : Bool) (h : Equal Bool (bool_or a b) False)
    : Equal Bool b False =
  bool_false_of_not_true
    b
    (λt.
      absurd
        (trans Bool True (bool_or a b) False (sym Bool (bool_or a b) True (or_right a b t)) h))

theorem clear_head
      (pre : List Member) (s : MemberSpec) (rest : List MemberSpec)
    : clear pre (Cons MemberSpec s rest) → clear_of (spec_name s) pre =
  match pre {
    Nil ↦ λc. Proved;
    Cons p tail ↦
      λc.
        let
          n = member_name p;
          miss = or_false_left (name_eq n (spec_name s)) (declared n rest) c.1
        in
          (miss, clear_head tail s rest c.2)
  }

theorem clear_tail
      (pre : List Member) (s : MemberSpec) (rest : List MemberSpec)
    : clear pre (Cons MemberSpec s rest) → clear pre rest =
  match pre {
    Nil ↦ λc. Proved;
    Cons p tail ↦
      λc.
        let
          n = member_name p;
          miss = or_false_right (name_eq n (spec_name s)) (declared n rest) c.1
        in
          (miss, clear_tail tail s rest c.2)
  }

theorem clear_snoc
      (pre : List Member) (m : Member) (s : MemberSpec) (rest : List MemberSpec)
    : clear pre (Cons MemberSpec s rest)
      → Equal Bool (declared (member_name m) rest) False
      → clear (list_append Member pre (Cons Member m (Nil Member))) rest =
  match pre {
    Nil ↦ λc. λh. (h, Proved);
    Cons p tail ↦
      λc.
        λh.
          (or_false_right (name_eq (member_name p) (spec_name s)) (declared
            (member_name p)
            rest) c.1,
            clear_snoc tail m s rest c.2 h)
  }

theorem sole_after
      (name : Name) (v : JsonText) (pre : List Member) (ms : List Member)
    : clear_of name pre → sole name v ms → sole name v (list_append Member pre ms) =
  match pre {
    Nil ↦ λc. λh. h;
    Cons p tail ↦
      λc.
        λh.
          J
            (λb _.
              sole_step
                b
                (Equal JsonText (member_value p) v)
                (named_none name (list_append Member tail ms))
                (sole name v (list_append Member tail ms)))
            (sole_after name v tail ms c.2 h)
            (sym Bool (name_eq (member_name p) name) False c.1)
  }

theorem none_after
      (name : Name) (pre : List Member) (ms : List Member)
    : clear_of name pre → named_none name ms → named_none name (list_append Member pre ms) =
  match pre {
    Nil ↦ λc. λh. h;
    Cons p tail ↦
      λc.
        λh.
          J
            (λb _. none_step b (named_none name (list_append Member tail ms)))
            (none_after name tail ms c.2 h)
            (sym Bool (name_eq (member_name p) name) False c.1)
  }

theorem sole_head
      (name : Name) (v : JsonText) (later : List Member)
    : named_none name later
      → sole name v (Cons Member (mk_pair (List Octet) JsonText name v) later) =
  λn.
    J
      (λb _. sole_step b (Equal JsonText v v) (named_none name later) (sole name v later))
      (Refl, n)
      (sym Bool (name_eq name name) True (octets_eq_self name))

theorem encoded_none
      (name : Name) (specs : List MemberSpec) (values : List Decoded)
    : Equal Bool (declared name specs) False → named_none name (encode_members specs values) =
  match specs {
    Nil ↦ λh. Proved;
    Cons s rest ↦
      match values {
        Nil ↦ λh. Proved;
        Cons d dt ↦
          match d {
            Present v ↦
              λh.
                J
                  (λb _. none_step b (named_none name (encode_members rest dt)))
                  (encoded_none
                    name
                    rest
                    dt
                    (or_false_right (name_eq name (spec_name s)) (declared name rest) h))
                  (sym
                    Bool
                    (name_eq (spec_name s) name)
                    False
                    (names_ne_flip
                      name
                      (spec_name s)
                      (or_false_left (name_eq name (spec_name s)) (declared name rest) h)));
            Absent ↦
              λh.
                encoded_none
                  name
                  rest
                  dt
                  (or_false_right (name_eq name (spec_name s)) (declared name rest) h)
          }
      }
  }

theorem names_eq_sound
      (xs : Name)
    : (ys : Name) → IsTrue (name_eq xs ys) → Equal (List Octet) xs ys =
  match xs {
    Nil ↦
      λys.
        match ys {
          Nil ↦ λh. Proved;
          Cons y yt ↦ λh. absurd h
        };
    Cons x xt ↦
      λys.
        match ys {
          Nil ↦ λh. absurd h;
          Cons y yt ↦
            λh.
              match octet_eq x y eqn : same {
                True ↦
                  J
                    (λy2 _. Equal (List Octet) (Cons Octet x xt) (Cons Octet y2 yt))
                    (J
                      (λt _. Equal (List Octet) (Cons Octet x xt) (Cons Octet x t))
                      Refl
                      (names_eq_sound
                        xt
                        yt
                        (J
                          (λb _.
                            Equal
                              Bool
                              (match b {
                                True ↦ list_eq Octet octet_eq xt yt;
                                False ↦ False
                              })
                              True)
                          h
                          same)))
                    (octet_eq_sound x y same);
                False ↦
                  absurd
                    (J
                      (λb _.
                        Equal
                          Bool
                          (match b {
                            True ↦ list_eq Octet octet_eq xt yt;
                            False ↦ False
                          })
                          True)
                      h
                      same)
              }
        }
  }

theorem names_eq_flip (a : Name) (b : Name) (h : IsTrue (name_eq a b)) : IsTrue (name_eq b a) =
  J (λy _. IsTrue (name_eq y a)) (octets_eq_self a) (names_eq_sound a b h)

theorem names_ne_flip
      (a : Name) (b : Name) (h : Equal Bool (name_eq a b) False)
    : Equal Bool (name_eq b a) False =
  bool_false_of_not_true
    (name_eq b a)
    (λt.
      absurd
        (trans
          Bool
          True
          (name_eq a b)
          False
          (sym Bool (name_eq a b) True (names_eq_flip b a t))
          h))
```

### Proof steps: the decimal spelling

`spelling_fits` reduces any leading digit to `1` with `lead_fits` and then
drops one low digit at a time with `digit_fits`; each is a closed row per
digit. `spelling_value` reads the low digits back with `read_onto`, and
`decimal_of_value` counts: `inc_value` adds one through `bump_value`, whose
carry case is `shift_value`, and `raise_value`, whose carry past `9` is
`append_value`.

```ken
theorem lead_fits
      (l : NumLead) (xs : List Octet)
    : Equal Bool
        (natural_ok (Cons Octet (lead_octet l) xs))
        (natural_ok (Cons Octet (digit_octet D1) xs)) =
  match l {
    L1 ↦ Refl;
    L2 ↦ Refl;
    L3 ↦ Refl;
    L4 ↦ Refl;
    L5 ↦ Refl;
    L6 ↦ Refl;
    L7 ↦ Refl;
    L8 ↦ Refl;
    L9 ↦ Refl
  }

theorem digit_fits
      (d : NumDigit) (xs : List Octet)
    : Equal Bool
        (natural_ok (Cons Octet (digit_octet D1) (Cons Octet (digit_octet d) xs)))
        (natural_ok (Cons Octet (digit_octet D1) xs)) =
  match d {
    D0 ↦ Refl;
    D1 ↦ Refl;
    D2 ↦ Refl;
    D3 ↦ Refl;
    D4 ↦ Refl;
    D5 ↦ Refl;
    D6 ↦ Refl;
    D7 ↦ Refl;
    D8 ↦ Refl;
    D9 ↦ Refl
  }

theorem onto_fits
      (lows : List NumDigit)
    : (acc : List Octet)
      → IsTrue (natural_ok (Cons Octet (digit_octet D1) acc))
      → IsTrue (natural_ok (Cons Octet (digit_octet D1) (digits_onto lows acc))) =
  match lows {
    Nil ↦ λacc. λh. h;
    Cons d rest ↦
      λacc.
        λh.
          onto_fits
            rest
            (Cons Octet (digit_octet d) acc)
            (trans
              Bool
              (natural_ok (Cons Octet (digit_octet D1) (Cons Octet (digit_octet d) acc)))
              (natural_ok (Cons Octet (digit_octet D1) acc))
              True
              (digit_fits d acc)
              h)
  }

theorem spelling_fits (x : Numeral) : IsTrue (natural_ok (spelling x)) =
  match x {
    DecZero ↦ Proved;
    DecPos lows lead ↦
      trans
        Bool
        (natural_ok (Cons Octet (lead_octet lead) (digits_onto lows (Nil Octet))))
        (natural_ok (Cons Octet (digit_octet D1) (digits_onto lows (Nil Octet))))
        True
        (lead_fits lead (digits_onto lows (Nil Octet)))
        (onto_fits lows (Nil Octet) Proved)
  }

theorem read_onto
      (lows : List NumDigit)
    : (top : Nat)
      → (acc : List Octet)
      → Equal Nat
        (digits_from top (digits_onto lows acc))
        (digits_from (value_from lows top) acc) =
  match lows {
    Nil ↦ λtop. λacc. Refl;
    Cons d rest ↦ λtop. λacc. read_onto rest top (Cons Octet (digit_octet d) acc)
  }

theorem spelling_value (x : Numeral) : Equal Nat (digits_value (spelling x)) (decimal_value x) =
  match x {
    DecZero ↦ Proved;
    DecPos lows lead ↦ read_onto lows (lead_nat lead) (Nil Octet)
  }

theorem shift_value
      (b : Bump) (top : Nat)
    : Equal Nat (carry_value (shift b) top) (mul nat_ten (carry_value b top)) =
  match b {
    NoCarry r ↦ Refl;
    Carry r ↦ Refl
  }

theorem bump_value
      (lows : List NumDigit)
    : (top : Nat) → Equal Nat (carry_value (bump lows) top) (Suc (value_from lows top)) =
  match lows {
    Nil ↦ λtop. Refl;
    Cons d rest ↦
      match d {
        D0 ↦ λtop. Refl;
        D1 ↦ λtop. Refl;
        D2 ↦ λtop. Refl;
        D3 ↦ λtop. Refl;
        D4 ↦ λtop. Refl;
        D5 ↦ λtop. Refl;
        D6 ↦ λtop. Refl;
        D7 ↦ λtop. Refl;
        D8 ↦ λtop. Refl;
        D9 ↦
          λtop.
            trans
              Nat
              (carry_value (shift (bump rest)) top)
              (mul nat_ten (carry_value (bump rest) top))
              (mul nat_ten (Suc (value_from rest top)))
              (shift_value (bump rest) top)
              (cong
                Nat
                Nat
                (carry_value (bump rest) top)
                (Suc (value_from rest top))
                (λw. mul nat_ten w)
                (bump_value rest top))
      }
  }

theorem append_value
      (r : List NumDigit) (d : NumDigit)
    : (top : Nat)
      → Equal Nat
        (value_from (list_append NumDigit r (Cons NumDigit d (Nil NumDigit))) top)
        (value_from r (add (mul nat_ten top) (digit_nat d))) =
  match r {
    Nil ↦ λtop. Refl;
    Cons e rest ↦
      λtop.
        cong
          Nat
          Nat
          (value_from (list_append NumDigit rest (Cons NumDigit d (Nil NumDigit))) top)
          (value_from rest (add (mul nat_ten top) (digit_nat d)))
          (λw. add (mul nat_ten w) (digit_nat e))
          (append_value rest d top)
  }

theorem raise_value
      (r : List NumDigit) (lead : NumLead)
    : Equal Nat (decimal_value (raise r lead)) (value_from r (Suc (lead_nat lead))) =
  match lead {
    L1 ↦ Refl;
    L2 ↦ Refl;
    L3 ↦ Refl;
    L4 ↦ Refl;
    L5 ↦ Refl;
    L6 ↦ Refl;
    L7 ↦ Refl;
    L8 ↦ Refl;
    L9 ↦ append_value r D0 (lead_nat L1)
  }

theorem settle_value
      (b : Bump) (lead : NumLead)
    : Equal Nat (decimal_value (settle b lead)) (carry_value b (lead_nat lead)) =
  match b {
    NoCarry r ↦ Refl;
    Carry r ↦ raise_value r lead
  }

theorem inc_value (x : Numeral) : Equal Nat (decimal_value (inc x)) (Suc (decimal_value x)) =
  match x {
    DecZero ↦ Proved;
    DecPos lows lead ↦
      trans
        Nat
        (decimal_value (settle (bump lows) lead))
        (carry_value (bump lows) (lead_nat lead))
        (Suc (value_from lows (lead_nat lead)))
        (settle_value (bump lows) lead)
        (bump_value lows (lead_nat lead))
  }

theorem decimal_of_value (n : Nat) : Equal Nat (decimal_value (decimal_of n)) n =
  match n {
    Zero ↦ Proved;
    Suc m ↦
      trans
        Nat
        (decimal_value (inc (decimal_of m)))
        (Suc (decimal_value (decimal_of m)))
        (Suc m)
        (inc_value (decimal_of m))
        (cong Nat Nat (decimal_value (decimal_of m)) m (λw. Suc w) (decimal_of_value m))
  }
```

### Encoding witnesses

Closed rows, checked when the package loads. The spellings are compared
against literal octets, not against the encoder's digit table. The last
row renders `{"a":12}` for the witness declarations, byte for byte.
Three-digit rows are left to the package tests: converting a unary hundred
here would deepen the load of every module that imports this one.

```ken
const digit_nine : Octet = MkOctet True False False True True True False False

theorem natural_witness_zero
    : Equal (List Octet) (natural_digits Zero) (Cons Octet digit_zero (Nil Octet)) =
  Refl

theorem natural_witness_nine
    : Equal (List Octet) (natural_digits (Suc nat_eight)) (Cons Octet digit_nine (Nil Octet)) =
  Refl

theorem natural_witness_ten
    : Equal
        (List Octet)
        (natural_digits nat_ten)
        (Cons Octet digit_one (Cons Octet digit_zero (Nil Octet))) =
  Refl

theorem natural_witness_twelve
    : Equal
        (List Octet)
        (natural_digits (Suc (Suc nat_ten)))
        (Cons Octet digit_one (Cons Octet digit_two (Nil Octet))) =
  Refl

-- {"a":12}
theorem encode_witness
    : Equal
        (List Octet)
        (encode_body
          witness_specs
          (Cons
            Decoded
            (Present (natural_value (Suc (Suc nat_ten))))
            (Cons Decoded Absent (Nil Decoded))))
        (Cons
          Octet
          brace_open
          (Cons
            Octet
            quote
            (Cons
              Octet
              letter_a
              (Cons
                Octet
                quote
                (Cons
                  Octet
                  colon
                  (Cons
                    Octet
                    digit_one
                    (Cons Octet digit_two (Cons Octet brace_close (Nil Octet))))))))) =
  Refl
```

## Using it

An endpoint declares its members once and matches on the result. The
declaration order fixes the result order, so the success arm can take the
list apart positionally. Every refusal carries what went wrong, and the
application chooses the status; this example maps them all to one answer.

```ken example
import Data.Serialization.JsonText (JsonText)

import Data.Serialization.JsonMembers
  (MemberSpec,
    MkMemberSpec,
    MemberRequired,
    MemberOptional,
    ShapeNatural,
    ShapeAny,
    Decoded,
    Present,
    Absent,
    decode_body)

import Protocol.Encoding.Varint (Octet)

data Answer = Accepted JsonText JsonText | Defaulted JsonText | Refused

fn decide (count : List Octet) (note : List Octet) (body : List Octet) : Answer =
  match decode_body
    (Cons
      MemberSpec
      (MkMemberSpec count MemberRequired ShapeNatural)
      (Cons MemberSpec (MkMemberSpec note MemberOptional ShapeAny) (Nil MemberSpec)))
    body {
    Ok ds ↦
      match ds {
        Cons first more ↦
          match first {
            Present n ↦
              match more {
                Cons second _ ↦
                  match second {
                    Present v ↦ Accepted n v;
                    Absent ↦ Defaulted n
                  };
                Nil ↦ Refused
              };
            Absent ↦ Refused
          };
        Nil ↦ Refused
      };
    Err _ ↦ Refused
  }
```

The `Nil` and inner `Absent` arms cannot be reached for these
declarations; `decode_body_sound` says why. A proof about an endpoint uses
`decode_body_complete` to show that a particular body decodes to a
particular list, from the body's `read` result, `json_blank` of its
remainder, `all_declared` and `agree`.

A response uses the same declarations and the same `Decoded` values. The
encoder writes each present member in declaration order and leaves out an
absent one, so this body is `{"version":3}` when there is no value.
`natural_value` spells a `Nat` the way `ShapeNatural` accepts it.

```ken example
import Data.Serialization.JsonText (JsonText)

import Data.Serialization.JsonMembers
  (MemberSpec,
    MkMemberSpec,
    MemberOptional,
    ShapeNatural,
    ShapeAny,
    Decoded,
    Present,
    Absent,
    encode_body,
    natural_value)

import Protocol.Encoding.Varint (Octet)

fn slot (value : Option JsonText) : Decoded =
  match value {
    None ↦ Absent;
    Some v ↦ Present v
  }

fn reply
      (version_name : List Octet)
      (value_name : List Octet)
      (version : Nat)
      (value : Option JsonText)
    : List Octet =
  encode_body
    (Cons
      MemberSpec
      (MkMemberSpec version_name MemberOptional ShapeNatural)
      (Cons MemberSpec (MkMemberSpec value_name MemberOptional ShapeAny) (Nil MemberSpec)))
    (Cons Decoded (Present (natural_value version)) (Cons Decoded (slot value) (Nil Decoded)))
```

An endpoint that needs the body to decode back applies
`encode_body_round_trip` with `distinct_names` and `fits` of its
declarations and values. Both are Boolean tests, so closed arguments
discharge them by computation.

## Laws & proofs

- `decode_body_sound`: every answer satisfies `body_law`. The proof follows
  the decoder's steps. The body-level refusals are fixed by `read_law`,
  `text_law` and `doc_law`. For an object, the undeclared-name scan either
  finds a name that occurs and has no declaration, or proves
  `all_declared`; the declaration pass then shows, for each declaration,
  that `occurrence` reports the members truly and that the answer built
  from it satisfies the declaration's part of `agree` or names a true
  fault. A refusal from a later declaration stays true of the whole list.
- `decode_body_complete`: a body whose `read` gives an object with a blank
  remainder, whose members are all declared and agree with `ds`, decodes
  to `ds`. The proof rewrites `read` to the given result and `json_blank`
  to `True`, then shows that the undeclared-name scan finds nothing and
  that each declaration's `occurrence` is the one `agree` demands.

- `encode_body_round_trip`: when no two declarations share a name and the
  values fit them, decoding the encoded body returns the values, absent
  slots included. The proof builds the rendered object's members, shows by
  `read_render` that they read back with an empty remainder, that every
  member is declared, and that each declaration finds exactly its own
  member or none; then `decode_body_complete` gives the answer.
- `natural_fits`: `natural_value n` is well formed and passes
  `ShapeNatural`. The spelling has a nonzero leading digit or is the single
  digit `0`, and each digit octet passes JsonText's grammar.
- `natural_digits_value`: reading the spelling's digits back gives `n`.
  The spelling is built by counting up in a private decimal carrier, and
  the proof follows the count; `digits_value` takes each digit from its
  octet's low bits, not from the encoder's digit table. Together with
  `natural_fits` this rules out a fixed spelling for every input.

The witnesses at the end of each part of the definition are closed rows
the kernel checks by computation.

## Design notes

The package is separate from `Application.Input.Schema`. `Schema`'s names
are `String`, its shapes are a flag and bytes, and its traversals report
the first problem in the order of the input fields. A JSON member name is
decoded octets, and this decoder must refuse undeclared members in document
order before it looks at declarations.

The refusal order puts every body-level fault first, then the undeclared
scan in document order, then the declarations in declaration order. A
duplicate is refused whatever its values, so a body cannot pass with the
first or last of two values. An undeclared duplicate is refused as
undeclared, because that scan comes first.

`ShapeNatural` reads the spelling, not a number. `read` has already
checked the grammar, so no marker and no leading `-` leave an unsigned
integer spelling, and the application decides what range it accepts.

`object_members` gives the decoder and the proofs an `Option` to match on.
A dependent match on `JsonText` together with another parameter does not
check today, and the `Option` avoids it.

The encoder takes `Decoded` values, the decoder's own result, rather than a
separate response type. It is total, like `render`: it does not check
shapes, presence or duplicate names. The round trip states those checks as
premises, so a caller proves them once for its declarations rather than
handling a refusal on every response.

No catalog module spells a `Nat` in decimal octets. Numeric
`render_decimal` takes an `Int` to characters and has no laws, so the
package keeps its own carrier, `Numeral`, private.

## References

- [Ken specification, §71.4](../../../../spec/50-stdlib/71-serialization.md#4-typed-json-object-bodies)
  — the public types, the refusal order, the law vocabulary, the
  completion laws and the witness rows, with §4.5 for the encoder.
- [JSON text](JsonText.ken.md) — `JsonText`, `TextError`, `read`,
  `render`, `read_render`, `text_well_formed`, `number_has_marker` and
  `is_white`.
- [Unsigned varints](../../Protocol/Encoding/Varint.ken.md) — `Octet`,
  `MkOctet`, `octet_eq`, `octet_eq_self` and `octet_eq_sound`.
- [Structural comparison](../../Core/Logic/Compare.ken.md) — `list_eq`.
- [Lawful classes](../../Core/Classes/LawfulClasses.ken.md) — `IsTrue`,
  the Boolean operations and their eliminations.
- [Derived collections](../../Data/Collections/Derived.ken.md) —
  `list_append`.
- [Nat arithmetic](../../Data/Numeric/Nat/Arithmetic.ken.md) — `add` and
  `mul`.
- [Transport](../../Core/Logic/Transport.ken.md) — `sym`, `cong` and
  `trans`.

## Trust & derivation

1. **Public API.** `MemberPresence`, `MemberShape`, `MemberSpec`,
   `Decoded` and `BodyRefusal` with their constructors; `Decoding`; the
   operation `decode_body`; the law vocabulary `json_blank`,
   `all_declared`, `agree` and `body_law`; the encoder `encode_body` and
   its tests `value_fits`, `fits` and `distinct_names`; the natural
   spelling `natural_digits`, `natural_value` and `digits_value`; and the
   five checked laws `decode_body_sound`, `decode_body_complete`,
   `encode_body_round_trip`, `natural_fits` and `natural_digits_value`.
   The decoder, the private predicates, the decimal carrier, every proof
   step and the witnesses are private.
2. **Derivation.** `List`, `Option`, `Pair`, `Result`, `Bool` and the
   `JsonText` values are existing carriers. The decoder is structural
   recursion on the declarations and the member list, and so is the
   encoder; the decimal spelling counts up from zero. The proofs use
   `Refl`, `Proved`, `J`, `absurd`, `sym`, `cong`, `trans`, JsonText's
   `read_render` and Varint's `octet_eq_self` and `octet_eq_sound`.
3. **Trusted-base delta.** Zero: all five laws have checked proof bodies, and
   the package adds no `Axiom`, postulate, primitive or foreign operation.
4. **Validation.** The `cat_serialization_json_members` package test
   compares exact trusted identity sets across the package load and its
   clients, applies the five laws at open arguments and both completion
   laws at concrete bodies, and evaluates the §71.4 and §71.4.5 rows and
   shape matrices against independent expected values. None of these is
   official conformance-runner execution or CI.
