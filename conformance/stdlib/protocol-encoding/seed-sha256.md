# SHA-256 over octets — seed cases

Format: [conformance case format](../../README.md).
Spec: [protocol encoding §7][sha256].
Frame: [SPEC-DATA-BINARY-SHA256 AC-2][frame].
Initial AC-1 source reviewed: `252bea93c39563171fb2b46d1d207e179e31ed63`
§73.7; withdrawn after the stack-overflow CI failure. Reconcile it
against the respin before final review.

[frame]: ../../../docs/program/issues/SPEC-DATA-BINARY-SHA256.md
[sha256]: ../../../spec/50-stdlib/73-protocol-encoding.md#7-sha-256-over-octets

These closed fixtures target `Protocol.Encoding.Sha256`. Both input
and expected-result octets are constructed from structural `MkOctet`
fields, independently of `sha256`. The expected digests are the six
GNU coreutils 9.7 rows in the AC-2 frame and §73.7. They are authored
expectations, not a seed execution or proof of the general algorithm.

## stdlib/protocol-encoding/sha256-known-answer-vectors

- spec: §7.2 and §7.4.
- promise class: normative compatibility vector.
- given: each exact input below, including the empty list and the three
  repeated-`a` lengths; evaluate the public `sha256` operation.
- expect: the complete 32-octet result equals its fixed digest list.
  The `sha256` observations cover empty, one-block and two-block inputs.
- measured: the full digest result for each of the six framed inputs.
- claimed: the byte-aligned SHA-256 values match the specified vectors.
- gap: finite vectors do not prove compression, word-addition semantics,
  length-field contents, or the Completion laws for every input.
- why: output fixtures do not call the hash operation to derive expected
  bytes; the `list_eq` comparison checks the whole list and each octet.

| Input | Expected digest, all 32 octets |
| --- | --- |
| empty | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` |
| abc | `ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad` |
| FIPS 56 | `248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1` |
| 55 a | `9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318` |
| 56 a | `b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a` |
| 64 a | `ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb` |

The 56-octet FIPS input is the ASCII sequence:

`abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq`

## stdlib/protocol-encoding/sha256-padding-55-56-boundary

- spec: §7.2 and §7.4.
- promise class: normative compatibility vector.
- given: the same-length boundary inputs, 55 and 56 copies of `a`;
  evaluate `sha256_pad_zeros` and each full `sha256` output.
- expect: the zero counts are 0 and 63. The complete digest outputs are
  the `55 a` and `56 a` rows above.
- measured: the zero counts and full two-block-capable digest outputs.
- claimed: 55 octets pad to one block; 56 octets require two blocks.
- gap: these two counts do not prove the general zero-count law.
- why: 55 and 56 copies of `a` share a 55-octet prefix; the extra
  octet changes the required zero count from 0 to 63.

The 56-octet FIPS row, 56 copies of `a`, and 64 copies of `a` exercise
full two-block digests, including compression of the later block.

## Ken fixtures

The repeated inputs are generated from a structurally stated Peano count.
All six digest assertions compare the entire output list with fixed
structural octets. The two padding assertions independently expose the
55/56 zero-count boundary.

```ken
import Core.Logic.Compare (list_eq)

import Data.Collections.List (length)

import Protocol.Encoding.Sha256 (sha256, sha256_pad_zeros)

import Protocol.Encoding.Varint (Octet, MkOctet, octet_eq)

fn same_octets (left : List Octet) (right : List Octet) : Bool =
  list_eq Octet octet_eq left right

fn repeat_octet (count : Nat) (octet : Octet) : List Octet =
  match count {
    Zero ↦ Nil Octet;
    Suc rest ↦ Cons Octet octet (repeat_octet rest octet)
  }

const n55 : Nat = Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Zero)))))))))))))))))))))))))))))))))))))))))))))))))))))))
const n56 : Nat = Suc n55
const n63 : Nat = Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (n55))))))))
const n64 : Nat = Suc n63

