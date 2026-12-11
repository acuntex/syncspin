//! A client that speaks the specification, used to drive the server's listener.
//!
//! The fake client is deliberately independent of the server's internals: it walks `client/init`,
//! `server/init`, both Noise handshake messages, `server/hello`, `client/hello` and
//! `server/activate` in the order `connection.md` and `messaging.md` define, and asserts what the
//! server must announce. The Noise half is `syncspin_core::noise::Responder`, the same type the
//! client crate uses, so the responder side is not written twice.
//!
//! The module is shared by the test binaries, so a helper one of them does not use is not dead
//! code.
#![allow(dead_code)]

use std::time::Duration;

pub use anyhow::{Context, Result, bail};
pub use base64::Engine as _;
pub use base64::engine::general_purpose::URL_SAFE_NO_PAD;
pub use futures_util::{SinkExt, StreamExt};
pub use syncspin_core::framing::{BINARY_MESSAGE_ID_JSON, Frame, decode_frame, encode_binary};
pub use syncspin_core::messages::{
    AUDIO_CHUNK_ID, AudioChunkHeader, ClientGoodbye, ClientHello, ClientInit, ClientState,
    ClientTime, DeviceInfo, GroupUpdate, Incoming, NoiseHandshake, PROTOCOL_VERSION, PlayerState,
    PlayerSupport, ServerActivate, ServerHello, ServerInit, ServerState, ServerTime, StreamStart,
    SupportedFormat, SupportedPairMethods, UnpairedAccess,
};
pub use syncspin_core::noise::{
    Identity, Responder, SENTINEL_PSK, SENTINEL_PSK_ID, Suite, TransportState,
};
pub use syncspin_server::{
    AudioFormat, DEFAULT_PATH, Event, EventStream, Server, ServerConfig, ServerHandle,
};
pub use tokio::net::TcpStream;
pub use tokio_tungstenite::tungstenite::Message;
pub use tokio_tungstenite::tungstenite::protocol::Role;
pub use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

/// How long a test waits for anything at all.
pub const TIMEOUT: Duration = Duration::from_secs(10);

/// How long the keepalive tests wait for the server's ping.
///
/// Generous on purpose: the ping is read on the real clock after `resume`, so this is only a ceiling
/// against a server that never pings, which fails the test instead of hanging.
pub const KEEPALIVE_WAIT: Duration = Duration::from_secs(60);

/// The name the fake client announces in `client/hello`.
pub const CLIENT_NAME: &str = "A fake client";

/// The name the test server is configured with.
pub const SERVER_NAME: &str = "A test server";

/// Starts a server that streams `format` and returns it with its event stream.
pub async fn start_with(format: AudioFormat) -> Result<(ServerHandle, u16, EventStream)> {
    start_with_config(ServerConfig {
        bind: "127.0.0.1:0".parse().expect("a literal address parses"),
        format,
        ..ServerConfig::new(SERVER_NAME, Identity::generate())
    })
    .await
}

/// Starts a server on the default test format.
pub async fn start() -> Result<(ServerHandle, u16, EventStream)> {
    start_with(AudioFormat::pcm(48_000, 2, 16)).await
}

/// Starts a server from a configuration and returns it with its event stream.
pub async fn start_with_config(config: ServerConfig) -> Result<(ServerHandle, u16, EventStream)> {
    let mut server = Server::start(config).await?;
    let port = server.local_addr().port();
    let events = server.events();
    Ok((server, port, events))
}

/// Waits for the next event, failing the test if none arrives.
pub async fn next_event(events: &mut EventStream) -> Event {
    match tokio::time::timeout(TIMEOUT, events.next()).await {
        Ok(Some(event)) => event,
        Ok(None) => panic!("the event stream ended"),
        Err(_) => panic!("no event within {TIMEOUT:?}"),
    }
}

/// Asserts that no event arrives within `within`.
pub async fn expect_no_event(events: &mut EventStream, within: Duration) {
    match tokio::time::timeout(within, events.next()).await {
        Err(_) => {}
        Ok(Some(event)) => panic!("expected no event, got {event:?}"),
        Ok(None) => panic!("the event stream ended"),
    }
}

