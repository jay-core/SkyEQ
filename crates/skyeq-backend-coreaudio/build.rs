//! Compiles SkyEQ's Core Audio door, `src/coreaudio.m`, on macOS only, and
//! links Apple's audio frameworks (card R-13). Other systems build an empty
//! crate.

fn main() {
    println!("cargo:rerun-if-changed=src/coreaudio.m");
    let macos = std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "macos");
    if !macos {
        return;
    }
    cc::Build::new()
        .file("src/coreaudio.m")
        .flag("-fobjc-arc")
        .flag("-Wall")
        .flag("-Wextra")
        .flag("-Wno-unused-parameter")
        .compile("skyeq_coreaudio");
    for framework in ["CoreAudio", "AudioToolbox", "Foundation", "CoreFoundation"] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
}
