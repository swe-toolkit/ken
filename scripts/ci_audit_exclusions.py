"""Exact nextest integration targets whose authoritative execution is untraced."""
import re

INVENTORY = "scripts/ci-read-audit-untraced.tsv"
BINARY_ID = re.compile(r"[A-Za-z0-9_-]+::[A-Za-z0-9_-]+\Z")


def read_exclusions(root):
    ids = set()
    for line in (root / INVENTORY).read_text(encoding="utf-8").splitlines():
        if not line or line.startswith("#"):
            continue
        fields = line.split("\t")
        if (len(fields) != 3 or not BINARY_ID.fullmatch(fields[0]) or fields[0] in ids
                or not all(field.strip() for field in fields[1:])):
            raise ValueError(f"invalid untraced binary row: {line!r}")
        ids.add(fields[0])
    return ids


def validate_exclusions(ids, targets, language_layer, excluded, binary_lane):
    for binary in sorted(ids):
        if binary not in targets:
            raise ValueError(f"stale untraced binary ID: {binary}")
        _, name, source = targets[binary]
        if excluded(source, language_layer) or binary_lane(name) != "language":
            raise ValueError(f"untraced binary not in projected language lane: {binary}")