/// The `client/init` text of a conformant client.
pub fn init_text(client_id: &str, version: u32, suite: &str) -> String {
    serde_json::to_string(&Incoming::ClientInit(ClientInit {
        client_id: client_id.to_owned(),
        version,
        suite: suite.to_owned(),
    }))
    .expect("a client/init encodes")
}

/// The `pcm` format the test server streams and the fake client plays.
pub fn pcm_format() -> SupportedFormat {
    SupportedFormat {
        codec: "pcm".to_owned(),
        channels: 2,
        sample_rate: 48_000,
        bit_depth: 16,
    }
}

/// The `client/hello` of a player that offers the three roles the server serves.
pub fn client_hello() -> Incoming {
    client_hello_with_formats(vec![pcm_format()])
}

/// The `client/hello` of a client that plays `formats`.
pub fn client_hello_with_formats(formats: Vec<SupportedFormat>) -> Incoming {
    client_hello_with(formats, 1 << 20)
}

/// The `client/hello` of a player with a chosen `buffer_capacity`.
///
/// The capacity is the framed byte count a member may have outstanding: the 13-byte header plus
/// the payload of every chunk the server has started but not seen played out.
pub fn client_hello_with_capacity(buffer_capacity: u64) -> Incoming {
    client_hello_with(vec![pcm_format()], buffer_capacity)
}

/// The `client/hello` of a client that plays `formats` and holds `buffer_capacity` bytes.
fn client_hello_with(formats: Vec<SupportedFormat>, buffer_capacity: u64) -> Incoming {
    Incoming::ClientHello(ClientHello {
        name: CLIENT_NAME.to_owned(),
        device_info: Some(DeviceInfo {
            product_name: Some("Fake product".to_owned()),
            manufacturer: None,
            software_version: None,
            mac_address: None,
        }),
        supported_roles: vec![
            "player@v1".to_owned(),
            "controller@v1".to_owned(),
            "metadata@v1".to_owned(),
        ],
        player_support: Some(PlayerSupport {
            supported_formats: formats,
            buffer_capacity,
        }),
        supported_pair_methods: SupportedPairMethods::default(),
        unpaired_access: UnpairedAccess { enabled: true },
        visualizer_support: None,
    })
}

/// The `client/state` a client reports for its player role.
///
/// The specification requires it after the player role becomes active and before the server may
/// announce a stream, so every test that expects audio sends it.
pub fn player_state(available: bool, volume: u8, muted: bool) -> Incoming {
    player_state_with_timing(available, volume, muted, 100, 0)
}

/// The `client/state` a client reports for its player role with its own timing.
///
/// `min_buffer_ms` is the startup lead the server derives its group lead from, and
/// `output_delay_ms` is the delay beyond the audio port the client compensates for.
pub fn player_state_with_timing(
    available: bool,
    volume: u8,
    muted: bool,
    min_buffer_ms: u32,
    output_delay_ms: u32,
) -> Incoming {
    Incoming::ClientState(ClientState {
        available,
        player: Some(PlayerState {
            volume: Some(volume),
            muted: Some(muted),
            output_delay_ms,
            required_lead_time_ms: 200,
            min_buffer_ms,
            supported_commands: vec!["volume".to_owned(), "mute".to_owned()],
            format: None,
        }),
        ..Default::default()
    })
}

/// One message the fake client received after the handshake.
#[derive(Debug)]
pub enum Received {
    /// One JSON control message.
    Json(Box<Incoming>),
    /// One audio chunk, with its header and the encoded bytes that follow it.
    Audio(AudioChunkHeader, Vec<u8>),
}

/// A spec-speaking Sendspin client.
pub struct FakeClient {
    pub identity: Identity,
    pub socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
    pub noise: Option<TransportState>,
    pub server_name: Option<String>,
}

impl FakeClient {
    /// Opens the upgrade against `path` on the server at `port`.
    pub async fn connect_at(port: u16, path: &str) -> Result<FakeClient> {
        let url = format!("ws://127.0.0.1:{port}{path}");
        let (socket, _response) = tokio::time::timeout(TIMEOUT, connect_async(&url))
            .await
            .with_context(|| format!("the server did not answer the upgrade at {url}"))??;
        Ok(FakeClient {
            identity: Identity::generate(),
            socket,
            noise: None,
            server_name: None,
        })
    }

