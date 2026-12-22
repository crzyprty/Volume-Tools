use std::iter;

pub struct PeMetadata<'a> {
    pub file_description: &'a str,
    pub internal_name: &'a str,
    pub original_filename: &'a str,
    pub product_name: &'a str,
    pub version_quad: [u16; 4],
    pub version_text: &'a str,
    pub assembly_name: &'a str,
    pub require_admin: bool,
}

pub fn build_win32_resources(ico: &[u8], meta: &PeMetadata<'_>) -> Vec<u8> {
    let mut out = Vec::new();
    // Win32 .res files start with an empty 32-byte dummy resource header.
    push_resource(&mut out, 0, 0, 0x0000, 0x0000, &[]);

    append_icon_resources(&mut out, ico);

    let version_bytes = build_version_info(meta);
    push_resource(&mut out, 16, 1, 0x0030, 0x0409, &version_bytes);

    let manifest_bytes = build_manifest_xml(meta);
    push_resource(&mut out, 24, 1, 0x1030, 0x0409, manifest_bytes.as_bytes());

    out
}

fn append_icon_resources(out: &mut Vec<u8>, ico: &[u8]) {
    assert!(ico.len() >= 6, "invalid ICO header");
    assert_eq!(ico[0..4], [0, 0, 1, 0], "unexpected ICO header signature");
    let count = u16::from_le_bytes([ico[4], ico[5]]);
    assert!(count > 0, "ICO contains no icon images");
    let dir_end = usize::from(count)
        .checked_mul(16)
        .and_then(|bytes| 6_usize.checked_add(bytes))
        .expect("ICO directory size overflow");
    assert!(ico.len() >= dir_end, "truncated ICO directory");

    let mut group = Vec::with_capacity(6 + usize::from(count) * 14);
    group.extend_from_slice(&ico[..6]);

    for index in 0..count {
        let entry_offset = 6 + usize::from(index) * 16;
        let entry = &ico[entry_offset..entry_offset + 16];
        let bytes_in_res = u32::from_le_bytes([entry[8], entry[9], entry[10], entry[11]]) as usize;
        let image_offset =
            u32::from_le_bytes([entry[12], entry[13], entry[14], entry[15]]) as usize;
        assert!(bytes_in_res > 0, "empty ICO image entry {index}");
        assert!(
            image_offset >= dir_end,
            "ICO image entry {index} overlaps header directory"
        );
        let image_end = image_offset
            .checked_add(bytes_in_res)
            .expect("ICO image offset overflow");
        assert!(image_end <= ico.len(), "truncated ICO image data");
        let image = &ico[image_offset..image_end];

        let icon_id = index.checked_add(1).expect("too many ICO entries");
        push_resource(out, 3, icon_id, 0x1010, 0x0409, image);

        group.extend_from_slice(&entry[..12]);
        group.extend_from_slice(&icon_id.to_le_bytes());
    }

    push_resource(out, 14, 1, 0x1030, 0x0409, &group);
}

fn build_manifest_xml(meta: &PeMetadata<'_>) -> String {
    let [a, b, c, d] = meta.version_quad;
    let level = if meta.require_admin {
        "requireAdministrator"
    } else {
        "asInvoker"
    };
    format!(
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n",
            "<assembly xmlns=\"urn:schemas-microsoft-com:asm.v1\" manifestVersion=\"1.0\">\r\n",
            "  <assemblyIdentity version=\"{a}.{b}.{c}.{d}\" processorArchitecture=\"amd64\" name=\"{name}\" type=\"win32\"/>\r\n",
            "  <description>{desc}</description>\r\n",
            "  <trustInfo xmlns=\"urn:schemas-microsoft-com:asm.v3\">\r\n",
            "    <security>\r\n",
            "      <requestedPrivileges>\r\n",
            "        <requestedExecutionLevel level=\"{level}\" uiAccess=\"false\"/>\r\n",
            "      </requestedPrivileges>\r\n",
            "    </security>\r\n",
            "  </trustInfo>\r\n",
            "  <compatibility xmlns=\"urn:schemas-microsoft-com:compatibility.v1\">\r\n",
            "    <application>\r\n",
            "      <supportedOS Id=\"{{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}}\"/>\r\n",
            "      <supportedOS Id=\"{{1f676c76-80e1-4239-95bb-83d0f6d0da78}}\"/>\r\n",
            "      <supportedOS Id=\"{{4a2f28e3-53b9-4441-ba9c-d69d4a4a6e38}}\"/>\r\n",
            "      <supportedOS Id=\"{{35138b9a-5d96-4fbd-8e2d-a2440225f93a}}\"/>\r\n",
            "    </application>\r\n",
            "  </compatibility>\r\n",
            "</assembly>\r\n"
        ),
        a = a,
        b = b,
        c = c,
        d = d,
        name = meta.assembly_name,
        desc = meta.file_description,
        level = level,
    )
}

