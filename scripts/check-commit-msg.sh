#!/usr/bin/env bash
# Git commit-msg check: the first line must be a Conventional Commit. CI runs it on pull request
# titles, which the squash merge puts on `main`.
# Usage: check-commit-msg.sh <message-file>. Exit 0 = accepted, 1 = rejected.

# The last four are changelog sections of `cliff.toml`.
types='feat|fix|docs|style|refactor|perf|test|build|ci|chore|revert|security|deprecate|change|remove'

# First line that is not a Git comment line.
first=$(grep -v '^#' "$1" | head -n 1)
# git commit --fixup / --squash.
first=${first#fixup! }
first=${first#squash! }

main_re="^($types)(\([^()]+\))?!?: [^ ].*\$"

if [[ $first =~ $main_re || $first == "Merge "* || $first == 'Revert "'* ]]; then
  exit 0
fi

cat >&2 <<MSG
Commit message rejected: "$first"
Expected: <type>(<scope>): <text> (scope and a "!" before the colon are optional)
  types: ${types//|/, }
Example: feat(client): add a role
MSG
exit 1
