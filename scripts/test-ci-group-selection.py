#!/usr/bin/env python3
"""Changed-path, budget, and lane isolation controls for the real workspace map."""
import importlib
import json
import math
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import ci_group_selection as groups
import ci_read_sets as reads

ROOT = Path(__file__).resolve().parent.parent
FORMATTER = ("ken-elaborator", "r_layer_tests::kenfmt_b4_splicing::"
             "formatter_corpus_is_prose_ast_idempotence_and_width_preserving_part_{}_of_3")
CRC = "catalog/packages/Protocol/Encoding/Crc32.ken.md"
SIGNAL_COPY = "ken-cli::signal_group_late_copy"
BUFFER = "catalog/packages/Capability/System/Buffer"
NESTED = "ken-cli::rt_native_nested_outcome_order"
NON_LAYER_ROUTE = "catalog/packages/Protocol/Http1/Route.ken"


class SelectionTests(unittest.TestCase):
    def select(self, *paths):
        return groups.classify(ROOT, list(paths), METADATA, verify_sources=False)

    def assert_full(self, result, reason):
        self.assertIsNone(result["targets"])
        self.assertEqual(result["pools"], list(groups.POOLS))
        self.assertEqual(len(result["matrix"]["include"]), 13)
        self.assertTrue(result["parity"] and result["z3"])
        self.assertIn(reason, result["reason"])

    def assert_formatter(self, result, expected):
        for index in range(1, 4):
            identity = FORMATTER[0], FORMATTER[1].format(index)
            self.assertEqual(any(groups.accepts(result, identity, "ken_elaborator", seat)
                                 for seat in result["matrix"]["include"]), expected)

    def test_empty_and_unknown_paths_fail_closed(self):
        self.assert_full(self.select(), "empty or malformed")
        self.assert_full(self.select("unmapped/surprise"), "unmapped input")
        self.assert_full(self.select("docs/../Cargo.lock"), "empty or malformed")

    def test_metadata_and_inventory_errors_fail_closed(self):
        self.assert_full(groups.classify(ROOT, ["library/README.md"], {}), "KeyError")
        with patch.object(groups, "read_inventory", side_effect=OSError("unreadable inventory")):
            self.assert_full(self.select("library/README.md"), "unreadable inventory")

    def test_member_manifest_and_ci_inputs_are_global(self):
        for path in ("crates/ken-verify/Cargo.toml", "rust-toolchain.local.toml", "scripts/ken-cargo"):
            self.assert_full(self.select(path), "global input")

    def test_runtime_and_checker_reach_all_pools(self):
        for path in ("crates/ken-runtime/src/lib.rs", "crates/ken-kernel/src/lib.rs"):
            r = self.select(path)
            self.assertEqual(set(r["pools"]), set(groups.POOLS))
            self.assertIn("ken-elaborator::cat_protocol_encoding_crc32", r["targets"])
            self.assertTrue(r["parity"] and r["z3"])
            self.assertEqual(len(r["matrix"]["include"]), 13)

    def test_cli_change_reaches_own_closure_and_workspace_consumers(self):
        r = self.select("crates/ken-cli/src/main.rs")
        self.assertEqual(set(r["pools"]), {"cli", "core", "catalog"})
        self.assertIn("ken-cli::cat_ken_fmt", r["targets"])
        self.assertNotIn("ken-elaborator::cat_protocol_encoding_crc32", r["targets"])
        self.assertTrue(r["parity"])
        self.assertEqual(set(r["write"]), groups.WRITE)
        targets = groups.metadata_targets(METADATA)[0]
        roster = groups.workspace_consumers(ROOT, targets)
        for path in ("crates/ken-cli/src/main.rs", "crates/ken-cli/tests/fixtures/main.rs"):
            selected = self.select(path)["targets"]
            self.assertTrue(roster <= selected.keys())
        self.assertFalse(roster & self.select("crates/ken-cli/tests/cat_ken_fmt.rs")["targets"].keys())

    def test_doc_and_library_inputs_take_different_paths(self):
        self.assertEqual(self.select("docs/guide.md")["mode"], "doc-only")
        result = self.select("library/manifest.toml")
        self.assertIn("ken-cli::library_documentation_gates", result["targets"])
        self.assertFalse(result["parity"] or result["write"])

    def test_unconditional_binary_runs_even_without_changed_inputs_for_it(self):
        for paths in (("docs/guide.md",), (CRC,), ("library/manifest.toml",)):
            with self.subTest(paths=paths):
                result = self.select(*paths)
                self.assertEqual(result["targets"].get(SIGNAL_COPY), "all")
                seats = result["matrix"]["include"]
                for seat in seats:
                    self.assertEqual(groups.accepts(result, (SIGNAL_COPY, "row"),
                                                   "signal_group_late_copy", seat), seat["lane"] == "language")
                self.assertTrue(any(seat["lane"] == "language" for seat in seats))

    def test_stale_untraced_binary_inventory_fails_closed(self):
        with patch.object(groups, 'read_exclusions', return_value={'ken-cli::retired'}):
            self.assert_full(self.select("docs/guide.md"), "stale untraced binary ID: ken-cli::retired")

    def test_read_set_only_cli_and_core_share_a_language_job_without_parity(self):
        result = self.select("conformance/fs/fixtures/three-lines.txt")
        self.assertEqual(set(result["pools"]), {"cli", "core"})
        self.assertIn("ken-interp::fs_driver_build_acceptance", result["targets"])
        self.assertIn("ken-cli::fs_read_file_lines_flip_e2e", result["targets"])
        self.assertFalse(result["parity"] or result["write"])
        self.assertTrue(result["z3"])
        self.assertEqual([(s["lane"], s["pool"]) for s in result["matrix"]["include"]],
                         [("language", "mixed")])

    def test_cross_lane_selection_never_shares_a_checkout(self):
        result = self.select("conformance/fs/fixtures/three-lines.txt", CRC)
        seats = result["matrix"]["include"]
        self.assertEqual({s["lane"] for s in seats}, {"language", "catalog"})
        for seat in seats:
            self.assertEqual(groups.accepts(result,
                ("ken-cli::fs_read_file_lines_flip_e2e", "fixture"), "fs_read_file_lines_flip_e2e", seat),
                seat["lane"] == "language")
            self.assertEqual(groups.accepts(result,
                ("ken-elaborator::cat_protocol_encoding_crc32", "fixture"), "cat_protocol_encoding_crc32", seat),
                seat["lane"] == "catalog")

    def test_retained_catalog_guide_selects_language_formatter(self):
        result = self.select("catalog/guide/surface-reference.ken.md")
        self.assert_formatter(result, True)
        self.assertIn("ken-elaborator::cat_kenfmt_c_capstone", result["targets"])

    def test_non_layer_package_selects_catalog_only(self):
        result = self.select(CRC)
        self.assertEqual(result["mode"], "catalog-only")
        self.assertFalse(result["parity"] or result["z3"])
        self.assert_formatter(result, False)
        self.assertEqual({coverage for binary, coverage in result["targets"].items()
                          if binary != SIGNAL_COPY}, {"catalog"})
        self.assertIn("ken-elaborator::cat_protocol_encoding_crc32", result["targets"])

    def test_layer_package_selects_language_formatter(self):
        result = self.select("catalog/packages/Capability/Process/Exit.ken.md")
        self.assert_formatter(result, True)
        self.assertIsNone(result["targets"])

    def test_layer_module_alternate_source_selects_its_projected_reader(self):
        path = BUFFER + ".ken"
        result = self.select(path)
        self.assertEqual(result["mode"], "full")
        self.assert_full(result, f"global input: {path}")
        for seat in result["matrix"]["include"]:
            self.assertEqual(groups.accepts(result, (NESTED, "archived::buffer_n"),
                                           "rt_native_nested_outcome_order", seat),
                             seat["lane"] == "language")

    def test_layer_module_directory_conflict_is_global(self):
        path = BUFFER + "/x.ken.md"
        result = self.select(path)
        self.assertEqual(result["mode"], "full")
        self.assert_full(result, f"global input: {path}")

    def test_non_layer_alternate_source_stays_catalog_only(self):
        result = self.select(NON_LAYER_ROUTE)
        self.assertEqual(result["mode"], "catalog-only")
        self.assertNotIn(NESTED, result["targets"])
        self.assertTrue(groups.projection.excluded(NON_LAYER_ROUTE, groups.projection.language_layer(ROOT)))

    def test_projected_spec_input_does_not_select_language_formatter(self):
        result = self.select("spec/SPEC-PROGRESS.md")
        self.assert_formatter(result, False)
        self.assertEqual(result["targets"]["ken-elaborator"], "catalog")

    def test_catalog_test_edit_in_language_home(self):
        result = self.select("crates/ken-cli/tests/cat_ken_fmt.rs")
        self.assertEqual(result["targets"], {"ken-cli::cat_ken_fmt": "catalog", SIGNAL_COPY: "all"})

    def test_scoped_budget_preserves_lane_floor_and_falls_back_above_limit(self):
        weights = {"language": [100] * 70, "catalog": [100] * 22}
        extras = {"language": 0.0, "catalog": 0.0}
        groups_used, fallback, wall = groups.allocate(weights, 5, extras)
        self.assertFalse(fallback)
        self.assertEqual({lane: count for lane, _, count in groups_used},
                         {"language": 3, "catalog": 2})
        groups_used, fallback, wall = groups.allocate(weights, 7, extras)
        self.assertTrue(fallback)
        self.assertGreater(wall, 2030)
        self.assertEqual(sum(count for _, _, count in groups_used), 13)

    def test_full_uses_the_fallback_allocator_on_the_same_duration_basis(self):
        targets = groups.metadata_targets(METADATA)[0]
        # Same historical identities on both paths; the separate feature-only
        # partition and newly discovered live tests are not terminal observations.
        population = groups.timing_population(ROOT)
        common = (targets.keys() & population.keys()) - groups.DEDICATED - {"ken-elaborator"}
        observed = {binary: targets[binary] for binary in common}
        weights, _ = groups.measured_weights(observed, dict.fromkeys(observed, "all"), population)
        extras = groups.lane_extras(groups.read_extra_loads(ROOT))
        fallback, used, _ = groups.allocate(weights, 7, extras)
        self.assertTrue(used)
        full = groups.full(ROOT, "same observed population", observed)
        self.assertEqual(full["matrix"], groups.matrix(fallback, catalog_unit=True))
        self.assertEqual(len(full["matrix"]["include"]) + 7, 20)
        self.assertEqual({s["pool"] for s in full["matrix"]["include"]}, {"mixed"})

        planner = importlib.import_module("ci-duration-shard")
        planned = {"language": [], "catalog": []}
        for binary in common:
            for name, _ in population[binary]:
                lane = groups.test_lane(targets[binary][1], (binary, name))
                planned[lane].append((f"{binary} {name}", binary, name))
        with tempfile.TemporaryDirectory() as scratch:
            for lane, live in planned.items():
                seat = next(s for s in full["matrix"]["include"] if s["lane"] == lane)
                suites = {}
                for _, binary, name in live:
                    suite = suites.setdefault(binary, {"binary-id": binary,
                        "binary-name": targets[binary][1], "testcases": {}})
                    suite["testcases"][name] = {"filter-match": {"status": "matches"}}
                listing = Path(scratch) / "filtered.json"
                listing.write_text(json.dumps({"rust-suites": suites, "test-count": len(live)}))
                env = {**os.environ, "CI_GROUP_SELECTION": json.dumps(full),
                       "CI_TIMING_SHARD": str(seat["shard"])}
                command = [sys.executable, planner.__file__, str(listing), "--lane", lane]
                result = subprocess.run(command, cwd=ROOT, env=env, capture_output=True, text=True)
                self.assertEqual(result.returncode, 0, result.stderr[:500])
                assigned = json.loads(result.stdout)
                self.assertFalse(assigned["fallbacks"])
                self.assertEqual({tuple(row) for b in assigned["bins"] for row in b["tests"]},
                                 {(binary, name) for _, binary, name in live})
                self.assertAlmostEqual(math.fsum(b["seconds"] for b in assigned["bins"]),
                                       math.fsum(weights[lane]), delta=0.007)
                missing = subprocess.run(command, cwd=scratch, env=env, capture_output=True, text=True)
                self.assertNotEqual(missing.returncode, 0)
                self.assertIn("invalid workspace duration basis", missing.stderr)

    def test_no_other_split_of_the_jobs_has_a_smaller_largest_load(self):
        for language, catalog in ((17360, 32200), (50, 50), (1, 900), (900, 1), (3000, 100)):
            with self.subTest(language=language, catalog=catalog):
                chosen = {lane: count for lane, _, count
                          in groups.balanced_groups({"language": language, "catalog": catalog})}
                self.assertEqual(sum(chosen.values()), groups.WORKSPACE_SHARDS)
                largest = lambda n: max(language / n, catalog / (groups.WORKSPACE_SHARDS - n))
                self.assertEqual(largest(chosen["language"]),
                                 min(map(largest, range(1, groups.WORKSPACE_SHARDS))))

    def test_the_catalog_unit_rows_stand_in_one_job_that_gets_fewer_tests(self):
        planner = importlib.import_module("ci-duration-shard")
        matrix = groups.matrix((("language", "mixed", 2), ("catalog", "mixed", 3)), catalog_unit=True)
        seats = matrix["include"]
        with_rows = [seat for seat in seats if seat["catalog_part"]]
        self.assertEqual([(seat["lane"], seat["catalog_part"], seat["catalog_parts"])
                          for seat in with_rows], [("catalog", 1, 1)])
        live = [(f"crate::cat_file row_{i}", "crate::cat_file", f"row_{i}") for i in range(90)]
        durations = {row[0]: 10.0 for row in live}
        loads = {"catalog_unit": 150.0, "doctests": 0.0, "audit": {}}
        bins = planner._plan_bins(live, durations, None, "sum-lpt", "catalog",
                                  selection={"matrix": matrix}, seat=seats[-1], extra=loads)
        tests = {seat["shard"]: bins[seat["shard"] - 1][2] for seat in seats if seat["lane"] == "catalog"}
        self.assertEqual(sum(tests.values()), 900)
        lighter = tests.pop(with_rows[0]["shard"])
        self.assertEqual(set(tests.values()), {350.0})
        self.assertEqual(lighter + loads["catalog_unit"], 350)
        self.assertEqual({row for b in bins for row in b[4]}, {row[1:] for row in live})

    def test_invalid_shared_basis_does_not_fall_back(self):
        basis = importlib.import_module("ci_workspace_duration_basis")
        with tempfile.TemporaryDirectory() as scratch:
            root = Path(scratch)
            with self.assertRaisesRegex(SystemExit, "invalid workspace duration basis"):
                groups.classify(root, [], METADATA)
            path = root / basis.PATH
            path.parent.mkdir(parents=True)
            first, body = (ROOT / basis.PATH).read_bytes().split(b"\n", 1)
            header = json.loads(first)
            row = body.splitlines(keepends=True)[0]
            shard, identity, _ = json.loads(row)
            wrong_step = {**header["extra_steps"], "doctests": {"1": -1}}
            faults = [
                ("population", {**header, "passed": [0, *header["passed"][1:]]}, body),
                ("provenance", {**header, "exclusion": "none"}, body),
                ("provenance", {**header, "extra_steps": {}}, body),
                ("number of lanes", {**header, "lanes": header["lanes"][:-1]}, body),
                *(("the step .* ran in jobs", {**header, "extra_steps":
                   {**header["extra_steps"], name: {}}}, body) for name in basis.EXTRA_STEPS),
                ("invalid duration", {**header, "extra_steps": wrong_step}, body),
                ("duplicate", header, body + row),
                ("invalid duration", header,
                 body.replace(row, json.dumps([shard, identity, -1]).encode() + b"\n")),
            ]
            for message, changed, rows in faults:
                with self.subTest(message=message):
                    data = json.dumps(changed).encode() + b"\n" + rows
                    path.write_bytes(data)
                    with self.assertRaisesRegex(SystemExit, "does not match its pin"):
                        basis.validate(path)
                    # Each fault is refused for itself too, not only by the pin.
                    with self.assertRaisesRegex(SystemExit, message):
                        basis.validate(path, basis.sha256(data))

    def run_artifacts(self, source, conclusion="success"):
        """A run of two test jobs, one of each lane, as `refresh` finds it."""
        steps = lambda *rows: [
            {"name": name, "conclusion": "success", "started_at": "2026-01-01T00:00:00Z",
             "completed_at": f"2026-01-01T00:0{minutes}:00Z"} for name, minutes in rows]
        audit = "Audit executed test reads and build inputs"
        jobs = [
            {"name": "test shard 1/2 (mixed)", "steps": steps(("Doctests", 1), (audit, 3))},
            {"name": "test shard 2/2 (mixed)", "steps": steps(
                ("Test catalog unit rows with crate-private access", 5), (audit, 2))},
            {"name": "path-guard", "steps": []},
        ]
        (source / "jobs.json").write_text(json.dumps(jobs))
        (source / "run.json").write_text(json.dumps(
            {"id": 7, "conclusion": conclusion, "head_sha": "d" * 40}))
        for shard, binary in ((1, "file"), (2, "cat_file")):
            folder = source / f"realized-shard-{shard}"
            folder.mkdir()
            (folder / "workspace-timings.json").write_text(json.dumps({
                "run_id": 7, "shard": shard, "shard_count": 2, "unit": "seconds",
                "records": [{"test_id": f"crate::{binary} row", "seconds": shard, "result": "PASS"}],
                "fallbacks": []}))
            (folder / "unfiltered-inventory.json").write_text(json.dumps({"test-count": 1, "rust-suites": {
                "suite": {"binary-id": f"crate::{binary}", "binary-name": binary,
                          "testcases": {"row": {"filter-match": {"status": "matches"}}}}}}))

    def test_one_command_replaces_the_basis(self):
        basis = importlib.import_module("ci_workspace_duration_basis")
        with tempfile.TemporaryDirectory() as scratch:
            source, root = Path(scratch) / "run", Path(scratch) / "root"
            source.mkdir()
            self.run_artifacts(source)
            script = root / "scripts/ci_workspace_duration_basis.py"
            script.parent.mkdir(parents=True)
            script.write_text(Path(basis.__file__).read_text())
            old = root / basis.PATH
            old.parent.mkdir(parents=True)
            old.write_bytes(b"old")
            basis.refresh(root, "7", source)
            self.assertFalse(old.parent.exists())
            read = ("import json, pathlib, ci_workspace_duration_basis as b; r = pathlib.Path.cwd(); "
                    "print(json.dumps([b.RUN, b.read_workspace_durations(r), b.read_extra_loads(r)]))")
            result = subprocess.run([sys.executable, "-c", read], cwd=root, capture_output=True, text=True,
                                    env={**os.environ, "PYTHONPATH": f"{root}/scripts:{ROOT}/scripts"})
            self.assertEqual(result.returncode, 0, result.stderr)
            run, durations, loads = json.loads(result.stdout)
            self.assertEqual((run, durations), ("7", {
                "crate::file row": {"run:7": 1}, "crate::cat_file row": {"run:7": 2}}))
            self.assertEqual(loads, {"catalog_unit": 4 * 300, "doctests": 4 * 60,
                                     "audit": {"language": 4 * 180, "catalog": 4 * 120}})

    def test_a_basis_comes_only_from_a_green_run_of_every_test(self):
        basis = importlib.import_module("ci_workspace_duration_basis")

        def missing_job(source):
            (source / "realized-shard-1/workspace-timings.json").unlink()

        def test_that_did_not_run(source):
            path = source / "realized-shard-1/unfiltered-inventory.json"
            listing = json.loads(path.read_text())
            listing["test-count"] = 2
            listing["rust-suites"]["suite"]["testcases"]["other"] = {"filter-match": {"status": "matches"}}
            path.write_text(json.dumps(listing))

        def without(title, shard):
            # GitHub lists a step that did not run as skipped; a renamed one is not there.
            def change(source):
                path = source / "jobs.json"
                jobs = json.loads(path.read_text())
                step = next(step for step in jobs[shard - 1]["steps"] if step["name"] == title)
                step["conclusion"] = "skipped"
                path.write_text(json.dumps(jobs))
            return change

        for message, conclusion, change in (
                *((f"the step '{title}' ran in jobs", "success", without(title, shard))
                  for title, shard in (("Doctests", 1), (basis.EXTRA_STEPS["audit"], 1),
                                       (basis.EXTRA_STEPS["audit"], 2),
                                       (basis.EXTRA_STEPS["catalog_unit"], 2))),
                ("did not end green", "failure", lambda source: None),
                ("not those of every test job", "success", missing_job),
                ("1 workspace tests differ", "success", test_that_did_not_run)):
            with self.subTest(message=message), tempfile.TemporaryDirectory() as scratch:
                source = Path(scratch)
                self.run_artifacts(source, conclusion)
                change(source)
                with self.assertRaisesRegex(ValueError, message):
                    basis.derive(source, source / "out/basis.jsonl")
                self.assertFalse((source / "out").exists())

    def test_workspace_read_set_inventory_covers_observed_read_mechanisms(self):
        targets, closures, packages, crate_dirs, _ = groups.metadata_targets(METADATA)
        individual = {directory: closures[pkg] for pkg, directory in packages.items()}
        inventory = reads.read_inventory(ROOT)
        reads.validate_inventory(inventory, targets, closures, packages)
        self.assertEqual(list(reads.missing_reads(ROOT, crate_dirs, inventory, individual)), [])

    def membership_fixture(self, path, change):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)

            def git(*args):
                return subprocess.check_output(['git', '-C', d, '-c', 'user.name=CI',
                                                '-c', 'user.email=ci@example.invalid',
                                                '-c', 'core.hooksPath=/dev/null', *args], text=True)

            git('init', '-q')
            baseline = root / 'crates/old/src/lib.rs'
            baseline.parent.mkdir(parents=True)
            baseline.write_text('baseline\n')
            git('add', '.')
            git('commit', '-qm', 'base')
            base = git('rev-parse', 'HEAD').strip()
            entry = root / path
            entry.parent.mkdir(parents=True, exist_ok=True)
            if change == 'symlink':
                entry.unlink()
                entry.symlink_to('other.rs')
            else:
                entry.write_text('changed\n')
            git('add', '.')
            git('commit', '-qm', 'head')
            paths = git('diff', '--name-only', '--no-renames', base, 'HEAD').splitlines()
            self.assertEqual(paths, [path])
            resolved = groups.membership_changes
            membership = resolved(root, base, paths)
            with patch.object(groups, 'membership_changes', side_effect=lambda _, b, ps: resolved(root, b, ps)):
                selected = groups.classify(ROOT, paths, METADATA, base=base, verify_sources=False)
            return membership, selected

    def test_first_docs_directory_triggers_root_readers_before_doc_skip(self):
        membership, selected = self.membership_fixture('docs/x.md', 'add')
        self.assertEqual(membership, {'.', 'docs'})
        targets = groups.metadata_targets(METADATA)[0]
        consumers = groups.workspace_consumers(ROOT, targets)
        self.assertEqual(selected['mode'], 'scoped')
        self.assertTrue(consumers <= selected['targets'].keys())

    def test_deep_package_addition_changes_crates_membership(self):
        membership, selected = self.membership_fixture('crates/zz-new/src/lib.rs', 'add')
        self.assertEqual(membership, {'crates', 'crates/zz-new', 'crates/zz-new/src'})
        self.assert_full(selected, 'unmapped input: crates/zz-new/src/lib.rs')

    def test_content_modify_leaves_membership_unchanged(self):
        membership, _ = self.membership_fixture('crates/old/src/lib.rs', 'modify')
        self.assertEqual(membership, set())

    def test_replacing_file_with_symlink_changes_membership(self):
        membership, _ = self.membership_fixture('crates/old/src/lib.rs', 'symlink')
        self.assertEqual(membership, {'crates/old/src'})

    def test_cli_entry_input_selects_integration_executor_but_not_unlinked_crate(self):
        path = 'examples/entry-owned.ken'
        args = groups.metadata_targets(METADATA)
        targets, closures, packages, dirs, manifests = args
        inventory = {'crates/ken-cli/src/main.rs': {(path, 'ken-cli::bin/ken')}}
        result = groups.path_targets([path], targets, closures, packages, manifests, inventory,
                                     groups.projection.language_layer(ROOT), dirs, set())
        self.assertEqual(result['ken-cli::lang_strict_isolated_routes_inc2_run'], 'all')
        self.assertNotIn('ken-elaborator::lifted_host_checked_transport', result)
        inventory = {'crates/ken-cli/tests/console_exec.rs': {(path, 'ken-cli::bin/ken')}}
        result = groups.path_targets([path], targets, closures, packages, manifests, inventory,
                                     groups.projection.language_layer(ROOT), dirs, set())
        self.assertNotIn('ken-cli::lang_strict_isolated_routes_inc2_run', result)

    def test_cross_crate_input_selects_reader_and_owning_crate(self):
        result = self.select("crates/ken-verify/src/scenario/tests/directory_stream.ken")
        self.assertIn("ken-elaborator", result["targets"])
        self.assertIn("ken-verify", result["targets"])
        self.assertNotIn("ken-elaborator::cat_protocol_encoding_crc32", result["targets"])
        inc3a = self.select("crates/ken-cli/tests/rt_plain_match_layout.ken")
        self.assertIn("ken-elaborator::lang_strict_isolated_routes_inc3a", inc3a["targets"])

    def test_redundant_closure_prefix_and_global_manifest_row_rejected(self):
        targets, closures, packages, _, _ = groups.metadata_targets(METADATA)
        source = "crates/ken-elaborator/src/lib.rs"
        with self.assertRaisesRegex(ValueError, "inside ken-elaborator package closure"):
            reads.validate_inventory({source: {("crates/ken-runtime/src/lib.rs", "ken-elaborator")}},
                                     targets, closures, packages)
        with tempfile.TemporaryDirectory() as scratch:
            root = Path(scratch)
            inventory = root / reads.INVENTORY
            inventory.parent.mkdir()
            inventory.write_text(f"{source}\tcrates/ken-runtime/Cargo.toml\tken-elaborator\n")
            with self.assertRaisesRegex(ValueError, "invalid read-set row"):
                reads.read_inventory(root)
        self.assert_full(self.select("crates/ken-runtime/Cargo.toml"), "global input")

    def test_read_set_fragments_join_the_shared_inventory(self):
        x = ("crates/a/tests/x.rs", "spec/x.md", "a::x")
        y = ("crates/a/tests/y.rs", "spec/y.md", "a::y")
        row = "\t".join
        with tempfile.TemporaryDirectory() as scratch:
            root = Path(scratch)
            shared = root / reads.INVENTORY
            shared.parent.mkdir()
            shared.write_text(f"# header\n{row(x)}\n")
            self.assertEqual(reads.read_inventory(root), {x[0]: {x[1:]}})
            fragments = root / reads.FRAGMENTS
            fragments.mkdir()
            (fragments / "y.tsv").write_text(f"{row(y)}\n")
            self.assertEqual(reads.read_inventory(root), {x[0]: {x[1:]}, y[0]: {y[1:]}})
            (fragments / "z.tsv").write_text(f"{row(x)}\n")
            with self.assertRaisesRegex(ValueError, "duplicate read-set row"):
                reads.read_inventory(root)
            (fragments / "z.tsv").write_text(f"{x[0]}\tcrates/a/Cargo.toml\ta::x\n")
            with self.assertRaisesRegex(ValueError, "invalid read-set row"):
                reads.read_inventory(root)
            (fragments / "z.tsv").unlink()
            (fragments / "w.txt").write_text(f"{row(x)}\n")
            with self.assertRaisesRegex(ValueError, "not a regular .tsv file: .*w.txt"):
                reads.read_inventory(root)
            (fragments / "w.txt").unlink()
            (fragments / "sub.tsv").mkdir()
            with self.assertRaisesRegex(ValueError, "not a regular .tsv file: .*sub.tsv"):
                reads.read_inventory(root)
            (fragments / "sub.tsv").rmdir()
            (fragments / "link.tsv").symlink_to(fragments / "y.tsv")
            with self.assertRaisesRegex(ValueError, "not a regular .tsv file: .*link.tsv"):
                reads.read_inventory(root)

    def test_unregistered_sources_hit_include_join_and_walk_detectors(self):
        with tempfile.TemporaryDirectory() as scratch:
            root = Path(scratch)
            crate = "crates/probe"
            population = {
                f"{crate}/src/lib.rs": ('const X: &str = include_str ! ( "../../../spec/new.md" );',
                                        "spec/new.md"),
                f"{crate}/tests/join.rs": ('fn t() { repo_root().join(\n"library").join("new.md"); }',
                                           "library/new.md"),
                f"{crate}/tests/walk.rs": ('fn t() { for name in ["examples"] { '
                                           'std::fs::read_dir(root.join(name)).unwrap(); } }', "examples"),
            }
            for source, (text, _) in population.items():
                file = root / source
                file.parent.mkdir(parents=True, exist_ok=True)
                file.write_text(text, encoding="utf-8")
            self.assertEqual(set(reads.missing_reads(root, [crate], {})),
                             {(source, path) for source, (_, path) in population.items()})


if __name__ == "__main__":
    METADATA = json.loads(Path(sys.argv.pop(1)).read_text(encoding="utf-8"))
    unittest.main(verbosity=2)
