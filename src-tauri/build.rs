// Declaring the commands makes Tauri generate an `allow-…` permission for each one, so that the page gets exactly these
// and nothing else.
const COMMANDS: &[&str] = &["hello", "say", "set_mode", "back", "drag", "hide", "quit", "speak"];

fn main() {
    let attributes = tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(COMMANDS));
    tauri_build::try_build(attributes).expect("failed to run tauri-build");
}
