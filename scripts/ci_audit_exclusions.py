"""Exact nextest integration targets whose authoritative execution is untraced."""
import re

INVENTORY = "scripts/ci-read-audit-untraced.tsv"
BINARY_ID = re.compile(r"[A-Za-z0-9_-]+::[A-Za-z0-9_-]+\Z")


def read_binary_roster(root, filename, label):
    ids = set()
    for line in (root / filename).read_text(encoding="utf-8").splitlines():
        if not line or line.startswith("#"):
            continue
        fields = line.split("\t")
        if (len(fields) != 3 or not BINARY_ID.fullmatch(fields[0]) or fields[0] in ids
                or not all(field.strip() for field in fields[1:])):
            raise ValueError(f"invalid {label} binary row: {line!r}")
        ids.add(fields[0])
    return ids


def read_exclusions(root):
    return read_binary_roster(root, INVENTORY, "untraced")


def validate_binary_roster(ids, targets, label):
    if stale := sorted(ids - targets.keys()):
        raise ValueError(f"stale {label} binary ID: {stale[0]}")


def validate_exclusions(ids, targets, language_layer, excluded, binary_lane):
    validate_binary_roster(ids, targets, "untraced")
    for binary in sorted(ids):
        _, name, source = targets[binary]
        if excluded(source, language_layer) or binary_lane(name) != "language":
            raise ValueError(f"untraced binary not in projected language lane: {binary}")
