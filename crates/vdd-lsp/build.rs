//! With the `resources` feature: product name and version in vdd-lsp.exe,
//! which code signing requires (NFR-007). Needs windres (MinGW-w64) or rc.exe.
// dd:urn:uuid:f70380de-c6bf-4139-a0f1-747c6440a2e0?rel=implement
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(feature = "resources")]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = tauri_winres::WindowsResource::new();
        res.set("ProductName", "VisualDocDir");
        // Only for the program: vdd-app links the library and has its own resources.
        res.compile_for(&["vdd-lsp"]).expect("Windows resources of vdd-lsp");
    }
}
