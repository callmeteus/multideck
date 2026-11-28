//! OBS panel state and the async requests it sends to obs-websocket.

use iced::Task;
use multideck_obs::{ObsAction, ObsConfig, ObsState};
use multideck_store::Store;

/// Messages owned by the OBS panel.
#[derive(Debug, Clone)]
pub enum Message {
    /// Enables or disables the OBS connection.
    Enabled(bool),
    /// Edits the OBS host.
    HostChanged(String),
    /// Edits the OBS port.
    PortChanged(String),
    /// Edits the OBS password.
    PasswordChanged(String),
    /// Polls the current OBS state.
    Refresh,
    /// A state request finished.
    StateLoaded(Result<ObsState, String>),
    /// Switches the program scene.
    SceneSelected(String),
    /// Starts or stops the stream output.
    StreamToggled,
    /// Starts or stops the recording output.
    RecordingToggled,
    /// A change request finished.
    ActionDone {
        /// Action that was attempted.
        action: ObsAction,
        /// Result reported by OBS.
        result: Result<(), String>,
    },
}

/// Result of handling one OBS message.
pub struct Outcome {
    /// Work the iced runtime should run.
    pub task: Task<Message>,
    /// Status line to show in the app, when there is news.
    pub status: Option<String>,
}

impl Default for Outcome {
    fn default() -> Self {
        Self {
            task: Task::none(),
            status: None,
        }
    }
}

/// Everything the settings screen needs to show and drive OBS.
#[derive(Debug, Clone)]
pub struct Panel {
    /// Whether OBS control is active.
    pub enabled: bool,
    /// Hostname or IP typed by the user.
    pub host: String,
    /// Port typed by the user, kept as text so partial input is editable.
    pub port_text: String,
    /// Password typed by the user.
    pub password: String,
    /// Last state read from OBS.
    pub state: ObsState,
    /// Last connection or request error.
    pub error: Option<String>,
    busy: bool,
}

impl Panel {
    /// Builds the panel from persisted settings.
    pub fn from_store(store: &Store) -> Self {
        let settings = store.settings();
        Self {
            enabled: settings.obs_enabled,
            host: settings.obs_host.clone(),
            port_text: settings.obs_port.to_string(),
            password: settings.obs_password.clone(),
            state: ObsState::default(),
            error: None,
            busy: false,
        }
    }

    /// Whether a request is currently in flight.
    pub fn is_busy(&self) -> bool {
        self.busy
    }

    /// Connection details built from the current draft values.
    pub fn config(&self) -> ObsConfig {
        ObsConfig {
            host: self.host.clone(),
            port: self.port_text.trim().parse().unwrap_or(4455),
            password: self.password.clone(),
        }
    }

    fn persist(&self, store: &mut Store) -> Result<(), String> {
        let host = self.host.clone();
        let port = self.port_text.trim().parse().unwrap_or(4455);
        let password = self.password.clone();
        let enabled = self.enabled;
        store
            .update_settings(|settings| {
                settings.obs_enabled = enabled;
                settings.obs_host = host;
                settings.obs_port = port;
                settings.obs_password = password;
            })
            .map(|_| ())
            .map_err(|error| error.to_string())
    }

    fn load_state(&self) -> Task<Message> {
        let config = self.config();
        Task::perform(
            async move {
                multideck_obs::read_state(&config)
                    .await
                    .map_err(|error| error.to_string())
            },
            Message::StateLoaded,
        )
    }

    fn apply(&self, action: ObsAction) -> Task<Message> {
        let config = self.config();
        Task::perform(
            async move {
                let result = multideck_obs::apply_action(&config, &action)
                    .await
                    .map_err(|error| error.to_string());
                (action, result)
            },
            |(action, result)| Message::ActionDone { action, result },
        )
    }

