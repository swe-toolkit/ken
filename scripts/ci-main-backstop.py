#!/usr/bin/env python3
"""Decide whether a main push already has full CI evidence for its tree."""
import io
import json
import os
import re
import subprocess
import sys
import zipfile
from collections import Counter
from pathlib import Path

# Job names are the Actions API identities, not local test names. The union
# gate checks the realized lane/shard populations and the aggregate checks
# the jobs outside the first wave too.
FULL_JOBS = (
    {f"test shard {i}/13 (mixed)" for i in range(1, 14)}
    | {f"native-slow (rt_parity_native) {i}/5" for i in range(1, 6)}
    | {f"optional z3 process adapter {i}/2" for i in range(1, 3)}
    | {"classify changed paths", "verify-realized-shard-union", "build + test",
       "native-slow (px8f auxiliary controls)", "work-item tracker and ignored-row sweep",
       "conformance suite", "clean-room provenance check", "path-guard"}
)


class EvidenceError(Exception):
    pass


def require(condition, reason):
    if not condition:
        raise EvidenceError(reason)


def is_sha(value):
    return isinstance(value, str) and re.fullmatch(r"[0-9a-f]{40}", value) is not None


def positive_int(value):
    return type(value) is int and value > 0


class GitHub:
    """Read-only client for the workflow job's scoped token (never a publisher token)."""
    def __init__(self, repo):
        require(re.fullmatch(r"[\w.-]+/[\w.-]+", repo), "invalid repository identity")
        self.repo = repo

    def get(self, path, *flags):
        try:
            return subprocess.run(["gh", "api", "--method", "GET", *flags, f"repos/{self.repo}/{path}"],
                                  check=True, capture_output=True, timeout=60).stdout
        except subprocess.CalledProcessError as error:
            detail = error.stderr.decode(errors="replace").strip().splitlines()
            raise EvidenceError(f"GET {path} failed: {detail[-1] if detail else error.returncode}") from error

    def object(self, path):
        return json.loads(self.get(path))

    def rows(self, path, key=None):
        pages = json.loads(self.get(path, "--paginate", "--slurp"))
        require(isinstance(pages, list) and pages, f"GET {path} returned no page")
        result = []
        for page in pages:
            rows = page if key is None else page[key]
            require(isinstance(rows, list) and all(isinstance(row, dict) for row in rows),
                    f"GET {path} did not return {key or 'PR'} rows")
            result.extend(rows)
        return result

    def record(self, artifact_id):
        require(positive_int(artifact_id), "invalid tested-tree artifact ID")
        with zipfile.ZipFile(io.BytesIO(self.get(f"actions/artifacts/{artifact_id}/zip"))) as archive:
            require(archive.namelist() == ["record.json"], "unexpected tested-tree artifact members")
            require(archive.getinfo("record.json").file_size <= 65536, "oversized tested-tree record")
            return json.loads(archive.read("record.json"))


