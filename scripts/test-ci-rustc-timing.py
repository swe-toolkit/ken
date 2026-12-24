#!/usr/bin/env python3
"""Behavioral tests for CI rustc timing collection."""

import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
import unittest
from contextlib import redirect_stdout
from io import StringIO

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts" / "ci-rustc-timing.py"
SPEC = importlib.util.spec_from_file_location("ci_rustc_timing", SCRIPT)
TIMING = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(TIMING)


FAKE_RUSTC = """#!/usr/bin/env python3
import json
import os
import sys
import time
args = sys.argv[1:]
if 'FAKE_RUSTC_ARGS' in os.environ:
    with open(os.environ['FAKE_RUSTC_ARGS'], 'w') as out:
        json.dump(args, out)
for arg in args:
    if arg.startswith('--sleep='):
        time.sleep(float(arg.partition('=')[2]))
sys.exit(int(next((arg.partition('=')[2] for arg in args if arg.startswith('--exit=')), '0')))
"""


class RustcTimingTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.workspace = self.root / "workspace"
        self.package = self.workspace / "crates" / "ken-demo"
        self.package.mkdir(parents=True)
        (self.package / "Cargo.toml").write_text("[package]\nname='ken-demo'\n")
        self.source = self.package / "src" / "lib.rs"
        self.source.parent.mkdir()
        self.source.write_text("pub fn demo() {}\n")
        self.third_party = self.root / "registry" / "dep-1.0"
        self.third_party.mkdir(parents=True)
        (self.third_party / "Cargo.toml").write_text("[package]\nname='dep'\n")
        self.compiler = self.root / "fake-rustc"
        self.compiler.write_text(FAKE_RUSTC)
        self.compiler.chmod(0o755)
        self.log = self.root / "rustc-timings.jsonl"
        self.env = os.environ.copy()
        self.env.update({
            "CI_RUSTC_TIMING_LOG": str(self.log),
            "CI_RUSTC_TIMING_WORKSPACE": str(self.workspace),
            "GITHUB_WORKSPACE": str(self.workspace),
        })

    def invoke(self, manifest, *args):
        self.env["CARGO_MANIFEST_DIR"] = str(manifest)
        return subprocess.run(
            [sys.executable, str(SCRIPT), str(self.compiler), *args],
            env=self.env,
            check=False,
            capture_output=True,
            text=True,
        )

    def records(self):
        if not self.log.exists():
            return []
        return [json.loads(line) for line in self.log.read_text().splitlines()]

    def test_classifies_external_workspace_and_test_units(self):
        workspace = self.invoke(self.package, "--crate-name", "local_lib", str(self.source))
        external = self.invoke(self.third_party, "--crate-name", "dep_lib", str(self.source))
        test = self.invoke(self.package, "--crate-name", "integration", "--test", str(self.source))
        self.assertEqual([workspace.returncode, external.returncode, test.returncode], [0, 0, 0])
        records = self.records()
        self.assertEqual(
            [row["category"] for row in records],
            ["workspace_crate_chain", "third_party_dependencies", "test_binaries"],
        )
        self.assertEqual(
            [row["package"] for row in records],
            ["crates/ken-demo", "external/dep-1.0", "crates/ken-demo"],
        )

    def test_classifies_workspace_source_when_manifest_env_is_absent(self):
        self.env.pop("CARGO_MANIFEST_DIR", None)
        result = subprocess.run(
            [
                sys.executable,
                str(SCRIPT),
                str(self.compiler),
                "--crate-name",
                "local_lib",
                str(self.source),
            ],
            env=self.env,
            check=False,
            capture_output=True,
            text=True,
        )
        self.assertEqual(result.returncode, 0)
        record = self.records()[0]
        self.assertEqual(record["category"], "workspace_crate_chain")
        self.assertEqual(record["package"], "crates/ken-demo")

    def test_concurrent_compiler_processes_append_complete_records(self):
        def compile_unit(index):
            return self.invoke(
                self.package,
                "--crate-name",
                f"unit_{index}",
                "--sleep=0.01",
            )

        with ThreadPoolExecutor(max_workers=8) as pool:
            results = list(pool.map(compile_unit, range(8)))
        self.assertEqual([result.returncode for result in results], [0] * 8)
        records = self.records()
        self.assertEqual(len(records), 8)
        self.assertEqual({row["crate_name"] for row in records}, {f"unit_{i}" for i in range(8)})

    def test_propagates_compiler_failure_and_records_it(self):
        result = self.invoke(self.package, "--crate-name", "broken", "--exit=7")
        self.assertEqual(result.returncode, 7)
        row = self.records()[0]
        self.assertEqual(row["return_code"], 7)
        self.assertGreaterEqual(row["end_ns"], row["start_ns"])

    def test_metadata_probe_is_not_counted_as_a_compile_unit(self):
        result = subprocess.run(
            [sys.executable, str(SCRIPT), str(self.compiler), "--version"],
            env=self.env,
            check=False,
            capture_output=True,
            text=True,
        )
        self.assertEqual(result.returncode, 0)
        self.assertEqual(self.records(), [])

    def test_report_fails_closed_when_no_timing_units_were_recorded(self):
        output = StringIO()
        with redirect_stdout(output):
            result = TIMING.report(str(self.root / "missing.jsonl"), "1")
        self.assertEqual(result, 1)
        self.assertIn("status=missing-timing-categories", output.getvalue())

    def test_report_emits_all_three_categories_and_overlap_safe_wall_time(self):
        intervals = [(0, 10), (5, 15), (20, 25)]
        self.assertEqual(TIMING.interval_union_seconds(intervals), 2.0e-8)
        self.invoke(self.third_party, "--crate-name", "dep", "--sleep=0.01")
        self.invoke(self.package, "--crate-name", "lib", "--sleep=0.01")
        self.invoke(self.package, "--crate-name", "test", "--test", "--sleep=0.01")
        output = StringIO()
        with redirect_stdout(output):
            TIMING.report(str(self.log), "3")
        lines = output.getvalue().splitlines()
        self.assertEqual(len([line for line in lines if " category=" in line]), 3)
        for category in TIMING.CATEGORIES:
            self.assertIn(f"category={category}", output.getvalue())

    def package_source(self, package, source):
        """A source file of `package` in the temporary workspace."""
        manifest = self.workspace / "crates" / package
        path = manifest / source
        path.parent.mkdir(parents=True, exist_ok=True)
        (manifest / "Cargo.toml").write_text(f"[package]\nname='{package}'\n")
        path.write_text("pub fn demo() {}\n")
        return manifest, path

    def assert_level(self, level, package, source, *args, name="unit"):
        """Compile one unit; check its record and what reached the compiler."""
        manifest, path = self.package_source(package, source)
        received = self.root / "received.json"
        self.env["FAKE_RUSTC_ARGS"] = str(received)
        given = ["--crate-name", name, *args, str(path)]
        self.assertEqual(self.invoke(manifest, *given).returncode, 0)
        added = json.loads(received.read_text())
        self.assertEqual(added[:len(given)], given)
        self.assertEqual(self.records()[-1]["opt_level"], level)
        self.assertEqual(
            added[len(given):],
            [] if level == "0" else [
                "-C", "opt-level=2", "-C", "debug-assertions=on", "-C", "overflow-checks=on",
            ],
        )

    # Promise class of the four rows below: normative compatibility vector for
    # the Architect's table, evt_359r2zehwwa3 in thr_13d229qgzcj7g. Changing
    # which units CI optimizes takes a new ruling.

    def test_libraries_and_binaries_of_the_optimized_packages_get_level_two(self):
        for package in (
            "ken-cli", "ken-diagnostic", "ken-elaborator", "ken-foundation",
            "ken-interp", "ken-kernel", "ken-runtime", "ken-verify",
        ):
            with self.subTest(package=package):
                self.assert_level("2", package, "src/lib.rs", "--crate-type", "lib")
        self.assert_level("2", "ken-cli", "src/main.rs", "--crate-type", "bin")

    def test_only_the_elaborators_unit_tests_get_level_two(self):
        self.assert_level("2", "ken-elaborator", "src/lib.rs", "--test")
        for package in (
            "ken-cli", "ken-diagnostic", "ken-foundation", "ken-interp",
            "ken-kernel", "ken-runtime", "ken-verify",
        ):
            with self.subTest(package=package):
                self.assert_level("0", package, "src/lib.rs", "--test")

    def test_integration_tests_keep_level_zero(self):
        self.assert_level("0", "ken-cli", "tests/some_rows.rs", "--test")
        self.assert_level("0", "ken-elaborator", "tests/some_rows.rs", "--test")

    def test_archive_packages_build_scripts_and_dependencies_are_left_alone(self):
        self.assert_level("0", "ken-host", "src/lib.rs", "--crate-type", "staticlib")
        self.assert_level("0", "ken-runtime-support", "src/lib.rs", "--crate-type", "staticlib")
        self.assert_level("0", "ken-kernel", "build.rs", name="build_script_build")
        given = ["--crate-name", "dep", "-C", "opt-level=2", str(self.source)]
        self.assertEqual(self.invoke(self.third_party, *given).returncode, 0)
        received = json.loads(Path(self.env["FAKE_RUSTC_ARGS"]).read_text())
        self.assertEqual(received, given)

    def test_an_optimized_library_still_checks_assertions_and_overflow(self):
        """Promise class: durable invariant.

        MEASURED: a library the real rustc compiles through the wrapper panics
        on a false debug assertion and on an overflowing addition, and its
        record says level 2. CLAIMED: Ken's libraries keep both checks in CI.
        THE GAP: this library stands for the eight; the rows above show that
        each of them gets the same three arguments.
        """
        rustc = shutil.which("rustc")
        self.assertIsNotNone(rustc, "this test needs rustc")
        self.compiler = Path(rustc)
        manifest, library = self.package_source("ken-kernel", "src/lib.rs")
        library.write_text(
            "#[inline(never)] pub fn assert_small(n: u8) { debug_assert!(n < 9); }\n"
            "#[inline(never)] pub fn add_one(n: u8) -> u8 { n + 1 }\n"
        )
        built = self.invoke(
            manifest, "--crate-name", "checked", "--crate-type", "rlib", "--edition", "2021",
            "--out-dir", str(self.root), str(library),
        )
        self.assertEqual(built.returncode, 0, built.stderr)
        self.assertEqual(self.records()[-1]["opt_level"], "2")
        caller = self.root / "caller.rs"
        caller.write_text(
            "fn main() {\n"
            "    let n: u8 = std::env::args().nth(2).unwrap().parse().unwrap();\n"
            "    match std::env::args().nth(1).unwrap().as_str() {\n"
            "        \"assert\" => checked::assert_small(n),\n"
            "        _ => println!(\"{}\", checked::add_one(n)),\n"
            "    }\n"
            "}\n"
        )
        program = self.root / "caller"
        subprocess.run(
            [rustc, "--edition", "2021", "-C", "opt-level=2", "-o", str(program),
             "--extern", f"checked={self.root / 'libchecked.rlib'}", str(caller)],
            check=True, capture_output=True,
        )

        def run(what, n):
            return subprocess.run([program, what, n], check=False, capture_output=True, text=True)

        self.assertEqual(run("assert", "8").returncode, 0)
        self.assertEqual(run("add", "8").stdout, "9\n")
        self.assertIn("assertion failed: n < 9", run("assert", "9").stderr)
        self.assertIn("attempt to add with overflow", run("add", "255").stderr)

    def compile_everything(self, leave_out=None):
        """One unit of each kind the report expects, except `leave_out`."""
        self.invoke(self.third_party, "--crate-name", "dep")
        for package in TIMING.OPTIMIZED_PACKAGES:
            manifest, path = self.package_source(Path(package).name, "src/lib.rs")
            for kind, args in (("lib", []), ("unit_test", ["--test"])):
                if (kind, package) != leave_out:
                    self.invoke(manifest, "--crate-name", "unit", *args, str(path))

    def report(self):
        output = StringIO()
        with redirect_stdout(output):
            result = TIMING.report(str(self.log), "4")
        return result, output.getvalue()

    def test_report_passes_when_every_named_unit_is_at_level_two(self):
        self.compile_everything()
        result, output = self.report()
        self.assertEqual(result, 0, output)
        self.assertIn("kind=workspace_crate_chain opt_level=2 compiler_units=8 ", output)
        self.assertIn("kind=unit_test opt_level=2 compiler_units=1 ", output)
        self.assertIn("kind=unit_test opt_level=0 compiler_units=7 ", output)

    def test_report_fails_when_a_named_unit_is_not_at_level_two(self):
        for left_out, label in (
            (("lib", "crates/ken-runtime"), "workspace_crate_chain:crates/ken-runtime"),
            (("unit_test", "crates/ken-elaborator"), "unit_test:crates/ken-elaborator"),
        ):
            with self.subTest(left_out=left_out):
                self.log.unlink(missing_ok=True)
                self.compile_everything(left_out)
                result, output = self.report()
                self.assertEqual(result, 1)
                self.assertIn(f"status=not-optimized expected_opt_level=2 units={label}\n", output)


if __name__ == "__main__":
    unittest.main()