    /// Opens the upgrade against the configured endpoint path.
    pub async fn connect(port: u16) -> Result<FakeClient> {
        FakeClient::connect_at(port, DEFAULT_PATH).await
    }

    /// Reads the next frame, failing the test if the server stays silent.
    pub async fn next_message(&mut self) -> Result<Option<Message>> {
        match tokio::time::timeout(TIMEOUT, self.socket.next()).await {
            Ok(message) => Ok(message.transpose()?),
            Err(_) => bail!("the server sent nothing within {TIMEOUT:?}"),
        }
    }

    pub async fn send_text(&mut self, text: &str) -> Result<()> {
        self.socket.send(Message::text(text)).await?;
        Ok(())
    }

    /// Reads the next cleartext JSON text frame.
    pub async fn read_text(&mut self) -> Result<String> {
        loop {
            match self.next_message().await? {
                Some(Message::Text(text)) => return Ok(text.as_str().to_owned()),
                Some(Message::Binary(_))
                | Some(Message::Ping(_))
                | Some(Message::Pong(_))
                | Some(Message::Frame(_)) => continue,
                Some(Message::Close(_)) | None => bail!("the server closed the connection"),
            }
        }
    }

    /// Reads the next JSON message of the Noise transport.
    pub async fn read_json(&mut self) -> Result<String> {
        loop {
            match self.next_message().await? {
                Some(Message::Text(_)) => {
                    bail!("cleartext text after the Noise transport is a protocol error")
                }
                Some(Message::Binary(ciphertext)) => {
                    let plaintext = self.decrypt(&ciphertext)?;
                    match plaintext.first() {
                        Some(&BINARY_MESSAGE_ID_JSON) => {
                            return String::from_utf8(plaintext[1..].to_vec())
                                .context("the decrypted JSON is not valid UTF-8");
                        }
                        Some(_) => continue,
                        None => bail!("an empty Noise plaintext is a protocol error"),
                    }
                }
                Some(Message::Ping(_)) | Some(Message::Pong(_)) | Some(Message::Frame(_)) => {
                    continue;
                }
                Some(Message::Close(_)) | None => bail!("the server closed the connection"),
            }
        }
    }

    /// Encrypts and sends one control message.
    pub async fn send_json(&mut self, message: &Incoming) -> Result<()> {
        let text = serde_json::to_string(message)?;
        self.send_raw_json(&text).await
    }

    /// Encrypts and sends one JSON body, including a type this revision does not have.
    pub async fn send_raw_json(&mut self, text: &str) -> Result<()> {
        let plaintext = encode_binary(BINARY_MESSAGE_ID_JSON, text.as_bytes());
        let ciphertext = self
            .noise
            .as_mut()
            .expect("the handshake finished before a control message")
            .encrypt(&plaintext)?;
        self.socket.send(Message::binary(ciphertext)).await?;
        Ok(())
    }

