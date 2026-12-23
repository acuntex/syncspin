#!/usr/bin/env bash
# SessionStart: report missing tools, missing dev dependencies and Git hooks that are not installed.
# Silent when all is well; this event cannot block, so it always exits 0. Only a convenience.

root=${CLAUDE_PROJECT_DIR:-$PWD}

missing=""
for tool in git node npm pnpm cargo gh mise; do
  command -v "$tool" >/dev/null 2>&1 || { missing="$missing $tool"; continue; }
  # A leftover corepack shim is on the PATH but does not run.
  [ "$tool" = pnpm ] && ! pnpm --version >/dev/null 2>&1 && missing="$missing $tool"
done

notes=""
if [ ! -e "$root/node_modules/.bin/prettier" ]; then
  notes="$notes Dependencies are not installed: run pnpm install --frozen-lockfile."
fi
hookfile=$(git -C "$root" rev-parse --git-path hooks/pre-commit 2>/dev/null)
case "$hookfile" in /* | [A-Za-z]:*) ;; *) hookfile="$root/$hookfile" ;; esac
hookcontent=""
[ -f "$hookfile" ] && hookcontent=$(<"$hookfile")
if [[ $hookcontent != *lefthook* ]]; then
  notes="$notes The Git hooks are not installed: run pnpm exec lefthook install."
fi

[ -z "$missing" ] && [ -z "$notes" ] && exit 0

esc() {
  local s=$1
  s=${s//\\/\\\\}
  s=${s//\"/\\\"}
  s=${s//$'\n'/\\n}
  printf '%s' "$s"
}

context=""
summary=""
if [ -n "$missing" ]; then
  if [ -n "${WSL_DISTRO_NAME:-}" ]; then
    hint="In WSL install with apt (Node.js is the package nodejs; Ubuntu's version can be old, then use nvm)."
  elif [[ ${OSTYPE:-} == msys* || ${OSTYPE:-} == cygwin* ]]; then
    hint="On Windows install with winget or scoop."
  else
    hint="Install with the system package manager."
  fi
  case "$missing" in
    *" pnpm"*) hint="$hint Install pnpm with npm install -g --allow-scripts=pnpm pnpm (no pipe-to-shell installer); remove an old corepack shim (pnpm, pnpm.CMD) in the Node folder if pnpm still does not run." ;;
  esac
  case "$missing" in
    *" mise"*) hint="$hint Install mise as https://mise.jdx.dev/installing-mise.html describes (no pipe-to-shell installer), then run mise install --locked for gitleaks and shellcheck." ;;
  esac
  context="Missing tools:$missing. $hint Tell the user and offer the installation in the question dialog; install only after the user agrees."
  summary="syncspin: missing tools:$missing"
fi
if [ -n "$notes" ]; then
  context="$context$notes Tell the user and offer to run it in the question dialog; run it only after the user agrees."
  summary="${summary:+$summary. }syncspin: dev tools not set up"
fi

printf '{"hookSpecificOutput":{"hookEventName":"SessionStart","additionalContext":"%s"},"systemMessage":"%s"}\n' \
  "$(esc "${context# }")" "$(esc "$summary")"
exit 0
