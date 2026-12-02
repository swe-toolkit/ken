#!/usr/bin/env bash
set -euo pipefail
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
repo=$(pwd)
cd "$root"
export GITHUB_RUN_ID=123
cat > inventory.json <<'EOF'
{"test-count":1,"rust-suites":{"empty":{"binary-id":"fixture::empty","binary-name":"ordinary","testcases":{}},"live":{"binary-id":"fixture::live","binary-name":"ordinary","testcases":{"t":{"filter-match":{"status":"matches"}}}}}}
EOF
python3 - "$repo" <<'PY2'
import importlib.util
import json
import pathlib
import sys
repo = pathlib.Path(sys.argv[1])
sys.path.insert(0, str(repo / "scripts"))
spec = importlib.util.spec_from_file_location("shard_check", repo / "scripts/check-ci-shard-union.py")
checker = importlib.util.module_from_spec(spec)
spec.loader.exec_module(checker)
raw=json.load(open("inventory.json"))
raw["test-count"] = 2 + len(checker.REQUIRED_RT_PARITY_ARMS)
raw["rust-suites"]["native"] = {"binary-id":"fixture::native","binary-name":"rt_parity_native","testcases":{"n":{"filter-match":{"status":"matches"}}}}
for arm in checker.REQUIRED_RT_PARITY_ARMS:
    raw["rust-suites"]["native"]["testcases"][arm] = {"filter-match":{"status":"matches"}}
open("unfiltered-inventory.json", "w").write(json.dumps(raw))
open("raw.json", "w").write(json.dumps(raw))
open("inventory.json", "w").write(json.dumps(raw))
PY2
python3 "$repo/scripts/ci-duration-shard.py" project-filtered raw.json inventory.json
cat > evidence.json <<'EOF'
{"run_id":123,"shard":1,"shard_count":7,"unit":"seconds","records":[{"test_id":"fixture::live t","seconds":1,"result":"PASS"}],"fallbacks":[]}
EOF
python3 "$repo/scripts/ci-duration-shard.py" inventory.json evidence.json --output-dir filters >/dev/null
python3 - <<'PY'
import json
plan=json.load(open('filters/assignments.json'))
assert len(plan['bins']) == 13
empty=next(i+1 for i,b in enumerate(plan['bins']) if not b['tests'])
open('empty-index','w').write(str(empty))
PY
empty=$(<empty-index)
printf '{"population_delta":{"added":["fixture::live t"]}}\n' > planning-evidence.json
python3 "$repo/scripts/ci-duration-shard.py" project-empty inventory.json "selected-$empty.json"
python3 "$repo/scripts/ci-duration-shard.py" validate-plan filters/assignments.json "$empty" "selected-$empty.json"
for n in $(seq 1 13); do
  planned=$(python3 -c "import json; print(len(json.load(open('filters/assignments.json'))['bins'][$n - 1]['tests']))")
  python3 "$repo/scripts/ci-duration-shard.py" project-selected inventory.json filters/assignments.json "$n" "selected-$n.json"
  python3 "$repo/scripts/ci-duration-shard.py" validate-plan filters/assignments.json "$n" "selected-$n.json"
  if [ "$n" -eq 1 ]; then
    "$repo/scripts/stage-ci-shard-artifact.sh" "$n" unfiltered-inventory.json inventory.json "selected-$n.json" planning-evidence.json
    cmp planning-evidence.json "realized-shard-$n/planning-evidence.json"
  else
    "$repo/scripts/stage-ci-shard-artifact.sh" "$n" unfiltered-inventory.json inventory.json "selected-$n.json"
  fi
  python3 - "$n" <<'PY3'
import json
import sys
from pathlib import Path
shard = int(sys.argv[1])
listing = json.loads(Path(f"selected-{shard}.json").read_text())
identities = sorted(
    f"{suite['binary-id']} {name}"
    for suite in listing["rust-suites"].values()
    for name, testcase in suite["testcases"].items()
    if testcase["filter-match"]["status"] == "matches"
)
lines = [
    f"PASS [ 1.000s] ({index}/{len(identities)}) {identity}"
    for index, identity in enumerate(identities, 1)
]
Path(f"nextest-{shard}.log").write_text("\n".join(lines) + ("\n" if lines else ""))
PY3
  python3 "$repo/scripts/ci-workspace-timings.py" emit \
    "nextest-$n.log" "selected-$n.json" "filters/assignments.json" \
    "$GITHUB_RUN_ID" "$n" "realized-shard-$n/workspace-timings.json"
done
mkdir realized-shards
mv realized-shard-* realized-shards/
python3 "$repo/scripts/check-ci-shard-union.py"
restore_timing_artifact() {
  local shard=$1
  cp "$root/realized-shards/realized-shard-$shard/workspace-timings.json" \
    "realized-shard-$shard/workspace-timings.json"
}
assert_expected_command() {
  grep -Fqx "nextest run --workspace --locked --status-level none --final-status-level pass --color never -E $1" "$2"
}
mkdir bin
cat > bin/cargo <<'EOF'
#!/usr/bin/env bash
echo "$*" >> "$LOG"
EOF
chmod +x bin/cargo
: > dispatch.log
for n in $(seq 1 13); do
  expected_planned=$(python3 -c "import json; print(len(json.load(open('filters/assignments.json'))['bins'][$n - 1]['tests']))")
  filter_file="filters/bin-$n.filters"
  expected_expression=$(python3 -c 'import json,sys; print(json.load(open("filters/assignments.json"))["bins"][int(sys.argv[1])-1]["filter"])' "$n")
  dispatched_planned=$expected_planned
  LOG="$root/dispatch.log" PATH="$root/bin:$PATH" "$repo/scripts/run-ci-shard.sh" "$dispatched_planned" "$filter_file"
  if [ "$expected_planned" -eq 0 ]; then
    ! grep -Fqx "nextest run --workspace --locked --status-level none --final-status-level pass --color never -E $expected_expression" dispatch.log
  else
    assert_expected_command "$expected_expression" dispatch.log
  fi
