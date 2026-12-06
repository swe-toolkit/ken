# `Data.Binary.Checksum` — rolling byte checksum

`checksum` folds bytes from zero, multiplying by 257 and reducing modulo
4294967291 at each step. This is the checksum used by `tree_mirror`, not a
cryptographic integrity check. `checksum_from_append` lets a reader carry the
accumulator across chunks without changing the result.

```ken
import Data.Collections.Derived (list_append)

pub fn checksum_step (sum : Int) (byte : UInt8) : Int =
  mod_int (add_int (mul_int sum (257 : Int)) (uint8_to_int byte)) (4294967291 : Int)

pub fn checksum_from (sum : Int) (bytes : List UInt8) : Int =
  match bytes {
    Nil ↦ sum;
    Cons byte rest ↦ checksum_from (checksum_step sum byte) rest
  }

pub fn checksum (bytes : List UInt8) : Int = checksum_from (0 : Int) bytes

pub theorem checksum_from_append
      (sum : Int) (xs : List UInt8) (ys : List UInt8)
    : Equal Int
        (checksum_from sum (list_append UInt8 xs ys))
        (checksum_from (checksum_from sum xs) ys) =
  match xs {
    Nil ↦ Refl;
    Cons byte rest ↦ checksum_from_append (checksum_step sum byte) rest ys
  }
```
