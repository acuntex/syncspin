//! The visualizer role on a headless client: what it advertises and requests, and how the
//! server's streams and frames reach the host.

#![cfg(feature = "visualizer")]

#[path = "fake_server.rs"]
mod fake_server;

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use fake_server::{FakeServer, ServerOptions};
use syncspin_client::{
    ClientConfig, ClientHandle, Event, EventStream, Identity, SpectrumScale, VisualizerConfig,
    VisualizerData, VisualizerFrame, VisualizerSpectrum, connect_headless,
};
use syncspin_core::messages::{VisualizerState, VisualizerSupport};

const SPECTRUM: VisualizerSpectrum = VisualizerSpectrum {
    n_disp_bins: 4,
    scale: SpectrumScale::Mel,
    f_min: 40,
    f_max: 16_000,
};

fn requested() -> VisualizerConfig {
    VisualizerConfig {
        beat: true,
        loudness: true,
        spectrum: Some(SPECTRUM),
        ..VisualizerConfig::default()
    }
}

fn options(roles: &[&str]) -> ServerOptions {
    ServerOptions {
        active_roles: roles.iter().map(|r| (*r).to_owned()).collect(),
        ..ServerOptions::default()
    }
}

async fn start_with(
    options: ServerOptions,
    visualizer: Option<VisualizerConfig>,
) -> (FakeServer, EventStream, ClientHandle) {
    let server = FakeServer::start(options).await.unwrap();
    let mut config = ClientConfig::new(server.endpoint(), "Test lamp", Identity::generate());
    config.visualizer = visualizer;
    let (handle, events) = connect_headless(config).await.unwrap();
    (server, events, handle)
}

#[tokio::test]
async fn a_configured_visualizer_is_advertised() {
    let (mut server, _events, _handle) = start_with(options(&[]), Some(requested())).await;
    let hello = server.wait_for_client_hello().await.unwrap();
    assert!(hello.supported_roles.contains(&"visualizer@v1".to_owned()));
    assert_eq!(
        hello.visualizer_support,
        Some(VisualizerSupport {
            buffer_capacity: 65_536
        })
    );
}

// A build with no other role refuses to start without a request, so the check needs one.
#[cfg(any(feature = "controller", feature = "metadata"))]
#[tokio::test]
async fn without_a_config_the_role_is_not_offered() {
    let (mut server, _events, _handle) = start_with(options(&[]), None).await;
    let hello = server.wait_for_client_hello().await.unwrap();
    assert!(!hello.supported_roles.contains(&"visualizer@v1".to_owned()));
    assert_eq!(hello.visualizer_support, None);
}

fn requested_state() -> VisualizerState {
    VisualizerState {
        types: vec![
            "beat".to_owned(),
            "loudness".to_owned(),
            "spectrum".to_owned(),
        ],
        rate_max: 30,
        spectrum: Some(SPECTRUM),
    }
}

#[tokio::test]
async fn the_requested_configuration_is_reported() {
    let (mut server, _events, _handle) =
        start_with(options(&["visualizer@v1"]), Some(requested())).await;
    let state = server.wait_for_client_state().await.unwrap();
    assert_eq!(state.visualizer, Some(requested_state()));
}

#[tokio::test]
async fn a_role_added_later_is_reported() {
    let (mut server, _events, _handle) =
        start_with(options(&["visualizer@v1"]), Some(requested())).await;
    assert_eq!(
        server.wait_for_client_state().await.unwrap().visualizer,
        Some(requested_state())
    );
    // The role goes and comes back: its object is reported again, because the server sends none
    // of its data before it has it.
    server.activate(&[]);
    server.activate(&["visualizer@v1"]);
    assert_eq!(
        server.wait_for_client_state().await.unwrap().visualizer,
        Some(requested_state())
    );
}

#[tokio::test]
async fn the_session_syncs_its_clock_for_the_visualizer() {
    let (mut server, _events, _handle) = start_with(
        ServerOptions {
            manual_time: true,
            ..options(&["visualizer@v1"])
        },
        Some(requested()),
    )
    .await;
    let request = tokio::time::timeout(
        std::time::Duration::from_secs(3),
        server.next_time_request(),
    )
    .await
    .expect("a visualizer-only session must ask for the time");
    assert!(request.is_some());
}