const o_00 : Octet = MkOctet False False False False False False False False
const o_01 : Octet = MkOctet True False False False False False False False
const o_03 : Octet = MkOctet True True False False False False False False
const o_06 : Octet = MkOctet False True True False False False False False
const o_09 : Octet = MkOctet True False False True False False False False
const o_0b : Octet = MkOctet True True False True False False False False
const o_0c : Octet = MkOctet False False True True False False False False
const o_0f : Octet = MkOctet True True True True False False False False
const o_10 : Octet = MkOctet False False False False True False False False
const o_14 : Octet = MkOctet False False True False True False False False
const o_15 : Octet = MkOctet True False True False True False False False
const o_16 : Octet = MkOctet False True True False True False False False
const o_17 : Octet = MkOctet True True True False True False False False
const o_18 : Octet = MkOctet False False False True True False False False
const o_19 : Octet = MkOctet True False False True True False False False
const o_1b : Octet = MkOctet True True False True True False False False
const o_1c : Octet = MkOctet False False True True True False False False
const o_1d : Octet = MkOctet True False True True True False False False
const o_1e : Octet = MkOctet False True True True True False False False
const o_21 : Octet = MkOctet True False False False False True False False
const o_22 : Octet = MkOctet False True False False False True False False
const o_23 : Octet = MkOctet True True False False False True False False
const o_24 : Octet = MkOctet False False True False False True False False
const o_25 : Octet = MkOctet True False True False False True False False
const o_26 : Octet = MkOctet False True True False False True False False
const o_27 : Octet = MkOctet True True True False False True False False
const o_2b : Octet = MkOctet True True False True False True False False
const o_2d : Octet = MkOctet True False True True False True False False
const o_2e : Octet = MkOctet False True True True False True False False
const o_37 : Octet = MkOctet True True True False True True False False
const o_38 : Octet = MkOctet False False False True True True False False
const o_39 : Octet = MkOctet True False False True True True False False
const o_3a : Octet = MkOctet False True False True True True False False
const o_3c : Octet = MkOctet False False True True True True False False
const o_3d : Octet = MkOctet True False True True True True False False
const o_3e : Octet = MkOctet False True True True True True False False
const o_40 : Octet = MkOctet False False False False False False True False
const o_41 : Octet = MkOctet True False False False False False True False
const o_42 : Octet = MkOctet False True False False False False True False
const o_43 : Octet = MkOctet True True False False False False True False
const o_46 : Octet = MkOctet False True True False False False True False
const o_48 : Octet = MkOctet False False False True False False True False
const o_4c : Octet = MkOctet False False True True False False True False
const o_52 : Octet = MkOctet False True False False True False True False
const o_54 : Octet = MkOctet False False True False True False True False
const o_55 : Octet = MkOctet True False True False True False True False
const o_59 : Octet = MkOctet True False False True True False True False
const o_5c : Octet = MkOctet False False True True True False True False
const o_5d : Octet = MkOctet True False True True True False True False
const o_5e : Octet = MkOctet False True True True True False True False
const o_5f : Octet = MkOctet True True True True True False True False
const o_60 : Octet = MkOctet False False False False False True True False
const o_61 : Octet = MkOctet True False False False False True True False
const o_62 : Octet = MkOctet False True False False False True True False
const o_63 : Octet = MkOctet True True False False False True True False
const o_64 : Octet = MkOctet False False True False False True True False
const o_65 : Octet = MkOctet True False True False False True True False
const o_66 : Octet = MkOctet False True True False False True True False
const o_67 : Octet = MkOctet True True True False False True True False
const o_68 : Octet = MkOctet False False False True False True True False
const o_69 : Octet = MkOctet True False False True False True True False
const o_6a : Octet = MkOctet False True False True False True True False
const o_6b : Octet = MkOctet True True False True False True True False
const o_6c : Octet = MkOctet False False True True False True True False
const o_6d : Octet = MkOctet True False True True False True True False
const o_6e : Octet = MkOctet False True True True False True True False
const o_6f : Octet = MkOctet True True True True False True True False
const o_70 : Octet = MkOctet False False False False True True True False
const o_71 : Octet = MkOctet True False False False True True True False
const o_73 : Octet = MkOctet True True False False True True True False
const o_78 : Octet = MkOctet False False False True True True True False
const o_79 : Octet = MkOctet True False False True True True True False
const o_7a : Octet = MkOctet False True False True True True True False
const o_85 : Octet = MkOctet True False True False False False False True
const o_8a : Octet = MkOctet False True False True False False False True
const o_8d : Octet = MkOctet True False True True False False False True
const o_8e : Octet = MkOctet False True True True False False False True
const o_8f : Octet = MkOctet True True True True False False False True
const o_90 : Octet = MkOctet False False False False True False False True
const o_91 : Octet = MkOctet True False False False True False False True
const o_93 : Octet = MkOctet True True False False True False False True
const o_95 : Octet = MkOctet True False True False True False False True
const o_96 : Octet = MkOctet False True True False True False False True
const o_98 : Octet = MkOctet False False False True True False False True
const o_99 : Octet = MkOctet True False False True True False False True
const o_9a : Octet = MkOctet False True False True True False False True
const o_9b : Octet = MkOctet True True False True True False False True
const o_9c : Octet = MkOctet False False True True True False False True
const o_9f : Octet = MkOctet True True True True True False False True
const o_a3 : Octet = MkOctet True True False False False True False True
const o_a4 : Octet = MkOctet False False True False False True False True
const o_a5 : Octet = MkOctet True False True False False True False True
const o_a9 : Octet = MkOctet True False False True False True False True
const o_ac : Octet = MkOctet False False True True False True False True
const o_ad : Octet = MkOctet True False True True False True False True
const o_ae : Octet = MkOctet False True True True False True False True
const o_af : Octet = MkOctet True True True True False True False True
const o_b0 : Octet = MkOctet False False False False True True False True
const o_b3 : Octet = MkOctet True True False False True True False True
const o_b4 : Octet = MkOctet False False True False True True False True
const o_b6 : Octet = MkOctet False True True False True True False True
const o_b8 : Octet = MkOctet False False False True True True False True
const o_b9 : Octet = MkOctet True False False True True True False True
const o_ba : Octet = MkOctet False True False True True True False True
const o_bf : Octet = MkOctet True True True True True True False True
const o_c0 : Octet = MkOctet False False False False False False True True
const o_c1 : Octet = MkOctet True False False False False False True True
const o_c4 : Octet = MkOctet False False True False False False True True
const o_c6 : Octet = MkOctet False True True False False False True True
const o_c8 : Octet = MkOctet False False False True False False True True
const o_c9 : Octet = MkOctet True False False True False False True True
const o_cb : Octet = MkOctet True True False True False False True True
const o_cf : Octet = MkOctet True True True True False False True True
const o_d2 : Octet = MkOctet False True False False True False True True
const o_d3 : Octet = MkOctet True True False False True False True True
const o_d4 : Octet = MkOctet False False True False True False True True
const o_d6 : Octet = MkOctet False True True False True False True True
const o_d9 : Octet = MkOctet True False False True True False True True
const o_db : Octet = MkOctet True True False True True False True True
const o_de : Octet = MkOctet False True True True True False True True
const o_df : Octet = MkOctet True True True True True False True True
const o_e0 : Octet = MkOctet False False False False False True True True
const o_e2 : Octet = MkOctet False True False False False True True True
const o_e3 : Octet = MkOctet True True False False False True True True
const o_e4 : Octet = MkOctet False False True False False True True True
const o_e5 : Octet = MkOctet True False True False False True True True
const o_e9 : Octet = MkOctet True False False True False True True True
const o_ea : Octet = MkOctet False True False True False True True True
const o_eb : Octet = MkOctet True True False True False True True True
const o_ec : Octet = MkOctet False False True True False True True True
const o_ed : Octet = MkOctet True False True True False True True True
const o_ef : Octet = MkOctet True True True True False True True True
const o_f0 : Octet = MkOctet False False False False True True True True
const o_f2 : Octet = MkOctet False True False False True True True True
const o_f4 : Octet = MkOctet False False True False True True True True
const o_f6 : Octet = MkOctet False True True False True True True True
const o_f8 : Octet = MkOctet False False False True True True True True
const o_f9 : Octet = MkOctet True False False True True True True True
const o_fb : Octet = MkOctet True True False True True True True True
const o_fc : Octet = MkOctet False False True True True True True True
const o_fe : Octet = MkOctet False True True True True True True True
const o_ff : Octet = MkOctet True True True True True True True True

