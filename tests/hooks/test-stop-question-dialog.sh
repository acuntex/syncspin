#!/usr/bin/env bash
# Tests for .claude/hooks/stop-question-dialog.sh. Run: bash tests/hooks/test-stop-question-dialog.sh
set -u
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
hook="$root/.claude/hooks/stop-question-dialog.sh"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
fail=0

check() { # name, condition result (0 = ok)
  if [ "$2" -eq 0 ]; then echo "ok   $1"; else echo "FAIL $1"; fail=1; fi
}

# run <message> [active]: feeds a Stop payload (built with node, so escaping is right) to the hook, sets $out and $code.
# <active> is passed to JSON.parse: true, false or "true" (a string); omitted means the field is missing.
run() {
  local payload
  payload=$(MSG=$1 ACTIVE=${2:-} node -e '
    const d = { hook_event_name: "Stop", last_assistant_message: process.env.MSG };
    if (process.env.ACTIVE) d.stop_hook_active = JSON.parse(process.env.ACTIVE);
    process.stdout.write(JSON.stringify(d));')
  out=$(printf '%s' "$payload" | bash "$hook" 2>&1); code=$?
}

blocked() { # name: after run, expects a block decision with a reason and exit 0
  check "$1: exit 0" "$code"
  printf '%s' "$out" | node -e '
    const d = JSON.parse(require("fs").readFileSync(0, "utf8"));
    process.exit(d.decision === "block" && /AskUserQuestion/.test(d.reason) ? 0 : 1)'
  check "$1: blocks with a reason naming AskUserQuestion" "$?"
}

silent() { # name: after run, expects no output and exit 0
  check "$1: exit 0" "$code"
  check "$1: prints nothing" "$([ -z "$out" ] && echo 0 || echo 1)"
}

nl=$'\n'
fence='```'

run "Done.${nl}${nl}Soll ich das so machen?"
blocked "question in the last paragraph"

run "Which one?${nl}${nl}Done, nothing else."
silent "question only in an earlier paragraph"

run "Done.${nl}${nl}${fence}${nl}a = b ? 1 : 2${nl}${fence}"
silent "question mark only in a fenced block"

run "Run \`a ? b\` now."
silent "question mark only in inline code"

run "Done.${nl}${nl}> Wer weiss das?${nl}Nothing more."
silent "question mark only in a quote line"

run "Soll ich das so machen?${nl}${nl}${fence}${nl}line1${nl}${nl}line2${nl}${fence}"
blocked "question before a fenced block that contains a blank line"

run "Soll ich das so machen?${nl}${nl}${fence}${nl}never closed?${nl}"
blocked "unterminated fence runs to the end, the question before it counts"

run "Fällt dir etwas Größeres ein, ä ö ü ß?"
blocked "German umlauts"

run $'Done.\r\n\r\nSoll ich das so machen?\r\n'
blocked "Windows line endings"

run $'Which one?\r\n\r\nDone, nothing else.\r\n'
silent "Windows line endings, question in an earlier paragraph"

run "Soll ich das so machen?" true
silent "stop_hook_active is true"

run "Soll ich das so machen?" false
blocked "stop_hook_active is false"

run "Soll ich das so machen?" '"true"'
blocked "stop_hook_active is the string true"

# Input that cannot be used: silent, exit 0.
out=$(printf 'not json' | bash "$hook" 2>&1); code=$?
silent "malformed input"

out=$(printf '' | bash "$hook" 2>&1); code=$?
silent "empty input"

out=$(printf '{"hook_event_name":"Stop"}' | bash "$hook" 2>&1); code=$?
silent "missing last_assistant_message"

# No node on the PATH: silent, exit 0 (bash found by absolute path, empty PATH).
bash_bin=$(command -v bash)
out=$(printf '{"last_assistant_message":"Wirklich?"}' | PATH="" "$bash_bin" "$hook" 2>&1); code=$?
silent "node not on the PATH"

exit "$fail"
