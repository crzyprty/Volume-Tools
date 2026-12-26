//! Configured Windows shared device format. GetMixFormat is normally f32
//! even for 16- or 24-bit devices. Neither describes the radio codec or DAC.
use windows::{
    Win32::{
        Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, PKEY_AudioEngine_DeviceFormat},
        System::{
            Com::{CLSCTX_ALL, CoCreateInstance, STGM_READ},
            Variant::VT_BLOB,
        },
    },
    core::HSTRING,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeviceFormat {
    pub rate: u32,
    pub bits: u16,
    pub float: bool,
}

fn parse(data: &[u8]) -> Option<DeviceFormat> {
    let word = |i| Some(u16::from_le_bytes(data.get(i..i + 2)?.try_into().ok()?));
    let rate = u32::from_le_bytes(data.get(4..8)?.try_into().ok()?);
    let container = word(14)?;
    let channels = word(2)?;
    if channels == 0
        || rate == 0
        || !matches!(container, 8 | 16 | 24 | 32 | 64)
        || channels.checked_mul(container / 8)? != word(12)?
    {
        return None;
    }
    let (kind, bits) = match word(0)? {
        0xfffe => {
            // WAVEFORMATEXTENSIBLE: 22 extra bytes including subtype GUID.
            if word(16)? < 22
                || data.get(26..40)? != [0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71]
            {
                return None;
            }
            (word(24)?, word(18)?)
        }
        tag => (tag, container),
    };
    let float = match kind {
        1 if bits > 0 && bits <= container => false,
        3 if bits == container && matches!(bits, 32 | 64) => true,
        _ => return None,
    };
    Some(DeviceFormat { rate, bits, float })
}

/// Caller has initialized COM. Read only during device discovery.
pub(crate) fn read(id: &str) -> Option<DeviceFormat> {
    // SAFETY: the property store owns a complete PROPVARIANT value returned
    // to this scope. Only borrow its VT_BLOB bytes before dropping the value.
    unsafe {
        let en: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = en.GetDevice(&HSTRING::from(id)).ok()?;
        let props = device.OpenPropertyStore(STGM_READ).ok()?;
        let value = props.GetValue(&PKEY_AudioEngine_DeviceFormat).ok()?;
        let v = &value.Anonymous.Anonymous;
        if v.vt != VT_BLOB {
            return None;
        }
        let blob = &v.Anonymous.blob;
        if blob.pBlobData.is_null() {
            return None;
        }
        let bytes = std::slice::from_raw_parts(blob.pBlobData, blob.cbSize.min(40) as usize);
        parse(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distinguishes_24_bit_device_in_32_bit_container_from_mix() {
        let mut data = [
            0xfe, 0xff, 2, 0, 0x80, 0xbb, 0, 0, 0, 0xdc, 5, 0, 8, 0, 32, 0, 22, 0, 24, 0, 3, 0, 0,
            0, 1, 0, 0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71,
        ];
        for n in 0..40 {
            assert!(parse(&data[..n]).is_none());
        }
        assert_eq!(
            parse(&data),
            Some(DeviceFormat {
                rate: 48000,
                bits: 24,
                float: false
            })
        );
        data[18] = 33;
        assert!(parse(&data).is_none());
        data[18] = 32;
        data[24] = 3;
        assert!(parse(&data).unwrap().float);
        data[39] = 0;
        assert!(parse(&data).is_none());
        data[0..2].copy_from_slice(&1u16.to_le_bytes());
        data[12] = 6;
        data[14] = 24;
        assert_eq!(parse(&data[..16]).unwrap().bits, 24);
        data[0] = 2;
        assert!(parse(&data).is_none());
    }
}
