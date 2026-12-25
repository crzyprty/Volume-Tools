#[path = "../../build_resources.rs"]
mod win32_res;

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    println!("cargo:rerun-if-changed=../../build_resources.rs");
    println!("cargo:rerun-if-changed=../../assets/icons/windows/VolumeTools.ico");
    let metadata = win32_res::PeMetadata {
        file_description: "Volume Tools Speech Recognition",
        internal_name: "volume-tools-asr",
        original_filename: "volume-tools-asr.exe",
        product_name: "Volume Tools",
        version_quad: [
            env!("CARGO_PKG_VERSION_MAJOR").parse().unwrap(),
            env!("CARGO_PKG_VERSION_MINOR").parse().unwrap(),
            env!("CARGO_PKG_VERSION_PATCH").parse().unwrap(),
            0,
        ],
        version_text: concat!(env!("CARGO_PKG_VERSION"), ".0"),
        assembly_name: "VolumeTools.ASR",
        require_admin: false,
    };
    let icon = include_bytes!("../../assets/icons/windows/VolumeTools.ico");
    let path = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("asr.res");
    std::fs::write(&path, win32_res::build_win32_resources(icon, &metadata)).unwrap();
    println!("cargo:rustc-link-arg-bin=volume-tools-asr=/MANIFEST:NO");
    println!("cargo:rustc-link-arg-bin=volume-tools-asr={}", path.display());
}
