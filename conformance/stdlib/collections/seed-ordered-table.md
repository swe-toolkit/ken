# OrderedTable — conformance seed

Format: `../../README.md`.
Spec: `spec/50-stdlib/52-map.md` §3.
Provider: `catalog/packages/Data/Collections/OrderedTable.ken.md` at
`addef9c3ce3888be9daff6928fa4747faa0e774e`.

This case follows the exact spec and first-party provider. No external or
local reference implementations were consulted. It is an authored expectation;
no execution is claimed.

### stdlib/collections/ordered-table-update-is-inserted

- spec: `spec/50-stdlib/52-map.md` §3.
- promise class: durable invariant.
- given: construct `t` by inserting `1 ↦ 4`, then `2 ↦ 7`, into
  `empty Nat Nat Ord_instance_Nat`. Let `change` map `None` to `5` and
  `Some n` to `Suc n`. Apply `update` to key `2` and key `3`, each starting
  from `t`.
- expect: for each key, `updated_is_inserted` gives exact table equality to
  `insert key (change (lookup key t)) t`. The `to_list` of the key-2 result
  is `[(1,4), (2,8)]`; the key-3 result is `[(1,4), (2,7), (3,5)]`.
- why: the present and absent keys require different `Option` inputs, and
  their outputs pin both callback branches and the public equality law.
- gap: this output case does not measure the one-tree-walk implementation
  property.
