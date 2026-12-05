#!/usr/bin/env python3
"""Controls for the catalog-only changed-path policy on a disposable layer."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).with_name("ci-catalog-only.py").resolve()
CORE = "catalog/packages/Core/Logic/A.ken.md"
ORDER = "catalog/packages/Data/Numeric/Nat/Order.ken.md"
LAYER = "scripts/ci-language-layer.txt"
S = "catalog/packages/Data/Vector/ExampleLaw.ken.md"


class CatalogOnlyTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        for path, contents in ((CORE, ""), (ORDER, ""),
                               (LAYER, f"catalog/packages/Core/\n{ORDER}\n")):
            file = self.root / path
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_text(contents)
        self.paths = self.root / "changed.json"

    def verdict(self):
        result = subprocess.run([sys.executable, SCRIPT, self.paths], cwd=self.root,
                                check=True, capture_output=True, text=True)
        return result.stdout.strip()

    def check(self, paths, expected):
        self.paths.write_text(json.dumps(paths))
        self.assertEqual(self.verdict(), expected)

    def test_strip_boundary_and_doc_mixture(self):
        self.check([S, "spec/50-stdlib/a.md", "spec/SPEC-PROGRESS.md",
                    "conformance/stdlib/a.md", "crates/ken-elaborator/tests/cat_z.rs",
                    "crates/ken-cli/tests/fixtures/cat_w/a.ken"], "catalog-only")
        self.check([S, "docs/a.md"], "catalog-only")
        self.check(["docs/a.md"], "full")  # top-level doc-only gate handles this

    def test_any_unstripped_path_keeps_full(self):
        for path in (CORE, ORDER, LAYER, "crates/ken-elaborator/src/lib.rs",
                     "crates/ken-elaborator/src/r_layer_tests/cat_x.rs",
                     "crates/x/tests/cat_y/mod.rs", "crates/x/tests/lang.rs",
                     ".github/workflows/ci.yml", "docs/program/evidence/timing.json"):
            with self.subTest(path=path):
                self.check([path], "full")
                self.check([S, path], "full")

    def test_malformed_paths_and_inputs_fail_closed(self):
        for value in ([], None, S, {"path": S}, [S, 42], [S, ""], [S, "/docs/a"],
                      [S, "docs//a"], [S, "docs/../a"], [S, "docs/./a"]):
            with self.subTest(value=value):
                self.check(value, "full")
        self.paths.write_text("[")
        self.assertEqual(self.verdict(), "full")
        self.paths.unlink()
        self.assertEqual(self.verdict(), "full")

    def test_invalid_or_unreadable_layer_fails_closed(self):
        layer = self.root / LAYER
        layer.write_text("catalog/packages/../broken\n")
        self.check([S], "full")
        layer.unlink()
        layer.mkdir()  # even a privileged runner cannot read this as a file
        self.check([S], "full")


if __name__ == "__main__":
    unittest.main()
