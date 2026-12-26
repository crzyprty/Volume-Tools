//! Dynamic Windows objects for application-owned mono PCM.
//! A Windows loopback mix has no recoverable original object metadata.
use super::live::{ComGuard, auto_physical_endpoint_id};
use std::{
    mem::ManuallyDrop,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0},
        Media::Audio::*,
        System::{
            Com::{BLOB, CLSCTX_ALL, CoCreateInstance, StructuredStorage::*},
            Threading::{CreateEventW, WaitForSingleObject},
            Variant::VT_BLOB,
        },
    },
    core::HSTRING,
};

const RATE: usize = 48000;
struct Event(HANDLE);
impl Drop for Event {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
struct Running(ISpatialAudioObjectRenderStream);
impl Drop for Running {
    fn drop(&mut self) {
        unsafe {
            let _ = self.0.Stop();
        }
    }
}
fn client(id: &str) -> windows::core::Result<ISpatialAudioClient> {
    // Caller holds an MTA guard and supplies a physical endpoint ID.
    unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        en.GetDevice(&HSTRING::from(id))?.Activate(CLSCTX_ALL, None)
    }
}
fn physical() -> Result<String, String> {
    super::routed_output_id()
        .map(Ok)
        .unwrap_or_else(auto_physical_endpoint_id)
}
fn format() -> WAVEFORMATEX {
    WAVEFORMATEX {
        wFormatTag: 3,
        nChannels: 1,
        nSamplesPerSec: RATE as u32,
        nAvgBytesPerSec: RATE as u32 * 4,
        nBlockAlign: 4,
        wBitsPerSample: 32,
        cbSize: 0,
    }
}
pub fn probe() -> Result<String, String> {
    let _com = ComGuard::enter()?;
    let id = physical()?;
    let mix = wasapi::DeviceEnumerator::new()
        .and_then(|en| en.get_device(&id))
        .and_then(|d| d.get_iaudioclient())
        .and_then(|c| c.get_mixformat())
        .map_err(|e| e.to_string())?;
    let channels = mix.get_nchannels() as usize;
    let mask = mix.get_dwchannelmask();
    let (n, layout) = super::live::render_layout(channels, mask);
    let bed = match (n, layout) {
        (12, _) => "7.1.4",
        (8, crate::CHANNEL_MASK_7_1) => "7.1",
        (8, _) => "5.1.2",
        (6, _) => "5.1",
        (1, _) => "mono",
        _ if channels > 2 || (mask != 0 && mask != layout) => "stereo (unsupported layout)",
        _ => "stereo",
    };
    let spatial = match client(&id) {
        Ok(c) => unsafe {
            match c.GetMaxDynamicObjectCount() {
                Ok(0) => "No dynamic objects available".into(),
                Ok(n) if c.IsAudioObjectFormatSupported(&format()).is_ok() => {
                    format!("{n} dynamic objects · 48 kHz float")
                }
                Ok(_) => "Object format unsupported".into(),
                Err(e) => format!("Spatial audio unavailable ({})", e.code()),
            }
        },
        Err(e) => format!("Spatial audio unavailable ({})", e.code()),
    };
    let device = crate::device_format::read(&id)
        .map(|f| format!("{}-bit {} · {} Hz", f.bits, if f.float { "float" } else { "PCM" }, f.rate))
        .unwrap_or_else(|| "unknown".into());
    Ok(format!(
        "Device {device} · mix {} Hz · {channels} ch · mask {mask:#x} · PCM {bed} · {spatial}",
        mix.get_samplespersec()
    ))
}

fn open(id: &str, event: HANDLE) -> Result<Running, String> {
    let client = client(id).map_err(|e| e.to_string())?;
    // The BLOB borrows params and format only for the synchronous activation call.
    // Event is owned by the caller until after the stream has stopped.
    unsafe {
        if client
            .GetMaxDynamicObjectCount()
            .map_err(|e| e.to_string())?
            == 0
        {
            return Err("No dynamic objects. Check Windows Spatial sound for this output.".into());
        }
        let format = format();
        client
            .IsAudioObjectFormatSupported(&format)
            .map_err(|e| e.to_string())?;
        let mut params = SpatialAudioObjectRenderStreamActivationParams {
            ObjectFormat: &format,
            StaticObjectTypeMask: AudioObjectType_None,
            MinDynamicObjectCount: 1,
            MaxDynamicObjectCount: 1,
            Category: AudioCategory_Media,
            EventHandle: event,
            NotifyObject: ManuallyDrop::new(None),
        };
        let blob = BLOB {
            cbSize: std::mem::size_of_val(&params) as u32,
            pBlobData: std::ptr::addr_of_mut!(params).cast(),
        };
        // PROPVARIANT's Drop calls PropVariantClear. This BLOB points to borrowed
        // stack data, not CoTaskMemAlloc memory. Never let COM free the borrow.
        let variant = ManuallyDrop::new(PROPVARIANT {
            Anonymous: PROPVARIANT_0 {
                Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 {
                    vt: VT_BLOB,
                    Anonymous: PROPVARIANT_0_0_0 { blob },
                    ..Default::default()
                }),
            },
        });
        let stream: ISpatialAudioObjectRenderStream = client
            .ActivateSpatialAudioStream(&*variant)
            .map_err(|e| e.to_string())?;
        stream.Start().map_err(|e| e.to_string())?;
        Ok(Running(stream))
    }
}

fn mono_at(input: &[f32], channels: usize, rate: u32, frame: usize) -> f32 {
    let src = frame as f64 * rate as f64 / RATE as f64;
    let read = |i: usize| {
        let base = i.min(input.len() / channels - 1) * channels;
        let avg = input[base..base + channels].iter().sum::<f32>() / channels as f32;
        if avg.is_finite() {
            avg.clamp(-1., 1.)
        } else {
            0.
        }
    };
    let a = read(src as usize);
    a + (read(src as usize + 1) - a) * src.fract() as f32
}

