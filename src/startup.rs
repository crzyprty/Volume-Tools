use std::io::{self, ErrorKind};

use winreg::RegKey;
use winreg::enums::HKEY_CURRENT_USER;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const STARTUP_APPROVED_RUN_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const VALUE_NAME: &str = "Volume Tools";

pub fn is_enabled() -> io::Result<bool> {
    let current_exe = std::env::current_exe()?;
    let current_exe = current_exe.to_string_lossy();
    let user = RegKey::predef(HKEY_CURRENT_USER);
    let run = match user.open_subkey(RUN_KEY) {
        Ok(run) => run,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    };
    let approved = match user.open_subkey(STARTUP_APPROVED_RUN_KEY) {
        Ok(key) => Some(key),
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };

    let Some(saved) = run.get_value::<String, _>(VALUE_NAME).ok() else {
        return Ok(false);
    };
    Ok(command_targets_exe(&saved, &current_exe)
        && !is_startup_approved_disabled(approved.as_ref(), VALUE_NAME))
}

pub fn set_enabled(enabled: bool) -> Result<(), String> {
    let user = RegKey::predef(HKEY_CURRENT_USER);
    let (run, _) = user
        .create_subkey(RUN_KEY)
        .map_err(|error| format!("Could not open Windows startup settings: {error}"))?;

    if enabled {
        let command = startup_command()
            .map_err(|error| format!("Could not find the Volume Tools executable: {error}"))?;
        run.set_value(VALUE_NAME, &command)
            .map_err(|error| format!("Could not enable launch on startup: {error}"))?;
        if let Ok(approved) = user.open_subkey_with_flags(
            STARTUP_APPROVED_RUN_KEY,
            winreg::enums::KEY_READ | winreg::enums::KEY_WRITE,
        ) {
            delete_value_if_present(&approved, VALUE_NAME)?;
        }
        Ok(())
    } else {
        delete_value_if_present(&run, VALUE_NAME)?;
        if let Ok(approved) = user.open_subkey_with_flags(
            STARTUP_APPROVED_RUN_KEY,
            winreg::enums::KEY_READ | winreg::enums::KEY_WRITE,
        ) {
            delete_value_if_present(&approved, VALUE_NAME)?;
        }
        Ok(())
    }
}

fn is_startup_approved_disabled(approved: Option<&RegKey>, name: &str) -> bool {
    let Some(approved) = approved else {
        return false;
    };
    let Ok(value) = approved.get_raw_value(name) else {
        return false;
    };
    startup_approved_bytes_disabled(&value.bytes)
}

fn startup_approved_bytes_disabled(bytes: &[u8]) -> bool {
    // Windows StartupApproved\Run stores a binary record whose first byte has bit 0 set when disabled.
    bytes.first().is_some_and(|byte| (byte & 1) != 0)
}

fn command_targets_exe(saved_command: &str, current_exe: &str) -> bool {
    let normalized = saved_command.trim().trim_matches('"');
    let expected = current_exe.trim().trim_matches('"');
    normalized.eq_ignore_ascii_case(expected) || normalized.to_lowercase() == expected.to_lowercase()
}

fn delete_value_if_present(run: &RegKey, name: &str) -> Result<(), String> {
    match run.delete_value(name) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!(
            "Could not update launch-on-startup setting: {error}"
        )),
    }
}

fn startup_command() -> io::Result<String> {
    Ok(format!("\"{}\"", std::env::current_exe()?.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_command_quotes_the_executable_path() {
        let command = startup_command().expect("the test executable path should be available");
        assert!(command.starts_with('"'));
        assert!(command.ends_with('"'));
    }

    #[test]
    fn startup_approved_binary_bit_zero_controls_disabled_state() {
        assert!(!startup_approved_bytes_disabled(&[]));
        assert!(!startup_approved_bytes_disabled(&[0x02, 0x00, 0x00, 0x00]));
        assert!(startup_approved_bytes_disabled(&[0x03, 0x00, 0x00, 0x00]));
        assert!(startup_approved_bytes_disabled(&[0x01]));
    }

    #[test]
    fn startup_command_matching_handles_quotes_and_case() {
        assert!(command_targets_exe(
            r#""C:\Program Files\Volume Tools\volume-tools.exe""#,
            r"c:\program files\volume tools\Volume-Tools.EXE"
        ));
        assert!(command_targets_exe(
            r"C:\Program Files\Volume Tools\volume-tools.exe",
            r"C:\Program Files\Volume Tools\volume-tools.exe"
        ));
        assert!(command_targets_exe(
            r#""C:\Users\Özgür Çağdaş\AppData\Local\Volume Tools\VolumeTools.exe""#,
            r"c:\users\özgür çağdaş\appdata\local\volume tools\volumetools.exe"
        ));
        assert!(!command_targets_exe(
            r#""C:\Other\volume-tools.exe""#,
            r"C:\Program Files\Volume Tools\volume-tools.exe"
        ));
    }
}
