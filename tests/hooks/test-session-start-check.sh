#!/usr/bin/env bash
# Tests for .claude/hooks/session-start-check.sh. Run: bash tests/hooks/test-session-start-check.sh
# shellcheck disable=SC2086 # the tool lists are split into words on purpose
set -u
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
hook="$root/.claude/hooks/session-start-check.sh"
bash_bin=$(command -v bash)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
fail=0

check() { # name, condition result (0 = ok)
  if [ "$2" -eq 0 ]; then echo "ok   $1"; else echo "FAIL $1"; fail=1; fi
}

# JSON validator on the full PATH: node, python3 or jq, whichever exists.
valid_json() {
  if command -v node >/dev/null 2>&1; then printf '%s' "$1" | node -e 'JSON.parse(require("fs").readFileSync(0,"utf8"))'
  elif command -v python3 >/dev/null 2>&1; then printf '%s' "$1" | python3 -c 'import json,sys; json.load(sys.stdin)'
  elif command -v jq >/dev/null 2>&1; then printf '%s' "$1" | jq -e . >/dev/null
  else echo "skip JSON validity (no node, python3 or jq)" >&2; return 0
  fi
}

tools="git node npm pnpm cargo gh mise"

# stub_dir <dir> <tool>...: a directory with one executable stub per tool.
# The git stub answers "git -C <dir> rev-parse --git-path ..." with $STUB_HOOK.
stub_dir() {
  local dir=$1; shift
  mkdir "$dir"
  for t in "$@"; do
    printf '#!/bin/sh\nexit 0\n' > "$dir/$t"
    chmod +x "$dir/$t"
  done
  if [ -e "$dir/git" ]; then
    # shellcheck disable=SC2016 # the stub expands its variables when it runs
    printf '#!/bin/sh\n[ "$1" = "-C" ] && shift 2\n[ "$1" = "rev-parse" ] && echo "$STUB_HOOK"\nexit 0\n' > "$dir/git"
  fi
}

# A project with Prettier installed and a pre-commit hook that belongs to lefthook (the state without notices).
mkdir -p "$tmp/proj-ok/node_modules/.bin" "$tmp/proj-none"
: > "$tmp/proj-ok/node_modules/.bin/prettier"
chmod +x "$tmp/proj-ok/node_modules/.bin/prettier"
printf '#!/bin/sh\n# lefthook hook\n' > "$tmp/hook-ok"
printf '#!/bin/sh\necho sample\n' > "$tmp/hook-foreign"
export CLAUDE_PROJECT_DIR="$tmp/proj-ok" STUB_HOOK="$tmp/hook-ok"

# 1. All tools present (stubs): silent, exit 0.
stub_dir "$tmp/all" $tools
out=$(PATH="$tmp/all" "$bash_bin" "$hook"); code=$?
check "silent when all tools exist" "$([ -z "$out" ] && echo 0 || echo 1)"
check "exit 0 when all tools exist" "$code"

# 2. Tool missing (empty PATH): valid JSON naming git, exit 0.
mkdir "$tmp/empty"
out=$(PATH="$tmp/empty" "$bash_bin" "$hook"); code=$?
check "exit 0 when a tool is missing" "$code"
valid_json "$out"; check "output is valid JSON" "$?"
case "$out" in *'"hookEventName":"SessionStart"'*"git"*) r=0 ;; *) r=1 ;; esac
check "output names SessionStart and git" "$r"

# 3. Exactly one tool missing: the message names that tool, exit 0.
for missing in $tools; do
  others=$(printf '%s\n' $tools | grep -vx "$missing")
  stub_dir "$tmp/no-$missing" $others
  out=$(PATH="$tmp/no-$missing" "$bash_bin" "$hook"); code=$?
  check "exit 0 when only $missing is missing" "$code"
  case "$out" in *"missing tools: $missing"*) r=0 ;; *) r=1 ;; esac
  check "output names only $missing" "$r"
done

# 4. WSL hint: Node.js is the apt package "nodejs" (not "node"), and the hint warns that Ubuntu's version can be old.
out=$(WSL_DISTRO_NAME=Ubuntu PATH="$tmp/no-node" "$bash_bin" "$hook")
case "$out" in *"nodejs"*"nvm"*) r=0 ;; *) r=1 ;; esac
check "WSL hint names nodejs and nvm" "$r"