/// Return false only before the first submitted block, so a fallback never repeats speech.
pub fn play_voice(
    id: &str,
    input: &[f32],
    rate: u32,
    channels: usize,
    cancelled: impl Fn() -> bool,
) -> Result<bool, String> {
    if rate == 0 || channels == 0 || input.len() < channels {
        return Ok(false);
    }
    let frames = (input.len() / channels * RATE).div_ceil(rate as usize);
    let mut submitted = false;
    match render(
        id,
        frames,
        |f| mono_at(input, channels, rate, f),
        |_| [0., 0., -1.],
        cancelled,
        &mut submitted,
    ) {
        Ok(()) => Ok(true),
        Err(_) if !submitted => Ok(false),
        Err(e) => Err(e),
    }
}

pub fn demo() -> Result<String, String> {
    let _com = ComGuard::enter()?;
    let id = physical()?;
    let frames = 2 * RATE;
    let tau = std::f32::consts::TAU;
    render(
        &id,
        frames,
        |i| {
            let fade = (i.min(frames - i) as f32 / 2400.).min(1.);
            (i as f32 * (tau * 480. / RATE as f32)).sin() * 0.008 * fade
        },
        |t| {
            [
                (t * tau).sin(),
                0.6 * (t * std::f32::consts::PI).sin(),
                -(t * tau).cos(),
            ]
        },
        || false,
        &mut false,
    )?;
    Ok("Windows rendered a moving object".into())
}

fn render(
    id: &str,
    frames: usize,
    sample: impl Fn(usize) -> f32,
    position: impl Fn(f32) -> [f32; 3],
    cancelled: impl Fn() -> bool,
    submitted: &mut bool,
) -> Result<(), String> {
    let _com = ComGuard::enter()?;
    let event =
        Event(unsafe { CreateEventW(None, false, false, None) }.map_err(|e| e.to_string())?);
    let running = open(id, event.0)?;
    let stream = &running.0;
    let mut object: Option<ISpatialAudioObject> = None;
    let mut offset = 0;
    let start = Instant::now();
    let timeout = Duration::from_secs_f64(frames as f64 / RATE as f64 + 2.);
    // Each successful Begin must be paired with End, even on a COM error.
    unsafe {
        while offset < frames {
            if cancelled() {
                return Ok(());
            }
            if start.elapsed() > timeout || WaitForSingleObject(event.0, 500) != WAIT_OBJECT_0 {
                return Err("Windows object stream timed out".into());
            }
            let (mut available, mut count) = (0, 0);
            stream
                .BeginUpdatingAudioObjects(&mut available, &mut count)
                .map_err(|e| e.to_string())?;
            let used = (count as usize).min(frames - offset);
            let update = (|| -> Result<(), String> {
                if count == 0 {
                    return Ok(());
                }
                if object.is_none() {
                    if available == 0 {
                        return Err("No dynamic object slot".into());
                    }
                    object = Some(
                        stream
                            .ActivateSpatialAudioObject(AudioObjectType_Dynamic)
                            .map_err(|e| e.to_string())?,
                    );
                }
                let obj = object.as_ref().unwrap();
                let [x, y, z] = position(offset as f32 / frames as f32);
                obj.SetPosition(x, y, z).map_err(|e| e.to_string())?;
                obj.SetVolume(1.).map_err(|e| e.to_string())?;
                let (mut ptr, mut bytes) = (std::ptr::null_mut(), 0);
                obj.GetBuffer(&mut ptr, &mut bytes)
                    .map_err(|e| e.to_string())?;
                if ptr.is_null() || bytes as usize != count as usize * 4 {
                    return Err("Invalid spatial audio buffer".into());
                }
                // The writable COM buffer is valid only until EndUpdatingAudioObjects.
                let buf = std::slice::from_raw_parts_mut(ptr, bytes as usize);
                for (i, dst) in buf.chunks_exact_mut(4).enumerate() {
                    let value = if i < used { sample(offset + i) } else { 0. };
                    dst.copy_from_slice(&value.to_le_bytes());
                }
                if offset + used == frames {
                    obj.SetEndOfStream(used as u32).map_err(|e| e.to_string())?;
                }
                Ok(())
            })();
            let end = stream.EndUpdatingAudioObjects();
            update?;
            end.map_err(|e| e.to_string())?;
            offset += used;
            *submitted |= used > 0;
        }
        drop(object);
        let _ = WaitForSingleObject(event.0, 100);
    }
    Ok(())
}

#[test]
fn object_resampling_is_bounded() {
    assert_eq!(mono_at(&[1., -1., 0.5, 0.5], 2, 24000, 1), 0.25);
    assert_eq!(mono_at(&[0., 0.25], 1, 24000, 3), 0.25);
    assert_eq!(mono_at(&[f32::NAN], 1, 48000, 0), 0.);
}

#[test]
#[ignore = "Requires spatial audio enabled on the physical output. Renders 200 ms of silence."]
fn windows_dynamic_object_stream() {
    let _com = ComGuard::enter().unwrap();
    let id = physical().unwrap();
    let mut submitted = false;
    render(
        &id,
        RATE / 5,
        |_| 0.,
        |t| [t - 0.5, t, -1.],
        || false,
        &mut submitted,
    )
    .unwrap();
    assert!(submitted);
    assert!(play_voice(&id, &[0.; 4410], 44100, 1, || false).unwrap());
}

#[cfg(test)]
#[path = "spatial_measurement.rs"]
mod measurement;
