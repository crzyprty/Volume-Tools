//! Read-only diagnostic: endpoint and Volume Tools session levels. No audio capture.
#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    use windows::Win32::Media::Audio::{
        Endpoints::{IAudioEndpointVolume, IAudioMeterInformation},
        IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume,
        MMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
    use windows::core::{HSTRING, Interface};
    wasapi::initialize_mta().ok()?;
    let endpoints = volume_tools_router::enumerate_render_endpoints().unwrap();
    unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        for ep in endpoints {
            let dev = en.GetDevice(&HSTRING::from(&ep.id))?;
            let volume: IAudioEndpointVolume = dev.Activate(CLSCTX_ALL, None)?;
            let meter = dev
                .Activate::<IAudioMeterInformation>(CLSCTX_ALL, None)
                .ok();
            let (mut low, mut high, mut step) = (0.0, 0.0, 0.0);
            volume.GetVolumeRange(&mut low, &mut high, &mut step)?;
            let mask = volume.QueryHardwareSupport()?;
            println!(
                "Range {low}..{high} dB, step={step}, hardware volume={} mute={} meter={}",
                mask & 1 != 0,
                mask & 2 != 0,
                mask & 4 != 0
            );
            println!(
                "{} default={} level={:.1}% ({:.2} dB, max={high} dB), mute={}",
                if ep.is_virtual { "Virtual" } else { "Physical" },
                ep.is_default,
                volume.GetMasterVolumeLevelScalar()? * 100.0,
                volume.GetMasterVolumeLevel()?,
                volume.GetMute()?.as_bool()
            );
            if ep.is_virtual {
                continue;
            }
            let sessions_result = (|| -> windows::core::Result<()> {
                let mgr: IAudioSessionManager2 = dev.Activate(CLSCTX_ALL, None)?;
                let sessions = mgr.GetSessionEnumerator()?;
                for i in 0..sessions.GetCount()? {
                    let control = sessions.GetSession(i)?;
                    let ctl: IAudioSessionControl2 = control.cast()?;
                    let id = ctl.GetSessionIdentifier()?;
                    let is_tools = id
                        .to_string()
                        .unwrap_or_default()
                        .to_ascii_lowercase()
                        .contains("volumetools.exe");
                    windows::Win32::System::Com::CoTaskMemFree(Some(id.as_ptr().cast()));
                    if !is_tools {
                        continue;
                    }
                    let vol: ISimpleAudioVolume = control.cast()?;
                    println!(
                        "Volume Tools session level={:.1}%, mute={}",
                        vol.GetMasterVolume()? * 100.0,
                        vol.GetMute()?.as_bool()
                    );
                }
                Ok(())
            })();
            if let Err(err) = sessions_result {
                eprintln!("Session levels unavailable: {err}");
            }
            if let Some(meter) = meter {
                for _ in 0..5 {
                    let mut peak = 0.0f32;
                    for _ in 0..40 {
                        peak = peak.max(meter.GetPeakValue()?);
                        std::thread::sleep(std::time::Duration::from_millis(10));
                    }
                    println!(
                        "Physical meter={peak:.5}, level={:.2} dB",
                        volume.GetMasterVolumeLevel()?
                    );
                }
            }
        }
    }
    Ok(())
}

#[cfg(not(windows))]
fn main() {}
