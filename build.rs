#[path = "build_resources.rs"]
mod win32_res;

use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=assets/icons/windows/VolumeTools.ico");
    println!("cargo:rerun-if-changed=build_resources.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR should be set"));
    let ico_bytes = fs::read("assets/icons/windows/VolumeTools.ico")
        .expect("assets/icons/windows/VolumeTools.ico should exist");
    let meta = win32_res::PeMetadata {
        file_description: "Volume Tools Audio Controller",
        internal_name: "VolumeTools",
        original_filename: "VolumeTools.exe",
        product_name: "Volume Tools",
        version_quad: [1, 3, 10, 0],
        version_text: "1.3.10.0",
        assembly_name: "VolumeTools.App",
        require_admin: false,
    };
    let res_bytes = win32_res::build_win32_resources(&ico_bytes, &meta);
    let res_path = out_dir.join("volume-tools.res");
    fs::write(&res_path, res_bytes).expect("failed to write Windows resource file");
    println!("cargo:rustc-link-arg-bin=volume-tools=/MANIFEST:NO");
    println!(
        "cargo:rustc-link-arg-bin=volume-tools={}",
        res_path.display()
    );
}
