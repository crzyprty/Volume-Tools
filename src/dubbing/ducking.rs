//! Attenuate only during speech. Never adjust the device master or our own session.
use windows::Win32::Media::Audio::{
    AudioSessionStateActive, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
    ISimpleAudioVolume, eMultimedia, eRender,
};
use windows::Win32::System::Com::CLSCTX_ALL;
use windows::core::Interface;

#[derive(Default)]
pub(super) struct Guard {
    route: Option<crate::engine_control::EngineControl>,
    sessions: Vec<(ISimpleAudioVolume, f32, f32)>,
}

fn attenuated(level: f32, amount: u32) -> f32 {
    level * (1. - 0.90 * amount.min(100) as f32 / 100.)
}
fn unchanged(current: f32, applied: f32) -> bool {
    (current - applied).abs() < 0.00001
}

impl Guard {
    pub fn begin(devices: &IMMDeviceEnumerator, amount: u32) -> Self {
        let mut guard = Self::default();
        if volume_tools_router::route_running() {
            let mut engine = crate::engine_control::EngineControl::default();
            if engine.set_mask_percent(amount).is_ok() {
                guard.route = Some(engine);
            }
        } else {
            // Best effort. A device change must not prevent translation playback.
            let _ = guard.lower_active_sessions(devices, amount);
        }
        guard
    }
    fn lower_active_sessions(
        &mut self,
        devices: &IMMDeviceEnumerator,
        amount: u32,
    ) -> windows::core::Result<()> {
        unsafe {
            let endpoint = devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let manager: IAudioSessionManager2 = endpoint.Activate(CLSCTX_ALL, None)?;
            let sessions = manager.GetSessionEnumerator()?;
            for i in 0..sessions.GetCount()? {
                let Ok(session) = sessions.GetSession(i) else {
                    continue;
                };
                let Ok(info) = session.cast::<IAudioSessionControl2>() else {
                    continue;
                };
                let Ok(pid) = info.GetProcessId() else {
                    continue;
                };
                if pid == 0
                    || pid == std::process::id()
                    || info.GetState().ok() != Some(AudioSessionStateActive)
                {
                    continue;
                }
                let Ok(volume) = session.cast::<ISimpleAudioVolume>() else {
                    continue;
                };
                let Ok(level) = volume.GetMasterVolume() else {
                    continue;
                };
                if level <= 0. || !level.is_finite() || volume.GetMute().is_ok_and(|v| v.as_bool())
                {
                    continue;
                }
                let reduced = attenuated(level, amount);
                if volume.SetMasterVolume(reduced, std::ptr::null()).is_ok() {
                    self.sessions.push((volume, level, reduced));
                }
            }
        }
        Ok(())
    }
}
impl Drop for Guard {
    fn drop(&mut self) {
        if let Some(engine) = self.route.as_mut() {
            let _ = engine.set_mask_percent(0);
        }
        for (volume, original, applied) in self.sessions.drain(..).rev() {
            unsafe {
                // A manual mixer change made during the line takes precedence.
                if volume
                    .GetMasterVolume()
                    .is_ok_and(|v| unchanged(v, applied))
                {
                    let _ = volume.SetMasterVolume(original, std::ptr::null());
                }
            }
        }
    }
}
#[test]
fn original_audio_is_relative_and_manual_edits_win() {
    assert!((attenuated(0.8, 50) - 0.44).abs() < 1e-5);
    assert!(unchanged(attenuated(0.8, 100), 0.08));
    assert!(!unchanged(0.22, 0.08));
}
