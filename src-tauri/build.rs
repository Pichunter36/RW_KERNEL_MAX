// Required by Tauri 2 for native Windows resource and capability generation.
// The separate MSVC C object makes DirectX Agility exports authoritative at
// PE level, instead of depending on linker directives for Rust static data.
fn main() {
    tauri_build::build();
    // S190: original C generator, local C++ callback/FFI adapter. No network.
    let vendor = "../vendor/mikktspace";
    let adapter = "../engine/rw_material_system/native/mikk";
    for name in ["mikktspace.c", "mikktspace.h"] {
        println!("cargo:rerun-if-changed={vendor}/{name}");
    }
    for name in ["rw_mikk_corner_adapter.h", "rw_mikk_upstream.cpp", "rw_mikk_ffi.h", "rw_mikk_ffi.cpp"] {
        println!("cargo:rerun-if-changed={adapter}/{name}");
    }
    cc::Build::new().cpp(true).include(vendor)
        .file(format!("{adapter}/rw_mikk_upstream.cpp"))
        .file(format!("{adapter}/rw_mikk_ffi.cpp"))
        .flag_if_supported("-std=c++17").flag_if_supported("/std:c++17")
        .flag_if_supported("/EHsc").compile("rw_mikk_adapter");
    cc::Build::new().file(format!("{vendor}/mikktspace.c"))
        .flag_if_supported("-std=c99").compile("rw_mikktspace_original");
    println!("cargo:rerun-if-changed=agility_exports.c");

    let windows_msvc = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() == "windows"
        && std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default() == "msvc";
    if windows_msvc {
        println!("cargo:rerun-if-changed=windows_host/rw_texture_wic.cpp");
        cc::Build::new().cpp(true).file("windows_host/rw_texture_wic.cpp")
            .flag_if_supported("/std:c++17").flag_if_supported("/EHsc").compile("rw_texture_wic");
        println!("cargo:rustc-link-lib=windowscodecs");
        println!("cargo:rustc-link-lib=ole32");
        println!("cargo:rustc-link-lib=uuid");
    }
    let native_wry = std::env::var_os("CARGO_FEATURE_NATIVE_COMPOSITION_WRY").is_some();
    if windows_msvc && native_wry {
        cc::Build::new()
            .file("agility_exports.c")
            .warnings_into_errors(true)
            .compile("rw_rt4_agility_exports");
    }
}