// ---------------------------------------------------------------------------
// Streams and frames
// ---------------------------------------------------------------------------

/// The wall clock in microseconds, which is what the fake server stamps its replies with.
fn now_us() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the clock is after the epoch")
        .as_micros() as i64
}

/// Answers clock requests, spaced because the filter rejects a sample that does not advance its
/// local receive time, until the client stops asking.
async fn establish_clock(server: &mut FakeServer) {
    for _ in 0..60 {
        let Ok(Some(request)) =
            tokio::time::timeout(Duration::from_millis(500), server.next_time_request()).await
        else {
            return;
        };
        tokio::time::sleep(Duration::from_millis(2)).await;
        server.answer_time(request);
    }
}

/// A server with the visualizer role active and a clock the test answers by hand.
async fn started() -> (FakeServer, EventStream, ClientHandle) {
    let (mut server, events, handle) = start_with(
        ServerOptions {
            manual_time: true,
            ..options(&["visualizer@v1"])
        },
        Some(requested()),
    )
    .await;
    establish_clock(&mut server).await;
    (server, events, handle)
}

fn stream_start(types: &[&str], bins: Option<u32>) -> String {
    let mut visualizer = serde_json::json!({
        "types": types,
        "rate_max": 30,
        "tracks_downbeats": types.contains(&"beat"),
    });
    if let Some(bins) = bins {
        visualizer["spectrum"] = serde_json::json!({
            "n_disp_bins": bins, "scale": "mel", "f_min": 40, "f_max": 16000,
        });
    }
    serde_json::json!({
        "type": "stream/start",
        "payload": {"server_transmitted": now_us(), "visualizer": visualizer},
    })
    .to_string()
}

fn frame(id: u8, timestamp_us: i64, data: &[u8]) -> Vec<u8> {
    let mut message = vec![id];
    message.extend_from_slice(&timestamp_us.to_be_bytes());
    message.extend_from_slice(data);
    message
}

/// The next visualizer event or disconnect within `within`, skipping everything else.
async fn next_event(events: &mut EventStream, within: Duration) -> Option<Event> {
    let deadline = tokio::time::Instant::now() + within;
    loop {
        match tokio::time::timeout_at(deadline, events.next()).await {
            Ok(Some(
                event @ (Event::VisualizerStart(_)
                | Event::Visualizer(_)
                | Event::VisualizerClear { .. }
                | Event::VisualizerEnd
                | Event::Disconnected { .. }),
            )) => return Some(event),
            Ok(Some(_)) => continue,
            Ok(None) => panic!("the event stream ended"),
            Err(_) => return None,
        }
    }
}

const WAIT: Duration = Duration::from_secs(2);
const QUIET: Duration = Duration::from_millis(400);

async fn expect_start(events: &mut EventStream) -> syncspin_client::VisualizerStream {
    match next_event(events, WAIT).await {
        Some(Event::VisualizerStart(stream)) => stream,
        other => panic!("expected VisualizerStart, got {other:?}"),
    }
}

async fn expect_frame(events: &mut EventStream) -> VisualizerFrame {
    match next_event(events, WAIT).await {
        Some(Event::Visualizer(frame)) => frame,
        other => panic!("expected a visualizer frame, got {other:?}"),
    }
}

#[tokio::test]
async fn a_stream_start_is_reported_and_frames_follow() {
    let (server, mut events, _handle) = started().await;
    server.json(stream_start(&["beat", "loudness"], None));
    let stream = expect_start(&mut events).await;
    assert!(stream.beat && stream.downbeats && stream.loudness);
    assert!(!stream.f_peak && !stream.peak && stream.spectrum.is_none());
    assert_eq!(stream.rate_max, 30);

    let due = now_us() + 1_000_000;
    server.binary(frame(17, due, &[1]));
    server.binary(frame(16, due + 10, &[0x12, 0x34]));
    assert_eq!(
        expect_frame(&mut events).await,
        VisualizerFrame {
            timestamp_us: due,
            data: VisualizerData::Beat { downbeat: true },
        }
    );
    assert_eq!(
        expect_frame(&mut events).await,
        VisualizerFrame {
            timestamp_us: due + 10,
            data: VisualizerData::Loudness(0x1234),
        }
    );
}

