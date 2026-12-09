#!/usr/bin/env python3
"""Targeted durable tests for file-syscall and dep-info audit boundaries."""
from collections import defaultdict
from contextlib import redirect_stderr, redirect_stdout
import json
from io import StringIO
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from ci_read_audit import AuditError, Policy, audit_build, audit_runtime, dep_inputs, main, tracked_inputs, trace_paths


class ParserTests(unittest.TestCase):
    def read(self, text):
        return list(trace_paths(text.splitlines(), "/checkout/crates/probe"))

    def test_relative_fd_and_absolute_paths(self):
        self.assertEqual(self.read('''
1 openat(AT_FDCWD</checkout>, "library/manifest.toml", O_RDONLY) = 4</checkout/library/manifest.toml>
1 statx(3</checkout/library>, "manifest.toml", AT_STATX_SYNC_AS_STAT, STATX_ALL, {}) = 0
1 access("/checkout/spec/index.md", R_OK) = 0
'''), ["/checkout/library/manifest.toml"] * 2 + ["/checkout/spec/index.md"])

    def test_failed_probe_kept_and_write_only_dropped(self):
        self.assertEqual(self.read('''
1 newfstatat(AT_FDCWD</checkout>, "library/missing.toml", 0x1, 0) = -1 ENOENT (No such file or directory)
1 openat(AT_FDCWD</checkout>, "library/generated", O_WRONLY|O_CREAT, 0666) = 4
1 openat(AT_FDCWD</checkout>, "library/new", O_RDWR|O_EXCL|O_CREAT, 0666) = 6
1 openat(AT_FDCWD</checkout>, "library/input", O_RDWR|O_CREAT, 0666) = 5
'''), ["/checkout/library/missing.toml", "/checkout/library/input"])

    def test_unfinished_and_child_calls(self):
        self.assertEqual(self.read('''
1 openat(AT_FDCWD</checkout>, "examples/a", O_RDONLY <unfinished ...>
2 openat(AT_FDCWD</checkout>, "examples/b", O_RDONLY) = 4
1 <... openat resumed>) = 3
'''), ["/checkout/examples/b", "/checkout/examples/a"])

    def test_escaped_path_and_unresolved_descriptor(self):
        self.assertEqual(self.read(r'1 openat(AT_FDCWD</checkout>, "examples/a\011b", O_RDONLY) = 4'),
                         ["/checkout/examples/a\tb"])
        with self.assertRaisesRegex(AuditError, "undecoded dirfd"):
            self.read('1 openat(AT_FDCWD, "examples/relative", O_RDONLY) = 4')

    def test_dependency_escapes_and_continuations(self):
        self.assertEqual(dep_inputs('target/out.d: crates/q/src/lib.rs library/a\\ b \\\n library/c\n\nlib.rs:\n'),
                         ['crates/q/src/lib.rs', 'library/a b', 'library/c'])


