# Mirror verification package conformance seed

Format: `../../README.md`. These cases pin the locked behavior in
`spec/50-stdlib/74-mirror-verification.md` for the checksum and manifest
codec packages used by `tree_verify`. They do not specify a filesystem path
admission policy or verify the verifier's authority boundary; those belong to
the client contract and its own cases.

**Status.** These are `(oracle)` cases for confirmation against Ken's
reference interpreter when available. Until then, their expected results are
grounded in the normative spec and the package behavior delivered by
APP-TREE-VERIFY. No case asserts or implies a general path round-trip theorem:
that theorem was not delivered, and is not part of this contract. The current
cases assert individual specified operations and examples only.

## Checksum fold

### stdlib/mirror-verification/checksum-step-example (oracle)
- spec: `74 §1`
- given: `checksum_step 0 97`, where 97 is the `UInt8` byte value for `a`.
- expect: `97`.
- why: checks the specified multiplier, byte conversion, and modulus at a
  concrete input.

### stdlib/mirror-verification/checksum-from-empty-returns-accumulator
  (oracle)
- spec: `74 §1`
- given: `checksum_from 123 []`.
- expect: `123`.
- why: pins the specified empty-input base case independently of the append
  law and `checksum`'s zero initial accumulator.

### stdlib/mirror-verification/checksum-step-modulus-boundary (oracle)
- spec: `74 §1`
- given: `checksum_step 4294967290 0`.
- expect: `4294967034` (that is, `4294967291 - 257`).
- why: the unreduced product exceeds the modulus; this pins the specified
  modular reduction rather than only the multiply-and-add path.

### stdlib/mirror-verification/checksum-fold-input-order (oracle)
- spec: `74 §1`
- given: `checksum [97, 98]`.
- expect: `25027`, from the ordered updates `0 → 97 → 25027`.
- why: distinguishes input-order folding from reversal and pins the initial
  accumulator of `checksum` to zero.

### stdlib/mirror-verification/checksum-from-append-general-accumulator
  (oracle)
- spec: `74 §1.1`
- given: any `Int` accumulator `sum` and byte lists `xs` and `ys`, including
  either list empty.
- expect: the exported theorem states
  `checksum_from sum (list_append UInt8 xs ys) =
   checksum_from (checksum_from sum xs) ys`.
- why: the contract quantifies over the starting accumulator and both chunks;
  one zero-seed example alone would under-specify the law.

## Manifest line codec

### stdlib/mirror-verification/manifest-render-prefixes-and-fields (oracle)
- spec: `74 §2.1`
- given: each of `ManifestPruneFile "p"`, `ManifestPruneDirectory "p"`,
  `ManifestMakeDirectory "p"`, `ManifestDirectoryMode "p"`, and
  `ManifestRefuse "p"`, plus `ManifestCopy "p" "07"`.
- expect: their rendered lines, in the same order, are `prune-file p`,
  `prune-directory p`, `mkdir p`, `directory-mode p`, `refuse p`, and
  `copy p checksum=07`. No line has a terminating newline.
- why: pins every listed prefix and confirms that a copy line appends its
  checksum field without changing it.

### stdlib/mirror-verification/manifest-parser-recognizes-exact-prefixes
  (oracle)
- spec: `74 §2.1`
- given: parse each line `prune-file p`, `prune-directory p`, `mkdir p`,
  `directory-mode p`, `refuse p`, and `copy p checksum=07`.
- expect: respectively, `Some (ManifestPruneFile "p")`,
  `Some (ManifestPruneDirectory "p")`, `Some (ManifestMakeDirectory "p")`,
  `Some (ManifestDirectoryMode "p")`, `Some (ManifestRefuse "p")`, and
  `Some (ManifestCopy "p" "07")`.
- why: pins recognition of each exact prefix and field boundary.

### stdlib/mirror-verification/manifest-non-copy-preserves-remainder (oracle)
- spec: `74 §2.1`
- given: `parse_manifest_line "mkdir a checksum=tail"`.
- expect: `Some (ManifestMakeDirectory "a checksum=tail")`.
- why: non-copy kinds retain all remaining text as their display field; the
  copy separator has no special meaning in these lines.

