use windows::Win32::Foundation::{PROPERTYKEY, RPC_E_CHANGED_MODE};
use windows::Win32::Media::Audio::{
    AUDIO_VOLUME_NOTIFICATION_DATA, DEVICE_STATE, EDataFlow, ERole,
    Endpoints::IAudioEndpointVolume, Endpoints::IAudioEndpointVolumeCallback,
    Endpoints::IAudioEndpointVolumeCallback_Impl, IMMDevice, IMMDeviceEnumerator, IMMEndpoint,
    IMMNotificationClient, IMMNotificationClient_Impl, MMDeviceEnumerator, eConsole, eMultimedia,
    eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, CoUninitialize,
};
use windows::core::{GUID, Interface, PCWSTR, implement};

const VOLUME_TOOLS_EVENT_CONTEXT: GUID = GUID::from_u128(0xe28f7c41_29a5_4a1e_9c1b_5a8d4c93b012);

/// Windows' own slider value (0..100). Using the scalar keeps the app's number identical to
/// the Windows flyout and makes each Fn key press a constant 2-point step.
fn percent_to_scalar(percent: u16) -> f32 {
    f32::from(percent.min(100)) / 100.0
}

fn scalar_to_percent(scalar: f32) -> u16 {
    if !scalar.is_finite() {
        return 0;
    }
    (scalar.clamp(0.0, 1.0) * 100.0).round() as u16
}

pub struct ComMtaGuard {
    owned: bool,
}

impl ComMtaGuard {
    pub fn enter() -> Self {
        let result = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        Self {
            owned: owns_com_initialization(result).unwrap_or(false),
        }
    }
}

impl Drop for ComMtaGuard {
    fn drop(&mut self) {
        if self.owned {
            unsafe { CoUninitialize() };
        }
    }
}

pub(crate) fn boost_endpoint_is_active(
    endpoints: &[volume_tools_router::AudioEndpoint],
    current_endpoint_id: &str,
) -> bool {
    endpoints
        .iter()
        .any(|endpoint| endpoint.is_virtual && endpoint.id == current_endpoint_id)
}

pub struct SystemAudio {
    enumerator: Option<IMMDeviceEnumerator>,
    endpoint: Option<IAudioEndpointVolume>,
    endpoint_id: String,
    virtual_output: std::cell::Cell<Option<bool>>,
    com_initialized: bool,
}

impl SystemAudio {
    pub fn new() -> Result<Self, String> {
        let com_result = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        // The UI or worker thread may already be initialized in another COM apartment.
        // In that case COM is usable, but we do not own an initialization reference.
        let com_initialized = owns_com_initialization(com_result)?;

        let result = (|| {
            let enumerator: IMMDeviceEnumerator = unsafe {
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|error| {
                    format!("could not create Windows audio enumerator: {error}")
                })?
            };
            let device = unsafe {
                enumerator
                    .GetDefaultAudioEndpoint(eRender, eMultimedia)
                    .or_else(|_| enumerator.GetDefaultAudioEndpoint(eRender, eConsole))
                    .map_err(|error| format!("could not find the default audio output: {error}"))?
            };
            let endpoint_id = read_endpoint_id(&device)?;
            let endpoint = unsafe {
                device
                    .Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
                    .map_err(|error| format!("could not open the Windows master volume: {error}"))?
            };
            Ok((enumerator, endpoint, endpoint_id))
        })();