fn build_version_info(meta: &PeMetadata<'_>) -> Vec<u8> {
    let string_entries = [
        ("CompanyName", meta.product_name),
        ("FileDescription", meta.file_description),
        ("FileVersion", meta.version_text),
        ("InternalName", meta.internal_name),
        ("LegalCopyright", "Volume Tools"),
        ("OriginalFilename", meta.original_filename),
        ("ProductName", meta.product_name),
        ("ProductVersion", meta.version_text),
    ];

    let string_nodes: Vec<Vec<u8>> = string_entries
        .into_iter()
        .map(|(k, v)| {
            let val_units = utf16_nul(v);
            let mut val_bytes = Vec::with_capacity(val_units.len() * 2);
            for unit in &val_units {
                val_bytes.extend_from_slice(&unit.to_le_bytes());
            }
            encode_ver_node(k, 1, val_units.len() as u16, &val_bytes, &[])
        })
        .collect();

    let string_table = encode_ver_node("040904b0", 1, 0, &[], &string_nodes);
    let string_file_info = encode_ver_node("StringFileInfo", 1, 0, &[], &[string_table]);

    let mut translation = Vec::with_capacity(4);
    translation.extend_from_slice(&0x0409_u16.to_le_bytes());
    translation.extend_from_slice(&0x04B0_u16.to_le_bytes());
    let var_node = encode_ver_node("Translation", 0, 4, &translation, &[]);
    let var_file_info = encode_ver_node("VarFileInfo", 1, 0, &[], &[var_node]);

    let [maj, min, patch, build] = meta.version_quad;
    let ver_ms = (u32::from(maj) << 16) | u32::from(min);
    let ver_ls = (u32::from(patch) << 16) | u32::from(build);
    let fixed_info_words = [
        0xFEEF_04BD_u32, // dwSignature
        0x0001_0000_u32, // dwStrucVersion
        ver_ms,          // dwFileVersionMS
        ver_ls,          // dwFileVersionLS
        ver_ms,          // dwProductVersionMS
        ver_ls,          // dwProductVersionLS
        0x0000_003F_u32, // dwFileFlagsMask
        0x0000_0000_u32, // dwFileFlags
        0x0004_0004_u32, // dwFileOS = VOS_NT_WINDOWS32
        0x0000_0001_u32, // dwFileType = VFT_APP
        0x0000_0000_u32, // dwFileSubtype
        0x0000_0000_u32, // dwFileDateMS
        0x0000_0000_u32, // dwFileDateLS
    ];
    let mut fixed_bytes = Vec::with_capacity(52);
    for word in fixed_info_words {
        fixed_bytes.extend_from_slice(&word.to_le_bytes());
    }

    encode_ver_node(
        "VS_VERSION_INFO",
        0,
        fixed_bytes.len() as u16,
        &fixed_bytes,
        &[string_file_info, var_file_info],
    )
}

fn encode_ver_node(
    key: &str,
    value_type: u16,
    value_len: u16,
    value_bytes: &[u8],
    children: &[Vec<u8>],
) -> Vec<u8> {
    let mut buf = Vec::new();
    buf.extend_from_slice(&0_u16.to_le_bytes());
    buf.extend_from_slice(&value_len.to_le_bytes());
    buf.extend_from_slice(&value_type.to_le_bytes());
    for unit in utf16_nul(key) {
        buf.extend_from_slice(&unit.to_le_bytes());
    }
    pad4(&mut buf);
    if !value_bytes.is_empty() {
        buf.extend_from_slice(value_bytes);
    }
    if !children.is_empty() {
        pad4(&mut buf);
        for (idx, child) in children.iter().enumerate() {
            if idx > 0 {
                pad4(&mut buf);
            }
            buf.extend_from_slice(child);
        }
    }
    let len = u16::try_from(buf.len()).expect("version node exceeds 64KiB");
    buf[0..2].copy_from_slice(&len.to_le_bytes());
    buf
}

fn utf16_nul(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(iter::once(0)).collect()
}

fn pad4(buf: &mut Vec<u8>) {
    while !buf.len().is_multiple_of(4) {
        buf.push(0);
    }
}

fn push_resource(
    out: &mut Vec<u8>,
    res_type: u16,
    res_id: u16,
    memory_flags: u16,
    lang: u16,
    data: &[u8],
) {
    pad4(out);
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&32_u32.to_le_bytes());
    out.extend_from_slice(&0xFFFF_u16.to_le_bytes());
    out.extend_from_slice(&res_type.to_le_bytes());
    out.extend_from_slice(&0xFFFF_u16.to_le_bytes());
    out.extend_from_slice(&res_id.to_le_bytes());
    out.extend_from_slice(&0_u32.to_le_bytes());
    out.extend_from_slice(&memory_flags.to_le_bytes());
    out.extend_from_slice(&lang.to_le_bytes());
    out.extend_from_slice(&0_u32.to_le_bytes());
    out.extend_from_slice(&0_u32.to_le_bytes());
    out.extend_from_slice(data);
    pad4(out);
}
