use crate::router_runtime;

/// Owns the lifecycle boundary for every non-dubbing audio path.
pub struct AudioEngineManager;

impl AudioEngineManager {
    pub const fn new() -> Self {
        Self
    }

    pub fn start(&self) {
        router_runtime::start();
    }

    pub fn stop_and_restore_default(&self) {
        router_runtime::stop_and_restore_default();
    }
}

pub static AUDIO_ENGINE: AudioEngineManager = AudioEngineManager::new();
