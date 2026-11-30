#!/usr/bin/env bash
# Execute only a validated non-empty planned shard selection.
set -euo pipefail
planned=$1
filter_file=$2
log_path=${3:-}
if [ "$planned" -eq 0 ]; then
  if [ -n "$log_path" ]; then
    mkdir -p "$(dirname "$log_path")"
    : > "$log_path"
  fi
  exit 0
fi
mapfile -d '' -t filters < "$filter_file"
if [ "${#filters[@]}" -eq 0 ]; then
  echo "nonempty shard has no filtersets: $filter_file" >&2
  exit 2
fi

page_size=$(getconf PAGE_SIZE)
arg_max=$(getconf ARG_MAX)
# This separate aggregate budget leaves headroom for the CI environment,
# command prefix and argv pointers. Each filter also has its own kernel limit.
filter_bytes() {
  local LC_ALL=C
  printf '%s\n' "$((${#1} + 1))"  # include the terminating NUL
}

run_filtersets() {
  local limit=$((32 * page_size)) budget=$((arg_max / 4))
  local i filter bytes used=0 result=0 status
  local -a sizes=() batch=()
  local -a command=(
    cargo nextest run --workspace --locked
    --status-level none --final-status-level pass --color never
  )
  for filter in "${filters[@]}"; do
    bytes=$(filter_bytes "$filter")
    if [ -z "$filter" ] || (( bytes > limit || bytes + 3 > budget )); then
      echo "invalid shard filterset for argv limits ($limit per string, $budget per batch): $filter_file" >&2
      return 2
    fi
    sizes+=("$((bytes + 3))")  # account for -E and its NUL
  done

  # Nextest unions repeated -E in one run. Only use extra invocations if
  # the complete union would exceed the aggregate budget; keep running
  # later disjoint groups after a red group and report the first failure.
  for i in "${!filters[@]}"; do
    bytes=${sizes[i]}
    if (( used + bytes > budget )); then
      status=0
      "${command[@]}" "${batch[@]}" || status=$?
      if (( result == 0 )); then result=$status; fi
      batch=()
      used=0
    fi
    batch+=(-E "${filters[i]}")
    used=$((used + bytes))
  done
  status=0
  "${command[@]}" "${batch[@]}" || status=$?
  if (( result == 0 )); then result=$status; fi
  return "$result"
}

if [ -z "$log_path" ]; then
  run_filtersets
else
  mkdir -p "$(dirname "$log_path")"
  set +e
  run_filtersets 2>&1 | tee "$log_path"
  pipe_status=("${PIPESTATUS[@]}")
  result=${pipe_status[0]}
  tee_result=${pipe_status[1]}
  set -e
  if [ "$result" -ne 0 ]; then
    exit "$result"
  fi
  exit "$tee_result"
fi
