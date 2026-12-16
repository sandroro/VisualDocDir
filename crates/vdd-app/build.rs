//! With the `tauri` feature: Windows resources (icon) and the Tauri context.
fn main() {
    #[cfg(feature = "tauri")]
    tauri_build::build();
}