    /// Sends `client/init` and reads `server/init` and Noise message 1.
    ///
    /// The server must send both without waiting in between, so nothing is sent after
    /// `client/init`. The returned responder has the Sentinel key set, which is the key the
    /// metadata announced, unless the announced key is another one; the caller can replace it.
    pub async fn begin_handshake(&mut self, suite: Suite) -> Result<Responder> {
        let init = init_text(
            &self.identity.public_base64(),
            PROTOCOL_VERSION,
            suite.wire_name(),
        );
        self.send_text(&init).await?;

        let server_init_text = self.read_text().await?;
        match Incoming::parse(&server_init_text)? {
            // `Responder::new` below reads and validates the `server_id` from the prologue, so a
            // server that names a key that is not one fails the handshake rather than this check.
            Some(Incoming::ServerInit(ServerInit { version, .. })) => {
                assert_eq!(version, PROTOCOL_VERSION, "the server speaks this revision");
            }
            other => bail!("expected server/init, got {other:?}"),
        }

        let message_1_text = self.read_text().await?;
        let message_1 = match Incoming::parse(&message_1_text)? {
            Some(Incoming::NoiseHandshake(NoiseHandshake { data })) => URL_SAFE_NO_PAD
                .decode(&data)
                .context("noise/handshake data is not unpadded base64url")?,
            other => bail!("expected noise/handshake message 1, got {other:?}"),
        };

        let mut prologue = init.into_bytes();
        prologue.extend_from_slice(server_init_text.as_bytes());
        let mut responder = Responder::new(&self.identity, &prologue)?;
        let metadata = responder.read_message(&message_1)?;
        let announcement: serde_json::Value = serde_json::from_slice(&metadata)
            .context("the Noise handshake metadata is not a JSON object")?;
        assert_eq!(
            announcement["psk_id"].as_str(),
            Some(SENTINEL_PSK_ID),
            "an unpaired server announces the Sentinel key"
        );
        assert_eq!(announcement["psk_category"].as_str(), Some("sn"));
        responder.set_psk(&SENTINEL_PSK)?;
        Ok(responder)
    }

    /// Sends `client/init`, reads message 1 and answers with message 2 under `psk`.
    ///
    /// The announcement is not asserted here; a caller that expects a private key checks the
    /// `psk_id` and `psk_category` it reads from `begin_handshake_any`.
    pub async fn handshake_with_psk(&mut self, suite: Suite, psk: &[u8; 32]) -> Result<String> {
        let (mut responder, announcement) = self.begin_handshake_any(suite).await?;
        responder.set_psk(psk)?;
        self.finish_handshake(responder).await?;
        Ok(announcement)
    }

    /// Sends `client/init` and reads message 1 without assuming the announced key.
    pub async fn begin_handshake_any(&mut self, suite: Suite) -> Result<(Responder, String)> {
        let init = init_text(
            &self.identity.public_base64(),
            PROTOCOL_VERSION,
            suite.wire_name(),
        );
        self.send_text(&init).await?;
        let server_init_text = self.read_text().await?;
        let message_1_text = self.read_text().await?;
        let message_1 = match Incoming::parse(&message_1_text)? {
            Some(Incoming::NoiseHandshake(NoiseHandshake { data })) => URL_SAFE_NO_PAD
                .decode(&data)
                .context("noise/handshake data is not unpadded base64url")?,
            other => bail!("expected noise/handshake message 1, got {other:?}"),
        };
        let mut prologue = init.into_bytes();
        prologue.extend_from_slice(server_init_text.as_bytes());
        let mut responder = Responder::new(&self.identity, &prologue)?;
        let metadata = responder.read_message(&message_1)?;
        let category = serde_json::from_slice::<serde_json::Value>(&metadata)
            .context("the Noise handshake metadata is not a JSON object")?
            .get("psk_category")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned();
        Ok((responder, category))
    }

    /// Writes Noise message 2 and reads `server/hello`.
    pub async fn finish_handshake(&mut self, mut responder: Responder) -> Result<()> {
        let message_2 = responder.write_message()?;
        let message_2 = Incoming::NoiseHandshake(NoiseHandshake {
            data: URL_SAFE_NO_PAD.encode(&message_2),
        });
        self.send_text(&serde_json::to_string(&message_2)?).await?;
        self.noise = Some(responder.into_transport()?);

        match Incoming::parse(&self.read_json().await?)? {
            Some(Incoming::ServerHello(ServerHello { name, .. })) => {
                self.server_name = Some(name);
            }
            other => bail!("expected server/hello, got {other:?}"),
        }
        Ok(())
    }

    /// Runs the whole handshake up to and including `server/hello`.
    pub async fn handshake(&mut self, suite: Suite) -> Result<()> {
        let responder = self.begin_handshake(suite).await?;
        self.finish_handshake(responder).await
    }

    /// Sends `client/hello` and returns the first `server/activate`.
    pub async fn activate(&mut self) -> Result<ServerActivate> {
        self.activate_with(client_hello()).await
    }