const input_empty : List Octet =
  Nil Octet

const input_abc : List Octet =
  Cons Octet o_61 (
    Cons Octet o_62 (
      Cons Octet o_63 (
        Nil Octet
      )
    )
  )

const input_fips_56 : List Octet =
  Cons Octet o_61 (
    Cons Octet o_62 (
      Cons Octet o_63 (
        Cons Octet o_64 (
          Cons Octet o_62 (
            Cons Octet o_63 (
              Cons Octet o_64 (
                Cons Octet o_65 (
                  Cons Octet o_63 (
                    Cons Octet o_64 (
                      Cons Octet o_65 (
                        Cons Octet o_66 (
                          Cons Octet o_64 (
                            Cons Octet o_65 (
                              Cons Octet o_66 (
                                Cons Octet o_67 (
                                  Cons Octet o_65 (
                                    Cons Octet o_66 (
                                      Cons Octet o_67 (
                                        Cons Octet o_68 (
                                          Cons Octet o_66 (
                                            Cons Octet o_67 (
                                              Cons Octet o_68 (
                                                Cons Octet o_69 (
                                                  Cons Octet o_67 (
                                                    Cons Octet o_68 (
                                                      Cons Octet o_69 (
                                                        Cons Octet o_6a (
                                                          Cons Octet o_68 (
                                                            Cons Octet o_69 (
                                                              Cons Octet o_6a (
                                                                Cons Octet o_6b (
                                                                  Cons Octet o_69 (
                                                                    Cons Octet o_6a (
                                                                      Cons Octet o_6b (
                                                                        Cons Octet o_6c (
                                                                          Cons Octet o_6a (
                                                                            Cons Octet o_6b (
                                                                              Cons Octet o_6c (
                                                                                Cons Octet o_6d (
                                                                                  Cons Octet o_6b (
                                                                                    Cons Octet o_6c (
                                                                                      Cons Octet o_6d (
                                                                                        Cons Octet o_6e (
                                                                                          Cons Octet o_6c (
                                                                                            Cons Octet o_6d (
                                                                                              Cons Octet o_6e (
                                                                                                Cons Octet o_6f (
                                                                                                  Cons Octet o_6d (
                                                                                                    Cons Octet o_6e (
                                                                                                      Cons Octet o_6f (
                                                                                                        Cons Octet o_70 (
                                                                                                          Cons Octet o_6e (
                                                                                                            Cons Octet o_6f (
                                                                                                              Cons Octet o_70 (
                                                                                                                Cons Octet o_71 (
                                                                                                                  Nil Octet
                                                                                                                )
                                                                                                              )
                                                                                                            )
                                                                                                          )
                                                                                                        )
                                                                                                      )
                                                                                                    )
                                                                                                  )
                                                                                                )
                                                                                              )
                                                                                            )
                                                                                          )
                                                                                        )
                                                                                      )
                                                                                    )
                                                                                  )
                                                                                )
                                                                              )
                                                                            )
                                                                          )
                                                                        )
                                                                      )
                                                                    )
                                                                  )
                                                                )
                                                              )
                                                            )
                                                          )
                                                        )
                                                      )
                                                    )
                                                  )
                                                )
                                              )
                                            )
                                          )
                                        )
                                      )
                                    )
                                  )
                                )
                              )
                            )
                          )
                        )
                      )
                    )
                  )
                )
              )
            )
          )
        )
      )
    )
  )

