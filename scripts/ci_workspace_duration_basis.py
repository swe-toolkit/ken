"""Read or derive the pinned shared workspace weighting population (not calibration)."""
import hashlib
import json
import math
from pathlib import Path
import re
import subprocess
import sys

from ci_workspace_timings import validate_artifact

RUN = "50114545035"
HEAD = "6b9a4f8dd0552fb0fff979d58449baf37447e968"
SHARD_COUNTS = (1097, 1098, 1098, 1098, 1098, 1099, 214, 225, 217, 225, 217, 226, 224)
PATH = Path(f"docs/program/evidence/ci-workspace-run-{RUN}/duration-basis.jsonl")
DERIVER = "scripts/ci_workspace_duration_basis.py"
# To reproduce the snapshot, run the deriver at this commit.
DERIVER_COMMIT = "33cd0e7f2efb370a3bac0944e42b7cb9cd34a96c"
DERIVER_SHA256 = "e1e7fecd36518e0340e92ea851d27dec8892e9725fa026093ac21f9bc2f489b9"
RULE = "passed terminal records only; exclude all fallback estimates"
RECORDS_SHA256 = "b459d64f9151c676a73d619531a506267dca67f36390098ad24deb50601ad473"
RAW_SHA256 = (
    "752d73a91a453f508cd4df745134a402e3cdbbb9c973240313c7f37c9d33bfb0",
    "4f07264448a8ff1023d0f1cd48f79061276d22401df1ed108739835efbaa470d",
    "e5873463f364950421fa170ea028a587bfb13f8d97156a9fc7ac1c8245a37ba8",
    "5e47d949a238b60ba3c0b491609f399f39439a2cf2c839726efec585ff897b64",
    "0412ae9743c8f97074ab1189a746591f898bb87ba15cb3d454b9534ad65fbff0",
    "f1bcf92cfc267639890e9b1fa65f21df5beb861c7c378f935f9b5cadcdbda041",
    "6c4eaff0fd08611f61ae63cf96b3f1305439971c32a398032de7e3429de841b2",
    "bfdeb512dd6fc2fe6ae4c0e7ecb55f1c19544890a9c6d7c099ae4ea45b53816c",
    "f994928ea57483d566736b9021a1c039ce016baee3ee3abcae5a686ab4f433fe",
    "71ea08f742f2cb78e6e0cb7c5f06477e5d4af030b5e7e0c1d65b99e7ec129706",
    "02d14cde8f537fd478c586403bf14eb5222c667e1951e43501f48b7d39c88193",
    "54a52c4ceadc67a93a3949247d72261b4c1ba0e725d806e0ef95bcf851aad159",
    "f2a0a1f605427e3ae34588f42d3ba5817d1b3096a401bfb2cc35698f7e9260f1",
)


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def validate(path):
    try:
        header_line, body = path.read_bytes().split(b"\n", 1)
        h = json.loads(header_line)
        if (h["run_id"], h["head"], h["shard_count"], h["terminal_count"], h["exclusion"],
            h["deriver"]["path"], h["deriver"]["sha256"]) != (
                RUN, HEAD, len(SHARD_COUNTS), sum(SHARD_COUNTS), RULE, DERIVER,
                DERIVER_SHA256):
            raise ValueError("incorrect source or derivation provenance")
        if h["deriver"]["commit"] != DERIVER_COMMIT:
            raise ValueError("invalid derivation commit")
        if tuple(h["raw_sha256"]) != RAW_SHA256:
            raise ValueError("incorrect raw artifact SHA-256 list in shard order")
        if sha256(body) != h["records_sha256"] or h["records_sha256"] != RECORDS_SHA256:
            raise ValueError("duration rows do not match header digest")
        seen = {}
        counts = [0] * len(SHARD_COUNTS)
        for line in body.splitlines():
            shard, identity, seconds = json.loads(line)
            if type(shard) is not int or not 1 <= shard <= len(counts):
                raise ValueError("invalid shard number")
            if not isinstance(identity, str) or not re.fullmatch(r"\S+ \S(?:.*\S)?", identity):
                raise ValueError("invalid canonical terminal identity")
            if identity in seen:
                raise ValueError(f"duplicate terminal identity: {identity}")
            if type(seconds) not in (int, float) or not math.isfinite(seconds) or seconds < 0:
                raise ValueError(f"invalid duration: {identity}")
            seen[identity] = (seconds, shard)
            counts[shard - 1] += 1
        if tuple(counts) != SHARD_COUNTS:
            raise ValueError("wrong per-shard passed population")
        return seen
    except (OSError, KeyError, TypeError, ValueError, OverflowError) as exc:
        raise SystemExit(f"{path}: invalid workspace duration basis: {exc}") from exc


def read_workspace_durations(root, source_shards=None):
    samples = {}
    source = f"run:{RUN}"
    for identity, (seconds, shard) in validate(root / PATH).items():
        samples[identity] = {source: seconds}
        if source_shards is not None:
            source_shards[(identity, source)] = shard
    return samples


def derive(source_dir, output, commit):
    git = ["git", "-C", str(Path(__file__).resolve().parent.parent), "show"]
    if subprocess.check_output(git + [f"{commit}:{DERIVER}"]) != Path(__file__).read_bytes():
        raise ValueError("deriver differs from named commit")
    paths = {p.parent.name: p for p in source_dir.glob("realized-shard-*/workspace-timings.json")}
    if set(paths) != {f"realized-shard-{i}" for i in range(1, len(SHARD_COUNTS) + 1)}:
        raise ValueError("raw timing shard set must be exactly 1 through 13")
    raw_hashes, rows, identities = [], [], set()
    for shard, count in enumerate(SHARD_COUNTS, 1):
        raw = paths[f"realized-shard-{shard}"].read_bytes()
        raw_hashes.append(sha256(raw))
        observed = validate_artifact(json.loads(raw), expected_run_id=int(RUN), expected_shard=shard,
                                     expected_shard_count=len(SHARD_COUNTS))
        if len(observed["records"]) != count:
            raise ValueError(f"wrong terminal population on shard {shard}")
        for record in observed["records"]:
            identity = record["test_id"]
            if identity in identities:
                raise ValueError(f"duplicate terminal identity: {identity}")
            identities.add(identity)
            if record["result"] == "PASS":
                rows.append((shard, identity, record["seconds"]))
    if tuple(raw_hashes) != RAW_SHA256:
        raise ValueError("raw artifacts differ from the pinned mirror")
    body = "".join(json.dumps(row, separators=(",", ":")) + "\n" for row in sorted(rows)).encode()
    header = {"run_id": RUN, "head": HEAD, "shard_count": len(SHARD_COUNTS),
              "terminal_count": len(identities), "exclusion": RULE, "raw_sha256": raw_hashes,
              "deriver": {"path": DERIVER, "commit": commit, "sha256": sha256(Path(__file__).read_bytes())},
              "records_sha256": sha256(body)}
    output.write_bytes(json.dumps(header, sort_keys=True).encode() + b"\n" + body)
    validate(output)


if __name__ == "__main__":
    source_dir, output, commit = sys.argv[1:]
    derive(Path(source_dir), Path(output), commit)
