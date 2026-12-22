use crate::{display_color, wallpaper};

/// Owns the non-audio, non-dubbing runtime controllers.
pub struct SystemEngineManager {
    stopped: bool,
    pub display: display_color::DisplayColorController,
    pub wallpaper: wallpaper::WallpaperController,
}

impl SystemEngineManager {
    pub fn new() -> Self {
        Self {
            stopped: false,
            display: display_color::DisplayColorController::new_from_persisted(),
            wallpaper: wallpaper::WallpaperController::new(),
        }
    }

    pub fn shutdown(&mut self) {
        if self.stopped {
            return;
        }
        self.stopped = true;
        self.display.shutdown();
        Self::stop_wallpaper_runtime();
    }

    pub fn stop_wallpaper_runtime() {
        wallpaper::stop_desktop_live_video();
    }
}
