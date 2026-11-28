use multideck_i18n::Locale;
use multideck_obs::ObsState;
use multideck_store::{Paths, Store};

use super::*;

fn test_store() -> (tempfile::TempDir, Store) {
    let directory = tempfile::tempdir().expect("temp dir");
    let store = Store::open_at(Paths::new(directory.path().join("data"))).expect("store");
    (directory, store)
}

#[test]
fn panel_loads_the_saved_connection() {
    let (_directory, mut store) = test_store();
    store
        .update_settings(|settings| {
            settings.obs_enabled = true;
            settings.obs_host = "100.93.195.83".to_string();
            settings.obs_port = 4456;
            settings.obs_password = "secret".to_string();
        })
        .expect("settings");

    let panel = Panel::from_store(&store);
    assert!(panel.enabled);
    assert_eq!(panel.host, "100.93.195.83");
    assert_eq!(panel.port_text, "4456");
    assert_eq!(panel.password, "secret");
    assert_eq!(panel.config().endpoint(), "100.93.195.83:4456");
}

#[test]
fn edits_are_persisted_to_settings() {
    let (_directory, mut store) = test_store();
    let mut panel = Panel::from_store(&store);

    let _ = panel.update(Message::Enabled(true), &mut store);
    let _ = panel.update(Message::HostChanged("obs.local".to_string()), &mut store);
    let _ = panel.update(Message::PortChanged("4456".to_string()), &mut store);
    let _ = panel.update(Message::PasswordChanged("secret".to_string()), &mut store);

    let settings = store.settings();
    assert!(settings.obs_enabled);
    assert_eq!(settings.obs_host, "obs.local");
    assert_eq!(settings.obs_port, 4456);
    assert_eq!(settings.obs_password, "secret");
}

#[test]
fn scene_selection_updates_the_panel_optimistically() {
    let (_directory, mut store) = test_store();
    let mut panel = Panel::from_store(&store);
    panel.state.scenes = vec!["Starting soon".into(), "Gameplay".into()];
    panel.state.current_scene = Some("Starting soon".into());

    let _ = panel.update(Message::SceneSelected("Gameplay".into()), &mut store);

    assert_eq!(panel.state.current_scene.as_deref(), Some("Gameplay"));
}

#[test]
fn a_failed_request_is_saved_as_an_error() {
    let (_directory, mut store) = test_store();
    let mut panel = Panel::from_store(&store);

    let _ = panel.update(
        Message::StateLoaded(Err("OBS did not answer in time".to_string())),
        &mut store,
    );

    assert_eq!(panel.error.as_deref(), Some("OBS did not answer in time"));
    assert!(!panel.is_busy());
}

#[test]
fn status_lines_explain_the_panel_state() {
    multideck_i18n::set_locale(Locale::EnUs);
    let (_directory, mut store) = test_store();
    let mut panel = Panel::from_store(&store);
    assert_eq!(status_line(&panel), "OBS control is disabled.");

    let _ = panel.update(Message::Enabled(true), &mut store);
    assert_eq!(
        status_line(&panel),
        "No scenes found. Enable the WebSocket server in OBS."
    );

    panel.busy = false;
    panel.state = ObsState {
        scenes: vec!["Gameplay".into()],
        current_scene: Some("Gameplay".into()),
        ..ObsState::default()
    };
    assert!(status_line(&panel).contains("127.0.0.1:4455"));
}