const input_55_a : List Octet = repeat_octet n55 o_61
const input_56_a : List Octet = repeat_octet n56 o_61
const input_64_a : List Octet = repeat_octet n64 o_61

const digest_empty : List Octet =
  Cons Octet o_e3 (
    Cons Octet o_b0 (
      Cons Octet o_c4 (
        Cons Octet o_42 (
          Cons Octet o_98 (
            Cons Octet o_fc (
              Cons Octet o_1c (
                Cons Octet o_14 (
                  Cons Octet o_9a (
                    Cons Octet o_fb (
                      Cons Octet o_f4 (
                        Cons Octet o_c8 (
                          Cons Octet o_99 (
                            Cons Octet o_6f (
                              Cons Octet o_b9 (
                                Cons Octet o_24 (
                                  Cons Octet o_27 (
                                    Cons Octet o_ae (
                                      Cons Octet o_41 (
                                        Cons Octet o_e4 (
                                          Cons Octet o_64 (
                                            Cons Octet o_9b (
                                              Cons Octet o_93 (
                                                Cons Octet o_4c (
                                                  Cons Octet o_a4 (
                                                    Cons Octet o_95 (
                                                      Cons Octet o_99 (
                                                        Cons Octet o_1b (
                                                          Cons Octet o_78 (
                                                            Cons Octet o_52 (
                                                              Cons Octet o_b8 (
                                                                Cons Octet o_55 (
                                                                  Nil Octet
                                                                )
                                                              )
                                                            )
                                                          )
                                                        )
                                                      )
                                                    )
                                                  )
                                                )
                                              )
                                            )
                                          )
                                        )
                                      )
                                    )
                                  )
                                )
                              )
                            )
                          )
                        )
                      )
                    )
                  )
                )
              )
            )
          )
        )
      )
    )
  )

