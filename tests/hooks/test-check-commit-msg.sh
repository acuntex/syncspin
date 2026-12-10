#!/usr/bin/env bash
# Tests for scripts/check-commit-msg.sh. Run: bash tests/hooks/test-check-commit-msg.sh
set -u
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
script="$root/scripts/check-commit-msg.sh"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
fail=0

# run_msg <message>: writes the message to a file, runs the check on it, sets $code and $out.
run_msg() {
  printf '%s\n' "$1" > "$tmp/msg"
  out=$(bash "$script" "$tmp/msg" 2>&1); code=$?
}

accept() { # message
  run_msg "$1"
  if [ "$code" -eq 0 ]; then echo "ok   accepts: $1"; else echo "FAIL accepts: $1 (exit $code: $out)"; fail=1; fi
}

reject() { # message
  run_msg "$1"
  if [ "$code" -ne 0 ] && [ "$code" -ne 127 ]; then echo "ok   rejects: $1"; else echo "FAIL rejects: $1 (exit $code)"; fail=1; fi
}

accept 'feat: add a role'
accept 'fix(deps)!: update snow to 0.10.3'
accept 'chore(deps): update cargo non-major'
accept "# comment line
docs: add a note"
accept 'fixup! docs: add a note'
accept 'squash! feat(client): add a role'
accept 'Merge branch '\''main'\'' into feature'

accept "style: format files

Body lines are not checked."

for type in feat fix docs style refactor perf test build ci chore revert security deprecate change remove; do
  accept "$type(client): text"
done

reject 'fix stuff'
reject 'Revert "feat: add a role"'
reject 'feature: x'
reject 'fix:x'
reject 'fix(): x'
reject 'fix: '
reject 'Fix: x'
reject 'fix(client) x'
reject 'fixup! fix stuff'
reject 'fixup! '
reject ''

# Only the first line counts.
reject "fix stuff

fix: x"

# A rejection names the expected format and gives an example.
run_msg 'fix stuff'
case "$out" in *'<type>(<scope>): <text>'*) r=0 ;; *) r=1 ;; esac
if [ "$r" -eq 0 ]; then echo "ok   rejection prints the expected format"; else echo "FAIL rejection prints the expected format"; fail=1; fi
case "$out" in *'feat(client):'*) r=0 ;; *) r=1 ;; esac
if [ "$r" -eq 0 ]; then echo "ok   rejection prints an example"; else echo "FAIL rejection prints an example"; fail=1; fi

# An accepted message prints nothing.
run_msg 'feat: add a role'
if [ -z "$out" ]; then echo "ok   accepted message prints nothing"; else echo "FAIL accepted message prints nothing"; fail=1; fi

exit "$fail"
