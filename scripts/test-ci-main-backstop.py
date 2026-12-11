#!/usr/bin/env python3
"""Exercise the push evidence reader and classifier with local Git and API fixtures."""
import importlib
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from contextlib import chdir, redirect_stderr, redirect_stdout
from unittest.mock import patch
import zipfile

backstop = importlib.import_module("ci-main-backstop")
ROOT = Path(__file__).resolve().parent.parent
REPO = "swe-toolkit/ken"
PR, RUN, ATTEMPT, ARTIFACT = 5944, 48715204987, 2, 316425


def full_jobs(head):
    # Expected names from the full CI layout; do not take the production set
    # as the fixture's input. API job identities carry the PR's head SHA.
    names = [f"test shard {n}/13 (mixed)" for n in range(1, 14)]
    names.extend(f"native-slow (rt_parity_native) {n}/5" for n in range(1, 6))
    names.extend(f"optional z3 process adapter {n}/2" for n in (1, 2))
    names.extend(("classify changed paths", "verify-realized-shard-union", "build + test",
                  "native-slow (px8f auxiliary controls)", "work-item tracker and ignored-row sweep",
                  "conformance suite", "clean-room provenance check", "path-guard"))
    return [dict(name=name, run_id=RUN, run_attempt=ATTEMPT, head_sha=head,
                 status="completed", conclusion="success") for name in names]


class BackstopTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        self.real_run = subprocess.run
        self.git("init", "-q")
        self.git("config", "user.name", "Backstop Fixture")
        self.git("config", "user.email", "fixture@example.invalid")
        self.commit_file("seed", "base")
        self.base = self.git("rev-parse", "HEAD")
        self.git("switch", "-qc", "candidate")
        self.commit_file("edited", "PR edit")
        self.head = self.git("rev-parse", "HEAD")
        self.git("switch", "-qc", "baseline", self.base)
        self.commit_file("seed", "concurrent base edit")
        self.git("merge", "-q", "--no-ff", "--no-edit", self.head)
        self.merge = self.git("rev-parse", "HEAD")
        self.tested_tree = self.git("rev-parse", "HEAD^{tree}")
        self.assertNotEqual(self.git("rev-parse", f"{self.head}^{{tree}}"), self.tested_tree)
        tested_base = self.git("rev-parse", "HEAD^1")
        self.git("reset", "-q", "--hard", tested_base)
        self.git("merge", "-q", "--squash", self.head)
        self.git("commit", "-qm", "publisher squash")
        self.landed = self.git("rev-parse", "HEAD")
        self.assertNotEqual(self.landed, self.merge)
        self.assertEqual(self.git("rev-parse", "HEAD^{tree}"), self.tested_tree)
        self.configure(tested_base)

    def configure(self, tested_base):
        self.pull_path = f"commits/{self.landed}/pulls?per_page=100"
        self.run_path = f"actions/workflows/ci.yml/runs?event=pull_request&head_sha={self.head}&per_page=100"
        self.jobs_path = f"actions/runs/{RUN}/attempts/{ATTEMPT}/jobs?per_page=100"
        self.artifacts_path = f"actions/runs/{RUN}/artifacts?name=ci-tested-tree&per_page=100"
        self.latest_path = f"actions/runs/{RUN}"
        self.merge_path = f"commits/{self.merge}"
        self.zip_path = f"actions/artifacts/{ARTIFACT}/zip"
        run = dict(id=RUN, run_attempt=ATTEMPT, event="pull_request", head_sha=self.head,
                   repository={"full_name": REPO}, pull_requests=[{"number": PR}],
                   status="completed", conclusion="success")
        self.rows = {
            self.pull_path: [[dict(number=PR, merge_commit_sha=self.landed, state="closed",
                                   merged_at="2026-12-11T06:00:00Z",
                                   base={"ref": "main", "repo": {"full_name": REPO}}, head={"sha": self.head})]],
            self.run_path: [{"workflow_runs": [run]}],
            self.jobs_path: [{"jobs": full_jobs(self.head)}],
            self.artifacts_path: [{"artifacts": [dict(id=ARTIFACT, name="ci-tested-tree", expired=False)]}],
            self.latest_path: dict(run),
            self.merge_path: {"sha": self.merge, "commit": {"tree": {"sha": self.tested_tree}},
                              "parents": [{"sha": tested_base}, {"sha": self.head}]},
        }
        self.record = dict(schema=2, event="pull_request", run_id=RUN, pr_number=PR, mode="full",
                           head_sha=self.head, merge_head_sha=self.head, sha=self.merge,
                           base_sha=tested_base, tree=self.tested_tree)
        self.denied = None
        self.requests = []

    def git(self, *args):
        env = dict(os.environ, GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull)
        return self.real_run(["git", "-c", "core.hooksPath=/dev/null", *args], cwd=self.root,
                             env=env, check=True, capture_output=True, text=True).stdout.strip()

    def commit_file(self, path, text):
        (self.root / path).write_text(text)
        self.git("add", path)
        self.git("commit", "-qm", text)

    def transport(self, argv, **kwargs):
        if argv[0] != "gh":
            return self.real_run(argv, **kwargs)
        self.assertEqual(argv[1:4], ["api", "--method", "GET"])
        self.assertTrue(argv[-1].startswith(f"repos/{REPO}/"))
        path = argv[-1].removeprefix(f"repos/{REPO}/")
        self.requests.append(path)
        if path == self.denied:
            raise subprocess.CalledProcessError(1, argv, stderr=b"gh: Resource not accessible (HTTP 403)\n")
        if path == self.zip_path:
            archive = io.BytesIO()
            with zipfile.ZipFile(archive, "w") as zipped:
                zipped.writestr("record.json", json.dumps(self.record))
            payload = archive.getvalue()
        else:
            expected = [] if path in (self.latest_path, self.merge_path) else ["--paginate", "--slurp"]
            self.assertEqual(argv[4:-1], expected)
            payload = json.dumps(self.rows[path]).encode()
        return subprocess.CompletedProcess(argv, 0, stdout=payload, stderr=b"")

    def decide(self, *, skip, reason, error=False):
        gate_output = self.root / "gate-output"
        gate_output.write_text("")
        env = dict(GITHUB_SHA=self.landed, GITHUB_EVENT_NAME="push", GITHUB_REF="refs/heads/main",
                   GITHUB_OUTPUT=str(gate_output), GITHUB_REPOSITORY=REPO)
        stdout, stderr = io.StringIO(), io.StringIO()
        with chdir(self.root), patch.dict(os.environ, env), patch.object(subprocess, "run", self.transport), \
                redirect_stdout(stdout), redirect_stderr(stderr):
            rc = backstop.main()
        self.assertEqual(rc, 1 if error else 0, stdout.getvalue() + stderr.getvalue())
        self.assertIn(reason, (stderr if error else stdout).getvalue())
        gate_settings = dict(line.split("=", 1) for line in gate_output.read_text().splitlines())
        self.assertEqual(gate_settings, {} if error else {"skip": json.dumps(skip)})

        paths, metadata = self.root / "paths.json", self.root / "metadata.json"
        paths.write_text("[]")
        metadata.write_text("null")  # simulate the classifier's normal offline fallback
        output = self.root / "selection-output"
        output.write_text("")
        env.update(GITHUB_OUTPUT=str(output), CI_MAIN_BACKSTOP_SKIP=gate_settings.get("skip", ""))
        proc = self.real_run([sys.executable, "scripts/ci_group_selection.py", paths, metadata],
                             cwd=ROOT, env=dict(os.environ, **env), check=True, capture_output=True, text=True)
        selection = json.loads(proc.stdout)
        seats = selection["matrix"]["include"]
        self.assertEqual(selection["mode"], "backstop-covered" if skip else "full")
        self.assertEqual([seat["lane"] for seat in seats], [] if skip else ["language"] * 6 + ["catalog"] * 7)
        self.assertEqual((selection["parity"], selection["z3"], bool(selection["write"])), (not skip,) * 3)
        emitted = dict(line.split("=", 1) for line in output.read_text().splitlines())
        for name in ("shards", "parity", "z3", "write", "verify", "catalog_unit"):
            self.assertEqual(emitted[name], json.dumps(not skip), name)

    def test_exact_tree_full_pr_starts_zero_first_wave_jobs(self):
        self.decide(skip=True, reason="tested the landed tree")

    def test_stale_base_disjoint_landing_runs_full_set(self):
        # The PR ran on the ORIGINAL base; independent base edit differs.
        self.record.update(base_sha=self.base, tree=self.git("rev-parse", f"{self.head}^{{tree}}"))
        self.decide(skip=False, reason="PR tested tree differs from landed tree")

    def test_scoped_below_full_pr_runs_full_set(self):
        self.record["mode"] = "scoped"
        self.rows[self.jobs_path][0]["jobs"] = self.rows[self.jobs_path][0]["jobs"][13:]
        self.decide(skip=False, reason="lacks the full job set")

    def test_scoped_pr_with_full_size_matrix_still_runs_full_set(self):
        self.record["mode"] = "scoped"
        self.decide(skip=False, reason="associated PR tested a scoped selection")

    def test_direct_push_without_pr_runs_full_set(self):
        self.rows[self.pull_path] = [[]]
        self.decide(skip=False, reason="no associated merged PR")
        self.assertEqual(self.requests, [self.pull_path])

    def test_live_scopes_denied_run_full_set_and_report_evidence_failure(self):
        for denied in (self.pull_path, self.run_path, self.jobs_path, self.artifacts_path, self.zip_path,
                       self.merge_path, self.latest_path):
            with self.subTest(denied=denied):
                self.denied = denied
                self.decide(skip=False, reason="HTTP 403", error=True)

    def test_missing_cancelled_skipped_red_and_wrong_attempt_job_run_full(self):
        jobs = self.rows[self.jobs_path][0]["jobs"]
        one = jobs.pop(0)
        self.decide(skip=False, reason="lacks the full job set")
        for fields in ({"conclusion": "cancelled"}, {"conclusion": "skipped"}, {"conclusion": "failure"},
                       {"run_attempt": ATTEMPT - 1}):
            with self.subTest(fields=fields):
                jobs.insert(0, dict(one, **fields))
                try:
                    self.decide(skip=False, reason="did not pass every full-set job")
                finally:
                    jobs.pop(0)

    def test_wrong_run_record_is_an_evidence_failure(self):
        self.record["run_id"] = RUN - 1
        self.decide(skip=False, reason="does not identify the associated PR run", error=True)

    def test_artifact_disagreeing_with_merge_object_is_an_evidence_failure(self):
        self.rows[self.merge_path]["commit"]["tree"]["sha"] = self.git("rev-parse", f"{self.head}^{{tree}}")
        self.decide(skip=False, reason="record disagrees with the PR merge commit", error=True)

    def test_rerun_started_during_collection_runs_full(self):
        self.rows[self.latest_path]["run_attempt"] += 1
        self.decide(skip=False, reason="run changed during evidence collection")


if __name__ == "__main__":
    unittest.main(verbosity=2)
