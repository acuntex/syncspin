#!/usr/bin/env bash
# Stop: a reply that ends in a plain-text question is blocked once, with a note to use the question dialog
# (AGENTS.md, "Asking the user"); for a rhetorical question the agent simply ends the same way again.
# Never fails a turn. Only a convenience.

command -v node >/dev/null 2>&1 || exit 0

# shellcheck disable=SC2016 # the single-quoted text is JavaScript, not shell
node -e '
  try {
    const d = JSON.parse(require("fs").readFileSync(0, "utf8"));
    if (d.stop_hook_active === true || typeof d.last_assistant_message !== "string") process.exit(0);
    let fenced = false;
    const lines = [];
    for (const line of d.last_assistant_message.replace(/\r/g, "").split("\n")) {
      if (line.startsWith("```")) { fenced = !fenced; continue; }
      if (fenced || line.startsWith(">")) continue;
      lines.push(line.replace(/`[^`]*`/g, ""));
    }
    while (lines.length && !lines[lines.length - 1].trim()) lines.pop();
    let start = lines.length;
    while (start > 0 && lines[start - 1].trim()) start--;
    if (!lines.slice(start).join("\n").includes("?")) process.exit(0);
    process.stdout.write(JSON.stringify({
      decision: "block",
      reason: "Your reply ends with a question in plain text. If it is a real question to the user, ask it with " +
        "AskUserQuestion (options, explanations, recommendation) as AGENTS.md requires. If it is rhetorical or the " +
        "dialog cannot hold it, end the reply again unchanged."
    }));
  } catch (e) {}
' 2>/dev/null
exit 0
