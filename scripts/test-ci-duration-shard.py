#!/usr/bin/env python3
"""Focused controls for duration shard selection."""
import csv
import importlib.util
import json
import os
import re
import resource
import statistics
from datetime import datetime
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch


SCRIPT = Path(__file__).with_name("ci-duration-shard.py").resolve()
_spec = importlib.util.spec_from_file_location("ci_duration_shard", SCRIPT)
_planner = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_planner)
SHARD_COUNT = _planner.N
HISTORICAL_SHARD_COUNT = 7


def timing_artifact(records, shard=1, run_id=1):
    return {
        "run_id": run_id,
        "shard": shard,
        "shard_count": SHARD_COUNT,
        "unit": "seconds",
        "records": [
            {**record, "result": record.get("result", "PASS")}
            for record in records
        ],
        "fallbacks": [],
    }


class DurationShardControls(unittest.TestCase):
    def test_oversized_bin_reaches_nextest_as_complete_bounded_filtersets(self):
        """Durable: exec reaches the cargo double with the exact planned union.

        The double records argv, not nextest's actual selection or execution.
        """
        binary = "fixture::ordinary"
        term_overhead = len(f"(binary_id(={binary}) & test(=))")
        # At equal duration, the first seven tests land one per bin. All
        # terms cost 800 bytes including the join, except those seven (+3).
        names = []
        for index in range(SHARD_COUNT * 250):
            prefix = f"t_{index:04d}_é"
            pad = 797 - term_overhead - len(prefix.encode("utf-8"))
            names.append(prefix + "x" * (pad + (3 if index < SHARD_COUNT else 0)))
        limit = 32 * os.sysconf("SC_PAGE_SIZE")
        inventory = {"test-count": len(names), "rust-suites": {binary: {
            "binary-id": binary, "binary-name": "ordinary",
            "testcases": {name: {"filter-match": {"status": "matches"}} for name in names},
        }}}
        evidence = timing_artifact([
            {"test_id": f"{binary} {name}", "seconds": 1} for name in names
        ])
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / "inventory.json").write_text(json.dumps(inventory))
            (root / "evidence.json").write_text(json.dumps(evidence))
            subprocess.run(
                [sys.executable, str(SCRIPT), "inventory.json", "evidence.json",
                 "--output-dir", "filters"], cwd=root, stdout=subprocess.DEVNULL, check=True,
            )
            plan = json.loads((root / "filters/assignments.json").read_text())
            runner = SCRIPT.with_name("run-ci-shard.sh")
            cargo = root / "cargo"
            cargo.write_text(
                f"#!{sys.executable}\n"
                "import json, sys\n"
                "with open('capture.jsonl', 'a') as capture:\n"
                "    print(json.dumps(sys.argv[1:]), file=capture)\n"
                "print('cargo double reached')\n"
            )
            cargo.chmod(0o755)
            env = {**os.environ, "PATH": f"{root}:{os.environ['PATH']}"}
            for item in plan["bins"]:
                with self.subTest(bin_number=item["bin"]):
                    expected = [(binary, name) for name in names[item["bin"] - 1::SHARD_COUNT]]
                    self.assertEqual(list(map(tuple, item["tests"])), expected)
                    self.assertEqual(len(item["filter"].encode("utf-8")), 200_000)
                    selection = f"filters/bin-{item['bin']}.filters"
                    capture = root / "capture.jsonl"
                    capture.unlink(missing_ok=True)
                    subprocess.run([runner, str(len(expected)), selection, "shard.log"],
                                   cwd=root, env=env, check=True)
                    [argv] = [json.loads(line) for line in capture.read_text().splitlines()]
                    self.assertEqual(argv[:2], ["nextest", "run"])
                    options = argv[argv.index("-E"):]
                    self.assertEqual(options[::2], ["-E"] * (len(options) // 2))
                    filters = options[1::2]
                    if limit <= 200_000:
                        self.assertGreater(len(filters), 1)
                    for expression in filters:
                        self.assertLessEqual(len(expression.encode("utf-8")) + 1, limit)
                    self.assertEqual(
                        [term for expression in filters for term in expression.split(" | ")],
                        [f"(binary_id(={binary_id}) & test(={name}))"
                         for binary_id, name in expected],
                    )
                    self.assertEqual((root / "shard.log").read_text(), "cargo double reached\n")

    def test_filter_guard_counts_utf8_and_terminating_nul(self):
        limit = 32 * os.sysconf("SC_PAGE_SIZE")
        overhead = len("(binary_id(=fixture) & test(=))")
        count = limit - 1 - overhead
        name = "é" * (count // 2) + "x" * (count % 2)
        with tempfile.TemporaryDirectory() as temporary:
            _planner.write_filter_file(temporary, 1, [("fixture", name)], limit)
            self.assertEqual(json.loads((Path(temporary) / "bin-1.filters").read_text()),
                             [[["fixture", name]]])
            with self.assertRaisesRegex(SystemExit, f"bin 1 filter term exceeds argv string limit {limit}"):
                _planner.write_filter_file(temporary, 1, [("fixture", name + "x")], limit)

    def test_aggregate_batches_emit_full_bin_timings_without_masking_skips(self):
        """Durable: the unchanged emitter distinguishes sibling and own skips.

        This exercises actual dispatch and a Nextest terminal-log double, not
        Nextest's scheduling or formatter implementation.
        """
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            binary = "fixture::ordinary"
            names = ["first_" + "x" * 17_000, "second_" + "x" * 17_000]
            identities = [f"{binary} {name}" for name in names]
            other = f"{binary} not_selected"
            # A 512 KiB Linux stack limit gives 128 KiB ARG_MAX and a
            # 32 KiB batching budget. Each chunk fits, but the two do not.
            def limit_stack():
                _, hard = resource.getrlimit(resource.RLIMIT_STACK)
                resource.setrlimit(resource.RLIMIT_STACK, (512 * 1024, hard))

            _planner.write_filter_file(root, 1, [(binary, name) for name in names], 32_768)
            listing = {"test-count": 3, "rust-suites": {binary: {
                "binary-id": binary, "binary-name": "ordinary",
                "testcases": {
                    name: {"filter-match": {"status": status}}
                    for name, status in [*[(name, "matches") for name in names],
                                         ("not_selected", "mismatch")]
                },
            }}}
            (root / "selected.json").write_text(json.dumps(listing))
            (root / "assignments.json").write_text(json.dumps({
                "bins": [{"tests": [(binary, name) for name in names]}]
                        + [{"tests": []} for _ in range(SHARD_COUNT - 1)],
                "fallbacks": [],
            }))
            (root / "fixture.json").write_text(json.dumps([identities, other]))
            cargo = root / "cargo"
            cargo.write_text(
                f"#!{sys.executable}\n"
                "import json, os, sys\n"
                "ids, other = json.load(open('fixture.json'))\n"
                "args = sys.argv[sys.argv.index('-E'):]\n"
                "assert len(args) == 2\n"
                "i = 0 if 'test(=first_' in args[1] else 1\n"
                "mode = os.environ['FIXTURE_MODE']\n"
                "def skip(identity):\n"
                "    print(f'SKIP [         ] (───────) {identity}')\n"
                "skip(ids[1-i])\n"
                "skip(other)\n"
                "if mode == 'unknown' and i == 0:\n"
                "    skip('unknown::bin missing')\n"
                "if mode == 'own' and i == 0:\n"
                "    skip(ids[i])\n"
                "else:\n"
                "    print(f'PASS [ 0.100s] (1/1) {ids[i]}')\n"
                "if mode == 'wrong_batch' and i == 0:\n"
                "    print(f'PASS [ 0.100s] (1/1) {ids[1]}')\n"
                "if mode == 'red' and i == 0:\n"
                "    sys.exit(17)\n"
            )
            cargo.chmod(0o755)
            runner = SCRIPT.with_name("run-ci-shard.sh")
            emitter = SCRIPT.with_name("ci-workspace-timings.py")
            for mode, runner_status in [
                ("green", 0), ("own", 0), ("unknown", 0), ("wrong_batch", 2), ("red", 17),
            ]:
                with self.subTest(mode=mode):
                    log = root / "shard.log"
                    artifact = root / "timings.json"
                    artifact.unlink(missing_ok=True)
                    env = {**os.environ, "PATH": f"{root}:{os.environ['PATH']}", "FIXTURE_MODE": mode}
                    process = subprocess.run(
                        [runner, "2", "bin-1.filters", log], cwd=root, env=env,
                        preexec_fn=limit_stack, capture_output=True,
                    )
                    self.assertEqual(process.returncode, runner_status, process.stderr[:500])
                    lines = log.read_text().splitlines()
                    self.assertIn(f"PASS [ 0.100s] (1/1) {identities[1]}", lines)
                    self.assertEqual(lines.count(f"SKIP [         ] (───────) {other}"), 2)
                    timing = subprocess.run(
                        [sys.executable, emitter, "emit", log, "selected.json", "assignments.json",
                         "1", "1", artifact], cwd=root, capture_output=True, text=True,
                    )
                    if mode == "own":
                        self.assertNotEqual(timing.returncode, 0)
                        self.assertIn(f"selected identity was skipped {binary} first_", timing.stderr)
                        self.assertFalse(artifact.exists())
                    elif mode == "unknown":
                        self.assertNotEqual(timing.returncode, 0)
                        self.assertIn("unknown skipped identity unknown::bin missing", timing.stderr)
                        self.assertFalse(artifact.exists())
                    elif mode == "wrong_batch":
                        self.assertNotEqual(timing.returncode, 0)
                        self.assertIn("duplicate terminal identity", timing.stderr)
                        self.assertFalse(artifact.exists())
                    else:
                        self.assertEqual(timing.returncode, 0, timing.stderr)
                        self.assertEqual(json.loads(artifact.read_text())["records"], [
                            {"test_id": identity, "seconds": 0.1, "result": "PASS"}
                            for identity in identities
                        ])

    def test_classified_shard_streams_progress_but_requires_final_roster(self):
        with tempfile.TemporaryDirectory() as scratch:
            root = Path(scratch)
            _planner.write_filter_file(root, 1, [("pkg::target", "row")], 32768)
            cargo = root / "cargo"
            cargo.write_text(
                "#!/bin/sh\n"
                "case \"$*\" in *'--status-level pass --final-status-level pass'*) ;; *) exit 91 ;; esac\n"
                "echo '  PASS [ 0.100s] (1/1) pkg::target row'\n"
                "if [ \"$STOP_BEFORE_SUMMARY\" = 1 ]; then exit 17; fi\n"
                "echo ' Summary [0.101s] 1 test run: 1 passed'\n"
                "echo '  PASS [ 0.100s] (1/1) pkg::target row'\n"
            )
            cargo.chmod(0o755)
            for stop, code in [(False, 0), (True, 17)]:
                with self.subTest(stop=stop):
                    log = root / "shard.log"
                    env = {**os.environ, "PATH": f"{root}:{os.environ['PATH']}",
                           "CI_GROUP_SELECTION": '{"matrix":{"include":[{}]}}',
                           "CI_TIMING_SHARD": "1", "STOP_BEFORE_SUMMARY": str(int(stop))}
                    run = subprocess.run([SCRIPT.with_name("run-ci-shard.sh"), "1",
                                          "bin-1.filters", log], cwd=root, env=env, capture_output=True)
                    self.assertEqual(run.returncode, code, run.stderr)
                    self.assertIn(b"CI_TEST_PROGRESS PASS", run.stdout)
                    parser = _planner.ci_workspace_timings
                    if stop:
                        with self.assertRaisesRegex(parser.TimingArtifactError, "missing terminal results"):
                            parser.parse_terminal_log(log.read_text(), {"pkg::target row"})
                    else:
                        self.assertEqual(parser.parse_terminal_log(log.read_text(), {"pkg::target row"}),
                                         [{"test_id": "pkg::target row", "seconds": 0.1, "result": "PASS"}])

    def test_formatter_projection_excludes_only_the_exact_rows_when_gated(self):
        corpus = _planner.FORMATTER_CORPUS_TESTS
        sibling = ("ken-elaborator", next(iter(corpus))[1] + "_future")
        rows = list(corpus) + [sibling, ("fixture::other", "ordinary")]
        suites = {
            str(index): {
                "binary-id": binary,
                "binary-name": "ken_elaborator" if binary == "ken-elaborator" else "other",
                "testcases": {name: {"filter-match": {"status": "matches"}}},
            }
            for index, (binary, name) in enumerate(rows)
        }
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            authority = root / "authority.json"
            filtered = root / "filtered.json"
            authority.write_text(json.dumps({"test-count": len(rows), "rust-suites": suites}))
            for skip in (False, True):
                _planner.filtered_projection(authority, filtered, skip)
                self.assertEqual(set(_planner.tests(json.loads(filtered.read_text()))),
                                 set(rows) - (corpus if skip else set()))
            # If either named row disappears, fail instead of silently accepting
            # an empty or stale skip population.
            suites.pop("0")
            authority.write_text(json.dumps({"test-count": len(rows) - 1, "rust-suites": suites}))
            with self.assertRaisesRegex(SystemExit, "formatter corpus exclusion missing"):
                _planner.filtered_projection(authority, filtered, True)

    def test_catalog_lane_filters_before_planning_and_keeps_global_slots(self):
        corpus = _planner.FORMATTER_CORPUS_TESTS
        ordinary = {("fixture::language", name) for name in
                    ("run", "outer::cat_x", "xcat_y::check", "cat::check")}
        ordinary.add(("fixture::cat_package", "run"))
        private = {("fixture", "cat_root::check"), ("fixture", "outer::cat_nested::check")}
        rows = corpus | ordinary | private

        def is_catalog(row):
            return row[0].rpartition("::")[2].startswith("cat_")

        def inventory(discovered):
            suites = {
                f"{binary} {test}": {
                    "binary-id": binary,
                    "binary-name": binary.rpartition("::")[2],
                    "testcases": {test: {"filter-match": {"status": "matches"}}},
                }
                for binary, test in discovered
            }
            return {"test-count": len(discovered), "rust-suites": suites}

        with tempfile.TemporaryDirectory() as temporary:
            authority = Path(temporary) / "authority.json"
            filtered = Path(temporary) / "filtered.json"
            for lane, catalog, expected_slots in (
                ("language", False, set(range(7))),
                ("catalog", True, set(range(7, 13))),
            ):
                authority.write_text(json.dumps(inventory(rows if catalog else {
                    row for row in rows if not is_catalog(row)
                })))
                for skip in (False, True):
                    _planner.filtered_projection(authority, filtered, skip, lane)
                    live = set(_planner.tests(json.loads(filtered.read_text())))
                    self.assertEqual(live, {
                        row for row in (ordinary | private if skip else rows)
                        if (is_catalog(row) or row in private) == catalog
                    })
                    rendered = [(f"{binary} {test}", binary, test) for binary, test in live]
                    plan = _planner._plan_bins(rendered, {r[0]: 1.0 for r in rendered}, lane=lane)
                    self.assertEqual(len(plan), 13)
                    self.assertTrue({i for i, row in enumerate(plan) if row[4]} <= expected_slots)
                    self.assertCountEqual([test for row in plan for test in row[4]], live)
            authority.write_text(json.dumps(inventory(rows - private)))
            with self.assertRaisesRegex(SystemExit, "no catalog module tests in non-catalog binaries"):
                _planner.filtered_projection(authority, filtered, lane="catalog")
            authority.write_text(json.dumps(inventory(rows)))
            with self.assertRaisesRegex(SystemExit, "catalog binary discovered in language projection"):
                _planner.filtered_projection(authority, filtered, lane="language")

    def test_catalog_only_uses_all_thirteen_slots_and_rejects_language_lane(self):
        identities = [("fixture::cat_package", f"test_{i}") for i in range(13)]
        live = [(f"{binary} {name}", binary, name) for binary, name in identities]
        durations = {row[0]: 1.0 for row in live}
        plan = _planner._plan_bins(live, durations, lane="catalog", mode="catalog-only")
        self.assertEqual([len(row[4]) for row in plan], [1] * 13)
        self.assertCountEqual([test for row in plan for test in row[4]], identities)
        with self.assertRaisesRegex(SystemExit, "requires the catalog lane"):
            _planner._plan_bins(live, durations, lane="language", mode="catalog-only")

    def test_live_native_binary_cannot_enter_a_shard(self):
        rows = [("fixture::ordinary", "ordinary", "ordinary_test", "matches")]
        rows.extend(
            (f"fixture::{name}", name, "native_test", "matches")
            for name in (
                "rt_parity_native",
                "px8f_buffer_native",
                "px8f_write_partition",
            )
        )
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            suites = {
                str(index): {
                    "binary-id": binary_id,
                    "binary-name": binary_name,
                    "testcases": {testcase: {"filter-match": {"status": status}}},
                }
                for index, (binary_id, binary_name, testcase, status) in enumerate(rows)
            }
            inventory = {"test-count": len(rows), "rust-suites": suites}
            evidence = timing_artifact([
                {"test_id": f"{binary_id} {testcase}", "seconds": 1}
                for binary_id, _, testcase, _ in rows
            ])
            (root / "inventory.json").write_text(json.dumps(inventory))
            (root / "evidence.json").write_text(json.dumps(evidence))
            result = subprocess.run(
                [sys.executable, str(SCRIPT), "inventory.json", "evidence.json"],
                cwd=root, text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                check=False,
            )
        self.assertEqual(result.returncode, 0, result.stderr)
        filters = [row["filter"] for row in json.loads(result.stdout)["bins"]]
        self.assertTrue(any("fixture::ordinary" in item for item in filters))
        for binary in ("rt_parity_native", "px8f_buffer_native", "px8f_write_partition"):
            self.assertFalse(any(binary in item for item in filters))

    def test_empty_eligible_population_is_rejected(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            inventory = {"test-count": 1, "rust-suites": {"empty": {"binary-id": "fixture::empty", "binary-name": "ordinary", "testcases": {}}, "native": {"binary-id": "fixture::native", "binary-name": "rt_parity_native", "testcases": {"t": {"filter-match": {"status": "matches"}}}}}}
            (root / "inventory.json").write_text(json.dumps(inventory))
            (root / "evidence.json").write_text(json.dumps(timing_artifact([{"test_id": "fixture::native t", "seconds": 1}])))
            result = subprocess.run([sys.executable, str(SCRIPT), "inventory.json", "evidence.json"], cwd=root, text=True, stderr=subprocess.PIPE, check=False)
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(result.stderr.strip(), "filtered live inventory selected zero testcases")

    def test_workspace_timing_sources_use_the_per_test_upper_envelope(self):
        older = _planner.read_durations(
            "docs/program/evidence/ci-workspace-timings-36265192923.tsv"
        )
        latest = _planner.read_durations(
            "docs/program/evidence/ci-workspace-timings-36276921102.tsv"
        )
        l2_completed = _planner.read_durations(
            "docs/program/evidence/ci-workspace-timings-36279697268-completed-shards.tsv"
        )
        previous = _planner.read_durations(
            "docs/program/evidence/ci-workspace-timings-36285524404.tsv"
        )
        current = _planner.read_durations(
            "docs/program/evidence/ci-workspace-timings-36295180542.tsv"
        )
        combined = _planner.read_durations(
            [
                "docs/program/evidence/ci-workspace-timings-36265192923.tsv",
                "docs/program/evidence/ci-workspace-timings-36276921102.tsv",
                "docs/program/evidence/ci-workspace-timings-36279697268-completed-shards.tsv",
                "docs/program/evidence/ci-workspace-timings-36285524404.tsv",
                "docs/program/evidence/ci-workspace-timings-36295180542.tsv",
            ]
        )
        self.assertEqual(len(older), 4148)
        self.assertEqual(len(latest), 4151)
        self.assertEqual(len(l2_completed), 1844)
        self.assertEqual(len(current), 4152)
        self.assertEqual(len(combined), 4154)
        self.assertEqual(len(set(combined) - set(current)), 2)
        old_faster_name = (
            "ken-elaborator::r3_c2_source_mixed_branch "
            "r3_4b_observation_feature_is_native_artifact_identical"
        )
        self.assertEqual(older[old_faster_name], 192.381)
        self.assertEqual(latest[old_faster_name], 316.023)
        self.assertEqual(l2_completed[old_faster_name], 293.142)
        self.assertEqual(combined[old_faster_name], 316.023)
        long_test = (
            "ken-elaborator::lang_mod_strict_resolution_d0 "
            "catalog_ambient_passthrough_migration_census"
        )
        self.assertEqual(previous[long_test], 423.314)
        self.assertEqual(current[long_test], 591.502)
        self.assertEqual(combined[long_test], 591.502)

    def test_two_run_mean_uses_computed_live_inventory(self):
        """Keep the historical measurements separate from a synthetic live set.

        MEASURED: the two captured timing populations each equal their own
        archived filtered inventories, and their per-identity max is stable.
        CLAIMED: the planner derives deltas, fallbacks, and stale identities
        from whichever live inventory is supplied, not a fixed population list.
        THE GAP: candidate CI must still report and attribute its real live
        inventory difference and measure the newly selected test durations.
        """
        run_a = Path("docs/program/evidence/ci-workspace-run-36371407331")
        run_b = Path("docs/program/evidence/ci-workspace-run-36372772505")
        timing_a = [run_a / f"shard-{shard}.json" for shard in range(1, 8)]
        timing_b = [run_b / f"shard-{shard}.json" for shard in range(1, 8)]
        samples_a = _planner.read_duration_sources(timing_a)
        samples_b = _planner.read_duration_sources(timing_b)
        durations_a = {
            test_id: max(values.values()) for test_id, values in samples_a.items()
        }
        durations_b = {
            test_id: max(values.values()) for test_id, values in samples_b.items()
        }
        self.assertEqual(set(durations_a), set(durations_b))
        samples = _planner.read_duration_sources([*timing_a, *timing_b])
        upper_envelope = {
            test_id: max(durations_a[test_id], durations_b[test_id])
            for test_id in durations_a
        }
        self.assertEqual(
            {test_id: max(values.values()) for test_id, values in samples.items()},
            upper_envelope,
        )

        baseline_a = json.loads((run_a / "inventory.json").read_text())
        baseline_b = json.loads((run_b / "inventory.json").read_text())
        base_live_a = {
            f"{binary_id} {name}"
            for binary_id, name in _planner.tests(baseline_a)
        }
        base_live_b = {
            f"{binary_id} {name}"
            for binary_id, name in _planner.tests(baseline_b)
        }
        self.assertEqual(base_live_a, base_live_b)
        self.assertEqual(base_live_a, set(durations_a))
        self.assertEqual(base_live_b, set(durations_b))

        # Begin with a separate historical inventory copy. These generic
        # edits make a synthetic removed identity and two kinds of missing
        # live identity without specifying the real current population.
        inventory = json.loads((run_a / "inventory.json").read_text())
        suites = {suite["binary-id"]: suite for suite in inventory["rust-suites"].values()}
        binary_id, removed_name = sorted(
            (binary_id, name)
            for binary_id, name in _planner.tests(inventory)
        )[0]
        removed_id = f"{binary_id} {removed_name}"
        suites[binary_id]["testcases"][removed_name]["filter-match"]["status"] = "mismatch"
        local_missing = "synthetic_unmeasured_binary_probe"
        suites[binary_id]["testcases"][local_missing] = {
            "filter-match": {"status": "matches"}
        }
        global_binary = "ci-duration-probe::without-measurements"
        inventory["rust-suites"]["ci-duration-probe"] = {
            "binary-id": global_binary,
            "binary-name": "ci-duration-probe",
            "testcases": {
                "synthetic_global_median_probe": {
                    "filter-match": {"status": "matches"}
                }
            },
        }
        inventory["test-count"] += 2
        live = sorted(
            (f"{binary_id} {name}", binary_id, name)
            for binary_id, name in _planner.tests(inventory)
        )
        live_ids = {rendered for rendered, _, _ in live}
        self.assertNotIn(removed_id, live_ids)
        self.assertIn(removed_id, {identity for identity in samples})

        calibration = Path("docs/program/evidence/ci-workspace-run-36341523886")
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            inventory_path = root / "inventory.json"
            inventory_path.write_text(json.dumps(inventory), encoding="utf-8")
            output = root / "plan"
            result = subprocess.run(
                [
                    sys.executable,
                    str(SCRIPT),
                    str(inventory_path),
                    *(str(path) for path in [*timing_a, *timing_b]),
                    "--population-baseline",
                    str(run_b / "inventory.json"),
                    "--wall-calibration",
                    str(calibration / "job-steps.tsv"),
                    "--wall-calibration-artifacts",
                    str(calibration),
                    "--output-dir",
                    str(output),
                ],
                text=True,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                check=False,
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            assignment = json.loads(result.stdout)
            self.assertTrue((output / "assignments.json").is_file())
            planning = json.loads(
                (output / "planning-evidence.json").read_text(encoding="utf-8")
            )

        resolved, expected_fallbacks, expected_single_run = (
            _planner.resolve_duration_sources(live, samples)
        )
        measured_live_ids = live_ids & set(samples)
        self.assertTrue(
            any(len(set(samples[test_id].values())) > 1 for test_id in measured_live_ids)
        )
        for test_id in measured_live_ids:
            self.assertEqual(resolved[test_id], statistics.mean(samples[test_id].values()))
        self.assertEqual(len(assignment["bins"]), SHARD_COUNT)
        assigned = [
            f"{binary_id} {name}"
            for shard in assignment["bins"]
            for binary_id, name in shard["tests"]
        ]
        self.assertEqual(len(assigned), len(set(assigned)))
        self.assertEqual(set(assigned), live_ids)
        self.assertNotIn(removed_id, set(assigned))
        self.assertIn(removed_id, result.stderr)
        self.assertEqual(assignment["fallbacks"], expected_fallbacks)
        self.assertEqual(planning["fallbacks"], expected_fallbacks)
        self.assertEqual(planning["single_run"], expected_single_run)
        self.assertEqual(planning["stale_timing_identities"], [removed_id])
        self.assertEqual(
            planning["measurement_sources"],
            sorted({source for values in samples.values() for source in values}),
        )
        self.assertEqual(
            planning["population_baseline"], str(run_b / "inventory.json")
        )
        delta = planning["population_delta"]
        self.assertEqual(delta["baseline_count"], len(base_live_b))
        self.assertEqual(delta["live_count"], len(live_ids))
        self.assertEqual(delta["added"], sorted(live_ids - base_live_b))
        self.assertEqual(delta["removed"], sorted(base_live_b - live_ids))
        self.assertEqual(delta["added_count"], len(delta["added"]))
        self.assertEqual(delta["removed_count"], len(delta["removed"]))
        expected_fallback_ids = live_ids - set(samples)
        self.assertEqual(
            {row["test_id"] for row in assignment["fallbacks"]},
            expected_fallback_ids,
        )
        measured_by_binary = {}
        for rendered, binary, _ in live:
            if rendered in samples:
                measured_by_binary.setdefault(binary, []).append(
                    statistics.mean(samples[rendered].values())
                )
        global_median = statistics.median(
            seconds for values in measured_by_binary.values() for seconds in values
        )
        for fallback in assignment["fallbacks"]:
            binary = fallback["test_id"].partition(" ")[0]
            if binary in measured_by_binary:
                self.assertEqual(fallback["method"], "binary-median")
                expected_seconds = statistics.median(measured_by_binary[binary])
            else:
                self.assertEqual(fallback["method"], "global-median")
                expected_seconds = global_median
            self.assertEqual(fallback["seconds"], expected_seconds)
        expected_single_run = []
        for rendered, _, _ in live:
            observations = samples.get(rendered, {})
            if len(observations) == 1:
                source, seconds = next(iter(observations.items()))
                expected_single_run.append({
                    "test_id": rendered,
                    "seconds": seconds,
                    "source": source,
                })
        self.assertEqual(planning["single_run"], expected_single_run)
        self.assertIn(
            f"{binary_id} {local_missing}",
            {row["test_id"] for row in assignment["fallbacks"]},
        )
        self.assertIn(
            f"{global_binary} synthetic_global_median_probe",
            {row["test_id"] for row in assignment["fallbacks"]},
        )
        for row in expected_fallbacks:
            if row["test_id"].startswith(global_binary + " "):
                self.assertEqual(row["method"], "global-median")
            else:
                self.assertEqual(row["method"], "binary-median")
        for shard in assignment["bins"]:
            measured_total = sum(
                resolved[f"{binary_id} {name}"]
                for binary_id, name in shard["tests"]
            )
            self.assertEqual(shard["seconds"], round(measured_total, 3))

    def test_third_run_reports_fallback_transitions_and_large_weight_changes(self):
        """Add a third complete run without naming identities to special-case.

        MEASURED: run C's source-shard map is checked per identity against raw
        shard artifacts, and selected timings equal the live inventory.
        CLAIMED: new measurements replace prior fallbacks, and every absolute
        weight change over 10s is reported with true source provenance.
        THE GAP: candidate PR and first post-landing runs must still provide
        actual acceptance measurements and identity attributions.
        """
        run_a = Path("docs/program/evidence/ci-workspace-run-36371407331")
        run_b = Path("docs/program/evidence/ci-workspace-run-36372772505")
        run_c = Path("docs/program/evidence/ci-workspace-run-36401179125")
        timing_paths = [
            *(run_a / f"shard-{shard}.json" for shard in range(1, 8)),
            *(run_b / f"shard-{shard}.json" for shard in range(1, 8)),
            *(run_c / f"shard-{shard}.json" for shard in range(1, 8)),
        ]
        source_run = json.loads((run_c / "run.json").read_text(encoding="utf-8"))
        self.assertEqual(source_run["id"], 36401179125)
        self.assertEqual(source_run["head_sha"], "c569eef94d3efeb9da81aae6efe541411496c531")
        self.assertEqual(source_run["conclusion"], "success")
        newest_source = f"run:{source_run['id']}"
        source_shards = {}
        samples = _planner.read_duration_sources(timing_paths, source_shards)
        source_ids = sorted({
            source for observations in samples.values() for source in observations
        })
        self.assertIn(newest_source, source_ids)
        self.assertEqual(len(source_ids), 3)
        raw_source_shards = {}
        for shard in range(1, HISTORICAL_SHARD_COUNT + 1):
            artifact = json.loads(
                (run_c / f"shard-{shard}.json").read_text(encoding="utf-8")
            )
            checked = _planner.ci_workspace_timings.validate_artifact(artifact)
            self.assertEqual(checked["run_id"], source_run["id"])
            self.assertEqual(checked["shard"], shard)
            self.assertTrue(all(row["result"] == "PASS" for row in checked["records"]))
            for row in artifact["records"]:
                key = (row["test_id"], newest_source)
                self.assertNotIn(key, raw_source_shards)
                raw_source_shards[key] = artifact["shard"]
        for key, raw_shard in raw_source_shards.items():
            self.assertEqual(
                source_shards.get(key), raw_shard,
                f"parsed source shard disagrees with raw artifact for {key[0]}",
            )

        inventory = json.loads((run_c / "inventory.json").read_text(encoding="utf-8"))
        live = sorted(
            (f"{binary_id} {name}", binary_id, name)
            for binary_id, name in _planner.tests(inventory)
        )
        live_ids = {rendered for rendered, _, _ in live}
        baseline_c = json.loads(
            (run_c / "inventory.json").read_text(encoding="utf-8")
        )
        baseline_c_ids = {
            f"{binary_id} {name}"
            for binary_id, name in _planner.tests(baseline_c)
        }
        self.assertEqual(live_ids, baseline_c_ids)
        c_selected = set()
        for shard in range(1, HISTORICAL_SHARD_COUNT + 1):
            artifact = _planner.ci_workspace_timings.validate_artifact(
                json.loads((run_c / f"shard-{shard}.json").read_text(encoding="utf-8"))
            )
            c_selected.update(row["test_id"] for row in artifact["records"])
        self.assertEqual(c_selected, live_ids)

        previous_samples = {
            test_id: {
                source: seconds
                for source, seconds in observations.items()
                if source != newest_source
            }
            for test_id, observations in samples.items()
            if any(source != newest_source for source in observations)
        }
        previous_resolved, previous_fallbacks, _ = (
            _planner.resolve_duration_sources(live, previous_samples)
        )
        resolved, expected_fallbacks, _ = _planner.resolve_duration_sources(
            live, samples
        )
        newest_source_dominates = []
        for test_id in live_ids:
            observations = samples.get(test_id, {})
            if observations:
                self.assertEqual(resolved[test_id], statistics.mean(observations.values()))
            previous_values = [
                seconds
                for source, seconds in observations.items()
                if source != newest_source
            ]
            if previous_values and observations.get(newest_source, 0) > max(previous_values):
                newest_source_dominates.append(test_id)
        self.assertTrue(newest_source_dominates)
        previous_fallback_by_id = {
            row["test_id"]: row for row in previous_fallbacks
        }
        current_fallback_by_id = {
            row["test_id"]: row for row in expected_fallbacks
        }
        expected_transitions = []
        expected_weight_changes = []
        for test_id in sorted(live_ids):
            previous_method = previous_fallback_by_id.get(test_id, {}).get(
                "method", "measured"
            )
            current_method = current_fallback_by_id.get(test_id, {}).get(
                "method", "measured"
            )
            previous_seconds = previous_resolved[test_id]
            current_seconds = resolved[test_id]
            if (
                test_id in previous_fallback_by_id
                and newest_source in samples.get(test_id, {})
            ):
                expected_transitions.append({
                    "test_id": test_id,
                    "source": newest_source,
                    "previous_method": previous_method,
                    "previous_seconds": round(previous_seconds, 3),
                    "source_seconds": samples[test_id][newest_source],
                    "source_shard": raw_source_shards[(test_id, newest_source)],
                    "current_seconds": round(current_seconds, 3),
                })
            delta_seconds = current_seconds - previous_seconds
            if abs(delta_seconds) > 10.0:
                expected_weight_changes.append({
                    "test_id": test_id,
                    "source": newest_source,
                    "previous_method": previous_method,
                    "previous_seconds": round(previous_seconds, 3),
                    "current_method": current_method,
                    "current_seconds": round(current_seconds, 3),
                    "delta_seconds": round(delta_seconds, 3),
                    "source_shard": raw_source_shards.get((test_id, newest_source)),
                })
        self.assertTrue(expected_transitions)
        self.assertTrue(expected_weight_changes)

        baseline_b = json.loads((run_b / "inventory.json").read_text(encoding="utf-8"))
        baseline_ids = {
            f"{binary_id} {name}"
            for binary_id, name in _planner.tests(baseline_b)
        }
        with tempfile.TemporaryDirectory() as temporary:
            output = Path(temporary) / "plan"
            result = subprocess.run(
                [
                    sys.executable,
                    str(SCRIPT),
                    str(run_c / "inventory.json"),
                    *(str(path) for path in timing_paths),
                    "--population-baseline",
                    str(run_c / "inventory.json"),
                    "--population-reference",
                    str(run_b / "inventory.json"),
                    "--wall-calibration",
                    str(run_c / "job-steps.tsv"),
                    "--wall-calibration-artifacts",
                    str(run_c),
                    "--output-dir",
                    str(output),
                ],
                text=True,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                check=False,
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            assignment = json.loads(result.stdout)
            planning = json.loads(
                (output / "planning-evidence.json").read_text(encoding="utf-8")
            )

        assigned = [
            f"{binary_id} {name}"
            for shard in assignment["bins"]
            for binary_id, name in shard["tests"]
        ]
        self.assertEqual(len(assigned), len(set(assigned)))
        self.assertEqual(set(assigned), live_ids)
        self.assertEqual(assignment["fallbacks"], expected_fallbacks)
        self.assertEqual(planning["fallbacks"], expected_fallbacks)
        planned_shards = {
            f"{binary_id} {name}": shard["bin"]
            for shard in assignment["bins"]
            for binary_id, name in shard["tests"]
        }
        for row in [*expected_transitions, *expected_weight_changes]:
            row["planned_shard"] = planned_shards[row["test_id"]]
        self.assertEqual(
            planning["measurement_sources"], source_ids
        )
        self.assertEqual(planning["weight_comparison_source"], newest_source)
        self.assertEqual(planning["fallback_to_measured"], expected_transitions)
        self.assertEqual(
            planning["weight_changes_over_10s"], expected_weight_changes
        )
        self.assertEqual(planning["population_baseline"], str(run_c / "inventory.json"))
        self.assertEqual(planning["population_reference"], str(run_b / "inventory.json"))
        current_delta = planning["population_delta"]
        self.assertEqual(current_delta["baseline_count"], len(baseline_c_ids))
        self.assertEqual(current_delta["live_count"], len(live_ids))
        self.assertEqual(current_delta["added"], sorted(live_ids - baseline_c_ids))
        self.assertEqual(current_delta["removed"], sorted(baseline_c_ids - live_ids))
        reference_delta = planning["population_reference_delta"]
        self.assertEqual(reference_delta["baseline_count"], len(baseline_ids))
        self.assertEqual(reference_delta["live_count"], len(live_ids))
        self.assertEqual(reference_delta["added"], sorted(live_ids - baseline_ids))
        self.assertEqual(reference_delta["removed"], sorted(baseline_ids - live_ids))
        expected_single_run = []
        for test_id, _, _ in live:
            observations = samples.get(test_id, {})
            if len(observations) == 1:
                source, seconds = next(iter(observations.items()))
                expected_single_run.append({
                    "test_id": test_id,
                    "seconds": seconds,
                    "source": source,
                })
        self.assertEqual(planning["single_run"], expected_single_run)

    def test_five_source_plan_uses_latest_live_baseline_and_provenance(self):
        """MEASURED: five run sources include exact D/E live unions and shards.

        CLAIMED: the latest baseline, source comparison, and placements derive
        from all five inputs while wall calibration stays on run C.
        THE GAP: the candidate PR and post-landing run must still measure AC-0.
        """
        run_a = Path("docs/program/evidence/ci-workspace-run-36371407331")
        run_b = Path("docs/program/evidence/ci-workspace-run-36372772505")
        run_c = Path("docs/program/evidence/ci-workspace-run-36401179125")
        run_d = Path("docs/program/evidence/ci-workspace-run-36417268028")
        run_e = Path("docs/program/evidence/ci-workspace-run-36419387050")
        timing_paths = [
            *(run_a / f"shard-{shard}.json" for shard in range(1, 8)),
            *(run_b / f"shard-{shard}.json" for shard in range(1, 8)),
            *(run_c / f"shard-{shard}.json" for shard in range(1, 8)),
            *(run_d / f"shard-{shard}.json" for shard in range(1, 8)),
            *(run_e / f"shard-{shard}.json" for shard in range(1, 8)),
        ]
        run_d_metadata = json.loads(
            (run_d / "run.json").read_text(encoding="utf-8")
        )
        run_e_metadata = json.loads(
            (run_e / "run.json").read_text(encoding="utf-8")
        )
        self.assertEqual(run_d_metadata["id"], 36417268028)
        self.assertEqual(
            run_d_metadata["head_sha"],
            "fc399ab1a9c2bfc4c9be717c10d1ec80797d747d",
        )
        self.assertEqual(run_d_metadata["conclusion"], "success")
        self.assertEqual(run_e_metadata["id"], 36419387050)
        self.assertEqual(
            run_e_metadata["head_sha"],
            "b10cbd567d24cb38251df429ed8f8e095229a107",
        )
        self.assertEqual(run_e_metadata["conclusion"], "success")
        newest_source = f"run:{run_e_metadata['id']}"
        source_shards = {}
        samples = _planner.read_duration_sources(timing_paths, source_shards)
        source_ids = sorted({
            source for observations in samples.values() for source in observations
        })
        self.assertEqual(len(source_ids), 5)
        self.assertIn(f"run:{run_d_metadata['id']}", source_ids)
        self.assertIn(newest_source, source_ids)

        raw_source_shards = {}
        live_by_run = {}
        for run_dir, metadata in ((run_d, run_d_metadata), (run_e, run_e_metadata)):
            inventory = json.loads(
                (run_dir / "inventory.json").read_text(encoding="utf-8")
            )
            expected_live = {
                f"{binary_id} {name}"
                for binary_id, name in _planner.tests(inventory)
            }
            selected = set()
            source_id = f"run:{metadata['id']}"
            for shard in range(1, HISTORICAL_SHARD_COUNT + 1):
                artifact = json.loads(
                    (run_dir / f"shard-{shard}.json").read_text(encoding="utf-8")
                )
                checked = _planner.ci_workspace_timings.validate_artifact(artifact)
                self.assertEqual(checked["run_id"], metadata["id"])
                self.assertEqual(checked["shard"], shard)
                self.assertTrue(
                    all(row["result"] == "PASS" for row in checked["records"])
                )
                for row in artifact["records"]:
                    test_id = row["test_id"]
                    self.assertNotIn(test_id, selected)
                    selected.add(test_id)
                    key = (test_id, source_id)
                    self.assertNotIn(key, raw_source_shards)
                    raw_source_shards[key] = artifact["shard"]
            self.assertEqual(selected, expected_live)
            live_by_run[metadata["id"]] = expected_live

        for key, raw_shard in raw_source_shards.items():
            self.assertEqual(
                source_shards.get(key), raw_shard,
                f"parsed source shard differs from raw run artifact for {key[0]}",
            )
        inventory_e = json.loads(
            (run_e / "inventory.json").read_text(encoding="utf-8")
        )
        live = sorted(
            (f"{binary_id} {name}", binary_id, name)
            for binary_id, name in _planner.tests(inventory_e)
        )
        live_ids = {rendered for rendered, _, _ in live}
        baseline_e_ids = live_by_run[run_e_metadata["id"]]
        self.assertEqual(live_ids, baseline_e_ids)

        previous_samples = {
            test_id: {
                source: seconds
                for source, seconds in observations.items()
                if source != newest_source
            }
            for test_id, observations in samples.items()
            if any(source != newest_source for source in observations)
        }
        previous_resolved, previous_fallbacks, _ = (
            _planner.resolve_duration_sources(live, previous_samples)
        )
        resolved, expected_fallbacks, _ = _planner.resolve_duration_sources(
            live, samples
        )
        for test_id in live_ids:
            observations = samples.get(test_id, {})
            if observations:
                self.assertEqual(resolved[test_id], statistics.mean(observations.values()))
        previous_fallback_by_id = {
            row["test_id"]: row for row in previous_fallbacks
        }
        current_fallback_by_id = {
            row["test_id"]: row for row in expected_fallbacks
        }
        expected_transitions = []
        expected_weight_changes = []
        for test_id in sorted(live_ids):
            previous_method = previous_fallback_by_id.get(test_id, {}).get(
                "method", "measured"
            )
            current_method = current_fallback_by_id.get(test_id, {}).get(
                "method", "measured"
            )
            previous_seconds = previous_resolved[test_id]
            current_seconds = resolved[test_id]
            if (
                test_id in previous_fallback_by_id
                and newest_source in samples.get(test_id, {})
            ):
                expected_transitions.append({
                    "test_id": test_id,
                    "source": newest_source,
                    "previous_method": previous_method,
                    "previous_seconds": round(previous_seconds, 3),
                    "source_seconds": samples[test_id][newest_source],
                    "source_shard": raw_source_shards[(test_id, newest_source)],
                    "current_seconds": round(current_seconds, 3),
                })
            delta_seconds = current_seconds - previous_seconds
            if abs(delta_seconds) > 10.0:
                expected_weight_changes.append({
                    "test_id": test_id,
                    "source": newest_source,
                    "previous_method": previous_method,
                    "previous_seconds": round(previous_seconds, 3),
                    "current_method": current_method,
                    "current_seconds": round(current_seconds, 3),
                    "delta_seconds": round(delta_seconds, 3),
                    "source_shard": raw_source_shards.get(
                        (test_id, newest_source)
                    ),
                })
        self.assertTrue(expected_weight_changes)

        baseline_b = json.loads((run_b / "inventory.json").read_text(encoding="utf-8"))
        baseline_b_ids = {
            f"{binary_id} {name}"
            for binary_id, name in _planner.tests(baseline_b)
        }
        with tempfile.TemporaryDirectory() as temporary:
            output = Path(temporary) / "plan"
            result = subprocess.run(
                [
                    sys.executable,
                    str(SCRIPT),
                    str(run_e / "inventory.json"),
                    *(str(path) for path in timing_paths),
                    "--population-baseline",
                    str(run_e / "inventory.json"),
                    "--population-reference",
                    str(run_b / "inventory.json"),
                    "--wall-calibration",
                    str(run_c / "job-steps.tsv"),
                    "--wall-calibration-artifacts",
                    str(run_c),
                    "--output-dir",
                    str(output),
                ],
                text=True,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                check=False,
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            assignment = json.loads(result.stdout)
            planning = json.loads(
                (output / "planning-evidence.json").read_text(encoding="utf-8")
            )

        assigned = [
            f"{binary_id} {name}"
            for shard in assignment["bins"]
            for binary_id, name in shard["tests"]
        ]
        self.assertEqual(len(assigned), len(set(assigned)))
        self.assertEqual(set(assigned), live_ids)
        self.assertEqual(assignment["fallbacks"], expected_fallbacks)
        self.assertEqual(planning["fallbacks"], expected_fallbacks)
        planned_shards = {
            f"{binary_id} {name}": shard["bin"]
            for shard in assignment["bins"]
            for binary_id, name in shard["tests"]
        }
        for row in [*expected_transitions, *expected_weight_changes]:
            row["planned_shard"] = planned_shards[row["test_id"]]
        self.assertEqual(planning["measurement_sources"], source_ids)
        self.assertEqual(planning["weight_comparison_source"], newest_source)
        self.assertEqual(planning["fallback_to_measured"], expected_transitions)
        self.assertEqual(
            planning["weight_changes_over_10s"], expected_weight_changes
        )
        self.assertEqual(
            planning["population_baseline"], str(run_e / "inventory.json")
        )
        self.assertEqual(
            planning["population_reference"], str(run_b / "inventory.json")
        )
        current_delta = planning["population_delta"]
        self.assertEqual(current_delta["baseline_count"], len(baseline_e_ids))
        self.assertEqual(current_delta["live_count"], len(live_ids))
        self.assertEqual(current_delta["added"], sorted(live_ids - baseline_e_ids))
        self.assertEqual(current_delta["removed"], sorted(baseline_e_ids - live_ids))
        reference_delta = planning["population_reference_delta"]
        self.assertEqual(reference_delta["baseline_count"], len(baseline_b_ids))
        self.assertEqual(reference_delta["live_count"], len(live_ids))
        self.assertEqual(reference_delta["added"], sorted(live_ids - baseline_b_ids))
        self.assertEqual(reference_delta["removed"], sorted(baseline_b_ids - live_ids))

    def test_single_run_observation_is_used_and_recorded_separately(self):
        """MEASURED: one run contributes the only passing duration for a live test.

        CLAIMED: it keeps that duration and is recorded separately from median
        fallbacks. THE GAP: source provenance must reach the emitted evidence.
        """
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            run_a = timing_artifact(
                [
                    {"test_id": "fixture::ordinary both", "seconds": 2.0},
                    {"test_id": "fixture::ordinary single", "seconds": 6.0},
                    {"test_id": "fixture::ordinary removed", "seconds": 100.0},
                ],
                run_id=71,
            )
            run_b = timing_artifact(
                [
                    {"test_id": "fixture::ordinary both", "seconds": 4.0},
                    {"test_id": "fixture::ordinary removed", "seconds": 200.0},
                ],
                run_id=72,
            )
            first_path = root / "run-a.json"
            second_path = root / "run-b.json"
            first_path.write_text(json.dumps(run_a), encoding="utf-8")
            second_path.write_text(json.dumps(run_b), encoding="utf-8")
            samples = _planner.read_duration_sources([first_path, second_path])

        live = [
            ("fixture::ordinary both", "fixture::ordinary", "both"),
            ("fixture::ordinary single", "fixture::ordinary", "single"),
            ("fixture::ordinary missing", "fixture::ordinary", "missing"),
            ("unmeasured::binary global", "unmeasured::binary", "global"),
        ]
        resolved, fallbacks, single_run = _planner.resolve_duration_sources(
            live, samples
        )
        self.assertEqual(resolved["fixture::ordinary both"], 3.0)
        self.assertEqual(resolved["fixture::ordinary single"], 6.0)
        self.assertEqual(resolved["fixture::ordinary missing"], 4.5)
        self.assertEqual(resolved["unmeasured::binary global"], 4.5)
        self.assertNotIn("fixture::ordinary removed", resolved)
        self.assertEqual(
            fallbacks,
            [
                {
                    "test_id": "fixture::ordinary missing",
                    "seconds": 4.5,
                    "method": "binary-median",
                },
                {
                    "test_id": "unmeasured::binary global",
                    "seconds": 4.5,
                    "method": "global-median",
                },
            ],
        )
        self.assertEqual(
            single_run,
            [
                {
                    "test_id": "fixture::ordinary single",
                    "seconds": 6.0,
                    "source": "run:71",
                }
            ],
        )

        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            first_path = root / "run-a.json"
            second_path = root / "run-b.json"
            first_path.write_text(json.dumps(run_a), encoding="utf-8")
            second_path.write_text(json.dumps(run_b), encoding="utf-8")
            inventory = {
                "test-count": 4,
                "rust-suites": {
                    "ordinary": {
                        "binary-id": "fixture::ordinary",
                        "binary-name": "ordinary",
                        "testcases": {
                            name: {"filter-match": {"status": "matches"}}
                            for name in ("both", "single", "missing")
                        },
                    },
                    "unmeasured": {
                        "binary-id": "unmeasured::binary",
                        "binary-name": "unmeasured",
                        "testcases": {
                            "global": {"filter-match": {"status": "matches"}}
                        },
                    },
                },
            }
            inventory_path = root / "inventory.json"
            inventory_path.write_text(json.dumps(inventory), encoding="utf-8")
            output = root / "plan"
            result = subprocess.run(
                [
                    sys.executable,
                    str(SCRIPT),
                    str(inventory_path),
                    str(first_path),
                    str(second_path),
                    "--population-baseline",
                    str(inventory_path),
                    "--output-dir",
                    str(output),
                ],
                text=True,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                check=False,
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            evidence = json.loads(
                (output / "planning-evidence.json").read_text(encoding="utf-8")
            )
            self.assertEqual(evidence["single_run"], single_run)
            self.assertEqual(evidence["fallbacks"], fallbacks)
            self.assertEqual(evidence["population_delta"]["added"], [])
            self.assertEqual(evidence["population_delta"]["removed"], [])

    def test_stale_only_source_binary_uses_global_median(self):
        """A stale-only source binary must not manufacture a binary fallback.

        MEASURED: live binaries contribute durations 2 and 4; only a stale
        identity supplies a duration for the replacement's binary.
        CLAIMED: the replacement falls back to the global live median, 3, not
        the stale binary's 10,000.
        THE GAP: this resolver control does not establish candidate-run timing
        evidence; actual new-test durations and shards remain pending CI.
        """
        live = [
            ("fixture::measured-a measured", "fixture::measured-a", "measured"),
            ("fixture::measured-b measured", "fixture::measured-b", "measured"),
            ("stale-crate::binary replacement", "stale-crate::binary", "replacement"),
        ]
        stale_id = "stale-crate::binary retired"
        samples = {
            "fixture::measured-a measured": {"run:101": 2.0},
            "fixture::measured-b measured": {"run:102": 4.0},
            stale_id: {"run:101": 10_000.0},
        }

        resolved, fallbacks, single_run = _planner.resolve_duration_sources(
            live, samples
        )

        replacement_id = "stale-crate::binary replacement"
        self.assertNotIn(stale_id, {test_id for test_id, _, _ in live})
        self.assertEqual(resolved[replacement_id], 3.0)
        self.assertEqual(
            fallbacks,
            [{
                "test_id": replacement_id,
                "seconds": 3.0,
                "method": "global-median",
            }],
        )
        self.assertEqual(
            single_run,
            [
                {
                    "test_id": "fixture::measured-a measured",
                    "seconds": 2.0,
                    "source": "run:101",
                },
                {
                    "test_id": "fixture::measured-b measured",
                    "seconds": 4.0,
                    "source": "run:102",
                },
            ],
        )

    def test_workspace_plan_lpt_balances_latest_live_defaults(self):
        source = Path(
            "docs/program/evidence/ci-workspace-timings-36295180542.tsv"
        ).resolve()
        suites = {}
        latest = {}
        by_shard = {}
        for line in source.read_text(encoding="utf-8").splitlines():
            match = _planner.NEXTTEST_TIMING_ROW.fullmatch(line)
            self.assertIsNotNone(match, line)
            binary_id, _, name = match.group("test_id").partition(" ")
            suite = suites.setdefault(binary_id, {
                "binary-id": binary_id,
                "binary-name": binary_id.rpartition("::")[2] or binary_id,
                "testcases": {},
            })
            self.assertNotIn(name, suite["testcases"])
            suite["testcases"][name] = {"filter-match": {"status": "matches"}}
            seconds = float(match.group("seconds"))
            latest[f"{binary_id} {name}"] = seconds
            shard = int(match.group("shard"))
            count, total = by_shard.get(shard, (0, 0.0))
            by_shard[shard] = (count + 1, total + seconds)
        # Model current-main identities absent from run 362951: the re-enabled
        # ds5b test, three H1 tests, four inline interp tests, four later
        # additions, and two current cat1 fixture probes. The H1 host tests
        # were renamed on main.
        active_tests = (
            (
                "ken-elaborator::ds5b_dependent_match_refinement_acceptance",
                "two_vector_zip_recursive_step_convoy_fixture",
            ),
            (
                "ken-elaborator::cat_bsearch_acceptance",
                "ordered_search_publishes_exactly_its_authorized_surface",
            ),
            (
                "ken-elaborator::cc7_argparse_acceptance",
                "render_host_identity_checks_flat_and_qualified_alias_forgery",
            ),
            (
                "ken-elaborator::cc8_env_config_decoder_acceptance",
                "render_host_identity_checks_flat_and_qualified_alias_forgery",
            ),
            (
                "ken-interp",
                "eval::ds5b_cast_regular_tests::equal_inductive_type_app_cast_ignores_neutral_proof",
            ),
            (
                "ken-interp",
                "eval::ds5b_cast_regular_tests::distinct_inductive_type_app_indices_do_not_cast",
            ),
            (
                "ken-interp",
                "eval::ds5b_cast_regular_tests::neutral_inductive_type_app_index_does_not_cast",
            ),
            (
                "ken-interp",
                "eval::ds5b_cast_regular_tests::unknown_proof_blocks_equal_inductive_type_app_cast",
            ),
            (
                "ken-elaborator::cat5_parsing_package",
                "cat5_source_id_host_read_rejects_forged_qualified_provider_alias",
            ),
            (
                "ken-elaborator::cat_deque_acceptance",
                "deque_host_read_rejects_forged_qualified_provider_alias",
            ),
            (
                "ken-elaborator::cc5_pretty_doc_acceptance",
                "render_host_read_ignores_forged_flat_fixture_alias",
            ),
            (
                "ken-elaborator::map_build_acceptance",
                "checked_map_host_read_ignores_forged_flat_aliases",
            ),
            (
                "ken-elaborator::cat1_lawful_functors_package",
                "transport_fixture_aliases_reject_forged_qualified_provider_key",
            ),
            (
                "ken-elaborator::cat1_lawful_functors_package",
                "lawful_fixture_withhold_rejects_forged_qualified_provider_key",
            ),
        )
        for binary_id, name in active_tests:
            active_suite = suites[binary_id]
            self.assertNotIn(name, active_suite["testcases"])
            self.assertNotIn(f"{binary_id} {name}", latest)
            active_suite["testcases"][name] = {
                "filter-match": {"status": "matches"}
            }
        expected_shards = {
            1: (592, 2598.135), 2: (593, 1760.703),
            3: (593, 2037.521), 4: (594, 2437.975),
            5: (594, 2572.145), 6: (593, 1459.319),
            7: (593, 1650.851),
        }
        self.assertEqual(set(by_shard), set(expected_shards))
        for shard, (count, seconds) in expected_shards.items():
            self.assertEqual(by_shard[shard][0], count)
            self.assertAlmostEqual(by_shard[shard][1], seconds)
        summaries = (
            Path("docs/program/evidence/ci-nextest-summaries-36295180542.tsv")
            .read_text(encoding="utf-8").splitlines()
        )
        summary_counts = {}
        for line in summaries:
            job, summary = line.split("\t", 1)
            match = re.fullmatch(r"test shard (\d+)/7", job)
            if match:
                count_match = re.search(r"(\d+) tests run: (\d+) passed", summary)
                self.assertIsNotNone(count_match, summary)
                self.assertEqual(count_match.group(1), count_match.group(2))
                summary_counts[int(match.group(1))] = int(count_match.group(1))
        self.assertEqual(
            summary_counts,
            {shard: count for shard, (count, _) in expected_shards.items()},
        )
        inventory = {
            "test-count": sum(len(suite["testcases"]) for suite in suites.values()),
            "rust-suites": {str(index): suite for index, suite in enumerate(suites.values())},
        }
        identities = {
            (suite["binary-id"], name)
            for suite in suites.values()
            for name in suite["testcases"]
        }
        self.assertEqual(len(identities), len(latest) + len(active_tests))
        measured_by_binary = {}
        for binary_id, name in identities:
            rendered = f"{binary_id} {name}"
            if rendered in latest:
                measured_by_binary.setdefault(binary_id, []).append(latest[rendered])
        global_median = statistics.median(latest.values())
        binary_medians = {
            binary_id: statistics.median(values)
            for binary_id, values in measured_by_binary.items()
        }
        planned_durations = {}
        expected_fallbacks = []
        for binary_id, name in sorted(identities, key=lambda pair: f"{pair[0]} {pair[1]}"):
            rendered = f"{binary_id} {name}"
            if rendered in latest:
                planned_durations[rendered] = latest[rendered]
                continue
            method = "binary-median" if binary_id in binary_medians else "global-median"
            seconds = binary_medians.get(binary_id, global_median)
            planned_durations[rendered] = seconds
            expected_fallbacks.append({
                "test_id": rendered,
                "seconds": seconds,
                "method": method,
            })

        with tempfile.TemporaryDirectory() as temporary:
            inventory_path = Path(temporary) / "inventory.json"
            inventory_path.write_text(json.dumps(inventory), encoding="utf-8")

            def run_plan():
                output_dir = Path(temporary) / "lpt-plan"
                command = [
                    sys.executable,
                    str(SCRIPT),
                    str(inventory_path),
                    str(source),
                    "--output-dir",
                    str(output_dir),
                ]
                result = subprocess.run(
                    command,
                    text=True,
                    stdout=subprocess.PIPE,
                    stderr=subprocess.PIPE,
                    check=False,
                )
                self.assertEqual(result.returncode, 0, result.stderr)
                assignment = json.loads(result.stdout)
                self.assertEqual(
                    json.loads((output_dir / "assignments.json").read_text()),
                    assignment,
                )
                return assignment, result.stderr

            assignment, balance_stderr = run_plan()
            balanced_plan = assignment["bins"]
            self.assertEqual(assignment["fallbacks"], expected_fallbacks)

        def assigned_bins(plan):
            planned = [
                tuple(identity)
                for shard in plan
                for identity in shard["tests"]
            ]
            self.assertEqual(len(planned), len(identities))
            self.assertEqual(len(set(planned)), len(identities))
            self.assertEqual(set(planned), identities)
            return {
                tuple(identity): shard["bin"]
                for shard in plan
                for identity in shard["tests"]
            }

        balanced_bins = assigned_bins(balanced_plan)
        expected_lpt = [set() for _ in range(SHARD_COUNT)]
        expected_lpt_loads = [0.0] * SHARD_COUNT
        lpt_rows = sorted(
            (
                f"{binary_id} {name}",
                binary_id,
                name,
            )
            for binary_id, name in identities
        )
        lpt_rows.sort(key=lambda row: (-planned_durations[row[0]], row[0]) )
        for rendered, binary_id, name in lpt_rows:
            shard = min(
                range(SHARD_COUNT),
                key=lambda index: (expected_lpt_loads[index], index),
            )
            expected_lpt[shard].add((binary_id, name))
            expected_lpt_loads[shard] += planned_durations[rendered]
        self.assertEqual(
            [
                {tuple(identity) for identity in shard["tests"]}
                for shard in balanced_plan
            ],
            expected_lpt,
        )

        def planned_loads(plan):
            return [
                sum(
                    planned_durations[f"{binary_id} {name}"]
                    for binary_id, name in shard["tests"]
                )
                for shard in plan
            ]

        balanced_loads = planned_loads(balanced_plan)
        binary_fallback_count = sum(
            fallback["method"] == "binary-median" for fallback in expected_fallbacks
        )
        global_fallback_count = len(expected_fallbacks) - binary_fallback_count
        self.assertIn(
            f"using per-binary median for {binary_fallback_count}, crate median for 0, and global median "
            f"for {global_fallback_count} of {len(active_tests)} unmeasured workspace tests",
            balance_stderr,
        )
        self.assertAlmostEqual(sum(balanced_loads), sum(planned_durations.values()))
        self.assertEqual(len(balanced_plan), SHARD_COUNT)
        for shard, expected_load in zip(balanced_plan, balanced_loads):
            self.assertAlmostEqual(shard["seconds"], expected_load, delta=0.00051)
        envelope_loads = [shard["seconds"] for shard in balanced_plan]
        primary_durations = _planner.read_durations([source])
        active_rendered = {f"{binary_id} {name}" for binary_id, name in active_tests}
        for rendered in active_rendered:
            self.assertNotIn(rendered, primary_durations)
        self.assertAlmostEqual(
            sum(envelope_loads), sum(planned_durations.values()), delta=0.0036
        )
        envelope_average = sum(envelope_loads) / SHARD_COUNT
        self.assertLess(max(envelope_loads) - min(envelope_loads), envelope_average * 0.01)
        latest_average = sum(balanced_loads) / SHARD_COUNT
        self.assertAlmostEqual(latest_average, envelope_average, delta=0.00051)

        with Path("docs/program/evidence/ci-job-timeline-36295180542.tsv").open(
            encoding="utf-8"
        ) as timeline_source:
            timeline = list(csv.DictReader(timeline_source, delimiter="\t"))
        shard_one = next(row for row in timeline if row["job_name"] == "test shard 1/7")
        wall = (
            datetime.fromisoformat(shard_one["completed_at"].replace("Z", "+00:00"))
            - datetime.fromisoformat(shard_one["started_at"].replace("Z", "+00:00"))
        ).total_seconds()
        summary_by_job = dict(
            line.split("\t", 1)
            for line in Path(
                "docs/program/evidence/ci-nextest-summaries-36295180542.tsv"
            ).read_text(encoding="utf-8").splitlines()
        )
        summary = re.search(
            r"Summary \[\s*([0-9.]+)s\]", summary_by_job["test shard 1/7"]
        )
        self.assertIsNotNone(summary)
        non_test_wall = wall - float(summary.group(1))
        calibration = float(summary.group(1)) / by_shard[1][1]
        projected_wall = max(balanced_loads) * calibration + non_test_wall
        average_projection = latest_average * calibration + non_test_wall
        self.assertGreaterEqual(projected_wall, average_projection)
        self.assertLess(projected_wall - average_projection, average_projection * 0.01)
        self.assertTrue(all(active_test in balanced_bins for active_test in active_tests))

    def test_queue_free_run_has_no_measured_test_at_floor_bound(self):
        evidence = Path("docs/program/evidence")
        with (evidence / "ci-first-wave-36295180542.tsv").open(
            encoding="utf-8"
        ) as source:
            first_wave = list(csv.DictReader(source, delimiter="\t"))
        expected_first_wave = {
            *(f"test shard {shard}/7" for shard in range(1, 8)),
            *(f"native-slow (rt_parity_native) {shard}/10" for shard in range(1, 11)),
            "native-slow (px8f auxiliary controls)",
            "optional z3 process adapter",
            "work-item tracker and ignored-row sweep",
        }
        self.assertEqual({row["job_name"] for row in first_wave}, expected_first_wave)
        self.assertEqual(len(first_wave), 20)
        self.assertTrue(all(row["conclusion"] == "success" for row in first_wave))
        self.assertLessEqual(max(float(row["offset_seconds"]) for row in first_wave), 15)

        with (evidence / "ci-job-timeline-36295180542.tsv").open(
            encoding="utf-8"
        ) as source:
            timeline = list(csv.DictReader(source, delimiter="\t"))
        workspace_walls = {}
        for row in timeline:
            match = re.fullmatch(r"test shard (\d+)/7", row["job_name"])
            if not match:
                continue
            started = datetime.fromisoformat(row["started_at"].replace("Z", "+00:00"))
            completed = datetime.fromisoformat(row["completed_at"].replace("Z", "+00:00"))
            workspace_walls[int(match.group(1))] = (completed - started).total_seconds()
        self.assertEqual(workspace_walls[1], 1207)
        runner_up = max(wall for shard, wall in workspace_walls.items() if shard != 1)
        self.assertEqual(runner_up, 1000)

        summaries = (evidence / "ci-nextest-summaries-36295180542.tsv").read_text(
            encoding="utf-8"
        ).splitlines()
        summary_by_job = dict(line.split("\t", 1) for line in summaries)
        shard_one = summary_by_job["test shard 1/7"]
        nextest = re.search(r"Summary \[\s*([0-9.]+)s\]", shard_one)
        self.assertIsNotNone(nextest, shard_one)
        non_test_wall = workspace_walls[1] - float(nextest.group(1))
        floor_bound = runner_up - non_test_wall
        shard_one_times = [
            float(match.group("seconds"))
            for line in (evidence / "ci-workspace-timings-36295180542.tsv")
            .read_text(encoding="utf-8").splitlines()
            if (match := _planner.NEXTTEST_TIMING_ROW.fullmatch(line))
            and int(match.group("shard")) == 1
        ]
        self.assertEqual(max(shard_one_times), 591.502)
        self.assertAlmostEqual(floor_bound, 684.048)
        self.assertLess(max(shard_one_times), floor_bound)

    def test_l2_workspace_input_contains_only_complete_shards(self):
        completed_path = Path(
            "docs/program/evidence/ci-workspace-timings-36279697268-completed-shards.tsv"
        )
        raw_path = Path(
            "docs/program/evidence/ci-workspace-timings-36279697268-all-rows.tsv"
        )
        completed_rows = [line.split("\t") for line in completed_path.read_text().splitlines()]
        raw_rows = [line.split("\t") for line in raw_path.read_text().splitlines()]
        expected = {
            2: (461, 1606.639),
            4: (460, 1135.431),
            5: (461, 1844.008),
            8: (462, 2634.947),
        }
        by_shard = {}
        for shard in expected:
            rows = [row for row in completed_rows if int(row[0]) == shard]
            by_shard[shard] = (len(rows), sum(float(row[1]) for row in rows))
        self.assertEqual(set(by_shard), set(expected))
        for shard, (count, seconds) in expected.items():
            self.assertEqual(by_shard[shard][0], count)
            self.assertAlmostEqual(by_shard[shard][1], seconds)
        self.assertEqual(len(completed_rows), 1844)
        self.assertEqual(
            completed_rows,
            [row for row in raw_rows if int(row[0]) in expected],
        )
        partial_rows = [row for row in raw_rows if int(row[0]) not in expected]
        self.assertEqual(len(partial_rows), 477)
        self.assertEqual(sum(row[4] == "FAIL" for row in partial_rows), 5)

    def test_full_workspace_source_reconciles_with_nextest_summaries(self):
        path = Path("docs/program/evidence/ci-workspace-timings-36285524404.tsv")
        expected = {
            1: (414, 1375.775), 2: (415, 1326.913),
            3: (414, 1101.731), 4: (414, 1486.407),
            5: (415, 1876.155), 6: (416, 1935.796),
            7: (417, 1851.646), 8: (416, 1935.338),
            9: (415, 2119.818), 10: (416, 1650.780),
        }
        by_shard = {}
        identities = []
        for line in path.read_text(encoding="utf-8").splitlines():
            match = _planner.NEXTTEST_TIMING_ROW.fullmatch(line)
            self.assertIsNotNone(match, line)
            shard = int(match.group("shard"))
            identity = match.group("test_id")
            identities.append(identity)
            count, seconds = by_shard.get(shard, (0, 0.0))
            by_shard[shard] = (count + 1, seconds + float(match.group("seconds")))
        self.assertEqual(len(identities), 4152)
        self.assertEqual(len(set(identities)), 4152)
        self.assertEqual(set(by_shard), set(expected))
        for shard, (count, seconds) in expected.items():
            self.assertEqual(by_shard[shard][0], count)
            self.assertAlmostEqual(by_shard[shard][1], seconds)

        summaries = Path(
            "docs/program/evidence/ci-nextest-summaries-36285524404.tsv"
        ).read_text(encoding="utf-8").splitlines()
        summary_counts = {}
        for line in summaries:
            job, summary = line.split("\t", 1)
            match = re.fullmatch(r"test shard (\d+)/10", job)
            if match:
                count_match = re.search(r"(\d+) tests run: (\d+) passed", summary)
                self.assertIsNotNone(count_match, summary)
                self.assertEqual(count_match.group(1), count_match.group(2))
                summary_counts[int(match.group(1))] = int(count_match.group(1))
        self.assertEqual(summary_counts, {shard: count for shard, (count, _) in expected.items()})

    def test_terminal_timing_json_uses_only_pass_for_planner_weights(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            first = timing_artifact(
                [{"test_id": "fixture::binary slow", "seconds": 9.5, "result": "FAIL"}],
                shard=1,
                run_id=73,
            )
            second = timing_artifact(
                [{"test_id": "fixture::binary fast", "seconds": 0.0, "result": "PASS"}],
                shard=2,
                run_id=73,
            )
            first_path = root / "shard-1.json"
            second_path = root / "shard-2.json"
            first_path.write_text(json.dumps(first), encoding="utf-8")
            second_path.write_text(json.dumps(second), encoding="utf-8")
            durations = _planner.read_durations([first_path, second_path])
            self.assertEqual(durations, {"fixture::binary fast": 0.0})

            duplicate = timing_artifact(
                [{"test_id": "fixture::binary slow", "seconds": 2.0}],
                shard=2,
                run_id=73,
            )
            second_path.write_text(json.dumps(duplicate), encoding="utf-8")
            with self.assertRaisesRegex(
                SystemExit, "duplicate terminal identity in run 73 shards 1 and 2"
            ):
                _planner.read_durations([first_path, second_path])

            first["unit"] = "milliseconds"
            first_path.write_text(json.dumps(first), encoding="utf-8")
            with self.assertRaisesRegex(SystemExit, "unit must be"):
                _planner.read_durations([first_path])

    def test_failed_json_timing_uses_measured_median_fallback(self):
        with tempfile.TemporaryDirectory() as temporary:
            path = Path(temporary) / "timings.json"
            artifact = timing_artifact(
                [
                    {"test_id": "fixture::binary candidate", "seconds": 0.125},
                    {"test_id": "fixture::binary peer", "seconds": 0.5},
                ]
            )
            artifact["records"][0]["result"] = "PASS"
            path.write_text(json.dumps(artifact), encoding="utf-8")
            passing_durations = _planner.read_durations([path])
            artifact["records"][0]["result"] = "FAIL"
            path.write_text(json.dumps(artifact), encoding="utf-8")
            failed_durations = _planner.read_durations([path])

        live = [
            ("fixture::binary candidate", "fixture::binary", "candidate"),
            ("fixture::binary peer", "fixture::binary", "peer"),
        ]
        passing, passing_fallbacks = _planner.resolve_durations(live, passing_durations)
        failed, failed_fallbacks = _planner.resolve_durations(live, failed_durations)
        self.assertEqual(passing["fixture::binary candidate"], 0.125)
        self.assertNotIn("fixture::binary candidate", {row["test_id"] for row in passing_fallbacks})
        self.assertEqual(failed["fixture::binary candidate"], 0.5)
        self.assertEqual(
            failed_fallbacks,
            [{
                "test_id": "fixture::binary candidate",
                "seconds": 0.5,
                "method": "binary-median",
            }],
        )

    def test_workspace_tsv_fail_status_is_rejected(self):
        with tempfile.TemporaryDirectory() as temporary:
            path = Path(temporary) / "timings.tsv"
            path.write_text(
                "1\t1.000\tfixture::ordinary\tsample\tFAIL\n",
                encoding="utf-8",
            )
            with self.assertRaisesRegex(SystemExit, "malformed workspace timing row"):
                _planner.read_durations([path])

    def test_unseen_tests_use_per_binary_and_global_medians(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            suites = {
                name: {
                    "binary-id": "fixture::ordinary",
                    "binary-name": "ordinary",
                    "testcases": {name: {"filter-match": {"status": "matches"}}},
                }
                for name in ("known", "middle", "slow", "unseen")
            }
            suites["other"] = {
                "binary-id": "fixture::other",
                "binary-name": "other",
                "testcases": {"measured": {"filter-match": {"status": "matches"}}},
            }
            suites["global"] = {
                "binary-id": "unmeasured::binary",
                "binary-name": "unmeasured",
                "testcases": {"global": {"filter-match": {"status": "matches"}}},
            }
            (root / "inventory.json").write_text(
                json.dumps({"test-count": 6, "rust-suites": suites})
            )
            (root / "timings.tsv").write_text(
                "1 PASS [ 10.000s] (1/4) fixture::ordinary known\n"
                "1 PASS [ 20.000s] (2/4) fixture::ordinary middle\n"
                "1 PASS [100.000s] (3/4) fixture::ordinary slow\n"
                "2 PASS [ 40.000s] (1/1) fixture::other measured\n"
                "2 PASS [ 20.000s] (1/1) fixture::other retired\n"
            )
            result = subprocess.run(
                [sys.executable, str(SCRIPT), "inventory.json", "timings.tsv"],
                cwd=root,
                text=True,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                check=False,
            )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn(
            "using per-binary median for 1, crate median for 0, and global median for 1 of 2 unmeasured",
            result.stderr,
        )
        self.assertIn("dropping timing rows absent from current inventory", result.stderr)
        plan = json.loads(result.stdout)
        self.assertEqual(sum(shard["seconds"] for shard in plan["bins"]), 220.0)
        self.assertEqual(
            plan["fallbacks"],
            [
                {
                    "test_id": "fixture::ordinary unseen",
                    "seconds": 20.0,
                    "method": "binary-median",
                },
                {
                    "test_id": "unmeasured::binary global",
                    "seconds": 30.0,
                    "method": "global-median",
                },
            ],
        )
        assigned = {
            tuple(identity): shard["bin"]
            for shard in plan["bins"]
            for identity in shard["tests"]
        }
        self.assertEqual(
            assigned,
            {
                ("fixture::ordinary", "slow"): 1,
                ("fixture::other", "measured"): 2,
                ("unmeasured::binary", "global"): 3,
                ("fixture::ordinary", "middle"): 4,
                ("fixture::ordinary", "unseen"): 5,
                ("fixture::ordinary", "known"): 6,
            },
        )

    def unmeasured_live(self):
        return [
            ("alpha::units first", "alpha::units", "first"),
            ("alpha::units second", "alpha::units", "second"),
            ("beta::integration only", "beta::integration", "only"),
        ]

    def test_selection_without_timing_rows_resolves_every_test_to_the_default(self):
        live = self.unmeasured_live()
        resolved, fallbacks, single_run = _planner.resolve_duration_sources(live, {})
        self.assertEqual(resolved, {rendered: 1.0 for rendered, _, _ in live})
        self.assertEqual(
            fallbacks,
            [
                {"test_id": rendered, "seconds": 1.0, "method": "unmeasured-default"}
                for rendered, _, _ in live
            ],
        )
        self.assertEqual(single_run, [])
        assigned = [
            identity
            for *_, tests in _planner._plan_bins(live, resolved)
            for identity in tests
        ]
        self.assertEqual(len(assigned), len(set(assigned)))
        self.assertEqual(set(assigned), {(binary_id, name) for _, binary_id, name in live})

    def test_planner_writes_every_unmeasured_test_into_the_assignment(self):
        live = self.unmeasured_live()
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            suites = {}
            for _, binary_id, name in live:
                suite = suites.setdefault(binary_id, {
                    "binary-id": binary_id,
                    "binary-name": binary_id.rpartition("::")[2],
                    "testcases": {},
                })
                suite["testcases"][name] = {"filter-match": {"status": "matches"}}
            (root / "inventory.json").write_text(
                json.dumps({"test-count": len(live), "rust-suites": suites})
            )
            (root / "evidence.json").write_text(json.dumps(timing_artifact(
                [{"test_id": "retired::units gone", "seconds": 5}]
            )))
            result = subprocess.run(
                [sys.executable, str(SCRIPT), "inventory.json", "evidence.json",
                 "--output-dir", "out"],
                cwd=root, text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                check=False,
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            assignment = json.loads((root / "out" / "assignments.json").read_text())
        assigned = [tuple(identity) for item in assignment["bins"] for identity in item["tests"]]
        self.assertEqual(len(assigned), len(set(assigned)))
        self.assertEqual(set(assigned), {(binary_id, name) for _, binary_id, name in live})
        self.assertEqual(
            [(row["test_id"], row["method"]) for row in assignment["fallbacks"]],
            [(rendered, "unmeasured-default") for rendered, _, _ in live],
        )

    def test_unmeasured_default_fallbacks_are_accepted_by_the_timing_artifact(self):
        live = self.unmeasured_live()
        resolved, fallbacks, _ = _planner.resolve_duration_sources(live, {})
        bins = [tests for *_, tests in _planner._plan_bins(live, resolved)]
        shard = next(index for index, tests in enumerate(bins, 1) if tests)
        plan = {"bins": [{"tests": tests} for tests in bins], "fallbacks": fallbacks}
        suites = {}
        for binary_id, name in bins[shard - 1]:
            suite = suites.setdefault(binary_id, {"binary-id": binary_id, "testcases": {}})
            suite["testcases"][name] = {"filter-match": {"status": "matches"}}
        selected = {"test-count": len(bins[shard - 1]), "rust-suites": suites}
        log = "\n".join(
            f"PASS [ 1.000s] (1/1) {binary_id} {name}" for binary_id, name in bins[shard - 1]
        )
        artifact = _planner.ci_workspace_timings.emit_artifact(log, selected, 123, shard, plan)
        self.assertEqual(artifact["fallbacks"], fallbacks)

    def test_landed_workspace_source_diagnosis_separates_stale_weights_and_fallbacks(self):
        evidence = Path(
            "docs/program/evidence/ci-workspace-run-36341523886"
        )
        timing_paths = [
            evidence / f"shard-{shard}.json"
            for shard in range(1, HISTORICAL_SHARD_COUNT + 1)
        ]
        calibration_path = evidence / "job-steps.tsv"
        actual_by_shard = {}
        binary_shards = {}
        binary_work_by_shard = {}
        fallbacks = []
        run_ids = set()
        for path in timing_paths:
            artifact = _planner.ci_workspace_timings.load_artifact(path)
            run_ids.add(artifact["run_id"])
            fallbacks.append(artifact["fallbacks"])
            actual_by_shard[artifact["shard"]] = {
                row["test_id"]: row["seconds"] for row in artifact["records"]
            }
            per_binary = {}
            for record in artifact["records"]:
                binary_id = record["test_id"].partition(" ")[0]
                binary_shards.setdefault(binary_id, set()).add(artifact["shard"])
                per_binary[binary_id] = per_binary.get(binary_id, 0.0) + record["seconds"]
            binary_work_by_shard[artifact["shard"]] = per_binary
        # Binary aggregates are neither unique to one shard nor serial wall
        # units here; the indivisible tail is an individual test.
        self.assertGreater(sum(len(shards) > 1 for shards in binary_shards.values()), 0)
        self.assertEqual(len(run_ids), 1)
        self.assertTrue(all(rows == fallbacks[0] for rows in fallbacks))
        self.assertEqual(
            sum(len(rows) for rows in fallbacks),
            HISTORICAL_SHARD_COUNT * len(fallbacks[0]),
        )

        live = sorted(
            (identity, identity.partition(" ")[0], identity.partition(" ")[2])
            for rows in actual_by_shard.values()
            for identity in rows
        )
        old_source = _planner.read_durations(
            "docs/program/evidence/ci-workspace-timings-36295180542.tsv"
        )
        old_resolved, old_fallbacks = _planner.resolve_durations(live, old_source)
        old_fallback_map = {
            row["test_id"]: {"seconds": row["seconds"], "method": row["method"]}
            for row in old_fallbacks
        }
        recorded_fallback_map = {
            row["test_id"]: {"seconds": row["seconds"], "method": row["method"]}
            for row in fallbacks[0]
        }
        self.assertEqual(old_fallback_map, recorded_fallback_map)

        measured_source = _planner.read_durations(timing_paths)
        self.assertEqual(set(measured_source), {row[0] for row in live})
        old_projected = {}
        measured_terminal = {}
        fallback_delta = {}
        for shard, identities in actual_by_shard.items():
            selected = set(identities)
            old_projected[shard] = sum(old_resolved[test_id] for test_id in selected)
            measured_terminal[shard] = sum(identities.values())
            fallback_ids = selected & set(old_fallback_map)
            fallback_delta[shard] = sum(
                identities[test_id] - old_fallback_map[test_id]["seconds"]
                for test_id in fallback_ids
            )
        old_projection_spread = max(old_projected.values()) - min(old_projected.values())
        measured_terminal_spread = (
            max(measured_terminal.values()) - min(measured_terminal.values())
        )
        self.assertLess(old_projection_spread, 0.01)
        self.assertGreater(measured_terminal_spread, 1000.0)
        total_error = sum(
            measured_terminal[shard] - old_projected[shard]
            for shard in actual_by_shard
        )
        total_fallback_error = sum(fallback_delta.values())
        self.assertGreater(abs(total_error), abs(total_fallback_error) * 5)

        with calibration_path.open(encoding="utf-8") as source:
            calibration_rows = {
                int(row["shard"]): row
                for row in csv.DictReader(source, delimiter="\t")
            }
        self.assertTrue(
            any(
                max(binary_work_by_shard[shard].values())
                > float(calibration_rows[shard]["test_step_seconds"])
                for shard in range(1, HISTORICAL_SHARD_COUNT + 1)
            )
        )
    @patch.object(_planner, "N", HISTORICAL_SHARD_COUNT)
    def test_exploratory_cross_run_plan_beats_same_input_legacy_lpt(self):
        # This historical comparison is exploratory; only candidate job walls
        # from publisher Full CI can establish AC-2 or AC-2a.
        run_ids = {"A": 36341523886, "B": 36348681380}
        evidence = {
            label: Path("docs/program/evidence/ci-workspace-run-" + str(run_id))
            for label, run_id in run_ids.items()
        }

        def load_inventory(label):
            value = json.loads((evidence[label] / "inventory.json").read_text())
            return sorted(
                (f"{binary_id} {name}", binary_id, name)
                for binary_id, name in _planner.tests(value)
            )

        def load_training(label):
            paths = [
                evidence[label] / f"shard-{shard}.json"
                for shard in range(1, HISTORICAL_SHARD_COUNT + 1)
            ]
            model = _planner.fit_workspace_wall_model(
                paths, evidence[label] / "job-steps.tsv"
            )
            self.assertEqual(model["run_id"], run_ids[label])
            return paths, _planner.read_durations(paths), model

        def load_run_records(label, live):
            records_by_shard = {}
            all_records = {}
            for shard in range(1, HISTORICAL_SHARD_COUNT + 1):
                artifact = _planner.ci_workspace_timings.load_artifact(
                    evidence[label] / f"shard-{shard}.json"
                )
                self.assertEqual(artifact["run_id"], run_ids[label])
                self.assertEqual(artifact["shard"], shard)
                self.assertEqual(artifact["shard_count"], HISTORICAL_SHARD_COUNT)
                identities = {row["test_id"] for row in artifact["records"]}
                self.assertFalse(set(all_records) & identities)
                records_by_shard[shard] = identities
                all_records.update(
                    {row["test_id"]: row["seconds"] for row in artifact["records"]}
                )
            live_ids = {row[0] for row in live}
            self.assertEqual(set(all_records), live_ids)
            self.assertEqual(sum(map(len, records_by_shard.values())), len(live_ids))
            return all_records, records_by_shard

        def assign_from_training(live, training, objective="default"):
            _, training_durations, model = training
            estimated, fallbacks = _planner.resolve_durations(
                live, training_durations
            )
            missing = {row[0] for row in live} - set(training_durations)
            self.assertEqual(
                {row["test_id"] for row in fallbacks}, missing
            )
            self.assertTrue(
                all(
                    row["method"] in {"binary-median", "crate-median", "global-median"}
                    for row in fallbacks
                )
            )
            self.assertTrue(all(row["seconds"] > 0 for row in fallbacks))
            bins = _planner._plan_bins(
                live, estimated, model, objective=objective
            )
            assigned = [
                f"{binary_id} {name}"
                for _, _, _, _, tests in bins
                for binary_id, name in tests
            ]
            live_ids = {row[0] for row in live}
            self.assertEqual(len(assigned), len(live_ids))
            self.assertEqual(set(assigned), live_ids)
            self.assertEqual(len(bins), HISTORICAL_SHARD_COUNT)
            return bins, fallbacks

        def score_test_step_spread(bins, model, actual):
            test_steps = []
            for _, _, _, _, tests in bins:
                selected = [
                    actual[f"{binary_id} {name}"]
                    for binary_id, name in tests
                ]
                self.assertTrue(selected)
                test_steps.append(
                    _planner.project_test_wall_seconds(
                        sum(selected), max(selected), model
                    )
                )
            return max(test_steps) - statistics.median(test_steps), test_steps

        training_a = load_training("A")
        live_b = load_inventory("B")
        # Construct both A-input assignments before scoring against B records.
        baseline_a_to_b, _ = assign_from_training(
            live_b, training_a, objective="legacy-test-wall-lpt"
        )
        candidate_a_to_b, _ = assign_from_training(live_b, training_a)
        records_b, shard_records_b = load_run_records("B", live_b)
        self.assertEqual(
            [
                {f"{binary_id} {name}" for binary_id, name in tests}
                for _, _, _, _, tests in baseline_a_to_b
            ],
            [shard_records_b[shard] for shard in range(1, HISTORICAL_SHARD_COUNT + 1)],
        )
        baseline_spread_a_to_b, _ = score_test_step_spread(
            baseline_a_to_b, training_a[2], records_b
        )
        candidate_spread_a_to_b, _ = score_test_step_spread(
            candidate_a_to_b, training_a[2], records_b
        )

        training_b = load_training("B")
        live_a = load_inventory("A")
        # For the reverse exploratory comparison, use the same B inputs for
        # the legacy and convex plans before scoring both against A records.
        baseline_b_to_a, _ = assign_from_training(
            live_a, training_b, objective="legacy-test-wall-lpt"
        )
        candidate_b_to_a, _ = assign_from_training(live_a, training_b)
        records_a, _ = load_run_records("A", live_a)
        baseline_spread_b_to_a, _ = score_test_step_spread(
            baseline_b_to_a, training_b[2], records_a
        )
        candidate_spread_b_to_a, _ = score_test_step_spread(
            candidate_b_to_a, training_b[2], records_a
        )

        self.assertLess(
            candidate_spread_a_to_b,
            baseline_spread_a_to_b,
            f"A-to-B convex {candidate_spread_a_to_b:.3f}s, legacy LPT "
            f"{baseline_spread_a_to_b:.3f}s",
        )
        self.assertLess(
            candidate_spread_b_to_a,
            baseline_spread_b_to_a,
            f"B-to-A convex {candidate_spread_b_to_a:.3f}s, legacy LPT "
            f"{baseline_spread_b_to_a:.3f}s",
        )

    def test_wall_calibration_cli_partitions_the_live_inventory_once(self):
        evidence = Path("docs/program/evidence/ci-workspace-run-36341523886")
        inventory_path = evidence / "inventory.json"
        inventory = json.loads(inventory_path.read_text())
        expected = {
            f"{binary_id} {name}"
            for binary_id, name in _planner.tests(inventory)
        }
        timing_paths = [
            evidence / f"shard-{shard}.json"
            for shard in range(1, HISTORICAL_SHARD_COUNT + 1)
        ]
        with tempfile.TemporaryDirectory() as temporary:
            output = Path(temporary) / "plan"
            result = subprocess.run(
                [
                    sys.executable,
                    str(SCRIPT),
                    str(inventory_path),
                    *(str(path) for path in timing_paths),
                    "--wall-calibration",
                    str(evidence / "job-steps.tsv"),
                    "--output-dir",
                    str(output),
                ],
                text=True,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                check=False,
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            assignment = json.loads(result.stdout)
            self.assertTrue((output / "assignments.json").is_file())
        assigned = [
            f"{binary_id} {name}"
            for shard in assignment["bins"]
            for binary_id, name in shard["tests"]
        ]
        self.assertEqual(len(assignment["bins"]), SHARD_COUNT)
        self.assertEqual(len(assigned), len(expected))
        self.assertEqual(set(assigned), expected)
        self.assertEqual(assignment["fallbacks"], [])

    def test_cli_objective_selects_sum_lpt_and_refuses_unknown(self):
        evidence = Path("docs/program/evidence/ci-workspace-run-36341523886")
        inventory_path = evidence / "inventory.json"
        paths = sorted(evidence.glob("shard-*.json"))
        calibration = evidence / "job-steps.tsv"
        model = _planner.fit_workspace_wall_model(paths, calibration)
        inventory = json.loads(inventory_path.read_text())
        live = sorted((f"{b} {name}", b, name) for b, name in _planner.tests(inventory))
        weights = _planner.read_durations(paths)  # Single run: mean and max agree.
        command = [sys.executable, str(SCRIPT), str(inventory_path), *map(str, paths),
                   "--wall-calibration", str(calibration)]

        def assignment(*options):
            result = subprocess.run([*command, *options], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            return [item["tests"] for item in json.loads(result.stdout)["bins"]]

        def expected(objective):
            bins = _planner._plan_bins(live, weights, model, objective)
            return [[list(pair) for pair in item[4]] for item in bins]

        summed = expected("sum-lpt")
        convex = expected("convex-test-wall")
        self.assertNotEqual(summed, convex)
        self.assertEqual(assignment("--objective", "sum-lpt"), summed)
        self.assertEqual(assignment(), convex)
        refused = subprocess.run([*command, "--objective", "unknown"],
                                 capture_output=True, text=True)
        self.assertNotEqual(refused.returncode, 0)
        self.assertEqual(refused.stderr.strip(), "unknown workspace shard objective: unknown")

    def test_cli_uses_mean_of_two_runs_for_the_planned_weight(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            inventory = root / "inventory.json"
            inventory.write_text(json.dumps({"test-count": 1, "rust-suites": {"lib": {
                "binary-id": "fixture", "binary-name": "fixture",
                "testcases": {"test": {"filter-match": {
                    "status": "matches",
                }}},
            }}}))
            paths = []
            for run_id, seconds in ((71, 2), (72, 10)):
                path = root / f"run-{run_id}.json"
                path.write_text(json.dumps(timing_artifact(
                    [{"test_id": "fixture test", "seconds": seconds}], run_id=run_id,
                )))
                paths.append(path)
            result = subprocess.run([sys.executable, str(SCRIPT), str(inventory),
                                     *map(str, paths)], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        assigned = [item for item in json.loads(result.stdout)["bins"] if item["tests"]]
        self.assertEqual([(item["tests"], item["seconds"]) for item in assigned],
                         [([["fixture", "test"]], 6.0)])

    def test_non_map_testcases_has_exact_error(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            value = {"test-count": 1, "rust-suites": {"bad": {"binary-id": "fixture::bad", "binary-name": "ordinary", "testcases": []}}}
            (root / "inventory.json").write_text(json.dumps(value))
            (root / "evidence.json").write_text(json.dumps(timing_artifact([{"test_id": "fixture::ordinary sample", "seconds": 1}])))
            result = subprocess.run([sys.executable, str(SCRIPT), "inventory.json", "evidence.json"], cwd=root, text=True, stderr=subprocess.PIPE, check=False)
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(result.stderr.strip(), "nextest rust suite has no testcase map")

    def test_unmeasured_binary_uses_median_of_its_crate_binary_medians(self):
        live = [
            (f"crate::{binary} {name}", f"crate::{binary}", name)
            for binary, name in [("units", "a"), ("units", "b"), ("units", "c"),
                                 ("integration", "a"), ("new", "a"), ("units", "unseen")]
        ] + [("other a", "other", "a"), ("empty::new a", "empty::new", "a")]
        measured = {"crate::units a": 1, "crate::units b": 2, "crate::units c": 3,
                    "crate::integration a": 100, "other a": 10}
        _, fallbacks = _planner.resolve_durations(live, measured)
        self.assertEqual({row["test_id"]: (row["method"], row["seconds"]) for row in fallbacks}, {
            "crate::new a": ("crate-median", 51),
            "crate::units unseen": ("binary-median", 2),
            "empty::new a": ("global-median", 3),
        })

    def test_live_plan_has_every_workspace_shard_requested_by_runner(self):
        emitter = _planner.ci_workspace_timings
        row = ("fixture test", "fixture", "test")
        plan = {"bins": [{"tests": tests} for *_, tests in
                         _planner._plan_bins([row], {row[0]: 1})], "fallbacks": []}
        selected = {"test-count": 1, "rust-suites": {"lib": {
            "binary-id": "fixture", "testcases": {
                "test": {"filter-match": {"status": "matches"}},
            },
        }}}
        artifact = emitter.emit_artifact(
            "PASS [ 1.000s] (1/1) fixture test", selected, 123, 1, plan,
        )
        self.assertEqual(artifact["shard_count"], 13)

    def test_small_eligible_populations_keep_all_planned_bins(self):
        for size in range(1, SHARD_COUNT + 2):
            with tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary)
                rows = [("fixture::ordinary", "ordinary", f"test_{i}", "matches") for i in range(size)]
                suites = {str(i): {"binary-id": binary_id, "binary-name": binary_name, "testcases": {testcase: {"filter-match": {"status": status}}}} for i, (binary_id, binary_name, testcase, status) in enumerate(rows)}
                suites["empty"] = {"binary-id": "fixture::empty", "binary-name": "ordinary", "testcases": {}}
                (root / "inventory.json").write_text(json.dumps({"test-count": size, "rust-suites": suites}))
                (root / "evidence.json").write_text(json.dumps(timing_artifact([{"test_id": f"fixture::ordinary test_{i}", "seconds": 1} for i in range(size)])))
                result = subprocess.run([sys.executable, str(SCRIPT), "inventory.json", "evidence.json", "--output-dir", "out"], cwd=root, text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=False)
                assignment = json.loads((root / "out" / "assignments.json").read_text())
            self.assertEqual(result.returncode, 0, result.stderr)
            bins = assignment["bins"]
            self.assertEqual(len(bins), SHARD_COUNT)
            self.assertEqual(sum(len(item["tests"]) for item in bins), size)
            self.assertCountEqual(
                [tuple(identity) for item in bins for identity in item["tests"]],
                [("fixture::ordinary", f"test_{i}") for i in range(size)],
            )
            self.assertEqual(sum(not item["tests"] for item in bins), max(0, SHARD_COUNT - size))

    def test_validate_plan_accepts_exact_and_rejects_dispositions(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            base = {"test-count": 1, "rust-suites": {"s": {"binary-id": "fixture::bin", "binary-name": "ordinary", "testcases": {"t": {"filter-match": {"status": "matches"}}}}}}
            (root / "selected.json").write_text(json.dumps(base))
            (root / "assignment.json").write_text(
                json.dumps({"bins": [{"tests": [["fixture::bin", "t"]]}], "x": 1})
            )
            command = [sys.executable, str(SCRIPT), "validate-plan", "assignment.json", "1", "selected.json"]
            self.assertEqual(subprocess.run(command, cwd=root, check=False).returncode, 0)
            base["rust-suites"]["s"]["testcases"]["t"]["filter-match"]["status"] = "mismatch"
            (root / "selected.json").write_text(json.dumps(base))
            self.assertNotEqual(subprocess.run(command, cwd=root, check=False).returncode, 0)
            (root / "assignment.json").write_text(json.dumps({"bins": [{"tests": []}]}))
            base["extra"] = {"preserve": [1, {"nested": True}]}
            base["rust-suites"]["s"]["suite-metadata"] = {"keep": "me"}
            base["rust-suites"]["s"]["testcases"]["t"]["metadata"] = {"keep": "me"}
            base["rust-suites"]["s"]["testcases"]["t"]["filter-match"]["status"] = "matches"
            base["rust-suites"]["second"] = {"binary-id": "fixture::second", "binary-name": "ordinary", "testcases": {"u": {"filter-match": {"status": "mismatch"}, "metadata": {"also": "kept"}}}}
            base["rust-suites"]["empty"] = {"binary-id": "fixture::empty", "binary-name": "ordinary", "testcases": {}}
            base["test-count"] = 2
            expected = json.loads(json.dumps(base))
            for suite in expected["rust-suites"].values():
                for metadata in suite["testcases"].values():
                    metadata["filter-match"]["status"] = "mismatch"
            (root / "source.json").write_text(json.dumps(base))
            self.assertEqual(subprocess.run([sys.executable, str(SCRIPT), "project-empty", "source.json", "selected.json"], cwd=root, check=False).returncode, 0)
            projected = json.loads((root / "selected.json").read_text())
            self.assertEqual(projected, expected)
            self.assertEqual(subprocess.run(command, cwd=root, check=False).returncode, 0)
            base["rust-suites"]["s"]["testcases"]["t"]["filter-match"]["status"] = "matches"
            (root / "selected.json").write_text(json.dumps(base))
            self.assertNotEqual(subprocess.run(command, cwd=root, check=False).returncode, 0)
            (root / "assignment.json").write_text(json.dumps({"bins": [{"tests": [["fixture::bin", "wrong"]]}]}))
            self.assertNotEqual(subprocess.run(command, cwd=root, check=False).returncode, 0)


if __name__ == "__main__":
    unittest.main()