        match result {
            Ok((enumerator, endpoint, endpoint_id)) => Ok(Self {
                enumerator: Some(enumerator),
                endpoint: Some(endpoint),
                virtual_output: std::cell::Cell::new(None),
                endpoint_id,
                com_initialized,
            }),
            Err(error) => {
                if com_initialized {
                    unsafe { CoUninitialize() };
                }
                Err(error)
            }
        }
    }

    pub fn is_virtual_output(&self) -> bool {
        // Avoid re-enumerating devices on each key repeat. Retry transient
        // enumeration failures, and discard the cache on endpoint switch.
        if let Some(known) = self.virtual_output.get() {
            return known;
        }
        let Ok(list) = volume_tools_router::enumerate_render_endpoints() else {
            return false;
        };
        let active = boost_endpoint_is_active(&list, &self.endpoint_id);
        if list.iter().any(|e| e.id == self.endpoint_id) {
            self.virtual_output.set(Some(active));
        }
        active
    }

    pub fn endpoint_id(&self) -> &str {
        &self.endpoint_id
    }

    pub fn is_default_endpoint_current(&self) -> Result<bool, String> {
        let enumerator = self
            .enumerator
            .as_ref()
            .ok_or_else(|| "audio enumerator is unavailable".to_owned())?;
        let device = unsafe {
            enumerator
                .GetDefaultAudioEndpoint(eRender, eMultimedia)
                .or_else(|_| enumerator.GetDefaultAudioEndpoint(eRender, eConsole))
                .map_err(|error| format!("could not find the default audio output: {error}"))?
        };
        let current_id = read_endpoint_id(&device)?;
        Ok(current_id == self.endpoint_id)
    }

    pub fn state(&self) -> Result<(u16, bool), String> {
        let endpoint = self
            .endpoint
            .as_ref()
            .ok_or_else(|| "audio endpoint is unavailable".to_owned())?;
        let scalar = unsafe {
            endpoint
                .GetMasterVolumeLevelScalar()
                .map_err(|error| format!("could not read Windows master volume: {error}"))?
        };
        let muted = unsafe { endpoint.GetMute() }
            .map(|value| value.as_bool())
            .map_err(|error| format!("could not read Windows mute state: {error}"))?;
        let percent = scalar_to_percent(scalar);
        Ok((percent, muted))
    }

    /// Mirroring a DSP level must not undo a Windows mute arriving during a handoff.
    pub fn mirror_volume_percent(&self, percent: u16) -> Result<(), String> {
        let endpoint = self.endpoint.as_ref()
            .ok_or_else(|| "audio endpoint is unavailable".to_owned())?;
        unsafe {
            endpoint.SetMasterVolumeLevelScalar(
                percent_to_scalar(percent),
                &VOLUME_TOOLS_EVENT_CONTEXT,
            )
        }
        .map_err(|error| format!("could not set Windows master volume: {error}"))
    }

    pub fn set_volume_percent(&self, percent: u16) -> Result<(), String> {
        let endpoint = self
            .endpoint
            .as_ref()
            .ok_or_else(|| "audio endpoint is unavailable".to_owned())?;
        unsafe {
            if percent == 0 {
                endpoint
                    .SetMute(true, &VOLUME_TOOLS_EVENT_CONTEXT)
                    .map_err(|error| format!("could not mute Windows audio: {error}"))?;
            } else {
                let muted = endpoint.GetMute()
                    .map_err(|error| format!("could not read Windows mute state: {error}"))?;
                self.mirror_volume_percent(percent)?;
                if muted.as_bool() {
                    endpoint
                        .SetMute(false, &VOLUME_TOOLS_EVENT_CONTEXT)
                        .map_err(|error| format!("could not unmute Windows audio: {error}"))?;
                }
            }
        }
        Ok(())
    }

    pub fn register_volume_callback<F>(
        &self,
        on_change: F,
    ) -> Result<VolumeCallbackRegistration, String>
    where
        F: Fn(u16, bool) + Send + Sync + 'static,
    {
        let endpoint = self
            .endpoint
            .as_ref()
            .ok_or_else(|| "audio endpoint is unavailable".to_owned())?
            .clone();
        let callback: IAudioEndpointVolumeCallback = EndpointVolumeCallback { on_change }.into();
        unsafe {
            endpoint
                .RegisterControlChangeNotify(&callback)
                .map_err(|error| {
                    format!("could not subscribe to Windows volume changes: {error}")
                })?;
        }
        Ok(VolumeCallbackRegistration { endpoint, callback })
    }
}

pub struct VolumeCallbackRegistration {
    endpoint: IAudioEndpointVolume,
    callback: IAudioEndpointVolumeCallback,
}

impl Drop for VolumeCallbackRegistration {
    fn drop(&mut self) {
        unsafe {
            let _ = self.endpoint.UnregisterControlChangeNotify(&self.callback);
        }
    }
}

#[implement(IAudioEndpointVolumeCallback)]
struct EndpointVolumeCallback<F>
where
    F: Fn(u16, bool) + Send + Sync + 'static,
{
    on_change: F,
}

