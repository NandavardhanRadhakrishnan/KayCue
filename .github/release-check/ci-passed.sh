#!/usr/bin/env bash
# Fails unless CI has passed on main for the commit $GITHUB_SHA. The only exception is a macOS job
# that GitHub cancelled before its first step, because no machine was free.
set -euo pipefail

api="repos/$GITHUB_REPOSITORY/actions"
run=$(gh api "$api/workflows/ci.yml/runs?branch=main&event=push&head_sha=$GITHUB_SHA&per_page=1" \
  --jq '.workflow_runs[0] // empty | "\(.id) \(.status)"')
if [ -z "$run" ]; then
  echo "::error::CI has not run for this commit on main."
  exit 1
fi
read -r id status <<<"$run"
if [ "$status" != completed ]; then
  echo "::error::CI is still running for this commit. Try again when it has finished."
  exit 1
fi

jobs=$(gh api "$api/runs/$id/jobs?per_page=100")
if ! jq -e '.total_count > 0 and .total_count == (.jobs | length)' <<<"$jobs" >/dev/null; then
  echo "::error::The list of CI jobs is empty or incomplete."
  exit 1
fi
never_ran='(.name | test("\\(macos-")) and .conclusion == "cancelled" and (.steps | length) == 0'
jq -r ".jobs[] | select($never_ran) | \"::warning::Not tested, because no machine was free: \\(.name)\"" <<<"$jobs"
bad=$(jq -r ".jobs[] | select(.conclusion != \"success\" and ($never_ran | not)) | \"\\(.name): \\(.conclusion)\"" <<<"$jobs")
if [ -n "$bad" ]; then
  echo "::error::These CI jobs did not pass: ${bad//$'\n'/, }"
  exit 1
fi
echo "CI has passed."
