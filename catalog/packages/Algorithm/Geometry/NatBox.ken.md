# Closed boxes over natural coordinates

Points and axis-aligned boxes over `Nat` have total, exact membership and
geometry operations. Six box-and-distance laws, ten structural
commutativity, associativity, absorption, idempotence and distribution laws,
six metric laws, two corner-membership laws, seven corner-wise containment
laws, eight inclusion-order laws, three area laws, column-split and row-split
area laws, a hull-intersection area bound, an area translation law, and three
point-box laws carry kernel-checked generic proofs.

## Contents

1. [Motivation](#1-motivation)
2. [Definition](#2-definition)
3. [Using it](#3-using-it)
4. [Laws & proofs](#4-laws--proofs)
5. [Design notes](#5-design-notes)
6. [References](#6-references)
7. [Trust & derivation](#7-trust--derivation)

## 1. Motivation

A closed box stores two corners. Each coordinate is a natural number, so
membership is two inclusive comparisons per axis. Inverting either pair of
bounds represents an empty box without making operations partial or equating
all empty boxes structurally. The corners remain observable even when the
point set is empty.

## 2. Definition

The two constructors are exported separately from their carrier types so a
client can build a point and a box. Five original operations and six
box-and-distance laws lead the definition; ten structural commutativity,
associativity, absorption, idempotence and distribution laws follow
intersection and hull, ahead of the six metric laws. The two corner-membership
laws follow the six metric laws, and `contains_point_box` and
`contains_point_box_equal` follow them. The corner-wise `inside` operation
and its seven laws come next, then the eight
inclusion-order laws, followed by `area`, its three laws, `area_point_box`,
`area_positive_contains_lo_corner`, `area_split_x`, `area_split_y`,
`area_hull_intersect_bound`, `area::translate` and `contains::translate`.
Per-axis proof helpers and distance helpers stay private.

Intersection takes coordinatewise maximum lower and minimum upper bounds;
hull takes the opposite bounds. Distance adds two saturated absolute
coordinate differences. `inside b c` compares both corners of `b` with
those of `c`, even if `b` is inverted and has no points. `area` multiplies
the two inclusive spans, with saturating subtraction giving zero on either
inverted axis. Every proof body below is the checked general construction,
not a finite seed in place of a proof.

```ken
import Core.Logic.Conjunction (And, and_intro, and_fst, and_snd)

import Core.Classes.LawfulClasses (IsTrue, leq_nat, bool_and)

import Data.Numeric.Nat.Arithmetic (add, mul, mul_add_distrib_l, mul_add_distrib_r)

import Data.Numeric.Nat.Order
  (min,
    max,
    sub,
    leq_nat_add_left_bound,
    leq_nat_add_right_bound,
    leq_nat_weaken_right,
    leq_nat_mul_right_mono,
    mul_sub_distrib_l)

import Core.Logic.Transport (cong, sym, trans)

pub data Point = MkPoint Nat Nat

export MkPoint

pub data Box = MkBox Point Point

export MkBox

pub fn axis_contains (lo : Nat) (hi : Nat) (x : Nat) : Bool =
  bool_and (leq_nat lo x) (leq_nat x hi)

pub fn contains (b : Box) (p : Point) : Bool =
  match b {
    MkBox lo hi ↦
      match lo {
        MkPoint lx ly ↦
          match hi {
            MkPoint hx hy ↦
              match p {
                MkPoint px py ↦ bool_and (axis_contains lx hx px) (axis_contains ly hy py)
              }
          }
      }
  }

pub fn intersect (b : Box) (c : Box) : Box =
  match b {
    MkBox blo bhi ↦
      match c {
        MkBox clo chi ↦
          match blo {
            MkPoint blx bly ↦
              match bhi {
                MkPoint bhx bhy ↦
                  match clo {
                    MkPoint clx cly ↦
                      match chi {
                        MkPoint chx chy ↦
                          MkBox
                            (MkPoint (max blx clx) (max bly cly))
                            (MkPoint (min bhx chx) (min bhy chy))
                      }
                  }
              }
          }
      }
  }

pub fn hull (b : Box) (c : Box) : Box =
  match b {
    MkBox blo bhi ↦
      match c {
        MkBox clo chi ↦
          match blo {
            MkPoint blx bly ↦
              match bhi {
                MkPoint bhx bhy ↦
                  match clo {
                    MkPoint clx cly ↦
                      match chi {
                        MkPoint chx chy ↦
                          MkBox
                            (MkPoint (min blx clx) (min bly cly))
                            (MkPoint (max bhx chx) (max bhy chy))
                      }
                  }
              }
          }
      }
  }

pub fn manhattan (p : Point) (q : Point) : Nat =
  match p {
    MkPoint px py ↦
      match q {
        MkPoint qx qy ↦ add (axis_distance px qx) (axis_distance py qy)
      }
  }

pub theorem intersect_sound
      (b : Box) (c : Box) (p : Point)
    : IsTrue (contains (intersect b c) p)
      → And (IsTrue (contains b p)) (IsTrue (contains c p)) =
  match b {
    MkBox blo bhi ↦
      match c {
        MkBox clo chi ↦
          match blo {
            MkPoint blx bly ↦
              match bhi {
                MkPoint bhx bhy ↦
                  match clo {
                    MkPoint clx cly ↦
                      match chi {
                        MkPoint chx chy ↦
                          match p {
                            MkPoint px py ↦
                              λh.
                                and_intro
                                  (IsTrue
                                    (bool_and
                                      (axis_contains blx bhx px)
                                      (axis_contains bly bhy py)))
                                  (IsTrue
                                    (bool_and
                                      (axis_contains clx chx px)
                                      (axis_contains cly chy py)))
                                  ((proof intro for bool_and)
                                    (axis_contains blx bhx px)
                                    (axis_contains bly bhy py)
                                    (and_fst
                                      (IsTrue (axis_contains blx bhx px))
                                      (IsTrue (axis_contains clx chx px))
                                      (axis_meet_sound
                                        blx
                                        bhx
                                        clx
                                        chx
                                        px
                                        ((proof left for bool_and)
                                          (axis_contains (max blx clx) (min bhx chx) px)
                                          (axis_contains (max bly cly) (min bhy chy) py)
                                          h)))
                                    (and_fst
                                      (IsTrue (axis_contains bly bhy py))
                                      (IsTrue (axis_contains cly chy py))
                                      (axis_meet_sound
                                        bly
                                        bhy
                                        cly
                                        chy
                                        py
                                        ((proof right for bool_and)
                                          (axis_contains (max blx clx) (min bhx chx) px)
                                          (axis_contains (max bly cly) (min bhy chy) py)
                                          h))))
                                  ((proof intro for bool_and)
                                    (axis_contains clx chx px)
                                    (axis_contains cly chy py)
                                    (and_snd
                                      (IsTrue (axis_contains blx bhx px))
                                      (IsTrue (axis_contains clx chx px))
                                      (axis_meet_sound
                                        blx
                                        bhx
                                        clx
                                        chx
                                        px
                                        ((proof left for bool_and)
                                          (axis_contains (max blx clx) (min bhx chx) px)
                                          (axis_contains (max bly cly) (min bhy chy) py)
                                          h)))
                                    (and_snd
                                      (IsTrue (axis_contains bly bhy py))
                                      (IsTrue (axis_contains cly chy py))
                                      (axis_meet_sound
                                        bly
                                        bhy
                                        cly
                                        chy
                                        py
                                        ((proof right for bool_and)
                                          (axis_contains (max blx clx) (min bhx chx) px)
                                          (axis_contains (max bly cly) (min bhy chy) py)
                                          h))))
                          }
                      }
                  }
              }
          }
      }
  }

pub theorem intersect_complete
      (b : Box) (c : Box) (p : Point)
    : IsTrue (contains b p) → IsTrue (contains c p) → IsTrue (contains (intersect b c) p) =
  match b {
    MkBox blo bhi ↦
      match c {
        MkBox clo chi ↦
          match blo {
            MkPoint blx bly ↦
              match bhi {
                MkPoint bhx bhy ↦
                  match clo {
                    MkPoint clx cly ↦
                      match chi {
                        MkPoint chx chy ↦
                          match p {
                            MkPoint px py ↦
                              λhb.
                                λhc.
                                  (proof intro for bool_and)
                                    (axis_contains (max blx clx) (min bhx chx) px)
                                    (axis_contains (max bly cly) (min bhy chy) py)
                                    (axis_meet_complete
                                      blx
                                      bhx
                                      clx
                                      chx
                                      px
                                      ((proof left for bool_and)
                                        (axis_contains blx bhx px)
                                        (axis_contains bly bhy py)
                                        hb)
                                      ((proof left for bool_and)
                                        (axis_contains clx chx px)
                                        (axis_contains cly chy py)
                                        hc))
                                    (axis_meet_complete
                                      bly
                                      bhy
                                      cly
                                      chy
                                      py
                                      ((proof right for bool_and)
                                        (axis_contains blx bhx px)
                                        (axis_contains bly bhy py)
                                        hb)
                                      ((proof right for bool_and)
                                        (axis_contains clx chx px)
                                        (axis_contains cly chy py)
                                        hc))
                          }
                      }
                  }
              }
          }
      }
  }

pub theorem hull_contains_left
      (b : Box) (c : Box) (p : Point)
    : IsTrue (contains b p) → IsTrue (contains (hull b c) p) =
  match b {
    MkBox blo bhi ↦
      match c {
        MkBox clo chi ↦
          match blo {
            MkPoint blx bly ↦
              match bhi {
                MkPoint bhx bhy ↦
                  match clo {
                    MkPoint clx cly ↦
                      match chi {
                        MkPoint chx chy ↦
                          match p {
                            MkPoint px py ↦
                              λhb.
                                (proof intro for bool_and)
                                  (axis_contains (min blx clx) (max bhx chx) px)
                                  (axis_contains (min bly cly) (max bhy chy) py)
                                  (axis_join_left
                                    blx
                                    bhx
                                    clx
                                    chx
                                    px
                                    ((proof left for bool_and)
                                      (axis_contains blx bhx px)
                                      (axis_contains bly bhy py)
                                      hb))
                                  (axis_join_left
                                    bly
                                    bhy
                                    cly
                                    chy
                                    py
                                    ((proof right for bool_and)
                                      (axis_contains blx bhx px)
                                      (axis_contains bly bhy py)
                                      hb))
                          }
                      }
                  }
              }
          }
      }
  }

pub theorem hull_contains_right
      (b : Box) (c : Box) (p : Point)
    : IsTrue (contains c p) → IsTrue (contains (hull b c) p) =
  match b {
    MkBox blo bhi ↦
      match c {
        MkBox clo chi ↦
          match blo {
            MkPoint blx bly ↦
              match bhi {
                MkPoint bhx bhy ↦
                  match clo {
                    MkPoint clx cly ↦
                      match chi {
                        MkPoint chx chy ↦
                          match p {
                            MkPoint px py ↦
                              λhc.
                                (proof intro for bool_and)
                                  (axis_contains (min blx clx) (max bhx chx) px)
                                  (axis_contains (min bly cly) (max bhy chy) py)
                                  (axis_join_right
                                    blx
                                    bhx
                                    clx
                                    chx
                                    px
                                    ((proof left for bool_and)
                                      (axis_contains clx chx px)
                                      (axis_contains cly chy py)
                                      hc))
                                  (axis_join_right
                                    bly
                                    bhy
                                    cly
                                    chy
                                    py
                                    ((proof right for bool_and)
                                      (axis_contains clx chx px)
                                      (axis_contains cly chy py)
                                      hc))
                          }
                      }
                  }
              }
          }
      }
  }

pub theorem intersect_comm (b : Box) (c : Box) : Equal Box (intersect b c) (intersect c b) =
  match b {
    MkBox blo bhi ↦
      match c {
        MkBox clo chi ↦
          match blo {
            MkPoint blx bly ↦
              match bhi {
                MkPoint bhx bhy ↦
                  match clo {
                    MkPoint clx cly ↦
                      match chi {
                        MkPoint chx chy ↦
                          box_equal
                            (MkPoint (max blx clx) (max bly cly))
                            (MkPoint (max clx blx) (max cly bly))
                            (MkPoint (min bhx chx) (min bhy chy))
                            (MkPoint (min chx bhx) (min chy bhy))
                            (point_equal
                              (max blx clx)
                              (max clx blx)
                              (max bly cly)
                              (max cly bly)
                              ((proof comm for max) blx clx)
                              ((proof comm for max) bly cly))
                            (point_equal
                              (min bhx chx)
                              (min chx bhx)
                              (min bhy chy)
                              (min chy bhy)
                              ((proof comm for min) bhx chx)
                              ((proof comm for min) bhy chy))
                      }
                  }
              }
          }
      }
  }

pub theorem hull_comm (b : Box) (c : Box) : Equal Box (hull b c) (hull c b) =
  match b {
    MkBox blo bhi ↦
      match c {
        MkBox clo chi ↦
          match blo {
            MkPoint blx bly ↦
              match bhi {
                MkPoint bhx bhy ↦
                  match clo {
                    MkPoint clx cly ↦
                      match chi {
                        MkPoint chx chy ↦
                          box_equal
                            (MkPoint (min blx clx) (min bly cly))
                            (MkPoint (min clx blx) (min cly bly))
                            (MkPoint (max bhx chx) (max bhy chy))
                            (MkPoint (max chx bhx) (max chy bhy))
                            (point_equal
                              (min blx clx)
                              (min clx blx)
                              (min bly cly)
                              (min cly bly)
                              ((proof comm for min) blx clx)
                              ((proof comm for min) bly cly))
                            (point_equal
                              (max bhx chx)
                              (max chx bhx)
                              (max bhy chy)
                              (max chy bhy)
                              ((proof comm for max) bhx chx)
                              ((proof comm for max) bhy chy))
                      }
                  }
              }
          }
      }
  }

pub theorem intersect_assoc
      (a : Box) (b : Box) (c : Box)
    : Equal Box (intersect (intersect a b) c) (intersect a (intersect b c)) =
  match a {
    MkBox alo ahi ↦
      match b {
        MkBox blo bhi ↦
          match c {
            MkBox clo chi ↦
              match alo {
                MkPoint alx aly ↦
                  match ahi {
                    MkPoint ahx ahy ↦
                      match blo {
                        MkPoint blx bly ↦
                          match bhi {
                            MkPoint bhx bhy ↦
                              match clo {
                                MkPoint clx cly ↦
                                  match chi {
                                    MkPoint chx chy ↦
                                      box_equal
                                        (MkPoint
                                          (max (max alx blx) clx)
                                          (max (max aly bly) cly))
                                        (MkPoint
                                          (max alx (max blx clx))
                                          (max aly (max bly cly)))
                                        (MkPoint
                                          (min (min ahx bhx) chx)
                                          (min (min ahy bhy) chy))
                                        (MkPoint
                                          (min ahx (min bhx chx))
                                          (min ahy (min bhy chy)))
                                        (point_equal
                                          (max (max alx blx) clx)
                                          (max alx (max blx clx))
                                          (max (max aly bly) cly)
                                          (max aly (max bly cly))
                                          ((proof assoc for max) alx blx clx)
                                          ((proof assoc for max) aly bly cly))
                                        (point_equal
                                          (min (min ahx bhx) chx)
                                          (min ahx (min bhx chx))
                                          (min (min ahy bhy) chy)
                                          (min ahy (min bhy chy))
                                          ((proof assoc for min) ahx bhx chx)
                                          ((proof assoc for min) ahy bhy chy))
                                  }
                              }
                          }
                      }
                  }
              }
          }
      }
  }

pub theorem hull_assoc
      (a : Box) (b : Box) (c : Box)
    : Equal Box (hull (hull a b) c) (hull a (hull b c)) =
  match a {
    MkBox alo ahi ↦
      match b {
        MkBox blo bhi ↦
          match c {
            MkBox clo chi ↦
              match alo {
                MkPoint alx aly ↦
                  match ahi {
                    MkPoint ahx ahy ↦
                      match blo {
                        MkPoint blx bly ↦
                          match bhi {
                            MkPoint bhx bhy ↦
                              match clo {
                                MkPoint clx cly ↦
                                  match chi {
                                    MkPoint chx chy ↦
                                      box_equal
                                        (MkPoint
                                          (min (min alx blx) clx)
                                          (min (min aly bly) cly))
                                        (MkPoint
                                          (min alx (min blx clx))
                                          (min aly (min bly cly)))
                                        (MkPoint
                                          (max (max ahx bhx) chx)
                                          (max (max ahy bhy) chy))
                                        (MkPoint
                                          (max ahx (max bhx chx))
                                          (max ahy (max bhy chy)))
                                        (point_equal
                                          (min (min alx blx) clx)
                                          (min alx (min blx clx))
                                          (min (min aly bly) cly)
                                          (min aly (min bly cly))
                                          ((proof assoc for min) alx blx clx)
                                          ((proof assoc for min) aly bly cly))
                                        (point_equal
                                          (max (max ahx bhx) chx)
                                          (max ahx (max bhx chx))
                                          (max (max ahy bhy) chy)
                                          (max ahy (max bhy chy))
                                          ((proof assoc for max) ahx bhx chx)
                                          ((proof assoc for max) ahy bhy chy))
                                  }
                              }
                          }
                      }
                  }
              }
          }
      }
  }

pub theorem intersect_hull_absorb (a : Box) (b : Box) : Equal Box (intersect a (hull a b)) a =
  match a {
    MkBox alo ahi ↦
      match b {
        MkBox blo bhi ↦
          match alo {
            MkPoint alx aly ↦
              match ahi {
                MkPoint ahx ahy ↦
                  match blo {
                    MkPoint blx bly ↦
                      match bhi {
                        MkPoint bhx bhy ↦
                          box_equal
                            (MkPoint (max alx (min alx blx)) (max aly (min aly bly)))
                            (MkPoint alx aly)
                            (MkPoint (min ahx (max ahx bhx)) (min ahy (max ahy bhy)))
                            (MkPoint ahx ahy)
                            (point_equal
                              (max alx (min alx blx))
                              alx
                              (max aly (min aly bly))
                              aly
                              ((proof absorb for max) alx blx)
                              ((proof absorb for max) aly bly))
                            (point_equal
                              (min ahx (max ahx bhx))
                              ahx
                              (min ahy (max ahy bhy))
                              ahy
                              ((proof absorb for min) ahx bhx)
                              ((proof absorb for min) ahy bhy))
                      }
                  }
              }
          }
      }
  }

pub theorem hull_intersect_absorb (a : Box) (b : Box) : Equal Box (hull a (intersect a b)) a =
  match a {
    MkBox alo ahi ↦
      match b {
        MkBox blo bhi ↦
          match alo {
            MkPoint alx aly ↦
              match ahi {
                MkPoint ahx ahy ↦
                  match blo {
                    MkPoint blx bly ↦
                      match bhi {
                        MkPoint bhx bhy ↦
                          box_equal
                            (MkPoint (min alx (max alx blx)) (min aly (max aly bly)))
                            (MkPoint alx aly)
                            (MkPoint (max ahx (min ahx bhx)) (max ahy (min ahy bhy)))
                            (MkPoint ahx ahy)
                            (point_equal
                              (min alx (max alx blx))
                              alx
                              (min aly (max aly bly))
                              aly
                              ((proof absorb for min) alx blx)
                              ((proof absorb for min) aly bly))
                            (point_equal
                              (max ahx (min ahx bhx))
                              ahx
                              (max ahy (min ahy bhy))
                              ahy
                              ((proof absorb for max) ahx bhx)
                              ((proof absorb for max) ahy bhy))
                      }
                  }
              }
          }
      }
  }

pub theorem intersect_idempotent (b : Box) : Equal Box (intersect b b) b =
  trans
    Box
    (intersect b b)
    (intersect b (hull b (intersect b b)))
    b
    (cong
      Box
      Box
      b
      (hull b (intersect b b))
      (intersect b)
      (sym Box (hull b (intersect b b)) b (hull_intersect_absorb b b)))
    (intersect_hull_absorb b (intersect b b))

pub theorem hull_idempotent (b : Box) : Equal Box (hull b b) b =
  trans
    Box
    (hull b b)
    (hull b (intersect b (hull b b)))
    b
    (cong
      Box
      Box
      b
      (intersect b (hull b b))
      (hull b)
      (sym Box (intersect b (hull b b)) b (intersect_hull_absorb b b)))
    (hull_intersect_absorb b (hull b b))

pub theorem intersect_hull_distrib
      (a : Box) (b : Box) (c : Box)
    : Equal Box (intersect a (hull b c)) (hull (intersect a b) (intersect a c)) =
  match a {
    MkBox alo ahi ↦
      match b {
        MkBox blo bhi ↦
          match c {
            MkBox clo chi ↦
              match alo {
                MkPoint alx aly ↦
                  match ahi {
                    MkPoint ahx ahy ↦
                      match blo {
                        MkPoint blx bly ↦
                          match bhi {
                            MkPoint bhx bhy ↦
                              match clo {
                                MkPoint clx cly ↦
                                  match chi {
                                    MkPoint chx chy ↦
                                      box_equal
                                        (MkPoint
                                          (max alx (min blx clx))
                                          (max aly (min bly cly)))
                                        (MkPoint
                                          (min (max alx blx) (max alx clx))
                                          (min (max aly bly) (max aly cly)))
                                        (MkPoint
                                          (min ahx (max bhx chx))
                                          (min ahy (max bhy chy)))
                                        (MkPoint
                                          (max (min ahx bhx) (min ahx chx))
                                          (max (min ahy bhy) (min ahy chy)))
                                        (point_equal
                                          (max alx (min blx clx))
                                          (min (max alx blx) (max alx clx))
                                          (max aly (min bly cly))
                                          (min (max aly bly) (max aly cly))
                                          ((proof distrib for max) alx blx clx)
                                          ((proof distrib for max) aly bly cly))
                                        (point_equal
                                          (min ahx (max bhx chx))
                                          (max (min ahx bhx) (min ahx chx))
                                          (min ahy (max bhy chy))
                                          (max (min ahy bhy) (min ahy chy))
                                          ((proof distrib for min) ahx bhx chx)
                                          ((proof distrib for min) ahy bhy chy))
                                  }
                              }
                          }
                      }
                  }
              }
          }
      }
  }

pub theorem hull_intersect_distrib
      (a : Box) (b : Box) (c : Box)
    : Equal Box (hull a (intersect b c)) (intersect (hull a b) (hull a c)) =
  match a {
    MkBox alo ahi ↦
      match b {
        MkBox blo bhi ↦
          match c {
            MkBox clo chi ↦
              match alo {
                MkPoint alx aly ↦
                  match ahi {
                    MkPoint ahx ahy ↦
                      match blo {
                        MkPoint blx bly ↦
                          match bhi {
                            MkPoint bhx bhy ↦
                              match clo {
                                MkPoint clx cly ↦
                                  match chi {
                                    MkPoint chx chy ↦
                                      box_equal
                                        (MkPoint
                                          (min alx (max blx clx))
                                          (min aly (max bly cly)))
                                        (MkPoint
                                          (max (min alx blx) (min alx clx))
                                          (max (min aly bly) (min aly cly)))
                                        (MkPoint
                                          (max ahx (min bhx chx))
                                          (max ahy (min bhy chy)))
                                        (MkPoint
                                          (min (max ahx bhx) (max ahx chx))
                                          (min (max ahy bhy) (max ahy chy)))
                                        (point_equal
                                          (min alx (max blx clx))
                                          (max (min alx blx) (min alx clx))
                                          (min aly (max bly cly))
                                          (max (min aly bly) (min aly cly))
                                          ((proof distrib for min) alx blx clx)
                                          ((proof distrib for min) aly bly cly))
                                        (point_equal
                                          (max ahx (min bhx chx))
                                          (min (max ahx bhx) (max ahx chx))
                                          (max ahy (min bhy chy))
                                          (min (max ahy bhy) (max ahy chy))
                                          ((proof distrib for max) ahx bhx chx)
                                          ((proof distrib for max) ahy bhy chy))
                                  }
                              }
                          }
                      }
                  }
              }
          }
      }
  }

pub theorem manhattan_symm (p : Point) (q : Point) : Equal Nat (manhattan p q) (manhattan q p) =
  match p {
    MkPoint px py ↦
      match q {
        MkPoint qx qy ↦
          trans
            Nat
            (add (axis_distance px qx) (axis_distance py qy))
            (add (axis_distance qx px) (axis_distance py qy))
            (add (axis_distance qx px) (axis_distance qy py))
            (cong
              Nat
              Nat
              (axis_distance px qx)
              (axis_distance qx px)
              (add_right (axis_distance py qy))
              (axis_distance_symm px qx))
            (cong
              Nat
              Nat
              (axis_distance py qy)
              (axis_distance qy py)
              (add (axis_distance qx px))
              (axis_distance_symm py qy))
      }
  }

pub theorem manhattan_self (p : Point) : Equal Nat (manhattan p p) Zero =
  match p {
    MkPoint px py ↦
      add_zero_zero
        (axis_distance px px)
        (axis_distance py py)
        (axis_distance_self px)
        (axis_distance_self py)
  }

fn axis_distance (a : Nat) (b : Nat) : Nat = add (sub a b) (sub b a)

theorem axis_meet_sound
      (l1 : Nat) (h1 : Nat) (l2 : Nat) (h2 : Nat) (x : Nat)
    : IsTrue (axis_contains (max l1 l2) (min h1 h2) x)
      → And (IsTrue (axis_contains l1 h1 x)) (IsTrue (axis_contains l2 h2 x)) =
  λh.
    and_intro
      (IsTrue (axis_contains l1 h1 x))
      (IsTrue (axis_contains l2 h2 x))
      ((proof intro for bool_and)
        (leq_nat l1 x)
        (leq_nat x h1)
        ((proof trans for leq_nat)
          l1
          (max l1 l2)
          x
          ((proof left_leq for max) l1 l2)
          ((proof left for bool_and) (leq_nat (max l1 l2) x) (leq_nat x (min h1 h2)) h))
        ((proof trans for leq_nat)
          x
          (min h1 h2)
          h1
          ((proof right for bool_and) (leq_nat (max l1 l2) x) (leq_nat x (min h1 h2)) h)
          ((proof leq_left for min) h1 h2)))
      ((proof intro for bool_and)
        (leq_nat l2 x)
        (leq_nat x h2)
        ((proof trans for leq_nat)
          l2
          (max l1 l2)
          x
          ((proof right_leq for max) l1 l2)
          ((proof left for bool_and) (leq_nat (max l1 l2) x) (leq_nat x (min h1 h2)) h))
        ((proof trans for leq_nat)
          x
          (min h1 h2)
          h2
          ((proof right for bool_and) (leq_nat (max l1 l2) x) (leq_nat x (min h1 h2)) h)
          ((proof leq_right for min) h1 h2)))

theorem axis_meet_complete
      (l1 : Nat) (h1 : Nat) (l2 : Nat) (h2 : Nat) (x : Nat)
    : IsTrue (axis_contains l1 h1 x)
      → IsTrue (axis_contains l2 h2 x)
      → IsTrue (axis_contains (max l1 l2) (min h1 h2) x) =
  λa.
    λb.
      (proof intro for bool_and)
        (leq_nat (max l1 l2) x)
        (leq_nat x (min h1 h2))
        ((proof least for max)
          x
          l1
          l2
          ((proof left for bool_and) (leq_nat l1 x) (leq_nat x h1) a)
          ((proof left for bool_and) (leq_nat l2 x) (leq_nat x h2) b))
        ((proof greatest for min)
          x
          h1
          h2
          ((proof right for bool_and) (leq_nat l1 x) (leq_nat x h1) a)
          ((proof right for bool_and) (leq_nat l2 x) (leq_nat x h2) b))

theorem axis_join_left
      (l1 : Nat) (h1 : Nat) (l2 : Nat) (h2 : Nat) (x : Nat)
    : IsTrue (axis_contains l1 h1 x) → IsTrue (axis_contains (min l1 l2) (max h1 h2) x) =
  λa.
    (proof intro for bool_and)
      (leq_nat (min l1 l2) x)
      (leq_nat x (max h1 h2))
      ((proof trans for leq_nat)
        (min l1 l2)
        l1
        x
        ((proof leq_left for min) l1 l2)
        ((proof left for bool_and) (leq_nat l1 x) (leq_nat x h1) a))
      ((proof trans for leq_nat)
        x
        h1
        (max h1 h2)
        ((proof right for bool_and) (leq_nat l1 x) (leq_nat x h1) a)
        ((proof left_leq for max) h1 h2))

theorem axis_join_right
      (l1 : Nat) (h1 : Nat) (l2 : Nat) (h2 : Nat) (x : Nat)
    : IsTrue (axis_contains l2 h2 x) → IsTrue (axis_contains (min l1 l2) (max h1 h2) x) =
  λa.
    (proof intro for bool_and)
      (leq_nat (min l1 l2) x)
      (leq_nat x (max h1 h2))
      ((proof trans for leq_nat)
        (min l1 l2)
        l2
        x
        ((proof leq_right for min) l1 l2)
        ((proof left for bool_and) (leq_nat l2 x) (leq_nat x h2) a))
      ((proof trans for leq_nat)
        x
        h2
        (max h1 h2)
        ((proof right for bool_and) (leq_nat l2 x) (leq_nat x h2) a)
        ((proof right_leq for max) h1 h2))

fn add_right (y : Nat) (x : Nat) : Nat = add x y

theorem axis_distance_symm
      (a : Nat) (b : Nat)
    : Equal Nat (axis_distance a b) (axis_distance b a) =
  (proof comm for add) (sub a b) (sub b a)

theorem add_zero_zero
      (x : Nat) (y : Nat)
    : Equal Nat x Zero → Equal Nat y Zero → Equal Nat (add x y) Zero =
  λhx.
    λhy.
      trans
        Nat
        (add x y)
        (add Zero y)
        Zero
        (cong Nat Nat x Zero (add_right y) hx)
        (trans Nat (add Zero y) y Zero ((proof zero_l for add) y) hy)

theorem axis_distance_self (a : Nat) : Equal Nat (axis_distance a a) Zero =
  add_zero_zero
    (sub a a)
    (sub a a)
    ((proof self_is_zero for sub) a)
    ((proof self_is_zero for sub) a)
```

The metric extension uses saturating natural subtraction on each axis.
The triangle bound holds for every intermediate point, including a
strictly longer detour. Zero distance gives equality of both coordinates.
Two points contained in `MkBox lo hi` are at most `manhattan lo hi` apart;
an inverted box contains no point, so that bound needs no validity
premise. Moving both points by the same offsets leaves the distance unchanged
because each axis's two saturated differences cancel the shared offset.
The six public metric laws are supported by private per-axis proofs. No
additional numerical carrier or trusted arithmetic operation is needed.

```ken
pub theorem manhattan_triangle
      (p : Point) (q : Point) (r : Point)
    : IsTrue (leq_nat (manhattan p r) (add (manhattan p q) (manhattan q r))) =
  match p {
    MkPoint px py ↦
      match q {
        MkPoint qx qy ↦
          match r {
            MkPoint rx ry ↦
              let
                direct_distance : Nat = add (axis_distance px rx) (axis_distance py ry);
                axis_bounds : Nat =
                  add
                    (add (axis_distance px qx) (axis_distance qx rx))
                    (add (axis_distance py qy) (axis_distance qy ry));
                detour_distance : Nat =
                  add
                    (add (axis_distance px qx) (axis_distance py qy))
                    (add (axis_distance qx rx) (axis_distance qy ry))
              in
                leq_nat_eq_right
                  direct_distance
                  axis_bounds
                  detour_distance
                  (leq_nat_add_mono
                    (axis_distance px rx)
                    (add (axis_distance px qx) (axis_distance qx rx))
                    (axis_distance py ry)
                    (add (axis_distance py qy) (axis_distance qy ry))
                    (axis_distance_triangle px qx rx)
                    (axis_distance_triangle py qy ry))
                  (add_medial
                    (axis_distance px qx)
                    (axis_distance qx rx)
                    (axis_distance py qy)
                    (axis_distance qy ry))
          }
      }
  }

pub theorem manhattan_zero_equal
      (p : Point) (q : Point)
    : Equal Nat (manhattan p q) Zero → Equal Point p q =
  match p {
    MkPoint px py ↦
      match q {
        MkPoint qx qy ↦
          λh.
            let
              x_distance : Nat = axis_distance px qx;
              y_distance : Nat = axis_distance py qy
            in
              point_equal
                px
                qx
                py
                qy
                (axis_distance_zero px qx ((proof eq_zero_l for add) x_distance y_distance h))
                (axis_distance_zero py qy ((proof eq_zero_r for add) x_distance y_distance h))
      }
  }

pub theorem manhattan_box_diameter
      (lo : Point) (hi : Point) (p : Point) (q : Point)
    : IsTrue (contains (MkBox lo hi) p)
      → IsTrue (contains (MkBox lo hi) q)
      → IsTrue (leq_nat (manhattan p q) (manhattan lo hi)) =
  match lo {
    MkPoint lx ly ↦
      match hi {
        MkPoint hx hy ↦
          match p {
            MkPoint px py ↦
              match q {
                MkPoint qx qy ↦
                  λhp.
                    λhq.
                      leq_nat_add_mono
                        (axis_distance px qx)
                        (axis_distance lx hx)
                        (axis_distance py qy)
                        (axis_distance ly hy)
                        (axis_distance_within
                          lx
                          hx
                          px
                          qx
                          ((proof left for bool_and)
                            (axis_contains lx hx px)
                            (axis_contains ly hy py)
                            hp)
                          ((proof left for bool_and)
                            (axis_contains lx hx qx)
                            (axis_contains ly hy qy)
                            hq))
                        (axis_distance_within
                          ly
                          hy
                          py
                          qy
                          ((proof right for bool_and)
                            (axis_contains lx hx px)
                            (axis_contains ly hy py)
                            hp)
                          ((proof right for bool_and)
                            (axis_contains lx hx qx)
                            (axis_contains ly hy qy)
                            hq))
              }
          }
      }
  }

pub proof translate for manhattan
      (px : Nat) (py : Nat) (qx : Nat) (qy : Nat) (dx : Nat) (dy : Nat)
    : Equal Nat
        (manhattan (MkPoint (add px dx) (add py dy)) (MkPoint (add qx dx) (add qy dy)))
        (manhattan (MkPoint px py) (MkPoint qx qy)) =
  trans
    Nat
    (add (axis_distance (add px dx) (add qx dx)) (axis_distance (add py dy) (add qy dy)))
    (add (axis_distance px qx) (axis_distance (add py dy) (add qy dy)))
    (add (axis_distance px qx) (axis_distance py qy))
    (cong
      Nat
      Nat
      (axis_distance (add px dx) (add qx dx))
      (axis_distance px qx)
      (add_right (axis_distance (add py dy) (add qy dy)))
      (axis_distance_translate px qx dx))
    (cong
      Nat
      Nat
      (axis_distance (add py dy) (add qy dy))
      (axis_distance py qy)
      (add (axis_distance px qx))
      (axis_distance_translate py qy dy))

pub proof scale for manhattan
      (px : Nat) (py : Nat) (qx : Nat) (qy : Nat) (k : Nat)
    : Equal Nat
        (manhattan (MkPoint (mul px k) (mul py k)) (MkPoint (mul qx k) (mul qy k)))
        (mul (manhattan (MkPoint px py) (MkPoint qx qy)) k) =
  trans
    Nat
    (add (axis_distance (mul px k) (mul qx k)) (axis_distance (mul py k) (mul qy k)))
    (add (mul (axis_distance px qx) k) (mul (axis_distance py qy) k))
    (mul (add (axis_distance px qx) (axis_distance py qy)) k)
    (trans
      Nat
      (add (axis_distance (mul px k) (mul qx k)) (axis_distance (mul py k) (mul qy k)))
      (add (mul (axis_distance px qx) k) (axis_distance (mul py k) (mul qy k)))
      (add (mul (axis_distance px qx) k) (mul (axis_distance py qy) k))
      (cong
        Nat
        Nat
        (axis_distance (mul px k) (mul qx k))
        (mul (axis_distance px qx) k)
        (add_right (axis_distance (mul py k) (mul qy k)))
        (axis_distance_scale px qx k))
      (cong
        Nat
        Nat
        (axis_distance (mul py k) (mul qy k))
        (mul (axis_distance py qy) k)
        (add (mul (axis_distance px qx) k))
        (axis_distance_scale py qy k)))
    (sym
      Nat
      (mul (add (axis_distance px qx) (axis_distance py qy)) k)
      (add (mul (axis_distance px qx) k) (mul (axis_distance py qy) k))
      (mul_add_distrib_l (axis_distance px qx) (axis_distance py qy) k))

pub theorem manhattan_between_additive
      (a : Point) (b : Point) (c : Point)
    : IsTrue (contains (hull (MkBox a a) (MkBox c c)) b)
      → Equal Nat (manhattan a c) (add (manhattan a b) (manhattan b c)) =
  match a {
    MkPoint ax ay ↦
      match b {
        MkPoint bx by ↦
          match c {
            MkPoint cx cy ↦
              λh.
                let
                  x_in_bounds : Bool = axis_contains (min ax cx) (max ax cx) bx;
                  y_in_bounds : Bool = axis_contains (min ay cy) (max ay cy) by;
                  x_split : Nat = add (axis_distance ax bx) (axis_distance bx cx);
                  y_split : Nat = add (axis_distance ay by) (axis_distance by cy)
                in
                  trans
                    Nat
                    (add (axis_distance ax cx) (axis_distance ay cy))
                    (add x_split y_split)
                    (add
                      (add (axis_distance ax bx) (axis_distance ay by))
                      (add (axis_distance bx cx) (axis_distance by cy)))
                    (trans
                      Nat
                      (add (axis_distance ax cx) (axis_distance ay cy))
                      (add x_split (axis_distance ay cy))
                      (add x_split y_split)
                      (cong
                        Nat
                        Nat
                        (axis_distance ax cx)
                        x_split
                        (add_right (axis_distance ay cy))
                        (axis_distance_between
                          ax
                          bx
                          cx
                          ((proof left for bool_and) x_in_bounds y_in_bounds h)))
                      (cong
                        Nat
                        Nat
                        (axis_distance ay cy)
                        y_split
                        (add x_split)
                        (axis_distance_between
                          ay
                          by
                          cy
                          ((proof right for bool_and) x_in_bounds y_in_bounds h))))
                    (add_medial
                      (axis_distance ax bx)
                      (axis_distance bx cx)
                      (axis_distance ay by)
                      (axis_distance by cy))
          }
      }
  }

pub theorem contains_lo_corner
      (lo : Point) (hi : Point) (p : Point)
    : IsTrue (contains (MkBox lo hi) p) → IsTrue (contains (MkBox lo hi) lo) =
  match lo {
    MkPoint lx ly ↦
      match hi {
        MkPoint hx hy ↦
          match p {
            MkPoint px py ↦
              λhp.
                (proof intro for bool_and)
                  (axis_contains lx hx lx)
                  (axis_contains ly hy ly)
                  (axis_corner_low
                    lx
                    hx
                    px
                    ((proof left for bool_and)
                      (axis_contains lx hx px)
                      (axis_contains ly hy py)
                      hp))
                  (axis_corner_low
                    ly
                    hy
                    py
                    ((proof right for bool_and)
                      (axis_contains lx hx px)
                      (axis_contains ly hy py)
                      hp))
          }
      }
  }

pub theorem contains_hi_corner
      (lo : Point) (hi : Point) (p : Point)
    : IsTrue (contains (MkBox lo hi) p) → IsTrue (contains (MkBox lo hi) hi) =
  match lo {
    MkPoint lx ly ↦
      match hi {
        MkPoint hx hy ↦
          match p {
            MkPoint px py ↦
              λhp.
                (proof intro for bool_and)
                  (axis_contains lx hx hx)
                  (axis_contains ly hy hy)
                  (axis_corner_high
                    lx
                    hx
                    px
                    ((proof left for bool_and)
                      (axis_contains lx hx px)
                      (axis_contains ly hy py)
                      hp))
                  (axis_corner_high
                    ly
                    hy
                    py
                    ((proof right for bool_and)
                      (axis_contains lx hx px)
                      (axis_contains ly hy py)
                      hp))
          }
      }
  }

pub theorem contains_point_box (p : Point) : IsTrue (contains (MkBox p p) p) =
  match p {
    MkPoint x y ↦
      (proof intro for bool_and)
        (axis_contains x x x)
        (axis_contains y y y)
        ((proof intro for bool_and)
          (leq_nat x x)
          (leq_nat x x)
          ((proof refl for leq_nat) x)
          ((proof refl for leq_nat) x))
        ((proof intro for bool_and)
          (leq_nat y y)
          (leq_nat y y)
          ((proof refl for leq_nat) y)
          ((proof refl for leq_nat) y))
  }

pub theorem contains_point_box_equal
      (p : Point) (q : Point)
    : IsTrue (contains (MkBox p p) q) → Equal Point q p =
  match p {
    MkPoint x y ↦
      match q {
        MkPoint qx qy ↦
          λhq.
            point_equal
              qx
              x
              qy
              y
              (axis_point_equal
                x
                qx
                ((proof left for bool_and) (axis_contains x x qx) (axis_contains y y qy) hq))
              (axis_point_equal
                y
                qy
                ((proof right for bool_and) (axis_contains x x qx) (axis_contains y y qy) hq))
      }
  }

theorem axis_point_equal (c : Nat) (x : Nat) : IsTrue (axis_contains c c x) → Equal Nat x c =
  λh.
    (proof antisym for leq_nat)
      x
      c
      ((proof right for bool_and) (leq_nat c x) (leq_nat x c) h)
      ((proof left for bool_and) (leq_nat c x) (leq_nat x c) h)

theorem axis_distance_between
      (a : Nat) (b : Nat) (c : Nat)
    : IsTrue (axis_contains (min a c) (max a c) b)
      → Equal Nat (axis_distance a c) (add (axis_distance a b) (axis_distance b c)) =
  match a {
    Zero ↦ axis_distance_between_zero b c;
    Suc a2 ↦
      match c {
        Zero ↦
          λh.
            let
              lower : Nat = axis_distance b Zero;
              upper : Nat = axis_distance (Suc a2) b
            in
              trans
                Nat
                (axis_distance (Suc a2) Zero)
                (axis_distance Zero (Suc a2))
                (add upper lower)
                (axis_distance_symm (Suc a2) Zero)
                (trans
                  Nat
                  (axis_distance Zero (Suc a2))
                  (add (axis_distance Zero b) (axis_distance b (Suc a2)))
                  (add upper lower)
                  (axis_distance_between_zero b (Suc a2) h)
                  (trans
                    Nat
                    (add (axis_distance Zero b) (axis_distance b (Suc a2)))
                    (add lower upper)
                    (add upper lower)
                    (trans
                      Nat
                      (add (axis_distance Zero b) (axis_distance b (Suc a2)))
                      (add lower (axis_distance b (Suc a2)))
                      (add lower upper)
                      (cong
                        Nat
                        Nat
                        (axis_distance Zero b)
                        lower
                        (add_right (axis_distance b (Suc a2)))
                        (axis_distance_symm Zero b))
                      (cong
                        Nat
                        Nat
                        (axis_distance b (Suc a2))
                        upper
                        (add lower)
                        (axis_distance_symm b (Suc a2))))
                    ((proof comm for add) lower upper)));
        Suc c2 ↦
          match b {
            Zero ↦ λh. absurd h;
            Suc b2 ↦ axis_distance_between a2 b2 c2
          }
      }
  }

theorem axis_distance_between_zero
      (b : Nat) (c : Nat)
    : IsTrue (leq_nat b c)
      → Equal Nat (axis_distance Zero c) (add (axis_distance Zero b) (axis_distance b c)) =
  λh.
    trans
      Nat
      (axis_distance Zero c)
      (add b (axis_distance b c))
      (add (axis_distance Zero b) (axis_distance b c))
      (trans
        Nat
        (axis_distance Zero c)
        c
        (add b (axis_distance b c))
        (axis_distance_from_zero c)
        (axis_distance_ordered b c h))
      (cong
        Nat
        Nat
        b
        (axis_distance Zero b)
        (add_right (axis_distance b c))
        (sym Nat (axis_distance Zero b) b (axis_distance_from_zero b)))

theorem axis_distance_ordered
      (b : Nat) (c : Nat)
    : IsTrue (leq_nat b c) → Equal Nat c (add b (axis_distance b c)) =
  match b {
    Zero ↦
      λh.
        sym
          Nat
          (add Zero (axis_distance Zero c))
          c
          (trans
            Nat
            (add Zero (axis_distance Zero c))
            (axis_distance Zero c)
            c
            ((proof zero_l for add) (axis_distance Zero c))
            (axis_distance_from_zero c));
    Suc b2 ↦
      match c {
        Zero ↦ λh. absurd h;
        Suc c2 ↦
          λh.
            trans
              Nat
              (Suc c2)
              (Suc (add b2 (axis_distance b2 c2)))
              (add (Suc b2) (axis_distance b2 c2))
              (cong
                Nat
                Nat
                c2
                (add b2 (axis_distance b2 c2))
                Suc
                (axis_distance_ordered b2 c2 h))
              (sym
                Nat
                (add (Suc b2) (axis_distance b2 c2))
                (Suc (add b2 (axis_distance b2 c2)))
                ((proof suc_l for add) b2 (axis_distance b2 c2)))
      }
  }

theorem axis_distance_from_zero (x : Nat) : Equal Nat (axis_distance Zero x) x =
  match x {
    Zero ↦ Proved;
    Suc x2 ↦ cong Nat Nat (add Zero x2) x2 Suc ((proof zero_l for add) x2)
  }

theorem axis_distance_triangle
      (a : Nat) (b : Nat) (c : Nat)
    : IsTrue (leq_nat (axis_distance a c) (add (axis_distance a b) (axis_distance b c))) =
  leq_nat_eq_right
    (axis_distance a c)
    (add (add (sub a b) (sub b c)) (add (sub b a) (sub c b)))
    (add (axis_distance a b) (axis_distance b c))
    (leq_nat_add_mono
      (sub a c)
      (add (sub a b) (sub b c))
      (sub c a)
      (add (sub b a) (sub c b))
      (sub_triangle a b c)
      (leq_nat_eq_right
        (sub c a)
        (add (sub c b) (sub b a))
        (add (sub b a) (sub c b))
        (sub_triangle c b a)
        ((proof comm for add) (sub c b) (sub b a))))
    (add_medial (sub a b) (sub b c) (sub b a) (sub c b))

theorem sub_triangle
      (a : Nat) (b : Nat) (c : Nat)
    : IsTrue (leq_nat (sub a c) (add (sub a b) (sub b c))) =
  match c {
    Zero ↦ sub_add_bound a b;
    Suc c2 ↦
      match a {
        Zero ↦ Proved;
        Suc a2 ↦
          match b {
            Zero ↦ leq_nat_weaken_right (sub a2 c2) a2 ((proof leq_left for sub) a2 c2);
            Suc b2 ↦ sub_triangle a2 b2 c2
          }
      }
  }

theorem sub_add_bound (a : Nat) (b : Nat) : IsTrue (leq_nat a (add (sub a b) b)) =
  match b {
    Zero ↦ (proof refl for leq_nat) a;
    Suc b2 ↦
      match a {
        Zero ↦ Proved;
        Suc a2 ↦ sub_add_bound a2 b2
      }
  }

theorem leq_nat_add_mono_left
      (x : Nat) (x2 : Nat) (y : Nat)
    : IsTrue (leq_nat x x2) → IsTrue (leq_nat (add x y) (add x2 y)) =
  match y {
    Zero ↦ λh. h;
    Suc y2 ↦ λh. leq_nat_add_mono_left x x2 y2 h
  }

theorem leq_nat_add_mono_right
      (x : Nat) (y : Nat)
    : (y2 : Nat) → IsTrue (leq_nat y y2) → IsTrue (leq_nat (add x y) (add x y2)) =
  match y {
    Zero ↦ λy2. λh. leq_nat_add_left_bound x y2;
    Suc y1 ↦
      λy2.
        match y2 {
          Zero ↦ λh. absurd h;
          Suc y3 ↦ λh. leq_nat_add_mono_right x y1 y3 h
        }
  }

theorem leq_nat_add_mono
      (x : Nat) (x2 : Nat) (y : Nat) (y2 : Nat)
    : IsTrue (leq_nat x x2) → IsTrue (leq_nat y y2) → IsTrue (leq_nat (add x y) (add x2 y2)) =
  λhx.
    λhy.
      (proof trans for leq_nat)
        (add x y)
        (add x2 y)
        (add x2 y2)
        (leq_nat_add_mono_left x x2 y hx)
        (leq_nat_add_mono_right x2 y y2 hy)

theorem leq_nat_eq_right
      (x : Nat) (y : Nat) (z : Nat)
    : IsTrue (leq_nat x y) → Equal Nat y z → IsTrue (leq_nat x z) =
  λh.
    λe.
      trans
        Bool
        (leq_nat x z)
        (leq_nat x y)
        True
        (sym Bool (leq_nat x y) (leq_nat x z) (cong Nat Bool y z (leq_nat x) e))
        h

fn add_inner (a : Nat) (d : Nat) (t : Nat) : Nat = add (add a t) d

theorem add_medial
      (a : Nat) (b : Nat) (c : Nat) (d : Nat)
    : Equal Nat (add (add a b) (add c d)) (add (add a c) (add b d)) =
  trans
    Nat
    (add (add a b) (add c d))
    (add (add (add a b) c) d)
    (add (add a c) (add b d))
    ((proof assoc for add) (add a b) c d)
    (trans
      Nat
      (add (add (add a b) c) d)
      (add (add a (add b c)) d)
      (add (add a c) (add b d))
      (cong
        Nat
        Nat
        (add (add a b) c)
        (add a (add b c))
        (add_right d)
        (sym Nat (add a (add b c)) (add (add a b) c) ((proof assoc for add) a b c)))
      (trans
        Nat
        (add (add a (add b c)) d)
        (add (add a (add c b)) d)
        (add (add a c) (add b d))
        (cong Nat Nat (add b c) (add c b) (add_inner a d) ((proof comm for add) b c))
        (trans
          Nat
          (add (add a (add c b)) d)
          (add (add (add a c) b) d)
          (add (add a c) (add b d))
          (cong
            Nat
            Nat
            (add a (add c b))
            (add (add a c) b)
            (add_right d)
            ((proof assoc for add) a c b))
          (sym
            Nat
            (add (add a c) (add b d))
            (add (add (add a c) b) d)
            ((proof assoc for add) (add a c) b d)))))

theorem axis_distance_zero
      (a : Nat)
    : (b : Nat) → Equal Nat (axis_distance a b) Zero → Equal Nat a b =
  match a {
    Zero ↦
      λb.
        match b {
          Zero ↦ λh. Proved;
          Suc b2 ↦ λh. absurd h
        };
    Suc a2 ↦
      λb.
        match b {
          Zero ↦ λh. absurd h;
          Suc b2 ↦ λh. cong Nat Nat a2 b2 Suc (axis_distance_zero a2 b2 h)
        }
  }

theorem axis_distance_translate
      (a : Nat) (b : Nat) (d : Nat)
    : Equal Nat (axis_distance (add a d) (add b d)) (axis_distance a b) =
  match d {
    Zero ↦ Refl;
    Suc k ↦ axis_distance_translate a b k
  }

theorem axis_distance_scale
      (a : Nat) (b : Nat) (k : Nat)
    : Equal Nat (axis_distance (mul a k) (mul b k)) (mul (axis_distance a b) k) =
  sym
    Nat
    (mul (axis_distance a b) k)
    (axis_distance (mul a k) (mul b k))
    (trans
      Nat
      (mul (add (sub a b) (sub b a)) k)
      (add (mul (sub a b) k) (mul (sub b a) k))
      (add (sub (mul a k) (mul b k)) (sub (mul b k) (mul a k)))
      (mul_add_distrib_l (sub a b) (sub b a) k)
      (trans
        Nat
        (add (mul (sub a b) k) (mul (sub b a) k))
        (add (sub (mul a k) (mul b k)) (mul (sub b a) k))
        (add (sub (mul a k) (mul b k)) (sub (mul b k) (mul a k)))
        (cong
          Nat
          Nat
          (mul (sub a b) k)
          (sub (mul a k) (mul b k))
          (add_right (mul (sub b a) k))
          (mul_sub_distrib_l a b k))
        (cong
          Nat
          Nat
          (mul (sub b a) k)
          (sub (mul b k) (mul a k))
          (add (sub (mul a k) (mul b k)))
          (mul_sub_distrib_l b a k))))

fn point_with_x (x : Nat) (y : Nat) : Point = MkPoint x y

fn point_with_y (y : Nat) (x : Nat) : Point = MkPoint x y

theorem point_equal
      (x1 : Nat) (x2 : Nat) (y1 : Nat) (y2 : Nat)
    : Equal Nat x1 x2 → Equal Nat y1 y2 → Equal Point (MkPoint x1 y1) (MkPoint x2 y2) =
  λhx.
    λhy.
      trans
        Point
        (MkPoint x1 y1)
        (MkPoint x2 y1)
        (MkPoint x2 y2)
        (cong Nat Point x1 x2 (point_with_y y1) hx)
        (cong Nat Point y1 y2 (point_with_x x2) hy)

fn box_with_lo (hi : Point) (lo : Point) : Box = MkBox lo hi

fn box_with_hi (lo : Point) (hi : Point) : Box = MkBox lo hi

theorem box_equal
      (lo1 : Point) (lo2 : Point) (hi1 : Point) (hi2 : Point)
    : Equal Point lo1 lo2 → Equal Point hi1 hi2 → Equal Box (MkBox lo1 hi1) (MkBox lo2 hi2) =
  λhl.
    λhh.
      trans
        Box
        (MkBox lo1 hi1)
        (MkBox lo2 hi1)
        (MkBox lo2 hi2)
        (cong Point Box lo1 lo2 (box_with_lo hi1) hl)
        (cong Point Box hi1 hi2 (box_with_hi lo2) hh)

theorem axis_distance_within
      (lo : Nat) (hi : Nat) (a : Nat) (b : Nat)
    : IsTrue (axis_contains lo hi a)
      → IsTrue (axis_contains lo hi b)
      → IsTrue (leq_nat (axis_distance a b) (axis_distance lo hi)) =
  λha.
    λhb.
      axis_distance_bounded
        a
        b
        (axis_distance lo hi)
        (axis_sub_within
          lo
          hi
          a
          b
          ((proof right for bool_and) (leq_nat lo a) (leq_nat a hi) ha)
          ((proof left for bool_and) (leq_nat lo b) (leq_nat b hi) hb))
        (axis_sub_within
          lo
          hi
          b
          a
          ((proof right for bool_and) (leq_nat lo b) (leq_nat b hi) hb)
          ((proof left for bool_and) (leq_nat lo a) (leq_nat a hi) ha))

theorem axis_sub_within
      (lo : Nat) (hi : Nat) (a : Nat) (b : Nat)
    : IsTrue (leq_nat a hi)
      → IsTrue (leq_nat lo b)
      → IsTrue (leq_nat (sub a b) (axis_distance lo hi)) =
  λhigh.
    λlow.
      (proof trans for leq_nat)
        (sub a b)
        (sub hi b)
        (axis_distance lo hi)
        ((proof left_mono for sub) a hi b high)
        ((proof trans for leq_nat)
          (sub hi b)
          (sub hi lo)
          (axis_distance lo hi)
          ((proof right_antitone for sub) hi lo b low)
          (leq_nat_eq_right
            (sub hi lo)
            (add (sub hi lo) (sub lo hi))
            (axis_distance lo hi)
            (leq_nat_add_left_bound (sub hi lo) (sub lo hi))
            ((proof comm for add) (sub hi lo) (sub lo hi))))

theorem axis_distance_bounded
      (a : Nat) (b : Nat) (w : Nat)
    : IsTrue (leq_nat (sub a b) w)
      → IsTrue (leq_nat (sub b a) w)
      → IsTrue (leq_nat (axis_distance a b) w) =
  match a {
    Zero ↦
      match b {
        Zero ↦ λh1. λh2. h1;
        Suc b2 ↦
          λh1.
            λh2.
              (proof trans for leq_nat)
                (add Zero (Suc b2))
                (Suc b2)
                w
                (leq_nat_eq_right
                  (add Zero (Suc b2))
                  (add Zero (Suc b2))
                  (Suc b2)
                  ((proof refl for leq_nat) (add Zero (Suc b2)))
                  ((proof zero_l for add) (Suc b2)))
                h2
      };
    Suc a2 ↦
      match b {
        Zero ↦ λh1. λh2. h1;
        Suc b2 ↦ λh1. λh2. axis_distance_bounded a2 b2 w h1 h2
      }
  }
```

```ken
pub fn inside (b : Box) (c : Box) : Bool =
  match b {
    MkBox blo bhi ↦
      match c {
        MkBox clo chi ↦
          match blo {
            MkPoint blx bly ↦
              match bhi {
                MkPoint bhx bhy ↦
                  match clo {
                    MkPoint clx cly ↦
                      match chi {
                        MkPoint chx chy ↦
                          bool_and (axis_within blx bhx clx chx) (axis_within bly bhy cly chy)
                      }
                  }
              }
          }
      }
  }

pub theorem inside_sound
      (b : Box) (c : Box) (p : Point)
    : IsTrue (inside b c) → IsTrue (contains b p) → IsTrue (contains c p) =
  match b {
    MkBox blo bhi ↦
      match c {
        MkBox clo chi ↦
          match blo {
            MkPoint blx bly ↦
              match bhi {
                MkPoint bhx bhy ↦
                  match clo {
                    MkPoint clx cly ↦
                      match chi {
                        MkPoint chx chy ↦
                          match p {
                            MkPoint px py ↦
                              λw.
                                λh.
                                  (proof intro for bool_and)
                                    (axis_contains clx chx px)
                                    (axis_contains cly chy py)
                                    (axis_within_sound
                                      blx
                                      bhx
                                      clx
                                      chx
                                      px
                                      ((proof left for bool_and)
                                        (axis_within blx bhx clx chx)
                                        (axis_within bly bhy cly chy)
                                        w)
                                      ((proof left for bool_and)
                                        (axis_contains blx bhx px)
                                        (axis_contains bly bhy py)
                                        h))
                                    (axis_within_sound
                                      bly
                                      bhy
                                      cly
                                      chy
                                      py
                                      ((proof right for bool_and)
                                        (axis_within blx bhx clx chx)
                                        (axis_within bly bhy cly chy)
                                        w)
                                      ((proof right for bool_and)
                                        (axis_contains blx bhx px)
                                        (axis_contains bly bhy py)
                                        h))
                          }
                      }
                  }
              }
          }
      }
  }

pub theorem inside_refl (b : Box) : IsTrue (inside b b) =
  match b {
    MkBox lo hi ↦
      match lo {
        MkPoint lx ly ↦
          match hi {
            MkPoint hx hy ↦
              (proof intro for bool_and)
                (axis_within lx hx lx hx)
                (axis_within ly hy ly hy)
                (axis_within_refl lx hx)
                (axis_within_refl ly hy)
          }
      }
  }

pub theorem intersect_inside_left (b : Box) (c : Box) : IsTrue (inside (intersect b c) b) =
  match b {
    MkBox blo bhi ↦
      match c {
        MkBox clo chi ↦
          match blo {
            MkPoint blx bly ↦
              match bhi {
                MkPoint bhx bhy ↦
                  match clo {
                    MkPoint clx cly ↦
                      match chi {
                        MkPoint chx chy ↦
                          (proof intro for bool_and)
                            (axis_within (max blx clx) (min bhx chx) blx bhx)
                            (axis_within (max bly cly) (min bhy chy) bly bhy)
                            ((proof intro for bool_and)
                              (leq_nat blx (max blx clx))
                              (leq_nat (min bhx chx) bhx)
                              ((proof left_leq for max) blx clx)
                              ((proof leq_left for min) bhx chx))
                            ((proof intro for bool_and)
                              (leq_nat bly (max bly cly))
                              (leq_nat (min bhy chy) bhy)
                              ((proof left_leq for max) bly cly)
                              ((proof leq_left for min) bhy chy))
                      }
                  }
              }
          }
      }
  }

pub theorem intersect_inside_right (b : Box) (c : Box) : IsTrue (inside (intersect b c) c) =
  match b {
    MkBox blo bhi ↦
      match c {
        MkBox clo chi ↦
          match blo {
            MkPoint blx bly ↦
              match bhi {
                MkPoint bhx bhy ↦
                  match clo {
                    MkPoint clx cly ↦
                      match chi {
                        MkPoint chx chy ↦
                          (proof intro for bool_and)
                            (axis_within (max blx clx) (min bhx chx) clx chx)
                            (axis_within (max bly cly) (min bhy chy) cly chy)
                            ((proof intro for bool_and)
                              (leq_nat clx (max blx clx))
                              (leq_nat (min bhx chx) chx)
                              ((proof right_leq for max) blx clx)
                              ((proof leq_right for min) bhx chx))
                            ((proof intro for bool_and)
                              (leq_nat cly (max bly cly))
                              (leq_nat (min bhy chy) chy)
                              ((proof right_leq for max) bly cly)
                              ((proof leq_right for min) bhy chy))
                      }
                  }
              }
          }
      }
  }

pub theorem inside_hull_left (b : Box) (c : Box) : IsTrue (inside b (hull b c)) =
  match b {
    MkBox blo bhi ↦
      match c {
        MkBox clo chi ↦
          match blo {
            MkPoint blx bly ↦
              match bhi {
                MkPoint bhx bhy ↦
                  match clo {
                    MkPoint clx cly ↦
                      match chi {
                        MkPoint chx chy ↦
                          (proof intro for bool_and)
                            (axis_within blx bhx (min blx clx) (max bhx chx))
                            (axis_within bly bhy (min bly cly) (max bhy chy))
                            ((proof intro for bool_and)
                              (leq_nat (min blx clx) blx)
                              (leq_nat bhx (max bhx chx))
                              ((proof leq_left for min) blx clx)
                              ((proof left_leq for max) bhx chx))
                            ((proof intro for bool_and)
                              (leq_nat (min bly cly) bly)
                              (leq_nat bhy (max bhy chy))
                              ((proof leq_left for min) bly cly)
                              ((proof left_leq for max) bhy chy))
                      }
                  }
              }
          }
      }
  }

pub theorem inside_hull_right (b : Box) (c : Box) : IsTrue (inside c (hull b c)) =
  match b {
    MkBox blo bhi ↦
      match c {
        MkBox clo chi ↦
          match blo {
            MkPoint blx bly ↦
              match bhi {
                MkPoint bhx bhy ↦
                  match clo {
                    MkPoint clx cly ↦
                      match chi {
                        MkPoint chx chy ↦
                          (proof intro for bool_and)
                            (axis_within clx chx (min blx clx) (max bhx chx))
                            (axis_within cly chy (min bly cly) (max bhy chy))
                            ((proof intro for bool_and)
                              (leq_nat (min blx clx) clx)
                              (leq_nat chx (max bhx chx))
                              ((proof leq_right for min) blx clx)
                              ((proof right_leq for max) bhx chx))
                            ((proof intro for bool_and)
                              (leq_nat (min bly cly) cly)
                              (leq_nat chy (max bhy chy))
                              ((proof leq_right for min) bly cly)
                              ((proof right_leq for max) bhy chy))
                      }
                  }
              }
          }
      }
  }

pub theorem inside_complete
      (b : Box) (c : Box) (q : Point)
    : IsTrue (contains b q)
      → ((p : Point) → IsTrue (contains b p) → IsTrue (contains c p))
      → IsTrue (inside b c) =
  match b {
    MkBox blo bhi ↦
      match c {
        MkBox clo chi ↦
          match blo {
            MkPoint blx bly ↦
              match bhi {
                MkPoint bhx bhy ↦
                  match clo {
                    MkPoint clx cly ↦
                      match chi {
                        MkPoint chx chy ↦
                          match q {
                            MkPoint qx qy ↦
                              λhq.
                                λall.
                                  let
                                    qxin : IsTrue (axis_contains blx bhx qx) =
                                      (proof left for bool_and)
                                        (axis_contains blx bhx qx)
                                        (axis_contains bly bhy qy)
                                        hq;
                                    qyin : IsTrue (axis_contains bly bhy qy) =
                                      (proof right for bool_and)
                                        (axis_contains blx bhx qx)
                                        (axis_contains bly bhy qy)
                                        hq;
                                    low : IsTrue
                                      (contains
                                        (MkBox (MkPoint clx cly) (MkPoint chx chy))
                                        (MkPoint blx bly)) =
                                      all
                                        (MkPoint blx bly)
                                        ((proof intro for bool_and)
                                          (axis_contains blx bhx blx)
                                          (axis_contains bly bhy bly)
                                          (axis_corner_low blx bhx qx qxin)
                                          (axis_corner_low bly bhy qy qyin));
                                    high : IsTrue
                                      (contains
                                        (MkBox (MkPoint clx cly) (MkPoint chx chy))
                                        (MkPoint bhx bhy)) =
                                      all
                                        (MkPoint bhx bhy)
                                        ((proof intro for bool_and)
                                          (axis_contains blx bhx bhx)
                                          (axis_contains bly bhy bhy)
                                          (axis_corner_high blx bhx qx qxin)
                                          (axis_corner_high bly bhy qy qyin))
                                  in
                                    (proof intro for bool_and)
                                      (axis_within blx bhx clx chx)
                                      (axis_within bly bhy cly chy)
                                      ((proof intro for bool_and)
                                        (leq_nat clx blx)
                                        (leq_nat bhx chx)
                                        ((proof left for bool_and)
                                          (leq_nat clx blx)
                                          (leq_nat blx chx)
                                          ((proof left for bool_and)
                                            (axis_contains clx chx blx)
                                            (axis_contains cly chy bly)
                                            low))
                                        ((proof right for bool_and)
                                          (leq_nat clx bhx)
                                          (leq_nat bhx chx)
                                          ((proof left for bool_and)
                                            (axis_contains clx chx bhx)
                                            (axis_contains cly chy bhy)
                                            high)))
                                      ((proof intro for bool_and)
                                        (leq_nat cly bly)
                                        (leq_nat bhy chy)
                                        ((proof left for bool_and)
                                          (leq_nat cly bly)
                                          (leq_nat bly chy)
                                          ((proof right for bool_and)
                                            (axis_contains clx chx blx)
                                            (axis_contains cly chy bly)
                                            low))
                                        ((proof right for bool_and)
                                          (leq_nat cly bhy)
                                          (leq_nat bhy chy)
                                          ((proof right for bool_and)
                                            (axis_contains clx chx bhx)
                                            (axis_contains cly chy bhy)
                                            high)))
                          }
                      }
                  }
              }
          }
      }
  }

pub theorem inside_trans
      (a : Box) (b : Box) (c : Box)
    : IsTrue (inside a b) → IsTrue (inside b c) → IsTrue (inside a c) =
  match a {
    MkBox alo ahi ↦
      match b {
        MkBox blo bhi ↦
          match c {
            MkBox clo chi ↦
              match alo {
                MkPoint alx aly ↦
                  match ahi {
                    MkPoint ahx ahy ↦
                      match blo {
                        MkPoint blx bly ↦
                          match bhi {
                            MkPoint bhx bhy ↦
                              match clo {
                                MkPoint clx cly ↦
                                  match chi {
                                    MkPoint chx chy ↦
                                      λab.
                                        λbc.
                                          (proof intro for bool_and)
                                            (axis_within alx ahx clx chx)
                                            (axis_within aly ahy cly chy)
                                            (axis_within_trans
                                              alx
                                              ahx
                                              blx
                                              bhx
                                              clx
                                              chx
                                              ((proof left for bool_and)
                                                (axis_within alx ahx blx bhx)
                                                (axis_within aly ahy bly bhy)
                                                ab)
                                              ((proof left for bool_and)
                                                (axis_within blx bhx clx chx)
                                                (axis_within bly bhy cly chy)
                                                bc))
                                            (axis_within_trans
                                              aly
                                              ahy
                                              bly
                                              bhy
                                              cly
                                              chy
                                              ((proof right for bool_and)
                                                (axis_within alx ahx blx bhx)
                                                (axis_within aly ahy bly bhy)
                                                ab)
                                              ((proof right for bool_and)
                                                (axis_within blx bhx clx chx)
                                                (axis_within bly bhy cly chy)
                                                bc))
                                  }
                              }
                          }
                      }
                  }
              }
          }
      }
  }

pub theorem inside_antisym
      (a : Box) (b : Box)
    : IsTrue (inside a b) → IsTrue (inside b a) → Equal Box a b =
  match a {
    MkBox alo ahi ↦
      match b {
        MkBox blo bhi ↦
          match alo {
            MkPoint alx aly ↦
              match ahi {
                MkPoint ahx ahy ↦
                  match blo {
                    MkPoint blx bly ↦
                      match bhi {
                        MkPoint bhx bhy ↦
                          λab.
                            λba.
                              box_equal
                                (MkPoint alx aly)
                                (MkPoint blx bly)
                                (MkPoint ahx ahy)
                                (MkPoint bhx bhy)
                                (point_equal
                                  alx
                                  blx
                                  aly
                                  bly
                                  (axis_within_antisym_low
                                    alx
                                    ahx
                                    blx
                                    bhx
                                    ((proof left for bool_and)
                                      (axis_within alx ahx blx bhx)
                                      (axis_within aly ahy bly bhy)
                                      ab)
                                    ((proof left for bool_and)
                                      (axis_within blx bhx alx ahx)
                                      (axis_within bly bhy aly ahy)
                                      ba))
                                  (axis_within_antisym_low
                                    aly
                                    ahy
                                    bly
                                    bhy
                                    ((proof right for bool_and)
                                      (axis_within alx ahx blx bhx)
                                      (axis_within aly ahy bly bhy)
                                      ab)
                                    ((proof right for bool_and)
                                      (axis_within blx bhx alx ahx)
                                      (axis_within bly bhy aly ahy)
                                      ba)))
                                (point_equal
                                  ahx
                                  bhx
                                  ahy
                                  bhy
                                  (axis_within_antisym_high
                                    alx
                                    ahx
                                    blx
                                    bhx
                                    ((proof left for bool_and)
                                      (axis_within alx ahx blx bhx)
                                      (axis_within aly ahy bly bhy)
                                      ab)
                                    ((proof left for bool_and)
                                      (axis_within blx bhx alx ahx)
                                      (axis_within bly bhy aly ahy)
                                      ba))
                                  (axis_within_antisym_high
                                    aly
                                    ahy
                                    bly
                                    bhy
                                    ((proof right for bool_and)
                                      (axis_within alx ahx blx bhx)
                                      (axis_within aly ahy bly bhy)
                                      ab)
                                    ((proof right for bool_and)
                                      (axis_within blx bhx alx ahx)
                                      (axis_within bly bhy aly ahy)
                                      ba)))
                      }
                  }
              }
          }
      }
  }

pub theorem intersect_greatest
      (a : Box) (b : Box) (c : Box)
    : IsTrue (inside a b) → IsTrue (inside a c) → IsTrue (inside a (intersect b c)) =
  match a {
    MkBox alo ahi ↦
      match b {
        MkBox blo bhi ↦
          match c {
            MkBox clo chi ↦
              match alo {
                MkPoint alx aly ↦
                  match ahi {
                    MkPoint ahx ahy ↦
                      match blo {
                        MkPoint blx bly ↦
                          match bhi {
                            MkPoint bhx bhy ↦
                              match clo {
                                MkPoint clx cly ↦
                                  match chi {
                                    MkPoint chx chy ↦
                                      λab.
                                        λac.
                                          (proof intro for bool_and)
                                            (axis_within alx ahx (max blx clx) (min bhx chx))
                                            (axis_within aly ahy (max bly cly) (min bhy chy))
                                            (axis_within_meet
                                              alx
                                              ahx
                                              blx
                                              bhx
                                              clx
                                              chx
                                              ((proof left for bool_and)
                                                (axis_within alx ahx blx bhx)
                                                (axis_within aly ahy bly bhy)
                                                ab)
                                              ((proof left for bool_and)
                                                (axis_within alx ahx clx chx)
                                                (axis_within aly ahy cly chy)
                                                ac))
                                            (axis_within_meet
                                              aly
                                              ahy
                                              bly
                                              bhy
                                              cly
                                              chy
                                              ((proof right for bool_and)
                                                (axis_within alx ahx blx bhx)
                                                (axis_within aly ahy bly bhy)
                                                ab)
                                              ((proof right for bool_and)
                                                (axis_within alx ahx clx chx)
                                                (axis_within aly ahy cly chy)
                                                ac))
                                  }
                              }
                          }
                      }
                  }
              }
          }
      }
  }

pub theorem hull_least
      (b : Box) (c : Box) (d : Box)
    : IsTrue (inside b d) → IsTrue (inside c d) → IsTrue (inside (hull b c) d) =
  match b {
    MkBox blo bhi ↦
      match c {
        MkBox clo chi ↦
          match d {
            MkBox dlo dhi ↦
              match blo {
                MkPoint blx bly ↦
                  match bhi {
                    MkPoint bhx bhy ↦
                      match clo {
                        MkPoint clx cly ↦
                          match chi {
                            MkPoint chx chy ↦
                              match dlo {
                                MkPoint dlx dly ↦
                                  match dhi {
                                    MkPoint dhx dhy ↦
                                      λbd.
                                        λcd.
                                          (proof intro for bool_and)
                                            (axis_within (min blx clx) (max bhx chx) dlx dhx)
                                            (axis_within (min bly cly) (max bhy chy) dly dhy)
                                            (axis_within_join
                                              blx
                                              bhx
                                              clx
                                              chx
                                              dlx
                                              dhx
                                              ((proof left for bool_and)
                                                (axis_within blx bhx dlx dhx)
                                                (axis_within bly bhy dly dhy)
                                                bd)
                                              ((proof left for bool_and)
                                                (axis_within clx chx dlx dhx)
                                                (axis_within cly chy dly dhy)
                                                cd))
                                            (axis_within_join
                                              bly
                                              bhy
                                              cly
                                              chy
                                              dly
                                              dhy
                                              ((proof right for bool_and)
                                                (axis_within blx bhx dlx dhx)
                                                (axis_within bly bhy dly dhy)
                                                bd)
                                              ((proof right for bool_and)
                                                (axis_within clx chx dlx dhx)
                                                (axis_within cly chy dly dhy)
                                                cd))
                                  }
                              }
                          }
                      }
                  }
              }
          }
      }
  }

pub theorem intersect_eq_of_inside
      (b : Box) (c : Box)
    : IsTrue (inside b c) → Equal Box (intersect b c) b =
  λh.
    inside_antisym
      (intersect b c)
      b
      (intersect_inside_left b c)
      (intersect_greatest b b c (inside_refl b) h)

pub theorem hull_eq_of_inside
      (b : Box) (c : Box)
    : IsTrue (inside b c) → Equal Box (hull b c) c =
  λh. inside_antisym (hull b c) c (hull_least b c c h (inside_refl c)) (inside_hull_right b c)

pub theorem intersect_monotone
      (a : Box) (b : Box) (a2 : Box) (b2 : Box)
    : IsTrue (inside a a2)
      → IsTrue (inside b b2)
      → IsTrue (inside (intersect a b) (intersect a2 b2)) =
  λha.
    λhb.
      intersect_greatest
        (intersect a b)
        a2
        b2
        (inside_trans (intersect a b) a a2 (intersect_inside_left a b) ha)
        (inside_trans (intersect a b) b b2 (intersect_inside_right a b) hb)

pub theorem hull_monotone
      (a : Box) (b : Box) (a2 : Box) (b2 : Box)
    : IsTrue (inside a a2) → IsTrue (inside b b2) → IsTrue (inside (hull a b) (hull a2 b2)) =
  λha.
    λhb.
      hull_least
        a
        b
        (hull a2 b2)
        (inside_trans a a2 (hull a2 b2) ha (inside_hull_left a2 b2))
        (inside_trans b b2 (hull a2 b2) hb (inside_hull_right a2 b2))

pub fn area (b : Box) : Nat =
  match b {
    MkBox lo hi ↦
      match lo {
        MkPoint lx ly ↦
          match hi {
            MkPoint hx hy ↦ mul (axis_span lx hx) (axis_span ly hy)
          }
      }
  }

pub theorem area_inside
      (b : Box) (c : Box)
    : IsTrue (inside b c) → IsTrue (leq_nat (area b) (area c)) =
  match b {
    MkBox blo bhi ↦
      match c {
        MkBox clo chi ↦
          match blo {
            MkPoint blx bly ↦
              match bhi {
                MkPoint bhx bhy ↦
                  match clo {
                    MkPoint clx cly ↦
                      match chi {
                        MkPoint chx chy ↦
                          λh.
                            mul_both_mono
                              (axis_span blx bhx)
                              (axis_span clx chx)
                              (axis_span bly bhy)
                              (axis_span cly chy)
                              (axis_span_within
                                blx
                                bhx
                                clx
                                chx
                                ((proof left for bool_and)
                                  (bool_and (leq_nat clx blx) (leq_nat bhx chx))
                                  (bool_and (leq_nat cly bly) (leq_nat bhy chy))
                                  h))
                              (axis_span_within
                                bly
                                bhy
                                cly
                                chy
                                ((proof right for bool_and)
                                  (bool_and (leq_nat clx blx) (leq_nat bhx chx))
                                  (bool_and (leq_nat cly bly) (leq_nat bhy chy))
                                  h))
                      }
                  }
              }
          }
      }
  }

pub theorem area_inverted_x
      (lx : Nat) (ly : Nat) (hx : Nat) (hy : Nat)
    : IsTrue (leq_nat (Suc hx) lx)
      → Equal Nat (area (MkBox (MkPoint lx ly) (MkPoint hx hy))) Zero =
  λh.
    trans
      Nat
      (mul (axis_span lx hx) (axis_span ly hy))
      (mul Zero (axis_span ly hy))
      Zero
      (cong
        Nat
        Nat
        (axis_span lx hx)
        Zero
        (λw. mul w (axis_span ly hy))
        (axis_span_inverted lx hx h))
      ((proof zero_l for mul) (axis_span ly hy))

pub theorem area_inverted_y
      (lx : Nat) (ly : Nat) (hx : Nat) (hy : Nat)
    : IsTrue (leq_nat (Suc hy) ly)
      → Equal Nat (area (MkBox (MkPoint lx ly) (MkPoint hx hy))) Zero =
  λh.
    cong
      Nat
      Nat
      (axis_span ly hy)
      Zero
      (λw. mul (axis_span lx hx) w)
      (axis_span_inverted ly hy h)

pub theorem area_point_box (p : Point) : Equal Nat (area (MkBox p p)) (Suc Zero) =
  match p {
    MkPoint x y ↦
      trans
        Nat
        (mul (axis_span x x) (axis_span y y))
        (mul (Suc Zero) (axis_span y y))
        (Suc Zero)
        (cong
          Nat
          Nat
          (axis_span x x)
          (Suc Zero)
          (λw. mul w (axis_span y y))
          (axis_span_point x))
        (cong Nat Nat (axis_span y y) (Suc Zero) (λw. mul (Suc Zero) w) (axis_span_point y))
  }

pub theorem area_positive_contains_lo_corner
      (lo : Point) (hi : Point)
    : IsTrue (leq_nat (Suc Zero) (area (MkBox lo hi))) → IsTrue (contains (MkBox lo hi) lo) =
  match lo {
    MkPoint lx ly ↦
      match hi {
        MkPoint hx hy ↦
          λh.
            (proof intro for bool_and)
              (axis_contains lx hx lx)
              (axis_contains ly hy ly)
              (axis_corner_from_span
                lx
                hx
                (mul_positive_left (axis_span lx hx) (axis_span ly hy) h))
              (axis_corner_from_span
                ly
                hy
                (mul_positive_right (axis_span lx hx) (axis_span ly hy) h))
      }
  }

pub theorem area_split_x
      (lx : Nat) (ly : Nat) (m : Nat) (hx : Nat) (hy : Nat)
    : IsTrue (leq_nat lx (Suc m))
      → IsTrue (leq_nat m hx)
      → Equal Nat
        (add
          (area (MkBox (MkPoint lx ly) (MkPoint m hy)))
          (area (MkBox (MkPoint (Suc m) ly) (MkPoint hx hy))))
        (area (MkBox (MkPoint lx ly) (MkPoint hx hy))) =
  λhl.
    λhh.
      trans
        Nat
        (add
          (mul (axis_span lx m) (axis_span ly hy))
          (mul (axis_span (Suc m) hx) (axis_span ly hy)))
        (mul (add (axis_span lx m) (axis_span (Suc m) hx)) (axis_span ly hy))
        (mul (axis_span lx hx) (axis_span ly hy))
        (sym
          Nat
          (mul (add (axis_span lx m) (axis_span (Suc m) hx)) (axis_span ly hy))
          (add
            (mul (axis_span lx m) (axis_span ly hy))
            (mul (axis_span (Suc m) hx) (axis_span ly hy)))
          (mul_add_distrib_l (axis_span lx m) (axis_span (Suc m) hx) (axis_span ly hy)))
        (cong
          Nat
          Nat
          (add (axis_span lx m) (axis_span (Suc m) hx))
          (axis_span lx hx)
          (λw. mul w (axis_span ly hy))
          (sub_chain_add lx (Suc m) (Suc hx) hl hh))

pub theorem area_split_y
      (lx : Nat) (ly : Nat) (m : Nat) (hx : Nat) (hy : Nat)
    : IsTrue (leq_nat ly (Suc m))
      → IsTrue (leq_nat m hy)
      → Equal Nat
        (add
          (area (MkBox (MkPoint lx ly) (MkPoint hx m)))
          (area (MkBox (MkPoint lx (Suc m)) (MkPoint hx hy))))
        (area (MkBox (MkPoint lx ly) (MkPoint hx hy))) =
  λhl.
    λhh.
      trans
        Nat
        (add
          (mul (axis_span lx hx) (axis_span ly m))
          (mul (axis_span lx hx) (axis_span (Suc m) hy)))
        (mul (axis_span lx hx) (add (axis_span ly m) (axis_span (Suc m) hy)))
        (mul (axis_span lx hx) (axis_span ly hy))
        (sym
          Nat
          (mul (axis_span lx hx) (add (axis_span ly m) (axis_span (Suc m) hy)))
          (add
            (mul (axis_span lx hx) (axis_span ly m))
            (mul (axis_span lx hx) (axis_span (Suc m) hy)))
          (mul_add_distrib_r (axis_span lx hx) (axis_span ly m) (axis_span (Suc m) hy)))
        (cong
          Nat
          Nat
          (add (axis_span ly m) (axis_span (Suc m) hy))
          (axis_span ly hy)
          (λw. mul (axis_span lx hx) w)
          (sub_chain_add ly (Suc m) (Suc hy) hl hh))

pub theorem area_hull_intersect_bound
      (b : Box) (c : Box)
    : IsTrue (leq_nat (add (area b) (area c)) (add (area (hull b c)) (area (intersect b c)))) =
  match b {
    MkBox blo bhi ↦
      match c {
        MkBox clo chi ↦
          match blo {
            MkPoint blx bly ↦
              match bhi {
                MkPoint bhx bhy ↦
                  match clo {
                    MkPoint clx cly ↦
                      match chi {
                        MkPoint chx chy ↦
                          span_product_bound
                            (axis_span (max blx clx) (min bhx chx))
                            (axis_span blx bhx)
                            (axis_span clx chx)
                            (axis_span (min blx clx) (max bhx chx))
                            (axis_span (max bly cly) (min bhy chy))
                            (axis_span bly bhy)
                            (axis_span cly chy)
                            (axis_span (min bly cly) (max bhy chy))
                            (axis_meet_span_left blx bhx clx chx)
                            (axis_meet_span_right blx bhx clx chx)
                            (axis_span_join_meet blx bhx clx chx)
                            (axis_meet_span_left bly bhy cly chy)
                            (axis_meet_span_right bly bhy cly chy)
                            (axis_span_join_meet bly bhy cly chy)
                      }
                  }
              }
          }
      }
  }

pub proof translate for area
      (lx : Nat) (ly : Nat) (hx : Nat) (hy : Nat) (dx : Nat) (dy : Nat)
    : Equal Nat
        (area (MkBox (MkPoint (add lx dx) (add ly dy)) (MkPoint (add hx dx) (add hy dy))))
        (area (MkBox (MkPoint lx ly) (MkPoint hx hy))) =
  trans
    Nat
    (mul (axis_span (add lx dx) (add hx dx)) (axis_span (add ly dy) (add hy dy)))
    (mul (axis_span lx hx) (axis_span (add ly dy) (add hy dy)))
    (mul (axis_span lx hx) (axis_span ly hy))
    (cong
      Nat
      Nat
      (axis_span (add lx dx) (add hx dx))
      (axis_span lx hx)
      (λw. mul w (axis_span (add ly dy) (add hy dy)))
      (axis_span_translate lx hx dx))
    (cong
      Nat
      Nat
      (axis_span (add ly dy) (add hy dy))
      (axis_span ly hy)
      (λw. mul (axis_span lx hx) w)
      (axis_span_translate ly hy dy))

pub proof translate for contains
      (lx : Nat) (ly : Nat) (hx : Nat) (hy : Nat) (px : Nat) (py : Nat) (dx : Nat) (dy : Nat)
    : Equal Bool
        (contains
          (MkBox (MkPoint (add lx dx) (add ly dy)) (MkPoint (add hx dx) (add hy dy)))
          (MkPoint (add px dx) (add py dy)))
        (contains (MkBox (MkPoint lx ly) (MkPoint hx hy)) (MkPoint px py)) =
  trans
    Bool
    (bool_and
      (axis_contains (add lx dx) (add hx dx) (add px dx))
      (axis_contains (add ly dy) (add hy dy) (add py dy)))
    (bool_and (axis_contains lx hx px) (axis_contains (add ly dy) (add hy dy) (add py dy)))
    (bool_and (axis_contains lx hx px) (axis_contains ly hy py))
    (cong
      Bool
      Bool
      (axis_contains (add lx dx) (add hx dx) (add px dx))
      (axis_contains lx hx px)
      (λw. bool_and w (axis_contains (add ly dy) (add hy dy) (add py dy)))
      (axis_contains_translate lx hx px dx))
    (cong
      Bool
      Bool
      (axis_contains (add ly dy) (add hy dy) (add py dy))
      (axis_contains ly hy py)
      (λw. bool_and (axis_contains lx hx px) w)
      (axis_contains_translate ly hy py dy))

fn axis_within (l1 : Nat) (h1 : Nat) (l2 : Nat) (h2 : Nat) : Bool =
  bool_and (leq_nat l2 l1) (leq_nat h1 h2)

theorem axis_within_sound
      (l1 : Nat) (h1 : Nat) (l2 : Nat) (h2 : Nat) (x : Nat)
    : IsTrue (axis_within l1 h1 l2 h2)
      → IsTrue (axis_contains l1 h1 x)
      → IsTrue (axis_contains l2 h2 x) =
  λw.
    λa.
      (proof intro for bool_and)
        (leq_nat l2 x)
        (leq_nat x h2)
        ((proof trans for leq_nat)
          l2
          l1
          x
          ((proof left for bool_and) (leq_nat l2 l1) (leq_nat h1 h2) w)
          ((proof left for bool_and) (leq_nat l1 x) (leq_nat x h1) a))
        ((proof trans for leq_nat)
          x
          h1
          h2
          ((proof right for bool_and) (leq_nat l1 x) (leq_nat x h1) a)
          ((proof right for bool_and) (leq_nat l2 l1) (leq_nat h1 h2) w))

theorem axis_within_refl (l : Nat) (h : Nat) : IsTrue (axis_within l h l h) =
  (proof intro for bool_and)
    (leq_nat l l)
    (leq_nat h h)
    ((proof refl for leq_nat) l)
    ((proof refl for leq_nat) h)

theorem axis_within_trans
      (l1 : Nat) (h1 : Nat) (l2 : Nat) (h2 : Nat) (l3 : Nat) (h3 : Nat)
    : IsTrue (axis_within l1 h1 l2 h2)
      → IsTrue (axis_within l2 h2 l3 h3)
      → IsTrue (axis_within l1 h1 l3 h3) =
  λw12.
    λw23.
      (proof intro for bool_and)
        (leq_nat l3 l1)
        (leq_nat h1 h3)
        ((proof trans for leq_nat)
          l3
          l2
          l1
          ((proof left for bool_and) (leq_nat l3 l2) (leq_nat h2 h3) w23)
          ((proof left for bool_and) (leq_nat l2 l1) (leq_nat h1 h2) w12))
        ((proof trans for leq_nat)
          h1
          h2
          h3
          ((proof right for bool_and) (leq_nat l2 l1) (leq_nat h1 h2) w12)
          ((proof right for bool_and) (leq_nat l3 l2) (leq_nat h2 h3) w23))

theorem axis_within_antisym_low
      (l1 : Nat) (h1 : Nat) (l2 : Nat) (h2 : Nat)
    : IsTrue (axis_within l1 h1 l2 h2) → IsTrue (axis_within l2 h2 l1 h1) → Equal Nat l1 l2 =
  λw12.
    λw21.
      (proof antisym for leq_nat)
        l1
        l2
        ((proof left for bool_and) (leq_nat l1 l2) (leq_nat h2 h1) w21)
        ((proof left for bool_and) (leq_nat l2 l1) (leq_nat h1 h2) w12)

theorem axis_within_antisym_high
      (l1 : Nat) (h1 : Nat) (l2 : Nat) (h2 : Nat)
    : IsTrue (axis_within l1 h1 l2 h2) → IsTrue (axis_within l2 h2 l1 h1) → Equal Nat h1 h2 =
  λw12.
    λw21.
      (proof antisym for leq_nat)
        h1
        h2
        ((proof right for bool_and) (leq_nat l2 l1) (leq_nat h1 h2) w12)
        ((proof right for bool_and) (leq_nat l1 l2) (leq_nat h2 h1) w21)

theorem axis_within_meet
      (l : Nat) (h : Nat) (l2 : Nat) (h2 : Nat) (l3 : Nat) (h3 : Nat)
    : IsTrue (axis_within l h l2 h2)
      → IsTrue (axis_within l h l3 h3)
      → IsTrue (axis_within l h (max l2 l3) (min h2 h3)) =
  λw2.
    λw3.
      (proof intro for bool_and)
        (leq_nat (max l2 l3) l)
        (leq_nat h (min h2 h3))
        ((proof least for max)
          l
          l2
          l3
          ((proof left for bool_and) (leq_nat l2 l) (leq_nat h h2) w2)
          ((proof left for bool_and) (leq_nat l3 l) (leq_nat h h3) w3))
        ((proof greatest for min)
          h
          h2
          h3
          ((proof right for bool_and) (leq_nat l2 l) (leq_nat h h2) w2)
          ((proof right for bool_and) (leq_nat l3 l) (leq_nat h h3) w3))

theorem axis_within_join
      (l2 : Nat) (h2 : Nat) (l3 : Nat) (h3 : Nat) (l : Nat) (h : Nat)
    : IsTrue (axis_within l2 h2 l h)
      → IsTrue (axis_within l3 h3 l h)
      → IsTrue (axis_within (min l2 l3) (max h2 h3) l h) =
  λw2.
    λw3.
      (proof intro for bool_and)
        (leq_nat l (min l2 l3))
        (leq_nat (max h2 h3) h)
        ((proof greatest for min)
          l
          l2
          l3
          ((proof left for bool_and) (leq_nat l l2) (leq_nat h2 h) w2)
          ((proof left for bool_and) (leq_nat l l3) (leq_nat h3 h) w3))
        ((proof least for max)
          h
          h2
          h3
          ((proof right for bool_and) (leq_nat l l2) (leq_nat h2 h) w2)
          ((proof right for bool_and) (leq_nat l l3) (leq_nat h3 h) w3))

theorem axis_corner_low
      (l : Nat) (h : Nat) (x : Nat)
    : IsTrue (axis_contains l h x) → IsTrue (axis_contains l h l) =
  λa.
    (proof intro for bool_and)
      (leq_nat l l)
      (leq_nat l h)
      ((proof refl for leq_nat) l)
      ((proof trans for leq_nat)
        l
        x
        h
        ((proof left for bool_and) (leq_nat l x) (leq_nat x h) a)
        ((proof right for bool_and) (leq_nat l x) (leq_nat x h) a))

theorem axis_corner_high
      (l : Nat) (h : Nat) (x : Nat)
    : IsTrue (axis_contains l h x) → IsTrue (axis_contains l h h) =
  λa.
    (proof intro for bool_and)
      (leq_nat l h)
      (leq_nat h h)
      ((proof trans for leq_nat)
        l
        x
        h
        ((proof left for bool_and) (leq_nat l x) (leq_nat x h) a)
        ((proof right for bool_and) (leq_nat l x) (leq_nat x h) a))
      ((proof refl for leq_nat) h)

theorem area_intersect_left
      (b : Box) (c : Box)
    : IsTrue (leq_nat (area (intersect b c)) (area b)) =
  area_inside (intersect b c) b (intersect_inside_left b c)

theorem area_intersect_right
      (b : Box) (c : Box)
    : IsTrue (leq_nat (area (intersect b c)) (area c)) =
  area_inside (intersect b c) c (intersect_inside_right b c)

theorem axis_span_within
      (li : Nat) (hi : Nat) (lo : Nat) (ho : Nat)
    : IsTrue (bool_and (leq_nat lo li) (leq_nat hi ho))
      → IsTrue (leq_nat (axis_span li hi) (axis_span lo ho)) =
  λh.
    axis_span_mono
      li
      hi
      lo
      ho
      ((proof left for bool_and) (leq_nat lo li) (leq_nat hi ho) h)
      ((proof right for bool_and) (leq_nat lo li) (leq_nat hi ho) h)

theorem mul_both_mono
      (ix : Nat) (ox : Nat) (iy : Nat) (oy : Nat)
    : IsTrue (leq_nat ix ox)
      → IsTrue (leq_nat iy oy)
      → IsTrue (leq_nat (mul ix iy) (mul ox oy)) =
  λhx.
    λhy.
      (proof trans for leq_nat)
        (mul ix iy)
        (mul ox iy)
        (mul ox oy)
        (mul_right_mono_any ix ox iy hx)
        (mul_left_mono_any iy oy ox hy)

theorem mul_left_mono_any
      (a : Nat) (b : Nat) (k : Nat)
    : IsTrue (leq_nat a b) → IsTrue (leq_nat (mul k a) (mul k b)) =
  λh.
    J
      (λx _. IsTrue (leq_nat x (mul k b)))
      (J
        (λy _. IsTrue (leq_nat (mul a k) y))
        (mul_right_mono_any a b k h)
        (sym Nat (mul k b) (mul b k) ((proof comm for mul) k b)))
      (sym Nat (mul k a) (mul a k) ((proof comm for mul) k a))

theorem mul_right_mono_any
      (a : Nat) (b : Nat) (k : Nat)
    : IsTrue (leq_nat a b) → IsTrue (leq_nat (mul a k) (mul b k)) =
  match k {
    Zero ↦ λh. Proved;
    Suc k2 ↦ λh. leq_nat_mul_right_mono a b k2 h
  }

theorem axis_span_mono
      (li : Nat) (hi : Nat) (lo : Nat) (ho : Nat)
    : IsTrue (leq_nat lo li)
      → IsTrue (leq_nat hi ho)
      → IsTrue (leq_nat (axis_span li hi) (axis_span lo ho)) =
  λhl.
    λhh.
      (proof trans for leq_nat)
        (axis_span li hi)
        (sub (Suc ho) li)
        (axis_span lo ho)
        ((proof left_mono for sub) (Suc hi) (Suc ho) li hh)
        ((proof right_antitone for sub) (Suc ho) lo li hl)

theorem axis_span_inverted
      (lo : Nat) (hi : Nat)
    : IsTrue (leq_nat (Suc hi) lo) → Equal Nat (axis_span lo hi) Zero =
  λh. (proof saturates for sub) (Suc hi) lo h

theorem sub_chain_add
      (a : Nat)
    : (b : Nat)
      → (c : Nat)
      → IsTrue (leq_nat a b)
      → IsTrue (leq_nat b c)
      → Equal Nat (add (sub b a) (sub c b)) (sub c a) =
  match a {
    Zero ↦
      λb.
        λc.
          λhab.
            λhbc.
              trans
                Nat
                (add b (sub c b))
                (add (sub c b) b)
                c
                ((proof comm for add) b (sub c b))
                ((proof add_cancel for sub) b c hbc);
    Suc a2 ↦
      λb.
        match b {
          Zero ↦ λc. λhab. absurd hab;
          Suc b2 ↦
            λc.
              match c {
                Zero ↦ λhab. λhbc. absurd hbc;
                Suc c2 ↦ λhab. λhbc. sub_chain_add a2 b2 c2 hab hbc
              }
        }
  }

theorem axis_span_point (n : Nat) : Equal Nat (axis_span n n) (Suc Zero) =
  match n {
    Zero ↦ Proved;
    Suc rest ↦ axis_span_point rest
  }

theorem axis_span_translate
      (lo : Nat) (hi : Nat) (d : Nat)
    : Equal Nat (axis_span (add lo d) (add hi d)) (axis_span lo hi) =
  match d {
    Zero ↦ Refl;
    Suc k ↦ axis_span_translate lo hi k
  }

theorem axis_contains_translate
      (lo : Nat) (hi : Nat) (x : Nat) (d : Nat)
    : Equal Bool (axis_contains (add lo d) (add hi d) (add x d)) (axis_contains lo hi x) =
  match d {
    Zero ↦ Refl;
    Suc k ↦ axis_contains_translate lo hi x k
  }

theorem axis_corner_from_span
      (l : Nat) (h : Nat)
    : IsTrue (leq_nat (Suc Zero) (axis_span l h)) → IsTrue (axis_contains l h l) =
  λp.
    (proof intro for bool_and)
      (leq_nat l l)
      (leq_nat l h)
      ((proof refl for leq_nat) l)
      (axis_span_positive_orders l h p)

theorem axis_span_positive_orders
      (l : Nat)
    : (h : Nat) → IsTrue (leq_nat (Suc Zero) (axis_span l h)) → IsTrue (leq_nat l h) =
  match l {
    Zero ↦ λh. λp. Proved;
    Suc l2 ↦
      λh.
        match h {
          Zero ↦
            match l2 {
              Zero ↦ λp. absurd p;
              Suc l3 ↦ λp. absurd p
            };
          Suc h2 ↦ λp. axis_span_positive_orders l2 h2 p
        }
  }

theorem mul_positive_left
      (a : Nat) (b : Nat)
    : IsTrue (leq_nat (Suc Zero) (mul a b)) → IsTrue (leq_nat (Suc Zero) a) =
  match a {
    Zero ↦ λp. J (λx _. IsTrue (leq_nat (Suc Zero) x)) p ((proof zero_l for mul) b);
    Suc a2 ↦ λp. Proved
  }

theorem mul_positive_right
      (a : Nat) (b : Nat)
    : IsTrue (leq_nat (Suc Zero) (mul a b)) → IsTrue (leq_nat (Suc Zero) b) =
  match b {
    Zero ↦ λp. absurd p;
    Suc b2 ↦ λp. Proved
  }

theorem axis_meet_span_left
      (l1 : Nat) (h1 : Nat) (l2 : Nat) (h2 : Nat)
    : IsTrue (leq_nat (axis_span (max l1 l2) (min h1 h2)) (axis_span l1 h1)) =
  axis_span_mono
    (max l1 l2)
    (min h1 h2)
    l1
    h1
    ((proof left_leq for max) l1 l2)
    ((proof leq_left for min) h1 h2)

theorem axis_meet_span_right
      (l1 : Nat) (h1 : Nat) (l2 : Nat) (h2 : Nat)
    : IsTrue (leq_nat (axis_span (max l1 l2) (min h1 h2)) (axis_span l2 h2)) =
  axis_span_mono
    (max l1 l2)
    (min h1 h2)
    l2
    h2
    ((proof right_leq for max) l1 l2)
    ((proof leq_right for min) h1 h2)

theorem axis_span_join_meet
      (l1 : Nat) (h1 : Nat) (l2 : Nat) (h2 : Nat)
    : IsTrue
        (leq_nat
          (add (axis_span l1 h1) (axis_span l2 h2))
          (add (axis_span (min l1 l2) (max h1 h2)) (axis_span (max l1 l2) (min h1 h2)))) =
  sub_join_meet l1 l2 (Suc h1) (Suc h2)

theorem sub_join_meet
      (l1 : Nat)
    : (l2 : Nat)
      → (a1 : Nat)
      → (a2 : Nat)
      → IsTrue
        (leq_nat
          (add (sub a1 l1) (sub a2 l2))
          (add (sub (max a1 a2) (min l1 l2)) (sub (min a1 a2) (max l1 l2)))) =
  match l1 {
    Zero ↦ λl2. λa1. λa2. sub_join_low a1 a2 l2;
    Suc k1 ↦
      λl2.
        match l2 {
          Zero ↦
            λa1.
              λa2.
                leq_nat_eq_left
                  (add (sub a1 (Suc k1)) a2)
                  (add a2 (sub a1 (Suc k1)))
                  (add (max a1 a2) (sub (min a1 a2) (Suc k1)))
                  ((proof comm for add) (sub a1 (Suc k1)) a2)
                  (leq_nat_eq_right
                    (add a2 (sub a1 (Suc k1)))
                    (add (max a2 a1) (sub (min a2 a1) (Suc k1)))
                    (add (max a1 a2) (sub (min a1 a2) (Suc k1)))
                    (sub_join_low a2 a1 (Suc k1))
                    (trans
                      Nat
                      (add (max a2 a1) (sub (min a2 a1) (Suc k1)))
                      (add (max a1 a2) (sub (min a2 a1) (Suc k1)))
                      (add (max a1 a2) (sub (min a1 a2) (Suc k1)))
                      (cong
                        Nat
                        Nat
                        (max a2 a1)
                        (max a1 a2)
                        (add_right (sub (min a2 a1) (Suc k1)))
                        ((proof comm for max) a2 a1))
                      (cong
                        Nat
                        Nat
                        (min a2 a1)
                        (min a1 a2)
                        (add_sub_after (max a1 a2) (Suc k1))
                        ((proof comm for min) a2 a1))));
          Suc k2 ↦
            λa1.
              match a1 {
                Zero ↦
                  λa2.
                    leq_nat_eq_left
                      (add Zero (sub a2 (Suc k2)))
                      (sub a2 (Suc k2))
                      (sub a2 (Suc (min k1 k2)))
                      ((proof zero_l for add) (sub a2 (Suc k2)))
                      ((proof right_antitone for sub)
                        a2
                        (Suc (min k1 k2))
                        (Suc k2)
                        ((proof leq_right for min) k1 k2));
                Suc x ↦
                  λa2.
                    match a2 {
                      Zero ↦
                        (proof right_antitone for sub)
                          x
                          (min k1 k2)
                          k1
                          ((proof leq_left for min) k1 k2);
                      Suc y ↦ sub_join_meet k1 k2 x y
                    }
              }
        }
  }

theorem sub_join_low
      (a1 : Nat)
    : (a2 : Nat)
      → (l : Nat)
      → IsTrue (leq_nat (add a1 (sub a2 l)) (add (max a1 a2) (sub (min a1 a2) l))) =
  match a1 {
    Zero ↦
      λa2.
        λl.
          match l {
            Zero ↦
              leq_nat_eq_left
                (add Zero a2)
                a2
                a2
                ((proof zero_l for add) a2)
                ((proof refl for leq_nat) a2);
            Suc l2 ↦
              leq_nat_eq_left
                (add Zero (sub a2 (Suc l2)))
                (sub a2 (Suc l2))
                a2
                ((proof zero_l for add) (sub a2 (Suc l2)))
                ((proof leq_left for sub) a2 (Suc l2))
          };
    Suc x ↦
      λa2.
        match a2 {
          Zero ↦ λl. (proof refl for leq_nat) (add (Suc x) (sub Zero l));
          Suc y ↦
            λl.
              match l {
                Zero ↦
                  leq_nat_suc_add_lift
                    x
                    (Suc y)
                    (max x y)
                    (Suc (min x y))
                    (sub_join_low x y Zero);
                Suc l2 ↦
                  leq_nat_suc_add_lift
                    x
                    (sub y l2)
                    (max x y)
                    (sub (min x y) l2)
                    (sub_join_low x y l2)
              }
        }
  }

fn add_sub_after (c : Nat) (l : Nat) (m : Nat) : Nat = add c (sub m l)

theorem leq_nat_eq_left
      (x : Nat) (y : Nat) (z : Nat)
    : Equal Nat x y → IsTrue (leq_nat y z) → IsTrue (leq_nat x z) =
  λe. λh. J (λw _. IsTrue (leq_nat w z)) h (sym Nat x y e)

theorem leq_nat_suc_add_lift
      (x : Nat) (u : Nat) (y : Nat) (v : Nat)
    : IsTrue (leq_nat (add x u) (add y v)) → IsTrue (leq_nat (add (Suc x) u) (add (Suc y) v)) =
  λh.
    leq_nat_eq_left
      (add (Suc x) u)
      (Suc (add x u))
      (add (Suc y) v)
      ((proof suc_l for add) x u)
      (leq_nat_eq_right
        (Suc (add x u))
        (Suc (add y v))
        (add (Suc y) v)
        h
        (sym Nat (add (Suc y) v) (Suc (add y v)) ((proof suc_l for add) y v)))

theorem leq_nat_add_cancel_r
      (x : Nat) (y : Nat) (i : Nat)
    : IsTrue (leq_nat (add x i) (add y i)) → IsTrue (leq_nat x y) =
  match i {
    Zero ↦ λh. h;
    Suc i2 ↦ λh. leq_nat_add_cancel_r x y i2 h
  }

theorem span_product_bound
      (i : Nat) (b : Nat) (c : Nat) (h : Nat) (j : Nat) (e : Nat) (f : Nat) (k : Nat)
    : IsTrue (leq_nat i b)
      → IsTrue (leq_nat i c)
      → IsTrue (leq_nat (add b c) (add h i))
      → IsTrue (leq_nat j e)
      → IsTrue (leq_nat j f)
      → IsTrue (leq_nat (add e f) (add k j))
      → IsTrue (leq_nat (add (mul b e) (mul c f)) (add (mul h k) (mul i j))) =
  λib.
    λic.
      λhull_x.
        λje.
          λjf.
            λhull_y.
              J
                (λx _. IsTrue (leq_nat (add (mul b e) (mul c x)) (add (mul h k) (mul i j))))
                (J
                  (λx _.
                    IsTrue
                      (leq_nat
                        (add (mul b x) (mul c (add (sub f j) j)))
                        (add (mul h k) (mul i j))))
                  (J
                    (λx _.
                      IsTrue
                        (leq_nat
                          (add (mul b (add (sub e j) j)) (mul x (add (sub f j) j)))
                          (add (mul h k) (mul i j))))
                    (J
                      (λx _.
                        IsTrue
                          (leq_nat
                            (add
                              (mul x (add (sub e j) j))
                              (mul (add (sub c i) i) (add (sub f j) j)))
                            (add (mul h k) (mul i j))))
                      (excess_product_bound
                        i
                        (sub b i)
                        (sub c i)
                        h
                        j
                        (sub e j)
                        (sub f j)
                        k
                        (excess_hull_bound
                          i
                          (sub b i)
                          (sub c i)
                          h
                          b
                          c
                          ((proof add_cancel for sub) i b ib)
                          ((proof add_cancel for sub) i c ic)
                          hull_x)
                        (excess_hull_bound
                          j
                          (sub e j)
                          (sub f j)
                          k
                          e
                          f
                          ((proof add_cancel for sub) j e je)
                          ((proof add_cancel for sub) j f jf)
                          hull_y))
                      ((proof add_cancel for sub) i b ib))
                    ((proof add_cancel for sub) i c ic))
                  ((proof add_cancel for sub) j e je))
                ((proof add_cancel for sub) j f jf)

theorem excess_hull_bound
      (i : Nat) (p : Nat) (q : Nat) (h : Nat) (b : Nat) (c : Nat)
    : Equal Nat (add p i) b
      → Equal Nat (add q i) c
      → IsTrue (leq_nat (add b c) (add h i))
      → IsTrue (leq_nat (add (add p i) q) h) =
  λeb.
    λec.
      λhull.
        leq_nat_add_cancel_r
          (add (add p i) q)
          h
          i
          (leq_nat_eq_left
            (add (add (add p i) q) i)
            (add (add p i) (add q i))
            (add h i)
            (sym
              Nat
              (add (add p i) (add q i))
              (add (add (add p i) q) i)
              ((proof assoc for add) (add p i) q i))
            (J
              (λx _. IsTrue (leq_nat (add (add p i) x) (add h i)))
              (J (λx _. IsTrue (leq_nat (add x c) (add h i))) hull (sym Nat (add p i) b eb))
              (sym Nat (add q i) c ec)))

fn add_two_after (u : Nat) (v : Nat) (m : Nat) : Nat = add (add m u) v

theorem excess_product_bound
      (i : Nat) (p : Nat) (q : Nat) (h : Nat) (j : Nat) (r : Nat) (s : Nat) (k : Nat)
    : IsTrue (leq_nat (add (add p i) q) h)
      → IsTrue (leq_nat (add (add r j) s) k)
      → IsTrue
        (leq_nat
          (add (mul (add p i) (add r j)) (mul (add q i) (add s j)))
          (add (mul h k) (mul i j))) =
  λhx.
    λhy.
      (proof trans for leq_nat)
        (add (mul (add p i) (add r j)) (mul (add q i) (add s j)))
        (add (mul (add (add p i) q) (add (add r j) s)) (mul i j))
        (add (mul h k) (mul i j))
        (leq_nat_eq_right
          (add (mul (add p i) (add r j)) (mul (add q i) (add s j)))
          (add
            (mul (add p i) (add r j))
            (add (add (mul (add p i) s) (mul q (add (add r j) s))) (mul i j)))
          (add (mul (add (add p i) q) (add (add r j) s)) (mul i j))
          (leq_nat_add_mono_right
            (mul (add p i) (add r j))
            (mul (add q i) (add s j))
            (add (add (mul (add p i) s) (mul q (add (add r j) s))) (mul i j))
            (corner_excess_bound i p q j r s))
          (sym
            Nat
            (add (mul (add (add p i) q) (add (add r j) s)) (mul i j))
            (add
              (mul (add p i) (add r j))
              (add (add (mul (add p i) s) (mul q (add (add r j) s))) (mul i j)))
            (hull_product_expand i p q j r s)))
        (leq_nat_add_mono_left
          (mul (add (add p i) q) (add (add r j) s))
          (mul h k)
          (mul i j)
          (mul_both_mono (add (add p i) q) h (add (add r j) s) k hx hy))

theorem hull_product_expand
      (i : Nat) (p : Nat) (q : Nat) (j : Nat) (r : Nat) (s : Nat)
    : Equal Nat
        (add (mul (add (add p i) q) (add (add r j) s)) (mul i j))
        (add
          (mul (add p i) (add r j))
          (add (add (mul (add p i) s) (mul q (add (add r j) s))) (mul i j))) =
  trans
    Nat
    (add (mul (add (add p i) q) (add (add r j) s)) (mul i j))
    (add (add (mul (add p i) (add (add r j) s)) (mul q (add (add r j) s))) (mul i j))
    (add
      (mul (add p i) (add r j))
      (add (add (mul (add p i) s) (mul q (add (add r j) s))) (mul i j)))
    (cong
      Nat
      Nat
      (mul (add (add p i) q) (add (add r j) s))
      (add (mul (add p i) (add (add r j) s)) (mul q (add (add r j) s)))
      (add_right (mul i j))
      (mul_add_distrib_l (add p i) q (add (add r j) s)))
    (trans
      Nat
      (add (add (mul (add p i) (add (add r j) s)) (mul q (add (add r j) s))) (mul i j))
      (add
        (add (add (mul (add p i) (add r j)) (mul (add p i) s)) (mul q (add (add r j) s)))
        (mul i j))
      (add
        (mul (add p i) (add r j))
        (add (add (mul (add p i) s) (mul q (add (add r j) s))) (mul i j)))
      (cong
        Nat
        Nat
        (mul (add p i) (add (add r j) s))
        (add (mul (add p i) (add r j)) (mul (add p i) s))
        (add_two_after (mul q (add (add r j) s)) (mul i j))
        (mul_add_distrib_r (add p i) (add r j) s))
      (trans
        Nat
        (add
          (add (add (mul (add p i) (add r j)) (mul (add p i) s)) (mul q (add (add r j) s)))
          (mul i j))
        (add
          (add (mul (add p i) (add r j)) (add (mul (add p i) s) (mul q (add (add r j) s))))
          (mul i j))
        (add
          (mul (add p i) (add r j))
          (add (add (mul (add p i) s) (mul q (add (add r j) s))) (mul i j)))
        (cong
          Nat
          Nat
          (add (add (mul (add p i) (add r j)) (mul (add p i) s)) (mul q (add (add r j) s)))
          (add (mul (add p i) (add r j)) (add (mul (add p i) s) (mul q (add (add r j) s))))
          (add_right (mul i j))
          (sym
            Nat
            (add (mul (add p i) (add r j)) (add (mul (add p i) s) (mul q (add (add r j) s))))
            (add (add (mul (add p i) (add r j)) (mul (add p i) s)) (mul q (add (add r j) s)))
            ((proof assoc for add)
              (mul (add p i) (add r j))
              (mul (add p i) s)
              (mul q (add (add r j) s)))))
        (sym
          Nat
          (add
            (mul (add p i) (add r j))
            (add (add (mul (add p i) s) (mul q (add (add r j) s))) (mul i j)))
          (add
            (add (mul (add p i) (add r j)) (add (mul (add p i) s) (mul q (add (add r j) s))))
            (mul i j))
          ((proof assoc for add)
            (mul (add p i) (add r j))
            (add (mul (add p i) s) (mul q (add (add r j) s)))
            (mul i j)))))

theorem corner_excess_bound
      (i : Nat) (p : Nat) (q : Nat) (j : Nat) (r : Nat) (s : Nat)
    : IsTrue
        (leq_nat
          (mul (add q i) (add s j))
          (add (add (mul (add p i) s) (mul q (add (add r j) s))) (mul i j))) =
  leq_nat_eq_left
    (mul (add q i) (add s j))
    (add (add (mul i s) (add (mul q s) (mul q j))) (mul i j))
    (add (add (mul (add p i) s) (mul q (add (add r j) s))) (mul i j))
    (corner_product_expand i q j s)
    (leq_nat_add_mono_left
      (add (mul i s) (add (mul q s) (mul q j)))
      (add (mul (add p i) s) (mul q (add (add r j) s)))
      (mul i j)
      (leq_nat_add_mono
        (mul i s)
        (mul (add p i) s)
        (add (mul q s) (mul q j))
        (mul q (add (add r j) s))
        (mul_right_mono_any i (add p i) s (leq_nat_add_right_bound p i))
        (leq_nat_eq_left
          (add (mul q s) (mul q j))
          (add (mul q j) (mul q s))
          (mul q (add (add r j) s))
          ((proof comm for add) (mul q s) (mul q j))
          (leq_nat_eq_right
            (add (mul q j) (mul q s))
            (add (mul q (add r j)) (mul q s))
            (mul q (add (add r j) s))
            (leq_nat_add_mono_left
              (mul q j)
              (mul q (add r j))
              (mul q s)
              (mul_left_mono_any j (add r j) q (leq_nat_add_right_bound r j)))
            (sym
              Nat
              (mul q (add (add r j) s))
              (add (mul q (add r j)) (mul q s))
              (mul_add_distrib_r q (add r j) s))))))

theorem corner_product_expand
      (i : Nat) (q : Nat) (j : Nat) (s : Nat)
    : Equal Nat
        (mul (add q i) (add s j))
        (add (add (mul i s) (add (mul q s) (mul q j))) (mul i j)) =
  trans
    Nat
    (mul (add q i) (add s j))
    (add (add (mul q s) (mul i s)) (add (mul q j) (mul i j)))
    (add (add (mul i s) (add (mul q s) (mul q j))) (mul i j))
    (trans
      Nat
      (mul (add q i) (add s j))
      (add (mul (add q i) s) (mul (add q i) j))
      (add (add (mul q s) (mul i s)) (add (mul q j) (mul i j)))
      (mul_add_distrib_r (add q i) s j)
      (trans
        Nat
        (add (mul (add q i) s) (mul (add q i) j))
        (add (add (mul q s) (mul i s)) (mul (add q i) j))
        (add (add (mul q s) (mul i s)) (add (mul q j) (mul i j)))
        (cong
          Nat
          Nat
          (mul (add q i) s)
          (add (mul q s) (mul i s))
          (add_right (mul (add q i) j))
          (mul_add_distrib_l q i s))
        (cong
          Nat
          Nat
          (mul (add q i) j)
          (add (mul q j) (mul i j))
          (add (add (mul q s) (mul i s)))
          (mul_add_distrib_l q i j))))
    (trans
      Nat
      (add (add (mul q s) (mul i s)) (add (mul q j) (mul i j)))
      (add (add (add (mul q s) (mul i s)) (mul q j)) (mul i j))
      (add (add (mul i s) (add (mul q s) (mul q j))) (mul i j))
      ((proof assoc for add) (add (mul q s) (mul i s)) (mul q j) (mul i j))
      (cong
        Nat
        Nat
        (add (add (mul q s) (mul i s)) (mul q j))
        (add (mul i s) (add (mul q s) (mul q j)))
        (add_right (mul i j))
        (trans
          Nat
          (add (add (mul q s) (mul i s)) (mul q j))
          (add (add (mul i s) (mul q s)) (mul q j))
          (add (mul i s) (add (mul q s) (mul q j)))
          (cong
            Nat
            Nat
            (add (mul q s) (mul i s))
            (add (mul i s) (mul q s))
            (add_right (mul q j))
            ((proof comm for add) (mul q s) (mul i s)))
          (sym
            Nat
            (add (mul i s) (add (mul q s) (mul q j)))
            (add (add (mul i s) (mul q s)) (mul q j))
            ((proof assoc for add) (mul i s) (mul q s) (mul q j))))))

fn axis_span (lo : Nat) (hi : Nat) : Nat = sub (Suc hi) lo
```

## 3. Using it

Constructing a box does not require a validity premise. Both endpoints
belong to this example's closed unit square:

```ken example
const box_lower : Point = MkPoint Zero Zero

const box_upper : Point = MkPoint (Suc Zero) (Suc Zero)

const unit_box : Box = MkBox box_lower box_upper

theorem unit_box_includes_upper : Equal Bool (contains unit_box box_upper) True = Proved
```

Intersecting separated boxes still produces a `Box`: its inverted corners
express the empty result. `manhattan` on points `(1,4)` and `(3,1)` yields
five, with a contribution from each axis. The checked
[seed client](../../../../conformance/stdlib/geometry/seed-nat-box.md)
constructs these cases independently of the operations under test.

A detour from `(0,0)` through `(3,2)` to `(1,1)` is strictly longer
than the direct route: its legs sum to eight, while the direct distance
is two. `manhattan_triangle` supplies the general bound, not just the
closed observation. From zero distance, `manhattan_zero_equal` lets a
client recover equality of points:

```ken example
const metric_origin : Point = MkPoint Zero Zero

theorem metric_origin_self : Equal Point metric_origin metric_origin =
  manhattan_zero_equal metric_origin metric_origin (manhattan_self metric_origin)
```

The checked
[metric seed](../../../../conformance/stdlib/geometry/seed-manhattan-metric.md)
includes both strict and tight detours and separately rejects the false
reverse bound and a zero distance between distinct points.

`inside` compares the corners of two boxes, not just their sets of points.
It recognizes a nested box and an inverted one whose corners still fit
inside the outer box. The
[containment seed](../../../../conformance/stdlib/geometry/seed-box-containment.md)
checks both, intersections inside each input, and both inputs inside their
hull. It also refuses an inner box's claim to fit inside a strictly
smaller box.

`area` counts inclusive natural positions: a point box has area one, while
a box spanning three positions on each axis has area nine. Either inverted
axis makes the area zero, regardless of the other axis. The
[area seed](../../../../conformance/stdlib/geometry/seed-box-area.md)
checks both axis cases and a nested pair with areas four and nine. The
three public laws establish the corresponding general properties, not just
these closed values.

The [inclusion-order seed](../../../../conformance/stdlib/geometry/seed-box-inside-order.md)
checks transitivity from an inverted box, a box inside an intersection, and a
hull contained in another box despite an inverted operand. Its three reversed
claims are refused on the same closed inputs. The generic order laws apply to
all boxes, not only those fixtures.

## 4. Laws & proofs

`intersect_sound` projects both coordinate witnesses from an intersection,
then transports each lower and upper comparison through the corresponding
`max` and `min` bounds. `intersect_complete` combines membership in both
inputs using the existing checked tightness laws `max::least` and
`min::greatest`; it never clones those proofs. The two hull laws separately
transport membership from the left and right inputs to their wider bounds.

`manhattan_symm` commutes each axis distance's two subtraction terms and
lifts those equalities through addition with `cong` and `trans`.
`manhattan_self` uses the existing checked subtraction self-zero proof on
each axis. `manhattan_triangle` proves each axis's saturating-subtraction
triangle by induction, adds the two bounds monotonically, and reorders
addition to match the distance definition. `manhattan_zero_equal` splits
a zero sum into zero per-axis distances, derives equality of both
coordinates by induction, and lifts them into point equality with `cong`.
`manhattan_box_diameter` projects the four coordinate comparisons from both
memberships, bounds each saturated difference by the box's own span on that
axis with subtraction monotonicity and antitonicity, and adds the two axis
bounds monotonically. `manhattan::translate` lifts the cancellation of each
shared offset through the sum of the two axis distances, then joins the two
rewrites with `trans`. The private `axis_distance_translate` recurses on the
offset: zero leaves the coordinates unchanged, and a successor adds one to
both ends of each saturated subtraction, which cancels by reduction. No
ordering premise is needed. Scaling is different: doubling every coordinate
of `(0, 0)` and `(1, 0)` changes the distance from one to two.
`manhattan::scale` gives the exact change: multiplying both points'
coordinates by the same factor `k` multiplies the distance by `k`. The
private `axis_distance_scale` uses `mul_sub_distrib_l` for each saturated
subtraction and `mul_add_distrib_l` for their sum. The public proof then
combines the two scaled axis distances using `mul_add_distrib_l` again.
`manhattan_between_additive` projects membership onto both axes and splits
both distances at the waypoint. The per-axis proof reduces three positive
coordinates to their predecessors, using symmetry when the second endpoint
is zero. `add_medial` then regroups the four distances into the two legs.

`contains_lo_corner` and `contains_hi_corner` project both axis memberships
from the point witness, apply the corresponding private
per-axis corner lemmas, then reassemble the corner memberships with `bool_and`.
Together with `manhattan_box_diameter`, they show the distance bound is attained
by the two stored corners whenever the box contains a point.
`contains_point_box` needs no witness: each axis of `MkBox p p` contains its
own coordinate by `leq_nat` reflexivity. Conversely, from a member `q` of
that point box, `contains_point_box_equal` projects both axis memberships.
The private `axis_point_equal` uses checked `leq_nat` antisymmetry on the two
comparisons from each axis, and the existing private `point_equal` assembles
`Equal Point q p`. The premise is membership in the point box, not merely
membership in a wider box.

The private `axis_meet_*` and `axis_join_*` lemmas keep the coordinate
arguments of the box laws explicit. The two associativity proofs reuse
`max::assoc` on the lower corners and `min::assoc` on the upper corners
for intersection, reversing those selectors for hull. `point_equal` and
`box_equal` assemble structural box equality; none of the thirty-eight
pre-area public laws identifies boxes by their sets of members. Both
mixed absorption proofs keep their shared box as the left operand.
`intersect_hull_absorb` uses `max::absorb` to restore its lower coordinates
and `min::absorb` for its upper coordinates; `hull_intersect_absorb` uses
the opposite selectors. `point_equal` and `box_equal` assemble the four
coordinate equalities into structural `Equal Box`, including when a box
has inverted corners and no member. `intersect_idempotent` and
`hull_idempotent` compose the two public absorption laws using `sym`,
`cong` and `trans`; no Nat selector or validity premise is needed.

`inside_sound` transports point membership along the four corner comparisons
of `inside`; `inside_refl` uses checked order reflexivity, including for
inverted boxes. The two intersection laws use the respective `max` and `min`
bounds, while the hull laws use the opposite extrema. `inside_complete`
requires a point in the inner box before deriving its two corner witnesses;
pointwise inclusion alone would be vacuous for an inverted inner box. The
private `axis_within` and per-axis lemmas keep these distinctions explicit.
A client with `contains c p` can derive `inside (MkBox p p) c` by taking `p`
as the witness for `inside_complete`: every member of the point box equals
`p`, so `cong` transports membership in `c` to that member. `area_inside`
and `area_point_box` then give a positive lower bound on `area c`.
Conversely, `area_positive_contains_lo_corner` gives a member from positive
area: the low corner. Thus positive area and having a member coincide. The
high corner follows without another export by applying `contains_hi_corner`
to the low-corner witness. The point-box inclusion and area lower-bound
uses are checked by a generic package client rather than exported as two
further laws.

`inside_trans` composes lower and upper comparisons along each axis, including
for inverted boxes. `inside_antisym` applies checked Nat antisymmetry to both
comparisons on each axis and assembles structural box equality through the
private `box_equal`. It needs no validity premise and identifies inverted
boxes only when their stored corners agree. `intersect_greatest` combines the
lower bounds with the checked `max` least law and the upper bounds with
the checked `min` greatest law. `hull_least` combines them in the opposite
direction. Private per-axis proofs and `bool_and` introduction assemble
these generic corner-order laws without changing intersection or hull.
`intersect_eq_of_inside` and `hull_eq_of_inside` apply `inside_antisym`
to those bounds. A box inside an outer box is inside their intersection
by `intersect_greatest` with `inside_refl`, and the intersection is
inside it by `intersect_inside_left`. The hull law is dual, through
`hull_least` and `inside_hull_right`. Neither needs a Nat selector law
or a validity premise.

`intersect_monotone` applies `intersect_greatest` to two `inside_trans`
chains through the intersection bounds, and
`hull_monotone` applies `hull_least` to two chains through the hull bounds.
Neither needs a match, a Nat lemma or a validity premise.

`area_inside` bounds each inner inclusive span by its outer span using
monotonicity and antitonicity of saturating subtraction, then combines the
bounds with multiplication monotonicity, including zero factors. The
subtraction monotonicity and antitonicity proofs now come from
`Data.Numeric.Nat.Order` rather than local copies. An inverted outer box
needs no added premise: `inside` forces the inner box
to be inverted on that axis too. `area_inverted_x` and `area_inverted_y`
use the checked saturation law separately for either axis. `area_point_box`
rewrites each factor with the private `axis_span_point`; the closed product
`mul (Suc Zero) (Suc Zero)` then reduces to one. For
`area_positive_contains_lo_corner`, positive area gives a positive span on
each axis through the private product lemmas. Induction on the lower and
upper endpoints shows a positive span orders them; checked `leq_nat`
reflexivity supplies each corner's remaining comparison. For `area_split_x`,
the private subtraction chain lemma splits the inclusive x span under the
two bounds, and `mul_add_distrib_l` distributes multiplication by the shared
y span. For `area_split_y`, the same chain lemma splits the inclusive y
span under the two row bounds, and `mul_add_distrib_r` distributes the
shared x span as a left factor. The private intersection-area bounds
apply `area_inside` to `intersect_inside_left` and `intersect_inside_right`.

`area_hull_intersect_bound` bounds the sum of the input areas, rather than
just bounding the intersection by either input. On each axis, the meet
span is at most either input span, and the two input spans sum to at most
the hull span plus the meet span. Subtracting the meet span from each
input span leaves two nonnegative excesses. The product proof expands the
hull bound in terms of those excesses and combines it with the meet area.
The span comparisons use saturated subtraction, so no premise excludes
inverted or disjoint boxes.

`area::translate` cancels the shared offset on each axis. The private
`axis_span_translate` recurses on the offset: each successor adds one to
both arguments of the saturated subtraction, leaving the span unchanged.
Two `cong` rewrites preserve the product, and `trans` joins them. The
argument also covers inverted axes.

`contains::translate` cancels the shared offset in each `axis_contains`
through the private `axis_contains_translate`, which recurses on the
offset. One `cong` per axis rewrites the `bool_and`, and `trans` joins the
rewrites. This also covers inverted boxes.

`intersect_hull_distrib` uses `max::distrib` for each lower coordinate and
`min::distrib` for each upper coordinate. `hull_intersect_distrib` reverses
those selectors. Both reuse private `point_equal` and `box_equal` to lift
four checked Nat equalities to structural box equality, even for inverted
bounds. The [distribution seed](../../../../conformance/stdlib/geometry/seed-box-intersect-hull-distributivity.md)
checks both sides of each law on one fixed triple and refuses an invalid
mixed regrouping; its closed cases do not prove the generic laws.

## 5. Design notes

No validity bit or special empty constructor is needed. A box with inverted
corners remains representable and the membership predicate refuses every
point on its inverted axis. `Eq Box` compares corners structurally rather
than quotienting by membership. Hull computes a coordinatewise enclosure,
including the corners of an empty input; it does not claim a least point-set
union in the presence of differently represented empty boxes. Manhattan
distance is exact and unsigned; its triangle inequality is an equality
when the waypoint is in the hull of the two endpoints' point boxes.
This includes either endpoint and does not require collinearity. The
zero-distance identity is also proved. Corner-wise `inside` is directional
and sufficient for point-set inclusion, but an empty inner box can lie
outside another box by its corners despite having no points. The converse
therefore requires a member of the inner box. The corner order is reflexive,
transitive and antisymmetric; intersection is a greatest lower bound and
hull a least upper bound for that order. So a box inside another
is its own intersection with it, and the outer box is their hull. The two
mixed absorption laws return structural `Equal Box` to their shared left
operand, without identifying boxes merely because they have the same points.
Intersection and hull are each idempotent on stored corners, even for
inverted boxes. The separate distribution laws prove that the two
operations distribute over each other by structural equality, not by
identifying point-set equivalents.
Different inverted boxes can have the same zero area without being structurally
equal.
A point box contains only its point, without identifying boxes merely
because they have the same members. Signed orientation remains outside
this interface.

## 6. References

- [Axis-aligned bounding box](https://en.wikipedia.org/wiki/Minimum_bounding_box)
  — Wikipedia — geometric orientation for coordinatewise extrema.
- [Taxicab geometry](https://en.wikipedia.org/wiki/Taxicab_geometry)
  — Wikipedia — orientation for the sum of coordinate distances.
- [Natural order](../../Data/Numeric/Nat/Order.ken.md) — the checked `min`,
  `max`, `sub` and order-law provider used by these checked laws.

## 7. Trust & derivation

1. **Contract.** [Exact geometry][geometry-spec], §§1–17, §20, §§24–26 and
   §§28–32, specifies seven operations and fifty-one public checked law types,
   including the structural distribution, corner-membership,
   inside-antisymmetry, point-box and Manhattan metric laws.
2. **Public API.** `Point`, `MkPoint`, `Box`, `MkBox`, `axis_contains`,
   `contains`, `intersect`, `hull`, `manhattan`, `intersect_sound`,
   `intersect_complete`, `hull_contains_left`, `hull_contains_right`,
   `intersect_comm`, `hull_comm`, `intersect_assoc`, `hull_assoc`,
   `intersect_hull_absorb`, `hull_intersect_absorb`,
   `intersect_idempotent`, `hull_idempotent`, `intersect_hull_distrib`,
   `hull_intersect_distrib`, `manhattan_symm`,
   `manhattan_self`, `manhattan_triangle`, `manhattan_zero_equal`,
   `manhattan_box_diameter`, `manhattan::translate`, `manhattan::scale`,
   `manhattan_between_additive`, `contains_lo_corner`, `contains_hi_corner`,
   `contains_point_box`, `contains_point_box_equal`,
   `inside`, `inside_sound`, `inside_refl`, `intersect_inside_left`,
   `intersect_inside_right`,
   `inside_hull_left`, `inside_hull_right`, `inside_complete`, `inside_trans`,
   `inside_antisym`, `intersect_greatest`, `hull_least`,
   `intersect_eq_of_inside`, `hull_eq_of_inside`, `intersect_monotone`,
   `hull_monotone`, `area`, `area_inside`,
   `area_inverted_x`, `area_inverted_y`, `area_point_box`,
   `area_positive_contains_lo_corner`, `area_split_x`, `area_split_y`,
   `area_hull_intersect_bound`, `area::translate` and `contains::translate`.
   `axis_point_equal`, `axis_within`, `axis_span`,
   `box_with_lo`, `box_with_hi`, `box_equal`, generic multiplication bounds,
   per-axis lemmas, proof transport helpers, the subtraction chain helper,
   and the hull-intersection span and excess product lemmas stay private.
   Generic subtraction bounds are checked exports of
   `Data.Numeric.Nat.Order`.
3. **Source map.** Definition contains the constructors and operations,
   followed by the checked laws and private scaffolding. Using it points to
   closed examples and generic metric, containment, inclusion order and area
   use; Laws & proofs maps each theorem to its proof strategy.
4. **Derivation.** `Nat`, `Bool` and the ambient conjunction come from the
   compiler floor and checked classes. Arithmetic reuses the canonical
   `Data.Numeric.Nat.Arithmetic` addition and multiplication, and checked
   `Data.Numeric.Nat.Order` bounds and saturating subtraction. The metric
   and area proofs also use existing checked equality transport. The
   source declares no `Axiom` or new primitive. The new singleton proof
   composes inherited checked natural-order antisymmetry with existing
   equality transport and introduces no further trusted authority.
5. **Trust.** Loading this package adds zero trusted `GlobalId`s beyond the
   already-loaded provider closure; that closure may itself carry inherited
   trust. A targeted roots-loader test measures the before/after identity sets.
6. **Validation.** The
   [box seed](../../../../conformance/stdlib/geometry/seed-nat-box.md)
   covers the six original laws, while the
   [metric seed](../../../../conformance/stdlib/geometry/seed-manhattan-metric.md)
   gives strict and tight detours, a generic identity-law client, closed
   instances of both laws, and false distance/inequality assertions.
   The [seed](../../../../conformance/stdlib/geometry/seed-box-containment.md)
   checks nested, intersecting, hull, self and inverted boxes, with the
   false inward claim separately refused. The
   [area seed](../../../../conformance/stdlib/geometry/seed-box-area.md)
   checks inclusive and inverted values and a nested pair, with a strictly
   larger inner-area claim separately refused. The
   [point-box seed](../../../../conformance/stdlib/geometry/seed-box-point.md)
   applies both checked laws at the origin and a point with distinct nonzero
   coordinates, accepts direct area and membership controls, and isolates false
   zero-area and distinct-point membership claims in its package-owned test.
   The source-shaped checks are not official conformance-runner execution.
   The [point-box singleton seed](../../../../conformance/stdlib/geometry/seed-box-point-singleton.md)
   applies `contains_point_box_equal` to a generic member and pairs an
   accepted point-box `Refl` with a refused two-point-box `Refl`. The
   [order seed](../../../../conformance/stdlib/geometry/seed-box-inside-order.md)
   checks an inverted transitive chain, an overlapping meet and a hull with an
   inverted operand, followed by three isolated false reverse inclusions.
   Its package test root-loads the catalog and checks the accepted client and
   each refusal. The [commutativity seed](../../../../conformance/stdlib/geometry/seed-box-intersect-hull-commutativity.md)
   checks both public Nat Order selectors, overlapping Box swaps, and a false
   hull-versus-intersection claim in a roots-loaded package test. The
   [associativity seed](../../../../conformance/stdlib/geometry/seed-box-intersect-hull-associativity.md)
   checks both Nat Order selectors and both generic box laws, independent
   grouping values, and one refused mixed regrouping in a roots-loaded
   package test. The
   [absorption seed](../../../../conformance/stdlib/geometry/seed-box-intersect-hull-absorption.md)
   checks both Nat selectors, independent overlapping-box and inverted-box
   results, and a same-form true control before refusing a false equality to
   the other box; its package-owned test checks the complete accepted client
   against the root-loaded laws. The
   [distribution seed](../../../../conformance/stdlib/geometry/seed-box-intersect-hull-distributivity.md)
   checks both box distribution laws and independently computed sides on a
   fixed triple, then refuses a false mixed regrouping; its package test
   also checks both Nat selectors. The
   [box-diameter seed](../../../../conformance/stdlib/geometry/seed-manhattan-box-diameter.md)
   is authored but unexecuted. It specifies a tight contained distance-five
   pair, an outside distance-six pair, and a refused bound below five. Its
   package-owned test checks those cases locally against the checked theorem.
   The [translation seed](../../../../conformance/stdlib/geometry/seed-manhattan-translate.md)
   gives an open law application, closed distance controls, and refusals of
   both a computation-only proof and a false scaling claim. Its package test
   checks corresponding clients and compares trusted identities; it does
   not run the official conformance runner.
   The [scaling seed][scale-seed] applies the law to arbitrary coordinates
   and a shared factor, then checks that scaling a distance of one by two
   gives a distance of two. Its package test checks both law uses, the
   independent distance controls, and the refusal of scaling invariance.
   The [waypoint additivity seed][between-seed] states an open application,
   a mixed-orientation split, an outside counterexample and a refused
   application without the premise. Its [package test][between-test]
   checks the corresponding clients and compares exact trusted identities.
   The [corner-membership seed](../../../../conformance/stdlib/geometry/seed-box-corner-membership.md)
   is authored in this candidate but has not been Ken-checked or officially
   conformance-run. The package-owned test checks both generic public laws and
   a closed witness against independently proved corner memberships; three
   isolated refusals cover an inverted box and false witness premises. These
   candidate-local tests are not official conformance-runner execution, CI,
   publication, landing or landed trust. The
   [inside-antisymmetry seed](../../../../conformance/stdlib/geometry/seed-box-inside-antisymmetry.md)
   is authored in this candidate but has not been Ken-checked or officially
   conformance-run. Its accepted small-box self-inclusion and refused reverse
   inclusion and inverted-box equality are expectations, not executed evidence.
   The [idempotence seed][id]
   applies both public proofs to regular and inverted boxes and refuses a
   false same-form box equality in its package-owned roots-loader test.
   The [inside-equations package test](
     ../../../../crates/ken-elaborator/tests/cat_geometry_box_inside_intersect_hull.rs)
   checks both generic public laws against exact trusted `GlobalId` identities,
   applies them to nested closed boxes, accepts a same-form one-axis control,
   and refuses a false premise and equation in separate clients. Its
   conformance seed is authored separately under `conformance/stdlib/geometry/`.
   The [monotonicity package test](
     ../../../../crates/ken-elaborator/tests/cat_geometry_box_intersect_hull_monotone.rs)
   checks both generic public laws, exact trusted `GlobalId` identities,
   closed accepted controls and isolated wrong-premise refusals. The
   [monotonicity seed](../../../../conformance/stdlib/geometry/seed-box-intersect-hull-monotone.md)
   records separate accepted and refused clients; the package test does not
   execute that seed or establish an official conformance result.
   The [column-split seed](../../../../conformance/stdlib/geometry/seed-area-split-x.md)
   supplies the open application and closed counterexample controls; its
   [package test](../../../../crates/ken-elaborator/tests/cat_geometry_box_area_split_x.rs)
   checks the open application, computation-only refusals and the false
   missing-premise claim without running the official conformance runner.
   The [row-split seed](../../../../conformance/stdlib/geometry/seed-area-split-y.md)
   supplies an open row cut and closed area controls; its [package test](
     ../../../../crates/ken-elaborator/tests/cat_geometry_box_area_split_y.rs)
   checks the law application, both computation-only refusals and the
   dropped-premise refusal without running the official conformance runner.
   The [hull-intersection area seed][area-bound-seed] pairs an open law
   application with disjoint and overlapping slack cases and a false bound
   that drops the intersection area. Its [package test][area-bound-test]
   checks corresponding clients without running the conformance seed.
   The [area translation package test][area-translate-test] checks an open
   law application and refuses translation of only the high corner. Its
   closed controls distinguish area four from area nine on that input.
   The [§32 membership translation seed][contains-translate-seed] and its
   [package test][contains-translate-test] distinguish moving a box and
   point together from moving only the point.
   These seeds supplement rather than replace the checked generic law bodies.

[area-bound-seed]: ../../../../conformance/stdlib/geometry/seed-area-hull-intersect-bound.md
[area-bound-test]: ../../../../crates/ken-elaborator/tests/cat_geometry_box_area_hull_intersect_bound.rs
[area-translate-test]: ../../../../crates/ken-elaborator/tests/cat_geometry_box_area_translate.rs
[contains-translate-seed]: ../../../../conformance/stdlib/geometry/seed-contains-translate.md
[contains-translate-test]: ../../../../crates/ken-elaborator/tests/cat_geometry_box_contains_translate.rs
[between-seed]: ../../../../conformance/stdlib/geometry/seed-manhattan-between-additive.md
[between-test]: ../../../../crates/ken-elaborator/tests/cat_geometry_manhattan_between_additive.rs
[geometry-spec]: ../../../../spec/50-stdlib/67-geometry.md
[id]: ../../../../conformance/stdlib/geometry/seed-box-intersect-hull-idempotence.md
[scale-seed]: ../../../../conformance/stdlib/geometry/seed-manhattan-scale.md