    /// Sends `hello` and returns the first `server/activate`.
    pub async fn activate_with(&mut self, hello: Incoming) -> Result<ServerActivate> {
        self.send_json(&hello).await?;
        match Incoming::parse(&self.read_json().await?)? {
            Some(Incoming::ServerActivate(activate)) => Ok(activate),
            other => bail!("expected server/activate, got {other:?}"),
        }
    }

    /// Connects, is activated as an unapproved client, requests approval and reports its state.
    ///
    /// The host has to approve an unpaired client, so every test that expects roles or audio goes
    /// through here: the first activation must be empty, the second carries the roles.
    pub async fn connect_and_activate(
        &mut self,
        server: &ServerHandle,
        suite: Suite,
    ) -> Result<ServerActivate> {
        self.connect_and_activate_with(server, suite, client_hello())
            .await
    }

    /// Connects and activates with a chosen `client/hello`, then reports the player state.
    ///
    /// The hello carries the player's formats and buffer capacity, so a test that needs a narrow
    /// capacity or a role the server withholds uses this instead of [`Self::connect_and_activate`].
    pub async fn connect_and_activate_with(
        &mut self,
        server: &ServerHandle,
        suite: Suite,
        hello: Incoming,
    ) -> Result<ServerActivate> {
        self.handshake(suite).await?;
        let first = self.activate_with(hello).await?;
        assert!(
            first.active_roles.unwrap_or_default().is_empty(),
            "an unapproved client must not be activated with roles"
        );
        server.approve(&self.identity.public_base64()).await?;
        let activate = self
            .read_activate(|activities| {
                assert!(
                    activities.is_empty(),
                    "an approval activates roles without declaring an activity"
                );
                true
            })
            .await?;
        self.send_json(&player_state(true, 100, false)).await?;
        Ok(activate)
    }

    /// Sends `client/goodbye` and waits for the server to close.
    pub async fn goodbye(&mut self, reason: &str) -> Result<()> {
        self.send_json(&Incoming::ClientGoodbye(ClientGoodbye {
            reason: reason.to_owned(),
        }))
        .await?;
        self.expect_closed().await
    }

    /// Sends a WebSocket close frame.
    pub async fn close(&mut self) -> Result<()> {
        self.socket.send(Message::Close(None)).await?;
        Ok(())
    }

    /// Waits for the server to close the connection.
    ///
    /// Role state and group updates may still be in flight when a client leaves, so anything other
    /// than the close is skipped.
    pub async fn expect_closed(&mut self) -> Result<()> {
        loop {
            match tokio::time::timeout(TIMEOUT, self.socket.next()).await {
                Err(_) => bail!("the server kept the connection open"),
                Ok(None) | Ok(Some(Err(_))) | Ok(Some(Ok(Message::Close(_)))) => return Ok(()),
                Ok(Some(Ok(_))) => continue,
            }
        }
    }

    /// Reads the next transport-mode message, JSON or audio.
    pub async fn next_received(&mut self) -> Result<Received> {
        loop {
            match self.next_message().await? {
                Some(Message::Text(_)) => {
                    bail!("cleartext text after the Noise transport is a protocol error")
                }
                Some(Message::Binary(ciphertext)) => {
                    let plaintext = self.decrypt(&ciphertext)?;
                    match decode_frame(&plaintext)? {
                        Frame::Json(text) => {
                            let message = Incoming::parse(text)?.context(
                                "the server sent a message type this revision does not have",
                            )?;
                            return Ok(Received::Json(Box::new(message)));
                        }
                        Frame::Binary {
                            id: AUDIO_CHUNK_ID, ..
                        } => {
                            let (header, audio) = AudioChunkHeader::parse(&plaintext)?;
                            return Ok(Received::Audio(header, audio.to_vec()));
                        }
                        Frame::Binary { .. } => continue,
                    }
                }
                Some(Message::Ping(_)) | Some(Message::Pong(_)) | Some(Message::Frame(_)) => {
                    continue;
                }
                Some(Message::Close(_)) | None => bail!("the server closed the connection"),
            }
        }
    }