### stdlib/mirror-verification/manifest-copy-uses-final-eligible-separator
  (oracle)
- spec: `74 §2.1`; scratch discriminator recorded in `74 §3`
- given: `parse_manifest_line "copy a checksum=5 checksum=7"`.
- expect: `Some (ManifestCopy "a checksum=5" "7")`.
- why: the parser recognizes the separator immediately before the maximal
  trailing decimal run. A first-separator parser produces different fields.

### stdlib/mirror-verification/manifest-copy-first-separator-twin (oracle)
- spec: `74 §2.1`
- given: `parse_manifest_line "copy p checksum=5 checksum=x"`.
- expect: `None`.
- why: there is no qualifying separator immediately before a trailing decimal
  run. A parser splitting at the earlier separator instead returns a copy
  line with non-decimal checksum text; this is the negative arm for the
  separator-boundary discriminator.

### stdlib/mirror-verification/manifest-copy-empty-checksum-is-syntactic
  (oracle)
- spec: `74 §2.1`
- given: `parse_manifest_line "copy p checksum="` and then
  `manifest_checksum_decimal` of the parsed line.
- expect: parsing succeeds with an empty checksum field, and the decimal
  predicate returns `True` for that field.
- why: the codec treats the empty digit list as decimal; it does not assert
  that this field is a rendered checksum or a valid checksum value.

### stdlib/mirror-verification/manifest-checksum-decimal-predicate (oracle)
- spec: `74 §2.1`
- given: `manifest_checksum_decimal` on `ManifestCopy "p" "07"`,
  `ManifestCopy "p" "7x"`, and `ManifestMakeDirectory "p"`.
- expect: `True`, `False`, and `True`, respectively.
- why: pins that only the copy checksum text is checked for decimal
  characters, while non-copy kinds satisfy the predicate.

### stdlib/mirror-verification/manifest-unknown-prefix-rejected (oracle)
- spec: `74 §2.1`
- given: `parse_manifest_line "copycat p"`.
- expect: `None`.
- why: only the exact listed prefixes are recognized.

## Path text

### stdlib/mirror-verification/path-plain-byte-boundary (oracle)
- spec: `74 §2.2`
- given: byte lists `[32]`, `[126]`, `[31]`, `[127]`, `[92]`, and `[]`.
- expect: `path_plain` returns `True` for `[32]`, `[126]`, and `[]`; it
  returns `False` for `[31]`, `[127]`, and `[92]`.
- why: pins the inclusive printable-ASCII range, the backslash exception,
  and the empty-list case.

### stdlib/mirror-verification/path-display-literal-and-escaped-bytes
  (oracle)
- spec: `74 §2.2`
- given: `display_path [32, 65, 92, 126, 127, 255]`.
- expect: the character list for ` A\x5c~\x7f\xff`.
- why: printable bytes other than backslash appear literally; backslash,
  DEL, and 255 are encoded with lowercase hexadecimal digits and high digit
  first.

### stdlib/mirror-verification/path-unescape-valid-lowercase-escape (oracle)
- spec: `74 §2.2`
- given: `unescape_path "A\x00\xff"`.
- expect: `Some [65, 0, 255]`.
- why: literal characters and complete lowercase `\xHH` sequences decode
  to bytes.

### stdlib/mirror-verification/path-unescape-malformed-escapes-rejected
  (oracle)
- spec: `74 §2.2`
- given: `unescape_path` applied separately to `"\x0"`, `"\q00"`,
  and `"\xAF"`.
- expect: `None` for each input.
- why: incomplete escapes, a wrong marker, and uppercase hex are outside the
  strict escape syntax.

### stdlib/mirror-verification/path-unescape-nonprintable-character-rejected
  (oracle)
- spec: `74 §2.2`
- given: `unescape_path` on a character list containing U+0001 as a literal
  character.
- expect: `None`.
- why: non-printable characters are not accepted as literal path text; they
  must not bypass the byte escape form.