const digest_abc : List Octet =
  Cons Octet o_ba (
    Cons Octet o_78 (
      Cons Octet o_16 (
        Cons Octet o_bf (
          Cons Octet o_8f (
            Cons Octet o_01 (
              Cons Octet o_cf (
                Cons Octet o_ea (
                  Cons Octet o_41 (
                    Cons Octet o_41 (
                      Cons Octet o_40 (
                        Cons Octet o_de (
                          Cons Octet o_5d (
                            Cons Octet o_ae (
                              Cons Octet o_22 (
                                Cons Octet o_23 (
                                  Cons Octet o_b0 (
                                    Cons Octet o_03 (
                                      Cons Octet o_61 (
                                        Cons Octet o_a3 (
                                          Cons Octet o_96 (
                                            Cons Octet o_17 (
                                              Cons Octet o_7a (
                                                Cons Octet o_9c (
                                                  Cons Octet o_b4 (
                                                    Cons Octet o_10 (
                                                      Cons Octet o_ff (
                                                        Cons Octet o_61 (
                                                          Cons Octet o_f2 (
                                                            Cons Octet o_00 (
                                                              Cons Octet o_15 (
                                                                Cons Octet o_ad (
                                                                  Nil Octet
                                                                )
                                                              )
                                                            )
                                                          )
                                                        )
                                                      )
                                                    )
                                                  )
                                                )
                                              )
                                            )
                                          )
                                        )
                                      )
                                    )
                                  )
                                )
                              )
                            )
                          )
                        )
                      )
                    )
                  )
                )
              )
            )
          )
        )
      )
    )
  )