    /// Reads messages until one satisfies `want`.
    ///
    /// Audio is skipped, so a test can pick the control message it is about out of the stream.
    pub async fn read_until<T>(
        &mut self,
        mut want: impl FnMut(Incoming) -> Option<T>,
    ) -> Result<T> {
        loop {
            if let Received::Json(message) = self.next_received().await?
                && let Some(value) = want(*message)
            {
                return Ok(value);
            }
        }
    }

    /// Reads the next audio chunk.
    pub async fn read_audio(&mut self) -> Result<(AudioChunkHeader, Vec<u8>)> {
        loop {
            match self.next_received().await? {
                Received::Audio(header, audio) => return Ok((header, audio)),
                Received::Json(_) => continue,
            }
        }
    }

    /// Reads the next `server/state`.
    pub async fn read_state(&mut self) -> Result<ServerState> {
        self.read_until(|message| match message {
            Incoming::ServerState(state) => Some(state),
            _ => None,
        })
        .await
    }

    /// Reads the next `stream/start`.
    pub async fn read_stream_start(&mut self) -> Result<StreamStart> {
        self.read_until(|message| match message {
            Incoming::StreamStart(start) => Some(start),
            _ => None,
        })
        .await
    }

    /// Sends one `client/time` and returns the `server/time` reply.
    pub async fn round_trip_time(&mut self, client_transmitted: i64) -> Result<ServerTime> {
        self.send_json(&Incoming::ClientTime(ClientTime { client_transmitted }))
            .await?;
        self.read_until(|message| match message {
            Incoming::ServerTime(time) => Some(time),
            _ => None,
        })
        .await
    }

    /// Waits until the group has handled every message this connection sent before the call.
    ///
    /// The server answers a `client/time` request after the frames that arrived before it on the
    /// same connection: a `client/state` report is in the group, and a trigger `stream/start` has
    /// reported its send (an in-place start is a plain message and reports nothing). `marker` is
    /// echoed by the reply, so a reply to another request cannot pass for this barrier. Audio and
    /// other control messages that arrive first are skipped, so a test that expects one of them
    /// must read it before the barrier.
    pub async fn barrier(&mut self, marker: i64) -> Result<()> {
        let reply = self.round_trip_time(marker).await?;
        assert_eq!(
            reply.client_transmitted, marker,
            "the barrier's reply echoes its own request"
        );
        Ok(())
    }

    /// Returns the server's clock at the transmission of a fresh `server/time` reply.
    ///
    /// The reply's `server_transmitted` is the instant the answer left the server, so a stamp
    /// taken shortly before it lies a little earlier. A test that compares a stamp with it allows
    /// for that transit instead of assuming two clocks.
    pub async fn server_time(&mut self) -> Result<i64> {
        let reply = self.round_trip_time(0).await?;
        assert_eq!(
            reply.client_transmitted, 0,
            "the clock reading's reply echoes its own request"
        );
        Ok(reply.server_transmitted)
    }

    /// Waits for the server's keepalive ping and returns its payload, with the automatic pong
    /// dropped.
    ///
    /// Reading the ping makes tungstenite queue the pong it answers with automatically, and both the
    /// next read and the next write on the socket would flush it. The socket is therefore re-wrapped
    /// in a fresh WebSocket whose queue is empty, so the ping stays unanswered until the test sends a
    /// pong, a normal frame, or nothing at all.
    pub async fn wait_for_ping(mut self) -> Result<(Self, Vec<u8>)> {
        let payload = loop {
            match tokio::time::timeout(KEEPALIVE_WAIT, self.socket.next()).await {
                Err(_) => bail!("the server sent no ping within {KEEPALIVE_WAIT:?}"),
                Ok(Some(Ok(Message::Ping(payload)))) => break payload.to_vec(),
                Ok(Some(Ok(_))) => continue,
                Ok(Some(Err(_))) | Ok(None) => {
                    bail!("the server closed the connection before pinging")
                }
            }
        };
        let raw = self.socket.into_inner();
        self.socket = WebSocketStream::from_raw_socket(raw, Role::Client, None).await;
        Ok((self, payload))
    }

