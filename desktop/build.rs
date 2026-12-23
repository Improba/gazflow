fn main() {
    // Declared commands need an explicit permission in capabilities/window.json.
    let commands = tauri_build::AppManifest::new().commands(&[
        "desktop_settings",
        "set_max_threads",
        "open_data_dir",
        "open_licenses",
        "save_file",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(commands))
        .expect("Tauri configuration");
}
