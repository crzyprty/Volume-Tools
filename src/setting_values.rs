//! DWORD preferences. Unit tests never depend on the current user's registry.
#[cfg(test)]
thread_local! {
    static VALUES: std::cell::RefCell<std::collections::HashMap<&'static str, u32>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

pub(crate) fn read(name: &str) -> Option<u32> {
    #[cfg(test)]
    {
        VALUES.with(|values| values.borrow().get(name).copied())
    }
    #[cfg(not(test))]
    {
        winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .open_subkey(r"Software\Volume Tools")
            .ok()?
            .get_value(name)
            .ok()
    }
}

pub(crate) fn write(name: &'static str, value: u32) {
    #[cfg(test)]
    VALUES.with(|values| {
        values.borrow_mut().insert(name, value);
    });
    #[cfg(not(test))]
    if let Ok((key, _)) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .create_subkey(r"Software\Volume Tools")
    {
        let _ = key.set_value(name, &value);
    }
}
