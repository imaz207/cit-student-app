//! Build script for the local `cit-mobile` Tauri plugin.
//!
//! `tauri_plugin::Builder` copies the Tauri Android library into the plugin
//! project on Android builds and emits `cargo:android_library_path`, which
//! `tauri-build` turns into the Gradle subproject `:cit-mobile`.

const COMMANDS: &[&str] = &[];

fn main() {
    let result = tauri_plugin::Builder::new(COMMANDS)
        .android_path("android")
        .try_build();

    // Documentation builds mount the source tree read-only.
    if !(std::env::var_os("DOCS_RS").is_some()
        && std::env::var("TARGET")
            .map(|t| t.contains("android"))
            .unwrap_or(false))
    {
        result.expect("failed to build cit-mobile plugin");
    }
}