# 4b. The winget hint is for Windows only.
out=$(WSL_DISTRO_NAME='' OSTYPE=linux-gnu PATH="$tmp/no-node" "$bash_bin" "$hook")
case "$out" in *"winget"*) r=1 ;; *"package manager"*) r=0 ;; *) r=1 ;; esac
check "Linux hint names the package manager, not winget" "$r"
out=$(WSL_DISTRO_NAME='' OSTYPE=msys PATH="$tmp/no-node" "$bash_bin" "$hook")
case "$out" in *"winget"*) r=0 ;; *) r=1 ;; esac
check "Windows hint names winget" "$r"

# 5. pnpm that is on the PATH but does not run (for example a leftover corepack shim) counts as missing.
stub_dir "$tmp/broken-pnpm" git node npm cargo gh mise
printf '#!/bin/sh\nexit 1\n' > "$tmp/broken-pnpm/pnpm"; chmod +x "$tmp/broken-pnpm/pnpm"
out=$(PATH="$tmp/broken-pnpm" "$bash_bin" "$hook"); code=$?
check "exit 0 when pnpm does not run" "$code"
case "$out" in *"missing tools: pnpm"*) r=0 ;; *) r=1 ;; esac
check "output names pnpm when it does not run" "$r"
case "$out" in *"npm install -g --allow-scripts=pnpm pnpm"*"corepack"*) r=0 ;; *) r=1 ;; esac
check "pnpm hint names the npm install and the old corepack shim" "$r"
case "$out" in *"| sh"*|*"Invoke-Expression"*|*"curl"*) r=1 ;; *) r=0 ;; esac
check "pnpm hint suggests no pipe-to-shell installer" "$r"

# 5b. The mise hint names the official install page and the command that installs the pinned tools.
out=$(PATH="$tmp/no-mise" "$bash_bin" "$hook")
case "$out" in *"mise.jdx.dev/installing-mise.html"*"mise install --locked"*) r=0 ;; *) r=1 ;; esac
check "mise hint names the install page and mise install --locked" "$r"
valid_json "$out"; check "mise hint is valid JSON" "$?"

# 6. Dependencies not installed: notice to run pnpm install, exit 0, valid JSON, no lefthook notice.
out=$(PATH="$tmp/all" CLAUDE_PROJECT_DIR="$tmp/proj-none" "$bash_bin" "$hook"); code=$?
check "exit 0 without installed dependencies" "$code"
valid_json "$out"; check "dependencies notice is valid JSON" "$?"
case "$out" in *"pnpm install --frozen-lockfile"*) r=0 ;; *) r=1 ;; esac
check "notice names pnpm install --frozen-lockfile" "$r"
case "$out" in *"lefthook install"*) r=1 ;; *) r=0 ;; esac
check "no lefthook notice when the hook belongs to lefthook" "$r"

# 7. The pre-commit hook is missing or not from lefthook: notice to run lefthook install, no install notice.
for hook_file in "$tmp/no-such-hook" "$tmp/hook-foreign"; do
  out=$(PATH="$tmp/all" STUB_HOOK="$hook_file" "$bash_bin" "$hook"); code=$?
  check "exit 0 with hook $(basename "$hook_file")" "$code"
  valid_json "$out"; check "lefthook notice is valid JSON ($(basename "$hook_file"))" "$?"
  case "$out" in *"pnpm exec lefthook install"*) r=0 ;; *) r=1 ;; esac
  check "notice names pnpm exec lefthook install ($(basename "$hook_file"))" "$r"
  case "$out" in *"frozen-lockfile"*) r=1 ;; *) r=0 ;; esac
  check "no install notice when dependencies exist ($(basename "$hook_file"))" "$r"
done

# 8. Missing tool and notices together: one message, both parts.
out=$(PATH="$tmp/no-node" CLAUDE_PROJECT_DIR="$tmp/proj-none" STUB_HOOK="$tmp/no-such-hook" "$bash_bin" "$hook"); code=$?
check "exit 0 with missing tool and notices" "$code"
r=1
case "$out" in *"missing tools: node"*) case "$out" in *"pnpm install --frozen-lockfile"*) case "$out" in *"lefthook install"*) r=0 ;; esac ;; esac ;; esac
check "message holds the missing tool and both notices" "$r"
valid_json "$out"; check "combined message is valid JSON" "$?"

exit "$fail"
