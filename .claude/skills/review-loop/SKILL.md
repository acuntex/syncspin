---
name: review-loop
description:
  Run the review loop before a change in syncspin is committed, pushed or opened as a pull request. Use when code, a
  harness change or an agent-written issue text is ready for review. Dispatches a fresh reviewer per round, triages
  findings, fixes, and records the rounds.
---

# Review loop

This skill holds the review loop rules and procedure. `AGENTS.md` keeps the binding lines and wins on a conflict. Run
this skill in the main session, because it asks the user and dispatches the rounds.

Diagram: [docs/processes.md](../../../docs/processes.md#review-loop); update it when you change this process.

## Before round 1

- The change is complete and the quick checks of what changed have run.
- The plan path, or "cheap fix" with a reason, is known. If the change makes a decision about public API, protocol
  behaviour or crypto that the plan does not cover, stop and ask.
- A large change is split first into small, architecturally coherent pieces (one component or responsibility).

## One round

1. Dispatch a fresh `reviewer` subagent (Agent tool, `subagent_type: reviewer`). Never review your own work. Sonnet at
   most; Opus only on the user's explicit wish, with the warning that Sonnet is probably sufficient (then set the Agent
   `model` parameter to `opus`).
2. The prompt names the diff, the plan or "cheap fix" with the stated task, the planned commit message and pull request
   title, the round number, and the scope rule verbatim: "Review the diff against its plan only. A finding needs a
   concrete failure a real user or maintainer would hit, with the failing input. Hypothetical attacks, 'could be more
   robust' and style ideas are nits or dropped." `git diff` does not show untracked files: list new files in the prompt.
   Do not pass earlier findings.
3. Triage every finding:
   - Fix `blocker` and `must`. Fix `should` if cheap. A `must` without a realistic scenario is downgraded, not skipped.
   - Fix small sensible `minor` and `nit` directly. Larger sensible ones become GitHub issues you create with
     `gh issue create` at most 5 per loop. Each issue fills its Priority section with "to be triaged" and a one-line
     reason; the priority labels come from the skill `triage-tasks`. List further ones in the pull request and ask the
     user. Drop the rest with a one-line reason.
   - After round 2, new larger `minor` or `nit` findings become issues (within the maximum of 5 issues), not fixes and
     not further rounds.
   - If a fix costs more than the problem (new script, new test suite, more than about 30 lines), document a known limit
     and tell the user. The exceptions to this cutoff are in `AGENTS.md` ("Proportion").
4. A fix that changes behaviour, logic, tests or meaning needs a new round with a fresh reviewer, whatever its severity.
   Spelling, formatting and rewording of commit and pull request messages need none.

## Stop

- Stop when step 4 asks for no new round (a round without findings to fix counts).
- Maximum 3 rounds. After round 3, if fixes would need another round, stop and tell the user; the user decides how to go
  on.
- Stop and tell the user if the number of findings does not fall or new `must` findings appear in the same area as
  before. Propose options, often: remove the thing instead of hardening it.

## Issue texts

An issue text the agent writes or refines (a refinement of an issue, a feature issue the agent creates, including one it
writes from a user's answers) goes through the same loop before it is posted to GitHub, or presented as final. Pass the
issue text (path or content) to the reviewer in place of the diff; the reviewer checks it against the issue sections of
`propose-feature` and `AGENTS.md`. Follow-up issues created from review findings get at most one round. A text the user
or someone else wrote in their own words is not reviewed. For an issue text the steps about the working tree, checks,
commit and pull request do not apply, and there is no pull request to record the rounds in. When the loop is done, show
the final text to the user in the question dialog and post it only after their yes.

## After the loop

- Never push or open a pull request on a state that no reviewer has seen.
- Show the final content to the user and ask before committing (question dialog). During plan execution the commits
  exist already (`AGENTS.md`, "Plans"): ask before pushing.
- Record the rounds in the "Review loop" section of the pull request description, one line per round: severity counts,
  what was fixed or dropped, and the follow-up issues.
- Commit fixes as new commits; while the pull request is draft they may be folded into their commit instead
  (`AGENTS.md`, "Formats").