const digest_fips_56 : List Octet =
  Cons Octet o_24 (
    Cons Octet o_8d (
      Cons Octet o_6a (
        Cons Octet o_61 (
          Cons Octet o_d2 (
            Cons Octet o_06 (
              Cons Octet o_38 (
                Cons Octet o_b8 (
                  Cons Octet o_e5 (
                    Cons Octet o_c0 (
                      Cons Octet o_26 (
                        Cons Octet o_93 (
                          Cons Octet o_0c (
                            Cons Octet o_3e (
                              Cons Octet o_60 (
                                Cons Octet o_39 (
                                  Cons Octet o_a3 (
                                    Cons Octet o_3c (
                                      Cons Octet o_e4 (
                                        Cons Octet o_59 (
                                          Cons Octet o_64 (
                                            Cons Octet o_ff (
                                              Cons Octet o_21 (
                                                Cons Octet o_67 (
                                                  Cons Octet o_f6 (
                                                    Cons Octet o_ec (
                                                      Cons Octet o_ed (
                                                        Cons Octet o_d4 (
                                                          Cons Octet o_19 (
                                                            Cons Octet o_db (
                                                              Cons Octet o_06 (
                                                                Cons Octet o_c1 (
                                                                  Nil Octet
                                                                )
                                                              )
                                                            )
                                                          )
                                                        )
                                                      )
                                                    )
                                                  )
                                                )
                                              )
                                            )
                                          )
                                        )
                                      )
                                    )
                                  )
                                )
                              )
                            )
                          )
                        )
                      )
                    )
                  )
                )
              )
            )
          )
        )
      )
    )
  )

const digest_55_a : List Octet =
  Cons Octet o_9f (
    Cons Octet o_43 (
      Cons Octet o_90 (
        Cons Octet o_f8 (
          Cons Octet o_d3 (
            Cons Octet o_0c (
              Cons Octet o_2d (
                Cons Octet o_d9 (
                  Cons Octet o_2e (
                    Cons Octet o_c9 (
                      Cons Octet o_f0 (
                        Cons Octet o_95 (
                          Cons Octet o_b6 (
                            Cons Octet o_5e (
                              Cons Octet o_2b (
                                Cons Octet o_9a (
                                  Cons Octet o_e9 (
                                    Cons Octet o_b0 (
                                      Cons Octet o_a9 (
                                        Cons Octet o_25 (
                                          Cons Octet o_a5 (
                                            Cons Octet o_25 (
                                              Cons Octet o_8e (
                                                Cons Octet o_24 (
                                                  Cons Octet o_1c (
                                                    Cons Octet o_9f (
                                                      Cons Octet o_1e (
                                                        Cons Octet o_91 (
                                                          Cons Octet o_0f (
                                                            Cons Octet o_73 (
                                                              Cons Octet o_43 (
                                                                Cons Octet o_18 (
                                                                  Nil Octet
                                                                )
                                                              )
                                                            )
                                                          )
                                                        )
                                                      )
                                                    )
                                                  )
                                                )
                                              )
                                            )
                                          )
                                        )
                                      )
                                    )
                                  )
                                )
                              )
                            )
                          )
                        )
                      )
                    )
                  )
                )
              )
            )
          )
        )
      )
    )
  )

const digest_56_a : List Octet =
  Cons Octet o_b3 (
    Cons Octet o_54 (
      Cons Octet o_39 (
        Cons Octet o_a4 (
          Cons Octet o_ac (
            Cons Octet o_6f (
              Cons Octet o_09 (
                Cons Octet o_48 (
                  Cons Octet o_b6 (
                    Cons Octet o_d6 (
                      Cons Octet o_f9 (
                        Cons Octet o_e3 (
                          Cons Octet o_c6 (
                            Cons Octet o_af (
                              Cons Octet o_0f (
                                Cons Octet o_5f (
                                  Cons Octet o_59 (
                                    Cons Octet o_0c (
                                      Cons Octet o_e2 (
                                        Cons Octet o_0f (
                                          Cons Octet o_1b (
                                            Cons Octet o_de (
                                              Cons Octet o_70 (
                                                Cons Octet o_90 (
                                                  Cons Octet o_ef (
                                                    Cons Octet o_79 (
                                                      Cons Octet o_70 (
                                                        Cons Octet o_68 (
                                                          Cons Octet o_6e (
                                                            Cons Octet o_c6 (
                                                              Cons Octet o_73 (
                                                                Cons Octet o_8a (
                                                                  Nil Octet
                                                                )
                                                              )
                                                            )
                                                          )
                                                        )
                                                      )
                                                    )
                                                  )
                                                )
                                              )
                                            )
                                          )
                                        )
                                      )
                                    )
                                  )
                                )
                              )
                            )
                          )
                        )
                      )
                    )
                  )
                )
              )
            )
          )
        )
      )
    )
  )