    /// Sends one WebSocket ping with `payload`.
    pub async fn send_ping(&mut self, payload: &[u8]) -> Result<()> {
        self.socket
            .send(Message::Ping(payload.to_vec().into()))
            .await?;
        Ok(())
    }

    /// Sends one WebSocket pong, echoing the ping payload.
    pub async fn send_pong(&mut self, payload: &[u8]) -> Result<()> {
        self.socket
            .send(Message::Pong(payload.to_vec().into()))
            .await?;
        Ok(())
    }

    /// Holds the connection open while answering nothing, so the server sees the silence of a
    /// half-open link.
    ///
    /// The automatic pong is already gone (see [`FakeClient::wait_for_ping`]); this loop reads and
    /// discards whatever the server sends until it closes, so the socket stays open while no frame
    /// leaves this side.
    pub async fn hold_unanswered_ping(mut self) -> Result<()> {
        loop {
            match self.socket.next().await {
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => return Ok(()),
                Some(Ok(_)) => {}
            }
        }
    }

    /// Reads the next `group/update`.
    pub async fn read_group_update(&mut self) -> Result<GroupUpdate> {
        self.read_until(|message| match message {
            Incoming::GroupUpdate(update) => Some(update),
            _ => None,
        })
        .await
    }

    /// Reads the next `server/activate` whose activities satisfy `want`.
    pub async fn read_activate(
        &mut self,
        want: impl Fn(&[String]) -> bool,
    ) -> Result<ServerActivate> {
        self.read_until(|message| match message {
            Incoming::ServerActivate(activate) if want(&activate.activities) => Some(activate),
            _ => None,
        })
        .await
    }

    /// Reads messages until `want` selects one, failing when a `pair/abort` arrives first.
    ///
    /// An abort ends the search with an error, so a test cannot hang on a server that refused the
    /// attempt; every other message the test does not want is skipped like audio.
    pub async fn read_pairing<T>(
        &mut self,
        mut want: impl FnMut(Incoming) -> Option<T>,
    ) -> Result<T> {
        loop {
            if let Received::Json(message) = self.next_received().await? {
                if let Incoming::PairAbort(abort) = &*message {
                    bail!("the server aborted the pairing: {}", abort.reason);
                }
                if let Some(value) = want(*message) {
                    return Ok(value);
                }
            }
        }
    }

    /// Fails when an audio chunk arrives within `within`.
    pub async fn expect_no_audio(&mut self, within: Duration) -> Result<()> {
        let outcome = tokio::time::timeout(within, async {
            loop {
                match self.next_received().await? {
                    Received::Audio(..) => bail!("a member that may not play received audio"),
                    Received::Json(_) => continue,
                }
            }
        })
        .await;
        match outcome {
            Err(_) => Ok(()),
            Ok(result) => result,
        }
    }

    /// Fails when a `server/state` arrives within `within`.
    pub async fn expect_no_state(&mut self, within: Duration) -> Result<()> {
        match tokio::time::timeout(within, self.read_state()).await {
            Err(_) => Ok(()),
            Ok(Ok(state)) => bail!("expected no server/state, got {state:?}"),
            Ok(Err(error)) => Err(error),
        }
    }

    /// Fails when a stream message or audio arrives within `within`.
    pub async fn expect_no_stream(&mut self, within: Duration) -> Result<()> {
        let outcome = tokio::time::timeout(within, async {
            loop {
                match self.next_received().await? {
                    Received::Audio(..) => bail!("a client without the player role received audio"),
                    Received::Json(message)
                        if matches!(
                            *message,
                            Incoming::StreamStart(_)
                                | Incoming::StreamClear(_)
                                | Incoming::StreamEnd(_)
                        ) =>
                    {
                        bail!("a client without the player role received a stream message")
                    }
                    Received::Json(_) => continue,
                }
            }
        })
        .await;
        match outcome {
            Err(_) => Ok(()),
            Ok(result) => result,
        }
    }

    /// Decrypts one transport message.
    pub fn decrypt(&mut self, ciphertext: &[u8]) -> Result<Vec<u8>> {
        self.noise
            .as_mut()
            .expect("the handshake finished before a transport message")
            .decrypt(ciphertext)
    }
}
