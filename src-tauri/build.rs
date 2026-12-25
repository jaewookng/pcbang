fn main() {
    // Declaring the commands makes Tauri generate an `allow-…` permission for each one, so the
    // page served by the Python server can be granted exactly these and nothing else.
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[
            "alive",
            "read_setup",
            "save_setup",
            "connect",
            "leave_kiosk",
            "shell_info",
            "set_mode",
            "drag",
            "launch",
            "close_games",
            "power",
        ])),
    )
    .expect("failed to run tauri-build");
}
