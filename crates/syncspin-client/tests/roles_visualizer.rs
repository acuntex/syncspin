//! The visualizer role on a headless client: what it advertises and requests, and how the
//! server's streams and frames reach the host.

#![cfg(feature = "visualizer")]

#[path = "fake_server.rs"]
mod fake_server;

use fake_server::{FakeServer, ServerOptions};
use syncspin_client::{
    ClientConfig, ClientHandle, EventStream, Identity, SpectrumScale, VisualizerConfig,
    VisualizerSpectrum, connect_headless,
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
async fn a_role_added_later_is_reported_and_a_removed_one_is_not() {
    let (mut server, _events, _handle) =
        start_with(options(&["controller@v1"]), Some(requested())).await;
    assert_eq!(
        server.wait_for_client_state().await.unwrap().visualizer,
        None
    );
    server.activate(&["controller@v1", "visualizer@v1"]);
    assert_eq!(
        server.wait_for_client_state().await.unwrap().visualizer,
        Some(requested_state())
    );
    server.activate(&["controller@v1"]);
    server.activate(&["controller@v1", "visualizer@v1"]);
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