done
# Immutable expected plan metadata catches a zeroed dispatch of a nonempty bin.
expected_expression=$(python3 -c 'import json; print(json.load(open("filters/assignments.json"))["bins"][0]["filter"])')
: > mutation.log
LOG="$root/mutation.log" PATH="$root/bin:$PATH" "$repo/scripts/run-ci-shard.sh" 0 filters/bin-1.filters
if assert_expected_command "$expected_expression" mutation.log; then
  exit 1
fi
# Artifact mutations retain the other nine valid siblings.
mkdir mutation-shards
cp -a realized-shards mutation-shards/
(
  cd mutation-shards
  cp ../unfiltered-inventory.json raw-source.json
  "$repo/scripts/stage-ci-shard-artifact.sh" 1 raw-source.json ../inventory.json ../selected-1.json
  rm -rf realized-shards/realized-shard-1
  mv realized-shard-1 realized-shards/
  set +e
  python3 "$repo/scripts/check-ci-shard-union.py" 2>err
  status=$?
  set -e
  test "$status" -eq 2
  grep -Fx 'realized-shard check failed: realized-shards/realized-shard-1: required artifact member is missing' err
  "$repo/scripts/stage-ci-shard-artifact.sh" 1 ../unfiltered-inventory.json ../inventory.json ../selected-1.json
  restore_timing_artifact 1
  rm -rf realized-shards/realized-shard-1
  mv realized-shard-1 realized-shards/
  python3 "$repo/scripts/check-ci-shard-union.py"
)
# Pre-fix construction substitutes the filtered projection for raw authority; real union must refuse it.
mkdir mutation-content
cp -a realized-shards mutation-content/
(
  cd mutation-content
  cp ../inventory.json unfiltered-inventory.json
  "$repo/scripts/stage-ci-shard-artifact.sh" 1 unfiltered-inventory.json ../inventory.json ../selected-1.json
  restore_timing_artifact 1
  rm -rf realized-shards/realized-shard-1
  mv realized-shard-1 realized-shards/
  set +e
  python3 "$repo/scripts/check-ci-shard-union.py" 2>err
  status=$?
  set -e
  test "$status" -eq 2
  grep -Fx 'realized-shard check failed: unfiltered inventories differ' err
)
# Pre-fix old-shape filtered listings omitted excluded native discovery rows.
mkdir mutation-old-shape
cp -a realized-shards mutation-old-shape/
(
  cd mutation-old-shape
  python3 - <<'PY'
import json
v=json.load(open('../inventory.json'))
del v['rust-suites']['native']; v['test-count'] = 1
import os
os.mkdir('old')
open('old/inventory.json','w').write(json.dumps(v))
PY
  for n in $(seq 1 13); do
    "$repo/scripts/stage-ci-shard-artifact.sh" "$n" ../unfiltered-inventory.json old/inventory.json ../selected-$n.json
    restore_timing_artifact "$n"
    rm -rf realized-shards/realized-shard-$n
    mv realized-shard-$n realized-shards/
  done
  set +e; python3 "$repo/scripts/check-ci-shard-union.py" 2>err; status=$?; set -e
  test "$status" -eq 2
  grep -Fx 'realized-shard check failed: filtered and unfiltered discovered inventories differ' err
  mkdir fixed
  for n in $(seq 1 13); do
    python3 "$repo/scripts/ci-duration-shard.py" project-filtered ../unfiltered-inventory.json fixed/inventory.json
    "$repo/scripts/stage-ci-shard-artifact.sh" "$n" ../unfiltered-inventory.json fixed/inventory.json ../selected-$n.json
    restore_timing_artifact "$n"
    rm -rf realized-shards/realized-shard-$n
    mv realized-shard-$n realized-shards/
  done
  python3 "$repo/scripts/check-ci-shard-union.py"
)
# Old selected-list shape omitted excluded-native discovery while authority stayed fixed.
mkdir mutation-selected-shape
cp -a realized-shards mutation-selected-shape/
(
  cd mutation-selected-shape
  python3 - <<'PY'
import json, os
v=json.load(open('../inventory.json')); os.mkdir('old')
for n in range(1, 14):
 v=json.load(open(f'../selected-{n}.json')); del v['rust-suites']['native']; v['test-count'] = 1; open(f'old/selected-{n}.json','w').write(json.dumps(v))
PY
  for n in $(seq 1 13); do
    "$repo/scripts/stage-ci-shard-artifact.sh" "$n" ../unfiltered-inventory.json ../inventory.json old/selected-$n.json
    restore_timing_artifact "$n"
    rm -rf realized-shards/realized-shard-$n; mv realized-shard-$n realized-shards/
  done
  set +e; python3 "$repo/scripts/check-ci-shard-union.py" 2>err; status=$?; set -e
  test "$status" -eq 2
  grep -Fx 'realized-shard check failed: selected listing differs from unfiltered authority' err
  for n in $(seq 1 13); do
    python3 "$repo/scripts/ci-duration-shard.py" project-selected ../inventory.json ../filters/assignments.json "$n" "selected-$n.json"
    "$repo/scripts/stage-ci-shard-artifact.sh" "$n" ../unfiltered-inventory.json ../inventory.json selected-$n.json
    restore_timing_artifact "$n"
    rm -rf realized-shards/realized-shard-$n; mv realized-shard-$n realized-shards/
  done
  python3 "$repo/scripts/check-ci-shard-union.py"
)

exit 0
