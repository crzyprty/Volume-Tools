use std::ffi::CString;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use whisper_rs::whisper_rs_sys::{ggml_backend_load, ggml_backend_reg_dev_count};
use windows::Win32::Foundation::FreeLibrary;
use windows::Win32::System::LibraryLoader::{
    LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::core::HSTRING;

fn plugin_directory() -> Option<PathBuf> {
    let executable = std::env::current_exe().ok()?;
    let directory = executable.parent()?.join("speech-gpu");
    if directory.is_dir() {
        return Some(directory);
    }
    #[cfg(any(debug_assertions, test))]
    {
        let build = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/speech-gpu");
        if build.is_dir() {
            return Some(build);
        }
    }
    None
}

fn load_backend(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    let Ok(name) = CString::new(path.to_string_lossy().as_bytes()) else {
        return false;
    };
    // Resolve the packaged backend and its dependencies from the app and Windows.
    // GGML takes its own module reference after validating the backend ABI.
    unsafe {
        let Ok(module) = LoadLibraryExW(
            &HSTRING::from(path.as_os_str()),
            None,
            LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
        ) else {
            return false;
        };
        let backend = ggml_backend_load(name.as_ptr());
        let _ = FreeLibrary(module);
        !backend.is_null() && ggml_backend_reg_dev_count(backend) > 0
    }
}

pub(super) fn available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        plugin_directory().is_some_and(|dir| {
            ["ggml-cuda.dll", "ggml-vulkan.dll"]
                .iter()
                .any(|name| load_backend(&dir.join(name)))
        })
    })
}
