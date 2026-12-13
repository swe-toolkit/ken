# `Data.Text.Translate` conformance seed

## stdlib/text/squeeze-chunked

- spec: [§78.2 and §78.4](../../../spec/50-stdlib/78-byte-translation.md).
- given: squeeze set `[b]`, with `b"abbb"` fed whole or as `b"ab"` then
  `b"bb"`. In the refused twin, keep the first chunk's emissions but
  pass `squeeze_start` (`None`) instead of its returned state to the
  second chunk.
- expect: the whole and carried-state rows both emit `b"ab"`. The reset
  twin evaluates successfully to `b"abb"` and fails comparison with the
  positive bytes `b"ab"`.
- why: the last `b` emitted in the first chunk and the first `b` of the
  second chunk belong to one run. Resetting the state incorrectly emits
  the first `b` of the second chunk. Refuse the byte mismatch, not an
  import, elaboration or evaluation failure.

Evaluate the named closed values in the reference interpreter. The byte
strings in the table denote the corresponding `List UInt8` values. This
finite check does not prove `squeeze_chunked` for arbitrary states or chunks.

```ken
import Data.Text.Translate
  (MkSqueezeStep, SqueezeState, SqueezeStep, squeeze_list, squeeze_start, squeeze_step)

import Data.Collections.Derived (list_append)

const squeeze_set : List UInt8 = bytes_to_list b"b"

const first_chunk : List UInt8 = bytes_to_list b"ab"

const second_chunk : List UInt8 = bytes_to_list b"bb"

const first_step : SqueezeStep = squeeze_step squeeze_set squeeze_start first_chunk

fn finish_split (next_state : SqueezeState → SqueezeState) : List UInt8 =
  match first_step {
    MkSqueezeStep first_bytes state ↦
      match squeeze_step squeeze_set (next_state state) second_chunk {
        MkSqueezeStep second_bytes _ ↦ list_append UInt8 first_bytes second_bytes
      }
  }

const whole_squeeze : List UInt8 = squeeze_list squeeze_set (bytes_to_list b"abbb")

const split_squeeze : List UInt8 = finish_split (λs. s)

const reset_squeeze : List UInt8 = finish_split (λs. squeeze_start)
```

| Evaluated value | Expected result |
| --- | --- |
| `whole_squeeze`, `split_squeeze` | `b"ab"` |
| `reset_squeeze` | `b"abb"`, unequal to `b"ab"` |
