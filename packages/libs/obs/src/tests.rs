use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio_tungstenite::{accept_async, tungstenite::Message};

use super::*;

const UUID: &str = "11111111-2222-3333-4444-555555555555";

/// Minimal obs-websocket v5 server used to exercise the real `obws` client.
async fn fake_obs() -> (u16, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind fake OBS");
    let port = listener.local_addr().expect("address").port();
    let (scene_tx, scene_rx) = mpsc::channel(8);

    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.expect("accept");
        let mut socket = accept_async(stream).await.expect("websocket handshake");

        socket
            .send(Message::Text(
                json!({
                    "op": 0,
                    "d": {
                        "obsWebSocketVersion": "5.1.0",
                        "rpcVersion": 1
                    }
                })
                .to_string()
                .into(),
            ))
            .await
            .expect("send hello");

        let identify = socket.next().await.expect("identify").expect("message");
        assert!(
            identify.to_string().contains("\"op\":1"),
            "expected Identify"
        );
        socket
            .send(Message::Text(
                json!({"op": 2, "d": {"negotiatedRpcVersion": 1}})
                    .to_string()
                    .into(),
            ))
            .await
            .expect("send identified");

        while let Some(Ok(message)) = socket.next().await {
            let Ok(Value::Object(frame)) = serde_json::from_str::<Value>(&message.to_string())
            else {
                continue;
            };
            if frame.get("op").and_then(Value::as_u64) != Some(6) {
                continue;
            }
            let data = frame.get("d").cloned().unwrap_or_default();
            let request_type = data
                .get("requestType")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let request_id = data
                .get("requestId")
                .and_then(Value::as_str)
                .unwrap_or("0")
                .to_string();

            let (status, response) = match request_type.as_str() {
                "GetVersion" => (
                    json!({"result": true, "code": 100}),
                    json!({
                        "obsStudioVersion": "30.2.0",
                        "obsWebSocketVersion": "5.5.0",
                        "rpcVersion": 1,
                        "availableRequests": [],
                        "supportedImageFormats": [],
                        "platform": "test",
                        "platformDescription": "test"
                    }),
                ),
                "GetSceneList" => (
                    json!({"result": true, "code": 100}),
                    json!({
                        "currentProgramSceneName": "Gameplay",
                        "currentProgramSceneUuid": UUID,
                        "scenes": [
                            {"sceneName": "Starting soon", "sceneUuid": UUID, "sceneIndex": 0},
                            {"sceneName": "Gameplay", "sceneUuid": UUID, "sceneIndex": 1}
                        ]
                    }),
                ),
                "SetCurrentProgramScene" => {
                    let name = data
                        .get("requestData")
                        .and_then(|data| data.get("sceneName"))
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string();
                    scene_tx.send(name).await.expect("scene receiver alive");
                    (json!({"result": true, "code": 100}), Value::Null)
                }
                _ => (json!({"result": false, "code": 204}), json!({})),
            };

            let reply = json!({
                "op": 7,
                "d": {
                    "requestType": request_type,
                    "requestId": request_id,
                    "requestStatus": status,
                    "responseData": response
                }
            });
            if socket
                .send(Message::Text(reply.to_string().into()))
                .await
                .is_err()
            {
                break;
            }
        }
    });

    (port, scene_rx)
}

fn config(port: u16) -> ObsConfig {
    ObsConfig {
        host: "127.0.0.1".to_string(),
        port,
        password: String::new(),
    }
}

#[test]
fn config_defaults_to_the_local_obs_server() {
    let config = ObsConfig::default();
    assert!(config.is_usable());
    assert_eq!(config.endpoint(), "127.0.0.1:4455");
    assert!(
        !ObsConfig {
            host: String::new(),
            ..ObsConfig::default()
        }
        .is_usable()
    );
}

#[tokio::test]
async fn reads_scenes_and_the_active_scene() {
    let (port, _scenes) = fake_obs().await;
    let state = read_state(&config(port)).await.expect("read state");
    assert_eq!(state.scenes, ["Starting soon", "Gameplay"]);
    assert_eq!(state.current_scene.as_deref(), Some("Gameplay"));
    assert!(!state.streaming);
    assert!(!state.recording);
}

#[tokio::test]
async fn switches_the_program_scene() {
    let (port, mut scenes) = fake_obs().await;
    apply_action(&config(port), &ObsAction::SetScene("Starting soon".into()))
        .await
        .expect("switch scene");
    let changed = tokio::time::timeout(Duration::from_secs(2), scenes.recv())
        .await
        .expect("scene change arrived")
        .expect("scene sender alive");
    assert_eq!(changed, "Starting soon");
}

#[tokio::test]
async fn an_empty_config_fails_without_a_connection() {
    let error = read_state(&ObsConfig {
        host: String::new(),
        ..ObsConfig::default()
    })
    .await
    .expect_err("empty config");
    assert!(matches!(error, ObsError::NotConfigured));
}
