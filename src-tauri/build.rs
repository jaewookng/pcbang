fn main() {
    // Declaring the commands makes Tauri generate an `allow-…` permission for each one, so the
    // page served by the Python server can be granted exactly these and nothing else.
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[
            "connect",
            "installed",
            "launch",
            "set_mode",
            "drag",
        ])),
    )
    .expect("failed to run tauri-build");
}
