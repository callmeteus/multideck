//! OBS Studio control over the obs-websocket v5 protocol.
//!
//! MultiDeck uses a short-lived connection per request. That keeps the panel
//! resilient when OBS restarts and avoids holding a stale socket across the
//! lifetime of the desktop app. Every operation is async so the UI stays
//! responsive while OBS is unreachable.

use std::time::Duration;

use obws::Client;
use obws::client::{ConnectConfig, DangerousConnectConfig};
use obws::requests::EventSubscription;
use thiserror::Error;

/// How long to wait for OBS before giving up on a request.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);

/// Connection details for an OBS WebSocket server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObsConfig {
    /// Hostname or IP address of the machine running OBS.
    pub host: String,
    /// Port configured in the obs-websocket server settings.
    pub port: u16,
    /// Password configured in obs-websocket, empty when auth is disabled.
    pub password: String,
}

impl Default for ObsConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            port: 4455,
            password: String::new(),
        }
    }
}

impl ObsConfig {
    /// Whether the config has enough information to attempt a connection.
    pub fn is_usable(&self) -> bool {
        !self.host.trim().is_empty() && self.port != 0
    }

    /// Human-readable endpoint, used in logs and status messages.
    pub fn endpoint(&self) -> String {
        format!("{}:{}", self.host.trim(), self.port)
    }
}

/// Read-only snapshot of the OBS state shown in the panel.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ObsState {
    /// Program scenes, in the order reported by OBS.
    pub scenes: Vec<String>,
    /// Name of the active program scene, when OBS reported one.
    pub current_scene: Option<String>,
    /// Whether the stream output is active.
    pub streaming: bool,
    /// Whether the recording output is active.
    pub recording: bool,
}

/// A change requested from the MultiDeck panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObsAction {
    /// Switch the program scene to the given name.
    SetScene(String),
    /// Start or stop the stream output.
    SetStream(bool),
    /// Start or stop the recording output.
    SetRecording(bool),
}

/// Failure while talking to OBS.
#[derive(Debug, Error)]
pub enum ObsError {
    /// No host or port was configured.
    #[error("OBS is not configured")]
    NotConfigured,

    /// The WebSocket handshake failed.
    #[error("could not connect to OBS at {endpoint}: {source}")]
    Connect {
        /// Endpoint that was tried.
        endpoint: String,
        /// Underlying client error.
        #[source]
        source: Box<obws::error::Error>,
    },

    /// OBS did not answer before the timeout.
    #[error("OBS did not answer in time")]
    Timeout,

    /// A request was rejected by OBS.
    #[error("OBS request failed: {0}")]
    Request(Box<obws::error::Error>),
}

impl From<obws::error::Error> for ObsError {
    fn from(error: obws::error::Error) -> Self {
        Self::Request(Box::new(error))
    }
}

async fn connect(config: &ObsConfig) -> Result<Client, ObsError> {
    if !config.is_usable() {
        return Err(ObsError::NotConfigured);
    }
    let password = (!config.password.is_empty()).then_some(config.password.as_str());
    let endpoint = config.endpoint();
    let host = config.host.trim().to_string();
    let port = config.port;
    let connection = Client::connect_with_config(ConnectConfig {
        host: host.as_str(),
        port,
        password,
        // Older OBS builds still speak obs-websocket v5, so do not reject them
        // only because their version is below the one this client prefers.
        dangerous: Some(DangerousConnectConfig {
            skip_studio_version_check: true,
            skip_websocket_version_check: true,
        }),
        event_subscriptions: Some(EventSubscription::NONE),
        broadcast_capacity: 1,
        connect_timeout: CONNECT_TIMEOUT,
    });
    match tokio::time::timeout(CONNECT_TIMEOUT, connection).await {
        Ok(Ok(client)) => Ok(client),
        Ok(Err(source)) => Err(ObsError::Connect {
            endpoint,
            source: Box::new(source),
        }),
        Err(_) => Err(ObsError::Timeout),
    }
}

/// Reads the scenes and output state currently visible in OBS.
pub async fn read_state(config: &ObsConfig) -> Result<ObsState, ObsError> {
    let client = connect(config).await?;
    let scenes = client.scenes().list().await?;
    let streaming = client
        .streaming()
        .status()
        .await
        .map(|status| status.active)
        .unwrap_or(false);
    let recording = client
        .recording()
        .status()
        .await
        .map(|status| status.active)
        .unwrap_or(false);
    Ok(ObsState {
        scenes: scenes
            .scenes
            .iter()
            .map(|scene| scene.id.name.clone())
            .collect(),
        current_scene: scenes.current_program_scene.map(|scene| scene.name),
        streaming,
        recording,
    })
}

/// Applies one change to OBS.
pub async fn apply_action(config: &ObsConfig, action: &ObsAction) -> Result<(), ObsError> {
    let client = connect(config).await?;
    match action {
        ObsAction::SetScene(name) => {
            client
                .scenes()
                .set_current_program_scene(name.as_str())
                .await?;
        }
        ObsAction::SetStream(true) => client.streaming().start().await?,
        ObsAction::SetStream(false) => client.streaming().stop().await?,
        ObsAction::SetRecording(true) => client.recording().start().await?,
        ObsAction::SetRecording(false) => {
            client.recording().stop().await?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
