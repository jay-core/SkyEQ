//! Compiles `src/outputs.cpp`, SkyEQ's view of Windows' outputs, on Windows
//! only (card R-17). Checked for Windows from another system, it compiles
//! nothing: only Windows has its headers.

fn main() {
    println!("cargo:rerun-if-changed=src/outputs.cpp");
    let target = std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows");
    let host = std::env::var("HOST").is_ok_and(|host| host.contains("windows"));
    if !target || !host {
        return;
    }
    cc::Build::new()
        .cpp(true)
        .std("c++17")
        .file("src/outputs.cpp")
        .define("UNICODE", None)
        .define("NOMINMAX", None)
        .flag("/W4")
        .flag("/WX")
        .flag("/EHsc")
        .compile("skyeq_outputs");
    for library in ["ole32", "propsys", "uuid"] {
        println!("cargo:rustc-link-lib={library}");
    }
}
