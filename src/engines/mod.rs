mod audio;
mod dub;
mod system;

pub use audio::AUDIO_ENGINE;
pub use dub::DUB_ENGINE;
pub use system::SystemEngineManager;

#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineManagerKind {
    Audio,
    Dub,
    System,
}

#[cfg(test)]
pub const MAIN_ENGINE_MANAGERS: [EngineManagerKind; 3] = [
    EngineManagerKind::Audio,
    EngineManagerKind::Dub,
    EngineManagerKind::System,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn application_has_exactly_three_manager_brains() {
        assert_eq!(
            MAIN_ENGINE_MANAGERS,
            [
                EngineManagerKind::Audio,
                EngineManagerKind::Dub,
                EngineManagerKind::System,
            ]
        );
    }
}
