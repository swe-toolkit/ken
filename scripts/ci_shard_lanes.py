"""Default workspace test lanes; keep the existing global shard numbering."""

SHARD_LANES = {
    "language": tuple(range(7)),
    "catalog": tuple(range(7, 13)),
}


def binary_lane(binary_name):
    return "catalog" if binary_name.startswith("cat_") else "language"