#[tokio::test]
async fn a_downbeat_is_reported_only_when_the_stream_tracks_them() {
    let (server, mut events, _handle) = started().await;
    server.json(
        r#"{"type":"stream/start","payload":{"server_transmitted":0,"visualizer":{"types":["beat"],"rate_max":30,"tracks_downbeats":false}}}"#,
    );
    assert!(!expect_start(&mut events).await.downbeats);
    server.binary(frame(17, now_us() + 1_000_000, &[1]));
    assert!(matches!(
        expect_frame(&mut events).await.data,
        VisualizerData::Beat { downbeat: false }
    ));
}

#[tokio::test]
async fn a_late_frame_is_dropped() {
    let (server, mut events, _handle) = started().await;
    server.json(stream_start(&["loudness"], None));
    expect_start(&mut events).await;
    server.binary(frame(16, now_us() - 1_000_000, &[0, 1]));
    let due = now_us() + 1_000_000;
    server.binary(frame(16, due, &[0, 2]));
    assert_eq!(expect_frame(&mut events).await.timestamp_us, due);
}

#[tokio::test]
async fn frames_outside_a_stream_or_of_an_unannounced_type_are_ignored() {
    let (server, mut events, _handle) = started().await;
    let due = now_us() + 1_000_000;
    server.binary(frame(16, due, &[0, 1]));
    assert!(next_event(&mut events, QUIET).await.is_none());
    server.json(stream_start(&["loudness"], None));
    expect_start(&mut events).await;
    server.binary(frame(17, due, &[1]));
    server.binary(frame(20, due, &[9]));
    server.binary(frame(16, due, &[0, 3]));
    assert_eq!(
        expect_frame(&mut events).await.data,
        VisualizerData::Loudness(3)
    );
}

#[tokio::test]
async fn an_in_place_start_changes_the_types_without_ending() {
    let (server, mut events, _handle) = started().await;
    server.json(stream_start(&["beat", "loudness"], None));
    expect_start(&mut events).await;
    let due = now_us() + 1_000_000;
    server.binary(frame(17, due, &[0]));
    assert!(matches!(
        expect_frame(&mut events).await.data,
        VisualizerData::Beat { .. }
    ));
    // The server drops `beat` until the next track's analysis lands, then adds it again.
    server.json(stream_start(&["loudness"], None));
    assert!(!expect_start(&mut events).await.beat);
    server.json(stream_start(&["beat", "loudness"], None));
    assert!(expect_start(&mut events).await.beat);
    server.binary(frame(17, due + 500_000, &[0]));
    assert_eq!(expect_frame(&mut events).await.timestamp_us, due + 500_000);
}

#[tokio::test]
async fn a_spectrum_of_the_wrong_size_is_ignored() {
    let (server, mut events, _handle) = started().await;
    server.json(stream_start(&["spectrum"], Some(4)));
    assert_eq!(expect_start(&mut events).await.spectrum, Some(SPECTRUM));
    let due = now_us() + 1_000_000;
    server.binary(frame(19, due, &[0, 1, 0, 2, 0, 3]));
    server.binary(frame(19, due, &[0, 1, 0, 2, 0, 3, 0, 4]));
    assert_eq!(
        expect_frame(&mut events).await.data,
        VisualizerData::Spectrum(vec![1, 2, 3, 4])
    );
}

#[tokio::test]
async fn a_short_frame_closes_the_connection() {
    let (server, mut events, _handle) = started().await;
    server.binary(vec![16; 8]);
    assert!(matches!(
        next_event(&mut events, Duration::from_secs(3)).await,
        Some(Event::Disconnected { .. })
    ));
}

