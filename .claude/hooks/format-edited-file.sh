#!/usr/bin/env bash
# PostToolUse (Edit|Write): format the edited file, Rust with rustfmt and markup with the project's
# Prettier. Never prints and never fails the tool call. Only a convenience.

project="${CLAUDE_PROJECT_DIR:-.}"
prettier="$project/node_modules/.bin/prettier"

file=$(node -e 'process.stdout.write(String(JSON.parse(require("fs").readFileSync(0, "utf8")).tool_input.file_path || ""))' 2>/dev/null) || exit 0

file=${file//\\//} # forward slashes, so Windows and POSIX paths compare equal

case "$file" in
  *.rs | *.md | *.yml | *.yaml | *.json | *.json5) ;;
  *) exit 0 ;;
esac

# Only files of this project.
case "$file" in
  "${project//\\//}"/*) ;;
  *) exit 0 ;;
esac

[ -f "$file" ] || exit 0
case "$file" in
  *.rs) rustfmt --edition 2024 "$file" >/dev/null 2>&1 ;;
  *) [ -x "$prettier" ] && "$prettier" --write --log-level silent "$file" >/dev/null 2>&1 ;;
esac
exit 0
