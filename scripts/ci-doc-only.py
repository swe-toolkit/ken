#!/usr/bin/env python3
"""Fail-closed changed-path classifier for the CI doc-only path."""
import argparse
import json
import sys

# These paths contain prose or agent coordination only; everything else is full CI.
ALLOW_PREFIXES = ("docs/", "agent/")
ALLOW_FILES = {"moot.toml"}
DENY_PREFIXES = ("docs/program/evidence/", "crates/", "catalog/", "spec/", "conformance/", ".github/", "scripts/")


def classify(paths):
    if not paths:
        return "full"
    for path in paths:
        if not isinstance(path, str) or not path or path.startswith("/") or ".." in path.split("/") or "." in path.split("/") or "" in path.split("/"):
            return "full"
        if path.startswith(DENY_PREFIXES) or not (path in ALLOW_FILES or path.startswith(ALLOW_PREFIXES)):
            return "full"
    return "doc-only"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("paths_json")
    args = parser.parse_args()
    try:
        with open(args.paths_json, encoding="utf-8") as handle:
            paths = json.load(handle)
        print(classify(paths) if isinstance(paths, list) else "full")
    except Exception:
        print("full")


if __name__ == "__main__":
    main()
