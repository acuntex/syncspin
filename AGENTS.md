# syncspin

Sendspin protocol client and server library for Rust. It is **not** an official Sendspin
implementation and must never present itself as one; "Sendspin" is used only to describe the
protocol it speaks (see the spec's `TRADEMARKS.md`).

This file is for agents and contributors working in this repository.

Language: talk to users in German (another language on request); repository, issue, pull request and
commit text is English.

## Layout

| Path                      | Contents                                                                        |
| ------------------------- | ------------------------------------------------------------------------------- |
| `crates/syncspin-core/`   | Noise handshake, framing, messages, clock filter. No transport, no device code. |
| `crates/syncspin-client/` | Client session loop, `Sink` trait, event stream.                                |
| `crates/syncspin-server/` | Listener, one group, roles, streams, pairing and discovery (`0.2`).             |
| `examples/player-pipe/`   | Runnable reference player: PCM on stdout, status lines on stderr.               |
| `examples/server-demo/`   | Runnable reference server: approves one client and streams a tone.              |
| `examples/mdns-pair/`     | One-command mDNS smoke test: advertises, discovers, approves, streams, exits.   |
| `docs/`                   | Design, spec deviations, the testing handbook and the process diagrams.         |
| `scripts/`                | Role matrix, coverage, release and commit message checks.                       |
| `.claude/`                | Agent settings, skills, the reviewer agent and small hooks.                     |
| `tests/hooks/`            | Tests of the hooks and the commit message check.                                |
| `CLAUDE.md`               | Only points here; edit `AGENTS.md`.                                             |

`player-pipe` is the reference `Sink`: it shows the event loop, the identity file and the reconnect
policy without device code. `server-demo` is the reference host: it shows the approval gate, the
event loop and the push data plane, and holds no files. `mdns-pair` is the smoke test: both roles in
one process, two mDNS daemons, and a format-and-byte gate that decides the exit code.

**Layering rule:** `syncspin-core` never imports `syncspin-client` or `syncspin-server`, and it
never knows a transport. A dependency pointing from core towards a crate is a bug, not a shortcut.

## Commands

```sh
cargo test --workspace --locked
cargo test --workspace --features pairing-code,storage-file --locked
cargo test -p mdns-pair --features mdns --locked        # the flow behind mdns-pair's own feature
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo fmt --all -- --check
cargo package -p syncspin-core --locked                 # publishability, before a release
cargo package -p syncspin-server --locked               # once core and the client are on the registry
cargo check -p syncspin-core -p syncspin-client --all-features \
  --target armv7-unknown-linux-gnueabihf --locked       # the ARM guard, as CI runs it
cargo check -p syncspin-server --all-features \
  --target armv7-unknown-linux-gnueabihf --locked       # the same guard for the server, run it too
cargo check -p syncspin-client \
  --target armv7-unknown-linux-gnueabihf --locked       # the client with its default roles
cargo check -p syncspin-client --no-default-features \
  --target armv7-unknown-linux-gnueabihf --locked       # and with no role feature at all
scripts/check-roles.sh                                 # every role feature set: tests, docs, clippy
cargo zigbuild --target armv7-unknown-linux-gnueabihf  # once a dependency needs a C toolchain
cargo deny check                                       # licences, advisories, sources
(for t in tests/hooks/*.sh; do bash "$t" || exit 1; done) # hook tests
pnpm exec prettier --check .                           # formatting
scripts/coverage.sh                                    # coverage, all features, advisory
```

The ARMv7 build is the one that decides whether this library is usable where it is needed: it must
stay green. `zigbuild` needs `cargo-zigbuild` and a `zig` binary.

## Changes land through a pull request

`main` requires eleven checks (`lint`, `test`, `msrv`, `arm`, `deny`, `docs`, `secrets` and the four
`mutants` shards, `mutants (0)` to `mutants (3)`) and applies them to administrators as well, so a
direct push to `main` is rejected. No commit goes to `main` directly - not a one-line documentation
fix, not a runner label bump, not a commit whose checks you expect to pass.

```sh
git switch -c docs/<topic>
# commit on the branch, then
git push -u origin docs/<topic>
# open the pull request, let the eleven checks run, merge squashed
```

Wait for the checks before merging: a green run after the merge proves nothing was gated. A push
straight to `main` is the one mistake that leaves the gates decorative, which is why it is a rule
here rather than a preference.

## Autonomy: level 4 (approver) at most

Work at most up to the pull request. The maintainer reviews and merges.

- Never merge, never approve, never push to `main`, never change protection rules or settings of the repository.

## Plans

- Anything beyond a cheap fix gets a plan (`superpowers:writing-plans`) in `docs/superpowers/plans/` before code. A cheap
  fix is at most about 30 changed lines in one crate, with no change to public API, protocol behaviour or crypto.
- `docs/superpowers/` is ignored: plans and brainstorming notes are local and never committed. The issue and the pull
  request are the public record.

## Formats

- Commit message and pull request title: Conventional Commits, checked by `scripts/check-commit-msg.sh`.
- Create pull requests as draft and fill in `.github/pull_request_template.md`. Check CI until it finishes and fix
  failures under the review loop rules. When it is green, ask the user whether the pull request may leave draft. On no,
  it stays draft: ask what is missing, change it (review loop) and ask again once green. The maintainer merges
  (squash); set no reviewers.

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
- Say so when a requested change adds more complexity than it removes.

## Quality gates

- Test-driven development for code changes: write the test first and see it fail for the right reason (red), then
  write the minimum code that passes (green), then refactor. A bug fix starts with a failing test. In `crates/` follow
  the skill `superpowers:test-driven-development`; docs-only and harness-only changes do not need it.
- Before fixing a bug, a failing test or a red pipeline, find the cause with the skill
  `superpowers:systematic-debugging`.
- Run the quick checks of what you changed before every commit; CI runs the full set. Never claim red, green or a
  passed check without running it. Follow the skill `superpowers:verification-before-completion` before such a claim,
  before a commit and before a pull request leaves draft (every kind of change).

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

- Set up once per clone: `pnpm install --frozen-lockfile`, then `pnpm exec lefthook install`.
- Missing tool: if a needed tool is missing (also when a command fails with "not found"), tell the user, offer the
  installation and install only after agreement. No silent installs, no `sudo` without asking, no pipe-to-shell
  installers.
- Context hygiene: keep this file under about 200 lines and link to skills and docs for details. Personal notes go to
  the ignored `CLAUDE.local.md`. Project knowledge and open work go to the repository or to GitHub issues, local agent
  memory is for personal preferences only.
- Skills and plugins: keep the set small. `superpowers` is the base. Add further plugins only through a reviewed pull
  request, because every installed skill costs context.
- Process diagrams: `docs/processes.md`; keep them current.

## Security

- Never use, print, store or commit real credentials, tokens or keys. Use placeholders in examples and tests.
- A failing secret scan is a stop sign: never bypass it, also not with `[ci skip]` or `--no-verify`.
- Hanging pipeline (pending, no runner, infrastructure error): stop and ask the user. Never disable a required check or
  any other protection to get past it.
- Push only as `git push [-u] <remote> <branch>`; never force.

## Hard rules

- **No unencrypted path, ever.** A peer that does not complete the Noise handshake is refused.
  There is no plaintext fallback and no downgrade - not behind a flag, not in a test.
- **Never log key material or pairing records.** No static keys, no PSKs, no pairing blobs, no
  Noise handshake hashes - not at `trace`, not in `Debug` output, not in error strings.
- **The role feature defaults stay `player`, `controller`, `metadata`.**
  `artwork`, `visualizer`, `color` and `source` stay off unless a caller opts in, and only
  `syncspin-client` has role features: `player`, `controller` and `metadata` (on by default) and the
  tables `storage-file`, `pairing-code` (core/client/server), `discovery` and `mdns`
  (client/server). `artwork` is a role feature too (off by default: it holds images in memory and
  advertises nothing until the host configures a channel) and so is `color` (off by default); `visualizer`
  and `source` are not implemented. A set that turns a role off compiles other test files, so a change in the client
  runs `scripts/check-roles.sh` as well. `storage-file` is off in
  `syncspin-client` but on in `player-pipe`, so a workspace build enables it through feature
  unification; `pairing-code`, `discovery` and `mdns` are off unless requested. `mdns-pair` has its
  own `mdns` feature, which forwards to the client and server ones and is off by default: the flow
  is built only with `--features mdns`.
- **MSRV 1.89.** A dependency that demands more is pinned or replaced, not silently accepted; the
  `msrv` CI job is the gate.
- **Names and licence are fixed:** crates `syncspin-core`, `syncspin-client` and `syncspin-server`;
  licence `MIT OR Apache-2.0`. Renames break downstream consumers and the published crates.
- **The goal is fewer spec deviations over time.** A deviation is accepted only as a small
  tolerance that improves stability or compatibility with existing systems such as Music Assistant.
  Every other deviation is debt to pay down, and a change must not add one when conforming is
  feasible. A new entry in `docs/spec-deviations.md` carries that justification.
- **Spec deviations are documented** in `docs/spec-deviations.md` and covered by a test. Where
  Music Assistant and the spec disagree, the spec wins.
- **A capability claim is checked against the tree, not against memory.** The documents have drifted
  three times: a `wss` feature that never existed, a README pinned to a tag older than the features
  it described, and a server called "planned" after it shipped. When a change adds a capability,
  removes one, or finishes a milestone, read `README.md`, `docs/spec-deviations.md`,
  `docs/testing.md`, `SECURITY.md` and the doc comments for the sentences it just made false. Words
  to grep first: `planned`, `stub`, `publish = false`, `not implemented`, and any release version.
- **This repository is public.** No personal names, home-directory paths, device names, hostnames,
  IP addresses, account names or details of downstream or private projects may appear in code,
  comments, tests, commit messages or docs. When porting code from elsewhere, rewrite the comments
  instead of copying them. The account in a repository URL is a location, not an account name; it is
  the one permitted occurrence.
- Everything in this repository is English: code, comments, commits, docs. Conventional Commits,
  small verified steps.

## Tests

Tests are hermetic: no network, no audio device, no listener on a real port unless the suite binds
`127.0.0.1` explicitly and owns it. A fake server is preferred over a live Music Assistant.

## Relationship to downstream consumers

The crate is consumed by applications that add device-specific behaviour: audio output, hardware
controls, a local HTTP API. Those consumers depend on `syncspin-client` by path during development
and by a pinned git tag afterwards.

Consequences for changes here:

- A consumer's ARMv7 build against glibc 2.24 counts as a regression here when it breaks, even if
  the workspace tests pass.
- Key material and pairing records belong to the consumer. This crate never rotates a keypair on its
  own and never writes into a file it does not own.
- A consumer's behaviour must stay identical across internal refactorings; its behaviour tests
  (volume clamp, mute, platform integration) are part of the acceptance criteria for changes in
  `syncspin-client`.
