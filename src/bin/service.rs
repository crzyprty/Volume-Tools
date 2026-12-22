use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[allow(unused)]
#[path = "../audio.rs"]
mod audio;
#[allow(dead_code)]
#[path = "../setting_values.rs"]
mod setting_values;
#[allow(dead_code)]
#[path = "../dubbing.rs"]
mod dubbing;
#[allow(dead_code)]
#[path = "../languages.rs"]
mod languages;
#[allow(dead_code)]
#[path = "../engine_control.rs"]
mod engine_control;
#[allow(unused)]
#[path = "../json.rs"]
pub(crate) mod json;

fn print_help() {
    println!(
        r#"Volume Tools Audio & Dubbing Service (Pure Rust Engine)
Usage:
    volume-tools-service [OPTIONS]

Options:
    -d, --debug     Enable interactive real-time debug console logging (RMS, VAD, STT, TTS)
    -1, --once      Process a single speech segment, synthesize, and exit (for testing)
    -s, --status    Display current live status JSON and exit
    -h, --help      Show this help message
"#
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();

    let mut debug = false;
    let mut once = false;

    for arg in args.iter().skip(1) {
        match arg.as_str() {
            "-d" | "--debug" => debug = true,
            "-1" | "--once" => once = true,
            "-s" | "--status" => {
                if let Ok(temp) = std::env::var("TEMP") {
                    let path = std::path::Path::new(&temp).join("vt_dub_status.json");
                    if let Ok(contents) = std::fs::read_to_string(path) {
                        println!("{contents}");
                        return;
                    }
                }
                println!(
                    "{{\"state\":\"inactive\",\"heard\":\"\",\"gender\":\"\",\"translated\":\"\",\"error\":null}}"
                );
                return;
            }
            "-h" | "--help" => {
                print_help();
                return;
            }
            other => {
                eprintln!("Unknown argument: {other}");
                print_help();
                std::process::exit(1);
            }
        }
    }

    if debug {
        dubbing::set_debug_logging(true);
        println!("\x1b[35m====================================================\x1b[0m");
        println!("\x1b[35m  Volume Tools Audio & Dubbing Service (DEBUG MODE)  \x1b[0m");
        println!("\x1b[35m  Pure Rust Real-Time AI Audio Pipeline             \x1b[0m");
        println!("\x1b[35m====================================================\x1b[0m");
    }

    let active = Arc::new(AtomicBool::new(true));
    let a_ctrl = active.clone();

    // Handle Ctrl+C gracefully
    let _ = ctrlc_handler(move || {
        println!("\n[INFO] Termination requested. Stopping dubbing service...");
        a_ctrl.store(false, Ordering::Relaxed);
    });

    dubbing::run_pure_rust_dubbing_loop(active, once);

    if debug {
        println!("\x1b[35m[INFO] Service loop terminated cleanly.\x1b[0m");
    }
}

#[cfg(windows)]
fn ctrlc_handler<F: Fn() + Send + 'static>(handler: F) -> Result<(), ()> {
    use std::sync::Mutex;
    use windows::Win32::System::Console::{PHANDLER_ROUTINE, SetConsoleCtrlHandler};

    static GLOBAL_HANDLER: Mutex<Option<Box<dyn Fn() + Send>>> = Mutex::new(None);
    if let Ok(mut lock) = GLOBAL_HANDLER.lock() {
        *lock = Some(Box::new(handler));
    }

    unsafe extern "system" fn trampoline(_dw_ctrl_type: u32) -> windows_core::BOOL {
        if let Ok(lock) = GLOBAL_HANDLER.lock()
            && let Some(ref f) = *lock
        {
            f();
        }
        windows_core::BOOL(1)
    }

    let routine: PHANDLER_ROUTINE = Some(trampoline);
    if unsafe { SetConsoleCtrlHandler(routine, true) }.is_ok() {
        Ok(())
    } else {
        Err(())
    }
}

#[cfg(not(windows))]
fn ctrlc_handler<F: Fn() + Send + 'static>(_handler: F) -> Result<(), ()> {
    Ok(())
}