impl<F> IAudioEndpointVolumeCallback_Impl for EndpointVolumeCallback_Impl<F>
where
    F: Fn(u16, bool) + Send + Sync + 'static,
{
    fn OnNotify(&self, pnotify: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> windows::core::Result<()> {
        if let Some(data) = unsafe { pnotify.as_ref() }
            && data.guidEventContext != VOLUME_TOOLS_EVENT_CONTEXT
        {
            let percent = scalar_to_percent(data.fMasterVolume);
            let muted = data.bMuted.as_bool();
            (self.on_change)(percent, muted);
        }
        Ok(())
    }
}

pub fn register_endpoint_notifications<F>(
    on_render_event: F,
) -> Result<EndpointNotificationRegistration, String>
where
    F: Fn(bool) + Send + Sync + 'static,
{
    let enumerator: IMMDeviceEnumerator = unsafe {
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
            .map_err(|error| format!("could not create Windows audio enumerator: {error}"))?
    };
    let client: IMMNotificationClient = EndpointNotificationClient {
        enumerator: enumerator.clone(),
        on_render_event,
    }
    .into();
    unsafe {
        enumerator
            .RegisterEndpointNotificationCallback(&client)
            .map_err(|error| {
                format!("could not subscribe to Windows audio device changes: {error}")
            })?;
    }
    Ok(EndpointNotificationRegistration { enumerator, client })
}

pub struct EndpointNotificationRegistration {
    enumerator: IMMDeviceEnumerator,
    client: IMMNotificationClient,
}

impl Drop for EndpointNotificationRegistration {
    fn drop(&mut self) {
        unsafe {
            let _ = self
                .enumerator
                .UnregisterEndpointNotificationCallback(&self.client);
        }
    }
}

#[implement(IMMNotificationClient)]
struct EndpointNotificationClient<F>
where
    F: Fn(bool) + Send + Sync + 'static,
{
    enumerator: IMMDeviceEnumerator,
    on_render_event: F,
}

impl<F> IMMNotificationClient_Impl for EndpointNotificationClient_Impl<F>
where
    F: Fn(bool) + Send + Sync + 'static,
{
    fn OnDeviceStateChanged(
        &self,
        pwstrdeviceid: &PCWSTR,
        _dwnewstate: DEVICE_STATE,
    ) -> windows::core::Result<()> {
        if is_render_device(&self.enumerator, *pwstrdeviceid) == Some(true) {
            (self.on_render_event)(false);
        }
        Ok(())
    }

    fn OnDeviceAdded(&self, pwstrdeviceid: &PCWSTR) -> windows::core::Result<()> {
        if is_render_device(&self.enumerator, *pwstrdeviceid) == Some(true) {
            (self.on_render_event)(false);
        }
        Ok(())
    }

    fn OnDeviceRemoved(&self, pwstrdeviceid: &PCWSTR) -> windows::core::Result<()> {
        // Removed devices may already be gone from GetDevice; only skip known capture mics.
        if is_render_device(&self.enumerator, *pwstrdeviceid) != Some(false) {
            (self.on_render_event)(false);
        }
        Ok(())
    }

    fn OnDefaultDeviceChanged(
        &self,
        flow: EDataFlow,
        role: ERole,
        _pwstrdefaultdeviceid: &PCWSTR,
    ) -> windows::core::Result<()> {
        if flow == eRender && (role == eConsole || role == eMultimedia) {
            (self.on_render_event)(true);
        }
        Ok(())
    }

    fn OnPropertyValueChanged(
        &self,
        _pwstrdeviceid: &PCWSTR,
        _key: &PROPERTYKEY,
    ) -> windows::core::Result<()> {
        Ok(())
    }
}

fn is_render_device(enumerator: &IMMDeviceEnumerator, device_id: PCWSTR) -> Option<bool> {
    if device_id.is_null() {
        return None;
    }
    unsafe {
        let device = enumerator.GetDevice(device_id).ok()?;
        let endpoint = device.cast::<IMMEndpoint>().ok()?;
        let flow = endpoint.GetDataFlow().ok()?;
        Some(flow == eRender)
    }
}

pub fn read_endpoint_id(device: &IMMDevice) -> Result<String, String> {
    let raw_id = unsafe {
        device
            .GetId()
            .map_err(|error| format!("could not read Windows audio device ID: {error}"))?
    };
    let decoded = unsafe { raw_id.to_string() };
    unsafe { CoTaskMemFree(Some(raw_id.0.cast())) };
    decoded.map_err(|error| format!("could not decode Windows audio device ID: {error}"))
}

fn owns_com_initialization(result: windows::core::HRESULT) -> Result<bool, String> {
    if result == RPC_E_CHANGED_MODE {
        return Ok(false);
    }
    result
        .ok()
        .map(|()| true)
        .map_err(|error| format!("could not initialize Windows audio COM: {error}"))
}

impl Drop for SystemAudio {
    fn drop(&mut self) {
        self.endpoint.take();
        self.enumerator.take();
        if self.com_initialized {
            unsafe { CoUninitialize() };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::{E_FAIL, S_FALSE, S_OK};

    #[test]
    fn balances_only_owned_com_initializations() {
        assert_eq!(owns_com_initialization(S_OK), Ok(true));
        assert_eq!(owns_com_initialization(S_FALSE), Ok(true));
        assert_eq!(owns_com_initialization(RPC_E_CHANGED_MODE), Ok(false));
        assert!(owns_com_initialization(E_FAIL).is_err());
    }

    #[test]
    fn volume_percent_matches_the_windows_slider_scalar() {
        for percent in [0_u16, 1, 2, 45, 50, 98, 100] {
            assert_eq!(scalar_to_percent(percent_to_scalar(percent)), percent);
        }
        assert_eq!(percent_to_scalar(400), 1.0);
        assert_eq!(scalar_to_percent(0.98), 98);
        assert_eq!(scalar_to_percent(f32::NAN), 0);
    }
}