def coverage(api, landed_sha, landed_tree):
    """Return (skip, reason). Unknown or unreadable evidence never yields skip."""
    require(is_sha(landed_sha) and is_sha(landed_tree), "invalid landed commit or tree")
    prs = api.rows(f"commits/{landed_sha}/pulls?per_page=100")
    matches = [pr for pr in prs if pr["merge_commit_sha"] == landed_sha
               and pr["state"] == "closed" and pr["merged_at"]
               and pr["base"]["ref"] == "main" and pr["base"]["repo"]["full_name"] == api.repo]
    if not matches:
        return False, "no associated merged PR"
    require(len(matches) == 1, "ambiguous merged PR association")
    pr = matches[0]
    number, head = pr["number"], pr["head"]["sha"]
    require(positive_int(number) and is_sha(head), "invalid associated PR identity")
    runs = api.rows(f"actions/workflows/ci.yml/runs?event=pull_request&head_sha={head}&per_page=100",
                    "workflow_runs")
    runs = [run for run in runs if run["event"] == "pull_request" and run["head_sha"] == head
            and run["repository"]["full_name"] == api.repo
            and any(link["number"] == number for link in run["pull_requests"])]
    if not runs:
        return False, "no associated PR CI run"
    require(all(positive_int(run["id"]) for run in runs), "invalid CI run ID")
    run = max(runs, key=lambda row: row["id"])
    if (run["status"], run["conclusion"]) != ("completed", "success"):
        return False, "associated PR CI run did not succeed"
    run_id, attempt = run["id"], run["run_attempt"]
    require(positive_int(attempt), "invalid CI run attempt")
    # An Actions rerun uses the original run's SHA/ref. Require every job in
    # the current attempt, not a blend of successful older attempts.
    jobs = api.rows(f"actions/runs/{run_id}/attempts/{attempt}/jobs?per_page=100", "jobs")
    full = [job for job in jobs if job["name"] in FULL_JOBS]
    if Counter(job["name"] for job in full) != Counter(FULL_JOBS):
        return False, "associated PR attempt lacks the full job set"
    if not all(job["run_id"] == run_id and job["run_attempt"] == attempt and job["head_sha"] == head
               and (job["status"], job["conclusion"]) == ("completed", "success") for job in full):
        return False, "associated PR attempt did not pass every full-set job"
    artifacts = api.rows(f"actions/runs/{run_id}/artifacts?name=ci-tested-tree&per_page=100", "artifacts")
    records = [artifact for artifact in artifacts if artifact["name"] == "ci-tested-tree"
               and artifact["expired"] is False]
    require(len(records) == 1, "missing, expired or ambiguous tested-tree artifact")
    record = api.record(records[0]["id"])
    require(record["schema"] == 2 and record["event"] == "pull_request" and record["run_id"] == run_id
            and record["pr_number"] == number and record["head_sha"] == record["merge_head_sha"] == head
            and all(is_sha(record[key]) for key in ("sha", "base_sha", "tree")),
            "tested-tree record does not identify the associated PR run")
    if record["mode"] != "full":
        return False, "associated PR tested a scoped selection"
    if record["tree"] != landed_tree:
        return False, "PR tested tree differs from landed tree"
    # Like the publisher, corroborate the record against the merge object.
    # This also prevents accepting the PR head in place of the tested merge.
    tested = api.object(f"commits/{record['sha']}")
    require(tested["sha"] == record["sha"] and tested["commit"]["tree"]["sha"] == landed_tree
            and [parent["sha"] for parent in tested["parents"]] == [record["base_sha"], head],
            "tested-tree record disagrees with the PR merge commit")
    current = api.object(f"actions/runs/{run_id}")
    if (current["id"], current["run_attempt"], current["status"], current["conclusion"]) != (
            run_id, attempt, "completed", "success"):
        return False, "associated PR CI run changed during evidence collection"
    return True, f"full PR run {run_id} attempt {attempt} tested the landed tree"


def main():
    try:
        require(os.environ["GITHUB_EVENT_NAME"] == "push" and os.environ["GITHUB_REF"] == "refs/heads/main",
                "backstop evidence is only for main pushes")
        sha = os.environ["GITHUB_SHA"]
        require(subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip() == sha,
                "checkout does not match the push commit")
        tree = subprocess.check_output(["git", "rev-parse", "HEAD^{tree}"], text=True).strip()
        skip, reason = coverage(GitHub(os.environ["GITHUB_REPOSITORY"]), sha, tree)
        print(f"CI_MAIN_BACKSTOP {'skip' if skip else 'full'}: {reason}")
        with Path(os.environ["GITHUB_OUTPUT"]).open("a", encoding="utf-8") as output:
            print(f"skip={json.dumps(skip)}", file=output)
    except (EvidenceError, OSError, subprocess.SubprocessError, ValueError, KeyError, TypeError,
            zipfile.BadZipFile) as error:
        print(f"CI_MAIN_BACKSTOP evidence unavailable; run full and fail the final gate: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