const digest_64_a : List Octet =
  Cons Octet o_ff (
    Cons Octet o_e0 (
      Cons Octet o_54 (
        Cons Octet o_fe (
          Cons Octet o_7a (
            Cons Octet o_e0 (
              Cons Octet o_cb (
                Cons Octet o_6d (
                  Cons Octet o_c6 (
                    Cons Octet o_5c (
                      Cons Octet o_3a (
                        Cons Octet o_f9 (
                          Cons Octet o_b6 (
                            Cons Octet o_1d (
                              Cons Octet o_52 (
                                Cons Octet o_09 (
                                  Cons Octet o_f4 (
                                    Cons Octet o_39 (
                                      Cons Octet o_85 (
                                        Cons Octet o_1d (
                                          Cons Octet o_b4 (
                                            Cons Octet o_3d (
                                              Cons Octet o_0b (
                                                Cons Octet o_a5 (
                                                  Cons Octet o_99 (
                                                    Cons Octet o_73 (
                                                      Cons Octet o_37 (
                                                        Cons Octet o_df (
                                                          Cons Octet o_15 (
                                                            Cons Octet o_46 (
                                                              Cons Octet o_68 (
                                                                Cons Octet o_eb (
                                                                  Nil Octet
                                                                )
                                                              )
                                                            )
                                                          )
                                                        )
                                                      )
                                                    )
                                                  )
                                                )
                                              )
                                            )
                                          )
                                        )
                                      )
                                    )
                                  )
                                )
                              )
                            )
                          )
                        )
                      )
                    )
                  )
                )
              )
            )
          )
        )
      )
    )
  )

theorem input_abc_length
  : Equal Nat (length Octet input_abc) (Suc (Suc (Suc Zero))) = Proved

theorem input_fips_56_length
  : Equal Nat (length Octet input_fips_56) n56 = Proved

theorem input_55_a_length
  : Equal Nat (length Octet input_55_a) n55 = Proved

theorem input_56_a_length
  : Equal Nat (length Octet input_56_a) n56 = Proved

theorem input_64_a_length
  : Equal Nat (length Octet input_64_a) n64 = Proved

theorem sha256_empty
  : Equal Bool (same_octets (sha256 input_empty) digest_empty) True = Proved

theorem sha256_abc
  : Equal Bool (same_octets (sha256 input_abc) digest_abc) True = Proved

theorem sha256_fips_56
  : Equal Bool (same_octets (sha256 input_fips_56) digest_fips_56) True = Proved

theorem sha256_55_a
  : Equal Bool (same_octets (sha256 input_55_a) digest_55_a) True = Proved

theorem sha256_56_a
  : Equal Bool (same_octets (sha256 input_56_a) digest_56_a) True = Proved

theorem sha256_64_a
  : Equal Bool (same_octets (sha256 input_64_a) digest_64_a) True = Proved

theorem pad_zeros_55_a
  : Equal Nat (sha256_pad_zeros input_55_a) Zero = Proved

theorem pad_zeros_56_a
  : Equal Nat (sha256_pad_zeros input_56_a) n63 = Proved
```

## Coverage and evidence boundary

The seed carries all six framed digest rows. The 55/56 cases also pin
the zero count; with the specified padding shape and field width, the
padded lengths are 64 and 128 octets. The full two-block digest rows
exercise block chaining, but no finite set proves general compression
or the unproved Word32 and length-field contracts.

The initial AC-1 source tip cited above was withdrawn after the
catalog-evidence-frontier stack-overflow failure. This seed is not yet
validated against an AC-1 respin. After the new §73.7 and packages land,
rebase this branch, refresh the contract source reference, and only then
check the extracted fence and required mutations. No Ken check, seed
execution, official conformance, CI, publication, or landing is claimed.

Clean-room record: first-party AC-2 frame, the initial §73.7 from the
cited AC-1 source, and first-principles expected-value checks recorded
in the CV review. No implementation source, `local/refs`, Yon, or
copyleft source was consulted for this seed.
