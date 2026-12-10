# Security policy

`syncspin` speaks an encrypted protocol, and it refuses a peer that does not complete the Noise
handshake. A weakness in that path is worth reporting privately, not in a public issue.

## Supported versions

Only 0.5.0, the latest release, is supported. `syncspin-core`, `syncspin-client` and `syncspin-server` are published
on crates.io, and the `v0.5.0` tag is the reference. Older releases, commits, forks and downstream
copies are not supported here.

## Reporting a vulnerability

Use GitHub's private reporting form:
[Report a vulnerability](https://github.com/acuntex/syncspin/security/advisories/new). The report
stays private until a fix is ready and a disclosure date is agreed.

Please include: what the weakness is, which crate and revision it affects, the smallest sequence
that shows it, and what an attacker gains. A working test is worth more than a description.

## What is in scope

- `syncspin-core`: the Noise `KKpsk2` handshake, the Sentinel key, framing and fragmentation,
  message parsing, the clock filter.
- `syncspin-client`: session state handling, role handling, reconnect, volume bounds, how key
  material and identity are passed in and kept.
- `syncspin-server`: the listener, the handshake as initiator, the approval gate, the pairing flows
  and the store they read, group and stream handling, and discovery.
- `examples/player-pipe`: identity handling and file permissions.
- `examples/server-demo`: the approval gate it demonstrates and the connection it admits.
- `examples/mdns-pair`: the discovery smoke test and the approval it demonstrates.

## What is out of scope

- An application that uses the crates: its audio pipeline, its device integration, its own
  configuration, its own HTTP surface.
- A Sendspin server's behaviour, including Music Assistant. Report those to the server's project.
- Anything that needs physical access to a device, or an attack that assumes the attacker already
  controls the host.
- The absence of a feature that is documented as missing, such as several groups per server, role
  versions beyond `@v1`, or `wss://`.

## The pairing PAKE

The CPace and wrapping layer behind the pairing code flows is written here rather than taken from a
crate, is pinned to the draft's vectors, and has not had an external review. It sits behind the
`pairing-code` feature and is off in the default build. A review is wanted: the
[review package](docs/cpace-review.md) records what it implements, what pins it and which questions
are open. A finding there is a security report like any other: use the
[private advisory form](https://github.com/acuntex/syncspin/security/advisories/new), not a public
issue.

## What must never be in a report

No private key, PSK, pairing record, identity file or Noise handshake hash. These are the values an
attacker would want, and a public advisory is permanent. Redact them:

- keep the shape, not the value: `key=<redacted, 32 bytes>`, `psk_id=0x1a2b…`;
- cut log excerpts to the lines before and after the suspicious one;
- replace a server address with `<server>` and a device name with `<device>`.

## What to expect

This is a small project without a security team: reports are handled on a best-effort basis, with
no response-time commitment and no bug bounty. You will get an answer that says whether the report
is accepted, and a credit in the advisory if you want one.

## Artwork images (client, `artwork` feature)

The artwork role holds image bytes a server pushes, and the announced `total_size` is a number the
server chooses. The client never sizes a buffer from it: a transfer announced as larger than
`ClientConfig::max_artwork_bytes` (8 MiB by default) is followed in a discard mode that counts bytes
and enforces the message sequence but buffers nothing, and bytes are appended only as they arrive.
The client's own state is one transfer in flight plus one pending image per channel, so
`5 * max_artwork_bytes`, about 40 MiB at the default, with buffer capacity up to about twice the
length of what it holds (pending images are shrunk before they are stored); a host that shows small
images lowers the limit. That figure does not cover events queued for the host: `Event::Artwork`
owns its image and sits in an unbounded queue until read, so a host that reads slowly while a
server keeps pushing images grows without a bound. A host must drain the event stream promptly.
Artwork binary messages are checked for length, flags and sequence as the specification requires,
and a violation closes the connection. The image bytes are handed to the host unparsed:
decoding them is the host's job, and a host should treat them as untrusted input to its decoder.
