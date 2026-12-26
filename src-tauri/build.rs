fn main() {
    // Declaring the commands makes Tauri generate an `allow-…` permission for each one, so the
    // page served by the Python server can be granted exactly these and nothing else.
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[
            "connect",
            "others",
            "be_host",
            "join",
            "installed",
            "launch",
            "set_mode",
            "back",
            "drag",
            "about",
            "start_with_windows",
            "choose",
            "hide",
            "quit",
            "speak",
        ])),
    )
    .expect("failed to run tauri-build");
}
