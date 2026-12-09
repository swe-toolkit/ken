# HTTP/1.1 request routing

An endpoint declares its routes as data: each route names a method, a path
prefix and a handler tag of the application's choosing. `lookup` reads the
method and target of one `Request` and gives the first route that matches
both, with the rest of the target after its prefix; or says that the path is
known but not for this method, with the methods that are; or says that no
route knows the path. Four checked laws pin each answer to the table.

## Contents

1. [Motivation](#1-motivation)
2. [Definition](#2-definition)
3. [Using it](#3-using-it)
4. [Laws & proofs](#4-laws--proofs)
5. [Design notes](#5-design-notes)
6. [References](#6-references)
7. [Trust & derivation](#7-trust--derivation)

## 1. Motivation

Every HTTP endpoint that serves more than one path writes the same code: strip
a path prefix from the target, compare the method octets with a literal, and
fall through to an error. Written by hand, that code usually cannot tell an
unknown path from a known path asked for with the wrong method, and each copy
has to be trusted separately. `kv_service` and `file_service` each had their
own copy. This package replaces both with one route table and one lookup.

The package only decides. It does not run a handler, choose a status, or
check that the rest of the path is safe to use. Those stay with the
application, which receives enough from `lookup` to make each decision.

## 2. Definition

The package reads requests from `Protocol.Http1.Message` and compares octets
with Varint's shared `octet_eq`. Its laws are stated with `And` and with
`list_append`; `list_eq` compares methods, and the transport lemmas carry
the proofs.

```ken
import Core.Logic.Compare (list_eq)

import Core.Logic.Conjunction (And)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived (list_append)

import Protocol.Encoding.Varint (Octet, octet_eq, octet_eq_self, octet_eq_sound)

import Protocol.Http1.Message (Request, MkRequest)
```

### Routes and results

`MkRoute method prefix tag` is one route. `method` is compared with the
request method as a whole octet list, without folding case. `prefix` matches
a target that starts with exactly those octets, and an empty prefix matches
every target. The tag type `t` is the application's; the package never
compares tags.

`Lookup` has three answers. `Matched tag rest` names the first route whose
method and prefix both match, with the target's octets after the prefix.
`NotAllowed tag rest allowed` says that some prefix matches but no route
with a matching prefix has the request's method. Its tag and rest come from
the first route whose prefix matches, so the application can still check
the rest of the path before it answers, and `allowed` lists the methods of
every route whose prefix matches. `NoRoute` says that no prefix matches,
which includes an empty table.

```ken
pub data Route (t : Type) : Type where {
  MkRoute : (method : List Octet) → (prefix : List Octet) → (tag : t) → Route t
}

export MkRoute

pub data Lookup (t : Type) : Type where {
  Matched : (tag : t) → (rest : List Octet) → Lookup t;
  NotAllowed : (tag : t) → (rest : List Octet) → (allowed : List (List Octet)) → Lookup t;
  NoRoute : Lookup t
}

export Matched, NotAllowed, NoRoute
```

### Looking up a request

`lookup` passes the request's method and target to `lookup_at`.
`lookup_at` first computes the answer it would give if no route matched
both method and prefix: `first_path` finds the first prefix match and
reports it as `NotAllowed` with `allowed_methods`, or reports `NoRoute`.
`first_hit` then walks the table and returns the first full match, falling
back to that answer.

`allowed_methods` keeps the method of every route whose prefix matches the
target, in table order. Duplicates stay: two routes for the same method and
overlapping prefixes contribute that method twice.

```ken
pub fn lookup (t : Type) (routes : List (Route t)) (request : Request) : Lookup t =
  match request {
    MkRequest method target _ _ ↦ lookup_at t routes method target
  }

pub fn lookup_at
      (t : Type) (routes : List (Route t)) (method : List Octet) (target : List Octet)
    : Lookup t =
  first_hit
    t
    routes
    method
    target
    (first_path t (allowed_methods t routes target) routes target)

pub fn allowed_methods
      (t : Type) (routes : List (Route t)) (target : List Octet)
    : List (List Octet) =
  match routes {
    Nil ↦ Nil (List Octet);
    Cons r more ↦
      match r {
        MkRoute rm prefix _ ↦
          keep_method rm (strip_prefix prefix target) (allowed_methods t more target)
      }
  }
```

### What the laws say

`route_miss` says that a route does not match both the method and a leading
prefix of the target. `prefix_miss` says that a prefix does not lead the
target, whatever the method. `first_route` describes the first full match:
the first route either matches, and then fixes the tag and rest, or misses,
and then the rest of the table decides. `all_miss` says that no route
matches both method and prefix. `path_first` describes the first prefix
match in the same way as `first_route`, ignoring methods.

```ken
pub fn route_miss
      (rm : List Octet) (prefix : List Octet) (method : List Octet) (target : List Octet)
    : Omega =
  (r : List Octet)
    → (Equal (List Octet) rm method)
    → (Equal (List Octet) target (list_append Octet prefix r))
    → Bottom

pub fn prefix_miss (prefix : List Octet) (target : List Octet) : Omega =
  (r : List Octet) → Equal (List Octet) target (list_append Octet prefix r) → Bottom

pub fn first_route
      (t : Type)
      (routes : List (Route t))
      (method : List Octet)
      (target : List Octet)
      (tag : t)
      (rest : List Octet)
    : Omega =
  match routes {
    Nil ↦ Bottom;
    Cons route more ↦
      match route {
        MkRoute rm prefix rt ↦
          And
            ((r : List Octet)
              → (Equal (List Octet) rm method)
              → (Equal (List Octet) target (list_append Octet prefix r))
              → (And (Equal (List Octet) rest r) (Equal t rt tag)))
            (route_miss rm prefix method target → first_route t more method target tag rest)
      }
  }

pub fn all_miss
      (t : Type) (routes : List (Route t)) (method : List Octet) (target : List Octet)
    : Omega =
  match routes {
    Nil ↦ Top;
    Cons route more ↦
      match route {
        MkRoute rm prefix _ ↦
          And (route_miss rm prefix method target) (all_miss t more method target)
      }
  }

pub fn path_first
      (t : Type) (routes : List (Route t)) (target : List Octet) (tag : t) (rest : List Octet)
    : Omega =
  match routes {
    Nil ↦ Bottom;
    Cons route more ↦
      match route {
        MkRoute _ prefix rt ↦
          And
            ((r : List Octet)
              → (Equal (List Octet) target (list_append Octet prefix r))
              → (And (Equal (List Octet) rest r) (Equal t rt tag)))
            (prefix_miss prefix target → path_first t more target tag rest)
      }
  }
```

### The laws

`lookup_matched` and `matched_lookup` together say that `lookup_at` returns
`Matched tag rest` exactly when `first_route` holds. A dispatcher can rely on
the tag belonging to a route with the request's method and a prefix that
leads the target, with `rest` the exact remainder, and on no earlier route
matching both.

`lookup_not_allowed` and `not_allowed_lookup` together say that `lookup_at`
returns `NotAllowed tag rest allowed` exactly when no route matches both
method and prefix, the first prefix match has that tag and rest, and
`allowed` is `allowed_methods` of the table and target. When neither law's
premise holds, the answer is `NoRoute`.

The laws are stated over `lookup_at`. `lookup` on a request `MkRequest
method target fields body` is `lookup_at` on `method` and `target` by
computation, so the laws apply to it directly.

```ken
pub theorem lookup_matched
      (t : Type)
      (routes : List (Route t))
      (method : List Octet)
      (target : List Octet)
      (tag : t)
      (rest : List Octet)
    : Equal (Lookup t) (lookup_at t routes method target) (Matched t tag rest)
      → first_route t routes method target tag rest =
  λh.
    hit_matched
      t
      routes
      method
      target
      tag
      rest
      (first_path t (allowed_methods t routes target) routes target)
      (first_path_nm t (allowed_methods t routes target) routes target)
      h

pub theorem matched_lookup
      (t : Type)
      (routes : List (Route t))
      (method : List Octet)
      (target : List Octet)
      (tag : t)
      (rest : List Octet)
    : first_route t routes method target tag rest
      → Equal (Lookup t) (lookup_at t routes method target) (Matched t tag rest) =
  λfr.
    route_matched
      t
      routes
      method
      target
      tag
      rest
      (first_path t (allowed_methods t routes target) routes target)
      fr

pub theorem lookup_not_allowed
      (t : Type)
      (routes : List (Route t))
      (method : List Octet)
      (target : List Octet)
      (tag : t)
      (rest : List Octet)
      (allowed : List (List Octet))
    : Equal (Lookup t) (lookup_at t routes method target) (NotAllowed t tag rest allowed)
      → And
        (all_miss t routes method target)
        (And
          (path_first t routes target tag rest)
          (Equal (List (List Octet)) allowed (allowed_methods t routes target))) =
  λh.
    let
      fallback = first_path t (allowed_methods t routes target) routes target;
      skipped = hit_na t routes method target tag rest allowed fallback h;
      found =
        path_na t (allowed_methods t routes target) routes target tag rest allowed skipped.2;
      same = sym (List (List Octet)) (allowed_methods t routes target) allowed found.2
    in
      (skipped.1, (found.1, same))

pub theorem not_allowed_lookup
      (t : Type)
      (routes : List (Route t))
      (method : List Octet)
      (target : List Octet)
      (tag : t)
      (rest : List Octet)
    : all_miss t routes method target
      → path_first t routes target tag rest
      → Equal
        (Lookup t)
        (lookup_at t routes method target)
        (NotAllowed t tag rest (allowed_methods t routes target)) =
  λam.
    λpf.
      trans
        (Lookup t)
        (first_hit
          t
          routes
          method
          target
          (first_path t (allowed_methods t routes target) routes target))
        (first_path t (allowed_methods t routes target) routes target)
        (NotAllowed t tag rest (allowed_methods t routes target))
        (skip_hits
          t
          routes
          method
          target
          (first_path t (allowed_methods t routes target) routes target)
          am)
        (path_found t (allowed_methods t routes target) routes target tag rest pf)
```

### The walk

`first_hit` tests each route's method with `list_eq` and `octet_eq` and its
prefix with `strip_prefix`, through the two-way choices `pick_method` and
`pick_prefix`. `first_path` and `allowed_methods` test prefixes only, through
`pick_path` and `keep_method`. `strip_prefix` gives the target's octets after
the prefix, or `None` when the prefix does not lead the target; `guard_opt`
keeps its recursive result only when the head octets agree.

```ken
fn first_hit
      (t : Type)
      (routes : List (Route t))
      (method : List Octet)
      (target : List Octet)
      (fallback : Lookup t)
    : Lookup t =
  match routes {
    Nil ↦ fallback;
    Cons r more ↦
      match r {
        MkRoute rm prefix tag ↦
          let otherwise =
            first_hit t more method target fallback
          in
            pick_method
              t
              (list_eq Octet octet_eq rm method)
              (pick_prefix t tag (strip_prefix prefix target) otherwise)
              otherwise
      }
  }

fn pick_method (t : Type) (same : Bool) (hit : Lookup t) (otherwise : Lookup t) : Lookup t =
  match same {
    True ↦ hit;
    False ↦ otherwise
  }

fn pick_prefix
      (t : Type) (tag : t) (found : Option (List Octet)) (otherwise : Lookup t)
    : Lookup t =
  match found {
    Some rest ↦ Matched t tag rest;
    None ↦ otherwise
  }

fn first_path
      (t : Type) (allowed : List (List Octet)) (routes : List (Route t)) (target : List Octet)
    : Lookup t =
  match routes {
    Nil ↦ NoRoute t;
    Cons r more ↦
      match r {
        MkRoute _ prefix tag ↦
          pick_path
            t
            tag
            allowed
            (strip_prefix prefix target)
            (first_path t allowed more target)
      }
  }

fn pick_path
      (t : Type)
      (tag : t)
      (allowed : List (List Octet))
      (found : Option (List Octet))
      (otherwise : Lookup t)
    : Lookup t =
  match found {
    Some rest ↦ NotAllowed t tag rest allowed;
    None ↦ otherwise
  }

fn keep_method
      (rm : List Octet) (found : Option (List Octet)) (others : List (List Octet))
    : List (List Octet) =
  match found {
    Some _ ↦ Cons (List Octet) rm others;
    None ↦ others
  }

fn strip_prefix (prefix : List Octet) (target : List Octet) : Option (List Octet) =
  match prefix {
    Nil ↦ Some (List Octet) target;
    Cons x more ↦
      match target {
        Nil ↦ None (List Octet);
        Cons y later ↦ guard_opt (octet_eq x y) (strip_prefix more later)
      }
  }

fn guard_opt (b : Bool) (s : Option (List Octet)) : Option (List Octet) =
  match b {
    True ↦ s;
    False ↦ None (List Octet)
  }
```

### Proof steps

The four laws reduce to induction over the table. `hit_bool` is the
Boolean test for one route matching both method and prefix, and
`never_matched` says that a fallback answer is not `Matched`, which
`first_path` always satisfies (`first_path_nm`). `hit_matched` and
`route_matched` prove the two directions of the matched law for `first_hit`
over any such fallback. `hit_na` and `skip_hits` do the same for a
`NotAllowed` answer, which `first_hit` can only pass through from its
fallback, and `path_na` and `path_found` prove the prefix half of the law for
`first_path`.

```ken
fn hit_bool (same : Bool) (found : Option (List Octet)) : Bool =
  match same {
    True ↦
      match found {
        Some _ ↦ True;
        None ↦ False
      };
    False ↦ False
  }

fn never_matched (t : Type) (l : Lookup t) : Omega =
  match l {
    Matched _ _ ↦ Bottom;
    NotAllowed _ _ _ ↦ Top;
    NoRoute ↦ Top
  }

theorem hit_matched
      (t : Type) (routes : List (Route t))
    : (method : List Octet)
      → (target : List Octet)
      → (tag : t)
      → (rest : List Octet)
      → (fallback : Lookup t)
      → never_matched t fallback
      → Equal (Lookup t) (first_hit t routes method target fallback) (Matched t tag rest)
      → first_route t routes method target tag rest =
  match routes {
    Nil ↦ λmethod. λtarget. λtag. λrest. λfallback. λnm. λh. J (λl _. never_matched t l) nm h;
    Cons route more ↦
      match route {
        MkRoute rm prefix rt ↦
          λmethod.
            λtarget.
              λtag.
                λrest.
                  λfallback.
                    λnm.
                      λh.
                        pick_cases
                          t
                          (list_eq Octet octet_eq rm method)
                          (strip_prefix prefix target)
                          rt
                          tag
                          rest
                          (first_hit t more method target fallback)
                          (first_route
                            t
                            (Cons (Route t) (MkRoute t rm prefix rt) more)
                            method
                            target
                            tag
                            rest)
                          h
                          (λes.
                            λef.
                              λet.
                                let
                                  here = hit_here t rm prefix method target rt tag rest ef et;
                                  later =
                                    miss_absurd
                                      rm
                                      prefix
                                      method
                                      target
                                      rest
                                      es
                                      ef
                                      (first_route t more method target tag rest)
                                in
                                  (here, later))
                          (λhf.
                            λeo.
                              let
                                here = no_hit_here t rm prefix method target rt tag rest hf;
                                later =
                                  ignore
                                    (route_miss rm prefix method target)
                                    (first_route t more method target tag rest)
                                    (hit_matched t more method target tag rest fallback nm eo)
                              in
                                (here, later))
      }
  }

theorem route_matched
      (t : Type) (routes : List (Route t))
    : (method : List Octet)
      → (target : List Octet)
      → (tag : t)
      → (rest : List Octet)
      → (fallback : Lookup t)
      → first_route t routes method target tag rest
      → Equal (Lookup t) (first_hit t routes method target fallback) (Matched t tag rest) =
  match routes {
    Nil ↦ λmethod. λtarget. λtag. λrest. λfallback. λfr. absurd fr;
    Cons route more ↦
      match route {
        MkRoute rm prefix rt ↦
          λmethod.
            λtarget.
              λtag.
                λrest.
                  λfallback.
                    λfr.
                      match_step
                        t
                        (list_eq Octet octet_eq rm method)
                        (strip_prefix prefix target)
                        rt
                        tag
                        rest
                        (first_hit t more method target fallback)
                        (λes.
                          λr.
                            λef.
                              fr.1
                                r
                                (octets_eq_sound rm method es)
                                (strip_sound prefix target r ef))
                        (λhf.
                          route_matched
                            t
                            more
                            method
                            target
                            tag
                            rest
                            fallback
                            (fr.2 (miss_of rm prefix method target hf)))
      }
  }

theorem hit_na
      (t : Type) (routes : List (Route t))
    : (method : List Octet)
      → (target : List Octet)
      → (tag : t)
      → (rest : List Octet)
      → (allowed : List (List Octet))
      → (fallback : Lookup t)
      → Equal
        (Lookup t)
        (first_hit t routes method target fallback)
        (NotAllowed t tag rest allowed)
      → And
        (all_miss t routes method target)
        (Equal (Lookup t) fallback (NotAllowed t tag rest allowed)) =
  match routes {
    Nil ↦ λmethod. λtarget. λtag. λrest. λallowed. λfallback. λh. (Proved, h);
    Cons route more ↦
      match route {
        MkRoute rm prefix rt ↦
          λmethod.
            λtarget.
              λtag.
                λrest.
                  λallowed.
                    λfallback.
                      λh.
                        let
                          step =
                            pick_na
                              t
                              (list_eq Octet octet_eq rm method)
                              (strip_prefix prefix target)
                              rt
                              tag
                              rest
                              allowed
                              (first_hit t more method target fallback)
                              h;
                          later = hit_na t more method target tag rest allowed fallback step.2
                        in
                          ((miss_of rm prefix method target step.1, later.1), later.2)
      }
  }

theorem skip_hits
      (t : Type) (routes : List (Route t))
    : (method : List Octet)
      → (target : List Octet)
      → (fallback : Lookup t)
      → all_miss t routes method target
      → Equal (Lookup t) (first_hit t routes method target fallback) fallback =
  match routes {
    Nil ↦ λmethod. λtarget. λfallback. λam. Refl;
    Cons route more ↦
      match route {
        MkRoute rm prefix rt ↦
          λmethod.
            λtarget.
              λfallback.
                λam.
                  trans
                    (Lookup t)
                    (pick_method
                      t
                      (list_eq Octet octet_eq rm method)
                      (pick_prefix
                        t
                        rt
                        (strip_prefix prefix target)
                        (first_hit t more method target fallback))
                      (first_hit t more method target fallback))
                    (first_hit t more method target fallback)
                    fallback
                    (pick_skip
                      t
                      (list_eq Octet octet_eq rm method)
                      (strip_prefix prefix target)
                      rt
                      (first_hit t more method target fallback)
                      (hit_false_of_miss rm prefix method target am.1))
                    (skip_hits t more method target fallback am.2)
      }
  }

theorem path_na
      (t : Type) (al : List (List Octet)) (routes : List (Route t))
    : (target : List Octet)
      → (tag : t)
      → (rest : List Octet)
      → (allowed : List (List Octet))
      → Equal (Lookup t) (first_path t al routes target) (NotAllowed t tag rest allowed)
      → And (path_first t routes target tag rest) (Equal (List (List Octet)) al allowed) =
  match routes {
    Nil ↦ λtarget. λtag. λrest. λallowed. λh. absurd h;
    Cons route more ↦
      match route {
        MkRoute rm prefix rt ↦
          λtarget.
            λtag.
              λrest.
                λallowed.
                  λh.
                    na_cases
                      t
                      (strip_prefix prefix target)
                      rt
                      tag
                      rest
                      al
                      allowed
                      (first_path t al more target)
                      (And
                        (path_first
                          t
                          (Cons (Route t) (MkRoute t rm prefix rt) more)
                          target
                          tag
                          rest)
                        (Equal (List (List Octet)) al allowed))
                      h
                      (λq.
                        λef.
                          λe.
                            let
                              here =
                                path_here
                                  t
                                  prefix
                                  target
                                  rt
                                  tag
                                  q
                                  rest
                                  ef
                                  (na_rest t rt tag q rest al allowed e)
                                  (na_tag t rt tag q rest al allowed e);
                              later =
                                prefix_absurd
                                  prefix
                                  target
                                  q
                                  ef
                                  (path_first t more target tag rest)
                            in
                              ((here, later), na_allowed t rt tag q rest al allowed e))
                      (λen.
                        λe.
                          let
                            here = no_path_here t prefix target rt tag rest en;
                            found = path_na t al more target tag rest allowed e;
                            later =
                              ignore
                                (prefix_miss prefix target)
                                (path_first t more target tag rest)
                                found.1
                          in
                            ((here, later), found.2))
      }
  }

theorem path_found
      (t : Type) (allowed : List (List Octet)) (routes : List (Route t))
    : (target : List Octet)
      → (tag : t)
      → (rest : List Octet)
      → path_first t routes target tag rest
      → Equal (Lookup t) (first_path t allowed routes target) (NotAllowed t tag rest allowed) =
  match routes {
    Nil ↦ λtarget. λtag. λrest. λpf. absurd pf;
    Cons route more ↦
      match route {
        MkRoute rm prefix rt ↦
          λtarget.
            λtag.
              λrest.
                λpf.
                  path_step
                    t
                    (strip_prefix prefix target)
                    rt
                    tag
                    rest
                    allowed
                    (first_path t allowed more target)
                    (λr. λef. pf.1 r (strip_sound prefix target r ef))
                    (λen.
                      path_found
                        t
                        allowed
                        more
                        target
                        tag
                        rest
                        (pf.2 (prefix_miss_of prefix target en)))
      }
  }

theorem first_path_nm
      (t : Type) (allowed : List (List Octet)) (routes : List (Route t))
    : (target : List Octet) → never_matched t (first_path t allowed routes target) =
  match routes {
    Nil ↦ λtarget. Proved;
    Cons route more ↦
      match route {
        MkRoute rm prefix tag ↦
          λtarget.
            pick_path_nm
              t
              tag
              allowed
              (strip_prefix prefix target)
              (first_path t allowed more target)
              (first_path_nm t allowed more target)
      }
  }
```

Each step of the walk is a choice on a computed Boolean or option, such as
`list_eq Octet octet_eq rm method` or `strip_prefix prefix target`. A
dependent `match` on such a term would not refine the goal, so every case
split goes through a lemma stated over variables: `pick_cases`, `match_step`,
`pick_na`, `pick_skip`, `na_cases`, `path_step` and `pick_path_nm` for one
step of the walk, and `hit_split` for one route's test.

```ken
theorem pick_cases
      (t : Type)
      (same : Bool)
      (found : Option (List Octet))
      (rt : t)
      (tag : t)
      (rest : List Octet)
      (otherwise : Lookup t)
      (goal : Omega)
    : Equal
        (Lookup t)
        (pick_method t same (pick_prefix t rt found otherwise) otherwise)
        (Matched t tag rest)
      → ((Equal Bool same True)
          → (Equal (Option (List Octet)) found (Some (List Octet) rest))
          → (Equal t rt tag)
          → goal)
      → ((Equal Bool (hit_bool same found) False)
          → (Equal (Lookup t) otherwise (Matched t tag rest))
          → goal)
      → goal =
  match same {
    True ↦
      match found {
        Some q ↦
          λh.
            λk1.
              λk2.
                k1
                  Proved
                  (cong
                    (List Octet)
                    (Option (List Octet))
                    q
                    rest
                    (λw. Some (List Octet) w)
                    (matched_rest t rt tag q rest h))
                  (matched_tag t rt tag q rest h);
        None ↦ λh. λk1. λk2. k2 Proved h
      };
    False ↦ λh. λk1. λk2. k2 Proved h
  }

theorem match_step
      (t : Type)
      (same : Bool)
      (found : Option (List Octet))
      (rt : t)
      (tag : t)
      (rest : List Octet)
      (otherwise : Lookup t)
    : ((Equal Bool same True)
        → (r : List Octet)
        → (Equal (Option (List Octet)) found (Some (List Octet) r))
        → (And (Equal (List Octet) rest r) (Equal t rt tag)))
      → ((Equal Bool (hit_bool same found) False)
          → (Equal (Lookup t) otherwise (Matched t tag rest)))
      → Equal
        (Lookup t)
        (pick_method t same (pick_prefix t rt found otherwise) otherwise)
        (Matched t tag rest) =
  match same {
    True ↦
      match found {
        Some q ↦
          λk1.
            λk2.
              J
                (λx _. Equal (Lookup t) (Matched t rt q) (Matched t x rest))
                (J
                  (λw _. Equal (Lookup t) (Matched t rt q) (Matched t rt w))
                  Refl
                  (sym (List Octet) rest q (k1 Proved q Refl).1))
                (k1 Proved q Refl).2;
        None ↦ λk1. λk2. k2 Proved
      };
    False ↦ λk1. λk2. k2 Proved
  }

theorem pick_na
      (t : Type)
      (same : Bool)
      (found : Option (List Octet))
      (rt : t)
      (tag : t)
      (rest : List Octet)
      (allowed : List (List Octet))
      (otherwise : Lookup t)
    : Equal
        (Lookup t)
        (pick_method t same (pick_prefix t rt found otherwise) otherwise)
        (NotAllowed t tag rest allowed)
      → And
        (Equal Bool (hit_bool same found) False)
        (Equal (Lookup t) otherwise (NotAllowed t tag rest allowed)) =
  match same {
    True ↦
      match found {
        Some q ↦ λh. absurd h;
        None ↦ λh. (Proved, h)
      };
    False ↦ λh. (Proved, h)
  }

theorem pick_skip
      (t : Type) (same : Bool) (found : Option (List Octet)) (rt : t) (otherwise : Lookup t)
    : Equal Bool (hit_bool same found) False
      → Equal
        (Lookup t)
        (pick_method t same (pick_prefix t rt found otherwise) otherwise)
        otherwise =
  match same {
    True ↦
      match found {
        Some q ↦ λh. absurd h;
        None ↦ λh. Refl
      };
    False ↦ λh. Refl
  }

theorem na_cases
      (t : Type)
      (found : Option (List Octet))
      (rt : t)
      (tag : t)
      (rest : List Octet)
      (al : List (List Octet))
      (allowed : List (List Octet))
      (otherwise : Lookup t)
      (goal : Omega)
    : Equal (Lookup t) (pick_path t rt al found otherwise) (NotAllowed t tag rest allowed)
      → ((q : List Octet)
          → (Equal (Option (List Octet)) found (Some (List Octet) q))
          → (Equal (Lookup t) (NotAllowed t rt q al) (NotAllowed t tag rest allowed))
          → goal)
      → ((Equal (Option (List Octet)) found (None (List Octet)))
          → (Equal (Lookup t) otherwise (NotAllowed t tag rest allowed))
          → goal)
      → goal =
  match found {
    Some q ↦ λh. λk1. λk2. k1 q Refl h;
    None ↦ λh. λk1. λk2. k2 Proved h
  }

theorem path_step
      (t : Type)
      (found : Option (List Octet))
      (rt : t)
      (tag : t)
      (rest : List Octet)
      (allowed : List (List Octet))
      (otherwise : Lookup t)
    : ((r : List Octet)
        → (Equal (Option (List Octet)) found (Some (List Octet) r))
        → (And (Equal (List Octet) rest r) (Equal t rt tag)))
      → ((Equal (Option (List Octet)) found (None (List Octet)))
          → (Equal (Lookup t) otherwise (NotAllowed t tag rest allowed)))
      → Equal
        (Lookup t)
        (pick_path t rt allowed found otherwise)
        (NotAllowed t tag rest allowed) =
  match found {
    Some q ↦
      λk1.
        λk2.
          J
            (λx _. Equal (Lookup t) (NotAllowed t rt q allowed) (NotAllowed t x rest allowed))
            (J
              (λw _. Equal (Lookup t) (NotAllowed t rt q allowed) (NotAllowed t rt w allowed))
              Refl
              (sym (List Octet) rest q (k1 q Refl).1))
            (k1 q Refl).2;
    None ↦ λk1. λk2. k2 Proved
  }

theorem pick_path_nm
      (t : Type)
      (tag : t)
      (allowed : List (List Octet))
      (found : Option (List Octet))
      (otherwise : Lookup t)
    : never_matched t otherwise → never_matched t (pick_path t tag allowed found otherwise) =
  match found {
    Some q ↦ λh. Proved;
    None ↦ λh. h
  }
```

The halves of one table step come next. At a route that matches,
`hit_here` and `path_here` fix the tag and rest, and `miss_absurd` and
`prefix_absurd` refute the premise that the route misses. At a route that
does not match, `no_hit_here` and `no_path_here` refute the premise that it
does, and `ignore` drops the miss premise before the rest of the table
decides. `miss_of` and `hit_false_of_miss` convert between a `False` route
test and `route_miss`, and `prefix_miss_of` turns a failed `strip_prefix` into
`prefix_miss`. `strip_unique` says that the rest `strip_prefix` returns is
the only one that rebuilds the target. The constructor projections recover
the tag, rest and allowed list from an equality between two answers.

```ken
theorem hit_here
      (t : Type)
      (rm : List Octet)
      (prefix : List Octet)
      (method : List Octet)
      (target : List Octet)
      (rt : t)
      (tag : t)
      (rest : List Octet)
      (ef : Equal (Option (List Octet)) (strip_prefix prefix target) (Some (List Octet) rest))
      (et : Equal t rt tag)
    : (r : List Octet)
      → (Equal (List Octet) rm method)
      → (Equal (List Octet) target (list_append Octet prefix r))
      → (And (Equal (List Octet) rest r) (Equal t rt tag)) =
  λr. λem. λeq. (strip_unique prefix target rest r ef eq, et)

theorem no_hit_here
      (t : Type)
      (rm : List Octet)
      (prefix : List Octet)
      (method : List Octet)
      (target : List Octet)
      (rt : t)
      (tag : t)
      (rest : List Octet)
      (hf : Equal
        Bool
        (hit_bool (list_eq Octet octet_eq rm method) (strip_prefix prefix target))
        False)
    : (r : List Octet)
      → (Equal (List Octet) rm method)
      → (Equal (List Octet) target (list_append Octet prefix r))
      → (And (Equal (List Octet) rest r) (Equal t rt tag)) =
  λr. λem. λeq. absurd (miss_of rm prefix method target hf r em eq)

theorem miss_absurd
      (rm : List Octet)
      (prefix : List Octet)
      (method : List Octet)
      (target : List Octet)
      (rest : List Octet)
      (es : Equal Bool (list_eq Octet octet_eq rm method) True)
      (ef : Equal (Option (List Octet)) (strip_prefix prefix target) (Some (List Octet) rest))
      (goal : Omega)
    : route_miss rm prefix method target → goal =
  λmiss. absurd (miss rest (octets_eq_sound rm method es) (strip_sound prefix target rest ef))

theorem path_here
      (t : Type)
      (prefix : List Octet)
      (target : List Octet)
      (rt : t)
      (tag : t)
      (q : List Octet)
      (rest : List Octet)
      (ef : Equal (Option (List Octet)) (strip_prefix prefix target) (Some (List Octet) q))
      (eq_rest : Equal (List Octet) q rest)
      (et : Equal t rt tag)
    : (r : List Octet)
      → (Equal (List Octet) target (list_append Octet prefix r))
      → (And (Equal (List Octet) rest r) (Equal t rt tag)) =
  λr.
    λeq.
      let same_rest =
        trans
          (List Octet)
          rest
          q
          r
          (sym (List Octet) q rest eq_rest)
          (strip_unique prefix target q r ef eq)
      in
        (same_rest, et)

theorem no_path_here
      (t : Type)
      (prefix : List Octet)
      (target : List Octet)
      (rt : t)
      (tag : t)
      (rest : List Octet)
      (en : Equal (Option (List Octet)) (strip_prefix prefix target) (None (List Octet)))
    : (r : List Octet)
      → (Equal (List Octet) target (list_append Octet prefix r))
      → (And (Equal (List Octet) rest r) (Equal t rt tag)) =
  λr. λeq. absurd (prefix_miss_of prefix target en r eq)

theorem prefix_absurd
      (prefix : List Octet)
      (target : List Octet)
      (q : List Octet)
      (ef : Equal (Option (List Octet)) (strip_prefix prefix target) (Some (List Octet) q))
      (goal : Omega)
    : prefix_miss prefix target → goal =
  λmiss. absurd (miss q (strip_sound prefix target q ef))

theorem ignore (a : Omega) (b : Omega) (y : b) : a → b = λx. y

theorem miss_of
      (rm : List Octet) (prefix : List Octet) (method : List Octet) (target : List Octet)
    : Equal Bool
        (hit_bool (list_eq Octet octet_eq rm method) (strip_prefix prefix target))
        False
      → route_miss rm prefix method target =
  λh.
    λr.
      λem.
        λet.
          absurd
            (J
              (λb _. Equal Bool (hit_bool b (Some (List Octet) r)) False)
              (J
                (λo _. Equal Bool (hit_bool (list_eq Octet octet_eq rm rm) o) False)
                (J
                  (λg _.
                    Equal
                      Bool
                      (hit_bool (list_eq Octet octet_eq rm rm) (strip_prefix prefix g))
                      False)
                  (J
                    (λm _.
                      Equal
                        Bool
                        (hit_bool (list_eq Octet octet_eq rm m) (strip_prefix prefix target))
                        False)
                    h
                    (sym (List Octet) rm method em))
                  et)
                (strip_complete prefix r))
              (octets_eq_self rm))

theorem hit_false_of_miss
      (rm : List Octet) (prefix : List Octet) (method : List Octet) (target : List Octet)
    : route_miss rm prefix method target
      → Equal Bool
        (hit_bool (list_eq Octet octet_eq rm method) (strip_prefix prefix target))
        False =
  λmiss.
    hit_split
      (list_eq Octet octet_eq rm method)
      (strip_prefix prefix target)
      (Equal
        Bool
        (hit_bool (list_eq Octet octet_eq rm method) (strip_prefix prefix target))
        False)
      (λes.
        λr.
          λef. absurd (miss r (octets_eq_sound rm method es) (strip_sound prefix target r ef)))
      (λhf. hf)

theorem hit_split
      (same : Bool) (found : Option (List Octet)) (goal : Omega)
    : ((Equal Bool same True)
        → (r : List Octet)
        → (Equal (Option (List Octet)) found (Some (List Octet) r))
        → goal)
      → ((Equal Bool (hit_bool same found) False) → goal)
      → goal =
  match same {
    True ↦
      match found {
        Some r ↦ λk1. λk2. k1 Proved r Refl;
        None ↦ λk1. λk2. k2 Proved
      };
    False ↦ λk1. λk2. k2 Proved
  }

theorem prefix_miss_of
      (prefix : List Octet) (target : List Octet)
    : Equal (Option (List Octet)) (strip_prefix prefix target) (None (List Octet))
      → prefix_miss prefix target =
  λen.
    λr.
      λet.
        absurd
          (J
            (λo _. Equal (Option (List Octet)) o (None (List Octet)))
            (J
              (λg _. Equal (Option (List Octet)) (strip_prefix prefix g) (None (List Octet)))
              en
              et)
            (strip_complete prefix r))

theorem strip_unique
      (prefix : List Octet) (target : List Octet) (q : List Octet) (r : List Octet)
    : Equal (Option (List Octet)) (strip_prefix prefix target) (Some (List Octet) q)
      → Equal (List Octet) target (list_append Octet prefix r)
      → Equal (List Octet) q r =
  λef.
    λeq.
      some_inj
        q
        r
        (trans
          (Option (List Octet))
          (Some (List Octet) q)
          (strip_prefix prefix target)
          (Some (List Octet) r)
          (sym (Option (List Octet)) (strip_prefix prefix target) (Some (List Octet) q) ef)
          (J
            (λg _. Equal (Option (List Octet)) (strip_prefix prefix g) (Some (List Octet) r))
            (strip_complete prefix r)
            (sym (List Octet) target (list_append Octet prefix r) eq)))

theorem matched_tag
      (t : Type)
      (rt : t)
      (tag : t)
      (q : List Octet)
      (rest : List Octet)
      (h : Equal (Lookup t) (Matched t rt q) (Matched t tag rest))
    : Equal t rt tag =
  cong
    (Lookup t)
    t
    (Matched t rt q)
    (Matched t tag rest)
    (λl.
      match l {
        Matched x _ ↦ x;
        NotAllowed _ _ _ ↦ rt;
        NoRoute ↦ rt
      })
    h

theorem matched_rest
      (t : Type)
      (rt : t)
      (tag : t)
      (q : List Octet)
      (rest : List Octet)
      (h : Equal (Lookup t) (Matched t rt q) (Matched t tag rest))
    : Equal (List Octet) q rest =
  cong
    (Lookup t)
    (List Octet)
    (Matched t rt q)
    (Matched t tag rest)
    (λl.
      match l {
        Matched _ y ↦ y;
        NotAllowed _ _ _ ↦ q;
        NoRoute ↦ q
      })
    h

theorem na_tag
      (t : Type)
      (rt : t)
      (tag : t)
      (q : List Octet)
      (rest : List Octet)
      (al : List (List Octet))
      (allowed : List (List Octet))
      (h : Equal (Lookup t) (NotAllowed t rt q al) (NotAllowed t tag rest allowed))
    : Equal t rt tag =
  cong
    (Lookup t)
    t
    (NotAllowed t rt q al)
    (NotAllowed t tag rest allowed)
    (λl.
      match l {
        Matched _ _ ↦ rt;
        NotAllowed x _ _ ↦ x;
        NoRoute ↦ rt
      })
    h

theorem na_rest
      (t : Type)
      (rt : t)
      (tag : t)
      (q : List Octet)
      (rest : List Octet)
      (al : List (List Octet))
      (allowed : List (List Octet))
      (h : Equal (Lookup t) (NotAllowed t rt q al) (NotAllowed t tag rest allowed))
    : Equal (List Octet) q rest =
  cong
    (Lookup t)
    (List Octet)
    (NotAllowed t rt q al)
    (NotAllowed t tag rest allowed)
    (λl.
      match l {
        Matched _ _ ↦ q;
        NotAllowed _ y _ ↦ y;
        NoRoute ↦ q
      })
    h

theorem na_allowed
      (t : Type)
      (rt : t)
      (tag : t)
      (q : List Octet)
      (rest : List Octet)
      (al : List (List Octet))
      (allowed : List (List Octet))
      (h : Equal (Lookup t) (NotAllowed t rt q al) (NotAllowed t tag rest allowed))
    : Equal (List (List Octet)) al allowed =
  cong
    (Lookup t)
    (List (List Octet))
    (NotAllowed t rt q al)
    (NotAllowed t tag rest allowed)
    (λl.
      match l {
        Matched _ _ ↦ al;
        NotAllowed _ _ z ↦ z;
        NoRoute ↦ al
      })
    h
```

The octet plumbing comes last. `octets_eq_sound` and `octets_eq_self` lift
Varint's `octet_eq_sound` and `octet_eq_self` to `list_eq` over octet lists.
`strip_sound` and `strip_complete` say that `strip_prefix prefix target`
returns `rest` exactly when the target is the prefix followed by `rest`.

```ken
theorem cons_eq
      (a : Type)
      (x : a)
      (y : a)
      (xs : List a)
      (ys : List a)
      (e1 : Equal a x y)
      (e2 : Equal (List a) xs ys)
    : Equal (List a) (Cons a x xs) (Cons a y ys) =
  J
    (λz _. Equal (List a) (Cons a x xs) (Cons a z ys))
    (cong (List a) (List a) xs ys (λw. Cons a x w) e2)
    e1

theorem guard_true
      (b : Bool) (s : Option (List Octet)) (rest : List Octet)
    : Equal (Option (List Octet)) (guard_opt b s) (Some (List Octet) rest) → Equal Bool b True =
  match b {
    True ↦ λh. Proved;
    False ↦ λh. absurd h
  }

theorem guard_take
      (b : Bool) (s : Option (List Octet)) (rest : List Octet)
    : Equal (Option (List Octet)) (guard_opt b s) (Some (List Octet) rest)
      → Equal (Option (List Octet)) s (Some (List Octet) rest) =
  match b {
    True ↦ λh. h;
    False ↦ λh. absurd h
  }

theorem some_inj
      (x : List Octet)
      (y : List Octet)
      (h : Equal (Option (List Octet)) (Some (List Octet) x) (Some (List Octet) y))
    : Equal (List Octet) x y =
  cong
    (Option (List Octet))
    (List Octet)
    (Some (List Octet) x)
    (Some (List Octet) y)
    (λo.
      match o {
        Some v ↦ v;
        None ↦ x
      })
    h

theorem octets_eq_sound
      (xs : List Octet)
    : (ys : List Octet)
      → Equal Bool (list_eq Octet octet_eq xs ys) True
      → Equal (List Octet) xs ys =
  match xs {
    Nil ↦
      λys.
        match ys {
          Nil ↦ λh. Proved;
          Cons _ _ ↦ λh. absurd h
        };
    Cons x more ↦
      λys.
        match ys {
          Nil ↦ λh. absurd h;
          Cons y later ↦
            λh.
              match octet_eq x y eqn : e {
                True ↦
                  cons_eq
                    Octet
                    x
                    y
                    more
                    later
                    (octet_eq_sound x y e)
                    (octets_eq_sound
                      more
                      later
                      (J
                        (λb _.
                          Equal
                            Bool
                            (match b {
                              True ↦ list_eq Octet octet_eq more later;
                              False ↦ False
                            })
                            True)
                        h
                        e));
                False ↦
                  absurd
                    (J
                      (λb _.
                        Equal
                          Bool
                          (match b {
                            True ↦ list_eq Octet octet_eq more later;
                            False ↦ False
                          })
                          True)
                      h
                      e)
              }
        }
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

theorem strip_sound
      (prefix : List Octet)
    : (target : List Octet)
      → (rest : List Octet)
      → Equal (Option (List Octet)) (strip_prefix prefix target) (Some (List Octet) rest)
      → Equal (List Octet) target (list_append Octet prefix rest) =
  match prefix {
    Nil ↦ λtarget. λrest. λh. some_inj target rest h;
    Cons x more ↦
      λtarget.
        match target {
          Nil ↦ λrest. λh. absurd h;
          Cons y later ↦
            λrest.
              λh.
                cons_eq
                  Octet
                  y
                  x
                  later
                  (list_append Octet more rest)
                  (sym
                    Octet
                    x
                    y
                    (octet_eq_sound
                      x
                      y
                      (guard_true (octet_eq x y) (strip_prefix more later) rest h)))
                  (strip_sound
                    more
                    later
                    rest
                    (guard_take (octet_eq x y) (strip_prefix more later) rest h))
        }
  }

theorem strip_complete
      (prefix : List Octet) (rest : List Octet)
    : Equal
        (Option (List Octet))
        (strip_prefix prefix (list_append Octet prefix rest))
        (Some (List Octet) rest) =
  match prefix {
    Nil ↦ Refl;
    Cons x more ↦
      J
        (λb _.
          Equal
            (Option (List Octet))
            (guard_opt b (strip_prefix more (list_append Octet more rest)))
            (Some (List Octet) rest))
        (strip_complete more rest)
        (sym Bool (octet_eq x x) True (octet_eq_self x))
  }
```

## 3. Using it

An application lists its routes with a tag type of its own and matches on
the answer. Each arm keeps the application's policy: which status to send,
and which checks the rest of the path must pass. A `NotAllowed` answer
still carries the first matching route's tag and rest, so a path the
application would refuse anyway can be refused before it reports a wrong
method.

```ken example
import Protocol.Encoding.Varint (Octet)

import Protocol.Http1.Message (Request)

import Protocol.Http1.Route (Route, Lookup, Matched, NotAllowed, NoRoute, lookup)

data Decision = Serve (List Octet) | WrongMethod (List (List Octet)) | Unknown

fn decide (t : Type) (routes : List (Route t)) (request : Request) : Decision =
  match lookup t routes request {
    Matched _ rest ↦ Serve rest;
    NotAllowed _ _ allowed ↦ WrongMethod allowed;
    NoRoute ↦ Unknown
  }
```

A proof about a dispatcher uses `matched_lookup` to show which handler a
request reaches, and `lookup_matched` to learn, from a `Matched` answer,
that the handler's route has the request's method and leads its target.
`not_allowed_lookup` and `lookup_not_allowed` do the same for a wrong
method.

## 4. Laws & proofs

`lookup_matched` and `matched_lookup` are `hit_matched` and
`route_matched` applied with the fallback `first_path` gives.
`hit_matched` inducts on the table. At each route, `pick_cases` splits the
route's test: if it passes, the answer is this route's `Matched`, its tag
and rest are fixed by the constructor projections, and `strip_unique`
makes any other decomposition of the target agree; if it fails,
`miss_of` gives `route_miss` and the induction hypothesis handles the rest
of the table. At the end of the table the fallback would have to be
`Matched`, which `never_matched` rules out. `route_matched` runs the same
induction forward with `match_step`, using `octets_eq_sound` and
`strip_sound` to read a passing test back as the propositions.

`lookup_not_allowed` first uses `hit_na`: since `first_hit` only produces
`NotAllowed` by returning its fallback, every route fails its test, which
gives `all_miss`, and the fallback is the answer. `path_na` then inducts
on the table through `first_path`, with `na_cases` splitting each prefix
test, to give `path_first` and the allowed list. `not_allowed_lookup`
composes `skip_hits`, which walks past every route by `hit_false_of_miss`
and `pick_skip`, with `path_found`, which reaches the first prefix match by
`path_step`.

`octets_eq_sound` and `octets_eq_self` follow `list_eq` one octet at a
time; each rewrites the head comparison with `J` because `list_eq` matches
on that comparison's result. `strip_complete` shows that `strip_prefix`
takes a prefix back off `list_append` of that prefix, by `octet_eq_self` at
each octet. `strip_sound` shows the converse by `octet_eq_sound` at each
octet.

## 5. Design notes

Matching is raw octet prefix matching, not longest-prefix or path-segment
matching. The first route in table order wins, so an application that wants
a longer prefix to take priority lists it first. Prefix matching is what
both clients needed, and it is the matching whose laws can be stated
exactly; a segment-aware router can be built on top of it.

The package does not split a query or fragment off the target, decode
percent escapes, or normalize the path. `file_service` treats `?` as an
ordinary file-name octet, so splitting in the package would change what it
serves. `kv_service` refuses `?` and `#` in its keys itself. Each
application keeps that policy.

`NotAllowed` carries the tag and rest of the first prefix match rather
than only the allowed methods. An application with its own path checks can
then refuse a bad path the same way whatever the method, and report a
wrong method only for a path it would otherwise serve.

`allowed` is a list in table order, duplicates kept, because that is what
`allowed_methods` computes and what the law pins exactly. An application
that renders an `Allow` field removes duplicates there.

Method comparison does not fold case. HTTP methods are case-sensitive, so
`get` is not `GET`; a request for `get` on a `GET` route gets `NotAllowed`.

## 6. References

- **Ken specification** —
  [HTTP/1.1 message framing](../../../../spec/50-stdlib/75-http1-message-framing.md)
  — §2: routes, lookup, the law propositions and the four completion laws.
- **Request provider** —
  [HTTP/1.1 message framing](Message.ken.md)
  — `Request` and `MkRequest`.
- **Octet provider** —
  [Unsigned varints](../Encoding/Varint.ken.md)
  — `Octet`, `octet_eq`, `octet_eq_self` and `octet_eq_sound`.
- **Comparison provider** —
  [Structural comparison](../../Core/Logic/Compare.ken.md)
  — `list_eq`.
- **Conjunction provider** —
  [Conjunction](../../Core/Logic/Conjunction.ken.md)
  — `And`.
- **Collections provider** —
  [Derived collections](../../Data/Collections/Derived.ken.md)
  — `list_append`.
- **Transport provider** —
  [Transport](../../Core/Logic/Transport.ken.md)
  — `cong`, `sym` and `trans`.

## 7. Trust & derivation

1. **Public API.** `Route` with `MkRoute`; `Lookup` with `Matched`,
   `NotAllowed` and `NoRoute`; the operations `lookup`, `lookup_at` and
   `allowed_methods`; the law propositions `route_miss`, `prefix_miss`,
   `first_route`, `all_miss` and `path_first`; and four checked laws,
   `lookup_matched`, `matched_lookup`, `lookup_not_allowed` and
   `not_allowed_lookup`. The walk and every proof step are private.
2. **Derivation.** `List`, `Option`, `Bool` and Varint's `Octet` are
   existing carriers. Lookup is structural recursion on the table, and
   `strip_prefix` is structural recursion on the prefix. The proofs use
   `Refl`, `Proved`, `J`, `absurd`, `cong`, `sym`, `trans` and Varint's
   two octet-equality laws.
3. **Trusted-base delta.** Zero: all four laws have checked proof bodies,
   and the package adds no `Axiom`, postulate, primitive or foreign
   operation. Inherited trust from the prelude and the providers stays
   distinct from local trust.
4. **Validation.** The `cat_protocol_http1_route` package test compares
   exact trusted identity sets across the package load and its clients,
   applies the four laws at open arguments, and evaluates the §2.3 routing
   probes against independent expected answers. The `kv_service` and
   `file_service` CLI tests observe the two applications' answers for
   routed, wrong-method and unknown paths over a socket. None of these is
   official conformance-runner execution or CI.
