# syncspin

Sendspin protocol client and server library for Rust. It is **not** an official Sendspin implementation and must never
present itself as one; "Sendspin" is used only to describe the protocol it speaks (see the spec's `TRADEMARKS.md`).

This file is for agents and contributors working in this repository.

Language: everything in the repository, issues, pull requests and commits is English.

## Layout

| Path                      | Contents                                                                        |
| ------------------------- | ------------------------------------------------------------------------------- |
| `crates/syncspin-core/`   | Noise handshake, framing, messages, clock filter. No transport, no device code. |
| `crates/syncspin-client/` | Client session loop, `Sink` trait, event stream.                                |
| `crates/syncspin-server/` | Listener, one group, roles, streams, pairing and discovery.                     |
| `examples/player-pipe/`   | Reference player and `Sink`: PCM on stdout, status lines on stderr.             |
| `examples/server-demo/`   | Reference host: approves one client and streams a tone.                         |
| `examples/mdns-pair/`     | mDNS smoke test with both roles in one process; the exit code is the result.    |
| `docs/`                   | Design, spec deviations, the testing handbook and the process diagrams.         |
| `scripts/`                | Role matrix, coverage, release and commit message checks.                       |
| `.claude/`                | Agent settings, skills, the reviewer agent and small hooks.                     |
| `tests/hooks/`            | Tests of the hooks and the commit message check.                                |
| `opencode.json`           | Deny rules for OpenCode, which reads this file too.                             |

**Layering rule:** `syncspin-core` never imports `syncspin-client` or `syncspin-server`, and it never knows a transport.
A dependency pointing from core towards a crate is a bug, not a shortcut.

## Commands

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked
cargo test --workspace --features pairing-code,storage-file --locked
cargo test -p mdns-pair --features mdns --locked          # the flow behind mdns-pair's own feature
scripts/check-roles.sh                                    # every role feature set; run it for client changes
cargo deny check                                          # licences, advisories, sources
pnpm exec prettier --check .                              # formatting
(for t in tests/hooks/*.sh; do bash "$t" || exit 1; done) # hook tests
```

The ARMv7 guard and MSRV commands are in [`docs/testing.md`](docs/testing.md), the CI gates and release mechanics in
[`CONTRIBUTING.md`](CONTRIBUTING.md). The ARMv7 build decides whether this library is usable where it is needed: it must
stay green.

## Hard rules

- **No unencrypted path, ever.** A peer that does not complete the Noise handshake is refused. There is no plaintext
  fallback and no downgrade - not behind a flag, not in a test.
- **Never log key material or pairing records.** No static keys, no PSKs, no pairing blobs, no Noise handshake hashes -
  not at `trace`, not in `Debug` output, not in error strings.
- **The role feature defaults stay `player`, `controller`, `metadata`.** `artwork`, `color` and `visualizer` stay off
  unless a caller opts in; `source` is not implemented. The other features are listed in the `Cargo.toml` files.
- **MSRV 1.89.** A dependency that demands more is pinned or replaced, not silently accepted; the `msrv` CI job is the
  gate.
- **Names and licence are fixed:** crates `syncspin-core`, `syncspin-client` and `syncspin-server`; licence
  `MIT OR Apache-2.0`. Renames break downstream consumers and the published crates.
- **Spec deviations only shrink.** A deviation is accepted only as a small tolerance that improves stability or
  compatibility with existing systems such as Music Assistant, and a change must not add one when conforming is
  feasible. Every deviation is documented in `docs/spec-deviations.md` and covered by a test; a new entry carries that
  justification. Where Music Assistant and the spec disagree, the spec wins.
- **A capability claim is checked against the tree, not against memory.** When a change adds or removes a capability or
  finishes a milestone, read `README.md`, `docs/spec-deviations.md`, `docs/testing.md`, `SECURITY.md` and the doc
  comments for the sentences it just made false. Grep first for `planned`, `stub`, `publish = false`, `not implemented`
  and release versions.
- **This repository is public.** No personal names, home-directory paths, device names, hostnames, IP addresses, account
  names or details of downstream or private projects may appear in code, comments, tests, commit messages or docs. When
  porting code from elsewhere, rewrite the comments instead of copying them. The account in a repository URL is a
  location, not an account name; it is the one permitted occurrence.

## Tests

Tests are hermetic: no network, no audio device, no listener on a real port unless the suite binds `127.0.0.1`
explicitly and owns it. A fake server is preferred over a live Music Assistant.

## Downstream consumers

Applications that add device-specific behaviour depend on `syncspin-client`, by path during development and by a pinned
git tag afterwards.

- A consumer's ARMv7 build against glibc 2.24 counts as a regression here when it breaks, even if the workspace tests
  pass.
- Key material and pairing records belong to the consumer. This crate never rotates a keypair on its own and never
  writes into a file it does not own.
- A consumer's behaviour must stay identical across internal refactorings; its behaviour tests (volume clamp, mute,
  platform integration) are part of the acceptance criteria for changes in `syncspin-client`.

## Autonomy: level 4 (approver) at most

Levels as in Feng et al., "Levels of Autonomy for AI Agents". Work at most up to the pull request. The maintainer
reviews and merges.

- Never merge, never approve (also not with `gh pr review` or `gh api`), never push to `main`, never change protection
  rules or settings of the repository. Comment with `gh pr comment`.

## Plans

- Anything beyond a cheap fix gets a plan (`superpowers:writing-plans`) before code. A cheap fix is at most about 30
  changed lines in one component (a crate, the docs or the harness), with no change to public API, protocol behaviour or
  crypto.
- Plans and brainstorming notes live in the ignored `docs/superpowers/` and are never committed. The issue and the pull
  request are the public record.
- While a plan is executed, commits on the local branch need no question. The review loop runs on the whole branch
  before the first push. Reviews inside a superpowers skill do not replace it, and use Sonnet.

## Tasks, issues and priorities

- Tasks are GitHub issues. An issue text you write goes through the skill `review-loop` ("Issue texts") before it is
  posted. Issue titles are short phrases without type or scope.
- `/propose-feature` takes an idea to an issue and, if wanted, to a pull request. `/triage-tasks` sets the labels
  `value:`, `effort:` and the derived `priority:`.
- Cut work into small, architecturally coherent tasks (one component or responsibility, defined interfaces) so that
  implementer and reviewer are not overloaded. Split a task that touches several components before starting.

## Formats

- Commit message and pull request title: Conventional Commits, checked by `scripts/check-commit-msg.sh`.
- Branch: `<type>/<short-description>`. No commit goes to `main` directly; `main` requires its CI checks, also for
  administrators.
- Commit hygiene: while the pull request is draft, you may rewrite the commits of your own feature branch, for a history
  that is easier to follow or to remove content that should not be there (force push: see Security). After it is marked
  ready, fix with new commits.
- Create pull requests as draft. `gh pr create --body` does not apply the template, so copy the headings and order of
  `.github/pull_request_template.md` into the description, filled in.
- Check CI at sensible intervals until it finishes. Fix failures under the review loop rules; stop and ask the user if a
  fix needs a new review round and none is left (a hanging pipeline: see Security). When it is green, ask the user
  whether the pull request may leave draft. On no, it stays draft: ask what is missing, change it (review loop) and ask
  again once green; on "not yet", ask in the next message, no polling. Only on their yes in chat, mark it ready
  (`gh pr ready`). The maintainer merges (squash); set no reviewers.

## Review loop

- Procedure: skill `review-loop` (`.claude/skills/review-loop/`), reviewer agent `reviewer` (`.claude/agents/`).
- The author agent never reviews its own work. Each round uses a fresh reviewer subagent (Sonnet at most; Opus only on
  the user's explicit wish). At most 3 rounds. Never push or open a pull request on a state that no reviewer has seen.

## Proportion (no over-engineering)

- Do the minimum the task or plan asks for. No extra files, abstractions, options or configuration "for later" (YAGNI).
  YAGNI applies to features and options, not to foundations: encryption, public API, protocol behaviour, error handling
  and input validation are done properly now, because they are expensive to fix later.
- Real enforcement lives in branch protection, CI and human review. Local guards (settings rules, hooks) are a
  convenience: never build or harden a script to model the shell, and never grow a guard beyond a few lines.
- Reviewer scope: the diff against its plan only. A finding needs a concrete failure a real user or maintainer would
  hit, with the failing input. Hypothetical attacks, "could be more robust" and style ideas are nits or dropped. Put
  this into every reviewer prompt.
- Triage findings as the skill `review-loop` says. For findings about encryption, key material, protocol behaviour or
  secrets the cost cutoff never applies: fix them or ask the user.
- A new dependency needs a one-line reason in the pull request; a significant one is a question for the user.
- Say so when a requested change adds more complexity than it removes.

## Quality gates

- Test-driven development for code changes: write the test first and see it fail for the right reason (red), then write
  the minimum code that passes (green), then refactor. A bug fix starts with a failing test. In `crates/` follow the
  skill `superpowers:test-driven-development`; docs-only and harness-only changes do not need it.
- Before fixing a bug, a failing test or a red pipeline, find the cause with the skill
  `superpowers:systematic-debugging`.
- Run the quick checks of what you changed before every commit; CI runs the full set, including the mutation gate. Never
  weaken a test or a lint to get green. Never claim red, green or a passed check without running it. Follow the skill
  `superpowers:verification-before-completion` before such a claim, before a commit and before a pull request leaves
  draft (every kind of change).

## Asking the user

- Use the question dialog (AskUserQuestion) with options, explanations and a recommendation for every question to the
  user, including how to go on after a denied action; plain text only for a question the dialog cannot hold. Ask about
  architecture, scope and anything touching public API, protocol behaviour or crypto; decide everything else within the
  plan yourself, including naming and file or module layout.
- Before creating a new skill, agent, hook, review procedure, CI job or tool setup (a new file or a new entry in an
  existing file; changes to existing ones are exempt), ask once in the question dialog whether to research best
  practices online first. Yes: research (official docs, web search), report the sources and what conflicts with the
  plan, then write. No: write.

## Local development and tools

- Set up once per clone: `mise install --locked`, `pnpm install --frozen-lockfile`, then `pnpm exec lefthook install`.
- Missing tool: if a needed tool is missing (also when a command fails with "not found"), tell the user, offer the
  installation and install only after agreement. No silent installs, no `sudo` without asking, no pipe-to-shell
  installers.
- Context hygiene: keep this file under about 200 lines and link to skills and docs for details. Personal notes go to
  the ignored `CLAUDE.local.md`. Project knowledge and open work go to the repository or to GitHub issues, local agent
  memory is for personal preferences only.
- Skills and plugins: keep the set small. `superpowers` is the base. Add further plugins only through a reviewed pull
  request, because every installed skill costs context.
- Process diagrams: [`docs/processes.md`](docs/processes.md); keep them current.

## Security

- Never use, print, store or commit real credentials, tokens or keys. Use placeholders in examples and tests.
- A secret was committed: tell the user, and stop if the pull request is ready. If it exists only in local commits,
  rewrite them and do not push it. While the pull request is draft, remove it by rewriting the commits, never by a
  follow-up commit. If it was pushed, it counts as leaked even after the rewrite, because GitHub can still serve the old
  commits: tell the user so the value is revoked.
- A failing secret scan is a stop sign: never bypass it, also not with `[ci skip]` or `--no-verify`.
- Hanging pipeline (pending, no runner, infrastructure error): stop and ask the user. Never disable a required check or
  any other protection to get past it.
- Push only as `git push [-u] [--force-with-lease] <remote> <branch>`; force only as `--force-with-lease` to your own
  feature branch while the pull request is draft. `.claude/settings.json` blocks the risky forms as a convenience;
  branch protection of `main` is the enforcement.
