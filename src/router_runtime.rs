use std::fs::OpenOptions;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::Duration;

fn log_engine(msg: &str) {
    if let Ok(mut f) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(r"C:\ProgramData\Volume Tools\engine_log.txt")
    {
        let _ = writeln!(f, "[{}] {msg}", chrono_time());
    }
}

fn chrono_time() -> String {
    use std::time::SystemTime;
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    format!("{now}")
}

struct EngineThread {
    shutdown_requested: Arc<AtomicBool>,
    handle: JoinHandle<()>,
}

static ENGINE: OnceLock<Mutex<Option<EngineThread>>> = OnceLock::new();

fn engine_lock() -> &'static Mutex<Option<EngineThread>> {
    ENGINE.get_or_init(|| Mutex::new(None))
}

pub fn start() {
    log_engine("router_runtime::start() called");
    let mut guard = engine_lock().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(engine) = guard.as_ref()
        && !engine.handle.is_finished()
    {
        log_engine("Engine thread is already running.");
        return;
    }

    // Hand off from a router started by an older installation.
    let _ = volume_tools_router::request_router_shutdown();
    let shutdown_requested = Arc::new(AtomicBool::new(false));
    let flag = shutdown_requested.clone();

    let handle = std::thread::Builder::new()
        .name("volume-tools-audio-engine".into())
        .spawn(move || {
            log_engine("Engine thread worker spawned");
            while !flag.load(Ordering::Acquire) {
                log_engine("Calling run_live_route_auto()...");
                match volume_tools_router::run_live_route_auto_until(&flag) {
                    Ok(()) => {
                        log_engine("run_live_route_auto() returned Ok");
                    }
                    Err(error) => {
                        log_engine(&format!("run_live_route_auto() returned Err: {error}"));
                    }
                }
                if flag.load(Ordering::Acquire) {
                    log_engine("Shutdown requested, breaking worker loop");
                    break;
                }
                std::thread::sleep(Duration::from_millis(300));
            }
            log_engine("Engine thread worker exit");
        });
    let handle = match handle {
        Ok(handle) => handle,
        Err(error) => {
            log_engine(&format!("Could not start the audio engine: {error}"));
            return;
        }
    };

    *guard = Some(EngineThread {
        shutdown_requested,
        handle,
    });
    log_engine("router_runtime::start() completed");
}

pub fn stop_and_restore_default() {
    log_engine("router_runtime::stop_and_restore_default() called");
    let mut guard = engine_lock().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(engine) = guard.take() {
        engine.shutdown_requested.store(true, Ordering::Release);
        let _ = volume_tools_router::request_router_shutdown();
        let _ = engine.handle.join();
        log_engine("Engine thread joined");
    } else {
        let _ = volume_tools_router::request_router_shutdown();
    }
    if let Err(error) = volume_tools_router::restore_physical_default() {
        log_engine(&format!("restore_physical_default failed: {error}"));
    }
}
