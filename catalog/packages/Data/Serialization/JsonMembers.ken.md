# `JsonMembers` — named members of a JSON object body

Decode a whole JSON body into the object members an endpoint declares, each
with a presence and a value shape, or say which member or which part of the
document is at fault.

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

The package reads documents with `Data.Serialization.JsonText` and compares
names with Varint's shared `octet_eq`. `is_white` is JsonText's test for
the four JSON whitespace octets. `IsTrue` and `bool_not` come from the
lawful classes, `list_eq` compares names, and `sym` carries the proofs.

```ken
import Core.Classes.LawfulClasses (IsTrue, bool_not)

import Core.Logic.Compare (list_eq)

import Core.Logic.Transport (sym)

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
    is_white)

import Protocol.Encoding.Varint (Octet, MkOctet, octet_eq, octet_eq_self)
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
    Cons s rest ↦ or_step (name_eq k (spec_name s)) (declared k rest)
  }

fn or_step (first : Bool) (later : Bool) : Bool =
  match first {
    True ↦ True;
    False ↦ later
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
    Cons s rest ↦ or_step (spec_requires k s) (declared_required k rest)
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
    Cons s rest ↦ or_step (spec_rejects k v s) (rejected k v rest)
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
    MemberDuplicate k ↦ λh. (h.1, or_later (name_eq k (spec_name s)) (declared k rest) h.2);
    MemberMissing k ↦ λh. (h.1, or_later (spec_requires k s) (declared_required k rest) h.2);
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
  or_later (spec_rejects k w s) (rejected k w rest)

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
              or_first (name_eq name name) (declared_required name rest) (octets_eq_self name));
        MemberOptional ↦ λh. (h, Proved)
      };
    OneMember v ↦ λh. shape_sound ms name presence shape rest v (shape_ok shape v) Refl h;
    ManyMembers ↦
      λh. (h, or_first (name_eq name name) (declared name rest) (octets_eq_self name))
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
                  (or_first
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

theorem or_later (first : Bool) (later : Bool) : IsTrue later → IsTrue (or_step first later) =
  match first {
    True ↦ λh. Proved;
    False ↦ λh. h
  }

theorem or_first
      (first : Bool) (later : Bool) (h : IsTrue first)
    : IsTrue (or_step first later) =
  J (λb _. IsTrue (or_step b later)) Proved (sym Bool first True h)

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

The witnesses at the end of the definition are closed rows the kernel
checks by computation.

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

## References

- [Ken specification, §71.4](../../../../spec/50-stdlib/71-serialization.md#4-typed-json-object-bodies)
  — the public types, the refusal order, the law vocabulary, the two
  completion laws and the witness rows.
- [JSON text](JsonText.ken.md) — `JsonText`, `TextError`, `read`,
  `number_has_marker` and `is_white`.
- [Unsigned varints](../../Protocol/Encoding/Varint.ken.md) — `Octet`,
  `MkOctet`, `octet_eq` and `octet_eq_self`.
- [Structural comparison](../../Core/Logic/Compare.ken.md) — `list_eq`.
- [Lawful classes](../../Core/Classes/LawfulClasses.ken.md) — `IsTrue`
  and `bool_not`.
- [Transport](../../Core/Logic/Transport.ken.md) — `sym`.

## Trust & derivation

1. **Public API.** `MemberPresence`, `MemberShape`, `MemberSpec`,
   `Decoded` and `BodyRefusal` with their constructors; `Decoding`; the
   operation `decode_body`; the law vocabulary `json_blank`,
   `all_declared`, `agree` and `body_law`; and the two checked laws
   `decode_body_sound` and `decode_body_complete`. The decoder, the
   private predicates, every proof step and the witnesses are private.
2. **Derivation.** `List`, `Option`, `Pair`, `Result`, `Bool` and the
   `JsonText` values are existing carriers. The decoder is structural
   recursion on the declarations and the member list. The proofs use
   `Refl`, `Proved`, `J`, `absurd`, `sym` and Varint's `octet_eq_self`.
3. **Trusted-base delta.** Zero: both laws have checked proof bodies, and
   the package adds no `Axiom`, postulate, primitive or foreign operation.
4. **Validation.** The `cat_serialization_json_members` package test
   compares exact trusted identity sets across the package load and its
   clients, applies both laws at open arguments and the completion law at
   a concrete body, and evaluates the §71.4 rows and the shape matrix
   against independent expected values. None of these is official
   conformance-runner execution or CI.
