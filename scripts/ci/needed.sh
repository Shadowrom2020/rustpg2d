#!/usr/bin/env bash
# What a job of .github/workflows/ci.yml has to do for this event (needs a checkout with
# fetch-depth 2). Writes to $GITHUB_OUTPUT (or prints):
#   run=true   check this tree: compile, lint, test
#   warm=true  a push to master that the merged pull request tested already: nothing to check, but
#              the job may fill master's cache (only master's caches are shared with every branch)
# Nothing to check (run=false):
#   - a push to master whose tree is the merged pull request's (master only takes up-to-date
#     branches, so the pull request ran the checks on this very tree);
#   - a pull request that changes only files no build, test, package or smoke run reads (INERT
#     below). The manual, CHANGELOG.md, the workflows (an xtask test reads them) and pictures are
#     read by the tests or built into the editor, so they are not inert.
# The jobs still report success then, so the required checks pass.
set -euo pipefail
INERT='^(ROADMAP\.md|AGENTS\.md|CLAUDE\.md|README\.md|Documentation/architecture\.md|\.github/ISSUE_TEMPLATE/.*|\.github/pull_request_template\.md|\.github/FUNDING\.yml|\.github/dependabot\.yml)$'
EVENT=${EVENT:-${GITHUB_EVENT_NAME:-}}
OUT=${GITHUB_OUTPUT:-/dev/stdout}
merge=false
git rev-parse -q --verify HEAD^2 > /dev/null && merge=true
run=true warm=false
if [ "$EVENT" = push ] && $merge && [ "$(git rev-parse 'HEAD^{tree}')" = "$(git rev-parse 'HEAD^2^{tree}')" ]; then
  echo "the merged pull request tested this tree"
  run=false warm=true
elif [ "$EVENT" = pull_request ] && $merge; then
  # A pull request's checkout is the merge of its head (HEAD^2) into the target (HEAD^1).
  changed=$(git diff --name-only HEAD^1 HEAD)
  if [ -n "$changed" ] && ! grep -qvE "$INERT" <<< "$changed"; then
    echo "only files no check reads changed:"
    sed 's/^/  /' <<< "$changed"
    run=false
  fi
fi
echo "run=$run" >> "$OUT"
echo "warm=$warm" >> "$OUT"
