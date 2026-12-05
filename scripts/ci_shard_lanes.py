"""Default workspace test lanes; keep the existing global shard numbering."""

SHARD_LANES = {
    "language": tuple(range(7)),
    "catalog": tuple(range(7, 13)),
}
SHARD_LANES_BY_MODE = {
    "full": SHARD_LANES,
    "catalog-only": {"catalog": tuple(range(13))},
}


def binary_lane(binary_name):
    return "catalog" if binary_name.startswith("cat_") else "language"


def catalog_module(test_name):
    # The final component is a function name, not a module name.
    return any(part.startswith("cat_") for part in test_name.split("::")[:-1])


def test_lane(binary_name, identity):
    if catalog_module(identity[1]):
        return "catalog"
    return binary_lane(binary_name)


def has_catalog_module_rows(live, binary_names):
    return any(binary_lane(binary_names[row]) == "language" and catalog_module(row[1])
               for row in live)
