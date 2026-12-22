use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE,
};
use windows::core::{PCWSTR, w};
use winreg::RegKey;
use winreg::enums::HKEY_CURRENT_USER;

const ADVANCED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

pub fn toggle_size() -> Result<(), String> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(ADVANCED)
        .map_err(|error| error.to_string())?;
    let size = key.get_value::<u32, _>("TaskbarSize").ok();
    let preference = key.get_value::<u32, _>("IconSizePreference").ok();
    let small = size == Some(1) || preference == Some(0);
    key.set_value("IconSizePreference", &u32::from(small))
        .map_err(|error| error.to_string())?;
    match key.set_value("TaskbarSize", &u32::from(!small)) {
        Ok(()) => {
            refresh_taskbar(w!("TraySettings"));
            Ok(())
        }
        Err(error) => {
            let _ = match preference {
                Some(previous) => key.set_value("IconSizePreference", &previous),
                None => key.delete_value("IconSizePreference"),
            };
            Err(error.to_string())
        }
    }
}

pub fn toggle_accent() -> Result<(), String> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(PERSONALIZE)
        .map_err(|error| error.to_string())?;
    if key.get_value::<u32, _>("SystemUsesLightTheme").unwrap_or(1) != 0 {
        return Err("Taskbar accent requires Windows dark mode.".into());
    }
    let enabled = key.get_value::<u32, _>("ColorPrevalence").unwrap_or(0) != 0;
    key.set_value("ColorPrevalence", &u32::from(!enabled))
        .map_err(|error| error.to_string())?;
    refresh_taskbar(w!("ImmersiveColorSet"));
    Ok(())
}

fn refresh_taskbar(setting: PCWSTR) {
    let target = unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }.unwrap_or(HWND_BROADCAST);
    unsafe {
        let _ = SendMessageTimeoutW(
            target,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(setting.as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            300,
            None,
        );
    }
}
