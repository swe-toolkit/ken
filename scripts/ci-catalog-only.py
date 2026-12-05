#!/usr/bin/env python3
"""Classify changes confined to inputs stripped from the language checkout."""
import argparse
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tempfile

SCRIPTS = Path(__file__).resolve().parent


def classify(paths, root):
    if not isinstance(paths, list) or not paths:
        return "full"
    if any(not isinstance(path, str) or {"", ".", ".."}.intersection(path.split("/"))
           for path in paths):
        return "full"
    spec = importlib.util.spec_from_file_location("strip_catalog", SCRIPTS / "ci-strip-catalog.py")
    projection = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(projection)
    layer = projection.language_layer(root)
    remaining = [path for path in paths if not projection.excluded(path, layer)]
    if len(remaining) == len(paths):
        return "full"
    if remaining:
        # Reuse the unchanged doc-only allow/deny policy for the non-S paths.
        with tempfile.TemporaryDirectory() as temporary:
            document_paths = Path(temporary) / "paths.json"
            document_paths.write_text(json.dumps(remaining), encoding="utf-8")
            result = subprocess.run([sys.executable, SCRIPTS / "ci-doc-only.py", document_paths],
                                    check=True, capture_output=True, text=True)
        if result.stdout.strip() != "doc-only":
            return "full"
    return "catalog-only"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("paths_json", type=Path)
    parser.add_argument("--root", type=Path, default=Path.cwd(),
                        help="checkout providing the language layer (default: current directory)")
    args = parser.parse_args()
    try:
        paths = json.loads(args.paths_json.read_text(encoding="utf-8"))
        verdict = classify(paths, args.root)
    except Exception:
        verdict = "full"
    print(verdict)


if __name__ == "__main__":
    main()
