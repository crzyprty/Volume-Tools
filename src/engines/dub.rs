use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::dubbing;

struct DubSession {
    generation: u64,
    active: Arc<AtomicBool>,
}

struct SessionLaunch {
    generation: u64,
    active: Arc<AtomicBool>,
}

#[derive(Default)]
struct DubEngineState {
    desired_active: bool,
    restart_after_finish: bool,
    next_generation: u64,
    session: Option<DubSession>,
}

impl DubEngineState {
    fn request(&mut self, active: bool) -> Option<SessionLaunch> {
        if !active {
            self.desired_active = false;
            self.restart_after_finish = false;
            if let Some(session) = &self.session {
                session.active.store(false, Ordering::Release);
            }
            return None;
        }

        self.desired_active = true;
        if let Some(session) = &self.session {
            if !session.active.load(Ordering::Acquire) {
                // Recognition can take a moment to observe cancellation. Remember the new
                // request, but never overlap a replacement with the session that is exiting.
                self.restart_after_finish = true;
            }
            return None;
        }

        Some(self.begin_session())
    }

    fn begin_session(&mut self) -> SessionLaunch {
        self.next_generation = self.next_generation.wrapping_add(1).max(1);
        let generation = self.next_generation;
        let active = Arc::new(AtomicBool::new(true));
        self.session = Some(DubSession {
            generation,
            active: Arc::clone(&active),
        });
        SessionLaunch { generation, active }
    }

    fn finished(&mut self, generation: u64) -> Option<SessionLaunch> {
        if self
            .session
            .as_ref()
            .is_none_or(|session| session.generation != generation)
        {
            return None;
        }

        self.session = None;
        if self.desired_active && self.restart_after_finish {
            self.restart_after_finish = false;
            Some(self.begin_session())
        } else {
            self.desired_active = false;
            self.restart_after_finish = false;
            None
        }
    }

    fn launch_failed(&mut self, generation: u64) {
        if self
            .session
            .as_ref()
            .is_some_and(|session| session.generation == generation)
        {
            self.session = None;
            self.desired_active = false;
            self.restart_after_finish = false;
        }
    }

    fn is_active(&self) -> bool {
        // Keep the UI and router connected across a rapid off/on sequence.
        self.desired_active && (self.restart_after_finish || self.session
            .as_ref().is_some_and(|session| session.active.load(Ordering::Acquire)))
    }
}

/// Owns the live dubbing worker and is the single authority for its active state.
pub struct DubEngineManager {
    state: Mutex<DubEngineState>,
}

impl DubEngineManager {
    pub const fn new() -> Self {
        Self {
            state: Mutex::new(DubEngineState {
                desired_active: false,
                restart_after_finish: false,
                next_generation: 0,
                session: None,
            }),
        }
    }

    pub fn is_active(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .is_active()
    }

    pub fn set_active(&self, active: bool) {
        let launch = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .request(active);

        if !active {
            dubbing::reset_live_dubbing_state(false);
        } else if let Some(launch) = launch {
            self.launch(launch);
        }
    }

    fn launch(&self, launch: SessionLaunch) {
        dubbing::reset_live_dubbing_state(true);
        let generation = launch.generation;
        if let Err(error) = dubbing::start_pure_rust_dubbing_engine(launch.active, move || {
            DUB_ENGINE.session_finished(generation);
        }) {
            self.state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .launch_failed(generation);
            dubbing::reset_live_dubbing_state(false);
            dubbing::write_status("Dub Engine Error", "", "Auto", "", Some(&error));
        }
    }

    fn session_finished(&self, generation: u64) {
        let launch = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .finished(generation);
        if let Some(launch) = launch {
            self.launch(launch);
        }
    }
}

pub static DUB_ENGINE: DubEngineManager = DubEngineManager::new();

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reactivation_waits_for_previous_session_to_finish() {
        let mut state = DubEngineState::default();
        let first = state.request(true).expect("first session should start");

        assert!(state.request(false).is_none());
        assert!(!first.active.load(Ordering::Acquire));
        assert!(state.request(true).is_none());

        assert!(state.is_active(), "pending restart should keep the capture route open");
        let second = state
            .finished(first.generation)
            .expect("one replacement should start after the old session exits");
        assert_ne!(first.generation, second.generation);
        assert!(second.active.load(Ordering::Acquire));
        assert!(state.request(true).is_none());
    }

    #[test]
    fn stale_completion_cannot_replace_the_current_session() {
        let mut state = DubEngineState::default();
        let current = state.request(true).expect("session should start");

        assert!(state.finished(current.generation.wrapping_add(1)).is_none());
        assert!(state.is_active());
        assert!(state.request(true).is_none());
    }
}
