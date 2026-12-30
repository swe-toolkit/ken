# Octet ordering — seed case

Format: `../../README.md`.
Spec: `spec/50-stdlib/73-protocol-encoding.md` §1.1.

These are authored expectations, not executed by the conformance validator.
The instances and vectors are stated with structural octets; expected order
results do not use either comparison under test.

## stdlib/protocol-encoding/octet-order-contract-vectors

- spec: `spec/50-stdlib/73-protocol-encoding.md` §1.1.
- promise class: normative compatibility vector.
- given: pairs of singleton octet lists at the 127/128 and 254/255
  boundaries; lists with a common prefix and oppositely ordered later tails;
  a list and its extension; the empty list and a nonempty list; and two
  equal lists.
- expect: each listed direction has the stated `≤` result for both
  `octets_order` and `Ord_instance_List Octet Ord_instance_Octet`, and
  `octets_order_agrees` relates those results.
- measured: `ord_leq_at` through each order value and the public agreement
  theorem at every listed pair.
- claimed: the first differing octet decides by unsigned value, prefixes
  precede their extensions, the empty list precedes a nonempty list, and
  equal lists compare `≤` in both directions.
- controls: every strict-order vector is checked in reverse; the equal-list
  vector checks both directions as positive controls.
- gap: the finite vectors do not enumerate every octet or list and do not
  independently verify the universal theorem body.
- why: the 127/128 pair crosses bit 7; 254/255 reaches the upper endpoint;
  the first-difference pair makes later tails point the other way; and the
  prefix, empty, and equal cases distinguish the list-order boundaries.

