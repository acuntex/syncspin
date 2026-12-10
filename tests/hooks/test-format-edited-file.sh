#!/usr/bin/env bash
# Tests for .claude/hooks/format-edited-file.sh. Run: bash tests/hooks/test-format-edited-file.sh
set -u
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
hook="$root/.claude/hooks/format-edited-file.sh"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
fail=0

check() { # name, condition result (0 = ok)
  if [ "$2" -eq 0 ]; then echo "ok   $1"; else echo "FAIL $1"; fail=1; fi
}

# A fake project with a stub prettier that records its arguments.
proj="$tmp/proj"
mkdir -p "$proj/node_modules/.bin"
printf '#!/bin/sh\necho "$@" >> "%s/calls"\n' "$tmp" > "$proj/node_modules/.bin/prettier"
chmod +x "$proj/node_modules/.bin/prettier"

# run_hook <project dir> <file path>: feeds a PostToolUse payload to the hook, sets $out and $code.
run_hook() {
  : > "$2"
  out=$(printf '{"tool_name":"Edit","tool_input":{"file_path":"%s"}}' "$2" | CLAUDE_PROJECT_DIR="$1" bash "$hook" 2>&1); code=$?
}

for ext in md yml yaml json json5; do
  : > "$tmp/calls"
  run_hook "$proj" "$proj/file.$ext"
  check "exit 0 for .$ext" "$code"
  grep -q -- "--write" "$tmp/calls" && grep -q "file.$ext" "$tmp/calls"; check "runs prettier --write on .$ext" "$?"
  check "prints nothing for .$ext" "$([ -z "$out" ] && echo 0 || echo 1)"
done

for ext in sh toml txt; do
  : > "$tmp/calls"
  run_hook "$proj" "$proj/file.$ext"
  check "exit 0 for .$ext" "$code"
  check "does not run prettier on .$ext" "$([ ! -s "$tmp/calls" ] && echo 0 || echo 1)"
  check "prints nothing for .$ext" "$([ -z "$out" ] && echo 0 || echo 1)"
done

# Rust files go to rustfmt, found on PATH.
mkdir "$tmp/bin"
printf '#!/bin/sh\necho "$@" >> "%s/rustcalls"\n' "$tmp" > "$tmp/bin/rustfmt"
chmod +x "$tmp/bin/rustfmt"
: > "$tmp/calls"
: > "$tmp/rustcalls"
PATH="$tmp/bin:$PATH" run_hook "$proj" "$proj/file.rs"
check "exit 0 for .rs" "$code"
grep -q -- "--edition 2024" "$tmp/rustcalls" && grep -q "file.rs" "$tmp/rustcalls"; check "runs rustfmt on .rs" "$?"
check "does not run prettier on .rs" "$([ ! -s "$tmp/calls" ] && echo 0 || echo 1)"
: > "$tmp/rustcalls"
mkdir "$tmp/outside"
PATH="$tmp/bin:$PATH" run_hook "$proj" "$tmp/outside/file.rs"
check "does not run rustfmt outside the project" "$([ ! -s "$tmp/rustcalls" ] && echo 0 || echo 1)"

# A file outside the project (another repository, a global config file) is left alone.
mkdir "$tmp/elsewhere"
: > "$tmp/calls"
run_hook "$proj" "$tmp/elsewhere/file.md"
check "exit 0 for a file outside the project" "$code"
check "does not run prettier outside the project" "$([ ! -s "$tmp/calls" ] && echo 0 || echo 1)"

# A Windows-style path (backslashes) inside the project is still formatted.
: > "$tmp/calls"
# shellcheck disable=SC1003 # a literal backslash for tr
win_file=$(printf '%s' "$proj/file.md" | tr '/' '\\')
: > "$proj/file.md"
out=$(printf '{"tool_input":{"file_path":"%s"}}' "$(printf '%s' "$win_file" | sed 's/\\/\\\\/g')" | CLAUDE_PROJECT_DIR="$proj" bash "$hook" 2>&1); code=$?
check "exit 0 for a backslash path" "$code"
grep -q -- "--write" "$tmp/calls"; check "runs prettier --write on a backslash path inside the project" "$?"

# Prettier not installed: silent, exit 0.
mkdir "$tmp/empty"
run_hook "$tmp/empty" "$tmp/empty/file.md"
check "exit 0 without prettier" "$code"
check "prints nothing without prettier" "$([ -z "$out" ] && echo 0 || echo 1)"

# A failing prettier never fails the tool call.
printf '#!/bin/sh\nexit 2\n' > "$proj/node_modules/.bin/prettier"
run_hook "$proj" "$proj/file.md"
check "exit 0 when prettier fails" "$code"

# Garbage input: silent, exit 0.
out=$(printf 'not json' | CLAUDE_PROJECT_DIR="$proj" bash "$hook" 2>&1); code=$?
check "exit 0 for invalid input" "$code"
check "prints nothing for invalid input" "$([ -z "$out" ] && echo 0 || echo 1)"

exit "$fail"