class PolicyTests(unittest.TestCase):
    def policy(self):
        policy = Policy.__new__(Policy)
        policy.root = Path("/checkout")
        policy.target = Path("/checkout/target")
        policy.closures = {"probe": {"crates/probe", "crates/dep"}}
        policy.manifests = set()
        policy.targets = {"probe": ("probe", "probe", "crates/probe/src/lib.rs")}
        policy.prefixes = defaultdict(set, {"probe": {"library/covered/"}})
        policy.members = {"probe": "crates/probe"}
        policy.trees, policy.tracked = tracked_inputs(
            b"040000 tree a\tcrates\0"
            b"100644 blob b\tcrates/probe/src/lib.rs\0"
            b"100644 blob c\tcrates/ken-verify/src/scenario/tests/directory_stream.ken\0"
            b"040000 tree d\tcatalog\0"
            b"100644 blob e\tcatalog/known.ken\0"
            b"040000 tree f\texamples\0"
            b"100644 blob g\texamples/real.ken\0"
            b"120000 blob h\texamples/link\0"
        )
        policy.structural_cache = {}
        return policy

    def test_input_filter(self):
        policy = self.policy()
        for path in ("/usr/lib/os", "/checkout/target/debug/a", "/checkout/crates/dep/src/b.rs",
                     "/checkout/Cargo.lock"):
            self.assertIsNone(policy.input(path, "probe"), path)
        self.assertEqual(policy.input("/checkout/library/data", "probe"), "library/data")

    def test_unmapped_root_and_uncovered_owner_fail(self):
        policy = self.policy()
        paths = ("/checkout/unlisted/data", "/checkout/library/data", "/checkout/library/covered/data")
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "probe-123.42"
            path.write_text("".join(f'1 access("{f}", R_OK) = 0\n' for f in paths))
            findings, kept = audit_runtime(policy, self.listing(), d)
            self.assertEqual(findings, {("unmapped read root", "probe", "unlisted/data"),
                                        ("uncovered read", "probe", "library/data")})
            self.assertEqual(len(kept), 3)

    def structural_fixture(self, lines, *, policy=None):
        with tempfile.TemporaryDirectory() as d, redirect_stdout(StringIO()) as log:
            (Path(d) / "probe-123.42").write_text(lines)
            findings, _ = audit_runtime(policy or self.policy(), self.listing(), d)
            return findings, log.getvalue().splitlines()

    def test_structural_probe_requires_tracked_selecting_descendant(self):
        policy = self.policy()
        policy.prefixes["probe"].add("catalog/known.ken")
        findings, log = self.structural_fixture('''
1 readlink("/checkout/crates", 0x123, 4096) = -1 EINVAL (Invalid argument)
1 newfstatat(AT_FDCWD</checkout>, "catalog", {st_mode=S_IFDIR|0755}, 0) = 0
1 openat(AT_FDCWD</checkout>, "examples/real.ken", O_RDONLY|O_CLOEXEC) = 3
''', policy=policy)
        self.assertEqual(findings, {("uncovered read", "probe", "examples/real.ken")})
        self.assertEqual(log, ["CI_READ_AUDIT structural: probe\treadlink\tcrates",
                               "CI_READ_AUDIT structural: probe\tnewfstatat\tcatalog"])

    def test_directory_open_is_not_a_structural_probe(self):
        policy = self.policy()
        policy.prefixes["probe"].add("catalog/known.ken")
        findings, log = self.structural_fixture(
            '1 openat(AT_FDCWD</checkout>, "catalog", O_RDONLY|O_DIRECTORY|O_CLOEXEC) = 3\n',
            policy=policy)
        self.assertEqual(findings, {("uncovered read", "probe", "catalog")})
        self.assertEqual(log, [])

    def test_file_and_symlink_are_not_structural_trees(self):
        path = "crates/ken-verify/src/scenario/tests/directory_stream.ken"
        policy = self.policy()
        # Force the other two guards true, isolating the tree-vs-blob arm.
        policy.selecting_descendant = lambda *_: True
        for candidate in (path, "examples/link"):
            findings, log = self.structural_fixture(
                f'1 readlink("/checkout/{candidate}", 0x123, 4096) = -1 EINVAL (Invalid argument)\n',
                policy=policy)
            self.assertEqual(findings, {("uncovered read", "probe", candidate)})
            self.assertEqual(log, [])

    def test_tree_without_selecting_descendant_keeps_probe(self):
        findings, log = self.structural_fixture(
            '1 readlink("/checkout/examples", 0x123, 4096) = -1 EINVAL (Invalid argument)\n')
        self.assertEqual(findings, {("uncovered read", "probe", "examples")})
        self.assertEqual(log, [])

    def test_missing_tree_probe_is_not_structural_even_if_selected(self):
        policy = self.policy()
        policy.prefixes["probe"].add("examples/real.ken")
        findings, log = self.structural_fixture('''
1 newfstatat(AT_FDCWD</checkout>, "examples", 0x123, 0) = -1 ENOENT (No such file or directory)
1 newfstatat(AT_FDCWD</checkout>, "examples/missing.ken", 0x123, 0) = -1 ENOENT (No such file or directory)
''', policy=policy)
        self.assertEqual(findings, {("uncovered read", "probe", "examples"),
                                    ("uncovered read", "probe", "examples/missing.ken")})
        self.assertEqual(log, [])

    def test_test_artifact_accepts_binary_owner_but_normal_library_does_not(self):
        policy = self.policy()
        with tempfile.TemporaryDirectory() as d:
            (Path(d) / "probe-123.d").write_text(
                "target/probe-123: crates/probe/src/lib.rs library/covered/data\n")
            (Path(d) / "probe-lib.d").write_text(
                "target/libprobe.rlib: crates/probe/src/lib.rs library/covered/data\n")
            findings, kept = audit_build(policy, d, [self.listing()])
        self.assertEqual(kept, {("probe", "library/covered/data"), ("@probe", "library/covered/data")})
        self.assertEqual(findings, {("uncovered read", "@probe", "library/covered/data")})

    def test_missing_trace_for_executed_binary_fails_closed(self):
        with tempfile.TemporaryDirectory() as d:
            with self.assertRaisesRegex(AuditError, "missing trace for executed binaries: probe"):
                audit_runtime(self.policy(), self.listing(), d)

    def listing(self):
        return {"rust-suites": {"probe": {"binary-path": "/checkout/target/debug/probe-123",
                    "binary-id": "probe", "cwd": "/checkout", "testcases": {
                        "row": {"ignored": False, "filter-match": {"status": "matches"}}}}}}

    # Durable controls for the package owner and execution/trace relation.
    def doctest_case(self, *, filename=None, path="examples/real.ken", packages="probe",
                     log=None, mode="doctest"):
        policy = self.policy()
        policy.targets["probe"] = ("probe", "probe_lib", "crates/probe/src/lib.rs")
        policy.prefixes["probe"].add("examples/real.ken")
        with tempfile.TemporaryDirectory() as d, patch("ci_read_audit.Policy", return_value=policy):
            root = Path(d)
            report = root / "report.tsv"
            traces = root / "trace"
            traces.mkdir()
            if filename is not None:
                (traces / filename).write_text(f'1 openat(AT_FDCWD</checkout/crates/probe>, '
                                              f'"../../{path}", O_RDONLY) = 3\n')
            (root / "metadata.json").write_text("{}")
            (root / "packages").write_text(packages + "\n")
            if log is None:
                log = "   Doc-tests probe_lib\ntest crates/probe/src/lib.rs - f (line 1) ... ok\n"
            (root / "log").write_text(log)
            (root / "listing.json").write_text(json.dumps(self.listing()))
            inputs = [root / "packages", root / "log"] if mode == "doctest" else [root / "listing.json"]
            with redirect_stdout(StringIO()), redirect_stderr(StringIO()) as err:
                rc = main(["--report", str(report), str(root / "metadata.json"), mode,
                           *map(str, inputs), str(traces)])
            kept = report.read_text().splitlines() if report.is_file() else []
            return rc, err.getvalue().splitlines(), kept

    def test_d1_doctest_read_has_lib_binary_owner(self):
        self.assertEqual(self.doctest_case(filename="doctest.probe.42", packages="*"),
                         (0, [], ["probe\texamples/real.ken"]))

    def test_d2_uncovered_doctest_input_names_lib_binary_owner(self):
        rc, stderr, kept = self.doctest_case(filename="doctest.probe.42", path="examples/uncovered.ken")
        self.assertEqual(rc, 1)
        self.assertEqual(stderr[0], "CI_READ_AUDIT uncovered read: probe\texamples/uncovered.ken")
        self.assertEqual(kept, ["probe\texamples/uncovered.ken"])

    def test_d3_raw_rustdoc_basename_has_no_owner(self):
        self.assertEqual(self.doctest_case(filename="rust_out.1316288"),
                         (2, ["CI_READ_AUDIT error: unknown doctest trace: rust_out.1316288"], []))

    def test_d3b_wrong_prefix_with_valid_executed_package_is_rejected(self):
        self.assertEqual(self.doctest_case(filename="rust_out.probe.42"),
                         (2, ["CI_READ_AUDIT error: unknown doctest trace: rust_out.probe.42"], []))

    def test_d4_executed_doctest_package_requires_trace(self):
        self.assertEqual(self.doctest_case(),
                         (2, ["CI_READ_AUDIT error: doctest trace missing for: probe"], []))

    def test_d5_compile_only_and_ignored_doctests_need_no_trace(self):
        self.assertEqual(self.doctest_case(log="""   Doc-tests probe_lib
test lib.rs - f (line 1) - compile ... ok
test lib.rs - g (line 2) - compile fail ... ok
test lib.rs - h (line 3) ... ignored
"""), (0, [], []))

    def test_d6_trace_for_nonexecuted_package_is_rejected(self):
        self.assertEqual(self.doctest_case(filename="doctest.other.42"),
                         (2, ["CI_READ_AUDIT error: unknown doctest trace: doctest.other.42"], []))

    def test_d7_unmapped_doctest_header_is_rejected(self):
        self.assertEqual(self.doctest_case(log="   Doc-tests no_such_crate\n"),
                         (2, ["CI_READ_AUDIT error: unmapped doctest section: no_such_crate"], []))

    def test_d8_doctest_trace_is_not_a_nextest_trace(self):
        self.assertEqual(self.doctest_case(filename="doctest.probe.42", mode="runtime"),
                         (2, ["CI_READ_AUDIT error: unknown trace basename: doctest.probe.42"], []))

    def test_runner_doctest_without_package_returns_98(self):
        runner = Path(__file__).with_name("ci-read-audit-run")
        with tempfile.TemporaryDirectory() as d:
            stub = Path(d) / "strace"
            stub.write_text("#!/bin/sh\nexit 0\n")
            stub.chmod(0o755)
            env = {**os.environ, "PATH": d + os.pathsep + os.defpath, "KEN_READ_AUDIT_DIR": d}
            env.pop("CARGO_PKG_NAME", None)
            run = subprocess.run([str(runner), "/tmp/rust_out"], env=env, text=True, capture_output=True)
            self.assertEqual(run.returncode, 98)
            self.assertIn("doctest without package", run.stderr)

    def test_runner_missing_strace_returns_97(self):
        runner = Path(__file__).with_name("ci-read-audit-run")
        with tempfile.TemporaryDirectory() as d:
            run = subprocess.run([str(runner), "/bin/true"], env={**os.environ, "PATH": d,
                                 "KEN_READ_AUDIT_DIR": d}, text=True, capture_output=True)
            self.assertEqual(run.returncode, 97)
            self.assertIn("strace missing", run.stderr)


if __name__ == "__main__":
    unittest.main(verbosity=2)
