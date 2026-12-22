//! Render pre-spatialized object scenes directly on the physical endpoint.
//! This process is excluded from system loopback. Sending audio to the virtual
//! default would either lose the stream or apply spatialization twice.
use super::live::{
    ComGuard, auto_physical_endpoint_id, buffer_hns, native_latency, open_physical_render_client,
};
use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, RecvTimeoutError},
    },
    time::{Duration, Instant},
};
use wasapi::{DeviceEnumerator, SampleType, WaveFormat};

pub fn play_scene(rx: Receiver<Vec<f32>>, stop: &AtomicBool) -> Result<(), String> {
    let _com = ComGuard::enter()?;
    let en = DeviceEnumerator::new().map_err(|e| e.to_string())?;
    let mut pending = VecDeque::with_capacity(32768);
    let mut finished = false;
    let mut failures = 0;
    while !stop.load(Ordering::Acquire) {
        let id = super::routed_output_id()
            .map(Ok)
            .unwrap_or_else(auto_physical_endpoint_id)?;
        let mut run = || -> Result<bool, String> {
            let dev = en.get_device(&id).map_err(|e| e.to_string())?;
            let format = WaveFormat::new(32, 32, SampleType::Float, 48000, 2, None);
            let (audio, _) =
                open_physical_render_client(&dev, &format, buffer_hns(native_latency()), false)
                    .or_else(|_| open_physical_render_client(&dev, &format, 800_000, false))?;
            let ev = audio.set_get_eventhandle().map_err(|e| e.to_string())?;
            let render = audio.get_audiorenderclient().map_err(|e| e.to_string())?;
            let cap = audio.get_buffer_size().map_err(|e| e.to_string())? as usize;
            let mut started = false;
            let mut progress = Instant::now();
            while !stop.load(Ordering::Acquire) {
                if started {
                    let _ = ev.wait_for_event(5);
                }
                if super::routed_output_id().is_some_and(|v| v != id) {
                    return Ok(false);
                }
                let padding = audio.get_current_padding().map_err(|e| e.to_string())? as usize;
                let room = cap.saturating_sub(padding);
                while !finished && pending.len() < room * 8 {
                    match rx.recv_timeout(Duration::from_millis(if started { 1 } else { 10 })) {
                        Ok(block) => {
                            if block.len() % 2 != 0 || block.len() > 512 {
                                return Err("Bad stereo block".into());
                            }
                            for v in block {
                                pending.extend(
                                    if v.is_finite() {
                                        v.clamp(-0.85, 0.85)
                                    } else {
                                        0.
                                    }
                                    .to_le_bytes(),
                                );
                            }
                        }
                        Err(RecvTimeoutError::Timeout) => break,
                        Err(RecvTimeoutError::Disconnected) => finished = true,
                    }
                }
                let count = room.min(pending.len() / 8);
                if count > 0 {
                    render
                        .write_to_device_from_deque(count, &mut pending, None)
                        .map_err(|e| e.to_string())?;
                    if !started {
                        audio.start_stream().map_err(|e| e.to_string())?;
                        started = true;
                    }
                    progress = Instant::now();
                } else if finished && pending.is_empty() && padding == 0 {
                    break;
                } else if started && progress.elapsed() > Duration::from_secs(3) {
                    return Err("Object output stalled".into());
                }
            }
            if started {
                let _ = audio.stop_stream();
            }
            Ok(true)
        };
        match run() {
            Ok(true) => return Ok(()),
            Ok(false) => failures = 0,
            Err(e) => {
                failures += 1;
                if failures >= 5 {
                    return Err(e);
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[test]
#[ignore = "opens a real WASAPI endpoint and writes only silence"]
fn silent_scene_playback() {
    let (tx, rx) = std::sync::mpsc::channel();
    for _ in 0..16 {
        tx.send(vec![0.; 512]).unwrap();
    }
    drop(tx);
    play_scene(rx, &AtomicBool::new(false)).unwrap();
}
