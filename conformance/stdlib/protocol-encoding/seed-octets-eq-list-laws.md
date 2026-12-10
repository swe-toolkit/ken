# List-level octet equality laws — seed case

Format: `../../README.md`.
Spec: `spec/50-stdlib/73-protocol-encoding.md` §§1.1 and 1.3.
Frame: CAT-OCTETS-EQ-LIST-LAWS, scope ruling `evt_pvgney3n1ynm`.

These are authored expectations, not executed by the conformance
validator. The client imports the public laws from
`Protocol.Encoding.Varint` once the catalog promotion is available.

## stdlib/protocol-encoding/octets-eq-list-laws

- spec: §1.1 and §1.3 laws 6 and 7.
- promise class: durable invariant.
- given: open applications of `octets_eq_self` and `octets_eq_sound`;
  compare `[0x01, 0x80]` against itself, `[0x01]`, `[0x01, 0x00]`, and
  `[0x80, 0x01]`, with the left list fixed.
- expect: the open applications check at the stated types. The four
  comparison results are `True`, `False`, `False`, and `False`,
  respectively. Each assertion in the client below is expected to check.
- measured: the intended observations are the types accepted at the two
  public law calls and the Boolean results of the four closed calls to
  `list_eq Octet octet_eq`.
- claimed: clients can use reflexivity and recover exact list equality
  from comparison success. For the four vectors, the comparison respects
  length, bit 7, and order.
- gap: the clients do not independently verify the theorem bodies. The
  finite vectors are not proofs of the universal laws and do not exercise
  every possible list or bit pattern.
- why: open binders keep both law applications general. The shorter
  list ends after a matching head, the bit-7 control differs only in the
  last octet's high bit, and the reordered list retains the same octets.

```ken
import Core.Logic.Compare (list_eq)
import Protocol.Encoding.Varint
  (Octet, MkOctet, octet_eq, octets_eq_self, octets_eq_sound)

theorem octets_eq_self_open (xs : List Octet)
    : Equal Bool (list_eq Octet octet_eq xs xs) True =
  octets_eq_self xs

theorem octets_eq_sound_open (xs : List Octet)
    : (ys : List Octet)
      → Equal Bool (list_eq Octet octet_eq xs ys) True
      → Equal (List Octet) xs ys =
  octets_eq_sound xs

const x00 : Octet = MkOctet False False False False False False False False
const x01 : Octet = MkOctet True False False False False False False False
const x80 : Octet = MkOctet False False False False False False False True

const original : List Octet = Cons Octet x01 (Cons Octet x80 (Nil Octet))
const shorter : List Octet = Cons Octet x01 (Nil Octet)
const changed_high_bit : List Octet = Cons Octet x01 (Cons Octet x00 (Nil Octet))
const reordered : List Octet = Cons Octet x80 (Cons Octet x01 (Nil Octet))

theorem identical_list_compares_true
    : Equal Bool (list_eq Octet octet_eq original original) True = Proved

theorem shorter_list_compares_false
    : Equal Bool (list_eq Octet octet_eq original shorter) False = Proved

theorem changed_high_bit_compares_false
    : Equal Bool (list_eq Octet octet_eq original changed_high_bit) False = Proved

theorem reordered_list_compares_false
    : Equal Bool (list_eq Octet octet_eq original reordered) False = Proved
```

Provenance: first-party §73, the Varint seed format, and Architect
ruling `evt_51kf7bfvs5x71`. No external references were consulted, and
no Ken check or conformance execution is claimed.
