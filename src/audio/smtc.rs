use crate::models::{SmtcMetadataPayload, SmtcPlaybackPayload};

#[cfg(windows)]
mod imp {
    use super::*;
    use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig};
    use std::ffi::c_void;
    use std::time::Duration;
    use tao::platform::windows::WindowExtWindows;
    use tao::window::Window;

    pub struct SmtcController {
        controls: Option<MediaControls>,
    }

    impl SmtcController {
        pub fn new<F>(window: &Window, on_command: F) -> Self
        where
            F: Fn(&'static str) + Send + 'static,
        {
            let hwnd = window.hwnd() as *mut c_void;
            let config = PlatformConfig {
                display_name: "TerminusM",
                dbus_name: "terminusm",
                hwnd: Some(hwnd),
            };
            let mut controls = match MediaControls::new(config) {
                Ok(c) => c,
                Err(e) => {
                    tracing::warn!("Windows SMTC init skipped: {e}");
                    return Self { controls: None };
                }
            };
            if let Err(e) = controls.attach(move |event| {
                let cmd = match event {
                    MediaControlEvent::Play => Some("play"),
                    MediaControlEvent::Pause => Some("pause"),
                    MediaControlEvent::Toggle => Some("toggle"),
                    MediaControlEvent::Next => Some("next"),
                    MediaControlEvent::Previous => Some("prev"),
                    MediaControlEvent::Stop => Some("pause"),
                    _ => None,
                };
                if let Some(c) = cmd {
                    on_command(c);
                }
            }) {
                tracing::warn!("Windows SMTC attach failed: {e}");
                return Self { controls: None };
            }
            Self {
                controls: Some(controls),
            }
        }

        pub fn set_metadata(&mut self, meta: &SmtcMetadataPayload) {
            let Some(ref mut controls) = self.controls else {
                return;
            };
            let cover_url = meta
                .cover_url
                .as_deref()
                .map(str::trim)
                .filter(|u| u.starts_with("https://") || u.starts_with("http://"));
            let duration = meta
                .duration_sec
                .filter(|d| d.is_finite() && *d > 0.0)
                .map(Duration::from_secs_f64);
            let res = controls.set_metadata(MediaMetadata {
                title: Some(meta.title.as_str()),
                artist: meta.artist.as_deref().filter(|s| !s.trim().is_empty()),
                album: meta.album.as_deref().filter(|s| !s.trim().is_empty()),
                cover_url,
                duration,
            });
            if let Err(e) = res {
                tracing::debug!("SMTC set_metadata error: {e}");
            }
        }

        pub fn set_playback(&mut self, payload: &SmtcPlaybackPayload) {
            let Some(ref mut controls) = self.controls else {
                return;
            };
            let pos = if payload.position_sec.is_finite() && payload.position_sec >= 0.0 {
                Some(MediaPosition(Duration::from_secs_f64(payload.position_sec)))
            } else {
                None
            };
            let playback = match payload.state.as_str() {
                "playing" => MediaPlayback::Playing { progress: pos },
                "paused" => MediaPlayback::Paused { progress: pos },
                _ => MediaPlayback::Stopped,
            };
            if let Err(e) = controls.set_playback(playback) {
                tracing::debug!("SMTC set_playback error: {e}");
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    use tao::window::Window;

    pub struct SmtcController;

    impl SmtcController {
        pub fn new<F>(_window: &Window, _on_command: F) -> Self
        where
            F: Fn(&'static str) + Send + 'static,
        {
            Self
        }

        pub fn set_metadata(&mut self, _meta: &SmtcMetadataPayload) {}

        pub fn set_playback(&mut self, _payload: &SmtcPlaybackPayload) {}
    }
}

pub use imp::SmtcController;