#[tokio::test]
async fn end_clear_and_role_removal_are_reported() {
    let (server, mut events, _handle) = started().await;
    server.json(stream_start(&["loudness"], None));
    expect_start(&mut events).await;
    let cut = now_us() + 500_000;
    server.json(format!(
        r#"{{"type":"stream/clear","payload":{{"server_transmitted":0,"from_timestamp":{cut},"roles":["visualizer"]}}}}"#
    ));
    assert!(matches!(
        next_event(&mut events, WAIT).await,
        Some(Event::VisualizerClear { from_timestamp: Some(t) }) if t == cut
    ));
    server.stream_clear(None);
    assert!(matches!(
        next_event(&mut events, WAIT).await,
        Some(Event::VisualizerClear {
            from_timestamp: None
        })
    ));
    server.stream_end_for(&["visualizer"]);
    assert!(matches!(
        next_event(&mut events, WAIT).await,
        Some(Event::VisualizerEnd)
    ));
    server.binary(frame(16, now_us() + 1_000_000, &[0, 1]));
    server.stream_end();
    assert!(
        next_event(&mut events, QUIET).await.is_none(),
        "no stream is open, so a frame, a clear or an end reports nothing"
    );

    server.json(stream_start(&["loudness"], None));
    expect_start(&mut events).await;
    server.activate(&[]);
    assert!(matches!(
        next_event(&mut events, WAIT).await,
        Some(Event::VisualizerEnd)
    ));
}

#[tokio::test]
async fn a_stream_start_without_the_playback_activity_is_ignored() {
    let (mut server, mut events, _handle) = start_with(
        ServerOptions {
            manual_time: true,
            first_activate: Some(syncspin_core::messages::ServerActivate {
                activities: Vec::new(),
                active_roles: Some(vec!["visualizer@v1".to_owned()]),
                pairing: None,
            }),
            ..ServerOptions::default()
        },
        Some(requested()),
    )
    .await;
    establish_clock(&mut server).await;
    server.json(stream_start(&["loudness"], None));
    assert!(next_event(&mut events, QUIET).await.is_none());
    // `activate` carries no activities; `cancel_pairing` is the harness's activation that declares
    // `playback` with the given roles.
    server.cancel_pairing(&["visualizer@v1"]);
    server.json(stream_start(&["loudness"], None));
    expect_start(&mut events).await;
}

#[tokio::test]
async fn a_reconnect_starts_without_a_stream() {
    let (mut server, mut events, _handle) = start_with(
        ServerOptions {
            manual_time: true,
            connections: 2,
            ..options(&["visualizer@v1"])
        },
        Some(requested()),
    )
    .await;
    establish_clock(&mut server).await;
    server.json(stream_start(&["loudness"], None));
    expect_start(&mut events).await;
    server.close();
    assert!(matches!(
        next_event(&mut events, Duration::from_secs(5)).await,
        Some(Event::Disconnected { .. })
    ));
    establish_clock(&mut server).await;
    server.binary(frame(16, now_us() + 1_000_000, &[0, 1]));
    assert!(
        next_event(&mut events, QUIET).await.is_none(),
        "a frame of the previous connection's stream must not be delivered"
    );
    server.json(stream_start(&["loudness"], None));
    expect_start(&mut events).await;
}

#[tokio::test]
async fn instant_at_maps_server_time_to_the_audible_instant() {
    let (mut server, _events, handle) = start_with(
        ServerOptions {
            manual_time: true,
            ..options(&["visualizer@v1"])
        },
        Some(requested()),
    )
    .await;
    let control = handle.control();
    assert_eq!(control.instant_at(now_us()), None, "no clock estimate yet");

    establish_clock(&mut server).await;
    let now = std::time::Instant::now();
    let ahead = control
        .instant_at(now_us() + 2_000_000)
        .expect("an estimate exists");
    let distance = ahead.saturating_duration_since(now);
    assert!(
        (Duration::from_millis(1_500)..Duration::from_millis(2_500)).contains(&distance),
        "two seconds ahead on the server clock, got {distance:?}"
    );
    let behind = control
        .instant_at(now_us() - 2_000_000)
        .expect("an estimate exists");
    assert!(behind < now, "a past server time is a past instant");

    server.close();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while control.instant_at(now_us()).is_some() {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the estimate must go with the connection"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}