    /// Handles one message and returns the work it created.
    pub fn update(&mut self, message: Message, store: &mut Store) -> Outcome {
        match message {
            Message::Enabled(enabled) => {
                self.enabled = enabled;
                self.error = None;
                if let Err(error) = self.persist(store) {
                    return Outcome {
                        status: Some(error),
                        ..Outcome::default()
                    };
                }
                if enabled && self.config().is_usable() {
                    self.busy = true;
                    return Outcome {
                        task: self.load_state(),
                        status: None,
                    };
                }
                self.state = ObsState::default();
                self.busy = false;
            }
            Message::HostChanged(host) => {
                self.host = host;
                self.error = None;
                if let Err(error) = self.persist(store) {
                    return Outcome {
                        status: Some(error),
                        ..Outcome::default()
                    };
                }
            }
            Message::PortChanged(port) => {
                self.port_text = port;
                self.error = None;
                if let Err(error) = self.persist(store) {
                    return Outcome {
                        status: Some(error),
                        ..Outcome::default()
                    };
                }
            }
            Message::PasswordChanged(password) => {
                self.password = password;
                self.error = None;
                if let Err(error) = self.persist(store) {
                    return Outcome {
                        status: Some(error),
                        ..Outcome::default()
                    };
                }
            }
            Message::Refresh => {
                if !self.enabled || self.busy || !self.config().is_usable() {
                    return Outcome::default();
                }
                self.busy = true;
                return Outcome {
                    task: self.load_state(),
                    status: None,
                };
            }
            Message::StateLoaded(Ok(state)) => {
                self.busy = false;
                self.error = None;
                self.state = state;
            }
            Message::StateLoaded(Err(error)) => {
                self.busy = false;
                self.error = Some(error);
            }
            Message::SceneSelected(scene) => {
                if self.state.current_scene.as_deref() == Some(scene.as_str()) {
                    return Outcome::default();
                }
                self.state.current_scene = Some(scene.clone());
                return Outcome {
                    task: self.apply(ObsAction::SetScene(scene)),
                    status: None,
                };
            }
            Message::StreamToggled => {
                let target = !self.state.streaming;
                self.state.streaming = target;
                return Outcome {
                    task: self.apply(ObsAction::SetStream(target)),
                    status: None,
                };
            }
            Message::RecordingToggled => {
                let target = !self.state.recording;
                self.state.recording = target;
                return Outcome {
                    task: self.apply(ObsAction::SetRecording(target)),
                    status: None,
                };
            }
            Message::ActionDone { action, result } => {
                let status = match (&action, &result) {
                    (ObsAction::SetScene(scene), Ok(())) => Some(multideck_i18n::tr_args(
                        "obs_scene_switched",
                        &[("scene", scene.clone())],
                    )),
                    (ObsAction::SetStream(true), Ok(())) => {
                        Some(multideck_i18n::tr!("obs_stream_started"))
                    }
                    (ObsAction::SetStream(false), Ok(())) => {
                        Some(multideck_i18n::tr!("obs_stream_stopped"))
                    }
                    (ObsAction::SetRecording(true), Ok(())) => {
                        Some(multideck_i18n::tr!("obs_record_started"))
                    }
                    (ObsAction::SetRecording(false), Ok(())) => {
                        Some(multideck_i18n::tr!("obs_record_stopped"))
                    }
                    (_, Err(error)) => {
                        self.error = Some(error.clone());
                        Some(multideck_i18n::tr_args(
                            "status_action_failed",
                            &[("reason", error.clone())],
                        ))
                    }
                };
                self.busy = self.enabled && self.config().is_usable();
                if self.busy {
                    return Outcome {
                        task: self.load_state(),
                        status,
                    };
                }
                return Outcome {
                    task: Task::none(),
                    status,
                };
            }
        }
        Outcome::default()
    }
}

/// Status line for the current OBS connection.
pub fn status_line(panel: &Panel) -> String {
    if let Some(error) = &panel.error {
        return multideck_i18n::tr_args("obs_error", &[("reason", error.clone())]);
    }
    if !panel.enabled {
        return multideck_i18n::tr!("obs_disabled");
    }
    if panel.is_busy() || panel.state.scenes.is_empty() {
        if panel.state.scenes.is_empty() {
            return multideck_i18n::tr!("obs_no_scenes");
        }
        return multideck_i18n::tr!("obs_connecting");
    }
    multideck_i18n::tr_args("obs_connected", &[("endpoint", panel.config().endpoint())])
}

#[cfg(test)]
mod tests;