```ken
import Core.Classes.LawfulClasses (Ord_instance_List, ord_leq_at)
import Protocol.Encoding.Varint
  (Octet, MkOctet, Ord_instance_Octet, octets_order,
   octets_order_agrees)

fn octets_order_leq (xs : List Octet) (ys : List Octet) : Bool =
  ord_leq_at (List Octet) octets_order xs ys

fn list_instance_leq (xs : List Octet) (ys : List Octet) : Bool =
  ord_leq_at (List Octet)
    (Ord_instance_List Octet Ord_instance_Octet)
    xs ys

const x00 : Octet = MkOctet False False False False False False False False
const x01 : Octet = MkOctet True False False False False False False False
const x7f : Octet = MkOctet True True True True True True True False
const x80 : Octet = MkOctet False False False False False False False True
const xfe : Octet = MkOctet False True True True True True True True
const xff : Octet = MkOctet True True True True True True True True

const one_7f : List Octet = Cons Octet x7f (Nil Octet)
const one_80 : List Octet = Cons Octet x80 (Nil Octet)
const one_fe : List Octet = Cons Octet xfe (Nil Octet)
const one_ff : List Octet = Cons Octet xff (Nil Octet)

const first_diff_left : List Octet =
  Cons Octet x01 (Cons Octet x7f (Cons Octet xff (Nil Octet)))
const first_diff_right : List Octet =
  Cons Octet x01 (Cons Octet x80 (Cons Octet x00 (Nil Octet)))

const short : List Octet = Cons Octet x01 (Nil Octet)
const extension : List Octet = Cons Octet x01 (Cons Octet x00 (Nil Octet))
const empty : List Octet = Nil Octet
const nonempty : List Octet = Cons Octet xff (Nil Octet)
const equal_left : List Octet = Cons Octet x01 (Cons Octet x80 (Nil Octet))
const equal_right : List Octet = Cons Octet x01 (Cons Octet x80 (Nil Octet))

theorem bit7_forward_public
    : Equal Bool (octets_order_leq one_7f one_80) True = Proved

theorem bit7_forward_list_instance
    : Equal Bool (list_instance_leq one_7f one_80) True = Proved

theorem bit7_forward_agrees
    : Equal Bool (octets_order_leq one_7f one_80)
        (list_instance_leq one_7f one_80) =
      octets_order_agrees one_7f one_80

theorem bit7_reverse_public
    : Equal Bool (octets_order_leq one_80 one_7f) False = Proved

theorem bit7_reverse_list_instance
    : Equal Bool (list_instance_leq one_80 one_7f) False = Proved

theorem bit7_reverse_agrees
    : Equal Bool (octets_order_leq one_80 one_7f)
        (list_instance_leq one_80 one_7f) =
      octets_order_agrees one_80 one_7f

theorem upper_endpoint_forward_public
    : Equal Bool (octets_order_leq one_fe one_ff) True = Proved

theorem upper_endpoint_forward_list_instance
    : Equal Bool (list_instance_leq one_fe one_ff) True = Proved

theorem upper_endpoint_forward_agrees
    : Equal Bool (octets_order_leq one_fe one_ff)
        (list_instance_leq one_fe one_ff) =
      octets_order_agrees one_fe one_ff

theorem upper_endpoint_reverse_public
    : Equal Bool (octets_order_leq one_ff one_fe) False = Proved

theorem upper_endpoint_reverse_list_instance
    : Equal Bool (list_instance_leq one_ff one_fe) False = Proved

theorem upper_endpoint_reverse_agrees
    : Equal Bool (octets_order_leq one_ff one_fe)
        (list_instance_leq one_ff one_fe) =
      octets_order_agrees one_ff one_fe

theorem first_difference_forward_public
    : Equal Bool
        (octets_order_leq first_diff_left first_diff_right) True = Proved

theorem first_difference_forward_list_instance
    : Equal Bool
        (list_instance_leq first_diff_left first_diff_right) True = Proved

theorem first_difference_forward_agrees
    : Equal Bool
        (octets_order_leq first_diff_left first_diff_right)
        (list_instance_leq first_diff_left first_diff_right) =
      octets_order_agrees first_diff_left first_diff_right

theorem first_difference_reverse_public
    : Equal Bool
        (octets_order_leq first_diff_right first_diff_left) False = Proved

theorem first_difference_reverse_list_instance
    : Equal Bool
        (list_instance_leq first_diff_right first_diff_left) False = Proved

theorem first_difference_reverse_agrees
    : Equal Bool
        (octets_order_leq first_diff_right first_diff_left)
        (list_instance_leq first_diff_right first_diff_left) =
      octets_order_agrees first_diff_right first_diff_left

theorem prefix_forward_public
    : Equal Bool (octets_order_leq short extension) True = Proved

theorem prefix_forward_list_instance
    : Equal Bool (list_instance_leq short extension) True = Proved

theorem prefix_forward_agrees
    : Equal Bool (octets_order_leq short extension)
        (list_instance_leq short extension) =
      octets_order_agrees short extension

theorem prefix_reverse_public
    : Equal Bool (octets_order_leq extension short) False = Proved

theorem prefix_reverse_list_instance
    : Equal Bool (list_instance_leq extension short) False = Proved

theorem prefix_reverse_agrees
    : Equal Bool (octets_order_leq extension short)
        (list_instance_leq extension short) =
      octets_order_agrees extension short

theorem empty_forward_public
    : Equal Bool (octets_order_leq empty nonempty) True = Proved

theorem empty_forward_list_instance
    : Equal Bool (list_instance_leq empty nonempty) True = Proved

theorem empty_forward_agrees
    : Equal Bool (octets_order_leq empty nonempty)
        (list_instance_leq empty nonempty) =
      octets_order_agrees empty nonempty

theorem empty_reverse_public
    : Equal Bool (octets_order_leq nonempty empty) False = Proved

theorem empty_reverse_list_instance
    : Equal Bool (list_instance_leq nonempty empty) False = Proved

theorem empty_reverse_agrees
    : Equal Bool (octets_order_leq nonempty empty)
        (list_instance_leq nonempty empty) =
      octets_order_agrees nonempty empty

theorem equal_forward_public
    : Equal Bool (octets_order_leq equal_left equal_right) True = Proved

theorem equal_forward_list_instance
    : Equal Bool (list_instance_leq equal_left equal_right) True = Proved

theorem equal_forward_agrees
    : Equal Bool (octets_order_leq equal_left equal_right)
        (list_instance_leq equal_left equal_right) =
      octets_order_agrees equal_left equal_right

theorem equal_reverse_public
    : Equal Bool (octets_order_leq equal_right equal_left) True = Proved

theorem equal_reverse_list_instance
    : Equal Bool (list_instance_leq equal_right equal_left) True = Proved

theorem equal_reverse_agrees
    : Equal Bool (octets_order_leq equal_right equal_left)
        (list_instance_leq equal_right equal_left) =
      octets_order_agrees equal_right equal_left
```

The octet constants are independently stated bit patterns. The expected
comparisons are authored from §1.1, not measured from a package or executable.
The agreement theorems are exercised at every direction; the vectors do not
claim exhaustive coverage of all `Octet` values or all finite strings. No test,
`ken check`, seed execution, CI, publication, or landing is claimed.
