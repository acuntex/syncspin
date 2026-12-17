# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
Sections are generated from Conventional Commits with [git-cliff](cliff.toml).

## [0.7.1] - 2026-12-17

### Fixed

- **client:** Tell the sink about skipped audio (#134)

## [0.7.0] - 2026-12-11

### Added

- **core:** Add the visualizer wire types

- **client:** Negotiate the visualizer role

- **client:** Deliver visualizer streams as events

- **client:** Map visualizer timestamps to local time

### Fixed

- **core:** Read spectrum bins with as_chunks

- **client:** Build has_state_object without early returns

## [0.6.0] - 2026-12-10

### Added

- **server:** Derive send-ahead from reported timing and enforce buffer capacity (#69)

- Player, controller, metadata, artwork and color role features (#72)

- **examples:** Let server-demo revoke its approval after a delay (#73)

- Add an AI code factory for OpenCode and Claude Code (#74)

- **examples:** Let server-demo report a track without a player role (#75)

- **factory:** Support the OpenCode 2.x command shape (#78)

- **factory:** Start, resume and follow a run from an OpenCode client (#79)

- **factory:** Make a run proportionate to the size of its task (#80)

- **factory:** Add a minimal factory-supervisor agent (#81)

### Changed

- **client:** Drop two per-chunk copies on the audio path (#68)

### Fixed

- **deps:** Update cargo non-major (#71)

- **scripts:** Isolate factory runs from user-level MCP servers and name failure causes (#76)

- **scripts:** Keep the factory's permission rules out of interactive sessions (#77)

- **deps:** Update snow to 0.10.3, raise the MSRV to 1.89, move to edition 2024 (#83)

- **server:** End the player stream before an activation drops it (#118)

- **server:** Hold playback activations while a pairing attempt runs (#122)

- **server:** Re-handshake before a code pairing of a paired client (#123)

## [0.5.0] - 2026-11-18

### Added

- **client:** the client owns playout scheduling: a bounded queue keyed by server timestamp (the advertised `buffer_capacity`, counted in write-time bytes), `Event::LateAudio`, and a lead that covers the sink's pre-port delay.
- **client:** `Sink::pre_port_delay`, which separates the delay before the audio port from `Sink::output_delay`; the reported `required_lead_time_ms` is at least that value.
- **client:** `ClientConfig::output_delay_control` and `Event::OutputDelay`: with the switch set, the client advertises `set_output_delay`, and `ControlHandle::output_delay_applied` re-reads the sink and reports the applied value at once.
- **client:** `AudioFormat::pcm` and `DiscoveredServer::reachable_endpoint`.
- **core:** an `endpoint` module with the `path-absolute` and loopback rules `connection.md` puts on an advertised endpoint, shared by both roles.
- **examples:** `mdns-pair`, a one-command mDNS smoke test that advertises, browses, approves, streams and tears down on one host.

### Changed

- **Breaking:** `Sink::write` means "write this frame now". The client calls it at the frame's pre-port write time and drops a frame more than 10 ms late (reported as `LateAudio`) instead of advancing it. A sink that scheduled internally must write on call; the signature is unchanged.
- **Breaking:** `ClientConfig` gains `output_delay_control`; a full `ClientConfig { .. }` literal needs the field, while `ClientConfig::new` and `with_output_delay_control` keep working.
- Discovered records now exclude loopback and unspecified addresses and require an RFC 3986 `path-absolute` path, as `connection.md` asks. A consumer that used a loopback record to exercise discovery therefore gets no endpoint.
- The server reports `ClientLeft` when a connection's first activation fails, so a host's count of live connections stays right.
- A `set_output_delay` above 5000 ms is capped to 5000 instead of closing the connection, the same tolerance deviation 12 records for volume.

### Fixed

- `docs/spec-deviations.md` #8, #10 and #17 now describe what the code does; #20 records the missing drift correction; #21 records the output-delay cap; the 10 ms late tolerance is named as this crate's choice.

### Notes

- The multicast path of `mdns-pair` is not run in CI; its unit tests, including a loopback test of the approval by static key, are.

## [0.4.0] - 2026-11-18

### Added

- **core:** `PskOutcome` and `Initiator::read_message_with_sentinel`, so an initiator can retry a failed Noise message 2 under the Sentinel key.
- **server:** a client whose pairing record did not seal the handshake is admitted as an unpaired session, reported once per connection as `Event::CredentialMismatch`, and held at no roles until it re-pairs; `approve` and `unpair` are refused on that session while the record exists.
- **client:** `ControlHandle::seek` and `seek_relative`, and `PlaybackState::seek_max_ms`, for controller scrubbing bounded by the server's advertised range.
- **client:** `ControlHandle::set_unpaired_access` changes the setting on a live connection: turning it off closes a relying unpaired session with `client/goodbye` `pairing_required`, turning it on closes an unpaired session with `restart` so the next `client/hello` advertises the value.
- **client:** `Sink::discard_from`, a provided method defaulting to `flush`, so a `stream/clear` carrying `from_timestamp` can keep the audio before the cut.
- **client:** `Sink::output_delay` (the former `latency`), which reports only delay after the audio port, and `ClientConfig::required_lead_time_ms` / `min_buffer_ms` for the host's start-up lead and an optional buffer pin.
- **client:** when `min_buffer_ms` is not pinned, the client derives it from the arrival-delay distribution of `send_ahead`, reports changes in `client/state`, and starts from 250 ms.
- **examples:** `player-pipe --pairing-required`, which refuses an unpaired activation at the client.

### Changed

- `Event` is now `#[non_exhaustive]` and gains `CredentialMismatch`; a downstream exhaustive `match` needs a wildcard arm.
- `ControllerState` gains `seek_max_ms`, one 0.x break for struct literals; `PlaybackState` gains the same field additively because it is `#[non_exhaustive]`.
- `ServerHandle::approve` and `unpair` write the registry only after the session confirms, so a failed call leaves the approval and the record as they were.
- Sessions register before `ClientConnected`, so a host reacting to an event can reach the live connection.
- `snow` is pinned `=0.10.0`: the Sentinel retry relies on its error-path checkpoint, and a bump waits for the core test that re-verifies it.
- `Sink::latency` is removed in favour of `Sink::output_delay`; every in-tree sink and example is renamed, and downstream sinks need the same one-line edit.
- `ClientConfig` gains `required_lead_time_ms` and `min_buffer_ms`; `..Default` constructors keep working, full struct literals need both fields.
- Mutation testing runs on every pull request in four core shards, in addition to the weekly schedule; it reports but is not a required check.

### Notes

- Against Music Assistant 2.11 a seek restarts the item with `stream/end` + `stream/start`, so `Sink::discard_from` stays unused there; it applies to a server that sends `stream/clear` with `from_timestamp`.
- The Sentinel fallback's manual device check has not been performed; it needs a host that keeps server-side pairing records.

## [0.3.1] - 2026-11-16

### Fixed

- The README published on crates.io still named 0.2 and told readers to depend on `syncspin-client = "0.2"`,
  which resolves to the release that cannot talk to Music Assistant. The page now names 0.3.1, and
  `scripts/release.sh` refuses to prepare a release whose README does not carry the full version

## [0.3.0] - 2026-11-16

### Added

- **client:** Refuse an activation the matched PSK does not allow (#33)

- Keep a silent session alive with a WebSocket keepalive on both sides (#38)

### Fixed

- Interoperate with a foreign group id and fall back across addresses (#26)

- **core:** Harden the CPace layer after review (#32)

- **server:** Wait for the clock estimate instead of the writer's luck (#35)

- **client:** Use a clock reply that arrives after the per-message timeout (#39)

## [0.2.0] - 2026-11-16

### Added

- **core:** Both cipher suites — `25519_ChaChaPoly_SHA256` and `25519_AESGCM_SHA256`, chosen by the
  suite the peer announces, with no downgrade
- **core:** The Noise initiator, so the server no longer copies the test harness
- **core:** `group/update` and `server/error`
- **server:** Listener, handshake and activation over both suites
- **server:** Roles and a stream: `StreamWriter`, player/controller/metadata, format gate
- **server:** One group with several clients, per-client clock, group volume
- **server:** Pairing as the server — token, static and dynamic codes — and the approval gate
- **client:** Advertising and inbound connections behind `discovery`
- **examples:** `server-demo`, a host that streams a tone to a connected player

### Changed

- **client:** `group/update` is the authoritative playback state; `server/error` reaches the host as an event
- **client:** A second inbound server is refused with `client/goodbye` reason `concurrent_attempt`

### Fixed

- **server:** Published on crates.io together with core and the client

## [0.1.2] - 2026-11-16

### Fixed

- **docs:** Stop naming a release version in the README, so a published package cannot advertise the previous one

## [0.1.1] - 2026-11-15

### Added

- **client:** Expose the pairing token and say goodbye

### Fixed

- **client:** Bound the goodbye and observe shutdown while connecting

## [0.1.0] - 2026-11-15

### Added

- **core:** Port the Noise KKpsk2 layer

- **core:** Add protocol messages and binary framing

- **core:** Port the clock filter

- **client:** Add the guest session with a sink trait

- **examples:** Add the pipe player

- **client:** Add controls, the volume clamp and reconnect

- **client:** Let a host observe stream lifecycle and own the volume policy

- **client:** Let the host report its own level and identity

- Pairing for the client (#8)

### Fixed

- Make the crates packageable and tighten the gate config

- **ci:** Correct the Renovate rule and tighten the gates

- **ci:** Install gitleaks from the release tarball

- **core:** Pin the Noise security properties in tests

- **core:** Name the clock thresholds and pin the estimate quality

- **core:** Separate unknown types from malformed ones

- **examples:** Make the pipe player honest about its identity and limits

- **client:** Honour stream lifecycle and complete the player state

- **client:** Send the clock burst sequentially

- **client:** Bound the volume and own the reconnect loop

- **client:** Treat the bare player role in stream/end as ours
