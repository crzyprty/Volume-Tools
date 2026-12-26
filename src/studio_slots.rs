#[cfg(test)]
thread_local! {
    static STUDIO: std::cell::RefCell<std::collections::HashMap<usize, String>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

// Store the full slider precision in one value. DSP packing rounds to 8 bits.
pub(crate) fn save_studio_slot(
    mode: usize,
    (p, room, elevation): super::StudioProfile,
) -> std::io::Result<()> {
    let fields = [
        p.side_expansion,
        p.wet_gain,
        p.reverb_feedback,
        p.reverb_damp,
        p.sub_bass_gain,
        p.vocal_focus_gain,
        p.cross_bleed,
        p.early_refl_gain,
    ];
    let value = serde_json::to_string(&(fields, room, elevation))?;
    #[cfg(test)]
    {
        STUDIO.with(|slots| slots.borrow_mut().insert(mode, value));
        Ok(())
    }
    #[cfg(not(test))]
    {
        let (key, _) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .create_subkey(r"Software\Volume Tools")?;
        key.set_value(format!("StudioPreset{mode}"), &value)
    }
}

pub(crate) fn studio_slot(mode: usize) -> Option<super::StudioProfile> {
    #[cfg(test)]
    let value = STUDIO.with(|slots| slots.borrow().get(&mode).cloned())?;
    #[cfg(not(test))]
    let value: String = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Volume Tools")
        .ok()?
        .get_value(format!("StudioPreset{mode}"))
        .ok()?;
    let (fields, room, elevation): ([f32; 8], u32, u8) = serde_json::from_str(&value).ok()?;
    let [
        side_expansion,
        wet_gain,
        reverb_feedback,
        reverb_damp,
        sub_bass_gain,
        vocal_focus_gain,
        cross_bleed,
        early_refl_gain,
    ] = fields;
    let profile = volume_boss_dsp::Sound3dModeProfile {
        side_expansion,
        wet_gain,
        reverb_feedback,
        reverb_damp,
        sub_bass_gain,
        vocal_focus_gain,
        cross_bleed,
        early_refl_gain,
    };
    Some((profile, room.clamp(1, 100), elevation.min(201)))
}
